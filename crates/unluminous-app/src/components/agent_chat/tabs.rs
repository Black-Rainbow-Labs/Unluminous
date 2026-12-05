//! Agent Chat's tabs (`task-3233`), drawn in the pane's own header beside its close cross and in the shape of the
//! file tabs (`task-3245`).
//!
//! `task-3245`: *"We want the tabs to be up in the "Agent-Chat" area with the x, and look similar to how our file
//! tabs look."* The window draws a pane's header and asks the provider to draw into the room between its left edge
//! and the cross (`UiProvider::header`), so the tabs take the place of the pane's name. A tab is the chat's mark,
//! the conversation's name and a cross, on the toolbar's ground; the tab showing is the file tabs' pill with the
//! accent line along its bottom edge, and a tab under the pointer is washed. A `New chat tab` plus follows the last
//! tab. Under glass a tab is the file tabs' rounded piece of glass (`file_tabs::glass_tab`).
//!
//! A press shows a tab, a drag along the strip moves it, a double press renames it, a middle press closes it, and
//! a right press opens its menu: `Rename`, `Close`, `Close Other Tabs` and `Send to Realm`, whose submenu lists the
//! realms open in the window. The part of the header no tab wants is still the pane's drag handle, because the
//! window adds the handle before it asks the provider to draw.
//!
//! **What gives way when the header is narrow**: each name is cut shorter, down to a few letters, and a tab that
//! still does not fit is left off the strip. The tab showing is always drawn, and `plugins run agent-chat tabs`
//! lists every one.

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

use crate::components::controls;
use crate::components::controls::{TextBoxes, WithHint};
use crate::services::agent_chat::{AgentChat, TabView};
use crate::services::plugin_ui::{Look, Request};
use crate::theme::color;
use crate::theme::crisp::CrispPainter;

/// The room either side of a tab's contents, and between two tabs: the file tabs' own.
const PADDING: f32 = 10.0;
const GAP: f32 = 2.0;
/// The accent line under the tab showing.
const UNDERLINE: f32 = 2.0;
/// The widest a tab's name is drawn before it is cut short.
const LONGEST_NAME: f32 = 150.0;
/// The shortest a name is cut to before a tab is left off instead.
const SHORTEST_NAME: f32 = 40.0;
/// The `New chat tab` button, and the gap before it.
const NEW_TAB: f32 = 22.0;
const NEW_TAB_GAP: f32 = 4.0;
/// The tab menu's width.
const MENU_WIDTH: f32 = 200.0;
/// The size the words are set in, which is the file tabs'.
const WORDS: f32 = 12.0;

/// What a press on the strip asks for, applied once the strip has been drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Show(usize),
    Close(usize),
    CloseOthers(usize),
    New,
    Move(usize, usize),
    StartRenaming(usize),
    Rename(usize, String),
    StopRenaming,
    Menu(usize, Pos2),
    CloseMenu,
    /// Send the tab to the realm with this name.
    SendToRealm(usize, String),
}

/// One tab, measured before anything is drawn.
struct Tab {
    index: usize,
    title: String,
    ticket: bool,
    busy: bool,
    width: f32,
}

/// Draw the tabs into `room`, which is the part of the pane's header between its left edge and its close cross,
/// and apply what was pressed. Answers what the window has to do.
/// @param chat - the side pane's chat
/// @param ui - the header's `Ui`, clipped to `room`
/// @param look - the pane's look, whose zoom the header does not follow
/// @param room - where the tabs may go
pub fn show(chat: &mut AgentChat, ui: &mut egui::Ui, look: &Look<'_>, room: Rect) -> Vec<Request> {
    let _ = look;
    if room.width() < 60.0 {
        return Vec::new();
    }
    let views = chat.tab_views();
    let mut acts = the_strip(chat, &views, ui, room);
    acts.extend(renaming(chat, ui));
    acts.extend(menu(chat, &views, ui));
    apply(chat, acts)
}

/// How wide a tab is with its name cut to `longest`: the mark, the gap after it, the name, the gap before the
/// cross, and the cross, which is the file tabs' own measure (`file_tabs::tab_width`).
fn tab_width(words: f32) -> f32 {
    PADDING + 8.0 + 8.0 + words + 8.0 + 14.0 + PADDING
}

