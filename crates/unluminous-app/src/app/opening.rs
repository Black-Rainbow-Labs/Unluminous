//! Opening, saving, closing, moving and throwing away a file.
//!
//! A file that moves takes the code that names it with it, which is `services::file_move` and the one
//! rule it keeps: work out what the written text will mean **after** the move, and if that is not
//! what it means now, rewrite it. An open file is edited as a document and left unsaved; a closed one
//! is read, checked and written once.

use std::path::{Path, PathBuf};

use unluminous_core::{Command, Document};

use crate::services::file_kind;
use crate::services::file_move;
use crate::services::file_tree::FileTree;
use crate::services::imports;
use crate::services::recycle;

use crate::app::files;
use crate::app::{move_the_bytes, write_the_edits, Focus, UnluminousApp, ViewMode};

/// How often a window asks whether another window has changed the recent projects. See
/// [`UnluminousApp::keep_the_recent_projects_current`].
const RECENT_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

impl UnluminousApp {
    /// Show `folder` in the explorer, and remember it as a recent project.
    ///
    /// What was open in the project being left is written down first, because after this the window no
    /// longer knows which project its tabs belonged to. What the *new* project had open is deliberately
    /// not restored here: this is also the path `Open File` takes when the file chosen is outside the
    /// folder that is open, and quietly closing somebody's tabs and opening a different set because they
    /// opened one file elsewhere would be a surprise. A project's state is restored when a window opens
    /// on it, which is what `File -> Open Folder` now does.
    pub fn open_folder(&mut self, folder: &Path) {
        // A window that was waiting for a project has one now, whichever way it arrived. `task-2305`.
        self.waiting_for_a_project = false;
        self.remember_the_project(None);
        self.tree = FileTree::new(folder);
        // A fresh tree knows nothing of the settings, and the folder it has just read may be a
        // different repository with a different `.gitignore`.
        self.tree.set_exclude(&self.settings.exclude);
        self.filter.clear();
        self.explorer_visible = true;
        self.terminal.tabs.settings.working_directory = Some(folder.to_path_buf());
        if let Some(store) = &self.store {
            store.remember_project(folder);
            self.recent = store.recent_projects();
        }
        // The second folder may be a different repository, or none at all.
        self.open_repository();
    }

    /// Open `folder` in a window of its own, and put it at the top of this window's recent projects.
    ///
    /// `task-2198`: *"Open Recent projects seems to not be updating, and projects aren't showing up after I've
    /// opened them."* A project opened from here starts a second process, and that process is what wrote the
    /// folder into the recent list, a moment later and in a file this window had read once at startup. So the
    /// window that did the opening never listed the project it had just opened. It is written down here, by
    /// the window that asked, before the other one has started. The new window writes it again when it loads,
    /// which leaves the list exactly the same.
    ///
    /// Only if a second process cannot be started does the folder take this window, which is better than the
    /// entry doing nothing at all.
    pub fn open_a_project_window(&mut self, folder: &Path) {
        // A window that has no project yet takes the one chosen as its first, which may wait for setup to
        // finish and replaces this window rather than adding one beside it (`task-2305`).
        if self.waiting_for_a_project {
            self.choose_the_first_project(folder);
            return;
        }
        if let Some(store) = &self.store {
            store.remember_project(folder);
            self.recent = store.recent_projects();
            self.recent_checked = None;
        }
        if crate::services::launcher::open_window(folder).is_none() {
            self.open_folder(folder);
        }
    }

