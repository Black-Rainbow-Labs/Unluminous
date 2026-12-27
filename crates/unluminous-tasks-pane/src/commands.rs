//! Every command the board answers by itself: a button in the pane and an application's command line both call these.
//!
//! [`run`] tries each group of verbs in turn. A group answers `None` for a verb that is not its own, and `None` from
//! [`run`] means the board has no such command, so an application tries its own first and then says what it has. The
//! verbs about an agent ask the [`TasksHost`], because who runs an agent is the application's business.

use serde_json::json;
use unluminous_shell::services::pane::{argument as argument_at, rest as rest_from, Answer};

use crate::agents::{self, AgentTab};
use crate::clock;
use crate::host::TasksHost;
use crate::model::{Author, Priority, SprintStatus, Status, Todo};
use crate::pane::{is_a_picture, split_off_a_name, PicturePlace, View, SWATCHES};
use crate::statuses::Statuses;
use crate::store::{NewTask, TaskEdit};

/// Run one command, or answer `None` when the board has no such command.
/// @param tasks - the application the pane is in
/// @param command - the verb
/// @param arguments - what follows it
pub fn run(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    board_commands(tasks, command, arguments)
        .or_else(|| ticket_display(tasks, command, arguments))
        .or_else(|| task_commands(tasks, command, arguments))
        .or_else(|| todo_commands(tasks, command, arguments))
        .or_else(|| comment_commands(tasks, command, arguments))
        .or_else(|| agent_commands(tasks, command, arguments))
        .or_else(|| sprint_and_epic_commands(tasks, command, arguments))
}

/// The board itself: which view shows, reading it again, its statuses, a picture for a ticket, and the search.
fn board_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    Some(match command {
        "board" => (|| {
            // `board` means the lanes, so it closes whatever ticket was open. Without that, creating a
            // ticket and then asking for the board would answer with the ticket that was just opened,
            // and the pane would still be showing it.
            tasks.close_detail();
            tasks.view = View::Board;
            tasks.refresh()?;
            Ok(Answer::nothing().with(tasks.board_json()))
        })(),
        "back" => {
            tasks.modal_open = false;
            tasks.close_detail();
            Ok(Answer::said("showing the lanes"))
        }
        "reload" => (|| {
            if let Some(board) = tasks.service_board() {
                board.read_again()?;
            }
            tasks.refresh()?;
            Ok(Answer::said("the board was read again"))
        })(),
        "statuses" => statuses_command(tasks, arguments),
        "picture" => (|| {
            let task = tasks.by_key(argument(0))?;
            let place = PicturePlace::parse(argument(1)).ok_or_else(|| {
                format!("`{}` is not where a picture goes: `description` or `comment`", argument(1))
            })?;
            let path = std::path::PathBuf::from(rest_from(arguments, 2).trim());
            if !is_a_picture(&path) {
                return Err(format!("{} is not a picture: png, jpg, gif or webp", path.display()));
            }
            let bytes = std::fs::read(&path)
                .map_err(|problem| format!("{} could not be read: {problem}", path.display()))?;
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let link = tasks.put_a_picture(place, task.id, None, &name, &bytes)?;
            Ok(Answer::said(format!("the picture is in {}'s {}", task.key, place.name()))
                .with(json!({ "task": task.key, "link": link })))
        })(),
        "view" => (|| {
            let view = View::parse(argument(0)).ok_or_else(|| {
                format!(
                    "there is no `{}` view: this board shows {}",
                    argument(0),
                    View::ALL.iter().map(|view| view.name()).collect::<Vec<&str>>().join(", ")
                )
            })?;
            // Through `set_view`, so the command and the button in the rail reach the same code: the
            // listing a view shows is read when the view is chosen, and a `view` command that set the
            // field on its own left the Backlog and the Epics views drawing nothing at all.
            tasks.set_view(view);
            Ok(Answer::said(format!("showing {}", view.label())))
        })(),
        "search" => {
            let query = arguments.join(" ");
            tasks.search(&query).map(|()| {
                Answer::nothing().with(json!({
                    "query": query,
                    "found": tasks.results().iter().map(|task| task.key.clone()).collect::<Vec<String>>(),
                }))
            })
        }
        _ => return None,
    })
}

