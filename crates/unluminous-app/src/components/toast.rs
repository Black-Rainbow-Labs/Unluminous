//! Dismissible notices, drawn over the bottom right of the window.
//!
//! **Why the window owns these and no plugin does.** Every provider reports a miss through
//! `plugin_ui::Request::Message`, which is the status bar — and the status bar is the right place for a
//! running commentary and the wrong place for the one thing somebody is waiting on. `task-1848` reports
//! it exactly: a chat message that could not be sent left "nothing happens, no error", because the
//! refusal was a sentence in the smallest text at the far bottom edge of the window, replaced by
//! whatever was reported next.
//!
//! Three reasons a toast is the window's rather than each plugin's:
//!
//! - Every plugin has the same problem, so a toast inside one would be a second answer to a question the
//!   window already owns — the rule `components::modal` and `components::controls` are both built on.
//! - A notice has to outlive the pane. A refusal about a send is worth reading after the pane has been
//!   put away, and a plugin draws nothing once it is not showing.
//! - It is drawn after the pane loop, which is where `components::completion` and the value tooltip
//!   already are and for the same reason: egui gives a pointer to the last widget that asked for it, so
//!   anything that must sit above every pane is added last.
//!
//! **A problem stays and a confirmation goes.** A `Kind::Problem` is dismissed by a person and by
//! nothing else, because a failure nobody read is the fault this exists to fix; a `Kind::Done` fades
//! after [`LIFE`]. That asymmetry is the whole design, and it is what stops a toast becoming another
//! thing to ignore.
//!
//! **An offer is the third kind** (`task-2063`), a notice with buttons on it: *"Unluminous 0.55.0 is
//! available"* with `Install & Restart` and `Don't Ask Again`. It stays until it is answered or
//! dismissed, for a problem's reason: it is waiting on a person. Its mark is the action colour, because it
//! is neither a failure nor a confirmation but a question. A button is reported to the window as an
//! [`Act`], and the window does it; this file only draws the card and says which button was pressed.
//!
//! **A brief problem is the fourth kind** (`task-2263`): a failure said where the person is already looking,
//! such as a ticket that could not be created while its dialog is open. It goes after [`BRIEF_LIFE`].
//!
//! **No new colour.** Each card is the Agent-Chat design's card drawn with `rux` (`task-2263`), and the mark
//! in its well is in that design's own failed, done and action colours (`rux::theme::Chat::slower`,
//! `faster` and `sky`).
//!
//! **A card is laid out the way a dialog is** (`task-2313`): a title that says what kind of notice it is, the
//! first line of the notice under it, anything after that line (a program's own output, release notes) in a
//! carved well, and the buttons as the design's pills. A problem carries a round `Copy` chip beside its cross, so
//! its whole text can be pasted somewhere, because the well shows at most [`DETAIL_ROWS`] lines of it. The status bar does not say
//! the same thing again: see `Request::Notice` in `app::plugin_panes`.

use egui::{Color32, FontId, Pos2, Rect, Vec2};

/// How long a confirmation stays before it fades.
///
/// Long enough to read a sentence twice. A problem has no life at all: see the module comment.
pub const LIFE: std::time::Duration = std::time::Duration::from_secs(6);

/// How long a [`Kind::Brief`] problem stays before it goes by itself (`task-2263`).
pub const BRIEF_LIFE: std::time::Duration = std::time::Duration::from_secs(3);

/// How many are drawn at once, oldest first to go.
///
/// **Two**, and it was four. Measured against a real failing endpoint, four cards of three lines each
/// reached from the status bar up over the composer — so the control that would fix what was wrong was
/// behind the complaint about it. A repeat is counted rather than stacked now ([`Toasts::say`]), so two is
/// two genuinely different things to read, which is as much as anybody reads at once.
pub const LIMIT: usize = 2;

/// How wide one is, how far in from the window's edge the stack sits, and how far its contents are from its
/// edge.
const WIDTH: f32 = 380.0;
const MARGIN: f32 = 12.0;
const PAD: f32 = 14.0;

