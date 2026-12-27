//! Which statuses the board draws as lanes, which the Status dropdown offers, what each is called, and in what
//! order. `task-3135`: *"The column names and statuses should be customizeable. Add a settings tab entry to the
//! right of Epics, when clicked, shows a customization screen where I can choose the statuses (what's shown in
//! the dropdown and in the columns tracks)."*
//!
//! **The statuses themselves are the six [`Status`] values and no more.** The file board's schema has a check
//! constraint on them, agent-tasks-service and ai-service read the same six words, and a supervisor decides
//! what to start by them, so a status invented on one desktop would be a word nobody else could read. What a
//! person chooses here is how this board shows them: the order, the name on the lane and in the dropdown, and
//! whether each is a lane and whether it is offered.
//!
//! **Wait and GitHub are off by default**, as the ticket asks. A board that uses them, such as the PC's, turns
//! them on in the Statuses view or with `plugins run agent-tasks statuses lane wait on`.
//!
//! The choices are lines of the plugin's `settings.conf`, written only when they differ from the defaults, so
//! a file nobody changed stays the file it was:
//!
//! ```text
//! status-order = new, qa_failed, in_progress, agent_done, wait, github
//! status-lanes = new, qa_failed, in_progress, agent_done, wait
//! status-offered = new, qa_failed, in_progress, agent_done, wait
//! status-name.wait = Parked
//! ```

use super::model::Status;

/// One status as this board shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusChoice {
    pub status: Status,
    /// What the lane and the dropdown call it. Empty is the status's own name.
    pub name: String,
    /// Drawn as a lane on the board.
    pub lane: bool,
    /// Offered in the ticket's Status dropdown.
    pub offered: bool,
}

impl StatusChoice {
    /// The name a person reads: the chosen one, or the status's own.
    pub fn shown_name(&self) -> String {
        match self.name.trim().is_empty() {
            true => default_name(self.status).to_owned(),
            false => self.name.trim().to_owned(),
        }
    }
}

/// The name a status has when nobody renamed it: the lane heading the board always drew.
/// @param status - the status
pub fn default_name(status: Status) -> &'static str {
    match status {
        Status::New => "New",
        Status::QaFailed => "QA failed",
        Status::InProgress => "In progress",
        Status::AgentDone => "Agent done",
        Status::Wait => "Wait",
        Status::GitHub => "GitHub",
    }
}

/// Whether a status is on by default. Wait and GitHub are off (`task-3135`).
/// @param status - the status
fn on_by_default(status: Status) -> bool {
    !matches!(status, Status::Wait | Status::GitHub)
}

/// Every status, in the order the board shows them, with what this board shows of each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statuses {
    /// All six, each once, in order.
    pub choices: Vec<StatusChoice>,
}

impl Default for Statuses {
    fn default() -> Self {
        Statuses {
            choices: Status::ALL
                .into_iter()
                .map(|status| StatusChoice {
                    status,
                    name: String::new(),
                    lane: on_by_default(status),
                    offered: on_by_default(status),
                })
                .collect(),
        }
    }
}

/// A comma list of status words, the unknown ones and repeats left out.
/// @param text - the line's value
fn statuses_in(text: &str) -> Vec<Status> {
    let mut found: Vec<Status> = Vec::new();
    for word in text.split(',') {
        if let Some(status) = Status::parse(word.trim()) {
            if !found.contains(&status) {
                found.push(status);
            }
        }
    }
    found
}

/// A list of statuses as the comma list a settings line holds.
fn words(statuses: impl Iterator<Item = Status>) -> String {
    statuses.map(|status| status.name()).collect::<Vec<_>>().join(", ")
}

