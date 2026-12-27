//! The thin rail down the far left of the window.
//!
//! `task-1658` asks for what the reference editor has: a narrow strip holding one button for each pane, so a pane can
//! be put away and brought back without going to a menu, and the buttons stay where they are whether the
//! pane is showing or not. Unluminous's is narrower than the reference editor's — 36 points against about 40 — because it
//! holds three buttons rather than a dozen and does not need the room.
//!
//! Two groups. The panes that live at the side are at the top, in the order they are in the window: the
//! explorer, then git. The terminal lives along the bottom of the window, so its button is at the bottom
//! of the rail, which is where `task-1658`'s reference capture puts it.
//!
//! `task-1683` added a second button to the bottom group, `Run tile`, **above** `Terminal tile`, and
//! `task-1687` a third, `Debug tile`, above that. The bottom of the window shows **one** of the three
//! and never two stacked, so pressing any of them shows its own tile and puts the others away —
//! which the window settles, not this file.
//!
//! Since `task-1697` a panel is not always where its button says it is: the terminal can be dragged
//! to the right and the explorer to the bottom. **The rail does not follow it**, and that is a
//! decision rather than an oversight — the reference editor moves a tool window's stripe button to the side the
//! window is on, and Unluminous has one rail on one edge, so its two groups say what a panel *is* (a
//! list, or a tile with a grid in it) rather than where it happens to be. A rail that reshuffled
//! itself on every drag would be a second thing moving while somebody was moving the first.
//!
//! What the rail did gain is a **right click**: it opens the panel's own menu, which is the only way
//! to move a panel that has been put away, since a panel that is not showing has no header to grab.
//!
//! A button that is on is a soft wash of the accent with its mark in the accent and a short accent bar
//! against the rail's left edge (`task-2219`). It used to be the pill every list draws for its chosen
//! row, at the full size of the button with the mark in near black, and three of those down a rail that
//! is nearly always in that state read as a highlighter. A filled `ACCENT` square would be louder still;
//! the pane being open is a state rather than a press.
//!
//! The rail is also the only way back once a pane has been put away. There used to be a small
//! disclosure button floating over the top left of the editing area for exactly that, and it is gone:
//! the rail does the job, always in the same place whether the explorer is showing or not, which is the
//! point of having one.
//!
//! Nothing here changes anything. Each button reports the `Action` it stands for, so the rail, the menus
//! and the keyboard all go down the one path in `UnluminousApp::run_action`.

use egui::Rect;

use crate::app::actions::{Action, GitAction};
use crate::app::dock::Panel;
use crate::services::shortcuts::{Bar, Kind, Tool};
use crate::theme::svg_icon;
use unluminous_shell::components::activity_bar as rail;

pub use unluminous_shell::components::activity_bar::{
    arranged, insertion_mark, landing, order_text, paint_mark, pane_icon, rail_mark, IconDrawer,
    Landing,
};

/// One of this window's rail buttons.
type Entry = rail::Entry<Action, Panel, Tool>;
/// A tool's button on the rail, as it was drawn this frame.
pub type ToolButton = rail::ToolButton<Tool>;
/// A button a crowded rail had no room for: its name, and what pressing it does. `None` for a tool.
pub type Hidden = rail::Hidden<Action>;
/// What the rail reported this frame.
pub type RailOutcome = rail::RailOutcome<Action, Panel, Tool>;

/// The Debug button's mark, the codicon `debug-continue`, on the rail and in the run widget. `task-2280`.
const DEBUG_MARK: IconDrawer = IconDrawer::Svg(&svg_icon::DEBUG_CONTINUE, 17.0);

