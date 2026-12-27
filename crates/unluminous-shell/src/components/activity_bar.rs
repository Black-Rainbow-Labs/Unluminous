//! The thin rail down the far left of the window.
//!
//! `task-1658` asks for what the reference editor has: a narrow strip holding one button for each pane, so a pane can
//! be put away and brought back without going to a menu, and the buttons stay where they are whether the
//! pane is showing or not. Unluminous's is narrower than the reference editor's — 36 points against about 40 — because it
//! holds three buttons rather than a dozen and does not need the room.
//!
//! It draws two groups of round buttons and knows nothing about what is behind them: the application builds an
//! [`Entry`] for each, over an action, a panel and a tool type of its own, and the rail reports what was done to
//! it. The top group counts down from the top and the bottom group up from the corner.
//!
//! A button can be carried to another place in either group, right clicked for a menu, and carried off the rail
//! altogether. When the rail is too short the last button that fits gives its place to `More shortcuts`, so
//! every button stays reachable.

use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};

use crate::components::controls::WithHint as _;
use crate::theme::{color, icon, size, svg_icon};

/// How big one button in the rail is, and how far apart two of them are: round buttons 34 points across
/// with four between them, which is the Editing code design (`task-2241`).
const BUTTON: f32 = 34.0;
const STEP: f32 = 38.0;
/// Space between the top or bottom edge of the rail and the first button.
const MARGIN: f32 = 8.0;
/// Where a button's middle is, from the rail's left edge: the middle of the rail left of its groove, which
/// sits two points in from the right hand edge (`task-2282`). The buttons used to start where the window's
/// resize grip stops, six points in, which left six points beside them on the left and two on the right.
const CENTRE: f32 = (size::ACTIVITY_BAR - 2.0) / 2.0;
/// How much of a button's left side the window's resize grip covers, which the button leaves to the grip
/// so a press there still resizes the window.
const UNDER_THE_GRIP: f32 =
    (crate::components::resize_edges::EDGE - (CENTRE - BUTTON / 2.0)).max(0.0);
/// How large a mark is drawn in a button: `width="19"` on a 24 unit view box.
const MARK: f32 = 19.0;

/// The icon a rail button draws: one of the design's line marks, or a drawing of Unluminous's own for a plugin
/// that names a mark the design has no line version of.
#[derive(Clone, Copy)]
pub enum IconDrawer {
    Line(rux::Icon),
    Drawn(fn(&egui::Painter, Pos2, egui::Color32)),
    /// A mark taken from another icon set as SVG path data, and the points it is drawn across. `task-2280`.
    Svg(&'static crate::theme::svg_icon::SvgMark, f32),
}

/// A tool's button on the rail, as it was drawn this frame, so the window can open its flyout beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolButton<T> {
    pub tool: T,
    pub rect: Rect,
    pub hovered: bool,
    pub clicked: bool,
}

/// A button a crowded rail had no room for: its name, and what pressing it does. `None` for a tool.
pub type Hidden<A> = (String, Option<A>);

/// What the rail reported this frame.
///
/// Two things rather than one since `task-1697`: a **left** click is still the action the button
/// stands for, and a **right** click opens that panel's own menu — the four `Move to` rows and
/// `Reset Panel Layout`. The rail is a second place to reach a panel's menu because it is the one
/// place a panel can be reached when it is put away, and because a header that is being used as a
/// handle is a header somebody is already pointing at.
#[derive(Debug, Clone, PartialEq)]
pub struct RailOutcome<A, P, T> {
    pub chosen: Option<A>,
    /// A button was right clicked: where the pointer was, the button's name, and the panel it is about when
    /// it is one. Every button has a menu since `task-2404`, because every one can be unpinned; a panel's
    /// menu also holds its `Move to` rows.
    pub menu: Option<(Pos2, String, Option<P>)>,
    /// The empty part of the rail was right clicked, which opens the gallery of shortcuts. `task-2404`.
    pub gallery: Option<Pos2>,
    /// The tools' buttons as they were drawn, so the window can open a flyout beside one.
    pub tools: Vec<ToolButton<T>>,
    /// A button was carried to another place and let go: the `rail.order` setting that says the rail as it
    /// now is (`task-2340`).
    pub order: Option<String>,
    /// A button is being carried and the pointer has left the rail, so the window draws it under the pointer
    /// and shows where on the top bar it would go. `task-2404`.
    pub carrying: Option<String>,
    /// A button was carried out of the rail and let go: its name and where. The window moves it to the top bar
    /// when that is where it was let go. `task-2404`.
    pub dropped_outside: Option<(String, Pos2)>,
    /// `More shortcuts` was pressed: where, and the buttons the rail had no room for, by name with what each
    /// does. A tool has no action, and the menu offers it the gallery instead. `task-2404`.
    pub overflow: Option<(Pos2, Vec<Hidden<A>>)>,
}

