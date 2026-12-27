//! Which side of the window each panel is on, and the arithmetic that turns that into rectangles.
//!
//! `task-1697` asks that a panel be dragged to any edge of the window and snap there, so the shape of
//! the window stopped being a run of `let`s in `UnluminousApp::ui` and became a value. This module is that
//! value and the one function that lays it out; `components::dock` is what a person sees while a panel
//! is in the air, and `tasks/task-1697-panel-docking-tdd.md` is the design.
//!
//! Nothing here draws and nothing here reads the window. [`regions`] takes a rectangle and gives back
//! a rectangle for each panel, so all of it is tested with no window, no graphics card and no fonts.
//!
//! ## The three rules that settle every awkward case
//!
//! **Order is screen order, always along x.** On the left, order 0 is the outermost column; on the
//! right, order 0 is the column nearest the editing area, because on the right "left to right" starts
//! in the middle. In a top or bottom strip the panels are columns as well. One axis everywhere, so
//! "where in this side did the pointer let go" is one comparison — the same one
//! `file_tabs::Strip::position_at` already makes about a tab.
//!
//! **Each corner of the window belongs to one of the two sides that meet there.** By default all four
//! belong to the strips, so the strips are taken across the whole width and the columns come out of what
//! is left. That is what Unluminous did before any of this: the terminal spans the whole width of the panes,
//! including under the explorer, which is also what the reference editor's bottom tool window does.
//! `task-2198` asks for the other choice as well: *"When I rearrange a panel, I should be allowed to choose
//! to fill an entire side/bottom/top. E.g. right now if I have agent tasks open at the bottom, I'm not able
//! to have Agent chat fill the entire side."* A side that **fills** owns both of its corners, so a column
//! that fills runs from the top of the window to the bottom and the strips stop at its edge. See
//! [`Layout::fills`].
//!
//! **A panel carries two measurements and the side decides which is read.** A width for when it is a
//! column at the side, a height for when it is in a strip. One number cannot be both: the terminal is
//! 260 points tall along the bottom, and a 260 point wide column on the right is half a terminal.

use std::fmt::Debug;
use std::hash::Hash;
use std::marker::PhantomData;

use egui::{Pos2, Rect};
use unluminous_core::manifest::Values;

/// The panels an application can dock. It implements this on an enum of its own: the panels it always has, and
/// one more variant holding a slot number for the panes it only learns about when it runs, such as a plugin's.
///
/// [`Layout`] keeps an array with a place for each, of a length the application chooses, so a layout is `Copy`
/// and allocates nothing: one is built and thrown away several times a frame.
pub trait DockPanel: Copy + Eq + Hash + Debug + 'static {
    /// The panels the application always has, in the order of their [`DockPanel::index`].
    const FIXED: &'static [Self];
    /// Where this panel is in the arrays: the fixed ones first, then the contributed slots.
    fn index(self) -> usize;
    /// The panel in contributed slot `slot`.
    fn contributed(slot: usize) -> Self;
    /// What the settings file and the divider's id call it: lower case, one word.
    fn name(self) -> &'static str;
    /// What a person reads.
    fn label(self) -> &'static str;
    /// The side a fixed panel starts on, and where in that side.
    fn home(self) -> (Side, usize);
    /// Names an older settings file may hold it under, read when the current name is not there.
    fn older_names(self) -> &'static [&'static str] {
        &[]
    }
}

/// How large each panel asks to be. A width is read when it is a column, a height when it is in a strip.
pub trait PanelSizes<P> {
    fn width_of(&self, panel: P) -> f32;
    fn height_of(&self, panel: P) -> f32;
    /// The narrowest it may be drawn beside another panel in a strip.
    fn min_width_of(&self, panel: P) -> f32;
}

/// Every panel there is: the fixed ones, then `contributed` more, as far as `slots` places go.
fn every_panel<P: DockPanel>(contributed: usize, slots: usize) -> Vec<P> {
    let mut found = P::FIXED.to_vec();
    let room = slots.saturating_sub(P::FIXED.len());
    found.extend((0..contributed.min(room)).map(P::contributed));
    found
}

/// The edge a panel is docked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Side::Left => "Left",
            Side::Right => "Right",
            Side::Top => "Top",
            Side::Bottom => "Bottom",
        }
    }

    pub fn from_name(name: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|side| side.name() == name)
    }

    /// True for the two sides whose panels are columns of their own width: left and right.
    ///
    /// The other two are strips across the whole width, where a panel's **height** is what is read
    /// and the last column fills what is left over.
    pub fn is_a_column(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    /// True for the two sides that are taken across the whole width.
    ///
    /// The other half of [`Self::is_a_column`], written out because "not a column" reads as a denial
    /// where "a strip" is the thing itself, and because the rule that one tile shows at a time is a rule
    /// about a strip.
    pub fn is_a_strip(self) -> bool {
        !self.is_a_column()
    }

    /// The side facing this one across the window.
    ///
    /// Which is who a divider takes room **from** when there is no editing area between the two — see
    /// [`fill_the_depth`] and `UnluminousApp::move_a_divider_with_no_editor`.
    pub fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
        }
    }
}

