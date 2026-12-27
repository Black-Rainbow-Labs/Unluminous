//! The example application, driven and photographed: the title bar, the page, the modal, a toast and the themes.

use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use unluminous_shell::testing::harness::{builder, report, shot, steady};

#[path = "../examples/blank_window.rs"]
mod blank_window;

use blank_window::{BlankWindow, BLANK};

/// Whether pictures have been accepted on this platform, or are being accepted now. Each platform has its own set,
/// and one nobody has looked at yet is not something to compare with.
fn this_platform_has_pictures() -> bool {
    let first = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let accepting = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let there = first.join(format!("{}.png", shot("blank_dark"))).exists();
    if !there {
        println!("no picture of the example has been accepted on this platform; UPDATE_SNAPSHOTS=1 makes one");
    }
    accepting || there
}

/// The example's window, as `Blank` rather than as Unluminous.
fn window() -> Harness<'static, BlankWindow> {
    unluminous_shell::product::install(BLANK);
    let mut harness = builder()
        .with_size(egui::vec2(900.0, 600.0))
        .build_eframe(|cc| BlankWindow::new(&cc.egui_ctx, std::env::temp_dir().join("blank-web")));
    steady(&mut harness);
    harness
}

#[test]
fn another_applications_window_is_drawn_in_all_three_themes_with_a_modal_and_a_toast() {
    if !this_platform_has_pictures() {
        return;
    }
    let mut harness = window();
    let mut results = SnapshotResults::new();
    for (theme, picture) in [
        ("Blank Dark", "blank_dark"),
        ("Blank Light", "blank_light"),
        ("Blank Glass", "blank_glass"),
    ] {
        harness.get_by_label(theme).click();
        steady(&mut harness);
        results.add(harness.try_snapshot(shot(picture)));
    }
    harness.get_by_label("Blank Dark").click();
    steady(&mut harness);
    harness.get_by_label("Say hello").click();
    steady(&mut harness);
    results.add(harness.try_snapshot(shot("blank_toast")));
    harness.get_by_label("Open the dialog").click();
    // The backdrop is a photograph of the window, which a test's window never answers with, so the plain one is
    // drawn after a second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    steady(&mut harness);
    results.add(harness.try_snapshot(shot("blank_modal")));
    report(results);
}

#[test]
fn the_window_is_called_what_the_product_is_called() {
    let harness = window();
    assert!(
        harness.query_by_label("Blank").is_some(),
        "the application menu carries the product's name"
    );
    assert!(harness.query_by_label("Unluminous").is_none());
}

#[test]
fn the_dialog_opens_from_its_shortcut_and_enter_answers_it() {
    let mut harness = window();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::D);
    steady(&mut harness);
    harness.get_by_label("Name").click();
    steady(&mut harness);
    harness.get_by_label("Name").type_text("Ada");
    steady(&mut harness);
    harness.key_press(egui::Key::Enter);
    steady(&mut harness);
    assert!(harness.query_by_label("Greet").is_none(), "the dialog closed");
    assert!(harness.query_by_label("Dismiss notice 1").is_some(), "and said so in a notice");
}
