//! A string of markdown, drawn as markdown.
//!
//! `task-28`: "The description, comments, etc should have icons to view as raw, or as markdown, if there is the
//! markdown plugin installed (there is)."
//!
//! One correction to the premise, because the whole design rests on it: **there is no markdown plugin.**
//! `crates/unluminous-app/plugins/` holds agent-tasks, css, html, javascript, mermaid, rust and typescript, and
//! markdown is built into `unluminous-core` — `unluminous_core::markdown::render` is what the editor's own preview is made
//! of. So a rendered view is always available and there is nothing to check for. What the plugins supply to a
//! preview is syntax colouring inside a fenced code block, and that is a decoration on the rendered view rather
//! than a condition of it.
//!
//! ## Nothing here renders markdown
//!
//! `unluminous_core::markdown::render` turns the source into the same three things a document holds — a rope, its
//! character styles and its paragraph styles — so `unluminous_core::layout` lays it out and
//! `components::editor_view::paint_text` paints it. This module is the join between them, and it exists because
//! `UnluminousApp::refresh_preview` is the only other place that made that join and it needs a tab: it reads the
//! tab's scroll, its zoom anchor, its folds and its caret history, all of which live on `OpenFile`. A ticket's
//! description has none of those and does not want them.
//!
//! ## What a rendered view here does not have, and why
//!
//! **Pictures and Mermaid diagrams.** `UnluminousApp::refresh_preview` resolves those in two further passes that
//! decode an image and lay a diagram out, and both need the window: the first uploads a texture to the graphics
//! card and the second measures a font. A description with an image in it shows that paragraph's alt text.
//! `plugin.limitations` says so.

use egui::{Pos2, Rect};
use unluminous_core::{layout, Layout, Rope};

use crate::services::text_renderer::TextRenderer;

/// Where a code background goes: the paragraphs a fenced block covers, and the bytes an inline span
/// covers.
///
/// **`unluminous_core::markdown` already answers both** — `Preview::panels` and `Preview::code_spans` —
/// and the editor's own preview paints a panel behind the first and a chip behind the second. This
/// module was throwing them away, so a fence in a plugin's markdown was a line of coloured text
/// floating on the surface behind it and inline code was a word in a different colour. It is the same
/// two questions asked of the same reader; only the painting was missing.
#[derive(Debug, Default, Clone)]
pub struct CodeBackgrounds {
    /// One `start..end` of paragraph numbers a fenced block covers.
    pub panels: Vec<std::ops::Range<usize>>,
    /// One `start..end` of bytes an inline span covers.
    pub spans: Vec<std::ops::Range<usize>>,
}

/// A rendered piece of markdown: the text it came to, and where every line of it goes.
///
/// Held by the caller between frames, because rendering and laying out is the expensive half and neither the
/// source nor the width changes on most frames. [`Rendered::stale`] is what asks whether it has to be done again.
pub struct Rendered {
    /// The text the markdown came to, which is what a selection would be measured against.
    pub text: Rope,
    pub layout: Layout,
    /// Where the code backgrounds go, so a fence reads as a block rather than as coloured text.
    pub code: CodeBackgrounds,
    /// The source this was made from, so the caller can tell when it has changed.
    source: String,
    /// The width it was laid out at, for the same reason.
    width: f32,
    /// The colours it was coloured with. A change of theme changes these and nothing else, so a cache that
    /// asked only about the source and the width went on drawing the old theme's words until something
    /// changed the width, which is `task-2219`'s "the font colours don't update unless I resize".
    colors: Colors,
    /// The point size and family it was set in, for the same reason.
    size: f32,
    family: String,
    /// Where the links are and where each goes, in order. See [`show_with`]. `task-2255`.
    pub links: Vec<unluminous_core::markdown::PreviewLink>,
}

impl std::fmt::Debug for Rendered {
    /// Written by hand because a `Layout` is a screenful of glyph positions and printing it says nothing.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Rendered")
            .field("lines", &self.layout.lines.len())
            .field("width", &self.width)
            .finish()
    }
}

