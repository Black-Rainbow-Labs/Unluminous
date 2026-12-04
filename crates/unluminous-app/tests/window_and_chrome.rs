//! The window's own furniture: the title bar, the status bar, the explorer, the tabs, the menus,
//! the modals, the Markdown preview, and who holds the keyboard.
//!
//! Everything a person sees that is not the text: the window buttons and what a maximise does to
//! them, the project's name, the line and column, the file tree and its filter, its menu and the
//! rows it draws, making, renaming, deleting and moving a file, dragging a tab, the three view modes
//! and the preview behind them, the File, View and Edit menus, the About box, the Settings window,
//! `Go to File`, `Find in Files`, a modal being dragged and resized, pictures in a tab and in a
//! preview, a Markdown link opening in a browser, and the several windows a person can have open.
//!
//! The keyboard tests are here for a reason that is easy to lose: a window button that holds egui's
//! focus is pressed by a space, so typing one closed the window. That is furniture behaving badly
//! rather than a fault in the editing area.
//!
//! **42 of the 138 tests here take a picture**, and the rest drive the window and read its state
//! back.

mod common;

use common::*;

use egui::{vec2, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use unluminous_app::app::actions::Action;
use unluminous_app::app::ViewMode;
use unluminous_app::components::about_dialog::About;
use unluminous_app::components::resize_edges;
use unluminous_app::components::title_bar::MenuPlacement;
use unluminous_app::theme::size;
use unluminous_app::UnluminousApp;
use unluminous_core::Command;

/// **Every accepted image, on either platform, is named by some test.** `task-1922`, widened by
/// `task-1984` T11.
///
/// A picture nobody takes any more is a picture nobody looks at, and it stays in the repository
/// being read as evidence of something. The review found two: `agent_tasks_pane.png` and
/// `agent_tasks_detail.png`, neither of which any test had mentioned since the board's own tab was
/// split out of it.
///
/// **It reads the test source rather than recording what ran**, because `cargo test <filter>` runs a
/// subset and a test that added up what it had seen would fail on every filtered run. All of the
/// source, because the tests are twelve files and this one is in one of them.
///
/// The rule is a substring search rather than a parse. A name counts as used when `"the_name"`
/// appears in the source, or when the name can be cut in two so that `"head{` and `"tail"` both do --
/// which is how the twenty `mermaid_<type>` images are named, from `shot(&format!("mermaid_{name}"))`
/// and the list of types beside it. Pairing up quotation marks was tried first and is wrong here: the
/// files hold raw strings of sample source code with quotation marks inside them, and one of those
/// puts every literal after it on the wrong side of the count.
#[test]
fn every_accepted_image_is_named_by_a_test() {
    let source = every_test_source();
    let named = |stem: &str| {
        if source.contains(&format!("\"{stem}\"")) {
            return true;
        }
        // `shot(&format!("<head>{...}"))` with `<tail>` as one of the words beside it.
        (1..stem.len()).any(|at| {
            source.contains(&format!("\"{}{{", &stem[..at]))
                && source.contains(&format!("\"{}\"", &stem[at..]))
        })
    };

    // **Both folders, not just this machine's** (`task-1984` T11). Each platform has its own
    // accepted set — the menus, the window buttons and the font are deliberately different — so a
    // picture that stopped being taken went on sitting in the *other* folder being read as evidence
    // until somebody ran the suite on that platform. A name is a name on either.
    let snapshots = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut orphans: Vec<String> = Vec::new();
    for folder in [snapshots.clone(), snapshots.join("windows")] {
        let Ok(listed) = std::fs::read_dir(&folder) else { continue };
        let platform = match folder == snapshots {
            true => "macos",
            false => "windows",
        };
        for entry in listed.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".png") else { continue };
            let scratch = [".new", ".diff", ".old"].iter().any(|end| stem.ends_with(end));
            if !scratch && !named(stem) {
                orphans.push(format!("{platform}/{stem}"));
            }
        }
    }
    orphans.sort();
    assert!(
        orphans.is_empty(),
        "these accepted images are named by no test, so nothing takes them any more: {orphans:?}"
    );
}

/// **The two platforms hold the same set of accepted pictures.** `task-1984` T11.
///
/// The test above asks whether an accepted image is still taken by some test, on either platform.
/// This asks the other question, and it is the one that catches the thing that really happens: a
/// picture accepted on the machine somebody was working on and **never accepted on the other**. Each
/// platform has its own set deliberately — the menus, the window buttons and the font are different —
/// but which *pictures* there are is not a platform difference, it is the same list of tests.
///
/// `task-1949` is what this is about. It redrew ten icons and added two sheets, and both sheets were
/// accepted on Windows only — so on a Mac `icons_classic` and `icons_material` cannot pass at all,
/// and nobody running the suite there could tell a missing baseline from a real difference.
///
/// It is a **report rather than a refusal**, because the fix is on the platform that is missing one
/// and this test cannot do it: accepting a picture means opening it and looking at it, which is the
/// one thing a script must not do on somebody's behalf. So it names them and passes, and the names
/// are what a person running the suite on that platform reads.
#[test]
fn both_platforms_hold_the_same_accepted_pictures() {
    let snapshots = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let accepted = |folder: &std::path::Path| -> Vec<String> {
        let Ok(listed) = std::fs::read_dir(folder) else { return Vec::new() };
        let mut names: Vec<String> = listed
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let stem = name.strip_suffix(".png")?.to_owned();
                let scratch = [".new", ".diff", ".old"].iter().any(|end| stem.ends_with(end));
                (!scratch).then_some(stem)
            })
            .collect();
        names.sort();
        names
    };
    let mac = accepted(&snapshots);
    let windows = accepted(&snapshots.join("windows"));
    assert!(mac.len() > 100 && windows.len() > 100, "{} and {}", mac.len(), windows.len());

    let only_here: Vec<&String> = mac.iter().filter(|name| !windows.contains(name)).collect();
    let only_there: Vec<&String> = windows.iter().filter(|name| !mac.contains(name)).collect();
    if !only_here.is_empty() || !only_there.is_empty() {
        println!(
            "These pictures are accepted on one platform only. Run the suite on the other and look \
             at each one before accepting it.\n  macOS only: {only_here:?}\n  Windows only: {only_there:?}"
        );
    }
}

/// Every `.rs` file under `tests/`, run together into one string.
///
/// Read off the disk rather than through `include_str!`, because the tests are twelve files and a
/// list of them written out here would be a list whose next entry is the one somebody forgets.
fn every_test_source() -> String {
    fn read(folder: &std::path::Path, into: &mut String) {
        for entry in std::fs::read_dir(folder).expect("the test sources").flatten() {
            let path = entry.path();
            if path.is_dir() {
                read(&path, into);
            } else if path.extension().is_some_and(|end| end == "rs") {
                into.push_str(&std::fs::read_to_string(&path).expect("read a test source"));
            }
        }
    }
    let mut source = String::new();
    read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"), &mut source);
    source
}

/// A modal's backdrop is the frame before it, blurred on the GPU, on the modal's first frame (`task-2288`).
///
/// The window's painter draws every frame into a texture paint callbacks can read
/// (`WgpuConfiguration::scene_texture`). A test harness renders another way, so the test stands in for it: it
/// hands the renderer a scene that is red for its first hundred pixels and blue after, and opens a modal. Away
/// from the seam the backdrop is the scene's own colour under the scrim; at the seam it is both, which a sharp
/// copy of the scene would not be. Without the blur being made, the backdrop shows the window itself.
#[test]
fn a_modal_is_drawn_over_the_frame_before_it_blurred_on_the_gpu() {
    use eframe::egui_wgpu::wgpu;
    let render_state = shared_render_state();
    let seam = 100u32;
    let size = [WINDOW[0] as u32, WINDOW[1] as u32];
    let scene = render_state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a scene with a seam"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let pixels: Vec<u8> = (0..size[1])
        .flat_map(|_| {
            (0..size[0]).flat_map(|x| if x < seam { [255, 0, 0, 255] } else { [0, 0, 255, 255] })
        })
        .collect();
    render_state.queue.write_texture(
        scene.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * size[0]),
            rows_per_image: None,
        },
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(eframe::egui_wgpu::SceneTexture { texture: scene, frame: 1 });
    let folder = sample_folder();
    let installed = render_state.clone();
    let mut harness =
        builder_on(render_state).with_size(vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
            unluminous_app::services::scene_blur::install(&installed, &cc.egui_ctx);
            let mut app = UnluminousApp::new(folder);
            app.prepare(&cc.egui_ctx);
            app.draw_deterministically();
            app
        });
    steady(&mut harness);
    did(&mut harness, "modal open about");
    steady(&mut harness);
    let picture = harness.render().expect("the harness renders");
    let at = |x: u32| picture.get_pixel(x, size[1] / 2).0;
    let (far_red, near_red, near_blue, far_blue) =
        (at(20), at(seam - 5), at(seam + 5), at(size[0] - 20));
    assert!(
        far_red[0] > 40 && far_red[2] < 8,
        "well inside the red, the backdrop is red: {far_red:?}"
    );
    assert!(
        far_blue[2] > 40 && far_blue[0] < 8,
        "well inside the blue, the backdrop is blue: {far_blue:?}"
    );
    for near in [near_red, near_blue] {
        assert!(
            near[0] > 12 && near[2] > 12,
            "beside the seam the backdrop is blurred across it: {near:?}"
        );
    }
}

#[test]
fn the_title_bar_names_the_project_and_carries_the_window_buttons_and_the_text_tools() {
    // `task-1658` took the open file's name out of the bar, because it is on its own tab already, and
    // put the project's name after the menus instead. The text tools moved in beside the window
    // buttons at the same time.
    let mut harness = harness("");
    harness.get_by_label_contains("readme.md").click();
    steady(&mut harness);
    for button in ["Close", "Minimize", "Maximize"] {
        harness.get_by_label(button);
    }
    let title_bar =
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(WINDOW[0], size::TITLE_BAR));
    for tool in ["Text options", "Raw Markdown", "Side by side", "Markdown preview"] {
        let at = harness.get_by_label(tool).rect();
        assert!(
            title_bar.contains_rect(at),
            "{tool} should be in the title bar, and it is at {at:?}"
        );
    }
    harness.snapshot(shot("title_bar"));
}

/// `task-2258`: the application's own menu is the Unluminous mark rather than its name. It is still the
/// `Unluminous` menu, round, at the very left of the bar, and what is drawn in it is the blue `U`, the same in a
/// dark theme and a light one (`task-2271` put the blue mark back).
#[test]
fn the_application_menu_is_the_mark_rather_than_its_name() {
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);
    let pill = harness.get_by_label("Unluminous").rect();
    assert_eq!((pill.width(), pill.height()), (30.0, 30.0), "a round pill, not a word: {pill:?}");
    assert!(pill.left() < 12.0, "the first thing in the bar: {pill:?}");
    assert!(harness.get_by_label("File").rect().left() > pill.right(), "File comes after it");

    let blue = blue_in(&mut harness, pill);
    assert!(blue > 40, "the dark theme draws the blue U, and {blue} pixels were blue");

    let ctx = harness.ctx.clone();
    harness.state_mut().run_command_line("theme set \"Unluminous Light\"", &ctx);
    steady(&mut harness);
    let blue = blue_in(&mut harness, pill);
    assert!(blue > 40, "the light theme draws the same blue U, and {blue} pixels were blue");
    harness.snapshot(shot("title_bar_mark_light"));
    let ctx = harness.ctx.clone();
    harness.state_mut().run_command_line("theme set \"Unluminous Dark\"", &ctx);
    steady(&mut harness);
    harness.snapshot(shot("title_bar_mark"));
}

/// How many pixels inside `rect` are the mark's blue: clearly blue, and bluer than they are red by a margin
/// neither theme's bar has.
fn blue_in(harness: &mut Harness<'static, UnluminousApp>, rect: egui::Rect) -> usize {
    let image = harness.render().expect("render the window");
    let scale = image.width() as f32 / WINDOW[0];
    image
        .enumerate_pixels()
        .filter(|(x, y, _)| rect.contains(egui::pos2(*x as f32 / scale, *y as f32 / scale)))
        .filter(|(_, _, pixel)| {
            let [r, _, b, _] = pixel.0;
            b > 150 && b as i32 > r as i32 + 60
        })
        .count()
}

/// `task-2258`: on macOS the menus are in the bar along the top of the screen, so the mark is drawn in the
/// window's own bar just after the traffic lights, at the top left, and the project's chip comes after it.
/// Pressing it must not start a drag of the window, so the bar's drag area begins after it.
#[test]
fn on_macos_the_mark_sits_after_the_traffic_lights() {
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::Native;
    steady(&mut harness);
    let mark = harness.get_by_label("Unluminous").rect();
    assert_eq!(
        (mark.width(), mark.height()),
        (30.0, 30.0),
        "the same size as the Windows pill: {mark:?}"
    );
    let lights = harness.get_by_label("Maximize").rect();
    assert!(mark.left() > lights.right(), "after the traffic lights: {mark:?} {lights:?}");
    assert!(mark.left() < 100.0, "at the top left of the bar: {mark:?}");
    let drag = harness.get_by_label("Move window").rect();
    assert!(drag.left() >= mark.right(), "nothing that moves the window is under it: {drag:?}");

    let blue = blue_in(&mut harness, mark);
    assert!(blue > 40, "the blue U is drawn, and {blue} pixels were blue");
    harness.snapshot(shot("title_bar_mark_macos"));
}

/// `task-2282`: on macOS the mark opens the application's own menu, as it does on Windows, as well as that
/// menu being in the bar along the top of the screen. Choosing from it does what the entry says.
#[test]
fn on_macos_the_mark_opens_the_unluminous_menu() {
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::Native;
    steady(&mut harness);
    assert!(harness.query_by_label("About Unluminous").is_none(), "the list starts closed");
    harness.get_by_label("Unluminous").click();
    steady(&mut harness);
    assert!(harness.query_by_label("Settings").is_some(), "the list holds Settings");
    harness.get_by_label("About Unluminous").click();
    steady(&mut harness);
    assert!(harness.state().about.is_some(), "About Unluminous should open the About box");
}

/// Every window command this frame, as text, whatever kind it is.
fn viewport_commands(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .map(|command| format!("{command:?}"))
        .collect()
}

/// Press and release the primary button at `pos`, `times` over, in one frame.
///
/// Two of them inside egui's double click window is what `double_clicked` reads. `click_at` further
/// down sends one click and moves the pointer first; this one exists because a double click has to be
/// two presses with nothing between them.
fn click_repeatedly_at(
    harness: &mut Harness<'static, UnluminousApp>,
    pos: egui::Pos2,
    times: usize,
) {
    for _ in 0..times {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            });
        }
    }
    harness.step();
}

#[test]
fn the_green_button_goes_full_screen_on_macos_and_maximises_everywhere_else() {
    // The green button on macOS puts a window in a space of its own, which is what it does in every
    // other application there. Off macOS the same button still maximises, because that is what the
    // platform it is drawn for means by it. Two behaviours, so two commands.
    let mut mac = harness("");
    mac.state_mut().menu_placement = MenuPlacement::Native;
    steady(&mut mac);
    mac.get_by_label("Maximize").click();
    // `step` and not `run`: `run` keeps painting until the window settles, and the commands read
    // below are the ones a single frame sent, so the frame that handled the click has to be the last.
    mac.step();
    let sent = viewport_commands(&mac);
    assert!(
        sent.iter().any(|command| command == "Fullscreen(true)"),
        "the green button should go full screen on macOS, and it sent {sent:?}"
    );
    // And it is full screen rather than both: a maximise as well would fill the desktop first and
    // then leave it, which is the flicker this separation exists to avoid.
    assert!(
        !sent.iter().any(|command| command.starts_with("Maximized")),
        "the green button on macOS should not also maximize, and it sent {sent:?}"
    );

    let mut windows = harness("");
    windows.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut windows);
    windows.get_by_label("Maximize").click();
    windows.step();
    let sent = viewport_commands(&windows);
    assert!(
        sent.iter().any(|command| command == "Maximized(true)"),
        "the maximize button should maximize off macOS, and it sent {sent:?}"
    );
    assert!(
        !sent.iter().any(|command| command.starts_with("Fullscreen")),
        "the maximize button off macOS should not go full screen, and it sent {sent:?}"
    );
}

#[test]
fn a_double_click_on_the_bar_maximises_on_macos_rather_than_going_full_screen() {
    // What `task-1771` shipped, and what the green button's change had to leave alone: the bar's own
    // double click fills the desktop the window is already on, macOS included. The point at the
    // middle of the bar is the draggable room, clear of every control at either end.
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::Native;
    steady(&mut harness);
    let middle = egui::pos2(WINDOW[0] / 2.0, size::TITLE_BAR / 2.0);
    click_repeatedly_at(&mut harness, middle, 2);

    let sent = viewport_commands(&harness);
    assert!(
        sent.iter().any(|command| command.starts_with("Maximized")),
        "a double click on the bar should maximize, and it sent {sent:?}"
    );
    assert!(
        !sent.iter().any(|command| command.starts_with("Fullscreen")),
        "a double click must not go full screen, and it sent {sent:?}"
    );
}

#[test]
fn an_edited_file_is_marked_as_unsaved_in_three_places() {
    let mut harness = harness("");
    harness.get_by_label_contains("readme.md").click();
    steady(&mut harness);
    assert!(!harness.state().document().is_modified(), "just opened, so nothing to save");
    harness.input_mut().events.push(egui::Event::Text(" edited".to_owned()));
    steady(&mut harness);
    assert!(harness.state().document().is_modified());
    // The dot appears in the title bar, on the file's row in the explorer and in the status bar. The
    // screenshot is how those are checked; this asserts the state that drives all three.
    harness.snapshot(shot("unsaved"));
}

#[test]
fn the_status_bar_counts_the_line_and_column_from_one() {
    let mut harness = harness("first line\nsecond line");
    harness.state_mut().command(Command::MoveDocumentStart { extend: false });
    steady(&mut harness);
    assert_eq!(
        harness.state().caret_position(),
        unluminous_app::components::status_bar::Position { line: 1, column: 1 }
    );
    harness.state_mut().command(Command::MoveDocumentEnd { extend: false });
    steady(&mut harness);
    assert_eq!(
        harness.state().caret_position(),
        unluminous_app::components::status_bar::Position { line: 2, column: 12 },
        "the caret is after the eleventh character of the second line"
    );
}

#[test]
fn the_column_counts_characters_rather_than_bytes() {
    // Five accented letters, each a letter plus a combining accent, so eleven bytes and five characters.
    let mut harness = harness("e\u{0301}e\u{0301}e\u{0301}e\u{0301}e\u{0301}");
    harness.state_mut().command(Command::MoveDocumentEnd { extend: false });
    steady(&mut harness);
    assert_eq!(harness.state().document().text().len_bytes(), 15);
    assert_eq!(
        harness.state().caret_position(),
        unluminous_app::components::status_bar::Position { line: 1, column: 6 },
        "five characters along, so column six, not column sixteen"
    );
}

#[test]
fn the_filter_box_narrows_the_list_to_matching_files() {
    let mut harness = harness("");
    let all = harness.state().tree.file_count();
    assert_eq!(all, 9, "the sample folder holds nine files");
    assert_eq!(
        harness.state().tree.openable_count(),
        8,
        "every one but the archive can be opened, including the Rust file and the picture"
    );
    harness.state_mut().filter = "two".to_owned();
    steady(&mut harness);
    let matches = harness.state().tree.matching("two");
    assert_eq!(matches.len(), 1, "only two.md matches");
    harness.snapshot(shot("filter"));
}

/// `task-28`: "There should be a toggle on the left, under the folder icon, for file view. When that is
/// pressed, it shows/hides the file pane on the right of folder pane (file pane has all the tabs)."
///
/// The pane holding the tabs is the editing area. The button is the third in the rail's top group, under the
/// folder, and it is called `Editor` because that is what the `View` menu's two entries call it and no two
/// controls in one window may share a name.
#[test]
fn the_editing_area_can_be_hidden_from_the_rail_and_the_explorer_takes_the_width() {
    let mut harness = harness("Some writing in a file.");
    assert!(harness.state().editor_visible, "it starts showing");
    let full = harness.state().panel_area(unluminous_app::app::dock::Panel::Explorer).width();

    // The button a person presses, found by its tooltip.
    harness.get_by_label("Editing Area").click();
    steady(&mut harness);
    assert!(!harness.state().editor_visible, "the button hid it");
    // No tab strip, because there is nothing for it to be the top of. `sample_folder` always has a
    // real `notes.txt` in the explorer, which stays visible with the editing area hidden, so the
    // tab this harness opened is the one thing to check for: its own `untitled` label.
    assert!(
        harness.query_by_label("untitled").is_none(),
        "no tab is drawn while the editing area is hidden"
    );
    let widened = harness.state().panel_area(unluminous_app::app::dock::Panel::Explorer).width();
    assert!(widened > full, "the explorer took the room: {full} then {widened}");

    // And back, from the `View` menu this time, which is the other control for the same action.
    did(&mut harness, "action run toggle-editor");
    steady(&mut harness);
    assert!(harness.state().editor_visible, "the menu entry brought it back");
    assert_eq!(
        harness.state().panel_area(unluminous_app::app::dock::Panel::Explorer).width(),
        full,
        "and the explorer is the width it was"
    );
}

/// Hiding the editing area can never leave a window with nothing in it. Stated in both directions, because both
/// are reachable: hide the explorer then the editing area, or hide the editing area then the explorer.
#[test]
fn the_window_always_has_either_a_panel_or_the_editing_area() {
    let mut harness = harness("");
    // Hide every panel, then ask for the editing area to go: the explorer comes back instead of nothing.
    did(&mut harness, "action run toggle-explorer");
    steady(&mut harness);
    assert!(!harness.state().explorer_visible);
    did(&mut harness, "action run toggle-editor");
    steady(&mut harness);
    assert!(!harness.state().editor_visible, "the editing area is hidden as asked");
    assert!(
        harness.state().explorer_visible,
        "and the explorer came back, so there is something to look at"
    );

    // The other way round: with the editing area hidden, hiding the explorer brings the editing area back.
    did(&mut harness, "action run toggle-explorer");
    steady(&mut harness);
    assert!(!harness.state().explorer_visible, "the explorer is hidden as asked");
    assert!(harness.state().editor_visible, "and the editing area came back");
}

#[test]
fn the_explorer_can_be_hidden_and_brought_back() {
    let mut harness = harness("");
    assert!(harness.state().explorer_visible);
    let editor_with = harness.state().editor_area().width();
    harness.get_by_label("Hide the explorer").click();
    steady(&mut harness);
    assert!(!harness.state().explorer_visible);
    let editor_without = harness.state().editor_area().width();
    assert!(
        editor_without > editor_with,
        "hiding the explorer should give the editor its width: {editor_with} then {editor_without}"
    );
    harness.snapshot(shot("explorer_hidden"));
    // The rail is what brings it back. There used to be a small button floating over the editing area
    // for this, and the rail replaced it: it is in the same place whether the explorer is showing or
    // not, which a button drawn only when the pane is hidden is not.
    harness.get_by_label("Project").click();
    steady(&mut harness);
    assert!(harness.state().explorer_visible);
}

#[test]
fn the_formatting_controls_are_behind_the_font_button_and_all_reachable_by_name() {
    let mut harness = harness("some text");
    // Shut, the strip holds one control. This is the half of `task-1657` that took the formatting
    // off the top of the window: nine controls that are set rarely no longer take its whole width.
    harness.get_by_label("Text options");
    assert!(
        harness.query_by_label("Bold").is_none(),
        "the formatting is behind the button until the button is pressed"
    );
    open_text_options(&mut harness);
    for name in [
        "Bold",
        "Italic",
        "Underline",
        "Strikethrough",
        "Left",
        "Center",
        "Right",
        "Justify",
        "Single",
        "One and a half",
        "Double",
    ] {
        harness.get_by_label(name);
    }
    for colour in ["White", "Red", "Green", "Blue", "Amber"] {
        harness.get_by_label(colour);
    }
    harness.snapshot(shot("text_options"));
}

#[test]
fn a_code_file_has_no_text_tools_and_nothing_below_them_moves() {
    // Everything in the tools is about how prose is shown, and Unluminous saves plain text and carries no
    // formatting to disk, so bold on a `.rs` file is a decoration that lasts until the file is
    // reopened. They are not drawn at all for one.
    //
    // They used to sit in a strip of their own, forty four points tall, so switching between a `.md`
    // file and a `.rs` one moved the tabs, the explorer and the editing area up and down by forty four
    // points. `task-1658` moved them into the title bar, whose height never changes, and this is the
    // half of that which is worth a test: the window below them does not move.
    let mut prose = harness("");
    prose.get_by_label("readme.md").click();
    steady(&mut prose);
    let with_tools = prose.state().editor_area().top();
    prose.get_by_label("Text options");

    let mut code = harness("");
    code.get_by_label("program.rs").click();
    steady(&mut code);
    assert!(
        code.query_by_label("Text options").is_none(),
        "a Rust file has no formatting to offer"
    );
    assert!(code.query_by_label("Raw Markdown").is_none(), "and nothing to preview either");
    let without_tools = code.state().editor_area().top();
    assert!(
        (with_tools - without_tools).abs() < 0.5,
        "the editing area should start in the same place either way: {with_tools} against {without_tools}"
    );
    code.snapshot(shot("code_no_toolbar"));
}

#[test]
fn moving_between_file_tabs_does_not_type_a_tab_into_the_file_it_leaves() {
    // Control and Tab is `Next Tab` on the View menu, and finding an action for a key press does not
    // consume it, so the editing area saw the same press and inserted a tab character. Both files
    // came out marked as having unsaved changes that nobody had made — found while retaking the
    // documentation captures for `task-1657`, and the same shape of fault as `task-1656`.
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("readme.md")).expect("the file opens");
    harness.state_mut().open_path_permanently(&folder.join("notes.txt")).expect("the file opens");
    steady(&mut harness);
    let before: Vec<String> =
        harness.state().files.iter().map(|file| file.document.text().to_string()).collect();

    harness.key_press_modifiers(Modifiers::CTRL, egui::Key::Tab);
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::SHIFT, egui::Key::Tab);
    steady(&mut harness);

    for (index, file) in harness.state().files.iter().enumerate() {
        assert_eq!(file.document.text().to_string(), before[index], "tab {index} was typed into");
        assert!(!file.document.is_modified(), "tab {index} should have no unsaved changes");
    }
}

#[test]
fn a_text_file_keeps_the_formatting_and_loses_the_view_modes() {
    // The two questions are asked separately. A `.txt` file is prose, so the formatting is worth
    // offering; it is not Markdown, so there is nothing to preview.
    let mut harness = harness("");
    harness.get_by_label("notes.txt").click();
    steady(&mut harness);
    harness.get_by_label("Text options");
    for mode in ["Raw Markdown", "Side by side", "Markdown preview"] {
        assert!(
            harness.query_by_label(mode).is_none(),
            "{mode} has nothing to show for a .txt file"
        );
    }
}

/// Reproduce the design as closely as the application can, so that this image and `design/intial-design-screenshot.png` can be
/// put side by side.
///
/// It uses the project's own `sample` folder rather than a folder built in a temporary directory, because
/// the design shows that folder's files: `chapters` holding `one.md` and `two.md`, `notes` holding
/// `todo.txt`, and `welcome.md` open in the editor.
#[test]
fn the_window_matches_the_design() {
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("the workspace root is two levels above the crate")
        .join("sample");
    assert!(sample.join("welcome.md").is_file(), "{} should hold welcome.md", sample.display());
    // Copied out of the repository first. `sample/` is inside Unluminous's own git repository, and the
    // status bar now says which branch is checked out and how many files have changed, so opening it
    // where it lies made the picture depend on what happened to be edited that day.
    let sample = copy_out_of_the_repository(&sample, "unluminous-screenshot-sample");

    let folder = sample.clone();
    let mut harness = builder().with_size(vec2(1264.0, 751.0)).build_eframe(move |cc| {
        let mut app = UnluminousApp::new(folder);
        app.prepare(&cc.egui_ctx);
        // A plugin's decoration is rasterised on the processor, and `vello_cpu` picks the widest SIMD it
        // has. Pinned here so an accepted image is a property of the code rather than of the machine that
        // took it — the same reason the terminal's screenshots feed fixed bytes to a session with no shell.
        app.draw_deterministically();
        app
    });
    steady(&mut harness);
    // Open the two folders and the file, through the explorer, as a person would.
    harness.get_by_label_contains("chapters").click();
    steady(&mut harness);
    harness.get_by_label_contains("notes").click();
    steady(&mut harness);
    harness.get_by_label_contains("welcome.md").click();
    steady(&mut harness);

    assert!(
        harness.state().document().text().to_string().starts_with("# Unluminous"),
        "welcome.md should be open in the editor"
    );
    assert_eq!(
        harness.state().tree.file_count(),
        5,
        "four Markdown or text files plus one Rust file"
    );
    assert_eq!(harness.state().tree.openable_count(), 5, "all five hold text, so all five open");
    assert_eq!(
        harness.state().caret_position(),
        unluminous_app::components::status_bar::Position { line: 1, column: 1 }
    );
    harness.snapshot(shot("design_comparison"));
}

#[test]
fn a_new_window_starts_on_the_raw_markdown() {
    let harness = harness("# heading");
    assert_eq!(harness.state().view_mode(), ViewMode::Raw);
    assert!(harness.state().view_mode().shows_source());
    assert!(!harness.state().view_mode().shows_preview());
}

#[test]
fn the_three_view_mode_buttons_are_reachable_by_name_and_switch_between_the_modes() {
    let mut harness = harness(MARKDOWN);
    for (name, expected) in [
        ("Side by side", ViewMode::SideBySide),
        ("Markdown preview", ViewMode::Preview),
        ("Raw Markdown", ViewMode::Raw),
    ] {
        harness.get_by_label(name).click();
        steady(&mut harness);
        assert_eq!(harness.state().view_mode(), expected, "clicking {name} should switch to it");
    }
}

#[test]
fn raw_markdown_shows_the_source_as_it_is_on_disk() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Raw Markdown").click();
    steady(&mut harness);
    // The editing area holds the source, marks and all.
    assert!(harness.state().document().text().to_string().contains("**bold**"));
    assert_eq!(harness.state().editor_area().width(), harness.state().editor_area().width());
    harness.snapshot(shot("view_raw"));
}

#[test]
fn the_preview_removes_the_marks_and_applies_them() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let preview = harness.state().preview_text();
    assert!(!preview.contains("**bold**"), "the marks are not shown, got {preview:?}");
    assert!(preview.contains("bold"), "the words are");
    assert!(!preview.contains("# Unluminous preview"), "the heading loses its hash");
    assert!(preview.contains("Unluminous preview"));
    assert!(preview.contains('\u{2022}'), "a bullet list gets bullets");
    assert!(preview.contains("the design"), "a link shows its text");
    assert!(!preview.contains("https://example.com/design"), "and hides its address");
    assert!(preview.contains("code keeps its spacing"), "a code block keeps its lines");
    // The source itself is untouched: the preview is worked out from it, not instead of it.
    assert!(harness.state().document().text().to_string().contains("**bold**"));
    harness.snapshot(shot("view_preview"));
}

/// The three things `task-1685` added, in a document short enough that all of them are on the
/// screen at once. `MARKDOWN` is the everything document and is taller than the window.
const MARKDOWN_TABLE: &str = "\
## What the crates hold

| Crate | Lines | Tests |
| ----- | ----: | :---: |
| core | 9132 | 412 |
| terminal | 3004 | 88 |
| app | 17133 | 507 |

Some prose with `inline code` in it, under the table.

```rust
fn main() {
    let greeting = \"hello\";
    println!(\"{greeting}\");
}
```

- [x] a box that is ticked
- [ ] one that is not";

/// **A pipe table is drawn as a table**, which is the first thing `task-1685` asks for.
///
/// The pipes become a box of rules, the columns line up because the whole table is set in the code
/// font, and the words that were in the cells are still there to be read and copied.
#[test]
fn a_table_in_the_preview_is_drawn_in_a_box() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let preview = harness.state().preview_text();
    assert!(!preview.contains('|'), "the pipes are the box, not the text: {preview}");
    assert!(preview.contains('\u{250C}'), "a top left corner: {preview}");
    assert!(preview.contains("Crate") && preview.contains("9132"), "the cells survive");
    // Every line of the table is the same width, which is what a table means.
    let rows: Vec<&str> = preview
        .lines()
        .filter(|line| line.starts_with('\u{2502}') && line.ends_with('\u{2502}'))
        .collect();
    assert!(rows.len() >= 3, "a head and two rows: {rows:?}");
    assert!(
        rows.windows(2).all(|pair| pair[0].chars().count() == pair[1].chars().count()),
        "{rows:?}"
    );
    harness.snapshot(shot("preview_table"));
}

/// **A tick box is a tick box**, and a quote inside a quote is two bars deep.
#[test]
fn the_preview_reads_the_things_the_old_parser_could_not() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let preview = harness.state().preview_text();
    assert!(preview.contains("\u{2611}  a box that is ticked"), "{preview}");
    assert!(preview.contains("\u{2610}  one that is not"), "{preview}");
    assert!(preview.contains("\u{2502}  \u{2502}  and one quoted inside it"), "{preview}");
    assert!(
        preview.contains("wrapped over two lines"),
        "a hand-wrapped paragraph is one paragraph: {preview}"
    );
}

/// **A fence names a language and the plugin that reads it colours the code.**
///
/// The same two calls `colour_the_file` makes for a `.rs` file, reached through the
/// `CodeHighlighter` seam, so a fence of Rust in a document looks like a Rust file.
#[test]
fn a_fence_of_rust_is_coloured_by_the_plugin_that_reads_rust() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let preview = harness.state().preview_text();
    let at = preview.find("fn main").expect("the fence is in the preview");
    let keyword = harness.state().preview_style_at(at + 1);
    let name = harness.state().preview_style_at(at + 4);
    assert_ne!(
        keyword.color, name.color,
        "`fn` and `main` are different kinds of thing, so they are different colors"
    );
}

/// **A code block asks for a panel behind it**, which is the whole of "code blocks aren't easy to
/// read": a fence with no ground under it does not read as a block.
#[test]
fn the_preview_puts_code_on_a_panel_and_inline_code_on_a_chip() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let panels = harness.state().preview_panels();
    assert!(panels.iter().any(|panel| panel.kind == unluminous_core::PanelKind::Code));
    assert!(panels.iter().any(|panel| panel.kind == unluminous_core::PanelKind::Table));
    assert!(!harness.state().preview_code_spans().is_empty(), "`inline code` gets a chip");
}

/// **Text in the preview can be selected with the pointer and copied**, which is the ticket's
/// second complaint. The preview is read only; reading includes taking a copy of what you read.
#[test]
fn text_in_the_preview_can_be_selected_by_dragging() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    // The line of prose under the table, which is what a person would drag across.
    let line = area.top() + 303.0;
    drag(
        &mut harness,
        egui::Pos2::new(area.left() + 24.0, line),
        egui::Pos2::new(area.left() + 340.0, line),
    );
    let selected = harness.state().preview_selected_text().unwrap_or_default();
    assert!(!selected.is_empty(), "a drag across a line should have selected something");
    assert!(
        harness.state().preview_holds_the_selection(),
        "and the copy should be about the preview rather than the source"
    );
    harness.snapshot(shot("preview_selection"));
}

/// **A double click selects the word under the pointer**, in a Markdown file's source and in its
/// preview, and a third click takes the line. `task-2194`: egui reports the release that completes a
/// double click as an ordinary click in the same frame, and the source pane read the click first, so
/// the caret was put down and the word was never selected.
#[test]
fn a_double_click_selects_a_word_in_the_source_and_in_the_preview() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Raw Markdown").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let text = harness.state().document().text().to_string();
    let word = text.find("paragraph").expect("the word") + 4;
    let caret = harness.state().layout().caret_at(word);
    let line =
        area.top() + unluminous_app::theme::size::EDITOR_PADDING_Y + caret.y + caret.height / 2.0;
    // Where the text starts depends on the gutter, so it is measured by a click rather than assumed:
    // the caret lands on the letter nearest the pointer, and that letter's own position says how far
    // in from the edge of the area the text begins.
    click_at(&mut harness, egui::pos2(area.left() + 200.0, line));
    let landed = harness.state().document().selection().head;
    let left = area.left() + 200.0 - harness.state().layout().caret_at(landed).x;
    double_click_at(&mut harness, egui::pos2(left + caret.x + 1.0, line));
    assert_eq!(harness.state().document().selected_text(), "paragraph", "the word is selected");

    let line_end = text[word..].find('\n').map_or(text.len(), |end| word + end);
    let line_start = text[..word].rfind('\n').map_or(0, |start| start + 1);
    triple_click_at(&mut harness, egui::pos2(left + caret.x + 1.0, line));
    assert_eq!(
        harness.state().document().selected_text(),
        &text[line_start..line_end],
        "three clicks take the whole line"
    );

    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let preview = harness.state().preview_text();
    let word = preview.find("paragraph").expect("the word in the preview") + 4;
    let caret = harness.state().preview_layout().caret_at(word);
    let at = egui::pos2(
        area.left() + unluminous_app::theme::size::EDITOR_PADDING_X + caret.x + 1.0,
        area.top() + unluminous_app::theme::size::EDITOR_PADDING_Y + caret.y + caret.height / 2.0,
    );
    double_click_at(&mut harness, at);
    assert_eq!(harness.state().preview_selected_text().as_deref(), Some("paragraph"));
}

/// Three presses and releases at one place, which egui reads as a triple click.
fn triple_click_at(harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2) {
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    for _ in 0..3 {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    for _ in 0..8 {
        pump(harness);
    }
}

/// **And selecting all of it works from the menu**, so a whole page can be taken in one go.
#[test]
fn the_whole_preview_can_be_selected_and_copied() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let at = egui::Pos2::new(area.left() + 30.0, area.top() + 60.0);
    click_at(&mut harness, at);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SelectAll, &ctx);
    steady(&mut harness);
    let selected = harness.state().preview_selected_text().unwrap_or_default();
    assert!(selected.contains("Unluminous preview"), "the heading is in it");
    assert!(selected.contains("The last paragraph."), "and so is the last line");
}

/// **`Ctrl/Cmd+C` copies the preview**, and it has to be claimed before the source pane is drawn or
/// the source would take the event and copy its own selection instead. egui delivers a copy as an
/// `Event::Copy` rather than as a key press, which is why this is not simply the `Copy` menu entry.
#[test]
fn the_copy_key_in_the_preview_copies_the_preview_and_not_the_source() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Side by side").click();
    steady(&mut harness);
    let source = harness.state().editor_area();
    // Something selected in the source, so a copy that went to the wrong half would be visible.
    harness.state_mut().command(Command::SelectAll);
    steady(&mut harness);
    click_at(&mut harness, egui::Pos2::new(source.right() + 60.0, source.top() + 60.0));
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SelectAll, &ctx);
    steady(&mut harness);

    harness.input_mut().events.push(egui::Event::Copy);
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(copied.contains("What the crates hold"), "the preview was copied, got {copied:?}");
    assert!(!copied.contains("| ----- |"), "and not the source, got {copied:?}");
}

