//! The composer: the pill of tools, what has been used, the attachments and the prompt.
//!
//! `ChatComposer.module.css`, `ChatComposerToolbar.module.css`, `ChatTool.module.css` and
//! `PromptInput.module.css` are what this is measured against. The pill is a **pressed** well holding
//! round buttons that are flat until they are switched on, at which point each is **raised** and
//! wears its own accent — which is `ChatTool`'s whole design, and the reason a toolbar of six reads
//! as a row of states rather than as a row of buttons.
//!
//! ## The send button is the stop button
//!
//! While an answer is arriving there is nothing to send and something to stop, so the one disc at the
//! end of the prompt is whichever applies. That is `PromptInput`'s own `onStopButtonPress`, and it is
//! Unluminous's rule about a control that cannot apply being absent rather than present and refusing.
//!
//! ## No token count under the prompt
//!
//! A row of the tokens in and out stood under the composer until `task-2193`: *"The in/out is not
//! needed."* How much of the context is used is in the Chat settings the gear opens since `task-2235`,
//! as a ring that draws a share only when the agent said how large its context is. `plugins view
//! agent-chat` still answers the counts, for whoever is counting.
//!
//! ## One carved prompt box, with send on its right (`task-2235`)
//!
//! The Agent-Chat design's prompt is one well carved into the pane, `border-radius: 30px; padding: 8px
//! 8px 8px 20px`, with the round 44 point send button, the paper airplane on the action's gradient,
//! centred on its right. While an answer arrives the same place holds stop, a coral square on a raised
//! card. Nothing else is in the box: no attach button, no file chip and no model dropdown. A picture
//! still goes up by dropping or pasting it, and the model is chosen in the Chat settings the gear opens.
//!
//! ## The microphone is inside the left end of the well (`task-2290`)
//!
//! *"We want to add a small microphone button to our agent chat input prompt on the inside left of it."* A 30
//! point round button, flat until it is pressed, carved in while dictation is filling this prompt, with a ring
//! that follows how loud the microphone is. The words start after it. Pressing it runs `voice dictate` through
//! `UnluminousApp::run_cli`, the same command an agent runs, and the window hands the words back through
//! `UiProvider::dictation`. It is drawn in a mirror too, because the words go into the same draft.
//!
//! ## The words start at the top of the well
//!
//! `task-2193`: *"The prompt input is not formatting well when I add new lines. It has a giant space above
//! the text as I enter new lines. It should vertically align at the top."* The box was handed a strip one
//! line tall centred in the well, and a box with four lines in it laid out around that strip — so the well
//! grew downwards while the words grew both ways. The first line now sits where a one line prompt has it,
//! and every line after it goes below, so the field grows the way a page does.

use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};

use unluminous_shell::services::vello_canvas::{Fill, Lift};
use unluminous_shell::theme::icon;

use super::{kit, Act};
use crate::chat::Parts;
use unluminous_shell::components::controls::{self, TextBoxes};
use unluminous_shell::services::pane::Look;

/// Put a mention in the draft in place of the `@` word, with the caret after it, and close the list.
fn put_a_mention_in(
    parts: &mut Parts<'_>,
    ctx: &egui::Context,
    prompt: egui::Id,
    taken: &crate::host::Mention,
) {
    let Some(open) = parts.state.mention.open.take() else { return };
    let (draft, caret) = super::mention::put_in(parts.draft, open.at, open.caret, &taken.text);
    *parts.draft = draft;
    if let Some(mut text) = egui::TextEdit::load_state(ctx, prompt) {
        let caret = egui::text::CCursor::new(caret);
        text.cursor.set_char_range(Some(egui::text::CCursorRange::one(caret)));
        text.store(ctx, prompt);
    }
    ctx.request_repaint();
}

