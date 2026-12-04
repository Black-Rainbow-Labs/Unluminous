# task-3224: Lean support and Lean notebooks (TDD)

The ticket asks for Lean support in Unluminous, including a Lean notebook that works like the Python
and Rust notebooks.

`tasks/task-2220-jupyter-notebooks-tdd.md` and `tasks/task-2229-notebooks-rust-and-completion-tdd.md`
are the designs this builds on: one document per notebook, cells behind `# %%` marker lines, and a
kernel reached through `kernel/bridge.py` running on the machine's own Python with `jupyter_client`.

Lean here means Lean 4. Lean 3 is end of life and nothing below reads it.

## 1. What exists for Lean

| Option | What it is | Verdict |
|---|---|---|
| **leanprover-community/repl** | The Lean community's REPL. JSON commands on standard input, JSON answers on standard output, each command run in a numbered environment that a later command can name. Tagged for every Lean release (`v4.36.0` builds against Lean 4.36.0). | **Used**, driven by a kernel Unluminous ships. |
| lean4_jupyter (pip) | A Jupyter wrapper kernel round the REPL. Last release 0.0.2 on 2024-11-12, tested with Lean 4.11 only, needs `repl` on `PATH`, answers no completion. | Rejected. It is unmaintained, and the REPL it expects has to be built by hand for each Lean version. |
| xeus-lean | A C++ xeus kernel with its main loop in Lean. No pip or conda package; built from source in about 30 minutes; documented for Linux and Docker only. | Rejected. Nothing to install on macOS or Windows. |
| Lean's language server (`lake serve`) | LSP over standard input and output, UTF-16 positions. | **Used** for `.lean` files, through the LSP client Unluminous already has. |

Measured on the MacBook Pro with Lean 4.36.0 from elan:

- `git clone --depth 1 --branch v4.36.0` of the REPL and `lake build` took 6.7 seconds.
- The REPL started and answered a cell holding a `def`, an `#eval`, a theorem proved by `sorry` and an
  unknown identifier in about 2 seconds. A later command naming `"env": 0` saw the `def`.
- The answer to one command is a JSON object followed by a blank line. It has `env`, `messages`
  (`severity`, `pos`, `endPos`, `data`) and `sorries` (`pos`, `goal`, `proofState`).
- The REPL runs `lean` to find the toolchain, so it fails with "could not execute external process
  'lean'" when elan's `bin` folder is not on `PATH`.
- A command that lists the environment's constants by prefix works only once the notebook has
  `import Lean` (or Mathlib, which imports it), because `CommandElabM` is not in `Init`. It answered in
  about 1 second with `import Lean`.

## 2. Lean files

A bundled language plugin, `crates/unluminous-app/plugins/lean/plugin.conf`, with an icon made the way
the other bundled icons are.

- `.lean` files are colored: Lean's keywords, the common tactics as builtins, `--` line comments,
  `/- -/` block comments, strings and numbers.
- `language.definers` names `def`, `theorem`, `lemma`, `abbrev`, `structure`, `inductive`, `class`,
  `instance` and `axiom`, so Go to Definition, Find References and the outline read Lean definitions.
- `language.server = lsp` with `language.server_command = lake` and `language.server_args = serve`.
  `lake serve` is Lean's own language server; in a folder with no Lake project it serves the file with
  the default toolchain. The LSP client already converts UTF-16 positions, because the server answers
  `positionEncoding` without UTF-8. `servers::language_id` answers `lean4`, the id Lean's VS Code
  extension uses.
- `lake` is found on `PATH` and, when it is not there, in `~/.elan/bin`, because a program started from
  the Dock does not get the login shell's `PATH` on macOS.

What the LSP client does today is completion and signature help. Diagnostics and Lean's goal view are
not drawn for any language yet; they are named in the plugin's `plugin.limitations`.

## 3. Lean notebooks

### 3.1 The kernel

Unluminous ships `crates/unluminous-jupyter/src/kernel/lean_kernel.py`, compiled into the binary with
`include_str!`. It is a Jupyter wrapper kernel on `ipykernel.kernelbase.Kernel`, so it runs on the same
Python that runs Python notebooks and needs nothing that a Python notebook does not already need.

It is registered as the kernelspec **`lean4`** (display name `Lean 4`, language `lean`) in the user's
Jupyter folder, with `kernel.json` naming the Python that installed it and
`{resource_dir}/lean_kernel.py`. Jupyter, VS Code and JupyterLab can then run a Lean notebook as well.

