//! The Agent-Chat pane: the one raised card, its header, the conversation and the composer.
//!
//! `_agent_output/task-1767-agent-chat/reference-chat.png` is the picture this is measured against
//! and `tasks/task-1767-agent-chat-tdd.md` §1 says how it was made. The structure is the ai-service
//! LLM chat page's own — `ChatPanel` wrapping `ChatHeader`, `ChatConversation` and `ChatComposer` —
//! wearing the dark neumorphic palette the Agent-Tasks board is drawn in.
//!
//! ## The drawing changes nothing, and `pane` is where the change happens
//!
//! Every function here that draws takes a rectangle, draws, and reports an [`Act`]; not one of them
//! changes the conversation. [`pane`] is the provider's own entry rather than a component — it is what
//! `UiProvider::pane` calls — and it is the one place the acts are applied, after everything has been
//! drawn. That split is what lets the whole surface be drawn from a borrow of the conversation while
//! the things that change it need a mutable one.
//!
//! ## The Agent-Chat design (`task-2235`)
//!
//! Since `task-2235` the pane is drawn to the design on the Claude Design canvas "Unluminous", page
//! Agent-Chat: no card round the whole pane, a header of two round buttons with the conversation's name
//! centred between them, the person's messages as raised bubbles and the agent's words on the pane with
//! no bubble, tool runs as cards with a status well, a 30 point gear centred over one carved prompt box,
//! and the model choice and the context used in a Chat settings dialog the gear opens. Every surface is
//! `rux`'s chat parts, through [`kit`].
//!
//! ## The ground is the window's
//!
//! `show_the_plugin_panes` fills the pane and reserves the decoration's slot before this is called. A
//! second ground painted here would go into the painter *after* that slot and wash the decoration
//! out, which is the fault `task-1765` records for the board. So the only surface painted here is the
//! panel itself, through `Chrome::raised`.

pub mod approval;
pub mod blocks;
pub mod composer;
pub mod kit;
pub mod message;
pub mod settings_page;
pub mod tabs;
pub mod tool_view;
pub mod welcome;

use egui::{CornerRadius, Pos2, Rect, Stroke, Vec2};

use crate::components::controls;
use crate::services::agent_chat::{AgentChat, Parts};
use crate::services::plugin_ui::{Look, Request};
use crate::theme::icon;

/// The pane's side padding and the header's top padding: `padding: 18px`.
pub const SIDE: f32 = 18.0;
/// The header row, which is as tall as its 38 point round buttons.
pub const HEADER: f32 = 38.0;
/// Under the header: `padding-bottom: 14px`.
pub const UNDER_HEADER: f32 = 14.0;
/// Between two rows of the conversation: `gap: 18px`.
pub const GAP: f32 = 18.0;
/// The gear above the prompt box, and the room above and below it: `padding: 4px 18px 14px`.
pub const GEAR: f32 = 30.0;
const ABOVE_GEAR: f32 = 4.0;

/// What the drawing reported, applied by [`pane`] once everything has been drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Send,
    Stop,
    New,
    Open(String),
    Remove(String),
    Choose(String),
    /// A picture dropped on the pane.
    Dropped(std::path::PathBuf),
    /// Ctrl/Cmd+V in the composer: ask the window for whatever picture is on the clipboard.
    Paste,
    Detach(u64),
    Copy(String),
    ShowHistory(bool),
    /// Open or close one tool block, by its call id.
    ToggleTool(String),
    /// Open or close a run of tool calls, by `message::run_key`.
    ToggleGroup(String),
    /// Open or close one message's thinking.
    ToggleThinking(u64),
    /// Select the whole of one block of a message's words, by the message and the block's key, which is what
    /// the menu's `Select All` means.
    SelectAll(u64, String),
    /// A component's button asked for these words to be sent as the person's next message.
    SendWords(String),
    /// A component's button asked for these words to be put in the composer.
    Fill(String),
    /// A component asked for a project file to be opened, at a line when it named one.
    OpenFile(String, Option<u32>),
    /// Open or close the Chat settings dialog.
    ShowSettings(bool),
    /// Ask again the question the answer with this id was given to.
    Rerun(u64),
    /// The microphone inside the prompt: start or stop dictation into it. `task-2290`.
    Dictate,
    /// The Chat settings' `Listen for "Sable"` switch. `task-2290`.
    Listen(bool),
    /// The Chat settings' `Microphone button` switch, which is `voice.button`. `task-2290`.
    MicrophoneButton(bool),
    /// The folder an agent starts in was chosen: a folder, or `None` for the window's project. `task-2270`.
    ChooseFolder(Option<std::path::PathBuf>),
    /// `Other folder...` was chosen, which asks the window for its folder picker.
    PickFolder,
    /// The person answered what the agent asked to do: the question's id and the choice's. `task-2392`.
    Answer(String, String),
    /// The Chat settings' `Mode` row chose a mode for the endpoint in use, or `None` to follow
    /// `chat.permission`. `task-2392`.
    Mode(Option<String>),
}

/// Draw the pane, and act on what was pressed.
pub fn pane(chat: &mut AgentChat, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
    let area = ui.available_rect_before_wrap();
    let mut acts = Vec::new();
    let selected_before = chat.ui.selection.clone();
    if area.width() > 40.0 && area.height() > 40.0 {
        acts = surface(chat.parts(), ui, look, area);
    }
    // **One selection in the pane** (`task-3233`): words selected in a block take the place of lines picked in a
    // component, and the component's own drag already cleared the words when it began.
    if chat.ui.selection.is_some() && chat.ui.selection != selected_before {
        chat.ui.picked = None;
    }
    // The pointer's own answer to a picture dropped on the pane. `egui` collects what the window
    // manager handed over, and a path that is a picture is attached exactly as the `+` would attach
    // it — which is the third way in the ticket's own list, after the button and the clipboard.
    for path in dropped_pictures(ui, area) {
        acts.push(Act::Dropped(path));
    }
    // **A paste is claimed before the pane loop reads it**, which is the one-frame ordering the
    // Markdown preview's own copy already uses. What `egui` reports of Ctrl/Cmd+V when the clipboard
    // holds a picture rather than text is nothing at all, so the chord is read off the key going back
    // up and the window is asked for the picture - see `pasting`.
    if pasting(ui, chat.parts().state.prompt_focused) {
        acts.push(Act::Paste);
    }
    // **A selection is about the message it was made in, and a press somewhere else ends it.**
    // Without this, words selected in an answer would go on being what `Ctrl`/`Cmd`+`C` copied for
    // the rest of the session, including from the editing area beside the pane. Not while the right
    // click menu is open, because the press that chooses one of its rows is a press outside the pane
    // and would throw away the very selection the row is about.
    if chat.ui.menu.is_none() && a_press_landed_outside(ui, area) {
        chat.ui.selection = None;
        chat.ui.picked = None;
    }
    if let Some(text) = copying(ui, chat) {
        acts.push(Act::Copy(text));
    }
    apply(chat, acts)
}

/// How far the shadow under `Back to My Chat` reaches below its strip, which the conversation is kept clear of.
const STRIP_SHADOW: f32 = 12.0;

/// The pane while it shows a ticket's conversation in place of its own (`task-2269`).
///
/// A strip along the top with `Back to My Chat` and the ticket's name, and under it the ticket's chat drawn by
/// [`pane`] itself, the drawing the ticket modal's Chat tab uses. The ticket's chat is a mirror with no title,
/// so it draws no header of its own and the strip is the only one.
pub fn ticket_pane(chat: &mut AgentChat, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
    let area = ui.available_rect_before_wrap();
    let scale = look.scale();
    let Some(mut ticket) = chat.ticket.take() else {
        return Vec::new();
    };
    let strip = Rect::from_min_size(
        area.min + Vec2::new(SIDE * scale, SIDE * scale),
        Vec2::new((area.width() - SIDE * 2.0 * scale).max(0.0), HEADER * scale),
    );
    let back = Rect::from_min_size(strip.min, Vec2::splat(strip.height()));
    let pressed =
        kit::layer(&mut chat.ui, look, ui, "ticket-strip", strip, kit::SMALL_REACH, |rux| {
            rux::components::RoundButton::mark(rux::Icon::ChevLeft, 15.0, "Back to My Chat")
                .show(rux, back)
                .clicked()
        });
    let words = Rect::from_min_max(Pos2::new(back.right() + 12.0 * scale, strip.top()), strip.max);
    if words.width() > 8.0 {
        let painter = ui.painter_at(words.intersect(ui.clip_rect()));
        let style = rux::Style::sans(14.0 * scale).semibold();
        let ink = crate::theme::rux_theme().ink.i900;
        let title = format!("{} \u{b7} {}", ticket.key, ticket.agent);
        let galley = rux::text::elided(&painter, style, &title, ink, words.width());
        rux::text::draw_left_capitals(
            &painter,
            Pos2::new(words.left(), words.center().y),
            galley,
            style,
            ink,
        );
    }
    // **The conversation starts below the round button's shadow**, not at the strip's edge (`task-2277`): the
    // conversation is drawn after the strip and over it, so it cut the bottom off `Back to My Chat` along a
    // straight line.
    let below = Rect::from_min_max(
        Pos2::new(area.left(), (strip.bottom() + STRIP_SHADOW * scale).min(area.bottom())),
        area.max,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(below)
            .id_salt(("agent-chat-side-pane-ticket", ticket.chat.task_id)),
    );
    child.set_clip_rect(below.intersect(ui.clip_rect()));
    let requests = pane(&mut ticket.chat.chat, &mut child, look);
    kit::end_frame(&chat.ui);
    // With tabs, the ticket is a tab of its own, and going back to the pane's own conversation is closing it
    // (`task-3233`).
    match (pressed, chat.tab_strip) {
        (true, true) => {
            chat.ticket = Some(ticket);
            let _ = chat.close_tab(chat.showing_tab());
        }
        (true, false) => chat.ui.jump_to_bottom = true,
        (false, _) => chat.ticket = Some(ticket),
    }
    requests
}

/// Whether the primary button went down this frame somewhere that is not this pane.
///
/// The pointer through [`controls::pointer_in`], because a chat node on the canvas is drawn into a
/// layer carrying the camera and the frame's raw position is the window's — the two agree only while
/// the camera sits at one on the origin, which is where a test leaves it and where nobody leaves a
/// canvas. `task-2003` wrote that down for the board's own wheel.
fn a_press_landed_outside(ui: &egui::Ui, area: Rect) -> bool {
    let pressed = ui.ctx().input(|input| input.pointer.primary_pressed());
    pressed && controls::pointer_in(ui).is_none_or(|at| !area.contains(at))
}

