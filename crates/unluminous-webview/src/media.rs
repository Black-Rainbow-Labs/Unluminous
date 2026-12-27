//! Media served to a page from memory, or from anything else that can be read and sought.
//!
//! A host registers a source, and a page plays it from `<scheme>://media/<id>`. The bytes are read on each request
//! and handed to the engine with `Cache-Control: no-store`, so nothing here writes them to a disk.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::sync::{Arc, Mutex};

use crate::browser::{ranged_reply, ResourceReply};
use crate::player::{self, PlayerOptions};

/// What answers the requests a page makes to one of the application's own schemes.
///
/// Called on the thread the engine reports requests on, which is the window's, so an answer should be quick.
pub trait Protocol: Send + Sync {
    /// Answer one request.
    /// @param method - `GET`, `HEAD` or another
    /// @param uri - the address, in the scheme's own form on every platform
    /// @param range - the `Range` header, when there was one
    fn answer(&self, method: &str, uri: &str, range: Option<&str>) -> ResourceReply;
}

/// Bytes that can be read from any place in them.
pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// How a source is opened for one request.
type Opener = dyn Fn() -> std::io::Result<Box<dyn ReadSeek>> + Send + Sync;

/// One piece of media: how long it is, what it is, and how to open it.
#[derive(Clone)]
pub struct MediaSource {
    length: u64,
    mime: String,
    open: Arc<Opener>,
}

impl MediaSource {
    /// Media read through `open`, which is called once for each request. An encrypted file opens its decrypting
    /// reader here, and a read that fails to authenticate is an error, which is answered with no bytes at all.
    /// @param length - how many bytes there are
    /// @param mime - what they are, such as `video/mp4`
    /// @param open - opens a reader over them
    pub fn new(
        length: u64,
        mime: impl Into<String>,
        open: impl Fn() -> std::io::Result<Box<dyn ReadSeek>> + Send + Sync + 'static,
    ) -> Self {
        Self { length, mime: mime.into(), open: Arc::new(open) }
    }

    /// Media held in memory.
    /// @param bytes - the whole of it
    /// @param mime - what it is
    pub fn in_memory(bytes: impl Into<Arc<[u8]>>, mime: impl Into<String>) -> Self {
        let bytes: Arc<[u8]> = bytes.into();
        let length = bytes.len() as u64;
        Self::new(length, mime, move || Ok(Box::new(Cursor::new(bytes.clone()))))
    }
}

/// The media a player's pages may ask for, and the pages themselves.
///
/// `<scheme>://media/<id>` is the bytes and `<scheme>://media/<id>/player` the page that plays them. Anything else is
/// answered 404. A clone shares the same list, so the host keeps one and gives the other to the views.
#[derive(Clone)]
pub struct MediaServer {
    scheme: String,
    playing: Arc<Mutex<HashMap<String, (MediaSource, PlayerOptions)>>>,
}

impl MediaServer {
    /// A server with nothing in it.
    /// @param scheme - the scheme its addresses are under, such as `irr`
    pub fn new(scheme: impl Into<String>) -> Self {
        Self { scheme: scheme.into(), playing: Arc::default() }
    }

    /// The scheme its addresses are under.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Serve `source` as `id`, in place of anything already served under it.
    /// @param id - letters, digits, `-` and `_`, because it is part of an address
    /// @param source - the media
    /// @param options - how the player page starts
    pub fn serve(
        &self,
        id: &str,
        source: MediaSource,
        options: PlayerOptions,
    ) -> Result<(), String> {
        let plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
        if id.is_empty() || !id.chars().all(plain) {
            return Err("A media id is made of letters, digits, - and _.".to_owned());
        }
        self.list().insert(id.to_owned(), (source, options));
        Ok(())
    }

    /// Stop serving `id`. A request for it after this is answered 404.
    pub fn forget(&self, id: &str) {
        self.list().remove(id);
    }

    /// Stop serving everything, which is what a host that locks does.
    pub fn forget_everything(&self) {
        self.list().clear();
    }

    /// The address of the bytes of `id`.
    pub fn media_url(&self, id: &str) -> String {
        format!("{}://media/{id}", self.scheme)
    }

    /// The address of the page that plays `id`.
    pub fn player_url(&self, id: &str) -> String {
        format!("{}://media/{id}/player", self.scheme)
    }

    fn list(&self) -> std::sync::MutexGuard<'_, HashMap<String, (MediaSource, PlayerOptions)>> {
        self.playing.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The id an address names, and whether it is the page rather than the bytes.
    fn read(&self, uri: &str) -> Option<(String, bool)> {
        let rest = uri.strip_prefix(&self.scheme)?.strip_prefix("://media/")?;
        let path = rest.split(['?', '#']).next()?;
        match path.split_once('/') {
            None => Some((path.to_owned(), false)),
            Some((id, "player")) => Some((id.to_owned(), true)),
            Some(_) => None,
        }
    }
}

