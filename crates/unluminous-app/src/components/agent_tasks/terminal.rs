//! A ticket's terminal and its chat, drawn into the room the ticket modal or the supervisor's modal gives it.

use egui::{Pos2, Rect, Vec2};

use crate::services::agent_tasks::AgentTasks;
use crate::services::plugin_ui::{Look, Request};

/// The ticket's own terminal: the real one.
///
/// `components::terminal_panel::grid` is what the terminal tile and the run tile are both made of, so this is
/// the same emulator, the same colours, the same selection, the same clipboard rules and **the keyboard into
/// the program**, which is the whole of what the ticket meant by terminal chat: an agent asking a question
/// deserves an answer typed at it. Painting a picture of a terminal instead, which is what this was, gave a
/// board that could watch an agent and not talk to it.
pub(crate) fn terminal(
    board: &mut AgentTasks,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
    task_id: i64,
    focused: bool,
) -> Vec<Request> {
    let painter = ui.painter().clone();
    painter.rect_filled(
        Rect::from_min_size(area.min, Vec2::new(area.width(), 1.0)),
        0,
        look.palette.divider,
    );
    let grid_area = Rect::from_min_max(Pos2::new(area.min.x, area.min.y + 1.0), area.max);
    let monospace = look.monospace_size;
    let opacity = look.opacity;
    let renderer = look.renderer;
    let mut selecting = board.terminal_selecting;
    let outcome = {
        let session = board.terminal_for_mut(task_id).map(|terminal| &mut terminal.session);
        crate::components::terminal_panel::grid(
            ui,
            grid_area,
            session,
            &mut selecting,
            focused,
            "agent-tasks-terminal",
            "No terminal for this ticket. Press Start to launch its agent, or Resume session to hand its \
             conversation back.",
            renderer,
            monospace,
            opacity,
            false,
        )
    };
    board.terminal_selecting = selecting;
    let mut requests: Vec<Request> = Vec::new();
    if outcome.take_focus {
        // Both halves, because they are two different things. `UnluminousApp::focus` is the one value that says who in
        // the window has the keyboard, and a plugin that set only its own flag left the editing area holding the
        // keys as well, so one press reached both. And this flag is which part of the **board** the keys go to,
        // which the window cannot know: it hands the keyboard over the same way when somebody clicks the lanes.
        requests.push(Request::TakeTheKeyboard(true));
        board.focus_the_terminal(true);
    }
    if let Some(text) = outcome.copy {
        requests.push(Request::Copy(text));
    }
    // No repaint asked for here. The session has the window's own waker, so it asks for a frame when it prints,
    // and a terminal that is alive and quiet needs none: asking every frame while an agent sits at its prompt
    // was the window drawing for ever for nothing.
    requests
}

/// The ticket's conversation in the Agent-Chat pane, inside the section's well (`task-2261`).
///
/// The side panel's own drawing, `components::agent_chat::pane`, handed the chat that reads the ticket's
/// transcript. It is taken off the board for the length of the drawing because the pane needs it mutably.
pub(crate) fn agent_chat(
    board: &mut AgentTasks,
    rux: &mut rux::Rux<'_>,
    look: &Look<'_>,
    at: Rect,
) -> Vec<Request> {
    let inside = at.shrink2(Vec2::new(2.0, 4.0));
    // **An ACP ticket's chat is the board's own** (`task-3297`): a real conversation with its agent, so what is
    // typed into it is a turn and Stop stops the turn.
    if let Some(task_id) = board.detail().task.as_ref().map(|task| task.id) {
        if let Some(one) = board.acp_for_mut(task_id) {
            let mut child = rux.ui.new_child(
                egui::UiBuilder::new().max_rect(inside).id_salt(("agent-tasks-acp-chat", task_id)),
            );
            child.set_clip_rect(inside.intersect(rux.ui.clip_rect()));
            return crate::components::agent_chat::pane(&mut one.chat, &mut child, look);
        }
    }
    let Some(mut chat) = board.ticket_chat.take() else {
        return Vec::new();
    };
    let mut child = rux.ui.new_child(
        egui::UiBuilder::new().max_rect(inside).id_salt(("agent-tasks-ticket-chat", chat.task_id)),
    );
    child.set_clip_rect(inside.intersect(rux.ui.clip_rect()));
    let requests = crate::components::agent_chat::pane(&mut chat.chat, &mut child, look);
    board.ticket_chat = Some(chat);
    requests
}