impl Rendered {
    /// True when `source` or `width` is not what this was made from, so it has to be made again.
    ///
    /// Half a point of tolerance on the width, which is what `UnluminousApp::refresh_preview` uses: a pane whose
    /// width wobbles by a fraction of a point while a divider settles must not re-lay a description every frame.
    pub fn stale(&self, source: &str, width: f32) -> bool {
        self.source != source || (self.width - width).abs() >= 0.5
    }

    /// Whether it was set in different colours, a different size or a different family from these.
    fn set_differently(&self, colors: Colors, size: f32, family: &str) -> bool {
        self.colors != colors || (self.size - size).abs() > f32::EPSILON || self.family != family
    }

    /// How tall it is, which is what a caller scrolling it needs to know.
    pub fn height(&self) -> f32 {
        self.layout.lines.last().map(|line| line.y + line.height).unwrap_or(0.0)
    }

    /// The band the letters really occupy, measured from the top of the layout.
    ///
    /// **Not `0.0 .. height()`.** A line is taller than the glyphs on it: the baseline sits `ascent`
    /// from the top of the line and every scrap of extra leading — the font's line gap, the reading
    /// leading Unluminous adds for prose and the paragraph's own spacing — is added *below* it. That
    /// is `components::gutter::text_band`'s own sentence, made about a whole block rather than about
    /// one line.
    pub fn ink(&self) -> (f32, f32) {
        match (self.layout.lines.first(), self.layout.lines.last()) {
            (Some(first), Some(last)) => {
                (first.y + first.baseline - first.ascent, last.y + last.baseline + last.descent)
            }
            _ => (0.0, self.height()),
        }
    }

    /// How far down to draw this block for its letters to sit in the middle of the [`height`](Self::height)
    /// points reserved for it.
    ///
    /// A caller that pads a block equally above and below and then draws it at the top has padded the
    /// *line boxes* rather than the words, so the words sit high — by more the larger the type.
    /// `task-2060` reported that of a message in the chat pane: *"The text in a message isnt perfectly
    /// vertically aligned."* Never negative, so a block can only ever be nudged down into the air that
    /// is already below it.
    pub fn centring(&self) -> f32 {
        let (top, bottom) = self.ink();
        (((self.height() - bottom) - top) / 2.0).max(0.0)
    }
}

/// What the rendered text is coloured with, which the caller takes from its own palette.
///
/// A struct rather than five arguments because the list had reached the length at which a caller starts passing
/// them in the wrong order, which is the reason `explorer::View` is one too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Ordinary text.
    pub text: egui::Color32,
    /// Headings.
    pub strong: egui::Color32,
    /// Inline code and code blocks.
    pub code: egui::Color32,
    /// A link's text.
    pub link: egui::Color32,
    /// A block quote, a list's bullets, and a table's rules.
    pub quiet: egui::Color32,
    /// A horizontal rule.
    pub rule: egui::Color32,
}

