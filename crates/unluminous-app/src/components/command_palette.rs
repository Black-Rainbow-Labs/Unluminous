//! `Find Action`: the shell's command palette over this window's own menu entries.

use crate::app::actions::Action;
use unluminous_shell::components::command_palette as palette;

pub use unluminous_shell::components::command_palette::{rank, rows, show, Words};

/// One menu entry the palette can offer.
pub type Command = palette::Command<Action>;
/// One row of the list: a command and how well it matched.
pub type Match = palette::Match<Action>;
/// What has been typed into the palette and which row is chosen.
pub type CommandPalette = palette::CommandPalette<Action>;
/// What the palette asked for this frame.
pub type PaletteOutcome = palette::PaletteOutcome<Action>;

#[cfg(test)]
mod tests {
    use super::*;

    fn command(label: &str, menu: &str, enabled: bool) -> Command {
        Command {
            name: label.to_lowercase().replace(' ', "-"),
            label: label.to_owned(),
            menu: menu.to_owned(),
            shortcut: String::new(),
            enabled,
            checked: false,
            action: Action::About,
        }
    }

    fn labels(rows: &[Match]) -> Vec<String> {
        rows.iter().map(|row| row.command.label.clone()).collect()
    }

    #[test]
    fn an_empty_query_offers_every_command_in_the_order_the_menus_hold_it() {
        let commands =
            vec![command("Save", "File", true), command("Toggle Line Numbers", "View", true)];
        assert_eq!(labels(&rank(&commands, "", 50)), ["Save", "Toggle Line Numbers"]);
    }

    #[test]
    fn the_letters_are_a_subsequence_rather_than_a_substring() {
        let commands =
            vec![command("Save", "File", true), command("Toggle Line Numbers", "View", true)];
        assert_eq!(labels(&rank(&commands, "tln", 50)), ["Toggle Line Numbers"]);
    }

    #[test]
    fn the_menu_is_matched_when_the_wording_alone_does_not() {
        let commands = vec![command("Commit...", "Git", true), command("Save", "File", true)];
        assert_eq!(labels(&rank(&commands, "git commit", 50)), ["Commit..."]);
    }

    #[test]
    fn the_entrys_own_name_is_matched_when_neither_the_wording_nor_the_menu_does() {
        // `Show Line Numbers` holds no `t` at all, so somebody who read `action list` and typed the
        // name they saw there would otherwise be told there is no such command.
        let mut numbers = command("Show Line Numbers", "View", true);
        numbers.name = "toggle-line-numbers".to_owned();
        let commands = vec![numbers, command("Save", "File", true)];
        assert_eq!(labels(&rank(&commands, "tln", 50)), ["Show Line Numbers"]);
    }

    #[test]
    fn a_match_in_the_wording_outranks_one_that_needed_the_menu() {
        // `Find` is the wording of one row and the menu of the other, so without `LABEL_BONUS` the
        // two would be separated by the scorer's own tie breaks rather than by which one a person
        // typed the name of.
        let commands =
            vec![command("Find in Files...", "Find", true), command("Find...", "Find", true)];
        assert_eq!(labels(&rank(&commands, "find", 50))[0], "Find...");
    }

    #[test]
    fn a_command_that_cannot_be_used_is_still_offered() {
        // The palette is where somebody looks for a command they cannot see; leaving out the ones
        // that are dimmed would answer "there is no such command" about one that plainly exists.
        let commands = vec![command("Redo", "Edit", false)];
        let rows = rank(&commands, "redo", 50);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].command.enabled);
    }

    #[test]
    fn the_arrow_keys_walk_the_list_and_stop_at_its_ends() {
        let mut palette = CommandPalette::open(vec![
            command("A", "Edit", true),
            command("B", "Edit", true),
            command("C", "Edit", true),
        ]);
        palette.move_choice(-1);
        assert_eq!(palette.chosen, 0, "there is nothing above the first row");
        for _ in 0..5 {
            palette.move_choice(1);
        }
        assert_eq!(palette.chosen, 2, "and nothing below the last");
    }

    #[test]
    fn a_new_query_starts_at_the_top_of_the_list() {
        let mut palette = CommandPalette::open(vec![
            command("Save", "File", true),
            command("Save As", "File", true),
        ]);
        palette.move_choice(1);
        palette.query = "save as".to_owned();
        palette.refresh();
        assert_eq!(palette.chosen, 0);
        assert_eq!(
            palette.chosen_command().map(|found| found.label.clone()),
            Some("Save As".to_owned())
        );
    }
}
