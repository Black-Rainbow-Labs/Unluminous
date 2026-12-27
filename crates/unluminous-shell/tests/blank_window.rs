//! The example application, driven and photographed: the title bar, the page, the modal, a toast and the themes.

use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use unluminous_shell::testing::harness::{builder, report, shot, steady, wait_until};

#[path = "../examples/blank_window.rs"]
mod blank_window;

use blank_window::{Action, BlankWindow, BLANK};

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

/// Type into the chat's prompt and press Enter.
fn say(harness: &mut Harness<'static, BlankWindow>, words: &str) {
    harness.get_by_label("Message").click();
    steady(harness);
    harness.get_by_label("Message").type_text(words);
    steady(harness);
    harness.key_press(egui::Key::Enter);
}

/// Give the window frames until the turn is over.
fn until_it_has_answered(harness: &mut Harness<'static, BlankWindow>) {
    wait_until(harness, "the scripted model has answered", |window| {
        let chat = window.chat.as_ref().expect("the chat is open");
        !chat.pane.is_answering() && chat.pane.chat().messages.len() > 1
    });
}

#[test]
fn a_model_reached_at_an_address_calls_a_tool_and_reads_its_answer() {
    let mut harness = window();
    let ctx = harness.ctx.clone();
    harness.state_mut().run(Action::ShowTheChat, &ctx);
    steady(&mut harness);
    say(&mut harness, "Make it light, please.");
    until_it_has_answered(&mut harness);

    let chat = harness.state().chat.as_ref().expect("the chat is open");
    // What the model was sent: the tool with the question, and the tool's answer with the second request.
    let sent = chat.model.requests();
    assert_eq!(sent.len(), 2, "{sent:#?}");
    assert_eq!(sent[0]["tools"][0]["function"]["name"], "set_theme");
    let said: Vec<&serde_json::Value> = sent[1]["messages"].as_array().unwrap().iter().collect();
    let answer = said.last().unwrap();
    assert_eq!(answer["role"], "tool");
    assert_eq!(answer["tool_call_id"], "call-1");
    assert!(answer["content"].as_str().unwrap().contains("Blank Light"), "{answer}");
    // What the tool did, and what the model then said.
    assert_eq!(unluminous_shell::theme::active().name, "Blank Light");
    let last = chat.pane.chat().last().expect("an answer").text();
    assert!(
        last.starts_with("Done. The window answered:") && last.contains("Blank Light"),
        "{last}"
    );
    if this_platform_has_pictures() {
        let mut results = SnapshotResults::new();
        let chat = harness.state_mut().chat.as_mut().unwrap();
        chat.frame.draw_deterministically();
        // How long it took is written under the answer, and is different on every run.
        for message in &mut chat.pane.session_mut().chat.messages {
            message.took_ms = message.took_ms.map(|_| 1_000);
            for call in &mut message.tools {
                call.took = call.took.map(|_| 100);
            }
        }
        harness.set_size(egui::vec2(1100.0, 600.0));
        steady(&mut harness);
        results.add(harness.try_snapshot(shot("blank_chat")));
        report(results);
    }
}

#[test]
fn an_at_sign_offers_what_the_application_has_and_enter_takes_it() {
    let mut harness = window();
    let ctx = harness.ctx.clone();
    harness.state_mut().run(Action::ShowTheChat, &ctx);
    steady(&mut harness);
    harness.get_by_label("Message").click();
    steady(&mut harness);
    harness.get_by_label("Message").type_text("@");
    steady(&mut harness);
    for name in ["Mention: dark", "Mention: light", "Mention: glass"] {
        assert!(harness.query_by_label(name).is_some(), "{name}");
    }
    harness.key_press(egui::Key::ArrowDown);
    steady(&mut harness);
    harness.key_press(egui::Key::Enter);
    steady(&mut harness);
    let chat = &harness.state().chat.as_ref().unwrap().pane;
    assert_eq!(chat.draft, "Make the window light, please.");
    assert!(chat.chat().messages.is_empty(), "Enter took the row and sent nothing");
    assert!(harness.query_by_label("Mention: light").is_none());
}

#[test]
fn tab_takes_a_row_and_escape_puts_the_list_away_with_the_prompt_keeping_the_keyboard() {
    let mut harness = window();
    let ctx = harness.ctx.clone();
    harness.state_mut().run(Action::ShowTheChat, &ctx);
    steady(&mut harness);
    harness.get_by_label("Message").click();
    steady(&mut harness);
    harness.get_by_label("Message").type_text("@");
    steady(&mut harness);
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);
    assert!(harness.query_by_label("Mention: dark").is_none(), "Escape put it away");
    // The prompt still has the keyboard, and the same `@` stays quiet until the caret leaves it.
    harness.event(egui::Event::Text("g".to_owned()));
    steady(&mut harness);
    assert_eq!(harness.state().chat.as_ref().unwrap().pane.draft, "@g");
    assert!(harness.query_by_label("Mention: glass").is_none());
    harness.event(egui::Event::Text(" @g".to_owned()));
    steady(&mut harness);
    assert!(harness.query_by_label("Mention: glass").is_some());
    harness.key_press(egui::Key::Tab);
    steady(&mut harness);
    let draft = &harness.state().chat.as_ref().unwrap().pane.draft;
    assert_eq!(draft, "@g Make the window glass, please.");
}

#[test]
fn a_picture_goes_up_with_the_question_and_nothing_is_written_down() {
    let mut harness = window();
    let ctx = harness.ctx.clone();
    harness.state_mut().run(Action::ShowTheChat, &ctx);
    let picture = include_bytes!("../icons/logo/logo.png").to_vec();
    let chat = harness.state_mut().chat.as_mut().unwrap();
    chat.pane.attach_bytes("logo.png".to_owned(), "image/png".to_owned(), picture.clone());
    steady(&mut harness);
    say(&mut harness, "What is this?");
    until_it_has_answered(&mut harness);
    let chat = harness.state().chat.as_ref().unwrap();
    let sent = chat.model.requests();
    let parts = sent[0]["messages"].as_array().unwrap().last().unwrap()["content"].clone();
    let url = parts
        .as_array()
        .expect("words and a picture")
        .iter()
        .find_map(|part| part["image_url"]["url"].as_str())
        .expect("a picture");
    let data = url.strip_prefix("data:image/png;base64,").expect("a PNG");
    assert_eq!(unluminous_chat::base64::decode(data), Some(picture));
    // The conversation is in the host's memory and nowhere else: no folder was given.
    let kept = chat.pane.host().store.list(10);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id, chat.pane.conversation_id());
}
