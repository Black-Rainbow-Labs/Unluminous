//! The file explorer down the left of the window.
//!
//! The tree itself lives in `file_tree.rs`; this draws it. It has a heading naming the project, a
//! button that hides the panel, a box that filters the file list, a small coloured square in front of
//! each file saying what kind it is, the open file shown as a filled pill with an amber dot when it
//! has unsaved changes, and a footer counting the files.
//!
//! The heading is the project folder's row: it has no row of its own in the tree, so a right click
//! on the name opens the same menu a folder row does. That is `task-1673`, which also asked for the
//! plus button beside it to go — it meant `New file` and asked the window to save.
//!
//! ## Following the tab
//!
//! `task-1664` asks that the tree agree with the tabs: the file that is showing is selected here, and
//! the list is scrolled far enough for the row to be seen. The pill was already drawn; what the panel
//! does now is scroll to it, when the window says to by passing `reveal`.
//!
//! It scrolls with `scroll_to_rect(row, None)`, and the `None` is the point of it: that means *scroll
//! by the least amount that brings this rectangle into view*, so a row that is already visible does
//! not move and the tree does not jump every time you switch tabs. A row that is **off** the screen is
//! put half way down the panel with `Align::Center` (`task-2313`), so the folder the file is in can be
//! seen above and below it; `reveal_alignment` is that rule. `Go to File` and `Find in Files` scroll
//! their own lists with the least scrolling.
//!
//! Opening out the folders above the row is the window's half, because it is the tree that changes
//! rather than the drawing. See `UnluminousApp::follow_the_open_file`.
//!
//! ## The selection, and the ring round it
//!
//! `task-1681` gave the explorer a cursor of its own, because `Delete` cannot mean "throw this file
//! away" while the editing area has the keys. Two marks, not one: the file that is **showing** keeps
//! its filled pill, and the row the explorer's own cursor is on gains a one point ring — drawn only
//! while the explorer has the keyboard, so there is never a doubt about where a key press is going.
//! A row that is both is a pill with a ring, which is what clicking a file looks like.
//!
//! That is what the paragraph above has always said, and until `task-1693` it was not what the code
//! did: both marks filled the same `SELECTED_ROW` pill, so a right click on a second file left two
//! rows looking equally open — and the cursor's pill stayed after its tab was closed, because a
//! cursor is a different thing from an open file and is not supposed to move when a tab goes. **The
//! pill means the file that is showing and nothing else.** The cursor gets the quiet `CONTROL` fill
//! the hover already uses, plus the ring while the explorer has the keyboard, so the two marks are
//! two appearances rather than one.
//!
//! ## Dragging
//!
//! A row can be carried onto a folder, which is the reference editor's Move refactoring under the gesture a
//! person reaches for. The component **reports and decides nothing**, which is the rule every
//! component here follows and is the shape `task-1673` gave the tab drag: it collects the rectangle
//! of every row it draws, works out which one the pointer is over once the list is drawn, and says
//! what was dropped where. `UnluminousApp::move_path` does the rest.
//!
//! Three drops are refused by simply not offering a target — a folder into itself or into anything
//! under it, a path into the folder it is already in, and anything outside the panel, the last so a
//! drag can be thought better of.
//!
//! ## The empty space below the rows
//!
//! It is the project folder, which is the answer the heading already gives: a right click there
//! opens the same menu a folder row opens, so a file or a folder can be made from anywhere in the
//! panel rather than only from a row that happens to be in the right place. `task-1693` asks for it,
//! and asks that the entries which are about a particular file be **greyed out** rather than taken
//! away — which the window does, through `actions::Aim`. The interaction is added after the rows, so
//! a row that is there always wins the point.

use std::path::{Path, PathBuf};

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

use crate::components::controls::TextBoxes;
use crate::components::controls::WithHint as _;
use crate::services::file_kind::Refusal;
use crate::services::file_tree::FileTree;
use crate::theme::crisp::CrispPainter;
use crate::theme::{color, file_marker, icon, size};

/// What a row shows besides its name: the colour git wants it in, and the icon its plugin gives it.
///
/// A component draws and does not reach into the window's state, so it is handed one of these for
/// each row rather than being given the plugins and the repository to look in.
#[derive(Default, Clone)]
pub struct Decoration {
    /// The colour git wants the name in, when git has something to say about the file.
    pub tint: Option<egui::Color32>,
    /// The picture the file's plugin puts in front of it, in place of the coloured square.
    pub icon: Option<egui::TextureHandle>,
}

/// Where this tree is being drawn.
///
/// `task-1904` puts the folder panel on the canvas as a **Folder View node**, and the ticket asks for
/// the "exact same style and functionality". So this is one component with one argument rather than a
/// second tree: everything about a row - the icons, the disclosure marks, the right click menu, the
/// drag that moves a file, the keyboard - is the same code, and what changes is only the furniture
/// that belongs to a *panel*.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Host {
    /// The window's own panel: the heading strip that is also the dock handle, the project's row, and
    /// the button that puts the panel away.
    #[default]
    Panel,
    /// A node on the canvas, which has a header of its own to be moved and closed by, so none of that
    /// furniture is drawn.
    Node,
}

/// What the window tells the explorer about itself.
///
/// A struct rather than six more arguments, because the list had reached the length at which a
/// caller starts passing them in the wrong order.
#[derive(Debug, Clone, Copy, Default)]
pub struct View<'a> {
    /// The file showing in the pane with the keyboard, drawn as a filled pill.
    pub current: Option<&'a Path>,
    /// The row the explorer's own cursor is on.
    pub selected: Option<&'a Path>,
    /// Every row chosen for a cut, a copy, a move or a delete, which is more than the cursor's row
    /// when several were picked with the modifier or with `Shift` (`task-2194`). Each is drawn with the
    /// cursor's quiet fill.
    pub chosen: &'a [PathBuf],
    /// Files another program is carrying over the window: where the pointer is, in this `Ui`'s points,
    /// and whether this is the frame they were let go. The row under the pointer is marked as the
    /// folder they would land in, and on the frame they are let go that folder is reported.
    pub outside_drag: Option<(Pos2, bool)>,
    /// Whether the explorer has the keyboard, which is what the ring says.
    pub keyboard: bool,
    /// Whether the file showing has changes that have not been written.
    pub unsaved: bool,
    /// True on the frames the list should scroll to `current`.
    pub reveal: bool,
    /// True on the frames the list should scroll to `selected`, which is what the arrow keys ask
    /// for: they move the explorer's own cursor without opening anything, so nothing else would.
    pub reveal_selected: bool,
    pub opacity: f32,
    /// How much bigger or smaller than its usual size the panel draws everything in it.
    ///
    /// `task-1771`: every pane is zoomable with `Ctrl`/`Cmd` and the wheel, and the explorer has no font
    /// size of its own to walk - its rows, its indents and its lettering are the style guide's numbers - so
    /// its zoom is a multiplier over all of them. One number reaches every measurement in this file through
    /// [`View::at`], which is what stops half of the panel scaling and half of it staying put.
    pub zoom: f32,
    /// Where to put the list this frame, in points from the top of the rows.
    ///
    /// `None` on nearly every frame. It is set on the frame after a zoom, so that the row the pointer was
    /// over is still under the pointer at the new size - the rule `task-1672` wrote for the editing area,
    /// applied to a list. The window works it out, because the window is what knows where the pointer was
    /// and what the zoom was before it changed; this component only obeys.
    pub scroll_to: Option<f32>,
    /// Whether this is the window's panel or a node on the canvas - `task-1904`.
    pub host: Host,
}