/// What kind of notice this is, which decides its colour and whether it fades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Something did not happen. Stays until it is dismissed.
    Problem,
    /// Something did. Fades after [`LIFE`].
    Done,
    /// A question with buttons on it. Stays until it is answered or dismissed.
    Offer,
    /// Something did not happen, said where a person is already looking at what they asked for, so it goes
    /// by itself after [`BRIEF_LIFE`] and can be dismissed sooner. `task-2263`: *"If a task fails to be
    /// created, there should be a toast message that is displayed that indicates what the error was, and it
    /// should have a close x button, and auto dismiss after 3 seconds."*
    Brief,
}

/// What a button on an offer asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Download this version, check it, install it and start it again. `task-2063`.
    InstallUpdate(String),
    /// Stop offering this version. A later one is offered again.
    SkipUpdate(String),
    /// Open a page in the person's own browser, for a platform with nothing to install.
    OpenPage(String),
    /// Open Set Up Unluminous and take the steps that are left. `task-2301`.
    RunSetup,
    /// Say no to the steps that are left, so they are not offered again.
    DeclineSetup,
    /// Run one of a plugin's own commands, as `plugins run <plugin> <words>` does (`task-3153`), which is how a
    /// plugin offers to do something on a notice, such as adding an allow rule.
    PluginCommand { plugin: String, words: Vec<String> },
}

/// What a person did to the stack this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// The cross on the notice at this index.
    Dismissed(usize),
    /// A button on the offer at this index.
    Acted(usize, Act),
    /// `Copy` on the problem at this index: its whole text goes on the clipboard (`task-2313`).
    Copied(usize),
}

impl Kind {
    /// The name a command line and a test use.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Problem => "problem",
            Kind::Done => "done",
            Kind::Offer => "offer",
            Kind::Brief => "brief",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "problem" | "error" | "failed" => Some(Kind::Problem),
            "done" | "ok" | "success" => Some(Kind::Done),
            "offer" => Some(Kind::Offer),
            "brief" => Some(Kind::Brief),
            _ => None,
        }
    }

    /// The colour of the mark in the card's well: the design's failed, done and action colours.
    fn colour(self, chat: &rux::theme::Chat) -> Color32 {
        match self {
            Kind::Problem | Kind::Brief => chat.slower,
            Kind::Done => chat.faster,
            Kind::Offer => chat.sky,
        }
    }

    /// The mark in the card's well.
    fn mark(self) -> rux::Icon {
        match self {
            Kind::Problem | Kind::Brief => rux::Icon::X,
            Kind::Done => rux::Icon::Tick,
            Kind::Offer => rux::Icon::Download,
        }
    }

    /// How long a notice of this kind stays before it goes by itself, or `None` when only a person takes it away.
    pub fn life(self) -> Option<std::time::Duration> {
        match self {
            Kind::Done => Some(LIFE),
            Kind::Brief => Some(BRIEF_LIFE),
            Kind::Problem | Kind::Offer => None,
        }
    }
}

/// One notice.
#[derive(Debug, Clone)]
pub struct Notice {
    pub text: String,
    pub kind: Kind,
    /// How many times this same sentence has been raised, drawn as `× 3` when it is more than one.
    pub count: u32,
    /// When it was raised, which is what [`LIFE`] is measured from. `None` in a test that is asserting on
    /// the list rather than on time.
    pub at: Option<std::time::Instant>,
    /// The buttons along the bottom of an offer, each a label and what it asks for. Empty on the
    /// other two kinds.
    pub actions: Vec<(String, Act)>,
}

/// The notices the window is holding, newest last.
///
/// Pure: nothing here draws, and every rule about what is kept can be asserted with no window. `show` is
/// the half that needs one.
#[derive(Debug, Clone, Default)]
pub struct Toasts {
    notices: Vec<Notice>,
}

