//! Agent Chat's strip of tabs (`task-3233`): one pill a conversation in a carved track, the one showing raised out
//! of it, and a round `New tab` button after the last.
//!
//! Drawn the way the Designer pane's strip is (`components::designer::tabs`), which is the way the Database pane
//! and the Agent-Tasks board draw their views. A pill is the chat's mark, the tab's name and a cross; a ticket's tab
//! carries the board's mark. A press shows a tab, a drag along the strip moves it, a double press renames it, a
//! middle press closes it, and a right press opens its menu: `Rename`, `Close`, `Close Other Tabs` and
//! `Send to Realm`, whose submenu lists the realms open in the window.
//!
//! **What gives way when the strip is narrow**: each name is cut shorter, down to a few letters, and a tab that
//! still does not fit is left off the strip. The tab showing is always drawn, and `plugins run agent-chat tabs`
//! lists every one.

use egui::{Pos2, Rect, Sense, Vec2};
use rux::icon::{Icon, Mark};
use rux::{Fill, Style};

use super::kit;
use crate::components::controls;
use crate::services::agent_chat::{AgentChat, TabView};
use crate::services::plugin_ui::{Look, Request};

/// How tall the strip is: a 36 point track holding 28 point pills.
pub const STRIP: f32 = 36.0;
const PILL: f32 = 28.0;
/// The room inside the track round its pills, and between two pills.
const TRACK_PAD: f32 = 4.0;
const PILL_GAP: f32 = 3.0;
/// The room above the strip, and the gap under it.
const TOP: f32 = 10.0;
const UNDER: f32 = 0.0;
/// The widest a tab's name is drawn before it is cut short.
const LONGEST_NAME: f32 = 150.0;
/// The `New tab` button.
const NEW_TAB: f32 = 28.0;
/// The tab menu's width.
const MENU_WIDTH: f32 = 200.0;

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

/// One tab's pill, measured before anything is drawn.
struct Pill {
    index: usize,
    title: String,
    icon: Icon,
    busy: bool,
    width: f32,
}

/// Draw the strip along the top of `area` and apply what was pressed. Answers the room under the strip, which is
/// where the showing tab is drawn, and what the window has to do.
/// @param chat - the side pane's chat
/// @param ui - where to draw
/// @param look - the pane's look
/// @param area - the whole pane
pub fn show(
    chat: &mut AgentChat,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
) -> (Rect, Vec<Request>) {
    let scale = look.scale();
    let side = super::SIDE * scale;
    let strip = Rect::from_min_size(
        Pos2::new(area.left() + side, area.top() + TOP * scale),
        Vec2::new((area.width() - side * 2.0).max(0.0), STRIP * scale),
    );
    let below = Rect::from_min_max(
        Pos2::new(area.left(), (strip.bottom() + UNDER * scale).min(area.bottom())),
        area.max,
    );
    if strip.width() < 80.0 || area.height() < (STRIP + TOP) * scale * 3.0 {
        return (area, Vec::new());
    }
    let views = chat.tab_views();
    let mut acts = the_strip(chat, &views, ui, look, strip);
    acts.extend(renaming(chat, &views, ui, look, strip));
    acts.extend(menu(chat, &views, ui));
    (below, apply(chat, acts))
}

