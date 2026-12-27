//! A picture opened in a tab: the decoded pixels, how far it is zoomed, and where it has been dragged to.
//!
//! `task-1658` asks to be able to look at an image without leaving the editor, so a picture is a second
//! kind of thing a tab can hold. Everything about one file lives in `app::files::OpenFile`, and this is
//! what that holds when the file is a picture rather than text.
//!
//! Three decisions worth writing down.
//!
//! **It is decoded once, when the tab is opened.** Decoding on every frame would decode a photograph
//! sixty times a second, and the texture has to be uploaded to the graphics card anyway. The pixels are
//! kept only until the upload, which needs an `egui::Context` and so cannot happen where the file is read.
//!
//! **A file that will not decode is a tab that says so**, rather than a row in the explorer that quietly
//! does nothing when it is clicked. `services::file_kind::is_image` answers from the extension alone
//! because the explorer asks it of every row; the decoder is what really knows, and this is where its
//! answer is kept.
//!
//! **Zoom starts as "fit", not as one to one.** Opening a photograph four thousand pixels across into a
//! window nine hundred points wide and showing its top left corner would be a picture viewer that has to
//! be zoomed out before it shows anything. So the picture is scaled to fit until the first time it is
//! zoomed, and from then on it holds the scale it was given.

use std::path::Path;

/// How much one step of the keyboard, or one notch of the wheel, changes the scale.
///
/// A quarter larger each time, which is what a picture viewer usually does and is a step a person can
/// see without it jumping past what they wanted.
const ZOOM_STEP: f32 = 1.25;

/// The smallest and largest a picture can be scaled to, whatever asked for it.
pub const MIN_ZOOM: f32 = 0.02;
pub const MAX_ZOOM: f32 = 40.0;

/// A picture in a tab.
pub struct Picture {
    /// How big the picture is, in its own pixels.
    pub size: [usize; 2],
    /// The pixels, held until they have been uploaded to the graphics card and then dropped.
    pending: Option<egui::ColorImage>,
    texture: Option<egui::TextureHandle>,
    /// The scale the picture is drawn at, in points to a pixel. `None` means scaled to fit, which is
    /// what a picture starts at.
    zoom: Option<f32>,
    /// How far the picture has been dragged from the middle of the viewing area, in points.
    pub offset: egui::Vec2,
    /// Why the file could not be read, when it could not be.
    pub problem: Option<String>,
    /// What a pinch has asked for that has not been given to it yet. A pinch arrives as a stream of
    /// small multipliers, and applying each one on its own is what makes a gesture feel jumpy.
    pending_zoom: f32,
}

impl Picture {
    /// Read a picture from disk. A file that will not decode becomes a picture with a reason in it,
    /// because the tab is a better place to say so than the explorer row that was clicked.
    pub fn open(path: &Path) -> Self {
        match decode(path) {
            Ok(image) => Self {
                size: image.size,
                pending: Some(image),
                texture: None,
                zoom: None,
                offset: egui::Vec2::ZERO,
                problem: None,
                pending_zoom: 1.0,
            },
            Err(problem) => Self {
                size: [0, 0],
                pending: None,
                texture: None,
                zoom: None,
                offset: egui::Vec2::ZERO,
                problem: Some(problem),
                pending_zoom: 1.0,
            },
        }
    }

