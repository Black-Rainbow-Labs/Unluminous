//! The board's Settings view, the last entry in the header's view switch (`task-3135`): *"Add a settings tab entry
//! to the right of Epics, when clicked, shows a customization screen where I can choose the statuses (what's shown
//! in the dropdown and in the columns tracks)."*
//!
//! One card, Statuses, drawn in the listings' language: a raised card on the pane, and a raised chip a row. A row
//! is one status: two round chips that move it up and down the order, a disc in the colour the web board gives
//! that status, its name in a carved field that renames it, the word the board stores, a switch for whether it is
//! a column on the board and a switch for whether the Status dropdown offers it, and how many tickets of the
//! active sprint are in it. Every change goes through `TasksHost::change_the_statuses`, which is what
//! `plugins run agent-tasks statuses` calls, and is written to the plugin's settings at once.
//!
//! The view draws and reports. What a press asks for is collected in [`Asked`] and done after the drawing, which
//! is the rule the listings keep: the drawing reads the board and the change writes it.

use egui::{Pos2, Rect, Vec2};

use super::listings::{quiet_button_named, Deco};
use super::text;
use crate::host::TasksHost;
use crate::model::Status;
use crate::statuses::default_name;
use unluminous_shell::components::controls::TextBoxes;
use unluminous_shell::services::pane::{Look, Request};
use unluminous_shell::theme::crisp::CrispPainter;

/// How tall a status row is, at a zoom of one.
const ROW: f32 = 56.0;
/// The gap between two rows.
const ROW_GAP: f32 = 10.0;
/// The card's inner margin.
const INSET: f32 = 22.0;
/// How tall the card's heading and its sentence are, above the column heads.
const HEADING: f32 = 78.0;
/// How tall the column heads are.
const HEADS: f32 = 26.0;

/// What a press in the view asked for, done once the drawing is over.
#[derive(Default)]
struct Asked {
    lane: Option<(Status, bool)>,
    offered: Option<(Status, bool)>,
    moved: Option<(Status, usize)>,
    renamed: Option<Status>,
    reset: bool,
}

/// The colour the web board and the phone give a status (`ui/src/app/tasks/lib.ts` in ai-service), so a status
/// looks the same on all three. Data, the way an epic's colour is.
/// @param status - the status
fn tint_of(status: Status) -> egui::Color32 {
    let hex = match status {
        Status::New => "#8A94A3",
        Status::QaFailed => "#FF5C6B",
        Status::InProgress => "#2F6BFF",
        Status::AgentDone => "#8B6BFF",
        Status::Wait => "#C9922E",
        Status::GitHub => "#3FB950",
    };
    unluminous_core::Color::from_hex(hex)
        .map(|found| egui::Color32::from_rgb(found.r, found.g, found.b))
        .unwrap_or(egui::Color32::GRAY)
}

/// Draw the Settings view and act on what was pressed.
/// @param board - the board
/// @param state - the board's rux state
/// @param area - the room under the header
/// @param in_the_header - the room the header left beside the view's name, where `Reset to defaults` goes
pub fn show(
    board: &mut dyn TasksHost,
    state: &rux::RuxState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
    in_the_header: Option<Rect>,
) -> Vec<Request> {
    let reach = in_the_header.map_or(area, |bar| area.union(bar));
    let asked = super::kit::layer(state, ui, "board-settings", reach, 32.0 * look.scale(), |rux| {
        let deco = Deco { chrome: rux.chrome, chat: rux.theme().chat };
        let mut asked = Asked::default();
        draw(board, rux, look, &deco, area, in_the_header, &mut asked);
        asked
    });
    act(board, asked)
}

/// Do what was pressed, and say a refusal.
fn act(board: &mut dyn TasksHost, asked: Asked) -> Vec<Request> {
    let mut problems = Vec::new();
    if let Some(status) = asked.renamed {
        problems.push(board.keep_the_status_draft(status));
    }
    if let Some((status, on)) = asked.lane {
        problems.push(board.change_the_statuses(|statuses| statuses.set_lane(status, on)));
    }
    if let Some((status, on)) = asked.offered {
        problems.push(board.change_the_statuses(|statuses| statuses.set_offered(status, on)));
    }
    if let Some((status, to)) = asked.moved {
        problems.push(board.change_the_statuses(|statuses| {
            statuses.move_to(status, to);
            Ok(())
        }));
    }
    if asked.reset {
        problems.push(board.change_the_statuses(|statuses| {
            *statuses = Default::default();
            Ok(())
        }));
    }
    problems.into_iter().filter_map(Result::err).map(Request::Message).collect()
}

