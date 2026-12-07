//! What the menu entries, the buttons in the pane and `unluminous-cli plugins run agent-tasks …` all call.
//!
//! **One path**, which is `UnluminousApp::run_action`'s rule for the menus and `run_cli`'s for the command
//! line, kept here for a plugin: a thing done by hand and the same thing done by an agent are the same
//! call rather than two that agree today.
//!
//! [`run`] used to be one 670 line match in `mod.rs`, with no test that drove it directly — every other
//! provider's dispatch is a small function per verb group, and this was the one exception. It is split
//! by verb group here, the way `database::commands::run` already is: a thin dispatcher that tries each
//! group in turn, and a `Some`/`None` from a group says whether the verb was one of its own. Nothing
//! about what a command does changed in the split; only where its code lives did.

use serde_json::json;

use crate::services::plugin_ui::{self, Answer, Request, UiProvider};

use super::model::{Author, Priority, Status};
use super::store::{NewTask, TaskEdit};
use super::{
    agent, clock, model, split_off_a_name, AgentTasks, BoardSource, SkillLayout, SupervisorView,
    View, SWATCHES, TAIL_LINES,
};

/// Every command, with the one line `plugins show agent-tasks` prints for each.
pub const LIST: &[(&str, &str)] = unluminous_cli::plugins::AGENT_TASKS;

/// The commands that choose the board, which answer whether or not a board is open (task-2930).
const CHANGES_WHERE_THE_BOARD_IS: &[&str] = &["sign-in", "board-url", "board-source"];