    /// The picture as a texture, uploading it the first time it is asked for.
    pub fn texture(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        if let Some(image) = self.pending.take() {
            // Two different answers for the two directions, which is what a picture viewer wants.
            // Zoomed in, nearest neighbour, so a picture magnified far enough to see its pixels shows
            // its pixels rather than a blur of them. Scaled down — which is what a photograph fitted
            // into the editing area is — linear, because nearest neighbour throws away most of the rows
            // and columns and leaves a large picture looking ragged and full of stray speckles.
            let options = egui::TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Linear,
                ..egui::TextureOptions::LINEAR
            };
            self.texture = Some(upload(ctx, format!("unluminous-picture-{name}"), image, options));
        }
        self.texture.clone()
    }

    /// The scale the picture is drawn at in an area this size, whether it was chosen or fitted.
    pub fn scale_in(&self, area: egui::Vec2) -> f32 {
        self.zoom.unwrap_or_else(|| self.fitted_scale(area))
    }

    /// True while the picture is scaled to fit rather than to a scale that was asked for.
    pub fn is_fitted(&self) -> bool {
        self.zoom.is_none()
    }

    /// The scale that makes the picture fit inside `area` without cropping it.
    ///
    /// A picture smaller than the area is left at its own size rather than blown up, because a small
    /// icon stretched to fill the window is not what "fit" means to anybody.
    pub fn fitted_scale(&self, area: egui::Vec2) -> f32 {
        let (width, height) = (self.size[0] as f32, self.size[1] as f32);
        if width <= 0.0 || height <= 0.0 || area.x <= 0.0 || area.y <= 0.0 {
            return 1.0;
        }
        (area.x / width).min(area.y / height).min(1.0).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Scale the picture by `factor`, about the middle of an area this size.
    ///
    /// The first zoom takes the scale it was being fitted at as its starting point, so pressing the
    /// keyboard's plus makes the picture a quarter bigger than it looks rather than jumping to
    /// whatever one to one happens to be.
    pub fn zoom_by(&mut self, factor: f32, area: egui::Vec2) {
        let from = self.scale_in(area);
        let to = (from * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        // Whatever has been dragged is scaled with the picture, so the point in the middle of the
        // view stays in the middle of the view.
        if from > 0.0 {
            self.offset *= to / from;
        }
        self.zoom = Some(to);
    }

    /// One step larger, or one smaller, which is what the keyboard asks for.
    pub fn step_zoom(&mut self, larger: bool, area: egui::Vec2) {
        self.zoom_by(if larger { ZOOM_STEP } else { 1.0 / ZOOM_STEP }, area);
    }

    /// A pinch, or the wheel with the zoom modifier held, which arrives as a stream of multipliers.
    ///
    /// They are gathered rather than applied one at a time for the reason the editor's own zoom gathers
    /// them: a gesture is many small multipliers a frame apart, and a picture that jumps by a quarter on
    /// each of them is unusable. Anything under a per cent is left to gather.
    pub fn zoom_by_gesture(&mut self, gesture: f32, area: egui::Vec2) {
        if (gesture - 1.0).abs() < f32::EPSILON {
            return;
        }
        self.pending_zoom *= gesture;
        if (self.pending_zoom - 1.0).abs() < 0.01 {
            return;
        }
        let factor = self.pending_zoom;
        self.pending_zoom = 1.0;
        self.zoom_by(factor, area);
    }

    /// Back to filling the viewing area, which is what `Reset Font Size` means for a picture.
    pub fn fit(&mut self) {
        self.zoom = None;
        self.offset = egui::Vec2::ZERO;
        self.pending_zoom = 1.0;
    }

    /// What the status bar says about the picture: how big it is and how far it is zoomed.
    pub fn description(&self, area: egui::Vec2) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        format!(
            "{} \u{00D7} {} \u{00B7} {:.0}%",
            self.size[0],
            self.size[1],
            self.scale_in(area) * 100.0
        )
    }
}

/// Put a picture on the graphics card, shrinking it first if the card will not hold it.
///
/// Every graphics device has a largest texture it will take, and egui **panics** when it is handed
/// one bigger — `Texture has size 4000x1000, but the maximum texture side is 2048`. Four thousand
/// pixels across is an ordinary screenshot, so without this, opening one in a tab or writing one
/// into a Markdown document would end the program on any machine whose limit is low.
///
/// What is uploaded is smaller; what the picture *is* does not change. The status bar still says how
/// many pixels the file holds and the zoom still counts from that, because those are facts about the
/// file rather than about this machine's graphics card.
pub fn upload(
    ctx: &egui::Context,
    name: String,
    image: egui::ColorImage,
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    let limit = ctx.input(|input| input.max_texture_side);
    ctx.load_texture(name, shrink_to_fit(image, limit), options)
}

