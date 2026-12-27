//! Drawn icons. The design uses shapes rather than letters for the alignment buttons, for undo and redo
//! and for the small controls in the explorer, and the characters for those are not in egui's default
//! fonts, so they are drawn here.
//!
//! ## Ten of them have two drawings, and the theme says which
//!
//! `task-1776` asks for the marks on the rail and the explorer's folder arrow to be improved and to be
//! themeable. Themeable in **colour** they already are, and more so since the palette gained
//! `color::icon`, `color::folder` and the three beside them: every icon here is tinted where it is used.
//! What a theme now also chooses is the **shape**, from [`super::IconSet`]:
//!
//! - `unluminous` — the marks Unluminous shipped with: outlines at a 1.3 to 1.6 point stroke, and a solid triangle
//!   for a disclosure.
//! - `material` — heavier and rounder, filled where the Unluminous one is a stroke, and a **chevron** for a
//!   disclosure, which is what the reference editor, VS Code and every Material icon set draw. A stroke meeting at a
//!   point reads as something to press; a filled triangle reads as a bullet.
//!
//! The two drawings of one mark sit next to each other rather than in two modules, because what is worth
//! reading is *how a folder differs between the sets*, not what one set holds. A mark with one drawing —
//! the alignment buttons, undo and redo, the debugger's steps, the symbol kinds — is unchanged and asks
//! for no second one: the ticket is about the rail and the explorer, and fifty icons redrawn twice would
//! be fifty chances to make one of them worse.
//!
//! **Nothing here is a picture, and that is the style guide's rule rather than a preference.** Each of
//! these is drawn in three colours depending on its state and at any zoom, and a bitmap is one colour at
//! one size. `design/icons.md` records how the `material` set's design sheet was generated with Krea 2
//! and what was measured off it, and — since `task-1949` redrew ten of these against named icons from
//! Circum, Lucide, Tabler, Ionicons, the VS Code codicons, Line Awesome and Font Awesome — where each
//! of those came from and the three places the drawing here deliberately differs from its reference.
//!
//! ## A mark is judged at two sizes, and there is a test for the first one
//!
//! `crates/unluminous-app/tests/icons.rs` draws every mark on one sheet at eight pixels a point, one
//! sheet per set, accepted like every other picture in this repository. **Add a mark here and add it to
//! that sheet**, because until `task-1949` built it there was no way to look at an icon at all: a mark
//! is twelve points across, so in a picture of the whole window it is a dozen pixels and a change to it
//! is a smudge moving, and four of these were redrawn at once without one of the 483 accepted pictures
//! failing.
//!
//! And the sheet is not the last word. It is eight times life size, which answers whether a stroke
//! meets a stroke and says nothing about whether anybody can tell what the mark is. [`debug_run`] was
//! drawn first as a beetle and a play triangle of equal weight — plainly two shapes on the sheet, and a
//! smudge in a photograph of the real title bar.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

use super::{color, IconSet};

/// A small triangle pointing down, on the right of a dropdown.
pub fn chevron_down(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let w = 3.5;
    let h = 2.2;
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(centre.x - w, centre.y - h),
            Pos2::new(centre.x + w, centre.y - h),
            Pos2::new(centre.x, centre.y + h),
        ],
        color,
        Stroke::NONE,
    ));
}

/// The same triangle the other way up. What Previous match on the Find bar is drawn with.
pub fn chevron_up(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let w = 3.5;
    let h = 2.2;
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(centre.x - w, centre.y + h),
            Pos2::new(centre.x + w, centre.y + h),
            Pos2::new(centre.x, centre.y - h),
        ],
        color,
        Stroke::NONE,
    ));
}

/// A triangle pointing down when a folder is open and right when it is closed.
/// Draw any mark here `scale` times as large, about its own centre.
///
/// `task-2200`: a zoomed chat pane drew its text at the zoom and its history and new conversation marks at
/// twelve points. Most marks here are drawn from fixed numbers and only a few take a scale of their own, so
/// this draws the mark as it is and then scales the shapes it added about `centre` — points, radii and
/// stroke widths together, which is `epaint::Shape::transform`. The clip rectangle each shape carries is
/// left alone, so a mark is still cut by the pane it is in.
pub fn scaled(
    painter: &egui::Painter,
    centre: Pos2,
    color: Color32,
    scale: f32,
    draw: fn(&egui::Painter, Pos2, Color32),
) {
    if (scale - 1.0).abs() < 0.01 {
        draw(painter, centre, color);
        return;
    }
    let first = painter.add(egui::Shape::Noop);
    draw(painter, centre, color);
    let end = painter.add(egui::Shape::Noop);
    let about = egui::emath::TSTransform::new(centre.to_vec2() * (1.0 - scale), scale);
    painter.ctx().graphics_mut(|layers| {
        let list = layers.entry(painter.layer_id());
        for index in first.0 + 1..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                clipped.shape.transform(about)
            });
        }
    });
}

/// Draw a mark `scale` times as large and then put every edge of it on the pixel grid.
///
/// **The marks are drawn from fractional numbers at a 1.3 to 1.6 point stroke**, so at one pixel a point a
/// stroke covers two or three pixels at partial strength and nothing in the mark has an edge. `task-2219`
/// reported the rail and the title bar's marks as looking bad, and most of what was wrong was this. Redrawing
/// fifty marks on whole numbers would be fifty chances to make one worse, so the shapes a mark added are
/// moved instead: every stroke becomes a whole number of pixels, the same for every mark so they share one
/// weight, and every point of a stroke moves to the middle of a pixel (or to its edge, for an even width)
/// so a straight line is one solid row of pixels. A filled shape's points move to pixel edges.
pub fn crisp(
    painter: &egui::Painter,
    centre: Pos2,
    color: Color32,
    scale: f32,
    draw: fn(&egui::Painter, Pos2, Color32),
) {
    let ppp = painter.ctx().pixels_per_point();
    let to_pixel = |v: f32| (v * ppp).round() / ppp;
    let centre = Pos2::new(to_pixel(centre.x), to_pixel(centre.y));
    on_the_pixel_grid(painter, |painter| scaled(painter, centre, color, scale, draw));
}

/// Run `draw` and then move every shape it added onto the pixel grid, for a mark drawn from a rectangle
/// rather than a centre. See [`crisp`].
pub fn on_the_pixel_grid(painter: &egui::Painter, draw: impl FnOnce(&egui::Painter)) {
    let ppp = painter.ctx().pixels_per_point();
    let first = painter.add(egui::Shape::Noop);
    draw(painter);
    let end = painter.add(egui::Shape::Noop);
    painter.ctx().graphics_mut(|layers| {
        let list = layers.entry(painter.layer_id());
        for index in first.0 + 1..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                snap_shape(&mut clipped.shape, ppp)
            });
        }
    });
}

/// One shape of a mark moved onto the pixel grid. See [`crisp`].
fn snap_shape(shape: &mut egui::Shape, ppp: f32) {
    // A stroke is a whole number of pixels: a little heavier than its nominal width rounds down, so the
    // marks drawn at 1.3 and the ones drawn at 1.6 come out the same weight.
    let pixels = |width: f32| ((width * ppp + 0.25).floor()).max(1.0);
    let along = |v: f32, offset: f32| ((v * ppp - offset).round() + offset) / ppp;
    let offset_for = |pixels: f32| if (pixels as i32) % 2 == 1 { 0.5 } else { 0.0 };
    match shape {
        egui::Shape::Vec(shapes) => {
            for one in shapes {
                snap_shape(one, ppp);
            }
        }
        egui::Shape::LineSegment { points, stroke } => {
            let px = pixels(stroke.width);
            stroke.width = px / ppp;
            let offset = offset_for(px);
            for point in points.iter_mut() {
                *point = Pos2::new(along(point.x, offset), along(point.y, offset));
            }
        }
        egui::Shape::Path(path) => {
            let stroked = path.stroke.width > 0.0;
            let offset = match stroked {
                true => {
                    let px = pixels(path.stroke.width);
                    path.stroke.width = px / ppp;
                    offset_for(px)
                }
                false => 0.0,
            };
            for point in path.points.iter_mut() {
                *point = Pos2::new(along(point.x, offset), along(point.y, offset));
            }
        }
        egui::Shape::Rect(rect) => {
            let offset = match rect.stroke.width > 0.0 {
                true => {
                    let px = pixels(rect.stroke.width);
                    rect.stroke.width = px / ppp;
                    offset_for(px)
                }
                false => 0.0,
            };
            rect.rect = egui::Rect::from_min_max(
                Pos2::new(along(rect.rect.min.x, offset), along(rect.rect.min.y, offset)),
                Pos2::new(along(rect.rect.max.x, offset), along(rect.rect.max.y, offset)),
            );
        }
        // A filled disc is left where it is: rounding its centre moves it without sharpening anything.
        egui::Shape::Circle(circle) if circle.stroke.width > 0.0 => {
            let px = pixels(circle.stroke.width);
            circle.stroke.width = px / ppp;
            let offset = offset_for(px);
            circle.center =
                Pos2::new(along(circle.center.x, offset), along(circle.center.y, offset));
            circle.radius = (circle.radius * ppp).round() / ppp;
        }
        _ => {}
    }
}

pub fn disclosure(painter: &egui::Painter, centre: Pos2, open: bool, color: Color32) {
    disclosure_at(painter, centre, open, color, 1.0);
}

/// The same, `scale` times as large.
///
/// **Every icon in this file is drawn from numbers, and a zoom has to reach them.** `task-1771` makes each
/// pane zoomable, and an explorer whose lettering grew while its arrows and its magnifier stayed at eight
/// points would read as a bug rather than as a zoom. Only the three the explorer draws take a scale, and
/// the plain form of each is the scaled one at one — so nothing else in the window changes and there is one
/// shape rather than two that can drift apart.
pub fn disclosure_at(
    painter: &egui::Painter,
    centre: Pos2,
    open: bool,
    color: Color32,
    scale: f32,
) {
    match super::icons() {
        IconSet::Classic => classic_disclosure(painter, centre, open, color, scale),
        IconSet::Material => material_disclosure(painter, centre, open, color, scale),
    }
}

/// The triangle Unluminous shipped with.
fn classic_disclosure(
    painter: &egui::Painter,
    centre: Pos2,
    open: bool,
    color: Color32,
    scale: f32,
) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let points = if open {
        vec![at(-4.0, -2.0), at(4.0, -2.0), at(0.0, 3.0)]
    } else {
        vec![at(-2.0, -4.0), at(-2.0, 4.0), at(3.0, 0.0)]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// A chevron: two strokes meeting at a point, with round caps.
///
/// **The mark `task-1776` names.** It is a little narrower than the triangle it replaces — 3.2 points
/// either side of the point rather than 4 — because a chevron reads at its corner and the triangle read
/// at its mass, and the explorer's rows are 18 points apart at one level of indent.
fn material_disclosure(
    painter: &egui::Painter,
    centre: Pos2,
    open: bool,
    color: Color32,
    scale: f32,
) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let points = if open {
        vec![at(-3.4, -1.6), at(0.0, 2.0), at(3.4, -1.6)]
    } else {
        vec![at(-1.6, -3.4), at(2.0, 0.0), at(-1.6, 3.4)]
    };
    painter.add(egui::Shape::line(points, Stroke::new(1.6 * scale, color)));
}

/// How much room a folder's own mark takes in front of its name, in points, at this scale.
///
/// Zero for the `unluminous` set, which draws no folder mark at all — the explorer has never had one, and a
/// row that gained one under every theme would be a change nobody asked for. The explorer asks this
/// rather than assuming, so the name sits against the arrow under one set and past the folder under the
/// other, and nothing hard-codes which set is on.
pub fn folder_mark_width(scale: f32) -> f32 {
    match super::icons() {
        IconSet::Classic => 0.0,
        IconSet::Material => 16.0 * scale,
    }
}

/// The mark in front of a folder's name in the explorer, when the set draws one.
///
/// This is Atom Material Icons' whole idea, and it is why `color::folder` and `color::folder_open` are
/// two roles: a folder that is open is drawn in the accent, so the path down to what you are reading is
/// visible without reading any of the names.
pub fn folder_mark(painter: &egui::Painter, centre: Pos2, open: bool, color: Color32, scale: f32) {
    if super::icons() == IconSet::Classic {
        return;
    }
    material_folder(painter, centre, open, color, scale * 0.85);
}

