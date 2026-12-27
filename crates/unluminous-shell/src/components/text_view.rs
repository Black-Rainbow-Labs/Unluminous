//! Painting and picking laid out text: the glyphs, the range behind them, and what a press or a drag selects.
//!
//! The editing surface, a rendered Markdown document and a chat message are all this over a different layout.
//! Nothing here edits: a press gives back a selection, and what a key means belongs to whoever owns the text.

use egui::{Color32, Mesh, Pos2, Rect, Shape, Vec2};
use unluminous_core::{Layout, LayoutTextView, Rope, Selection};

use crate::services::text_renderer::TextRenderer;

/// Paint a laid out text, with no selection and no caret.
///
/// The Markdown preview uses this. It has no document behind it, only a layout, because it is produced from
/// the source rather than edited.
pub fn paint_text(
    ui: &egui::Ui,
    renderer: &TextRenderer,
    text: &Rope,
    layout: &Layout,
    text_origin: Pos2,
) -> usize {
    let painter = ui.painter();
    let text_view = LayoutTextView::new(layout, text);
    let to_screen = |x: f32, y: f32| Pos2::new(text_origin.x + x, text_origin.y + y);
    // Only the lines that fall inside what is being drawn into. The whole document used to be
    // collected and handed to egui as one mesh, which culls a mesh only against its bounding box —
    // and the bounding box of a whole document plainly overlaps the window, so every glyph in the
    // file was tessellated and uploaded to the graphics card on every frame. On a 169 kilobyte
    // source file that was 7 ms a frame against the 0.07 ms one screenful costs. See
    // `tasks/task-1666-performance-tdd.md` section 5.
    let visible = visible_lines(ui, layout, text_origin);

    // Every glyph on screen is collected first and the texture is uploaded afterwards. Doing it the
    // other way round draws the frame from a texture that does not yet hold the glyphs rasterised
    // during this very pass, and any letter appearing for the first time comes out blank.
    //
    // Collecting can itself fill the atlas and force it to be cleared, which moves the glyphs already
    // collected. When that happens the whole pass is repeated, because the alternative is drawing from
    // positions that no longer hold those glyphs.
    let mut placed: Vec<(Rect, egui::Rect, Color32)> = Vec::new();
    // The strokes of the box-drawing characters, which are drawn rather than lettered. See
    // `box_rules`.
    let mut rules: Vec<(Rect, Color32)> = Vec::new();
    for _ in 0..3 {
        let generation = renderer.generation();
        placed.clear();
        rules.clear();
        for line in &layout.lines[visible.clone()] {
            let baseline = line.y + line.baseline;
            for run in &line.runs {
                // Text is always painted fully opaque. The transparency slider fades the background
                // behind it and must never make the writing hard to read.
                let color = crate::theme::ink(run.style.color);
                for cluster in line.run_clusters(run) {
                    text_view.for_each_character(cluster, |character| {
                        // A rule is drawn rather than lettered, which is what
                        // `design/style-guide.md` already says about an icon. A box-drawing glyph
                        // cannot tile: its ink is an em box, the line it sits on is taller than
                        // that, and its bitmap is a whole pixel wider than its advance. So a rule
                        // made of them came out dotted across, and a column of them came out as a
                        // row of ticks. Drawn into the cell instead, a table's grid and a quote's
                        // bar join up exactly at any size and any line height. See `box_rules`.
                        if let Some(cell) = box_rules(character) {
                            let at = to_screen(cluster.x, line.y);
                            paint_a_box_cell(
                                &mut rules,
                                cell,
                                at,
                                cluster.advance,
                                line.height,
                                color,
                            );
                            return;
                        }
                        let Some(glyph) = renderer.glyph(character, &run.style) else {
                            return; // a space, or a character this font has no shape for
                        };
                        // Snap the glyph to whole pixels. A glyph is drawn at exactly the size it was
                        // rasterised at, so landing it on a fraction of a pixel would resample it and
                        // soften every letter on screen.
                        //
                        // **Whole pixels, which are not whole points inside a node**: on the canvas the layer
                        // carries the camera, so rounding to points would fight the scaling and space the
                        // letters unevenly. `Crispness::snap` is that arithmetic — `task-1907`.
                        let at = to_screen(cluster.x + glyph.offset.x, baseline + glyph.offset.y);
                        let at = renderer.crispness().snap(at);
                        placed.push((Rect::from_min_size(at, glyph.size), glyph.uv, color));
                    });
                }
            }
        }
        if renderer.generation() == generation {
            break;
        }
    }

    for (rect, colour) in &rules {
        painter.rect_filled(*rect, 0.0, *colour);
    }

    let texture = renderer.texture(ui.ctx());
    let mut mesh = Mesh::with_texture(texture);
    let count = placed.len();
    for (rect, uv, color) in placed {
        mesh.add_rect_with_uv(rect, uv, color);
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }

    for (rect, color) in layout.decorations_in(visible, renderer) {
        painter.rect_filled(
            Rect::from_min_size(to_screen(rect.x, rect.y), Vec2::new(rect.width, rect.height)),
            0.0,
            crate::theme::ink(color),
        );
    }
    count
}

