//! The window's side of the Realm — `task-1904`.
//!
//! `services::realm` is the model and `components::realm` is the drawing. This is the third piece:
//! the pane, the gestures, the four node bodies, and the one place a canvas command turns into a
//! change.
//!
//! ## A node's body is drawn by the window, not by the component
//!
//! Three of the four node kinds need something only the window has — the terminal's renderer, the one
//! native browser child, a `Document` in `OpenFiles`. So the loop is here and the component is called
//! twice for each node: `parts_of` says where the body goes, the window draws it, and `frame` draws
//! the header, the ports and the grips **after** it, so those take the points they cover. That is
//! `components::resize_edges`'s ordering rule, applied inside a node.
//!
//! ## The keyboard, and what `active()` means while a node has it
//!
//! A File Editor node is an ordinary tab whose [`crate::app::files::Home`] is that node, so
//! `files.active()` answers with it while it has the keyboard and four hundred lines of `show_editor`
//! work on it unchanged. The pane loop already borrows the focus this way; this borrows it for a node.

use egui::{Pos2, Rect, Vec2};

use crate::app::actions::RealmAction;
use crate::app::dock;
use crate::app::files::{Home, OpenFile};
use crate::app::{Drag, Focus, UnluminousApp, ZoomClaim};

use crate::components::realm::{self as realm_view, add_modal, colour_picker, shape as shape_view};
use crate::services::realm::{
    live::Live, shape, store, Kind, Node, NodeId, Pipe, Realm, Shape, ShapeKind, SizeStep, State,
};

/// How long to wait before writing `space.conf` again after a write failed, in seconds.
const RETRY_A_FAILED_WRITE: f64 = 2.0;

/// The plugin whose settings a chat node reads and whose Settings page configures it.
///
/// A chat node's chat is its own rather than the registry's — see `Kind::Chat` — but the endpoints, the
/// permission and the two switches it runs under are one set of choices a person makes once. So the node
/// reads them out of the same folder the pane does, and `Settings -> Agent-Chat` governs both.
const AGENT_CHAT: &str = "agent-chat";

/// The plugin an Agent-Tasks node draws, which is the registry's own provider. See `Kind::Tasks`.
const AGENT_TASKS: &str = "agent-tasks";

/// What is being dragged on the canvas right now.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Gesture {
    #[default]
    None,
    /// The canvas itself is being dragged.
    Panning,
    /// A wire is being pulled out of a node's output port, or out of one of a shape's points. Where its free
    /// end is, in world points.
    ///
    /// **`backwards` is a connection picked up by the end it leaves from** (`task-2293`): `from` is then the
    /// node it arrives at, which stays where it is, and the free end is the one being moved to another source.
    /// `pipe` is what the connection carried, so one picked up and let go on another node carries the same.
    Wiring { from: NodeId, point: Option<usize>, at: Pos2, backwards: bool, pipe: Pipe },
}

/// A press on a wire that has not moved far enough yet to pick the wire up (`task-2293`): which connection,
/// where the press was in screen points, and whether it was nearer the end the wire arrives at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WirePress {
    pub edge: u64,
    pub at: Pos2,
    pub arriving_end: bool,
}

/// How far the pointer moves from a press on a wire before the wire is picked up, in screen points. Less is a
/// click, which leaves the wire alone.
const WIRE_PICK_UP: f32 = 4.0;

/// A shape whose words are being typed into. `task-2284`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typing {
    pub node: NodeId,
    /// Whether its text box has been asked for the keyboard yet. It is asked once, on the first frame.
    pub asked: bool,
    /// Whether the box has held the keyboard, which is what makes losing it the end of typing.
    pub held: bool,
    /// How many frames it has waited for the keyboard without being given it.
    pub waited: u32,
}

/// How many frames a shape's text box waits for the keyboard before typing is given up as not started.
const TYPING_WAITS: u32 = 20;

/// When the canvas's own state is being read back out of what is running behind it.
///
/// There were two walks of the nodes, each with its own `match` over the six kinds, and the two matches
/// disagreed in three arms — which is exactly the shape a reader cannot check, because the reason for each
/// disagreement was in a comment on one of them and nowhere near the other. There is one walk now and this
/// is the difference between the two moments, said once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// The ordinary pass, once a frame, while the window is still drawing.
    ///
    /// Everything a node holds is read here, and a terminal is asked what it is running on a clock rather
    /// than on every frame — see [`RealmState::asked_what_is_running`].
    EveryFrame,
    /// The last reading there will be, from `on_exit`, before anything is killed.
    ///
    /// **What each terminal node is running, asked before anything is killed.** It is read from the
    /// pseudoterminal, so a killed session answers nothing — and the ordinary reading is on a clock, at
    /// `WATCH_INTERVAL`, so a program started inside the last three quarters of a second would otherwise
    /// never be written down at all. The Codex Sol review of `task-1907` found that. One last reading costs
    /// one syscall a node and closes the window between the last tick and the window going. A browser node
    /// and a chat node are read here for the same reason with a different clock: a page moves whenever
    /// somebody clicks a link and a chat starts a conversation of its own, and the last of either before a
    /// window closes can land after the last frame that read it.
    ///
    /// **A File Editor node and a Folder node are deliberately not read here**, and that is the one place
    /// the two moments must not be made the same. The ordinary pass only runs once the view showing has
    /// been brought to life, because what it writes is derived from the live state and before the nodes are
    /// started that state is *empty* — so an editor node read too early writes an empty tab list over the
    /// saved one, which is the `task-1906` fault measured on the installed build. `on_exit` has no such
    /// guard and cannot have one, so it asks only about the three values that are read from something
    /// running rather than from the window. Neither of those two loses anything by being left out: a caret
    /// and a scroll only move on a frame, and the frame that moved them has already written them down.
    OnTheWayOut,
}

/// Which node, wire or view a right click was on, so the menu's entries can be parameterless.
///
/// `actions::tab_menu`'s rule: a right click **shows** what it was over before the menu is drawn, so
/// every entry is about the thing in hand and the `View` menu, the keyboard and `unluminous-cli action
/// run` can all ask for the same action.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InHand {
    pub wire: Option<u64>,
    /// The realm a right click on the realm bar was over, named by its path in the project.
    pub view: Option<std::path::PathBuf>,
}

/// Everything the window holds for the canvas.
#[derive(Debug)]
pub struct RealmState {
    pub realm: Realm,
    pub live: Live,
    pub visible: bool,
    pub gesture: Gesture,
    /// The add modal, while it is open.
    pub adding: Option<add_modal::State>,
    /// The realm manager, while it is open — `task-1906`.
    pub managing: Option<crate::components::realm::manager::State>,
    /// Where a right click menu is open, and which menu it is.
    pub menu: Option<(Pos2, Menu)>,
    pub in_hand: InHand,
    /// Which view's nodes have been brought to life.
    ///
    /// **Derived rather than fired from each of the places a view changes**, which is
    /// `follow_the_open_file`'s own rule: a list of the places that have to remember to start a
    /// view's terminals is a list whose next entry is the one that forgets. The `task-1904` review
    /// found exactly that — the strip of views changed the model and nothing else, so a view chosen
    /// from it had no sessions, no pages and no files behind its nodes.
    pub brought_to_life: Option<std::path::PathBuf>,
    /// The key of the realm tab that drew the canvas last, and the pass it drew it in. See
    /// `UnluminousApp::show_a_realm_tab`.
    pub tab_drawn: Option<(String, u64)>,
    /// The project's realm files, relative to it, as last listed. See `app::realm_files`.
    pub files: Vec<std::path::PathBuf>,
    /// The realms open as tabs on the bar, in the order they are drawn (`task-2293`). A realm file that is not
    /// here is still in the project, and the bar's folder button lists it. The open realm is always one of them.
    pub tabs: Vec<std::path::PathBuf>,
    /// A press on a wire waiting to become a drag (`task-2293`).
    pub wire_press: Option<WirePress>,
    /// The bar's folder dropdown, while it is open, and the chip it hangs from (`task-2293`).
    pub recent: Option<crate::components::realm::recent::State>,
    pub recent_anchor: Rect,
    /// How many nodes and connections each listed realm holds, read when the list was walked, for the
    /// realm manager's rows.
    pub counts: std::collections::HashMap<std::path::PathBuf, (usize, usize)>,
    /// When [`Self::files`] was last walked.
    pub listed_at: Option<std::time::Instant>,
    /// Why the realm the panel is on could not be read, when it could not. Shown on the panel's banner, and
    /// the realm is read only so nothing is written over the file.
    pub problem: Option<String>,
    /// Whether `.unluminous/space.conf` has been turned into realm files. Written to `workspace.conf` as
    /// `realm.imported`, so the import runs once a project.
    pub imported: bool,
    /// Realms made or changed in a window that was given no project to write them in, which is a test's
    /// window. Kept here so switching between them loses nothing. See `app::realm_files`.
    pub unsaved: std::collections::HashMap<std::path::PathBuf, Realm>,
    /// When a write of `space.conf` last failed, so a broken disk is not written to sixty times a
    /// second while the canvas stays marked as needing writing.
    pub write_failed_at: Option<f64>,
    /// When each terminal node was last asked what program is running in it.
    ///
    /// **A syscall rather than a field, so it is asked on a clock.** Everything else
    /// `note_where_the_nodes_are_reading` records is already in memory and costs an integer comparison a
    /// frame; `Session::foreground` is a `tcgetpgrp` and a process lookup, and asking it sixty times a second
    /// for every terminal node on a canvas would be the most expensive thing an idle window did. It is asked
    /// at [`crate::app::WATCH_INTERVAL`], which is the rate `FileTree::changed_on_disk` asks the disk at and
    /// for the same reason: what is being watched changes when a person does something, not between frames.
    pub asked_what_is_running: Option<std::time::Instant>,
    /// The rectangle the canvas body had last frame.
    ///
    /// What a command with no place of its own puts a node at — `realm add` with no `--x` — and what
    /// the keyboard's zoom is centred on. Read back from the drawing rather than worked out twice.
    pub body: Rect,
    /// A zoom that is still moving: where it is going, and the screen point it is about.
    ///
    /// **Here rather than on `Camera`**, because `Camera` is what `space.conf` holds and what a test
    /// compares: a canvas reopened tomorrow is at a zoom, not on its way to one. `task-1945`.
    pub glide: Option<(f32, Pos2)>,
    /// A picture of the page of the browser node the native view shows, drawn in its place while the
    /// camera's zoom moves. See [`PageStill`].
    pub still: Option<PageStill>,
    /// The shape whose words are being typed into, while they are. `task-2284`.
    pub typing: Option<Typing>,
    /// The colour picker, while it is open on a shape. The shape is drawn in the picker's colour until Apply
    /// writes it down or Cancel puts the old one back.
    pub picking: Option<colour_picker::State>,
    /// Where the canvas's last right click menu was opened, in screen points, which the picker opens beside.
    pub menu_was_at: Option<Pos2>,
}

/// How long a page's picture stays over it after the zoom stops, while the live page is laid out at its new
/// size underneath. With this wait, `_agent_output/task-2253-browser-zoom/repro.ps1` photographed the window
/// every 20 ms through a zoom out and back in and found no frame with the page drawn at the old size.
const PAGE_SETTLE: std::time::Duration = std::time::Duration::from_millis(160);

/// A picture of a browser node's page, drawn in the page's place while the canvas zoom moves (`task-2253`).
///
/// *"In realm view, the web browser content adjusts as I zoom in and out, however, it's very jagged/jittery
/// and isn't smooth. Often the content will be a bit smaller than the node as I'm zooming and will bounce
/// fill until I stop."* A page is a native child window and cannot be transformed, so the canvas zoomed it
/// by giving the engine a new bounds and a new zoom on every frame of a glide. The engine lays the page out
/// again on its own process after each one, so what was on the screen was always a layout a few frames old
/// in a rectangle that was not: measured with a page holding a box 300 CSS pixels wide, the box and the
/// viewport drifted apart by up to 3% while the camera moved and the right edge of the page ran off the node.
///
/// So on the frame a zoom starts the page is photographed, and until the camera stops the picture is drawn
/// in the node's own layer, which carries the camera like everything else in the node, so it scales with
/// the node exactly. The native view is left where it was and cut away entirely, so nothing is laid out
/// again while the camera moves. When the camera stops the view is given its new bounds and zoom, still cut
/// away, and shown again [`PAGE_SETTLE`] later, once the engine has drawn it at the new size.
pub struct PageStill {
    /// The browser node.
    pub node: u64,
    pub texture: egui::TextureHandle,
    /// Where the native view is left while the picture is showing, with the whole page cut away.
    pub held: crate::services::browser::BrowserPlacement,
    /// When the camera stopped and the live page was given its new size.
    pub released: Option<std::time::Instant>,
}

impl std::fmt::Debug for PageStill {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("PageStill")
            .field("node", &self.node)
            .field("released", &self.released)
            .finish()
    }
}

impl Default for RealmState {
    /// Written by hand because `egui::Rect` has none: a rectangle nothing has been drawn into yet is
    /// `Rect::ZERO`, which every reader of one in this file already treats as "not there".
    fn default() -> Self {
        Self {
            realm: Realm::default(),
            live: Live::default(),
            visible: false,
            gesture: Gesture::None,
            adding: None,
            managing: None,
            menu: None,
            in_hand: InHand::default(),
            brought_to_life: None,
            files: Vec::new(),
            tabs: Vec::new(),
            wire_press: None,
            recent: None,
            recent_anchor: Rect::ZERO,
            counts: std::collections::HashMap::new(),
            listed_at: None,
            problem: None,
            imported: false,
            unsaved: std::collections::HashMap::new(),
            write_failed_at: None,
            tab_drawn: None,
            asked_what_is_running: None,
            body: Rect::ZERO,
            glide: None,
            still: None,
            typing: None,
            picking: None,
            menu_was_at: None,
        }
    }
}

/// Which of the canvas's three right click menus is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Node,
    Wire,
    View,
}

impl RealmState {
    /// The node the commands and the keyboard are about.
    pub fn chosen(&self) -> Option<NodeId> {
        self.realm.chosen()
    }
}

impl UnluminousApp {
    // ------------------------------------------------------------------------------- drawing