/// What the rail needs to know to draw itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailState {
    pub explorer_visible: bool,
    /// Whether the editing area — the pane holding the tabs — is showing. `task-28` asks for its button under
    /// the folder one, so it is the second in the top group.
    pub editor_visible: bool,
    /// True when the commit panel is open.
    pub git_open: bool,
    /// False outside a repository, which dims the git button rather than removing it — the same rule
    /// the Git menu already follows.
    pub in_repository: bool,
    pub terminal_visible: bool,
    /// True when the Realm is showing - `task-1904`.
    pub realm_visible: bool,
    /// Whether the Realm plugin is switched on. Off, the button is absent. `task-2202`.
    pub realm_available: bool,
    /// True when the run tile is the one showing at the bottom of the window.
    pub run_visible: bool,
    /// True when the debug tile is the one showing along the bottom.
    pub debug_visible: bool,
    /// Whether the Text Options tool can apply to the tab that is showing. Its rail button is dimmed when it
    /// cannot, rather than absent, so the buttons under it do not move when the tab changes. `task-2404`.
    pub text_options_apply: bool,
    /// The same for the View Modes tool.
    pub view_modes_apply: bool,
    /// The tool whose flyout is open, which draws its button carved in.
    pub open_tool: Option<Tool>,
}

/// What the rail is asked to draw beside its own state: the buttons the plugins contributed, the order, and the
/// pins. `task-2404`.
#[derive(Debug, Clone, Default)]
pub struct RailInput<'a> {
    pub plugins: &'a [PluginButton],
    /// The `rail.order` setting.
    pub order: &'a str,
    /// The names of the buttons unpinned from the rail, which are not drawn.
    pub hidden: Vec<String>,
    /// The tools pinned to the rail, in [`Tool::ALL`]'s order.
    pub tools: Vec<Tool>,
}

/// One shortcut as the gallery draws it: its name, its mark, what kind it is and its home bar. `task-2404`.
#[derive(Clone, Copy)]
pub struct Card<'a> {
    pub name: &'a str,
    pub mark: IconDrawer,
    pub kind: Kind,
    pub home: Bar,
}

/// A button the rail draws for a pane a plugin contributed.
///
/// The rail's own two groups say what a panel **is** — a list at the top, a character grid at the
/// bottom — and a contributed button joins the group its manifest named. It is drawn after Unluminous's own,
/// so installing a plugin never moves a button somebody's hand already knows.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginButton {
    /// What the tooltip says, from `pane.label`.
    pub label: String,
    /// Which drawn icon, from `pane.icon`.
    pub icon: String,
    /// True when the pane is showing.
    pub on: bool,
    /// Which of the rail's two groups it is in.
    pub bottom: bool,
    /// The pane's `<plugin id>/<pane id>`, or a tab's own key, which is what the action carries.
    pub key: String,
    /// Which dock slot it is, so a right click opens the right panel's menu.
    pub slot: usize,
    /// What pressing it opens.
    pub opens: Opens,
}

/// Whether a plugin's rail button opens a docked pane or a tab in the editing area.
///
/// **A tab needs a button too**, which it did not have: the rail was built from the panes alone, so
/// Agent-Tasks — which contributes a tab rather than a pane, because a board needs the whole editing
/// area and not a 420 point column — could only be reached from the `Plugins` menu. `task-28` asks for
/// it on the rail under the chat icon, which is where a `top` group button lands.
///
/// A tab has no side and no dock slot, so a right click on one opens **no** menu: there is nothing to
/// move it to, which is the same reason the `Version Control` and `Editing Area` buttons open none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    Pane,
    Tab,
}

/// The names of the buttons the rail draws, top group and bottom group, top to bottom in each: what `landing`
/// is given to work out where a shortcut dropped on the rail from the top bar goes. `task-2404`.
pub fn group_names(state: RailState, input: &RailInput<'_>) -> (Vec<String>, Vec<String>) {
    let (top, bottom) = arranged_entries(state, input);
    (rail::entry_names(&top), rail::entry_names(&bottom))
}

/// Draw the rail into `area`, and report what was pressed.
pub fn show(ui: &mut egui::Ui, area: Rect, state: RailState, opacity: f32) -> RailOutcome {
    show_with(ui, area, state, opacity, &RailInput::default())
}

/// The same, with the buttons the plugins that are switched on contributed, the tools pinned to it, and without
/// the buttons unpinned from it, in the order the `rail.order` setting asks for.
pub fn show_with(
    ui: &mut egui::Ui,
    area: Rect,
    state: RailState,
    opacity: f32,
    input: &RailInput<'_>,
) -> RailOutcome {
    let (top, bottom) = arranged_entries(state, input);
    rail::show(ui, area, opacity, &top, &bottom)
}

