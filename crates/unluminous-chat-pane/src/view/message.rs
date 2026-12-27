//! One row of the conversation: a bubble, its pictures, its tool blocks and its failure.
//!
//! Since `task-2235` this is the Agent-Chat design on the Claude Design canvas: a message from the
//! person is a raised bubble on the right, `border-radius: 22px 22px 8px 22px`, and an answer has **no
//! bubble** at all: a round avatar and the agent's name over words set straight on the pane. A run of
//! tool calls is a command card with a status well, and a failure is an error card. The surfaces are
//! `rux`'s chat parts, drawn through [`super::kit`].
//!
//! ## The body is markdown, through the editor's own renderer
//!
//! `components::markdown_text` is `unluminous_core::markdown::render` plus a layout, which is exactly what
//! the editor's own preview is made of — so headings, lists, quotes, tables and fenced code all work
//! and none of it is a second renderer. A fence is coloured by whichever plugin claims its language,
//! through the `CodeHighlighter` the window put on the `Look`.
//!
//! What it does **not** draw is a picture or a Mermaid diagram written inside the text, for the
//! reason `components/markdown_text.rs` already records: resolving those needs two further passes
//! that decode an image and lay a diagram out. A picture *attached* to a message is drawn below the
//! words, which is where the page this is modelled on puts one.
//!
//! ## The height is worked out once and drawn from
//!
//! [`pieces`] is the one place a row's shape is decided, and both [`height`] and [`show`] read it —
//! so a row cannot be measured as one thing and drawn as another, which is the fault that leaves gaps
//! between bubbles or overlaps them.

use egui::{Color32, Pos2, Rect, Sense, Vec2};

use unluminous_chat::model::{Message, Part, Role, ToolCall};
use unluminous_chat::rich::{self, Segment};

use super::{kit, Act};
use crate::chat::PaneState;
use unluminous_shell::services::pane::Look;
use unluminous_shell::theme::crisp::CrispPainter;
use unluminous_shell::theme::icon;

/// A bubble's own padding: `padding: 12px 16px`. An answer has no bubble and no padding.
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 12.0;
/// A bubble's corner radius, and the one at its foot on the person's side: `22px 22px 8px 22px`.
const RADIUS: f32 = 22.0;
const CORNER: f32 = 8.0;
/// The avatar row over an answer: a 30 point round avatar and the agent's name.
const SPEAKER: f32 = 30.0;
/// Between the parts of one row: the avatar, the words, a picture.
const PIECE_GAP: f32 = 12.0;
/// How much of the row a bubble may take, by who said it.
///
/// The reference's own are `75%` and `85%`, which is what makes an answer read as speech rather than as a
/// container that happens to hold words — and those are the figures for a page the width of a browser.
/// **In a pane they leave too little.** `task-1848` reports the margins as too large, and a share is the
/// other half of that: at 85% of a 420 point pane less the card's padding, an answer had about 340 points
/// of line, and the eye runs out of words before the end of the sentence.
///
/// The person's bubble takes up to 90% of the row (`task-3233`). It was 82% and also capped at the
/// reference's `max-width: 300px`, so in a wide pane a long question used about a third of the row and
/// wrapped into a tall narrow column. A short question is still as wide as its words, and the bubble
/// still sits against the right edge, which is what says who spoke.
const USER_SHARE: f32 = 0.90;
/// How wide a report is: a tool block, a failure, the thinking. Nearly the whole row, because none of
/// them is speech.
const BLOCK_SHARE: f32 = 0.98;
/// The tallest a picture inside a bubble is drawn.
const PICTURE: f32 = 200.0;
/// One tool block's own header.
const TOOL_ROW: f32 = 24.0;
/// The thinking pill: `padding: 6px`, a 30 point avatar.
const THINKING_ROW: f32 = 42.0;
/// The row under an answer: two 30 point round buttons, and how long it took.
const ACTIONS: f32 = 30.0;
/// The note between two messages: `padding: 7px 16px` round 11 point words.
const NOTE: f32 = 28.0;
/// A picture inside the person's bubble sits in it with `padding: 6px`.
const PICTURE_PAD: f32 = 6.0;

/// One part of a row, with the height it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    /// The round avatar and the agent's name over an answer.
    Speaker,
    /// The `<think>` block's header, and its body when it is open.
    Thinking {
        body: f32,
    },
    /// One run of the words, as markdown: which segment of the answer it is, and how wide its bubble is.
    ///
    /// An answer with no components is one run, segment zero, which is every answer written before
    /// `task-2211`.
    Words {
        body: f32,
        segment: usize,
        bubble: f32,
        /// The padding above and below the words: a bubble's, or nothing for an answer.
        pad: f32,
    },
    /// A component the agent wrote, which is segment `segment` of the answer.
    Block {
        segment: usize,
        height: f32,
    },
    /// A picture attached to the message, with the width its row is given.
    ///
    /// Its own width rather than the bubble's, because a message that is *only* a picture has no
    /// words to measure and its bubble is therefore the smallest one allowed — which drew a
    /// photograph sixty points across.
    Picture {
        index: usize,
        width: f32,
        height: f32,
    },
    Tool {
        index: usize,
        body: f32,
    },
    Failure {
        body: f32,
    },
    /// The line under a question that has been sent and is waiting its turn.
    Queued,
    /// Copy, run again, and how long the answer took and what it wrote.
    Actions,
    /// A note between the messages: the context was compacted here.
    Note,
}

impl Piece {
    fn height(self) -> f32 {
        match self {
            Self::Speaker => SPEAKER,
            Self::Thinking { body } => THINKING_ROW + body,
            Self::Words { body, pad, .. } => body + pad * 2.0,
            Self::Block { height, .. } => height,
            Self::Picture { height, .. } => height,
            Self::Tool { body, .. } => TOOL_ROW + body,
            Self::Failure { body } => body + 94.0,
            Self::Queued => 20.0,
            Self::Actions => ACTIONS,
            Self::Note => NOTE,
        }
    }
}

/// What a row is made of, and how wide its bubble is.
///
/// The one place a row's shape is decided. Measured in **unscaled** points and multiplied by
/// `Look::scale` by the caller, so the proportions the design settled on hold at every font size —
/// which is the rule `Look::scale`'s own comment sets out.
fn pieces(
    message: &Message,
    state: &mut PaneState,
    look: &Look<'_>,
    width: f32,
    queued: bool,
    with_tools: bool,
    ui: Option<&mut egui::Ui>,
) -> (Vec<Piece>, f32, f32, String) {
    let scale = look.scale();
    let mine = message.role == Role::User;
    // A bubble is as wide as its words up to its share of the row, and an answer's words take the whole row.
    let most = match mine {
        true => width * USER_SHARE,
        false => width,
    };
    let text = message.text();
    // **A bubble is as wide as what is in it, up to its share.** A short question drawn at eighty per
    // cent of the pane would not read as a short question. Measured with egui's own layout of the
    // plain text, which is within a point or two of what `unluminous_core` will lay the markdown out at,
    // plus a little slack so the two cannot disagree about where a line wraps.
    // `measure` answers in the pixels the words will really be drawn at, so the padding and the
    // slack added to it are scaled too, and so is the smallest a bubble is allowed to be. They were
    // not, and at the default font size that is invisible because `scale` is 1 — which is why 2,779
    // tests and 363 screenshots, all taken at 16 pt, agree with a bubble that is wrong at 41 pt.
    // Unscaled, the sixty-point floor collides with the scaled padding `show` subtracts from it:
    // at 41 pt that is 61 points taken out of a 60 point bubble, `inside` clamps to 24, and a
    // one-character answer is laid out into less room than one character needs. The bubble is drawn,
    // and it is empty.
    let smallest = 60.0 * scale;
    let natural = match text.is_empty() {
        true => 0.0,
        false => measure(look, &text, most - PAD_X * 2.0 * scale) + (PAD_X * 2.0 + 8.0) * scale,
    };
    let bubble = natural.clamp(smallest.min(most), most).max(smallest.min(most));
    // **A tool block, a failure and the thinking are as wide as the row allows, whatever the words
    // above them are.** They are reports rather than speech: sized to their own message, a tool called
    // from a two word answer came out two words wide, with its own caret clipped off the end of it.
    let block = width * BLOCK_SHARE;
    let in_block = (block - 24.0 * scale).max(24.0);

    let mut out = Vec::new();
    // A note between the messages says nothing else.
    if message.compacted.is_some() {
        out.push(Piece::Note);
        return (out, bubble, width * BLOCK_SHARE, text);
    }
    // The avatar and the name over an answer, once, before anything else it said.
    let says = !text.is_empty() || !message.thinking.is_empty() || message.failure.is_some();
    if !mine && message.role == Role::Assistant && says {
        out.push(Piece::Speaker);
    }
    if !message.thinking.is_empty() {
        let body = match state.opened_thinking.contains(&message.id) {
            true => {
                rendered_height(
                    state,
                    look,
                    &format!("think-{}", message.id),
                    &message.thinking,
                    in_block,
                ) + 24.0
                    + 10.0
            }
            false => 0.0,
        };
        out.push(Piece::Thinking { body });
    }
    // **The person's pictures go in their bubble, over their words**, which is the design's image
    // bubble: a well holding the picture with six points round it, and the words under it.
    let pictures: Vec<Piece> = message
        .parts
        .iter()
        .enumerate()
        .filter_map(|(index, part)| match part {
            Part::Picture { bytes, .. } => {
                let inside = most / scale - PICTURE_PAD * 2.0;
                let key = picture_key(message, index);
                let height = picture_height(state, &key, bytes, inside);
                // **As wide as the picture**, so the bubble round it fits it rather than the row.
                let wide =
                    state.picture_sizes.get(&key).map_or(inside, |size| fit(*size, inside).0);
                let width = match mine {
                    true => ((wide + PICTURE_PAD * 2.0) * scale).min(most),
                    false => most,
                };
                Some(Piece::Picture { index, width, height: height + PICTURE_PAD * 2.0 })
            }
            _ => None,
        })
        .collect();
    if mine {
        out.extend(pictures.iter().copied());
    }
    if !text.is_empty() {
        out.extend(said(message, &text, state, look, width, most, smallest, ui));
    }
    if !mine {
        out.extend(pictures);
    }
    // A message whose tools are drawn as a run of their own — see [`run_height`] — leaves them out here.
    let tools = match with_tools {
        true => message.tools.as_slice(),
        false => &[],
    };
    for (index, tool) in tools.iter().enumerate() {
        // Drawn as a run of one, so a message that carries its own calls shows the same card.
        let body = run_height(&[tool], state, look, block) / scale - TOOL_ROW;
        out.push(Piece::Tool { index, body });
    }
    if let Some(failure) = &message.failure {
        let body =
            rendered_height(state, look, &format!("failure-{}", message.id), failure, in_block);
        out.push(Piece::Failure { body });
    }
    // Under the bubble rather than over it, because it is a note about the question above it.
    if queued {
        out.push(Piece::Queued);
    }
    // **Copy and run again under a finished answer**, with how long it took and what it wrote.
    if message.role == Role::Assistant && !text.is_empty() && message.finish.is_some() {
        out.push(Piece::Actions);
    }
    (out, bubble, block, text)
}