/// Which tabs are drawn and how wide each is, so that they and the plus fit in `room`.
fn lay_out(painter: &egui::Painter, views: &[TabView], room: f32) -> Vec<Tab> {
    let font = egui::FontId::proportional(WORDS);
    let measured: Vec<f32> = views
        .iter()
        .map(|view| {
            painter
                .crisp_layout_no_wrap(view.name.clone(), font.clone(), color::text_control())
                .size()
                .x
        })
        .collect();
    let space = room - NEW_TAB - NEW_TAB_GAP * 2.0;
    let measure = |longest: f32| -> Vec<Tab> {
        views
            .iter()
            .zip(&measured)
            .map(|(view, words)| Tab {
                index: view.index,
                title: view.name.clone(),
                ticket: view.ticket.is_some(),
                busy: view.busy,
                width: tab_width(words.min(longest)),
            })
            .collect()
    };
    let total = |tabs: &[Tab]| -> f32 {
        tabs.iter().map(|tab| tab.width).sum::<f32>() + GAP * tabs.len().saturating_sub(1) as f32
    };
    let mut longest = LONGEST_NAME;
    let mut tabs = measure(longest);
    while total(&tabs) > space && longest > SHORTEST_NAME {
        longest -= 10.0;
        tabs = measure(longest);
    }
    let showing = views.iter().position(|view| view.showing).unwrap_or(0);
    while total(&tabs) > space && tabs.len() > 1 {
        match tabs.iter().rposition(|tab| tab.index != showing) {
            Some(at) => {
                tabs.remove(at);
            }
            None => break,
        }
    }
    tabs
}

/// Where a tab carried along the strip lands: after every tab whose middle the pointer has passed, which is the
/// file tabs' own rule (`file_tabs::Strip::position_at`).
/// @param middles - each drawn tab's index and middle, left to right
/// @param pointer - where the pointer is along the strip
/// @param from - the tab being carried
pub fn landing(middles: &[(usize, f32)], pointer: f32, from: usize) -> usize {
    let passed: Vec<usize> =
        middles.iter().filter(|(_, middle)| pointer > *middle).map(|(index, _)| *index).collect();
    match passed.last() {
        None => middles.first().map(|(index, _)| *index).unwrap_or(0),
        Some(last) if *last < from => last + 1,
        Some(last) => *last,
    }
}

/// The tabs and the `New chat tab` plus after them.
fn the_strip(chat: &mut AgentChat, views: &[TabView], ui: &mut egui::Ui, room: Rect) -> Vec<Act> {
    let mut acts = Vec::new();
    let renaming = chat.strip.renaming.as_ref().map(|(index, _)| *index);
    let tabs = lay_out(ui.painter(), views, room.width());
    let mut x = room.left();
    let placed: Vec<(Tab, Rect)> = tabs
        .into_iter()
        .map(|tab| {
            let rect =
                Rect::from_min_size(Pos2::new(x, room.top()), Vec2::new(tab.width, room.height()));
            x = rect.right() + GAP;
            (tab, rect)
        })
        .collect();
    let middles: Vec<(usize, f32)> =
        placed.iter().map(|(tab, rect)| (tab.index, rect.center().x)).collect();
    for (tab, rect) in &placed {
        let on = views.get(tab.index).is_some_and(|view| view.showing);
        let id = views.get(tab.index).map(|view| view.id).unwrap_or_default();
        acts.extend(one_tab(
            ui,
            tab,
            *rect,
            on,
            id,
            renaming == Some(tab.index),
            &placed,
            &middles,
        ));
    }
    let after = placed.last().map(|(_, rect)| rect.right()).unwrap_or(room.left());
    let new = Rect::from_center_size(
        Pos2::new(after + NEW_TAB_GAP + NEW_TAB / 2.0, room.center().y),
        Vec2::splat(NEW_TAB),
    );
    if new_tab_button(ui, new) {
        acts.push(Act::New);
    }
    chat.strip.places = placed.iter().map(|(tab, rect)| (tab.index, *rect)).collect();
    acts
}