/// The rail's buttons in the two groups, top to bottom in each, in the order `order` asks for.
///
/// The default order is the one the rail always had. The top group is the panes at the side, then what
/// plugins contributed to it. The bottom group is the three tiles along the bottom of the window with the
/// terminal in the corner, and the plugins' buttons above them.
fn arranged_entries(state: RailState, input: &RailInput<'_>) -> (Vec<Entry>, Vec<Entry>) {
    let (mut top, bottom) = every_entry(state, input.plugins);
    // A tool pinned to the rail joins the top group after the panes, and takes part in the order like any other
    // button (`task-2404`).
    top.extend(input.tools.iter().map(|tool| tool_entry(*tool, state)));
    rail::arrange_entries(top, bottom, &input.hidden, input.order)
}

/// Every pane button in its default group, Unluminous's own and the plugins', before any order or pin is applied.
fn every_entry(state: RailState, plugins: &[PluginButton]) -> (Vec<Entry>, Vec<Entry>) {
    let (mut top, bottom) = built_in_entries(state);
    let mut plugin_bottom = Vec::new();
    for button in plugins {
        let entry = Entry {
            name: button.label.clone(),
            draw: rail_mark(&button.icon),
            on: button.on,
            enabled: true,
            action: Some(match button.opens {
                Opens::Pane => Action::PluginPane { pane: button.key.clone() },
                Opens::Tab => Action::PluginTab { tab: button.key.clone() },
            }),
            // A tab has no side to be moved to, so no `Move to` rows. See [`Opens`].
            panel: match button.opens {
                Opens::Pane => Some(Panel::Plugin(button.slot as u8)),
                Opens::Tab => None,
            },
            tool: None,
        };
        match button.bottom {
            true => plugin_bottom.push(entry),
            false => top.push(entry),
        }
    }
    // A plugin's bottom button was counted up from the corner after Unluminous's own, so the first one is the
    // nearest the tiles.
    plugin_bottom.reverse();
    plugin_bottom.extend(bottom);
    (top, plugin_bottom)
}

/// The mark a tool is drawn with, on the rail, in the gallery and on its flyout's heading.
pub fn tool_mark(tool: Tool) -> IconDrawer {
    match tool {
        Tool::TextOptions => IconDrawer::Line(rux::Icon::Letters),
        Tool::ViewModes => IconDrawer::Line(rux::Icon::Halves),
        Tool::RunConfigurations => IconDrawer::Line(rux::Icon::Start),
    }
}

/// A tool's button on the rail. Dimmed while it cannot apply to the tab that is showing, so it never moves.
fn tool_entry(tool: Tool, state: RailState) -> Entry {
    let enabled = match tool {
        Tool::TextOptions => state.text_options_apply,
        Tool::ViewModes => state.view_modes_apply,
        Tool::RunConfigurations => true,
    };
    Entry {
        name: tool.name().to_owned(),
        draw: tool_mark(tool),
        on: state.open_tool == Some(tool),
        enabled,
        action: None,
        panel: None,
        tool: Some(tool),
    }
}