/// The card and its rows.
fn draw(
    board: &mut dyn TasksHost,
    rux: &mut rux::Rux<'_>,
    look: &Look<'_>,
    deco: &Deco<'_>,
    area: Rect,
    in_the_header: Option<Rect>,
    asked: &mut Asked,
) {
    let scale = look.scale();
    // `Reset to defaults` sits in the header beside the view's name when there is room, as `Add epic` does.
    let (reset_at, top) = match in_the_header {
        Some(bar) => (bar, area.min.y),
        None => {
            let bar = Rect::from_min_size(area.min, Vec2::new(area.width(), 44.0 * scale));
            (bar, bar.max.y + 8.0 * scale)
        }
    };
    let (_, reset) = quiet_button_named(
        rux.ui,
        look,
        reset_at.max.x,
        reset_at.center().y,
        "Reset to defaults",
        "Reset the statuses to their defaults",
        false,
    );
    asked.reset = reset;

    let body = Rect::from_min_max(Pos2::new(area.min.x, top), area.max);
    let choices = board.statuses().choices.clone();
    let rows = choices.len() as f32;
    let tall = (INSET * 2.0 + HEADING + HEADS + rows * ROW + (rows - 1.0) * ROW_GAP) * scale;
    let down = board.listing_scroll(rux.ui, body, (tall + 24.0 * scale - body.height()).max(0.0));
    let width = body.width().min(980.0 * scale);
    let card = Rect::from_min_size(
        Pos2::new(body.min.x, body.min.y + 8.0 * scale - down),
        Vec2::new(width, tall),
    );
    deco.chrome.clip(body, 0.0);
    let mut inside = rux.ui.new_child(egui::UiBuilder::new().max_rect(body));
    inside.set_clip_rect(body.intersect(rux.ui.clip_rect()));
    deco.card(card, 24.0 * scale);
    heading(&inside, look, card);

    let columns = Columns::for_width(card.width() - INSET * 2.0 * scale, scale);
    let heads_top = card.min.y + (INSET + HEADING) * scale;
    heads(&inside, look, &columns, card.min.x + INSET * scale, heads_top, scale);
    let lanes = board.shown_lanes();
    for (index, choice) in choices.iter().enumerate() {
        let row = Rect::from_min_size(
            Pos2::new(
                card.min.x + INSET * scale,
                heads_top + HEADS * scale + index as f32 * (ROW + ROW_GAP) * scale,
            ),
            Vec2::new(card.width() - INSET * 2.0 * scale, ROW * scale),
        );
        if row.max.y < body.min.y || row.min.y > body.max.y {
            continue;
        }
        let count = board.board().lane(choice.status).map(|lane| lane.count()).unwrap_or(0);
        let facts = RowFacts {
            status: choice.status,
            index,
            last: choices.len() - 1,
            lane: choice.lane,
            offered: choice.offered,
            only_lane: choice.lane && lanes.len() == 1,
            count,
        };
        status_row(board, rux, &mut inside, look, deco, &columns, row, facts, asked);
    }
}

/// The card's title and the sentence under it.
fn heading(ui: &egui::Ui, look: &Look<'_>, card: Rect) {
    let scale = look.scale();
    let painter = ui.painter();
    let left = card.min.x + INSET * scale;
    let title = painter.crisp_layout_no_wrap(
        "Statuses".to_owned(),
        egui::FontId::new(
            17.0 * scale,
            egui::FontFamily::Name(unluminous_shell::theme::BOLD_FAMILY.into()),
        ),
        look.palette.text_strong,
    );
    let title_height = title.size().y;
    painter.crisp_galley(
        Pos2::new(left, card.min.y + INSET * scale),
        title,
        look.palette.text_strong,
    );
    let sentence = "Choose which statuses are columns on the board and which the Status dropdown offers, \
                    and what each is called here. Type over a name to rename it. These choices belong to this \
                    computer, so each computer that shows the board chooses its own.";
    let galley = painter.layout(
        sentence.to_owned(),
        egui::FontId::proportional(12.5 * scale),
        look.palette.text_dim,
        card.width() - INSET * 2.0 * scale,
    );
    painter.galley(
        Pos2::new(left, card.min.y + INSET * scale + title_height + 8.0 * scale),
        galley,
        look.palette.text_dim,
    );
}