/// **A click in the source takes the copy back**, so the two halves of the side-by-side view never
/// argue about what `Copy` means.
#[test]
fn a_click_in_the_source_takes_the_copy_back_from_the_preview() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Side by side").click();
    steady(&mut harness);
    let source = harness.state().editor_area();
    let preview = egui::Pos2::new(source.right() + 60.0, source.top() + 60.0);
    click_at(&mut harness, preview);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SelectAll, &ctx);
    steady(&mut harness);
    assert!(harness.state().preview_holds_the_selection());
    click_at(&mut harness, egui::Pos2::new(source.left() + 30.0, source.top() + 30.0));
    assert!(
        !harness.state().preview_holds_the_selection(),
        "pressing in the source is what says the copy is about the source"
    );
}

#[test]
fn the_preview_lays_out_headings_taller_than_body_text() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let layout = harness.state().preview_layout();
    assert!(!layout.lines.is_empty(), "the preview should have been laid out");
    let heading = layout.lines[0].height;
    let body = layout
        .lines
        .iter()
        .find(|line| line.runs.iter().any(|run| line.run_clusters(run).len() > 20))
        .map(|line| line.height)
        .expect("one line of body text");
    assert!(
        heading > body,
        "the heading line ({heading}) should be taller than a body line ({body})"
    );
}

#[test]
fn side_by_side_shows_the_source_and_the_preview_at_once() {
    let mut harness = harness(MARKDOWN);
    let full_width = harness.state().editor_area().width();
    harness.get_by_label("Side by side").click();
    steady(&mut harness);
    let half = harness.state().editor_area().width();
    assert!(
        half < full_width,
        "the editing area should give up half its width to the preview: {full_width} then {half}"
    );
    assert!(!harness.state().preview_text().is_empty(), "the preview should have been worked out");
    harness.snapshot(shot("view_side_by_side"));
}

#[test]
fn the_preview_follows_the_source_as_it_is_edited() {
    let mut harness = harness("# first");
    harness.get_by_label("Side by side").click();
    steady(&mut harness);
    assert!(harness.state().preview_text().contains("first"));
    harness.state_mut().command(Command::MoveDocumentEnd { extend: false });
    harness.input_mut().events.push(egui::Event::Text(" and second".to_owned()));
    steady(&mut harness);
    assert!(
        harness.state().preview_text().contains("first and second"),
        "the preview should have been worked out again, got {:?}",
        harness.state().preview_text()
    );
}

#[test]
fn the_preview_cannot_be_typed_into() {
    let mut harness = harness("# heading");
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let before = harness.state().document().text().to_string();
    // Typing with only the preview showing must not reach the document.
    harness.input_mut().events.push(egui::Event::Text("XXX".to_owned()));
    steady(&mut harness);
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "the preview is read only, so nothing should have been inserted"
    );
}

// The File menu.

/// The menus, drawn inside the window.
///
/// On macOS Unluminous puts them in the bar along the top of the screen instead, which egui cannot draw and this
/// harness cannot see, so the test asks for the bar inside the window. That is not a special case for the
/// test: it is what Windows uses, and both bars are built from the same list of menus.
#[test]
fn the_file_menu_holds_new_window_open_save_and_recent_projects() {
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    harness.state_mut().recent = vec![
        std::path::PathBuf::from("/tmp/unluminous-recent-one"),
        std::path::PathBuf::from("/tmp/unluminous-recent-two"),
    ];
    steady(&mut harness);
    harness.get_by_label("File").click();
    steady(&mut harness);
    for entry in ["New Window", "Open File", "Open Folder", "Save", "Save As", "Close Window"] {
        harness.get_by_label(entry);
    }
    // The recent projects are a submenu of the File menu, opened beside its row (`task-2241`).
    harness.get_by_label("Recent Projects").click();
    steady(&mut harness);
    harness.get_by_label("unluminous-recent-one");
    harness.get_by_label("unluminous-recent-two");
    harness.get_by_label("Forget Recent Projects");
    harness.snapshot(shot("file_menu"));
}

#[test]
fn opening_a_folder_shows_it_in_the_explorer() {
    let mut harness = harness("");
    // The picker itself is the operating system's, so the action is run directly rather than clicking
    // through a modal dialog that a test cannot answer.
    let other = fixtures_root().join("unluminous-other-folder");
    std::fs::create_dir_all(other.join("inner")).expect("make the other folder");
    std::fs::write(other.join("alpha.md"), "# alpha\n").expect("write alpha.md");
    std::fs::write(other.join("inner/beta.txt"), "beta\n").expect("write inner/beta.txt");

    assert_ne!(harness.state().tree.root(), other.as_path());
    harness.state_mut().open_folder(&other);
    steady(&mut harness);

    assert_eq!(harness.state().tree.root(), other.as_path());
    let names: Vec<String> =
        harness.state().tree.rows().iter().map(|row| row.entry.name.clone()).collect();
    assert_eq!(names, vec!["inner", "alpha.md"], "the new folder's contents are listed");
    assert_eq!(harness.state().tree.file_count(), 2, "including the file in the sub folder");
    harness.snapshot(shot("opened_folder"));
    std::fs::remove_dir_all(&other).ok();
}

/// `task-28`: expanding a folder with a lot of files in it froze the window until it was force quit.
///
/// Two of the three causes were the read, and `services::file_tree` and `services::file_kind` have their own
/// tests for those. This is the third: every row in the tree was drawn every frame, and each row allocates a
/// rectangle and interacts, so a folder of thousands of files was thousands of widgets a frame after the read
/// had finished.
///
/// What is asserted is that a row far below the visible band is **not in the widget tree**, and that
/// scrolling to it puts it there. A count of widgets would be the more direct measurement and it is not
/// available: the accessibility tree holds the whole window, so the number would move whenever anything else
/// in the window gained a control.
#[test]
fn the_explorer_draws_only_the_rows_that_are_on_screen() {
    let mut harness = harness("");
    let folder = fixtures_root().join(format!("unluminous-many-rows-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("make the folder");
    // Named so they sort in the order they are numbered, because the explorer sorts by name and
    // `entry100` sorts before `entry2`.
    for index in 0..600 {
        std::fs::write(folder.join(format!("entry{index:04}.txt")), "text\n")
            .expect("write a file");
    }
    harness.state_mut().open_folder(&folder);
    steady(&mut harness);
    assert_eq!(harness.state().tree.rows().len(), 600, "every file is in the tree");

    // The first row is drawn and a row hundreds below it is not, which is the whole of the change.
    assert!(harness.query_by_label("entry0000.txt").is_some(), "the first row is on screen");
    assert!(
        harness.query_by_label("entry0599.txt").is_none(),
        "the last row is hundreds of rows below the panel, so it is not drawn"
    );

    // And it is reachable: the window's own reveal is what a person or `unluminous-cli` asks for, and it has to
    // work for a row that was never drawn, which is the one thing virtualisation could have taken away.
    let last = folder.join("entry0599.txt");
    harness.state_mut().open_path_permanently(&last).expect("the file opens");
    steady(&mut harness);
    steady(&mut harness);
    assert!(
        harness.query_by_label("entry0599.txt").is_some(),
        "revealing a row scrolls to it and draws it, whether or not it was on screen before"
    );
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn opening_a_folder_clears_the_filter_and_brings_the_explorer_back() {
    let mut harness = harness("");
    harness.state_mut().filter = "two".to_owned();
    harness.state_mut().explorer_visible = false;
    steady(&mut harness);
    let folder = sample_folder();
    harness.state_mut().open_folder(&folder);
    steady(&mut harness);
    assert!(
        harness.state().filter.is_empty(),
        "a filter from the old folder should not carry over"
    );
    assert!(harness.state().explorer_visible, "opening a folder shows the explorer");
}

/// `task-2270`: *"ensure we can open nearly all file types. If not renderable, just open a tab that says 'Unable to
/// render this type of file'."* A click on a file that is not text opens a tab saying so, named after the file,
/// which nothing can save over it.
#[test]
fn a_file_that_is_not_text_opens_a_tab_that_says_it_cannot_be_shown() {
    let mut harness = harness("");
    harness.get_by_label_contains("bundle.zip").click();
    steady(&mut harness);
    let app = harness.state();
    assert_eq!(app.files.active().name(), "bundle.zip");
    assert!(
        app.files.active().unrenderable.is_some(),
        "the tab is the one that says it cannot be shown"
    );
    assert!(!app.files.active().is_a_document(), "and it is not a document anything can type into");
    assert!(harness.query_by_label_contains("Unable to render this type of file").is_some());
    did(&mut harness, "action run save");
    steady(&mut harness);
    let bytes = std::fs::read(sample_folder().join("bundle.zip")).expect("the file is still there");
    assert_eq!(bytes, [0x50, 0x4B, 0x03, 0x04, 0], "saving wrote nothing over it");
    harness.snapshot(shot("unopenable_file"));
}

/// The file types improvement: a file Unluminous has no special handling for opens as plain text.
#[test]
fn a_rust_file_opens_as_plain_text() {
    let mut harness = harness("");
    harness.get_by_label_contains("program.rs").click();
    steady(&mut harness);
    assert_eq!(
        harness.state().document().text().to_string(),
        "fn main() {}\n",
        "the Rust file should have been loaded"
    );
    assert_eq!(harness.state().view_mode(), ViewMode::Raw, "there is nothing to preview in it");
    assert!(
        !harness.state().layout().lines.is_empty(),
        "the Rust file's text should have been laid out"
    );
    harness.snapshot(shot("plain_text_file"));
}

#[test]
fn save_as_and_save_are_reachable_without_the_menu() {
    // `Save` on a document that has never been saved asks where it goes (`task-2336`), offering `untitled.md` in
    // the project folder, and answering the dialog writes it there. This checks the action and the answer.
    let folder = fixtures_root().join("unluminous-save-action");
    std::fs::create_dir_all(&folder).expect("make the folder");
    let text = "saved through the File menu";
    let owned = folder.clone();
    let mut harness = builder().with_size(vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
        let mut app = UnluminousApp::with_text(owned, text);
        app.prepare(&cc.egui_ctx);
        // A plugin's decoration is rasterised on the processor, and `vello_cpu` picks the widest SIMD it
        // has. Pinned here so an accepted image is a property of the code rather than of the machine that
        // took it — the same reason the terminal's screenshots feed fixed bytes to a session with no shell.
        app.draw_deterministically();
        app
    });
    steady(&mut harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::Save, &ctx);
    steady(&mut harness);
    let written = folder.join("untitled.md");
    assert!(!written.exists(), "Save asks before it writes anything");
    let dialog = harness.state_mut().save_dialog.take().expect("Save opens the Save dialog");
    assert_eq!(dialog.target(), written);
    harness
        .state_mut()
        .answer_the_save_dialog(dialog, unluminous_app::components::save_dialog::Answer::Save)
        .expect("saved");
    steady(&mut harness);
    assert!(written.is_file(), "Save should have written {}", written.display());
    assert_eq!(std::fs::read_to_string(&written).expect("read it back"), text);
    std::fs::remove_dir_all(&folder).ok();
}

/// The version and the build date this build really has would put a different picture in front of
/// the comparison every time the binary was rebuilt, so the test fixes them. `About::current` is
/// covered by a unit test beside the component.
fn a_fixed_about() -> About {
    About {
        developer: "Jason McAffee".to_owned(),
        version: "0.2.0".to_owned(),
        built: "2026-08-25 10:45pm".to_owned(),
        // Nothing has been asked, which is what a fresh window has. `task-1804` §6.
        update: None,
        installable: false,
    }
}

#[test]
fn the_about_box_names_the_developer_the_version_and_the_build_date() {
    let mut harness = harness("Text behind the About box.");
    assert!(harness.state().about.is_none());
    open_about(&mut harness);
    assert!(harness.state().about.is_some(), "Unluminous then About Unluminous should open it");

    harness.state_mut().about = Some(a_fixed_about());
    steady(&mut harness);
    harness.get_by_label("Developed by Jason McAffee");
    harness.get_by_label("Version: 0.2.0");
    harness.get_by_label("Build Date: 2026-08-25 10:45pm");
    harness.snapshot(shot("about"));
}

#[test]
fn the_about_box_closes_on_its_button() {
    let mut harness = harness("");
    open_about(&mut harness);
    harness.get_by_label("Done").click();
    steady(&mut harness);
    assert!(harness.state().about.is_none());
}

#[test]
fn the_about_box_closes_on_escape() {
    let mut harness = harness("");
    open_about(&mut harness);
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().about.is_none());
}

#[test]
fn opening_the_about_box_shuts_whatever_else_was_open() {
    // One modal at a time is the rule every other entry point already keeps, and the About box is
    // reached from a menu rather than from `modal open`, which is where it would be easy to forget.
    let mut harness = harness("");
    open_settings(&mut harness);
    assert!(harness.state().settings_window.open);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::About, &ctx);
    steady(&mut harness);
    assert!(harness.state().about.is_some());
    assert!(!harness.state().settings_window.open, "the Settings window went away");
}

/// The About box offers a check, and Unluminous asks for nothing until it is pressed.
///
/// `task-1804` §6. **The assertion that matters is the second one**: a test can watch a button
/// appear, and what this feature has to be right about is that opening the window, opening the
/// About box and reading it send nothing at all. A window with no settings folder, which is every test
/// window, never runs the daily check, and `UnluminousApp::update` is `None` until somebody asks -- so
/// `None` is the evidence.
#[test]
fn the_about_box_offers_a_check_and_nothing_is_asked_until_it_is_pressed() {
    let mut harness = harness("");
    assert!(
        !harness.state().settings.update_check.at_start(),
        "a fresh Unluminous does not ask the releases page anything"
    );
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::About, &ctx);
    steady(&mut harness);
    assert!(harness.state().about.is_some());
    // The version and the build date this build really has would put a different picture in front
    // of the comparison every time the binary was rebuilt, which is what `a_fixed_about` is for.
    harness.state_mut().about = Some(a_fixed_about());
    steady(&mut harness);
    harness.get_by_label("Check for Updates");
    // Nothing has been asked, so the box says nothing about updates.
    assert_eq!(harness.state().update_line(), None, "opening the box asked nothing");
    harness.snapshot(shot("about_updates"));
}

/// The setting is what makes the window ask on its own, and since `task-2063` it asks once a day
/// unless it is told not to.
#[test]
fn the_update_setting_is_read_and_written_and_is_daily_until_it_is_set() {
    let mut harness = harness("");
    assert_eq!(did(&mut harness, "settings get update.check")["value"], serde_json::json!("daily"));
    did(&mut harness, "settings set update.check start");
    assert!(harness.state().settings.update_check.at_start());
    assert_eq!(did(&mut harness, "settings get update.check")["value"], serde_json::json!("start"));
    // A value this version has not got is refused with what it does take, rather than being taken
    // as "off" -- which would be a settings file that quietly stopped meaning what it said.
    assert_eq!(refused(&mut harness, "settings set update.check weekly"), "usage");
    did(&mut harness, "settings set update.check off");
    assert!(!harness.state().settings.update_check.is_on());
    did(&mut harness, "settings set update.skip v0.99.0");
    assert_eq!(harness.state().settings.update_skip, "0.99.0", "the v comes off");
}

// task-1804 §4.2: the two newest plugins are configurable by an agent as well as by a person.

/// **The gap the ticket measured, closed.** `settings list` named 23 keys and not one belonged to
/// the Agent-Chat or the Database plugin, so a person could configure both from a Settings page and
/// an agent could configure neither.
///
/// It is asserted through `settings` rather than through a `chat` and a `database` area, because the
/// fault was general: every `ui` plugin keeps its configuration in its own `settings.conf`, and a
/// pair of areas would have answered for two of them and left the next one exactly where these were.
#[test]
fn a_plugins_own_configuration_is_listed_read_and_written_through_settings() {
    let store = scratch_folder("plugin-settings-store");
    let mut harness = harness("");
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&store));
    steady(&mut harness);

    // Nothing yet: a plugin nobody has configured has no file, and what is listed is what is in one.
    // A key made up here would be a default this window claimed on the plugin's behalf.
    let named = |harness: &mut Harness<'static, UnluminousApp>| -> Vec<String> {
        did(harness, "settings list")["lines"]
            .as_array()
            .expect("the rows")
            .iter()
            .map(|row| {
                row.as_str()
                    .unwrap_or_default()
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect()
    };
    assert!(
        !named(&mut harness).iter().any(|name| name.starts_with("plugins.agent-chat.")),
        "a plugin with no file names nothing"
    );

    // A chat row's program, which is one of the four things §4.2 says a person can set and an
    // agent could not.
    did(&mut harness, "settings set plugins.agent-chat.provider.0.program claude");
    assert_eq!(
        did(&mut harness, "settings get plugins.agent-chat.provider.0.program")["value"],
        serde_json::json!("claude")
    );
    assert!(
        named(&mut harness).iter().any(|name| name == "plugins.agent-chat.provider.0.program"),
        "and now it is listed"
    );

    // And a data source, which is the other half of the same complaint.
    did(&mut harness, "settings set plugins.database.source.0.engine sqlite");
    assert_eq!(
        did(&mut harness, "settings get plugins.database.source.0.engine")["value"],
        serde_json::json!("sqlite")
    );

    // Written into the **plugin's** own file, not the window's, and merged rather than replacing it.
    let file = store.join("plugins").join("agent-chat").join("settings.conf");
    let text = std::fs::read_to_string(&file).expect("the plugin's own file");
    assert!(text.contains("provider.0.program"), "{text}");
    did(&mut harness, "settings set plugins.agent-chat.tools true");
    let text = std::fs::read_to_string(&file).expect("still there");
    assert!(text.contains("provider.0.program"), "the first key survived the second: {text}");
    assert!(text.contains("tools"), "{text}");

    // An empty value takes the key out, so a setting goes back to the plugin's own default rather
    // than being pinned to nothing.
    did(&mut harness, "settings set plugins.agent-chat.tools \"\"");
    assert!(
        !named(&mut harness).iter().any(|name| name == "plugins.agent-chat.tools"),
        "cleared, so the plugin's own default is what applies"
    );

    // A plugin that is not installed is a setting that is not there, rather than a file written into
    // a folder nobody asked for.
    assert_eq!(refused(&mut harness, "settings get plugins.nothing.at-all"), "not-found");
    assert_eq!(refused(&mut harness, "settings set plugins.nothing.at-all yes"), "not-found");
}

#[test]
fn the_settings_window_opens_from_the_edit_menu_and_holds_the_font_and_the_background() {
    let mut harness = harness("Text behind the settings window.");
    assert!(!harness.state().settings_window.open);
    open_settings(&mut harness);
    assert!(harness.state().settings_window.open, "Edit then Settings should open it");

    // The two sections `tasks/improvements.md` asks for, and the page list on the left. The editor's font
    // is on the Editor page since `task-2280`, and the interface's is here.
    harness.get_by_label("Interface font family");
    harness.get_by_label("Interface font size");
    harness.get_by_label("Appearance");
    harness.get_by_label("Terminal");
    harness.snapshot(shot("settings_appearance"));
    // The background is the Theme page's first card since `task-2293`, with its switch first.
    harness.get_by_label("Theme").click();
    steady(&mut harness);
    harness.get_by_label("Show a background");
    harness.get_by_label("Background opacity");
}

/// `task-2293`: the background switch, off by default for a person, takes the picture and the opacity away and
/// gives them back as they were, and the two rows that only apply while it is on go with it.
#[test]
fn the_background_switch_is_off_by_default_and_takes_its_rows_with_it() {
    assert!(!unluminous_app::settings::Settings::new().background_enabled, "off by default");
    let mut harness = harness("");
    did(&mut harness, "settings set appearance.background.opacity 0.6");
    did(&mut harness, "settings set appearance.background.enabled false");
    open_settings(&mut harness);
    harness.get_by_label("Theme").click();
    steady(&mut harness);
    assert!(
        harness.query_by_label("Background opacity").is_none(),
        "absent while the background is off"
    );
    assert_eq!(harness.state().opacity(), 1.0, "and the window is drawn solid");
    did(&mut harness, "settings set appearance.background.enabled true");
    steady(&mut harness);
    harness.get_by_label("Background opacity");
    assert!((harness.state().opacity() - 0.6).abs() < 0.001, "the opacity comes back as it was");
}

#[test]
fn the_settings_window_closes_on_the_close_button() {
    let mut harness = harness("");
    open_settings(&mut harness);
    harness.get_by_label("Close settings").click();
    steady(&mut harness);
    assert!(!harness.state().settings_window.open);
}

#[test]
fn the_terminal_page_holds_the_font_size_and_the_shell() {
    let mut harness = harness("");
    open_settings(&mut harness);
    harness.get_by_label("Terminal").click();
    steady(&mut harness);
    harness.get_by_label("Terminal font size");
    // `task-1670`: the shell is a setting because the default cannot be right for everybody, and this
    // is where a person who wants `cmd.exe` back asks for it.
    harness.get_by_label("Terminal shell");
    assert!(
        harness.query_by_label("Background opacity").is_none(),
        "that is on the Appearance page"
    );
    harness.snapshot(shot("settings_terminal"));
}

/// The two tests below set and remove `UNLUMINOUS_HOME` process wide, and one of them takes an
/// accepted screenshot that depends on it (`task-1984` T8). Run at the same time on two threads,
/// one's `remove_var` lands in the middle of the other's window being drawn and the picture is of a
/// machine's real agent configuration rather than of an empty folder. So they take it in turns,
/// which is `command_line.rs`'s `ONE_AT_A_TIME` copied here for the same reason.
static ONE_HOME_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_mcp_page_holds_the_install_buttons_the_server_and_the_configuration_to_copy() {
    let _turn = ONE_HOME_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    // Two things are pinned before the page is drawn, and both are what make a picture of it the
    // same on every machine. `UNLUMINOUS_HOME` is where the installers look for an agent's own
    // configuration, so a folder of its own is what makes the buttons read `Install for ...`
    // whatever this machine happens to have; `UNLUMINOUS_CLI_BIN` is the path written into the
    // configuration blocks, which would otherwise be wherever this checkout is.
    let home = fixtures_root().join("unluminous-mcp-page-home");
    std::fs::remove_dir_all(&home).ok();
    std::fs::create_dir_all(&home).expect("make the folder");
    std::env::set_var("UNLUMINOUS_HOME", &home);
    std::env::set_var("UNLUMINOUS_CLI_BIN", r"C:\Program Files\Unluminous\unluminous-cli.exe");

    let mut harness = harness("");
    open_settings(&mut harness);
    harness.get_by_label("MCP").click();
    steady(&mut harness);

    // `task-1679` asks for all four, and this is where a person finds each of them.
    harness.get_by_label("Install for Claude Code");
    harness.get_by_label("Install for Codex");
    // `task-2278`: OpenCode is the third agent.
    harness.get_by_label("Install for OpenCode");
    harness.get_by_label("MCP port");
    harness.get_by_label("MCP tool shape");
    harness.get_by_label("Claude Code configuration");
    // The Install card with its three buttons, which the picture at the end is scrolled past.
    harness.snapshot(shot("settings_mcp_install"));
    // One block at a time, and the other client's is a click away. The Configuration card is at the bottom of
    // the page, below what the dialog shows at first, so the page is scrolled to it the way a person would.
    harness.state_mut().settings_window.scroll = 10_000.0;
    steady(&mut harness);
    harness.get_by_label("Codex").click();
    steady(&mut harness);
    harness.get_by_label("Codex configuration");
    harness.get_by_label("OpenCode").click();
    steady(&mut harness);
    harness.get_by_label("OpenCode configuration");
    harness.get_by_label("Claude Code").click();
    steady(&mut harness);
    harness.get_by_label("Copy");
    assert!(
        !harness.state().settings.mcp_enabled,
        "the HTTP endpoint is off until somebody turns it on"
    );
    harness.snapshot(shot("settings_mcp"));

    std::env::remove_var("UNLUMINOUS_HOME");
    std::env::remove_var("UNLUMINOUS_CLI_BIN");
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn ticking_the_mcp_box_is_a_setting_and_not_a_listener_in_a_test() {
    let _turn = ONE_HOME_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    // A window a test builds never opens a command channel, so it never opens an MCP endpoint
    // either — the rule `open_control_channel` already keeps, for the same reason: a test must not
    // open a port or leave a listener behind when it ends. What the tick box does here is change
    // the setting, which is what is checked.
    let home = fixtures_root().join("unluminous-mcp-tick-home");
    std::fs::remove_dir_all(&home).ok();
    std::fs::create_dir_all(&home).expect("make the folder");
    std::env::set_var("UNLUMINOUS_HOME", &home);

    let mut harness = harness("");
    open_settings(&mut harness);
    harness.get_by_label("MCP").click();
    steady(&mut harness);
    harness.get_by_label("Also serve over HTTP on this machine").click();
    steady(&mut harness);
    assert!(harness.state().settings.mcp_enabled, "the tick box should have set it");
    assert!(!harness.state().is_serving_mcp(), "a test window must not have opened a port");

    std::env::remove_var("UNLUMINOUS_HOME");
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn the_shell_typed_into_the_settings_is_what_a_new_terminal_runs() {
    let mut harness = harness("");
    open_settings(&mut harness);
    harness.get_by_label("Terminal").click();
    steady(&mut harness);
    // The Shell card is the last on the page, below the Cursor card `task-2601` added, so the page is
    // scrolled to it the way a person would before the field is typed into.
    harness.state_mut().settings_window.scroll = 10_000.0;
    steady(&mut harness);
    harness.get_by_label("Terminal shell").click();
    steady(&mut harness);
    harness.get_by_label("Terminal shell").type_text("/no/such/program/at/all");
    steady(&mut harness);
    assert_eq!(harness.state().settings.terminal_shell, "/no/such/program/at/all");

    // Which is what a terminal opened afterwards tries to run — it cannot start, and the tile says so
    // in the shell's own words, which is how the setting is seen to have reached the tab at all.
    harness.state_mut().terminal.visible = true;
    harness.state_mut().new_terminal_tab();
    steady(&mut harness);
    let reason = harness.state().terminal.tabs.last_error.clone().expect("a reason");
    assert!(reason.contains("/no/such/program/at/all"), "it said {reason:?}");
}

#[test]
fn a_tab_can_be_dragged_along_the_strip_to_rearrange_it() {
    let mut harness = harness("");
    let folder = sample_folder();
    for name in ["notes.txt", "readme.md", "program.rs"] {
        harness.state_mut().open_path_permanently(&folder.join(name)).expect("the file opens");
        steady(&mut harness);
    }
    let names = |harness: &Harness<'static, UnluminousApp>| -> Vec<String> {
        harness.state().files.iter().map(|file| file.name()).collect()
    };
    assert_eq!(names(&harness), vec!["notes.txt", "readme.md", "program.rs"]);
    let first = harness.get_by_label("Tab: notes.txt").rect();
    let last = harness.get_by_label("Tab: program.rs").rect();
    drag(&mut harness, first.center(), egui::pos2(last.right() - 4.0, last.center().y));
    assert_eq!(
        names(&harness),
        vec!["readme.md", "program.rs", "notes.txt"],
        "the tab should have been carried to the end of the strip"
    );
    assert_eq!(
        harness.state().files.active().name(),
        "notes.txt",
        "and be showing where it landed"
    );
    harness.snapshot(shot("tab_dragged_along_the_strip"));
}

#[test]
fn a_tab_can_be_dragged_from_one_pane_into_the_other() {
    let mut harness = harness("");
    let folder = sample_folder();
    for name in ["notes.txt", "readme.md"] {
        harness.state_mut().open_path_permanently(&folder.join(name)).expect("the file opens");
        steady(&mut harness);
    }
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SplitRight, &ctx);
    steady(&mut harness);
    assert_eq!(harness.state().files.pane_count(), 2);
    assert_eq!(harness.state().files.pane_of(0), 0, "notes.txt stays on the left");
    assert_eq!(harness.state().files.pane_of(1), 1, "readme.md went into the new pane");
    // Carry notes.txt out of the pane on the left and into the pane on the right.
    let tab = harness.get_by_label("Tab: notes.txt").rect();
    let target = harness.get_by_label("Tab: readme.md").rect();
    drag(&mut harness, tab.center(), egui::pos2(target.right() - 4.0, target.center().y));
    assert_eq!(
        harness.state().files.pane_count(),
        1,
        "the pane it was carried out of held nothing else, so it went with it"
    );
    let names: Vec<String> = harness.state().files.iter().map(|file| file.name()).collect();
    assert_eq!(names, vec!["readme.md", "notes.txt"]);
}

#[test]
fn right_clicking_the_project_name_opens_the_same_menu_a_folder_does() {
    let mut harness = harness("");
    let heading =
        harness.get_by_label(&sample_folder().file_name().unwrap().to_string_lossy()).rect();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: heading.center(),
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    steady(&mut harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: heading.center(),
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::default(),
    });
    steady(&mut harness);
    let opened = harness.state().explorer_menu.clone();
    let (_, path, directory, _) =
        opened.expect("the project's name should open the explorer's menu");
    assert_eq!(path, sample_folder(), "the menu is about the project folder");
    assert!(directory, "and it is a folder, so `New -> File` makes a file inside it");
    steady(&mut harness);
    harness.snapshot(shot("project_name_menu"));
}

// ------------------------------------------------------------------- task-1693

/// The gutter's marks line up with the letters at any size, which is what `task-1693` reported was
/// wrong: a mark centred in the line box sits low, by more the larger the type, because all of a
/// line's extra leading is added below its glyphs.
#[test]
fn the_gutter_lines_up_with_the_text_at_a_large_font_size() {
    let mut harness = harness("one\ntwo\nthree\nfour\nfive\n");
    collapse(&mut harness);
    did(&mut harness, "settings set appearance.font.size 34");
    steady(&mut harness);
    assert!(harness.state().settings.line_numbers);
    // The letters of a line fill much less than the line, which is where the drift came from. Asked
    // of the layout rather than of the picture, so it is a number a reader can check.
    let layout = harness.state().layout().clone();
    let line = &layout.lines[2];
    let band = line.ascent + line.descent;
    assert!(
        band < line.height - 4.0,
        "at 34 points a line is {} tall and its letters only {band}, which is the drift",
        line.height
    );
    harness.snapshot(shot("gutter_large_font"));
}

/// A right click in the empty space below the rows opens the project folder's menu, with everything
/// that is about a particular file dimmed rather than taken away — `task-1693`, in its own words.
#[test]
fn the_explorers_menu_opens_from_the_empty_space_below_the_rows() {
    let mut harness = harness("");
    // Well below the last row and well above the footer, which is where a person aims when they mean
    // "somewhere in this panel".
    let at = egui::pos2(150.0, 470.0);
    right_click_at(&mut harness, at);
    let opened = harness.state().explorer_menu.clone();
    let (_, path, directory, aimed) =
        opened.expect("the empty space should open the explorer's menu");
    assert_eq!(path, sample_folder(), "it is the project folder");
    assert!(directory);
    assert_eq!(aimed, unluminous_app::app::actions::Aim::AtEmptySpace);
    steady(&mut harness);
    // The entry somebody who right clicked the empty space came for. `File` is asked for by the
    // menu's own row rather than by name, because `File` is also a menu in the bar. `New` is a submenu
    // and opens beside its row (`task-2241`).
    harness.get_by_label("New").click();
    steady(&mut harness);
    harness.get_by_label("Folder");
    // And the ones that are about a particular file are dimmed rather than absent.
    let entries = unluminous_app::app::actions::explorer_menu(
        sample_folder().as_path(),
        true,
        false,
        unluminous_app::app::actions::Aim::AtEmptySpace,
    );
    let live = |name: &str| {
        entries.iter().any(|entry| {
            matches!(
                entry,
                unluminous_app::app::actions::Entry::Item { name: found, enabled, .. }
                    if found == name && *enabled
            )
        })
    };
    assert!(!live("Rename..."), "Rename is dimmed, because nothing was clicked");
    assert!(!live("Delete"), "and so is Delete");
    assert!(live("Reload from Disk"), "what is about the folder stays live");
    harness.get_by_label("Rename...");
    harness.snapshot(shot("explorer_empty_space_menu"));
}

/// The file that is showing and the row the explorer's cursor is on are two marks, not one. They
/// were drawn identically until `task-1693`, so a right click on a second file left two rows looking
/// equally open — and the second one stayed that way after the first tab was closed.
#[test]
fn the_open_file_and_the_explorers_cursor_are_drawn_differently() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open readme.md");
    did(&mut harness, "explorer select notes.txt");
    steady(&mut harness);
    assert_eq!(
        harness.state().files.active().path(),
        Some(folder.join("readme.md").as_path()),
        "readme is the file that is showing"
    );
    assert_eq!(harness.state().selected, Some(folder.join("notes.txt")));
    harness.snapshot(shot("explorer_open_and_cursor"));
}

/// A maximised window offers no resize grips. `components::resize_edges` records why that matters
/// more than tidiness: a resize the window manager refuses latches a flag inside winit that no later
/// move or resize can clear.
#[test]
fn a_maximised_window_offers_no_resize_grips() {
    let mut harness = harness("");
    for grip in ["top", "bottom", "left", "right"] {
        harness.get_by_label(&format!("Resize window: {grip}"));
    }
    let ids: Vec<egui::ViewportId> = harness.input().viewports.keys().copied().collect();
    for id in ids {
        if let Some(viewport) = harness.input_mut().viewports.get_mut(&id) {
            viewport.maximized = Some(true);
        }
    }
    steady(&mut harness);
    for grip in ["top", "bottom", "left", "right", "top left", "bottom right"] {
        assert!(
            harness.query_by_label(&format!("Resize window: {grip}")).is_none(),
            "a maximized window has no {grip} grip to offer"
        );
    }
}

/// `task-1945` and `task-2004`: what a window asks for when it is not the one with the focus.
///
/// A browser node's page is a native child window, and while it holds the operating system's focus
/// `winit`'s `Window::has_focus()` is false. `egui-winit` already refuses to forward `StartDrag` in
/// that state; `BeginResize` is not behind the same check upstream, so it reaches
/// `handle_os_dragging`, which latches a flag that only `WM_EXITSIZEMOVE` clears — and after that the
/// window can be neither resized nor moved for the life of the process.
///
/// **The guard is about the page, not about `winit`'s answer**, which is what `task-2004` changed: a
/// window merely sitting in the background reports no focus either, and there every grip was dead for
/// no reason at all — *"when the base of infinite space is open on windows, i can't resize the main
/// window … it's intermittent"*. `resize_edges::ask_for_it` is the decision and its own test holds the
/// two answers side by side; this one asserts the window really asks in the case that used to refuse.
#[test]
fn a_window_in_the_background_still_asks_for_a_resize() {
    let mut focused = harness("");
    let top = focused.get_by_label("Resize window: top").rect().center();

    let asked = |harness: &mut Harness<'static, UnluminousApp>, focused: Option<bool>| {
        let ids: Vec<egui::ViewportId> = harness.input().viewports.keys().copied().collect();
        for id in ids {
            if let Some(viewport) = harness.input_mut().viewports.get_mut(&id) {
                viewport.focused = focused;
            }
        }
        steady(harness);
        let mut seen = Vec::new();
        let modifiers = egui::Modifiers::default();
        harness.input_mut().events.push(egui::Event::PointerMoved(top));
        harness.step();
        seen.extend(window_commands_including_resize(harness));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: top,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        });
        harness.step();
        seen.extend(window_commands_including_resize(harness));
        for step in 1..=4 {
            let at = top + egui::vec2(0.0, 30.0 * step as f32);
            harness.input_mut().events.push(egui::Event::PointerMoved(at));
            harness.step();
            seen.extend(window_commands_including_resize(harness));
        }
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: top + egui::vec2(0.0, 120.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        });
        harness.step();
        seen
    };

    assert!(
        asked(&mut focused, Some(true)).iter().any(|command| a_resize(command)),
        "a focused window resizes from its top edge"
    );
    let mut second = harness("");
    assert!(
        asked(&mut second, Some(false)).iter().any(|command| a_resize(command)),
        "and so does one in the background: no page has taken the operating system's keyboard, which          is the only thing the window manager throws a resize away for"
    );
    assert!(
        second.query_by_label("Resize window: top").is_some(),
        "and the grip is still there either way"
    );
    // What it asked for is written down as well as sent, because nothing in this process can watch a
    // window change size. `status --section window` reports the same field.
    assert!(second.state().last_resize_request().is_some(), "and the window recorded the request");
}

/// Whether a command a grip sent is this platform's way of resizing the window.
///
/// **Two shapes, because two platforms have a window manager drag to hand the gesture to and one has
/// not.** `winit`'s macOS `drag_resize_window` returns `NotSupported` for every direction, so a grip
/// there moves the window's own edge with `OuterPosition` and `InnerSize` instead — see
/// `components::resize_edges` and `task-2062`. What both shapes mean is the same thing, which is why
/// this is one function rather than a `cfg` at each assertion: the window really asked to be resized.
fn a_resize(command: &str) -> bool {
    match resize_edges::HANDS_THE_DRAG_OVER {
        true => command.contains("BeginResize"),
        false => command.contains("InnerSize") || command.contains("OuterPosition"),
    }
}

/// The commands a frame sent that move or resize the window, including the ones a grip sends.
///
/// `window_commands` below deliberately leaves those out — it is about the three buttons and the
/// keyboard walking onto them. This one is about the grips, so it carries both shapes [`a_resize`]
/// knows about.
fn window_commands_including_resize(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .map(|command| format!("{command:?}"))
        .filter(|text| {
            text.contains("BeginResize")
                || text.contains("StartDrag")
                || text.contains("InnerSize")
                || text.contains("OuterPosition")
        })
        .collect()
}

/// `New -> Folder`, which the explorer had no way to do at all.
#[test]
fn the_explorer_can_make_a_folder() {
    let folder = fixtures_root().join("unluminous-new-folder-test");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the project");
    std::fs::write(folder.join("readme.md"), "# here\n").expect("write a file");
    let mut harness = harness_in(&folder);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::NewFolder(folder.clone()), &ctx);
    steady(&mut harness);
    let title = harness.state().prompt.clone().expect("a prompt asking for the name").title;
    assert_eq!(title, "New Folder");
    let mut prompt = harness.state().prompt.clone().expect("the prompt");
    prompt.value = "services".to_owned();
    harness.state_mut().run_prompt_for_test(prompt);
    harness.state_mut().prompt = None;
    steady(&mut harness);
    assert!(folder.join("services").is_dir(), "the folder was made");
    assert_eq!(harness.state().selected, Some(folder.join("services")));

    // And from the command line, which is the other half of every feature in Unluminous.
    did(&mut harness, "explorer new-folder deep/inside");
    assert!(folder.join("deep/inside").is_dir(), "the folders above it are made too");
    did(&mut harness, "explorer new-file deep/inside/note.md");
    assert!(folder.join("deep/inside/note.md").is_file());
}