/// What `Ctrl`/`Cmd`+`C` should copy out of this pane, taking the event so nothing else copies too.
///
/// `task-2060`: *"I should be able to select & copy text in a message. e.g. select/highlight a sub
/// section, then right click and see copy option, or press Ctrl/CMD+C."* egui delivers a copy as an
/// `egui::Event::Copy` rather than as a key press — which is why `Copy` is marked in `actions::menus`
/// as not coming from the keyboard — so the event is what has to be claimed, and removing it from
/// the frame's input is what stops the editing area copying its own selection a moment later. That
/// is `UnluminousApp::route_the_preview_copy`'s rule, kept here.
///
/// **Not while a text box has the keyboard.** The composer is a text box in this same pane, and a
/// copy made while the caret is in it is that box's own.
fn copying(ui: &egui::Ui, chat: &mut AgentChat) -> Option<String> {
    if crate::app::text_box_has_the_keyboard(ui.ctx()) {
        return None;
    }
    let text = chat.selected_text()?;
    let took = ui.ctx().input_mut(|input| {
        let before = input.events.len();
        input.events.retain(|event| !matches!(event, egui::Event::Copy));
        before != input.events.len()
    });
    took.then_some(text)
}

/// Everything inside the pane, from a borrow of the conversation.
///
/// Top to bottom: the header, the conversation, the gear and the prompt box, and the Chat settings dialog
/// over all of it while it is open.
fn surface(mut parts: Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    parts.state.speaker = parts.session.chat.provider.clone();
    parts.state.mirrored = parts.mirror.is_some();
    let side = SIDE * scale;
    if area.width() < side * 2.0 + 40.0 {
        return acts;
    }
    // **A mirror with no title has no header** (`task-2261`): inside a ticket the section's own heading already
    // says whose conversation this is, and the room is the conversation's.
    let headless = parts.mirror.is_some_and(|mirror| mirror.title.is_empty());
    let header_rect = match headless {
        true => Rect::from_min_size(
            area.min + Vec2::new(side, 0.0),
            Vec2::new(area.width() - side * 2.0, 0.0),
        ),
        false => Rect::from_min_size(
            area.min + Vec2::new(side, side),
            Vec2::new(area.width() - side * 2.0, HEADER * scale),
        ),
    };
    if !headless {
        acts.extend(header(&mut parts, ui, look, header_rect));
    }
    let under_header = match headless {
        true => 0.0,
        false => UNDER_HEADER * scale,
    };

    let inner_width = area.width() - side * 2.0;
    let composer_height = composer::height(&parts, look, inner_width);
    let composer_rect = Rect::from_min_size(
        Pos2::new(area.left() + side, area.bottom() - side - composer_height),
        Vec2::new(inner_width, composer_height),
    );
    // **The gear is in the header, before the conversations button** (`task-2261`: *"The settings icon above
    // the agent chat prompt input should go to the top left, to the left of the conversation history."*), so
    // the conversation runs down to the prompt box. A headless mirror has no gear at all: its Chat settings
    // would only repeat which agent this is.
    let gear_rect = Rect::from_min_size(
        Pos2::new(area.center().x, composer_rect.top() - 6.0 * scale),
        Vec2::ZERO,
    );
    // **The conversation is the pane's whole width**, and its rows are inset by [`SIDE`] inside it, so a
    // bubble's shadow at the right-hand edge is not cut by the scrolling area's clip.
    // **What the agent is waiting for the person to allow** sits above the prompt box, and the conversation ends
    // above it rather than running under it (`task-2392`): a conversation is anchored to its foot, so the question
    // and the turn that asked it were hidden behind the card.
    let card = match parts.mirror.is_none() && !parts.state.settings_open {
        true => parts.session.asking.first().map(|first| {
            let stacked = !approval::fits_on_one_row(first, inner_width / scale);
            let tall = approval::height(first, stacked) * scale;
            let bottom = composer_rect.top() - 10.0 * scale;
            let top = (bottom - tall).max(header_rect.bottom() + under_header);
            (
                Rect::from_min_max(
                    Pos2::new(area.left() + side, top),
                    Pos2::new(area.right() - side, bottom),
                ),
                stacked,
            )
        }),
        false => None,
    };
    let foot = match &card {
        Some((card, _)) => card.top() - 10.0 * scale,
        None => gear_rect.top() - ABOVE_GEAR * scale,
    };
    let body = Rect::from_min_max(
        Pos2::new(area.left(), header_rect.bottom() + under_header),
        Pos2::new(area.right(), foot.max(header_rect.bottom() + under_header)),
    );
    // Forgotten before it is drawn again, so a pane too short to hold a list does not go on answering a
    // wheel with where one used to be. See `PaneState::list_rect`.
    parts.state.list_rect = None;
    if body.height() > 20.0 {
        // The two lists are drawn **over** the conversation rather than in a popup, because egui keeps
        // at most one popup open at a time, and a pane that could not open its own history while a menu
        // was up would be a pane whose history is unreachable at the moment somebody wants it.
        if parts.state.history_open {
            acts.extend(history_list(&mut parts, ui, look, body.shrink2(Vec2::new(side, 0.0))));
        } else {
            acts.extend(conversation(&mut parts, ui, look, body));
        }
    }
    if let Some((card, stacked)) = card {
        let asking = parts.session.asking.clone();
        let speaker = parts.state.speaker.clone();
        acts.extend(approval::show(parts.state, ui, look, card, &asking, &speaker, stacked));
    }
    // Drawn after the conversation and before the composer takes `parts`. A popup is a layer of its
    // own, so where it sits in this order decides nothing about what it is drawn over — what it
    // decides is that the rows are read on the frame after the right click that opened it, which is
    // `controls::field_menu`'s own shape.
    acts.extend(message_menu(&mut parts, ui, look));
    if parts.state.settings_open {
        acts.extend(settings(&mut parts, ui, look, area));
    }
    kit::end_frame(parts.state);
    acts.extend(composer::show(parts, ui, look, composer_rect));
    acts
}

