//! The panels this window can dock, over the docking arithmetic in `unluminous_shell::dock`.
//!
//! `task-1697` asks that a panel be dragged to any edge of the window and snap there. Which side each panel is on,
//! the rectangles that makes and where a drop lands are the shell's, written over any set of panels; this is the
//! set Unluminous has. `tasks/task-1697-panel-docking-tdd.md` is the design.

use crate::settings::Panes;
use unluminous_shell::dock::{self, DockPanel, PanelSizes};

pub use unluminous_shell::dock::{
    aim, position_in, regions, regions_with, target, zones, Aim, Corner, Side, Zone,
    COLUMN_BAND_MIN, EDITOR_MIN_HEIGHT, EDITOR_MIN_WIDTH, WHOLE_LEAST, WHOLE_SHARE, ZONE,
};

/// Which side each of Unluminous's panels is on, and where in that side.
pub type Layout = dock::Layout<Panel, SLOTS>;
/// Where every panel that is showing was put, and what is left for the document.
pub type Regions = dock::Regions<SLOTS>;
/// The window's geometry, as placing a dropped panel needs it.
pub type DockGeometry<'a> = dock::DockGeometry<'a, Panel, SLOTS>;

/// How many panes a plugin may contribute to one window.
///
/// A number rather than a growing list, so [`Layout`] and [`Regions`] stay `Copy` and allocate nothing:
/// they are built and thrown away several times a frame, once for the real layout and again for each
/// preview of a drop. Five is one more than the plugins that exist ask for, which is the headroom there
/// was when three of four slots were used: the Designer (`task-2254`) is the fourth plugin with a pane, and
/// a sixth is refused with a message rather than silently dropped, which is the rule every registry in
/// `services::plugins` keeps.
pub const PLUGIN_PANES: usize = 5;

/// How many slots [`Layout`] and [`Regions`] hold: Unluminous's own five, then the plugins'.
pub const SLOTS: usize = 5 + PLUGIN_PANES;

/// The panels that can be moved.
///
/// Unluminous's own four are variants, and the compiler names every place that has to answer for a fifth —
/// the bargain [`crate::app::actions::Action`] and [`crate::app::ViewMode`] already make. A pane a
/// plugin contributed cannot be a variant, because the set is decided when the manifests are read
/// rather than at compile time, so it is a **slot**: `Plugin(0)` is the first contributed pane in
/// `plugins::Surfaces`. Which pane is in which slot is the window's business, and the settings file
/// records a pane's side against its own `<plugin id>/<pane id>` name rather than against a number, so
/// installing a second plugin does not move the first one's pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Panel {
    Explorer,
    Terminal,
    Run,
    Debug,
    /// The Realm: the canvas of nodes `task-1904` asks for.
    ///
    /// A variant rather than a plugin slot, because the ticket asks for it to be core: three of its
    /// four node kinds need `OpenFiles`, a `Document` and the window's one native browser child, and a
    /// plugin can reach none of the three. What it keeps from the plugin shape is everything a
    /// manifest's `pane.*` keys buy — a side, an order, two measurements, a rail button and the four
    /// `Move to` rows — because all of those are this module's rather than a manifest's.
    Realm,
    Plugin(u8),
}

impl Panel {
    /// Unluminous's own five. A plugin's panes are not in it, because there is no compile time list of them;
    /// [`Panel::all`] is the one that includes them.
    pub const ALL: [Panel; 5] =
        [Panel::Explorer, Panel::Terminal, Panel::Run, Panel::Debug, Panel::Realm];

    /// Unluminous's own five, then `contributed` plugin panes.
    ///
    /// What the rail, the dock's menus and `unluminous-cli panels` walk. `contributed` comes from
    /// `plugins::Surfaces`, so a plugin that is switched off is not in it and its pane is gone from
    /// every one of them in the same frame.
    pub fn all(contributed: usize) -> Vec<Panel> {
        let mut found = Panel::ALL.to_vec();
        for slot in 0..contributed.min(PLUGIN_PANES) {
            found.push(Panel::Plugin(slot as u8));
        }
        found
    }

    /// Where this panel sits in the arrays [`Layout`] and [`Panes`] keep.
    pub fn index(self) -> usize {
        match self {
            Panel::Explorer => 0,
            Panel::Terminal => 1,
            Panel::Run => 2,
            Panel::Debug => 3,
            Panel::Realm => 4,
            Panel::Plugin(slot) => 5 + (slot as usize).min(PLUGIN_PANES - 1),
        }
    }

    /// The slot number, for a pane a plugin contributed.
    pub fn plugin_slot(self) -> Option<usize> {
        match self {
            Panel::Plugin(slot) => Some(slot as usize),
            _ => None,
        }
    }