/// A corner of the window, which is where a column and a strip meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] =
        [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];

    fn index(self) -> usize {
        match self {
            Corner::TopLeft => 0,
            Corner::TopRight => 1,
            Corner::BottomLeft => 2,
            Corner::BottomRight => 3,
        }
    }

    /// What the settings file calls it.
    pub fn name(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }

    /// The strip and the column that meet here, in that order.
    pub fn sides(self) -> (Side, Side) {
        match self {
            Corner::TopLeft => (Side::Top, Side::Left),
            Corner::TopRight => (Side::Top, Side::Right),
            Corner::BottomLeft => (Side::Bottom, Side::Left),
            Corner::BottomRight => (Side::Bottom, Side::Right),
        }
    }

    /// The two corners at the ends of `side`.
    pub fn of(side: Side) -> [Corner; 2] {
        match side {
            Side::Left => [Corner::TopLeft, Corner::BottomLeft],
            Side::Right => [Corner::TopRight, Corner::BottomRight],
            Side::Top => [Corner::TopLeft, Corner::TopRight],
            Side::Bottom => [Corner::BottomLeft, Corner::BottomRight],
        }
    }

    /// The side that is not `side` of the two that meet here.
    fn other(self, side: Side) -> Side {
        let (strip, column) = self.sides();
        match side == strip {
            true => column,
            false => strip,
        }
    }
}

/// Which side each panel is on, and where in that side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout<P, const N: usize> {
    sides: [Side; N],
    orders: [usize; N],
    /// Which side owns each corner of the window, by [`Corner::index`].
    ///
    /// The strips own all four until somebody asks for a side to fill. A side that owns both of its corners
    /// runs the whole length of its edge, and the side meeting it at each corner stops where it starts.
    corners: [Side; 4],
    /// How many of the plugin slots hold a pane.
    ///
    /// A slot with nothing in it is **not a panel on any side**: it is not in `panels_on`, it takes no
    /// room and no divider is drawn for it. Without this the default layout would have four panes on the
    /// right that nobody contributed. Set by the window from `plugins::Surfaces` when the plugins are
    /// read, so switching a plugin off takes its pane out of the layout in the same frame.
    plugin_panes: u8,
    panels: PhantomData<P>,
}

impl<P: DockPanel, const N: usize> Default for Layout<P, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P: DockPanel, const N: usize> Layout<P, N> {
    /// How many contributed panes there is a place for.
    const CONTRIBUTED: usize = N - P::FIXED.len();

    /// The arrangement before anybody has moved anything: each fixed panel at its [`DockPanel::home`], and the
    /// places for contributed panes on the right, taking no room until there are some.
    pub fn new() -> Self {
        let mut sides = [Side::Right; N];
        let mut orders = [0; N];
        for panel in P::FIXED {
            (sides[panel.index()], orders[panel.index()]) = panel.home();
        }
        let corners = [Side::Top, Side::Top, Side::Bottom, Side::Bottom];
        Self { sides, orders, corners, plugin_panes: 0, panels: PhantomData }
    }

    /// Which side owns `corner`.
    pub fn owner_of(&self, corner: Corner) -> Side {
        self.corners[corner.index()]
    }

    /// Whether `side` runs the whole length of its edge of the window, which is owning both of its corners.
    ///
    /// The top and the bottom do until a column is made to fill; the left and the right do not until
    /// somebody asks. A column that fills is as tall as the window, with the strips stopping at its edge, and
    /// a strip that fills is as wide as the window, with the columns stopping at its edge.
    pub fn fills(&self, side: Side) -> bool {
        Corner::of(side).into_iter().all(|corner| self.owner_of(corner) == side)
    }

    /// Make `side` run the whole length of its edge, or give both of its corners to the sides it meets there.
    pub fn fill(&mut self, side: Side, fill: bool) {
        for corner in Corner::of(side) {
            self.corners[corner.index()] = match fill {
                true => side,
                false => corner.other(side),
            };
        }
    }

    /// The same, on a copy. What the preview of a drop onto a `Fill whole side` target is painted from.
    pub fn filling(&self, side: Side) -> Self {
        let mut copy = *self;
        copy.fill(side, true);
        copy
    }

    /// How many panes the plugins that are switched on contribute.
    pub fn plugin_panes(&self) -> usize {
        self.plugin_panes as usize
    }

    /// Say how many contributed panes there are, and where each one asked to be docked.
    ///
    /// `sides` is what the manifests said, and it is used only for a slot the settings file has not
    /// spoken about: once somebody has dragged a pane, where they left it wins over what its manifest
    /// asked for, which is the rule every panel already follows.
    pub fn set_plugin_panes(&mut self, sides: &[Side], already_placed: &[bool]) {
        self.plugin_panes = (sides.len().min(Self::CONTRIBUTED)) as u8;
        for (slot, side) in sides.iter().enumerate().take(Self::CONTRIBUTED) {
            if !already_placed.get(slot).copied().unwrap_or(false) {
                self.sides[P::contributed(slot).index()] = *side;
            }
        }
        for side in Side::ALL {
            self.tidy(side);
        }
    }

    pub fn side_of(&self, panel: P) -> Side {
        self.sides[panel.index()]
    }

    pub fn order_of(&self, panel: P) -> usize {
        self.orders[panel.index()]
    }

    /// The panels docked to `side`, in screen order.
    pub fn panels_on(&self, side: Side) -> Vec<P> {
        let mut found: Vec<P> = every_panel::<P>(self.plugin_panes as usize, N)
            .into_iter()
            .filter(|panel| self.side_of(*panel) == side)
            .collect();
        found.sort_by_key(|panel| self.order_of(*panel));
        found
    }

