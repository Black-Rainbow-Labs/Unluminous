//! The command line, driven through a real window.
//!
//! Most of these go through the whole of the command line path apart from the socket: the words are
//! parsed against `unluminous_cli::catalogue`, dispatched by `UnluminousApp::run_cli`, and what is
//! checked afterwards is the window's own state — not the reply's opinion of itself. A command that
//! says it opened a file and a window with that file open are two different claims, and only the
//! second one is worth testing.
//!
//! **Two of them do include the socket**, and they are the only tests anywhere that run the real
//! `unluminous-cli` program against a real window: one runs `status --section keyboard` down the
//! channel, and one spawns `mcp serve` and calls a tool through it. They are at the end of the file.
//!
//! **And one of them is a rule rather than a test of anything in particular.**
//! `every_catalogue_command_is_driven_both_ways` drives every command in the catalogue to a success
//! and to a refusal and then walks `catalogue::COMMANDS`, failing and naming any command nothing
//! drove. That is `unluminous-cli/src/documentation.rs`'s own mechanism applied to the window: a
//! command that exists and is not tested is a failing test. Nothing runs this suite on a push, so it
//! is the only thing that will notice a command being added untested.
//!
//! **Not one of the 46 tests here takes a picture.** What a command does to the rendering is
//! covered by the files beside this one, which set the same states up by hand; what is unproven, and
//! what these prove, is that the command line reaches those states at all.

mod common;

use common::*;

use std::sync::OnceLock;

use egui::{vec2, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use unluminous_app::app::actions::Action;
use unluminous_app::app::ViewMode;
use unluminous_app::settings;
use unluminous_app::UnluminousApp;
use unluminous_core::Command;

/// Build a project that initially belongs to an ancestor repository.
///
/// **Not [`fixture`], because the point of it is the repository rather than the file**: `git init`
/// runs in the folder *above* the project.
fn late_repository_project() -> (std::path::PathBuf, std::path::PathBuf) {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_nanos();
    let ancestor = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("_agent_output/task-1701-git-root-refresh/tests")
        .join(format!("{}-{unique}", std::process::id()));
    let project = ancestor.join("project");
    std::fs::create_dir_all(&project).expect("make the late repository project");
    let initialized = unluminous_git::command::run(&ancestor, &["init", "--initial-branch=main"]);
    assert!(initialized.ok, "initialize the ancestor: {}", initialized.message());
    std::fs::write(project.join("before.txt"), "before repository creation\n")
        .expect("write before.txt");
    (ancestor, project)
}

/// A project that becomes a repository while its window is open switches away from its ancestor.
#[test]
fn git_status_rediscovers_a_repository_created_after_the_window_opened() {
    let (ancestor, project) = late_repository_project();
    let mut harness = harness_in(&project);
    settle(&mut harness, "the ancestor repository", |app| {
        app.git.as_ref().is_some_and(|git| !git.is_busy())
    });
    let before = did(&mut harness, "git status --json");
    assert_eq!(before["rootRelation"], "ancestor");
    assert_eq!(
        std::path::PathBuf::from(before["root"].as_str().unwrap()).canonicalize().unwrap(),
        ancestor.canonicalize().unwrap()
    );

    let initialized = unluminous_git::command::run(&project, &["init", "--initial-branch=master"]);
    assert!(initialized.ok, "initialize the project: {}", initialized.message());
    std::fs::write(project.join("after.txt"), "after repository creation\n")
        .expect("write after.txt");
    // `git status` reads git at the moment it is asked and answers once the read is back
    // (`task-2274`), so the question that finds the new repository is also the one that answers
    // about it.
    let after = did(&mut harness, "git status --json");
    assert_eq!(after["rootRelation"], "project");
    assert_eq!(after["branch"], "master");
    assert_eq!(after["changed"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        std::path::PathBuf::from(after["root"].as_str().unwrap()).canonicalize().unwrap(),
        project.canonicalize().unwrap()
    );

    let window = did(&mut harness, "status --json");
    assert_eq!(window["git"]["rootRelation"], "project");
    assert_eq!(window["git"]["root"], after["root"]);
    did_while_waiting(&mut harness, "git action add --path after.txt");
    settle(&mut harness, "the project file to be staged", |app| {
        app.git.as_ref().is_some_and(|git| !git.is_busy())
    });
    assert_eq!(ask_git(&project, &["diff", "--cached", "--name-only"]), "after.txt");
}

/// Press at `from` and move through each of `path` before letting go.
///
/// [`drag`] moves once, which is enough for a divider: it starts the drag and ends it in the same
/// motion. The editing area needs more, because the frame a drag *starts* on is the frame the caret
/// is placed on, and it takes a second movement before there is anything selected — which is exactly
/// what a person does with the mouse and is the gesture `task-1666` reported.
fn drag_through(
    harness: &mut Harness<'static, UnluminousApp>,
    from: egui::Pos2,
    path: &[egui::Pos2],
) {
    let modifiers = Modifiers::default();
    harness.input_mut().events.push(egui::Event::PointerMoved(from));
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers,
    });
    steady(harness);
    for at in path {
        harness.input_mut().events.push(egui::Event::PointerMoved(*at));
        steady(harness);
    }
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: *path.last().unwrap_or(&from),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    steady(harness);
}

/// A folder holding one long source file, for the `task-1666` performance tests.
///
/// Written under a name of its own, which is what `git_folder` already does and what keeps two
/// tests from writing over one another.
fn a_folder_with_a_long_source_file(name: &str) -> std::path::PathBuf {
    let source: String = (0..600)
        .map(|i| format!("/// The {i}th one.\nfn line_{i}(value: usize) -> usize {{\n    value + {i}\n}}\n\n"))
        .collect();
    fixture(&format!("unluminous-performance/{name}"), &[("long.rs", &source)])
}

/// `task-2313`: *"When the agent chat has links to functions, the line number is at the bottom of the screen, so I have
/// to scroll down to see the function. It should be at the top."* `editor caret --top` puts the line at the top of the
/// view where a plain `editor caret` scrolls the least, and a link written `path:line` or `path#Lline` in a chat
/// opens the file there too.
#[test]
fn a_jump_to_a_function_puts_its_line_at_the_top_of_the_view() {
    let folder = a_folder_with_a_long_source_file("caret-at-the-top");
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open long.rs --permanent");
    steady(&mut harness);
    steady(&mut harness);
    let top_of = |harness: &Harness<'static, UnluminousApp>, line: usize| {
        harness.state().layout().paragraph_band(line - 1).expect("a line in the file").0
    };

    did(&mut harness, "editor caret --line 1500");
    steady(&mut harness);
    let least = harness.state().files.active().scroll;
    assert!(
        least > 0.0 && least < top_of(&harness, 1500) - 100.0,
        "the plain caret scrolls the least, which leaves the line at the bottom: {least}"
    );

    did(&mut harness, "editor caret --line 900 --top");
    steady(&mut harness);
    let scroll = harness.state().files.active().scroll;
    assert!((scroll - top_of(&harness, 900)).abs() < 2.0, "line 900 is at the top: {scroll}");

    // A link in the chat's Markdown, the way an agent writes one.
    for (link, line) in [("long.rs:2100", 2100), ("long.rs#L300", 300)] {
        unluminous_app::components::markdown_text::ask_to_open_a_link(&harness.ctx.clone(), link);
        steady(&mut harness);
        steady(&mut harness);
        assert_eq!(harness.state().files.active().name(), "long.rs");
        let scroll = harness.state().files.active().scroll;
        assert!((scroll - top_of(&harness, line)).abs() < 2.0, "{link}: scrolled to {scroll}");
        let caret = did(&mut harness, "editor caret");
        assert_eq!(caret["line"], line, "{link}: {caret}");
    }
}

/// `task-1666`. **Dragging a selection must lay nothing out again and colour nothing again.**
///
/// This is the gesture the ticket reported, and the fault behind it was that moving the caret counted
/// as a change to the text: `refresh_layout` and `colour_the_file` were both keyed on
/// `Document::revision()`, which a caret move bumps. So every frame of a drag re-tokenised the file,
/// rebuilt every style span and laid the whole document out — about 650 ms a frame on a file the size
/// of `app/mod.rs`.
#[test]
fn dragging_a_selection_lays_nothing_out_again_and_colours_nothing_again() {
    let folder = a_folder_with_a_long_source_file("drag-selection");
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open long.rs --permanent");
    steady(&mut harness);
    // The file is coloured on the frame after it is opened, so let that happen before anything is
    // measured; otherwise the first drag frame would be charged with work the opening owed.
    steady(&mut harness);

    let laid_out = harness.state().files.active().cached.laid_out_revision;
    let coloured = harness.state().files.active().coloured_revision;
    let text_revision = harness.state().document().text_revision();
    let revision = harness.state().document().revision();
    assert!(coloured.is_some(), "a .rs file is colored by the bundled plugin");

    let area = harness.state().editor_area();
    drag_through(
        &mut harness,
        area.left_top() + vec2(60.0, 30.0),
        &[
            area.left_top() + vec2(120.0, 90.0),
            area.left_top() + vec2(180.0, 170.0),
            area.left_top() + vec2(220.0, 260.0),
        ],
    );
    steady(&mut harness);

    assert!(
        !harness.state().document().selection().is_empty(),
        "the drag should have selected some text"
    );
    assert_eq!(
        harness.state().document().text_revision(),
        text_revision,
        "dragging a selection changes no text"
    );
    assert_eq!(
        harness.state().files.active().cached.laid_out_revision,
        laid_out,
        "so the document was not laid out again"
    );
    assert_eq!(
        harness.state().files.active().coloured_revision,
        coloured,
        "and it was not colored again"
    );
    assert_ne!(
        harness.state().document().revision(),
        revision,
        "the window still knows it has something new to paint"
    );
}

/// The other half: typing really does change the text, so it is laid out again — but only the
/// paragraph that changed. Every other line keeps the position it already had.
#[test]
fn typing_a_letter_lays_out_the_line_it_was_typed_into_and_leaves_the_rest_alone() {
    let folder = a_folder_with_a_long_source_file("typing");
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open long.rs --permanent");
    steady(&mut harness);
    steady(&mut harness);

    let before: Vec<f32> = harness.state().layout().lines.iter().map(|line| line.y).collect();
    let count = before.len();
    assert!(count > 2000, "the fixture is meant to be long: {count} lines");

    // Into the middle of the file, so there is plenty above it and plenty below it.
    let middle = harness.state().document().text().len_bytes() / 2;
    harness.state_mut().command(Command::PlaceCaret { offset: middle, extend: false });
    steady(&mut harness);
    harness.state_mut().command(Command::Insert("X".to_owned()));
    steady(&mut harness);

    let after: Vec<f32> = harness.state().layout().lines.iter().map(|line| line.y).collect();
    assert_eq!(after.len(), count, "a letter typed into a line adds no lines");
    assert_eq!(after, before, "and moves none of them");
    assert!(
        harness.state().document().text().to_string().contains("X"),
        "the letter really was typed"
    );
}

#[test]
fn the_command_line_opens_a_file_into_a_tab() {
    let mut harness = harness_in(&sample_folder());
    let result = did(&mut harness, "tab open readme.md");
    assert!(result["path"].as_str().unwrap().ends_with("readme.md"));
    let app = harness.state();
    assert_eq!(app.files.active().name(), "readme.md");
    assert!(
        app.document().text().to_string().contains('#'),
        "the file's real text should be in the document"
    );
}

/// `task-2270`: `tab open` on a file Unluminous cannot show opens the tab that says so, and the answer says it was
/// not rendered and why, so a script can tell.
#[test]
fn a_file_that_cannot_be_shown_opens_and_the_answer_says_so() {
    let mut harness = harness_in(&sample_folder());
    let result = did(&mut harness, "tab open bundle.zip");
    assert_eq!(result["rendered"], false);
    assert!(result["reason"].as_str().is_some_and(|reason| !reason.is_empty()));
    let listed = did(&mut harness, "tab list");
    let row = listed["tabs"]
        .as_array()
        .and_then(|tabs| tabs.iter().find(|tab| tab["name"] == "bundle.zip"))
        .cloned()
        .expect("the tab is listed");
    assert_eq!(row["rendered"], false);
    let readme = did(&mut harness, "tab open readme.md");
    assert_eq!(readme["rendered"], true);
}

/// `task-2270`: the empty part of a tab strip has a menu holding `New Browser Tab`, and the action opens an empty
/// rendered tab with its address field ready to be typed into.
#[test]
fn a_new_browser_tab_opens_empty_with_its_address_field_the_persons() {
    if !unluminous_app::services::browser::SUPPORTED {
        return;
    }
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "action run new-browser-tab");
    steady(&mut harness);
    let app = harness.state();
    let tab = app.files.active();
    assert!(tab.is_browser(), "the tab showing is the new browser tab");
    assert_eq!(tab.name(), "New Tab");
    assert!(tab.editing_address, "what is typed is the person's from the start");
    assert!(tab.typed_address.is_empty());
}

#[test]
fn a_file_that_is_not_there_is_refused_with_a_code_a_script_can_match_on() {
    let mut harness = harness_in(&sample_folder());
    assert_eq!(refused(&mut harness, "tab open nowhere.md"), "not-found");
    assert_eq!(refused(&mut harness, "tab show 99"), "not-found");
    assert_eq!(refused(&mut harness, "settings get appearance.font.colour"), "not-found");
    assert_eq!(refused(&mut harness, "editor undo"), "not-applicable");
}

#[test]
fn the_command_line_moves_between_tabs_by_number_and_by_name() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md --permanent");
    did(&mut harness, "tab open notes.txt --permanent");
    assert_eq!(harness.state().files.len(), 2);
    did(&mut harness, "tab show readme.md");
    assert_eq!(harness.state().files.active().name(), "readme.md");
    did(&mut harness, "tab next");
    assert_eq!(harness.state().files.active().name(), "notes.txt");
    did(&mut harness, "tab show 0");
    assert_eq!(harness.state().files.active().name(), "readme.md");
}

/// **A tab a command opens is a tab of its own, and an editor command can name its file** (`task-2314`).
/// An agent asked to open two files used to end with one, because `tab open` reused the explorer's
/// single click tab, and every editor job was two calls because the commands acted only on the tab
/// that was showing.
#[test]
fn a_command_opens_a_tab_of_its_own_and_an_editor_command_can_name_its_file() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md");
    did(&mut harness, "tab open notes.txt");
    assert_eq!(harness.state().files.len(), 2, "two opens leave two tabs");
    did(&mut harness, "tab open readme.md --transient");
    did(&mut harness, "tab close readme.md --discard");
    let reply = run(&mut harness, "editor text --path readme.md --to-line 1");
    assert!(reply.ok, "{}", reply.message);
    assert!(
        reply.message.starts_with("Opened readme.md"),
        "the answer says the file was opened: {}",
        reply.message
    );
    assert_eq!(harness.state().files.active().name(), "readme.md");
    let again = run(&mut harness, "editor status --path readme.md");
    assert!(
        !again.message.starts_with("Opened"),
        "a file already showing is not opened again: {}",
        again.message
    );
    assert_eq!(refused(&mut harness, "editor text --path no/such/file.md"), "not-found");
}

#[test]
fn the_command_line_types_into_the_document_and_undoes_it() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    let before = harness.state().document().text().to_string();
    did(&mut harness, "editor caret --line 1 --column 1");
    did(&mut harness, "editor insert MARKER");
    assert!(harness.state().document().text().to_string().starts_with("MARKER"));
    did(&mut harness, "editor undo");
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "one undo should put the whole insertion back"
    );
    assert!(!harness.state().document().is_modified(), "the restored disk state is clean");
    did(&mut harness, "tab reload");
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "a clean tab reloads without --discard"
    );
}

#[test]
fn the_caret_lands_where_a_line_and_a_column_say() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    // The sample files are one line each, so the document is given some lines to aim at first.
    did(&mut harness, "editor set-text alpha\\nbravo\\ncharlie");
    let result = did(&mut harness, "editor caret --line 2 --column 3");
    assert_eq!(result["line"], serde_json::json!(2));
    assert_eq!(result["column"], serde_json::json!(3));
    let at = harness.state().caret_position();
    assert_eq!((at.line, at.column), (2, 3), "the status bar should agree");
    // Past the end of a line lands at the end of it rather than being refused.
    let far = did(&mut harness, "editor caret --line 1 --column 99");
    assert_eq!(far["column"], serde_json::json!(6), "the end of `alpha`");
}

/// A negative line was read as no line at all, so `editor caret --line -3` answered where the caret
/// was and reported success; and `editor select --all --none` selected everything. Both are refused.
#[test]
fn a_negative_line_and_two_selections_at_once_are_refused() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    did(&mut harness, "editor set-text alpha\\nbravo\\ncharlie");
    assert_eq!(refused(&mut harness, "editor caret --line -3"), "usage");
    assert_eq!(refused(&mut harness, "editor select --all --none"), "usage");
    assert_eq!(refused(&mut harness, "editor select --none --from-line 1"), "usage");
    // `--by` is a direction, so a negative one is still a move up.
    did(&mut harness, "editor caret --line 2");
    let moved = did(&mut harness, "editor lines move --by -1");
    assert_eq!(moved["moved"], serde_json::json!(true));
    assert_eq!(harness.state().document().text().to_string(), "bravo\nalpha\ncharlie");
    // And the line commands have the delete the keys have.
    let deleted = did(&mut harness, "editor lines delete");
    assert_eq!(deleted["lines"], serde_json::json!(1));
    assert_eq!(harness.state().document().text().to_string(), "alpha\ncharlie");
}

#[test]
fn the_command_line_replaces_the_whole_document_in_one_undo_step() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    let before = harness.state().document().text().to_string();
    did(&mut harness, "editor set-text one\\ntwo");
    assert_eq!(harness.state().document().text().to_string(), "one\ntwo");
    did(&mut harness, "editor undo");
    assert_eq!(harness.state().document().text().to_string(), before);
}

#[test]
fn the_command_line_indents_the_selection_the_way_the_keys_do() {
    // The agent's half of `task-1747`, through the window's own dispatcher: the same command the
    // keys apply, so an indent done by an agent and the same thing done by hand are the same thing.
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    did(&mut harness, "editor set-text one\\ntwo\\nthree");
    did(&mut harness, "editor select --all");
    let result = did(&mut harness, "editor indent");
    assert_eq!(result["lines"], serde_json::json!(3), "all three lines, one step");
    assert_eq!(result["unit"], serde_json::json!("tab"));
    assert_eq!(
        harness.state().document().text().to_string(),
        "\tone\n\ttwo\n\tthree",
        "a tab at the start of each line"
    );
    did(&mut harness, "editor undo");
    assert_eq!(
        harness.state().document().text().to_string(),
        "one\ntwo\nthree",
        "one undo put every line back"
    );
    // The space half, which is what the Space key does.
    did(&mut harness, "editor select --all");
    did(&mut harness, "editor indent --space");
    assert_eq!(harness.state().document().text().to_string(), " one\n two\n three");
    // With nothing selected, the line the caret is on: the tab lands in front of the space that
    // line already carries.
    did(&mut harness, "editor caret --line 2 --column 1");
    did(&mut harness, "editor indent");
    assert_eq!(harness.state().document().text().to_string(), " one\n\t two\n three");
}

#[test]
fn a_view_mode_that_cannot_apply_to_this_file_is_refused_rather_than_silently_ignored() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md --permanent");
    did(&mut harness, "editor view preview");
    assert_eq!(harness.state().view_mode(), ViewMode::Preview);
    did(&mut harness, "tab open program.rs --permanent");
    assert_eq!(refused(&mut harness, "editor view preview"), "not-applicable");
    assert_eq!(harness.state().view_mode(), ViewMode::Raw, "and nothing changed");
}

#[test]
fn a_setting_changed_from_the_command_line_reaches_every_open_tab() {
    // The same rule `set_the_font_everywhere` exists for: the editor's font is one setting for the
    // window, so a change from the command line must not reach only the tab that happens to show.
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md --permanent");
    did(&mut harness, "tab open notes.txt --permanent");
    did(&mut harness, "settings set appearance.font.size 24");
    assert_eq!(harness.state().settings.font_size, 24.0);
    for file in harness.state().files.iter() {
        assert_eq!(
            file.document.active_style().size,
            24.0,
            "{} was left in the old size",
            file.name()
        );
    }
}

#[test]
fn a_setting_outside_its_limits_is_brought_inside_and_one_that_is_not_a_number_is_refused() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "settings set appearance.background.opacity 9");
    assert_eq!(harness.state().settings.opacity, 1.0, "clamped, not refused");
    assert_eq!(refused(&mut harness, "settings set appearance.font.size huge"), "usage");
    assert_eq!(refused(&mut harness, "settings set editor.line_numbers maybe"), "usage");
}

#[test]
fn the_command_line_puts_the_panes_where_it_is_told() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "explorer hide");
    assert!(!harness.state().explorer_visible);
    did(&mut harness, "explorer show");
    assert!(harness.state().explorer_visible);
    did(&mut harness, "explorer width 400");
    assert_eq!(harness.state().panes.explorer_width, 400.0);
    did(&mut harness, "explorer width 9999");
    assert_eq!(
        harness.state().panes.explorer_width,
        settings::EXPLORER_MAX,
        "a pane dragged past its limit comes back inside, however it was dragged"
    );
}

#[test]
fn the_explorer_filter_and_the_tree_are_readable_and_writable_from_the_command_line() {
    let mut harness = harness_in(&sample_folder());
    let result = did(&mut harness, "explorer filter notes");
    assert!(result["matches"].as_u64().unwrap() >= 1);
    assert_eq!(harness.state().filter, "notes");
    did(&mut harness, "explorer filter");
    assert!(harness.state().filter.is_empty(), "no text clears the box");
    let tree = did(&mut harness, "explorer tree --limit 5");
    assert!(tree["total"].as_u64().unwrap() > 0);
    assert!(tree["rows"].as_array().unwrap().len() <= 5, "the limit is honoured");
}

#[test]
fn go_to_file_is_opened_populated_and_accepted_from_the_command_line() {
    let mut harness = harness_in(&sample_folder());
    let opened = did(&mut harness, "modal open go-to-file --query readme");
    assert!(opened["results"].as_u64().unwrap() >= 1);
    assert!(harness.state().go_to_file.is_some(), "the modal is really open");
    let results = did(&mut harness, "modal results --limit 5");
    assert_eq!(results["results"][0]["name"], serde_json::json!("readme.md"));
    let accepted = did(&mut harness, "modal accept 0");
    assert!(accepted["path"].as_str().unwrap().ends_with("readme.md"));
    assert!(harness.state().go_to_file.is_none(), "accepting shuts it");
    assert_eq!(harness.state().files.active().name(), "readme.md");
}

#[test]
fn every_modal_reports_which_one_is_open_and_shuts_when_it_is_cancelled() {
    let mut harness = harness_in(&sample_folder());
    assert_eq!(did(&mut harness, "modal state")["open"], serde_json::Value::Null);
    for (name, extra) in
        [("go-to-file", ""), ("settings", ""), ("find-in-files", ""), ("terminal-appearance", "")]
    {
        did(&mut harness, &format!("modal open {name} {extra}"));
        assert_eq!(
            did(&mut harness, "modal state")["open"],
            serde_json::json!(name),
            "{name} should say it is the one that is open"
        );
        did(&mut harness, "modal cancel");
        assert_eq!(did(&mut harness, "modal state")["open"], serde_json::Value::Null);
    }
}

#[test]
fn the_settings_modal_opens_on_the_page_it_is_asked_for() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "modal open settings --page terminal");
    assert!(harness.state().settings_window.open);
    assert_eq!(harness.state().settings_window.page, settings::Page::Terminal);
    // Every page the window has, including the one `task-1679` added: a page reachable by hand and
    // not from the command line would be the thing the rule at the top of `app/cli.rs` forbids.
    for (named, page) in [
        ("appearance", settings::Page::Appearance),
        ("editor", settings::Page::Editor),
        ("plugins", settings::Page::Plugins),
        ("mcp", settings::Page::Mcp),
        ("voice", settings::Page::Voice),
        ("phones", settings::Page::Phones),
    ] {
        did(&mut harness, &format!("modal open settings --page {named}"));
        assert_eq!(harness.state().settings_window.page, page, "--page {named}");
    }
    assert_eq!(refused(&mut harness, "modal open settings --page nonsense"), "usage");
}