/// The Chat settings dialog: the model as a pill switch with one pill a provider, and how much of the
/// model's context the conversation fills. It closes with its round cross and nothing else, which is
/// what the design asks (`task-2235`): no Done button, and a press on the scrim does nothing.
///
/// It is an overlay of the pane's own rather than a window modal: it is about this conversation, and on a
/// canvas each chat node has its own. It is a layer of its own above the pane, so nothing under it takes
/// the pointer while it is open.
fn settings(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let names: Vec<String> =
        parts.configuration.providers.iter().map(|one| one.name.clone()).collect();
    let chosen = parts
        .configuration
        .provider()
        .and_then(|chosen| names.iter().position(|name| *name == chosen.name));
    let used = parts.session.chat.context_used;
    let window = parts.session.chat.context_window;
    let mirrored = parts.mirror.map(|_| parts.session.chat.provider.clone());
    // The line under the model when the chosen one waits for a new conversation (`task-2340`).
    let waiting = match parts.mirror {
        Some(_) => None,
        None => crate::services::agent_chat::model_waits(&parts.session.chat, parts.configuration),
    };
    let mut listening = parts.state.voice.listening;
    let mut button = parts.state.voice.button;
    let side = SIDE * scale;
    let foot = settings_foot(parts, look, area);
    // **The folder an agent run as a program starts in** (`task-2270`), offered for such an agent only and never in
    // a mirror, whose folder is the ticket's.
    let folder_rows = match (parts.mirror.is_none(), parts.configuration.provider()) {
        (true, Some(provider)) if provider.is_a_program() => {
            let known: Vec<std::path::PathBuf> = parts
                .project
                .map(std::path::Path::to_path_buf)
                .into_iter()
                .chain(parts.recent_projects.iter().cloned())
                .collect();
            let chosen = parts.configuration.folder.as_ref().map(|one| one.display().to_string());
            let rows = crate::services::folder_choice::rows(chosen.as_deref(), &known);
            let default = match parts.project {
                Some(project) => format!(
                    "This window's project ({})",
                    crate::services::folder_choice::named(&project.display().to_string())
                ),
                None => "The folder this window has open".to_owned(),
            };
            let words = crate::services::folder_choice::said(&rows, &default);
            let selected = crate::services::folder_choice::selected(&rows, chosen.as_deref());
            Some((rows, words, selected))
        }
        _ => None,
    };
    // **The endpoint's mode, in the agent's own words** (`task-2392`): the first row follows `chat.permission`,
    // and the rest are what the agent offers, such as Claude Code's `auto`. Offered for a program only, never in
    // a mirror, whose agent runs in a terminal the ticket started.
    let mode_rows = match (parts.mirror.is_none(), parts.configuration.provider()) {
        (true, Some(provider)) if provider.is_a_program() && !provider.wire.modes().is_empty() => {
            let following = unluminous_chat::agent::mode_of(
                &unluminous_chat::Provider { mode: String::new(), ..provider.clone() },
                parts.configuration.permission,
            )
            .to_owned();
            let mut words = vec![match following.is_empty() {
                true => "The agent's own".to_owned(),
                false => format!("Follow Settings ({following})"),
            }];
            let mut names: Vec<Option<String>> = vec![None];
            for mode in provider.wire.modes() {
                words.push(format!("{} \u{b7} {}", mode.name, mode.said));
                names.push(Some(mode.name.to_owned()));
            }
            let current = provider.mode.trim();
            let selected = match current.is_empty() {
                true => Some(0),
                false => {
                    names.iter().position(|name| name.as_deref() == Some(current)).or_else(|| {
                        words.push(current.to_owned());
                        names.push(Some(current.to_owned()));
                        Some(names.len() - 1)
                    })
                }
            };
            Some((names, words, selected))
        }
        _ => None,
    };
    let mode_height = match mode_rows.is_some() {
        true => 17.0 + 10.0 + 38.0 + 22.0,
        false => 0.0,
    };
    let folder_height = match folder_rows.is_some() {
        true => 17.0 + 10.0 + 38.0 + 22.0,
        false => 0.0,
    };
    let waiting_height = match waiting.is_some() {
        true => WAITING_GAP + WAITING_LINE,
        false => 0.0,
    };
    // `padding: 20px 20px 22px; gap: 22px`: the title row, the model, the folder, the context well and the switch
    // that listens for "Sable" (`task-2290`).
    let height = (20.0
        + 34.0
        + 22.0
        + 17.0
        + 10.0
        + 46.0
        + 22.0
        + waiting_height
        + mode_height
        + folder_height
        + 80.0
        + 22.0
        + 26.0
        + 14.0
        + 26.0
        + 22.0)
        * scale;
    // **Under the header, where the gear that opens it is** (`task-2261`), and not past the prompt box
    // while it fits above it. When it does not, which a pane zoomed to 1.6 in a window 900 points tall
    // is, it reaches over the prompt box rather than leaving its last switch drawn below its own bottom
    // edge (`task-2291`).
    // **And when it does not fit under the header either, it moves up over the header** (`task-3237`): the
    // tab strip `task-3233` put above the pane's contents took 35 points, and in a 740 point window the
    // dialog's `Microphone button` row was then drawn across its own bottom edge. The header is under the
    // scrim while the dialog is open, so covering it hides nothing that could be pressed.
    let under_the_header = area.top() + side + (HEADER + 12.0) * scale;
    let lowest = area.bottom() - side;
    let top = match under_the_header + height <= lowest {
        true => under_the_header,
        false => (lowest - height).max(area.top() + side),
    };
    let bottom = match top + height <= foot {
        true => top + height,
        false => (top + height).min(lowest).max(top + 40.0),
    };
    let dialog = Rect::from_min_max(
        Pos2::new(area.left() + side, top),
        Pos2::new(area.right() - side, bottom),
    );
    let id = ui.id().with("agent-chat-settings");
    let still = parts.state.still;
    let state = kit::state(&mut parts.state.chrome_rux, look, still);
    // `kit::state` has already put it on the active theme; said again here because this file opens a
    // `rux` layer of its own, and every file that does says so (`every_rux_drawing_follows_the_theme`).
    crate::theme::in_step(state);
    let ctx = ui.ctx().clone();
    // **Drawn through the same transform as the pane**, so on a canvas node the dialog is placed and
    // scaled with the node rather than in the window's own points.
    let layer = egui::LayerId::new(egui::Order::Middle, id);
    if let Some(to_global) = ctx.layer_transform_to_global(ui.layer_id()) {
        ctx.set_transform_layer(layer, to_global);
    }
    let clip = area.intersect(ui.clip_rect());
    egui::Area::new(id).order(egui::Order::Middle).fixed_pos(area.min).constrain(false).show(
        &ctx,
        |ui| {
            ui.set_clip_rect(clip);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
            // The scrim, which takes every press under the dialog: `rgba(8, 10, 14, 0.55)`.
            let _ = child.interact(area, id.with("scrim"), egui::Sense::click_and_drag());
            child.painter().rect_filled(area, 0.0, crate::theme::rux_theme().interaction.scrim);
            rux::layer(&mut child, state, id.with("chrome"), area, |rux| {
                let chat = rux.theme().chat;
                let theme = rux.theme();
                rux.chrome.surface(
                    dialog,
                    rux.z(28.0),
                    rux::Fill::gradient(chat.card, dialog),
                    crate::components::modal::shadow(),
                );
                let inner = dialog.shrink2(Vec2::new(rux.z(20.0), 0.0));
                let mut top = dialog.top() + rux.z(20.0);
                // The title and the round cross.
                let close = Rect::from_min_size(
                    Pos2::new(inner.right() - rux.z(34.0), top),
                    Vec2::splat(rux.z(34.0)),
                );
                let style = rux.zs(rux::Style::sans(15.0).semibold());
                let title = rux.text(style, "Chat settings", theme.ink.i900);
                rux::text::draw_left_capitals(
                    rux.painter(),
                    Pos2::new(inner.left(), close.center().y),
                    title,
                    style,
                    theme.ink.i900,
                );
                let cross = rux::Mark::new(rux::Icon::X, 12.0).stroke(2.2);
                if rux::components::RoundButton::new(
                    rux::components::RoundContent::Mark(cross),
                    "Close settings",
                )
                .size(rux::components::RoundSize::Close)
                .show(rux, close)
                .clicked()
                {
                    acts.push(Act::ShowSettings(false));
                }
                top = close.bottom() + rux.z(22.0);
                // The model.
                let label = rux.text(rux.zs(rux::Style::sans(12.0)), "Model", theme.ink.i500);
                let label_height = label.size().y;
                rux.painter().galley(Pos2::new(inner.left(), top), label, theme.ink.i500);
                top += label_height + rux.z(10.0);
                let switch = Rect::from_min_size(
                    Pos2::new(inner.left(), top),
                    Vec2::new(inner.width(), rux.z(46.0)),
                );
                if let Some(speaker) = mirrored.as_deref() {
                    let said = rux.text(
                        rux.zs(rux::Style::sans(12.0)),
                        &format!("{speaker}, the agent working this ticket, answers here."),
                        theme.ink.i700,
                    );
                    let at = Pos2::new(switch.left(), switch.center().y - said.size().y / 2.0);
                    rux.painter().galley(at, said, theme.ink.i700);
                } else if names.is_empty() {
                    let none = rux.text(
                        rux.zs(rux::Style::sans(12.0)),
                        "No agent is set up. Add one on Settings, Agent-Chat.",
                        theme.ink.i400,
                    );
                    let at = Pos2::new(switch.left(), switch.center().y - none.size().y / 2.0);
                    rux.painter().galley(at, none, theme.ink.i400);
                } else if model_pills_fit(rux, &names, switch.width()) {
                    if let Some(index) =
                        rux::components::PillSwitch::new(&names, chosen, "Model").show(rux, switch)
                    {
                        if let Some(name) = names.get(index) {
                            acts.push(Act::Choose(name.clone()));
                        }
                    }
                } else {
                    // **A dropdown once the pills would cut their names short** (`task-2392`): with six
                    // endpoints in a pane of ordinary width every pill read `claude-…`.
                    let chip = Rect::from_center_size(
                        switch.center(),
                        Vec2::new(switch.width(), rux.z(38.0)),
                    );
                    let outcome = rux::components::Select::new(&names, chosen)
                        .label("Model")
                        .chip(rux::components::SelectLead::Mark(rux::Icon::Bubble, theme.ink.i400))
                        .show(rux, chip, &mut parts.state.model_list);
                    if let Some(index) = outcome.chosen.filter(|index| Some(*index) != chosen) {
                        parts.state.model_list.open = false;
                        if let Some(name) = names.get(index) {
                            acts.push(Act::Choose(name.clone()));
                        }
                    }
                }
                top = switch.bottom() + rux.z(22.0);
                if let Some(said) = waiting.as_deref() {
                    let style = rux.zs(rux::Style::sans(11.5));
                    let galley = rux.text(style, said, theme.ink.i500);
                    let line = Rect::from_min_size(
                        Pos2::new(inner.left(), switch.bottom() + rux.z(WAITING_GAP)),
                        Vec2::new(inner.width(), rux.z(WAITING_LINE)),
                    );
                    // Cut at the dialog's edge rather than drawn past it, in a pane narrower than the words.
                    let painter = rux.painter().with_clip_rect(line.intersect(dialog));
                    rux::text::draw_left_capitals(
                        &painter,
                        Pos2::new(line.left(), line.center().y),
                        galley,
                        style,
                        theme.ink.i500,
                    );
                    top = line.bottom() + rux.z(22.0);
                }
                // The mode the agent runs in. `task-2392`.
                if let Some((names, words, selected)) = &mode_rows {
                    let label = rux.text(rux.zs(rux::Style::sans(12.0)), "Mode", theme.ink.i500);
                    let label_height = label.size().y;
                    rux.painter().galley(Pos2::new(inner.left(), top), label, theme.ink.i500);
                    top += label_height + rux.z(10.0);
                    let chip = Rect::from_min_size(
                        Pos2::new(inner.left(), top),
                        Vec2::new(inner.width(), rux.z(38.0)),
                    );
                    let outcome = rux::components::Select::new(words, *selected)
                        .label("Mode")
                        .chip(rux::components::SelectLead::Mark(
                            rux::Icon::Settings,
                            theme.ink.i400,
                        ))
                        .show(rux, chip, &mut parts.state.mode_list);
                    if let Some(index) = outcome.chosen.filter(|index| Some(*index) != *selected) {
                        parts.state.mode_list.open = false;
                        acts.push(Act::Mode(names[index].clone()));
                    }
                    top = chip.bottom() + rux.z(22.0);
                }
                // The folder the agent starts in. `task-2270`.
                if let Some((rows, words, selected)) = &folder_rows {
                    let label = rux.text(rux.zs(rux::Style::sans(12.0)), "Folder", theme.ink.i500);
                    let label_height = label.size().y;
                    rux.painter().galley(Pos2::new(inner.left(), top), label, theme.ink.i500);
                    top += label_height + rux.z(10.0);
                    let chip = Rect::from_min_size(
                        Pos2::new(inner.left(), top),
                        Vec2::new(inner.width(), rux.z(38.0)),
                    );
                    let outcome = rux::components::Select::new(words, *selected)
                        .label("Folder")
                        .chip(rux::components::SelectLead::Mark(rux::Icon::Folder, theme.ink.i400))
                        .show(rux, chip, &mut parts.state.folder_select);
                    if let Some(index) = outcome.chosen.filter(|index| Some(*index) != *selected) {
                        parts.state.folder_select.open = false;
                        match &rows[index] {
                            crate::services::folder_choice::Row::Default => {
                                acts.push(Act::ChooseFolder(None))
                            }
                            crate::services::folder_choice::Row::Folder(folder) => {
                                acts.push(Act::ChooseFolder(Some(std::path::PathBuf::from(folder))))
                            }
                            crate::services::folder_choice::Row::Other => {
                                acts.push(Act::PickFolder)
                            }
                        }
                    }
                    top = chip.bottom() + rux.z(22.0);
                }
                // The context used.
                let well = Rect::from_min_size(
                    Pos2::new(inner.left(), top),
                    Vec2::new(inner.width(), rux.z(80.0)),
                );
                context_well(rux, well, used, window);
                // **Always listen for "Sable"**, which `task-2290` asks to be here as well as on Settings,
                // Voice. One setting, `voice.always_listen`, written through `voice listen`.
                top = well.bottom() + rux.z(22.0);
                let track = Rect::from_min_size(
                    Pos2::new(inner.left(), top),
                    Vec2::new(rux.z(44.0), rux.z(26.0)),
                );
                let words = "Listen for \"Sable\"";
                let style = rux.zs(rux::Style::sans(13.0));
                let galley = rux.text(style, words, theme.ink.i900);
                let label = Rect::from_min_size(
                    Pos2::new(track.right() + rux.z(12.0), top),
                    Vec2::new(galley.size().x, track.height()),
                );
                rux::text::draw_left_capitals(
                    rux.painter(),
                    Pos2::new(label.left(), track.center().y),
                    galley,
                    style,
                    theme.ink.i900,
                );
                if crate::components::settings_kit::switch(rux, track, words, &mut listening, label)
                {
                    acts.push(Act::Listen(listening));
                }
                // **And the microphone button itself**, which `task-2290` asks to be switchable here and on
                // Settings, Voice. One setting, `voice.button`.
                let top = track.bottom() + rux.z(14.0);
                let track = Rect::from_min_size(
                    Pos2::new(inner.left(), top),
                    Vec2::new(rux.z(44.0), rux.z(26.0)),
                );
                let words = "Microphone button";
                let galley = rux.text(style, words, theme.ink.i900);
                let label = Rect::from_min_size(
                    Pos2::new(track.right() + rux.z(12.0), top),
                    Vec2::new(galley.size().x, track.height()),
                );
                rux::text::draw_left_capitals(
                    rux.painter(),
                    Pos2::new(label.left(), track.center().y),
                    galley,
                    style,
                    theme.ink.i900,
                );
                if crate::components::settings_kit::switch(rux, track, words, &mut button, label) {
                    acts.push(Act::MicrophoneButton(button));
                }
            });
        },
    );
    acts
}