/// A thumbnail of an attached picture, and the row it sits in.
const THUMB: f32 = 38.0;
/// The prompt well when there is one line in it, and the most it grows to.
///
/// **Forty-eight**, which leaves eight points above and below the send disc. It was sixty-eight, after
/// the reference's forty-two read as cramped beside a thirty-two point disc, and `task-2200` reported the
/// sixty-eight as *"too much padding on the prompt input"*: one line of text sat in a well three lines
/// tall.
///
/// **Sixty** since `task-2235`: the 44 point send button and eight points above and below it.
const PROMPT: f32 = 60.0;
const PROMPT_ROWS: usize = 6;
/// The round send button at the end of the prompt: 44 points.
const SEND: f32 = 44.0;
/// How far the disc's edge is from the well's right edge. The well's corners are eighteen points round,
/// so at five the disc sat against the curve; `task-2200` reported it as too close to the right.
///
/// Eight since `task-2235`, which is the design's `padding-right: 8px`.
const SEND_INSET: f32 = 8.0;
/// Between the composer's rows.
const GAP: f32 = 8.0;
/// The microphone button inside the left of the well: 30 points, the size of the gear.
const MIC: f32 = 30.0;
/// From the well's left edge to the microphone, which puts the button's middle where a one line pill's
/// curve is centred.
const MIC_INSET: f32 = 15.0;

/// How tall the composer is, which the pane measures back from its own bottom.
pub fn height(parts: &Parts<'_>, look: &Look<'_>, width: f32) -> f32 {
    let scale = look.scale();
    let mut total = prompt_height(parts, look, width);
    if !parts.attachments.is_empty() {
        total += THUMB + GAP * 0.5;
    }
    total * scale
}

/// How tall the prompt well is, in unscaled points: one line, grown by one line for each line typed.
///
/// A line is as tall as the last frame measured it, so the well grows by exactly what the box inside it
/// grows by and there is no slack to collect above or below the words.
fn prompt_height(parts: &Parts<'_>, look: &Look<'_>, width: f32) -> f32 {
    let per_line = match parts.state.prompt_row > 0.0 {
        true => parts.state.prompt_row / look.scale(),
        false => look.font_size * 0.9 * 1.3 / look.scale(),
    };
    let lines =
        prompt_lines(parts.draft, look, width).max(parts.state.prompt_lines).clamp(1, PROMPT_ROWS);
    PROMPT + (lines.saturating_sub(1) as f32) * per_line
}

/// What the field says while it is empty, in whichever form fits on one line.
///
/// `long_is` is how wide [`LONG_HINT`] really lays out at the size it will be drawn — measured by the
/// caller, which has the fonts, so this is arithmetic a test can check with no window.
///
/// **The placeholder names the two ways a picture goes up**, because the button that used to do it is
/// gone: `task-1848` asked for it to go and for drag and drop and paste to be the routes, and a control
/// removed with nothing said in its place is a feature nobody finds. It says it only while nothing is
/// attached, so it is a hint rather than a label.
///
/// **And only where there is room for it.** A hint too wide for its field wraps, and a box that grows to
/// hold three wrapped lines is taller than the well measured for one — so at a chat node's smallest size
/// the last line of it was drawn below the node's own bottom edge. `task-1914`'s sweep found that. Where
/// the long form does not fit, the short one is the whole of what somebody needs.
fn hint(long_is: f32, width: f32, nothing_attached: bool) -> &'static str {
    if !nothing_attached {
        return SHORT_HINT;
    }
    match long_is <= width - 8.0 {
        true => LONG_HINT,
        false => SHORT_HINT,
    }
}

/// The long form, which names the two ways a picture goes up.
const LONG_HINT: &str = "Ask about this workspace, or drop or paste a picture";
/// The short form, for a field the long one would wrap in.
const SHORT_HINT: &str = "Ask about this workspace";
/// What a mirror's empty field says: its words are typed into the agent's own terminal (`task-2261`), and a picture
/// goes as the path of a file holding it (`task-3233`).
const MIRROR_HINT: &str = "Message the agent working this ticket, or paste a picture";
/// A mirror's short form, for a field [`MIRROR_HINT`] would wrap in (`task-3237`): the side pane holding a ticket is
/// narrower than the ticket modal, and a hint that wraps is drawn against the top of its box rather than centred.
const MIRROR_SHORT_HINT: &str = "Message the agent working this ticket";

/// What a mirror's empty field says: [`MIRROR_HINT`] where it fits on one line, measured as [`hint`] measures, and
/// [`MIRROR_SHORT_HINT`] where it would wrap.
fn mirror_hint(long_is: f32, width: f32) -> &'static str {
    match long_is <= width - 8.0 {
        true => MIRROR_HINT,
        false => MIRROR_SHORT_HINT,
    }
}