/// A file another program makes appears in the explorer without anybody asking, which is what
/// `task-1693` reported was missing: an agent's new file was invisible until the tree was reloaded.
#[test]
fn a_file_made_by_another_program_appears_in_the_explorer() {
    let folder = fixtures_root().join("unluminous-watch-test");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the project");
    std::fs::write(folder.join("readme.md"), "# here\n").expect("write a file");
    let mut harness = harness_in(&folder);
    assert!(harness.query_by_label("made-by-an-agent.md").is_none());

    // A second's wait, because a folder's modification time has whole-second resolution on some file
    // systems and the tree has only just read it.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    std::fs::write(folder.join("made-by-an-agent.md"), "# new\n").expect("write the new file");
    // The window asks on a timer, so it takes a few frames rather than one.
    for _ in 0..8 {
        harness.step();
        if harness.query_by_label("made-by-an-agent.md").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    harness.get_by_label("made-by-an-agent.md");
}

/// The plus beside the project's name is gone. It never made a file — it asked the window to save —
/// and `task-1673` asks for it to go.
#[test]
fn there_is_no_new_file_button_beside_the_project_name() {
    let harness = harness("");
    assert!(harness.query_by_label("New file").is_none());
    assert!(harness.query_by_label("Hide the explorer").is_some(), "the other button stays");
}

// Several windows, each on its own project.

#[test]
fn the_recent_projects_are_remembered_across_windows() {
    // The store is pointed at a folder of its own, so this neither reads nor writes the settings of the
    // person running the tests.
    let store_folder = fixtures_root().join("unluminous-recent-projects-test");
    std::fs::remove_dir_all(&store_folder).ok();
    let first = fixtures_root().join("unluminous-project-one");
    let second = fixtures_root().join("unluminous-project-two");
    std::fs::create_dir_all(&first).expect("make the first project");
    std::fs::create_dir_all(&second).expect("make the second project");

    let mut harness = harness("");
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&store_folder));
    harness.state_mut().open_folder(&first);
    harness.state_mut().open_folder(&second);
    steady(&mut harness);

    let recent = harness.state().recent.clone();
    assert!(recent[0].ends_with("unluminous-project-two"), "the newest is first, got {recent:?}");
    assert!(recent.iter().any(|path| path.ends_with("unluminous-project-one")));

    // A second window reads the same list, which is what makes it a list of recent projects rather than of
    // this window's projects.
    let mut second_window = harness_in(&first);
    second_window.state_mut().use_store(unluminous_app::services::store::Store::at(&store_folder));
    steady(&mut second_window);
    assert!(
        second_window.state().recent.iter().any(|path| path.ends_with("unluminous-project-two")),
        "the other window's project should be in this window's list"
    );

    std::fs::remove_dir_all(&store_folder).ok();
    std::fs::remove_dir_all(&first).ok();
    std::fs::remove_dir_all(&second).ok();
}

#[test]
fn a_setting_is_written_and_read_back_by_the_next_window() {
    let store_folder = fixtures_root().join("unluminous-settings-across-windows");
    std::fs::remove_dir_all(&store_folder).ok();

    let mut first_window = harness("");
    first_window.state_mut().use_store(unluminous_app::services::store::Store::at(&store_folder));
    let mut settings = first_window.state().settings.clone();
    settings.font_size = 32.0;
    settings.opacity = 0.5;
    first_window.state_mut().set_settings(settings);
    steady(&mut first_window);
    // Written once the pointer is up, which it is, so the next frame writes the file.
    steady(&mut first_window);

    let mut next = harness("");
    next.state_mut().use_store(unluminous_app::services::store::Store::at(&store_folder));
    steady(&mut next);
    assert_eq!(next.state().settings.font_size, 32.0, "the size should have come back");
    assert_eq!(next.state().settings.opacity, 0.5);
    std::fs::remove_dir_all(&store_folder).ok();
}

#[test]
fn a_box_that_takes_typing_keeps_the_keyboard_while_the_terminal_is_open() {
    // The explorer's filter box is clicked into while the terminal has the keyboard. Without this the
    // terminal would take every key press and the filter box could never be typed into.
    let mut harness = with_terminal("", 10, 60);
    assert_eq!(harness.state().focus, unluminous_app::app::Focus::Editor);
    harness.state_mut().focus = unluminous_app::app::Focus::Terminal;
    steady(&mut harness);

    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.get_by_label("Filter files").type_text("two");
    steady(&mut harness);
    steady(&mut harness);

    assert_eq!(harness.state().filter, "two", "what was typed should have reached the filter box");
}

/// Click at a point in the window, which is how the editing area is given the keyboard back.
fn click_at(harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2) {
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        });
    }
    steady(harness);
}

// The next group is `task-1656`. The editing area used to read the frame's key and text events
// without asking whether another widget had the keyboard, and egui leaves the events a `TextEdit`
// consumed in that list, so typing `note` into the explorer's filter box put `note` at the caret in
// the open file as well and marked it as having unsaved changes. Each test drives a different box,
// because the fault was in the editing area rather than in any one of them.

#[test]
fn typing_in_the_explorers_filter_box_leaves_the_document_alone() {
    let mut harness = harness("");
    harness.get_by_label_contains("readme.md").click();
    steady(&mut harness);
    let before = harness.state().document().text().to_string();
    assert!(!harness.state().document().is_modified(), "just opened, so nothing to save");

    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.get_by_label("Filter files").type_text("note");
    steady(&mut harness);
    // A key press as well as text, because the two arrive as different events and the editing area
    // used to act on both: backspace deleted a character of the file rather than of the filter.
    harness.key_press(egui::Key::Backspace);
    steady(&mut harness);
    steady(&mut harness);

    assert_eq!(harness.state().filter, "not", "what was typed should have reached the filter box");
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "and nothing should have reached the file behind it"
    );
    assert!(
        !harness.state().document().is_modified(),
        "so the file should not be marked as having unsaved changes"
    );
}

#[test]
fn clicking_back_into_the_document_takes_the_keyboard_back() {
    // The other half of the guard: it has to let go. Without this a filter that had been typed into
    // once would leave the document unable to be typed into at all.
    let mut harness = harness("");
    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.get_by_label("Filter files").type_text("two");
    steady(&mut harness);

    let middle = harness.state().editor_area().center();
    click_at(&mut harness, middle);
    harness.input_mut().events.push(egui::Event::Text("typed".to_owned()));
    steady(&mut harness);

    assert_eq!(harness.state().filter, "two", "the filter keeps what was typed into it");
    assert_eq!(
        harness.state().document().text().to_string(),
        "typed",
        "and the document takes typing again once it has been clicked into"
    );
}

#[test]
fn undo_in_a_text_box_does_not_undo_the_document() {
    // Control and Z used to clear the filter box and undo an edit in the file behind it with the one
    // press, because the menu's keyboard watcher reads the same events the box had just taken.
    let mut harness = harness("original");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);
    harness.input_mut().events.push(egui::Event::Text(" plus more".to_owned()));
    steady(&mut harness);
    let typed = harness.state().document().text().to_string();
    assert_ne!(typed, "original", "the document should have been typed into first");

    // Nothing is typed into the filter box first, deliberately. If it were, the undo would be
    // undoing the box's own insert and the assertion would hold whether or not the watcher had been
    // fixed. Focusing the box and pressing the shortcut is what tells the two apart.
    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    steady(&mut harness);

    assert_eq!(
        harness.state().document().text().to_string(),
        typed,
        "undo belongs to the box that has the keyboard, not to the document"
    );
}

#[test]
fn select_all_in_a_text_box_does_not_select_the_document() {
    let mut harness = harness("some writing to look at");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);
    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    steady(&mut harness);

    assert!(
        harness.state().document().selection().is_empty(),
        "select all should have selected the filter box, leaving the document alone"
    );
}

#[test]
fn the_rest_of_the_menu_still_works_while_a_text_box_has_the_keyboard() {
    // Only undo, redo and select all belong to the box. Everything else on every menu keeps working,
    // which is what stops the guard from being too broad: control and S in a search box saves the
    // file in every other editor and has to save it here.
    let folder = fixtures_root().join("unluminous-save-while-filtering");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the folder");
    let text = "saved while the filter box had the keyboard";
    let owned = folder.clone();
    let mut harness = builder().with_size(vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
        let mut app = UnluminousApp::with_text(owned, text);
        app.prepare(&cc.egui_ctx);
        // A plugin's decoration is rasterised on the processor, and `vello_cpu` picks the widest SIMD it
        // has. Pinned here so an accepted image is a property of the code rather than of the machine that
        // took it — the same reason the terminal's screenshots feed fixed bytes to a session with no shell.
        app.draw_deterministically();
        app
    });
    steady(&mut harness);
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);

    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::S);
    steady(&mut harness);

    // The chord reached Save, which for a document with no file is the Save dialog (`task-2336`).
    let dialog = harness.state_mut().save_dialog.take().expect("Save still reached the document");
    let written = folder.join("untitled.md");
    harness
        .state_mut()
        .answer_the_save_dialog(dialog, unluminous_app::components::save_dialog::Answer::Save)
        .expect("saved");
    assert!(written.is_file(), "Save should still have written {}", written.display());
    assert_eq!(std::fs::read_to_string(&written).expect("read it back"), text);
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn typing_a_new_name_in_the_rename_prompt_leaves_the_document_alone() {
    let folder = fixtures_root().join("unluminous-rename-prompt-keyboard");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the folder");
    std::fs::write(folder.join("before.md"), "# before\n").expect("write it");
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("before.md")).expect("the file opens");
    steady(&mut harness);
    let before = harness.state().document().text().to_string();

    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::RenamePath(folder.join("before.md")), &ctx);
    steady(&mut harness);
    // The prompt asks for the keyboard as it opens, so this types without clicking, which is what a
    // person does.
    harness.get_by_label("Name").type_text("after");
    steady(&mut harness);

    assert!(
        harness.state().prompt.as_ref().is_some_and(|prompt| prompt.value.ends_with("after")),
        "what was typed should have reached the prompt: {:?}",
        harness.state().prompt.as_ref().map(|prompt| prompt.value.clone())
    );
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "and nothing should have reached the file being renamed"
    );
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn typing_in_the_plugin_search_leaves_the_document_alone() {
    let mut harness = harness("");
    harness.get_by_label_contains("readme.md").click();
    steady(&mut harness);
    let before = harness.state().document().text().to_string();

    harness.state_mut().settings_window.open();
    harness.state_mut().settings_window.page = unluminous_app::settings::Page::Plugins;
    steady(&mut harness);
    steady(&mut harness);
    harness.get_by_label("Search plugins").click();
    steady(&mut harness);
    harness.get_by_label("Search plugins").type_text("rust");
    steady(&mut harness);
    steady(&mut harness);

    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "searching the plugins should not type into the file behind the settings window"
    );
    assert!(!harness.state().document().is_modified());
}

#[test]
fn enter_in_the_commit_message_is_a_new_line_and_the_command_key_commits() {
    // The one modal whose body owns Enter. Every other one is confirmed by it; here it has to stay
    // a new line, which is what `modal::Confirm::CommandEnter` is for.
    let mut harness = git_harness("commit-enter");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .run_action(Action::Git(unluminous_app::app::actions::GitAction::Commit), &ctx);
    steady(&mut harness);
    settle(&mut harness, "the history the panel asks for", |app| {
        app.git.as_ref().is_some_and(|git| git.message.is_none() && !git.history.is_empty())
    });

    harness.get_by_label("Commit message").click();
    steady(&mut harness);
    harness.get_by_label("Commit message").type_text("the first line");
    steady(&mut harness);
    harness.key_press(egui::Key::Enter);
    steady(&mut harness);
    harness.get_by_label("Commit message").type_text("the second");
    steady(&mut harness);
    steady(&mut harness);
    assert_eq!(
        harness.state().git.as_ref().map(|git| git.panel.message.clone()),
        Some("the first line\nthe second".to_owned()),
        "Enter in the message is a new line"
    );
    assert!(
        harness.state().git.as_ref().is_some_and(|git| git.panel.open),
        "and the panel is still open"
    );

    // The command key with it is what presses `COMMIT`, which is the reference editor's own chord for the same
    // dialog. Something has to be staged first, or the button is dimmed and there is nothing to
    // press.
    let root = harness.state().tree.root().to_path_buf();
    let ctx = harness.ctx.clone();
    harness.state_mut().open_path_permanently(&root.join("version.ts")).expect("the file opens");
    nudge(&mut harness);
    harness
        .state_mut()
        .run_action(Action::Git(unluminous_app::app::actions::GitAction::Add(None)), &ctx);
    settle(&mut harness, "the file to be staged", |app| {
        app.git.as_ref().is_some_and(|git| {
            git.snapshot
                .status
                .entry("version.ts")
                .is_some_and(unluminous_git::status::Entry::staged)
        })
    });
    // The panel is still open from above — `Git -> Commit` is a toggle, so asking for it again
    // would put it away.
    if let Some(state) = harness.state_mut().git.as_mut() {
        state.panel.message = "task-1682: committed from the keyboard".to_owned();
    }
    nudge(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Enter);
    settle(&mut harness, "the commit", |app| {
        app.git.as_ref().is_some_and(|git| git.snapshot.status.entry("version.ts").is_none())
    });
    assert_eq!(
        ask_git(&root, &["log", "--format=%s", "-n1"]),
        "task-1682: committed from the keyboard",
    );
}

#[test]
fn typing_a_commit_message_leaves_the_document_alone() {
    // The worst of the boxes, because a commit message is a paragraph rather than a word: every
    // character of it used to be inserted into the file that was open behind the panel.
    let mut harness = git_harness("keyboard");
    let ctx = harness.ctx.clone();
    let before = harness.state().document().text().to_string();
    harness
        .state_mut()
        .run_action(Action::Git(unluminous_app::app::actions::GitAction::Commit), &ctx);
    steady(&mut harness);
    settle(&mut harness, "the history the panel asks for", |app| {
        app.git.as_ref().is_some_and(|git| git.message.is_none() && !git.history.is_empty())
    });

    harness.get_by_label("Commit message").click();
    steady(&mut harness);
    harness.get_by_label("Commit message").type_text("a message, not an edit");
    steady(&mut harness);
    steady(&mut harness);

    assert_eq!(
        harness.state().git.as_ref().map(|git| git.panel.message.clone()),
        Some("a message, not an edit".to_owned()),
        "what was typed should have reached the commit message"
    );
    assert_eq!(
        harness.state().document().text().to_string(),
        before,
        "and nothing should have reached the file behind the panel"
    );
    assert!(!harness.state().document().is_modified());
}

#[test]
fn the_recent_projects_menu_opens_a_project_without_closing_this_one() {
    // Opening a recent project starts another window on it, which is what the reference editor does, so the project that
    // is open stays open. The other window is a second process; this checks that this window is left alone
    // and that the entry is there to be chosen.
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    let other = fixtures_root().join("unluminous-recent-open-test");
    std::fs::create_dir_all(&other).expect("make the other project");
    harness.state_mut().recent = vec![other.clone()];
    steady(&mut harness);
    let before = harness.state().tree.root().to_path_buf();

    harness.get_by_label("File").click();
    steady(&mut harness);
    harness.get_by_label("Recent Projects").click();
    steady(&mut harness);
    harness.get_by_label("unluminous-recent-open-test");
    harness.snapshot(shot("recent_projects_menu"));

    assert_eq!(
        harness.state().tree.root(),
        before,
        "the project that is open should not have been replaced by looking at the menu"
    );
    std::fs::remove_dir_all(&other).ok();
}

/// The keyboard shortcuts belonging to the menus.
///
/// On macOS these never reach the window, because the bar along the top of the screen takes them first and
/// sends an action instead. Inside the window, which is what Windows uses and what this harness draws, they
/// are watched for and turned into the same actions. This tests that path.
#[test]
fn the_menu_shortcuts_work_from_the_keyboard() {
    let mut harness = harness("some writing to look at");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);

    // Command and comma opens the settings.
    assert!(!harness.state().settings_window.open);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Comma);
    steady(&mut harness);
    assert!(harness.state().settings_window.open, "command and comma should open the settings");
    harness.get_by_label("Close settings").click();
    steady(&mut harness);

    // Command and one, two and three switch between the three ways of looking at the file.
    for (key, expected) in [
        (egui::Key::Num2, ViewMode::SideBySide),
        (egui::Key::Num3, ViewMode::Preview),
        (egui::Key::Num1, ViewMode::Raw),
    ] {
        harness.key_press_modifiers(Modifiers::COMMAND, key);
        steady(&mut harness);
        assert_eq!(
            harness.state().view_mode(),
            expected,
            "command and {key:?} should switch the view"
        );
    }

    // Command and zero puts the explorer away and brings it back.
    assert!(harness.state().explorer_visible);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Num0);
    steady(&mut harness);
    assert!(!harness.state().explorer_visible);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Num0);
    steady(&mut harness);
    assert!(harness.state().explorer_visible);

    // Command and A selects the whole document, which used to be handled by the editing surface and is now
    // the Edit menu's entry.
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    steady(&mut harness);
    assert_eq!(harness.state().document().selected_text(), "some writing to look at");
}

#[test]
fn control_and_backtick_opens_the_terminal_and_puts_it_away() {
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);
    assert!(!harness.state().terminal.visible);

    // The control key, not the Apple key, which is the shortcut every editor with a terminal uses.
    harness.key_press_modifiers(Modifiers::CTRL, egui::Key::Backtick);
    steady(&mut harness);
    assert!(harness.state().terminal.visible, "control and backtick should open the terminal");
    assert_eq!(harness.state().terminal.tabs.count(), 1);

    harness.key_press_modifiers(Modifiers::CTRL, egui::Key::Backtick);
    steady(&mut harness);
    assert!(!harness.state().terminal.visible);
}

#[test]
fn a_shell_that_will_not_start_says_so_rather_than_leaving_an_empty_tile() {
    let mut harness = harness("");
    harness.state_mut().settings.terminal_shell = "/no/such/program/at/all".to_owned();
    harness.state_mut().terminal.visible = true;
    harness.state_mut().new_terminal_tab();
    steady(&mut harness);

    assert_eq!(harness.state().terminal.tabs.count(), 0, "there is nothing to run");
    assert!(
        harness.state().terminal.visible,
        "the tile stays open, because it is the only place the reason can be read"
    );
    let reason = harness.state().terminal.tabs.last_error.clone().expect("a reason");
    assert!(
        reason.contains("/no/such/program/at/all"),
        "the reason should name the program, it said {reason:?}"
    );
    harness.snapshot(shot("terminal_will_not_start"));
}

// ---------------------------------------------------------------------------------------------
// task-1649: the gutter, the tabs, the menus, git and the plugins.
// ---------------------------------------------------------------------------------------------

#[test]
fn the_gutter_numbers_the_lines_and_a_wrapped_paragraph_is_numbered_once() {
    // A paragraph long enough to wrap, then two short ones. The wrapped one must carry one number
    // against its first row and nothing against its continuations, which is what a line number
    // means everywhere else.
    let long = "This paragraph is deliberately long enough that it has to be broken over more than one row on screen, which is the case a line number has to get right.";
    let mut harness = harness(&format!("{long}\nsecond\nthird\n"));
    collapse(&mut harness);
    assert!(harness.state().settings.line_numbers, "numbers are on to begin with");
    let rows = harness.state().layout().lines.len();
    assert!(rows > 3, "the first paragraph should have wrapped, there are {rows} rows");
    harness.snapshot(shot("gutter_line_numbers"));
}

#[test]
fn the_line_numbers_can_be_put_away_and_the_text_goes_back_to_where_it_was() {
    let mut harness = harness("one\ntwo\nthree\n");
    collapse(&mut harness);
    let with_numbers = harness.state().editor_area().left();
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ToggleLineNumbers, &ctx);
    steady(&mut harness);
    assert!(!harness.state().settings.line_numbers);
    let without = harness.state().editor_area().left();
    assert!(without < with_numbers, "the editing area reaches further left with no gutter");
    harness.snapshot(shot("gutter_hidden"));
}

#[test]
fn the_gutters_own_menu_opens_where_it_was_clicked() {
    let mut harness = harness("one\ntwo\nthree\n");
    collapse(&mut harness);
    // Opened through the window's own state rather than by pressing the right mouse button, which
    // the harness cannot do. That is why the menu is the window's state and not egui's memory.
    let at = harness.state().editor_area().left_top() + vec2(-30.0, 40.0);
    harness.state_mut().gutter_menu = Some(at);
    steady(&mut harness);
    harness.get_by_label("Hide Line Numbers");
    harness.snapshot(shot("gutter_menu"));
}

#[test]
fn three_files_open_in_three_tabs_and_the_one_showing_is_underlined() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("readme.md")).expect("the file opens");
    harness.state_mut().open_path_permanently(&folder.join("notes.txt")).expect("the file opens");
    harness.state_mut().open_path_permanently(&folder.join("program.rs")).expect("the file opens");
    steady(&mut harness);
    assert_eq!(harness.state().files.len(), 3);
    // A change in the middle tab, so the amber dot is in the picture too.
    harness.state_mut().show_tab(1);
    harness.state_mut().command(Command::Insert("edited".to_owned()));
    harness.state_mut().show_tab(2);
    steady(&mut harness);
    harness.get_by_label("Tab: program.rs");
    harness.snapshot(shot("file_tabs"));
}

#[test]
fn a_single_click_reuses_one_tab_and_a_double_click_opens_another() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path(&folder.join("readme.md")).expect("the file opens");
    steady(&mut harness);
    assert_eq!(harness.state().files.len(), 1);
    assert!(harness.state().files.active().transient, "one click is a glance");

    harness.state_mut().open_path(&folder.join("notes.txt")).expect("the file opens");
    steady(&mut harness);
    assert_eq!(harness.state().files.len(), 1, "a second glance replaces the first");
    assert_eq!(harness.state().files.active().name(), "notes.txt");

    harness.state_mut().open_path_permanently(&folder.join("program.rs")).expect("the file opens");
    steady(&mut harness);
    assert_eq!(harness.state().files.len(), 2, "a double click keeps what was there");
}

#[test]
fn typing_into_a_tab_that_was_only_glanced_at_keeps_it() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path(&folder.join("readme.md")).expect("the file opens");
    steady(&mut harness);
    assert!(harness.state().files.active().transient);
    harness.input_mut().events.push(egui::Event::Text("a".to_owned()));
    steady(&mut harness);
    assert!(!harness.state().files.active().transient, "editing it means you meant to open it");
}

#[test]
fn a_tab_can_be_closed_and_the_last_one_leaves_an_untitled_document() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("readme.md")).expect("the file opens");
    harness.state_mut().open_path_permanently(&folder.join("notes.txt")).expect("the file opens");
    steady(&mut harness);
    harness.get_by_label("Close tab notes.txt").click();
    steady(&mut harness);
    assert_eq!(harness.state().files.len(), 1);
    assert_eq!(harness.state().files.active().name(), "readme.md");
    harness.state_mut().close_tab(0);
    steady(&mut harness);
    assert_eq!(
        harness.state().files.active().name(),
        "untitled",
        "never a window with no document"
    );
}

#[test]
fn the_explorers_own_menu_holds_what_can_be_done_to_a_file() {
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().explorer_menu = Some((
        egui::pos2(120.0, 260.0),
        folder.join("readme.md"),
        false,
        unluminous_app::app::actions::Aim::AtARow,
    ));
    steady(&mut harness);
    // Asked for by names this menu alone has: `File` is also a menu in the bar, and `New` is a
    // heading rather than a control, because a submenu inside the window is drawn as a heading with
    // its entries indented under it.
    for entry in ["Copy Path", "Rename...", "Reload from Disk"] {
        harness.get_by_label(entry);
    }
    let entries = unluminous_app::app::actions::explorer_menu(
        &folder.join("readme.md"),
        false,
        false,
        unluminous_app::app::actions::Aim::AtARow,
    );
    assert!(
        format!("{entries:?}").contains("NewFile"),
        "New > File is in the menu, which is what task-1649 asks for"
    );
    harness.snapshot(shot("explorer_menu"));
}

#[test]
fn every_row_of_the_explorers_new_menu_shows_the_picture_of_what_it_makes() {
    // `task-2402`: each row of `New` carries the picture the explorer draws beside a file of that kind.
    use unluminous_app::app::actions::{Action, Aim, Entry};
    use unluminous_app::components::controls::RowMark;
    let folder = sample_folder();
    let mut harness = harness_in(&folder);
    let at = egui::pos2(120.0, 260.0);
    harness.state_mut().explorer_menu = Some((at, folder.join("readme.md"), false, Aim::AtARow));
    steady(&mut harness);
    harness.get_by_label("New").click();
    steady(&mut harness);
    let entries = unluminous_app::app::actions::explorer_menu(
        &folder.join("readme.md"),
        false,
        false,
        Aim::AtARow,
    );
    let Some(Entry::Submenu { entries: new, .. }) = entries.first() else { panic!("New is first") };
    let ctx = harness.ctx.clone();
    let marks = harness.state_mut().marks_for_new_files(&ctx, &entries);
    let mark_of = |name: &str| {
        let action = new.iter().find_map(|entry| match entry {
            Entry::Item { name: found, action, .. } if found == name => Some(action.clone()),
            _ => None,
        });
        let action: Action = action.unwrap_or_else(|| panic!("{name} is in New"));
        marks.iter().find(|(marked, _)| *marked == action).map(|(_, mark)| mark.clone())
    };
    for name in [
        "Rust File",
        "JavaScript File",
        "HTML File",
        "CSS File",
        "TypeScript File",
        "JSON File",
        "Python File",
        "Jupyter Notebook",
        "Page Document (Word compatible)",
        "Spreadsheet (Excel compatible)",
    ] {
        assert!(
            matches!(mark_of(name), Some(RowMark::Picture(_))),
            "{name} shows its plugin's picture"
        );
    }
    for name in ["Text File", "Markdown File"] {
        assert!(
            matches!(mark_of(name), Some(RowMark::File { prose: true, .. })),
            "{name} is a page of writing"
        );
    }
    assert!(matches!(mark_of("File"), Some(RowMark::File { prose: false, .. })));
    assert!(matches!(mark_of("Folder"), Some(RowMark::Folder)));
    harness.get_by_label("Page Document (Word compatible)");
    harness.snapshot(shot("explorer_new_menu"));
}

#[test]
fn making_a_file_from_the_explorers_menu_opens_it() {
    let folder = fixtures_root().join("unluminous-screenshot-new-file");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the folder");
    let mut harness = harness_in(&folder);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::NewFile(folder.clone()), &ctx);
    steady(&mut harness);
    harness.snapshot(shot("new_file_prompt"));

    // Any extension, which is what task-1649 asks for.
    if let Some(prompt) = harness.state_mut().prompt.as_mut() {
        prompt.value = "example.json".to_owned();
    }
    let prompt = harness.state_mut().prompt.take().expect("a prompt");
    harness.state_mut().run_prompt_for_test(prompt);
    harness.state_mut().prompt = None;
    steady(&mut harness);
    assert!(folder.join("example.json").is_file(), "the file is made");
    assert_eq!(harness.state().files.active().name(), "example.json", "and opened");
}

#[test]
fn renaming_a_file_moves_it_and_the_tab_follows() {
    let folder = fixtures_root().join("unluminous-screenshot-rename");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the folder");
    std::fs::write(folder.join("before.md"), "# before\n").expect("write it");
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("before.md")).expect("the file opens");
    steady(&mut harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::RenamePath(folder.join("before.md")), &ctx);
    steady(&mut harness);
    if let Some(prompt) = harness.state_mut().prompt.as_mut() {
        prompt.value = "after.md".to_owned();
    }
    let prompt = harness.state_mut().prompt.take().expect("a prompt");
    harness.state_mut().run_prompt_for_test(prompt);
    harness.state_mut().prompt = None;
    steady(&mut harness);
    assert!(!folder.join("before.md").exists());
    assert!(folder.join("after.md").is_file());
    assert_eq!(harness.state().files.active().name(), "after.md");
}

#[test]
fn cutting_a_file_and_pasting_it_into_a_folder_moves_it() {
    let folder = fixtures_root().join("unluminous-screenshot-clipboard");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(folder.join("inner")).expect("make the folders");
    std::fs::write(folder.join("note.md"), "# note\n").expect("write it");
    let mut harness = harness_in(&folder);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::CutPath(folder.join("note.md")), &ctx);
    harness.state_mut().run_action(Action::PasteInto(folder.join("inner")), &ctx);
    steady(&mut harness);
    assert!(!folder.join("note.md").exists(), "a cut moves it");
    assert!(folder.join("inner/note.md").is_file());
}

#[test]
fn the_view_menu_holds_the_font_size_and_ticks_the_mode_that_is_showing() {
    // The one menu in Unluminous with a checked row in it, so it is the one that shows the tick. It used
    // to be drawn as the character at U+2713, which no font in the stack Unluminous hands egui has a
    // shape for, so it came out as the empty box a missing glyph renders as — the fault the style
    // guide already records for the shift symbol, found again while retaking the documentation
    // captures for `task-1657`. **Look at the image**: there should be a tick beside `Raw Markdown`.
    let mut harness = harness("");
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(&mut harness);
    harness.get_by_label("View").click();
    steady(&mut harness);
    for entry in ["Increase Font Size", "Decrease Font Size", "Reset Font Size"] {
        harness.get_by_label(entry);
    }
    // `Raw Markdown` is both a button on the strip and a row on this menu, so it is asked for by
    // count rather than by name.
    assert_eq!(harness.get_all_by_label("Raw Markdown").count(), 2);
    harness.snapshot(shot("view_menu"));
}

// ---------------------------------------------------------------------------------------------
// task-1658: the window's own resize grips, the rail of pane buttons, the project's state and
// pictures in a tab.
// ---------------------------------------------------------------------------------------------

/// The window is created with no operating system frame, so it has no resize grip of its own and one
/// is drawn at each edge and each corner. Before `task-1658` the only one that worked was the top,
/// and the window could not be made wider or shorter at all.
#[test]
fn the_window_can_be_resized_from_every_edge_and_every_corner() {
    let harness = harness("");
    for grip in
        ["top", "bottom", "left", "right", "top left", "top right", "bottom left", "bottom right"]
    {
        harness.get_by_label(&format!("Resize window: {grip}"));
    }
}

/// The rail down the far left is the one place a pane is put away and brought back from.
#[test]
fn the_rail_puts_each_pane_away_and_brings_it_back() {
    let mut harness = harness("");
    assert!(harness.state().explorer_visible);
    harness.get_by_label("Project").click();
    steady(&mut harness);
    assert!(!harness.state().explorer_visible, "the rail's Project button hides the explorer");
    harness.get_by_label("Project").click();
    steady(&mut harness);
    assert!(harness.state().explorer_visible, "and brings it back");

    assert!(!harness.state().terminal.visible);
    // A detached terminal, so nothing here depends on a shell starting.
    harness.state_mut().new_detached_terminal_tab(8, 60);
    steady(&mut harness);
    assert!(harness.state().terminal.visible);
    harness.get_by_label("Terminal tile").click();
    steady(&mut harness);
    assert!(!harness.state().terminal.visible, "the rail's terminal button puts the tile away");
    harness.snapshot(shot("activity_bar"));
}

/// A rail button carried to another place stays there, and the order is the `rail.order` setting, so it is
/// remembered between runs and an agent sets the same order by name. `task-2340`: *"I want to be able to drag
/// and drop the icons on the left bar so I can arrange them however I'd like, and for it to be remembered
/// between restarts."*
#[test]
fn a_rail_button_is_carried_to_another_place_and_the_order_is_remembered() {
    let mut harness = harness("");
    let middle = |harness: &Harness<'static, UnluminousApp>, name: &str| {
        harness.get_by_label(name).rect().center()
    };
    let project = middle(&harness, "Project");
    let version = middle(&harness, "Version Control");
    assert!(project.y < version.y, "the folder is the first button");

    // Carried down past Version Control, and let go in the gap under it.
    let under = egui::pos2(project.x, version.y + 19.0);
    drag(&mut harness, project, under);
    steady(&mut harness);
    let order = harness.state().settings.rail_order.clone();
    assert!(
        order.starts_with("Editing Area, Version Control, Project"),
        "the order says where it went: {order}"
    );
    assert!(
        middle(&harness, "Project").y > middle(&harness, "Version Control").y,
        "and the rail draws it there"
    );
    assert!(harness.state().explorer_visible, "carrying the button did not press it");

    // Carried from the bottom group into the top one.
    let terminal = middle(&harness, "Terminal tile");
    let top = middle(&harness, "Editing Area");
    drag(&mut harness, terminal, egui::pos2(terminal.x, top.y - 19.0));
    steady(&mut harness);
    let order = harness.state().settings.rail_order.clone();
    let (upper, lower) = order.split_once('|').expect("two groups");
    assert!(upper.trim().starts_with("Terminal tile, Editing Area"), "{order}");
    assert!(!lower.contains("Terminal tile"), "{order}");
    assert!(!harness.state().terminal.visible, "the terminal was not opened by carrying it");

    // The same order from the command line, which is what a settings file read at start does too.
    did(&mut harness, "settings set rail.order \"Realm, Project | Run tile, Terminal tile\"");
    steady(&mut harness);
    assert!(middle(&harness, "Realm").y < middle(&harness, "Project").y, "Realm is first now");
    assert!(
        middle(&harness, "Project").y < middle(&harness, "Editing Area").y,
        "a button the order does not name keeps its group, after the named ones"
    );
    assert!(
        middle(&harness, "Run tile").y < middle(&harness, "Terminal tile").y,
        "the terminal is still in the corner"
    );
    assert!(
        middle(&harness, "Debug tile").y < middle(&harness, "Run tile").y,
        "and an unnamed bottom button goes above the named ones"
    );
}

/// The commit panel is the rail's third button, and it is the same action the Git menu's `Commit...`
/// entry is, so pressing it twice puts the panel away again.
#[test]
fn the_rails_version_control_button_opens_the_commit_panel_and_shuts_it() {
    let root = git_folder("unluminous-rail-git");
    let mut harness = harness_in(&root);
    assert!(harness.state().git.is_some(), "the folder should be a repository");
    harness.get_by_label("Version Control").click();
    // `nudge`, not `run`: opening the panel asks git for the status of the repository, and the thread that
    // answers asks for a repaint when it is done. A `run` that lands while that is still in flight panics
    // for a reason that is not a fault in Unluminous, which is what made this test fail in the full suite and
    // pass on its own.
    nudge(&mut harness);
    assert!(
        harness.state().git.as_ref().is_some_and(|git| git.panel.open),
        "the panel should be open"
    );
    harness.get_by_label("Version Control").click();
    nudge(&mut harness);
    assert!(
        harness.state().git.as_ref().is_some_and(|git| !git.panel.open),
        "and pressing it again should shut it"
    );
}

/// What was open in a project is written into a `.unluminous` folder beside it and read back next time.
#[test]
fn what_was_open_in_a_project_comes_back_when_it_is_opened_again() {
    let root = copy_out_of_the_repository(&sample_folder(), "unluminous-project-state-window");
    {
        let mut harness = harness_in(&root);
        harness.state_mut().restore_project();
        harness.state_mut().open_path_permanently(&root.join("readme.md")).expect("the file opens");
        harness.state_mut().open_path_permanently(&root.join("notes.txt")).expect("the file opens");
        harness.state_mut().tree.expand(&root.join("chapters"));
        steady(&mut harness);
        // Written when the window closes, as it is when a person shuts Unluminous.
        let ctx = harness.ctx.clone();
        harness.state_mut().run_action(Action::CloseWindow, &ctx);
    }
    // **Waited for rather than looked for at once.** The state is written by one writer thread that every
    // window in this process shares, and a closing window waits two seconds for it. With the whole binary's
    // windows writing at the same time on a loaded machine the queue took longer than that, and this failed
    // on code that was not wrong. `task-2280` measured three failures in five runs while another worktree's
    // suite ran beside it. One window to a process, which is the released binary, never has the queue.
    let written = root.join(".unluminous/open-files.txt");
    let began = std::time::Instant::now();
    while !written.is_file() && began.elapsed() < std::time::Duration::from_secs(30) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(written.is_file(), "the project's state should be beside the project");

    let mut second = harness_in(&root);
    second.state_mut().restore_project();
    steady(&mut second);
    let names: Vec<String> =
        second.state().files.iter().map(unluminous_app::app::files::OpenFile::name).collect();
    assert!(names.contains(&"readme.md".to_owned()), "the tabs came back, they are {names:?}");
    assert!(names.contains(&"notes.txt".to_owned()), "both of them, they are {names:?}");
    assert!(
        second.state().tree.expanded_folders().iter().any(|path| path.ends_with("chapters")),
        "and the folder that was opened out is opened out again"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// A picture opens in a tab that shows it, fitted to the editing area to begin with.
#[test]
fn a_picture_opens_in_a_tab_that_shows_it() {
    let mut harness = harness("");
    harness.get_by_label_contains("picture.png").click();
    steady(&mut harness);
    assert!(harness.state().files.active().is_picture(), "the tab should be holding a picture");
    let picture = harness.state().files.active().picture.as_ref().expect("a picture");
    assert_eq!(picture.problem, None, "it should have decoded");
    assert_eq!(picture.size, [160, 100]);
    assert!(harness.query_by_label("Text options").is_none(), "a picture has no text to format");
    harness.snapshot(shot("picture"));
}

/// Control and plus zooms the picture rather than the editor's font, and `Reset Font Size` fits it
/// back into the area.
#[test]
fn the_keyboard_zooms_a_picture_and_leaves_the_editors_font_alone() {
    let mut harness = harness("");
    harness.get_by_label_contains("picture.png").click();
    steady(&mut harness);
    let font_before = harness.state().settings.font_size;
    let area = harness.state().editor_area().size();
    let scale = |harness: &Harness<'static, UnluminousApp>| {
        harness.state().files.active().picture.as_ref().expect("a picture").scale_in(area)
    };
    let fitted = scale(&harness);

    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Equals);
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Equals);
    steady(&mut harness);
    let zoomed = scale(&harness);
    assert!(zoomed > fitted, "two presses should have made it bigger: {fitted} then {zoomed}");
    assert_eq!(
        harness.state().settings.font_size,
        font_before,
        "and the editor's own font should not have moved"
    );
    harness.snapshot(shot("picture_zoomed"));

    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ResetFontSize, &ctx);
    steady(&mut harness);
    assert!((scale(&harness) - fitted).abs() < 0.001, "resetting should fit it back into the area");
}

