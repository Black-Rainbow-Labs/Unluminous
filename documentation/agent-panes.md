# The agent panes

Four panes a plugin contributes. **Agent-Chat** is a chat beside your work. **Agent-Tasks** is a board
whose tickets are worked by an agent in a terminal Unluminous owns. **Database** has a page of its own in
[the Database plugin in pictures](database.md). **Designer** has a page of its own in
[the Designer](designer.md).

Each is an ordinary `ui` plugin — a folder with a manifest and an icon — so switching one off in
`Settings -> Plugins` withdraws its pane, its menu and its Settings page on the next frame.

## Agent-Chat

A chat pane that **runs the `claude`, `codex`, `opencode` or `pi` command line already installed on this
machine**. That is the better half of the feature rather than a cheaper one, and the four reasons are
worth keeping:

- **Unluminous holds no key at all.** Nothing to put in a settings file, nothing to read out of an
  environment variable, nothing to redact out of an error message. `claude` and `codex` hold their own
  credentials, which is their business and not this window's. `opencode` and `pi` do the same.
- **The agent brings its own tools**, its own sandbox and its own permission model — so the question
  of what a model may do to this machine is answered by a program the person already trusts with it.
  Unluminous runs **none** of an agent's tool calls; what it does with one is *show* it. The other
  side of that is real: an agent's own MCP servers start in the folder it was started in, and one
  configured with a relative path writes there. On the machine these pictures
  were taken on, `claude` is configured with `inillucent-mcp --db app.rdb --root .`, so a turn in
  this pane leaves an `app.rdb` beside the project's own files. That is the person's own tool doing
  what they configured it to do, in the folder they pointed the window at.
- **It reads the project.** Started in the folder the window has open, `claude` finds that project's
  `CLAUDE.md` and `codex` its `AGENTS.md`, so the answer is about the code in front of you without a
  word of it being uploaded by Unluminous. `opencode` and `pi` read the files their own programs read.
- **The conversation is the agent's.** A second question is `--resume <session>` carrying one turn's
  words, not the whole transcript sent again, so the context the agent built is the context it keeps.

A row can be pointed at an address instead. Seven wire shapes are read, and all of them are read into the
**same** values, so the component that draws a message has never heard of any of them:

| | |
|---|---|
| `claude-cli` | Claude Code's `--output-format stream-json`, which nests the Anthropic wire verbatim inside an envelope — so the decoder that reads that API reads this one level down, and thinking, tool calls and token deltas needed no new code |
| `codex-cli` | a thread of **items** that are started, updated and completed, where a shell command the agent ran is an item beside the words it said. Its items are not deltas, so only the part not yet shown is passed on |
| `opencode-cli` | `opencode run --format json`, with the prompt on standard input. Its parts arrive finished, not as deltas |
| `pi-cli` | `pi --mode json`, with the prompt on standard input. Words and thinking are deltas inside `message_update`, and the end of a turn is `agent_settled` |
| `messages` | Anthropic's `/v1/messages`: named events, indexed content blocks, a system prompt that is a field rather than a message |
| `chat` | OpenAI's `/v1/chat/completions`, which is what llama.cpp, LM Studio, Ollama and every gateway speak |
| `responses` | the shape the Codex models are served on: a list of items rather than of messages |

A configuration naming a shape this version has not got is **refused with the list**, which is the
rule every other named-thing key in a manifest keeps.

### The endpoints are one list

`Settings -> AI Configuration` holds the keys, addresses and programs in one list, kept in
`ai-endpoints.conf` in the settings folder. Agent-Chat and Agent-Tasks each have a dropdown that picks
from it. A pane keeps the **name** of an endpoint and never a copy of it, so changing an endpoint on that
page changes it in every open chat, every chat node on the canvas and every ticket. The first time the list
is made, it is copied from the rows the Agent-Chat file used to hold. `settings list`, `get` and `set`
reach every field as `ai.provider.<n>.<field>` and `ai.providers`.

A program that is not installed on this machine is not offered as a shape button. A row that runs a
missing program, ships with Unluminous and is not the chosen one is left out of the list when the
window reads it. Nothing is written, so installing the program brings the row back at the next start.

### Conversations resume after a restart

The agent's session id and the provider it came from are written with the conversation. A turn then
resumes natively when it can, with `--resume`, `exec resume` or `--session`, sending only the newest
message. When no session of that agent holds the conversation, the earlier messages are written out once in
front of the question, keeping the newest up to a limit. All of the agents refuse an unknown session before
any model is called, so a refused resume is tried once more as a replay. `plugins run agent-chat state`
says which one a turn used, as `restore`.