/// A ticket's agent, through whatever runs it: starting it, carrying it on, sending it a line, and stopping it.
fn agent_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    Some(match command {
        "start" => tasks.start_work(argument(0)),
        "resume" => tasks.resume_work(argument(0)),
        "send" => tasks.send_to_the_agent(argument(0), &rest_from(arguments, 1)),
        "interrupt" | "stop" => tasks.press_in_the_agent(argument(0), true),
        "escape" => tasks.press_in_the_agent(argument(0), false),
        "choice" => tasks.answer_a_choice(argument(0), argument(1)),
        "to-side-pane" => tasks.send_to_the_side_pane(argument(0)),
        _ => return None,
    })
}

/// `statuses`: list how the board shows its statuses, or change it (`task-3135`). The same change the Statuses
/// view makes, through `TasksHost::change_the_statuses`.
/// @param tasks - the board
/// @param arguments - `lane|offer <status> on|off`, `name <status> [words]`, `move <status> <place>`, `reset`
fn statuses_command(tasks: &mut dyn TasksHost, arguments: &[String]) -> Result<Answer, String> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    let status_at = |index: usize| {
        Status::parse(argument(index).trim()).ok_or_else(|| {
            format!(
                "`{}` is not a status: {}",
                argument(index),
                Status::ALL.iter().map(|status| status.name()).collect::<Vec<&str>>().join(", ")
            )
        })
    };
    let on_at = |index: usize| match argument(index).trim() {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        other => Err(format!("`{other}` is not on or off")),
    };
    let said = match argument(0).trim() {
        "" | "list" => "the statuses".to_owned(),
        "lane" => {
            let (status, on) = (status_at(1)?, on_at(2)?);
            tasks.change_the_statuses(|statuses| statuses.set_lane(status, on))?;
            format!(
                "{} is {} a lane",
                tasks.status_name(status),
                if on { "now" } else { "no longer" }
            )
        }
        "offer" => {
            let (status, on) = (status_at(1)?, on_at(2)?);
            tasks.change_the_statuses(|statuses| statuses.set_offered(status, on))?;
            format!(
                "the Status dropdown {} {}",
                if on { "offers" } else { "no longer offers" },
                tasks.status_name(status)
            )
        }
        "name" => {
            let status = status_at(1)?;
            let name = rest_from(arguments, 2).trim().to_owned();
            tasks.change_the_statuses(|statuses| {
                statuses.rename(status, &name);
                Ok(())
            })?;
            format!("{} is called {}", status.name(), tasks.status_name(status))
        }
        "move" => {
            let status = status_at(1)?;
            let to = argument(2)
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("`{}` is not a place counted from 0", argument(2)))?;
            tasks.change_the_statuses(|statuses| {
                statuses.move_to(status, to);
                Ok(())
            })?;
            format!("{} moved", tasks.status_name(status))
        }
        "reset" => {
            tasks.change_the_statuses(|statuses| {
                *statuses = Statuses::default();
                Ok(())
            })?;
            "the statuses are back to their defaults".to_owned()
        }
        other => {
            return Err(format!(
                "`statuses {other}` is not a change: `lane`, `offer`, `name`, `move` or `reset`"
            ))
        }
    };
    Ok(Answer::said(said).with(json!({
        "statuses": tasks
            .statuses
            .choices
            .iter()
            .map(|choice| json!({
                "status": choice.status.name(),
                "name": choice.shown_name(),
                "lane": choice.lane,
                "offered": choice.offered,
            }))
            .collect::<Vec<_>>(),
    })))
}

/// How tall one section of the ticket modal is, which a person sets by dragging the section's bottom edge.
/// `task-2214` for the description, `task-2255` for the terminal and the comments. `said` is a number of
/// points, or `auto` for the height the modal chooses itself, and with nothing it says which.
///
/// @param height - the section's height on the provider
/// @param name - what the answer calls the section
/// @param said - the command's argument
fn section_height(height: &mut Option<f32>, name: &str, said: &str) -> Result<Answer, String> {
    match said {
        "" => {}
        "auto" | "reset" => *height = None,
        points => {
            let points: f32 = points.parse().map_err(|_| {
                format!("`{points}` is not a height: give a number of points, or `auto`")
            })?;
            if !points.is_finite() || points <= 0.0 {
                return Err(format!("`{points}` is not a height the {name} can have"));
            }
            *height = Some(points);
        }
    }
    let verb = match name {
        "comments" => "are",
        _ => "is",
    };
    Ok(match *height {
        Some(points) => Answer::said(format!("the {name} {verb} {points} points tall"))
            .with(json!({"height": points})),
        None => Answer::said(format!("the {name} {verb} the height the modal chooses"))
            .with(json!({"height": null})),
    })
}