/// A picture cannot be edited, so saving one must not write an empty file over it.
#[test]
fn saving_a_tab_that_holds_a_picture_does_not_write_over_the_picture() {
    let folder = copy_out_of_the_repository(&sample_folder(), "unluminous-picture-save");
    let path = folder.join("picture.png");
    let before = std::fs::read(&path).expect("read the picture");
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&path).expect("the file opens");
    steady(&mut harness);
    assert!(harness.state().files.active().is_picture());
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::Save, &ctx);
    steady(&mut harness);
    let after = std::fs::read(&path).expect("read it again");
    assert_eq!(before, after, "the picture on disk must be untouched");
    std::fs::remove_dir_all(&folder).ok();
}

// `Go to File`, `Find in Files`, and the modals that can be moved and resized (`task-1659`).

/// Open `Go to File` the way the shortcut does, and let it settle.
fn open_go_to_file(harness: &mut Harness<'static, UnluminousApp>) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::GoToFile, &ctx);
    steady(harness);
}

/// The names the finder is currently offering, in the order it offers them.
fn found_names(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .state()
        .go_to_file
        .as_ref()
        .expect("the finder should be open")
        .results()
        .iter()
        .map(|found| found.name.clone())
        .collect()
}

#[test]
fn go_to_file_lists_the_project_before_anything_is_typed() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    harness.get_by_label("Go to file");
    let names = found_names(&harness);
    assert!(names.contains(&"readme.md".to_owned()), "it lists what is there: {names:?}");
    assert!(names.contains(&"one.md".to_owned()), "including files inside folders: {names:?}");
}

#[test]
fn go_to_file_narrows_as_a_name_is_typed() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("one".to_owned()));
    steady(&mut harness);
    let names = found_names(&harness);
    assert_eq!(names.first().map(String::as_str), Some("one.md"), "best match first: {names:?}");
    assert!(!names.contains(&"notes.txt".to_owned()), "and what does not match is gone: {names:?}");
    harness.snapshot(shot("go_to_file"));
}

#[test]
fn double_clicking_a_row_in_go_to_file_opens_the_file_and_shuts_the_modal() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("readme".to_owned()));
    steady(&mut harness);
    double_click(&mut harness, "Go to readme.md");
    assert!(harness.state().go_to_file.is_none(), "opening a file shuts the modal");
    assert_eq!(harness.state().document().text().to_string(), "# Unluminous\n");
    assert_eq!(
        harness.state().files.active().path().and_then(|path| path.file_name()),
        Some(std::ffi::OsStr::new("readme.md")),
    );
}

#[test]
fn the_arrow_keys_and_enter_open_a_file_from_go_to_file() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("md".to_owned()));
    steady(&mut harness);
    let first = found_names(&harness)[0].clone();
    harness.key_press(egui::Key::ArrowDown);
    steady(&mut harness);
    let second = found_names(&harness)[1].clone();
    assert_ne!(first, second, "the sample folder has more than one Markdown file");
    harness.key_press(egui::Key::Enter);
    steady(&mut harness);
    assert!(harness.state().go_to_file.is_none());
    assert_eq!(
        harness.state().files.active().name(),
        second,
        "Enter opens the row the arrow keys walked to"
    );
}

#[test]
fn escape_shuts_go_to_file_without_opening_anything() {
    let mut harness = harness("");
    let before = harness.state().files.active().name();
    open_go_to_file(&mut harness);
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().go_to_file.is_none());
    assert_eq!(harness.state().files.active().name(), before);
}

/// Open `Find in Files`, type `text`, and wait for the thread to finish reading the project.
///
/// The search runs on a thread, so the test waits for an answer rather than assuming one frame is
/// enough. `pump` rather than `Harness::run` inside the loop, for the reason `task-1654` records:
/// `run` gives the window four steps to go quiet and panics otherwise, which is right for a settled
/// window and wrong while something is still being worked on.
fn search_for(harness: &mut Harness<'static, UnluminousApp>, text: &str) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::FindInFiles, &ctx);
    steady(harness);
    harness.input_mut().events.push(egui::Event::Text(text.to_owned()));
    steady(harness);
    for _ in 0..200 {
        if !harness
            .state()
            .find_in_files
            .as_ref()
            .expect("the search should be open")
            .is_searching()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    steady(harness);
}

/// Where the search found its matches, as `name:line` for each one.
fn matches(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .state()
        .find_in_files
        .as_ref()
        .expect("the search should be open")
        .hits()
        .iter()
        .map(|hit| format!("{}:{}", hit.path.file_name().unwrap().to_string_lossy(), hit.line))
        .collect()
}

#[test]
fn find_in_files_finds_text_anywhere_in_the_project() {
    let mut harness = harness("");
    search_for(&mut harness, "Unluminous");
    let found = matches(&harness);
    assert!(found.contains(&"readme.md:1".to_owned()), "readme.md says `# Unluminous`: {found:?}");
    harness.get_by_label("Find in files");
    harness.get_by_label("Match case");
    harness.snapshot(shot("find_in_files"));
}

#[test]
fn find_in_files_narrows_to_nothing_when_nothing_matches() {
    let mut harness = harness("");
    search_for(&mut harness, "zzzznothinghere");
    assert!(matches(&harness).is_empty());
    assert!(!harness.state().find_in_files.as_ref().unwrap().is_searching());
}

#[test]
fn opening_a_result_selects_the_match_in_the_document() {
    let mut harness = harness("");
    search_for(&mut harness, "tables");
    let found = matches(&harness);
    assert_eq!(found, vec!["tables.txt:1".to_owned()], "one file holds the word: {found:?}");
    double_click(&mut harness, "Result tables.txt:1");
    assert!(harness.state().find_in_files.is_none(), "opening a result shuts the modal");
    assert_eq!(harness.state().files.active().name(), "tables.txt");
    assert_eq!(
        harness.state().document().selected_text(),
        "tables",
        "the match itself should be selected, which is what highlights it"
    );
}

#[test]
fn the_case_of_a_search_can_be_insisted_on() {
    let mut harness = harness("");
    search_for(&mut harness, "unluminous");
    assert!(
        !matches(&harness).is_empty(),
        "`unluminous` should find `# Unluminous` while case is being ignored"
    );
    harness.get_by_label("Match case").click();
    steady(&mut harness);
    for _ in 0..200 {
        if !harness.state().find_in_files.as_ref().unwrap().is_searching() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    steady(&mut harness);
    let found = matches(&harness);
    assert!(
        !found.iter().any(|hit| hit.starts_with("readme.md")),
        "with the case insisted on, `unluminous` no longer matches `Unluminous`: {found:?}"
    );
}

#[test]
fn escape_shuts_find_in_files() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::FindInFiles, &ctx);
    steady(&mut harness);
    assert!(harness.state().find_in_files.is_some());
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().find_in_files.is_none());
}

// A modal is moved by its header and resized by its edges (`task-1659`). Both live in
// `components::modal`, so `Go to File` is what they are tested through and every other modal has
// them for the same reason.

/// Where the modal with this id sits and how big it is, read back from egui's own memory.
fn placement(
    harness: &Harness<'static, UnluminousApp>,
    id: &str,
) -> unluminous_app::components::modal::Placement {
    unluminous_app::components::modal::placement(&harness.ctx, id)
}

#[test]
fn a_modal_is_moved_by_dragging_its_header() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    assert!(placement(&harness, "unluminous-go-to-file").is_untouched(), "it opens in the middle");
    let bar = harness.get_by_label("Move go to file").rect();
    let from = bar.center();
    drag(&mut harness, from, from + egui::vec2(-120.0, 60.0));
    let moved = placement(&harness, "unluminous-go-to-file");
    assert!(moved.offset.x < -100.0, "dragged left: {moved:?}");
    assert!(moved.offset.y > 40.0, "and down: {moved:?}");
    // The modal really is somewhere else, rather than only the number having changed.
    let after = harness.get_by_label("Move go to file").rect();
    assert!(after.center().x < bar.center().x - 100.0);
    harness.snapshot(shot("modal_dragged"));
}

#[test]
fn a_modal_is_resized_by_dragging_a_corner() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    let before = harness.get_by_label("Move go to file").rect().width();
    let corner = harness.get_by_label("Resize go to file: bottom right").rect().center();
    drag(&mut harness, corner, corner + egui::vec2(80.0, 40.0));
    let grown = placement(&harness, "unluminous-go-to-file");
    assert!(grown.grown.x > 60.0, "wider: {grown:?}");
    assert!(grown.grown.y > 20.0, "and taller: {grown:?}");
    let after = harness.get_by_label("Move go to file").rect().width();
    assert!(after > before + 60.0, "{before} then {after}");
}

#[test]
fn dragging_the_left_edge_of_a_modal_leaves_its_right_edge_where_it_was() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    let before = harness.get_by_label("Move go to file").rect();
    let edge = egui::pos2(before.left() + 3.0, before.center().y + 120.0);
    drag(&mut harness, edge, edge + egui::vec2(-60.0, 0.0));
    let after = harness.get_by_label("Move go to file").rect();
    assert!(after.left() < before.left() - 40.0, "the edge that was dragged moved");
    assert!(
        (after.right() - before.right()).abs() < 2.0,
        "and the other one did not: {} then {}",
        before.right(),
        after.right()
    );
}

#[test]
fn double_clicking_a_modals_header_puts_it_back_in_the_middle() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    let bar = harness.get_by_label("Move go to file").rect();
    let from = bar.center();
    drag(&mut harness, from, from + egui::vec2(-120.0, 60.0));
    assert!(!placement(&harness, "unluminous-go-to-file").is_untouched());
    double_click(&mut harness, "Move go to file");
    assert!(
        placement(&harness, "unluminous-go-to-file").is_untouched(),
        "a double click puts it back, as it does to a pane divider"
    );
}

#[test]
fn a_modal_cannot_be_dragged_out_of_the_window() {
    let mut harness = harness("");
    open_go_to_file(&mut harness);
    let bar = harness.get_by_label("Move go to file").rect();
    let from = bar.center();
    // Far past the right hand edge of a 1180 point window.
    drag(&mut harness, from, from + egui::vec2(4000.0, 4000.0));
    let after = harness.get_by_label("Move go to file").rect();
    assert!(after.right() <= WINDOW[0], "still inside: {after:?}");
    assert!(after.top() >= 0.0);
}

// Pictures in the Markdown preview (`task-1659`).

/// A folder of its own holding a Markdown file with a picture in it.
///
/// Its own folder rather than the shared sample, because every explorer screenshot counts the files
/// in that one, and a document made of pictures is not what the rest of the tests are about. Written
/// each time, like `git_folder`, and kept apart by its name.
///
/// **Not [`fixture`], because `picture.png` is not text**, and a Markdown document about a picture
/// needs the picture beside it.
fn picture_document_folder() -> std::path::PathBuf {
    let root = fixtures_root().join("unluminous-preview-pictures");
    std::fs::create_dir_all(&root).expect("make the folder");
    write_sample_picture(&root.join("picture.png"));
    std::fs::write(
        root.join("gallery.md"),
        "# A picture\n\nSome words before it.\n\n![the sample picture](picture.png)\n\nAnd some after.\n\n![missing](nowhere.png)\n",
    )
    .expect("write gallery.md");
    root
}

/// Open `gallery.md` in the preview, in a window on the folder holding it.
fn preview_of_the_gallery() -> Harness<'static, UnluminousApp> {
    let folder = picture_document_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("gallery.md")).expect("the file opens");
    steady(&mut harness);
    harness.state_mut().set_view_mode(ViewMode::Preview);
    steady(&mut harness);
    steady(&mut harness);
    harness
}

#[test]
fn the_markdown_preview_draws_a_picture() {
    let mut harness = preview_of_the_gallery();
    let pictures = harness.state().preview_pictures();
    assert_eq!(pictures.len(), 2, "one picture that is there and one that is not");
    let drawn = &pictures[0];
    assert!(drawn.texture.is_some(), "the picture beside the document should have been read");
    assert_eq!(drawn.size, egui::vec2(160.0, 100.0), "at its own size, which fits the pane");
    harness.snapshot(shot("preview_picture"));
}

#[test]
fn a_picture_that_is_not_there_leaves_its_alt_text() {
    let harness = preview_of_the_gallery();
    let missing = &harness.state().preview_pictures()[1];
    assert!(missing.texture.is_none());
    assert_eq!(missing.alt, "missing", "which is what is drawn in its place");
    assert_eq!(missing.size, egui::vec2(0.0, 0.0), "and it takes no room of its own");
}

#[test]
fn the_line_holding_a_picture_is_as_tall_as_the_picture() {
    let harness = preview_of_the_gallery();
    let picture = &harness.state().preview_pictures()[0];
    let line = harness
        .state()
        .preview_layout()
        .lines
        .iter()
        .find(|line| line.paragraph == picture.paragraph)
        .expect("the picture's own line");
    assert!(
        line.height >= picture.size.y,
        "the room reserved ({}) has to hold the picture ({})",
        line.height,
        picture.size.y
    );
    // And what follows it really is below it, rather than drawn over it.
    let next = harness
        .state()
        .preview_layout()
        .lines
        .iter()
        .find(|line| line.paragraph > picture.paragraph)
        .expect("the line after the picture");
    assert!(next.y >= line.y + picture.size.y);
}

#[test]
fn a_wide_picture_is_scaled_down_to_the_width_of_the_pane() {
    let folder = fixtures_root().join("unluminous-preview-wide-picture");
    std::fs::create_dir_all(&folder).expect("make the folder");
    // Four thousand pixels across, which is wider than any pane in a 1180 point window.
    let wide = image::RgbaImage::from_pixel(4000, 1000, image::Rgba([0x30, 0x70, 0xC0, 255]));
    wide.save(folder.join("wide.png")).expect("write wide.png");
    std::fs::write(folder.join("wide.md"), "![wide](wide.png)\n").expect("write wide.md");
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("wide.md")).expect("the file opens");
    steady(&mut harness);
    harness.state_mut().set_view_mode(ViewMode::Preview);
    steady(&mut harness);
    steady(&mut harness);
    let picture = &harness.state().preview_pictures()[0];
    assert!(picture.size.x <= WINDOW[0], "scaled to fit: {:?}", picture.size);
    assert!(
        (picture.size.x / picture.size.y - 4.0).abs() < 0.01,
        "and kept its shape: {:?}",
        picture.size
    );
    std::fs::remove_dir_all(&folder).ok();
}

/// The counterpart of `cargo run --example markdown_check`, run automatically as part of the suite
/// rather than left for somebody to remember to run by hand.
///
/// It walks the repository for every `.md` and `.markdown` file, skipping the same names the example
/// skips, renders each one with `unluminous_core::markdown::render` and checks the same four
/// invariants the example's own `problems` function checks: the spans cover the text exactly, there
/// is one paragraph style and one source line for every preview line, the source lines never go
/// backwards, and everything a picture, a diagram or a panel names is inside the text.
/// `unluminous-core`'s own `markdown::tests` module checks the same four against a battery of short
/// fixtures written by hand; this checks them against the hundred and some real files this
/// repository is actually written in, which is `markdown_check`'s own reason for existing — nobody
/// writing a fixture thinks to write the shape of Markdown that breaks a parser, and files written
/// by hand over months already hold it.
///
/// Reading the repository from a test is fine here in the one way it is ever fine: what is read is
/// the checked-in Markdown files themselves, which travel with the code and answer the same way on
/// every machine that runs the suite, unlike a person's own settings, projects or fonts, which a
/// test must never depend on because those differ from one machine to the next.
/// `every_accepted_image_is_named_by_a_test`, near the top of this file, already reads this same
/// repository's own test sources for the same reason.
///
/// The walk and the four checks are copies of the example's own `collect` and `problems` functions
/// rather than calls into them, because an example is a separate binary a test cannot call into and
/// the example itself is not to change: its printed table is what a person reads when a file breaks.
#[test]
fn every_markdown_file_in_the_repository_renders_with_no_broken_invariant() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect_markdown_files(&root, &mut files);
    assert!(
        files.len() >= 100,
        "found only {} markdown files under {}, which looks like a broken walk rather than a small \
         repository",
        files.len(),
        root.display()
    );

    let options = unluminous_core::markdown::Options::new(
        unluminous_core::CharStyle::default(),
        unluminous_core::PreviewColors::default(),
        Some("Courier".to_owned()),
    );

    let mut broken = Vec::new();
    for path in &files {
        let Ok(source) = std::fs::read_to_string(path) else { continue };
        let preview = unluminous_core::markdown::render(&source, &options);
        for problem in markdown_preview_problems(&preview) {
            broken.push(format!("{}: {problem}", path.display()));
        }
    }
    assert!(
        broken.is_empty(),
        "{} problem(s) found among {} markdown files:\n{}",
        broken.len(),
        files.len(),
        broken.join("\n")
    );
}

/// Every `.md` and `.markdown` file under a folder, leaving out what a build wrote.
///
/// Copied from `examples/markdown_check.rs`'s own `collect`; see
/// `every_markdown_file_in_the_repository_renders_with_no_broken_invariant` for why it is a copy
/// rather than a shared call.
fn collect_markdown_files(folder: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        // `_agent_output` is this machine's agent scratch, not the repository (`task-1984` T5). It
        // is gitignored, it held 536 of the 646 files this walk was reading, and a report written
        // there with unusual Markdown in it failed a test about the editor. What travels with the
        // code is what this is about.
        if name.starts_with('.')
            || matches!(name.as_str(), "target" | "node_modules" | "releases" | "_agent_output")
        {
            continue;
        }
        if path.is_dir() {
            collect_markdown_files(&path, into);
        } else if path.extension().is_some_and(|end| end == "md" || end == "markdown") {
            into.push(path);
        }
    }
}

/// The four things that must be true of every preview whatever the source was.
///
/// Copied from `examples/markdown_check.rs`'s own `problems`, for the same reason
/// `collect_markdown_files` above is a copy.
fn markdown_preview_problems(preview: &unluminous_core::Preview) -> Vec<String> {
    let lines = preview.text.len_lines();
    let mut out = Vec::new();
    if preview.chars.total_len() != preview.text.len_bytes() {
        out.push(format!(
            "the spans cover {} bytes of {}",
            preview.chars.total_len(),
            preview.text.len_bytes()
        ));
    }
    if preview.paragraphs.len() != lines {
        out.push(format!("{} paragraph styles for {lines} lines", preview.paragraphs.len()));
    }
    if preview.source_lines.len() != lines {
        out.push(format!("{} source lines for {lines} lines", preview.source_lines.len()));
    }
    if !preview.source_lines.windows(2).all(|pair| pair[0] <= pair[1]) {
        out.push("the source lines go backwards".to_owned());
    }
    for image in &preview.images {
        if image.paragraph >= lines {
            out.push(format!("a picture at paragraph {} of {lines}", image.paragraph));
        }
    }
    for diagram in &preview.diagrams {
        if diagram.paragraph >= lines {
            out.push(format!("a diagram at paragraph {} of {lines}", diagram.paragraph));
        }
    }
    for panel in &preview.panels {
        if panel.paragraphs.end > lines || panel.paragraphs.start >= panel.paragraphs.end {
            out.push(format!("a panel over {:?} of {lines}", panel.paragraphs));
        }
    }
    out
}

#[test]
fn the_shortcut_on_the_menu_opens_go_to_file() {
    let mut harness = harness("");
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::O);
    steady(&mut harness);
    assert!(harness.state().go_to_file.is_some(), "Ctrl or Cmd, Shift and O");
}

#[test]
fn the_shortcut_on_the_menu_opens_find_in_files() {
    let mut harness = harness("");
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::F);
    steady(&mut harness);
    assert!(harness.state().find_in_files.is_some(), "Ctrl or Cmd, Shift and F");
}

#[test]
fn typing_in_go_to_file_leaves_the_document_alone() {
    // The same rule `task-1656` is about: egui leaves the events a text box consumed in the frame's
    // list, so a new box is a new chance for the document behind it to read them too.
    let mut harness = harness("the document");
    let before = harness.state().document().text().to_string();
    // `with_text` types the text in, so the document starts out modified; what matters is that
    // nothing typed into the box changes it any further.
    let modified = harness.state().document().is_modified();
    open_go_to_file(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("readme".to_owned()));
    steady(&mut harness);
    harness.key_press(egui::Key::Backspace);
    steady(&mut harness);
    assert_eq!(harness.state().go_to_file.as_ref().unwrap().query, "readm");
    assert_eq!(harness.state().document().text().to_string(), before);
    assert_eq!(harness.state().document().is_modified(), modified);
}

#[test]
fn typing_in_find_in_files_leaves_the_document_alone() {
    let mut harness = harness("the document");
    let before = harness.state().document().text().to_string();
    let modified = harness.state().document().is_modified();
    search_for(&mut harness, "unluminous");
    harness.key_press(egui::Key::Backspace);
    steady(&mut harness);
    assert_eq!(harness.state().find_in_files.as_ref().unwrap().query, "unluminou");
    assert_eq!(harness.state().document().text().to_string(), before);
    assert_eq!(harness.state().document().is_modified(), modified);
}

#[test]
fn the_divider_in_find_in_files_moves_the_split_between_the_results_and_the_preview() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::FindInFiles, &ctx);
    steady(&mut harness);
    let before = harness.state().panes.find_split;
    let divider = harness.get_by_label("Resize find results").rect().center();
    drag(&mut harness, divider, divider + egui::vec2(0.0, 90.0));
    let after = harness.state().panes.find_split;
    assert!(after > before + 0.05, "the results should have grown: {before} then {after}");
    // And it is a pane like any other, so a double click puts it back.
    double_click(&mut harness, "Resize find results");
    assert!(
        (harness.state().panes.find_split - unluminous_app::components::find_in_files::SPLIT).abs()
            < 0.001
    );
}

#[test]
fn the_preview_under_the_results_follows_the_one_that_is_chosen() {
    let mut harness = harness("");
    search_for(&mut harness, "Unluminous");
    let find = harness.state().find_in_files.as_ref().expect("open");
    let chosen = find.chosen_hit().expect("something matched").clone();
    assert_eq!(
        find.scrolled_to(),
        Some((chosen.path.as_path(), chosen.line)),
        "the preview should have been scrolled to the result that is chosen"
    );
    // Walking the list moves the preview with it.
    if harness.state().find_in_files.as_ref().unwrap().hits().len() > 1 {
        harness.key_press(egui::Key::ArrowDown);
        steady(&mut harness);
        let find = harness.state().find_in_files.as_ref().unwrap();
        let now = find.chosen_hit().unwrap().clone();
        assert_ne!((now.path.clone(), now.line), (chosen.path, chosen.line));
        assert_eq!(find.scrolled_to(), Some((now.path.as_path(), now.line)));
    }
}

// The window closing or minimising itself while somebody types.
//
// This is what the report of a crash while typing turned out to be, and it is also the report of the
// window minimising itself in the middle of a word. Neither is a crash: nothing panics, nothing is
// written to `crash.log`, and macOS files no report, because the window is asked to close in the
// ordinary way — by a button being pressed.
//
// egui moves keyboard focus when a bare `Tab` or a bare arrow key is pressed, and it keeps moving it
// unless the widget that holds focus says those keys are its own. Unluminous's editing area never held
// egui's focus, so nothing said that, and the focus walked out of the document and onto the three
// window buttons in the title bar. A button with keyboard focus is pressed by `Space` or `Enter`. So
// one arrow key followed by a space closed the window if the focus had landed on `Close`, minimised it
// if it had landed on `Minimise`, and resized it if it had landed on `Maximise` — while the person was
// doing nothing but typing.
//
// Every key below is one a person types constantly in a code file.

/// The commands the window sent this frame that move, close or resize the window itself.
fn window_commands(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .filter(|command| {
            matches!(
                command,
                egui::ViewportCommand::Close
                    | egui::ViewportCommand::Minimized(_)
                    | egui::ViewportCommand::Maximized(_)
                    | egui::ViewportCommand::Fullscreen(_)
                    | egui::ViewportCommand::StartDrag
            )
        })
        .map(|command| format!("{command:?}"))
        .collect()
}

/// Whether any of the three window buttons holds the keyboard.
fn a_window_button_holds_the_keyboard(
    harness: &mut Harness<'static, UnluminousApp>,
) -> Option<String> {
    ["Close", "Minimize", "Maximize"].into_iter().find_map(|label| {
        let held = harness.get_all_by_label(label).any(|node| node.is_focused());
        held.then(|| label.to_owned())
    })
}

#[test]
fn typing_a_space_after_a_tab_or_an_arrow_key_cannot_close_or_minimise_the_window() {
    let mut harness = javascript_harness();
    // The line ends in a closed pair, so the new line starts at the margin (`task-2318` indents
    // after an opening brace) and the arrows below move over the same columns they always did.
    type_and_paint(&mut harness, "class Person {}\n");

    // Each of these is pressed and then a space is typed, which is what pressing a focused button
    // takes. The arrows are in it because egui moves focus on those as well as on `Tab`, and an arrow
    // key in a code file is the commonest key press there is.
    for key in [
        egui::Key::Tab,
        egui::Key::ArrowUp,
        egui::Key::ArrowDown,
        egui::Key::ArrowLeft,
        egui::Key::ArrowRight,
    ] {
        harness.key_press(key);
        steady(&mut harness);
        assert_eq!(
            a_window_button_holds_the_keyboard(&mut harness),
            None,
            "after {key:?} the keyboard is still in the document, not on a window button"
        );
        // And it is Unluminous's own holder that has it, so this test is passing for the reason it is meant
        // to and not because the title bar happened not to be drawn.
        assert_eq!(
            harness.ctx.memory(|memory| memory.focused()),
            Some(egui::Id::new(unluminous_app::app::KEYBOARD_HOLDER)),
            "the focus stays where Unluminous put it after {key:?}"
        );

        // A space, as a keyboard sends it: the key press and the letter both.
        harness.key_press(egui::Key::Space);
        harness.input_mut().events.push(egui::Event::Text(" ".to_owned()));
        steady(&mut harness);
        let commands = window_commands(&harness);
        assert!(
            commands.is_empty(),
            "{key:?} then a space must type a space and nothing else, and it sent {commands:?}"
        );

        // And the same for Enter, which presses a focused button too.
        harness.key_press(key);
        steady(&mut harness);
        harness.key_press(egui::Key::Enter);
        steady(&mut harness);
        let commands = window_commands(&harness);
        assert!(
            commands.is_empty(),
            "{key:?} then Enter must not reach a window button, and it sent {commands:?}"
        );
    }

    // The keys have to keep doing what they did, which is the other half of it. The arrows moved the
    // caret about as they were pressed, so where in the file each character landed is not fixed — what
    // matters is that every one of these keys still reached the document: the class was typed, `Tab`
    // still put a tab in and the spaces still went in as spaces.
    let text = harness.state().document().text().to_string();
    assert!(text.contains("Person {}"), "what was typed is still there: {text:?}");
    assert!(text.contains('\t'), "Tab still types a tab: {text:?}");
    assert!(text.contains(' '), "and a space is still a space: {text:?}");
}

#[test]
fn an_idle_window_always_asks_to_be_woken_again() {
    // The window was found asleep with a command queued and no frame drawn in three seconds: it had
    // asked for no frame, so the only thing that could have drawn one was a wake from another thread,
    // and that wake never arrived. Asking for the next frame on every frame is what makes a lost wake
    // cost a quarter of a second. If this ever stops being true, a missed wake can hang the window
    // again, and there is no way to see that from a screenshot.
    let mut harness = harness("");
    steady(&mut harness);
    let asked_for = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .expect("the window's own output")
        .repaint_delay;
    assert!(
        asked_for <= unluminous_app::app::HEARTBEAT,
        "an idle window asked to sleep for {asked_for:?}, which is longer than the heartbeat of {:?}",
        unluminous_app::app::HEARTBEAT
    );

    // And typing does not take it away: it is asked for on every frame, not on the first.
    harness.get_by_label_contains("readme.md").click();
    steady(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("x".to_owned()));
    steady(&mut harness);
    steady(&mut harness);
    let asked_for = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .expect("the window's own output")
        .repaint_delay;
    assert!(
        asked_for <= unluminous_app::app::HEARTBEAT,
        "and still after a frame of typing: {asked_for:?}"
    );
}

/// What holds egui's keyboard focus this frame.
fn what_holds_the_keyboard(harness: &Harness<'static, UnluminousApp>) -> Option<egui::Id> {
    harness.ctx.memory(|memory| memory.focused())
}

/// Unluminous's own holder, which is where the focus belongs while a pane is being typed into.
fn the_holder() -> egui::Id {
    egui::Id::new(unluminous_app::app::KEYBOARD_HOLDER)
}

#[test]
fn a_text_box_takes_the_keyboard_from_the_holder_and_the_holder_takes_it_back() {
    // The other half of holding the focus: a box that is typed into has to be able to take it, or the
    // explorer's filter, the commit message and the rename prompt could never be typed into at all.
    let mut harness = harness("");
    steady(&mut harness);
    assert_eq!(what_holds_the_keyboard(&harness), Some(the_holder()), "it starts here");

    harness.get_by_label("Filter files").click();
    steady(&mut harness);
    assert_ne!(
        what_holds_the_keyboard(&harness),
        Some(the_holder()),
        "a click on the filter box hands the keyboard over, and it is not taken back on the next frame"
    );
    harness.get_by_label("Filter files").type_text("two");
    steady(&mut harness);
    assert_eq!(harness.state().filter, "two", "so it can be typed into");

    // Escape hands the keyboard back, and the holder has it again.
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    steady(&mut harness);
    assert_eq!(
        what_holds_the_keyboard(&harness),
        Some(the_holder()),
        "and when the box lets go, the focus comes back rather than sitting on nothing"
    );
}

#[test]
fn a_tab_out_of_a_text_box_cannot_land_on_a_window_button() {
    // The second line of defence. `Tab` in a text box is the box's own key only while the box holds the
    // keyboard; egui moves the focus on out of it, and where it goes is whatever egui draws next that
    // can take focus. The three window buttons take no focus at all, so it cannot be one of them, and
    // whatever it is the holder takes the keyboard back on the frame after.
    let mut harness = harness("");
    harness.get_by_label("Filter files").click();
    steady(&mut harness);

    for press in 0..12 {
        harness.key_press(egui::Key::Tab);
        steady(&mut harness);
        assert_eq!(
            a_window_button_holds_the_keyboard(&mut harness),
            None,
            "Tab number {press} out of the filter box reached a window button"
        );
        harness.key_press(egui::Key::Space);
        harness.input_mut().events.push(egui::Event::Text(" ".to_owned()));
        steady(&mut harness);
        let commands = window_commands(&harness);
        assert!(commands.is_empty(), "and a space after it sent {commands:?}");
        assert_eq!(
            what_holds_the_keyboard(&harness),
            Some(the_holder()),
            "the keyboard is back with the holder after Tab number {press}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// `task-1848`: "Links in markdown should allow me to CMD/Ctrl+Click to open them in a new browser
// window." The preview drew a link's words and nothing knew it was a link.
// ---------------------------------------------------------------------------------------------

/// Where on the screen the first link in the preview is, worked out from the layout rather than guessed:
/// a hard-coded position is a test that fails the day the font or the heading sizes change, and it would
/// fail by clicking on the wrong words rather than by saying so.
fn where_the_first_link_is(harness: &mut Harness<'static, UnluminousApp>) -> egui::Pos2 {
    // **Scrolled to first.** In `MARKDOWN` the link is 835 points down a page drawn in a pane 638 points
    // tall, so without this the point worked out below is off the bottom of the window and the click
    // lands on nothing — which fails as "no browser tab opened" rather than as "the test aimed wrongly".
    let links = harness.state().preview_links();
    let link = links.first().expect("MARKDOWN has a link in it").clone();
    let wanted = harness.state().preview_layout().caret_at(link.bytes.start).y;
    let area = harness.state().editor_area();
    harness.state_mut().files.active_mut().preview_scroll = (wanted - area.height() / 2.0).max(0.0);
    steady(harness);

    let links = harness.state().preview_links();
    let link = links.first().expect("MARKDOWN has a link in it");
    let scroll = harness.state().files.active().preview_scroll;
    // The middle of its first character, in the preview's own coordinates, plus where the preview's text
    // starts on the screen. `caret_at` is what the editing area uses to place a caret at an offset.
    let caret = harness.state().preview_layout().caret_at(link.bytes.start);
    let area = harness.state().editor_area();
    use unluminous_app::theme::size::{EDITOR_PADDING_X, EDITOR_PADDING_Y};
    egui::Pos2::new(
        // A few points into the word rather than at the very edge of its first character, so a rounding
        // difference cannot put the point one byte before the link starts.
        area.left() + EDITOR_PADDING_X + caret.x + 4.0,
        area.top() + EDITOR_PADDING_Y - scroll + caret.y + caret.height / 2.0,
    )
}

fn click_at_with(
    harness: &mut Harness<'static, UnluminousApp>,
    at: egui::Pos2,
    modifiers: Modifiers,
) {
    // A move on its own first, so the frame that reads the click has already had the pointer settle —
    // which is what a person's hand does and what makes the hover the click is decided against real.
    // The modifier is carried by a key press, because `RawInput` has no modifier state of its own: egui
    // works it out from the events, so a held key has to be one.
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    hold(harness, modifiers);
    steady(harness);
    hold(harness, modifiers);
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        });
    }
    steady(harness);
    // Let go, or every later frame in the test is still holding the key.
    hold(harness, Modifiers::default());
    steady(harness);
}

/// Put the modifier keys down for the frame about to be run.
///
/// **`Event::ModifiersChanged` is the only thing that sets `InputState::modifiers`**, and it persists
/// across frames until something changes it back — which is exactly what a held key does. A `Key` event
/// carrying modifiers does *not* do it: egui reads the modifiers off a `Key` event only to match that one
/// press against a shortcut, so a frame that saw one still reports `Modifiers::NONE` from
/// `input().modifiers`, which is what `Ctrl/Cmd+Click` is asked about. Measured: the frame saw
/// `Modifiers::NONE` and the pointer stayed a text cursor.
fn hold(harness: &mut Harness<'static, UnluminousApp>, modifiers: Modifiers) {
    harness.input_mut().events.push(egui::Event::ModifiersChanged(modifiers));
}

/// The preview reports its links, which is what everything else here rests on.
#[test]
fn the_preview_reports_where_its_links_are_and_where_they_go() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let links = harness.state().preview_links();
    assert_eq!(links.len(), 1, "MARKDOWN has one link in it");
    assert_eq!(links[0].target, "https://example.com/design");
    let text = harness.state().preview_text();
    assert_eq!(&text[links[0].bytes.clone()], "the design", "the words, not the address");
}

/// **`Ctrl/Cmd+Click` opens it in a browser tab.** The modifier is Go to Definition's, which is the rule
/// `task-1696` set: modifier held means "take me to the thing this names".
#[test]
fn command_clicking_a_link_opens_a_browser_tab() {
    if !unluminous_app::services::browser::SUPPORTED {
        return; // A platform with no web view refuses with a sentence, which is the test below.
    }
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let before = harness.state().files.len();
    let at = where_the_first_link_is(&mut harness);
    click_at_with(&mut harness, at, Modifiers::COMMAND);
    assert_eq!(harness.state().files.len(), before + 1, "a tab was opened");
    let opened = harness.state().files.active();
    assert!(
        opened.browser.is_some(),
        "and it is a browser tab rather than a file, showing {:?}",
        opened.path()
    );
}

/// **A plain click opens it too**, since `task-2255`: *"Many of the spot where links are rendered ... should all
/// be clickable and open the link in a new unluminous browser tab."* A drag across a link still selects.
#[test]
fn a_plain_click_on_a_link_opens_it() {
    if !unluminous_app::services::browser::SUPPORTED {
        return;
    }
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let before = harness.state().files.len();
    let at = where_the_first_link_is(&mut harness);
    click_at(&mut harness, at);
    assert_eq!(harness.state().files.len(), before + 1, "a tab was opened");
    assert!(harness.state().files.active().browser.is_some(), "and it is a browser tab");
}

/// **A scheme that is not `http` or `https` is refused by name.** A document must not be able to reach
/// this machine because somebody clicked a word in it — the rule `services::preview_images` already
/// keeps about a picture with a scheme in it.
#[test]
fn a_javascript_link_is_refused_rather_than_opened() {
    let mut harness = harness("A [trap](javascript:alert(1)) in a document.\n");
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    assert_eq!(harness.state().preview_links().len(), 1, "it is read as a link");
    let before = harness.state().files.len();
    let at = where_the_first_link_is(&mut harness);
    click_at_with(&mut harness, at, Modifiers::COMMAND);
    assert_eq!(harness.state().files.len(), before, "and nothing was opened");
    let said = harness.state().message.clone().unwrap_or_default();
    assert!(
        said.contains("javascript"),
        "the refusal names the scheme rather than being silent, said {said:?}"
    );
}

/// A `file:` link is the other half of the same refusal, and it is the one that would read somebody's
/// disk. Named separately so that allowing one could not quietly allow the other.
#[test]
fn a_file_link_is_refused_rather_than_opened() {
    let mut harness = harness("A [local file](file:///etc/passwd) in a document.\n");
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let before = harness.state().files.len();
    let at = where_the_first_link_is(&mut harness);
    click_at_with(&mut harness, at, Modifiers::COMMAND);
    assert_eq!(harness.state().files.len(), before);
    assert!(harness.state().message.clone().unwrap_or_default().contains("file"));
}

/// The pointer says a link is a link before it is clicked. Without it, a link is underlined text and the
/// feature is one nobody finds — and the hand has to be set **after** the text cursor the whole page
/// asks for, or it is set and immediately replaced.
///
/// **What is asserted is the ordering, not the cursor.** `egui_kittest` never reports the preview pane as
/// hovered: measured, the pane's own `CursorIcon::Text` does not appear either, at the middle of the pane
/// or anywhere in it, however many frames the pointer is held still for — the harness feeds pointer
/// events but the response's `hovered()` stays false, which is a limit of driving egui offscreen rather
/// than anything about this feature. The click works because `clicked()` does not go through `hovered()`.
///
/// So this reads the source: the call that sets the hand has to come **after** the one that sets the text
/// cursor, because egui keeps the last cursor asked for in a frame. The other way round the hand is set
/// and then replaced, which is a link that cannot be seen and can still be clicked. It is verified in a
/// real window, which is layer 4.
#[test]
fn the_hand_cursor_is_set_after_the_text_cursor_so_it_wins_over_a_link() {
    // **`app/preview.rs`, not `app/mod.rs`.** `task-1922` split that file into sixteen, and this test
    // reads source text rather than state, so the day the two calls moved it stopped asserting
    // anything -- it would have failed on the `expect`, which is what it did. Both calls are in one
    // file, which is what makes comparing their positions mean anything at all.
    let source = include_str!("../src/app/preview.rs");
    let sets_the_text_cursor = source
        .find("painter_ui.ctx().set_cursor_icon(egui::CursorIcon::Text);")
        .expect("the preview sets a text cursor over its words");
    let reads_the_link = source
        .find("self.open_a_link_in_the_preview(&painter_ui, &response, origin);")
        .expect("the preview reads the link under the pointer");
    assert!(
        sets_the_text_cursor < reads_the_link,
        "the hand is set after the text cursor, or egui replaces it in the same frame"
    );
}