/// The explorer's filled folder whichever set is on, for a list that marks a folder beside files: the explorer's
/// `New` menu (`task-2402`). The classic set draws no folder in the tree, and a menu row with nothing in front of
/// it would be the one row of its list that says nothing.
pub fn list_folder(painter: &egui::Painter, centre: Pos2, color: Color32) {
    material_folder(painter, centre, false, color, 0.85);
}

/// The mark in front of a file's name in the explorer and in `Go to File`, for a file whose plugin gives
/// it no picture of its own.
///
/// `task-2194`: it was an eight point square, which said "something" and nothing more, beside folders
/// and plugin icons that are drawn. Now it is a sheet of paper, in both sets, in the colour the file's
/// kind already had: **filled with its corner folded down** for a file Unluminous knows nothing about,
/// and **an outlined sheet with lines of writing on it** for a file that is text to be read — a `.txt`,
/// a `.md`, a log, a `README`. One colour each, like every mark here, so it is right on a row, on the
/// row's chosen pill and on a menu.
pub fn file_mark(painter: &egui::Painter, centre: Pos2, prose: bool, color: Color32, scale: f32) {
    let scale = scale * 0.85;
    match prose {
        true => text_page_at(painter, centre, color, scale),
        false => file_page_at(painter, centre, color, scale),
    }
}

/// A sheet of paper with its top right corner folded down, filled. For the icon sheet.
pub fn file_page(painter: &egui::Painter, centre: Pos2, color: Color32) {
    file_page_at(painter, centre, color, 1.0);
}

/// An outlined sheet of paper with lines of writing on it. For the icon sheet.
pub fn text_page(painter: &egui::Painter, centre: Pos2, color: Color32) {
    text_page_at(painter, centre, color, 1.0);
}

/// The filled sheet.
///
/// The fold is a separate triangle with a gap round it, which is the folder's own trick for its lid:
/// one colour cannot draw a flap *over* a page, so the page gives the flap room instead. The page is two
/// filled pieces that overlap where they meet, because two shapes that only touch leave a hairline of
/// background between them once each edge is smoothed.
fn file_page_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let fill = |points: Vec<Pos2>| {
        painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    };
    // The left of the page, full height, with its two left corners chamfered.
    fill(vec![
        at(-3.2, -5.5),
        at(-0.1, -5.5),
        at(-0.1, 5.5),
        at(-3.2, 5.5),
        at(-4.2, 4.5),
        at(-4.2, -4.5),
    ]);
    // The right of the page, below the fold, with its bottom right corner chamfered.
    fill(vec![at(-0.6, -1.2), at(4.2, -1.2), at(4.2, 4.5), at(3.2, 5.5), at(-0.6, 5.5)]);
    // The fold, lying on the page with a gap of nine tenths of a point all round.
    fill(vec![at(0.8, -5.5), at(4.2, -2.1), at(0.8, -2.1)]);
}

/// The outlined sheet with three lines of writing, the last one short the way a paragraph ends.
fn text_page_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let stroke = Stroke::new(1.2 * scale, color);
    painter.add(egui::Shape::closed_line(
        vec![
            at(-3.1, -5.5),
            at(0.8, -5.5),
            at(4.2, -2.1),
            at(4.2, 4.4),
            at(3.1, 5.5),
            at(-3.1, 5.5),
            at(-4.2, 4.4),
            at(-4.2, -4.4),
        ],
        stroke,
    ));
    painter.add(egui::Shape::line(vec![at(0.8, -5.5), at(0.8, -2.1), at(4.2, -2.1)], stroke));
    let writing = Stroke::new(1.1 * scale, color);
    for (y, right) in [(-0.6, 2.1), (1.5, 2.1), (3.6, 0.4)] {
        painter.line_segment([at(-2.1, y), at(right, y)], writing);
    }
}

/// A filled folder, with a raised tab, and leaning open when it is.
///
/// One drawing behind both the rail's button and the explorer's mark, so the two cannot drift apart.
fn material_folder(painter: &egui::Painter, centre: Pos2, open: bool, color: Color32, scale: f32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let round = (2.0 * scale).max(1.0) as u8;
    // **Open and shut differ by a gap, not by a second shape.** The design sheet draws the open folder as
    // the closed one with the tab lifted a point and a half clear of the body, and that is the whole
    // difference — which matters here because an icon has one colour, so a lid drawn *over* the body
    // would be invisible and one drawn beside it would make the mark wider on alternate rows.
    let lift = if open { 1.6 } else { 0.0 };
    painter.rect_filled(
        Rect::from_min_max(at(-6.0, -5.0 - lift), at(-0.4, -3.0 - lift)),
        CornerRadius { nw: round, ne: round, sw: 0, se: 0 },
        color,
    );
    // The body's top **left** corner is square when the folder is shut, because the tab sits on it: a
    // rounded one leaves a notch between the two shapes that reads as a bite taken out of the mark. Open,
    // the tab has lifted clear and the corner is rounded like the other three.
    painter.rect_filled(
        Rect::from_min_max(at(-6.0, -3.4), at(6.0, 5.0)),
        CornerRadius { nw: if open { round } else { 0 }, ne: round, sw: round, se: round },
        color,
    );
}

/// Four stacked lines showing how a paragraph is placed. The short lines sit where the ragged edge
/// would be, which is what makes the four buttons tell each other apart.
pub fn alignment(
    painter: &egui::Painter,
    area: Rect,
    align: unluminous_core::Align,
    color: Color32,
) {
    let full = area.width();
    let short = full * 0.62;
    let spacing = area.height() / 3.0;
    let stroke = Stroke::new(1.6, color);
    for row in 0..4 {
        let y = area.top() + spacing * row as f32;
        // Rows 1 and 3 are the short ones, so the shape reads as a paragraph of text.
        let width = if row % 2 == 1 { short } else { full };
        let x = match align {
            unluminous_core::Align::Left | unluminous_core::Align::Justify => area.left(),
            unluminous_core::Align::Center => area.left() + (full - width) / 2.0,
            unluminous_core::Align::Right => area.right() - width,
        };
        // Justified text is flush on both sides, so every line is full width except the last.
        let width = if align == unluminous_core::Align::Justify && row < 3 { full } else { width };
        let x = if align == unluminous_core::Align::Justify { area.left() } else { x };
        painter.line_segment([Pos2::new(x, y), Pos2::new(x + width, y)], stroke);
    }
}

/// An arc with an arrow head, pointing back for undo and forward for redo.
pub fn undo_redo(painter: &egui::Painter, centre: Pos2, forward: bool, color: Color32) {
    let radius = 5.0;
    let stroke = Stroke::new(1.6, color);
    // Three quarters of a circle, drawn as a run of short lines.
    let mut points = Vec::new();
    let steps = 14;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        // Start at the top and sweep round, leaving a gap where the arrow head goes.
        let angle = std::f32::consts::PI * (0.15 + 1.55 * t);
        let x = angle.cos() * radius;
        let y = angle.sin() * radius;
        points.push(Pos2::new(centre.x + if forward { -x } else { x }, centre.y - y));
    }
    painter.add(egui::Shape::line(points.clone(), stroke));
    // The arrow head sits at the start of the sweep.
    let tip = points[0];
    let direction = if forward { -1.0 } else { 1.0 };
    painter.add(egui::Shape::convex_polygon(
        vec![
            tip,
            Pos2::new(tip.x + 3.4 * direction, tip.y - 1.0),
            Pos2::new(tip.x + 0.6 * direction, tip.y + 3.4),
        ],
        color,
        Stroke::NONE,
    ));
}

/// A circle filled on one side, which is how the design marks the background opacity control.
pub fn half_filled_circle(painter: &egui::Painter, centre: Pos2, radius: f32, color: Color32) {
    painter.circle_stroke(centre, radius, Stroke::new(1.4, color));
    let mut points = vec![Pos2::new(centre.x, centre.y - radius)];
    let steps = 12;
    for step in 0..=steps {
        let angle =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * step as f32 / steps as f32;
        points.push(Pos2::new(centre.x + angle.cos() * radius, centre.y + angle.sin() * radius));
    }
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// A circle with a handle, in front of the box that filters the file list.
pub fn magnifier(painter: &egui::Painter, centre: Pos2, color: Color32) {
    magnifier_at(painter, centre, color, 1.0);
}

/// The same, `scale` times as large. See [`disclosure_at`].
pub fn magnifier_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let stroke = Stroke::new(1.3 * scale, color);
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    painter.circle_stroke(at(-0.8, -0.8), 3.4 * scale, stroke);
    painter.line_segment([at(1.6, 1.6), at(4.0, 4.0)], stroke);
}

/// A crosshair: a ring with four short lines reaching in towards a dot, for choosing one element of a page.
///
/// `task-2203`. The mark element pickers use, uBlock Origin's and the browsers' own inspectors among them, so
/// a person who has used one knows what pressing it starts.
pub fn crosshair(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    painter.circle_stroke(centre, 4.2, stroke);
    for (x, y) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        painter.line_segment(
            [
                Pos2::new(centre.x + x * 2.4, centre.y + y * 2.4),
                Pos2::new(centre.x + x * 6.2, centre.y + y * 6.2),
            ],
            stroke,
        );
    }
    painter.circle_filled(centre, 1.1, color);
}

/// Four corners of a frame, for showing the whole of a page again after one element of it was shown alone.
///
/// `task-2203`. The corners say "the whole thing", which is the opposite of the crosshair beside it.
pub fn whole_page(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let (reach, arm) = (5.0, 2.6);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = Pos2::new(centre.x + x * reach, centre.y + y * reach);
        painter.line_segment([corner, Pos2::new(corner.x - x * arm, corner.y)], stroke);
        painter.line_segment([corner, Pos2::new(corner.x, corner.y - y * arm)], stroke);
    }
}

/// A waste bin: a lid, a body and two lines down it.
///
/// Drawn rather than lettered, which is `design/style-guide.md`'s rule for every mark in this file. It is
/// beside the one control on a ticket that destroys work, where a word on its own reads as one more field.
pub fn bin(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let (w, h) = (4.0, 5.0);
    // The lid, with the little handle over it.
    painter.line_segment(
        [
            Pos2::new(centre.x - w - 1.0, centre.y - h + 1.0),
            Pos2::new(centre.x + w + 1.0, centre.y - h + 1.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(centre.x - 1.6, centre.y - h - 1.0),
            Pos2::new(centre.x + 1.6, centre.y - h - 1.0),
        ],
        stroke,
    );
    // The body, as three sides of a box that narrows towards the bottom.
    painter.line_segment(
        [Pos2::new(centre.x - w, centre.y - h + 2.0), Pos2::new(centre.x - w + 0.8, centre.y + h)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x + w, centre.y - h + 2.0), Pos2::new(centre.x + w - 0.8, centre.y + h)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x - w + 0.8, centre.y + h), Pos2::new(centre.x + w - 0.8, centre.y + h)],
        stroke,
    );
}

/// Two crossed diagonal lines, for a button that closes something.
pub fn cross(painter: &egui::Painter, centre: Pos2, color: Color32) {
    cross_at(painter, centre, color, 1.0);
}

/// The same, `scale` times as large, which is [`disclosure_at`]'s own reason kept for one more mark:
/// a ring drawn at the zoom with a mark inside it that is not reads as a mark that has fallen out of
/// its ring. `task-2060` drew one, at a chat pane zoomed to 1.8.
pub fn cross_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let stroke = Stroke::new(1.5 * scale, color);
    let reach = 4.0 * scale;
    painter.line_segment(
        [
            Pos2::new(centre.x - reach, centre.y - reach),
            Pos2::new(centre.x + reach, centre.y + reach),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(centre.x - reach, centre.y + reach),
            Pos2::new(centre.x + reach, centre.y - reach),
        ],
        stroke,
    );
}

/// A tick, for a box that is ticked. Drawn rather than lettered, like every other icon here.
pub fn tick(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    painter.line_segment(
        [Pos2::new(centre.x - 4.0, centre.y), Pos2::new(centre.x - 1.2, centre.y + 3.0)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x - 1.2, centre.y + 3.0), Pos2::new(centre.x + 4.0, centre.y - 3.2)],
        stroke,
    );
}