    /// Move `panel` to `side`. `position` is where in that side, counting the panels already there
    /// **without** this one, so it is a plain insertion index; `None` puts it at the end.
    pub fn dock(&mut self, panel: P, side: Side, position: Option<usize>) {
        let others: Vec<P> =
            self.panels_on(side).into_iter().filter(|other| *other != panel).collect();
        let at = position.unwrap_or(others.len()).min(others.len());
        let from = self.side_of(panel);
        self.sides[panel.index()] = side;
        // Everyone already there gets an odd number and the newcomer the even one that puts it where
        // it was asked for; `tidy` then squashes them back down to `0..n`. Simpler than shuffling
        // each neighbour by hand, and it cannot leave two panels sharing an order.
        for (index, other) in others.iter().enumerate() {
            self.orders[other.index()] = index * 2 + 1;
        }
        self.orders[panel.index()] = at * 2;
        self.tidy(side);
        if from != side {
            self.tidy(from);
        }
    }

    /// The same move, on a copy. This is what the preview is painted from: the layout as it would be
    /// after the drop, laid out by the same [`regions`] that will lay it out for real.
    pub fn with(&self, panel: P, side: Side, position: Option<usize>) -> Self {
        let mut copy = *self;
        copy.dock(panel, side, position);
        copy
    }

    /// Put every panel back where it started.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Renumber one side `0..n`, keeping the order the panels are already in.
    ///
    /// The two invariants this keeps are `OpenFiles::tidy`'s two, restated: no gaps, and no two
    /// panels on one side sharing an order.
    fn tidy(&mut self, side: Side) {
        for (index, panel) in self.panels_on(side).into_iter().enumerate() {
            self.orders[panel.index()] = index;
        }
    }

    /// Read the arrangement out of the settings file, falling back to the default for anything it
    /// does not name — so a file written by an older Unluminous opens as the layout that Unluminous had.
    pub fn read_from(values: &Values) -> Self {
        Self::read_from_with(values, &[])
    }

    /// The same, with the names of the panes plugins contributed, in slot order.
    ///
    /// A contributed pane's side is recorded against its own `<plugin id>/<pane id>` rather than against
    /// its slot number, so installing a second plugin does not move the first one's pane to wherever the
    /// second one's was left.
    pub fn read_from_with(values: &Values, plugin_panes: &[String]) -> Self {
        let mut layout = Self::read_built_in(values);
        // The panes it was told the names of exist, so the dock lays them out. A layout read with names and left
        // knowing none is the fault `task-2327` found: every plugin pane switched on and drawn nowhere.
        layout.plugin_panes = plugin_panes.len().min(Self::CONTRIBUTED) as u8;
        for (slot, key) in plugin_panes.iter().enumerate().take(Self::CONTRIBUTED) {
            let panel = P::contributed(slot);
            if let Some(name) = values.text(&format!("panes.{key}.side")) {
                if let Some(side) = Side::from_name(name.trim()) {
                    layout.sides[panel.index()] = side;
                }
            }
            if let Some(order) = values.number(&format!("panes.{key}.order")) {
                layout.orders[panel.index()] = order.max(0.0) as usize;
            }
        }
        for side in Side::ALL {
            layout.tidy(side);
        }
        layout
    }

    fn read_built_in(values: &Values) -> Self {
        let mut layout = Self::new();
        for &panel in P::FIXED {
            // A panel that has been renamed is read under its old name when the new one is not there. The new
            // name is what is written.
            let read = |measure: &str| {
                std::iter::once(panel.name())
                    .chain(panel.older_names().iter().copied())
                    .find_map(|name| values.text(&format!("panes.{name}.{measure}")))
            };
            if let Some(name) = read("side") {
                if let Some(side) = Side::from_name(name.trim()) {
                    layout.sides[panel.index()] = side;
                }
            }
            if let Some(order) = read("order").and_then(|order| order.trim().parse::<f32>().ok()) {
                layout.orders[panel.index()] = order.max(0.0) as usize;
            }
        }
        // Which side owns each corner. Only one of the two sides that meet there is accepted, so a file
        // edited by hand into an impossible shape falls back to the default for that corner.
        for corner in Corner::ALL {
            if let Some(name) = values.text(&format!("panes.corner.{}", corner.name())) {
                let (strip, column) = corner.sides();
                match Side::from_name(name.trim()) {
                    Some(side) if side == strip || side == column => {
                        layout.corners[corner.index()] = side;
                    }
                    _ => {}
                }
            }
        }
        for side in Side::ALL {
            layout.tidy(side);
        }
        layout
    }

    pub fn write_into(&self, values: &mut Values) {
        self.write_into_with(values, &[]);
    }

    /// The same, with the names of the panes plugins contributed, in slot order.
    pub fn write_into_with(&self, values: &mut Values, plugin_panes: &[String]) {
        for &panel in P::FIXED {
            values.set(&format!("panes.{}.side", panel.name()), self.side_of(panel).name());
            values.set(&format!("panes.{}.order", panel.name()), self.order_of(panel).to_string());
        }
        for corner in Corner::ALL {
            values.set(&format!("panes.corner.{}", corner.name()), self.owner_of(corner).name());
        }
        for (slot, key) in plugin_panes.iter().enumerate().take(Self::CONTRIBUTED) {
            let panel = P::contributed(slot);
            values.set(&format!("panes.{key}.side"), self.side_of(panel).name());
            values.set(&format!("panes.{key}.order"), self.order_of(panel).to_string());
        }
    }
}

/// The narrowest the editing area is ever left, in points.
///
/// [`crate::theme::size::EDITOR_PANE_MIN`] is what a single editing pane may be dragged down to, and
/// the panels either side of it are held to the same promise.
pub const EDITOR_MIN_WIDTH: f32 = crate::theme::size::EDITOR_PANE_MIN;

