//! Who holds the keyboard: egui's text boxes, a modal, or the window's own panes.
//!
//! An application calls [`hold_the_keyboard`] first on every frame. It is what stops `Tab` and the arrow keys walking
//! egui's focus onto a button, and it is what the fields in `components::controls` rely on: a press in a field's
//! padding and a row of its right click menu are both acted on here, on the frame after.

use egui::Rect;

use super::controls::text_box_has_the_keyboard;

/// True while a modal is open, which is what makes a key press the modal's rather than a pane's.
///
/// The other half of the same problem [`text_box_has_the_keyboard`] answers, and it needed its own
/// answer once `task-1682` gave Enter a meaning in every modal: a confirmation, an about box and
/// most of the git dialogs have no field in them, so nothing had the focus and the editing area,
/// the terminal and the explorer all went on reading the frame's keys behind the dialog. `Enter` in
/// the delete confirmation would then have deleted the file **and** opened the row under the
/// explorer's cursor.
///
/// egui's own modal layer is what is asked, rather than a list of Unluminous's dialogs, so a modal added
/// later is covered without being added anywhere. It is the layer as it stood at the **end of the
/// last frame**, which is the honest answer at the point in a frame these three read the keyboard —
/// before anything is drawn, and so before this frame's modal has said it is there.
pub fn a_modal_has_the_keyboard(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.top_modal_layer().is_some())
}

/// The same question, asked by something that is **itself inside a modal**.
///
/// A character grid drawn inside a dialog — the ticket modal's terminal — has to take the keys, and
/// [`a_modal_has_the_keyboard`] said no to it because a modal was open: its own. The layer settles it. Anything
/// outside the top modal still stands aside, which is what keeps the editing area and the terminal tile from
/// reading a key press aimed at a dialog on top of them.
pub fn another_modal_has_the_keyboard(ctx: &egui::Context, mine: egui::LayerId) -> bool {
    ctx.memory(|memory| match memory.top_modal_layer() {
        Some(top) => top != mine,
        None => false,
    })
}

/// The name of the widget that holds egui's keyboard focus while a pane of Unluminous's own is being typed
/// into.
pub const KEYBOARD_HOLDER: &str = "unluminous-keyboard-holder";

/// Keep egui's keyboard focus on a widget of Unluminous's own, so that pressing `Tab` or an arrow key
/// cannot hand the keyboard to a button.
///
/// **This is what a report of Unluminous crashing while somebody typed turned out to be.** egui moves
/// keyboard focus when a bare `Tab` or a bare arrow key is pressed, and it moves it to the next
/// widget that can take focus — every control Unluminous draws with `Sense::click` can. The editing area,
/// the explorer and the terminal are not egui widgets and never held egui's focus, so the focus
/// walked out of the document and onto the first button in the window, which is `Close` in the title
/// bar. A button with the keyboard is pressed by `Space` and by `Enter`. One arrow key and a space
/// therefore closed the window, or minimised it if the focus had reached `Minimise` instead. Nothing
/// panicked and nothing was written down, because the window was asked to close in the ordinary way.
///
/// egui's answer to this is a focused widget that says which keys are its own, which is how a
/// `TextEdit` keeps `Tab` from moving the focus out of a text box. Unluminous has three surfaces that read
/// the keyboard themselves rather than through a widget, so one focusable widget stands for all three:
/// while it holds the focus, `Tab` and the arrows are claimed and egui moves the focus nowhere.
///
/// It senses no clicks, so `Space` and `Enter` cannot press it, and it has no size, so there is
/// nothing to draw and nothing to click on.
///
/// It gives the focus up while a text box or a modal has the keyboard, because there the keys really
/// are the widget's: a `Tab` in the commit message is the box's, and a modal's buttons are the only
/// things a key should reach while it is open. Anything else holding the focus — a button in the
/// toolbar, a row in the explorer, a file tab — is a focus that arrived by wandering, and the holder
/// takes it back on the frame after. That leaves the one frame between the `Tab` that moved the focus
/// and the holder taking it back, and a person's next key press is frames later.
///
/// A click on a text box is never stolen: on the frame it is clicked the holder already has the focus
/// and so asks for nothing, and the box's own request is the one that takes effect.
///
/// @param ui - the window, before anything is drawn in it
/// @param over_a_modal - keep the focus although a modal is open, for a modal that holds an editor of its own
pub fn hold_the_keyboard(ui: &mut egui::Ui, over_a_modal: bool) {
    // A field whose own padding was pressed last frame takes the keyboard now.
    //
    // It cannot be given the keyboard on the frame of the press, and that is egui's rule rather than
    // a choice: egui surrenders a widget's focus when a press lands anywhere that widget is not
    // hovered, and the box inside a field is not hovered when the press was in the margin round it —
    // so a focus handed over at the moment of the press was taken straight back a few lines later,
    // when the box itself was created. `controls::claim_the_field` records the id and this is where
    // it is acted on, because this runs before anything is drawn and is already the one place the
    // window decides who holds the keys. `task-1795`.
    let slot = crate::components::controls::wants_the_keyboard();
    let wanted = ui.ctx().data_mut(|data| {
        let found = data.get_temp::<egui::Id>(slot);
        data.remove::<egui::Id>(slot);
        found
    });
    if let Some(wanted) = wanted {
        ui.memory_mut(|memory| memory.request_focus(wanted));
    }
    // And what a field's right click menu asked for, on the same terms and on the same frame: the box
    // has to hold the keyboard before the event is pushed, or nothing reads it. `task-2009`.
    apply_what_a_fields_menu_asked_for(ui);
    let sent = ui.ctx().data_mut(|data| data.remove_temp::<Vec<egui::Event>>(next_frame_key()));
    if let Some(sent) = sent {
        ui.ctx().input_mut(|input| input.events.extend(sent));
    }
    let id = egui::Id::new(KEYBOARD_HOLDER);
    if text_box_has_the_keyboard(ui.ctx()) || (a_modal_has_the_keyboard(ui.ctx()) && !over_a_modal)
    {
        ui.memory_mut(|memory| memory.surrender_focus(id));
        return;
    }
    let response = ui.interact(Rect::ZERO, id, egui::Sense::focusable_noninteractive());
    if ui.memory(|memory| memory.focused()) != Some(id) {
        response.request_focus();
    }
    // Claimed every frame rather than once: egui only lets a widget claim keys on a frame where it
    // both had the focus last frame and holds it now, so the frame it takes the focus on is a frame it
    // cannot yet claim anything on.
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                // Escape is left alone: it hands the keyboard back, and the focus is taken again on
                // the frame after by the request above.
                escape: false,
            },
        );
    });
}

