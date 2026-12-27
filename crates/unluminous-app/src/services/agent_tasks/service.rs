//! What Agent-Tasks does differently when its board is agent-tasks-service's (`board-source = service`).
//!
//! `tasks/agent-tasks-through-the-service-tdd.md` is the design. The service runs the agents and the watchdog, so
//! Start, Resume, Send, Escape and Pause are requests to it, and the ticket's terminal in the modal is a view of
//! the service's terminal through [`super::board_terminal`].

use std::path::{Path, PathBuf};

use serde_json::json;

use super::board_store::BoardStore;
use super::configuration::BoardSource;
use super::model::Task;
use super::store::Store;
use super::{board_terminal, clock, AgentTasks, TicketTerminal, FILES_EVERY, SUPERVISOR};
use crate::services::pairing;
use crate::services::plugin_ui::Answer;
use unluminous_tasks_pane::connection::{Authentication, Connection};

/// The Unluminous settings folder a plugin folder is in: `<settings>/plugins/agent-tasks` is two levels down.
/// @param plugin_folder - the plugin's own folder
fn settings_folder_of(plugin_folder: &Path) -> Option<PathBuf> {
    plugin_folder.parent()?.parent().map(Path::to_path_buf)
}

/// Open the board the configuration names: the plugin's file, or the service found through `boards/<port>.conf`.
///
/// A window with no settings folder, which is a test's window, has its file board in memory, and finds the
/// service through `conf` or `UNLUMINOUS_BOARD_CONF`.
/// @param configuration - the plugin's settings, which say which board
/// @param plugin_folder - the plugin's own folder, or `None` for a window with no settings folder
/// @param conf - one `boards/<port>.conf` to use instead of looking in the settings folder
/// @param wake - asks the window to draw again when the service says the board changed
pub fn open_a_board(
    configuration: &super::Configuration,
    plugin_folder: Option<&Path>,
    conf: Option<&Path>,
    wake: Option<unluminous_terminal::Waker>,
) -> Result<Box<dyn BoardStore>, String> {
    match (configuration.board_source, plugin_folder) {
        (BoardSource::File, Some(folder)) => {
            let path = configuration
                .database_path(Some(folder))
                .expect("a folder was named, so there is a path");
            Ok(Box::new(Store::open(path)?))
        }
        (BoardSource::File, None) => Ok(Box::new(Store::in_memory()?)),
        (BoardSource::Service, _) if configuration.board_url.is_some() => {
            let address = configuration.board_url.clone().unwrap_or_default();
            let session = super::keychain::read(&super::configuration::board_session_key()).ok_or_else(|| {
                format!("Agent-Tasks is set to read agent-tasks-service at {address}, and this computer has not signed in to it. Run `plugins run agent-tasks sign-in {address} <username> <password>`.")
            })?;
            Connection::new(&address, Authentication::Session(session))
                .open(wake)
                .map(|board| Box::new(board) as Box<dyn BoardStore>)
                .map_err(|why| format!("Agent-Tasks is set to read agent-tasks-service at {address}, and it could not be read. {why}"))
        }
        (BoardSource::Service, folder) => {
            let mut source = pairing::Source::for_the_settings_folder(
                folder.and_then(settings_folder_of).as_deref(),
            );
            if let Some(conf) = conf {
                source.file = Some(conf.to_path_buf());
            }
            let found = pairing::find_board(&source).map_err(|why| format!("Agent-Tasks is set to read agent-tasks-service, and it could not be reached. {why}"))?;
            Ok(Box::new(Connection::on_this_computer(found.port, &found.token).open(wake)?))
        }
    }
}

/// A client for the board the Designer keeps its designs on (agent-tasks-service task-3326): the board Agent-Tasks is
/// set to read at an address with this computer's session, else the board on this machine from `boards/<port>.conf`.
/// @param settings - the Unluminous settings folder
pub fn designs_board_client(settings: &Path) -> Result<tasks_client::TasksClient, String> {
    let configuration = super::Configuration::read(&settings.join("plugins").join("agent-tasks"));
    if let (BoardSource::Service, Some(address)) =
        (configuration.board_source, configuration.board_url.clone())
    {
        let session = super::keychain::read(&super::configuration::board_session_key())
            .ok_or_else(|| format!("This computer has not signed in to the board at {address}, so designs are not kept on it."))?;
        return Ok(Connection::new(&address, Authentication::Session(session)).client());
    }
    let found = pairing::find_board(&pairing::Source::for_the_settings_folder(Some(settings)))?;
    Ok(Connection::on_this_computer(found.port, &found.token).client())
}

