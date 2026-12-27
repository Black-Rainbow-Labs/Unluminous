//! The protocol: what an MCP client asks, and what it is told.
//!
//! JSON-RPC 2.0 over whichever transport carried it. `mcp::stdio` and `mcp::http` both hand one
//! parsed message to [`Server::answer`] and write back what it returns, so there is one
//! implementation of the protocol and two ways of getting bytes to it.
//!
//! ## It is stateless, and that is a decision rather than a shortcut
//!
//! MCP has moved twice while Unluminous has been written. `2025-06-18` is what every shipping client
//! speaks: an `initialize` handshake, an optional `Mcp-Session-Id`, a negotiated protocol version.
//! `2026-07-28` **deletes** the handshake and the session — every request carries its own version,
//! any request may land on any server, capabilities move to an optional `server/discover`.
//!
//! A server that never *requires* `initialize`, never issues a session id and echoes back whatever
//! version the client named satisfies both at once. So that is what this is: `initialize` is
//! answered because a 2025-06-18 client sends it first and waits, and `tools/list` and `tools/call`
//! are answered identically whether it happened or not. There is no version switch in the code and
//! nothing to migrate when a client moves.
//!
//! ## Every call goes down the control channel
//!
//! A tool call becomes exactly the request `unluminous-cli` would have sent — the same wire name, the
//! same arguments object, the same token from the same instance file, to the same port. Nothing new
//! reaches the window's state, so `UnluminousApp::run_cli` stays the one place a command becomes a
//! change and a command run by an agent is the same command a person types. [`Driver`] is that
//! step, behind a trait, so the protocol can be tested with no Unluminous running.

use serde_json::{json, Map, Value};

use crate::catalogue::Command;
use crate::mcp::tools::{self, Shape};
use crate::protocol::Reply;
use crate::Program;

/// What this server names when a client asks for a version it has never heard of.
///
/// The newest revision it was written against. A client that names its own is answered with that
/// instead, which is what the specification's version negotiation asks for and what stops this
/// number needing to be right for ever.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// The key in a `window screenshot` reply that holds the picture itself, as base64 PNG, when it was not written to
/// a file. A program whose window shows what must not reach the disk answers this way.
pub const PICTURE: &str = "png";

/// Something that can run an Unluminous command and give back what the window said.
///
/// A trait for two reasons. The protocol is worth testing without a window, a socket or an instance
/// file, which a stub driver gives; and the window itself hosts this server, where "find an Unluminous"
/// wants a different preference from the one a spawned server has.
pub trait Driver {
    /// Run one command against whichever Unluminous `instance` names, or the one the driver would
    /// choose. `Err` is for not being able to reach an Unluminous at all, which is a different thing from
    /// an Unluminous refusing the command.
    fn run(
        &self,
        command: &'static Command,
        arguments: Map<String, Value>,
        instance: Option<&str>,
    ) -> Result<Reply, Failure>;

    /// Read a file the window has just written, which is how a screenshot becomes a picture the
    /// agent can see. On the driver because a server for an Unluminous somewhere else could not.
    fn read_file(&self, _path: &std::path::Path) -> Option<Vec<u8>> {
        None
    }
}

/// Why no Unluminous could be reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

/// The server. It holds no session and no conversation, only what shape its tools are.
pub struct Server<D: Driver> {
    program: &'static Program,
    shape: Shape,
    /// Which areas this server offers. Empty means all of them, which is what every configuration
    /// written before `task-1804` §4.2 keeps meaning. See `tools::Areas`.
    areas: tools::Areas,
    driver: D,
}

impl<D: Driver> Server<D> {
    /// A server offering every area.
    /// @param program - whose commands these are
    /// @param shape - one tool an area, or one a command
    /// @param driver - what runs a call
    pub fn new(program: &'static Program, shape: Shape, driver: D) -> Self {
        Self { program, shape, areas: tools::Areas::all(), driver }
    }