    /// The name the command line and the settings file call it: lower case, one word.
    ///
    /// It is also the divider's id, so `Resize explorer` and `Resize terminal` go on meaning what
    /// they meant before any of this — a test asks for a divider by that name.
    pub fn name(self) -> &'static str {
        match self {
            Panel::Explorer => "explorer",
            Panel::Terminal => "terminal",
            Panel::Run => "run",
            Panel::Debug => "debug",
            Panel::Realm => "realm",
            // A slot's name, used only where a name is needed and no plugin is at hand: a divider's id
            // and a test. What the settings file and the command line call a contributed pane is its
            // `<plugin id>/<pane id>`, which the window resolves — see `Layout::read_from`.
            Panel::Plugin(0) => "plugin-1",
            Panel::Plugin(1) => "plugin-2",
            Panel::Plugin(2) => "plugin-3",
            Panel::Plugin(_) => "plugin-4",
        }
    }

    /// What a person reads: the wording already on the panel's own header and in the rail.
    pub fn label(self) -> &'static str {
        match self {
            // `Project` rather than `Explorer`, because that is what the rail's button is called and
            // no two controls in one window may share a name.
            Panel::Explorer => "Project",
            Panel::Terminal => "Terminal tile",
            Panel::Run => "Run tile",
            Panel::Debug => "Debug tile",
            // What the rail's tooltip says and what the `Move to` menu is headed with, which is the
            // view's own name — `task-1904` names it and nothing else in the window is called this.
            Panel::Realm => "Realm",
            // A contributed pane's label comes from its manifest, so this is the fallback for a slot
            // with no plugin in it, which nothing draws.
            Panel::Plugin(_) => "Plugin pane",
        }
    }

    pub fn from_name(name: &str) -> Option<Panel> {
        Panel::all(PLUGIN_PANES).into_iter().find(|panel| panel.name() == name)
    }

    /// True for the three panels that draw a character grid.
    ///
    /// It is what `task-1683`'s rule is really about: two grids in one strip are two half-sized
    /// grids, so a side shows one of these at a time. The explorer is a list and never competes.
    /// **The Realm is not one**, and that is a decision rather than an oversight: it holds several
    /// character grids inside itself deliberately, so the rule that one strip shows one grid would put
    /// the terminal away every time the canvas was opened. It sits beside the terminal tile instead.
    pub fn is_a_tile(self) -> bool {
        !matches!(self, Panel::Explorer | Panel::Realm | Panel::Plugin(_))
    }

    /// The same question, told what the plugins' manifests said.
    ///
    /// A contributed pane is a tile when its `pane.group` is `bottom`, which is the rail's own distinction:
    /// the bottom group holds the things with a character grid in them, and two grids stacked in one strip
    /// are two half sized grids. `is_a_tile` cannot answer for a plugin because the answer is in a manifest,
    /// so every caller that has the surfaces to hand asks this one instead.
    pub fn is_a_tile_given(self, tiles: &[bool]) -> bool {
        match self {
            Panel::Plugin(slot) => tiles.get(slot as usize).copied().unwrap_or(false),
            other => other.is_a_tile(),
        }
    }
}

impl DockPanel for Panel {
    const FIXED: &'static [Panel] = &Panel::ALL;

    fn index(self) -> usize {
        Panel::index(self)
    }

    fn contributed(slot: usize) -> Panel {
        Panel::Plugin(slot as u8)
    }

    fn name(self) -> &'static str {
        Panel::name(self)
    }

    fn label(self) -> &'static str {
        Panel::label(self)
    }

    /// The arrangement Unluminous has always had: the explorer down the left, the three tiles along the bottom in
    /// the order the rail lists them, and the Realm after them. The Realm takes no room until somebody opens it,
    /// because only what is showing is laid out.
    fn home(self) -> (Side, usize) {
        match self {
            Panel::Explorer => (Side::Left, 0),
            Panel::Terminal => (Side::Bottom, 0),
            Panel::Run => (Side::Bottom, 1),
            Panel::Debug => (Side::Bottom, 2),
            Panel::Realm => (Side::Bottom, 3),
            Panel::Plugin(_) => (Side::Right, 0),
        }
    }

    /// The Realm was `space` until `task-2202`, so a settings file written before then holds it under that name.
    fn older_names(self) -> &'static [&'static str] {
        match self {
            Panel::Realm => &["space"],
            _ => &[],
        }
    }
}

impl PanelSizes<Panel> for Panes {
    fn width_of(&self, panel: Panel) -> f32 {
        Panes::width_of(self, panel)
    }

    fn height_of(&self, panel: Panel) -> f32 {
        Panes::height_of(self, panel)
    }

