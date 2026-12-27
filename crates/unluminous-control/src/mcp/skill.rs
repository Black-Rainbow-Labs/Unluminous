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

use std::path::{Path, PathBuf};

use super::install::{self, Client, Scope, Wanted};
use crate::Program;

/// The frontmatter line that says this program wrote the file. Agents ignore a key they do not know.
pub fn mark(program: &Program) -> String {
    format!("installed-by: {}", program.client)
}

/// The folder an agent's copy of the skill goes in. A project scoped install puts it in the
/// project's own `.claude/skills` or `.agents/skills`, which the agents read from the folder they
/// were started in, beside the project's `.mcp.json`.
pub fn folder(client: Client, wanted: &Wanted) -> PathBuf {
    let name = wanted.host.id;
    let shared = |base: PathBuf| base.join(".agents").join("skills").join(name);
    match (client, wanted.scope) {
        (Client::Claude, Scope::User) => {
            install::claude_folder(wanted.host).join("skills").join(name)
        }
        (Client::Claude, Scope::Project) => wanted.folder.join(".claude").join("skills").join(name),
        (_, Scope::User) => shared(install::home(wanted.host)),
        (_, Scope::Project) => shared(wanted.folder.clone()),
    }
}

/// The text written: the skill with [`MARK`] added to its frontmatter.
///
/// **Whatever line endings the checkout gave the file** (`task-2317`). git on Windows checks `SKILL.md` out
/// with `\r\n`, so a binary built there began `---\r\n`, the mark was never added, and the skill it installed
/// was one `mcp install` and `setup` could no longer recognise as their own, update or take out.
/// @param program - whose skill it is
/// @param skill - its `SKILL.md`
pub fn text(program: &Program, skill: &str) -> String {
    let mark = mark(program);
    let skill = skill.replace("\r\n", "\n");
    match skill.strip_prefix("---\n") {
        Some(rest) => format!("---\n{mark}\n{rest}"),
        None => skill,
    }
}

/// Whether the file at `path` is one this program wrote.
pub fn ours(program: &Program, path: &Path) -> bool {
    let mark = mark(program);
    std::fs::read_to_string(path).is_ok_and(|text| text.lines().any(|line| line.trim() == mark))
}

/// Write the skill for `client`. Answers with where it went, or `None` when a skill of that name that
/// somebody else wrote is already there and was left alone.
pub fn install_for(
    client: Client,
    wanted: &Wanted,
    skill: &str,
) -> Result<Option<PathBuf>, String> {
    let file = folder(client, wanted).join("SKILL.md");
    if file.exists() && !ours(wanted.host, &file) {
        return Ok(None);
    }
    let parent = file.parent().expect("a skill file has a folder");
    std::fs::create_dir_all(parent)
        .map_err(|problem| format!("could not make {}: {problem}", parent.display()))?;
    std::fs::write(&file, text(wanted.host, skill))
        .map_err(|problem| format!("could not write {}: {problem}", file.display()))?;
    Ok(Some(file))
}

/// Take `client`'s copy out, when this program wrote it and no other agent still reads it. Answers
/// with the file removed, if one was.
pub fn remove_for(client: Client, wanted: &Wanted) -> Result<Option<PathBuf>, String> {
    let file = folder(client, wanted).join("SKILL.md");
    if !file.exists() || !ours(wanted.host, &file) {
        return Ok(None);
    }
    let shared_with: Vec<Client> = [Client::Codex, Client::OpenCode, Client::Pi]
        .into_iter()
        .filter(|other| *other != client && folder(*other, wanted) == folder(client, wanted))
        .filter(|other| install::installed(*other, wanted).is_some())
        .collect();
    if !shared_with.is_empty() {
        return Ok(None);
    }
    std::fs::remove_file(&file)
        .map_err(|problem| format!("could not remove {}: {problem}", file.display()))?;
    // The folder is this program's too once its one file is gone; anything else left in it is not.
    let parent = file.parent().expect("a skill file has a folder");
    let _ = std::fs::remove_dir(parent);
    Ok(Some(file))
}
