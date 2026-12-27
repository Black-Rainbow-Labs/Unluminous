//! The Unluminous skill, written beside an agent's `unluminous` MCP entry (`task-2314`).
//!
//! A tool description is read on every turn and has to be short; a skill is read when the agent
//! decides it needs it, so it can say how a call is written, which tool does which job, and what to
//! do when a call is refused. `skills/unluminous/SKILL.md` is the text, compiled in, and the test
//! below fails if it names a tool or a verb the catalogue has not got.
//!
//! **Where it goes.** All four agents read the same format, a folder holding `SKILL.md`:
//!
//! | Agent | Folder read |
//! |---|---|
//! | Claude Code | `~/.claude/skills/` (or under `CLAUDE_CONFIG_DIR`) |
//! | OpenCode | `~/.config/opencode/skills/`, `~/.claude/skills/` and `~/.agents/skills/`, one copy a name |
//! | Codex | `~/.agents/skills/` |
//! | Pi | `~/.pi/agent/skills/` and `~/.agents/skills/` |
//!
//! So Claude Code's copy goes in its own folder and every other agent's goes in `~/.agents/skills`,
//! which they share. OpenCode reading both is harmless, because it keeps one skill of a name.
//!
//! **Whose file it is.** A file is only replaced or removed when it carries [`MARK`], the line this
//! program writes into the frontmatter. A skill called `unluminous` that somebody wrote themselves is
//! left alone, which is the rule `mcp install` keeps about an entry that points at another program.
//! The shared copy is removed only when no agent that reads it still has an `unluminous` entry.
//!
//! Writing it, finding it and taking it out are `unluminous_control::mcp::skill`.

/// The skill, as the agents will read it.
pub const SKILL: &str = include_str!("../../skills/unluminous/SKILL.md");

/// The frontmatter line that says this program wrote the file. Agents ignore a key they do not know.
pub const MARK: &str = "installed-by: unluminous-cli";

/// The skill's folder name, which every agent also requires to be its `name`.
pub const NAME: &str = "unluminous";

/// The text written: the skill with [`MARK`] added to its frontmatter.
pub fn text() -> String {
    unluminous_control::mcp::skill::text(&crate::PROGRAM, SKILL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue;
    use crate::mcp::install::{self, wanted, Client};
    use crate::PROGRAM;
    use unluminous_control::mcp::skill::{install_for, ours, remove_for};

    #[test]
    fn the_frontmatter_has_what_every_agent_requires() {
        let text = text();
        let front = text.split("---").nth(1).expect("frontmatter");
        assert!(
            front.lines().any(|line| line.trim() == format!("name: {NAME}")),
            "name matches the folder"
        );
        let description = front
            .lines()
            .find_map(|line| line.trim().strip_prefix("description: "))
            .expect("a description");
        // OpenCode refuses more than 1,024 characters, and Codex shortens long ones first.
        assert!(description.len() <= 1024, "description is {} characters", description.len());
        assert!(front.contains(MARK));
    }

    /// **Every tool and verb the skill names is one the catalogue has.** A skill is read instead of
    /// the tool list, so a verb in it that does not exist is a call an agent makes with confidence
    /// and has refused.
    #[test]
    fn every_tool_and_verb_the_skill_names_exists() {
        let tools: Vec<String> = crate::mcp::tools::tools(crate::mcp::Shape::Grouped)
            .into_iter()
            .map(|tool| tool.name)
            .collect();
        // A row names each tool by its area in bold (`**tab**`), because a client puts its own prefix
        // on the real name; the tool is the one whose name is `unluminous_` and the area.
        let mut rows = 0;
        for line in SKILL.lines().filter(|line| line.starts_with('|') && line.contains("**")) {
            rows += 1;
            let cell = line.split('|').nth(2).expect("a second cell");
            for (at, named) in cell.split("**").enumerate().filter(|(at, _)| at % 2 == 1) {
                let tool = format!("unluminous_{named}");
                assert!(tools.contains(&tool), "the skill names {named}, and there is no {tool}");
                // The commands after a tool belong to it, up to the next tool in the cell.
                let after = cell.split("**").nth(at + 1).unwrap_or_default();
                let verbs = after.split(" or ").next().unwrap_or_default();
                let area = named.replace('_', "-");
                if !catalogue::areas().contains(&area.as_str()) {
                    continue;
                }
                for verb in verbs.split('`').skip(1).step_by(2) {
                    let found = catalogue::find(&format!("{area} {verb}")).or_else(|| {
                        (area == "editor")
                            .then(|| catalogue::find(&format!("tab {verb}")))
                            .flatten()
                    });
                    assert!(
                        found.is_some(),
                        "the skill names `{area} {verb}`, which is not a command"
                    );
                }
            }
        }
        assert!(rows > 20, "the table of tools was not read: {rows} rows");
        for verb in ["batch", "commands"] {
            assert!(catalogue::find(verb).is_some(), "the skill names `{verb}`");
        }
    }

    #[test]
    fn a_skill_somebody_else_wrote_is_left_alone() {
        let _lock =
            install::tests::ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let home = std::env::temp_dir().join(format!("unluminous-skill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::env::set_var("UNLUMINOUS_HOME", &home);

        let written = install_for(Client::OpenCode, &wanted(), SKILL).unwrap().expect("written");
        assert_eq!(
            written,
            home.join(".agents").join("skills").join("unluminous").join("SKILL.md")
        );
        assert!(ours(&PROGRAM, &written));
        let removed = remove_for(Client::OpenCode, &wanted()).unwrap();
        assert_eq!(removed.as_deref(), Some(written.as_path()));
        assert!(!written.exists());

        std::fs::create_dir_all(written.parent().unwrap()).unwrap();
        std::fs::write(&written, "---\nname: unluminous\ndescription: mine\n---\n").unwrap();
        assert_eq!(install_for(Client::OpenCode, &wanted(), SKILL).unwrap(), None, "not replaced");
        assert_eq!(remove_for(Client::OpenCode, &wanted()).unwrap(), None, "not removed");
        assert!(std::fs::read_to_string(&written).unwrap().contains("mine"));

        std::env::remove_var("UNLUMINOUS_HOME");
        let _ = std::fs::remove_dir_all(&home);
    }
}