/// A circle with two hands, for the button that offers the recent commit messages.
pub fn clock(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    painter.circle_stroke(centre, 5.0, stroke);
    painter.line_segment([centre, Pos2::new(centre.x, centre.y - 3.2)], stroke);
    painter.line_segment([centre, Pos2::new(centre.x + 2.6, centre.y + 0.6)], stroke);
}

/// A branch: a line with a second one leaving it, for anything about git.
pub fn branch(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_branch(painter, centre, color),
        IconSet::Material => material_branch(painter, centre, color),
    }
}

/// Three commits, a stem, and a branch that **curves** away from the one it left.
///
/// `task-1949` names Ionicons' `IoIosGitBranch`, and the one thing that separates it from what
/// Unluminous drew is the curve: the fork used to be a polyline with a corner in it, which reads as a
/// pipe elbow. A branch in every history graph anybody has looked at is a curve leaving a line and
/// settling parallel to it, so this is a cubic sampled into a polyline — `egui` has no curve
/// primitive worth the name at this size, and eighteen points round a Bezier are a curve.
///
/// The design sheet's own attempt at this one was the weakest thing on it — it came back as an X with
/// four dots, which says nothing about git — so the weight and the disc size are the sheet's and the
/// shape is the reference's. That is what a design reference is for: the parts of it that are better
/// are copied and the parts that are not are not.
fn material_branch(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    let stroke = Stroke::new(1.6, color);
    // The stem, with a commit at each end of it.
    painter.line_segment([at(-3.3, -5.2), at(-3.3, 5.2)], stroke);
    // The branch: down out of the commit off to the side, then round into the stem. It stops short of
    // the bottom commit rather than touching it, which is what the reference does and what keeps the
    // two discs from reading as one shape.
    painter.add(egui::Shape::line(
        cubic(at(3.3, -1.3), at(3.3, 1.3), at(0.6, 2.6), at(-3.3, 2.6)),
        stroke,
    ));
    for dot in [at(-3.3, -5.2), at(-3.3, 5.2), at(3.3, -3.1)] {
        painter.circle_filled(dot, 1.9, color);
    }
}

/// A cubic Bezier sampled into the polyline `egui` will actually draw.
///
/// Sixteen segments, which is what `database` and `color_wheel` already use to stand in for a circle:
/// at the ten or twelve points an icon occupies, the difference between this and a real curve is
/// smaller than a pixel.
fn cubic(from: Pos2, first: Pos2, second: Pos2, to: Pos2) -> Vec<Pos2> {
    (0..=16)
        .map(|step| {
            let t = step as f32 / 16.0;
            let n = 1.0 - t;
            let (a, b, c, d) = (n * n * n, 3.0 * n * n * t, 3.0 * n * t * t, t * t * t);
            Pos2::new(
                a * from.x + b * first.x + c * second.x + d * to.x,
                a * from.y + b * first.y + c * second.y + d * to.y,
            )
        })
        .collect()
}

/// The branch Unluminous shipped with.
fn classic_branch(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    painter.line_segment(
        [Pos2::new(centre.x - 3.0, centre.y - 5.0), Pos2::new(centre.x - 3.0, centre.y + 5.0)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x - 3.0, centre.y), Pos2::new(centre.x + 3.5, centre.y - 3.5)],
        stroke,
    );
    painter.circle_filled(Pos2::new(centre.x - 3.0, centre.y + 5.0), 1.8, color);
    painter.circle_filled(Pos2::new(centre.x + 3.5, centre.y - 3.5), 1.8, color);
}

/// Two crossed lines.
/// Three dots one above another: "more", which opens a menu of everything else that can be done.
///
/// The reference editor's own mark for the same button on a notebook cell. `task-2220`.
pub fn more(painter: &egui::Painter, centre: Pos2, color: Color32) {
    for step in [-4.5, 0.0, 4.5] {
        painter.circle_filled(Pos2::new(centre.x, centre.y + step), 1.4, color);
    }
}

pub fn plus(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    painter.line_segment(
        [Pos2::new(centre.x - 4.0, centre.y), Pos2::new(centre.x + 4.0, centre.y)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x, centre.y - 4.0), Pos2::new(centre.x, centre.y + 4.0)],
        stroke,
    );
}

/// A circle with a plus in it, for the canvas's zoom in button.
///
/// **Drawn rather than lettered**, which is `design/style-guide.md`'s rule and the reason the eleven
/// box-drawing characters in a Markdown table are painted: a glyph's ink is an em box, so a `+` set as
/// text does not centre in a control and a circle round it cannot be made to fit. `task-1905` asks for
/// *"classic - + buttons with cirlces around them"*, and this is that.
pub fn zoom_in(painter: &egui::Painter, centre: Pos2, color: Color32) {
    zoom_mark(painter, centre, color, true);
}

/// The same with a minus in it.
pub fn zoom_out(painter: &egui::Painter, centre: Pos2, color: Color32) {
    zoom_mark(painter, centre, color, false);
}

/// The circle and the one or two strokes inside it.
fn zoom_mark(painter: &egui::Painter, centre: Pos2, color: Color32, plus: bool) {
    let stroke = Stroke::new(1.3, color);
    painter.circle_stroke(centre, 6.5, stroke);
    painter.line_segment(
        [Pos2::new(centre.x - 3.2, centre.y), Pos2::new(centre.x + 3.2, centre.y)],
        stroke,
    );
    if plus {
        painter.line_segment(
            [Pos2::new(centre.x, centre.y - 3.2), Pos2::new(centre.x, centre.y + 3.2)],
            stroke,
        );
    }
}

/// An arrow pointing into a corner, for the button that hides the explorer.
pub fn collapse(painter: &egui::Painter, centre: Pos2, color: Color32) {
    collapse_at(painter, centre, color, 1.0);
}

/// The same, `scale` times as large. See [`disclosure_at`].
pub fn collapse_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let stroke = Stroke::new(1.4 * scale, color);
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let a = at(3.5, -3.5);
    let b = at(-3.5, 3.5);
    painter.line_segment([a, b], stroke);
    painter.line_segment([b, Pos2::new(b.x + 4.5 * scale, b.y)], stroke);
    painter.line_segment([b, Pos2::new(b.x, b.y - 4.5 * scale)], stroke);
}

/// An `F`, for the button that opens the text options.
///
/// Drawn from three strokes rather than set as a letter, which is what every other icon here does
/// and for a reason worth writing down, because `task-1657` offered to have an image generated for
/// it instead. Every icon in Unluminous is tinted where it is used — `TEXT_DIM` sitting there,
/// `TEXT_STRONG` while the flyout is open — and is drawn at whatever size the window is running at.
/// A picture can be neither tinted nor drawn at another scale without resampling it, so one image
/// among fifteen drawings would be the one that looked wrong. A letter is no better: the toolbar's
/// `B` is real text and needs the bold face bound before the first frame to look like anything.
///
/// The arms are the length the design's stroke weight wants: the upper one full width, the middle
/// one shorter, which is what tells an `F` from an `E` at ten points.
pub fn font(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let left = centre.x - 3.2;
    let top = centre.y - 5.0;
    let bottom = centre.y + 5.0;
    // The stem.
    painter.line_segment([Pos2::new(left, top), Pos2::new(left, bottom)], stroke);
    // The two arms.
    painter.line_segment([Pos2::new(left, top), Pos2::new(left + 6.4, top)], stroke);
    painter.line_segment(
        [Pos2::new(left, centre.y - 0.4), Pos2::new(left + 4.4, centre.y - 0.4)],
        stroke,
    );
}

/// A folder with a raised back, for the button that shows and hides the file explorer.
///
/// Both sets draw it as an outline rather than a fill, so it reads at the same weight as the branch
/// and the terminal beside it in the rail. What tells a folder from a plain rectangle at ten points
/// across is that its back stands above its front.
pub fn folder(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_folder(painter, centre, color),
        IconSet::Material => outlined_folder(painter, centre, color),
    }
}

/// The folder `task-1949` asks for, after Circum's `CiFolderOn`: one thin outline, deeply rounded,
/// whose back rises above the front across the left two fifths.
///
/// **The explorer's own marks are deliberately not this one**, which breaks the rule
/// [`material_folder`] was written under — one drawing behind both, so the two cannot drift apart.
/// They are two different jobs at two different sizes. This is a single mark twenty four points wide
/// on a rail, where a thin outline reads as a folder; the explorer draws one on *every folder row*,
/// at thirteen points, and a column of thin outlines down a file tree is texture rather than
/// information. The filled mark is also what carries `color::folder` against `color::folder_open`,
/// which is the whole of Atom Material Icons' idea and is what makes the path down to the file you
/// are reading visible without reading a name. So the rail takes the ticket's shape and the tree
/// keeps the one that works in a list.
fn outlined_folder(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    // Clockwise from the top of the back. The shoulder between the back and the front is a short
    // slope rather than a step, which is what stops the mark reading as two rectangles.
    painter.add(egui::Shape::closed_line(
        vec![
            at(-4.6, -4.6),
            at(-1.4, -4.6),
            at(0.2, -2.4),
            at(4.6, -2.4),
            at(5.6, -1.4),
            at(5.6, 3.6),
            at(4.6, 4.6),
            at(-4.6, 4.6),
            at(-5.6, 3.6),
            at(-5.6, -3.6),
        ],
        Stroke::new(1.3, color),
    ));
}

/// The outlined folder Unluminous shipped with.
fn classic_folder(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let left = centre.x - 5.5;
    let right = centre.x + 5.5;
    let top = centre.y - 4.0;
    let bottom = centre.y + 4.5;
    // The tab, then the back edge it rises from.
    painter.line_segment([Pos2::new(left, top), Pos2::new(left + 3.4, top)], stroke);
    painter.line_segment([Pos2::new(left + 3.4, top), Pos2::new(left + 4.6, top + 1.6)], stroke);
    painter.line_segment([Pos2::new(left + 4.6, top + 1.6), Pos2::new(right, top + 1.6)], stroke);
    // The body.
    painter.line_segment([Pos2::new(left, top), Pos2::new(left, bottom)], stroke);
    painter.line_segment([Pos2::new(left, bottom), Pos2::new(right, bottom)], stroke);
    painter.line_segment([Pos2::new(right, top + 1.6), Pos2::new(right, bottom)], stroke);
}

/// The editing area: a panel with a tab along the top of it, for the button that shows and hides it.
///
/// `task-28` asks for a toggle under the folder icon for the pane holding the tabs. What that pane looks like
/// is a rectangle with one tab on its top edge, so that is what is drawn — the same outline the folder above it
/// is drawn with, at the same weight, so the two read as a pair.
pub fn editing_area(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_editing_area(painter, centre, color),
        IconSet::Material => material_editing_area(painter, centre, color),
    }
}

/// A page with its top right corner folded over, which is what `task-1949` asks this button to be.
///
/// It was two filled slabs — a row of panes, which is what the editing area *is* — and `task-1949`
/// calls the button "the file icon" and names Circum's `CiFileOn` for it. That is the more useful
/// answer: a person reads the rail as a column of *things*, and the thing this button opens is the
/// file in front of them. Two slabs said "a layout", which is a shape nobody was looking for.
///
/// Circum's whole character is a thin stroke and a generous corner, so the corners are cut back by a
/// point and a tenth rather than mitred. The fold is the one part that has to be drawn rather than
/// implied: a rectangle with one corner sliced off is a rectangle with a corner sliced off, and it is
/// the short L inside the cut that makes it a sheet of paper.
///
/// Nothing here is knocked out of a fill. An icon has one colour and is drawn over four different
/// grounds — the rail, the rail's own chosen pill, a menu row and a flyout — so a shape painted in "the
/// background" would be right in one place and wrong in the other three.
fn material_editing_area(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    let stroke = Stroke::new(1.3, color);
    // The sheet, clockwise from the top left, with the fold's diagonal standing in for the top right
    // corner. The corners are chamfered rather than arced: at eleven points a one point cut and a one
    // point arc are the same handful of pixels, and a chamfer is four numbers rather than a curve.
    painter.add(egui::Shape::closed_line(
        vec![
            at(-3.1, -5.5),
            at(0.8, -5.5),
            at(4.2, -2.1),
            at(4.2, 4.4),
            at(3.1, 5.5),
            at(-3.1, 5.5),
            at(-4.2, 4.4),
            at(-4.2, -4.4),
        ],
        stroke,
    ));
    // The fold: down the inside of the cut, round a corner, and out to where the diagonal lands.
    painter.add(egui::Shape::line(
        vec![at(0.8, -5.5), at(0.8, -2.7), at(1.4, -2.1), at(4.2, -2.1)],
        stroke,
    ));
}