impl View<'_> {
    /// `points` at this panel's zoom.
    fn at(&self, points: f32) -> f32 {
        points * self.zoom
    }
}

/// What the user did in the explorer.
#[derive(Debug, Default)]
pub struct ExplorerOutcome {
    /// A folder to open or close.
    pub toggle: Option<PathBuf>,
    /// A file to load into the editor, in the tab a single click reuses.
    pub open: Option<PathBuf>,
    /// A file that was double clicked, which opens it in a tab of its own.
    pub open_permanently: Option<PathBuf>,
    /// A row was right clicked: where the pointer was, and what it was over.
    pub context_menu: Option<(Pos2, PathBuf, bool)>,
    /// True when that right click was in the **empty space below the rows** rather than on a row.
    ///
    /// The path in `context_menu` is then the project folder, because that is what the empty space
    /// under a project's files is. The window uses this to dim the entries that are about a
    /// particular file — `task-1693`, and see `actions::Aim`.
    pub menu_over_empty_space: bool,
    /// A row was clicked, so it becomes the explorer's selection.
    pub select: Option<PathBuf>,
    /// How that click picked the row: on its own, added to or taken from the rows already chosen with
    /// the modifier, or every row from the cursor to it with `Shift`.
    pub pick: Pick,
    /// Files another program dropped on the pane, and the folder they were dropped on.
    pub dropped_into: Option<PathBuf>,
    /// Something was clicked in the panel, so the explorer should take the keyboard.
    pub focus: bool,
    /// A row was let go over a folder: what was carried, and the folder it landed in.
    pub moved: Option<(PathBuf, PathBuf)>,
    /// A row is in the air: what it is, where the pointer is, and whether this is the frame it landed on.
    ///
    /// **Reported as well as settled here, because a row can be dropped somewhere this component has never
    /// heard of.** `task-1914` asks that a file dragged out of the explorer onto the Realm
    /// open there — on an existing File Editor node as a new tab, or on the empty canvas as a node of its
    /// own — and neither is a folder this list could name. So the same split `task-1673` gave the tab drag:
    /// the list says what is being carried and where the pointer is, and `UnluminousApp::settle_the_file_drag`
    /// decides once every panel and every node has been drawn.
    ///
    /// The position is in this `Ui`'s own points, which for the panel are the window's and for a Folder
    /// node are the canvas's world points. The caller knows which it asked for and converts.
    ///
    /// [`ExplorerOutcome::moved`] is still the answer for a drop inside the list, so a caller acts on this
    /// only when that is `None`.
    pub carrying: Option<(PathBuf, Pos2, bool)>,
    /// The button that hides the panel was pressed.
    pub hide: bool,
    /// True while a row is in the air, which is the one moment the window must not read the tree
    /// again — the entries under the drag would be rebuilt out from under it.
    pub dragging: bool,
    /// How far down the rows the list is, in points, after this frame.
    ///
    /// Read back so the window can work out where to put it after a zoom - see `View::scroll_to`.
    pub scroll: f32,
    /// The panel itself is being carried to another edge of the window, or its heading was right
    /// clicked — `task-1697`. The heading is the handle, which is what the ask calls "the top bar".
    pub grab: crate::components::dock::Grab,
}

/// How a click picks a row, which is what a file manager does with the modifier keys held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pick {
    /// A plain click: this row and nothing else.
    #[default]
    Only,
    /// `Ctrl` on Windows or `Cmd` on macOS: this row added to the rows already chosen, or taken out
    /// of them when it was one.
    Toggle,
    /// `Shift`: every row from the cursor to this one.
    Range,
}

/// One row as it was drawn, which is what the drop target is worked out from.
struct Drawn {
    rect: Rect,
    path: PathBuf,
    directory: bool,
}

/// Where the filter box is drawn, given the panel's rectangle.
///
/// **A function rather than four numbers inline**, because a test needs the answer: the position was
/// spelled out in `the_filter_box_puts_its_words_on_the_same_line_as_the_magnifier` as a copy of this
/// arithmetic, and a copy of an arithmetic is a copy that goes stale — it did, the day the explorer
/// moved down the window, and the test then reported that the words were in the wrong place while they
/// were exactly in the middle of the field the component really drew.
pub fn filter_field(area: Rect, view: &View, heading: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(area.left() + view.at(12.0), area.top() + heading),
        Vec2::new(area.width() - view.at(24.0), view.at(24.0)),
    )
}

/// How tall the heading strip is: the file tabs' height, which every pane header shares.
const HEADING: f32 = crate::components::file_tabs::HEIGHT;

/// How far down the panel the filter box starts, which is how tall the heading above it is. A node has
/// none of the panel's furniture — `task-1904` — so its filter box is near its own top.
pub fn heading_height(view: &View) -> f32 {
    match view.host {
        Host::Panel => view.at(HEADING + 8.0),
        Host::Node => view.at(6.0),
    }
}

