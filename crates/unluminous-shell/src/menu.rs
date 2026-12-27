//! What a menu holds: its entries, the action each one asks for, and the keyboard shortcut beside it.
//!
//! An application's menus are a list of [`Menu`]s over an action type of its own. The bar in the window, the right
//! click menus and the bar along the top of the screen on macOS are all drawn from that list, so an entry is added
//! in one place.

/// A keyboard shortcut, held as egui's own key and modifiers so that matching a key press is a
/// comparison rather than a translation.
///
/// `command` is the Apple key on macOS and the control key on Windows, which is what egui reports for a
/// shortcut on either platform, and what a person means by the modifier a menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: egui::Key,
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    /// The control key itself, as distinct from `command`. Only the terminal uses it, for Control and
    /// backtick, because that is the shortcut every editor with a terminal uses.
    pub ctrl: bool,
}

impl Shortcut {
    /// The command key and a key, which is nearly every shortcut Unluminous has.
    pub const fn command(key: egui::Key) -> Self {
        Self { key, command: true, shift: false, alt: false, ctrl: false }
    }

    pub const fn command_shift(key: egui::Key) -> Self {
        Self { key, command: true, shift: true, alt: false, ctrl: false }
    }

    pub const fn control(key: egui::Key) -> Self {
        Self { key, command: false, shift: false, alt: false, ctrl: true }
    }

    pub const fn control_shift(key: egui::Key) -> Self {
        Self { key, command: false, shift: true, alt: false, ctrl: true }
    }

    /// A key with no modifier at all.
    ///
    /// One entry uses it — `Delete` in the explorer's menu — and it is marked as not coming from
    /// the keyboard, because a bare key that the menu watcher fired would delete a file every time
    /// somebody pressed Delete while typing.
    pub const fn plain(key: egui::Key) -> Self {
        Self { key, command: false, shift: false, alt: false, ctrl: false }
    }

    /// True when this key press is this shortcut, and not a longer one that happens to include it.
    ///
    /// The two platforms have to be told apart, because they do not agree about what the control key
    /// is. On macOS the Apple key and the control key are two keys, and egui reports the Apple key as
    /// both `command` and `mac_cmd` while leaving `ctrl` alone, so the two can be compared
    /// separately. Everywhere else they are **one key**: egui sets `command` equal to `ctrl`, so a
    /// press of control satisfies a shortcut asking for either, and a shortcut asking for both would
    /// be asking for the same key twice.
    ///
    /// Comparing all four fields on both platforms, which this used to do, meant that on Windows
    /// every shortcut in the bar was unreachable: `Ctrl+S` arrives with `command` and `ctrl` both
    /// set, so `Save`, which asks for `command` and not `ctrl`, never matched. The tests did not
    /// catch it because they built a modifier set with `command` set and `ctrl` clear, which is a
    /// combination Windows never produces. They now build the set the platform really sends.
    pub fn matches(&self, key: egui::Key, modifiers: &egui::Modifiers) -> bool {
        // `+` and `=` are one key on nearly every layout, and `+` is the shifted one, so a shortcut
        // asking for plus accepts either and does not care whether shift is held: what a person
        // means by "control and plus" is that key, however their keyboard happens to label it. The
        // numeric keypad sends plus with no shift at all, which is the same key press again. Every
        // other shortcut still compares shift exactly, which is what keeps `Cmd+S` and `Cmd+Shift+S`
        // apart.
        if self.key == egui::Key::Plus {
            if !matches!(key, egui::Key::Plus | egui::Key::Equals) || modifiers.alt != self.alt {
                return false;
            }
        } else if (self.key != key && !(self.shift && shifted_spelling(self.key) == Some(key)))
            || modifiers.shift != self.shift
            || modifiers.alt != self.alt
        {
            return false;
        }
        if cfg!(target_os = "macos") {
            // On macOS `ctrl` is the Control key alone, so a chord holding Cmd and Control both is both.
            // `task-2601`: this read `ctrl && !mac_cmd`, which no Cmd+Ctrl press could ever match, so
            // Termoil's `Cmd+Ctrl+Z` (zoom) and `Cmd+Ctrl` with an arrow (move a divider) did nothing.
            modifiers.command == self.command && modifiers.ctrl == self.ctrl
        } else {
            // Either flag counts as the control key being held. The platform sets both, and
            // `egui::Modifiers::COMMAND` — which is what a test presses — sets only `command`.
            let control = modifiers.ctrl || modifiers.command;
            control == (self.command || self.ctrl)
        }
    }

    /// The one spelling of this chord that two chords matching the same key press share. `task-2286`.
    ///
    /// Off macOS the control key is one key, so `ctrl` is folded into `command`; `Equals` is folded into
    /// `Plus` because [`Shortcut::matches`] accepts either; and the shifted spellings of `/` and `\` are
    /// folded into the keys themselves. `services::keymap` compares chords through this, which is how a chord
    /// recorded as `Ctrl+Questionmark` is found to be the `Ctrl+Shift+/` another entry already has.
    pub fn normalised_for(&self, mac: bool) -> Shortcut {
        let mut chord = *self;
        if !mac && chord.ctrl {
            chord.ctrl = false;
            chord.command = true;
        }
        chord.key = match chord.key {
            egui::Key::Equals => egui::Key::Plus,
            egui::Key::Questionmark => egui::Key::Slash,
            egui::Key::Pipe => egui::Key::Backslash,
            other => other,
        };
        if chord.key == egui::Key::Plus {
            chord.shift = false;
        }
        chord
    }