/// The outlined panel Unluminous shipped with.
fn classic_editing_area(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let left = centre.x - 5.5;
    let right = centre.x + 5.5;
    let top = centre.y - 4.5;
    let bottom = centre.y + 4.5;
    // The tab, filled so it reads as the one that is showing rather than as a notch in the outline.
    let tab = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + 4.4, top + 2.4));
    painter.rect_filled(tab, CornerRadius::same(1), color);
    // The strip the tab sits on, and the body under it.
    painter.line_segment([Pos2::new(left, top + 2.4), Pos2::new(right, top + 2.4)], stroke);
    painter.line_segment([Pos2::new(left + 4.4, top), Pos2::new(right, top)], stroke);
    painter.line_segment([Pos2::new(left, top), Pos2::new(left, bottom)], stroke);
    painter.line_segment([Pos2::new(right, top), Pos2::new(right, bottom)], stroke);
    painter.line_segment([Pos2::new(left, bottom), Pos2::new(right, bottom)], stroke);
}

/// A prompt: a chevron and a line waiting to be typed on, for the button that shows and hides the
/// terminal. The `material` set puts a square round it and the `classic` set does not.
pub fn terminal(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_terminal(painter, centre, color),
        IconSet::Material => material_terminal(painter, centre, color),
    }
}

/// A square with a prompt and a line waiting to be typed on, which is Lucide's `LuSquareTerminal`.
///
/// `task-1949` names it, and the change from the drawing it replaces is that the **title bar is gone**.
/// That bar was a filled strip across the top, and filled is what made it read as a window belonging to
/// the operating system rather than as a console: a terminal is a square you type into, and Lucide,
/// the reference editor and every icon set that has one draw exactly that.
///
/// The square is a true square rather than the wide box it was, so the chevron and the line inside it
/// have the room the reference gives them — the prompt sits high and left and the line beside and below
/// it, which is where a shell puts them.
fn material_terminal(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    let stroke = Stroke::new(1.5, color);
    painter.rect_stroke(
        Rect::from_center_size(centre, egui::Vec2::splat(11.0)),
        CornerRadius::same(2),
        stroke,
        egui::StrokeKind::Middle,
    );
    // The prompt, pointing the way a shell's does.
    painter.add(egui::Shape::line(vec![at(-3.1, -3.1), at(-1.8, -1.8), at(-3.1, -0.5)], stroke));
    // The line waiting to be typed on.
    painter.line_segment([at(-0.6, 1.0), at(2.4, 1.0)], stroke);
}

/// The prompt Unluminous shipped with.
fn classic_terminal(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let left = centre.x - 5.0;
    // The chevron, pointing the way a shell prompt does.
    painter.line_segment(
        [Pos2::new(left, centre.y - 3.6), Pos2::new(left + 3.6, centre.y - 0.2)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(left + 3.6, centre.y - 0.2), Pos2::new(left, centre.y + 3.2)],
        stroke,
    );
    // The line waiting to be typed on.
    painter.line_segment(
        [Pos2::new(left + 5.6, centre.y + 3.6), Pos2::new(left + 10.0, centre.y + 3.6)],
        stroke,
    );
}

/// A picture: a frame with a hill and a sun in it, for a tab holding an image.
pub fn image(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let frame = Rect::from_center_size(centre, egui::Vec2::new(12.0, 10.0));
    painter.rect_stroke(frame, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    painter.circle_filled(Pos2::new(frame.left() + 3.4, frame.top() + 3.0), 1.3, color);
    // The hill, which is what makes it read as a picture rather than as an empty box.
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(frame.left() + 1.6, frame.bottom() - 1.4),
            Pos2::new(frame.left() + 5.4, frame.bottom() - 5.0),
            Pos2::new(frame.right() - 1.6, frame.bottom() - 1.4),
        ],
        color,
        Stroke::NONE,
    ));
}

/// An arrow with a head at each end, in front of the line spacing control.
pub fn line_spacing(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let top = Pos2::new(centre.x, centre.y - 5.0);
    let bottom = Pos2::new(centre.x, centre.y + 5.0);
    painter.line_segment([top, bottom], stroke);
    for (point, direction) in [(top, 1.0), (bottom, -1.0)] {
        painter.line_segment([point, Pos2::new(point.x - 2.2, point.y + 2.6 * direction)], stroke);
        painter.line_segment([point, Pos2::new(point.x + 2.2, point.y + 2.6 * direction)], stroke);
    }
}

/// A colour wheel: a ring of six wedges in the six named hues, with a hole in the middle.
///
/// The one icon in Unluminous drawn in colours of its own rather than in the tint it is given. An icon
/// whose whole meaning is "any colour you like" cannot be one colour, and `color` is used for the
/// line round it so it still sits in the palette. The six are the corners of the hue ring the wheel
/// itself draws, so the button and what it opens are recognisably the same thing.
pub fn color_wheel(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let outer = 8.0;
    let inner = 3.4;
    let wedges = [
        Color32::from_rgb(0xFF, 0x00, 0x00),
        Color32::from_rgb(0xFF, 0xFF, 0x00),
        Color32::from_rgb(0x00, 0xFF, 0x00),
        Color32::from_rgb(0x00, 0xFF, 0xFF),
        Color32::from_rgb(0x00, 0x00, 0xFF),
        Color32::from_rgb(0xFF, 0x00, 0xFF),
    ];
    for (index, wedge) in wedges.iter().enumerate() {
        let from = index as f32 / wedges.len() as f32 * std::f32::consts::TAU;
        let to = (index + 1) as f32 / wedges.len() as f32 * std::f32::consts::TAU;
        // Four points rather than an arc: at this size the flat edge is a fraction of a pixel out
        // and a polygon is one shape where an arc is a mesh.
        let at = |angle: f32, radius: f32| {
            Pos2::new(centre.x + angle.cos() * radius, centre.y + angle.sin() * radius)
        };
        painter.add(egui::Shape::convex_polygon(
            vec![at(from, inner), at(from, outer), at(to, outer), at(to, inner)],
            *wedge,
            Stroke::NONE,
        ));
    }
    painter.circle_stroke(centre, outer, Stroke::new(1.0, color));
    // The hole is the menu's own ground, because that is what the wheel is drawn on. It was this
    // colour written out, which is the one thing `no_component_writes_a_colour_of_its_own` exists to
    // stop: a theme that moved `menu` left a lighter disc in the middle of the wheel. `task-1922`.
    painter.circle_filled(centre, inner, color::menu());
}