/// The `New chat tab` plus: a mark in the quiet ink, washed under the pointer, with the hand cursor.
fn new_tab_button(ui: &mut egui::Ui, rect: Rect) -> bool {
    let response = ui
        .interact(rect, ui.id().with("agent-chat-new-tab"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .with_hint("New chat tab");
    if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), color::control());
    }
    let ink = match response.hovered() {
        true => color::text_strong(),
        false => color::text_dim(),
    };
    crate::theme::icon::plus(ui.painter(), rect.center(), ink);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New chat tab"));
    response.clicked()
}

/// One tab: its ground, the chat's mark (the board's for a ticket), its name and its cross, and what was pressed.
#[allow(clippy::too_many_arguments)]
fn one_tab(
    ui: &mut egui::Ui,
    tab: &Tab,
    rect: Rect,
    on: bool,
    id: u64,
    renaming: bool,
    placed: &[(Tab, Rect)],
    middles: &[(usize, f32)],
) -> Vec<Act> {
    let mut acts = Vec::new();
    let response = ui.interact(rect, ui.id().with(("agent-chat-tab", id)), Sense::click_and_drag());
    let pointed = response.contains_pointer();
    let painter = ui.painter().clone();
    if crate::theme::is_glass() {
        crate::components::file_tabs::glass_tab(
            &painter,
            rect,
            on,
            true,
            pointed || response.dragged(),
        );
    } else if on {
        controls::pill(&painter, rect, 0);
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left(), rect.bottom() - UNDERLINE),
                Vec2::new(rect.width(), UNDERLINE),
            ),
            CornerRadius::ZERO,
            color::accent(),
        );
    } else if pointed {
        painter.rect_filled(rect, CornerRadius::ZERO, color::control());
    }
    if pointed && !response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(3),
            Stroke::new(1.0, color::accent()),
            egui::StrokeKind::Inside,
        );
    }
    // A tab whose agent is answering has its mark in the accent, so a turn running in a tab nobody is looking at
    // can be seen.
    let ink = match on {
        true => color::text_strong(),
        false => color::text_control(),
    };
    let mark_ink = if tab.busy { color::accent() } else { ink };
    let mark = Pos2::new(rect.left() + PADDING + 4.0, rect.center().y);
    match tab.ticket {
        true => {
            crate::theme::icon::scaled(&painter, mark, mark_ink, 0.85, crate::theme::icon::board)
        }
        false => {
            crate::theme::icon::scaled(&painter, mark, mark_ink, 0.85, crate::theme::icon::chat)
        }
    }
    if !renaming {
        let font = egui::FontId::proportional(WORDS);
        let room = rect.width() - (PADDING + 16.0) - (8.0 + 14.0 + PADDING);
        let top = crate::theme::crisp::top_centring_capitals(&painter, &font, rect.center().y);
        let shown = cut_to(&painter, &tab.title, &font, room);
        let galley = painter.crisp_layout_no_wrap(shown, font, ink);
        painter.crisp_galley(Pos2::new(rect.left() + PADDING + 16.0, top), galley, ink);
    }
    // Named `Agent chat tab: …`, because the history list names a row for every conversation, the ticket modal has
    // a `Chat tab`, and two controls must not share a name.
    let named = format!("Agent chat tab: {}", tab.title);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, named.clone())
    });
    if response.double_clicked() {
        acts.push(Act::StartRenaming(tab.index));
    } else if response.clicked() && !on {
        acts.push(Act::Show(tab.index));
    }
    if response.middle_clicked() {
        acts.push(Act::Close(tab.index));
    }
    if response.secondary_clicked() {
        if let Some(at) = response.interact_pointer_pos().or_else(|| response.hover_pos()) {
            acts.push(Act::Menu(tab.index, at));
        }
    }
    if response.dragged() {
        if let Some(at) = response.interact_pointer_pos() {
            let to = landing(middles, at.x, tab.index);
            if let Some(mark) =
                placed.iter().find(|(one, _)| one.index == to).map(|(_, rect)| *rect)
            {
                let x = match to > tab.index {
                    true => mark.right() + GAP / 2.0,
                    false => mark.left() - GAP / 2.0,
                };
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(x - 1.0, mark.top() + 3.0),
                        Vec2::new(2.0, mark.height() - 6.0),
                    ),
                    CornerRadius::same(1),
                    color::accent(),
                );
            }
        }
    }
    if response.drag_stopped() {
        if let Some(at) = response.interact_pointer_pos() {
            let to = landing(middles, at.x, tab.index);
            if to != tab.index {
                acts.push(Act::Move(tab.index, to));
            }
        }
    }
    // The cross is added after the tab, so it takes the press over the tab under it.
    let cross = Rect::from_center_size(
        Pos2::new(rect.right() - PADDING - 5.0, rect.center().y),
        Vec2::splat(16.0),
    );
    let close = ui.interact(cross, ui.id().with(("agent-chat-tab-close", id)), Sense::click());
    if close.hovered() {
        painter.rect_filled(cross, CornerRadius::same(3), color::control());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let cross_ink = match close.hovered() {
        true => color::text_strong(),
        false => color::text_dim(),
    };
    crate::theme::icon::cross(&painter, cross.center(), cross_ink);
    let named = format!("Close agent chat tab: {}", tab.title);
    close.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, named.clone()));
    if close.clicked() {
        acts.push(Act::Close(tab.index));
    }
    acts
}