/// A row worked out: what it is made of, how wide each part is, and how tall the whole thing is.
///
/// **Worked out once a frame rather than twice.** The caller has to know a row's height before it can
/// allocate the rectangle to draw it in, and the first version answered that by running the whole of
/// [`pieces`] again — which builds the message's text and looks up every rendered block a second
/// time. Now it is built once and handed to [`show`].
pub struct Shape {
    pieces: Vec<Piece>,
    bubble: f32,
    block: f32,
    /// The message's words, built once. `Message::text` joins its parts, so it allocates.
    text: String,
    /// How tall the row is, in points, at the size the window is set to.
    pub height: f32,
}

/// What this row is made of and how tall it is.
///
/// `queued` is a question that has been sent while an answer was still arriving and is waiting its
/// turn — it is drawn as an ordinary bubble with one quiet line under it saying so. See
/// [`crate::chat::AgentChat::send`].
///
/// `with_tools` is false for a message whose tool calls the conversation draws as a run of their own,
/// which is every message from the model since `task-2193` — see [`run_height`].
pub fn shape(
    message: &Message,
    state: &mut PaneState,
    look: &Look<'_>,
    width: f32,
    queued: bool,
    with_tools: bool,
    ui: Option<&mut egui::Ui>,
) -> Shape {
    let scale = look.scale();
    let (pieces, bubble, block, text) = pieces(message, state, look, width, queued, with_tools, ui);
    let height = pieces.iter().map(|piece| piece.height() * scale).sum::<f32>()
        + (pieces.len().saturating_sub(1) as f32) * PIECE_GAP * scale;
    Shape { pieces, bubble, block, text, height }
}

/// Draw the row and say what was pressed.
pub fn show(
    message: &Message,
    shape: Shape,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let Shape { pieces, bubble: bubble_width, block: block_width, text: said, .. } = shape;
    let mine = message.role == Role::User;
    let segments = segments_of(message, &said);
    // **One bubble round a picture and the words under it.** Drawn first, so the picture and the
    // words sit on it, and the words then draw no bubble of their own.
    let pictured = mine && pieces.iter().any(|piece| matches!(piece, Piece::Picture { .. }));
    let widest = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Picture { width, .. } => *width,
            Piece::Words { bubble, .. } => *bubble,
            _ => 0.0,
        })
        .fold(0.0_f32, f32::max);
    if pictured {
        let height: f32 = pieces
            .iter()
            .filter(|piece| matches!(piece, Piece::Picture { .. } | Piece::Words { .. }))
            .map(|piece| piece.height() * scale + PIECE_GAP * scale)
            .sum::<f32>()
            - PIECE_GAP * scale;
        let rect = Rect::from_min_size(
            Pos2::new(area.right() - widest, area.top()),
            Vec2::new(widest, height.max(0.0)),
        );
        bubble(state, ui, look, rect, message.id, usize::MAX);
    }
    let mut pen = area.top();
    for piece in pieces {
        let height = piece.height() * scale;
        // A bubble is as wide as its words and sits on its own side; a report is as wide as the row
        // and always starts at the left.
        let wide = matches!(
            piece,
            Piece::Tool { .. }
                | Piece::Failure { .. }
                | Piece::Thinking { .. }
                | Piece::Block { .. }
                | Piece::Speaker
                | Piece::Actions
        );
        let width = match piece {
            Piece::Picture { width, .. } => width,
            Piece::Words { .. } if pictured => widest,
            Piece::Words { bubble, .. } => bubble,
            Piece::Note => area.width(),
            _ => match wide {
                true => block_width,
                false => bubble_width,
            },
        };
        let left = match (mine && !wide, piece) {
            // A picture in the person's bubble starts where the bubble does, over the words.
            (true, Piece::Picture { .. }) if pictured => area.right() - widest,
            (true, _) => area.right() - width,
            (false, _) => area.left(),
        };
        let rect = Rect::from_min_size(Pos2::new(left, pen), Vec2::new(width, height));
        match piece {
            Piece::Speaker => speaker(state, ui, look, rect, message.id),
            Piece::Thinking { body } => {
                acts.extend(thinking(message, state, ui, look, rect, body > 0.0))
            }
            Piece::Words { segment, pad, .. } => {
                let pad_x = if mine { PAD_X } else { 0.0 };
                if mine && !pictured {
                    bubble(state, ui, look, rect, message.id, segment);
                }
                let inside = Rect::from_min_size(
                    rect.min + Vec2::new(pad_x * scale, pad * scale),
                    Vec2::new(
                        rect.width() - pad_x * 2.0 * scale,
                        rect.height() - pad * 2.0 * scale,
                    ),
                );
                let words_of = match segments.get(segment) {
                    Some(Segment::Markdown(words)) => words.as_str(),
                    _ => said.as_str(),
                };
                acts.extend(words(message, state, ui, look, rect, inside, words_of, mine, segment));
            }
            Piece::Block { segment, .. } => {
                if let Some(Segment::Block { source, finished }) = segments.get(segment) {
                    acts.extend(block_show(
                        message.id, segment, source, *finished, state, look, ui, rect,
                    ));
                }
            }
            Piece::Picture { index, .. } => picture(message, state, ui, look, rect, index),
            Piece::Tool { index, body } => {
                if let Some(tool) = message.tools.get(index) {
                    let _ = body;
                    acts.extend(run_show(&[tool], state, ui, look, rect));
                }
            }
            Piece::Failure { .. } => failure(message, state, ui, look, rect),
            Piece::Queued => queued_note(ui, look, rect, mine),
            Piece::Actions => acts.extend(answer_actions(message, &said, state, ui, look, rect)),
            Piece::Note => note(message, state, ui, look, area, rect),
        }
        pen += height + PIECE_GAP * scale;
    }
    acts
}

/// How long the copy button stays up after the pointer has left the message, in seconds.
///
/// `task-2060`: *"I cannot actually select copy of a message because it goes away as soon as i hover
/// off the message. It should stay visible for 2 seconds so I can actually press it."* The button is
/// drawn *beside* the bubble rather than inside it - that is what keeps a column of answers from
/// being a column of buttons - so the pointer has to leave the message to reach it, and a button that
/// went away on the frame it was left could not be pressed at all.
const COPY_LINGER: f64 = 2.0;

/// The bubble's words: the markdown, the selection over it, and the copy button beside it.
///
/// `rect` is the bubble and `inside` is the room its words get. Split out of [`show`] because the
/// selection, the lingering button and the right click menu each have to know exactly where the
/// letters were drawn, which is one number - `markdown_text::Rendered::centring` - and three copies
/// of it would be three chances to disagree about it.
#[allow(clippy::too_many_arguments)]
fn words(
    message: &Message,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
    inside: Rect,
    said: &str,
    mine: bool,
    segment: usize,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let key = words_key(message.id, segment);
    let code = code_colours(look);
    // **The words are selectable**, which is `task-2060`: a message is text to read, and reading
    // includes taking a copy of a part of it.
    let response = {
        let PaneState { rendered: cache, selection, selecting, menu, .. } = state;
        let made = rendered_in(cache, look, &key, said, inside.width());
        // **Where the letters really start.** A line is taller than its glyphs and all of the extra
        // leading is added below the baseline, so a block drawn at the top of a box padded equally
        // above and below sits high - `task-2060`: *"The text in a message isnt perfectly vertically
        // aligned."* `Rendered::centring` is that difference, halved, and it is read here for the
        // drawing, for the selection and for the pointer, so the three cannot disagree.
        let down = made.centring();
        let place = Placed { sensed: rect, inside, down };
        let id = ui.id().with(("agent-chat-bubble", message.id, segment));
        let mut held =
            Held { selection, selecting, menu, message: message.id, key: key.as_str().into() };
        selectable(ui, id, place, made, look, Some(code), &mut held)
    };
    // The copy button, which is `.messageActions`: it appears under the pointer rather than sitting
    // there, because a column of bubbles each with a permanent button on it is a column of buttons.
    // **And it stays up for [`COPY_LINGER`] after the pointer has left**, so it can be reached.
    let now = ui.input(|input| input.time);
    if response.contains_pointer() {
        state.copy_shown = Some((message.id, now));
    }
    // An answer has its copy button in the row under it, so the hover button is the person's alone.
    let up = mine
        && state.copy_shown.is_some_and(|(id, when)| id == message.id && now - when < COPY_LINGER);
    if up {
        let at = Rect::from_center_size(
            Pos2::new(
                match mine {
                    true => rect.left() - 12.0 * scale,
                    false => rect.right() + 12.0 * scale,
                },
                rect.top() + 12.0 * scale,
            ),
            Vec2::splat(18.0 * scale),
        );
        // The pointer resting on the button keeps it up as surely as the pointer on the message
        // does - otherwise the two seconds would run out under a pointer that had just arrived.
        if unluminous_shell::components::controls::pointer_in(ui)
            .is_some_and(|pointer| at.contains(pointer))
        {
            state.copy_shown = Some((message.id, now));
        }
        if unluminous_shell::components::controls::icon_button_at(
            ui,
            at,
            "Copy message",
            icon::copy,
            scale,
        ) {
            acts.push(Act::Copy(said.to_owned()));
        }
        // An idle window draws twice a second, so without this the button would linger for up to
        // half a second longer than it was asked to. See `app::HEARTBEAT`.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
    }
    acts
}

/// A painter for `rect`, cut to what the scrolling area can actually show.
///
/// `Ui::painter_at` **sets** the clip rectangle rather than intersecting it, so a row scrolled half
/// out of the conversation drew its whole self over whatever was above the scrolling area — the pane's
/// own header, measured on a real window. One function rather than the same intersection in nine
/// places, which is the reason `controls::field_text` exists.
fn painter_in(ui: &egui::Ui, rect: Rect) -> egui::Painter {
    ui.painter_at(rect.intersect(ui.clip_rect()))
}

/// The person's bubble: a raised card, `border-radius: 22px 22px 8px 22px`, drawn with `rux`'s chat
/// values so it is the same surface as every card in the pane.
fn bubble(
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
    message: u64,
    segment: usize,
) {
    kit::layer(state, look, ui, ("bubble", message, segment), rect, kit::SMALL_REACH, |rux| {
        let chat = rux.theme().chat;
        let corners = rux::Corners {
            nw: rux.z(RADIUS),
            ne: rux.z(RADIUS),
            se: rux.z(CORNER),
            sw: rux.z(RADIUS),
        };
        rux.chrome.surface(rect, corners, rux::Fill::gradient(chat.card, rect), chat.raised_sm());
    });
}

/// The round avatar and the agent's name over an answer: a 30 point raised disc with the spark in the
/// agent's colour, and the name at 12.5 points.
fn speaker(state: &mut PaneState, ui: &mut egui::Ui, look: &Look<'_>, rect: Rect, message: u64) {
    let scale = look.scale();
    let disc = Rect::from_min_size(rect.min, Vec2::splat(SPEAKER * scale));
    let agent = look.palette.agent;
    kit::layer(state, look, ui, ("speaker", message), disc, kit::SMALL_REACH, |rux| {
        let chat = rux.theme().chat;
        rux.chrome.surface(
            disc,
            disc.width() / 2.0,
            rux::Fill::gradient(chat.card, disc),
            chat.raised_sm(),
        );
        rux.mark(rux::Mark::new(rux::Icon::Spark, rux.z(14.0)).stroke(2.0), disc.center(), agent);
    });
    let name = match state.speaker.is_empty() {
        true => "agent",
        false => state.speaker.as_str(),
    };
    let painter = painter_in(ui, rect);
    let style = rux::Style::sans(12.5 * scale).semibold();
    let ink = unluminous_shell::theme::rux_theme().ink.i900;
    let galley = rux::text::layout(&painter, style, name, ink);
    rux::text::draw_left_capitals(
        &painter,
        Pos2::new(disc.right() + 10.0 * scale, disc.center().y),
        galley,
        style,
        ink,
    );
}