/// Run one.
///
/// A thin dispatcher over the verb groups below: each answers `None` for a verb that is not its own, so
/// the next group is tried, and `Some(result)` once one of them recognises it. `search` is the one verb
/// with nowhere else to live, and stays here.
pub fn run(tasks: &mut AgentTasks, command: &str, arguments: &[String]) -> Result<Answer, String> {
    // A board that could not be opened is tried again on the next command that would read it (task-2930). The
    // three that change where the board is open it themselves.
    if !CHANGES_WHERE_THE_BOARD_IS.contains(&command) {
        tasks.try_the_board_again();
    }
    if let Some(answer) = board_and_pane(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = ticket_display(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = task_commands(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = todo_commands(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = comment_commands(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = agent_commands(tasks, command, arguments) {
        return answer;
    }
    if let Some(answer) = sprint_and_epic_commands(tasks, command, arguments) {
        return answer;
    }
    if command == "search" {
        let query = arguments.join(" ");
        tasks.search(&query)?;
        return Ok(Answer::nothing().with(json!({
            "query": query,
            "found": tasks.results.iter().map(|task| task.key.clone()).collect::<Vec<String>>(),
        })));
    }
    Err(tasks.refuse(command))
}

/// `statuses`: list how the board shows its statuses, or change it (`task-3135`). The same change the Statuses
/// view makes, through `AgentTasks::change_the_statuses`.
/// @param tasks - the board
/// @param arguments - `lane|offer <status> on|off`, `name <status> [words]`, `move <status> <place>`, `reset`
fn statuses_command(tasks: &mut AgentTasks, arguments: &[String]) -> Result<Answer, String> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let status_at = |index: usize| {
        Status::parse(argument(index).trim()).ok_or_else(|| {
            format!(
                "`{}` is not a status: {}",
                argument(index),
                Status::ALL.iter().map(|status| status.name()).collect::<Vec<&str>>().join(", ")
            )
        })
    };
    let on_at = |index: usize| match argument(index).trim() {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        other => Err(format!("`{other}` is not on or off")),
    };
    let said = match argument(0).trim() {
        "" | "list" => "the statuses".to_owned(),
        "lane" => {
            let (status, on) = (status_at(1)?, on_at(2)?);
            tasks.change_the_statuses(|statuses| statuses.set_lane(status, on))?;
            format!(
                "{} is {} a lane",
                tasks.status_name(status),
                if on { "now" } else { "no longer" }
            )
        }
        "offer" => {
            let (status, on) = (status_at(1)?, on_at(2)?);
            tasks.change_the_statuses(|statuses| statuses.set_offered(status, on))?;
            format!(
                "the Status dropdown {} {}",
                if on { "offers" } else { "no longer offers" },
                tasks.status_name(status)
            )
        }
        "name" => {
            let status = status_at(1)?;
            let name = plugin_ui::rest(arguments, 2).trim().to_owned();
            tasks.change_the_statuses(|statuses| {
                statuses.rename(status, &name);
                Ok(())
            })?;
            format!("{} is called {}", status.name(), tasks.status_name(status))
        }
        "move" => {
            let status = status_at(1)?;
            let to = argument(2)
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("`{}` is not a place counted from 0", argument(2)))?;
            tasks.change_the_statuses(|statuses| {
                statuses.move_to(status, to);
                Ok(())
            })?;
            format!("{} moved", tasks.status_name(status))
        }
        "reset" => {
            tasks.change_the_statuses(|statuses| {
                *statuses = super::statuses::Statuses::default();
                Ok(())
            })?;
            "the statuses are back to their defaults".to_owned()
        }
        other => {
            return Err(format!(
                "`statuses {other}` is not a change: `lane`, `offer`, `name`, `move` or `reset`"
            ))
        }
    };
    Ok(Answer::said(said).with(json!({
        "statuses": tasks
            .configuration()
            .statuses
            .choices
            .iter()
            .map(|choice| json!({
                "status": choice.status.name(),
                "name": choice.shown_name(),
                "lane": choice.lane,
                "offered": choice.offered,
            }))
            .collect::<Vec<_>>(),
    })))
}

/// The board itself, and what is not about one particular ticket: opening and closing the pane, the two
/// clocks (`reload`, `tick`/`watchdog`), and `clear`, `sync`.
fn board_and_pane(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    Some(match command {
        "board" => (|| {
            // `board` means the lanes, so it closes whatever ticket was open. Without that, creating a
            // ticket and then asking for the board would answer with the ticket that was just opened,
            // and the pane would still be showing it.
            tasks.close_detail();
            tasks.view = View::Board;
            tasks.refresh()?;
            Ok(Answer::nothing().with(UiProvider::view(tasks)))
        })(),
        "back" => {
            tasks.modal_open = false;
            tasks.close_detail();
            Ok(Answer::said("showing the lanes"))
        }
        "reload" => (|| {
            if let Some(board) = tasks.service_board() {
                board.read_again()?;
            }
            tasks.refresh()?;
            Ok(Answer::said("the board was read again"))
        })(),
        "clear" => clear(tasks, argument(0)),
        "statuses" => statuses_command(tasks, arguments),
        "picture" => (|| {
            let task = tasks.by_key(argument(0))?;
            let place = super::PicturePlace::parse(argument(1)).ok_or_else(|| {
                format!("`{}` is not where a picture goes: `description` or `comment`", argument(1))
            })?;
            let path = std::path::PathBuf::from(plugin_ui::rest(arguments, 2).trim());
            if !super::is_a_picture(&path) {
                return Err(format!("{} is not a picture: png, jpg, gif or webp", path.display()));
            }
            let bytes = std::fs::read(&path)
                .map_err(|problem| format!("{} could not be read: {problem}", path.display()))?;
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let link = tasks.put_a_picture(place, task.id, None, &name, &bytes)?;
            Ok(Answer::said(format!("the picture is in {}'s {}", task.key, place.name()))
                .with(json!({ "task": task.key, "link": link })))
        })(),
        // Where the board comes from: this plugin's own file, or agent-tasks-service, the board the phone shows.
        // The projects a ticket can be in, and on agent-tasks-service's board the folder whose every folder is one.
        "projects" => Ok(projects_answer(tasks)),
        "projects-root" => (|| {
            let problem = tasks.board_problem().map(str::to_owned);
            let service = tasks.service_board().ok_or_else(|| {
                if let Some(problem) = problem {
                    return format!("The projects folder is agent-tasks-service's, and that board is not open. {problem}");
                }
                "The projects folder is agent-tasks-service's. Run `plugins run agent-tasks board-source service` first.".to_owned()
            })?;
            let root = match plugin_ui::rest(arguments, 0).trim() {
                "" => service.projects_root()?,
                folder => service.set_projects_root(folder)?,
            };
            tasks.refresh()?;
            let words = root.clone().unwrap_or_else(|| "not set".to_owned());
            Ok(Answer::said(format!("The projects folder is {words}")).with(json!({ "root": root })))
        })(),
        // agent-tasks-service on another computer (task-2879): `board-url <address>`, `board-url none` for this computer's,
        // and `sign-in <address> <username> <password>`, which keeps the session in the keychain.
        "board-url" => match argument(0).trim() {
            "" => Ok(Answer::said(format!("Agent-Tasks reads agent-tasks-service at {}", tasks.configuration().board_url.clone().unwrap_or_else(|| "the board on this computer".to_owned())))
                .with(json!({"boardUrl": tasks.configuration().board_url}))),
            word => tasks.set_board_url(Some(word.to_owned())),
        },
        "sign-in" => match (argument(0).trim(), argument(1).trim(), plugin_ui::rest(arguments, 2).trim()) {
            (address, username, password) if !address.is_empty() && !username.is_empty() && !password.is_empty() => {
                let (address, username, password) = (address.to_owned(), username.to_owned(), password.to_owned());
                tasks.sign_in_to_a_board(&address, &username, &password)
            }
            _ => Err("sign-in takes an address, a username and a password: `sign-in https://tasks.jasonmcaffee.com jason <password>`".to_owned()),
        },
        "board-source" => match argument(0).trim() {
            "" => Ok(Answer::said(format!("Agent-Tasks reads {}", tasks.board_source().label()))
                .with(json!({"boardSource": tasks.board_source().name(), "board": tasks.board_where()}))),
            word => match BoardSource::parse(word) {
                Some(source) => tasks.set_board_source(source),
                None => Err(format!("`{word}` is not a board source: `file` or `service`")),
            },
        },
        // One command that is about the window rather than about the board. The provider cannot open a
        // tab itself — only the window can — so it answers and `UnluminousApp` acts, which is the rule every
        // request in `plugin_ui::Request` follows.
        //
        // `open-pane` was the other one and it is gone with the pane: `task-28` asked for the board to be
        // a tab and nothing else, and the manifest no longer contributes a pane for it to show.
        // The window is what shows a pane; the provider's part is to accept the command, because
        // `run_plugin_command` only acts on one the provider answered. `task-1848` moved the board from
        // a tab to a pane, and this line said `open-tab` — so its own menu entry ran, was refused, and
        // the pane never appeared.
        "open-pane" => Ok(Answer::said("showing the board")),
        "view" => (|| {
            let view = View::parse(argument(0)).ok_or_else(|| {
                format!(
                    "there is no `{}` view: this board shows {}",
                    argument(0),
                    View::ALL.iter().map(|view| view.name()).collect::<Vec<&str>>().join(", ")
                )
            })?;
            // Through `set_view`, so the command and the button in the rail reach the same code: the
            // listing a view shows is read when the view is chosen, and a `view` command that set the
            // field on its own left the Backlog and the Epics views drawing nothing at all.
            tasks.set_view(view);
            Ok(Answer::said(format!("showing {}", view.label())))
        })(),
        // Named so that `plugins show` lists it and an agent is told plainly rather than being left to
        // find out by trying. There is no menu entry for it, because a control that cannot apply is
        // absent.
        "sync" => Err(
            "this board does not sync with JIRA. That is the one part of the survey the plugin does not \
             do: reading JIRA is HTTP and Unluminous has no HTTP client, so it is its own piece of work. The \
             board's own tickets are all there is here."
                .to_owned(),
        ),
        // The window's own clock, every two minutes. It is a command so that it goes down the one
        // path a change goes down, and so an agent can ask for a tick by hand rather than waiting.
        "tick" | "watchdog" => (|| {
            let now = clock::now();
            // Every terminal is read first, even the ones whose board is not showing, or an agent
            // that printed while the pane was put away would count as silent and be nudged.
            tasks.pump();
            let acted = tasks.watchdog_tick(&now)?;
            Ok(Answer::said(format!("{} card(s) acted on", acted.len())).with(json!({
                "acted": acted
                    .iter()
                    .map(|(key, decision)| json!({"task": key, "decision": format!("{decision:?}")}))
                    .collect::<Vec<serde_json::Value>>(),
            })))
        })(),
        _ => return None,
    })
}

/// `task-28`: "Clear out existing tasks. They were cloned and are out of date."
///
/// A command rather than a button. Emptying a board is not something to put one press away from
/// somebody's hand, and the ticket asks for it once. Two safeguards, because this is the one thing on
/// this board that destroys work: the file is copied first, and the word `confirm` is required.
fn clear(tasks: &mut AgentTasks, said: &str) -> Result<Answer, String> {
    let store = tasks.store()?;
    let board = store.board()?;
    let (tickets, todos, comments) = (
        board.total(),
        board
            .lanes
            .iter()
            .map(|lane| lane.tasks.iter().map(|card| card.todo_count).sum::<i64>())
            .sum::<i64>(),
        board
            .lanes
            .iter()
            .map(|lane| lane.tasks.iter().map(|card| card.comment_count).sum::<i64>())
            .sum::<i64>(),
    );
    if said != "confirm" {
        return Ok(Answer::said(format!(
            "this would delete {tickets} tickets with their todos and comments, and leave the epics \
             and the sprints. Nothing has been deleted: run `clear confirm` to do it."
        ))
        .with(json!({
            "would_delete": { "tickets": tickets, "todos": todos, "comments": comments },
            "deleted": false,
        })));
    }
    // Copied first, and named for when it was made, so two clears do not overwrite one another. A
    // board in memory has no file to copy first, which is a test's window rather than anybody's board
    // — so the copy is skipped rather than the clear being refused.
    let stamp = clock::now().replace([':', '.'], "-");
    let copy = tasks
        .configuration
        .database_path(tasks.folder.as_deref())
        .map(|file| file.with_file_name(format!("board-before-clear-{stamp}.rdb")));
    let copied = match &copy {
        Some(copy) => Some(tasks.store()?.copy_the_file(copy)?),
        None => None,
    };
    let (tickets, todos, comments) = tasks.store()?.clear_the_tickets()?;
    tasks.close_detail();
    tasks.refresh()?;
    tasks.message = match &copied {
        Some(copied) => format!(
            "{tickets} tickets deleted, with {todos} todos and {comments} comments. The board as it \
             was is in {}",
            copied.display()
        ),
        None => format!(
            "{tickets} tickets deleted, with {todos} todos and {comments} comments. This board is in \
             memory, so there is no copy of it as it was."
        ),
    };
    Ok(Answer::said(tasks.message.clone()).with(json!({
        "deleted": true,
        "tickets": tickets,
        "todos": todos,
        "comments": comments,
        "backup": copied.as_ref().map(|copied| copied.display().to_string()),
    })))
}

/// Opening, closing and reading one ticket, and the two sections that fold.
fn ticket_display(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    Some(match command {
        // Opening and closing the modal, so everything a person can do to it an agent can do too.
        "open" => (|| {
            let task = tasks.by_key(argument(0))?;
            tasks.open_the_modal(task.id)?;
            Ok(Answer::said(format!("{} is open", task.key)).with(tasks.detail_json()))
        })(),
        "close" => {
            tasks.modal_open = false;
            tasks.detail.is_new = false;
            Ok(Answer::said("the ticket is closed"))
        }
        // Finishing a new ticket without starting it. Its button was `Create task` until `task-2634` made it
        // `Start Work`, which is `start` and finishes the ticket by the same function. `task-2263`.
        "create" => tasks.create_the_new_ticket(),
        // `task-28`: the same change the two buttons on a description and on each comment make, reached the
        // same way by an agent — one function behind both, which is Unluminous's own rule about a control.
        "show" => show(tasks, argument(0), argument(1), argument(2)),
        // **Reading a ticket does not open it.** It used to call `open_detail`, and that is what
        // `task-1771` reports as a side panel opening on its own: an agent working a ticket asks for
        // it by key many times over, and every one of those turned the board into a ticket somebody
        // else was looking at. Reading is `task`; showing is `open`, which is the modal. The two were
        // one command and should never have been.
        "task" => (|| {
            let task = tasks.by_key(argument(0))?;
            Ok(Answer::nothing().with(tasks.read_a_ticket(task.id)?))
        })(),
        // What the ticket modal's Chat tab shows, read back as data (`task-2261`): the agent's own transcript,
        // the newest `count` messages, twenty when no count is given.
        // An ACP ticket's conversation as the board's chat holds it, for the side pane's tab that shows it
        // (`task-3297`). With the revision the pane last had, nothing but the revision comes back when it is the same.
        "acp-conversation" => (|| {
            let task = tasks.by_key(argument(0))?;
            tasks.acp_conversation(&task, argument(1))
        })(),
        "chat" => (|| {
            let task = tasks.by_key(argument(0))?;
            let count = argument(1).parse::<usize>().unwrap_or(20).max(1);
            let read = tasks.chat_of(&task, count)?;
            let said = format!(
                "{} messages in {}'s conversation",
                read["total"].as_u64().unwrap_or(0),
                task.key
            );
            Ok(Answer::said(said).with(read))
        })(),
        // Both of these are on the plugin's `New` submenu, and a menu entry passes no arguments — so with a
        // required name they were two controls that could only fail. They name themselves instead, from what
        // is already there, and the name can be changed afterwards like any other.
        // The two sections of a ticket that fold. `task-1771` gave them a control - the disclosure over
        // each - and everything a person can do an agent can do too, so they have a command as well.
        // Without an argument it says which way each of them is.
        "fold" => (|| {
            let which = argument(0);
            let how = argument(1);
            let shut = match how {
                "" => None,
                "shut" | "closed" | "off" => Some(true),
                "open" | "on" => Some(false),
                other => {
                    return Err(format!("`{other}` is neither `open` nor `shut`"));
                }
            };
            match which {
                "" => {}
                "todos" => tasks.todos_open = !shut.unwrap_or(!tasks.todos_open),
                "terminal" | "agent" => tasks.terminal_shut = shut.unwrap_or(tasks.terminal_shut),
                "fields" => tasks.fields_shut = shut.unwrap_or(tasks.fields_shut),
                "description" => tasks.description_shut = shut.unwrap_or(tasks.description_shut),
                "comments" => tasks.comments_shut = shut.unwrap_or(tasks.comments_shut),
                other => {
                    return Err(format!(
                        "`{other}` is not a section that folds: a ticket has `description`, `terminal`, `todos`, `comments` and `fields`"
                    ));
                }
            }
            let said = |shut: bool| match shut {
                true => "shut",
                false => "open",
            };
            Ok(Answer::said(format!(
                "the description is {}, the agent section is {}, todos are {}, comments are {}, the fields are {}",
                said(tasks.description_shut),
                said(tasks.terminal_shut),
                said(!tasks.todos_open),
                said(tasks.comments_shut),
                said(tasks.fields_shut)
            ))
            .with(json!({
                "description": !tasks.description_shut,
                "terminal": !tasks.terminal_shut,
                "todos": tasks.todos_open,
                "comments": !tasks.comments_shut,
                "fields": !tasks.fields_shut,
            })))
        })(),
        // Which tab the agent section shows, which a person chooses with the pill switch on its heading
        // (`task-2261`). With nothing it says which.
        "agent-tab" => (|| {
            if !argument(0).is_empty() {
                let tab = super::ticket_chat::AgentTab::parse(argument(0)).ok_or_else(|| {
                    format!(
                        "`{}` is not a tab: the agent section has `chat` and `terminal`",
                        argument(0)
                    )
                })?;
                tasks.agent_tab = Some(tab);
            }
            let tab = match tasks.detail.task.as_ref() {
                Some(task) => tasks.agent_tab_for(task),
                None => tasks.agent_tab.unwrap_or(super::ticket_chat::AgentTab::Chat),
            };
            Ok(Answer::said(format!("the agent section shows its {}", tab.name()))
                .with(json!({"tab": tab.name(), "chosen": tasks.agent_tab.map(|tab| tab.name())})))
        })(),
        // How tall the ticket modal's description is, which a person sets by dragging the bottom edge of the
        // description. `task-2214`. A number of points, or `auto` for the height the modal chooses itself, and
        // with no argument it says which.
        "description-height" => {
            section_height(&mut tasks.description_height, "description", argument(0))
        }
        // The same for the agent's terminal and for the comments (`task-2255`: *"The comments, terminal should be
        // resizable, similar to the description."*), each set by dragging its own bottom edge.
        "terminal-height" => section_height(&mut tasks.terminal_height, "terminal", argument(0)),
        "comments-height" => section_height(&mut tasks.comments_height, "comments", argument(0)),
        // The comment box under them, three lines until its corner mark is dragged (`task-2260`).
        "comment-box-height" => {
            section_height(&mut tasks.comment_box_height, "comment box", argument(0))
        }
        _ => return None,
    })
}

/// How tall one section of the ticket modal is, which a person sets by dragging the section's bottom edge.
/// `task-2214` for the description, `task-2255` for the terminal and the comments. `said` is a number of
/// points, or `auto` for the height the modal chooses itself, and with nothing it says which.
///
/// @param height - the section's height on the provider
/// @param name - what the answer calls the section
/// @param said - the command's argument
fn section_height(height: &mut Option<f32>, name: &str, said: &str) -> Result<Answer, String> {
    match said {
        "" => {}
        "auto" | "reset" => *height = None,
        points => {
            let points: f32 = points.parse().map_err(|_| {
                format!("`{points}` is not a height: give a number of points, or `auto`")
            })?;
            if !points.is_finite() || points <= 0.0 {
                return Err(format!("`{points}` is not a height the {name} can have"));
            }
            *height = Some(points);
        }
    }
    let verb = match name {
        "comments" => "are",
        _ => "is",
    };
    Ok(match *height {
        Some(points) => Answer::said(format!("the {name} {verb} {points} points tall"))
            .with(json!({"height": points})),
        None => Answer::said(format!("the {name} {verb} the height the modal chooses"))
            .with(json!({"height": null})),
    })
}

/// `task-28`: the same change the two buttons on a description and on each comment make, reached the
/// same way by an agent — one function behind both, which is Unluminous's own rule about a control.
fn show(tasks: &mut AgentTasks, what: &str, first: &str, second: &str) -> Result<Answer, String> {
    let how = |value: &str| match value {
        "markdown" | "rendered" => Ok(true),
        "raw" | "source" => Ok(false),
        other => Err(format!("`{other}` is not a way to read this: say `markdown` or `raw`")),
    };
    match what {
        "description" => {
            let rendered = how(first)?;
            tasks.show_the_description_rendered(rendered);
            Ok(Answer::said(match rendered {
                true => "the description is shown as markdown",
                false => "the description is shown as its source",
            }))
        }
        "comment" => {
            let id: i64 = first.parse().map_err(|_| format!("`{first}` is not a comment id"))?;
            if !tasks.detail.comments.iter().any(|comment| comment.id == id) {
                return Err(format!(
                    "the ticket that is open has no comment {id}: its comments are {}",
                    match tasks.detail.comments.is_empty() {
                        true => "none".to_owned(),
                        false => tasks
                            .detail
                            .comments
                            .iter()
                            .map(|comment| comment.id.to_string())
                            .collect::<Vec<String>>()
                            .join(", "),
                    }
                ));
            }
            let rendered = how(second)?;
            tasks.show_the_comment_raw(id, !rendered);
            Ok(Answer::said(match rendered {
                true => format!("comment {id} is shown as markdown"),
                false => format!("comment {id} is shown as its source"),
            }))
        }
        other => Err(format!(
            "`{other}` cannot be shown one way or the other: say `description` or `comment <id>`"
        )),
    }
}

/// Creating, editing, moving and deleting a ticket, and its priority and its assignee.
fn task_commands(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let rest = |index: usize| plugin_ui::rest(arguments, index);
    let now = clock::now();
    Some(match command {
        "new-task" => (|| {
            let title = arguments.join(" ");
            // The settings as they are on disk now, so a change made a moment ago from the command line or from
            // another window is the default this ticket gets (`task-2302`).
            tasks.follow_the_configuration_file();
            let (assignee, endpoint) = tasks.default_assignee();
            let draft = NewTask {
                title: title.trim().to_owned(),
                assignee,
                endpoint,
                sprint_id: tasks.board.sprint.as_ref().map(|sprint| sprint.id),
                project: tasks
                    .configuration
                    .project
                    .as_ref()
                    .map(|folder| folder.display().to_string()),
                ..NewTask::default()
            };
            let task = tasks.store()?.create_task(draft, &now)?;
            tasks.refresh()?;
            // **Opened only when it has no title**, which is `+ Add Task`: an empty ticket is one somebody is
            // about to fill in, and the modal is where its title and its fields are typed.
            //
            // `task-2193`: a ticket an agent created arrived with a title and opened anyway, so the modal
            // filled the window under somebody who was doing something else, stayed open, and the agent had
            // no way to close it. A ticket with a title is complete enough to be on the board, and whoever
            // wants to look at it opens it.
            let opened = title.trim().is_empty();
            if opened {
                tasks.open_a_new_ticket(task.id)?;
            }
            Ok(Answer::said(format!("{} created", task.key))
                .with(json!({"task": task.key, "id": task.id, "opened": opened})))
        })(),
        "describe" => (|| {
            let task = tasks.by_key(argument(0))?;
            let text = rest(1);
            let edit = TaskEdit { description: Some(text.clone()), ..TaskEdit::default() };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} described", task.key))
                .with(json!({"task": task.key, "characters": text.chars().count()})))
        })(),
        "edit-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            let edit = TaskEdit {
                title: (!argument(1).is_empty()).then(|| rest(1)),
                ..TaskEdit::default()
            };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} changed", task.key)))
        })(),
        "move-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            let status = Status::parse(argument(1)).ok_or_else(|| {
                format!(
                    "there is no `{}` lane: the board has {}",
                    argument(1),
                    Status::ALL
                        .iter()
                        .map(|status| status.name())
                        .collect::<Vec<&str>>()
                        .join(", ")
                )
            })?;
            let position = argument(2).parse::<i64>().unwrap_or(i64::MAX);
            // **An agent hands a ticket back with its todos ticked** (`task-2261`). Only while its agent is
            // running, which is the case of an agent moving its own ticket: a person's drag goes through
            // `move_card` and is not second guessed.
            let anyway = arguments.iter().any(|word| word == "anyway" || word == "--force");
            // A turn of an ACP agent's chat counts as running, because that agent moves its ticket from inside a
            // turn (`task-3297`).
            let running = tasks.agent_is_running(task.id);
            if status == Status::AgentDone {
                let todos = tasks.store()?.todos(task.id)?;
                if let Some(refusal) = open_todos_refusal(&task.key, &todos, running, anyway) {
                    return Err(refusal);
                }
            }
            // Through `move_card` rather than straight at the store, so the command line and a drag do the
            // same thing — including the one extra thing a move does, which is hand a ticket sent back from
            // Agent Done to its agent.
            tasks.move_card(task.id, status, position)?;
            let said = match tasks.message.is_empty() {
                true => format!("{} moved to {}", task.key, status.label()),
                // What the resume said, which is the more interesting half when there is one.
                false => format!("{} moved to {}. {}", task.key, status.label(), tasks.message),
            };
            Ok(Answer::said(said))
        })(),
        "delete-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            tasks.store()?.delete_task(task.id)?;
            if tasks.detail.task.as_ref().map(|open| open.id) == Some(task.id) {
                tasks.close_detail();
            }
            tasks.refresh()?;
            Ok(Answer::said(format!("{} deleted", task.key)))
        })(),
        "priority" => (|| {
            let task = tasks.by_key(argument(0))?;
            let priority = Priority::parse(argument(1)).ok_or_else(|| {
                format!("there is no `{}` priority: low, medium or high", argument(1))
            })?;
            let edit = TaskEdit { priority: Some(priority), ..TaskEdit::default() };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is {}", task.key, priority.name())))
        })(),
        "assign" => (|| {
            let task = tasks.by_key(argument(0))?;
            // An endpoint's name or `human` (`task-2247`), the same names the ticket's own dropdown offers.
            let (assignee, endpoint) = tasks.assignee_named(argument(1))?;
            let edit = TaskEdit {
                assignee: Some(assignee),
                endpoint: Some(endpoint.clone()),
                ..TaskEdit::default()
            };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            let said = endpoint.unwrap_or_else(|| assignee.name().to_owned());
            Ok(Answer::said(format!("{} is {said}'s", task.key)))
        })(),
        // The folder a ticket's agent starts in (`task-2270`), through the same `edit_field` the modal's field
        // writes with.
        "project" => (|| {
            let task = tasks.by_key(argument(0))?;
            let wanted = rest(1);
            match wanted.trim() {
                "" => {}
                "default" | "none" => {
                    tasks.edit_field(task.id, super::Field::Project(String::new()))?
                }
                named if tasks.service_board().is_some() => {
                    let id = service_project(tasks, named)?;
                    tasks.edit_field(task.id, super::Field::Project(id))?;
                }
                folder => {
                    if !std::path::Path::new(folder).is_dir() {
                        return Err(format!("There is no folder {folder}."));
                    }
                    tasks.edit_field(task.id, super::Field::Project(folder.to_owned()))?;
                }
            }
            let task = tasks.by_key(argument(0))?;
            let folder = tasks.working_folder(&task).ok().map(|one| one.display().to_string());
            Ok(Answer::said(match &task.project {
                Some(project) => format!("{}'s agent starts in {project}", task.key),
                None => format!("{}'s agent starts in the board's default folder", task.key),
            })
            .with(json!({ "task": task.key, "project": task.project, "folder": folder })))
        })(),
        _ => return None,
    })
}