/// Where each part of a row goes, worked out once from the row's width. On a narrow pane the stored word and
/// the count go first, so the name and the two switches always have room.
struct Columns {
    order: f32,
    mark: f32,
    name: f32,
    name_width: f32,
    word: Option<f32>,
    column: f32,
    dropdown: f32,
    count: Option<f32>,
}

impl Columns {
    fn for_width(width: f32, scale: f32) -> Columns {
        let pad = 14.0 * scale;
        let order = pad;
        let mark = order + 64.0 * scale;
        let name = mark + 40.0 * scale;
        let switches = 2.0 * 96.0 * scale;
        let wide = width >= 760.0 * scale;
        let count_width = if wide { 120.0 * scale } else { 0.0 };
        let word_width = if wide { 130.0 * scale } else { 0.0 };
        let name_width = (width - name - word_width - switches - count_width - pad)
            .clamp(90.0 * scale, 280.0 * scale);
        let word = wide.then_some(name + name_width + 18.0 * scale);
        let after_name = name + name_width + word_width + 18.0 * scale;
        Columns {
            order,
            mark,
            name,
            name_width,
            word,
            column: after_name,
            dropdown: after_name + 96.0 * scale,
            count: wide.then_some(after_name + switches),
        }
    }
}

/// The column heads over the rows.
fn heads(ui: &egui::Ui, look: &Look<'_>, columns: &Columns, left: f32, top: f32, scale: f32) {
    let painter = ui.painter();
    let size = 10.5 * scale;
    let tint = look.palette.text_faint;
    let put = |x: f32, words: &str| {
        text(painter, Pos2::new(left + x, top), words, size, tint);
    };
    put(columns.order, "ORDER");
    put(columns.name, "NAME");
    if let Some(word) = columns.word {
        put(word, "STORED AS");
    }
    put(columns.column, "COLUMN");
    put(columns.dropdown, "DROPDOWN");
    if let Some(count) = columns.count {
        put(count, "IN THIS SPRINT");
    }
}

/// What a row needs to know besides the board.
#[derive(Clone, Copy)]
struct RowFacts {
    status: Status,
    index: usize,
    last: usize,
    lane: bool,
    offered: bool,
    only_lane: bool,
    count: usize,
}

