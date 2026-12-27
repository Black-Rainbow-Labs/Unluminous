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

use serde_json::{json, Map, Value};

use crate::catalogue::{self, Catalogue, Command};
use crate::Program;

/// How many tools the catalogue is cut into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// One tool an area, with the area's verbs as an `enum`. One tool per area of the catalogue.
    #[default]
    Grouped,
    /// One tool a command, and per-tool permissions.
    Every,
}

impl Shape {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Grouped => "grouped",
            Shape::Every => "every",
        }
    }

    /// Read a value, or nothing when it is not one of the two — the answer `Suggestions::parse`
    /// gives, for the same reason.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "grouped" | "area" | "areas" => Some(Shape::Grouped),
            "every" | "all" | "command" | "commands" => Some(Shape::Every),
            _ => None,
        }
    }
}

/// What a tool call turns into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// An area tool: the call names the verb.
    Area(&'static str),
    /// One command, named by the tool itself.
    One(&'static Command),
    /// A tool the program adds itself, by the id it gave it. See [`MoreTools`].
    More(&'static str),
}

/// One tool, as `tools/list` describes it and as `tools/call` is resolved against.
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub description: String,
    pub schema: Value,
    pub target: Target,
}

impl Tool {
    /// The object that goes in the `tools` array.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.schema,
        })
    }
}

/// The one command that is not offered as a tool, and why.
///
/// Which areas of the catalogue an agent is equipped with.
///
/// `task-1804` §4.2 measured the cost of being equipped with all of them: the default grouped
/// preamble is **17,535 tokens, 18% of the local model's 96k window**, spent before a question is
/// asked, and `mcp serve` took `--tools grouped|every` and nothing else -- so there was no way to
/// hand an agent the editor and git and leave the database, the debugger and the browser out. For
/// the local lane, which is where this product's agent story is strongest, that was the dominant
/// cost of using it.
///
/// **Empty means all of them**, which is what every existing configuration keeps meaning. It is a
/// filter over the tools rather than a second catalogue: an area that is not equipped is not
/// offered, and calling one is refused by name rather than being quietly answered.
///
/// The narrow semantic tools -- `unluminous_definition` and its two -- follow the area they belong
/// to, which is `editor`. `task-1699` added them so that a dedicated Unluminous answer competes with
/// a generic `grep`, and an agent that was not given the editor has no use for them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Areas(Vec<String>);

impl Areas {
    /// Everything the catalogue has, which is what naming none means.
    pub fn all() -> Self {
        Self(Vec::new())
    }

    /// Read a comma separated list, refusing a name the catalogue has not got.
    ///
    /// Refused rather than ignored, for the reason `Request::from_json` refuses a flag a command
    /// does not take: a name quietly dropped is an agent equipped with less than whoever wrote the
    /// configuration believed, and nothing anywhere would say so.
    /// @param catalogue - whose areas they are
    /// @param named - the list as it was written
    pub fn parse(catalogue: &Catalogue, named: &str) -> Result<Self, String> {
        let mut chosen: Vec<String> = Vec::new();
        for part in named.split(',') {
            let part = part.trim().to_lowercase();
            if part.is_empty() {
                continue;
            }
            if !catalogue.areas().iter().any(|area| *area == part) {
                return Err(format!(
                    "`{part}` is not an area. They are: {}.",
                    catalogue.areas().join(", ")
                ));
            }
            if !chosen.contains(&part) {
                chosen.push(part);
            }
        }
        Ok(Self(chosen))
    }