/// Draw the explorer into `area`.
///
/// `filter` is the text in the filter box and `view` is everything the window knows that changes
/// how a row is drawn.
pub fn show(
    ui: &mut egui::Ui,
    area: Rect,
    tree: &FileTree,
    filter: &mut String,
    view: View,
    decorate: &dyn Fn(&std::path::Path) -> Decoration,
) -> ExplorerOutcome {
    let mut outcome = ExplorerOutcome::default();
    let painter = ui.painter_at(area);
    painter.rect_filled(
        area,
        CornerRadius::ZERO,
        crate::theme::pane_ground(color::explorer(), view.opacity),
    );

    // **A node has none of the panel's furniture**, because it has a header of its own to be moved
    // and closed by. Everything below this block is the same code for both - `task-1904`.
    let heading = heading_height(&view);
    // Read again after the rows, as the drop target for the project's own row, so it is worked out
    // here rather than inside the block below. A node has no such row, and `Rect::NOTHING` is a
    // rectangle no pointer is ever inside.
    let heading_hit = match view.host {
        Host::Panel => Rect::from_min_max(
            Pos2::new(area.left(), area.top()),
            Pos2::new(area.right() - view.at(34.0), area.top() + view.at(HEADING)),
        ),
        Host::Node => Rect::NOTHING,
    };
    if view.host == Host::Panel {
        // The heading strip is the handle this panel is carried to another edge by — `task-1697`, and
        // it is what the ask means by "the top bar". Added **first**, so the project's own row and the
        // hide button, which are added after it, take the points they cover: egui gives a pointer to the
        // last widget that asked for it. See `components::dock`.
        outcome.grab = crate::components::dock::handle(
            ui,
            Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + view.at(HEADING))),
            crate::app::dock::Panel::Explorer,
        );

        // The heading: the folder's name in small letter spaced capitals, then the button that hides the panel.
        // Centred in a strip as tall as the file tabs and every other pane's header, so the headings
        // along the top of the window line up and the name and the cross sit in the middle of theirs
        // (`task-2397`: they were four points low). A line under it, as under every other header.
        let heading_y = area.top() + view.at(HEADING / 2.0);
        painter.hline(
            area.x_range(),
            area.top() + view.at(HEADING) - 0.5,
            egui::Stroke::new(1.0, color::divider()),
        );
        let name = tree
            .root()
            .file_name()
            .map(|name| name.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| tree.root().display().to_string());
        // Letters are spaced out by hand, because egui has no letter spacing setting.
        let spaced: String = name.chars().flat_map(|c| [c, ' ']).collect();
        let font = egui::FontId::proportional(view.at(10.5));
        // The heading has to stop before the button on the right. A long folder name is cut short with an
        // ellipsis rather than run underneath it. This measures the drawn width rather than counting
        // characters, and it does not reuse `controls::truncate_chars` for that reason: the heading is
        // hand letter-spaced, a real character followed by a space, so cutting has to remove that pair
        // together, and `controls::truncate_chars` counts one character at a time.
        let available = area.width() - view.at(16.0) - view.at(46.0);
        let mut heading = spaced.trim_end().to_owned();
        let mut galley =
            painter.crisp_layout_no_wrap(heading.clone(), font.clone(), color::text_dim());
        while galley.size().x > available && heading.chars().count() > 1 {
            // Two characters at a time, because each letter of the name was followed by a space.
            heading.pop();
            heading.pop();
            galley = painter.crisp_layout_no_wrap(
                format!("{}\u{2026}", heading.trim_end()),
                font.clone(),
                color::text_dim(),
            );
        }
        // Placed by its capitals, which are all it has, so the name is centred on the strip's middle.
        let top = crate::theme::crisp::top_centring_capitals(&painter, &font, heading_y);
        painter.crisp_galley(
            Pos2::new(area.left() + view.at(16.0), top),
            galley,
            color::text_dim(),
        );

        // The project's name is a row like any other row in the tree, so it takes a right click and
        // opens the same menu a folder does — `task-1673` asks for that, and the project folder is the
        // one folder in the tree that has no row of its own to right click. It takes no left click:
        // there is nothing to open or close about the root, which is always shown. It is a drop target,
        // though, because moving something back to the top of the project has to be possible.
        let heading_response =
            ui.interact(heading_hit, ui.id().with("explorer-heading"), Sense::click());
        if heading_response.secondary_clicked() {
            if let Some(at) =
                heading_response.interact_pointer_pos().or_else(|| heading_response.hover_pos())
            {
                outcome.context_menu = Some((at, tree.root().to_path_buf(), true));
                outcome.select = Some(tree.root().to_path_buf());
                outcome.focus = true;
            }
        }
        let project = tree
            .root()
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| tree.root().display().to_string());
        // **The project's own row answers the double click too.** `task-1771` asks for two presses "anywhere
        // in the top of a pane", and the heading is added *after* the drag handle - so egui gives it the
        // pointer over the words, and the handle is left with a sliver at the very top and the space beside the
        // button. Reported into the same `Grab` the handle fills, so the window still has one thing to read and
        // there is no second path for it to disagree with.
        if heading_response.double_clicked() {
            outcome.grab.twice = true;
        }
        heading_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), &project)
        });

        // The one button: hiding the panel. There used to be a plus beside it that meant `New file`,
        // which never opened anything — it asked the window to save — and `task-1673` asks for it to go.
        // Making a file is on the right click menu, which the project's name now opens too.
        {
            let name = "Hide the explorer";
            let centre = Pos2::new(area.right() - view.at(18.0), heading_y);
            let hit = Rect::from_center_size(centre, Vec2::splat(view.at(22.0)));
            let response = ui
                .interact(hit, ui.id().with(("explorer-button", name)), Sense::click())
                .with_hint(name);
            if response.hovered() {
                painter.rect_filled(hit, CornerRadius::same(4), color::control());
            }
            icon::cross_at(&painter, centre, color::text_dim(), view.zoom);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name)
            });
            if response.clicked() {
                outcome.hide = true;
            }
        }
    }

    // The filter box.
    let filter_rect = filter_field(area, &view, heading);
    let footer_top = match view.host {
        Host::Panel => area.bottom() - view.at(size::EXPLORER_FOOTER),
        // A node has no footer: the strip that counts the project's files belongs to the panel, and a
        // node is as tall as somebody dragged it.
        Host::Node => area.bottom(),
    };
    // **A panel too short for the box draws none**, rather than half of one: with the canvas docked
    // under the explorer the panel was the heading and the footer, and the footer was painted over the
    // bottom half of the box, so what showed was the top of a field and the tops of its letters.
    if filter_rect.bottom() <= footer_top {
        filter_box(ui, &painter, filter_rect, &view, filter);
    }

    // The rows: either the tree, or a flat list of what matches the filter.
    let list_top = filter_rect.bottom() + view.at(12.0);
    let list_rect =
        Rect::from_min_max(Pos2::new(area.left(), list_top), Pos2::new(area.right(), footer_top));
    let filtering = !filter.trim().is_empty();

    // What was drawn, and what is in the air. Both filled in by the loop below and read once it has
    // finished, which is the first moment anything knows where every row ended up.
    let mut drawn: Vec<Drawn> = Vec::new();
    let mut carried: Option<(PathBuf, Option<Pos2>)> = None;
    let mut released = false;

    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
    // **Intersected, never replaced.** `Ui::set_clip_rect` is an assignment, so writing `list_rect`
    // threw away whatever clip this component was given — and in a folder node on the canvas that clip
    // is the one `components::realm::clip_for_nodes` worked out to keep a node's contents off the
    // window's own rail and resize grips. The rows were the only part of the explorer that escaped,
    // because everything else here paints through `ui.painter_at`, which intersects. `task-1905`; it is
    // the form `components::terminal_panel::grid` already writes, which is why a terminal node never
    // did this.
    list.set_clip_rect(ui.painter().clip_rect().intersect(list_rect));
    let mut rows_area = egui::ScrollArea::vertical().id_salt("explorer-rows");
    if let Some(offset) = view.scroll_to {
        rows_area = rows_area.vertical_scroll_offset(offset.max(0.0));
    }
    let scrolled = rows_area.show(&mut list, |ui| {
        if filtering {
            let matches = tree.matching(filter);
            if matches.is_empty() {
                ui.add_space(view.at(6.0));
                ui.label(
                    egui::RichText::new("  No file matches")
                        .size(view.at(11.5))
                        .color(color::text_faint()),
                );
            }
            for path in matches {
                let depth = tree.depth_of(path);
                // **Asked by name.** `task-28`: this was `file_kind::openable`, which reads a file whose
                // extension it does not know, so filtering a large project opened and read up to
                // `SEARCH_LIMIT` files **every frame** while somebody was typing. `all_files` holds only
                // regular files, so the kind is known without asking; the size is not, and the tab is
                // where a file too large to open says so.
                let refusal = crate::services::file_kind::openable_in_a_listing(
                    path,
                    crate::services::file_kind::Kind::File,
                    None,
                )
                .err();
                let row = file_row(ui, path, depth, view, refusal, None, decorate(path));
                row.collect(path, false, &mut drawn, &mut carried, &mut released);
                row.apply(&mut outcome, path, false);
            }
        } else {
            // **Only the rows on screen.** `task-28`: every row in the tree was drawn every frame, and each
            // one allocates a rectangle and interacts, so a folder of twenty thousand files opened out was
            // twenty thousand widgets a frame and the window could not be used until it was closed again.
            //
            // Every row is exactly `size::ROW` tall, so which rows are visible is arithmetic rather than a
            // measurement — the same reasoning `editor_view::visible_lines` uses about a document. The
            // space above the first drawn row and below the last is added back, so the scroll bar still
            // describes the whole tree.
            let rows = tree.rows();
            // **The pitch is the row and the spacing egui puts after it**, because that is how far apart the
            // drawn rows really are. Counting the rows that are not drawn as `ROW` alone made the list taller
            // while the drawn rows were in the middle of it than once they reached its end, so at the bottom
            // the largest offset moved every time a row came into view, egui clamped the offset to it, and
            // the list shook while the wheel turned. `task-2317`.
            let pitch = view.at(size::ROW) + ui.spacing().item_spacing.y;
            let visible = visible_rows(ui, rows.len(), pitch);
            // A reveal has to work for a row that is not being drawn, which is the one thing
            // virtualisation takes away: `folder_row` and `file_row` scroll to their own rectangle, and a
            // row that was never drawn has none. So the scroll is asked for here as well, from the row's
            // place in the list, which is known whether or not it is on screen.
            if let Some((index, centre)) = revealed_row(&rows, view) {
                let top = ui.cursor().top() + index as f32 * pitch;
                let rect = Rect::from_min_size(
                    Pos2::new(ui.clip_rect().left(), top),
                    Vec2::new(1.0, view.at(size::ROW)),
                );
                ui.scroll_to_rect(rect, reveal_alignment(ui, rect, centre));
            }
            ui.add_space(visible.start as f32 * pitch);
            for row in &rows[visible.clone()] {
                if row.entry.is_directory {
                    let clicked = folder_row(ui, row.entry, row.depth, view);
                    if clicked.open {
                        outcome.toggle = Some(row.entry.path.clone());
                    }
                    clicked.collect(&row.entry.path, true, &mut drawn, &mut carried, &mut released);
                    clicked.apply(&mut outcome, &row.entry.path, true);
                } else {
                    let clicked = file_row(
                        ui,
                        &row.entry.path,
                        row.depth,
                        view,
                        row.entry.refusal,
                        row.entry.link.as_deref(),
                        decorate(&row.entry.path),
                    );
                    clicked.collect(
                        &row.entry.path,
                        false,
                        &mut drawn,
                        &mut carried,
                        &mut released,
                    );
                    clicked.apply(&mut outcome, &row.entry.path, false);
                }
            }
            ui.add_space((rows.len() - visible.end) as f32 * pitch);
        }
        if let Some(error) = &tree.last_error {
            ui.add_space(view.at(6.0));
            ui.label(egui::RichText::new(error).size(view.at(11.0)).color(color::close()));
        }
    });
    outcome.scroll = scrolled.state.offset.y;

    // The empty space below the last row. `task-1693` asks that a right click there open the same
    // menu, so that a file or a folder can be made from anywhere in the panel rather than only from
    // a row that happens to be in the right place. It is the project folder's menu, which is the
    // answer the heading already gives — with everything that is about a particular file dimmed,
    // because nothing was clicked.
    //
    // Added **after** the rows, so a row that is there wins the point, and only over what is left of
    // the list once they have been drawn.
    let used = drawn.iter().map(|row| row.rect.bottom()).fold(list_rect.top(), f32::max);
    let empty = Rect::from_min_max(Pos2::new(list_rect.left(), used), list_rect.max);
    if empty.height() > 1.0 {
        let response = ui.interact(empty, ui.id().with("explorer-empty"), Sense::click());
        if response.secondary_clicked() {
            if let Some(at) = response.interact_pointer_pos().or_else(|| response.hover_pos()) {
                outcome.context_menu = Some((at, tree.root().to_path_buf(), true));
                outcome.menu_over_empty_space = true;
                outcome.focus = true;
            }
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Other,
                ui.is_enabled(),
                "Explorer background",
            )
        });
    }

    // Where a row being carried would land. After the loop, for the reason `settle_the_tab_drag`
    // runs after the pane loop: this is the earliest moment anything knows where every row is.
    outcome.dragging = carried.is_some();
    if let Some((source, pointer)) = &carried {
        let pointer = *pointer;
        let target =
            pointer.and_then(|at| drop_target(&drawn, tree.root(), &heading_hit, at, source));
        if let Some(folder) = &target {
            let painter = ui.painter_at(area);
            if let Some(row) = drawn.iter().find(|row| row.directory && row.path == *folder) {
                painter.rect(
                    row.rect.shrink2(Vec2::new(8.0, 1.0)),
                    CornerRadius::same(5),
                    color::control(),
                    Stroke::new(1.0, color::accent()),
                    egui::StrokeKind::Inside,
                );
            } else if *folder == *tree.root() {
                painter.rect(
                    heading_hit,
                    CornerRadius::same(5),
                    egui::Color32::TRANSPARENT,
                    Stroke::new(1.0, color::accent()),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if let Some(at) = pointer {
            carried_name(ui, area, source, at, target.is_some());
        }
        if released {
            if let Some(folder) = target {
                outcome.moved = Some((source.clone(), folder));
            }
        }
        // Reported whether or not this list could name a target, so a drop outside it can still mean
        // something to whoever is drawing the rest of the window. See [`ExplorerOutcome::carrying`].
        if let Some(at) = pointer {
            outcome.carrying = Some((source.clone(), at, released));
        }
    }

    // Files carried in from another program. The folder under the pointer is marked the way a row
    // carried inside the list marks it, and a drop anywhere else in the panel is the project's own.
    if let Some((at, released)) = view.outside_drag {
        if area.contains(at) {
            let folder = outside_target(&drawn, tree.root(), at);
            if let Some(row) = drawn.iter().find(|row| row.directory && row.path == folder) {
                ui.painter_at(area).rect(
                    row.rect.shrink2(Vec2::new(8.0, 1.0)),
                    CornerRadius::same(5),
                    color::control(),
                    Stroke::new(1.0, color::accent()),
                    egui::StrokeKind::Inside,
                );
            } else {
                ui.painter_at(area).rect(
                    list_rect.shrink(2.0),
                    CornerRadius::same(5),
                    egui::Color32::TRANSPARENT,
                    Stroke::new(1.0, color::accent()),
                    egui::StrokeKind::Inside,
                );
            }
            if released {
                outcome.dropped_into = Some(folder);
            }
        }
    }

    // The footer, counting the files and how many are unsaved.
    //
    // **A node has none**, which `footer_top` says above and this did not do. `Host::Node` puts
    // `footer_top` on the node's own bottom edge, so the strip was a rectangle of no height and the count
    // was drawn centred on it — half inside the node and half below it, cut through the middle by the
    // node's clip. `task-1914`'s sweep found it, at `appearance.ui.font.size = 24` where a row is tall
    // enough for the halves to be obvious.
    if matches!(view.host, Host::Node) {
        return outcome;
    }
    let footer = Rect::from_min_max(Pos2::new(area.left(), footer_top), area.right_bottom());
    painter.rect_filled(
        footer,
        CornerRadius::ZERO,
        crate::theme::pane_ground(color::explorer_footer(), view.opacity),
    );
    // Under glass the footer sits on the panel's own glass with no line over it (`task-2287`): a hairline
    // across a glass panel reads as a crack in it.
    if !crate::theme::is_glass() {
        painter.line_segment(
            [Pos2::new(footer.left(), footer.top()), Pos2::new(footer.right(), footer.top())],
            Stroke::new(1.0, color::divider()),
        );
    }
    // How many files there are, and nothing more about them. `task-2287` took away how many of them can be
    // opened, a second number nobody acted on.
    let count = tree.file_count();
    let mut text = if count == 1 { "1 file".to_owned() } else { format!("{count} files") };
    if view.unsaved {
        text = format!("{text}  \u{00B7}  1 unsaved");
    }
    let galley = painter.crisp_layout_no_wrap(
        text.clone(),
        egui::FontId::proportional(view.at(10.5)),
        color::text_dim(),
    );
    painter.crisp_galley(
        Pos2::new(footer.left() + view.at(16.0), footer.center().y - galley.size().y / 2.0),
        galley,
        color::text_dim(),
    );
    // **Named, like everything else in this window.** It is not a control — it senses a hover and nothing
    // else — but it is a line a person reads, and until this it reached the accessibility tree not at all
    // and nothing outside the window could ask whether it had been drawn. `WidgetType::Other` rather than
    // `Label`, for the reason `task-1795` records: egui puts a `Label`'s words in the node's *value* and
    // leaves it with no name to be found by.
    let counted = ui.interact(footer, ui.id().with("explorer-file-count"), Sense::hover());
    counted.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(text.clone()),
        ..egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "File count")
    });

    outcome
}

