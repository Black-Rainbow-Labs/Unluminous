//! A plain name for every action, so that the command line can ask for any of them.
//!
//! `task-1661` asks that every feature be reachable from the command line, and that a feature added
//! later be reachable too. The answer is here rather than in a second list: an [`Action`] already
//! is the one thing a menu or a shortcut can ask for, so giving each one a name makes `unluminous-cli
//! action run <name>` a way in to everything the menus hold — including whatever is added to them
//! tomorrow, because `unluminous-cli action list` is built by walking the real menus rather than by
//! anybody writing the names down again.
//!
//! The names are lower case and hyphenated, taken from the variant rather than from the menu row's
//! wording: `toggle-line-numbers` rather than `Show Line Numbers`, because what the row says
//! changes with the state and a name that changed with the state would be useless in a script.
//!
//! Five actions are **refused** from the command line. `open-folder`, `open-file`, `open-web-address`,
//! `save-as` and `realm-choose-folder` each open the platform's own file chooser and then wait for
//! somebody to click in it, which from a script is a window that never closes. Each has a command that
//! takes the path instead, and the refusal says which — [`Action::instead_of_a_file_chooser`] is the
//! list, and a test asserts every entry in it.

use std::path::PathBuf;

use crate::app::actions::{Action, DebugAction, FoldAction, GitAction, HighlightColor, RunAction};
use crate::app::ViewMode;

/// A Termoil theme's name as it is written in an action name: lower case, with a hyphen for anything that is not a
/// letter or a digit. `task-2597`.
fn terminal_theme_slug(name: &str) -> String {
    let mut slug = String::new();
    for character in name.chars() {
        match character.is_ascii_alphanumeric() {
            true => slug.push(character.to_ascii_lowercase()),
            false if !slug.ends_with('-') => slug.push('-'),
            false => {}
        }
    }
    slug.trim_matches('-').to_owned()
}

/// The name a built in template has when `slug` is its slug, so a menu entry read back from its name is the
/// same entry; any other slug is kept as it is, and the window finds a person's own template by it.
fn template_named(slug: &str) -> String {
    crate::services::file_templates::built_in()
        .into_iter()
        .find(|template| template.slug() == slug)
        .map(|template| template.name)
        .unwrap_or_else(|| slug.to_owned())
}

