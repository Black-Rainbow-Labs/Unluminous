# Changelog

What changed in each release of Unluminous, for somebody deciding whether to update.

Written by `tools/changelog.mjs` from the git history, and rewritten by `tools/release.ps1` and
`tools/release.sh` on every release, so it cannot fall behind. One line per ticket; the version
bumps the release script makes are left out, because they are the boundaries rather than the work.

## 1.42.0 — 2026-12-27

- The Tasks board is a crate of its own, unluminous-tasks-pane, which another application can hold (`task-3837`)
- Build the test boards and looks the way clippy asks (`task-3837`)
- Say how another workspace depends on the tasks pane, and close the gap in two sentences (`task-3837`)
- The player test waits for a file the engine still holds, and the gate's retry keeps a crate's features (`task-3837`)
- The lock file names unluminous-tasks-pane at 1.41.1 (`task-3837`)

## 1.41.1 — 2026-12-27

- Move the command channel, the parser and the MCP server into unluminous-control (`task-3835`)
- The lock file names unluminous-control at 1.41.0 (`task-3835`)

## 1.41.0 — 2026-12-27

- Move the pane types, the vello canvas and four small helpers into unluminous-shell, for the tasks and chat panes (`task-3837`)
- Move the browser into unluminous-webview, with ranged media from memory and a player page (`task-3836`)
- Drop an import the browser move left unused (`task-3836`)
- Move the chat pane into unluminous-chat-pane behind host traits, with an @ list and a scripted chat in the example (`task-3836`)
- Name the placeholder helper the way the style rule reads it (`task-3836`)
- Say the application's name in the four sentences the move had reworded (`task-3836`)

## 1.40.1 — 2026-12-27

- Move the window, theme, widgets, frame pieces, text renderer and test harness into unluminous-shell (`task-3834`)
- The shell pins the two patched crates, so a new workspace's lock file uses the patches (`task-3834`)

## 1.40.0 — 2026-12-19

- Rattle support: a rattle plugin for .rt files and an antt plugin for AnTT specs and proofs (`task-3624`)
- Accept the plugins page with Rattle and AnTT listed, and the Inillucent tree with the 58 capabilities inillucent 2.11.0 reports (`task-3624`)

## 1.39.0 — 2026-12-14

- A notebook's foldable blocks are read one code cell at a time, with the notebook's language, so a block never reaches past its cell. The notebook was read as one Python file by its .ipynb path, so a run of # lines went on through the next cell's # %% [markdown] marker and heading, and collapsing it hid the Markdown cell: its rendering and the outputs above it were drawn over the cell below. Test: a_block_that_can_be_collapsed_never_reaches_past_its_cell (`task-3317`)

## 1.38.0 — 2026-12-08

- The Tasks board on Windows. Set Up Unluminous's Start When I Sign In registers a scheduled task for the current user, with no administrator, that runs unluminous.exe --board-service, which keeps tasks-api.exe and pty-daemon.exe from beside it running with the launch agents' environment and its data in %LOCALAPPDATA%\Unluminous\board, never starts one whose port another board already holds, and ends them with itself through a job object; Restart ends and runs the task. Allow in Windows Firewall adds an inbound TCP 8196 rule for the private profile through one UAC prompt, on a thread, then connects to this computer's own home network address on 8196 and says what answered; the firewall state is read from the registry and netsh, on a thread, in the released binary only. Sign In opens tailscale-ipn.exe on Windows. The Windows installer ships tasks-api.exe and pty-daemon.exe built from agent-tasks-service, ends the board's task during an upgrade and starts it again, and ends and deletes it on uninstall; the macOS bundle built on Windows ships the board too. The This computer card of Set Up Unluminous's group switch had no layers of its own and drew no track on Windows; the Home network step's footer says Continue once the firewall allows the port. Windows pictures accepted for the setup dialog, the pair dialog, the phones page and the settings pages. rustfmt over task-3325's files. (`task-3331`)
- The board launcher starts neither program while another board holds the board's port, so this PC's Service Manager board keeps 8097 free; Restart waits for the old launcher to go before it runs the task again; board start and board restart say what they do on Windows (`task-3331`)
- The release gate: the guide step's refusal is boxed for clippy, the launch agents and the scheduled task are written through store::write_atomically, the design sync test module is allowed its fixture writes, and board start no longer names a switch it does not take (`task-3331`)
- The window suite: the catalogue walk drives every board command and the setup dialog's pair commands to a success against a scripted board; the Agent-Chat settings tests open the page by name, because the Tasks board row pushed its row below the foot of the list; Windows settings pictures accepted with the Tasks board row (`task-3331`)

## 1.37.0 — 2026-12-08

- Designs are no longer kept in the repository; .designs/ is ignored and the files are copied to the PC at C:\shared-drive\machine-drop\macbook-pro\task-3325 (`task-3325`)
- The Designer keeps its designs folder equal to the designs the Tasks board keeps: services/designer/board_sync.rs copies whatever changed between the folder and the board every five seconds on a thread of its own, with the board's three hash rule; the board is the one Agent-Tasks reads; tasks-client moves to unluminous-mobile 923361b for the design record calls; .designs/realm-whiteboard.html is no longer tracked (it is on the board and in the PC drop for task-3326); tests against a real tasks-api (`task-3326`)
- Phone setup on desktop. Set Up Unluminous has a Phone and tablet group (Tasks board, Your account, Home network, Away from home with Tailscale, an internet address or home only, Pair a phone), Settings > Tasks board has the board, accounts with Change Password and Add an Account, sessions with Revoke, and the away from home routes; Pair a Phone opens the group first when no board answers or it has no account. Pair a Phone leads with whether a phone will work at home only or at home and away, names the routes Home Wi-Fi, Tailscale and Internet with addresses under Details, shows the phone's own test after Confirm with Fix Tailscale, has a Tailscale checklist for this computer, and opens at the card a phone asks for through the board. Settings > Phones shows each phone's routes. The macOS installer ships tasks-api and pty-daemon. Every control has a board or pair command; tests (`task-3325`)
- Cargo fmt over the task-3325 and task-3326 files, which the release refused as unformatted (`task-3330`)
- Pair_guide_button returns its refusal boxed, which clippy's result_large_err asks for and the release gate refused without (`task-3330`)
- The launch agent files are written through store::write_atomically, the board sync tests are on the list of files allowed std::fs::write, and the plist test reads the database path with the platform's separator, so all three pass on Windows (`task-3330`)
- The window suite passes on Windows after task-3325 and task-3326 (`task-3330`)

## 1.36.7 — 2026-12-07

- On agent-tasks-service's board an Umbra ticket is a terminal ticket: the Chat and Terminal tabs, the Terminal tab is the service's relay, Start Work and Resume go to the service, and the Chat tab reads the service's conversation (`task-3311`)

## 1.36.6 — 2026-12-07

- To Side Pane for an Umbra ticket follows the board's conversation in a tab; the chat's settings and history open over a ticket's tab, and the history card fills the pane (`task-3297`)

## 1.36.5 — 2026-12-07

- Chat tabs scroll, settings and history left of the tabs, history card, pickable tool cards, file addresses in browser tabs (`task-3297`)
- An ACP endpoint such as Umbra can be a ticket's agent, worked as turns of a chat the board owns; the history hangs from the clock left of the chat tabs (`task-3297`)
- Clippy (`task-3297`)
- The glass chat and the docking pictures show the new chat header (`task-3297`)

## 1.36.4 — 2026-12-05

- A narrow notebook toolbar leaves buttons off in order and keeps the kernel picker; the cell's buttons stay inside the cell (`task-3245`)

## 1.36.3 — 2026-12-05

- Agent Chat tabs in the pane header, no spinner after a restart, notebook chrome in the window's style (`task-3245`)
- Pictures of the chat pane with its tabs in the header, and the docking test presses the header's empty part (`task-3245`)
- Rustfmt (`task-3245`)

## 1.36.2 — 2026-12-04

- The update tests cannot hang or leave their addresses behind (`task-3238`)

## 1.36.1 — 2026-12-04

- Lean notebooks on Windows: the REPL finds Lean's DLLs, a missing one fails the cell, and elan installs from a PowerShell 7 window (`task-3224`)
- The Lean error test prints the cell's events and the kernel's stderr when it has no error output (`task-3224`)
- The Lean error test's message uses an escape for its line break (`task-3224`)

## 1.36.0 — 2026-12-04

- Lean 4 support: a .lean language plugin with lake serve completion, and Lean notebooks on a kernel Unluminous installs round the Lean REPL (`task-3224`)
- Accept the Windows File menu pictures with New Lean Notebook (`task-3224`)
- Agent Chat tabs, Send to Realm, pictures and dictation in a ticket's chat, selectable component text, wider bubbles, the tab close cross (`task-3233`)
- Accept the Windows Agent Chat pictures with the tab strip and the wider question bubble (task-3237) (`task-3233`)

## 1.35.8 — 2026-12-04

- A live test that Umbra titles a session started from Unluminous with the person's words (`task-3166`)
- Telemetry contract v2 (app, platform, format, schema, errors, feature_error, breadcrumb, install_age) (`task-3116`)
- The failed reply counter goes above the test module (`task-3116`)
- The window test checks the cargo rule only where cargo started the binary (`task-3116`)

## 1.35.7 — 2026-12-02

- An AI endpoint's fields keep what is typed while they have the keyboard, and an ACP agent's first prompt sends Unluminous's instructions and the person's words as two text blocks (`task-3166`)

## 1.35.6 — 2026-12-02

- A permission question asked before the message ends with tool_use is kept, and a turn waiting on a tool with nothing to answer says so (`task-3153`)
- A microphone sending only silence stops dictation after 2 s, names the device and the closed lid, and offers the other inputs; a closed lid passes the built in microphone over (`task-3153`)
- A refused mode says which tools now ask and offers mcp__unluminous as an allow rule; plugins can raise an offer whose button runs one of their commands (`task-3153`)
- A card waiting on a permission menu says Approval needed with Allow, Always and Deny; choice and a reply comment take allow, always and deny (`task-3153`)
- A ticket's refused --dangerously-skip-permissions is read from its transcript, said on the ticket with the allow rule offered, and later Claude tickets ask for acceptEdits (`task-3153`)
- The rules this ticket left, and three plugin verb descriptions without a run of spaces in them (`task-3153`)
- Cargo fmt (`task-3153`)
- The allow rule is written atomically (`task-3153`)

## 1.35.5 — 2026-12-01

- Board statuses chosen in a Settings view, Wait and GitHub off by default, pictures pasted and dropped into tickets, a waiting permission prompt that is seen, Close Other Tabs (`task-3135`)
- The epic strip moves above the grid when the header has no room for it, and the Windows pictures for the board's Settings view and the tab menu's close entries (`task-3135`)

## 1.35.4 — 2026-12-01

- The explorer follows symbolic links (GitHub issue 6) (`task-3107`)

## 1.35.3 — 2026-12-01

- The login shell probe cannot hang or stop its caller, launch detaches, a quiet turn says so (`task-3105`)

## 1.35.2 — 2026-11-27

- The Mac label goes in front of the card's title, since the key was cut to 'task-2934 · M…' (`task-2932`)
- Format the card title line (`task-2932`)

## 1.35.1 — 2026-11-27

- A card for a ticket the board runs on the Mac says so (`task-2932`)

## 1.35.0 — 2026-11-26

- Agent-Tasks has the Wait and GitHub lanes the web board has (`task-2932`)
- The board pictures with six lanes, and the command line test reads six (`task-2932`)

## 1.34.2 — 2026-11-26

- Agent-Tasks opens with no board when its board cannot be opened, and a failed provider is opened again (`task-2930`)

## 1.34.1 — 2026-11-26

- Tasks-client pinned to the commit that names its TLS provider, so signing Agent-Tasks in to https://tasks.jasonmcaffee.com no longer closes the window with a ureq panic ('provider is Rustls but feature is not enabled') (`task-2927`)

## 1.34.0 — 2026-11-26

- Agent-Tasks reads the PC board from any computer, as cards, a ticket in full when it is opened (`task-2879`)
- The release gate passes on Windows: both boards boxed, the commands' helpers before their tests, and the QR fixture read without CRLF (`task-2879`)
- The QR fixture test strips CRLF with an escape, not a literal line break (`task-2879`)
- Windows baselines for the pairing dialog, the Phones page and the settings pages the Phones entry moved (`task-2879`)

## 1.33.0 — 2026-11-25

- No ticketed work; a rebuild of the version before it.

## 1.32.0 — 2026-11-23

- Follow a Designer design from the phone and the web (`task-19`)
- TDD for the phone Design tab without desktop Unluminous: the board runs the design agent, a chat like Agent-Chat, images (`task-26`)
- The TDD says the Designer verbs for phone requests are on main since task-19 (`task-26`)
- TDD for pairing the phone app with desktop Unluminous by QR code, with Tailscale setup and connection tests (`task-29`)
- Pair a phone from desktop Unluminous: the Pair a Phone dialog (QR code, typed code, connections with a test of each, Tailscale steps, confirm and reject), the Phones settings page, Unluminous -> Pair a Phone..., and the pair commands, all as a view of the Tasks board's pairing routes (`task-30`)
- Closing the Pair a Phone dialog deletes every offer that was not confirmed, so a renewal racing the close cannot leave the new offer alive on the board; cargo fmt on the files the pairing change touched (`task-30`)

## 1.31.4 — 2026-11-19

- Find in the Markdown preview and in web pages, Copy on a page, one link menu everywhere, macOS clicks and keys over a page reach what is drawn over it, the page's colour round a popup, and a preview shown alone built once rather than every frame (`task-2786`)
- Browser find and browser hit summaries cut to one sentence, and the grouped MCP ceiling moved to 50,000 tokens (`task-2786`)
- The Windows window suite at the task-2786 commits (`task-2786`)

## 1.31.3 — 2026-11-17

- The release deletes its releases/ copy once every destination has it, and prunes the site's downloads (`task-2721`)
- The site publish prunes the downloads itself; -WhatIf prints the prune's dry run (`task-2721`)

