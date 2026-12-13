# Result: behaviour-transition mathematics

## Changes made

No source files were modified. The work is an analysis document for the team.

Created:

- `.agents/plans/plan-2026-12-13-001/initial-prompt.md`
- `.agents/plans/plan-2026-12-13-001/plan.md`
- `.agents/plans/plan-2026-12-13-001/analysis.md`
- `.agents/plans/plan-2026-12-13-001/result.md`

## Sources inspected

- `src/ship/docs/main.pdf`: game rules, round loop, combat, hull, rocks, Clues,
  Islands, victory, determinism.
- `src/ship/docs/protocol_frozen.pdf`: `Clue`, `Action`, `Event`, `ShipView`,
  `ShipStatus`, `Params`, `IslandResponse`, `Report`, conflict order.
- `src/ship/docs/org.pdf`: checked for extra constraints on Ship behaviour; none
  beyond the Main/Protocol documents.
- `../../../src/ship/strategy/behaviour/mod.rs`, `macro_obj.rs`, `diplomacy.rs`
- `src/ship/belief.rs`, `mod.rs`, `navigation.rs`, `tactics/`
- Shared crates under `~/.cargo/git/checkouts/.../views` and `islandtrait` to
  confirm that `ShipView` exposes visible ship positions but not their hulls,
  and that `IslandResponse` can be `Wait(n)`, `Respond`, `Refused`, or
  `NothingMore`.

## Validation performed

1. Extracted the PDFs with `pdftotext -layout` and checked the relevant rules:
   - one action per round, one cell per move, upwind costs two;
   - bombard range 2, vision range 6, damage 1, hull 3, rock damage 2;
   - declare names the current cell and a wrong declaration is public;
   - a chase preserves distance;
   - sinking inherits all Clues without provenance;
   - leaving an Island resets the wait;
   - ranking is by full-strength Clues.
2. Computed the information tables in `analysis.md` with a small Python script
   (`H = log2(n)`, `g = log2(N0)/I`, `T = c * H / g`) for `N0 = 10, 30, 435,
   469, 10,000` and several `n`, `c` values. The tables match the script output.
3. Checked the Prudent/Bold crossover algebra:
   `λ_r* = λ_P (r - s)/(s - 1)` with `s = v_B/v_P`, `r = λ_B/λ_P`.
   Verified numerically for `(s,r) = (1.5,2)`, `(1.2,3)`, `(2,1.5)`.
4. Checked Rust trait bounds for the code notes:
   `f32::from(u64)`, `f32::from(u32)`, and `f32::from(usize)` do not compile in
   this toolchain; `as f64` / `as f32` is required. This is noted in the
   analysis but no code was changed.
5. Confirmed `ShipView` contains `ship_position: ShipInfo<Cell>` (visible
   positions only) and `ship_status: ShipStatus` for own ship, not rival hulls;
   `Event::Hit`/`StruckRock` are the observable damage signals.

## Direct answer to the question

The cell-count ratio is not a valid transition variable. The decision should be
based on:

- remaining information `H = log2(n)`;
- expected rounds to certainty `T_gather`, to brute force `T_guess`, and to
  steal `T_steal`;
- remaining rounds `L`;
- hull/fragility `h` and escape routes;
- race hazard `λ_r`;
- transient opportunity value.

The four behaviours are best understood as:

- **Prudent**: low variance, low death hazard, slower information rate. Use when
  survival is critical or when you are ahead and on track.
- **Bold**: the balanced default. Use when on track, not threatened, and not so
  far ahead that risk is unnecessary.
- **Opportunistic**: a short, targeted high-variance deviation for a specific
  event (enemy at 1 hull after a rock, pinned target, two enemies fighting).
  Use only when the target is pinned or one-shot; a mobile target cannot be
  caught because a chase preserves distance.
- **Desperate**: the deadline condition. Use when no safe plan can finish within
  `L`, not merely when hull is low or Clue count is low.

The full pairwise conditions, formulas, numerical examples, and a centralised
decision algorithm are in `analysis.md`.

## Assumptions and open questions

- `N0` is assumed to be the size of the initial candidate set, not every water
  cell. If `starting_clear_cells` counts all clear water, `H0` and `g` will be
  wrong; use the initial valid-treasure-cell count.
- `c` (rounds per Clue) is an estimate. The numerical examples use `c = 10` for
  the default map, `c = 20` for a 10,000-cell map, and `c = 3-5` for tiny maps.
  These are illustrative; the real values depend on Island placement and wind.
- `λ_r` is not directly observable; the analysis uses a time/evidence-based
  prior. The team should calibrate it with simulations/playtests.
- The utility function is not specified in the code. If only first place
  matters, `Desperate -> Prudent` has little value; if ranking matters, it does.
- The exact revisit cost for a weakened Clue depends on Island policy and the
  protocol's wait-reset rule; the analysis treats it as a new wait plus travel.
- No source code was changed, so no `cargo fmt`/`clippy` run was needed for the
  analysis. The existing skeleton has pre-existing compile issues noted in
  `analysis.md` (`f32::from(u64)`, `Vec(ShipId, Cell, u8)`, empty `if`), which
  are the team's to fix.