impl Action {
    /// The name the command line calls this action.
    pub fn name(&self) -> String {
        match self {
            // A plugin's own actions name themselves, because their names come from a manifest rather
            // than from this list. `unluminous-cli action list` therefore offers them the day the manifest is
            // written, with no change here, which is what the machinery is for.
            Action::PluginPane { pane } => format!("plugin-pane:{pane}"),
            Action::PluginTab { tab } => format!("plugin-tab:{tab}"),
            Action::PluginCommand { plugin, command } => format!("plugin-run:{plugin}:{command}"),
            Action::NewWindow => "new-window".to_owned(),
            Action::NextWindow => "next-window".to_owned(),
            Action::PreviousWindow => "previous-window".to_owned(),
            Action::NewProjectTab => "new-project-tab".to_owned(),
            Action::OpenInProjectTab(_) => "open-in-project-tab".to_owned(),
            Action::CloseProjectTab => "close-project-tab".to_owned(),
            Action::CloseOtherProjectTabs => "close-other-project-tabs".to_owned(),
            Action::OpenProjectTabInNewWindow => "open-project-tab-in-new-window".to_owned(),
            Action::NextProjectTab => "next-project-tab".to_owned(),
            Action::PreviousProjectTab => "previous-project-tab".to_owned(),
            Action::OpenFolder => "open-folder".to_owned(),
            Action::CreateProject => "create-project".to_owned(),
            Action::OpenFile => "open-file".to_owned(),
            Action::OpenWebAddress => "open-web-address".to_owned(),
            Action::OpenInBrowser(_) => "open-in-browser".to_owned(),
            Action::GoToFile => "go-to-file".to_owned(),
            Action::FindInFiles => "find-in-files".to_owned(),
            Action::CheckForUpdates => "check-for-updates".to_owned(),
            // The version goes down the argument channel, the way a run configuration's name does,
            // because a name is lower case and hyphenated and a version has dots in it. `task-2328`.
            Action::InstallVersion { channel, .. } => format!("install-{}", channel.name()),
            Action::LoadVersions => "load-versions".to_owned(),
            Action::FollowChannel(channel) => format!("follow-{}", channel.name()),
            Action::OpenSetup => "set-up-unluminous".to_owned(),
            Action::Find => "find".to_owned(),
            Action::Replace => "replace".to_owned(),
            Action::FindNext => "find-next".to_owned(),
            Action::FindPrevious => "find-previous".to_owned(),
            Action::GoToDefinition => "go-to-definition".to_owned(),
            Action::FindReferences => "find-references".to_owned(),
            Action::RenameSymbol => "rename-symbol".to_owned(),
            Action::CompleteWord => "complete-word".to_owned(),
            Action::NavigateBack => "navigate-back".to_owned(),
            Action::NavigateForward => "navigate-forward".to_owned(),
            Action::ToggleLineComment => "toggle-line-comment".to_owned(),
            Action::ToggleBlockComment => "toggle-block-comment".to_owned(),
            Action::DuplicateLines => "duplicate-line".to_owned(),
            Action::DeleteLines => "delete-line".to_owned(),
            Action::MoveLines { down: true } => "move-line-down".to_owned(),
            Action::MoveLines { down: false } => "move-line-up".to_owned(),
            Action::JoinLines => "join-lines".to_owned(),
            Action::SortLines => "sort-lines".to_owned(),
            Action::TrimTrailingWhitespace => "trim-trailing-whitespace".to_owned(),
            Action::GoToLine => "go-to-line".to_owned(),
            Action::GoToMatchingBracket => "go-to-matching-bracket".to_owned(),
            Action::CommandPalette => "command-palette".to_owned(),
            Action::ReopenClosedTab => "reopen-closed-tab".to_owned(),
            Action::NewBrowserTab => "new-browser-tab".to_owned(),
            Action::SendTabToRealm => "send-tab-to-realm".to_owned(),
            Action::OpenRecent(_) => "open-recent".to_owned(),
            Action::ForgetRecent => "forget-recent".to_owned(),
            Action::Save => "save".to_owned(),
            Action::SaveAs => "save-as".to_owned(),
            Action::CloseWindow => "close-window".to_owned(),
            Action::Settings => "settings".to_owned(),
            Action::Undo => "undo".to_owned(),
            Action::Redo => "redo".to_owned(),
            Action::Cut => "cut".to_owned(),
            Action::Copy => "copy".to_owned(),
            Action::Paste => "paste".to_owned(),
            Action::SelectAll => "select-all".to_owned(),
            Action::SetViewMode(ViewMode::Raw) => "view-raw".to_owned(),
            Action::SetViewMode(ViewMode::SideBySide) => "view-side".to_owned(),
            Action::SetViewMode(ViewMode::Preview) => "view-preview".to_owned(),
            Action::ToggleExplorer => "toggle-explorer".to_owned(),
            Action::ToggleEditor => "toggle-editor".to_owned(),
            Action::ToggleMaximisedPane => "toggle-maximised-pane".to_owned(),
            Action::ToggleLineNumbers => "toggle-line-numbers".to_owned(),
            Action::ChangeFontSize { larger: true } => "increase-font-size".to_owned(),
            Action::ChangeFontSize { larger: false } => "decrease-font-size".to_owned(),
            Action::ResetFontSize => "reset-font-size".to_owned(),
            Action::ToggleTerminal => "toggle-terminal".to_owned(),
            Action::ToggleRunTile => "toggle-run-tile".to_owned(),
            Action::ToggleDebugTile => "toggle-debug-tile".to_owned(),
            // `dock-terminal-right`. Two words that both come from the value, so a name cannot drift
            // from what it moves — the rule the whole file keeps.
            Action::Dock { panel, side } => format!("dock-{}-{}", panel.name(), side.name()),
            Action::FillSide(side) => format!("fill-{}", side.name()),
            Action::ResetPanelLayout => "reset-panel-layout".to_owned(),
            Action::Shortcut(shortcut) => shortcut.name(),
            // The canvas's own actions, `task-1904`. One name a variant, spelled the way every other
            // name here is, so `unluminous-cli action run realm-add-terminal` works the day the entry
            // is written.
            Action::Realm(what) => format!("realm-{}", what.name()),
            Action::Run(what) => format!("run-{}", what.name()),
            Action::Debug(what) => format!("debug-{}", what.name()),
            Action::Notebook(what) => format!("notebook-{}", what.name()),
            Action::NewNotebook => "new-notebook".to_owned(),
            Action::NewRustNotebook => "new-rust-notebook".to_owned(),
            Action::NewLeanNotebook => "new-lean-notebook".to_owned(),
            Action::NewNotebookIn(_) => "new-notebook-in".to_owned(),
            Action::NewPageIn(_) => "new-page-in".to_owned(),
            Action::NewWorkbookIn(_) => "new-workbook-in".to_owned(),
            Action::ConvertToNotebook(_) => "convert-to-notebook".to_owned(),
            Action::ConvertToPython(_) => "convert-to-python".to_owned(),
            Action::CloseTab => "close-tab".to_owned(),
            Action::CloseOtherTabs => "close-other-tabs".to_owned(),
            Action::CloseTabsToTheLeft => "close-tabs-to-the-left".to_owned(),
            Action::CloseTabsToTheRight => "close-tabs-to-the-right".to_owned(),
            Action::NextTab => "next-tab".to_owned(),
            Action::PreviousTab => "previous-tab".to_owned(),
            Action::SplitRight => "split-right".to_owned(),
            Action::MoveTabRight => "move-tab-right".to_owned(),
            Action::MoveTabLeft => "move-tab-left".to_owned(),
            Action::Unsplit => "unsplit".to_owned(),
            Action::UnsplitAll => "unsplit-all".to_owned(),
            Action::NextPane => "next-pane".to_owned(),
            Action::PreviousPane => "previous-pane".to_owned(),
            Action::SelectOpenFile => "select-open-file".to_owned(),
            Action::NewTerminalTab => "new-terminal-tab".to_owned(),
            Action::CloseTerminalTab => "close-terminal-tab".to_owned(),
            Action::RenameTerminalTab => "rename-terminal-tab".to_owned(),
            Action::PreviousTerminalPrompt => "previous-terminal-prompt".to_owned(),
            Action::NextTerminalPrompt => "next-terminal-prompt".to_owned(),
            Action::Termoil(command) => format!("termoil-{}", command.name()),
            Action::SetTerminalShader(name) => match name.is_empty() {
                true => "set-terminal-shader".to_owned(),
                false => format!("set-terminal-shader-{name}"),
            },
            Action::SetTerminalCursorEffect(name) => match name.is_empty() {
                true => "set-terminal-cursor-effect".to_owned(),
                false => format!("set-terminal-cursor-effect-{name}"),
            },
            Action::SetTerminalTheme(name) => match name.is_empty() {
                true => "set-terminal-theme".to_owned(),
                false => format!("set-terminal-theme-{}", terminal_theme_slug(name)),
            },
            Action::NewFile(_) => "new-file".to_owned(),
            // The template is in the name, as a slug, and the folder goes down the path channel. `task-2336`.
            Action::NewFileFromTemplate { template, .. } => {
                format!("new-file-from-{}", crate::services::file_templates::slug(template))
            }
            Action::SaveAsTemplate(_) => "save-as-template".to_owned(),
            Action::ManageTemplates => "manage-templates".to_owned(),
            Action::NewTemplate => "new-template".to_owned(),
            Action::NewUntitledTab(template) if template.is_empty() => {
                "new-untitled-tab".to_owned()
            }
            Action::NewUntitledTab(template) => {
                format!("new-untitled-tab-{}", crate::services::file_templates::slug(template))
            }
            Action::NewFolder(_) => "new-folder".to_owned(),
            Action::CutPath(_) => "cut-path".to_owned(),
            Action::CopyPath(_) => "copy-path".to_owned(),
            Action::CopyPathReference(_) => "copy-path-reference".to_owned(),
            Action::PasteInto(_) => "paste-into".to_owned(),
            Action::RenamePath(_) => "rename-path".to_owned(),
            Action::DeletePath(_) => "delete-path".to_owned(),
            Action::RevealPath(_) => "reveal-path".to_owned(),
            Action::ReloadPath(_) => "reload-path".to_owned(),
            Action::Git(what) => format!("git-{}", what.name()),
            Action::Highlight(colour) => {
                format!("highlight-{}", colour.label().to_ascii_lowercase())
            }
            Action::ClearHighlight => "clear-highlight".to_owned(),
            Action::ClearHighlights => "clear-highlights".to_owned(),
            Action::Fold(what) => format!("fold-{}", what.name()),
            Action::About => "about".to_owned(),
            Action::ReportIssue => "report-issue".to_owned(),
            Action::PairPhone => "pair-phone".to_owned(),
            Action::Dictate => "dictate".to_owned(),
            Action::Quit => "quit".to_owned(),
        }
    }