/// The `<think>` block: the design's thinking pill, standing still because the thinking is over,
/// which opens the reasoning in a well under it.
fn thinking(
    message: &Message,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
    open: bool,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let agent = look.palette.agent;
    let words = match state.speaker.is_empty() {
        true => "How the agent thought it through".to_owned(),
        false => format!("How {} thought it through", state.speaker),
    };
    let label = match open {
        true => "Hide",
        false => "Show",
    };
    let pressed =
        kit::layer(state, look, ui, ("thinking", message.id), rect, kit::SMALL_REACH, |rux| {
            let pill = rux::components::ThinkingPill::new(&words, label, agent).running(false);
            let size = pill.measure(rux);
            let at = Rect::from_min_size(rect.min, Vec2::new(size.x.min(rect.width()), size.y));
            pill.show(rux, at).clicked()
        });
    if pressed {
        acts.push(Act::ToggleThinking(message.id));
    }
    if open {
        let well = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + (THINKING_ROW + 10.0) * scale),
            rect.max,
        );
        kit::layer(state, look, ui, ("thinking-well", message.id), well, 0.0, |rux| {
            rux::components::chat_well(rux, well, rux.z(16.0));
        });
        let body = well.shrink2(Vec2::new(14.0 * scale, 12.0 * scale));
        let key = format!("think-{}", message.id);
        let code = in_a_well(look);
        let PaneState { rendered: cache, selection, selecting, menu, .. } = state;
        let made = rendered_in(cache, look, &key, &message.thinking, body.width());
        let place = Placed { sensed: well, inside: body, down: 0.0 };
        let id = ui.id().with(("agent-chat-thinking-words", message.id));
        let mut held =
            Held { selection, selecting, menu, message: message.id, key: key.as_str().into() };
        selectable(ui, id, place, made, look, Some(code), &mut held);
    }
    acts
}

/// The row under a finished answer: copy it, ask the same question again, and how long the answer
/// took and how many tokens it wrote, which is the design's `2m 41s · 1.2k tokens`.
fn answer_actions(
    message: &Message,
    said: &str,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let side = ACTIONS * scale;
    let copy = Rect::from_min_size(rect.min, Vec2::splat(side));
    let again =
        Rect::from_min_size(Pos2::new(copy.right() + 4.0 * scale, rect.top()), Vec2::splat(side));
    let mirrored = state.mirrored;
    let (copied, rerun) = kit::layer(
        state,
        look,
        ui,
        ("answer-actions", message.id),
        rect,
        kit::SMALL_REACH,
        |rux| {
            use rux::components::{RoundButton, RoundSize};
            let copied = RoundButton::mark(rux::Icon::Copy, 14.0, "Copy answer")
                .size(RoundSize::Small)
                .ghost()
                .show(rux, copy)
                .clicked();
            // Not in a mirror (`task-2261`): asking again would type the question into the agent's terminal a
            // second time, and in a ticket the question before an answer is very often the board's own handoff.
            let rerun = !mirrored
                && RoundButton::mark(rux::Icon::Rerun, 18.0, "Run again")
                    .size(RoundSize::Small)
                    .ghost()
                    .show(rux, again)
                    .clicked();
            (copied, rerun)
        },
    );
    if copied {
        acts.push(Act::Copy(said.to_owned()));
    }
    if rerun {
        acts.push(Act::Rerun(message.id));
    }
    let words = answer_figures(message);
    if !words.is_empty() {
        let painter = painter_in(ui, rect);
        let style = rux::Style::sans(11.0 * scale);
        let ink = unluminous_shell::theme::rux_theme().ink.i400;
        let galley = rux::text::layout(&painter, style, &words, ink);
        rux::text::draw_left_capitals(
            &painter,
            Pos2::new(again.right() + 8.0 * scale, rect.center().y),
            galley,
            style,
            ink,
        );
    }
    acts
}

/// How long an answer took and how many tokens it wrote: `2m 41s · 1.2k tokens`. Either half is left
/// out when the agent did not say it.
pub fn answer_figures(message: &Message) -> String {
    let mut parts = Vec::new();
    if let Some(took_ms) = message.took_ms {
        parts.push(took(took_ms));
    }
    if let Some(tokens) = message.tokens {
        parts.push(match tokens >= 1000 {
            true => format!("{:.1}k tokens", tokens as f64 / 1000.0),
            false => format!("{tokens} tokens"),
        });
    }
    parts.join(" \u{b7} ")
}

/// The note that the agent compacted its context here, centred between the messages in a well.
fn note(
    message: &Message,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
    rect: Rect,
) {
    let before = message.compacted.unwrap_or(0);
    let words = match before {
        0 => "Context compacted".to_owned(),
        _ => format!("Context compacted \u{b7} {} tokens before", compact_count(before)),
    };
    kit::layer(state, look, ui, ("note", message.id), rect, kit::SMALL_REACH, |rux| {
        let pill = rux::components::NotePill::new(&words);
        let size = pill.measure(rux);
        let at = Rect::from_center_size(Pos2::new(area.center().x, rect.center().y), size);
        pill.show(rux, at);
    });
}

/// `41234` as `41k`, `1200000` as `1.2M`.
pub fn compact_count(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1000..=999_999 => format!("{}k", (count as f64 / 1000.0).round()),
        _ => format!("{:.1}M", count as f64 / 1_000_000.0),
    }
}

/// Where a message's picture is cached, by the message and the part.
fn picture_key(message: &Message, index: usize) -> String {
    format!("picture-{}-{index}", message.id)
}

/// How tall a picture is drawn, in unscaled points, at `width` points across.
///
/// **The picture's real height rather than the tallest one may be.** Reserving [`PICTURE`] whatever
/// the picture was left a landscape photograph with a column of empty pane under it, all the way down
/// to the next message. `fit` is the same arithmetic [`picture`] draws with, so the room reserved and
/// the room used are one answer rather than two that can disagree.
fn picture_height(state: &mut PaneState, key: &str, bytes: &[u8], width: f32) -> f32 {
    let size = match state.picture_sizes.get(key) {
        Some(size) => *size,
        None => {
            // A picture that will not even say how big it is shows its name instead, on one row.
            let size =
                unluminous_shell::services::picture::dimensions_of(bytes).unwrap_or((width, 20.0));
            state.picture_sizes.insert(key.to_owned(), size);
            size
        }
    };
    fit(size, width).1
}

/// A picture of `size` fitted into `width` points, never enlarged and never taller than [`PICTURE`].
fn fit(size: (f32, f32), width: f32) -> (f32, f32) {
    let room = (width - 4.0).max(1.0);
    let factor = (room / size.0.max(1.0)).min(PICTURE / size.1.max(1.0)).min(1.0);
    (size.0 * factor, size.1 * factor)
}

