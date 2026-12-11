# Result: `Report` Messages in `Chart::apply()`

## Changes Made
Updated `Chart::apply()` in `src/chart/mod.rs` to emit `Report` messages for all remaining `Action` variants according to `main.pdf` and `protocol-1.pdf`:
- `Action::Bombard { target }`:
  - Notifies the attacker (`action.0`) with whether the shot hit, the target's remaining hull, and whether it sank (or if it missed).
  - Notifies the victim (`target`) and all afloat onlookers that can see the victim's cell (directly or via ally's vision) with who fired (`action.0`) and whether the target sank.
- `Action::ProposeAlliance { to }`: Notifies `action.0` and `to`.
- `Action::AcceptAlliance { proposer }`: Notifies all ships (Exception #1).
- `Action::BreakAlliance`: Notifies all ships (Exception #1).
- `Action::Declare`: Notifies all ships with the named cell (Exception #2).

## Validation Performed
- `cargo check`: Passed (0 errors).
- `cargo fmt --all`: Passed.
- `cargo test`: Passed.

## Questions & Answers
- User requested a plan for adding `Report` messages to `apply()` based on `main.pdf` and `protocol-1.pdf` without modifying anything else, and approved `implementation_plan.md`.
