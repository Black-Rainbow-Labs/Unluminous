//! The catalogue, turned into tools an agent can be handed.
//!
//! Nothing here is written out by hand, and that is the whole point of the module. `catalogue.rs`
//! is one list that the client parses against and the window dispatches on, which is what stops
//! those two coming to disagree about what `tab.open` is called; a hand-written set of MCP tools
//! would be exactly the third copy that rule exists to prevent. So the tools are **generated**, and
//! `every_command_is_offered_as_a_tool` fails the day a command is added without one.
//!
//! ## Two shapes, and why there is a choice at all
//!
//! The catalogue grows with every ticket — it was a hundred and thirty-six commands when this table
//! was first written, and `task-28`'s Agent-Tasks plugin and `task-1904`'s Realm
//! have each added an area's worth of verbs since. A tool definition costs an agent context on every
//! conversation the server is connected to, before it reads a word of the question, so the two shapes
//! were generated from the real catalogue and measured rather than guessed at.
//!
//! **The figures are not written down here** (`task-1984` §3.6). They were, three times, and all
//! three were stale within two tickets — twice over since `task-1922`, and each time by enough that
//! a reader doing arithmetic on them would have got a different answer from the one the code gives.
//! `unluminous-cli mcp tools --count` prints both shapes against the catalogue as it is now, and
//! `the_grouped_shape_is_worth_the_choice_it_is_the_default_for` holds the only thing about them that
//! is a fact rather than a measurement: **one tool an area is a small fraction of the context of one
//! tool a command, and it names every command Unluminous has**.
//!
//! That ratio is what makes `Grouped` the default. It is not a smaller
//! description of Unluminous: every command is still there, with its usage line and its summary, in the
//! area tool's description — which is `docs/commands.md`, the document a local model scored 100%
//! from, cut into twenty-four pieces and put where the agent is already looking.
//!
//! `Every` exists for one reason and it is a good one: Claude Code permits a tool by name, so
//! "may open tabs, may not quit" needs `tab open` to be a tool of its own. Somebody who wants that
//! should have it and should pay the context for it. `unluminous-cli mcp tools --count` prints the real
//! figures for both, so the choice is made against the current catalogue rather than against the
//! table above going stale.
//!
//! The generator is `unluminous_control::mcp::tools`. This file says what is particular to Unluminous's tools, and its
//! tests hold the promises above against Unluminous's own catalogue.

use serde_json::{Map, Value};
use unluminous_control::mcp::tools as generator;
pub use unluminous_control::mcp::tools::{
    value_type, Areas, Call, Shape, Target, Tool, Unresolved,
};

use crate::catalogue::{self, Command};
use crate::PROGRAM;

/// Three commands are held back, and each says why here rather than in the generator, so a test can
/// assert the list is exactly this long.
///
/// **`mcp serve`** starts an MCP server. Calling it from inside one would either hang the tool call
/// for ever or fail on a port that is already held, and there is no reading of it that is useful to
/// an agent.
///
/// **`mcp install`** rewrites the calling agent's own configuration file (`task-1984` L4). That is a
/// side effect the agent cannot see: the file is read when the agent starts, so the change takes
/// effect on some later run of a program the model is not in a position to reason about, and a tool
/// that silently edits the thing that decides which tools exist is a tool of the wrong shape. It is
/// the reason `serve` is held back, said about a file instead of a port. `mcp config` is offered and
/// answers with exactly what `install` would write, so an agent can still say what to paste.
///
/// **`setup`** writes `mcp install`'s entries into every agent on the machine at once and can put a
/// line in a login profile (`task-2278`), so it is held back for the same reason. An agent is told to
/// run it in a terminal, where the person can see what it changed.
///
/// Everything else is offered, including `quit` and `launch`, which really are things an agent may
/// reasonably want.
pub const HELD_BACK: &[&str] = &["mcp.serve", "mcp.install", "setup"];

/// The commands that also have a tool of their own, titled by the job, because an agent has a general tool for each.
///
/// `replace` joined the first three on `task-1804`: the study watched a model asked to change every "width" to "span"
/// use its own `read` and `edit`, which is the miss `task-1699` measured for the others. `batch` is here because its
/// steps are command lines, the syntax every usage line already teaches (`task-2314`).
///
/// **`find` is deliberately not here.** Every one of these costs about 700 tokens of the default preamble, and a model
/// that uses `grep` to *read* does no harm. Add it the day the study measures a miss.
pub const NARROW: &[(&str, &str)] = &[
    ("batch", "Run several Unluminous command lines in one call"),
    ("editor.definition", "Go to where a name is defined, in this project"),
    ("editor.references", "Find every place a name is used, in this project"),
    ("editor.rename", "Rename a symbol everywhere it is used, in this project"),
    ("editor.replace", "Find and replace text in the file that is open"),
];

/// Read a comma separated list of areas, refusing a name the catalogue has not got.
pub fn areas_named(named: &str) -> Result<Areas, String> {
    Areas::parse(&catalogue::CATALOGUE, named)
}

/// Whether a command is offered as a tool. See [`HELD_BACK`].
pub fn offered(command: &Command) -> bool {
    catalogue::CATALOGUE.offers(command)
}

/// Every command that is offered as a tool.
pub fn commands() -> Vec<&'static Command> {
    catalogue::CATALOGUE.offered()
}

/// The tools, in the shape asked for.
pub fn tools(shape: Shape) -> Vec<Tool> {
    generator::tools(&PROGRAM, shape)
}

/// The same, cut to the areas an agent was equipped with. See [`Areas`].
pub fn tools_in(shape: Shape, areas: &Areas) -> Vec<Tool> {
    generator::tools_in(&PROGRAM, shape, areas)
}

/// The `tools` array `tools/list` answers with, for an agent equipped with some of the areas.
pub fn as_json_in(shape: Shape, areas: &Areas) -> Vec<Value> {
    generator::as_json_in(&PROGRAM, shape, areas)
}

/// The command's first catalogue example, written as the call an area tool takes.
pub fn example_call(command: &'static Command) -> Option<String> {
    generator::example_call(&PROGRAM, command)
}

/// What a tool is called: `unluminous`, `unluminous_<area>` or `unluminous_<area>_<verb>`.
pub fn tool_name(area: &str, verb: &str) -> String {
    generator::tool_name(&PROGRAM, area, verb)
}

/// Turn `tools/call` into the request `unluminous-cli` would have sent.
pub fn resolve(shape: Shape, name: &str, given: &Map<String, Value>) -> Result<Call, Unresolved> {
    generator::resolve(&PROGRAM, shape, name, given)
}