## 1.31.2 — 2026-11-17

- Say when Claude Code refuses bypassPermissions, and use acceptEdits after (`task-2737`)
- Let the bypass test write its scripted agent (`task-2737`)

## 1.31.1 — 2026-11-17

- Update an Unluminous installed by a company portal on macOS (`task-2730`)

## 1.31.0 — 2026-11-11

- Paste a picture into Markdown, Start Work on a new ticket, sequence bands that hold their notes (`task-2634`)
- Write a pasted picture through write_atomically, and a clippy fix in block_reach (`task-2634`)
- Drive editor paste-picture both ways, and accept the new ticket and ZenUML pictures (`task-2634`)

## 1.30.0 — 2026-11-11

- A strength for the window and terminal shaders (70% by default), the pointer bent through the crt and retro curve, and the window's rounded corners kept under a shader (`task-2622`)
- Accept the Windows picture of the Terminal page's Shader card with its new Strength row (`task-2622`)

## 1.29.0 — 2026-11-10

- Termoil's shaders and cursor effects over the whole window, and terminals that keep their own when asked (`task-2612`)
- The help of task-2612's five settings rows in the settings list test, and the Windows picture of the Terminal page's longer Shader help (`task-2615`)

## 1.28.1 — 2026-11-10

- Termoil's own keys on macOS, Terminal Appearance with cursor effects, a shader kept off modals, and the Designer's maximize, divider and notes toggle (`task-2601`)
- A chord holding Cmd and Control matches on macOS, so Termoil's Cmd+Ctrl+Z and Cmd+Ctrl+arrows work (`task-2601`)
- Commit this repository's canvas as it was left, and the realm whiteboard design (`task-2603`)
- Two clippy faults task-2601 left, a collapsible if and a cast to the same type (`task-2603`)
- Accept the Windows pictures of task-2601's Designer toolbar and Terminal page, and scroll to the Shell card before typing into it (`task-2603`)

## 1.28.0 — 2026-11-10

- Termoil's panes, keys, palette and themes in every terminal grid (`task-2597`)
- Rustfmt (`task-2597`)
- Terminal.theme in the settings name list, and a boxed refusal for clippy (`task-2597`)
- Drive the new terminal commands both ways, and the Terminal settings page with its Theme card (`task-2597`)
- Termoil's 22 shaders over every terminal (`task-2597`)

## 1.27.3 — 2026-11-09

- One paste from the macOS menu bar attaches the clipboard picture once (`task-2592`)

## 1.27.2 — 2026-11-08

- Opening the skill view writes the shipped skill without calling it a save, and the settings card fits its sentence (`task-2556`)

## 1.27.1 — 2026-11-08

- The supervisor skill is edited in the window's own editor, and the supervisor button moves to the left (`task-2556`)
- Leave the modal's tab out of what a project remembers, and two clippy fixes (`task-2556`)
- Accept the board pictures with the supervisor button at the left of the header (`task-2556`)

## 1.27.0 — 2026-11-08

- The supervisor follows a skill file edited in its modal, and runs on a model of its own (`task-2556`)
- A shorter supervisor description, under the MCP schema ceiling, and two clippy fixes (`task-2556`)

## 1.26.4 — 2026-11-07

- The project dropdown ends above the window's bottom edge, so the create row stays in view (`task-2529`)

## 1.26.3 — 2026-11-07

- Create a project from the project tabs plus, and stop ends the tool spinner (`task-2529`)
- Cargo fmt (`task-2529`)

## 1.26.2 — 2026-11-06

- Every Unluminous release builds against the newest Termoil (`task-2524`)
- Take the newest Termoil by moving only its lock entries (`task-2524`)
- Release.ps1 names tools/take-newest-termoil.mjs with a forward slash (`task-2524`)

## 1.26.1 — 2026-11-05

- Page spell check accepts places, brands and recent words (`task-2517`)
- Format the spelling tests (`task-2517`)
- Accept the kitchen sink page with one spelling error counted, not two (`task-2517`)
- The macOS zip's Unix modes are written by walking the central directory (`task-2517`)
- A release writes the workspace versions into Cargo.lock itself (`task-2517`)

## 1.26.0 — 2026-11-05

- Draw table, PivotTable and slicer styles as Excel does, and four Excel differences the Excel video found (`task-2513`)
- The slicer's colors are named in excel_ink, as the closed palette asks (`task-2513`)
- Accept the workbook picture with its table drawn in TableStyleMedium2 (`task-2513`)

## 1.25.0 — 2026-11-05

- American English spelling in CLAUDE.md (`task-2510`)
- The terminal draws what Termoil's emulator knows about each cell (`task-2514`)
- Dots and dashes on whole pixels in one mesh, links in every terminal read answer, the new pictures (`task-2514`)
- The release gate's rules: Rust 1.85, tooltips at the hint size, untinted textures named (`task-2514`)
- The Skills page picture waits for the explorer to show the folder the install made (`task-2514`)

## 1.24.0 — 2026-11-03

- Every terminal runs on Termoil instead of alacritty_terminal (`task-2489`)
- CLAUDE.md says every terminal runs on Termoil, and drops what described alacritty's internals (`task-2489`)
- The wheel scrolls a full screen program as it did, and Ctrl+- still sends 0x1f (`task-2489`)
- Take Termoil 9b995ae, where a missing program reads os error 2 again (`task-2489`)
- Inillucent 2.10 builds the trigram tokenizer, so the unsupported example is an UPDATE of a subquery (`task-2489`)
- Rustfmt the Inillucent test (`task-2489`)

## 1.23.0 — 2026-10-29

- Dot folders in the explorer, a top bar in any order, zoomed search wells, skills that fetch whole, a remembered view mode, and a second tab on one project (`task-2405`)
- Window tests for a top bar shortcut carried into place and the remembered view mode (`task-2405`)
- A test of its own for the dot folders, and a type for a fetched file, for clippy (`task-2405`)
- The top bar keeps the spacing it has always had between its shortcuts (`task-2405`)
- Tests keep their settings under .unluminous, follow the dot folder rule, list the two new settings, and accept the redrawn Skills, Designer and chip pictures (`task-2405`)

## 1.22.2 — 2026-10-29

- A crowded rail closes up, and its two groups never draw over each other (`task-2404`)
- A crowded rail ends its top group with More shortcuts, whose menu opens the buttons there was no room for (`task-2404`)
- Name the type of a button the rail had no room for, for clippy (`task-2404`)

## 1.22.1 — 2026-10-29

- Gallery cards are raised toggles, Move to the other bar, and shortcuts are dragged between the bars (`task-2404`)
- Rustfmt (`task-2404`)

## 1.22.0 — 2026-10-29

- Pin and unpin shortcuts on the side bar and the top bar (`task-2404`)
- Shortcut action names are lower case and hyphenated, and the tick uses the on-accent ink (`task-2404`)
- Drive window shortcuts, pin and unpin both ways, and list the four settings' help (`task-2404`)

## 1.21.3 — 2026-10-29

- Work in progress, paused for a reboot (`task-2402`)
- Window tests for the New menu's pictures and a skill's Calls row; show reports the skills a skill calls (`task-2402`)
- Rustfmt (`task-2402`)
- Accept the pictures with the redrawn Skills mark, the Page icon and the New menu's pictures (`task-2402`)
- The chat history test sets its ages clear of a minute boundary, so a second between its clock and the window's cannot change them (`task-2402`)

## 1.21.2 — 2026-10-29

- The Skills pane opens at once and a graphics error no longer closes the window (`task-2401`)

## 1.21.1 — 2026-10-29

- Skills found on the machine and the person's own are cards like the catalogue's, with the stand in picture where a skill has none, and a skill's page shows the stand in as its banner (`task-2396`)

## 1.21.0 — 2026-10-28

- The Skills Manager, agent skills for every coding agent (`task-2396`)
- The Skills Manager keeps the palette and the write rules, counts as a fifth pane, and its stand in glow has no steps (`task-2396`)
- Accept the pictures with the Skills Manager's rail button and Settings page (`task-2396`)
- A skill's page lists the agents on this machine with one Project or Global switch and one Install button each; View / Edit opens the SKILL.md; Reveal and the trash are round icon buttons; cards keep their whole shadow and show GitHub stars (`task-2396`)
- The catalogue's pictures come first and a skill with none is a row; New Skill asks for a name and opens the SKILL.md beside its preview; no agent discs on the cards; three lines of summary (`task-2396`)
- 75 most used skills with GitHub stars and summaries that say why each helps; a value written under an empty frontmatter key is read (`task-2396`)
- The skills layer keeps its rux state in step with the theme (`task-2396`)

## 1.20.2 — 2026-10-28

- One menu frame everywhere, workbook flyouts open beside their row, plugin entries only while they apply, Word is Page, pane headers line up with an x to close, and more types under New (`task-2397`)
- The every action walk makes a Page document and a workbook from the explorer's New menu (`task-2397`)
- Accept the pictures for the taller headers and the shared menu card; the chat selection tests start below the chat's own buttons (`task-2397`)

## 1.20.1 — 2026-10-28

- The conversation ends above the approval card, a long path shows its end, and a ticket's menu comment carries what the menu is about (`task-2392`)

## 1.20.0 — 2026-10-28

- Agent modes and arguments for every endpoint, asking the person before an agent acts, terminal copy and paste from the Edit menu, double click anywhere in a field (`task-2392`)
- A settings card draws only what can be seen, so a long AI Configuration card fits a texture; the resume tests ask nobody; CLAUDE.md records the rules (`task-2392`)
- The six endpoint case is a dropdown in Chat settings, with its own test; settings pages draw their tall cards again; the Mode row carries the gear mark (`task-2392`)

## 1.19.1 — 2026-10-28

- Publish-open-source deletes its temporary mirror; agents delete retired worktree evidence after a day (`task-2391`)

## 1.19.0 — 2026-10-27

- Plugins for the file types engineers open every day (`task-2384`)
- Name the test case type so clippy accepts it (`task-2384`)
- The plugins page says which file names a plugin claims, before its extensions (`task-2384`)

## 1.18.1 — 2026-10-27

- Word fixes for bullets, Cmd shortcuts on a Mac, the cursor and the right click menu (`task-2383`)

## 1.18.0 — 2026-10-27

- A drag while typing a formula points at the whole range, as Excel's Point mode does (`task-2382`)
- The Excel conveniences a fluent Excel user reaches for (`task-2382`)
- The spreadsheet tab is drawn in the window's design (`task-2382`)
- CLAUDE.md says what the workbook design and Point mode left (`task-2382`)

## 1.17.4 — 2026-10-27

- A workbook in Unluminous looks the way Excel draws it (`task-2378`)
- Excel's chart and filter button colours are named in excel_ink; data bars fade to the paper they are on (`task-2378`)
- Accept the spreadsheet pictures with text at its true size, the workbook's face in the cell editor and gradient data bars (`task-2378`)

## 1.17.3 — 2026-10-26

- Word documents edited from the command line look the way Word makes them (`task-2377`)
- A paragraph style takes the paragraph's own alignment off, in the agent test too (`task-2377`)
- Accept the Word pictures with headings in Calibri and the table where the empty line was (`task-2377`)

## 1.17.2 — 2026-10-26

- Spell check on non-breaking spaces, selecting past the fold, Shift+click, every chat text selectable (`task-2375`)

## 1.17.1 — 2026-10-26

- Register the nightly with pwsh's full path so Task Scheduler can start it (`task-2356`)
- Run dialog rename, copying selected words, double click by press, no frame waits on the login shell (`task-2374`)
- Input options are Copy (`task-2374`)

## 1.17.0 — 2026-10-26