    /// Draw the whole canvas: its header, its realm bar, its ground, its wires and its nodes.
    pub(crate) fn show_the_realm(&mut self, ui: &mut egui::Ui) {
        let rect = self.panel_rects.of(dock::Panel::Realm);
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let header = Rect::from_min_size(
            rect.min,
            Vec2::new(
                rect.width(),
                crate::components::agent_tasks::PANE_HEADER + crate::theme::glass::header_drop(),
            ),
        );
        let outcome = {
            let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(header));
            crate::components::agent_tasks::pane_header(
                &mut header_ui,
                header,
                "Realm",
                true,
                None,
                dock::Panel::Realm,
                self.settings.window_opacity(),
            )
        };
        self.note_a_panel_grab(dock::Panel::Realm, outcome.grab);
        if outcome.closed {
            self.show_a_panel(dock::Panel::Realm, false);
            return;
        }
        let below = Rect::from_min_max(Pos2::new(rect.left(), header.bottom()), rect.max);
        // One canvas, drawn once: while a realm tab is showing in the editing area the panel says so rather
        // than drawing the same nodes a second time.
        if self.a_realm_tab_is_showing() {
            ui.painter().rect_filled(
                below,
                0,
                crate::theme::pane_ground(
                    crate::theme::color::editor(),
                    self.settings.window_opacity(),
                ),
            );
            crate::app::realm_nodes::say_in_a_node(
                ui,
                below,
                u64::MAX,
                "This realm is showing in a tab.",
            );
            return;
        }
        self.show_the_realm_canvas(ui, below);
    }

    /// Draw the realm bar and the canvas under it into `rect`, which is the panel below its header or a
    /// whole realm tab.
    pub(crate) fn show_the_realm_canvas(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        self.make_sure_the_open_realm_is_on_disk();
        self.keep_the_realm_list_current();
        crate::services::frame_trace::phase("realm-files");
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), realm_view::VIEW_BAR));
        let body = Rect::from_min_max(Pos2::new(rect.left(), bar.bottom()), rect.max);
        self.realm.body = body;

        // **The same switch a plugin's decoration has.** `plugins.chrome` is what somebody turns off
        // when the rasteriser costs more than the depth is worth, and a canvas that ignored it would
        // be the one surface in the window that did. Off, it records nothing and costs nothing, and
        // every part of the canvas draws its flat form - each asks `chrome.is_recording()`.
        let chrome = match self.settings.plugin_chrome {
            true => crate::services::vello_canvas::Chrome::recording(),
            false => crate::services::vello_canvas::Chrome::off(),
        };
        let look = realm_view::Look {
            opacity: self.settings.window_opacity(),
            page: crate::theme::color::editor(),
            card: realm_view::card_colour(),
            header: realm_view::card_colour(),
            chrome: &chrome,
        };
        self.settle_the_zoom(ui, body);
        let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body));
        // Under glass the canvas stops at its glass panel, which stands in from the pane by
        // `glass::PANE_GAP` (`task-2287`): a node's shadow and a wire were drawn over the panel's rim and
        // into the gap between two panels. `clip_for_nodes` does the same for the nodes' own layers.
        let inside = match crate::theme::is_glass() {
            true => body.shrink(crate::theme::glass::PANE_GAP),
            false => body,
        };
        body_ui.set_clip_rect(inside);
        realm_view::ground(&body_ui, body, &self.realm.realm.camera, look);
        // The slot the decoration is rasterised into, reserved after the ground and before anything
        // else — the rule `show_the_plugin_panes` records: a ground painted after it covers the very
        // thing it is for.
        let slot = body_ui.painter().add(egui::Shape::Noop);

        let bar_outcome = {
            let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar));
            // **A path and a name a realm**, which is all the bar draws (`task-1984` A8).
            let views = self.realms_for_the_bar();
            let current = self.realm.realm.path.clone();
            let zoom = self.realm.realm.camera.zoom;
            realm_view::view_bar(&mut bar_ui, bar, &views, &current, zoom, look)
        };
        self.act_on_the_view_bar(bar_outcome);
        self.show_the_realm_banner(&body_ui, body);

        self.pick_up_a_pressed_wire(&body_ui, body);
        self.take_the_canvas_input(&mut body_ui, body);
        // **Borrowed rather than cloned** (`task-1984` A8): the canvas that is showing, with every
        // node on it, was deep copied on every frame to escape a borrow. `realm` is one field of
        // `self` and `body_ui` is a local, so there is no borrow to escape.
        let wire_outcome = {
            let view = &self.realm.realm;
            let camera = view.camera;
            realm_view::wires(&mut body_ui, body, view, &camera, look)
        };
        if let Some((at, edge)) = wire_outcome.menu {
            self.realm.in_hand.wire = Some(edge);
            self.realm.menu = Some((at, Menu::Wire));
        }
        if let Some((edge, at, arriving_end)) = wire_outcome.pressed {
            if matches!(self.realm.gesture, Gesture::None) && self.realm.realm.editable() {
                self.realm.wire_press = Some(WirePress { edge, at, arriving_end });
            }
        }
        crate::services::frame_trace::phase("realm-ground");
        self.show_the_realm_nodes(ui, &mut body_ui, body, look);
        crate::services::frame_trace::phase("realm-nodes");
        self.settle_the_wire_in_the_air(&body_ui, body);
        if self.realm.realm.nodes.is_empty() {
            realm_view::nothing_here_yet(&body_ui, body);
        }
        crate::services::frame_trace::phase("realm-wires");
        // Coarser while the camera is moving, which is every frame of a pan or of a zoom gliding to where
        // it is going - `task-2218`. The frame it stops on is drawn at the full resolution.
        let moving = self.realm.glide.is_some() || self.realm.gesture == Gesture::Panning;
        self.paint_the_chrome_while(
            &body_ui,
            slot,
            egui::Id::new("realm-canvas"),
            body,
            &chrome,
            moving,
        );
        crate::services::frame_trace::phase("realm-chrome");
        self.zoom_over_a_panel(ui, dock::Panel::Realm, body);
    }

    /// Pan, zoom and the right click that opens the add modal.
    ///
    /// Read before the nodes are drawn, over the whole body, so a node drawn afterwards takes the
    /// points it covers and only the empty canvas is left to this.
    fn take_the_canvas_input(&mut self, ui: &mut egui::Ui, body: Rect) {
        let response =
            ui.interact(body, ui.id().with("realm-canvas"), egui::Sense::click_and_drag());
        // A drag that began on a wire moves the wire, not the canvas.
        let on_a_wire =
            self.realm.wire_press.is_some() || matches!(self.realm.gesture, Gesture::Wiring { .. });
        if response.dragged() && !on_a_wire {
            let by = response.drag_delta();
            self.realm.realm.pan_by(by);
            self.realm.gesture = Gesture::Panning;
        } else if self.realm.gesture == Gesture::Panning {
            self.realm.gesture = Gesture::None;
        }
        if response.clicked() {
            self.realm.realm.choose(None);
            self.take_the_keyboard_for_the_realm();
        }
        if response.secondary_clicked() {
            if let Some(at) = response.interact_pointer_pos() {
                let world = self.realm.realm.camera.to_world(body.min, at);
                self.realm.adding = Some(add_modal::State { at: world, ..Default::default() });
            }
        }
        // The wheel over the **empty** canvas zooms, which is what Chordical does and what a canvas
        // means by a wheel. Over a node it is the node's.
        //
        // **Asked of the model rather than left to the hit test** (`task-2003`). This used to rely on a
        // node's own widgets having taken the point before it was reached, which is true where a node
        // has a widget under the pointer and false over its margins, its empty transcript, its board's
        // background — so a wheel there both zoomed the canvas and scrolled the node, and the node
        // slid away under the pointer while its contents moved. A node is a rectangle and the canvas
        // knows where every one of them is, so the question is answered from that.
        if response.hovered() {
            let steps = ui.input(|input| input.smooth_scroll_delta.y);
            let over_a_node = ui
                .ctx()
                .pointer_latest_pos()
                .map(|at| self.realm.realm.camera.to_world(body.min, at))
                .and_then(|world| self.realm.realm.node_at(world))
                .is_some();
            if steps.abs() > 0.5 && !over_a_node {
                if let Some(at) = ui.ctx().pointer_latest_pos() {
                    let notches = (steps / 50.0).clamp(-3.0, 3.0);
                    // **Off where the camera is going rather than off where it is**, so turning the wheel
                    // twice quickly is two notches rather than one and a half: the second notch used to be
                    // taken off a zoom the first had already reached, which made a fast scroll travel less
                    // than a slow one. `task-1945`.
                    let from = self.aimed_zoom();
                    self.aim_the_zoom_at(from * 1.1_f32.powf(notches), at);
                }
            }
        }
    }

    /// Where the camera's zoom is going: the glide's destination, or the zoom itself when it is still.
    pub(crate) fn aimed_zoom(&self) -> f32 {
        match self.realm.glide {
            Some((wanted, _)) => wanted,
            None => self.realm.realm.camera.zoom,
        }
    }

    /// Send the camera's zoom towards `wanted`, about the screen point `about`.
    ///
    /// **The point it is about is remembered with it**, because the pointer moves during a glide and the
    /// rule `zoom_to` keeps — the point under the pointer stays under the pointer — has to hold against the
    /// point the gesture started on rather than against wherever the pointer has got to since.
    pub(crate) fn aim_the_zoom_at(&mut self, wanted: f32, about: Pos2) {
        let wanted = wanted
            .clamp(crate::services::realm::node::MIN_ZOOM, crate::services::realm::node::MAX_ZOOM);
        if (wanted - self.realm.realm.camera.zoom).abs() < 0.0005 {
            self.realm.glide = None;
            return;
        }
        self.realm.glide = Some((wanted, about));
    }

    /// Put the zoom where it is by now, and ask for another frame while it is still moving.
    ///
    /// **The camera is written down on the way**, because a window closed mid-glide should come back where
    /// it looked rather than where it was going; `Realm::touch` is what marks the canvas as needing writing
    /// and it is asked for once at the end rather than on every frame of the glide.
    fn settle_the_zoom(&mut self, ui: &egui::Ui, body: Rect) {
        let Some((wanted, about)) = self.realm.glide else {
            return;
        };
        let seconds = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
        let now = self.realm.realm.camera.zoom;
        let next = crate::services::realm::Camera::glide(now, wanted, seconds);
        self.realm.realm.camera.zoom_to(next, body.min, about);
        match next == wanted {
            true => {
                self.realm.glide = None;
                self.realm.realm.touch();
            }
            false => ui.ctx().request_repaint(),
        }
    }

    /// Draw every node that can be seen, each into a layer of its own carrying the camera.
    fn show_the_realm_nodes(
        &mut self,
        ui: &mut egui::Ui,
        body_ui: &mut egui::Ui,
        body: Rect,
        look: realm_view::Look<'_>,
    ) {
        let camera = self.realm.realm.camera;
        let clip = realm_view::clip_for_nodes(body, ui.ctx().content_rect(), &camera);
        let to_global = egui::emath::TSTransform::new(
            body.min.to_vec2() - camera.at.to_vec2() * camera.zoom,
            camera.zoom,
        );
        let nodes: Vec<Node> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter(|node| realm_view::is_showing(node, body, &camera))
            .cloned()
            .collect();
        let wiring = matches!(self.realm.gesture, Gesture::Wiring { .. });
        // Which node the wire in the air would land on, worked out once from the model rather than
        // asked of each port - see the note in `components::realm::show_the_ports`. On a shape, which of its
        // points: the nearest, which is where letting go joins it (`task-2284`).
        let (landing, landing_point) = match self.realm.gesture {
            Gesture::Wiring { from, at, .. } => self.where_a_wire_would_land(from, at),
            _ => (None, None),
        };
        // **Which node the pointer is over is decided once, here, before any of them is drawn.**
        //
        // The loop below draws back to front, so a node asking "am I under the pointer" while it is drawn
        // answers yes for the *backmost* of a stack — and both the wheel and the modifier wheel then went to
        // the node underneath the one somebody was looking at, which the Codex Sol review of `task-1905`
        // found. One answer, worked out from the drawing order the way `View::node_at` does, and handed to
        // whichever node it names.
        //
        // The model's order is the whole truth about what is on top, since `task-2200` made the layers
        // follow it (see below), so the frontmost node the pointer is inside is the last one in the list.
        let pointer = body_ui
            .input(|input| input.pointer.hover_pos().or_else(|| input.pointer.latest_pos()))
            .filter(|at| body.contains(*at));
        let under_the_pointer = pointer.and_then(|at| {
            // Inside a shape's outline rather than its rectangle, so the corners of a diamond are the canvas.
            let world = camera.to_world(body.min, at);
            nodes.iter().rev().find(|node| node.contains(world)).map(|node| node.id)
        });
        // **The modifier wheel goes to that node**, before `zoom_over_a_panel` at the end of
        // `show_the_realm` can give it to the camera. `task-1905`.
        self.zoom_over_a_node(body_ui, under_the_pointer);
        // **And a press anywhere inside a node chooses it**, whichever widget inside the node takes the
        // click. `task-1945`: *"if I click a terminal node, etc, the node should be given focus."*
        //
        // Until this, a node became the chosen one from its header, its grips, and whatever its own body
        // happened to report — a terminal's grid and a folder's rows did, a board's cards and a chat's
        // transcript did not. So clicking a card on an Agent Tasks node left the keyboard wherever it
        // was, which on a canvas holding a browser node meant it stayed on the page: the page holds the
        // **operating system's** focus, and only Unluminous's own choice moving off that node hands it
        // back. See `services::browser::TheFocus`.
        //
        // Asked of `under_the_pointer`, which is worked out above from the drawing order and already
        // knows which of a stack of nodes is on top, rather than of a widget added under each node — a
        // widget cannot see a press a widget drawn over it consumed, and that is exactly the case this
        // is for.
        let pressed = body_ui
            .input(|input| input.pointer.button_pressed(egui::PointerButton::Primary))
            && pointer.is_some();
        if let (true, Some(node)) = (pressed, under_the_pointer) {
            if self.realm.chosen() != Some(node) || !matches!(self.focus, Focus::Realm) {
                // **Chosen, not raised**, since `task-2200`: the stacking order is what the node menu's
                // `Arrange` rows set, and a click that raised the node would undo `Send Backward` the
                // next time somebody clicked into the node they had just sent back.
                self.realm.realm.choose(Some(node));
                self.take_the_keyboard_for_the_realm();
            }
        }
        // Read again, because the press above may have changed it and the loop below decides which node
        // has the keyboard and draws its ring from this answer.
        let chosen = self.realm.chosen();
        let parent = body_ui.layer_id();
        let mut menu: Option<(Pos2, NodeId)> = None;
        // **Exactly the camera's zoom once it has stopped, and a quarter step above it while it glides.** A
        // glide that rasterised at every zoom it passed through would put a new size of every glyph on the
        // screen into both atlases on every frame. See `Crispness`. `task-2216`.
        let settled = self.realm.glide.is_none();
        let mut node_layers: Vec<egui::LayerId> = Vec::new();
        for (rank, node) in nodes.into_iter().enumerate() {
            // **A layer is named by its place in the drawing order, not by the node in it** (`task-2200`).
            // egui keeps a layer where it was first seen, and the sublayers of one parent keep their
            // relative order, so naming them `0, 1, 2, …` and always meeting them in that order makes
            // egui composite the nodes in exactly the model's order. Named by node, a layer kept the place
            // it was first given and the chosen one was moved to the top, so a node the model put behind
            // another still drew its text over it: *"The file editor text is above, even though the box is
            // behind"*.
            let layer = egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new(("realm-node-layer", rank)),
            );
            ui.ctx().set_sublayer(parent, layer);
            ui.ctx().set_transform_layer(layer, to_global);
            let parts = realm_view::parts_of(&node);
            let mut node_ui = ui.new_child(
                egui::UiBuilder::new()
                    .layer_id(layer)
                    .max_rect(node.rect())
                    .id_salt(("realm-node", node.id)),
            );
            node_ui.set_clip_rect(clip);
            let focused = Some(node.id) == chosen && matches!(self.focus, Focus::Realm);
            // **A shape is drawn whole by its own component**: it has no header, no body to fill and no card
            // behind it, because the outline is the node. `task-2284`.
            if let Some(held) = node.shape().cloned() {
                let title = self.name_of_a_node(&node);
                let framing = realm_view::Framing {
                    chosen: Some(node.id) == chosen,
                    keyboard: focused,
                    on_screen: camera.rect_to_screen(body.min, node.rect()),
                    visible: body,
                    wire_is_looking: wiring,
                    landing,
                    fallback_title: &title,
                    file_view: None,
                };
                let point = landing_point.filter(|_| landing == Some(node.id));
                let was_own = self.renderer.composite_through(to_global, settled);
                let outcome =
                    self.show_a_shape_node(&mut node_ui, &node, &held, framing, point, look);
                self.renderer.restore_compositing(was_own);
                node_layers.push(layer);
                if let Some(at) = outcome.menu {
                    menu = Some((at, node.id));
                }
                self.act_on_a_node(&node, outcome);
                continue;
            }
            realm_view::cover(&node_ui, &node, look);
            let has_the_pointer = under_the_pointer == Some(node.id);
            // **Unluminous's own glyph engine is told the transform this node is composited through**, around
            // the whole of it: the editor's and the terminal's glyphs are rasterised at the size they are seen
            // at and put on whole pixels of the window. The words `egui` lays out are sharpened once every node
            // has been drawn, below. Until `task-1945` only the body was covered, so a node's header was a
            // magnified bitmap even on an editor node.
            //
            // **Set and put back rather than held by a guard**, because the calls between them take
            // `&mut self`. Putting it back is the part that matters: left on, the canvas's zoom would
            // rasterise the glyphs of whatever is drawn after this node.
            let was_own = self.renderer.composite_through(to_global, settled);
            self.show_a_node_body(&mut node_ui, &node, parts.body, focused, has_the_pointer);
            let framing = realm_view::Framing {
                chosen: Some(node.id) == chosen,
                keyboard: focused,
                on_screen: camera.rect_to_screen(body.min, node.rect()),
                visible: body,
                wire_is_looking: wiring,
                landing,
                fallback_title: &self.name_of_a_node(&node),
                file_view: self.how_an_editor_node_shows_its_tab(&node),
            };
            let outcome = realm_view::frame(&mut node_ui, &node, framing, look);
            self.renderer.restore_compositing(was_own);
            node_layers.push(layer);
            if let Some(at) = outcome.menu {
                menu = Some((at, node.id));
            }
            self.act_on_a_node(&node, outcome);
        }
        // **Every word `egui` laid out in a node is laid out again at the size it is seen at**, once all of
        // them have been drawn: a node's title, a folder node's rows, the board, a chat, a browser node's
        // address bar, every `TextEdit` and every `rux` label. Once, after the loop, because every node's layer
        // carries the same camera and the pass finds the layers that share it. `task-2216`.
        crate::theme::crisp::sharpen_the_text_in(
            ui.ctx(),
            &node_layers,
            crate::services::text_renderer::Crispness::ladder(camera.zoom, settled),
        );
        if let Some((at, node)) = menu {
            self.realm.realm.choose(Some(node));
            self.realm.menu = Some((at, Menu::Node));
        }
    }

    /// Where a wire whose free end is at `at` would land: the node under it that is not the one it leaves,
    /// and on a shape the point nearest the free end. `task-2284`.
    fn where_a_wire_would_land(&self, from: NodeId, at: Pos2) -> (Option<NodeId>, Option<usize>) {
        let over = self.realm.realm.node_at(at).filter(|over| *over != from);
        let point = over.and_then(|id| self.realm.realm.node(id)).and_then(|node| {
            node.shape().map(|held| shape::nearest_anchor(held.shape, node.rect(), at))
        });
        (over, point)
    }

    /// Draw one shape node, with its words in a text box while they are being typed into. `task-2284`.
    ///
    /// **The words in the box are the shape's own**, read out of the model on every frame and written back the
    /// frame they change, so `realm view` answers with what is being typed and a window closed in the middle of a sentence
    /// keeps the sentence.
    fn show_a_shape_node(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        held: &Shape,
        framing: realm_view::Framing<'_>,
        landing_point: Option<usize>,
        look: realm_view::Look<'_>,
    ) -> realm_view::NodeOutcome {
        let joined = self.realm.realm.joined_points(node.id);
        let fill = match &self.realm.picking {
            Some(picking) if picking.node == node.id => Some(picking.colour()),
            _ => held.fill,
        };
        let typing = self.realm.typing.filter(|typing| typing.node == node.id);
        if let Some(typing) = typing.filter(|typing| !typing.asked) {
            // **Handed the keyboard on the next frame**, through the slot `app::hold_the_keyboard` reads before
            // anything is drawn: a text box created on the frame that asks for the keyboard is not yet there to
            // be given it. That is `controls::claim_the_field`'s own arrangement.
            let id = shape_view::text_box_id(node.id);
            ui.ctx().data_mut(|data| {
                data.insert_temp(crate::components::controls::wants_the_keyboard(), id)
            });
            self.realm.typing = Some(Typing { asked: true, ..typing });
        }
        let mut text = held.text.clone();
        let outcome = shape_view::frame(
            ui,
            node,
            held,
            shape_view::ShapeFraming { node: framing, joined: &joined, landing_point, fill },
            look,
            typing.is_some().then_some(&mut text),
        );
        if typing.is_some() && text != held.text {
            if let Err(problem) =
                self.realm.realm.change_shape(node.id, |held| held.text = text.clone())
            {
                self.message = Some(problem);
            }
        }
        if let Some(typing) = self.realm.typing.filter(|typing| typing.node == node.id) {
            let held_it = typing.held || outcome.typing;
            let waited = if outcome.typing { 0 } else { typing.waited + 1 };
            let given_up = !held_it && waited > TYPING_WAITS;
            let lost_it = typing.held && !outcome.typing;
            self.realm.typing = match outcome.finished || lost_it || given_up {
                true => None,
                false => Some(Typing { held: held_it, waited, ..typing }),
            };
        }
        outcome
    }

    /// Start typing in a shape, which is what a double click on it does. `task-2284`.
    ///
    /// It is chosen, the canvas takes the keyboard, and the shape's text box is handed the keyboard on the
    /// next frame. Refused on a read only realm, because the words are in the realm file.
    pub(crate) fn start_typing_in_a_shape(&mut self, node: NodeId) -> Result<(), String> {
        if let Some(why) = self.realm.realm.read_only_because() {
            return Err(format!("This realm is read only. {why}"));
        }
        if self.realm.realm.node(node).and_then(Node::shape).is_none() {
            return Err(format!("Node {node} is not a shape."));
        }
        self.realm.realm.choose(Some(node));
        self.take_the_keyboard_for_the_realm();
        self.realm.typing = Some(Typing { node, asked: false, held: false, waited: 0 });
        Ok(())
    }

    /// Put a shape on the canvas with its top left corner at `at`, choose it and start typing in it, which is
    /// what choosing a shape in the Add a node dialog does. `task-2284`.
    pub(crate) fn add_a_shape(&mut self, kind: ShapeKind, at: Pos2) -> NodeId {
        let node = self.realm.realm.add_shape(kind, at);
        if node != 0 {
            if let Err(problem) = self.start_typing_in_a_shape(node) {
                self.message = Some(problem);
            }
        }
        node
    }

    /// Open the colour picker on a shape, beside where its menu was. `task-2284`.
    pub(crate) fn open_the_colour_picker(&mut self, node: NodeId) -> Result<(), String> {
        if let Some(why) = self.realm.realm.read_only_because() {
            return Err(format!("This realm is read only. {why}"));
        }
        let Some(found) = self.realm.realm.node(node) else {
            return Err(format!("There is no node {node}."));
        };
        let Some(held) = found.shape() else { return Err(format!("Node {node} is not a shape.")) };
        let camera = self.realm.realm.camera;
        let on_screen = camera.rect_to_screen(self.realm.body.min, found.rect());
        let at = match self.realm.menu_was_at {
            Some(menu) => menu + Vec2::new(260.0, -40.0),
            None => Pos2::new(on_screen.right() + 16.0, on_screen.top()),
        };
        self.realm.picking = Some(colour_picker::State::new(node, held.fill, at));
        Ok(())
    }

    /// Change the chosen shape's words, its alignment or its size, which is what the `Text` submenu does.
    pub(crate) fn change_the_chosen_shape(&mut self, change: impl FnOnce(&mut Shape)) {
        let Some(node) = self.realm.chosen() else {
            self.message = Some("No node is chosen.".to_owned());
            return;
        };
        if let Err(problem) = self.realm.realm.change_shape(node, change) {
            self.message = Some(problem);
        }
    }

    /// Draw the colour picker, while it is open, and act on Apply and Cancel. `task-2284`.
    pub(crate) fn show_the_colour_picker(&mut self, ui: &egui::Ui) {
        let Some(mut picking) = self.realm.picking.take() else { return };
        // A shape that has gone takes its picker with it.
        if self.realm.realm.node(picking.node).and_then(Node::shape).is_none() {
            return;
        }
        let outcome = colour_picker::show(ui.ctx(), &mut picking);
        self.realm.picking = Some(picking);
        if outcome.apply || outcome.cancel {
            self.finish_the_colour_picker(outcome.apply);
        }
    }

    /// Close the colour picker: keep the colour it is on with `apply`, or leave the shape as it was. What the
    /// picker's Apply and Cancel and `realm shape <node> pick apply` and `cancel` all do.
    pub(crate) fn finish_the_colour_picker(&mut self, apply: bool) {
        let Some(picking) = self.realm.picking.take() else { return };
        if apply {
            let colour = picking.colour();
            if let Err(problem) =
                self.realm.realm.change_shape(picking.node, |held| held.fill = Some(colour))
            {
                self.message = Some(problem);
            }
        }
    }

    /// Where every node stacked in front of `node` is on the screen, cut to the canvas.
    ///
    /// A page in a browser or video node is a native child, which paints above everything egui draws, so
    /// it is cropped around these. `Realm::nodes` is the drawing order, so the nodes in front are the ones
    /// after it. `task-2207`: *"The web browser node doesn't respect the bring to front/back order."*
    pub(crate) fn nodes_in_front_of(&self, node: NodeId) -> Vec<Rect> {
        let camera = self.realm.realm.camera;
        let body = self.realm.body;
        let nodes = &self.realm.realm.nodes;
        let Some(at) = nodes.iter().position(|each| each.id == node) else {
            return Vec::new();
        };
        nodes[at + 1..]
            .iter()
            .map(|each| camera.rect_to_screen(body.min, each.rect()).intersect(body))
            .filter(|on_screen| on_screen.is_positive())
            .collect()
    }

    /// The modifier wheel over a node zooms **that node**, and the canvas gets it only when no node did.
    ///
    /// `task-1905`: *"If I CMD/CTRL mouse wheel while hovering over a node, that node should zoom in/out,
    /// rather than the entire canvas."* Both gestures reached the camera before — the plain wheel through
    /// `take_the_canvas_input` and the modifier one through `zoom_over_a_panel` — and nothing reached a
    /// node.
    ///
    /// **Claimed here, before `zoom_over_a_panel(Panel::Realm)` is reached**, which is the last line of
    /// `show_the_realm`: the zoom claim is the lock, one level further in than `task-1771` put it. And
    /// `zoom_steps` is called **at most once a frame**, because calling it twice spends the same notch
    /// twice — so which node the pointer is in is decided first and it is called once for that node.
    fn zoom_over_a_node(&mut self, ui: &egui::Ui, under_the_pointer: Option<NodeId>) {
        if self.zoom == ZoomClaim::Taken {
            return;
        }
        let Some(node) = under_the_pointer else {
            return;
        };
        self.zoom = ZoomClaim::Taken;
        let steps = self.zoom_steps(ui);
        if steps != 0 {
            self.zoom_a_node(node, steps);
        }
    }

    /// Take `steps` off or on to how big one node draws what it holds.
    ///
    /// **Each kind walks the number that really decides its size**, which is `task-1771`'s rule — where a
    /// pane already has a size a person chooses, the zoom walks that setting, because one number saying how
    /// big the text is beats a setting and a multiplier that can disagree. A terminal and an editor have a
    /// point size; a folder has none of its own, so its is a multiplier; a page's size is the page's own
    /// business and `wry` has `WebView::zoom` for it.
    pub(crate) fn zoom_a_node(&mut self, node: NodeId, steps: i32) {
        let Some(found) = self.realm.realm.node(node).cloned() else { return };
        let up = steps > 0;
        match found.kind() {
            Kind::Terminal => self.step_a_node_font(node, steps),
            // A shape's words walk the Text menu's sizes, one step a notch. `task-2284`.
            Kind::Shape => {
                let step = if up { SizeStep::Larger } else { SizeStep::Smaller };
                let _ = self.realm.realm.change_shape(node, |held| {
                    for _ in 0..steps.abs() {
                        held.size = step.apply(held.size);
                    }
                });
            }
            // Nothing in a sound, a video or a node this build does not know has a size to change.
            Kind::Audio | Kind::Video | Kind::Unknown => {}
            Kind::Image => {
                let was = match &found.state {
                    State::Image(image) => image.zoom,
                    _ => 1.0,
                };
                let mut zoom = was;
                for _ in 0..steps.abs() {
                    zoom = crate::settings::step_zoom(zoom, up);
                }
                if (zoom - was).abs() > 0.001 {
                    self.realm.realm.change(node, |state| {
                        if let State::Image(image) = state {
                            image.zoom = zoom;
                            image.fit = crate::services::realm::Fit::Actual;
                        }
                    });
                }
            }
            Kind::Editor | Kind::Note => {
                let was = realm_view::editor_font_size_of(&found, self.settings.font_size);
                let mut size = was;
                for _ in 0..steps.abs() {
                    size = crate::settings::step_font_size(size, up);
                }
                if (size - was).abs() < 0.01 {
                    return;
                }
                self.realm.realm.change(node, |state| match state {
                    State::Editor(editor) => editor.font_size = size,
                    State::Note(note) => note.font_size = size,
                    _ => {}
                });
                // The tab in this node is laid out again at the new size, which is what makes it show.
                if let Some(index) = self.files.tab_in_node(node) {
                    self.files.at_mut(index).cached.mark_stale();
                }
            }
            // **The three kinds with no point size of their own walk a multiplier**, which is
            // `task-1771`'s answer for a panel a plugin contributed: the rows, the indents and the
            // lettering are all the style guide's numbers, and one multiplier reaches every one of them.
            Kind::Folder | Kind::Chat | Kind::Tasks => {
                let was = node_zoom_of(&found);
                let mut zoom = was;
                for _ in 0..steps.abs() {
                    zoom = crate::settings::step_zoom(zoom, up);
                }
                if (zoom - was).abs() < 0.001 {
                    return;
                }
                self.realm.realm.change(node, |state| set_node_zoom(state, zoom));
            }
            // **A page's own zoom, because a page is not Unluminous's drawing at all.** How big it is
            // drawn is the engine's, and `wry::WebView::zoom` is what changes it.
            Kind::Browser => {
                let was = self.realm.live.page_zoom_of(node);
                let mut zoom = was;
                for _ in 0..steps.abs() {
                    zoom = crate::settings::step_zoom(zoom, up);
                }
                if (zoom - was).abs() < 0.001 {
                    return;
                }
                self.realm.live.set_page_zoom(node, zoom);
                if let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) {
                    if let Err(problem) = self.browser.zoom(tab, f64::from(zoom)) {
                        self.message = Some(problem);
                    }
                }
            }
        }
    }

    /// Act on what one node's frame reported.
    fn act_on_a_node(&mut self, node: &Node, outcome: realm_view::NodeOutcome) {
        if outcome.chose {
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
        if let Some(by) = outcome.moved {
            self.realm.realm.move_node(node.id, node.at + by);
        }
        if let Some((grip, by)) = outcome.resized {
            let mut rect = crate::services::realm::geometry::resized(
                node.rect(),
                grip,
                by,
                node.kind().smallest(),
            );
            // **Shift keeps a shape square** while it is resized. `task-2284`.
            if outcome.square && node.kind() == Kind::Shape {
                rect = shape::squared(rect, grip);
            }
            self.realm.realm.place_node(node.id, rect);
        }
        if let Some(at) = outcome.wiring {
            self.realm.gesture = Gesture::Wiring {
                from: node.id,
                point: outcome.point,
                at,
                backwards: false,
                pipe: Pipe::Off,
            };
        }
        if outcome.edit {
            if let Err(problem) = self.start_typing_in_a_shape(node.id) {
                self.message = Some(problem);
            }
        }
        if outcome.font_step != 0 {
            self.step_a_node_font(node.id, outcome.font_step);
        }
        if let Some(view) = outcome.view {
            if let Err(problem) = self.set_a_nodes_view(node.id, view) {
                self.message = Some(problem);
            }
            self.realm.realm.choose(Some(node.id));
        }
        if outcome.closed {
            self.close_a_realm_node(node.id);
        }
    }

    /// Pick up the wire a press landed on once the pointer has moved from it, or forget the press when the
    /// button comes up first (`task-2293`): *"When I have two nodes connected, and I click a connector, i
    /// should be able to drag/disconnect it."*
    ///
    /// **Picking a wire up takes it off the canvas**, and the end that was nearer the press is the free end of
    /// the wire in the air. Let go over a node, `settle_the_wire_in_the_air` connects it there; let go over
    /// nothing, it stays disconnected, which is what pulling a wire off a port means in every node editor.
    fn pick_up_a_pressed_wire(&mut self, ui: &egui::Ui, body: Rect) {
        let Some(press) = self.realm.wire_press else { return };
        let (down, pointer) =
            ui.input(|input| (input.pointer.primary_down(), input.pointer.latest_pos()));
        if !down {
            self.realm.wire_press = None;
            return;
        }
        let Some(pointer) = pointer else { return };
        if pointer.distance(press.at) < WIRE_PICK_UP {
            return;
        }
        self.realm.wire_press = None;
        let Some(edge) = self.realm.realm.edges.iter().find(|edge| edge.id == press.edge).cloned()
        else {
            return;
        };
        if !self.realm.realm.disconnect(edge.id) {
            return;
        }
        let at = self.realm.realm.camera.to_world(body.min, pointer);
        self.message = Some(
            "Let go on a node to connect it there, or anywhere else to leave it disconnected."
                .to_owned(),
        );
        self.realm.gesture = match press.arriving_end {
            true => Gesture::Wiring {
                from: edge.from,
                point: edge.from_point,
                at,
                backwards: false,
                pipe: edge.pipe,
            },
            false => Gesture::Wiring {
                from: edge.to,
                point: edge.to_point,
                at,
                backwards: true,
                pipe: edge.pipe,
            },
        };
    }

    /// Draw the wire that is being pulled out of a port, and let it go when the button comes up.
    ///
    /// **A wire to or from a shape leaves and arrives along the way out of the points it joins**, and lands on
    /// the point of the shape nearest where it was let go. `task-2284`.
    fn settle_the_wire_in_the_air(&mut self, ui: &egui::Ui, body: Rect) {
        let Gesture::Wiring { from, point, at, backwards, pipe } = self.realm.gesture else {
            return;
        };
        if backwards {
            self.settle_a_wire_picked_up_by_its_source(ui, body, from, point, at, pipe);
            return;
        }
        let camera = self.realm.realm.camera;
        let Some(node) = self.realm.realm.node(from) else {
            self.realm.gesture = Gesture::None;
            return;
        };
        let leaving = match point.and_then(|point| node.anchors().get(point).copied()) {
            Some(anchor) => anchor,
            None => shape::Anchor { at: node.output_port(), out: Vec2::new(1.0, 0.0) },
        };
        let start = camera.to_screen(body.min, leaving.at);
        let (over, landing_point) = self.where_a_wire_would_land(from, at);
        let arriving = over
            .zip(landing_point)
            .and_then(|(id, point)| self.realm.realm.node(id)?.anchors().get(point).copied());
        match point.is_some() || arriving.is_some() {
            true => {
                let end =
                    camera.to_screen(body.min, arriving.map(|anchor| anchor.at).unwrap_or(at));
                let from = shape::Anchor { at: start, out: leaving.out };
                realm_view::directed_wire_in_the_air(
                    ui,
                    body,
                    from,
                    end,
                    arriving.map(|anchor| anchor.out),
                    over.is_some(),
                );
            }
            false => {
                let end = camera.to_screen(body.min, at);
                realm_view::wire_in_the_air(ui, body, start, end, over.is_some());
            }
        }
        // A drag that ended over nothing is a drag that was thought better of, which is the promise
        // the explorer's row drag and the tab drag already make.
        if ui.input(|input| input.pointer.any_released()) {
            self.realm.gesture = Gesture::None;
            if let Some(over) = over {
                self.land_the_wire(from, point, over, landing_point, pipe);
            }
        }
    }

    /// The same for a connection picked up by the end it leaves from: the node it arrives at stays put, and the
    /// free end is let go on the node it should come from instead (`task-2293`).
    fn settle_a_wire_picked_up_by_its_source(
        &mut self,
        ui: &egui::Ui,
        body: Rect,
        to: NodeId,
        to_point: Option<usize>,
        at: Pos2,
        pipe: Pipe,
    ) {
        let camera = self.realm.realm.camera;
        let Some(node) = self.realm.realm.node(to) else {
            self.realm.gesture = Gesture::None;
            return;
        };
        let arriving = match to_point.and_then(|point| node.anchors().get(point).copied()) {
            Some(anchor) => anchor,
            None => shape::Anchor { at: node.input_port(), out: Vec2::new(-1.0, 0.0) },
        };
        let (over, landing_point) = self.where_a_wire_would_land(to, at);
        let leaving = over
            .zip(landing_point)
            .and_then(|(id, point)| self.realm.realm.node(id)?.anchors().get(point).copied());
        let start = camera.to_screen(body.min, leaving.map(|anchor| anchor.at).unwrap_or(at));
        let end = camera.to_screen(body.min, arriving.at);
        realm_view::directed_wire_in_the_air(
            ui,
            body,
            shape::Anchor {
                at: start,
                out: leaving.map(|anchor| anchor.out).unwrap_or(Vec2::new(1.0, 0.0)),
            },
            end,
            Some(arriving.out),
            over.is_some(),
        );
        if ui.input(|input| input.pointer.any_released()) {
            self.realm.gesture = Gesture::None;
            if let Some(over) = over {
                self.land_the_wire(over, landing_point, to, to_point, pipe);
            }
        }
    }

    /// A wire was let go over another node: from a point of the first, to a point of the second when it is
    /// a shape.
    fn land_the_wire(
        &mut self,
        from: NodeId,
        from_point: Option<usize>,
        to: NodeId,
        to_point: Option<usize>,
        pipe: Pipe,
    ) {
        match self.realm.realm.connect_at(from, from_point, to, to_point, pipe) {
            Ok(_) => self.message = Some("Connected.".to_owned()),
            Err(problem) => self.message = Some(problem),
        }
    }

    // ------------------------------------------------------------------------------- the bodies

    /// Draw whatever one node holds, into the rectangle under its header.
    fn show_a_node_body(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        body: Rect,
        focused: bool,
        has_the_pointer: bool,
    ) {
        if body.width() < 2.0 || body.height() < 2.0 {
            return;
        }
        // **A node's glyphs are rasterised at the size they are composited at**, which the caller has
        // already said — see the note in `show_the_realm_nodes`, which sets both text engines around the
        // body *and* the frame. It used to be set here, around the body alone, so a node's own header was
        // still a magnified bitmap. `task-1907`, and `task-1945` for the half it left out.
        match node.kind() {
            // The terminal's grid and the editing area both read the wheel themselves, off a `Response`
            // rather than off `Context::rect_contains_pointer` — and a `Response` comes from egui's hit
            // test, which does include a node's layer. So those two work inside a node with no help, and
            // taking the wheel out of the frame for them would stop them working.
            Kind::Terminal => self.show_a_terminal_node(ui, node, body, focused),
            // A page is a native child and scrolls itself, under the operating system's own pointer.
            Kind::Browser => self.show_a_browser_node(ui, node, body, focused),
            Kind::Folder => self.show_a_folder_node(ui, node, body, focused, has_the_pointer),
            Kind::Editor => self.show_an_editor_node(ui, node, body, focused),
            Kind::Chat => self.show_a_chat_node(ui, node, body, focused, has_the_pointer),
            Kind::Tasks => self.show_a_tasks_node(ui, node, body, focused),
            Kind::Image => self.show_an_image_node(ui, node, body, focused),
            Kind::Audio => self.show_an_audio_node(ui, node, body, focused),
            Kind::Video => self.show_a_video_node(ui, node, body, focused),
            Kind::Note => self.show_a_note_node(ui, node, body, focused),
            // A shape is drawn whole by `show_a_shape_node` and never reaches here.
            Kind::Shape => {}
            Kind::Unknown => self.show_an_unknown_node(ui, node, body),
        }
    }

    /// A terminal node: `components::terminal_panel::grid`, which is what the terminal tile and the
    /// run tile already share.
    fn show_a_terminal_node(&mut self, ui: &mut egui::Ui, node: &Node, body: Rect, focused: bool) {
        let font = realm_view::font_size_of(node, self.settings.terminal_font_size);
        let opacity = self.settings.window_opacity();
        let id = format!("realm-terminal-{}", node.id);
        let outcome = {
            let (session, selecting) = self.realm.live.terminal_and_selection(node.id);
            crate::components::terminal_panel::grid(
                ui,
                body,
                session,
                selecting,
                focused,
                &id,
                "This terminal has not been started.",
                &self.renderer,
                font,
                opacity,
                false,
            )
        };
        if outcome.take_focus {
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
        if let Some(text) = outcome.copy {
            ui.ctx().copy_text(text);
        }
    }

    /// A browser node: Unluminous's own toolbar, and the rectangle the one native child view is placed in.
    ///
    /// **The toolbar is drawn whether or not the node has a page**, which is the whole of `task-1905`'s
    /// first report. This used to return before reaching the component whenever there was no tab yet, so
    /// the node had no address bar — and the only ways to give it an address were `realm browser go` and
    /// `realm add --url`. An address bar on a browser node is not a control that can never apply; it is
    /// the control that makes the node usable.
    fn show_a_browser_node(&mut self, ui: &mut egui::Ui, node: &Node, body: Rect, focused: bool) {
        let tab = self.realm.live.browser(node.id).cloned();
        // **Every node's page renders**, since a page has a view of its own (`task-2270`). Only a window kept to
        // one view says so for the others, with the sentence `browser_view::show` says for a second tab.
        let showing = tab.as_ref().is_none_or(|tab| self.browser.renders(tab.id));
        // What is being typed lives on the node, so it survives the node scrolling off the canvas and
        // stopping being drawn. Taken out, handed over, and put back if it changed.
        let mut typed = match &node.state {
            State::Browser(browser) => browser.typed.clone(),
            _ => String::new(),
        };
        let mut editing = matches!(&node.state, State::Browser(browser) if browser.editing);
        let suggestions = self.suggestions_for(&typed, editing);
        let picking = tab.as_ref().is_some_and(|tab| self.browser.picking() == Some(tab.id))
            || self.pick_when_showing.is_some_and(|(waiting, _)| waiting == node.id);
        let (outcome, placement) = crate::components::browser_view::show(
            ui,
            body,
            crate::components::browser_view::Toolbar {
                tab: tab.as_ref(),
                typed: &mut typed,
                editing: &mut editing,
                id: egui::Id::new(("realm-browser-address", node.id)),
                pickable: crate::services::browser::SUPPORTED,
                pinned: matches!(&node.state, State::Browser(browser) if browser.pin.is_some()),
                picking,
                suggestions,
            },
            focused,
            showing,
        );
        if let Some(mut placement) = placement {
            // **A native child view is a real window, so its placement is in the window's own points.**
            // Everything else about a node is drawn in world points into a layer carrying the camera, and
            // the rectangle that comes back from the component is in those — so handed over as it stands,
            // the page was placed at the node's *world* position and drawn up and to the left of the node,
            // at the wrong size. `task-1905`, reported against the installed build.
            //
            // The whole rectangle is converted rather than only its corner, so the page is also the size it
            // is on the screen: a canvas at 0.5 draws a node half as wide, and a page that kept its world
            // size would hang out of it. That is what "resize/zoom/etc" asks for, and it costs one call.
            let camera = self.realm.realm.camera;
            let page = placement.area;
            let whole = camera.rect_to_screen(self.realm.body.min, placement.area);
            // **The page keeps its whole width and the crop is a separate answer.**
            //
            // `set_bounds` is the page's *viewport* as well as its position, so cutting it to the pane makes
            // a responsive page **relay out** into what is left — which is `task-1907`'s *"the full browser
            // page is shown but resized to 50% width"* and `task-1914`'s report of the same thing at the
            // canvas's own edge: *"if the node is halfway off the screen on the right, then the page content
            // width is 50%, rather than just have half the page not shown."*
            //
            // Overflowing the pane instead is worse and was measured on `task-1907`: only the right edge here
            // is the window's own, so past the left a page covers the activity rail, past the top the title
            // bar and the tabs, and past the bottom the status bar — a native child composites above
            // everything egui draws.
            //
            // So both are sent. `area` is the whole node, which is what the page lays itself out against, and
            // `visible` is the part of it inside the pane, which is what may be painted.
            // `services::browser`'s `clip_to_the_visible_part` is where a platform crops to it, and it says
            // what each one can do.
            placement.area = whole;
            placement.visible = whole.intersect(self.realm.body);
            // **The camera's zoom is spent on the page's own zoom, because a native child cannot be
            // transformed.** Everything else in a node is drawn into a layer carrying the camera, so it is
            // genuinely scaled; a `WebView` has no such transform, and `set_bounds` alone would make a
            // half-size node **reflow** its page at half the width rather than draw it half as large. The
            // Codex Sol review of `task-1905` named that, and the page's own zoom is the only lever `wry`
            // offers. It is combined with whatever zoom the node was given, so the two compose.
            //
            // **It travels on the placement rather than being sent from here** — `task-2004`. This is
            // inside the egui pass and the bounds are sent from `raw_input_hook` before it, off the
            // placement the *previous* frame recorded, so the page was being scaled one step ahead of the
            // rectangle it was drawn into on every frame of a zoom. A page's layout viewport is the one
            // divided by the other, so it was wrong by one step for the whole glide, which is the
            // reported jitter. See `services::browser::BrowserPlacement::zoom`.
            let wanted = self.realm.live.page_zoom_of(node.id) * camera.zoom;
            placement.zoom = Some(f64::from(wanted));
            placement.over = self.nodes_in_front_of(node.id);
            // A node scrolled off the canvas has nothing on the screen to place, and a rectangle with no room
            // in it would ask the view to be a pixel wide somewhere on the pane's edge. Asked of the
            // **visible** part, because the whole one is now the node wherever it is.
            if placement.visible.width() > 1.0 && placement.visible.height() > 1.0 {
                let placement = match (&tab, showing) {
                    (Some(tab), true) => {
                        self.hold_the_page_still_while_zooming(ui, node.id, tab.id, page, placement)
                    }
                    _ => placement,
                };
                self.browser_placements.push(placement);
            }
        }
        let changed = match &node.state {
            State::Browser(browser) => browser.typed != typed || browser.editing != editing,
            _ => false,
        };
        if changed {
            self.realm.realm.change(node.id, |state| {
                if let State::Browser(browser) = state {
                    browser.typed = typed;
                    browser.editing = editing;
                }
            });
        }
        if let Some(command) = outcome.command {
            match (&tab, command) {
                // **An address typed at a node that has no page yet.** There is no tab to send a command
                // to, so the node is pointed at it directly — the same function `realm browser go` calls.
                (None, crate::services::browser::BrowserCommand::Go(address)) => {
                    if let Err(problem) = self.send_a_realm_browser_to(node.id, address.trim()) {
                        self.message = Some(problem);
                    }
                }
                (Some(tab), command) => self.run_browser_command(tab.id, command),
                (None, _) => {}
            }
        }
        if outcome.took_focus {
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
    }

    /// Draw a picture of a browser node's page in its place while the canvas zoom moves, and say where the
    /// native view goes meanwhile. See [`PageStill`].
    ///
    /// @param ui - the node's own layer, which carries the camera
    /// @param node - the browser node
    /// @param tab - the tab the native view is showing for it
    /// @param page - the page's rectangle in canvas points, which is where the picture is drawn
    /// @param placement - where the live page would go this frame
    fn hold_the_page_still_while_zooming(
        &mut self,
        ui: &egui::Ui,
        node: u64,
        tab: u64,
        page: Rect,
        placement: crate::services::browser::BrowserPlacement,
    ) -> crate::services::browser::BrowserPlacement {
        let moving = self.realm.glide.is_some();
        let cut_away = |mut placement: crate::services::browser::BrowserPlacement| {
            placement.over.push(placement.visible);
            placement
        };
        let mut still = match self.realm.still.take() {
            Some(still) if still.node == node => still,
            // A picture of another node's page is of no use here, and neither is starting one when the
            // camera is still.
            _ if !moving => return placement,
            _ => {
                let Some(picture) = self.browser.photograph(tab) else { return placement };
                // Through `picture::upload`, because a node zoomed in is a page wider than the card's
                // largest texture, and wgpu ended the program on 9067 pixels (`task-2320`).
                let texture = crate::services::picture::upload(
                    ui.ctx(),
                    "realm-page-still".to_owned(),
                    picture,
                    egui::TextureOptions::LINEAR,
                );
                PageStill { node, texture, held: cut_away(placement.clone()), released: None }
            }
        };
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter().image(still.texture.id(), page, uv, egui::Color32::WHITE);
        still.held.focused = placement.focused;
        let now = std::time::Instant::now();
        let held = match (moving, still.released) {
            // While the camera moves the view stays exactly where it was, so the engine lays nothing out.
            (true, _) => {
                still.released = None;
                still.held.clone()
            }
            // The camera has stopped: the view is given its new size, still cut away, so it is drawn at
            // that size before it is shown.
            (false, None) => {
                still.released = Some(now);
                still.held = cut_away(placement.clone());
                still.held.clone()
            }
            (false, Some(at)) if now.duration_since(at) < PAGE_SETTLE => {
                still.held = cut_away(placement.clone());
                still.held.clone()
            }
            (false, Some(_)) => {
                ui.ctx().request_repaint();
                return placement;
            }
        };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        self.realm.still = Some(still);
        held
    }

    /// A folder node: `components::explorer`, with its panel furniture left off.
    ///
    /// **The window reads the wheel and the explorer is told where to scroll.** A `ScrollArea` inside a
    /// node can never take the wheel itself — see `Live::scrolls` for the reason, which is that a node's
    /// layer registers no `AreaState` and so `Context::rect_contains_pointer` is false everywhere inside
    /// one. `task-1905` reports that as *"I can't scroll the node"*. What is used instead is the
    /// `View::scroll_to` and `ExplorerOutcome::scroll` pair the panel's own zoom already drives.
    fn show_a_folder_node(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        body: Rect,
        focused: bool,
        has_the_pointer: bool,
    ) {
        self.make_sure_a_node_has_a_tree(node);
        let selected = self.realm.live.tree_selection(node.id).map(std::path::Path::to_path_buf);
        let showing = self.files.active().path().map(std::path::Path::to_path_buf);
        let opacity = self.settings.window_opacity();
        let scroll = self.wheel_over_a_folder_node(ui, node, has_the_pointer);
        let node_zoom = realm_view::folder_zoom_of(node);
        // **The icons and the git colours, before the borrow.** `task-1904` asked for a node to have the
        // same style and functionality as the panel, and this was the one place it did not: the closure was
        // a placeholder answering `default()`, so a `.rs` file had no Rust icon and a modified file no
        // colour. `task-1906` is the report. See `decorations_for_a_folder_node` for why it is a map built
        // first rather than a question asked per row.
        let decorations = self.decorations_for_a_folder_node(ui.ctx(), node.id);
        let outcome = {
            let decorate = |path: &std::path::Path| -> crate::components::explorer::Decoration {
                decorations.get(path).cloned().unwrap_or_default()
            };
            let Some(tree) = self.realm.live.tree_mut(node.id) else { return };
            let mut filter = match &node.state {
                State::Folder(folder) => folder.filter.clone(),
                _ => String::new(),
            };
            let view = crate::components::explorer::View {
                current: showing.as_deref(),
                selected: selected.as_deref(),
                chosen: &[],
                outside_drag: None,
                keyboard: focused,
                unsaved: false,
                reveal: false,
                reveal_selected: false,
                opacity,
                zoom: node_zoom,
                scroll_to: scroll,
                host: crate::components::explorer::Host::Node,
            };
            let outcome =
                crate::components::explorer::show(ui, body, tree, &mut filter, view, &decorate);
            (outcome, filter)
        };
        let (outcome, filter) = outcome;
        // Read back where the list really ended up, which is what the next wheel is measured from — the
        // same round trip `keep_the_place_through_a_panels_zoom` makes for the panel.
        self.realm.live.scroll_to(node.id, outcome.scroll);
        self.act_on_a_folder_node(node, outcome, filter);
    }

    /// How far this folder node's rows should be scrolled, given the wheel this frame.
    ///
    /// Answers `None` on a frame nobody turned the wheel, which is what leaves the list where it was:
    /// `View::scroll_to` is applied when it is `Some` and ignored otherwise.
    ///
    /// Two rules, and each is a thing that would otherwise be wrong. **The delta is in screen points and
    /// the offset is in the node's own**, so it is divided by the camera's zoom — a canvas at 0.5 would
    /// otherwise scroll twice as far as the pointer moved. And **a wheel this takes is taken out of the
    /// frame**, which is what `egui::ScrollArea` itself does when it takes one: without it the canvas
    /// would pan or zoom at the same time as the node scrolled, which is one gesture doing two things.
    /// `has_the_pointer` is whether this is the node the pointer is over, worked out **once** before any
    /// node was drawn — see `show_the_realm_nodes`. Each node asking for itself gave the wheel to the
    /// backmost of a stack, and cleared the delta so the one on top got nothing.
    fn wheel_over_a_folder_node(
        &mut self,
        ui: &egui::Ui,
        node: &Node,
        has_the_pointer: bool,
    ) -> Option<f32> {
        let delta = self.wheel_over_a_node(ui, has_the_pointer)?;
        let was = self.realm.live.scroll_of(node.id);
        ui.ctx().input_mut(|input| input.smooth_scroll_delta.y = 0.0);
        Some((was - delta).max(0.0))
    }

    /// The wheel turned over the node under the pointer this frame, in the node's own points.
    ///
    /// **Read, not taken**: the caller clears the frame's delta once it knows the node really used it,
    /// which is what `egui::ScrollArea` itself does when it takes one. Without that the canvas would pan
    /// or zoom at the same time as the node scrolled, which is one gesture doing two things; with it
    /// taken unconditionally, a wheel over a node with nothing to scroll would do nothing at all.
    ///
    /// The delta arrives in screen points and a node's contents are in the node's own, so it is divided
    /// by the camera's zoom — a canvas at 0.5 would otherwise scroll twice as far as the pointer moved.
    ///
    /// `has_the_pointer` is whether this is the node the pointer is over, worked out **once** before any
    /// node was drawn — see [`Self::show_the_realm_nodes`]. Each node asking for itself gave the wheel to
    /// the backmost of a stack, and cleared the delta so the one on top got nothing.
    fn wheel_over_a_node(&self, ui: &egui::Ui, has_the_pointer: bool) -> Option<f32> {
        if !has_the_pointer {
            return None;
        }
        let delta = ui.input(|input| input.smooth_scroll_delta.y);
        if delta.abs() < 0.5 {
            return None;
        }
        Some(delta / self.realm.realm.camera.zoom.max(0.01))
    }

    /// What a folder node's rows asked for.
    fn act_on_a_folder_node(
        &mut self,
        node: &Node,
        outcome: crate::components::explorer::ExplorerOutcome,
        filter: String,
    ) {
        let changed = match &node.state {
            State::Folder(folder) => folder.filter != filter,
            _ => false,
        };
        if changed {
            self.realm.realm.change(node.id, |state| {
                if let State::Folder(folder) = state {
                    folder.filter = filter;
                }
            });
        }
        if let Some(path) = outcome.toggle {
            if let Some(tree) = self.realm.live.tree_mut(node.id) {
                tree.toggle(&path);
            }
            self.remember_a_folder_nodes_open_folders(node.id);
        }
        if let Some(path) = outcome.select.clone() {
            self.realm.live.select_in_tree(node.id, Some(path));
        }
        if outcome.focus {
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
        // **A click or a double click opens the file in a wired File Editor node, and nowhere else.**
        // `task-1905`: *"If I double click a file, it should open a file view node and connect it, if one
        // isn't already open, or open a new tab in the connected file view node."* A single click used to
        // open the file in the editing area, which brought a hidden editing area back beside the canvas;
        // `task-2294`: *"when I click or double click a file, it should only open the file in the
        // applicable realm node."*
        if let Some(path) = outcome.open_permanently.or(outcome.open) {
            let _ = self.open_from_a_folder_node(node.id, &path);
        }
        // **A row carried out of a Folder node may be meant for the canvas.** `task-1914`: *"I should be
        // able to drag a file onto the canvas to have it open into a new file editor node. Or if I drag to
        // existing file node, it should open the file in a new tab."*
        //
        // The pointer comes back in the node's own world points, because a node's contents are drawn into a
        // layer carrying the camera, and the drag is settled in screen points against every list and every
        // node in the window — so it is converted here, where the camera is to hand. That is the same
        // conversion `show_an_editor_nodes_tabs` makes for a tab picked up on a node.
        if outcome.moved.is_none() {
            if let Some((path, at, dropped)) = outcome.carrying {
                let camera = self.realm.realm.camera;
                let at = camera.to_screen(self.realm.body.min, at);
                self.file_drag = Drag::carrying(path, at, dropped);
            }
        }
    }

    /// Open a file a folder node was double clicked in, in a File Editor node wired to it.
    ///
    /// **One wired already and the file joins its tabs; none and one is made beside this node and wired.**
    /// Made *beside* means to the right of the folder node with a gap, so the wire is visible rather than
    /// crossing the node that drew it. `task-1905`.
    ///
    /// Answers the File Editor node the file went to, so `realm folder <node> open` can say which.
    pub(crate) fn open_from_a_folder_node(
        &mut self,
        from: NodeId,
        path: &std::path::Path,
    ) -> Result<NodeId, String> {
        let wired = self.realm.realm.reaches(from).into_iter().find(|other| {
            self.realm.realm.node(*other).is_some_and(|node| node.kind() == Kind::Editor)
        });
        let editor = match wired {
            Some(editor) => editor,
            None => {
                let Some(found) = self.realm.realm.node(from).cloned() else {
                    return Err(format!("There is no node {from}."));
                };
                let at = Pos2::new(found.rect().right() + 60.0, found.at.y);
                let made = self.add_a_realm_node(Kind::Editor, at);
                if let Err(problem) = self.realm.realm.connect(from, made, Pipe::Off) {
                    self.message = Some(problem);
                }
                made
            }
        };
        match self.open_in_a_realm_node(editor, path) {
            Ok(()) => Ok(editor),
            Err(problem) => {
                self.message = Some(problem.clone());
                Err(problem)
            }
        }
    }

    /// [`Self::open_from_a_folder_node`] by name, for a test.
    ///
    /// A double click on a row inside a node is what calls it, and a test cannot synthesise one: a node's
    /// contents are drawn into a transformed sublayer, so a press at the rectangle the accessibility tree
    /// reports lands where the widget in the layer's own coordinates is not.
    pub fn open_from_a_folder_node_for_a_test(&mut self, from: NodeId, path: &std::path::Path) {
        let _ = self.open_from_a_folder_node(from, path);
    }

    /// An Agent-Chat node: the whole chat pane, with a conversation of this node's own.
    ///
    /// `task-1914`: *"Agent Chat ... We want a node that is able to connect similar to our terminal with
    /// claude etc so the agent knows how to control/read/etc the nodes it's connected to. Should be the
    /// exact same as the agent chat pane (image uploads, etc)"*.
    ///
    /// **The exact same** is meant literally: `components::agent_chat::pane` is what the panel draws, and
    /// it is what is called here, so the composer, the picture button, the drop, the paste, the history,
    /// the provider list, the streaming and the tool blocks all arrive with no code of their own. What is
    /// different is which `AgentChat` it is handed — this node's, from `realm::live::Live` — and that is
    /// the whole of what makes two chats on one canvas two agents.
    fn show_a_chat_node(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        body: Rect,
        focused: bool,
        has_the_pointer: bool,
    ) {
        self.make_sure_a_node_has_a_chat(node);
        // **The wheel, because the pane cannot take it here.** A node's layer registers no `AreaState`,
        // so the transcript's own `ScrollArea` never sees the pointer — `task-2003`'s *"I cant scroll
        // agent chat in base of infinite space"*. The window reads it and the chat is told how far to
        // move, which is the same answer `show_a_folder_node` has had since `task-1905`.
        if let Some(wheel) = self.wheel_over_a_node(ui, has_the_pointer) {
            let at = ui
                .ctx()
                .pointer_latest_pos()
                .map(|at| self.realm.realm.camera.to_world(self.realm.body.min, at));
            let took = match (at, self.realm.live.chat_mut(node.id)) {
                (Some(at), Some(chat)) => chat.scroll_at(at, wheel),
                _ => false,
            };
            if took {
                ui.ctx().input_mut(|input| input.smooth_scroll_delta.y = 0.0);
            }
        }
        // The ground first, then the slot the decoration goes in, then the chat's widgets. egui hands a
        // layer's shapes to the tessellator in the order they arrive, so a ground painted after the slot
        // would cover the very thing the slot is for — which is the fault `task-1765` records for the
        // board and `show_plugin_tab` keeps a comment about.
        {
            let ground = crate::services::plugin_ui::Look::of(&self.settings, &self.renderer);
            ui.painter().rect_filled(body, 0, ground.ground(ground.palette.editor));
        }
        let slot = ui.painter().add(egui::Shape::Noop);
        let chrome = self.chrome_for_a_node();
        let zoom = node_zoom_of(node);
        let asked = {
            let highlighter = crate::app::PluginHighlighter { plugins: &self.plugins };
            // A chat node's size is the canvas's zoom and nothing else, as the chat pane's is its own
            // zoom: zooming a file does not resize it. `task-2096`.
            let look = crate::services::plugin_ui::Look::of(&self.settings, &self.renderer)
                .following_the_editor_font(false)
                .zoomed_by(zoom)
                .holding_the_keyboard(focused)
                .colouring_with(&highlighter)
                .drawing_into(&chrome);
            let mut chat_ui = ui
                .new_child(egui::UiBuilder::new().max_rect(body).id_salt(("realm-chat", node.id)));
            chat_ui.set_clip_rect(ui.clip_rect().intersect(body));
            match self.realm.live.chat_mut(node.id) {
                Some(chat) => crate::components::agent_chat::pane(chat, &mut chat_ui, &look),
                None => Vec::new(),
            }
        };
        self.paint_the_chrome(ui, slot, egui::Id::new(("realm-chat", node.id)), body, &chrome);
        for request in asked {
            self.act_on_a_node_chats_request(node.id, request, ui.ctx());
        }
    }

    /// An Agent-Tasks node: the board, on the canvas.
    ///
    /// **The window's one board rather than a second copy of it**, which is the opposite of what a chat
    /// node does and is written down on [`Kind::Tasks`]: the board is one SQLite file with one watchdog
    /// behind it, so two instances would be two connections to the same tickets, each refreshing without
    /// the other. `UiProvider::tab` is what is called, not `pane`, because a node is a whole area the way
    /// the editing area is — the board draws its lanes and its ticket side by side there where a column
    /// can only show one.
    ///
    /// **And the plugin's own switch still decides.** A board on a canvas while `Agent-Tasks` is switched
    /// off in Settings would be the switch not switching anything, which is the rule `Plugins::renders`
    /// keeps for a Mermaid diagram: the node says so instead.
    fn show_a_tasks_node(&mut self, ui: &mut egui::Ui, node: &Node, body: Rect, focused: bool) {
        {
            let ground = crate::services::plugin_ui::Look::of(&self.settings, &self.renderer);
            ui.painter().rect_filled(body, 0, ground.ground(ground.palette.editor));
        }
        if !self.plugin_ui.surfaces().plugins().iter().any(|one| one == AGENT_TASKS) {
            let painter = ui.painter_at(body);
            painter.text(
                body.center(),
                egui::Align2::CENTER_CENTER,
                "The Agent-Tasks plugin is switched off.",
                egui::FontId::proportional(12.0),
                crate::theme::color::text_faint(),
            );
            return;
        }
        if let Err(problem) = self.plugin_ui.opened(AGENT_TASKS, AGENT_TASKS) {
            let painter = ui.painter_at(body);
            let galley = painter.layout(
                format!("The board could not be opened.\n\n{problem}"),
                egui::FontId::proportional(12.0),
                crate::theme::color::text_dim(),
                body.width() - 24.0,
            );
            painter.galley(body.min + Vec2::splat(12.0), galley, crate::theme::color::text_dim());
            return;
        }
        let slot = ui.painter().add(egui::Shape::Noop);
        let chrome = self.chrome_for_a_node();
        let zoom = node_zoom_of(node);
        let asked = {
            let highlighter = crate::app::PluginHighlighter { plugins: &self.plugins };
            // The board's size is the canvas's zoom and the node's own, never the editor's font. `task-2200`.
            let look = crate::services::plugin_ui::Look::of(&self.settings, &self.renderer)
                .following_the_editor_font(false)
                .zoomed_by(zoom)
                .holding_the_keyboard(focused)
                .colouring_with(&highlighter)
                .drawing_into(&chrome);
            let mut board_ui = ui
                .new_child(egui::UiBuilder::new().max_rect(body).id_salt(("realm-tasks", node.id)));
            board_ui.set_clip_rect(ui.clip_rect().intersect(body));
            match self.plugin_ui.provider(AGENT_TASKS) {
                Some(provider) => provider.tab(&mut board_ui, &look),
                None => Vec::new(),
            }
        };
        self.paint_the_chrome(ui, slot, egui::Id::new(("realm-tasks", node.id)), body, &chrome);
        for request in asked {
            self.act_on_a_node_plugins_request(node.id, AGENT_TASKS, request, ui.ctx());
        }
    }

    /// Whether a node draws the decoration `egui` cannot, which is the person's own setting and nothing else.
    ///
    /// **Three questions decide it for a plugin's pane and one decides it here**, and the missing two are
    /// missing for a reason rather than by omission: `ui.chrome` is a key in a *manifest*, and no manifest
    /// contributed a node; `UiProvider::draws_chrome` is asked of a provider that has been opened, and a
    /// chat node's chat is its own rather than the registry's. What is left is `plugins.chrome`, which is
    /// the one of the three a person can see and change.
    fn chrome_for_a_node(&self) -> crate::services::vello_canvas::Chrome {
        match self.settings.plugin_chrome {
            true => crate::services::vello_canvas::Chrome::recording(),
            false => crate::services::vello_canvas::Chrome::off(),
        }
    }

    /// Build and open this node's chat, once, the first time it is drawn.
    ///
    /// The shape `make_sure_a_node_has_a_tree` already has, and lazy for the reason `PluginUi::opened` is:
    /// a canvas with four chat nodes on it that nobody has scrolled to costs four rows in `space.conf` and
    /// nothing else until each is looked at.
    fn make_sure_a_node_has_a_chat(&mut self, node: &Node) {
        if self.realm.live.chat(node.id).is_some() {
            return;
        }
        let State::Chat(state) = &node.state else { return };
        let wanted = state.conversation.clone();
        let context = self.plugin_ui.context_for(AGENT_CHAT);
        let mut chat = crate::services::agent_chat::AgentChat::new();
        if let Err(problem) = crate::services::plugin_ui::UiProvider::open(&mut chat, &context) {
            self.message = Some(problem);
            return;
        }
        // **A node that has been here before comes back on its own conversation; a new one starts one.**
        // `UiProvider::open` reopens the newest, which is right for the pane because there is one of it
        // and wrong for a canvas: every chat node would open on whatever the pane last looked at.
        match wanted.trim().is_empty() {
            true => chat.new_conversation(),
            false => {
                if chat.open_conversation(wanted.trim()).is_err() {
                    // The conversation was removed since this canvas was written. A fresh one is a better
                    // answer than an empty pane with a refusal in it, and the node records the new id on
                    // the next frame through `note_which_conversation_a_node_is_on`.
                    chat.new_conversation();
                }
            }
        }
        // **Written down at once rather than on the next reading pass.** `note_where_the_nodes_are_reading`
        // is what keeps it in step afterwards — a `New` pressed in the node, or another conversation opened
        // — but it only runs for a project the window remembers, and a chat that started a conversation of
        // its own the moment it opened would otherwise be a node with nothing recorded until something else
        // happened to it.
        let started = chat.conversation_id().to_owned();
        self.realm.live.put_a_chat(node.id, chat);
        if started != wanted {
            self.realm.realm.change(node.id, |state| {
                if let State::Chat(chat) = state {
                    chat.conversation = started;
                }
            });
        }
    }

    /// Take the Agent-Chat pane's tab at `index` out of the pane, to put on a chat node (`task-3233`).
    pub(crate) fn take_a_chat_tab(
        &mut self,
        index: usize,
    ) -> Result<crate::services::agent_chat::ChatTab, String> {
        let Some(provider) = self.plugin_ui.provider(AGENT_CHAT) else {
            return Err("The Agent-Chat pane is not open, so it has no tab to send.".to_owned());
        };
        let Some(chat) = provider
            .as_any_mut()
            .and_then(|any| any.downcast_mut::<crate::services::agent_chat::AgentChat>())
        else {
            return Err("The Agent-Chat pane is not open, so it has no tab to send.".to_owned());
        };
        chat.take_out_a_tab_for_a_node(index)
    }

    /// Put a tab taken out of the Agent-Chat pane on the chat node `node`: the node's chat is opened and the tab's
    /// conversation, and a turn that is running, take its place (`task-3233`). The node is titled with the tab's
    /// name when somebody gave it one.
    pub(crate) fn put_a_chat_tab_on_a_node(
        &mut self,
        node: NodeId,
        tab: crate::services::agent_chat::ChatTab,
    ) -> Result<(), String> {
        let name = tab.name.clone();
        let context = self.plugin_ui.context_for(AGENT_CHAT);
        let mut chat = crate::services::agent_chat::AgentChat::new();
        crate::services::plugin_ui::UiProvider::open(&mut chat, &context)?;
        chat.put_in_a_tab(tab);
        let conversation = chat.conversation_id().to_owned();
        self.realm.live.put_a_chat(node, chat);
        self.realm.realm.change(node, |state| {
            if let State::Chat(held) = state {
                held.conversation = conversation;
            }
        });
        if let Some(name) = name {
            self.realm.realm.title_node(node, &name);
        }
        Ok(())
    }

    /// Act on what one chat node's own chat asked for.
    ///
    /// **A copy of `act_on_a_plugin_request` in only the two places it has to be**: an answer goes back to
    /// *this node's* chat rather than to the registry's provider, and the keyboard is the canvas's rather
    /// than `Focus::Plugin`'s. Everything else is handed straight on, so a request added to the plugin
    /// contract is answered here the day it is answered there.
    fn act_on_a_node_chats_request(
        &mut self,
        node: NodeId,
        request: crate::services::plugin_ui::Request,
        ctx: &egui::Context,
    ) {
        use crate::services::plugin_ui::{Request, UiProvider};
        match request {
            Request::ClipboardPicture { id } => {
                let answer = crate::services::picture::from_the_clipboard();
                if let Some(chat) = self.realm.live.chat_mut(node) {
                    UiProvider::answered(chat, &id, answer);
                }
            }
            Request::RunCommand { id, command, arguments } => {
                let arguments = self.what_a_chat_node_is_asking_about(node, &command, arguments);
                let asked = unluminous_cli::protocol::Request::new("", &command, arguments);
                let caller = crate::app::cli::ToolCaller::Node(node);
                self.run_cli_for_a_plugin(caller, id, asked, ctx);
            }
            Request::TakeTheKeyboard(taking) => {
                match taking {
                    true => {
                        self.realm.realm.choose(Some(node));
                        self.take_the_keyboard_for_the_realm();
                    }
                    false => self.focus = Focus::Editor,
                }
                if let Some(chat) = self.realm.live.chat_mut(node) {
                    UiProvider::keyboard(chat, taking);
                }
            }
            // A chat node has no pane and no tab of its own, so the two requests that put one on the
            // screen are about nothing here. It is already on the canvas.
            Request::ShowTab | Request::ShowPane(_) => {}
            other => self.act_on_a_plugin_request(AGENT_CHAT, other, ctx),
        }
    }

    /// The same for a node drawing a plugin's own provider, which today is the Agent-Tasks board.
    fn act_on_a_node_plugins_request(
        &mut self,
        node: NodeId,
        plugin: &str,
        request: crate::services::plugin_ui::Request,
        ctx: &egui::Context,
    ) {
        use crate::services::plugin_ui::{Request, UiProvider};
        match request {
            // The keyboard goes to the canvas rather than to `Focus::Plugin`, because what is holding it
            // is a node: a board that took `Focus::Plugin` would leave the node drawn unchosen while it
            // was the thing being typed into.
            Request::TakeTheKeyboard(taking) => {
                match taking {
                    true => {
                        self.realm.realm.choose(Some(node));
                        self.take_the_keyboard_for_the_realm();
                    }
                    false => self.focus = Focus::Editor,
                }
                if let Some(provider) = self.plugin_ui.provider(plugin) {
                    UiProvider::keyboard(provider, taking);
                }
            }
            other => self.act_on_a_plugin_request(plugin, other, ctx),
        }
    }

    /// What a chat node's tool call is allowed to be about, filled in before it is run.
    ///
    /// **This is what makes a chat node an agent *in* a node rather than an agent beside one.** A terminal
    /// node carries `UNLUMINOUS_REALM_NODE` in its environment and the client sends it, so `realm here`
    /// answers about that node and every `realm` command it sends carries `--from`. A chat node has no
    /// client and no environment, so the window fills the same two in: `realm here` is asked as this node,
    /// and every other `realm` command that names a `from` is asked from this node.
    ///
    /// **Only where the command really names the key**, read from the catalogue rather than from a list
    /// here — `task-1804`'s rule is that a key a command does not name is a usage refusal, so filling one
    /// in blindly would turn `realm list` into an error. And only when the model did not say: an agent
    /// that names a `from` of its own is answered about the node it named, and refused if it may not
    /// reach it, exactly as one typing at a terminal is.
    pub fn what_a_chat_node_is_asking_about(
        &self,
        node: NodeId,
        command: &str,
        mut arguments: serde_json::Map<String, serde_json::Value>,
    ) -> serde_json::Map<String, serde_json::Value> {
        let Some(found) = unluminous_cli::catalogue::find(command) else {
            return arguments;
        };
        // `realm here` is the one command that asks *which node is calling*; every other one asks what the
        // caller may reach. Two keys, one meaning, and the catalogue says which of them this command has.
        let key = match found.wire().as_str() {
            "realm.here" => "node",
            _ => "from",
        };
        if !unluminous_cli::catalogue::value_names(found).contains(&key) {
            return arguments;
        }
        if arguments.contains_key(key) {
            return arguments;
        }
        arguments.insert(key.to_owned(), serde_json::Value::from(node));
        arguments
    }

    /// An editor node: the editing area's own four hundred lines, on the tab that lives in this node.
    fn show_an_editor_node(&mut self, ui: &mut egui::Ui, node: &Node, body: Rect, focused: bool) {
        // **A strip of tabs across the top, which is what `show_pane` draws for a pane.** `task-1905` asks
        // for a node *"just like our editing area, where I can see and edit files in multiple tabs"*, and
        // `components::file_tabs::show` is the same component — so dragging a tab along it, the close cross,
        // the middle click and the unsaved dot all arrive with no code here.
        let indices = self.files.tabs_in_node(node.id);
        let body = match indices.len() > 1 {
            true => {
                let strip = Rect::from_min_size(
                    body.min,
                    Vec2::new(body.width(), crate::components::file_tabs::HEIGHT),
                );
                self.show_an_editor_nodes_tabs(ui, node, strip, &indices, focused);
                Rect::from_min_max(Pos2::new(body.left(), strip.bottom()), body.max)
            }
            // **One tab draws no strip**, because a strip naming the one file a node's own header already
            // names is a row of furniture saying nothing. It appears with the second tab.
            //
            // It is still recorded as somewhere a tab or a file can be dropped, with a strip that was never
            // drawn: without that, a node showing one file — which is every node the moment it is made —
            // could not be dropped on at all, and `task-1914` asks for exactly that. `Strip::default` is
            // `Rect::NOTHING`, and `settle_the_tab_drag` lights the node instead of drawing an insertion
            // mark in a strip that is nowhere.
            false => {
                self.note_where_an_editor_node_is(
                    node,
                    crate::components::file_tabs::Strip::default(),
                );
                body
            }
        };
        if body.height() < 2.0 {
            return;
        }
        let Some(index) = self.files.tab_in_node(node.id) else {
            let painter = ui.painter_at(body);
            painter.text(
                body.center(),
                egui::Align2::CENTER_CENTER,
                "Give this node a file to edit.",
                egui::FontId::proportional(12.0),
                crate::theme::color::text_faint(),
            );
            return;
        };
        // **The focus is borrowed**, exactly as the pane loop borrows it: `files.active()` answers
        // with this node's file for as long as it is being drawn, so nothing in `show_editor` had to
        // learn what a node is.
        let was = self.files.focus();
        self.files.show(index);
        self.files.focus_node(node.id);
        // **And its own font size, the same way.** The editor's font is one setting for the whole window —
        // `set_the_font_everywhere` exists because of it — so a node that walked that number would resize
        // every other tab. What it walks instead is `Editor::font_size`, applied to this tab's document
        // for the frame it is drawn in and put back by the layout being marked stale when it changes.
        // `task-1905`.
        let wanted = realm_view::editor_font_size_of(node, self.settings.font_size);
        // **Applied once per change rather than every frame**, because `set_base_style` walks every byte of
        // the document and bumps its text revision — which would re-colour and re-lay out the file sixty
        // times a second.
        //
        // **And remembered on the tab, not on the node**, which is the fault the Codex Sol review of
        // `task-1905` found: keyed on the node, the second tab shown in one was never restyled because the
        // node's cache already held the wanted size, and a tab dragged back into a pane kept the node's size.
        // A document carries the base style, so the document remembers what it was given. `OpenFile::sized_at`
        // is `None` for a tab nothing has resized, which is every tab in a pane — and putting a node back to
        // the window's own size therefore restyles rather than skipping.
        let already = self.files.at(index).sized_at;
        let asked = match (wanted - self.settings.font_size).abs() > 0.01 {
            true => Some(wanted),
            // Back to the window's own size, which is a change like any other when the tab was resized.
            false => None,
        };
        if already != asked {
            let change = unluminous_core::StyleChange {
                size: Some(wanted),
                ..self.settings.as_style_change()
            };
            self.files.at_mut(index).document.set_base_style(change);
            self.files.at_mut(index).cached.mark_stale();
            self.files.at_mut(index).sized_at = asked;
        }
        // **A document with a preview is drawn the way a tab in a pane is** (`task-2270`), in whichever of its
        // three views the header's buttons chose, which is what a note node already does. Any other tab is the
        // source, as it always was.
        let took = match self.how_an_editor_node_shows_its_tab(node) {
            Some(_) => {
                let divider = format!("file editor {}", self.name_of_a_node(node));
                self.show_a_document_in(ui, body, focused, &divider)
            }
            None => self.show_editor(ui, body, focused),
        };
        if took {
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
        if !focused {
            self.files.restore_focus(was);
        }
    }

    /// How the tab a File Editor node is showing is viewed, and its kind of preview, when it is a document
    /// whose kind has one: a Markdown or a Mermaid file. `None` for any other node or tab.
    pub(crate) fn how_an_editor_node_shows_its_tab(
        &self,
        node: &Node,
    ) -> Option<(crate::services::realm::NoteView, crate::services::file_kind::PreviewKind)> {
        if node.kind() != Kind::Editor {
            return None;
        }
        let file = self.files.at(self.files.tab_in_node(node.id)?);
        let path = file.path()?;
        let previews = file.is_a_document()
            && file.notebook.is_none()
            && crate::services::file_kind::preview_applies(Some(path));
        previews.then(|| {
            (
                crate::components::realm::note_view_of(file.view_mode),
                crate::services::file_kind::preview_kind(Some(path)),
            )
        })
    }

    /// Take down where one File Editor node is on the screen, and where its tabs are inside it.
    ///
    /// Read by `settle_the_tab_drag` and `settle_the_file_drag` once every panel and every node has been
    /// drawn, which is the earliest moment anything knows where all of them are. The rectangle is the whole
    /// node cut to the canvas, so a node half off the pane takes a drop only over the half that is showing.
    fn note_where_an_editor_node_is(
        &mut self,
        node: &Node,
        strip: crate::components::file_tabs::Strip,
    ) {
        let camera = self.realm.realm.camera;
        let on_screen = camera.rect_to_screen(self.realm.body.min, node.rect());
        self.node_tab_strips.push((node.id, on_screen.intersect(self.realm.body), strip));
    }

    /// The strip of tabs across the top of a File Editor node.
    ///
    /// What it reports is turned back into an index into the open files here, which is `show_pane`'s own
    /// arrangement: the strip counts within itself and knows nothing about `OpenFiles`.
    fn show_an_editor_nodes_tabs(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        strip: Rect,
        indices: &[usize],
        focused: bool,
    ) {
        let icons: Vec<Option<egui::TextureHandle>> = indices
            .iter()
            .map(|index| self.files.at(*index).path().map(std::path::Path::to_path_buf))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|path| self.plugin_icon(ui.ctx(), path.as_deref()))
            .collect();
        let tabs: Vec<crate::components::file_tabs::TabView> = indices
            .iter()
            .zip(icons)
            .map(|(index, icon)| {
                let file = self.files.at(*index);
                crate::components::file_tabs::TabView {
                    name: file.name(),
                    // Only a tab holding a document can have unsaved changes: a browser, picture or plugin tab
                    // holds an empty document nobody can save, and a dot on it read as a page with unsaved work
                    // (`task-2255`).
                    modified: file.is_a_document() && file.document.is_modified(),
                    transient: file.transient,
                    marker: file
                        .path()
                        .map(crate::theme::file_marker)
                        .unwrap_or(crate::theme::color::file_text()),
                    icon,
                }
            })
            .collect();
        let active = self
            .files
            .tab_in_node(node.id)
            .and_then(|showing| indices.iter().position(|index| *index == showing))
            .unwrap_or(0);
        let opacity = self.settings.window_opacity();
        let outcome = {
            let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip));
            // The pane number a strip is given is only an id salt and a drag's origin, and a node is not a
            // pane — so it is given the node's id, which is unique across both by construction.
            crate::components::file_tabs::show(
                &mut strip_ui,
                strip,
                &tabs,
                active,
                node.id as usize,
                focused,
                opacity,
            )
        };
        // **Where this strip drew itself, and where the node is**, for the drag to be settled against once
        // everything has been drawn — which is `settle_the_tab_drag`'s own reason and is what lets a tab be
        // dragged out of a node into a pane, or the other way. `task-1905`.
        self.note_where_an_editor_node_is(node, outcome.strip.clone());
        let camera = self.realm.realm.camera;
        let at = |within: usize| indices.get(within).copied();
        if let Some((within, pointer)) = outcome.dragging {
            if let Some(file) = at(within) {
                // The pointer comes back in the node's own world points, and the drag is settled in screen
                // points against every strip in the window — so it is converted here, where the camera is
                // to hand.
                let at = camera.to_screen(self.realm.body.min, pointer);
                self.tab_drag = Drag::carrying(file, at, outcome.dropped);
            }
        }
        if let Some(index) = outcome.show.and_then(at).or_else(|| outcome.keep.and_then(at)) {
            self.files.show(index);
            self.files.focus_node(node.id);
            self.realm.realm.choose(Some(node.id));
            self.take_the_keyboard_for_the_realm();
        }
        if let Some(index) = outcome.keep.and_then(at) {
            self.files.make_permanent(index);
        }
        if let Some(index) = outcome.close.and_then(at) {
            // Closing a tab writes it if it was edited, which is `close_tab`'s own promise. A node whose
            // last tab is closed draws "Give this node a file to edit", which is what it drew before one
            // was opened.
            self.close_tab(index);
        }
        if let Some((within, where_)) = outcome.menu {
            if let Some(index) = at(within) {
                self.files.show(index);
                self.files.focus_node(node.id);
                self.realm.realm.choose(Some(node.id));
                self.take_the_keyboard_for_the_realm();
            }
            self.tab_menu = Some((where_, node.id as usize));
        }
    }

    // ------------------------------------------------------------------------------- state

    /// What a node's header says when nobody has renamed it.
    pub fn name_of_a_node(&self, node: &Node) -> String {
        match &node.state {
            // **A node with a command is called after its command.** The session's own name is the
            // program the operating system started, and since a batch file is started through
            // `cmd.exe` a node running `codex` was called `cmd.exe` on a live window. The command is
            // also what a person typed, and it does not change under them while the program sets and
            // resets a title of its own, which `claude` does on every prompt.
            State::Terminal(terminal) => match terminal.command.trim() {
                "" => match self.realm.live.terminal(node.id) {
                    Some(session) => session.name().to_owned(),
                    None => "Terminal".to_owned(),
                },
                command => crate::services::realm::launch::words(command)
                    .first()
                    .map(|program| {
                        std::path::Path::new(program)
                            .file_stem()
                            .map(|stem| stem.to_string_lossy().to_string())
                            .unwrap_or_else(|| program.clone())
                    })
                    .unwrap_or_else(|| "Terminal".to_owned()),
            },
            State::Browser(browser) => match browser.url.is_empty() {
                true => "Web Browser".to_owned(),
                false => browser.url.clone(),
            },
            State::Folder(folder) => folder
                .root
                .as_ref()
                .and_then(|root| root.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "Folder View".to_owned()),
            State::Editor(_) => self
                .files
                .tab_in_node(node.id)
                .map(|index| self.files.at(index).name())
                .unwrap_or_else(|| "File Editor".to_owned()),
            // **The conversation's own name**, which is what the chat pane's header says: an agent on a
            // canvas is told apart from the one beside it by what it is talking about, not by its kind.
            State::Chat(_) => self
                .realm
                .live
                .chat(node.id)
                .map(|chat| chat.display_name())
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| "Agent Chat".to_owned()),
            State::Tasks(_) => "Agent Tasks".to_owned(),
            // **A picture, a sound, a video and a note are called after their file**, which is what a header
            // shows for a file and what `task-2202` asks of a note: *"the file name in the header"*.
            State::Image(_) | State::Audio(_) | State::Video(_) | State::Note(_) => node
                .state
                .file()
                .and_then(|file| file.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| node.kind().label().to_owned()),
            // **A shape is called after its words**, the first line of them, or its outline's name.
            State::Shape(held) => shape_view::name_of(held),
            State::Unknown(unknown) => unknown.kind.clone(),
        }
    }

    /// The keyboard goes to the canvas, and leaves wherever it was.
    pub(crate) fn take_the_keyboard_for_the_realm(&mut self) {
        self.focus = Focus::Realm;
        // An editor node's tab is the one `active()` answers with while the canvas has the keys, so
        // the focus follows the chosen node here rather than at each of the places that choose one.
        if let Some(node) = self.realm.chosen() {
            if let Some(index) = self.files.tab_in_node(node) {
                self.files.show(index);
                self.files.focus_node(node);
            }
        }
    }

    /// The icons and the git colours for one folder node's rows.
    ///
    /// **Built before the node is drawn**, because [`UnluminousApp::plugin_icon`] takes `&mut self` — it
    /// caches the texture it decodes in `services::icons` — and the node loop is holding `self` for the
    /// whole of the frame.
    ///
    /// **A map rather than a question per row**, which is the panel's own reason: it used to search a list
    /// as each row was drawn, comparing paths, so a project with four hundred rows open did a hundred and
    /// sixty thousand path comparisons every frame.
    ///
    /// **Only the rows that are showing.** `FileTree::rows` is what the explorer draws, so a folder nobody
    /// has opened out costs nothing.
    ///
    /// **And git is asked about the window's own repository**, which answers nothing for a path outside it.
    /// A folder node can be rooted anywhere — `task-1905` gave it `Choose Folder...` — and a second
    /// repository per node would be a second working tree for `unluminous-git` to run the machine's real
    /// git on. A node pointed at somebody else's checkout is a node showing files git here knows nothing
    /// about, which is the honest answer rather than a wrong one.
    fn decorations_for_a_folder_node(
        &mut self,
        ctx: &egui::Context,
        node: NodeId,
    ) -> std::collections::HashMap<std::path::PathBuf, crate::components::explorer::Decoration>
    {
        let Some(tree) = self.realm.live.tree(node) else {
            return std::collections::HashMap::new();
        };
        let rows: Vec<std::path::PathBuf> =
            tree.rows().iter().map(|row| row.entry.path.clone()).collect();
        rows.into_iter()
            .map(|path| {
                let icon = self.plugin_icon(ctx, Some(&path));
                let tint = self
                    .git
                    .as_ref()
                    .and_then(|git| git.state_of(&path))
                    .map(crate::app::git_colour);
                (path, crate::components::explorer::Decoration { tint, icon })
            })
            .collect()
    }

    /// [`Self::decorations_for_a_folder_node`] by name, for a test.
    ///
    /// A `TextureHandle` cannot be read back out of a picture, so what a test asserts on is the map the
    /// component is handed.
    pub fn decorations_for_a_folder_node_for_a_test(
        &mut self,
        node: NodeId,
    ) -> std::collections::HashMap<std::path::PathBuf, crate::components::explorer::Decoration>
    {
        let ctx = self.context.clone().expect("a window has a context");
        self.decorations_for_a_folder_node(&ctx, node)
    }

    /// Give a folder node a tree of its own, the first time it is drawn.
    pub(crate) fn make_sure_a_node_has_a_tree(&mut self, node: &Node) {
        if self.realm.live.has_a_tree(node.id) {
            return;
        }
        let State::Folder(folder) = &node.state else { return };
        let root = folder.root.clone().unwrap_or_else(|| self.tree.root().to_path_buf());
        let mut tree = crate::services::file_tree::FileTree::new(root);
        tree.set_exclude(&self.settings.exclude);
        for open in &folder.expanded {
            tree.expand(open);
        }
        self.realm.live.put_a_tree(node.id, tree);
    }

    /// Write down which files a File Editor node holds and which was showing, so they come back.
    ///
    /// **Derived rather than reported**, which is `follow_the_open_file`'s rule: a list of the places that
    /// have to remember to write this down — opening a file, closing a tab, dragging one in, dragging one out
    /// — is a list whose next entry is the one that forgets. `task-1906`.
    pub(crate) fn remember_a_nodes_tabs(&mut self, node: NodeId) {
        let open_here: Vec<std::path::PathBuf> = self
            .files
            .tabs_in_node(node)
            .into_iter()
            .filter_map(|index| self.files.at(index).path().map(std::path::Path::to_path_buf))
            .collect();
        // **A file this node was left holding that another node has open is kept in the record.** One file is
        // open once — `OpenFiles::open`'s rule — so two nodes naming the same path cannot both hold it, and
        // whichever view is showing gets it. Forgetting it on the node that lost it would mean coming back to
        // a node with fewer tabs than it was left with, every time a view was switched. `task-1906`.
        let was = match self.realm.realm.node(node).map(|found| &found.state) {
            Some(State::Editor(editor)) => editor.paths.clone(),
            _ => Vec::new(),
        };
        let mut paths = open_here.clone();
        for path in was {
            if paths.contains(&path) {
                continue;
            }
            // Only a file another **node** has; one that has simply been closed is gone on purpose.
            let held_elsewhere = self
                .files
                .index_of(&path)
                .and_then(|index| self.files.at(index).home.node())
                .is_some_and(|held| held != node);
            if held_elsewhere {
                paths.push(path);
            }
        }
        let showing = self
            .files
            .tab_in_node(node)
            .and_then(|index| self.files.at(index).path().map(std::path::Path::to_path_buf))
            .and_then(|path| paths.iter().position(|other| *other == path))
            .unwrap_or(0);
        // Compared before `change`, for the reason `note_where_the_nodes_are_reading` records: `change`
        // marks the canvas dirty whatever the closure did.
        let changed = match self.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Editor(editor)) => editor.paths != paths || editor.showing != showing,
            _ => false,
        };
        if !changed {
            return;
        }
        self.realm.realm.change(node, |state| {
            if let State::Editor(editor) = state {
                editor.paths = paths;
                editor.showing = showing;
            }
        });
    }

    /// Write down which folders a folder node has open, so they come back.
    pub(crate) fn remember_a_folder_nodes_open_folders(&mut self, node: NodeId) {
        let Some(open) = self.realm.live.tree(node).map(|tree| tree.expanded_folders()) else {
            return;
        };
        self.realm.realm.change(node, |state| {
            if let State::Folder(folder) = state {
                folder.expanded = open;
            }
        });
    }

    /// Start everything behind the view that is showing that is not running.
    ///
    /// One call rather than three at each of the places a view changes. `catch_the_realm_up` asks it
    /// whenever the current view is not the one it last brought to life, so a view chosen from the
    /// strip, from the command line, by duplicating one or by deleting the one that was showing all
    /// arrive here without any of them having to remember.
    pub fn bring_the_current_view_to_life(&mut self) {
        // **What the canvas said before it was brought to life**, so restoring it can be told from changing
        // it. Bringing a view to life opens each of a node's tabs in turn, and every one of those calls
        // `remember_a_nodes_tabs`, which compares the tabs open *so far* against the whole saved list: the
        // first path makes that comparison say the list changed, `Realm::change` marks the canvas dirty
        // whatever the closure did, and the later calls put the list back without clearing the mark. So a
        // window that opened a project and touched nothing rewrote `space.conf` with byte-identical content,
        // which is the rule `Realm::is_dirty` exists to keep. A comparison here is the cheapest place to
        // answer it, because it is the one place that knows the whole of the restore is over.
        let before = match self.realm.realm.is_dirty() {
            true => None,
            false => Some(self.realm.realm.clone()),
        };
        // **The saved choice wins over whichever node the restore happened to touch last.** Opening a
        // File Editor node's tabs chooses that node, because opening a file into a node is using it —
        // so a canvas with two of them came back with the keyboard in the second one whatever it was
        // left in, and one with none came back with the keyboard nowhere at all. `task-1914` reported
        // the second half of that: *"In base of infinite space, i cant type in a terminal."*
        //
        // A canvas that had **no** choice written down keeps what the restore chose, which is what
        // gives a file written by a version before `View::chosen` somewhere for the first key to go.
        let chosen = self.realm.realm.chosen();
        // Each its own phase of the frame trace, so a slow realm says which kind of node it was. `task-2255`.
        crate::services::frame_trace::phase("realm-before");
        self.start_the_canvass_terminals();
        crate::services::frame_trace::phase("realm-terminals");
        self.open_the_canvass_browsers();
        crate::services::frame_trace::phase("realm-browsers");
        self.open_the_canvass_editors();
        crate::services::frame_trace::phase("realm-editors");
        self.scroll_the_canvass_folders();
        if chosen.is_some() {
            self.realm.realm.choose(chosen);
        }
        // A restore that really changed the canvas — a node whose file has gone, a terminal given a fresh
        // conversation id — is still dirty and is still written, which is what those cases need.
        if let Some(before) = before {
            if before.holds_the_same_as(&self.realm.realm) {
                self.realm.realm.written();
            }
        }
        self.realm.brought_to_life = Some(self.realm.realm.path.clone());
    }

    /// Put every folder node's saved scroll back where it was.
    ///
    /// **The fourth of the four, and it was missing.** The other three each turn something written down into
    /// something running; a folder node's rows are already drawn from its own state, so its scroll looked as
    /// though it needed nothing — and `Folder::scroll` was written to `space.conf` and read back out of it
    /// while nothing ever put the number anywhere the drawing reads. Where the rows are scrolled to lives in
    /// `Live::scrolls` rather than on the node, because a node registers no `AreaState` and so can never take
    /// the wheel itself; the window reads the wheel and answers with `View::scroll_to`, which is the same
    /// pair the panel's own zoom drives.
    ///
    /// It is worse than a scroll that came back at the top, which is what made it worth finding: the first
    /// idle frame after a restart compared the saved 120 against the live 0, decided the rows had moved, and
    /// wrote the zero over the file. So one restart lost the number and every later one had nothing to lose.
    pub(crate) fn scroll_the_canvass_folders(&mut self) {
        let scrolls: Vec<(NodeId, f32)> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter_map(|node| match &node.state {
                State::Folder(folder) if folder.scroll > 0.5 => Some((node.id, folder.scroll)),
                _ => None,
            })
            .collect();
        for (node, scroll) in scrolls {
            self.realm.live.scroll_to(node, scroll);
        }
    }

    /// Start a session behind every terminal node on the view that is showing that has none.
    ///
    /// **What a project comes back with.** `services::project_state` says of the terminal tile that
    /// what a program was doing cannot be brought back and what is restored is the same shells in the
    /// same folder; this is that promise for the canvas, and it is what makes a restored terminal node
    /// a terminal rather than a picture of one. It is also what a **copied** view needs: a node on a
    /// copy is a second node, so it gets a second shell.
    ///
    /// A node whose program has **ended** is left alone. Starting it again would make `exit` mean
    /// "start another shell", and `Restart` on the node's own menu is what asks for that.
    pub(crate) fn start_the_canvass_terminals(&mut self) {
        let waiting: Vec<NodeId> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter(|node| node.kind() == Kind::Terminal)
            .map(|node| node.id)
            .filter(|node| !self.realm.live.has_a_terminal(*node))
            .collect();
        for node in waiting {
            // **A node that already has a conversation is resumed onto it.** `task-1906`: *"terminal session
            // should still have claude-code open with same session."* `Resume session` on the node's own menu
            // is what asks for this by hand; a restored node asks for it by itself, because coming back is
            // exactly the case it was written for. A node with no session recorded starts fresh, which is
            // every shell and every agent that cannot take an id.
            let resume = self
                .realm
                .realm
                .node(node)
                .and_then(|found| match &found.state {
                    State::Terminal(terminal) => Some(!terminal.session.trim().is_empty()),
                    _ => None,
                })
                .unwrap_or(false);
            if let Err(problem) = self.start_a_realm_terminal(node, resume) {
                self.message = Some(problem);
            }
        }
    }

    /// Open the file every editor node on the view that is showing was left on.
    ///
    /// The third of the three, and the same promise: what comes back is the file and where in it the
    /// caret was, which is what `open-files.txt` already restores for a pane. A node whose file has
    /// since been deleted is left empty rather than refusing, which is the rule the whole of
    /// `project_state` keeps.
    pub(crate) fn open_the_canvass_editors(&mut self) {
        self.open_the_canvass_notes();
        // **Every tab, and then the one that was showing.** `task-1906`: a node holds a strip of tabs since
        // `task-1905`, and opening one path brought one of them back. The caret and the scroll follow the file
        // that was showing, which is the one thing a node deliberately keeps less of than a pane — see §7 of
        // the design.
        let waiting: Vec<(NodeId, Vec<std::path::PathBuf>, usize, usize, f32)> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter_map(|node| match &node.state {
                State::Editor(editor) if !editor.paths.is_empty() => Some((
                    node.id,
                    editor.paths.clone(),
                    editor.showing,
                    editor.caret,
                    editor.scroll,
                )),
                _ => None,
            })
            .filter(|(node, ..)| self.files.tabs_in_node(*node).is_empty())
            .collect();
        for (node, paths, showing, caret, scroll) in waiting {
            for path in &paths {
                // **A file already living on another node is left where it is.** `OpenFiles::open`'s rule is
                // that a file already open is *shown* rather than opened twice — two `Document`s over one path
                // would be two windows on one file — so `open_in_a_realm_node` **moves** the tab. Bringing a
                // view to life therefore stole a file from a node on the view being left, and the tab
                // vanished from the canvas somebody came back to. Measured on the installed build: three
                // paths on one node became two after switching views and back. `task-1906`.
                //
                // The path stays written down on both nodes, which is right: it is what each was left
                // holding, and whichever view is showing opens the ones it can. Nothing is lost, and no node
                // takes a file out of another.
                if let Some(open) = self.files.index_of(path) {
                    if self.files.at(open).home.node().is_some_and(|held| held != node) {
                        continue;
                    }
                }
                let _ = self.open_in_a_realm_node(node, path);
            }
            // The one that was showing, and where in it the reader was.
            let wanted = paths.get(showing.min(paths.len().saturating_sub(1))).cloned();
            if let Some(wanted) = wanted {
                // Among this node's own tabs, because the file may be open in the editing area as well and
                // `index_of` answers that view (`task-2320`).
                let on_the_node = self
                    .files
                    .tabs_in_node(node)
                    .into_iter()
                    .find(|index| self.files.at(*index).path() == Some(wanted.as_path()));
                if let Some(index) = on_the_node {
                    self.files.show(index);
                    let end = self.files.at(index).document.text().len_bytes();
                    self.files.at_mut(index).document.apply(unluminous_core::Command::PlaceCaret {
                        offset: caret.min(end),
                        extend: false,
                    });
                    self.files.at_mut(index).scroll = scroll.max(0.0);
                }
            }
            // **Written down again once the right tab is showing.** Opening the tabs one at a time shows each
            // as it arrives, and every `open_in_a_realm_node` calls `remember_a_nodes_tabs` — so by the end of
            // the loop above the node has recorded the **last** path as the one showing rather than the one it
            // was left on. The line above then shows the right one, and nothing told the record. It corrected
            // itself on the next idle frame, so the tab a person saw was right; what was wrong was that a
            // window which opened a project and touched nothing had a canvas needing to be written, which is
            // the rule `Realm::is_dirty` exists to keep.
            self.remember_a_nodes_tabs(node);
        }
    }

    /// Point every browser node on the view that is showing at the address it was left on.
    ///
    /// The same promise as the terminals, for a page: what comes back is the address, not the session
    /// behind it. A node with no address is left empty, which is what it looks like before anybody has
    /// given it one.
    pub(crate) fn open_the_canvass_browsers(&mut self) {
        let waiting: Vec<(NodeId, String)> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter_map(|node| match &node.state {
                State::Browser(browser) if !browser.url.trim().is_empty() => {
                    Some((node.id, browser.url.clone()))
                }
                _ => None,
            })
            .filter(|(node, _)| self.realm.live.browser(*node).is_none())
            .collect();
        for (node, url) in waiting {
            // **And where the page had been, so `Back` works after a restart.** `task-2203`. The sidecar
            // holds the list; the tab is opened on the address the node was on and the list is put round it.
            let (history, position) = match self.realm.realm.node(node).map(|found| &found.state) {
                Some(State::Browser(browser)) => (browser.history.clone(), browser.position),
                _ => (Vec::new(), 0),
            };
            if self.open_a_realm_browser(node, &url).is_ok() && !history.is_empty() {
                if let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) {
                    self.change_browser_tab(tab, |tab| tab.restore_history(&history, position));
                }
            }
        }
    }

    /// Start this node by printing the screen it was left showing, and then becoming the shell.
    ///
    /// **What the node was left showing, printed by its own console rather than drawn onto it.** `task-1912`
    /// measured why that is the only thing that works: on Windows the console host clears the screen the first
    /// time the program writes and thereafter repaints the cells it believes it owns, so a screen put into the
    /// terminal from outside is erased — and put back later it is overwritten by the next keystroke and left
    /// visibly corrupt. §2 of the design has the table. So the shell is started *underneath*
    /// `unluminous-cli --replay-screen`, which prints the bytes and then becomes it, and what comes back is
    /// ordinary output of the node's own console: the console host holds it, its repaints keep it, a resize
    /// reflows it, and the rows that scroll off reach the scrollback as any command's output does.
    ///
    /// **Nothing happens for every start but one**, which is the ordinary case: a screen is written down only
    /// when a window closes, and whoever prints it takes the file away, so the one moment a node has one is
    /// the first time it starts in a new window. `Restart` on a node later in the session finds nothing and
    /// gets the shell it asked for, which is what it means. A node starting with nothing to restore takes away
    /// anything lying there, which is `task-1908`'s rule kept where the reading now happens.
    ///
    /// A project Unluminous is not remembering — a test's window — restores nothing, which is the rule the
    /// whole of `project_state` keeps.
    pub(crate) fn print_a_remembered_screen_first(
        &self,
        screen: crate::services::realm::store::Screen,
        settings: &mut unluminous_terminal::session::SessionSettings,
    ) {
        if !self.remembers_this_project() {
            return;
        }
        let root = self.tree.root();
        let Some(file) = crate::services::realm::store::a_screen_to_print(root, screen) else {
            return;
        };
        // **`unluminous-cli`, which is installed beside this program and is a console program.** Both halves
        // matter: it is certainly there, and on Windows only a console subsystem program is given standard
        // handles inside a pseudoconsole — `restore::Restore::shim` has the measurement. A shim that is not
        // there leaves the shell to start plainly, because a terminal that will not open is worse than a
        // terminal that opens with nothing restored.
        let shim = std::path::PathBuf::from(crate::services::agent_tasks::beside_this_program(
            "unluminous-cli",
        ));
        let restore = unluminous_cli::restore::Restore { file, shim };
        if !unluminous_cli::restore::is_worth_trying(&restore) {
            crate::services::realm::store::forget_a_screen(root, screen);
            return;
        }
        // The shell the node would have started, kept as the tab's name: what is spawned is the program that
        // prints the screen, and a tab named after that would be a tab named `unluminous-cli`.
        let shell =
            settings.shell.clone().unwrap_or_else(unluminous_terminal::session::default_shell);
        settings.name = Some(shell.clone());
        let (program, args) =
            unluminous_cli::restore::command_line(&restore, &shell, &settings.args);
        settings.shell = Some(program.display().to_string());
        settings.args = args;
    }

    /// Make a terminal node's session, or start it again.
    pub(crate) fn start_a_realm_terminal(
        &mut self,
        node: NodeId,
        resume: bool,
    ) -> Result<(), String> {
        let Some(found) = self.realm.realm.node(node).cloned() else {
            return Err(format!("There is no node {node}."));
        };
        // The id this run will use, chosen before the command line is built and written down after it
        // starts — so a node comes back on the conversation it was on rather than on a new one.
        let session_wanted = crate::services::agent_tasks::new_session_id();
        // What the command line will really say about the conversation, asked once and both used and written
        // down from the one answer.
        let decided = crate::services::realm::launch::session_for(
            &match &found.state {
                State::Terminal(terminal) => terminal.command.clone(),
                _ => String::new(),
            },
            &match &found.state {
                State::Terminal(terminal) => terminal.session.clone(),
                _ => String::new(),
            },
            resume,
            &session_wanted,
        )
        .1;
        let mut settings = self.realm_terminal_settings_for(&found, resume, &session_wanted)?;
        // A node with no command of its own is a shell, and a shell is asked to report where it is for the
        // reason a tab is — and in the same order, before the screen is put in front of it. A node running
        // `claude` has arguments and is left exactly as it was. `task-1950`.
        self.ask_the_shell_to_report_its_folder(&mut settings);
        self.print_a_remembered_screen_first(
            crate::services::realm::store::Screen::Node(node),
            &mut settings,
        );
        let parts = realm_view::parts_of(&found);
        let font = realm_view::font_size_of(&found, self.settings.terminal_font_size);
        let cell = self.renderer.cell_metrics(font);
        let size = crate::components::terminal_panel::grid_size(parts.body.size(), cell);
        let waker = self.waker();
        match unluminous_terminal::Session::spawn(&settings, size, waker) {
            Ok(session) => {
                self.realm.live.start_terminal(node, session);
                self.realm.live.follow_from_here(node);
                // **Written down once it really started**, so a node whose program would not start is not
                // left claiming a conversation nothing is on.
                //
                // **And it records what was really sent**, which is `session_for`'s whole reason for
                // answering with both halves. This used to ask `!resume`, which is not the same question: a
                // node with no session started with `resume` true — which is what `Resume session` on the
                // node's own menu does to a node that has never run — was given a fresh `--session-id` and
                // then recorded nothing, so Claude answered to an id the node had already forgotten and the
                // next restart resumed nothing. Asking the value that built the command line cannot disagree
                // with it.
                if let Some(id) = decided {
                    if Some(&id)
                        != self.realm.realm.node(node).and_then(|node| match &node.state {
                            State::Terminal(terminal) => Some(&terminal.session),
                            _ => None,
                        })
                    {
                        self.realm.realm.change(node, |state| {
                            if let State::Terminal(terminal) = state {
                                terminal.session = id;
                            }
                        });
                    }
                }
                Ok(())
            }
            Err(problem) => Err(format!("The program would not start: {problem}")),
        }
    }

    /// What a terminal node's session is started with: the program, its arguments, its folder and its
    /// environment.
    ///
    /// Split out from starting it so a test can read it with no process behind it — the same bargain
    /// `new_detached_realm_node` makes about a session, applied to the arguments it would have been given.
    fn realm_terminal_settings_for(
        &self,
        found: &Node,
        resume: bool,
        session_wanted: &str,
    ) -> Result<unluminous_terminal::session::SessionSettings, String> {
        let State::Terminal(terminal) = &found.state else {
            return Err("That node is not a terminal.".to_owned());
        };
        let node = found.id;
        let folder = terminal.folder.clone().unwrap_or_else(|| self.tree.root().to_path_buf());
        // **Resolved before it is spawned**, which is what makes `codex` work at all on Windows — see
        // `services::realm::launch` for the three files npm installs and which of them can be started.
        // **An agent that takes a conversation id is given one, and gets the same one back.** `task-1906`:
        // *"terminal session should still have claude-code open with same session."* A node with a session id
        // already recorded is resumed onto it; one without is *given* a fresh one, which goes on the command
        // line as `--session-id` so Claude answers to it afterwards. See `launch::takes_a_session`, and
        // `agent::why_it_cannot_resume` for the agent this cannot be done for.
        //
        // The id is chosen here and written down by the caller, because this function builds a command line
        // and does not change the canvas — `run_cli`'s own split.
        let mut command = terminal.command.clone();
        let (words, _) = crate::services::realm::launch::session_for(
            &command,
            &terminal.session,
            resume,
            session_wanted,
        );
        command.push_str(&words);
        let launch = crate::services::realm::launch::resolve(&command, self.settings.shell())?;
        Ok(unluminous_terminal::session::SessionSettings {
            shell: launch.program,
            args: launch.args,
            working_directory: Some(folder),
            // **Which node this is**, so an agent started in it knows without being told. It is a number
            // rather than anything a secret could be kept in — `SessionSettings::env`'s own note.
            //
            // **And a sentence saying there is something to read.** A variable holding English is unusual
            // and the reason is measured rather than stylistic: `task-1905` watched an agent run `env`,
            // read a number, and learn nothing it could act on — it then spent nine tool calls and two
            // shell commands establishing what one call answers. It is the cheapest possible place to put
            // a pointer, it costs the child nothing, and any agent reads it whatever its own tooling.
            // `UNLUMINOUS_REALM_NODE` is untouched, because a program that wants the id wants the id.
            //
            // **And where `unluminous-cli` is, and which window it drives.** `unluminous-cli` is on
            // nobody's `PATH` — on macOS it is inside the application bundle beside `unluminous` and on
            // Windows in the installation folder — so an agent told to run `unluminous-cli realm here`
            // answers `command not found`, which is what driving the real window found. The Agent-Tasks
            // board already solved this: `agent::ENV_CLI` and `ENV_INSTANCE`, filled in by
            // `agent_tasks::beside_this_program`. The hint uses those variables rather than a bare name,
            // so what it tells an agent to run is a command that works.
            env: {
                // **And `unluminous-cli` is on the node's `PATH`** — `task-2004`. It never was, and the
                // three variables that said where it is instead were never read, because nothing makes
                // an agent run `env`: *"Agent's in the base of infinite space don't seem to have the
                // cli, or don't understand the unluminous cli."* The name an agent guesses is now the
                // name that works. `agent_tasks::how_to_reach_this_window` is the whole of it and the
                // chat pane uses the same one.
                let hint = format!(
                    "This terminal is node {node} on an Unluminous canvas. Run `unluminous-cli realm here` to see which nodes it is wired to and how to drive them. `unluminous-cli` is on your PATH here and already knows which window to drive.",
                );
                let mut carried = vec![
                    ("UNLUMINOUS_REALM_NODE".to_owned(), node.to_string()),
                    // The name before `task-2202`, for a script somebody wrote against it.
                    ("UNLUMINOUS_SPACE_NODE".to_owned(), node.to_string()),
                    ("UNLUMINOUS_REALM_HINT".to_owned(), hint),
                ];
                // A node's shell is the person's own, so its `PATH` is the one this process has and
                // `how_to_reach_this_window` falls back to it: there is nothing in `carried` to read one
                // off, which is what the empty slice says.
                carried.extend(crate::services::agent_tasks::how_to_reach_this_window(&[]));
                carried
            },
            // **Filled in by the caller, not here.** Whether a node has a screen to come back showing is a
            // question about this window's project and about whether the node is starting for the first time,
            // and this function answers what the node *is* — `print_a_remembered_screen_first` puts it on.
            name: None,
        })
    }

    /// The same, for a node named by its id, which is what a test asks.
    ///
    /// **`fresh` is the id a first run would be given**, and it is the caller's rather than made up here. It
    /// used to reuse whatever the node had already recorded, which is a command line nothing builds: the real
    /// path asks `agent_tasks::new_session_id()` every time and only a *resume* reuses the recorded one — so a
    /// helper that promised "the command line the node would really build" described one no run produces. The
    /// Codex Sol review found it, and the fix is to make the caller say which run it is asking about, because
    /// that is the thing the two differ on.
    pub fn realm_terminal_settings(
        &self,
        node: NodeId,
        fresh: &str,
    ) -> Option<unluminous_terminal::session::SessionSettings> {
        let found = self.realm.realm.node(node)?.clone();
        self.realm_terminal_settings_for(&found, false, fresh).ok()
    }

    /// The same, as a **restored** node builds it: resuming the conversation it was left on.
    ///
    /// What `start_the_canvass_terminals` asks for on a node that has a session recorded, which is the half
    /// `task-1906` adds and the half a test cannot reach by starting a process.
    pub fn realm_terminal_settings_resuming(
        &self,
        node: NodeId,
    ) -> Option<unluminous_terminal::session::SessionSettings> {
        let found = self.realm.realm.node(node)?.clone();
        self.realm_terminal_settings_for(&found, true, "a-session-for-a-test").ok()
    }

    /// Send a browser node to an address.
    ///
    /// **An address is resolved the way the editing area resolves one**, through
    /// `BrowserLocation::parse`, which is what turns `page.html` into the `unluminous://` project
    /// origin. Handing the typed text straight to the view is what a live window refused with
    /// *"Class not registered"*: wry passes an unknown scheme to `Navigate`, which refuses it.
    ///
    /// A **remote** address on a tab that already exists is a navigation, so the node's history is
    /// kept. Anything else opens a tab, because a local page's root is registered when its tab is
    /// opened and cannot be changed underneath one.
    pub(crate) fn send_a_realm_browser_to(
        &mut self,
        node: NodeId,
        address: &str,
    ) -> Result<(), String> {
        let location = crate::services::browser::BrowserLocation::parse(address, self.tree.root())?;
        let remote = location.source_path().is_none();
        if let (true, Some(tab)) = (remote, self.realm.live.browser(node).map(|tab| tab.id)) {
            // **The parsed address, not the typed one.** `implied_address` is the one place a bare host is
            // given a scheme, and wry hands an unknown scheme to `Navigate`, which refuses it **in silence** —
            // so the pane went on showing the old page while the reply said the node had gone. Measured on the
            // installed 0.39.1: a node already on a page answered `ok` to `google.com` and stayed where it
            // was, while `https://example.org/` on the same node worked. `task-1907`.
            let url = location.initial_url(tab);
            // **The tab is told where it is going even when the view cannot be driven there yet.** A window
            // has one native view, so `BrowserHost::navigate` refuses a tab that is not the one showing — and
            // before this the address was thrown away while the node's own record was changed anyway, so a
            // canvas with two browser nodes ended up permanently disagreeing with itself. Measured: `realm
            // list` said `https://example.org/` while `realm browser url` said `https://google.com/`.
            self.change_browser_tab(tab, |tab| tab.heading_for_a_new_page(&url));
            // A refusal here is a view that could not be driven now, which the reconciliation in
            // `raw_input_hook` answers when this node next becomes the one rendering — so it is not an error
            // the caller has to see, and the address is already recorded above.
            let _ = self.browser.navigate(tab, &url);
            self.realm.realm.change(node, |state| {
                if let State::Browser(browser) = state {
                    browser.url = url.clone();
                }
            });
            return Ok(());
        }
        self.open_a_realm_browser(node, address)
    }

    /// The pin a browser node has, when the page it is on now is the one the pin was picked on.
    pub(crate) fn a_nodes_pin(&self, node: NodeId) -> Option<crate::services::realm::node::Pin> {
        let pin = match self.realm.realm.node(node).map(|found| &found.state) {
            Some(State::Browser(browser)) => browser.pin.clone()?,
            _ => return None,
        };
        let url = self.realm.live.browser(node).map(|tab| tab.current_url().to_owned())?;
        pin.applies_to(&url).then_some(pin)
    }

    /// Show a browser node's one element again, when the page it is on is the one the pin was picked on.
    ///
    /// Called when a page finishes loading in the node, which covers a reload, `Back` to the page, and the one
    /// native view moving back to this node from another tab. `task-2203`.
    pub(crate) fn show_a_nodes_pin(&mut self, node: NodeId) {
        let Some(pin) = self.a_nodes_pin(node) else { return };
        let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) else { return };
        let _ = self.browser.pin(tab, &pin.selector);
    }

    /// Open the element picker in a browser node's page. `task-2203`.
    ///
    /// **The node is chosen first**, because a window has one native view and the picker runs in the page it
    /// is showing. When another page holds the view the pick waits for it to move, which
    /// `receive_browser_events` sees to.
    pub(crate) fn pick_in_a_realm_browser(
        &mut self,
        node: NodeId,
        at: Option<(f64, f64)>,
    ) -> Result<(), String> {
        let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) else {
            return Err(format!("Node {node} has no page open."));
        };
        if self.browser.is_live(tab) {
            return self.browser.start_picking(tab, at);
        }
        self.realm.realm.choose(Some(node));
        self.realm.realm.raise(node);
        self.pick_when_showing = Some((node, at));
        Ok(())
    }

    /// Show only the element `selector` finds in a browser node, from the page it is on now. `task-2203`.
    pub(crate) fn pin_a_realm_browser(
        &mut self,
        node: NodeId,
        selector: &str,
    ) -> Result<(), String> {
        let selector = selector.trim();
        if selector.is_empty() {
            return Err("Say which element to show, as a CSS selector.".to_owned());
        }
        if let Some(why) = self.realm.realm.read_only_because() {
            return Err(format!("This realm is read only. {why}"));
        }
        let Some((tab, url)) =
            self.realm.live.browser(node).map(|tab| (tab.id, tab.current_url().to_owned()))
        else {
            return Err(format!("Node {node} has no page open."));
        };
        let pin = crate::services::realm::node::Pin { url, selector: selector.to_owned() };
        self.realm.realm.change(node, |state| {
            if let State::Browser(browser) = state {
                browser.pin = Some(pin);
            }
        });
        // Shown now when the page has its view; otherwise when the view is made and the page loads.
        if self.browser.is_live(tab) {
            self.browser.pin(tab, selector)?;
        } else {
            self.realm.realm.choose(Some(node));
            self.realm.realm.raise(node);
        }
        Ok(())
    }

    /// Show the whole of a browser node's page again. `task-2203`.
    pub(crate) fn unpin_a_realm_browser(&mut self, node: NodeId) -> Result<(), String> {
        let pinned = matches!(
            self.realm.realm.node(node).map(|found| &found.state),
            Some(State::Browser(browser)) if browser.pin.is_some()
        );
        if !pinned {
            return Err(format!("Node {node} is showing the whole page already."));
        }
        if let Some(why) = self.realm.realm.read_only_because() {
            return Err(format!("This realm is read only. {why}"));
        }
        self.realm.realm.change(node, |state| {
            if let State::Browser(browser) = state {
                browser.pin = None;
            }
        });
        if let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) {
            if self.browser.is_live(tab) {
                self.browser.unpin(tab)?;
            }
        }
        Ok(())
    }

    /// Point a browser node at an address, in a tab of its own.
    pub(crate) fn open_a_realm_browser(
        &mut self,
        node: NodeId,
        address: &str,
    ) -> Result<(), String> {
        if !crate::services::browser::SUPPORTED {
            return Err("Rendered web pages are available on Windows and macOS.".to_owned());
        }
        let location = crate::services::browser::BrowserLocation::parse(address, self.tree.root())?;
        // The tab this node had, closed before the new one is made: a node shows one page, and a tab
        // nothing points at is a tab the one native view can still be asked to show.
        if let Some(was) = self.realm.live.browser(node).map(|tab| tab.id) {
            self.browser.close_tab(was);
        }
        let tab = self.browser.open_tab(location);
        self.realm.live.put_a_browser(node, tab);
        self.realm.realm.change(node, |state| {
            if let State::Browser(browser) = state {
                browser.url = address.to_owned();
            }
        });
        Ok(())
    }

    /// Put a file in an editor node, moving the tab if it is already open somewhere else.
    pub fn open_in_a_realm_node(
        &mut self,
        node: NodeId,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let Some(found) = self.realm.realm.node(node).cloned() else {
            return Err(format!("There is no node {node}."));
        };
        if !matches!(found.kind(), Kind::Editor | Kind::Note) {
            return Err("That node is not a file editor or a note.".to_owned());
        }
        // **A file already in this node is shown rather than opened twice**, and one that is not joins the
        // tabs already there. `task-1905` asks for the node to hold several — *"just like our editing
        // area, where I can see and edit files in multiple tabs"* — where it used to close whatever was
        // there before opening the next one.
        if let Some(already) = self
            .files
            .tabs_in_node(node)
            .into_iter()
            .find(|index| self.files.at(*index).path() == Some(path))
        {
            self.files.show(already);
            self.files.focus_node(node);
            self.focus = Focus::Realm;
            self.realm.realm.choose(Some(node));
            return Ok(());
        }
        // **The one place a file is opened**, so a node's editor and the editing area's read a file
        // the same way, refuse it the same way, and answer the same thing when they cannot. It does not
        // bring the editing area back, because the tab is about to leave it. `task-2294`.
        // **A file open in the editing area stays there** and the node shows the same document as well
        // (`task-2320`), rather than the tab being moved out of the editing area.
        if let Some(open) = self.files.index_of(path).filter(|open| {
            self.files.home_of(*open).pane().is_some() && self.may_have_a_second_view(*open)
        }) {
            self.put_a_second_view_on_a_node(open, node);
            if !matches!(found.state, State::Note(_)) {
                self.remember_a_nodes_tabs(node);
            }
            self.focus = Focus::Realm;
            self.realm.realm.choose(Some(node));
            return Ok(());
        }
        self.open_path_without_showing_the_editing_area(path, true, false)?;
        let Some(index) = self.files.index_of(path) else {
            return Err(format!("{} did not open.", path.display()));
        };
        self.files.move_to_node(index, node);
        match &found.state {
            // A note holds one file, named by the note itself, and shows it the way the note says.
            State::Note(note) => {
                self.files.at_mut(index).view_mode = realm_view::view_mode_of(note.view);
            }
            _ => self.remember_a_nodes_tabs(node),
        }
        self.focus = Focus::Realm;
        self.realm.realm.choose(Some(node));
        Ok(())
    }

    /// Take a node off the canvas, stopping whatever was behind it.
    pub(crate) fn close_a_realm_node(&mut self, node: NodeId) {
        // **Every tab on it, not only the one showing.** A node holds several since `task-1905`, and closing
        // one tab left the rest with a `Home::Node` naming a node that had gone — reachable from nothing,
        // drawn by nothing, and still holding whatever was typed into them. The Codex Sol review found it.
        //
        // Highest index first, because `close_tab` removes from the vector and every index after it shifts.
        let mut on_it = self.files.tabs_in_node(node);
        on_it.sort_unstable_by(|left, right| right.cmp(left));
        for index in on_it {
            // Closing a tab writes it if it was edited, which is `close_tab`'s own promise.
            self.close_tab(index);
        }
        if let Some(tab) = self.realm.live.browser(node).map(|tab| tab.id) {
            self.browser.close_tab(tab);
        }
        self.realm.live.forget(node);
        self.realm.realm.remove_node(node);
    }

    /// Walk a terminal node's font size along the list the Settings window offers.
    pub(crate) fn step_a_node_font(&mut self, node: NodeId, steps: i32) {
        let Some(found) = self.realm.realm.node(node).cloned() else { return };
        let was = realm_view::font_size_of(&found, self.settings.terminal_font_size);
        let mut size = was;
        for _ in 0..steps.abs() {
            size = crate::settings::step_terminal_font_size(size, steps > 0);
        }
        if (size - was).abs() < 0.01 {
            return;
        }
        self.realm.realm.change(node, |state| {
            if let State::Terminal(terminal) = state {
                terminal.font_size = size;
            }
        });
    }

    /// A terminal node with **no shell behind it**, fed bytes directly.
    ///
    /// What the screenshot tests use, exactly as [`UnluminousApp::new_detached_terminal_tab`] is what
    /// the terminal tile's use and for the same reason: when a real program answers is not something
    /// a test can know, so a picture of a node is taken of an emulator that was handed fixed bytes.
    pub fn new_detached_realm_node(&mut self, kind: Kind, at: Pos2) -> NodeId {
        let project = self.tree.root().to_path_buf();
        let node = self.realm.realm.add_node(kind, at, Some(&project));
        if kind == Kind::Terminal {
            let found = self.realm.realm.node(node).cloned().expect("it was just made");
            let parts = realm_view::parts_of(&found);
            let font = realm_view::font_size_of(&found, self.settings.terminal_font_size);
            let cell = self.renderer.cell_metrics(font);
            let size = crate::components::terminal_panel::grid_size(parts.body.size(), cell);
            self.realm.live.start_terminal(node, unluminous_terminal::Session::detached(size));
        }
        node
    }

    /// Feed a detached terminal node the bytes a program would have written.
    pub fn feed_a_realm_terminal(&mut self, node: NodeId, bytes: &[u8]) {
        if let Some(session) = self.realm.live.terminal_mut(node) {
            session.feed(bytes);
        }
    }

    /// Give a browser node a tab with **no native view behind it**, which is what a test needs.
    ///
    /// `BrowserHost::open_tab` allocates an id and registers a local root and does not create a view —
    /// the view is made in `reconcile`, before the egui pass. So a tab on its own is a value, and this is
    /// `new_detached_realm_node`'s bargain applied to a page: a picture of a node, and a state a test can
    /// read, without waiting on WebView2 or WKWebView to answer.
    /// Tell a node's tab that a page arrived, which is what a click inside one looks like from here.
    ///
    /// For a test: a click asks for nothing, so it reaches `BrowserTab::arrived_at` with no `awaiting` set, and
    /// a harness has no native view to click in. `task-1907`.
    pub fn arrived_at_for_tests(&mut self, tab: u64, url: String) {
        self.change_browser_tab(tab, |tab| tab.arrived_at(url));
    }

    pub fn new_detached_realm_page(&mut self, node: NodeId, url: &str) -> Option<u64> {
        let location =
            crate::services::browser::BrowserLocation::parse(url, self.tree.root()).ok()?;
        let tab = self.browser.open_tab(location);
        let id = tab.id;
        self.realm.live.put_a_browser(node, tab);
        self.realm.realm.change(node, |state| {
            if let State::Browser(browser) = state {
                browser.url = url.to_owned();
                browser.typed = url.to_owned();
            }
        });
        Some(id)
    }

    // ------------------------------------------------------------------------------- each frame

    /// Read what every node's program has said, and carry whatever the pipes carry.
    ///
    /// Called once a frame whether the canvas is showing or not, which is `UiProvider::catch_up`'s own
    /// bargain: a program that printed while its node was put away must not lose what it printed.
    ///
    /// **What it answers is whether a frame has to be asked for, and that is not the same question as
    /// whether a program is running.** A terminal that prints wakes the window itself, through the
    /// waker its session was started with — asking for a frame because a session merely exists would
    /// keep an idle window drawing for as long as a shell sat at its prompt. What genuinely needs one
    /// is a **pipe**, because reading one is a poll on a clock and nothing else will wake the window
    /// to do it.
    pub(crate) fn catch_the_realm_up(&mut self, now: f64, ctx: &egui::Context) -> bool {
        // The view that is showing has everything behind it running, whichever way it came to be
        // showing. Asked rather than told - see `bring_the_current_view_to_life`. Not on the first
        // frame, because starting a pseudoconsole before the window is shown is a fifth of the time
        // before anything appears, which is `start_the_restored_terminals`' own measurement.
        if self.frames > 0
            && self.remembers_this_project()
            && self.realm.brought_to_life.as_deref() != Some(self.realm.realm.path.as_path())
        {
            // The realm being left was written down by `open_a_realm` before this one replaced it, which is
            // the one place that knows a switch is happening; this only has the new one to start.
            self.bring_the_current_view_to_life();
        }
        self.realm.live.catch_up();
        // A sound that is playing moves its time and its seek bar, so the window draws while one plays.
        if self.realm.live.any_playing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        // **Only once the view that is showing has been brought to life.** What this writes down is derived
        // from the live state, and before the nodes have been started that state is *empty* — so on the frames
        // between a project opening and its canvas coming alive it wrote an empty tab list over the saved one
        // and a canvas came back with its editor nodes blank. Measured on the installed build: `space.conf`
        // held three paths before the restart and none after it. `task-1906`.
        //
        // The same guard the line above uses, which is the honest one: `brought_to_life` is the view whose
        // nodes really are running, and reading a node's state before that is reading nothing.
        if self.realm.brought_to_life.as_deref() == Some(self.realm.realm.path.as_path()) {
            self.note_where_the_nodes_are_reading();
        }
        let carrying: Vec<(NodeId, NodeId)> = self
            .realm
            .realm
            .edges
            .iter()
            .filter(|edge| edge.pipe == Pipe::Lines)
            .map(|edge| (edge.from, edge.to))
            .collect();
        self.realm.live.carry_the_pipes(now, &carrying);
        let a_chat_is_working = self.let_the_chat_nodes_catch_up(ctx);
        !carrying.is_empty() || a_chat_is_working
    }

    /// Let every chat node's own chat read whatever arrived on its thread, and act on what it decided.
    ///
    /// `let_the_plugins_catch_up`'s own two lines, applied to the chats the canvas owns rather than to the
    /// registry's providers — and it has to be here for the same reason that one is not left to the pane:
    /// a turn arrives on a worker thread, and a node scrolled off the canvas is not drawn at all, so a chat
    /// that only caught up while it was being looked at would lose the answer it was waiting for.
    fn let_the_chat_nodes_catch_up(&mut self, ctx: &egui::Context) -> bool {
        use crate::services::plugin_ui::UiProvider;
        let mut working = false;
        let mut asked: Vec<(NodeId, crate::services::plugin_ui::Request)> = Vec::new();
        for node in self.realm.live.chat_nodes() {
            let Some(chat) = self.realm.live.chat_mut(node) else { continue };
            working |= UiProvider::catch_up(chat);
            asked.extend(UiProvider::asking(chat).into_iter().map(|request| (node, request)));
        }
        // After the loop, for the reason every other plugin request is acted on after one: acting on a
        // request changes the window, and the loop is holding a borrow of the canvas the whole time.
        for (node, request) in asked {
            self.act_on_a_node_chats_request(node, request, ctx);
        }
        working
    }

    /// The ordinary pass: take down what every node holds, once a frame.
    ///
    /// The name the frame calls the reading by, and the one a test asks for. [`Reading::EveryFrame`] is
    /// what it means.
    pub fn note_where_the_nodes_are_reading(&mut self) {
        self.note_the_live_state_into_the_nodes(Reading::EveryFrame);
    }

    /// Take down what each node is really doing, so it comes back doing it.
    ///
    /// A File Editor node's caret and scroll and its tabs, a Folder node's scroll, a terminal node's
    /// foreground program, a browser node's page and a chat node's conversation: six values that live in
    /// something running and are mirrored into the canvas's own state so that `space.conf` can hold them.
    /// [`Reading`] says which of them this moment can answer for.
    ///
    /// **Derived rather than reported**, which is `follow_the_open_file`'s rule and the reason this is one
    /// function rather than a line at each of the places a caret or a scroll can move: a list of the places
    /// that have to remember to write it down is a list whose next entry is the one that forgets. `task-1906`
    /// is the report — the three fields it fills in were written to `space.conf` and read back from it since
    /// `task-1904`, and nothing ever put a value in one.
    ///
    /// **Only when the value changed**, because `Realm::change` marks the canvas dirty and a canvas that
    /// wrote `space.conf` on every frame of a scroll would write a file sixty times a second — which is
    /// `Realm::is_dirty`'s whole reason for existing. Each arm compares before it calls `change`, and the
    /// three that are a node each of their own do the comparing in their own function.
    pub(crate) fn note_the_live_state_into_the_nodes(&mut self, reading: Reading) {
        // **A terminal is asked what it is running on a clock, not on every frame.** See
        // `RealmState::asked_what_is_running`: it is a syscall where everything else here is a field. On the
        // way out there is no next tick to wait for, so it is asked whatever the clock says — and the clock
        // is left alone, because nothing is going to read it again.
        let ask_what_is_running = match reading {
            Reading::OnTheWayOut => true,
            Reading::EveryFrame => {
                let now = std::time::Instant::now();
                let due = self
                    .realm
                    .asked_what_is_running
                    .is_none_or(|last| now.duration_since(last) >= crate::app::WATCH_INTERVAL);
                if due {
                    self.realm.asked_what_is_running = Some(now);
                }
                due
            }
        };
        let nodes: Vec<(NodeId, Kind)> =
            self.realm.realm.nodes.iter().map(|node| (node.id, node.kind())).collect();
        for (node, kind) in nodes {
            match kind {
                // The two that are read out of the window rather than out of something running, and are
                // therefore only asked while the window is still drawing. `Reading::OnTheWayOut` says why.
                Kind::Editor if reading == Reading::EveryFrame => {
                    self.remember_a_nodes_tabs(node);
                    let Some(index) = self.files.tab_in_node(node) else { continue };
                    let caret = self.files.at(index).document.selection().head;
                    let scroll = self.files.at(index).scroll;
                    // **Compared before `change` is called, not inside it.** `Realm::change` marks the canvas
                    // dirty whatever the closure did, so asking inside would write `space.conf` on every
                    // frame — which is the one thing `is_dirty` exists to prevent.
                    let moved = match &self.realm.realm.node(node).map(|node| &node.state) {
                        Some(State::Editor(editor)) => {
                            editor.caret != caret || (editor.scroll - scroll).abs() > 0.5
                        }
                        _ => false,
                    };
                    if moved {
                        self.realm.realm.change(node, |state| {
                            if let State::Editor(editor) = state {
                                editor.caret = caret;
                                editor.scroll = scroll;
                            }
                        });
                    }
                }
                // A note's tab is an editor tab, and where somebody was in it goes to the sidecar the same way.
                Kind::Note if reading == Reading::EveryFrame => {
                    let Some(index) = self.files.tab_in_node(node) else { continue };
                    let caret = self.files.at(index).document.selection().head;
                    let scroll = self.files.at(index).scroll;
                    let moved = match &self.realm.realm.node(node).map(|node| &node.state) {
                        Some(State::Note(note)) => {
                            note.caret != caret || (note.scroll - scroll).abs() > 0.5
                        }
                        _ => false,
                    };
                    if moved {
                        self.realm.realm.change(node, |state| {
                            if let State::Note(note) = state {
                                note.caret = caret;
                                note.scroll = scroll;
                            }
                        });
                    }
                }
                Kind::Audio | Kind::Video => self.note_where_a_player_is(node),
                Kind::Folder if reading == Reading::EveryFrame => {
                    let scroll = self.realm.live.scroll_of(node);
                    let moved = match &self.realm.realm.node(node).map(|node| &node.state) {
                        Some(State::Folder(folder)) => (folder.scroll - scroll).abs() > 0.5,
                        _ => false,
                    };
                    if moved {
                        self.realm.realm.change(node, |state| {
                            if let State::Folder(folder) = state {
                                folder.scroll = scroll;
                            }
                        });
                    }
                }
                // The three that are read out of something running — a pseudoterminal, a native view, a
                // chat's own thread — and can therefore change without a frame having looked at them. Those
                // are what `Reading::OnTheWayOut` is for.
                Kind::Terminal if ask_what_is_running => {
                    self.note_what_a_node_is_running(node);
                }
                Kind::Browser => self.note_where_a_node_is_browsing(node),
                Kind::Chat => self.note_which_conversation_a_node_is_on(node),
                Kind::Editor | Kind::Folder | Kind::Terminal | Kind::Tasks | Kind::Note => {}
                Kind::Image | Kind::Shape | Kind::Unknown => {}
            }
        }
    }

    /// Which conversation a chat node is on, written down when it has changed.
    ///
    /// **Read back rather than set when it is opened**, which is `note_what_a_node_is_running`'s own rule:
    /// the chat starts a conversation of its own the first time it opens with nothing to reopen, and a
    /// `New` pressed in the node changes it again. Compared before `change` is called, because
    /// `Realm::change` marks the canvas dirty whatever the closure did.
    pub(crate) fn note_which_conversation_a_node_is_on(&mut self, node: NodeId) {
        let Some(now) = self.realm.live.chat(node).map(|chat| chat.conversation_id().to_owned())
        else {
            return;
        };
        let was = match self.realm.realm.node(node).map(|found| &found.state) {
            Some(State::Chat(chat)) => chat.conversation.clone(),
            _ => return,
        };
        if was == now {
            return;
        }
        self.realm.realm.change(node, |state| {
            if let State::Chat(chat) = state {
                chat.conversation = now;
            }
        });
    }

    /// Where a browser node's page really is, written down when it has moved.
    ///
    fn note_where_a_node_is_browsing(&mut self, node: NodeId) {
        // **Where the page really is, which is not where the node was sent.** A click on a link
        // inside a page navigates the view, and `BrowserTab::arrived_at` records that on the
        // **tab** — but `Browser::url` is what `store::write` puts in `space.conf`, and nothing
        // bridged the two. So a node sent to `news.ycombinator.com` and then clicked through to an
        // article came back at `news.ycombinator.com`, which is `task-1907`'s second report against
        // the released build.
        //
        // Derived here rather than reported from the `LoadFinished` handler, which is
        // `follow_the_open_file`'s rule: a page's address also changes on a redirect, on `Back` and
        // on `Forward`, and a list of the places that have to remember to write it down is a list
        // whose next entry is the one that forgets.
        let Some((showing, history, position)) = self.realm.live.browser(node).map(|tab| {
            let (history, position) = tab.history();
            (tab.current_url().to_owned(), history.to_vec(), position)
        }) else {
            return;
        };
        // A node with no page open keeps what it was left holding, because that is what a restore
        // will send it to. Only a page that really is somewhere overwrites it.
        if showing.is_empty() {
            return;
        }
        // **The history too**, which is what `task-2203` found missing: `Back` on a restored node had nowhere
        // to go. Compared before `change` is called, because `Realm::change` marks the canvas dirty whatever
        // the closure did.
        let same = match &self.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Browser(browser)) => {
                browser.url == showing && browser.history == history && browser.position == position
            }
            _ => true,
        };
        if !same {
            self.realm.realm.change(node, |state| {
                if let State::Browser(browser) = state {
                    browser.url = showing;
                    browser.history = history;
                    browser.position = position;
                }
            });
        }
    }

    /// What one terminal node is running, written down when it has changed.
    fn note_what_a_node_is_running(&mut self, node: NodeId) {
        // **What is running, not what the node was given.** `task-1907`: a person adds a plain
        // terminal node and types `claude` into the shell, so a canvas that recorded only the
        // command came back as a shell whatever had been running in it. See
        // `unluminous_terminal::foreground` for the mechanism, and for why Windows answers nothing.
        //
        // Empty answers are written down too, because a program that has ended is a node that
        // should come back at a prompt rather than offering to start something it is no longer
        // running.
        let running = self
            .realm
            .live
            .terminal(node)
            .and_then(unluminous_terminal::Session::foreground)
            .unwrap_or_default();
        // **A shell is written down as nothing**, which is what makes this field mean "a program
        // somebody ran" rather than "whatever the foreground group is called". A node at a prompt
        // has nothing to offer, and recording `zsh` there would put a row on the node offering to
        // start the shell it is already sitting in. `is_a_shell` is the one place that is decided.
        let running = match crate::services::realm::launch::is_a_shell(&running) {
            true => String::new(),
            false => running,
        };
        let held = match &self.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Terminal(terminal)) => terminal.running.clone(),
            _ => String::new(),
        };
        // **A restored node's own shell does not clear what the file held, until the node has been
        // used.** This is the fault driving the released build found: a restored node starts a
        // shell, so the first reading after a project opens is a prompt — which cleared the `sleep`
        // the file held before anything could offer it, and the offer then said *"Started zsh
        // again"*. Measured: `space.conf` held `running = sleep` before the restart and `zsh` a
        // second after it.
        //
        // **And the protection ends the moment the node is used**, which is the other half and is
        // what the Codex Sol review of this change asked for: keeping it for ever would mean a
        // program somebody deliberately quit was offered on every restart from then on. Once
        // anything has been typed into the node — including the offer being taken, which types the
        // program — a prompt is a prompt somebody really is at, and it clears.
        if running.is_empty() && !held.is_empty() && !self.realm.live.has_been_used(node) {
            return;
        }
        if held != running {
            self.realm.realm.change(node, |state| {
                if let State::Terminal(terminal) = state {
                    terminal.running = running;
                }
            });
        }
    }

    /// Write down what every terminal node's screen is showing, so it can come back showing it.
    ///
    /// **Called when the window closes and at no other time.** A screen changes on every keystroke and the
    /// canvas is deliberately not written that often — `Realm::is_dirty` exists for exactly that — and what
    /// somebody wants back is the last state rather than every state. `task-1908`.
    ///
    /// A node whose program is drawing its own full screen writes **nothing**, which removes whatever was there:
    /// see `Session::screen_to_replay` and §1.2 of the design for why a full-screen program's display is not a
    /// thing that can be saved.
    pub fn write_the_screens_down(&mut self) {
        if !self.remembers_this_project() {
            return;
        }
        let nodes: Vec<NodeId> = self
            .realm
            .realm
            .nodes
            .iter()
            .filter(|node| node.kind() == Kind::Terminal)
            .map(|node| node.id)
            .collect();
        let root = self.tree.root().to_path_buf();
        for node in nodes {
            let bytes = self
                .realm
                .live
                .terminal(node)
                .and_then(unluminous_terminal::Session::screen_to_replay);
            if let Err(problem) = crate::services::realm::store::save_a_screen(
                &root,
                crate::services::realm::store::Screen::Node(node),
                bytes.as_deref(),
            ) {
                // The window is closing, so there is nowhere to report this that anybody would read. What is
                // lost is a screen coming back, which is not worth failing an exit over.
                let _ = problem;
            }
        }
    }

    /// Write the canvas down when something about it has changed.
    ///
    /// The ticket asks for views "saved on edit". Written at the end of a frame on which something
    /// changed rather than on every frame, because a canvas being dragged would otherwise write a file
    /// sixty times a second.
    pub(crate) fn write_the_realm_if_it_changed(&mut self, now: f64) {
        if !self.realm.realm.is_dirty() || !self.remembers_this_project() {
            return;
        }
        // A write that failed leaves the canvas marked as needing writing, so the next change tries
        // again — but not on every frame, because a disk that is full or read only would then be
        // written to sixty times a second and the status bar would say so as often.
        if let Some(at) = self.realm.write_failed_at {
            if now - at < RETRY_A_FAILED_WRITE {
                return;
            }
        }
        let root = self.tree.root().to_path_buf();
        match store::save(&root, &mut self.realm.realm) {
            Ok(()) => {
                self.realm.realm.written();
                self.realm.write_failed_at = None;
            }
            Err(problem) => {
                // The first failure is said once. After that the canvas is still dirty and will be
                // tried again, quietly, rather than filling the status bar with the same sentence.
                if self.realm.write_failed_at.is_none() {
                    self.message = Some(problem);
                }
                self.realm.write_failed_at = Some(now);
            }
        }
    }

    // ------------------------------------------------------------------------------- commands

    /// The one place a canvas action turns into a change.
    pub(crate) fn run_a_realm_action(&mut self, action: RealmAction) {
        match action {
            // **What is on the screen, not what a maximise is remembering.** This used to ask
            // `was_showing`, which answers with the arrangement `Maximise::Filling` is holding — right
            // while `leave_the_maximised_pane` put that arrangement back first, and wrong since
            // `task-2003` made it only end the maximise. With another pane filling the window the canvas
            // is not showing, so the button means show it.
            RealmAction::Toggle => {
                self.show_a_panel(dock::Panel::Realm, !self.realm.visible);
            }
            RealmAction::OpenAddModal => {
                let at = self.middle_of_the_canvas();
                self.realm.adding = Some(add_modal::State { at, ..Default::default() });
                self.show_a_panel(dock::Panel::Realm, true);
            }
            RealmAction::Add(kind) => {
                let at = self.middle_of_the_canvas();
                self.show_a_panel(dock::Panel::Realm, true);
                self.add_a_node_asking_what_it_holds(kind, at);
            }
            RealmAction::Fit => {
                let bounds = self.realm.realm.bounds();
                let size = self.realm.body.size();
                self.realm.realm.camera.fit(bounds, size, 32.0);
                self.realm.realm.touch();
            }
            RealmAction::Manage => {
                self.show_a_panel(dock::Panel::Realm, true);
                self.realm.managing = Some(crate::components::realm::manager::State::default());
            }
            RealmAction::NewRealm => {
                self.show_a_panel(dock::Panel::Realm, true);
                self.prompt = Some(crate::components::prompt_dialog::Prompt::new(
                    "New Realm",
                    "What to call it. It is written to .realm-files in this project.",
                    "",
                    "Create",
                    crate::components::prompt_dialog::Purpose::NewRealm,
                ));
            }
            RealmAction::RenameRealm => {
                let path =
                    self.realm.in_hand.view.take().unwrap_or_else(|| self.realm.realm.path.clone());
                self.prompt = Some(crate::components::prompt_dialog::Prompt::new(
                    "Rename Realm",
                    "What this realm's file is called. Its file moves, and so does what this machine remembers about it.",
                    &crate::services::realm::title_of(&path),
                    "Rename",
                    crate::components::prompt_dialog::Purpose::RenameRealmView(path),
                ));
            }
            RealmAction::CloseRealm => {
                let path =
                    self.realm.in_hand.view.take().unwrap_or_else(|| self.realm.realm.path.clone());
                if let Err(problem) = self.close_a_realm_tab(&path) {
                    self.message = Some(problem);
                }
            }
            RealmAction::DuplicateRealm => {
                let path =
                    self.realm.in_hand.view.take().unwrap_or_else(|| self.realm.realm.path.clone());
                match self.duplicate_a_realm(&path) {
                    Ok(copy) => {
                        self.message =
                            Some(format!("Copied to {}.", crate::services::realm::slashed(&copy)))
                    }
                    Err(problem) => self.message = Some(problem),
                }
            }
            RealmAction::DeleteRealm => {
                let path =
                    self.realm.in_hand.view.take().unwrap_or_else(|| self.realm.realm.path.clone());
                self.ask_before_deleting_a_realm(&path);
            }
            RealmAction::RenameNode => {
                let Some(node) = self.realm.chosen() else {
                    self.message = Some("No node is chosen.".to_owned());
                    return;
                };
                let Some(found) = self.realm.realm.node(node).cloned() else { return };
                // A note is called after its file, so renaming one renames the file. §5.5.
                if found.kind() == Kind::Note {
                    self.prompt = Some(crate::components::prompt_dialog::Prompt::new(
                        "Rename Note",
                        "What this note's file is called. Links to it elsewhere in the project follow it.",
                        &self.name_of_a_node(&found),
                        "Rename",
                        crate::components::prompt_dialog::Purpose::RenameNote(node),
                    ));
                    return;
                }
                let name = match found.title.trim().is_empty() {
                    true => self.name_of_a_node(&found),
                    false => found.title.clone(),
                };
                self.prompt = Some(crate::components::prompt_dialog::Prompt::new(
                    "Rename Node",
                    "What this node is called on its header. An empty name puts it back to being called after what it holds.",
                    &name,
                    "Rename",
                    crate::components::prompt_dialog::Purpose::RenameRealmNode(node),
                ));
            }
            RealmAction::CloseNode => match self.realm.chosen() {
                Some(node) => self.close_a_realm_node(node),
                None => self.message = Some("No node is chosen.".to_owned()),
            },
            RealmAction::Arrange(how) => match self.realm.chosen() {
                Some(node) => {
                    if let Some(why) = self.realm.realm.read_only_because() {
                        self.message = Some(format!("This realm is read only. {why}"));
                    } else if !self.realm.realm.arrange(node, how) {
                        self.message = Some(match how {
                            crate::services::realm::Arrange::Front
                            | crate::services::realm::Arrange::Forward => {
                                "That node is already in front.".to_owned()
                            }
                            _ => "That node is already at the back.".to_owned(),
                        });
                    }
                }
                None => self.message = Some("No node is chosen.".to_owned()),
            },
            RealmAction::ChooseFolder => self.choose_a_folder_for_a_node(),
            RealmAction::RestartNode => self.restart_a_realm_node(false),
            RealmAction::ResumeSession => self.restart_a_realm_node(true),
            RealmAction::StartWhatWasRunning => self.start_what_a_node_was_running(),
            RealmAction::Disconnect => {
                let Some(edge) = self.realm.in_hand.wire else { return };
                self.realm.realm.disconnect(edge);
                self.realm.in_hand.wire = None;
            }
            RealmAction::ShapeColour => match self.realm.chosen() {
                Some(node) => {
                    if let Err(problem) = self.open_the_colour_picker(node) {
                        self.message = Some(problem);
                    }
                }
                None => self.message = Some("No node is chosen.".to_owned()),
            },
            RealmAction::ShapeAlign(align) => {
                self.change_the_chosen_shape(|held| held.align = align)
            }
            RealmAction::ShapeVAlign(valign) => {
                self.change_the_chosen_shape(|held| held.valign = valign)
            }
            RealmAction::ShapeSize(step) => {
                self.change_the_chosen_shape(|held| held.size = step.apply(held.size))
            }
            RealmAction::CarryLines(on) => {
                let Some(edge) = self.realm.in_hand.wire else { return };
                let carrying = if on { Pipe::Lines } else { Pipe::Off };
                let ends = self
                    .realm
                    .realm
                    .edges
                    .iter()
                    .find(|other| other.id == edge)
                    .map(|other| other.from);
                match self.realm.realm.set_pipe(edge, carrying) {
                    Ok(()) => {
                        if let (Pipe::Lines, Some(from)) = (carrying, ends) {
                            // From here rather than from the beginning of the program's output, or
                            // turning a pipe on would empty one terminal's history into the other.
                            self.realm.live.follow_from_here(from);
                        }
                    }
                    Err(problem) => self.message = Some(problem),
                }
            }
        }
    }

    /// Put a node on the canvas and start whatever is behind it.
    /// Put a node of `kind` on the realm, asking first for what it holds when it holds a file: a name for a
    /// note, and the file itself for a picture, a sound or a video. `task-2202`.
    pub(crate) fn add_a_node_asking_what_it_holds(&mut self, kind: Kind, at: Pos2) {
        if let Some(why) = self.realm.realm.read_only_because() {
            self.message = Some(why.to_owned());
            return;
        }
        match kind {
            Kind::Note => self.ask_for_a_note(at),
            Kind::Image | Kind::Audio | Kind::Video => self.ask_for_a_file_node(kind, at),
            // `Add Shape` with no shape named is a rectangle, typed into at once. `task-2284`.
            Kind::Shape => {
                self.add_a_shape(ShapeKind::Rectangle, at);
            }
            _ => {
                self.add_a_realm_node(kind, at);
            }
        }
    }

    pub(crate) fn add_a_realm_node(&mut self, kind: Kind, at: Pos2) -> NodeId {
        let project = self.tree.root().to_path_buf();
        let id = self.realm.realm.add_node(kind, at, Some(&project));
        if kind == Kind::Terminal {
            if let Err(problem) = self.start_a_realm_terminal(id, false) {
                self.message = Some(problem);
            }
        }
        self.take_the_keyboard_for_the_realm();
        id
    }

    /// Ask which folder a Folder View node shows, and point it there.
    ///
    /// **The same `rfd` dialog `Open Folder` and the Database plugin's file picker already use.** It blocks
    /// inside a frame, which is what a native file dialog is on every platform and what the window already
    /// does for `Open File`.
    ///
    /// What it then does is `realm folder <node> root`, which already exists and already does the right
    /// thing: it writes the root, clears `expanded`, and **forgets** the live tree so it is built again
    /// from the node's own state on the next frame. So the pointer and the command line reach one
    /// function, which is `run_cli`'s rule, and no new state is invented. `task-1905`.
    fn choose_a_folder_for_a_node(&mut self) {
        let Some(node) = self.realm.chosen() else {
            self.message = Some("No node is chosen.".to_owned());
            return;
        };
        let Some(found) = self.realm.realm.node(node).cloned() else { return };
        let State::Folder(folder) = &found.state else {
            self.message = Some("That node is not a folder view.".to_owned());
            return;
        };
        // Start where the node already is. On a node whose root has been deleted since, that is the
        // folder above it rather than nowhere.
        let start = folder
            .root
            .clone()
            .filter(|root| root.is_dir())
            .or_else(|| {
                folder
                    .root
                    .as_ref()
                    .and_then(|root| root.parent().map(std::path::Path::to_path_buf))
            })
            .unwrap_or_else(|| self.tree.root().to_path_buf());
        let Some(chosen) = rfd::FileDialog::new()
            .set_title("Choose the folder this node shows")
            .set_directory(&start)
            .pick_folder()
        else {
            return;
        };
        self.point_a_folder_node_at(node, &chosen);
    }

    /// Point a folder node at a folder. The one place that happens, so the dialog and `realm folder root`
    /// cannot come apart.
    pub(crate) fn point_a_folder_node_at(&mut self, node: NodeId, root: &std::path::Path) {
        self.realm.realm.change(node, |state| {
            if let State::Folder(folder) = state {
                folder.root = Some(root.to_path_buf());
                folder.expanded.clear();
            }
        });
        // Forgotten rather than re-rooted, so the tree is built again from the node's own state on the
        // next frame — one place a node's tree comes from.
        self.realm.live.forget(node);
    }

    /// Start the chosen terminal node's program again.
    /// Start the program this node was left running, in the shell it already has.
    ///
    /// **Typed into the terminal rather than started as the node's command**, and that is the decision worth
    /// reading. The node is a shell — that is what it was — and replacing the shell with the program would
    /// throw away the shell somebody had, take the node's `command` away from what they configured, and leave
    /// nothing to come back to when the program ends. Typing it is exactly what the person did in the first
    /// place, so what they get is what they had.
    ///
    /// **And an agent gets `--continue`.** The conversation cannot be *resumed* by id, because the id has to be
    /// given to Claude when it starts and by the time somebody typed `claude` it was already running without
    /// one — see `services::realm::launch::continues_a_conversation`. `--continue` is Claude's own answer to
    /// *"the most recent conversation in this directory"*, which is a question it answers from its own records
    /// rather than one Unluminous answers from a file it wrote. `task-1907`.
    pub(crate) fn start_what_a_node_was_running(&mut self) {
        let Some(node) = self.realm.chosen() else {
            self.message = Some("No node is chosen.".to_owned());
            return;
        };
        let running = match self.realm.realm.node(node).map(|found| &found.state) {
            Some(State::Terminal(terminal)) => terminal.running.trim().to_owned(),
            _ => String::new(),
        };
        if running.is_empty() {
            self.message = Some("This node was not left running a program.".to_owned());
            return;
        }
        // **Refused while the program is still running**, which the Codex Sol review of this change asked for
        // and which is a real fault rather than tidiness: a node whose `claude` is running is a node whose
        // terminal is Claude's, so typing `claude --continue` into it types those words *at the agent* — and a
        // program that is not reading standard input leaves the line queued for whenever the shell comes back.
        // The offer is for a node that came back as a shell, so it is refused for one that did not.
        let at_a_prompt = self
            .realm
            .live
            .terminal(node)
            .and_then(unluminous_terminal::Session::foreground)
            .is_none_or(|program| crate::services::realm::launch::is_a_shell(&program));
        if !at_a_prompt {
            self.message = Some(format!("{running} is already running in this node."));
            return;
        }
        // A node whose terminal has gone is started first, so the program has a shell to be typed into.
        if !self.realm.live.has_a_terminal(node) {
            if let Err(problem) = self.start_a_realm_terminal(node, false) {
                self.message = Some(problem);
                return;
            }
        }
        let line = crate::services::realm::launch::continues_a_conversation(&running);
        // Remembered as something typed in, so its echo is not piped back out — the rule in
        // `services::realm::pipe`, which this needs exactly as much as `realm send` does.
        self.realm.live.typed_into(node, &line);
        if let Some(session) = self.realm.live.terminal(node) {
            session.send(format!("{line}\r").into_bytes());
        }
        // **The node goes on holding the program it has just been told to start.** Typing marks the node as
        // used, which ends the protection that stops a prompt clearing this field — and the program takes a
        // moment to start, so the very next reading a fraction of a second later saw a prompt and cleared it.
        // Measured on the released build: the offer answered *"Started sleep again"* and `space.conf` had no
        // `running` key a second afterwards, so the offer worked once and then forgot itself.
        //
        // Written here rather than waited for, because what is true is that this node was told to run this
        // program. The ordinary reading takes over from the next tick, and if the program failed to start the
        // tick after that clears it — which is the honest sequence rather than a sleep in a frame.
        self.realm.realm.change(node, |state| {
            if let State::Terminal(terminal) = state {
                terminal.running = running.clone();
            }
        });
        self.message = Some(format!("Started {running} again."));
    }

    fn restart_a_realm_node(&mut self, resume: bool) {
        let Some(node) = self.realm.chosen() else {
            self.message = Some("No node is chosen.".to_owned());
            return;
        };
        match self.start_a_realm_terminal(node, resume) {
            Ok(()) => self.message = Some("Started again.".to_owned()),
            Err(problem) => self.message = Some(problem),
        }
    }

    /// The world point in the middle of what is showing, which is where a node with no place of its
    /// own goes.
    /// Show the tab that is showing on the realm that is showing too, as a node of its own, in the middle of what
    /// the canvas shows. `task-2270`: *"Right click on tab -> send to realm so the file gets added as a new node
    /// in the current open realm."*
    ///
    /// **The tab stays open where it is** (`task-2320`: *"When I send a file or browser to realm, it should
    /// stay open in the file editor, and also show up in the realm."*). A rendered tab becomes a browser node on
    /// the same address, and a picture, a sound or a video becomes the node that shows it. A text file becomes a
    /// File Editor node showing the same document, see `app::twins`. A tab with no file, or a notebook, still
    /// moves onto the node, because there is nothing to show twice. The Realm panel is shown if it was put away.
    pub(crate) fn send_the_tab_to_the_realm(&mut self) -> Result<NodeId, String> {
        if !self.realm_is_on() {
            return Err(
                "The Realm plugin is switched off: switch it on in Settings -> Plugins.".to_owned()
            );
        }
        if let Some(why) = self.realm.realm.read_only_because() {
            return Err(why.to_owned());
        }
        let index = self.files.active_index();
        if self.files.home_of(index).node().is_some() {
            return Err("This tab is already on the realm.".to_owned());
        }
        let file = self.files.at(index);
        if file.plugin.is_some() {
            return Err("A plugin's own tab cannot be put on the realm.".to_owned());
        }
        let address = file.browser.as_ref().map(|tab| tab.current_url().to_owned());
        let media =
            file.path().and_then(|path| match crate::app::realm_nodes::kind_for_a_file(path) {
                Some(kind @ (Kind::Image | Kind::Audio | Kind::Video)) => {
                    Some((kind, path.to_path_buf()))
                }
                _ => None,
            });
        self.show_a_panel(dock::Panel::Realm, true);
        let at = self.middle_of_the_canvas();
        let second_view = self.may_have_a_second_view(index);
        let node = if let Some(address) = address {
            self.a_browser_node_for(&address, at)?
        } else if let Some((kind, path)) = media {
            self.add_a_file_node(kind, &path, at)?
        } else if second_view {
            let node = self.add_a_realm_node(Kind::Editor, at);
            self.put_a_second_view_on_a_node(index, node);
            self.remember_a_nodes_tabs(node);
            node
        } else {
            let node = self.add_a_realm_node(Kind::Editor, at);
            self.files.drag_tab_to_node(index, node, 0);
            self.remember_a_nodes_tabs(node);
            node
        };
        self.fit_a_sent_node_into_the_view(node);
        self.focus = Focus::Realm;
        self.realm.realm.choose(Some(node));
        Ok(node)
    }

    /// Size a node that was just sent to the canvas to what the canvas shows, and centre it there.
    ///
    /// `task-2320`: a browser tab sent to the Realm arrived as a 900 by 620 point node with its top left corner
    /// near the middle of the view, so at the canvas's usual size most of the page was off the canvas and the
    /// node read as drawn wrongly. It keeps its own size when that fits, and is never made smaller than its
    /// kind allows. Nothing happens while the canvas has not been laid out yet.
    /// @param node - the node that was just made
    pub(crate) fn fit_a_sent_node_into_the_view(&mut self, node: NodeId) {
        let body = self.realm.body;
        let Some(found) = self.realm.realm.node(node) else { return };
        if body.width() < 2.0 || body.height() < 2.0 {
            return;
        }
        let camera = self.realm.realm.camera;
        let seen = egui::Rect::from_two_pos(
            camera.to_world(body.min, body.min),
            camera.to_world(body.min, body.max),
        );
        let smallest = found.kind().smallest();
        let size = Vec2::new(
            found.rect().width().min(seen.width() * 0.9).max(smallest.x),
            found.rect().height().min(seen.height() * 0.9).max(smallest.y),
        );
        let rect = egui::Rect::from_center_size(seen.center(), size);
        self.realm.realm.place_node(node, rect);
    }

    /// A browser node at `at`, on `address` unless it is the empty page a new tab starts on.
    /// @param address - the page
    /// @param at - the node's top left corner, in world points
    pub(crate) fn a_browser_node_for(&mut self, address: &str, at: Pos2) -> Result<NodeId, String> {
        let node = self.add_a_realm_node(Kind::Browser, at);
        if address != crate::services::browser::BLANK {
            self.open_a_realm_browser(node, address)?;
        }
        Ok(node)
    }

    pub(crate) fn middle_of_the_canvas(&self) -> Pos2 {
        let body = self.realm.body;
        if body.width() < 2.0 {
            return Pos2::ZERO;
        }
        let camera = self.realm.realm.camera;
        let middle = camera.to_world(body.min, body.center());
        // The top left corner rather than the middle, because that is what a node's place is.
        middle - Vec2::new(160.0, 120.0)
    }

    /// What the realm bar asked for.
    fn act_on_the_view_bar(&mut self, outcome: crate::components::realm::BarOutcome) {
        if let Some(path) = outcome.show {
            let _ = self.open_a_realm(&path);
        }
        if outcome.add {
            self.run_a_realm_action(RealmAction::NewRealm);
        }
        if let Some((at, id)) = outcome.menu {
            self.realm.in_hand.view = Some(id);
            self.realm.menu = Some((at, Menu::View));
        }
        // **About the middle of the pane**, because a button has no pointer — which is the same choice
        // `step_the_zoom_of` already makes for the keys. `task-1905`.
        if outcome.zoom != 0 {
            let body = self.realm.body;
            let wanted = self.aimed_zoom() * 1.1_f32.powi(outcome.zoom);
            self.aim_the_zoom_at(wanted, body.center());
        }
        if outcome.manage {
            self.run_a_realm_action(RealmAction::Manage);
        }
        self.realm.recent_anchor = outcome.files_chip.unwrap_or(Rect::ZERO);
        if outcome.files {
            self.realm.recent = match self.realm.recent {
                Some(_) => None,
                None => Some(crate::components::realm::recent::State::default()),
            };
        }
        if outcome.reset_zoom {
            let body = self.realm.body;
            self.aim_the_zoom_at(1.0, body.center());
        }
    }

    // ------------------------------------------------------------------------------- keyboard

    /// The keys the canvas takes, read before any pane is drawn.
    ///
    /// The same place and the same reason as `route_the_explorer_keys`: a key that meant two things at
    /// once would be worse than one that meant neither, so whichever surface has the keyboard reads
    /// its own keys before anything else reads the frame. A terminal node reads none of them - its
    /// grid takes every key it is given, which is what a terminal is - so this is about a **folder**
    /// node's own cursor, and about `Escape`.
    pub(crate) fn route_the_realm_keys(
        &mut self,
        ui: &egui::Ui,
    ) -> Option<crate::app::actions::Action> {
        if !matches!(self.focus, Focus::Realm) || !self.the_canvas_is_drawn() {
            return None;
        }
        if crate::app::a_modal_has_the_keyboard(ui.ctx())
            || crate::app::text_box_has_the_keyboard(ui.ctx())
        {
            return None;
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.focus = Focus::Editor;
            return None;
        }
        let node = self.realm.chosen()?;
        let found = self.realm.realm.node(node)?.clone();
        // **Enter or F2 on a chosen shape starts typing in it**, which is the double click from the keyboard.
        if found.kind() == Kind::Shape {
            let start = ui.input(|input| {
                input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::F2)
            });
            if start {
                if let Err(problem) = self.start_typing_in_a_shape(node) {
                    self.message = Some(problem);
                }
            }
            return None;
        }
        if found.kind() != Kind::Folder {
            return None;
        }
        let key = ui.input(|input| {
            [
                egui::Key::ArrowDown,
                egui::Key::ArrowUp,
                egui::Key::ArrowRight,
                egui::Key::ArrowLeft,
                egui::Key::Enter,
                egui::Key::Delete,
            ]
            .into_iter()
            .find(|key| input.key_pressed(*key))
        })?;
        match key {
            egui::Key::ArrowDown => self.step_a_folder_nodes_cursor(node, 1),
            egui::Key::ArrowUp => self.step_a_folder_nodes_cursor(node, -1),
            egui::Key::ArrowRight => self.open_a_folder_nodes_row(node, true),
            egui::Key::ArrowLeft => self.open_a_folder_nodes_row(node, false),
            egui::Key::Enter => {
                let path = self.realm.live.tree_selection(node)?.to_path_buf();
                match path.is_dir() {
                    true => {
                        if let Some(tree) = self.realm.live.tree_mut(node) {
                            tree.toggle(&path);
                        }
                        self.remember_a_folder_nodes_open_folders(node);
                    }
                    false => {
                        let _ = self.open_path_permanently(&path);
                    }
                }
            }
            egui::Key::Delete => {
                return self
                    .realm
                    .live
                    .tree_selection(node)
                    .map(|path| crate::app::actions::Action::DeletePath(path.to_path_buf()));
            }
            _ => {}
        }
        None
    }

    /// Move a folder node's own cursor down or up its rows.
    fn step_a_folder_nodes_cursor(&mut self, node: NodeId, step: isize) {
        let Some(tree) = self.realm.live.tree(node) else { return };
        let rows: Vec<std::path::PathBuf> =
            tree.rows().iter().map(|row| row.entry.path.clone()).collect();
        if rows.is_empty() {
            return;
        }
        let at = self
            .realm
            .live
            .tree_selection(node)
            .and_then(|path| rows.iter().position(|row| row == path))
            .map(|at| (at as isize + step).clamp(0, rows.len() as isize - 1) as usize)
            .unwrap_or(if step > 0 { 0 } else { rows.len() - 1 });
        let chosen = rows[at].clone();
        self.realm.live.select_in_tree(node, Some(chosen));
    }

    /// `Right` opens the folder the cursor is on; `Left` shuts it, or steps to the folder above.
    fn open_a_folder_nodes_row(&mut self, node: NodeId, open: bool) {
        let Some(path) = self.realm.live.tree_selection(node).map(std::path::Path::to_path_buf)
        else {
            return;
        };
        let Some(tree) = self.realm.live.tree(node) else { return };
        let root = tree.root().to_path_buf();
        let showing = tree.find(&path).map(|entry| entry.expanded).unwrap_or(false);
        if path.is_dir() && showing != open {
            if let Some(tree) = self.realm.live.tree_mut(node) {
                tree.toggle(&path);
            }
            self.remember_a_folder_nodes_open_folders(node);
            return;
        }
        if !open {
            if let Some(folder) = path.parent() {
                if folder.starts_with(&root) && folder != root {
                    self.realm.live.select_in_tree(node, Some(folder.to_path_buf()));
                }
            }
        }
    }

    /// The rows the realm manager draws: every realm file in this project.
    ///
    /// Built here rather than in the component, because a component draws and does not reach into the
    /// window's state — the rule `explorer::Decoration` states and `manager::Row` follows. The open realm is
    /// counted from memory and every other one from the counts taken when the list was walked.
    fn rows_for_the_realm_manager(&self) -> Vec<crate::components::realm::manager::Row> {
        self.realm
            .files
            .iter()
            .map(|path| {
                let showing = *path == self.realm.realm.path;
                let (nodes, connections) = match showing {
                    true => (self.realm.realm.nodes.len(), self.realm.realm.edges.len()),
                    false => self.realm.counts.get(path).copied().unwrap_or((0, 0)),
                };
                crate::components::realm::manager::Row {
                    id: path.clone(),
                    name: crate::services::realm::title_of(path),
                    nodes,
                    connections,
                    showing,
                }
            })
            .collect()
    }

    /// Draw the realm manager, when it is open.
    pub(crate) fn show_the_realm_manager(&mut self, ui: &mut egui::Ui) {
        let Some(mut state) = self.realm.managing.take() else { return };
        let rows = self.rows_for_the_realm_manager();
        let outcome = crate::components::realm::manager::show(ui.ctx(), &mut state, &rows);
        if let Some(path) = outcome.show {
            let _ = self.open_a_realm(&path);
        }
        if outcome.add {
            self.run_a_realm_action(RealmAction::NewRealm);
        }
        // **Another project is another window**, which is §3.2's answer: a canvas names its own project's
        // files, so opening one here would be a canvas of nodes pointing somewhere else. `Action::OpenFolder`
        // is the same native dialog and the same `launcher::open_window` every other route uses.
        if outcome.open_a_project {
            let ctx = ui.ctx().clone();
            self.run_action(crate::app::actions::Action::OpenFolder, &ctx);
        }
        if let Some((at, view)) = outcome.menu {
            self.realm.in_hand.view = Some(view);
            self.realm.menu = Some((at, Menu::View));
        }
        if !outcome.closed {
            self.realm.managing = Some(state);
        }
    }

    /// The rows the folder dropdown lists: every realm file, newest first, with whether each is a tab.
    pub(crate) fn rows_for_the_realm_files(&self) -> Vec<crate::components::realm::recent::Row> {
        let tabs = self.open_realm_tabs();
        let open = &self.realm.realm.path;
        self.realms_by_recency()
            .into_iter()
            .map(|(path, written)| {
                let showing = path == *open;
                let nodes = match showing {
                    true => self.realm.realm.nodes.len(),
                    false => self.realm.counts.get(&path).map(|(nodes, _)| *nodes).unwrap_or(0),
                };
                let folder = match path.parent().map(crate::services::realm::slashed) {
                    Some(folder) if !folder.is_empty() => folder,
                    _ => "the project".to_owned(),
                };
                crate::components::realm::recent::Row {
                    name: crate::services::realm::title_of(&path),
                    folder,
                    written,
                    nodes,
                    tab: tabs.contains(&path),
                    showing,
                    id: path,
                }
            })
            .collect()
    }

    /// Draw the realm bar's folder dropdown, when it is open (`task-2293`).
    pub(crate) fn show_the_realm_files(&mut self, ui: &mut egui::Ui) {
        let Some(mut state) = self.realm.recent.take() else { return };
        // Only while the canvas is drawn: the chip it hangs from is on the canvas's own bar.
        if !self.the_canvas_is_drawn() || self.realm.recent_anchor == Rect::ZERO {
            return;
        }
        let rows = self.rows_for_the_realm_files();
        let outcome = crate::components::realm::recent::show(
            ui.ctx(),
            self.realm.recent_anchor,
            &mut state,
            &rows,
            // The clock a test's window holds still (`task-2364`), the real one everywhere else.
            std::time::UNIX_EPOCH
                + std::time::Duration::from_secs(
                    crate::services::agent_tasks::clock::seconds_for_drawing(),
                ),
        );
        if let Some(path) = outcome.open {
            if self.open_a_realm(&path).is_ok() {
                self.focus = Focus::Realm;
            }
        }
        if outcome.new_realm {
            self.run_a_realm_action(RealmAction::NewRealm);
        }
        if outcome.manage {
            self.run_a_realm_action(RealmAction::Manage);
        }
        if !outcome.closed {
            self.realm.recent = Some(state);
        }
    }

    /// Draw the add modal, when it is open.
    pub(crate) fn show_the_realm_modal(&mut self, ui: &mut egui::Ui) {
        let Some(mut state) = self.realm.adding.take() else { return };
        let outcome = add_modal::show(ui.ctx(), &mut state);
        if let Some(kind) = outcome.chose {
            self.add_a_node_asking_what_it_holds(kind, state.at);
        }
        // **A shape chosen in the flyout goes where the dialog was opened for, chosen and typed into.**
        if let Some(shape) = outcome.shape {
            match self.realm.realm.read_only_because() {
                Some(why) => self.message = Some(why.to_owned()),
                None => {
                    self.add_a_shape(shape, state.at);
                }
            }
        }
        if !outcome.closed {
            self.realm.adding = Some(state);
        }
    }

    /// Draw whichever of the canvas's three right click menus is open, and answer what was chosen.
    pub(crate) fn show_the_realm_menu(
        &mut self,
        ui: &mut egui::Ui,
    ) -> Option<crate::app::actions::Action> {
        let (at, which) = self.realm.menu?;
        self.realm.menu_was_at = Some(at);
        let state = self.menu_state();
        let mut entries = match which {
            Menu::Node => crate::app::actions::realm_node_menu(&state),
            Menu::Wire => crate::app::actions::realm_wire_menu(&state),
            Menu::View => crate::app::actions::realm_view_menu(&state),
        };
        crate::services::keymap::apply_entries(&mut entries, &self.keymap);
        let name = match which {
            Menu::Node => "realm-node",
            Menu::Wire => "realm-wire",
            Menu::View => "realm-view",
        };
        let outcome = crate::components::context_menu::show(ui, name, at, &entries);
        if outcome.close {
            self.realm.menu = None;
        }
        outcome.chosen
    }
}

