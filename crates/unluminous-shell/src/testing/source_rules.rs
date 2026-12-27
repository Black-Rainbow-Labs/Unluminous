//! Rules about an application's own source that a test reads and enforces.
//!
//! Each function takes the folder to read, so this crate and every application built on it hold their components to
//! the same rules with one line each. They panic with the offending lines.

use std::path::Path;

use egui::Color32;

/// The contrast between two opaque colors, as WCAG 2.2 measures it: 1 for the same color, 21 for black on white.
pub fn contrast(ink: Color32, ground: Color32) -> f32 {
    let channel = |value: u8| {
        let value = value as f32 / 255.0;
        match value <= 0.04045 {
            true => value / 12.92,
            false => ((value + 0.055) / 1.055).powf(2.4),
        }
    };
    let light = |colour: Color32| {
        0.2126 * channel(colour.r()) + 0.7152 * channel(colour.g()) + 0.0722 * channel(colour.b())
    };
    let (one, other) = (light(ink), light(ground));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// **No component names a colour.** `task-1804` §8.1 asked for this test and said why: the
/// palette is closed and the discipline is real -- `theme::color` is the whole list, a theme says
/// what a name *means* and cannot add a forty-first -- but *"none of it is enforced by a test,
/// unlike almost every other invariant in this project"*.
///
/// So this is the enforcement. It reads the source of `components/` and fails on a literal
/// colour: `Color32::from_rgb(0x1A, 0x1F, 0x26)` or `from_rgb(26, 31, 38)`.
///
/// ## What it deliberately allows
///
/// **A conversion of a colour something else already decided.** All 22 raw `from_rgb` calls in
/// `components/` today are `Color32::from_rgb(colour.r, colour.g, colour.b)` -- a syntax token's
/// colour, a terminal palette entry, an epic's colour off the board -- and those are not the
/// thing the rule is about. What the rule forbids is a component *choosing* a colour, and a
/// component cannot choose one it was handed.
///
/// The test is therefore about **literal numbers**, which is exactly what "a hardcoded hex
/// triple" means and is what makes it a rule a reader can check by eye.
///
/// @param source - the crate's `src` folder
/// @param folders - the folders inside it that draw
pub fn assert_no_literal_colours(source: &Path, folders: &[&str]) {
    let mut offenders: Vec<String> = Vec::new();
    for folder in folders {
        for (path, text) in every_source(&source.join(folder)) {
            for (number, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                // Test code at the bottom of a file asserts on numbers, which is what it is for.
                if trimmed.starts_with("#[cfg(test)]") {
                    break;
                }
                // A comment may name a colour -- several explain why one was chosen -- and a
                // comment is not code. `epaint`'s own named constants are not literals either.
                if trimmed.starts_with("//") {
                    continue;
                }
                for call in ["from_rgb", "Color::rgb"] {
                    if let Some(at) = trimmed.find(call) {
                        if writes_a_literal(&trimmed[at..]) {
                            offenders.push(format!(
                                "{folder}/{}:{}: {}",
                                path,
                                number + 1,
                                trimmed
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a component chose a color of its own. The palette is `theme::color` and it is \
         closed -- a color that is not in it goes in `theme/mod.rs`'s `palette!` list with a \
         note saying what it means, so a theme can say what it means too:\n  {}",
        offenders.join("\n  ")
    );
}

/// **No component paints in a white or a black of its own**, which is the other half of the rule
/// above and the half `task-2215` needed.
///
/// `Color32::WHITE` and `from_black_alpha(n)` are not hex triples, so the test above let them
/// through, and they are exactly the colours that assume a dark ground: a white wash for a hover, a
/// black shadow, white words on a control. On a light theme each one is either invisible or wrong.
/// The answer is a role or a derived colour in this file — `hover_wash`, `on_accent`, `scrim`,
/// `control_hover` — which a light theme can answer differently.
///
/// A line may still name one when the colour really is the same on any ground, and it says so with
/// `// any ground:` and the reason, on the line or the line above it: the tint an image is drawn with, which leaves it as it is, or a
/// plate over a photograph. Test code at the bottom of a file is not drawing anything.
pub fn assert_no_white_or_black(folder: &Path) {
    let forbidden = [
        "Color32::WHITE",
        "Color32::BLACK",
        "from_white_alpha(",
        "from_black_alpha(",
        "from_gray(",
    ];
    let mut offenders: Vec<String> = Vec::new();
    for (path, text) in every_source(folder) {
        let lines: Vec<&str> = text.lines().collect();
        for (number, line) in lines.iter().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") {
                break;
            }
            let trimmed = line.trim_start();
            // The marker on the line itself, or on a comment line directly above it, which is
            // where rustfmt puts a comment that will not fit beside the code.
            let above = number.checked_sub(1).map(|at| lines[at].trim_start()).unwrap_or("");
            if trimmed.starts_with("//")
                || line.contains("// any ground:")
                || above.starts_with("// any ground:")
            {
                continue;
            }
            if forbidden.iter().any(|name| line.contains(name)) {
                offenders.push(format!("{}:{}: {}", path, number + 1, trimmed));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a component painted a white or a black that only reads on one kind of ground. Use a role \
         in `theme::color` (`hover_wash`, `on_accent`, `scrim`, `control_hover`), or, if the color \
         really is the same on any ground, end the line with `// any ground:` and the reason:\n  {}",
        offenders.join("\n  ")
    );
}

/// **Every `rux` drawing is put on the active theme first.** A `RuxState` is made once and kept,
/// so a file that opens a `rux` layer without `theme::in_step` draws its controls in whichever
/// theme was active when the state was made — dark controls in a light window. `task-2215`.
pub fn assert_rux_follows_the_theme(source: &Path) {
    let mut offenders: Vec<String> = Vec::new();
    for (path, text) in every_source(source) {
        if path.starts_with("theme/") || path.starts_with("testing/") {
            continue;
        }
        let draws = text.lines().any(|line| {
            let line = line.trim_start();
            !line.starts_with("//")
                && (line.contains("rux::layer(")
                    || (line.contains("Rux {") && !line.contains("state: rux.state")))
        });
        if draws && !text.contains("theme::in_step(") {
            offenders.push(path);
        }
    }
    assert!(
        offenders.is_empty(),
        "these files draw with `rux` and never call `crate::theme::in_step` on the state first, so \
         their controls keep the theme they were made in: {offenders:?}"
    );
}

/// Every tooltip goes through `controls::WithHint::with_hint`. One made with egui's own call is set in the
/// interface's Body size, which can be twice the size of the control it is about. `task-2200`.
pub fn assert_tooltips_are_hints(source: &Path) {
    let mut stack = vec![source.to_path_buf()];
    let mut offenders = Vec::new();
    // Built from two halves so this test's own source is not a match for itself.
    let call = [".on_hover", "_text("].concat();
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).expect("a source folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            for (number, line) in text.lines().enumerate() {
                if line.contains(&call) {
                    offenders.push(format!("{}:{}: {}", path.display(), number + 1, line.trim()));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "a tooltip not set at the hint size:\n{}", offenders.join("\n"));
}

/// Every hint in an empty field goes through `controls::placeholder`, which sets it in the field's own font.
pub fn assert_placeholders_use_the_fields_font(source: &Path) {
    let mut stack = vec![source.to_path_buf()];
    let mut offenders = Vec::new();
    // Built from two halves so this test's own source is not a match for itself, and so is the bare
    // hint in the test above, which is written as a method on a binding for the same reason.
    let call = [".hint", "_text("].concat();
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).expect("a source folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            let mut rest = text.as_str();
            while let Some(at) = rest.find(&call) {
                let after = &rest[at + call.len()..];
                let argument = after.trim_start();
                let through = [
                    "placeholder(",
                    "controls::placeholder(",
                    "crate::components::controls::placeholder(",
                ]
                .iter()
                .any(|start| argument.starts_with(start))
                    || argument.starts_with("\"Add a comment\")");
                if !through {
                    let line = argument.lines().next().unwrap_or("");
                    offenders.push(format!("{}: {line}", path.display()));
                }
                rest = after;
            }
        }
    }
    assert!(offenders.is_empty(), "a hint not set in its field's font:\n{}", offenders.join("\n"));
}

/// Whether a `from_rgb(` call's first value is a literal number rather than something read.
fn writes_a_literal(after: &str) -> bool {
    let Some(open) = after.find('(') else {
        return false;
    };
    let inside = &after[open + 1..];
    let first = inside.trim_start();
    first.starts_with("0x") || first.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Every `.rs` file under `folder`, with its path relative to it.
fn every_source(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(here) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let name = path
                        .strip_prefix(folder)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((name, text));
                }
            }
        }
    }
    assert!(!out.is_empty(), "components/ should hold some source");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    #[test]
    fn this_crates_components_keep_every_rule() {
        assert_no_literal_colours(&source(), &["components"]);
        assert_no_white_or_black(&source().join("components"));
        assert_rux_follows_the_theme(&source());
        assert_tooltips_are_hints(&source());
        assert_placeholders_use_the_fields_font(&source());
    }

    /// And the test's own reading is checked, so it cannot pass by finding nothing.
    #[test]
    fn a_literal_is_told_from_a_colour_that_was_handed_in() {
        assert!(writes_a_literal("from_rgb(0x1A, 0x1F, 0x26)"), "a hex triple is a literal");
        assert!(writes_a_literal("from_rgb(26, 31, 38)"), "and so is a decimal one");
        assert!(writes_a_literal("from_rgb( 0xFF, 0, 0)"), "however it is spaced");
        assert!(
            !writes_a_literal("from_rgb(colour.r, colour.g, colour.b)"),
            "this is a conversion"
        );
        assert!(!writes_a_literal("from_rgb(found.r, found.g, found.b)"));
        assert!(!writes_a_literal("from_rgb(mix(a), mix(b), mix(c))"));
    }
}