/// Where each pill goes along the track, and the track itself.
fn lay_out(
    rux: &rux::Rux<'_>,
    views: &[TabView],
    scale: f32,
    strip: Rect,
) -> (Rect, Vec<(Pill, Rect)>) {
    let style = Style::sans(12.0).medium();
    let room = strip.width() - (NEW_TAB + 10.0) * scale - TRACK_PAD * 2.0 * scale;
    let showing = views.iter().position(|view| view.showing).unwrap_or(0);
    // Each pill is a mark, the name and a cross: `padding: 0 8px 0 12px; gap: 7px`.
    let furniture = (12.0 + 13.0 + 7.0 + 8.0 + 16.0 + 8.0) * scale;
    let measure = |longest: f32| -> Vec<Pill> {
        views
            .iter()
            .map(|view| {
                let words = rux.measure(rux.zs(style), &view.name).x.min(longest);
                Pill {
                    index: view.index,
                    title: view.name.clone(),
                    icon: match view.ticket {
                        Some(_) => Icon::Board,
                        None => Icon::Bubble,
                    },
                    busy: view.busy,
                    width: furniture + words,
                }
            })
            .collect()
    };
    let total = |pills: &[Pill]| -> f32 {
        pills.iter().map(|pill| pill.width).sum::<f32>()
            + PILL_GAP * scale * pills.len().saturating_sub(1) as f32
    };
    let mut longest = LONGEST_NAME * scale;
    let mut pills = measure(longest);
    while total(&pills) > room && longest > 40.0 * scale {
        longest -= 10.0 * scale;
        pills = measure(longest);
    }
    while total(&pills) > room && pills.len() > 1 {
        match pills.iter().rposition(|pill| pill.index != showing) {
            Some(at) => {
                pills.remove(at);
            }
            None => break,
        }
    }
    let track = Rect::from_min_size(
        Pos2::new(strip.left(), strip.center().y - STRIP * scale / 2.0),
        Vec2::new(total(&pills) + TRACK_PAD * 2.0 * scale, STRIP * scale),
    );
    let mut x = track.left() + TRACK_PAD * scale;
    let placed = pills
        .into_iter()
        .map(|pill| {
            let rect = Rect::from_min_size(
                Pos2::new(x, track.center().y - PILL * scale / 2.0),
                Vec2::new(pill.width, PILL * scale),
            );
            x = rect.right() + PILL_GAP * scale;
            (pill, rect)
        })
        .collect();
    (track, placed)
}

/// Where a tab carried along the strip lands: after every pill whose middle the pointer has passed, which is the
/// file tabs' own rule (`file_tabs::Strip::position_at`).
/// @param middles - each drawn pill's index and middle, left to right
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