/// The same, for a server equipped with some of the areas.
pub fn resolve_in(
    shape: Shape,
    areas: &Areas,
    name: &str,
    given: &Map<String, Value>,
) -> Result<Call, Unresolved> {
    generator::resolve_in(&PROGRAM, shape, areas, name, given)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use unluminous_control::mcp::tools::{offered_as, timeout_property};

    #[test]
    fn the_grouped_shape_is_worth_the_choice_it_is_the_default_for() {
        // **`task-1984` §3.6.** This module's own comment carried the two shapes' tool counts, byte
        // counts and token counts, and all three were stale twice over within three tickets — the
        // catalogue grows with nearly every one. What is written down now is the thing that is a
        // fact rather than a measurement, and this is it: the grouped shape is a fraction of the
        // context of the every-command shape, and it still names every command.
        //
        // A ratio rather than a figure, so it stays true as the catalogue grows. If one tool an area
        // ever stopped being a clear saving, the default would be the wrong default and this would
        // be the thing to say so.
        let grouped =
            serde_json::to_string(&as_json_in(Shape::Grouped, &crate::mcp::tools::Areas::all()))
                .expect("serialises")
                .len();
        let every =
            serde_json::to_string(&as_json_in(Shape::Every, &crate::mcp::tools::Areas::all()))
                .expect("serialises")
                .len();
        assert!(
            grouped * 2 < every,
            "grouped is {grouped} bytes against every's {every}, which is not a saving worth a default"
        );
        assert!(
            tools(Shape::Grouped).len() * 4 < tools(Shape::Every).len(),
            "one tool an area is {} tools against {} — the areas have stopped grouping anything",
            tools(Shape::Grouped).len(),
            tools(Shape::Every).len()
        );
    }

    /// **Every refusal an area tool can give names the commands it has.** `task-1984` T14.
    ///
    /// Measured rather than reasoned about: the agent study watched a local model ask to change the
    /// theme, call `unluminous_theme` with no arguments, be told it *needs a `command`: which of the
    /// 3 commands to run* — a sentence that says how many there are and not what they are — and send
    /// the same empty call **545 times in 408 seconds** before giving up and shelling out to
    /// `unluminous-cli` instead. A refusal that names nothing is a refusal an agent cannot act on,
    /// which is `task-1804` §4.2's finding one key along.
    /// **No tool schema has a `oneOf`, `anyOf` or `allOf` at its root.** `task-1984` T14.
    ///
    /// A client converts this schema into its provider's tool format before a model sees it, and a
    /// converter that cannot express a root level combinator commonly drops the parameter object
    /// with it -- so the model is told the tool takes nothing and sends `{}` for ever. Measured on
    /// one scenario against a real client: **1,146 calls and 1,145 refusals with a root `oneOf`,
    /// against 3 calls and 1 refusal without it**, the difference being that without it the model
    /// sent `{"command":"set","arguments":{"theme":"..."}}` and the task was done.
    ///
    /// This is the cheap guard. The real one is running `tools/agent-study` against a real client,
    /// because what a converter does with a schema is not visible from inside this crate.
    #[test]
    fn no_tool_schema_combines_at_its_root() {
        for shape in [Shape::Grouped, Shape::Every] {
            for tool in tools(shape) {
                for combinator in ["oneOf", "anyOf", "allOf"] {
                    assert!(
                        tool.schema.get(combinator).is_none(),
                        "{}'s schema has a root {combinator}, which a client may drop along with everything beside it -- see the note in `area_tool`",
                        tool.name
                    );
                }
            }
        }
    }

    #[test]
    fn an_area_tool_refused_without_a_command_says_which_commands_it_has() {
        for tool in tools(Shape::Grouped) {
            let Target::Area(area) = tool.target else { continue };
            let refusal =
                resolve(Shape::Grouped, &tool.name, &Map::new()).expect_err("no command was given");
            for command in catalogue::in_area(area).iter().filter(|command| offered(command)) {
                assert!(
                    refusal.0.contains(command.verb),
                    "{}'s refusal does not name {}: {}",
                    tool.name,
                    command.verb,
                    refusal.0
                );
            }
        }
    }

    #[test]
    fn every_command_is_offered_as_a_tool_in_both_shapes() {
        // The promise of this module. A command added to Unluminous tomorrow is a tool tomorrow, and
        // this is what says so rather than somebody remembering.
        for shape in [Shape::Grouped, Shape::Every] {
            let tools = tools(shape);
            for command in commands() {
                let reached = tools.iter().any(|tool| match tool.target {
                    Target::One(one) => one.wire() == command.wire(),
                    Target::Area(area) => area == command.area,
                    Target::More(_) => false,
                });
                assert!(
                    reached,
                    "{} is not reachable in the {} shape",
                    command.typed(),
                    shape.name()
                );
                let call = resolve(shape, &tool_for(shape, command), &named(shape, command))
                    .unwrap_or_else(|problem| panic!("{}: {}", command.typed(), problem.0));
                assert_eq!(call.command.wire(), command.wire());
            }
        }
    }

    /// The tool a command is reached through, in this shape.
    fn tool_for(shape: Shape, command: &Command) -> String {
        match shape {
            Shape::Grouped => tool_name(command.area, ""),
            Shape::Every => tool_name(command.area, command.verb),
        }
    }

    /// The smallest call that reaches this command. An area tool needs the verb; a command tool is
    /// already the verb, so it needs nothing.
    fn named(shape: Shape, command: &Command) -> Map<String, Value> {
        let mut given = Map::new();
        if shape == Shape::Grouped {
            given.insert("command".to_owned(), json!(command.verb));
        }
        given
    }

    /// Three commands are held back and the list is exactly those three.
    ///
    /// `task-1984` L4 added the second and `task-2278` the third. An exclusion nobody argued about is how "everything is
    /// reachable" quietly stops being true, so the list is asserted rather than trusted, and the
    /// reason for each is beside `offered` itself.
    #[test]
    fn exactly_three_commands_are_held_back_and_each_says_why() {
        let held: Vec<String> = catalogue::COMMANDS
            .iter()
            .filter(|command| !offered(command))
            .map(|command| command.typed())
            .collect();
        assert_eq!(
            held,
            vec!["setup".to_owned(), "mcp serve".to_owned(), "mcp install".to_owned()],
            "the exclusion list has changed"
        );
    }

    /// Every `local: true` command an agent is offered is one the driver really answers.
    ///
    /// `task-1984` L4. `mcp tools`, `mcp config` and `mcp install` were declared local, offered as
    /// tools, answered by neither half, and refused by the window with `unknown-command` -- three
    /// tools that resolve and can never succeed. Two are answered now and the third is held back.
    #[test]
    fn every_local_command_that_is_offered_is_answered_without_a_window() {
        let unanswerable: Vec<String> = catalogue::COMMANDS
            .iter()
            .filter(|command| command.local && offered(command))
            .filter(|command| {
                !crate::mcp::driver::ANSWERED_LOCALLY.contains(&command.wire().as_str())
            })
            // `batch` is local because the client runs its steps, and each step reaches a window
            // the ordinary way; `git diff` runs git in the window's folder. The driver answers both.
            .filter(|command| !matches!(command.wire().as_str(), "batch" | "git.diff"))
            .map(|command| command.typed())
            .collect();
        assert!(
            unanswerable.is_empty(),
            "these are offered as tools and can never succeed: {}",
            unanswerable.join(", ")
        );
        // And nothing in that list names a command that has gone.
        for wire in crate::mcp::driver::ANSWERED_LOCALLY {
            assert!(
                catalogue::find(wire).is_some(),
                "ANSWERED_LOCALLY names `{wire}`, which is not a command"
            );
        }
    }

    #[test]
    fn every_tool_names_a_command_that_exists() {
        for shape in [Shape::Grouped, Shape::Every] {
            for tool in tools(shape) {
                match tool.target {
                    Target::One(command) => {
                        assert!(catalogue::find(&command.wire()).is_some(), "{}", tool.name)
                    }
                    Target::Area(area) => assert!(
                        catalogue::in_area(area).iter().any(|command| offered(command)),
                        "{} names an area with no commands in it",
                        tool.name
                    ),
                    Target::More(id) => assert!(
                        crate::plugins::find(id).is_some_and(|plugin| !plugin.commands.is_empty()),
                        "{}",
                        tool.name
                    ),
                }
            }
        }
    }

    #[test]
    fn no_two_tools_share_a_name_and_every_name_is_one_a_client_will_accept() {
        for shape in [Shape::Grouped, Shape::Every] {
            let mut seen: Vec<String> = Vec::new();
            for tool in tools(shape) {
                assert!(!seen.contains(&tool.name), "two tools are called {}", tool.name);
                assert!(
                    tool.name
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_'),
                    "{} is not a name every client accepts",
                    tool.name
                );
                assert!(!tool.description.is_empty(), "{} has no description", tool.name);
                seen.push(tool.name);
            }
        }
    }

    #[test]
    fn every_argument_and_flag_becomes_a_property_and_a_required_argument_is_required() {
        for tool in tools(Shape::Every) {
            // The plugin tools are one tool a plugin in both shapes (`plugin_tools`).
            let Target::One(command) = tool.target else {
                assert!(
                    matches!(tool.target, Target::More(_)),
                    "{} is neither a command nor a plugin",
                    tool.name
                );
                continue;
            };
            let properties = tool.schema["properties"].as_object().expect("properties");
            for argument in command.arguments {
                assert!(
                    properties.contains_key(argument.name),
                    "{} has no property for {}",
                    tool.name,
                    argument.name
                );
                if argument.required {
                    let required = tool.schema["required"].as_array().expect("required");
                    assert!(
                        required.iter().any(|name| name == argument.name),
                        "{}'s {} should be required",
                        tool.name,
                        argument.name
                    );
                }
            }
            for flag in command.flags {
                let kind = properties[flag.name]["type"].as_str().expect("a type");
                let wanted = if flag.value.is_some() { value_type(flag.kind) } else { "boolean" };
                assert_eq!(kind, wanted, "{}'s --{} is the wrong kind", tool.name, flag.name);
            }
            // Every tool can say which window it means, in both shapes.
            assert!(properties.contains_key("instance"), "{} cannot name an instance", tool.name);
        }
    }

    #[test]
    fn grouped_tools_expose_each_area_argument_and_close_the_nested_object() {
        for tool in tools(Shape::Grouped) {
            let Target::Area(area) = tool.target else { continue };
            let properties = tool.schema["properties"]["arguments"]["properties"]
                .as_object()
                .expect("grouped argument properties");
            assert_eq!(
                tool.schema["properties"]["arguments"]["additionalProperties"],
                json!(false)
            );
            for command in catalogue::in_area(area) {
                if !offered(command) {
                    continue;
                }
                for name in catalogue::value_names(command) {
                    // Under the name the tool offers it as, which for `command` and `arguments` is
                    // not the name the command uses -- see `RENAMED_IN_A_GROUPED_CALL`.
                    let offered = offered_as(name);
                    assert!(properties.contains_key(offered), "{offered} is missing from {area}");
                }
            }
        }
    }

    #[test]
    fn the_editor_group_advertises_file_verb_aliases() {
        let editor = tools(Shape::Grouped)
            .into_iter()
            .find(|tool| tool.name == "unluminous_editor")
            .expect("editor group");
        let verbs = editor.schema["properties"]["command"]["enum"].as_array().expect("verbs");
        for verb in ["open", "reload", "save", "close"] {
            assert!(verbs.iter().any(|value| value == verb), "missing editor alias {verb}");
        }
        assert!(editor.description.contains("aliases for the corresponding tab commands"));
    }

    /// Pin the optional name and the short reasons to choose Unluminous over generic file tools.
    #[test]
    fn the_changed_tools_advertise_the_native_answers_an_agent_cannot_get_from_files() {
        let every = tools(Shape::Every);
        let definition = every
            .iter()
            .find(|tool| tool.name == "unluminous_editor_definition")
            .expect("the definition tool");
        assert!(definition.schema["properties"].get("name").is_some());
        assert!(
            !definition
                .schema
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|required| required.iter().any(|name| name == "name")),
            "the caret stays the default"
        );

        let grouped = tools(Shape::Grouped);
        for name in [
            "unluminous_editor_definition",
            "unluminous_editor_references",
            "unluminous_editor_rename",
        ] {
            let alias = grouped
                .iter()
                .find(|tool| tool.name == name)
                .unwrap_or_else(|| panic!("{name} is a narrow grouped alias"));
            assert!(matches!(alias.target, Target::One(_)), "{name} resolves directly");
        }
        let described = |name: &str, words: &[&str]| {
            let description = grouped
                .iter()
                .find(|tool| tool.name == name)
                .unwrap_or_else(|| panic!("{name} is offered"))
                .description
                .as_str();
            for word in words {
                assert!(description.contains(word), "{name} should name {word}: {description}");
            }
        };
        described("unluminous_editor", &["live open tabs", "comments and strings", "undo step"]);
        described("unluminous_git", &["credential helper", "SSH agent", "hooks"]);
        described("unluminous_explorer", &["live tree", "opens the file in a tab"]);
    }

    #[test]
    fn every_tool_says_how_to_change_the_deadline() {
        // `task-1691`: `timeout` was accepted on every call and written down nowhere, so the agent
        // driving Unluminous found it by reading the parser's source. It is about the call rather than
        // about the command, which is why it is generated beside `instance` rather than added to
        // any command's own list.
        for shape in [Shape::Grouped, Shape::Every] {
            for tool in tools(shape) {
                let properties = tool.schema["properties"].as_object().expect("properties");
                let described = properties
                    .get("timeout")
                    .unwrap_or_else(|| panic!("{} does not say it takes a timeout", tool.name));
                // A command with a `timeout` of its own keeps its own words for it — its help says
                // what it waits for, which is the more useful sentence. Only the generated one has
                // to spell out that it is the call's own deadline.
                let own = matches!(tool.target, Target::One(command) if command.flag("timeout").is_some());
                if !own {
                    assert_eq!(
                        described,
                        &timeout_property(),
                        "{} does not offer the generated timeout",
                        tool.name
                    );
                }
            }
        }
        // A command with a `timeout` of its own keeps its own words for it, rather than having two
        // descriptions of one name.
        let read = tools(Shape::Every)
            .into_iter()
            .find(|tool| tool.name == "unluminous_terminal_read")
            .expect("terminal read");
        let described =
            read.schema["properties"]["timeout"]["description"].as_str().expect("a description");
        assert!(described.contains("--wait-for"), "{described}");
    }

    #[test]
    fn an_area_tool_turns_a_verb_and_a_values_object_into_the_request_the_cli_would_send() {
        let call = resolve(
            Shape::Grouped,
            "unluminous_tab",
            json!({ "command": "open", "arguments": { "path": "README.md" } })
                .as_object()
                .expect("an object"),
        )
        .expect("it resolves");
        assert_eq!(call.command.wire(), "tab.open");
        assert_eq!(call.arguments["path"], json!("README.md"));
        assert_eq!(call.instance, None);
    }

    #[test]
    fn an_editor_file_verb_alias_resolves_to_the_same_tab_command() {
        let call = resolve(
            Shape::Grouped,
            "unluminous_editor",
            json!({ "command": "open", "arguments": { "path": "README.md" } })
                .as_object()
                .expect("an object"),
        )
        .expect("editor open alias");
        assert_eq!(call.command.wire(), "tab.open");
    }

    #[test]
    fn a_narrow_tool_normalises_camel_case_arguments_before_dispatch() {
        let call = resolve(
            Shape::Every,
            "unluminous_terminal_read",
            json!({ "waitFor": "ready" }).as_object().expect("an object"),
        )
        .expect("terminal read");
        assert_eq!(call.arguments.get("wait-for"), Some(&json!("ready")));
    }

    #[test]
    fn an_area_tools_timeout_reaches_the_command_it_names() {
        // It is a property of the call, where the schema puts it, and it used to be dropped on the
        // floor — so a tool call asking to fail fast waited the whole default fifteen seconds.
        let call = resolve(
            Shape::Grouped,
            "unluminous_tab",
            json!({ "command": "list", "timeout": 800 }).as_object().expect("an object"),
        )
        .expect("it resolves");
        assert_eq!(call.arguments["timeout"], json!(800));
        // And a `timeout` the caller put among the command's own values is the command's, so it
        // is not overwritten by the call's.
        let both = resolve(
            Shape::Grouped,
            "unluminous_terminal",
            json!({ "command": "read", "timeout": 800, "arguments": { "timeout": 30000 } })
                .as_object()
                .expect("an object"),
        )
        .expect("it resolves");
        assert_eq!(both.arguments["timeout"], json!(30000));
    }

    /// And in **every** area, not only the one it happened to be tested in.
    ///
    /// `task-1984` L3. A `timeout` from the tool's own top level property is not a key of any
    /// command, and `sibling_keys` takes out the keys that belong to another verb of the area -- so
    /// in the areas where some sibling declares a `timeout` flag and the named command does not, it
    /// was stripped and the agent was told it had been ignored as a key of another verb. The
    /// deadline it set was not used and the sentence it read was about a key it had taken from the
    /// schema. The test above used `tab`, which is one of the areas where it happened to survive.
    #[test]
    fn an_area_tools_timeout_reaches_the_command_it_names_in_every_area() {
        let mut lost = Vec::new();
        for area in catalogue::areas() {
            for command in catalogue::in_area(area) {
                // A command that declares a `timeout` of its own is the case the test above covers.
                if command.flag("timeout").is_some() {
                    continue;
                }
                let given = json!({ "command": command.verb, "timeout": 800 });
                let Ok(call) = resolve(
                    Shape::Grouped,
                    &tool_name(area, ""),
                    given.as_object().expect("an object"),
                ) else {
                    continue;
                };
                if call.arguments.get("timeout") != Some(&json!(800)) {
                    lost.push(format!("{} (ignored: {:?})", command.typed(), call.ignored));
                }
            }
        }
        assert!(
            lost.is_empty(),
            "the tool's own `timeout` did not reach these commands:\n{}",
            lost.join("\n")
        );
    }

    #[test]
    fn a_command_tool_carries_its_own_values_and_never_the_instance() {
        let call = resolve(
            Shape::Every,
            "unluminous_settings_set",
            json!({ "key": "appearance.font.size", "value": 20, "instance": "unluminous" })
                .as_object()
                .expect("an object"),
        )
        .expect("it resolves");
        assert_eq!(call.command.wire(), "settings.set");
        assert_eq!(call.arguments["value"], json!(20));
        assert!(!call.arguments.contains_key("instance"), "the instance is not a command argument");
        assert_eq!(call.instance.as_deref(), Some("unluminous"));
    }

    #[test]
    fn a_hyphenated_verb_becomes_an_underscore_and_still_resolves() {
        let name = tool_name("tab", "save-as");
        assert_eq!(name, "unluminous_tab_save_as");
        let call =
            resolve(Shape::Every, &name, json!({ "path": "x.md" }).as_object().expect("map"))
                .expect("it resolves");
        assert_eq!(call.command.wire(), "tab.save-as");
    }

    #[test]
    fn a_verb_the_area_does_not_have_is_refused_with_the_ones_it_does() {
        let problem = resolve(
            Shape::Grouped,
            "unluminous_tab",
            json!({ "command": "explode" }).as_object().expect("an object"),
        )
        .expect_err("there is no such verb");
        assert!(problem.0.contains("explode"), "{}", problem.0);
        assert!(problem.0.contains("open"), "it should list what there is: {}", problem.0);
    }

    #[test]
    fn the_command_that_starts_a_server_cannot_be_reached_through_a_tool() {
        let problem = resolve(
            Shape::Grouped,
            "unluminous_mcp",
            json!({ "command": "serve" }).as_object().expect("an object"),
        )
        .expect_err("mcp serve is held back");
        assert!(problem.0.contains("serve"), "{}", problem.0);
    }

    /// **The measurement `--areas` exists for.** `task-1804` §4.2: the default preamble is 18% of
    /// the local model's 96k window, spent before a question is asked.
    ///
    /// The ratio is asserted rather than the byte count, for the reason the budget below gives: the
    /// numbers move whenever a summary is reworded, and a test of the constants would be a test of
    /// nothing anybody can see. What has to stay true is that choosing two areas out of twenty is
    /// worth most of the preamble -- measured at the time of writing at 17,930 tokens down to 4,491.
    #[test]
    fn equipping_an_agent_with_two_areas_costs_a_fraction_of_the_whole_catalogue() {
        let everything =
            serde_json::to_string(&as_json_in(Shape::Grouped, &Areas::all())).expect("json");
        let two = areas_named("editor,git").expect("both are areas");
        let narrowed = serde_json::to_string(&as_json_in(Shape::Grouped, &two)).expect("json");
        assert!(
            narrowed.len() * 3 < everything.len(),
            "two areas should cost well under a third of all of them: {} vs {}",
            narrowed.len(),
            everything.len()
        );
    }

    #[test]
    fn naming_no_areas_is_every_area_which_is_what_every_configuration_already_means() {
        assert!(Areas::all().is_everything());
        assert!(areas_named("").expect("empty is fine").is_everything());
        assert_eq!(tools_in(Shape::Grouped, &Areas::all()).len(), tools(Shape::Grouped).len());
        assert_eq!(tools_in(Shape::Every, &Areas::all()).len(), tools(Shape::Every).len());
    }

    /// An agent equipped only with areas that need no window is not offered the window's own tool.
    #[test]
    fn a_search_only_agent_is_offered_the_search_tool_alone() {
        let search = areas_named("search").expect("an area");
        let names: Vec<String> =
            tools_in(Shape::Grouped, &search).into_iter().map(|tool| tool.name).collect();
        assert_eq!(names, ["unluminous_search"]);
        let mut given = Map::new();
        given.insert("command".into(), json!("find"));
        given.insert("query".into(), json!("x "));
        let call =
            resolve_in(Shape::Grouped, &search, "unluminous_search", &given).expect("resolved");
        assert_eq!(
            call.arguments.get("query"),
            Some(&json!("x ")),
            "a key beside `command` is the command's own"
        );
    }

    #[test]
    fn only_the_areas_named_are_offered_and_the_commands_with_no_area_always_are() {
        let two = areas_named("editor,git").expect("both are areas");
        let offered = tools_in(Shape::Grouped, &two);
        let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_str()).collect();
        assert!(names.iter().any(|name| name.contains("editor")), "{names:?}");
        assert!(names.iter().any(|name| name.contains("git")), "{names:?}");
        assert!(!names.iter().any(|name| name.contains("database")), "{names:?}");
        assert!(!names.iter().any(|name| name.contains("debug")), "{names:?}");
        // The commands with no area of their own -- `status`, `launch`, `quit` -- are how an agent
        // finds out what it is looking at, so they are always there however narrow the equipment.
        assert!(
            offered.iter().any(|tool| matches!(tool.target, Target::Area(""))),
            "the arealess tool is always offered: {names:?}"
        );
    }

    /// The narrow semantic tools follow the area they belong to.
    #[test]
    fn the_semantic_tools_go_with_the_editor_and_not_without_it() {
        let editor = areas_named("editor").expect("an area");
        let git = areas_named("git").expect("an area");
        let named = |areas: &Areas| -> Vec<String> {
            tools_in(Shape::Grouped, areas).into_iter().map(|tool| tool.name).collect()
        };
        assert!(
            named(&editor).iter().any(|name| name.contains("definition")),
            "{:?}",
            named(&editor)
        );
        assert!(!named(&git).iter().any(|name| name.contains("definition")), "{:?}", named(&git));
    }

    /// A name that is not an area is refused with the list, rather than dropped.
    ///
    /// Dropped, an agent would be equipped with less than whoever wrote the configuration believed
    /// and nothing anywhere would say so -- which is the rule `Request::from_json` already keeps
    /// about a flag a command does not take.
    #[test]
    fn an_area_this_version_has_not_got_is_refused_with_the_ones_it_has() {
        let problem = areas_named("editor,purple").expect_err("purple is not an area");
        assert!(problem.contains("purple"), "{problem}");
        assert!(problem.contains("editor"), "it lists what there is: {problem}");
        // And a real one is still accepted with odd spacing and case, because a person types both.
        assert_eq!(
            areas_named(" Editor , GIT ").expect("both are areas").names(),
            ["editor".to_owned(), "git".to_owned()]
        );
    }

    /// Calling a tool that was not offered is refused by name rather than answered.
    #[test]
    fn a_tool_that_was_not_offered_is_refused_and_the_refusal_says_what_was() {
        let two = areas_named("editor,git").expect("both are areas");
        let problem = resolve_in(Shape::Grouped, &two, "unluminous_database", &Map::new())
            .expect_err("the database was not offered");
        assert!(problem.0.contains("unluminous_database"), "{}", problem.0);
        assert!(problem.0.contains("editor, git"), "it says what it does have: {}", problem.0);
        // And one that was offered still resolves.
        assert!(resolve_in(
            Shape::Grouped,
            &two,
            "unluminous_git",
            &Map::from_iter([("command".to_owned(), json!("status"))]),
        )
        .is_ok());
    }

    /// **The call that was refused sixty-eight times**, from `task-1804` §4.2's own study run.
    ///
    /// The model asked `plugins run` and filled in `pane`, `show`, `side` and `tab` beside `id` and
    /// `command` — every one a real key of a sibling verb, every one offered by the grouped tool's
    /// own union schema — and `run_cli` refused it. It tried variations of the same call until the
    /// turn ran out, and the whole `database` area went unused.
    #[test]
    fn a_key_the_grouped_schema_offered_is_dropped_with_its_name_rather_than_refusing_the_call() {
        let given = Map::from_iter([
            ("command".to_owned(), json!("run")),
            (
                "arguments".to_owned(),
                json!({
                    "id": "database",
                    "command": "add-source",
                    "pane": "add-source",
                    "show": true,
                    "side": "left",
                    "tab": "sample",
                }),
            ),
        ]);
        let call = resolve(Shape::Grouped, "unluminous_plugins", &given).expect("it resolves now");
        assert_eq!(call.command.typed(), "plugins run");
        assert_eq!(
            call.ignored,
            vec!["pane".to_owned(), "show".to_owned(), "side".to_owned(), "tab".to_owned()],
            "named, in order, so the answer can say which"
        );
        assert!(call.arguments.contains_key("id"), "and what it does take is still there");
        assert!(call.arguments.contains_key("command"));
        for gone in ["pane", "show", "side", "tab"] {
            assert!(!call.arguments.contains_key(gone), "{gone} should have been taken out");
        }
    }

    /// A key that is **nothing at all** is left alone, so `run_cli` still refuses it.
    ///
    /// This is `task-1794`'s rule and the reason the fix above is a filter rather than a relaxation:
    /// a mistyped flag quietly treated as text is a command that did the wrong thing without saying
    /// so. What changed is only that a key the schema itself advertised is no longer a typo.
    #[test]
    fn a_key_that_is_not_in_the_area_at_all_is_still_sent_and_still_refused() {
        let given = Map::from_iter([
            ("command".to_owned(), json!("run")),
            (
                "arguments".to_owned(),
                json!({ "id": "database", "command": "reload", "purple": "yes" }),
            ),
        ]);
        let call = resolve(Shape::Grouped, "unluminous_plugins", &given).expect("it resolves");
        assert!(call.ignored.is_empty(), "nothing was quietly dropped");
        assert!(
            call.arguments.contains_key("purple"),
            "it reaches the window, which refuses it by name"
        );
    }

    /// And a key that is the command's own is never touched, however many siblings share the name.
    #[test]
    fn a_key_the_command_itself_takes_is_kept_even_when_a_sibling_takes_it_too() {
        // `limit` belongs to `editor complete` and to `editor find`, which are siblings.
        let given = Map::from_iter([
            ("command".to_owned(), json!("find")),
            ("arguments".to_owned(), json!({ "text": "draw", "limit": 5 })),
        ]);
        let call = resolve(Shape::Grouped, "unluminous_editor", &given).expect("it resolves");
        assert!(call.ignored.is_empty());
        assert_eq!(call.arguments.get("limit"), Some(&json!(5)));
    }

    /// **The collision that made two plugins unusable**, from `task-1804` §4.2's study run.
    ///
    /// A grouped call is `{ "command": <verb>, "arguments": { … } }`, and `plugins run`'s own
    /// arguments happen to be `command` and `arguments` — so the model could not say both. Across
    /// `s25-database` and `s26-chat` it put the plugin's verb in `pane` and in `tab`, never in
    /// `command`, and neither plugin was ever reached.
    #[test]
    fn a_commands_own_command_argument_is_offered_under_a_name_the_tool_has_not_taken() {
        // The schema offers the safe names and not the colliding ones.
        let tool = tools(Shape::Grouped)
            .into_iter()
            .find(|tool| tool.name == "unluminous_plugins")
            .expect("the plugins tool");
        let inner = tool.schema["properties"]["arguments"]["properties"]
            .as_object()
            .expect("the arguments object");
        assert!(inner.contains_key("verb"), "offered under a name of its own: {inner:?}");
        assert!(inner.contains_key("words"));
        assert!(!inner.contains_key("command"), "and not under the tool's own: {inner:?}");
        assert!(!inner.contains_key("arguments"));
        // And the description says so, because the usage lines above it say `command`.
        assert!(tool.description.contains("`command` as `verb`"), "{}", tool.description);

        // A call written the way the schema says resolves to what the command really takes.
        let given = Map::from_iter([
            ("command".to_owned(), json!("run")),
            (
                "arguments".to_owned(),
                json!({ "id": "database", "verb": "add-source", "words": "sample data/sample.db" }),
            ),
        ]);
        let call = resolve(Shape::Grouped, "unluminous_plugins", &given).expect("it resolves");
        assert_eq!(call.command.typed(), "plugins run");
        assert_eq!(call.arguments.get("command"), Some(&json!("add-source")));
        assert_eq!(call.arguments.get("arguments"), Some(&json!("sample data/sample.db")));
        assert_eq!(call.arguments.get("id"), Some(&json!("database")));
        assert!(call.ignored.is_empty());
    }

    /// A caller that used the real name anyway is believed, so nothing already written breaks.
    #[test]
    fn the_real_names_still_work_when_a_caller_manages_to_send_them() {
        let given = Map::from_iter([
            ("command".to_owned(), json!("run")),
            ("arguments".to_owned(), json!({ "id": "agent-chat", "command": "providers" })),
        ]);
        let call = resolve(Shape::Grouped, "unluminous_plugins", &given).expect("it resolves");
        assert_eq!(call.arguments.get("command"), Some(&json!("providers")));
    }

    #[test]
    fn the_grouped_shape_is_the_cheaper_one_and_still_names_every_command() {
        // The measurement the default rests on, kept as a test so it cannot quietly stop being
        // true. The ratio is asserted, not the byte count: the numbers move whenever a summary is
        // reworded, and a test of the constants would be a test of nothing anybody can see.
        let grouped =
            serde_json::to_string(&as_json_in(Shape::Grouped, &Areas::all())).expect("json");
        let every = serde_json::to_string(&as_json_in(Shape::Every, &Areas::all())).expect("json");
        assert!(
            every.len() > grouped.len() * 2,
            "one tool a command should cost at least twice one tool an area: {} vs {}",
            every.len(),
            grouped.len()
        );
        // 18,511 today. The history is worth keeping, because the ceiling has now moved three
        // times and each move was a real cost being accepted rather than a test being loosened:
        //
        //   11,900   the first measurement, ceiling set at 16,000
        //   16,199   `task-28`'s dozen `plugins` verbs for the Agent-Tasks board; ceiling 17,500
        //   17,535   `task-1804`'s `editor find` and `editor replace`
        //   18,231   the narrow `unluminous_editor_replace` tool, because the study watched a model
        //            reach past `editor replace` for its own `edit` three times running
        //   18,511   the sentence telling a caller what the `plugins` tool renamed, without which
        //            two plugins were unreachable
        //   20,365   `task-1904`'s whole `space` area - twenty three commands for the Base of
        //            Infinite Space. It is one area rather than a handful of verbs added to an
        //            existing one, so the cost is the largest single move this number has made;
        //            `mcp serve --areas` is what an agent that does not need the canvas uses, and
        //            leaving the canvas unreachable from an agent would have been the one thing
        //            this repository's first rule does not allow.
        //
        //   21,284   `task-1905`'s three: `realm here`, which orients an agent running inside a node,
        //            `realm zoom` and `realm address`. Measured rather than estimated, with the ceiling
        //            moved to 22,000 afterwards. Most of it is `realm here` and the two sentences added
        //            to the area's own description saying that `UNLUMINOUS_REALM_NODE` means you are in
        //            a node — and the whole point of those is that they are read *before* a question is
        //            asked. An agent that cannot find out where it is spends nine tool calls and two
        //            shell commands working it out, which is what that ticket measured on a real
        //            `claude`.
        //
        //   22,899   `task-1914`'s seven: the whole `input` area — a pointer and a keyboard that do not
        //            need the window to be in front — and `realm chat`, which drives an Agent Chat node's
        //            own conversation. The ceiling moved to 23,500 afterwards. `input` is what makes a
        //            drag, a right click on a particular row and a press in a text box reachable at all:
        //            before it, the only way to produce one was synthetic operating system input, which
        //            goes to the *foreground* window and therefore took the keyboard out of whatever the
        //            person was typing into — and on Windows switched the virtual desktop with it.
        //   26,381   `task-1922` WP2's `oneOf` branches, one a verb, naming that verb's own required
        //            arguments — before this the schema's only `required` was `["command"]`, so a
        //            model was told which word a verb was and left to find its required arguments
        //            from a refusal. Ceiling moved to 27,000 afterwards.
        //   26,973   `task-1922` WP4's six: `editor comment`, `editor lines`, `editor bracket`,
        //            `editor trim`, `tab reopen` and `action find`. Ceiling moved to 27,500
        //            afterwards — **not** because 26,973 does not fit under 27,000, but because
        //            twenty-seven tokens of headroom is a ceiling that stops the next command
        //            rather than reporting on it, which is the fault the Settings window's own
        //            height records. The six cost about 600 tokens between them; a third of that
        //            came back by shortening the summaries, which is where a summary should be
        //            shortened.
        //   26,996   `task-1922` B13 typing the hundred and fifty-one numeric keys as `integer` or
        //            `number` rather than `string`. Fourteen tokens, because `integer` is one
        //            character longer than `string` and `number` is the same length, so the ceiling
        //            did not move. It is recorded because a reader comparing the number above
        //            against `mcp tools --count` should find the two agree.
        //   23,643   `task-1984` T14 taking the root `oneOf` out again. **3,268 tokens back, 12%**,
        //            and the ceiling comes down to 24,500 with it -- the only entry in this list
        //            that is a saving, and it is a saving because the thing removed was making
        //            every area tool uncallable. `task-1922` WP2 added the branches so a verb's
        //            required arguments were machine readable; a client converting this schema
        //            into its provider's tool format dropped the parameter object along with the
        //            combinator it could not express, so the model was told the tool took nothing
        //            and sent `{}` until its turn was killed. Measured: 1,146 calls and 1,145
        //            refusals on one scenario with the `oneOf`, 3 calls and 1 refusal without it.
        //
        //            Two wrong answers were committed before this one and are recorded because
        //            both looked right. Naming the commands in the refusal rather than counting
        //            them -- a real fault, fixed, and it moved 545 refusals to 1,145. Then making
        //            each branch require its own `command`, which cost 1,485 tokens and changed
        //            904 errors to 540. Neither was the cause. What found the cause was splitting
        //            the calls by which tool they went to, and seeing the client's own `glob` and
        //            `bash` receiving full arguments in the same sessions.
        //   24,601   `task-2063` adding `update install`, `update skip` and `update status`, which is
        //            what makes the notice's two buttons reachable by an agent. Their summaries were
        //            cut to one sentence each first, which took the figure from 24,730 to this, and
        //            the ceiling moves to 25,000 for the rest.
        //   25,241   `task-2139` adding the `search` area's first four verbs, `find`, `files`,
        //            `status` and `serve`: the code index agents use instead of Grep and Glob. The
        //            ceiling moves to 27,000, because the area's other verbs (`def`, `refs`,
        //            `fragment`, `outline`) follow in the same ticket and are recorded below when
        //            they land.
        //   26,987   `task-2202`, `task-2203` and `task-2200` together took it to 27,043, over the
        //            ceiling, with the realm's files, nodes and players and the browser's sessions.
        //            The realm's `play`, `pause` and `volume` summaries were cut to one sentence
        //            each, which brought it back under. The next command added moves this ceiling.
        //   28,190   `task-2220` adding the `notebook` area's thirteen verbs: running cells in a live
        //            Jupyter kernel and reading their outputs back, which no file tool can do. Each
        //            summary was cut to a sentence or two first. The ceiling moves to 29,000.
        //   29,061   `task-2255` adding `browser zoom` and naming a plugin's pane by its id in
        //            `plugins pane`, each cut to one sentence first. The ceiling moves to 30,000.
        //   29,824   `task-2276` adding the `report` area's eight verbs, the Report an Issue modal, each
        //            summary cut to a few words first. Under the ceiling, with 176 tokens to spare.
        //            `task-2280` added `run set` and `pane place`, each cut to one short sentence and one
        //            example, which keeps it under.
        //   30,188   `task-2284` adding `realm shape` for the whiteboard shapes, with `realm add shape`
        //            and the two points `realm connect` takes. Every summary was cut to one sentence
        //            first; a command for a new kind of node cannot fit in the 176 tokens that were
        //            left. The ceiling moves to 31,000.
        //   31,394   `task-2301` adding the `setup` area's five verbs, the Set Up Unluminous dialog. Each
        //            summary is one short sentence and one example; most of the cost is the area tool
        //            itself, which no wording removes. The ceiling moves to 32,000.
        //   37,443   `task-2314` adding a tool for each of the four plugins that draw, generated from
        //            their command tables (about 4,000 tokens: 140 verbs and their summaries), and
        //            `--path` on the 29 editor and fold commands. Measured on the local model, the
        //            plugin tools are what turned the Database, Agent-Chat and chat node cases from
        //            failures into passes. A `Call:` example under every command was measured too and
        //            cost 3,900 tokens for nothing, so it is not here. The ceiling moves to 38,000.
        //   38,142   `task-2314` merged with `task-2270`, whose `folder` and `project` verbs reach the
        //            Agent-Chat and Agent-Tasks tools as well as `plugins run`. The ceiling moves to 39,000.
        //   39,150   `task-2336` adding `tab new`, `explorer templates`, `save-template`, `template-set` and
        //            `template-remove`, the agent's half of file templates and of a tab with no file, each with a
        //            one line summary. The ceiling moves to 40,000.
        //   40,527   `task-2338` adding the Spreadsheet plugin's tool, 61 verbs over Excel workbooks, each
        //            summary cut to its usage line first. A workbook is a new kind of document with its own
        //            vocabulary of cells, formats, sheets, rules and charts, and an agent that cannot see
        //            these verbs would read a .xlsx file as bytes. The ceiling moves to 41,000.
        //   41,636   `task-2341` merged with `task-2338`, adding the Word plugin's tool: 35 verbs, each summary cut
        //            to one line of arguments first, which took 470 tokens off; the rest is the tool and its verb
        //            enum, which no wording removes. The ceiling moves to 42,000.
        //   43,135   `task-2359` adding the Word plugin's round 2 verbs (23 more: pictures, stories, protection,
        //            properties, conversion, AutoSave, the views and print), each summary its arguments in one
        //            line. They are the agent's half of the Word features the round added, and Word's own
        //            verbs are only in the Word tool. The ceiling moves to 44,000.
        //   43,368   `task-2360` adding the Spreadsheet verbs for data tools, outlines, rules, what if,
        //            protection, styles, themes and review (37 verbs, each with a usage line). The ceiling
        //            moves to 45,000.
        //   45,118   `task-2360` adding the chart verbs (16 verbs: `chart` for every type Excel offers, and
        //            `chart-data`, `-move`, `-series`, `-axis`, `-labels`, `-trendline`, `-errors` and the rest),
        //            one for each family of Excel's chart commands, each with a short usage line. Without them an
        //            agent could make a column chart and nothing else. The ceiling moves to 46,000.
        //   46,616   `task-2360` merged with `task-2359`, which carries both rounds: the Word verbs and the
        //            Spreadsheet verbs. The ceiling moves to 47,000.
        //   47,470   `task-2396` adding the Skills Manager's tool, 18 verbs that install agent skills into every
        //            coding agent's skills folder, each summary cut to its usage line first, which took 190
        //            tokens off; the rest is the tool and its verb enum. The ceiling moves to 48,000.
        //   48,372   `task-2597` adding Termoil's panes and themes to the terminal area (8 verbs: `split`, `panes`,
        //            `close-pane`, `focus-pane`, `zoom-pane`, `theme`, `themes` and `keys`, and `--pane` on `send` and
        //            `read`), each summary cut to one sentence first. The ceiling moves to 49,000.
        //   49,003   `task-2786` adding `browser find` and `browser hit` (Find in a page, and asking the platform's
        //            hit test where a click goes), each summary cut to one sentence first. The ceiling moves to
        //            50,000.
        //   50,152   `task-30` adding the `pair` area (12 verbs: `status`, `network`, `test`, `tailscale-serve`,
        //            `offer`, `wait`, `confirm`, `reject`, `cancel`, `devices`, `rename` and `revoke`), the
        //            agent's half of pairing the phone app with the Tasks board, each a short summary. The ceiling
        //            moves to 51,000.
        //   51,012   `task-3224` adding Lean notebooks (`notebook kernel install-lean`, `notebook export lean` and
        //            `notebook new --language lean`), with the kernel's summary made shorter than it was first. The
        //            ceiling moves to 52,000.
        //   `task-3325` adding the `board` area (16 verbs: the Phone and tablet group of Set Up Unluminous and
        //            Settings > Tasks board, one command for each button), together with the `pair` verbs the same
        //            ticket's Pair a Phone screens added. The ceiling moves to 56,000.
        //
        // **The number being hard to hold is itself `task-1804` §4.2's finding**, and what
        // changed with it is that there is now an answer: `mcp serve --areas` equips an agent with
        // the areas it needs and leaves the rest out — the same catalogue at 4,491 tokens for
        // `editor,git` rather than 18,511 for all of it. This ceiling goes on saying when the
        // *default* has grown, which is what it is for; it is no longer the only lever there is.
        assert!(
            grouped.len() / 4 < 56_000,
            "grouped MCP schema exceeded budget: {} bytes",
            grouped.len()
        );
        for command in commands() {
            assert!(
                grouped.contains(command.verb),
                "the grouped description should still name {}",
                command.typed()
            );
        }
    }

    #[test]
    fn a_shape_is_spelled_the_same_everywhere_and_an_unknown_word_is_nothing() {
        assert_eq!(Shape::parse("grouped"), Some(Shape::Grouped));
        assert_eq!(Shape::parse("Every"), Some(Shape::Every));
        assert_eq!(Shape::parse("some"), None);
        assert_eq!(Shape::default().name(), "grouped");
    }

    fn grouped(tool: &str, given: Value) -> Call {
        let Value::Object(given) = given else { panic!("an object") };
        resolve(Shape::Grouped, tool, &given).expect("it resolves")
    }

    /// **A command whose own arguments are called `verb` and `words` keeps them** (`task-2314`).
    /// `realm chat` had its `verb` renamed to `command` and refused, 21 times in one conversation.
    #[test]
    fn realm_chat_keeps_its_own_verb_and_words() {
        let call = grouped(
            "unluminous_realm",
            json!({"command":"chat","arguments":{"node":7,"verb":"state"}}),
        );
        assert_eq!(call.arguments["verb"], "state");
        assert!(!call.arguments.contains_key("command"));
        let call = grouped(
            "unluminous_realm",
            json!({"command":"chat","arguments":{"node":7,"verb":"send","words":"hello there"}}),
        );
        assert_eq!(call.arguments["words"], "hello there");
    }

    /// The names the tool offers `plugins run`'s arguments under are its names wherever they are sent.
    #[test]
    fn plugins_run_takes_its_renamed_keys_beside_command_too() {
        let call = grouped(
            "unluminous_plugins",
            json!({"command":"run","id":"database","verb":"add-source","words":"sample data/sample.db"}),
        );
        assert_eq!(call.arguments["command"], "add-source");
        assert_eq!(call.arguments["arguments"], "sample data/sample.db");
        assert!(call.ignored.is_empty(), "{:?}", call.ignored);
    }

    /// The first word of the rest of the line is the plugin's command, as it is when typed.
    #[test]
    fn a_missing_plugin_command_is_read_from_the_words() {
        let call = grouped(
            "unluminous_plugins",
            json!({"command":"run","arguments":{"id":"agent-chat","words":"providers"}}),
        );
        assert_eq!(call.arguments["command"], "providers");
        assert!(!call.arguments.contains_key("arguments"));
        assert_eq!(call.read_as.len(), 1);
        let call = grouped(
            "unluminous_plugins",
            json!({"command":"run","arguments":{"id":"database","words":"add-source sample data/sample.db"}}),
        );
        assert_eq!(call.arguments["command"], "add-source");
        assert_eq!(call.arguments["arguments"], "sample data/sample.db");
    }

    /// One missing argument and one key the command does not have: the value is read as the argument.
    #[test]
    fn a_value_under_the_wrong_key_fills_the_one_argument_missing() {
        let call =
            grouped("unluminous_tab", json!({"command":"show","arguments":{"path":"src/main.rs"}}));
        assert_eq!(call.arguments["tab"], "src/main.rs");
        assert!(call.read_as[0].contains("as `tab`"), "{:?}", call.read_as);
        // Two strange keys is a guess, and is left to be refused.
        let call = grouped(
            "unluminous_tab",
            json!({"command":"show","arguments":{"path":"a.rs","file":"b.rs"}}),
        );
        assert!(!call.arguments.contains_key("tab"));
    }

    /// **A plugin's tool sends `plugins run` with its id and the verb**, and its verbs are its tool's
    /// enum, so a verb the plugin does not have is refused by name before anything is sent.
    #[test]
    fn a_plugin_tool_is_plugins_run_with_the_plugin_named() {
        for shape in [Shape::Grouped, Shape::Every] {
            for plugin in crate::plugins::PLUGINS {
                let name = tool_name(&plugin.id.replace('-', "_"), "");
                let tool =
                    tools(shape).into_iter().find(|tool| tool.name == name).expect("offered");
                let verbs =
                    tool.schema["properties"]["command"]["enum"].as_array().expect("an enum").len();
                assert_eq!(
                    verbs,
                    plugin.commands.len(),
                    "{name} offers every command its plugin has"
                );
            }
        }
        let call = grouped(
            "unluminous_database",
            json!({"command":"add-source","arguments":{"words":"sample data/sample.db"}}),
        );
        assert_eq!(call.command.typed(), "plugins run");
        assert_eq!(call.arguments["id"], "database");
        assert_eq!(call.arguments["command"], "add-source");
        assert_eq!(call.arguments["arguments"], "sample data/sample.db");
        let refused = resolve(
            Shape::Grouped,
            "unluminous_database",
            &Map::from_iter([("command".to_owned(), json!("add-table"))]),
        );
        assert!(refused.is_err());
    }

    /// Agent-Chat's tool with `node` drives that chat node, through `realm chat`.
    #[test]
    fn the_agent_chat_tool_with_a_node_drives_the_node() {
        let call = grouped(
            "unluminous_agent_chat",
            json!({"command":"send","arguments":{"node":7,"words":"hello there"}}),
        );
        assert_eq!(call.command.typed(), "realm chat");
        assert_eq!(call.arguments["node"], 7);
        assert_eq!(call.arguments["verb"], "send");
        assert_eq!(call.arguments["words"], "hello there");
        let call = grouped("unluminous_agent_chat", json!({"command":"providers"}));
        assert_eq!(call.command.typed(), "plugins run");
        assert_eq!(call.arguments["id"], "agent-chat");
    }

    /// **An area named as the command of the tool with no area is that area's tool** (`task-2314`).
    #[test]
    fn an_area_named_on_the_tool_with_no_area_is_sent_to_that_area() {
        let call = grouped(
            "unluminous",
            json!({"command":"tab","arguments":{"command":"open","arguments":{"path":"README.md"}}}),
        );
        assert_eq!(call.command.typed(), "tab open");
        assert_eq!(call.arguments["path"], "README.md");
        let call = grouped("unluminous", json!({"command":"status"}));
        assert_eq!(call.command.typed(), "status");
    }

    /// **A narrow tool's keys wrapped in `arguments` are read as its keys** (`task-2314`).
    #[test]
    fn a_narrow_tool_reads_keys_wrapped_the_way_an_area_tool_takes_them() {
        let call = grouped(
            "unluminous_editor_replace",
            json!({"command":"replace","arguments":{"text":"teh","with":"the","all":true}}),
        );
        assert_eq!(call.command.typed(), "editor replace");
        assert_eq!(call.arguments["text"], "teh");
        assert_eq!(call.arguments["all"], true);
        assert!(!call.arguments.contains_key("arguments"));
        assert!(!call.arguments.contains_key("command"));
    }
}
