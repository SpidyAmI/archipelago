# Result: Fix type mismatch on `Clue` in `src/chart/mod.rs:148`

## Changes Made
- Updated [Cargo.toml](file:///C:/Users/lovas/Documents/GitHub/archipelago/Cargo.toml#L11) so the `clues` dependency (`ap-2026-common-code-clues`) points to `branch = "main"` instead of `branch = "clues-feat-implementation"`, aligning it with the rest of the `Common_Code-AP_2026` dependencies and eliminating the duplicate `ap_2026_common_code_clues` crate versions in the dependency graph.

## Validation
- `cargo check`: The `E0308` type mismatch at `src/chart/mod.rs:148` is resolved. Note: `cargo check` now reports `E0004: non-exhaustive patterns: _ not covered` at `src/chart/mod.rs:146` because `IslandResponse` is `#[non_exhaustive]`.
- `cargo fmt --all -- --check`: Passed (exit code 0).

## Questions & Answers
- None.
