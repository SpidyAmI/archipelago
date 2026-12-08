# Result: Align `src/chart/mod.rs` with `views` crate types

## Changes Made
- [src/chart/mod.rs](file:///home/francesco/Documenti/GitHub/archipelago/src/chart/mod.rs):
  - Imported official `Event`, `Rejection`, `Report`, `ShipView`, and `SpectatorView` from `views`.
  - Removed local stub definitions for `Event`, `Rejection`, `Report`, and `impl Report`, and removed unused `MoorResponse` import.
  - Marked remaining local placeholders (`GenError`, `Outcome`) as `pub` with doc comments (eliminating all `private_interfaces` warnings).
  - Renamed local `ShipStatus` to private `InternalShipStatus` (and `MooringInfo` to private) to avoid colliding with `views::ShipStatus`.
  - Updated `sink_ship` to emit:
    - `Event::Hit { target: victim, hull_left: 0 }` and `Event::Inherited { from: victim, clues }` to `attacker` on `Bombard`.
    - `Event::Sunk { ship: victim, by }` to `attacker` (on `Bombard`), `victim`, `ex_ally` (if afloat), and all witnesses who can see `cleanup.position`.
  - Updated `apply` to emit typed `views::Event` variants (`StruckRock`, `Moored`, `Repaired` with updated final `hull`, `Visitors`, `Answered`, `Hit`, `Fired`, `Missed`, `AllianceFormed`, `AllianceBroken`, `Declared`) and removed unrepresentable reports (`Move` on clear water, `ProposeAlliance` with a `TODO(WG)` comment).
  - Simplified `advance_round` to advance round, advance islands, update `game_end`, and return `Vec::new()`.
  - Ran `cargo fmt --all`.

## Validation Performed
- `cargo fmt --all -- --check`: passed (exit code 0).
- `cargo check`: passed (exit code 0, 0 `private_interfaces` warnings, 0 `unused_imports` warnings; 19 remaining warnings are `dead_code` / `unused_variables` for unimplemented `todo!()` methods).
- `cargo clippy -- -W clippy::pedantic`: passed (warnings reduced from 96 to 36).

## Questions and Answers
1. **Conflitto di nome/struttura con `views::ShipStatus`?**  
   *Risposta*: Tenere lo stato interno rinominato (`InternalShipStatus`) e convertirlo in `views::ShipStatus` in `view_for`.
2. **Come gestire `Move` su acqua libera, `ProposeAlliance` e `advance_round` senza varianti in `views::Event`?**  
   *Risposta*: Rimuovere i `Report` non rappresentabili in `views::Event` e mettere un `TODO` per `ProposeAlliance` da segnalare al WG.
3. **Quando `Bombard` affonda una nave, quali `Event` inviare all'attaccante?**  
   *Risposta*: Inviare `Hit { target, hull_left: 0 }` + `Inherited` ad `attacker`, e `Sunk { ship, by: Some(attacker) }` ad `attacker` + `victim` + `witnesses`.
4. **Cosa mettere nel campo `hull` di `views::Event::Repaired { island, hull }`?**  
   *Risposta*: Il valore finale dello scafo dopo la riparazione (coerente con `hull_left` in `Hit`).