/// Why `move-task <key> agent_done` is refused, or `None` when it is not (`task-2261`).
///
/// *"agents aren't updating their todos as they go, and often I'll see a list of todos in a card thats agent
/// done, but none of them are checked off."* Refused while the ticket's agent is running and a todo is not ticked,
/// because that is an agent handing a ticket back without saying which of its steps it did. The refusal names
/// each open todo with the number the todo commands take, and says the two ways to clear it and the word that
/// moves it regardless.
///
/// @param key - the ticket's key
/// @param todos - its todos, in order
/// @param running - whether its agent's terminal is running
/// @param anyway - whether `anyway` was given
pub fn open_todos_refusal(
    key: &str,
    todos: &[super::model::Todo],
    running: bool,
    anyway: bool,
) -> Option<String> {
    if !running || anyway {
        return None;
    }
    let open: Vec<String> = todos
        .iter()
        .enumerate()
        .filter(|(_, todo)| !todo.done)
        .map(|(at, todo)| format!("{}. {}", at + 1, todo.text))
        .collect();
    if open.is_empty() {
        return None;
    }
    let plural = match open.len() {
        1 => "",
        _ => "s",
    };
    Some(format!(
        "{key} still has {} todo{plural} not ticked: {}. Tick each one you finished with `todo-done {key} <n>`, \
         remove one that no longer applies with `todo-remove {key} <n>`, then move it again. \
         `move-task {key} agent_done anyway` moves it with them open.",
        open.len(),
        open.join("; ")
    ))
}

