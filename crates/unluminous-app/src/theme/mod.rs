//! The theme: the shell's palette, measurements and icons, and what a text editor adds to them.
//!
//! `unluminous_shell::theme` holds the palette and the three built in themes. What is here is the part that needs
//! to know what a language or a file is: the colors of the nine kinds of token, and the mark in front of a file.

use std::path::Path;

use egui::Color32;

use crate::services::plugins::SyntaxTheme;

pub mod icon;

pub use unluminous_shell::theme::*;

/// The key `appearance.theme` holds for [`Theme::unluminous_light`].
pub const LIGHT_KEY: &str = "unluminous/light";

/// The key `appearance.theme` holds for [`Theme::unluminous_glass`].
pub const GLASS_KEY: &str = "unluminous/glass";

/// The colors a theme gives code, over the shell's theme, which carries them without knowing what they are.
pub trait CodeColours {
    /// The nine token colors this theme names, or none, in which case each language plugin's own are used.
    fn syntax(&self) -> Option<SyntaxTheme>;
    /// The same theme naming these token colors.
    fn with_syntax(self, scheme: Option<SyntaxTheme>) -> Self;
}

impl CodeColours for Theme {
    fn syntax(&self) -> Option<SyntaxTheme> {
        match self.extension.get::<SyntaxTheme>() {
            Some(scheme) => Some(scheme.clone()),
            None if self.key == LIGHT_KEY => Some(light_scheme()),
            None => None,
        }
    }

    fn with_syntax(mut self, scheme: Option<SyntaxTheme>) -> Theme {
        self.extension = scheme.map_or_else(Extension::none, Extension::of);
        self
    }
}

/// The built in light theme's colors for code: One Light's scheme.
///
/// Unlike the dark theme it names the nine, because every language plugin carries a scheme written for a dark
/// ground, and a keyword in Dracula's pink on white is barely there. `task-2215`.
fn light_scheme() -> SyntaxTheme {
    use unluminous_core::syntax::Token;
    use unluminous_core::Color;
    let scheme = vec![
        (Token::Keyword, Color::rgb(0xA6, 0x26, 0xA4)),
        (Token::Builtin, Color::rgb(0x01, 0x74, 0xA8)),
        (Token::Function, Color::rgb(0x3A, 0x6C, 0xE0)),
        (Token::Type, Color::rgb(0x98, 0x64, 0x00)),
        (Token::String, Color::rgb(0x2F, 0x7A, 0x2E)),
        (Token::Number, Color::rgb(0x98, 0x68, 0x01)),
        // Darker than One Light's own comment grey: the window lets the desktop or a picture show
        // through, and on the installed window at 76% a comment in One Light's grey was the first
        // thing to lose against a photograph.
        (Token::Comment, Color::rgb(0x6E, 0x73, 0x7D)),
        (Token::Operator, Color::rgb(0x0E, 0x7C, 0x86)),
        (Token::Text, Color::rgb(0x2C, 0x31, 0x3A)),
    ];
    SyntaxTheme::of("Unluminous Light", scheme)
}

/// The nine token colours the active theme names, if it names them.
///
/// Asked at the moment a file is coloured, exactly as `Plugins::renders` is asked before a diagram is
/// drawn, so choosing a theme recolours every open file in the same frame rather than at the next restart.
pub fn syntax() -> Option<SyntaxTheme> {
    with_active(|theme| theme.syntax())
}

/// The colour of the square in front of a file, by what kind of file it is.
///
/// Markdown gets the blue square because Unluminous treats it differently, having a preview for it. Every
/// other kind of text gets the grey one, whether Unluminous knows the extension or not. What the status bar
/// calls the file is decided by `services::file_kind::kind_name`, not here.
pub fn file_marker(path: &Path) -> Color32 {
    if crate::services::file_kind::is_markdown(Some(path)) {
        color::file_markdown()
    } else {
        color::file_text()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unluminous_shell::testing::source_rules;

    /// The light theme's code colours can be read on its editor, at the same 4.5 to 1.
    #[test]
    fn light_code_is_readable_on_the_light_editor() {
        let light = Theme::unluminous_light();
        let scheme = light.syntax().expect("the light theme colors code itself");
        for token in unluminous_core::syntax::Token::ALL {
            let colour = scheme.colour(token).expect("all nine are named");
            let ink = Color32::from_rgb(colour.r, colour.g, colour.b);
            let ratio = source_rules::contrast(ink, light.palette.editor);
            let floor = match token {
                // A comment is the one token every editor deliberately sets quieter than the code.
                unluminous_core::syntax::Token::Comment => 3.0,
                _ => 4.5,
            };
            assert!(ratio >= floor, "{} is {ratio:.2} to 1 on the light editor", token.name());
        }
    }

    /// The source the rules below read: this crate's, and that of the two crates that draw parts of its window.
    /// The first folder of each is where its components are.
    fn sources() -> [(std::path::PathBuf, &'static [&'static str]); 3] {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        [
            (crates.join("unluminous-app/src"), &["components", "app"]),
            (crates.join("unluminous-chat-pane/src"), &["view"]),
            (crates.join("unluminous-webview/src"), &["."]),
        ]
    }

    /// The palette is closed: a component uses a role in `theme::color` and never a color of its own. `app/` as
    /// well as `components/` since `task-2215`, where the Markdown preview's code color was a literal.
    #[test]
    fn no_component_writes_a_colour_of_its_own() {
        for (source, folders) in sources() {
            source_rules::assert_no_literal_colours(&source, folders);
        }
    }

    #[test]
    fn no_component_paints_a_white_or_black_of_its_own() {
        for (source, folders) in sources() {
            source_rules::assert_no_white_or_black(&source.join(folders[0]));
        }
    }

    #[test]
    fn every_rux_drawing_follows_the_theme() {
        for (source, _) in sources() {
            source_rules::assert_rux_follows_the_theme(&source);
        }
    }

    #[test]
    fn every_tooltip_is_set_at_the_hint_size() {
        for (source, _) in sources() {
            source_rules::assert_tooltips_are_hints(&source);
        }
    }

    #[test]
    fn every_placeholder_is_set_in_its_fields_font() {
        for (source, _) in sources() {
            source_rules::assert_placeholders_use_the_fields_font(&source);
        }
    }
}
