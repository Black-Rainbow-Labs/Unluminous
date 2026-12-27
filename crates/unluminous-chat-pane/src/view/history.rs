//! The conversation history, as a card that drops from the clock button (`task-3297`).
//!
//! *"Conversation history should be designed more like a floating dropdown, similar to the + for opening/creating a
//! new project."* It used to replace the conversation with a list. Now it is the project tabs' dropdown
//! (`components::project_tabs::show_the_dropdown`) made for conversations, drawn over the window on a foreground
//! layer, so the conversation stays where it was under it:
//!
//! - a heading, `Conversations`, and how many are kept;
//! - a carved search well that takes the keyboard when the card opens, with a raised `New conversation` chip
//!   beside it;
//! - the conversations in a carved list well, newest first, under day headings: `Today`, `Yesterday`,
//!   `Previous 7 days`, `Previous 30 days` and `Older`;
//! - a row is a carved disc holding the chat mark (sky for the conversation showing), the conversation's name,
//!   and under it the agent, how many messages and how long ago. The conversation showing is marked `Showing`
//!   and one open in another tab `Open`. The row under the pointer or the keys gets a trash chip that removes the
//!   conversation.
//!
//! Up and Down move along the rows, Enter opens the one the keys are on, and Escape or a press outside the card
//! closes it. Nothing here opens, removes or starts a conversation: the card reports what was asked for.

use egui::{Pos2, Rect, Sense, Vec2};
use rux::icon::{Icon, Mark};
use rux::Style;

use crate::chat::store::Summary;
use crate::chat::HistoryDropdown;
use unluminous_shell::components::dialog_kit as dialog;
use unluminous_shell::components::{modal, settings_kit as kit};

/// How wide the card is, at most. It is the pane's width less [`MARGIN`] on each side up to this
/// (`task-3297`: *"the conversation history dropdown should be longer and wider, never exceeding the container of agent
/// chat pane"*).
pub const WIDTH: f32 = 720.0;
/// How far the card keeps from each edge of the pane.
const MARGIN: f32 = 8.0;
const PAD: f32 = 16.0;
const HEADING: f32 = 24.0;
const SEARCH: f32 = 38.0;
const GAP: f32 = 12.0;
const RADIUS: f32 = 24.0;
const ROW: f32 = 54.0;
/// A day heading inside the list.
const DAY: f32 = 28.0;
/// The trash chip on the row under the pointer.
const TRASH: f32 = 28.0;

/// One row of the card, worked out before anything is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    /// `claude · 12 messages · 3h`.
    pub detail: String,
    pub showing: bool,
    /// Open in another tab.
    pub open: bool,
}

/// One thing the list draws: a day's heading, or a row (by its place among the rows the search leaves).
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Day(&'static str),
    Row(usize),
}

/// What the card asked for this frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Outcome {
    pub open: Option<String>,
    pub remove: Option<String>,
    pub new: bool,
    /// Escape, a press outside it, or a choice.
    pub closed: bool,
}

/// Which day heading a conversation changed at `changed` goes under, given the time now and when today began,
/// both in seconds since the epoch.
/// @param changed - when the conversation last changed
/// @param today - the first second of today, in the machine's own time zone
pub fn day_of(changed: u64, today: u64) -> &'static str {
    const DAY_SECONDS: u64 = 86_400;
    if changed >= today {
        "Today"
    } else if changed >= today.saturating_sub(DAY_SECONDS) {
        "Yesterday"
    } else if changed >= today.saturating_sub(7 * DAY_SECONDS) {
        "Previous 7 days"
    } else if changed >= today.saturating_sub(30 * DAY_SECONDS) {
        "Previous 30 days"
    } else {
        "Older"
    }
}

