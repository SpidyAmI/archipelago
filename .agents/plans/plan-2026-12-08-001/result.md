# Result

## Changes Made
- [src/chart/mod.rs](file:///home/francesco/Documenti/GitHub/archipelago/src/chart/mod.rs):
  - Imported `Terrain` from `geometry`.
  - In `WorldChart::apply()` under `Action::Move { to }`, added a check for `self.map.terrain(to) == Some(Terrain::Rocks)`: if true, calls `self.sink_ship(author, SinkingCause::Rocks, &mut report_apply);`, otherwise pushes the normal move `Report`.
  - Verified `Action::Bombard { target }` already calls `self.sink_ship(target, SinkingCause::Bombard { attacker: author }, &mut report_apply);` when `sunk` is true.

## Validation
- `cargo fmt --all`: passed (exit code 0).
- `cargo check`: no errors in `src/chart/mod.rs`; fails only on a pre-existing unrelated error in `src/admiralty/mod.rs:1` (`cannot find trait Chart in this scope`).

## Questions & Answers
1. **Q:** "come devo usare sink_ship() per poi usarla in apply() e come la devo usare?"
   **A:** Explained the signature of `WorldChart::sink_ship`, its parameters (`victim`, `cause: SinkingCause`, `report_apply: &mut Vec<Report>`), how to call it in `apply()`, and its automatic cleanup/reporting behavior.
2. **Q:** "hai cambiato qualcosa nel codice ?"
   **A:** Confirmed no code had been modified at that point.
3. **Q:** "Integrami in Move e in Bombard la funzione sink_ship()"
   **A:** Integrated `sink_ship()` in `Action::Move` for `Terrain::Rocks` and confirmed it is already integrated in `Action::Bombard`.