- The oracle reads every corpus file in tests/oracle, so each family can add its own (`task-2360`)
- File fidelity: workbookProtection order, the whole sheet view, sortState, note visibility, ca/aca, readingOrder, pivotButton, the reference shifter for kept XML, refused array and table header edits, table formulas compute (`task-2360`)
- Oracle coverage cases for every implemented function with fewer than five, and the engine fixes they exposed (`task-2360`)
- Statistics lane work in progress (`task-2360`)
- Keep What If data tables, which were dropped on save (`task-2360`)
- The .ods reader and writer, the .json and XML Spreadsheet 2003 readers, the .html writer, and the Excel saved .ods fixtures (`task-2360`)
- Boxes of several fields, the repeat stack, Excel's missing keys, Show Formulas, headings, zeros, right to left, split panes, view kinds, Go To, calculation verbs, each sheet keeps its view (`task-2360`)
- Pivot engine: cache, table definition, calculation, show values as, layout, session operations; compared with Excel's cells (`task-2360`)
- Text byte functions, regular expressions, GROUPBY and PIVOTBY, INFO, ENCODEURL, FILTERXML, the functions that need Excel's service, the newer error kinds and the prefixes of unknown functions (`task-2360`)
- The status area's modes and chosen figures, Enter direction, AutoComplete, AutoCorrect, typed links, Alt+Down list, the plugin settings (`task-2360`)
- Read .xls (BIFF8) and .xlsb workbooks into the workbook model (`task-2360`)
- Merge the text, regex, grouping and offline names lane; keep ca on the future function's formula (`task-2360`)
- Protection model with Excel's SHA-512 password hashing, guards on every editing operation, named cell styles as structure, built in styles and theme data (`task-2360`)
- CSV, Unicode text and formatted text writers that match Excel's bytes, and the text format fixtures (`task-2360`)
- Keep the text fixtures byte for byte (`task-2360`)
- Store the text fixtures byte for byte (`task-2360`)
- FORECAST.ETS family, legacy statistics names, regression with collinear columns, oracle corpora for statistics, database, ets and legacy (`task-2360`)
- Insert Function and Function Arguments, Name Manager with paste and create from selection, the Formulas level (`task-2360`)
- Rustfmt after the merge (`task-2360`)
- Ods merges Excel reads, the tests for text formats and the live Excel check of ods files (`task-2360`)
- Threaded comments, note boxes, find and replace, go to special, tracing, error checking, evaluate formula, watch window (engine, before oracle calibration) (`task-2360`)
- Pivot parts read into the model and written from it, grouping, calculated fields and items, tests against Excel's XML and cells (`task-2360`)
- Function behaviour matches Excel on the audit probes, typed input reads as Excel reads it, and the corpus covers them (`task-2360`)
- Html carries Excel's value attributes, clippy and format (`task-2360`)
- COMPLEX, the 25 IM functions and the four Bessel functions, with 3,313 oracle cases (`task-2360`)
- Carry cells by their border (Ctrl copies, Shift inserts), the right drag menus, double clicks on the fill handle, a row edge and a cell border, AutoFit rows, verbs run once (`task-2360`)
- Iterative calculation, precision as displayed, and Session methods for the calculation settings, checked against workbooks Excel calculated (`task-2360`)
- Goal Seek with Excel's steps, data tables computed and created, Scenario Manager with the summary report, built in cell styles and themes (`task-2360`)
- The 31 bond, security and depreciation functions, checked against Excel (`task-2360`)
- Paste Special with every option, Paste Link, Insert Copied Cells, checked against Excel (`task-2360`)
- GETPIVOTDATA, round trip and refresh tests, sample Excel run (`task-2360`)
- Pivot tables follow edits around them; session tests (`task-2360`)
- Outline grouping, folding, levels, auto outline and subtotal in the engine, and the x14 conditional format model (`task-2360`)
- Conditional formats, filters, protection and tables in the binary readers, and Excel's reading of every corpus formula as a test (`task-2360`)
- Binary readers keep notes and drawings through Save As xlsx, formula token tests, legacy_save_as round trip (`task-2360`)
- Page setup model, paginator checked against Excel, undoable page setup edits (`task-2360`)
- Protection tests and fixtures against Excel, styles and themes tests and fixtures, structure lock, tidy summary report (`task-2360`)
- AutoFill with every option, the Series dialog, fill across sheets, Flash Fill, paste from text and HTML, checked against Excel (`task-2360`)
- The pending coverage cases join the oracle, and TOROW refuses a scan order that is not a logical (`task-2360`)
- Binary readers write external link parts and drop drawings that need form control or slicer parts (`task-2360`)
- Justify, Ctrl+drag, tests, API notes (`task-2360`)
- Pivot engine matches Excel for 410 of 411 built cases: value field names and number formats, number groups, mixed forms, GETPIVOTDATA edge cases (`task-2360`)
- Error cells make a cache field semi mixed (`task-2360`)
- The service functions answer what Excel answers without their services, with 90 oracle cases; a help consistency test over every verb (`task-2360`)
- A text file is saved in the encoding it was read in, as Excel keeps a file's format (`task-2360`)
- Conditional format evaluation against Excel, x14 rules read and written, rule management, outline docs (`task-2360`)
- Pivot hides the Values row like Excel, error cells stay inline, clippy clean, merge fixes (`task-2360`)
- JIS is an unknown name, as Excel 16 answers it (`task-2360`)
- Merge task-2360 into the outline lane, and keep the test helpers used (`task-2360`)
- The service answers sit above the tests (`task-2360`)
- Pivot refresh matches Excel (new items under a filter, page item position, years added by a refresh), GETPIVOTDATA reads text dates, refresh data from Excel (`task-2360`)
- Clippy (`task-2360`)
- Every function has five oracle cases, a test that now runs (`task-2360`)
- Data tools: sort levels, filters, Advanced Filter, Remove Duplicates, Text to Columns, Consolidate, table operations, with Excel oracle tests (`task-2360`)
- Feature workbook round trip and edit tests against Excel, with the scripts and expected dumps (`task-2360`)
- Calibrate review lane against Excel (search, special, errors, watch fixtures and fixes) (`task-2360`)
- Fit to pages estimate, manual breaks with fit, row heights by the point, unreadable break lists by count (`task-2360`)
- Clippy clone_on_copy in functions/mod.rs (`task-2360`)
- Chart model, reader and writer (work in progress) (`task-2360`)
- Feature tests pass against Excel: iteration keeps converged cells, page break spans, editAs anchors, note box placement, sparklines dropped with their row, pivot chart follows a renamed sheet (`task-2360`)
- The feature tests ask Excel only when FEATURES_EXCEL is set (`task-2360`)
- Objects lane work in progress: drawing model, tree, reader, writer, sparklines (`task-2360`)
- A note's box moves with its cell on an insert or delete, as Excel moves it (`task-2360`)
- Chart model, chartEx, drawing rebuild, Session chart methods, quick layouts (`task-2360`)
- Pictures, shapes and sparklines: Session methods, drawing sync, Excel checks (`task-2360`)
- Wire data tools, outline, rules, what if, protection, styles, themes and review as spreadsheet verbs (`task-2360`)
- Place in cell, sparkline scale measured against Excel, rich value parts (`task-2360`)
- Charts open in Excel for every type; tests and probes (`task-2360`)
- Spreadsheet menus, outline marks, trace arrows, error triangles, icon sets, data bars and keys for the data, review and what if features (`task-2360`)
- Sort levels popup, evaluate popup, scenario, watch and comments panes, notes at their box, calculated column button, Alt+Down filter menu (`task-2360`)
- Drawing and pointer helpers for objects and sparklines, API document, format and lint (`task-2360`)
- Plot module: series, trendlines, error bars, scales, newer chart statistics (`task-2360`)
- Drop the image of a deleted picture when the sheet has no drawing, format (`task-2360`)
- Clipboard, fill, page setup, print, pivot, slicer and file format verbs for the spreadsheet plugin (`task-2360`)
- Name the note box bounds type for clippy (`task-2360`)
- Chart painter for every type, plot function, regen probes (`task-2360`)
- Chart session tests, raw group lines (`task-2360`)
- Element formats, category filters, clippy (`task-2360`)
- Clipboard and fill popups, page layout level and print preview, PivotTable Fields pane, slicers, timelines and file format menus (`task-2360`)
- Plot and scenario tests, percent stacked axis (`task-2360`)
- Fidelity test for regenerated charts, chart sheet drawing (`task-2360`)
- Split the long chart builders and writers (`task-2360`)
- Smaller chart reader and writer functions (`task-2360`)
- Write chart caches (`task-2360`)
- Wire pictures, shapes, text boxes, kept objects and sparklines into the Spreadsheet plugin (`task-2360`)
- Scenarios compared with Excel, layouts with gap and overlap, secondary axes as Excel writes them (`task-2360`)
- Smaller painter functions (`task-2360`)
- Slicers and timelines in the engine, saved and read with the pivot selection (`task-2360`)
- Page layout view as sheets of paper, HTML read from the system clipboard (`task-2360`)
- Chart type refinement by series, auto titles, extended types test, shapes script (`task-2360`)
- CLAUDE.md states the 523 functions, and a test keeps that number true (`task-2360`)
- Clippy clean for the spreadsheet files (`task-2360`)
- The round 1 PRD says what round 2 built (`task-2360`)
- Page layout view keeps the cells editable, with the paper drawn round each page (`task-2360`)
- Charts lane formatting, clippy fix, API notes (`task-2360`)
- Record what the fit scale measurements in Aptos Narrow, Arial and Times show (`task-2360`)
- Record the scales Excel's PDFs show for the fit sheets (`task-2360`)
- Compare only the printed page count for the two 1 by 1 sheets whose break after the data Excel does not list (`task-2360`)
- Split long chart functions, chartEx data written through _xlchart defined names (`task-2360`)
- Axis scale and trendline labels calibrated to Excel, chartEx style parts, range layout rule (`task-2360`)
- Pareto and exploded types as Excel reads them, stock types by up down bars, smaller functions (`task-2360`)
- CLAUDE.md says what round 2 of the spreadsheet built and the rules it left (`task-2360`)
- Chart verbs, chart menus, chart drag and resize, chart sheets in the window (`task-2360`)
- Format the workspace (`task-2360`)
- Name Excel's sheet colours in one place, set the spreadsheet hints in their fields' font (`task-2360`)
- Drop an import the named colours left unused (`task-2360`)
- The workbook menu scrolls under its button, and the spreadsheet pictures show round 2 (`task-2360`)
- The Excel feature comparison leaves out the lowest and highest values Excel computes for a colour scale (`task-2360`)
- The sheet printout builds against the Word layout from main, which has footnotes, shapes, table edges and objects (`task-2360`)

## 1.16.4 — 2026-10-25

- Atrius 0.3.2, whose fence is no longer written into a project that is not a git repository (`task-2370`)

## 1.16.3 — 2026-10-25

- Word_live keeps one Word for the whole binary through inspect.ps1 -Serve (`task-2368`)
- Start-WordApp names its own Word by caption; docs and measurements (`task-2368`)

## 1.16.2 — 2026-10-25

- Cache FXC shaders as bytes in a vendored wgpu-hal, so threads sharing a device no longer free a cached ID3DBlob (`task-2369`)

## 1.16.1 — 2026-10-25

- The panel's rows wrap in a narrow panel instead of running past its edge (`task-2366`)

## 1.16.0 — 2026-10-25

- The Word tab drawn in the design system (`task-2366`)
- Word settings page in the Settings cards, palette rules kept, TDD brought in line with the build (`task-2366`)
- The ruler picture with its new tick colour (`task-2366`)

## 1.15.2 — 2026-10-25

- Work in progress, test isolation and runners (not yet built) (`task-2364`)
- Fixtures per binary, split long tests, renderer that waits, held commands answered by frames, dictation caret, walk drives what it counts (`task-2364`)
- Dependencies optimized in test builds, a held drawing clock, the shared folder writer fixed, a stand-in npm, the runner keeps a failed attempt's pictures and defaults to two binaries (`task-2364`)
- The design document's measurements and ranking, and the rules in CLAUDE.md (`task-2364`)
- A reloaded tab forgets its old layout (a crash in a split view), the renderer catches kittest's poll timeout panic, the runner records how a binary ended (`task-2364`)

## 1.15.1 — 2026-10-25

- The Word status area fits its strip: its words are sized to the strip, the view buttons and zoom are laid out first, and an item that does not fit the room left is left out rather than drawn over them (`task-2359`)
- The right click menu is sized as the window's menus are rather than by the document's font, its Synonyms are the word's most common meaning only, and Read Mode offers no formatting bubble (`task-2359`)
- The right click menu's accepted picture at its new size (`task-2359`)

## 1.15.0 — 2026-10-25

- Spreadsheet round 2 parity gap TDD (`task-2357`)
- The oracle compares every field Word reports, pagination is exact, Word required in the gate (`task-2359`)
- Round trip damage fixes, layout rules, and an oracle that has Aptos (`task-2359`)
- Text boxes, shapes and wrapping, hyphenation, balanced columns, page fields in the body, the field evaluator, tables of contents in Word's shape, captions, cross references and the field commands (`task-2359`)
- Field codes view, Insert Field, autocorrect as you type with its Proofing level, the custom table of contents level, Ctrl+Alt heading chords (`task-2359`)
- Fixtures rebuilt with Aptos, justified lines shrink their spaces, right tabs fit, picture lines, wrap polygons, the rich clipboard and paste options, editable notes and comments, links followed (`task-2359`)
- Pagination exact on every fixture: line spacing hangs into the bottom margin, three line paragraphs move whole, top and bottom pictures take their paragraph over, borders in row heights, widow lines in split rows, the separator's own height (`task-2359`)
- Word's find language with wildcards and formatting, Go To, F4, tables (select, merge, split, convert, sort, distribute, properties, styles, borders), style editing, review (tracked formatting, display modes, lock tracking, accessibility, inspector) (`task-2359`)
- List definitions and picture bullets, Word's list and table styles in the built in template with their numbering, an offline WordNet thesaurus, commentsExtended for new comments (`task-2359`)
- Pictures and shapes as objects (select, handles, move, resize, crop, wrap, position, alt text, order), text boxes and the ten shapes inserted, EMF, WMF and SVG drawn, pictures pasted, linked text boxes, text frames, table style conditional formats, paragraph border room (`task-2359`)
- The right click menu for text, tables, pictures, headers, fields and notes, Word's chords as a table a person can move, Print with pages, copies, odd or even and pages per sheet, Go Back, Extend Selection, Alt+X, promote and demote, move paragraph (`task-2359`)
- The ruler with indents and tab stops, Read Mode, Outline view, Fit Width and One Page, Multiple Pages, the zoom slider and the status area, page thumbnails, the theme paper, gridlines and New Window (`task-2359`)
- Page setup (custom and mirrored margins, paper, vertical alignment, line numbers, hyphenation, page borders, first and odd and even pages, page numbering, link to previous), note options, settings kept in the schema's order, and the layout draws vertical alignment, line numbers, page borders and mirrored margins (`task-2359`)
- Page setup, Modify Style, Symbol and Note options levels; text effects drawn; theme colours, every highlight, scale, raise, kerning and ligatures; paragraph borders by side, shading, outline level, sorting, leaders and bar tabs; blank and cover pages, dates, property fields, text from a file; Markdown and text import; cross references from the panel (`task-2359`)
- Drag a table column's edge, read and select any story, locate a place on the screen, paragraph info, and window tests for the right click menu, picture handles and wrap, the ruler, a footnote's chord, Ctrl+Alt+1, a column edge, the views, Print and Modify Style (`task-2359`)
- A paragraph cache, so a keystroke lays out only the paragraph it changed (1.4 ms on long.docx, 244 pages open in 358 ms), with tests that cached pages are the pages on every fixture (`task-2359`)
- Agile encryption to open and save documents with a password, Restrict Editing enforced and Password to Modify, a tagged PDF with its outline, document information and PDF/A-2b, and 69 layout rule tests (`task-2359`)
- Open .doc, .rtf, .odt, .wps and .pdf through Word, Save As .rtf and .odt through Word and .txt, .html, .md and .pdf as copies, Open as Document for text and Markdown, encrypted documents wait for their password, Password to Modify and Restrict Editing verbs, AutoSave and AutoRecover, new from Normal.dotm or a template, and the Summary, Statistics and Custom properties (`task-2359`)
- Field shading, the Word verbs' reference in docs/word.md with its test, a round two Word live test (text box, table style, split table, wrapped picture, cross reference, caption, custom contents, modified style, equation, tracked formatting, locked tracking, custom property) and an encrypted one, every field code and switch checked against Word's result, Word's CardText into the thousands and its space for an unused #, and the MCP ceiling at 44,000 (`task-2359`)
- Rustfmt over the round, and clippy with warnings as errors clean (`task-2359`)
- Protect Document controls in the Document level (Encrypt with Password, Password to Modify, Restrict Editing) through the protect verb, and the gap matrix statuses after the round (`task-2359`)
- Field shading and the drawing grid are palette roles, the thumbnail and crop handle greys say why they are the same on any ground, and two files are written through write_atomically (`task-2359`)
- A Python is asked about itself and a test kernel is started in an empty folder of its own, not the temporary folder, whose 166,000 entries made every kernel start outlast the bridge's three minutes (`task-2359`)
- The picture window test writes its picture before the window opens, so the folder pane lists it in every run (`task-2359`)
- The Word live tests use one Word at a time and give each report ten minutes, because parallel Words now and then stopped answering under the release's load and left the suite waiting (`task-2359`)