/// A ticket's todos: adding one, ticking it, and taking it away.
fn todo_commands(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let rest = |index: usize| plugin_ui::rest(arguments, index);
    let now = clock::now();
    Some(match command {
        "todo-add" => (|| {
            let task = tasks.by_key(argument(0))?;
            let text = rest(1);
            if text.trim().is_empty() {
                return Err("a todo with no text would be a row nobody can act on".to_owned());
            }
            let todo = tasks.store()?.add_todo(task.id, &text, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("todo added to {}", task.key))
                .with(json!({"id": todo.id, "text": todo.text})))
        })(),
        "todo-done" | "todo-undone" => (|| {
            let task = tasks.by_key(argument(0))?;
            let which = argument(1).parse::<usize>().unwrap_or(0);
            let todos = tasks.store()?.todos(task.id)?;
            let todo = todos
                .get(which.saturating_sub(1))
                .ok_or_else(|| format!("{} has no todo {which}", task.key))?;
            tasks.store()?.set_todo_done(todo.id, command == "todo-done", &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{}: {}", task.key, todo.text)))
        })(),
        "todo-remove" => (|| {
            let task = tasks.by_key(argument(0))?;
            let which = argument(1).parse::<usize>().unwrap_or(0);
            let todos = tasks.store()?.todos(task.id)?;
            let todo = todos
                .get(which.saturating_sub(1))
                .ok_or_else(|| format!("{} has no todo {which}", task.key))?;
            tasks.store()?.delete_todo(todo.id)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("todo removed from {}", task.key)))
        })(),
        _ => return None,
    })
}

/// Comments on a ticket.
fn comment_commands(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let rest = |index: usize| plugin_ui::rest(arguments, index);
    let now = clock::now();
    Some(match command {
        "comment" => (|| {
            let task = tasks.by_key(argument(0))?;
            // **Who is commenting, when the caller is not a person.** A comment carries an author and
            // the command line cannot tell who ran it, so it said `human` for everything — including a
            // comment an agent posted about its own work, which is the one case where the author is the
            // whole point of the column. `--as claude` is how the handoff line tells it. Only in first
            // position and only when it names a real author, so `comment task-1 --as we understood it`
            // is still a comment about understanding rather than a refusal.
            let named = (argument(1) == "--as").then(|| Author::parse(argument(2))).flatten();
            let (author, body) = match named {
                Some(author) => (author, rest(3)),
                None => (Author::Human, rest(1)),
            };
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            tasks.store()?.add_comment(task.id, author, &body, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("commented on {} as {}", task.key, author.name())))
        })(),
        "comment-edit" => (|| {
            let id: i64 = argument(0)
                .parse()
                .map_err(|_| format!("`{}` is not a comment id", argument(0)))?;
            let body = rest(1);
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            let changed = tasks.store()?.edit_comment(id, &body, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("comment {} changed", changed.id)))
        })(),
        "comment-send" => (|| {
            let task = tasks.by_key(argument(0))?;
            let body = rest(1);
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            // Sent first, recorded second. The other order left a comment on the board that looked sent
            // when the agent could not be reached, and a comment that looks sent is worse than one that
            // was not written: somebody waits for an answer to a question nobody was asked.
            let sent = tasks.send(argument(0), &agent::comment_handoff(&task.key, &body));
            match sent {
                Ok(answer) => {
                    tasks.store()?.add_comment(task.id, Author::Human, &body, &now)?;
                    tasks.refresh()?;
                    Ok(answer)
                }
                Err(problem) => Err(format!(
                    "{problem} The comment was not posted either, so nothing on the board says it was \
                     sent. Use `comment` to post it without sending."
                )),
            }
        })(),
        _ => return None,
    })
}