/// A picture attached to a message, drawn under its words.
fn picture(
    message: &Message,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
    index: usize,
) {
    let Some(Part::Picture { media, bytes, name }) = message.parts.get(index) else {
        return;
    };
    let key = picture_key(message, index);
    // **Uploaded once and kept**, keyed on the message and the part rather than on the bytes, so a
    // conversation with twenty pictures in it does not decode twenty pictures on every frame. Through
    // `services::picture::upload`, which shrinks to the card's largest texture first — egui *panics*
    // when handed a bigger one, and a four thousand pixel screenshot is an ordinary thing to attach.
    if !state.pictures.contains_key(&key) {
        match unluminous_shell::services::picture::decode_bytes(bytes) {
            Ok(image) => {
                let texture = unluminous_shell::services::picture::upload(
                    ui.ctx(),
                    key.clone(),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                state.pictures.insert(key.clone(), texture);
            }
            Err(_) => {
                // A picture that will not decode shows what it was called, which is the alt text rule
                // the Markdown preview already keeps.
                painter_in(ui, rect).crisp_text(
                    rect.min,
                    egui::Align2::LEFT_TOP,
                    format!("{name} ({media}) could not be drawn"),
                    egui::FontId::proportional(look.font_size * 0.8),
                    look.palette.text_dim,
                );
                return;
            }
        }
    }
    let Some(texture) = state.pictures.get(&key).cloned() else {
        return;
    };
    let scale = look.scale();
    let size = texture.size_vec2();
    let mine = message.role == Role::User;
    let pad = PICTURE_PAD * scale;
    let room = match mine {
        true => rect.width() / scale - PICTURE_PAD * 2.0,
        false => rect.width() / scale,
    };
    // The same arithmetic the row was measured with, so the picture fills the room reserved for it.
    let (wide, tall) = fit((size.x, size.y), room);
    // In the person's bubble with six points round it; under an answer on the pane.
    let drawn = match mine {
        true => Rect::from_min_size(
            Pos2::new(rect.left() + pad, rect.top() + pad),
            Vec2::new(wide, tall) * scale,
        ),
        false => Rect::from_min_size(
            rect.min + Vec2::new(2.0, 4.0) * scale,
            Vec2::new(wide, tall) * scale,
        ),
    };
    let radius = 17.0 * scale;
    kit::layer(state, look, ui, ("picture", message.id, index), drawn, kit::SMALL_REACH, |rux| {
        let chat = rux.theme().chat;
        rux.chrome.surface(drawn, radius, chat.well, chat.carved());
    });
    // **Round corners on the picture itself**, `border-radius: 17px`, through a textured rectangle.
    let tint = Color32::WHITE; // any ground: an image's tint, which leaves it as it is
    let shape = egui::epaint::RectShape::filled(drawn, radius, tint)
        .with_texture(texture.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
    painter_in(ui, rect).add(shape);
}

/// How tall a tool block's open body is.
fn tool_body_height(state: &mut PaneState, look: &Look<'_>, tool: &ToolCall, width: f32) -> f32 {
    let inside = (width - 24.0).max(24.0);
    let mut height = rendered_height(
        state,
        look,
        &format!("tool-args-{}", tool.id),
        &super::tool_view::arguments_markdown(tool),
        inside,
    );
    if let Some(answer) = &tool.answer {
        height += ANSWER_GAP
            + rendered_height(
                state,
                look,
                &format!("tool-answer-{}", tool.id),
                &super::tool_view::answer_markdown(tool, answer),
                inside,
            );
    }
    height + 6.0
}

/// The room between what a call was asked and what it answered, so `Result` reads as the start of a section
/// rather than the next line of the arguments. `task-2336`.
const ANSWER_GAP: f32 = 10.0;

/// The line under a question that is waiting its turn behind an answer.
///
/// A clock and one quiet word, on the side the question is on. It says the thing a person cannot
/// otherwise tell: the message is on the screen, and it has **not** been asked yet. `task-2060`.
fn queued_note(ui: &mut egui::Ui, look: &Look<'_>, rect: Rect, mine: bool) {
    let scale = look.scale();
    let painter = painter_in(ui, rect);
    let font = egui::FontId::proportional(look.font_size * 0.72);
    let tint = look.palette.text_faint;
    let width = painter.layout_no_wrap("Queued".to_owned(), font.clone(), tint).size().x;
    let right = match mine {
        true => rect.right(),
        false => rect.left() + width + 16.0 * scale,
    };
    painter.crisp_text(
        Pos2::new(right - width, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Queued",
        font,
        tint,
    );
    icon::scaled(
        &painter,
        Pos2::new(right - width - 9.0 * scale, rect.center().y),
        tint,
        scale,
        icon::clock,
    );
}

/// A card's header row: as tall as its 34 point status well.
const CARD_HEADER: f32 = 34.0;
/// A card's padding and the gap between its rows: `padding: 12px; gap: 12px`.
const CARD_PAD: f32 = 12.0;
/// One tool's line inside an open run's well.
const TOOL_LINE: f32 = 30.0;
/// The padding inside a card's well: `padding: 12px 14px`.
const WELL_PAD_X: f32 = 14.0;
const WELL_PAD_Y: f32 = 12.0;

/// The key a run of tool calls is opened and shut by: the first call's id, which no other run shares.
pub fn run_key(tools: &[&ToolCall]) -> String {
    tools.first().map(|tool| format!("run-{}", tool.id)).unwrap_or_default()
}

/// What a run's status well says: running while any call is, failed when every call failed, and done.
///
/// `task-2321`: a run of seventeen commands with one that failed is a run that finished, so it is the green
/// tick and the detail line says `1 failed`. A red cross over the whole run said the agent's work had failed,
/// which an agent trying a command and then another is not. A single call that failed is still the cross,
/// because there every call failed.
pub fn run_status(tools: &[&ToolCall]) -> rux::components::Status {
    use rux::components::Status;
    match (tools.iter().any(|tool| tool.is_running()), tools.iter().all(|tool| tool.failed)) {
        (true, _) => Status::Running,
        (false, true) if !tools.is_empty() => Status::Failed,
        (false, _) => Status::Done,
    }
}

/// The line under a finished run's title: the time every call took added up, and how many failed.
///
/// A run whose calls carry no time at all, such as one saved before calls were timed, says only how many
/// failed, or `Done`, rather than `0.0s`.
pub fn run_detail(tools: &[&ToolCall]) -> String {
    let timed: Vec<u64> = tools.iter().filter_map(|tool| tool.took).collect();
    let failed = tools.iter().filter(|tool| tool.failed).count();
    let time = (!timed.is_empty()).then(|| took(timed.iter().sum()));
    let failures = (failed > 0).then(|| format!("{failed} failed"));
    match (time, failures) {
        (Some(time), Some(failures)) => format!("{time} \u{00B7} {failures}"),
        (Some(time), None) => time,
        (None, Some(failures)) => failures,
        (None, None) => "Done".to_owned(),
    }
}

/// How long a call took, the way the design writes it: `0.2s`, `1.4s`, `2m 58s`.
pub fn took(milliseconds: u64) -> String {
    let seconds = milliseconds as f64 / 1000.0;
    match seconds < 60.0 {
        true => format!("{seconds:.1}s"),
        false => {
            let whole = seconds.round() as u64;
            format!("{}m {:02}s", whole / 60, whole % 60)
        }
    }
}

/// A tool's name without the `unluminous_` every one of Unluminous's own commands starts with.
fn tool_name(tool: &ToolCall) -> &str {
    tool.name.trim_start_matches("unluminous_")
}

/// What a call did, in the words a card shows: the command it ran when it ran one, which is what the
/// design's run card names (`cargo build --release`), and otherwise its name and the file or pattern
/// it was about.
pub fn tool_title(tool: &ToolCall) -> String {
    let arguments: serde_json::Value = serde_json::from_str(&tool.arguments).unwrap_or_default();
    let said = |key: &str| arguments[key].as_str().map(str::trim).filter(|one| !one.is_empty());
    if let Some(command) = said("command").or_else(|| said("cmd")) {
        return command.lines().next().unwrap_or(command).to_owned();
    }
    let about = ["file_path", "path", "file", "pattern", "query", "url"].into_iter().find_map(said);
    match about {
        Some(about) => format!("{} {about}", tool_name(tool)),
        None => tool_name(tool).to_owned(),
    }
}

/// Whether a call ran a shell command: its arguments name one.
fn ran_a_command(tool: &ToolCall) -> bool {
    let arguments: serde_json::Value = serde_json::from_str(&tool.arguments).unwrap_or_default();
    arguments["command"].is_string() || arguments["cmd"].is_string()
}

/// The file a call read, when it is a read of one file: Claude Code's `Read`, and the `read` and
/// `view` tools other agents have.
fn file_read(tool: &ToolCall) -> Option<String> {
    let name = tool_name(tool).to_ascii_lowercase();
    if !matches!(name.as_str(), "read" | "read_file" | "view" | "readfile") {
        return None;
    }
    let arguments: serde_json::Value = serde_json::from_str(&tool.arguments).ok()?;
    ["file_path", "path", "file"]
        .into_iter()
        .find_map(|key| arguments[key].as_str().map(str::trim).filter(|one| !one.is_empty()))
        .map(str::to_owned)
}

/// The files a run read, when every call in it finished reading one: the design's `Read 4 files` card,
/// which shows them as chips rather than as a list to open.
fn reads(tools: &[&ToolCall]) -> Option<Vec<String>> {
    if tools.iter().any(|tool| tool.is_running() || tool.failed) {
        return None;
    }
    tools.iter().map(|tool| file_read(tool)).collect()
}

/// The name a chip shows for a path: the file, and its folder when it has one, `theme/icon.rs`.
fn chip_name(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    match parts.as_slice() {
        [.., folder, file] => format!("{folder}/{file}"),
        [file] => (*file).to_owned(),
        [] => path.to_owned(),
    }
}

/// Where each chip of a `Read` card goes, in unscaled points from the top left of the chips: `height:
/// 30px; gap: 8px`, wrapped at `width`. A chip's width is worked out from its letters, the same way
/// for measuring and drawing, so the two agree.
fn chip_places(names: &[String], width: f32) -> Vec<Rect> {
    let mut places = Vec::with_capacity(names.len());
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    for name in names {
        let wide = (name.chars().count() as f32 * 6.4 + 39.0).min(width);
        if x > 0.0 && x + wide > width {
            x = 0.0;
            y += 38.0;
        }
        places.push(Rect::from_min_size(Pos2::new(x, y), Vec2::new(wide, 30.0)));
        x += wide + 8.0;
    }
    places
}

/// How tall a `Read` card's chips are, in unscaled points.
fn chips_height(names: &[String], width: f32) -> f32 {
    chip_places(names, width).last().map_or(0.0, |last| last.bottom())
}

/// Whether one call's arguments and answer are showing: only once somebody has opened it.
///
/// `task-2255`: *"when a tool call is made, it temporarily shows as expanded, then collapses. I want it to remain
/// collapsed unless I manually expand it."* A call used to be open for as long as it was running, so every call
/// opened and then folded shut under the person reading, moving everything below it twice. The status well and
/// the run's own line already say a call is running.
fn tool_open(tool: &ToolCall, state: &PaneState) -> bool {
    state.opened_tools.contains(&tool.id)
}

/// How tall a run's open body is, in unscaled points: the well and what is in it.
fn run_body(tools: &[&ToolCall], state: &mut PaneState, look: &Look<'_>, inside: f32) -> f32 {
    match tools {
        [] => 0.0,
        [only] => tool_body_height(state, look, only, inside) + WELL_PAD_Y * 2.0,
        many => {
            let mut height = WELL_PAD_Y * 2.0;
            for tool in many {
                height += TOOL_LINE;
                if tool_open(tool, state) {
                    height += tool_body_height(state, look, tool, inside) + 4.0;
                }
            }
            height
        }
    }
}

/// Whether a run's body is showing: one call shows its own, several show the list once opened.
fn run_open(tools: &[&ToolCall], state: &PaneState) -> bool {
    match tools {
        [only] => tool_open(only, state),
        many => state.opened_groups.contains(&run_key(many)),
    }
}

/// A summary of what decides a run of tool calls' height, other than its width, and the id the run is
/// remembered under: its first call's. `task-2277`, the same as `agent_chat::said_signature` for a message.
pub fn run_signature(tools: &[&ToolCall], state: &PaneState, look: &Look<'_>) -> (u64, u64) {
    use std::hash::{Hash, Hasher};
    // The key is hashed from the first call's id, which is a string and is hashed once.
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    tools.first().map(|tool| tool.id.as_str()).hash(&mut hasher);
    let key = hasher.finish();
    let mut signature = super::Signature::default();
    signature.add(key);
    signature.add(tools.len() as u64);
    for tool in tools {
        signature.add(tool.arguments.len() as u64);
        signature.add(tool.answer.as_ref().map_or(u64::MAX, |answer| answer.len() as u64));
        signature.add(u64::from(tool.failed) << 1 | u64::from(tool.took.is_some()));
    }
    signature.add(u64::from(run_open(tools, state)));
    signature.add(u64::from(look.scale().to_bits()) << 32 | u64::from(look.font_size.to_bits()));
    (key, signature.finish())
}

/// How tall a run of tool calls is, in points at the size the window is set to.
///
/// `task-2193`: the calls between two things said are one row, so the words an agent said are not pushed
/// off the top of the pane by the list of what it did to find them. Since `task-2235` that row is the
/// design's command card: a status well, what ran and how long it took, and a chevron that shows the
/// calls in a well carved into the card. One call shows its own arguments and answer there; several
/// show one line each, and a line opens to show that call's.
pub fn run_height(tools: &[&ToolCall], state: &mut PaneState, look: &Look<'_>, width: f32) -> f32 {
    let scale = look.scale();
    if tools.is_empty() {
        return 0.0;
    }
    let inside = (width / scale - (CARD_PAD + WELL_PAD_X) * 2.0).max(24.0) * scale;
    let mut height = CARD_PAD * 2.0 + CARD_HEADER;
    if let Some(files) = reads(tools) {
        let names: Vec<String> = files.iter().map(|file| chip_name(file)).collect();
        return (height + CARD_PAD + chips_height(&names, width / scale - CARD_PAD * 2.0 - 4.0))
            * scale;
    }
    if run_open(tools, state) {
        height += CARD_PAD + run_body(tools, state, look, inside);
    }
    height * scale
}

/// Draw a run of tool calls into `rect`, which [`run_height`] measured.
pub fn run_show(
    tools: &[&ToolCall],
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
) -> Vec<Act> {
    use rux::components::{RoundButton, RoundContent, RoundSize, Status, StatusWell};
    let scale = look.scale();
    let mut acts = Vec::new();
    if let Some(files) = reads(tools) {
        return read_card(tools, &files, state, ui, look, rect);
    }
    let open = run_open(tools, state);
    let status = run_status(tools);
    let (title, mono) = match tools {
        [only] => (tool_title(only), true),
        // `Ran 3 commands` when every call ran one, which is the design's word for a shell command.
        many if many.iter().all(|tool| ran_a_command(tool)) => {
            (format!("Ran {} commands", many.len()), false)
        }
        many => (format!("Ran {} tool calls", many.len()), false),
    };
    let detail = match tools.iter().find(|tool| tool.is_running()) {
        Some(tool) => format!("Running {}", tool_name(tool)),
        None => run_detail(tools),
    };
    let pad = CARD_PAD * scale;
    let header = Rect::from_min_size(
        rect.min + Vec2::splat(pad),
        Vec2::new(rect.width() - pad * 2.0, CARD_HEADER * scale),
    );
    let well = Rect::from_min_max(
        Pos2::new(header.left(), header.bottom() + pad),
        Pos2::new(header.right(), rect.bottom() - pad),
    );
    let toggle = Rect::from_center_size(
        Pos2::new(header.right() - 15.0 * scale, header.center().y),
        Vec2::splat(30.0 * scale),
    );
    let lines: Vec<Rect> = match (open, tools) {
        (true, [_, _, ..]) => {
            let mut top = well.top() + WELL_PAD_Y * scale;
            let inside = (well.width() - WELL_PAD_X * 2.0 * scale).max(24.0);
            tools
                .iter()
                .map(|tool| {
                    let line = Rect::from_min_size(
                        Pos2::new(well.left(), top),
                        Vec2::new(well.width(), TOOL_LINE * scale),
                    );
                    top += TOOL_LINE * scale;
                    if tool_open(tool, state) {
                        top += (tool_body_height(state, look, tool, inside) + 4.0) * scale;
                    }
                    line
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let detail_colour = match status {
        Status::Failed => Some(kit::chat().slower),
        _ => None,
    };
    // **The card's own words can be picked** (`task-3297`: *"I need to be able to select and copy all text that shows
    // up in agent chat."*): a drag on the card picks its title, its detail and each call's line, the way a drag on a
    // component's ground picks its lines. Added before the toggle and the lines, which keep their presses; the
    // words an open call said are selectable on their own.
    let pick_key = format!("run-{}", run_key(tools));
    let ground = ui.interact(
        rect,
        ui.id().with(("agent-chat-run-ground", &pick_key)),
        Sense::click_and_drag(),
    );
    {
        let PaneState { picked, selection, selecting, menu, .. } = &mut *state;
        pick_with_the_ground(
            &ground,
            rect,
            NO_MESSAGE,
            &pick_key,
            picked,
            selection,
            selecting,
            menu,
            ui.ctx(),
        );
    }
    let mut runs: Vec<(Rect, String)> = Vec::new();
    let full_title = title.clone();
    let full_detail = detail.clone();
    let (pressed, drawn) =
        kit::layer(state, look, ui, ("run", run_key(tools)), rect, kit::CARD_REACH, |rux| {
            let mut drawn: Vec<(Rect, String)> = Vec::new();
            let chat = rux.theme().chat;
            let theme = rux.theme();
            rux.chrome.surface(
                rect,
                rux.z(22.0),
                rux::Fill::gradient(chat.card, rect),
                chat.raised(),
            );
            let side = rux.z(CARD_HEADER);
            StatusWell::new(status).show(rux, Rect::from_min_size(header.min, Vec2::splat(side)));
            let left = header.left() + side + rux.z(12.0);
            let room = (toggle.left() - rux.z(12.0) - left).max(0.0);
            let title_style = match mono {
                true => rux.zs(rux::Style::mono(12.0)),
                false => rux.zs(rux::Style::sans(12.5)),
            };
            let title = rux.elided(title_style, &title, theme.ink.i900, room);
            let ink = detail_colour.unwrap_or(theme.ink.i400);
            let detail = rux.elided(rux.zs(rux::Style::sans(11.0)), &detail, ink, room);
            let block = title.size().y + rux.z(1.0) + detail.size().y;
            let top = header.center().y - block / 2.0;
            let title_height = title.size().y;
            drawn.push((
                Rect::from_min_size(Pos2::new(left, top), title.size()),
                full_title.clone(),
            ));
            let detail_at = Pos2::new(left, top + title_height + rux.z(1.0));
            drawn.push((Rect::from_min_size(detail_at, detail.size()), full_detail.clone()));
            rux.painter().galley(Pos2::new(left, top), title, theme.ink.i900);
            rux.painter().galley(detail_at, detail, ink);
            let (label, turn) = match open {
                true => ("Hide tool calls", std::f32::consts::PI),
                false => ("Show tool calls", 0.0),
            };
            let mark = rux::Mark::new(rux::Icon::ChevDown, 12.0).stroke(2.0).turn(turn);
            let pressed = RoundButton::new(RoundContent::Mark(mark), label)
                .size(RoundSize::Small)
                .show(rux, toggle)
                .clicked();
            if open {
                rux.chrome.surface(well, rux.z(16.0), chat.well, chat.carved_sm());
            }
            // One line a call in an open run: its state as a mark, its name, and how long it took.
            for (tool, line) in tools.iter().zip(&lines) {
                let (icon, colour) = match (tool.is_running(), tool.failed) {
                    (true, _) => (rux::Icon::Clock, chat.sky),
                    (false, true) => (rux::Icon::Cross, chat.slower),
                    (false, false) => (rux::Icon::Tick, chat.faster),
                };
                let centre = Pos2::new(line.left() + rux.z(WELL_PAD_X + 6.0), line.center().y);
                rux.mark(rux::Mark::new(icon, rux.z(16.0)), centre, colour);
                let time = match tool.took {
                    Some(ms) => took(ms),
                    None if tool.is_running() => "running".to_owned(),
                    None => String::new(),
                };
                let time_words = time.clone();
                let time = rux.text(rux.zs(rux::Style::sans(11.0)), &time, theme.ink.i400);
                let right = line.right() - rux.z(WELL_PAD_X);
                let time_width = time.size().x;
                rux::text::draw_left_centre(
                    rux.painter(),
                    Pos2::new(right - time_width, line.center().y),
                    time,
                    theme.ink.i400,
                );
                let start = centre.x + rux.z(14.0);
                let name = rux.elided(
                    rux.zs(rux::Style::mono(11.5)),
                    &tool_title(tool),
                    theme.ink.i500,
                    (right - time_width - rux.z(10.0) - start).max(0.0),
                );
                let name_rect = Rect::from_center_size(
                    Pos2::new(start + name.size().x / 2.0, line.center().y),
                    name.size(),
                );
                drawn.push((name_rect, tool_title(tool)));
                if !time_words.is_empty() {
                    drawn.push((
                        Rect::from_min_size(
                            Pos2::new(right - time_width, line.center().y - name.size().y / 2.0),
                            Vec2::new(time_width, name.size().y),
                        ),
                        time_words,
                    ));
                }
                rux::text::draw_left_centre(
                    rux.painter(),
                    Pos2::new(start, line.center().y),
                    name,
                    theme.ink.i500,
                );
            }
            (pressed, drawn)
        });
    runs.extend(drawn);
    paint_the_pick(state, ui, &pick_key, rect, &runs);
    if pressed {
        acts.push(match tools {
            [only] => Act::ToggleTool(only.id.clone()),
            many => Act::ToggleGroup(run_key(many)),
        });
    }
    // Each line opens its own call, and what an open call said is drawn over the well with the editor's
    // own markdown renderer, after the decoration so it sits on top.
    for (tool, line) in tools.iter().zip(&lines) {
        let response =
            ui.interact(*line, ui.id().with(("agent-chat-tool", &tool.id)), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("Tool: {}", tool.name),
            )
        });
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            acts.push(Act::ToggleTool(tool.id.clone()));
        }
        if tool_open(tool, state) {
            let body = Rect::from_min_max(
                Pos2::new(line.left() + WELL_PAD_X * scale, line.bottom()),
                Pos2::new(line.right() - WELL_PAD_X * scale, well.bottom()),
            );
            tool_body(tool, state, ui, look, body);
        }
    }
    if open {
        if let [only] = tools {
            let body = well.shrink2(Vec2::new(WELL_PAD_X * scale, WELL_PAD_Y * scale));
            tool_body(only, state, ui, look, body);
        }
    }
    acts
}

/// A run of reads: a card with a done well, `Read 4 files` and how long it took, and a chip for each
/// file that opens it.
fn read_card(
    tools: &[&ToolCall],
    files: &[String],
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let names: Vec<String> = files.iter().map(|file| chip_name(file)).collect();
    let title = match files.len() {
        1 => "Read 1 file".to_owned(),
        count => format!("Read {count} files"),
    };
    let detail = run_detail(tools);
    let pad = CARD_PAD * scale;
    let header = Rect::from_min_size(
        rect.min + Vec2::splat(pad),
        Vec2::new(rect.width() - pad * 2.0, CARD_HEADER * scale),
    );
    let origin = Pos2::new(header.left() + 2.0 * scale, header.bottom() + pad);
    let places = chip_places(&names, rect.width() / scale - CARD_PAD * 2.0 - 4.0);
    // The card's words can be picked by a drag on it, as a run's can (`task-3297`): the heading, then each file.
    let pick_key = format!("reads-{}", run_key(tools));
    let ground = ui.interact(
        rect,
        ui.id().with(("agent-chat-reads-ground", &pick_key)),
        Sense::click_and_drag(),
    );
    {
        let PaneState { picked, selection, selecting, menu, .. } = &mut *state;
        pick_with_the_ground(
            &ground,
            rect,
            NO_MESSAGE,
            &pick_key,
            picked,
            selection,
            selecting,
            menu,
            ui.ctx(),
        );
    }
    let mut runs: Vec<(Rect, String)> = vec![(header, format!("{title}  \u{b7}  {detail}"))];
    for (index, place) in places.iter().enumerate() {
        let chip = Rect::from_min_size(origin + place.min.to_vec2() * scale, place.size() * scale);
        runs.push((chip, files[index].clone()));
    }
    let pressed =
        kit::layer(state, look, ui, ("reads", run_key(tools)), rect, kit::CARD_REACH, |rux| {
            rux::components::chat_card(rux, rect, rux.z(22.0));
            rux::components::card_header(
                rux,
                header,
                rux::components::Lead::Status(rux::components::Status::Done),
                &title,
                &detail,
                None,
            );
            let mut pressed = None;
            for (index, (name, place)) in names.iter().zip(&places).enumerate() {
                let chip =
                    Rect::from_min_size(origin + place.min.to_vec2() * scale, place.size() * scale);
                if rux::components::FileChip::new(name)
                    .label(format!("Open {}", files[index]))
                    .show(rux, chip)
                    .clicked()
                {
                    pressed = Some(index);
                }
            }
            pressed
        });
    paint_the_pick(state, ui, &pick_key, rect, &runs);
    if let Some(index) = pressed {
        acts.push(Act::OpenFile(files[index].clone(), None));
    }
    acts
}

/// What a call was asked and what it answered, laid out by `tool_view`, from the top of `area`. Both can be
/// selected and copied (`task-2375`).
fn tool_body(
    tool: &ToolCall,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    area: Rect,
) {
    let code = in_a_well(look);
    let PaneState { rendered: cache, selection, selecting, menu, .. } = state;
    let arguments = super::tool_view::arguments_markdown(tool);
    let key = format!("tool-args-{}", tool.id);
    let made = rendered_in(cache, look, &key, &arguments, area.width());
    let used = made.height();
    let sensed = Rect::from_min_size(area.min, Vec2::new(area.width(), used));
    let place = Placed { sensed, inside: area, down: 0.0 };
    let id = ui.id().with(("agent-chat-tool-arguments", &tool.id));
    let mut held =
        Held { selection, selecting, menu, message: NO_MESSAGE, key: key.as_str().into() };
    selectable(ui, id, place, made, look, Some(code), &mut held);
    if let Some(answer) = &tool.answer {
        let below =
            Rect::from_min_max(Pos2::new(area.left(), area.top() + used + ANSWER_GAP), area.max);
        let text = super::tool_view::answer_markdown(tool, answer);
        let key = format!("tool-answer-{}", tool.id);
        let made = rendered_in(cache, look, &key, &text, below.width());
        let sensed = Rect::from_min_size(below.min, Vec2::new(below.width(), made.height()));
        let place = Placed { sensed, inside: below, down: 0.0 };
        let id = ui.id().with(("agent-chat-tool-answer", &tool.id));
        let mut held =
            Held { selection, selecting, menu, message: NO_MESSAGE, key: key.as_str().into() };
        selectable(ui, id, place, made, look, Some(code), &mut held);
    }
}

/// The message a block of words is said to be in when it is in no one message, which is a run of tool calls:
/// a run can gather calls from several messages, so its right click menu offers no `Copy Message`.
const NO_MESSAGE: u64 = u64::MAX;

/// An answer that stopped with an error: the design's error card, with the server's own words in its
/// well.
fn failure(
    message: &Message,
    state: &mut PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    rect: Rect,
) {
    let Some(said) = &message.failure else {
        return;
    };
    let scale = look.scale();
    let pad = CARD_PAD * scale;
    let header = Rect::from_min_size(
        rect.min + Vec2::splat(pad),
        Vec2::new(rect.width() - pad * 2.0, CARD_HEADER * scale),
    );
    let well = Rect::from_min_max(
        Pos2::new(header.left(), header.bottom() + pad),
        Pos2::new(header.right(), rect.bottom() - pad),
    );
    let speaker = state.speaker.clone();
    kit::layer(state, look, ui, ("failure", message.id), rect, kit::CARD_REACH, |rux| {
        let chat = rux.theme().chat;
        let theme = rux.theme();
        rux.chrome.surface(rect, rux.z(22.0), rux::Fill::gradient(chat.card, rect), chat.raised());
        let side = rux.z(CARD_HEADER);
        rux::components::StatusWell::new(rux::components::Status::Failed)
            .show(rux, Rect::from_min_size(header.min, Vec2::splat(side)));
        let left = header.left() + side + rux.z(12.0);
        let room = (header.right() - left).max(0.0);
        let title = rux.elided(
            rux.zs(rux::Style::sans(12.5)),
            "The answer stopped with an error",
            theme.ink.i900,
            room,
        );
        let detail = rux.elided(rux.zs(rux::Style::sans(11.0)), &speaker, theme.ink.i400, room);
        let block = title.size().y + rux.z(1.0) + detail.size().y;
        let top = header.center().y - block / 2.0;
        let title_height = title.size().y;
        rux.painter().galley(Pos2::new(left, top), title, theme.ink.i900);
        rux.painter().galley(
            Pos2::new(left, top + title_height + rux.z(1.0)),
            detail,
            theme.ink.i400,
        );
        rux.chrome.surface(well, rux.z(16.0), chat.well, chat.carved_sm());
    });
    let inside = well.shrink2(Vec2::new(WELL_PAD_X * scale, WELL_PAD_Y * scale));
    let key = format!("failure-{}", message.id);
    let code = in_a_well(look);
    let PaneState { rendered: cache, selection, selecting, menu, .. } = state;
    let made = rendered_in(cache, look, &key, said, inside.width());
    let place = Placed { sensed: well, inside, down: 0.0 };
    let id = ui.id().with(("agent-chat-failure-words", message.id));
    let mut held =
        Held { selection, selecting, menu, message: message.id, key: key.as_str().into() };
    selectable(ui, id, place, made, look, Some(code), &mut held);
}

/// The colours markdown is rendered in here.
pub(super) fn colours(look: &Look<'_>) -> unluminous_shell::components::markdown_text::Colors {
    unluminous_shell::components::markdown_text::Colors {
        // Brighter than the dim body text the first version used: in the reference the depth does the
        // separating and the words are the bright thing on the surface.
        text: look.palette.text,
        strong: look.palette.text_strong,
        // **Blue, which is the reference's own `--accent-blue`.** It was the mint `attached` before,
        // which was the most conspicuously wrong colour in the pane: mint means *running* everywhere
        // else here, on a tool block and on the state dot.
        code: look.palette.text_strong,
        link: look.palette.accent,
        quiet: look.palette.text_dim,
        rule: look.palette.divider,
    }
}

/// What a code background is drawn in: a fence's pressed panel and an inline chip.
///
/// Both are colours Unluminous already has. The panel is the well every field in the window is, and the
/// chip is `CODE_CHIP`, which is what the Markdown preview already paints behind inline code.
pub(super) fn code_colours(
    look: &Look<'_>,
) -> unluminous_shell::components::markdown_text::CodeColors {
    unluminous_shell::components::markdown_text::CodeColors {
        panel: look.palette.board_well,
        // No chip behind inline code since `task-2235`: the design sets it in the code font and the
        // strongest ink, on the pane, and nothing else.
        chip: Color32::TRANSPARENT,
        radius: 6,
    }
}

/// The same colours for markdown drawn inside a card's well, where the well is already the panel and a
/// second one inside it would be a box in a box.
fn in_a_well(look: &Look<'_>) -> unluminous_shell::components::markdown_text::CodeColors {
    unluminous_shell::components::markdown_text::CodeColors {
        panel: Color32::TRANSPARENT,
        ..code_colours(look)
    }
}

/// Where a block of rendered words is drawn: the rectangle that takes the pointer, the room the words
/// get inside it, and how far down that room the letters start.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub sensed: Rect,
    pub inside: Rect,
    pub down: f32,
}

/// The pane's selection and right click menu, lent to one block of words, with the message and the key that
/// block is in.
pub(super) struct Held<'a, 'k> {
    pub selection: &'a mut Option<crate::chat::Selected>,
    pub selecting: &'a mut bool,
    pub menu: &'a mut Option<crate::chat::MessageMenu>,
    pub message: u64,
    pub key: std::borrow::Cow<'k, str>,
}

/// Draw a block of rendered words that can be selected and copied, and answer the pointer's response.
///
/// Every block of words in a message goes through this: the answer, the thinking, a tool call's arguments
/// and answer, and the failure (`task-2375`). A press puts the anchor down, a drag extends it, a double and a
/// triple press take the word and the line, and a press with Shift held extends what was selected in the
/// same block, which is [`unluminous_shell::components::text_view::read_pointer`]. The selection is the pane's one
/// [`crate::chat::Selected`], so a copy, the right click menu and `Ctrl`/`Cmd`+`C` work in
/// every block the same way.
pub(super) fn selectable(
    ui: &mut egui::Ui,
    id: egui::Id,
    place: Placed,
    made: &unluminous_shell::components::markdown_text::Rendered,
    look: &Look<'_>,
    code: Option<unluminous_shell::components::markdown_text::CodeColors>,
    held: &mut Held<'_, '_>,
) -> egui::Response {
    use unluminous_shell::components::text_view as editor_view;
    // `click_and_drag` rather than `hover` for the reason the Markdown preview senses both - see
    // `UnluminousApp::show_markdown_preview`.
    let response = ui.interact(place.sensed, id, Sense::click_and_drag());
    let was = held.selection.as_ref().filter(|one| one.key == *held.key).map(|one| one.range);
    let origin = Pos2::new(place.inside.left(), place.inside.top() + place.down);
    let caret = unluminous_core::Selection::caret(0);
    let picked = editor_view::read_pointer(
        &response,
        &made.layout,
        &made.text,
        origin,
        was.unwrap_or(caret),
    );
    // What is painted is the selection this frame's drag made rather than the one it started with,
    // which is `select_in_the_preview`'s own ordering.
    if let Some(selection) = picked.or(was) {
        let colour = unluminous_shell::theme::color::text_selection();
        editor_view::paint_behind(ui, &made.layout, origin, selection.range(), colour, 2.0);
    }
    // `show_with` draws at `area.top() - scroll`, so the centring is a negative scroll: the code
    // panels behind the words move with them rather than being a second answer to one question.
    unluminous_shell::components::markdown_text::show_with(
        ui,
        place.inside,
        made,
        look.renderer,
        -place.down,
        code,
    );
    if let Some(range) = picked {
        *held.selection = Some(crate::chat::Selected {
            message: held.message,
            key: held.key.clone().into_owned(),
            range,
        });
    }
    if response.is_pointer_button_down_on() || response.dragged() {
        *held.selecting = true;
    }
    // The text cursor over the words, **except over a link**, where `show_with` has just set the hand: setting the
    // text cursor afterwards took the hand away, so nothing said a link could be clicked (`task-2263`).
    let over_a_link =
        ui.ctx().output(|output| output.cursor_icon == egui::CursorIcon::PointingHand);
    if response.hovered() && !over_a_link {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    // The right click menu: copy what is selected, copy the whole message, select all of the block. Opened
    // here and drawn by `components::agent_chat::message_menu` once everything else has been, because
    // a popup is a layer of its own and this one is opened from inside a scrolling area. **Not over a link**,
    // where the right click opened the link's own menu (`task-2263`).
    let link_menu =
        unluminous_shell::components::markdown_text::the_link_menu_opened_this_frame(ui.ctx());
    if response.secondary_clicked() && !link_menu {
        // **The window's own points, not the layer's.** A popup is an `egui::Area` and is placed in
        // screen space, so where it opens is asked of the context rather than of this `Ui` — which is
        // exactly the split `controls::field_menu` keeps, and the reason a menu opened inside a chat
        // node on a panned canvas lands under the pointer rather than somewhere else.
        if let Some(at) = ui.ctx().pointer_interact_pos() {
            *held.menu = Some(crate::chat::MessageMenu {
                at,
                message: held.message,
                key: held.key.clone().into_owned(),
            });
        }
    }
    response
}

/// The rendered markdown for `key`, out of the pane's cache, made again only when the source or the width
/// has changed. [`rendered`] for a caller that has the rest of the pane borrowed.
fn rendered_in<'a>(
    cache: &'a mut unluminous_shell::components::markdown_text::Cache,
    look: &Look<'_>,
    key: &str,
    source: &str,
    width: f32,
) -> &'a unluminous_shell::components::markdown_text::Rendered {
    cache.rendered(
        key,
        source,
        look.renderer,
        &look.font_family,
        look.font_size * 0.9,
        colours(look),
        width.max(24.0),
        look.highlighter,
    )
}

/// The rendered markdown for `key`, made again only when the source or the width has changed.
fn rendered<'a>(
    state: &'a mut PaneState,
    look: &Look<'_>,
    key: &str,
    source: &str,
    width: f32,
) -> &'a unluminous_shell::components::markdown_text::Rendered {
    rendered_in(&mut state.rendered, look, key, source, width)
}