/// The command that drives a node of `kind`, written out with the ids filled in.
///
/// **Naming the command is the point of `realm here`.** `task-1695` measured a model handed a node id and
/// left to work out which of twenty-three `realm` verbs applies to a browser: it reached for `bash`. One
/// handed the command line writes the command line. So this is a worked example rather than a verb name,
/// and `--from` is in it, because a command from a node that leaves it out is a command that reaches
/// everything and teaches the wrong habit.
pub(crate) fn drives(kind: Kind, node: NodeId, from: NodeId) -> String {
    match kind {
        Kind::Terminal => format!("realm send {node} <text> --from {from}"),
        Kind::Browser => format!("realm browser {node} go --url <address> --from {from}"),
        Kind::Folder => format!("realm folder {node} rows --from {from}"),
        Kind::Editor => format!("realm editor {node} <path> --from {from}"),
        // Neither takes a command of its own: what an agent does with a chat node beside it is read it,
        // and the board answers to `plugins run agent-tasks`, which is not about the canvas at all.
        Kind::Chat => format!("realm view --json  # node {node} is an agent, from {from}"),
        Kind::Tasks => format!("plugins run agent-tasks board  # node {node}, from {from}"),
        Kind::Image => format!("realm view --json  # node {node} shows a picture, from {from}"),
        Kind::Audio | Kind::Video => format!("realm play {node} --from {from}"),
        Kind::Note => format!("realm note view {node} preview --from {from}"),
        Kind::Shape => {
            format!("realm shape {node} text <words>  # a whiteboard shape, from {from}")
        }
        Kind::Unknown => {
            format!("realm info  # node {node} is a kind this Unluminous does not know")
        }
    }
}