/// The five kinds of thing a definition can name, drawn rather than lettered.
///
/// A completion row says what it is offering with one of these, in front of the name. Drawn for the
/// reason every icon here is drawn: the characters editors usually use for these — a Greek phi for a
/// function, a bracket pair for a type — are not in the fonts Unluminous hands egui, and a missing glyph
/// renders as an empty box. Each one is the shape the thing is written as in code, which is what
/// makes five small marks tell each other apart at eleven points:
///
/// - a **function** is a pair of brackets, because that is what a call looks like;
/// - a **type** is a hollow square, the shape of a thing with an inside;
/// - a **constant** is a filled square, the same shape with nothing that can change in it;
/// - a **variable** is a small filled circle, the plainest mark there is;
/// - a **module** is three stacked lines, a folder's worth of things seen edge on.
pub fn symbol_kind(
    painter: &egui::Painter,
    centre: Pos2,
    kind: unluminous_core::SymbolKind,
    color: Color32,
) {
    use unluminous_core::SymbolKind;
    let stroke = Stroke::new(1.3, color);
    match kind {
        SymbolKind::Function => {
            // A pair of brackets: the tips point inwards and each bow reaches outwards, which is
            // `()`. Drawn the other way round it is `)(`, which is a different thing altogether and
            // is what the first version of this drew.
            for side in [-1.0_f32, 1.0] {
                let tip = centre.x + side * 1.4;
                let bow = centre.x + side * 3.4;
                painter.line_segment(
                    [Pos2::new(tip, centre.y - 4.2), Pos2::new(bow, centre.y - 1.8)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(bow, centre.y - 1.8), Pos2::new(bow, centre.y + 1.8)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(bow, centre.y + 1.8), Pos2::new(tip, centre.y + 4.2)],
                    stroke,
                );
            }
        }
        SymbolKind::Type => {
            painter.rect_stroke(
                Rect::from_center_size(centre, egui::Vec2::splat(7.6)),
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        SymbolKind::Constant => {
            painter.rect_filled(
                Rect::from_center_size(centre, egui::Vec2::splat(6.4)),
                CornerRadius::same(1),
                color,
            );
        }
        SymbolKind::Variable => {
            painter.circle_filled(centre, 3.0, color);
        }
        SymbolKind::Module => {
            for row in -1..=1 {
                let y = centre.y + row as f32 * 3.2;
                painter.line_segment(
                    [Pos2::new(centre.x - 4.0, y), Pos2::new(centre.x + 4.0, y)],
                    stroke,
                );
            }
        }
    }
}

/// The mark a completion row is drawn with, one for each kind the structural index and the language
/// servers answer in. `task-2231` §6.6.
///
/// The five a definer keyword gives keep the marks [`symbol_kind`] draws, so a function, a type, a
/// constant, a variable and a module look the same in the completion list as in the references modal.
/// The others are each a variation a person can tell apart at twelve points: a method is a function's
/// brackets with a dot between them, a field a short bar with a dot on it, a parameter a hollow dot, an
/// interface a ring, a trait a diamond, a variant a small filled diamond, a struct a square with a bar
/// across it, an enum a square with two, a class a square with a filled centre, an alias a square with
/// a slash, a macro an exclamation mark, a keyword a chevron and a snippet a pair of square brackets.
pub fn completion_kind(
    painter: &egui::Painter,
    centre: Pos2,
    kind: unluminous_core::completion::Kind,
    color: Color32,
) {
    use unluminous_core::completion::Kind;
    use unluminous_core::SymbolKind;
    let stroke = Stroke::new(1.3, color);
    let square = Rect::from_center_size(centre, egui::Vec2::splat(7.6));
    let outline = |painter: &egui::Painter| {
        painter.rect_stroke(square, CornerRadius::same(1), stroke, egui::StrokeKind::Inside)
    };
    let bar = |painter: &egui::Painter, dy: f32| {
        painter.line_segment(
            [
                Pos2::new(square.left() + 1.0, centre.y + dy),
                Pos2::new(square.right() - 1.0, centre.y + dy),
            ],
            stroke,
        )
    };
    let diamond = |r: f32| {
        vec![
            Pos2::new(centre.x, centre.y - r),
            Pos2::new(centre.x + r, centre.y),
            Pos2::new(centre.x, centre.y + r),
            Pos2::new(centre.x - r, centre.y),
        ]
    };
    match kind {
        Kind::Function => symbol_kind(painter, centre, SymbolKind::Function, color),
        Kind::Type => symbol_kind(painter, centre, SymbolKind::Type, color),
        Kind::Constant => symbol_kind(painter, centre, SymbolKind::Constant, color),
        Kind::Variable => symbol_kind(painter, centre, SymbolKind::Variable, color),
        Kind::Module => symbol_kind(painter, centre, SymbolKind::Module, color),
        Kind::Method => {
            symbol_kind(painter, centre, SymbolKind::Function, color);
            painter.circle_filled(centre, 1.1, color);
        }
        Kind::Field => {
            painter.line_segment(
                [
                    Pos2::new(centre.x - 4.0, centre.y + 2.0),
                    Pos2::new(centre.x + 4.0, centre.y + 2.0),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(centre.x, centre.y - 1.6), 1.8, color);
        }
        Kind::Parameter => {
            painter.circle_stroke(centre, 2.8, stroke);
        }
        Kind::Interface => {
            painter.circle_stroke(centre, 3.8, stroke);
        }
        Kind::Trait => {
            painter.add(egui::Shape::closed_line(diamond(4.2), stroke));
        }
        Kind::Variant => {
            painter.add(egui::Shape::convex_polygon(diamond(3.0), color, Stroke::NONE));
        }
        Kind::Struct => {
            outline(painter);
            bar(painter, 0.0);
        }
        Kind::Enum => {
            outline(painter);
            bar(painter, -1.3);
            bar(painter, 1.3);
        }
        Kind::Class => {
            outline(painter);
            painter.rect_filled(
                Rect::from_center_size(centre, egui::Vec2::splat(2.6)),
                CornerRadius::ZERO,
                color,
            );
        }
        Kind::TypeAlias => {
            outline(painter);
            painter.line_segment(
                [
                    Pos2::new(square.left() + 1.5, square.bottom() - 1.5),
                    Pos2::new(square.right() - 1.5, square.top() + 1.5),
                ],
                stroke,
            );
        }
        Kind::Macro => {
            painter.line_segment(
                [Pos2::new(centre.x, centre.y - 4.2), Pos2::new(centre.x, centre.y + 1.2)],
                stroke,
            );
            painter.circle_filled(Pos2::new(centre.x, centre.y + 3.6), 0.9, color);
        }
        Kind::Keyword => {
            painter.line_segment(
                [Pos2::new(centre.x - 2.6, centre.y - 3.6), Pos2::new(centre.x + 2.2, centre.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(centre.x + 2.2, centre.y), Pos2::new(centre.x - 2.6, centre.y + 3.6)],
                stroke,
            );
        }
        Kind::Snippet => {
            for side in [-1.0_f32, 1.0] {
                let inner = centre.x + side * 1.6;
                let outer = centre.x + side * 3.6;
                painter.line_segment(
                    [Pos2::new(inner, centre.y - 4.0), Pos2::new(outer, centre.y - 4.0)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(outer, centre.y - 4.0), Pos2::new(outer, centre.y + 4.0)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(outer, centre.y + 4.0), Pos2::new(inner, centre.y + 4.0)],
                    stroke,
                );
            }
        }
    }
}

/// A filled triangle pointing right: run.
///
/// `task-1683`'s widget and the run tile both use it, and so does each row of the flyout at a
/// smaller size, which is what `scale` is for. Filled rather than outlined because it is the one
/// control on the title bar that starts something, and green wherever it means "start this",
/// which is the reference editor's own colour for the same button.
pub fn run(painter: &egui::Painter, centre: Pos2, color: Color32) {
    run_scaled(painter, centre, color, 1.0);
}

/// The same triangle at a fraction of its usual size.
///
/// `task-1949` names Font Awesome's `FaPlay`, and what that asks for is **proportion and corners**. The
/// triangle Unluminous drew was 7.8 points across and 10.4 tall — half again as tall as it was wide, which
/// is a spearhead. Font Awesome's is very slightly wider than it is tall, and every corner is rounded.
/// Both matter at this size: a play button is a shape people recognise before they read it, and the one
/// that is recognised is squat and soft rather than narrow and sharp.
///
/// It is **centred on its mass**, not on its bounding box, which is the same correction the drawing it
/// replaces made by hand: the third of the width a triangle's centroid sits back from its base is
/// exactly what makes a play button look centred in a square button.
pub fn run_scaled(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let back = centre.x - 3.2 * scale;
    let tip = centre.x + 6.4 * scale;
    let half = 4.5 * scale;
    painter.add(egui::Shape::convex_polygon(
        rounded_corners(
            &[
                Pos2::new(back, centre.y - half),
                Pos2::new(tip, centre.y),
                Pos2::new(back, centre.y + half),
            ],
            1.3 * scale,
        ),
        color,
        Stroke::NONE,
    ));
}

/// A polygon with each corner cut back by `radius` and replaced with three points round the turn.
///
/// `egui` fills a polygon from its points, so a rounded corner has to *be* points. Three of them at a
/// corner is enough: at the ten points an icon occupies, a cut this small is two or three pixels, and
/// nobody has ever counted the segments in one.
fn rounded_corners(points: &[Pos2], radius: f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(points.len() * 4);
    for (index, corner) in points.iter().enumerate() {
        let before = points[(index + points.len() - 1) % points.len()];
        let after = points[(index + 1) % points.len()];
        // How far back along each edge the cut starts, never more than a third of that edge or two
        // corners on a short edge would cross each other and turn the shape inside out.
        let step = |to: Pos2| {
            let (dx, dy) = (to.x - corner.x, to.y - corner.y);
            let length = (dx * dx + dy * dy).sqrt().max(0.001);
            let cut = radius.min(length / 3.0);
            Pos2::new(corner.x + dx / length * cut, corner.y + dy / length * cut)
        };
        let (from, to) = (step(before), step(after));
        out.push(from);
        // Two points pulled a third of the way back towards the corner, which is a quadratic Bezier
        // over the turn in all but name.
        for t in [0.33_f32, 0.67] {
            let n = 1.0 - t;
            out.push(Pos2::new(
                n * n * from.x + 2.0 * n * t * corner.x + t * t * to.x,
                n * n * from.y + 2.0 * n * t * corner.y + t * t * to.y,
            ));
        }
        out.push(to);
    }
    out
}

/// A filled square: stop.
pub fn stop(painter: &egui::Painter, centre: Pos2, color: Color32) {
    painter.rect_filled(
        Rect::from_center_size(centre, egui::Vec2::splat(9.0)),
        CornerRadius::same(1),
        color,
    );
}

/// An arrow going round in a circle: rerun.
///
/// Three quarters of a circle with a head on the end, drawn as line segments rather than as an arc
/// shape, which is how `color_wheel` already draws a ring: egui has no arc primitive and a
/// polyline of a dozen points is indistinguishable from one at this size.
pub fn rerun(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let radius = 5.2;
    let stroke = Stroke::new(1.4, color);
    let mut points: Vec<Pos2> = Vec::new();
    // From just past the top, clockwise, stopping short of where it started so the gap the head
    // sits in is visible.
    for step in 0..=18 {
        let angle = -std::f32::consts::FRAC_PI_2
            + 0.35
            + step as f32 / 18.0 * (std::f32::consts::TAU - 1.1);
        points.push(Pos2::new(centre.x + radius * angle.cos(), centre.y + radius * angle.sin()));
    }
    painter.add(egui::Shape::line(points, stroke));
    // The head, on the end that stopped short, pointing the way the arrow was going.
    let head = Pos2::new(centre.x + radius * 0.35_f32.cos(), centre.y - radius * 0.9);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(head.x - 3.2, head.y - 1.0),
            Pos2::new(head.x + 1.4, head.y - 3.0),
            Pos2::new(head.x + 1.0, head.y + 2.0),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Three lines of output with a stroke through them: clear.
///
/// Drawn rather than lettered, for the reason the tick is: the characters that would say this are
/// not in the fonts Unluminous hands egui, and one that is missing renders as an empty box.
pub fn clear(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    for (row, width) in [(-4.0, 5.0), (0.0, 6.5), (4.0, 3.5)] {
        painter.line_segment(
            [
                Pos2::new(centre.x - 5.5, centre.y + row),
                Pos2::new(centre.x - 5.5 + width, centre.y + row),
            ],
            stroke,
        );
    }
    painter.line_segment(
        [Pos2::new(centre.x + 6.0, centre.y - 5.5), Pos2::new(centre.x - 1.0, centre.y + 5.5)],
        Stroke::new(1.5, color),
    );
}

/// A small filled circle, which is what says a run is going.
pub fn state_dot(painter: &egui::Painter, centre: Pos2, color: Color32) {
    painter.circle_filled(centre, 3.2, color);
}

/// How wide a breakpoint dot is drawn, which is what the gutter reserves for it.
pub const BREAKPOINT_RADIUS: f32 = 4.5;

/// The breakpoint dot in the gutter: filled while it is on, a ring while it is off or while the
/// adapter has not bound it.
///
/// Drawn rather than lettered, which is what the style guide asks for and what every other mark in
/// the gutter already is. A ring rather than a second colour, because what is different about an
/// unverified breakpoint is that it is hollow — the program has not agreed to stop there yet.
pub fn breakpoint(painter: &egui::Painter, centre: Pos2, filled: bool, color: Color32) {
    breakpoint_at(painter, centre, filled, color, 1.0);
}

/// The same, `scale` times as large, for a gutter whose type has been zoomed. `task-2200`.
pub fn breakpoint_at(
    painter: &egui::Painter,
    centre: Pos2,
    filled: bool,
    color: Color32,
    scale: f32,
) {
    if filled {
        painter.circle_filled(centre, BREAKPOINT_RADIUS * scale, color);
    } else {
        painter.circle_stroke(
            centre,
            (BREAKPOINT_RADIUS - 0.75) * scale,
            Stroke::new(1.5 * scale, color),
        );
    }
}

/// The mark a breakpoint carrying a condition or a log message wears: a halo round the dot.
///
/// The reference editor puts a question mark on a conditional breakpoint, and a question mark is what this was
/// first drawn as — two short strokes at the dot's lower right. Blown up four times it read as a
/// **blob stuck to the dot** rather than as a mark, which at nine real pixels is what anybody would
/// see: there is no room inside or beside a nine-pixel circle for a glyph.
///
/// A ring round it has the one property that matters at this size — a silhouette that differs from
/// the plain dot's at a glance — and it cannot be confused with a **hollow** dot, because a hollow
/// one has nothing in the middle.
pub fn breakpoint_badge(painter: &egui::Painter, centre: Pos2, color: Color32) {
    painter.circle_stroke(
        centre,
        BREAKPOINT_RADIUS + 2.5,
        Stroke::new(1.2, color.gamma_multiply(0.7)),
    );
}

/// The bug on the activity bar's debug button: a body, three pairs of legs and two antennae.
///
/// Drawn rather than lettered, in the manner of every other icon here, and recognisable at the
/// eighteen points the rail draws its buttons at.
pub fn bug(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_bug(painter, centre, color),
        IconSet::Material => material_bug(painter, centre, color),
    }
}

/// A beetle with a head, a solid shell and six legs that fan, which is Line Awesome's `LiaBugSolid`.
///
/// `task-1949` names it, and two things separate it from the drawing it replaces. It has a **head**, so
/// the mark has a direction and reads as an animal rather than as a capsule with hairs on it. And its
/// legs **fan** — the front pair angled up, the middle pair straight out, the back pair angled down —
/// where Unluminous's three pairs all leaned the same way, which is what an insect looks like when it has
/// been knocked over.
///
/// Filled bodies and stroked limbs is the set's own rule: a shell is mass and a leg is a line.
fn material_bug(painter: &egui::Painter, centre: Pos2, color: Color32) {
    bug_at(painter, centre, color, 1.0);
}

/// The same beetle, `scale` times as large, so [`debug_run`] can put a small one beside a play triangle.
///
/// **The stroke has a floor and the legs do not shrink with everything else.** A leg drawn at
/// six tenths of a point is a grey smear, so a small beetle keeps a stroke a person can see and loses
/// length instead — which is the trade a mark at six points has to make, and is why the small one is
/// not simply the large one multiplied.
fn bug_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x * scale, centre.y + y * scale);
    let stroke = Stroke::new((1.4 * scale).max(1.0), color);
    painter.circle_filled(at(0.0, -4.4), 1.9 * scale, color);
    painter.rect_filled(
        Rect::from_min_max(at(-3.2, -3.4), at(3.2, 5.8)),
        CornerRadius::same(((3.2 * scale) as u8).max(1)),
        color,
    );
    // Three pairs, fanning: up at the front, out in the middle, down at the back. Shallow and short,
    // because long legs at a wide fan are six rays round a disc and read as a sun rather than as an
    // animal. The shell has to stay the largest thing in the mark.
    let reach = 2.0_f32.max(2.0 * scale);
    // A small beetle's legs go straight out: at fourteen pixels a leg that rises by one pixel is a
    // staircase, and three of them each side read as noise rather than as legs (`task-2219`).
    let fan = if scale < 1.0 { 0.0 } else { 1.0 };
    for (y, rise) in [(-1.8_f32, -1.1_f32 * fan), (0.8, 0.0), (3.4, 1.1 * fan)] {
        painter.line_segment([at(-3.2, y), at(-3.2, y) + egui::vec2(-reach, rise * scale)], stroke);
        painter.line_segment([at(3.2, y), at(3.2, y) + egui::vec2(reach, rise * scale)], stroke);
    }
    // Two antennae off the head, left off a small one: at three points long they are a pair of dots
    // above the mark rather than a pair of antennae on it.
    if scale > 0.7 {
        painter.line_segment([at(-1.2, -5.7), at(-2.6, -6.9)], stroke);
        painter.line_segment([at(1.2, -5.7), at(2.6, -6.9)], stroke);
    }
}

/// A beetle with a play triangle beside it: start this, under a debugger.
///
/// `task-1949` asks for VS Code's `VscDebugAlt` on the title bar's Debug button, and it is a genuinely
/// better mark than the plain bug that was there. The pair of buttons at the top right is **Run** and
/// **Debug the same configuration**, and drawing the first as a play triangle and the second as an
/// insect says they are two unrelated things. A play triangle with a bug on it says what the button
/// does: the same start, watched.
///
/// The plain [`bug`] stays where it belongs — the rail's Debug tile button and the exception
/// breakpoints flyout, which are about the debugger itself rather than about starting it.
pub fn debug_run(painter: &egui::Painter, centre: Pos2, color: Color32) {
    // **The beetle is the mark and the triangle is a badge on it**, which is not the reference's own
    // balance and is the one thing about it that had to change. VS Code draws a large play *outline*
    // with a bug across its lower left, and that works at the sixteen pixels VS Code draws it at. This
    // button is twenty four points and the mark inside it is twelve, which on an ordinary display is
    // fourteen pixels — and two shapes of equal weight at fourteen pixels is a smudge. It was drawn
    // that way first and photographed in the real window, and neither half could be made out.
    //
    // So one shape carries the mark and the other says what kind of start it is. The beetle carries it
    // because it is the half that is *different* from the Run button beside it.
    bug_at(painter, Pos2::new(centre.x - 2.6, centre.y + 1.4), color, 0.85);
    painter.add(egui::Shape::convex_polygon(
        rounded_corners(
            &[
                Pos2::new(centre.x + 2.9, centre.y - 7.6),
                Pos2::new(centre.x + 8.2, centre.y - 4.6),
                Pos2::new(centre.x + 2.9, centre.y - 1.6),
            ],
            0.9,
        ),
        color,
        Stroke::NONE,
    ));
}

/// The outlined insect Unluminous shipped with.
fn classic_bug(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let body = Rect::from_center_size(centre, egui::Vec2::new(8.0, 10.0));
    painter.rect_stroke(body, CornerRadius::same(4), stroke, egui::StrokeKind::Middle);
    // The three pairs of legs, evenly down the body, which is what makes it read as an insect
    // rather than as a rounded rectangle.
    for step in 0..3 {
        let y = body.top() + 2.5 + step as f32 * 2.75;
        painter.line_segment(
            [Pos2::new(body.left(), y), Pos2::new(body.left() - 3.0, y - 1.0)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(body.right(), y), Pos2::new(body.right() + 3.0, y - 1.0)],
            stroke,
        );
    }
    painter.line_segment(
        [Pos2::new(centre.x - 1.5, body.top()), Pos2::new(centre.x - 3.5, body.top() - 3.0)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x + 1.5, body.top()), Pos2::new(centre.x + 3.5, body.top() - 3.0)],
        stroke,
    );
}

/// Resume: the play triangle with a bar in front of it, which is what every debugger draws.
pub fn resume(painter: &egui::Painter, centre: Pos2, color: Color32) {
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(centre.x - 6.0, centre.y - 5.0), egui::Vec2::new(2.0, 10.0)),
        CornerRadius::same(1),
        color,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(centre.x - 1.0, centre.y - 5.5),
            Pos2::new(centre.x + 6.0, centre.y),
            Pos2::new(centre.x - 1.0, centre.y + 5.5),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Which of the three stepping pictures [`step`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepIcon {
    Over,
    Into,
    Out,
}

/// The three stepping icons, which differ only in where the arrow goes.
///
/// One function rather than three, because they are one picture with a parameter: a line the program
/// is on with the statement as a dot on it, and an arrow that goes over it, into it, or out of it.
/// Drawing them separately would be three chances for the three to stop looking like a set.
pub fn step(painter: &egui::Painter, centre: Pos2, kind: StepIcon, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let base = centre.y + 5.0;
    painter
        .line_segment([Pos2::new(centre.x - 6.0, base), Pos2::new(centre.x + 6.0, base)], stroke);
    match kind {
        StepIcon::Over => {
            // An arc that hops over the dot, as three segments: a real arc would be a dozen points
            // for a shape eleven points wide, and a glyph is not an option here.
            painter.line_segment(
                [Pos2::new(centre.x - 5.0, base - 1.0), Pos2::new(centre.x - 2.5, base - 5.5)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(centre.x - 2.5, base - 5.5), Pos2::new(centre.x + 2.5, base - 5.5)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(centre.x + 2.5, base - 5.5), Pos2::new(centre.x + 5.0, base - 1.0)],
                stroke,
            );
            painter.circle_filled(Pos2::new(centre.x, base - 1.5), 1.8, color);
        }
        StepIcon::Into => {
            painter.line_segment(
                [Pos2::new(centre.x, base - 9.0), Pos2::new(centre.x, base - 3.5)],
                stroke,
            );
            arrow_head(painter, Pos2::new(centre.x, base - 1.5), 1.0, color);
        }
        StepIcon::Out => {
            painter.line_segment(
                [Pos2::new(centre.x, base - 1.5), Pos2::new(centre.x, base - 7.5)],
                stroke,
            );
            arrow_head(painter, Pos2::new(centre.x, base - 9.5), -1.0, color);
        }
    }
}

/// A small filled triangle pointing up or down, which is the head of the two stepping arrows.
fn arrow_head(painter: &egui::Painter, tip: Pos2, direction: f32, color: Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            tip,
            Pos2::new(tip.x - 3.0, tip.y - 3.5 * direction),
            Pos2::new(tip.x + 3.0, tip.y - 3.5 * direction),
        ],
        color,
        Stroke::NONE,
    ));
}