/// `name` as it fits in `room` points: whole, or cut at the last character that leaves room for an ellipsis.
fn cut_to(painter: &egui::Painter, name: &str, font: &egui::FontId, room: f32) -> String {
    let width = |text: &str| {
        painter.crisp_layout_no_wrap(text.to_owned(), font.clone(), color::text_control()).size().x
    };
    if width(name) <= room {
        return name.to_owned();
    }
    let cut = |characters: usize| {
        let end = name.char_indices().nth(characters).map_or(name.len(), |(at, _)| at);
        format!("{}\u{2026}", name[..end].trim_end())
    };
    let (mut fits, mut too_long) = (0usize, name.chars().count());
    while fits < too_long {
        let middle = (fits + too_long).div_ceil(2);
        match width(&cut(middle)) <= room {
            true => fits = middle,
            false => too_long = middle - 1,
        }
    }
    cut(fits)
}

/// The box a tab's name is typed into while it is renamed, over the tab's name.
fn renaming(chat: &mut AgentChat, ui: &mut egui::Ui) -> Vec<Act> {
    let Some((index, mut name)) = chat.strip.renaming.clone() else {
        return Vec::new();
    };
    let rect = chat.strip.places.iter().find(|(one, _)| *one == index).map(|(_, rect)| *rect);
    let Some(rect) = rect else {
        return vec![Act::StopRenaming];
    };
    let words = Rect::from_min_max(
        Pos2::new(rect.left() + PADDING + 16.0, rect.top() + 6.0),
        Pos2::new(rect.right() - PADDING - 14.0, rect.bottom() - 6.0),
    );
    let id = ui.id().with(("agent-chat-tab-rename", index));
    let font = egui::FontId::proportional(WORDS);
    let response = ui.text_box_at(
        words,
        egui::TextEdit::singleline(&mut name)
            .id(id)
            .font(font)
            .frame(egui::Frame::NONE)
            .desired_width(words.width()),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Chat tab name")
    });
    if !chat.strip.rename_focused {
        response.request_focus();
        chat.strip.rename_focused = true;
    }
    let (enter, escape) = ui
        .input(|input| (input.key_pressed(egui::Key::Enter), input.key_pressed(egui::Key::Escape)));
    if escape {
        return vec![Act::StopRenaming];
    }
    if enter || (response.lost_focus() && chat.strip.rename_focused) {
        return vec![Act::Rename(index, name)];
    }
    chat.strip.renaming = Some((index, name));
    Vec::new()
}