fn next_frame_key() -> egui::Id {
    egui::Id::new("unluminous-events-on-the-next-frame")
}

/// Send the frame after this one the copy event `Ctrl+C` makes, for words that answer that event rather
/// than a menu entry (`task-2374`). [`hold_the_keyboard`] pushes it, before anything is drawn.
///
/// @param ctx - the window's context
pub fn copy_on_the_next_frame(ctx: &egui::Context) {
    send_on_the_next_frame(ctx, vec![egui::Event::Copy]);
}

/// Send the frame after this one input events a keyboard would have made, for something that reads the
/// events rather than a menu entry: a Word or workbook tab given `Edit -> Paste` from the macOS menu bar,
/// which took `Cmd+V` before the window saw it (`task-2383`). [`hold_the_keyboard`] pushes them, before
/// anything is drawn, after any sent earlier in the same frame.
///
/// @param ctx - the window's context
/// @param events - the events to push, in order
pub fn send_on_the_next_frame(ctx: &egui::Context, events: Vec<egui::Event>) {
    ctx.data_mut(|data| {
        let waiting = data.get_temp_mut_or_default::<Vec<egui::Event>>(next_frame_key());
        waiting.extend(events);
    });
    ctx.request_repaint();
}

/// How long after a menu's paste the keyboard's own release of `V` is taken to belong to that paste.
///
/// A person holds the key for a tenth of a second or so; a second is long enough for a slow press and too
/// short to swallow a second paste anybody meant.
const PASTE_RELEASE_SENT_FOR: std::time::Duration = std::time::Duration::from_secs(1);

fn paste_release_key() -> egui::Id {
    egui::Id::new("unluminous-paste-release-sent")
}

/// Record that a menu's paste has sent the paste chord's key going up itself.
///
/// `task-2592`: *"When I paste an image into agent chat, I'm now seeing 2 thumbnails of the same image."*
/// On macOS `Cmd+V` is the menu bar's key equivalent, so AppKit takes the key going **down** and the menu's
/// paste sends a release of `V` for the chat composer, the report dialog and a plugin tab to see
/// (`task-2277`). The key going **up** is not a key equivalent, so AppKit hands it to the window as well,
/// and every reader of the chord asked for the clipboard's picture twice. [`drop_the_keyboards_paste_release`]
/// takes the keyboard's release out once this has been recorded.
///
/// @param ctx - the window's context
pub fn note_a_paste_release_was_sent(ctx: &egui::Context) {
    let now = std::time::Instant::now();
    ctx.data_mut(|data| data.insert_temp(paste_release_key(), now));
}

/// Take the keyboard's release of the paste chord out of the frame's raw input, when a menu's paste has
/// already sent one in its place. See [`note_a_paste_release_was_sent`].
///
/// Only the first such release is taken, and only within [`PASTE_RELEASE_SENT_FOR`], so a later paste
/// from the keyboard is untouched.
///
/// @param ctx - the window's context
/// @param events - the raw input's events, before egui reads them
pub fn drop_the_keyboards_paste_release(ctx: &egui::Context, events: &mut Vec<egui::Event>) {
    let Some(sent) = ctx.data(|data| data.get_temp::<std::time::Instant>(paste_release_key()))
    else {
        return;
    };
    if sent.elapsed() > PASTE_RELEASE_SENT_FOR {
        ctx.data_mut(|data| data.remove::<std::time::Instant>(paste_release_key()));
        return;
    }
    let releases = |event: &egui::Event| is_a_paste_chord(std::slice::from_ref(event));
    if let Some(at) = events.iter().position(releases) {
        events.remove(at);
        ctx.data_mut(|data| data.remove::<std::time::Instant>(paste_release_key()));
    }
}