/// A ticket's agent: launching it, sending it a line, and reading its terminal.
fn agent_commands(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let rest = |index: usize| plugin_ui::rest(arguments, index);
    let now = clock::now();
    Some(match command {
        "supervisor" => supervisor(tasks, argument(0), &rest(1)),
        "heartbeat" => (|| {
            let task = tasks.by_key(argument(0))?;
            let minutes = argument(1).parse::<i64>().ok();
            tasks.store()?.heartbeat(task.id, minutes, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} heard from", task.key)))
        })(),
        // **What a person can see in the ticket, read back as data.** The modal draws the agent's
        // terminal and nothing could read it, so the only way to find out why a started ticket was
        // doing nothing was to take a screenshot of the window and look at the picture. That is the
        // parity rule broken in the one place it was most needed: an agent watching a ticket, and a
        // person diagnosing one from a terminal, both have to be able to read what the agent wrote.
        // It also says whether the handoff is still waiting, which is the state that turns "nothing
        // is happening" into a sentence.
        "terminal" => (|| {
            let task = tasks.by_key(argument(0))?;
            let tail = argument(1).parse::<usize>().ok();
            if tasks.agent_of(&task) == super::model::Assignee::Acp {
                return Err(format!(
                    "{} is worked by an ACP agent, which has no terminal: `chat {}` reads its conversation",
                    task.key, task.key
                ));
            }
            let Some(terminal) = tasks.terminal_for(task.id) else {
                return Ok(Answer::said(format!("{} has no terminal", task.key))
                    .with(json!({"task": task.key, "terminal": false})));
            };
            let text = terminal.session.written_text(tail.or(Some(TAIL_LINES)));
            let waiting = terminal.waiting();
            Ok(Answer::said(text.clone()).with(json!({
                "task": task.key,
                "terminal": true,
                "running": terminal.session.is_running(),
                "session": terminal.session_id,
                // The two that say why nothing is happening: a line still queued, and whether the
                // prompt is thought ready for it.
                "queued": waiting,
                "prompt_ready": terminal.prompt_is_ready(),
                "text": text,
            })))
        })(),
        // The menu the agent's terminal is waiting on, and pressing one of its options (`task-2263`).
        "choice" => tasks.answer_a_choice(argument(0), argument(1)),
        "start" => tasks.start(argument(0)),
        // A conversation started by hand handed to a ticket (`task-2261`), so the ticket's Chat tab shows it and
        // `resume` carries it on. An id is a file name to Claude Code, so one that could name another folder is
        // refused.
        "session" => (|| {
            let task = tasks.by_key(argument(0))?;
            let id = argument(1).trim();
            if id.is_empty() {
                return Ok(Answer::said(match task.session_id.as_deref() {
                    Some(id) => format!("{} is conversation {id}", task.key),
                    None => format!("{} has no conversation yet", task.key),
                })
                .with(json!({"task": task.key, "session": task.session_id})));
            }
            if !id.chars().all(|character| character.is_ascii_alphanumeric() || character == '-') {
                return Err(format!("`{id}` is not a session id: letters, digits and dashes only"));
            }
            tasks.store()?.set_session(task.id, id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is conversation {id}", task.key))
                .with(json!({"task": task.key, "session": id})))
        })(),
        "resume" => tasks.resume(argument(0)),
        "send" => {
            let line = rest(1);
            tasks.send(argument(0), &line)
        }
        "escape" => tasks.escape(argument(0)),
        "allow-unluminous" => tasks.allow_unluminous_for(argument(0)),
        "to-side-pane" => tasks.to_the_side_pane(argument(0)),
        "interrupt" => (|| {
            let task = tasks.by_key(argument(0))?;
            if tasks.acp_for(task.id).is_some() {
                tasks.stop_an_acp_turn(task.id)?;
                return Ok(Answer::said(format!("interrupted {}", task.key)));
            }
            let viewing =
                tasks.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running());
            if tasks.service_board().is_some() && !viewing {
                return tasks.press_on_the_service(&task, true);
            }
            let terminal = tasks
                .terminal_for_mut(task.id)
                .ok_or_else(|| format!("{} has no terminal", task.key))?;
            terminal.session.interrupt();
            Ok(Answer::said(format!("interrupted {}", task.key)))
        })(),
        "stop" => (|| {
            let task = tasks.by_key(argument(0))?;
            if tasks.acp_for(task.id).is_some() {
                tasks.retire_an_acp_agent(task.id);
                return Ok(Answer::said(format!(
                    "{}'s agent was stopped. Its conversation is kept, and play carries it on",
                    task.key
                )));
            }
            let had = tasks.terminals.iter().any(|terminal| terminal.task_id == task.id);
            tasks.terminals.retain(|terminal| terminal.task_id != task.id);
            match had {
                true if tasks.service_board().is_some() => Ok(Answer::said(format!("{}'s terminal was closed in this window. Its agent keeps running on agent-tasks-service", task.key))),
                true => Ok(Answer::said(format!("{}'s terminal was closed", task.key))),
                false => Err(format!("{} has no terminal", task.key)),
            }
        })(),
        _ => return None,
    })
}

/// `task-1771` asks that the Backlog and the Epics views do what the page they are modelled on does —
/// rearrange by dragging, make a sprint, complete one, rename and recolour an epic — and Unluminous's rule
/// is that everything a person can do reaches the same code from the command line. These are that half.
/// A sprint or an epic is named by its **name**, because that is what is on the screen; its id is
/// accepted too, for a board with two sprints called the same thing.
fn sprint_and_epic_commands(
    tasks: &mut AgentTasks,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| plugin_ui::argument(arguments, index).unwrap_or_default();
    let rest = |index: usize| plugin_ui::rest(arguments, index);
    let now = clock::now();
    Some(match command {
        "sprint-assign" => (|| {
            let task = tasks.by_key(argument(0))?;
            let said = rest(1);
            let said = said.trim();
            let sprint = match said.eq_ignore_ascii_case("backlog") || said.is_empty() {
                true => None,
                false => Some(tasks.sprint_named(said)?.id),
            };
            tasks.store()?.set_sprint_of(task.id, sprint, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(match sprint {
                Some(_) => format!("{} is in {}", task.key, said),
                None => format!("{} is in the backlog", task.key),
            }))
        })(),
        "sprint-activate" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            tasks.store()?.make_sprint_active(sprint.id)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is the active sprint", sprint.name)))
        })(),
        "sprint-complete" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            let moved = tasks.store()?.complete_sprint(sprint.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(match moved {
                0 => format!("{} is completed", sprint.name),
                1 => {
                    format!("{} is completed. 1 unfinished ticket went to the backlog", sprint.name)
                }
                many => format!(
                    "{} is completed. {many} unfinished tickets went to the backlog",
                    sprint.name
                ),
            }))
        })(),
        "sprint-rename" => rename_sprint(tasks, arguments),
        "sprint-delete" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            tasks.store()?.delete_sprint(sprint.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is gone. Its tickets are in the backlog", sprint.name)))
        })(),
        "epic-rename" => rename_epic(tasks, arguments),
        // The colour is the **last** word and the epic is everything before it, so an epic whose name
        // has a space in it can be recoloured without knowing its id.
        "epic-colour" | "epic-color" => recolour_epic(tasks, arguments),
        "epic-delete" => (|| {
            let epic = tasks.epic_named(&rest(0))?;
            // **`general` is the one epic that stays**, which is the browser board's own rule and what
            // the Epics view draws — it offers no Delete on that card. Enforced here rather than only
            // there, because a rule a control hides and a command allows is not a rule. Found by the
            // `task-1771` review, which pointed out that renaming it first would have exposed the
            // control anyway.
            if epic.name.eq_ignore_ascii_case("general") {
                return Err(
                    "`general` is the epic every ticket falls back to, so it cannot be deleted"
                        .to_owned(),
                );
            }
            tasks.store()?.delete_epic(epic.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!(
                "{} is gone. Its tickets keep existing with no epic",
                epic.name
            )))
        })(),
        "new-epic" => (|| {
            let name = match arguments.join(" ").trim() {
                "" => format!("Epic {}", tasks.store()?.epics()?.len() + 1),
                said => said.to_owned(),
            };
            // **No colour.** A plugin does not choose one, which is the rule the palette being closed exists
            // for, so an epic is created with none and the store's own default is what draws until somebody
            // sets one. `#2F6BFF` here was the plugin picking a colour.
            let epic = tasks.store()?.create_epic(&name, "")?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} created", epic.name)))
        })(),
        "new-sprint" => (|| {
            let name = match arguments.join(" ").trim() {
                "" => format!("Sprint {}", tasks.store()?.sprints()?.len() + 1),
                said => said.to_owned(),
            };
            let sprint = tasks.store()?.create_sprint(&name, model::SprintStatus::Active, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is the active sprint", sprint.name)))
        })(),
        _ => return None,
    })
}