impl AgentTasks {
    /// Open the board this provider's configuration names.
    pub(super) fn open_the_board(&self) -> Result<Box<dyn BoardStore>, String> {
        open_a_board(
            &self.configuration,
            self.folder.as_deref(),
            self.board_conf.as_deref(),
            self.waker.clone(),
        )
    }

    /// Find agent-tasks-service through this one conf file rather than the settings folder, which is how a test
    /// points a window with no settings folder at a service it started.
    /// @param conf - a `boards/<port>.conf`
    pub fn find_the_service_through(&mut self, conf: PathBuf) {
        self.board_conf = Some(conf);
    }

    /// Where the board comes from now.
    pub fn board_source(&self) -> BoardSource {
        self.configuration.board_source
    }

    /// Once a second, read the service's board again when it said something changed. Answers whether the board
    /// was read, so the window draws it.
    pub(super) fn notice_the_service(&mut self) -> bool {
        let now = std::time::Instant::now();
        if self.files_asked.is_some_and(|asked| now.duration_since(asked) < FILES_EVERY) {
            return false;
        }
        self.files_asked = Some(now);
        self.follow_the_configuration_file();
        let Some(board) = self.service_board() else { return true };
        if !board.has_changed() {
            return false;
        }
        if let Err(problem) = board.read_again().and_then(|()| self.refresh()) {
            self.message = problem;
        }
        true
    }

    /// Choose where the board comes from, write it to `settings.conf`, and open that board now.
    ///
    /// Refused while an agent runs in this window, because a ticket id on one board names a different ticket on
    /// the other, and the terminals are kept by ticket id.
    /// @param source - the board to read
    pub fn set_board_source(&mut self, source: BoardSource) -> Result<Answer, String> {
        if source == self.configuration.board_source {
            // Choosing the source a board that could not be opened already names tries it again (task-2930).
            if self.store.is_none() && self.board_problem.is_some() {
                self.reopen_the_board()?;
                return Ok(Answer::said(format!("Agent-Tasks now reads {}", source.label()))
                    .with(json!({"boardSource": source.name(), "board": self.board_where()})));
            }
            return Ok(Answer::said(format!("the board is already {}", source.label())));
        }
        if self
            .terminals
            .iter()
            .any(|terminal| terminal.session.is_running() && !terminal.is_a_view)
        {
            return Err("an agent is running in this window. Stop it before choosing another board, because a ticket's id names a different ticket on the other board".to_owned());
        }
        let mut changed = self.configuration.clone();
        changed.board_source = source;
        self.change_the_configuration(changed)?;
        self.reopen_the_board()?;
        Ok(Answer::said(format!("Agent-Tasks now reads {}", source.label()))
            .with(json!({"boardSource": source.name(), "board": self.board_where()})))
    }

    /// Read agent-tasks-service on another computer, or on this one with `None` (task-2879). Saved to `settings.conf`
    /// as `board-url`, and the board is opened again when it is the one shown.
    /// @param address - the board's address, such as `https://tasks.jasonmcaffee.com`, or `None`
    pub fn set_board_url(&mut self, address: Option<String>) -> Result<Answer, String> {
        let address = address
            .map(|text| text.trim().trim_end_matches('/').to_owned())
            .filter(|text| !text.is_empty() && text != "none" && text != "local");
        if let Some(text) = &address {
            if !text.starts_with("http://") && !text.starts_with("https://") {
                return Err(format!(
                    "`{text}` is not an address: it starts with https:// or http://"
                ));
            }
        }
        let mut changed = self.configuration.clone();
        changed.board_url = address.clone();
        self.change_the_configuration(changed)?;
        if self.configuration.board_source == BoardSource::Service {
            self.reopen_the_board()?;
        }
        let words = address.clone().unwrap_or_else(|| "the board on this computer".to_owned());
        Ok(Answer::said(format!("Agent-Tasks reads agent-tasks-service at {words}"))
            .with(json!({"boardUrl": address, "board": self.board_where()})))
    }