/// Turn what a field's right click menu asked for into the event `egui::TextEdit` already answers.
///
/// **Nothing here cuts or pastes any text.** A `TextEdit` that holds the keyboard reads `Event::Copy`,
/// `Event::Cut`, `Event::Paste` and `Cmd/Ctrl+A` for itself, so what the menu asked for is turned into
/// the event a keyboard would have produced — which is why a row and the chord it stands for cannot
/// come to different answers about a selection.
///
/// **The clipboard is read here, because the window owns it.** `components::controls` draws; it does
/// not reach the machine. That is the split `app::plugin_panes` already keeps about a paste, and
/// `arboard` is what `Edit -> Paste` and the picture clipboard already use.
///
/// It runs on the frame **after** the row was pressed, in `hold_the_keyboard`, beside the field that
/// wants the keyboard — see `controls::wants_an_edit`.
fn apply_what_a_fields_menu_asked_for(ui: &mut egui::Ui) {
    use crate::components::controls::{AskedEdit, FieldEdit};
    let slot = crate::components::controls::wants_an_edit();
    let asked = ui.ctx().data_mut(|data| {
        let found = data.get_temp::<AskedEdit>(slot);
        data.remove::<AskedEdit>(slot);
        found
    });
    let Some((id, edit, selected)) = asked else { return };
    ui.memory_mut(|memory| memory.request_focus(id));
    // **What was selected when the menu opened is put back first.** The right click that opened it
    // was a press inside the box, and that moved the caret — so without this, `Copy` would copy
    // nothing and `Cut` would cut nothing. See `controls::FieldMenu`.
    if let Some(range) = selected {
        if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
        }
    }
    let event = match edit {
        FieldEdit::Cut => egui::Event::Cut,
        FieldEdit::Copy => egui::Event::Copy,
        FieldEdit::SelectAll => egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        // Nothing on the clipboard is not a failure: it is what a paste into an empty clipboard does
        // everywhere, and a message about it would be a message about nothing.
        FieldEdit::Paste => {
            // **And the paste chord's key going back up, which is how a picture is pasted.** `task-2277`: *"In
            // agent chat, I can't CMD+V to paste an image into the prompt input."* On macOS `Cmd+V` is the menu
            // bar's key equivalent, so AppKit gives it to the menu and the window sees no key at all, while the
            // chat composer and the report dialog take a picture off the clipboard when they see `V` released
            // with the command key held (see `agent_chat::is_a_paste_chord`). So the menu's paste carries that
            // release too. A clipboard holding only a picture has no text, and the release is all there is.
            let released = egui::Event::Key {
                key: egui::Key::V,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            };
            let text = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
            ui.ctx().input_mut(|input| {
                if let Ok(text) = text {
                    input.events.push(egui::Event::Paste(text));
                }
                input.events.push(released);
            });
            note_a_paste_release_was_sent(ui.ctx());
            return;
        }
    };
    ui.ctx().input_mut(|input| input.events.push(event));
}

/// Make a press anywhere outside a focused text box take the keyboard from it (`task-2374`).
///
/// egui's default is to let go of a text box's focus on a *click* elsewhere, and a drag is not a click. So
/// a person who had typed in the chat's prompt box and then dragged over words in an answer, the preview or
/// a ticket's comments still had the prompt box holding the keyboard, and `Ctrl`/`Cmd`+`C` copied the
/// prompt box's empty selection instead of the words just selected: *"I continue having issues selecting
/// partial text in the UI and being able to use common keyboard shortcuts like cmd + c."* Every program on
/// the desktop moves the keyboard on the press, and so does this window now. Asked every frame and set only
/// when it differs, because it is one comparison.
///
/// @param ctx - the window's context
pub fn let_a_press_elsewhere_take_the_focus(ctx: &egui::Context) {
    let on = egui::SurrenderFocusOn::Presses;
    if ctx.options(|options| options.input_options.surrender_focus_on != on) {
        ctx.options_mut(|options| options.input_options.surrender_focus_on = on);
    }
}

/// Whether this frame's events carry the paste chord as a window can actually see it: `V` going back **up**.
///
/// `egui-winit` takes the key going down for itself, reads the clipboard's text, and pushes nothing when there is
/// none, so a clipboard holding only a picture reports the chord no other way.
///
/// Its own function so a test can hold the two event shapes side by side: the one that was being
/// watched for and never arrives, and the one that does.
pub fn is_a_paste_chord(events: &[egui::Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key { key: egui::Key::V, pressed: false, modifiers, .. }
                if modifiers.command
        )
    })
}
