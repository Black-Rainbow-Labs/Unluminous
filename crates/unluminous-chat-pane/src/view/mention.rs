//! The list `@` opens over the prompt.
//!
//! It is shown while the word the caret is in starts with `@` and the host's [`Mentions`] has something for it. `Up` and
//! `Down` move through it, `Enter` and `Tab` take the row, `Escape` puts it away until another `@` is typed, and
//! typing carries on underneath it. Those five keys are taken out of the frame before the prompt reads it, so `Enter`
//! takes a row rather than sending a half typed message.
//!
//! An application that offers nothing never sees it: with no rows there is no list, and no key is taken.

use egui::{Align2, CornerRadius, FontId, Key, Modifiers, Pos2, Rect, Sense, Vec2};

use unluminous_shell::components::controls;
use unluminous_shell::services::pane::Look;

use crate::host::{Mention, Mentions};

/// The most rows drawn at once.
const ROWS: usize = 8;
/// A row, and the widest the list is.
const ROW: f32 = 30.0;
const WIDTH: f32 = 420.0;

/// The list while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct MentionList {
    /// Where the `@` is in the draft, in characters.
    pub at: usize,
    /// Where the caret is, in characters, which is where what is being typed ends.
    pub caret: usize,
    pub rows: Vec<Mention>,
    pub chosen: usize,
}

/// What the prompt remembers about the list between frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MentionState {
    pub open: Option<MentionList>,
    /// The `@` whose list was put away with `Escape`, which stays away until the caret leaves it.
    dismissed: Option<usize>,
}

/// The `@` word the caret is in: where its `@` is and what follows it, or `None`.
///
/// An `@` in the middle of a word is an email address rather than a mention, so it has to be the first thing in the
/// draft or come after a space.
/// @param draft - the prompt
/// @param caret - where the caret is, in characters
pub fn stem_at(draft: &str, caret: usize) -> Option<(usize, String)> {
    let before: Vec<char> = draft.chars().take(caret).collect();
    let at = before.iter().rposition(|letter| *letter == '@')?;
    let typed = &before[at + 1..];
    let starts_a_word = at == 0 || before[at - 1].is_whitespace();
    (starts_a_word && !typed.iter().any(|letter| letter.is_whitespace()))
        .then(|| (at, typed.iter().collect()))
}

/// Put `text` in place of the `@` at `at` and everything from it to `caret`. Answers the draft and where the caret goes.
pub fn put_in(draft: &str, at: usize, caret: usize, text: &str) -> (String, usize) {
    let mut out: String = draft.chars().take(at).collect();
    out.push_str(text);
    out.extend(draft.chars().skip(caret));
    (out, at + text.chars().count())
}

impl MentionState {
    /// Read the caret after the prompt has been drawn, and open, change or close the list.
    /// @param mentions - what there is to offer
    /// @param draft - the prompt
    /// @param caret - the caret, or `None` when the prompt has not got the keyboard
    pub fn follow(&mut self, mentions: &dyn Mentions, draft: &str, caret: Option<usize>) {
        let stem =
            caret.and_then(|caret| stem_at(draft, caret).map(|(at, typed)| (at, caret, typed)));
        let Some((at, caret, typed)) = stem else {
            *self = Self::default();
            return;
        };
        if self.dismissed == Some(at) {
            self.open = None;
            return;
        }
        self.dismissed = None;
        let rows = mentions.matching(&typed);
        if rows.is_empty() {
            self.open = None;
            return;
        }
        // The same rows keep the row somebody moved to. Different ones start again at the best.
        let chosen = match &self.open {
            Some(open) if open.rows == rows => open.chosen,
            _ => 0,
        };
        self.open = Some(MentionList { at, caret, rows, chosen });
    }

    /// Take the list's keys out of the frame. Answers the row that was taken, if one was.
    ///
    /// The modifiers are compared for real: `consume_key` matches a pattern of none against `Shift+Enter` as well,
    /// which is a new line in the prompt.
    pub fn take_the_keys(&mut self, ctx: &egui::Context) -> Option<Mention> {
        let open = self.open.as_mut()?;
        let pressed = ctx.input_mut(|input| {
            let mut pressed = Vec::new();
            input.events.retain(|event| match event {
                egui::Event::Key { key, pressed: true, modifiers, .. }
                    if *modifiers == Modifiers::NONE
                        && matches!(
                            key,
                            Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Tab | Key::Escape
                        ) =>
                {
                    pressed.push(*key);
                    false
                }
                _ => true,
            });
            pressed
        });
        for key in pressed {
            let last = open.rows.len() - 1;
            match key {
                Key::ArrowUp => open.chosen = open.chosen.checked_sub(1).unwrap_or(last),
                Key::ArrowDown => {
                    open.chosen = if open.chosen == last { 0 } else { open.chosen + 1 }
                }
                Key::Escape => {
                    self.dismissed = Some(open.at);
                    self.open = None;
                    return None;
                }
                _ => return open.rows.get(open.chosen).cloned(),
            }
        }
        None
    }
}