/// The presses of the primary button made in a row: when the last one was, where, and how many there
/// have been. Kept in egui's memory under [`presses_key`] and brought up to date once a pass.
#[derive(Clone, Copy, Debug, Default)]
struct Presses {
    /// The pass this was last brought up to date in.
    pass: u64,
    /// The input time of the last press.
    time: f64,
    /// Where the last press was, in the window's points.
    at: Pos2,
    /// One for a single press, two for the second of a double click, three for a triple.
    count: u8,
}

fn presses_key() -> egui::Id {
    egui::Id::new("unluminous-presses-in-a-row")
}

fn words_holder_key() -> egui::Id {
    egui::Id::new("unluminous-words-hold-the-selection")
}

/// Which words that can be read but not typed into took the last press of the primary button: a chat
/// message, the Markdown preview, a ticket's comment (`task-2374`).
///
/// The selection a person made last is the one a copy is about. Words like these are not an egui widget that
/// holds the keyboard, so nothing else said that they were the last thing selected: the editing area, which
/// still held the window's keyboard, answered `Ctrl+C` with its own line as well, and on macOS `Edit -> Copy`,
/// which is what `Cmd+C` is there, went to the document and never reached the words. Set by [`read_pointer`]
/// on the press, and cleared by the next press anywhere, at the top of the frame in [`presses_in_a_row`].
pub fn words_hold_the_selection(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|data| data.get_temp::<egui::Id>(words_holder_key()))
}

/// How many presses in a row the latest press of the primary button is: one, two for the second press of
/// a double click, three for the third (`task-2374`).
///
/// **Counted on the press, not on the release.** egui calls a click a double click when the second click
/// is *released*, so a word appeared under the pointer only after the button came back up, and a drag after
/// the second press selected letters instead of words. Every editor and browser selects the word on the
/// second press and extends by whole words while the button is held, and *"I also still find it difficult
/// to select pieces of text through double click"* was the difference. Two presses are a pair when the
/// second comes within egui's `max_double_click_delay` of the first, which the window sets to the operating
/// system's own interval, and within `max_click_dist` of it.
///
/// It is idempotent within a pass, so the window calls it once at the top of a frame, which keeps the
/// count right for presses no text area was drawn under, and every text area may ask it again.
pub fn presses_in_a_row(ctx: &egui::Context) -> u8 {
    let pass = ctx.cumulative_pass_nr();
    let key = presses_key();
    let mut presses = ctx.data(|data| data.get_temp::<Presses>(key)).unwrap_or_default();
    if presses.pass == pass {
        return presses.count;
    }
    // Every press in the frame, not only the last: a slow frame can hold both presses of a double click.
    let (pressed, time) = ctx.input(|input| {
        let pressed: Vec<Pos2> = input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            })
            .collect();
        (pressed, input.time)
    });
    let options = ctx.options(|options| options.input_options);
    presses.pass = pass;
    if !pressed.is_empty() {
        // A new press: whichever words it lands on say so while they are drawn this frame.
        ctx.data_mut(|data| data.remove::<egui::Id>(words_holder_key()));
    }
    for at in pressed {
        let close = presses.at.distance(at) <= options.max_click_dist;
        let soon = time - presses.time < options.max_double_click_delay;
        presses.count = match presses.count > 0 && close && soon {
            true => (presses.count + 1).min(3),
            false => 1,
        };
        presses.time = time;
        presses.at = at;
    }
    ctx.data_mut(|data| data.insert_temp(key, presses));
    presses.count
}