    fn min_width_of(&self, panel: Panel) -> f32 {
        Panes::min_width_of(self, panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};

    fn body() -> Rect {
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 700.0))
    }

    fn all_showing() -> [bool; SLOTS] {
        // Unluminous's own four. A slot with no plugin in it is never showing, which is what makes the
        // arithmetic below the same arithmetic it was before plugins could contribute a pane.
        only(&Panel::ALL)
    }

    fn only(panels: &[Panel]) -> [bool; SLOTS] {
        let mut showing = [false; SLOTS];
        for panel in panels {
            showing[panel.index()] = true;
        }
        showing
    }

    #[test]
    fn the_default_is_the_window_unluminous_has_always_had() {
        let layout = Layout::new();
        assert_eq!(layout.side_of(Panel::Explorer), Side::Left);
        // The Realm is docked to the bottom too, after the three tiles, and takes
        // no room until somebody opens it - `regions` lays out only what is showing. `task-1904`.
        assert_eq!(
            layout.panels_on(Side::Bottom),
            vec![Panel::Terminal, Panel::Run, Panel::Debug, Panel::Realm]
        );
        assert!(layout.panels_on(Side::Right).is_empty());
        assert!(layout.panels_on(Side::Top).is_empty());
    }

    #[test]
    fn a_side_is_always_numbered_from_zero_with_no_gaps() {
        let mut layout = Layout::new();
        layout.dock(Panel::Terminal, Side::Right, None);
        for side in Side::ALL {
            let orders: Vec<usize> =
                layout.panels_on(side).into_iter().map(|panel| layout.order_of(panel)).collect();
            assert_eq!(orders, (0..orders.len()).collect::<Vec<_>>(), "{side:?} is not tidy");
        }
    }

    #[test]
    fn a_panel_can_be_put_before_or_after_the_one_already_there() {
        let mut layout = Layout::new();
        layout.dock(Panel::Terminal, Side::Left, Some(1));
        assert_eq!(layout.panels_on(Side::Left), vec![Panel::Explorer, Panel::Terminal]);
        layout.dock(Panel::Terminal, Side::Left, Some(0));
        assert_eq!(layout.panels_on(Side::Left), vec![Panel::Terminal, Panel::Explorer]);
    }

    #[test]
    fn docking_a_panel_where_it_already_is_changes_nothing() {
        let before = Layout::new();
        let mut after = before;
        after.dock(Panel::Run, Side::Bottom, Some(1));
        assert_eq!(before, after);
    }

    #[test]
    fn three_panels_on_one_side_keep_their_order_when_the_middle_one_leaves() {
        let mut layout = Layout::new();
        layout.dock(Panel::Run, Side::Top, None);
        assert_eq!(
            layout.panels_on(Side::Bottom),
            vec![Panel::Terminal, Panel::Debug, Panel::Realm]
        );
        assert_eq!(layout.order_of(Panel::Debug), 1);
    }

    #[test]
    fn the_default_layout_is_the_arithmetic_the_window_used_to_do_inline() {
        // The explorer down the left at its width, the terminal across the whole bottom at its
        // height, and the editing area filling the rest — which is what `UnluminousApp::ui` spelled out
        // before this module existed.
        let sizes = Panes::new();
        let placed =
            regions(body(), &Layout::new(), only(&[Panel::Explorer, Panel::Terminal]), &sizes);
        let explorer = placed.of(Panel::Explorer);
        let terminal = placed.of(Panel::Terminal);
        assert_eq!(explorer.left(), 0.0);
        assert_eq!(explorer.width(), sizes.explorer_width);
        assert_eq!(terminal.width(), 1000.0, "the strip takes the whole width, under the explorer");
        assert_eq!(terminal.height(), sizes.terminal_height);
        assert_eq!(
            explorer.bottom(),
            terminal.top(),
            "the explorer stops where the terminal starts"
        );
        assert_eq!(placed.editor.left(), explorer.right());
        assert_eq!(placed.editor.right(), 1000.0);
        assert_eq!(placed.editor.bottom(), terminal.top());
    }

    #[test]
    fn a_panel_docked_right_is_a_column_of_its_own_width_down_the_right_hand_edge() {
        let sizes = Panes::new();
        let layout = Layout::new().with(Panel::Terminal, Side::Right, None);
        let placed = regions(body(), &layout, only(&[Panel::Explorer, Panel::Terminal]), &sizes);
        let terminal = placed.of(Panel::Terminal);
        assert_eq!(terminal.right(), 1000.0);
        assert_eq!(terminal.width(), sizes.terminal_width);
        assert_eq!(terminal.height(), 700.0, "a column at the side is as tall as the body");
        assert_eq!(placed.editor.right(), terminal.left());
    }

    #[test]
    fn two_panels_on_the_left_sit_side_by_side_in_order() {
        let sizes = Panes::new();
        let layout = Layout::new().with(Panel::Terminal, Side::Left, Some(1));
        let placed = regions(body(), &layout, only(&[Panel::Explorer, Panel::Terminal]), &sizes);
        let explorer = placed.of(Panel::Explorer);
        let terminal = placed.of(Panel::Terminal);
        assert_eq!(explorer.left(), 0.0);
        assert_eq!(explorer.right(), terminal.left(), "no gap between the two columns");
        assert_eq!(terminal.right(), placed.editor.left());
        assert_eq!(
            explorer.width() + terminal.width(),
            sizes.explorer_width + sizes.terminal_width
        );
    }

    #[test]
    fn on_the_right_the_first_column_is_the_one_nearest_the_document() {
        let sizes = Panes::new();
        let mut layout = Layout::new();
        layout.dock(Panel::Terminal, Side::Right, Some(0));
        layout.dock(Panel::Run, Side::Right, Some(1));
        let placed = regions(body(), &layout, only(&[Panel::Terminal, Panel::Run]), &sizes);
        assert!(
            placed.of(Panel::Terminal).left() < placed.of(Panel::Run).left(),
            "order is screen order along x, on every side"
        );
        assert_eq!(placed.of(Panel::Run).right(), 1000.0);
    }

    #[test]
    fn a_strip_gives_the_last_panel_in_it_whatever_is_left() {
        let sizes = Panes::new();
        let layout = Layout::new().with(Panel::Explorer, Side::Bottom, Some(0));
        let placed = regions(body(), &layout, only(&[Panel::Explorer, Panel::Terminal]), &sizes);
        assert_eq!(placed.of(Panel::Explorer).width(), sizes.explorer_width);
        assert_eq!(placed.of(Panel::Terminal).right(), 1000.0);
        assert_eq!(placed.of(Panel::Terminal).left(), placed.of(Panel::Explorer).right());
        assert_eq!(placed.editor.height(), 700.0 - sizes.terminal_height);
    }

    #[test]
    fn the_document_is_never_squeezed_out_however_much_the_panels_ask_for() {
        let mut sizes = Panes::new();
        sizes.explorer_width = 900.0;
        sizes.terminal_width = 900.0;
        sizes.terminal_height = 900.0;
        let layout = Layout::new().with(Panel::Terminal, Side::Right, None);
        let placed = regions(body(), &layout, only(&[Panel::Explorer, Panel::Terminal]), &sizes);
        assert!(placed.editor.width() >= EDITOR_MIN_WIDTH - 0.01, "{:?}", placed.editor);
        assert!(placed.editor.height() >= EDITOR_MIN_HEIGHT - 0.01, "{:?}", placed.editor);
    }

    #[test]
    fn a_strip_asking_for_the_whole_window_leaves_the_document_its_minimum() {
        // The number `UnluminousApp::ui` used to clamp against, written once now.
        let mut sizes = Panes::new();
        sizes.terminal_height = 5000.0;
        let placed = regions(body(), &Layout::new(), only(&[Panel::Terminal]), &sizes);
        assert!((placed.of(Panel::Terminal).height() - (700.0 - EDITOR_MIN_HEIGHT)).abs() < 0.01);
    }

    #[test]
    fn a_panel_that_is_not_showing_takes_no_room_at_all() {
        let sizes = Panes::new();
        let placed = regions(body(), &Layout::new(), only(&[Panel::Terminal]), &sizes);
        assert_eq!(placed.of(Panel::Explorer), Rect::ZERO);
        assert_eq!(placed.editor.left(), 0.0);
    }

    #[test]
    fn the_four_bands_cover_the_four_edges_and_the_middle_is_no_target() {
        let sizes = Panes::new();
        let layout = Layout::new();
        let showing = all_showing();
        let bands = zones(body(), &layout, showing, &sizes, true);
        for zone in bands {
            assert!(zone.band.width() > 0.0 && zone.band.height() > 0.0);
        }
        assert_eq!(
            target(
                body(),
                &layout,
                showing,
                &sizes,
                Panel::Terminal,
                Pos2::new(500.0, 350.0),
                true
            ),
            None,
            "the document is not a dock host"
        );
    }

    #[test]
    fn a_band_reaches_past_what_is_already_docked_to_its_side() {
        // Without this the pointer could never get past the explorer's middle, and "to the right of
        // the side panel" would be unreachable.
        let sizes = Panes::new();
        let layout = Layout::new();
        let bands = zones(body(), &layout, only(&[Panel::Explorer]), &sizes, true);
        let left = bands.iter().find(|zone| zone.side == Side::Left).expect("a left band");
        assert!(left.band.right() >= sizes.explorer_width, "{:?}", left.band);
    }

    #[test]
    fn a_corner_goes_to_the_edge_it_is_nearest() {
        let sizes = Panes::new();
        let layout = Layout::new();
        let showing = only(&[Panel::Explorer]);
        // Two points in the bottom left corner: one hard against the left edge, one hard against the
        // bottom.
        let (side, _) =
            target(body(), &layout, showing, &sizes, Panel::Run, Pos2::new(2.0, 660.0), true)
                .expect("a side");
        assert_eq!(side, Side::Left);
        let (side, _) =
            target(body(), &layout, showing, &sizes, Panel::Run, Pos2::new(60.0, 699.0), true)
                .expect("a side");
        assert_eq!(side, Side::Bottom);
    }

    #[test]
    fn where_in_the_side_it_lands_is_which_side_of_the_explorers_middle_the_pointer_is() {
        let sizes = Panes::new();
        let layout = Layout::new();
        let showing = only(&[Panel::Explorer, Panel::Terminal]);
        let middle = sizes.explorer_width / 2.0;
        let before = target(
            body(),
            &layout,
            showing,
            &sizes,
            Panel::Terminal,
            Pos2::new(middle - 20.0, 300.0),
            true,
        );
        assert_eq!(before, Some((Side::Left, 0)));
        let after = target(
            body(),
            &layout,
            showing,
            &sizes,
            Panel::Terminal,
            Pos2::new(middle + 20.0, 300.0),
            true,
        );
        assert_eq!(after, Some((Side::Left, 1)));
    }

    #[test]
    fn a_panel_that_is_not_showing_is_counted_in_the_index_but_has_no_middle_to_pass() {
        // `task-2298`: the run tile is put away and docked in front of the explorer on the left. The pointer is
        // past the explorer's middle, so the terminal goes after the explorer, which is index 2 of the three.
        let sizes = Panes::new();
        let mut layout = Layout::new();
        layout.dock(Panel::Run, Side::Left, Some(0));
        let showing = only(&[Panel::Explorer, Panel::Terminal]);
        let middle = regions(body(), &layout, showing, &sizes).of(Panel::Explorer).center().x;
        let geometry =
            DockGeometry { body: body(), layout: &layout, showing, sizes: &sizes, editor: true };
        assert_eq!(position_in(&geometry, Side::Left, Panel::Terminal, middle + 10.0), 2);
        assert_eq!(position_in(&geometry, Side::Left, Panel::Terminal, middle - 10.0), 1);
        let after = layout.with(Panel::Terminal, Side::Left, Some(2));
        assert_eq!(after.panels_on(Side::Left), vec![Panel::Run, Panel::Explorer, Panel::Terminal]);
    }

    #[test]
    fn a_column_let_go_on_its_fill_target_goes_against_the_edge() {
        // `task-2298`: the target is drawn along the window's edge, so that is where the panel lands, whatever
        // middle the pointer has or has not passed.
        let sizes = Panes::new();
        let layout = Layout::new().with(Panel::Realm, Side::Right, Some(0)).with(
            Panel::Terminal,
            Side::Right,
            Some(1),
        );
        let showing = only(&[Panel::Explorer, Panel::Realm, Panel::Terminal]);
        let bands = zones(body(), &layout, showing, &sizes, true);
        let right = bands.iter().find(|zone| zone.side == Side::Right).expect("a right band");
        let geometry =
            DockGeometry { body: body(), layout: &layout, showing, sizes: &sizes, editor: true };
        let aim =
            aim(&geometry, &bands, Panel::Realm, right.whole.left_center() + egui::vec2(2.0, 0.0))
                .expect("an aim");
        assert!(aim.fill);
        let after = layout.with(Panel::Realm, aim.side, Some(aim.position));
        assert_eq!(after.panels_on(Side::Right).last(), Some(&Panel::Realm));
        let left = bands.iter().find(|zone| zone.side == Side::Left).expect("a left band");
        let aim = aim_left(&geometry, &bands, left.whole.right_center() - egui::vec2(2.0, 0.0));
        assert_eq!((aim.side, aim.position, aim.fill), (Side::Left, 0, true));
    }

    fn aim_left(geometry: &DockGeometry, bands: &[Zone; 4], at: Pos2) -> Aim {
        aim(geometry, bands, Panel::Realm, at).expect("an aim")
    }

    #[test]
    fn the_preview_is_the_layout_rather_than_a_guess_about_it() {
        // What the blue rectangle is painted from, and what the drop then does, are one function
        // applied to one value — so they cannot disagree.
        let sizes = Panes::new();
        let mut layout = Layout::new();
        let showing = only(&[Panel::Explorer, Panel::Terminal]);
        let preview =
            regions(body(), &layout.with(Panel::Terminal, Side::Right, Some(0)), showing, &sizes);
        layout.dock(Panel::Terminal, Side::Right, Some(0));
        let after = regions(body(), &layout, showing, &sizes);
        assert_eq!(preview, after);
    }

    #[test]
    fn the_arrangement_survives_being_written_and_read_back() {
        let mut layout = Layout::new();
        layout.dock(Panel::Terminal, Side::Left, Some(0));
        layout.dock(Panel::Debug, Side::Right, None);
        let mut values = crate::services::store::Values::new();
        layout.write_into(&mut values);
        assert_eq!(Layout::read_from(&values), layout);
    }

    #[test]
    fn a_settings_file_written_before_any_of_this_reads_as_the_window_unluminous_had() {
        let values = crate::services::store::Values::new();
        assert_eq!(Layout::read_from(&values), Layout::new());
    }

    #[test]
    fn every_panel_and_every_side_reads_back_from_its_name() {
        for panel in Panel::ALL {
            assert_eq!(Panel::from_name(panel.name()), Some(panel));
        }
        for side in Side::ALL {
            assert_eq!(Side::from_name(side.name()), Some(side));
        }
    }

    /// `task-28`: a toggle under the folder icon hides the pane holding the tabs.
    ///
    /// With no editing area there is nothing to keep room for, so the panels take the whole width. The default
    /// layout puts the explorer down the left, so this is the explorer filling the window.
    #[test]
    fn hiding_the_editing_area_gives_the_whole_width_to_the_panels() {
        let body = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 700.0));
        let layout = Layout::default();
        let sizes = Panes::default();
        let mut showing = [false; SLOTS];
        showing[Panel::Explorer.index()] = true;

        let with = regions_with(body, &layout, showing, &sizes, true);
        assert_eq!(
            with.of(Panel::Explorer).width(),
            sizes.explorer_width,
            "it asks for its own width"
        );
        assert!(with.editor.width() > 0.0, "and the editing area has what is left");

        let without = regions_with(body, &layout, showing, &sizes, false);
        assert_eq!(
            without.editor,
            Rect::ZERO,
            "a hidden editing area takes no room, like a hidden panel"
        );
        assert_eq!(
            without.of(Panel::Explorer).width(),
            1000.0,
            "so the explorer has the whole width"
        );
        assert_eq!(without.of(Panel::Explorer).height(), 700.0, "and the whole height");
    }

    /// The same for a strip: a terminal along the bottom takes the whole height with nothing above it to keep
    /// room for. What does not change is the arrangement — the strip is still taken across the whole width.
    #[test]
    fn hiding_the_editing_area_gives_a_strip_the_whole_height() {
        let body = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 700.0));
        let layout = Layout::default();
        let sizes = Panes::default();
        let mut showing = [false; SLOTS];
        showing[Panel::Terminal.index()] = true;

        let with = regions_with(body, &layout, showing, &sizes, true);
        assert_eq!(with.of(Panel::Terminal).height(), sizes.terminal_height);

        let without = regions_with(body, &layout, showing, &sizes, false);
        assert_eq!(
            without.of(Panel::Terminal).height(),
            700.0,
            "the terminal takes the whole height"
        );
        assert_eq!(without.of(Panel::Terminal).width(), 1000.0, "and still spans the whole width");
        assert_eq!(without.editor, Rect::ZERO);
    }

    /// A panel on a strip does not annihilate one on a column when the editing area is hidden.
    ///
    /// `task-1905` is the report — *"the panels for database explorer, agent tasks, and agent chat, don't
    /// show when editing area is toggled off"* — and this is what it measured: with a panel on the bottom
    /// and panels on the left and the right, the strip was given the whole height by `fill_the_depth`,
    /// the band between the two strips came out with none, and every column was laid out into nothing and
    /// then skipped for being under a point tall. The two tests above each show exactly one panel, which
    /// is the only arrangement that worked.
    #[test]
    fn a_panel_on_a_strip_does_not_annihilate_one_on_a_column_when_the_editing_area_is_hidden() {
        let body = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1150.0, 700.0));
        let sizes = Panes::default();
        let mut layout = Layout::default();
        // Two contributed panes arranged as the Agent-Chat and Agent-Tasks manifests really arrange
        // them: one down the right hand side, one along the bottom.
        layout.set_plugin_panes(&[Side::Right, Side::Bottom], &[false, false]);
        layout.dock(Panel::Plugin(0), Side::Right, None);
        layout.dock(Panel::Plugin(1), Side::Bottom, None);
        let mut showing = [false; SLOTS];
        showing[Panel::Explorer.index()] = true;
        showing[Panel::Plugin(0).index()] = true;
        showing[Panel::Plugin(1).index()] = true;

        let placed = regions_with(body, &layout, showing, &sizes, false);
        let on_the_screen = [Panel::Explorer, Panel::Plugin(0), Panel::Plugin(1)];
        for panel in on_the_screen {
            let rect = placed.of(panel);
            assert!(
                rect.width() > 1.0 && rect.height() > 1.0,
                "{} came back {} x {}, which is a panel nothing will draw",
                panel.name(),
                rect.width(),
                rect.height(),
            );
        }
        // The band the columns live in is at least what it is promised, and the strip has the rest.
        let band = placed.of(Panel::Explorer).height();
        assert!(band >= COLUMN_BAND_MIN - 0.01, "the column band is {band}");
        assert_eq!(placed.of(Panel::Plugin(1)).height(), 700.0 - band, "the strip has the rest");
        assert_eq!(placed.editor, Rect::ZERO, "and there is still no editing area");

        // And the whole height is used: no gap, which is what `task-28` asked for and what the fix must
        // not give away.
        assert_eq!(placed.of(Panel::Explorer).top(), body.top());
        assert_eq!(placed.of(Panel::Plugin(1)).bottom(), body.bottom());
    }

    /// Every arrangement of the five panels tiles the body: no overlap, nothing negative, nothing
    /// outside it, and — with the editing area hidden — no gap.
    ///
    /// **All 32,768 of them**: each of Unluminous's five own panels on each of the four sides, each shown or
    /// hidden, with the editing area on and off. `task-1905` changed how the height is divided, and the two
    /// tests that covered a hidden editing area each showed exactly *one* panel — which is why the fault
    /// this ticket fixed could ship. An exhaustive check is cheap here because [`regions_with`] allocates
    /// nothing and touches no window, which is the whole reason this module holds no `egui` drawing.
    #[test]
    fn every_arrangement_of_the_panels_tiles_the_body() {
        let sizes = Panes::new();
        let body = Rect::from_min_max(Pos2::new(36.0, 60.0), Pos2::new(1186.0, 760.0));
        let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
        for mask in 0..(1u32 << Panel::ALL.len()) {
            for combo in 0..4usize.pow(Panel::ALL.len() as u32) {
                let mut layout = Layout::new();
                let mut showing = [false; SLOTS];
                let mut spread = combo;
                for (at, panel) in Panel::ALL.iter().enumerate() {
                    layout.dock(*panel, sides[spread % 4], None);
                    spread /= 4;
                    showing[panel.index()] = mask & (1 << at) != 0;
                }
                for editor in [true, false] {
                    let placed = regions_with(body, &layout, showing, &sizes, editor);
                    let where_ = format!("mask {mask}, arrangement {combo}, editor {editor}");
                    // **A panel that is showing is drawn**, which is the fault this ticket fixed and the
                    // assertion the rest of this test would have filtered away: the panels came back
                    // hundreds of points wide and *none* tall, so they were neither absent nor drawable and
                    // the drawing skipped them in silence. A panel gets a real rectangle or `Rect::ZERO`,
                    // never something in between — which is this module's own stated invariant.
                    for panel in Panel::ALL.iter().filter(|panel| showing[panel.index()]) {
                        let rect = placed.of(*panel);
                        assert!(
                            rect == Rect::ZERO || (rect.width() > 1.0 && rect.height() > 1.0),
                            "{} is showing and came back {rect:?}, which nothing will draw: {where_}",
                            panel.name(),
                        );
                    }
                    let mut drawn: Vec<(&str, Rect)> = Panel::ALL
                        .iter()
                        .filter(|panel| showing[panel.index()])
                        .map(|panel| (panel.name(), placed.of(*panel)))
                        .filter(|(_, rect)| rect.width() > 0.01 && rect.height() > 0.01)
                        .collect();
                    if placed.editor.width() > 0.01 && placed.editor.height() > 0.01 {
                        drawn.push(("editor", placed.editor));
                    }
                    for (name, rect) in &drawn {
                        assert!(
                            rect.width() >= 0.0 && rect.height() >= 0.0,
                            "{name} is {rect:?}: {where_}"
                        );
                        assert!(
                            body.expand(0.5).contains_rect(*rect),
                            "{name} is outside at {rect:?}: {where_}"
                        );
                    }
                    for first in 0..drawn.len() {
                        for second in (first + 1)..drawn.len() {
                            let shared = drawn[first].1.intersect(drawn[second].1);
                            assert!(
                                shared.width() <= 0.5 || shared.height() <= 0.5,
                                "{} and {} overlap: {where_}",
                                drawn[first].0,
                                drawn[second].0,
                            );
                        }
                    }
                    // **And with no editing area there is no gap**, which is what `task-28` asked for and
                    // what the fix to the height must not have given away.
                    if !editor && !drawn.is_empty() {
                        let covered: f32 =
                            drawn.iter().map(|(_, rect)| rect.width() * rect.height()).sum();
                        let whole = body.width() * body.height();
                        assert!(
                            covered >= whole * 0.98,
                            "only {covered} of {whole} covered: {where_}"
                        );
                    }
                }
            }
        }
    }

    /// `task-2198`: agent tasks along the bottom, and the chat asked to fill the whole of the right. The chat
    /// runs from the top of the window to the bottom and the strip stops at its left edge.
    #[test]
    fn a_column_that_fills_its_side_runs_the_whole_height_and_the_strip_stops_at_it() {
        let sizes = Panes::new();
        let mut layout = Layout::new().with(Panel::Run, Side::Right, None);
        let showing = only(&[Panel::Explorer, Panel::Terminal, Panel::Run]);
        let before = regions(body(), &layout, showing, &sizes);
        assert!(before.of(Panel::Run).bottom() < 700.0, "by default the strip owns the corner");
        assert_eq!(before.of(Panel::Terminal).right(), 1000.0);

        layout.fill(Side::Right, true);
        assert!(layout.fills(Side::Right));
        assert!(!layout.fills(Side::Bottom), "the bottom gave its right hand corner away");
        let after = regions(body(), &layout, showing, &sizes);
        let run = after.of(Panel::Run);
        let terminal = after.of(Panel::Terminal);
        assert_eq!((run.top(), run.bottom()), (0.0, 700.0), "the whole height: {run:?}");
        assert_eq!(terminal.right(), run.left(), "the strip stops at the column's edge");
        assert_eq!(terminal.left(), 0.0, "and still runs under the explorer, which does not fill");
        assert_eq!(after.editor.right(), run.left());
        assert_eq!(after.editor.bottom(), terminal.top());
        // Nothing overlaps anything.
        for (one, other) in
            [(run, terminal), (run, after.editor), (after.of(Panel::Explorer), terminal)]
        {
            assert!(one.intersect(other).area() <= 0.0, "{one:?} overlaps {other:?}");
        }
    }

    /// And the other way round: the bottom asked to fill again takes its corner back.
    #[test]
    fn a_strip_that_fills_takes_its_corners_back_from_the_columns() {
        let mut layout = Layout::new();
        layout.fill(Side::Left, true);
        layout.fill(Side::Right, true);
        assert!(!layout.fills(Side::Bottom) && !layout.fills(Side::Top));
        layout.fill(Side::Bottom, true);
        assert!(layout.fills(Side::Bottom));
        assert_eq!(layout.owner_of(Corner::TopLeft), Side::Left, "the top corners are untouched");
        assert!(!layout.fills(Side::Left), "the left kept only its top corner");
    }

    /// Who owns each corner is written to the settings file and read back, and a value that names a side
    /// that does not meet at that corner is ignored.
    #[test]
    fn the_corners_survive_the_settings_file() {
        let mut layout = Layout::new();
        layout.fill(Side::Right, true);
        let mut values = crate::services::store::Values::new();
        layout.write_into(&mut values);
        assert_eq!(Layout::read_from(&values), layout);
        values.set("panes.corner.top-left", "right");
        assert_eq!(Layout::read_from(&values).owner_of(Corner::TopLeft), Side::Top);
    }

    /// Let go on a band's `Fill whole side` target and the side fills; anywhere else in the band it does not.
    #[test]
    fn the_fill_target_is_the_only_place_a_drop_fills_a_side() {
        let sizes = Panes::new();
        let layout = Layout::new();
        let showing = only(&[Panel::Explorer, Panel::Terminal]);
        let geometry =
            DockGeometry { body: body(), layout: &layout, showing, sizes: &sizes, editor: true };
        let bands = zones(body(), &layout, showing, &sizes, true);
        let right = bands.iter().find(|zone| zone.side == Side::Right).expect("a right band");
        assert!(right.band.contains_rect(right.whole), "the target is inside its band");
        let on = aim(&geometry, &bands, Panel::Run, right.whole.center()).expect("an aim");
        assert_eq!((on.side, on.fill), (Side::Right, true));
        let beside = right.band.center();
        let off = aim(&geometry, &bands, Panel::Run, beside).expect("an aim");
        assert_eq!((off.side, off.fill), (Side::Right, false));
    }

    /// `task-2280`: *"When Agent Tasks is in the middle bottom, and folder explorer is full left, and agent chat
    /// is full right, there's no way for me to drag agent tasks so that it's full bottom."* The bottom band's
    /// outer half runs the whole width of the window, under both full columns, and a drop anywhere along it
    /// fills the bottom.
    #[test]
    fn a_strip_between_two_full_columns_can_be_made_to_fill_the_bottom() {
        let sizes = Panes::new();
        let mut layout = Layout::new();
        layout.dock(Panel::Explorer, Side::Left, None);
        layout.dock(Panel::Terminal, Side::Right, None);
        layout.dock(Panel::Run, Side::Bottom, None);
        layout.fill(Side::Left, true);
        layout.fill(Side::Right, true);
        let showing = only(&[Panel::Explorer, Panel::Terminal, Panel::Run]);
        let before = regions_with(body(), &layout, showing, &sizes, true);
        assert!(
            before.of(Panel::Run).left() > body().left(),
            "the strip starts between the columns"
        );
        let geometry =
            DockGeometry { body: body(), layout: &layout, showing, sizes: &sizes, editor: true };
        let bands = zones(body(), &layout, showing, &sizes, true);
        let bottom = bands.iter().find(|zone| zone.side == Side::Bottom).expect("a bottom band");
        assert_eq!(bottom.whole.width(), body().width(), "the fill target runs the whole width");
        for x in [body().width() * 0.3, body().width() * 0.5, body().width() * 0.7] {
            let near_the_edge = Pos2::new(x, body().bottom() - 6.0);
            let aimed = aim(&geometry, &bands, Panel::Run, near_the_edge).expect("an aim");
            assert_eq!((aimed.side, aimed.fill), (Side::Bottom, true), "at {x}");
        }
        let mut after = layout;
        after.dock(Panel::Run, Side::Bottom, None);
        after.fill(Side::Bottom, true);
        let placed = regions_with(body(), &after, showing, &sizes, true);
        assert_eq!(
            placed.of(Panel::Run).left(),
            body().left(),
            "the strip now reaches both corners"
        );
        assert_eq!(placed.of(Panel::Run).right(), body().right());
    }

    /// The fill target is the outer part of every band, so it is never a small thing to hit.
    #[test]
    fn every_fill_target_is_the_outer_part_of_its_band_along_its_whole_length() {
        let sizes = Panes::new();
        let layout = Layout::new();
        let showing = all_showing();
        for zone in zones(body(), &layout, showing, &sizes, true) {
            assert!(zone.band.contains_rect(zone.whole), "{:?}", zone.side);
            let (length, band_length, depth) = match zone.side.is_a_column() {
                true => (zone.whole.height(), zone.band.height(), zone.whole.width()),
                false => (zone.whole.width(), zone.band.width(), zone.whole.height()),
            };
            assert_eq!(length, band_length, "{:?} runs the whole band", zone.side);
            assert!(depth >= WHOLE_LEAST, "{:?} is {depth} deep", zone.side);
        }
    }

    /// `regions` is `regions_with` with the editing area showing, which is what every existing caller and every
    /// existing test in this module means.
    #[test]
    fn the_older_reader_means_the_editing_area_is_showing() {
        let body = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 700.0));
        let layout = Layout::default();
        let sizes = Panes::default();
        let showing = [true; SLOTS];
        assert_eq!(
            regions(body, &layout, showing, &sizes),
            regions_with(body, &layout, showing, &sizes, true)
        );
    }
}