/// Whether every endpoint's name fits whole in its pill of a switch `width` points wide.
///
/// The arithmetic is `rux::components::PillSwitch::show`'s: equal pills inside a 5 point pad with 4 points
/// between them, and 16 points of each pill kept clear of its words.
fn model_pills_fit(rux: &rux::Rux<'_>, names: &[String], width: f32) -> bool {
    let count = names.len().max(1) as f32;
    let (pad, gap) = (rux.z(5.0), rux.z(4.0));
    let pill = (width - pad * 2.0 - gap * (count - 1.0)) / count;
    let style = rux.zs(rux::Style::sans(12.0).medium());
    let ink = rux.theme().ink.i900;
    names.iter().all(|name| rux.text(style, name, ink).size().x <= pill - rux.z(16.0))
}

/// The gap between the model pills and the line under them saying the choice waits for a new conversation,
/// and that line's height. `task-2340`.
const WAITING_GAP: f32 = 8.0;
const WAITING_LINE: f32 = 16.0;

/// The lowest the Chat settings dialog may reach: a little above the prompt box, so the box stays in view.
fn settings_foot(parts: &Parts<'_>, look: &Look<'_>, area: Rect) -> f32 {
    let scale = look.scale();
    let composer = composer::height(parts, look, area.width() - SIDE * 2.0 * scale);
    area.bottom() - SIDE * scale - composer - 12.0 * scale
}

/// The well in the Chat settings that says how much of the model's context is used, with a ring.
fn context_well(rux: &mut rux::Rux<'_>, well: Rect, used: Option<u64>, window: Option<u64>) {
    let chat = rux.theme().chat;
    let theme = rux.theme();
    rux.chrome.surface(well, rux.z(20.0), chat.well, chat.carved_sm());
    // A 52 point ring: `r="21"`, five points wide, the track in `#2c323b` and the used share in sky.
    let centre = Pos2::new(well.left() + rux.z(16.0 + 26.0), well.center().y);
    let radius = rux.z(21.0);
    let width = rux.z(5.0);
    rux.chrome.ring(centre, radius, width, chat.track);
    let share = context_share(used, window);
    if let Some(share) = share.filter(|share| *share > 0.0) {
        // Round ends reach half the stroke past the arc, so the arc is shortened by the stroke and what
        // is seen is exactly the share.
        let seen = std::f32::consts::TAU * radius * share;
        match seen > width {
            true => rux.chrome.arc(
                centre,
                radius,
                width,
                width / 2.0 / radius,
                (seen - width) / radius,
                chat.sky,
            ),
            false => rux.chrome.arc_square(centre, radius, width, 0.0, seen / radius, chat.sky),
        }
    }
    let middle = match share {
        Some(share) => format!("{:.0}%", share * 100.0),
        None => "\u{2013}".to_owned(),
    };
    let galley = rux.text(rux.zs(rux::Style::sans(12.0).semibold()), &middle, theme.ink.i900);
    rux::text::draw_centred(
        rux.painter(),
        Rect::from_center_size(centre, Vec2::splat(radius * 2.0)),
        galley,
        theme.ink.i900,
    );
    let left = centre.x + rux.z(26.0 + 16.0);
    let detail = context_words(used, window);
    let room = (well.right() - rux.z(16.0) - left).max(0.0);
    let title = rux.elided(rux.zs(rux::Style::sans(12.5)), "Context used", theme.ink.i900, room);
    let line = rux.elided(rux.zs(rux::Style::sans(11.0)), &detail, theme.ink.i400, room);
    let gap = rux.z(2.0);
    let block = title.size().y + gap + line.size().y;
    let top = well.center().y - block / 2.0;
    let title_height = title.size().y;
    rux.painter().galley(Pos2::new(left, top), title, theme.ink.i900);
    rux.painter().galley(Pos2::new(left, top + title_height + gap), line, theme.ink.i400);
}

/// The share of the context used, when both numbers are known.
pub fn context_share(used: Option<u64>, window: Option<u64>) -> Option<f32> {
    match (used, window) {
        (Some(used), Some(window)) if window > 0 => {
            Some((used as f32 / window as f32).clamp(0.0, 1.0))
        }
        _ => None,
    }
}

/// The line under "Context used": `76k of 200k tokens`, or what is not known.
pub fn context_words(used: Option<u64>, window: Option<u64>) -> String {
    match (used, window) {
        (Some(used), Some(window)) => format!("{} of {} tokens", tokens(used), tokens(window)),
        (Some(used), None) => {
            format!("{} tokens; the agent does not say its context size", tokens(used))
        }
        (None, _) => "Not measured until the agent answers".to_owned(),
    }
}

/// A token count the way the design writes one: `76k`, `200k`, `1.2M`.
pub fn tokens(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => format!("{}k", (count as f64 / 1000.0).round() as u64),
        _ => {
            let millions = count as f64 / 1_000_000.0;
            match (millions - millions.round()).abs() < 0.05 {
                true => format!("{}M", millions.round() as u64),
                false => format!("{millions:.1}M"),
            }
        }
    }
}

/// How wide a message's right click menu is. Three short rows, so it is a field menu's width.
const MENU_WIDTH: f32 = 200.0;