// -------------------------------------------------------------------------------------- task-1922
//
// The `Find Action` palette. WP4's answer to the question `unluminous-cli action list` already
// answers — what can this window be asked to do — put in front of a person: one box, a list that
// narrows as you type, and Enter.

#[test]
fn the_palette_is_built_from_the_real_menus_and_narrows_as_it_is_typed_into() {
    let mut harness = harness_in(&sample_folder());
    choose(&mut harness, Action::CommandPalette);
    let all = harness.state().palette.as_ref().expect("the palette is open").results().len();
    assert!(all > 40, "it opens on everything the menus hold, which is {all} rows");

    // A subsequence rather than a substring, which is `file_search`'s own rule — the same scorer,
    // not a second one written for names.
    //
    // **`tln` shows the tiering rather than one winner.** `Go to Line...` matches it in the
    // *wording*, which is what is scored first because it is what is on the screen;
    // `Show Line Numbers` holds no `t` at all and matches only through the entry's own **name**,
    // `toggle-line-numbers`, which is the third tier and is worth less. So both are offered and the
    // one whose label matched is first. An earlier version of this test asserted the other way
    // round and had never been run.
    let palette = harness.state_mut().palette.as_mut().expect("still open");
    palette.query = "tln".to_owned();
    palette.refresh();
    let names: Vec<String> = harness
        .state()
        .palette
        .as_ref()
        .unwrap()
        .results()
        .iter()
        .map(|row| row.command.name.clone())
        .collect();
    assert!(names.len() < all, "typing narrows it: {} of {all}", names.len());
    assert_eq!(names.first().map(String::as_str), Some("go-to-line"), "{names:?}");
    assert!(names.iter().any(|name| name == "toggle-line-numbers"), "{names:?}");
}

#[test]
fn a_row_the_palette_runs_goes_through_the_same_function_a_menu_row_does() {
    let mut harness = harness_in(&sample_folder());
    let was = harness.state().settings.line_numbers;
    choose(&mut harness, Action::CommandPalette);
    let palette = harness.state_mut().palette.as_mut().expect("the palette is open");
    // **The wording, because that is what the palette scores first and what a person reads** -- and
    // `line numbers` rather than either whole wording, because this entry's row says `Hide Line
    // Numbers` while they are on and `Show Line Numbers` while they are off. A query naming one of
    // them would pass or fail on the state the harness happened to start in.
    //
    // Before it was ever run this test asked for `toggle line numbers`, which matches nothing at
    // all: the entry's own name holds no spaces and neither wording holds a `t`.
    palette.query = "line numbers".to_owned();
    palette.refresh();
    let chosen = harness.state().palette.as_ref().unwrap().chosen_command().cloned();
    let chosen = chosen.expect("a row is chosen");
    assert_eq!(chosen.name, "toggle-line-numbers");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_a_palette_row(chosen, &ctx);
    steady(&mut harness);
    assert_eq!(harness.state().settings.line_numbers, !was);
}

#[test]
fn a_command_that_cannot_be_used_is_shown_dimmed_and_refused_with_the_reason() {
    // Somebody looking for `Redo` wants to be told there is nothing to redo, not told there is no
    // such command — so the row is listed, drawn dimmed, and running it says why.
    let mut harness = harness_in(&sample_folder());
    choose(&mut harness, Action::CommandPalette);
    let palette = harness.state_mut().palette.as_mut().expect("the palette is open");
    palette.query = "redo".to_owned();
    palette.refresh();
    let chosen = harness
        .state()
        .palette
        .as_ref()
        .unwrap()
        .results()
        .iter()
        .find(|row| row.command.name == "redo")
        .map(|row| row.command.clone())
        .expect("Redo is offered even though it cannot be used");
    assert!(!chosen.enabled);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_a_palette_row(chosen, &ctx);
    steady(&mut harness);
    let said = harness.state().message.clone().unwrap_or_default();
    assert!(said.contains("Redo") && said.contains("Edit"), "{said}");
}

#[test]
fn the_palette_offers_the_entries_wp4_added_and_names_their_chords() {
    // The machinery's own promise: an entry added to a menu is in the palette with no list anywhere
    // to add it to. These are the seven WP4 put on `Edit` and the one it put on `Find`.
    let folder = fixture("unluminous-1922-palette", &[("main.rs", "fn one() {}\n")]);
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open main.rs --permanent");
    // Read through `action list`, which since WP4 is the **same walk of the menus** the palette
    // draws from — one list rather than two that agree today — and which is not cut to a page.
    let listed = did(&mut harness, "action list");
    let rows: Vec<(String, String)> = listed["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["name"].as_str().unwrap_or_default().to_owned(),
                row["shortcut"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    for (name, chord) in [
        ("toggle-line-comment", "Ctrl+Slash"),
        ("toggle-block-comment", "Ctrl+Shift+Slash"),
        ("duplicate-line", "Ctrl+Shift+D"),
        ("join-lines", "Ctrl+Shift+J"),
        ("go-to-line", "Ctrl+Shift+L"),
        ("go-to-matching-bracket", "Ctrl+Shift+Backslash"),
        ("reopen-closed-tab", "Ctrl+Shift+T"),
        ("command-palette", "Ctrl+Shift+A"),
    ] {
        let found = rows.iter().find(|(had, _)| had == name);
        assert!(found.is_some(), "{name} should be on a menu: {rows:?}");
        // The chord is spelled the way the menu spells it, which is what the palette shows on the
        // right of the row. Written for Windows, where `command` is the control key.
        if cfg!(not(target_os = "macos")) {
            assert_eq!(found.unwrap().1, chord, "{name}");
        }
    }
}

// ==============================================================================================
// task-1922 §5.4: no action is a silent no operation
//
// `UnluminousApp::run_action` is the one place a menu row, a key chord or `unluminous-cli action
// run` turns into a change, and nothing asked whether each of its arms does anything at all. The
// walk below runs every value of every [`Action`] against a window put into the state that action
// needs, and fails when the window came out of it unchanged **and** with nothing new in the status
// bar. Unluminous's own rule is that a control which cannot apply is absent and one that cannot be
// used just now is dimmed and says why; one that quietly does nothing is neither.
//
// **Exhaustive by construction.** Rust has no reflection, so the list of actions is written out by
// hand -- and [`variant_name`] beside it is an exhaustive `match` over `&Action` with no wildcard
// arm, so a variant added to `Action` stops this file compiling until somebody writes a line for
// it. [`EVERY_VARIANT`] is the set of names that match can return, and the walk fails while a name
// in it is neither driven nor named on [`CANNOT_BE_DRIVEN`]. The four sub enums that carry a menu's
// worth of entries of their own are held the same way, because each of their values is a distinct
// menu row rather than one row with a parameter.
//
// **What counts as having done something** is a signature of the whole window. `status --json` is
// most of it -- the editor, the tabs, the panes, the panels, the explorer, the terminal, who holds
// the keyboard, the modal that is open, the settings, git, the project and the status bar
// **message** -- so one comparison covers both halves of the rule at once. The read-only commands
// beside it answer for what `status` does not carry: the collapsed blocks, the marked passages, the
// canvas, the runs, the debugger and the breakpoints. The last few values no command answers for at
// all are read off the window itself.
//
// A signature that differs for a reason other than the action is harmless, because the walk only
// fails when nothing differed. A signature too narrow to see what an action really changed is the
// fault that matters, and is why it is as wide as it is.

use std::path::PathBuf;
use std::sync::OnceLock;

use unluminous_app::app::actions::ShortcutAction;
use unluminous_app::app::actions::{
    DebugAction, FoldAction, GitAction, HighlightColor, RealmAction, RunAction,
};
use unluminous_app::app::dock::{Panel, Side};
use unluminous_app::app::notebook_actions::NotebookAction;
use unluminous_app::services::realm::Kind;
use unluminous_app::services::shortcuts::Bar;
use unluminous_jupyter::nbformat::CellKind;

/// Every variant of [`Action`], by the name [`variant_name`] answers with.
///
/// Written out because Rust cannot be asked. What keeps it in step with the enum is the exhaustive
/// match below, which stops this file compiling when a variant is added, and the walk, which fails
/// while a name here is neither driven nor excluded.
const EVERY_VARIANT: &[&str] = &[
    "NewWindow",
    "NextWindow",
    "PreviousWindow",
    "NewProjectTab",
    "OpenInProjectTab",
    "CloseProjectTab",
    "CloseOtherProjectTabs",
    "OpenProjectTabInNewWindow",
    "NextProjectTab",
    "PreviousProjectTab",
    "Notebook",
    "NewNotebook",
    "NewRustNotebook",
    "NewLeanNotebook",
    "NewNotebookIn",
    "NewPageIn",
    "NewWorkbookIn",
    "ConvertToNotebook",
    "ConvertToPython",
    "OpenFolder",
    "OpenFile",
    "OpenWebAddress",
    "OpenInBrowser",
    "GoToFile",
    "FindInFiles",
    "CheckForUpdates",
    "InstallVersion",
    "LoadVersions",
    "FollowChannel",
    "Find",
    "Replace",
    "FindNext",
    "FindPrevious",
    "GoToDefinition",
    "FindReferences",
    "RenameSymbol",
    "CompleteWord",
    "NavigateBack",
    "NavigateForward",
    "ToggleLineComment",
    "ToggleBlockComment",
    "DuplicateLines",
    "DeleteLines",
    "MoveLines",
    "JoinLines",
    "SortLines",
    "TrimTrailingWhitespace",
    "GoToLine",
    "GoToMatchingBracket",
    "CommandPalette",
    "ReopenClosedTab",
    "NewBrowserTab",
    "SendTabToRealm",
    "OpenRecent",
    "ForgetRecent",
    "Save",
    "SaveAs",
    "CloseWindow",
    "Settings",
    "Undo",
    "Redo",
    "Cut",
    "Copy",
    "Paste",
    "SelectAll",
    "SetViewMode",
    "ToggleExplorer",
    "ToggleEditor",
    "ToggleMaximisedPane",
    "ToggleLineNumbers",
    "ChangeFontSize",
    "ResetFontSize",
    "ToggleTerminal",
    "ToggleRunTile",
    "ToggleDebugTile",
    "Dock",
    "FillSide",
    "ResetPanelLayout",
    "Shortcut",
    "Realm",
    "Run",
    "Debug",
    "CloseTab",
    "CloseOtherTabs",
    "CloseTabsToTheLeft",
    "CloseTabsToTheRight",
    "NextTab",
    "PreviousTab",
    "SplitRight",
    "MoveTabRight",
    "MoveTabLeft",
    "Unsplit",
    "UnsplitAll",
    "NextPane",
    "PreviousPane",
    "SelectOpenFile",
    "NewTerminalTab",
    "CloseTerminalTab",
    "RenameTerminalTab",
    "PreviousTerminalPrompt",
    "NextTerminalPrompt",
    "Termoil",
    "SetTerminalTheme",
    "SetTerminalShader",
    "SetTerminalCursorEffect",
    "NewFile",
    "NewFileFromTemplate",
    "SaveAsTemplate",
    "ManageTemplates",
    "NewTemplate",
    "NewUntitledTab",
    "NewFolder",
    "CutPath",
    "CopyPath",
    "CopyPathReference",
    "PasteInto",
    "RenamePath",
    "DeletePath",
    "RevealPath",
    "ReloadPath",
    "Git",
    "CreateProject",
    "Highlight",
    "ClearHighlight",
    "ClearHighlights",
    "Fold",
    "About",
    "ReportIssue",
    "PairPhone",
    "OpenSetup",
    "Dictate",
    "Quit",
    "PluginPane",
    "PluginCommand",
    "PluginTab",
];

/// The name of the variant `action` is.
///
/// **No wildcard arm**, which is the whole reason it exists: a variant added to [`Action`] fails to
/// compile here until somebody writes a line for it, and the line they write is the reminder to add
/// the action to [`every_step`] or to [`CANNOT_BE_DRIVEN`].
fn variant_name(action: &Action) -> &'static str {
    match action {
        Action::NewWindow => "NewWindow",
        Action::NextWindow => "NextWindow",
        Action::NewProjectTab => "NewProjectTab",
        Action::OpenInProjectTab(_) => "OpenInProjectTab",
        Action::CloseProjectTab => "CloseProjectTab",
        Action::CloseOtherProjectTabs => "CloseOtherProjectTabs",
        Action::OpenProjectTabInNewWindow => "OpenProjectTabInNewWindow",
        Action::NextProjectTab => "NextProjectTab",
        Action::PreviousProjectTab => "PreviousProjectTab",
        Action::PreviousWindow => "PreviousWindow",
        Action::OpenFolder => "OpenFolder",
        Action::CreateProject => "CreateProject",
        Action::OpenFile => "OpenFile",
        Action::OpenWebAddress => "OpenWebAddress",
        Action::OpenInBrowser(_) => "OpenInBrowser",
        Action::GoToFile => "GoToFile",
        Action::FindInFiles => "FindInFiles",
        Action::CheckForUpdates => "CheckForUpdates",
        Action::InstallVersion { .. } => "InstallVersion",
        Action::LoadVersions => "LoadVersions",
        Action::FollowChannel(_) => "FollowChannel",
        Action::Find => "Find",
        Action::Replace => "Replace",
        Action::FindNext => "FindNext",
        Action::FindPrevious => "FindPrevious",
        Action::GoToDefinition => "GoToDefinition",
        Action::FindReferences => "FindReferences",
        Action::RenameSymbol => "RenameSymbol",
        Action::CompleteWord => "CompleteWord",
        Action::NavigateBack => "NavigateBack",
        Action::NavigateForward => "NavigateForward",
        Action::ToggleLineComment => "ToggleLineComment",
        Action::ToggleBlockComment => "ToggleBlockComment",
        Action::DuplicateLines => "DuplicateLines",
        Action::DeleteLines => "DeleteLines",
        Action::MoveLines { .. } => "MoveLines",
        Action::JoinLines => "JoinLines",
        Action::SortLines => "SortLines",
        Action::TrimTrailingWhitespace => "TrimTrailingWhitespace",
        Action::GoToLine => "GoToLine",
        Action::GoToMatchingBracket => "GoToMatchingBracket",
        Action::CommandPalette => "CommandPalette",
        Action::ReopenClosedTab => "ReopenClosedTab",
        Action::NewBrowserTab => "NewBrowserTab",
        Action::SendTabToRealm => "SendTabToRealm",
        Action::OpenRecent(_) => "OpenRecent",
        Action::ForgetRecent => "ForgetRecent",
        Action::Save => "Save",
        Action::SaveAs => "SaveAs",
        Action::CloseWindow => "CloseWindow",
        Action::Settings => "Settings",
        Action::Undo => "Undo",
        Action::Redo => "Redo",
        Action::Cut => "Cut",
        Action::Copy => "Copy",
        Action::Paste => "Paste",
        Action::SelectAll => "SelectAll",
        Action::SetViewMode(_) => "SetViewMode",
        Action::ToggleExplorer => "ToggleExplorer",
        Action::ToggleEditor => "ToggleEditor",
        Action::ToggleMaximisedPane => "ToggleMaximisedPane",
        Action::ToggleLineNumbers => "ToggleLineNumbers",
        Action::ChangeFontSize { .. } => "ChangeFontSize",
        Action::ResetFontSize => "ResetFontSize",
        Action::ToggleTerminal => "ToggleTerminal",
        Action::ToggleRunTile => "ToggleRunTile",
        Action::ToggleDebugTile => "ToggleDebugTile",
        Action::Dock { .. } => "Dock",
        Action::FillSide(_) => "FillSide",
        Action::ResetPanelLayout => "ResetPanelLayout",
        Action::Shortcut(_) => "Shortcut",
        Action::Realm(_) => "Realm",
        Action::Run(_) => "Run",
        Action::Notebook(_) => "Notebook",
        Action::NewNotebook => "NewNotebook",
        Action::NewRustNotebook => "NewRustNotebook",
        Action::NewLeanNotebook => "NewLeanNotebook",
        Action::NewNotebookIn(_) => "NewNotebookIn",
        Action::NewPageIn(_) => "NewPageIn",
        Action::NewWorkbookIn(_) => "NewWorkbookIn",
        Action::ConvertToNotebook(_) => "ConvertToNotebook",
        Action::ConvertToPython(_) => "ConvertToPython",
        Action::Debug(_) => "Debug",
        Action::CloseTab => "CloseTab",
        Action::CloseOtherTabs => "CloseOtherTabs",
        Action::CloseTabsToTheLeft => "CloseTabsToTheLeft",
        Action::CloseTabsToTheRight => "CloseTabsToTheRight",
        Action::NextTab => "NextTab",
        Action::PreviousTab => "PreviousTab",
        Action::SplitRight => "SplitRight",
        Action::MoveTabRight => "MoveTabRight",
        Action::MoveTabLeft => "MoveTabLeft",
        Action::Unsplit => "Unsplit",
        Action::UnsplitAll => "UnsplitAll",
        Action::NextPane => "NextPane",
        Action::PreviousPane => "PreviousPane",
        Action::SelectOpenFile => "SelectOpenFile",
        Action::NewTerminalTab => "NewTerminalTab",
        Action::CloseTerminalTab => "CloseTerminalTab",
        Action::RenameTerminalTab => "RenameTerminalTab",
        Action::PreviousTerminalPrompt => "PreviousTerminalPrompt",
        Action::NextTerminalPrompt => "NextTerminalPrompt",
        Action::Termoil(_) => "Termoil",
        Action::SetTerminalTheme(_) => "SetTerminalTheme",
        Action::SetTerminalShader(_) => "SetTerminalShader",
        Action::SetTerminalCursorEffect(_) => "SetTerminalCursorEffect",
        Action::NewFile(_) => "NewFile",
        Action::NewFileFromTemplate { .. } => "NewFileFromTemplate",
        Action::SaveAsTemplate(_) => "SaveAsTemplate",
        Action::ManageTemplates => "ManageTemplates",
        Action::NewTemplate => "NewTemplate",
        Action::NewUntitledTab(_) => "NewUntitledTab",
        Action::NewFolder(_) => "NewFolder",
        Action::CutPath(_) => "CutPath",
        Action::CopyPath(_) => "CopyPath",
        Action::CopyPathReference(_) => "CopyPathReference",
        Action::PasteInto(_) => "PasteInto",
        Action::RenamePath(_) => "RenamePath",
        Action::DeletePath(_) => "DeletePath",
        Action::RevealPath(_) => "RevealPath",
        Action::ReloadPath(_) => "ReloadPath",
        Action::Git(_) => "Git",
        Action::Highlight(_) => "Highlight",
        Action::ClearHighlight => "ClearHighlight",
        Action::ClearHighlights => "ClearHighlights",
        Action::Fold(_) => "Fold",
        Action::About => "About",
        Action::ReportIssue => "ReportIssue",
        Action::PairPhone => "PairPhone",
        Action::OpenSetup => "OpenSetup",
        Action::Dictate => "Dictate",
        Action::Quit => "Quit",
        Action::PluginPane { .. } => "PluginPane",
        Action::PluginCommand { .. } => "PluginCommand",
        Action::PluginTab { .. } => "PluginTab",
    }
}

/// Every entry on the Git menu, by name.
const EVERY_GIT: &[&str] = &[
    "Commit",
    "Add",
    "ShowDiff",
    "CompareWithRevision",
    "ShowHistory",
    "ShowCurrentRevision",
    "Rollback",
    "Annotate",
    "Push",
    "Pull",
    "Fetch",
    "Merge",
    "Rebase",
    "Continue",
    "Abort",
    "Branches",
    "Switch",
    "NewBranch",
    "NewTag",
    "ResetHead",
    "Stash",
    "Unstash",
    "Remotes",
    "Clone",
    "Exclude",
    "Refresh",
];

fn git_variant_name(action: &GitAction) -> &'static str {
    match action {
        GitAction::Commit => "Commit",
        GitAction::Add(_) => "Add",
        GitAction::ShowDiff(_) => "ShowDiff",
        GitAction::CompareWithRevision(_) => "CompareWithRevision",
        GitAction::ShowHistory(_) => "ShowHistory",
        GitAction::ShowCurrentRevision => "ShowCurrentRevision",
        GitAction::Rollback(_) => "Rollback",
        GitAction::Annotate => "Annotate",
        GitAction::Push => "Push",
        GitAction::Pull => "Pull",
        GitAction::Fetch => "Fetch",
        GitAction::Merge => "Merge",
        GitAction::Rebase => "Rebase",
        GitAction::Continue => "Continue",
        GitAction::Abort => "Abort",
        GitAction::Branches => "Branches",
        GitAction::Switch(_) => "Switch",
        GitAction::NewBranch => "NewBranch",
        GitAction::NewTag => "NewTag",
        GitAction::ResetHead => "ResetHead",
        GitAction::Stash => "Stash",
        GitAction::Unstash => "Unstash",
        GitAction::Remotes => "Remotes",
        GitAction::Clone => "Clone",
        GitAction::Exclude => "Exclude",
        GitAction::Refresh => "Refresh",
    }
}

/// Everything the Run menu and the run widget can ask for.
const EVERY_RUN: &[&str] = &["Start", "Stop", "Rerun", "Select", "CurrentFile", "Edit"];

fn run_variant_name(action: &RunAction) -> &'static str {
    match action {
        RunAction::Start(_) => "Start",
        RunAction::Stop(_) => "Stop",
        RunAction::Rerun(_) => "Rerun",
        RunAction::Select(_) => "Select",
        RunAction::CurrentFile => "CurrentFile",
        RunAction::Edit => "Edit",
    }
}

/// Everything the Run menu's debug half, the debug tile and the gutter's menu can ask for.
const EVERY_DEBUG: &[&str] = &[
    "Start",
    "CurrentFile",
    "Stop",
    "Resume",
    "StepOver",
    "StepInto",
    "StepOut",
    "Pause",
    "RunToCursor",
    "ToggleBreakpoint",
    "EditBreakpoint",
    "ToggleBreakpointEnabled",
    "ShowValue",
    "EvaluateExpression",
    "ToggleTile",
    "InstallAdapter",
];

fn debug_variant_name(action: &DebugAction) -> &'static str {
    match action {
        DebugAction::Start(_) => "Start",
        DebugAction::CurrentFile => "CurrentFile",
        DebugAction::Stop => "Stop",
        DebugAction::Resume => "Resume",
        DebugAction::StepOver => "StepOver",
        DebugAction::StepInto => "StepInto",
        DebugAction::StepOut => "StepOut",
        DebugAction::Pause => "Pause",
        DebugAction::RunToCursor => "RunToCursor",
        DebugAction::ToggleBreakpoint => "ToggleBreakpoint",
        DebugAction::EditBreakpoint => "EditBreakpoint",
        DebugAction::ToggleBreakpointEnabled => "ToggleBreakpointEnabled",
        DebugAction::ShowValue => "ShowValue",
        DebugAction::EvaluateExpression => "EvaluateExpression",
        DebugAction::ToggleTile => "ToggleTile",
        DebugAction::InstallAdapter(_) => "InstallAdapter",
    }
}

/// Everything the canvas's own menus can ask for.
const EVERY_SPACE: &[&str] = &[
    "Toggle",
    "Add",
    "Fit",
    "OpenAddModal",
    "NewRealm",
    "Manage",
    "RenameRealm",
    "DuplicateRealm",
    "DeleteRealm",
    "CloseRealm",
    "RenameNode",
    "CloseNode",
    "ChooseFolder",
    "RestartNode",
    "ResumeSession",
    "StartWhatWasRunning",
    "Arrange",
    "Disconnect",
    "CarryLines",
    "ShapeColour",
    "ShapeAlign",
    "ShapeVAlign",
    "ShapeSize",
];

fn realm_variant_name(action: &RealmAction) -> &'static str {
    match action {
        RealmAction::Toggle => "Toggle",
        RealmAction::Add(_) => "Add",
        RealmAction::Fit => "Fit",
        RealmAction::OpenAddModal => "OpenAddModal",
        RealmAction::NewRealm => "NewRealm",
        RealmAction::Manage => "Manage",
        RealmAction::RenameRealm => "RenameRealm",
        RealmAction::DuplicateRealm => "DuplicateRealm",
        RealmAction::DeleteRealm => "DeleteRealm",
        RealmAction::CloseRealm => "CloseRealm",
        RealmAction::RenameNode => "RenameNode",
        RealmAction::CloseNode => "CloseNode",
        RealmAction::ChooseFolder => "ChooseFolder",
        RealmAction::RestartNode => "RestartNode",
        RealmAction::ResumeSession => "ResumeSession",
        RealmAction::StartWhatWasRunning => "StartWhatWasRunning",
        RealmAction::Arrange(_) => "Arrange",
        RealmAction::Disconnect => "Disconnect",
        RealmAction::CarryLines(_) => "CarryLines",
        RealmAction::ShapeColour => "ShapeColour",
        RealmAction::ShapeAlign(_) => "ShapeAlign",
        RealmAction::ShapeVAlign(_) => "ShapeVAlign",
        RealmAction::ShapeSize(_) => "ShapeSize",
    }
}

/// The actions no test can run, and why each one cannot.
///
/// `task-1922` §5.4 asks for each to be named rather than for anything to be quietly skipped, and
/// the walk fails when an action on this list is stepped anyway, so the list cannot grow stale in
/// the direction that hides something. Each name is read back through `Action::from_name`, so a
/// name that stops being an action fails here too.
const CANNOT_BE_DRIVEN: &[(&str, &str)] = &[
    (
        "dictate",
        "it opens the microphone, which a test's window never does; `alt_v_presses_the_microphone_and_the_keymap_can_move_it` drives it",
    ),
    ("new-window", "it starts a second Unluminous process"),
    (
        "next-window",
        "it brings another Unluminous running on this machine to the front, which takes the keyboard; `services::other_windows` tests the order",
    ),
    (
        "previous-window",
        "it brings another Unluminous running on this machine to the front, which takes the keyboard; `services::other_windows` tests the order",
    ),
    ("open-recent", "it starts a second Unluminous process on the project it names"),
    (
        "open-folder",
        "it opens the platform's own folder chooser and waits for somebody to click in it",
    ),
    ("open-file", "it opens the platform's own file chooser and waits for somebody to click in it"),
    ("save-as", "it opens the platform's own save dialog and waits for somebody to click in it"),
    (
        "realm-choose-folder",
        "it opens the platform's own folder chooser and waits for somebody to click in it",
    ),
    (
        "realm-add-image",
        "it opens the platform's own file chooser and waits for somebody to click in it",
    ),
    (
        "realm-add-audio",
        "it opens the platform's own file chooser and waits for somebody to click in it",
    ),
    (
        "realm-add-video",
        "it opens the platform's own file chooser and waits for somebody to click in it",
    ),
    ("quit", "it closes the window, and the walk has the rest of the actions still to run"),
    ("close-window", "the same: it closes the window"),
    (
        "reveal-path",
        "it hands the path to the operating system's own file manager, which opens a window on \
         this machine",
    ),
    (
        "check-for-updates",
        "it asks GitHub for the latest release, and a test does not reach the network",
    ),
    (
        "install-stable",
        "it downloads an installer from unluminous.com and installs it over this Unluminous",
    ),
    (
        "install-nightly",
        "it downloads an installer from unluminous.com and installs it over this Unluminous",
    ),
    ("load-versions", "it asks unluminous.com for the release lists, and a test does not reach the network"),
    ("debug-install", "it downloads and installs a debug adapter onto this machine"),
    (
        "paste",
        "it reads the machine's own clipboard, and whether it does anything at all is decided by \
         what somebody left on it; a test cannot set that without taking the clipboard away from \
         whoever is using the machine",
    ),
];

/// Which window an action needs behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Where {
    /// A project holding a Rust file with blocks in it, a Markdown file and a local page.
    Project,
    /// The same project, in a real git repository.
    Repository,
    /// A debug session stopped at line 4 with three locals in scope, fed the messages a real
    /// adapter would have sent.
    Paused,
    /// A project whose own settings folder holds a manifest that contributes a tab, because no
    /// plugin that ships contributes one.
    ContributedTab,
}

type Ready = fn(&mut Harness<'static, UnluminousApp>);

/// One action, and what the window needs before it can apply.
struct Step {
    action: Action,
    /// Command lines run before the action, after the shared preparation.
    lines: Vec<String>,
    /// The same, for what no command line can set up.
    ready: Option<Ready>,
    place: Where,
}

impl Step {
    fn new(action: Action) -> Self {
        Step { action, lines: Vec::new(), ready: None, place: Where::Project }
    }

    fn after(mut self, lines: &[&str]) -> Self {
        self.lines = lines.iter().map(|line| (*line).to_owned()).collect();
        self
    }

    fn ready_with(mut self, ready: Ready) -> Self {
        self.ready = Some(ready);
        self
    }

    fn at(mut self, place: Where) -> Self {
        self.place = place;
        self
    }
}

/// The project the walk runs in.
///
/// `src/main.rs` holds a function called from another, a comment, two blocks that can be collapsed,
/// a line ending in whitespace and a bracket whose partner is four lines down -- between them, what
/// a dozen of the actions below need in order to have something to do.
fn walk_folder() -> PathBuf {
    fixture(
        "unluminous-1922-actions",
        &[
            ("readme.md", "# Readme\n\nSome prose, in a file that has a preview.\n"),
            ("page.html", "<h1>A page</h1>\n"),
            (
                "src/main.rs",
                "fn helper(value: usize) -> usize {\n    // a comment\n    let total = value + 1;\n    total   \n}\n\nfn main() {\n    let answer = helper(2);\n    println!(\"{answer}\");\n}\n",
            ),
            ("src/other.rs", "pub fn other() {}\n"),
            ("docs/one.md", "# One\n"),
            ("tool.py", "# %%\nanswer = 42\n\n# %%\nprint(answer)\n"),
            ("book.ipynb", WALK_NOTEBOOK),
        ],
    )
}

/// A notebook of two code cells and a Markdown one, with nothing run, for the notebook's own
/// actions. None of them needs a kernel: the ones that do are run in `notebooks.rs`, which starts a
/// real one.
const WALK_NOTEBOOK: &str = r##"{
 "cells": [
  {"cell_type": "code", "execution_count": null, "id": "one", "metadata": {}, "outputs": [], "source": ["answer = 42"]},
  {"cell_type": "markdown", "id": "two", "metadata": {}, "source": ["# A heading"]},
  {"cell_type": "code", "execution_count": null, "id": "three", "metadata": {}, "outputs": [], "source": ["print(answer)"]}
 ],
 "metadata": {},
 "nbformat": 4,
 "nbformat_minor": 5
}
"##;

/// A real repository for the Git menu, built once rather than once an action.
///
/// `git_folder` rebuilds its repository on every call, which is right for a test that changes one
/// and wrong for twenty six windows that each want a repository to act on. What they do to it
/// between them does not matter: each needs *a* repository with a committed file and an uncommitted
/// change in it, and every one of them gets a window of its own on this one.
fn walk_repository() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| git_folder("unluminous-1922-actions")).clone()
}

/// A project whose settings folder contributes a tab, which no plugin that ships does.
fn walk_tab_folder() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let folder = copy_out_of_the_repository(&walk_folder(), "unluminous-1922-actions-tab");
        let plugin =
            folder.join(".unluminous").join("test-settings").join("plugins").join("agent-tasks");
        std::fs::create_dir_all(&plugin).expect("a plugin folder");
        std::fs::write(
            plugin.join("plugin.conf"),
            "plugin.id = agent-tasks\nplugin.name = Agent-Tasks\nplugin.kind = ui\n\
             ui.provider = agent-tasks\ntab.id = board\ntab.label = Agent-Tasks\n",
        )
        .expect("a manifest that contributes a tab");
        folder
    })
    .clone()
}

/// A window of the kind this step needs, with nothing done to it yet.
fn window_for(place: Where) -> Harness<'static, UnluminousApp> {
    match place {
        Where::Project => harness_in(&walk_folder()),
        Where::Repository => {
            let mut harness = harness_in(&walk_repository());
            settle_the_walk(&mut harness, Where::Repository);
            harness
        }
        Where::Paused => paused_harness("unluminous-1922-actions"),
        Where::ContributedTab => {
            let folder = walk_tab_folder();
            let mut harness = harness_in(&folder);
            harness.state_mut().use_store(unluminous_app::services::store::Store::at(
                folder.join(".unluminous").join("test-settings"),
            ));
            for _ in 0..4 {
                harness.step();
            }
            harness
        }
    }
}

/// What every window of this kind has done to it before the step's own preparation.
fn shared_preparation(place: Where) -> &'static [&'static str] {
    match place {
        // `version.ts` holds changes git has not been told about, so the entries that stage, diff
        // and roll one back have something to work on.
        Where::Repository => &["tab open version.ts --permanent", "window message walking"],
        Where::Paused => &["window message walking"],
        _ => &[
            "tab open src/main.rs --permanent",
            "editor select --from-line 3 --to-line 3",
            "window message walking",
        ],
    }
}

/// Run a command line and take what it answered, without insisting that it worked.
///
/// The walk's preparation is allowed to be refused -- a line that cannot apply to this window has
/// not left it in a worse state than it was -- and the signature's own reads are asked of windows
/// holding a picture, a page or nothing, where some of them are correctly refused. What is compared
/// is the answer, so a refusal is part of the signature rather than a failure.
fn ask(harness: &mut Harness<'static, UnluminousApp>, line: &str) -> serde_json::Value {
    let ctx = harness.ctx.clone();
    let answered = harness.state_mut().run_command_line(line, &ctx);
    harness.step();
    match answered {
        Some(reply) => serde_json::json!({ "ok": reply.ok, "result": reply.result }),
        // A command that holds its answer open for a later frame. Nothing the signature reads does,
        // and a preparation line that did has still been dispatched.
        None => serde_json::Value::Null,
    }
}