    /// Open what the operating system asked this window to open, which on macOS is the files Finder hands over
    /// (`task-2270`, `services::opened_by_the_system`).
    ///
    /// A folder opens in a window of its own, which is `Open Folder`. A file opens in a tab of this window, or, in a
    /// window still waiting for a project, the way `unluminous <file>` opens one: in a window on the file's folder,
    /// which then replaces this one.
    pub(crate) fn open_what_the_system_handed_over(&mut self, ctx: &egui::Context) {
        for path in crate::services::opened_by_the_system::take_for_the_window() {
            if path.is_dir() {
                self.open_a_project_window(&path);
                continue;
            }
            if self.waiting_for_a_project && crate::services::launcher::open_window(&path).is_some()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                continue;
            }
            if let Err(problem) = self.open_path_permanently(&path) {
                self.message = Some(problem);
            }
        }
    }

    /// Read the recent projects again when another window has changed them.
    ///
    /// The other half of [`Self::open_a_project_window`]: every Unluminous window is a process of its own and
    /// they share one list on disk, so a project opened in any of them has to reach the `Recent Projects`
    /// menu of all of them. The file's modified time is asked at most once every [`RECENT_CHECK`], and the
    /// list is read only when it moved. A window that is not drawing a frame asks nothing, so an idle window
    /// still costs nothing.
    pub fn keep_the_recent_projects_current(&mut self) {
        let Some(store) = &self.store else { return };
        let now = std::time::Instant::now();
        if let Some((at, _)) = self.recent_checked {
            if now.duration_since(at) < RECENT_CHECK {
                return;
            }
        }
        let modified = std::fs::metadata(store.recent_path()).and_then(|meta| meta.modified()).ok();
        let moved = match self.recent_checked {
            Some((_, was)) => was != modified,
            None => true,
        };
        if moved {
            self.recent = store.recent_projects();
        }
        self.recent_checked = Some((now, modified));
    }

    /// Open a file into the tab that a single click reuses.
    ///
    /// Any file holding text opens. A `.md` file is Markdown, which means the preview button does
    /// something with it; everything else opens as plain text, which is what
    /// `tasks/improvements.md` asks for.
    pub fn open_path(&mut self, path: &Path) -> Result<(), String> {
        self.open_path_in_tab(path, false)
    }

    /// Open a file in a tab of its own, which is what a double click in the explorer does.
    pub fn open_path_permanently(&mut self, path: &Path) -> Result<(), String> {
        self.open_path_in_tab(path, true)
    }

    /// The one place a file is loaded, whether it is text or a picture. `permanent` decides whether it
    /// takes a tab of its own or reuses the transient one; [`files::OpenFiles::open`] decides what that
    /// means.
    ///
    /// **It answers whether the file opened**, and `task-1804` §7.2 is why. It used to set
    /// `self.message` and return, which is a good answer for a person -- the reason is in the status
    /// bar in front of them -- and no answer at all for the command line, which built its reply
    /// without asking whether the tab was there: `tab open` on a file that could not be decoded
    /// replied `ok: true`, `tab: 0`, exit 0, and every step after it operated on whatever had been
    /// open before. For an agent that is the worst shape a fault can have, because the product's
    /// argument is that these answers can be trusted.
    ///
    /// The message is still set, because the person at the window still needs it. What is added is
    /// that the reason is *returned* as well, so a caller can tell.
    pub(crate) fn open_path_in_tab(&mut self, path: &Path, permanent: bool) -> Result<(), String> {
        self.open_path_in_tab_as(path, permanent, false)
    }

    /// Open a file as text, whatever else the window would have done with it.
    ///
    /// What `Open Source` on a design's toolbar is: a design opens as a design tab, and the person who wants
    /// its HTML asks for it by this. `task-2254`.
    pub(crate) fn open_a_file_as_text(&mut self, path: &Path) -> Result<(), String> {
        self.open_path_in_tab_as(path, true, true)
    }

    /// [`Self::open_path_in_tab`], with a way to skip the one question that sends a design to its own tab.
    fn open_path_in_tab_as(
        &mut self,
        path: &Path,
        permanent: bool,
        as_text: bool,
    ) -> Result<(), String> {
        let opened = self.open_path_without_showing_the_editing_area(path, permanent, as_text);
        if opened.is_ok() {
            match self.files.home_of(self.files.active_index()) {
                files::Home::Node(node) => self.show_the_node_a_tab_is_on(node),
                files::Home::Pane(_) => self.show_the_editing_area_for_a_tab(),
                // A file opened from anywhere else while the supervisor modal's editor holds it leaves the modal for
                // a pane, because a file is in one place. `task-2556`.
                files::Home::Modal => {
                    if let Some(moved) = self.files.move_out_of_the_modal() {
                        self.files.show(moved);
                    }
                    self.modal_editor_has_the_keyboard = false;
                    self.focus = Focus::Editor;
                    self.show_the_editing_area_for_a_tab();
                }
            }
        }
        opened
    }

    /// **A file already open on a File Editor node is shown on that node.** `tab open` of such a file
    /// answered "Opened ... in tab 3" while the canvas was put away, and nothing on the screen changed,
    /// because the tab it showed lives on the node rather than in a pane.
    fn show_the_node_a_tab_is_on(&mut self, node: u64) {
        if !self.realm.visible {
            self.show_a_panel(crate::app::dock::Panel::Realm, true);
        }
        self.realm.realm.choose(Some(node));
        self.take_the_keyboard_for_the_realm();
    }

    /// Open a file into a tab and leave the editing area as it is.
    ///
    /// What a canvas node opens a file through: the tab is moved onto the node straight afterwards, so
    /// bringing a hidden editing area back for it showed an empty editing area beside the canvas.
    /// `task-2294`.
    pub(crate) fn open_path_without_showing_the_editing_area(
        &mut self,
        path: &Path,
        permanent: bool,
        as_text: bool,
    ) -> Result<(), String> {
        let opened = self.load_a_path_into_a_tab(path, permanent, as_text);
        if opened.is_ok() {
            // The kind of file, from `file_kind`'s closed list, and never its name. `task-2271`.
            crate::services::telemetry::note(
                crate::services::telemetry::Category::File,
                crate::services::file_kind::kind_name(Some(path)),
            );
        }
        opened
    }

    /// The loading half of [`Self::open_path_in_tab_as`], which is everything but making sure the tab can be
    /// seen.
    fn load_a_path_into_a_tab(
        &mut self,
        path: &Path,
        permanent: bool,
        as_text: bool,
    ) -> Result<(), String> {
        // **A file in the designs folder opens in a tab of the Designer pane**, when the Designer is on.
        // `task-2254`, `task-2260`.
        if !as_text {
            if let Some(design) = self.the_design_a_file_is(path) {
                return self.open_a_design_in_the_pane(&design);
            }
        }
        // **A file a ui plugin claims opens where that plugin draws it**, before it is asked whether it is
        // text. `task-2202`: a `.realm` file opens in the Realm panel, on that realm, rather than as the
        // `name = value` lines it is made of. `tab open`, a double click in the explorer, `Go to File` and a
        // drop all come through here, so they all do the same.
        if self.plugins.opens_elsewhere(path) == Some("realm") {
            let relative = crate::services::project_state::relative(self.tree.root(), path);
            return self.open_a_realm_in_a_tab(&relative);
        }
        // A file a plugin draws in a tab of its own, such as a workbook (`task-2338`) or a Word document
        // (`task-2341`).
        if !as_text {
            if let Some((plugin, provider)) = self.plugin_that_draws(path) {
                return self.open_a_file_in_a_plugin_tab(&plugin, &provider, path);
            }
        }
        // **A file that exists and cannot be shown opens a tab that says so** (`task-2270`), rather than being
        // refused with a line in the status bar. One already open is shown again.
        if let Err(refusal) = file_kind::openable(path) {
            if !path.is_file() {
                let reason = format!("{}: {}", path.display(), refusal.reason());
                self.message = Some(reason.clone());
                return Err(reason);
            }
            // A file type a plugin that is switched off would open says so, and which plugin. `task-2338`.
            if let Some(off) = self.plugin_that_would_draw(path) {
                return self.open_an_unrenderable_file(path, &off, permanent);
            }
            return self.open_an_unrenderable_file(path, refusal.reason(), permanent);
        }
        // A file that is already open is shown rather than read from disk again, so switching back
        // to a tab does not throw away what has been typed into it.
        if let Some(index) = self.files.index_of(path) {
            self.show_tab(index);
            if permanent {
                self.files.make_permanent(index);
            }
            return Ok(());
        }
        // A notebook is text in a tab, with its outputs beside the text. `task-2220`.
        if crate::app::notebook_files::is_notebook(path) {
            return self.open_a_notebook(path, permanent);
        }
        // A picture is a tab of its own kind. It is read here rather than in `files`, so that the one
        // place a file is opened stays the one place a file is opened.
        if file_kind::is_image(path) {
            self.files.open_file(files::OpenFile::picture(path), permanent);
            self.message = None;
            self.forget_layout();
            return Ok(());
        }
        match Document::open(path) {
            Ok(mut document) => {
                document.apply(Command::MoveDocumentStart { extend: false });
                self.files.open(document, permanent);
                let change = self.settings.as_style_change();
                self.document_mut().set_base_style(change);
                // Whatever was marked in this file last time. The document clamps the ranges to the
                // text it has just read, so a file that changed on the disk since is a mark in the
                // wrong place rather than a range past the end of the rope.
                if let Some(marks) = self.marks.highlights(path).cloned() {
                    self.document_mut().set_highlights(marks);
                }
                // And wherever it was to stop. The document clamps these too, so a file rewritten
                // outside Unluminous gives a dot on the wrong line — which the adapter's `verified`
                // answer then says so about — rather than a panic in the layout engine.
                if let Some(breakpoints) = self.breakpoints.breakpoints(path).cloned() {
                    self.document_mut().set_breakpoints(breakpoints);
                }
                let revision = self.document().revision();
                self.files.active_mut().marked_revision = Some(revision);
                self.files.active_mut().breakpoints_at = Some(revision);
                // What the file looked like at the moment it was read, so a later read can tell that
                // something else has changed it since.
                self.files.active_mut().note_what_is_on_disk();
                self.message = None;
                // A file that is not Markdown has nothing to preview, so the raw source is shown. A file with a
                // preview opens in the mode last chosen for one (`task-2405`).
                let mode = match file_kind::preview_applies(Some(path)) {
                    true => self.remembered_view_mode(),
                    false => ViewMode::Raw,
                };
                self.files.active_mut().view_mode = mode;
                // The new document counts its revisions from the beginning, so what was laid out for
                // the last one has to be thrown away rather than compared against.
                self.forget_layout();
                Ok(())
            }
            // A file that exists and could not be read as text opens the tab that says so (`task-2270`). Nothing
            // that was open is thrown away.
            Err(error) if path.is_file() => {
                eprintln!("Unluminous could not open {}: {error}", path.display());
                self.open_an_unrenderable_file(path, &error.to_string(), permanent)
            }
            Err(error) => {
                // Nothing is thrown away: the document that was open stays open, and the reason is said in
                // the status bar rather than only on the error output.
                let reason = format!("Unluminous could not open {}: {error}", path.display());
                self.message = Some(reason.clone());
                eprintln!("{reason}");
                Err(reason)
            }
        }
    }

    /// Open a tab for a file Unluminous cannot show, saying why, or show the one already open. `task-2270`.
    fn open_an_unrenderable_file(
        &mut self,
        path: &Path,
        reason: &str,
        permanent: bool,
    ) -> Result<(), String> {
        if let Some(index) = self.files.index_of(path) {
            self.show_tab(index);
            return Ok(());
        }
        self.files.open_file(files::OpenFile::unrenderable(path, reason), permanent);
        self.message = None;
        self.forget_layout();
        Ok(())
    }

    /// Open a file at a match found by `Find in Files`, with the match itself selected.
    ///
    /// Selecting it rather than only putting the caret there is what the ticket asks for when it
    /// says the result should highlight the matching spot in the document: a selection is how a
    /// document shows a piece of itself, and it is the same highlight a search inside a file leaves.
    pub(crate) fn open_the_match(&mut self, path: &Path, range: std::ops::Range<usize>) {
        // A tab of its own, because choosing a line out of a list of matches is not glancing.
        if self.open_path_permanently(path).is_err() {
            return; // it would not open, and `open_path_permanently` has already said why
        }
        // The offsets came from the file on disk. A tab that was already open and has been edited
        // since is a different text, so a range that runs past its end is left alone rather than
        // selecting the wrong thing.
        let length = self.document().text().len_bytes();
        if range.end > length {
            self.message = Some(format!(
                "{} has changed since it was searched, so the match could not be shown.",
                path.display()
            ));
            return;
        }
        self.document_mut().apply(Command::PlaceCaret { offset: range.start, extend: false });
        self.document_mut().apply(Command::PlaceCaret { offset: range.end, extend: true });
        // The file is nearly always taller than the editing area, so the match has to be scrolled to
        // as well as selected.
        self.reveal_caret = true;
        self.focus = Focus::Editor;
    }

    /// Throw a file or a folder away, and tidy up after it.
    ///
    /// Every tab on the file — or on anything under the folder — is closed **without** the save
    /// `close_tab` does, because writing a file in order to throw it away is not a thing to do. The
    /// project's marks for those paths go with them, and the index is told the project changed.
    pub fn delete_path(&mut self, path: &Path) {
        self.a_realm_file_is_going(path);
        match recycle::delete(path) {
            Ok(()) => {
                let gone: Vec<PathBuf> = self
                    .files
                    .paths()
                    .into_iter()
                    .filter(|open| open == path || open.starts_with(path))
                    .collect();
                for open in &gone {
                    if let Some(index) = self.files.index_of(open) {
                        self.close_tab_without_saving(index);
                    }
                    self.marks.forget(open);
                }
                if self.selected.as_deref() == Some(path) {
                    self.selected = path.parent().map(Path::to_path_buf);
                }
                self.a_realm_file_went(path);
                self.tree.reload();
                self.the_project_changed_on_disk();
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                self.message = Some(format!("Deleted {name} to {}", recycle::destination().name()));
            }
            Err(problem) => {
                self.message =
                    Some(format!("Unluminous could not delete {}: {problem}", path.display()))
            }
        }
    }

    /// Move a file or a folder, and take the code that names it with it.
    ///
    /// `to` is where the thing itself lands, not the folder it was dropped into, because a name
    /// already taken in the destination has to be settled before anything is planned.
    ///
    /// The order matters. The plan is worked out **first**, against the project as it is, because
    /// every specifier in it is resolved against files that are still where they were. Then the
    /// bytes move. Then the edits are applied, following `task-1675`'s ownership rule: an open file
    /// is edited as a document and left modified, and a closed file is read, checked and written
    /// once.
    pub fn move_path(&mut self, from: &Path, to: &Path, refactor: bool) -> bool {
        if from == to {
            return false;
        }
        if to.exists() {
            self.message = Some(format!("{} is already there", to.display()));
            return false;
        }
        let plan = match refactor {
            true => self.plan_a_move(from, to),
            false => file_move::Plan::default(),
        };
        if let Some(folder) = to.parent() {
            if let Err(problem) = std::fs::create_dir_all(folder) {
                self.message =
                    Some(format!("Unluminous could not make {}: {problem}", folder.display()));
                return false;
            }
        }
        if let Err(problem) = move_the_bytes(from, to) {
            self.message = Some(format!("Unluminous could not move {}: {problem}", from.display()));
            return false;
        }
        // The tabs follow the file before anything is written, so a tab on a moved file is edited
        // at its new path rather than at one with nothing behind it.
        self.retarget_the_tabs(&plan.moved);
        self.marks.moved(&plan.moved);
        self.a_realm_file_moved(from, to);
        let report = self.apply_a_move(&plan);
        self.tree.reload();
        if let Some(folder) = to.parent() {
            self.tree.expand(folder);
        }
        self.the_project_changed_on_disk();
        self.selected = Some(to.to_path_buf());
        let name = from
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| from.display().to_string());
        let where_to = to
            .parent()
            .and_then(|folder| folder.strip_prefix(self.tree.root()).ok())
            .map(|folder| folder.display().to_string())
            .filter(|folder| !folder.is_empty())
            .unwrap_or_else(|| "the project".to_owned());
        let mut said = format!("Moved {name} to {where_to} \u{00B7} {}", plan.sentence());
        for note in plan.notes.iter().chain(report.iter()) {
            said.push_str(&format!(" \u{00B7} {note}"));
        }
        self.message = Some(said);
        true
    }

    /// Work out what a move would change, without changing anything.
    ///
    /// The reader it hands the planner is where the ownership rule enters: a file that is open
    /// answers with the text in its tab, and every other file answers with what is on the disk.
    pub fn plan_a_move(&self, from: &Path, to: &Path) -> file_move::Plan {
        let files = self.tree.all_files().to_vec();
        let project = imports::Project { root: self.tree.root(), files: &files };
        let open: Vec<(PathBuf, String)> = self
            .files
            .iter()
            .filter_map(|file| {
                file.path().map(|path| (path.to_path_buf(), file.document.text().to_string()))
            })
            .collect();
        let read = |path: &Path| -> Option<String> {
            if let Some((_, text)) = open.iter().find(|(known, _)| known == path) {
                return Some(text.clone());
            }
            std::fs::read_to_string(path).ok()
        };
        file_move::plan(&project, self.plugins.grammars(), from, to, &read)
    }

    /// Point every tab that was on a moved file at where the file went.
    fn retarget_the_tabs(&mut self, moved: &[(PathBuf, PathBuf)]) {
        for (old, new) in moved {
            let Some(index) = self.files.index_of(old) else {
                continue;
            };
            self.files.at_mut(index).document.set_path(new.clone());
            self.files.at_mut(index).forget_what_was_worked_out();
        }
    }

    /// Apply a plan's edits, and say what could not be applied.
    ///
    /// An open file is one `Command::ReplaceMany`, which is one undo step, and is left **modified
    /// rather than written**: a refactor must never silently write a buffer somebody was editing.
    /// A closed file is read, every range is checked to still hold what the plan expected, and only
    /// then is it written once — and a file that changed underneath the plan is skipped whole and
    /// named rather than patched on faith.
    fn apply_a_move(&mut self, plan: &file_move::Plan) -> Vec<String> {
        let mut skipped = Vec::new();
        for file in &plan.files {
            if file.edits.is_empty() {
                continue;
            }
            match self.files.index_of(&file.path) {
                Some(index) => {
                    let edits = file.edits.clone();
                    self.files.at_mut(index).document.apply(Command::ReplaceMany(edits));
                }
                None => {
                    if let Err(reason) = write_the_edits(&file.path, &file.edits) {
                        let name = file
                            .path
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_default();
                        skipped.push(format!("{name} was left alone: {reason}"));
                    }
                }
            }
        }
        skipped
    }

    /// Read a path again from disk: the folder it is in, and the file itself if it is open.
    ///
    /// Unsaved changes are kept rather than thrown away. A person asking to reload has asked for
    /// what is on disk, but nothing in the entry says "and lose what I typed", and quietly losing an
    /// edit is not a thing an editor should do without asking. So a file with unsaved changes says
    /// so and is left alone.
    /// Read the tab that is showing again when its file has changed underneath it.
    ///
    /// Unluminous watches nothing and a tab is owned by its `Document`, which is the right rule while
    /// Unluminous is the only thing writing. It is the wrong answer the moment something else does: the tab
    /// went on showing text that was no longer in the file, and `editor text` answered with it — so a
    /// caller that wrote a file and read it back through the window was handed what it had replaced.
    ///
    /// Checked at the moment of use rather than watched, which is the rule
    /// `services::symbol_index` already follows for a closed file. The cost is one `metadata` call on
    /// the command that reads, and nothing at all on a frame.
    ///
    /// A tab with unsaved changes is never touched. Those belong to the person, and throwing them
    /// away has no undo — `tab reload --discard` is how somebody says they mean it.
    pub fn reread_if_the_file_changed(&mut self) {
        if !self.files.active().the_file_changed_underneath() {
            return;
        }
        let Some(path) = self.document().path().map(Path::to_path_buf) else { return };
        self.reload_from_disk(&path, false);
    }

    pub fn reload_from_disk(&mut self, path: &Path, discard: bool) -> bool {
        self.tree.reload();
        self.reread_a_tab(path, discard)
    }

    /// Read one tab's file again and leave the tree alone.
    ///
    /// **The half of [`Self::reload_from_disk`] that is about the tab.** That function walks the whole
    /// project first, which is right for somebody who pressed `Reload from Disk` — they are asking about
    /// the folder as much as the file — and wrong on a timer that has just decided the folder did not
    /// change. Measured on the installed build with an agent appending to the open file once a second,
    /// the frame that re-read it cost **88 ms** against a median watch of 0.59: a folder's modification
    /// time does not move when a file inside it is *written*, so the tree was correctly left alone and
    /// then walked anyway. `task-2062`.
    pub fn reread_the_tab_only(&mut self, path: &Path) -> bool {
        self.reread_a_tab(path, false)
    }

    /// One tab, read again from the disk. Both of the two above are this plus a decision about the tree.
    fn reread_a_tab(&mut self, path: &Path, discard: bool) -> bool {
        let Some(index) = self.files.index_of(path) else {
            self.message = Some(format!("Reloaded {}", path.display()));
            return true;
        };
        // A tab with unsaved changes is not reloaded, because reading the file again would throw
        // them away and there is no undo for that. The explorer's own `Reload from Disk` never
        // discards; the command line can ask to, because a script that means it has no way to say
        // so through a menu.
        if !discard && self.files.get(index).is_some_and(|file| file.document.is_modified()) {
            self.message =
                Some(format!("{} has unsaved changes, so it was not reloaded", path.display()));
            return false;
        }
        if self.files.get(index).is_some_and(|file| file.notebook.is_some()) {
            let read = self.reread_a_notebook(index, path);
            if index == self.files.active_index() {
                self.forget_layout();
            }
            self.message = Some(match &read {
                Ok(()) => format!("Reloaded {}", path.display()),
                Err(problem) => {
                    format!("Unluminous could not reload {}: {problem}", path.display())
                }
            });
            return read.is_ok();
        }
        match Document::open(path) {
            Ok(mut document) => {
                document.apply(Command::MoveDocumentStart { extend: false });
                let change = self.settings.as_style_change();
                document.set_base_style(change);
                // The tab that holds the file, which is not necessarily the one showing: reloading
                // a file from the explorer must not drag a different tab into view.
                if let Some(file) = self.files.get_mut(index) {
                    file.document = document;
                    file.scroll = 0.0;
                    file.forget_git();
                    file.forget_where_it_was_being_read();
                    // **What was laid out for the last document goes with it, whichever tab this is
                    // (`task-2364`).** Every document counts its text revisions from one, so a layout
                    // made for the file before it was read again looks current to the new document
                    // whenever neither was edited. It used to be forgotten only for the active tab, and
                    // a file showing in the other pane of a split, changed on disk to something shorter,
                    // was painted with the old layout: `LayoutTextView` sliced past the end of the new
                    // text, which is the rope's `assert!` and ends a release build. The every action walk
                    // found it under load.
                    file.forget_what_was_worked_out();
                    file.note_what_is_on_disk();
                }
                if index == self.files.active_index() {
                    self.forget_layout();
                }
                self.message = Some(format!("Reloaded {}", path.display()));
                true
            }
            Err(problem) => {
                self.message =
                    Some(format!("Unluminous could not reload {}: {problem}", path.display()));
                false
            }
        }
    }

    /// Show the tab at `index`.
    ///
    /// **What was laid out and coloured for the tab is kept** (`task-2218`). This used to throw both
    /// away, which was right while the layout was one cache on the window: each document counts its
    /// own revisions from one, so two tabs could be at the same revision and a comparison of revisions
    /// would have kept the other file's layout. `task-1664` moved the layout, the preview and the
    /// colouring onto each tab, keyed on that tab's own revisions, and this went on throwing them away
    /// anyway. Measured on a 200 KB file, every switch then coloured the file again and laid all of it
    /// out again: 15 to 28 ms a switch, against nothing at all now. It also put the Markdown preview
    /// back at its top on every switch.
    pub fn show_tab(&mut self, index: usize) {
        if index == self.files.active_index() && index < self.files.len() {
            return;
        }
        self.files.show(index);
    }

    /// Close the tab at `index`, and show whatever is left.
    /// Close the tab at `index`, and show whatever is left.
    ///
    /// **A tab with unsaved changes is written first**, which is what `task-1681` asks for: *"If I
    /// close a tab that has been edited but not saved, it should save and close."* Every other
    /// editor puts a three-answer dialog here; Unluminous can give the simpler answer because it saves
    /// plain text and nothing else, so writing the buffer to the file it came from is exactly what
    /// was typed. There is no format conversion to get wrong and no decision for a dialog to ask
    /// about.
    ///
    /// This is the one place a tab is closed — the cross on the tab, `Ctrl+W`, the tab's own menu
    /// and `unluminous-cli tab close` all reach it — so it is one change in one function.
    pub fn close_tab(&mut self, index: usize) {
        if let Some(id) =
            self.files.get(index).and_then(|file| file.browser.as_ref()).map(|tab| tab.id)
        {
            self.browser.close_tab(id);
            self.page_stills.forget(id);
        }
        // **A tab with no file and changes in it asks where to save them** (`task-2336`): *"If I close the tab
        // before saving where to save it, it should prompt me with the pop up."* It used to close and say the
        // text was not saved. The dialog's `Don't Save` closes it, through `close_tab_without_saving`.
        if self.files.get(index).is_some_and(|file| {
            file.path().is_none()
                && file.document.is_modified()
                && file.is_a_document()
                && file.follows.is_none()
        }) {
            self.ask_where_to_save(index, true);
            return;
        }
        // Written down **before** it is closed, because afterwards there is no tab to ask where it
        // was. `task-1922` WP4.
        self.remember_a_closed_tab(index);
        // **A file open in another view too is not written**, because that view keeps the document and
        // its unsaved changes. `task-2320`.
        if self.hand_over_before_closing(index) {
            self.files.close(index);
            return;
        }
        // **A tab whose save failed is not closed.** `task-1984` A3: the write's failure went into the
        // status bar and the next line closed the tab anyway, so a read only file, a full disk or a
        // file in an encoding Unluminous only reads took the typing with it. A notice that stays is
        // what says so, and `close_tab_without_saving` -- which `tab close --discard` already is -- is
        // how somebody closes it anyway.
        if let Err(problem) = self.save_before_closing(index) {
            // The toast says it, so the status bar does not say it again (`task-2313`).
            if self.message.as_deref() == Some(problem.as_str()) {
                self.message = None;
            }
            self.toasts.say(problem, crate::components::toast::Kind::Problem);
            return;
        }
        if let Some(tab) = self.files.get(index).and_then(|file| file.plugin.clone()) {
            self.a_plugin_tab_closed(&tab);
        }
        self.files.close(index);
        // **The tab shown next keeps what was laid out for it and where it was scrolled** (`task-2269`: *"When I
        // have a .md file open, then click a link on it, it opens a browser tab. if i close that browser tab and end
        // back up on the md, it scrolls be to the top of the md."*). Each tab keeps its own layout and scroll, so a
        // close has nothing of the next tab's to forget, and `forget_layout` set its preview back to the top.
    }

    /// Write every tab that has unsaved changes, and answer with the ones that could not be written.
    ///
    /// **`task-1984` A2: the window's close did not do this and a person's edits went with it.**
    /// `close_tab` has written a modified tab since `task-1681`; the X in the title bar,
    /// `Action::CloseWindow`, `Action::Quit` and `on_exit` wrote the settings and the project state
    /// and sent `ViewportCommand::Close` without once asking `Document::is_modified`. The project
    /// state written a line earlier records the file as open, so it came back the next day showing
    /// the disk.
    ///
    /// Every tab rather than the one with the keyboard: a person with three edited tabs pressing the
    /// cross means all three, and there is no dialog here to ask them which.
    pub fn save_every_modified_tab(&mut self) -> Vec<String> {
        let mut refused = Vec::new();
        for index in 0..self.files.len() {
            // A second view of a file holds a copy; the view it copies is the one written. `task-2320`.
            if self.files.at(index).follows.is_some() {
                continue;
            }
            if let Err(problem) = self.save_before_closing(index) {
                refused.push(problem);
            }
        }
        refused
    }

    /// Save every modified tab and say whether the window may now go.
    ///
    /// The one function the three ways of closing the window call, so none of them can be the one
    /// that forgets. A refusal is a notice that stays -- `Kind::Problem` is dismissed by a person --
    /// naming each file, because a window that simply did not close with nothing on the screen to say
    /// why is worse than one that lost the text.
    pub fn may_the_window_close(&mut self) -> bool {
        let refused = self.save_every_modified_tab();
        if refused.is_empty() {
            return true;
        }
        self.toasts.say(
            format!(
                "Unluminous did not close: {} could not be saved.\n{}",
                match refused.len() {
                    1 => "one tab".to_owned(),
                    many => format!("{many} tabs"),
                },
                refused.join("\n")
            ),
            crate::components::toast::Kind::Problem,
        );
        false
    }

    /// Write a tab that is about to be closed, if it has unsaved changes and somewhere to put them.
    ///
    /// Two tabs are deliberately left alone. **A picture** holds an empty document over the
    /// picture's path, so writing it would put nothing over the file — `save` already refuses for
    /// this reason. **A tab with no path** has nowhere to be written, and choosing one is a dialog,
    /// which is the thing this is removing; it says so rather than writing `untitled.md` into
    /// somebody's project because they shut a scratch buffer.
    fn save_before_closing(&mut self, index: usize) -> Result<(), String> {
        let Some(file) = self.files.get(index) else {
            return Ok(());
        };
        // A tab that draws a file with unsaved changes is written by its plugin. `task-2338`.
        if let Some(tab) = file.plugin.clone() {
            if !self.plugin_tab_is_modified(&tab) {
                return Ok(());
            }
            return match self.save_a_plugin_tab(&tab) {
                Ok(said) => {
                    self.message = Some(said);
                    Ok(())
                }
                Err(problem) => {
                    self.message = Some(problem.clone());
                    Err(problem)
                }
            };
        }
        if file.is_picture() || file.is_browser() || !file.document.is_modified() {
            return Ok(());
        }
        let Some(path) = file.path().map(Path::to_path_buf) else {
            self.message = Some(
                "That tab has no file to save to, so it was closed without saving.".to_owned(),
            );
            return Ok(());
        };
        let name = file.name();
        // The same trim a save from the menu does, because closing a modified tab **is** a save.
        self.trim_before_writing(index);
        match self.write_a_tab(index, None) {
            Ok(()) => {
                self.files.at_mut(index).note_what_is_on_disk();
                self.message = Some(format!("Saved {name}"));
                // The disk is what the index holds for every file that is not open, and this one is
                // about to stop being open.
                self.the_project_changed_on_disk();
                Ok(())
            }
            Err(problem) => {
                let said = format!("Unluminous could not save {}: {problem}", path.display());
                self.message = Some(said.clone());
                Err(said)
            }
        }
    }

    /// Close a tab without writing it, which is what deleting its file means and what
    /// `unluminous-cli tab close --discard` asks for.
    /// Close the tabs beside the one showing, in its own pane or node: the left ones, the right ones, or both.
    /// Each is closed by [`Self::close_tab`], so a modified file is saved first, as closing it by hand saves it.
    /// The highest index goes first, so the indices still to close do not move. An unsaved tab with no file
    /// opens the Save dialog and stops the run there, because the dialog holds one tab at a time. `task-3135`.
    /// @param left - close the tabs to the left
    /// @param right - close the tabs to the right
    pub fn close_tabs_beside(&mut self, left: bool, right: bool) {
        let keep = self.files.active_index();
        let (on_the_left, on_the_right) = self.files.tabs_beside(keep);
        let mut closing: Vec<usize> = Vec::new();
        if left {
            closing.extend(on_the_left);
        }
        if right {
            closing.extend(on_the_right);
        }
        closing.sort_unstable_by(|a, b| b.cmp(a));
        for index in closing {
            self.close_tab(index);
            if self.save_dialog.is_some() {
                break;
            }
        }
    }

    pub fn close_tab_without_saving(&mut self, index: usize) {
        if let Some(id) =
            self.files.get(index).and_then(|file| file.browser.as_ref()).map(|tab| tab.id)
        {
            self.browser.close_tab(id);
        }
        // A tab closed with `--discard` is still a tab somebody may want back, and what reopening it
        // means is reading the file again — which is what it would have meant either way.
        self.remember_a_closed_tab(index);
        self.hand_over_before_closing(index);
        if let Some(tab) = self.files.get(index).and_then(|file| file.plugin.clone()) {
            self.a_plugin_tab_closed(&tab);
        }
        self.files.close(index);
        // **The tab shown next keeps what was laid out for it and where it was scrolled** (`task-2269`: *"When I
        // have a .md file open, then click a link on it, it opens a browser tab. if i close that browser tab and end
        // back up on the md, it scrolls be to the top of the md."*). Each tab keeps its own layout and scroll, so a
        // close has nothing of the next tab's to forget, and `forget_layout` set its preview back to the top.
    }

    /// The name shown in the title bar and the status bar.
    pub(crate) fn file_name(&self) -> String {
        self.files.active().name()
    }

    /// The folder shown after the file name in the title bar.
    pub(crate) fn folder_name(&self) -> Option<String> {
        // A window waiting for a project is on a placeholder, whose name would only mislead (`task-2305`).
        if self.waiting_for_a_project {
            return Some("No folder open".to_owned());
        }
        self.tree.root().file_name().map(|name| name.to_string_lossy().to_string())
    }

    pub(crate) fn save(&mut self) {
        // A tab showing a picture holds an empty document over the picture's path, so saving it would
        // write nothing over the file. There is nothing in a picture Unluminous can change, so there is
        // nothing to save.
        if self.files.active().is_picture() {
            self.message =
                Some("A picture cannot be edited, so there is nothing to save.".to_owned());
            return;
        }
        // Nor can a file Unluminous cannot show, whose tab holds an empty document. `task-2270`.
        if self.files.active().unrenderable.is_some() {
            self.message =
                Some("Unluminous cannot show this file, so there is nothing to save.".to_owned());
            return;
        }
        // A tab a plugin draws holds an empty document with no path, so saving it would write an empty
        // `untitled.md` into the project. There is nothing in it to save: what a plugin holds, the plugin
        // keeps — the board is a database file of its own.
        if let Some(plugin) = self.files.active().plugin.clone() {
            // A tab that draws a file is saved by the plugin that draws it. `task-2338`.
            if self.plugin_tab_is_modified(&plugin) || self.a_file_tab_is_still_drawn(&plugin) {
                match self.save_a_plugin_tab(&plugin) {
                    Ok(said) => self.message = Some(said),
                    Err(problem) => {
                        self.toasts.say(problem, crate::components::toast::Kind::Problem)
                    }
                }
                self.the_project_changed_on_disk();
                return;
            }
            self.message = Some(format!(
                "{} is not a file, so there is nothing to save. It keeps what it holds itself.",
                plugin.label
            ));
            return;
        }
        if self.document().path().is_none() {
            // **With no file to save to, ask where** (`task-2336`): *"When I save the file, it should prompt me
            // with a pop up that allows me to see a folder explorer … and let me choose which dir to save in."*
            // It used to write `untitled.md` into the project folder without asking.
            self.ask_where_to_save(self.files.active_index(), false);
            return;
        }
        // `editor.trim`, before the bytes are written and as an ordinary `Command`, so it is one undo
        // step somebody who did not mean it can put back. Off unless it has been asked for, and never
        // on a Markdown file. `task-1922` WP4.
        let index = self.files.active_index();
        self.trim_before_writing(index);
        // The setting is applied at the moment of writing rather than at the moment of opening, so
        // that changing it takes effect on the next save of a file that is already open, and so that
        // `keep` -- the default -- never touches what was read. `task-1804` §7.1.
        let chosen = self.settings.line_endings.applied_to(self.document().line_ending());
        self.document_mut().set_line_ending(chosen);
        // A file Unluminous reads and does not write refuses here rather than silently doing nothing,
        // which is the same rule `tab open` is held to in §7.2: a command that could not do what it
        // was asked says so.
        if let Err(refusal) = self.write_a_tab(index, None) {
            self.message = Some(refusal.to_string());
            return;
        }
        // Written by this tab, so this tab and the file agree again: without this the tab's own write
        // would look like somebody else's change and the next read would re-read what it just wrote.
        self.files.active_mut().note_what_is_on_disk();
        // The file on the disk is what the index holds for every file that is not open, and this
        // one is about to stop being open one day. Reading the project again is tens of
        // milliseconds on a thread, and saving is not something anybody does sixty times a second.
        self.the_project_changed_on_disk();
    }
}
