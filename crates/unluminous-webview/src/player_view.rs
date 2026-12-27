//! One player in one rectangle of a window: the host, the page and what it last said, in the order a frame needs them.
//!
//! An application with a video player and no browser uses this rather than [`crate::browser::BrowserHost`] itself. Three
//! calls a frame: [`PlayerView::before_the_frame`] from `eframe::App::raw_input_hook`, [`PlayerView::show`] where the
//! player goes, and [`PlayerView::after_the_frame`] at the end of `eframe::App::ui`.

use std::path::PathBuf;
use std::sync::Arc;

use unluminous_shell::{eframe, egui};

use crate::browser::{
    a_new_tab_id, occluding_rects, BrowserEvent, BrowserHost, BrowserPlacement, WebTab,
};
use crate::media::MediaServer;
use crate::player::{read_title, PlayerCommand, PlayerState};
use crate::web_options::WebOptions;

/// The one page a player has.
struct PlayerPage {
    id: u64,
    address: String,
}

impl WebTab for PlayerPage {
    fn id(&self) -> u64 {
        self.id
    }

    fn address(&self) -> &str {
        &self.address
    }
}

/// A player: the media it may play, the native view it plays in, and where it is.
pub struct PlayerView {
    host: BrowserHost,
    media: MediaServer,
    page: Option<PlayerPage>,
    placement: Option<BrowserPlacement>,
    state: Option<PlayerState>,
    problem: Option<String>,
}

impl PlayerView {
    /// A player of what `media` serves.
    /// @param media - what may be played
    /// @param folder - WebView2's user data folder. Everything the engine writes goes under it, so an application that
    /// keeps nothing on a disk names a folder in memory here
    pub fn new(media: MediaServer, folder: PathBuf) -> Self {
        let options = WebOptions::media(media.scheme(), Arc::new(media.clone()));
        let mut host = BrowserHost::with_options(options);
        host.set_profile(folder);
        Self { host, media, page: None, placement: None, state: None, problem: None }
    }

    /// Play `id`, which the media server serves, from the next frame on.
    pub fn open(&mut self, id: &str) {
        self.close();
        let address = self.media.player_url(id);
        self.page = Some(PlayerPage { id: a_new_tab_id(), address });
    }

    /// Take the page away and drop its native view.
    pub fn close(&mut self) {
        if let Some(page) = self.page.take() {
            self.host.close_tab(page.id);
        }
        self.placement = None;
        self.state = None;
        self.problem = None;
    }

    /// Where the player is, once its page has said so.
    pub fn state(&self) -> Option<PlayerState> {
        self.state
    }

    /// Why there is no picture: the engine could not be started, or refused the media.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Ask the player to do something.
    /// @param command - what to do
    pub fn command(&self, command: PlayerCommand) -> Result<(), String> {
        self.evaluate(&command.script())
    }

    /// Run a script in the player's page.
    pub fn evaluate(&self, script: &str) -> Result<(), String> {
        let page = self.page.as_ref().ok_or("Nothing is being played.")?;
        self.host.evaluate(page.id, script)
    }

    /// Make and place the native view. From `raw_input_hook`, because making one waits in a message pump that a frame
    /// must not be inside.
    pub fn before_the_frame(&mut self, ctx: &egui::Context) {
        let placements: Vec<BrowserPlacement> = self.placement.iter().cloned().collect();
        let pages: Vec<&PlayerPage> = self.page.iter().collect();
        let covers = occluding_rects(ctx);
        let settled = self.host.reconcile(&pages, &placements, &covers, ctx.clone(), &[]);
        if let Some((_, problem)) = settled.problems.into_iter().next() {
            self.problem = Some(problem);
        }
        self.placement = None;
        for event in self.host.take_events() {
            self.take(event);
        }
    }

    /// Say where the player goes this frame. A frame that does not call this hides it.
    /// @param area - the rectangle, in the window's points
    pub fn show(&mut self, area: egui::Rect) {
        let Some(page) = &self.page else { return };
        self.placement = Some(BrowserPlacement {
            id: page.id,
            area,
            visible: area,
            focused: false,
            zoom: None,
            over: Vec::new(),
            playing: self.state.is_some_and(|state| state.playing),
        });
    }

    /// Take the window's handle, which a view is made inside, and move the view to where this frame drew it.
    pub fn after_the_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.host.remember_window(frame);
        let placements: Vec<BrowserPlacement> = self.placement.iter().cloned().collect();
        self.host.follow(&placements, &occluding_rects(ctx));
    }

    /// Take one thing the page said.
    fn take(&mut self, event: BrowserEvent) {
        let ours = self.page.as_ref().map(|page| page.id);
        if let BrowserEvent::Title { id, title } = event {
            if Some(id) != ours {
                return;
            }
            if let Some(state) = read_title(&title) {
                self.state = Some(state);
                if state.failed {
                    self.problem = Some("The media could not be read or decoded.".to_owned());
                }
            }
        }
    }
}