    /// The same, equipped with some of the areas rather than all of them.
    pub fn equipped(
        program: &'static Program,
        shape: Shape,
        areas: tools::Areas,
        driver: D,
    ) -> Self {
        Self { program, shape, areas, driver }
    }

    /// Whose server this is.
    pub fn program(&self) -> &'static Program {
        self.program
    }

    /// What runs a call.
    pub fn driver(&self) -> &D {
        &self.driver
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// What this server offers.
    pub fn areas(&self) -> &tools::Areas {
        &self.areas
    }

    /// Answer one JSON-RPC message.
    ///
    /// `None` for a notification, which by definition has no answer — the transports turn that into
    /// silence on a pipe and `202 Accepted` over HTTP.
    pub fn answer(&self, message: &Value) -> Option<Value> {
        let method = message.get("method").and_then(Value::as_str).unwrap_or_default();
        let id = message.get("id").cloned();
        // A message with no id is a notification or a response to something this server never
        // asked. Either way there is nothing to send back, and sending an error to a notification
        // is the one thing JSON-RPC says not to do.
        let id = id.filter(|id| !id.is_null())?;
        let parameters = message.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "initialize" => Some(result(&id, self.initialize(&parameters))),
            "ping" => Some(result(&id, json!({}))),
            "tools/list" => Some(result(
                &id,
                json!({ "tools": tools::as_json_in(self.program, self.shape, &self.areas) }),
            )),
            "tools/call" => Some(self.call(&id, &parameters)),
            "resources/list" => Some(result(&id, json!({ "resources": self.resources() }))),
            "resources/templates/list" => Some(result(&id, json!({ "resourceTemplates": [] }))),
            "resources/read" => Some(self.read(&id, &parameters)),
            "prompts/list" => Some(result(&id, json!({ "prompts": [] }))),
            "completion/complete" => {
                Some(result(&id, json!({ "completion": { "values": [], "hasMore": false } })))
            }
            other => Some(error(
                &id,
                -32601,
                format!("{}'s MCP server has no `{other}` method.", self.program.name),
            )),
        }
    }

    /// What a client is told when it introduces itself.
    ///
    /// The version it named is echoed back when it looks like a version at all, rather than being
    /// argued with. A client that speaks a revision newer than this one is not a client this server
    /// has to refuse: the methods it will go on to call are the same three.
    fn initialize(&self, parameters: &Value) -> Value {
        let asked = parameters.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
        let version = if looks_like_a_version(asked) { asked } else { PROTOCOL_VERSION };
        json!({
            "protocolVersion": version,
            "capabilities": {
                // Nothing here changes while the server runs — the catalogue is compiled in — so
                // there is deliberately no `listChanged`.
                "tools": {},
                "resources": {},
            },
            "serverInfo": {
                "name": self.program.id,
                "title": self.program.name,
                "version": self.program.version,
            },
            "instructions": self.program.instructions,
        })
    }

    /// Run a tool.
    fn call(&self, id: &Value, parameters: &Value) -> Value {
        let Some(name) = parameters.get("name").and_then(Value::as_str) else {
            return error(id, -32602, "A tool call needs a `name`.");
        };
        let given = match parameters.get("arguments") {
            Some(Value::Object(map)) => map.clone(),
            None | Some(Value::Null) => Map::new(),
            Some(_) => return error(id, -32602, "`arguments` has to be an object."),
        };
        // A tool that does not exist is a protocol error, because the client asked for something
        // that was never in `tools/list`. Everything after this point is the tool running and
        // failing, which is `isError` instead — the distinction the specification draws, and the
        // one that lets an agent try something else rather than the connection being torn down.
        let call = match tools::resolve_in(self.program, self.shape, &self.areas, name, &given) {
            Ok(call) => call,
            Err(problem) => return error(id, -32602, problem.0),
        };
        let ignored = call.ignored.clone();
        let read_as = call.read_as.clone();
        match self.driver.run(call.command, call.arguments, call.instance.as_deref()) {
            Ok(reply) => result(id, self.tool_result(call.command, &reply, &ignored, &read_as)),
            Err(problem) => result(id, refused(format!("{}: {}", problem.code, problem.message))),
        }
    }

    /// Turn what the window said into what an agent reads.
    fn tool_result(
        &self,
        command: &'static Command,
        reply: &Reply,
        ignored: &[String],
        read_as: &[String],
    ) -> Value {
        // A key read under another name is said on every answer, worked or refused, so the next call
        // can be written the way the command takes it (`tools::stand_in`, `tools::shift_positionals`).
        let read_as = match read_as.is_empty() {
            true => String::new(),
            false => format!(
                "

Read the call as the command takes it: {}.",
                read_as.join("; ")
            ),
        };
        if let Some(failure) = &reply.error {
            // A refusal names the keys that were taken out too, with the command's own usage line
            // (`task-2139`). Claude Haiku gave `search outline` its file as `target`, which is
            // `fragment`'s name for it; the key was taken out as another verb's, and the agent read
            // only "needs a file", with nothing to say the file it had given was never seen.
            let mut said = format!("{}: {}", failure.code, failure.message);
            if !ignored.is_empty() {
                said.push_str(&format!(
                    "\n\nIgnored {}: not a key of `{}`. It takes: {}",
                    ignored.join(", "),
                    command.typed(),
                    self.program.usage(command),
                ));
            }
            said.push_str(&read_as);
            // **A refusal ends with a call that would work** (`task-2314`). The agent study found
            // the model reading "Say which tab" and sending the same wrong key again; a whole example
            // call, in the shape this tool takes, is the one thing that says how to write the next one.
            if self.shape == super::Shape::Grouped {
                if let Some(example) = tools::example_call(self.program, command) {
                    said.push_str(&format!(
                        "

A call to `{}` looks like: {example}",
                        command.typed()
                    ));
                }
            }
            return refused(said);
        }
        // The picture's own bytes are sent once, as the picture.
        let picture = self.picture_from(command, reply);
        let mut said_reply = reply.clone();
        if let Some(result) = said_reply.result.as_object_mut() {
            result.remove(PICTURE);
        }
        let reply = &said_reply;
        let mut said = spoken(reply);
        said.push_str(&read_as);
        // **Named rather than dropped in silence.** `tools::sibling_keys` takes out the keys the
        // grouped schema offered that belong to another verb of the area, so a call that would have
        // been refused runs -- but a caller that meant them has to find out, or this becomes the
        // fault `task-1794` was filed about wearing a different hat. `task-1804` §4.2.
        if !ignored.is_empty() {
            // `\n\n` rather than `\\n\\n`, and one backslash at the end of the line rather than two
            // (`task-1984` L5). Written with the escapes doubled, an agent read a literal `\n\n` and
            // then a stray backslash followed by seventeen spaces, in the one sentence that exists to
            // tell it something went slightly wrong.
            said.push_str(&format!(
                "\n\nIgnored {}: {} of `{}`, not of `{}`. The tool's schema lists every command's \
                 keys together, which is why they were offered.",
                ignored.join(", "),
                if ignored.len() == 1 { "it is a key" } else { "they are keys" },
                command.area,
                command.typed(),
            ));
        }
        let mut content = vec![json!({ "type": "text", "text": said })];
        if let Some(picture) = picture {
            content.push(picture);
        }
        let mut answer = json!({ "content": content, "isError": false });
        // **A search's structured result goes out only when the call asks for it** (`task-2139`).
        // Claude Code shows the model `structuredContent` rather than the text when both are sent,
        // so an agent searching the code read every answer twice, the hits as JSON and again as the
        // text: measured, one `find` was 13,149 characters of JSON. The text is what the search
        // area shapes to a token budget; a program asks for the rest with `structured`.
        let wanted = !self.program.catalogue.text_only.contains(&command.area)
            || reply.result.get("structured").and_then(Value::as_bool).unwrap_or(false);
        // **Only an object is sent as `structuredContent`** (`task-2314`). The specification says it
        // is a JSON object, and opencode's client checks: `plugins run database sources` answers a
        // list, and the call failed with "expected record, received array" after the command had run.
        if reply.result.is_object() && wanted {
            answer["structuredContent"] = reply.result.clone();
        }
        answer
    }

    /// The picture a screenshot just wrote, so the agent can look at it rather than be told where
    /// it went.
    ///
    /// One command is special-cased and it is the only one. A screenshot an agent cannot see is
    /// most of a screenshot's value thrown away, and it is a rule about a reply rather than a tool
    /// of its own, so it holds in both shapes and there is no extra tool duplicating
    /// `window screenshot`.
    fn picture_from(&self, command: &'static Command, reply: &Reply) -> Option<Value> {
        if command.wire() != "window.screenshot" {
            return None;
        }
        let data = match reply.result.get(PICTURE).and_then(Value::as_str) {
            Some(encoded) => encoded.to_owned(),
            None => {
                let path = reply.result.get("path").and_then(Value::as_str)?;
                crate::mcp::base64::encode(&self.driver.read_file(std::path::Path::new(path))?)
            }
        };
        Some(json!({
            "type": "image",
            "data": data,
            "mimeType": "image/png",
        }))
    }

    /// The written reference as a resource, for an agent that would rather read than call. Empty for a program
    /// that has none.
    fn resources(&self) -> Vec<Value> {
        let described = self.program.document.map(|document| {
            json!({
                "uri": document.uri,
                "name": document.name,
                "title": document.title,
                "description": document.description,
                "mimeType": "text/markdown",
            })
        });
        described.into_iter().collect()
    }

    fn read(&self, id: &Value, parameters: &Value) -> Value {
        let Some(asked) = parameters.get("uri").and_then(Value::as_str) else {
            return error(id, -32602, "A read needs a `uri`.");
        };
        match self.program.document.filter(|document| document.uri == asked) {
            Some(document) => result(
                id,
                json!({
                    "contents": [{
                        "uri": document.uri,
                        "mimeType": "text/markdown",
                        "text": document.text,
                    }],
                }),
            ),
            None => {
                error(id, -32602, format!("{} has no resource at `{asked}`.", self.program.name))
            }
        }
    }
}