A Codex or OpenCode ticket records its session as `pending` first. Unluminous finds the session the agent
chose in Codex's `state_<n>.sqlite` or OpenCode's `opencode.db`, by folder, start time and the ticket key,
and writes it to the ticket.

### What an agent may do

`chat.permission` is `read`, `edit` or `full`, in one vocabulary rather than each agent's own, and `full`
is the default. It is a setting rather than a prompt because an agent run with `--print` cannot stop and
ask. The agent is the one the person already has signed in, started by the person sitting at the machine on
the checkout the window has open, so a pane that answered "fix this" with a refusal would send its first
use to Settings. Pi has no permission prompts, so for Pi the setting is the list of tools: `read` is
`read,grep,find,ls`, `edit` adds `edit,write`, and `full` is Pi's own set including `bash`.

**The two are not the same strength and the page says so.** Codex takes an operating system sandbox,
so at `read` its process cannot write whatever it decides. Claude Code takes a permission *mode*, so
at `read` it refuses any tool that would change something — its own policy rather than the machine's,
with its hooks, plugins and MCP servers still starting. One value, two guarantees, and pretending
otherwise would be the pane promising something it does not enforce.

### The tools a model may call

For an **address**, the tools are Unluminous's own commands, generated from the same catalogue the
command line reads — never a second list. A call goes back through the one place a command turns into
a change, so a tool call and a person pressing the same menu entry are the same thing. For a
**program** there are none, because the agent has its own.

It is **off** unless somebody says so, and `chat.tool_limit` bounds a turn at a hundred rounds because a
model that decides to list every file should stop being funded by a pane nobody is watching. A call
that *asks to wait*, with a flag such as `--wait-for`, is refused with a sentence. A command that answers
on a later frame, such as `window screenshot`, is held and answered when it is ready or when its own
deadline passes.

**A command that runs a program of the model's choosing is behind a second switch.** The catalogue
includes `terminal send`, `run add`, `run start`, `run rerun`, `debug install` and `launch`, which
between them will run any command line at all on this machine — and the other end of this connection
is a **server**, which is not the same trust as an agent a person started in their own terminal.
`chat.shell` is that switch, and both are off unless somebody says so.

### Where a key lives

**A key is never written by Unluminous**, and for the two rows that ship there is no key. A row that
*sends to an address* names an **environment variable**, read at the moment a request is sent and
never held; a row that *runs a program* names nothing at all. What is written down is the name of the
place the key is. The Settings page says `set` or `not set` and never the value, it does not draw a
key field for a program at all, and a refusal names the variable — or the program — rather than
quoting a header.

### Three refusals in the transport

- **A redirect is not followed.** The HTTP client strips `authorization` when it follows one and has
  never heard of Anthropic's `x-api-key`, so a redirect would carry the key somewhere nobody
  configured — and an endpoint that answers with one is not the endpoint that was typed in.
- **A server's own words are quoted verbatim in a refusal**, which is the rule git already keeps, so
  the **key is redacted out of them first**: a gateway that echoes the request back would otherwise
  put the secret in the conversation and then in the transcript on disk.
- **A stream that never frames an event is stopped** rather than buffered until the allocator gives
  up, which ends the process.

### What is drawn

A message body is the ordinary Markdown render plus the ordinary layout — the same thing the editor's
own preview is made of — so headings, lists, quotes, tables and code all work and none of it is a
second renderer. A fenced block is coloured by the plugin that claims its language.

**A model's own reasoning goes back up exactly as it came down.** Anthropic signs a thinking block and
verifies the signature on the next turn, so a continuation whose blocks were rebuilt out of the words
on the screen is refused — and a redacted block is encrypted and cannot be rebuilt at all. So the
blocks are kept as JSON beside the words they produced and replayed ahead of the message they belong
to. What is *drawn* is the text; what is *sent* is the block.

**A bubble is as wide as its words while a tool block, a failure and the thinking are as wide as the
row**: they are reports rather than speech, and sized to their own message a tool called from a two
word answer came out two words wide with its own caret clipped off the end of it.

**The context ring is drawn only when both numbers were measured.** Claude Code reports how large its
context is and how much each message started with, so for that agent the ring in the Chat settings dialog is
a real share. No other shape names a window, so for those the ring stays empty and its line says how many
tokens were used and that the agent does not say its context size. `plugins view agent-chat` still
reports the tokens in and out.

