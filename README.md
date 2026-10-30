# renpyfmt

A source-preserving formatter for basic Ren'Py story scripts.

## Supported syntax

The MVP supports `define` and `default`, labels without parameters, narrator and
named-speaker dialogue, `jump`, `return`, `pass`, and standalone/trailing comments.
Python expressions are validated and retain their original spelling. Dialogue
strings retain their quote style, escapes, interpolation, and contents.

Formatting normalizes statement spacing, block indentation to four spaces,
blank-line separation, trailing whitespace, and the final newline. Formatting a
file twice produces the same output.

Unsupported or malformed syntax produces a diagnostic and leaves the file
unchanged. Menus, conditionals, loops, parameterized labels, embedded Python
statements/blocks, ATL, screens, and test language are not supported yet.

## Usage

```sh
renpyfmt format story.rpy
renpyfmt check story.rpy
renpyfmt format - < story.rpy
renpyfmt check - --stdin-filename story.rpy < story.rpy
```

`format` rewrites one regular file after successful parsing and formatting. It
replaces the file atomically, retaining its permissions. Symlinks are rejected.
With `-`, it reads stdin and writes formatted source to stdout instead.

`check` never writes source files and exits with:

- `0`: already formatted
- `1`: formatting would change the input
- `2`: invalid/unsupported syntax, usage error, or an I/O failure

`--stdin-filename` is optional and provides the filename shown in diagnostics.
The MVP accepts one input at a time and does not discover files or format Python
files. There is no language server, editor extension, or release workflow.

## Workspace

- `crates/renpyfmt`: CLI, filesystem access, and safe writes.
- `crates/renpyfmt-core`: lossless lexing, typed source syntax, diagnostics,
  comment attachment, layout, and formatting without filesystem access.

Shared package metadata and dependency versions live in the root `Cargo.toml`.
Add crates when a concrete implementation needs a separate boundary.

## Design direction

The formatter preserves tokens, source ranges, comments, and literal spelling in
one typed syntax tree. The Ren'Py reference implementation in `../renpy` defines
accepted syntax and behavior; runtime transformations do not belong in the
formatting representation.

Build complete vertical slices before expanding coverage. Next layers are
control flow and menus, Ruff-backed Python formatting, then ATL and screens.
Keep each language modular and introduce shared layout capabilities only when
implemented syntax needs them.

## Development

Use Rust 1.97 or later.

```sh
cargo run -p renpyfmt -- --help
cargo fmt --all --check
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo tarpaulin --workspace
```

Tests cover the production formatting path, idempotence, reparsing, source and
literal preservation, diagnostics, CLI exit codes, and non-destructive failures.

An optional read-only corpus test checks complete supported files and sampled
supported statement excerpts from a local Ren'Py project. Unsupported complete
files are counted as rejected, not as successfully formatted.

```sh
RENPYFMT_CORPUS=/path/to/game-project cargo test -p renpyfmt-core --test corpus -- --ignored --nocapture
```