/// How much bigger or smaller than its usual size a node draws what it holds.
///
/// The three kinds with no point size of their own keep a multiplier, and they keep it in three places -
/// so this is the one function that answers for all of them rather than a `match` at every caller.
/// A kind that walks a point size instead answers 1.0, which is what "not scaled" means for it.
pub(crate) fn node_zoom_of(node: &Node) -> f32 {
    match &node.state {
        State::Folder(folder) => folder.zoom,
        State::Chat(chat) => chat.zoom,
        State::Tasks(tasks) => tasks.zoom,
        _ => 1.0,
    }
}

/// Put one there. A kind that has none is left alone, which is what makes this safe to call on any state.
pub(crate) fn set_node_zoom(state: &mut State, zoom: f32) {
    match state {
        State::Folder(folder) => folder.zoom = zoom,
        State::Chat(chat) => chat.zoom = zoom,
        State::Tasks(tasks) => tasks.zoom = zoom,
        _ => {}
    }
}

/// Where a tab that lives on a node is put when its node has gone.
///
/// Nothing calls this today: [`UnluminousApp::close_a_realm_node`] closes the tab, which writes it
/// first. It is here as the answer a later change would otherwise have to invent — a tab left with a
/// `Home::Node` naming a node that is not there.
pub fn rehome(file: &mut OpenFile) {
    if file.home.node().is_some() {
        file.home = Home::Pane(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project of its own for each test, so `UnluminousApp::new` has somewhere real to root a
    /// canvas in — no window, no graphics device, just the state a frame would otherwise hold.
    fn a_window(name: &str) -> UnluminousApp {
        let folder = std::env::temp_dir().join(format!("unluminous-realm-test-{name}"));
        let _ = std::fs::create_dir_all(&folder);
        UnluminousApp::new(&folder)
    }

    #[test]
    fn what_an_agent_is_told_to_run_a_command_with_names_the_kind_and_both_nodes() {
        assert_eq!(drives(Kind::Terminal, 2, 1), "realm send 2 <text> --from 1");
        assert_eq!(drives(Kind::Browser, 2, 1), "realm browser 2 go --url <address> --from 1");
        assert_eq!(drives(Kind::Folder, 2, 1), "realm folder 2 rows --from 1");
        assert_eq!(drives(Kind::Editor, 2, 1), "realm editor 2 <path> --from 1");
        // Neither a chat node nor a tasks node takes a command of its own — reading the first and
        // asking the board for the second are the whole of it.
        assert!(drives(Kind::Chat, 2, 1).contains("realm view"));
        assert!(drives(Kind::Tasks, 2, 1).contains("plugins run agent-tasks"));
    }

    fn a_node(kind: Kind) -> Node {
        Node::new(1, kind, Pos2::ZERO, None)
    }

    #[test]
    fn only_the_three_kinds_with_no_point_size_of_their_own_keep_a_multiplier() {
        let mut folder = a_node(Kind::Folder);
        assert_eq!(node_zoom_of(&folder), 1.0, "nothing set yet");
        set_node_zoom(&mut folder.state, 1.5);
        assert_eq!(node_zoom_of(&folder), 1.5);

        let mut chat = a_node(Kind::Chat);
        set_node_zoom(&mut chat.state, 2.0);
        assert_eq!(node_zoom_of(&chat), 2.0);

        let mut tasks = a_node(Kind::Tasks);
        set_node_zoom(&mut tasks.state, 0.5);
        assert_eq!(node_zoom_of(&tasks), 0.5);

        // A terminal and a browser and an editor all walk a point size of their own instead, so a
        // kind with none is left exactly alone — "not scaled" reads as 1.0 and nothing else changes.
        let mut terminal = a_node(Kind::Terminal);
        assert_eq!(node_zoom_of(&terminal), 1.0);
        set_node_zoom(&mut terminal.state, 3.0);
        assert_eq!(node_zoom_of(&terminal), 1.0, "there was nowhere for it to go");
    }

    #[test]
    fn a_tab_on_a_node_that_has_gone_moves_back_into_the_first_pane() {
        let mut file = OpenFile::new(unluminous_core::Document::new());
        file.home = Home::Node(7);
        rehome(&mut file);
        assert_eq!(file.home, Home::Pane(0));

        // A tab already in a pane is left exactly where it was.
        file.home = Home::Pane(3);
        rehome(&mut file);
        assert_eq!(file.home, Home::Pane(3));
    }

    #[test]
    fn a_wire_refuses_to_connect_a_node_to_itself() {
        let mut app = a_window("self-wire");
        let node = app.new_detached_realm_node(Kind::Terminal, Pos2::ZERO);
        app.land_the_wire(node, None, node, None, Pipe::Off);
        assert_eq!(app.message.as_deref(), Some("A node cannot be wired to itself."));
    }

    #[test]
    fn a_wire_between_two_real_nodes_connects_them_once() {
        let mut app = a_window("wire-once");
        let terminal = app.new_detached_realm_node(Kind::Terminal, Pos2::new(0.0, 0.0));
        let editor = app.new_detached_realm_node(Kind::Editor, Pos2::new(400.0, 0.0));

        app.land_the_wire(editor, None, terminal, None, Pipe::Off);
        assert_eq!(app.message.as_deref(), Some("Connected."));

        // Wiring the same two nodes the same way round again is refused rather than duplicated.
        app.land_the_wire(editor, None, terminal, None, Pipe::Off);
        assert_eq!(app.message.as_deref(), Some("Those two are already wired that way round."));
    }

    #[test]
    fn a_wire_to_a_node_that_is_not_there_says_so() {
        let mut app = a_window("wire-nowhere");
        let terminal = app.new_detached_realm_node(Kind::Terminal, Pos2::ZERO);
        app.land_the_wire(terminal, None, 999_999, None, Pipe::Off);
        assert_eq!(app.message.as_deref(), Some("There is no node 999999."));
    }

    fn terminal_running(app: &UnluminousApp, node: NodeId) -> String {
        match app.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Terminal(terminal)) => terminal.running.clone(),
            _ => String::new(),
        }
    }

    /// A detached session has no real pseudoconsole behind it, so `Session::foreground` always
    /// answers nothing — which is exactly the shape a restored node's *first* reading has, before
    /// anybody has touched it. What is under test is the guard around that answer, not the answer
    /// itself.
    #[test]
    fn a_restored_programs_name_survives_until_the_node_is_used_and_then_clears() {
        let mut app = a_window("terminal-restore-protection");
        let node = app.new_detached_realm_node(Kind::Terminal, Pos2::ZERO);
        // What the canvas file said was running before the node had been read even once.
        app.realm.realm.change(node, |state| {
            if let State::Terminal(terminal) = state {
                terminal.running = "sleep".to_owned();
            }
        });

        app.note_what_a_node_is_running(node);
        assert_eq!(
            terminal_running(&app, node),
            "sleep",
            "an untouched node keeps what the file said, even though this session reports nothing"
        );

        app.realm.live.typed_into(node, "anything");
        app.note_what_a_node_is_running(node);
        assert_eq!(
            terminal_running(&app, node),
            "",
            "the node has been used now, so an idle prompt really does clear it"
        );
    }

    /// A page that has been clicked through to somewhere else is written down at the address it
    /// really is, not the one the node was sent to originally.
    #[test]
    fn a_browser_nodes_written_down_address_follows_where_the_page_really_is() {
        let mut app = a_window("browser-follows-the-page");
        let node = app.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        let tab = app
            .new_detached_realm_page(node, "https://example.com/")
            .expect("a detached tab needs no native view");
        app.arrived_at_for_tests(tab, "https://example.com/moved".to_owned());

        app.note_where_a_node_is_browsing(node);

        let held = match app.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Browser(browser)) => browser.url.clone(),
            _ => String::new(),
        };
        assert_eq!(held, "https://example.com/moved");
    }

    /// `task-2203`: where a node's page had been is written down, and a canvas opened again has a `Back`.
    #[test]
    fn a_browser_nodes_history_is_written_down_and_comes_back() {
        let mut app = a_window("browser-history-comes-back");
        let node = app.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        let tab = app.new_detached_realm_page(node, "https://example.com/").expect("a tab");
        app.arrived_at_for_tests(tab, "https://example.com/".to_owned());
        app.arrived_at_for_tests(tab, "https://example.com/second".to_owned());
        app.note_where_a_node_is_browsing(node);
        let (history, position) = match app.realm.realm.node(node).map(|node| &node.state) {
            Some(State::Browser(browser)) => (browser.history.clone(), browser.position),
            _ => (Vec::new(), 0),
        };
        assert_eq!(history, ["https://example.com/", "https://example.com/second"]);
        assert_eq!(position, 1);
        // The sidecar holds it, and a canvas read back with that sidecar opens the node with somewhere to go.
        let root = app.tree.root().to_path_buf();
        let sidecar = crate::services::realm::store::write_the_sidecar(&app.realm.realm, &root);
        assert!(sidecar.contains(".history.1 = https://example.com/second"), "{sidecar}");
        let mut again = a_window("browser-history-comes-back-again");
        let back = again.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        again.realm.realm.change(back, |state| {
            if let State::Browser(browser) = state {
                browser.url = "https://example.com/second".to_owned();
                browser.history = history.clone();
                browser.position = 1;
            }
        });
        again.open_the_canvass_browsers();
        let tab = again.realm.live.browser(back).expect("the node has its page again");
        assert!(tab.can_go_back(), "and a Back that works");
        assert_eq!(tab.step(true).map(|(_, url)| url), Some("https://example.com/".to_owned()));
    }

    /// `task-2203`: a node shows one element of the page it was pinned on, and the whole of any other page.
    #[test]
    fn a_pin_belongs_to_the_page_it_was_made_on_and_can_be_taken_away() {
        let mut app = a_window("browser-pin");
        let node = app.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        let tab = app.new_detached_realm_page(node, "https://example.com/prices").expect("a tab");
        assert!(app.pin_a_realm_browser(node, "  ").is_err(), "a selector is needed");
        app.pin_a_realm_browser(node, "main > table").expect("pinned");
        let pin = app.a_nodes_pin(node).expect("it applies to the page it is on");
        assert_eq!(pin.selector, "main > table");
        assert_eq!(pin.url, "https://example.com/prices");
        // A link followed out of it shows the whole of the next page, and coming back shows the element.
        app.arrived_at_for_tests(tab, "https://example.com/elsewhere".to_owned());
        assert!(app.a_nodes_pin(node).is_none());
        app.arrived_at_for_tests(tab, "https://example.com/prices#total".to_owned());
        assert!(app.a_nodes_pin(node).is_some(), "the fragment is not part of the page");
        // A local page's address carries a tab id that is new every run, and the pin still applies.
        let local = crate::services::realm::node::Pin {
            url: "unluminous://tab-3/site/index.html".to_owned(),
            selector: "#chart".to_owned(),
        };
        assert!(local.applies_to("unluminous://tab-2/site/index.html"));
        assert!(local.applies_to("http://unluminous.tab-9/site/index.html#top"));
        assert!(!local.applies_to("unluminous://tab-3/site/other.html"));
        // It is in the realm file, beside the address.
        let root = app.tree.root().to_path_buf();
        let file = crate::services::realm::store::write(&app.realm.realm, &root);
        assert!(file.contains(".pin = main > table"), "{file}");
        app.unpin_a_realm_browser(node).expect("unpinned");
        assert!(app.a_nodes_pin(node).is_none());
        assert!(app.unpin_a_realm_browser(node).is_err(), "there is nothing left to take away");
    }

    /// `task-2203`: the picker asked for on a node whose page is not the one the view shows waits for it.
    #[test]
    fn a_pick_asked_for_on_a_page_that_is_not_showing_waits_for_it() {
        let mut app = a_window("browser-pick-waits");
        let node = app.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        assert!(
            app.pick_in_a_realm_browser(node, None).is_err(),
            "a node with no page has nothing to pick"
        );
        let tab = app.new_detached_realm_page(node, "https://example.com/").expect("a tab");
        app.act_on_browser_events(vec![crate::services::browser::BrowserEvent::PickAsked {
            id: tab,
            at: Some((10.0, 20.0)),
        }]);
        assert_eq!(app.pick_when_showing, Some((node, Some((10.0, 20.0)))));
        assert_eq!(
            app.realm.realm.chosen,
            Some(node),
            "the node is chosen so the view moves to it"
        );
    }

    /// `task-2336`: a node's page that posts its modifier wheel or zoom keys zooms that node's page, one step a
    /// message, and a reset puts it back at its own size, whatever the canvas's camera is.
    #[test]
    fn a_zoom_asked_for_by_a_nodes_page_steps_that_nodes_page() {
        use crate::services::browser::BrowserEvent;
        let mut app = a_window("browser-zoom-asked");
        let node = app.new_detached_realm_node(Kind::Browser, Pos2::ZERO);
        let tab = app.new_detached_realm_page(node, "https://example.com/").expect("a tab");
        app.realm.realm.camera.zoom = 0.5;
        app.act_on_browser_events(vec![BrowserEvent::ZoomAsked { id: tab, steps: 1 }]);
        let once = app.realm.live.page_zoom_of(node);
        assert!(once > 1.0, "one step in: {once}");
        app.act_on_browser_events(vec![
            BrowserEvent::ZoomAsked { id: tab, steps: 1 },
            BrowserEvent::ZoomAsked { id: tab, steps: -1 },
        ]);
        assert!((app.realm.live.page_zoom_of(node) - once).abs() < 0.001, "in and out again");
        app.act_on_browser_events(vec![BrowserEvent::ZoomAsked { id: tab, steps: -1 }]);
        app.act_on_browser_events(vec![BrowserEvent::ZoomAsked { id: tab, steps: -1 }]);
        assert!(app.realm.live.page_zoom_of(node) < 1.0, "out past its own size");
        app.act_on_browser_events(vec![BrowserEvent::ZoomAsked { id: tab, steps: 0 }]);
        assert_eq!(app.realm.live.page_zoom_of(node), 1.0, "a reset is its own size");
        assert_eq!(app.realm.realm.camera.zoom, 0.5, "the canvas did not move");
    }
}