#[test]
fn the_terminal_is_opened_and_put_away_from_the_command_line() {
    let mut harness = harness_in(&sample_folder());
    // A shell of its own is not started here: what a real shell has said by any given frame is not
    // something a test can know, which is the rule the terminal's own screenshot tests keep. What is
    // under test is that the commands reach the panel.
    harness.state_mut().new_detached_terminal_tab(6, 40);
    steady(&mut harness);
    assert!(harness.state().terminal.visible);
    did(&mut harness, "terminal hide");
    assert!(!harness.state().terminal.visible);
    did(&mut harness, "terminal height 400");
    assert_eq!(harness.state().panes.terminal_height, 400.0);
    let listed = did(&mut harness, "terminal list");
    assert_eq!(listed["count"], serde_json::json!(1));
    // **One folder an entry, whatever each answers**, so the list can be indexed by tab number -- `task-1950`.
    // A detached tab has no shell to be asked about and answers with an empty string, which is also what a
    // platform that will not say answers with. That a real shell answers with the folder somebody moved it to
    // is `services::shell_integration`'s own live test, against a real PowerShell.
    assert_eq!(listed["folders"].as_array().expect("a folder for every tab").len(), 1);
    did(&mut harness, "terminal close");
    assert_eq!(did(&mut harness, "terminal list")["count"], serde_json::json!(0));
}

/// `task-1705`. The two verbs where targeting matters most — `send` and `read` — take `--tab`, and
/// naming a tab does not show it. Two detached tabs, each with its own content, and the second is the
/// one showing: the test speaks to the first without the second ever being selected.
///
/// A detached tab has no shell, so `send` has no bytes to deliver here — what is under test is the
/// addressing, which is the new logic, and the reply says which tab it went to. That a `send`
/// reaches the shell it names is what the live verification does with two real shells.
/// `task-2514`: an `OSC 8` link shows its words and hides its address, so `terminal read` answers with both, whether
/// it answers at once or after `--wait-for`. And the prompt actions are reached by name.
#[test]
fn reading_a_terminal_tells_where_its_links_go_and_the_prompt_actions_run_by_name() {
    let mut harness = harness_in(&sample_folder());
    harness.state_mut().new_detached_terminal_tab(8, 60);
    steady(&mut harness);
    harness
        .state_mut()
        .terminal
        .tabs
        .at_mut(0)
        .expect("the tab")
        .feed(b"see \x1b]8;;https://unluminous.com/docs\x1b\\the docs\x1b]8;;\x1b\\ here\r\n");
    steady(&mut harness);
    let expected =
        serde_json::json!([{ "text": "the docs", "address": "https://unluminous.com/docs" }]);
    let read = did(&mut harness, "terminal read");
    assert_eq!(read["links"], expected);
    let found = did(&mut harness, "terminal read --wait-for docs");
    assert_eq!(found["links"], expected);

    let jumped = did(&mut harness, "action run previous-terminal-prompt");
    assert!(jumped.is_object(), "the action is run by name: {jumped:?}");
    assert_eq!(
        harness.state().message.as_deref(),
        Some("The shell in this terminal tab marks no prompts (OSC 133)"),
        "a shell with no marks says so rather than doing nothing"
    );
}

#[test]
fn the_command_line_speaks_to_a_terminal_tab_that_is_not_showing() {
    let mut harness = harness_in(&sample_folder());
    harness.state_mut().new_detached_terminal_tab(8, 60);
    harness.state_mut().new_detached_terminal_tab(8, 60);
    steady(&mut harness);
    // Each tab gets content of its own, reached by number, and the second is the one showing.
    harness
        .state_mut()
        .terminal
        .tabs
        .at_mut(0)
        .expect("the first tab")
        .feed(b"the first shell is here\r\n");
    harness
        .state_mut()
        .terminal
        .tabs
        .at_mut(1)
        .expect("the second tab")
        .feed(b"the second shell is here\r\n");
    steady(&mut harness);
    assert_eq!(
        harness.state().terminal.tabs.active_index(),
        1,
        "the second tab is the one showing"
    );

    // `send --tab 0` is addressed to the first tab and says so, and leaves the showing tab alone.
    let sent = did(&mut harness, "terminal send --tab 0 echo from the first");
    assert_eq!(sent["tab"], serde_json::json!(0), "the reply names the tab it went to");
    assert_eq!(
        harness.state().terminal.tabs.active_index(),
        1,
        "naming a tab to send to does not show it"
    );
    // And with no --tab, a send goes to the tab that is showing, which is the old behaviour.
    let sent_default = did(&mut harness, "terminal send echo from the showing one");
    assert_eq!(sent_default["tab"], serde_json::json!(1));

    // `read --tab 0` reads the first tab's screen without showing it, and the showing tab's content
    // is not what comes back.
    let read = did(&mut harness, "terminal read --tab 0");
    let text = read["text"].as_str().expect("the screen as text");
    assert!(text.contains("the first shell is here"), "{text:?}");
    assert!(!text.contains("the second shell is here"), "{text:?}");
    assert_eq!(harness.state().terminal.tabs.active_index(), 1, "reading a tab does not show it");
    // And a read with no --tab reads the tab that is showing.
    let read_default = did(&mut harness, "terminal read");
    assert!(read_default["text"]
        .as_str()
        .expect("the screen as text")
        .contains("the second shell is here"));

    // `--wait-for` is answered by the named tab: the text is on the first tab, not the showing one.
    let found = did(&mut harness, "terminal read --tab 0 --wait-for \"the first shell\"");
    assert_eq!(found["found"], serde_json::json!(true));

    // And the race the ticket is about: a wait for text that is on the showing tab but not on the
    // named tab is not answered by the showing tab. It is held, because the wait was pinned to the
    // first tab when it was asked and keeps looking there.
    let ctx = harness.ctx.clone();
    let held = harness
        .state_mut()
        .run_command_line("terminal read --tab 0 --wait-for \"the second shell\"", &ctx);
    assert!(
        held.is_none(),
        "the wait is held, because the second shell's text is not on the first tab"
    );

    // `select --tab` shows the named tab, and is still the only verb that does.
    did(&mut harness, "terminal select --tab 0");
    assert_eq!(harness.state().terminal.tabs.active_index(), 0);
    // `close --tab` closes the named tab.
    did(&mut harness, "terminal close --tab 0");
    assert_eq!(harness.state().terminal.tabs.count(), 1);
    assert_eq!(harness.state().terminal.tabs.active_index(), 0, "the one left is now the only one");

    // A --tab past the end is refused rather than reaching for the tab that is showing.
    assert_eq!(refused(&mut harness, "terminal send --tab 9 echo"), "not-found");
    assert_eq!(refused(&mut harness, "terminal read --tab 9"), "not-found");
}

/// `task-1705`. The flag is the settled way of naming a tab and the positional is what the old
/// callers have, so when both are given the flag wins.
#[test]
fn the_tab_flag_wins_over_the_positional_when_both_are_given() {
    let mut harness = harness_in(&sample_folder());
    for _ in 0..3 {
        harness.state_mut().new_detached_terminal_tab(8, 60);
    }
    steady(&mut harness);
    // Three tabs, the third showing. `select 0 --tab 1` names the first tab with the positional and
    // the second with the flag, and it is the second that is shown.
    did(&mut harness, "terminal select 0 --tab 1");
    assert_eq!(
        harness.state().terminal.tabs.active_index(),
        1,
        "the flag names the tab, not the positional"
    );
}

#[test]
fn every_entry_on_every_menu_is_listed_and_can_be_run_by_name() {
    // The rule `task-1661` asks for, checked against the real menus rather than against a list.
    let mut harness = harness_in(&sample_folder());
    let listed = did(&mut harness, "action list");
    let actions = listed["actions"].as_array().expect("an array").clone();
    assert!(actions.len() > 30, "the menus hold more than that");
    for name in ["toggle-explorer", "toggle-line-numbers", "about", "view-preview", "git-commit"] {
        assert!(
            actions.iter().any(|entry| entry["name"] == serde_json::json!(name)),
            "{name} should be on the list"
        );
    }
    let before = harness.state().settings.line_numbers;
    did(&mut harness, "action run toggle-line-numbers");
    assert_eq!(harness.state().settings.line_numbers, !before);
}

#[test]
fn the_three_actions_that_would_open_a_file_chooser_are_refused_with_the_command_to_use_instead() {
    // A file chooser asked for from a script is a window nobody is looking at.
    let mut harness = harness_in(&sample_folder());
    for (name, instead) in
        [("open-file", "tab open"), ("open-folder", "project open"), ("save-as", "tab save-as")]
    {
        let reply = run(&mut harness, &format!("action run {name}"));
        assert!(!reply.ok, "{name} should be refused");
        assert!(
            reply.message.contains(instead),
            "{name}'s refusal should name `{instead}`, and said: {}",
            reply.message
        );
    }
}

#[test]
fn status_answers_for_every_part_of_the_window_at_once() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md --permanent");
    let status = did(&mut harness, "status");
    for part in ["project", "tabs", "editor", "explorer", "terminal", "modal", "settings", "git"] {
        assert!(status.get(part).is_some(), "status should carry {part}");
    }
    assert_eq!(status["tabs"].as_array().unwrap().len(), harness.state().files.len());
    assert!(status["project"].as_str().unwrap().contains("unluminous-screenshot-folder"));
}

// ---------------------------------------------------------------------------------------------
// task-1704: a reply proportionate to what was asked.

/// `status --section` answers with the part that was asked for and nothing else, and the whole
/// window is still the answer when no section is named.
#[test]
fn status_answers_for_the_section_that_was_asked_for() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open readme.md --permanent");

    let panes = did(&mut harness, "status --section panes");
    assert!(panes.get("panes").is_some(), "the section that was asked for");
    for absent in ["editor", "settings", "git", "explorer", "terminal", "tabs"] {
        assert!(panes.get(absent).is_none(), "nothing that was not asked for: {absent}");
    }

    // Several at once, in either case, because an agent writes `view` where the menu is `View`.
    let asked = did(&mut harness, "status --section Editor,GIT");
    assert!(asked.get("editor").is_some());
    assert!(asked.get("git").is_some());
    assert!(asked.get("settings").is_none());
    assert!(asked.get("panes").is_none());

    // The sentence is one line about the whole window and does not change with the section.
    let whole = did(&mut harness, "status");
    for part in
        ["project", "tabs", "editor", "explorer", "terminal", "modal", "settings", "git", "panes"]
    {
        assert!(whole.get(part).is_some(), "no section is still the whole window: {part}");
    }
    assert_eq!(
        whole["panes"]["count"], panes["panes"]["count"],
        "the section and the whole agree about the window"
    );

    // A section that is not a section is a question that was not asked.
    assert_eq!(refused(&mut harness, "status --section purple"), "usage");
}

/// `task-1945`: the window says whether the **operating system** is sending it the keys.
///
/// `status --section keyboard` says which surface inside the window Unluminous gave the keys to, and
/// that is a different question from whether the window is being sent any. A browser node's page is a
/// native child window; while it holds the focus every key press goes to the page, the title bar
/// cannot move the window because `egui-winit` drops `StartDrag`, and a resize is a request the window
/// manager throws away. Until this field there was no way to ask that from outside the window.
#[test]
fn the_window_says_whether_the_operating_system_is_sending_it_the_keys() {
    let mut harness = harness_in(&sample_folder());
    let window = did(&mut harness, "status --section window");
    assert!(window.get("focused").is_some(), "the window section carries the focus");
    assert!(window.get("maximised").is_some(), "and whether the window is maximized");
    // **And what the operating system itself says, which is a different question.** `focused` above
    // is `winit`'s own cache of two window messages, and `task-2009` is a window that was the
    // foreground window with the keyboard while that cache said it had no focus — with no symptom at
    // all except that the title bar would not move the window. Both are `null` here, because a test
    // window has no operating system window behind it to ask about.
    for asked in ["osForeground", "osKeyboard"] {
        assert!(window.get(asked).is_some(), "the window section carries {asked}");
        assert_eq!(
            window[asked],
            serde_json::Value::Null,
            "{asked} has no answer in a test window"
        );
    }

    let ids: Vec<egui::ViewportId> = harness.input().viewports.keys().copied().collect();
    for id in ids {
        if let Some(viewport) = harness.input_mut().viewports.get_mut(&id) {
            viewport.focused = Some(false);
        }
    }
    steady(&mut harness);
    let window = did(&mut harness, "status --section window");
    assert_eq!(
        window["focused"],
        serde_json::json!(false),
        "and it says so when something else has taken the keyboard"
    );
}

/// A fold command that changed something answers with the summary, and the region list comes
/// along only when it is asked for.
#[test]
fn a_fold_change_answers_with_a_summary_and_the_list_is_opt_in() {
    let mut harness = folding_harness("proportionate");

    // `fold list` is the command whose job is the list, so it is what says how many blocks there
    // are, and it keeps returning the list whatever else changes.
    let listed = did(&mut harness, "fold list");
    let total = listed["regions"].as_array().expect("the list").len();
    assert!(total >= 4, "the file has several blocks: {total}");

    let collapsed = did(&mut harness, "fold collapse --all");
    assert_eq!(collapsed["total"], total);
    assert_eq!(collapsed["collapsed"], total);
    assert!(collapsed.get("regions").is_none(), "the list is not the answer to a change");

    let expanded = did(&mut harness, "fold expand --all --regions");
    assert_eq!(expanded["collapsed"], 0);
    let regions = expanded["regions"].as_array().expect("the list was asked for");
    assert_eq!(regions.len(), total);
    assert!(regions.iter().all(|region| region["collapsed"] == serde_json::json!(false)));

    // One block at a time, the way the study's agent asked for it, with no list either way.
    let one = did(&mut harness, "fold collapse --line 3");
    assert_eq!(one["collapsed"], 1);
    assert!(one.get("regions").is_none());
    let toggled = did(&mut harness, "fold toggle --line 3");
    assert_eq!(toggled["collapsed"], 0);
}

/// `editor complete` prints fifty rows and says how many there were. `task-1804` §7.4.
///
/// The one command `task-1704` left out of its own rule. `--stem a` on this project used to return
/// **1.28 MB** -- roughly 320,000 tokens, more than any model's context -- out of one keystroke's
/// worth of stem, because `--limit`'s documented default was "all of them".
///
/// What is asserted is the shape rather than a number of matches, so the test does not depend on how
/// many words happen to be in the fixture: the rows are capped, the total is reported, `--limit 0`
/// still gives everything, and a smaller `--limit` is still honoured.
#[test]
fn editor_complete_answers_in_a_payload_proportionate_to_the_question() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open program.rs --permanent");

    let all = did(&mut harness, "editor complete --stem a --limit 0");
    let total = all["total"].as_u64().expect("the total") as usize;
    assert_eq!(
        all["rows"].as_array().expect("the rows").len(),
        total,
        "--limit 0 is still every row, so nothing has been taken away"
    );

    let capped = did(&mut harness, "editor complete --stem a");
    assert_eq!(capped["total"], all["total"], "the count does not change with the cap");
    let shown = capped["rows"].as_array().expect("the rows").len();
    assert!(shown <= 50, "at most fifty rows without being asked: {shown}");
    assert_eq!(capped["shown"], serde_json::json!(shown), "and the reply says how many were shown");
    if total > 50 {
        assert_eq!(shown, 50, "fifty of them when there are more than fifty");
        assert!(
            capped["message"].as_str().unwrap_or_default().contains("--limit"),
            "and it says how to ask for the rest: {}",
            capped["message"]
        );
    }

    // An explicit smaller limit is still honoured, which is what it always did.
    let three = did(&mut harness, "editor complete --stem a --limit 3");
    assert!(three["rows"].as_array().expect("the rows").len() <= 3);
    assert_eq!(three["total"], all["total"]);
}

/// `editor complete --explain` says, for every row, what the ranking read about it, and says nothing
/// of the kind without the flag, so an ordinary answer stays its ordinary size. `task-2237`.
#[test]
fn editor_complete_explains_each_row_only_when_asked() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open program.rs --permanent");

    let plain = did(&mut harness, "editor complete --stem a --limit 3");
    let rows = plain["rows"].as_array().expect("the rows");
    assert!(!rows.is_empty(), "the fixture offers something for a");
    assert!(rows.iter().all(|row| row.get("why").is_none()), "no reasons unless asked");

    let explained = did(&mut harness, "editor complete --stem a --limit 3 --explain");
    assert!(explained["place"].is_string(), "the place the rows are offered at: {explained}");
    for row in explained["rows"].as_array().expect("the rows") {
        let why = &row["why"];
        for fact in
            ["match", "offeredBy", "locality", "placeFit", "usesHere", "sameBefore", "wordsNearby"]
        {
            assert!(why.get(fact).is_some(), "{fact} is said for {}: {why}", row["name"]);
        }
        assert!(
            !why["offeredBy"].as_array().expect("the sources").is_empty(),
            "every row was offered by something: {why}"
        );
    }
}

