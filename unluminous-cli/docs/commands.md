# Driving Unluminous from the command line

`unluminous-cli` drives a **running** Unluminous window. Everything the menus, the keyboard and the mouse can
ask for is a command, and every command answers with either a sentence or, with `--json`, a value a
program can read.

This document is written to be handed to an AI agent whole. If you are an agent, read the next two
sections and then work from the reference at the bottom.

**If your client speaks the Model Context Protocol, you do not need this document at all.** Unluminous has
an MCP server, generated from the same list of commands, so the tools are the commands and they
cannot fall behind. `unluminous-cli mcp install claude`, or the buttons in `Settings -> Tools -> MCP`.
[mcp.md](mcp.md) is the whole of it.

## The four things to know first

1. **Always pass `--json`.** Without it you get a sentence meant for a person; with it you get
   `{"ok":true,"command":"…","message":"…","result":{…}}`, and `ok` tells you whether it worked. A
   failure is `{"ok":false,"command":"…","error":{"code":"…","message":"…"}}`.
2. **`unluminous-cli commands --json` prints every command as data** — the areas, the arguments, the
   flags, the examples. It needs no running Unluminous. It is the same list this document is generated
   from, so it can never be out of date.
3. **A command is `unluminous-cli <area> <verb>`** — the thing first, then what to do to it:
   `tab open`, `terminal send`, `modal results`, `settings set`. Six commands have no area:
   `status`, `instances`, `launch`, `quit`, `commands`, `version`.
4. **`unluminous-cli status --json` tells you where you are** — the project, the tabs, the panes, the
   terminal, the modal that is open, the settings and git, in one answer. Start there.

## Getting an Unluminous to talk to

```sh
unluminous-cli instances --json          # the Unluminous windows that are running
unluminous-cli launch C:\jason\dev\unluminous # start one, and wait until it answers
```

`launch` returns only once the new window is answering, so the next command in a script cannot be
too early.

With one Unluminous running, every command goes to it. With several, say which:
`--instance <pid>`, `--instance <port>`, or `--instance <part of the project's path>`. With several
running and none named, the command is refused and lists them rather than guessing.

## Paths

**A relative path is relative to the project folder** — not to wherever you ran the command. That is
one rule for `tab open`, `explorer expand`, `window screenshot`, `tab save-as` and every other path
argument. Give a path in full to reach something outside the project. Every reply says which
absolute path it used, so there is never any doubt.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | It worked. |
| 1 | Unluminous refused it: no such file, no such tab, nothing to undo. |
| 2 | The command line was wrong: no such command, no such flag, a missing argument. |
| 3 | No Unluminous is running, or the one named could not be reached. |
| 4 | Several Unluminous windows are running and none was named with `--instance`. |
| 5 | Unluminous was reached but did not answer in time. |

`2` is your mistake, `1` is Unluminous's answer, and `3`, `4` and `5` are about the connection.

The `error.code` in a JSON reply is the same thing in words: `not-found`, `not-applicable`, `usage`,
`unknown-command`, `refused`, `failed`, `timed-out`, `not-running`, `several-instances`.

## Flags that work on every command

| Flag | What it does |
|---|---|
| `--json` | Print the whole reply as JSON. Always pass this from a program. |
| `--instance <pid\|port\|path>` | Which Unluminous, when several are running. |
| `--quiet` | Print nothing when it worked. The exit code still says whether it did. |
| `--timeout <milliseconds>` | How long to wait for an answer. 15000 by default. Lower it to fail fast. A command that waits for something of its own — `terminal read --wait-for`, `debug start --wait-for-pause`, `git action --wait` — is still waited out in full. |
| `--dry-run`, `-n` | Print the command and arguments that *would* be sent, and send nothing. Needs no running Unluminous, so it checks a script before there is a window. |
| `--no-color` | Never colour the output. `NO_COLOR` in the environment does the same. |
| `--help` | Help for the command, or for the whole CLI. |
| `--version`, `-V` | The version. |

The single-letter forms `-h`, `-n`, `-q` and `-V` are read **only before the command name**
(`unluminous-cli -n tab open x`). After it, only the long `--` forms are Unluminous's — which is what keeps a
shell command's own `-n` safe in `unluminous-cli terminal send git log -n 5`.

## Quoting, and the commands that take the rest of the line

Some arguments swallow everything after them, so a shell command needs no quotes:

```sh
unluminous-cli terminal send git log --oneline -n 5
```

`git log --oneline -n 5` is all sent to the shell. One rule decides what is text and what is not:

> **Unluminous's own flags are recognised anywhere on the line. Anything else is text.**

So `--oneline` is text, because Unluminous has no such flag; `--json` is Unluminous's wherever it sits, so this
does what it looks like:

```sh
unluminous-cli settings set appearance.font.size 20 --json
unluminous-cli terminal send --no-enter cd ..
unluminous-cli terminal send git status --no-enter      # the same thing; --no-enter is Unluminous's
```

To send text that *is* one of Unluminous's flags, put `--` in front of it — after that nothing is a flag:

```sh
unluminous-cli terminal send -- curl --json https://example.com
```

The arguments that take the rest of the line are marked in the reference below. They are
`terminal send`'s text, `editor set-text`, `editor insert`, `explorer filter`, `modal type`,
`window message` and `settings set`'s value.

## Recipes

**Open a file and look at it.**

```sh
unluminous-cli tab open README.md --json
unluminous-cli editor text --from-line 1 --to-line 20 --json
```

**Find a file without knowing where it is.** `Go to File` matches a subsequence, so `mdrs` finds
`markdown.rs`.

```sh
unluminous-cli modal open go-to-file --query mdrs --json
unluminous-cli modal results --limit 5 --json
unluminous-cli modal accept 0 --json
```

**Search the project's text and jump to a match.** The search runs on a thread, so wait for it.

```sh
unluminous-cli modal open find-in-files --query "fn main" --json
unluminous-cli modal results --wait 5000 --limit 10 --json
unluminous-cli modal accept 0 --json
```

**Run a shell command and read what it said.**

```sh
unluminous-cli terminal show --json
unluminous-cli terminal send cargo --version
unluminous-cli terminal read --wait-for cargo --timeout 15000 --json
```

**Edit a file and save it.**

```sh
unluminous-cli tab open notes.md --json
unluminous-cli editor caret --line 1 --column 1 --json
unluminous-cli editor insert "# Notes\n\n" --json
unluminous-cli tab save --json
```

**Change how it looks, then look at it.**

```sh
unluminous-cli settings set appearance.font.size 20 --json
unluminous-cli settings set appearance.background.opacity 0.6 --json
unluminous-cli window screenshot _agent_output/unluminous.png --json
```

**Mark the passages a piece of work is about.** A highlight is a colour behind a range of text. It
stays until it is cleared, it comes back next time the project is opened, and it moves with the text
as the file is edited. The file does not have to be open.

```sh
unluminous-cli highlight add src/main.rs --from-line 40 --to-line 58 --color blue --json
unluminous-cli highlight add src/main.rs --text "unwrap()" --color pink --json
unluminous-cli highlight list --all --json
unluminous-cli highlight clear src/main.rs --json
```

**Mark many passages across many files in one call.** This is the shape to use when the places are
already worked out — one request rather than twenty, and none of the files is opened.

```sh
cat > marks.json <<'JSON'
[
  { "path": "src/main.rs",     "fromLine": 40, "toLine": 58, "color": "blue" },
  { "path": "src/parser.rs",   "fromLine": 12, "toLine": 19, "color": "yellow" },
  { "path": "docs/design.md",  "fromLine": 3,  "toLine": 3,  "color": "green" }
]
JSON
unluminous-cli highlight apply --from-file marks.json --replace --json
unluminous-cli window screenshot _agent_output/marked.png --json
```

`--replace` clears every mark in the project first, so what is applied is all there is — which is
what to use when the marks are the current state of a piece of work rather than something to add to.
A row that cannot be applied is reported against its number and the rest of the list still goes in.

**Find where a name is defined, and everywhere it is used.** Unluminous reads a project's definitions
from the same tokeniser that colours it, so the answer is instant and it is honest about what it
does not know: where two files define the same name, both are listed and neither is guessed at.
A file whose language has not said what a definition looks like has none — `.txt`, Markdown and
CSS among them — and the commands say so rather than answering emptily.

```sh
unluminous-cli editor caret --line 42 --column 9 --json
unluminous-cli editor definition --json
unluminous-cli editor definition --open --json
unluminous-cli editor references --json
unluminous-cli editor navigate-back --json
```

Each reference says whether it is code or a word inside a comment or a string. `--code-only` leaves
the textual ones out, which is usually what a script wants.

**Rename a name everywhere it is used.** Print the change set first; `--apply` makes it. An open tab
is edited as a document — one undo step, and it is left with unsaved changes rather than being
written behind your back — and a closed file is checked to still hold the old name before it is
rewritten. A file that changed since the search is skipped whole and reported by name.

```sh
unluminous-cli editor caret --line 42 --column 9 --json
unluminous-cli editor rename open_the_result --json
unluminous-cli editor rename open_the_result --apply --json
unluminous-cli tab save --json
```

The default scope follows what the name resolves to: a variable, a parameter or a name with no known
definition changes in **this file**, and a function, type, constant or module changes across the
**project**. `--scope file` and `--scope project` say so outright, and `--include comments,strings`
adds the textual matches, which are left alone by default.

**Finish a name that is half typed.** The editor offers the names the word under the caret could
become — this file's own words and definitions, the other open tabs' definitions, the project's, and
the language's own keywords — ranked best first. `--choose` applies one of them to the word being
typed, which is exactly what pressing `Enter` on that row in the popup does.

```sh
unluminous-cli editor caret --line 42 --column 9 --json
unluminous-cli editor complete --json
unluminous-cli editor complete --choose open_the_match --json
```

Matching is a subsequence and it ignores case, so `lyt` finds `layout` and `pt` finds `paint_text`.
The row equal to what has already been typed is never offered, because taking it would change
nothing. A file no plugin claims — Markdown, plain text, a picture — has no completions and says so.

**Do something with no command of its own.** Every menu entry has a name:

```sh
unluminous-cli action list --json
unluminous-cli action run toggle-line-numbers --json
unluminous-cli action run highlight-yellow --json
unluminous-cli action run clear-highlight --json
unluminous-cli action run go-to-definition --json
unluminous-cli action run find-references --json
```

## Two things the CLI will not do

**It will not open a file chooser.** `open-file`, `open-folder` and `save-as` are entries on the File
menu that ask the platform for a window somebody has to click in, which from a script is a window
nobody is looking at. `action run` refuses all three and names the command that takes the path
instead: `tab open`, `project open`, `tab save-as`.

**It will not drive the commit panel's message and file list.** `git action commit` opens the panel;
committing is done in it, or with git in a terminal.

## Adding a command

Unluminous's rule is that a new feature comes with a command and with documentation. Both are enforced
rather than remembered:

- A command is a row in `unluminous-cli/src/catalogue.rs` and an arm in
  `crates/unluminous-app/src/app/cli.rs`. The client parses against the catalogue, so a command in it is
  a command the CLI accepts.
- A **menu entry** needs nothing at all: `action list` walks the real menus, and a test in
  `crates/unluminous-app/src/app/action_names.rs` fails if a menu entry has no name.
- The reference below must then be regenerated:
  `cargo run -p unluminous-cli --example reference`. A test in `unluminous-cli/src/documentation.rs` fails
  while a command has no section here, while a section's usage line is out of date, or while a
  section describes a command that no longer exists.

---

The rest of this document is generated from the catalogue. Do not edit it by hand; run
`cargo run -p unluminous-cli --example reference` instead.

<!-- begin generated reference -->

## Commands with no area

Commands typed on their own, because they are about the CLI or about a whole Unluminous rather than about one part of a window.

### status

```
unluminous-cli status [--section <name>]
```

Everything about the window in one answer: its version and build date, the project, the tabs, the panes, the terminal, who holds the keyboard, the modal that is open, the settings and git. Ask for one part with --section and the answer is only that part. `--section keyboard` is the one to read when typing goes somewhere unexpected: it says which surface Unluminous gave the keys to, and whether a text box anywhere has egui's own focus - while one has, every other surface stands aside. `--section servers` says what each language server is doing.

- `--section <name>` — One part of the answer: editor, tabs, panes, panels, explorer, terminal, keyboard, modal, settings, git, servers, window, project or message. Several, comma-separated, for more than one. The whole answer when it is left out.

```sh
unluminous-cli status --json
unluminous-cli status --section servers --json
```

### instances

```
unluminous-cli instances
```

The Unluminous windows that are running, with the port and the project of each. Answered without talking to any of them.

```sh
unluminous-cli instances --json
```

Answered by the CLI itself; no Unluminous needs to be running.

### launch

```
unluminous-cli launch [folder] [--timeout <milliseconds>] [--no-wait]
```

Start another Unluminous on a folder and wait until it answers.

- `folder` (optional) — The project to open. The current folder when it is left out.

- `--timeout <milliseconds>` — How long to wait for the new window to answer. 20000 by default.
- `--no-wait` — Return as soon as the process starts, without waiting for it to answer.

```sh
unluminous-cli launch C:\jason\dev\unluminous
unluminous-cli launch . --timeout 40000
```

Answered by the CLI itself; no Unluminous needs to be running.

### setup

```
unluminous-cli setup [--check] [--remove] [--force] [--agents <list>] [--path] [--no-path] [--no-voice] [--installer]
```

Finish setting Unluminous up on this machine: put `unluminous-cli` on the path, connect every coding agent found (Claude Code, Codex, OpenCode, Pi) to Unluminous's MCP server, say which API keys are set, check that the server answers, download the speech model for dictation when this build did not come with it, and ask about the microphone. The installers run it; running it again changes nothing. An entry an agent already has that points at another Unluminous is left alone. Restart an agent to see the tools it was given.

- `--check` — Say what is and is not set up, and change nothing.
- `--remove` — Take out every `unluminous` entry that starts this program, and the path entry `setup` made. Entries pointing at another program are left.
- `--force` — Replace an agent's `unluminous` entry, or a link, that points at another program.
- `--agents <list>` — Only these agents, separated by commas: `claude`, `codex`, `opencode`, `pi`. All of them by default.
- `--path` — Put `unluminous-cli` on the path even when this is a build rather than an installed copy.
- `--no-path` — Leave the path alone.
- `--no-voice` — Do not download the speech model or ask about the microphone. The Windows installer passes it, because its own `voice` task does that.
- `--installer` — Also write the report to `setup.log` in Unluminous's settings folder. The Windows installer passes it, because nothing reads the output of a program it runs hidden.

```sh
unluminous-cli setup
unluminous-cli setup --check --json
unluminous-cli setup --agents claude
unluminous-cli setup --remove
```

Answered by the CLI itself; no Unluminous needs to be running.

### quit

```
unluminous-cli quit
```

Close the window, every project tab in it. Its settings and what each tab had open are written down first, as they are when it is closed by hand. `project tab-close` closes one tab.

```sh
unluminous-cli quit
```

### commands

```
unluminous-cli commands [name]
```

Every command this CLI has, as data: the areas, the arguments, the flags and the examples. This is what to read first when a program or an agent is driving Unluminous.

- `name` (optional) — One command, such as `terminal send`, instead of all of them.

```sh
unluminous-cli commands --json
unluminous-cli commands "modal open" --json
```

Answered by the CLI itself; no Unluminous needs to be running.

### batch

```
unluminous-cli batch <steps> [--keep-going]
```

Run several commands in one call, in order, and answer with what each did. Each step is a command line exactly as its usage line shows it, such as `tab open src/main.rs`. The first step that fails stops the rest unless --keep-going is given.

- `steps` — The command lines to run: a JSON array of strings, or one string with a command on each line.

- `--keep-going` — Run every step even when one fails, and count the failures.

```sh
unluminous-cli batch "tab open src/main.rs
tab open src/shapes.rs
pane split --tab 1"
unluminous-cli batch '["highlight add src/main.rs --from-line 11","highlight add src/main.rs --from-line 23"]' --keep-going
```

Answered by the CLI itself; no Unluminous needs to be running.

### version

```
unluminous-cli version
```

What version this command line tool is. The version and build date of the Unluminous editor it is talking to are in `status`, and `modal open about` shows them in the window.

```sh
unluminous-cli version
```

Answered by the CLI itself; no Unluminous needs to be running.

## window — the window itself

`window screenshot` is how to see what a command did. The picture is of the real window, so it is evidence rather than a description.

### window screenshot

```
unluminous-cli window screenshot <file> [--timeout <milliseconds>]
```

Write what the window is showing to a PNG file. The picture is of the real window, so it is how what a command did can be looked at.

- `file` — Where to write the PNG. A folder that is not there is made.

- `--timeout <milliseconds>` — How long to wait for the picture. 5000 by default.

```sh
unluminous-cli window screenshot _agent_output/after.png
```

### window focus

```
unluminous-cli window focus
```

Bring the window to the front and give it the keyboard.

```sh
unluminous-cli window focus
```

### window size

```
unluminous-cli window size [--width <points>] [--height <points>]
```

Read how large the window is, or set it. A fixed size is what makes two screenshots comparable.

- `--width <points>` — How wide to make it.
- `--height <points>` — How tall to make it.

```sh
unluminous-cli window size
unluminous-cli window size --width 1100 --height 720
```

### window position

```
unluminous-cli window position [--x <points>] [--y <points>]
```

Read where the window is on the screen, or move it.

- `--x <points>` — How far from the left of the screen.
- `--y <points>` — How far from the top of the screen.

```sh
unluminous-cli window position --x 40 --y 40
```

### window message

```
unluminous-cli window message [text]
```

Read the line the status bar is showing, or put a line of your own there.

- `text` (optional) — What to show. The line is cleared when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli window message
unluminous-cli window message Ready for the next step
```

### window shortcuts

```
unluminous-cli window shortcuts [--bar <rail|top>]
```

Every shortcut the side bar (the rail down the left) and the top bar can hold: the pane and tab buttons, and the three top bar tools Text Options, View Modes and Run Configurations. Each says its kind, its home bar, and whether it is pinned to each bar now. A tool pinned to the side bar is a button whose flyout holds the tool's own controls. This is what a right click on an empty part of a bar shows as a gallery of cards.

- `--bar <rail|top>` — Only the shortcuts pinned to this bar.

```sh
unluminous-cli window shortcuts --json
unluminous-cli window shortcuts --bar top
```

### window pin

```
unluminous-cli window pin <name> [--bar <rail|top>]
```

Pin a shortcut to the side bar or the top bar, which is what clicking its card in the gallery does. A pane pinned to the top bar is a round chip there, and a tool pinned to the side bar is a button with a flyout. Written to the `rail.pinned`, `rail.unpinned`, `title_bar.pinned` and `title_bar.unpinned` settings. `window shortcuts` lists the names.

- `name` — The shortcut's name, such as `Project`, `Database pane` or `Run Configurations`. Case does not matter. Everything after it on the line belongs to it.

- `--bar <rail|top>` — Which bar. The side bar, `rail`, when it is left out. Put it before the name, which takes the rest of the line.

```sh
unluminous-cli window pin Run Configurations
unluminous-cli window pin --bar top Terminal tile
```

### window unpin

```
unluminous-cli window unpin <name> [--bar <rail|top>]
```

Take a shortcut off the side bar or the top bar, which is what `Unpin from Side Bar` on its right click menu does. The buttons after it close up. `window pin` puts it back.

- `name` — The shortcut's name. Case does not matter. Everything after it on the line belongs to it.

- `--bar <rail|top>` — Which bar. The side bar, `rail`, when it is left out. Put it before the name, which takes the rest of the line.

```sh
unluminous-cli window unpin Database pane
unluminous-cli window unpin --bar top View Modes
```

### window move

```
unluminous-cli window move <name> [--bar <rail|top>]
```

Move a shortcut from one bar to the other: pinned to the bar named and taken off the other one, which is what `Move to Top Bar` and `Move to Side Bar` on its right click menu do.

- `name` — The shortcut's name. Case does not matter. Everything after it on the line belongs to it.

- `--bar <rail|top>` — The bar it goes to. Required. Put it before the name, which takes the rest of the line.

```sh
unluminous-cli window move --bar rail Run Configurations
unluminous-cli window move --bar top Project
```

## browser — rendered web pages in Unluminous tabs

Rendered tabs use the operating system browser engine. Local HTML is served from a constrained project origin, so its CSS, scripts and images work without exposing the filesystem to page JavaScript. Every rendered tab and every browser node has a view of its own, so several pages render at once, each with its own address, title and history. These commands act on the tab that is showing in the editing area and say so when it is not a rendered one. A link clicked in a page opens a new tab beside it, or a new browser node beside a node, unless `browser.links` is `same-tab`.

### browser open

```
unluminous-cli browser open <address> [--system]
```

Render an HTTP address or local HTML file in a new Unluminous tab, or with `--system` open an HTTP address in the person's default browser outside Unluminous, which is what `Open in Default Browser` on a link's right click menu does.

- `address` — An HTTP or HTTPS address, or an HTML path relative to the project folder. Everything after it on the line belongs to it.

- `--system` — Open the address in the default browser of the operating system instead. Only http and https addresses.

```sh
unluminous-cli browser open https://example.com
unluminous-cli browser open examples/site/index.html
unluminous-cli browser open --system https://example.com
```

### browser status

```
unluminous-cli browser status
```

Read the address, title, loading state, whether the page has its own view yet (`live`) and how many views the window has (`views`), whether it holds the keyboard (`showing`), and the history directions of the rendered tab that is showing.

```sh
unluminous-cli browser status --json
```

### browser history

```
unluminous-cli browser history [text]
```

List the addresses visited in Unluminous's browser tabs and nodes, in every project, the most visited first. The list is kept in the settings folder, so it survives a restart and an upgrade, and it is what the address fields offer while an address is typed. With words given, only the addresses whose address or title holds every one of them.

- `text` (optional) — Words to look for in the address or the title. Everything after it on the line belongs to it.

```sh
unluminous-cli browser history
unluminous-cli browser history github egui --json
```

### browser back

```
unluminous-cli browser back
```

Go back through the rendered tab's own history, which is kept apart from every other tab's.

```sh
unluminous-cli browser back
```

### browser forward

```
unluminous-cli browser forward
```

Go forward through the rendered tab's own history.

```sh
unluminous-cli browser forward
```

### browser reload

```
unluminous-cli browser reload
```

Reload the rendered tab that is showing, including its linked local resources.

```sh
unluminous-cli browser reload
```

### browser zoom

```
unluminous-cli browser zoom [factor]
```

Zoom the page of the rendered tab that is showing, as Ctrl or Cmd with the wheel does. With nothing it says the zoom.

- `factor` (optional) — 0.25 to 5, `in`, `out` or `reset`.

```sh
unluminous-cli browser zoom 1.5
```

### browser find

```
unluminous-cli browser find [text] [--next] [--previous] [--case] [--word] [--close]
```

Find words in the page that holds the keyboard, or the browser tab showing, as `Ctrl`/`Cmd`+`F` over a page does; ask again with no words for the count.

- `text` (optional) — The words to find. Everything after it on the line belongs to it.

- `--next` — The next match.
- `--previous` — Go to the previous match.
- `--case` — Match case.
- `--word` — Whole words only.
- `--close` — Put the bar away.

```sh
unluminous-cli browser find example
unluminous-cli browser find --next
unluminous-cli browser find --json
```

### browser hit

```
unluminous-cli browser hit <x> <y>
```

Say whether a real click at a place in the window reaches a page or the window, asked of the platform's hit test.

- `x` — Across the window, in its own points.
- `y` — Down the window.

```sh
unluminous-cli browser hit 400 300 --json
```

## tab — the files that are open

Open, show, save and close files. A tab holds a file. A relative path is resolved against the project folder, and every reply says which absolute path it used.

### tab open

```
unluminous-cli tab open <path> [--transient] [--permanent]
```

Open a file in a tab of its own and show it, so opening several files leaves a tab for each. A picture opens as a picture; anything else opens as text.

- `path` — The file. A relative path is resolved against the project folder.

- `--transient` — Show it in the tab a single click in the explorer reuses, so the next file opened this way replaces it.
- `--permanent` — Kept for older callers: every tab this opens is already a tab of its own.

```sh
unluminous-cli tab open README.md
unluminous-cli tab open design/style-guide.md --transient
```

### tab list

```
unluminous-cli tab list
```

The tabs that are open, in order, with the path, the name and whether each has unsaved changes.

```sh
unluminous-cli tab list --json
```

### tab show

```
unluminous-cli tab show <tab>
```

Show a tab that is already open.

- `tab` — Its number counting from 0, or its name, or its path.

```sh
unluminous-cli tab show 2
unluminous-cli tab show README.md
```

### tab close

```
unluminous-cli tab close [tab] [--discard]
```

Close a tab. A tab with unsaved changes is written first, which is what closing one by hand does. Closing the last one leaves an empty untitled tab rather than no tab at all.

- `tab` (optional) — Its number, name or path. The tab that is showing when it is left out.

- `--discard` — Close it without writing what was typed into it.

```sh
unluminous-cli tab close
unluminous-cli tab close notes.md
unluminous-cli tab close --discard
```

### tab reopen

```
unluminous-cli tab reopen
```

Open the last tab that was closed again, in the pane it was closed from. The ten most recent are remembered while this window is open, so running it again reaches the one before that. The file is read from the disk.

```sh
unluminous-cli tab reopen
```

### tab next

```
unluminous-cli tab next
```

Show the next tab, wrapping round at the end.

```sh
unluminous-cli tab next
```

### tab previous

```
unluminous-cli tab previous
```

Show the previous tab.

```sh
unluminous-cli tab previous
```

### tab move

```
unluminous-cli tab move <position> [--tab <tab>] [--pane <number>]
```

Move a tab along its strip, or into another pane, which is what dragging it does. The position counts the tabs of the pane it is going to, as they are on the screen now.

- `position` — Where it goes, counting from 0. Past the end means the end.

- `--tab <tab>` — Which tab to move: its number, name or path. The tab that is showing when it is left out.
- `--pane <number>` — Which pane to move it into, counting from 0. The pane it is already in when it is left out.

```sh
unluminous-cli tab move 0
unluminous-cli tab move 0 --tab notes.md --pane 1
```

### tab new

```
unluminous-cli tab new [--name <name>] [--template <name>] [--set <KEY=VALUE>]
```

Open a tab with no file behind it, empty or from a file template: New Tab on the editor's right click menu.

- `--name <name>` — What it is called, such as notes.md, which decides its language.
- `--template <name>` — A template's name or slug.
- `--set <KEY=VALUE>` — Values for the template's variables, separated by ;.

```sh
unluminous-cli tab new --name notes.md
unluminous-cli tab new --name page --template html-file
```

### tab save

```
unluminous-cli tab save [--path <file>]
```

Write the tab that is showing back to its file. A tab with no file opens the Save dialog.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli tab save
```