/// The shortest the editing area is ever left.
///
/// **This is the limit a person's drag reaches as well as the one the layout keeps**, and the two cannot
/// be different numbers: [`regions_with`] scales a strip back down whenever the panels ask for more than
/// `room - EDITOR_MIN_HEIGHT`, so a drag allowed past it would move the stored size and leave the drawn
/// one where it was. That is the shape of the `task-1907` fault, and it is why this number is what
/// `task-2004` had to change rather than adding a second one beside it.
///
/// It was 120 — the number the three tiles were clamped against before any of this was one function — and
/// at 120 the window arrives at the limit immediately: the canvas asks for 560 points of a 670 point body
/// and is drawn 550, so a person dragging its divider up gains nothing at all and five arrangements of
/// the canvas and the terminal could not be resized in one direction. Measured on `task-2004`, which is
/// the report *"it shrinks just fine … i can't resize it"*.
///
/// 72 points is the tab strip and two lines, which is the promise [`crate::theme::size::EDITOR_PANE_MIN`]
/// already makes about width said about height: enough to still be an editor rather than a stripe. A
/// person who wants it gone has `View -> Toggle Editor`, which is one keystroke.
pub const EDITOR_MIN_HEIGHT: f32 = 72.0;

/// The least the band between the two strips may be squeezed to when the editing area is hidden and
/// something is docked to the left or the right.
///
/// [`EDITOR_MIN_HEIGHT`] is what is kept **for the editing area**, so with no editing area it is zero —
/// which was right while there was nothing else between the two strips. A panel docked to the left or the
/// right is exactly something else between them, and with the height given away entirely those panels
/// came out hundreds of points wide and nothing tall. `task-1905`.
///
/// **A number of its own since `task-2004`**, where it used to be defined as [`EDITOR_MIN_HEIGHT`]. What
/// the two protect looked like the same thing and is not: the editing area has a tab strip and a line of
/// text in it at its floor, and a panel at its floor has a header and a row. So when the editing area's
/// floor went down to make a divider draggable, this stayed at 120 — which is what its own sentence above
/// asks for, *enough of a panel to be worth drawing*.
pub const COLUMN_BAND_MIN: f32 = 120.0;

/// Where every panel that is showing was put, and what is left for the document.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regions<const N: usize> {
    /// One rectangle per panel, indexed by [`DockPanel::index`]. [`Rect::ZERO`] for a panel that is not
    /// showing. The first four are Unluminous's own and the rest are the plugin slots.
    pub panels: [Rect; N],
    pub editor: Rect,
}

impl<const N: usize> Regions<N> {
    pub fn of<P: DockPanel>(&self, panel: P) -> Rect {
        self.panels[panel.index()]
    }
}

/// Lay the panels out inside `body`.
///
/// `showing` says which panels are drawn at all, indexed by [`DockPanel::index`]. A panel that is not
/// showing takes no room and gets [`Rect::ZERO`], which is what makes a slot with no plugin in it cost
/// nothing: nothing is showing there, so nothing is laid out for it.
pub fn regions<P: DockPanel, const N: usize>(
    body: Rect,
    layout: &Layout<P, N>,
    showing: [bool; N],
    sizes: &dyn PanelSizes<P>,
) -> Regions<N> {
    regions_with(body, layout, showing, sizes, true)
}