/// What a double or triple press does in a text area: the word or the line under the second or third press,
/// and while the button is held, whole words or lines out to the pointer.
///
/// `None` when the latest press was a single one, which the caller handles as a click or a drag. `Some(None)`
/// when this is a run of presses but nothing changes this frame, such as the release that ends it, which
/// must not put a caret down where the word was just selected.
pub fn multi_press(
    response: &egui::Response,
    layout: &Layout,
    text: &Rope,
    text_origin: Pos2,
) -> Option<Option<Selection>> {
    let count = presses_in_a_row(&response.ctx);
    if count < 2 {
        return None;
    }
    let key = response.id.with("multi-press-unit");
    // The time of the press that made the count, which is what ties a remembered word to this run of presses
    // rather than to an older one in the same area.
    let pressed_at = response.ctx.data(|data| data.get_temp::<Presses>(presses_key()))?.time;
    // A press and its release can arrive in one frame, in which case the area was clicked rather than held.
    let pressed_here = response.ctx.input(|input| input.pointer.primary_pressed())
        && (response.is_pointer_button_down_on() || response.clicked());
    let unit_at = |offset: usize| match count {
        2 => word_at(text, offset),
        _ => {
            let line = text.line_range(text.byte_to_line(offset));
            line.start..line.end.min(text.len_bytes())
        }
    };
    let pointer = response.interact_pointer_pos().or_else(|| response.hover_pos());
    if pressed_here {
        let local = pointer? - text_origin;
        let unit = unit_at(layout.character_at(local.x, local.y));
        response.ctx.data_mut(|data| data.insert_temp(key, (unit.clone(), pressed_at)));
        return Some(Some(Selection::new(unit.start, unit.end)));
    }
    // A run of presses that began in another area is not this one's to act on.
    let (anchor, at) =
        response.ctx.data(|data| data.get_temp::<(std::ops::Range<usize>, f64)>(key))?;
    if at != pressed_at {
        return None;
    }
    if !response.is_pointer_button_down_on() && !response.dragged() {
        // The release that ends the press, which egui reports as a click: the word stays selected.
        return (response.clicked() || response.drag_stopped()).then_some(None);
    }
    let local = pointer? - text_origin;
    let unit = unit_at(layout.character_at(local.x, local.y));
    Some(Some(match unit.start >= anchor.start {
        true => Selection::new(anchor.start, unit.end.max(anchor.end)),
        false => Selection::new(anchor.end, unit.start),
    }))
}