/// `action list --menu` answers with the menu that was asked for and nothing else, and every
/// menu is still the answer when none is named.
#[test]
fn action_list_answers_for_the_menu_that_was_asked_for() {
    let mut harness = harness_in(&sample_folder());

    let view = did(&mut harness, "action list --menu view");
    let actions = view["actions"].as_array().expect("the entries");
    assert!(!actions.is_empty(), "the View menu is not empty");
    assert!(
        actions.iter().all(|entry| entry["menu"] == serde_json::json!("View")),
        "only the menu that was asked for: {:?}",
        actions
            .iter()
            .map(|entry| entry["menu"].as_str().unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ")
    );

    // Several at once, and a submenu names its own rows.
    let asked = did(&mut harness, "action list --menu view,edit");
    let menus: Vec<&str> = asked["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["menu"].as_str().unwrap_or_default())
        .collect();
    assert!(menus.contains(&"View"));
    assert!(menus.contains(&"Edit"));
    assert!(menus.iter().all(|menu| *menu == "View" || *menu == "Edit"));

    // No menu named is still every menu.
    let all = did(&mut harness, "action list");
    assert!(all["actions"].as_array().unwrap().len() > actions.len());

    // A menu that is not a menu is a question that was not asked.
    assert_eq!(refused(&mut harness, "action list --menu purple"), "usage");
}

/// `settings list` keeps the value and the help apart whatever the value's length, so a path in
/// `debug.lldb` does not run into the sentence beside it.
#[test]
fn settings_list_keeps_a_long_value_and_its_help_apart() {
    let mut harness = harness_in(&sample_folder());
    let long = "C:\\jason\\AppData\\Local\\Unluminous\\adapters\\codelldb\\extension\\adapter\\codelldb.exe";
    did(&mut harness, &format!("settings set debug.lldb \"{long}\""));

    let result = did(&mut harness, "settings list");
    let rows: Vec<String> = result["lines"]
        .as_array()
        .expect("the rows")
        .iter()
        .map(|row| row.as_str().expect("a row").to_owned())
        .collect();
    let row =
        rows.iter().find(|row| row.starts_with("debug.lldb")).expect("the row for debug.lldb");
    assert!(
        row.contains(&format!("{long}  Where")),
        "the value and the help are two columns apart: {row}"
    );
    // Every row has the same seam: the help starts two spaces after the value, never on top of it.
    for row in &rows {
        // A contributed pane's three keys are dynamic — a pane is named `<plugin id>/<pane id>` and
        // which plugins are installed is not known until the manifests are read, so they cannot be
        // rows in `SETTINGS` and their help cannot be in the list above. `task-1794` added them
        // because Unluminous writes those keys into its own settings file and would not name them back.
        // Matched by their shape instead, so the seam is still asserted for every row there is.
        let help = match SETTINGS_HELP.iter().find(|help| row.ends_with(*help)) {
            Some(help) => (*help).to_owned(),
            None => {
                assert!(
                    row.starts_with("panes."),
                    "every row ends with its help, or is a contributed pane's: {row}"
                );
                let at = row.find("  How ").unwrap_or_else(|| {
                    panic!("a contributed pane's row should carry its own help: {row}")
                });
                row[at + 2..].to_owned()
            }
        };
        assert!(
            row.contains(&format!("  {help}")),
            "the help is set off from the value by two spaces: {row}"
        );
    }
}

/// The help of every setting, so the test can find the seam in a row without a second copy of the
/// settings list.
const SETTINGS_HELP: &[&str] = &[
    // `task-2290`: speech to text.
    "Which engine turns speech into text in the Agent-Chat prompt: `local`, Moonshine on this machine, the default, or `endpoint`, the OpenAI compatible URL in `voice.endpoint`. `voice install` downloads the local model.",
    "The OpenAI compatible /v1/audio/transcriptions URL the `endpoint` engine posts audio to, such as ai-proxy's http://localhost:4141/v1/audio/transcriptions.",
    "The `model` field sent to the transcription endpoint. `whisper-1` by default.",
    "The name of the environment variable that holds the transcription endpoint's key, never the key itself. Empty for an endpoint that needs none.",
    "The language sent to the transcription endpoint, such as `en`. Empty lets the endpoint decide. The local model is English.",
    "The input device dictation and \"Sable\" listen through, by the name `voice microphone` lists. Empty is the system's default. A device that is not connected falls back to the default.",
    "Whether the window listens for \"Sable\" and then takes dictation into the Agent-Chat prompt. `false` by default. The same switch as `voice listen` and the Chat settings' Listen for \"Sable\".",
    "Whether a dictation \"Sable\" started sends its message at the first pause after something was said. `true` by default.",
    "Whether the Agent-Chat prompt has its microphone button. `true` by default; `false` removes it.",
    "How readily \"Sable\" wakes the window, 0 to 1. 0.5 by default, which is a detector threshold of 0.6.",
    "How many seconds the local speech model stays loaded after its last use, 10 to 3600. 60 by default. It holds about 200 MB while loaded.",
    "How many seconds of quiet, once something was said, end a dictation \"Sable\" started, which is when `voice.send_after_wake` sends it. 0.7 to 10, 1.5 by default.",
    // `task-2247`: every key of every AI endpoint, which `Settings -> AI Configuration` edits.
    "An AI endpoint, which Settings -> AI Configuration edits.",
    // `task-1922` WP4's three, which are the reason this list is a list rather than a rule: a help
    // string added to `cli_settings::SETTINGS` and not added here fails this test, which is what it
    // is for.
    "What one indent is made of, which is what the Tab key types where nothing is selected. Tabs, which is what it has always typed. Indenting a selection is still one character a line, because unluminous-core's indent unit is a character.",
    "Whether a new line starts with the indentation of the line it was started from.",
    "Whether the trailing whitespace goes off every line when a file is written. Off. It never runs on a Markdown file, where two trailing spaces are a line break.",
    "The family the editor sets text in.",
    "The point size the editor sets text in, in every tab.",
    "Whether the window draws a background behind itself: the chosen picture, or the desktop through the opacity. `false` by default, which makes the window opaque with no picture; the picture and the opacity are kept for when it is turned on.",
    "How opaque the window is while the background is on. Below 1 the desktop shows through.",
    "What every color in the window is. A theme that names the nine token colors also colors code, in every language at once.",
    "One color for everything the accent means: the caret, the open tab, an open folder.",
    "Which drawn marks the rail buttons and the explorer's folder arrow use.",
    "The family the window's own text is set in: the menus, the rail and the status bar.",
    "The point size the window's own text is set in. The editing area keeps its own.",
    "The point size the terminal sets its grid in.",
    "What each terminal tab runs. Empty means PowerShell on Windows and $SHELL elsewhere.",
    // `task-2612`: Termoil's shaders and cursor effects, over a terminal and over the window.
    "The Termoil shader drawn over every terminal, from `terminal shaders`. Empty is none.",
    "The Termoil cursor effect drawn around every terminal's cursor, from `terminal cursor-effects`. Empty is none.",
    "The Termoil shader drawn over the whole window, from `theme shaders`. Empty is none. Drawn over the terminals too unless appearance.terminals_keep_their_shader.",
    "The Termoil cursor effect drawn around the caret that has the keyboard, anywhere in the window. Empty is none.",
    "Whether a terminal with its own shader or cursor effect keeps it while the window has a shader. Off: the window shader covers the terminals.",
    // `task-2622`: how much of each shader is drawn.
    "How much of the window shader and cursor effect is drawn, 0 to 100 percent. 70 by default. A shader that curves the picture curves it by this share.",
    "How much of a terminal's own shader and cursor effect is drawn, 0 to 100 percent. 70 by default.",
    "Whether the editing area has a column of line numbers.",
    "Whether PowerShell is asked to report the folder it is in, so a tab reopens where you were rather than where it started. Off. PowerShell's Set-Location never moves the process's own current directory, so there is no other way to read it; turning this on adds one line to the prompt, after your own profile has set it up. A shell that already reports its folder is followed whatever this says.",
    "Whether the completion popup arrives as you type. Ctrl+Space works either way.",
    "The keymap preset the menus start from: unluminous, vscode or intellij. Your own bindings, from `settings bind`, stay on top of it.",
    "Whether completion asks a language server: `automatic` starts rust-analyzer for Rust and tsserver for TypeScript and JavaScript when one is found; `off`, the default, starts nothing, stops a server that is running, and completion answers from the project's own structure. rust-analyzer typically holds 1 to 4 GB on a project like this one and runs cargo and rustc while it reads the workspace.",
    "What line breaks a file is written back with. `keep` writes it the way it was read, which is what leaves a one character edit as a one line diff. A new file gets the platform's own either way.",
    "Patterns Go to File, Find in Files, completion, Go to Definition and Find References leave out, beside the project's own .gitignore, which is read already. The explorer goes on showing everything.",
    "Whether Unluminous sends anonymous usage statistics to Google Analytics: when a window is open and for how long, which panels and kinds of tab are showing, and how often each menu entry and command is used. Never a path, a file name, a project name or anything typed. `true` by default; `false` stops counting and sending at once. `settings telemetry` says what it has sent.",
    // `task-2282`: how the code index loads, each with what it costs.
    "How long the code index keeps the embedding model loaded after it was last used, while `search.embeddings` is on: `ten_seconds`, `five_minutes`, the default, `always` or `per_use`. Loading it takes 650 to 800 ms and it holds about 1.1 GB, so keeping it longer answers a burst of plain English searches sooner and holds the memory longer. Applies to windows and index hosts started after the change.",
    "How many processor threads the embedding model runs on, from 1 to 32. 2 by default. More embeds a new project sooner and keeps more of the machine busy while it does. Applies to windows and index hosts started after the change.",
    "How many seconds the code index keeps the search index it builds for a plain English question after the last question, from 0 to 3600. 600 by default. Longer answers a later question sooner and holds about 100 MB on a project the size of Unluminous for longer; 0 lets it go at once. Applies to windows and index hosts started after the change.",
    "How many megabytes of the index file the code index keeps in memory once the index is built, from 1 to 512. 4 by default. A larger cache costs that much memory and helps little, because the operating system already caches the file. Applies to windows and index hosts started after the change.",
    "Whether the window's code index keeps every file's contents in memory. `true` by default, which saves reading each candidate file from the disk and helps an agent asking many questions a second. `false` reads them from the disk, as ripgrep does, and a project the size of Unluminous holds about 11 MB less. Applies the next time a window opens the project.",
    "Whether the code index embeds the project's passages with the embedding model, so a plain English `search find` is ranked by meaning as well as by its words. `false` by default. On, the model holds about 1.1 GB while it is loaded and the first open of a project embeds every passage on two processors for several minutes; vectors already made are reused. `false` stops embedding at once and the model's memory is returned once `search.model_kept` has passed since its last use. Completion, Go to Definition, references and text and regex searches never use it.",
    "Whether Unluminous asks unluminous.com for a newer version on its own: `daily`, the default, asks at most once a day across every window; `start` asks whenever a window opens; `off` asks nothing until somebody presses Check for Updates or runs `update check`. A newer version is offered in a notice with Install & Restart and Don't Ask Again, and nothing is installed until that is pressed.",
    "Which releases this window follows. `stable`, the default, is the versions somebody promoted after using them as a nightly. `nightly` is every release, which is every finished ticket, so a fix arrives a day sooner and so does a bug. The daily check, Check for Updates and `update check` ask this channel; `Unluminous -> Check for Updates` lists both and installs any version on either.",
    "The one version Don't Ask Again declined, which the daily check does not offer. A later version is offered again. Empty offers every version.",
    "The order of the rail's buttons by name, top group, then |, then the bottom group, such as `Project, Realm | Run tile, Terminal tile`. Dragging a button on the rail writes it. A button it does not name keeps its own group. Empty is the default order.",
    // `task-2404`: the shortcuts pinned to and unpinned from the rail and the top bar.
    "Shortcuts whose home is the top bar that are pinned to the rail, by name, separated by commas: `Text Options`, `View Modes`, `Run Configurations`. On the rail each is a button whose flyout holds the tool. `window pin` writes it.",
    "The rail's own buttons that were unpinned from it, by name, separated by commas, such as `Database pane, Realm`. A right click on a button and `Unpin from Side Bar` writes it, and so does `window unpin`.",
    "The rail's buttons that are pinned to the top bar as well, by name, separated by commas. Each is a round chip at the right hand end of the top bar. `window pin <name> --bar top` writes it.",
    "The top bar's own tools that were unpinned from it: `Text Options`, `View Modes`, `Run Configurations`. `window unpin <name> --bar top` writes it.",
    "The order of the shortcuts on the top bar by name, left to right, separated by commas, such as `Text Options, Database pane, View Modes, Run Configurations`. Dragging a shortcut along the top bar writes it. A shortcut it does not name goes where it would be with nothing set. Empty is the default order.",
    "How the next Markdown or Mermaid file opens: `raw`, `side` or `preview`. Choosing a view mode for such a file writes it, so the mode chosen last is the one the next file opens in. Empty opens the source.",
    "Whether resting the pointer on a name while the program is stopped shows its value. Show Value on the Debug menu works either way.",
    "Whether a plugin that asked for it draws depth: the soft shadows, gradients and pressed edges behind its own pane. Off, it draws flat.",
    "Whether this Unluminous serves MCP over HTTP. An agent that launches the server itself needs neither this nor a port.",
    "The port it serves on when it does.",
    "One tool an area, or one tool a command. `mcp tools --count` says what each costs.",
    "Which areas of the catalog the MCP server offers, so an agent is not handed the whole of it. Empty means all of them. `mcp tools --count --areas editor,git` says what a choice costs; the whole catalog is about 18 per cent of a 96k context window before a question is asked.",
    "Where the LLDB adapter lives, for Rust and native code. Empty means Unluminous looks for codelldb then lldb-dap on PATH. `tools/get-debug-adapter.ps1` fetches one and prints the line.",
    "Where js-debug lives, for JavaScript and TypeScript. There is no default: js-debug is a script rather than a program, so Unluminous has nothing to look for until it is told.",
    "How wide the file explorer is.",
    "How tall the terminal tile is.",
    "How much of the side by side view the source takes.",
    "How much of Find in Files the results take.",
];

#[test]
fn a_relative_path_is_relative_to_the_project_and_the_reply_says_which_path_it_used() {
    // The one rule about paths, and the reason it is safe: every reply reports the absolute path, so
    // a caller is never guessing about where a file came from or went.
    let mut harness = harness_in(&sample_folder());
    let result = did(&mut harness, "tab open notes.txt");
    let used = result["path"].as_str().expect("a path");
    assert!(std::path::Path::new(used).is_absolute(), "{used} should be absolute");
    assert!(used.starts_with(&sample_folder().to_string_lossy().to_string()));
}

#[test]
fn a_command_line_that_will_not_parse_is_refused_before_anything_happens() {
    let mut harness = harness_in(&sample_folder());
    let before = harness.state().files.active().name();
    assert_eq!(refused(&mut harness, "tab opne readme.md"), "usage");
    assert_eq!(refused(&mut harness, "tab open readme.md --purple"), "usage");
    assert_eq!(refused(&mut harness, "tab open"), "usage");
    assert_eq!(harness.state().files.active().name(), before, "and nothing was opened");
}

/// Send a request the way something other than `unluminous-cli` sends one: a JSON object down the
/// channel, read by `Request::from_json`.
///
/// The command line is not the only caller and the tests had only been driving it. An agent through
/// the MCP server writes the `arguments` object itself, from the usage lines, which is where the
/// two spellings of a name come from.
fn over_the_wire(
    harness: &mut Harness<'static, UnluminousApp>,
    command: &str,
    arguments: serde_json::Value,
) -> unluminous_cli::protocol::Reply {
    let ctx = harness.ctx.clone();
    let request = unluminous_cli::protocol::Request::from_json(&serde_json::json!({
        "token": "",
        "command": command,
        "arguments": arguments,
    }))
    .expect("a request that parses");
    let reply = harness
        .state_mut()
        .run_cli_for_test(&request, &ctx)
        .unwrap_or_else(|| panic!("`{command}` was not answered on the frame it was asked"));
    steady(harness);
    reply
}

/// A flag spelled the way the usage line spells it takes effect, and a name no command has is
/// refused rather than dropped.
///
/// Both halves were real faults found by driving Unluminous through the MCP tools. `tab open` with
/// `--permanent` left the tab transient, so the next file opened replaced it; `run output` with
/// `--tail` returned the whole screen. Neither said anything, which is what made them expensive —
/// the reply was a success either way.
#[test]
fn a_value_named_the_way_the_usage_line_spells_it_takes_effect() {
    let mut harness = harness_in(&sample_folder());
    let readme = sample_folder().join("readme.md");
    let notes = sample_folder().join("notes.txt");

    let reply = over_the_wire(
        &mut harness,
        "tab.open",
        serde_json::json!({ "path": readme.to_string_lossy(), "--permanent": true }),
    );
    assert!(reply.ok, "{}", reply.message);
    let opened = over_the_wire(&mut harness, "tab.list", serde_json::json!({}));
    let tabs = opened.result["tabs"].as_array().expect("the tabs").clone();
    let readme_tab = tabs.iter().find(|tab| tab["name"] == "readme.md").expect("readme.md is open");
    assert_eq!(
        readme_tab["transient"], false,
        "--permanent is the same flag as permanent, so the tab is kept"
    );

    // And the proof that it means something: a transient tab is the one the next file replaces.
    over_the_wire(&mut harness, "tab.open", serde_json::json!({ "path": notes.to_string_lossy() }));
    let after = over_the_wire(&mut harness, "tab.list", serde_json::json!({}));
    let names: Vec<String> = after.result["tabs"]
        .as_array()
        .expect("the tabs")
        .iter()
        .map(|tab| tab["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(names.contains(&"readme.md".to_owned()), "the permanent tab survived: {names:?}");
}

#[test]
fn a_value_no_command_has_a_name_for_is_refused_rather_than_dropped() {
    let mut harness = harness_in(&sample_folder());
    let readme = sample_folder().join("readme.md");
    let reply = over_the_wire(
        &mut harness,
        "tab.open",
        serde_json::json!({ "path": readme.to_string_lossy(), "permanant": true }),
    );
    assert!(!reply.ok, "a misspelled name is not a success");
    let failure = reply.error.expect("a refusal carries an error");
    assert_eq!(failure.code, "usage");
    assert!(failure.message.contains("permanant"), "{}", failure.message);
    assert!(
        failure.message.contains("permanent"),
        "the refusal says what the command does take: {}",
        failure.message
    );
}

/// The other half of the same fault, and the worse one: a value that was dropped rather than read
/// returned *more* than was asked for and called it a success. `editor text` is the same shape as the
/// `run output --tail` that found it, and needs no process to prove it.
#[test]
fn a_range_is_read_however_the_names_are_spelled() {
    let mut harness = harness(&format!("{}\n{}\n{}\n{}\n", "one", "two", "three", "four"));
    let dashed = over_the_wire(
        &mut harness,
        "editor.text",
        serde_json::json!({ "--from-line": 2, "--to-line": 3 }),
    );
    let plain = over_the_wire(
        &mut harness,
        "editor.text",
        serde_json::json!({ "from-line": 2, "to-line": 3 }),
    );
    assert_eq!(dashed.result["fromLine"], 2, "the range was read: {}", dashed.result);
    assert_eq!(dashed.result["toLine"], 3);
    assert_eq!(
        dashed.result["text"], plain.result["text"],
        "--from-line 2 and from-line 2 are one request"
    );
    let text = dashed.result["text"].as_str().expect("the text");
    assert!(text.contains("two") && text.contains("three"), "{text:?}");
    assert!(!text.contains("one"), "the whole file is not what was asked for: {text:?}");
}

/// A file changed by something other than Unluminous is read again before it is answered about.
///
/// Found by driving Unluminous through the MCP tools while editing the same files from outside: the tab
/// went on showing the version it had read, `editor text` answered with it, and the explorer did not
/// list a file that was plainly on the disk. Both are the same fault — the window is the only writer
/// it knows about — and both are fixed by the rule the symbol index already follows for a closed
/// file: the disk-owned side is re-checked at the moment of use.
#[test]
fn a_file_changed_outside_unluminous_is_read_again_before_it_is_answered_about() {
    let folder = fixtures_root().join("unluminous-changed-underneath");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the project");
    let path = folder.join("notes.md");
    std::fs::write(&path, "first\n").expect("write notes.md");

    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&path).expect("the file opens");
    steady(&mut harness);
    let first = over_the_wire(&mut harness, "editor.text", serde_json::json!({}));
    assert_eq!(first.result["text"], "first\n");

    // Something else rewrites it. Nothing tells Unluminous.
    std::fs::write(&path, "second\n").expect("rewrite notes.md");
    let second = over_the_wire(&mut harness, "editor.text", serde_json::json!({}));
    assert_eq!(
        second.result["text"], "second\n",
        "the read is answered from the file rather than from what the tab last held"
    );

    // A file that appears is listed, which is the same fault seen through the explorer.
    let another = folder.join("appeared.md");
    std::fs::write(&another, "new\n").expect("write appeared.md");
    let listed = over_the_wire(&mut harness, "explorer.files", serde_json::json!({}));
    let files: Vec<String> = listed.result["files"]
        .as_array()
        .expect("the files")
        .iter()
        .map(|path| path.as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(
        files.iter().any(|listed| listed.ends_with("appeared.md")),
        "a file written a moment ago is in the project: {files:#?}"
    );
    std::fs::remove_dir_all(&folder).ok();
}

/// Unsaved changes are never thrown away by the re-read. They are the person's, and there is no undo
/// for losing them — `tab reload --discard` is how somebody says they mean it.
#[test]
fn a_tab_with_unsaved_changes_is_not_reread_from_the_file() {
    let folder = fixtures_root().join("unluminous-changed-underneath-dirty");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the project");
    let path = folder.join("notes.md");
    std::fs::write(&path, "first\n").expect("write notes.md");

    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&path).expect("the file opens");
    steady(&mut harness);
    over_the_wire(&mut harness, "editor.insert", serde_json::json!({ "text": "mine " }));
    assert!(harness.state().document().is_modified(), "the tab has unsaved changes");

    std::fs::write(&path, "second\n").expect("rewrite notes.md");
    let read = over_the_wire(&mut harness, "editor.text", serde_json::json!({}));
    let text = read.result["text"].as_str().expect("the text");
    assert!(text.contains("mine "), "the unsaved change is still there: {text:?}");
    assert!(!text.contains("second"), "and the file did not overwrite it: {text:?}");
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn every_command_in_the_catalogue_is_one_the_window_knows() {
    // The catalogue is shared, so the client will accept every command in it. This is the other half:
    // the window must not answer any of them with "there is no such command". Each is run with no
    // arguments at all, so most are refused — what is being checked is *how*.
    //
    // **On a copy of the sample folder (`task-2364`).** Some commands succeed with no arguments and write
    // into the project: `notebook new` makes `Untitled.ipynb`. On the shared folder that file appeared in
    // the middle of every other test in this binary, which the read only guard on `sample_folder()` found.
    let folder = copy_out_of_the_repository(&sample_folder(), "unluminous-every-command-known");
    let mut harness = harness_in(&folder);
    for command in unluminous_cli::catalogue::COMMANDS {
        if command.local {
            continue; // answered by the client; the window never sees it
        }
        // The ones that would take the window away from under the rest of the test.
        if matches!(command.wire().as_str(), "quit" | "explorer.reveal" | "window.screenshot") {
            continue;
        }
        let ctx = harness.ctx.clone();
        let request =
            unluminous_cli::protocol::Request::new("", &command.wire(), Default::default());
        let reply = match harness.state_mut().run_cli_for_test(&request, &ctx) {
            Some(reply) => reply,
            None => continue, // answered on a later frame, which is an answer
        };
        if let Some(failure) = reply.error {
            assert_ne!(
                failure.code,
                "unknown-command",
                "the window does not know `{}`, which the catalog offers",
                command.typed()
            );
        }
        steady(&mut harness);
    }
}

/// `task-1756`: the agent command and explorer action both create ordinary rendered tabs.
#[test]
fn browser_tabs_open_through_the_shared_cli_and_action_paths() {
    let folder = fixtures_root().join(format!("unluminous-browser-paths-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("make the browser project");
    let first = folder.join("index.html");
    let second = folder.join("other.htm");
    std::fs::write(&first, "<title>First</title>").expect("write first page");
    std::fs::write(&second, "<title>Second</title>").expect("write second page");
    let mut harness = harness_in(&folder);
    let opened =
        over_the_wire(&mut harness, "browser.open", serde_json::json!({ "address": "index.html" }));
    assert!(opened.ok, "the command opens local HTML: {:?}", opened.error);
    // **Plain, not verbatim.** `BrowserLocation::local` canonicalises and then takes the prefix
    // Windows puts on a canonical path off again, because a rendered tab's file is compared against
    // the explorer's own rows and handed to other programs — `task-2009`.
    let first =
        unluminous_terminal::paths::plain(&first.canonicalize().expect("canonical first page"));
    assert_eq!(
        harness.state().files.active().browser.as_ref().and_then(|tab| tab.location.source_path()),
        Some(first.as_path())
    );
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::OpenInBrowser(second.clone()), &ctx);
    let second =
        unluminous_terminal::paths::plain(&second.canonicalize().expect("canonical second page"));
    assert_eq!(
        harness.state().files.active().browser.as_ref().and_then(|tab| tab.location.source_path()),
        Some(second.as_path())
    );
    let status = over_the_wire(&mut harness, "browser.status", serde_json::json!({}));
    assert_eq!(status.result["url"].as_str().map(|url| url.ends_with("/other.htm")), Some(true));

    // `File -> Open Web Address...` asks, and what is typed lands in a rendered tab through the same
    // path the command line and the explorer entry use.
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::OpenWebAddress, &ctx);
    let mut prompt = harness.state().prompt.clone().expect("the Open Web Address prompt");
    assert_eq!(prompt.title, "Open Web Address");
    prompt.value = "example.com/typed".to_owned();
    harness.state_mut().run_prompt_for_test(prompt);
    harness.state_mut().prompt = None;
    assert_eq!(
        harness.state().files.active().browser.as_ref().map(|tab| tab.current_url().to_owned()),
        Some("https://example.com/typed".to_owned()),
        "an address with no scheme typed into the prompt is read as an address"
    );
    let closed = over_the_wire(&mut harness, "tab.close", serde_json::json!({}));
    assert!(closed.ok, "the typed tab closes again: {:?}", closed.error);

    // The document commands refuse rather than answering about the empty document a rendered tab
    // holds behind its native view, and they say which command does answer.
    for (command, arguments) in [
        ("editor.text", serde_json::json!({})),
        ("editor.insert", serde_json::json!({ "text": "typed" })),
        ("editor.scroll", serde_json::json!({})),
        ("tab.save", serde_json::json!({})),
        ("tab.reload", serde_json::json!({})),
    ] {
        let reply = over_the_wire(&mut harness, command, arguments);
        assert!(!reply.ok, "{command} answers about a web page");
        assert!(
            reply.error.as_ref().is_some_and(|problem| problem.message.contains("browser")),
            "{command}: {:?}",
            reply.error
        );
    }
    let editor = over_the_wire(&mut harness, "editor.status", serde_json::json!({}));
    assert_eq!(editor.result["browser"], serde_json::json!(true));
    let tabs = over_the_wire(&mut harness, "tab.list", serde_json::json!({}));
    assert_eq!(
        tabs.result["tabs"].as_array().map(|tabs| tabs
            .iter()
            .filter(|tab| tab["browser"] == serde_json::json!(true))
            .count()),
        Some(2)
    );

    // One window renders one page at a time, so `browser back` on a tab the view is not pointed at
    // is refused rather than driving somebody else's page.
    // The page's zoom is the tab's own, so it is set and read with no native view behind it. `task-2255`.
    let zoomed =
        over_the_wire(&mut harness, "browser.zoom", serde_json::json!({ "factor": "1.5" }));
    assert!(zoomed.ok, "{:?}", zoomed.error);
    assert_eq!(zoomed.result["zoom"], serde_json::json!(1.5));
    let refused =
        over_the_wire(&mut harness, "browser.zoom", serde_json::json!({ "factor": "big" }));
    assert!(!refused.ok, "a zoom that is not a number is refused");
    let elsewhere = over_the_wire(&mut harness, "browser.status", serde_json::json!({}));
    assert_eq!(
        elsewhere.result["showing"],
        serde_json::json!(false),
        "no native view exists in a test window"
    );

    // The toolbar reaches the same host the command line does: with no native view behind it in a
    // test window, `Reload` comes back as the host's own refusal rather than doing nothing.
    steady(&mut harness);
    harness.state_mut().message = None;
    harness.get_by_label("Reload").click();
    steady(&mut harness);
    assert!(harness.state().message.is_some(), "the toolbar button reached the browser host");

    // Closing a rendered tab is an ordinary tab close: it neither asks to save nor leaves its root
    // registered, and the tab that is showing goes back to being a document.
    // The id is read rather than assumed: browser tab ids are one counter for the whole process since
    // `task-2322`, so a test that runs beside others is not handed id 2.
    let closing = harness.state().files.active().browser.as_ref().map(|tab| tab.id);
    let closed = over_the_wire(&mut harness, "tab.close", serde_json::json!({}));
    assert!(closed.ok, "a rendered tab closes: {:?}", closed.error);
    assert!(
        !harness.state().files.active().is_browser()
            || harness.state().files.active().browser.as_ref().map(|tab| tab.id) != closing
    );
}

// -------------------------------------------------------------------------------------- task-1922
//
// WP4's command line half: the two commands that have no editing `Command` behind them, and the
// three settings. Everything else WP4 added is driven from `editor_formatting.rs` and
// `navigation.rs`, where the text it changes can be read back.

#[test]
fn a_closed_tab_is_reopened_where_it_was_and_the_list_is_walked_backwards() {
    let folder = fixture(
        "unluminous-1922-reopen",
        &[("one.rs", "fn one() {}\n"), ("two.rs", "fn two() {}\n")],
    );
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open one.rs --permanent");
    did(&mut harness, "tab open two.rs --permanent");

    // Nothing closed yet, so there is nothing to reopen and the menu row is dimmed rather than
    // absent — it is `Undo`'s shape, not the absent control rule.
    let mut fresh = harness_in(&folder);
    assert_eq!(refused(&mut fresh, "tab reopen"), "not-applicable");

    did(&mut harness, "tab close two.rs");
    did(&mut harness, "tab close one.rs");
    assert!(harness.state().files.index_of(&folder.join("one.rs")).is_none());

    let back = did(&mut harness, "tab reopen");
    assert!(back["path"].as_str().unwrap().ends_with("one.rs"), "the newest first: {back}");
    assert_eq!(back["left"], 1);
    assert!(harness.state().files.index_of(&folder.join("one.rs")).is_some());

    // Run again and it reaches the one before that, which is what "the ten most recent" buys.
    let older = did(&mut harness, "tab reopen");
    assert!(older["path"].as_str().unwrap().ends_with("two.rs"), "{older}");
    assert_eq!(refused(&mut harness, "tab reopen"), "not-applicable");
}

#[test]
fn reopening_a_closed_tab_from_the_menu_reaches_the_same_file() {
    let folder = fixture("unluminous-1922-reopen-menu", &[("one.rs", "fn one() {}\n")]);
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open one.rs --permanent");
    did(&mut harness, "tab close");
    choose(&mut harness, Action::ReopenClosedTab);
    assert!(harness.state().files.index_of(&folder.join("one.rs")).is_some());
}

#[test]
fn action_find_ranks_the_menu_entries_the_way_the_palette_does() {
    let mut harness = harness_in(&sample_folder());
    let found = did(&mut harness, "action find line numbers");
    let first = found["actions"][0]["name"].as_str().unwrap_or_default().to_owned();
    assert_eq!(first, "toggle-line-numbers");
    // The menu counts as well as the wording, so a command can be found by where it lives.
    let git = did(&mut harness, "action find git commit");
    let names: Vec<String> = git["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(names.iter().any(|name| name == "git-commit"), "{names:?}");
    // With nothing to look for it is `action list` cut to a readable number, in menu order.
    let all = did(&mut harness, "action find");
    assert_eq!(all["actions"].as_array().unwrap().len(), 20);
    let every = did(&mut harness, "action find --limit 0");
    let listed = did(&mut harness, "action list");
    assert_eq!(
        every["actions"].as_array().unwrap().len(),
        listed["actions"].as_array().unwrap().len(),
        "`--limit 0` is every entry `action list` has"
    );
}

#[test]
fn the_three_editing_settings_are_read_written_and_refused_by_name() {
    let mut harness = harness_in(&sample_folder());
    // What a fresh Unluminous has, which is what it did before any of them existed.
    assert_eq!(did(&mut harness, "settings get editor.indent")["value"], "tabs");
    assert_eq!(did(&mut harness, "settings get editor.auto_indent")["value"], "true");
    assert_eq!(did(&mut harness, "settings get editor.trim")["value"], "false");

    did(&mut harness, "settings set editor.indent spaces:2");
    assert_eq!(did(&mut harness, "settings get editor.indent")["value"], "spaces:2");
    did(&mut harness, "settings set editor.trim true");
    assert!(harness.state().settings.trim_on_save);
    did(&mut harness, "settings set editor.auto_indent false");
    assert!(!harness.state().settings.auto_indent);

    // A word this version has not got is refused with what it does take, which is the rule every
    // other named setting keeps.
    let reply = run(&mut harness, "settings set editor.indent four");
    assert!(!reply.ok);
    assert!(reply.message.contains("spaces:N"), "{}", reply.message);
    assert_eq!(refused(&mut harness, "settings set editor.auto_indent perhaps"), "usage");

    // And all three are in `settings list`, which is what an agent reads to find out they exist.
    let listed = did(&mut harness, "settings list");
    for name in ["editor.indent", "editor.auto_indent", "editor.trim"] {
        assert!(listed.get(name).is_some(), "{name} should be in `settings list`");
    }
}

#[test]
fn the_palette_is_a_modal_the_command_line_can_drive_like_go_to_file() {
    // `modal` is how an agent drives a dialog, so a dialog it has never heard of is a dialog an
    // agent can only look at. `action find` plus `action run` reaches the same command; this is the
    // window's own box being typed into, which is what a screenshot is taken of.
    let mut harness = harness_in(&sample_folder());
    let opened = did(&mut harness, "modal open command-palette");
    assert_eq!(opened["open"], "command-palette");
    assert_eq!(did(&mut harness, "modal state")["open"], "command-palette");

    did(&mut harness, "modal type line numbers");
    let rows = did(&mut harness, "modal results");
    assert_eq!(rows["results"][0]["name"], "toggle-line-numbers");

    let was = harness.state().settings.line_numbers;
    did(&mut harness, "modal accept 0");
    assert_eq!(harness.state().settings.line_numbers, !was);
    assert_eq!(
        did(&mut harness, "modal state")["open"],
        serde_json::Value::Null,
        "running a row shuts it"
    );

    // A row that cannot be used is refused with the reason and the palette stays open, which is
    // what the palette itself does: somebody looking for Redo wants to be told there is nothing to
    // redo, not told there is no such command.
    did(&mut harness, "modal open command-palette --query redo");
    assert_eq!(refused(&mut harness, "modal accept 0"), "not-applicable");
    assert_eq!(did(&mut harness, "modal state")["open"], "command-palette");
    did(&mut harness, "modal cancel");
}

// =================================================================================================
// A value of a kind the command cannot use.
//
// `task-1922` B13. `Request::number` answers `None` both when a key is absent and when its value
// will not parse, so six commands took a word where they take a number, did nothing about it, and
// reported `ok`. Each of the six is here, with the same command given a real number beside it --
// because a refusal that also refused the working form would be a worse fault than the one it
// closes. The walk over the whole catalogue is `refuse_a_word_where_a_command_takes_a_number`,
// beside the other rule in the coverage section below.

/// Refuse `line`, insisting it was a usage refusal, and hand back the sentence.
///
/// [`refused`] answers with the code alone, and what is under test here is that the sentence names
/// the key and quotes what arrived: a refusal that said only "usage" would leave a caller exactly
/// where the silent success left them.
fn refusal(harness: &mut Harness<'static, UnluminousApp>, line: &str) -> String {
    let reply = run(harness, line);
    assert!(!reply.ok, "`{line}` should have been refused, and was not");
    assert_eq!(
        reply.error.as_ref().map(|failure| failure.code.as_str()),
        Some("usage"),
        "`{line}` should be a usage refusal: {}",
        reply.message
    );
    reply.message
}

#[test]
fn window_size_refuses_a_width_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    let said = refusal(&mut harness, "window size --width nonsense");
    assert!(said.contains("width"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    did(&mut harness, "window size --width 1100 --height 720");
}

#[test]
fn window_position_refuses_an_x_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    let said = refusal(&mut harness, "window position --x nonsense");
    assert!(said.contains("x"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    did(&mut harness, "window position --x 40 --y 40");
}

#[test]
fn explorer_width_refuses_a_width_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    let before = harness.state().panes.explorer_width;
    let said = refusal(&mut harness, "explorer width nonsense");
    assert!(said.contains("points"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    assert_eq!(harness.state().panes.explorer_width, before, "nothing moved");
    did(&mut harness, "explorer width 400");
    assert_eq!(harness.state().panes.explorer_width, 400.0);
}

#[test]
fn terminal_height_refuses_a_height_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    let before = harness.state().panes.terminal_height;
    let said = refusal(&mut harness, "terminal height nonsense");
    assert!(said.contains("points"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    assert_eq!(harness.state().panes.terminal_height, before, "nothing moved");
    did(&mut harness, "terminal height 400");
    assert_eq!(harness.state().panes.terminal_height, 400.0);
}

#[test]
fn editor_caret_refuses_a_line_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    did(&mut harness, "tab open notes.txt --permanent");
    // The sample files are one line each, so the document is given some lines to aim at first.
    did(&mut harness, "editor set-text alpha\\nbravo\\ncharlie");
    did(&mut harness, "editor caret --line 1 --column 1");
    let said = refusal(&mut harness, "editor caret --line nonsense");
    assert!(said.contains("line"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    let at = harness.state().caret_position();
    assert_eq!((at.line, at.column), (1, 1), "the caret did not move");
    did(&mut harness, "editor caret --line 2 --column 1");
    let at = harness.state().caret_position();
    assert_eq!((at.line, at.column), (2, 1), "a real number still moves it");
}

#[test]
fn explorer_tree_refuses_a_limit_that_is_not_a_number() {
    let mut harness = harness_in(&sample_folder());
    let said = refusal(&mut harness, "explorer tree --limit nonsense");
    assert!(said.contains("limit"), "{said}");
    assert!(said.contains("nonsense"), "{said}");
    let tree = did(&mut harness, "explorer tree --limit 5");
    assert!(tree["rows"].as_array().unwrap().len() <= 5, "the limit is still honoured");
}

// =================================================================================================
// Dispatch coverage as a rule.
//
// `task-1922` §5.4: this file drives every catalogue command to a success and to a refusal, and a
// walk of `catalogue::COMMANDS` fails naming any command it did not drive. It is the mechanism
// `unluminous-cli/src/documentation.rs` already uses to keep a command from existing without a
// section in the reference, applied to the window: a command that exists and is not tested is a
// failing test.
//
// **It is one test rather than a test a command.** The walk has to read what the drives wrote down,
// and `cargo test` gives every test its own thread and no order, so a walk in a test of its own
// would be asking about drives that may not have happened yet. So the drives are functions this one
// test calls in turn, and `common::commands_driven` is what it reads afterwards -- which every other
// test in this file also writes to, through `did`, `refused` and `drove`, so a command driven
// anywhere in the binary counts.

/// What a drive in the walk is, and what came of it.
///
/// Faults are collected rather than asserted one at a time. There are two hundred and fourteen
/// commands here: a walk that stopped at the first would take two hundred runs to settle, where one
/// that reports all of them takes a handful.
#[derive(Default)]
struct Coverage {
    faults: Vec<String>,
}

impl Coverage {
    /// Drive `line` and expect the window to do it.
    ///
    /// A command that answers on a **later** frame -- a screenshot, a reference search, one of the
    /// waits -- is a command the window accepted, so it counts as a drive: `run_command_line` hands
    /// back nothing for one of those, which is what `None` here means.
    fn works(&mut self, harness: &mut Harness<'static, UnluminousApp>, line: &str) {
        let ctx = harness.ctx.clone();
        match harness.state_mut().run_command_line(line, &ctx) {
            Some(reply) => {
                note_a_drive(&reply.command, reply.ok);
                if !reply.ok {
                    self.faults.push(format!("`{line}` was refused: {}", reply.message));
                }
            }
            None => note_a_driven_line(line, true),
        }
        harness.step();
    }

    /// Drive `line` and expect the window to refuse it, in a way a script can match on.
    fn refuses(&mut self, harness: &mut Harness<'static, UnluminousApp>, line: &str) {
        let ctx = harness.ctx.clone();
        match harness.state_mut().run_command_line(line, &ctx) {
            Some(reply) => {
                note_a_drive(&reply.command, reply.ok);
                if reply.ok {
                    self.faults
                        .push(format!("`{line}` should have been refused: {}", reply.message));
                }
                if reply.command.is_empty() {
                    self.faults.push(format!(
                        "`{line}` was refused before it reached the window, so it says nothing about \
                         the command: {}",
                        reply.message
                    ));
                }
            }
            None => self.faults.push(format!("`{line}` should have been refused, and was held")),
        }
        harness.step();
    }

    /// Drive `line` for its own sake, expecting nothing of it.
    ///
    /// For the handful of lines that are there to put the window into the state the next drive needs,
    /// where whether that one worked is not what is being asked.
    fn sets_up(&mut self, harness: &mut Harness<'static, UnluminousApp>, line: &str) {
        let ctx = harness.ctx.clone();
        if let Some(reply) = harness.state_mut().run_command_line(line, &ctx) {
            note_a_drive(&reply.command, reply.ok);
        }
        harness.step();
    }
}

/// The commands no test can drive to a success, and why each one cannot.
///
/// `task-1922` §5.4 asks for this to be named rather than for anything to be quietly skipped, and
/// the walk fails if a command is on this list **and** was driven anyway, so the list cannot grow
/// stale in the direction that hides something. Nothing is excluded from the **refusal** half: a
/// value a command has no name for is refused before the window dispatches anything, so every
/// command in the catalogue is refusable including the ones below.
const CANNOT_BE_MADE_TO_SUCCEED: &[(&str, &str)] = &[
    // The client answers these without a running Unluminous, so `run_cli` never sees one. They are
    // tested in `unluminous-cli` itself, where they live.
    ("instances", "the client answers it; it reads the instance files and never reaches a window"),
    ("launch", "the client answers it, by starting a second Unluminous process"),
    ("commands", "the client answers it, out of the catalog it already holds"),
    ("version", "the client answers it, out of its own build information"),
    ("mcp.serve", "the client answers it, by becoming a Model Context Protocol server"),
    ("mcp.install", "the client answers it, by rewriting an agent's own configuration on this machine"),
    ("setup", "the client answers it, by connecting every agent on this machine; `unluminous-cli`'s own tests and tools/test-fresh-install.ps1 drive it"),
    ("mcp.config", "the client answers it, out of the catalog and this machine's paths"),
    ("mcp.tools", "the client answers it, out of the catalog it already holds"),
    // `task-2314`: the MCP driver answers these, and the client hands them to the same driver.
    ("batch", "the MCP driver answers it, by sending each step to the window as its own request; `batch::tests` drive it"),
    ("git.diff", "the MCP driver answers it, by running the machine's git in the project folder; `driver::tests::git_diff_answers_with_the_text_of_what_changed` drives it"),
    // And the four that do reach the window and must not be allowed to finish.
    ("quit", "it ends the window, and the walk has the rest of the catalog still to drive"),
    // It is on a thread since `task-1984` L1, so the coverage walk sees a hold rather than a reply
    // -- and it would still ask the real GitHub, because this walk stands up no server.
    // `update_check_does_not_block_the_frame_it_arrives_on` and
    // `update_check_answers_with_what_the_releases_page_said` drive it against one on loopback.
    ("update.check", "it asks the releases page, and this walk stands up no server to answer it"),
    ("debug.install", "it downloads and installs a debug adapter onto this machine"),
    ("voice.install", "it downloads the speech model, 66 MB, into the person's own folder; `unluminous-voice`'s example and tests drive the download"),
    ("explorer.reveal", "it hands the path to the operating system's own file manager"),
    // Three that need something a window with no web view behind it has not got.
    ("browser.back", "it needs a rendered page with somewhere behind it, and a test window renders none"),
    ("browser.forward", "it needs a rendered page with somewhere ahead of it, and a test window renders none"),
    ("browser.reload", "it drives the one native view, which a test window has not got: `Browser::showing` is None, so the tab is never the one being rendered"),
    // Two that need a live Jupyter kernel, which needs a Python with ipykernel on the machine. This walk
    // depends on nothing it did not make; `notebooks.rs` drives both against a real kernel when there
    // is one. `task-2220`.
    ("notebook.variables", "it reads a live kernel's namespace, and this walk starts no kernel"),
    ("notebook.input", "it answers an input() a running cell is waiting on, and this walk runs no cell"),
];

/// One part of the walk: what it drives, named for a failure, and the function that drives it.
type Drive = (&'static str, fn(&mut Coverage));

/// Every command in the catalogue is driven to a success and to a refusal.
///
/// **The drives run side by side, each on a thread of its own (`task-2364`).** Each opens a window of its own,
/// so none depends on another, and one after another they were the longest test in this binary: 89 s alone,
/// and 297 s while two other binaries ran beside it. What they drove is recorded in one table
/// (`commands_driven`), which is read once all of them have finished.
///
/// **The walk drives everything it counts.** The `search` and `update` commands were only ever driven by
/// the tests of their own further down this file, so the walk passed only when those had finished before it
/// read the table. Once its drives ran side by side it finished first and reported twelve commands as never
/// driven. It calls those tests itself now, so it gives the same answer run alone or with the whole binary.
#[test]
fn every_catalogue_command_is_driven_both_ways() {
    let drives: [Drive; 18] = [
        ("refuse a value no command has a name for", refuse_a_value_no_command_has_a_name_for),
        (
            "refuse a word where a command takes a number",
            refuse_a_word_where_a_command_takes_a_number,
        ),
        ("the window and the tabs", drive_the_window_and_the_tabs),
        ("the editing commands", drive_the_editing_commands),
        ("the panels and the explorer", drive_the_panels_and_the_explorer),
        ("the modals and the settings", drive_the_modals_and_the_settings),
        ("the terminal and the runs", drive_the_terminal_and_the_runs),
        ("the canvas", drive_the_canvas),
        ("a paused debugger", drive_a_paused_debugger),
        ("a repository", drive_a_repository),
        ("a contributed tab", drive_a_contributed_tab),
        ("the project", drive_the_project),
        ("a notebook", drive_a_notebook),
        ("the voice", drive_the_voice),
        ("the search area", drive_the_search),
        ("the updates", drive_the_updates),
        ("pairing a phone", drive_the_pairing),
        ("the phone setup", drive_the_phone_setup),
    ];
    let mut coverage = Coverage::default();
    std::thread::scope(|scope| {
        let running: Vec<_> = drives
            .iter()
            .map(|(name, drive)| {
                let thread = std::thread::Builder::new().name(format!("drive {name}"));
                let handle = thread
                    .spawn_scoped(scope, move || {
                        let mut own = Coverage::default();
                        drive(&mut own);
                        own.faults
                    })
                    .expect("a thread for the drive");
                (name, handle)
            })
            .collect();
        wait_for_the_drives(&running);
        for (name, handle) in running {
            match handle.join() {
                Ok(faults) => coverage.faults.extend(faults),
                Err(_) => coverage
                    .faults
                    .push(format!("the drive of {name} panicked; its message is above")),
            }
        }
    });

    let driven = commands_driven();
    let mut missing = Vec::new();
    for command in unluminous_cli::catalogue::COMMANDS {
        let wire = command.wire();
        let ways = driven.get(&wire).copied().unwrap_or_default();
        let excluded = CANNOT_BE_MADE_TO_SUCCEED.iter().find(|(name, _)| *name == wire);
        match excluded {
            Some((_, reason)) if ways.succeeded => missing.push(format!(
                "`{}` is on the list of what cannot be made to succeed -- {reason} -- and something \
                 drove it to a success anyway. Take it off the list.",
                command.typed()
            )),
            Some(_) => {}
            None if !ways.succeeded => missing.push(format!(
                "`{}` is never driven to a success by any test in this file. Add a drive, or add it \
                 to CANNOT_BE_MADE_TO_SUCCEED with the reason.",
                command.typed()
            )),
            None => {}
        }
        if !ways.refused {
            missing.push(format!(
                "`{}` is never driven to a refusal by any test in this file.",
                command.typed()
            ));
        }
    }

    let faults: Vec<String> = coverage.faults.into_iter().chain(missing).collect();
    assert!(faults.is_empty(), "{} faults:\n  {}", faults.len(), faults.join("\n  "));
}

/// The longest the walk's drives may take together. On a quiet machine they take under a minute, and
/// 282 s was the longest a loaded machine has been measured to take.
const DRIVES_MAY_TAKE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// Wait for every drive to finish, or end the test binary naming the drives still running.
///
/// `task-3238`. A drive that never returned held this test, and `std::thread::scope` waits for every
/// thread even after a panic, so the whole binary ran for 55 minutes until it was stopped by hand, and
/// its output was lost with it. Past [`DRIVES_MAY_TAKE`] this writes which drives are still running to
/// the stream itself, past libtest's capture, and exits with a failure, so the run log says what held.
fn wait_for_the_drives(running: &[(&&str, std::thread::ScopedJoinHandle<'_, Vec<String>>)]) {
    let deadline = std::time::Instant::now() + DRIVES_MAY_TAKE;
    while running.iter().any(|(_, handle)| !handle.is_finished()) {
        if std::time::Instant::now() >= deadline {
            let held: Vec<&str> = running
                .iter()
                .filter(|(_, handle)| !handle.is_finished())
                .map(|(name, _)| **name)
                .collect();
            use std::io::Write;
            let _ = writeln!(
                std::io::stderr(),
                "every_catalogue_command_is_driven_both_ways: these drives were still running after \
                 {} seconds, so the test binary is ending: {}",
                DRIVES_MAY_TAKE.as_secs(),
                held.join(", ")
            );
            std::process::exit(101);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// A value a command has no name for is a usage refusal, whatever the command.
///
/// `task-1804`'s rule -- a key the schema offered but this command does not name is refused rather
/// than dropped -- asked of every command at once. It is the refusal half of the coverage above for
/// every one of them, which is why the exclusion list is only about successes: this is decided in
/// `unknown_argument_refusal`, before anything is dispatched, so it is safe to ask even of `quit`.
///
/// The request is built by hand rather than typed as a line, because the client's own parser refuses
/// an unknown flag before it sends anything -- which is right, and is a different rule tested in
/// `a_command_line_that_will_not_parse_is_refused_before_anything_happens`. What is under test here
/// is the window's half, reached the way the MCP server reaches it: an `arguments` object written by
/// something that is not `unluminous-cli`.
fn refuse_a_value_no_command_has_a_name_for(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    for command in unluminous_cli::catalogue::COMMANDS {
        let mut arguments = serde_json::Map::new();
        arguments.insert("unluminous-no-such-value".to_owned(), serde_json::json!("x"));
        let request = unluminous_cli::protocol::Request::new("", &command.wire(), arguments);
        let ctx = harness.ctx.clone();
        let Some(reply) = harness.state_mut().run_cli_for_test(&request, &ctx) else {
            coverage.faults.push(format!(
                "`{}` held rather than refusing a value it has no name for",
                command.typed()
            ));
            continue;
        };
        note_a_drive(&reply.command, reply.ok);
        match reply.error {
            Some(failure) if failure.code == "usage" => {}
            Some(failure) => coverage.faults.push(format!(
                "`{}` refused a value it has no name for with `{}` rather than `usage`: {}",
                command.typed(),
                failure.code,
                failure.message
            )),
            None => coverage.faults.push(format!(
                "`{}` took a value it has no name for and called it a success: {}",
                command.typed(),
                reply.message
            )),
        }
        harness.step();
    }
}

/// Every name the catalogue declares a number is refused a word, whatever the command.
///
/// `task-1922` B13's rule asked of the whole catalogue at once, which is why the six above do not
/// have to be joined by a seventh when a name is marked a number later: this finds it. Like its
/// sibling above it needs no exclusions, because `wrong_number_refusal` decides before anything is
/// dispatched, so it is safe to ask even of `quit`.
///
/// The request is built by hand rather than typed as a line, for the same reason
/// `refuse_a_value_no_command_has_a_name_for` builds one: what is under test is the window's half,
/// reached the way the MCP server reaches it.
fn refuse_a_word_where_a_command_takes_a_number(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let mut asked = 0;
    for command in unluminous_cli::catalogue::COMMANDS {
        for name in unluminous_cli::catalogue::value_names(command) {
            match unluminous_cli::catalogue::kind_of(command, name) {
                Some(unluminous_cli::catalogue::Kind::Whole)
                | Some(unluminous_cli::catalogue::Kind::Number) => {}
                _ => continue,
            }
            asked += 1;
            let mut arguments = serde_json::Map::new();
            arguments.insert(name.to_owned(), serde_json::json!("nonsense"));
            let request = unluminous_cli::protocol::Request::new("", &command.wire(), arguments);
            let ctx = harness.ctx.clone();
            let Some(reply) = harness.state_mut().run_cli_for_test(&request, &ctx) else {
                coverage.faults.push(format!(
                    "`{}` held rather than refusing a word for {name}",
                    command.typed()
                ));
                continue;
            };
            note_a_drive(&reply.command, reply.ok);
            match reply.error {
                Some(failure) if failure.code == "usage" => assert!(
                    failure.message.contains(name) && failure.message.contains("nonsense"),
                    "`{}` refused a word for {name} without saying which or what: {}",
                    command.typed(),
                    failure.message
                ),
                Some(failure) => coverage.faults.push(format!(
                    "`{}` refused a word for {name} with `{}` rather than `usage`: {}",
                    command.typed(),
                    failure.code,
                    failure.message
                )),
                None => coverage.faults.push(format!(
                    "`{}` took a word for {name} and called it a success: {}",
                    command.typed(),
                    reply.message
                )),
            }
            harness.step();
        }
    }
    assert!(asked > 100, "only {asked} names are declared numbers, which cannot be right");
}

/// The project the walk drives, small enough that a tree and a file list are quick to read.
///
/// `src/main.rs` has a function called from another, a comment, a block that can be folded and a
/// bracket on line 1 whose partner is on line 5 -- four of the drives below want one of those.
fn dispatch_folder() -> std::path::PathBuf {
    fixture(
        "unluminous-dispatch-coverage",
        &[
            ("readme.md", "# Readme\n\nSome prose with teh word in it.\n"),
            ("notes.txt", "notes one\nnotes two\n"),
            (
                "src/main.rs",
                "fn helper(value: usize) -> usize {\n    // a comment\n    let total = value + 1;\n    total\n}\n\nfn main() {\n    let answer = helper(2);\n    println!(\"{answer}\");\n}\n",
            ),
            ("src/other.rs", "pub fn other() {}\n"),
            ("docs/one.md", "# One\n"),
        ],
    )
}

/// `status`, the window itself, the browser tabs, the file tabs and the panes.
fn drive_the_window_and_the_tabs(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let c = coverage;

    c.works(&mut harness, "status --json");
    c.works(&mut harness, "mcp status --json");
    c.works(&mut harness, "window focus");
    c.works(&mut harness, "window size --width 1100 --height 720");
    c.works(&mut harness, "window position --x 40 --y 40");
    c.works(&mut harness, "window message Ready for the next step");
    // The shortcuts on the rail and the top bar, `task-2404`.
    c.works(&mut harness, "window shortcuts --json");
    c.refuses(&mut harness, "window shortcuts --bar bottom");
    c.works(&mut harness, "window unpin Version Control");
    c.refuses(&mut harness, "window unpin No Such Shortcut");
    c.works(&mut harness, "window pin Version Control");
    c.refuses(&mut harness, "window pin --bar middle Project");
    c.works(&mut harness, "window move --bar top Version Control");
    c.refuses(&mut harness, "window move Version Control");
    c.works(&mut harness, "window move --bar rail Version Control");

    // Before anything has been closed, so there is genuinely nothing to reopen.
    c.refuses(&mut harness, "tab reopen");
    c.works(&mut harness, "tab open readme.md");
    c.refuses(&mut harness, "tab open no-such-file.md");
    c.works(&mut harness, "tab list --json");
    c.works(&mut harness, "tab show readme.md");
    c.refuses(&mut harness, "tab show 99");
    c.works(&mut harness, "tab open src/main.rs --permanent");
    c.works(&mut harness, "tab next");
    c.works(&mut harness, "tab previous");
    c.works(&mut harness, "tab move 0");
    c.refuses(&mut harness, "tab move 0 --tab no-such.md");
    c.works(&mut harness, "tab save");
    c.works(&mut harness, "tab reload --discard");
    c.refuses(&mut harness, "tab close no-such-file.md");
    c.works(&mut harness, "tab open notes.txt");
    c.works(&mut harness, "tab close notes.txt");
    c.works(&mut harness, "tab reopen");
    c.works(&mut harness, "tab save-as copy.md");

    c.works(&mut harness, "pane list --json");
    c.works(&mut harness, "pane split");
    c.works(&mut harness, "pane focus 1");
    c.refuses(&mut harness, "pane focus 9");
    c.works(&mut harness, "pane width 0 0.35");
    c.refuses(&mut harness, "pane width 9 0.35");
    // Two panes: the first moved after the second, then a move to where it already is. `task-2280`.
    c.works(&mut harness, "pane place 0 2");
    c.refuses(&mut harness, "pane place 0 0");
    // And back, so the pane with the keyboard is on the right again for `pane move left` below.
    c.sets_up(&mut harness, "pane place 1 0");
    c.works(&mut harness, "pane move left");
    c.refuses(&mut harness, "pane move sideways");
    // `pane move left` takes the tab out of the pane it was in, and a pane with nothing in it is
    // not kept -- which is `OpenFiles::tidy`'s own invariant. So the area has to be split again
    // before there is anything for these two to undo.
    c.sets_up(&mut harness, "pane split");
    c.works(&mut harness, "pane unsplit");
    c.refuses(&mut harness, "pane unsplit-all");
    c.sets_up(&mut harness, "pane split");
    c.works(&mut harness, "pane unsplit-all");

    // A browser tab, which is an ordinary tab holding a page rather than a text document. Nothing is
    // fetched: there is no web view behind a test window, so what is under test is the tab.
    c.works(&mut harness, "browser open https://example.com/");
    c.works(&mut harness, "browser status --json");
    // The visited addresses. A test window has no settings folder, so the list is empty and the answer
    // says nothing matches, which is still a success. `task-2203`.
    c.works(&mut harness, "browser history --json");
    c.works(&mut harness, "browser history example");
    // The page's zoom is the tab's own, so it is set with no native view behind it. `task-2255`.
    c.works(&mut harness, "browser zoom 1.5");
    c.refuses(&mut harness, "browser zoom big");
    // The page's Find bar is the window's own, so it opens and closes with no native view behind it, and a
    // hit test with no page placed answers that the click reaches the window. `task-2786`.
    c.works(&mut harness, "browser find Example");
    c.works(&mut harness, "browser find --close");
    c.works(&mut harness, "browser hit 10 10");
    c.refuses(&mut harness, "browser open");
    c.sets_up(&mut harness, "tab open readme.md");
    c.refuses(&mut harness, "browser find example");
    c.refuses(&mut harness, "browser status --json");
    c.refuses(&mut harness, "browser reload");

    // Last, because it is answered on a later frame and leaves the window waiting for one.
    c.works(
        &mut harness,
        &format!("window screenshot {}", dispatch_folder().join("shot.png").display()),
    );
}

/// Everything that reads or changes the document: the caret, the text, the folds and the marks.
fn drive_the_editing_commands(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let c = coverage;

    // Before anything has jumped, so there is genuinely nowhere to go back to.
    c.sets_up(&mut harness, "tab open src/main.rs");
    c.refuses(&mut harness, "editor navigate-back");
    c.refuses(&mut harness, "editor navigate-forward");
    c.works(&mut harness, "editor definition helper --open --json");
    c.works(&mut harness, "editor navigate-back");
    c.works(&mut harness, "editor navigate-forward");
    // **`editor definition` has no refusal of its own**, and that is `task-1675`'s honesty rule
    // rather than an omission: a name nothing defines answers "no definition found", and a name
    // asked about from a file whose own language names no definers is still answered out of the
    // project index. Its refusal is the one every command has, in
    // `refuse_a_value_no_command_has_a_name_for`.

    c.works(&mut harness, "editor status --json");
    c.works(&mut harness, "editor text");
    c.works(&mut harness, "editor caret --line 3 --column 5");
    c.works(&mut harness, "editor select --all");
    c.works(&mut harness, "editor scroll --top");
    c.works(&mut harness, "editor complete --stem he --limit 5 --json");
    // Outside a call it answers that there is no signature, which is a success: the question had an
    // answer. Inside one it is `tests/completion_semantic.rs`'s.
    c.works(&mut harness, "editor signature --json");
    c.refuses(&mut harness, "editor complete --choose no_such_candidate_at_all");

    // **The four that read the file as it was written come before the ones that change it.** Line 1
    // column 34 is the brace that closes on line 5, and `total` is a word in the text: a drive that
    // had already commented a line out or duplicated one would be asking about a different file.
    c.works(&mut harness, "editor caret --line 1 --column 34");
    c.works(&mut harness, "editor bracket --json");
    c.works(&mut harness, "editor find total --json");
    c.works(&mut harness, "editor replace total sum --all --json");
    c.works(&mut harness, "editor references helper --json");
    c.works(&mut harness, "editor rename helper2 --name helper --json");

    c.works(&mut harness, "editor insert Hello");
    c.works(&mut harness, "editor undo");
    c.works(&mut harness, "editor redo");
    c.works(&mut harness, "editor indent");
    c.works(&mut harness, "editor dedent");
    c.works(&mut harness, "editor comment --toggle");
    c.works(&mut harness, "editor lines duplicate");
    c.refuses(&mut harness, "editor lines nonsense");
    c.works(&mut harness, "editor trim");
    c.works(&mut harness, "editor set-text hello");
    c.refuses(&mut harness, "editor set-text --from-file no-such-file.md");
    c.works(&mut harness, "editor undo");
    c.sets_up(&mut harness, "tab reload --discard");

    // A source file has no preview, which is the absent control rule reaching the command line.
    c.works(&mut harness, "editor view raw");
    c.refuses(&mut harness, "editor view preview");
    c.refuses(&mut harness, "editor preview --json");
    c.refuses(&mut harness, "editor preview-select --all");
    c.sets_up(&mut harness, "tab open readme.md");
    c.works(&mut harness, "editor view preview");
    c.works(&mut harness, "editor preview --json");
    c.works(&mut harness, "editor preview-select --all");
    c.sets_up(&mut harness, "editor view raw");

    // `task-2634`: a picture pasted into a Markdown file. In a folder of its own, so the `images` folder it
    // makes is not in this project for a later picture of the explorer to show. A source file refuses it.
    let pasted = fixtures_root().join("unluminous-drive-paste-picture");
    let _ = std::fs::remove_dir_all(&pasted);
    std::fs::create_dir_all(&pasted).expect("a folder");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0x30, 0x70, 0xC0, 255]))
        .save(pasted.join("dot.png"))
        .expect("a picture");
    std::fs::write(pasted.join("note.md"), "A note.\n").expect("a note");
    let picture = pasted.join("dot.png");
    let note = pasted.join("note.md");
    c.sets_up(&mut harness, &format!("tab open {}", note.display()));
    c.works(&mut harness, &format!("editor paste-picture --from-file {}", picture.display()));
    c.refuses(&mut harness, "editor paste-picture --from-file no-such-picture.png");
    c.sets_up(&mut harness, "tab close --discard");

    c.sets_up(&mut harness, "tab open src/main.rs");
    c.works(&mut harness, "fold list --json");
    c.works(&mut harness, "fold collapse --all");
    c.works(&mut harness, "fold expand --all");
    c.works(&mut harness, "fold toggle --line 1");
    c.refuses(&mut harness, "fold toggle --line 9999");
    c.refuses(&mut harness, "fold collapse --line 9999");
    c.refuses(&mut harness, "fold expand --line 9999");
    c.refuses(&mut harness, "fold others --selection");
    c.sets_up(&mut harness, "editor select --from-line 3 --to-line 3");
    c.works(&mut harness, "fold others");
    c.sets_up(&mut harness, "fold expand --all");

    c.works(&mut harness, "highlight add --from-line 1 --to-line 2");
    c.refuses(&mut harness, "highlight add --text no_such_text_anywhere");
    c.works(&mut harness, "highlight list --json");
    c.works(&mut harness, "highlight clear --all");
    c.works(&mut harness, "highlight apply --json-text []");
    c.refuses(&mut harness, "highlight apply --from-file no-such.json");

    // The gestures, which hold until their frames have been drawn, so each goes through `drove`.
    for line in [
        "input move 300 220",
        "input click 300 220",
        "input key Escape",
        "input text hi",
        "input wheel -3",
        "input drag 300 220 --to-x 360 --to-y 260",
    ] {
        drove(&mut harness, line);
    }
    c.refuses(&mut harness, "input key NoSuchKeyName");
    c.refuses(&mut harness, "input wheel nonsense");
    c.refuses(&mut harness, "input click nonsense 220");
    c.refuses(&mut harness, "input move nonsense 220");
    c.refuses(&mut harness, "input drag nonsense 220");
    c.refuses(&mut harness, "input text");
}

/// The panels, the explorer and the actions.
fn drive_the_panels_and_the_explorer(coverage: &mut Coverage) {
    let folder = copy_out_of_the_repository(&dispatch_folder(), "unluminous-dispatch-explorer");
    let mut harness = harness_in(&folder);
    let c = coverage;

    c.works(&mut harness, "panel list --json");
    c.works(&mut harness, "panel dock terminal right");
    c.refuses(&mut harness, "panel dock nosuchpanel right");
    c.refuses(&mut harness, "panel dock terminal sideways");
    c.works(&mut harness, "panel size terminal --height 320");
    c.refuses(&mut harness, "panel size nosuchpanel --height 320");
    c.works(&mut harness, "panel zoom explorer 1.35");
    c.refuses(&mut harness, "panel zoom nosuchpanel 1.35");
    c.works(&mut harness, "panel fill right");
    c.refuses(&mut harness, "panel fill sideways");
    c.works(&mut harness, "panel fill right off");
    c.works(&mut harness, "panel reset");

    c.works(&mut harness, "explorer show");
    c.works(&mut harness, "explorer hide");
    c.works(&mut harness, "explorer toggle");
    c.works(&mut harness, "explorer width 320");
    c.works(&mut harness, "explorer filter one");
    c.sets_up(&mut harness, "explorer filter");
    c.works(&mut harness, "explorer expand src");
    c.refuses(&mut harness, "explorer expand no-such-folder");
    c.works(&mut harness, "explorer collapse src");
    c.refuses(&mut harness, "explorer collapse no-such-folder");
    c.works(&mut harness, "explorer tree --json");
    c.works(&mut harness, "explorer files --limit 20 --json");
    c.works(&mut harness, "explorer select readme.md");
    c.refuses(&mut harness, "explorer select no-such-file.md");
    c.sets_up(&mut harness, "tab open src/main.rs");
    c.works(&mut harness, "explorer select-open-file");
    c.works(&mut harness, "explorer new-folder made");
    c.refuses(&mut harness, "explorer new-folder made");
    c.works(&mut harness, "explorer new-file made/today.md");
    c.refuses(&mut harness, "explorer new-file made/today.md");
    // File templates, `task-2336`.
    c.works(&mut harness, "explorer new-file made/page --template html-file");
    c.refuses(&mut harness, "explorer new-file made/other --template no-such-template");
    c.works(&mut harness, "explorer templates");
    c.works(&mut harness, "explorer templates html-file");
    c.refuses(&mut harness, "explorer templates no-such-template");
    c.works(&mut harness, "explorer template-set Stub --extension rs --body fn --project");
    c.refuses(&mut harness, "explorer template-set rust-file --rename Other");
    c.works(&mut harness, "explorer template-remove Stub --project");
    c.refuses(&mut harness, "explorer template-remove Stub --project");
    c.works(&mut harness, "explorer save-template made/today.md --name Today --project");
    c.refuses(&mut harness, "explorer save-template no-such-file.md");
    c.works(&mut harness, "tab new --name scratch.md");
    c.refuses(&mut harness, "tab new --template no-such-template");
    c.works(&mut harness, "explorer move made/today.md docs");
    c.refuses(&mut harness, "explorer move no-such-file.md docs");
    c.works(&mut harness, "explorer delete docs/today.md");
    c.refuses(&mut harness, "explorer delete no-such-file.md");
    c.works(&mut harness, "explorer reload");
    c.works(&mut harness, "explorer choose readme.md");
    c.works(&mut harness, "explorer choose src/main.rs --add");
    c.refuses(&mut harness, "explorer choose no-such-file.md");
    c.works(&mut harness, "explorer copy-in readme.md made");
    c.refuses(&mut harness, "explorer copy-in no-such-file.md made");

    c.works(&mut harness, "action list --json");
    c.works(&mut harness, "action find line numbers --json");
    c.works(&mut harness, "action run toggle-line-numbers");
    c.refuses(&mut harness, "action run no-such-action");

    c.works(&mut harness, "plugins list --json");
    c.works(&mut harness, "plugins show mermaid --json");
    c.refuses(&mut harness, "plugins show no-such-plugin --json");
    c.works(&mut harness, "plugins disable mermaid");
    c.works(&mut harness, "plugins enable mermaid");
    c.refuses(&mut harness, "plugins enable no-such-plugin");
    c.works(&mut harness, "plugins install mermaid");
    c.refuses(&mut harness, "plugins install no-such-plugin");
    c.works(&mut harness, "plugins reload --json");
    c.works(&mut harness, "plugins pane agent-tasks/board --show");
    c.refuses(&mut harness, "plugins pane no-such/pane --show");
    c.works(&mut harness, "plugins run agent-tasks board --json");
    c.refuses(&mut harness, "plugins run no-such-plugin board");
    c.works(&mut harness, "plugins view agent-tasks --json");
    c.refuses(&mut harness, "plugins view no-such-plugin");
    c.refuses(&mut harness, "plugins tab no-such/tab --open");

    std::fs::remove_dir_all(&folder).ok();
}

/// The modals, the settings, the themes and the project's recent list.
fn drive_the_modals_and_the_settings(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    // A settings folder of its own, because `background add` and `background remove` write pictures
    // into the settings folder of the store the window was given. Before `task-2105` this walk had no
    // store, and the two commands wrote into and deleted from the person's own backgrounds folder.
    let settings =
        fixtures_root().join(format!("unluminous-dispatch-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&settings);
    std::fs::create_dir_all(&settings).expect("make the settings folder");
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    let c = coverage;

    c.works(&mut harness, "modal list --json");
    c.works(&mut harness, "modal state --json");
    // Before one is open, so there is genuinely none to move, size, reset or cancel.
    c.refuses(&mut harness, "modal cancel");
    c.refuses(&mut harness, "modal move --x 10");
    c.refuses(&mut harness, "modal size --width 800");
    c.refuses(&mut harness, "modal reset");
    c.refuses(&mut harness, "modal zoom 1.2");
    c.works(&mut harness, "modal open go-to-file --query one");
    c.refuses(&mut harness, "modal open no-such-modal");
    c.works(&mut harness, "modal type one");
    c.works(&mut harness, "modal results --limit 5 --json");
    c.works(&mut harness, "modal move --x 60 --y 60");
    c.works(&mut harness, "modal size --width 900 --height 600");
    c.works(&mut harness, "modal reset");
    c.works(&mut harness, "modal zoom 1.2");
    c.refuses(&mut harness, "modal zoom 9");
    c.works(&mut harness, "modal zoom reset");
    c.works(&mut harness, "modal choose 0");
    c.works(&mut harness, "modal accept");
    c.sets_up(&mut harness, "modal open go-to-file --query nothing-matches-this");
    c.refuses(&mut harness, "modal choose 0");
    c.refuses(&mut harness, "modal accept 0");
    c.works(&mut harness, "modal cancel");

    // The Report an Issue modal. `report send --no-browser` writes the issue and gathers the files, and a
    // window a test built never opens a browser either way. `task-2276`.
    c.refuses(&mut harness, "report send --no-browser");
    c.refuses(&mut harness, "report detach window.png");
    c.refuses(&mut harness, "report screenshot");
    c.works(&mut harness, "report open --title \"From the walk\"");
    c.refuses(&mut harness, "report open --kind sideways");
    c.works(&mut harness, "report status --json");
    c.works(&mut harness, "report set --kind feature --logs off");
    c.refuses(&mut harness, "report set --system maybe");
    c.works(&mut harness, "report attach notes.txt");
    c.refuses(&mut harness, "report attach no-such-file.txt");
    c.works(&mut harness, "report detach notes.txt");
    c.works(&mut harness, "report screenshot");
    c.works(&mut harness, "report send --no-browser");
    c.works(&mut harness, "report close --discard");

    // The Set Up Unluminous dialog, with a plan and steps of the walk's own, so nothing here reads or
    // changes the agents, the path or the microphone of the machine running it. `task-2301`.
    {
        use std::sync::Arc;
        use unluminous_app::app::setup::{Plan, Row};
        use unluminous_cli::setup::State;
        let plan = || Plan {
            rows: vec![
                Row::new("claude", State::Would, "Gives Claude Code its tools."),
                Row::new("microphone", State::Would, "Asks for the microphone."),
            ],
            ..Plan::default()
        };
        harness.state_mut().use_a_setup(
            Arc::new(plan),
            Arc::new(|name: &str, _: &dyn Fn(f32, &str)| (State::Done, format!("Set up {name}."))),
        );
    }
    c.works(&mut harness, "setup status --json");
    c.works(&mut harness, "setup open");
    c.works(&mut harness, "setup run claude");
    c.refuses(&mut harness, "setup run gemini");
    c.works(&mut harness, "setup decline microphone");
    c.refuses(&mut harness, "setup decline server");
    c.works(&mut harness, "setup close --dont-show-again");
    // This window has a project, so it has none to choose (`task-2305`).
    c.refuses(&mut harness, "setup project");

    c.works(&mut harness, "settings list --json");
    c.works(&mut harness, "settings get appearance.font.size");
    c.refuses(&mut harness, "settings get no.such.key");
    c.works(&mut harness, "settings set appearance.font.size 20");
    c.refuses(&mut harness, "settings set no.such.key 1");
    c.works(&mut harness, "settings reset appearance.font.size");
    c.refuses(&mut harness, "settings reset no.such.key");
    c.works(&mut harness, "settings fonts --json");
    // The keymap, `task-2286`: list it, bind a chord, take it back, and refuse what cannot be bound.
    c.works(&mut harness, "settings keymap ctrl+d --json");
    c.works(&mut harness, "settings bind duplicate-line Ctrl+Shift+Y");
    c.works(&mut harness, "settings bind duplicate-line --reset");
    c.refuses(&mut harness, "settings bind duplicate-line Ctrl+C");
    c.refuses(&mut harness, "settings bind teleport F4");
    // A test's window never lets telemetry run, so this answers why it is off and sends nothing.
    c.works(&mut harness, "settings telemetry --json");
    c.works(&mut harness, "settings telemetry --flush");
    // The ACP registry (`task-2308`), read from the copy the tests keep so nothing is fetched.
    std::env::set_var("UNLUMINOUS_ACP_REGISTRY", acp_registry_fixture());
    c.works(&mut harness, "settings acp-registry claude --json");
    c.works(&mut harness, "settings acp-add claude-acp --name acp-walk");
    c.refuses(&mut harness, "settings acp-add no-such-agent");
    c.works(&mut harness, "settings acp-add gemini");
    c.works(&mut harness, "settings acp-update gemini");
    c.refuses(&mut harness, "settings acp-update no-such-agent");
    c.works(&mut harness, "settings acp-remove gemini");
    c.refuses(&mut harness, "settings acp-remove gemini");

    // The backgrounds, which are files in Unluminous's own folder rather than a setting on its own.
    // Added from a picture this walk writes, so nothing depends on what is on the machine.
    let picture = a_picture_to_add();
    c.works(&mut harness, "background list --json");
    c.works(&mut harness, &format!("background add {} --keep", picture.display()));
    c.refuses(&mut harness, "background add no-such-picture.png");
    c.works(&mut harness, "background use a-background.png");
    c.refuses(&mut harness, "background use no-such-picture.png");
    c.works(&mut harness, "background remove a-background.png");
    c.refuses(&mut harness, "background remove no-such-picture.png");

    // A project of its own, in a folder this walk owns. `--no-git`, so it needs no git on the machine.
    let made = new_project_folder();
    c.works(
        &mut harness,
        &format!("explorer new-project a-new-project --location {} --no-git", made.display()),
    );
    c.refuses(&mut harness, "explorer new-project a/b");

    c.works(&mut harness, "theme list --json");
    c.works(&mut harness, "theme show --json");
    c.refuses(&mut harness, "theme show no-such-theme --json");
    c.works(&mut harness, "theme set unluminous/dark");
    c.refuses(&mut harness, "theme set no-such-theme");
    // The window's shader and cursor effect (`task-2612`).
    c.works(&mut harness, "theme shader crt");
    c.works(&mut harness, "theme shader");
    c.works(&mut harness, "theme shader crt --terminals keep");
    c.refuses(&mut harness, "theme shader crt --terminals sideways");
    c.refuses(&mut harness, "theme shader not a shader");
    c.works(&mut harness, "theme shader none --terminals cover");
    c.works(&mut harness, "theme shaders --json");
    c.works(&mut harness, "theme cursor-effect sonar");
    c.works(&mut harness, "theme cursor-effect");
    c.works(&mut harness, "theme cursor-effect none");
    c.refuses(&mut harness, "theme cursor-effect not an effect");
    c.works(&mut harness, "theme cursor-effects --json");

    c.works(&mut harness, "project recent --json");
    // A window started with no project says it is waiting for one. Last, because it changes what the window
    // is on. `task-2305`.
    harness.state_mut().wait_for_a_project();
    c.works(&mut harness, "setup project");
    drop(harness);
    std::fs::remove_dir_all(&settings).ok();
}

/// The terminal tabs and the run configurations.
fn drive_the_terminal_and_the_runs(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let c = coverage;

    c.works(&mut harness, "terminal list --json");
    c.works(&mut harness, "terminal show");
    c.works(&mut harness, "terminal hide");
    c.works(&mut harness, "terminal toggle");
    c.works(&mut harness, "terminal height 400");
    c.refuses(&mut harness, "terminal select 9");
    c.refuses(&mut harness, "terminal close 9");
    c.refuses(&mut harness, "terminal rename build --tab 9");
    c.refuses(&mut harness, "terminal move 0 --tab 9");
    c.refuses(&mut harness, "terminal send hello --tab 9");
    c.refuses(&mut harness, "terminal read --tab 9");

    // **A detached tab rather than `terminal new`.** A real shell answers when it answers, which is
    // `new_detached_terminal_tab`'s own bargain and the terminal's screenshots' rule. `terminal new`
    // is driven once at the end, where nothing after it depends on what it printed.
    harness.state_mut().new_detached_terminal_tab(20, 60);
    steady(&mut harness);
    c.works(&mut harness, "terminal select 0");
    c.works(&mut harness, "terminal rename build");
    c.works(&mut harness, "terminal move 0");
    c.works(&mut harness, "terminal send hello");
    c.works(&mut harness, "terminal read");
    // Termoil's panes and themes (`task-2597`). A pane split from a detached tab is detached too.
    c.works(&mut harness, "terminal split --direction down");
    c.works(&mut harness, "terminal panes --json");
    c.works(&mut harness, "terminal send --pane 1 hello");
    c.works(&mut harness, "terminal read --pane 1");
    c.works(&mut harness, "terminal focus-pane 0");
    c.works(&mut harness, "terminal zoom-pane");
    c.works(&mut harness, "terminal zoom-pane");
    c.works(&mut harness, "terminal close-pane 1");
    c.refuses(&mut harness, "terminal close-pane 1");
    c.refuses(&mut harness, "terminal focus-pane 7");
    c.refuses(&mut harness, "terminal zoom-pane");
    c.refuses(&mut harness, "terminal split --direction sideways");
    c.refuses(&mut harness, "terminal panes --tab 9");
    c.works(&mut harness, "terminal theme Dracula");
    c.works(&mut harness, "terminal theme");
    c.works(&mut harness, "terminal theme window");
    c.refuses(&mut harness, "terminal theme not a theme");
    c.works(&mut harness, "terminal themes solarized");
    c.works(&mut harness, "terminal keys --json");
    c.works(&mut harness, "terminal shader neon");
    c.works(&mut harness, "terminal shader");
    c.works(&mut harness, "terminal shader none");
    c.refuses(&mut harness, "terminal shader not a shader");
    c.works(&mut harness, "terminal shaders --json");
    c.works(&mut harness, "terminal cursor-effect sonar");
    c.works(&mut harness, "terminal cursor-effect");
    c.works(&mut harness, "terminal cursor-effect none");
    c.refuses(&mut harness, "terminal cursor-effect not an effect");
    c.works(&mut harness, "terminal cursor-effects --json");
    c.works(&mut harness, "terminal close 0");
    c.works(&mut harness, "terminal new");

    c.works(&mut harness, "run list --json");
    // Before one has been added, so there is genuinely nothing to start or read.
    c.refuses(&mut harness, "run output --tail 5");
    c.refuses(&mut harness, "run start");
    c.works(&mut harness, "run add echoing cmd /c echo hello");
    c.refuses(&mut harness, "run add echoing cmd /c echo hello");
    c.works(&mut harness, "run set echoing --set-env PORT=4000");
    c.works(
        &mut harness,
        "run set echoing --set-env DEBUG=1 --unset-env PORT --command \"cmd /c echo hello\"",
    );
    c.refuses(&mut harness, "run set no-such-run --set-env A=1");
    c.refuses(&mut harness, "run set echoing --set-env NOEQUALS");
    c.works(&mut harness, "run select echoing");
    c.refuses(&mut harness, "run select no-such-run");
    c.works(&mut harness, "run status --json");
    c.works(&mut harness, "run start echoing");
    for _ in 0..40 {
        harness.step();
    }
    c.works(&mut harness, "run output --tail 5");
    c.works(&mut harness, "run stop");
    c.works(&mut harness, "run rerun");
    for _ in 0..40 {
        harness.step();
    }
    c.refuses(&mut harness, "run rerun no-such-run");
    c.refuses(&mut harness, "run stop no-such-run");
    c.refuses(&mut harness, "run remove no-such-run");
    c.works(&mut harness, "run remove echoing");
}

/// The canvas, its six kinds of node, and the commands that reach into one.
fn drive_the_canvas(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let c = coverage;

    c.works(&mut harness, "realm show");
    c.works(&mut harness, "realm view --json");
    c.works(&mut harness, "realm nodes");
    c.works(&mut harness, "realm here");
    c.works(&mut harness, "realm list");
    c.works(&mut harness, "realm info");
    c.works(&mut harness, "realm manage");
    c.works(&mut harness, "realm camera --fit");
    c.works(&mut harness, "realm new Rendering");
    c.works(&mut harness, "realm open Rendering");
    c.refuses(&mut harness, "realm open Nosuchrealm");
    c.works(&mut harness, "realm rename Rendering Second");
    c.works(&mut harness, "realm duplicate Second");
    // `task-2293`: the bar's folder list, and closing a tab without deleting its file.
    c.works(&mut harness, "realm files --show");
    c.works(&mut harness, "realm files --hide");
    c.works(&mut harness, "realm close Second");
    c.works(&mut harness, "realm delete Second");
    c.refuses(&mut harness, "realm delete Nosuchrealm");
    // A window with no space.conf has nothing to import, and says so rather than making something up.
    c.refuses(&mut harness, "realm import");
    c.sets_up(&mut harness, "realm open main");

    // **Detached nodes for the three that would start something.** A terminal node runs a real shell
    // and a browser node wants a web view; `new_detached_realm_node` is `task-1904`'s own answer, and
    // it is what `tests/canvas_realm.rs` builds every one of its nodes with.
    let terminal = harness.state_mut().new_detached_realm_node(
        unluminous_app::services::realm::Kind::Terminal,
        egui::pos2(40.0, 40.0),
    );
    let browser = harness.state_mut().new_detached_realm_node(
        unluminous_app::services::realm::Kind::Browser,
        egui::pos2(400.0, 40.0),
    );
    let tree = harness.state_mut().new_detached_realm_node(
        unluminous_app::services::realm::Kind::Folder,
        egui::pos2(40.0, 300.0),
    );
    steady(&mut harness);
    let editor = did(&mut harness, "realm add editor --path src/main.rs")["node"]
        .as_u64()
        .expect("the node the command made");
    let chat = did(&mut harness, "realm add chat")["node"].as_u64().expect("the chat node");
    let tasks = did(&mut harness, "realm add tasks")["node"].as_u64().expect("the tasks node");
    let shape = did(&mut harness, "realm add shape diamond --text Decide")["node"]
        .as_u64()
        .expect("the shape node");
    c.refuses(&mut harness, "realm add nonsense");

    for (line, refusal) in [
        (format!("realm move {terminal} --x 60"), "realm move 99 --x 60"),
        (format!("realm size {terminal} --width 500"), "realm size 99 --width 500"),
        (format!("realm title {terminal} named"), "realm title 99 named"),
        (format!("realm focus {terminal}"), "realm focus 99"),
        (format!("realm arrange {terminal} front"), "realm arrange 99 front"),
        (format!("realm font {terminal} --size 16"), "realm font 99 --size 16"),
        (format!("realm zoom {terminal} --bigger"), "realm zoom 99 --bigger"),
        (format!("realm send {terminal} hello"), "realm send 99 hello"),
        (format!("realm read {terminal}"), "realm read 99"),
        (format!("realm restart {terminal}"), "realm restart 99"),
        (format!("realm editor {editor} src/other.rs"), "realm editor 99 src/other.rs"),
        (format!("realm folder {tree} rows"), "realm folder 99 rows"),
        (format!("realm chat {chat} state"), "realm chat 99 state"),
        (format!("realm shape {shape} align left"), "realm shape 99 align left"),
        (
            format!("realm address {browser} https://example.com/"),
            "realm address 99 https://example.com/",
        ),
        (format!("realm browser {browser} url"), "realm browser 99 url"),
        (format!("realm here --node {terminal}"), "realm here --node 99"),
    ] {
        c.works(&mut harness, &line);
        c.refuses(&mut harness, refusal);
    }

    c.works(&mut harness, &format!("realm connect {terminal} {editor}"));
    c.refuses(&mut harness, "realm connect 99 98");
    let connections = did(&mut harness, "realm connections --json");
    let connection = connections["connections"][0]["connection"]
        .as_u64()
        .expect("the connection that was just made");
    c.works(&mut harness, &format!("realm disconnect {connection}"));
    c.refuses(&mut harness, "realm disconnect 99");
    c.works(&mut harness, &format!("realm remove {tasks}"));
    c.refuses(&mut harness, "realm remove 99");
    c.works(&mut harness, "realm hide");
    drive_the_realm_files(c);
}

/// The import of a `space.conf`, and the four kinds of node `task-2202` added, in a project of their own,
/// because the import writes realm files and the media have to be real files in the project.
fn drive_the_realm_files(c: &mut Coverage) {
    let folder = fixtures_root().join(format!("unluminous-cli-realm-{}", std::process::id()));
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(folder.join(".unluminous")).expect("make the project");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/realm/space.conf"),
        folder.join(".unluminous/space.conf"),
    )
    .expect("copy the space.conf fixture");
    let wav = unluminous_app::services::realm::player::a_silent_wav(2.0);
    std::fs::write(folder.join("one.wav"), wav).expect("write the sound");
    std::fs::write(folder.join("clip.mp4"), b"not really a video").expect("write the video");
    let mut picture = Vec::new();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([0x22, 0xB8, 0xE6, 255]))
        .write_to(&mut std::io::Cursor::new(&mut picture), image::ImageFormat::Png)
        .expect("encode the picture");
    std::fs::write(folder.join("cover.png"), picture).expect("write the picture");

    let mut harness = harness_in(&folder);
    c.works(&mut harness, "realm show");
    c.works(&mut harness, "realm import");
    // A second import writes nothing: every file is already there, and it never overwrites one.
    let again = did(&mut harness, "realm import");
    assert_eq!(again["written"].as_array().map(Vec::len), Some(0), "{again}");
    c.sets_up(&mut harness, "realm open main");

    let image = did(&mut harness, "realm add image cover.png")["node"].as_u64().expect("the image");
    did(&mut harness, "realm add video clip.mp4");
    let sound = did(&mut harness, "realm add audio one.wav")["node"].as_u64().expect("the sound");
    let note = did(&mut harness, "realm add note Plan")["node"].as_u64().expect("the note");
    c.refuses(&mut harness, "realm add image ../outside.png");
    steady(&mut harness);

    c.works(&mut harness, &format!("realm note view {note} preview"));
    c.refuses(&mut harness, &format!("realm note view {image} preview"));
    for (line, refusal) in [
        (format!("realm play {sound}"), format!("realm play {image}")),
        (format!("realm seek {sound} 1.5"), format!("realm seek {image} 1.5")),
        (format!("realm volume {sound} 0.5"), format!("realm volume {sound} 3")),
        (format!("realm pause {sound}"), "realm pause 99".to_owned()),
    ] {
        c.works(&mut harness, &line);
        c.refuses(&mut harness, &refusal);
    }
    c.works(&mut harness, "realm hide");
    drop(harness);
    std::fs::remove_dir_all(&folder).ok();
}

/// The debugger, against a session with no adapter behind it.
///
/// Fifteen of the nineteen `debug` commands answer "nothing is being debugged" until something is, so
/// the walk drives them against [`paused_harness`] -- a session fed the DAP messages a real adapter
/// would have sent, stopped at line 4 of a real file with three locals in scope. It is
/// `tests/debugging.rs`'s own fixture, which is why `task-1922` moved it into `common`.
fn drive_a_paused_debugger(coverage: &mut Coverage) {
    let mut fresh = harness_in(&dispatch_folder());
    let c = coverage;

    // The refusals first, in a window where nothing is being debugged, because that is what most of
    // them refuse for.
    c.works(&mut fresh, "debug adapters --json");
    c.works(&mut fresh, "debug status --json");
    c.refuses(&mut fresh, "debug output --tail 5");
    c.refuses(&mut fresh, "debug frames --json");
    c.refuses(&mut fresh, "debug variables --json");
    c.refuses(&mut fresh, "debug evaluate items");
    c.refuses(&mut fresh, "debug hover --line 3 --column 9");
    c.refuses(&mut fresh, "debug set-value Locals/count 7");
    c.refuses(&mut fresh, "debug set-expression self.count 7");
    c.refuses(&mut fresh, "debug watch add attempts");
    c.refuses(&mut fresh, "debug stop");
    c.refuses(&mut fresh, "debug continue");
    c.refuses(&mut fresh, "debug step-over");
    c.refuses(&mut fresh, "debug step-into");
    c.refuses(&mut fresh, "debug step-out");
    c.refuses(&mut fresh, "debug run-to src/main.rs 3");
    c.refuses(&mut fresh, "debug start");
    c.works(&mut fresh, "debug breakpoint add src/main.rs 3");
    c.works(&mut fresh, "debug breakpoint list --json");
    c.works(&mut fresh, "debug breakpoint disable src/main.rs 3");
    c.works(&mut fresh, "debug breakpoint enable src/main.rs 3");
    c.works(&mut fresh, "debug breakpoint remove src/main.rs 3");
    c.works(&mut fresh, "debug breakpoint clear");
    c.refuses(&mut fresh, "debug breakpoint nonsense");

    let mut harness = paused_harness("dispatch-coverage");
    c.works(&mut harness, "debug output --tail 5");
    c.works(&mut harness, "debug frames --json");
    c.works(&mut harness, "debug variables --json");
    c.works(&mut harness, "debug watch add attempts");
    c.works(&mut harness, "debug watch list --json");
    c.works(&mut harness, "debug watch remove attempts");
    c.refuses(&mut harness, "debug watch nonsense");
    c.works(&mut harness, "debug evaluate attempts");
    c.works(&mut harness, "debug hover --line 4 --column 9");
    c.works(&mut harness, "debug set-value Locals/attempts 7");
    c.works(&mut harness, "debug set-expression attempts 9");
    // **Each of these five resumes the program**, so the session is running again the moment it
    // answers and the next one is correctly refused. `stop_the_session_again` is the adapter saying
    // it has stopped once more, which is what a real one sends after a step.
    let stopped_at = debug_folder("dispatch-coverage").join("main.rs");
    for line in ["debug step-over", "debug step-into", "debug step-out", "debug continue"] {
        c.works(&mut harness, line);
        stop_the_session_again(&mut harness, &stopped_at, 4, "step");
    }
    c.works(&mut harness, "debug run-to main.rs 5");
    stop_the_session_again(&mut harness, &stopped_at, 5, "breakpoint");
    c.works(&mut harness, "debug start");
    c.works(&mut harness, "debug stop");
}

/// The git commands, against a real repository built in a temporary folder.
fn drive_a_repository(coverage: &mut Coverage) {
    let mut nothing = harness_in(&dispatch_folder());
    let c = coverage;
    // A folder that is not a repository refuses four of the five, which is the state most people
    // meet first.
    c.refuses(&mut nothing, "git status --json");
    c.refuses(&mut nothing, "git branches --json");
    c.refuses(&mut nothing, "git switch main");

    let mut harness = git_harness("dispatch-coverage");
    settle(&mut harness, "the repository", |app| {
        app.git.as_ref().is_some_and(|git| !git.is_busy())
    });
    c.works(&mut harness, "git status --json");
    c.works(&mut harness, "git actions --json");
    c.works(&mut harness, "git branches --json");
    c.works(&mut harness, "git action annotate");
    c.refuses(&mut harness, "git action no-such-action");
    let current = did(&mut harness, "git branches --json")["current"]
        .as_str()
        .expect("the branch it is on")
        .to_owned();
    c.works(&mut harness, &format!("git switch {current}"));
    c.refuses(&mut harness, "git switch no-such-branch");
}

/// `plugins tab`, which needs a plugin that contributes one.
///
/// **From a manifest written for this walk**, because no plugin that ships contributes a tab -- the
/// reason `a_contributed_tab_opens_in_the_editing_area_beside_the_file_tabs` already gives. Unluminous's
/// tab machinery is part of the plugin contract, so it is driven through a manifest that asks for one
/// rather than left undriven until some plugin happens to want a tab again.
fn drive_a_contributed_tab(coverage: &mut Coverage) {
    let folder = copy_out_of_the_repository(&dispatch_folder(), "unluminous-dispatch-plugin-tab");
    let settings = folder.join(".unluminous").join("test-settings");
    let plugin = settings.join("plugins").join("agent-tasks");
    std::fs::create_dir_all(&plugin).expect("a plugin folder");
    std::fs::write(
        plugin.join("plugin.conf"),
        "plugin.id = agent-tasks\nplugin.name = Agent-Tasks\nplugin.kind = ui\n\
         ui.provider = agent-tasks\ntab.id = board\ntab.label = Agent-Tasks\n",
    )
    .expect("a manifest that contributes a tab");
    let mut harness = harness_in(&folder);
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    steady(&mut harness);
    coverage.works(&mut harness, "plugins tab agent-tasks/board --open");
    coverage.works(&mut harness, "plugins tab agent-tasks/board --close");
    std::fs::remove_dir_all(&folder).ok();
}

/// Opening another project, which takes the window away from the one it was on.
///
/// Last, and in a window of its own, for that reason.
/// A notebook with a Markdown cell and two code cells, one of which has saved outputs, written once.
fn notebook_folder() -> std::path::PathBuf {
    fixture(
        "unluminous-dispatch-notebook",
        &[
            (
                "cells.ipynb",
                r##"{
 "cells": [
  {"cell_type": "markdown", "id": "aa000001", "metadata": {}, "source": ["# Title"]},
  {"cell_type": "code", "execution_count": 1, "id": "aa000002", "metadata": {}, "outputs": [{"name": "stdout", "output_type": "stream", "text": ["2\n"]}], "source": ["print(1 + 1)"]},
  {"cell_type": "code", "execution_count": null, "id": "aa000003", "metadata": {}, "outputs": [], "source": ["x = 3\n", "x"]},
  {"cell_type": "code", "execution_count": 2, "id": "aa000004", "metadata": {}, "outputs": [{"data": {"text/html": ["<table><thead><tr><th></th><th>a</th><th>b</th></tr></thead><tbody><tr><th>0</th><td>2</td><td>x</td></tr><tr><th>1</th><td>1</td><td>y</td></tr></tbody></table>"], "text/plain": ["   a  b\n0  2  x\n1  1  y"]}, "metadata": {}, "output_type": "display_data"}], "source": ["frame"]},
  {"cell_type": "code", "execution_count": 3, "id": "aa000005", "metadata": {}, "outputs": [{"ename": "ZeroDivisionError", "evalue": "division by zero", "output_type": "error", "traceback": ["Traceback (most recent call last)", "ZeroDivisionError: division by zero"]}], "source": ["1/0"]}
 ],
 "metadata": {"kernelspec": {"display_name": "Python 3", "language": "python", "name": "python3"}},
 "nbformat": 4,
 "nbformat_minor": 5
}
"##,
            ),
            ("script.py", "# %%\nx = 1\n\n# %%\nprint(x)\n"),
            ("readme.md", "# Readme\n"),
        ],
    )
}

/// The `notebook` area: what a notebook holds, its cells as a whole, and the files it is made from and
/// written to. Running is driven on the Markdown cell only, which runs nothing and so starts no kernel.
fn drive_a_notebook(coverage: &mut Coverage) {
    let folder = notebook_folder();
    let mut harness = harness_in(&folder);
    let c = coverage;
    // Every verb that needs a notebook showing refuses while a Markdown file is.
    c.works(&mut harness, "tab open readme.md");
    for verb in [
        "status",
        "cell",
        "run",
        "add",
        "source x",
        "edit delete",
        "select 1",
        "kernel",
        "variables",
        "input yes",
        "export html",
        "view line-numbers",
        "output traceback --cell 1",
        "outline",
        "complete",
    ] {
        c.refuses(&mut harness, &format!("notebook {verb}"));
    }
    c.works(&mut harness, "tab open cells.ipynb");
    c.works(&mut harness, "notebook status");
    c.works(&mut harness, "notebook cell 2");
    c.refuses(&mut harness, "notebook cell 9");
    c.works(&mut harness, "notebook select 1");
    c.works(&mut harness, "notebook run 1");
    c.works(&mut harness, "notebook add --at 4 y = 1");
    c.works(&mut harness, "notebook source --cell 4 y = 2");
    c.works(&mut harness, "notebook edit kind --cell 4 --kind markdown");
    c.works(&mut harness, "notebook edit delete --cell 4");
    c.works(&mut harness, "notebook kernel status");
    c.works(&mut harness, "notebook view collapse-section --cell 1");
    c.works(&mut harness, "notebook view collapse-section --cell 1");
    c.refuses(&mut harness, "notebook view sideways");
    c.works(&mut harness, "notebook output sort --cell 4 --column 1 --descending");
    c.refuses(&mut harness, "notebook output sort --cell 4 --column 9");
    c.works(&mut harness, "notebook output traceback --cell 5");
    c.refuses(&mut harness, "notebook output traceback --cell 2");
    c.works(&mut harness, "notebook outline");
    c.works(&mut harness, "notebook outline --go 1");
    c.refuses(&mut harness, "notebook outline --go 99");
    c.works(&mut harness, "notebook complete --cell 2 --line 1 --column 2");
    c.refuses(&mut harness, "notebook complete --cell 99");
    c.works(&mut harness, "notebook select --section next");
    c.refuses(&mut harness, "notebook select --section sideways");
    c.works(&mut harness, "notebook edit tags --cell 2 --tags slow,parameters");
    c.works(&mut harness, "notebook edit duplicate --cell 2");
    c.works(&mut harness, "notebook edit delete --cell 3");
    c.works(&mut harness, "notebook export py --to exported.py");
    c.works(&mut harness, "notebook export rs --to exported.rs");
    c.works(&mut harness, "notebook convert script.py");
    c.refuses(&mut harness, "notebook convert no-such-file.py");
    c.works(&mut harness, "notebook new fresh.ipynb");
    c.refuses(&mut harness, "notebook new fresh.ipynb");
    c.works(&mut harness, "notebook new rusty.ipynb --language rust");
    c.refuses(&mut harness, "notebook new other.ipynb --language cobol");
}

/// A transcription endpoint on loopback that answers every request with the same words, so the `voice`
/// commands are driven against the endpoint engine with no model, no network and no microphone. `task-2290`.
fn a_scripted_transcription_endpoint() -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port on loopback");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut read = Vec::new();
            let mut buffer = [0u8; 65536];
            while let Ok(n) = stream.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                read.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&read).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text[..end]
                        .lines()
                        .find_map(|line| {
                            line.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if read.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let body = r#"{"text":"what time is it"}"#;
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    format!("http://127.0.0.1:{port}/v1/audio/transcriptions")
}

/// `voice`, against a scripted endpoint. `task-2290`.
fn drive_the_voice(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    let clip = format!(
        "{}/../unluminous-voice/tests/audio/sable-what-time-is-it.wav",
        env!("CARGO_MANIFEST_DIR")
    );
    coverage.works(&mut harness, "voice status");
    coverage.works(&mut harness, "voice microphone");
    coverage.works(&mut harness, "settings set voice.engine endpoint");
    coverage.works(
        &mut harness,
        &format!("settings set voice.endpoint {}", a_scripted_transcription_endpoint()),
    );
    coverage.refuses(&mut harness, "voice transcribe no-such-recording.wav");
    coverage.works(&mut harness, &format!("voice transcribe \"{clip}\""));
    coverage.works(&mut harness, "voice listen on");
    coverage.works(&mut harness, &format!("voice hear \"{clip}\""));
    coverage.works(&mut harness, "voice listen off");
    coverage.works(&mut harness, "voice dictate on");
    coverage.works(&mut harness, "voice dictate off");
}

fn drive_the_project(coverage: &mut Coverage) {
    let mut harness = harness_in(&dispatch_folder());
    coverage.refuses(&mut harness, "project open no-such-folder-anywhere");
    let second = fixture("unluminous-dispatch-coverage-second", &[("second.md", "# Second\n")]);
    coverage.works(&mut harness, &format!("project open {}", second.display()));
    // A window of one project, which is what this harness is, has no tabs to change and says so.
    coverage.works(&mut harness, "project tabs");
    coverage.refuses(&mut harness, &format!("project tab-open {}", second.display()));
    coverage.refuses(&mut harness, "project tab-show 1");
    coverage.refuses(&mut harness, "project tab-close");
    drive_the_project_tabs(coverage, &second);
}

/// The `pair` commands, against a scripted board for the successes and a window with no board for the
/// refusals. `task-30`. These are held until the board answers, so they are driven through `did` and
/// `refused`, which wait for the reply the way a client does.
fn drive_the_pairing(_: &mut Coverage) {
    use common::board::*;
    use unluminous_app::services::pairing::Source;
    let board = ScriptedBoard::start("dispatch-coverage");
    standard_answers(&board, "running");
    board.answer("POST", "/pair/test", 200, serde_json::json!({ "results": [] }));
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        serde_json::json!({ "ok": true, "command": "tailscale serve", "output": "" }),
    );
    board.answer("GET", "/pair/devices", 200, serde_json::json!([a_device(3, "Jason's iPhone")]));
    board.answer("PATCH", "/pair/devices/3", 200, a_device(3, "Desk"));
    board.answer("DELETE", "/pair/devices/3", 204, serde_json::Value::Null);
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        serde_json::json!({ "device": a_device(3, "Jason's iPhone") }),
    );
    board.answer("POST", "/pair/offers/offer-1/reject", 204, serde_json::Value::Null);
    let mut harness = harness_in(&dispatch_folder());
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    harness.state_mut().pairing.hold_the_clock_at(Some(NOW_MS));
    for line in [
        "pair status",
        "pair network",
        "pair test",
        "pair tailscale-serve",
        "pair devices",
        "pair offer",
    ] {
        did(&mut harness, line);
    }
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        serde_json::json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    did(&mut harness, "pair wait --timeout 20000");
    for line in [
        "pair confirm",
        "pair rename 3 Desk",
        "pair revoke 3",
        "pair offer",
        "pair reject",
        "pair offer",
        "pair cancel",
    ] {
        did(&mut harness, line);
    }
    let mut empty = harness_in(&dispatch_folder());
    let nowhere = std::env::temp_dir()
        .join(format!("unluminous-dispatch-no-board-{}.conf", std::process::id()));
    empty.state_mut().pairing.use_source(Source { folder: None, file: Some(nowhere) });
    for line in [
        "pair status",
        "pair network",
        "pair test",
        "pair tailscale-serve",
        "pair devices",
        "pair offer",
        "pair wait",
        "pair confirm",
        "pair reject",
        "pair cancel",
        "pair rename 3 Desk",
        "pair revoke 3",
    ] {
        refused(&mut empty, line);
    }
}

/// The `board` commands and the `pair` commands of the setup dialog (`task-3325`), against a scripted board
/// with one account and Tailscale signed in. `tests/phone_setup.rs` and `tests/pairing.rs` test what each one
/// does; this is the walk's record that each one succeeds. A test window records `board start`, `board
/// firewall` and `board restart` and changes nothing on the computer.
fn drive_the_phone_setup(_: &mut Coverage) {
    use common::board::*;
    use unluminous_app::services::board_setup::Outside;
    use unluminous_app::services::pairing::{Face, Source};
    let board = ScriptedBoard::start("dispatch-phone-setup");
    standard_answers(&board, "running");
    let alex = serde_json::json!({ "id": 1, "username": "alex", "displayName": "alex", "role": "owner",
        "disabled": false });
    board.answer("GET", "/health", 200, serde_json::json!({ "ok": true, "version": "0.42.0" }));
    board.answer("GET", "/auth/users", 200, serde_json::json!([alex.clone()]));
    board.answer("POST", "/auth/users", 200, alex);
    board.answer(
        "GET",
        "/auth/sessions",
        200,
        serde_json::json!([{ "id": "s1", "username": "alex", "label": "Browser", "kind": "web",
            "lastSeenAt": iso_after(-60) }]),
    );
    board.answer("DELETE", "/auth/sessions/s1", 204, serde_json::Value::Null);
    board.answer(
        "GET",
        "/pair/public-hosts",
        200,
        serde_json::json!({ "hosts": ["tasks.example.com"] }),
    );
    board.answer(
        "PUT",
        "/pair/public-hosts",
        200,
        serde_json::json!({ "hosts": ["tasks.example.com"] }),
    );
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        serde_json::json!({ "ok": true, "command": "tailscale serve", "output": "" }),
    );
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        serde_json::json!({ "device": a_device(3, "Alex's iPhone") }),
    );
    let mut harness = harness_in(&dispatch_folder());
    let state = harness.state_mut();
    state.pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    state.pairing.hold_the_clock_at(Some(NOW_MS));
    state.use_an_outside_check(std::sync::Arc::new(|address: &str| {
        Outside::Failed(format!("{address} is a made up name"))
    }));
    for line in [
        "board status",
        "board open --step network",
        "board account alex harbor-Notes-42",
        "board password alex harbor-Notes-43",
        "board add-account sam harbor-Notes-44",
        "board sessions",
        "board revoke s1",
        "board reachable on",
        "board firewall",
        "board away internet",
        "board address tasks.example.com",
        "board check",
        "board fix-tailscale",
        "board start",
        "board restart",
        "board pair",
    ] {
        did(&mut harness, line);
    }
    wait_until(&mut harness, "the offer and the network", |app| {
        app.pairing.offer.is_some() && app.pairing.network.is_some()
    });
    for line in [
        "pair details",
        "pair guide",
        "pair guide-step fix-tailscale",
        "pair copy-command",
        "pair open --card tailscale",
    ] {
        did(&mut harness, line);
    }
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        serde_json::json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    harness.state_mut().pairing.hold_the_clock_at(Some(NOW_MS + 2_000));
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    did(&mut harness, "pair confirm");
    wait_until(&mut harness, "the confirmed face", |app| app.pairing.face() == Face::Confirmed);
    board.answer("POST", "/pair/offers", 200, an_offer("offer-2", 300));
    board.answer(
        "GET",
        "/pair/offers/offer-2",
        200,
        serde_json::json!({ "state": "waiting", "expiresAt": iso_after(300) }),
    );
    did(&mut harness, "pair another");
}

/// The `search` verbs, which `every_search_verb_answers_from_the_window` drives, for the walk's record.
fn drive_the_search(_: &mut Coverage) {
    every_search_verb_answers_from_the_window();
}

/// The `update` verbs, which the five tests about checking, installing and skipping drive, for the walk's record.
fn drive_the_updates(_: &mut Coverage) {
    update_check_does_not_block_the_frame_it_arrives_on();
    update_check_answers_with_what_the_releases_page_said();
    update_versions_lists_both_channels_and_the_menu_shows_them();
    installing_the_latest_when_it_is_already_running_says_so_and_clears_the_status_bar();
    a_newer_version_is_offered_and_dont_ask_again_declines_that_version();
}

/// The project tab commands in a window of project tabs, which is a `ProjectWindow` rather than the
/// `UnluminousApp` every other drive here is made against. `tests/project_tabs.rs` is where they are tested;
/// this is the walk's record that they were driven. `task-2322`.
fn drive_the_project_tabs(coverage: &mut Coverage, second: &std::path::Path) {
    let first = dispatch_folder();
    let mut harness =
        builder().with_size(egui::vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
            let mut app = UnluminousApp::new(first);
            app.prepare(&cc.egui_ctx);
            app.draw_deterministically();
            unluminous_app::app::project_tabs::ProjectWindow::new(app)
        });
    let _ = harness.try_run();
    let ctx = harness.ctx.clone();
    let mut drive = |line: String, want: bool| {
        let reply = harness.state_mut().run_command_line(&line, &ctx).expect("answered at once");
        note_a_drive(&reply.command, reply.ok);
        if reply.ok != want {
            coverage.faults.push(format!("`{line}` answered {} when {want} was wanted", reply.ok));
        }
    };
    drive(format!("project tab-open {}", second.display()), true);
    drive("project tab-open no-such-folder-anywhere".to_owned(), false);
    drive("project tab-show 0".to_owned(), true);
    drive("project tab-show 9".to_owned(), false);
    drive("project tab-close 1".to_owned(), true);
    drive("project tab-close".to_owned(), false);
}

// =================================================================================================
// The socket, and the Model Context Protocol server, driven end to end.
//
// `task-1922` §5.4. Every other test in this file calls `run_command_line` or `run_cli_for_test`
// directly, which is the whole command line path **apart from the socket** -- and the socket is
// where the token, the queue, the deadline and the frame that answers live. These two are the only
// tests anywhere that run the real `unluminous-cli` program against a real window, so each is kept
// small and made to fail for one reason.

/// Where the built `unluminous-cli` is, beside the test binary that is running.
///
/// **Not `CARGO_BIN_EXE_unluminous-cli`**, which cargo sets only for the tests of the package that
/// declares the binary -- `unluminous-cli`'s own -- and this is `unluminous-app`'s. The test binary
/// is at `target/<profile>/deps/<name>-<hash>.exe`, so the program is two folders up, which is the
/// same place `cargo build` puts it in whichever profile this run is using.
///
/// It is **built on demand** when it is not there, because `cargo test -p unluminous-app` has no
/// reason to build another package's binary and a test that quietly verified nothing on a fresh
/// checkout would be worse than one that waits. `cargo test` holds the build lock only while it is
/// building, so a build started from inside a test that is already running does not deadlock
/// against it.
fn the_command_line_program() -> Option<std::path::PathBuf> {
    static BUILT: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let name = format!("unluminous-cli{}", std::env::consts::EXE_SUFFIX);
            let beside = std::env::current_exe()
                .ok()?
                .parent()?
                .parent()
                .map(|profile| profile.join(&name))?;
            if beside.exists() {
                return Some(beside);
            }
            let manifest =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
            let built = std::process::Command::new(
                std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
            )
            .args(["build", "-p", "unluminous-cli", "--manifest-path"])
            .arg(&manifest)
            .status();
            match built {
                Ok(status) if status.success() && beside.exists() => Some(beside),
                _ => None,
            }
        })
        .clone()
}

/// A window with its command channel open, and the folder its instance file was written into.
///
/// `UnluminousApp::open_control_channel` says it is called from `main.rs` and nowhere else, because
/// a test must not open a port, write an instance file into the person's settings folder, or leave
/// a listener behind. Two of those three are answered here: `UNLUMINOUS_INSTANCES` moves the
/// instance file into a folder of this test's own, which `unluminous_cli::instances::folder` reads
/// and the child process is given as well, and `Server`'s own `Drop` takes the file away again. The
/// third stands -- the listener goes with the process, as it does in the released binary -- and it
/// is a loopback port on an address the operating system chose, which is what `bind` guarantees.
/// Held for the length of each of the two tests below, so only one of them has a channel open.
///
/// **Two windows in one process cannot both advertise.** An instance file is named after the process
/// id, and both of these windows are this one test binary, so the second to start would write over
/// the first's file and the first to finish would take it away. `UNLUMINOUS_INSTANCES` is a process
/// wide variable as well, and each of these tests points it somewhere of its own. So they take it in
/// turns, which costs a few seconds and is the only thing that makes either of them honest when
/// `cargo test` runs them on two threads.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn a_window_on_a_port(name: &str) -> (Harness<'static, UnluminousApp>, std::path::PathBuf) {
    let instances = fixtures_root().join(format!("unluminous-instances/{name}"));
    std::fs::remove_dir_all(&instances).ok();
    std::fs::create_dir_all(&instances).expect("a folder for the instance file");
    // Read by `instances::folder` in this process when the channel opens, and handed to the child
    // below so both halves look in the same place. Safe in this edition, and set to the same value
    // by every test here, so two running at once cannot disagree about it.
    std::env::set_var("UNLUMINOUS_INSTANCES", &instances);

    let folder = fixture(
        &format!("unluminous-socket/{name}"),
        &[("readme.md", "# Readme\n"), ("notes.txt", "notes\n")],
    );
    let mut harness = harness_in(&folder);
    let ctx = harness.ctx.clone();
    harness.state_mut().open_control_channel(&ctx);
    steady(&mut harness);
    // Asked the way anything else would ask: `mcp status` reports what is really happening rather
    // than what the settings say, and whether there is a command channel at all is one of its
    // fields.
    assert_eq!(
        did(&mut harness, "mcp status --json")["controlChannel"],
        serde_json::json!(true),
        "the window should be listening; it is what the rest of this test drives"
    );
    (harness, instances)
}

/// Draw frames until `finished` answers, so the window can pick a request up and answer it.
///
/// A request reaches the window only at the top of a frame -- `pump_control` is called from
/// `UnluminousApp::ui` -- so a test that spawned a program and then waited for it would wait for
/// ever. The wait is bounded so a fault is a failure rather than a run that never ends.
fn step_until(
    harness: &mut Harness<'static, UnluminousApp>,
    what: &str,
    mut finished: impl FnMut() -> bool,
) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < until {
        if finished() {
            return;
        }
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{what} did not happen within thirty seconds");
}

/// The real `unluminous-cli`, over the real socket, answered by a real window.
///
/// `status --section keyboard` because it is the one answer that is about the window rather than
/// about a document: `holder`, `textBox`, `node` and `pane` are four different questions and a
/// window with nothing set up still answers all four. What is checked is the reply's shape, not its
/// wording.
#[test]
fn the_command_line_program_drives_a_real_window_over_the_socket() {
    // Declared first, so it is released last -- after the harness, and so after the `Server`
    // inside it has taken its instance file away again.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let Some(program) = the_command_line_program() else {
        panic!("unluminous-cli could not be found beside the test binary and could not be built");
    };
    let (mut harness, instances) = a_window_on_a_port("status");
    let pid = std::process::id().to_string();

    let mut child = std::process::Command::new(&program)
        .args(["--instance", &pid, "status", "--section", "keyboard", "--json"])
        .env("UNLUMINOUS_INSTANCES", &instances)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("start unluminous-cli");

    // The child blocks on the window's answer and the window only answers on a frame, so the frames
    // are drawn here while it waits.
    step_until(&mut harness, "unluminous-cli answering", || {
        matches!(child.try_wait(), Ok(Some(_)))
    });
    let answer = child.wait_with_output().expect("read what unluminous-cli said");
    let said = String::from_utf8_lossy(&answer.stdout).to_string();
    assert!(
        answer.status.success(),
        "unluminous-cli failed: {said}{}",
        String::from_utf8_lossy(&answer.stderr)
    );

    let reply: serde_json::Value =
        serde_json::from_str(&said).unwrap_or_else(|problem| panic!("{problem}: {said}"));
    assert_eq!(reply["ok"], serde_json::json!(true), "{said}");
    assert_eq!(reply["command"], serde_json::json!("status"), "{said}");
    let keyboard = &reply["result"]["keyboard"];
    assert!(keyboard.is_object(), "the keyboard section is the whole of the answer: {said}");
    for field in ["holder", "textBox"] {
        assert!(!keyboard[field].is_null(), "the keyboard section has no {field}: {said}");
    }
    // The one section that was asked for and nothing else, which is the rule `status --section`
    // keeps and is the half a test calling `run_cli` directly already covers. Here it is proof the
    // whole answer travelled down the socket rather than being assembled by the client.
    assert!(reply["result"]["tabs"].is_null(), "only the section asked for comes back: {said}");

    std::fs::remove_dir_all(&instances).ok();
}

/// The Model Context Protocol server, spawned against the same window, listed and called.
///
/// `mcp serve` is the one command held back from the tools it generates, and it is also the one
/// nothing could test without a second process: the server reads its requests off standard input
/// and drives the window down the same socket `unluminous-cli` uses. So what is under test is the
/// whole of that path -- a `tools/list` answered out of the catalogue, then a `tools/call` that
/// becomes a request on the window's queue -- and the state change is read back through the window
/// rather than believed from the reply.
#[test]
fn the_mcp_server_lists_its_tools_and_calls_one_against_a_real_window() {
    // Declared first, so it is released last -- after the harness, and so after the `Server`
    // inside it has taken its instance file away again.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let Some(program) = the_command_line_program() else {
        panic!("unluminous-cli could not be found beside the test binary and could not be built");
    };
    let (mut harness, instances) = a_window_on_a_port("mcp");
    let pid = std::process::id().to_string();

    let mut child = std::process::Command::new(&program)
        .args(["mcp", "serve", "--instance", &pid])
        .env("UNLUMINOUS_INSTANCES", &instances)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("start the MCP server");

    // Read on a thread of its own, because the window has to go on drawing while the server thinks.
    let stdout = child.stdout.take().expect("the server's standard output");
    let (lines, from_the_server) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                return;
            }
        }
    });

    let mut ask = |request: serde_json::Value| {
        use std::io::Write;
        let standard_input = child.stdin.as_mut().expect("the server's standard input");
        writeln!(standard_input, "{request}").expect("write a request");
        standard_input.flush().expect("flush the request");
    };

    ask(serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
    ask(serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "unluminous_tab",
            "arguments": { "command": "open", "arguments": { "path": "notes.txt" } }
        }
    }));

    let mut answers: Vec<serde_json::Value> = Vec::new();
    step_until(&mut harness, "the MCP server answering both requests", || {
        while let Ok(line) = from_the_server.try_recv() {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
                answers.push(value);
            }
        }
        answers.len() >= 2
    });
    child.kill().ok();
    child.wait().ok();

    let listed = answers.iter().find(|answer| answer["id"] == 1).expect("an answer to tools/list");
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .expect("the tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"unluminous_tab"), "no tool for the tab area: {names:?}");

    let called = answers.iter().find(|answer| answer["id"] == 2).expect("an answer to tools/call");
    assert_eq!(called["result"]["isError"], serde_json::json!(false), "{called}");

    // **Read back through the window**, which is the half a reply cannot stand in for: a tool that
    // says it opened a file and a window with that file open are two different claims.
    steady(&mut harness);
    let open: Vec<String> = harness
        .state()
        .files
        .paths()
        .iter()
        .filter_map(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
        .collect();
    assert!(open.contains(&"notes.txt".to_owned()), "the tool call opened nothing: {open:?}");

    std::fs::remove_dir_all(&instances).ok();
}

// -------------------------------------------------------------------------------------- task-1984
//
// `update check` is answered on a thread, against a server a test can stand up.

/// `update check` does not stop the window drawing, and it reads its own `--timeout`.
///
/// **`task-1984` L1.** It used to call the blocking `update::ask` inside `run_cli`, which runs at the
/// top of a frame — so one command stopped the window drawing for up to ten seconds against an
/// endpoint that is slow or unreachable, which is the one thing `unluminous_git::Worker`'s comment
/// says never to do: it looks exactly like a crash, and the control channel is read at the top of a
/// frame too, so `unluminous-cli status` stopped answering as well. `Check::start` in the same file
/// was already doing it the right way for the About box.
///
/// **Measured rather than asserted about the shape**: the first half points the check at a server
/// that accepts the connection and never answers, and insists the command comes back in under a
/// second. On the code as it was that call took the whole timeout.
///
/// `UNLUMINOUS_RELEASES` is what makes this possible at all — a scripted endpoint on loopback,
/// which is the seam `UNLUMINOUS_HOME` and `UNLUMINOUS_INSTANCES` already are.
#[test]
fn update_check_does_not_block_the_frame_it_arrives_on() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());

    // A releases endpoint that accepts and says nothing, which is what a slow GitHub looks like.
    let silent = ReleasesPage::silent();
    let _address = ReleasesAddress::both(silent.port);

    let mut harness = harness("# a file\n");
    let ctx = harness.ctx.clone();
    let began = std::time::Instant::now();
    let answered = harness.state_mut().run_command_line("update check --timeout 20000", &ctx);
    let took = began.elapsed();

    assert!(
        answered.is_none(),
        "the answer belongs to a later frame, as every slow command's does"
    );
    // The silent page never answers, so a command that waited for the check would take the whole
    // 20 second timeout. The limit is well short of that and well above what a frame costs on a loaded
    // machine: `task-3238` saw the 500 ms this used to allow `status` missed under load while the
    // frames were still answering, because a debug window beside 24 busy threads draws slowly.
    assert!(
        took < std::time::Duration::from_secs(10),
        "the command came back in {took:?}; on the code as it was it held the frame for the whole \
         timeout, which is what makes a window look like it has crashed"
    );
    // And the window really is still drawing while the check is in flight: `status` is answered on a
    // frame, and the check is still waiting on the silent page when it is. A frame blocked on the
    // check could only answer once the check had ended.
    for _ in 0..4 {
        pump(&mut harness);
    }
    let began = std::time::Instant::now();
    let status = did(&mut harness, "status");
    let answered_in = began.elapsed();
    assert!(status.get("window").is_some(), "and answered with a window: {status}");
    assert_eq!(
        harness.state().update_line().as_deref(),
        Some("Checking..."),
        "the control channel is read at the top of a frame too, so a blocked frame stops `status` \
         answering until the check ends -- and it answered in {answered_in:?} with the check still asking"
    );
}