impl Toasts {
    /// Raise one. The oldest goes when there are more than [`LIMIT`].
    ///
    /// **The same sentence twice is one notice, counted.** Measured with a real failing endpoint: eight
    /// sends against a server answering `HTTP 500` each raised a card, four were drawn, and they stacked up
    /// over the composer — so the control that would let somebody change what was wrong was behind the
    /// complaint about it. A repeat is the commonest shape a failure takes, because whatever caused it is
    /// still true, and four copies of one sentence carry no more than one does.
    pub fn say(&mut self, text: impl Into<String>, kind: Kind) {
        let text = text.into();
        // An empty notice is nothing to read, and a provider that returns an empty failure string
        // should not put a blank card on the screen.
        if text.trim().is_empty() {
            return;
        }
        // The newest of the same kind and words: its count goes up and its clock starts again, so a repeat
        // of a confirmation stays as long as a fresh one would.
        if let Some(same) =
            self.notices.iter_mut().rev().find(|notice| notice.kind == kind && notice.text == text)
        {
            same.count += 1;
            same.at = Some(std::time::Instant::now());
            return;
        }
        self.notices.push(Notice {
            text,
            kind,
            count: 1,
            at: Some(std::time::Instant::now()),
            actions: Vec::new(),
        });
        self.keep_to_the_limit();
    }

    /// Raise an offer: a sentence with buttons. The same sentence already showing is not raised twice.
    pub fn offer(&mut self, text: impl Into<String>, actions: Vec<(String, Act)>) {
        let text = text.into();
        if self.notices.iter().any(|notice| notice.kind == Kind::Offer && notice.text == text) {
            return;
        }
        self.notices.push(Notice {
            text,
            kind: Kind::Offer,
            count: 1,
            at: Some(std::time::Instant::now()),
            actions,
        });
        self.keep_to_the_limit();
    }

    /// Take away every offer, which is what answering one does to the others about the same thing.
    pub fn withdraw_the_offers(&mut self) {
        self.notices.retain(|notice| notice.kind != Kind::Offer);
    }

    /// The oldest go when there are more than [`LIMIT`], but never an offer while anything else can go
    /// instead: a question pushed off the screen by a later confirmation would never be answered.
    fn keep_to_the_limit(&mut self) {
        while self.notices.len() > LIMIT {
            let oldest =
                self.notices.iter().position(|notice| notice.kind != Kind::Offer).unwrap_or(0);
            self.notices.remove(oldest);
        }
    }

    /// Take away the ones that have had their time.
    ///
    /// Called once a frame. A problem is never dropped here — only [`Self::dismiss`] and
    /// [`Self::dismiss_the_newest`] take one away — which is what makes a failure something a person has
    /// to acknowledge rather than something they may have missed.
    pub fn forget_the_stale_ones(&mut self) {
        let now = std::time::Instant::now();
        self.notices.retain(|notice| match (notice.kind.life(), notice.at) {
            (Some(life), Some(at)) => now.duration_since(at) < life,
            // A notice with no instant is a test's, and time does not pass for it.
            _ => true,
        });
    }

    /// Take away the one at `index`, which is what its cross does.
    pub fn dismiss(&mut self, index: usize) {
        if index < self.notices.len() {
            self.notices.remove(index);
        }
    }

    /// Take away the newest, which is what `Escape` does.
    ///
    /// The newest rather than all of them: `Escape` closes one thing at a time everywhere else in
    /// Unluminous, and somebody who has three failures should read three.
    pub fn dismiss_the_newest(&mut self) -> bool {
        self.notices.pop().is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.notices.is_empty()
    }

    pub fn len(&self) -> usize {
        self.notices.len()
    }

    /// What is showing, oldest first, which is the order they are drawn up the window.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }
}

