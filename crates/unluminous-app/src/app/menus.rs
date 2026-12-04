//! What a menu entry, a key chord, a button or a right click turns into.
//!
//! `UnluminousApp::run_action` is **the one place an action turns into a change**, which is what makes
//! a menu entry and `unluminous-cli action run` the same thing. It is a helper a menu, and its own
//! match is exhaustive so that an action added tomorrow fails to compile here rather than quietly
//! doing nothing.
//!
//! `menu_state` is the other half: what the menus need to know to draw themselves.

use unluminous_core::Command;

use crate::app::debug::DebugState;
use crate::components::about_dialog::About;
use crate::components::find_in_files::FindInFiles;
use crate::components::go_to_file::GoToFile;
use crate::components::prompt_dialog::{Prompt, Purpose};
use crate::components::run_panel::{self};
use crate::services::file_kind;
use crate::services::launcher;
use crate::settings::{self};

use crate::app::actions::{Action, MenuState};
use crate::app::{actions, dock};
use crate::app::{Focus, Maximise, UnluminousApp};

impl UnluminousApp {
    /// What the menus need to know about the window.
    pub fn menu_state(&self) -> MenuState {
        let plugin_tab = self.the_plugin_tab_with_the_keyboard().is_some();
        let page = self.page_with_the_keyboard().is_some();
        MenuState {
            templates: Vec::new(),
            updates: self.update_menu(),
            realm_visible: self.was_showing(dock::Panel::Realm, self.realm.visible),
            realm_available: self.realm_is_on(),
            realm_node: self.realm.chosen().and_then(|node| {
                self.realm.realm.node(node).map(|found| {
                    let session = match &found.state {
                        crate::services::realm::State::Terminal(terminal) => {
                            !terminal.session.is_empty()
                        }
                        _ => false,
                    };
                    (found.kind(), session)
                })
            }),
            // **What the chosen node was left running**, which is a different question from whether it has a
            // conversation to resume — see `MenuState::realm_node_running`. `task-1907`.
            realm_node_running: self
                .realm
                .chosen()
                .and_then(|node| self.realm.realm.node(node))
                .and_then(|found| match &found.state {
                    crate::services::realm::State::Terminal(terminal) => {
                        Some(terminal.running.clone())
                    }
                    _ => None,
                })
                .unwrap_or_default(),
            // **The chosen shape's alignment and size**, which tick the `Text` submenu. `task-2284`.
            realm_shape: self
                .realm
                .chosen()
                .and_then(|node| self.realm.realm.node(node))
                .and_then(crate::services::realm::Node::shape)
                .map(|shape| (shape.align, shape.valign, shape.size)),
            realm_pipe: self.realm.in_hand.wire.is_some_and(|edge| {
                self.realm.realm.edges.iter().any(|other| {
                    other.id == edge && other.pipe == crate::services::realm::Pipe::Lines
                })
            }),
            realm_views: self.realm.files.len(),
            realm_tabs: self.open_realm_tabs().len(),

            plugin_menus: self
                .plugin_ui
                .surfaces()
                .menus
                .iter()
                .filter_map(|surface| {
                    // A command that acts on the plugin's own tab is offered only while one is showing.
                    let its_tab_is_showing = self
                        .files
                        .active()
                        .plugin
                        .as_ref()
                        .is_some_and(|tab| tab.plugin == surface.plugin);
                    let items = if its_tab_is_showing {
                        surface.what.items.clone()
                    } else {
                        actions::without_commands(&surface.what.items, &surface.what.needs_its_tab)
                    };
                    (!items.is_empty()).then(|| actions::PluginMenu {
                        plugin: surface.plugin.clone(),
                        name: surface.what.name.clone(),
                        items,
                    })
                })
                .collect(),
            // A Word or workbook tab keeps its own undo and selection, which the empty document behind it
            // does not know about, so the entries stay on and are handed to the tab (`task-2383`). Turned
            // off, `Cmd+C` and `Cmd+Z` did nothing at all on a Mac, where they are the menu's.
            // **And while a page holds the keyboard** (`task-2786`): the empty document behind a browser tab or
            // node has no selection, so `Cmd+C` on a page did nothing at all.
            can_undo: plugin_tab || page || self.document().can_undo(),
            can_redo: plugin_tab || page || self.document().can_redo(),
            has_selection: plugin_tab || page || !self.document().selection().is_empty(),
            terminal_has_the_keyboard: self.terminal_holds_the_keyboard,
            // The same three questions the key chords and the command line ask, of the same
            // functions, so the menu cannot come to a different answer about the tab that is
            // showing — which is what `file_kind`'s family exists to prevent. `task-1922` WP4.
            line_comment_applies: self.line_comment_marker().is_some(),
            block_comment_applies: self.block_comment_markers().is_some(),
            line_edits_apply: self.line_edits_apply_here(),
            trimming_applies: self.line_edits_apply_here()
                && file_kind::trimming_applies(self.document().path()),
            can_reopen_tab: !self.closed_tabs.is_empty(),
            project_tabs: self.project_tabs().tabs.len(),
            finding: self.find.is_some(),
            recent: self.recent.clone(),
            view_mode: self.view_mode(),
            // The same question the text tools ask, so the `View` menu and the title bar cannot come to
            // different answers about the tab that is showing — which is what `file_kind`'s two
            // functions exist to prevent.
            can_preview: self.preview_applies_here(),
            preview_kind: file_kind::preview_kind(self.document().path()),
            explorer_visible: self.explorer_visible,
            editor_visible: self.editor_visible,
            maximised: self.maximised != Maximise::No,
            dock: self.panes.dock,
            line_numbers: self.settings.line_numbers,
            terminal_visible: self.terminal.visible,
            terminal_tabs: self.terminal.tabs.count(),
            open_files: self.files.len(),
            panes: self.files.pane_count(),
            pane: self.files.focused_pane(),
            tab_is_on_a_node: self.files.home_of(self.files.active_index()).node().is_some(),
            tabs_in_pane: self.files.tabs_in(self.files.focused_pane()).len(),
            tabs_left: self.files.tabs_beside(self.files.active_index()).0.len(),
            tabs_right: self.files.tabs_beside(self.files.active_index()).1.len(),
            in_repository: self.repository_controls_apply(),
            has_file: self.document().path().is_some(),
            annotated: self.files.active().blame.is_some(),
            unfinished: self.git.as_ref().and_then(|git| git.snapshot.in_progress),
            highlights: self.document().highlights().len(),
            on_a_highlight: self.marks_under_the_caret(),
            folding_applies: file_kind::folding_applies(self.document().path()),
            foldable: self.fold_counts().0,
            folded: self.fold_counts().1,
            definitions_apply: self.definitions_apply_here(),
            symbols_apply: self.symbols_apply_here(),
            completion_applies: self.completion_applies_here(),
            can_go_back: !self.back.is_empty(),
            can_go_forward: !self.forward.is_empty(),
            run_selected: self.run_selected.clone(),
            run_names: self.run_rows().into_iter().map(|row| row.name).collect(),
            run_active: self
                .run_selected
                .as_deref()
                .and_then(|name| self.run.index_of(name))
                .and_then(|at| self.run.at(at))
                .is_some_and(run_panel::Run::is_running),
            run_file_applies: self.run_file_template().is_some(),
            run_tile_visible: self.run.visible,
            debug_applies: self.debug_applies_here(),
            debug_active: self.debug.is_some(),
            debug_paused: self.debug.as_ref().is_some_and(DebugState::is_paused),
            debug_tile_visible: self.debug_panel.visible,
            on_a_breakpoint: self.breakpoint_in_question().is_some(),
            breakpoint_enabled: self
                .breakpoint_in_question()
                .is_none_or(|breakpoint| breakpoint.enabled),
            notebook_showing: self.files.active().notebook.is_some(),
            notebook_kernel_running: self
                .files
                .active()
                .notebook
                .as_deref()
                .is_some_and(|tab| matches!(tab.kernel, crate::app::notebook::KernelSlot::Live(_))),
            notebook_line_numbers: self
                .files
                .active()
                .notebook
                .as_deref()
                .is_some_and(|tab| tab.line_numbers),
            notebook_variables: self
                .files
                .active()
                .notebook
                .as_deref()
                .is_some_and(|tab| tab.variables_showing),
            keymap: self.keymap.clone(),
        }
    }