/// `task-28`: the same change the two buttons on a description and on each comment make, reached the
/// same way by an agent — one function behind both, which is Unluminous's own rule about a control.
fn show(
    tasks: &mut dyn TasksHost,
    what: &str,
    first: &str,
    second: &str,
) -> Result<Answer, String> {
    let how = |value: &str| match value {
        "markdown" | "rendered" => Ok(true),
        "raw" | "source" => Ok(false),
        other => Err(format!("`{other}` is not a way to read this: say `markdown` or `raw`")),
    };
    match what {
        "description" => {
            let rendered = how(first)?;
            tasks.show_the_description_rendered(rendered);
            Ok(Answer::said(match rendered {
                true => "the description is shown as markdown",
                false => "the description is shown as its source",
            }))
        }
        "comment" => {
            let id: i64 = first.parse().map_err(|_| format!("`{first}` is not a comment id"))?;
            if !tasks.detail.comments.iter().any(|comment| comment.id == id) {
                return Err(format!(
                    "the ticket that is open has no comment {id}: its comments are {}",
                    match tasks.detail.comments.is_empty() {
                        true => "none".to_owned(),
                        false => tasks
                            .detail
                            .comments
                            .iter()
                            .map(|comment| comment.id.to_string())
                            .collect::<Vec<String>>()
                            .join(", "),
                    }
                ));
            }
            let rendered = how(second)?;
            tasks.show_the_comment_raw(id, !rendered);
            Ok(Answer::said(match rendered {
                true => format!("comment {id} is shown as markdown"),
                false => format!("comment {id} is shown as its source"),
            }))
        }
        other => Err(format!(
            "`{other}` cannot be shown one way or the other: say `description` or `comment <id>`"
        )),
    }
}

/// Why `move-task <key> agent_done` is refused, or `None` when it is not (`task-2261`).
///
/// *"agents aren't updating their todos as they go, and often I'll see a list of todos in a card thats agent
/// done, but none of them are checked off."* Refused while the ticket's agent is running and a todo is not ticked,
/// because that is an agent handing a ticket back without saying which of its steps it did. The refusal names
/// each open todo with the number the todo commands take, and says the two ways to clear it and the word that
/// moves it regardless.
///
/// @param key - the ticket's key
/// @param todos - its todos, in order
/// @param running - whether its agent's terminal is running
/// @param anyway - whether `anyway` was given
pub fn open_todos_refusal(
    key: &str,
    todos: &[Todo],
    running: bool,
    anyway: bool,
) -> Option<String> {
    if !running || anyway {
        return None;
    }
    let open: Vec<String> = todos
        .iter()
        .enumerate()
        .filter(|(_, todo)| !todo.done)
        .map(|(at, todo)| format!("{}. {}", at + 1, todo.text))
        .collect();
    if open.is_empty() {
        return None;
    }
    let plural = match open.len() {
        1 => "",
        _ => "s",
    };
    Some(format!(
        "{key} still has {} todo{plural} not ticked: {}. Tick each one you finished with `todo-done {key} <n>`, \
         remove one that no longer applies with `todo-remove {key} <n>`, then move it again. \
         `move-task {key} agent_done anyway` moves it with them open.",
        open.len(),
        open.join("; ")
    ))
}

/// A ticket's todos: adding one, ticking it, and taking it away.
fn todo_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    let rest = |index: usize| rest_from(arguments, index);
    let now = clock::now();
    Some(match command {
        "todo-add" => (|| {
            let task = tasks.by_key(argument(0))?;
            let text = rest(1);
            if text.trim().is_empty() {
                return Err("a todo with no text would be a row nobody can act on".to_owned());
            }
            let todo = tasks.store()?.add_todo(task.id, &text, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("todo added to {}", task.key))
                .with(json!({"id": todo.id, "text": todo.text})))
        })(),
        "todo-done" | "todo-undone" => (|| {
            let task = tasks.by_key(argument(0))?;
            let which = argument(1).parse::<usize>().unwrap_or(0);
            let todos = tasks.store()?.todos(task.id)?;
            let todo = todos
                .get(which.saturating_sub(1))
                .ok_or_else(|| format!("{} has no todo {which}", task.key))?;
            tasks.store()?.set_todo_done(todo.id, command == "todo-done", &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{}: {}", task.key, todo.text)))
        })(),
        "todo-remove" => (|| {
            let task = tasks.by_key(argument(0))?;
            let which = argument(1).parse::<usize>().unwrap_or(0);
            let todos = tasks.store()?.todos(task.id)?;
            let todo = todos
                .get(which.saturating_sub(1))
                .ok_or_else(|| format!("{} has no todo {which}", task.key))?;
            tasks.store()?.delete_todo(todo.id)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("todo removed from {}", task.key)))
        })(),
        _ => return None,
    })
}