/// The same, as a height, which is what the measuring pass wants.
///
/// **In unscaled points**, because that is what a [`Piece`] holds — `Piece::height` adds `PAD_Y` and
/// `TOOL_ROW` to it unscaled and every caller multiplies the total by `Look::scale` afterwards, and
/// `Piece::Picture` already divides by the scale for the same reason. The rendered markdown measures
/// itself in the pixels it will be drawn at, so it was the one quantity going into that arithmetic
/// still scaled, and it was therefore multiplied by the scale a second time. At 16 pt the scale is 1
/// and nothing is wrong; at 41 pt a bubble came out two and a half times too tall.
fn rendered_height(
    state: &mut PaneState,
    look: &Look<'_>,
    key: &str,
    source: &str,
    width: f32,
) -> f32 {
    rendered(state, look, key, source, width).height() / look.scale()
}

/// How wide `text` wants to be, up to `most`.
///
/// egui's own layout rather than `unluminous_core`'s, because this is asked before the markdown has been
/// rendered and the answer only has to be within a point or two — the caller adds slack so the two
/// cannot disagree about where a line wraps.
fn measure(look: &Look<'_>, text: &str, most: f32) -> f32 {
    // The longest line's character count against the font's average advance. Laying a galley out
    // properly needs a context this is not given, and the answer only has to tell a two word question
    // from a paragraph — which is all it decides, because the caller clamps it to the share and adds
    // slack so the two layouts cannot disagree about where a line wraps.
    let longest = text.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f32;
    (longest * look.font_size * 0.48).min(most)
}