**A picture can be attached** — pasted, dropped, or chosen with the button. Pasting is seen on the key
going **up**, and it could not have been seen any other way: the interface library recognises the
paste chord, reads the clipboard's **text**, pushes a paste event only if that text is not empty, and
then returns, swallowing the key press. With a picture on the clipboard the text read fails outright
and the frame carries no event at all. The release comes back through the ordinary path with the
modifier still held, and that is the one report of the chord that reaches Unluminous.

Two things follow from asking a keystroke late. **Nothing on the clipboard is not a fault** — the
release arrives after an ordinary text paste too, and "there is no picture on the clipboard" under the
composer every time somebody pasted a sentence would be a message about nothing. And **a drop with no
pointer is this pane's**: Windows carries a file over a window through OLE and sends no cursor
movement at all, so gating the drop on the pointer threw the picture away silently.

### The pane's design

The pane follows the Agent-Chat design from the Claude Design canvas, drawn with `rux`, the component
library from Black Rainbow Labs. There is no card round the whole pane. The header has two round buttons
with the conversation's name between them. The person's messages are raised bubbles, and the agent's words
sit on the pane under a round avatar and the agent's name. A run of tool calls is a command card with a
status well, and a tool call is a wrench in a ring that stays folded until somebody opens it. Under a
finished answer are copy, run again, and how long the answer took and how much it wrote. A turn waiting for
its first words shows `claude is thinking 0:04`, the reasoning is a pill that opens into a well, and a
compaction by Claude Code becomes a note between the messages.

The gear in the header opens the **Chat settings** dialog, which holds the model choice (a pill switch with
one pill for each provider) and the context ring. Only its round cross closes it. The model dropdown, the
attach button and the file chip are not in the prompt box; a picture still goes up by dropping or pasting it.
`plugins run agent-chat settings [open|close]` is the command line half.

### Components in an answer

An agent can write a component as a fenced block whose language is `ui`, holding one JSON object with a
`type`. The types are `card`, `columns`, `tabs`, `stack`, `callout`, `steps`, `timeline`, `keyvalue`,
`badges`, `diagram`, `stats`, `progress`, `chart`, `table`, `files`, `diff`, `actions`, `choices`,
`checklist`, `form` and `calculator`. A block is drawn while it arrives. A component can send a message, fill
the composer, open a project file or copy text, and nothing else: it cannot run a command, change a file or
fetch anything, and a path outside the project is refused. `plugins run agent-chat motion off` holds every
light and number still.

### A message sent while an answer arrives waits its turn

A question typed while an answer is arriving is drawn at once, under the conversation, with a `Queued`
line, and is sent when the answer ends. If the turn fails, or Stop is pressed, or the conversation is
switched, the queued words go back into the composer with their pictures attached. While an answer is
arriving there are two discs at the end of the prompt: a red stop, and a blue send that appears only when
there is something to send. `Enter` queues.

### Links open in a browser tab

A link in an answer opens on a plain click in a browser tab. `Ctrl` or `Cmd` with a click opens a web address
in a file or a terminal where that applies. Only `http` and `https` open. A right click on a link offers
`Open in New Unluminous Tab`, `Open in Default Browser` and `Copy Link Address`.

### Speech to text

A microphone button inside the left of the prompt box dictates into it, with words appearing as they are
spoken. With `voice.always_listen` on, which is off by default, Unluminous listens for the word "Sable" and
dictates into the side pane's prompt, sending at the first pause unless `voice.send_after_wake` is off. Two
engines are available: `local`, which is Moonshine base running on the machine, and `endpoint`, which posts
audio to an OpenAI compatible `/v1/audio/transcriptions` address. The installers ship the speech model and
ONNX Runtime, so an installed Unluminous downloads nothing for speech to text. Only one window on the machine
listens for the word at a time. `unluminous-cli voice` is the command line half.

### Nothing is fetched that was not asked for

One turn goes out when somebody presses send — a program they named in a Settings page, or an address
they typed into one. The pane does no discovery, fetches no model list and starts nothing at startup, and a
Markdown image inside an answer still shows its alt text rather than being fetched.

### From the command line

```sh
unluminous-cli plugins run agent-chat new
unluminous-cli plugins run agent-chat send "why is this test failing?"
unluminous-cli plugins run agent-chat state
unluminous-cli plugins run agent-chat last
unluminous-cli plugins view agent-chat --json
```