/// The same, told whether the editing area is showing.
///
/// `task-28` asks for a toggle that hides the pane holding the tabs. When it is hidden the panels take the whole
/// width and the whole height: [`EDITOR_MIN_WIDTH`] and [`EDITOR_MIN_HEIGHT`] are what is kept **for the editing
/// area**, so with no editing area there is nothing to keep, and [`Regions::editor`] is [`Rect::ZERO`].
///
/// Nothing else about the arithmetic changes. The strips are still taken first across the whole width and the
/// columns still come out of what is left, so a terminal along the bottom with the editing area hidden is a
/// terminal along the bottom with the explorer above it, which is what dragging it there already means.
///
/// **And the strips may only fill the height when there is nothing between them to fill it for.**
/// [`fill_the_depth`]'s job is to leave no gap, so it returns two numbers that always add up to the whole
/// height — which made `middle`, the band between the two strips, exactly nothing tall. A panel docked to
/// the left or the right lives in that band, so with one panel on the bottom and one on the left, the one
/// on the left came out five hundred points wide and **no** points tall, and the drawing then skipped it
/// for being under a point. Measured on a 1150 by 700 body with the Agent-Tasks pane on the bottom and the
/// Explorer, Agent-Chat and Database panes beside it: three of the five panels showing were invisible with
/// their rail buttons lit. `task-1905`.
///
/// The two tests of a hidden editing area each showed exactly one panel, which is the only arrangement
/// that worked.
pub fn regions_with<P: DockPanel, const N: usize>(
    body: Rect,
    layout: &Layout<P, N>,
    showing: [bool; N],
    sizes: &dyn PanelSizes<P>,
    editor: bool,
) -> Regions<N> {
    let mut panels = [Rect::ZERO; N];
    let visible = |side: Side| -> Vec<P> {
        layout.panels_on(side).into_iter().filter(|panel| showing[panel.index()]).collect()
    };

    // The two strips, taken across the whole width. Their depth is the greatest of the heights of
    // the panels in them, because a strip is one band and a panel in it that wanted less would leave
    // a hole under the one that wanted more.
    let top_panels = visible(Side::Top);
    let bottom_panels = visible(Side::Bottom);
    let left_panels = visible(Side::Left);
    let right_panels = visible(Side::Right);
    // **Asked before the strips are given their depth**, which is what this used to work out afterwards:
    // whether anything at all lives in the band between them. See the note above.
    let columns_want_a_band = !left_panels.is_empty() || !right_panels.is_empty();
    let keep_width = match editor {
        true => EDITOR_MIN_WIDTH,
        false => 0.0,
    };
    let keep_height = match (editor, columns_want_a_band) {
        (true, _) => EDITOR_MIN_HEIGHT,
        (false, true) => COLUMN_BAND_MIN,
        (false, false) => 0.0,
    };
    let depth = |panels: &[P]| -> f32 {
        panels.iter().map(|panel| sizes.height_of(*panel)).fold(0.0_f32, f32::max)
    };
    let (top_depth, bottom_depth) = match (editor, columns_want_a_band) {
        // Something is between the strips — the editing area, a column, or both — so each keeps to the
        // depth it asked for and what is between them gets the rest.
        (true, _) | (false, true) => {
            share_the_depth(body.height(), depth(&top_panels), depth(&bottom_panels), keep_height)
        }
        // Nothing is, so they fill the height between them rather than each taking its own and leaving a
        // gap — `task-28`.
        (false, false) => fill_the_depth(body.height(), depth(&top_panels), depth(&bottom_panels)),
    };

    let middle = Rect::from_min_max(
        Pos2::new(body.left(), body.top() + top_depth),
        Pos2::new(body.right(), body.bottom() - bottom_depth),
    );

    // Then the columns' widths. Each takes its own width, so a side's depth is the sum of its columns
    // rather than the greatest of them. Worked out before either strip is laid out, because a corner a
    // column owns is cut out of the strip that meets it there (`task-2198`).
    //
    // **The width needs no equivalent of the rule above**, and that asymmetry is a decision rather than an
    // oversight: with the editing area hidden there is genuinely nothing between the left and the right,
    // so giving the whole width to whichever of them has panels is correct. The day a panel can sit in
    // the middle of the row, this needs the same treatment the height just got.
    let width =
        |panels: &[P]| -> f32 { panels.iter().map(|panel| sizes.width_of(*panel)).sum::<f32>() };
    let (left_depth, right_depth) = match editor {
        true => {
            share_the_depth(middle.width(), width(&left_panels), width(&right_panels), keep_width)
        }
        false => fill_the_depth(middle.width(), width(&left_panels), width(&right_panels)),
    };

    // **Who owns each corner decides which of the two that meet there reaches it.** A strip that owns a
    // corner runs to the window's edge and the column stops under it, which is the default and what the
    // window always did. A column that owns one runs to the top or the bottom of the window and the strip
    // stops at the column's edge.
    let owns = |corner: Corner, side: Side| layout.owner_of(corner) == side;
    let strip_left = |corner: Corner| match owns(corner, Side::Left) {
        true => body.left() + left_depth,
        false => body.left(),
    };
    let strip_right = |corner: Corner| match owns(corner, Side::Right) {
        true => body.right() - right_depth,
        false => body.right(),
    };
    let top_strip = Rect::from_min_max(
        Pos2::new(strip_left(Corner::TopLeft), body.top()),
        Pos2::new(strip_right(Corner::TopRight), body.top() + top_depth),
    );
    let bottom_strip = Rect::from_min_max(
        Pos2::new(strip_left(Corner::BottomLeft), body.bottom() - bottom_depth),
        Pos2::new(strip_right(Corner::BottomRight), body.bottom()),
    );
    lay_a_strip_out(top_strip, &top_panels, sizes, &mut panels);
    lay_a_strip_out(bottom_strip, &bottom_panels, sizes, &mut panels);

    let column_top = |corner: Corner, side: Side| match owns(corner, side) {
        true => body.top(),
        false => middle.top(),
    };
    let column_bottom = |corner: Corner, side: Side| match owns(corner, side) {
        true => body.bottom(),
        false => middle.bottom(),
    };
    let left_region = Rect::from_min_max(
        Pos2::new(middle.left(), column_top(Corner::TopLeft, Side::Left)),
        Pos2::new(middle.left() + left_depth, column_bottom(Corner::BottomLeft, Side::Left)),
    );
    let right_region = Rect::from_min_max(
        Pos2::new(middle.right() - right_depth, column_top(Corner::TopRight, Side::Right)),
        Pos2::new(middle.right(), column_bottom(Corner::BottomRight, Side::Right)),
    );
    lay_columns_out(left_region, &left_panels, sizes, &mut panels);
    lay_columns_out(right_region, &right_panels, sizes, &mut panels);

    // **`Rect::ZERO` when it is hidden**, which is what a panel that is not showing gets and what every reader
    // of a rectangle in this module already treats as "not there".
    let editor = match editor {
        true => Rect::from_min_max(
            Pos2::new(middle.left() + left_depth, middle.top()),
            Pos2::new(middle.right() - right_depth, middle.bottom()),
        ),
        false => Rect::ZERO,
    };
    Regions { panels, editor }
}

/// How much of `room` the two opposite sides get when there is nothing between them to leave space for.
///
/// `task-28`: hiding the editing area has to give the room to the panels, not leave a gap where it used to be. So
/// the two sides are scaled **in proportion to what they asked for** until they fill `room` — which for the
/// common case, one side with panels and the other with none, means that side takes all of it.
///
/// Two sides asking for nothing get nothing, and `regions_with` is only asked this when at least one panel is
/// showing: `Action::ToggleEditor` will not hide the editing area with an empty window behind it.
fn fill_the_depth(room: f32, first: f32, second: f32) -> (f32, f32) {
    let wanted = first + second;
    if wanted <= 0.0 || room <= 0.0 {
        return (0.0, 0.0);
    }
    let scale = room / wanted;
    let taken = first * scale;
    // The second gets the remainder rather than its own scaled share, so the two always add up to exactly
    // `room` however the multiplication rounds.
    (taken, room - taken)
}

