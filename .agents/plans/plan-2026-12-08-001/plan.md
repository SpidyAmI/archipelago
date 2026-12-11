# Plan: Integrate `sink_ship()` in `Action::Move` and `Action::Bombard`

## Goal
Ensure `WorldChart::apply()` in `src/chart/mod.rs` calls `self.sink_ship(...)` when a ship sinks during `Action::Move` (hitting `Terrain::Rocks`) and `Action::Bombard` (hull reaching 0).

## Steps
1. Verify `Action::Bombard` in `src/chart/mod.rs`: `self.sink_ship(target, SinkingCause::Bombard { attacker: author }, &mut report_apply)` is already integrated.
2. Update `Action::Move { to }` in `src/chart/mod.rs`:
   - After moving the ship to `to` (and leaving any berth), check `self.map.terrain(to) == Some(Terrain::Rocks)`.
   - If so, call `self.sink_ship(author, SinkingCause::Rocks, &mut report_apply);`.
   - Otherwise, push the normal move `Report`.
3. Run `cargo fmt --all` and `cargo check` (noting any pre-existing unrelated errors in other modules).
4. Write `result.md`.