impl Statuses {
    /// Read the choices out of the plugin's settings. A missing line is the default for it, and a status a
    /// line leaves out of `status-order` goes after the ones it names, so a newer build's status is not lost.
    /// @param values - the plugin's `settings.conf`
    pub fn read(values: &unluminous_core::manifest::Values) -> Statuses {
        let mut statuses = Statuses::default();
        if let Some(order) = values.text("status-order") {
            let mut ordered = statuses_in(order);
            for status in Status::ALL {
                if !ordered.contains(&status) {
                    ordered.push(status);
                }
            }
            statuses.choices.sort_by_key(|choice| {
                ordered.iter().position(|status| *status == choice.status).unwrap_or(usize::MAX)
            });
        }
        if let Some(lanes) = values.text("status-lanes") {
            let lanes = statuses_in(lanes);
            for choice in &mut statuses.choices {
                choice.lane = lanes.contains(&choice.status);
            }
        }
        if let Some(offered) = values.text("status-offered") {
            let offered = statuses_in(offered);
            for choice in &mut statuses.choices {
                choice.offered = offered.contains(&choice.status);
            }
        }
        for choice in &mut statuses.choices {
            if let Some(name) = values.text(&format!("status-name.{}", choice.status.name())) {
                choice.name = name.trim().to_owned();
            }
        }
        statuses
    }

    /// Write the choices that differ from the defaults into the plugin's settings.
    /// @param values - the plugin's `settings.conf`, being built
    pub fn write(&self, values: &mut unluminous_core::manifest::Values) {
        let default = Statuses::default();
        let order = |statuses: &Statuses| -> Vec<Status> {
            statuses.choices.iter().map(|choice| choice.status).collect()
        };
        if order(self) != order(&default) {
            values.set("status-order", words(self.choices.iter().map(|choice| choice.status)));
        }
        let lanes = |statuses: &Statuses| -> Vec<Status> {
            let mut on: Vec<Status> =
                statuses.choices.iter().filter(|c| c.lane).map(|c| c.status).collect();
            on.sort();
            on
        };
        if lanes(self) != lanes(&default) {
            values.set(
                "status-lanes",
                words(self.choices.iter().filter(|c| c.lane).map(|c| c.status)),
            );
        }
        let offered = |statuses: &Statuses| -> Vec<Status> {
            let mut on: Vec<Status> =
                statuses.choices.iter().filter(|c| c.offered).map(|c| c.status).collect();
            on.sort();
            on
        };
        if offered(self) != offered(&default) {
            values.set(
                "status-offered",
                words(self.choices.iter().filter(|c| c.offered).map(|c| c.status)),
            );
        }
        for choice in &self.choices {
            if !choice.name.trim().is_empty() {
                values.set(&format!("status-name.{}", choice.status.name()), choice.name.trim());
            }
        }
    }

    /// The statuses drawn as lanes, in order.
    pub fn lanes(&self) -> Vec<Status> {
        self.choices.iter().filter(|choice| choice.lane).map(|choice| choice.status).collect()
    }

    /// The statuses the Status dropdown offers, in order. `current` is always among them, so a ticket in a
    /// status nobody offers still shows the status it is in.
    /// @param current - the ticket's own status
    pub fn offered(&self, current: Status) -> Vec<Status> {
        self.choices
            .iter()
            .filter(|choice| choice.offered || choice.status == current)
            .map(|choice| choice.status)
            .collect()
    }

    /// What a status is called on this board.
    /// @param status - the status
    pub fn name_of(&self, status: Status) -> String {
        self.choice(status)
            .map(StatusChoice::shown_name)
            .unwrap_or_else(|| default_name(status).to_owned())
    }

    /// One status's choice.
    pub fn choice(&self, status: Status) -> Option<&StatusChoice> {
        self.choices.iter().find(|choice| choice.status == status)
    }

    fn choice_mut(&mut self, status: Status) -> Option<&mut StatusChoice> {
        self.choices.iter_mut().find(|choice| choice.status == status)
    }

    /// Turn a status's lane on or off. The last lane cannot be turned off, because a board with no lanes is a
    /// board nobody can put a ticket on.
    /// @param status - the status
    /// @param on - whether it is a lane
    pub fn set_lane(&mut self, status: Status, on: bool) -> Result<(), String> {
        if !on && self.lanes() == vec![status] {
            return Err(format!("{} is the only lane left, so it stays", self.name_of(status)));
        }
        if let Some(choice) = self.choice_mut(status) {
            choice.lane = on;
        }
        Ok(())
    }

    /// Offer a status in the Status dropdown or stop offering it. The last offered status stays offered.
    /// @param status - the status
    /// @param on - whether it is offered
    pub fn set_offered(&mut self, status: Status, on: bool) -> Result<(), String> {
        let offered: Vec<Status> =
            self.choices.iter().filter(|c| c.offered).map(|c| c.status).collect();
        if !on && offered == vec![status] {
            return Err(format!(
                "{} is the only status the dropdown offers, so it stays",
                self.name_of(status)
            ));
        }
        if let Some(choice) = self.choice_mut(status) {
            choice.offered = on;
        }
        Ok(())
    }