/// How much of `room` the two opposite sides get, leaving at least `keep` in the middle.
///
/// They are shrunk **in proportion** when they ask for more than there is, which is what makes the
/// single-strip case come out at exactly the number `UnluminousApp::ui` used to clamp against: one strip
/// asking for more than `room - keep` gets `room - keep`.
fn share_the_depth(room: f32, first: f32, second: f32, keep: f32) -> (f32, f32) {
    let spare = (room - keep).max(0.0);
    let want = first + second;
    if want <= spare || want <= 0.0 {
        return (first, second);
    }
    let scale = spare / want;
    (first * scale, second * scale)
}

/// A strip across the window: the panels are columns left to right, each its own width, and the last
/// one fills what is left.
///
/// That is what makes the explorer dropped beside the terminal along the bottom come out as 248
/// points of file tree with the terminal filling the rest, using the number the explorer already has.
fn lay_a_strip_out<P: DockPanel, const N: usize>(
    strip: Rect,
    order: &[P],
    sizes: &dyn PanelSizes<P>,
    out: &mut [Rect; N],
) {
    if order.is_empty() || strip.height() <= 0.0 {
        return;
    }
    let wants: Vec<f32> = order.iter().map(|panel| sizes.width_of(*panel)).collect();
    let mins: Vec<f32> = order.iter().map(|panel| sizes.min_width_of(*panel)).collect();
    let mut pen = strip.left();
    for (index, panel) in order.iter().enumerate() {
        let width = if index + 1 == order.len() {
            (strip.right() - pen).max(0.0)
        } else {
            let rest: f32 = mins[index + 1..].iter().sum();
            wants[index].max(mins[index]).min((strip.right() - pen - rest).max(0.0))
        };
        out[panel.index()] =
            Rect::from_min_max(Pos2::new(pen, strip.top()), Pos2::new(pen + width, strip.bottom()));
        pen += width;
    }
}

/// A side of the window: the panels are columns left to right in order, each its own width, and the
/// region is exactly as wide as they add up to.
///
/// **Both dimensions are guarded, so a band with no height leaves nothing rather than a rectangle that
/// is wide and flat.** `Rect::ZERO` is this module's own word for "not there", and every reader of a
/// rectangle here already treats it that way; a rectangle four hundred points wide and none tall is
/// neither absent nor drawable, and it travelled as far as `show_the_plugin_panes`, which skipped it for
/// being under a point in one direction and said nothing. `task-1905` — with the guard, a fault here is
/// an absence somebody can see.
fn lay_columns_out<P: DockPanel, const N: usize>(
    region: Rect,
    order: &[P],
    sizes: &dyn PanelSizes<P>,
    out: &mut [Rect; N],
) {
    if order.is_empty() || region.width() <= 0.0 || region.height() <= 0.0 {
        return;
    }
    // The region may have been shrunk to leave the editing area its minimum, so the columns are
    // scaled by whatever fraction of what they asked for they actually got.
    let wanted: f32 = order.iter().map(|panel| sizes.width_of(*panel)).sum();
    let scale = if wanted > 0.0 { (region.width() / wanted).min(1.0) } else { 0.0 };
    let mut pen = region.left();
    for (index, panel) in order.iter().enumerate() {
        let width = if index + 1 == order.len() {
            (region.right() - pen).max(0.0)
        } else {
            (sizes.width_of(*panel) * scale).min((region.right() - pen).max(0.0))
        };
        out[panel.index()] = Rect::from_min_max(
            Pos2::new(pen, region.top()),
            Pos2::new(pen + width, region.bottom()),
        );
        pen += width;
    }
}

// ------------------------------------------------------------------------------- the drop targets

/// How deep a drop band is when the side it belongs to holds nothing yet.
pub const ZONE: f32 = 72.0;

/// The most of the window one band may take, so the middle always exists.
const ZONE_SHARE: f32 = 0.4;

/// How much of a band's depth its `Fill whole side` target takes, measured from the window's edge, and the
/// least it takes however shallow the band is.
///
/// `task-2280`: *"to get agent chat to be the full right side, i have to start dragging and release in a small
/// area at the bottom right."* The target was a pill 26 points by 132 most of the way down the band. It is now
/// the outer part of the band along its whole length, so the half of a band nearest the window's edge means
/// "the whole side" and the half nearest the document means "this side", and both are large.
pub const WHOLE_SHARE: f32 = 0.45;
pub const WHOLE_LEAST: f32 = 28.0;

/// One place a panel can be let go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub side: Side,
    /// Where the pointer has to be for this side to be the answer.
    pub band: Rect,
    /// The `Fill whole side` target inside the band: let go here and the panel lands on this side, and the
    /// side runs the whole length of its edge. `task-2198` put it in a small pill; since `task-2280` it is the
    /// part of the band nearest the window's edge, [`WHOLE_SHARE`] of its depth along its whole length, and the
    /// rest of the band, nearest the document, puts the panel on the side without changing the corners.
    pub whole: Rect,
}

/// Where a panel let go at the pointer would land: a side, where in it, and whether the side fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub side: Side,
    pub position: usize,
    /// True when the pointer is on the band's `Fill whole side` target.
    pub fill: bool,
}