/// Draw the stack into the bottom right of `area`, and answer which button was pressed.
///
/// Added to the `Ui` **after every pane**, for the reason the module comment gives. The stack grows
/// upwards from just above the status bar, so a new notice appears nearest the place a person is looking
/// and the older ones move away.
///
/// **Each card is laid out the way a dialog is** (`task-2313`: *"The toast message for error messages is really
/// ugly and not formatted well. Same for our update toast message"*): a heading row with the kind's mark in a
/// carved well, a title and the round cross; the first line of the notice under the title in the quieter ink;
/// whatever follows it, such as a command's own output, in a carved well of its own; and the buttons as the
/// design's pills along the bottom. `state` is the window's `rux` state for the notices, which the caller ends
/// the frame on.
pub fn show(
    ui: &mut egui::Ui,
    area: Rect,
    toasts: &Toasts,
    state: &rux::RuxState,
) -> Option<Pressed> {
    if toasts.is_empty() {
        return None;
    }
    crate::theme::in_step(state);
    ask_for_the_frame_a_notice_fades_on(ui.ctx(), toasts);
    let mut pressed = None;
    // Bottom upwards, so `notices` in order oldest first ends up with the newest at the bottom of the
    // stack, nearest the status bar.
    let mut bottom = area.bottom() - MARGIN;
    for (index, notice) in toasts.notices().iter().enumerate().rev() {
        let Some(card) = one_card(ui, area, bottom, notice, index, state, &mut pressed) else {
            break;
        };
        bottom = card.top() - GAP;
    }
    pressed
}

/// Ask for a frame at the moment the soonest fading notice is due to go, so it goes on time with nothing else
/// moving in the window.
fn ask_for_the_frame_a_notice_fades_on(ctx: &egui::Context, toasts: &Toasts) {
    let now = std::time::Instant::now();
    let soonest = toasts
        .notices()
        .iter()
        .filter_map(|notice| Some(notice.at? + notice.kind.life()?))
        .map(|due| due.saturating_duration_since(now))
        .min();
    if let Some(wait) = soonest {
        ctx.request_repaint_after(wait + std::time::Duration::from_millis(16));
    }
}

/// How far the floating shadow under a card reaches past it.
const SHADOW_REACH: f32 = 72.0;
/// How round a card is, and how big the well holding its mark is.
const CARD_RADIUS: f32 = 18.0;
const MARK_WELL: f32 = 30.0;
/// The round button that dismisses a card.
const CLOSE: f32 = 26.0;
/// The gap between the mark's well and the words beside it, and between two cards.
const GAP: f32 = 10.0;
/// The type: the title, the sentence under it, and the details in their well.
const TITLE_SIZE: f32 = 13.5;
const BODY_SIZE: f32 = 12.5;
const DETAIL_SIZE: f32 = 11.5;
/// The most lines of the sentence and of the details that are drawn. Everything is still copied by `Copy`.
const BODY_ROWS: usize = 4;
const DETAIL_ROWS: usize = 8;
/// How tall a button is, and how far apart two are.
const BUTTON: f32 = 30.0;
const BUTTON_GAP: f32 = 8.0;
/// How far the words in the details well are from its edge.
const WELL_PAD: f32 = 10.0;

/// The title a notice is given, from what it is. The words a notice was raised with are its body, so a
/// sentence that is long, or that carries a program's output after it, is never a heading.
pub fn title_of(notice: &Notice) -> &'static str {
    let about_an_update = notice.actions.iter().any(|(_, act)| {
        matches!(act, Act::InstallUpdate(_) | Act::SkipUpdate(_) | Act::OpenPage(_))
    });
    let about_setup =
        notice.actions.iter().any(|(_, act)| matches!(act, Act::RunSetup | Act::DeclineSetup));
    match notice.kind {
        Kind::Problem | Kind::Brief => "Something went wrong",
        Kind::Done => "Done",
        Kind::Offer if about_an_update => "Update available",
        Kind::Offer if about_setup => "Finish setting up",
        Kind::Offer => "Question",
    }
}

/// A notice's words split into the sentence under the title and the details under that: the first line,
/// and everything after it with its blank lines taken off the ends. A one line notice has no details.
pub fn split_the_words(text: &str) -> (&str, &str) {
    let text = text.trim();
    match text.split_once('\n') {
        Some((first, rest)) => (first.trim(), rest.trim_matches(['\n', '\r', ' '])),
        None => (text, ""),
    }
}

/// The buttons along the bottom of a card, which only an offer has.
fn buttons_of(notice: &Notice) -> Vec<(String, Act)> {
    notice.actions.clone()
}