/// Render `source` as markdown and lay it out to `width`.
///
/// `highlighter` colours the inside of a fenced code block. `None` leaves code in the code colour, which is what
/// a caller with no access to the plugins passes.
pub fn render(
    source: &str,
    renderer: &TextRenderer,
    family: &str,
    size: f32,
    colors: Colors,
    width: f32,
    highlighter: Option<&dyn unluminous_core::CodeHighlighter>,
) -> Rendered {
    let of = |color: egui::Color32| unluminous_core::Color::rgb(color.r(), color.g(), color.b());
    let base = unluminous_core::CharStyle {
        family: family.into(),
        size,
        color: of(colors.text),
        ..unluminous_core::CharStyle::default()
    };
    let mono = renderer.monospaced_family();
    // How many characters of the code font fit across the width, which is the one measurement a table takes.
    // Everything else about a table is integer arithmetic over characters inside `unluminous_core`.
    let code = unluminous_core::CharStyle {
        family: mono
            .as_deref()
            .map(Into::into)
            .unwrap_or_else(|| std::sync::Arc::clone(&base.family)),
        size: base.size * 0.95,
        ..unluminous_core::CharStyle::default()
    };
    let advance = unluminous_core::FontMetrics::advance(renderer, "M", &code).max(1.0);
    let preview = unluminous_core::markdown::render(
        source,
        &unluminous_core::PreviewOptions {
            base: base.clone(),
            colors: unluminous_core::PreviewColors {
                text: of(colors.strong),
                code: of(colors.code),
                link: of(colors.link),
                quiet: of(colors.quiet),
                rule: of(colors.rule),
            },
            mono,
            columns: (width / advance).floor().max(16.0) as usize,
            highlighter,
        },
    );
    let laid = layout(&preview.text, &preview.chars, &preview.paragraphs, renderer, width);
    let code = CodeBackgrounds {
        panels: preview.panels.iter().map(|panel| panel.paragraphs.clone()).collect(),
        spans: preview.code_spans.clone(),
    };
    Rendered {
        text: preview.text,
        layout: laid,
        code,
        source: source.to_owned(),
        width,
        colors,
        size,
        family: family.to_owned(),
        links: preview.links.clone(),
    }
}

/// Paint `rendered` into `area`, scrolled down by `scroll`, and answer how tall it is.
///
/// Only the lines inside `area` are painted, which `editor_view::paint_text` decides from the clip rectangle —
/// so a description of a thousand lines costs a screenful, the property `tasks/task-1666-performance-tdd.md`
/// records for the editing area itself.
pub fn show(
    ui: &mut egui::Ui,
    area: Rect,
    rendered: &Rendered,
    renderer: &TextRenderer,
    scroll: f32,
) -> f32 {
    show_with(ui, area, rendered, renderer, scroll, None)
}

/// The same, with the two colours a code background is painted in.
///
/// `None` paints none, which is what this drew before and what a caller with nothing to say about
/// code still gets. The colours are the caller's rather than this module's for the reason the whole
/// `Colors` value is: a component in Unluminous is handed the palette rather than reaching for one.
pub fn show_with(
    ui: &mut egui::Ui,
    area: Rect,
    rendered: &Rendered,
    renderer: &TextRenderer,
    scroll: f32,
    code: Option<CodeColors>,
) -> f32 {
    if let Some(colours) = code {
        paint_the_code_backgrounds(ui, area, rendered, scroll, colours);
    }
    let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(area));
    // **Intersected with what the caller was already clipped to, rather than replacing it.**
    // `Ui::set_clip_rect` sets outright, so a block whose rectangle reaches past the pane it is drawn
    // in — a message scrolled half out of a chat, which is the ordinary case — painted its text over
    // whatever was above the scrolling area. Measured on a real window in `task-1767`, where a message
    // scrolled off the top was drawn across the pane's own header.
    clipped.set_clip_rect(area.intersect(ui.clip_rect()));
    let origin = Pos2::new(area.left(), area.top() - scroll);
    crate::components::text_view::paint_text(
        &clipped,
        renderer,
        &rendered.text,
        &rendered.layout,
        origin,
    );
    follow_a_link(&clipped, rendered, origin);
    rendered.height()
}

fn selected_block() -> egui::Id {
    egui::Id::new("unluminous-markdown-selected-block")
}

/// Whether the selectable words kept under `id` are being pressed on now, which is a selection being made.
/// What a caller that scrolls the words asks before it scrolls them for a drag held past its edge
/// (`editor_view::held_drag_scroll`, `task-2375`).
pub fn selecting_in(ctx: &egui::Context, id: egui::Id) -> bool {
    crate::components::text_view::words_hold_the_selection(ctx) == Some(id.with("markdown-words"))
}

