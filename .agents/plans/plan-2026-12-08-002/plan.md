# Plan: Align `src/chart/mod.rs` with `views` crate types

## Goal
Update `src/chart/mod.rs` so that it imports and uses the official types from the `views` crate (`Event`, `Rejection`, `Report`, `ShipView`, `SpectatorView`) instead of local placeholder structs, resolving all identified incongruences per the user's decisions.

## Decisions Agreed with User
1. **Internal ship status**: Rename the local `ShipStatus` enum to `InternalShipStatus` (keeping `moored: Option<MooringInfo>` and `outgoing_proposal: Option<ShipId>`) so it does not collide with `views::ShipStatus`, ready to be converted in `view_for`.
2. **Unrepresentable events**: Remove `Report` emissions for actions/transitions that have no variant in `views::Event` (`Action::Move` on clear water, `Action::ProposeAlliance`, and `advance_round` round/end-of-game notices), adding a `TODO` comment on `ProposeAlliance` to report the missing event to the WG.
3. **Bombard sinking events**: In `sink_ship` when `SinkingCause::Bombard { attacker }`:
   - Send `Event::Hit { target: victim, hull_left: 0 }` to `attacker`.
   - Send `Event::Inherited { from: victim, clues: stolen_clues }` to `attacker`.
   - Send `Event::Sunk { ship: victim, by: Some(attacker) }` to `attacker`, `victim`, `ex_ally` (if afloat), and all witnesses who can see `cleanup.position`.
   - When `SinkingCause::Rocks`: send `Event::Sunk { ship: victim, by: None }` to `victim`, `ex_ally` (if afloat), and all witnesses.
4. **Repaired hull field**: In `Event::Repaired { island, hull }`, pass the final updated hull value after capping at `self.params.hull_strength`.

## Changes
- `src/chart/mod.rs`:
  - Update imports: `use views::{Event, Rejection, Report, ShipView, SpectatorView};`.
  - Remove unused import `MoorResponse` for now (or keep until `validate` is implemented — remove to avoid unused-import warning).
  - Remove local placeholder definitions `Event`, `Rejection`, `Report`, and `impl Report`.
  - Make remaining local placeholders `pub struct GenError {}` and `pub struct Outcome {}` with doc comments (eliminating `private_interfaces` warnings).
  - Rename local `ShipStatus` to `InternalShipStatus` (and update all references).
  - Update `sink_ship`, `apply`, and `advance_round` to emit typed `views::Report { to, event: Event::... }`.
  - Use `self.afloat_ships()` cleanly where needed.
- Format code with `cargo fmt --all`.

## Validation
- Run `cargo fmt --all -- --check`.
- Run `cargo check`.
- Run `cargo clippy -- -W clippy::pedantic` and verify no new warnings were introduced.