/// Keep `Tab` and `Escape` for the list on the next frame. egui reads both before anything is drawn, `Tab` to move the
/// focus on and `Escape` to give it up, and a prompt that has lost the keyboard has lost the list with it.
/// @param prompt - the box the list is over
pub fn hold_the_keys(ctx: &egui::Context, prompt: egui::Id) {
    let every_key = egui::EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ctx.memory_mut(|memory| memory.set_focus_lock_filter(prompt, every_key));
}

/// Draw the open list above the prompt. Answers the row that was pressed.
/// @param well - the prompt, which the list stands on
pub fn show(
    ui: &egui::Ui,
    state: &mut MentionState,
    look: &Look<'_>,
    well: Rect,
) -> Option<Mention> {
    let open = state.open.as_mut()?;
    let scale = look.scale();
    let row = ROW * scale;
    let width = (WIDTH * scale).min(well.width());
    // The rows round the chosen one, when there are more than fit.
    let first = (open.chosen + 1).saturating_sub(ROWS);
    let mut taken = None;
    egui::Area::new(ui.id().with("agent-chat-mentions"))
        .order(egui::Order::Foreground)
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(Pos2::new(well.left(), well.top() - 6.0 * scale))
        .show(ui.ctx(), |ui| {
            controls::menu_frame(ui).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (index, mention) in open.rows.iter().enumerate().skip(first).take(ROWS) {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, row), Sense::click());
                    if response.hovered() && ui.input(|input| input.pointer.is_moving()) {
                        open.chosen = index;
                    }
                    draw_a_row(ui, rect, mention, index == open.chosen, look);
                    response.widget_info(|| {
                        let name = format!("Mention: {}", mention.name);
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            index == open.chosen,
                            name,
                        )
                    });
                    if response.clicked() {
                        taken = Some(mention.clone());
                    }
                }
            });
        });
    taken
}

/// One row: the name, and what it is in the quiet ink, cut to the room it has.
fn draw_a_row(ui: &egui::Ui, rect: Rect, mention: &Mention, chosen: bool, look: &Look<'_>) {
    let painter = ui.painter_at(rect);
    let scale = look.scale();
    if chosen {
        painter.rect_filled(rect, CornerRadius::same(10), controls::accent_wash());
    }
    let left = rect.left() + 10.0 * scale;
    let name = painter.text(
        Pos2::new(left, rect.center().y),
        Align2::LEFT_CENTER,
        format!("@{}", mention.name),
        FontId::proportional(13.0 * scale),
        look.palette.text,
    );
    let room = Rect::from_min_max(
        Pos2::new(name.right() + 12.0 * scale, rect.top()),
        Pos2::new(rect.right() - 10.0 * scale, rect.bottom()),
    );
    if room.width() > 20.0 {
        painter.with_clip_rect(room.intersect(ui.clip_rect())).text(
            Pos2::new(room.left(), room.center().y),
            Align2::LEFT_CENTER,
            &mention.detail,
            FontId::proportional(12.0 * scale),
            look.palette.text_faint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Prompts;

    impl Mentions for Prompts {
        fn matching(&self, typed: &str) -> Vec<Mention> {
            ["details", "detail", "krea2"]
                .into_iter()
                .filter(|name| name.starts_with(typed))
                .map(|name| Mention {
                    name: name.to_owned(),
                    detail: String::new(),
                    text: format!("[{name}]"),
                })
                .collect()
        }
    }

    #[test]
    fn a_mention_starts_a_word_and_ends_at_the_caret() {
        assert_eq!(stem_at("@", 1), Some((0, String::new())));
        assert_eq!(stem_at("use @kr here", 7), Some((4, "kr".to_owned())));
        assert_eq!(stem_at("use @kr here", 12), None, "the caret has left the word");
        assert_eq!(stem_at("me@example.com", 14), None, "an address is not a mention");
        assert_eq!(stem_at("é @k", 4), Some((2, "k".to_owned())), "counted in characters");
        assert_eq!(stem_at("", 0), None);
    }

    #[test]
    fn what_was_typed_is_replaced_and_the_rest_is_kept() {
        let (draft, caret) = put_in("é use @kr here", 6, 9, "a photo");
        assert_eq!(draft, "é use a photo here");
        assert_eq!(caret, 13);
    }

    #[test]
    fn a_list_put_away_stays_away_until_the_caret_leaves_that_word() {
        let mut state = MentionState::default();
        state.follow(&Prompts, "@d", Some(2));
        assert_eq!(state.open.as_ref().map(|open| open.rows.len()), Some(2));
        state.dismissed = Some(0);
        state.follow(&Prompts, "@de", Some(3));
        assert!(state.open.is_none());
        state.follow(&Prompts, "@de @", Some(5));
        assert_eq!(state.open.as_ref().map(|open| open.rows.len()), Some(3));
    }

    #[test]
    fn nothing_to_offer_is_no_list() {
        let mut state = MentionState::default();
        state.follow(&crate::host::Nothing, "@d", Some(2));
        assert!(state.open.is_none());
        state.follow(&Prompts, "@zz", Some(3));
        assert!(state.open.is_none());
        state.follow(&Prompts, "@d", None);
        assert!(state.open.is_none(), "the prompt has not got the keyboard");
    }
}
