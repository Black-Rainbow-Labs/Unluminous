//! The Agent-Chat pane with this application behind it: its own commands as the model's tools, its rule for Claude
//! Code, and the endpoints' file. What the pane does on its own is tested in `unluminous-chat-pane`.

use super::*;
use crate::services::plugin_ui::Context;
use unluminous_chat::model::{Message, Role};
use unluminous_chat::Provider;

fn a_folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("unluminous-chat-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// A pane open on a folder of its own, talking to an address, so the tools are this window's to run.
fn opened(name: &str) -> AgentChat {
    let mut chat = a_chat();
    let context = Context { folder: Some(a_folder(name)), ..Context::default() };
    UiProvider::open(&mut chat, &context).expect("opened");
    let mut address = Provider::defaults()[2].clone();
    // A port nothing listens on: a test never reaches the shared model server.
    address.url = "http://127.0.0.1:1/v1/chat/completions".to_owned();
    chat.configuration_mut().chosen = address.name.clone();
    chat.configuration_mut().providers = vec![address];
    chat
}

/// The model asks for the tool `name` with `arguments`, and the pane is given a frame.
fn the_model_calls(chat: &mut AgentChat, name: &str, arguments: &str) -> Vec<Request> {
    let session = chat.session_mut();
    session.ask(Message::said(0, Role::User, "what does git say?"));
    session.reply(unluminous_chat::Reply::ToolCall {
        id: "t1".to_owned(),
        name: name.to_owned(),
        arguments: arguments.to_owned(),
    });
    session.reply(unluminous_chat::Reply::Finished { reason: "tool_use".to_owned() });
    UiProvider::catch_up(chat);
    UiProvider::asking(chat)
}

/// What the tool's answer in the conversation says, and whether it failed.
fn the_tool_said(chat: &AgentChat) -> (String, bool) {
    let message = chat.chat().messages.iter().find(|one| one.role == Role::Tool).expect("a result");
    (message.tools[0].answer.clone().expect("an answer"), message.tools[0].failed)
}

#[test]
fn a_tool_call_is_one_of_the_windows_own_commands_and_its_answer_goes_back_up() {
    let mut chat = opened("tools");
    let asked = the_model_calls(&mut chat, "unluminous_git", "{\"command\":\"status\"}");
    let [Request::RunCommand { id, command, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!(command, "git.status");
    UiProvider::answered(&mut chat, id, Ok(serde_json::json!({ "branch": "main" })));
    let (said, failed) = the_tool_said(&chat);
    assert!(said.contains("main") && !failed, "{said}");
}

#[test]
fn a_command_that_runs_a_program_is_refused_until_the_second_switch_is_on() {
    let mut chat = opened("shell");
    let call = "{\"command\":\"send\",\"arguments\":{\"text\":\"dir\"}}";
    let asked = the_model_calls(&mut chat, "unluminous_terminal", call);
    assert!(asked.iter().all(|one| !matches!(one, Request::RunCommand { .. })), "{asked:?}");
    let (said, failed) = the_tool_said(&chat);
    assert!(failed && said.contains("runs a program"), "{said}");
}

#[test]
fn a_model_is_told_it_is_in_unluminous_and_what_its_tools_do() {
    let prompt = opened("prompt").system_prompt();
    assert!(prompt.contains("inside Unluminous, a code editor"), "{prompt}");
    assert!(prompt.contains("Unluminous's own commands"), "{prompt}");
}

#[test]
fn the_endpoints_file_never_holds_a_key() {
    let folder = a_folder("endpoints");
    // `task-2247`: an endpoint, and where its key is, are `ai-endpoints.conf`'s, and what that file writes
    // down for a row that sends is the name of the variable its key is in.
    let mut endpoints = Provider::defaults();
    endpoints[0].wire = unluminous_chat::Wire::Anthropic;
    endpoints[0].url = "https://example.test/v1/messages".to_owned();
    endpoints[0].key_env = "ANTHROPIC_API_KEY".to_owned();
    endpoints[0].max_tokens = 2048;
    crate::services::ai_endpoints::write(&folder, &endpoints).expect("the endpoints are written");
    let (read, _) = crate::services::ai_endpoints::load(&folder);
    assert_eq!(read, endpoints);
    let written = std::fs::read_to_string(folder.join(crate::services::ai_endpoints::FILE))
        .expect("the endpoints file");
    assert!(written.contains("ANTHROPIC_API_KEY"), "{written}");
    assert!(!written.contains("sk-"), "a key reached the disk: {written}");
}

#[test]
fn every_command_it_lists_is_a_command_it_answers() {
    // The rule `every_registered_provider_can_be_built` keeps for the registry, kept for the
    // commands: one listed with no arm would be a command `plugins show` offers and `plugins run`
    // refuses.
    let mut chat = opened("commands");
    for (name, help) in UiProvider::commands(&chat) {
        assert!(!help.is_empty(), "{name} says nothing");
        let answered = UiProvider::command(&mut chat, name, &[]);
        // Some of them need an argument, and refusing for want of one is still answering.
        if let Err(problem) = answered {
            assert!(
                !problem.contains("there is no `"),
                "{name} is listed and not answered: {problem}"
            );
        }
    }
    assert!(UiProvider::command(&mut chat, "levitate", &[]).is_err());
}

/// `task-3153`: `allow-unluminous` writes the rule into the chat folder's local Claude Code settings, and the offer
/// is not made again once the folder holds it.
#[test]
fn allow_unluminous_writes_the_rule_and_the_offer_goes() {
    let folder = std::env::temp_dir().join(format!("unluminous-allow-chat-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let chat = a_chat();
    assert!(chat.allow_offer(Some(&folder)).is_some());
    let answer = chat.allow_the_tools_in(&folder).expect("written");
    assert_eq!(answer.value["changed"], true);
    assert!(crate::services::claude_allow::is_allowed(&folder));
    assert!(chat.allow_offer(Some(&folder)).is_none());
    assert_eq!(chat.allow_the_tools_in(&folder).expect("read").value["changed"], false);
    let _ = std::fs::remove_dir_all(&folder);
}