/// A stack of rows of decreasing width: a list of things waiting, which is what a backlog is.
pub fn stack(painter: &egui::Painter, centre: Pos2, color: Color32) {
    for (row, width) in [(-4.0_f32, 6.0_f32), (0.0, 5.0), (4.0, 3.5)] {
        painter.line_segment(
            [
                Pos2::new(centre.x - width, centre.y + row),
                Pos2::new(centre.x + width, centre.y + row),
            ],
            Stroke::new(1.6, color),
        );
    }
}

/// A diamond, which is what the reference board marks its epics with.
///
/// An outline rather than a filled shape, so it reads at the same weight as the tick and the stack beside
/// it — a solid lozenge at this size is a blob.
pub fn diamond(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let reach = 5.5;
    let points = [
        Pos2::new(centre.x, centre.y - reach),
        Pos2::new(centre.x + reach, centre.y),
        Pos2::new(centre.x, centre.y + reach),
        Pos2::new(centre.x - reach, centre.y),
    ];
    for pair in 0..4 {
        painter.line_segment([points[pair], points[(pair + 1) % 4]], Stroke::new(1.6, color));
    }
}

/// A speech mark: a small rounded box with a tail, which is what a comment count is drawn beside.
pub fn comment(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let box_rect =
        Rect::from_center_size(Pos2::new(centre.x, centre.y - 1.0), egui::Vec2::new(11.0, 8.0));
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(2),
        Stroke::new(1.3, color),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(centre.x - 2.0, box_rect.max.y),
            Pos2::new(centre.x - 3.5, box_rect.max.y + 3.0),
        ],
        Stroke::new(1.3, color),
    );
}

/// Two overlapping sheets, which is what a copy button is drawn with.
///
/// Drawn rather than lettered, and drawn rather than borrowed: `icon::comment` was standing in for it
/// and a speech mark does not mean copy — beside a message it means the message.
pub fn copy(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let sheet = egui::Vec2::new(7.5, 9.0);
    // The one behind, offset up and left, drawn first so the front one covers its corner.
    painter.rect_stroke(
        Rect::from_center_size(Pos2::new(centre.x - 1.5, centre.y - 1.5), sheet),
        CornerRadius::same(2),
        Stroke::new(1.2, color),
        egui::StrokeKind::Inside,
    );
    let front = Rect::from_center_size(Pos2::new(centre.x + 1.5, centre.y + 1.5), sheet);
    painter.rect_filled(front, CornerRadius::same(2), color.gamma_multiply(0.0));
    painter.rect_stroke(
        front,
        CornerRadius::same(2),
        Stroke::new(1.4, color),
        egui::StrokeKind::Inside,
    );
}

/// A spanner: a thick open head, and the handle leaving its jaws diagonally.
///
/// `task-2060` asks for it against the tool calls in the chat pane, where a tick used to stand: a
/// tick says *this was ticked off*, and a tool call is not an item on a checklist — it is the model
/// reaching for a tool. Lucide's `wrench` is the reference.
///
/// **The head is a heavy ring with a wide notch, and that is the whole of what makes it a wrench.**
/// Lucide draws it as one filled path: a thick annulus with a V cut out of its lower left, and a
/// tapering bar leaving the cut. Drawn thin, the same geometry is a magnifying glass with its handle
/// on the wrong side — which is what the first version of this was, and `icons_material.png` had it
/// two cells from `magnifier` where the likeness was impossible to miss. So the ring is as thick as
/// the handle and the notch is a quarter of it.
pub fn wrench(painter: &egui::Painter, centre: Pos2, color: Color32) {
    wrench_at(painter, centre, color, 1.0);
}

/// The same, `scale` times as large. See [`cross_at`] for why one more mark takes a scale.
pub fn wrench_at(painter: &egui::Painter, centre: Pos2, color: Color32, scale: f32) {
    // The jaws face down and to the left, which is where the handle goes.
    let jaws = std::f32::consts::FRAC_PI_4 * 3.0;
    // A hundred degrees of it, so the head is a **C** rather than a circle with a nick in it. That is
    // the one thing that tells this mark from `magnifier` two cells away on the sheet, whose lens is
    // a closed thin ring; narrower, the two are the same drawing at the fourteen pixels a person sees.
    let open = 0.9;
    let weight = 2.2 * scale;
    let radius = 3.3 * scale;
    let head = Pos2::new(centre.x + 2.1 * scale, centre.y - 2.1 * scale);
    let mut ring: Vec<Pos2> = Vec::new();
    for step in 0..=24 {
        let angle = jaws + open + step as f32 / 24.0 * (std::f32::consts::TAU - open * 2.0);
        ring.push(Pos2::new(head.x + radius * angle.cos(), head.y + radius * angle.sin()));
    }
    painter.add(egui::Shape::line(ring, Stroke::new(weight, color)));
    // The handle, out of the jaws and down to the far corner, at the head's own weight so the two
    // read as one tool rather than as a ring with a scratch beside it.
    painter.line_segment(
        [
            Pos2::new(head.x + radius * jaws.cos(), head.y + radius * jaws.sin()),
            Pos2::new(centre.x - 4.4 * scale, centre.y + 4.4 * scale),
        ],
        Stroke::new(weight, color),
    );
}

/// A speech bubble with two lines in it, which is what `pane.icon = chat` draws.
///
/// `comment` is the same idea at eleven points across, drawn beside a comment count on a card; this
/// one is the rail's size and has the lines in it, because at that size an empty bubble reads as a
/// rounded rectangle. Drawn rather than lettered, which is `design/style-guide.md`'s rule for every
/// icon here: a drawn icon takes the tint it is given and follows the rail's own three states.
pub fn chat(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_chat(painter, centre, color),
        IconSet::Material => material_chat(painter, centre, color),
    }
}