    /// What a menu shows to the right of the entry, spelled out in words.
    ///
    /// Words rather than the Apple symbols: the command symbol at U+2318 is in egui's fonts but the shift
    /// symbol at U+21E7 is not, and it came out as an empty box. Mixing one symbol with one word reads
    /// worse than spelling both, and words work on either platform.
    pub fn label(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.command {
            parts.push(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" });
        }
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push(if cfg!(target_os = "macos") { "Option" } else { "Alt" });
        }
        if self.shift {
            parts.push("Shift");
        }
        let key = key_name(self.key);
        parts.push(key);
        parts.join("+")
    }
}

/// What a punctuation key is called once shift is held. `task-1922` WP4.
///
/// Measured rather than assumed: `egui_winit` builds its key from `logical_key.or(physical_key)`,
/// the **logical** one first, so on a keyboard where shift and `/` produce `?` the frame carries
/// `Key::Questionmark` and never `Key::Slash`. Without this, `Cmd+Shift+/` — the block comment
/// chord — and `Cmd+Shift+\` — go to matching bracket — could not be pressed at all on a US layout,
/// and would have looked like a chord that simply did nothing.
///
/// It is only consulted when the shortcut itself asks for shift, so nothing unshifted changes, and
/// the shift flag is still compared exactly afterwards — which is what keeps `Cmd+/` and
/// `Cmd+Shift+/` two different chords.
fn shifted_spelling(key: egui::Key) -> Option<egui::Key> {
    Some(match key {
        egui::Key::Slash => egui::Key::Questionmark,
        egui::Key::Backslash => egui::Key::Pipe,
        _ => return None,
    })
}

/// The name of a key as a menu spells it.
pub fn key_name(key: egui::Key) -> &'static str {
    match key {
        egui::Key::Comma => ",",
        // The full stop beside it, spelled the same way, or one menu would read `Ctrl+Shift+,` and
        // the row under it `Ctrl+Shift+Period`. egui's own name for it is the word.
        egui::Key::Period => ".",
        egui::Key::Backtick => "`",
        // `Navigate Back` and `Navigate Forward` (`task-2063`), which read `Ctrl+OpenBracket` in a menu
        // two rows above `Ctrl+,`.
        egui::Key::OpenBracket => "[",
        egui::Key::CloseBracket => "]",
        egui::Key::Num0 => "0",
        egui::Key::Num1 => "1",
        egui::Key::Num2 => "2",
        egui::Key::Num3 => "3",
        other => other.name(),
    }
}

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry<A> {
    /// Something to do, with the shortcut a menu shows next to it.
    Item {
        name: String,
        action: A,
        shortcut: Option<Shortcut>,
        /// False when it cannot be done just now, such as undo with nothing to undo. The row is drawn
        /// dimmed and takes no clicks.
        enabled: bool,
        /// True when it is switched on, such as the view mode that is showing.
        checked: bool,
        /// False when the shortcut belongs to something else and this menu must not watch the keyboard
        /// for it.
        ///
        /// Cut, copy and paste are the only ones. Inside the window they are delivered by egui as
        /// clipboard events rather than as key presses, because that is how the platform hands over the
        /// clipboard, so watching for the key press as well would do the work twice.
        keyboard: bool,
    },
    /// A line between two groups.
    Separator,
    /// A menu inside a menu, which is what Recent Projects is.
    Submenu { name: String, entries: Vec<Entry<A>> },
}

impl<A> Entry<A> {
    pub fn item(name: &str, action: A) -> Self {
        Entry::Item {
            name: name.to_owned(),
            action,
            shortcut: None,
            enabled: true,
            checked: false,
            keyboard: true,
        }
    }

    pub fn with_shortcut(name: &str, action: A, shortcut: Shortcut) -> Self {
        match Entry::item(name, action) {
            Entry::Item { name, action, enabled, checked, keyboard, .. } => {
                Entry::Item { name, action, shortcut: Some(shortcut), enabled, checked, keyboard }
            }
            other => other,
        }
    }

    pub fn enabled(self, yes: bool) -> Self {
        match self {
            Entry::Item { name, action, shortcut, checked, keyboard, .. } => {
                Entry::Item { name, action, shortcut, enabled: yes, checked, keyboard }
            }
            other => other,
        }
    }

    pub fn checked(self, yes: bool) -> Self {
        match self {
            Entry::Item { name, action, shortcut, enabled, keyboard, .. } => {
                Entry::Item { name, action, shortcut, enabled, checked: yes, keyboard }
            }
            other => other,
        }
    }

    /// Mark an entry whose shortcut is delivered another way, so the keyboard watcher leaves it alone.
    pub fn not_from_the_keyboard(self) -> Self {
        match self {
            Entry::Item { name, action, shortcut, enabled, checked, .. } => {
                Entry::Item { name, action, shortcut, enabled, checked, keyboard: false }
            }
            other => other,
        }
    }
}

/// One menu in the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<A> {
    pub name: String,
    pub entries: Vec<Entry<A>>,
}
