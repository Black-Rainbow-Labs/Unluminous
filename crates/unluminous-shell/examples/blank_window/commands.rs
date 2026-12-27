//! Driving the example from outside it: five commands, the channel they arrive down, and what each does.
//!
//! The list is all there is to write. `unluminous_control` makes the command line, the MCP tools and the refusals from
//! it, and `tests/blank_window_commands.rs` calls every one of them as an agent would.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use unluminous_control::catalogue::{argument, rest, Catalogue, Command, NO_ARGUMENTS, NO_FLAGS};
use unluminous_control::control::{Options, Pending, Server};
use unluminous_control::protocol::{code, Failure, Reply, Request};
use unluminous_control::screenshot::{self, Shot};
use unluminous_control::{dispatch, Channel, Program};
use unluminous_shell::egui;
use unluminous_shell::services::disk;

use super::{Action, BlankWindow, BLANK};

const fn command(area: &'static str, verb: &'static str, summary: &'static str) -> Command {
    let (arguments, flags) = (NO_ARGUMENTS, NO_FLAGS);
    Command { area, verb, summary, arguments, flags, examples: &[], local: false }
}

/// Everything this application can be asked to do.
pub static COMMANDS: &[Command] = &[
    command("", "status", "Which theme is in use, and whether the window is locked."),
    Command {
        arguments: &[rest("text", true, "What the notice says.")],
        ..command("", "say", "Show a notice in the window.")
    },
    Command {
        arguments: &[argument("name", true, "The theme's name, such as `Blank Light`.")],
        ..command("theme", "use", "Change the window's theme.")
    },
    command("dialog", "open", "Open the dialog."),
    Command {
        arguments: &[argument(
            "file",
            false,
            "Where to write it. Without one the reply is the picture.",
        )],
        ..command("window", "screenshot", "Take a picture of the window.")
    },
];

pub static CATALOGUE: Catalogue = Catalogue::new(COMMANDS);

/// The application, as `unluminous_control` is told about it. Nothing can drive it until it says so.
pub static PROGRAM: Program = Program {
    channel: Channel::ClosedUnlessEnabled,
    channel_closed: "Blank was started without --agent-control, so nothing can drive it.",
    ..Program::new(
        BLANK.name,
        BLANK.id,
        BLANK.env_prefix,
        BLANK.version,
        || disk::settings_folder(&BLANK).join("instances"),
        &CATALOGUE,
    )
};

impl BlankWindow {
    /// Open the channel, or close it. While it is closed there is no port and no file saying where one is.
    /// @param enabled - whether an agent may drive this window
    pub fn listen(&mut self, ctx: &egui::Context, enabled: bool) {
        let (locked, wake) = (self.locked.clone(), ctx.clone());
        self.waiting.clear();
        self.channel = None;
        self.channel = Server::open(Options {
            enabled,
            refuse: Some(Rc::new(move |request: &Request| {
                (locked.get() && request.command != "status").then(|| Failure {
                    code: "locked".to_owned(),
                    message: "The window is locked. Unlock it first.".to_owned(),
                })
            })),
            ..Options::new(
                &PROGRAM,
                std::env::current_dir().unwrap_or_default(),
                Arc::new(move || wake.request_repaint()),
            )
        });
    }

    /// Answer what has arrived. Called at the top of a frame, so what a command changed is in that frame.
    pub(super) fn answer_the_channel(&mut self, ctx: &egui::Context) {
        self.answer_the_pictures(ctx);
        let arrived = self.channel.as_ref().map(Server::take).unwrap_or_default();
        for pending in arrived {
            // Its caller was told it did not happen, so it must not happen now.
            if pending.was_abandoned() {
                continue;
            }
            if pending.command() == "window.screenshot" {
                let file = pending.request.text("file").map(PathBuf::from);
                self.waiting.push((pending, Shot::new(file, screenshot::WAIT)));
                continue;
            }
            let reply = self.answer(&pending.request, ctx);
            pending.answer(reply);
        }
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }
    }

    /// Do one command. `window screenshot` is not here, because a picture is some frames away.
    fn answer(&mut self, request: &Request, ctx: &egui::Context) -> Reply {
        if let Some(refusal) = dispatch::check(&CATALOGUE, request) {
            return refusal;
        }
        let done = |message: String| Reply::done(&request.command, message, json!({}));
        match request.command.as_str() {
            "status" => {
                let theme = &self.themes[self.chosen].name;
                let facts = json!({ "theme": theme, "locked": self.locked.get() });
                Reply::done(&request.command, format!("The theme is {theme}."), facts)
            }
            "say" => {
                let text = request.text("text").unwrap_or_default().to_owned();
                self.toasts.say(text.clone(), super::Kind::Done);
                done(format!("Said {text}"))
            }
            "theme.use" => {
                let name = request.text("name").unwrap_or_default();
                match self.themes.iter().position(|theme| theme.name == name) {
                    Some(index) => {
                        self.run(Action::Choose(index), ctx);
                        done(format!("The theme is {name}."))
                    }
                    None => {
                        let said = format!("There is no theme called {name}.");
                        Reply::failed(&request.command, code::USAGE, said)
                    }
                }
            }
            "dialog.open" => {
                self.run(Action::OpenTheDialog, ctx);
                done("The dialog is open.".to_owned())
            }
            other => {
                Reply::failed(other, code::UNKNOWN_COMMAND, format!("There is no command {other}."))
            }
        }
    }

    /// Answer the pictures that have been taken, and the ones that never will be.
    fn answer_the_pictures(&mut self, ctx: &egui::Context) {
        if self.waiting.is_empty() {
            return;
        }
        let picture = screenshot::picture_in(ctx, |_| false);
        let waiting: Vec<(Pending, Shot)> = std::mem::take(&mut self.waiting);
        for (pending, mut shot) in waiting {
            // Asked again: the window may have been locked since the command arrived.
            let refused = self.channel.as_ref().and_then(|server| server.refusal(&pending.request));
            let reply = refused.or_else(|| shot.ready(&pending.request, ctx, picture.as_ref()));
            match reply {
                Some(reply) => pending.answer(reply),
                None if Instant::now() >= shot.until() => {
                    let said = shot.timed_out();
                    let reply = Reply::failed(pending.command(), code::TIMED_OUT, said);
                    pending.answer(reply);
                }
                None => self.waiting.push((pending, shot)),
            }
        }
    }
}