/// What the pointer did in a page that can be read but not typed into.
///
/// The Markdown preview is the one such page. It is a real `Layout` over a real rope — the same two
/// things the editing area has — so selecting in it is the same arithmetic; what it does not have is
/// a `Document`, because it is worked out from the source rather than edited. So this returns the
/// selection it would make and changes nothing, which is the rule every component in Unluminous follows.
///
/// A press puts the anchor down and clears what was selected, a drag extends it, a double click
/// takes the word and a triple click the line. A press or a drag with Shift held keeps the anchor that
/// was there and moves only the head, which is how every editor and browser extends a selection
/// (`task-2375`: *"common operations like shift+click doesn't select text to the remainder of the point I
/// click at"*). `None` means the pointer did nothing this frame.
pub fn read_pointer(
    response: &egui::Response,
    layout: &Layout,
    text: &Rope,
    text_origin: Pos2,
    selection: Selection,
) -> Option<Selection> {
    if response.is_pointer_button_down_on()
        && response.ctx.input(|input| input.pointer.primary_pressed())
    {
        response.ctx.data_mut(|data| data.insert_temp(words_holder_key(), response.id));
    }
    if let Some(made) = multi_press(response, layout, text, text_origin) {
        return made;
    }
    let pointer = response.interact_pointer_pos()?;
    let local = pointer - text_origin;
    let offset = layout.offset_at(local.x, local.y);
    let extend = response.ctx.input(|input| input.modifiers.shift);
    if extend && (response.drag_started() || response.clicked()) {
        return Some(Selection { anchor: selection.anchor, head: offset });
    }
    if response.triple_clicked() {
        let line = text.line_range(text.byte_to_line(offset));
        return Some(Selection::new(line.start, line.end.min(text.len_bytes())));
    }
    if response.double_clicked() {
        let word = word_at(text, layout.character_at(local.x, local.y));
        return Some(Selection::new(word.start, word.end));
    }
    if response.drag_started() {
        // Where the **press** was, not where the pointer is now. egui does not call a press a drag
        // until it has moved a few points, so by the frame that says a drag started the pointer has
        // already left the letter it was put down on — and the anchor belongs on that letter.
        //
        // **Mapped into the layer's own points** (`task-2317`). egui gives a response's pointer in the points of
        // the layer it is in, and the press origin in the window's. In a zoomed modal or a canvas node at any zoom
        // but one the two differ, so the anchor landed letters away from where the drag began: at 1.5 in the
        // ticket modal a drag from the `a` of `alpha` selected from the last `a`.
        let press = response
            .ctx
            .input(|input| input.pointer.press_origin())
            .map(|press| match response.ctx.layer_transform_from_global(response.layer_id) {
                Some(to_layer) => to_layer * press,
                None => press,
            })
            .unwrap_or(pointer);
        let from = press - text_origin;
        return Some(Selection::new(layout.offset_at(from.x, from.y), offset));
    }
    if response.dragged() {
        return Some(Selection { anchor: selection.anchor, head: offset });
    }
    if response.clicked() {
        return Some(Selection::caret(offset));
    }
    None
}

/// How far a view scrolls this frame while a drag that selects is held near or past its top or bottom
/// edge: positive to scroll down, negative to scroll up, nothing otherwise.
///
/// `task-2375`: *"in md preview I'm unable to select text that goes below the fold."* The selection already
/// followed the pointer below the view, because the layout covers the whole document, but nothing scrolled,
/// so the text past the bottom could not be seen while it was being selected and a selection could not
/// reach further than a pointer can be moved. Every editor and browser scrolls here, faster the further
/// the pointer is past the edge. The band starts [`DRAG_SCROLL_BAND`] points inside the edge, so a view
/// against the bottom of the screen, where the pointer cannot go any further, still scrolls.
///
/// It asks for another frame while it scrolls, because a pointer held still past the edge sends no event.
pub fn drag_scroll(response: &egui::Response, view: Rect) -> f32 {
    if !response.dragged_by(egui::PointerButton::Primary) {
        return 0.0;
    }
    let Some(at) = response.interact_pointer_pos() else { return 0.0 };
    scroll_toward(&response.ctx, view, at)
}

/// [`drag_scroll`] for words whose response the caller does not have: `holding` says whether the words were
/// pressed on and are still being selected, and the pointer is asked of `ui`'s own points, which a canvas
/// node or a zoomed modal transforms.
pub fn held_drag_scroll(ui: &egui::Ui, view: Rect, holding: bool) -> f32 {
    if !holding || !ui.input(|input| input.pointer.primary_down()) {
        return 0.0;
    }
    let Some(at) = crate::components::controls::pointer_in(ui) else { return 0.0 };
    scroll_toward(ui.ctx(), view, at)
}

/// How far to scroll `view` this frame for a held drag at `at`, asking for another frame while it scrolls.
fn scroll_toward(ctx: &egui::Context, view: Rect, at: Pos2) -> f32 {
    let past = match at.y {
        y if y > view.bottom() - DRAG_SCROLL_BAND => y - (view.bottom() - DRAG_SCROLL_BAND),
        y if y < view.top() + DRAG_SCROLL_BAND => y - (view.top() + DRAG_SCROLL_BAND),
        _ => return 0.0,
    };
    let seconds = ctx.input(|input| input.stable_dt).clamp(0.0, 0.1);
    ctx.request_repaint();
    drag_scroll_speed(past) * seconds
}

/// How far inside a view's top and bottom edge a held drag starts to scroll it, in points.
pub const DRAG_SCROLL_BAND: f32 = 12.0;