/// The folder a drop at `at` would land in, or nothing when the drop is refused.
///
/// A folder row is that folder and a file row is the folder the file is in, which is what the reference editor
/// does and is what somebody aiming at a crowded folder means. Three things answer with nothing: a
/// folder dropped into itself or into anything under it, a path dropped into the folder it is
/// already in, and a pointer over no row at all.
fn drop_target(
    drawn: &[Drawn],
    root: &Path,
    heading: &Rect,
    at: Pos2,
    source: &Path,
) -> Option<PathBuf> {
    let folder = match drawn.iter().find(|row| row.rect.contains(at)) {
        Some(row) if row.directory => row.path.clone(),
        Some(row) => row.path.parent()?.to_path_buf(),
        None if heading.contains(at) => root.to_path_buf(),
        None => return None,
    };
    if folder == source || folder.starts_with(source) {
        return None;
    }
    if source.parent() == Some(folder.as_path()) {
        return None;
    }
    Some(folder)
}

/// The folder files from another program land in when they are let go at `at`.
///
/// A folder row is that folder and a file row is the folder the file is in, as for a row carried
/// inside the list. Anywhere else in the panel is the project folder: unlike a move, nothing can go
/// wrong by dropping a new file at the top of the project, so nothing is refused.
fn outside_target(drawn: &[Drawn], root: &Path, at: Pos2) -> PathBuf {
    match drawn.iter().find(|row| row.rect.contains(at)) {
        Some(row) if row.directory => row.path.clone(),
        Some(row) => row.path.parent().map_or_else(|| root.to_path_buf(), Path::to_path_buf),
        None => root.to_path_buf(),
    }
}

