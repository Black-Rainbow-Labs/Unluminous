//! The window's notices: the shell's cards, with what Unluminous's own buttons ask for.

use unluminous_shell::components::toast as shell;

pub use unluminous_shell::components::toast::{
    show, split_the_words, title_of, Kind, OfferAct, BRIEF_LIFE, LIFE, LIMIT,
};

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

impl OfferAct for Act {
    fn offer_title(&self) -> Option<&'static str> {
        match self {
            Act::InstallUpdate(_) | Act::SkipUpdate(_) | Act::OpenPage(_) => {
                Some("Update available")
            }
            Act::RunSetup | Act::DeclineSetup => Some("Finish setting up"),
            Act::PluginCommand { .. } => None,
        }
    }
}

/// One notice.
pub type Notice = shell::Notice<Act>;
/// The notices the window is holding, newest last.
pub type Toasts = shell::Toasts<Act>;
/// What a person did to the stack this frame.
pub type Pressed = shell::Pressed<Act>;

#[cfg(test)]
mod tests {
    use super::*;

    /// An offer is titled by what its buttons ask for, and one from a plugin is a question.
    #[test]
    fn an_offer_is_titled_by_its_buttons() {
        let titled = |act: Act| {
            let mut toasts = Toasts::default();
            toasts.offer("something", vec![("Later".to_owned(), act)]);
            title_of(&toasts.notices()[0])
        };
        assert_eq!(titled(Act::SkipUpdate("9.9.9".to_owned())), "Update available");
        assert_eq!(titled(Act::RunSetup), "Finish setting up");
        let plugin = Act::PluginCommand { plugin: "agent-chat".to_owned(), words: Vec::new() };
        assert_eq!(titled(plugin), "Question");
    }
}