/// Every shortcut there is, as the gallery lists it: the panes and tabs in the rail's default order, then the
/// three tools. Nothing here asks whether one is pinned; the gallery asks that of each card. `task-2404`.
/// @param state - the rail's state, which says whether the Realm is on
/// @param plugins - the buttons the plugins that are switched on contributed
/// @param each - called with every card in turn
pub fn cards(state: RailState, plugins: &[PluginButton], mut each: impl FnMut(Card<'_>)) {
    let (top, bottom) = every_entry(state, plugins);
    for entry in top.iter().chain(bottom.iter()) {
        each(Card { name: &entry.name, mark: entry.draw, kind: Kind::Panel, home: Bar::Rail });
    }
    for tool in Tool::ALL {
        each(Card {
            name: tool.name(),
            mark: tool_mark(tool),
            kind: Kind::Tool(tool),
            home: Bar::Top,
        });
    }
}

/// Unluminous's own buttons in their default groups, top to bottom in each.
fn built_in_entries(state: RailState) -> (Vec<Entry>, Vec<Entry>) {
    let entry = |name: &str,
                 draw: IconDrawer,
                 on: bool,
                 enabled: bool,
                 action: Action,
                 panel: Option<Panel>| Entry {
        name: name.to_owned(),
        draw,
        on,
        enabled,
        action: Some(action),
        panel,
        tool: None,
    };
    let mut top = vec![
        entry(
            "Project",
            IconDrawer::Line(rux::Icon::Project),
            state.explorer_visible,
            true,
            Action::ToggleExplorer,
            Some(Panel::Explorer),
        ),
        // **Under the folder icon**, which is where `task-28` asks for it. Named `Editing Area` rather than
        // `Editor` or `Files`: `Editor` is the Settings window's own page for the same reason `Project` above is
        // the explorer, and no two controls in one window may share a name.
        //
        // It is not a `Panel`, so a right click on it opens no menu: the editing area is what is left when the
        // panels have taken their room, and there is no edge to move it to.
        entry(
            "Editing Area",
            IconDrawer::Line(rux::Icon::Document),
            state.editor_visible,
            true,
            Action::ToggleEditor,
            None,
        ),
        // Not `Git`: the menu bar already has a `Git`, and no two controls in one window may share a name. This
        // button opens the commit panel, which is a modal rather than a docked panel, so it has no side to be
        // moved to and its button opens no menu.
        entry(
            "Version Control",
            IconDrawer::Line(rux::Icon::Git),
            state.git_open,
            state.in_repository,
            Action::Git(GitAction::Commit),
            None,
        ),
    ];
    // The Realm - `task-1904`. In the **top** group, because a canvas is a surface with several character grids
    // inside it rather than one. Absent while its plugin is off, which is the rule a plugin's own rail button
    // keeps (`task-2202`).
    if state.realm_available {
        top.push(entry(
            "Realm",
            IconDrawer::Line(rux::Icon::Realm),
            state.realm_visible,
            true,
            Action::Realm(crate::app::actions::RealmAction::Toggle),
            Some(Panel::Realm),
        ));
    }
    // The three tiles that live along the bottom of the window, top to bottom, with the terminal in the corner,
    // which `task-1658`'s capture put it in. `Terminal tile` rather than `Terminal`, because `Edit -> Settings`
    // has a page called `Terminal` and the `View` menu has an entry called `Terminal`; `Run tile` and `Debug
    // tile` are named to match.
    let bottom = vec![
        entry(
            "Debug tile",
            DEBUG_MARK,
            state.debug_visible,
            true,
            Action::ToggleDebugTile,
            Some(Panel::Debug),
        ),
        entry(
            "Run tile",
            IconDrawer::Line(rux::Icon::RunTile),
            state.run_visible,
            true,
            Action::ToggleRunTile,
            Some(Panel::Run),
        ),
        entry(
            "Terminal tile",
            IconDrawer::Line(rux::Icon::Terminal),
            state.terminal_visible,
            true,
            Action::ToggleTerminal,
            Some(Panel::Terminal),
        ),
    ];
    (top, bottom)
}

#[cfg(test)]
mod icon_tests {
    use super::pane_icon;
    use crate::services::plugins::PANE_ICONS;
    use crate::theme::icon;

    #[test]
    fn every_named_icon_is_actually_drawn_rather_than_falling_back_to_the_board() {
        // The registry and the drawing are two lists, and a name added to one and not the other is a
        // rail button that quietly draws the wrong picture — which is what happened the first time
        // `database` and `table` were added, and it is invisible in every test that does not open the
        // image. This is that check as an assertion.
        // A function item cast to an integer is the whole of the question here -- two names draw
        // the same picture when they are the same function -- so the lint is answered rather than
        // worked around. `fn_addr_comparisons` is about *comparing* addresses across crates, which
        // this is not: both are `fn(&Painter, Pos2, Color32)` from this module.
        #[allow(clippy::fn_to_numeric_cast_any)]
        let address = |drawing: fn(&egui::Painter, egui::Pos2, egui::Color32)| drawing as usize;
        let fallback = address(pane_icon("nothing-like-this"));
        assert_eq!(fallback, address(icon::board), "the fallback is still the board");
        for name in PANE_ICONS {
            let drawn = address(pane_icon(name));
            if *name == "board" {
                continue;
            }
            assert_ne!(drawn, fallback, "`{name}` is in PANE_ICONS with no drawing behind it");
        }
    }
}