/// How fast a held drag scrolls a view, in points a second, for a pointer `past` points into the band or
/// beyond it: negative above the view and positive below. A slow crawl near the edge, so a line can be
/// reached exactly, and quicker the further the pointer goes, up to a screenful or two a second.
pub fn drag_scroll_speed(past: f32) -> f32 {
    let speed = (150.0 + past.abs() * 18.0).min(4000.0);
    speed * past.signum()
}

/// Which of the three kinds a double click selects runs of a character is: a word character (a letter, a digit
/// or the underscore), a space or a tab, or anything else. Shared with every text box's double click,
/// `controls::run_of_characters`. `task-2280`.
pub fn character_kind(c: char) -> u8 {
    match c {
        c if c.is_alphanumeric() || c == '_' => 0,
        ' ' | '\t' => 1,
        _ => 2,
    }
}

/// What a double click on the character starting at `offset` selects.
///
/// `offset` is the start of the character **under the pointer**, which is `Layout::character_at`, not the
/// nearest gap between two characters (`task-2280`: *"Double clicking for text/word selection still feels
/// off."* A click on the right half of a space took the word after it, and one on the right half of a dot
/// in `foo.bar` took `bar`).
///
/// The run of characters of the same kind around it, the way VS Code and a browser do it: a word is
/// letters, digits and the underscore, which is the rule the editing area's own word movement follows;
/// spaces and tabs are a run of their own; and anything else, such as `::`, `->` or `===`, is a run of
/// punctuation. A click past the end of a line takes what is at the end of it. The search is inside the
/// line rather than the whole rope, because a preview is one long rope and a line is the most a word can
/// span.
pub fn word_at(text: &Rope, offset: usize) -> std::ops::Range<usize> {
    let line = text.line_range(text.byte_to_line(offset));
    let body = text.byte_slice(line.clone());
    let content = body.trim_end_matches(['\r', '\n']);
    if content.is_empty() {
        return line.start..line.start;
    }
    let mut at = offset.saturating_sub(line.start).min(content.len());
    while !content.is_char_boundary(at) {
        at -= 1;
    }
    if at == content.len() {
        at = content.char_indices().next_back().map_or(0, |(index, _)| index);
    }
    let kind = character_kind;
    let under = content[at..].chars().next().map_or(0, kind);
    let start = content[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| kind(*c) == under)
        .last()
        .map_or(at, |(index, _)| index);
    let end = content[at..]
        .char_indices()
        .find(|(_, c)| kind(*c) != under)
        .map_or(content.len(), |(index, _)| at + index);
    line.start + start..line.start + end
}

/// Paint one range behind the text, which is what a selection and a code chip both are.
pub fn paint_behind(
    ui: &egui::Ui,
    layout: &Layout,
    text_origin: Pos2,
    range: std::ops::Range<usize>,
    color: Color32,
    rounding: f32,
) {
    if range.is_empty() {
        return;
    }
    let visible = visible_lines(ui, layout, text_origin);
    for rect in layout.selection_rects_in(visible, range) {
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(text_origin.x + rect.x, text_origin.y + rect.y),
                Vec2::new(rect.width, rect.height),
            ),
            rounding,
            color,
        );
    }
}

/// Which part of a cell each of a box-drawing character's two strokes covers.
///
/// `None` for a stroke the character does not have; `Some((from, to))` as fractions of the cell, so
/// `(0.0, 1.0)` is right across it and `(0.5, 1.0)` is from the middle to the right or bottom edge.
/// That is the whole of what a corner is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BoxCell {
    across: Option<(f32, f32)>,
    down: Option<(f32, f32)>,
}