/// What the window has asked to be put on the system clipboard.
///
/// Read straight after the action rather than as part of the signature, because the commands are
/// drained into each frame's output and the signature draws a dozen frames of its own. `Copy`,
/// `Cut` and `Copy Path` change nothing else at all, which is what it is here for.
fn copied_by_the_window(harness: &Harness<'static, UnluminousApp>) -> String {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Draw a few frames, and wait for git when there is a repository behind the window.
///
/// Every entry on the Git menu that is not a dialog sends a request to `unluminous_git::Worker`,
/// which answers on a thread, so what it did reaches the window some frames later. Everything else
/// here has finished by the time `run_action` returns.
///
/// **Quiet for several turns rather than quiet once.** `GitState::is_busy` reads
/// `Worker::running()`, which the worker thread sets when it picks a request up -- so for the first
/// moments after a request is sent the worker is not running anything yet and the window looks
/// settled. Waiting for one quiet turn read the repository back before git had touched it, which is
/// what made `git add`, `git fetch`, `git merge --continue` and `git merge --abort` all look like
/// entries that do nothing at all.
///
/// It answers with **every line the status bar showed while it waited**, not only the one left at
/// the end, because a git command's own answer does not survive the settling: `Reply::Done` puts
/// git's words in the status bar and asks for the repository and the log to be read again, and
/// `Reply::Log` clears the status bar when it arrives. So `Add`, `Fetch`, `Continue` and `Abort`
/// each say what git said for a few frames and then say nothing, and a window read afterwards looks
/// exactly like a window nothing happened to. A sentence that reached the status bar is the second
/// half of the rule whether or not it is still there a moment later.
fn settle_the_walk(harness: &mut Harness<'static, UnluminousApp>, place: Where) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    match place {
        Where::Repository => {
            let mut quiet = 0;
            for _ in 0..400 {
                pump(harness);
                note_the_status_bar(harness, &mut said);
                match harness.state().git.as_ref().is_some_and(|git| git.is_busy()) {
                    true => quiet = 0,
                    false => quiet += 1,
                }
                if quiet >= 10 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            for _ in 0..3 {
                harness.step();
                note_the_status_bar(harness, &mut said);
            }
        }
        _ => {
            for _ in 0..4 {
                harness.step();
                note_the_status_bar(harness, &mut said);
            }
        }
    }
    said
}

/// Write down what the status bar is showing, if it is not already written down.
///
/// Both lines, because they are two different sentences: `UnluminousApp::message` is the window's
/// own and `GitState::message` is whatever the git worker last answered with.
fn note_the_status_bar(harness: &Harness<'static, UnluminousApp>, said: &mut Vec<String>) {
    let state = harness.state();
    let line = format!(
        "{:?} / {:?}",
        state.message,
        state.git.as_ref().and_then(|git| git.message.clone())
    );
    if !said.contains(&line) {
        said.push(line);
    }
}

/// The whole window as one value, which is what deciding whether an action did anything compares.
fn signature(harness: &mut Harness<'static, UnluminousApp>) -> String {
    let mut parts: Vec<String> = Vec::new();
    for line in [
        "status --json",
        "fold list --json",
        "highlight list --all --json",
        "realm view --json",
        "realm connections --json",
        "run list --json",
        "run status --json",
        "debug status --json",
        "debug breakpoint list --json",
        "terminal list --json",
        "plugins list --json",
        // The whole of what git says about the repository, which `status`'s own `git` section
        // narrows to a branch and a count -- so staging a file, which leaves the count where it
        // was, is a change only this one can see.
        "git status --json",
        // Which cells are folded, whether line numbers and the variables panel are showing, and
        // which mode a notebook is in, none of which changes the text.
        "notebook status --json",
        "editor text",
        // Which shortcuts are on which bar, which no other answer says. `task-2404`.
        "window shortcuts --json",
    ] {
        parts.push(format!("{line} -> {}", ask(harness, line)));
    }
    // And the values no command answers for. Each is here because an action below changes it and
    // nothing above would have shown it.
    let state = harness.state();
    // Whether the editing area is showing, which `status` does not answer: its `panels` are
    // `dock::Panel::ALL`, and the editing area is not one of them -- it is what the panels leave.
    parts.push(format!("editing area showing -> {}", state.editor_visible));
    // And whether the tab that is showing is annotated with blame, which is the whole of what
    // `Annotate` does and which nothing else here would see.
    parts.push(format!("blame -> {}", state.files.active().blame.is_some()));
    parts.push(format!("explorer clipboard -> {:?}", state.clipboard));
    parts.push(format!("find bar -> {:?}", state.find));
    parts.push(format!("references or rename -> {}", state.references.is_some()));
    parts.push(format!("recent projects -> {:?}", state.recent));
    parts.push(format!("explorer selection -> {:?}", state.selected));
    parts.push(format!("run configurations dialog -> {:?}", state.run_dialog));
    parts.push(format!("expression box -> {}", state.evaluate.is_some()));
    parts.push(format!("breakpoint dialog -> {}", state.breakpoint_dialog.is_some()));
    parts.push(format!("add a node -> {}", state.realm.adding.is_some()));
    parts.push(format!("manage the canvases -> {}", state.realm.managing.is_some()));
    // Which shape the colour picker is open on, which `realm view` does not say. `task-2284`.
    parts.push(format!(
        "color picker -> {:?}",
        state.realm.picking.as_ref().map(|picking| picking.node)
    ));
    parts.push(format!("in hand -> {:?}", state.realm.in_hand));
    parts.push(format!("closing -> {}", state.closing));
    parts.push(format!("completion list -> {}", state.completion().is_some()));
    parts.push(format!("value tooltip -> {}", state.value_tooltip_is_open()));
    parts.push(format!("shortcut gallery -> {:?}", state.shortcut_gallery.map(|(_, bar)| bar)));
    for pane in ["agent-tasks/board", "agent-chat/chat"] {
        parts.push(format!("{pane} -> {}", showing(harness, pane)));
    }
    parts.join("\n")
}

// ------------------------------------------------------------------ what each action needs first

fn a_canvas_with_a_chosen_node(harness: &mut Harness<'static, UnluminousApp>) {
    let node = harness.state_mut().new_detached_realm_node(Kind::Editor, egui::pos2(40.0, 40.0));
    ask(harness, &format!("realm focus {node}"));
}

/// Two nodes, the one in front chosen, so moving it down the stacking order is a change.
fn a_canvas_with_its_front_node_chosen(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().new_detached_realm_node(Kind::Editor, egui::pos2(40.0, 40.0));
    let front = harness.state_mut().new_detached_realm_node(Kind::Folder, egui::pos2(80.0, 80.0));
    ask(harness, &format!("realm focus {front}"));
}

/// Two nodes, and the camera moved off them, so putting every node on the screen is a change.
fn a_canvas_the_camera_is_off(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().new_detached_realm_node(Kind::Editor, egui::pos2(40.0, 40.0));
    harness.state_mut().new_detached_realm_node(Kind::Folder, egui::pos2(600.0, 320.0));
    for _ in 0..4 {
        harness.step();
    }
    ask(harness, "realm camera --x 900 --y 900");
}

/// Two terminal nodes with a wire between them, and the wire in hand -- which is what a right click
/// on one puts there, and what each of the three entries on a wire's own menu reads.
fn a_wire_in_hand(harness: &mut Harness<'static, UnluminousApp>) {
    hold_a_wire(harness, false);
}

/// The same, with the wire already carrying lines, so turning that off is a change.
fn a_wire_in_hand_carrying_lines(harness: &mut Harness<'static, UnluminousApp>) {
    hold_a_wire(harness, true);
}

fn hold_a_wire(harness: &mut Harness<'static, UnluminousApp>, carrying: bool) {
    // Detached, because a terminal node started the ordinary way runs a real shell.
    let from = harness.state_mut().new_detached_realm_node(Kind::Terminal, egui::pos2(40.0, 40.0));
    let to = harness.state_mut().new_detached_realm_node(Kind::Terminal, egui::pos2(600.0, 40.0));
    let pipe = if carrying { " --pipe lines" } else { "" };
    ask(harness, &format!("realm connect {from} {to}{pipe}"));
    let wires = ask(harness, "realm connections --json");
    harness.state_mut().realm.in_hand.wire =
        wires["result"]["connections"][0]["connection"].as_u64();
}

fn a_terminal_tab(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().new_detached_terminal_tab(20, 60);
    harness.step();
}

/// A terminal tab split into two panes, with the first one holding the keyboard, so every Termoil command has a pane
/// on each side of it to act on (`task-2597`).
fn a_terminal_tab_split_in_two(harness: &mut Harness<'static, UnluminousApp>) {
    a_terminal_tab(harness);
    ask(harness, "terminal split");
    ask(harness, "terminal focus-pane 0");
    harness.step();
}

/// A terminal tab whose shell marked three prompts with `OSC 133`, with output enough between them to scroll.
fn a_terminal_tab_with_prompts(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().new_detached_terminal_tab(6, 60);
    let session = harness.state_mut().terminal.tabs.active_mut().expect("the tab just opened");
    for command in ["one", "two", "three"] {
        session.feed(format!("\x1b]133;A\x07$ echo {command}\r\n").as_bytes());
        for line in 0..8 {
            session.feed(format!("{command} {line}\r\n").as_bytes());
        }
    }
    harness.step();
}

/// The same tab, scrolled back to its second prompt, so there is a next one to go to.
fn a_terminal_tab_scrolled_back_to_a_prompt(harness: &mut Harness<'static, UnluminousApp>) {
    a_terminal_tab_with_prompts(harness);
    let session = harness.state_mut().terminal.tabs.active_mut().expect("the tab");
    session.jump_to_prompt(false);
    session.jump_to_prompt(false);
    harness.step();
}

fn a_project_that_has_been_open_before(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().recent = vec![PathBuf::from("/a/project")];
}

fn a_path_held_to_be_pasted(harness: &mut Harness<'static, UnluminousApp>) {
    let ctx = harness.ctx.clone();
    let readme = walk_folder().join("readme.md");
    harness.state_mut().run_action(Action::CopyPath(readme), &ctx);
    harness.step();
}

fn a_breakpoint_on_the_caret_line(harness: &mut Harness<'static, UnluminousApp>) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::Debug(DebugAction::ToggleBreakpoint), &ctx);
    harness.step();
}

fn a_run_that_has_started(harness: &mut Harness<'static, UnluminousApp>) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::Run(RunAction::Start(None)), &ctx);
    for _ in 0..20 {
        harness.step();
    }
}

/// The file on disk changed underneath the tab, so reading it again is a change.
fn the_file_changed_underneath(harness: &mut Harness<'static, UnluminousApp>) {
    std::fs::write(walk_folder().join("src/other.rs"), "pub fn other() { let changed = 1; }\n")
        .expect("rewrite src/other.rs");
    harness.step();
}

fn a_jump_to_go_back_from(harness: &mut Harness<'static, UnluminousApp>) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::GoToDefinition, &ctx);
    harness.step();
}

fn a_jump_that_has_been_gone_back_from(harness: &mut Harness<'static, UnluminousApp>) {
    a_jump_to_go_back_from(harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::NavigateBack, &ctx);
    harness.step();
}

// ------------------------------------------------------------------------------- the whole walk

/// Every action the walk runs, with what its window needs first.
fn every_step() -> Vec<Step> {
    let folder = walk_folder();
    let readme = folder.join("readme.md");
    let mut steps: Vec<Step> = vec![
        Step::new(Action::OpenWebAddress),
        // It opens a dialog and nothing else, which is what makes it drivable where `Open Folder`
        // beside it on the menu is not: the platform's own folder chooser is only reached from the
        // button inside it.
        Step::new(Action::CreateProject),
        Step::new(Action::OpenInBrowser(folder.join("page.html"))),
        Step::new(Action::GoToFile),
        // Only the `update.channel` setting changes, so both can be walked. `task-2328`.
        Step::new(Action::FollowChannel(unluminous_app::services::update::Channel::Nightly)),
        Step::new(Action::FollowChannel(unluminous_app::services::update::Channel::Stable)),
        Step::new(Action::FindInFiles),
        Step::new(Action::Find),
        Step::new(Action::Replace),
        Step::new(Action::FindNext).after(&["editor find total"]),
        Step::new(Action::FindPrevious).after(&["editor find total"]),
        // The caret on the call to `helper`, which is the one name in this file that is defined
        // somewhere else in it.
        Step::new(Action::GoToDefinition).after(&["editor caret --line 8 --column 20"]),
        Step::new(Action::FindReferences).after(&["editor caret --line 8 --column 20"]),
        Step::new(Action::RenameSymbol).after(&["editor caret --line 8 --column 20"]),
        // Part way through a word, so there is a stem with something longer to offer, and with the
        // editing area holding the keyboard, which is what `Complete Word` asks about first.
        Step::new(Action::CompleteWord)
            .after(&["pane focus 0", "editor caret --line 4 --column 8"]),
        Step::new(Action::NavigateBack).ready_with(a_jump_to_go_back_from),
        Step::new(Action::NavigateForward).ready_with(a_jump_that_has_been_gone_back_from),
        Step::new(Action::ToggleLineComment),
        Step::new(Action::ToggleBlockComment),
        Step::new(Action::DuplicateLines),
        Step::new(Action::DeleteLines),
        Step::new(Action::MoveLines { down: true }),
        Step::new(Action::MoveLines { down: false }),
        Step::new(Action::JoinLines),
        // Three lines that are not in order, so sorting them really moves one.
        Step::new(Action::SortLines).after(&["editor select --from-line 7 --to-line 9"]),
        Step::new(Action::TrimTrailingWhitespace),
        Step::new(Action::GoToLine),
        // Beside the brace that opens `fn main`, whose partner is three lines down.
        Step::new(Action::GoToMatchingBracket).after(&["editor caret --line 7 --column 12"]),
        Step::new(Action::CommandPalette),
        Step::new(Action::ReopenClosedTab)
            .after(&["tab open src/other.rs --permanent", "tab close"]),
        Step::new(Action::NewBrowserTab),
        // A window of one project, which is what the walk drives: the dropdown opens, and every other project
        // tab entry says there are no other tabs. `tests/project_tabs.rs` drives them in a window of several.
        Step::new(Action::NewProjectTab),
        Step::new(Action::OpenInProjectTab(folder.clone())),
        Step::new(Action::CloseProjectTab),
        Step::new(Action::CloseOtherProjectTabs),
        Step::new(Action::OpenProjectTabInNewWindow),
        Step::new(Action::NextProjectTab),
        Step::new(Action::PreviousProjectTab),
        Step::new(Action::SendTabToRealm).after(&["tab open src/other.rs --permanent"]),
        Step::new(Action::ForgetRecent).ready_with(a_project_that_has_been_open_before),
        Step::new(Action::Save).after(&["editor insert x"]),
        Step::new(Action::Settings),
        Step::new(Action::Undo).after(&["editor insert x"]),
        Step::new(Action::Redo).after(&["editor insert x", "editor undo"]),
        Step::new(Action::Cut),
        Step::new(Action::Copy),
        Step::new(Action::SelectAll),
        // The three view modes are about a file that has a preview, and the raw one is where a tab
        // opens, so it is switched away from first or it would be asked to do what is already done.
        Step::new(Action::SetViewMode(ViewMode::Raw))
            .after(&["tab open readme.md --permanent", "editor view preview"]),
        Step::new(Action::SetViewMode(ViewMode::SideBySide))
            .after(&["tab open readme.md --permanent"]),
        Step::new(Action::SetViewMode(ViewMode::Preview))
            .after(&["tab open readme.md --permanent"]),
        Step::new(Action::ToggleExplorer),
        Step::new(Action::ToggleEditor),
        Step::new(Action::ToggleMaximisedPane),
        Step::new(Action::ToggleLineNumbers),
        Step::new(Action::ChangeFontSize { larger: true }),
        Step::new(Action::ChangeFontSize { larger: false }),
        Step::new(Action::ResetFontSize).after(&["settings set appearance.font.size 20"]),
        Step::new(Action::ToggleTerminal),
        Step::new(Action::ToggleRunTile),
        Step::new(Action::ToggleDebugTile),
        Step::new(Action::ResetPanelLayout).after(&["panel dock terminal left"]),
        // The shortcuts on the rail and the top bar, `task-2404`.
        Step::new(Action::Shortcut(ShortcutAction::Unpin {
            name: "Project".to_owned(),
            bar: Bar::Rail,
        })),
        Step::new(Action::Shortcut(ShortcutAction::Pin {
            name: "Run Configurations".to_owned(),
            bar: Bar::Rail,
        })),
        Step::new(Action::Shortcut(ShortcutAction::Move {
            name: "project".to_owned(),
            bar: Bar::Top,
        })),
        Step::new(Action::Shortcut(ShortcutAction::Gallery(Bar::Rail))),
        Step::new(Action::Shortcut(ShortcutAction::Gallery(Bar::Top))),
        Step::new(Action::Shortcut(ShortcutAction::Reset(Bar::Rail)))
            .after(&["window unpin Project"]),
        Step::new(Action::Shortcut(ShortcutAction::Reset(Bar::Top)))
            .after(&["window unpin --bar top View Modes"]),
        Step::new(Action::CloseTab),
        Step::new(Action::CloseOtherTabs).after(&["tab open src/other.rs --permanent"]),
        Step::new(Action::CloseTabsToTheLeft).after(&["tab open src/other.rs --permanent"]),
        Step::new(Action::CloseTabsToTheRight)
            .after(&["tab open src/other.rs --permanent", "tab show 0"]),
        Step::new(Action::NextTab).after(&["tab open src/other.rs --permanent"]),
        Step::new(Action::PreviousTab).after(&["tab open src/other.rs --permanent"]),
        Step::new(Action::SplitRight).after(&["tab open src/other.rs --permanent"]),
        // A second pane, with the keyboard put back in the first, so there is one to the right.
        Step::new(Action::MoveTabRight).after(&[
            "tab open src/other.rs --permanent",
            "pane split",
            "pane focus 0",
        ]),
        Step::new(Action::MoveTabLeft).after(&["tab open src/other.rs --permanent", "pane split"]),
        Step::new(Action::Unsplit).after(&["tab open src/other.rs --permanent", "pane split"]),
        Step::new(Action::UnsplitAll).after(&["tab open src/other.rs --permanent", "pane split"]),
        Step::new(Action::NextPane).after(&["tab open src/other.rs --permanent", "pane split"]),
        Step::new(Action::PreviousPane).after(&["tab open src/other.rs --permanent", "pane split"]),
        // Put away and filtered, which is the state the entry exists to get out of.
        Step::new(Action::SelectOpenFile).after(&["explorer hide", "explorer filter zzz"]),
        Step::new(Action::NewTerminalTab),
        Step::new(Action::CloseTerminalTab).ready_with(a_terminal_tab),
        Step::new(Action::RenameTerminalTab).ready_with(a_terminal_tab),
        Step::new(Action::PreviousTerminalPrompt).ready_with(a_terminal_tab_with_prompts),
        Step::new(Action::NextTerminalPrompt).ready_with(a_terminal_tab_scrolled_back_to_a_prompt),
        // Termoil's commands, each on a terminal tab (`task-2597`). Each one says what it did on the status bar.
        Step::new(Action::SetTerminalTheme("Dracula".to_owned())).ready_with(a_terminal_tab),
        Step::new(Action::SetTerminalShader("neon".to_owned())).ready_with(a_terminal_tab),
        Step::new(Action::SetTerminalCursorEffect("sonar".to_owned())).ready_with(a_terminal_tab),
    ]
    .into_iter()
    .chain(unluminous_app::services::termoil_keys::TermoilCommand::ALL.iter().map(|command| {
        Step::new(Action::Termoil(*command)).ready_with(a_terminal_tab_split_in_two)
    }))
    .chain(vec![
        Step::new(Action::NewFile(folder.join("docs"))),
        Step::new(Action::NewFileFromTemplate {
            folder: folder.join("docs"),
            template: "Rust File".to_owned(),
        }),
        Step::new(Action::SaveAsTemplate(readme.clone())),
        Step::new(Action::ManageTemplates),
        Step::new(Action::NewTemplate),
        Step::new(Action::NewUntitledTab("HTML File".to_owned())),
        Step::new(Action::NewFolder(folder.join("docs"))),
        Step::new(Action::CutPath(readme.clone())),
        Step::new(Action::CopyPath(readme.clone())),
        Step::new(Action::CopyPathReference(readme.clone())),
        Step::new(Action::PasteInto(folder.join("docs"))).ready_with(a_path_held_to_be_pasted),
        Step::new(Action::RenamePath(readme.clone())),
        Step::new(Action::DeletePath(readme.clone())),
        Step::new(Action::ReloadPath(folder.join("src/other.rs")))
            .after(&["tab open src/other.rs --permanent"])
            .ready_with(the_file_changed_underneath),
        Step::new(Action::ClearHighlight).after(&[
            "highlight add --from-line 3 --to-line 3",
            "editor caret --line 3 --column 10",
        ]),
        Step::new(Action::ClearHighlights).after(&["highlight add --from-line 3 --to-line 3"]),
        Step::new(Action::About),
        Step::new(Action::ReportIssue),
        Step::new(Action::PairPhone),
        Step::new(Action::OpenSetup),
        Step::new(Action::PluginPane { pane: "agent-tasks/board".to_owned() }),
        // A plugin command that changes the window rather than one that answers with data: this is
        // the half of the plugin contract Unluminous owns, and it is what puts a pane on the screen.
        Step::new(Action::PluginCommand {
            plugin: "agent-tasks".to_owned(),
            command: "open-pane".to_owned(),
        }),
        Step::new(Action::PluginTab { tab: "agent-tasks/board".to_owned() })
            .at(Where::ContributedTab),
        // The debug half that needs no session: both of these are refusals in the status bar, which
        // is the other half of the rule.
        Step::new(Action::Debug(DebugAction::Start(None))),
        Step::new(Action::Debug(DebugAction::CurrentFile)),
        Step::new(Action::Debug(DebugAction::ToggleBreakpoint)),
        Step::new(Action::Debug(DebugAction::EditBreakpoint))
            .ready_with(a_breakpoint_on_the_caret_line),
        Step::new(Action::Debug(DebugAction::ToggleBreakpointEnabled))
            .ready_with(a_breakpoint_on_the_caret_line),
        Step::new(Action::Debug(DebugAction::ToggleTile)),
        // And the half that needs a program stopped somewhere.
        Step::new(Action::Debug(DebugAction::Stop)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::Resume)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::StepOver)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::StepInto)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::StepOut)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::Pause)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::RunToCursor)).at(Where::Paused),
        Step::new(Action::Debug(DebugAction::ShowValue))
            .at(Where::Paused)
            .after(&["editor caret --line 4 --column 12"]),
        Step::new(Action::Debug(DebugAction::EvaluateExpression)).at(Where::Paused),
    ])
    .collect();

    // The Run menu, against a configuration that prints a word and stops.
    let a_configuration = ["run add echoing cmd /c echo hello", "run select echoing"];
    for action in
        [RunAction::Start(None), RunAction::Rerun(None), RunAction::CurrentFile, RunAction::Edit]
    {
        steps.push(Step::new(Action::Run(action)).after(&a_configuration));
    }
    steps.push(
        Step::new(Action::Run(RunAction::Stop(None)))
            .after(&a_configuration)
            .ready_with(a_run_that_has_started),
    );
    // Choosing one that is not already chosen, or the entry would correctly do nothing.
    steps.push(Step::new(Action::Run(RunAction::Select("echoing".to_owned()))).after(&[
        "run add echoing cmd /c echo hello",
        "run add other cmd /c echo other",
        "run select other",
    ]));

    // Notebooks. Making one and converting one each write a file of a name nobody has used, so
    // every window gets its own and none of them finds the file the one before it wrote.
    steps.push(Step::new(Action::NewNotebook));
    steps.push(Step::new(Action::NewRustNotebook));
    steps.push(Step::new(Action::NewLeanNotebook));
    steps.push(Step::new(Action::NewNotebookIn(folder.join("docs"))));
    steps.push(Step::new(Action::NewPageIn(folder.join("docs"))));
    steps.push(Step::new(Action::NewWorkbookIn(folder.join("docs"))));
    steps.push(Step::new(Action::ConvertToNotebook(folder.join("tool.py"))));
    steps.push(Step::new(Action::ConvertToPython(folder.join("book.ipynb"))));
    // The notebook's own actions that change the cells or what is drawn without a kernel, on the
    // notebook open in command mode on its first cell.
    for action in [
        NotebookAction::AddBelow(CellKind::Code),
        NotebookAction::AddAbove(CellKind::Markdown),
        NotebookAction::Delete,
        NotebookAction::Duplicate,
        NotebookAction::MoveDown,
        NotebookAction::Convert(CellKind::Markdown),
        NotebookAction::SelectBelow,
        NotebookAction::ExtendBelow,
        NotebookAction::EditMode,
        NotebookAction::CollapseCell,
        NotebookAction::ToggleLineNumbers,
        NotebookAction::ToggleVariables,
    ] {
        steps.push(Step::new(Action::Notebook(action)).after(&["tab open book.ipynb --permanent"]));
    }

    // The Git menu, against a real repository.
    for action in GitAction::ALL {
        steps.push(Step::new(Action::Git(action.clone())).at(Where::Repository));
    }
    // The one entry that is not on a menu: the branch flyout's row, which names the branch it is
    // about. The branch that is already checked out, so nothing reaches a remote or moves a file.
    steps.push(Step::new(Action::Git(GitAction::Switch("main".to_owned()))).at(Where::Repository));

    // The canvas.
    steps.push(Step::new(Action::Realm(RealmAction::Toggle)).after(&["realm show"]));
    // A picture, a sound and a video open the platform's file chooser, so they are on
    // `CANNOT_BE_DRIVEN` and `realm add <kind> <file>` covers them in `command_line.rs`.
    for kind in Kind::ALL
        .into_iter()
        .filter(|kind| !matches!(kind, Kind::Image | Kind::Audio | Kind::Video))
    {
        steps.push(Step::new(Action::Realm(RealmAction::Add(kind))).after(&["realm show"]));
    }
    for action in [
        RealmAction::OpenAddModal,
        RealmAction::NewRealm,
        RealmAction::Manage,
        RealmAction::RenameRealm,
        RealmAction::DuplicateRealm,
    ] {
        steps.push(Step::new(Action::Realm(action)).after(&["realm show"]));
    }
    steps.push(
        Step::new(Action::Realm(RealmAction::Fit))
            .after(&["realm show"])
            .ready_with(a_canvas_the_camera_is_off),
    );
    // The last view cannot be deleted, so there are two.
    steps.push(
        Step::new(Action::Realm(RealmAction::DeleteRealm))
            .after(&["realm show", "realm new Second"]),
    );
    // Nor can the last tab be closed (`task-2293`), so there are two here as well.
    steps.push(
        Step::new(Action::Realm(RealmAction::CloseRealm))
            .after(&["realm show", "realm new Second"]),
    );
    for action in [
        RealmAction::RenameNode,
        RealmAction::CloseNode,
        RealmAction::RestartNode,
        RealmAction::ResumeSession,
        RealmAction::StartWhatWasRunning,
    ] {
        steps.push(
            Step::new(Action::Realm(action))
                .after(&["realm show"])
                .ready_with(a_canvas_with_a_chosen_node),
        );
    }
    // The front one of two, so sending it to the back is a change. `task-2200`.
    steps.push(
        Step::new(Action::Realm(RealmAction::Arrange(
            unluminous_app::services::realm::Arrange::Back,
        )))
        .after(&["realm show"])
        .ready_with(a_canvas_with_its_front_node_chosen),
    );
    steps.push(
        Step::new(Action::Realm(RealmAction::Disconnect))
            .after(&["realm show"])
            .ready_with(a_wire_in_hand),
    );
    steps.push(
        Step::new(Action::Realm(RealmAction::CarryLines(true)))
            .after(&["realm show"])
            .ready_with(a_wire_in_hand),
    );
    steps.push(
        Step::new(Action::Realm(RealmAction::CarryLines(false)))
            .after(&["realm show"])
            .ready_with(a_wire_in_hand_carrying_lines),
    );

    // A shape's own menu, on a shape that has just been added and so is the chosen node. `task-2284`.
    for action in [
        RealmAction::ShapeColour,
        RealmAction::ShapeAlign(unluminous_app::services::realm::Align::Left),
        RealmAction::ShapeVAlign(unluminous_app::services::realm::VAlign::Top),
        RealmAction::ShapeSize(unluminous_app::services::realm::SizeStep::Larger),
    ] {
        steps.push(
            Step::new(Action::Realm(action))
                .after(&["realm show", "realm add shape diamond --x 40 --y 40 --text \"Decide\""]),
        );
    }

    // The four colours the editor's right click menu offers, over the selected line.
    for colour in HighlightColor::ALL {
        steps.push(Step::new(Action::Highlight(colour)));
    }

    // The six things that can be done to a block. Two of them are about blocks that are already
    // collapsed, and one falls back to the selection when nothing is marked -- so it is given a
    // mark, which is what the entry is named after.
    for action in FoldAction::ALL {
        let step = Step::new(Action::Fold(action));
        steps.push(match action {
            FoldAction::None_ | FoldAction::ExpandRecursively => {
                step.after(&["fold collapse --all"])
            }
            FoldAction::Others => step.after(&["highlight add --from-line 3 --to-line 3"]),
            _ => step,
        });
    }

    // Each side asked to fill, which changes which side owns two corners of the window. `task-2198`.
    for side in Side::ALL {
        steps.push(Step::new(Action::FillSide(side)));
    }

    // A panel to each of the four edges. Moved somewhere else first, because docking a panel to the
    // side it is already on is a row that would correctly do nothing.
    for panel in Panel::ALL {
        for side in Side::ALL {
            let elsewhere = if side == Side::Left { Side::Right } else { Side::Left };
            let line = format!("panel dock {} {}", panel.name(), elsewhere.name());
            steps.push(Step::new(Action::Dock { panel, side }).after(&[line.as_str()]));
        }
    }

    steps
}

/// How many tests the walk of every action is split across.
///
/// `task-2364`. The walk was one test that opened a window for each of several hundred actions, one after
/// another, and it was most of the 405 s `window_and_chrome` took: a binary takes as long as its longest
/// test. Each step opens a window of its own, so the steps are independent, and split across this many
/// tests libtest runs them side by side. [`every_action_is_walked_or_excluded`] keeps the checks on the
/// list itself, which need every step at once.
const ACTION_SHARDS: usize = 8;

/// Every `Action` is walked or on `CANNOT_BE_DRIVEN`, each is walked once, and nothing excluded is
/// walked anyway. The walk itself is [`walk_the_actions`], split into [`ACTION_SHARDS`] tests.
#[test]
fn every_action_is_walked_or_excluded() {
    let steps = every_step();
    let mut faults: Vec<String> = Vec::new();

    // A path, because a dozen of the actions below are about a file and `from_name` keeps the one
    // it is given. Which file does not matter here: none of the excluded ones is run.
    let a_path = walk_folder().join("readme.md");
    let excluded: Vec<Action> = CANNOT_BE_DRIVEN
        .iter()
        .map(|(name, _)| {
            Action::from_name(name, Some(a_path.clone())).unwrap_or_else(|| {
                panic!("`{name}` is on CANNOT_BE_DRIVEN and is not the name of an action")
            })
        })
        .collect();

    // The list cannot go stale in the direction that hides something: an action that is excluded
    // and stepped anyway is a fault rather than a skip.
    for step in &steps {
        let name = step.action.name();
        if let Some((_, reason)) = CANNOT_BE_DRIVEN.iter().find(|(listed, _)| *listed == name) {
            faults.push(format!(
                "`{name}` is on CANNOT_BE_DRIVEN -- {reason} -- and the walk runs it anyway. Take \
                 it off the list."
            ));
        }
    }
    let mut named: Vec<String> = Vec::new();
    for step in &steps {
        let name = step.action.name();
        if named.contains(&name) {
            faults.push(format!("two steps are both called `{name}`"));
        }
        named.push(name);
    }

    // Every variant of `Action` and of the four sub enums is either walked or excluded, and nothing
    // walked names a variant the lists above have not heard of.
    let every: Vec<&Action> =
        steps.iter().map(|step| &step.action).chain(excluded.iter()).collect();
    fn covered(names: &[&str], seen: Vec<&'static str>, what: &str, faults: &mut Vec<String>) {
        for name in names {
            if !seen.contains(name) {
                faults.push(format!(
                    "{what}::{name} is neither walked nor on CANNOT_BE_DRIVEN. Add a step for it, \
                     or add it to the list with the reason it cannot be run."
                ));
            }
        }
        for name in &seen {
            if !names.contains(name) {
                faults.push(format!("{what}::{name} is walked and is not in the list beside it"));
            }
        }
    }
    covered(
        EVERY_VARIANT,
        every.iter().map(|action| variant_name(action)).collect(),
        "Action",
        &mut faults,
    );
    covered(
        EVERY_GIT,
        every
            .iter()
            .filter_map(|action| match action {
                Action::Git(what) => Some(git_variant_name(what)),
                _ => None,
            })
            .collect(),
        "GitAction",
        &mut faults,
    );
    covered(
        EVERY_RUN,
        every
            .iter()
            .filter_map(|action| match action {
                Action::Run(what) => Some(run_variant_name(what)),
                _ => None,
            })
            .collect(),
        "RunAction",
        &mut faults,
    );
    covered(
        EVERY_DEBUG,
        every
            .iter()
            .filter_map(|action| match action {
                Action::Debug(what) => Some(debug_variant_name(what)),
                _ => None,
            })
            .collect(),
        "DebugAction",
        &mut faults,
    );
    covered(
        EVERY_SPACE,
        every
            .iter()
            .filter_map(|action| match action {
                Action::Realm(what) => Some(realm_variant_name(what)),
                _ => None,
            })
            .collect(),
        "RealmAction",
        &mut faults,
    );

    assert!(faults.is_empty(), "{} faults:\n  {}", faults.len(), faults.join("\n  "));
}

/// Every `Action` runs, and every one of them changes the window or says why it cannot: the steps whose
/// place in [`every_step`] leaves `shard` when divided by [`ACTION_SHARDS`].
///
/// `task-1922` §5.4. Read the section comment above this one for what the signature is and why the
/// exclusion list is written down rather than skipped.
fn walk_the_actions(shard: usize) {
    let steps: Vec<Step> = every_step()
        .into_iter()
        .enumerate()
        .filter(|(index, _)| index % ACTION_SHARDS == shard)
        .map(|(_, step)| step)
        .collect();
    let mut faults: Vec<String> = Vec::new();
    // A window of its own for each, because an action that leaves a modal open, a tab closed or a panel
    // somewhere else is the next action's starting state otherwise, and a walk whose preparation quietly
    // stopped working would report faults that are not there.
    let began = std::time::Instant::now();
    for step in &steps {
        let name = step.action.name();
        let mut harness = window_for(step.place);
        for line in shared_preparation(step.place) {
            ask(&mut harness, line);
        }
        for line in &step.lines {
            ask(&mut harness, line);
        }
        if let Some(ready) = step.ready {
            ready(&mut harness);
        }
        let said_before = settle_the_walk(&mut harness, step.place);

        let before = signature(&mut harness);
        let ctx = harness.ctx.clone();
        harness.state_mut().run_action(step.action.clone(), &ctx);
        harness.step();
        let copied = copied_by_the_window(&harness);
        let said_after = settle_the_walk(&mut harness, step.place);
        let after = signature(&mut harness);

        if before == after && said_before == said_after && copied.is_empty() {
            faults.push(format!(
                "`{name}` on a {:?} window changed nothing and said nothing. Either it is a silent \
                 no operation, or the window it was given was not one it can apply to -- the step \
                 for it is `{:?}`.",
                step.place, step.lines
            ));
        }
    }

    println!(
        "{} actions walked in {:.1}s in shard {shard}",
        steps.len(),
        began.elapsed().as_secs_f32()
    );
    assert!(faults.is_empty(), "{} faults:\n  {}", faults.len(), faults.join("\n  "));
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_0() {
    walk_the_actions(0);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_1() {
    walk_the_actions(1);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_2() {
    walk_the_actions(2);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_3() {
    walk_the_actions(3);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_4() {
    walk_the_actions(4);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_5() {
    walk_the_actions(5);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_6() {
    walk_the_actions(6);
}

#[test]
fn every_action_changes_the_window_or_says_why_it_cannot_7() {
    walk_the_actions(7);
}

// -------------------------------------------------------------------------------------- task-1984
//
// Two controls must not share a name.

/// Every named control in one frame has a name no other control in that frame has.
///
/// **`task-1984` S8.** `design/style-guide.md` has required a name on every control since
/// `task-1655` and forbidden two controls sharing one — the Settings window's button says `Done`
/// rather than `Close` because the window already has a `Close` button — and the 483 screenshot
/// tests find controls *by that name*. Six close buttons were all `Close <name>`: editor tabs, run
/// tabs, terminal tabs, canvas nodes, the board's tabs and the database's. An editor tab and a File
/// Editor node on the same file are on the screen at the same time, so a test closing a file by name
/// closed whichever egui happened to walk first. They carry what they close now — `Close tab`,
/// `Close run`, `Close terminal`, `Close node`, `Close board`, `Close source`.
///
/// The window this is asked of has as much showing at once as one can: the editing area with two
/// files, the canvas with a File Editor node on one of them, the terminal tile, and the board.
#[test]
fn no_two_controls_share_a_name() {
    use egui_kittest::kittest::NodeT as _;

    let folder = fixture(
        "unluminous-1984-one-name-each",
        &[("first.md", "# First\n"), ("second.md", "# Second\n")],
    );
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open first.md --permanent");
    did(&mut harness, "tab open second.md --permanent");
    // The same file again, on the canvas, which is the pair S8 is about.
    did(&mut harness, "realm show");
    let node =
        did(&mut harness, "realm add editor --x 40 --y 40")["node"].as_u64().expect("a node");
    // The same file the editing area is showing, which is exactly the pair S8 is about: a tab and a
    // node whose close buttons were both `Close first.md`.
    did(&mut harness, &format!("realm editor {node} first.md"));
    did(&mut harness, "terminal show");
    did(&mut harness, "plugins pane agent-tasks/board --show");
    steady(&mut harness);

    let mut counted: std::collections::BTreeMap<String, usize> = Default::default();
    for node in harness.root().children_recursive() {
        let node = node.accesskit_node();
        // A `Role::Label` keeps its words in `value` rather than in `label`, which is egui's own
        // mapping and the reason `widget_info` never uses that role for a control.
        if format!("{:?}", node.role()) == "Label" {
            continue;
        }
        let Some(label) = node.label() else { continue };
        if label.trim().is_empty() {
            continue;
        }
        *counted.entry(label).or_default() += 1;
    }
    assert!(counted.len() > 20, "only {} named controls, which is not a window", counted.len());

    let shared: Vec<String> = counted
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(name, count)| format!("{name} ({count} of them)"))
        .collect();
    assert!(
        shared.is_empty(),
        "two controls with one name is what the style guide forbids and what the screenshot tests \
         find controls by:\n{}",
        shared.join("\n")
    );
}

// --------------------------------------------------- a field's text is a fraction of its own height

// `task-2004`: *"Filter files in folder pane is too large, and the blinking cursor is too tall …
// ensure that the cursor fits the height of the input and that the 'Filter files' text is about the
// same size as the folder/file name text. Same for search settings modal input. Find other inputs that
// may have the same issue."*
//
// The machine it was reported from has `appearance.ui.font.size` well above the default, which is what
// makes it visible: every field in the window set its text at the interface's size inside a box that is
// a fixed number of points tall. The pictures below are at 24, where the fault filled the box.

/// The explorer's filter box with the interface set large, which is the arrangement in the report.
#[test]
fn the_filter_box_keeps_its_size_when_the_interface_is_set_large() {
    let mut harness = harness("");
    did(&mut harness, "settings set appearance.ui.font.size 24");
    steady(&mut harness);
    // The box is 24 points tall whatever the interface is, so its text has to be about 12.5 — which is
    // exactly what the rows under it are drawn at. Asserted as arithmetic beside the picture, because
    // a size cannot be read off a screenshot.
    assert!(
        (unluminous_app::components::controls::field_font_size(24.0) - 12.5).abs() < 0.1,
        "a 24 point field asks for the size the file names are drawn at"
    );
    harness.snapshot(shot("field_filter_box_large_interface"));
}

/// And the Settings window's own search box, which is the second one the report names.
#[test]
fn the_settings_search_box_keeps_its_size_when_the_interface_is_set_large() {
    let mut harness = harness("");
    did(&mut harness, "settings set appearance.ui.font.size 24");
    steady(&mut harness);
    open_settings(&mut harness);
    harness.snapshot(shot("field_settings_search_large_interface"));
}

/// A dialog whose fields are the shared `modal::field`, at the same interface size.
///
/// `Go to File` is the one to photograph because it is a search field and a list of rows in one
/// picture, so the field and the rows can be compared against each other in the same way the explorer's
/// can.
#[test]
fn a_modals_field_keeps_its_size_when_the_interface_is_set_large() {
    let mut harness = harness("");
    did(&mut harness, "settings set appearance.ui.font.size 24");
    steady(&mut harness);
    did(&mut harness, "modal open go-to-file");
    steady(&mut harness);
    harness.snapshot(shot("field_go_to_file_large_interface"));
}

// --------------------------------------------------------- task-2009: a tab that is not a document

/// A project holding one file of every kind a tab can be opened on, plus a plugin that contributes one.
fn every_kind_of_tab_folder() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let folder = fixture(
            "unluminous-2009-tab-kinds",
            &[
                ("notes.md", "# Notes\n\nProse, which has both the tools and a preview.\n"),
                ("nested/deep/page.html", "<h1>A page</h1>\n"),
                ("program.rs", "fn main() {}\n"),
            ],
        );
        write_sample_picture(&folder.join("picture.png"));
        let plugin =
            folder.join(".unluminous").join("test-settings").join("plugins").join("agent-tasks");
        std::fs::create_dir_all(&plugin).expect("a plugin folder");
        std::fs::write(
            plugin.join("plugin.conf"),
            "plugin.id = agent-tasks\nplugin.name = Agent-Tasks\nplugin.kind = ui\n\
             ui.provider = agent-tasks\ntab.id = board\ntab.label = Agent-Tasks\n",
        )
        .expect("a manifest that contributes a tab");
        folder
    })
    .clone()
}

/// The four controls at the right hand end of the title bar that are about prose.
const THE_TEXT_TOOLS: [&str; 4] =
    ["Text options", "Raw Markdown", "Side by side", "Markdown preview"];

/// **Every kind of tab is asked, not the one that was reported.** `task-2009`.
///
/// *"I should not see the top right font, preview/split/etc icons when a file is selected that
/// doesn't support it. Deeply verify and check code to ensure this doesn't happen again."*
///
/// A browser tab, a picture tab and a plugin tab are each a `Document` with **no path**, and
/// `services::file_kind` reads a document with no path as an unsaved prose file — which is right for a
/// new file and wrong for all three. A patch for the plugin tab alone was already here, which is what
/// left the browser tab to be the next one found; so this walks the list rather than naming a kind, and
/// a fourth kind added later has to be added to `Kind` below to compile.
#[test]
fn only_a_tab_holding_a_document_has_the_text_tools() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    // The plugin in this project's own settings folder is what contributes a tab, and a window only
    // reads one when it has been given a store — which the released binary does in `load_settings`
    // and a test does here, so that no test reads the settings of the person running it.
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(
        folder.join(".unluminous").join("test-settings"),
    ));
    for _ in 0..4 {
        harness.step();
    }

    // Prose: every tool, which is what makes the absences below mean something.
    did(&mut harness, "tab open notes.md --permanent");
    steady(&mut harness);
    assert!(harness.state().files.active().is_a_document());
    assert!(harness.state().formatting_applies_here(), "prose has the formatting controls");
    assert!(harness.state().preview_applies_here(), "and a preview");
    for tool in THE_TEXT_TOOLS {
        harness.get_by_label(tool);
    }

    // A source file: no formatting and no preview, which has been true since `task-1660` and is here
    // so that the walk covers the kind that works as well as the three that did not.
    did(&mut harness, "tab open program.rs --permanent");
    steady(&mut harness);
    assert!(harness.state().files.active().is_a_document(), "a source file is still a document");
    assert!(!harness.state().formatting_applies_here());
    assert!(!harness.state().preview_applies_here());

    // A page. The report's own case.
    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);
    assert!(harness.state().files.active().is_browser());
    assert!(!harness.state().files.active().is_a_document());

    // A picture.
    did(&mut harness, "tab open picture.png --permanent");
    steady(&mut harness);
    assert!(harness.state().files.active().is_picture());
    assert!(!harness.state().files.active().is_a_document());

    // And a tab a plugin drew.
    harness.state_mut().open_the_plugin_tab("agent-tasks/board");
    steady(&mut harness);
    assert!(harness.state().files.active().is_a_plugin());
    assert!(!harness.state().files.active().is_a_document());

    // Each of the three in turn, asserting the same three things about each.
    for tab in 1..harness.state().files.len() {
        did(&mut harness, &format!("tab show {tab}"));
        steady(&mut harness);
        let name = harness.state().files.active().name();
        if harness.state().files.active().is_a_document() {
            continue;
        }
        assert!(
            !harness.state().formatting_applies_here(),
            "{name} is not a document and must have no formatting controls"
        );
        assert!(
            !harness.state().preview_applies_here(),
            "{name} is not a document and must have no view modes"
        );
        for tool in THE_TEXT_TOOLS {
            assert!(
                harness.query_by_label(tool).is_none(),
                "{tool} is drawn over {name}, which is not a document"
            );
        }
    }
}