`send` **does not wait**, because a provider's command runs inside a frame and a command that blocked
would stop the window drawing for the length of a model's answer. `state` says when it has finished,
which is the shape `run start` and `run output` already have.

On the canvas, `realm chat <node> <verb>` forwards to the same function, so the verbs are not a second
list and the two cannot answer differently. What it adds is *whose* conversation.

## Agent-Tasks

A board whose tickets are worked by an agent in a terminal Unluminous owns. Lanes of cards with
todos and comments, a terminal for each ticket, and a session that is resumed by the agent's own
conversation id rather than by a process that outlives the editor.

The board is one Inillucent file, `board.rdb`, read through the `inillucent-driver` compiled into
Unluminous, so there is nothing to install, no server to be running and no port. A `board.sqlite3` from an
earlier version is imported the first time the board opens and is never written to. Every window opens the
same file and reads it again about once a second, so a ticket made in another window appears.

A ticket is given to an **endpoint**, by name, from the list in `Settings -> AI Configuration`. The ticket's
kind is `claude`, `codex`, `opencode`, `pi` or `human`. The agents the board launches hold their own
accounts, so the board's settings have no key or gateway. A new ticket made with a title opens nothing;
only `+ Add Task` opens the empty ticket.

The board and the ticket modal follow the Agent-Tasks design, drawn with `rux`. The views are a pill switch
in the header beside the sprint's ring and counts, the search well and `Add Task`. A lane is a carved well
the whole height of the board and a card is as tall as its title. A card's round button is play for a
ticket that can be started or resumed, and pause while its agent is running, which interrupts the agent and
keeps the terminal. A card in Agent Done always shows play: its agent has finished, and play tells the agent in
its open terminal to read the ticket again and moves the ticket back to In Progress.

### Choosing the statuses

The last entry of the view switch, Settings, is where the board's statuses are chosen. One card lists the six
statuses the board knows: New, QA failed, In progress, Agent done, Wait and GitHub. For each there are two
round buttons that move it up and down the order, its name in a field that renames it, a Column switch for
whether it is a lane, a Dropdown switch for whether the ticket's Status dropdown offers it, and how many
tickets of the sprint are in it. Wait and GitHub are off until they are turned on. The choices are this
computer's own, kept in the plugin's `settings.conf`, so the PC can show Wait and GitHub while a laptop does
not. `plugins run agent-tasks statuses` lists and changes the same choices.

A picture pasted or dropped into a ticket's description or comment box goes in as a Markdown image on a line
of its own. On agent-tasks-service's board it is uploaded to the board, as the web board and the phone do.

When a ticket's agent stops on a menu in its terminal, such as a permission prompt, the window posts the
question on the ticket, raises a notice that stays until it is dismissed, bounces the Dock once when the
window is not in front, and the card's title starts with `Waiting for you`.

### The board agent-tasks-service keeps

`Settings -> Agent-Tasks -> The board -> Board` chooses which board the pane shows:

- **This computer's board file** is `board.rdb`, described above. It is the default.
- **agent-tasks-service (the board the phone shows)** is the board kept by agent-tasks-service on this
  computer, which the Unluminous phone and iPad apps show. Unluminous finds the service through
  `boards/<port>.conf` in its settings folder, the file the Pair a Phone dialog reads.

`plugins run agent-tasks board-source [file|service]` is the same choice, and with nothing after it the command
says which board is showing. The choice is the `board-source` line in the plugin's `settings.conf`. A window
that has an agent running refuses the change, because a ticket's id names a different ticket on the other
board. When the service is chosen and does not answer, the pane says so and does not show the file instead.

#### The board on another computer

agent-tasks-service can be on another computer. Since task-2879 the Tasks board on the Windows PC is the one
board that ai-service, Unluminous on the PC and the Mac, the phone and the iPad all read and write, and it is at
`https://tasks.jasonmcaffee.com` from anywhere. `Settings -> Agent-Tasks -> The board -> Board on another
computer` takes its address, a username and a password, and `Sign in` opens it. The password is used for that one
request; the session the board answers is kept in the system keychain, and the address is the `board-url` line in
`settings.conf`. An empty address goes back to the board on this computer.

The command line does the same:

```
plugins run agent-tasks sign-in https://tasks.jasonmcaffee.com jason <password>
plugins run agent-tasks board-url             # which board is showing
plugins run agent-tasks board-url none        # the board on this computer again
```

Every change Unluminous makes is sent as a person's (`x-board-actor: human`). On the PC the board hands it to
ai-service, so a change made in Unluminous does what the same change does on the Tasks page: a status change
drives the agent's terminal, Start makes the ticket's worktree, and a card dragged off a working agent stops it.