/// A scripted releases page on loopback that answers every connection until it is dropped.
///
/// `task-2353`. A check asks the releases address and, beside it, both channels' version lists at the
/// same address (`fetch_the_version_lists`), so a server that answered one connection and closed left
/// whichever request came second refused. Which one that was depended on timing, and on a busy machine
/// it was the check: `Could not check: 127.0.0.1:51083: io: Connection refused`.
///
/// `task-3238`. Nothing here waits without a deadline: the listener is polled, a connection that sends
/// nothing is given up on after [`ReleasesPage::READ_FOR`], and dropping the page stops the thread
/// within a poll. The silent page keeps the connections it took open until it is dropped.
struct ReleasesPage {
    port: u16,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ReleasesPage {
    /// How long a connection is given to send its request before the page gives up on it.
    const READ_FOR: std::time::Duration = std::time::Duration::from_secs(5);

    /// A page that answers every request with `body`.
    fn answering(body: &'static str) -> Self {
        Self::on(Self::free_port(), move |_| Some(body.to_owned()))
    }

    /// A page that takes every connection and says nothing, which is what a slow GitHub looks like.
    fn silent() -> Self {
        Self::on(Self::free_port(), |_| None)
    }

    /// A port nothing is listening on yet, for a page whose answers name its own address.
    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        listener.local_addr().expect("the address").port()
    }