/// The four bands, one along each edge of `body`.
///
/// A band is [`ZONE`] deep, or as deep as whatever is already docked to that side if that is deeper —
/// which is what lets the pointer reach *past the middle* of a panel that is already there and so
/// choose to land after it rather than before it, with no second control and no modifier key.
///
/// **`editor` is whether the editing area is showing**, because how deep a side is occupied depends on
/// the layout that is really on the screen. It was hardcoded true, so with the editing area hidden the
/// four bands and the strong rectangle were both worked out against a window nobody was looking at —
/// which is the opposite of `task-1697`'s promise that the highlight *is* the layout rather than a
/// picture of it. `task-1905`.
pub fn zones<P: DockPanel, const N: usize>(
    body: Rect,
    layout: &Layout<P, N>,
    showing: [bool; N],
    sizes: &dyn PanelSizes<P>,
    editor: bool,
) -> [Zone; 4] {
    let placed = regions_with(body, layout, showing, sizes, editor);
    let occupied = |side: Side| -> f32 {
        layout
            .panels_on(side)
            .into_iter()
            .filter(|panel| showing[panel.index()])
            .map(|panel| match side {
                Side::Left => placed.of(panel).right() - body.left(),
                Side::Right => body.right() - placed.of(panel).left(),
                Side::Top => placed.of(panel).bottom() - body.top(),
                Side::Bottom => body.bottom() - placed.of(panel).top(),
            })
            .fold(0.0_f32, f32::max)
    };
    Side::ALL.map(|side| {
        let room = if side.is_a_column() { body.width() } else { body.height() };
        let depth = occupied(side).max(ZONE).min(room * ZONE_SHARE).max(0.0);
        let band = match side {
            Side::Left => {
                Rect::from_min_max(body.min, Pos2::new(body.left() + depth, body.bottom()))
            }
            Side::Right => {
                Rect::from_min_max(Pos2::new(body.right() - depth, body.top()), body.max)
            }
            Side::Top => Rect::from_min_max(body.min, Pos2::new(body.right(), body.top() + depth)),
            Side::Bottom => {
                Rect::from_min_max(Pos2::new(body.left(), body.bottom() - depth), body.max)
            }
        };
        Zone { side, band, whole: whole_target(side, band) }
    })
}

/// The `Fill whole side` target in `band`: the part of it nearest the window's edge, along its whole length.
fn whole_target(side: Side, band: Rect) -> Rect {
    let depth = match side.is_a_column() {
        true => band.width(),
        false => band.height(),
    };
    let thick = (depth * WHOLE_SHARE).max(WHOLE_LEAST).min(depth);
    match side {
        Side::Left => Rect::from_min_max(band.min, Pos2::new(band.left() + thick, band.bottom())),
        Side::Right => Rect::from_min_max(Pos2::new(band.right() - thick, band.top()), band.max),
        Side::Top => Rect::from_min_max(band.min, Pos2::new(band.right(), band.top() + thick)),
        Side::Bottom => Rect::from_min_max(Pos2::new(band.left(), band.bottom() - thick), band.max),
    }
}

/// Where a panel let go at `pointer` would land, including whether its side would fill.
///
/// The side is [`target`]'s, so a corner where two bands meet goes to the edge the pointer is nearest whichever
/// part of either band it is in. The panel fills that side when the pointer is in the side's `Fill whole side`
/// target, its outer part; in the inner part it lands on the side and who owns the corners stays as it was,
/// so a panel put on a side the ordinary way does not change whether that side fills.
pub fn aim<P: DockPanel, const N: usize>(
    geometry: &DockGeometry<P, N>,
    zones: &[Zone; 4],
    carrying: P,
    pointer: Pos2,
) -> Option<Aim> {
    let &DockGeometry { body, layout, showing, sizes, editor } = geometry;
    let (side, position) = target(body, layout, showing, sizes, carrying, pointer, editor)?;
    let fill = zones.iter().any(|zone| zone.side == side && zone.whole.contains(pointer));
    // **A column let go on its `Fill whole side` target goes against the window's edge.** The target is drawn
    // along the edge, so that is where the panel is shown landing. `task-2298`: with the canvas inside the chat
    // on the right, the canvas let go on `Fill whole right` short of the chat's middle kept its place inside the
    // chat, and with no strip showing a side that fills looks the same as one that does not, so nothing moved.
    // A strip's panels sit side by side along the edge rather than one outside another, so a strip keeps the
    // pointer's place along it.
    let position = match (fill, side) {
        (true, Side::Left) => 0,
        (true, Side::Right) => {
            layout.panels_on(side).into_iter().filter(|panel| *panel != carrying).count()
        }
        _ => position,
    };
    Some(Aim { side, position, fill })
}