/// The right click menu over a message: copy the selection, copy the message, select all of it.
///
/// `task-2060` asks for the first of those in as many words. The other two are what a menu opened on
/// a block of text has to offer beside it: `Copy` is dimmed with nothing selected, which is the style
/// guide's distinction — a control that will apply the moment something is selected is dimmed, and
/// one that can never apply is absent.
///
/// **What `Copy` copies is the words as they are drawn**, out of the rendered markdown, so a heading
/// comes back without its hashes. `Copy Message` is the source, which is what the button beside the
/// bubble has always copied and what somebody pasting an answer back into a file wants.
fn message_menu(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Act> {
    let Some(menu) = parts.state.menu.clone() else {
        return Vec::new();
    };
    let mut acts = Vec::new();
    let _ = look;
    let selected = parts
        .state
        .selection
        .as_ref()
        .filter(|one| one.message == menu.message && !one.range.is_empty())
        .and_then(|one| parts.state.rendered.slice(&one.key, one.range.range()))
        .or_else(|| {
            parts
                .state
                .picked
                .as_ref()
                .filter(|one| one.message == menu.message && !one.text.is_empty())
                .map(|one| one.text.clone())
        });
    // The message's own source, whether it is in the conversation or still waiting in the queue.
    let source = parts
        .session
        .chat
        .message(menu.message)
        .or_else(|| parts.queued.iter().find(|one| one.id == menu.message))
        .map(unluminous_chat::Message::text);
    let mut close = false;
    let popup = egui::Popup::new(
        egui::Id::new("agent-chat-message-menu"),
        ui.ctx().clone(),
        menu.at,
        ui.layer_id(),
    )
    .kind(egui::PopupKind::Menu)
    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    .layout(egui::Layout::top_down_justified(egui::Align::Min))
    .frame(crate::components::controls::menu_frame_in(ui.style()))
    .width(MENU_WIDTH);
    if let Some(response) = popup.show(|ui| {
        if controls::menu_row(ui, "Copy", "", selected.is_some(), false, 0.0) {
            if let Some(text) = selected.clone() {
                acts.push(Act::Copy(text));
            }
            close = true;
        }
        if controls::menu_row(ui, "Copy Message", "", source.is_some(), false, 0.0) {
            if let Some(text) = source.clone() {
                acts.push(Act::Copy(text));
            }
            close = true;
        }
        if controls::menu_row(ui, "Select All", "", true, false, 0.0) {
            acts.push(Act::SelectAll(menu.message, menu.key.clone()));
            close = true;
        }
    }) {
        close |= response.response.should_close();
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        parts.state.menu = None;
    }
    acts
}

/// The header: a round history button, the conversation's name centred, and a round new-conversation
/// button, which is the design's `header` (`task-2235`).
///
/// **The model selector is not here any more.** It moved into the Chat settings dialog the gear opens,
/// as a pill switch. The history button stays pressed in, with its mark in sky, while the history is
/// open. Everything is sized by the pane's zoom.
fn header(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    // **A mirror's header is its title and nothing else** (`task-2261`): its conversation is the one the program
    // behind it is having, so there is no other to open and no new one to start.
    if let Some(mirror) = parts.mirror {
        let painter = ui.painter_at(area.intersect(ui.clip_rect()));
        let style = rux::Style::sans(14.0 * scale).semibold();
        let ink = crate::theme::rux_theme().ink.i900;
        let galley = rux::text::elided(&painter, style, &mirror.title, ink, area.width());
        let at = Pos2::new(area.center().x - galley.size().x / 2.0, area.center().y);
        rux::text::draw_left_capitals(&painter, at, galley, style, ink);
        return acts;
    }
    let button = HEADER * scale;
    let gear_at = Rect::from_min_size(area.min, Vec2::splat(button));
    let history = gear_at.translate(Vec2::new(button + 8.0 * scale, 0.0));
    let new =
        Rect::from_min_size(Pos2::new(area.right() - button, area.top()), Vec2::splat(button));
    let open = parts.state.history_open;
    let settings_open = parts.state.settings_open;
    let (gear_pressed, history_pressed, new_pressed) =
        kit::layer(parts.state, look, ui, "header", area, kit::SMALL_REACH, |rux| {
            let gear_pressed =
                rux::components::RoundButton::mark(rux::Icon::Settings, 15.0, "Chat settings")
                    .on(settings_open)
                    .show(rux, gear_at)
                    .clicked();
            let history_pressed =
                rux::components::RoundButton::mark(rux::Icon::Clock, 20.0, "Conversations")
                    .on(open)
                    .show(rux, history)
                    .clicked();
            let new_pressed =
                rux::components::RoundButton::mark(rux::Icon::Plus, 15.0, "New Conversation")
                    .show(rux, new)
                    .clicked();
            (gear_pressed, history_pressed, new_pressed)
        });
    if gear_pressed {
        acts.push(Act::ShowSettings(!settings_open));
    }
    if history_pressed {
        acts.push(Act::ShowHistory(!open));
    }
    if new_pressed {
        acts.push(Act::New);
    }
    // **One line, centred, cut with an ellipsis** before it reaches either button: `font-size: 14px;
    // font-weight: 600; gap: 12px`.
    let room = Rect::from_min_max(
        Pos2::new(history.right() + 12.0 * scale, area.top()),
        Pos2::new(area.right() - (history.right() - area.left()) - 12.0 * scale, area.bottom()),
    );
    if room.width() > 8.0 {
        let painter = ui.painter_at(room.intersect(ui.clip_rect()));
        let style = rux::Style::sans(14.0 * scale).semibold();
        let ink = crate::theme::rux_theme().ink.i900;
        let name = parts.session.chat.display_name();
        let galley = rux::text::elided(&painter, style, name, ink, room.width());
        let at = Pos2::new(room.center().x - galley.size().x / 2.0, room.center().y);
        rux::text::draw_left_capitals(&painter, at, galley, style, ink);
        let _ = painter;
    }
    acts
}

/// The conversation: every message, scrolled, with the empty state when there is nothing.
fn conversation(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    // Copied out of the parts so the conversation can be read while the little the drawing remembers
    // is written into. Both are borrows of different fields, which is what makes this legal at all.
    let session: &unluminous_chat::Session = parts.session;
    // Asked for once and then cleared, which is what `reveal_caret` does: a jump that ran on every
    // frame would make the conversation impossible to scroll at all.
    let jump = std::mem::take(&mut parts.state.jump_to_bottom);
    // A selection being dragged out holds the conversation still, which the words of each message set again
    // while the button is down on them.
    let selecting = std::mem::take(&mut parts.state.selecting);
    // Where the list a wheel belongs to is, for the reason `PaneState::list_rect` gives.
    parts.state.list_rect = Some(area);
    let wheel = parts.state.wheel.take();
    if session.chat.messages.is_empty() && parts.queued.is_empty() {
        parts.state.scrolled = 0.0;
        parts.state.scrollable = 0.0;
        // A mirror's welcome would list the side panel's own conversations, which are not this one.
        if let Some(mirror) = parts.mirror {
            let painter = ui.painter_at(area.intersect(ui.clip_rect()));
            let ink = crate::theme::rux_theme().ink.i400;
            let galley = rux::text::wrapped(
                &painter,
                rux::Style::sans(12.5 * look.scale()).leading(1.5),
                &mirror.empty,
                ink,
                (area.width() - SIDE * 2.0 * look.scale()).max(40.0),
            );
            let at = Pos2::new(
                area.center().x - galley.size().x / 2.0,
                area.center().y - galley.size().y / 2.0,
            );
            painter.galley(at, galley, ink);
            return Vec::new();
        }
        return welcome::show(parts, ui, look, area);
    }
    let mut acts = Vec::new();
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(area));
    // Intersected rather than replaced, so a chat node scrolled half off the canvas does not draw its
    // transcript over whatever is beside the pane. See `agent_tasks::lanes::show`.
    body.set_clip_rect(area.intersect(ui.clip_rect()));
    // **The decoration is cut to the conversation, and it has to be.** A `Chrome` records absolute
    // rectangles into one canvas that covers the whole pane, so a bubble scrolled half out of view
    // recorded its whole surface and the canvas painted it over the header above. `egui`'s own clip
    // rectangle cannot reach the canvas; `Decor::Clip` is the one thing that can. Measured on a real
    // window: a message scrolled off the top was drawn across the pane's own name.
    //
    // Cut above and below only: the list is the pane's whole width since `task-2235`.
    look.chrome.clip(area, 0.0);
    let mut scroller = egui::ScrollArea::vertical()
        .id_salt("agent-chat-conversation")
        // **Stuck to the bottom while an answer is arriving, and unstuck the moment somebody scrolls
        // up** — which is `ChatPage.tsx`'s own `shouldAutoScroll` rule. egui's own stickiness does
        // exactly that: it follows while the view is already at the bottom and stops when it is not.
        //
        // **Not while words are being selected** (`task-2269`: *"if I try to highlight part of a message, more
        // text than what i've clicked and dragged on is selected."*). Following an answer as it arrives moved the
        // words up under the held pointer on every frame of the drag, so the selection grew by every line the
        // answer added. Held still, the drag selects what it crosses. The answer goes on arriving below, and the
        // conversation follows it again once somebody scrolls back to the bottom.
        .stick_to_bottom(!selecting)
        // Nothing is done about dragging the contents to scroll them, and that is deliberate:
        // `ScrollSource::drag` is `OnTouch` by default, so a drag with a pointer already selects
        // words rather than scrolling — which is what `task-2060` asks for — and forcing it off
        // would take scrolling away from a touch screen to fix something that is not broken there.
        .auto_shrink([false, false]);
    if jump && !selecting {
        // What stickiness will not do is go *back* to the bottom once somebody has scrolled away, and
        // sending, opening a conversation and starting a new one all have to.
        //
        // **A finite offset, not `f32::MAX`.** `task-1848` reported pressing Enter scrolling the
        // conversation to the *top*. `vertical_scroll_offset` is written straight into `state.offset.y`
        // before the pass and is only clamped against `max_offset` at the end of it, so for the whole of
        // the pass every piece of arithmetic that reads the offset — the bar's handle, the fade areas,
        // `paint_fade_areas_impl` — is working with 3.4e38. What it is asked for now is past the bottom of
        // the conversation as it was last frame and therefore lands at the bottom once clamped, while
        // being an ordinary number all the way through.
        //
        // `scrollable` is how far the conversation could be scrolled at the end of the previous frame,
        // and one pane's height past that is further than any single message can have added. Past
        // `scrolled` alone was not enough from near the top of a long conversation.
        let bottom = parts.state.scrollable.max(parts.state.scrolled).max(0.0);
        scroller = scroller.vertical_scroll_offset(bottom + area.height());
    } else if let Some(offset) = parts.state.scroll_to.take() {
        // A zoom moved everything, so the point that was under the pointer is put back under it. The same
        // one-shot shape, worked out by `AgentChat::zoomed`. `task-1771`.
        scroller = scroller.vertical_scroll_offset(offset.max(0.0));
    }
    let scrolled = scroller.show(&mut body, |ui| {
        // The wheel the window read over a canvas node, handed to `egui` the way a wheel it read itself
        // would have been. See `PaneState::wheel` for why it is a delta and not an offset, and
        // `ScrollAnimation::none` because a wheel moves the page now rather than gliding to it.
        if let Some(wheel) = wheel {
            ui.scroll_with_delta_animation(
                Vec2::new(0.0, wheel),
                egui::style::ScrollAnimation::none(),
            );
        }
        // **A selection dragged past the top or bottom of the conversation scrolls it** (`task-2375`), the way
        // the editing area and the Markdown preview do (`editor_view::drag_scroll`). Asked of the pointer and
        // of last frame's `selecting`, because the drag belongs to whichever block of words it began in.
        let by = crate::components::editor_view::held_drag_scroll(ui, area, selecting);
        if by != 0.0 {
            ui.scroll_with_delta_animation(
                Vec2::new(0.0, -by),
                egui::style::ScrollAnimation::none(),
            );
        }
        // The rows are inset by the pane's side padding inside a list as wide as the pane, so the shadows
        // of the bubbles and cards are not cut at the list's edge (`task-2235`).
        let side = SIDE * look.scale();
        let width = (area.width() - side * 2.0).max(40.0);
        // What counts as in view: the conversation's own rectangle and a screenful either side, so a row
        // scrolled into view has already been measured exactly.
        let near = ui.clip_rect().expand2(Vec2::new(0.0, area.height()));
        let started = std::time::Instant::now();
        let mut stale = false;
        // **A conversation shorter than the pane sits at its bottom**, next to the prompt, which is the
        // design's `justify-content: flex-end`. Measured from last frame's rows, so the room put above
        // them is never part of what it is worked out from.
        let spare = (area.height() - parts.state.rows_height).max(0.0);
        ui.add_space(spare);
        let rows_top = ui.cursor().top();
        ui.add_space(12.0 * look.scale());
        // The conversation, and then whatever was sent while this answer was arriving. A queued
        // question is **not** in the conversation — see `AgentChat::queued` for why — so it is drawn
        // after it, in the order it was sent, which is where it will be asked.
        let queued = parts.queued.iter().map(|one| (one, true));
        let messages = session.chat.messages.iter().map(|one| (one, false)).chain(queued);
        for row in rows_of(messages) {
            match row {
                Row::Said(one, waiting) => {
                    // **A row out of view is room of the height it was last measured at** (`task-2277`), so
                    // a frame costs the rows on the screen rather than the whole history. See
                    // `RowHeight` for the report this answers.
                    let signature = said_signature(one, waiting, parts.state, look);
                    let kept = parts.state.row_heights.get(&one.id).copied();
                    let guess = || guess_said_height(one, width, look);
                    let top = ui.cursor().top();
                    let room =
                        room_without_measuring(kept, signature, guess, top, near, width, started);
                    if let Some((height, still_to_measure)) = room {
                        stale |= still_to_measure;
                        if height <= 0.0 {
                            continue;
                        }
                        // Space rather than a widget: a widget is bookkeeping egui does on every frame, and
                        // twenty thousand of them cost more than the frame is allowed. A widget is followed by
                        // the layout's item spacing and space is not, so that is added too, or every row left
                        // as space would move the rows after it up by that much.
                        ui.add_space(height + ui.spacing().item_spacing.y + GAP * look.scale());
                        continue;
                    }
                    // Worked out once and handed to the drawing, because the height has to be known
                    // before the rectangle can be allocated and running it twice built the message's
                    // text twice. See `message::Shape`.
                    let shape =
                        message::shape(one, parts.state, look, width, waiting, false, Some(ui));
                    parts.state.row_heights.insert(
                        one.id,
                        crate::services::agent_chat::RowHeight {
                            signature,
                            width,
                            height: shape.height,
                        },
                    );
                    if shape.height <= 0.0 {
                        continue;
                    }
                    let (slot, _) = ui.allocate_exact_size(
                        Vec2::new(area.width(), shape.height),
                        egui::Sense::hover(),
                    );
                    let rect = slot.shrink2(Vec2::new(side, 0.0));
                    // **Only what can be seen is drawn**, which is `task-1666`'s rule and, here, also
                    // what keeps the decoration's canvas the size of the pane: a bubble scrolled a
                    // thousand points away would otherwise record shadows a thousand points outside it.
                    if rect.intersects(ui.clip_rect()) {
                        acts.extend(message::show(one, shape, parts.state, ui, look, rect));
                    }
                }
                Row::Tools(tools) => {
                    // Remembered the same way as a message's row, under its first call's id.
                    let (key, signature) = message::run_signature(&tools, parts.state, look);
                    let kept = parts.state.run_heights.get(&key).copied();
                    let guess = || RUN_GUESS * look.scale();
                    let top = ui.cursor().top();
                    let room =
                        room_without_measuring(kept, signature, guess, top, near, width, started);
                    if let Some((height, still_to_measure)) = room {
                        stale |= still_to_measure;
                        // Space and the item spacing a widget would have had, as for a message's row.
                        ui.add_space(height + ui.spacing().item_spacing.y + GAP * look.scale());
                        continue;
                    }
                    let height = message::run_height(&tools, parts.state, look, width);
                    parts.state.run_heights.insert(
                        key,
                        crate::services::agent_chat::RowHeight { signature, width, height },
                    );
                    let (slot, _) = ui
                        .allocate_exact_size(Vec2::new(area.width(), height), egui::Sense::hover());
                    let rect = slot.shrink2(Vec2::new(side, 0.0));
                    if rect.intersects(ui.clip_rect()) {
                        acts.extend(message::run_show(&tools, parts.state, ui, look, rect));
                    }
                }
            }
            ui.add_space(GAP * look.scale());
        }
        // **`claude is thinking 0:04`** while a turn is on and nothing it said is arriving yet: the
        // design's thinking pill, its arc going round the avatar. Gone the moment words arrive.
        if let Some(started) = waiting_since(session) {
            let height = 42.0 * look.scale();
            let (slot, _) =
                ui.allocate_exact_size(Vec2::new(area.width(), height), egui::Sense::hover());
            let rect = slot.shrink2(Vec2::new(side, 0.0));
            let seconds = started.elapsed().as_secs();
            let time = format!("{}:{:02}", seconds / 60, seconds % 60);
            let words = match parts.state.speaker.is_empty() {
                true => "The agent is thinking".to_owned(),
                false => format!("{} is thinking", parts.state.speaker),
            };
            let agent = look.palette.agent;
            kit::layer(parts.state, look, ui, "thinking-now", rect, kit::SMALL_REACH, |rux| {
                let pill = rux::components::ThinkingPill::new(&words, &time, agent);
                let size = pill.measure(rux);
                pill.show(
                    rux,
                    Rect::from_min_size(rect.min, Vec2::new(size.x.min(rect.width()), size.y)),
                );
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            ui.add_space(GAP * look.scale());
        }
        // Rows still measured at an old width are measured on the next frame, a budget's worth at a time.
        if stale {
            ui.ctx().request_repaint();
        }
        ui.cursor().top() - rows_top
    });
    parts.state.rows_height = scrolled.inner;
    // **A jump that did not reach the bottom is asked for again on the next frame** (`task-2277`: *"when agent
    // chat loads for the first time, it should be scrolled down to the bottom so the last message is right above
    // the prompt input."*). The offset a jump asks for is worked out from how far the conversation could be
    // scrolled on the previous frame, and on the first frame a conversation is drawn there was no previous
    // frame: it was measured as nothing, so the jump went one pane down and stopped there. This frame measured
    // it, so the next one lands. A conversation still growing is followed by `stick_to_bottom` once there. Asked
    // again only when this frame measured more than the last one did, so it can never repeat for ever.
    let bottom = (scrolled.content_size.y - area.height()).max(0.0);
    let measured_more = parts.state.scrollable < bottom - 1.0;
    if jump && !selecting && measured_more && scrolled.state.offset.y < bottom - 1.0 {
        parts.state.jump_to_bottom = true;
        ui.ctx().request_repaint();
    }
    // The canvases of components that were not drawn this frame are given back. Once a frame, after
    // every row has had its turn, which is what `rux::RuxState::end_frame` asks for.
    if let Some(kept) = &parts.state.blocks_rux {
        kept.end_frame();
    }
    // Where the conversation was left, so a zoom can put it back where it was. See `PaneState::scrolled`.
    parts.state.scrolled = scrolled.state.offset.y;
    // And how far it could be scrolled, so `plugins view agent-chat` can answer whether it is at the
    // bottom. Never negative: a conversation shorter than the pane has nowhere to go.
    parts.state.scrollable = (scrolled.content_size.y - area.height()).max(0.0);
    look.chrome.unclip();
    acts
}

/// Whether a row out of view can be left as room this frame, and how tall that room is. `None` is a row to
/// measure now: one in view, or one whose turn it is while this frame's budget lasts.
///
/// The second half of the answer says the room is not the row's measured height at this width, so the
/// conversation asks for another frame to measure it. `kept` is how the row was last measured, whatever it held
/// then; `guess` is how tall a row never measured is taken to be until it is.
///
/// @param kept - the row as it was last measured, if it has been
/// @param signature - what the row holds now
/// @param guess - a rough height for a row never measured
/// @param top - where the row starts
/// @param near - the part of the conversation counted as in view
/// @param width - the width rows are measured at this frame
/// @param started - when this frame started measuring rows
fn room_without_measuring(
    kept: Option<crate::services::agent_chat::RowHeight>,
    signature: u64,
    guess: impl FnOnce() -> f32,
    top: f32,
    near: Rect,
    width: f32,
    started: std::time::Instant,
) -> Option<(f32, bool)> {
    let height = kept.map_or_else(guess, |kept| kept.height);
    if top < near.bottom() && top + height.max(1.0) > near.top() {
        return None;
    }
    let current =
        kept.filter(|kept| kept.signature == signature && (kept.width - width).abs() < 0.5);
    if let Some(kept) = current {
        return Some((kept.height, false));
    }
    match started.elapsed() > REMEASURE_BUDGET {
        true => Some((height, true)),
        false => None,
    }
}

/// How tall a message's row is taken to be before it has been measured: its lines at the width of the row, in
/// the size the words are set at, and the room round them. Only ever stands in for a row out of view, until the
/// budget reaches it.
fn guess_said_height(one: &unluminous_chat::Message, width: f32, look: &Look<'_>) -> f32 {
    let size = look.font_size * 0.9;
    let per_line = (width / (size * 0.55)).max(10.0);
    let lines: f32 = one
        .parts
        .iter()
        .flat_map(|part| part.text().lines())
        .map(|line| (line.chars().count() as f32 / per_line).ceil().max(1.0))
        .sum();
    lines * size * 1.5 + 56.0 * look.scale()
}

/// How tall a run of tool calls is taken to be before it has been measured: a folded card.
const RUN_GUESS: f32 = 56.0;

/// How long one frame may spend measuring rows out of view again after the conversation changed width.
///
/// A row in view is always measured, whatever this says. Four milliseconds is a quarter of a frame at
/// sixty a second, so a resize of a long conversation stays responsive and the rows above and below catch
/// up over the frames after it.
const REMEASURE_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);

/// A summary of what decides a message row's height, other than its width.
///
/// Lengths rather than the words, so it costs nothing to work out: a transcript only grows, so a message
/// whose words changed is a message whose length changed. What a person can open or close in a row, the
/// thinking and the components in it, can only change while the row is in view, where it is measured anyway.
fn said_signature(
    one: &unluminous_chat::Message,
    waiting: bool,
    state: &crate::services::agent_chat::PaneState,
    look: &Look<'_>,
) -> u64 {
    let mut signature = Signature::default();
    signature.add(one.id);
    signature.add(u64::from(waiting));
    signature.add(one.parts.len() as u64);
    signature.add(one.thinking.len() as u64);
    signature.add(one.tools.len() as u64);
    for part in &one.parts {
        match part {
            unluminous_chat::model::Part::Text(words) => signature.add(words.len() as u64),
            // A picture's height is known once it has been decoded, which happens as the row is measured.
            unluminous_chat::model::Part::Picture { bytes, .. } => {
                signature.add(bytes.len() as u64 ^ (state.picture_sizes.len() as u64) << 40)
            }
        }
    }
    signature.add(u64::from(one.finish.is_some()));
    signature.add(one.failure.as_ref().map_or(u64::MAX, |failure| failure.len() as u64));
    signature.add(one.compacted.unwrap_or(u64::MAX));
    signature.add(u64::from(state.opened_thinking.contains(&one.id)));
    signature.add(u64::from(look.scale().to_bits()) << 32 | u64::from(look.font_size.to_bits()));
    signature.finish()
}

/// A small running hash of a few numbers, which is all a row's signature is made of.
///
/// FNV-1a over whole numbers rather than `DefaultHasher`, whose SipHash is built to resist an attacker and
/// costs several times as much. The conversation works out one of these for every row on every frame, so the
/// difference is milliseconds a frame in a long one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Signature(u64);

impl Default for Signature {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Signature {
    /// Fold one more number in.
    pub(crate) fn add(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0x0000_0100_0000_01b3);
    }

    /// The signature so far.
    pub(crate) fn finish(self) -> u64 {
        self.0
    }
}

/// When the turn that is on started, while nothing it says is arriving: the last message is the
/// question, or an answer with no words yet and no tool still running.
fn waiting_since(session: &unluminous_chat::Session) -> Option<std::time::Instant> {
    if !session.is_busy() {
        return None;
    }
    let last = session
        .chat
        .messages
        .iter()
        .rev()
        .find(|message| message.role != unluminous_chat::Role::Tool)?;
    let quiet = match last.role {
        unluminous_chat::Role::User => true,
        _ => last.text().trim().is_empty() && !last.tools.iter().any(|tool| tool.is_running()),
    };
    quiet.then(|| session.turn_started()).flatten()
}

/// One row of the conversation: something said, or a run of tool calls between two things said.
#[derive(Debug)]
enum Row<'a> {
    /// A message, drawn without its tool calls, and whether it is a question waiting its turn.
    Said(&'a unluminous_chat::Message, bool),
    Tools(Vec<&'a unluminous_chat::model::ToolCall>),
}

/// The conversation as the rows it is drawn in.
///
/// `task-2193`: the tool calls an answer made are gathered into one run per gap between two things
/// said, however many rounds they took — a model that calls three tools, says nothing, calls four more
/// and then answers made seven blocks in three messages, and that is one run of seven. A message with
/// nothing in it but its calls is not a row of its own. A tool result is the copy that goes back up the
/// wire and is drawn inside the call it answers, so it is never a row.
fn rows_of<'a>(
    messages: impl Iterator<Item = (&'a unluminous_chat::Message, bool)>,
) -> Vec<Row<'a>> {
    use unluminous_chat::Role;
    let mut rows = Vec::new();
    let mut run: Vec<&unluminous_chat::model::ToolCall> = Vec::new();
    let flush = |run: &mut Vec<&'a unluminous_chat::model::ToolCall>, rows: &mut Vec<Row<'a>>| {
        if !run.is_empty() {
            rows.push(Row::Tools(std::mem::take(run)));
        }
    };
    for (one, waiting) in messages {
        if one.role == Role::Tool {
            continue;
        }
        let says_something = waiting
            || one.role != Role::Assistant
            // Asked of the parts one at a time, which is the same answer as asking the joined text and
            // allocates nothing: this runs for every message on every frame (`task-2277`).
            || one.parts.iter().any(|part| !part.text().trim().is_empty())
            || !one.thinking.is_empty()
            || one.failure.is_some()
            || one.compacted.is_some()
            || one
                .parts
                .iter()
                .any(|part| matches!(part, unluminous_chat::model::Part::Picture { .. }));
        if says_something {
            flush(&mut run, &mut rows);
            rows.push(Row::Said(one, waiting));
        }
        run.extend(one.tools.iter());
    }
    flush(&mut run, &mut rows);
    rows
}

/// The conversations kept, drawn over the conversation area.
fn history_list(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let session: &unluminous_chat::Session = parts.session;
    let history = parts.history;
    let mut acts = Vec::new();
    let scale = look.scale();
    parts.state.list_rect = Some(area);
    let put = parts.state.scroll_to.take();
    let wheel = parts.state.wheel.take();
    let painter = ui.painter_at(area);
    if history.is_empty() {
        controls::centred_line(
            &painter,
            area,
            area.top() + 20.0 * scale,
            "No conversations yet.",
            look.font_size * 0.85,
            look.palette.text_dim,
        );
    }
    // **Two lines a row**, `task-2219`: the name, and under it the agent, how many messages and how long
    // ago, which is what tells two conversations with similar names apart. The chosen row is a card, a
    // hovered row is a wash, and the cross that removes a conversation is drawn only on the row under the
    // pointer, because a column of crosses is a column of invitations to delete something.
    let title_size = look.font_size * 0.85;
    let detail_size = look.font_size * 0.72;
    let row = (title_size * 1.3 + detail_size * 1.35 + 16.0 * scale).max(look.row_height * scale);
    // The clock a test's window holds still, so `just now` stays `just now` however long the test takes
    // (`task-2364`); the real clock everywhere else.
    let now = crate::services::agent_tasks::clock::seconds_for_drawing();
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(area));
    body.set_clip_rect(area.intersect(ui.clip_rect()));
    let mut scroller =
        egui::ScrollArea::vertical().id_salt("agent-chat-history").auto_shrink([false, false]);
    if let Some(offset) = put {
        scroller = scroller.vertical_scroll_offset(offset.max(0.0));
    }
    let scrolled = scroller.show(&mut body, |ui| {
        if let Some(wheel) = wheel {
            ui.scroll_with_delta_animation(
                Vec2::new(0.0, wheel),
                egui::style::ScrollAnimation::none(),
            );
        }
        ui.add_space(4.0 * scale);
        for one in history {
            let (slot, _) = ui.allocate_exact_size(
                Vec2::new(area.width(), row + 4.0 * scale),
                egui::Sense::hover(),
            );
            if !slot.intersects(ui.clip_rect()) {
                continue;
            }
            let rect = Rect::from_min_size(slot.min, Vec2::new(slot.width(), row))
                .shrink2(Vec2::new(4.0 * scale, 0.0));
            let chosen = one.id == session.chat.id;
            let response = ui.interact(
                rect,
                ui.id().with(("agent-chat-history", &one.id)),
                egui::Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    format!("Conversation: {}", one.name),
                )
            });
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let painter = ui.painter_at(rect.expand(1.0));
            let corner = CornerRadius::same((8.0 * scale).round().clamp(0.0, 255.0) as u8);
            if chosen {
                painter.rect(
                    rect,
                    corner,
                    look.ground(look.palette.board_card),
                    Stroke::new(1.0, look.palette.divider),
                    egui::StrokeKind::Inside,
                );
                // A short bar of the accent against the card's left edge says which one is open.
                let bar = Rect::from_center_size(
                    Pos2::new(rect.left() + 1.5 * scale, rect.center().y),
                    Vec2::new(3.0 * scale, rect.height() * 0.46),
                );
                painter.rect_filled(bar, CornerRadius::same(2), look.palette.accent);
            } else if response.hovered() {
                painter.rect_filled(
                    rect,
                    corner,
                    crate::theme::color::hover_wash().gamma_multiply(0.05),
                );
            }
            let hovered = response.hovered()
                || ui.rect_contains_pointer(rect) && ui.ctx().pointer_hover_pos().is_some();
            let cross = Rect::from_center_size(
                Pos2::new(rect.right() - 14.0 * scale, rect.center().y),
                Vec2::splat(20.0 * scale),
            );
            let text_right = match hovered {
                true => cross.left() - 4.0 * scale,
                false => rect.right() - 10.0 * scale,
            };
            let left = rect.left() + 12.0 * scale;
            let clipped = painter
                .with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(text_right, rect.max.y)));
            let block = title_size * 1.3 + detail_size * 1.35;
            let top = rect.center().y - block / 2.0;
            clipped.text(
                Pos2::new(left, top),
                egui::Align2::LEFT_TOP,
                &one.name,
                egui::FontId::proportional(title_size),
                match chosen {
                    true => look.palette.text_strong,
                    false => look.palette.text,
                },
            );
            let messages = match one.messages {
                1 => "1 message".to_owned(),
                count => format!("{count} messages"),
            };
            let detail = format!(
                "{}  \u{00B7}  {}  \u{00B7}  {}",
                one.provider,
                messages,
                welcome::ago(one.changed, now)
            );
            clipped.text(
                Pos2::new(left, top + title_size * 1.3),
                egui::Align2::LEFT_TOP,
                detail,
                egui::FontId::proportional(detail_size),
                look.palette.text_faint,
            );
            if response.clicked() {
                acts.push(Act::Open(one.id.clone()));
            }
            if hovered
                && crate::components::controls::icon_button_at(
                    ui,
                    cross,
                    &format!("Remove conversation: {}", one.name),
                    icon::cross,
                    scale,
                )
            {
                acts.push(Act::Remove(one.id.clone()));
            }
        }
    });
    // Read back where the list ended up and how far it can go, which is the pair the wheel over a canvas
    // node is measured from. See `PaneState::scrolled`.
    parts.state.scrolled = scrolled.state.offset.y;
    parts.state.scrollable = (scrolled.content_size.y - area.height()).max(0.0);
    acts
}