impl<A, P, T> Default for RailOutcome<A, P, T> {
    fn default() -> Self {
        Self {
            chosen: None,
            menu: None,
            gallery: None,
            tools: Vec::new(),
            order: None,
            carrying: None,
            dropped_outside: None,
            overflow: None,
        }
    }
}

/// Whether `at` is off the rail, which is where a carried button stops being reordered and starts being moved.
fn off_the_rail(area: Rect, at: Pos2) -> bool {
    at.x > area.right() + 4.0 || at.y < area.top()
}

/// Draw the rail into `area`, and report what was pressed.
/// @param opacity - the window's own, which the rail's ground is painted at
/// @param top - the group counted down from the top of the rail
/// @param bottom - the group counted up from its corner, top to bottom
pub fn show<A: Clone, P: Copy, T: Copy>(
    ui: &mut egui::Ui,
    area: Rect,
    opacity: f32,
    top: &[Entry<A, P, T>],
    bottom: &[Entry<A, P, T>],
) -> RailOutcome<A, P, T> {
    let painter = ui.painter_at(area);
    painter.rect_filled(
        area,
        CornerRadius::ZERO,
        crate::theme::pane_ground(color::title_bar(), opacity),
    );
    // The groove down the rail's right hand edge: a dark line and a lit one beside it. Not under glass
    // (`task-2287`), where the rail sits on the window's glass and the panels beside it are what mark
    // where it ends.
    if !crate::theme::is_glass() {
        crate::components::chrome_kit::groove(
            &painter,
            Pos2::new(area.right() - 2.0, area.top()),
            Pos2::new(area.right() - 2.0, area.bottom()),
        );
    }
    // **The empty part of the rail opens the gallery** (`task-2404`). Added before the buttons, so a button
    // added after it takes the press when the pointer is on one.
    let empty = ui.interact(area, ui.id().with("rail-empty"), Sense::click());
    empty.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Side Bar"));
    let gallery = match empty.secondary_clicked() {
        true => empty.interact_pointer_pos().or_else(|| empty.hover_pos()),
        false => None,
    };
    let mut outcome = crate::components::chrome_kit::layer(ui, "rail", area, 0.0, |rux| {
        buttons(rux, area, top, bottom)
    });
    outcome.gallery = gallery;
    outcome
}

/// One button on the rail, whichever group it is in and whoever contributed it: its name, its icon,
/// whether it is showing, whether it can be pressed, the action pressing it performs, and the panel its
/// right click menu is about. The panel is `None` for a button with nowhere to be moved to.
pub struct Entry<A, P, T> {
    pub name: String,
    pub draw: IconDrawer,
    pub on: bool,
    pub enabled: bool,
    /// What a press does. `None` for a tool, whose press opens its flyout instead.
    pub action: Option<A>,
    pub panel: Option<P>,
    /// The tool it is, for a tool pinned to the rail. `task-2404`.
    pub tool: Option<T>,
}