/// Which side the pointer is aiming at, and where in that side the panel would land.
///
/// A point inside two bands belongs to the one it is **deeper into**, measured as a fraction of that
/// band's own depth, so a corner goes to the edge it is nearest — which is what somebody aiming at a
/// corner means. Outside every band there is no answer, and letting go there leaves the panel where
/// it was: the "a drag can be thought better of" rule the explorer's row drag and the tab drag both
/// already state.
pub fn target<P: DockPanel, const N: usize>(
    body: Rect,
    layout: &Layout<P, N>,
    showing: [bool; N],
    sizes: &dyn PanelSizes<P>,
    carrying: P,
    pointer: Pos2,
    editor: bool,
) -> Option<(Side, usize)> {
    let bands = zones(body, layout, showing, sizes, editor);
    let mut best: Option<(Side, f32)> = None;
    for zone in bands {
        if !zone.band.contains(pointer) {
            continue;
        }
        let (depth, into) = match zone.side {
            Side::Left => (zone.band.width(), pointer.x - zone.band.left()),
            Side::Right => (zone.band.width(), zone.band.right() - pointer.x),
            Side::Top => (zone.band.height(), pointer.y - zone.band.top()),
            Side::Bottom => (zone.band.height(), zone.band.bottom() - pointer.y),
        };
        // 1.0 at the window's own edge and 0.0 at the inner edge of the band, so the outer side wins
        // a corner.
        let penetration = if depth > 0.0 { 1.0 - (into / depth) } else { 0.0 };
        if best.is_none_or(|(_, best)| penetration > best) {
            best = Some((zone.side, penetration));
        }
    }
    let (side, _) = best?;
    let geometry = DockGeometry { body, layout, showing, sizes, editor };
    Some((side, position_in(&geometry, side, carrying, pointer.x)))
}

/// The window's geometry, as `position_in` needs it to place a panel: the body it is docked inside,
/// the current layout, which panels are showing, their sizes, and whether the editing area is one of
/// the panels sharing that space.
pub struct DockGeometry<'a, P, const N: usize> {
    pub body: Rect,
    pub layout: &'a Layout<P, N>,
    pub showing: [bool; N],
    pub sizes: &'a dyn PanelSizes<P>,
    pub editor: bool,
}

/// Where along `side` the pointer is: **after every panel whose middle it has passed**.
///
/// `file_tabs::Strip::position_at`'s rule, word for word, and the reason order is screen order along
/// x on every side — one comparison answers it for all four. The panel being carried is left out, so
/// what comes back is a plain insertion index and no caller has to subtract one.
///
/// **The index counts every panel on the side, the ones that are not showing too**, because that is what
/// [`Layout::dock`] counts. Only a showing panel has a middle to pass, so the panel goes in front of the first
/// showing panel whose middle the pointer has not reached, or at the end. `task-2298`: counting only the showing
/// panels put the canvas in front of the chat when the pointer was past the chat's middle, whenever a pane that
/// was put away was docked to that side before the chat, and the drop then changed nothing.
pub fn position_in<P: DockPanel, const N: usize>(
    geometry: &DockGeometry<P, N>,
    side: Side,
    carrying: P,
    x: f32,
) -> usize {
    let &DockGeometry { body, layout, showing, sizes, editor } = geometry;
    let placed = regions_with(body, layout, showing, sizes, editor);
    let others: Vec<P> =
        layout.panels_on(side).into_iter().filter(|panel| *panel != carrying).collect();
    others
        .iter()
        .position(|panel| showing[panel.index()] && x <= placed.of(*panel).center().x)
        .unwrap_or(others.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest set of panels there can be: a list, a log, and one contributed slot.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Pane {
        List,
        Log,
        Added,
    }

    impl DockPanel for Pane {
        const FIXED: &'static [Pane] = &[Pane::List, Pane::Log];

        fn index(self) -> usize {
            self as usize
        }

        fn contributed(_slot: usize) -> Pane {
            Pane::Added
        }

        fn name(self) -> &'static str {
            ["list", "log", "added"][self.index()]
        }

        fn label(self) -> &'static str {
            ["List", "Log", "Added"][self.index()]
        }

        fn home(self) -> (Side, usize) {
            match self {
                Pane::List => (Side::Left, 0),
                _ => (Side::Bottom, 0),
            }
        }
    }

    /// Every panel two hundred points either way.
    struct Even;

    impl PanelSizes<Pane> for Even {
        fn width_of(&self, _panel: Pane) -> f32 {
            200.0
        }

        fn height_of(&self, _panel: Pane) -> f32 {
            200.0
        }

        fn min_width_of(&self, _panel: Pane) -> f32 {
            80.0
        }
    }

    fn body() -> Rect {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1000.0, 700.0))
    }

    #[test]
    fn an_application_with_panels_of_its_own_is_laid_out() {
        let layout = Layout::<Pane, 3>::new();
        let placed = regions(body(), &layout, [true, true, false], &Even);
        assert_eq!(placed.of(Pane::List), Rect::from_min_max(Pos2::ZERO, Pos2::new(200.0, 500.0)));
        assert_eq!(placed.of(Pane::Log).height(), 200.0);
        assert_eq!(placed.of(Pane::Log).width(), 1000.0, "a strip runs the whole width");
        assert_eq!(placed.of(Pane::Added), Rect::ZERO);
        assert_eq!(
            placed.editor,
            Rect::from_min_max(Pos2::new(200.0, 0.0), Pos2::new(1000.0, 500.0))
        );
    }

    #[test]
    fn a_moved_panel_survives_the_settings_file() {
        let mut layout = Layout::<Pane, 3>::new();
        layout.dock(Pane::Log, Side::Right, None);
        let mut values = Values::new();
        layout.write_into(&mut values);
        assert_eq!(Layout::<Pane, 3>::read_from(&values), layout);
    }

    /// A band with no height leaves nothing rather than a rectangle that is wide and flat.
    #[test]
    fn a_collapsed_band_leaves_nothing_rather_than_a_rectangle_with_no_height() {
        let mut out = [Rect::ZERO; 3];
        let flat = Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(400.0, 100.0));
        lay_columns_out(flat, &[Pane::List], &Even, &mut out);
        assert_eq!(out[Pane::List.index()], Rect::ZERO);
    }
}