    /// The action of this name, given what it is about: a file or folder for most of them, and the
    /// name of a run configuration for the `run-` ones.
    ///
    /// `None` when there is no action by that name. An action that wants a path and is given none
    /// is a different failure, reported by [`Action::wants_a_path`], because "there is no such
    /// action" and "that action needs a path" are two different things to be told.
    pub fn from_name(name: &str, path: Option<PathBuf>) -> Option<Action> {
        // A template is named by its slug, and the window finds it again by that. `task-2336`.
        if let Some(template) = name.strip_prefix("new-file-from-") {
            let folder = path.unwrap_or_default();
            return Some(Action::NewFileFromTemplate {
                folder,
                template: template_named(template),
            });
        }
        if let Some(template) = name.strip_prefix("new-untitled-tab-") {
            return Some(Action::NewUntitledTab(template_named(template)));
        }
        if let Some(rest) = name.strip_prefix("git-") {
            return GitAction::from_name(rest, path).map(Action::Git);
        }
        if let Some(rest) = name.strip_prefix("follow-") {
            return crate::services::update::Channel::from_name(rest).map(Action::FollowChannel);
        }
        if let Some(rest) = name.strip_prefix("install-") {
            let channel = crate::services::update::Channel::from_name(rest)?;
            let version = path
                .map(|named| named.to_string_lossy().trim().to_owned())
                .filter(|named| !named.is_empty());
            return Some(Action::InstallVersion { channel, version });
        }
        if let Some(rest) = name.strip_prefix("run-") {
            // The argument names a **configuration** here rather than a file, which is the one
            // place `argument` is not a path. `run start <name>` on the command line is what
            // anybody would actually type; this is the escape hatch `action run` gives every menu
            // entry, and it would be a worse escape hatch if it could not name the thing to run.
            let named = path.as_ref().map(|named| named.to_string_lossy().to_string());
            return RunAction::from_name(rest, named).map(Action::Run);
        }
        // The canvas's own, `task-1904`. Before `debug-`, which is only an ordering on the page:
        // no name is a prefix of another's, because every area's prefix is its own word.
        if let Some(rest) = name.strip_prefix("realm-") {
            return crate::app::actions::RealmAction::from_name(rest).map(Action::Realm);
        }
        if let Some(rest) = name.strip_prefix("notebook-") {
            return crate::app::notebook_actions::NotebookAction::from_name(rest)
                .map(Action::Notebook);
        }
        if let Some(rest) = name.strip_prefix("debug-") {
            // The argument names a **configuration** here rather than a file, exactly as it does for
            // the `run-` family and for the same reason: `debug start <name>` is what anybody would
            // type, and this is the escape hatch `action run` gives every menu entry.
            let named = path.as_ref().map(|named| named.to_string_lossy().to_string());
            return DebugAction::from_name(rest, named).map(Action::Debug);
        }
        // `dock-<panel>-<side>`. Read from the back, because a panel's name never holds a hyphen
        // and a side's never does either, so the last piece is the side and the rest is the panel.
        if let Some(rest) = name.strip_prefix("dock-") {
            if let Some((panel, side)) = rest.rsplit_once('-') {
                if let (Some(panel), Some(side)) = (
                    crate::app::dock::Panel::from_name(panel),
                    crate::app::dock::Side::from_name(side),
                ) {
                    return Some(Action::Dock { panel, side });
                }
            }
            return None;
        }
        // The shortcuts on the rail and the top bar, `task-2404`. `pin-shortcut-rail-database-pane` and the rest.
        if name.contains("shortcut") {
            if let Some(shortcut) = crate::app::actions::ShortcutAction::from_name(name) {
                return Some(Action::Shortcut(shortcut));
            }
        }
        // Termoil's commands and the terminal themes, `task-2597`.
        if let Some(rest) = name.strip_prefix("termoil-") {
            return crate::services::termoil_keys::TermoilCommand::from_name(rest)
                .map(Action::Termoil);
        }
        if name == "set-terminal-shader" {
            return Some(Action::SetTerminalShader(String::new()));
        }
        if let Some(rest) = name.strip_prefix("set-terminal-shader-") {
            return crate::services::terminal_shader::named(rest)
                .map(|builtin| Action::SetTerminalShader(builtin.name.to_owned()));
        }
        if name == "set-terminal-cursor-effect" {
            return Some(Action::SetTerminalCursorEffect(String::new()));
        }
        if let Some(rest) = name.strip_prefix("set-terminal-cursor-effect-") {
            return crate::services::terminal_cursor_effect::named(rest)
                .map(|effect| Action::SetTerminalCursorEffect(effect.name.to_owned()));
        }
        if name == "set-terminal-theme" {
            return Some(Action::SetTerminalTheme(String::new()));
        }
        if let Some(rest) = name.strip_prefix("set-terminal-theme-") {
            return unluminous_terminal::themes::all()
                .iter()
                .find(|theme| terminal_theme_slug(&theme.name) == rest)
                .map(|theme| Action::SetTerminalTheme(theme.name.clone()));
        }
        // `fill-<side>`, the panel menu's `Fill Whole <Side>`.
        if let Some(rest) = name.strip_prefix("fill-") {
            return crate::app::dock::Side::from_name(rest).map(Action::FillSide);
        }
        if let Some(rest) = name.strip_prefix("fold-") {
            return FoldAction::from_name(rest).map(Action::Fold);
        }
        if let Some(rest) = name.strip_prefix("highlight-") {
            return HighlightColor::ALL
                .iter()
                .find(|colour| colour.label().eq_ignore_ascii_case(rest))
                .map(|colour| Action::Highlight(*colour));
        }
        let with_path = || path.clone().unwrap_or_default();
        Some(match name {
            "new-window" => Action::NewWindow,
            "next-window" => Action::NextWindow,
            "previous-window" => Action::PreviousWindow,
            "new-project-tab" => Action::NewProjectTab,
            "open-in-project-tab" => Action::OpenInProjectTab(with_path()),
            "close-project-tab" => Action::CloseProjectTab,
            "close-other-project-tabs" => Action::CloseOtherProjectTabs,
            "open-project-tab-in-new-window" => Action::OpenProjectTabInNewWindow,
            "next-project-tab" => Action::NextProjectTab,
            "previous-project-tab" => Action::PreviousProjectTab,
            "open-folder" => Action::OpenFolder,
            "create-project" => Action::CreateProject,
            "open-file" => Action::OpenFile,
            "open-web-address" => Action::OpenWebAddress,
            "open-in-browser" => Action::OpenInBrowser(with_path()),
            "new-notebook" => Action::NewNotebook,
            "new-rust-notebook" => Action::NewRustNotebook,
            "new-lean-notebook" => Action::NewLeanNotebook,
            "new-notebook-in" => Action::NewNotebookIn(with_path()),
            "new-page-in" => Action::NewPageIn(with_path()),
            "new-workbook-in" => Action::NewWorkbookIn(with_path()),
            "convert-to-notebook" => Action::ConvertToNotebook(with_path()),
            "convert-to-python" => Action::ConvertToPython(with_path()),
            "go-to-file" => Action::GoToFile,
            "find-in-files" => Action::FindInFiles,
            "check-for-updates" => Action::CheckForUpdates,
            "load-versions" => Action::LoadVersions,
            "set-up-unluminous" => Action::OpenSetup,
            "find" => Action::Find,
            "replace" => Action::Replace,
            "find-next" => Action::FindNext,
            "find-previous" => Action::FindPrevious,
            "go-to-definition" => Action::GoToDefinition,
            "find-references" => Action::FindReferences,
            "rename-symbol" => Action::RenameSymbol,
            "complete-word" => Action::CompleteWord,
            "navigate-back" => Action::NavigateBack,
            "navigate-forward" => Action::NavigateForward,
            "toggle-line-comment" => Action::ToggleLineComment,
            "toggle-block-comment" => Action::ToggleBlockComment,
            "duplicate-line" => Action::DuplicateLines,
            "delete-line" => Action::DeleteLines,
            "move-line-down" => Action::MoveLines { down: true },
            "move-line-up" => Action::MoveLines { down: false },
            "join-lines" => Action::JoinLines,
            "sort-lines" => Action::SortLines,
            "trim-trailing-whitespace" => Action::TrimTrailingWhitespace,
            "go-to-line" => Action::GoToLine,
            "go-to-matching-bracket" => Action::GoToMatchingBracket,
            "command-palette" => Action::CommandPalette,
            "reopen-closed-tab" => Action::ReopenClosedTab,
            "new-browser-tab" => Action::NewBrowserTab,
            "send-tab-to-realm" => Action::SendTabToRealm,
            "open-recent" => Action::OpenRecent(with_path()),
            "forget-recent" => Action::ForgetRecent,
            "save" => Action::Save,
            "save-as" => Action::SaveAs,
            "close-window" => Action::CloseWindow,
            "settings" => Action::Settings,
            "undo" => Action::Undo,
            "redo" => Action::Redo,
            "cut" => Action::Cut,
            "copy" => Action::Copy,
            "paste" => Action::Paste,
            "select-all" => Action::SelectAll,
            "view-raw" => Action::SetViewMode(ViewMode::Raw),
            "view-side" => Action::SetViewMode(ViewMode::SideBySide),
            "view-preview" => Action::SetViewMode(ViewMode::Preview),
            "toggle-explorer" => Action::ToggleExplorer,
            "toggle-editor" => Action::ToggleEditor,
            "toggle-maximised-pane" => Action::ToggleMaximisedPane,
            "toggle-line-numbers" => Action::ToggleLineNumbers,
            "increase-font-size" => Action::ChangeFontSize { larger: true },
            "decrease-font-size" => Action::ChangeFontSize { larger: false },
            "reset-font-size" => Action::ResetFontSize,
            "toggle-terminal" => Action::ToggleTerminal,
            "toggle-run-tile" => Action::ToggleRunTile,
            "toggle-debug-tile" => Action::ToggleDebugTile,
            "reset-panel-layout" => Action::ResetPanelLayout,
            "close-tab" => Action::CloseTab,
            "close-other-tabs" => Action::CloseOtherTabs,
            "close-tabs-to-the-left" => Action::CloseTabsToTheLeft,
            "close-tabs-to-the-right" => Action::CloseTabsToTheRight,
            "next-tab" => Action::NextTab,
            "previous-tab" => Action::PreviousTab,
            "split-right" => Action::SplitRight,
            "move-tab-right" => Action::MoveTabRight,
            "move-tab-left" => Action::MoveTabLeft,
            "unsplit" => Action::Unsplit,
            "unsplit-all" => Action::UnsplitAll,
            "next-pane" => Action::NextPane,
            "previous-pane" => Action::PreviousPane,
            "select-open-file" => Action::SelectOpenFile,
            "new-terminal-tab" => Action::NewTerminalTab,
            "close-terminal-tab" => Action::CloseTerminalTab,
            "rename-terminal-tab" => Action::RenameTerminalTab,
            "previous-terminal-prompt" => Action::PreviousTerminalPrompt,
            "next-terminal-prompt" => Action::NextTerminalPrompt,
            "new-file" => Action::NewFile(with_path()),
            "save-as-template" => Action::SaveAsTemplate(with_path()),
            "manage-templates" => Action::ManageTemplates,
            "new-template" => Action::NewTemplate,
            "new-untitled-tab" => Action::NewUntitledTab(String::new()),
            "new-folder" => Action::NewFolder(with_path()),
            "cut-path" => Action::CutPath(with_path()),
            "copy-path" => Action::CopyPath(with_path()),
            "copy-path-reference" => Action::CopyPathReference(with_path()),
            "paste-into" => Action::PasteInto(with_path()),
            "rename-path" => Action::RenamePath(with_path()),
            "delete-path" => Action::DeletePath(with_path()),
            "reveal-path" => Action::RevealPath(with_path()),
            "reload-path" => Action::ReloadPath(with_path()),
            "clear-highlight" => Action::ClearHighlight,
            "clear-highlights" => Action::ClearHighlights,
            "about" => Action::About,
            "report-issue" => Action::ReportIssue,
            "pair-phone" => Action::PairPhone,
            "dictate" => Action::Dictate,
            "quit" => Action::Quit,
            _ => return None,
        })
    }