/// Every button in the rail, drawn into one `rux` layer.
fn buttons<A: Clone, P: Copy, T: Copy>(
    rux: &mut rux::Rux<'_>,
    area: Rect,
    top: &[Entry<A, P, T>],
    bottom: &[Entry<A, P, T>],
) -> RailOutcome<A, P, T> {
    let mut outcome = RailOutcome::default();
    // Centred on the rail left of its groove (`task-2282`). The outer six points belong to
    // `components::resize_edges`, so the part of a button under them is drawn and not pressed: see
    // `UNDER_THE_GRIP`.
    let centre_x = area.left() + CENTRE;
    let (top_names, bottom_names) = (entry_names(top), entry_names(bottom));

    // **A button can be carried to another place on the rail** (`task-2340`). The one being carried is drawn
    // under the pointer, last, so it is over the rest; the others stay where they are, and an accent line
    // says where it would land.
    let carried = rux.ui.ctx().dragged_id();
    let pointer = rux.ui.ctx().pointer_latest_pos();
    let mut in_the_air: Option<(&Entry<A, P, T>, Pos2)> = None;
    let mut dropped: Option<(String, Pos2)> = None;
    let mut centres = places(area, top.len(), bottom.len());
    // **A crowded rail keeps every button reachable** (`task-2404`). When some of the top group has no room, the
    // last one that fits gives its place to `More shortcuts`, which lists the rest in a menu.
    let left_out = centres[..top.len()].iter().filter(|y| y.is_nan()).count();
    let more = match left_out {
        0 => None,
        _ => centres[..top.len()].iter().rposition(|y| !y.is_nan()).map(|last| {
            let y = centres[last];
            centres[last] = f32::NAN;
            Pos2::new(centre_x, y)
        }),
    };
    if let Some(centre) = more {
        let hidden: Vec<Hidden<A>> = top
            .iter()
            .zip(centres.iter())
            .filter(|(_, y)| y.is_nan())
            .map(|(entry, _)| (entry.name.clone(), entry.action.clone()))
            .collect();
        let pressed = rail_button(
            rux,
            centre,
            "More shortcuts",
            IconDrawer::Line(rux::Icon::Dots),
            (false, true, true),
        );
        if pressed.clicked {
            outcome.overflow =
                Some((Pos2::new(area.right() + 4.0, centre.y - BUTTON / 2.0), hidden));
        }
    }
    for (entry, y) in top.iter().chain(bottom.iter()).zip(centres) {
        let centre = Pos2::new(centre_x, y);
        // A button that would not fit is not drawn: the rail is as tall as the window and a button half off
        // the end, or over a button of the other group, reads as a fault rather than as a full rail.
        if y.is_nan()
            || centre.y - BUTTON / 2.0 < area.top()
            || centre.y + BUTTON / 2.0 > area.bottom()
        {
            continue;
        }
        if carried.is_some_and(|id| id == button_id(rux, &entry.name)) {
            in_the_air = Some((entry, centre));
            continue;
        }
        press(rux, entry, centre, &mut outcome, &mut dropped);
    }
    if let Some((entry, rest)) = in_the_air {
        match pointer.filter(|at| off_the_rail(area, *at)) {
            // Carried off the rail, towards the top bar (`task-2404`): it waits in its own place and the window
            // draws it under the pointer.
            Some(_) => {
                press(rux, entry, rest, &mut outcome, &mut dropped);
                outcome.carrying = Some(entry.name.clone());
            }
            None => {
                let y = pointer.map_or(rest.y, |at| at.y).clamp(
                    area.top() + MARGIN + BUTTON / 2.0,
                    area.bottom() - MARGIN - BUTTON / 2.0,
                );
                press(rux, entry, Pos2::new(centre_x, y), &mut outcome, &mut dropped);
                if let Some(at) = pointer {
                    let slot = landing(area, &top_names, &bottom_names, &entry.name, at.y);
                    insertion_mark(rux.ui.painter(), area, slot.mark);
                }
            }
        }
    }
    if let Some((name, at)) = dropped {
        match off_the_rail(area, at) {
            true => outcome.dropped_outside = Some((name, at)),
            false => {
                let slot = landing(area, &top_names, &bottom_names, &name, at.y);
                outcome.order = Some(order_text(&slot.top, &slot.bottom));
            }
        }
    }
    outcome
}

/// The id a rail button's response has, which is how the button being carried is known before it is drawn.
fn button_id(rux: &rux::Rux<'_>, name: &str) -> egui::Id {
    rux.ui.id().with(("activity", name))
}