/// Paint `rendered` as [`show_with`] does, with words a person can select: a drag selects, a double click
/// selects a word and a triple click a line, `Ctrl`/`Cmd`+`C` copies, and the selected words are answered so a
/// caller's right click menu can offer them.
///
/// `task-2255`: *"Many of our text inputs, areas, and other places we render text are hard to select."* A
/// ticket's description and its comments were painted words with nothing behind them. This is the chat's own
/// arrangement (`components::agent_chat::message`) moved here, so any caller has it: the selection is
/// `editor_view::read_pointer`'s reading over the block's own layout, kept in egui's memory under `id`, and only
/// one block in the window holds a selection at a time, so a copy has one answer.
///
/// @param id - what this block's selection is kept under, unique in the window
pub fn show_selectable(
    ui: &mut egui::Ui,
    area: Rect,
    rendered: &Rendered,
    renderer: &TextRenderer,
    scroll: f32,
    code: Option<CodeColors>,
    id: egui::Id,
) -> Option<String> {
    show_selectable_from(ui, area, area, rendered, renderer, scroll, code, id)
}

/// The same, with a press anywhere in `reach` taken as a press on the words, so a drag that begins in the
/// padding round them selects from the nearest letter. `reach` is usually the well the words are drawn in.
/// `task-2317`.
#[allow(clippy::too_many_arguments)]
pub fn show_selectable_from(
    ui: &mut egui::Ui,
    area: Rect,
    reach: Rect,
    rendered: &Rendered,
    renderer: &TextRenderer,
    scroll: f32,
    code: Option<CodeColors>,
    id: egui::Id,
) -> Option<String> {
    let origin = Pos2::new(area.left(), area.top() - scroll);
    let sensed = reach.union(area).intersect(ui.clip_rect());
    let response = ui.interact(sensed, id.with("markdown-words"), egui::Sense::click_and_drag());
    let held = ui.ctx().data(|data| data.get_temp::<egui::Id>(selected_block())) == Some(id);
    let was: Option<unluminous_core::Selection> =
        held.then(|| ui.ctx().data(|data| data.get_temp(id.with("markdown-selection")))).flatten();
    let picked = crate::components::text_view::read_pointer(
        &response,
        &rendered.layout,
        &rendered.text,
        origin,
        was.unwrap_or_else(|| unluminous_core::Selection::caret(0)),
    );
    if let Some(selection) = picked {
        ui.ctx().data_mut(|data| {
            data.insert_temp(id.with("markdown-selection"), selection);
            data.insert_temp(selected_block(), id);
        });
    }
    let selection = picked.or(if held { was } else { None });
    if let Some(selection) = selection {
        crate::components::text_view::paint_behind(
            ui,
            &rendered.layout,
            origin,
            selection.range(),
            crate::theme::color::text_selection(),
            2.0,
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    let height = show_with(ui, area, rendered, renderer, scroll, code);
    let words = selection
        .filter(|selection| !selection.range().is_empty())
        .map(|selection| rendered.text.byte_slice(selection.range()));
    // `Ctrl`/`Cmd`+`C` arrives as an `Event::Copy`, which a text box with the keyboard answers for itself.
    if let Some(words) = &words {
        if !crate::components::controls::text_box_has_the_keyboard(ui.ctx()) {
            let took = ui.input_mut(|input| {
                let before = input.events.len();
                input.events.retain(|event| !matches!(event, egui::Event::Copy));
                before != input.events.len()
            });
            if took {
                ui.ctx().copy_text(words.clone());
            }
        }
    }
    let _ = height;
    words
}

/// Where the link under the pointer goes, measured in `ui`'s own points, or `None`.
///
/// The pointer has to be on the link's own words: `Layout::offset_at` answers with the nearest offset
/// wherever the pointer is, so the rectangles the link's bytes cover are what decide.
fn link_under_the_pointer<'a>(
    ui: &egui::Ui,
    rendered: &'a Rendered,
    origin: Pos2,
) -> Option<&'a str> {
    if rendered.links.is_empty() {
        return None;
    }
    let at = crate::components::controls::pointer_in(ui)?;
    if !ui.clip_rect().contains(at) {
        return None;
    }
    let local = at - origin;
    let offset = rendered.layout.offset_at(local.x, local.y);
    let first = rendered.links.partition_point(|link| link.bytes.end <= offset);
    let link = rendered.links.get(first)?;
    let near = link.bytes.start.saturating_sub(1)..link.bytes.end + 1;
    if !near.contains(&offset) {
        return None;
    }
    let on_it = rendered
        .layout
        .selection_rects(link.bytes.clone())
        .iter()
        .any(|rect| rect.contains(local.x, local.y));
    on_it.then_some(link.target.as_str())
}