## 1.14.3 — 2026-10-24

- See a program end on a busy Windows machine (`task-2353`)
- Rustfmt (`task-2353`)
- The Test Connection timing test tells a held frame from a slow one (`task-2353`)
- On Windows the loop is never told a program ended, so late output is read (`task-2353`)
- Settle waits on a 60 s deadline rather than 600 turns (`task-2353`)
- The update tests' releases page answers every connection (`task-2353`)
- The thread clock test spins until the counter moves, not for 30 ms of wall clock (`task-2353`)
- Word round 2 parity gap TDD and the inventories behind it (`task-2358`)

## 1.14.2 — 2026-10-24

- Synthetic bold and italic for a face without its own, a suggestion keeps the replaced word's formatting, and the spelling card fits its text (`task-2341`)

## 1.14.1 — 2026-10-24

- The Windows installer packages the build from CARGO_TARGET_DIR, and refuses an executable of another version (`task-2341`)

## 1.14.0 — 2026-10-24

- Word document engine: zip, model, reader and writer that keep everything, styles, lists, layout (`task-2341`)
- Editing, undo, track changes, lists, tables, sections, notes, comments, fields; plugin contract (`task-2341`)
- The Word plugin in the window, exports, kerning, and the Word oracle (`task-2341`)
- Word tab kerning, comment cards, header editing, formatted paste, tests (`task-2341`)
- Record the Word window test pictures, and type the heading without a trailing space (`task-2341`)
- Spell check in Word documents, and the bubble over a selection takes clicks (`task-2341`)
- Keep the Hunspell affix file's line endings as they are (`task-2341`)
- Rebased on 1.12.0, the MCP size measured again, and four pictures recorded with Word in the Settings list and the Plugins menu (`task-2341`)
- The lock file follows 1.12.1 (`task-2341`)
- The board's settings picture with task-2340's settings list and Word (`task-2341`)
- The Settings and Plugins menu pictures with both Word and Spreadsheet (`task-2341`)

## 1.13.0 — 2026-10-24

- Spreadsheet engine: model, formulas, evaluator, function library, number formats, Excel oracle (`task-2338`)
- Recalculation engine and the xlsx reader and writer (`task-2338`)
- Editing operations with undo, CSV, and file tests checked by Excel (`task-2338`)
- The Spreadsheet plugin: workbook tabs, the grid, the bar, the Format panel, menus, charts and the agent's verbs (`task-2338`)
- Format, and the Spreadsheet plugin's section in CLAUDE.md (`task-2338`)
- Charts Excel opens with no repair, pictures over the grid, cell styles, the panel's search and details, and clippy (`task-2338`)
- Put back the number format arms the automatic lint fix changed (`task-2338`)
- The Plugins menu and the Settings rail pictures with the Spreadsheet plugin in them (`task-2338`)
- The lock file with the workspace version main moved to (`task-2338`)
- The lock file at the workspace version 1.12.1 (`task-2338`)
- The Agent-Tasks settings picture with the Spreadsheet page in the rail (`task-2338`)

## 1.12.1 — 2026-10-23

- Chat model follows a new conversation, notices above the status bar, Model Integrations, latest nightly answer, rail drag to arrange (`task-2340`)
- Rail.order's help in the settings list test (`task-2340`)
- Window pictures for notices above the status bar, the chat's own model, and Add model integration (`task-2340`)

## 1.12.0 — 2026-10-23

- A Templates manager with file name patterns and variables to insert, and New Tab on the tab menus (`task-2336`)
- The tab menu picture with New Tab, and the block diagram picture with the CRLF line ending every checkout has (`task-2336`)
- The thirteen diagram pictures task-2339 added, with the CRLF line ending every checkout has (`task-2336`)

## 1.11.0 — 2026-10-23

- Draw every diagram type Mermaid documents, C4 included, and fix what photographing Mermaid's own examples found (`task-2339`)
- Format the audit example (`task-2339`)
- The sample folder's explorer grew by thirteen files, and an unknown first word now owns the not drawn picture (`task-2339`)
- Format the window test (`task-2339`)

## 1.10.0 — 2026-10-23

- Browser node zoom keys, file templates, a Save dialog for tabs with no file, steady text in zoomed modals, readable tool calls (`task-2336`)
- Sort templates by key, as clippy asks (`task-2336`)
- Tests follow the Save dialog, drive the new commands, and accept the changed menus and zoomed modals (`task-2336`)
- Read the close reply's dialog where did() puts it (`task-2336`)

## 1.9.0 — 2026-10-22

- Nightly and stable release channels, and Check for Updates lists both (`task-2328`)
- The settings list test knows update.channel's help (`task-2328`)
- Each channel says whether the window follows it, and Follow This Channel switches it (`task-2328`)
- The TDD shows Follow This Channel (`task-2328`)

## 1.8.3 — 2026-10-22

- Plugin panes are drawn again in a project that has a saved layout (`task-2327`)
- The round trip test docks its second plugin pane the way a drag would (`task-2327`)

## 1.8.2 — 2026-10-21

- Project tabs keep the window's size, the status bar branch switches branch, Realm links stay in their node (`task-2325`)
- A tab in the terminal is drawn as a space (`task-2325`)

## 1.8.1 — 2026-10-21

- A pull request template, the checks that enforce it, and a way to land one (`task-2326`)

## 1.8.0 — 2026-10-21

- Several projects in one window, a project tab each (`task-2322`)
- Pills shrink further and drop their mark, a closing tab answers what it held (`task-2322`)
- A pill keeps its folder mark unless it was shrunk (`task-2322`)
- Accept the pictures that carry both main's round modal corners and the project tabs (`task-2322`)

## 1.7.3 — 2026-10-21

- A message sent while a ticket's agent works is drawn where it was taken, a modal keeps the window's corners round, and Atrius 0.3.1 never reads a large file whole (`task-2323`)
- Accept the pictures where a modal now leaves the window's corners round (`task-2323`)
- The Sable memory test waits ten seconds for the wake models, which loading under the release's test load could exceed two (`task-2323`)

## 1.7.2 — 2026-10-21

- A run of tool calls is done when one failed, adds up its time, and zoomed text keeps the font's spacing (`task-2321`)
- Accept the four pictures the change moved (`task-2321`)

## 1.7.1 — 2026-10-21

- A node sent to the Realm is centred in the view and sized to fit it (`task-2320`)

## 1.7.0 — 2026-10-21

- Three crashes, the find bar's toggles and list, tab hints, and a browser tab's ground (`task-2320`)
- Record the rules in CLAUDE.md and the covered page comment (`task-2320`)
- Accept the two tab drag pictures, which no longer show the tab's name under the pointer (`task-2320`)
- Choose the microphone dictation uses (`task-2320`)
- Settings set and get know voice.microphone, and the Voice page test chooses a device (`task-2320`)
- The settings list test knows voice.microphone's help (`task-2320`)
- Send to Realm keeps the tab open, and a dragged browser tab is a browser node (`task-2320`)
- Clippy (`task-2320`)
- A restored node shows its own tab of a file the editing area also has open (`task-2320`)

## 1.6.0 — 2026-10-20

- Text editing gaps, terminal undo, modal zoom clip, input coordinates and CLI listing fixes (`task-2318`)
- More editing keys, window points everywhere, and CLI wording (`task-2318`)
- Window size in window points, area help, search follows the named window, and accepted pictures (`task-2318`)
- Clippy, test module last and no extra borrow of the painter (`task-2318`)

## 1.5.0 — 2026-10-20

- Menus and nodes over a page, the explorer's last rows, text area drags, a chat per project, and moving between windows (`task-2317`)
- The window walk excludes Next and Previous Window, the reference editor is not named, and a test writes atomically (`task-2317`)
- The skill gets its installed-by mark whatever line endings the checkout gave SKILL.md (`task-2317`)
- Accept the pictures with Next Window and Previous Window, the explorer list ending at its last row, and the description's placeholder a pixel to the right (`task-2317`)

## 1.4.0 — 2026-10-20

- Agents choose and call Unluminous's commands more accurately, measured on a 52 case eval (`task-2314`)
- Two checks use contains, which clippy asks for (`task-2314`)
- Rustfmt (`task-2314`)
- The refusal from showing a named file is boxed, which clippy asks for (`task-2314`)
- Accept the pictures where tab open now opens a tab of its own, and list batch and git diff with the client's commands (`task-2314`)

## 1.3.4 — 2026-10-20

- Unluminous issues v20 (`task-2270`)
- One if for a file handed over to a window waiting for a project (`task-2270`)
- Rustfmt (`task-2270`)
- The fresh install test reads the server's name, not a path that contains it (`task-2270`)

## 1.3.3 — 2026-10-19

- Chat links put the line at the top, the explorer follows them, ACP pins a version npm has, toasts redesigned (`task-2313`)
- The npm pins file is written atomically (`task-2313`)
- Accept the pictures where the explorer now centres the opened file (`task-2313`)

## 1.3.2 — 2026-10-19

- The ACP registry is cards with Add, Update and Uninstall, and a missing npx version runs the newest one npm has (`task-2308`)

## 1.3.1 — 2026-10-19

- The README sells Unluminous the way unluminous.com does, and the docs and pictures are of 1.2.2 (`task-2310`)
- A release refuses in seconds, retries what is transient, and carries on after a failure (`task-2312`)
- The README and the window guide name the keymap's presets on the line that says keymap, so the naming test passes on main again (`task-2312`)

## 1.3.0 — 2026-10-19

- Agents that speak the Agent Client Protocol, and the ACP registry (`task-2308`)
- The acp wire's comment does not name the reference editor (`task-2308`)
- The AI Configuration picture, whose shapes are a dropdown now that there are eight (`task-2308`)

## 1.2.2 — 2026-10-19

- The installers ship the speech model and ONNX Runtime, so dictation downloads nothing (`task-2306`)
- The speech model package step puts a bare CC aside, as the binary build already does (`task-2306`)

## 1.2.1 — 2026-10-19

- A window with no project waits for one in the Set Up dialog rather than opening the folder it stands in (`task-2305`)
- The waiting window test compares with a slice of the folder, for clippy (`task-2305`)

## 1.2.0 — 2026-10-19

- Pi as a fifth agent for Agent Chat, Agent Tasks, MCP and setup (`task-2302`)
- The Pi decoder's first message_start is one match arm, for clippy (`task-2302`)
- Fixes the live Pi runs found (`task-2302`)
- The window suite expects Pi among the endpoints, and the pictures with its pill and its Install button (`task-2302`)
- Set Up Unluminous has a Pi row, and unticking Connect agents in the installer declines Pi too (`task-2302`)
- Cargo fmt (`task-2302`)
- Setup's plan has a Pi step after the rebase onto task-2301 (`task-2302`)
- The Voice page's Download button has room, so opening it with no model no longer closes the window, and a failed model download is said in its dialog (`task-2302`)
- A new ticket shows its todos and comments under its description (`task-2302`)
- The Voice page test measures its one Download button without a loop, for clippy (`task-2302`)
- CLAUDE.md says what the Voice page, the speech model dialog and a new ticket changed (`task-2302`)

## 1.1.0 — 2026-10-19

- The TDD for a Set Up Unluminous dialog that finishes the install from the window (`task-2301`)
- The Set Up Unluminous dialog finishes setup from inside the window (`task-2301`)
- A background window never opens Set Up Unluminous by itself, and a test of it opening (`task-2301`)
- The open by itself test uses a second window of its own (`task-2301`)
- Clippy (`task-2301`)
- The Keymap page lists Unluminous -> Set Up Unluminous... (`task-2301`)

## 1.0.19 — 2026-10-18

- A panel let go where the blue rectangle shows lands there (`task-2298`)

## 0.99.2 — 2026-10-18

- A release that does not have to be run twice (`task-2295`)
- CLAUDE.md says what a ticket needs to know about the release now (`task-2295`)

## 0.99.1 — 2026-10-18

- Unluminous Issues v18 (`task-2294`)
- A shorter realm folder summary, under the MCP schema ceiling (`task-2294`)
- The changelog (`task-2294`)

## 0.99.0 — 2026-10-18

- Unluminous Issues v18 (`task-2293`)
- Rustfmt on the ticket's own code, which the release's format check asks for (`task-2293`)
- The changelog (`task-2293`)
- The release starts the macOS build without CC, as it runs every other build (`task-2293`)

## 0.98.3 — 2026-10-17

- Realm ports zoom with the canvas, glass fixes, a sized switch knob, and nineteen 4K wallpapers (`task-2291`)
- The glass theme's picture is the Milky Way core, since glass over the paper stripes could not be read (`task-2291`)
- The accepted pictures: the new default and glass wallpapers, hidden shape points and the sized switch knob (`task-2291`)
- The changelog (`task-2291`)