/// Draw one button at `centre` and take in what was done to it.
fn press<A: Clone, P: Copy, T: Copy>(
    rux: &mut rux::Rux<'_>,
    entry: &Entry<A, P, T>,
    centre: Pos2,
    outcome: &mut RailOutcome<A, P, T>,
    dropped: &mut Option<(String, Pos2)>,
) {
    // A tool whose flyout is open has no tooltip: the flyout's heading already names it, and the tooltip would
    // be drawn over the flyout.
    let hint = !(entry.tool.is_some() && entry.on);
    let pressed =
        rail_button(rux, centre, &entry.name, entry.draw, (entry.on, entry.enabled, hint));
    if pressed.clicked {
        outcome.chosen = entry.action.clone();
    }
    if let Some(tool) = entry.tool {
        outcome.tools.push(ToolButton {
            tool,
            rect: Rect::from_center_size(centre, Vec2::splat(BUTTON)),
            hovered: pressed.hovered,
            clicked: pressed.clicked_at_all,
        });
    }
    if let Some(at) = pressed.menu {
        outcome.menu = Some((at, entry.name.clone(), entry.panel));
    }
    if let Some(at) = pressed.dropped {
        *dropped = Some((entry.name.clone(), at));
    }
}

/// The names of a group's buttons, top to bottom, which is what [`landing`] is given.
pub fn entry_names<A, P, T>(group: &[Entry<A, P, T>]) -> Vec<String> {
    group.iter().map(|one| one.name.clone()).collect()
}

/// The buttons at the top of the rail, and the ones at the bottom.
pub type Groups<A, P, T> = (Vec<Entry<A, P, T>>, Vec<Entry<A, P, T>>);

/// The two groups with the unpinned buttons left out, in the order `order` asks for.
/// @param top - the top group in its default order
/// @param bottom - the bottom group in its default order
/// @param hidden - the names of the buttons that are not drawn, so the ones below them close up
/// @param order - the setting [`arranged`] reads
pub fn arrange_entries<A, P, T>(
    mut top: Vec<Entry<A, P, T>>,
    mut bottom: Vec<Entry<A, P, T>>,
    hidden: &[String],
    order: &str,
) -> Groups<A, P, T> {
    let shown =
        |entry: &Entry<A, P, T>| !hidden.iter().any(|name| name.eq_ignore_ascii_case(&entry.name));
    top.retain(shown);
    bottom.retain(shown);
    let (top_names, bottom_names) = arranged(&entry_names(&top), &entry_names(&bottom), order);
    let mut every: Vec<Entry<A, P, T>> = top.into_iter().chain(bottom).collect();
    let mut take = |wanted: Vec<String>| {
        wanted
            .iter()
            .filter_map(|name| {
                let at = every.iter().position(|one| one.name == *name)?;
                Some(every.remove(at))
            })
            .collect::<Vec<Entry<A, P, T>>>()
    };
    let top = take(top_names);
    let bottom = take(bottom_names);
    (top, bottom)
}

/// A shortcut's mark drawn at `centre` across `size` points, which the gallery's cards and the top bar's chips
/// use. A drawing of Unluminous's own is drawn at its own size.
pub fn paint_mark(
    rux: &mut rux::Rux<'_>,
    mark: IconDrawer,
    centre: Pos2,
    size: f32,
    tint: egui::Color32,
) {
    match mark {
        IconDrawer::Line(line) => rux.mark(rux::Mark::new(line, size), centre, tint),
        IconDrawer::Drawn(paint) => icon::crisp(rux.ui.painter(), centre, tint, 1.2, paint),
        IconDrawer::Svg(svg, own) => {
            svg_icon::paint(rux.ui.painter(), centre, own * size / MARK, svg, tint)
        }
    }
}

