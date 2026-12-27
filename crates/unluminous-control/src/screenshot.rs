//! `window screenshot`: a picture of the real window, for whoever asked from outside it.
//!
//! egui hands a picture to the frame after it was asked for, so the command is held over a few frames. [`Shot`] is
//! that wait. A window makes one when the command arrives, asks [`Shot::ready`] on every frame, and answers when
//! there is a reply.
//!
//! **A picture can be answered without a file.** Unluminous writes one where it was told to. A window whose contents
//! must not reach the disk in the clear leaves the file out, and the reply holds the PNG itself, which the MCP server
//! gives an agent as a picture.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Rect, ViewportCommand};
use serde_json::json;

use crate::mcp::{base64, server::PICTURE};
use crate::protocol::{code, Reply, Request};

/// How long a screenshot waits. It is a handful of frames away, so this is only ever the answer when
/// the window has stopped drawing altogether.
pub const WAIT: Duration = Duration::from_millis(5_000);

/// How long a screenshot lets the window settle before asking for the picture.
///
/// A quarter of a second, which is three times egui's own animation time of a twelfth. It is a
/// **duration rather than a number of frames**, because how many frames a quarter of a second is
/// depends on the machine: six frames was tried first and left a modal at 97 per cent of its fade.
/// Without it a picture taken on the frame a command lands catches a modal half faded in.
pub const SETTLE: Duration = Duration::from_millis(250);

/// A picture that has been asked for and not yet taken.
#[derive(Debug, Clone)]
pub struct Shot {
    /// Where to write it, or `None` to answer with the picture itself.
    path: Option<PathBuf>,
    until: Instant,
    settled: Instant,
    asked: bool,
    /// The part of the window wanted, in points, or `None` for all of it.
    crop: Option<Rect>,
}

impl Shot {
    /// A picture of the whole window.
    /// @param path - where to write it, or `None` to answer with the picture itself
    /// @param wait - how long to wait for one before giving up
    pub fn new(path: Option<PathBuf>, wait: Duration) -> Self {
        let now = Instant::now();
        Self { path, until: now + wait, settled: now + SETTLE, asked: false, crop: None }
    }

    /// The same, of one part of the window.
    /// @param area - the part, in points
    pub fn of(mut self, area: Rect) -> Self {
        self.crop = Some(area);
        self
    }

    /// When to stop waiting and answer with [`Shot::timed_out`].
    pub fn until(&self) -> Instant {
        self.until
    }

    /// The reply, once the window has settled and been photographed. Called once a frame until it answers.
    /// @param request - the command that asked, which the reply names
    /// @param ctx - the window
    /// @param picture - the picture in this frame's input, from [`picture_in`]
    pub fn ready(
        &mut self,
        request: &Request,
        ctx: &egui::Context,
        picture: Option<&egui::ColorImage>,
    ) -> Option<Reply> {
        if !self.asked {
            ctx.request_repaint();
            if Instant::now() >= self.settled {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
                self.asked = true;
            }
            return None;
        }
        let picture = picture?;
        let cut = self.crop.map(|area| cut_out(picture, area, ctx.pixels_per_point()));
        Some(self.answer(request, cut.as_ref().unwrap_or(picture)))
    }

    /// Write the picture, or put it in the reply.
    fn answer(&self, request: &Request, picture: &egui::ColorImage) -> Reply {
        let [width, height] = picture.size;
        let Some(path) = &self.path else {
            return match png(picture) {
                Ok(bytes) => Reply::done(
                    &request.command,
                    "A picture of the window",
                    json!({ PICTURE: base64::encode(&bytes), "width": width, "height": height }),
                ),
                Err(problem) => Reply::failed(
                    &request.command,
                    code::FAILED,
                    format!("Could not make the picture: {problem}"),
                ),
            };
        };
        match write_png(picture, path) {
            Ok(()) => Reply::done(
                &request.command,
                format!("Wrote {}", path.display()),
                json!({ "path": path.to_string_lossy(), "width": width, "height": height }),
            ),
            Err(problem) => Reply::failed(
                &request.command,
                code::FAILED,
                format!("Could not write {}: {problem}", path.display()),
            ),
        }
    }

    /// What to say when no picture came.
    pub fn timed_out(&self) -> String {
        let nothing = match &self.path {
            Some(path) => format!("nothing was written to {}", path.display()),
            None => "there is no picture".to_owned(),
        };
        format!("The window did not paint a frame to capture, so {nothing}.")
    }
}

