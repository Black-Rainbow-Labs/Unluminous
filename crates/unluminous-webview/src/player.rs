//! A page that plays one piece of media: play and pause, seek, volume, loop, and one frame back or forward.
//!
//! The page is a string made here and served from the host's own scheme, so nothing in it comes from a network. Its
//! `Content-Security-Policy` lets it load media from that scheme and run its own script, and nothing else.

use crate::browser::ResourceReply;

/// How the page starts.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerOptions {
    /// Seconds from the start.
    pub position: f64,
    /// From 0 to 1.
    pub volume: f64,
    pub looping: bool,
    /// Whether it plays as soon as it can.
    pub autoplay: bool,
    /// How many frames a second the media has, which is what one frame step is worked out from. A media element does
    /// not say, so the host does.
    pub frames_per_second: f64,
}

impl Default for PlayerOptions {
    fn default() -> Self {
        Self {
            position: 0.0,
            volume: 1.0,
            looping: false,
            autoplay: false,
            frames_per_second: 25.0,
        }
    }
}

/// Where a player is, read out of its page's title. See [`read_title`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerState {
    pub position: f64,
    pub length: f64,
    pub playing: bool,
    pub volume: f64,
    pub looping: bool,
    /// The engine refused the media: it could not be read or decoded.
    pub failed: bool,
}

/// One thing to ask a player to do. [`PlayerCommand::script`] is what is evaluated in its page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerCommand {
    Play,
    Pause,
    /// To this many seconds from the start.
    Seek(f64),
    /// From 0 to 1.
    Volume(f64),
    Loop(bool),
    /// This many frames forward, or back when negative. Pauses first.
    Step(i32),
}

impl PlayerCommand {
    /// The script that does it, for [`crate::browser::BrowserHost::evaluate`].
    pub fn script(&self) -> String {
        match self {
            Self::Play => "player.play()".to_owned(),
            Self::Pause => "player.pause()".to_owned(),
            Self::Seek(to) => format!("player.seek({})", finite(*to, 0.0).max(0.0)),
            Self::Volume(to) => format!("player.volume({})", finite(*to, 1.0).clamp(0.0, 1.0)),
            Self::Loop(on) => format!("player.loop({on})"),
            Self::Step(frames) => format!("player.step({frames})"),
        }
    }
}

/// A number JavaScript can read, in place of `NaN` or an infinity.
fn finite(value: f64, otherwise: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        otherwise
    }
}

/// The page as an answer to a request, with the policy that keeps it to its own scheme.
/// @param scheme - the scheme the page and the media are under
/// @param media_url - the address of the media
/// @param options - how the page starts
pub fn reply(scheme: &str, media_url: &str, options: &PlayerOptions) -> ResourceReply {
    // WebView2 has no scheme of an application's own and serves it as `http://<scheme>.<host>`.
    let policy = format!(
        "default-src 'none'; media-src 'self' {scheme}: http://{scheme}.media; \
         script-src 'unsafe-inline'; style-src 'unsafe-inline'"
    );
    ResourceReply {
        status: 200,
        mime: "text/html; charset=utf-8".to_owned(),
        bytes: page(media_url, options).into_bytes(),
        headers: vec![
            ("Content-Security-Policy", policy),
            ("Referrer-Policy", "no-referrer".to_owned()),
        ],
    }
}

/// The page itself.
/// @param media_url - what it plays
/// @param options - how it starts
pub fn page(media_url: &str, options: &PlayerOptions) -> String {
    let rate = finite(options.frames_per_second, 25.0);
    include_str!("player.html")
        .replace("__MEDIA__", &escaped(&relative(media_url)))
        .replace("__POSITION__", &finite(options.position, 0.0).max(0.0).to_string())
        .replace("__VOLUME__", &finite(options.volume, 1.0).clamp(0.0, 1.0).to_string())
        .replace("__LOOP__", &options.looping.to_string())
        .replace("__AUTOPLAY__", &options.autoplay.to_string())
        .replace("__RATE__", &if rate > 0.0 { rate } else { 25.0 }.to_string())
}

/// `<scheme>://media/<id>` as `/<id>`, which the engine reads against the page's own origin in whichever form it gives
/// that origin. Any other address is left as it is.
fn relative(media_url: &str) -> String {
    match media_url.split_once("://media/") {
        Some((_, id)) => format!("/{id}"),
        None => media_url.to_owned(),
    }
}

/// Text safe inside a double quoted attribute.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

/// Read what a player's title says: `player <position> <length> <playing> <volume> <looping> <failed>`.
///
/// The page has no way to call the application, so it says where it is in its title, which the engine reports as
/// [`crate::browser::BrowserEvent::TitleChanged`]. `None` for any other page's title.
pub fn read_title(title: &str) -> Option<PlayerState> {
    let words: Vec<&str> = title.strip_prefix("player ")?.split(' ').collect();
    let [position, length, playing, volume, looping, failed] = words[..] else { return None };
    Some(PlayerState {
        position: position.parse().ok()?,
        length: length.parse().ok()?,
        playing: playing == "1",
        volume: volume.parse().ok()?,
        looping: looping == "1",
        failed: failed == "1",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_a_control_for_each_thing_it_can_do_and_loads_nothing_from_a_network() {
        let page = page("clip://media/one", &PlayerOptions { volume: 0.5, ..Default::default() });
        for control in ["Play", "Seek", "Volume", "Loop", "Previous frame", "Next frame"] {
            assert!(page.contains(&format!("aria-label=\"{control}\"")), "{control}");
        }
        assert!(page.contains("src=\"/one\""));
        assert!(!page.contains("__"), "a value was left unfilled");
        assert!(!page.contains("http"), "the page names no address on a network");
        let reply = reply("clip", "clip://media/one", &PlayerOptions::default());
        assert!(reply.headers.iter().any(|(name, value)| *name == "Content-Security-Policy"
            && value.starts_with("default-src 'none'")));
    }

    #[test]
    fn an_address_cannot_close_the_attribute_it_is_written_in() {
        let page = page("x\"><script>alert(1)</script>", &PlayerOptions::default());
        assert!(!page.contains("<script>alert"));
    }

    #[test]
    fn a_title_is_read_back_and_another_pages_is_not() {
        let state = read_title("player 1.250 4.000 1 0.50 0 0").expect("a player's title");
        assert_eq!((state.position, state.length, state.playing), (1.25, 4.0, true));
        assert_eq!((state.volume, state.looping, state.failed), (0.5, false, false));
        assert!(read_title("realm 1.0 1 4.0").is_none());
        assert!(read_title("player one").is_none());
    }

    #[test]
    fn a_command_never_writes_a_number_a_page_cannot_read() {
        assert_eq!(PlayerCommand::Seek(f64::NAN).script(), "player.seek(0)");
        assert_eq!(PlayerCommand::Volume(4.0).script(), "player.volume(1)");
        assert_eq!(PlayerCommand::Step(-1).script(), "player.step(-1)");
    }
}