fn clicked_link() -> egui::Id {
    egui::Id::new("unluminous-markdown-link-clicked")
}

/// A click on a link in any rendered Markdown opens it in a browser tab (`task-2255`: *"Many of the spot where
/// links are rendered, in agent chat, in agent tasks, comments, etc, should all be clickable and open the link in
/// a new unluminous browser tab."*).
///
/// **One place, so every caller has it**: the chat's messages, a ticket's description and comments, the
/// Designer's notes and anything drawn with this module later. The pointer becomes a hand over a link, and a
/// click that was not the end of a drag is recorded in egui's memory for the window to act on once the frame is
/// drawn, through [`take_the_clicked_link`]. Opening a tab half way through drawing a pane would change what the
/// rest of the pane is drawn from. A click while a menu is open is the click that closes the menu, so it opens
/// nothing.
fn follow_a_link(ui: &egui::Ui, rendered: &Rendered, origin: Pos2) {
    let Some(target) = link_under_the_pointer(ui, rendered, origin) else { return };
    let ctx = ui.ctx();
    // **Only from the layer in front at the pointer**, so a link under a modal or a popup is not clicked through
    // it. Asked of the layer under the pointer rather than of whether any popup is open anywhere (`task-2263`):
    // `Popup::is_any_open` is one answer for the whole window, so a dropdown or a menu left open in another pane, or
    // one whose owner had stopped drawing it, made every link in the chat do nothing while the pointer was a hand.
    let pointer = ctx.pointer_interact_pos().or_else(|| ctx.pointer_hover_pos());
    if let Some(top) = pointer.and_then(|at| ctx.layer_id_at(at)) {
        // **A canvas node's layer is a sublayer with no area of its own** (`task-2786`), so the layer egui finds at
        // the pointer over a node is the pane's, the node's parent. Asked only about the node's own layer, every
        // link in a chat node on the Realm was dead: no hand, no click and no right click menu.
        let parent = ctx.memory(|memory| memory.areas().parent_layer(ui.layer_id()));
        if top != ui.layer_id() && Some(top) != parent {
            return;
        }
    }
    if let Some(top) = crate::components::modal::the_open_one(ctx) {
        if ui.layer_id().id != top {
            return;
        }
    }
    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    // **egui's own answer to "was that a click"** (`task-2261`). This asked for the press's start time on the
    // frame the button came up, and egui clears it on that very frame, so no click on a link ever counted:
    // *"the agent often replies with links in the message, but I can't click them."* `primary_clicked` is a
    // release that was not a drag and came soon enough after the press.
    let clicked = ctx.input(|input| input.pointer.primary_clicked());
    if clicked {
        ask_to_open_a_link(ctx, target);
    }
    // **A right click offers where to open it** (`task-2263`): *"I should be able to right click any link and see
    // options to open in Unluminous Browser, or in default system browser."*
    if ctx.input(|input| input.pointer.secondary_clicked()) {
        if let Some(at) = ctx.pointer_interact_pos() {
            let menu =
                LinkMenu { at, target: target.to_owned(), opened: ctx.cumulative_frame_nr() };
            ctx.data_mut(|data| data.insert_temp(link_menu(), menu));
        }
    }
}