/// The name of what is being carried, drawn under the pointer.
fn carried_name(ui: &egui::Ui, area: Rect, source: &Path, at: Pos2, welcome: bool) {
    let name =
        source.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let painter = ui.painter_at(area.expand(4.0));
    let tint = if welcome { color::text_strong() } else { color::text_faint() };
    let galley = painter.crisp_layout_no_wrap(name, egui::FontId::proportional(12.0), tint);
    let box_rect =
        Rect::from_min_size(at + Vec2::new(12.0, 6.0), galley.size() + Vec2::new(12.0, 6.0));
    painter.rect(
        box_rect,
        CornerRadius::same(4),
        color::menu(),
        Stroke::new(1.0, if welcome { color::accent() } else { color::control_border() }),
        egui::StrokeKind::Inside,
    );
    painter.crisp_galley(box_rect.min + Vec2::new(6.0, 3.0), galley, tint);
}

/// What happened to one row, before the caller knows which path it was.
///
/// A row cannot decide what a click means — that is the window's business — so it reports the
/// things that can happen to it and the caller turns them into an outcome.
#[derive(Debug)]
struct RowClick {
    /// Clicked once: open the file, or open or close the folder.
    open: bool,
    /// Clicked twice: open the file in a tab of its own.
    twice: bool,
    /// Right clicked, at this position.
    menu: Option<Pos2>,
    /// Where the row was drawn, which is what a drop is worked out against.
    rect: Rect,
    /// True while this row is the one being carried.
    dragged: bool,
    /// True on the frame it was let go.
    dropped: bool,
    /// Where the pointer is while this row is being dragged, in this `Ui`'s own points.
    ///
    /// **`Response::interact_pointer_pos` rather than the frame's raw pointer**, because a Folder node's
    /// rows are drawn into a layer carrying the camera: egui converts a response's position into the
    /// layer's own points and the raw one is the screen's, so comparing the raw one against the row
    /// rectangles answered about somewhere else entirely. The panel is untransformed, where the two are
    /// the same thing.
    pointer: Option<Pos2>,
    /// Clicked at all, whether or not the file can be opened. What the selection follows, because
    /// a file Unluminous cannot show the text of can still be the one you meant to delete.
    picked: bool,
    /// How the click picked the row, from the modifier keys held while it was made.
    pick: Pick,
}

impl RowClick {
    fn apply(&self, outcome: &mut ExplorerOutcome, path: &std::path::Path, directory: bool) {
        if let Some(at) = self.menu {
            outcome.context_menu = Some((at, path.to_path_buf(), directory));
            outcome.select = Some(path.to_path_buf());
            outcome.focus = true;
        }
        if self.picked {
            outcome.select = Some(path.to_path_buf());
            outcome.pick = self.pick;
            outcome.focus = true;
        }
        if directory {
            return;
        }
        if self.twice {
            outcome.open_permanently = Some(path.to_path_buf());
        } else if self.open {
            outcome.open = Some(path.to_path_buf());
        }
    }

    /// Remember where this row was drawn, and whether it is the one in the air.
    fn collect(
        &self,
        path: &std::path::Path,
        directory: bool,
        drawn: &mut Vec<Drawn>,
        carried: &mut Option<(PathBuf, Option<Pos2>)>,
        released: &mut bool,
    ) {
        drawn.push(Drawn { rect: self.rect, path: path.to_path_buf(), directory });
        if self.dragged || self.dropped {
            *carried = Some((path.to_path_buf(), self.pointer));
        }
        if self.dropped {
            *released = true;
        }
    }

    /// Read a response into a click. Right clicking is separate from left clicking, so a menu can
    /// be opened over a row without also opening the file.
    fn from(response: &egui::Response) -> Self {
        let modifiers = response.ctx.input(|input| input.modifiers);
        let pick = if modifiers.shift {
            Pick::Range
        } else if modifiers.command {
            Pick::Toggle
        } else {
            Pick::Only
        };
        // A click with a modifier held is choosing rows, not opening one: a file manager opens nothing
        // and folds nothing on it, and a folder that opened as it was added to the choice would move
        // every row under it.
        let choosing = pick != Pick::Only;
        Self {
            open: response.clicked() && !choosing,
            twice: response.double_clicked() && !choosing,
            menu: response
                .secondary_clicked()
                .then(|| response.interact_pointer_pos().or_else(|| response.hover_pos()))
                .flatten(),
            rect: response.rect,
            dragged: response.dragged(),
            dropped: response.drag_stopped(),
            pointer: response.interact_pointer_pos(),
            picked: response.clicked() || response.double_clicked(),
            pick,
        }
    }
}