The pane keeps the board as cards: `GET /tasks/board?view=summary`, which is 1.3 MB on the PC board where the
whole board is 33.8 MB. A ticket is read in full when it is opened, and when the service says it changed only the
tickets it named are read again.

On agent-tasks-service's board the ticket's `Project` field lists the service's projects, the same list the phone
shows: every folder in the service's projects folder, which is `~/Documents/dev` on the MacBook Pro, plus the
projects in its own list. `No project` is a choice, and a ticket with no project runs in the projects folder.
`Settings -> Agent-Tasks -> Projects folder` changes that folder for every client, and so does
`plugins run agent-tasks projects-root <folder>`. `plugins run agent-tasks projects` lists the projects.

On the service's board, the service runs the agents and the watchdog. Start, Resume session, Send and the
pause button ask the service. The ticket modal's Terminal tab shows the agent's terminal from the service, and
closing it in Unluminous leaves the agent running. The pane reads the board again when the service says it
changed, and the whole board every 30 seconds otherwise. Unluminous and the phone app talk to the service through the same
client code, the `tasks-client` crate in the `unluminous-mobile` repository.

A ticket given to Local AI - Umbra (`umbra` on the board) runs the same way there: the service starts Umbra in a
terminal on the PC's Umbra daemon. Its ticket modal has the Chat and Terminal tabs, the Terminal tab is that
terminal, and Start and Resume session ask the service, so a stopped Umbra resumes its own session. The Chat tab
reads the service's `GET /tasks/:id/agent-chat`, which for an Umbra ticket is the journal Umbra writes, every two
seconds. On this computer's own board an Umbra endpoint is still an ACP agent that Unluminous runs as a chat.

### The ticket's agent

The ticket modal's Agent section has two tabs, **Chat** and **Terminal**. Chat is the default for a Claude
ticket. It reads the agent's own transcript, `~/.claude/projects/<folder>/<id>.jsonl`, and does not run a
second agent. Sending puts the words in the terminal, and Stop is `Escape`. Codex, OpenCode and Pi tickets
open on the terminal. `To Side Pane` in the Agent heading closes the modal and shows the same agent in the
Agent-Chat pane, under a strip with `Back to My Chat`. Every section of a ticket folds: Description, Agent,
Todos and Comments. An agent cannot move a ticket to `agent_done` while a todo is unticked unless it says
`anyway`.

Claude Code and Codex ask whether to trust a folder the first time they see one, and every ticket worktree is
a new folder. Unluminous records the trust in `.claude.json` and Codex's `config.toml` before the agent starts,
and changes nothing when the folder is already trusted. If an agent stops on any other menu, the ticket's
Chat tab draws it as a card with a button for each option, and `plugins run agent-tasks choice <task> [n]`
answers it.

### The supervisor

The round button at the left of the board's header opens a modal with the supervisor: one agent, started in the board's
project folder and told the board's commands. The modal has two tabs and a gear:

- **Terminal**: the supervisor's terminal, a message box with `Send`, and `Start supervisor` or `Stop supervisor`.
- **Supervisor Skill**: the supervisor skill file, `plugins/agent-tasks/supervisor/SKILL.md` in the settings
  folder, in the window's own editor: line numbers, coloring, folding, find and undo, as in the editing area. It
  says how the supervisor works the board: how many tickets at once, which lanes first, whether it checks each
  agent's work. Until somebody saves one it is the `unluminous-supervisor` skill Unluminous ships. `Edit`, `Split`
  and `Preview` choose the source, the source beside its preview, or the preview. `Save & apply` (or
  `Ctrl`/`Cmd`+`S` in the editor) writes the file, and any save of it, from here, from a tab or from another program,
  tells a running supervisor to read it again within a second. `Revert` throws the unsaved changes away,
  `Reset to default` puts the shipped skill back, and `Open in a tab` closes the modal and shows the file in the
  editing area.
- **The gear**: the endpoint, model and effort the supervisor is started with. Empty means the board's endpoint and
  that endpoint's model. The same three settings are on `Settings -> Agent-Tasks`, in the card `The supervisor`. A
  change is used the next time it starts, and `Restart supervisor` starts it again.

`plugins run agent-tasks supervisor [start|stop|restart|send <text>|open|close|view <view>|layout <layout>|skill|
skill-set <text>|skill-save|skill-revert|skill-open|skill-reset|endpoint [name]|model [name]|effort [level]]` is the command line half.

