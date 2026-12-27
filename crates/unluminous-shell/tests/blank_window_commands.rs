//! The example driven by an agent: an MCP server lists its tools and calls each one through the real loopback channel
//! into a real window, and is refused by a locked window and by a closed channel.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::{json, Value};
use unluminous_control::mcp::driver::Windows;
use unluminous_control::mcp::{server::Server, tools::Shape};
use unluminous_shell::testing::harness::{builder, steady};

// The chat's scripted model is read by `tests/blank_window.rs` only.
#[allow(dead_code)]
#[path = "../examples/blank_window.rs"]
mod blank_window;

use blank_window::commands::{COMMANDS, PROGRAM};
use blank_window::{Action, BlankWindow, BLANK};

/// One window at a time: where the instance files go is an environment variable, and each is named after the process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The example's window with its channel in a folder of the test's own, and an MCP server that has never heard of it.
struct Driven {
    harness: Harness<'static, BlankWindow>,
    instances: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Drop for Driven {
    fn drop(&mut self) {
        self.harness.state_mut().channel = None;
        std::fs::remove_dir_all(&self.instances).ok();
    }
}

/// Open the window.
/// @param name - names the test's folder
/// @param enabled - whether its channel is opened
fn driven(name: &str, enabled: bool) -> Driven {
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let instances = std::env::temp_dir().join(format!("blank-{name}-{}", std::process::id()));
    std::env::set_var("BLANK_INSTANCES", &instances);
    unluminous_shell::product::install(BLANK);
    let mut harness = builder()
        .with_size(egui::vec2(900.0, 600.0))
        .build_eframe(|cc| BlankWindow::new(&cc.egui_ctx, std::env::temp_dir().join("blank-web")));
    steady(&mut harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().listen(&ctx, enabled);
    Driven { harness, instances, _turn: turn }
}

impl Driven {
    /// One message to the MCP server, with the window drawing frames until it has answered.
    fn ask(&mut self, method: &str, parameters: Value) -> Value {
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": parameters });
        let agent = std::thread::spawn(move || {
            let server = Server::new(&PROGRAM, Shape::Every, Windows::new(&PROGRAM, None));
            server.answer(&message).expect("a request is answered")
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        while !agent.is_finished() {
            assert!(Instant::now() < deadline, "`{method}` was never answered");
            self.harness.step();
            self.photograph_if_asked();
            std::thread::sleep(Duration::from_millis(5));
        }
        let answer = agent.join().expect("the agent");
        assert!(answer.get("error").is_none(), "{answer}");
        answer["result"].clone()
    }

    /// Call a tool. True when it was refused, and everything it said.
    fn call(&mut self, tool: &str, arguments: Value) -> (bool, Value) {
        let result = self.ask("tools/call", json!({ "name": tool, "arguments": arguments }));
        (result["isError"].as_bool().unwrap_or(false), result["content"].clone())
    }

    /// What the operating system's window does with a screenshot command, which a test's window has nobody to do.
    fn photograph_if_asked(&mut self) {
        let asked = self.harness.output().viewport_output.values().any(|viewport| {
            let mut commands = viewport.commands.iter();
            commands.any(|command| matches!(command, egui::ViewportCommand::Screenshot(_)))
        });
        if !asked {
            return;
        }
        let picture = self.harness.render().expect("a graphics card");
        let size = [picture.width() as usize, picture.height() as usize];
        self.harness.input_mut().events.push(egui::Event::Screenshot {
            viewport_id: egui::ViewportId::ROOT,
            user_data: egui::UserData::default(),
            image: egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw()).into(),
        });
    }
}

#[test]
fn an_agent_lists_the_tools_and_calls_every_one() {
    let mut blank = driven("every", true);
    let listed = blank.ask("tools/list", json!({}));
    let names: Vec<&str> = listed["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    let expected = [
        "blank_status",
        "blank_say",
        "blank_theme_use",
        "blank_dialog_open",
        "blank_window_screenshot",
    ];
    assert_eq!(names.len(), COMMANDS.len());
    for tool in expected {
        assert!(names.contains(&tool), "{tool} is not in {names:?}");
    }

    let (refused, said) = blank.call("blank_status", json!({}));
    assert!(!refused && said.to_string().contains("Blank Dark"), "{said}");

    let (refused, said) = blank.call("blank_theme_use", json!({ "name": "Blank Light" }));
    assert!(!refused, "{said}");
    assert!(blank.call("blank_status", json!({})).1.to_string().contains("Blank Light"));

    assert!(!blank.call("blank_say", json!({ "text": "Hello from an agent." })).0);
    assert!(
        blank.harness.query_by_label("Dismiss notice 1").is_some(),
        "the notice is in the window"
    );

    let (refused, said) = blank.call("blank_window_screenshot", json!({}));
    assert!(!refused, "{said}");
    let picture = said.as_array().expect("content").iter().find(|part| part["type"] == "image");
    let picture = picture.expect("the picture itself");
    assert_eq!(picture["mimeType"], "image/png");
    let bytes = picture["data"].as_str().expect("base64").len();
    assert!(bytes > 5_000, "a picture of a whole window, not {bytes} letters");

    assert!(!blank.call("blank_dialog_open", json!({})).0);
    steady(&mut blank.harness);
    assert!(blank.harness.query_by_label("Greet").is_some(), "the dialog is open");
}

#[test]
fn a_call_the_command_cannot_be_given_is_refused_with_what_it_does_take() {
    let mut blank = driven("wrong", true);
    let (refused, said) = blank.call("blank_theme_use", json!({ "name": "Blank Puce" }));
    assert!(refused && said.to_string().contains("no theme called Blank Puce"), "{said}");
}

/// A locked window answers `status` and refuses everything else, before the window is given the command.
#[test]
fn a_locked_window_refuses_every_command_but_status() {
    let mut blank = driven("locked", true);
    let ctx = blank.harness.ctx.clone();
    blank.harness.state_mut().run(Action::Lock, &ctx);
    let calls = [
        ("blank_say", json!({ "text": "Hello." })),
        ("blank_theme_use", json!({ "name": "Blank Light" })),
        ("blank_dialog_open", json!({})),
        ("blank_window_screenshot", json!({})),
    ];
    for (tool, arguments) in calls.clone() {
        let (refused, said) = blank.call(tool, arguments);
        assert!(refused && said.to_string().contains("The window is locked"), "{tool}: {said}");
        assert!(!said.to_string().contains("image/png"), "{tool} showed the window");
    }
    let (refused, said) = blank.call("blank_status", json!({}));
    assert!(!refused && said.to_string().contains("Blank Dark"), "{said}");
    assert!(blank.harness.query_by_label("Dismiss notice 1").is_none(), "nothing was said");
    assert!(blank.harness.query_by_label("Greet").is_none(), "nothing was opened");

    blank.harness.state_mut().run(Action::Lock, &ctx);
    for (tool, arguments) in calls {
        let (refused, said) = blank.call(tool, arguments);
        assert!(!refused, "{tool} after unlocking: {said}");
    }
}

/// A channel nobody enabled is not there: no port, no file, and an agent is told there is no window to drive.
#[test]
fn a_closed_channel_can_not_be_driven_until_the_person_opens_it() {
    let mut blank = driven("closed", false);
    assert!(blank.harness.state().channel.is_none());
    assert!(!blank.instances.exists(), "nothing says there is a window");
    let (refused, said) = blank.call("blank_status", json!({}));
    assert!(refused, "{said}");

    let ctx = blank.harness.ctx.clone();
    blank.harness.state_mut().run(Action::LetAgentsIn, &ctx);
    assert!(!blank.call("blank_status", json!({})).0, "the menu opens it");
    blank.harness.state_mut().run(Action::LetAgentsIn, &ctx);
    assert!(blank.call("blank_status", json!({})).0, "and closes it again");
}
