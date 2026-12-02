//! An allow rule for the whole Unluminous MCP server in a project's Claude Code settings (`task-3153`).
//!
//! A machine whose managed Claude Code settings refuse `bypassPermissions` runs Agent-Chat and a ticket's agent in a
//! mode that asks before every tool no allow rule names, and that includes every Unluminous MCP tool. One rule,
//! `mcp__unluminous`, allows them all. It is written to `<folder>/.claude/settings.local.json`, which Claude Code
//! reads for that folder and which is meant to stay out of version control, so the rule is this person's and this
//! project's alone.
//!
//! The file is edited through `unluminous_cli::mcp::ordered_json`, so every key the person wrote keeps its place.

use std::path::{Path, PathBuf};

use unluminous_cli::mcp::ordered_json::Node;

/// The rule that allows every tool of the Unluminous MCP server.
pub const RULE: &str = "mcp__unluminous";

/// The Claude Code tools a mode that asks still asks about, in the words the notice uses.
pub const ASKED_ABOUT: &str =
    "Bash, WebFetch, WebSearch and every MCP tool, Unluminous's own included";

/// The local settings file for `folder`.
/// @param folder - the folder the agent runs in
pub fn settings_file(folder: &Path) -> PathBuf {
    folder.join(".claude").join("settings.local.json")
}

/// Whether `folder`'s local settings already allow the whole Unluminous MCP server.
/// @param folder - the folder the agent runs in
pub fn is_allowed(folder: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(settings_file(folder)) else { return false };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    value["permissions"]["allow"]
        .as_array()
        .is_some_and(|rules| rules.iter().any(|rule| rule.as_str() == Some(RULE)))
}

/// Add [`RULE`] to `folder`'s local settings, making the file when there is none. Answers the file and whether it
/// was changed; a file that already holds the rule is left exactly as it is.
/// @param folder - the folder the agent runs in
pub fn allow_the_unluminous_server(folder: &Path) -> Result<(PathBuf, bool), String> {
    let file = settings_file(folder);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "{}".to_owned(),
        Err(error) => return Err(format!("{} could not be read: {error}", file.display())),
    };
    let text =
        with_the_rule(&text).map_err(|why| format!("{} is not JSON: {why}", file.display()))?;
    let Some(text) = text else { return Ok((file, false)) };
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{} could not be made: {error}", parent.display()))?;
    }
    crate::services::store::write_atomically(&file, text.as_bytes())
        .map_err(|error| format!("{} could not be written: {error}", file.display()))?;
    Ok((file, true))
}

/// The settings text with [`RULE`] in `permissions.allow`, or `None` when it is there already. Pure, so a test
/// reads it.
/// @param text - the settings file as it is
pub fn with_the_rule(text: &str) -> Result<Option<String>, String> {
    let text = if text.trim().is_empty() { "{}" } else { text };
    let mut document = Node::parse(text)?;
    if !matches!(document, Node::Object(_)) {
        return Err("the file does not hold an object".to_owned());
    }
    let Some(permissions) = document.object_member("permissions") else {
        return Err("permissions is not an object".to_owned());
    };
    let Node::Object(pairs) = permissions else { unreachable!("object_member answers an object") };
    let rule = Node::Scalar(serde_json::Value::from(RULE).to_string());
    match pairs.iter_mut().find(|(name, _)| name == "allow") {
        Some((_, Node::Array(rules))) => {
            if rules.contains(&rule) {
                return Ok(None);
            }
            rules.push(rule);
        }
        Some((_, other)) => *other = Node::Array(vec![rule]),
        None => pairs.push(("allow".to_owned(), Node::Array(vec![rule]))),
    }
    Ok(Some(document.to_text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_is_added_once_and_every_other_key_keeps_its_place() {
        let made = with_the_rule("").expect("JSON").expect("changed");
        assert!(made.contains("\"mcp__unluminous\""), "{made}");
        let written =
            r#"{"z": 1, "permissions": {"deny": ["Bash(rm:*)"], "allow": ["Read"]}, "a": true}"#;
        let changed = with_the_rule(written).expect("JSON").expect("changed");
        let z = changed.find("\"z\"").expect("z");
        let a = changed.find("\"a\"").expect("a");
        assert!(z < a, "keys keep their order: {changed}");
        let value: serde_json::Value = serde_json::from_str(&changed).expect("JSON");
        assert_eq!(value["permissions"]["allow"], serde_json::json!(["Read", "mcp__unluminous"]));
        assert_eq!(value["permissions"]["deny"], serde_json::json!(["Bash(rm:*)"]));
        assert_eq!(with_the_rule(&changed).expect("JSON"), None, "a second time changes nothing");
        assert!(with_the_rule("[1]").is_err());
    }

    #[test]
    fn the_file_is_made_in_the_folder_and_read_back() {
        let folder =
            std::env::temp_dir().join(format!("unluminous-claude-allow-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        assert!(!is_allowed(&folder));
        let (file, changed) = allow_the_unluminous_server(&folder).expect("written");
        assert!(changed);
        assert_eq!(file, settings_file(&folder));
        assert!(is_allowed(&folder));
        assert!(!allow_the_unluminous_server(&folder).expect("read").1);
        std::fs::remove_dir_all(&folder).ok();
    }
}