/// Comments on a ticket.
fn comment_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    let rest = |index: usize| rest_from(arguments, index);
    let now = clock::now();
    Some(match command {
        "comment" => (|| {
            let task = tasks.by_key(argument(0))?;
            // **Who is commenting, when the caller is not a person.** A comment carries an author and
            // the command line cannot tell who ran it, so it said `human` for everything — including a
            // comment an agent posted about its own work, which is the one case where the author is the
            // whole point of the column. `--as claude` is how the handoff line tells it. Only in first
            // position and only when it names a real author, so `comment task-1 --as we understood it`
            // is still a comment about understanding rather than a refusal.
            let named = (argument(1) == "--as").then(|| Author::parse(argument(2))).flatten();
            let (author, body) = match named {
                Some(author) => (author, rest(3)),
                None => (Author::Human, rest(1)),
            };
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            tasks.store()?.add_comment(task.id, author, &body, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("commented on {} as {}", task.key, author.name())))
        })(),
        "comment-edit" => (|| {
            let id: i64 = argument(0)
                .parse()
                .map_err(|_| format!("`{}` is not a comment id", argument(0)))?;
            let body = rest(1);
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            let changed = tasks.store()?.edit_comment(id, &body, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("comment {} changed", changed.id)))
        })(),
        "comment-send" => (|| {
            let task = tasks.by_key(argument(0))?;
            let body = rest(1);
            if body.trim().is_empty() {
                return Err("a comment with no body says nothing".to_owned());
            }
            // Sent first, recorded second. The other order left a comment on the board that looked sent
            // when the agent could not be reached, and a comment that looks sent is worse than one that
            // was not written: somebody waits for an answer to a question nobody was asked.
            let sent =
                tasks.send_to_the_agent(argument(0), &agents::comment_handoff(&task.key, &body));
            match sent {
                Ok(answer) => {
                    tasks.store()?.add_comment(task.id, Author::Human, &body, &now)?;
                    tasks.refresh()?;
                    Ok(answer)
                }
                Err(problem) => Err(format!(
                    "{problem} The comment was not posted either, so nothing on the board says it was \
                     sent. Use `comment` to post it without sending."
                )),
            }
        })(),
        _ => return None,
    })
}