/// What the eleven box-drawing characters Unluminous writes are made of.
///
/// Only those: a rule, a quote's bar, and the ten pieces of a table's grid. Anything else in the
/// block is left to the font, because a character with a curve, a double line or a deliberate dash
/// in it is not two rectangles.
fn box_rules(character: char) -> Option<BoxCell> {
    let all = Some((0.0, 1.0));
    let first = Some((0.0, 0.5));
    let second = Some((0.5, 1.0));
    let cell = match character {
        '\u{2500}' => BoxCell { across: all, down: None },
        '\u{2502}' => BoxCell { across: None, down: all },
        '\u{250C}' => BoxCell { across: second, down: second },
        '\u{2510}' => BoxCell { across: first, down: second },
        '\u{2514}' => BoxCell { across: second, down: first },
        '\u{2518}' => BoxCell { across: first, down: first },
        '\u{251C}' => BoxCell { across: second, down: all },
        '\u{2524}' => BoxCell { across: first, down: all },
        '\u{252C}' => BoxCell { across: all, down: second },
        '\u{2534}' => BoxCell { across: all, down: first },
        '\u{253C}' => BoxCell { across: all, down: all },
        _ => return None,
    };
    Some(cell)
}

/// Put one cell's strokes into the list, joining each to the one before it where they touch.
///
/// Every edge is snapped to a whole pixel, and the bottom of one line is the top of the next by
/// construction, so a bar down a quote or a column of a table is continuous however tall the lines
/// are. A run of the same rule becomes one rectangle rather than forty-eight.
fn paint_a_box_cell(
    rules: &mut Vec<(Rect, Color32)>,
    cell: BoxCell,
    at: Pos2,
    width: f32,
    height: f32,
    color: Color32,
) {
    // A hairline at the ordinary reading size and thicker as the text grows, so a grid stays a grid
    // rather than becoming a fence.
    let thickness = (height * 0.05).round().max(1.0);
    let middle_x = (at.x + width / 2.0 - thickness / 2.0).round();
    let middle_y = (at.y + height / 2.0 - thickness / 2.0).round();
    if let Some((from, to)) = cell.across {
        let left = if from == 0.0 { at.x.floor() } else { middle_x };
        let right = if to == 1.0 { (at.x + width).ceil() } else { middle_x + thickness };
        add_rule(
            rules,
            Rect::from_min_max(Pos2::new(left, middle_y), Pos2::new(right, middle_y + thickness)),
            color,
        );
    }
    if let Some((from, to)) = cell.down {
        let top = if from == 0.0 { at.y.round() } else { middle_y };
        let bottom = if to == 1.0 { (at.y + height).round() } else { middle_y + thickness };
        add_rule(
            rules,
            Rect::from_min_max(Pos2::new(middle_x, top), Pos2::new(middle_x + thickness, bottom)),
            color,
        );
    }
}

/// Add a stroke, growing the one before it instead when the two are one line carried on.
fn add_rule(rules: &mut Vec<(Rect, Color32)>, rect: Rect, color: Color32) {
    if let Some((last, colour)) = rules.last_mut() {
        let carried_on = *colour == color
            && (last.top() - rect.top()).abs() < 0.5
            && (last.bottom() - rect.bottom()).abs() < 0.5
            && (last.right() - rect.left()).abs() < 0.5;
        if carried_on {
            last.max.x = rect.max.x;
            return;
        }
    }
    rules.push((rect, color));
}