/// Where a row's mark goes, measured from the start of its indent.
///
/// The two rows are drawn by two functions and always have been, so the columns they share live here
/// rather than in one of them. `mark` is [`icon::folder_mark_width`], which is zero for the `classic`
/// set — and at zero these give exactly the numbers the explorer used before `task-1776`, which is what
/// keeps that set unchanged to the pixel.
///
/// A folder's arrow sits at `x`; its mark and a file's mark share the column after it. Without that a
/// folder's name would be pushed right by the width of its own mark and a file's would not, so a folder
/// and a file at the same depth would not line up — which is the thing anybody reading a tree is doing.
fn mark_column(x: f32, view: View, mark: f32) -> f32 {
    match mark > 0.0 {
        true => x + view.at(12.0) + mark / 2.0,
        false => x + view.at(4.0),
    }
}

/// Where a row's name starts. `folder` is what tells the two apart when there is no mark: a folder's
/// name has always sat four points nearer its arrow than a file's does to its square.
fn name_column(x: f32, view: View, mark: f32, folder: bool) -> f32 {
    match (mark > 0.0, folder) {
        (true, _) => x + view.at(12.0) + mark,
        (false, true) => x + view.at(12.0),
        (false, false) => x + view.at(16.0),
    }
}

/// The quiet fill behind the cursor's row, a chosen row and the row under the pointer.
///
/// Under glass it is a raised piece of glass, which is what a message in Agent-Chat sits on (`task-2287`):
/// the flat control colour was a dark block on a glass panel. Everywhere else it is the flat fill it always was.
fn quiet_pill(ui: &mut egui::Ui, pill: Rect, salt: impl std::hash::Hash + std::fmt::Debug) {
    if !crate::theme::is_glass() {
        ui.painter().rect_filled(pill, CornerRadius::same(5), color::control());
        return;
    }
    crate::components::chrome_kit::layer(ui, ("explorer-row", salt), pill, 6.0, |rux| {
        let chat = rux.theme().chat;
        let radius = pill.height() / 2.0;
        rux.chrome.surface(pill, radius, rux::Fill::gradient(chat.card, pill), chat.raised_sm());
    });
}

/// A row's name, cut with an ellipsis where it would run past `room` points.
///
/// `task-2270`: *"text bleeds outside of the highlighted area"*, with a picture of
/// `jason-mcaffee-accomplishments-and-year-end-review.md` running past the right end of its pill to the edge of
/// the panel. A name was laid out with no width at all, so a long one went wherever it reached. It stops a few
/// points inside the pill now, and the whole name is still the row's accessible name and its tooltip.
fn name_that_fits(
    ui: &egui::Ui,
    name: &str,
    font: egui::FontId,
    colour: egui::Color32,
    room: f32,
) -> crate::theme::crisp::Text {
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), font, colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(1.0));
    ui.painter().crisp_layout_job(job)
}

/// What a row that is a symbolic link says under the pointer: where it points, then why it cannot be
/// opened when it cannot.
fn link_hint(link: &std::path::Path, refusal: Option<Refusal>) -> String {
    let target = format!("Link to {}", link.display());
    match refusal {
        Some(refusal) => format!("{target}. {}", refusal.reason()),
        None => target,
    }
}

/// A folder row: a triangle that points down when open, then the name.
fn folder_row(
    ui: &mut egui::Ui,
    entry: &crate::services::file_tree::Entry,
    depth: usize,
    view: View,
) -> RowClick {
    let name = &entry.name;
    let row = allocate_row(ui, view.at(size::ROW));
    let response = ui.interact(row, ui.id().with(("folder", name, depth)), Sense::click_and_drag());
    // A linked folder says where it points when the pointer rests on it (GitHub issue 6).
    if let Some(link) = &entry.link {
        response.clone().with_hint(link_hint(link, None));
    }
    let pill = row.shrink2(Vec2::new(view.at(8.0), 1.0));
    let selected = view.selected == Some(entry.path.as_path());
    let chosen = view.chosen.contains(&entry.path);
    if selected && view.reveal_selected {
        ui.scroll_to_rect(row, None);
    }
    // A folder is never the file that is showing, so it has only the cursor's quiet mark. See the
    // note at the top of this file.
    if selected || chosen || response.hovered() {
        quiet_pill(ui, pill, ("folder", depth, name));
    }
    if selected && view.keyboard {
        ui.painter().rect_stroke(
            pill,
            CornerRadius::same(5),
            Stroke::new(1.0, color::accent()),
            egui::StrokeKind::Inside,
        );
    }
    let x = row.left() + view.at(16.0) + depth as f32 * view.at(size::INDENT);
    // A folder that is open is drawn in its own colour, which is Atom Material Icons' one loud move and
    // the reason `color::folder` and `color::folder_open` are two roles rather than one: the path down to
    // what you are reading is visible without reading any of the names.
    let tint = if entry.expanded { color::folder_open() } else { color::folder() };
    icon::disclosure_at(
        ui.painter(),
        Pos2::new(x, row.center().y),
        entry.expanded,
        tint,
        view.zoom,
    );
    // The mark in front of the name, when the icon set draws one. The `classic` set draws none and
    // answers zero, so the name sits exactly where it always has — nothing here knows which set is on.
    // A file's own mark goes in the same column and its name starts in the same place, which is
    // `mark_column` and `name_column`: a folder and a file at the same depth line up.
    let mark = icon::folder_mark_width(view.zoom);
    if mark > 0.0 {
        icon::folder_mark(
            ui.painter(),
            Pos2::new(mark_column(x, view, mark), row.center().y),
            entry.expanded,
            tint,
            view.zoom,
        );
    }
    // Placed by its capitals rather than by its box, so the name lines up with the mark in front of it.
    // See `crisp::top_centring_capitals`.
    let font = egui::FontId::proportional(view.at(12.5));
    let top = crate::theme::crisp::top_centring_capitals(ui.painter(), &font, row.center().y);
    let left = name_column(x, view, mark, true);
    let galley =
        name_that_fits(ui, name, font, color::text_control(), pill.right() - view.at(8.0) - left);
    ui.painter().crisp_galley(Pos2::new(left, top), galley, color::text_control());
    // The accessible name is the folder's name, so a test can ask for it by name.
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), entry.expanded, name)
    });
    RowClick::from(&response)
}