/// The key one run of an answer's words is rendered and selected under.
///
/// Segment zero keeps the key every answer had before `task-2211`, so a conversation written then is
/// read back and selected exactly as it was.
pub fn words_key(message: u64, segment: usize) -> String {
    match segment {
        0 => format!("message-{message}"),
        _ => format!("message-{message}-{segment}"),
    }
}

/// The key a component an answer holds is read, remembered and drawn under.
pub fn block_key(message: u64, segment: usize) -> String {
    format!("block-{message}-{segment}")
}

/// An answer's words and components, in the order they were written.
///
/// Only an answer is read for components. A person's own question is shown as they wrote it, so a
/// question that quotes a `ui` fence to ask about it is a question rather than a chart.
pub fn segments_of(message: &Message, text: &str) -> Vec<Segment> {
    match message.role != Role::User && rich::has_blocks(text) {
        true => rich::segments(text),
        false => vec![Segment::Markdown(text.to_owned())],
    }
}

/// The words of an answer and the components in it, as pieces in the order they were written.
#[allow(clippy::too_many_arguments)]
fn said(
    message: &Message,
    text: &str,
    state: &mut PaneState,
    look: &Look<'_>,
    width: f32,
    most: f32,
    smallest: f32,
    mut ui: Option<&mut egui::Ui>,
) -> Vec<Piece> {
    let scale = look.scale();
    let mine = message.role == Role::User;
    let (pad_x, pad) = match mine {
        true => (PAD_X, PAD_Y),
        false => (0.0, 0.0),
    };
    let mut out = Vec::new();
    for (segment, one) in segments_of(message, text).iter().enumerate() {
        match one {
            Segment::Markdown(words) => {
                // The person's bubble is as wide as their words; an answer's words take the row.
                let bubble = match mine {
                    true => {
                        let natural = measure(look, words, most - pad_x * 2.0 * scale)
                            + (pad_x * 2.0 + 8.0) * scale;
                        natural.clamp(smallest.min(most), most).max(smallest.min(most))
                    }
                    false => most,
                };
                let inside = (bubble - pad_x * 2.0 * scale).max(24.0);
                let body =
                    rendered_height(state, look, &words_key(message.id, segment), words, inside);
                out.push(Piece::Words { body, segment, bubble, pad });
            }
            Segment::Block { source, finished } => {
                // Measured with the real fonts when a `Ui` is at hand, which is every frame that draws.
                // A test of the bubbles' arithmetic has none, and a component's height is not its question.
                let height = match ui.as_deref_mut() {
                    Some(ui) => {
                        let wide = width * BLOCK_SHARE;
                        block_height(message.id, segment, source, *finished, state, look, ui, wide)
                            / scale
                    }
                    None => 120.0,
                };
                out.push(Piece::Block { segment, height });
            }
        }
    }
    out
}