/// A picture no larger than `limit` on either side, by averaging the pixels that fall into each new
/// one.
///
/// Averaging rather than taking every nth pixel: a screenshot of text reduced by dropping rows and
/// columns comes back as a mess of speckles, and the whole point of showing a picture in a preview is
/// that it can be recognised.
pub fn shrink_to_fit(image: egui::ColorImage, limit: usize) -> egui::ColorImage {
    let [width, height] = image.size;
    let longest = width.max(height);
    if longest <= limit || limit == 0 || width == 0 || height == 0 {
        return image;
    }
    let scale = limit as f32 / longest as f32;
    let across = ((width as f32 * scale).floor() as usize).clamp(1, limit);
    let down = ((height as f32 * scale).floor() as usize).clamp(1, limit);
    let mut pixels = Vec::with_capacity(across * down);
    for row in 0..down {
        let top = row * height / down;
        let bottom = (((row + 1) * height) / down).max(top + 1).min(height);
        for column in 0..across {
            let left = column * width / across;
            let right = (((column + 1) * width) / across).max(left + 1).min(width);
            let (mut r, mut g, mut b, mut a, mut count) = (0_u32, 0_u32, 0_u32, 0_u32, 0_u32);
            for y in top..bottom {
                for x in left..right {
                    let pixel = image.pixels[y * width + x];
                    r += pixel.r() as u32;
                    g += pixel.g() as u32;
                    b += pixel.b() as u32;
                    a += pixel.a() as u32;
                    count += 1;
                }
            }
            // The pixels are stored premultiplied, so averaging them is averaging the colour and the
            // transparency together, which is what a box filter on premultiplied pixels means.
            pixels.push(egui::Color32::from_rgba_premultiplied(
                (r / count) as u8,
                (g / count) as u8,
                (b / count) as u8,
                (a / count) as u8,
            ));
        }
    }
    egui::ColorImage {
        size: [across, down],
        pixels,
        source_size: egui::vec2(across as f32, down as f32),
    }
}

/// The picture on the clipboard, as the media type and bytes a plugin can send.
///
/// **PNG, whatever was copied**, because a clipboard holds raw pixels rather than a file: what a
/// screenshot tool put there has no format at all until something writes one, and PNG is the format
/// both APIs take and the one that does not lose anything.
///
/// **`null` rather than a refusal when there is no picture there at all**, and that changed with
/// `task-1771`. It used to answer "there is no picture on the clipboard", on the understanding that this
/// was only ever asked after a paste that carried nothing — but the only report of the paste chord that
/// reaches Unluminous is the key going back up (see `agent_chat::pasting`), which arrives after an ordinary
/// **text** paste too. Refusing there would put "there is no picture on the clipboard" under the composer
/// every time somebody pasted a sentence into it. Nothing to attach is not a fault; a picture that is
/// there and cannot be read still is, and still says so.
pub fn from_the_clipboard() -> Result<serde_json::Value, String> {
    let Some(found) = clipboard_picture()? else {
        return Ok(serde_json::Value::Null);
    };
    // As PNG whatever it arrived as, because the Word tab and a chat message both take PNG.
    let png = match found.extension.as_str() {
        "png" => found.bytes,
        _ => {
            let decoded = image::load_from_memory(&found.bytes).map_err(|problem| {
                format!("the picture on the clipboard could not be read: {problem}")
            })?;
            let mut bytes = Vec::new();
            decoded
                .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
                .map_err(|problem| format!("the picture could not be encoded: {problem}"))?;
            bytes
        }
    };
    let name = match found.name.rsplit_once('.') {
        Some((stem, _)) => format!("{stem}.png"),
        None => format!("{}.png", found.name),
    };
    Ok(serde_json::json!({
        "media": "image/png",
        "name": name,
        "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png),
    }))
}

/// A picture found on the clipboard: its encoded bytes, the extension they are in, and a file name for it.
pub struct ClipboardPicture {
    pub bytes: Vec<u8>,
    pub extension: String,
    pub name: String,
}

/// Whether text on the clipboard says nothing a text paste would want: a single line that is a picture file's
/// name or an address. Finder puts a copied file's name on the clipboard as text beside its address, and a
/// browser's Copy Image can put the picture's address there, so the picture is what was meant (`task-3135`).
/// @param text - the clipboard's text
pub fn text_only_names_a_picture(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return true;
    }
    if text.contains('\n') {
        return false;
    }
    let lower = text.to_lowercase();
    let pictured = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".tif", ".tiff", ".heic", ".bmp"]
        .iter()
        .any(|kind| lower.ends_with(kind));
    pictured
        || ((lower.starts_with("http://") || lower.starts_with("https://")) && !text.contains(' '))
}