/// How many lines the draft takes at roughly the width of the field.
///
/// **One reckoning, read twice**, and that is what makes the box sit in the middle of its well. The
/// well is measured from this by [`prompt_height`], and the box inside it is asked for exactly this
/// many rows by [`prompt`], so `Ui::put` centres a box that is the height of the text it holds.
///
/// Two answers to it is what `task-1914` reported as *"the placeholder text isn't vertically
/// centered"*: the box used to be asked for however many rows happened to **fit** in the well, which
/// at the well's own one-line height is two — and egui lays text out at the top of the box it is
/// given, so an empty field drew its hint against its top edge with a row of nothing under it.
///
/// It counts a wrap at roughly the width of the field rather than laying the text out, because the
/// well's height has to be known before anything is drawn. `PROMPT_ROWS` is where it stops growing.
fn prompt_lines(draft: &str, look: &Look<'_>, width: f32) -> usize {
    let across = ((width - SEND - 40.0) / (look.font_size * 0.48)).max(8.0);
    // `split` rather than `lines`, because `lines` does not count the empty line after a final line
    // break — and that empty line is exactly where the caret is the moment `Shift+Enter` is pressed.
    draft
        .split('\n')
        .map(|line| ((line.chars().count() as f32 / across).ceil() as usize).max(1))
        .sum::<usize>()
        .clamp(1, PROMPT_ROWS)
}

/// Draw the composer and say what was pressed.
pub fn show(mut parts: Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let mut pen = area.top();

    // **There is no pill of round buttons above the prompt any more.** It held the switch that offers
    // Unluminous's own commands to a model behind an address, and a lit picture icon while one was
    // attached. `task-2219` reported it as vestigial: the switch is on `Settings -> Agent-Chat`, which is
    // where every other setting of the pane is, and an attached picture already shows as a thumbnail with
    // its own cross on the strip below.

    if !parts.attachments.is_empty() {
        acts.extend(thumbnails(
            &mut parts,
            ui,
            look,
            Rect::from_min_size(
                Pos2::new(area.left(), pen),
                Vec2::new(area.width(), THUMB * scale),
            ),
        ));
        pen += (THUMB + GAP * 0.5) * scale;
    }

    let well = Rect::from_min_max(Pos2::new(area.left(), pen), area.max);
    acts.extend(prompt(parts, ui, look, well));
    acts
}

