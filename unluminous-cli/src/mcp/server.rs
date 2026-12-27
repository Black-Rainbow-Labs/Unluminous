//! What Unluminous's MCP server says about itself. The protocol is `unluminous_control::mcp::server`.

pub use unluminous_control::mcp::server::{
    looks_like_a_version, Driver, Failure, Server, PROTOCOL_VERSION,
};
use unluminous_control::Document;

/// The name a client shows for this server.
pub const SERVER_NAME: &str = "unluminous";

/// The whole of `docs/commands.md`, as a resource.
///
/// Embedded rather than read from disk: the installed `unluminous-cli` is one file and the documentation
/// is not beside it. It cannot go stale, because `documentation.rs` fails while this file disagrees
/// with the catalogue.
const COMMANDS_DOCUMENTATION: &str = include_str!("../../docs/commands.md");

const COMMANDS_URI: &str = "unluminous://commands.md";

/// The one resource: the whole written reference, for an agent that would rather read than call.
pub const DOCUMENT: Document = Document {
    uri: COMMANDS_URI,
    name: "commands.md",
    title: "Unluminous's command reference",
    description: "Every command Unluminous has, with its arguments, its flags and its examples. The same document a person reads.",
    text: COMMANDS_DOCUMENTATION,
};

/// What the client is told about the server before anything is called.
///
/// **Tools are named here by their area, never by their name** (`task-2314`). A client puts its own
/// prefix on a server's tools (`unluminous_unluminous_search` in OpenCode, `mcp__unluminous__unluminous_search`
/// in Claude Code), and the local model copied the bare `unluminous_search` it read here into a call
/// written as text, which no client runs: five cases in one round of the eval ended that way, against
/// none to two before the names were written in.
pub const INSTRUCTIONS: &str = "\
Unluminous is a text editor. These tools drive a window that is already open on this machine: they open \
files in tabs, read and change the text, run commands in its terminals, search the project, drive \
its dialogs, change its settings, work its Git menu, and take a screenshot of the real window.\n\n\
Three things worth knowing. A relative path is resolved against the project folder, never against \
your working directory. A project is a window, so several Unluminous windows may be running and `instance` says \
which one you mean. And `window screenshot` gives you the picture itself, which is how to see what \
a command actually did.\n\n\
Do the project work through these tools rather than your own file tools, because the person is looking \
at this window and a file read or written behind it misses what is typed and unsaved. The search \
tool's `find`, `def`, `refs` and `files` replace grep and glob. The editor tool's `text` with `path` \
reads a file, and its `insert`, `replace` and `set-text` with `path`, then the tab tool's `save`, \
change one. The explorer tool's `files`, `tree`, `new-file` and `move` replace ls, touch and mv, and \
the git tool's `status` and `diff` replace git in a shell.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::Command;
    use crate::mcp::tools::Shape;
    use crate::protocol::Reply;
    use crate::PROGRAM;
    use serde_json::{json, Map, Value};
    use std::cell::RefCell;

    /// One call the stub was asked to make: the command's wire name, its arguments, and the
    /// instance it was aimed at.
    type AskedCall = (String, Map<String, Value>, Option<String>);

    /// A driver that records what it was asked and answers with whatever it was told to.
    struct Stub {
        answer: Reply,
        asked: RefCell<Vec<AskedCall>>,
        file: Option<Vec<u8>>,
    }

    impl Stub {
        fn answering(reply: Reply) -> Self {
            Self { answer: reply, asked: RefCell::new(Vec::new()), file: None }
        }
    }

    impl Driver for Stub {
        fn run(
            &self,
            command: &'static Command,
            arguments: Map<String, Value>,
            instance: Option<&str>,
        ) -> Result<Reply, Failure> {
            self.asked.borrow_mut().push((command.wire(), arguments, instance.map(str::to_owned)));
            Ok(self.answer.clone())
        }

        fn read_file(&self, _path: &std::path::Path) -> Option<Vec<u8>> {
            self.file.clone()
        }
    }

    fn ask(server: &Server<Stub>, method: &str, parameters: Value) -> Value {
        server
            .answer(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": parameters }))
            .expect("a request is answered")
    }

    fn a_server() -> Server<Stub> {
        Server::new(
            &PROGRAM,
            Shape::Grouped,
            Stub::answering(Reply::done(
                "tab.open",
                "Opened README.md in tab 1",
                json!({ "tab": 1 }),
            )),
        )
    }

    #[test]
    fn tools_are_listed_and_called_with_no_initialize_first() {
        // The 2026-07-28 shape: no handshake, no session, every request stands on its own.
        let server = a_server();
        let listed = ask(&server, "tools/list", Value::Null);
        let tools = listed["result"]["tools"].as_array().expect("tools");
        // One tool an area, and one for the commands that have no area. Asserted as the names that
        // must be there rather than as how many there are: `task-1699` added tools of its own for
        // going to a definition and finding references, so a count would have had to be edited by
        // whoever added them, and a count is not what this test is about — that no area is missing is.
        let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
        for area in crate::catalogue::areas() {
            let expected = crate::mcp::tools::tool_name(area, "");
            assert!(names.contains(&expected.as_str()), "no tool for {area}: {names:?}");
        }
        assert!(names.contains(&"unluminous"), "no tool for the commands with no area: {names:?}");
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "two tools cannot share a name: {names:?}");
        let called = ask(
            &server,
            "tools/call",
            json!({ "name": "unluminous_tab", "arguments": { "command": "open", "arguments": { "path": "README.md" } } }),
        );
        assert_eq!(called["result"]["isError"], json!(false));
        let (command, arguments, instance) = server.driver().asked.borrow()[0].clone();
        assert_eq!(command, "tab.open");
        assert_eq!(arguments["path"], json!("README.md"));
        assert_eq!(instance, None);
    }

    #[test]
    fn initialize_answers_with_the_version_the_client_named() {
        let server = a_server();
        for named in ["2025-06-18", "2026-07-28", "2024-11-05"] {
            let back = ask(&server, "initialize", json!({ "protocolVersion": named }));
            assert_eq!(back["result"]["protocolVersion"], json!(named), "asked for {named}");
        }
        // Something that is not a version at all falls back to ours rather than being echoed.
        let back = ask(&server, "initialize", json!({ "protocolVersion": "banana" }));
        assert_eq!(back["result"]["protocolVersion"], json!(PROTOCOL_VERSION));
        assert_eq!(back["result"]["serverInfo"]["name"], json!(SERVER_NAME));
    }

    #[test]
    fn a_notification_is_answered_with_silence() {
        let server = a_server();
        assert!(server
            .answer(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .is_none());
        assert!(server
            .answer(&json!({ "jsonrpc": "2.0", "id": null, "method": "notifications/cancelled" }))
            .is_none());
    }

    #[test]
    fn a_refusal_from_the_window_is_a_tool_error_and_not_a_protocol_error() {
        // The distinction matters: a JSON-RPC error is the client's mistake and stops the
        // conversation, and "there is no file called that" is neither.
        let server = Server::new(
            &PROGRAM,
            Shape::Grouped,
            Stub::answering(crate::protocol::Reply::failed(
                "tab.open",
                crate::protocol::code::NOT_FOUND,
                "There is no file at C:\\nope.md",
            )),
        );
        let back = ask(
            &server,
            "tools/call",
            json!({ "name": "unluminous_tab", "arguments": { "command": "open", "arguments": { "path": "nope.md" } } }),
        );
        assert!(back.get("error").is_none(), "it should not be a protocol error: {back}");
        assert_eq!(back["result"]["isError"], json!(true));
        let text = back["result"]["content"][0]["text"].as_str().expect("text");
        assert!(text.contains("not-found"), "{text}");
        assert!(text.contains("nope.md"), "{text}");
    }

    #[test]
    fn a_tool_that_does_not_exist_is_a_protocol_error() {
        let server = a_server();
        let back = ask(&server, "tools/call", json!({ "name": "unluminous_nonsense" }));
        assert_eq!(back["error"]["code"], json!(-32602));
    }

    #[test]
    fn an_unknown_method_is_method_not_found_rather_than_a_broken_connection() {
        let server = a_server();
        let back = ask(&server, "server/discover", Value::Null);
        assert_eq!(back["error"]["code"], json!(-32601));
    }

    #[test]
    fn a_listing_and_a_document_are_read_the_way_the_client_prints_them() {
        let server = Server::new(
            &PROGRAM,
            Shape::Grouped,
            Stub::answering(Reply::done(
                "tab.list",
                "3 tabs",
                json!({ "lines": ["0  README.md", "1  CLAUDE.md"] }),
            )),
        );
        let back = ask(
            &server,
            "tools/call",
            json!({ "name": "unluminous_tab", "arguments": { "command": "list" } }),
        );
        let text = back["result"]["content"][0]["text"].as_str().expect("text");
        assert!(text.starts_with("3 tabs"), "{text}");
        assert!(text.contains("1  CLAUDE.md"), "{text}");
        assert_eq!(back["result"]["structuredContent"]["lines"][0], json!("0  README.md"));
    }

    /// **A list answer has no `structuredContent`** (`task-2314`): the field is an object, and
    /// opencode refused the whole call over `plugins run database sources`.
    #[test]
    fn an_answer_that_is_not_an_object_is_sent_as_text_alone() {
        let server = Server::new(
            &PROGRAM,
            Shape::Grouped,
            Stub::answering(Reply::done("tab.list", "2 tabs", json!(["README.md", "CLAUDE.md"]))),
        );
        let back = ask(
            &server,
            "tools/call",
            json!({ "name": "unluminous_tab", "arguments": { "command": "list" } }),
        );
        assert_eq!(back["result"]["isError"], json!(false));
        assert!(back["result"].get("structuredContent").is_none(), "{back}");
    }

    #[test]
    fn a_screenshot_comes_back_as_a_picture_and_nothing_else_does() {
        let mut stub = Stub::answering(Reply::done(
            "window.screenshot",
            "Wrote after.png",
            json!({ "path": "C:\\after.png" }),
        ));
        stub.file = Some(vec![0x89, b'P', b'N', b'G']);
        let server = Server::new(&PROGRAM, Shape::Grouped, stub);
        let back = ask(
            &server,
            "tools/call",
            json!({ "name": "unluminous_window", "arguments": { "command": "screenshot", "arguments": { "file": "after.png" } } }),
        );
        let content = back["result"]["content"].as_array().expect("content");
        assert_eq!(content.len(), 2, "the sentence and the picture");
        assert_eq!(content[1]["type"], json!("image"));
        assert_eq!(content[1]["mimeType"], json!("image/png"));
        assert_eq!(
            content[1]["data"],
            json!(unluminous_control::mcp::base64::encode(&[0x89, b'P', b'N', b'G']))
        );
    }

    #[test]
    fn the_written_reference_is_offered_as_a_resource_and_can_be_read() {
        let server = a_server();
        let listed = ask(&server, "resources/list", Value::Null);
        assert_eq!(listed["result"]["resources"][0]["uri"], json!(COMMANDS_URI));
        let read = ask(&server, "resources/read", json!({ "uri": COMMANDS_URI }));
        let text = read["result"]["contents"][0]["text"].as_str().expect("text");
        assert!(text.contains("unluminous-cli commands"), "it should be the real document");
        assert!(text.contains("### tab open"), "it should be the real document");
    }

    #[test]
    fn a_version_is_recognised_by_its_shape_so_the_next_one_still_works() {
        assert!(looks_like_a_version("2025-06-18"));
        assert!(looks_like_a_version("2026-07-28"));
        assert!(looks_like_a_version("2099-01-01"));
        assert!(!looks_like_a_version("2025-6-18"));
        assert!(!looks_like_a_version(""));
        assert!(!looks_like_a_version("latest"));
    }
}