/// The picture on the clipboard, or `None` when there is none (`task-3135`).
///
/// **A picture file on the clipboard comes first**, as the file's own bytes. Copying a picture in Finder puts
/// the file's address on the clipboard together with the file's icon as image data, so reading the image data
/// pasted a small icon of the file. Then the image data itself, as PNG, which is what a screenshot or a
/// browser's Copy Image puts there.
///
/// **`None` for "there is none", a refusal for "there is one and it will not read".** `arboard` tells the two
/// apart, so a picture the platform could not convert is a refusal rather than a silent nothing. Found by the
/// `task-1771` review.
pub fn clipboard_picture() -> Result<Option<ClipboardPicture>, String> {
    for path in crate::services::system_files::clipboard_files() {
        let extension = path
            .extension()
            .and_then(|kind| kind.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
            continue;
        }
        let bytes = std::fs::read(&path)
            .map_err(|problem| format!("{} could not be read: {problem}", path.display()))?;
        let name =
            path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(Some(ClipboardPicture { bytes, extension, name }));
    }
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|problem| format!("the clipboard could not be opened: {problem}"))?;
    let held = match clipboard.get_image() {
        Ok(held) => held,
        Err(arboard::Error::ContentNotAvailable) => return Ok(None),
        Err(problem) => {
            return Err(format!("the picture on the clipboard could not be read: {problem}"))
        }
    };
    let width = held.width as u32;
    let height = held.height as u32;
    let buffer = image::RgbaImage::from_raw(width, height, held.bytes.into_owned())
        .ok_or_else(|| "the picture on the clipboard could not be read.".to_owned())?;
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|problem| format!("the picture could not be encoded: {problem}"))?;
    Ok(Some(ClipboardPicture {
        bytes,
        extension: "png".to_owned(),
        name: format!("pasted-{width}x{height}.png"),
    }))
}