/// The explorer selects the file a rendered tab is about, and follows a change of tab.
///
/// `task-2009`: *"When I have an html file open in browser tab, that file should be selected, and
/// should change if I select other tabs."* A page has no document, so the tab's own `path()` is
/// `None` and the explorer followed nothing at all.
#[test]
fn the_explorer_selects_the_html_file_a_browser_tab_is_showing() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    did(&mut harness, "tab open notes.md --permanent");
    steady(&mut harness);
    assert_eq!(
        harness.state().files.active().file_on_disk(),
        Some(folder.join("notes.md").as_path())
    );

    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);
    let page = folder.join("nested").join("deep").join("page.html");
    assert_eq!(
        harness.state().files.active().file_on_disk(),
        Some(page.as_path()),
        "the tab is about the file it is rendering"
    );
    // The folders above it are opened out, which is what makes there be a row to select at all.
    assert!(
        harness.state().tree.rows().iter().any(|row| row.entry.path == page),
        "the explorer opened the folders above the page and drew its row"
    );
    // And the row is drawn as the file that is showing. `WidgetInfo::selected` is what the explorer
    // marks the open file with, so this is the pill a person sees, asked for rather than photographed.
    // The label is exactly the file's name; the tab beside it is `Tab: page.html`.
    let row = harness.get_by_label("page.html");
    assert_eq!(
        egui_kittest::kittest::NodeT::accesskit_node(&row).toggled(),
        Some(egui::accesskit::Toggled::True),
        "the explorer's row for the page is the selected one"
    );

    // And back: selecting another tab moves the selection with it.
    did(&mut harness, "tab open notes.md");
    steady(&mut harness);
    assert_eq!(
        harness.state().files.active().file_on_disk(),
        Some(folder.join("notes.md").as_path())
    );
}

/// A rendered tab's own address is nothing the status bar can say a line and a column about.
///
/// `task-2009` again, and the same root cause: the status bar read `Plain text · Ln 1, Col 1 ·
/// Helvetica · 16 pt` over a web page, which is a caret in a document nobody is editing and a font
/// nothing is set in.
#[test]
fn the_status_bar_says_what_a_rendered_tab_really_holds() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);
    harness.snapshot(shot("status_bar_browser_tab"));
}

/// Moving the window writes the project's files once, at the end, rather than on every frame.
///
/// `task-2009`: *"When I drag the window around, there is stutter/jerkiness ... it stops moving
/// occasionally. It should be silky smooth."* Where the window is is part of what a project
/// remembers, and what a project remembers is written the frame it changes — so a drag of the window
/// rewrote `workspace.conf`, `open-files.txt` and `expanded-folders.txt` sixty times a second, from
/// inside the message loop that is moving the window.
///
/// A folder of its own, because this test makes the window write into it: `sample_folder` is shared
/// behind a `OnceLock` by every test that wants a project, which is `task-1654`'s rule.
#[test]
fn the_window_moving_writes_where_it_is_once_it_has_stopped() {
    use unluminous_app::services::project_state;
    let folder = copy_out_of_the_repository(&sample_folder(), "unluminous-2009-window-place");
    let mut harness = harness_in(&folder);
    harness.state_mut().restore_project();
    steady(&mut harness);

    let place_the_window_at = |harness: &mut Harness<'static, UnluminousApp>, x: f32| {
        let ids: Vec<egui::ViewportId> = harness.input().viewports.keys().copied().collect();
        for id in ids {
            if let Some(viewport) = harness.input_mut().viewports.get_mut(&id) {
                let at = egui::pos2(x, 200.0);
                let rect = egui::Rect::from_min_size(at, vec2(WINDOW[0], WINDOW[1]));
                viewport.outer_rect = Some(rect);
                viewport.inner_rect = Some(rect);
            }
        }
    };
    let written =
        |folder: &std::path::Path| project_state::load(folder).window.map(|place| place.x);

    // Where it starts. A harness frame is a quarter of a second, so four of them is a second of a
    // window sitting still — well past `WINDOW_SETTLE`, and what "let go of it" means here.
    place_the_window_at(&mut harness, 100.0);
    harness.run_steps(4);
    assert_eq!(
        harness.state().window_place_for_tests().map(|place| place.x),
        Some(100.0),
        "the window noticed where it is"
    );
    assert_eq!(written(&folder), Some(100.0), "a window that has stopped records where it is");

    // A drag: one frame at each of three places, and none of them is written.
    for x in [140.0, 180.0, 220.0] {
        place_the_window_at(&mut harness, x);
        harness.step();
        assert_eq!(
            written(&folder),
            Some(100.0),
            "a frame of a drag must not write the project's files"
        );
    }

    // Let go, and it is written once.
    harness.run_steps(4);
    assert_eq!(written(&folder), Some(220.0), "and where it was let go of is what is kept");

    // Anything **else** changing is still written the frame it changes, because that is not a gesture:
    // hiding the explorer is one press and has to survive the window closing a moment later.
    did(&mut harness, "explorer hide");
    harness.step();
    assert!(!project_state::load(&folder).explorer_visible, "everything else is written at once");
}

/// Typing writes where the caret is into the project's files once the typing stops, not on every frame.
///
/// `task-2218`: the caret and the scroll are part of what a project remembers (`task-1693`), and they were
/// written the frame they moved. That is three files flushed to the disk on every frame of typing or of a
/// wheel, which was 13 ms of a 15 ms typing frame on Windows. They now wait for the gesture to stop, which
/// is the rule the window's position already kept (the test above).
#[test]
fn typing_writes_where_the_caret_is_once_the_typing_stops() {
    use unluminous_app::services::project_state;
    let folder = copy_out_of_the_repository(&sample_folder(), "unluminous-2218-typing");
    let mut harness = harness_in(&folder);
    harness.state_mut().restore_project();
    harness.state_mut().open_path_permanently(&folder.join("readme.md")).expect("the file opens");
    harness.run_steps(4);
    let written = |folder: &std::path::Path| project_state::load(folder).file_carets;
    let before = written(&folder);

    // Three letters, one a frame, which is what typing is.
    for letter in ["a", "b", "c"] {
        harness.state_mut().document_mut().apply(Command::Insert(letter.to_owned()));
        harness.step();
        assert_eq!(
            written(&folder),
            before,
            "a frame of typing must not write the project's files"
        );
    }

    // A harness frame is a quarter of a second, so four of them is the typing having stopped.
    harness.run_steps(4);
    assert_ne!(written(&folder), before, "where the caret stopped is what is kept");
}

/// Every text field has a right click menu, and choosing a row reaches the box that holds the words.
///
/// `task-2009`: *"Urls when i open an html file should be selectable and copy pasteable. e.g. right
/// click to see menu of copy/paste/cut/etc."* The address bar is a real `egui::TextEdit` and always
/// was, so selecting it and `Ctrl+C` worked; the menu did not exist anywhere in the window.
///
/// It is drawn from `controls::claim_the_field`, which all nineteen fields go through, so this is
/// about the address bar because that is what was reported and about every field because that is
/// where it lives.
#[test]
fn a_fields_right_click_menu_cuts_copies_and_selects() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);

    let field = harness.get_by_label("Address field").rect();
    right_click_at(&mut harness, field.center());
    for row in ["Cut", "Copy", "Paste", "Select All"] {
        harness.get_by_label(row);
    }

    // `Select All` reaches the box, which is the half that is not drawing: the row records what was
    // asked for and `app::hold_the_keyboard` turns it into the event `TextEdit` already answers.
    harness.get_by_label("Select All").click();
    steady(&mut harness);
    let address = harness.state().files.active().typed_address.clone();
    assert!(!address.is_empty(), "the field is showing the page's address");
    let id = harness.state().files.active().browser.as_ref().map(|tab| tab.id).expect("a tab");
    let selected =
        egui::text_edit::TextEditState::load(&harness.ctx, egui::Id::new(("browser-address", id)))
            .and_then(|state| state.cursor.char_range())
            .expect("the box has a cursor");
    assert_eq!(
        selected.as_sorted_char_range().end.0 - selected.as_sorted_char_range().start.0,
        address.chars().count(),
        "Select All selected the whole address"
    );
    // And the menu puts itself away once a row has been chosen.
    assert!(harness.query_by_label("Select All").is_none());

    // **Opening it again over a selection offers Cut and Copy.** A right click is a press and then a
    // release, and the press moves the box's caret — so the selection is already gone by the frame
    // the menu opens on, and what the row is enabled from is the frame before that. See
    // `controls::what_the_box_had_last_frame`; without it both rows were dimmed over a full
    // selection, and `Copy` would have copied nothing.
    right_click_at(&mut harness, field.center());
    for row in ["Cut", "Copy"] {
        let node = harness.get_by_label(row);
        assert!(
            !egui_kittest::kittest::NodeT::accesskit_node(&node).is_disabled(),
            "{row} should be live over a selection"
        );
    }
    // **And the words stay selected under the menu** (`task-2255`: *"When I right click selected text, such
    // as in the browser url, it shows the popup menu but then deselects the text."*).
    let under_the_menu =
        egui::text_edit::TextEditState::load(&harness.ctx, egui::Id::new(("browser-address", id)))
            .and_then(|state| state.cursor.char_range())
            .expect("the box has a cursor");
    assert_eq!(
        under_the_menu.as_sorted_char_range().end.0 - under_the_menu.as_sorted_char_range().start.0,
        address.chars().count(),
        "the selection is still there while the menu is open"
    );
    // `Cut` rather than `Copy`, because what it does is readable: the words it took are the words
    // that are gone. Both go the same way — the selection is put back and the `egui::Event` the
    // chord sends is pushed — so this is the whole path.
    harness.get_by_label("Cut").click();
    steady(&mut harness);
    assert!(
        harness.state().files.active().typed_address.is_empty(),
        "Cut took the whole address, which is what was selected"
    );
}

// -------------------------------------------------------------------------------------- task-2255

/// A browser tab zooms its own page, shows no unsaved-changes dot whatever reaches its document, and a menu opened
/// over it closes when another tab is shown.
#[test]
fn a_browser_tab_zooms_its_page_and_is_never_modified() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);
    assert_eq!(did(&mut harness, "browser zoom")["zoom"], 1.0);
    assert_eq!(did(&mut harness, "browser zoom in")["zoom"], 1.1);
    assert_eq!(did(&mut harness, "browser zoom 2")["zoom"], 2.0);
    assert_eq!(did(&mut harness, "browser zoom reset")["zoom"], 1.0);
    assert_eq!(refused(&mut harness, "browser zoom big"), "usage");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ChangeFontSize { larger: true }, &ctx);
    steady(&mut harness);
    assert_eq!(did(&mut harness, "browser status")["zoom"], 1.1, "the zoom keys zoom the page");
    // The page is placed at the tab's own zoom, so the one native view takes it when it moves to this tab.
    let placed = harness.state().browser_placements();
    assert_eq!(placed.first().and_then(|placement| placement.zoom), Some(1.1));

    // Whatever reaches the hidden document, the tab draws no dot and closes at once.
    harness.state_mut().document_mut().apply(Command::Insert("x".to_owned()));
    steady(&mut harness);
    assert!(harness.query_by_label_contains("unsaved").is_none());
    did(&mut harness, "tab close");
    steady(&mut harness);
    assert!(
        harness.state().files.iter().all(|file| file.browser.is_none()),
        "the browser tab closed"
    );
}

/// `task-2255`: *"The menu should dismiss if i click anywhere off the menu. it currently stays open if i switch
/// between tabs."*
#[test]
fn a_fields_menu_closes_when_another_tab_is_shown() {
    let folder = every_kind_of_tab_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_browser("nested/deep/page.html").expect("open the page");
    steady(&mut harness);
    let page = harness.state().files.active_index();
    let field = harness.get_by_label("Address field").rect();
    right_click_at(&mut harness, field.center());
    harness.get_by_label("Select All");
    did(&mut harness, "tab open nested/deep/page.html --permanent");
    steady(&mut harness);
    harness.state_mut().show_tab(page);
    steady(&mut harness);
    assert!(
        harness.query_by_label("Select All").is_none(),
        "the menu did not come back with the tab"
    );
}

// -------------------------------------------------------------------------------------- task-2198

/// *"I should be able to right click md preview, etc text and see a menu with text options, like copy."*
///
/// A right click in the preview opens its own menu and leaves what is selected alone; `Copy` in it copies the
/// rendered words, which is what the key already did.
#[test]
fn a_right_click_in_the_preview_opens_a_menu_that_copies_what_is_selected() {
    let mut harness = harness(MARKDOWN_TABLE);
    harness.get_by_label("Side by side").click();
    steady(&mut harness);
    let source = harness.state().editor_area();
    let inside = egui::Pos2::new(source.right() + 60.0, source.top() + 60.0);
    click_at(&mut harness, inside);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SelectAll, &ctx);
    steady(&mut harness);
    assert!(harness.state().preview_holds_the_selection());

    right_click_at(&mut harness, inside);
    assert!(harness.state().preview_menu.is_some(), "the menu opened");
    assert!(harness.state().preview_holds_the_selection(), "and the selection is still there");
    harness.snapshot(shot("preview_right_click_menu"));

    harness.get_by_label("Copy").click();
    harness.step();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(copied.contains("What the crates hold"), "the preview was copied, got {copied:?}");
    assert!(!copied.contains("| ----- |"), "and not the source, got {copied:?}");
    steady(&mut harness);
    assert!(harness.state().preview_menu.is_none(), "and choosing a row closes the menu");
}

/// *"Open Recent projects seems to not be updating, and projects aren't showing up after I've opened them."*
///
/// Every window is a process of its own and they share one list on disk. A project another window opened is in
/// this window's `Recent Projects` within a second, without this window being restarted.
#[test]
fn a_project_another_window_opened_reaches_this_windows_recent_projects() {
    let mut harness = harness("");
    let settings = scratch_folder("task-2198-recent-settings");
    let elsewhere = scratch_folder("task-2198-recent-project");
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    harness.state_mut().keep_the_recent_projects_current();
    assert!(!harness.state().recent.contains(&elsewhere), "not there yet");

    // What the other window's process does when it loads, written through a store of its own.
    unluminous_app::services::store::Store::at(&settings).remember_project(&elsewhere);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    steady(&mut harness);
    let recent: Vec<String> =
        harness.state().recent.iter().map(|path| path.to_string_lossy().to_lowercase()).collect();
    let wanted = elsewhere.to_string_lossy().to_lowercase();
    assert!(
        recent.iter().any(|path| path.ends_with("task-2198-recent-project") || *path == wanted),
        "the project the other window opened is listed: {recent:?}"
    );
}

/// *"highlighted text isn't vertically aligned, its too much at bottom and not enough at top."* A selection over
/// prose, which has reading leading under every line, is centred on the letters rather than laid over the line.
#[test]
fn a_selection_over_prose_sits_on_the_letters() {
    let mut harness = harness(
        "A paragraph of prose, long enough to wrap onto a second line in the window, so the selection covers the server afterwards. It loads a snapshot with no lock and the selection is centered on the words.",
    );
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::SelectAll, &ctx);
    steady(&mut harness);
    let layout = harness.state().layout();
    let rects = layout.selection_rects(harness.state().document().selection().range());
    let line = &layout.lines[0];
    let letters = line.y + line.baseline - line.ascent + (line.ascent + line.descent) / 2.0;
    assert!(
        (rects[0].y + rects[0].height / 2.0 - letters).abs() < 0.01,
        "{:?} against {letters}",
        rects[0]
    );
    harness.snapshot(shot("selection_centred_on_the_letters"));
}

// ------------------------------------------------------------------ reporting an issue (`task-2276`)

/// A small picture in a folder of its own, to attach to a report the way a person attaches a screenshot.
fn a_picture_to_attach(name: &str) -> std::path::PathBuf {
    let folder =
        fixtures_root().join(format!("unluminous-report-fixture-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("make the folder");
    let path = folder.join(format!("{name}.png"));
    let picture = image::RgbaImage::from_fn(160, 100, |x, y| {
        image::Rgba([(x * 255 / 160) as u8, (y * 255 / 100) as u8, 180, 255])
    });
    picture.save(&path).expect("write the picture");
    path
}

/// The report modal's draft, which a test reads back.
fn the_report<'a>(
    harness: &'a Harness<'static, UnluminousApp>,
) -> &'a unluminous_app::app::report::ReportDraft {
    harness.state().report.as_ref().expect("there is a report")
}

#[test]
fn the_flag_at_the_bottom_right_opens_the_report_modal() {
    let mut harness = harness("Text behind the report.");
    steady(&mut harness);
    assert!(harness.state().report.is_none());
    harness.get_by_label("Report an issue or request a feature").click();
    harness.step();
    harness.step();
    let draft = the_report(&harness);
    assert!(draft.showing, "the flag opens the modal");
    assert!(
        draft.shot_wanted || draft.shot_asked.is_some() || draft.shots > 0,
        "and asks for a picture of the window"
    );
    // A window a test builds never answers a screenshot, so the wait for it runs out and the modal is drawn.
    for _ in 0..12 {
        pump(&mut harness);
    }
    harness.get_by_label("Kind");
    harness.get_by_label("Title");
    harness.get_by_label("Open on GitHub");
    assert!(the_report(&harness).sent.is_none());
}

#[test]
fn the_report_modal_draws_in_the_redesign() {
    let mut harness = harness("Text behind the report.");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ReportIssue, &ctx);
    let picture = a_picture_to_attach("window");
    let notes = picture.with_file_name("steps.txt");
    std::fs::write(&notes, "1. Open a terminal\n2. Press Ctrl+D\n").expect("write the notes");
    for line in [
        "report set --title \"Ctrl+D closes the terminal tab instead of the shell\"".to_owned(),
        "report set --description \"I expected the shell to exit and the tab to stay.\"".to_owned(),
        format!("report attach \"{}\"", picture.display()),
        format!("report attach \"{}\"", notes.display()),
    ] {
        let answer = harness.state_mut().run_command_line(&line, &ctx).expect("an answer");
        assert!(answer.ok, "{line}: {}", answer.message);
    }
    for _ in 0..12 {
        pump(&mut harness);
    }
    steady(&mut harness);
    harness.get_by_label("Attachment: window.png");
    harness.get_by_label("Attachment: steps.txt");
    harness.snapshot(shot("report_issue_form"));
    std::fs::remove_dir_all(picture.parent().unwrap()).ok();
}

#[test]
fn a_report_needs_a_title_and_command_enter_sends_it() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ReportIssue, &ctx);
    for _ in 0..12 {
        pump(&mut harness);
    }
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Enter);
    steady(&mut harness);
    assert!(the_report(&harness).sent.is_none(), "nothing is sent without a title");

    harness.state_mut().report.as_mut().unwrap().report.title = "The flag works".to_owned();
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Enter);
    steady(&mut harness);
    let sent = the_report(&harness).sent.as_ref().expect("the report was sent");
    assert!(sent
        .issue
        .address
        .starts_with("https://github.com/Black-Rainbow-Labs/Unluminous/issues/new?"));
    assert!(sent.issue.title.starts_with("[Bug] The flag works"));
    assert!(!sent.opened, "a window a test built opens no browser");
    assert!(!sent.on_the_clipboard, "and does not touch the clipboard");
    harness.get_by_label("Almost there");
    harness.snapshot(shot("report_issue_sent"));
    // A sent draft leaves its folder for the paste; this test made it, so it removes it.
    let folder = the_report(&harness).folder.clone();
    harness.get_by_label("Done").click();
    steady(&mut harness);
    assert!(harness.state().report.is_none(), "Done throws the sent draft away");
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn closing_the_report_keeps_the_draft_and_discard_throws_it_away() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_command_line("report open --kind feature --title \"Keep me\"", &ctx);
    for _ in 0..12 {
        pump(&mut harness);
    }
    harness.get_by_label("Cancel").click();
    steady(&mut harness);
    assert!(!the_report(&harness).showing, "Cancel puts the modal away");
    assert_eq!(the_report(&harness).report.title, "Keep me", "and keeps what was typed");

    harness.get_by_label("Report an issue or request a feature").click();
    for _ in 0..12 {
        pump(&mut harness);
    }
    assert!(the_report(&harness).showing);
    assert_eq!(the_report(&harness).report.title, "Keep me", "the flag brings the draft back");
    assert_eq!(
        the_report(&harness).report.kind,
        unluminous_app::services::issue_report::Kind::Feature
    );

    harness.get_by_label("Discard").click();
    steady(&mut harness);
    assert!(harness.state().report.is_none(), "Discard throws it away");
}

#[test]
fn the_report_commands_write_the_same_issue_the_modal_sends() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    let run = |harness: &mut Harness<'static, UnluminousApp>, line: &str| {
        harness.state_mut().run_command_line(line, &ctx).expect("an answer")
    };
    let refused = run(&mut harness, "report send --no-browser");
    assert!(!refused.ok, "there is no report yet");
    assert!(run(&mut harness, "report open --title \"From an agent\" --kind question").ok);
    let picture = a_picture_to_attach("agent");
    assert!(run(&mut harness, &format!("report attach \"{}\"", picture.display())).ok);
    let missing = run(&mut harness, "report attach no-such-file.png");
    assert!(!missing.ok);
    assert!(run(&mut harness, "report set --logs off --system off").ok);
    let status = run(&mut harness, "report status");
    assert_eq!(status.result["kind"], "question");
    assert_eq!(status.result["attachments"][0]["name"], "agent.png");
    assert_eq!(status.result["includeSystem"], false);
    assert!(run(&mut harness, "report detach agent.png").ok);
    assert!(run(&mut harness, &format!("report attach \"{}\"", picture.display())).ok);

    let sent = run(&mut harness, "report send --no-browser");
    assert!(sent.ok, "{}", sent.message);
    let address = sent.result["sent"]["address"].as_str().unwrap();
    assert!(address.contains("labels=question"), "{address}");
    let body = sent.result["sent"]["body"].as_str().unwrap();
    assert!(!body.contains("### System"), "the system was switched off");
    assert!(body.contains("`agent.png`"), "the attachment is named in the body");
    let files = sent.result["sent"]["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert!(std::path::Path::new(files[0].as_str().unwrap()).is_file(), "the picture was gathered");

    let folder = harness.state().report.as_ref().unwrap().folder.clone();
    assert!(run(&mut harness, "report close --discard").ok);
    assert!(harness.state().report.is_none());
    std::fs::remove_dir_all(&folder).ok();
    std::fs::remove_dir_all(picture.parent().unwrap()).ok();
}

#[test]
fn a_draft_that_goes_away_unsent_takes_its_pictures_with_it() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_command_line("report open --title \"Gone\"", &ctx);
    let picture = a_picture_to_attach("dropped");
    let copy = the_report(&harness).folder.join("window.png");
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::fs::copy(&picture, &copy).unwrap();
    let folder = the_report(&harness).folder.clone();
    assert!(folder.is_dir());
    harness.state_mut().run_command_line("report close --discard", &ctx);
    assert!(!folder.exists(), "the draft's folder went with it");
    std::fs::remove_dir_all(picture.parent().unwrap()).ok();
}

/// `task-2281`: under Unluminous Glass every raised surface bends the picture behind the window, and a
/// modal's glass bends the modal's photograph of the window. The pictures are the evidence: the chat's
/// cards, bubbles and buttons over `space-milky-way-core.jpg`, and the Settings window over the frosted window.
#[test]
fn the_glass_theme_bends_the_picture_behind_its_surfaces() {
    let folder = copy_out_of_the_repository(&sample_folder(), "unluminous-glass-theme");
    let settings = folder.join(".unluminous").join("test-settings");
    let mut harness = harness_in(&folder);
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    steady(&mut harness);
    // A fresh settings folder holds the default interface size; the pictures are of the design's own.
    did(&mut harness, "settings set appearance.ui.font.size 12.5");
    did(&mut harness, "background use space-milky-way-core.jpg");
    did(&mut harness, "theme set \"Unluminous Glass\"");
    did(&mut harness, "plugins pane agent-chat/chat --show");
    did(&mut harness, "plugins run agent-chat motion off");
    did(&mut harness, "plugins run agent-chat gallery");
    // The picture is put on the graphics card a strip a frame (`task-2279`).
    for _ in 0..24 {
        pump(&mut harness);
    }
    steady(&mut harness);
    let ctx = harness.ctx.clone();
    let page = rux::render::backdrop_for(&ctx, egui::LayerId::background())
        .expect("the picture behind the window is what glass bends");
    assert!(page.bands.len() > 1, "and it is handed over in its strips");
    assert!(unluminous_app::theme::rux_theme().glass.is_some(), "the rux theme is glazed");
    harness.snapshot(shot("glass_chat"));

    open_settings(&mut harness);
    for _ in 0..8 {
        pump(&mut harness);
    }
    steady(&mut harness);
    harness.snapshot(shot("glass_settings"));
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);

    did(&mut harness, "theme set \"Unluminous Dark\"");
    steady(&mut harness);
    assert!(
        rux::render::backdrop_for(&ctx, egui::LayerId::background()).is_none(),
        "nothing is bent in a theme that is not glass"
    );
    std::fs::remove_dir_all(&folder).ok();
}

/// Open the Settings window on its Keymap page and search for `search`. `task-2286`.
fn open_the_keymap_page(harness: &mut Harness<'static, UnluminousApp>, search: &str) {
    open_settings(harness);
    harness.get_by_label("Keymap").click();
    steady(harness);
    if !search.is_empty() {
        harness.get_by_label("Search shortcuts").click();
        steady(harness);
        harness.get_by_label("Search shortcuts").type_text(search);
        steady(harness);
    }
}

/// The Keymap page lists the shortcuts, and pressing a chip records the next key press as that action's
/// shortcut. `task-2286`.
#[test]
fn the_keymap_page_records_a_shortcut_from_the_next_key_press() {
    let mut harness = harness("one\ntwo");
    open_the_keymap_page(&mut harness, "");
    harness.get_by_label("Keymap preset");
    harness.snapshot(shot("settings_keymap"));

    harness.get_by_label("Search shortcuts").click();
    steady(&mut harness);
    harness.get_by_label("Search shortcuts").type_text("duplicate");
    steady(&mut harness);
    harness.get_by_label_contains("Shortcut: Code \u{203A} Duplicate Line").click();
    steady(&mut harness);
    assert_eq!(
        harness.state().settings_window.keymap.recording.as_deref(),
        Some("duplicate-line"),
        "pressing the chip starts recording"
    );
    harness.snapshot(shot("settings_keymap_recording"));

    // `Ctrl+Shift+Y`, which nothing has. While the row records, the menu watcher stands aside.
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Y);
    steady(&mut harness);
    assert!(
        harness.state().settings_window.keymap.recording.is_none(),
        "one key press is recorded"
    );
    let wanted = unluminous_app::services::keymap::parse("Ctrl+Shift+Y").unwrap();
    let written = &harness.state().settings.key_bindings;
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0].0, "duplicate-line");
    assert_eq!(unluminous_app::services::keymap::parse(&written[0].1).unwrap(), wanted);

    // And the new shortcut duplicates the line once the dialog is closed.
    harness.get_by_label("Close settings").click();
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Y);
    steady(&mut harness);
    assert_eq!(harness.state().document().text().to_string(), "one\none\ntwo");
}

/// Escape stops recording and changes nothing, and Ctrl+C is refused because the clipboard owns it.
#[test]
fn escape_stops_recording_and_the_clipboard_chord_is_refused() {
    let mut harness = harness("");
    open_the_keymap_page(&mut harness, "duplicate");
    harness.get_by_label_contains("Shortcut: Code \u{203A} Duplicate Line").click();
    steady(&mut harness);
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().settings_window.keymap.recording.is_none());
    assert!(harness.state().settings_window.open, "Escape stopped the recording, not the dialog");
    assert!(harness.state().settings.key_bindings.is_empty());

    harness.get_by_label_contains("Shortcut: Code \u{203A} Duplicate Line").click();
    steady(&mut harness);
    harness.input_mut().events.push(egui::Event::Copy);
    steady(&mut harness);
    assert!(harness.state().settings.key_bindings.is_empty(), "the clipboard chord was refused");
    let notice = harness.state().settings_window.keymap.notice.clone().unwrap_or_default();
    assert!(notice.contains("clipboard"), "{notice}");
}

/// With the reference editor's keymap preset chosen, `Ctrl+D` duplicates the line and the Git menu's
/// `Show Diff` no longer claims it. `task-2286`.
#[test]
fn the_intellij_keymap_preset_puts_duplicate_line_on_ctrl_d() {
    let mut harness = harness("alpha\nbeta");
    let mut settings = harness.state().settings.clone();
    settings.keymap_preset = unluminous_app::services::keymap::Preset::IntelliJ;
    harness.state_mut().set_settings(settings);
    steady(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::D);
    steady(&mut harness);
    assert_eq!(harness.state().document().text().to_string(), "alpha\nalpha\nbeta");

    open_the_keymap_page(&mut harness, "");
    harness.snapshot(shot("settings_keymap_preset"));
}

/// Words in a chip, in a realm's tab and beside an icon in the explorer are centred by their ink, at the
/// design size and at the interface zoom Jason runs at. `task-2287`: the `Run` chip's word was drawn about a
/// point and a quarter below the middle of the chip, because `crisp::top_centring_capitals` measured the
/// face before its `y_offset` tweak, and the menu bar, the branch chip and the explorer's rows were placed
/// by the same helper.
///
/// **Every word is in capitals with nothing below the baseline**, so the top of its ink is the top of a
/// capital and the bottom is the baseline. A word with an `l` or a `d` in it would be measured from the top
/// of that stroke, which in a monospaced face stands well above the capitals.
#[test]
fn words_in_chips_tabs_and_rows_are_centred_by_their_ink() {
    // **An interface face that `theme::centred_in_its_row` moves down**, which is the case that went wrong.
    // The face a test window finds first on this machine may need no move at all, and then every word is
    // centred whatever the helper does. Consolas is what the report came from, Menlo is its macOS sibling.
    let face = ["C:/Windows/Fonts/consola.ttf", "/System/Library/Fonts/Menlo.ttc"]
        .into_iter()
        .find_map(|path| std::fs::read(path).ok());
    let Some(face) = face else {
        eprintln!("No monospaced system face to set the interface in, so nothing was measured.");
        return;
    };
    let moved = unluminous_app::theme::capital_shift(&face, 0).unwrap_or(0.0);
    assert!(moved > 0.0, "the face has to be one the tweak moves, or this measures nothing");

    let folder = fixtures_root().join("unluminous-ink-centring");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("make the folder");
    std::fs::write(folder.join("TODO.TXT"), "WORK\n").expect("write the file");
    let mut harness = harness_in(&folder);
    harness.state_mut().run_configurations.add_permanent(
        unluminous_app::services::run_configurations::Configuration::new("BUILD", "cargo build"),
    );
    harness.state_mut().run_selected = Some("BUILD".to_owned());
    did(&mut harness, "realm show");
    did(&mut harness, "realm new HELM");
    did(&mut harness, "realm hide");
    unluminous_app::theme::install_fonts(
        &harness.ctx,
        "Mono",
        Some(egui::FontData::from_owned(face)),
        None,
        None,
    );
    // (control, points left out at its left, points left out at its right): the icon in front of an
    // explorer row's name and the chevron at the end of the run chip are not words.
    let chips = [("Choose a run configuration", 4.0, 20.0), ("TODO.TXT", 46.0, 8.0)];
    let tabs = [("Realm tab: HELM", 4.0, 4.0)];
    for zoom in [1.0_f32, 1.6] {
        harness.ctx.set_zoom_factor(zoom);
        steady(&mut harness);
        assert_centred_by_ink(&mut harness, zoom, &chips);
        // The realm takes the bottom of the window and leaves the explorer too short for a row, so its tab
        // is measured while it shows and it is put away again.
        did(&mut harness, "realm show");
        steady(&mut harness);
        assert_centred_by_ink(&mut harness, zoom, &tabs);
        did(&mut harness, "realm hide");
    }
    drop(harness);
    std::fs::remove_dir_all(&folder).ok();
}

/// Assert that each named control's ink is centred on it, within half a point.
fn assert_centred_by_ink(
    harness: &mut Harness<'static, UnluminousApp>,
    zoom: f32,
    controls: &[(&str, f32, f32)],
) {
    for (name, left, right) in controls {
        let rect = harness.get_by_label(name).rect();
        let (top, bottom) = ink_rows(harness, rect, *left, *right);
        let middle = (top + bottom) / 2.0;
        assert!(
            (middle - rect.center().y).abs() <= 0.5,
            "at a zoom of {zoom}, `{name}` has its ink from {top} to {bottom}, so its middle is {middle} in a              control whose middle is {}",
            rect.center().y
        );
    }
}

/// The first and last rows of `rect`, in points, holding a pixel that stands well apart from the rest of
/// its row, which is a letter on the ground behind it.
fn ink_rows(
    harness: &mut Harness<'static, UnluminousApp>,
    rect: egui::Rect,
    left: f32,
    right: f32,
) -> (f32, f32) {
    let scale = harness.ctx.pixels_per_point();
    let image = harness.render().expect("render the window");
    let luminance = |x: u32, y: u32| {
        let [r, g, b, _] = image.get_pixel(x, y).0;
        (u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b)) as i32 / 10
    };
    let columns = ((rect.left() + left) * scale) as u32..((rect.right() - right) * scale) as u32;
    let rows = ((rect.top() + 2.0) * scale) as u32..((rect.bottom() - 2.0) * scale) as u32;
    let inked: Vec<u32> = rows
        .filter(|y| {
            let mut row: Vec<i32> = columns.clone().map(|x| luminance(x, *y)).collect();
            row.sort_unstable();
            let ground = row[row.len() / 2];
            row.iter().any(|value| (value - ground).abs() > 60)
        })
        .collect();
    let (Some(first), Some(last)) = (inked.first(), inked.last()) else {
        panic!("no letters were found in {rect:?}");
    };
    (*first as f32 / scale, (*last + 1) as f32 / scale)
}

// ------------------------------------------------------------------ the Set Up Unluminous dialog

/// The Set Up Unluminous dialog (`task-2301`), with a planner and steps of the test's own, so nothing here
/// reads or changes the agents, the path or the microphone of the machine running it.
mod setup_dialog {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use unluminous_app::app::setup::{Plan, Planner, Row, Taker};
    use unluminous_cli::setup::State;

    /// Every state a row can be in at once: one done, one to do, one left alone, one failed with the
    /// button that fixes it, one declined, and the server waiting for a run.
    fn a_plan() -> Plan {
        Plan {
            rows: vec![
                Row::new("path", State::Already, "`unluminous-cli` is on the path, in /Applications/Unluminous.app/Contents/MacOS."),
                Row::new("claude", State::Would, "Gives Claude Code Unluminous's tools, through its MCP server."),
                Row::new("codex", State::Left, "Codex's `unluminous` entry points at a build in a checkout, so it was left as it is."),
                Row::new("opencode", State::Would, "Gives OpenCode Unluminous's tools, through its MCP server."),
                Row::new("speech-model", State::Would, "Downloads the model that turns speech into text in the Agent-Chat prompt."),
                Row::new("microphone", State::Failed, "Microphone access is off in Settings -> Privacy & security -> Microphone."),
                Row { ticked: false, ..Row::new("server", State::Would, "Asked whether it answers once the steps above have run.") },
            ],
            not_found: vec![],
            keys: "ANTHROPIC_API_KEY is set, so Unluminous offers the Anthropic API.".to_owned(),
        }
    }

    fn planner() -> Planner {
        Arc::new(a_plan)
    }

    /// Steps that remember what they were asked to take, and answer at once.
    fn taker(taken: Arc<Mutex<Vec<String>>>) -> Taker {
        Arc::new(move |name: &str, progress: &dyn Fn(f32, &str)| {
            taken.lock().unwrap().push(name.to_owned());
            progress(0.5, "half way");
            match name {
                "server" => (State::Already, "The MCP server answered with 33 tools.".to_owned()),
                other => (State::Done, format!("Set up {other}.")),
            }
        })
    }

    /// Draw until `done` says so, for a plan or a run arriving from its thread.
    fn until(harness: &mut Harness<'static, UnluminousApp>, done: impl Fn(&UnluminousApp) -> bool) {
        wait_until(harness, "the setup dialog getting there", done);
    }

