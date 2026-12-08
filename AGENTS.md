# AGENTS.md

This project is a source code formatter for Ren'Py and embedded Python. The Rust
workspace implements a syntax-first formatter. Use the Ren'Py release pinned in
the [coverage checklist](docs/standard-script-coverage.md) as the reference for
syntax and behavior. The local release SDK lives at `/Applications/renpy-sdk`.
The formatter's typed tree preserves source syntax independently of Ren'Py's
runtime AST.

## Architecture

- Preserve source ranges, comments, literal spelling, and explicit syntax in one
  typed syntax tree. Keep runtime lowering out of the formatting path.
- Keep the core independent of filesystem discovery, configuration loading, and
  file writes. Those concerns belong in the CLI.
- Build complete vertical slices before adding more language coverage or crates.
- Add dependencies only when an implemented capability needs them.

## Test Guidelines

- Use `cargo tarpaulin` to check code coverage once there is meaningful core
  behavior to exercise. Aim to cover important code paths.
- When fixing a bug, always write a regression test for the erroneous behavior.
- Use `cargo test --workspace` to run the full test suite after making changes.
- Test formatting through the production pipeline, including idempotence,
  reparsing, comment and literal preservation, and semantic equivalence.