/// Whether a card has a round `Copy` chip beside its cross, so its whole text can be pasted into a ticket or a
/// search. A problem has, because its well shows at most [`DETAIL_ROWS`] lines.
fn copies(notice: &Notice) -> bool {
    matches!(notice.kind, Kind::Problem | Kind::Brief)
}

/// Lay words out wrapped at `width`, in one of the `rux` families, at most `rows` lines with a `…` at the end
/// of the last when there were more.
fn wrapped(
    painter: &egui::Painter,
    text: &str,
    family: &str,
    size: f32,
    colour: Color32,
    width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let font = FontId::new(size, egui::FontFamily::Name(family.into()));
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, colour, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// Draw one card with its bottom edge at `bottom`, and answer where it went, or `None` when it would not fit.
fn one_card(
    ui: &mut egui::Ui,
    area: Rect,
    bottom: f32,
    notice: &Notice,
    index: usize,
    state: &rux::RuxState,
    pressed: &mut Option<Pressed>,
) -> Option<Rect> {
    let painter = ui.painter().clone();
    let ink = crate::theme::rux_theme().ink;
    let width = WIDTH.min(area.width() - MARGIN * 2.0);
    let inner = width - PAD * 2.0;
    let words_left = PAD + MARK_WELL + GAP;
    let chips = if copies(notice) { 2.0 } else { 1.0 };
    let words_width = width - words_left - PAD - (CLOSE + 6.0) * chips - GAP;
    let (sentence, details) = split_the_words(&notice.text);
    // Measured before anything is placed, because a two line sentence or a well of details makes a taller
    // card and the one above it has to move up by that much.
    let title = painter.layout_no_wrap(
        title_of(notice).to_owned(),
        FontId::new(TITLE_SIZE, egui::FontFamily::Name("rux-sans-600".into())),
        ink.i900,
    );
    let body =
        wrapped(&painter, sentence, "rux-sans-400", BODY_SIZE, ink.i500, words_width, BODY_ROWS);
    // A problem's details are a program's own output, so they are set in the code face in a carved well. An
    // offer's are words, such as an update's release notes, and go under the sentence in the quiet ink.
    let in_a_well = matches!(notice.kind, Kind::Problem | Kind::Brief);
    let details = (!details.is_empty()).then(|| match in_a_well {
        true => wrapped(
            &painter,
            details,
            "rux-mono-400",
            DETAIL_SIZE,
            ink.i700,
            inner - WELL_PAD * 2.0,
            DETAIL_ROWS,
        ),
        false => {
            wrapped(&painter, details, "rux-sans-400", BODY_SIZE, ink.i500, words_width, BODY_ROWS)
        }
    });
    let buttons = buttons_of(notice);
    // The heading row is the well's height; the sentence starts under the title, beside the mark.
    let head = MARK_WELL.max(title.size().y);
    let title_top = PAD + (MARK_WELL - title.size().y) / 2.0;
    let body_top = title_top + title.size().y + 2.0;
    let mut height = (body_top + body.size().y).max(PAD + head);
    let well_top = height + if in_a_well { GAP } else { 6.0 };
    if let Some(details) = &details {
        height = match in_a_well {
            true => well_top + details.size().y + WELL_PAD * 2.0,
            false => well_top + details.size().y,
        };
    }
    let buttons_top = height + GAP;
    if !buttons.is_empty() {
        height = buttons_top + BUTTON;
    }
    height += PAD;
    let card = Rect::from_min_size(
        Pos2::new(area.right() - MARGIN - width, bottom - height),
        Vec2::new(width, height),
    );
    // Off the top of the window rather than drawn over the tabs.
    if card.top() < area.top() {
        return None;
    }
    let well =
        Rect::from_min_size(Pos2::new(card.left() + PAD, card.top() + PAD), Vec2::splat(MARK_WELL));
    let cross_at = Rect::from_center_size(
        Pos2::new(card.right() - PAD - CLOSE / 2.0, card.top() + PAD + MARK_WELL / 2.0),
        Vec2::splat(CLOSE),
    );
    let details_well = details.as_ref().filter(|_| in_a_well).map(|details| {
        Rect::from_min_size(
            Pos2::new(card.left() + PAD, card.top() + well_top),
            Vec2::new(inner, details.size().y + WELL_PAD * 2.0),
        )
    });
    let copy_at = cross_at.translate(Vec2::new(-(CLOSE + 6.0), 0.0));
    let name = format!("Dismiss notice {}", index + 1);
    let copy_name = format!("Copy notice {}", index + 1);
    let id = ui.id().with(("toast", index));
    let (dismissed, copied, chosen) = rux::layer(ui, state, id, card.expand(SHADOW_REACH), |rux| {
        let chat = rux.theme().chat;
        rux.chrome.surface(
            card,
            CARD_RADIUS,
            rux::Fill::gradient(chat.card, card),
            chat.floating(),
        );
        rux.chrome.surface(well, MARK_WELL / 2.0, chat.well, chat.carved_sm());
        if let Some(details_well) = details_well {
            rux.chrome.surface(details_well, 12.0, chat.well, chat.carved_sm());
        }
        let colour = notice.kind.colour(&chat);
        rux.mark(rux::Mark::new(notice.kind.mark(), 12.0).stroke(1.9), well.center(), colour);
        let dismissed = rux::components::ChipButton::new(rux::Icon::X, CLOSE, &name)
            .mark(10.0, Some(1.8))
            .show(rux, cross_at)
            .clicked();
        let copied = copies(notice)
            && rux::components::ChipButton::new(rux::Icon::Copy, CLOSE, &copy_name)
                .mark(11.0, Some(1.7))
                .show(rux, copy_at)
                .clicked();
        let chosen = pill_buttons(rux, card, &buttons, card.top() + buttons_top);
        (dismissed, copied, chosen)
    });
    if dismissed {
        *pressed = Some(Pressed::Dismissed(index));
    }
    if copied {
        *pressed = Some(Pressed::Copied(index));
    }
    if let Some(act) = chosen {
        *pressed = Some(Pressed::Acted(index, act));
    }
    // The words go after the layer, so they are drawn over the card and the well.
    let title_at = Pos2::new(card.left() + words_left, card.top() + title_top);
    let title_right = title_at.x + title.size().x;
    painter.galley(title_at, title, ink.i900);
    // `× 3` beside the title when the same notice has been raised more than once — see [`Toasts::say`].
    if notice.count > 1 {
        let times = painter.layout_no_wrap(
            format!("× {}", notice.count),
            FontId::new(BODY_SIZE, egui::FontFamily::Name("rux-sans-500".into())),
            ink.i500,
        );
        let at =
            Pos2::new(title_right + 8.0, card.top() + PAD + (MARK_WELL - times.size().y) / 2.0);
        painter.galley(at, times, ink.i500);
    }
    painter.galley(Pos2::new(card.left() + words_left, card.top() + body_top), body, ink.i500);
    match (details, details_well) {
        (Some(details), Some(details_well)) => {
            painter.galley(details_well.min + Vec2::splat(WELL_PAD), details, ink.i700)
        }
        (Some(details), None) => painter.galley(
            Pos2::new(card.left() + words_left, card.top() + well_top),
            details,
            ink.i500,
        ),
        _ => {}
    }
    Some(card)
}

/// Draw a card's buttons right aligned along its bottom, as the design's pills, with the last one on the
/// action's gradient, which is the rule `components::modal::footer` keeps for the button that does the thing.
/// Answers the act of the one pressed.
fn pill_buttons(
    rux: &mut rux::Rux<'_>,
    card: Rect,
    buttons: &[(String, Act)],
    top: f32,
) -> Option<Act> {
    let mut right = card.right() - PAD;
    let mut pressed = None;
    let last = buttons.len().saturating_sub(1);
    for (position, (label, act)) in buttons.iter().enumerate().rev() {
        let pill = rux::components::PillButton::new(label);
        let pill = match position == last {
            true => pill.primary(),
            false => pill,
        };
        let width = pill.measure(rux).x.max(72.0);
        let at = Rect::from_min_size(Pos2::new(right - width, top), Vec2::new(width, BUTTON));
        if pill.show(rux, at).clicked() {
            pressed = Some(act.clone());
        }
        right = at.left() - BUTTON_GAP;
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A notice with no instant, so a test asserting on the list is not asserting on the clock.
    fn timeless(text: &str, kind: Kind) -> Notice {
        Notice { text: text.to_owned(), kind, count: 1, at: None, actions: Vec::new() }
    }

    #[test]
    fn a_problem_stays_until_it_is_dismissed_and_a_done_one_does_not() {
        let mut toasts = Toasts::default();
        toasts.notices.push(Notice {
            text: "could not send".to_owned(),
            kind: Kind::Problem,
            count: 1,
            actions: Vec::new(),
            // Long past its life, which a `Done` notice would be dropped for.
            at: Some(std::time::Instant::now() - LIFE - std::time::Duration::from_secs(1)),
        });
        toasts.notices.push(Notice {
            text: "saved".to_owned(),
            kind: Kind::Done,
            count: 1,
            at: Some(std::time::Instant::now() - LIFE - std::time::Duration::from_secs(1)),
            actions: Vec::new(),
        });
        toasts.forget_the_stale_ones();
        assert_eq!(toasts.len(), 1, "the confirmation faded and the problem did not");
        assert_eq!(toasts.notices()[0].kind, Kind::Problem);
        assert!(toasts.dismiss_the_newest(), "and a person can take it away");
        assert!(toasts.is_empty());
    }

    #[test]
    fn a_fresh_confirmation_is_not_forgotten() {
        let mut toasts = Toasts::default();
        toasts.say("saved", Kind::Done);
        toasts.forget_the_stale_ones();
        assert_eq!(toasts.len(), 1, "it has not had its time yet");
    }

    #[test]
    fn the_same_sentence_twice_is_one_notice_with_a_count() {
        let mut toasts = Toasts::default();
        for _ in 0..8 {
            toasts.say("HTTP 500: server_error", Kind::Problem);
        }
        assert_eq!(toasts.len(), 1, "eight identical failures are one card, not eight");
        assert_eq!(toasts.notices()[0].count, 8, "and it says how many");

        // A different sentence is a different notice, and the same words of a different kind are too — but
        // only `LIMIT` are kept, so the third pushes the first out. That is the cap doing its job.
        toasts.say("HTTP 500: server_error", Kind::Done);
        assert_eq!(toasts.len(), 2, "the same words of a different kind are a second notice");
        toasts.say("something else went wrong", Kind::Problem);
        assert_eq!(toasts.len(), LIMIT, "never more than the limit");
        assert_eq!(toasts.notices().last().expect("the newest").text, "something else went wrong");
    }

    #[test]
    fn a_repeated_confirmation_gets_its_time_back() {
        let mut toasts = Toasts::default();
        toasts.notices.push(Notice {
            text: "saved".to_owned(),
            kind: Kind::Done,
            count: 1,
            at: Some(std::time::Instant::now() - LIFE - std::time::Duration::from_secs(1)),
            actions: Vec::new(),
        });
        // Saying it again is a fresh event: it should not vanish the instant it is raised.
        toasts.say("saved", Kind::Done);
        toasts.forget_the_stale_ones();
        assert_eq!(toasts.len(), 1, "the repeat restarted its clock");
        assert_eq!(toasts.notices()[0].count, 2);
    }

    #[test]
    fn the_oldest_goes_when_there_are_more_than_the_limit() {
        let mut toasts = Toasts::default();
        for index in 0..LIMIT + 2 {
            toasts.say(format!("notice {index}"), Kind::Problem);
        }
        assert_eq!(toasts.len(), LIMIT);
        assert_eq!(
            toasts.notices()[0].text,
            "notice 2",
            "the two oldest went, and the newest is still there"
        );
        assert_eq!(toasts.notices().last().expect("one").text, format!("notice {}", LIMIT + 1));
    }

    #[test]
    fn an_empty_notice_is_not_raised() {
        let mut toasts = Toasts::default();
        toasts.say("   ", Kind::Problem);
        toasts.say("", Kind::Done);
        assert!(
            toasts.is_empty(),
            "a provider with an empty failure puts no blank card on the screen"
        );
    }

    #[test]
    fn dismissing_by_index_takes_the_right_one() {
        let mut toasts = Toasts::default();
        toasts.notices.push(timeless("first", Kind::Problem));
        toasts.notices.push(timeless("second", Kind::Problem));
        toasts.notices.push(timeless("third", Kind::Problem));
        toasts.dismiss(1);
        let left: Vec<&str> = toasts.notices().iter().map(|notice| notice.text.as_str()).collect();
        assert_eq!(left, ["first", "third"]);
        // Out of range is not a panic: a cross pressed on the frame a notice faded would otherwise take
        // the window down.
        toasts.dismiss(99);
        assert_eq!(toasts.len(), 2);
    }

    /// An offer stays until it is answered, is not raised twice, and is never the one the limit takes.
    /// `task-2063`.
    #[test]
    fn an_offer_waits_for_an_answer_and_is_kept_over_the_others() {
        let mut toasts = Toasts::default();
        let buttons = vec![
            ("Don't Ask Again".to_owned(), Act::SkipUpdate("9.9.9".to_owned())),
            ("Install & Restart".to_owned(), Act::InstallUpdate("9.9.9".to_owned())),
        ];
        toasts.offer("Unluminous 9.9.9 is available.", buttons.clone());
        toasts.offer("Unluminous 9.9.9 is available.", buttons);
        assert_eq!(toasts.len(), 1, "the same offer twice is one");
        toasts.notices[0].at =
            Some(std::time::Instant::now() - LIFE - std::time::Duration::from_secs(1));
        toasts.forget_the_stale_ones();
        assert_eq!(toasts.len(), 1, "an offer does not fade");
        for index in 0..LIMIT + 1 {
            toasts.say(format!("saved {index}"), Kind::Done);
        }
        assert_eq!(toasts.len(), LIMIT);
        assert!(
            toasts.notices().iter().any(|notice| notice.kind == Kind::Offer),
            "a later confirmation does not push the question off the screen"
        );
        toasts.withdraw_the_offers();
        assert!(toasts.notices().iter().all(|notice| notice.kind != Kind::Offer));
    }

    #[test]
    fn the_two_kinds_are_named_and_read_back() {
        for kind in [Kind::Problem, Kind::Done, Kind::Offer, Kind::Brief] {
            assert_eq!(Kind::parse(kind.name()), Some(kind));
        }
        // The spellings a command line caller might use.
        assert_eq!(Kind::parse("error"), Some(Kind::Problem));
        assert_eq!(Kind::parse("ok"), Some(Kind::Done));
        assert_eq!(Kind::parse("whatever"), None);
    }

    #[test]
    fn the_kinds_are_told_apart_by_colour_and_by_whether_they_fade() {
        let chat = crate::theme::rux_theme().chat;
        assert_ne!(Kind::Problem.colour(&chat), Kind::Done.colour(&chat));
        assert_eq!(
            Kind::Problem.life(),
            None,
            "a failure nobody read is the fault this exists to fix"
        );
        assert_eq!(Kind::Done.life(), Some(LIFE));
        assert_eq!(Kind::Brief.life(), Some(BRIEF_LIFE));
        assert_eq!(BRIEF_LIFE, std::time::Duration::from_secs(3));
    }

    /// `task-2263`: a ticket that was not created says so, and the notice goes by itself after three seconds.
    #[test]
    fn a_brief_problem_goes_after_three_seconds_and_a_problem_does_not() {
        let mut toasts = Toasts::default();
        let past =
            Some(std::time::Instant::now() - BRIEF_LIFE - std::time::Duration::from_millis(10));
        toasts
            .notices
            .push(Notice { at: past, ..timeless("the ticket was not created", Kind::Brief) });
        toasts.notices.push(Notice { at: past, ..timeless("could not send", Kind::Problem) });
        toasts.say("the ticket was not created either", Kind::Brief);
        toasts.forget_the_stale_ones();
        let left: Vec<&str> = toasts.notices().iter().map(|notice| notice.text.as_str()).collect();
        assert_eq!(left, ["could not send", "the ticket was not created either"]);
    }
}