/// The middle of each button, top group first and then the bottom group, both top to bottom. The top group
/// is counted down from the top of the rail and the bottom group up from its bottom, so the last button of
/// the bottom group is always in the corner however many there are.
///
/// **The two groups never draw over each other** (`task-2404`). Pinning the top bar's tools to the rail made a top
/// group long enough to run into the bottom one in a 720 point window, and a button was drawn on top of another.
/// So the buttons close up first, down to [`TIGHTEST`] apart, and a top group button that would still reach the
/// bottom group is not drawn: its place is `NaN`, which the caller passes over.
fn places(area: Rect, top: usize, bottom: usize) -> Vec<f32> {
    let step = step_for(area, top, bottom);
    let downwards = (0..top).map(|index| area.top() + MARGIN + BUTTON / 2.0 + index as f32 * step);
    let upwards = (0..bottom)
        .map(|index| area.bottom() - MARGIN - BUTTON / 2.0 - (bottom - 1 - index) as f32 * step);
    let upwards: Vec<f32> = upwards.collect();
    // Where the bottom group starts, less the gap kept between the groups.
    let limit =
        upwards.first().map_or(area.bottom() - MARGIN, |first| first - BUTTON / 2.0 - GROUP_GAP);
    downwards.map(|y| if y + BUTTON / 2.0 > limit { f32::NAN } else { y }).chain(upwards).collect()
}

/// The least room kept between the rail's two groups.
const GROUP_GAP: f32 = 12.0;
/// The closest two buttons are put when the rail is crowded: two points between them.
const TIGHTEST: f32 = BUTTON + 2.0;

/// How far apart the rail's buttons are: [`STEP`] while both groups fit with room between them, and less, down to
/// [`TIGHTEST`], when they would not. Placing and dropping both ask this, so a drop lands where the line is drawn.
fn step_for(area: Rect, top: usize, bottom: usize) -> f32 {
    let room = area.height() - 2.0 * MARGIN;
    let count = top + bottom;
    if count < 2 {
        return STEP;
    }
    let gap = if top > 0 && bottom > 0 { GROUP_GAP } else { 0.0 };
    let groups = usize::from(top > 0) + usize::from(bottom > 0);
    // Each group is its first button and a step for each one after it.
    let fits = (room - gap - groups as f32 * BUTTON) / (count - groups) as f32;
    fits.clamp(TIGHTEST, STEP)
}

/// The two groups' names in the order `order` asks for, given the default groups.
///
/// `order` is the `rail.order` setting: names from the top of the rail down, the top group, then a `|`, then
/// the bottom group. A name it gives that is not a button is passed over. A button it does not name stays in
/// its default group: after the named ones at the top, and above them at the bottom, so a button that is new
/// to the rail never takes a place somebody chose for another.
pub fn arranged(top: &[String], bottom: &[String], order: &str) -> (Vec<String>, Vec<String>) {
    if order.trim().is_empty() {
        return (top.to_vec(), bottom.to_vec());
    }
    let (asked_top, asked_bottom) = order.split_once('|').unwrap_or((order, ""));
    let every: Vec<&String> = top.iter().chain(bottom).collect();
    let mut used: Vec<String> = Vec::new();
    let mut named = |asked: &str| {
        let mut found = Vec::new();
        for name in asked.split(',').map(str::trim) {
            let known = every.iter().any(|one| one.as_str() == name);
            if known && !used.iter().any(|one| one == name) {
                used.push(name.to_owned());
                found.push(name.to_owned());
            }
        }
        found
    };
    let mut new_top = named(asked_top);
    let new_bottom = named(asked_bottom);
    let unnamed = |group: &[String]| -> Vec<String> {
        group.iter().filter(|name| !used.contains(name)).cloned().collect()
    };
    new_top.extend(unnamed(top));
    let mut new_bottom_group = unnamed(bottom);
    new_bottom_group.extend(new_bottom);
    (new_top, new_bottom_group)
}

/// The `rail.order` setting that says these two groups, top to bottom in each.
pub fn order_text(top: &[String], bottom: &[String]) -> String {
    format!("{} | {}", top.join(", "), bottom.join(", "))
}

/// Where a button carried to some height lands: the two groups as they would be, and the height of the line
/// that says so.
pub struct Landing {
    pub top: Vec<String>,
    pub bottom: Vec<String>,
    pub mark: f32,
}