/// A file row: a small coloured square saying what kind of file it is, then the name. The file that is open
/// is drawn as a filled pill, with an amber dot on the right when it has unsaved changes.
fn file_row(
    ui: &mut egui::Ui,
    path: &std::path::Path,
    depth: usize,
    view: View,
    refusal: Option<Refusal>,
    link: Option<&std::path::Path>,
    decoration: Decoration,
) -> RowClick {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let row = allocate_row(ui, view.at(size::ROW));
    // A file Unluminous cannot show is drawn dimmed, so the tree says what is in the folder without pretending
    // everything in it can be read. A click still opens it, into a tab that says it cannot be shown
    // (`task-2270`), and it takes a right click and can be carried like any other row.
    let openable = refusal.is_none();
    let response = ui.interact(row, ui.id().with(("file", path)), Sense::click_and_drag());
    match (link, refusal) {
        // A link says where it points, and a broken one says that too (GitHub issue 6).
        (Some(link), refusal) => {
            response.clone().with_hint(link_hint(link, refusal));
        }
        // The row says which of the reasons it is: the file is not text, or it is too large.
        (None, Some(refusal)) => {
            response.clone().with_hint(refusal.reason());
        }
        (None, None) => {}
    }
    let open = view.current == Some(path);
    let selected = view.selected == Some(path);
    let chosen = view.chosen.iter().any(|row| row == path);
    if selected && view.reveal_selected {
        // The least scrolling that brings the row into view, so a row the arrow keys moved onto does
        // not move. See the note at the top of this file.
        ui.scroll_to_rect(row, None);
    } else if open && view.reveal {
        // The file that has just been opened goes half way down the list when it was off the screen
        // (`task-2313`). See `reveal_alignment`.
        ui.scroll_to_rect(row, reveal_alignment(ui, row, true));
    }
    let pill = row.shrink2(Vec2::new(view.at(8.0), 1.0));
    // The pill is the file that is **showing**. The explorer's own cursor gets the quieter fill the
    // hover already uses, so two rows are never drawn as though both were open — `task-1693`, and
    // the note at the top of this file.
    if open && crate::theme::is_glass() {
        // The same glass as the quieter rows, washed with the accent so the open file still stands apart
        // from a hovered one (`task-2287`).
        quiet_pill(ui, pill, ("file-open", path));
        ui.painter().rect_filled(pill, pill.height() / 2.0, color::accent().gamma_multiply(0.22));
    } else if open {
        crate::components::controls::pill(ui.painter(), pill, 5);
    } else if selected || chosen || response.hovered() {
        quiet_pill(ui, pill, ("file", path));
    }
    // The ring says where the keyboard is, which is the whole reason the explorer has a selection of
    // its own. Without it a person could not tell whether Delete would take a letter or a file.
    if selected && view.keyboard {
        ui.painter().rect_stroke(
            pill,
            CornerRadius::same(5),
            Stroke::new(1.0, color::accent()),
            egui::StrokeKind::Inside,
        );
    }
    let x = row.left() + view.at(16.0) + depth as f32 * view.at(size::INDENT);
    // The column a file's own mark shares with a folder's, so the two line up. Zero for the `classic`
    // set, where it is exactly the number this row has always used — see [`mark_column`].
    let mark = icon::folder_mark_width(view.zoom);
    match &decoration.icon {
        // A file whose plugin gives it a picture gets the picture in place of the square. In a set with a
        // mark column the picture starts where a folder's mark starts and stops three points short of the
        // name (`task-2282`): a picture drawn at its own fourteen points in the middle of the column came
        // within a point of the name, and Rust's and TOML's fill their whole square, so they touched it.
        Some(icon) if mark > 0.0 => crate::services::icons::draw_in(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(x + view.at(12.0) + (mark - view.at(3.0)) / 2.0, row.center().y),
                Vec2::splat(mark - view.at(3.0)),
            ),
            icon,
        ),
        Some(icon) => crate::services::icons::draw(
            ui.painter(),
            Pos2::new(mark_column(x, view, mark), row.center().y),
            icon,
        ),
        // A sheet of paper rather than a square (`task-2194`): filled for a file Unluminous knows
        // nothing about, and with lines of writing on it for one that is text to read.
        None => {
            let marker =
                if openable { file_marker(path) } else { color::text_faint().gamma_multiply(0.45) };
            icon::file_mark(
                ui.painter(),
                Pos2::new(mark_column(x, view, mark), row.center().y),
                crate::services::file_kind::is_prose(path),
                marker,
                view.zoom,
            );
        }
    }
    // A file git has something to say about is drawn in git's colour for it, which is what the reference editor
    // does and is the cheapest way to see at a glance what a commit would hold.
    let tint = if open {
        color::text_strong()
    } else if let Some(mark) = decoration.tint {
        mark
    } else if openable {
        color::text_control()
    } else {
        color::text_faint().gamma_multiply(0.7)
    };
    // By its capitals, for the reason a folder's name is.
    let font = egui::FontId::proportional(view.at(12.5));
    let top = crate::theme::crisp::top_centring_capitals(ui.painter(), &font, row.center().y);
    let left = name_column(x, view, mark, false);
    // Short of the unsaved dot when there is one, so the name never runs under it.
    let end = match open && view.unsaved {
        true => pill.right() - view.at(20.0),
        false => pill.right() - view.at(8.0),
    };
    let galley = name_that_fits(ui, &name, font, tint, end - left);
    ui.painter().crisp_galley(Pos2::new(left, top), galley, tint);
    if open && view.unsaved {
        ui.painter().circle_filled(
            Pos2::new(pill.right() - view.at(12.0), row.center().y),
            view.at(3.5),
            color::unsaved(),
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), open, &name)
    });
    // **A click opens it whether or not Unluminous can show it** (`task-2270`): one that cannot be shown opens a tab
    // saying so, with a way to open it in its own program.
    RowClick::from(&response)
}

/// Which rows fall inside what is being drawn into, given how many there are.
///
/// One row either side of the visible band, so a row half off the top or the bottom edge is drawn rather
/// than appearing as the list is scrolled.
fn visible_rows(ui: &egui::Ui, total: usize, row: f32) -> std::ops::Range<usize> {
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    let row = row.max(1.0);
    let first = ((clip.top() - top) / row).floor().max(0.0) as usize;
    let first = first.saturating_sub(1).min(total);
    let count = (clip.height() / row).ceil() as usize + 2;
    first..(first + count).min(total)
}