/// The track of pills and the `New tab` button after it.
fn the_strip(
    chat: &mut AgentChat,
    views: &[TabView],
    ui: &mut egui::Ui,
    look: &Look<'_>,
    strip: Rect,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let style = Style::sans(12.0).medium();
    let renaming = chat.strip.renaming.as_ref().map(|(index, _)| *index);
    let places = kit::layer(
        &mut chat.strip.look,
        look,
        ui,
        "agent-chat-tabs",
        strip,
        kit::SMALL_REACH,
        |rux| {
            let theme = rux.theme();
            let tint = theme.chat;
            let (track, placed) = lay_out(rux, views, scale, strip);
            rux.chrome.surface(track, track.height() / 2.0, tint.well, tint.carved_sm());
            let middles: Vec<(usize, f32)> =
                placed.iter().map(|(pill, rect)| (pill.index, rect.center().x)).collect();
            for (pill, rect) in &placed {
                let on = views.get(pill.index).is_some_and(|view| view.showing);
                let response = rux.ui.interact(
                    *rect,
                    rux.ui.id().with(("agent-chat-tab", views[pill.index].id)),
                    Sense::click_and_drag(),
                );
                let hovered = response.contains_pointer();
                if hovered {
                    rux.ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if on {
                    rux.chrome.surface(
                        *rect,
                        rect.height() / 2.0,
                        Fill::gradient(tint.chip, *rect),
                        tint.raised_chip(),
                    );
                }
                let ink = match (on, hovered) {
                    (true, _) => theme.ink.i900,
                    (false, true) => tint.sky,
                    (false, false) => theme.ink.i500,
                };
                // A tab whose agent is answering has its mark in sky, so a turn running in a tab nobody is looking at
                // can be seen.
                let mark_ink = if pill.busy { tint.sky } else { ink };
                rux.mark(
                    Mark::new(pill.icon, rux.z(13.0)),
                    Pos2::new(rect.left() + (12.0 + 6.5) * scale, rect.center().y),
                    mark_ink,
                );
                if renaming != Some(pill.index) {
                    let words_left = rect.left() + (12.0 + 13.0 + 7.0) * scale;
                    let words_room = rect.right() - (8.0 + 16.0 + 8.0) * scale - words_left;
                    let galley = rux.elided(rux.zs(style), &pill.title, ink, words_room);
                    rux::text::draw_left_capitals(
                        rux.painter(),
                        Pos2::new(words_left, rect.center().y),
                        galley,
                        rux.zs(style),
                        ink,
                    );
                }
                // Named `Agent chat tab: …`, because the history list names a row for every conversation, the ticket modal has a `Chat tab`, and two controls
                // must not share a name.
                let named = format!("Agent chat tab: {}", pill.title);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, named.clone())
                });
                if response.double_clicked() {
                    acts.push(Act::StartRenaming(pill.index));
                } else if response.clicked() && !on {
                    acts.push(Act::Show(pill.index));
                }
                if response.middle_clicked() {
                    acts.push(Act::Close(pill.index));
                }
                if response.secondary_clicked() {
                    if let Some(at) = rux.ui.ctx().pointer_interact_pos() {
                        acts.push(Act::Menu(pill.index, at));
                    }
                }
                if response.dragged() {
                    if let Some(at) = response.interact_pointer_pos() {
                        let to = landing(&middles, at.x, pill.index);
                        let mark =
                            placed.iter().find(|(one, _)| one.index == to).map(|(_, rect)| *rect);
                        if let Some(mark) = mark {
                            let x = match to > pill.index {
                                true => mark.right() + PILL_GAP * scale / 2.0,
                                false => mark.left() - PILL_GAP * scale / 2.0,
                            };
                            rux.painter().line_segment(
                                [Pos2::new(x, mark.top()), Pos2::new(x, mark.bottom())],
                                egui::Stroke::new(2.0 * scale, tint.sky),
                            );
                        }
                    }
                }
                if response.drag_stopped() {
                    if let Some(at) = response.interact_pointer_pos() {
                        let to = landing(&middles, at.x, pill.index);
                        if to != pill.index {
                            acts.push(Act::Move(pill.index, to));
                        }
                    }
                }
                // The cross is added after the pill, so it takes the press over the pill under it.
                let cross = Rect::from_center_size(
                    Pos2::new(rect.right() - (8.0 + 8.0) * scale, rect.center().y),
                    Vec2::splat(18.0 * scale),
                );
                let close = rux.ui.interact(
                    cross,
                    rux.ui.id().with(("agent-chat-tab-close", views[pill.index].id)),
                    Sense::click(),
                );
                if close.hovered() {
                    rux.wash(cross, cross.height() / 2.0, theme.ink.i900.gamma_multiply(0.08));
                    rux.ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let cross_ink = match close.hovered() {
                    true => theme.ink.i900,
                    false => theme.ink.i400,
                };
                rux.mark(Mark::new(Icon::X, rux.z(9.0)).stroke(1.8), cross.center(), cross_ink);
                let named = format!("Close agent chat tab: {}", pill.title);
                close.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, named.clone())
                });
                if close.clicked() {
                    acts.push(Act::Close(pill.index));
                }
            }
            let new = Rect::from_center_size(
                Pos2::new(track.right() + 10.0 * scale + NEW_TAB * scale / 2.0, strip.center().y),
                Vec2::splat(NEW_TAB * scale),
            );
            if rux::components::RoundButton::mark(Icon::Plus, 13.0, "New chat tab")
                .show(rux, new)
                .clicked()
            {
                acts.push(Act::New);
            }
            placed.iter().map(|(pill, rect)| (pill.index, *rect)).collect::<Vec<_>>()
        },
    );
    chat.strip.places = places;
    acts
}

/// The box a tab's name is typed into while it is renamed, over the tab's pill.
fn renaming(
    chat: &mut AgentChat,
    views: &[TabView],
    ui: &mut egui::Ui,
    look: &Look<'_>,
    strip: Rect,
) -> Vec<Act> {
    let Some((index, mut name)) = chat.strip.renaming.clone() else {
        return Vec::new();
    };
    let _ = (views, strip);
    let scale = look.scale();
    let rect = chat.strip.places.iter().find(|(one, _)| *one == index).map(|(_, rect)| *rect);
    let Some(rect) = rect else {
        return vec![Act::StopRenaming];
    };
    let words = Rect::from_min_max(
        Pos2::new(rect.left() + (12.0 + 13.0 + 7.0) * scale, rect.top() + 3.0 * scale),
        Pos2::new(rect.right() - 10.0 * scale, rect.bottom() - 3.0 * scale),
    );
    let id = ui.id().with(("agent-chat-tab-rename", index));
    let font = egui::FontId::proportional(12.0 * scale);
    let response = ui.put(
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