/// What a reply reads as.
///
/// The sentence the window wrote, then the two keys that already have a meaning: `text` for content
/// that is text all through, `lines` for a listing. Anything else is the result laid out. The rule
/// is the client's own, so what an agent sees and what `unluminous-cli` prints are the same thing.
fn spoken(reply: &Reply) -> String {
    let mut out = String::from(&reply.message);
    if let Some(text) = reply.result.get("text").and_then(Value::as_str) {
        push_block(&mut out, text);
    } else if let Some(lines) = reply.result.get("lines").and_then(Value::as_array) {
        let listed: Vec<String> = lines
            .iter()
            .map(|line| match line.as_str() {
                Some(line) => line.to_owned(),
                None => line.to_string(),
            })
            .collect();
        push_block(&mut out, &listed.join("\n"));
    } else if !reply.result.is_null() {
        let laid_out = serde_json::to_string_pretty(&reply.result)
            .unwrap_or_else(|_| reply.result.to_string());
        push_block(&mut out, &laid_out);
    }
    if out.is_empty() {
        out.push_str("Done.");
    }
    out
}

fn push_block(out: &mut String, block: &str) {
    if block.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block);
}

/// A tool that ran and would not do it. Not a JSON-RPC error: see [`Server::call`].
fn refused(message: String) -> Value {
    json!({ "content": [{ "type": "text", "text": message }], "isError": true })
}

fn result(id: &Value, value: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": value })
}

fn error(id: &Value, code: i32, message: impl Into<String>) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })
}

/// True of `2025-06-18`, `2026-07-28`, and of the one after those that has not been written yet.
///
/// Deliberately shaped rather than a list. A server that refused every version it had not been told
/// about would be a server that stopped working the day the specification moved, which is the
/// failure this whole module is arranged to avoid.
pub fn looks_like_a_version(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes.iter().enumerate().all(|(at, byte)| at == 4 || at == 7 || byte.is_ascii_digit())
}