/// What one block reads as, read again only when its text has changed.
fn read_cached(
    state: &mut PaneState,
    key: &str,
    source: &str,
    finished: bool,
) -> Result<rich::Component, Vec<rich::Problem>> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    finished.hash(&mut hasher);
    let hash = hasher.finish();
    if let Some((known, read)) = state.parsed.get(key) {
        if *known == hash {
            return read.clone();
        }
    }
    let read = rich::read_block(source, finished);
    state.parsed.insert(key.to_owned(), (hash, read.clone()));
    read
}

/// The `rux` state the components are drawn with, made the first time one is.
///
/// Deterministic for the reason `ModelSelect::new` gives: a screenshot of the pane must be the same
/// picture on every machine.
fn blocks_rux() -> rux::RuxState {
    let theme = unluminous_shell::theme::rux_theme();
    unluminous_shell::theme::rux_state(theme)
}

/// How tall one component is at `width`, in the pixels it will be drawn at.
#[allow(clippy::too_many_arguments)]
fn block_height(
    message: u64,
    segment: usize,
    source: &str,
    finished: bool,
    state: &mut PaneState,
    look: &Look<'_>,
    ui: &mut egui::Ui,
    width: f32,
) -> f32 {
    let key = block_key(message, segment);
    let read = read_cached(state, &key, source, finished);
    // **Measured once for what it is now.** A finished conversation's heights do not change from frame
    // to frame, and measuring lays out every word in every component, so the answer is kept against the
    // text, the width, the zoom and what the component remembers, any of which moving measures again.
    let signature = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        finished.hash(&mut hasher);
        width.to_bits().hash(&mut hasher);
        look.scale().to_bits().hash(&mut hasher);
        let mut remembered: Vec<String> = state
            .blocks
            .iter()
            .filter(|(at, _)| at.starts_with(&key))
            .map(|(at, kept)| format!("{at}{kept:?}"))
            .collect();
        remembered.sort();
        remembered.hash(&mut hasher);
        hasher.finish()
    };
    if let Some((known, height)) = state.heights.get(&key) {
        if *known == signature {
            return *height;
        }
    }
    let height = measure_block(&key, &read, source, state, look, ui, width);
    state.heights.insert(key, (signature, height));
    height
}

/// Lay one component out without drawing it, which is what its height is.
fn measure_block(
    key: &str,
    read: &Result<rich::Component, Vec<rich::Problem>>,
    source: &str,
    state: &mut PaneState,
    look: &Look<'_>,
    ui: &mut egui::Ui,
    width: f32,
) -> f32 {
    let PaneState { blocks_rux: kept, rendered, blocks, scenes, still, .. } = state;
    let rux_state = kept.get_or_insert_with(blocks_rux);
    rux_state.set_zoom(look.scale());
    rux_state.set_still(*still);
    unluminous_shell::theme::in_step(rux_state);
    let chrome = rux::Chrome::recording();
    let scope = ui.id();
    let mut rux = rux::Rux { ui, state: rux_state, chrome: &chrome };
    let mut kit = super::blocks::Kit {
        rux: &mut rux,
        draw: false,
        look,
        rendered,
        states: blocks,
        scenes,
        acts: Vec::new(),
        scope,
        held: None,
        runs: Vec::new(),
    };
    super::blocks::block(&mut kit, read, source, key, Pos2::ZERO, width)
}

/// Draw one component into `rect`, in a `rux` layer of its own, and say what was pressed.
#[allow(clippy::too_many_arguments)]
fn block_show(
    message: u64,
    segment: usize,
    source: &str,
    finished: bool,
    state: &mut PaneState,
    look: &Look<'_>,
    ui: &mut egui::Ui,
    rect: Rect,
) -> Vec<Act> {
    let key = block_key(message, segment);
    let read = read_cached(state, &key, source, finished);
    let PaneState {
        blocks_rux: kept,
        rendered,
        blocks,
        scenes,
        still,
        selection,
        selecting,
        menu,
        picked,
        ..
    } = state;
    let rux_state = kept.get_or_insert_with(blocks_rux);
    rux_state.set_zoom(look.scale());
    rux_state.set_still(*still);
    unluminous_shell::theme::in_step(rux_state);
    // Room round the card for its shadow, which the layer's canvas would otherwise cut off.
    let reach = kit::CARD_REACH * look.scale();
    let scope = ui.id();
    let id = scope.with(("agent-chat-block-layer", &key));
    // A component takes a press over its own rectangle, for the reason `welcome::show` gives: on a
    // canvas a press nothing in a node takes falls through and chooses no node. Added before the
    // component's own controls, so they win the points they are drawn on.
    //
    // **A drag on the ground picks the component's lines** (`task-3233`), so the words of a table, a list of
    // names and values or a row of figures can be selected and copied. Senses a drag as well as a click, and is
    // still added first, so a button, a sort header and the selectable words inside a card keep their points.
    let ground = ui.interact(rect, id.with("ground"), egui::Sense::click_and_drag());
    pick_with_the_ground(
        &ground,
        rect,
        message,
        &key,
        picked,
        selection,
        selecting,
        menu,
        ui.ctx(),
    );
    rux::layer(ui, rux_state, id, rect.expand(reach), |rux| {
        let mut kit = super::blocks::Kit {
            rux,
            draw: true,
            look,
            rendered,
            states: blocks,
            scenes,
            acts: Vec::new(),
            scope,
            held: Some(Held { selection, selecting, menu, message, key: "".into() }),
            runs: Vec::new(),
        };
        super::blocks::block(&mut kit, &read, source, &key, rect.min, rect.width());
        if let Some(one) = picked.as_mut().filter(|one| one.key == key) {
            let lines =
                super::blocks::picked_lines(&kit.runs, rect.min + one.from, rect.min + one.to);
            one.text = super::blocks::picked_text(&kit.runs, &lines);
            // Over the words rather than behind them, because the component's own surfaces are painted in this
            // layer after anything a caller could put underneath, so the colour is the selection's, let through.
            let colour = unluminous_shell::theme::color::text_selection().gamma_multiply(0.55);
            let painter = kit.rux.ui.painter().clone();
            for index in lines {
                painter.rect_filled(kit.runs[index].0.expand(2.0), 3.0, colour);
            }
        }
        kit.acts
    })
}

/// What a press, a drag and a right click on a component's ground do: a drag picks its lines, a right click opens
/// the message's menu about the component (`task-3233`).
#[allow(clippy::too_many_arguments)]
fn pick_with_the_ground(
    ground: &egui::Response,
    rect: Rect,
    message: u64,
    key: &str,
    picked: &mut Option<crate::chat::Picked>,
    selection: &mut Option<crate::chat::Selected>,
    selecting: &mut bool,
    menu: &mut Option<crate::chat::MessageMenu>,
    ctx: &egui::Context,
) {
    let corner = rect.min.to_vec2();
    if ground.drag_started() {
        if let Some(at) = ground.interact_pointer_pos() {
            *selection = None;
            *picked = Some(crate::chat::Picked {
                message,
                key: key.to_owned(),
                from: at.to_vec2() - corner,
                to: at.to_vec2() - corner,
                text: String::new(),
            });
        }
    } else if ground.dragged() {
        if let (Some(at), Some(one)) = (ground.interact_pointer_pos(), picked.as_mut()) {
            if one.key == key {
                one.to = at.to_vec2() - corner;
            }
        }
    }
    // A click on the ground with no drag puts the pick away, the way a click in words puts their selection away.
    if ground.clicked() && picked.as_ref().is_some_and(|one| one.key == key) {
        *picked = None;
    }
    if ground.dragged() {
        *selecting = true;
        ctx.set_cursor_icon(egui::CursorIcon::Text);
    }
    if ground.secondary_clicked() {
        if let Some(at) = ctx.pointer_interact_pos() {
            *menu = Some(crate::chat::MessageMenu { at, message, key: key.to_owned() });
        }
    }
}