/// A speech bubble with a bot's antenna on top of it and two eyes inside it.
///
/// `task-1949` names Lucide's `LuBotMessageSquare`, and it is a better mark than the filled bubble it
/// replaces for a reason the pane itself gives: what is on the other end of this pane is a **program**,
/// not a person, and a plain bubble is what every messaging application in the world draws. The antenna
/// and the eyes are what say which.
///
/// It is an outline, where the rest of this set fills. That is not a drift: the eyes have to be *inside*
/// the bubble, and inside a filled bubble they would have to be painted in the ground — the one thing
/// this set does not do, because an icon has one colour and is drawn over four different grounds. A
/// filled bot with no eyes is a filled bubble.
///
/// **Lucide's two ears are left off.** They are one point of stroke hanging a point clear of the bubble
/// on each side, which at the twelve physical pixels this occupies on an ordinary display is a speck
/// beside the mark rather than a part of it.
fn material_chat(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    let stroke = Stroke::new(1.4, color);
    // The bubble, clockwise from the top left, with the tail hanging off the bottom left corner the way
    // Lucide's does: the tail's own left side *is* the bubble's left edge carried on downwards.
    painter.add(egui::Shape::closed_line(
        vec![
            at(-3.7, -3.2),
            at(3.7, -3.2),
            at(5.0, -2.0),
            at(5.0, 3.0),
            at(3.7, 4.3),
            at(-2.0, 4.3),
            at(-5.0, 5.9),
            at(-5.0, -2.0),
        ],
        stroke,
    ));
    // The antenna: a stem off the top with a nub turned to the left, which is the reference's own shape
    // and is what stops it reading as an aerial on a car.
    painter.add(egui::Shape::line(vec![at(0.0, -3.2), at(0.0, -5.7), at(-2.5, -5.7)], stroke));
    // Two eyes.
    for x in [-1.9_f32, 1.9] {
        painter.line_segment([at(x, -0.4), at(x, 1.3)], stroke);
    }
}

/// The outlined bubble Unluminous shipped with.
fn classic_chat(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let box_rect =
        Rect::from_center_size(Pos2::new(centre.x, centre.y - 1.0), egui::Vec2::new(13.0, 10.0));
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(3),
        Stroke::new(1.4, color),
        egui::StrokeKind::Inside,
    );
    // The tail, down and to the left, which is what tells a bubble from a box at this size.
    painter.line_segment(
        [
            Pos2::new(centre.x - 2.5, box_rect.max.y),
            Pos2::new(centre.x - 4.5, box_rect.max.y + 3.5),
        ],
        Stroke::new(1.4, color),
    );
    // Two lines of words in it. Inset by three so neither touches the stroke.
    for (index, share) in [1.0_f32, 0.62].into_iter().enumerate() {
        let y = box_rect.top() + 3.5 + index as f32 * 3.0;
        let left = box_rect.left() + 3.0;
        let width = (box_rect.width() - 6.0) * share;
        painter.line_segment(
            [Pos2::new(left, y), Pos2::new(left + width, y)],
            Stroke::new(1.2, color),
        );
    }
}

/// The four columns of a task board, which is what `pane.icon = board` draws.
///
/// Drawn rather than lettered, which is the rule `design/style-guide.md` sets for every icon here: a
/// drawn icon takes the tint it is given, so it follows the rail's own three states and the window's
/// colours rather than carrying a colour of its own.
pub fn board(painter: &egui::Painter, centre: Pos2, color: Color32) {
    match super::icons() {
        IconSet::Classic => classic_board(painter, centre, color),
        IconSet::Material => material_board(painter, centre, color),
    }
}

/// A clipboard with a list on it, which is what the board actually holds.
///
/// `task-1949` names Lucide's `LuClipboardList`. It replaces three columns under a bar, and the reason
/// it is better is the same reason that drawing carried a paragraph of its own defending itself: three
/// columns of different heights is a **chart**, and every note explaining that the bar across the top is
/// what stops it being one is a note about a mark that does not read. A clipboard needs no such note,
/// and what is on this board is a list of tickets rather than four lanes of anything.
///
/// The body is open across the top where the clip sits, which is the reference's own construction: the
/// clip is a second shape drawn over the gap, so the two never double their strokes.
fn material_board(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + x, centre.y + y);
    let stroke = Stroke::new(1.4, color);
    painter.add(egui::Shape::line(
        vec![
            at(-2.3, -4.4),
            at(-3.6, -4.4),
            at(-4.6, -3.4),
            at(-4.6, 4.6),
            at(-3.6, 5.6),
            at(3.6, 5.6),
            at(4.6, 4.6),
            at(4.6, -3.4),
            at(3.6, -4.4),
            at(2.3, -4.4),
        ],
        stroke,
    ));
    painter.rect_stroke(
        Rect::from_min_max(at(-2.3, -5.9), at(2.3, -3.4)),
        CornerRadius::same(1),
        stroke,
        egui::StrokeKind::Middle,
    );
    // Two rows, each a bullet and the line it belongs to.
    for y in [-0.8_f32, 2.3] {
        painter.circle_filled(at(-2.5, y), 0.8, color);
        painter.line_segment([at(-0.7, y), at(3.0, y)], Stroke::new(1.3, color));
    }
}

/// The four columns Unluminous shipped with.
fn classic_board(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let half = 5.5;
    let column = 2.4;
    // Four columns of different heights, which is what a board with different numbers of cards in each
    // lane looks like at this size.
    let heights = [1.0, 0.62, 0.85, 0.45];
    for (index, share) in heights.into_iter().enumerate() {
        let x = centre.x - half + index as f32 * (column + 1.0);
        let height = half * 2.0 * share;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, centre.y - half), egui::Vec2::new(column, height)),
            CornerRadius::same(1),
            color,
        );
    }
}

/// A database: the cylinder every tool in the world draws for one.
///
/// Drawn rather than lettered, which is the rule `design/style-guide.md` sets for every icon here: a
/// drawn icon takes the tint it is given, so it follows the rail's three states and the window's
/// colours rather than carrying a colour of its own. Three bands, because two read as a coin and four
/// as a stack of plates at sixteen points.
///
/// `task-1949` names Tabler's `TbDatabase`, and what that changes is how the sides are drawn. Unluminous
/// drew a smile at each level and then two straight lines down the outside, so the outline had corners
/// in it where a cylinder has none. Tabler draws each level as **one** path — down the left, round the
/// bottom, back up the right — so the side and the curve are the same stroke and meet the way they do
/// on a drum.
pub fn database(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let half_width = 5.2;
    let squash = 1.95;
    let stroke = Stroke::new(1.3, color);
    let top = centre.y - 3.9;
    // Half an ellipse, from the left of it to the right, bulging by `squash` in the direction given.
    let half = |y: f32, downwards: bool| -> Vec<Pos2> {
        let sign = if downwards { 1.0 } else { -1.0 };
        (0..=16)
            .map(|step| {
                let angle = std::f32::consts::PI * step as f32 / 16.0;
                Pos2::new(centre.x - half_width * angle.cos(), y + sign * squash * angle.sin())
            })
            .collect()
    };
    // The top, drawn whole, because it is the face of the drum rather than the edge of one.
    let mut lid = half(top, true);
    lid.extend(half(top, false).into_iter().rev());
    painter.add(egui::Shape::closed_line(lid, stroke));
    // Two more levels under it. Each is one stroke: down the left side, round the bottom and up the
    // right, so the sides are part of the curve rather than two lines laid against it.
    for level in 0..2 {
        let from = top + level as f32 * 3.9;
        let to = from + 3.9;
        let mut wall = vec![Pos2::new(centre.x - half_width, from)];
        wall.extend(half(to, true));
        wall.push(Pos2::new(centre.x + half_width, from));
        painter.add(egui::Shape::line(wall, stroke));
    }
}

/// A design: a page frame with a pen nib across its lower right corner, which is the Designer's mark.
///
/// One colour, so it follows the window's colours the way every other mark on the rail does. The frame has a
/// header rule, which is what tells a page from a window, and the nib is a filled triangle on a stroke so it
/// is still a pen at fourteen points.
pub fn design(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let frame = Rect::from_center_size(
        Pos2::new(centre.x - 1.0, centre.y - 1.0),
        egui::Vec2::new(11.0, 9.0),
    );
    painter.rect_stroke(
        frame,
        CornerRadius::same(2),
        Stroke::new(1.2, color),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [Pos2::new(frame.left(), frame.top() + 3.2), Pos2::new(frame.right(), frame.top() + 3.2)],
        Stroke::new(1.0, color),
    );
    let tip = Pos2::new(centre.x + 1.0, centre.y + 6.2);
    painter.line_segment(
        [Pos2::new(centre.x + 6.2, centre.y + 0.6), Pos2::new(centre.x + 2.2, centre.y + 4.8)],
        Stroke::new(2.0, color),
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(centre.x + 3.6, centre.y + 3.6),
            Pos2::new(centre.x + 0.4, centre.y + 4.4),
            tip,
        ],
        color,
        Stroke::NONE,
    ));
}

/// A document: a page with its top right corner folded over and three lines of text, the last one short.
/// The Word plugin's settings page (`task-2341`).
/// The Skills Manager's mark: three squares in an L and a fourth lifted away to the top right, after Lucide's
/// `blocks` (`task-2396`).
pub fn blocks(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let cell = 4.6;
    let gap = 0.0;
    let left = centre.x - 6.0;
    let bottom = centre.y + 6.0;
    let square = |x: f32, y: f32| Rect::from_min_size(Pos2::new(x, y), egui::Vec2::splat(cell));
    for rect in [
        square(left, bottom - cell * 2.0 - gap),
        square(left, bottom - cell),
        square(left + cell + gap, bottom - cell),
    ] {
        painter.rect_stroke(rect, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
    }
    let lifted =
        Rect::from_min_size(Pos2::new(centre.x + 1.4, centre.y - 6.0), egui::Vec2::splat(cell));
    painter.rect_stroke(lifted, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
}

pub fn document(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let page = Rect::from_center_size(centre, egui::Vec2::new(10.0, 13.0));
    let fold = 3.2;
    let stroke = Stroke::new(1.2, color);
    let outline = vec![
        page.left_top(),
        Pos2::new(page.right() - fold, page.top()),
        Pos2::new(page.right(), page.top() + fold),
        page.right_bottom(),
        page.left_bottom(),
        page.left_top(),
    ];
    painter.add(egui::Shape::line(outline, stroke));
    painter.line_segment(
        [
            Pos2::new(page.right() - fold, page.top()),
            Pos2::new(page.right() - fold, page.top() + fold),
        ],
        Stroke::new(1.0, color),
    );
    painter.line_segment(
        [
            Pos2::new(page.right() - fold, page.top() + fold),
            Pos2::new(page.right(), page.top() + fold),
        ],
        Stroke::new(1.0, color),
    );
    for (row, width) in [(5.2, 6.0), (7.6, 6.0), (10.0, 3.6)] {
        let y = page.top() + row;
        painter.line_segment(
            [Pos2::new(page.left() + 2.0, y), Pos2::new(page.left() + 2.0 + width, y)],
            Stroke::new(1.0, color),
        );
    }
}

/// A table: a grid with a heavier first row, which is what a header is.
pub fn table(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let rect = Rect::from_center_size(centre, egui::Vec2::new(13.0, 11.0));
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.2, color),
        egui::StrokeKind::Inside,
    );
    // The header rule, heavier than the rest, which is what tells a table from a window.
    let header = rect.top() + 3.5;
    painter.line_segment(
        [Pos2::new(rect.left(), header), Pos2::new(rect.right(), header)],
        Stroke::new(1.4, color),
    );
    painter.line_segment(
        [Pos2::new(rect.left(), header + 3.5), Pos2::new(rect.right(), header + 3.5)],
        Stroke::new(1.0, color),
    );
    let column = rect.left() + rect.width() * 0.45;
    painter.line_segment(
        [Pos2::new(column, rect.top()), Pos2::new(column, rect.bottom())],
        Stroke::new(1.0, color),
    );
}

/// A ring with a hub and four nodes on spokes, which is the Realm's mark - `task-2202`.
///
/// Drawn from `realm-icon.svg`, the shape the plugin's own picture was made from (`plugins/realm/icon.md`),
/// in one colour so it follows the window's colours the way every other mark on the rail does. The
/// numbers are that drawing's, which is 128 units across, scaled to fourteen points.
pub fn realm(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let unit = 14.0 / 128.0;
    painter.circle_stroke(centre, 56.0 * unit, Stroke::new(1.15, color));
    let spoke = Stroke::new(1.0, color);
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let end = Pos2::new(centre.x + dx * 26.0 * unit, centre.y + dy * 26.0 * unit);
        painter.line_segment([centre, end], spoke);
        painter.circle_filled(end, 11.0 * unit + 0.1, color);
    }
    painter.circle_filled(centre, 15.0 * unit + 0.1, color);
}