/// `sprint-rename <sprint> <name>`, where `<sprint>` is the longest prefix of the line that names one
/// — see `split_off_a_name`'s own doc comment for why the longest prefix is the right guess and what an
/// id in front of it settles outright.
fn rename_sprint(tasks: &mut AgentTasks, arguments: &[String]) -> Result<Answer, String> {
    let sprints = tasks.store()?.sprints()?;
    let (sprint, name) = split_off_a_name(arguments, |said| {
        sprints.iter().position(|sprint| sprint.name.eq_ignore_ascii_case(said)).or_else(|| {
            said.parse::<i64>()
                .ok()
                .and_then(|id| sprints.iter().position(|sprint| sprint.id == id))
        })
    })
    .map(|(at, name)| (sprints[at].clone(), name))
    .map_or_else(
        || {
            Err(format!(
                "there is no sprint named at the start of `{}`: this board has {}",
                arguments.join(" "),
                sprints.iter().map(|s| s.name.clone()).collect::<Vec<String>>().join(", ")
            ))
        },
        Ok,
    )?;
    if name.trim().is_empty() {
        return Err("a sprint needs a name: `sprint-rename <sprint> <name>`".to_owned());
    }
    tasks.store()?.rename_sprint(sprint.id, name.trim())?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is now {}", sprint.name, name.trim())))
}

/// `epic-rename <epic> <name>`, the same shape as [`rename_sprint`] over the epics rather than the
/// sprints.
fn rename_epic(tasks: &mut AgentTasks, arguments: &[String]) -> Result<Answer, String> {
    let epics = tasks.store()?.epics()?;
    let (epic, name) = split_off_a_name(arguments, |said| {
        epics.iter().position(|epic| epic.name.eq_ignore_ascii_case(said)).or_else(|| {
            said.parse::<i64>().ok().and_then(|id| epics.iter().position(|epic| epic.id == id))
        })
    })
    .map(|(at, name)| (epics[at].clone(), name))
    .map_or_else(
        || {
            Err(format!(
                "there is no epic named at the start of `{}`: this board has {}",
                arguments.join(" "),
                epics.iter().map(|e| e.name.clone()).collect::<Vec<String>>().join(", ")
            ))
        },
        Ok,
    )?;
    if name.trim().is_empty() {
        return Err("an epic needs a name: `epic-rename <epic> <name>`".to_owned());
    }
    tasks.store()?.edit_epic(epic.id, Some(name.trim()), None)?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is now {}", epic.name, name.trim())))
}

/// `epic-colour <epic> #RRGGBB`. The colour is the **last** word and the epic is everything before it,
/// so an epic whose name has a space in it can be recoloured without knowing its id.
fn recolour_epic(tasks: &mut AgentTasks, arguments: &[String]) -> Result<Answer, String> {
    if arguments.len() < 2 {
        return Err("say which epic and what color: `epic-colour Unluminous #8B6BFF`".to_owned());
    }
    let colour = arguments.last().map(String::as_str).unwrap_or("");
    let named = arguments
        .get(..arguments.len().saturating_sub(1))
        .map(|said| said.join(" "))
        .unwrap_or_default();
    let epic = tasks.epic_named(&named)?;
    // **Any `#RRGGBB` the board's own colour reader accepts.** The seven in `SWATCHES` are what the
    // Epics view offers, because seven swatches are what the browser board offers; they are not a set
    // the column is restricted to, and a refusal that named them as though they were said something
    // the store does not enforce. The refusal names them as the ones on offer.
    if crate::services::plugins::colour(colour).is_none() {
        return Err(format!(
            "`{colour}` is not a color: say `#RRGGBB`. The Epics view offers {}",
            SWATCHES.join(", ")
        ));
    }
    tasks.store()?.edit_epic(epic.id, None, Some(colour))?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is {colour}", epic.name)))
}

/// `supervisor`, and what follows it: the agent itself (`start`, `stop`, `restart`, `send <text>`), the modal
/// (`open`, `close`, `view`, `layout`), its skill file (`skill`, `skill-set`, `skill-reset`) and what it is started
/// on (`endpoint`, `model`, `effort`), or nothing for how it is.
///
/// Every control on the supervisor modal is one of these words, reaching the same `AgentTasks` method the control
/// does (`task-2556`).
///
/// @param tasks - the board
/// @param verb - what to do, empty for the supervisor's state and its last lines
/// @param rest - what follows the verb: the text to send or save, a view, a layout, or a setting's value
fn supervisor(tasks: &mut AgentTasks, verb: &str, rest: &str) -> Result<Answer, String> {
    match verb {
        "start" => tasks.start_the_supervisor(),
        "stop" => Ok(tasks.stop_the_supervisor()),
        "restart" => tasks.restart_the_supervisor(),
        "send" => tasks.send_to_the_supervisor(rest),
        "open" => {
            tasks.supervisor_open = true;
            Ok(Answer::said("the supervisor modal is open"))
        }
        "close" => {
            tasks.supervisor_open = false;
            Ok(Answer::said("the supervisor modal is closed"))
        }
        "view" => supervisor_view(tasks, rest),
        "layout" => supervisor_layout(tasks, rest),
        "skill" => Ok(supervisor_skill(tasks)),
        "skill-set" => match rest.trim().strip_prefix("--file ") {
            Some(path) => {
                let text = std::fs::read_to_string(path.trim())
                    .map_err(|problem| format!("{} could not be read: {problem}", path.trim()))?;
                tasks.save_the_supervisor_skill(&text)
            }
            None => tasks.save_the_supervisor_skill(rest),
        },
        "skill-reset" => tasks.reset_the_supervisor_skill(),
        // The modal's three buttons about the editor it holds, which act on the window's tab (`task-2556`).
        "skill-save" => {
            let asked = tasks.save_the_supervisor_skill_in_the_editor();
            tasks.asking.push(asked);
            Ok(Answer::said("the skill in the modal's editor is being saved and applied"))
        }
        "skill-revert" => {
            let asked = tasks.revert_the_supervisor_skill();
            tasks.asking.push(asked);
            Ok(Answer::said("the unsaved changes in the modal's editor are being thrown away"))
        }
        "skill-open" => {
            let path = tasks.ensure_the_supervisor_skill_file()?;
            tasks.supervisor_open = false;
            tasks.asking.push(Request::OpenFile(path.clone()));
            Ok(Answer::said(format!("{} opens in a tab", path.display())))
        }
        "endpoint" | "model" | "effort" => supervisor_setting(tasks, verb, rest),
        "" | "status" => {
            let running = tasks.supervisor_is_running();
            let screen = tasks.supervisor_screen(TAIL_LINES).unwrap_or_default();
            let mut value = tasks.supervisor_settings_json();
            value["running"] = json!(running);
            value["open"] = json!(tasks.supervisor_open);
            value["view"] = json!(tasks.supervisor_view.name());
            value["skill"] = json!(tasks.supervisor_skill_path().display().to_string());
            // Where the Supervisor Skill view's editor was drawn, in the modal's own points.
            value["editorArea"] = json!(tasks
                .supervisor_editor_area
                .map(|area| [area.min.x, area.min.y, area.width(), area.height()]));
            value["screen"] = json!(screen);
            Ok(Answer::said(match running {
                true => "the supervisor is running",
                false => "the supervisor is not running",
            })
            .with(value))
        }
        other => Err(format!(
            "`supervisor {other}` is not something the supervisor does: start, stop, restart, send <text>, open, \
             close, view, layout, skill, skill-set <text>, skill-save, skill-revert, skill-open, skill-reset, \
             endpoint, model or effort"
        )),
    }
}