/// Work out and paint what a drag picked among `runs`, the words painted in `rect`, when the pick is about `key`.
fn paint_the_pick(
    state: &mut PaneState,
    ui: &egui::Ui,
    key: &str,
    rect: Rect,
    runs: &[(Rect, String)],
) {
    let Some(one) = state.picked.as_mut().filter(|one| one.key == key) else {
        return;
    };
    let lines = super::blocks::picked_lines(runs, rect.min + one.from, rect.min + one.to);
    one.text = super::blocks::picked_text(runs, &lines);
    let colour = unluminous_shell::theme::color::text_selection().gamma_multiply(0.55);
    for index in lines {
        ui.painter().rect_filled(runs[index].0.expand(2.0), 3.0, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The row under an answer: how long it took and what it wrote, each left out when not known.
    #[test]
    fn an_answer_says_how_long_it_took_and_what_it_wrote() {
        let mut answer = Message::new(1, Role::Assistant);
        assert_eq!(answer_figures(&answer), "");
        answer.took_ms = Some(161_000);
        answer.tokens = Some(1_240);
        assert_eq!(answer_figures(&answer), "2m 41s \u{b7} 1.2k tokens");
        answer.took_ms = None;
        answer.tokens = Some(310);
        assert_eq!(answer_figures(&answer), "310 tokens");
        assert_eq!(compact_count(41_234), "41k");
        assert_eq!(compact_count(1_200_000), "1.2M");
    }

    /// `task-2321`: a run with one failed command is done, says how many failed, and adds up every call's time.
    #[test]
    fn a_run_with_a_failed_command_is_done_and_adds_up_its_time() {
        use rux::components::Status;
        let call = |id: &str, failed: bool, took: Option<u64>| {
            let mut call = ToolCall::new(id, "Bash", r#"{"command":"ls"}"#);
            call.answer = Some("...".into());
            call.failed = failed;
            call.took = took;
            call
        };
        let (a, b, c) =
            (call("a", false, Some(1_200)), call("b", true, Some(300)), call("c", false, None));
        let run = [&a, &b, &c];
        assert_eq!(run_status(&run), Status::Done);
        assert_eq!(run_detail(&run), "1.5s \u{00B7} 1 failed");
        assert_eq!(
            run_status(&[&b]),
            Status::Failed,
            "a single call that failed is still a failure"
        );
        assert_eq!(run_detail(&[&c]), "Done", "a run with no times does not say 0.0s");
        let (d, e) = (call("d", true, None), call("e", true, None));
        assert_eq!(run_status(&[&d, &e]), Status::Failed);
        assert_eq!(run_detail(&[&d, &e]), "2 failed");
        let mut running = call("f", false, None);
        running.answer = None;
        assert_eq!(run_status(&[&a, &running]), Status::Running);
    }

    /// A run of reads that all finished is the `Read 4 files` card; anything else in it is not.
    #[test]
    fn a_run_of_reads_is_shown_as_the_files_it_read() {
        let mut read = ToolCall::new("a", "Read", r#"{"file_path":"C:/p/src/theme/icon.rs"}"#);
        read.answer = Some("...".into());
        let mut other = ToolCall::new("b", "Bash", r#"{"command":"cargo test"}"#);
        other.answer = Some("ok".into());
        assert_eq!(reads(&[&read]), Some(vec!["C:/p/src/theme/icon.rs".to_owned()]));
        assert_eq!(reads(&[&read, &other]), None);
        let running = ToolCall::new("c", "Read", r#"{"file_path":"a.rs"}"#);
        assert_eq!(reads(&[&running]), None, "a read still running is not a file read yet");
        assert_eq!(chip_name("C:/p/src/theme/icon.rs"), "theme/icon.rs");
        assert!(ran_a_command(&other) && !ran_a_command(&read));
    }

    /// The chips wrap where measuring said they would, so the card is as tall as what it draws.
    #[test]
    fn the_chips_wrap_inside_their_width() {
        let names: Vec<String> = ["Cargo.toml", "Cargo.lock", "theme/mod.rs", "theme/icon.rs"]
            .map(String::from)
            .to_vec();
        let places = chip_places(&names, 260.0);
        assert!(places.iter().all(|place| place.right() <= 260.0 + 0.01));
        assert!(places
            .windows(2)
            .all(|pair| pair[0].bottom() <= pair[1].top() || pair[0].right() <= pair[1].left()));
        assert_eq!(chips_height(&names, 260.0), places.last().expect("chips").bottom());
    }

    /// `task-2235`: a run card names the command a call ran, which is what the design's card shows.
    #[test]
    fn a_tool_is_named_by_the_command_it_ran() {
        let ran = ToolCall::new("a", "Bash", r#"{"command":"cargo build --release\nmore"}"#);
        assert_eq!(tool_title(&ran), "cargo build --release");
        let read = ToolCall::new("b", "Read", r#"{"file_path":"src/main.rs"}"#);
        assert_eq!(tool_title(&read), "Read src/main.rs");
        let own = ToolCall::new("c", "unluminous_status", "{}");
        assert_eq!(tool_title(&own), "status");
        assert_eq!(took(1400), "1.4s");
        assert_eq!(took(178_000), "2m 58s");
    }

    #[test]
    fn a_bubble_is_as_wide_as_what_is_in_it_up_to_its_share() {
        // A short question drawn at eighty per cent of the pane would not read as a short question,
        // and a long answer has to be allowed the width.
        let settings = crate::chat::testing::look_values();
        let renderer = unluminous_shell::services::text_renderer::TextRenderer::new();
        let look = Look::of(&settings, &renderer);
        let short = measure(&look, "Why?", 400.0);
        let long = measure(&look, &"a word ".repeat(60), 400.0);
        assert!(short < 60.0, "{short}");
        assert_eq!(long, 400.0, "a long line takes the whole share");
    }

    #[test]
    fn a_short_answer_still_has_room_for_its_words_at_a_large_font() {
        // task-1811. The bubble a one-character answer gets is the smallest one allowed, and `show`
        // takes scaled padding back out of it before laying the markdown into what is left. While
        // the smallest was sixty *unscaled* points, that subtraction took more out than there was:
        // at 41 pt the padding is 61 points, `inside` fell to its 24 point floor, and the answer was
        // laid out into less room than one glyph of a 37 pt font needs. The bubble drew; the word in
        // it did not, and neither `agent-chat state` nor `agent-chat last` could see that - both
        // report the answer quite happily. It cost the product video its Agent-Chat beat.
        //
        // Asked of `pieces` rather than of the arithmetic, and at five sizes rather than one,
        // because the whole reason this shipped is that every existing test and all 363 screenshots
        // are taken at 16 pt, where `Look::scale` is 1 and a scaled and an unscaled point are the
        // same thing.
        let renderer = unluminous_shell::services::text_renderer::TextRenderer::new();
        let mut answer = Message::new(1, Role::Assistant);
        answer.parts.push(Part::Text("7".to_string()));

        for font_size in [16.0_f32, 24.0, 34.0, 41.0, 64.0] {
            let mut settings = crate::chat::testing::look_values();
            settings.font_size = font_size;
            let look = Look::of(&settings, &renderer);
            let mut state = PaneState::default();
            let (_, bubble, _, _) = pieces(&answer, &mut state, &look, 900.0, false, true, None);

            // What `show` will lay the words into, computed the way `show` computes it.
            let inside = bubble - PAD_X * 2.0 * look.scale();
            assert!(
                inside > font_size * 0.9,
                "at {font_size} pt the bubble is {bubble} points wide and leaves {inside} inside,                  which is less than one glyph of the {} pt the body is drawn at",
                font_size * 0.9,
            );
        }
    }

    #[test]
    fn a_piece_knows_its_own_height_and_a_collapsed_one_is_just_its_header() {
        assert_eq!(Piece::Tool { index: 0, body: 0.0 }.height(), TOOL_ROW);
        assert_eq!(Piece::Tool { index: 0, body: 30.0 }.height(), TOOL_ROW + 30.0);
        assert_eq!(Piece::Thinking { body: 0.0 }.height(), THINKING_ROW);
        assert_eq!(
            Piece::Words { body: 10.0, segment: 0, bubble: 100.0, pad: PAD_Y }.height(),
            10.0 + PAD_Y * 2.0
        );
        // An answer has no bubble and so no padding (`task-2235`).
        assert_eq!(Piece::Words { body: 10.0, segment: 0, bubble: 100.0, pad: 0.0 }.height(), 10.0);
        assert_eq!(Piece::Speaker.height(), SPEAKER);
        assert_eq!(Piece::Block { segment: 1, height: 42.0 }.height(), 42.0);
    }

    /// `task-2060`: an answer that is JSON is laid out and fenced as JSON so a plugin colours it, and
    /// one that is not is left as it came. `task-2336` moved this into `tool_view`.
    #[test]
    fn a_tools_answer_is_laid_out_as_json_only_when_it_is_json() {
        let tool = ToolCall::new("1", "x", "{}");
        let answer = |text: &str| super::super::tool_view::answer_markdown(&tool, text);
        assert_eq!(answer("  {\"a\":1} "), "**Result**\n\n```json\n{\n  \"a\": 1\n}\n```");
        assert_eq!(answer(" total 12\ndrwx "), "**Result**\n\n```\n total 12\ndrwx\n```");
        assert_eq!(answer("\"ok\""), "**Result**\n\n```\n\"ok\"\n```");
        assert_eq!(super::super::tool_view::laid_out_json("12"), None);
    }

    /// A block of words sits in the middle of the room reserved for it, not at the top of it.
    ///
    /// `task-2060`: *"The text in a message isnt perfectly vertically aligned."* A line is taller
    /// than its glyphs and all of the extra leading is added below the baseline, so a block drawn at
    /// the top of a box padded equally above and below reads as high by half that leading.
    #[test]
    fn a_rendered_block_says_how_far_down_to_draw_it_for_its_letters_to_be_centred() {
        let renderer = unluminous_shell::services::text_renderer::TextRenderer::new();
        let colors = unluminous_shell::components::markdown_text::Colors {
            text: Color32::WHITE,
            strong: Color32::WHITE,
            code: Color32::GREEN,
            link: Color32::BLUE,
            quiet: Color32::GRAY,
            rule: Color32::DARK_GRAY,
        };
        let made = unluminous_shell::components::markdown_text::render(
            "A line of prose.",
            &renderer,
            "sans-serif",
            14.0,
            colors,
            400.0,
            None,
        );
        let (top, bottom) = made.ink();
        assert!(top >= 0.0 && bottom <= made.height(), "the ink is inside the block");
        assert!(bottom < made.height(), "a line is taller than the letters on it");
        assert!(made.centring() > 0.0, "so there is room under them to move into");
        // And never past halfway, which is what the shift is: half the air that was all at the
        // bottom, moved to the top.
        assert!(made.centring() <= (made.height() - bottom), "{}", made.centring());
    }

    /// A queued question is an ordinary bubble with one quiet line under it. `task-2060`.
    #[test]
    fn a_queued_question_carries_one_extra_row_and_nothing_else_moves() {
        let renderer = unluminous_shell::services::text_renderer::TextRenderer::new();
        let settings = crate::chat::testing::look_values();
        let look = Look::of(&settings, &renderer);
        let mut question = Message::new(1, Role::User);
        question.parts.push(Part::Text("Are you there?".to_string()));

        let mut state = PaneState::default();
        let (plain, bubble, _, _) = pieces(&question, &mut state, &look, 400.0, false, true, None);
        let (waiting, waiting_bubble, _, _) =
            pieces(&question, &mut state, &look, 400.0, true, true, None);
        assert_eq!(waiting.len(), plain.len() + 1);
        assert_eq!(waiting.last().copied(), Some(Piece::Queued));
        assert_eq!(bubble, waiting_bubble, "the bubble is the same bubble");
    }
}