    /// A page on `port` that answers each request with what `answer` says for the request's text, or
    /// holds the connection open when it says nothing.
    fn on(port: u16, answer: impl Fn(&str) -> Option<String> + Send + 'static) -> Self {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the page's port");
        listener.set_nonblocking(true).expect("a listener that does not wait");
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut held = Vec::new();
            while !stopping.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Self::READ_FOR));
                        let mut buffer = [0u8; 4096];
                        let read = stream.read(&mut buffer).unwrap_or(0);
                        let asked = String::from_utf8_lossy(&buffer[..read]).to_string();
                        let Some(body) = answer(&asked) else {
                            held.push(stream);
                            continue;
                        };
                        let _ = stream.write_all(
                            format!(
                                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                                body.len()
                            )
                            .as_bytes(),
                        );
                    }
                    Err(problem) if problem.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self { port, stop, thread: Some(thread) }
    }
}

impl Drop for ReleasesPage {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Where the window's update checks ask, for the length of one test, and nowhere once it ends.
///
/// `task-3238`. The update tests set `UNLUMINOUS_RELEASES`, `UNLUMINOUS_RELEASES_STABLE` and
/// `UNLUMINOUS_RELEASES_NIGHTLY`, which are process wide, and took them away again on the last line. A
/// test that failed never reached that line, so the next update test asked a page that had gone. The
/// channel variables win over `UNLUMINOUS_RELEASES`, so a channel address left behind sent the next
/// check to a closed port: `update_check_answers_with_what_the_releases_page_said` failed, and
/// `update_check_does_not_block_the_frame_it_arrives_on` waited for ever for a connection that went
/// elsewhere, holding `ONE_AT_A_TIME`. Each guard sets all three, and dropping it removes all three,
/// on a panic too.
struct ReleasesAddress;

impl ReleasesAddress {
    const NAMES: [&'static str; 3] =
        ["UNLUMINOUS_RELEASES", "UNLUMINOUS_RELEASES_STABLE", "UNLUMINOUS_RELEASES_NIGHTLY"];

    /// Both channels ask the page on `port`, at one address.
    fn both(port: u16) -> Self {
        Self::clear();
        std::env::set_var(
            "UNLUMINOUS_RELEASES",
            format!("http://127.0.0.1:{port}/releases/latest"),
        );
        Self
    }

    /// Each channel asks the page on `port` for its own manifest.
    fn per_channel(port: u16) -> Self {
        Self::clear();
        for channel in ["stable", "nightly"] {
            std::env::set_var(
                format!("UNLUMINOUS_RELEASES_{}", channel.to_ascii_uppercase()),
                format!("http://127.0.0.1:{port}/releases/{channel}.json"),
            );
        }
        Self
    }

    fn clear() {
        for name in Self::NAMES {
            std::env::remove_var(name);
        }
    }
}

impl Drop for ReleasesAddress {
    fn drop(&mut self) {
        Self::clear();
    }
}

/// And the answer, when the releases page does answer, is the one it gave.
#[test]
fn update_check_answers_with_what_the_releases_page_said() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());