Three listings beside the board — Backlog, Completed and Epics — and one rule decides their shape: **a
card on the board is a hundred points tall and carries a play button and three counts, because a lane
holds a dozen of them and each is a thing to act on; a listing holds hundreds and what somebody is
doing there is finding one, so a row is one line.** That difference is the difference between a board
and a list.

**A ticket is the modal and nothing else.** The tab used to draw the lanes on the left and the open
ticket on the right, which was reported as a side panel opening up — and the thing that opened it was
an agent *reading* the ticket. `task <key>` and `open <key>` are two commands now: one answers with a
ticket and changes nothing about the window, the other is what puts one in front of somebody.

**The modal's heights add up**, and that is the whole of its difficulty. Four sections are laid out one
under another with no scroll, so a budget that overflows does not clip — it draws the last section off
the bottom edge and the one before it over its own buttons. Every section says what it **wants** and
what it can be **cut to**, and the shortfall comes off them in order.

A sprint or an epic is named on the command line **by its name**, because that is what is on the
screen: the parser takes the longest run of arguments that names one, so `sprint-rename August 2nd
Half September` needs no id.

```sh
unluminous-cli plugins run agent-tasks board
unluminous-cli plugins run agent-tasks new-task Read the passages back
unluminous-cli plugins run agent-tasks move-task task-3 in_progress
unluminous-cli plugins run agent-tasks start task-3
unluminous-cli plugins run agent-tasks terminal task-3 40
```

## The pane a plugin draws has depth

The board is drawn in **dark neumorphism**: every surface is lit from the top left, so a raised thing
carries a pale shadow above and left of it and a dark one below and right, and a recessed thing
carries the same pair inside it.

Four of those are things the ordinary painter cannot draw at all, and they are the four that make the
picture look like the picture: an **inset shadow**, a **diagonal gradient**, a **glow round a circle**,
and **clipping to rounded corners**. So a second renderer draws them, using the CPU rasteriser the
text engine already depends on to rasterise the glyphs in its own font atlas — the renderer was
already in the binary, and this uses the copy that is there rather than adding a second one.

**A plugin asks for it in three places and any one of them says no**: `ui.chrome = vello` in the
manifest, the provider's own answer, and the `plugins.chrome` setting. A provider that draws only with
the ordinary painter costs no pixmap, no rasterisation and no texture.

**The elevation never introduces a hue.** The pale half is the surface *lifted* and the dark half is
black at an alpha, so the palette stays closed while the pane gains a whole dimension. And the pale
half is barely there, which was measured rather than judged: lifting by eighteen read as a bright grey
rim round every surface.

**Five things about the cost, and every one was measured.**
`cargo run --release -p unluminous-app --example vello_cost` measures them again.

- **Nothing is rasterised on a frame where nothing changed** — a comparison of the kept shape list,
  the canvas rectangle and the scale, 0.001 ms and no allocation. It is the list and not a hash of it,
  because a collision would serve stale pixels.
- **A hover deliberately does not change the decoration.** A card keeps the same elevation under the
  pointer and the pointer's answer is a wash painted on top, because moving the pointer across a board
  is the commonest thing anybody does on one.
- **A raised surface's shadows are cut to the band around it**, because the surface is opaque and is
  painted over its own shadows: unclipped, one lane cost 3.3 ms of Gaussian that was then covered up.
  43 ms to 20 for a whole board.
- **The canvas is the decoration's own bounding box, not the pane's**, because rasterising has a floor
  of about two nanoseconds a pixel whether anything is drawn there or not.
- **The rasteriser's multithreading is the big lever and it cannot be pulled.** It took the board from
  20.1 ms to 5.5 — and every screenshot test then panicked inside it, from the text engine's own
  glyphs: cargo features are additive, so enabling it changes the default settings for the text engine
  too, and its glyph rasteriser never flushes.

**And it misses the budget it opened with**, which is said plainly and then revised rather than
softened. The budget was a third of a frame at sixty a second, about 5 ms. A four-lane board of
twenty-four cards over 1400 by 900 points costs **20.7 ms** on a changed frame, so a drag on a full
board runs at something like 40 a second. The revised requirement is four lines: a still frame must be
free, a changed frame may cost more than a frame while something is actually moving, it must be
possible to say no, and the route back to the original number must be written down.
`Settings -> Appearance` has a tick box that turns the whole thing off, at no cost at all, which is
the honest bottom of it: the depth is worth the milliseconds or it is not, and the person decides.