/// A sound: a speaker with two waves in front of it, for an audio node - `task-2202`.
pub fn audio(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let left = centre.x - 6.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(left, centre.y - 2.0),
            Pos2::new(left + 2.6, centre.y - 2.0),
            Pos2::new(left + 5.6, centre.y - 5.0),
            Pos2::new(left + 5.6, centre.y + 5.0),
            Pos2::new(left + 2.6, centre.y + 2.0),
            Pos2::new(left, centre.y + 2.0),
        ],
        color,
        Stroke::NONE,
    ));
    for radius in [3.2_f32, 6.0] {
        let steps = 8;
        let mut last = None;
        for step in 0..=steps {
            let angle = -0.9 + 1.8 * step as f32 / steps as f32;
            let at = Pos2::new(left + 5.0 + radius * angle.cos(), centre.y + radius * angle.sin());
            if let Some(from) = last {
                painter.line_segment([from, at], stroke);
            }
            last = Some(at);
        }
    }
}

/// A photograph: a frame with two peaks and a sun, for a picture node - `task-2202`.
///
/// Not [`image`], which is what a browser node already wears, so a picture and a web page on one canvas
/// can be told apart by their marks.
pub fn photo(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let frame = Rect::from_center_size(centre, egui::Vec2::new(13.0, 11.0));
    painter.rect_stroke(
        frame,
        CornerRadius::same(1),
        Stroke::new(1.2, color),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(Pos2::new(frame.right() - 3.4, frame.top() + 3.2), 1.2, color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(frame.left() + 1.5, frame.bottom() - 1.5),
            Pos2::new(frame.left() + 4.5, frame.bottom() - 6.0),
            Pos2::new(frame.left() + 7.5, frame.bottom() - 1.5),
        ],
        color,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(frame.left() + 5.5, frame.bottom() - 1.5),
            Pos2::new(frame.left() + 8.5, frame.bottom() - 4.5),
            Pos2::new(frame.right() - 1.5, frame.bottom() - 1.5),
        ],
        color,
        Stroke::NONE,
    ));
}

/// A film: a frame with a play triangle in it, for a video node - `task-2202`.
pub fn video(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let frame = Rect::from_center_size(centre, egui::Vec2::new(13.0, 10.0));
    painter.rect_stroke(
        frame,
        CornerRadius::same(2),
        Stroke::new(1.2, color),
        egui::StrokeKind::Inside,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(centre.x - 1.8, centre.y - 2.8),
            Pos2::new(centre.x + 2.8, centre.y),
            Pos2::new(centre.x - 1.8, centre.y + 2.8),
        ],
        color,
        Stroke::NONE,
    ));
}

/// A question mark, for a node of a kind this Unluminous does not know - `task-2202`.
///
/// Drawn as a hook and a dot rather than lettered, for the reason every mark here is drawn: a glyph
/// from the interface's font would change with the font.
pub fn unknown(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let top = Pos2::new(centre.x, centre.y - 2.4);
    let steps = 10;
    let mut last = None;
    for step in 0..=steps {
        // From the left of the hook, over the top, and round to the right and down.
        let angle = std::f32::consts::PI * (1.0 + 1.25 * step as f32 / steps as f32);
        let at = Pos2::new(top.x + 3.2 * angle.cos(), top.y + 3.2 * angle.sin());
        if let Some(from) = last {
            painter.line_segment([from, at], stroke);
        }
        last = Some(at);
    }
    if let Some(end) = last {
        painter.line_segment([end, Pos2::new(centre.x, centre.y + 2.6)], stroke);
    }
    painter.circle_filled(Pos2::new(centre.x, centre.y + 5.2), 0.9, color);
}

/// An undo arrow, in the shape every icon button takes.
///
/// `undo_redo` already draws one and takes a direction; this is that with the direction bound, so it
/// can be passed to `controls::icon_button`, which takes a plain `fn(&Painter, Pos2, Color32)`.
pub fn undo(painter: &egui::Painter, centre: Pos2, color: Color32) {
    undo_redo(painter, centre, false, color);
}

/// A key, which is what marks the column a row is addressed by.
///
/// A tick was tried first and read as "this one is selected", which in a tree whose chosen row is
/// already a pill is exactly the wrong thing to say. A key says what the mark means without a
/// tooltip, which is what an icon is for.
pub fn key(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let bow = Pos2::new(centre.x - 3.5, centre.y - 1.5);
    painter.circle_stroke(bow, 2.6, Stroke::new(1.3, color));
    // The shaft, running up and to the right out of the bow.
    let end = Pos2::new(centre.x + 4.5, centre.y - 4.0);
    painter.line_segment([Pos2::new(bow.x + 1.8, bow.y - 1.4), end], Stroke::new(1.3, color));
    // Two teeth on the underside of it.
    for along in [0.45_f32, 0.75] {
        let at = Pos2::new(
            bow.x + 1.8 + (end.x - bow.x - 1.8) * along,
            bow.y - 1.4 + (end.y - bow.y + 1.4) * along,
        );
        painter.line_segment([at, Pos2::new(at.x + 1.6, at.y + 2.4)], Stroke::new(1.3, color));
    }
}

/// A paper airplane: send.
///
/// `task-2235`. The Agent-Chat design's send button carries it, drawn on the canvas as
/// `M21.5 2.5 14.6 21.4l-4-8-8-4z` with a quarter-tinted body and a fold line from the nose to the
/// middle. Here it is that path at half size round the centre, at the 1.3 point stroke the clock, the
/// key and the file are drawn with, so it sits among the other marks at the same weight.
pub fn send(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + (x - 12.0) * 0.5, centre.y + (y - 12.0) * 0.5);
    let outline = vec![at(21.5, 2.5), at(14.6, 21.4), at(10.6, 13.4), at(2.6, 9.4)];
    painter.add(egui::Shape::convex_polygon(
        outline.clone(),
        color.gamma_multiply(0.22),
        Stroke::NONE,
    ));
    painter.add(egui::Shape::closed_line(outline, Stroke::new(1.3, color)));
    painter.line_segment([at(21.5, 2.5), at(10.6, 13.4)], Stroke::new(1.3, color));
}

/// A pencil: change what this says.
///
/// `task-2261`. The button that edits a comment on a ticket, beside the paper airplane that sends it to the
/// agent. `rux`'s own `Icon::Edit` path, `M16 4l4 4-11 11H5v-4L16 4Z`, at half size round the centre and at
/// the 1.3 point stroke [`send`] is drawn with, with the line across the body where the point is sharpened.
pub fn pencil(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let at = |x: f32, y: f32| Pos2::new(centre.x + (x - 12.0) * 0.5, centre.y + (y - 12.0) * 0.5);
    let outline = vec![at(16.0, 4.0), at(20.0, 8.0), at(9.0, 19.0), at(5.0, 19.0), at(5.0, 15.0)];
    painter.add(egui::Shape::closed_line(outline, Stroke::new(1.3, color)));
    painter.line_segment([at(13.0, 7.0), at(17.0, 11.0)], Stroke::new(1.3, color));
}

/// The microphone inside the left of the Agent-Chat prompt (`task-2290`): a capsule, the cradle under it, the
/// stem and the foot. Thirteen points tall, in the weight of the rail's line marks.
pub fn microphone(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = Stroke::new(1.35, color);
    let capsule = Rect::from_center_size(Pos2::new(centre.x, centre.y - 2.2), Vec2::new(4.6, 8.0));
    painter.rect_stroke(capsule, egui::CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
    let cradle: Vec<Pos2> = (0..=12)
        .map(|step| {
            let angle = std::f32::consts::PI * step as f32 / 12.0;
            Pos2::new(centre.x + 4.4 * angle.cos(), centre.y - 1.4 + 4.4 * angle.sin())
        })
        .collect();
    painter.add(egui::Shape::line(cradle, stroke));
    painter.line_segment(
        [Pos2::new(centre.x, centre.y + 3.0), Pos2::new(centre.x, centre.y + 5.6)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(centre.x - 2.6, centre.y + 5.6), Pos2::new(centre.x + 2.6, centre.y + 5.6)],
        stroke,
    );
}

/// A flag on a pole, outlined: report an issue (`task-2276`).
///
/// Drawn from Ionicons 5's `flag-outline`, which is react-icons' `IoFlagOutline`, the mark the ticket names.
/// Its path is on a 512 unit grid: a pole from (80, 464) up to (80, 68), and a flag whose top edge rises to
/// (160, 48), waves down to (352, 96) and up to (429, 80), runs straight down the right to (432, 304), and
/// whose bottom edge waves back through (352, 320) and (160, 288) to meet the pole at (80, 304). The curves
/// here are that path's own Bezier control points, sampled into a polyline, scaled so the mark is thirteen
/// points tall and centred on `centre`.
pub fn flag(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let scale = 13.0 / 416.0;
    let at =
        |x: f32, y: f32| Pos2::new(centre.x + (x - 256.0) * scale, centre.y + (y - 256.0) * scale);
    let stroke = Stroke::new(1.35, color);
    painter.line_segment([at(80.0, 464.0), at(80.0, 68.0)], stroke);
    let mut points = vec![at(80.0, 68.0)];
    let curve = |points: &mut Vec<Pos2>,
                 from: (f32, f32),
                 one: (f32, f32),
                 two: (f32, f32),
                 to: (f32, f32)| {
        for step in 1..=10 {
            let t = step as f32 / 10.0;
            let u = 1.0 - t;
            let x = u * u * u * from.0
                + 3.0 * u * u * t * one.0
                + 3.0 * u * t * t * two.0
                + t * t * t * to.0;
            let y = u * u * u * from.1
                + 3.0 * u * u * t * one.1
                + 3.0 * u * t * t * two.1
                + t * t * t * to.1;
            points.push(at(x, y));
        }
    };
    curve(&mut points, (80.0, 68.0), (92.0, 56.0), (113.0, 48.0), (160.0, 48.0));
    curve(&mut points, (160.0, 48.0), (224.0, 48.0), (305.0, 96.0), (352.0, 96.0));
    curve(&mut points, (352.0, 96.0), (379.0, 96.0), (405.0, 90.0), (429.0, 80.0));
    points.push(at(432.0, 82.0));
    points.push(at(432.0, 301.0));
    curve(&mut points, (430.0, 304.0), (421.0, 309.0), (392.0, 320.0), (352.0, 320.0));
    curve(&mut points, (352.0, 320.0), (304.0, 320.0), (224.0, 288.0), (160.0, 288.0));
    curve(&mut points, (160.0, 288.0), (96.0, 288.0), (80.0, 304.0), (80.0, 304.0));
    painter.add(egui::Shape::line(points, stroke));
}

/// Which way of looking at a piece of Markdown a [`page_mark`] stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageMark {
    /// The source.
    Raw,
    /// The source beside what it renders as.
    SideBySide,
    /// What it renders as.
    Preview,
}

/// The three view modes, drawn as small pictures of what each one shows.
///
/// Raw Markdown is a page of even lines. Side by side is a page split down the middle. Preview is a
/// page with a heading bar above its lines. Drawn rather than lettered, to match the alignment buttons.
pub fn page_mark(painter: &egui::Painter, area: Rect, mode: PageMark, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    // The page.
    painter.rect_stroke(area, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    let inner = area.shrink(3.5);
    let line = |from: Pos2, to: Pos2| painter.line_segment([from, to], Stroke::new(1.1, color));
    match mode {
        PageMark::Raw => {
            // Three even lines, the same on every row, because raw Markdown is just text.
            for row in 0..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0;
                line(Pos2::new(inner.left(), y), Pos2::new(inner.right(), y));
            }
        }
        PageMark::SideBySide => {
            // A line down the middle, with rows either side of it.
            let middle = area.center().x;
            painter.line_segment(
                [Pos2::new(middle, area.top() + 1.0), Pos2::new(middle, area.bottom() - 1.0)],
                stroke,
            );
            for row in 0..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0;
                line(Pos2::new(inner.left(), y), Pos2::new(middle - 2.0, y));
                line(Pos2::new(middle + 2.0, y), Pos2::new(inner.right(), y));
            }
        }
        PageMark::Preview => {
            // A thick heading bar, then two thinner lines, which is what a rendered page looks like.
            let bar =
                Rect::from_min_size(inner.left_top(), egui::Vec2::new(inner.width() * 0.62, 2.6));
            painter.rect_filled(bar, CornerRadius::same(1), color);
            for row in 1..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0 + 1.0;
                let width = if row == 2 { inner.width() * 0.75 } else { inner.width() };
                line(Pos2::new(inner.left(), y), Pos2::new(inner.left() + width, y));
            }
        }
    }
}