    /// Do what a menu, a keyboard shortcut or a test asked for.
    ///
    /// This is the only place an action turns into a change, so the two menu bars and the keyboard cannot
    /// disagree about what `Save` means.
    /// Carry out one action. **The one place an action turns into a change**, which is what
    /// makes a menu entry, a key chord and `unluminous-cli action run` the same thing.
    ///
    /// A helper a menu, because five hundred lines of one match is not a thing anybody reads.
    /// The match here is **exhaustive on purpose**: a variant added tomorrow fails to compile in
    /// this list rather than quietly doing nothing, which is what a chain of helpers each
    /// answering "not mine" would have cost. Each helper is reached only from here, so the last
    /// arm of its own match cannot happen and says so.
    pub fn run_action(&mut self, action: Action, ctx: &egui::Context) {
        // Counted here because this is the one place every menu entry, chord and palette row arrives.
        crate::services::telemetry::note_with(crate::services::telemetry::Category::Action, || {
            action.name()
        });
        match action {
            Action::Shortcut(what) => self.run_a_shortcut_action(what, Some(ctx)),
            Action::PluginPane { .. } | Action::PluginTab { .. } | Action::PluginCommand { .. } => {
                self.a_plugin_entry(action)
            }
            Action::NewProjectTab
            | Action::OpenInProjectTab(_)
            | Action::CloseProjectTab
            | Action::CloseOtherProjectTabs
            | Action::OpenProjectTabInNewWindow
            | Action::NextProjectTab
            | Action::PreviousProjectTab => self.a_project_tab_entry(action),
            Action::NewWindow
            | Action::NextWindow
            | Action::PreviousWindow
            | Action::OpenFolder
            | Action::CreateProject
            | Action::OpenFile
            | Action::OpenWebAddress
            | Action::OpenInBrowser(_)
            | Action::GoToFile
            | Action::OpenRecent(_)
            | Action::ForgetRecent
            | Action::Save
            | Action::SaveAs
            | Action::CloseWindow
            | Action::ReopenClosedTab
            | Action::NewBrowserTab
            | Action::Quit => self.a_file_entry(action, ctx),
            Action::ToggleLineComment
            | Action::ToggleBlockComment
            | Action::DuplicateLines
            | Action::DeleteLines
            | Action::MoveLines { .. }
            | Action::JoinLines
            | Action::SortLines
            | Action::TrimTrailingWhitespace
            | Action::GoToLine
            | Action::GoToMatchingBracket => self.a_line_entry(action),
            Action::Find
            | Action::Replace
            | Action::FindNext
            | Action::FindPrevious
            | Action::CommandPalette
            | Action::FindInFiles => self.a_find_entry(action),
            Action::Settings
            | Action::Undo
            | Action::Redo
            | Action::Cut
            | Action::Copy
            | Action::Paste
            | Action::SelectAll
            | Action::GoToDefinition
            | Action::FindReferences
            | Action::RenameSymbol
            | Action::CompleteWord
            | Action::NavigateBack
            | Action::NavigateForward
            | Action::Highlight(_)
            | Action::ClearHighlight
            | Action::ClearHighlights
            | Action::Fold(_) => self.an_edit_entry(action, ctx),
            Action::SetViewMode(_)
            | Action::ToggleExplorer
            | Action::ToggleMaximisedPane
            | Action::ToggleEditor
            | Action::ToggleLineNumbers
            | Action::ChangeFontSize { .. }
            | Action::ResetFontSize
            | Action::ToggleTerminal
            | Action::CloseTab
            | Action::CloseOtherTabs
            | Action::CloseTabsToTheLeft
            | Action::CloseTabsToTheRight
            | Action::NextTab
            | Action::PreviousTab
            | Action::SplitRight
            | Action::MoveTabRight
            | Action::MoveTabLeft
            | Action::Unsplit
            | Action::UnsplitAll
            | Action::NextPane
            | Action::PreviousPane
            | Action::SelectOpenFile
            | Action::NewTerminalTab
            | Action::RenameTerminalTab
            | Action::PreviousTerminalPrompt
            | Action::NextTerminalPrompt
            | Action::Termoil(_)
            | Action::SetTerminalTheme(_)
            | Action::SetTerminalShader(_)
            | Action::SetTerminalCursorEffect(_)
            | Action::CloseTerminalTab
            | Action::ToggleRunTile
            | Action::ToggleDebugTile
            | Action::Dock { .. }
            | Action::FillSide(_)
            | Action::ResetPanelLayout
            | Action::SendTabToRealm
            | Action::Realm(_) => self.a_view_entry(action),
            Action::Run(_) | Action::Debug(_) => self.a_run_entry(action),
            // A notebook's own, which go down the same function the command line's `notebook`
            // commands and the cell buttons go down. `task-2220`.
            Action::Notebook(what) => {
                if let Err(problem) = self.run_a_notebook_action(what) {
                    self.message = Some(problem);
                }
            }
            Action::NewNotebook => {
                if let Err(problem) = self.make_a_new_notebook(None) {
                    self.message = Some(problem);
                }
            }
            Action::NewRustNotebook => {
                let made = self
                    .make_a_new_notebook_for(None, unluminous_jupyter::nbformat::Language::Rust);
                if let Err(problem) = made {
                    self.message = Some(problem);
                }
            }
            Action::NewLeanNotebook => {
                let made = self
                    .make_a_new_notebook_for(None, unluminous_jupyter::nbformat::Language::Lean);
                if let Err(problem) = made {
                    self.message = Some(problem);
                }
            }
            Action::NewNotebookIn(folder) => {
                let path = crate::app::notebook_files::free_name(&folder, "Untitled", "ipynb");
                if let Err(problem) = self.make_a_new_notebook(Some(&path)) {
                    self.message = Some(problem);
                }
            }
            Action::NewPageIn(folder) => {
                let path = crate::app::notebook_files::free_name(&folder, "Untitled", "docx");
                let made = self.run_plugin_command("word", "new", &[path.display().to_string()]);
                if let Err(problem) = made {
                    self.message = Some(problem);
                }
            }
            Action::NewWorkbookIn(folder) => {
                let path = crate::app::notebook_files::free_name(&folder, "Untitled", "xlsx");
                let made =
                    self.run_plugin_command("spreadsheet", "new", &[path.display().to_string()]);
                if let Err(problem) = made {
                    self.message = Some(problem);
                }
            }
            Action::ConvertToNotebook(path) => {
                self.convert_between_a_notebook_and_python(&path, true)
            }
            Action::ConvertToPython(path) => {
                self.convert_between_a_notebook_and_python(&path, false)
            }
            // Templates and tabs with no file. `task-2336`.
            Action::NewFileFromTemplate { folder, template } => {
                self.ask_for_a_file_from_a_template(folder, &template)
            }
            Action::SaveAsTemplate(path) => self.ask_to_save_as_template(path),
            Action::ManageTemplates => self.open_the_template_manager(false, None),
            Action::NewTemplate => self.open_the_template_manager(true, None),
            Action::NewUntitledTab(template) => self.ask_for_an_untitled_tab(&template),
            Action::NewFile(_)
            | Action::NewFolder(_)
            | Action::CutPath(_)
            | Action::CopyPath(_)
            | Action::CopyPathReference(_)
            | Action::PasteInto(_)
            | Action::RenamePath(_)
            | Action::DeletePath(_)
            | Action::RevealPath(_)
            | Action::ReloadPath(_) => self.an_explorer_entry(action, ctx),
            Action::About
            | Action::CheckForUpdates
            | Action::InstallVersion { .. }
            | Action::LoadVersions
            | Action::FollowChannel(_)
            | Action::ReportIssue
            | Action::PairPhone
            | Action::OpenSetup => self.an_unluminous_entry(action),
            // The microphone, as a chord: the same toggle the button is, and a second press sends.
            Action::Dictate => self.press_the_microphone(),
            // The Git menu is `run_git`, which was already the one place a git action turns into
            // a command.
            Action::Git(what) => self.run_git(what),
        }
    }

