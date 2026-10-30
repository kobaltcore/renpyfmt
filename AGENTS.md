# AGENTS.md

This project is a source code formatter for Ren'Py and embedded Python. The Rust
workspace is a clean baseline for a fresh, syntax-first implementation. The
Ren'Py repository at `../renpy` is the source of truth for accepted syntax and
behavior; its runtime AST is not the formatter's source representation.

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