/// A tab's right click menu: `Rename`, `Close`, `Close Other Tabs`, and `Send to Realm` with the open realms.
fn menu(chat: &mut AgentChat, views: &[TabView], ui: &mut egui::Ui) -> Vec<Act> {
    let Some((index, at)) = chat.strip.menu else {
        return Vec::new();
    };
    let Some(view) = views.get(index) else {
        return vec![Act::CloseMenu];
    };
    let mut acts = Vec::new();
    let mut close = false;
    let realms = chat.realms.clone();
    let a_ticket = view.ticket.is_some();
    let popup =
        egui::Popup::new(egui::Id::new("agent-chat-tab-menu"), ui.ctx().clone(), at, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .frame(controls::menu_frame_in(ui.style()))
            .width(MENU_WIDTH);
    if let Some(response) = popup.show(|ui| {
        if controls::menu_row(ui, "Rename", "", true, false, 0.0) {
            acts.push(Act::StartRenaming(index));
            close = true;
        }
        if controls::menu_row(ui, "Close", "", true, false, 0.0) {
            acts.push(Act::Close(index));
            close = true;
        }
        if controls::menu_row(ui, "Close Other Tabs", "", views.len() > 1, false, 0.0) {
            acts.push(Act::CloseOthers(index));
            close = true;
        }
        ui.separator();
        // **A ticket's tab cannot be sent**: a chat node holds a conversation of its own, and a ticket's is the
        // agent's in its terminal. Dimmed rather than left out, so it is plain why.
        let enabled = !a_ticket && !realms.is_empty();
        ui.add_enabled_ui(enabled, |ui| {
            ui.menu_button("Send to Realm", |ui| {
                for realm in &realms {
                    if controls::menu_row(ui, realm, "", true, false, 0.0) {
                        acts.push(Act::SendToRealm(index, realm.clone()));
                        close = true;
                    }
                }
            })
            .response
            .on_disabled_hover_text(match a_ticket {
                true => "A ticket's conversation stays with the ticket.",
                false => "There is no realm open: show the Realm panel first.",
            });
        });
    }) {
        close |= response.response.should_close();
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        acts.push(Act::CloseMenu);
    }
    acts
}

/// Do what the strip reported, and answer what the window has to do.
fn apply(chat: &mut AgentChat, acts: Vec<Act>) -> Vec<Request> {
    let mut requests = Vec::new();
    let said = |result: Result<(), String>, requests: &mut Vec<Request>| {
        if let Err(problem) = result {
            requests.push(Request::Notice {
                text: problem,
                kind: crate::components::toast::Kind::Problem,
            });
        }
    };
    for act in acts {
        match act {
            Act::Show(index) => said(chat.show_tab(index), &mut requests),
            Act::Close(index) => said(chat.close_tab(index).map(|_| ()), &mut requests),
            Act::CloseOthers(index) => {
                said(chat.close_the_other_tabs(index).map(|_| ()), &mut requests)
            }
            Act::New => {
                chat.new_tab();
            }
            Act::Move(from, to) => said(chat.move_tab(from, to), &mut requests),
            Act::StartRenaming(index) => {
                let name =
                    chat.tab_views().get(index).map(|view| view.name.clone()).unwrap_or_default();
                chat.strip.renaming = Some((index, name));
                chat.strip.rename_focused = false;
            }
            Act::Rename(index, name) => {
                chat.strip.renaming = None;
                said(chat.rename_tab(index, &name), &mut requests);
            }
            Act::StopRenaming => chat.strip.renaming = None,
            Act::Menu(index, at) => chat.strip.menu = Some((index, at)),
            Act::CloseMenu => chat.strip.menu = None,
            Act::SendToRealm(index, realm) => {
                let mut arguments = serde_json::Map::new();
                arguments.insert("kind".to_owned(), serde_json::json!("chat"));
                arguments.insert("tab".to_owned(), serde_json::json!(index));
                arguments.insert("realm".to_owned(), serde_json::json!(realm));
                requests.push(Request::RunCommand {
                    id: "send-tab-to-realm".to_owned(),
                    command: "realm.add".to_owned(),
                    arguments,
                });
            }
        }
    }
    requests
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tab carried along the strip lands after every pill whose middle the pointer passed.
    #[test]
    fn a_carried_tab_lands_after_the_middles_it_passed() {
        let middles = [(0, 50.0), (1, 150.0), (2, 250.0)];
        assert_eq!(landing(&middles, 20.0, 2), 0, "before the first");
        assert_eq!(landing(&middles, 160.0, 0), 1, "the first carried past the second");
        assert_eq!(landing(&middles, 300.0, 0), 2, "to the end");
        assert_eq!(
            landing(&middles, 100.0, 2),
            1,
            "the last carried back past the second's middle"
        );
        assert_eq!(
            landing(&middles, 160.0, 1),
            1,
            "carried no further than its own middle stays put"
        );
    }
}