/// Work out where the button `carried` lands when it is let go at height `y`.
///
/// Every gap a button could go into is a candidate, in both groups, and the one nearest the pointer wins: the
/// gap above each button, and the one after the last button of each group. So a button carried down past the
/// top group's last one, into the empty middle of the rail, joins whichever group is nearer.
///
/// The gaps are the ones on the rail as it is drawn while the button is carried, which is with every other
/// button where it was and the carried one's own place still counted, because those are the gaps a person
/// sees. Taking the button out first would put every gap below it one place higher than the line drawn.
pub fn landing(area: Rect, top: &[String], bottom: &[String], carried: &str, y: f32) -> Landing {
    let step = step_for(area, top.len(), bottom.len());
    let half_gap = (step - BUTTON) / 2.0;
    // The gap above top button `index`, and after the last one at `index == top.len()`.
    let top_gaps = (0..=top.len())
        .map(|index| (false, index, area.top() + MARGIN + index as f32 * step - half_gap));
    // The gap above bottom button `index`, and below the corner one at `index == bottom.len()`.
    let count = bottom.len() as f32;
    let bottom_gaps = (0..=bottom.len()).map(|index| {
        (true, index, area.bottom() - MARGIN - (count - index as f32) * step + half_gap)
    });
    let (in_bottom, mut index, mark) = top_gaps
        .chain(bottom_gaps)
        .min_by(|one, other| (one.2 - y).abs().total_cmp(&(other.2 - y).abs()))
        .unwrap_or((false, top.len(), area.top() + MARGIN));
    // A gap below the carried button's own place in the same group moves up one once it is taken out.
    let was = match in_bottom {
        true => bottom.iter().position(|name| name == carried),
        false => top.iter().position(|name| name == carried),
    };
    if was.is_some_and(|was| was < index) {
        index -= 1;
    }
    let mut top: Vec<String> = top.iter().filter(|name| *name != carried).cloned().collect();
    let mut bottom: Vec<String> = bottom.iter().filter(|name| *name != carried).cloned().collect();
    match in_bottom {
        true => bottom.insert(index.min(bottom.len()), carried.to_owned()),
        false => top.insert(index.min(top.len()), carried.to_owned()),
    }
    Landing { top, bottom, mark }
}

/// The two point accent line across the rail that says where a carried button would land, which is the mark
/// a carried tab draws between two tabs (`file_tabs::insertion_mark`).
pub fn insertion_mark(painter: &egui::Painter, area: Rect, y: f32) {
    let y = y.clamp(area.top() + 2.0, area.bottom() - 2.0);
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(area.left() + 4.0, y - 1.0),
            Vec2::new(area.width() - 10.0, 2.0),
        ),
        CornerRadius::same(1),
        color::accent(),
    );
}

/// The drawing behind a `pane.icon` name.
///
/// An application that reads these names out of a file checks them first, so the fallback is a mistake in it.
pub fn pane_icon(name: &str) -> fn(&egui::Painter, Pos2, egui::Color32) {
    match name {
        "board" => icon::board,
        "folder" => icon::folder,
        "terminal" => icon::terminal,
        "run" => icon::run,
        "bug" => icon::bug,
        "clock" => icon::clock,
        "branch" => icon::branch,
        "tick" => icon::tick,
        "plus" => icon::plus,
        "image" => icon::image,
        "chat" => icon::chat,
        "database" => icon::database,
        "table" => icon::table,
        "design" => icon::design,
        "document" => icon::document,
        "blocks" => icon::blocks,
        _ => icon::board,
    }
}

/// The mark a plugin's button draws: the design's line mark where it has one for the name, and Unluminous's own
/// drawing for the rest.
pub fn rail_mark(name: &str) -> IconDrawer {
    match name {
        "board" => IconDrawer::Svg(&svg_icon::LIST_TODO, MARK),
        "design" => IconDrawer::Svg(&svg_icon::PAINTBRUSH_VERTICAL, MARK),
        "blocks" => IconDrawer::Svg(&svg_icon::BLOCKS, MARK),
        "folder" => IconDrawer::Line(rux::Icon::Project),
        "terminal" => IconDrawer::Line(rux::Icon::Terminal),
        "run" => IconDrawer::Line(rux::Icon::RunTile),
        "bug" => IconDrawer::Svg(&svg_icon::DEBUG_CONTINUE, 17.0),
        "branch" => IconDrawer::Line(rux::Icon::Git),
        "chat" => IconDrawer::Line(rux::Icon::Bubble),
        "database" => IconDrawer::Line(rux::Icon::Database),
        other => IconDrawer::Drawn(pane_icon(other)),
    }
}