/// The text to type at the caret for a picture: the link as a paragraph of its own, with a blank line before
/// and after it where there is text, because the preview draws a picture only when its mark is a paragraph on
/// its own. A link on the line straight after some words is read as more of that paragraph, which is
/// Markdown's lazy continuation, and is drawn as its alt text.
///
/// @param link - the Markdown link to the picture
/// @param before - the text before the caret, of which the end is read
/// @param after - the text after the caret, of which the start is read
pub fn on_a_line_of_its_own(link: &str, before: &str, after: &str) -> String {
    let lead = match () {
        _ if before.is_empty() || before.ends_with("\n\n") => "",
        _ if before.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    let tail = match () {
        _ if after.is_empty() => "\n",
        _ if after.starts_with("\n\n") => "",
        _ if after.starts_with('\n') => "\n",
        _ => "\n\n",
    };
    format!("{lead}{link}{tail}")
}

#[cfg(test)]
mod clipboard_text_tests {
    use super::text_only_names_a_picture;

    /// `task-3135`: Finder's file name and a picture's address are not text a paste wants; a sentence is.
    #[test]
    fn a_file_name_or_an_address_beside_a_picture_is_not_text() {
        assert!(text_only_names_a_picture(""));
        assert!(text_only_names_a_picture("Screenshot 2026-12-01 at 10.12.03.png"));
        assert!(text_only_names_a_picture("https://example.com/a/picture"));
        assert!(!text_only_names_a_picture("fix the button"));
        assert!(!text_only_names_a_picture("first line\nsecond.png"));
    }
}

/// Read a picture file into pixels egui can upload.
///
/// Public inside the crate because the Markdown preview decodes pictures too, and one decoder is
/// what stops a picture in a tab and the same picture in a preview coming out differently.
pub fn decode(path: &Path) -> Result<egui::ColorImage, String> {
    let bytes = std::fs::read(path).map_err(|problem| format!("{problem}"))?;
    decode_bytes(&bytes)
}

/// How big a picture is, without decoding a pixel of it.
///
/// **Because the row has to be measured before it is drawn.** A message's height is worked out in
/// `message::pieces`, which has no `egui::Ui` and so cannot upload a texture; reserving the tallest a
/// picture may be drawn instead left a landscape photograph sitting in a column of empty pane. Every
/// format `image` reads carries its size in a header, so this is a few dozen bytes rather than a
/// decode, and it is cached beside the texture for the same reason the texture is.
pub fn dimensions_of(bytes: &[u8]) -> Option<(f32, f32)> {
    let read = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (width, height) = read.into_dimensions().ok()?;
    Some((width as f32, height as f32))
}

/// The same, from bytes already in memory.
///
/// The Agent-Chat pane holds a picture as its own bytes rather than as a path — a conversation
/// reopened after the file has moved still shows what was really sent — so it has nothing to hand a
/// path-taking decoder. One decoder rather than two, for the reason [`decode`] already gives.
pub fn decode_bytes(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let decoded = image::load_from_memory(bytes).map_err(|problem| format!("{problem}"))?;
    let decoded = decoded.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let pixels = decoded
        .pixels()
        // Premultiplied, because that is what egui's painter expects and a picture with transparency
        // drawn unmultiplied has a pale halo round every edge.
        .map(|pixel| egui::Color32::from_rgba_unmultiplied(pixel[0], pixel[1], pixel[2], pixel[3]))
        .collect();
    Ok(egui::ColorImage { size, pixels, source_size: egui::vec2(size[0] as f32, size[1] as f32) })
}

/// The longest side, in pixels, a vector picture is drawn at: sharp at the zooms a page is read at, and
/// small enough that a page of them does not hold hundreds of megabytes of texture.
const VECTOR_SIDE: f32 = 1600.0;

/// Whether these bytes are a picture `decode_vector` reads rather than a bitmap: an SVG, an EMF (whose
/// header says ` EMF` at byte 40) or a WMF (a placeable one starts `D7 CD C6 9A`, a plain one has a
/// header of type 1 or 2 with a size of 9 words).
pub fn is_vector(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    text.trim_start_matches('\u{feff}').trim_start().starts_with('<') && text.contains("<svg")
        || bytes.get(40..44) == Some(b" EMF")
        || bytes.starts_with(&[0xd7, 0xcd, 0xc6, 0x9a])
        || matches!(bytes.get(0..4), Some([1 | 2, 0, 9, 0]))
}

/// Draw an SVG, EMF or WMF picture into pixels (task-2359, TDD 5.3): an EMF or a WMF is turned into SVG
/// by `emf-core` first, and the SVG is drawn by `resvg` with its longest side [`VECTOR_SIDE`] pixels.
pub fn decode_vector(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let svg = if bytes.get(40..44) == Some(b" EMF")
        || !String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).contains("<svg")
    {
        emf_core::converter::convert_to_svg(bytes).map_err(|problem| format!("{problem}"))?
    } else {
        bytes.to_vec()
    };
    let options = resvg::usvg::Options { fontdb: system_fonts(), ..Default::default() };
    let tree =
        resvg::usvg::Tree::from_data(&svg, &options).map_err(|problem| format!("{problem}"))?;
    let size = tree.size();
    let scale = VECTOR_SIDE / size.width().max(size.height()).max(1.0);
    let (w, h) = (
        (size.width() * scale).ceil().max(1.0) as u32,
        (size.height() * scale).ceil().max(1.0) as u32,
    );
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("the picture has no size")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels = pixmap
        .data()
        .chunks_exact(4)
        .map(|p| egui::Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]))
        .collect();
    Ok(egui::ColorImage {
        size: [w as usize, h as usize],
        pixels,
        source_size: egui::vec2(w as f32, h as f32),
    })
}

/// A bitmap, or a vector picture drawn by [`decode_vector`].
pub fn decode_any(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    if is_vector(bytes) {
        return decode_vector(bytes);
    }
    decode_bytes(bytes)
}