/// `task-1771` asks that the Backlog and the Epics views do what the page they are modelled on does —
/// rearrange by dragging, make a sprint, complete one, rename and recolour an epic — and Unluminous's rule
/// is that everything a person can do reaches the same code from the command line. These are that half.
/// A sprint or an epic is named by its **name**, because that is what is on the screen; its id is
/// accepted too, for a board with two sprints called the same thing.
fn sprint_and_epic_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    let rest = |index: usize| rest_from(arguments, index);
    let now = clock::now();
    Some(match command {
        "sprint-assign" => (|| {
            let task = tasks.by_key(argument(0))?;
            let said = rest(1);
            let said = said.trim();
            let sprint = match said.eq_ignore_ascii_case("backlog") || said.is_empty() {
                true => None,
                false => Some(tasks.sprint_named(said)?.id),
            };
            tasks.store()?.set_sprint_of(task.id, sprint, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(match sprint {
                Some(_) => format!("{} is in {}", task.key, said),
                None => format!("{} is in the backlog", task.key),
            }))
        })(),
        "sprint-activate" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            tasks.store()?.make_sprint_active(sprint.id)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is the active sprint", sprint.name)))
        })(),
        "sprint-complete" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            let moved = tasks.store()?.complete_sprint(sprint.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(match moved {
                0 => format!("{} is completed", sprint.name),
                1 => {
                    format!("{} is completed. 1 unfinished ticket went to the backlog", sprint.name)
                }
                many => format!(
                    "{} is completed. {many} unfinished tickets went to the backlog",
                    sprint.name
                ),
            }))
        })(),
        "sprint-rename" => rename_sprint(tasks, arguments),
        "sprint-delete" => (|| {
            let sprint = tasks.sprint_named(&rest(0))?;
            tasks.store()?.delete_sprint(sprint.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is gone. Its tickets are in the backlog", sprint.name)))
        })(),
        "epic-rename" => rename_epic(tasks, arguments),
        // The colour is the **last** word and the epic is everything before it, so an epic whose name
        // has a space in it can be recoloured without knowing its id.
        "epic-colour" | "epic-color" => recolour_epic(tasks, arguments),
        "epic-delete" => (|| {
            let epic = tasks.epic_named(&rest(0))?;
            // **`general` is the one epic that stays**, which is the browser board's own rule and what
            // the Epics view draws — it offers no Delete on that card. Enforced here rather than only
            // there, because a rule a control hides and a command allows is not a rule. Found by the
            // `task-1771` review, which pointed out that renaming it first would have exposed the
            // control anyway.
            if epic.name.eq_ignore_ascii_case("general") {
                return Err(
                    "`general` is the epic every ticket falls back to, so it cannot be deleted"
                        .to_owned(),
                );
            }
            tasks.store()?.delete_epic(epic.id, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!(
                "{} is gone. Its tickets keep existing with no epic",
                epic.name
            )))
        })(),
        "new-epic" => (|| {
            let name = match arguments.join(" ").trim() {
                "" => format!("Epic {}", tasks.store()?.epics()?.len() + 1),
                said => said.to_owned(),
            };
            // **No colour.** A plugin does not choose one, which is the rule the palette being closed exists
            // for, so an epic is created with none and the store's own default is what draws until somebody
            // sets one. `#2F6BFF` here was the plugin picking a colour.
            let epic = tasks.store()?.create_epic(&name, "")?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} created", epic.name)))
        })(),
        "new-sprint" => (|| {
            let name = match arguments.join(" ").trim() {
                "" => format!("Sprint {}", tasks.store()?.sprints()?.len() + 1),
                said => said.to_owned(),
            };
            let sprint = tasks.store()?.create_sprint(&name, SprintStatus::Active, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is the active sprint", sprint.name)))
        })(),
        _ => return None,
    })
}

/// `sprint-rename <sprint> <name>`, where `<sprint>` is the longest prefix of the line that names one
/// — see `split_off_a_name`'s own doc comment for why the longest prefix is the right guess and what an
/// id in front of it settles outright.
fn rename_sprint(tasks: &mut dyn TasksHost, arguments: &[String]) -> Result<Answer, String> {
    let sprints = tasks.store()?.sprints()?;
    let (sprint, name) = split_off_a_name(arguments, |said| {
        sprints.iter().position(|sprint| sprint.name.eq_ignore_ascii_case(said)).or_else(|| {
            said.parse::<i64>()
                .ok()
                .and_then(|id| sprints.iter().position(|sprint| sprint.id == id))
        })
    })
    .map(|(at, name)| (sprints[at].clone(), name))
    .map_or_else(
        || {
            Err(format!(
                "there is no sprint named at the start of `{}`: this board has {}",
                arguments.join(" "),
                sprints.iter().map(|s| s.name.clone()).collect::<Vec<String>>().join(", ")
            ))
        },
        Ok,
    )?;
    if name.trim().is_empty() {
        return Err("a sprint needs a name: `sprint-rename <sprint> <name>`".to_owned());
    }
    tasks.store()?.rename_sprint(sprint.id, name.trim())?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is now {}", sprint.name, name.trim())))
}

/// `epic-rename <epic> <name>`, the same shape as [`rename_sprint`] over the epics rather than the
/// sprints.
fn rename_epic(tasks: &mut dyn TasksHost, arguments: &[String]) -> Result<Answer, String> {
    let epics = tasks.store()?.epics()?;
    let (epic, name) = split_off_a_name(arguments, |said| {
        epics.iter().position(|epic| epic.name.eq_ignore_ascii_case(said)).or_else(|| {
            said.parse::<i64>().ok().and_then(|id| epics.iter().position(|epic| epic.id == id))
        })
    })
    .map(|(at, name)| (epics[at].clone(), name))
    .map_or_else(
        || {
            Err(format!(
                "there is no epic named at the start of `{}`: this board has {}",
                arguments.join(" "),
                epics.iter().map(|e| e.name.clone()).collect::<Vec<String>>().join(", ")
            ))
        },
        Ok,
    )?;
    if name.trim().is_empty() {
        return Err("an epic needs a name: `epic-rename <epic> <name>`".to_owned());
    }
    tasks.store()?.edit_epic(epic.id, Some(name.trim()), None)?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is now {}", epic.name, name.trim())))
}