/// Do what the drawing reported, and answer what the window has to do.
fn apply(chat: &mut AgentChat, acts: Vec<Act>) -> Vec<Request> {
    let mut requests = Vec::new();
    let mirror = chat.mirror.is_some();
    for act in acts {
        match act {
            // **A mirror has one conversation** (`task-2261`). The header draws no history and no new conversation
            // button, so those cannot arrive from it. A picture can, and since `task-3233` it is sent to the agent's
            // terminal as the path of a file holding it (`AgentChat::send_to_the_mirror`).
            Act::New
            | Act::Open(_)
            | Act::Remove(_)
            | Act::Choose(_)
            | Act::ShowHistory(_)
            | Act::Rerun(_)
                if mirror => {}
            Act::Send => {
                // **A notice rather than the status bar.** `task-1848` reported this as "nothing happens,
                // no error": every reason `send` refuses — nothing typed, no endpoint configured, a
                // program that is not installed, a key that is not set — went to the status bar, which is
                // a sentence in the smallest text at the far bottom edge of the window, replaced by
                // whatever was reported next. It is the one control on this pane and the person is looking
                // straight at it.
                if let Err(problem) = chat.send() {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Stop => chat.stop(),
            // A new conversation opens in a tab of its own, unless the tab showing is already an empty one
            // (`task-3233`).
            Act::New => {
                chat.ui.history_open = false;
                chat.new_conversation_in_a_tab();
            }
            Act::Dropped(path) => {
                // Same reason as `Act::Send`: a picture that could not be attached is a thing somebody
                // just did, and they are watching the pane rather than the status bar.
                if let Err(problem) = chat.attach(&path) {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Paste => requests.push(Request::ClipboardPicture {
                id: crate::services::agent_chat::CLIPBOARD.to_owned(),
            }),
            // A conversation already open in another tab is shown there rather than opened twice (`task-3233`).
            Act::Open(id) => {
                chat.ui.history_open = false;
                let opened = match chat.tab_with_the_conversation(&id) {
                    Some(index) => chat.show_tab(index),
                    None => chat.open_conversation(&id),
                };
                if let Err(problem) = opened {
                    requests.push(Request::Message(problem));
                }
            }
            Act::Remove(id) => {
                if let Err(problem) = chat.remove_conversation(&id) {
                    requests.push(Request::Message(problem));
                }
            }
            Act::ChooseFolder(folder) => {
                chat.configuration_mut().folder = folder;
                if let Err(problem) = chat.save_the_configuration() {
                    requests.push(Request::Message(problem));
                }
            }
            Act::PickFolder => requests.push(Request::PickFolder {
                id: format!("{}gear", crate::services::agent_chat::PICK_FOLDER),
                title: "The folder the agent starts in".to_owned(),
                start: chat.configuration().folder.clone(),
            }),
            // An empty conversation switches to the model at once; one that has started keeps its own, and
            // the dialog says so under the choice (`task-2340`).
            Act::Choose(name) => {
                if let Err(problem) = chat.choose_the_model(&name) {
                    requests.push(Request::Message(problem));
                }
            }
            Act::Detach(id) => chat.remove_attachment(id),
            Act::Copy(text) if !text.is_empty() => requests.push(Request::Copy(text)),
            Act::Copy(_) => {}
            Act::ShowHistory(open) => {
                chat.ui.history_open = open;
            }
            Act::ShowSettings(open) => {
                chat.ui.settings_open = open;
            }
            Act::Dictate => {
                let state = if chat.ui.voice.dictating { "off" } else { "on" };
                requests.push(crate::services::agent_chat::voice_request_into(
                    "dictate",
                    state,
                    chat.voice_into,
                ));
            }
            Act::MicrophoneButton(on) => {
                let mut arguments = serde_json::Map::new();
                arguments.insert("key".to_owned(), serde_json::json!("voice.button"));
                arguments.insert("value".to_owned(), serde_json::json!(on.to_string()));
                requests.push(Request::RunCommand {
                    id: format!("{}button", crate::services::agent_chat::VOICE),
                    command: "settings.set".to_owned(),
                    arguments,
                });
            }
            Act::Listen(on) => {
                requests.push(crate::services::agent_chat::voice_request(
                    "listen",
                    if on { "on" } else { "off" },
                ));
            }
            Act::ToggleTool(id) => match chat.ui.opened_tools.iter().position(|one| *one == id) {
                Some(at) => {
                    chat.ui.opened_tools.remove(at);
                }
                None => chat.ui.opened_tools.push(id),
            },
            Act::ToggleGroup(key) => {
                if !chat.ui.opened_groups.remove(&key) {
                    chat.ui.opened_groups.insert(key);
                }
            }
            Act::SelectAll(id, key) => chat.select_the_whole_block(id, &key),
            Act::SendWords(words) => {
                // Through the same path as typing and pressing send, so it queues behind an answer
                // that is still arriving and refuses with a notice when nothing can answer it.
                if let Err(problem) = chat.send_words(&words) {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Answer(question, choice) => {
                if let Err(problem) = chat.answer_the_agent(Some(&question), &choice) {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Mode(mode) => {
                if let Err(problem) = chat.mode_command(mode.as_deref().unwrap_or("follow")) {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Rerun(id) => {
                if let Err(problem) = chat.rerun(Some(id)) {
                    requests.push(Request::Notice {
                        text: problem,
                        kind: crate::components::toast::Kind::Problem,
                    });
                }
            }
            Act::Fill(words) => {
                chat.draft = words;
                chat.ui.focus_the_prompt = true;
            }
            Act::OpenFile(path, line) => match chat.open_a_file(&path, line) {
                Ok(asked) => requests.extend(asked),
                Err(problem) => requests.push(Request::Notice {
                    text: problem,
                    kind: crate::components::toast::Kind::Problem,
                }),
            },
            Act::ToggleThinking(id) => {
                match chat.ui.opened_thinking.iter().position(|one| *one == id) {
                    Some(at) => {
                        chat.ui.opened_thinking.remove(at);
                    }
                    None => chat.ui.opened_thinking.push(id),
                }
            }
        }
    }
    requests
}

/// Whether the composer was pasted into this frame.
///
/// Only while a field in this pane has the keyboard, so a paste meant for the editing area is not
/// taken.
///
/// **It is the key going back up that says so, and it took reading `egui-winit` to find out why.**
/// This used to watch for an *empty* `egui::Event::Paste`, on the reasoning that a picture is not text
/// and would therefore arrive as a paste with nothing in it. `egui-winit` does not do that. Its
/// `on_keyboard_input` recognises the paste chord, reads the clipboard's **text**, and pushes
/// `Event::Paste` only `if !contents.is_empty()` — then returns, so the `V` key press is swallowed as
/// well. With a picture on the clipboard `get_text()` fails outright and the frame carries **no event
/// at all**. So the condition that was being watched for could never once have happened, and pasting a
/// picture into this pane has never worked. `task-1771`.
///
/// The `return` is only taken while the key is **down**. The release comes back through the ordinary
/// path as `Event::Key { key: V, pressed: false, modifiers }`, with the modifier still held, which is
/// the one report of the chord that reaches Unluminous. Asking the window for a picture on the way up is a
/// keystroke late and nobody can tell; a clipboard with no picture on it answers `None` and nothing
/// happens, which is what makes it safe to ask after an ordinary text paste as well.
fn pasting(ui: &egui::Ui, in_the_composer: bool) -> bool {
    // **This pane's own field, not any field.** `text_box_has_the_keyboard` answers whether *some* box in
    // the window has the keys, and with this pane showing beside a focused explorer filter that was enough
    // to attach the clipboard's picture to a conversation nobody was typing into. The composer says whether
    // it has them — see `agent_chat::PaneState::prompt_focused`.
    if !in_the_composer {
        return false;
    }
    ui.ctx().input(|input| is_a_paste_chord(&input.events))
}

/// Whether this frame's events carry the paste chord as Unluminous can actually see it.
///
/// Its own function so a test can hold the two event shapes side by side: the one that was being
/// watched for and never arrives, and the one that does.
pub(crate) fn is_a_paste_chord(events: &[egui::Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key { key: egui::Key::V, pressed: false, modifiers, .. }
                if modifiers.command
        )
    })
}

/// Whether a file the window manager dropped belongs to the pane at `area`.
///
/// `None` means the platform reported no pointer through the drag, which Windows does not: a file is
/// carried over a window through OLE and no cursor movement is sent at all, so `egui` can still be
/// holding a position from before the drag started. The system is asked first, and a drop that still
/// cannot be placed belongs here rather than nowhere.
fn belongs_here(pointer: Option<Pos2>, area: Rect) -> bool {
    pointer.is_none_or(|at| area.contains(at))
}

/// Every picture the window manager dropped on this pane this frame.
///
/// `egui` collects what was dropped and hands over a path; a file that is not a picture is left
/// alone rather than refused, because a drag that landed on the wrong pane should do nothing rather
/// than say something.
///
/// **`area` is the pane's own rectangle, taken before anything was drawn in it.** It used to ask the `Ui`
/// for what was left, which is a different rectangle by the time the composer has been laid out.
///
/// **A drop with no pointer is this pane's.** Windows carries a file over a window through OLE, which
/// reports no cursor movement at all, so `egui` can be holding a position from before the drag began — and
/// gating on it silently threw the picture away. The folder pane reads `dropped_files` too since
/// `task-2194`, which is why the system is asked where the pointer is before this falls back.
///
/// **`hover_pos` alone, and not `latest_pos` behind it.** The zoom asks for both because a wheel event
/// arrives with no pointer at all and the *last place it was seen* is still the honest answer. A drop is the
/// opposite case: `latest_pos` during an OLE drag is a position from before the drag began, so falling back
/// to it is falling back to a stale answer that reads as a confident one — which threw the picture away
/// exactly where this was meant to stop it. Found by the `task-1771` review.
fn dropped_pictures(ui: &egui::Ui, area: Rect) -> Vec<std::path::PathBuf> {
    // **Asked of the system first** (`task-2194`), which knows where the pointer is during a drop when
    // egui does not. Since the folder pane takes dropped files as well, a drop nobody could place would
    // otherwise be attached here and copied into a folder there at once.
    let pointer = crate::services::system_files::pointer(ui.ctx())
        .or_else(|| ui.ctx().input(|input| input.pointer.hover_pos()));
    if !belongs_here(pointer, area) {
        return Vec::new();
    }
    ui.ctx().input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|dropped| dropped.path().to_path_buf())
            .filter(|path| {
                matches!(
                    path.extension()
                        .and_then(|kind| kind.to_str())
                        .map(str::to_lowercase)
                        .as_deref(),
                    Some("png" | "jpg" | "jpeg" | "gif" | "webp")
                )
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `task-2193`: the calls between two things said are one run, however many rounds they took, and a
    /// message that is nothing but calls is not a row of its own.
    #[test]
    fn the_tool_calls_between_two_things_said_are_one_run() {
        use unluminous_chat::model::{Message, ToolCall};
        use unluminous_chat::Role;
        let question = Message::said(1, Role::User, "Make three tickets");
        let mut first = Message::said(2, Role::Assistant, "Reading the board first.");
        first.tools.push(ToolCall::new("a", "unluminous_plugins", "{}"));
        first.tools.push(ToolCall::new("b", "unluminous_plugins", "{}"));
        let result = Message::said(3, Role::Tool, "{}");
        let mut quiet = Message::new(4, Role::Assistant);
        quiet.tools.push(ToolCall::new("c", "unluminous_editor", "{}"));
        let answer = Message::said(5, Role::Assistant, "Done: task-1, task-2 and task-3.");
        let messages = [&question, &first, &result, &quiet, &answer];
        let rows = rows_of(messages.iter().map(|one| (*one, false)));
        let shape: Vec<String> = rows
            .iter()
            .map(|row| match row {
                Row::Said(one, _) => format!("said {}", one.id),
                Row::Tools(tools) => format!(
                    "run {}",
                    tools.iter().map(|tool| tool.id.as_str()).collect::<Vec<_>>().join("")
                ),
            })
            .collect();
        assert_eq!(shape, vec!["said 1", "said 2", "run abc", "said 5"]);
    }

    /// `task-1771`: pasting a picture into the composer had never worked, and this is why.
    #[test]
    fn a_paste_is_seen_on_the_key_going_up_and_never_as_an_empty_paste_event() {
        let chord = |pressed: bool, command: bool| egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers { command, ..Default::default() },
        };
        // What this used to watch for. `egui-winit` pushes `Event::Paste` only when the clipboard held
        // **text**, so with a picture on it the frame carries nothing at all — and the condition below is
        // one no window ever satisfies.
        assert!(!is_a_paste_chord(&[egui::Event::Paste(String::new())]));
        // The press is swallowed by the same early return that reads the clipboard.
        assert!(!is_a_paste_chord(&[chord(true, true)]));
        // The release is not, and the modifier is still down on it. This is the one report that arrives.
        assert!(is_a_paste_chord(&[chord(false, true)]));
        // A `V` with nothing held is a letter somebody typed.
        assert!(!is_a_paste_chord(&[chord(false, false)]));
    }

    /// A drop the platform cannot place is this pane's, because nothing else in Unluminous wants one.
    #[test]
    fn a_drop_with_no_pointer_still_lands_on_the_pane() {
        let area = Rect::from_min_size(Pos2::new(100.0, 40.0), Vec2::new(400.0, 600.0));
        assert!(belongs_here(Some(Pos2::new(200.0, 300.0)), area), "over the pane");
        assert!(!belongs_here(Some(Pos2::new(20.0, 300.0)), area), "over something else");
        // Windows carries a file through OLE and sends no cursor movement, so the last position `egui`
        // holds can be from before the drag began. Refusing there threw the picture away silently.
        assert!(belongs_here(None, area), "nowhere in particular");
    }
}