/// The picture in this frame's input, if one arrived.
/// @param ctx - the window
/// @param somebody_elses - whether a picture was asked for by another part of the window, such as a modal's backdrop
pub fn picture_in(
    ctx: &egui::Context,
    somebody_elses: impl Fn(&egui::UserData) -> bool,
) -> Option<egui::ColorImage> {
    ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Screenshot { image, user_data, .. } if !somebody_elses(user_data) => {
                Some((**image).clone())
            }
            _ => None,
        })
    })
}

/// The part of a picture inside `area`, which is in **points** while a picture is in pixels.
///
/// One function rather than the arithmetic at the call site, because the two units are exactly the
/// thing that is easy to get wrong: a display at two pixels a point makes a 400 point node an 800
/// pixel picture, and a crop that forgot would cut out its top left quarter.
pub fn cut_out(image: &egui::ColorImage, area: Rect, pixels_per_point: f32) -> egui::ColorImage {
    let scale = pixels_per_point.max(0.01);
    let left = (area.left() * scale).round().max(0.0) as usize;
    let top = (area.top() * scale).round().max(0.0) as usize;
    let right = ((area.right() * scale).round().max(0.0) as usize).min(image.size[0]);
    let bottom = ((area.bottom() * scale).round().max(0.0) as usize).min(image.size[1]);
    if right <= left || bottom <= top {
        return image.clone();
    }
    let width = right - left;
    let height = bottom - top;
    let mut pixels = Vec::with_capacity(width * height);
    for row in top..bottom {
        let from = row * image.size[0] + left;
        pixels.extend_from_slice(&image.pixels[from..from + width]);
    }
    egui::ColorImage {
        size: [width, height],
        pixels,
        source_size: egui::Vec2::new(width as f32, height as f32),
    }
}

/// A captured frame as the image crate holds one.
///
/// egui holds color premultiplied by alpha and a PNG holds it straight. Writing the premultiplied bytes as though
/// they were straight ones darkens everything a transparent window lets the desktop through.
fn straight(image: &egui::ColorImage) -> std::io::Result<image::RgbaImage> {
    let mut bytes = Vec::with_capacity(image.pixels.len() * 4);
    for pixel in &image.pixels {
        bytes.extend_from_slice(&pixel.to_srgba_unmultiplied());
    }
    image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, bytes)
        .ok_or_else(|| std::io::Error::other("the captured frame was the wrong size"))
}

/// A captured frame as the bytes of a PNG.
fn png(picture: &egui::ColorImage) -> std::io::Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    straight(picture)?
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|problem| std::io::Error::other(problem.to_string()))?;
    Ok(out.into_inner())
}

/// Write a captured frame to a file, making the folder it goes in.
/// @param picture - the frame
/// @param path - the file, whose extension says what kind of picture it is
pub fn write_png(picture: &egui::ColorImage, path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    straight(picture)?.save(path).map_err(|problem| std::io::Error::other(problem.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    fn a_picture() -> egui::ColorImage {
        let pixels = (0..16).map(|at| egui::Color32::from_gray(at * 10)).collect();
        egui::ColorImage { size: [4, 4], pixels, source_size: egui::vec2(4.0, 4.0) }
    }

    /// A picture with no file is in the reply, whole, and nothing is written anywhere.
    #[test]
    fn a_shot_with_no_file_answers_with_the_picture_itself() {
        let request = Request::new("", "window.screenshot", Map::new());
        let reply = Shot::new(None, WAIT).answer(&request, &a_picture());
        assert!(reply.ok, "{}", reply.message);
        assert!(reply.result.get("path").is_none());
        let encoded = reply.result[PICTURE].as_str().expect("the picture");
        assert!(encoded.starts_with("iVBORw0KGgo"), "a PNG in base64: {encoded}");
        assert_eq!(reply.result["width"], 4);
    }

    #[test]
    fn a_crop_is_measured_in_points_and_cut_in_pixels() {
        let half = Rect::from_min_max(egui::pos2(0.5, 0.5), egui::pos2(1.5, 1.0));
        let cut = cut_out(&a_picture(), half, 2.0);
        assert_eq!(cut.size, [2, 1]);
        assert_eq!(cut.pixels[0], egui::Color32::from_gray(50));
        assert_eq!(cut_out(&a_picture(), Rect::NOTHING, 2.0).size, [4, 4], "no area is all of it");
    }
}
