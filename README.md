# renpyfmt

An opinionated source code formatter for Ren'Py, starting a fresh implementation.
The previous parser, formatter, language server, and VS Code extension have been
removed. Formatting is not implemented in this baseline.

## Workspace

- `crates/renpyfmt`: command-line shell, currently providing help and version output.
- `crates/renpyfmt-core`: library for source-preserving parsing and formatting;
  currently contains only crate documentation.

Package metadata and shared dependencies live in the root `Cargo.toml`. Add
crates when a concrete implementation needs an independently maintained boundary.

## Design direction

- Preserve tokens, source ranges, comments, and literal spelling in one typed syntax tree.
- Follow the grammar and behavior of the Ren'Py reference implementation in `../renpy`.
  Keep runtime transformations out of the formatting representation.
- Keep script, screen language, ATL, and test-language parsing modular, with
  explicit boundaries for embedded Python.
- Use Ruff for Python formatting and evaluate its layout engine for Ren'Py output
  when those capabilities are implemented.
- Keep filesystem discovery, configuration loading, and writes in the CLI;
  the core operates on source text.
- Build complete vertical slices, starting with dialogue and labels. Require
  idempotence, reparsable output, comment and literal preservation, and semantic
  equivalence as each slice is added.

## Development

Use Rust 1.97 or later.

```sh
cargo run -p renpyfmt -- --help
cargo fmt --all --check
cargo check --workspace --all-targets
cargo test --workspace
```

The CLI has no formatting commands yet and does not read or rewrite source files.
There is no release or publishing workflow in this baseline.