/// The conversations the search leaves, newest first, and the lines the list draws for them with a heading before
/// the first conversation of each day.
/// @param history - every conversation kept, newest first
/// @param filter - what was typed into the search well
/// @param showing - the conversation showing
/// @param open - the conversations open in another tab
/// @param now - seconds since the epoch, which the ages are measured from
/// @param today - the first second of today
pub fn rows(
    history: &[Summary],
    filter: &str,
    showing: &str,
    open: &[String],
    now: u64,
    today: u64,
) -> (Vec<Row>, Vec<Line>) {
    let wanted = filter.trim().to_lowercase();
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    let mut day = None;
    for one in history {
        let matches = wanted.is_empty()
            || one.name.to_lowercase().contains(&wanted)
            || one.provider.to_lowercase().contains(&wanted);
        if !matches {
            continue;
        }
        let this_day = day_of(one.changed, today);
        if day != Some(this_day) {
            lines.push(Line::Day(this_day));
            day = Some(this_day);
        }
        let messages = match one.messages {
            1 => "1 message".to_owned(),
            count => format!("{count} messages"),
        };
        lines.push(Line::Row(rows.len()));
        rows.push(Row {
            id: one.id.clone(),
            name: one.name.clone(),
            detail: format!(
                "{}  \u{b7}  {}  \u{b7}  {}",
                one.provider,
                messages,
                super::welcome::ago(one.changed, now)
            ),
            showing: one.id == showing,
            open: open.contains(&one.id),
        });
    }
    (rows, lines)
}

/// How tall the list is for these lines, before it is cut to the room under the clock in the pane.
fn list_height(lines: &[Line]) -> f32 {
    let drawn: f32 = lines
        .iter()
        .map(|line| match line {
            Line::Day(_) => DAY,
            Line::Row(_) => ROW,
        })
        .sum();
    drawn.max(ROW) + 12.0
}

/// The first second of today in the machine's own time zone, from the time now.
pub fn start_of_today(now: u64) -> u64 {
    let time = unluminous_shell::services::clock::time_of_day();
    let since = u64::from(time.hour) * 3_600 + u64::from(time.minute) * 60 + u64::from(time.second);
    now.saturating_sub(since)
}

/// Where the card goes: under the clock, inside `bounds` (the pane, in the window's points), as wide as the pane
/// less a margin up to [`WIDTH`], and as tall as its rows down to the pane's foot, scrolling past that.
/// @param anchor - the clock button the card hangs from
/// @param bounds - the pane the card must stay inside
/// @param list - how tall the list of conversations wants to be
pub fn placed(anchor: Rect, bounds: Rect, list: f32) -> Rect {
    let width = WIDTH.min(bounds.width() - MARGIN * 2.0).max(1.0);
    let top = (anchor.bottom() + 8.0).max(bounds.top() + MARGIN);
    let wanted = PAD + HEADING + GAP + SEARCH + GAP + list + PAD;
    let shortest = PAD + HEADING + GAP + SEARCH + GAP + ROW + 12.0 + PAD;
    let room = bounds.bottom() - MARGIN - top;
    let height = wanted.min(room).max(shortest.min(room.max(1.0)));
    let left = anchor.left().min(bounds.right() - MARGIN - width).max(bounds.left() + MARGIN);
    Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height))
}

