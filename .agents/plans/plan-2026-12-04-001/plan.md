# Plan: Fix type mismatch on `Clue` in `src/chart/mod.rs:148`

## Problem
`cargo check` fails with `E0308: mismatched types` at `src/chart/mod.rs:148` (`owned_clues.insert(clue)`):
- `owned_clues` expects `ap_2026_common_code_clues::Clue` from the `main` branch of `Common_Code-AP_2026`.
- `clue` (returned by `island::ask_clue`) or `owned_clues` comes from two different git revisions of `ap-2026-common-code-clues` because `Cargo.toml` pins `clues` to `branch = "clues-feat-implementation"` while all other `Common_Code-AP_2026` dependencies use `branch = "main"`.

## Steps
1. Update `Cargo.toml` line 11 so `clues` uses `branch = "main"` (matching the other `Common_Code-AP_2026` dependencies).
2. Run `cargo check` to verify the type mismatch is resolved.
3. Run `cargo fmt --all -- --check` to ensure formatting passes.
4. Write `result.md` with the changes and validation results.