## 0.98.2 — 2026-10-17

- Switching always listen off releases the speech model at once, and voice status says what is loaded (`task-2290`)
- The code for releasing everything Sable loaded when always listen is switched off (`task-2290`)
- The changelog (`task-2290`)

## 0.98.1 — 2026-10-17

- Sable requests keep their words and send, a second press sends, Alt+V, one listening window (`task-2290`)
- The View menu picture with Dictate on Alt+V (`task-2290`)
- The changelog (`task-2290`)

## 0.98.0 — 2026-10-17

- Repo notes on releasing from a worktree and on timing the window (`task-2288`)
- Speech to text in the Agent-Chat prompt (`task-2290`)
- Clippy, the model state read when asked, ticket chats keep no microphone (`task-2290`)
- The changelog (`task-2290`)

## 0.97.0 — 2026-10-17

- A smoothness bench under load, and a frame trace that says when each frame ended, how long its thread ran and on which kind of core (`task-2288`)
- The window's thread runs first on a busy machine, and rux draws at the processor's own SIMD level (`task-2288`)
- A modal's backdrop is the previous frame blurred on the GPU, on the modal's first frame (`task-2288`)
- Rux layers, plugin panes and Realm nodes drawn as meshes, with every shadow a cached sprite (`task-2288`)
- The smoothness rules and the TDD with every round's numbers (`task-2288`)
- The backdrop's blur is asked for on every frame a modal is open and made once, so a frame that is never painted cannot lose it (`task-2288`)
- The changelog (`task-2288`)

## 0.96.1 — 2026-10-17

- Words centred in chips, glass explorer and badges, minus before plus, American spelling (`task-2287`)
- Close the keymap test the rebase joined to the ink test (`task-2287`)
- The Settings pictures again, with the Keymap row and American spelling (`task-2287`)
- The changelog (`task-2287`)

## 0.96.0 — 2026-10-17

- Settings -> Keymap, with VS Code and IntelliJ presets (`task-2286`)
- IntelliJ's Expand All is left out, because Ctrl+Shift+Plus is Ctrl+Plus (`task-2286`)
- Rustfmt the keymap (`task-2286`)
- The changelog for the keymap (`task-2286`)
- The update check test says how long status took when it fails (`task-2286`)

## 0.95.1 — 2026-10-17

- An agent picks its conversation back up after a restart (`task-2285`)
- The scripted agent checks its arguments with a loop rather than findstr (`task-2285`)
- The Codex resume window test covers a ticket with no session and one whose session cannot be found (`task-2285`)
- A window suite receipt per binary and commit, so tickets running the suite at once keep their own (`task-2285`)
- Rustfmt the Codex resume window test (`task-2285`)
- The changelog for restoring agent conversations (`task-2285`)

## 0.95.0 — 2026-10-16

- Whiteboard shape nodes on the Realm (`task-2284`)
- Raise shapes with the same three shadows and lit edge as every node (`task-2284`)
- Shapes are glass under Unluminous Glass (`task-2284`)
- The glass cover's black through from_black_alpha (`task-2284`)
- The changelog for the whiteboard shapes (`task-2284`)

## 0.94.1 — 2026-10-16

- A Realm node's ports show while the pointer is within 150 points of them (`task-2282`)
- The changelog written from the history (`task-2282`)
- The code index rows have names short enough to sit beside their lists (`task-2282`)
- Settings help from the card's margin, plugin file icons clear of the name, Run and the branch centred, and the rail's buttons centred (`task-2282`)
- Words sit in the middle of a text box's caret and of a menu row, and Directory shows the full path (`task-2282`)
- The window pictures with the rail centred, words centred in their rows, and settings help from the card's margin (`task-2282`)
- The changelog written from the history (`task-2282`)

## 0.94.0 — 2026-10-16

- No square edge outside the window's corners, the macOS mark opens its menu, and button words stay inside their buttons (`task-2282`)
- The Designer has Browse and Comment, and no Select (`task-2282`)
- Settings for how the code index loads, with the current defaults and what each costs (`task-2282`)
- A Realm node's ports show only while the pointer is within 100 points of them (`task-2282`)
- Button words are cut only near the button's edge, and settings list knows the new code index help (`task-2282`)
- The debug tile's Copy command is centred in its pill (`task-2282`)
- The symbol_cost example opens the index with the new file contents argument (`task-2282`)
- The changelog written from the history (`task-2282`)

## 0.93.0 — 2026-10-16

- The bars sit on the window's glass with no panel, panes use rux's capped Chrome::panel, and rux draws glass edges at the display's resolution and cuts glass to its clips (`task-2281`)
- The glass pictures with the bars on the window's glass and the edges at full resolution (`task-2281`)
- Rux with glass corners that are a true curve and the glass fading just inside its edge (`task-2281`)
- No dark ground in the editing area under glass, a popup fading in is glazed as it fades, and the board's sideways bar can be dragged (`task-2281`)
- Under glass, pane headers, the tiles and the file tabs sit inside their panel, and the open file's tab is glass (`task-2281`)
- The glass pictures with no editor ground, the glass file tab and the lower pane headers (`task-2281`)
- The changelog written from the history (`task-2281`)

## 0.92.0 — 2026-10-16

- The window is one sheet of glass, every docked panel is a frosted glass pane on it, and the glass edges are faint (`task-2281`)
- Rustfmt over the files the second glass pass changed (`task-2281`)
- Every pane, the editing area and both bars are glass panels drawn the way a card is, with no light line along any edge (`task-2281`)
- A drag draws no frames and a modal opens complete in one frame under glass; the rim detector and the speed bench are in tools (`task-2281`)
- The glass pictures with the panes and bars as glass panels and Settings over the frosted picture (`task-2281`)
- The changelog written from the history (`task-2281`)

## 0.91.0 — 2026-10-16

- Modals fill the window and remember where they were, the interface size works, selection draws when zoomed (`task-2280`)
- Every text box selects the run under a double click; tests follow the editor font to the Editor page (`task-2280`)
- The double click interval is given to egui on the first frame; snapshots for the filled modals, the moved font settings and the labelled drop targets (`task-2280`)
- The glass pictures at the design's interface size, with the Settings modal filling the window (`task-2280`)
- Svg_icon compares a path command with eq_ignore_ascii_case, which clippy asks for (`task-2280`)
- Run set cut to one sentence and one example so the MCP schema stays under its ceiling (`task-2280`)
- Rustfmt over the files this ticket changed, which the release's format check asks for (`task-2280`)
- The project state test waits for the shared writer; repo-plan says to run cargo fmt before committing (`task-2280`)
- The changelog written from the history (`task-2280`)

## 0.90.0 — 2026-10-16

- Unluminous Glass, a theme whose surfaces bend the picture behind the window (`task-2281`)
- The glass pictures with the editing area's second ground (`task-2281`)
- The changelog written from the history (`task-2281`)

## 0.89.0 — 2026-10-15

- Language servers and the embedding model are off by default and stop the moment they are switched off (`task-2279`)
- A last-chance save and a read of the project state wait for the writer thread (`task-2279`)
- The writer's job boxes the state it carries, and rustfmt over the three files this ticket wrote (`task-2279`)
- The window holds 149 MB with this repository open, down from 259 (`task-2279`)
- The modal backdrop is taken again when the background picture arrives or changes (`task-2279`)
- The release build's memory, measured (`task-2279`)
- The changelog written from the history (`task-2279`)

## 0.88.0 — 2026-10-15

- An install finishes setting Unluminous up with unluminous-cli setup (`task-2278`)
- The installer README says what setup does and how a fresh install is tested (`task-2278`)
- Setup is answered by the client, like mcp install, so the window walk lists why it never succeeds there (`task-2278`)
- The changelog written from the history (`task-2278`)

## 0.87.2 — 2026-10-15

- A long chat no longer stops the ticket modal, and eight smaller fixes (`task-2277`)
- The tab name test clears the texture changes its frame made (`task-2277`)
- A status chosen in a zoomed ticket modal is the status, and a row left as space keeps its spacing (`task-2277`)
- Rustfmt's layout for the chat, the ticket modal, the tabs and the sequence diagram (`task-2277`)
- The changelog written from the history (`task-2277`)

## 0.87.1 — 2026-10-15

- A report draft that goes away unsent takes its folder with it (`task-2276`)
- The changelog written from the history (`task-2276`)

## 0.87.0 — 2026-10-15

- Report an issue from the window, and every modal in the redesign (`task-2276`)
- The report's temporary log and description are allowed plain writes (`task-2276`)
- The git walk reads the repository's history rather than racing the open file's (`task-2276`)
- Rustfmt's layout for the report and the restyled modals (`task-2276`)
- The changelog written from the history (`task-2276`)

## 0.86.1 — 2026-10-15

- The telemetry tests remove their scratch folders when they end (`task-2271`)
- The window reads git again when the repository changes outside it (`task-2274`)
- Git is read every 10 s while the window has the focus, not every 5 s (`task-2274`)
- A test asking git status through run_command_line waits for the read (`task-2274`)
- The changelog written from the history (`task-2274`)

## 0.86.0 — 2026-10-14

- Anonymous usage statistics sent to Google Analytics, with a switch in Settings (`task-2271`)
- Telemetry writes its files through store::write_atomically, and a clippy fix (`task-2271`)
- The title bar and the application icons are the blue U again, still (`task-2271`)
- The changelog written from the history (`task-2271`)

## 0.85.0 — 2026-10-14

- Chat selection, a ticket's long chat, comment order, To Side Pane, scroll after a tab closes (`task-2269`)
- The ticket modal's Description and Comments fold, as Agent and Todos do (`task-2269`)
- Rustfmt (`task-2269`)
- The changelog written from the history (`task-2269`)

## 0.84.7 — 2026-10-14

- Comment & Send to Agent starts the agent on a ticket the watchdog moved back to New (`task-2268`)
- The debugger's stopped line is centred on its letters, and its inline values sit on the code's baseline (`task-2268`)
- A message echoed in a ticket's terminal is no longer read as a menu, and a menu's buttons wrap instead of overlapping (`task-2268`)
- Inillucent 2.0.5, which keeps the ONNX Runtime environment alive to the end of the process (`task-2268`)
- The changelog written from the history (`task-2268`)

## 0.84.6 — 2026-10-14

- A macOS build made on Windows is signed with its entitlements, and a release from a worktree publishes the site and the public source (`task-2268`)
- The changelog written from the history (`task-2268`)

## 0.84.5 — 2026-10-14