/// Draw the card under `anchor` and report what was asked for.
/// @param ctx - the window's context
/// @param anchor - the button it hangs from, in the window's points
/// @param state - its search and the row the keys are on
/// @param rows - what [`rows`] answered
/// @param lines - the same
/// @param kept - how many conversations are kept, whatever the search leaves
pub fn show(
    ctx: &egui::Context,
    anchor: Rect,
    bounds: Rect,
    state: &mut HistoryDropdown,
    rows: &[Row],
    lines: &[Line],
    kept: usize,
) -> Outcome {
    let mut outcome = Outcome::default();
    let (down, up, enter, escape) = ctx.input_mut(|input| {
        (
            input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
        )
    });
    if down {
        state.highlighted = (state.highlighted + 1).min(rows.len().saturating_sub(1));
    }
    if up {
        state.highlighted = state.highlighted.saturating_sub(1);
    }
    state.highlighted = state.highlighted.min(rows.len().saturating_sub(1));

    let card = placed(anchor, bounds.intersect(ctx.content_rect()), list_height(lines));
    egui::Area::new(egui::Id::new("unluminous-agent-chat-history"))
        .order(egui::Order::Foreground)
        .fixed_pos(card.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_min_size(card.size());
            kit::layer_reaching(
                ui,
                "agent-chat-history-surface",
                card,
                modal::SHADOW_REACH,
                |rux| {
                    let chat = rux.theme().chat;
                    rux.chrome.surface(
                        card,
                        RADIUS,
                        rux::Fill::gradient(chat.card, card),
                        modal::shadow(),
                    );
                },
            );
            let inner = card.shrink(PAD);
            let list = kit::layer(ui, "agent-chat-history", inner, |rux| {
                heading(rux, inner, kept);
                let top = inner.top() + HEADING + GAP;
                let chip = Rect::from_min_size(
                    Pos2::new(inner.right() - SEARCH, top),
                    Vec2::splat(SEARCH),
                );
                let well = Rect::from_min_max(
                    Pos2::new(inner.left(), top),
                    Pos2::new(chip.left() - 8.0, top + SEARCH),
                );
                let entry = dialog::search(
                    rux,
                    well,
                    "Find a conversation",
                    "Search conversations",
                    &mut state.filter,
                );
                if entry.changed() {
                    state.highlighted = 0;
                }
                if !state.focused {
                    entry.request_focus();
                    state.focused = true;
                }
                if rux::components::ChipButton::new(Icon::Plus, SEARCH, "New conversation")
                    .mark(15.0, Some(1.9))
                    .show(rux, chip)
                    .clicked()
                {
                    outcome.new = true;
                }
                let list = Rect::from_min_max(
                    Pos2::new(inner.left(), well.bottom() + GAP),
                    Pos2::new(inner.right(), inner.bottom()),
                );
                kit::list_well(rux, list, 18.0);
                list
            });
            show_the_lines(ui, list.shrink(6.0), rows, lines, state, kept, &mut outcome);
        });
    if enter {
        if let Some(row) = rows.get(state.highlighted) {
            outcome.open = Some(row.id.clone());
        }
    }
    let pressed_outside = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|at| !card.contains(at) && !anchor.contains(at))
    });
    if escape || pressed_outside || outcome.open.is_some() || outcome.new {
        outcome.closed = true;
    }
    outcome
}

/// `Conversations` at the left of the card's top and how many are kept at its right.
fn heading(rux: &mut rux::Rux<'_>, inner: Rect, kept: usize) {
    let theme = rux.theme();
    let style = Style::sans(14.0).semibold().tracking(-0.01);
    let middle = inner.top() + HEADING / 2.0;
    let galley = rux.text(style, "Conversations", theme.ink.i900);
    rux::text::draw_left_capitals(
        rux.painter(),
        Pos2::new(inner.left() + 2.0, middle),
        galley,
        style,
        theme.ink.i900,
    );
    let count = match kept {
        1 => "1 kept".to_owned(),
        many => format!("{many} kept"),
    };
    let galley = rux.text(Style::sans(11.5), &count, theme.ink.i400);
    let width = galley.size().x;
    rux::text::draw_left_capitals(
        rux.painter(),
        Pos2::new(inner.right() - 2.0 - width, middle),
        galley,
        Style::sans(11.5),
        theme.ink.i400,
    );
}

/// The day headings and the rows, in a scrolling list.
fn show_the_lines(
    ui: &mut egui::Ui,
    area: Rect,
    rows: &[Row],
    lines: &[Line],
    state: &mut HistoryDropdown,
    kept: usize,
    outcome: &mut Outcome,
) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(ui.clip_rect().intersect(area));
    egui::ScrollArea::vertical().id_salt("agent-chat-history-rows").auto_shrink([false, false]).show(
        &mut child,
        |ui| {
            let width = ui.available_width();
            if rows.is_empty() {
                let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, ROW * 1.6));
                kit::layer(ui, "agent-chat-history-none", rect, |rux| {
                    let theme = rux.theme();
                    let said = match kept {
                        0 => "Nothing yet. Every conversation is kept here as soon as it has a message.",
                        _ => "No conversation is called that.",
                    };
                    let galley = rux.text(Style::sans(12.0), said, theme.ink.i400);
                    rux::text::draw_centred(rux.painter(), rect, galley, theme.ink.i400);
                });
                ui.allocate_space(rect.size());
                return;
            }
            let top = ui.cursor().top();
            let total_height: f32 = lines
                .iter()
                .map(|line| match line {
                    Line::Day(_) => DAY,
                    Line::Row(_) => ROW,
                })
                .sum();
            let total =
                Rect::from_min_size(Pos2::new(ui.cursor().left(), top), Vec2::new(width, total_height));
            let pointer = ui.ctx().pointer_hover_pos();
            kit::layer(ui, "agent-chat-history-rows", total, |rux| {
                let mut y = top;
                for line in lines {
                    match line {
                        Line::Day(day) => {
                            let rect =
                                Rect::from_min_size(Pos2::new(total.left(), y), Vec2::new(width, DAY));
                            day_heading(rux, rect, day);
                            y += DAY;
                        }
                        Line::Row(index) => {
                            let rect = Rect::from_min_size(
                                Pos2::new(total.left(), y),
                                Vec2::new(width, ROW - 4.0),
                            );
                            let pointed = pointer.is_some_and(|at| rect.contains(at));
                            if let Some(row) = rows.get(*index) {
                                let lit = *index == state.highlighted;
                                if one_row(rux, rect, row, lit, pointed, outcome) {
                                    state.highlighted = *index;
                                }
                            }
                            y += ROW;
                        }
                    }
                }
            });
            ui.allocate_space(total.size());
        },
    );
}