/// What one button in the rail reported.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Pressed {
    clicked: bool,
    /// A press on the button whether or not it is enabled, which opens a tool's flyout and keeps it open.
    clicked_at_all: bool,
    /// The pointer is on the button.
    hovered: bool,
    /// Where the pointer was when it was right clicked, which opens the panel's own menu.
    menu: Option<Pos2>,
    /// Where the pointer was when the button was let go after being carried. `task-2340`.
    dropped: Option<Pos2>,
}

/// One button in the rail: round, carved into the rail while what it opens is open, and a line mark.
///
/// `task-2241`, the Editing code design: `width: 34px; height: 34px; border-radius: 50%`, carved with
/// `--in-sm` and the mark in the strong ink while the pane is showing, no surface and the quiet ink while it
/// is not. The pointer turns the mark the sky colour.
fn rail_button(
    rux: &mut rux::Rux<'_>,
    centre: Pos2,
    name: &str,
    draw: IconDrawer,
    (on, enabled, hint): (bool, bool, bool),
) -> Pressed {
    let hit = Rect::from_center_size(centre, Vec2::splat(BUTTON));
    let pressable = Rect::from_min_max(Pos2::new(hit.left() + UNDER_THE_GRIP, hit.top()), hit.max);
    // **Every button can be carried**, a dimmed one too, because where it sits is not about whether it can be
    // pressed now (`task-2340`). egui does not count a press that moved as a click, so carrying one never
    // presses it.
    // A dimmed button is still pressed and right clicked (`task-2404`): a tool's flyout says why it cannot
    // apply, and any button can be unpinned. A press on a dimmed pane button does nothing, see `press`.
    let sense = Sense::click_and_drag();
    let response = rux.ui.interact(pressable, rux.ui.id().with(("activity", name)), sense);
    let response = match hint {
        true => response.with_hint(name),
        false => response,
    };
    let chat = crate::components::chrome_kit::chat();
    let ink = rux.theme().ink;
    if on {
        rux.chrome.surface(hit, BUTTON / 2.0, chat.well, chat.carved_sm());
    }
    let tint = if !enabled {
        ink.i400.gamma_multiply(0.45)
    } else if response.hovered() {
        chat.sky
    } else if on {
        ink.i900
    } else {
        ink.i400
    };
    match draw {
        IconDrawer::Line(mark) => rux.mark(rux::Mark::new(mark, MARK), centre, tint),
        IconDrawer::Drawn(paint) => icon::crisp(rux.ui.painter(), centre, tint, 1.2, paint),
        IconDrawer::Svg(mark, size) => svg_icon::paint(rux.ui.painter(), centre, size, mark, tint),
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, on, name));
    Pressed {
        clicked: enabled && response.clicked(),
        clicked_at_all: response.clicked(),
        hovered: response.hovered(),
        menu: match response.secondary_clicked() {
            true => response.interact_pointer_pos().or_else(|| response.hover_pos()),
            false => None,
        },
        dropped: match response.drag_stopped() {
            true => response.interact_pointer_pos().or_else(|| rux.ui.ctx().pointer_latest_pos()),
            false => None,
        },
    }
}

// The rail's own constants are checked against each other here rather than in a test, because
// every value involved is known at compile time: clippy is right that a runtime `assert!` on
// them can only ever pass or fail the same way, so a build fails before it ever draws a rail
// that could not fit its own buttons.
const _: () = assert!(size::ACTIVITY_BAR >= BUTTON + 4.0, "a button has to fit inside it");
// The button starts where the window's own left resize grip stops, so the two never overlap.
const _: () = assert!(
    crate::components::resize_edges::EDGE + BUTTON <= size::ACTIVITY_BAR,
    "the button has to fit clear of the resize grip"
);

