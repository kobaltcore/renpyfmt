# renpyfmt

A source-preserving formatter for Ren'Py script.

## Supported syntax

The formatter targets Ren'Py 8.6.2. It supports script flow and menus, dialogue,
labels and calls with signatures/arguments, declarations and initialization,
embedded Python, visual and audio statements, styles, translations, and script
directives. It also supports built-in ATL, Screen Language 2, layered images,
and test language. See the [coverage checklist](docs/standard-script-coverage.md)
for variants, reference pointers, and verification boundaries.

Python source is validated and retains its spelling; Python formatting is not
implemented yet. Dialogue strings retain their quote style, escapes,
interpolation, and contents. Formatting normalizes supported statement spacing,
block indentation, blank-line separation, and the final newline. Whitespace inside
opaque expressions, literals and Python suites is preserved where required.
The formatter puts exactly one blank line after dialogue and menu captions.
ATL, screen, layered-image, and test-language statements format block
indentation and comments while preserving spacing within each statement.

The CLI automatically discovers literal creator-defined statement registrations
in earlier game scripts. Matching statements and their bodies are copied
verbatim, including registrations that replace a built-in statement. Discovery
never runs project Python. On a parse diagnostic, the formatter leaves the
affected file unchanged.

## Usage

```sh
renpyfmt format story.rpy
renpyfmt check story.rpy
renpyfmt format game/
renpyfmt check game/
renpyfmt format - < story.rpy
renpyfmt check - --stdin-filename story.rpy < story.rpy
```

`format` replaces each changed file atomically, retaining its permissions.
With `-`, it reads stdin and writes formatted source to stdout instead.

Both commands accept one file or recursively process regular `.rpy` files in a
directory. They skip symlinks during discovery and reject a symlink passed
directly. If an individual file fails, processing continues with the remaining
files and the command exits with status `2`.

`check` never writes source files and exits with:

- `0`: all files are already formatted or no files were discovered
- `1`: at least one file would change and there were no errors
- `2`: invalid/unsupported syntax, usage error, or an I/O failure

`--stdin-filename` provides the filename shown in diagnostics. Supply the actual
game path to enable discovery for stdin. For directory inputs, run the formatter
on one game directory at a time.
There is no language server, editor extension, or release workflow.

## Workspace

- `crates/renpyfmt`: CLI, filesystem access, and safe writes.
- `crates/renpyfmt-core`: lossless lexing, typed source syntax, diagnostics,
  comment attachment, layout, and formatting without filesystem access.

Shared package metadata and dependency versions live in the root `Cargo.toml`.
Add crates when a concrete implementation needs a separate boundary.

## Design direction

The formatter preserves tokens, source ranges, comments, and literal spelling
in one typed syntax tree. The Ren'Py release pinned in the coverage checklist
defines the source grammar. The typed tree preserves syntax independently of
Ren'Py's runtime transformations.

Build complete vertical slices before expanding coverage. Keep each language
modular and introduce shared layout capabilities when implemented syntax needs
them.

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