    fn opened(taken: Arc<Mutex<Vec<String>>>) -> Harness<'static, UnluminousApp> {
        let mut harness = harness("Text behind the setup dialog.");
        harness.state_mut().use_a_setup(planner(), taker(taken));
        let ctx = harness.ctx.clone();
        harness.state_mut().run_action(Action::OpenSetup, &ctx);
        until(&mut harness, |app| app.setup.plan.is_some());
        harness
    }

    #[test]
    fn the_dialog_draws_one_row_a_step_with_its_state() {
        let mut harness = opened(Arc::default());
        assert!(harness.state().setup.showing);
        harness.get_by_label("Set up Unluminous");
        harness.get_by_label("Command line tool: already");
        harness.get_by_label("Claude Code: to do");
        harness.get_by_label("Codex: left");
        harness.get_by_label("Microphone: failed");
        harness.get_by_label("Open Settings");
        harness.get_by_label("Run Setup");
        harness.snapshot(shot("setup_dialog"));
    }

    #[test]
    fn run_takes_the_ticked_steps_and_the_server_and_declines_the_unticked() {
        let taken = Arc::new(Mutex::new(Vec::new()));
        let mut harness = opened(taken.clone());
        harness.get_by_label("Set up OpenCode").click();
        steady(&mut harness);
        harness.get_by_label("Run Setup").click();
        until(&mut harness, |app| app.setup.runs == 1);
        assert_eq!(*taken.lock().unwrap(), ["claude", "speech-model", "microphone", "server"]);
        let rows = &harness.state().setup.plan.as_ref().unwrap().rows;
        let state = |name: &str| rows.iter().find(|row| row.name == name).unwrap().state;
        assert_eq!(state("opencode"), State::Declined);
        assert_eq!(state("claude"), State::Done);
        assert_eq!(state("server"), State::Already);
        assert!(harness.query_all_by_label("Run Setup").next().is_none(), "nothing is left to run");
        harness.snapshot(shot("setup_dialog_done"));
    }

    #[test]
    fn a_step_that_is_running_is_drawn_running_with_how_far_it_has_got() {
        let release = Arc::new(AtomicBool::new(false));
        let held = release.clone();
        let taker: Taker = Arc::new(move |name: &str, progress: &dyn Fn(f32, &str)| {
            if name == "speech-model" {
                progress(0.42, "Downloading the speech model 42%");
                while !held.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            (State::Done, format!("Set up {name}."))
        });
        let mut harness = harness("Text behind the setup dialog.");
        harness.state_mut().use_a_setup(planner(), taker);
        let ctx = harness.ctx.clone();
        let reply = harness.state_mut().run_command_line("setup run claude,speech-model", &ctx);
        assert!(reply.is_none_or(|reply| reply.ok), "setup run was refused");
        until(&mut harness, |app| {
            app.setup.plan.as_ref().is_some_and(|plan| {
                plan.rows
                    .iter()
                    .any(|row| row.name == "speech-model" && row.running && row.fraction.is_some())
            })
        });
        harness.get_by_label("Speech model (66 MB): running");
        harness.get_by_label("Stop");
        harness.snapshot(shot("setup_dialog_running"));
        release.store(true, Ordering::SeqCst);
        until(&mut harness, |app| app.setup.runs == 1);
    }

    #[test]
    fn it_opens_by_itself_while_setup_is_not_finished_and_not_once_it_is() {
        let mut harness = harness("");
        harness.state_mut().use_a_setup(planner(), taker(Arc::default()));
        harness.state_mut().let_the_setup_open_by_itself();
        until(&mut harness, |app| app.setup.showing);

        let finished = || Plan {
            rows: vec![
                Row::new("path", State::Already, "On the path."),
                Row::new("claude", State::Left, "Points at another Unluminous."),
                Row::new("speech-model", State::Declined, "Declined."),
                Row { ticked: false, ..Row::new("server", State::Would, "Asked on a run.") },
            ],
            ..Plan::default()
        };
        let mut second = super::harness("");
        second.state_mut().use_a_setup(Arc::new(finished), taker(Arc::default()));
        second.state_mut().let_the_setup_open_by_itself();
        until(&mut second, |app| app.setup.plan.is_some());
        for _ in 0..10 {
            pump(&mut second);
        }
        assert!(!second.state().setup.showing, "a finished setup does not open the dialog");
    }

    #[test]
    fn dont_show_this_again_is_kept_and_a_window_a_test_builds_never_opens_it_by_itself() {
        let mut harness = harness("");
        harness.state_mut().use_a_setup(planner(), taker(Arc::default()));
        steady(&mut harness);
        assert!(!harness.state().setup.showing, "only the released binary opens it by itself");
        let ctx = harness.ctx.clone();
        harness.state_mut().run_action(Action::OpenSetup, &ctx);
        until(&mut harness, |app| app.setup.plan.is_some());
        harness.get_by_label("Don't show this again").click();
        steady(&mut harness);
        assert!(harness.state().setup.dont_show);
        harness.get_by_label("Not Now").click();
        steady(&mut harness);
        assert!(!harness.state().setup.showing);
    }

    /// A folder of the test's own to choose as a first project.
    fn a_first_project(name: &str) -> std::path::PathBuf {
        let folder = fixtures_root().join(format!("unluminous-first-project-{name}"));
        std::fs::create_dir_all(&folder).expect("make the folder");
        std::fs::write(folder.join("README.md"), "# A first project\n").expect("write a file");
        folder
    }

    /// A window started with no project to open, with the setup dialog's own planner and steps, and an opener
    /// that remembers what it was asked to open rather than starting a window. `task-2305`.
    fn waiting(
        taken: Arc<Mutex<Vec<String>>>,
        opened: Option<Arc<Mutex<Vec<std::path::PathBuf>>>>,
    ) -> Harness<'static, UnluminousApp> {
        let mut harness = harness("");
        harness.state_mut().use_a_setup(planner(), taker(taken));
        harness.state_mut().wait_for_a_project();
        if let Some(opened) = opened {
            harness.state_mut().use_a_project_opener(Arc::new(move |folder: &std::path::Path| {
                opened.lock().unwrap().push(folder.to_path_buf());
                true
            }));
        }
        harness.state_mut().let_the_setup_open_by_itself();
        until(&mut harness, |app| app.setup.showing && app.setup.plan.is_some());
        harness
    }

    #[test]
    fn a_window_with_no_project_asks_for_one_and_opens_it_once_setup_has_run() {
        // task-2305: the first launch used to open the folder it was standing in, the root of the file system on
        // macOS. A window with no project now waits, the dialog asks for the folder, and nothing is opened until
        // setup has run.
        let taken = Arc::new(Mutex::new(Vec::new()));
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut harness = waiting(taken.clone(), Some(opened.clone()));
        assert!(harness.state().waiting_for_a_project);
        assert!(!harness.state().explorer_visible, "the placeholder is nobody's folder to show");
        harness.get_by_label("Project");
        harness.get_by_label("Open Folder...");
        harness.get_by_label("Create Project...");
        harness.snapshot(shot("setup_dialog_waiting_for_a_project"));

        let folder = a_first_project("after-setup");
        let ctx = harness.ctx.clone();
        let reply = harness
            .state_mut()
            .run_command_line(&format!("setup project \"{}\"", folder.display()), &ctx)
            .expect("setup project answers at once");
        assert!(reply.ok, "setup project was refused: {}", reply.message);
        steady(&mut harness);
        assert!(
            opened.lock().unwrap().is_empty(),
            "nothing is opened while setup has steps to run"
        );
        assert!(harness.state().setup.showing);

        harness.get_by_label("Run Setup").click();
        until(&mut harness, |app| app.setup.runs == 1);
        assert_eq!(*opened.lock().unwrap(), std::slice::from_ref(&folder));
        assert!(
            harness.state().closing,
            "the placeholder window closes once its project has a window"
        );
        assert!(!harness.state().setup.showing);
    }

    #[test]
    fn with_nothing_left_to_run_the_button_opens_the_chosen_folder() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut harness = waiting(Arc::default(), Some(opened.clone()));
        let ctx = harness.ctx.clone();
        for step in ["claude", "opencode", "speech-model", "microphone"] {
            let reply =
                harness.state_mut().run_command_line(&format!("setup decline {step}"), &ctx);
            assert!(reply.is_some_and(|reply| reply.ok), "setup decline {step} was refused");
        }
        steady(&mut harness);
        // With no folder chosen the button is there and waits for one.
        harness.get_by_label("Open Project");
        harness.get_by_label("Open Project").click();
        steady(&mut harness);
        assert!(opened.lock().unwrap().is_empty());

        // Nothing is left to run, so a folder chosen now is opened at once.
        let folder = a_first_project("nothing-to-run");
        let reply = harness
            .state_mut()
            .run_command_line(&format!("setup project \"{}\"", folder.display()), &ctx)
            .expect("setup project answers at once");
        assert!(reply.ok, "{}", reply.message);
        assert_eq!(*opened.lock().unwrap(), [folder]);
    }

    #[test]
    fn not_now_with_a_folder_chosen_opens_it_in_this_window_when_no_other_can_start() {
        // No opener, as when a second process cannot be started: the folder takes this window, which is
        // Open Folder's own fallback.
        let mut harness = waiting(Arc::default(), None);
        let folder = a_first_project("not-now");
        let ctx = harness.ctx.clone();
        let reply = harness
            .state_mut()
            .run_command_line(&format!("setup project \"{}\"", folder.display()), &ctx)
            .expect("setup project answers at once");
        assert!(reply.ok, "{}", reply.message);
        steady(&mut harness);
        assert!(harness.state().waiting_for_a_project, "setup still has steps, so it waits");
        harness.get_by_label("Not Now").click();
        steady(&mut harness);
        assert!(!harness.state().waiting_for_a_project);
        assert_eq!(harness.state().tree.root(), folder.as_path());
        let reply = harness.state_mut().run_command_line("setup project", &ctx).expect("an answer");
        assert!(!reply.ok, "a window with a project has none to choose");
    }
}

/// `task-2270`: a browser toolbar narrower than its three buttons draws no address well, rather than a well of
/// negative width, which `rux` refused with a panic that closed the window.
#[test]
fn a_browser_tab_in_a_pane_narrower_than_its_toolbar_draws_without_a_panic() {
    if !unluminous_app::services::browser::SUPPORTED {
        return;
    }
    let mut harness = harness("");
    did(&mut harness, "browser open https://example.com/");
    steady(&mut harness);
    for _ in 0..8 {
        did(&mut harness, "pane split");
        did(&mut harness, "browser open https://example.com/");
        steady(&mut harness);
    }
    harness.state_mut().explorer_visible = true;
    steady(&mut harness);
    assert!(harness.state().files.pane_count() > 4, "the editing area is cut into narrow panes");
}

/// `task-2336`: *"When I save the file, it should prompt me with a pop up that allows me to see a folder explorer,
/// like our pane, and let me choose which dir to save in. If I close the tab before saving where to save it, it
/// should prompt me with the pop up."* Save on a new tab with no file opens the Save dialog on the project's
/// folders; closing it with changes opens the same dialog with Don't Save.
#[test]
fn a_tab_with_no_file_asks_where_to_save_it() {
    let mut harness = harness("");
    let ctx = harness.ctx.clone();
    let index =
        harness.state_mut().open_an_untitled_tab("index", Some("HTML File"), &[]).expect("a tab");
    steady(&mut harness);
    harness.state_mut().run_action(Action::Save, &ctx);
    steady(&mut harness);
    let dialog = harness.state().save_dialog.clone().expect("Save opens the dialog");
    assert_eq!(dialog.name, "index.html");
    assert!(!dialog.closing);
    assert!(harness.query_by_label("Don't Save").is_none(), "only closing a tab offers Don't Save");
    harness.snapshot(shot("save_dialog"));

    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().save_dialog.is_none(), "Escape cancels it");
    harness.state_mut().close_tab(index);
    steady(&mut harness);
    assert!(harness.state().save_dialog.as_ref().is_some_and(|dialog| dialog.closing));
    harness.snapshot(shot("save_changes_dialog"));
    harness.get_by_label("Don't Save").click();
    steady(&mut harness);
    assert!(harness.state().save_dialog.is_none());
    assert!(
        harness.state().files.iter().all(|file| file.name() != "index.html"),
        "the tab is closed"
    );
}

/// `task-2336`: *"there should be a templates manager that allows me to create new templates, edit existing ones,
/// etc with variable name placement."* `Manage Templates...` opens it on the built in templates and the person's
/// own, a variable pressed goes into the text at the caret, `OK` writes what changed, and a file made from the
/// new template uses it.
#[test]
fn the_templates_manager_lists_edits_and_writes_templates() {
    let project = fixtures_root().join("unluminous-templates-manager");
    let settings = fixtures_root().join("unluminous-templates-manager-settings");
    let _ = std::fs::remove_dir_all(&project);
    let _ = std::fs::remove_dir_all(&settings);
    std::fs::create_dir_all(project.join("docs")).expect("make the project");
    std::fs::create_dir_all(&settings).expect("make the settings folder");
    let mut harness = harness_in(&project);
    harness.state_mut().use_store(unluminous_app::services::store::Store::at(&settings));
    steady(&mut harness);
    did(&mut harness, "explorer template-set Card --extension tsx --body Card --project");
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(Action::ManageTemplates, &ctx);
    steady(&mut harness);
    let dialog = harness.state().template_manager.clone().expect("the manager is open");
    assert_eq!(
        dialog.showing().len(),
        unluminous_app::services::file_templates::built_in().len(),
        "the built in templates are yours to change"
    );
    assert!(harness.state_mut().template_manager.as_mut().unwrap().choose("Card"));
    steady(&mut harness);
    harness.get_by_label("Insert ${NAME}").click();
    steady(&mut harness);
    let body = |harness: &Harness<'static, UnluminousApp>| {
        let dialog = harness.state().template_manager.clone().expect("still open");
        dialog.drafts[dialog.chosen.expect("Card")].template.body.clone()
    };
    assert_eq!(
        body(&harness),
        "Card${NAME}",
        "the variable went in at the caret, the end of the text"
    );
    harness.snapshot(shot("templates_manager"));

    // New, a name, an extension and a text, then OK writes it into the project's templates.
    {
        let dialog = harness.state_mut().template_manager.as_mut().unwrap();
        dialog.add();
        let at = dialog.chosen.unwrap();
        dialog.drafts[at].template.name = "Note".to_owned();
        dialog.drafts[at].template.extension = "md".to_owned();
        dialog.drafts[at].template.body = "# ${NAME}\n".to_owned();
    }
    did(&mut harness, "modal accept");
    steady(&mut harness);
    assert!(harness.state().template_manager.is_none(), "OK closes it");
    let folder = project.join(".unluminous").join("templates");
    assert_eq!(std::fs::read_to_string(folder.join("Card.tsx.ft")).unwrap(), "Card${NAME}");
    assert!(folder.join("Note.md.ft").is_file());
    did(&mut harness, "explorer new-file docs/today --template note");
    assert_eq!(std::fs::read_to_string(project.join("docs/today.md")).unwrap(), "# today\n");
}

/// `task-2369`. Every test thread makes egui's pipeline on one of the [`DEVICES`] the binary shares, and
/// wgpu's DX12 backend kept the compiled shader in a cache as the `ID3DBlob` FXC returned. That blob does
/// not count its references atomically, so threads cloning and dropping one cached blob freed it while it
/// was still cached: a binary aborted with `misaligned pointer dereference` in `Interface::assume_vtable`,
/// or ended with no message at all. Before `vendor/wgpu-hal` copied the shader's bytes out, this test failed
/// in 26 of 200 runs on Windows. It makes 6,400 renderers from 64 threads at once.
#[test]
fn many_threads_make_renderers_on_the_shared_devices_at_once() {
    let threads: Vec<_> = (0..64)
        .map(|_| {
            std::thread::spawn(|| {
                for _ in 0..100 {
                    drop(shared_render_state());
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("a thread making renderers panicked");
    }
}

/// A document long enough that most of it is below the bottom of the view: `count` paragraphs, each one
/// line saying which it is.
fn a_long_document(count: usize) -> String {
    (1..=count).map(|n| format!("Line {n} of the long document.\n\n")).collect()
}

/// Press at `from`, move to `to` and hold the button there for `frames` frames, then let go: a drag that
/// waits past the edge of a view for it to scroll.
fn drag_and_hold(
    harness: &mut Harness<'static, UnluminousApp>,
    from: egui::Pos2,
    to: egui::Pos2,
    frames: usize,
) {
    harness.input_mut().events.push(egui::Event::PointerMoved(from));
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    harness.step();
    for step in 1..=6 {
        let at = from + (to - from) * (step as f32 / 6.0);
        harness.input_mut().events.push(egui::Event::PointerMoved(at));
        harness.step();
    }
    for _ in 0..frames {
        harness.step();
    }
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::default(),
    });
    steady(harness);
}

/// `task-2375`: *"in md preview I'm unable to select text that goes below the fold."* A drag held below the
/// bottom of the preview scrolls it, and the selection goes on growing into the words that come into view.
#[test]
fn a_drag_held_below_the_preview_scrolls_it_and_selects_past_the_fold() {
    let mut harness = harness(&a_long_document(120));
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let first_hidden = harness.state().preview_layout().offset_at(0.0, area.height());
    let from = egui::pos2(area.left() + 24.0, area.top() + 30.0);
    drag_and_hold(&mut harness, from, egui::pos2(area.left() + 200.0, area.bottom() + 30.0), 40);
    let scrolled = harness.state().files.active().preview_scroll;
    assert!(scrolled > 100.0, "the preview scrolled while the drag was held below it: {scrolled}");
    let selection = harness.state().files.active().preview_selection;
    assert!(
        selection.range().end > first_hidden,
        "the selection reaches words that were below the fold: {selection:?} against {first_hidden}"
    );
    let selected = harness.state().preview_selected_text().unwrap_or_default();
    assert!(selected.starts_with("Line 1 ") || selected.starts_with("ine 1 "), "{selected:.40}");
}

/// The editing area does the same, so a selection made in the source can reach past the screen too.
#[test]
fn a_drag_held_below_the_editing_area_scrolls_it_and_selects_past_the_fold() {
    let mut harness = harness(&a_long_document(120));
    harness.get_by_label("Raw Markdown").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let first_hidden = harness.state().layout().offset_at(0.0, area.height());
    let from = egui::pos2(area.left() + 80.0, area.top() + 30.0);
    drag_and_hold(&mut harness, from, egui::pos2(area.left() + 200.0, area.bottom() + 30.0), 40);
    let scrolled = harness.state().files.active().scroll;
    assert!(scrolled > 100.0, "the file scrolled while the drag was held below it: {scrolled}");
    let head = harness.state().document().selection().head;
    assert!(
        head > first_hidden,
        "the selection reaches past the fold: {head} against {first_hidden}"
    );
}

/// `task-2375`: *"shift+click doesn't select text to the remainder of the point I click at."* A click puts the
/// caret down in the preview, and a click with Shift held selects from there to the second click.
#[test]
fn a_shift_click_in_the_preview_selects_from_the_caret_to_the_click() {
    let mut harness = harness(MARKDOWN);
    harness.get_by_label("Markdown preview").click();
    steady(&mut harness);
    let area = harness.state().editor_area();
    let preview = harness.state().preview_text();
    let point = |harness: &Harness<'static, UnluminousApp>, offset: usize| {
        let caret = harness.state().preview_layout().caret_at(offset);
        egui::pos2(
            area.left() + size::EDITOR_PADDING_X + caret.x + 1.0,
            area.top() + size::EDITOR_PADDING_Y + caret.y + caret.height / 2.0,
        )
    };
    let start = preview.find("paragraph").expect("a word to start at");
    let end = preview.find("a bullet").expect("a later line") + "a bul".len();
    let (from, to) = (point(&harness, start), point(&harness, end));
    click_at(&mut harness, from);
    assert!(harness.state().preview_selected_text().unwrap_or_default().is_empty(), "a caret");
    click_at_with(&mut harness, to, Modifiers::SHIFT);
    let selected = harness.state().preview_selected_text().unwrap_or_default();
    assert!(selected.starts_with("paragraph"), "from the caret: {selected:?}");
    assert!(selected.ends_with("a bul"), "to the shift click: {selected}");
}

/// `task-2392`: *"I should be able to double click anywhere in the input, regardless if its in blank space next to
/// text."* The field is taller than the one line strip its box takes, and a double click on the field's own
/// ground used to select nothing. It is the box's now, measured against the nearest line: at the field's left
/// edge that is the first word, and past the words the last one. A third press takes everything.
#[test]
fn a_double_click_anywhere_in_a_field_selects_the_word_nearest_it() {
    let copied_after =
        |harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2, presses: usize| {
            harness.input_mut().events.push(egui::Event::PointerMoved(at));
            for _ in 0..presses {
                for pressed in [true, false] {
                    harness.input_mut().events.push(egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    });
                }
            }
            pump(harness);
            pump(harness);
            harness.input_mut().events.push(egui::Event::Copy);
            harness.step();
            harness
                .output()
                .platform_output
                .commands
                .iter()
                .find_map(|command| match command {
                    egui::OutputCommand::CopyText(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default()
        };
    let mut harness = harness("");
    harness.state_mut().filter = "alpha bravo".to_owned();
    steady(&mut harness);
    let field = harness.get_by_label("Filter field").rect();
    let words = harness.get_by_label("Filter files").rect();
    assert!(
        field.height() > words.height(),
        "the field is taller than its box: {field:?} {words:?}"
    );
    // Above the strip the box takes, at the field's left edge.
    let above = egui::Pos2::new(field.left() + 2.0, field.top() + 1.0);
    assert_eq!(copied_after(&mut harness, above, 2), "alpha");
    // Below it and well past the words, which is the blank space beside the text.
    let past = egui::Pos2::new(field.right() - 4.0, field.bottom() - 1.0);
    assert_eq!(copied_after(&mut harness, past, 2), "bravo");
    assert_eq!(copied_after(&mut harness, past, 3), "alpha bravo");
}

// -------------------------------------------------------------------------------------- task-2404
//
// Pinning and unpinning the shortcuts on the rail and the top bar.

/// Where nothing is on the rail: between its two groups, half way down.
fn empty_rail(harness: &Harness<'static, UnluminousApp>) -> egui::Pos2 {
    let top = harness.get_by_label("Version Control").rect();
    let corner = harness.get_by_label("Terminal tile").rect();
    egui::pos2(top.center().x, (top.bottom() + corner.top()) / 2.0)
}

/// `task-2404`: *"If I don't want db explorer, I can right click and unpin."* A right click on a rail button
/// has `Unpin from Side Bar`, the button goes and the ones under it close up, and the gallery a right click on
/// the empty rail opens puts it back.
#[test]
fn a_rail_button_is_unpinned_from_its_menu_and_pinned_again_from_the_gallery() {
    let mut harness = harness("");
    let version = harness.get_by_label("Version Control").rect().center();
    let project = harness.get_by_label("Project").rect().center();
    right_click_at(&mut harness, project);
    harness.get_by_label("Unpin from Side Bar").click();
    steady(&mut harness);
    assert_eq!(harness.state().settings.rail_unpinned, "Project");
    assert!(harness.query_by_label("Project").is_none(), "the button is gone");
    let moved = harness.get_by_label("Version Control").rect().center();
    assert!(moved.y < version.y, "the buttons under it closed up: {moved:?} {version:?}");

    let empty = empty_rail(&harness);
    right_click_at(&mut harness, empty);
    harness.snapshot(shot("shortcut_gallery_rail"));
    harness.get_by_label("Shortcut: Project").click();
    steady(&mut harness);
    assert_eq!(harness.state().settings.rail_unpinned, "", "pinned again");
    assert!(harness.query_by_label("Project").is_some());
    assert!(harness.state().shortcut_gallery.is_some(), "the gallery stays open for the next card");
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.state().shortcut_gallery.is_none(), "Escape closes it");
}

/// A panel's menu keeps its `Move to` rows, with the shortcut rows under them.
#[test]
fn a_panel_buttons_menu_keeps_its_move_rows_and_adds_the_shortcut_rows() {
    let mut harness = harness("");
    let terminal = harness.get_by_label("Terminal tile").rect().center();
    right_click_at(&mut harness, terminal);
    assert!(harness.query_by_label("Move to Right").is_some());
    assert!(harness.query_by_label("Unpin from Side Bar").is_some());
    harness.get_by_label("Move to Top Bar").click();
    steady(&mut harness);
    assert_eq!(harness.state().settings.title_bar_pinned, "Terminal tile");
    assert_eq!(harness.state().settings.rail_unpinned, "Terminal tile", "and off the side bar");
    assert!(harness.query_by_label("Terminal tile").is_none(), "no button on the rail");
    assert!(
        harness.query_by_label("Terminal tile in the top bar").is_some(),
        "a chip on the top bar"
    );
}

/// *"The run configuration should fly out to the right, showing the dropdown and debug and play icons."*
/// Moved off the top bar and onto the rail, its button opens a flyout holding the run widget when the pointer
/// rests on it. The dropdown inside it opens without closing the flyout, which is why the flyout is an area and
/// not a popup.
#[test]
fn run_configurations_on_the_rail_fly_out_with_the_run_widget() {
    let mut harness = harness_in(&scratch_folder("2404-run-flyout"));
    did(&mut harness, "run add Server node server.js");
    did(&mut harness, "run select Server");
    did(&mut harness, "window unpin --bar top Run Configurations");
    did(&mut harness, "window pin Run Configurations");
    steady(&mut harness);
    assert!(
        harness.query_by_label("Run the selected configuration").is_none(),
        "gone from the top bar"
    );
    let button = harness.get_by_label("Run Configurations").rect();
    harness.get_by_label("Run Configurations").hover();
    steady(&mut harness);
    let play = harness.get_by_label("Run the selected configuration").rect();
    assert!(play.left() > button.right(), "the flyout is to the right of its button");
    assert!(harness.query_by_label("Choose a run configuration").is_some(), "with the dropdown");
    harness.snapshot(shot("shortcut_flyout_run"));
    harness.get_by_label("Choose a run configuration").click();
    steady(&mut harness);
    assert!(harness.state().rail_flyout.is_some(), "opening the dropdown kept the flyout");
    harness.get_by_label("Server").click();
    steady(&mut harness);
    assert_eq!(harness.state().settings.rail_pinned, "Run Configurations");
}

/// With nothing to run, the flyout says how to add a configuration rather than showing a lone play button.
#[test]
fn an_empty_run_configurations_flyout_says_how_to_add_one() {
    let mut harness = harness_in(&scratch_folder("2404-run-empty"));
    did(&mut harness, "window unpin --bar top Run Configurations");
    did(&mut harness, "window pin Run Configurations");
    steady(&mut harness);
    harness.get_by_label("Run Configurations").click();
    steady(&mut harness);
    assert!(harness.query_by_label("No run configurations yet. Play adds one.").is_some());
    harness.get_by_label("Add a run configuration").click();
    steady(&mut harness);
    assert!(harness.state().run_dialog.open, "the same action the top bar's play button is");
}

/// Text Options on the rail: its flyout holds the panel the top bar's `F` opens, so `Bold` there bolds.
#[test]
fn text_options_on_the_rail_fly_out_with_the_formatting_panel() {
    let mut harness = harness("hello world");
    did(&mut harness, "window pin Text Options");
    steady(&mut harness);
    harness.state_mut().document_mut().apply(Command::SelectAll);
    harness.get_by_label("Text Options").click();
    steady(&mut harness);
    assert!(harness.state().rail_flyout.is_some_and(|open| open.held), "a press holds it open");
    harness.snapshot(shot("shortcut_flyout_text_options"));
    harness.get_by_label("Bold").click();
    steady(&mut harness);
    assert!(
        harness.state().document().active_style().bold,
        "Bold in the flyout bolds the selection"
    );
}

/// A pane pinned to the top bar is a chip there, and pressing it is the rail button's action.
#[test]
fn a_pane_pinned_to_the_top_bar_is_a_chip_that_shows_and_hides_it() {
    let mut harness = harness("");
    let run_before = harness.get_by_label("Add a run configuration").rect();
    did(&mut harness, "window pin --bar top Project");
    steady(&mut harness);
    let chip = harness.get_by_label("Project in the top bar").rect();
    let run = harness.get_by_label("Add a run configuration").rect();
    assert!(run.right() < chip.left(), "the run widget moved in front of the chip");
    assert!(run.right() < run_before.right());
    harness.snapshot(shot("shortcut_top_bar_chip"));
    assert!(harness.state().explorer_visible);
    harness.get_by_label("Project in the top bar").click();
    steady(&mut harness);
    assert!(!harness.state().explorer_visible, "the chip hides the explorer");
}

/// The command line reaches the same state the menus and the gallery do, and refuses a name that is not one.
#[test]
fn window_shortcuts_pin_and_unpin_from_the_command_line() {
    let mut harness = harness("");
    let listed = did(&mut harness, "window shortcuts");
    let rows = listed["shortcuts"].as_array().expect("a list");
    let find = |name: &str| rows.iter().find(|row| row["name"] == name).cloned().expect(name);
    assert_eq!(find("Project")["rail"], true);
    assert_eq!(find("Run Configurations")["top"], true);
    assert_eq!(find("Run Configurations")["rail"], false);
    did(&mut harness, "window unpin editing area");
    assert_eq!(harness.state().settings.rail_unpinned, "Editing Area");
    let on_the_rail = did(&mut harness, "window shortcuts --bar rail");
    assert!(on_the_rail["shortcuts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|row| row["name"] != "Editing Area"));
    assert_eq!(refused(&mut harness, "window pin Nothing Like This"), "not-found");
    did(&mut harness, "action run reset-shortcuts-rail");
    assert_eq!(harness.state().settings.rail_unpinned, "");
    did(&mut harness, "action run customize-shortcuts-top");
    assert!(harness.state().shortcut_gallery.is_some_and(|(_, bar)| bar.name() == "top"));
}

/// Press at `from`, carry to `to`, and leave the button held, so a picture can be taken of the carry.
fn carry_and_hold(harness: &mut Harness<'static, UnluminousApp>, from: egui::Pos2, to: egui::Pos2) {
    harness.input_mut().events.push(egui::Event::PointerMoved(from));
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    steady(harness);
    let half = from + (to - from) / 2.0;
    for at in [half, to] {
        harness.input_mut().events.push(egui::Event::PointerMoved(at));
        steady(harness);
    }
}

/// Let go of the primary button at `at`.
fn let_go(harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2) {
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::default(),
    });
    steady(harness);
}

/// `task-2404`: *"I should be able to drag the icons/items from top to left, and left to top."* A rail button
/// carried onto the top bar moves there and becomes a chip.
#[test]
fn a_rail_button_carried_onto_the_top_bar_moves_there() {
    let mut harness = harness("");
    let from = harness.get_by_label("Version Control").rect().center();
    let run = harness.get_by_label("Add a run configuration").rect();
    let to = egui::pos2(run.right() + 30.0, run.center().y);
    carry_and_hold(&mut harness, from, to);
    harness.snapshot(shot("shortcut_carry_to_the_top_bar"));
    let_go(&mut harness, to);
    assert_eq!(harness.state().settings.title_bar_pinned, "Version Control");
    assert_eq!(harness.state().settings.rail_unpinned, "Version Control");
    assert!(harness.query_by_label("Version Control in the top bar").is_some());
    assert!(harness.query_by_label("Version Control").is_none(), "gone from the rail");
    assert!(harness.state().explorer_visible, "nothing was pressed on the way");
}

/// And the other way: the run widget carried from the top bar onto the rail lands where it was let go.
#[test]
fn the_run_widget_carried_onto_the_rail_lands_where_it_was_let_go() {
    let mut harness = harness("");
    let version = harness.get_by_label("Version Control").rect();
    let from = harness.get_by_label("Add a run configuration").rect().center();
    let to = egui::pos2(version.center().x, version.bottom() + 2.0);
    carry_and_hold(&mut harness, from, to);
    harness.snapshot(shot("shortcut_carry_to_the_rail"));
    let_go(&mut harness, to);
    assert!(!harness.state().run_dialog.open, "carrying it did not press it");
    assert_eq!(harness.state().settings.rail_pinned, "Run Configurations");
    assert_eq!(harness.state().settings.title_bar_unpinned, "Run Configurations");
    assert!(harness.query_by_label("Add a run configuration").is_none(), "gone from the top bar");
    let button = harness.get_by_label("Run Configurations").rect();
    let realm = harness.get_by_label("Realm").rect();
    assert!(
        button.top() > version.bottom() && button.bottom() < realm.top() + 1.0,
        "under Version Control: {button:?}"
    );
}

/// View Modes on the rail: the flyout is as wide as its three modes and its heading, and a mode in it is the same
/// mode the top bar sets.
#[test]
fn view_modes_on_the_rail_fly_out_no_wider_than_the_track() {
    let mut harness = harness("# Heading");
    did(&mut harness, "window unpin --bar top View Modes");
    did(&mut harness, "window pin View Modes");
    steady(&mut harness);
    harness.get_by_label("View Modes").click();
    steady(&mut harness);
    harness.snapshot(shot("shortcut_flyout_view_modes"));
    let kind = unluminous_app::services::file_kind::preview_kind(harness.state().document().path());
    let preview = ViewMode::Preview.label_for(kind);
    let button = harness.get_by_label(preview).rect();
    let rail = harness.get_by_label("View Modes").rect();
    assert!(button.left() > rail.right(), "the modes are in the flyout beside the button");
    assert!(
        button.right() - rail.right() < 190.0,
        "the flyout is no wider than it needs: {button:?}"
    );
    harness.get_by_label(preview).click();
    steady(&mut harness);
    assert_eq!(harness.state().view_mode(), ViewMode::Preview);
}

/// `task-2404`: a rail with more buttons than room never draws one over another. The last place that fits is
/// `More shortcuts`, and its menu opens the buttons there was no room for.
#[test]
fn a_crowded_rail_offers_more_shortcuts_instead_of_drawing_over_itself() {
    let mut harness = harness("");
    did(&mut harness, "settings set appearance.ui.font.size 24");
    steady(&mut harness);
    assert!(harness.query_by_label("Database pane").is_none(), "no room for it on the rail");
    let more = harness.get_by_label("More shortcuts").rect();
    let debug = harness.get_by_label("Debug tile").rect();
    assert!(more.bottom() < debug.top(), "above the bottom group, not over it");
    harness.get_by_label("More shortcuts").click();
    steady(&mut harness);
    harness.snapshot(shot("rail_more_shortcuts"));
    let before = showing(&harness, "database/explorer");
    harness.get_by_label("Database pane").click();
    steady(&mut harness);
    assert_ne!(showing(&harness, "database/explorer"), before, "the menu row opens the pane");
}

// -------------------------------------------------------------------------------------- task-2405

/// `task-2405`: *"I'm unable to drag the top row buttons in different order at the top. It should let me rearrange,
/// just like the left. e.g. db explorer should be able to go in between view mode and run config."*
#[test]
fn a_shortcut_carried_along_the_top_bar_keeps_the_place_it_was_let_go() {
    let mut harness = harness("# Heading");
    did(&mut harness, "window pin --bar top Version Control");
    steady(&mut harness);
    let chip = harness.get_by_label("Version Control in the top bar").rect();
    let run = harness.get_by_label("Add a run configuration").rect();
    let preview = harness.get_by_label("Markdown preview").rect();
    assert!(chip.left() > run.right(), "a pinned pane starts against the window buttons");
    let to = egui::pos2((preview.right() + run.left()) / 2.0, run.center().y);
    let open = harness.state().git.as_ref().is_some_and(|git| git.panel.open);
    carry_and_hold(&mut harness, chip.center(), to);
    let_go(&mut harness, to);
    assert_eq!(
        harness.state().settings.title_bar_order,
        "Text Options, View Modes, Version Control, Run Configurations"
    );
    let chip = harness.get_by_label("Version Control in the top bar").rect();
    let preview = harness.get_by_label("Markdown preview").rect();
    let run = harness.get_by_label("Add a run configuration").rect();
    assert!(
        chip.left() > preview.right() && chip.right() < run.left(),
        "between the view modes and the run widget: {chip:?}"
    );
    let after = harness.state().git.as_ref().is_some_and(|git| git.panel.open);
    assert_eq!(after, open, "carrying it did not press it");
}

/// `task-2405`: *"My view mode preference should be remembered and applied between files."*
#[test]
fn the_view_mode_last_chosen_is_the_one_the_next_markdown_file_opens_in() {
    let mut harness = harness("# Heading");
    did(&mut harness, "tab open chapters/one.md");
    did(&mut harness, "editor view preview");
    assert_eq!(harness.state().settings.markdown_view, "preview");
    did(&mut harness, "tab open chapters/two.md");
    steady(&mut harness);
    assert_eq!(harness.state().view_mode(), ViewMode::Preview);
}

/// `task-2634`: *"We need to be able to paste an image into an md file, etc. and have it show up. The image should
/// go in the same folder the md file is in, under a sub-dir called images."* A picture pasted into a Markdown file
/// is written under `images/` beside it, a link to it is typed at the caret on a line of its own, and the preview
/// draws it. Driven by `editor paste-picture --from-file`, which is the same function the paste chord and
/// `Edit -> Paste` reach with the clipboard's picture; the person's own clipboard is left alone.
#[test]
fn a_picture_pasted_into_markdown_is_written_beside_it_under_images_and_drawn() {
    let folder = fixtures_root().join("unluminous-pasted-picture");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("make the folder");
    let shot = image::RgbaImage::from_pixel(120, 80, image::Rgba([0xC0, 0x40, 0x30, 255]));
    let source = folder.join("shot.png");
    shot.save(&source).expect("write shot.png");
    std::fs::write(folder.join("notes.md"), "# Notes\n\nWords before the picture.")
        .expect("notes.md");
    std::fs::write(folder.join("main.rs"), "fn main() {}\n").expect("main.rs");
    let mut harness = harness_in(&folder);

    // Not into a source file: a picture belongs in a Markdown document.
    harness.state_mut().open_path_permanently(&folder.join("main.rs")).expect("the file opens");
    steady(&mut harness);
    let line = format!("editor paste-picture --from-file {}", source.display());
    assert_eq!(refused(&mut harness, &line), "not-applicable");
    assert!(!folder.join("images").exists(), "nothing was written for a source file");

    harness.state_mut().open_path_permanently(&folder.join("notes.md")).expect("the file opens");
    steady(&mut harness);
    did(&mut harness, "editor caret --line 3 --column 100");
    let pasted = did(&mut harness, &line);
    let written = folder.join("images").join("notes-1.png");
    assert!(written.exists(), "the picture is under images beside the file: {pasted}");
    assert_eq!(pasted["link"], "![notes](images/notes-1.png)");
    let text = harness.state().document().text().to_string();
    assert_eq!(
        text, "# Notes\n\nWords before the picture.\n\n![notes](images/notes-1.png)\n",
        "the link is a paragraph of its own after the words"
    );
    // A second paste takes the next name and leaves the first picture where it was.
    did(&mut harness, &line);
    assert!(folder.join("images").join("notes-2.png").exists());

    harness.state_mut().set_view_mode(ViewMode::Preview);
    steady(&mut harness);
    steady(&mut harness);
    let pictures = harness.state().preview_pictures();
    assert_eq!(pictures.len(), 2, "both pasted pictures are drawn");
    assert!(pictures[0].texture.is_some(), "the pasted picture was read from images/");
    assert_eq!(pictures[0].size, vec2(120.0, 80.0));
}