    let page = ReleasesPage::answering(
        r#"{"tag_name":"v99.0.0","html_url":"https://example.invalid/99","body":"newer"}"#,
    );
    let _address = ReleasesAddress::both(page.port);

    let mut harness = harness("# a file\n");
    let ctx = harness.ctx.clone();
    assert!(harness.state_mut().run_command_line("update check --timeout 20000", &ctx).is_none());

    // The answer is kept on the window, so the About box after this shows what the check found —
    // one place a check's answer lives, which is `run_cli`'s rule.
    settle(&mut harness, "the releases page to answer", |app| {
        app.update_line().is_some_and(|line| line != "Checking...")
    });
    assert_eq!(
        harness.state().update_line().as_deref(),
        Some("99.0.0 is available"),
        "the scripted releases page named 99.0.0"
    );
}

/// A scripted unluminous.com serving both channels' manifests by path, until it is dropped.
fn two_channels() -> ReleasesPage {
    channels_listing(&["90.1.0", "90.0.0"], &["91.2.0", "91.1.0", "90.1.0"])
}

/// The same, with the versions each channel lists, newest first.
///
/// `task-3238`. This used to answer exactly two connections and then end, and the test joined it. A
/// window that asked a third time, which a retried list or another test's window asking the address
/// this one had set does, was refused; one that asked only once left the join waiting for ever, with
/// `ONE_AT_A_TIME` held, so every update test after it waited too. It serves until it is dropped now.
fn channels_listing(stable: &[&str], nightly: &[&str]) -> ReleasesPage {
    let port = ReleasesPage::free_port();
    let manifest = |channel: &str, versions: &[&str]| {
        let entry = |version: &str| {
            serde_json::json!({
                "version": version,
                "notes": format!("{channel} {version}"),
                "installer": format!("http://127.0.0.1:{port}/downloads/UnluminousSetup-{version}-x64.exe"),
                "installerBytes": 12,
                "installerSha256": "a".repeat(64),
                "macos": format!("http://127.0.0.1:{port}/downloads/Unluminous-{version}-macos.zip"),
                "macosBytes": 12,
                "macosSha256": "b".repeat(64),
            })
        };
        let mut top = entry(versions[0]);
        top["channel"] = serde_json::json!(channel);
        top["versions"] = versions.iter().map(|version| entry(version)).collect();
        top.to_string()
    };
    let stable = manifest("stable", stable);
    let nightly = manifest("nightly", nightly);
    ReleasesPage::on(port, move |asked| {
        Some(if asked.contains("/nightly.json") { nightly.clone() } else { stable.clone() })
    })
}