/// `epic-colour <epic> #RRGGBB`. The colour is the **last** word and the epic is everything before it,
/// so an epic whose name has a space in it can be recoloured without knowing its id.
fn recolour_epic(tasks: &mut dyn TasksHost, arguments: &[String]) -> Result<Answer, String> {
    if arguments.len() < 2 {
        return Err("say which epic and what color: `epic-colour Garden #8B6BFF`".to_owned());
    }
    let colour = arguments.last().map(String::as_str).unwrap_or("");
    let named = arguments
        .get(..arguments.len().saturating_sub(1))
        .map(|said| said.join(" "))
        .unwrap_or_default();
    let epic = tasks.epic_named(&named)?;
    // **Any `#RRGGBB` the board's own colour reader accepts.** The seven in `SWATCHES` are what the
    // Epics view offers, because seven swatches are what the browser board offers; they are not a set
    // the column is restricted to, and a refusal that named them as though they were said something
    // the store does not enforce. The refusal names them as the ones on offer.
    if unluminous_core::Color::from_hex(colour).is_none() {
        return Err(format!(
            "`{colour}` is not a color: say `#RRGGBB`. The Epics view offers {}",
            SWATCHES.join(", ")
        ));
    }
    tasks.store()?.edit_epic(epic.id, None, Some(colour))?;
    tasks.refresh()?;
    Ok(Answer::said(format!("{} is {colour}", epic.name)))
}

/// Creating, editing, moving and deleting a ticket, and its priority and its assignee.
fn task_commands(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    let rest = |index: usize| rest_from(arguments, index);
    let now = clock::now();
    Some(match command {
        "new-task" => (|| {
            let title = arguments.join(" ");
            // The settings as they are on disk now, so a change made a moment ago from the command line or from
            // another window is the default this ticket gets (`task-2302`).
            tasks.before_a_new_ticket();
            let (assignee, endpoint) = tasks.default_assignee();
            let draft = NewTask {
                title: title.trim().to_owned(),
                assignee,
                endpoint,
                sprint_id: tasks.board.sprint.as_ref().map(|sprint| sprint.id),
                project: tasks.default_project.as_ref().map(|folder| folder.display().to_string()),
                ..NewTask::default()
            };
            let task = tasks.store()?.create_task(draft, &now)?;
            tasks.refresh()?;
            // **Opened only when it has no title**, which is `+ Add Task`: an empty ticket is one somebody is
            // about to fill in, and the modal is where its title and its fields are typed.
            //
            // `task-2193`: a ticket an agent created arrived with a title and opened anyway, so the modal
            // filled the window under somebody who was doing something else, stayed open, and the agent had
            // no way to close it. A ticket with a title is complete enough to be on the board, and whoever
            // wants to look at it opens it.
            let opened = title.trim().is_empty();
            if opened {
                tasks.open_a_new_ticket(task.id)?;
            }
            Ok(Answer::said(format!("{} created", task.key))
                .with(json!({"task": task.key, "id": task.id, "opened": opened})))
        })(),
        "describe" => (|| {
            let task = tasks.by_key(argument(0))?;
            let text = rest(1);
            let edit = TaskEdit { description: Some(text.clone()), ..TaskEdit::default() };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} described", task.key))
                .with(json!({"task": task.key, "characters": text.chars().count()})))
        })(),
        "edit-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            let edit = TaskEdit {
                title: (!argument(1).is_empty()).then(|| rest(1)),
                ..TaskEdit::default()
            };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} changed", task.key)))
        })(),
        "move-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            let status = Status::parse(argument(1)).ok_or_else(|| {
                format!(
                    "there is no `{}` lane: the board has {}",
                    argument(1),
                    Status::ALL
                        .iter()
                        .map(|status| status.name())
                        .collect::<Vec<&str>>()
                        .join(", ")
                )
            })?;
            let position = argument(2).parse::<i64>().unwrap_or(i64::MAX);
            // **An agent hands a ticket back with its todos ticked** (`task-2261`). Only while its agent is
            // running, which is the case of an agent moving its own ticket: a person's drag goes through
            // `move_card` and is not second guessed.
            let anyway = arguments.iter().any(|word| word == "anyway" || word == "--force");
            // A turn of an ACP agent's chat counts as running, because that agent moves its ticket from inside a
            // turn (`task-3297`).
            let running = tasks.agent_is_running(task.id);
            if status == Status::AgentDone {
                let todos = tasks.store()?.todos(task.id)?;
                if let Some(refusal) = open_todos_refusal(&task.key, &todos, running, anyway) {
                    return Err(refusal);
                }
            }
            // Through `move_card` rather than straight at the store, so the command line and a drag do the
            // same thing — including the one extra thing a move does, which is hand a ticket sent back from
            // Agent Done to its agent.
            tasks.move_card(task.id, status, position)?;
            let said = match tasks.message.is_empty() {
                true => format!("{} moved to {}", task.key, status.label()),
                // What the resume said, which is the more interesting half when there is one.
                false => format!("{} moved to {}. {}", task.key, status.label(), tasks.message),
            };
            Ok(Answer::said(said))
        })(),
        "delete-task" => (|| {
            let task = tasks.by_key(argument(0))?;
            tasks.store()?.delete_task(task.id)?;
            if tasks.detail.task.as_ref().map(|open| open.id) == Some(task.id) {
                tasks.close_detail();
            }
            tasks.refresh()?;
            Ok(Answer::said(format!("{} deleted", task.key)))
        })(),
        "priority" => (|| {
            let task = tasks.by_key(argument(0))?;
            let priority = Priority::parse(argument(1)).ok_or_else(|| {
                format!("there is no `{}` priority: low, medium or high", argument(1))
            })?;
            let edit = TaskEdit { priority: Some(priority), ..TaskEdit::default() };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            Ok(Answer::said(format!("{} is {}", task.key, priority.name())))
        })(),
        "assign" => (|| {
            let task = tasks.by_key(argument(0))?;
            // An endpoint's name or `human` (`task-2247`), the same names the ticket's own dropdown offers.
            let (assignee, endpoint) = tasks.assignee_named(argument(1))?;
            let edit = TaskEdit {
                assignee: Some(assignee),
                endpoint: Some(endpoint.clone()),
                ..TaskEdit::default()
            };
            tasks.store()?.edit_task(task.id, &edit, &now)?;
            tasks.refresh()?;
            let said = endpoint.unwrap_or_else(|| assignee.name().to_owned());
            Ok(Answer::said(format!("{} is {said}'s", task.key)))
        })(),
        _ => return None,
    })
}

