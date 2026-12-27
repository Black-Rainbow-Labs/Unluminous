# unluminous-shell

The window Unluminous is drawn in, with no editor in it: a frameless, transparent window with its own title bar, three
themes, the controls and dialogs, docking, a text renderer and a test harness. Any application of Black Rainbow Labs can
be built on it.

`cargo run -p unluminous-shell --example blank_window` opens the smallest application there is.
`examples/blank_window.rs` is the whole of it and is the file to copy. `-- --player` opens it playing a video and
`-- --chat` with a chat, which are the two crates built on this one:

- `unluminous-webview`: web pages in the window, media served to them from memory, and a player.
- `unluminous-chat-pane`: a conversation with a model.

The example can also be driven by an agent, through `crates/unluminous-control`, which the shell itself does not depend on.

## Depending on it from another workspace

By git revision, from the Unluminous repository. A release's commit is the one to name.

```toml
[workspace.dependencies]
unluminous-shell = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }

# Cargo reads `[patch]` from the workspace being built and from nowhere else, so the two patched crates this one is
# built against have to be named again here. Without `egui-wgpu` the build fails: `window::run` sets a field the
# published crate does not have. Without `wgpu-hal` it builds, and a process with several graphics devices, which
# every window test is, can stop with a bad pointer.
[patch.crates-io]
egui-wgpu = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }
wgpu-hal = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }
```

`unluminous-webview`, `unluminous-chat-pane` and `unluminous-chat` are named the same way. Use the same revision in all
of them. The shell pins the versions of `egui-wgpu` and `wgpu-hal` that are patched, so a new
lock file picks those rather than a newer release the patch would not apply to. If Cargo prints `Patch ... was not used
in the crate graph`, that has gone wrong and the build is not the one described here.

**Use `unluminous_shell::egui`, `unluminous_shell::eframe` and `unluminous_shell::rux`** rather than depending on them
again, so there is one version of each. `vello_cpu` has to keep its `multithreading` feature off: egui draws its own text with the same
crate, and turning that feature on stops it.

The repository is private, and Cargo's own git client cannot sign in to it. In the workspace's `.cargo/config.toml`:

```toml
[net]
git-fetch-with-cli = true
```

A crate that only draws adds nothing else. One that tests its windows adds the harness to its dev dependencies:

```toml
[dev-dependencies]
unluminous-shell = { workspace = true, features = ["testing"] }
```

## Saying which application it is

`product::Product` holds the name, the id, the prefix of the environment variables, the version, the mark on the
application menu and the addresses updates are looked for at. `window::run` takes one and installs it for the process.

| Field | Unluminous passes | What it decides |
|---|---|---|
| `name` | `Unluminous` | The window's title, the application menu, the themes' names, the settings folder on Windows and macOS |
| `id` | `unluminous` | The themes' keys (`unluminous/dark`), the settings folder on Linux |
| `env_prefix` | `UNLUMINOUS` | `UNLUMINOUS_SCHEDULING`, `UNLUMINOUS_FRAME_TRACE` and the rest |
| `version` | the workspace's | The crash log and the frame trace |
| `mark` | `icons/logo/logo.png` | The picture the application menu is drawn as |
| `updates` | unluminous.com and GitHub | Where a newer version is looked for |

Everything that writes to the disk or holds a secret takes the product, a folder or a service name as an argument:
`services::disk::settings_folder`, `services::crash_log::install`, `services::keychain::Keychain`. Nothing there falls back
to Unluminous's.

## What is generic

- **Menus**: `menu::Menu<A>` over the application's action type. The title bar, the right click menus
  (`controls::menu_rows`) and the command palette all answer with an `A`.
- **The rail**: `activity_bar::Entry<A, P, T>` over the action, the panel and the tool a button stands for.
- **The dock**: `dock::Layout<P, N>` over an enum that implements `dock::DockPanel`, with `N` places.
- **Notices**: `toast::Toasts<A>` over what their buttons ask for.
- **The theme**: `theme::Theme::extension` carries one value of the application's own type. Unluminous keeps the colors of
  code there.
- **The test harness**: `testing::harness` over the application type, and `testing::source_rules`, which reads a crate's
  source and fails when a component names a color of its own.

## What is not here

The editor, the terminal, git, plugins, and anything that knows what a file is. Unluminous keeps the colors of code, the
mark in front of a file, and which color a git status is. **The colors themselves are in the palette**, `git_added`,
`git_modified` and `git_untracked` among them, because the shell's own controls and rendered Markdown draw with them and
a palette with some of its roles somewhere else would be two palettes.

## Its tests

`cargo test -p unluminous-shell --features testing`. `tests/blank_window.rs` needs a graphics card and compares pictures
with `tests/snapshots`; `UPDATE_SNAPSHOTS=1` accepts new ones, after somebody has looked at them.