impl Protocol for MediaServer {
    fn answer(&self, method: &str, uri: &str, range: Option<&str>) -> ResourceReply {
        if !matches!(method, "GET" | "HEAD") {
            return ResourceReply::empty(405);
        }
        let Some((id, page)) = self.read(uri) else { return ResourceReply::empty(404) };
        // Taken out of the list before anything is read, so a slow source holds no lock.
        let Some((source, options)) = self.list().get(&id).cloned() else {
            return ResourceReply::empty(404);
        };
        if page {
            return player::reply(&self.scheme, &self.media_url(&id), &options);
        }
        match (source.open)() {
            Ok(opened) => ranged_reply(opened, source.length, source.mime, method, range),
            Err(_) => ResourceReply::empty(500),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Bytes that differ everywhere, from a fixed seed, so a wrong offset is a wrong answer.
    fn noise(length: usize, seed: &AtomicU64) -> Vec<u8> {
        (0..length).map(|_| next(seed) as u8).collect()
    }

    /// The next number of a xorshift generator.
    fn next(seed: &AtomicU64) -> u64 {
        let mut value = seed.load(Ordering::Relaxed);
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        seed.store(value, Ordering::Relaxed);
        value
    }

    fn header<'a>(reply: &'a ResourceReply, name: &str) -> Option<&'a str> {
        reply.headers.iter().find(|(key, _)| *key == name).map(|(_, value)| value.as_str())
    }

    #[test]
    fn random_ranges_are_the_same_bytes_as_the_source() {
        let seed = AtomicU64::new(0x3836_3836);
        // Longer than one open ended answer, so the cut at the chunk size is covered too.
        let bytes = noise(9 * 1024 * 1024 + 17, &seed);
        let server = MediaServer::new("clip");
        let source = MediaSource::in_memory(bytes.clone(), "video/mp4");
        server.serve("one", source, PlayerOptions::default()).expect("served");
        let total = bytes.len() as u64;
        for round in 0..2000 {
            let start = next(&seed) % total;
            let end = (start + next(&seed) % 70_000).min(total - 1);
            let asked = match round % 4 {
                0 => format!("bytes={start}-"),
                1 => format!("bytes=-{}", 1 + next(&seed) % 70_000),
                _ => format!("bytes={start}-{end}"),
            };
            let reply = server.answer("GET", "clip://media/one", Some(&asked));
            assert_eq!(reply.status, 206, "{asked}");
            let said = header(&reply, "Content-Range").expect("a content range");
            let (span, of) = said.strip_prefix("bytes ").unwrap().split_once('/').unwrap();
            let (from, to) = span.split_once('-').unwrap();
            let (from, to): (usize, usize) = (from.parse().unwrap(), to.parse().unwrap());
            assert_eq!(of, total.to_string());
            assert!(reply.bytes == bytes[from..=to], "{asked} answered other bytes");
            match round % 4 {
                0 => assert_eq!(from as u64, start),
                1 => assert_eq!(to as u64, total - 1),
                _ => assert_eq!((from as u64, to as u64), (start, end)),
            }
        }
    }

    #[test]
    fn the_whole_a_head_and_a_range_past_the_end_are_answered_as_http_says() {
        let server = MediaServer::new("clip");
        let source = MediaSource::in_memory(vec![1, 2, 3, 4], "video/mp4");
        server.serve("one", source, PlayerOptions::default()).expect("served");
        let whole = server.answer("GET", &server.media_url("one"), None);
        assert_eq!((whole.status, whole.bytes.as_slice()), (200, &[1, 2, 3, 4][..]));
        assert_eq!(whole.mime, "video/mp4");
        let head = server.answer("HEAD", &server.media_url("one"), None);
        assert_eq!((head.status, head.bytes.len()), (200, 0));
        let past = server.answer("GET", &server.media_url("one"), Some("bytes=4-"));
        assert_eq!(past.status, 416);
        assert_eq!(header(&past, "Content-Range"), Some("bytes */4"));
        assert_eq!(server.answer("POST", &server.media_url("one"), None).status, 405);
    }

    #[test]
    fn nothing_but_what_was_registered_is_served_and_forgetting_it_ends_it() {
        let server = MediaServer::new("clip");
        let source = MediaSource::in_memory(vec![1], "video/mp4");
        assert!(server.serve("../x", source.clone(), PlayerOptions::default()).is_err());
        server.serve("one", source, PlayerOptions::default()).expect("served");
        for other in
            ["clip://media/two", "clip://media/one/other", "clip://file/one", "x://media/one"]
        {
            assert_eq!(server.answer("GET", other, None).status, 404, "{other}");
        }
        assert_eq!(server.answer("GET", &server.player_url("one"), None).status, 200);
        server.forget_everything();
        assert_eq!(server.answer("GET", &server.media_url("one"), None).status, 404);
        assert_eq!(server.answer("GET", &server.player_url("one"), None).status, 404);
    }

    /// A reader whose bytes stop verifying part way through, as a changed encrypted file's do.
    struct Tampered(Cursor<Vec<u8>>);

    impl Read for Tampered {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if self.0.position() >= 8 {
                return Err(std::io::Error::other("this chunk does not verify"));
            }
            let most = into.len().min(8);
            self.0.read(&mut into[..most])
        }
    }

    impl Seek for Tampered {
        fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
            self.0.seek(to)
        }
    }

    #[test]
    fn a_source_that_fails_part_way_through_hands_over_none_of_what_it_read() {
        let server = MediaServer::new("clip");
        let source =
            MediaSource::new(32, "video/mp4", || Ok(Box::new(Tampered(Cursor::new(vec![7; 32])))));
        server.serve("one", source, PlayerOptions::default()).expect("served");
        let reply = server.answer("GET", &server.media_url("one"), Some("bytes=0-31"));
        assert_eq!((reply.status, reply.bytes.len()), (500, 0));
    }
}