    /// Rename a status on this board. An empty name puts the status's own name back.
    /// @param status - the status
    /// @param name - what to call it
    pub fn rename(&mut self, status: Status, name: &str) {
        if let Some(choice) = self.choice_mut(status) {
            let name = name.trim();
            choice.name = match name == default_name(status) {
                true => String::new(),
                false => name.to_owned(),
            };
        }
    }

    /// Move a status to a place in the order, counted from 0 and clamped to the end.
    /// @param status - the status
    /// @param to - where it goes
    pub fn move_to(&mut self, status: Status, to: usize) {
        let Some(at) = self.choices.iter().position(|choice| choice.status == status) else {
            return;
        };
        let choice = self.choices.remove(at);
        let to = to.min(self.choices.len());
        self.choices.insert(to, choice);
    }

    /// Where a status is in the order.
    pub fn position_of(&self, status: Status) -> usize {
        self.choices.iter().position(|choice| choice.status == status).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unluminous_core::manifest::Values;

    #[test]
    fn wait_and_github_are_off_by_default() {
        let statuses = Statuses::default();
        assert_eq!(
            statuses.lanes(),
            vec![Status::New, Status::QaFailed, Status::InProgress, Status::AgentDone]
        );
        assert!(!statuses.offered(Status::New).contains(&Status::Wait));
        assert!(!statuses.offered(Status::New).contains(&Status::GitHub));
    }

    #[test]
    fn a_ticket_in_a_status_nobody_offers_still_sees_its_own() {
        let statuses = Statuses::default();
        assert!(statuses.offered(Status::GitHub).contains(&Status::GitHub));
    }

    #[test]
    fn nothing_is_written_while_everything_is_the_default() {
        let mut values = Values::new();
        Statuses::default().write(&mut values);
        assert_eq!(values.text("status-order"), None);
        assert_eq!(values.text("status-lanes"), None);
        assert_eq!(values.text("status-offered"), None);
    }

    #[test]
    fn the_choices_survive_a_write_and_a_read() {
        let mut statuses = Statuses::default();
        statuses.set_lane(Status::Wait, true).unwrap();
        statuses.set_lane(Status::GitHub, true).unwrap();
        statuses.set_offered(Status::Wait, true).unwrap();
        statuses.rename(Status::Wait, "Parked");
        statuses.move_to(Status::GitHub, 0);
        let mut values = Values::new();
        statuses.write(&mut values);
        let read = Statuses::read(&Values::parse(&values.to_text_headed("test")));
        assert_eq!(read, statuses);
        assert_eq!(read.lanes()[0], Status::GitHub);
        assert_eq!(read.name_of(Status::Wait), "Parked");
        assert_eq!(read.name_of(Status::New), "New");
    }

    #[test]
    fn a_rename_to_the_default_name_is_no_rename() {
        let mut statuses = Statuses::default();
        statuses.rename(Status::New, "Fresh");
        statuses.rename(Status::New, "New");
        assert_eq!(statuses, Statuses::default());
    }

    #[test]
    fn the_last_lane_and_the_last_offered_status_stay() {
        let mut statuses = Statuses::default();
        for status in [Status::New, Status::QaFailed, Status::InProgress] {
            statuses.set_lane(status, false).unwrap();
            statuses.set_offered(status, false).unwrap();
        }
        assert!(statuses.set_lane(Status::AgentDone, false).is_err());
        assert!(statuses.set_offered(Status::AgentDone, false).is_err());
        assert_eq!(statuses.lanes(), vec![Status::AgentDone]);
    }

    #[test]
    fn an_order_that_leaves_a_status_out_keeps_it_at_the_end() {
        let values = Values::parse("status-order = github, new\n");
        let statuses = Statuses::read(&values);
        let order: Vec<Status> = statuses.choices.iter().map(|c| c.status).collect();
        assert_eq!(order[0], Status::GitHub);
        assert_eq!(order[1], Status::New);
        assert_eq!(order.len(), 6);
    }
}
