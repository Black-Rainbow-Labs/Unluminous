# task-3624: Rattle support

## What Rattle is

Anthropic published Rattle on GitHub (`github.com/anthropics/rattle`) on 2026-12-17 as a research preview
under the Apache 2.0 license. It is a Rust-like language whose functions carry contracts, and its
compiler proves that the x86-64 Linux executable it produces keeps them.

What matters for an editor, read from the repository's `README.md`, `rattle/docs/GUIDE.md`,
`rattle/docs/REFERENCE.md` and `antt/docs/primer.md`:

- **Two languages, two extensions.** Code and its contracts are in `.rt` files under a crate's `src/`.
  The specifications under `specs/` and the proofs under `proofs/` and `lemmas/` are written in AnTT, a
  proof assistant shipped in the same repository, in `.antt` files.
- **A `.rt` file is Rust with a few more words.** The syntax, the type system and the standard library
  follow Rust. The additions are the contract clauses after a signature (`requires { P }`,
  `ensures { Q }`, `total_if`, `panics_only_if`, `canceled`, `always`, `spec`, and the `requires*` and
  `ensures*` forms), `ghost` fields, parameters and blocks, `prove! { .. }` in a body, attributes such
  as `#[total]`, `#[never_panics]`, `#[unconfined]` and `#[partial]`, and library types such as
  `Slot`, `Seen`, `Model`, `Simd` and `MaybeNan`.
- **The text inside a clause's braces is AnTT**, with Unicode notation: `≡` for equality, `×` for and,
  `⊎` for or, `→` for implies, `λ x. e` for a function, `ℕ` and `ℤ` for the numbers, `⊤` and `⊥`.
- **A `.rs` file in a Rattle crate is the Rust dialect.** It is Rust, and stays with the Rust plugin.
- **AnTT** has comments `-- …` and `{- … -}`, layout by indentation, and the reserved words `data record
  deriving module where use mod pub package open as unfoldable abbrev axiom unfold unfolding ruleset
  mutual infix infixl infixr elim let in do λ Type 𝕀 𝔽 coe fcoe tcoe hcom com`. `from` begins an import.
  A name is any run of characters other than spaces and `( ) { } ⦃ ⦄ . ; , @ " « »`, so `max-needs`,
  `if-x-y` and `const'` are single names, and operators need spaces round them. Proofs call tactics
  (`grind_qf`, `simp`, `rw`, `omega`, `search`, `cc`, `assumption`) as ordinary terms.
- **The toolchain runs on x86-64 Linux only**, built from source in four to six hours with Bazel. There
  is no language server, no debugger line information ("executables have function names but no line or
  unwind tables") and no package manager.

## What Unluminous does

Two bundled language plugins, both data, in the shape every other language plugin has:

| Plugin | Claims | Reads |
|---|---|---|
| `rattle` (Rattle) | `.rt` | Rust's keywords, comments, strings, numbers, imports, definers and structural keys, plus Rattle's clause words as keywords, Rattle's library types and `prove` as builtins, and AnTT's Unicode operators inside the clauses as operators. |
| `antt` (AnTT) | `.antt` | `--` and `{- -}` comments, the reserved words, `from`, `instance` and `pattern` as keywords, the common tactics and prelude names as builtins, `-` and `'` as part of a name, and the Unicode operators. |

With the two plugins on, a `.rt` file and a `.antt` file are colored in the Dracula scheme, get their icon in
the explorer and the tabs, are named in the status bar, are offered no prose formatting, and get
Go to Definition, Find References, Rename, completion from the file's and the project's names, the
comment toggle, folding and import completion (`.rt` only, the Rust path family with `.rt` and `.rs`
modules and `lib`, `main` and `mod` as index files). Switching a plugin off withdraws all of it, as for any
language plugin. An agent reaches all of it through the commands that already exist (`editor`, `search`,
`fold`), because none of it is new machinery.

Places that need a line each, because they are tables kept beside the manifests:

- `services/plugins/bundled.rs`: the two entries in `ALL`, and the tests' lists of new plugins.
- `services/file_kind.rs`: `rt` and `antt` in `TEXT_EXTENSIONS` (so a file opens as text without being
  sniffed) and in `kind_by_extension` (`Rattle`, `AnTT`), which
  `every_file_a_new_plugin_claims_is_named_in_the_status_bar` checks.

## Decisions

- **Two plugins, not one.** A plugin has one grammar, and the two languages disagree on comments (`//`
  against `--`), on what a name is (`-` is part of an AnTT name and an operator in Rattle) and on
  keywords. A `.rt` clause holds AnTT, but the tokenizer has no embedded language seam outside markup
  languages, and the clause text is mostly names and Unicode operators, which the `rattle` grammar
  colors well enough by adding the operators.
- **`result` is not a builtin.** It names the return value inside `ensures`, but it is an ordinary
  variable name in the rest of the code, and a word list cannot tell the two apart.
- **No language server.** None exists for Rattle or AnTT. `language.server` is left out, so completion is
  the syntactic tier.
- **No `run.project`, no `run.file`, no `debug.adapter`.** The compiler is a Linux binary driven by Bazel,
  built from source, and its executables have no line tables. A run configuration a person writes
  (`bazel run //pkg:target`) still works in the run tile on a Linux machine. Offering a Run or Debug button
  on Windows or macOS would offer something that cannot work.
- **No notebook kernel.** There is no Jupyter kernel for Rattle or AnTT.
- **Icons are drawn, not rendered.** A generic mark for each (three rattle segments for Rattle, a `λ`
  for AnTT), not Anthropic's branding. Each plugin folder has an `icon.md` saying how it was made.

## Limits, stated in the manifests

- A clause's AnTT is colored by the Rattle grammar: its operators are operators and its words are plain
  names, and an AnTT keyword such as `λ` or `elim` inside a clause is colored only where the Rattle list
  names it (`λ` is).
- Rust's own limits carry over: a nested block comment is not followed and a raw string with hashes is a
  plain string.
- In AnTT, a nested block comment is not followed either, and a definition is a name at the start of a
  line with a signature after it, which the keyword reading does not see. `data`, `record` and `mod`
  declarations are found.

## Tests

- `bundled.rs`: `.rt` and `.antt` files go to the right plugin and are colored by a grammar; both are named
  in the status bar and are not prose; a line of each is colored as the description says (clause words,
  `#[total]`, `≡`, `--` comments, `{- -}` comments, a hyphenated AnTT name as one word); Rattle's definers
  find a `fn`, a `struct` and a `ghost` member, and AnTT's find a `data` and a `record` type.
- The window suite, which builds every plugin's icon into the accepted pictures where plugins are listed.

## Not included

- Checking proofs or showing goals: that needs the Rattle toolchain, which does not run on Windows or macOS.
- An AnTT grammar inside `.rt` clauses.