/// A day's heading: its name in small spaced letters in the quiet ink, with a groove running on after it.
fn day_heading(rux: &mut rux::Rux<'_>, rect: Rect, day: &str) {
    let theme = rux.theme();
    let style = Style::sans(10.5).semibold().tracking(0.06);
    let galley = rux.text(style, &day.to_uppercase(), theme.ink.i400);
    let width = galley.size().x;
    let middle = rect.top() + DAY * 0.58;
    rux::text::draw_left_capitals(
        rux.painter(),
        Pos2::new(rect.left() + 12.0, middle),
        galley,
        style,
        theme.ink.i400,
    );
    let from = Pos2::new(rect.left() + 12.0 + width + 10.0, middle);
    let to = Pos2::new(rect.right() - 12.0, middle);
    if to.x > from.x {
        rux.painter()
            .line_segment([from, to], egui::Stroke::new(1.0, theme.ink.i200.gamma_multiply(0.6)));
    }
}

/// One conversation. A press opens it, the trash chip removes it. Answers whether the pointer is on it, so the
/// arrow keys carry on from the row last pointed at.
fn one_row(
    rux: &mut rux::Rux<'_>,
    rect: Rect,
    row: &Row,
    lit: bool,
    pointed: bool,
    outcome: &mut Outcome,
) -> bool {
    let response = dialog::row(rux, rect, &format!("conversation {}", row.id), lit);
    let theme = rux.theme();
    let chat = theme.chat;
    if response.hovered() {
        rux.ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let disc =
        Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(30.0));
    rux.chrome.surface(disc, 15.0, chat.well, chat.carved_sm());
    let tint = match (row.showing, row.open) {
        (true, _) => chat.sky,
        (false, true) => theme.ink.i700,
        (false, false) => theme.ink.i500,
    };
    rux.mark(Mark::new(Icon::Bubble, 14.0).stroke(1.7), disc.center(), tint);

    let mut right = rect.right() - 12.0;
    let trash_shown = pointed || lit;
    let trash =
        Rect::from_center_size(Pos2::new(right - TRASH / 2.0, rect.center().y), Vec2::splat(TRASH));
    if trash_shown {
        let label = "Remove this conversation";
        if rux::components::ChipButton::new(Icon::Trash, TRASH, label)
            .mark(13.0, Some(1.7))
            .show(rux, trash)
            .clicked()
        {
            outcome.remove = Some(row.id.clone());
        }
        right = trash.left() - 8.0;
    }
    let badge = match (row.showing, row.open) {
        (true, _) => Some(("Showing", chat.sky)),
        (false, true) => Some(("Open", theme.ink.i500)),
        (false, false) => None,
    };
    if let Some((word, tint)) = badge {
        let style = Style::sans(10.5).semibold();
        let galley = rux.text(style, word, tint);
        let pill = Rect::from_min_size(
            Pos2::new(right - galley.size().x - 16.0, rect.center().y - 9.0),
            Vec2::new(galley.size().x + 16.0, 18.0),
        );
        rux.chrome.surface(pill, 9.0, chat.well, chat.carved_sm());
        rux::text::draw_centred(rux.painter(), pill, galley, tint);
        right = pill.left() - 10.0;
    }
    let text_left = disc.right() + 12.0;
    let room = (right - text_left).max(40.0);
    let name_style = Style::sans(13.0).medium();
    let ink = match row.showing {
        true => theme.ink.i900,
        false => theme.ink.i700,
    };
    let galley = rux.elided(name_style, &row.name, ink, room);
    rux::text::draw_left_capitals(
        rux.painter(),
        Pos2::new(text_left, rect.center().y - 8.0),
        galley,
        name_style,
        ink,
    );
    let galley = rux.elided(Style::sans(11.0), &row.detail, theme.ink.i400, room);
    rux::text::draw_left_capitals(
        rux.painter(),
        Pos2::new(text_left, rect.center().y + 9.0),
        galley,
        Style::sans(11.0),
        theme.ink.i400,
    );
    // Named `Conversation: …`, which is what the history list's rows have always been called, so a test or an
    // agent that pressed a row by its name still finds it.
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            true,
            row.showing,
            format!("Conversation: {}", row.name),
        )
    });
    if response.clicked() && outcome.remove.is_none() {
        outcome.open = Some(row.id.clone());
    }
    let _ = Sense::hover();
    pointed && response.hovered()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(id: &str, changed: u64) -> Summary {
        Summary {
            id: id.to_owned(),
            name: format!("about {id}"),
            provider: "claude".to_owned(),
            changed,
            messages: 3,
        }
    }

    /// A conversation goes under the heading for the day it last changed, counted from the start of today.
    #[test]
    fn a_conversation_goes_under_the_day_it_changed() {
        let today = 100_000_000;
        assert_eq!(day_of(today + 5, today), "Today");
        assert_eq!(day_of(today - 1, today), "Yesterday");
        assert_eq!(day_of(today - 86_400 * 3, today), "Previous 7 days");
        assert_eq!(day_of(today - 86_400 * 20, today), "Previous 30 days");
        assert_eq!(day_of(today - 86_400 * 90, today), "Older");
    }

    /// A heading is drawn once before the first conversation of its day, the search drops the rest, and the
    /// conversation showing and one open in another tab are marked.
    #[test]
    fn a_heading_comes_before_each_days_first_conversation() {
        let today = 10_000_000;
        let history =
            [kept("a", today + 10), kept("b", today + 5), kept("c", today - 100), kept("d", 1)];
        let (rows, lines) = rows(&history, "", "b", &["c".to_owned()], today + 20, today);
        assert_eq!(
            lines,
            vec![
                Line::Day("Today"),
                Line::Row(0),
                Line::Row(1),
                Line::Day("Yesterday"),
                Line::Row(2),
                Line::Day("Older"),
                Line::Row(3),
            ]
        );
        assert!(rows[1].showing && !rows[0].showing);
        assert!(rows[2].open);
        let (rows, lines) = rows_for(&history, "about c", today);
        assert_eq!(rows.len(), 1);
        assert_eq!(lines, vec![Line::Day("Yesterday"), Line::Row(0)]);
    }

    fn rows_for(history: &[Summary], filter: &str, today: u64) -> (Vec<Row>, Vec<Line>) {
        rows(history, filter, "", &[], today, today)
    }

    /// `task-3297`: *"the conversation history dropdown should be longer and wider, never exceeding the container of
    /// agent chat pane."* The card takes the pane's width less its margins up to [`WIDTH`], runs down to the pane's
    /// foot when it has the rows, and never leaves the pane, however narrow or short it is.
    #[test]
    fn the_card_fills_the_pane_and_never_leaves_it() {
        let clock = Rect::from_min_size(Pos2::new(1020.0, 40.0), Vec2::splat(30.0));
        let pane = Rect::from_min_max(Pos2::new(1000.0, 40.0), Pos2::new(1500.0, 900.0));
        let card = placed(clock, pane, 5_000.0);
        assert_eq!(card.width(), 500.0 - MARGIN * 2.0);
        assert_eq!(card.bottom(), pane.bottom() - MARGIN, "as long as the pane lets it be");
        assert!(pane.contains_rect(card), "{card:?}");
        let wide = Rect::from_min_max(Pos2::new(0.0, 40.0), Pos2::new(1600.0, 900.0));
        assert_eq!(placed(clock, wide, 100.0).width(), WIDTH);
        for (width, height) in [(200.0, 120.0), (90.0, 400.0), (400.0, 60.0)] {
            let small = Rect::from_min_size(Pos2::new(1000.0, 40.0), Vec2::new(width, height));
            let card = placed(clock, small, 5_000.0);
            assert!(small.contains_rect(card), "{width} by {height}: {card:?}");
        }
    }
}