/// One status's row.
#[allow(clippy::too_many_arguments)]
fn status_row(
    board: &mut dyn TasksHost,
    rux: &mut rux::Rux<'_>,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    deco: &Deco<'_>,
    columns: &Columns,
    row: Rect,
    facts: RowFacts,
    asked: &mut Asked,
) {
    let scale = look.scale();
    let status = facts.status;
    let name = board.status_name(status);
    deco.chip(row, 18.0 * scale);
    let middle = row.center().y;
    let x = |offset: f32| row.min.x + offset;

    // Up and down: two round chips, each absent where it cannot move.
    let disc = 26.0 * scale;
    let up =
        Rect::from_center_size(Pos2::new(x(columns.order) + disc / 2.0, middle), Vec2::splat(disc));
    let down = up.translate(Vec2::new(disc + 6.0 * scale, 0.0));
    if facts.index > 0 && round_chip(ui, look, deco, up, &format!("Move {name} up"), true) {
        asked.moved = Some((status, facts.index - 1));
    }
    if facts.index < facts.last
        && round_chip(ui, look, deco, down, &format!("Move {name} down"), false)
    {
        asked.moved = Some((status, facts.index + 1));
    }

    // The status's colour, as the web board draws it.
    let mark = Rect::from_center_size(
        Pos2::new(x(columns.mark) + 13.0 * scale, middle),
        Vec2::splat(22.0 * scale),
    );
    deco.coloured(mark, 7.0 * scale, tint_of(status));

    // The name, in a carved field that renames it on Enter or when the field is left.
    let field = Rect::from_min_size(
        Pos2::new(x(columns.name), middle - 16.0 * scale),
        Vec2::new(columns.name_width, 32.0 * scale),
    );
    deco.field(field, field.height() / 2.0);
    let field_name = format!("Name of {}", status.name());
    let field_id = ui.id().with(("agent-tasks-status-name", status.name()));
    let font = egui::FontId::proportional(look.font_size);
    let inner = unluminous_shell::components::controls::field_takes_the_whole_rectangle_at(
        ui,
        field,
        14.0 * scale,
        field_id,
        &field_name,
        &font,
    );
    let response = ui
        .push_id(("status-name", status.name()), |ui| {
            ui.text_box_at(
                inner,
                egui::TextEdit::singleline(board.status_draft(status))
                    .id(field_id)
                    .frame(egui::Frame::NONE)
                    .hint_text(unluminous_shell::components::controls::placeholder(
                        default_name(status),
                        &font,
                        look.palette.text_faint,
                    ))
                    .font(font.clone())
                    .text_color(look.palette.text_strong),
            )
        })
        .inner;
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, &field_name));
    let pressed_enter = super::enter_was_used_and_pressed(ui, &response);
    if pressed_enter || response.lost_focus() {
        asked.renamed = Some(status);
    }

    // The word the board stores, which is what a command and the other boards use.
    if let Some(word) = columns.word {
        let galley = ui.painter().crisp_layout_no_wrap(
            status.name().to_owned(),
            egui::FontId::monospace(look.less(1.5)),
            look.palette.text_dim,
        );
        let at = Pos2::new(x(word), middle - galley.size().y / 2.0);
        ui.painter().crisp_galley(at, galley, look.palette.text_dim);
    }

    // The two switches. The only lane left cannot be switched off, and says why on the board's message line.
    let track = |left: f32| {
        Rect::from_min_size(
            Pos2::new(x(left), middle - 12.0 * scale),
            Vec2::new(44.0 * scale, 24.0 * scale),
        )
    };
    let mut lane = facts.lane;
    let lane_track = track(columns.column);
    if unluminous_shell::components::settings_kit::switch(
        rux,
        lane_track,
        &format!("Show {name} as a column"),
        &mut lane,
        lane_track,
    ) {
        asked.lane = Some((status, lane));
    }
    let mut offered = facts.offered;
    let offered_track = track(columns.dropdown);
    if unluminous_shell::components::settings_kit::switch(
        rux,
        offered_track,
        &format!("Offer {name} in the Status dropdown"),
        &mut offered,
        offered_track,
    ) {
        asked.offered = Some((status, offered));
    }
    if facts.only_lane {
        let note = "the only column";
        let galley = ui.painter().crisp_layout_no_wrap(
            note.to_owned(),
            egui::FontId::proportional(look.less(3.0)),
            look.palette.text_faint,
        );
        ui.painter().crisp_galley(
            Pos2::new(lane_track.min.x, lane_track.max.y + 2.0 * scale),
            galley,
            look.palette.text_faint,
        );
    }

    // How many tickets of the active sprint are in it, so a person turning a lane off sees what they hide.
    if let Some(count) = columns.count {
        let said = match facts.count {
            1 => "1 ticket".to_owned(),
            held => format!("{held} tickets"),
        };
        let galley = ui.painter().crisp_layout_no_wrap(
            said,
            egui::FontId::monospace(look.less(1.5)),
            look.palette.text_dim,
        );
        let at = Pos2::new(x(count), middle - galley.size().y / 2.0);
        ui.painter().crisp_galley(at, galley, look.palette.text_dim);
    }
}

/// A round chip with a chevron, which moves a row up or down. Answers whether it was pressed.
fn round_chip(
    ui: &mut egui::Ui,
    look: &Look<'_>,
    deco: &Deco<'_>,
    area: Rect,
    name: &str,
    up: bool,
) -> bool {
    let response =
        ui.interact(area, ui.id().with(("agent-tasks-status-move", name)), egui::Sense::click());
    deco.chip(area, area.height() / 2.0);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().circle_filled(
            area.center(),
            area.height() / 2.0,
            unluminous_shell::theme::color::hover_wash().gamma_multiply(22.0 / 255.0),
        );
    }
    let draw: fn(&egui::Painter, Pos2, egui::Color32) = match up {
        true => unluminous_shell::theme::icon::chevron_up,
        false => unluminous_shell::theme::icon::chevron_down,
    };
    unluminous_shell::theme::icon::scaled(
        ui.painter(),
        area.center(),
        look.palette.text_control,
        look.scale() * 1.4,
        draw,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    response.clicked()
}
