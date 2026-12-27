//! The endpoints in a settings file, as `provider.<n>.*` rows.
//!
//! **No key is in one.** A row names the environment variable or the keychain entry its key comes from.

use unluminous_chat::provider::{
    join_arguments, join_variables, split_arguments, split_variables, Provider, Wire, WIRES,
};
use unluminous_core::manifest::Values;
use unluminous_shell::services::pane::read_numbered_rows;

/// The most endpoints a file is read for.
pub const MOST: usize = 32;

/// The `provider.<n>.*` rows in `values`, and a sentence for each one that names a shape this version
/// does not speak.
pub fn read_rows(values: &Values) -> (Vec<Provider>, Vec<String>) {
    read_numbered_rows(values, "provider", MOST, provider_at)
}

/// Write `providers` as `provider.<n>.*` rows.
pub fn write_rows(values: &mut Values, providers: &[Provider]) {
    values.set("providers", providers.len().to_string());
    for (index, provider) in providers.iter().enumerate() {
        values.set(&format!("provider.{index}.name"), provider.name.clone());
        values.set(&format!("provider.{index}.wire"), provider.wire.name());
        values.set(&format!("provider.{index}.command"), provider.command.clone());
        values.set(&format!("provider.{index}.url"), provider.url.clone());
        values.set(&format!("provider.{index}.model"), provider.model.clone());
        values.set(&format!("provider.{index}.key-env"), provider.key_env.clone());
        values.set(&format!("provider.{index}.key-entry"), provider.key_entry.clone());
        values.set(&format!("provider.{index}.max-tokens"), provider.max_tokens.to_string());
        // Only for a row that has them, so a file of the shapes that never do reads as it always did.
        if !provider.args.is_empty() {
            values.set(&format!("provider.{index}.args"), join_arguments(&provider.args));
        }
        if !provider.env.is_empty() {
            values.set(&format!("provider.{index}.env"), join_variables(&provider.env));
        }
        if !provider.mode.trim().is_empty() {
            values.set(&format!("provider.{index}.mode"), provider.mode.trim().to_owned());
        }
    }
}

/// One row, or `None` for a row with no name.
fn provider_at(values: &Values, index: usize) -> Result<Option<Provider>, String> {
    let text = |field: &str| {
        values.text(&format!("provider.{index}.{field}")).unwrap_or_default().trim().to_owned()
    };
    let name = text("name");
    if name.is_empty() {
        return Ok(None);
    }
    let named = values.text(&format!("provider.{index}.wire")).unwrap_or("openai").trim();
    let Some(wire) = Wire::from_name(named) else {
        return Err(format!(
            "`{name}` speaks `{named}`, and this version of {} speaks {}.",
            unluminous_shell::product::current().name,
            WIRES.join(", ")
        ));
    };
    Ok(Some(Provider {
        name,
        wire,
        command: text("command"),
        url: text("url"),
        model: text("model"),
        key_env: text("key-env"),
        key_entry: text("key-entry"),
        max_tokens: values
            .number(&format!("provider.{index}.max-tokens"))
            .unwrap_or(unluminous_chat::provider::DEFAULT_MAX_TOKENS as f32)
            .clamp(64.0, 200_000.0) as u32,
        args: split_arguments(&text("args")),
        env: split_variables(&text("env")),
        mode: text("mode").trim().to_owned(),
    }))
}