/// The right click menu on a link: where it was opened, the address, and the frame it was opened on.
#[derive(Debug, Clone, PartialEq, Default)]
struct LinkMenu {
    at: Pos2,
    target: String,
    opened: u64,
}

fn link_menu() -> egui::Id {
    egui::Id::new("unluminous-markdown-link-menu")
}

/// Whether a right click on a link opened the link menu this frame, so a caller with a right click menu of its
/// own, such as a chat message's, does not open that one on top of it.
pub fn the_link_menu_opened_this_frame(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<LinkMenu>(link_menu()))
        .is_some_and(|menu| menu.opened == ctx.cumulative_frame_nr())
}

/// What a row of the link menu asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkChoice {
    /// Open it in a browser tab in Unluminous.
    InATab(String),
    /// Open it in the person's own default browser.
    InTheDefaultBrowser(String),
    /// Put the address on the clipboard.
    Copy(String),
}

/// How wide the link menu is: three short rows.
const LINK_MENU_WIDTH: f32 = 240.0;

/// Draw the link menu when one is open, and answer the row that was chosen.
///
/// Drawn by the window once a frame after every pane, for the reason `components::toast` is: a menu has to sit
/// above whatever drew the link. The rows are `controls::menu_row`, so it looks like every other menu.
pub fn show_the_link_menu(ctx: &egui::Context) -> Option<LinkChoice> {
    let menu = ctx.data(|data| data.get_temp::<LinkMenu>(link_menu()))?;
    let mut chosen = None;
    let mut close = false;
    let style = ctx.global_style();
    let popup = egui::Popup::new(
        egui::Id::new("unluminous-link-menu"),
        ctx.clone(),
        menu.at,
        egui::LayerId::new(egui::Order::Foreground, egui::Id::new("unluminous-link-menu-layer")),
    )
    .kind(egui::PopupKind::Menu)
    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    .layout(egui::Layout::top_down_justified(egui::Align::Min))
    .frame(crate::components::controls::menu_frame_in(&style))
    .width(LINK_MENU_WIDTH);
    let target = menu.target.clone();
    if let Some(response) = popup.show(|ui| {
        let in_a_tab = format!("Open in New {} Tab", crate::product::current().name);
        let rows = [
            (in_a_tab.as_str(), LinkChoice::InATab(target.clone())),
            ("Open in Default Browser", LinkChoice::InTheDefaultBrowser(target.clone())),
            ("Copy Link Address", LinkChoice::Copy(target.clone())),
        ];
        for (label, choice) in rows {
            if crate::components::controls::menu_row(ui, label, "", true, false, 0.0) {
                chosen = Some(choice);
            }
        }
    }) {
        // The frame it opened on is the frame of the right click, which counts as a click outside a popup that did
        // not exist yet. Closing on it would close the menu the moment it opened.
        close |= response.response.should_close() && menu.opened != ctx.cumulative_frame_nr();
    }
    close |= chosen.is_some() || ctx.input(|input| input.key_pressed(egui::Key::Escape));
    if close {
        ctx.data_mut(|data| data.remove_temp::<LinkMenu>(link_menu()));
    }
    chosen
}

/// Open the link menu on `target` at `at`, which is what a right click on a link does. For a test and the window's
/// own command line, which cannot press the right mouse button on a word.
pub fn open_the_link_menu(ctx: &egui::Context, at: Pos2, target: &str) {
    let menu = LinkMenu { at, target: target.to_owned(), opened: ctx.cumulative_frame_nr() };
    ctx.data_mut(|data| data.insert_temp(link_menu(), menu));
}

/// The address the link menu is open on, when it is open.
pub fn the_link_menu_target(ctx: &egui::Context) -> Option<String> {
    ctx.data(|data| data.get_temp::<LinkMenu>(link_menu())).map(|menu| menu.target)
}