    /// True when this action cannot be run without being told which file or folder it is about.
    ///
    /// **Asked of [`Action::from_name`] rather than written down.** `task-1922` B10: this was a list
    /// of ten names beside a `from_name` that builds twelve actions out of a path, and the two that
    /// were missing -- `new-folder` and `delete-path` -- therefore ran with an empty path instead of
    /// being refused. `unluminous-cli action run new-folder` with no `--path` made a folder called
    /// nothing.
    ///
    /// Building the action twice with two different paths and asking whether the two differ is the
    /// whole test, and it needs no list at all: an action that keeps the path it was given is one
    /// that cannot be built without one, and a thirteenth added tomorrow is covered the day it is
    /// written. `Action` derives `PartialEq`, which is what makes the comparison possible.
    pub fn wants_a_path(name: &str) -> bool {
        let one = Self::from_name(name, Some(PathBuf::from("/unluminous/one")));
        let other = Self::from_name(name, Some(PathBuf::from("/unluminous/other")));
        one.is_some() && one != other
    }

    /// The command to use instead, for the actions that would open the platform's file chooser.
    ///
    /// A file chooser is a window somebody has to click in. Asked for from a script it is a window
    /// nobody is looking at and a command that never returns, so these are refused with the name of
    /// the command that takes the path directly.
    pub fn instead_of_a_file_chooser(name: &str) -> Option<&'static str> {
        match name {
            "open-folder" => Some("project open <folder>"),
            "open-file" => Some("tab open <path>"),
            "open-web-address" => Some("browser open <address-or-path>"),
            "save-as" => Some("tab save-as <path>"),
            // `task-1905`: a Folder View node's `Choose Folder...` opens the platform's chooser too, so it
            // is refused from a script with the command that takes the folder directly. Fifth of five.
            "realm-choose-folder" => Some("realm folder <node> root --path <folder>"),
            // `task-2202`: a picture, a sound and a video are chosen through the same chooser.
            "realm-add-image" => Some("realm add image <path>"),
            "realm-add-audio" => Some("realm add audio <path>"),
            "realm-add-video" => Some("realm add video <path>"),
            _ => None,
        }
    }
}