/// `update versions` lists both channels, and the `Check for Updates` submenu lists the same versions under
/// `Latest`. `update install` refuses a version neither channel lists and a channel that does not exist.
/// `task-2328`.
#[test]
fn update_versions_lists_both_channels_and_the_menu_shows_them() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let page = two_channels();
    let _address = ReleasesAddress::per_channel(page.port);

    let mut harness = harness("# a file\n");
    let ctx = harness.ctx.clone();
    assert!(
        harness.state_mut().run_command_line("update versions --timeout 20000", &ctx).is_none(),
        "the lists are fetched on a thread, so the answer belongs to a later frame"
    );
    settle(&mut harness, "both channels to be listed", |app| {
        matches!(
            app.menu_state().updates.nightly,
            unluminous_app::app::actions::ChannelRows::Listed(_)
        )
    });

    // Loaded now, so the command answers at once.
    let listed = did(&mut harness, "update versions --json");
    let versions = |channel: &str| -> Vec<String> {
        listed[channel]["versions"]
            .as_array()
            .unwrap_or_else(|| panic!("{channel} lists versions: {listed}"))
            .iter()
            .map(|one| one["version"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    assert_eq!(versions("stable"), ["90.1.0", "90.0.0"]);
    assert_eq!(versions("nightly"), ["91.2.0", "91.1.0", "90.1.0"]);
    assert_eq!(listed["following"], "stable", "a window follows stable unless told otherwise");

    // The menu reads the same lists: `Latest` names the newest, and every version is a row that installs it.
    let menus = unluminous_app::app::actions::menus(&harness.state().menu_state());
    let app_menu =
        menus.iter().find(|menu| menu.name == "Unluminous").expect("the Unluminous menu");
    let rows = format!("{:?}", app_menu.entries);
    for wanted in ["Latest (90.1.0)", "Latest (91.2.0)", "91.1.0", "90.0.0", "Check Now"] {
        assert!(rows.contains(wanted), "the submenu has {wanted}: {rows}");
    }

    let not_listed = run(&mut harness, "update install 0.0.1 --channel stable --no-restart");
    assert!(!not_listed.ok, "a version on no channel is refused");
    assert!(
        not_listed.message.contains("not one of the stable versions"),
        "{}",
        not_listed.message
    );
    let said = refusal(&mut harness, "update install --channel beta");
    assert!(said.contains("stable and nightly"), "{said}");

    // And the setting reaches the channel the checks ask.
    did(&mut harness, "settings set update.channel nightly");
    assert_eq!(did(&mut harness, "update status --json")["channel"], "nightly");
}

/// `Latest` on a channel whose newest version is the one running answers that, and the status bar stops
/// saying it is finding the newest version. `task-2340`: the bar said "Finding the newest version on the
/// nightly channel..." for ever, and the answer was a toast titled "Something went wrong".
#[test]
fn installing_the_latest_when_it_is_already_running_says_so_and_clears_the_status_bar() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let running = env!("CARGO_PKG_VERSION");
    let page = channels_listing(&[running], &[running, "0.0.1"]);
    let _address = ReleasesAddress::per_channel(page.port);

    let mut harness = harness(
        "# a file
",
    );
    // The lists have not been fetched, so the install waits for them and says so. The reply is read
    // rather than the bar, because on loopback the lists can arrive inside the frames `run` draws, and
    // then the bar has already moved on to the answer.
    let finding = run(&mut harness, "update install --channel nightly");
    assert!(finding.ok, "{}", finding.message);
    assert!(
        finding.message.starts_with("Finding the newest version on the nightly channel"),
        "the install waits for the lists: {}",
        finding.message
    );
    settle(&mut harness, "the answer to the install", |app| {
        app.toasts
            .notices()
            .iter()
            .any(|notice| notice.text.contains("is the newest nightly version"))
    });

    assert_eq!(
        harness.state().message,
        None,
        "the bar no longer says it is finding the newest version"
    );
    let notices = harness.state().toasts.notices();
    let answered = notices
        .iter()
        .find(|notice| notice.text.contains("is the newest nightly version"))
        .unwrap_or_else(|| panic!("a notice says the newest is running: {notices:?}"));
    assert_eq!(
        answered.kind,
        unluminous_app::components::toast::Kind::Done,
        "being up to date is not a problem"
    );
    assert!(answered.text.contains(running), "{}", answered.text);
    assert!(
        did(&mut harness, "update status --json")["install"].is_null(),
        "nothing is downloaded"
    );
}

/// A newer version is offered in a notice with two buttons, and `Don't Ask Again` declines that one
/// version. `task-2063`.
///
/// The test window was not put where it is by an installer, so the second button is `Open Download Page`
/// rather than `Install & Restart`: installing from here would install somewhere else and start that one.
#[test]
fn a_newer_version_is_offered_and_dont_ask_again_declines_that_version() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let page = ReleasesPage::answering(
        r#"{"version":"98.0.0","url":"https://example.invalid/98","notes":"much later"}"#,
    );
    let address = ReleasesAddress::both(page.port);
    let mut harness = harness("# a file\n");
    let ctx = harness.ctx.clone();
    // Before any check there is nothing to decline and nothing to install, and both say so.
    assert_eq!(refused(&mut harness, "update skip"), "usage");
    assert_eq!(refused(&mut harness, "update install --no-restart"), "refused");
    assert!(harness.state_mut().run_command_line("update check --timeout 20000", &ctx).is_none());
    settle(&mut harness, "the releases page to answer", |app| {
        app.update_line().is_some_and(|line| line != "Checking...")
    });
    steady(&mut harness);

    let status = did(&mut harness, "update status");
    let offered = &status["offered"][0];
    assert!(offered["text"].as_str().unwrap_or_default().contains("98.0.0"), "{status}");
    assert_eq!(
        offered["buttons"],
        serde_json::json!(["Don't Ask Again", "Open Download Page"]),
        "{status}"
    );
    // Pressed the way a person presses it.
    harness.get_by_label("Don't Ask Again").click();
    steady(&mut harness);
    assert_eq!(harness.state().settings.update_skip, "98.0.0");
    let status = did(&mut harness, "update status");
    assert_eq!(status["offered"], serde_json::json!([]), "the notice went with the answer");
    assert_eq!(status["skipped"], serde_json::json!("98.0.0"));
    // And nothing can be installed from a window no installer put here, which says why.
    let refusal = refused(&mut harness, "update install");
    assert_eq!(refusal, "refused");
    // Downloading and checking without installing needs no installer behind the window. The scripted
    // page names no installer, so the download itself fails later, on a thread; what is asserted is
    // that the command took it on.
    let started = did(&mut harness, "update install --no-restart");
    assert_eq!(started["install"]["restart"], serde_json::json!(false), "{started}");
    drop(address);
    // And a version can be declined by name.
    did(&mut harness, "update skip v97.0.0");
    assert_eq!(harness.state().settings.update_skip, "97.0.0");
}

