//! A model that is a script: an HTTP server on this machine that speaks the chat completions wire.
//!
//! Asked for a theme, it calls the one tool it is offered, and once it has been handed the tool's answer it says what
//! happened. Anything else it says back. So the example can hold a whole conversation with nothing installed, no key and
//! no network.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

/// The server, and every request it has been sent.
#[derive(Clone)]
pub struct ScriptedModel {
    pub url: String,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl ScriptedModel {
    /// Start one on a port of its own. It lasts as long as the program.
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/chat/completions", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let heard = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = answer(stream, &heard);
            }
        });
        Ok(Self { url, requests })
    }

    /// Every request body it has been sent, oldest first.
    #[allow(dead_code)]
    pub fn requests(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }
}

/// Read one request, remember it, and stream the script's answer.
fn answer(stream: TcpStream, heard: &Mutex<Vec<Value>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let request: Value = serde_json::from_slice(&body).unwrap_or_default();
    let chunks = script(&request);
    heard.lock().unwrap().push(request);
    let mut out = reader.into_inner();
    out.write_all(
        b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
    )?;
    for chunk in chunks {
        write!(out, "data: {chunk}\n\n")?;
        out.flush()?;
    }
    write!(out, "data: [DONE]\n\n")
}

/// What the script says to a request, as the pieces it streams.
fn script(request: &Value) -> Vec<Value> {
    let messages = request["messages"].as_array().cloned().unwrap_or_default();
    let last = messages.last().cloned().unwrap_or_default();
    if last["role"] == "tool" {
        let said = last["content"].as_str().unwrap_or_default();
        return words(&format!("Done. The window answered: {said}"));
    }
    let asked = words_of(&last["content"]).to_lowercase();
    let theme = ["dark", "light", "glass"].into_iter().find(|name| asked.contains(name));
    match (theme, request["tools"].as_array().is_some_and(|tools| !tools.is_empty())) {
        (Some(theme), true) => vec![
            json!({ "choices": [{ "delta": { "tool_calls": [{
                "index": 0, "id": "call-1", "type": "function",
                "function": { "name": "set_theme", "arguments": "" }
            }] } }] }),
            json!({ "choices": [{ "delta": { "tool_calls": [{
                "index": 0, "function": { "arguments": json!({ "name": theme }).to_string() }
            }] } }] }),
            json!({ "choices": [{ "delta": {}, "finish_reason": "tool_calls" }] }),
        ],
        _ => words(&format!("You said: {}", words_of(&last["content"]))),
    }
}

/// The words of a message, which are a string, or a list of parts when a picture is among them.
fn words_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            parts.iter().filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join(" ")
        }
        _ => String::new(),
    }
}

/// `text` a word at a time, and the end of the answer.
fn words(text: &str) -> Vec<Value> {
    let mut chunks: Vec<Value> = text
        .split_inclusive(' ')
        .map(|word| json!({ "choices": [{ "delta": { "content": word } }] }))
        .collect();
    chunks.push(json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] }));
    chunks
}