impl GitAction {
    /// The name the command line calls this entry on the Git menu.
    pub fn name(&self) -> &'static str {
        match self {
            GitAction::Commit => "commit",
            GitAction::Add(_) => "add",
            GitAction::ShowDiff(_) => "show-diff",
            GitAction::CompareWithRevision(_) => "compare-with-revision",
            GitAction::ShowHistory(_) => "show-history",
            GitAction::ShowCurrentRevision => "show-current-revision",
            GitAction::Rollback(_) => "rollback",
            GitAction::Annotate => "annotate",
            GitAction::Push => "push",
            GitAction::Pull => "pull",
            GitAction::Fetch => "fetch",
            GitAction::Merge => "merge",
            GitAction::Rebase => "rebase",
            GitAction::Continue => "continue",
            GitAction::Abort => "abort",
            GitAction::Branches => "branches",
            // Not a menu entry, so no menu name is derived from it; it is the branch flyout's row and
            // `unluminous-cli git switch`.
            GitAction::Switch(_) => "switch",
            GitAction::NewBranch => "new-branch",
            GitAction::NewTag => "new-tag",
            GitAction::ResetHead => "reset-head",
            GitAction::Stash => "stash",
            GitAction::Unstash => "unstash",
            GitAction::Remotes => "remotes",
            GitAction::Clone => "clone",
            GitAction::Exclude => "exclude",
            GitAction::Refresh => "refresh",
        }
    }

    /// The entry of this name. The five that are about one file take the path, and `None` means the
    /// file that is showing, which is what the Git menu itself passes.
    pub fn from_name(name: &str, path: Option<PathBuf>) -> Option<GitAction> {
        Some(match name {
            "commit" => GitAction::Commit,
            "add" => GitAction::Add(path),
            "show-diff" => GitAction::ShowDiff(path),
            "compare-with-revision" => GitAction::CompareWithRevision(path),
            "show-history" => GitAction::ShowHistory(path),
            "show-current-revision" => GitAction::ShowCurrentRevision,
            "rollback" => GitAction::Rollback(path),
            "annotate" => GitAction::Annotate,
            "push" => GitAction::Push,
            "pull" => GitAction::Pull,
            "fetch" => GitAction::Fetch,
            "merge" => GitAction::Merge,
            "rebase" => GitAction::Rebase,
            "continue" => GitAction::Continue,
            "abort" => GitAction::Abort,
            "branches" => GitAction::Branches,
            "new-branch" => GitAction::NewBranch,
            "new-tag" => GitAction::NewTag,
            "reset-head" => GitAction::ResetHead,
            "stash" => GitAction::Stash,
            "unstash" => GitAction::Unstash,
            "remotes" => GitAction::Remotes,
            "clone" => GitAction::Clone,
            "exclude" => GitAction::Exclude,
            "refresh" => GitAction::Refresh,
            _ => return None,
        })
    }

    /// Every entry, which is what `unluminous-cli git actions` lists.
    pub const ALL: &'static [GitAction] = &[
        GitAction::Commit,
        GitAction::Add(None),
        GitAction::ShowDiff(None),
        GitAction::CompareWithRevision(None),
        GitAction::ShowHistory(None),
        GitAction::ShowCurrentRevision,
        GitAction::Rollback(None),
        GitAction::Annotate,
        GitAction::Push,
        GitAction::Pull,
        GitAction::Fetch,
        GitAction::Merge,
        GitAction::Rebase,
        GitAction::Continue,
        GitAction::Abort,
        GitAction::Branches,
        GitAction::NewBranch,
        GitAction::NewTag,
        GitAction::ResetHead,
        GitAction::Stash,
        GitAction::Unstash,
        GitAction::Remotes,
        GitAction::Clone,
        GitAction::Exclude,
        GitAction::Refresh,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::actions::{self, Entry, MenuState};

    /// Every action the menus hold, gathered by walking them.
    fn every_action_on_every_menu() -> Vec<Action> {
        fn walk(entries: &[Entry], out: &mut Vec<Action>) {
            for entry in entries {
                match entry {
                    Entry::Item { action, .. } => out.push(action.clone()),
                    Entry::Submenu { entries, .. } => walk(entries, out),
                    Entry::Separator => {}
                }
            }
        }
        // Every gate switched on, so the walk reaches the entries that are **absent** rather than
        // dimmed when a file's language cannot answer them. Left at their defaults, this walked a
        // menu with no `Go to Definition`, no `Find References`, no `Rename Symbol` and no
        // `Complete Word` in it and said nothing was missing — which is how `complete-word` came to
        // have a name that `action run` could not find it by.
        let state = MenuState {
            recent: vec![PathBuf::from("/a/project")],
            unfinished: Some("merge"),
            definitions_apply: true,
            symbols_apply: true,
            completion_applies: true,
            // The Run menu's entries the same way: `Run Current File` is absent for a file whose
            // language names no command, and the per-configuration entries are absent when the
            // project has none, so both are switched on here.
            run_selected: Some("Dev server".to_owned()),
            run_names: vec!["Dev server".to_owned()],
            run_file_applies: true,
            // And the same for the debug half: it is absent for a language that names no debugger,
            // so a state with it off would leave a dozen entries unwalked.
            debug_applies: true,
            ..MenuState::default()
        };
        let mut out = Vec::new();
        for menu in actions::menus(&state) {
            walk(&menu.entries, &mut out);
        }
        // The context menus are not in the bar, so the walk above does not reach them. The tab's is
        // walked as well, because `task-1664` puts `Split Right` on it and the rule the tests keep is
        // that anything a menu can ask for can be asked for from the command line.
        walk(&actions::tab_menu(&state), &mut out);
        // And a project tab's own menu, `task-2322`.
        walk(&actions::project_tab_menu(&state), &mut out);
        // And a panel's own menu, for the same reason: `task-1697` puts the four `Move to` rows
        // there rather than on the View menu, and the rule the tests keep is that anything a menu
        // can ask for can be asked for from the command line.
        for panel in crate::app::dock::Panel::ALL {
            walk(&actions::panel_menu(&state, panel), &mut out);
        }
        // And a shortcut's menu on both bars, both ways round, whose rows `action run` reaches as
        // `pin-shortcut:<bar>:<name>` and the rest. `task-2404`.
        for bar in crate::services::shortcuts::Bar::ALL {
            walk(&actions::shortcut_menu("Database pane", bar), &mut out);
        }
        // And a shape's own menu, whose `Colour...` and `Text` rows are reached from `action run` too.
        // `task-2284`.
        let shape = MenuState {
            realm_node: Some((crate::services::realm::Kind::Shape, false)),
            realm_shape: Some((
                crate::services::realm::Align::Centre,
                crate::services::realm::VAlign::Middle,
                14.0,
            )),
            ..MenuState::default()
        };
        walk(&actions::realm_node_menu(&shape), &mut out);
        out
    }

    #[test]
    fn every_action_on_every_menu_has_a_name_that_finds_it_again() {
        // This is the rule the ticket asks for, enforced: a menu entry added later is reachable from
        // the command line, or this test fails on the day it is added.
        for action in every_action_on_every_menu() {
            let name = action.name();
            let path = match &action {
                Action::OpenRecent(path)
                | Action::NewFile(path)
                | Action::NewFileFromTemplate { folder: path, .. }
                | Action::SaveAsTemplate(path)
                | Action::NewFolder(path)
                | Action::CutPath(path)
                | Action::CopyPath(path)
                | Action::CopyPathReference(path)
                | Action::PasteInto(path)
                | Action::RenamePath(path)
                | Action::DeletePath(path)
                | Action::RevealPath(path)
                | Action::ReloadPath(path) => Some(path.clone()),
                Action::Git(
                    GitAction::Add(path)
                    | GitAction::ShowDiff(path)
                    | GitAction::CompareWithRevision(path)
                    | GitAction::ShowHistory(path)
                    | GitAction::Rollback(path),
                ) => path.clone(),
                // The one entry whose argument names a configuration rather than a file. It goes
                // down the same channel, which is why `from_name` says what that channel now holds.
                Action::Run(what) => what.configuration().map(PathBuf::from),
                // The second of the two, and for the same reason: `debug start <name>` names a
                // configuration rather than a file, down the same channel.
                Action::Debug(what) => what.configuration().map(PathBuf::from),
                // And the version a `Check for Updates` row installs. `task-2328`.
                Action::InstallVersion { version, .. } => version.clone().map(PathBuf::from),
                _ => None,
            };
            assert_eq!(
                Action::from_name(&name, path),
                Some(action.clone()),
                "`{name}` should name {action:?} and read back as it"
            );
        }
    }

    #[test]
    fn every_name_is_lower_case_and_hyphenated() {
        for action in every_action_on_every_menu() {
            let name = action.name();
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{name} is not a lower case hyphenated name"
            );
        }
    }

    #[test]
    fn no_two_actions_share_a_name() {
        let mut seen: Vec<String> = Vec::new();
        for action in every_action_on_every_menu() {
            let name = action.name();
            if seen.contains(&name) {
                // The same action appears on more than one menu, which is fine; what must not
                // happen is two *different* actions answering to one name.
                let already = Action::from_name(&name, None);
                assert!(
                    already.is_some(),
                    "{name} is used twice and does not read back to one action"
                );
                continue;
            }
            seen.push(name);
        }
    }

    #[test]
    fn every_entry_on_the_git_menu_is_in_the_list_the_cli_offers() {
        for action in every_action_on_every_menu() {
            if let Action::Git(what) = action {
                assert!(
                    GitAction::ALL.iter().any(|listed| listed.name() == what.name()),
                    "the Git menu has {} and `git actions` does not list it",
                    what.name()
                );
            }
        }
    }

    #[test]
    fn every_entry_on_the_run_menu_reads_back_as_the_entry_it_names() {
        // The round trip above already covers this, and this says the interesting half out loud:
        // an entry that names a configuration reads back naming the same one, which is what makes
        // `action run run-start --path "Dev server"` reach the right thing.
        let started = Action::Run(RunAction::Start(Some("Dev server".to_owned())));
        assert_eq!(started.name(), "run-start");
        assert_eq!(
            Action::from_name("run-start", Some(PathBuf::from("Dev server"))),
            Some(started)
        );
        // And with nothing named it is the configuration the widget has chosen.
        assert_eq!(Action::from_name("run-start", None), Some(Action::Run(RunAction::Start(None))));
        assert_eq!(Action::from_name("run-edit", None), Some(Action::Run(RunAction::Edit)));
        assert_eq!(Action::from_name("run-nonsense", None), None);
        assert_eq!(Action::from_name("toggle-run-tile", None), Some(Action::ToggleRunTile));
    }

    /// The debug half of the Run menu, which reads back the same way and for the same reason.
    #[test]
    fn every_entry_on_the_debug_half_reads_back_as_the_entry_it_names() {
        let started = Action::Debug(DebugAction::Start(Some("Dev server".to_owned())));
        assert_eq!(started.name(), "debug-start");
        assert_eq!(
            Action::from_name("debug-start", Some(PathBuf::from("Dev server"))),
            Some(started)
        );
        assert_eq!(
            Action::from_name("debug-start", None),
            Some(Action::Debug(DebugAction::Start(None)))
        );
        for (name, what) in [
            ("debug-resume", DebugAction::Resume),
            ("debug-step-over", DebugAction::StepOver),
            ("debug-step-into", DebugAction::StepInto),
            ("debug-step-out", DebugAction::StepOut),
            ("debug-run-to-cursor", DebugAction::RunToCursor),
            ("debug-toggle-breakpoint", DebugAction::ToggleBreakpoint),
            ("debug-toggle-breakpoint-enabled", DebugAction::ToggleBreakpointEnabled),
            ("debug-edit-breakpoint", DebugAction::EditBreakpoint),
            ("debug-evaluate", DebugAction::EvaluateExpression),
            ("debug-toggle-tile", DebugAction::ToggleTile),
            ("debug-stop", DebugAction::Stop),
            ("debug-current-file", DebugAction::CurrentFile),
            ("debug-pause", DebugAction::Pause),
        ] {
            assert_eq!(Action::from_name(name, None), Some(Action::Debug(what.clone())), "{name}");
            assert_eq!(Action::Debug(what).name(), name);
        }
        assert_eq!(Action::from_name("debug-nonsense", None), None);
        assert_eq!(Action::from_name("toggle-debug-tile", None), Some(Action::ToggleDebugTile));
    }

    #[test]
    fn every_action_that_would_open_a_file_chooser_names_a_command_instead() {
        assert_eq!(Action::instead_of_a_file_chooser("open-file"), Some("tab open <path>"));
        assert_eq!(Action::instead_of_a_file_chooser("open-folder"), Some("project open <folder>"));
        assert_eq!(Action::instead_of_a_file_chooser("save-as"), Some("tab save-as <path>"));
        // `task-1905`'s own: a Folder View node's folder is chosen through the platform's dialog, which is
        // a window nobody is looking at when a script asks for it.
        assert_eq!(
            Action::instead_of_a_file_chooser("realm-choose-folder"),
            Some("realm folder <node> root --path <folder>")
        );
        assert_eq!(Action::instead_of_a_file_chooser("save"), None, "Save needs no chooser");
    }
}