#[cfg(test)]
mod order_tests {
    use super::{arranged, landing, order_text, BUTTON, MARGIN, STEP};

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|one| (*one).to_owned()).collect()
    }

    fn defaults() -> (Vec<String>, Vec<String>) {
        (
            names(&["Project", "Editing Area", "Version Control", "Realm"]),
            names(&["Debug tile", "Run tile", "Terminal tile"]),
        )
    }

    #[test]
    fn an_empty_order_is_the_order_the_rail_always_had() {
        let (top, bottom) = defaults();
        assert_eq!(arranged(&top, &bottom, ""), (top.clone(), bottom.clone()));
        assert_eq!(arranged(&top, &bottom, "  "), (top, bottom));
    }

    #[test]
    fn an_order_moves_buttons_between_groups_and_unnamed_ones_keep_their_group() {
        let (top, bottom) = defaults();
        let (new_top, new_bottom) =
            arranged(&top, &bottom, "Terminal tile, Realm | Project, Nothing Like This");
        assert_eq!(new_top, names(&["Terminal tile", "Realm", "Editing Area", "Version Control"]));
        // An unnamed bottom button is above the named ones, so the named one keeps the corner.
        assert_eq!(new_bottom, names(&["Debug tile", "Run tile", "Project"]));
    }

    #[test]
    fn a_name_given_twice_is_placed_once() {
        let (top, bottom) = defaults();
        let (new_top, new_bottom) = arranged(&top, &bottom, "Realm, Realm | Realm");
        assert_eq!(new_top.iter().filter(|one| *one == "Realm").count(), 1);
        assert!(!new_bottom.contains(&"Realm".to_owned()));
    }

    #[test]
    fn the_order_text_reads_back_as_the_same_order() {
        let top = names(&["Realm", "Project", "Editing Area", "Version Control"]);
        let bottom = names(&["Terminal tile", "Debug tile", "Run tile"]);
        let (all_top, all_bottom) = defaults();
        let text = order_text(&top, &bottom);
        assert_eq!(
            text,
            "Realm, Project, Editing Area, Version Control | Terminal tile, Debug tile, Run tile"
        );
        assert_eq!(arranged(&all_top, &all_bottom, &text), (top, bottom));
    }

    /// `task-2404`: a long top group in a short window closes up, and never draws over the bottom group.
    #[test]
    fn a_crowded_rail_closes_up_and_never_draws_one_group_over_the_other() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(36.0, 400.0));
        let roomy = super::places(area, 4, 3);
        assert_eq!(roomy[1] - roomy[0], STEP, "with room, the usual step");
        let crowded = super::places(area, 12, 4);
        let drawn: Vec<f32> = crowded.iter().copied().filter(|y| !y.is_nan()).collect();
        assert!(drawn.len() < 16, "some of the top group is not drawn");
        let first_bottom = crowded[12];
        let last_top =
            crowded[..12].iter().copied().filter(|y| !y.is_nan()).fold(f32::MIN, f32::max);
        assert!(last_top + BUTTON / 2.0 + super::GROUP_GAP <= first_bottom - BUTTON / 2.0 + 0.01);
        assert!(drawn.windows(2).all(|pair| pair[1] - pair[0] >= super::TIGHTEST - 0.01));
    }

    #[test]
    fn a_button_lands_in_the_gap_nearest_where_it_was_let_go() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(36.0, 600.0));
        let (top, bottom) = defaults();
        let centre = |index: usize| MARGIN + BUTTON / 2.0 + index as f32 * STEP;
        // Down past Version Control: the gap under it, which is above Realm.
        let down = landing(area, &top, &bottom, "Project", centre(2) + STEP / 2.0);
        assert_eq!(down.top, names(&["Editing Area", "Version Control", "Project", "Realm"]));
        assert_eq!(down.bottom, bottom);
        // Up to the very top.
        let up = landing(area, &top, &bottom, "Realm", 0.0);
        assert_eq!(up.top, names(&["Realm", "Project", "Editing Area", "Version Control"]));
        // Into the corner of the bottom group.
        let corner = landing(area, &top, &bottom, "Project", area.bottom());
        assert_eq!(corner.top, names(&["Editing Area", "Version Control", "Realm"]));
        assert_eq!(corner.bottom, names(&["Debug tile", "Run tile", "Terminal tile", "Project"]));
        // Let go where it already is, and nothing moves.
        let still = landing(area, &top, &bottom, "Editing Area", centre(1));
        assert_eq!(still.top, top);
    }
}