    /// The three entries a plugin contributes: its pane, its tab and its own menu commands.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn a_plugin_entry(&mut self, action: Action) {
        match action {
            // A plugin's three actions, all of which go down `PluginUi::run` or its two siblings, which
            // is the same path `unluminous-cli plugin` takes. A button in the rail, an entry in the plugin's
            // menu and an agent asking therefore reach one function rather than three that agree today.
            Action::PluginPane { ref pane } => {
                let showing = match self.plugin_ui.slot_of(pane) {
                    Some(slot) => !self.plugin_ui.is_visible(slot),
                    None => true,
                };
                self.show_the_plugin_pane(pane, showing);
            }
            // Toggles, because this is what the rail button and the menu entry both run. The command line's
            // `--open` and `--close` reach `open_the_plugin_tab` and `close_tab` directly, so a named
            // switch still does exactly what it says.
            Action::PluginTab { ref tab } => self.toggle_the_plugin_tab(&tab.clone()),
            Action::PluginCommand { ref plugin, ref command } => {
                let (plugin, command) = (plugin.clone(), command.clone());
                // The answer is already in the status bar; the menu has nothing else to do with it.
                let _ = self.run_plugin_command(&plugin, &command, &[]);
            }
            other => unreachable!("{other:?} is not handled by a_plugin_entry"),
        }
    }

    /// The File menu.
    ///
    /// Make a project folder, start a git repository in it when asked, and open it.
    ///
    /// **The one place a project is made**, so `File -> Create Project...` and
    /// `unluminous-cli project new` are the same thing — which is `run_cli`'s own rule said about a
    /// dialog, and is what keeps an agent's project and a person's project from being two different
    /// things.
    ///
    /// **A window of its own**, which is what `Open Folder` and `Recent Projects` already do: a project
    /// is a window, so making a second one keeps the first. Only if a second process cannot be started
    /// does the folder take this window, which is `Open Folder`'s own fallback and is better than the
    /// entry appearing to do nothing.
    ///
    /// `git init` is the machine's own git through `unluminous_git`, so a machine without one says what
    /// git said rather than what Unluminous guessed — and it is **not** fatal: the folder is made either
    /// way, and a project that exists without a repository is better than a refusal that leaves a folder
    /// half made.
    ///
    /// `in_a_tab` opens it in a new project tab of this window instead, which is what the project tabs' plus
    /// asks for (`task-2529`).
    pub(crate) fn make_the_project(
        &mut self,
        folder: &std::path::Path,
        git: bool,
        in_a_tab: bool,
    ) -> Result<(), String> {
        std::fs::create_dir_all(folder)
            .map_err(|problem| format!("{} could not be made: {problem}", folder.display()))?;
        if git {
            let done = unluminous_git::command::run(folder, &["init", "--initial-branch=main"]);
            if !done.ok {
                // git's own words, which is `unluminous-git`'s rule: nothing here invents a message.
                let said = match done.stderr.trim().is_empty() {
                    true => done.stdout.trim().to_owned(),
                    false => done.stderr.trim().to_owned(),
                };
                self.message = Some(format!("The project was made. git init: {said}"));
            }
        }
        let folder = unluminous_terminal::paths::plain(folder);
        match in_a_tab {
            true => self.open_a_new_project_in_a_tab(&folder),
            false => self.open_a_project_window(&folder),
        }
        self.new_project = None;
        Ok(())
    }

    /// Bring the Unluminous window `step` places from this one to the front, and say what happened.
    ///
    /// `task-2317`. The windows are the ones running on this machine, in the order they were started; see
    /// `services::other_windows`.
    fn go_to_another_window(&mut self, step: isize) -> String {
        use crate::services::other_windows;
        let windows = other_windows::running();
        let Some(next) = other_windows::the_one_after(&windows, std::process::id(), step) else {
            return "There is no other Unluminous window open.".to_owned();
        };
        let name = next
            .folder
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| next.folder.display().to_string());
        match other_windows::bring_forward(next.pid) {
            Ok(()) => format!("Went to the {name} window"),
            Err(problem) => problem,
        }
    }

    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn a_file_entry(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::NewBrowserTab => {
                if let Err(problem) = self.open_a_new_browser_tab() {
                    self.message = Some(problem);
                }
            }
            Action::NewWindow => {
                launcher::open_window(self.tree.root());
            }
            Action::NextWindow | Action::PreviousWindow => {
                let step = if action == Action::NextWindow { 1 } else { -1 };
                self.message = Some(self.go_to_another_window(step));
            }
            Action::CreateProject => {
                self.new_project = Some(crate::components::new_project_dialog::NewProject::beside(
                    self.tree.root(),
                ));
            }
            Action::OpenFolder => {
                let start = self.tree.root().to_path_buf();
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Open Folder")
                    .set_directory(&start)
                    .pick_folder()
                {
                    // A window of its own, which is what `Recent Projects` already did and what
                    // `task-1658` asks for: a project is a window, so opening a second one keeps the
                    // first. See `open_a_project_window`.
                    self.open_a_project_window(&folder);
                }
            }
            Action::OpenFile => {
                let start = self.tree.root().to_path_buf();
                // Every file is offered, not only Markdown and plain text, because Unluminous opens any file
                // holding text. One that turns out not to be text says so rather than opening as nonsense.
                if let Some(file) =
                    rfd::FileDialog::new().set_title("Open File").set_directory(&start).pick_file()
                {
                    if let Some(parent) = file.parent() {
                        if !file.starts_with(self.tree.root()) {
                            self.open_folder(parent);
                        }
                    }
                    let _ = self.open_path(&file);
                }
            }
            Action::OpenWebAddress => {
                self.prompt = Some(Prompt::new(
                    "Open Web Address",
                    "An HTTP address or an HTML file in this project.",
                    "https://",
                    "Open",
                    Purpose::OpenWebAddress,
                ));
            }
            Action::OpenInBrowser(path) => {
                if let Err(problem) = self.open_browser(&path.to_string_lossy()) {
                    self.message = Some(problem);
                }
            }
            Action::GoToFile => {
                // The folder is read again first, so a file made since the window opened is in the
                // list. It is one walk of the project, on a key press rather than on every frame,
                // and a finder that cannot find a file you made a minute ago is not a finder.
                self.tree.reload();
                self.go_to_file = Some(GoToFile::default());
            }
            Action::OpenRecent(folder) => {
                // A window of its own, as the reference editor does it, so the project that is open stays open.
                self.open_a_project_window(&folder);
            }
            Action::ForgetRecent => {
                self.recent.clear();
                if let Some(store) = &self.store {
                    let _ = std::fs::remove_file(store.recent_path());
                }
            }
            // A Word document is saved to another file by the plugin that draws it (`task-2341`).
            Action::SaveAs
                if self
                    .files
                    .active()
                    .plugin
                    .as_ref()
                    .is_some_and(|tab| tab.plugin == super::word_files::WORD) =>
            {
                let start = self.tree.root().to_path_buf();
                let mut dialog = rfd::FileDialog::new().set_title("Save As").set_directory(&start);
                for (name, extensions) in crate::services::word::SAVE_KINDS {
                    dialog = dialog.add_filter(*name, extensions);
                }
                if let Some(target) = dialog.save_file() {
                    let target = if target.extension().is_none() {
                        target.with_extension("docx")
                    } else {
                        target
                    };
                    match self.save_a_plugin_tab_as(&target) {
                        Ok(said) => {
                            self.message = Some(said);
                            self.tree.reload();
                        }
                        Err(problem) => self.message = Some(problem),
                    }
                }
            }
            Action::Save | Action::SaveAs if self.files.active().unrenderable.is_some() => {
                self.message = Some(
                    "Unluminous cannot show this file, so there is nothing to save.".to_owned(),
                );
            }
            Action::Save | Action::SaveAs if self.files.active().is_browser() => {
                self.message = Some("A rendered page has no editable source to save.".to_owned());
            }
            Action::Save => self.save(),
            Action::SaveAs if self.files.active().is_picture() => {
                self.message =
                    Some("A picture cannot be edited, so there is nothing to save.".to_owned());
            }
            Action::SaveAs => {
                let start = self.tree.root().to_path_buf();
                if let Some(target) =
                    rfd::FileDialog::new().set_title("Save As").set_directory(&start).save_file()
                {
                    let index = self.files.active_index();
                    if self.write_a_tab(index, Some(&target)).is_ok() {
                        self.tree.reload();
                    }
                }
            }
            Action::ReopenClosedTab => match self.reopen_the_last_closed_tab() {
                Ok(path) => {
                    self.message = Some(format!("Reopened {}", path.display()));
                    self.focus = Focus::Editor;
                }
                Err(problem) => self.message = Some(problem),
            },
            Action::CloseWindow | Action::Quit => {
                // As the cross in the title bar does: every modified tab is written first and the
                // window stays when one of them could not be (`task-1984` A2), in every project tab.
                self.close_the_window(ctx);
            }
            other => unreachable!("{other:?} is not handled by a_file_entry"),
        }
    }

    /// The Find menu.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn a_find_entry(&mut self, action: Action) {
        match action {
            Action::Find | Action::Replace => {
                let replacing = action == Action::Replace;
                // **A page is searched in the page** (`task-2786`), when a browser tab or node holds the keyboard.
                if let Some(id) = self.page_with_the_keyboard() {
                    self.open_the_find_in_the_page(id);
                    return;
                }
                // **The preview is searched in the preview** when it is what is showing (`task-2786`).
                if self.find_is_in_the_preview() {
                    match self.find.as_mut() {
                        Some(find) => find.field = crate::services::find::Field::Find,
                        None => self.open_the_find_in_the_preview(),
                    }
                    if self.focus != Focus::Realm {
                        self.focus = Focus::Editor;
                    }
                    return;
                }
                // A bar already open is **reused** rather than replaced, so pressing the key twice
                // does not throw away what is typed in it; what it does do is put the keyboard back
                // in the box, which is what a person pressing it again is asking for.
                match self.find.as_mut() {
                    Some(find) => {
                        find.replacing |= replacing;
                        find.field = crate::services::find::Field::Find;
                    }
                    None => {
                        let selected = self.document().selected_text();
                        let mut find = crate::services::find::Find::opened_with(
                            Some(selected.as_str()),
                            replacing,
                        );
                        // The matches are worked out now rather than next frame, so that the bar
                        // opens with its tally already on it when it was seeded from a selection.
                        let text = self.document().text().to_string();
                        find.refresh(&text, self.document().text_revision());
                        find.start_from(self.document().selection().start());
                        let current = find.current();
                        self.find = Some(find);
                        // The match the bar opens on is **selected**, so the picture says which of
                        // them is current from the first frame rather than after the first Enter.
                        if let Some(range) = current {
                            self.select_the_match(range);
                        }
                    }
                }
                // The canvas keeps the keyboard, so Find works in a File Editor node on it. `task-2786`.
                if self.focus != Focus::Realm {
                    self.focus = Focus::Editor;
                }
            }
            Action::FindNext if self.page_find.is_some() => self.step_the_find_in_the_page(true),
            Action::FindPrevious if self.page_find.is_some() => {
                self.step_the_find_in_the_page(false)
            }
            Action::FindNext => self.step_the_find(true),
            Action::FindPrevious => self.step_the_find(false),
            Action::FindInFiles => {
                // The folder is read again first, for the reason `Go to File` reads it: a file made
                // since the window opened is part of this project and has to be searched.
                self.tree.reload();
                self.find_in_files = Some(FindInFiles::open(self.thread_waker()));
            }
            Action::CommandPalette => self.open_the_command_palette(),
            other => unreachable!("{other:?} is not handled by a_find_entry"),
        }
    }

    /// The line editing entries, the two comment toggles, `Go to Line` and the bracket.
    ///
    /// `task-1922` WP4. Reached only from [`Self::run_action`], which is what decides that an action
    /// is one of these, so the last arm cannot happen. Every one of them is a `Command` in
    /// `unluminous-core` applied through `Document::apply`, so each is one undo step; what is here is
    /// the marker the language names and what the status bar says when there is nothing to do.
    fn a_line_entry(&mut self, action: Action) {
        match action {
            Action::ToggleLineComment => {
                if let Err(problem) = self.toggle_line_comment() {
                    self.message = Some(problem);
                }
            }
            Action::ToggleBlockComment => {
                if let Err(problem) = self.toggle_block_comment() {
                    self.message = Some(problem);
                }
            }
            Action::DuplicateLines => {
                self.duplicate_lines();
            }
            Action::DeleteLines => {
                if self.delete_lines() == 0 {
                    self.message = Some("There is no line here to delete.".to_owned());
                }
            }
            Action::MoveLines { down } => {
                if !self.move_lines(if down { 1 } else { -1 }) {
                    self.message = Some(
                        "Those lines are already at the end of the file they were moving towards."
                            .to_owned(),
                    );
                }
            }
            Action::JoinLines => {
                if !self.join_lines() {
                    self.message =
                        Some("There is no line below this one to join it to.".to_owned());
                }
            }
            Action::SortLines => {
                if let Err(problem) = self.sort_lines() {
                    self.message = Some(problem);
                }
            }
            Action::TrimTrailingWhitespace => match self.trim_trailing_whitespace() {
                Ok(true) => self.message = Some("Trimmed the trailing whitespace".to_owned()),
                Ok(false) => {
                    self.message = Some("No line ends in whitespace.".to_owned());
                }
                Err(problem) => self.message = Some(problem),
            },
            Action::GoToLine => self.ask_which_line(),
            Action::GoToMatchingBracket => {
                if self.go_to_matching_bracket().is_none() {
                    self.message = Some(
                        "The caret is not beside a bracket that has a partner in this file."
                            .to_owned(),
                    );
                }
            }
            other => unreachable!("{other:?} is not handled by a_line_entry"),
        }
    }

    /// Hand `Cut`, `Copy`, `Paste` or `Select All` to the text box that holds the keyboard, and answer
    /// whether one did.
    ///
    /// `task-2193`: *"I can't paste into the description with CMD+v."* On macOS the four are key
    /// equivalents of the menu bar, so AppKit gives the chord to the menu and the window never sees a
    /// key press — and these entries went to the editing area's document whatever had the keyboard. So a
    /// ticket's description, a comment, the chat composer and every other field pasted into the file
    /// behind them instead. A text box answers these four through `egui`'s own events, so that is what is
    /// sent: the edit is queued for the field the way its right click menu queues one, and
    /// `app::hold_the_keyboard` turns it into the event on the next frame. One mechanism for the menu bar
    /// and the field's own menu, so the two cannot disagree about what a paste into a field does.
    fn give_the_clipboard_entry_to_a_text_box(&self, action: &Action, ctx: &egui::Context) -> bool {
        use crate::components::controls::{
            wants_an_edit, wants_the_keyboard, AskedEdit, FieldEdit,
        };
        let edit = match action {
            Action::Cut => FieldEdit::Cut,
            Action::Copy => FieldEdit::Copy,
            Action::Paste => FieldEdit::Paste,
            Action::SelectAll => FieldEdit::SelectAll,
            _ => return false,
        };
        if !crate::app::text_box_has_the_keyboard(ctx) {
            return false;
        }
        let Some(id) = ctx.memory(|memory| memory.focused()) else { return false };
        let selected = egui::text_edit::TextEditState::load(ctx, id)
            .and_then(|state| state.cursor.char_range());
        let asked: AskedEdit = (id, edit, selected);
        ctx.data_mut(|data| {
            data.insert_temp(wants_an_edit(), asked);
            data.insert_temp(wants_the_keyboard(), id);
        });
        ctx.request_repaint();
        true
    }

    /// Hand `Copy`, `Cut` and `Paste` to the terminal grid that holds the keyboard, and answer whether one did
    /// (`task-2392`). See `terminal_panel::a_terminal_has_the_keyboard`.
    ///
    /// The grid answers `egui`'s own `Copy` and `Paste` events, so those are what is sent, on the next frame. A copy
    /// with the Apple key held copies the selection and never interrupts the program, which is `clipboard_key`'s
    /// rule; a cut copies too, because nothing in a terminal can be cut. `Select All` is left alone: the terminal
    /// has nothing that answers it, and the document behind it is not what the person was looking at.
    fn give_the_clipboard_entry_to_a_terminal(
        &mut self,
        action: &Action,
        ctx: &egui::Context,
    ) -> bool {
        if !crate::components::terminal_panel::a_terminal_has_the_keyboard(ctx) {
            return false;
        }
        let events = match action {
            Action::Copy | Action::Cut => vec![egui::Event::Copy],
            Action::Paste => {
                let text = arboard::Clipboard::new()
                    .and_then(|mut clipboard| clipboard.get_text())
                    .unwrap_or_default();
                if text.is_empty() {
                    return true;
                }
                vec![egui::Event::Paste(text)]
            }
            Action::SelectAll => return true,
            _ => return false,
        };
        crate::app::send_on_the_next_frame(ctx, events);
        true
    }

    /// Hand `Undo`, `Redo`, `Cut`, `Copy`, `Paste` or `Select All` to the Word or workbook tab that holds
    /// the keyboard, and answer whether one did.
    ///
    /// `task-2383`: *"CMD+X, etc doesn't work on mac."* On macOS the six are key equivalents of the menu
    /// bar, so AppKit gives the chord to the menu and the tab never sees a key press, and the entries went to
    /// the empty document behind the tab: `Cmd+V` pasted into nothing and `Cmd+Z` undid nothing. A plugin tab
    /// reads the clipboard as `egui`'s `Cut`, `Copy` and `Paste` events and its own chords as key presses, so
    /// those are what is sent, on the next frame, the same way a field's right click menu sends one.
    fn give_the_edit_entry_to_a_plugin_tab(
        &mut self,
        action: &Action,
        ctx: &egui::Context,
    ) -> bool {
        let Some(plugin) = self.the_plugin_tab_with_the_keyboard() else { return false };
        let command = egui::Modifiers {
            ctrl: !cfg!(target_os = "macos"),
            mac_cmd: cfg!(target_os = "macos"),
            command: true,
            ..egui::Modifiers::NONE
        };
        let chord = |key: egui::Key, modifiers: egui::Modifiers| {
            let press = |pressed| egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
            vec![press(true), press(false)]
        };
        let events = match action {
            Action::Cut => vec![egui::Event::Cut],
            Action::Copy => vec![egui::Event::Copy],
            // A picture on the clipboard has no text, and the tab asks for it when it sees the chord's key
            // going up, which is why the key is sent as well as the text.
            Action::Paste => {
                let text = arboard::Clipboard::new()
                    .and_then(|mut clipboard| clipboard.get_text())
                    .unwrap_or_default();
                let mut events = Vec::new();
                if !text.is_empty() {
                    events.push(egui::Event::Paste(text));
                }
                events.extend(chord(egui::Key::V, command).into_iter().skip(1));
                events
            }
            Action::Undo => chord(egui::Key::Z, command),
            Action::Redo => chord(egui::Key::Z, egui::Modifiers { shift: true, ..command }),
            Action::SelectAll => chord(egui::Key::A, command),
            _ => return false,
        };
        // A key a plugin does not claim would reach nothing that reads it, so the entry keeps its old meaning.
        let Some(provider) = self.plugin_ui.provider(&plugin) else { return false };
        let claimed = events.iter().all(|event| match event {
            egui::Event::Key { key, modifiers, pressed: true, .. } => {
                provider.claims_key(*key, *modifiers)
            }
            _ => true,
        });
        if !claimed {
            return false;
        }
        if matches!(action, Action::Paste) {
            crate::app::note_a_paste_release_was_sent(ctx);
        }
        crate::app::send_on_the_next_frame(ctx, events);
        true
    }

    /// The Edit menu, which holds the symbol, completion, navigation, highlight and folding
    /// entries as well as the clipboard.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn an_edit_entry(&mut self, action: Action, ctx: &egui::Context) {
        if self.give_the_clipboard_entry_to_a_text_box(&action, ctx) {
            return;
        }
        if self.give_the_clipboard_entry_to_a_terminal(&action, ctx) {
            return;
        }
        if self.give_the_edit_entry_to_a_plugin_tab(&action, ctx) {
            return;
        }
        match action {
            // **A browser tab's edits are the page's** (`task-2255`). The tab holds an empty document so it can
            // live in the tab strip, and `Edit -> Paste` inserted the clipboard into that document: nothing on
            // the screen changed, the tab grew an unsaved-changes dot, and the page's field got nothing.
            // **And a browser node's** (`task-2786`), whichever holds the keyboard.
            Action::Undo
            | Action::Redo
            | Action::Cut
            | Action::Copy
            | Action::Paste
            | Action::SelectAll
                if self.page_with_the_keyboard().is_some() =>
            {
                self.edit_in_the_page(action);
            }
            Action::GoToDefinition => {
                let offset = self.caret_offset();
                self.go_to_definition(offset);
            }
            Action::FindReferences => {
                let offset = self.caret_offset();
                self.find_references(offset);
            }
            Action::RenameSymbol => {
                let offset = self.caret_offset();
                self.rename_symbol(offset);
            }
            // Only while the editing area has the keyboard. The menu's keyboard watcher does not
            // care what has the focus and does not consume the press, and `Ctrl+Space` is a key a
            // terminal sends — as a NUL byte — so without this guard one press would both open a
            // list over a file nobody was typing into and reach the program in the terminal.
            Action::CompleteWord if self.focus == Focus::Editor => self.complete_word(),
            Action::CompleteWord => {}
            Action::NavigateBack => self.navigate(true),
            Action::NavigateForward => self.navigate(false),
            Action::Settings => self.settings_window.open(),
            Action::Undo => {
                self.document_mut().apply(Command::Undo);
            }
            Action::Redo => {
                self.document_mut().apply(Command::Redo);
            }
            Action::Cut => {
                if self.focus == Focus::Terminal {
                    if let Some(text) = self.terminal.tabs.active().and_then(|s| s.selected_text())
                    {
                        ctx.copy_text(text);
                    }
                } else if !self.document().selection().is_empty() {
                    ctx.copy_text(self.document().selected_text());
                    self.document_mut().apply(Command::DeleteBackward);
                }
            }
            Action::Copy => {
                if self.focus == Focus::Terminal {
                    if let Some(text) = self.terminal.tabs.active().and_then(|s| s.selected_text())
                    {
                        ctx.copy_text(text);
                    }
                } else if self.preview_holds_the_selection() {
                    if let Some(text) = self.preview_selected_text() {
                        ctx.copy_text(text);
                    }
                } else if crate::components::editor_view::words_hold_the_selection(ctx).is_some() {
                    // Words in a chat message or a ticket's comment were selected last. They answer the
                    // copy event that `Ctrl+C` makes on Windows, so `Cmd+C`, which reaches this entry on
                    // macOS, sends them the same event on the next frame. `task-2374`.
                    crate::app::copy_on_the_next_frame(ctx);
                } else if !self.document().selection().is_empty() {
                    ctx.copy_text(self.document().selected_text());
                }
            }
            Action::Paste => {
                // Reading the clipboard needs the operating system's own clipboard, which egui only hands
                // over as a paste event. A menu entry has no event behind it, so the clipboard is read
                // here. Typing the shortcut still goes through the event, which is why the clipboard
                // entries are marked as not coming from the keyboard.
                let held = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
                // **A copied picture file is a picture, not its name** (`task-3135`). Finder puts a copied file's
                // name on the clipboard as text beside its address, so a picture copied in Finder pasted its name.
                if self.focus == Focus::Editor
                    && self.markdown_file_showing().is_some()
                    && held.as_ref().is_ok_and(|text| {
                        !text.is_empty()
                            && crate::services::picture::text_only_names_a_picture(text)
                    })
                    && self.paste_a_picture_from_the_clipboard()
                {
                    crate::app::note_a_paste_release_was_sent(ctx);
                    return;
                }
                match held {
                    Ok(text) if !text.is_empty() => {
                        if self.focus == Focus::Terminal {
                            let mode =
                                self.terminal.tabs.active().map(|s| s.mode()).unwrap_or_default();
                            let bytes = unluminous_terminal::keys::paste(&text, mode);
                            if let Some(session) = self.terminal.tabs.active() {
                                session.send(bytes);
                            }
                        } else {
                            let text = text.replace("\r\n", "\n").replace('\r', "\n");
                            self.document_mut().apply(Command::Insert(text));
                        }
                    }
                    // **A clipboard with no text may hold a picture** (`task-2634`), which in a Markdown file is
                    // written beside it and linked. On macOS `Cmd+V` reaches here rather than the editor, and its
                    // key going up reaches the editor afterwards, so that release is taken out once a picture was
                    // pasted here and the picture is not pasted twice.
                    _ if self.focus == Focus::Editor => {
                        if self.paste_a_picture_from_the_clipboard() {
                            crate::app::note_a_paste_release_was_sent(ctx);
                        }
                    }
                    Ok(_) => {}
                    Err(problem) => eprintln!("Unluminous could not read the clipboard: {problem}"),
                }
            }
            Action::SelectAll => {
                if self.reading_preview && self.view_mode().shows_preview() {
                    self.select_the_whole_preview();
                } else {
                    self.document_mut().apply(Command::SelectAll);
                }
            }
            Action::Highlight(colour) => {
                self.highlight_selection(colour.rgba());
            }
            Action::ClearHighlight => {
                if !self.clear_highlight_here() {
                    self.message = Some("There is no highlight at the caret.".to_owned());
                }
            }
            Action::Fold(what) => {
                use crate::app::actions::FoldAction;
                match what {
                    FoldAction::Toggle => self.toggle_fold_at_caret(),
                    FoldAction::All => self.collapse_all_folds(),
                    FoldAction::None_ => self.expand_all_folds(),
                    FoldAction::Others => self.collapse_all_but_marked(),
                    FoldAction::CollapseRecursively => self.collapse_recursively_at_caret(),
                    FoldAction::ExpandRecursively => self.expand_recursively_at_caret(),
                };
            }
            Action::ClearHighlights => {
                let cleared = self.document().highlights().len();
                if self.clear_highlights_here() {
                    self.message = Some(format!(
                        "Cleared {cleared} highlight{}",
                        if cleared == 1 { "" } else { "s" }
                    ));
                }
            }
            other => unreachable!("{other:?} is not handled by an_edit_entry"),
        }
    }

    /// The View menu: what is showing, how big it is, and which tab or pane is in front.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn a_view_entry(&mut self, action: Action) {
        match action {
            Action::SendTabToRealm => match self.send_the_tab_to_the_realm() {
                Ok(node) => self.message = Some(format!("Sent to the realm as node {node}")),
                Err(problem) => self.message = Some(problem),
            },
            Action::SetViewMode(mode) => self.set_view_mode(mode),
            // Both of the rules this used to state -- leave a maximise, and never leave the window
            // with nothing in it -- are in `show_a_panel` now, where `unluminous-cli explorer show`
            // and the two drop targets reach them as well (`task-1984` A9).
            Action::ToggleExplorer => {
                self.show_a_panel(dock::Panel::Explorer, !self.explorer_visible)
            }
            // The pane holding the keyboard, or the editing area when it is the one holding it. Which is
            // the same question the zoom keys ask, and it is asked in one place. `task-1771`.
            Action::ToggleMaximisedPane => {
                let pane = self.the_pane_the_keys_hold();
                self.toggle_maximised(pane);
            }
            Action::ToggleEditor => {
                self.leave_the_maximised_pane();
                let hiding = self.editor_visible;
                self.editor_visible = !self.editor_visible;
                // Hiding it with nothing else showing shows the explorer, rather than the button doing nothing.
                // One rule stated in both directions: there is always something to look at.
                if hiding && !self.anything_is_showing_in_the_panes() {
                    self.explorer_visible = true;
                }
            }
            Action::ToggleLineNumbers => {
                self.settings.line_numbers = !self.settings.line_numbers;
                self.unsaved_settings = true;
            }
            // **The keys zoom whatever has them.** `task-1771` asks for every pane to be zoomable, and a
            // shortcut that meant "make the editor's font bigger" while somebody was working in the file
            // tree would be a shortcut that does nothing where they are looking. Which pane that is comes
            // from `Focus`, which is the one value in the window that says who holds the keyboard.
            Action::ChangeFontSize { larger }
                if self.the_zoom_keys_go_to_a_modal(Some(if larger { 1 } else { -1 })) => {}
            Action::ResetFontSize if self.the_zoom_keys_go_to_a_modal(None) => {}
            // **A browser node under the pointer takes the canvas's zoom keys** (`task-2336`): *"When hovering over
            // browser node, CMD + and - should zoom/enlarge the web browser content."* The step the modifier wheel
            // over the node takes, through `zoom_a_node`, and `Reset Font Size` puts the page back at its own size.
            Action::ChangeFontSize { larger } if self.the_keys_zoom_a_browser_node().is_some() => {
                if let Some(node) = self.the_keys_zoom_a_browser_node() {
                    self.zoom_a_node(node, if larger { 1 } else { -1 });
                }
            }
            Action::ResetFontSize if self.the_keys_zoom_a_browser_node().is_some() => {
                if let Some(node) = self.the_keys_zoom_a_browser_node() {
                    self.realm.live.set_page_zoom(node, 1.0);
                }
            }
            // A browser tab's keys zoom its page. `task-2255`.
            Action::ChangeFontSize { larger }
                if self.the_pane_the_keys_zoom().is_none() && self.files.active().is_browser() =>
            {
                if let Some(id) = self.files.active().browser.as_ref().map(|tab| tab.id) {
                    self.step_the_page_zoom(id, larger);
                }
            }
            Action::ResetFontSize
                if self.the_pane_the_keys_zoom().is_none() && self.files.active().is_browser() =>
            {
                if let Some(id) = self.files.active().browser.as_ref().map(|tab| tab.id) {
                    self.reset_the_page_zoom(id);
                }
            }
            Action::ChangeFontSize { larger } => match self.the_pane_the_keys_zoom() {
                Some(panel) => self.step_the_zoom_of(panel, if larger { 1 } else { -1 }, None),
                // On a tab showing a picture the same keys zoom the picture. `task-1658` asks for
                // control and plus to zoom an image, and one shortcut meaning "make what I am looking
                // at bigger" is what a person expects of it.
                None => {
                    let area = self.editor_area.size();
                    match self.files.active_mut().picture.as_mut() {
                        Some(picture) => picture.step_zoom(larger, area),
                        None => {
                            // About the caret, which is what a person zooming with the keyboard is
                            // looking at. `task-1672`.
                            self.anchor_the_view_at_the_caret();
                            self.set_font_size(settings::step_font_size(
                                self.settings.font_size,
                                larger,
                            ))
                        }
                    }
                }
            },
            Action::ResetFontSize => match self.the_pane_the_keys_zoom() {
                Some(panel) => self.reset_the_zoom_of(panel),
                None => match self.files.active_mut().picture.as_mut() {
                    Some(picture) => picture.fit(),
                    None => {
                        self.anchor_the_view_at_the_caret();
                        self.set_font_size(settings::DEFAULT_FONT_SIZE)
                    }
                },
            },
            Action::ToggleTerminal => {
                let showing = !self.terminal.visible;
                self.show_the_terminal_tile(showing);
            }
            Action::CloseTab => {
                let index = self.files.active_index();
                self.close_tab(index);
            }
            Action::CloseOtherTabs => self.close_tabs_beside(true, true),
            Action::CloseTabsToTheLeft => self.close_tabs_beside(true, false),
            Action::CloseTabsToTheRight => self.close_tabs_beside(false, true),
            // A tab keeps what was laid out for it while it is hidden; see `show_tab`.
            Action::NextTab => self.files.next(),
            Action::PreviousTab => self.files.previous(),
            // The panes. Each is one call on `OpenFiles`, which is where the rules about panes live,
            // so a split made from a menu and a split made from the command line are the same split.
            Action::SplitRight => {
                self.files.split_right();
                self.focus = Focus::Editor;
            }
            Action::MoveTabRight => {
                if !self.files.move_tab(true) {
                    self.message = Some("There is no pane to the right of this one.".to_owned());
                }
            }
            Action::MoveTabLeft => {
                if !self.files.move_tab(false) {
                    self.message = Some("There is no pane to the left of this one.".to_owned());
                }
            }
            Action::Unsplit => {
                if !self.files.unsplit() {
                    self.message = Some("The editing area is not split.".to_owned());
                }
            }
            Action::UnsplitAll => {
                if !self.files.unsplit_all() {
                    self.message = Some("The editing area is not split.".to_owned());
                }
            }
            Action::NextPane => {
                self.files.next_pane();
                self.focus = Focus::Editor;
            }
            Action::PreviousPane => {
                self.files.previous_pane();
                self.focus = Focus::Editor;
            }
            Action::SelectOpenFile => self.select_the_open_file(),
            Action::NewTerminalTab => {
                self.show_the_terminal_tile(true);
                self.new_terminal_tab();
            }
            Action::PreviousTerminalPrompt | Action::NextTerminalPrompt => {
                let forward = matches!(action, Action::NextTerminalPrompt);
                self.message = Some(self.jump_to_a_terminal_prompt(forward).to_owned());
            }
            Action::Termoil(command) => {
                if let Some(ctx) = self.context.clone() {
                    self.message = Some(self.run_a_termoil_command(command, &ctx));
                }
            }
            Action::SetTerminalShader(name) => {
                self.message = Some(match self.set_the_terminal_shader(&name) {
                    Ok(said) | Err(said) => said,
                });
            }
            Action::SetTerminalCursorEffect(name) => {
                self.message = Some(match self.set_the_terminal_cursor_effect(&name) {
                    Ok(said) | Err(said) => said,
                });
            }
            Action::SetTerminalTheme(name) => {
                self.message = Some(match self.set_the_terminal_theme(&name) {
                    Ok(said) | Err(said) => said,
                });
            }
            Action::RenameTerminalTab => {
                let index = self.terminal.tabs.active_index();
                match self.terminal.tabs.names().get(index) {
                    Some(name) => {
                        self.prompt = Some(Prompt::new(
                            "Rename Terminal Tab",
                            "What this tab is called in the strip. The name stays put when the program in it sets a title of its own.",
                            name,
                            "Rename",
                            Purpose::RenameTerminalTab(index),
                        ));
                    }
                    None => self.message = Some("There is no terminal tab to rename.".to_owned()),
                }
            }
            Action::ToggleDebugTile => {
                let showing = self.debug_panel.visible;
                self.show_the_debug_tile(!showing);
            }
            // `None` for the position: a menu row can only say "the left", and the end of that side
            // is where a person who did not aim means. The drag is what says before or after, and
            // `unluminous-cli panel dock --position` is what says it in a script.
            Action::Dock { panel, side } => self.dock_the_panel(panel, side, None),
            Action::FillSide(side) => {
                let fills = self.panes.dock.fills(side);
                self.fill_a_side(side, !fills);
            }
            Action::ResetPanelLayout => self.reset_the_panel_layout(),
            Action::Realm(what) => self.run_a_realm_action(what),
            Action::ToggleRunTile => {
                let showing = !self.run.visible;
                self.show_the_run_tile(showing);
            }
            Action::CloseTerminalTab => {
                let index = self.terminal.tabs.active_index();
                self.terminal.tabs.close(index);
                if self.terminal.tabs.is_empty() {
                    self.terminal.visible = false;
                    self.focus = Focus::Editor;
                }
            }
            other => unreachable!("{other:?} is not handled by a_view_entry"),
        }
    }

    /// The Run menu, and the Debug entries drawn inside it.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn a_run_entry(&mut self, action: Action) {
        match action {
            Action::Debug(what) => self.debug_a_configuration(what),
            // The reason is already in the status bar, which is the whole of what a menu can say
            // about a run that would not start. It is the command line that needed it as a value,
            // and `cli_run_do` is what takes it.
            Action::Run(what) => {
                let _ = self.run_a_configuration(what);
            }
            other => unreachable!("{other:?} is not handled by a_run_entry"),
        }
    }

    /// The explorer's own right click menu: making, copying, moving and throwing away a file.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn an_explorer_entry(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::NewFile(folder) => {
                self.prompt = Some(Prompt::new(
                    "New File",
                    &format!(
                        "A new, empty file in {}. Any extension: example.txt, test.json, main.rs.",
                        crate::services::paths::the_useful_end_of(&folder.display().to_string())
                    ),
                    "example.txt",
                    "Create",
                    Purpose::NewFile(folder),
                ));
            }
            Action::NewFolder(folder) => {
                self.prompt = Some(Prompt::new(
                    "New Folder",
                    &format!("A new folder inside {}.", folder.display()),
                    "folder",
                    "Create",
                    Purpose::NewFolder(folder),
                ));
            }
            // Every chosen row when the one named is among them, so a right click on one of several
            // chosen rows cuts all of them, the way it does in a file manager (`task-2194`).
            Action::CutPath(path) => self.hold_for_pasting(self.choice_including(&path), true),
            Action::CopyPath(path) => self.hold_for_pasting(self.choice_including(&path), false),
            Action::CopyPathReference(path) => ctx.copy_text(path.display().to_string()),
            Action::PasteInto(folder) => self.paste_into_folder(&folder),
            Action::RenamePath(path) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.prompt = Some(Prompt::new(
                    "Rename",
                    &format!("Rename {}.", path.display()),
                    &name,
                    "Rename",
                    Purpose::Rename(path),
                ));
            }
            Action::DeletePath(path) => self.ask_before_deleting(&path),
            Action::RevealPath(path) => {
                launcher::reveal(&path);
            }
            Action::ReloadPath(path) => {
                self.reload_from_disk(&path, false);
            }
            other => unreachable!("{other:?} is not handled by an_explorer_entry"),
        }
    }

    /// The Unluminous menu, less the two entries that belong to another menu as well.
    ///
    /// Reached only from [`Self::run_action`], which is what decides that an action is one of
    /// these, so the last arm cannot happen.
    fn an_unluminous_entry(&mut self, action: Action) {
        match action {
            Action::About => {
                // One modal at a time, which is what opening any of the others does.
                self.close_every_modal();
                self.about = Some(About::current());
            }
            Action::CheckForUpdates => self.check_for_updates(),
            // A row of `Check for Updates -> Stable` or `-> Nightly` (`task-2328`).
            Action::InstallVersion { channel, version } => {
                // `install_a_version` writes the status bar or raises a toast itself, so only a
                // refusal is left to say here.
                if let Err(problem) = self.install_a_version(channel, version, true) {
                    self.toasts.say(problem, crate::components::toast::Kind::Problem)
                }
            }
            Action::FollowChannel(channel) => {
                self.settings.update_channel = channel;
                self.unsaved_settings = true;
                self.message = Some(format!(
                    "Unluminous now follows the {} channel. Check Now asks it.",
                    channel.name()
                ));
            }
            Action::LoadVersions => {
                self.message = Some("Loading the stable and nightly versions...".to_owned());
                self.fetch_the_version_lists();
            }
            Action::ReportIssue => self.open_the_report(),
            Action::PairPhone => self.open_the_pair_dialog(),
            Action::OpenSetup => self.open_the_setup(),
            other => unreachable!("{other:?} is not handled by an_unluminous_entry"),
        }
    }
}