    /// Sign in to agent-tasks-service at an address, keep the session in the keychain, and read that board.
    ///
    /// The password is used for this one request and is not kept anywhere. The session is what the board answers,
    /// and the board can revoke it from its session list.
    /// @param address - the board's address
    /// @param username - the account
    /// @param password - its password
    pub fn sign_in_to_a_board(
        &mut self,
        address: &str,
        username: &str,
        password: &str,
    ) -> Result<Answer, String> {
        let connection = Connection::sign_in(
            address,
            username,
            password,
            unluminous_shell::product::current().name,
        )?;
        let address = connection.address.clone();
        super::keychain::write(
            &super::configuration::board_session_key(),
            connection.authentication.secret(),
        )?;
        let mut changed = self.configuration.clone();
        changed.board_url = Some(address.clone());
        changed.board_source = BoardSource::Service;
        self.change_the_configuration(changed)?;
        self.reopen_the_board()?;
        Ok(Answer::said(format!(
            "signed in to agent-tasks-service at {address}, and Agent-Tasks reads it"
        ))
        .with(json!({"boardUrl": address, "board": self.board_where()})))
    }

    /// Open the board the configuration now names, dropping the terminals and the open ticket of the old one.
    pub(super) fn reopen_the_board(&mut self) -> Result<(), String> {
        self.terminals.retain(|terminal| terminal.task_id == SUPERVISOR);
        self.ticket_chat = None;
        self.close_detail();
        self.modal_open = false;
        self.store = None;
        match self.open_the_board() {
            Ok(store) => {
                self.store = Some(store);
                self.board_problem = None;
                self.refresh()
            }
            // Kept, so the pane, `board_where` and every board command say why (task-2930).
            Err(problem) => {
                self.board = Default::default();
                self.board_problem = Some(problem.clone());
                Err(problem)
            }
        }
    }

    /// Open the board again when it could not be opened, before a command that needs it (task-2930). Nothing is
    /// done when a board is open. The reason is kept either way, so the command's refusal says it.
    pub(super) fn try_the_board_again(&mut self) {
        if self.store.is_none() && self.board_problem.is_some() {
            let _ = self.reopen_the_board();
        }
    }

    /// Show a ticket's terminal on the service in this window, unless it is already showing.
    ///
    /// The terminal runs `unluminous --board-terminal <id>`, which joins the service's relay to it.
    /// @param task_id - the ticket
    pub(super) fn show_the_service_terminal(&mut self, task_id: i64) -> Result<(), String> {
        if self.terminal_for(task_id).is_some_and(|terminal| terminal.session.is_running()) {
            return Ok(());
        }
        let board = self.service_board().ok_or("the board is not agent-tasks-service's")?;
        let program = std::env::current_exe()
            .map_err(|problem| format!("Unluminous could not find its own program: {problem}"))?;
        let (args, env) = board_terminal::invocation(
            board.connection(),
            unluminous_shell::product::current(),
            task_id,
        );
        let settings = unluminous_terminal::SessionSettings {
            shell: Some(program.display().to_string()),
            args,
            working_directory: std::env::var_os("HOME").map(PathBuf::from),
            env,
            name: None,
        };
        let waker = self.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {}));
        let session = unluminous_terminal::Session::spawn(
            &settings,
            unluminous_terminal::Size::new(40, 120),
            waker,
        )
        .map_err(|problem| format!("the ticket's terminal could not be opened: {problem}"))?;
        let session_id =
            self.store()?.task(task_id)?.and_then(|task| task.session_id).unwrap_or_default();
        self.terminals.retain(|terminal| terminal.task_id != task_id);
        self.terminals.push(TicketTerminal::a_view(task_id, session, session_id, clock::now()));
        Ok(())
    }

    /// When a ticket is opened on the service's board and its agent has a session, show its terminal.
    /// @param task - the ticket that was opened
    pub(super) fn show_the_terminal_of_an_opened_ticket(&mut self, task: &Task) {
        if self.service_board().is_none() || task.session_id.is_none() {
            return;
        }
        if let Err(problem) = self.show_the_service_terminal(task.id) {
            self.message = problem;
        }
    }
}