/// `supervisor view terminal|skill|settings`, which opens the modal on that view, or says which it shows.
fn supervisor_view(tasks: &mut AgentTasks, rest: &str) -> Result<Answer, String> {
    if rest.trim().is_empty() {
        return Ok(Answer::said(format!(
            "the supervisor modal shows {}",
            tasks.supervisor_view.name()
        ))
        .with(json!({ "view": tasks.supervisor_view.name() })));
    }
    let view = SupervisorView::parse(rest).ok_or_else(|| {
        format!(
            "`{}` is not a view of the supervisor modal: terminal, skill or settings",
            rest.trim()
        )
    })?;
    tasks.supervisor_view = view;
    tasks.supervisor_open = true;
    Ok(Answer::said(format!("the supervisor modal shows {}", view.name()))
        .with(json!({ "view": view.name() })))
}

/// `supervisor layout edit|split|preview`, how the Skill view lays the file out, or which it is.
fn supervisor_layout(tasks: &mut AgentTasks, rest: &str) -> Result<Answer, String> {
    if !rest.trim().is_empty() {
        tasks.supervisor_skill.layout = SkillLayout::parse(rest)
            .ok_or_else(|| format!("`{}` is not a layout: edit, split or preview", rest.trim()))?;
    }
    let layout = tasks.supervisor_skill.layout.name();
    Ok(Answer::said(format!("the skill is shown as {layout}")).with(json!({ "layout": layout })))
}

/// `supervisor skill`: the file, what it says, and whether a draft in the modal has not been saved.
fn supervisor_skill(tasks: &mut AgentTasks) -> Answer {
    let path = tasks.supervisor_skill_path();
    let text = tasks.read_the_supervisor_skill();
    let default = text == crate::services::agent_tasks::default_skill();
    let said = match default {
        true => format!("the supervisor follows the shipped skill, at {}", path.display()),
        false => format!("the supervisor follows the skill saved at {}", path.display()),
    };
    Answer::said(said).with(json!({
        "path": path.display().to_string(),
        "exists": path.exists(),
        "default": default,
        "unsaved": tasks.supervisor_skill.unsaved(),
        "text": text,
    }))
}

/// `supervisor endpoint|model|effort [value|default]`: sets one, or says all three when given nothing.
fn supervisor_setting(tasks: &mut AgentTasks, which: &str, rest: &str) -> Result<Answer, String> {
    let value = rest.trim();
    if value.is_empty() {
        let settings = tasks.supervisor_settings_json();
        let said = settings[which].as_str().unwrap_or("its default").to_owned();
        return Ok(Answer::said(format!("the supervisor's {which} is {said}")).with(settings));
    }
    match which {
        "endpoint" => tasks.set_the_supervisor_endpoint(Some(value)),
        "model" => tasks.set_the_supervisor_model(Some(value)),
        _ => tasks.set_the_supervisor_effort(Some(value)),
    }
}

/// The id of the service project a person or an agent named, by its id, its name or its folder.
/// @param tasks - the board, which must be agent-tasks-service's
/// @param named - what was typed
fn service_project(tasks: &AgentTasks, named: &str) -> Result<String, String> {
    let service = tasks
        .service_board()
        .ok_or_else(|| "this board is not agent-tasks-service's".to_owned())?;
    service.project_id_for(named).ok_or_else(|| {
        let ids: Vec<String> = service.projects().into_iter().map(|project| project.id).collect();
        format!(
            "`{named}` is not a project on agent-tasks-service. Use `none` or one of: {}",
            ids.join(", ")
        )
    })
}