### tab save-as

```
unluminous-cli tab save-as <path>
```

Write the tab that is showing to another file, and go on editing that one.

- `path` — Where to write it.

```sh
unluminous-cli tab save-as notes/copy.md
```

### tab reload

```
unluminous-cli tab reload [--discard]
```

Read the file from disk again. A tab with unsaved changes is refused unless you say to throw them away, because there is no undo for that.

- `--discard` — Reload even though the tab has unsaved changes, losing them.

```sh
unluminous-cli tab reload
unluminous-cli tab reload --discard
```

## pane — the editing area split into panes

The editing area can be split into panes side by side, each with its own tabs, which is the reference editor's split view. `pane split` moves the tab that is showing into a new pane on the right — it moves rather than copies, because two tabs on one file would be two documents over one path. A pane holding only that tab keeps it and the new pane opens empty, ready for the next file: opening a file always lands in the pane that has the keyboard.

### pane list

```
unluminous-cli pane list
```

The panes the editing area is split into, with the tabs in each, which tab is showing in each, and which pane has the keyboard.

```sh
unluminous-cli pane list --json
```

### pane split

```
unluminous-cli pane split
```

Put a pane to the right of the one with the keyboard and move the tab that is showing into it. A pane holding only that tab keeps it and the new pane opens empty.

```sh
unluminous-cli pane split
```

### pane move

```
unluminous-cli pane move <left|right>
```

Move the tab that is showing into the pane beside it.

- `direction` — left or right.

```sh
unluminous-cli pane move right
unluminous-cli pane move left
```

### pane place

```
unluminous-cli pane place <pane> <position>
```

Move a whole pane and its tabs along the row, as dragging its strip's empty part does.

- `pane` — Which pane, from 0.
- `position` — Panes before it once moved, counted as now: 0 is far left.

```sh
unluminous-cli pane place 0 2
```

### pane focus

```
unluminous-cli pane focus <pane>
```

Put the keyboard in a pane, so that the next file opened lands in it.

- `pane` — Its number counting from 0, left to right.

```sh
unluminous-cli pane focus 1
```

### pane width

```
unluminous-cli pane width <pane> <fraction>
```

Set one pane's share of the editing area, which is what dragging the divider between two panes does. The other panes share what is left.

- `pane` — Its number counting from 0.
- `fraction` — Its share of the width, between 0.05 and 0.95.

```sh
unluminous-cli pane width 0 0.35
```

### pane unsplit

```
unluminous-cli pane unsplit
```

Fold the pane that has the keyboard into the one beside it, keeping its tabs.

```sh
unluminous-cli pane unsplit
```

### pane unsplit-all

```
unluminous-cli pane unsplit-all
```

Put every tab back into one pane.

```sh
unluminous-cli pane unsplit-all
```

## editor — safely rename symbols everywhere, find every use and definitions

Read and change a file's text in the window: `text` reads it, `insert`, `replace` and `set-text` change it, `comment`, `lines`, `select` and `caret` work on lines, and every one takes `path` to name the file. Use this tool first for project-symbol work. If asked to find every place a name is used, call `references` with `name`; if asked where a name is defined, call `definition`; if asked to rename it everywhere, call `rename` with `name`, `new-name` and `apply: true`. Do not begin those jobs with grep, file search, reads or file edits. Unluminous's native answers combine unsaved live open tabs with the project index, distinguish code from comments and strings, and apply a role-aware project rename as one undo step per open file while safely rewriting closed files. Lines and columns count from 1.

### editor status

```
unluminous-cli editor status [--path <file>]
```

What the tab that is showing holds: its path, how many lines, where the caret is, what is selected, whether it has unsaved changes and which view mode it is in.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor status --json
```

### editor text

```
unluminous-cli editor text [--path <file>] [--from-line <number>] [--to-line <number>]
```

Read the text of the tab that is showing.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--from-line <number>` — The first line to read, counting from 1.
- `--to-line <number>` — The last line to read, counting from 1.

```sh
unluminous-cli editor text
unluminous-cli editor text --from-line 1 --to-line 20
```

### editor set-text

```
unluminous-cli editor set-text [text] [--path <file>] [--from-file <path>]
```

Replace everything in the tab that is showing. One undo puts it back.

- `text` (optional) — The new text. Use --from-file instead for anything long. Everything after it on the line belongs to it.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--from-file <path>` — Read the new text from this file rather than from the command line.

```sh
unluminous-cli editor set-text # Notes
unluminous-cli editor set-text --from-file draft.md
```

### editor insert

```
unluminous-cli editor insert <text> [--path <file>]
```

Type text at the caret, replacing the selection if there is one. It types exactly what it is given: there is no auto-indent, so a line of a function body has to carry its own leading spaces.

- `text` — What to type, exactly as it will appear. \n is a new line and \t is a tab. Nothing is indented for you. Everything after it on the line belongs to it.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor insert Hello
unluminous-cli editor insert "one\ntwo"
```

### editor paste-picture

```
unluminous-cli editor paste-picture [--path <file>] [--from-file <path>]
```

Paste a picture into the Markdown file that is showing: it is written into the images folder beside the file, as <file name>-<n>.png, and a link to it is typed at the caret as a paragraph of its own, which the preview draws. The same as Ctrl+V or Cmd+V with a picture on the clipboard.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--from-file <path>` — Copy this picture file instead of the picture on the clipboard.

```sh
unluminous-cli editor paste-picture --path notes.md
unluminous-cli editor paste-picture --from-file shot.png
```

### editor caret

```
unluminous-cli editor caret [--path <file>] [--line <number>] [--column <number>] [--top]
```

Read where the caret is, or move it. Lines and columns count from 1, which is what the status bar shows.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--line <number>` — The line to move to.
- `--column <number>` — The column to move to. The start of the line when it is left out.
- `--top` — Scroll so the caret's line is at the top of the view, as a link to a function does.

```sh
unluminous-cli editor caret
unluminous-cli editor caret --line 42 --column 5
unluminous-cli editor caret --line 120 --top
```

### editor select

```
unluminous-cli editor select [--path <file>] [--all] [--none] [--from-line <number>] [--from-column <number>] [--to-line <number>] [--to-column <number>]
```

Select some of the text, all of it, or none of it.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--all` — Select the whole document.
- `--none` — Drop the selection, leaving the caret where it was.
- `--from-line <number>` — The line the selection starts on.
- `--from-column <number>` — The column it starts at. 1 when it is left out.
- `--to-line <number>` — The line it ends on.
- `--to-column <number>` — The column it ends at. The end of the line when it is left out.

```sh
unluminous-cli editor select --all
unluminous-cli editor select --from-line 3 --to-line 6
```

### editor indent

```
unluminous-cli editor indent [--path <file>] [--space]
```

Indent each line the selection touches, or the line the caret is on when nothing is selected, by one tab at the start of the line — or one space with --space. This is what Tab and Space do over a selection in the editing area, and the selection stays over the text it covered.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--space` — Indent with a space rather than a tab, which is what the Space key does.

```sh
unluminous-cli editor indent
unluminous-cli editor indent --space
```

### editor dedent

```
unluminous-cli editor dedent [--path <file>] [--space]
```

Remove one indent from each line the selection touches, or the caret's line when nothing is selected — one tab, or one space with --space. This is what Shift+Tab and Shift+Space do over a selection. A line with none, or indented with the other unit, is left alone.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--space` — Remove a space rather than a tab, which is what Shift+Space does.

```sh
unluminous-cli editor dedent
unluminous-cli editor dedent --space
```

### editor comment

```
unluminous-cli editor comment [--path <file>] [--toggle] [--block]
```

Comment or uncomment the lines the selection touches, or the caret's line when nothing is selected, with the marker this file's language uses. It is the same command both ways. The marker comes from the plugin that claims the file, so a language that names none is refused rather than guessed at.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--toggle` — Use the line comment marker, such as // or #. This is what it does when neither flag is given.
- `--block` — Use the block comment markers instead, such as /* and */, wrapping the whole selection once rather than each line.

```sh
unluminous-cli editor comment --toggle
unluminous-cli editor comment --block
```

### editor lines

```
unluminous-cli editor lines <duplicate|delete|move|join|sort> [--path <file>] [--by <number>]
```

Edit whole lines: duplicate, delete, move up or down, join, or sort. Each is one undo step, and each is about the lines the selection touches, or the caret's line when nothing is selected. Sort needs a selection.

- `what` — duplicate, delete, move, join or sort.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--by <number>` — For move: how far and which way. -1 is up and 1 is down, which is what Alt+Up and Alt+Down send.

```sh
unluminous-cli editor lines duplicate
unluminous-cli editor lines delete
unluminous-cli editor lines move --by -1
unluminous-cli editor lines join
unluminous-cli editor lines sort
```

### editor bracket

```
unluminous-cli editor bracket [--path <file>] [--offset <bytes>] [--line <number>] [--column <number>] [--go]
```

The bracket answering the one beside the caret, as both byte offsets and both line and column positions. It tells a bracket in a comment or a string from one in the code, which a search for the character cannot. --go moves the caret to it.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--offset <bytes>` — Ask about this position in the file rather than about the caret.
- `--line <number>` — Ask about this line, counting from 1.
- `--column <number>` — The column on that line. 1 when it is left out.
- `--go` — Move the caret to the bracket that answers it.

```sh
unluminous-cli editor bracket --json
unluminous-cli editor bracket --go
```

### editor trim

```
unluminous-cli editor trim [--path <file>]
```

Take the trailing whitespace off every line of the tab that is showing, as one undo step. The editor.trim setting does this on every save; this asks for it once. Refused for a Markdown file, where two trailing spaces are a line break.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor trim
```

### editor undo

```
unluminous-cli editor undo [--path <file>]
```

Undo the last edit in the tab that is showing.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor undo
```

### editor redo

```
unluminous-cli editor redo [--path <file>]
```

Redo the edit that was last undone.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor redo
```

### editor view

```
unluminous-cli editor view <raw|side|preview> [--path <file>]
```

Choose how a file with a preview is shown: the source, the source and the preview side by side, or the preview. Markdown and Mermaid files have one; nothing else does, and only a file with a preview can be shown any way but raw.

- `mode` — raw, side or preview.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli editor view preview
unluminous-cli editor view side
```

### editor scroll

```
unluminous-cli editor scroll [--path <file>] [--line <number>] [--to <points>] [--top] [--bottom] [--preview]
```

Read how far the tab that is showing is scrolled, or scroll it. With no flags it reports both halves of the side by side view. In side by side the other half follows, exactly as it does when you scroll with the wheel.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--line <number>` — Scroll so this line is at the top, counting from 1.
- `--to <points>` — Scroll to this many points down the page.
- `--top` — Scroll to the top.
- `--bottom` — Scroll to the bottom.
- `--preview` — Scroll the Markdown preview rather than the source.

```sh
unluminous-cli editor scroll --json
unluminous-cli editor scroll --line 120
unluminous-cli editor scroll --preview --top
```

### editor preview

```
unluminous-cli editor preview
```

Read the preview of the tab that is showing: a Markdown page as plain text with where its pictures, diagrams and links are, or, for a Mermaid file, what the diagram came out as. Under `--json` each link reports the bytes of its words and the address it goes to, with a reference definition already resolved, so a document's links can be read without parsing its source.

```sh
unluminous-cli editor preview --json
```

### editor preview-select

```
unluminous-cli editor preview-select [--from <bytes>] [--to <bytes>] [--all] [--none] [--copy]
```

What is selected in the Markdown preview, and selecting something in it. The preview is read only, so a selection there is for reading and copying rather than editing; the offsets are into the preview's own text, which is what `editor preview` prints.

- `--from <bytes>` — Where the selection starts in the preview's text.
- `--to <bytes>` — Where it ends. The end of the text when it is left out.
- `--all` — Select the whole preview.
- `--none` — Select nothing.
- `--copy` — Put whatever is selected on the clipboard.

```sh
unluminous-cli editor preview-select --json
unluminous-cli editor preview-select --all --copy
unluminous-cli editor preview-select --from 0 --to 40
```

### editor definition

```
unluminous-cli editor definition [name] [--path <file>] [--offset <bytes>] [--line <number>] [--column <number>] [--open]
```

Where a name is defined, from Unluminous's live open tabs and project symbol index. Give the name directly or leave it out for the word at the caret; every candidate is printed best first and --open navigates through the editor.

- `name` (optional) — The name to find. The word at the caret when it is left out.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--offset <bytes>` — Ask about this position in the file rather than about the caret.
- `--line <number>` — Ask about this line, counting from 1.
- `--column <number>` — The column on that line. 1 when it is left out.
- `--open` — Go to the best candidate, opening its file as a tab.

```sh
unluminous-cli editor definition --json
unluminous-cli editor definition Rect --open --json
unluminous-cli editor definition --line 42 --column 9 --open
```

### editor find

```
unluminous-cli editor find [text] [--path <file>] [--match-case] [--whole-word] [--next] [--previous] [--close] [--limit <number>]
```

Find text in the file that is showing, the way Ctrl+F does: the count, every match's line and column, and the one that is current selected in the window so a screenshot shows it. Use this rather than reading the whole file to locate a string. It changes nothing; `editor replace` is the edit.

- `text` (optional) — What to look for. The bar's current search when it is left out.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--match-case` — Only matches spelt with the same capitals count.
- `--whole-word` — Only matches with no letter, digit or underscore either side of them count.
- `--next` — Move to the match after the one that is current, wrapping round the end of the file.
- `--previous` — Move to the match before it, wrapping round the start.
- `--close` — Put the Find bar away, leaving the caret on the match it was on.
- `--limit <number>` — List at most this many matches. 50 when it is left out, and 0 means all of them.

```sh
unluminous-cli editor find relayout --json
unluminous-cli editor find Rect --whole-word --match-case --json
unluminous-cli editor find --next --json
unluminous-cli editor find --close
```

### editor replace

```
unluminous-cli editor replace <text> <with> [--path <file>] [--match-case] [--whole-word] [--all] [--apply]
```

Replace text in the file that is showing. Use this for a string, a comment, a URL or a number - `editor rename` is for a symbol and is the better tool when it applies, because it knows code from comments. Without --apply it says how many matches there are and changes nothing. Applying is one undo step whether it changes one match or four hundred.

- `text` — What to look for.
- `with` — What to put in its place. Give an empty string to delete it.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--match-case` — Only matches spelt with the same capitals count.
- `--whole-word` — Only matches with no letter, digit or underscore either side of them count.
- `--all` — Replace every match rather than only the one that is current.
- `--apply` — Make the change. Without it the count is printed and nothing is edited.

```sh
unluminous-cli editor replace teh the --all --json
unluminous-cli editor replace teh the --all --apply
unluminous-cli editor replace 0.34.2 0.35.0 --match-case --all --apply
```

### editor references

```
unluminous-cli editor references [name] [--path <file>] [--timeout <milliseconds>] [--code-only]
```

Use this instead of grep to find every place a name is used across the project: the file, line, column and whether it is code or a word inside a comment or string. Reads unsaved open tabs as they stand and everything else from the disk.

- `name` (optional) — The name to look for. The word at the caret when it is left out.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--timeout <milliseconds>` — How long to wait for the search. 10000 by default.
- `--code-only` — Leave out the matches inside comments and strings.

```sh
unluminous-cli editor references --json
unluminous-cli editor references open_the_match --json
```

### editor rename

```
unluminous-cli editor rename <new-name> [--path <file>] [--name <text>] [--scope <file|project>] [--include <comments,strings>] [--timeout <milliseconds>] [--apply]
```

Use this instead of file edits to rename a symbol everywhere through Unluminous's role-aware references. Comments and strings stay untouched unless included; without --apply it previews. Applying edits each open tab as one undo step, leaving it with unsaved changes, and writes every file that is not open straight to the disk — the answer counts the two apart, as `wrote` and `openTabs`.