/// The lines of `layout` that fall inside what `ui` is drawing into.
///
/// The clip rectangle is what says where the pane is: every caller sets it before painting, because
/// text scrolled out of an editing area must not be drawn over the tabs above it. It is therefore
/// also the honest answer to "what can be seen", and one function so that the selection, the marks,
/// the glyphs and the rules cannot come to different answers about it.
pub fn visible_lines(ui: &egui::Ui, layout: &Layout, text_origin: Pos2) -> std::ops::Range<usize> {
    let clip = ui.painter().clip_rect();
    layout.visible_lines(clip.top() - text_origin.y, clip.bottom() - text_origin.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::text_renderer::TextRenderer;
    use unluminous_core::{layout, CharStyle, ParagraphStyles, Rope, StyleSpans};

    /// Draw into a context with no window and no graphics card behind it, and give back what the
    /// painter reported. egui's context is all on the processor: a texture handed to it is a delta to
    /// be uploaded later, so nothing here needs a device.
    fn painted(clip: Rect, text: &Rope, laid: &Layout, origin: Pos2) -> usize {
        let renderer = TextRenderer::new();
        let context = egui::Context::default();
        let mut placed = 0;
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(clip));
            inner.set_clip_rect(clip);
            placed = paint_text(&inner, &renderer, text, laid, origin);
        });
        output.drop_without_applying_deltas();
        placed
    }

    fn a_long_document(lines: usize) -> (Rope, Layout) {
        let text: String =
            (0..lines).map(|i| format!("line number {i} of the document\n")).collect();
        let rope = Rope::from_str(&text);
        let spans = StyleSpans::new(rope.len_bytes(), CharStyle::default());
        let paragraphs = ParagraphStyles::new(rope.len_lines());
        let laid = layout(&rope, &spans, &paragraphs, &TextRenderer::new(), 900.0);
        (rope, laid)
    }

    /// **Painting costs a screenful, not a document.**
    ///
    /// The painter used to walk every line in the file and hand egui one mesh holding every glyph in
    /// it. egui culls a mesh only against its bounding box, and the bounding box of a whole document
    /// plainly overlaps the window, so all of it was tessellated and uploaded to the graphics card
    /// sixty times a second. Before this was fixed, this test reported every glyph in the file.
    #[test]
    fn painting_a_long_document_costs_a_screenful() {
        let (rope, laid) = a_long_document(5000);
        let every = laid.lines.iter().map(|line| line.clusters().count()).sum::<usize>();
        assert!(every > 100_000, "the fixture is meant to be far larger than one screen");

        let window = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(900.0, 700.0));
        let placed = painted(window, &rope, &laid, Pos2::new(0.0, 0.0));
        assert!(placed > 0, "the top of the document is on the screen, so something is drawn");
        assert!(
            placed < every / 20,
            "a seven hundred point window holds a small part of a five thousand line file, \
             so nothing like {every} glyphs should be placed for it: {placed} were"
        );
    }

    /// Scrolled a long way down, the same is true and the glyphs drawn are the ones down there.
    #[test]
    fn painting_a_document_scrolled_down_costs_the_same_screenful() {
        let (rope, laid) = a_long_document(5000);
        let window = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(900.0, 700.0));
        let every = laid.lines.iter().map(|line| line.clusters().count()).sum::<usize>();
        let top = painted(window, &rope, &laid, Pos2::new(0.0, 0.0));
        let scrolled = painted(window, &rope, &laid, Pos2::new(0.0, -20_000.0));
        assert!(scrolled > 0, "there is text at that depth");
        assert!(scrolled < every / 20, "and it is still one screenful, not {every} glyphs");
        // Within a line or two of each other, because the same amount of window is being filled.
        let difference = top.abs_diff(scrolled);
        assert!(difference < top / 4, "{top} at the top against {scrolled} scrolled down");
    }

    /// Nothing is drawn when the document is scrolled entirely past the window, which is the case
    /// that used to cost the most: every glyph collected and every one of them thrown away by the
    /// scissor rectangle.
    #[test]
    fn a_document_scrolled_past_the_window_paints_nothing() {
        let (rope, laid) = a_long_document(200);
        let window = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(900.0, 700.0));
        assert_eq!(painted(window, &rope, &laid, Pos2::new(0.0, -1_000_000.0)), 0);
    }

    /// `task-2280`: a double click selects the run of one kind of character around the one it was on.
    #[test]
    fn a_double_click_takes_the_run_of_characters_like_the_one_under_it() {
        let text = Rope::from_str(
            "let a = foo.bar_baz(x) -> y;  end
next",
        );
        let at = |needle: &str| text.to_string().find(needle).expect("in the text");
        let picked = |offset: usize| {
            let range = word_at(&text, offset);
            text.byte_slice(range)
        };
        assert_eq!(picked(at("foo")), "foo");
        assert_eq!(picked(at("foo") + 2), "foo", "the last letter of a word");
        assert_eq!(picked(at(".bar")), ".", "a dot is its own run");
        assert_eq!(picked(at("bar_baz") + 4), "bar_baz", "the underscore is part of a word");
        assert_eq!(picked(at("->")), "->", "punctuation together");
        assert_eq!(picked(at("  end")), "  ", "a run of spaces");
        assert_eq!(picked(at("end") + 3), "end", "the end of a line takes what is at its end");
        assert_eq!(picked(at("next") + 1), "next", "a line after the first");
    }
}