/// The pictures waiting to go up, each with a cross that takes it off again.
fn thumbnails(parts: &mut Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    let mut left = area.left() + 2.0 * scale;
    // Copied out so the pictures can be uploaded into the state while the list is walked; both are
    // borrows of different fields, which is what makes this legal at all.
    let attachments: &[crate::chat::Attachment] = parts.attachments;
    for attachment in attachments {
        let at = Rect::from_min_size(Pos2::new(left, area.top()), Vec2::splat(THUMB * scale));
        if at.right() > area.right() {
            break;
        }
        let key = format!("attachment-{}", attachment.id);
        if !parts.state.pictures.contains_key(&key) {
            if let Ok(image) = unluminous_shell::services::picture::decode_bytes(&attachment.bytes)
            {
                let texture = unluminous_shell::services::picture::upload(
                    ui.ctx(),
                    key.clone(),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                parts.state.pictures.insert(key.clone(), texture);
            }
        }
        if look.chrome.is_recording() {
            look.chrome.raised(at, 8.0 * scale, Fill::Solid(look.palette.board_well), Lift::Small);
        } else {
            ui.painter().rect_filled(
                at,
                CornerRadius::same((8.0 * scale) as u8),
                look.palette.board_well,
            );
        }
        match parts.state.pictures.get(&key) {
            Some(texture) => {
                ui.painter_at(area).image(
                    texture.id(),
                    at.shrink(2.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE, // any ground: an image's tint, which leaves it as it is
                );
            }
            // A picture that will not decode still says it is attached, because it will still be
            // sent — the server is the one that decides whether it can read it.
            None => icon::scaled(
                &ui.painter_at(area),
                at.center(),
                look.palette.text_dim,
                scale,
                icon::image,
            ),
        }
        let cross = Rect::from_center_size(
            Pos2::new(at.right() - 2.0 * scale, at.top() + 2.0 * scale),
            Vec2::splat(14.0 * scale),
        );
        if unluminous_shell::components::controls::icon_button_at(
            ui,
            cross,
            &format!("Take off {}", attachment.name),
            icon::cross,
            scale,
        ) {
            acts.push(Act::Detach(attachment.id));
        }
        left += (THUMB + 6.0) * scale;
    }
    acts
}

/// The prompt well: the field, and the disc that sends or stops.
fn prompt(mut parts: Parts<'_>, ui: &mut egui::Ui, look: &Look<'_>, area: Rect) -> Vec<Act> {
    let scale = look.scale();
    let mut acts = Vec::new();
    // **Carved into the pane**, `--in`: the field somebody types into is the one thing pressed
    // furthest into it. `border-radius: 30px`, so one line is a pill.
    let radius = (area.height() / 2.0).min(30.0 * scale);
    kit::layer(parts.state, look, ui, "prompt-well", area, 0.0, |rux| {
        let chat = rux.theme().chat;
        rux.chrome.surface(area, radius, chat.well, chat.carved());
    });
    let busy = parts.session.is_busy();
    let ready_to_send = !parts.draft.trim().is_empty() || !parts.attachments.is_empty();
    // **Centred on the bottom line of the well.** `task-2060`: *"The send button is not vertically
    // alighned (its a bit too low)."* It was five points off the bottom of a sixty-eight point well,
    // which puts a thirty-two point disc thirteen points below the middle. With one line typed the
    // bottom line is the whole well, so the disc is in its middle; with more, the words grow down from
    // the top and the disc stays beside the last of them, which is where a person finishing a message
    // is looking.
    let middle = area.bottom() - PROMPT * scale / 2.0;
    let disc = Rect::from_center_size(
        Pos2::new(area.right() - (SEND / 2.0 + SEND_INSET) * scale, middle),
        Vec2::splat(SEND * scale),
    );
    // **While an answer is arriving there are two things to do, so there are two discs.** Stopping
    // is the red one at the end, where the one disc has always been; sending is a second one beside
    // it, and it appears only when there is something to send — which is what makes a queued
    // question reachable with the pointer as well as with `Enter`. `task-2060`.
    let second = busy && ready_to_send;
    let send_disc = match second {
        true => Rect::from_center_size(
            Pos2::new(disc.center().x - (SEND + 6.0) * scale, middle),
            Vec2::splat(SEND * scale),
        ),
        false => disc,
    };
    let mic = Rect::from_center_size(
        Pos2::new(area.left() + (MIC_INSET + MIC / 2.0) * scale, middle),
        Vec2::splat(MIC * scale),
    );
    // **`voice.button` off removes the microphone** (`task-2290`), and the words start where they did before it.
    let with_mic = parts.state.voice.button;
    let words_left = match with_mic {
        true => mic.right() + 6.0 * scale,
        false => area.left() + 20.0 * scale,
    };
    let field = Rect::from_min_max(
        Pos2::new(words_left, area.top() + 6.0 * scale),
        Pos2::new(send_disc.left() - 8.0 * scale, area.bottom() - 6.0 * scale),
    );
    if with_mic && microphone(parts.state, ui, look, mic) {
        acts.push(Act::Dictate);
    }

    parts.state.prompt_focused = false;
    // `claude is answering…` while an answer arrives, which is the design's prompt in that state.
    let answering = match parts.state.speaker.is_empty() {
        true => "The agent is answering\u{2026}".to_owned(),
        false => format!("{} is answering\u{2026}", parts.state.speaker),
    };
    if field.width() > 30.0 {
        // As many rows as there is text, so the box is the height of what is in it and `Ui::put`
        // centres it in the well. See [`prompt_lines`].
        let rows = prompt_lines(parts.draft, look, area.width());
        // How wide the long hint really is, measured rather than guessed at. See [`hint`].
        let (measured, mirror_measured) = ui.ctx().fonts_mut(|fonts| {
            let font = egui::FontId::proportional(look.font_size * 0.9);
            let mut width_of = |words: &str| {
                fonts.layout_no_wrap(words.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x
            };
            (width_of(LONG_HINT), width_of(MIRROR_HINT))
        });
        let prompt_id = ui.id().with("agent-chat-prompt");
        // **The strip is measured at the size the box really sets its text in** — `task-2004`. The
        // pair without `_at` measures a single row at a fraction of the field's own height, and this
        // well is as tall as the draft in it, so it would have asked for letters half the height of a
        // four line message.
        let prompt_font = egui::FontId::proportional(look.font_size * 0.9);
        // **The box starts where a one line prompt's line is and grows downwards** — see the module
        // comment. The first line is centred in the well's first `PROMPT` points, and the box is laid
        // out top down inside the rest, so a second line goes under the first rather than pushing it up.
        let row = ui.ctx().fonts_mut(|fonts| fonts.row_height(&prompt_font));
        parts.state.prompt_row = row;
        let descender_room = (prompt_font.size * 0.3).ceil().min(i8::MAX as f32);
        let first = area.top() + ((PROMPT * scale - row) / 2.0).max(4.0 * scale);
        let words = Rect::from_min_max(
            Pos2::new(field.left(), first),
            Pos2::new(field.right(), field.bottom().max(first + row)),
        );
        unluminous_shell::components::controls::claim_the_field(
            ui,
            field,
            prompt_id,
            "Prompt field",
        );
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(words)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        // **The text box is cut to the field and scrolls inside it** (`task-2200`: *"prompt input text can
        // escape out of the input field ... even the cursor blinker and new lines are escaping"*). The well
        // stops growing at `PROMPT_ROWS` lines, and the box inside it went on growing past that and past any
        // line the wrap estimate missed, drawing its words and its caret below the well and over the pane's
        // edge. In a scrolling area as tall as the field, a long draft scrolls and egui keeps the caret in view.
        inside.set_clip_rect(field.intersect(ui.clip_rect()));
        // The `@` list takes its keys before the box reads the frame, and only while the box has the keyboard.
        if ui.memory(|memory| memory.has_focus(prompt_id)) {
            if let Some(taken) = parts.state.mention.take_the_keys(ui.ctx()) {
                put_a_mention_in(&mut parts, ui.ctx(), prompt_id, &taken);
            }
        }
        let response = egui::ScrollArea::vertical()
            .id_salt("agent-chat-prompt-scroll")
            .max_height(words.height())
            .auto_shrink([false, true])
            .show(&mut inside, |inside| {
                inside.text_box(
                    egui::TextEdit::multiline(parts.draft)
                        .id(prompt_id)
                        // **Room under the last line for its descenders** (`task-2392`: the bottom of a `g` was
                        // cut off). `theme::centred_in_its_row` moves the interface face's ink down inside its
                        // row so capitals are centred, which puts a descender below the row, and the scrolling
                        // area is cut to the box. egui ignores `TextEdit::margin` once a frame is given, so the
                        // room is the frame's.
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                            bottom: descender_room as i8,
                            ..Default::default()
                        }))
                        // **The placeholder names the two ways a picture goes up**, because the button that used
                        // to do it is gone: `task-1848` asked for it to go and for drag and drop and paste to be
                        // the routes. A control removed with nothing said in its place is a feature nobody finds.
                        // It says it only while nothing is attached, so it is a hint rather than a label.
                        .hint_text(controls::placeholder(
                            match (busy, parts.mirror.is_some()) {
                                (true, _) => answering.as_str(),
                                // A mirror's words go to an agent in a terminal.
                                (false, true) => mirror_hint(mirror_measured, field.width()),
                                (false, false) => {
                                    hint(measured, field.width(), parts.attachments.is_empty())
                                }
                            },
                            &prompt_font,
                            look.palette.text_faint,
                        ))
                        .desired_width(field.width())
                        .desired_rows(rows)
                        .font(prompt_font.clone())
                        .text_color(look.palette.text),
                )
            })
            .inner;
        // How many lines the box really took, for the next frame's well. See `PaneState::prompt_lines`.
        parts.state.prompt_lines =
            (((response.rect.height() - descender_room) / row.max(1.0)).round() as usize).max(1);
        // Named, because every control in Unluminous has a plain name and a test finds one by it. Its hint
        // text is not a name: it is what the field says when it is empty.
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Message"));
        // A component's `fill` put words here for somebody to finish, so the caret goes where they are.
        // On the frame after the press, which is the frame a text box can keep the focus it is given.
        if std::mem::take(&mut parts.state.focus_the_prompt) {
            response.request_focus();
        }
        // Dictated words leave the caret after them, so the next key a person presses carries on from the
        // end of what was said. See `PaneState::caret_to_the_end`.
        if std::mem::take(&mut parts.state.caret_to_the_end) {
            if let Some(mut text) = egui::TextEdit::load_state(ui.ctx(), prompt_id) {
                let end = egui::text::CCursor::new(parts.draft.chars().count());
                text.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                text.store(ui.ctx(), prompt_id);
            }
        }
        // Recorded so the paste knows whose key press it is reading — see `PaneState::prompt_focused`.
        //
        // Asked of egui's memory rather than of `Response::has_focus`, which also asks whether the operating
        // system has given this window the keyboard. A paste that reaches this pane is already in this window,
        // and a window driven from the command line in the background is still pasted into (`task-2277`).
        parts.state.prompt_focused = ui.memory(|memory| memory.has_focus(prompt_id));
        let caret = parts
            .state
            .prompt_focused
            .then(|| egui::TextEdit::load_state(ui.ctx(), prompt_id))
            .flatten()
            .and_then(|text| text.cursor.char_range())
            .map(|range| range.primary.index.0);
        parts.state.mention.follow(parts.mentions, parts.draft, caret);
        if let Some(taken) = super::mention::show(ui, &mut parts.state.mention, look, area) {
            put_a_mention_in(&mut parts, ui.ctx(), prompt_id, &taken);
            response.request_focus();
        }
        if parts.state.mention.open.is_some() {
            super::mention::hold_the_keys(ui.ctx(), prompt_id);
        }
        // **Enter sends and Shift+Enter is a new line**, which is what the page this copies does and
        // what everybody expects of a chat.
        //
        // The modifiers are compared **for real** rather than through `consume_key`, which matches by
        // `Modifiers::matches_logically`: that only asks whether the modifiers the *pattern* names are
        // held, so a pattern of `NONE` takes `Shift+Enter` too — the trap `task-1678` recorded and
        // `task-1682` recorded again. And on Windows `Ctrl+Enter` arrives with **both** `ctrl` and
        // `command` set, which `is_none` excludes and an equality test against `Modifiers::NONE` would
        // not.
        //
        // The field has already put a new line in the draft by the time this runs, because `TextEdit`
        // reads the frame's events first. That costs nothing: `AgentChat::send` trims the end of what
        // it is given, so the line break the field added never reaches the message.
        //
        // **It sends while an answer is arriving too**, because there it queues rather than being
        // refused — see `AgentChat::send`. A chord that worked while the pane was idle and silently
        // did nothing while it was busy would be the one moment somebody most wants to add a
        // sentence. `task-2060`.
        if response.has_focus() {
            let send =
                ui.input(|input| input.key_pressed(egui::Key::Enter) && input.modifiers.is_none());
            if send {
                acts.push(Act::Send);
            }
        }
    }

    // The round button at the end of the prompt: stop while an answer is arriving, send otherwise, and
    // both while an answer is arriving and something has been typed, because then there really are two
    // things to do and the send one queues.
    //
    // **Send is there with nothing typed, at 0.4**, which is the design's disabled look: a button that
    // vanished as the field emptied would make the field jump about while somebody was typing in it.
    let (stopped, sent) =
        kit::layer(parts.state, look, ui, "prompt-buttons", area, kit::SMALL_REACH, |rux| {
            let stopped = busy
                && rux::components::RoundButton::stop("Stop answering").show(rux, disc).clicked();
            let sent = (!busy || second)
                && rux::components::RoundButton::send("Send")
                    .enabled(ready_to_send)
                    .show(rux, send_disc)
                    .clicked();
            (stopped, sent)
        });
    if stopped {
        acts.push(Act::Stop);
    }
    if sent {
        acts.push(Act::Send);
    }
    acts
}