/// Every command the catalogue says is answered on a later frame really is.
///
/// **`task-1984` L6.** `Command::answered_later` is a declaration in `unluminous-cli`, because what
/// really decides it is which arm of `UnluminousApp::run_cli` returns `Outcome::Hold` and that lives
/// here, in the crate the catalogue cannot see. `docs/protocol.md` is generated against the
/// declaration, and the declaration was wrong in both directions before this: it named `launch`,
/// which the client answers itself and no window ever sees, and it omitted `status`, `git status`,
/// the five `input` commands and `realm browser <node> shot`.
///
/// Driven rather than read, for the ones a test window can drive: `run_command_line` answers `None`
/// for a command the window held, which is the property itself.
#[test]
fn every_command_that_holds_its_answer_says_so_in_the_catalogue() {
    let mut harness = harness_in(&dispatch_folder());
    let ctx = harness.ctx.clone();

    // **Declared means *can* hold, not *always* holds**, which is the property a client has to
    // handle: `status` and `git status` hold only while git is still reading the repository, and
    // `run output` only while the words it is waiting for have not been written. So what is driven
    // here is the ones that hold every time in a window with no project behind it, and the rest are
    // driven by the suites they belong to.
    let holds = [
        "input move 10 10",
        "input click 10 10",
        "input drag 10 10 --to-x 20 --to-y 20",
        "input key Escape",
        "input text hello",
        "input wheel -1",
    ];
    for line in holds {
        let first = line.split_whitespace().take(2).collect::<Vec<&str>>().join(" ");
        let command = unluminous_cli::catalogue::find(&first)
            .or_else(|| unluminous_cli::catalogue::find(line.split_whitespace().next().unwrap()))
            .unwrap_or_else(|| panic!("`{first}` is a command"));
        assert!(
            command.answered_later(),
            "`{}` holds its answer and the catalog says it does not",
            command.typed()
        );
        let answered = harness.state_mut().run_command_line(line, &ctx);
        note_a_driven_line(line, true);
        assert!(
            answered.is_none(),
            "`{line}` was answered on the frame it arrived on, so `answered_later` is wrong about it"
        );
        pump(&mut harness);
    }

    // And the other way: a command that answers at once must not claim to hold, or a client would
    // wait for a reply that has already been sent.
    for line in ["tab list", "editor status", "panel list", "theme list"] {
        let first = line.split_whitespace().take(2).collect::<Vec<&str>>().join(" ");
        let command = unluminous_cli::catalogue::find(&first).expect("a command");
        assert!(
            !command.answered_later(),
            "`{}` answers at once and the catalog says it holds",
            command.typed()
        );
        assert!(
            harness.state_mut().run_command_line(line, &ctx).is_some(),
            "`{line}` really does answer at once"
        );
        pump(&mut harness);
    }
}

/// The ACP registry as it was published on 2026-10-19, which the chat crate's tests keep.
fn acp_registry_fixture() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../unluminous-chat/tests/streams/acp-registry.json")
        .display()
        .to_string()
}

/// An agent from the ACP registry becomes an `acp` endpoint that runs it, and every field of it is a setting
/// (`task-2308`).
#[test]
fn an_acp_agent_from_the_registry_becomes_an_endpoint_that_runs_it() {
    std::env::set_var("UNLUMINOUS_ACP_REGISTRY", acp_registry_fixture());
    let mut harness = harness(
        "# a file
",
    );
    let listed = did(&mut harness, "settings acp-registry claude");
    let agents = listed["agents"].as_array().expect("agents");
    let claude = agents.iter().find(|agent| agent["id"] == "claude-acp").expect("Claude's adapter");
    assert_eq!(claude["runsHere"], true);
    assert_eq!(claude["added"], false);

    let added = did(&mut harness, "settings acp-add claude-acp");
    assert_eq!(added["endpoint"], "claude-acp");
    assert_eq!(added["wire"], "acp");
    assert_eq!(added["command"], "npx");
    assert_eq!(
        added["args"],
        serde_json::json!(["-y", "@agentclientprotocol/claude-agent-acp@0.94.0"])
    );
    let index = added["index"].as_u64().expect("an index");
    let args = did(&mut harness, &format!("settings get ai.provider.{index}.args"));
    assert!(args.to_string().contains("@agentclientprotocol/claude-agent-acp@0.94.0"), "{args}");
    let wire = did(&mut harness, &format!("settings get ai.provider.{index}.wire"));
    assert!(wire.to_string().contains("acp"), "{wire}");

    // The list says it is there now, and a second add of the same name is refused.
    let listed = did(&mut harness, "settings acp-registry claude-acp");
    assert_eq!(listed["agents"][0]["added"], true);
    refused(&mut harness, "settings acp-add claude-acp");

    // Its arguments are a setting like every other field of an endpoint.
    did(&mut harness, &format!("settings set ai.provider.{index}.args -y another-package --acp"));
    let args = did(&mut harness, &format!("settings get ai.provider.{index}.args"));
    assert!(args.to_string().contains("-y another-package --acp"), "{args}");

    // An endpoint that runs something other than the registry's version can be updated, and the update keeps
    // its model and puts the registry's arguments back (`task-2308`).
    let listed = did(&mut harness, "settings acp-registry claude-acp");
    assert_eq!(listed["agents"][0]["canUpdate"], true, "{listed}");
    did(&mut harness, &format!("settings set ai.provider.{index}.model sonnet"));
    let updated = did(&mut harness, "settings acp-update claude-acp");
    assert_eq!(
        updated["args"],
        serde_json::json!(["-y", "@agentclientprotocol/claude-agent-acp@0.94.0"])
    );
    let model = did(&mut harness, &format!("settings get ai.provider.{index}.model"));
    assert!(model.to_string().contains("sonnet"), "{model}");
    let listed = did(&mut harness, "settings acp-registry claude-acp");
    assert_eq!(listed["agents"][0]["canUpdate"], false, "{listed}");

    // And it can be taken away again, after which the registry says it is not added.
    did(&mut harness, "settings acp-remove claude-acp");
    let listed = did(&mut harness, "settings acp-registry claude-acp");
    assert_eq!(listed["agents"][0]["added"], false);
    refused(&mut harness, "settings acp-remove claude-acp");
}

/// A picture on disk for `background add` to copy in, written once.
///
/// A one pixel PNG rather than anything on the machine, so the walk depends on nothing it did not make
/// — `common::sample_folder`'s own bargain.
fn a_picture_to_add() -> std::path::PathBuf {
    let folder = fixtures_root().join("unluminous-command-line-backgrounds");
    std::fs::create_dir_all(&folder).expect("make the folder");
    let at = folder.join("a-background.png");
    let bytes: [u8; 67] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(&at, bytes).expect("write the picture");
    at
}

/// An empty folder for `explorer new-project` to make a project in.
fn new_project_folder() -> std::path::PathBuf {
    let folder = fixtures_root().join("unluminous-command-line-projects");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("make the folder");
    folder
}

/// Every `search` verb answers from the window, through the same function the command line and the
/// MCP server use, and the window becomes the project's index host when no other process is one.
///
/// The index is written under a cache folder of the test's own, never the person's.
#[test]
fn every_search_verb_answers_from_the_window() {
    let folder = fixtures_root().join(format!("unluminous-search-drive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("src")).expect("make the folder");
    std::fs::create_dir_all(folder.join(".git")).expect("mark it a checkout");
    std::fs::write(
        folder.join("src").join("lib.rs"),
        "/// Adds two numbers.\npub fn add_numbers(a: u32, b: u32) -> u32 {\n    a + b\n}\n\npub fn twice(a: u32) -> u32 {\n    add_numbers(a, a)\n}\n",
    )
    .expect("write a source file");
    std::env::set_var("UNLUMINOUS_INDEX_CACHE", folder.join("index-cache"));
    let mut harness = harness_in(&folder);

    // A search during the first build is answered by scanning the files, so this asks until the index
    // is built, which takes well under a second for one file.
    let found = did(&mut harness, "search find --mode literal a + b");
    assert!(found["text"].as_str().unwrap_or_default().contains("src/lib.rs"), "{found}");
    let started = std::time::Instant::now();
    let mut status = did(&mut harness, "search status");
    while status["ready"] != serde_json::json!(true)
        && started.elapsed() < std::time::Duration::from_secs(30)
    {
        std::thread::sleep(std::time::Duration::from_millis(100));
        status = did(&mut harness, "search status");
    }
    assert!(status["files"].as_u64().unwrap_or_default() >= 1, "{status}");
    let defined = did(&mut harness, "search def add_numbers");
    assert!(defined["text"].as_str().unwrap_or_default().contains("src/lib.rs:2"), "{defined}");
    let used = did(&mut harness, "search refs add_numbers");
    assert!(used["text"].as_str().unwrap_or_default().contains("add_numbers(a, a)"), "{used}");
    let around = did(&mut harness, "search fragment src/lib.rs:3");
    assert!(around["text"].as_str().unwrap_or_default().contains("a + b"), "{around}");
    let outline = did(&mut harness, "search outline src/lib.rs");
    assert!(outline["text"].as_str().unwrap_or_default().contains("twice"), "{outline}");
    let files = did(&mut harness, "search files lib.rs");
    assert!(files["text"].as_str().unwrap_or_default().contains("src/lib.rs"), "{files}");
    // The window is already this project's host, so asking it to serve says so.
    let served = did(&mut harness, "search serve");
    assert!(served["text"].as_str().unwrap_or_default().contains("already running"), "{served}");

    // A folder that is not there has no host and no files, and every verb says so.
    let missing = folder.join("not-here");
    let root = missing.to_string_lossy();
    for line in [
        format!("search status --root {root}"),
        format!("search def add_numbers --root {root}"),
        format!("search refs add_numbers --root {root}"),
        format!("search fragment src/lib.rs:3 --root {root}"),
        format!("search outline src/lib.rs --root {root}"),
        format!("search files lib.rs --root {root}"),
        format!("search serve --root {root}"),
    ] {
        refused(&mut harness, &line);
    }
    refused(&mut harness, "search find --mode sideways a + b");
}

/// `task-2269`: *"When I have a .md file open, then click a link on it, it opens a browser tab. if i close that
/// browser tab and end back up on the md, it scrolls be to the top of the md."* Closing a tab set the preview of
/// the tab shown next back to its top. It stays where it was read to now, in both views.
#[test]
fn closing_a_browser_tab_leaves_the_markdown_it_came_from_where_it_was_scrolled() {
    let folder =
        fixtures_root().join(format!("unluminous-scroll-after-a-close-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder");
    let mut long =
        String::from("# A long document\n\nSee [the example](https://example.com/).\n\n");
    for line in 1..=200 {
        long.push_str(&format!("Paragraph {line} of a document long enough to scroll.\n\n"));
    }
    std::fs::write(folder.join("long.md"), long).expect("the document");
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open long.md --permanent");
    did(&mut harness, "editor view preview");
    steady(&mut harness);
    let scrolled = did(&mut harness, "editor scroll --preview --to 1500")["preview"]["scroll"]
        .as_f64()
        .expect("the preview's scroll");
    assert!(scrolled > 1000.0, "the preview scrolled: {scrolled}");
    did(&mut harness, "editor view raw");
    steady(&mut harness);
    let source = did(&mut harness, "editor scroll --to 900")["source"]["scroll"].as_f64().unwrap();
    did(&mut harness, "editor view preview");
    steady(&mut harness);

    did(&mut harness, "browser open https://example.com/");
    steady(&mut harness);
    did(&mut harness, "tab close");
    steady(&mut harness);

    let after = did(&mut harness, "editor scroll --preview");
    assert_eq!(after["name"], "long.md", "{after}");
    assert_eq!(after["preview"]["scroll"].as_f64(), Some(scrolled), "the preview stayed: {after}");
    assert_eq!(after["source"]["scroll"].as_f64(), Some(source), "the source stayed: {after}");
}

/// **`task-2271`.** A window that is allowed to send usage statistics posts `app_open` and the actions
/// it ran to the endpoint, and from the frame `telemetry.enabled` is turned off it counts and sends
/// nothing at all.
///
/// The endpoint is a scripted server on loopback through `UNLUMINOUS_TELEMETRY_URL`, the seam
/// `UNLUMINOUS_RELEASES` set for the update check. A test's window is never allowed to send unless it
/// asks with `allow_telemetry`, which is what the released binary calls.
#[test]
fn a_window_sends_usage_statistics_while_the_setting_is_on_and_nothing_once_it_is_off() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("the address").port();
    let (bodies, received) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        use std::io::{BufRead, Read, Write};
        for stream in listener.incoming().flatten() {
            let mut reader = std::io::BufReader::new(stream.try_clone().expect("a stream"));
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            let _ = bodies.send(String::from_utf8_lossy(&body).into_owned());
            let mut stream = stream;
            let _ = stream.write_all(
                b"HTTP/1.1 204 No Content\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            );
        }
    });
    std::env::set_var("UNLUMINOUS_TELEMETRY_URL", format!("http://127.0.0.1:{port}/mp/collect"));
    let settings =
        fixtures_root().join(format!("unluminous-telemetry-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&settings);
    std::fs::create_dir_all(&settings).expect("make the settings folder");

    let mut harness = harness("# a file\n");
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    // `task-3116`: `off` in the environment wins over the setting, and nothing is counted or sent.
    std::env::set_var("UNLUMINOUS_TELEMETRY", "off");
    harness.state_mut().allow_telemetry(false, true);
    pump(&mut harness);
    let status = did(&mut harness, "settings telemetry --json");
    assert_eq!(status["running"], false, "off in the environment, so it does not run: {status}");
    did(&mut harness, "action run toggle-terminal");
    assert!(
        received.recv_timeout(std::time::Duration::from_secs(1)).is_err(),
        "nothing is sent while the environment says off"
    );
    // A process `cargo` started sends nothing either. `cargo test` sets `CARGO`; the window suite's
    // runner starts this binary itself and does not, so the rule is only checked when it applies.
    std::env::remove_var("UNLUMINOUS_TELEMETRY");
    if std::env::var_os("CARGO").is_some() {
        harness.state_mut().allow_telemetry(false, true);
        pump(&mut harness);
        let status = did(&mut harness, "settings telemetry --json");
        assert_eq!(status["running"], false, "started by cargo, so it does not run: {status}");
        assert_eq!(status["permission"], "started by cargo", "{status}");
    }

    // `on` in the environment is how a test, or a developer, asks for it anyway.
    std::env::set_var("UNLUMINOUS_TELEMETRY", "on");
    harness.state_mut().allow_telemetry(false, true);
    pump(&mut harness);
    let status = did(&mut harness, "settings telemetry --json");
    assert_eq!(status["running"], true, "allowed and on, so it runs: {status}");

    did(&mut harness, "action run toggle-terminal");
    did(&mut harness, "settings telemetry --flush");
    let raw = received.recv_timeout(std::time::Duration::from_secs(15)).expect("a request arrived");
    let body: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|problem| {
        let status = did(&mut harness, "settings telemetry --json");
        panic!("not a JSON body ({problem}): {raw:?}; telemetry says {status}")
    });
    let events = body["events"].as_array().expect("events");
    assert_eq!(events[0]["name"], "app_open", "the first request opens the session: {body}");
    assert_eq!(events[0]["params"]["start"], "desktop");
    for event in events {
        assert_eq!(event["params"]["app"], "unluminous", "telemetry contract v2: {event}");
        assert_eq!(event["params"]["format"], "standalone", "{event}");
        assert_eq!(event["params"]["schema"], 2, "{event}");
        assert!(event["params"]["platform"].is_string(), "{event}");
    }
    assert!(events[0]["params"]["install_age"].is_string(), "{body}");
    assert!(
        events.iter().any(|event| event["name"] == "feature"
            && event["params"]["feature"] == "toggle-terminal"
            && event["params"]["category"] == "action"),
        "the action that ran is counted by its name: {body}"
    );
    let sent = body.to_string();
    assert!(!sent.contains(&*settings.to_string_lossy()), "no path is ever sent");
    assert!(
        settings.join("telemetry").join("id.txt").exists(),
        "the client id is kept in the settings folder"
    );

    did(&mut harness, "settings set telemetry.enabled false");
    pump(&mut harness);
    let status = did(&mut harness, "settings telemetry --json");
    assert_eq!(status["running"], false, "turned off, so it stopped: {status}");
    did(&mut harness, "action run toggle-terminal");
    did(&mut harness, "settings telemetry --flush");
    assert!(
        received.recv_timeout(std::time::Duration::from_secs(2)).is_err(),
        "nothing is sent once the setting is off"
    );

    std::env::remove_var("UNLUMINOUS_TELEMETRY_URL");
    std::env::remove_var("UNLUMINOUS_TELEMETRY");
    let _ = std::fs::remove_dir_all(&settings);
}