    /// True when nothing was named, so everything is offered.
    pub fn is_everything(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether this area is offered.
    ///
    /// The commands with no area of their own -- `status`, `launch`, `quit` and the rest of what
    /// `catalogue::in_area("")` holds -- are **always** offered, however narrow the equipment.
    /// They are how an agent finds out what it is looking at and how it reaches the window at all,
    /// and an agent that cannot ask `status` cannot use any of the others.
    ///
    /// **Except when every area named needs no window** (`task-2139`). `search` is answered by the
    /// index host, so an agent equipped with `--areas search` has nothing to ask a window; offering
    /// `status` and `launch` anyway cost about 660 tokens on every turn, and in the code index's first
    /// agent run Claude Haiku 4.5 spent turns asking `status` of three windows it had no use for.
    pub fn includes(&self, catalogue: &Catalogue, area: &str) -> bool {
        let windowless = !self.0.is_empty()
            && self.0.iter().all(|chosen| catalogue.windowless.contains(&chosen.as_str()));
        (area.is_empty() && !windowless)
            || self.0.is_empty()
            || self.0.iter().any(|chosen| chosen == area)
    }

    /// What was named, for a reply that says what it was equipped with.
    pub fn names(&self) -> &[String] {
        &self.0
    }
}

/// The tools, in the shape asked for.
pub fn tools(program: &'static Program, shape: Shape) -> Vec<Tool> {
    tools_in(program, shape, &Areas::all())
}

/// The same, cut to the areas an agent was equipped with. See [`Areas`].
pub fn tools_in(program: &'static Program, shape: Shape, areas: &Areas) -> Vec<Tool> {
    let catalogue = program.catalogue;
    let all = match shape {
        Shape::Grouped => grouped(program),
        Shape::Every => every(program),
    };
    if areas.is_everything() {
        return all;
    }
    all.into_iter()
        .filter(|tool| match tool.target {
            Target::Area(area) => areas.includes(catalogue, area),
            Target::One(command) => areas.includes(catalogue, command.area),
            Target::More(_) => {
                program.more_tools.is_some_and(|more| areas.includes(catalogue, more.area()))
            }
        })
        .collect()
}

/// The `tools` array `tools/list` answers with.
pub fn as_json(program: &'static Program, shape: Shape) -> Vec<Value> {
    as_json_in(program, shape, &Areas::all())
}

/// The same, for an agent equipped with some of the areas.
pub fn as_json_in(program: &'static Program, shape: Shape, areas: &Areas) -> Vec<Value> {
    tools_in(program, shape, areas).iter().map(Tool::to_json).collect()
}

/// One tool an area, the verbs as an `enum` and the usage lines in the description.
fn grouped(program: &'static Program) -> Vec<Tool> {
    let catalogue = program.catalogue;
    let mut out = narrow_tools(program);
    out.extend(more_tools(program));
    let mut areas: Vec<&'static str> = vec![""];
    areas.extend(catalogue.areas());
    for area in areas {
        let commands: Vec<&'static Command> = catalogue
            .in_area(area)
            .into_iter()
            .filter(|command| catalogue.offers(command))
            .collect();
        if commands.is_empty() {
            continue;
        }
        let mut schema_commands = commands.clone();
        let mut verbs: Vec<Value> = commands.iter().map(|command| json!(command.verb)).collect();
        let aliases = || catalogue.aliases.iter().filter(|one| one.area == area);
        for alias in aliases() {
            for verb in alias.verbs {
                if let Some(command) = catalogue.find(&format!("{} {verb}", alias.of)) {
                    schema_commands.push(command);
                    verbs.push(json!(verb));
                }
            }
        }
        let mut description = area_description(catalogue, area, &commands);
        for alias in aliases() {
            description.push_str(&format!("\n{}\n", alias.note));
        }
        // The usage lines above say `command` and `arguments`, because that is what the command line
        // calls them -- and inside *this* call those two names are already taken by the tool itself.
        // Said here rather than left to be worked out: see `RENAMED_IN_A_GROUPED_CALL`.
        let renamed: Vec<String> = RENAMED_IN_A_GROUPED_CALL
            .iter()
            .filter(|(real, _)| {
                commands
                    .iter()
                    .any(|command| command.arguments.iter().any(|argument| argument.name == *real))
            })
            .map(|(real, offered)| format!("`{real}` as `{offered}`"))
            .collect();
        if !renamed.is_empty() {
            description.push_str(&format!(
                "\nInside `arguments`, write {}: the outer `command` and `arguments` are this tool's own.\n",
                renamed.join(" and "),
            ));
        }
        out.push(Tool {
            name: tool_name(program, area, ""),
            title: format!("{}: {}", program.name, (catalogue.area_title)(area)),
            description,
            schema: grouped_schema(program, &schema_commands, verbs),
            target: Target::Area(area),
        });
    }
    out
}

/// Generate the compact schema shared by one grouped area tool.
///
/// The nested object is a union because the selected verb is already an enum. It exposes every
/// catalogue name once, which gives clients completion without repeating a full schema for every
/// verb and keeps the default grouped shape within its context budget.
///
/// A name two verbs both take can carry two different closed sets -- `debug breakpoint`'s `action`
/// and `debug watch`'s `action` are not the same six words -- and the union can only hold one
/// `enum` under one key. The first verb that names it wins, so a later verb's true words can be a
/// narrower set than what the union shows. That is a looser schema for that verb, never a tighter
/// one: nothing the catalogue really accepts is left out, and the usage line in the description
/// still says the words that verb actually takes.
fn grouped_schema(program: &Program, commands: &[&'static Command], verbs: Vec<Value>) -> Value {
    let mut arguments = Map::new();
    for command in commands {
        for argument in command.arguments {
            // Under a name that cannot be mistaken for the tool's own. See
            // `RENAMED_IN_A_GROUPED_CALL`.
            arguments
                .entry(offered_as(argument.name).to_owned())
                .or_insert_with(|| argument_property(program.catalogue, argument));
        }
        for flag in command.flags {
            arguments.entry(flag.name.to_owned()).or_insert_with(|| {
                let kind = if flag.value.is_some() { value_type(flag.kind) } else { "boolean" };
                json!({ "type": kind })
            });
        }
    }
    // **An area tool's schema has no `oneOf`, and that is the difference between a tool a model can
    // call and one it cannot.** `task-1984` T14.
    //
    // `task-1922` WP2 put one branch a verb here, so that a verb's own required arguments were
    // machine readable and not only written in the description. It is a good idea and it cost the
    // whole grouped surface, because a client turns this schema into its provider's tool format
    // before a model ever sees it -- and a converter that cannot express a root level `oneOf`
    // commonly drops the parameter object along with it. The model is then told the tool takes
    // nothing, so it sends `{}`; it is refused; and it sends `{}` again, because nothing it has
    // been shown says there is anything else to send.
    //
    // Measured on a real client rather than reasoned about, which took three attempts because the
    // first two explanations were wrong. `s31-theme`, one scenario, one local model:
    //
    //   with `oneOf`      1,146 calls   1,145 refused   527s   every one `{}`
    //   without it            3 calls        1 refused    70s   `{"command":"list"}`, then
    //                                                           `{"command":"set","arguments":
    //                                                            {"theme":"themes-bundle-1/monokai-pro"}}`
    //
    // The two explanations that were wrong are worth knowing, because both looked right. The
    // refusal said how *many* commands a tool had and not *which*, which is a real fault and was
    // fixed -- and naming them changed the count from 545 refusals to 1,145, because the model had
    // never been failing to choose a command; in `s30-board` it wrote all ten into its own notes a
    // line before sending `{}` again. Then each `oneOf` branch turned out to constrain `command`
    // only where `command` was present, so every branch accepted `{}` on its own -- also true, also
    // fixed, and re-running the board scenario against it gave 540 calls and 540 errors. What
    // separated the diagnosis from the guesses was splitting the calls by which tool they went to:
    // in the same sessions opencode's own `glob` and `bash` were receiving full arguments while
    // every Unluminous tool received `{}`, so the model could plainly emit arguments and was not
    // emitting them here. `oneOf` is the one structural thing these schemas had that those did not.
    //
    // **What is given up, and why it is affordable.** Without the branches a verb's required
    // arguments are no longer stated in the schema. They are still in the description, which
    // carries every command's usage line -- that is where `task-1922` WP2 found them before it
    // added the duplicate -- and `run_cli` still refuses a call that omits one, naming it. So the
    // information survives in the two places a model actually reads and the one place that
    // enforces it. A tool that cannot be called at all states nothing.
    //
    // **Do not put a `oneOf`, `anyOf` or `allOf` at the root of a tool schema again** without
    // running `tools/agent-study` against a real client afterwards.
    json!({
        "type": "object",
        "properties": {
            "command": {
                "type": "string",
                "enum": verbs,
                "description": "Which command to run. The usage lines in the description say what each one takes.",
            },
            "arguments": {
                "type": "object",
                "description": "Named values from the selected command's usage line. A switch is true.",
                "properties": arguments,
                "additionalProperties": false,
            },
            "instance": instance_property(program),
            "timeout": timeout_property(),
        },
        "required": ["command"],
        "additionalProperties": false,
    })
}

/// The tools a program names in `Catalogue::narrow`: one command each, titled by the job it does.
///
/// `task-1699` measured that a broad area tool does not reliably compete with a dedicated general tool merely
/// because its long description is better. What competes is an equally specific name, so a command an agent has a
/// general tool for already gets one. Each costs about 700 tokens of the default preamble, so the list is short.
fn narrow_tools(program: &'static Program) -> Vec<Tool> {
    let catalogue = program.catalogue;
    let narrow = |command: &&'static Command| {
        catalogue.narrow.iter().any(|(wire, _)| *wire == command.wire())
    };
    catalogue
        .offered()
        .into_iter()
        .filter(narrow)
        .map(|command| command_tool(program, command))
        .collect()
}

/// What the agent reads instead of `docs/commands.md`: the area's own paragraph, then one usage
/// line and one summary a command.
fn area_description(
    catalogue: &Catalogue,
    area: &'static str,
    commands: &[&'static Command],
) -> String {
    let mut out = String::new();
    out.push_str((catalogue.area_note)(area));
    out.push_str("\n\nCommands:\n\n");
    for command in commands {
        out.push_str("  ");
        out.push_str(&command.usage_line());
        out.push_str("\n      ");
        out.push_str(command.summary);
        out.push('\n');
    }
    out
}

/// The command's first catalogue example, written as the call an area tool takes: what a refusal
/// shows so the next call can be written right.
///
/// **In a refusal and not in every description, which was measured** (`task-2314`). A usage line is
/// the command line's shape, and the call is `{"command":"open","arguments":{"path":"README.md"}}`, so
/// one real call beside each usage line looked like the translation a model needs; Anthropic measured
/// examples raising accuracy on complex parameters from 72% to 90%. On the local model it did not
/// help: one example under each of 214 commands cost about 3,900 tokens of every request, made each
/// case slower (38 to 45 seconds) and moved neither `clean` nor the refusals outside their noise. The
/// model's keys were already right on ordinary commands. A refusal is read only when a call failed,
/// which is when an example is worth its words. It is parsed by the client's own parser, so it says
/// exactly what `unluminous-cli` would send, and it cannot drift from the catalogue.
pub fn example_call(program: &Program, command: &'static Command) -> Option<String> {
    let parsed: Vec<Map<String, Value>> = command
        .examples
        .iter()
        .filter_map(|example| {
            let words = crate::parse::shell_words(example);
            let typed = crate::parse::parse(program, words.get(1..)?).ok()?;
            (typed.command.map(|found| found.wire()) == Some(command.wire()))
                .then_some(typed.arguments)
        })
        .collect();
    // The first example that shows an argument, because a bare verb is the one call a model
    // already gets right.
    let arguments = parsed.iter().find(|arguments| !arguments.is_empty()).or(parsed.first())?;
    let mut written = Vec::new();
    for (key, value) in arguments {
        let value = typed_like_the_schema(command, key, value.clone());
        written.push(format!("{}:{}", json!(offered_as(key)), value));
    }
    // A verb that takes nothing needs no example: the usage line already says all there is.
    if written.is_empty() {
        return None;
    }
    // Written by hand so `command` comes first, which is the order a model reads and writes it in;
    // `serde_json`'s map sorts its keys.
    Some(format!("{{\"command\":{},\"arguments\":{{{}}}}}", json!(command.verb), written.join(",")))
}

/// A value from a parsed command line, as the tool's schema types it: the command line has only
/// words, and a key the schema calls an integer should be shown as one.
fn typed_like_the_schema(command: &Command, key: &str, value: Value) -> Value {
    let kind = command
        .arguments
        .iter()
        .find(|argument| argument.name == key)
        .map(|argument| argument.kind)
        .or_else(|| command.flag(key).map(|flag| flag.kind));
    let Value::String(text) = &value else { return value };
    match kind {
        Some(catalogue::Kind::Whole) => text.parse::<i64>().map(|n| json!(n)).unwrap_or(value),
        Some(catalogue::Kind::Number) => text.parse::<f64>().map(|n| json!(n)).unwrap_or(value),
        _ => value,
    }
}

/// One tool a command, every argument and every flag a property of its own.
fn every(program: &'static Program) -> Vec<Tool> {
    let offered = program.catalogue.offered();
    let mut out: Vec<Tool> =
        offered.into_iter().map(|command| command_tool(program, command)).collect();
    out.extend(more_tools(program));
    out
}

/// Tools a program has that are not commands of its catalogue.
///
/// Unluminous has one for each plugin that draws, whose verbs are the plugin's own commands. A call to one is still
/// turned into a command of the catalogue, so it goes down the road every other command does.
pub trait MoreTools: Sync {
    /// The area these tools are offered with, so an agent not equipped with it is not given them.
    fn area(&self) -> &'static str;

    /// The tools, each with [`Target::More`] and an id of its own.
    fn tools(&self, program: &'static Program) -> Vec<Tool>;

    /// Turn a call to one of them into the command it is.
    /// @param id - the id in the tool's [`Target::More`]
    /// @param name - the tool's name, for a refusal
    /// @param given - what the call was given
    /// @param instance - the window it named
    fn call(
        &self,
        id: &'static str,
        name: &str,
        given: &Map<String, Value>,
        instance: Option<String>,
    ) -> Result<Call, Unresolved>;
}

/// The program's own tools, or none.
fn more_tools(program: &'static Program) -> Vec<Tool> {
    program.more_tools.map(|more| more.tools(program)).unwrap_or_default()
}

/// Describe one catalogue command as a narrow MCP tool with named arguments.
fn command_tool(program: &Program, command: &'static Command) -> Tool {
    Tool {
        name: tool_name(program, command.area, command.verb),
        title: intent(program, command),
        description: command_description(program, command),
        schema: command_schema(program, command),
        target: Target::One(command),
    }
}

/// What the tool is *for*, in the title, rather than what it is called.
///
/// `task-1699`'s finding, applied: a chooser deciding between `edit` and `Unluminous: editor replace` is comparing a
/// verb with a path, and one deciding between `edit` and `Find and replace text in the open file` is comparing two
/// descriptions of a job. Only the commands in `Catalogue::narrow` compete with a general tool a model already has;
/// everything else keeps the plain name.
fn intent(program: &Program, command: &'static Command) -> String {
    let wire = command.wire();
    match program.catalogue.narrow.iter().find(|(narrow, _)| *narrow == wire) {
        Some((_, said)) => format!("{said} ({}: {})", program.name, command.typed()),
        None => format!("{}: {}", program.name, command.typed()),
    }
}

fn command_description(program: &Program, command: &Command) -> String {
    let mut out = String::from(command.summary);
    out.push_str("\n\nUsage: ");
    out.push_str(&program.usage(command));
    if !command.examples.is_empty() {
        out.push_str("\n\nExamples:\n");
        for example in command.examples {
            out.push_str("  ");
            out.push_str(example);
            out.push('\n');
        }
    }
    out
}

/// The schema for one command: a required argument is required, a flag with a value is a string and
/// a flag without one is a boolean, and every property carries the help the catalogue gives it.
fn command_schema(program: &Program, command: &Command) -> Value {
    let mut properties = Map::new();
    let mut required: Vec<Value> = Vec::new();
    for argument in command.arguments {
        let mut help = String::from(argument.help);
        if argument.rest {
            help.push_str(
                " It is the rest of the line, so it may hold spaces and needs no quoting.",
            );
        }
        let mut schema = argument_property(program.catalogue, argument);
        schema["description"] = json!(help);
        properties.insert(argument.name.to_owned(), schema);
        if argument.required {
            required.push(json!(argument.name));
        }
    }
    for flag in command.flags {
        let described = match flag.value {
            Some(_) => json!({ "type": value_type(flag.kind), "description": flag.help }),
            None => json!({ "type": "boolean", "description": flag.help }),
        };
        properties.insert(flag.name.to_owned(), described);
    }
    properties.insert("instance".to_owned(), instance_property(program));
    // Not for a command that already has a `timeout` of its own: there the flag's own help says
    // what it waits for, and a second description of one name would be two answers to one question.
    // The call's deadline follows it — `mcp::driver::timeout_for` — so nothing is lost.
    properties.entry("timeout".to_owned()).or_insert_with(timeout_property);
    let mut schema = json!({
        "type": "object",
        "properties": Value::Object(properties),
        "additionalProperties": false,
    });
    if !required.is_empty() {
        schema["required"] = Value::Array(required);
    }
    schema
}

/// The schema for one argument on its own: narrowed to an `enum` of its
/// [`catalogue::Argument::values`] when it has any, and otherwise typed by its
/// [`catalogue::Kind`]. Shared by `command_schema` and `grouped_schema`, so the two shapes cannot
/// narrow a closed argument two different ways.
fn argument_property(catalogue: &Catalogue, argument: &catalogue::Argument) -> Value {
    // The command line takes a list as one string with an item a line, and a tool call as an array.
    if catalogue.lists.contains(&argument.name) {
        return json!({ "type": "array", "items": { "type": "string" } });
    }
    if argument.values.is_empty() {
        json!({ "type": value_type(argument.kind) })
    } else {
        json!({ "type": "string", "enum": argument.values })
    }
}

/// What JSON Schema calls a [`catalogue::Kind`].
///
/// A numeric key says so rather than saying `string`, so a model is stopped by its own client before
/// it sends a word where a number belongs — which is the half of `task-1922` B13 that happens before
/// anything reaches the window. `wrong_numbers` is the half that happens when one arrives anyway.
pub fn value_type(kind: catalogue::Kind) -> &'static str {
    match kind {
        catalogue::Kind::Text => "string",
        catalogue::Kind::Whole => "integer",
        catalogue::Kind::Number => "number",
    }
}

/// The first of the two properties every tool has, in both shapes.
///
/// A project is a window — `File -> New Window` starts a second process — so several Unluminous windows run at
/// once and a call may have to say which one it means.
pub fn instance_property(program: &Program) -> Value {
    json!({
        "type": "string",
        "description": format!("Which running {} to drive: its process id, its port, or any part of its project's path. Only needed when several are running; with one, leave it out.", program.name),
    })
}

/// The second, and it is here because it was written down nowhere at all.
///
/// `timeout` is accepted on every call and has been since the channel was written, but it is a
/// global flag of the command line rather than part of any usage line, so no tool description
/// mentioned it — and `task-1691`'s agent found it only by reading `unluminous-cli/src/parse.rs`. It
/// belongs beside `instance` for the same reason `instance` is there: it is about the call rather
/// than about the command, so it is generated once and every tool has it.
/// It is kept short on purpose. Every word here is paid eighteen times in the default shape and a
/// hundred and thirty-six times in the other, so this is a sentence rather than a paragraph:
/// measured against the catalogue as it is, the grouped shape went from 43,364 bytes to 47,684, and
/// a first, fuller wording of it cost 49,250. `unluminous-cli mcp tools --count` is how that is measured
/// again.
pub fn timeout_property() -> Value {
    json!({
        "type": "integer",
        "description": "How long to wait for an answer, in milliseconds. 15000 by default: raise it for something slow, lower it to fail fast. A command with a --timeout of its own waits for that, and this outlasts it.",
    })
}

/// What a tool is called.
///
/// `unluminous` for the commands with no area, `unluminous_<area>` for an area, `unluminous_<area>_<verb>` for one
/// command. Hyphens become underscores because Claude Code accepts only letters, numbers, hyphens
/// and underscores in a tool name and reads a hyphen in a name as its own separator.
pub fn tool_name(program: &Program, area: &str, verb: &str) -> String {
    let mut name = String::from(program.tool_prefix);
    for part in [area, verb] {
        if part.is_empty() {
            continue;
        }
        name.push('_');
        name.push_str(&part.replace('-', "_"));
    }
    name
}

/// Why a tool call could not be turned into a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved(pub String);

/// A tool call, ready to be sent down the control channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub command: &'static Command,
    /// Exactly what goes in the request's `arguments`.
    pub arguments: Map<String, Value>,
    /// Which Unluminous the caller asked for, if it named one.
    pub instance: Option<String>,
    /// Keys that belonged to a **sibling verb of the same area tool** and were left out.
    ///
    /// See [`sibling_keys`]. Reported in the tool's answer rather than silently dropped, because a
    /// caller that meant them should find out.
    pub ignored: Vec<String>,
    /// Keys read under another name than the one they were sent with, said in the answer: a
    /// positional value given under a sibling verb's key, or the first word of the rest of the line
    /// taken as the command it names. See [`stand_in`] and [`shift_positionals`].
    pub read_as: Vec<String>,
}

/// Turn `tools/call` into the request `unluminous-cli` would have sent.
///
/// The two shapes differ in one line: an area tool takes the verb from `command` and the values
/// from `arguments`, and a command tool takes the values from the call itself. Everything after
/// that is the same, which is why there is one function rather than two.
pub fn resolve(
    program: &'static Program,
    shape: Shape,
    name: &str,
    given: &Map<String, Value>,
) -> Result<Call, Unresolved> {
    resolve_in(program, shape, &Areas::all(), name, given)
}

/// The same, for a server equipped with some of the areas.
///
/// A tool that was not offered is refused **by name**, rather than being answered because the
/// catalogue still has it: an agent that guessed at a tool it was never given should be told so,
/// which is `task-1804` §7.2's rule about a command that could not do what it was asked.
pub fn resolve_in(
    program: &'static Program,
    shape: Shape,
    areas: &Areas,
    name: &str,
    given: &Map<String, Value>,
) -> Result<Call, Unresolved> {
    let catalogue = program.catalogue;
    let Some(tool) = tools_in(program, shape, areas).into_iter().find(|tool| tool.name == name)
    else {
        let equipped = match areas.is_everything() {
            true => String::new(),
            false => format!(" This server is equipped with: {}.", areas.names().join(", ")),
        };
        return Err(Unresolved(format!(
            "There is no tool called `{name}`. `tools/list` names them all.{equipped}"
        )));
    };
    let instance = given.get("instance").and_then(Value::as_str).map(str::to_owned);
    match tool.target {
        Target::One(command) => {
            let mut given = given.clone();
            // **A narrow tool's keys wrapped in `arguments` are its keys** (`task-2314`). The area
            // tools take that shape, so a model that has just called one writes `editor_replace` the
            // same way, and was refused three times in one case for having no arguments.
            let declares = |name: &str| {
                command.arguments.iter().any(|argument| argument.name == name)
                    || command.flag(name).is_some()
            };
            if !declares("command")
                && given.get("command").and_then(Value::as_str) == Some(command.verb)
            {
                given.remove("command");
            }
            if !declares("arguments") {
                if let Some(Value::Object(inside)) = given.remove("arguments") {
                    for (key, value) in inside {
                        given.entry(key).or_insert(value);
                    }
                }
            }
            let mut arguments = catalogue::normalise_arguments(given);
            arguments.remove("instance");
            Ok(Call { command, arguments, instance, ignored: Vec::new(), read_as: Vec::new() })
        }
        Target::More(id) => match program.more_tools {
            Some(more) => more.call(id, name, given, instance),
            None => Err(Unresolved(format!("There is no tool called `{name}`."))),
        },
        Target::Area(area) => {
            // **Both refusals name the commands** (`task-1984` T14). The one below always did; this
            // one said only how many there were, and the agent study measured what that costs: a
            // local model asked to change the theme called `unluminous_theme` with no arguments and
            // was told it *needs a command*, without being told what one is — and it sent the same
            // empty call **545 times in 408 seconds** before giving up and shelling out to
            // `unluminous-cli` instead. `task-1804` §4.2 measured the same shape one key along, where
            // a refusal that did not name the keys cost the whole `database` area, and the answer
            // there was the same: say what it takes.
            let verbs = || {
                catalogue
                    .in_area(area)
                    .iter()
                    .filter(|command| catalogue.offers(command))
                    .map(|command| command.verb)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            // With one whole call to copy, because the commonest way to leave `command` out is to
            // send `arguments` alone (`task-2314`).
            let shown = || {
                catalogue
                    .in_area(area)
                    .into_iter()
                    .filter(|command| catalogue.offers(command))
                    .find_map(|command| example_call(program, command))
                    .map(|call| format!(" A call looks like: {call}"))
                    .unwrap_or_default()
            };
            let Some(verb) = given.get("command").and_then(Value::as_str) else {
                return Err(Unresolved(format!(
                    "`{name}` needs a `command`, which is one of: {}.{}",
                    verbs(),
                    shown()
                )));
            };
            // **The tool with no area, given an area's name, is that area's tool** (`task-2314`). A
            // model that lost track of the tool names sends `{"command":"tab","arguments":{"command":
            // "open",...}}` to `unluminous`; there is one reading of that, so it is sent on.
            if area.is_empty() && catalogue.find(verb).is_none() {
                let inner = tool_name(program, verb, "");
                if let Some(Value::Object(inside)) = given.get("arguments") {
                    if inside.contains_key("command") && inner != name {
                        let mut forwarded = inside.clone();
                        for key in ["instance", "timeout"] {
                            if let Some(value) = given.get(key) {
                                forwarded.entry(key.to_owned()).or_insert(value.clone());
                            }
                        }
                        return resolve_in(program, shape, areas, &inner, &forwarded);
                    }
                }
            }
            let wanted = if area.is_empty() { verb.to_owned() } else { format!("{area}.{verb}") };
            let Some(command) = catalogue.find(&wanted).filter(|command| catalogue.offers(command))
            else {
                return Err(Unresolved(format!(
                    "`{verb}` is not one of {name}'s commands. They are: {}.",
                    verbs()
                )));
            };
            let mut arguments = match given.get("arguments") {
                // The leading dashes come off here rather than only at the window's front door,
                // because the driver reads some of these names itself — `timeout` for how long to
                // wait and `no-wait` for whether to wait at all — and it has to see the same names
                // the window will. An agent writing a call from the usage line sends `--timeout`.
                Some(Value::Object(map)) => catalogue::normalise_arguments(map.clone()),
                // An absent or null `arguments` is an empty one, exactly as it is on the wire, so a
                // command that takes nothing is called with the verb alone.
                None | Some(Value::Null) => Map::new(),
                Some(_) => {
                    return Err(Unresolved(
                        "`arguments` has to be an object of named values.".to_owned(),
                    ))
                }
            };
            // An area tool's `timeout` is a property of the call, beside `command` and `instance`,
            // rather than one of the values in `arguments` — which is where the schema says to put
            // it and where an agent will. Carried across so `driver::timeout_for` sees it at all:
            // it was silently dropped, so a tool call asking to fail fast waited the whole default
            // fifteen seconds. A `timeout` the caller put in `arguments` is the command's own and
            // wins, because that is the one the window reads.
            // **Taken out before `sibling_keys` runs and put back afterwards** (`task-1984` L3). A
            // `timeout` that came from the tool's own top level property is not a key of any command
            // -- it is the call's, beside `command` and `instance` -- so in the eight areas of
            // twenty-eight where some *sibling* verb declares a `timeout` flag and this one does not,
            // `sibling_keys` stripped it and told the agent it had been ignored as a key of another
            // verb. So the deadline an agent set was not used, and the sentence it read back was
            // about a key it had taken from the tool's own schema.
            let own_timeout = match arguments.contains_key("timeout") {
                // A `timeout` the caller put inside `arguments` is the command's own and is left to
                // be judged like any other key of its.
                true => None,
                false => given.get("timeout").cloned(),
            };
            // **Keys put beside `command` rather than inside `arguments` are the command's too**
            // (`task-2139`). A model reads the schema's `arguments` object and still writes
            // `{"command":"find","query":"…"}`: measured in the code index's first agent run, Claude
            // Haiku 4.5 made every one of 104 calls that way, and every one was refused as having no
            // query, so the agent searched for nothing and guessed paths instead. A key this command
            // names is moved into `arguments` unless `arguments` already has it; any other key is
            // reported back as ignored, so a caller who meant it finds out.
            let mut beside = Vec::new();
            let loose: Map<String, Value> = given
                .iter()
                .filter(|(key, _)| {
                    !matches!(key.as_str(), "command" | "arguments" | "instance" | "timeout")
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            for (key, value) in catalogue::normalise_arguments(loose) {
                // A key is the command's by its own name or by the name this tool offers it under
                // (`verb` for `plugins run`'s `command`), which is how the schema showed it.
                let real = real_name(command, &key);
                let named = command.arguments.iter().any(|argument| argument.name == real)
                    || command.flag(real).is_some();
                match named {
                    true => {
                        arguments.entry(key).or_insert(value);
                    }
                    false => beside.push(key),
                }
            }
            // The two names the tool used for itself, put back to what the command calls them.
            unrename(command, &mut arguments);
            let mut read_as = shift_positionals(command, &mut arguments);
            read_as.extend(stand_in(command, &mut arguments));
            let mut ignored = sibling_keys(catalogue, area, command, &mut arguments);
            ignored.extend(beside);
            if let Some(timeout) = own_timeout {
                arguments.insert("timeout".to_owned(), timeout);
            }
            Ok(Call { command, arguments, instance, ignored, read_as })
        }
    }
}

/// The two names a grouped area tool uses for itself, and what a command's own argument of that name
/// is offered as instead.
///
/// **A collision that made two plugins unusable.** A grouped tool's call is
/// `{ "command": <verb>, "arguments": { … } }` — and `plugins run`'s own arguments are, by an
/// accident of naming, `command` (which of the plugin's commands to run) and `arguments` (the rest
/// of the line). So the nested `command` and the outer `command` are different things with one name,
/// and `task-1804` §4.2 watched a local model fail to express both across two scenarios: in
/// `s25-database` and `s26-chat` it put the plugin's verb in `pane`, in `tab`, anywhere but the key
/// it had already used, and never once added a data source or read the chat pane.
///
/// So inside a grouped call those two are offered under names that cannot collide, and mapped back
/// here. **The command line and the wire are unchanged** — `plugins run` still takes `command` and
/// `arguments`, `docs/commands.md` still says so, and every example still runs. What changed is only
/// the shape of one tool's schema, which is generated and is read fresh from `tools/list` every time
/// a client connects.
const RENAMED_IN_A_GROUPED_CALL: [(&str, &str); 2] = [("command", "verb"), ("arguments", "words")];

/// The name a command's argument is offered under inside a grouped area tool.
pub fn offered_as(name: &str) -> &str {
    RENAMED_IN_A_GROUPED_CALL
        .iter()
        .find(|(real, _)| *real == name)
        .map(|(_, offered)| *offered)
        .unwrap_or(name)
}

/// The name a key sent to an area tool means for this command: the command's own name when the key
/// is the name the tool offers it under, and the key itself otherwise.
fn real_name<'a>(command: &Command, key: &'a str) -> &'a str {
    RENAMED_IN_A_GROUPED_CALL
        .iter()
        .find(|(real, offered)| {
            *offered == key && declares(command, real) && !declares(command, offered)
        })
        .map(|(real, _)| *real)
        .unwrap_or(key)
}

/// Whether a command has an argument or a flag of this name.
fn declares(command: &Command, name: &str) -> bool {
    command.arguments.iter().any(|argument| argument.name == name) || command.flag(name).is_some()
}

/// Put the renamed keys back to what the command really calls them.
///
/// **Only for a command that has an argument of the real name** (`task-2314`). The rename was applied
/// to every command, so `realm chat`, whose own arguments are called `verb` and `words`, had its
/// `verb` turned into `command` and then refused as not a key of `realm chat`. Every spelling an
/// agent could send was refused: the agent study measured 21 refusals in one conversation before the
/// model gave up and answered about the wrong chat.
fn unrename(command: &Command, arguments: &mut Map<String, Value>) {
    for (real, offered) in RENAMED_IN_A_GROUPED_CALL {
        if !declares(command, real) || declares(command, offered) {
            continue;
        }
        if arguments.contains_key(real) {
            // The caller used the real name and got away with it, which happens when the outer key
            // was not in its way. Believed as it stands -- and the alias goes with it, because a call
            // carrying both `command` and `verb` was otherwise refused for the schema's **own** key,
            // which is the one key an agent cannot be blamed for sending (`task-1984` L14).
            arguments.remove(offered);
            continue;
        }
        if let Some(value) = arguments.remove(offered) {
            arguments.insert(real.to_owned(), value);
        }
    }
}

/// Fill a required argument that was left out from the words of the rest of the line, the way the
/// command line reads them.
///
/// `plugins run <id> <command> [arguments]` typed as `plugins run agent-chat providers` gives
/// `providers` to `command`. Sent as a tool call with `{"id":"agent-chat","words":"providers"}`, the
/// same words were refused with "Say which command", four times in one conversation of the agent
/// study (`task-2314`). So a required argument before the rest of the line takes the rest's first
/// word when nothing else gave it one, which is what the same words typed would have done.
fn shift_positionals(command: &Command, arguments: &mut Map<String, Value>) -> Vec<String> {
    let Some(rest) = command.arguments.iter().position(|argument| argument.rest) else {
        return Vec::new();
    };
    let rest_name = command.arguments[rest].name;
    let mut said = Vec::new();
    for argument in &command.arguments[..rest] {
        if !argument.required || arguments.contains_key(argument.name) {
            continue;
        }
        let Some(Value::String(text)) = arguments.get(rest_name).cloned() else { break };
        let text = text.trim();
        let (first, remainder) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        if first.is_empty() {
            break;
        }
        arguments.insert(argument.name.to_owned(), json!(first));
        match remainder.trim().is_empty() {
            true => arguments.remove(rest_name),
            false => arguments.insert(rest_name.to_owned(), json!(remainder.trim())),
        };
        said.push(format!(
            "read `{first}` from `{}` as `{}`",
            offered_as(rest_name),
            offered_as(argument.name)
        ));
    }
    said
}

/// Give a required argument that was left out the value sent under a key this command does not have,
/// when there is exactly one of each.
///
/// `tab show <tab>` sent as `{"path":"src/main.rs"}` names the tab perfectly well under the wrong
/// key, and was refused with "Say which tab" (`task-2314`). The command line has no keys for
/// positional words at all, so a value with one obvious home is put there and the answer says so.
/// Two missing arguments or two strange keys is a guess, and is left to be refused.
fn stand_in(command: &Command, arguments: &mut Map<String, Value>) -> Vec<String> {
    // A required argument first; with none missing, the one positional the call left out, because
    // `tab close {"path": "src/main.rs"}` otherwise closed the tab that was showing and said only that
    // `path` was ignored -- the wrong file, which is worse than a refusal.
    let absent = |required: bool| -> Vec<&str> {
        command
            .arguments
            .iter()
            // Never the rest of the line: a key that is nothing at all is a typo, and `run_cli` should
            // refuse it by name rather than have it typed into a plugin's command.
            .filter(|argument| argument.required == required && (required || !argument.rest))
            .filter(|argument| !arguments.contains_key(argument.name))
            .map(|argument| argument.name)
            .collect()
    };
    let missing = match absent(true) {
        required if !required.is_empty() => required,
        _ => absent(false),
    };
    let strange: Vec<String> = arguments
        .iter()
        .filter(|(key, value)| !declares(command, key) && (value.is_string() || value.is_number()))
        .map(|(key, _)| key.clone())
        .collect();
    if missing.len() != 1 || strange.len() != 1 {
        return Vec::new();
    }
    let value = arguments.remove(&strange[0]).expect("listed above");
    arguments.insert(missing[0].to_owned(), value);
    vec![format!(
        "read `{}` as `{}`, which is what `{}` takes",
        strange[0],
        missing[0],
        command.typed()
    )]
}

/// Take out the keys that belong to another verb of the same area, and say which they were.
///
/// **This is a fault in the schema being answered rather than a rule being relaxed**, and the
/// distinction is the whole of it. A grouped area tool's schema is a *union*: every argument and
/// flag of every command in the area, in one object, which is what keeps the default preamble small
/// enough to hand to a model at all. `run_cli` then refuses a key the chosen command does not name,
/// which is `task-1794`'s rule and a good one — *"a mistyped flag quietly treated as text is a
/// command that did the wrong thing without saying so"*.
///
/// Between those two, a model that fills in the keys the schema offered gets refused for doing what
/// it was told. `task-1804` §4.2 measured what that costs: in the `s25-database` scenario the
/// agent sent `plugins run` with `pane`, `show`, `side` and `tab` beside `id` and `command` --
/// every one of them a real key of a *sibling* verb, every one offered by the tool's own schema --
/// and was refused **sixty-eight times in one session**, trying variations of the same call until
/// the turn ran out. The whole area was unusable.
///
/// So a key the schema advertised is dropped rather than refused, and named in the answer. A key
/// that is **nothing at all** in the area is left where it is and reaches `run_cli`, which refuses
/// it exactly as before: a typo is still a typo, and that is the case `task-1794` was about.
fn sibling_keys(
    catalogue: &Catalogue,
    area: &'static str,
    command: &'static Command,
    arguments: &mut Map<String, Value>,
) -> Vec<String> {
    let names = |command: &'static Command| -> Vec<&'static str> {
        command
            .arguments
            .iter()
            .map(|argument| argument.name)
            .chain(command.flags.iter().map(|flag| flag.name))
            .collect()
    };
    let mine = names(command);
    let siblings: Vec<&'static str> = catalogue
        .in_area(area)
        .into_iter()
        .filter(|other| other.wire() != command.wire())
        .flat_map(names)
        .collect();
    let mut ignored: Vec<String> = arguments
        .keys()
        .filter(|key| !mine.contains(&key.as_str()) && siblings.contains(&key.as_str()))
        .cloned()
        .collect();
    ignored.sort();
    for key in &ignored {
        arguments.remove(key);
    }
    ignored
}