/// Ask the window to open `target` in a browser tab once this frame has been drawn. What a click on a link in
/// rendered Markdown does, and what `Ctrl`/`Cmd` with a click on an address in a terminal does.
pub fn ask_to_open_a_link(ctx: &egui::Context, target: &str) {
    let target = target.to_owned();
    ctx.data_mut(|data| data.insert_temp(clicked_link(), target));
}

/// The link a click in rendered Markdown asked for this frame, taken so it is opened once.
pub fn take_the_clicked_link(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|data| data.remove_temp::<String>(clicked_link()))
}

/// What a code background is painted in: a fenced block's panel and an inline span's chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeColors {
    pub panel: egui::Color32,
    pub chip: egui::Color32,
    pub radius: u8,
}

/// Paint a panel behind every fenced block and a chip behind every inline span.
///
/// **Behind**, which is why it runs before the text: the painter takes shapes in the order they
/// arrive, so a background added afterwards would cover the words it is a background for.
fn paint_the_code_backgrounds(
    ui: &mut egui::Ui,
    area: Rect,
    rendered: &Rendered,
    scroll: f32,
    colours: CodeColors,
) {
    let painter = ui.painter_at(area.intersect(ui.clip_rect()));
    let top = area.top() - scroll;
    let radius = egui::CornerRadius::same(colours.radius);
    for block in &rendered.code.panels {
        // A block is a run of paragraphs, and a paragraph's lines are contiguous — so the panel is
        // the band from the first line's top to the last line's bottom, drawn the whole width so a
        // fence reads as a block rather than as text that happens to be in another font.
        let lines: Vec<&unluminous_core::PlacedLine> =
            rendered.layout.lines.iter().filter(|line| block.contains(&line.paragraph)).collect();
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
            continue;
        };
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(area.left(), top + first.y - 3.0),
                Pos2::new(area.right(), top + last.y + last.height + 3.0),
            ),
            radius,
            colours.panel,
        );
    }
    for span in &rendered.code.spans {
        // An inline span may wrap, so it is painted a line at a time — the part of each line the
        // span covers, which is what `selection_rects_in` already answers for a selection.
        for chip in rendered.layout.selection_rects_in(0..rendered.layout.lines.len(), span.clone())
        {
            // `unluminous_core`'s rectangle is a position and a size, and it is in the layout's own
            // coordinates; the chip is that moved to where the text really is, and widened a little
            // either side so a word does not touch the edge of its own background.
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(area.left() + chip.x - 2.0, top + chip.y),
                    egui::Vec2::new(chip.width + 4.0, chip.height),
                ),
                radius,
                colours.chip,
            );
        }
    }
}

/// The rendered markdown a ticket is showing, kept between frames and keyed by what it is.
///
/// Rendering and laying out is the expensive half — a parse, a style span per run and a line per wrapped line —
/// and neither the source nor the width changes on most frames. So it is done when one of them does and not
/// otherwise, which is exactly what `UnluminousApp::refresh_preview` does for a file. `tasks/agent-tasks-ui-tdd.md` §6
/// is about the cost of this board doing work once a frame that it did not need to do; this is that lesson
/// applied to the one thing added since.
///
/// The keys are `description` and `comment-<id>`, so a ticket's description and its comments share one cache and
/// one code path. [`Cache::forget`] is called when the ticket that is open changes, because a key that names
/// another ticket's comment is a render nobody will ask for again.
#[derive(Default)]
pub struct Cache {
    made: std::collections::HashMap<String, Rendered>,
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Cache").field("entries", &self.made.len()).finish()
    }
}

impl Cache {
    /// The rendered `source` for `key`, rendering it again only if the source or the width has changed.
    #[allow(clippy::too_many_arguments)]
    pub fn rendered(
        &mut self,
        key: &str,
        source: &str,
        renderer: &TextRenderer,
        family: &str,
        size: f32,
        colors: Colors,
        width: f32,
        highlighter: Option<&dyn unluminous_core::CodeHighlighter>,
    ) -> &Rendered {
        let stale = self.made.get(key).is_none_or(|made| {
            made.stale(source, width) || made.set_differently(colors, size, family)
        });
        if stale {
            let made = render(source, renderer, family, size, colors, width, highlighter);
            self.made.insert(key.to_owned(), made);
        }
        self.made.get(key).expect("just rendered")
    }