**Finding the toolchain.** The kernel looks for `lake` and `lean` on `PATH`, then in `~/.elan/bin`, and
puts that folder on the REPL's `PATH`. The project is the nearest folder above the notebook holding
`lakefile.lean`, `lakefile.toml` or `lean-toolchain`. `lean --version`, run in the project (or the
notebook's folder), says which Lean that folder uses, because elan reads `lean-toolchain`.

**Getting a REPL for that Lean.** REPLs are kept in `~/.unluminous/lean-repl/v<version>/`. The first
cell run with a Lean version that has no REPL there clones the REPL's matching tag and runs `lake
build`, printing what it is doing under that cell. That took 7 seconds on the Mac. A Lean version the
REPL has no tag for (a nightly) is refused with a sentence that names the version.

**Starting the REPL.** In a Lake project, `lake env <repl>` from the project folder, so `import
Mathlib` and the project's own modules resolve. Anywhere else, the REPL itself from the notebook's
folder.

### 3.2 State between cells

The REPL's environments are immutable and numbered, and a command names the one it runs in. Lean
reads a file from top to bottom, and a name defined twice is an error, so a notebook has to decide
what running a cell again means.

- A cell runs in the environment the previous run left, and its answer's `env` becomes the current
  one. A cell holding `import` lines runs with no environment, because the REPL accepts `import` only
  then; Lean requires imports at the top, so the first cell is where they go.
- The bridge sends the cell's id with each execute request, in the message metadata as `cellId`, the
  key JupyterLab uses.
- **Running a cell again rebases it.** The kernel remembers, for each cell id, the environment it ran
  on and the one it produced, and each environment's parent. When the cell's previous result is in the
  current environment's line of parents, the cell runs on the environment before its previous run, so
  editing `def f` and running that cell again redefines `f` with no "already declared" error. The
  cells run after it are then out of the line, and the kernel says so under the cell: "Ran on the state
  before this cell's last run. 2 cells run after it are no longer in scope; run them again."
- Run All works with this rule: the first cell rebases to the start, and every later cell's previous
  result is no longer in the line, so each runs on the one before it.
- Restart Kernel stops the REPL and forgets every environment.

### 3.3 Output

Each REPL message becomes output under the cell, in source order:

- `info` (what `#eval`, `#check`, `#print` and `#reduce` say) is standard output.
- `warning` is standard error, prefixed with its line and column in the cell.
- Each `sorry` adds its goal to standard error: `sorry at 3:26, goal: ⊢ f 1 = 2`.
- Any `error` makes the cell fail: the errors become one `error` output with `ename` `Lean error`, the
  first error as `evalue`, and every error with its line and column as the traceback. A failed cell
  skips the cells still queued, as a Python cell's exception does.

### 3.4 Variables, completion and inspection

- **Variables.** The bridge asks a Lean kernel for its variables with `:vars`, as it asks evcxr. The
  kernel answers one `name: type` line for every name defined by the cells in the current line of
  environments (found from the `def`, `theorem`, `abbrev`, `structure`, `inductive`, `class`,
  `instance` and `axiom` lines), with its type from `#check @name`. The bridge's existing `:vars`
  parser reads it.
- **Completion.** For the word before the caret (which may contain dots, such as `Nat.su`), the kernel
  asks the REPL for the constants with that prefix in the current environment when `Lean` is
  imported, and adds Lean's keywords, the common tactics and the names the notebook defined. Without
  `import Lean` the last three are the answer. A completion command never changes the current
  environment.
- **Inspection.** `inspect_request` on a name answers its `#check @name`.

### 3.5 Interrupt

Interrupting a cell stops the REPL, because a running Lean command cannot be cancelled. The cell ends
with `KeyboardInterrupt`, and the next cell starts a new REPL with no environment, which the kernel
says under that cell.

### 3.6 Installing

The kernel picker offers **Install the Lean kernel** when the chosen Python's Jupyter lists no kernel
whose language is `lean`, and the banner offers it when a notebook asks for `lean4` and it is not
installed (the bridge reports `missing = "lean"`). `unluminous-cli notebook kernel install-lean` does
the same for an agent. It runs in the run tile with the notebook's Python, which:

1. Installs `ipykernel` with pip if that Python has none.
2. Installs elan, Lean's toolchain manager, if neither `lake` nor `~/.elan/bin/lake` exists, with the
   official `elan-init.sh` (or `elan-init.ps1` on Windows) and the stable toolchain.
3. Writes the kernelspec: `kernel.json`, `lean_kernel.py` and a marker file `unluminous-lean-kernel`.
4. Builds the REPL for the default toolchain, so the first cell does not wait for it.

`kernel::lean_install_command` writes the embedded `lean_kernel.py` to Unluminous's quiet folder and
returns the command that runs the install script with that path.

**Keeping the installed kernel current.** When the bridge starts `lean4` and the spec folder has the
marker file, it writes the `lean_kernel.py` text the start command carries over the installed one when
the two differ. A newer Unluminous so updates the kernel without a second install, and a `lean4` spec
someone else installed is left alone.

### 3.7 Everything else a Rust notebook has

- `nbformat::Language::Lean`, `empty_for(Language::Lean)` writing the `lean4` kernelspec and
  `language_info` (`name` `lean`, `file_extension` `.lean`), `notebook new --language lean`, and
  **File -> New Lean Notebook**.
- `notebook_frame::notebook_extension` maps `lean` to `.lean`, so cells are colored, commented and
  completed as Lean.
- `notebook export lean` writes a `.lean` file with `-- %%` markers, and a Markdown export fences code
  as `lean`.
- Debug Cell stays Python only.

## 4. Tests

- `crates/unluminous-jupyter/tests/kernel.rs` gains a Lean test that starts the `lean4` kernel through
  the bridge, runs a `def` and an `#eval` in two cells, checks the second sees the first, checks an
  error cell fails with `Lean error`, runs the first cell again and checks there is no "already
  declared" error, and asks for the variables. It skips with a printed line when `lean4` is not
  registered or there is no Lean toolchain, and fails instead under `UNLUMINOUS_REQUIRE_KERNEL=1` only
  when `lean4` is registered.
- Unit tests for the new Rust: `Language::parse("lean")`, the Lean `empty_for`, `to_lean`, the
  picker's `offers_the_lean_kernel`, the Lean plugin loading and owning `.lean`.
- The kernel script has its own test run against the real REPL
  (`_agent_output/task-3224-lean/`), driven through `jupyter_client`.

## 5. What is not done

- Diagnostics and the goal view in `.lean` files, for the reason in section 2.
- Tactic mode cells (running a tactic against a `sorry`'s proof state). The REPL marks it experimental
  and it has no counterpart in a notebook cell.
- Debugging a Lean cell. There is no debugger for Lean.