/// The microphone button: flat at rest, carved in while dictating here, a ring that follows the level, and a
/// warning colour when the microphone is refused. Answers whether it was pressed.
/// @param state - the pane's state, which holds what the window said about the voice
/// @param ui - the pane
/// @param look - the pane's look
/// @param mic - where the button goes
fn microphone(
    state: &mut crate::chat::PaneState,
    ui: &mut egui::Ui,
    look: &Look<'_>,
    mic: Rect,
) -> bool {
    let scale = look.scale();
    let voice = state.voice.clone();
    let response = ui.interact(mic, ui.id().with("agent-chat-microphone"), egui::Sense::click());
    let hovered = response.hovered();
    kit::layer(state, look, ui, "prompt-microphone", mic, kit::SMALL_REACH, |rux| {
        let chat = rux.theme().chat;
        let radius = mic.width() / 2.0;
        if voice.dictating {
            rux.chrome.surface(mic, radius, chat.well, chat.carved_sm());
        } else if hovered {
            let wash = rux.theme().interaction.hover;
            rux.wash(mic, radius, wash);
        }
    });
    let ink = match (&voice.refused, voice.dictating, hovered) {
        (Some(_), _, _) => look.palette.text_faint,
        (None, true, _) => look.palette.accent,
        (None, false, true) => look.palette.text,
        (None, false, false) => look.palette.text_dim,
    };
    let painter = ui.painter_at(mic.expand(4.0 * scale));
    if voice.dictating {
        // The ring follows the microphone's level, so somebody speaking can see they are heard.
        let strength = (0.35 + voice.level * 6.0).min(1.0);
        painter.circle_stroke(
            mic.center(),
            mic.width() / 2.0 + 1.5 * scale,
            egui::Stroke::new(1.5 * scale, look.palette.accent.gamma_multiply(strength)),
        );
    }
    icon::scaled(&painter, mic.center(), ink, scale, icon::microphone);
    let hint = match (&voice.refused, voice.dictating) {
        (Some(why), _) => format!("The microphone cannot be used: {why}"),
        (None, true) => "Stop dictating".to_owned(),
        (None, false) => "Dictate: speak and the words fill the prompt".to_owned(),
    };
    use unluminous_shell::components::controls::WithHint;
    let response = response.with_hint(hint);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, voice.dictating, "Dictate")
    });
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `task-2193`: a line break typed at the end of the draft is a line the caret is on, so the well grows
    /// for it at once rather than on the first letter typed after it.
    #[test]
    fn a_line_break_at_the_end_of_the_draft_is_a_line() {
        let renderer = unluminous_shell::services::text_renderer::TextRenderer::new();
        let look = Look::of(&crate::chat::testing::look_values(), &renderer);
        assert_eq!(prompt_lines("one line", &look, 600.0), 1);
        assert_eq!(prompt_lines("one line\n", &look, 600.0), 2);
        assert_eq!(prompt_lines("one\ntwo\nthree", &look, 600.0), 3);
    }

    /// A hint too wide for its field is the short one, because a hint that wraps grows the box past the
    /// well measured for it — which at a chat node's smallest size drew its last line below the node.
    #[test]
    fn the_hint_is_the_long_one_only_where_it_fits_on_one_line() {
        assert_eq!(hint(300.0, 420.0, true), LONG_HINT, "there is room for the long form");
        assert_eq!(hint(300.0, 240.0, true), SHORT_HINT, "and there is not");
        // Exactly at the edge counts as fitting, and eight points inside it does not.
        assert_eq!(hint(300.0, 308.0, true), LONG_HINT);
        assert_eq!(hint(300.0, 307.0, true), SHORT_HINT);
        // With something attached it is a hint rather than a label, so it never names the picture.
        assert_eq!(hint(300.0, 900.0, false), SHORT_HINT);
        // A mirror's hint drops its picture clause the same way (`task-3237`).
        assert_eq!(mirror_hint(300.0, 420.0), MIRROR_HINT);
        assert_eq!(mirror_hint(300.0, 240.0), MIRROR_SHORT_HINT);
    }
}