/// Opening, closing and reading one ticket, and the two sections that fold.
fn ticket_display(
    tasks: &mut dyn TasksHost,
    command: &str,
    arguments: &[String],
) -> Option<Result<Answer, String>> {
    let argument = |index: usize| argument_at(arguments, index).unwrap_or_default();
    Some(match command {
        // Opening and closing the modal, so everything a person can do to it an agent can do too.
        "open" => (|| {
            let task = tasks.by_key(argument(0))?;
            tasks.open_the_modal(task.id)?;
            Ok(Answer::said(format!("{} is open", task.key)).with(tasks.detail_json()))
        })(),
        "close" => {
            tasks.modal_open = false;
            tasks.detail.is_new = false;
            Ok(Answer::said("the ticket is closed"))
        }
        // Finishing a new ticket without starting it. Its button was `Create task` until `task-2634` made it
        // `Start Work`, which is `start` and finishes the ticket by the same function. `task-2263`.
        "create" => tasks.create_the_new_ticket(),
        // `task-28`: the same change the two buttons on a description and on each comment make, reached the
        // same way by an agent — one function behind both, which is Unluminous's own rule about a control.
        "show" => show(tasks, argument(0), argument(1), argument(2)),
        // **Reading a ticket does not open it.** It used to call `open_detail`, and that is what
        // `task-1771` reports as a side panel opening on its own: an agent working a ticket asks for
        // it by key many times over, and every one of those turned the board into a ticket somebody
        // else was looking at. Reading is `task`; showing is `open`, which is the modal. The two were
        // one command and should never have been.
        "task" => (|| {
            let task = tasks.by_key(argument(0))?;
            Ok(Answer::nothing().with(tasks.read_a_ticket(task.id)?))
        })(),
        // Both of these are on the plugin's `New` submenu, and a menu entry passes no arguments — so with a
        // required name they were two controls that could only fail. They name themselves instead, from what
        // is already there, and the name can be changed afterwards like any other.
        // The two sections of a ticket that fold. `task-1771` gave them a control - the disclosure over
        // each - and everything a person can do an agent can do too, so they have a command as well.
        // Without an argument it says which way each of them is.
        "fold" => (|| {
            let which = argument(0);
            let how = argument(1);
            let shut = match how {
                "" => None,
                "shut" | "closed" | "off" => Some(true),
                "open" | "on" => Some(false),
                other => {
                    return Err(format!("`{other}` is neither `open` nor `shut`"));
                }
            };
            match which {
                "" => {}
                "todos" => tasks.todos_open = !shut.unwrap_or(!tasks.todos_open),
                "terminal" | "agent" => tasks.terminal_shut = shut.unwrap_or(tasks.terminal_shut),
                "fields" => tasks.fields_shut = shut.unwrap_or(tasks.fields_shut),
                "description" => tasks.description_shut = shut.unwrap_or(tasks.description_shut),
                "comments" => tasks.comments_shut = shut.unwrap_or(tasks.comments_shut),
                other => {
                    return Err(format!(
                        "`{other}` is not a section that folds: a ticket has `description`, `terminal`, `todos`, `comments` and `fields`"
                    ));
                }
            }
            let said = |shut: bool| match shut {
                true => "shut",
                false => "open",
            };
            Ok(Answer::said(format!(
                "the description is {}, the agent section is {}, todos are {}, comments are {}, the fields are {}",
                said(tasks.description_shut),
                said(tasks.terminal_shut),
                said(!tasks.todos_open),
                said(tasks.comments_shut),
                said(tasks.fields_shut)
            ))
            .with(json!({
                "description": !tasks.description_shut,
                "terminal": !tasks.terminal_shut,
                "todos": tasks.todos_open,
                "comments": !tasks.comments_shut,
                "fields": !tasks.fields_shut,
            })))
        })(),
        // Which tab the agent section shows, which a person chooses with the pill switch on its heading
        // (`task-2261`). With nothing it says which.
        "agent-tab" => (|| {
            if !argument(0).is_empty() {
                let tab = AgentTab::parse(argument(0)).ok_or_else(|| {
                    format!(
                        "`{}` is not a tab: the agent section has `chat` and `terminal`",
                        argument(0)
                    )
                })?;
                tasks.agent_tab = Some(tab);
            }
            let tab = match tasks.detail.task.as_ref() {
                Some(task) => tasks.agent_tab_for(task),
                None => tasks.agent_tab.unwrap_or(AgentTab::Chat),
            };
            Ok(Answer::said(format!("the agent section shows its {}", tab.name()))
                .with(json!({"tab": tab.name(), "chosen": tasks.agent_tab.map(|tab| tab.name())})))
        })(),
        // How tall the ticket modal's description is, which a person sets by dragging the bottom edge of the
        // description. `task-2214`. A number of points, or `auto` for the height the modal chooses itself, and
        // with no argument it says which.
        "description-height" => {
            section_height(&mut tasks.description_height, "description", argument(0))
        }
        // The same for the agent's terminal and for the comments (`task-2255`: *"The comments, terminal should be
        // resizable, similar to the description."*), each set by dragging its own bottom edge.
        "terminal-height" => section_height(&mut tasks.terminal_height, "terminal", argument(0)),
        "comments-height" => section_height(&mut tasks.comments_height, "comments", argument(0)),
        // The comment box under them, three lines until its corner mark is dragged (`task-2260`).
        "comment-box-height" => {
            section_height(&mut tasks.comment_box_height, "comment box", argument(0))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `task-2261`: an agent moving its own ticket to Agent Done with todos open is told which ones, and nobody
    /// else is refused.
    #[test]
    fn an_agent_is_refused_agent_done_while_its_todos_are_open() {
        let todo = |text: &str, done: bool| Todo {
            id: 0,
            task_id: 1,
            text: text.to_owned(),
            done,
            position: 0,
            created_at: String::new(),
        };
        let todos = [todo("write it", true), todo("test it", false), todo("release it", false)];
        let refusal = open_todos_refusal("task-9", &todos, true, false).expect("refused");
        assert!(refusal.contains("2 todos not ticked"), "{refusal}");
        assert!(refusal.contains("2. test it") && refusal.contains("3. release it"), "{refusal}");
        assert!(
            refusal.contains("todo-done task-9 <n>") && refusal.contains("anyway"),
            "{refusal}"
        );
        assert!(open_todos_refusal("task-9", &todos, true, true).is_none(), "anyway moves it");
        assert!(
            open_todos_refusal("task-9", &todos, false, false).is_none(),
            "nobody's agent is running"
        );
        assert!(open_todos_refusal("task-9", &[todo("done", true)], true, false).is_none());
        assert!(open_todos_refusal("task-9", &[], true, false).is_none());
    }
}