- `new-name` — What to call it. It has to be a word of this language and not one of its keywords.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--name <text>` — Rename this name rather than the word at the caret.
- `--scope <file|project>` — Which files to change. The default follows what the name resolves to: a variable or a name with no known definition is this file, and a function, type, constant or module is the project.
- `--include <comments,strings>` — Also change the matches inside comments or strings, which are left alone by default.
- `--timeout <milliseconds>` — How long to wait for the search that finds them. 10000 by default.
- `--apply` — Make the change. Without it the change set is printed and nothing is edited or written.

```sh
unluminous-cli editor rename open_the_result --json
unluminous-cli editor rename open_the_result --apply
unluminous-cli editor rename total --scope project --include comments --apply
```

### editor complete

```
unluminous-cli editor complete [--path <file>] [--offset <bytes>] [--line <number>] [--column <number>] [--stem <text>] [--limit <number>] [--choose <name>] [--after <text>] [--wait <milliseconds>] [--explain]
```

The names a word could become, best first, with what each row is and where it came from. By default the word is read from the document at the caret; --stem asks hypothetically without editing the document. Inside an import the rows are what can be imported instead. --choose applies a real document row exactly as Enter would, and takes the row's name rather than its position.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--offset <bytes>` — Ask about this position in the file rather than about the caret.
- `--line <number>` — Ask about this line, counting from 1.
- `--column <number>` — The column on that line. 1 when it is left out.
- `--stem <text>` — Ask what this hypothetical word would offer at the position, without inserting it or changing the document.
- `--limit <number>` — Print at most this many rows. 50 when it is left out, and 0 means all of them.
- `--choose <name>` — Apply this row to the word being typed, as Enter would. It is the completion's **name**, never a row number: `--choose 0` is refused with the names there are.
- `--after <text>` — Ask as if this text were typed first: `--after .` lists the members of the value before the caret.
- `--wait <milliseconds>` — How long to wait for the language server's rows. 300 by default; 0 answers from the project's structure alone.
- `--explain` — Say why each row is where it is: every fact the ranking read about it (how the word matched, which sources offered it, its kind against the place, how near its last use is, the server's own order) and the score the ranking gave it. The rows written nearest the caret are added after the first --limit, up to --limit more, each with its rank.

```sh
unluminous-cli editor complete --json
unluminous-cli editor complete --explain --limit 3 --json
unluminous-cli editor complete --stem ar --limit 5 --json
unluminous-cli editor complete --after . --limit 10 --json
unluminous-cli editor complete --limit 5 --json
unluminous-cli editor complete --choose draw_frame
unluminous-cli editor complete --choose ./layout
```

### editor signature

```
unluminous-cli editor signature [--path <file>] [--wait <milliseconds>]
```

The function whose brackets the caret is inside, with its parameters and which one is being typed. From the language server when one runs, otherwise from the project's definitions.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--wait <milliseconds>` — How long to wait for the language server. 300 by default.

```sh
unluminous-cli editor signature --json
```

### editor navigate-back

```
unluminous-cli editor navigate-back
```

Go back to where the caret was before the last jump, reopening the file if its tab was closed.

```sh
unluminous-cli editor navigate-back
```

### editor navigate-forward

```
unluminous-cli editor navigate-forward
```

Undo a navigate-back. Cleared by any new jump, exactly as a browser's forward button is.

```sh
unluminous-cli editor navigate-forward
```

## update — whether a newer Unluminous has been released, and installing it

Releases are on two channels. Every release is a nightly; a nightly that has held up is promoted to stable, the same build. `update.channel` says which one this window follows, stable by default. One request to unluminous.com, which is where the installer is, and to the public GitHub releases only for stable and only if the site does not answer. The window asks once a day on its own unless the `update.check` setting is `off`, and offers a newer version in a notice with Install & Restart and Don't Ask Again. `update versions` lists the newest versions on both channels and `update install <version>` installs any of them, older ones included: the installer is checked against the size and SHA-256 unluminous.com publishes before anything is run.

### update check

```
unluminous-cli update check [--channel <name>] [--timeout <milliseconds>]
```

Whether a newer Unluminous has been released on a channel: stable, the promoted versions, or nightly, every release. One request to unluminous.com, then the public GitHub releases for stable if the site does not answer. Reports; `update install` installs.

- `--channel <name>` — stable or nightly. The `update.channel` setting by default.
- `--timeout <milliseconds>` — How long to wait for the answer. 15000 by default.

```sh
unluminous-cli update check --json
unluminous-cli update check --channel nightly
```

### update install

```
unluminous-cli update install [version] [--channel <name>] [--no-restart]
```

Install & Restart: download a version, check its size and SHA-256, install it, and reopen. With a version or `--channel`, that version or the newest on that channel, older ones included; with neither, the newer version the last check found. Answers at once; `update status` says how far it got.

- `version` (optional) — A version `update versions` lists, such as 1.9.0.

- `--channel <name>` — stable or nightly: the channel the version is on, or whose newest to install. `update.channel` by default.
- `--no-restart` — Download and check it, and install nothing.

```sh
unluminous-cli update install
unluminous-cli update install 1.8.2 --channel stable
unluminous-cli update install --channel nightly --no-restart --json
```

### update skip

```
unluminous-cli update skip [version]
```

Don't Ask Again: the daily check stops offering this version. A later one is offered.

- `version` (optional) — The version. The one the last check found when left out.

```sh
unluminous-cli update skip 0.55.0
```

### update status

```
unluminous-cli update status
```

The last check's answer, an install's progress, the declined version, and the offer showing with its buttons, the channel followed and the versions loaded.

```sh
unluminous-cli update status --json
```

### update versions

```
unluminous-cli update versions [--refresh] [--timeout <milliseconds>]
```

The newest versions on the stable and nightly channels, what `Check for Updates -> Stable` and `-> Nightly` list, with the one running marked. Fetched from unluminous.com when none are loaded or with `--refresh`.

- `--refresh` — Fetch them again even if they are loaded.
- `--timeout <milliseconds>` — How long to wait for unluminous.com. 15000 by default.

```sh
unluminous-cli update versions --json
unluminous-cli update versions --refresh
```

## voice — speech to text in the Agent-Chat prompt, and listening for "Sable"

Engines: `local` (Moonshine, `voice install`) or `endpoint` (`voice.endpoint`). Settings are `voice.*`.

### voice status

```
unluminous-cli voice status
```

Engine, model, microphone access, listening, and the dictation's words so far.

```sh
unluminous-cli voice status --json
```

### voice dictate

```
unluminous-cli voice dictate [on|off] [--from <node>] [--into <where>] [--send]
```

The microphone button: words fill a prompt as they are spoken.

- `state` (optional) — on, off, or nothing to toggle

- `--from <node>` — A chat node's prompt.
- `--into <where>` — description or ticket-chat: the open ticket's description or its Chat tab.
- `--send` — With off: send when done.

```sh
unluminous-cli voice dictate on
```

### voice listen

```
unluminous-cli voice listen [on|off]
```

Always listen for "Sable", then dictate into the side pane. The `voice.always_listen` setting.

- `state` (optional) — on, off, or nothing to toggle

```sh
unluminous-cli voice listen on
```

### voice transcribe

```
unluminous-cli voice transcribe <path> [--live] [--timeout <milliseconds>]
```

Transcribe a WAV file with the chosen engine and answer the text. `--live` plays it in real time into the prompt.

- `path` — A WAV file.

- `--live` — Fill the prompt as it plays.
- `--timeout <milliseconds>` — 120000 by default.

```sh
unluminous-cli voice transcribe clip.wav
```

### voice hear

```
unluminous-cli voice hear <path> [--live]
```

Hear a WAV file as if from the microphone: through the wake word when listening, else into the dictation.

- `path` — A WAV file.

- `--live` — At the speed it was spoken.

```sh
unluminous-cli voice hear clip.wav
```

### voice install

```
unluminous-cli voice install
```

Download the local speech model (66 MB) and ONNX Runtime, for a build no installer made. An installed Unluminous already carries both, and this says so.

```sh
unluminous-cli voice install
```

### voice microphone

```
unluminous-cli voice microphone [ask|open-settings]
```

Microphone access and every input device, with the one dictation uses; choose another with `settings set voice.microphone <name>`. `ask` asks the system for access, `open-settings` opens its privacy page.

- `action` (optional) — ask or open-settings

```sh
unluminous-cli voice microphone
```

## pair — pairing the phone app with the Tasks board on this computer

The desktop is a view of the Tasks board's pairing routes on this computer, and stores nothing: phones, offers and codes live in the board. It finds the board through the `boards` folder in Unluminous's settings folder, or the one conf file `UNLUMINOUS_BOARD_CONF` names. `pair offer` then `pair wait`, `pair confirm` pairs a phone with no dialog; `modal open pair-phone` shows the same offer as a QR code.

### pair status

```
unluminous-cli pair status [--timeout <milliseconds>]
```

The Tasks board this computer found, and what it says about pairing: whether it listens on the home network, its port, its name, how many phones are paired and how many offers are live.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair status --json
```

### pair network

```
unluminous-cli pair network [--timeout <milliseconds>]
```

The addresses a phone can be given (home network, local name, Tailscale name and address) and what Tailscale is doing on this computer: installed, signed in, whether `tailscale serve` is needed and done, and the phones on the tailnet.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair network --json
```

### pair test

```
unluminous-cli pair test [--timeout <milliseconds>]
```

Ask the board to connect to each of its own addresses and say how each went. These results are from this computer; a phone tests each address itself after pairing.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair test --json
```

### pair tailscale-serve

```
unluminous-cli pair tailscale-serve [--timeout <milliseconds>]
```

Run the `tailscale serve` command that passes the board's device port through Tailscale, which is needed when Tailscale runs in userspace mode. Answers with the command and what it printed.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair tailscale-serve
```

### pair offer

```
unluminous-cli pair offer [--user <name>] [--ttl <seconds>] [--timeout <milliseconds>]
```

Make a pairing offer with no dialog and answer with the `link`, the `webLink`, the typed `code` and when it expires, so an agent can hand them to a phone. The offer is the one `modal open pair-phone` shows, and `pair wait`, `pair confirm`, `pair reject` and `pair cancel` act on it.

- `--user <name>` — The account the phone signs in as. The board owner's by default.
- `--ttl <seconds>` — How long the offer lives, 60 to 900. The board's default is 300.
- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair offer --json
unluminous-cli pair offer --user jason --ttl 600
```

### pair wait

```
unluminous-cli pair wait [--timeout <milliseconds>]
```

Wait until a phone has claimed the offer, and answer with the phone's name and model and the six digits both screens show. Nothing is paired until `pair confirm`.

- `--timeout <milliseconds>` — How long to wait for a phone. 10000 by default.

```sh
unluminous-cli pair wait --timeout 120000
```

### pair confirm

```
unluminous-cli pair confirm [--timeout <milliseconds>]
```

Confirm the phone that claimed the offer, after checking the six digits match. This is what issues its token.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair confirm
```

### pair reject

```
unluminous-cli pair reject [--timeout <milliseconds>]
```

Refuse the phone that claimed the offer. No token is made and the offer ends.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair reject
```

### pair cancel

```
unluminous-cli pair cancel [--timeout <milliseconds>]
```

Delete the offer, so its code and link stop working.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair cancel
```

### pair devices

```
unluminous-cli pair devices [--timeout <milliseconds>]
```

Every paired phone: id, name, platform, model, account, when it was paired, when and through which address it was last seen, and the results of its own last test.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair devices --json
```

### pair rename

```
unluminous-cli pair rename <device> <name> [--timeout <milliseconds>]
```

Rename a paired phone.

- `device` — The phone's id or its name.
- `name` — The new name.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair rename 3 Office-iPad
```

### pair revoke

```
unluminous-cli pair revoke <device> [--timeout <milliseconds>]
```

Remove a paired phone. Its token stops working at once and it can pair again.

- `device` — The phone's id or its name.

- `--timeout <milliseconds>` — How long to wait for the board. 45000 by default.

```sh
unluminous-cli pair revoke 3
```

### pair details

```
unluminous-cli pair details [--close]
```

Open or close Details in Pair a Phone (addresses, the computer's own test, the Reachable switch), like the Details button.

- `--close` — Close Details instead of opening it.

```sh
unluminous-cli pair details
unluminous-cli pair details --close
```

### pair guide

```
unluminous-cli pair guide [--close]
```

Open the Tailscale guide for this computer in Pair a Phone, or go back with --close.

- `--close` — Go back to the code instead.

```sh
unluminous-cli pair guide
```

### pair guide-step

```
unluminous-cli pair guide-step <download|check-again|fix-tailscale>
```

Press a button of a Tailscale guide step that is not done: download, check-again or fix-tailscale (which runs `pair tailscale-serve`).

- `step` — download, check-again or fix-tailscale.

```sh
unluminous-cli pair guide-step fix-tailscale
```

### pair copy-command

```
unluminous-cli pair copy-command
```

Copy the `tailscale serve` command to the clipboard, like Copy the command.

```sh
unluminous-cli pair copy-command --json
```

### pair another

```
unluminous-cli pair another
```

After a phone is paired in the dialog, make a new offer for the next phone, like Pair another phone.

```sh
unluminous-cli pair another
```

### pair open

```
unluminous-cli pair open [--card <tailscale|firewall>]
```

Open Pair a Phone at the tailscale or firewall card, the way a phone's request does.

- `--card <tailscale|firewall>` — Which card to open.

```sh
unluminous-cli pair open --card tailscale
```

## board — setting up the Tasks board on this computer for a phone, and its accounts and sessions

The Phone and tablet group of Set Up Unluminous and Settings > Tasks board, by command. Every button there is a command here and reaches the same code. A command that changes something answers at once and the board answers after, so `board status` says how it went. A window that is not the installed Unluminous records `board start`, `board firewall` and `board restart` and changes nothing on the computer.

### board status

```
unluminous-cli board status
```

The Tasks board setup as it stands: whether the board is running and its version, whether its programs are in this app, whether it starts at sign in, the accounts, whether the board is reachable on the home network, the choice for away from home, the public hosts, and for each of the five steps of Phone and tablet whether it is done. Reads the board now.

```sh
unluminous-cli board status --json
```

### board open

```
unluminous-cli board open [--step <name>]
```

Open Set Up Unluminous on the Phone and tablet group, at the step named or at the first step that is not done. The same as `Pair a Phone...` on a computer with no board or no account.

- `--step <name>` — board, account, network, away or ready.

```sh
unluminous-cli board open
unluminous-cli board open --step away
```

### board start

```
unluminous-cli board start
```

Install and start the Tasks board and register it to start when you sign in: on a Mac writes the launch agent files and runs `launchctl bootstrap`; on Windows registers a scheduled task for you, with no administrator, that runs `unluminous.exe --board-service` at sign in and starts it now. The same as `Start the Board` and `Start When I Sign In`. A window that is not the installed Unluminous records the request and changes nothing.

```sh
unluminous-cli board start
```

### board account

```
unluminous-cli board account <username> <password>
```

Make the first account, as `Make Account` does, with the board's local account route. The first account is the owner.

- `username` — The account name.
- `password` — The password, at least 8 characters.

```sh
unluminous-cli board account alex harbor-Notes-42
```

### board password

```
unluminous-cli board password <username> <password>
```

Set an account's password without the old one, as `Change Password` in Settings > Tasks board does.

- `username` — The account name.
- `password` — The password, at least 8 characters.

```sh
unluminous-cli board password alex harbor-Notes-43
```

### board add-account

```
unluminous-cli board add-account <username> <password>
```

Add an account, as `Add an Account` in Settings > Tasks board does.

- `username` — The account name.
- `password` — The password, at least 8 characters.

```sh
unluminous-cli board add-account sam harbor-Notes-44
```

### board sessions

```
unluminous-cli board sessions
```

Every signed in browser and phone of every account: id, account, label, kind and when it was last used. The same as `Sessions` in Settings > Tasks board.

```sh
unluminous-cli board sessions --json
```

### board revoke

```
unluminous-cli board revoke <session>
```

Sign one session out at once, as `Revoke` does. The id is in `board sessions`.

- `session` — The session's id.

```sh
unluminous-cli board revoke s1
```

### board reachable

```
unluminous-cli board reachable <on|off>
```

Turn `Reachable on this network` on or off: whether phones on the home Wi-Fi can find the board. The same switch as in Pair a Phone.

- `state` — on or off.

```sh
unluminous-cli board reachable on
```

### board firewall

```
unluminous-cli board firewall
```

Allow phones through this computer's firewall. On a Mac nothing is changed, because macOS asks once; on Windows it adds the firewall rule.

```sh
unluminous-cli board firewall
```

### board away

```
unluminous-cli board away <tailscale|internet|home-only>
```

Choose how the phone is used away from home, as the track in step 4 does.

- `choice` — tailscale, internet or home-only.

```sh
unluminous-cli board away tailscale
```

### board fix-tailscale

```
unluminous-cli board fix-tailscale
```

Run the `tailscale serve` command that passes the board's phone port through Tailscale. The same as `Fix Tailscale` and `pair tailscale-serve`.

```sh
unluminous-cli board fix-tailscale
```

### board address

```
unluminous-cli board address <address>
```

Set the board's internet address and check it, as typing it in step 4 and pressing `Check Again` does. The board is told its public name, then the address is asked from outside.

- `address` — A host name such as tasks.example.com.

```sh
unluminous-cli board address tasks.example.com
```

### board check

```
unluminous-cli board check
```

Check the internet address again: tell the board its public name and ask the address from outside. The same as `Check Again`.

```sh
unluminous-cli board check
```

### board restart

```
unluminous-cli board restart
```

Restart the board's launchd job on a Mac, or its scheduled task on Windows, as `Restart` in Settings > Tasks board does. A window that is not the installed Unluminous records the request and changes nothing.

```sh
unluminous-cli board restart
```

### board pair

```
unluminous-cli board pair
```

Open the Pair a Phone dialog from the last step of Phone and tablet, as `Pair a Phone...` does there.

```sh
unluminous-cli board pair
```

## report — telling the people who make Unluminous about a bug, or asking for a feature

The flag at the bottom right. `report send` opens a GitHub issue on Black-Rainbow-Labs/Unluminous, already written, and puts the attachments on the clipboard; the person submits it there.

### report open

```
unluminous-cli report open [--kind <bug|feature|question>] [--title <text>] [--description <text>]
```

Open the Report an Issue modal, photographing the window and filling in what is named.

- `--kind <bug|feature|question>` — A bug when left out.
- `--title <text>` — One line.
- `--description <text>` — What happened.

```sh
unluminous-cli report open --title "Ctrl+D does nothing in a terminal"
```

### report status

```
unluminous-cli report status
```

The draft as data, and the issue address once it is sent.

```sh
unluminous-cli report status --json
```

### report set

```
unluminous-cli report set [--kind <bug|feature|question>] [--title <text>] [--description <text>] [--logs <on|off>] [--system <on|off>]
```

Change the draft.

- `--kind <bug|feature|question>` — The kind.
- `--title <text>` — One line.
- `--description <text>` — What happened.
- `--logs <on|off>` — Include the crash log.
- `--system <on|off>` — Include the version and system.

```sh
unluminous-cli report set --kind feature --logs off
```

### report attach

```
unluminous-cli report attach <path>
```

Attach a file.

- `path` — The file to attach.

```sh
unluminous-cli report attach notes/repro.txt
```

### report detach

```
unluminous-cli report detach <name>
```

Take an attachment off by its name.

- `name` — Such as window.png.

```sh
unluminous-cli report detach window.png
```

### report screenshot

```
unluminous-cli report screenshot
```

Photograph the window without the modal and attach it.

```sh
unluminous-cli report screenshot
```

### report send

```
unluminous-cli report send [--no-browser]
```

Open the issue, already written, in the browser, with the attachments on the clipboard. Needs a title.

- `--no-browser` — Answer the address and open nothing.

```sh
unluminous-cli report send --json
unluminous-cli report send --no-browser --json
```

### report close

```
unluminous-cli report close [--discard]
```

Close the modal, keeping the draft.

- `--discard` — Throw the draft away.

```sh
unluminous-cli report close
unluminous-cli report close --discard
```

## setup — the Set Up Unluminous dialog

Read `setup status` first. `unluminous-cli setup` with no second word is a different command: it runs in your terminal.

### setup status

```
unluminous-cli setup status
```

Each setup step's state, and whether the dialog is open.

```sh
unluminous-cli setup status --json
```

### setup open

```
unluminous-cli setup open
```

Open the Set Up Unluminous dialog.

```sh
unluminous-cli setup open
```

### setup run

```
unluminous-cli setup run [steps]
```

Press Run Setup: take the steps named, or every one not done. Answers at once.

- `steps` (optional) — path, claude, codex, opencode, pi, speech-model, microphone, comma separated.

```sh
unluminous-cli setup run claude,codex
```

### setup decline

```
unluminous-cli setup decline <steps>
```

Say no to steps, so they are not offered again.

- `steps` — As for setup run.

```sh
unluminous-cli setup decline microphone
```

### setup project

```
unluminous-cli setup project [folder]
```

In a window started with no project, choose the folder it opens once setup has run. With no folder, says whether the window is waiting for one.

- `folder` (optional) — The folder to open, as an absolute path.

```sh
unluminous-cli setup project C:\jason\dev\notes
```

### setup close

```
unluminous-cli setup close [--dont-show-again]
```

Close the dialog; a run carries on.

- `--dont-show-again` — Stop it opening by itself.

```sh
unluminous-cli setup close
```

## highlight — the passages marked in the project's files

A highlight is a color behind a passage of text. It stays there until it is cleared, in this file and next time the project is opened, and it moves with the text as the file is edited. These work on a file whether it is open or not, so `highlight apply` can mark twenty passages across twenty files in one call.

### highlight list

```
unluminous-cli highlight list [path] [--all]
```

What is marked, in one file or across the whole project: where each passage is, what color it is in, and the text under it.

- `path` (optional) — The file to list. The tab that is showing when it is left out.

- `--all` — List every file in the project rather than one.

```sh
unluminous-cli highlight list --json
unluminous-cli highlight list --all --json
```

### highlight add

```
unluminous-cli highlight add [path] [--from-line <number>] [--from-column <number>] [--to-line <number>] [--to-column <number>] [--text <words>] [--color <name>]
```

Mark a passage in a color. Give it lines and columns, or --text to mark every occurrence of some words. The file need not be open.

- `path` (optional) — The file to mark. The tab that is showing when it is left out.

- `--from-line <number>` — The line the passage starts on, counting from 1.
- `--from-column <number>` — The column it starts at. 1 when it is left out.
- `--to-line <number>` — The line it ends on. The line it started on when it is left out.
- `--to-column <number>` — The column it ends at. The end of the line when it is left out.
- `--text <words>` — Mark every occurrence of these words in the file instead of a range.
- `--color <name>` — yellow, green, blue, pink, or a color of your own as #rrggbb or #rrggbbaa. Yellow when it is left out.

```sh
unluminous-cli highlight add --from-line 12 --to-line 18
unluminous-cli highlight add src/main.rs --from-line 40 --to-line 44 --color blue
unluminous-cli highlight add src/main.rs --text "unwrap()" --color pink
```

### highlight clear

```
unluminous-cli highlight clear [path] [--from-line <number>] [--to-line <number>] [--all]
```

Take marks away: a range of lines, a whole file, or every file in the project.

- `path` (optional) — The file to clear. The tab that is showing when it is left out.

- `--from-line <number>` — The first line to clear, counting from 1. The whole file when it is left out.
- `--to-line <number>` — The last line to clear. The line it started on when it is left out.
- `--all` — Clear every file in the project.

```sh
unluminous-cli highlight clear
unluminous-cli highlight clear src/main.rs --from-line 40 --to-line 44
unluminous-cli highlight clear --all
```

### highlight apply

```
unluminous-cli highlight apply [--from-file <path>] [--json-text <json>] [--replace]
```

Mark many passages across many files in one go, from a JSON array of {path, fromLine, toLine, fromColumn, toColumn, color} objects.

- `--from-file <path>` — Read the JSON array from this file.
- `--json-text <json>` — The JSON array itself, for a short list. Quote it.
- `--replace` — Clear every mark in the project first, so what is applied is all there is.

```sh
unluminous-cli highlight apply --from-file marks.json
unluminous-cli highlight apply --json-text '[{"path":"src/main.rs","fromLine":1,"toLine":3}]'
```

## fold — the blocks collapsed in the tab that is showing

A block that can be collapsed is a function, an `if`, a bracket that spans lines, a run of comments, an indented section, or a Markdown heading — worked out from the file itself, so nothing has to be written into it. Collapsing one hides its lines; the line numbers of everything still showing are unchanged, so `fold list` and `editor caret --line` speak the same language whatever is folded. `fold others` is the one to notice: it collapses everything that does not hold a marked passage, which is how to leave only the four places you care about on the screen.

### fold list

```
unluminous-cli fold list [--path <file>]
```

Every block in the tab that is showing that can be collapsed: which line it starts on, which line it ends on, how many lines it hides, what kind of block it is, and whether it is collapsed now.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.

```sh
unluminous-cli fold list --json
```

### fold toggle

```
unluminous-cli fold toggle [--path <file>] [--line <number>] [--regions]
```

Collapse a block that is showing, or expand one that is collapsed. The block at the caret when no line is given. The answer is how many blocks are collapsed; --regions adds the list.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--line <number>` — The line the block starts on, counting from 1. `fold list` says which lines those are.
- `--regions` — Also answer with the list of every block and whether it is collapsed.

```sh
unluminous-cli fold toggle
unluminous-cli fold toggle --line 42
unluminous-cli fold toggle --regions --json
```

### fold collapse

```
unluminous-cli fold collapse [--path <file>] [--line <number>] [--all] [--recursive] [--regions]
```

Collapse one block, every block in the file, or one block and every block inside it. The answer is how many blocks are collapsed; --regions adds the list.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--line <number>` — The line the block starts on, counting from 1.
- `--all` — Collapse every block in the file.
- `--recursive` — With --line, collapse that block and every block inside it rather than just that block.
- `--regions` — Also answer with the list of every block and whether it is collapsed.

```sh
unluminous-cli fold collapse --all
unluminous-cli fold collapse --line 42
unluminous-cli fold collapse --line 42 --recursive
unluminous-cli fold collapse --all --regions --json
```

### fold expand

```
unluminous-cli fold expand [--path <file>] [--line <number>] [--all] [--recursive] [--regions]
```

Expand one block, show all again, or expand one block and every block inside it. The answer is how many blocks are collapsed; --regions adds the list.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--line <number>` — The line the block starts on, counting from 1.
- `--all` — Expand every block in the file.
- `--recursive` — With --line, expand that block and every block inside it, opening the whole of it rather than one level.
- `--regions` — Also answer with the list of every block and whether it is collapsed.

```sh
unluminous-cli fold expand --all
unluminous-cli fold expand --line 42
unluminous-cli fold expand --line 42 --recursive
unluminous-cli fold expand --all --regions --json
```

### fold others

```
unluminous-cli fold others [--path <file>] [--selection] [--regions]
```

Collapse everything that does not hold a marked passage, so only the marked parts of the file are left showing. Falls back to the selection when nothing is marked. The answer is how many blocks are collapsed; --regions adds the list.

- `--path <file>` — The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.
- `--selection` — Keep what is selected rather than what is marked, even when there are marks.
- `--regions` — Also answer with the list of every block and whether it is collapsed.

```sh
unluminous-cli fold others
unluminous-cli fold others --selection
unluminous-cli fold others --regions --json
```

## panel — which edge of the window each panel is docked to

Unluminous has four panels — the explorer, the terminal, the run tile and the debug tile — and each of them can be docked to any edge of the window, which is what dragging its header does. A side holds an ordered row of panels laid out left to right, so `panel dock terminal left --position 1` puts the terminal beside the explorer rather than in place of it. The terminal, run and debug tiles all draw a character grid and two grids in one strip would be two half-sized grids, so showing one puts away the other tiles **on its own side** — move one somewhere else and they are both showing at once. `panel list` says where everything is, including the rectangle each occupies, which is what to read before working out where a click lands. By default the top and the bottom run the whole width of the window and the columns stop at them; `panel fill <side>` makes a side run the whole length of its edge instead.

### panel list

```
unluminous-cli panel list
```

Every panel Unluminous has — the explorer, the terminal, the run tile and the debug tile — which edge of the window each is docked to, where in that edge, how big it is, whether it is showing, and the rectangle it occupies on screen. A pane a plugin contributes is listed by `plugins list` and can be sized and docked by name here.

```sh
unluminous-cli panel list --json
```

### panel dock

```
unluminous-cli panel dock <panel> <left|right|top|bottom> [--position <number>] [--fill]
```

Move a panel to an edge of the window: the same change dragging its header makes. A side can hold more than one panel, side by side, so the terminal can sit beside the explorer down the left.

- `panel` — explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>.
- `side` — left, right, top or bottom.

- `--position <number>` — Where in that side, counting the panels already there from the left, starting at 0. The end of the side when it is not given.
- `--fill` — Make that side run the whole length of its edge, the way letting go on the band's Fill whole side target does. See `panel fill`.

```sh
unluminous-cli panel dock terminal right
unluminous-cli panel dock terminal left --position 0
unluminous-cli panel dock agent-chat/chat right --fill
```

### panel fill

```
unluminous-cli panel fill <left|right|top|bottom> [on|off]
```

Make a side of the window run the whole length of its edge, or stop it. Each corner of the window belongs to one of the two sides that meet there, and by default the top and the bottom own all four, so a strip along the bottom runs under a column on the right. A side that fills owns both of its corners: a column that fills is as tall as the window and the strips stop at its edge, and a strip that fills takes its corners back. This is the panel menu's Fill Whole row. Left out, `on` is meant; `panel list` says which sides fill.

- `side` — left, right, top or bottom.
- `state` (optional) — on or off. On when it is left out.

```sh
unluminous-cli panel fill right
unluminous-cli panel fill bottom
unluminous-cli panel fill right off
```

### panel size

```
unluminous-cli panel size <panel> [--width <points>] [--height <points>]
```

Set how wide or how tall a panel is, including a pane a plugin contributed. A panel at the left or the right is read by its width and one along the top or the bottom by its height, so both are kept and moving a panel does not lose the size it had on the other side. The same numbers are `settings set panes.<panel>.width` and `.height`.

- `panel` — explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>.

- `--width <points>` — How wide it is when it is a column at the left or the right.
- `--height <points>` — How tall it is when it is in a strip along the top or the bottom.

```sh
unluminous-cli panel size debug --width 640
unluminous-cli panel size terminal --height 320
unluminous-cli panel size agent-chat/chat --width 1150
```

### panel zoom

```
unluminous-cli panel zoom <panel> [factor]
```

Make everything in a panel bigger or smaller, which is what Ctrl/Cmd and the wheel over it does. The explorer and a pane a plugin contributed carry a multiplier of their own; the terminal, run and debug tiles are character grids and their zoom is the terminal's font size, so a zoom there walks `settings set terminal.font.size` and both say the same number.

- `panel` — explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>.
- `factor` (optional) — How much bigger than usual, between 0.5 and 3. Left out, it says what the panel is at now; `reset` puts it back to 1.

```sh
unluminous-cli panel zoom explorer 1.35
unluminous-cli panel zoom agent-chat/chat
unluminous-cli panel zoom explorer reset
```

### panel reset

```
unluminous-cli panel reset
```

Put every panel back where a new Unluminous has it: the explorer down the left, the three tiles along the bottom, each at its starting size.

```sh
unluminous-cli panel reset
```

## realm — the Realm: canvases of terminals, web pages, folder trees, file editors, notes, pictures, sounds, videos and whiteboard shapes, wired together and kept as .realm files in the project

If `UNLUMINOUS_REALM_NODE` is set in your environment you are running inside a node on this canvas, and `realm here` is the first thing to run: it says which node you are, which nodes you are wired to, and the command that drives each of them. `unluminous-cli` is on your PATH inside a node and already knows which window to drive, so `unluminous-cli realm here` is the whole command - no path and no `--instance`. (`$UNLUMINOUS_CLI` and `$UNLUMINOUS_INSTANCE` are set too, for a program that wants them.) You may act on the nodes you are wired to and no others, so every command you send carries `--from <your node>`. The Realm is a canvas you put nodes on: a terminal running a real shell, a web page, a folder tree, or a file editor with the editing area's own gutter, folding and find. A node is wired to another by connecting its output to that node's input, and a connection is what lets an agent running in a terminal node act on the node it is wired to - `realm browser`, `realm folder`, `realm editor` and `realm send` all take `--from` and are refused when there is no wire. The window's own agent passes no `--from` and may drive every node. Read `realm view --json` first: everything here names a node by the id it prints. Places and sizes are in canvas points, which are screen points at a zoom of 1.

### realm show

```
unluminous-cli realm show
```

Show the Realm, the canvas of nodes, and give it the keyboard.

```sh
unluminous-cli realm show
```

### realm hide

```
unluminous-cli realm hide
```

Put the canvas away. Everything running on it keeps running.

```sh
unluminous-cli realm hide
```

### realm here

```
unluminous-cli realm here [--node <node>]
```

Which node this command is running inside, what that node is wired to, and the command that drives each of them. Run this **first** when `UNLUMINOUS_REALM_NODE` is set in your environment: it is the one command that answers where you are, because the answer depends on which process is asking. Outside a node it says so and says what that means — every node is reachable and no `--from` is needed, which is the window's own agent.

- `--node <node>` — Answer about this node rather than the one this process is in. Filled in from UNLUMINOUS_REALM_NODE when it is not given, which is the ordinary case and needs nothing.

```sh
unluminous-cli realm here
unluminous-cli realm here --json
```

### realm view

```
unluminous-cli realm view
```

The realm that is open, as data: its file, whether it can be changed, every node with its kind, its title, where it is and how big it is, and every connection. This is what to read before acting on a node, because everything else here names one by the id this prints.

```sh
unluminous-cli realm view --json
```

### realm nodes

```
unluminous-cli realm nodes
```

The nodes on the realm that is open, one a line: id, kind, title, place, size, and what each is connected to.

```sh
unluminous-cli realm nodes
```

### realm manage

```
unluminous-cli realm manage
```

Open the modal listing every realm file in this project, with a search box. `realm list` is the same list as data.

```sh
unluminous-cli realm manage
```

### realm list

```
unluminous-cli realm list
```

Every .realm file in this project, which one is open and how many nodes each holds.

```sh
unluminous-cli realm list --json
```

### realm open

```
unluminous-cli realm open <realm>
```

Show a realm file in the panel, in a tab of its own. One realm is open at a time.

- `realm` — The realm's name, or its path in the project.

```sh
unluminous-cli realm open architecture
unluminous-cli realm open .realm-files/architecture.realm
```

### realm close

```
unluminous-cli realm close [realm]
```

Close a realm's tab on the bar. The file stays; `realm open` reopens it.

- `realm` (optional) — The realm's name, or its path in the project. The open one when it is not given.

```sh
unluminous-cli realm close Scratch
```

### realm files

```
unluminous-cli realm files [--show] [--hide]
```

Realm files newest first, and which are tabs. `--show` opens the bar's folder list.

- `--show` — Open the list.
- `--hide` — Close it.

```sh
unluminous-cli realm files --json
```

### realm new

```
unluminous-cli realm new [name]
```

Make an empty realm in .realm-files/ and open it. Refused when a realm by that name is already there, because nothing is ever written over.

- `name` (optional) — What to call it. `Realm` when it is not given.

```sh
unluminous-cli realm new Architecture
```

### realm rename

```
unluminous-cli realm rename <realm> <name>
```

Rename a realm's file. What this machine remembers about it goes with it.

- `realm` — The realm's name, or its path in the project.
- `name` — What to call it.

```sh
unluminous-cli realm rename main Architecture
```

### realm duplicate

```
unluminous-cli realm duplicate [realm]
```

Copy a realm to `<name> copy.realm` beside it, every node and connection under new ids, and open the copy. The nodes are copies: a terminal on the copy is a second terminal rather than a second drawing of one.

- `realm` (optional) — The realm's name, or its path in the project. The open one when it is not given.

```sh
unluminous-cli realm duplicate main
```

### realm delete

```
unluminous-cli realm delete [realm]
```

Delete a realm's file the way the explorer deletes one, to the Recycle Bin on Windows, with what this machine remembered about it. When it was the open one, another realm opens.

- `realm` (optional) — The realm's name, or its path in the project. The open one when it is not given.

```sh
unluminous-cli realm delete Scratch
```

### realm import

```
unluminous-cli realm import
```

Turn .unluminous/space.conf, where the canvas was kept before realm files, into one .realm file a view under .realm-files/. Nothing is deleted and nothing is written over: a realm file that is already there is left alone and named in the answer. A project is imported once by itself the first time it opens; this is the same conversion by hand.

```sh
unluminous-cli realm import
```

### realm info

```
unluminous-cli realm info
```

What the open realm's file says about which Unluminous may read and write it: its format, the reader and writer it needs, the features it needs, whether it can be changed here and why not, how many nodes it holds, and the kinds of node on it this Unluminous does not know. This is how to find out why a realm is read only.

```sh
unluminous-cli realm info --json
```

### realm add

```
unluminous-cli realm add <terminal|browser|folder|editor|chat|tasks|image|audio|video|note|shape> [file] [--x <points>] [--y <points>] [--width <points>] [--height <points>] [--title <text>] [--command <text>] [--url <address>] [--root <path>] [--path <path>] [--text <words>] [--tab <number>] [--realm <name>]
```

Put a node on the realm that is open and answer with its id. A terminal node starts the machine's own shell in the project folder, or the program named by `--command`, with `unluminous-cli` on its PATH and pointed at this window, UNLUMINOUS_REALM_NODE set to its id so an agent started in it knows which node it is, UNLUMINOUS_REALM_HINT saying what to run first, and UNLUMINOUS_CLI and UNLUMINOUS_INSTANCE for a program that wants the path and the window outright. An image, audio or video node shows a file in this project, named as the second argument; a note node makes a Markdown file of that name in .realm-files/<realm>/, or shows an existing .md file when it is given one. A shape node is the shape named as the second argument, with `--text` for its words.

- `kind` — terminal, browser, folder, editor, chat, tasks, image, audio, video, note or shape.
- `file` (optional) — An image, audio or video node: the file in this project it shows. A note node: a name for a new note, or the path of an existing .md file. A shape node: which shape.

- `--x <points>` — Where to put it, in canvas points. The middle of what is showing when it is not given.
- `--y <points>` — The same, down the canvas.
- `--width <points>` — How wide, in canvas points.
- `--height <points>` — How tall.
- `--title <text>` — What the header says. Empty means call it after what it holds.
- `--command <text>` — A terminal node: the program to run instead of the shell.
- `--url <address>` — A browser node: the page to open.
- `--root <path>` — A folder node: which folder to show. The project when it is not given.
- `--path <path>` — An editor node: which file to open.
- `--text <words>` — A shape node: its words.
- `--tab <number>` — A chat node: move this Agent-Chat pane tab onto it, numbered from 0 as `plugins run agent-chat tabs` lists them. Its conversation, and a turn that is running, go with it, and the tab closes in the pane.
- `--realm <name>` — Put the node on this realm, opening it first when another is showing. A realm's name, as the realm bar shows it, or its path.

```sh
unluminous-cli realm add terminal --command claude
unluminous-cli realm add chat --tab 1 --realm Planning
unluminous-cli realm add shape diamond --text Decide
unluminous-cli realm add browser --url https://example.com/
unluminous-cli realm add editor --path src/main.rs --x 900 --y 40
unluminous-cli realm add image design/cover.png
unluminous-cli realm add note Plan
```

### realm move

```
unluminous-cli realm move <node> [--x <points>] [--y <points>]
```

Move a node to a place on the canvas, in canvas points.

- `node` — The node's id, from `realm list`.

- `--x <points>` — Where its left hand edge goes.
- `--y <points>` — Where its top edge goes.

```sh
unluminous-cli realm move 7 --x 320 --y 180
```

### realm size

```
unluminous-cli realm size <node> [--width <points>] [--height <points>]
```

Resize a node. It is never made smaller than its kind allows, and the reply says what size it really came out.

- `node` — The node's id.

- `--width <points>` — How wide.
- `--height <points>` — How tall.

```sh
unluminous-cli realm size 7 --width 900 --height 520
```

### realm title

```
unluminous-cli realm title <node> <title>
```

Call a node something else. An empty name puts it back to being called after what it holds.

- `node` — The node's id.
- `title` — What the header says. Everything after it on the line belongs to it.

```sh
unluminous-cli realm title 7 the agent
```

### realm remove

```
unluminous-cli realm remove <node>
```

Take a node off the canvas, stopping whatever was running in it. A file editor node's tab is closed, which writes it first if it was edited.

- `node` — The node's id.

```sh
unluminous-cli realm remove 7
```

### realm focus

```
unluminous-cli realm focus <node>
```

Choose a node and give it the keyboard. It stays where it is in the stacking order, as it does when it is clicked; `realm arrange` moves it.

- `node` — The node's id.

```sh
unluminous-cli realm focus 7
```

### realm arrange

```
unluminous-cli realm arrange <node> <front|forward|backward|back>
```

Move a node in the stacking order, which is what the node menu's Arrange rows do: `front` puts it over every other node, `forward` and `backward` move it one place, `back` puts it behind every other node. The order is written to the realm file.

- `node` — The node's id.
- `how` — front, forward, backward or back.

```sh
unluminous-cli realm arrange 7 back
unluminous-cli realm arrange 3 forward
```

### realm connect

```
unluminous-cli realm connect <from> <to> [--pipe <lines>] [--from-point <point>] [--to-point <point>]
```

Wire one node's output to another's input. A connection is what lets an agent in a terminal node act on the node it is wired to; with `--pipe lines` it also types each line the first node's program writes into the second node's terminal. A shape is joined at the point `--from-point` or `--to-point` names, or the one nearest the other node.

- `from` — The node the wire leaves.
- `to` — The node it arrives at.

- `--pipe <lines>` — Carry text as well as permission. Only into a terminal node, because only a terminal has an input to type into.
- `--from-point <point>` — top, right, bottom or left; point-1 to point-5 on a star.
- `--to-point <point>` — The same, where it arrives.

```sh
unluminous-cli realm connect 7 9
unluminous-cli realm connect 7 9 --pipe lines
```

### realm disconnect

```
unluminous-cli realm disconnect <connection>
```

Take a connection away, by its id from `realm connections`.

- `connection` — The connection's id.

```sh
unluminous-cli realm disconnect 12
```

### realm connections

```
unluminous-cli realm connections [--from <node>]
```

Every connection on the view that is showing: its id, which node it leaves, which it arrives at, and whether it carries lines. `--from` narrows it to one node's own, which is what an agent in a terminal node asks to find out what it may act on.

- `--from <node>` — Only the connections leaving this node.

```sh
unluminous-cli realm connections --from 7
```

### realm camera

```
unluminous-cli realm camera [--x <points>] [--y <points>] [--zoom <factor>] [--fit]
```

Pan and zoom the canvas. With `--fit` it moves so that every node is on the screen at once, which is how to find something that has been dragged out of sight.

- `--x <points>` — The canvas point drawn at the top left corner.
- `--y <points>` — The same, down the canvas.
- `--zoom <factor>` — How many screen points one canvas point is, from 0.25 to 2.5.
- `--fit` — Put every node on the screen at once.

```sh
unluminous-cli realm camera --fit
unluminous-cli realm camera --zoom 0.5
```

### realm send

```
unluminous-cli realm send <node> <text> [--from <node>]
```

Type a line into a terminal node and press Enter. `--from` says which node is asking, and a node may only send to a node it is wired to; with no `--from` it is the window's own and may reach any of them.

- `node` — The terminal node to type into.
- `text` — The line to type. Everything after it on the line belongs to it.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm send 9 cargo test
unluminous-cli realm send 9 cargo test --from 7
```

### realm read

```
unluminous-cli realm read <node> [--tail <lines>]
```

Read what a terminal node is showing: the scrollback as well as the screen, so the commands that have scrolled above the fold are in it. This is what `terminal read` is for the terminal panel, and it is the way to check what a node printed, what it came back showing after a project was reopened, and what an agent running in a node has said.

- `node` — The terminal node's id.

- `--tail <lines>` — Answer with only the last N lines.

```sh
unluminous-cli realm read 7
unluminous-cli realm read 7 --tail 40
```

### realm chat

```
unluminous-cli realm chat <node> <new|send|stop|state|messages|last|attach|providers|use|history|open|remove|tools|view> [words] [--from <node>]
```

Drive an Agent Chat node's own conversation: `new`, `send`, `stop`, `state`, `messages`, `last`, `attach`, `providers`, `use`, `history`, `open`, `remove`, `tools`, `view` and the component verbs, which are the same verbs `plugins run agent-chat` has and reach the same code. The difference is whose conversation: each chat node holds one of its own, where `plugins run agent-chat` drives the pane's. Like the pane's, `send` does not wait - `state` says when the answer has arrived.

- `node` — The chat node's id, from `realm list`.
- `verb` — What to do: new, send, stop, state, messages, last, attach, providers, use, history, open, remove, tools or view.
- `words` (optional) — What the verb takes: the message for `send`, the conversation id for `open`, `on` or `off` for `tools`. It is the rest of the line, so a message needs no quoting. Everything after it on the line belongs to it.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm chat 7 state
unluminous-cli realm chat 7 send Summarize what this project does
unluminous-cli realm chat 7 last --json
```

### realm restart

```
unluminous-cli realm restart <node> [--resume] [--running]
```

Start a terminal node's program again in the same folder. With `--resume` it starts the agent on the conversation it named, which Claude takes and Codex does not. With `--running` it types the program the node was last seen running into the shell it already has, which is what a node comes back as when somebody typed an agent into a plain terminal rather than giving the node a command.

- `node` — The terminal node's id.

- `--resume` — Start the agent on the session it named, rather than a fresh one.
- `--running` — Type what the node was last seen running into its shell, continuing an agent's most recent conversation in that folder. What is recorded is a program name rather than a command line, so its arguments are not restored.

```sh
unluminous-cli realm restart 7 --resume
unluminous-cli realm restart 7 --running
```

### realm font

```
unluminous-cli realm font <node> [--size <points>] [--bigger] [--smaller] [--reset]
```

How big a terminal node's letters are. The ticket this canvas comes from asks for a size a node keeps for itself, so a node that has been given one follows it and one that has not follows `terminal.font.size`. With no flag at all it answers the size the node is drawn at.

- `node` — The terminal node's id.

- `--size <points>` — Any size from 6 to 96, which is what `terminal.font.size` itself takes.
- `--bigger` — One step up the list the Settings window offers.
- `--smaller` — One step down it.
- `--reset` — Follow the terminal's own setting again.

```sh
unluminous-cli realm font 7 --size 16
unluminous-cli realm font 7 --smaller
```

### realm zoom

```
unluminous-cli realm zoom <node> [--factor <number>] [--bigger] [--smaller] [--reset] [--from <node>]
```

How big one node draws what it holds. Each kind walks the number that really decides its size: a terminal and a file editor a point size, a folder view, an agent chat and the tasks board a multiplier over everything they draw, and a web browser the page's own zoom. With no flag at all it answers the factor the node is drawn at. This is what the modifier wheel over a node does, and it changes nothing about the canvas's own zoom, which is `realm camera`.

- `node` — The node's id.

- `--factor <number>` — How big, as a multiplier for a folder, a chat, the board or a browser, or a point size for a terminal or an editor.
- `--bigger` — One step up.
- `--smaller` — One step down.
- `--reset` — Back to the size the window's own setting gives.
- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm zoom 7 --bigger
unluminous-cli realm zoom 9 --factor 1.5
```

### realm address

```
unluminous-cli realm address <node> <url> [--from <node>]
```

Type an address into a browser node's own address bar and enter it, which is what pressing Enter in that field does. `realm browser <node> go` is the same navigation asked for directly; this exists so the control a person uses has a way in of its own.

- `node` — The browser node's id.
- `url` — The address, or a path to a local page in this project.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm address 9 https://example.com/
```

### realm browser

```
unluminous-cli realm browser <node> <go|back|forward|reload|url|shot|pick|pin|unpin|pinned> [--url <address>] [--selector <css>] [--from <node>] [--path <file>]
```

Drive a browser node: `go` to an address, `back`, `forward`, `reload`, `url` to read where it is, and `shot` to write a picture of the node to a file. `pin --selector <css>` makes the node show only that element of the page, scaled to fill the node without being stretched; `unpin` shows the whole page again; `pinned` says what is pinned; `pick` opens the element picker in the page for a person to click an element, which is what `Select Element` on the page's right click menu does. A pin belongs to the address it was made on and is kept in the realm file. Every node's page renders in a view of its own, so the node acted on is driven where it is. **`shot` photographs the node as Unluminous drew it and not the page inside it**: a rendered page is a native child window the operating system composites on top, and no picture taken from inside Unluminous contains one. Use it to see the node, its address bar and where it is on the canvas; use `url` to read the address, and the agent's own tools to read what a page says.

- `node` — The browser node's id.
- `command` — go, back, forward, reload, url, shot, pick, pin, unpin or pinned.

- `--url <address>` — Where to go, for `go`.
- `--selector <css>` — Which element to show, for `pin`.
- `--from <node>` — Which node is asking. It must be wired to the one it names.
- `--path <file>` — Where to write the picture, for `shot`.

```sh
unluminous-cli realm browser 9 go --url https://example.com/ --from 7
unluminous-cli realm browser 9 url
unluminous-cli realm browser 9 pin --selector "main table.prices"
unluminous-cli realm browser 9 unpin
```

### realm folder

```
unluminous-cli realm folder <node> <expand|collapse|select|open|root|rows> [--path <path>] [--from <node>]
```

Drive a folder node: `expand` and `collapse` a folder in it, `select` a row, `open` a file, `root` to point it at another folder, and `rows` to read what it is showing. `open` puts the file in a File Editor node wired to this one, made if there is none, as a click does. `root` is what the node's own `Choose Folder...` menu row calls, so several folder nodes can show several different folders.

- `node` — The folder node's id.
- `command` — expand, collapse, select, open, root or rows.

- `--path <path>` — Which row, or which folder for `root`.
- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm folder 11 expand --path crates/unluminous-app --from 7
unluminous-cli realm folder 11 rows
```

### realm editor

```
unluminous-cli realm editor <node> <path> [--from <node>]
```

Put a file in a file editor node. A file already open somewhere else is moved into the node rather than opened twice, because two tabs on one file would be two documents over one path.

- `node` — The editor node's id.
- `path` — The file, relative to the project or absolute.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm editor 13 src/main.rs --from 7
```

### realm note

```
unluminous-cli realm note <view> <node> <raw|side|preview> [--from <node>]
```

Show a note node, or the Markdown or Mermaid file a File Editor node is showing, as its source (raw), as the source beside its preview (side), or as the preview alone (preview). The same three buttons are at the right of the node's header. A note's view is written in the realm file, because it is how the note is meant to be read; a File Editor node's is kept on its tab, as a tab in a pane keeps it.

- `command` — view.
- `node` — The note node's id, or a File Editor node's.
- `view` — raw, side or preview.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm note view 13 preview
```

### realm shape

```
unluminous-cli realm shape <node> [view|text|colour|align|valign|size|kind|edit|done|pick|points] [value]
```

Change a whiteboard shape, as its menu and a double click do: `text` (\n is a new line), `color` (#RRGGBBAA, or `theme`), `align`, `valign`, `size` (points, larger or smaller), `kind`, `edit` and `done` typing, `pick` the color picker (then a color, `apply` or `cancel`), and `points`.

- `node` — The shape node's id.
- `command` (optional) — What to change.
- `value` (optional) — What the command takes. Everything after it on the line belongs to it.

```sh
unluminous-cli realm shape 12 text Agent builds it
unluminous-cli realm shape 12 color #FFC062D2
```

### realm play

```
unluminous-cli realm play <node> [--from <node>]
```

Play an audio or video node, and answer where it is and how long it is. Sounds play at once; one video plays at a time, in the window's web view.

- `node` — The audio or video node's id.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm play 13
```

### realm pause

```
unluminous-cli realm pause <node> [--from <node>]
```

Pause an audio or video node. Where it stopped is remembered on this machine.

- `node` — The audio or video node's id.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm pause 13
```

### realm seek

```
unluminous-cli realm seek <node> <seconds> [--from <node>]
```

Move an audio or video node to a time, in seconds from the start.

- `node` — The audio or video node's id.
- `seconds` — How far in, in seconds.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm seek 13 42.5
```

### realm volume

```
unluminous-cli realm volume <node> <level> [--from <node>]
```

Set how loud an audio or video node plays, from 0 to 1. Written in the realm file.

- `node` — The audio or video node's id.
- `level` — From 0 to 1.

- `--from <node>` — Which node is asking. It must be wired to the one it names.

```sh
unluminous-cli realm volume 13 0.5
```

## input — clicking, typing and dragging in the window, without it being in front

For the things there is no other command for: a drag, a right click on a row, a press in a text box. Positions are the **window's own points** with 0,0 at its top left, which is what `window screenshot` writes out, so a position measured off a picture is the position to send. Nothing here brings the window to the front or moves the person's own pointer, and each command waits for the frames it asked for, so a screenshot taken straight afterwards shows what happened. Prefer a command that names the thing to a click that finds it.

### input move

```
unluminous-cli input move <x> <y>
```

Move the pointer to a place in the window and leave it there, which is what makes something hover. Positions are the window's own points with 0,0 at its top left corner - the same points `window screenshot` writes out, so a position measured off a picture is the position to use. Nothing about this needs the window to be in front: the person's own pointer does not move and the window is never activated.

- `x` — Across the window, in points.
- `y` — Down the window, in points.

```sh
unluminous-cli input move 300 220
```

### input click

```
unluminous-cli input click <x> <y> [--right] [--middle] [--twice] [--ctrl] [--shift] [--alt] [--cmd]
```

Click at a place in the window: the pointer moves there, the button goes down and comes up again, over three frames, which is what makes it a click rather than a flicker. The window does not have to be in front and is not brought to the front. Positions are the window's own points, which is what `window screenshot` writes out.

- `x` — Across the window, in points.
- `y` — Down the window, in points.

- `--right` — The secondary button, which opens a context menu.
- `--middle` — The middle button, which closes a tab.
- `--twice` — Two clicks, which is a double click.
- `--ctrl` — Hold control.
- `--shift` — Hold shift.
- `--alt` — Hold alt.
- `--cmd` — Hold command on macOS, control on Windows - the key a menu shortcut names.

```sh
unluminous-cli input click 300 220
unluminous-cli input click 120 96 --twice
unluminous-cli input click 300 220 --right
```

### input drag

```
unluminous-cli input drag <x> <y> [--to-x <points>] [--to-y <points>] [--steps <count>]
```

Drag from one place in the window to another: the pointer arrives, the button goes down, it is moved in steps, and it is let go. The steps are frames of their own because that is what a drag is - every drag in Unluminous is settled from the difference between two frames.

- `x` — Where the drag starts, across the window.
- `y` — Where the drag starts, down the window.

- `--to-x <points>` — Where it ends, across the window.
- `--to-y <points>` — Where it ends, down the window.
- `--steps <count>` — How many positions it is moved through. 20 when it is not given.

```sh
unluminous-cli input drag 660 110 --to-x 1250 --to-y 700
```

### input key

```
unluminous-cli input key <key> [--ctrl] [--shift] [--alt] [--cmd] [--times <count>]
```

Press a key and let it go, in whatever has the keyboard. The name is the one egui uses: a letter, a digit, `Enter`, `Escape`, `Tab`, `Backspace`, `Delete`, `Space`, `ArrowUp`, `F2` and the rest. A key produces no text - `input text` is what types.

- `key` — The key's name.

- `--ctrl` — Hold control.
- `--shift` — Hold shift.
- `--alt` — Hold alt.
- `--cmd` — Hold command on macOS, control on Windows - the key a menu shortcut names.
- `--times <count>` — Press it more than once, up to 200.

```sh
unluminous-cli input key Escape
unluminous-cli input key ArrowDown --times 3
unluminous-cli input key s --cmd
```

### input text

```
unluminous-cli input text <text>
```

Type into whatever has the keyboard, one character a frame. Each character is sent as the key press and the text a real keyboard produces, because the editing area reads one and a text box reads both.

- `text` — What to type. It is the rest of the line, so it needs no quoting. Everything after it on the line belongs to it.

```sh
unluminous-cli input text hello there
```

### input wheel

```
unluminous-cli input wheel <notches> [--across <notches>] [--ctrl] [--cmd]
```

Turn the mouse wheel where the pointer is, in notches. A negative number scrolls down the page, which is what turning the wheel towards you does. `input move` is what puts the pointer over the thing to scroll.

- `notches` — How many notches, negative for down the page.

- `--across <notches>` — Sideways, for a list that scrolls that way.
- `--ctrl` — Hold control, which is what zooms.
- `--cmd` — Hold command, which is what zooms on macOS.

```sh
unluminous-cli input wheel -3
unluminous-cli input wheel 2 --ctrl
```

## terminal — the shells along the bottom

`terminal send` types into the shell and presses Enter; `terminal read --wait-for` is how to wait for what it did. Both take `--tab` to name a tab other than the one showing, and naming a tab does not show it, so a build in one tab and a dev server in another can each be spoken to without the other being disturbed. A tab can be split into panes the way Termoil splits one: `terminal split` starts another shell beside the one there, `terminal panes` numbers them, and `--pane` on `send` and `read` speaks to one. `terminal theme` chooses which of Termoil's 894 themes every terminal is drawn in, and `terminal keys` lists Termoil's keys, which work in every terminal grid while it has the keyboard.

### terminal show

```
unluminous-cli terminal show
```

Show the terminal along the bottom, opening a shell in the project folder if there is not one already.

```sh
unluminous-cli terminal show
```

### terminal hide

```
unluminous-cli terminal hide
```

Put the terminal away. The shells keep running.

```sh
unluminous-cli terminal hide
```

### terminal toggle

```
unluminous-cli terminal toggle
```

Show the terminal if it is hidden, and hide it if it is showing.

```sh
unluminous-cli terminal toggle
```

### terminal new

```
unluminous-cli terminal new
```

Start another shell in a tab of its own, and show it.

```sh
unluminous-cli terminal new
```

### terminal list

```
unluminous-cli terminal list
```

The terminal tabs: the name of each, which one is showing, and the folder each one's shell is in, which is where it would reopen.

```sh
unluminous-cli terminal list --json
```

### terminal select

```
unluminous-cli terminal select [index] [--tab <index>]
```

Show one of the terminal tabs. The only verb that changes which tab is showing.

- `index` (optional) — Its number, counting from 0. The --tab flag when it is given.

- `--tab <index>` — Which tab to show, counting from 0.

```sh
unluminous-cli terminal select 1
unluminous-cli terminal select --tab 1
```

### terminal close

```
unluminous-cli terminal close [index] [--tab <index>]
```

Close a terminal tab. Closing the last one puts the terminal away.

- `index` (optional) — Its number. The --tab flag when it is given, the tab that is showing when both are left out.

- `--tab <index>` — Which tab to close, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal close
unluminous-cli terminal close --tab 1
```

### terminal rename

```
unluminous-cli terminal rename <name> [--tab <index>]
```

Call a terminal tab something else. The name stays put when the program in the tab sets a title of its own; an empty name puts the tab back to being named after its program.

- `name` — What to call it. Everything after the verb is taken as the name, so it needs no quotes. Everything after it on the line belongs to it.

- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal rename build
unluminous-cli terminal rename --tab 1 the long running one
```

### terminal move

```
unluminous-cli terminal move <position> [--tab <index>]
```

Move a terminal tab along the strip, which is what dragging one does.

- `position` — Where it goes, counting the tabs as they are on the screen now from 0.

- `--tab <index>` — Which tab to move, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal move 0
unluminous-cli terminal move --tab 2 0
```

### terminal send

```
unluminous-cli terminal send [text] [--tab <index>] [--pane <number>] [--no-enter] [--key <name>]
```

Send a command to the shell in a terminal tab, the one that is showing when --tab is left out. Naming a tab does not show it. Enter is pressed for you unless you say not to.

- `text` (optional) — The command. Everything after the verb is taken as the command, so it needs no quotes. Everything after it on the line belongs to it.

- `--tab <index>` — Which tab to send to, counting from 0. The one that is showing when it is left out.
- `--pane <number>` — Which pane of the tab. Pane 0 when it is left out.
- `--no-enter` — Type the text and leave it on the prompt without running it.
- `--key <name>` — Send a key instead of text: enter, tab, escape, up, down, left, right, backspace, ctrl-c, ctrl-d, ctrl-l.

```sh
unluminous-cli terminal send git status
unluminous-cli terminal send --tab 1 cargo check
unluminous-cli terminal send --key ctrl-c
unluminous-cli terminal send --no-enter cd ..
```

### terminal read

```
unluminous-cli terminal read [--tab <index>] [--pane <number>] [--lines <number>] [--wait-for <text>] [--timeout <milliseconds>]
```

Read what a terminal tab has on its screen, the one that is showing when --tab is left out, with the words and the address of every OSC 8 link on it, which the text alone hides. Reading a tab does not show it.

- `--tab <index>` — Which tab to read, counting from 0. The one that is showing when it is left out.
- `--pane <number>` — Which pane of the tab. Pane 0 when it is left out.
- `--lines <number>` — Only the last so many lines.
- `--wait-for <text>` — Wait until this text is on the named tab's screen before answering, which is how to wait for a command to finish.
- `--timeout <milliseconds>` — How long to wait for --wait-for. 10000 by default.

```sh
unluminous-cli terminal read --lines 20
unluminous-cli terminal read --tab 1
unluminous-cli terminal read --tab 1 --wait-for "$" --timeout 15000
```

### terminal height

```
unluminous-cli terminal height [points]
```

Read how tall the terminal tile is, or set it. The same measurement dragging its top edge changes.

- `points` (optional) — How tall to make it. Read it when this is left out.

```sh
unluminous-cli terminal height 400
```

### terminal split

```
unluminous-cli terminal split [--direction <side>] [--tab <index>] [--pane <number>]
```

Split a terminal tab into another pane running a new shell. The new pane gets the keyboard.

- `--direction <side>` — Which side the new pane goes on: right (the default), down, left or up.
- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.
- `--pane <number>` — Which pane to split. The one with the keyboard when it is left out.

```sh
unluminous-cli terminal split
unluminous-cli terminal split --direction down --tab 1
```

### terminal panes

```
unluminous-cli terminal panes [--tab <index>]
```

The panes a terminal tab is split into, and which has the keyboard. Pane 0 is the tab's own.

- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal panes --json
```

### terminal close-pane

```
unluminous-cli terminal close-pane [number] [--pane <number>] [--tab <index>]
```

Close a pane of a terminal tab, the one with the keyboard when none is named. On pane 0 it closes the tab.

- `number` (optional) — The pane, from `terminal panes`. The --pane flag when it is given.

- `--pane <number>` — Which pane to close.
- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal close-pane 1
```

### terminal focus-pane

```
unluminous-cli terminal focus-pane <target> [--tab <index>]
```

Give the keyboard to a pane of a terminal tab, by number or by side.

- `target` — A pane number, or left, right, up, down, next or previous.

- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal focus-pane 0
unluminous-cli terminal focus-pane right
```

### terminal zoom-pane

```
unluminous-cli terminal zoom-pane [--tab <index>]
```

Show the pane with the keyboard alone, or put the split back.

- `--tab <index>` — Which tab, counting from 0. The one that is showing when it is left out.

```sh
unluminous-cli terminal zoom-pane
```

### terminal theme

```
unluminous-cli terminal theme [name]
```

Read or choose the Termoil theme every terminal is drawn in. window follows the window's theme.

- `name` (optional) — The theme, from `terminal themes`, or window. Read the current one when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli terminal theme
unluminous-cli terminal theme Dracula
unluminous-cli terminal theme window
```

### terminal themes

```
unluminous-cli terminal themes [filter]
```

The 894 Termoil themes, the ones Unluminous ships first.

- `filter` (optional) — Only the themes whose name holds this, ignoring case. Everything after it on the line belongs to it.

```sh
unluminous-cli terminal themes
unluminous-cli terminal themes solarized
```

### terminal shader

```
unluminous-cli terminal shader [name]
```

Read or choose the Termoil shader drawn over every terminal. none turns it off.

- `name` (optional) — The shader, from `terminal shaders`, or none. Read the current one when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli terminal shader neon
unluminous-cli terminal shader none
```

### terminal shaders

```
unluminous-cli terminal shaders
```

The 22 Termoil shaders, with what each looks like.

```sh
unluminous-cli terminal shaders --json
```

### terminal cursor-effect

```
unluminous-cli terminal cursor-effect [name]
```

Read or choose the Termoil cursor effect drawn around every terminal's cursor, with or without a shader. none turns it off.

- `name` (optional) — The cursor effect, from `terminal cursor-effects`, or none. Read the current one when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli terminal cursor-effect sonar
unluminous-cli terminal cursor-effect none
```

### terminal cursor-effects

```
unluminous-cli terminal cursor-effects
```

The 20 Termoil cursor effects, with what each looks like.

```sh
unluminous-cli terminal cursor-effects --json
```

### terminal keys

```
unluminous-cli terminal keys
```

Termoil's keys in every terminal grid, each with the name `action run` takes.

```sh
unluminous-cli terminal keys --json
```

## run — the named commands the project is started with

A run configuration is a named command line, a folder and some environment variables, kept in the project. Starting one runs the program in a pseudoterminal, so `run output` is what it would have printed to a terminal — which is how to start a dev server, read the port out of its log, use it, and stop it, with nobody watching.

### run list

```
unluminous-cli run list
```

The project's run configurations: the name, the command, the folder and the environment of each, whether it is permanent, temporary or a suggestion, and what its run is doing.

```sh
unluminous-cli run list --json
```

### run add

```
unluminous-cli run add <name> <command> [--directory <path>] [--env <pairs>]
```

Keep a new run configuration in the project. The command is one line: the first word is the program and the rest are its arguments, and no shell runs it, so nothing is expanded and && is an argument. It says so when the program cannot be found on this window's PATH, and keeps the configuration anyway.

- `name` — What to call it, which is what the widget and the Run menu show.
- `command` — The command line. Everything after the name is taken as the command, so it needs no quotes. Everything after it on the line belongs to it.

- `--directory <path>` — The folder it runs in, relative to the project. The project itself when it is left out.
- `--env <pairs>` — NAME=value pairs separated by semicolons.

```sh
unluminous-cli run add "Dev server" node server.js --port 3000
unluminous-cli run add build cargo build --release --directory crates/unluminous-app
unluminous-cli run add serve npm run dev --env "PORT=3000; DEBUG=app:*"
```

### run set

```
unluminous-cli run set <name> [--command <text>] [--directory <path>] [--env <pairs>] [--set-env <NAME=value>] [--unset-env <NAME>]
```

Change a run configuration's command, folder or environment variables.

- `name` — The configuration, as `run list` gives it.

- `--command <text>` — The new command line.
- `--directory <path>` — The folder it runs in. Empty means the project itself.
- `--env <pairs>` — NAME=value pairs split by semicolons, replacing all of them.
- `--set-env <NAME=value>` — Add or change one variable.
- `--unset-env <NAME>` — Remove one variable.

```sh
unluminous-cli run set "Dev server" --set-env PORT=4000
```

### run remove

```
unluminous-cli run remove <name>
```

Take a run configuration away. One whose program is still running is stopped first.

- `name` — The configuration, as `run list` gives it.

```sh
unluminous-cli run remove "Dev server"
```

### run start

```
unluminous-cli run start [name]
```

Run a configuration, showing the run tile. Starting one that is already running stops it and starts it again rather than making a second copy. A detector's suggestion started this way is kept as a temporary configuration. A program that could not be started is a failure carrying the reason, not a reply that says nothing ran.

- `name` (optional) — The configuration. The chosen one when it is left out.

```sh
unluminous-cli run start
unluminous-cli run start "Dev server"
```

### run stop

```
unluminous-cli run stop [name]
```

Stop a run: the interrupt a program can catch, and a hard kill two seconds later or on a second stop. The tab stays, holding what the program wrote. Stopping when nothing is running is a failure that says so rather than a quiet success.

- `name` (optional) — The configuration. The chosen one when it is left out.

```sh
unluminous-cli run stop
unluminous-cli run stop "Dev server"
```

### run rerun

```
unluminous-cli run rerun [name]
```

Stop a run and start it again, whatever state it was in.

- `name` (optional) — The configuration. The chosen one when it is left out.

```sh
unluminous-cli run rerun
```

### run select

```
unluminous-cli run select <name>
```

Choose which configuration the widget's play button, the Run menu and `run start` with no name all mean.

- `name` — The configuration.

```sh
unluminous-cli run select "Dev server"
```

### run output

```
unluminous-cli run output [name] [--tail <number>] [--wait-for <text>] [--timeout <milliseconds>]
```

What a run has written, as text. It ran in a pseudoterminal, so this is what it would have printed to a terminal — colors and progress bars included, with the escape sequences already read.

- `name` (optional) — The configuration. The run that is showing when it is left out.

- `--tail <number>` — Only the last so many lines.
- `--wait-for <text>` — Wait until this text has been written before answering, which is how to wait for a server to say it is listening.
- `--timeout <milliseconds>` — How long to wait for --wait-for. 10000 by default.

```sh
unluminous-cli run output --tail 20
unluminous-cli run output "Dev server" --wait-for "Listening on" --timeout 30000
```

### run status

```
unluminous-cli run status [name]
```

Whether a run is going, and what it ended with: running, finished, stopped, or the exit code it chose.

- `name` (optional) — The configuration. The chosen one when it is left out.

```sh
unluminous-cli run status --json
unluminous-cli run status "Dev server" --json
```

## notebook — Jupyter notebooks: run cells in a live kernel and read what they output

Use this for any .ipynb file instead of editing its JSON or running Python in a shell. A notebook tab's text is its cells, one after another behind marker lines, so `editor text` reads every cell and `editor replace` edits one exactly as it does a file; these commands are for what text cannot do. `notebook run --wait` runs cells in a real Jupyter kernel started from the project's own Python and answers with what they printed, returned, raised and drew, and `notebook cell` reads one cell's outputs back, writing a plot to a PNG you can look at. Cells are numbered from 1 or named by `--id`. Saving writes the .ipynb, outputs included, which Jupyter, VS Code and PyCharm open.

### notebook status

```
unluminous-cli notebook status [--path <file>]
```

The notebook that is showing: its kernel and whether it is idle or busy, the chosen cells, and every cell's number, id, kind, execution count, run state, first line and outputs.

- `--path <file>` — A notebook to open first, rather than the tab that is showing.

```sh
unluminous-cli notebook status
unluminous-cli notebook status --path analysis.ipynb --json
```

### notebook cell

```
unluminous-cli notebook cell [cell] [--id <id>] [--path <file>] [--pictures <folder>]
```

One cell's source and its outputs as text: streams, results, the traceback, tables as rows. A picture is written to a PNG file and its path given.

- `cell` (optional) — The cell's number, counting from 1. The chosen cell when it is left out.

- `--id <id>` — The cell's id instead of its number.
- `--path <file>` — A notebook to open first.
- `--pictures <folder>` — Where to write picture outputs. The temporary folder when it is left out.

```sh
unluminous-cli notebook cell 3
unluminous-cli notebook cell --id 4f2a9c01 --json
```

### notebook run

```
unluminous-cli notebook run [cell] [--id <id>] [--to <cell>] [--all] [--above] [--below] [--wait] [--debug] [--timeout <ms>] [--path <file>]
```

Run cells in a live kernel started from the project's Python: one cell, a range, above, below or all. A run stops at the first cell that raises. --wait answers when it has finished, with every cell's outputs.

- `cell` (optional) — The cell to run, counting from 1. The chosen cell when it is left out.

- `--id <id>` — The cell's id instead of its number.
- `--to <cell>` — Run from the cell through this one.
- `--all` — Run every cell, from the top.
- `--above` — Run every cell above the cell, not the cell itself.
- `--below` — Run the cell and every cell below it.
- `--wait` — Answer when the run has finished, with the outputs.
- `--debug` — Debug the cell instead: it stops at its breakpoints, or on its first line when it has none, and the debug commands carry on from there.
- `--timeout <ms>` — How long --wait waits, in milliseconds. Ten minutes when it is left out.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook run 2 --wait
unluminous-cli notebook run --all --wait --timeout 120000
unluminous-cli notebook run 4 --below
```

### notebook add

```
unluminous-cli notebook add [source] [--kind <kind>] [--at <position>] [--path <file>]
```

Add a cell, with its source if one is given, and choose it. Below the chosen cell when no position is given. One undo step.

- `source` (optional) — The new cell's source. Use \n for a line break inside it. Everything after it on the line belongs to it.

- `--kind <kind>` — code, markdown or raw. Code when it is left out.
- `--at <position>` — Where the new cell goes, counting from 1: 1 puts it first, one more than the number of cells puts it last.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook add print(42)
unluminous-cli notebook add --kind markdown --at 1 "# Results"
```

### notebook source

```
unluminous-cli notebook source <source> [--cell <number>] [--id <id>] [--path <file>]
```

Replace a cell's source, keeping its id and kind. Its outputs stay until it is run again. One undo step.

- `source` — The cell's new source. Use \n for a line break inside it. Everything after it on the line belongs to it.

- `--cell <number>` — The cell, counting from 1. The chosen cell when it is left out.
- `--id <id>` — The cell's id instead of its number.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook source --cell 2 df.describe()
```

### notebook edit

```
unluminous-cli notebook edit <delete|move|kind|merge|split|copy|cut|paste|duplicate|comment|tags|clear|clear-all> [--cell <number>] [--id <id>] [--to <number>] [--kind <kind>] [--above] [--tags <words>] [--path <file>]
```

Change cells as a whole: delete, move, change kind, merge, split at a line, copy, cut, paste, duplicate, comment out, tag, clear outputs. Each is one undo step, as from the Notebook menu.

- `operation` — delete, move, kind, merge, split, copy, cut, paste, duplicate, comment, tags, clear or clear-all.

- `--cell <number>` — The cell, counting from 1. The chosen cell when it is left out.
- `--id <id>` — The cell's id instead of its number.
- `--to <number>` — For move, the position it goes to. For merge, the last cell merged. For split, the line of the cell that starts the new cell, counting from 1.
- `--kind <kind>` — For kind: code, markdown or raw.
- `--above` — For paste, paste above the cell rather than below it.
- `--tags <words>` — For tags, the cell's tags separated by commas. Left out, the cell's tags are taken away.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook edit delete --cell 3
unluminous-cli notebook edit tags --cell 2 --tags parameters,slow
unluminous-cli notebook edit move --cell 5 --to 1
unluminous-cli notebook edit kind --cell 2 --kind markdown
unluminous-cli notebook edit split --cell 4 --to 3
```

### notebook select

```
unluminous-cli notebook select [cell] [--to <cell>] [--edit] [--section <direction>] [--path <file>]
```

Choose cells, which is what every Notebook menu entry and `action run notebook-...` acts on. In command mode unless --edit puts the caret in the cell. --section goes to the next or previous Markdown heading.

- `cell` (optional) — The first cell to choose, counting from 1. Needed unless --section is given.

- `--to <cell>` — Choose every cell from the first through this one.
- `--edit` — Put the caret at the start of the cell, in edit mode.
- `--section <direction>` — next or previous: choose the next or previous cell that starts with a heading.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook select 3
unluminous-cli notebook select 2 --to 4
```

### notebook view

```
unluminous-cli notebook view <collapse|collapse-output|collapse-section|render|line-numbers|variables> [--cell <number>] [--id <id>] [--path <file>]
```

Show or hide part of a notebook: collapse a cell, its outputs, or the section under a heading, render or edit a Markdown cell, and switch line numbers and the Variables panel. Each one switches back when it is given again.

- `operation` — collapse, collapse-output, collapse-section, render, line-numbers or variables.

- `--cell <number>` — The cell, counting from 1. The chosen cell when it is left out.
- `--id <id>` — The cell's id instead of its number.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook view collapse-section --cell 1
unluminous-cli notebook view line-numbers
```

### notebook output

```
unluminous-cli notebook output <sort|traceback|scroll|open> [--cell <number>] [--id <id>] [--column <number>] [--descending] [--line <number>] [--output <number>] [--path <file>]
```

Do what a person does to an output with the pointer: sort a table by a column, open or close a traceback, scroll a tall output to a line, or open an HTML or SVG output in a browser tab.

- `operation` — sort, traceback, scroll or open.

- `--cell <number>` — The cell, counting from 1. The chosen cell when it is left out.
- `--id <id>` — The cell's id instead of its number.
- `--column <number>` — For sort, the column, counting from 1. Left out, the table goes back to its own order.
- `--descending` — For sort, largest first.
- `--line <number>` — For scroll, the line to put at the top, counting from 1.
- `--output <number>` — For open, which output, counting from 1. The first when it is left out.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook output sort --cell 4 --column 2 --descending
unluminous-cli notebook output traceback --cell 6
```

### notebook outline

```
unluminous-cli notebook outline [--go <number>] [--path <file>]
```

The notebook's outline: every Markdown heading, set in by its level, and every code cell by its first line. --go goes to one of them.

- `--go <number>` — Go to this entry of the outline, counting from 1.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook outline
unluminous-cli notebook outline --go 3
```

### notebook kernel

```
unluminous-cli notebook kernel [status|start|interrupt|restart|shut-down|pythons|kernels|choose|install|install-rust|install-lean] [--python <path>] [--name <kernelspec>] [--path <file>]
```

The kernel: start, interrupt, restart, shut down; list this machine's Pythons and whether each has ipykernel, or a Python's kernels; choose the Python or kernelspec (`--name rust` runs the cells as Rust); install ipykernel, the Rust kernel (install-rust) or the Lean 4 kernel (install-lean) in the run tile. No Jupyter server is needed.

- `operation` (optional) — status, start, interrupt, restart, shut-down, pythons, kernels, choose, install, install-rust or install-lean. status when it is left out.

- `--python <path>` — For choose and kernels, the Python's path.
- `--name <kernelspec>` — For choose, the kernelspec to run, as `kernels` lists it.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook kernel pythons
unluminous-cli notebook kernel choose --python C:/work/.venv/Scripts/python.exe
unluminous-cli notebook kernel choose --name rust
unluminous-cli notebook kernel install-rust
unluminous-cli notebook kernel restart
```

### notebook complete

```
unluminous-cli notebook complete [--cell <number>] [--id <id>] [--line <number>] [--column <number>] [--limit <number>] [--choose <name>] [--path <file>]
```

What the completion popup offers at a place in a code cell: the names the live kernel knows, such as a DataFrame's columns after `df.` or a Vec's methods after `v.`, beside the notebook's own words, best first. Waits for the kernel's answer. --choose applies a row as Enter would.

- `--cell <number>` — The cell, counting from 1. The caret's place when neither --cell nor --line is given.
- `--id <id>` — The cell's id instead of its number.
- `--line <number>` — The line within the cell, counting from 1. The end of the cell when it is left out.
- `--column <number>` — The column on that line, counting from 1. The end of the line when it is left out.
- `--limit <number>` — Print at most this many rows. 50 when it is left out, and 0 means all of them.
- `--choose <name>` — Apply this row, by its name, as Enter would.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook complete --cell 2 --line 1
unluminous-cli notebook complete --cell 3 --choose describe --json
```

### notebook variables

```
unluminous-cli notebook variables [--path <file>]
```

The variables the kernel holds: name, type, the start of the value, and shape or length. A Rust kernel gives names and types only.

- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook variables --json
```

### notebook input

```
unluminous-cli notebook input <value> [--path <file>]
```

Answer the input() a running cell is waiting on. `notebook status` says when one is waiting and what it asked.

- `value` — What to answer with. Everything after it on the line belongs to it.

- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook input yes
```

### notebook export

```
unluminous-cli notebook export <html|md|py|rs|lean> [--to <file>] [--path <file>]
```

Write the notebook as HTML with its outputs, Markdown with pictures beside it, Python with # %% cells, Rust with // %% cells, or Lean with -- %% cells. Beside the notebook unless --to says where.

- `format` — html, md, py, rs or lean.

- `--to <file>` — Where to write it.
- `--path <file>` — A notebook to open first.

```sh
unluminous-cli notebook export html
unluminous-cli notebook export py --to analysis.py
```

### notebook new

```
unluminous-cli notebook new [path] [--language <language>]
```

Make a new notebook with one empty code cell and open it. Untitled.ipynb in the project folder when no path is given. --language rust or lean makes a Rust or Lean 4 notebook.

- `path` (optional) — Where to make it, relative to the project folder.

- `--language <language>` — python, rust or lean. python when it is left out.

```sh
unluminous-cli notebook new
unluminous-cli notebook new analysis/explore.ipynb
unluminous-cli notebook new scratch.ipynb --language rust
```

### notebook convert

```
unluminous-cli notebook convert <path>
```

Write a .py file's # %% cells into a notebook beside it, or a notebook into a .py file, and open it. Nothing is written over.

- `path` — The .py or .ipynb file to convert.

```sh
unluminous-cli notebook convert script.py
unluminous-cli notebook convert analysis.ipynb
```

## debug



### debug start

```
unluminous-cli debug start [name] [--wait-for-pause] [--timeout <milliseconds>]
```

Run a configuration under its debugger, showing the debug tile. The file that is open decides which debugger: its language names one, or the session refuses with a sentence saying what to install. Starting one replaces the session that was running.

- `name` (optional) — The configuration. The chosen one when it is left out.

- `--wait-for-pause` — Wait until the program stops somewhere before answering, so a script can set a breakpoint, start, and read a variable in three commands.
- `--timeout <milliseconds>` — How long to wait for --wait-for-pause. 30000 by default.

```sh
unluminous-cli debug start
unluminous-cli debug start "Dev server" --wait-for-pause
```

### debug stop

```
unluminous-cli debug stop
```

End the session: the polite request first, and a hard disconnect on a second stop or two seconds later. The debuggee's tab in the run tile stays, holding what it wrote.

```sh
unluminous-cli debug stop
```

### debug continue

```
unluminous-cli debug continue [--wait-for-pause] [--timeout <milliseconds>]
```

Let the program run on to the next breakpoint.

- `--wait-for-pause` — Wait until it stops again before answering.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug continue --wait-for-pause
```

### debug step-over

```
unluminous-cli debug step-over [--wait-for-pause] [--timeout <milliseconds>]
```

Run the current line and stop on the next one, without going into any call it makes.

- `--wait-for-pause` — Wait until it stops again before answering.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug step-over --wait-for-pause
```

### debug step-into

```
unluminous-cli debug step-into [--wait-for-pause] [--timeout <milliseconds>]
```

Go into the call on the current line and stop at its first line.

- `--wait-for-pause` — Wait until it stops again before answering.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug step-into --wait-for-pause
```

### debug step-out

```
unluminous-cli debug step-out [--wait-for-pause] [--timeout <milliseconds>]
```

Finish the function the program is in and stop in whatever called it.

- `--wait-for-pause` — Wait until it stops again before answering.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug step-out --wait-for-pause
```

### debug run-to

```
unluminous-cli debug run-to <path> <line> [--wait-for-pause] [--timeout <milliseconds>]
```

Run until the program reaches a line, then stop there. A temporary breakpoint, a resume, and the breakpoint taken away again — which is how every debugger builds this.

- `path` — The file, relative to the project or absolute.
- `line` — The line, counting from 1.

- `--wait-for-pause` — Wait until it stops before answering.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug run-to src/main.rs 42 --wait-for-pause
```

### debug breakpoint

```
unluminous-cli debug breakpoint <add|remove|enable|disable|list|clear> [path] [line] [--condition <expression>] [--log <message>]
```

Where the program is to stop. `add` and `remove` take a file and a line; `list` prints every one in the project, with what the debugger said about it while a session is running. Breakpoints are kept in .unluminous/breakpoints.conf and move with the text as the file is edited.

- `action` — add, remove, enable, disable, list, or clear.
- `path` (optional) — The file. Not needed for list or clear.
- `line` (optional) — The line, counting from 1.

- `--condition <expression>` — Stop only while this is true. The debugger evaluates it, in the program's own language.
- `--log <message>` — Print this instead of stopping, which is what other editors call a logpoint. The debugger formats it, so {name} reads a variable.

```sh
unluminous-cli debug breakpoint add src/main.rs 42
unluminous-cli debug breakpoint add src/main.rs 42 --condition "attempts > 3"
unluminous-cli debug breakpoint list --json
unluminous-cli debug breakpoint remove src/main.rs 42
```

### debug frames

```
unluminous-cli debug frames [--include-subtle]
```

The call stack of the stopped thread, one frame a line: the function, the file and the line. Adapter-marked runtime frames are hidden unless --include-subtle asks for the complete stack. Answered from what the debugger has already been asked, so it costs nothing.

- `--include-subtle` — Include adapter-marked runtime frames, which are normally hidden so the stack leads with application code.

```sh
unluminous-cli debug frames --json
unluminous-cli debug frames --include-subtle
```

### debug variables

```
unluminous-cli debug variables [--frame <number>] [--expand <path>]
```

The variables of the frame that is showing. Only what has been read is printed, because a debugger reads a structure's contents only when somebody opens it; --expand asks for one row's children by name.

- `--frame <number>` — Which frame, counting from 0 at the top. The one that is showing when it is left out.
- `--expand <path>` — Read the children of this row and print them, naming it the way `variables` prints it — Locals/items.

```sh
unluminous-cli debug variables --json
unluminous-cli debug variables --expand Locals/items
```

### debug set-value

```
unluminous-cli debug set-value <path> <value>
```

Change a variable in the running program. The answer is the value as the debugger now sees it, which is not always what was typed.

- `path` — The row, as `variables` names it — Locals/count.
- `value` — The new value, in the program's own language. Everything after it on the line belongs to it.

```sh
unluminous-cli debug set-value Locals/count 7
```

### debug hover

```
unluminous-cli debug hover [--offset <bytes>] [--line <number>] [--column <number>] [--expression <text>] [--expand <path>] [--timeout <milliseconds>]
```

What a person sees when they rest the pointer on a name while the program is stopped: the expression Unluminous reads at that position, its value and type, and its children as a tree. Reads the name plus the field path in front of it, so a point on `count` in `self.items.count` asks about the whole of it. Unlike `evaluate`, the answer can be walked into with --expand.

- `--offset <bytes>` — Ask about this position in the file rather than about the caret.
- `--line <number>` — Ask about this line, counting from 1.
- `--column <number>` — The column on that line. 1 when it is left out.
- `--expression <text>` — Ask about this expression outright rather than about a position, which is how a value from `evaluate` is expanded.
- `--expand <path>` — Open this row and read its children, naming it the way the rows are printed - self.items/0.
- `--timeout <milliseconds>` — How long to wait for the debugger. 10000 by default.

```sh
unluminous-cli debug hover --line 42 --column 9 --json
unluminous-cli debug hover --expression self.items --expand self.items/0
```

### debug set-expression

```
unluminous-cli debug set-expression <expression> <value>
```

Assign to whatever an expression names in the running program. The other half of `set-value`: that one names a row that has already been read, and this one names the target in the program's own language, so it reaches a value nothing has opened yet. A debugger that cannot compile an assignment still changes a plain variable it has already shown, and says so plainly when it can do neither.

- `expression` — What to assign to, in the program's own language - self.items.count.
- `value` — The new value, in the program's own language. Everything after it on the line belongs to it.

```sh
unluminous-cli debug set-expression self.items.count 7
```

### debug evaluate

```
unluminous-cli debug evaluate <expression> [--timeout <milliseconds>]
```

Evaluate an expression in the frame that is showing. The debugger's own answer, or its own refusal.

- `expression` — The expression. Everything after the verb is taken as it was typed, so it needs no quotes. Everything after it on the line belongs to it.

- `--timeout <milliseconds>` — How long to wait for the answer. 10000 by default.

```sh
unluminous-cli debug evaluate items.len()
```

### debug watch

```
unluminous-cli debug watch <add|remove|list> [expression]
```

Expressions re-evaluated at every stop. `add` and `remove` take one; `list` prints them with their last answers.

- `action` — add, remove, or list.
- `expression` (optional) — The expression, for add and remove. Everything after it on the line belongs to it.

```sh
unluminous-cli debug watch add attempts
unluminous-cli debug watch list --json
```

### debug output

```
unluminous-cli debug output [--tail <number>]
```

What the debugger itself has said: what it loaded, what it could not find, and why it refused something. Not the program's own output, which goes to the run tile and is read with `run output`.

- `--tail <number>` — Only the last so many lines.

```sh
unluminous-cli debug output --tail 20
```

### debug status

```
unluminous-cli debug status [--wait-for-pause] [--timeout <milliseconds>]
```

Whether a session is running and what it is doing: starting, running, paused with the file and line it stopped at, or ended with the code the program chose.

- `--wait-for-pause` — Wait until the program stops before answering, which is how a script waits for a breakpoint it has already set.
- `--timeout <milliseconds>` — How long to wait. 30000 by default.

```sh
unluminous-cli debug status --json
unluminous-cli debug status --wait-for-pause
```

### debug adapters

```
unluminous-cli debug adapters
```

Which debuggers this Unluminous drives, where each one is on this machine, what is missing, and the command that installs it. The first thing to run when a debug session will not start: it answers in fields under --json, so nothing has to be guessed at from a refusal.

```sh
unluminous-cli debug adapters
unluminous-cli debug adapters --json
```

### debug install

```
unluminous-cli debug install <lldb|node>
```

Install a debug adapter by running its own install command in the run tile, where it can be watched with `run output` and stopped. Unluminous itself downloads nothing: what runs is a package manager, or an editor's extension installer, named by `debug adapters`.

- `adapter` — Which debugger: lldb or node.

```sh
unluminous-cli debug install lldb
```

## explorer — create, move and inspect the live project tree

List the project's files and folders, make, move and delete them: `files` and `tree` instead of ls or glob. For requests to create, move, delete or list project paths, start here instead of using shell file operations. Unluminous updates its live tree immediately, and `new-file` also opens the file in a tab. `explorer files` leaves out `target`, `node_modules` and `__pycache__`.

### explorer show

```
unluminous-cli explorer show
```

Show the file explorer down the left.

```sh
unluminous-cli explorer show
```

### explorer hide

```
unluminous-cli explorer hide
```

Collapse the file explorer, leaving the rail of buttons.

```sh
unluminous-cli explorer hide
```

### explorer toggle

```
unluminous-cli explorer toggle
```

Show the explorer if it is hidden, and hide it if it is showing.

```sh
unluminous-cli explorer toggle
```

### explorer width

```
unluminous-cli explorer width [points]
```

Read how wide the explorer is, or set it. The same measurement dragging its edge changes.

- `points` (optional) — How wide to make it, from 150 to 620. Read it when this is left out.

```sh
unluminous-cli explorer width 320
```

### explorer filter

```
unluminous-cli explorer filter [text]
```

Read the explorer's filter box, or type into it. The tree then shows only what matches.

- `text` (optional) — What to filter by. The box is cleared when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli explorer filter tdd
unluminous-cli explorer filter
```

### explorer expand

```
unluminous-cli explorer expand <path>
```

Open a folder in the tree, and every folder above it.

- `path` — The folder, relative to the project or absolute.

```sh
unluminous-cli explorer expand crates/unluminous-app/src
```

### explorer collapse

```
unluminous-cli explorer collapse [path]
```

Shut a folder in the tree.

- `path` (optional) — The folder. Every open folder is shut when this is left out.

```sh
unluminous-cli explorer collapse crates
unluminous-cli explorer collapse
```

### explorer tree

```
unluminous-cli explorer tree [--limit <number>]
```

The rows the explorer is showing, in order, with the depth of each, whether it is a folder, and where a symbolic link points.

- `--limit <number>` — At most this many rows. 200 by default.

```sh
unluminous-cli explorer tree --json
```

### explorer files

```
unluminous-cli explorer files [--limit <number>]
```

Every file in the project that Unluminous searches, which leaves out what a build wrote: target, node_modules and __pycache__.

- `--limit <number>` — At most this many paths. 500 by default.

```sh
unluminous-cli explorer files --limit 20 --json
```

### explorer select-open-file

```
unluminous-cli explorer select-open-file
```

Scroll the explorer to the file that is showing and select it, opening out the folders above it. It happens on its own when the tab changes; this asks for it by hand.

```sh
unluminous-cli explorer select-open-file
```

### explorer select

```
unluminous-cli explorer select [path]
```

Set the row the explorer's own cursor is on, which is what Delete is about, or read it when no path is given. It is not the same as the tab that is showing.

- `path` (optional) — The file or folder to select.

```sh
unluminous-cli explorer select README.md
unluminous-cli explorer select --json
```

### explorer choose

```
unluminous-cli explorer choose <path> [--add] [--range]
```

Choose rows in the explorer for a cut, a copy, a move or a delete, the way a click does: on its own, added to or taken from what is chosen as Ctrl or Cmd with the click does, or every row from the last one chosen to this one as Shift with the click does. Cut, Copy and Paste on the explorer's menu then act on every chosen row.

- `path` — The file or folder to choose.

- `--add` — Add it to the rows already chosen, or take it out when it is one of them.
- `--range` — Choose every row from the last one chosen to this one.

```sh
unluminous-cli explorer choose src/one.rs
unluminous-cli explorer choose src/two.rs --add
unluminous-cli explorer choose src/nine.rs --range --json
```

### explorer copy-in

```
unluminous-cli explorer copy-in <path> <folder>
```

Copy a file or a folder from anywhere into a folder of the project, the same thing dropping it on the explorer from Finder or Explorer does. A name already taken in the folder gets a number rather than being overwritten.

- `path` — The file or folder to copy in, from anywhere on the machine. A relative path is read from the project.
- `folder` — The project folder it goes into.

```sh
unluminous-cli explorer copy-in C:/Users/me/Downloads/logo.png assets
```

### explorer delete

```
unluminous-cli explorer delete <path>
```

Delete a file or a folder. On Windows it goes to the Recycle Bin; everywhere else it is gone. No question is asked, because typing the command is the deliberate act the question exists to ask for.

- `path` — The file or folder to delete.

```sh
unluminous-cli explorer delete notes/old.md
```

### explorer move

```
unluminous-cli explorer move <path> <folder> [--dry-run] [--no-refactor]
```

Move a file or a folder into another folder, rewriting every import, use line and mod declaration in the project that names it. The same thing dragging a row in the explorer does.

- `path` — The file or folder to move.
- `folder` — The folder it goes into.

- `--dry-run` — Print the whole change set and change nothing at all.
- `--no-refactor` — Move the bytes and leave every reference to them alone.

```sh
unluminous-cli explorer move src/app/layout.ts src/draw
unluminous-cli explorer move src/app/layout.ts src/draw --dry-run --json
```

### explorer new-file

```
unluminous-cli explorer new-file <path> [--template <name>] [--set <KEY=VALUE>]
```

Make a file, its parent folders too, and open it in a tab: New on the explorer's right click menu without the dialog. Empty, or from a file template.

- `path` — Where the file goes, relative to the project or absolute.

- `--template <name>` — A template's name or slug, as `explorer templates` lists them. Its extension is added when the path has none.
- `--set <KEY=VALUE>` — Values for the variables the template asks for, separated by ;.

```sh
unluminous-cli explorer new-file notes/today.md
unluminous-cli explorer new-file site/index --template html-file
unluminous-cli explorer new-file src/card --template react-component --set Author=Jason
```

### explorer templates

```
unluminous-cli explorer templates [name] [--project] [--include]
```

Every file template, built in, yours or the project's, with its extension and the variables it asks for. With a name, that one in full.

- `name` (optional) — One template to show.

- `--project` — The project's rather than yours.
- `--include` — An include rather than a template.

```sh
unluminous-cli explorer templates
unluminous-cli explorer templates "HTML File"
```

### explorer template-set

```
unluminous-cli explorer template-set <name> [--extension <extension>] [--body <text>] [--body-file <path>] [--file-name <pattern>] [--rename <name>] [--project] [--include]
```

Make or change a file template: what the Templates manager does, with no dialog.

- `name` — The template.

- `--extension <extension>` — The extension of files made from it.
- `--body <text>` — Its text.
- `--body-file <path>` — A file to take its text from.
- `--file-name <pattern>` — What a file made from it is called, such as ${NAME}_test.
- `--rename <name>` — A new name.
- `--project` — The project's rather than yours.
- `--include` — An include rather than a template.

```sh
unluminous-cli explorer template-set Card --extension tsx --body-file card.tsx
```

### explorer template-remove

```
unluminous-cli explorer template-remove <name> [--project] [--include]
```

Remove a file template, or put a built in one back as it ships.

- `name` — The template.

- `--project` — The project's rather than yours.
- `--include` — An include rather than a template.

```sh
unluminous-cli explorer template-remove Card
```

### explorer save-template

```
unluminous-cli explorer save-template <path> [--name <name>] [--project]
```

Make a file template from a file: Save File as Template on the explorer's right click menu.

- `path` — The file it is made from.

- `--name <name>` — What it is called. The file's name when left out.
- `--project` — Keep it in the project rather than with your settings.

```sh
unluminous-cli explorer save-template src/card.tsx --name Card
```

### explorer new-folder

```
unluminous-cli explorer new-folder <path>
```

Make a folder and every folder above it, updating Unluminous's live tree immediately. The same thing New -> Folder on the explorer's right click menu does, without the dialog.

- `path` — Where the folder goes, relative to the project or absolute.

```sh
unluminous-cli explorer new-folder src/services
```

### explorer new-project

```
unluminous-cli explorer new-project <name> [--location <folder>] [--no-git] [--tab]
```

Make a project folder, start a git repository in it, and open it in a window of its own — which is what `File -> Create Project...` does without the dialog. `--tab` opens it in a new project tab of this window instead, which is what the project tabs' plus does with `Create a new project`. The folder is `<location>/<name>`; an existing folder with anything in it is refused rather than opened, and a name with a path separator in it is refused because a project name is a folder name.

- `name` — What the project folder is called.

- `--location <folder>` — The folder the project goes in. Beside the project that is open when it is not given, which is where the dialog starts too.
- `--no-git` — Do not run `git init` in it. A git repository is made otherwise.
- `--tab` — Open it in a new project tab of this window rather than a window of its own.

```sh
unluminous-cli explorer new-project my-thing
unluminous-cli explorer new-project my-thing --location C:/jason/dev
unluminous-cli explorer new-project scratch --no-git
unluminous-cli explorer new-project my-thing --tab
```

### explorer reload

```
unluminous-cli explorer reload
```

Read the project's folders again, so anything another program has just made appears. It happens on its own within a second; this asks for it now.

```sh
unluminous-cli explorer reload
```

### explorer reveal

```
unluminous-cli explorer reveal <path>
```

Show a path in the platform's own file manager: Explorer on Windows, Finder on macOS.

- `path` — The file or folder.

```sh
unluminous-cli explorer reveal README.md
```

## modal — every dialog, driven the same way

One set of commands drives all of them: open it, type in it, read its results, choose a row, accept or cancel. A modal added to Unluminous later is driven with these same commands.

### modal list

```
unluminous-cli modal list
```

The modals that can be opened, and which one is open now.

```sh
unluminous-cli modal list --json
```

### modal open

```
unluminous-cli modal open <command-palette|terminal-appearance|go-to-file|find-in-files|settings|about|pair-phone|new-file|rename> [--query <text>] [--path <path>] [--page <name>]
```

Open a modal, and put something in its box in the same breath.

- `name` — command-palette, terminal-appearance, go-to-file, find-in-files, settings, about, pair-phone, new-file or rename.

- `--query <text>` — Type this into the modal's box as it opens.
- `--path <path>` — The folder a new file goes in, or the file being renamed. Needed by new-file and rename.
- `--page <name>` — Which page the Settings modal shows: appearance, theme, keymap, editor, plugins, terminal, mcp, ai (AI Configuration), voice or phones, or the id of a plugin that contributes a page, such as agent-tasks.

```sh
unluminous-cli modal open go-to-file --query mdrs
unluminous-cli modal open find-in-files --query "fn main"
unluminous-cli modal open settings --page terminal
unluminous-cli modal open about
unluminous-cli modal open pair-phone
unluminous-cli modal open new-file --path notes
```

### modal state

```
unluminous-cli modal state
```

What the modal that is open is showing: its name, what is in its box, how many results it has and which one is chosen.

```sh
unluminous-cli modal state --json
```

### modal type

```
unluminous-cli modal type [text] [--match-case] [--folder <folder>]
```

Put text in the box of the modal that is open, as though it had been typed.

- `text` (optional) — What to put in the box. The box is cleared when this is left out. Everything after it on the line belongs to it.

- `--match-case` — Turn on Find in Files' match case tick box while typing.
- `--folder <folder>` — The Save dialog's folder.

```sh
unluminous-cli modal type unluminous-cli
unluminous-cli modal type --match-case Unluminous
unluminous-cli modal type notes.md --folder docs
```

### modal results

```
unluminous-cli modal results [--limit <number>] [--wait <milliseconds>]
```

What the modal that is open has found: the files Go to File matched, or the lines Find in Files matched.

- `--limit <number>` — At most this many. 50 by default.
- `--wait <milliseconds>` — Wait up to this long for a search that is still running to finish.

```sh
unluminous-cli modal results --limit 10 --json
unluminous-cli modal results --wait 5000 --json
```

### modal choose

```
unluminous-cli modal choose <index>
```

Move the chosen row in the modal that is open, without opening anything.

- `index` — The row, counting from 0.

```sh
unluminous-cli modal choose 2
```

### modal accept

```
unluminous-cli modal accept [index] [--discard]
```

Do what pressing Enter in the modal does: open the chosen file, jump to the chosen match, or press the modal's main button.

- `index` (optional) — Choose this row first.

- `--discard` — The Save dialog's Don't Save.

```sh
unluminous-cli modal accept
unluminous-cli modal accept 0
unluminous-cli modal accept --discard
```

### modal cancel

```
unluminous-cli modal cancel
```

Shut the modal that is open without doing anything, the way Escape does.

```sh
unluminous-cli modal cancel
```

### modal move

```
unluminous-cli modal move [--x <points>] [--y <points>]
```

Drag the modal that is open to a place on the window, the way its header does.

- `--x <points>` — How far from the left of the window its left edge goes.
- `--y <points>` — How far from the top of the window its top edge goes.

```sh
unluminous-cli modal move --x 60 --y 60
```

### modal size

```
unluminous-cli modal size [--width <points>] [--height <points>]
```

Resize the modal that is open, the way its edges do.

- `--width <points>` — How wide to make it.
- `--height <points>` — How tall to make it.

```sh
unluminous-cli modal size --width 900 --height 600
```

### modal reset

```
unluminous-cli modal reset
```

Put the modal that is open back in the middle at the size it asked for, the way a double click on its header does.

```sh
unluminous-cli modal reset
```

### modal zoom

```
unluminous-cli modal zoom [factor]
```

Make everything in the modal that is open bigger or smaller, which is what Ctrl/Cmd and the wheel, a pinch, or Ctrl/Cmd and plus or minus do while it is open. It covers every dialog, the Agent Tasks ticket included. The modal stays where it is on the screen and everything in it is drawn larger, and it comes back at that zoom the next time it opens.

- `factor` (optional) — How much bigger than usual, between 0.5 and 3. Left out, it says what the modal is at now; `reset` puts it back to 1.

```sh
unluminous-cli modal zoom 1.35
unluminous-cli modal zoom
unluminous-cli modal zoom reset
```

## settings — Edit -> Settings, by the names in the settings file

The names are the ones in Unluminous's own `settings.conf`, so there is one vocabulary rather than two. A change takes effect at once, in every tab, and is written to the file.

### settings list

```
unluminous-cli settings list [filter]
```

Every setting, with its value, what it means and what it will accept. The names are the ones in Unluminous's own settings file. Give words to see only the settings they describe.

- `filter` (optional) — Words the setting's name or description has, such as `line numbers` or `font`. Everything after it on the line belongs to it.

```sh
unluminous-cli settings list line numbers
unluminous-cli settings list --json
```

### settings get

```
unluminous-cli settings get <key>
```

Read one setting.

- `key` — The name, such as appearance.font.size.

```sh
unluminous-cli settings get appearance.font.size
```

### settings set

```
unluminous-cli settings set <key> <value>
```

Change one setting. It takes effect at once, in every tab, and is written to the settings file.

- `key` — The name, such as appearance.background.opacity.
- `value` — The new value. Everything after it on the line belongs to it.

```sh
unluminous-cli settings set appearance.font.size 20
unluminous-cli settings set appearance.background.opacity 0.5
unluminous-cli settings set editor.line_numbers false
unluminous-cli settings set terminal.shell cmd.exe
unluminous-cli settings set appearance.font.family "Courier New"
```

### settings reset

```
unluminous-cli settings reset [key]
```

Put a setting, or every setting, back to what an Unluminous that has never been run has.

- `key` (optional) — The setting. All of them when it is left out.

```sh
unluminous-cli settings reset appearance.font.size
unluminous-cli settings reset
```

### settings telemetry

```
unluminous-cli settings telemetry [--flush]
```

Whether this window sends anonymous usage statistics, why not when it does not, and what it has sent: the client id, the requests posted and failed, and how many counted names are waiting. Turn it off with `settings set telemetry.enabled false`.

- `--flush` — Send what is waiting now rather than at the next request, about every twenty minutes.

```sh
unluminous-cli settings telemetry --json
unluminous-cli settings telemetry --flush
```

### settings keymap

```
unluminous-cli settings keymap [filter] [--changed]
```

Every action a keyboard shortcut can be given: its name, its menu, the shortcut it is on now, and where that came from (unluminous, preset, yours or fixed). Choose a preset with `settings set keymap.preset intellij` (or vscode, unluminous); change one shortcut with `settings bind`.

- `filter` (optional) — Only the actions whose name, menu or shortcut contains this, such as `duplicate` or `ctrl+d`. Everything after it on the line belongs to it.

- `--changed` — Only the actions whose shortcut is not Unluminous's own.

```sh
unluminous-cli settings keymap
unluminous-cli settings keymap ctrl+d
unluminous-cli settings keymap --changed --json
```

### settings bind

```
unluminous-cli settings bind [action] [chord] [--reset] [--reset-all]
```

Give an action a keyboard shortcut, as Settings -> Keymap does when a key is pressed on its row. A shortcut another action has is taken from it, and the answer says which. `none` takes the action's shortcut away. Shortcuts that typing and the clipboard read, such as Ctrl+C or a bare letter, are refused.

- `action` (optional) — The action, as `settings keymap` names it, such as duplicate-line.
- `chord` (optional) — The shortcut, such as Ctrl+Shift+D, Alt+F7 or F12, or none. Everything after it on the line belongs to it.

- `--reset` — Take your own shortcut for this action away, so it is on the preset's again.
- `--reset-all` — Take every one of your own shortcuts away.

```sh
unluminous-cli settings bind duplicate-line Ctrl+Shift+D
unluminous-cli settings bind git-show-diff none
unluminous-cli settings bind duplicate-line --reset
unluminous-cli settings bind --reset-all
```

### settings acp-registry

```
unluminous-cli settings acp-registry [filter] [--refresh] [--timeout <milliseconds>]
```

The agents in the ACP registry (agentclientprotocol.com), which speak the Agent Client Protocol: each one's id, version, name, how it is distributed (npx, uvx or binary), whether it runs on this machine and whether it is already an endpoint. Read once a window and kept; `--refresh` reads it again. Add one with `settings acp-add`.

- `filter` (optional) — Only the agents whose id or name contains this, such as `claude` or `gemini`. Everything after it on the line belongs to it.

- `--refresh` — Read the registry again rather than using the copy this window already read.
- `--timeout <milliseconds>` — How long to wait for the registry. 12000 by default.

```sh
unluminous-cli settings acp-registry
unluminous-cli settings acp-registry claude --json
unluminous-cli settings acp-registry --refresh
```

### settings acp-add

```
unluminous-cli settings acp-add <id> [--name <endpoint>] [--timeout <milliseconds>]
```

Add an agent from the ACP registry as an `acp` endpoint, which Agent Chat can then use. An npx or uvx agent runs through that package runner; a binary agent is downloaded into the settings folder, its SHA-256 checked, and unpacked first. Answers the endpoint's name; `plugins run agent-chat use <name>` chooses it. Change it afterwards with `settings set ai.provider.<n>.args`.

- `id` — The agent's id, as `settings acp-registry` lists it, such as claude-acp.

- `--name <endpoint>` — What to call the endpoint. The agent's id by default.
- `--timeout <milliseconds>` — How long to wait, including a download. 600000 by default.

```sh
unluminous-cli settings acp-add claude-acp
unluminous-cli settings acp-add gemini --name gemini-acp --json
```

### settings acp-update

```
unluminous-cli settings acp-update <id> [--timeout <milliseconds>]
```

Bring an agent added from the ACP registry up to the version the registry has now. An npx or uvx agent's endpoint is changed at once; a binary agent is downloaded and checked first. The endpoint keeps its name and its model. `settings acp-registry` says which agents are out of date.

- `id` — The agent's id, which is the endpoint's name, such as claude-acp.

- `--timeout <milliseconds>` — How long to wait, including a download. 600000 by default.

```sh
unluminous-cli settings acp-update claude-acp
```

### settings acp-remove

```
unluminous-cli settings acp-remove <id>
```

Take away an agent added from the ACP registry: its endpoint, and the files downloaded for a binary agent. The last endpoint cannot be removed.

- `id` — The agent's id, which is the endpoint's name, such as claude-acp.

```sh
unluminous-cli settings acp-remove claude-acp
```

### settings fonts

```
unluminous-cli settings fonts [--limit <number>]
```

The font families this machine has that the editor can be set to.

- `--limit <number>` — At most this many. 100 by default.

```sh
unluminous-cli settings fonts --json
```

## theme — the colors the whole window is painted in

A theme says what every name in Unluminous's own palette means, which drawn icon set the rail and the explorer use, and — when it names all nine token colors — how code is colored in every language at once. Unluminous Dark names none of the nine, so each language plugin's scheme colors its files; Unluminous Light names all nine. Unluminous Glass is dark and made of glass: its raised surfaces bend the background picture behind the window, and choosing it while no picture is chosen chooses `space-milky-way-core.jpg`. `settings set appearance.theme` reaches the same code; these exist because a setting cannot say what themes there are.

### theme list

```
unluminous-cli theme list
```

Every theme that can be chosen, with the plugin it came from and the six colors it is most recognizable by, and which one the window is painted in now.

```sh
unluminous-cli theme list --json
```

### theme show

```
unluminous-cli theme show [theme]
```

One theme in full: every color in Unluminous's palette by name, the nine token colors, and which drawn icon set it uses. The one the window is painted in when no theme is named.

- `theme` (optional) — Its key, `themes-bundle-1/dracula`, or its name, `Monokai Pro`. The active one when it is left out.

```sh
unluminous-cli theme show --json
unluminous-cli theme show "Monokai Pro" --json
```

### theme set

```
unluminous-cli theme set <theme> [--accent <color>] [--icons <set>]
```

Paint the window in a theme. It takes effect at once, in every tab and every pane, and is written to the settings file.

- `theme` — Its key, `themes-bundle-1/dracula`, or its name, `Material Deep Ocean`. Everything after it on the line belongs to it.

- `--accent <color>` — One color for everything the accent means, as #RRGGBB. `none` puts it back to the theme's own.
- `--icons <set>` — Which drawn icon set to use: material, classic, or `follow` for whichever the theme names.

```sh
unluminous-cli theme set "Unluminous Light"
unluminous-cli theme set themes-bundle-1/dracula
unluminous-cli theme set "Monokai Pro" --icons material
unluminous-cli theme set unluminous/dark --accent none
```

### theme shader

```
unluminous-cli theme shader [name] [--terminals <keep|cover>]
```

Read or choose the Termoil shader drawn over the whole window, popups and modals included. While one is set it is drawn over the terminals too, in place of `terminal shader`, unless `--terminals keep`. none turns it off.

- `name` (optional) — The shader, from `theme shaders`, or none. Read the current one when this is left out. Everything after it on the line belongs to it.

- `--terminals <keep|cover>` — keep: a terminal with its own shader or cursor effect is drawn with it, and the window shader is kept off it. cover, the default: the window shader is drawn over the terminals and their own look is not.

```sh
unluminous-cli theme shader
unluminous-cli theme shader crt
unluminous-cli theme shader crt --terminals keep
unluminous-cli theme shader none
```

### theme shaders

```
unluminous-cli theme shaders
```

The 22 Termoil shaders the window can be drawn with, with what each looks like and whether it moves, and the one chosen.

```sh
unluminous-cli theme shaders --json
```

### theme cursor-effect

```
unluminous-cli theme cursor-effect [name]
```

Read or choose the Termoil cursor effect drawn around the caret that has the keyboard, anywhere in the window: the editor's caret, a text field's, or a terminal's cursor. none turns it off.

- `name` (optional) — The cursor effect, from `theme cursor-effects`, or none. Read the current one when this is left out. Everything after it on the line belongs to it.

```sh
unluminous-cli theme cursor-effect sonar
unluminous-cli theme cursor-effect none
```

### theme cursor-effects

```
unluminous-cli theme cursor-effects
```

The 20 Termoil cursor effects the window's caret can be drawn with, and the one chosen.

```sh
unluminous-cli theme cursor-effects --json
```

## background — the picture behind the window

What is behind Unluminous's window: the desktop showing through, which is what it does unless something else is chosen, or a picture. A picture is **copied into Unluminous's own folder** when it is added, so the setting survives the original being moved, and `background remove` deletes that copy. `settings set appearance.background.image` reaches the same setting by name; these exist because a setting cannot say what pictures there are. How much of it shows through is `appearance.background.opacity`.

### background list

```
unluminous-cli background list
```

The pictures Unluminous is keeping, and which one is behind the window now. An empty name is the desktop showing through, which is what an Unluminous that has never chosen one does.

```sh
unluminous-cli background list --json
```

### background add

```
unluminous-cli background add <file> [--keep]
```

Copy a picture into Unluminous's backgrounds folder and draw the window on it. PNG, JPEG, WebP, BMP, GIF or TIFF. The copy is named after the file it came from, with a number added when that name is taken, so adding the same picture twice keeps both.

- `file` — The picture to copy in, relative to the project or absolute.

- `--keep` — Copy it in without drawing the window on it.

```sh
unluminous-cli background add ~/Pictures/nebula.jpg
unluminous-cli background add wallpapers/dark.png --keep
```

### background use

```
unluminous-cli background use [name]
```

Draw the window on one of the pictures Unluminous is keeping, by the name `background list` prints. No name at all puts it back to the desktop showing through.

- `name` (optional) — The picture's file name. Left out, the desktop shows through again.

```sh
unluminous-cli background use nebula.jpg
unluminous-cli background use
```

### background remove

```
unluminous-cli background remove <name>
```

Delete one of the pictures Unluminous is keeping. Only a name is taken, never a path, so nothing outside that folder can be reached. Removing the one that is showing puts the window back to the desktop.

- `name` — The picture's file name, as `background list` prints it.

```sh
unluminous-cli background remove nebula.jpg
```

## plugins — the languages Unluminous colors, and the panes it draws

A plugin is a folder of data. A `language` one describes a language: its extensions, its keywords and a color per kind of token. A `ui` one names code that shipped in the binary and says what it contributes — a pane, a tab, a menu, a Settings page — which is how the Agent-Tasks board, the Agent-Chat pane, the Database explorer and the Designer are reached. Nothing in a plugin is executed and nothing is fetched over a network.

### plugins list

```
unluminous-cli plugins list
```

The plugins Unluminous has, which of them are switched on, and what each one claims: a language it colors, or a pane, a tab, a menu and a Settings page it contributes. They ship with Unluminous; nothing is fetched.

```sh
unluminous-cli plugins list --json
```

### plugins install

```
unluminous-cli plugins install <id>
```

Write a plugin out into the settings folder, so its files can be read and changed.

- `id` — The plugin's id, as `plugins list` gives it.

```sh
unluminous-cli plugins install rust
```

### plugins enable

```
unluminous-cli plugins enable <id>
```

Switch a plugin on, so it colors the files it claims.

- `id` — The plugin's id.

```sh
unluminous-cli plugins enable rust
```

### plugins disable

```
unluminous-cli plugins disable <id>
```

Switch a plugin off. Its files stay where they are.

- `id` — The plugin's id.

```sh
unluminous-cli plugins disable rust
```

### plugins show

```
unluminous-cli plugins show <id>
```

One plugin in full: its manifest, whether it describes a language or draws, what it contributes, and every command it answers.

- `id` — The plugin's id, as `plugins list` gives it.

```sh
unluminous-cli plugins show agent-tasks --json
```

### plugins reload

```
unluminous-cli plugins reload
```

Read every plugin manifest from disk again, so one changed by hand takes effect with no restart. One that will not parse is skipped with its reason.

```sh
unluminous-cli plugins reload --json
```

### plugins pane

```
unluminous-cli plugins pane <pane> [--show] [--hide] [--side <side>]
```

Show, hide or move a pane a plugin contributed: what its rail button and a drag on its header do. A plugin's id names its pane: `designer`, `agent-tasks`, `agent-chat`, `database`. The answer says where the pane was drawn, which `panel list` says only of the built-in panels.

- `pane` — The plugin's id, or `<plugin id>/<pane id>`.

- `--show` — Show it, building the plugin's own state the first time.
- `--hide` — Put it away.
- `--side <side>` — Dock it to left, right, top or bottom.

```sh
unluminous-cli plugins pane agent-tasks/board --show
unluminous-cli plugins pane designer --show
unluminous-cli plugins pane agent-tasks/board --side bottom
```

### plugins tab

```
unluminous-cli plugins tab <tab> [--open] [--close]
```

Open or close a plugin's own tab in the editing area: a tab with no file behind it.

- `tab` — The tab, as `<plugin id>/<tab id>` — `agent-tasks/board`.

- `--open` — Open it, or show it if it is already open.
- `--close` — Close it.

```sh
unluminous-cli plugins tab agent-tasks/board --open
```

### plugins run

```
unluminous-cli plugins run <id> <command> [arguments]
```

Run one of a plugin's own commands, down the same path its menu entry and its buttons take. `plugins show` lists them.

- `id` — The plugin's id.
- `command` — The command, as `plugins show` lists it.
- `arguments` (optional) — The rest of the line, handed to the command as it stands. Everything after it on the line belongs to it.

```sh
unluminous-cli plugins run agent-tasks board --json
unluminous-cli plugins run agent-tasks new-task Rewrite the importer
unluminous-cli plugins run agent-tasks start task-27
unluminous-cli plugins run database tables public --json
unluminous-cli plugins run database query select count(*) from member
unluminous-cli plugins run database new-table public.shelf id:integer:pk title:text:notnull
unluminous-cli plugins run database set 1 title Kind of Green
unluminous-cli plugins run database submit
unluminous-cli plugins run designer open Landing page
```

### plugins view

```
unluminous-cli plugins view <id>
```

What a plugin's pane holds, as data rather than pixels: for Agent-Tasks the sprint, the four lanes, their counts and their cards. A screenshot cannot answer how many tickets are in progress; this can.

- `id` — The plugin's id.

```sh
unluminous-cli plugins view agent-tasks --json
```

## git — status, changed files and the Git menu

Use this tool first when asked for git status, uncommitted work, changed files or a diff in the open project; do not begin by running git in a shell. Call `status` for the branch and exact staged, unstaged and untracked file list, then `diff` for the text of what changed, one file or all of them. `action` with `name: show-diff` opens a diff in the window for the person to read. These still run the machine's real git with its credential helper, SSH agent, configuration and hooks, on a thread; `wait` holds the answer open.

### git status

```
unluminous-cli git status
```

What the machine's real git says about the project: the branch, whether a merge or rebase is unfinished, and what the last command returned, using the same credentials, SSH agent, configuration and hooks as the terminal. Git is read again when this is asked, so a branch switched or a file changed in a terminal a moment ago is in the answer.

```sh
unluminous-cli git status --json
```

### git diff

```
unluminous-cli git diff [path] [--staged]
```

The unified diff of the project's uncommitted changes, or of one file, as text: what changed, line by line. Runs the machine's real git in the window's project folder.

- `path` (optional) — One file. Every changed file when it is left out.

- `--staged` — What is staged for the next commit rather than what is not.

```sh
unluminous-cli git diff src/shapes.rs
unluminous-cli git diff --staged
```

Answered by the CLI itself; no Unluminous needs to be running.

### git actions

```
unluminous-cli git actions
```

Everything on the Git menu, by the name `git action` takes.

```sh
unluminous-cli git actions --json
```

### git action

```
unluminous-cli git action <name> [--path <path>] [--wait <milliseconds>]
```

Run one of the entries on the Git menu. Git runs on a thread, so the answer says it was asked for, and --wait holds on for what came back.

- `name` — The entry, such as commit, push, pull, fetch, branches or annotate.

- `--path <path>` — The file it is about. The file that is showing when it is left out.
- `--wait <milliseconds>` — Wait up to this long for git to answer before returning.

```sh
unluminous-cli git action fetch --wait 20000
unluminous-cli git action annotate
unluminous-cli git action show-history --path README.md
```

### git branches

```
unluminous-cli git branches
```

The branches of the project, saying which one is checked out and which live on a remote. This is what the branch button in the title bar lists, read from the status git already reported rather than by running a git command.

```sh
unluminous-cli git branches --json
```

### git switch

```
unluminous-cli git switch <branch> [--wait <milliseconds>]
```

Move to a branch that already exists, which is what choosing one from the title bar's branch button does. It goes through the machine's real git on a thread, so uncommitted work that would be overwritten stops it with git's own message rather than being discarded; `git action new-branch` is how a branch is started.

- `branch` — The branch to move to, as `git branches` names it.

- `--wait <milliseconds>` — Wait up to this long for git to answer before returning.

```sh
unluminous-cli git switch main --wait 20000
```

## action — every menu entry there is

The escape hatch, and the guarantee: every entry on every menu has a name here, and the list is built by walking the real menus, so a menu entry added to Unluminous tomorrow can be run from the command line tomorrow.

### action list

```
unluminous-cli action list [--menu <name>]
```

Every entry on every menu, with the name `action run` takes, the menu it is on, its keyboard shortcut and whether it can be used just now. A new menu entry appears here without anybody adding it. Ask for one menu with --menu and the answer is only that menu.

- `--menu <name>` — Only the entries on this menu, by the name it is shown under; submenus name their own rows. Several, comma-separated, for more than one. Every menu when it is left out.

```sh
unluminous-cli action list --json
unluminous-cli action list --menu view --json
```

### action find

```
unluminous-cli action find [text] [--limit <number>]
```

Menu entries whose wording matches some text, best first - the Find Action palette's own list as data. Use it rather than reading all of `action list` when you roughly know the name: the letters match as a subsequence, so `tln` finds Toggle Line Numbers, and the menu counts, so `git commit` finds Commit.

- `text` (optional) — What to look for. Every entry, in menu order, when it is left out. Everything after it on the line belongs to it.

- `--limit <number>` — Print at most this many rows. 20 when it is left out, and 0 means all of them.

```sh
unluminous-cli action find line numbers --json
unluminous-cli action find comment --json
```

### action run

```
unluminous-cli action run <name> [--path <path>]
```

Run a menu entry by name. This is the way to reach something with no command of its own; the entries that would open a file chooser are refused, and the answer says which command to use instead.

- `name` — The entry, as `action list` gives it, such as toggle-line-numbers.

- `--path <path>` — The file or folder the entry is about, for the ones that take one.

```sh
unluminous-cli action run toggle-line-numbers
unluminous-cli action run about
```

## project — the folder this window is showing

A window holds one or more projects, a project tab each, switched by the pills at the top left. Each project tab is the whole window for its project: its own files, explorer, terminals, Agent Chat, Agent Tasks and realm. `project tab-open <folder>` opens another project in a new tab of this window, `project tabs` lists them, and `project tab-show` and `project tab-close` switch and close them. Each tab answers on a port of its own, which `--instance` takes, and a process id names the tab the window is showing. `unluminous-cli launch <folder>` starts a second window instead; `project open` changes the folder this tab is showing.

### project open

```
unluminous-cli project open <folder>
```

Show another folder in this window. What was open in the project being left is written down first.

- `folder` — The folder to show.

```sh
unluminous-cli project open C:\jason\dev\unluminous
```

### project recent

```
unluminous-cli project recent
```

The projects that have been open, newest first.

```sh
unluminous-cli project recent --json
```

### project tabs

```
unluminous-cli project tabs
```

The window's project tabs: each one's number, folder and port, and which one is showing. Each tab is a whole project with its own files, terminals, Agent Chat and Agent Tasks.

```sh
unluminous-cli project tabs --json
```

### project tab-open

```
unluminous-cli project tab-open <folder> [--again]
```

Open a folder as a new project tab of this window and show it, or show the tab that already has it. The tab is the whole window for that project, as a second window would be. `--again` opens a second tab on a folder that is already open, which is what choosing an open project from the tabs' + list does.

- `folder` — The project folder to open.

- `--again` — Open another tab on the folder even when a tab already has it.

```sh
unluminous-cli project tab-open C:\jason\dev\inillucent
```

### project tab-show

```
unluminous-cli project tab-show <tab>
```

Show one of the window's project tabs, named by its number from `project tabs` or by part of its folder.

- `tab` — The tab's number, counted from 0, or part of its folder's path.

```sh
unluminous-cli project tab-show 1
unluminous-cli project tab-show inillucent
```

### project tab-close

```
unluminous-cli project tab-close [tab]
```

Close one of the window's project tabs, the one showing when none is named. What was open in it is written down first and its terminals and programs are stopped. The window's only tab is not closed; `quit` closes the window.

- `tab` (optional) — The tab's number, counted from 0, or part of its folder's path.

```sh
unluminous-cli project tab-close 2
```

## mcp — the server an AI agent drives Unluminous through

The Model Context Protocol server, which is how an AI agent discovers and drives Unluminous without being handed a document first. Its tools are generated from this same catalog, so a command added to Unluminous is a tool the day it is added.

### mcp serve

```
unluminous-cli mcp serve [--transport <stdio|http>] [--port <number>] [--tools <grouped|every>] [--areas <list>] [--instance <which>]
```

Run the Model Context Protocol server, which is how an AI agent drives Unluminous. Over stdin and stdout by default, which is what an agent that launches it wants; over HTTP with `--transport http`.

- `--transport <stdio|http>` — How the client talks to it. `stdio` by default.
- `--port <number>` — Which port to listen on, for `--transport http`. 7345 by default.
- `--tools <grouped|every>` — One tool per area, or one tool per command. `grouped` by default.
- `--areas <list>` — Offer only these areas' tools, separated by commas, such as `search`. All of them by default.
- `--instance <which>` — Which running Unluminous to drive, when several are running.

```sh
unluminous-cli mcp serve
unluminous-cli mcp serve --transport http --port 7345
unluminous-cli mcp serve --areas search
```

Answered by the CLI itself; no Unluminous needs to be running.

### mcp status

```
unluminous-cli mcp status
```

What this Unluminous is doing about MCP: whether it is serving over HTTP, on which port, in which tool shape, how many tools that is, and where an agent's configuration should point.

```sh
unluminous-cli mcp status --json
```

### mcp install

```
unluminous-cli mcp install <claude|codex|opencode|pi|both|all> [--transport <stdio|http>] [--port <number>] [--scope <user|project>] [--name <name>] [--remove]
```

Write Unluminous's MCP server into an agent's own configuration, so it is there next time the agent starts.

- `client` — `claude`, `codex`, `opencode`, `pi`, `both` (Claude Code and Codex) or `all`.

- `--transport <stdio|http>` — Which way the agent should talk to it. `stdio` by default, which needs no port.
- `--port <number>` — The port to point at, for `--transport http`.
- `--scope <user|project>` — `user` for every project, `project` for this folder only. `user` by default.
- `--name <name>` — What the server is called in the agent's configuration. `unluminous` by default.
- `--remove` — Take it out again rather than putting it in.

```sh
unluminous-cli mcp install all
unluminous-cli mcp install opencode
unluminous-cli mcp install claude --scope project
```

Answered by the CLI itself; no Unluminous needs to be running.

### mcp config

```
unluminous-cli mcp config [claude|codex|opencode|pi] [--transport <stdio|http>] [--port <number>] [--name <name>]
```

Print the configuration to paste into an agent that has no button of its own: the JSON an `mcpServers` block wants, the TOML Codex wants, the `mcp` entry OpenCode wants, and the `mcpServers` block Pi wants.

- `client` (optional) — `claude`, `codex`, `opencode` or `pi`. All of them when it is left out.

- `--transport <stdio|http>` — Which way to describe. `stdio` by default.
- `--port <number>` — The port to name, for `--transport http`.
- `--name <name>` — What to call the server. `unluminous` by default.

```sh
unluminous-cli mcp config
unluminous-cli mcp config codex --transport http
```

Answered by the CLI itself; no Unluminous needs to be running.

### mcp tools

```
unluminous-cli mcp tools [--tools <grouped|every>] [--areas <list>] [--count]
```

The tools the MCP server offers, exactly as it would answer `tools/list`. This is how to see what an agent will be given, and how the cost of the two shapes is compared. With --areas it says what equipping an agent with only some of the catalog would cost, which is the number `mcp serve --areas` is chosen against.

- `--tools <grouped|every>` — Which shape to print. `grouped` by default.
- `--areas <list>` — Only the areas named, separated by commas. All of them when it is left out.
- `--count` — Print how many tools and how large the list is, rather than the list.

```sh
unluminous-cli mcp tools --json
unluminous-cli mcp tools --tools every --count
unluminous-cli mcp tools --count --areas editor,git
```

Answered by the CLI itself; no Unluminous needs to be running.

## search — the code index: find text, definitions, uses and files without ripgrep

Use this instead of Grep, Glob, grep in a shell, and reading whole files. `find` gives the lines ripgrep would, grouped by file within a token budget; one identifier gets its definitions first. `def` and `refs` find where a name is defined and used. `fragment path:line` shows just the function around a line, so read that rather than the file; `outline` lists a file's definitions with their line ranges, and a Read of more than that should take an offset and a limit from them. Small answers already include the code around the hit. `files` finds a file by name or glob. Kept current as files change.

### search find

```
unluminous-cli search find <query> [--mode <auto|literal|regex|symbol|semantic>] [--path <path>] [--glob <glob>] [--type <name>] [--ignore-case] [--budget <tokens>] [--structured] [--root <folder>]
```

Search the code: the same lines ripgrep would print for a literal or a regex, already grouped by file and cut to a token budget, from an index kept current as files change.

- `query` — What to look for: text, a regex, a name, or a question in plain English such as `where do we retry a failed write`. Everything after it on the line belongs to it.

- `--mode <auto|literal|regex|symbol|semantic>` — How to read the query. `auto` by default: a regex when it has regex characters, a name's definitions and uses for one identifier, a question about meaning for a sentence, plain text otherwise.
- `--path <path>` — A folder or file inside the project to search, instead of all of it.
- `--glob <glob>` — Only files matching these globs, as the Grep tool takes them: `*.rs`, `!*.test.ts`, `src/**`.
- `--type <name>` — Only files of this ripgrep type, such as `rust`, `ts` or `py`.
- `--ignore-case` — Match regardless of case.
- `--budget <tokens>` — How much text to answer with, in tokens. 1500 by default; 0 for every line.
- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout to search. The git checkout above the working folder by default.

```sh
unluminous-cli search find resolveSkipToken
unluminous-cli search find "fn \w+_token" --mode regex --glob *.rs
unluminous-cli search find watchdog --ignore-case --path backend --json
```

### search def

```
unluminous-cli search def <name> [--limit <number>] [--path <path>] [--structured] [--root <folder>]
```

Where a name is defined: each definition's path, line and signature line, the likeliest first.

- `name` — The name: a function, type, constant or module.

- `--limit <number>` — How many definitions to list. 10 by default.
- `--path <path>` — Only definitions under this folder.
- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout to search. The git checkout above the working folder by default.

```sh
unluminous-cli search def resolveSkipToken
unluminous-cli search def Layout --path crates/unluminous-core --json
```

### search refs

```
unluminous-cli search refs <name> [--path <path>] [--glob <glob>] [--budget <tokens>] [--structured] [--root <folder>]
```

Every use of a name, grouped by file, the project's own source before tests and docs, and in each file the lines that define it first.

- `name` — The name.

- `--path <path>` — Only uses under this folder or in this file.
- `--glob <glob>` — Only files matching these globs.
- `--budget <tokens>` — How much text to answer with, in tokens. 1500 by default; 0 for every use.
- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout to search. The git checkout above the working folder by default.

```sh
unluminous-cli search refs resolveSkipToken
unluminous-cli search refs relayout --path crates --budget 0 --json
```

### search fragment

```
unluminous-cli search fragment <target> [--line <number>] [--context <lines>] [--structured] [--root <folder>]
```

The function or section around a line, with line numbers and the signatures that enclose it, so you can read it without reading the whole file.

- `target` — A file and a line, such as `src/layout.rs:386`.

- `--line <number>` — The line, when the target is a file alone.
- `--context <lines>` — Extra lines before and after it. None by default.
- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout. The git checkout above the working folder by default.

```sh
unluminous-cli search fragment crates/unluminous-core/src/layout.rs:386
unluminous-cli search fragment backend/src/main.ts --line 40 --context 5
```

### search outline

```
unluminous-cli search outline <path> [--structured] [--root <folder>]
```

A file's definitions, or a Markdown file's headings, one line each with their line ranges.

- `path` — The file.

- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout. The git checkout above the working folder by default.

```sh
unluminous-cli search outline crates/unluminous-core/src/layout.rs
unluminous-cli search outline README.md --json
```

### search files

```
unluminous-cli search files <query> [--limit <number>] [--path <folder>] [--structured] [--root <folder>]
```

Files whose path matches a name, a fragment of one, or a glob, best match first. Use it instead of Glob or find.

- `query` — A file name, part of one, or a glob such as `**/*.test.ts`. Everything after it on the line belongs to it.

- `--limit <number>` — How many to list. 20 by default.
- `--path <folder>` — Only files under this folder; a glob is matched relative to it, as the Glob tool's path is.
- `--structured` — Also answer with the fields behind the text, for a program rather than an agent.
- `--root <folder>` — The checkout to search. The git checkout above the working folder by default.

```sh
unluminous-cli search files layout.rs
unluminous-cli search files "*.test.ts" --limit 50
unluminous-cli search files "*.rs" --path crates/unluminous-core
```

### search status

```
unluminous-cli search status [--root <folder>]
```

Whether the index of this checkout is ready, how many files it holds, how much memory it uses, where its file is and which process hosts it.

- `--root <folder>` — The checkout. The git checkout above the working folder by default.

```sh
unluminous-cli search status
unluminous-cli search status --json
```

### search serve

```
unluminous-cli search serve [--root <folder>]
```

Run the index host for a checkout without a window. A search starts one on its own when none is running, so this is only needed to start it ahead of time.

- `--root <folder>` — The checkout. The git checkout above the working folder by default.

```sh
unluminous-cli search serve
unluminous-cli search serve --root C:/code/project
```


<!-- end generated reference -->