    /// What the rendered text for `key` says between `range`, for a caller copying a selection.
    ///
    /// **The rendered text rather than the source**, which is the whole of what a selection means
    /// here: what somebody dragged across is the words as they are drawn, so a heading comes back
    /// without its hashes and a list item without its dash. Copying the *source* is a separate thing
    /// and has its own row on the menu.
    pub fn slice(&self, key: &str, range: std::ops::Range<usize>) -> Option<String> {
        let made = self.made.get(key)?;
        let end = range.end.min(made.text.len_bytes());
        let start = range.start.min(end);
        match start == end {
            true => None,
            false => Some(made.text.byte_slice(start..end)),
        }
    }

    /// How many bytes the rendered text for `key` has, which is what Select All selects.
    pub fn length(&self, key: &str) -> Option<usize> {
        self.made.get(key).map(|made| made.text.len_bytes())
    }

    /// Throw away everything, which is what changing which ticket is open means.
    pub fn forget(&mut self) {
        self.made.clear();
    }
}

#[cfg(test)]
mod tests_task_28 {
    use super::*;

    /// `task-28`: a description can be read as markdown rather than as its source.
    ///
    /// Rendering is `unluminous_core::markdown`'s, which has its own tests for what it produces. What this asserts is
    /// the join: a heading, a list, a fence and a table all come through as laid out lines, and a heading is
    /// **larger** than body text, which is the visible difference between the two views.
    #[test]
    fn markdown_becomes_laid_out_lines_and_a_heading_is_larger_than_the_prose() {
        let renderer = TextRenderer::new();
        let colors = Colors {
            text: egui::Color32::WHITE,
            strong: egui::Color32::WHITE,
            code: egui::Color32::GREEN,
            link: egui::Color32::BLUE,
            quiet: egui::Color32::GRAY,
            rule: egui::Color32::DARK_GRAY,
        };
        let source = "# A heading\n\nSome prose.\n\n- one\n- two\n\n```rust\nlet a = 1;\n```\n";
        let made = render(source, &renderer, "sans-serif", 14.0, colors, 400.0, None);
        assert!(
            made.layout.lines.len() >= 5,
            "a heading, prose, two items and a fence: {:?}",
            made
        );
        assert!(made.height() > 0.0);
        // The heading is the first line and is set larger than the prose under it, which is the whole point of
        // looking at it rendered.
        let heading = made.layout.lines.first().expect("the heading");
        let prose = made.layout.lines.get(1).expect("the prose");
        assert!(
            heading.height > prose.height,
            "a heading should stand taller than prose: {} against {}",
            heading.height,
            prose.height
        );
    }

    /// It is rendered again when the source or the width changes, and not otherwise. This is what keeps a ticket
    /// with a long description from re-laying it sixty times a second.
    #[test]
    fn the_same_source_at_the_same_width_is_rendered_once() {
        let renderer = TextRenderer::new();
        let colors = Colors {
            text: egui::Color32::WHITE,
            strong: egui::Color32::WHITE,
            code: egui::Color32::GREEN,
            link: egui::Color32::BLUE,
            quiet: egui::Color32::GRAY,
            rule: egui::Color32::DARK_GRAY,
        };
        let made = render("Some prose.", &renderer, "sans-serif", 14.0, colors, 400.0, None);
        assert!(!made.stale("Some prose.", 400.0), "nothing changed");
        assert!(!made.stale("Some prose.", 400.2), "a fraction of a point is not a change");
        assert!(made.stale("Some prose.", 500.0), "a different width has to be laid out again");
        assert!(made.stale("Other prose.", 400.0), "a different source has to be rendered again");
    }
}