/// Where in the list the row the window asked to be scrolled to is, if it asked for one.
///
/// `reveal` is about the file that is showing and `reveal_selected` about the explorer's own cursor, which
/// is the same pair `file_row` and `folder_row` read. Both are one frame long, so this answers `None` on
/// nearly every frame.
/// The row a reveal scrolls to, and where in the list it should end up.
///
/// The explorer's own cursor is scrolled the least amount that brings it into view, because the arrow
/// keys move it a row at a time. The file that has just been opened is put half way down the list
/// (`task-2313`: *"scroll the folder explorer so that the selected file is halfway down"*), so the
/// folder it is in is visible above and below it.
fn revealed_row(
    rows: &[crate::services::file_tree::Row<'_>],
    view: View<'_>,
) -> Option<(usize, bool)> {
    let (wanted, centre) = match (view.reveal, view.reveal_selected) {
        (_, true) => (view.selected?, false),
        (true, false) => (view.current?, true),
        (false, false) => return None,
    };
    rows.iter().position(|row| row.entry.path == wanted).map(|index| (index, centre))
}

/// How a revealed row is scrolled to: `None` is the least scrolling that brings it into view, and a
/// row that is already wholly on the screen is never moved, so switching between two tabs whose
/// files are both showing does not make the list jump. A row that is off the screen and asked to be
/// centred is put half way down the list.
fn reveal_alignment(ui: &egui::Ui, row: Rect, centre: bool) -> Option<egui::Align> {
    let showing = ui.clip_rect();
    let on_the_screen = row.top() >= showing.top() && row.bottom() <= showing.bottom();
    (centre && !on_the_screen).then_some(egui::Align::Center)
}

fn allocate_row(ui: &mut egui::Ui, height: f32) -> Rect {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    rect
}

/// The filter box at the top of the explorer, with the text box that types into it.
fn filter_box(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    filter_rect: Rect,
    view: &View<'_>,
    filter: &mut String,
) {
    // Under glass the box is the carved well Agent-Chat's prompt is (`task-2287`), rather than a dark field
    // with a hairline round it.
    match crate::theme::is_glass() {
        true => {
            crate::components::chrome_kit::layer(ui, "explorer-filter", filter_rect, 6.0, |rux| {
                let chat = rux.theme().chat;
                rux.chrome.surface(
                    filter_rect,
                    filter_rect.height() / 2.0,
                    chat.well,
                    chat.carved(),
                );
            })
        }
        false => {
            painter.rect(
                filter_rect,
                CornerRadius::same(size::CONTROL_CORNER),
                color::field(),
                Stroke::new(1.0, color::divider()),
                egui::StrokeKind::Inside,
            );
        }
    }
    icon::magnifier_at(
        painter,
        Pos2::new(filter_rect.left() + view.at(13.0), filter_rect.center().y),
        color::text_faint(),
        view.zoom,
    );
    let filter_id = ui.id().with("explorer-filter");
    let inside = crate::components::controls::field_takes_the_whole_rectangle(
        ui,
        filter_rect,
        view.at(26.0),
        filter_id,
        "Filter field",
    );
    // **The size comes from the box's own height, not from `appearance.ui.font.size`** - `task-2004`.
    // It used to be the interface's size times this pane's zoom, and the rows under it are
    // `view.at(12.5)` whatever the interface is set to: on a machine with a large interface `Filter
    // files` came out more than twice the height of the file names beside it, and the caret, whose
    // height is the row that font occupies, stood proud of the 24 point box at both ends.
    // `controls::field_font_size` is a fraction of the field's own height, and the field is
    // `view.at(24.0)` - so it is `view.at(12.5)` at every zoom, which is exactly the rows.
    let mut field = ui.new_child(egui::UiBuilder::new().max_rect(inside.rect));
    let response = field.text_box(
        egui::TextEdit::singleline(filter)
            .id(filter_id)
            .hint_text(crate::components::controls::placeholder(
                "Filter files",
                &inside.font,
                color::text_faint(),
            ))
            .font(inside.font.clone())
            .frame(egui::Frame::NONE)
            .desired_width(inside.rect.width())
            .text_color(color::text_control()),
    );
    // Named, because a test finds a control by its name and egui names a text box after what is typed in it.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Filter files")
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A component draws inside the clip it was given, and never widens it.
    ///
    /// `task-1905` is the report — *"folder view node is going over the top of the left bar with icons,
    /// but terminal node isn't"* — and the cause was one call: `Ui::set_clip_rect` **replaces**, so
    /// writing the list's own rectangle threw away the clip a folder node had been given, which is the
    /// one `components::realm::clip_for_nodes` worked out to keep a node's contents off the window's own
    /// rail and resize grips. Everything else in this file paints through `ui.painter_at`, which
    /// intersects, so the rows were the only part that escaped.
    ///
    /// The measurement is the clip every shape was actually painted with, read back out of the
    /// tessellated output. A context with no window and no graphics card behind it is what
    /// `editor_view`'s own painting tests use and for the same reason: egui's context is all on the
    /// processor.
    #[test]
    fn the_explorer_never_paints_outside_the_clip_it_was_given() {
        let folder = std::env::temp_dir().join("unluminous-explorer-clip-test");
        let _ = std::fs::create_dir_all(&folder);
        for number in 0..40 {
            let _ = std::fs::write(folder.join(format!("file-{number:02}.txt")), "x");
        }
        let mut tree = crate::services::file_tree::FileTree::new(folder.clone());
        tree.reload();

        // The rectangle the component is given is deliberately wider and taller than the clip, which is
        // exactly a folder node dragged so that part of it is over the rail.
        let given = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(300.0, 400.0));
        let clip = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(200.0, 300.0));

        let context = egui::Context::default();
        let mut filter = String::new();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(given));
            inner.set_clip_rect(clip);
            let view = View {
                current: None,
                selected: None,
                chosen: &[],
                outside_drag: None,
                keyboard: false,
                unsaved: false,
                reveal: false,
                reveal_selected: false,
                opacity: 1.0,
                zoom: 1.0,
                scroll_to: None,
                host: Host::Node,
            };
            let decorate = |_: &Path| Decoration::default();
            let _ = show(&mut inner, given, &tree, &mut filter, view, &decorate);
        });
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();

        assert!(!shapes.is_empty(), "nothing was drawn, so this measures nothing");
        for shape in &shapes {
            // A clip that is empty is a shape that will not be drawn at all, which is fine.
            if !shape.clip_rect.is_positive() {
                continue;
            }
            assert!(
                clip.contains_rect(shape.clip_rect.intersect(clip))
                    && shape.clip_rect.intersect(clip) == shape.clip_rect,
                "a shape was painted with the clip {:?}, which reaches outside the {clip:?} it was given",
                shape.clip_rect,
            );
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A list scrolled to its end stays there, and the wheel turned past the end moves nothing.
    ///
    /// `task-2317`: *"When I scroll down in the folder view, and reach the bottom, the mouse wheel keeps
    /// moving, and the folder view items shake rapidly up and down."* Only the rows on the screen are drawn,
    /// and the rest are counted as `ROW` each. The drawn rows also took egui's item spacing, so the list was
    /// taller while the drawn rows were in the middle of it than once they reached its end, and the largest
    /// offset moved every time a row came into view at the bottom. egui clamped the offset to the shorter
    /// list, which drew a different set of rows, which made the list longer again.
    #[test]
    fn a_list_scrolled_to_its_end_stays_where_it_is() {
        let folder = std::env::temp_dir().join("unluminous-explorer-bottom-test");
        let _ = std::fs::create_dir_all(&folder);
        for number in 0..120 {
            let _ = std::fs::write(folder.join(format!("file-{number:03}.txt")), "x");
        }
        let mut tree = crate::services::file_tree::FileTree::new(folder.clone());
        tree.reload();
        let given = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(300.0, 400.0));

        let context = egui::Context::default();
        // The window's own spacing between widgets, which is what the rows on the screen are drawn with.
        context.all_styles_mut(|style| style.spacing.item_spacing = Vec2::new(8.0, 6.0));
        let mut filter = String::new();
        let mut offsets = Vec::new();
        for frame in 0..12 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                ..Default::default()
            };
            input.events.push(egui::Event::PointerMoved(Pos2::new(150.0, 200.0)));
            if frame > 0 {
                input.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -120.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                });
            }
            let output = context.run_ui(input, |ui| {
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(given));
                let view = View {
                    current: None,
                    selected: None,
                    chosen: &[],
                    outside_drag: None,
                    keyboard: false,
                    unsaved: false,
                    reveal: false,
                    reveal_selected: false,
                    opacity: 1.0,
                    zoom: 1.0,
                    scroll_to: (frame == 0).then_some(100_000.0),
                    host: Host::Node,
                };
                let decorate = |_: &Path| Decoration::default();
                let outcome = show(&mut inner, given, &tree, &mut filter, view, &decorate);
                offsets.push(outcome.scroll);
            });
            output.drop_without_applying_deltas();
        }
        let _ = std::fs::remove_dir_all(&folder);

        let first = offsets[0];
        assert!(first > 0.0, "the list was scrolled to its end: {offsets:?}");
        for offset in &offsets {
            assert!(
                (offset - first).abs() < 0.5,
                "a list at its end moved while the wheel turned: {offsets:?}",
            );
        }
    }
}