- MacOS clippy is clean, and the odd length test runs on Windows (`task-2268`)
- On macOS a project with a browser tab and saved cookies no longer closes on start, and the code index loads ONNX Runtime (pull request #3) (`task-2268`)

## 0.84.4 — 2026-10-14

- The Arches U logo, still, in a light and a dark version (`task-2258`)
- The changelog written from the history (`task-2258`)

## 0.84.3 — 2026-10-13

- The sentence in a browser pane that is not live is wrapped and clipped to the pane (`task-2263`)
- The changelog written from the history (`task-2263`)

## 0.84.2 — 2026-10-13

- A page's picture keeps its shape, and the notice for a ticket that was not created has a test and a picture (`task-2263`)
- The changelog written from the history (`task-2263`)

## 0.84.1 — 2026-10-13

- A click on the Designer's page keeps the view there, and a page's picture is taken only once it has loaded (`task-2263`)
- The changelog written from the history (`task-2263`)

## 0.84.0 — 2026-10-13

- Trusted ticket folders, menu buttons in the ticket chat, a title that is required, todos under the agent, link menus, and the browser view that stays put (`task-2263`)
- A press on a page gives the view to that page, the tests and pictures for the new ticket layout, and the rules in CLAUDE.md (`task-2263`)
- The changelog written from the history (`task-2263`)

## 0.83.0 — 2026-10-13

- The ticket's agent as a chat, a folding fields card, icon buttons on comments, todos ticked as agents go (`task-2261`)
- The changelog written from the history (`task-2261`)

## 0.82.0 — 2026-10-13

- The ticket modal's comment box holds three lines and its buttons can be pressed (`task-2260`)
- The Designer pane has its own tabs, starting blank and remembered (`task-2260`)
- A refused tab is checked by its code (`task-2260`)
- Tab open names the Designer tab, and the empty terminal strip is whole or absent (`task-2260`)
- The code formatted (`task-2260`)
- The changelog written from the history (`task-2260`)

## 0.81.1 — 2026-10-13

- The mark at the top left of the macOS bar too (`task-2258`)
- Rustfmt the macOS mark test (`task-2258`)
- The changelog written from the history (`task-2258`)
- Two database pictures allow for the query's run time in their result line (`task-2258`)
- Max_failed_pixels, the name egui_kittest gives it now (`task-2258`)
- The changelog written from the history (`task-2258`)

## 0.81.0 — 2026-10-13

- The Unluminous mark, animated in the title bar and still in the icons (`task-2258`)
- Rustfmt the logo, the menu bar and the setting's command line arm (`task-2258`)
- The changelog written from the history (`task-2258`)

## 0.80.0 — 2026-10-12

- Idle CPU, window drag and resize behind a modal, resizable ticket sections, panes kept across a restart (`task-2255`)
- Browser tabs, links, selection, menus, designs and tool calls (`task-2255`)
- Tests and notes for the browser, link, design and ticket changes (`task-2255`)
- Catalogue text cut to a sentence and the schema ceiling recorded (`task-2255`)
- Window tests follow the new toolbar, folded tool calls and link clicks (`task-2255`)
- The changelog written from the history (`task-2255`)

## 0.79.0 — 2026-10-12

- The Designer plugin, for designing in HTML with Agent-Chat (`task-2254`)
- The changelog written from the history (`task-2254`)

## 0.78.0 — 2026-10-12

- A console SELECT in the table grid, a smooth browser zoom, sessions, and Agent-Tasks fixes (`task-2253`)
- A window that is not on the screen keeps answering, and the format and lint fixes (`task-2253`)
- The changelog written from the history (`task-2253`)

## 0.77.0 — 2026-10-11

- TDD for an optional code index and half the memory when it is on (`task-2249`)
- The Database pane and the Realm in the Settings design's language (`task-2250`)
- The changelog written from the history (`task-2250`)

## 0.76.1 — 2026-10-11

- The embedding model is let go a minute after its last use (`task-2247`)
- The changelog written from the history (`task-2247`)

## 0.76.0 — 2026-10-11

- The code index stops taking 12 GB, AI Configuration, OpenCode, modals, scrollbars and the realm divider (`task-2247`)
- Ai.provider settings written without assigning inside Ok, which clippy refuses (`task-2247`)
- Settings list's seam test knows the AI endpoint rows' help (`task-2247`)
- The changelog written from the history (`task-2247`)

## 0.75.0 — 2026-10-11

- An inventory of every setting the Settings modal shows, for the designer (`task-2244`)
- The settings inventory as one file per screen, each short enough for one canvas comment (`task-2244`)
- The Settings window is the Settings design, every page drawn with a shared settings kit (`task-2246`)
- The settings pages formatted the way cargo fmt writes them (`task-2246`)
- The changelog written from the history (`task-2246`)

## 0.74.0 — 2026-10-11

- The release speed design records the 0.73.1 release and the after numbers (`task-2240`)
- Agent-Tasks drawn to the approved design, the board and the ticket (`task-2241`)
- The changelog lists the Agent-Tasks redesign as unreleased (`task-2241`)
- The title bar, the menus and the rail drawn to the Editing code design (`task-2241`)
- The changelog lists the window chrome redesign as unreleased (`task-2241`)
- The pictures a test draws in a second window on the same thread, taken with the chrome state tied to its context (`task-2241`)
- The renamed terminal tab picture without the index's fence file in the sample folder (`task-2241`)

## 0.73.1 — 2026-10-10

- Release on 80% of the processors, test only the crates that changed, build both platforms at once (`task-2240`)
- Release.sh uses the same gate, tests for the selection, and the design (`task-2240`)
- Line tables only in test builds, and the window suite measurements (`task-2240`)
- The changelog lists the release speed work as unreleased (`task-2240`)

## 0.73.0 — 2026-10-10

- A learned completion ranking, trained on the tune half of the evaluation (`task-2237`)
- The model's trees are statics, not consts clippy says may be copied at each use (`task-2237`)
- The trainer's __pycache__ is not part of the repository (`task-2237`)
- The held gate and the controls in SCORECARD.md, and what was built in the TDD (`task-2237`)
- The first letter's case is a fact the ranking reads (`task-2237`)
- The shipped build on the held half beside the gated one in SCORECARD.md (`task-2237`)
- The changelog lists the learned completion ranking as unreleased (`task-2237`)
- A comment names the reference editor as the naming rule asks (`task-2237`)

## 0.72.0 — 2026-10-10

- Every Agent-Chat component and message part drawn to the design (`task-2235`)
- The changelog lists the Agent-Chat redesign of every component as unreleased (`task-2235`)
- The scrolled chat settings picture without a code index folder a run left in the sample (`task-2235`)

## 0.71.0 — 2026-10-10

- Completion with structure and language servers, measured against the reference editor (`task-2232`)
- The held out gate and its scorecard, with the latency reading for G4 (`task-2232`)
- Unluminous-lsp takes the workspace version after the rebase onto 0.70.0 (`task-2232`)
- The changelog lists the completion work as unreleased (`task-2232`)
- Rustfmt on the files the tuning changed (`task-2232`)
- Clippy's sort_by_key in the rust-analyzer toolchain search (`task-2232`)

## 0.70.0 — 2026-10-10

- TDD for completion equal to IntelliJ, Rust and TypeScript first (`task-2231`)
- Agent-Chat drawn to the approved design, in dark and light (`task-2235`)
- The changelog lists the Agent-Chat redesign as unreleased (`task-2235`)

## 0.69.1 — 2026-10-09

- Claude Design starting point for Unluminous: the rux design system and a canvas of the window (`task-2230`)
- A Rust kernel is stopped with its whole process tree when the bridge shuts down (`task-2229`)
- The changelog lists the Rust kernel shutdown fix as unreleased (`task-2229`)
- Rustfmt export_icons_svg.rs from task-2230, which the release's format check refuses unformatted (`task-2229`)
- The changelog lists the formatting commit as unreleased (`task-2229`)
- Name the icon drawing type in export_icons_svg.rs, which clippy refused as too complex (`task-2229`)
- The changelog lists the clippy fix as unreleased (`task-2229`)

## 0.69.0 — 2026-10-09

- Rust notebooks, completion from the kernel, and the kernel picker fix (`task-2229`)
- Rustfmt the notebook completion and Rust kernel changes (`task-2229`)
- The changelog lists Rust notebooks and notebook completion as unreleased (`task-2229`)

## 0.68.1 — 2026-10-09

- Action run answers with a message only when the action set one (`task-2220`)
- The changelog lists the action run answer as unreleased (`task-2220`)

## 0.68.0 — 2026-10-09

- Review fixes: # %% lines stay in their cell, the debugger lets the kernel go, Restart and Run All runs, undo keeps outputs, nothing waits on Python in a frame (`task-2220`)
- The notebook rows the review found missing: sections, tags, dragging a cell, the outline, ?name, and the output scroll setting (`task-2220`)
- Commands for what only a person could do to a notebook (`task-2220`)
- Window and kernel tests for each review finding, and a release that must start a kernel (`task-2220`)
- CLAUDE.md and the PRD say how markers, debugging and the new commands work (`task-2220`)
- Accept the pictures with the notebook icon, the drag handle and the Notebooks settings section (`task-2220`)
- Split the long notebook functions, keep the tab in its file while painting, and share the cell lookup (`task-2220`)
- A restart waits for both kernel channels, and notebook status reports tags, hidden cells and the kernel's process (`task-2220`)
- The changelog lists the review fixes as unreleased (`task-2220`)
- The debug tests wait for the stack to be read before asking where the debugger stopped (`task-2220`)
- The changelog lists the debug test fix as unreleased (`task-2220`)

## 0.67.0 — 2026-10-09

- Jupyter notebooks: cells, outputs, a kernel through Python, debugging a cell, and the notebook commands (`task-2220`)
- Accept the menus with New Jupyter Notebook, and mark a picture's untinted white (`task-2220`)
- The changelog lists notebooks as unreleased (`task-2220`)
- A kernel that is alive and slow to start is waited for up to three minutes (`task-2220`)
- The changelog lists the longer kernel start as unreleased (`task-2220`)

## 0.66.4 — 2026-10-08

- Stop writing to disk on every frame, keep tab layouts, and shrink the graphics device (`task-2218`)
- Lay a line out with one copy, and hand layout a run's ASCII advances at once (`task-2218`)
- The TDD with the measurements, two window tests, and the rules in CLAUDE.md (`task-2218`)
- The changelog lists the performance work as unreleased (`task-2218`)

## 0.66.3 — 2026-10-08

- Crisper depth, calmer chosen states, and the chat that follows the theme (`task-2219`)
- Accept the pictures of the new depth, rail, title bar and chat (`task-2219`)
- The changelog lists the design pass as unreleased (`task-2219`)

## 0.66.2 — 2026-10-08

- Text in a zoomed node or modal is drawn one texel to one pixel (`task-2216`)
- Format the window pixel test (`task-2216`)
- The changelog lists sharper zoomed text as unreleased (`task-2216`)

## 0.66.1 — 2026-10-08

- The light theme's comments are a step darker, so they read over a picture (`task-2215`)
- The changelog lists the darker light comments as unreleased (`task-2215`)

## 0.66.0 — 2026-10-08

- Unluminous Light, and every surface follows a light or a dark theme (`task-2215`)
- Rustfmt, one unused import, and a colour marker may sit on the line above (`task-2215`)
- The changelog lists the light theme as unreleased (`task-2215`)

## 0.65.1 — 2026-10-08

- Agent Tasks holds together when zoomed, and the ticket modal is easier to work in (`task-2214`)
- The ticket modal's sections share its height by what they hold (`task-2214`)
- The changelog lists the Agent Tasks changes as unreleased (`task-2214`)

## 0.65.0 — 2026-10-07

- Agent chat answers can hold components, drawn as instruments (`task-2211`)
- A press on the welcome or a component chooses its chat node, and their ids are the conversation's (`task-2211`)
- The gallery tests are laid out the way rustfmt lays them out (`task-2211`)
- The component code passes clippy with warnings denied (`task-2211`)
- The changelog lists the components as unreleased (`task-2211`)

## 0.64.5 — 2026-10-07

- A release from a ticket worktree copies notarize.env and fetches the cross toolchain, or it has no macOS half (`task-2207`)
- The changelog lists 0.64.4 as released (`task-2207`)

## 0.64.4 — 2026-10-07

- Realm pages respect the stacking order and stay in the canvas, a playing video keeps playing, Apple Lossless plays, and Atrius 0.1.2 (`task-2207`)
- A sound file's decoder type has a name, so the signature fits the line rustfmt allows (`task-2207`)
- The m4a test imports nothing it does not use, and the changelog lists this ticket (`task-2207`)

## 0.64.3 — 2026-10-07

- The chat prompt's text and caret stay inside its field (`task-2200`)
- Atrius 0.1.1, whose store thread survives a store it cannot open and a job that panics, and which answers a question from its words when the passages cannot (`task-2200`)
- A media file copied into a realm is written through a temporary, which the persisted write check asks for (`task-2200`)

## 0.64.2 — 2026-10-07

- A realm tab that is showing is the canvas, so asking for the canvas does not open the panel beside it (`task-2202`)
- The changelog written out from the history (`task-2202`)
- The note test checks the note without a picture, which differed with frame timing under load (`task-2202`)

## 0.64.1 — 2026-10-07

- A picture, sound or video from outside the project is copied into the realm, and a .realm file opens in a tab (`task-2202`)
- Keep a node's keyboard only when the realm is in a tab, and let the sound test wait for its frame (`task-2202`)
- Browser sessions survive a restart, and a browser node can show one element (`task-2203`)
- The sound test plays thirty seconds, so a slow frame cannot reach the end of it (`task-2202`)
- The changelog written out from the history (`task-2203`)
- The changelog written out from the history (`task-2202`)
- This repository's canvas, imported from .unluminous/space.conf into realm files (`task-2202`)
- A file copied into a realm is written atomically (`task-2202`)
- The note picture is taken after the explorer is read again, so its file count is the same every run (`task-2202`)
- The realm's player summaries are one sentence each, so the grouped MCP schema is under its ceiling again (`task-2202`)

## 0.64.0 — 2026-10-07

- Realm stacking order, agent chat sizing, tooltips and the gutter's marks (`task-2200`)
- The sound node test plays a thirty second clip, so a busy test binary cannot let it end before the test looks for Pause (`task-2200`)
- The ticket modal's comments are whole and scroll, and a pane no longer follows the editor's font (`task-2200`)

## 0.63.1 — 2026-10-07

- Browser sessions survive a restart, and a browser node can show one element (`task-2203`)
- The changelog written out from the history (`task-2203`)

## 0.63.0 — 2026-10-07

- Realm TDD, the Base of Infinite Space as .realm files in the project (`task-2199`)
- The Realm, a canvas kept in .realm files in the project (`task-2202`)
- The pictures the realm changes, accepted after looking at them (`task-2202`)
- Clippy, and the bundled plugin test allows a ui plugin's own file type (`task-2202`)
- Cargo fmt (`task-2202`)
- The realm tests' project folders have fixed names, so their pictures are the same on every run (`task-2202`)
- The changelog written out from the history (`task-2202`)

## 0.62.0 — 2026-10-06

- Unluminous issues v5 (`task-2198`)
- Rustfmt the new code (`task-2198`)
- Clippy (`task-2198`)
- The changelog written out from the history (`task-2198`)
- Wait up to an hour for Apple's notary (`task-2198`)

## 0.61.0 — 2026-10-05

- Mermaid edges, double click, folder pane, file icons, macOS edge resize (`task-2194`)
- The changelog written out from the history (`task-2194`)

## 0.60.0 — 2026-10-05

- Agent-Tasks on Inillucent, a rux ticket modal, and the chat and terminal fixes (`task-2193`)
- Cargo fmt (`task-2193`)
- The changelog written out from the history (`task-2193`)

## 0.59.0 — 2026-10-03

- Compare the index with git grep, ugrep, ugrep's index and Zoekt, and publish the comparison (`task-2139`)
- The code index is Atrius, from the atrius-index crate (`task-2172`)
- The changelog written out from the history (`task-2172`)

## 0.58.0 — 2026-10-01

- Publish unluminous.com and blackrainbowlabs.com from the black-rainbow-labs-sites repository (`task-2128`)
- The task-2138 code index design, copied in as the plan this ticket implements (`task-2139`)
- Revise the code index design for Inillucent 2.0.2, Claude Code's real Grep flags and the Labs page (`task-2139`)
- Move to inillucent-driver 2.0.2 from crates.io, with the embed feature (`task-2139`)
- The unluminous-index crate's exact engine and host, the search area, and the evaluation harness (`task-2139`)
- Read a plugin manifest's language half in unluminous-core (`task-2139`)
- Freeze the code index query sets before the first measured run (`task-2139`)
- Keep git from converting the frozen query sets' line endings, which their hashes cover (`task-2139`)
- Index files in blocks, fix a planner fault that dropped files, keep the host off the caller's pipes (`task-2139`)
- Mcp serve takes --areas in its catalogue row, which the server already read (`task-2139`)
- Symbols, chunks, passage search and the def, refs, outline and fragment verbs (`task-2139`)
- Keep the agent rubric's bytes stable too, since agent-manifest.json hashes them (`task-2139`)
- Compact the index off the lock, and never hold a lock while saving (`task-2139`)
- Refs keeps the lines that define a name, first in their file (`task-2139`)
- Freeze the agent level rubric before the first agent run (sha256 da370103) (`task-2139`)
- A grouped tool takes a command's keys from beside command, and a search-only agent gets one tool (`task-2139`)
- An agent is shown a search's text, not its JSON (`task-2139`)
- Outline takes --structured too; files had it twice (`task-2139`)
- Vectors in the passage table, embedded in the background, cached by chunk hash (`task-2139`)
- A renamed copy of the CLI starts its index host from itself (`task-2139`)
- Build the passage table from a copy, so a rebuild never holds the index lock (`task-2139`)
- Embed a batch with no transaction open and write it in one, rather than two commits a chunk (`task-2139`)
- A meaning run waits for vectors and records the top hit's confidence, so the cutoff can be chosen on dev (`task-2139`)
- Every search verb is driven from the window, and a folder that is not there is refused (`task-2139`)
- Passage search turns an answer away by word coverage at 0.30, with or without vectors (`task-2139`)
- A refusal names the keys taken out of the call, and files inside a folder matches its whole path when the folder's own name is asked (`task-2139`)
- The passage table's fusion is an evaluation setting and part of its version (`task-2139`)
- The index arm asks the cache folder the run names (`task-2139`)
- Passage search puts code and tests before documents, and embeds the question once (`task-2139`)
- Small answers carry the code around their hit, passage search ranks code before documents, cutoff 0.31 (`task-2139`)
- The vector waiter does not stop on a host that has only just started (`task-2139`)
- A short files answer carries the best file's outline, and the search note says to read a range (`task-2139`)
- Def takes a qualified name such as Shell::open, the type's own definition first (`task-2139`)
- A plain English answer shows five chunks and the best one's code, rather than ten (`task-2139`)
- A host does not embed a repository too large for the processor, and UNLUMINOUS_EMBED=off stops it embedding at all (`task-2139`)
- A path named by its last folders is read as the one folder it names, and code comes before documents in an exact answer (`task-2139`)
- An agent study scenario for code search (`task-2139`)
- CLAUDE.md records the code index's rules and what the measurement says (`task-2139`)
- The held out scorecard: G1 passes, G2 is not reachable by construction, G3 is not met (`task-2139`)
- Cargo fmt and clippy on the index and search code; the host lock no longer needs Rust 1.89 (`task-2139`)
- The changelog written out from the history (`task-2139`)
- The trigram index's comment names the reference editor, as shipped text must (`task-2139`)

## 0.57.1 — 2026-09-24

- A terminal test that finds no tab says whether the shell failed to start or stopped (`task-2110`)
- Write the changelog out from the history, which the release checks first (`task-2110`)
- The control round trip test waits thirty seconds for its request, not two (`task-2110`)
- Write the changelog out from the history (`task-2110`)

## 0.57.0 — 2026-09-23

- Publishing the open source leaves a tag the public repository already has alone (`task-2096`)
- Draw the four panel_docking arrangements with a detached terminal tab rather than a real shell (`task-2097`)
- Accept the four resize pictures with a detached terminal tab in them (`task-2097`)
- The model selector is as wide as its menu's rows need (`task-2096`)
- Accept the chat pane pictures with the wider model selector (`task-2096`)
- Window test binaries from every checkout take turns at the temp fixtures (`task-2100`)
- A window's backgrounds are in the store it was given, and nowhere else (`task-2105`)
- Accept the pictures a fresh store now draws on its own forest picture (`task-2105`)
- Format the background changes with rustfmt (`task-2105`)
- Clear the release's clippy and changelog checks (`task-2105`)

## 0.56.0 — 2026-09-23

- Five backgrounds ship in the binary, and a fresh Unluminous is drawn on the forest one (`task-2063`)
- Agent chat tool limit, zoom, screenshots, model selector and tool icon (`task-2096`)
- Accept the window suite's pictures (`task-2096`)
- Accept the resize picture that two runs in a row drew the same way (`task-2096`)
- Write the changelog out from the history, which the release checks first (`task-2096`)
- Format the ticket's own code the way cargo fmt writes it (`task-2096`)
- Build the test's settings in one expression, which clippy asks for (`task-2096`)

## 0.55.0 — 2026-09-22

- The window and its panes resize on macOS, and an agent's file changes are shown (`task-2062`)
- Install and restart, a daily check, preview zoom, Ctrl+[ and Mermaid that reads (`task-2063`)
- Drive update install and skip from the command line, accept the redrawn diagrams (`task-2063`)
- The helper's test waits for its stand-in to exit before deleting it (`task-2063`)
- Write the changelog out from the history, which the release checks first (`task-2063`)
- Take a string slice in the resize test helper, which clippy refuses as a &String (`task-2063`)
- Write the changelog out again after rebasing onto task-2062 (`task-2063`)
- The documentation tests read the reference with its line endings made plain (`task-2063`)

## 0.54.2 — 2026-09-21

- A release reclaims the build output it just superseded (`task-2011`)
- Mark tools/prune-target.sh executable, as release.sh invokes it directly (`task-2011`)
- The nightly run reclaims the test binary it superseded (`task-2011`)
- The chat pane queues, selects, and says what a tool call is (`task-2060`)
- Write the changelog out from the history, which the release checks first (`task-2060`)

## 0.54.1 — 2026-09-19

- A release asks whether the macOS archive is attached rather than filtering the list (`task-2004`)
- Every platform is checked, and a missed destination fails the release (`task-1995`)
- The seven reports, each measured against the real window (`task-2009`)
- Write the changelog out from the history, which the release checks first (`task-2009`)

## 0.54.0 — 2026-09-19

- MacOS is part of a release, not a flag, and the release says what it reached (`task-1995`)
- A divider takes room from whatever is between the sides, and a page gives the keyboard back (`task-2004`)
- Write the changelog out from the history, which a release checks (`task-2004`)

## 0.53.1 — 2026-09-19

- A release publishes both sites, because the parent page reads the manifest the product page publishes (`task-1993`)
- The changelog entry for the release publishing both sites (`task-1993`)
- Unluminous.app is built, signed and notarised on the Windows machine (`task-1995`)
- The Developer ID reaches the macOS build without a Mac to export it (`task-1996`)
- Sign with a sealed key and a certificate, not only with a .p12 (`task-1995`)
- A pane toggle opens that pane alone, and every node scrolls (`task-2003`)

## 0.53.0 — 2026-09-19

- The update check asks unluminous.com and falls back to the public repository, because every address it knew was a private one that answers 404 (`task-1993`)

## 0.52.0 — 2026-09-19

- The backdrop records how it was made, the way every plugin icon does (`task-1994`)
- A test waits for the window rather than panicking when four frames were not enough, at all 1,023 places it waits (`task-1984`)
- Three framing buffers search from where the last search stopped, and the adapter one refuses a frame that never comes (`task-1984`)
- A screen cut to a limit encodes each row once, and what the terminal costs a frame is measured rather than assumed (`task-1984`)
- A Codex item reports the part that is new without copying the part that is not (`task-1984`)
- One stem draws at most two thousand names from the project index, which puts the keystroke back under its budget (`task-1984`)
- The release gates ask about this commit rather than about an ancestor of it (`task-1984`)
- Three module comments say what the code does rather than what it nearly does (`task-1984`)
- The two tool shapes are compared by a ratio a test holds rather than by three numbers that went stale twice (`task-1984`)
- The last of the comments that said the opposite of the code, including two scroll bars that were never the scrollbar (`task-1984`)
- A range is declared once, and the clamp, the word list and the sentence a person reads all come from it (`task-1984`)
- Laying a paragraph out is its four phases, and an editing area is what it reads, what it takes and what it draws (`task-1984`)
- Three dispatchers are a verb a function, the way every plugin dispatch already was (`task-1984`)
- The canvas keeps its command line half in app/cli beside the other thirteen, a verb a function (`task-1984`)
- The board keeps its configuration and its terminals in files of their own (`task-1984`)
- The commands answered without a window are answered once, and the client only prints them (`task-1984`)
- The three structures an edit moves each move by their own rule, and the tokeniser is fuzzed with several edits at once over multi byte text (`task-1984`)
- The two files with no tests in them have tests: a ticket driven end to end, and every sentence a database dialog puts in front of somebody (`task-1984`)
- The six queries the database tree is built from are replayed against the scripted server (`task-1984`)
- A picture accepted on one platform and not the other is named on every run, on either (`task-1984`)
- Three more agent study scenarios, for the board, the themes and a chat node on the canvas (`task-1984`)
- The ground behind every text box is a named control rather than a node with nothing on it (`task-1984`)
- The rule about not running to quiet is a mechanism now, and the window tests are run in debug (`task-1984`)
- Cargo fmt over the two files the splits left it owing (`task-1984`)
- An area tool refused with no command names the commands it has, which the agent study measured at 545 refusals in 408 seconds (`task-1984`)
- Every branch of an area tool's schema requires its own command, because a converter builds one alternative per branch and every one of them accepted the empty call (`task-1984`)
- The rule that a oneOf branch states its own requirement, and what the study measured its absence costing (`task-1984`)
- An area tool's schema has no root oneOf, because a client drops the parameter object along with the combinator it cannot express and the model is then told the tool takes nothing (`task-1984`)

## 0.51.0 — 2026-09-19

- The backstop is derived, the tool's timeout reaches every area, and three tools that could never succeed (`task-1984`)
- The drawing thread never waits on a network, a database, a process or a keychain (`task-1984`)
- A frame costs what changed, and an idle one is half what it was (`task-1984`)
- The export marker is read once as the file is walked rather than re-read from the start of every declaration (`task-1984`)
- Every span shares one family name, and the memory diagnostic reports what the undo history holds (`task-1984`)
- The caret walks a window round itself rather than the whole line, so one arrow key on a minified file is 0.002 ms (`task-1984`)
- The README is a front door, and the pictures are of this version (`task-1994`)
- 0.50.0's entries were still sitting under Unreleased (`task-1994`)
- The README of a text editor now has a picture in it (`task-1994`)
- Seven of the eight crates may not mention a window, not six (`task-1994`)
- The catalogue is 214 commands across 23 areas, and 213 of them are tools (`task-1994`)
- Replace All reads every style in one walk and writes every colour in one call, and a deletion touches only the spans it reaches (`task-1984`)
- A keystroke fingerprints the paragraphs the document says it touched rather than every paragraph in the file (`task-1984`)
- The test count is the one cargo prints today, and the per-layer ones are gone (`task-1994`)
- The token list is spliced in place and the straddling token is found by binary search, so the tokeniser costs 0.31 ms a keystroke at 2 MB (`task-1984`)

## 0.50.0 — 2026-09-18

- The release gate checks what it used to check, and the window suite leaves a receipt (`task-1984`)
- One cargo fmt pass, with nothing else in it (`task-1984`)
- The window suite receipt does not ask about the nightly's own binary (`task-1984`)
- Closing the window writes every modified tab, and a tab whose save failed stays open (`task-1984`)
- A Markdown document cannot end the process however it is nested (`task-1984`)
- A value somebody typed is never read as an option, and the table test says so (`task-1984`)
- A person's source files and the instance file are written through a temporary (`task-1984`)
- A value nobody can read is refused, and a gesture cannot be made unbounded (`task-1984`)
- Four small corrections in the core, each of which showed on the screen (`task-1984`)
- A thread that will not start is one feature saying so, and no two controls share a name (`task-1984`)
- The open source files, and the one command that publishes the mirror (`task-1989`)
- The small refusals and readings that were each one line wrong (`task-1984`)
- An agent that is not Claude Code has a guide with its own name on it (`task-1989`)
- The contrast gate asks whether a pair got worse, and the changelog catches up (`task-1984`)

## 0.49.2 — 2026-09-18

- A second review of Unluminous, and the plan that acts on it (`task-1984`)

## 0.49.1 — 2026-09-16

- The toolchain pin stops describing a CI that is not there (`task-1968`)

## 0.49.0 — 2026-09-14

- A terminal tab comes back where PowerShell was, not where it started (`task-1950`)

## 0.48.0 — 2026-09-14

- The marks on the rail and the title bar, redrawn against the icons the ticket names (`task-1949`)

## 0.47.0 — 2026-09-13

- The page that kept the keyboard, the zoom that was a bitmap, and terminals that came back empty (`task-1945`)

## 0.46.0 — 2026-09-13

- No continuous integration, by choice (`task-1928`)
- Three things the coverage tests found, and the one I got wrong first (`task-1922`)

## 0.45.0 — 2026-09-13

- A code review of Unluminous, and the plan that acts on it (`task-1922`)
- CI has produced no jobs since 7 September because a `with:` block was orphaned (`task-1922`)
- Rustfmt over the workspace, no other change (`task-1922`)
- CI lints everything, the macOS images are marked, and a release runs the suite (`task-1922`)
- Clippy over every target, and B7 to B20 (`task-1922`)
- Re-accept the Windows screenshots, and three faults found by looking at them (`task-1922`)
- The first green CI run found two things this machine could not (`task-1922`)
- The changelog gate was red whenever anything was in progress (`task-1922`)
- Two more tests that only ever passed on this machine (`task-1922`)
- A second push started a second run of five jobs and failed all of them (`task-1922`)
- A test that asked whether claude is installed on the machine running it (`task-1922`)
- The five jobs that failed in seven seconds were a billing answer, not a second run (`task-1922`)
- A terminal test that failed a release could not say what went wrong (`task-1922`)
- The environment test drove a shell that writes and exits in a millisecond (`task-1922`)
- The environment test reads a file the child wrote, not a pseudoconsole (`task-1922`)
- A session rewrote the whole process environment every time one started (`task-1922`)
- The test that stopped five releases was asking about the machine (`task-1922`)
- A test that reads source text had to be told where the source went (`task-1922`)
- A settings page was drawing a control 89 points below the dialog (`task-1922`)
- The line commands are a `Code` menu, and 211 pictures gained a word in the bar (`task-1922`)
- Five palette tests that had never been run, and what each was asking for (`task-1922`)

## 0.44.1 — 2026-09-12

- Nodes that can be typed into, and controls that fit their own text (`task-1914`)

## 0.44.0 — 2026-09-12

- Drive and photograph the window without taking the keyboard (`task-1914`)

## 0.43.0 — 2026-09-12

- Two more node kinds, a page that keeps its width, and a canvas you can drop on (`task-1914`)

## 0.42.1 — 2026-09-12

- A session has a beginning, and a terminal prints its own screen back (`task-1912`)

## 0.42.0 — 2026-09-11

- The windows come back, and a terminal brings its screen with it (`task-1908`)
- The replay's own edge cases, asked rather than assumed (`task-1908`)

## 0.41.1 — 2026-09-11

- Three reports against 0.41.0, and a program named after its version (`task-1907`)

## 0.41.0 — 2026-09-11

- The canvas comes back whole, and five faults in the way of reading it (`task-1907`)

## 0.40.0 — 2026-09-11

- The second round of reported issues, and task-1848's last four sections (`task-1905`)
- A canvas comes back in the state it was left in, and a manager to find one (`task-1906`)
- The design for six more reports about the canvas (`task-1907`)
- The remaining sections of the design (`task-1907`)

## 0.39.1 — 2026-09-10

- Say that no screenshot Unluminous takes contains a web page (`task-1904`)

## 0.39.0 — 2026-09-10

- Six of the reported issues, and two faults found proving them (`task-1848`)
- The Base of Infinite Space, a canvas of nodes wired together (`task-1904`)
- The four things the review found (`task-1904`)

## 0.38.6 — 2026-09-08

- A cluster holds no copy of its text, and the document is the one owner (`task-1839`)

## 0.38.5 — 2026-09-08

- No ticketed work; a rebuild of the version before it.

## 0.38.4 — 2026-09-07

- No ticketed work; a rebuild of the version before it.

## 0.38.3 — 2026-09-07

- No ticketed work; a rebuild of the version before it.

## 0.38.2 — 2026-09-07

- No ticketed work; a rebuild of the version before it.

## 0.38.1 — 2026-09-07

- The command that reads a whole Inillucent database by hand (`task-1814`)
- The two things driving the released build found (`task-1814`)

## 0.38.0 — 2026-09-07

- The Agent-Chat beat, and how it was caught without a monitor (`task-1811`)
- Inillucent as a third engine, and a vector drawn as a vector (`task-1814`)
- Two pictures, and the two things looking at them found (`task-1814`)
- What the third engine is, written down where the conventions are (`task-1814`)
- The New Data Source dialog offers a third engine (`task-1814`)

## 0.37.2 — 2026-09-04

- Re-cut the video storyboard for the re-shoot (`task-1811`)
- Three defects the dry run and the card render found (`task-1811`)
- An answer with no words in it, above 16 pt (`task-1811`)

## 0.37.1 — 2026-09-04

- Record what the rename actually hit (`task-1808`)
- `--version`, a refusal instead of a folder, and one Unluminous window (`task-1812`)

## 0.37.0 — 2026-09-04

- Rename Unluminate to Unluminous (`task-1808`)

## 0.36.0 — 2026-09-04

- An idle window costs a millisecond instead of twenty-four (`task-1805`)

## 0.35.0 — 2026-09-04

- A release evaluation, measured rather than asserted (`task-1803`)
- The seven defects, Find and Replace, and the keystroke at 2 MB (`task-1804`)
- CI, code signing, an update check, the licences and a changelog (`task-1804`)
- Equip an agent with some of the catalogue, and configure a plugin from one (`task-1804`)
- The study's findings acted on, accessibility scoped, the palette enforced (`task-1804`)
- Write down what changed, and a clean build again (`task-1804`)

## 0.34.2 — 2026-09-04

- A `panel` reply names the pane it is about (`task-1794`)

## 0.34.1 — 2026-09-03

- No ticketed work; a rebuild of the version before it.

## 0.34.0 — 2026-09-03

- Rename Quill to Unluminate (`task-1800`)
- "an Unluminate", not "a Unluminate" (`task-1800`)

## 0.33.0 — 2026-09-03

- Document the Database plugin, with real screenshots (`task-1792`)
- The product video's storyboard, shot list and what the shoot found (`task-1793`)
- The Database plugin's twelve fixes, and the four faults they found (`task-1795`)

## 0.32.0 — 2026-09-02

- A database explorer, and the PostgreSQL client it needed (`task-1777`)
- Thirteen things a review and a real server found (`task-1777`)
- Pin that a window comes up in the improved marks (`task-1776`)

## 0.31.0 — 2026-09-02

- CLAUDE.md says what maximising does to a project's own memory (`task-1771`)
- The palette stops being constant, so a theme can say what a name means (`task-1776`)
- A theme is a plugin, and the icons belong to it (`task-1776`)
- Write down the palette, the icon sets and where the artwork came from (`task-1776`)
- Address the Codex SOL review, and three faults found beside it (`task-1776`)
- The README, the overview and the MCP counts say what is there now (`task-1776`)
- The second Codex SOL finding, and the columns a tree is read down (`task-1776`)
- A setting put back to its default leaves the file, rather than lingering (`task-1776`)

## 0.30.0 — 2026-09-02

- Every pane zooms, every pane maximises, and the board's three listings are the board's (`task-1771`)
- Eighteen findings from the Sol review, and the twelve of them that were faults (`task-1771`)

## 0.29.2 — 2026-09-01

- The handoff is submitted, and five things about the board's window (`task-28`)

## 0.29.1 — 2026-09-01

- A terminal session takes its program with it on Windows too (`task-1769`)

## 0.29.0 — 2026-09-01

- The Agent-Chat plugin, a pane you talk to a model in (`task-1767`)
- Measure the frame, name the prompt field, and tidy the scroll state (`task-1767`)
- Begin the answer once, refuse the call rather than the command (`task-1767`)
- The pane talks to the agent you already have, not the API behind it (`task-1767`)
- Codex Sol on the command-line transport, and two things it found that corrupted a conversation (`task-1767`)

## 0.28.1 — 2026-09-01

- No rail in a pane too short for one, as well as one too narrow (`task-1765`)
- The colour rule is about the manifest here too (`task-1765`)
- Sol's second review, worked through (`task-1765`)
- The design's own sketches match what shipped (`task-1765`)
- The priority mark's own comment says what it draws (`task-1765`)
- Claude Sol's third review, and a fault the snapshot tolerance hid (`task-1765`)
- The gradients are as shallow as the picture's (`task-1765`)

## 0.28.0 — 2026-08-31

- The Agent-Tasks board drawn with Vello, and the plugin seam that lets it (`task-1765`)
- The pane's ground is the window's, so the decoration is not washed out (`task-1765`)
- Claude Sol's review, worked through (`task-1765`)
- The search box appears whenever it fits, not whenever the font is small (`task-1765`)

## 0.27.5 — 2026-08-31

- No ticketed work; a rebuild of the version before it.

## 0.27.4 — 2026-08-31

- No ticketed work; a rebuild of the version before it.

## 0.27.3 — 2026-08-31

- A driving script can no longer leave a key held down (`task-1762`)
- A release build no longer depends on the shell's stray CC (`task-1762`)

## 0.27.2 — 2026-08-30

- The reported Quill and Agent-Tasks faults, with the plugin they are in (`task-28`)
- Windows build fix, merge-fallout test fixes, and Shift+Tab/Shift+Space dedent (`task-1759`)

## 0.27.1 — 2026-08-30

- Update stale HTML icon screenshot snapshot (`task-1759`)

## 0.27.0 — 2026-08-30

- Render web pages and local HTML in Quill tabs (`task-1756`)
- Record the live verification numbers in the TDD (`task-1704`)

## 0.26.3 — 2026-08-29

- Replace HTML placeholder icon (`task-1717`)

## 0.26.2 — 2026-08-29

- Document generated HTML plugin icon recipe (`task-1717`)

## 0.26.1 — 2026-08-29

- Identify missing highlight range start (`task-1703`)

## 0.26.0 — 2026-08-29

- Redirect misplaced argument guesses (`task-1703`)

## 0.25.0 — 2026-08-29

- Record complete harness verification (`task-1703`)

## 0.24.0 — 2026-08-29

- Fold collapse and expand take --recursive, and a whole block opens at once (`task-1707`)

## 0.23.0 — 2026-08-29

- Terminal send and read take --tab, and naming a tab does not show it (`task-1705`)

## 0.22.0 — 2026-08-29

- Proportionate replies — status, action list and fold collapse answer one question at a time (`task-1704`)

## 0.21.0 — 2026-08-29

- Normalize MCP names and expose grouped arguments (`task-1703`)
- Tab and Space indent the selection, and the panel header keeps the normal cursor (`task-1747`)

## 0.20.0 — 2026-08-28

- The HTML plugin, and the markup a tokeniser could not read (`task-1694`)

## 0.19.4 — 2026-08-28

- Fix saved-state undo and hypothetical completion (`task-1702`)

## 0.19.3 — 2026-08-28

- No ticketed work; a rebuild of the version before it.

## 0.19.2 — 2026-08-27

- Cover compact debug command replies (`task-1700`)
- Cover proportionate debug reply shapes (`task-1700`)

## 0.19.1 — 2026-08-27

- Foreground paused debugger state (`task-1700`)
- Tailor each debug reply envelope (`task-1700`)

## 0.19.0 — 2026-08-27

- Steer agents to Quill-native commands (`task-1699`)

## 0.18.0 — 2026-08-27

- The value under the pointer while a program is stopped (`task-1696`)

## 0.17.0 — 2026-08-27

- Watch an agent drive Quill, and write down what it did instead (`task-1695`)
- The screen-description finding was raised and not taken (`task-1695`)
- A panel is dragged to an edge of the window and snaps there (`task-1697`)

## 0.16.0 — 2026-08-26

- The gutter lines up with the text, and a window comes back where it was left (`task-1693`)

## 0.15.1 — 2026-08-26

- No ticketed work; a rebuild of the version before it.

## 0.15.0 — 2026-08-26

- Two buttons at the top right, and debugging that works out of the box (`task-1692`)

## 0.14.2 — 2026-08-26

- The command channel answers a window that is not drawing, and says so when it cannot (`task-1691`)

## 0.14.1 — 2026-08-26

- Do not paint an inline value the debugger could not read (`task-1689`)

## 0.14.0 — 2026-08-26

- Breakpoints, stepping and inspection, over the Debug Adapter Protocol (`task-1689`)

## 0.13.0 — 2026-08-26

- Collapse and expand blocks, with the line numbers kept right (`task-1686`)

## 0.12.0 — 2026-08-26

- TDD for debugging — breakpoints, stepping and inspection over DAP (`task-1687`)
- Restore markdown.rs mistakenly committed as markdown/old.rs (`task-1687`)
- Rewrite the Markdown preview as a real parser, and let it be read (`task-1685`)

## 0.11.1 — 2026-08-26

- A run keeps what its program printed (`task-1684`)

## 0.11.0 — 2026-08-26

- Run configurations, a run tile and a run widget (`task-1684`)

## 0.10.0 — 2026-08-26

- Rename a terminal tab, drag one along the strip, and answer a modal with Enter (`task-1682`)

## 0.9.1 — 2026-08-26

- Asking the delete question no longer reports a deletion (`task-1681`)

## 0.9.0 — 2026-08-26

- Delete a file, save a tab on close, and move a file with its references (`task-1681`)

## 0.8.0 — 2026-08-26

- Run configurations TDD; task-1684 filed for the implementation (`task-1683`)
- Completing an import offers the project's files and what they export (`task-1680`)

## 0.7.1 — 2026-08-26

- The folder on the command line is resolved to a real path (`task-1679`)

## 0.7.0 — 2026-08-26

- An MCP server, generated from the command catalogue (`task-1679`)

## 0.6.0 — 2026-08-26

- The TDD for auto-complete (`task-1677`)
- Auto-complete, a list of names offered under the caret (`task-1678`)

## 0.5.0 — 2026-08-26

- Go to definition, find all references and rename (`task-1676`)

## 0.4.2 — 2026-08-26

- The TDD for go to definition, find all references and rename (`task-1675`)

## 0.4.1 — 2026-08-26

- The README says how Quill is built, and how a plugin works (`task-1674`)

## 0.4.0 — 2026-08-26

- The two halves scroll together, tabs are dragged, and a document has a scrollbar (`task-1673`)

## 0.3.1 — 2026-08-25

- A zoom that keeps the line you were reading where it was (`task-1672`)

## 0.3.0 — 2026-08-25

- A CSS plugin, and Ctrl+C that interrupts in the terminal (`task-1671`)

## 0.2.1 — 2026-08-25

- Record in the TDD what was built and what the release proved (`task-1667`)
- A terminal that opens in the project, running the shell you use (`task-1670`)

## 0.2.0 — 2026-08-25

- Go to File, Find in Files, movable modals, pictures in the preview (`task-1659`)
- A command line for Quill, and the rule that keeps it complete (`task-1661`)
- Mermaid diagrams, drawn in Rust rather than by mermaid.js (`task-1660`)
- Highlighting a passage, and the file beside the project that remembers it (`task-1663`)
- The explorer follows the tab, and the editing area splits into panes (`task-1664`)
- A frame costs what is on the screen, not what is in the file (`task-1666`)
- The About box, a real build date, and a one-command release (`task-1667`)
- Read the GitHub credential through a file, not a pipe (`task-1667`)

## 0.1.0 — 2026-08-25

- Get Quill running on Windows (`task-1648`)
- Line numbers, file tabs, an explorer menu, git and plugins (`task-1649`)
- An installer for Windows and macOS, from a folder of its own (`task-1650`)
- Let the desktop show through the window on Windows (`task-1652`)
- Stop the screenshot tests crashing by sharing graphics devices (`task-1654`)
- A documentation folder of captures of the running window (`task-1655`)
- Typing in a text box no longer types into the document too (`task-1656`)
- The text options behind one button, a global font, and zooming (`task-1657`)
- The window's own frame, a rail of panes, project state and pictures (`task-1658`)