/// `projects`: every project a ticket's `Project` field offers, as (value, words), and the projects folder when the
/// board is agent-tasks-service's.
/// @param tasks - the board
fn projects_answer(tasks: &AgentTasks) -> Answer {
    let rows = tasks.project_choices(None);
    let listed: Vec<serde_json::Value> =
        rows.iter().map(|(value, words)| json!({ "project": value, "name": words })).collect();
    let root = tasks.service_board().and_then(|service| service.projects_root().ok().flatten());
    let place = match &root {
        Some(root) => format!(", and a ticket with no project runs in {root}"),
        None => String::new(),
    };
    Answer::said(format!("{} projects{place}", rows.len()))
        .with(json!({ "projects": listed, "root": root }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::plugin_ui::Context;

    /// A board in memory, with nothing on disk and nothing running.
    ///
    /// `AgentTasks::open` with an empty context makes its store in memory, which is what
    /// `the_schedule_table_is_still_read...` in `mod.rs` already relies on. Nothing here starts an
    /// agent: the verbs that would are named in the last test and driven only far enough to be
    /// refused for the right reason.
    fn board() -> AgentTasks {
        let mut board = AgentTasks::new();
        board.open(&Context::default()).expect("a board with no settings folder opens in memory");
        board
    }

    /// The key of the ticket a verb just made, out of its answer.
    fn key(answer: &Answer) -> String {
        answer.value["task"]
            .as_str()
            .unwrap_or_else(|| panic!("no task in {}", answer.value))
            .to_owned()
    }

    fn did(board: &mut AgentTasks, command: &str, arguments: &[&str]) -> Answer {
        let words: Vec<String> = arguments.iter().map(|word| (*word).to_owned()).collect();
        run(board, command, &words)
            .unwrap_or_else(|problem| panic!("`{command}` was refused: {problem}"))
    }

    /// `+ Add Task` sends `new-task` with nothing after it, and that is the one case that opens the modal: the
    /// ticket has no title yet and the modal is where one is typed.
    #[test]
    fn a_ticket_with_no_title_opens_in_the_modal_and_one_with_a_title_does_not() {
        let mut board = board();
        let made = did(&mut board, "new-task", &[]);
        assert_eq!(made.value["opened"], true);
        assert!(board.modal_open, "the empty ticket is in front of somebody to be filled in");
        assert!(board.detail().is_new);
        did(&mut board, "close", &[]);
        let made = did(&mut board, "new-task", &["Made", "by", "an", "agent"]);
        assert_eq!(made.value["opened"], false);
        assert!(!board.modal_open);
    }

    /// `task-2302`: *"whatever the settings have for agent tasks should be the default that tasks are assigned
    /// to. Eg if Pi is my config, that should be the default when I create a task."* A ticket made by `+ Add Task`
    /// and one an agent made with a title are both given the endpoint the board's settings name, and with no
    /// endpoint named, the agent they name.
    #[test]
    fn a_new_ticket_is_given_the_agent_the_boards_settings_name() {
        let mut board = board();
        board.endpoints = unluminous_chat::Provider::defaults();
        board.configuration.endpoint = Some("pi".to_owned());
        for words in [&[][..], &["Made", "by", "an", "agent"][..]] {
            let made = key(&did(&mut board, "new-task", words));
            let ticket = board.by_key(&made).expect("the ticket");
            assert_eq!(ticket.assignee, model::Assignee::Pi, "{made}");
            assert_eq!(ticket.endpoint.as_deref(), Some("pi"), "{made}");
            did(&mut board, "close", &[]);
        }
        board.configuration.endpoint = None;
        board.configuration.agent = model::Assignee::Pi;
        let made = key(&did(&mut board, "new-task", &["no", "endpoint", "named"]));
        assert_eq!(board.by_key(&made).expect("the ticket").assignee, model::Assignee::Pi);
    }

    /// `task-2302`: the board's endpoint changed on disk while the board is open, which is what
    /// `settings set plugins.agent-tasks.endpoint pi` and another window's Settings page both do, is the
    /// default of the next ticket. An open board read its settings once and went on giving new tickets the
    /// agent it read then.
    #[test]
    fn a_setting_written_while_the_board_is_open_is_the_next_tickets_default() {
        let folder =
            std::env::temp_dir().join(format!("unluminous-board-follows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let mut board = AgentTasks::new();
        let context = Context {
            folder: Some(folder.clone()),
            endpoints: unluminous_chat::Provider::defaults(),
            ..Context::default()
        };
        board.open(&context).expect("a board in the folder");
        let first = key(&did(&mut board, "new-task", &["before"]));
        assert_eq!(board.by_key(&first).expect("a ticket").assignee, model::Assignee::Claude);
        let mut written = super::super::configuration::Configuration::read(&folder);
        written.endpoint = Some("pi".to_owned());
        written.write(&folder).expect("written by somebody else");
        let next = key(&did(&mut board, "new-task", &["after"]));
        let ticket = board.by_key(&next).expect("a ticket");
        assert_eq!(ticket.assignee, model::Assignee::Pi);
        assert_eq!(ticket.endpoint.as_deref(), Some("pi"));
        drop(board);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A ticket is made, changed, given a todo and a comment, and deleted, through the one path.
    ///
    /// **`task-1984` S18.** This file is 872 lines with no test in it. `mod.rs`'s
    /// `every_command_it_lists_is_a_command_it_answers` drives every verb with **no arguments**, so
    /// what it catches is a verb that reaches none of the seven groups -- and what nothing catches is
    /// a verb that reaches its group and does the wrong thing. That is what this is: the ordinary
    /// life of a ticket, driven the way `unluminous-cli plugins run agent-tasks` drives it, with the
    /// board read back after every step.
    #[test]
    fn a_ticket_can_be_made_changed_and_deleted_through_the_commands() {
        let mut board = board();
        let made = did(&mut board, "new-task", &["a", "ticket", "to", "drive"]);
        let ticket = key(&made);
        assert!(!ticket.is_empty(), "the answer names the ticket it made: {}", made.value);
        // `task-2193`: a ticket with a title is made without the modal opening over somebody's window.
        assert!(!board.modal_open, "a ticket made with a title does not open the modal");
        assert_eq!(made.value["opened"], false);

        let read = did(&mut board, "task", &[&ticket]);
        assert_eq!(read.value["task"]["title"], "a ticket to drive");
        assert_eq!(read.value["task"]["status"], "new", "a new ticket starts in New");

        // And its description is written by its own verb, line breaks and all, and leaves the title alone —
        // which is what an agent reached into the database for when there was no such verb.
        did(&mut board, "describe", &[&ticket, "## Why\nBecause.\n\n- one\n- two"]);
        let read = did(&mut board, "task", &[&ticket]);
        assert_eq!(read.value["description"], "## Why\nBecause.\n\n- one\n- two");
        assert_eq!(read.value["task"]["title"], "a ticket to drive");

        did(&mut board, "edit-task", &[&ticket, "a", "better", "title"]);
        did(&mut board, "priority", &[&ticket, "high"]);
        did(&mut board, "assign", &[&ticket, "claude"]);
        did(&mut board, "move-task", &[&ticket, "in_progress"]);
        let read = did(&mut board, "task", &[&ticket]);
        assert_eq!(read.value["task"]["title"], "a better title");
        assert_eq!(read.value["task"]["priority"], "high");
        assert_eq!(read.value["task"]["assignee"], "claude");
        assert_eq!(read.value["task"]["status"], "in_progress");

        did(&mut board, "todo-add", &[&ticket, "the", "first", "thing"]);
        did(&mut board, "todo-add", &[&ticket, "the", "second", "thing"]);
        did(&mut board, "todo-done", &[&ticket, "1"]);
        let read = did(&mut board, "task", &[&ticket]);
        let todos = read.value["todos"].as_array().expect("todos").clone();
        assert_eq!(todos.len(), 2, "both are there: {}", read.value);
        assert_eq!(todos[0]["done"], true, "the first is ticked");
        assert_eq!(todos[1]["done"], false, "and the second is not");

        did(&mut board, "comment", &[&ticket, "a", "note", "on", "it"]);
        let read = did(&mut board, "task", &[&ticket]);
        let comments = read.value["comments"].as_array().expect("comments").clone();
        assert_eq!(comments.len(), 1, "{}", read.value);

        did(&mut board, "delete-task", &[&ticket]);
        assert!(
            run(&mut board, "task", std::slice::from_ref(&ticket)).is_err(),
            "a deleted ticket is not there to read"
        );
    }

    /// A verb that names a ticket that is not there is refused, and the refusal names it.
    ///
    /// `task-1984` S18. Every one of these reaches a real handler, so this is the half the dispatch
    /// test in `mod.rs` cannot see: it drives each with no arguments and takes any refusal as an
    /// answer.
    #[test]
    fn a_verb_about_a_ticket_that_is_not_there_says_which_ticket() {
        let mut board = board();
        for (command, arguments) in [
            ("task", vec!["task-9999"]),
            ("edit-task", vec!["task-9999", "new", "title"]),
            ("move-task", vec!["task-9999", "done"]),
            ("priority", vec!["task-9999", "low"]),
            ("todo-add", vec!["task-9999", "something"]),
            ("comment", vec!["task-9999", "something"]),
            ("delete-task", vec!["task-9999"]),
        ] {
            let words: Vec<String> = arguments.iter().map(|word| (*word).to_owned()).collect();
            let problem = run(&mut board, command, &words)
                .expect_err(&format!("`{command}` answered about a ticket that is not there"));
            assert!(
                problem.contains("task-9999"),
                "`{command}` refused without naming the ticket: {problem}"
            );
        }
    }

    /// A value a verb has a fixed list for is refused with the list rather than silently taken.
    ///
    /// `task-1984` S18, and it is the rule `language.renders`, `run.project` and `debug.adapter`
    /// all keep: a name this version has not got is refused with what it does have.
    #[test]
    fn a_value_outside_a_fixed_list_is_refused_with_the_list() {
        let mut board = board();
        let ticket = key(&did(&mut board, "new-task", &["one", "to", "refuse", "about"]));
        for (command, bad) in
            [("priority", "urgent"), ("assign", "nobody"), ("move-task", "sideways")]
        {
            let problem = run(&mut board, command, &[ticket.clone(), bad.to_owned()])
                .expect_err(&format!("`{command} {bad}` was taken"));
            assert!(
                problem.len() > bad.len(),
                "`{command}` refused `{bad}` without saying what it does take: {problem}"
            );
        }
    }

    /// Every verb the plugin lists says something about itself, and no two share a name.
    ///
    /// `task-1984` S18. The list is what `plugins show agent-tasks` prints and what an agent reads
    /// to decide what to call, so a repeated name is one of them nobody can reach.
    #[test]
    fn every_listed_verb_is_named_once_and_says_what_it_does() {
        let mut seen = std::collections::HashSet::new();
        for (name, summary) in LIST {
            assert!(seen.insert(*name), "{name} is listed twice");
            assert!(!summary.trim().is_empty(), "{name} says nothing about itself");
            assert!(
                summary.trim_end().ends_with('.'),
                "{name}'s summary is a sentence and ends with a stop: {summary:?}"
            );
        }
    }

    /// `task-2261`: an agent moving its own ticket to Agent Done with todos open is told which ones, and nobody
    /// else is refused.
    #[test]
    fn an_agent_is_refused_agent_done_while_its_todos_are_open() {
        let todo = |text: &str, done: bool| crate::services::agent_tasks::model::Todo {
            id: 0,
            task_id: 1,
            text: text.to_owned(),
            done,
            position: 0,
            created_at: String::new(),
        };
        let todos = [todo("write it", true), todo("test it", false), todo("release it", false)];
        let refusal = open_todos_refusal("task-9", &todos, true, false).expect("refused");
        assert!(refusal.contains("2 todos not ticked"), "{refusal}");
        assert!(refusal.contains("2. test it") && refusal.contains("3. release it"), "{refusal}");
        assert!(
            refusal.contains("todo-done task-9 <n>") && refusal.contains("anyway"),
            "{refusal}"
        );
        assert!(open_todos_refusal("task-9", &todos, true, true).is_none(), "anyway moves it");
        assert!(
            open_todos_refusal("task-9", &todos, false, false).is_none(),
            "nobody's agent is running"
        );
        assert!(open_todos_refusal("task-9", &[todo("done", true)], true, false).is_none());
        assert!(open_todos_refusal("task-9", &[], true, false).is_none());
    }

    /// `task-2261`: the agent section's tab and the fields card have commands, as every control does.
    #[test]
    fn the_agent_tab_and_the_fields_card_are_set_by_commands() {
        let mut board = board();
        assert_eq!(did(&mut board, "agent-tab", &["terminal"]).value["tab"], "terminal");
        assert_eq!(board.agent_tab, Some(super::super::ticket_chat::AgentTab::Terminal));
        assert_eq!(did(&mut board, "agent-tab", &[]).value["tab"], "terminal");
        assert!(run(&mut board, "agent-tab", &["both".to_owned()]).is_err());
        assert_eq!(did(&mut board, "fold", &["fields", "shut"]).value["fields"], false);
        assert!(board.fields_shut);
        assert_eq!(did(&mut board, "fold", &["fields", "open"]).value["fields"], true);
        let ticket = key(&did(&mut board, "new-task", &["no", "agent", "yet"]));
        let problem = run(&mut board, "chat", &[ticket]).expect_err("no conversation yet");
        assert!(problem.contains("no conversation"), "{problem}");
    }
}