/// The machine's fonts, read once, for the words in a vector picture.
pub fn system_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = resvg::usvg::fontdb::Database::new();
            fonts.load_system_fonts();
            std::sync::Arc::new(fonts)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_svg_is_drawn_and_a_png_is_not_taken_for_one() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#ff0000"/></svg>"##;
        assert!(is_vector(svg));
        let image = decode_any(svg).expect("an SVG is drawn");
        assert_eq!(image.size, [1600, 800]);
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(255, 0, 0));
        assert!(!is_vector(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10]));
    }

    #[test]
    fn an_emf_is_drawn_through_svg() {
        // EMR_HEADER (bounds 0,0 to 99,49, frame in hundredths of a millimetre), one red brush
        // rectangle and EMR_EOF: the smallest EMF that draws something.
        let mut emf: Vec<u8> = Vec::new();
        let u32le = |v: u32, out: &mut Vec<u8>| out.extend_from_slice(&v.to_le_bytes());
        let i32le = |v: i32, out: &mut Vec<u8>| out.extend_from_slice(&v.to_le_bytes());
        // Header: type 1, size 108.
        u32le(1, &mut emf);
        u32le(108, &mut emf);
        for v in [0, 0, 99, 49] {
            i32le(v, &mut emf);
        }
        for v in [0, 0, 2646, 1323] {
            i32le(v, &mut emf);
        }
        u32le(0x464D_4520, &mut emf);
        u32le(0x0001_0000, &mut emf);
        let total_at = emf.len();
        u32le(0, &mut emf);
        u32le(5, &mut emf);
        emf.extend_from_slice(&3u16.to_le_bytes());
        emf.extend_from_slice(&0u16.to_le_bytes());
        u32le(0, &mut emf);
        u32le(0, &mut emf);
        u32le(0, &mut emf);
        for v in [1920, 1080, 508, 286] {
            i32le(v, &mut emf);
        }
        u32le(0, &mut emf);
        u32le(0, &mut emf);
        u32le(0, &mut emf);
        for v in [508_000, 285_750] {
            u32le(v, &mut emf);
        }
        assert_eq!(emf.len(), 108);
        // EMR_CREATEBRUSHINDIRECT index 1, solid red.
        u32le(39, &mut emf);
        u32le(24, &mut emf);
        u32le(1, &mut emf);
        u32le(0, &mut emf);
        u32le(0x0000_00ff, &mut emf);
        u32le(0, &mut emf);
        // EMR_SELECTOBJECT 1.
        u32le(37, &mut emf);
        u32le(12, &mut emf);
        u32le(1, &mut emf);
        // EMR_RECTANGLE.
        u32le(43, &mut emf);
        u32le(24, &mut emf);
        for v in [0, 0, 99, 49] {
            i32le(v, &mut emf);
        }
        // EMR_EOF.
        u32le(14, &mut emf);
        u32le(20, &mut emf);
        u32le(0, &mut emf);
        u32le(16, &mut emf);
        u32le(20, &mut emf);
        let total = emf.len() as u32;
        emf[total_at..total_at + 4].copy_from_slice(&total.to_le_bytes());
        assert!(is_vector(&emf));
        let image = decode_any(&emf).expect("an EMF is drawn");
        assert!(
            image.pixels.iter().any(|p| p.r() > 200 && p.g() < 60),
            "the red rectangle is in the picture"
        );
    }

    /// A four by two PNG, written out so the decoder has something real to read.
    fn sample(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join("unluminous-picture-tests");
        std::fs::create_dir_all(&folder).expect("make the folder");
        let path = folder.join(name);
        let mut pixels = Vec::new();
        for _ in 0..(4 * 2) {
            pixels.extend_from_slice(&[0x48, 0x9F, 0xF8, 0xFF]);
        }
        let buffer = image::RgbaImage::from_raw(4, 2, pixels).expect("build the picture");
        buffer.save(&path).expect("write the picture");
        path
    }

    #[test]
    fn a_picture_is_read_at_its_own_size() {
        let picture = Picture::open(&sample("four-by-two.png"));
        assert!(picture.problem.is_none(), "{:?}", picture.problem);
        assert_eq!(picture.size, [4, 2]);
    }

    #[test]
    fn a_file_that_is_not_a_picture_gives_a_reason_rather_than_nothing() {
        let folder = std::env::temp_dir().join("unluminous-picture-tests");
        std::fs::create_dir_all(&folder).expect("make the folder");
        let path = folder.join("not-a-picture.png");
        std::fs::write(&path, b"this is not a png").expect("write it");
        let picture = Picture::open(&path);
        assert!(picture.problem.is_some(), "a file that will not decode says why");
    }

    #[test]
    fn a_picture_starts_fitted_and_is_never_blown_up_to_fill_the_window() {
        let picture = Picture::open(&sample("small.png"));
        assert!(picture.is_fitted());
        // Four pixels across in a nine hundred point window stays four points across.
        assert_eq!(picture.scale_in(egui::vec2(900.0, 600.0)), 1.0);
    }

    #[test]
    fn a_picture_larger_than_the_graphics_card_will_hold_is_shrunk_before_it_is_uploaded() {
        let wide = egui::ColorImage {
            size: [4000, 1000],
            pixels: vec![egui::Color32::from_rgb(10, 20, 30); 4000 * 1000],
            source_size: egui::vec2(4000.0, 1000.0),
        };
        let smaller = shrink_to_fit(wide, 2048);
        assert_eq!(smaller.size, [2048, 512], "no side past the limit, and the shape is kept");
        assert_eq!(smaller.pixels.len(), 2048 * 512);
        assert_eq!(smaller.pixels[0], egui::Color32::from_rgb(10, 20, 30), "and the color with it");
    }

    #[test]
    fn a_picture_the_card_will_hold_is_uploaded_as_it_is() {
        let small = egui::ColorImage {
            size: [8, 4],
            pixels: vec![egui::Color32::WHITE; 32],
            source_size: egui::vec2(8.0, 4.0),
        };
        assert_eq!(shrink_to_fit(small, 2048).size, [8, 4]);
    }

    #[test]
    fn a_picture_larger_than_the_area_is_scaled_down_to_fit_it() {
        let mut picture = Picture::open(&sample("wide.png"));
        picture.size = [4000, 2000];
        // The narrower of the two ratios wins, so nothing is cropped.
        assert_eq!(picture.fitted_scale(egui::vec2(1000.0, 1000.0)), 0.25);
    }

    #[test]
    fn zooming_starts_from_the_scale_it_was_being_fitted_at() {
        let mut picture = Picture::open(&sample("step.png"));
        picture.size = [4000, 2000];
        let area = egui::vec2(1000.0, 1000.0);
        assert_eq!(picture.scale_in(area), 0.25);
        picture.step_zoom(true, area);
        assert!(!picture.is_fitted());
        assert!((picture.scale_in(area) - 0.25 * ZOOM_STEP).abs() < 0.001);
        picture.step_zoom(false, area);
        assert!((picture.scale_in(area) - 0.25).abs() < 0.001);
        picture.fit();
        assert!(picture.is_fitted(), "resetting puts it back to filling the area");
    }

    #[test]
    fn a_pinch_is_gathered_rather_than_applied_a_frame_at_a_time() {
        let mut picture = Picture::open(&sample("pinch.png"));
        let area = egui::vec2(1000.0, 1000.0);
        // A hundredth of a per cent at a time is a real gesture, and none of them alone should move it.
        for _ in 0..5 {
            picture.zoom_by_gesture(1.0005, area);
        }
        assert!(picture.is_fitted(), "nothing has asked for a whole step yet");
        picture.zoom_by_gesture(1.2, area);
        assert!(!picture.is_fitted(), "a gesture past the threshold moves it");
    }

    #[test]
    fn the_scale_cannot_be_driven_past_its_limits() {
        let mut picture = Picture::open(&sample("limits.png"));
        let area = egui::vec2(1000.0, 1000.0);
        for _ in 0..200 {
            picture.step_zoom(true, area);
        }
        assert_eq!(picture.scale_in(area), MAX_ZOOM);
        for _ in 0..400 {
            picture.step_zoom(false, area);
        }
        assert_eq!(picture.scale_in(area), MIN_ZOOM);
    }

    #[test]
    fn the_status_bar_is_told_how_big_it_is_and_how_far_it_is_zoomed() {
        let mut picture = Picture::open(&sample("described.png"));
        let area = egui::vec2(1000.0, 1000.0);
        assert_eq!(picture.description(area), "4 \u{00D7} 2 \u{00B7} 100%");
        picture.step_zoom(true, area);
        assert_eq!(picture.description(area), "4 \u{00D7} 2 \u{00B7} 125%");
    }
}
