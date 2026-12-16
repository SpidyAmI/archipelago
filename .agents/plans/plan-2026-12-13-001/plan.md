# Plan: behaviour-transition mathematics

## Goal

Produce a mathematical decision framework for the four general behaviours
(`Prudent`, `Bold`, `Desperate`, `Opportunistic`) and for every transition between
them, without modifying source code owned by other contributors.

## Inputs

- `src/ship/docs/main.pdf` (game rules)
- `src/ship/docs/protocol_frozen.pdf` (shared types, clues, messages, geometry)
- `src/ship/docs/org.pdf` (organisation; only to check for extra constraints)
- `../../../src/ship/strategy/behaviour/mod.rs`, `macro_obj.rs`, `diplomacy.rs`
- `src/ship/belief.rs`, `mod.rs`, `navigation.rs`, `tactics/`

## Steps

1. Extract the rules that constrain behaviour: movement, wind, combat, hull,
   rocks, clue acquisition, declarations, round cap, information flow.
2. Replace the candidate-count ratio with the quantities that actually control
   the decision: remaining entropy, expected rounds to certainty, expected
   rounds to guess, remaining rounds, survival/hull, and race pressure.
3. Derive the information-rate and race/survival model, including when risk is
   worth taking and when it is not.
4. Model brute-force guessing as a minimum-latency route problem, including
   travel and the public-information cost of a wrong declaration.
5. Model opportunistic attacks: pinning, one-shot kills, stolen clues, trust.
6. Enumerate all directed transitions among the four behaviours, including the
   ones missing from the current skeleton, and give entry/exit conditions.
7. Give a centralised decision algorithm with hysteresis, numerical examples,
   validation suggestions, and code-level notes.
8. Write `analysis.md` and `result.md`; do not edit `src/`.

## Deliverables

- `.agents/plans/plan-2026-12-13-001/analysis.md`
- `.agents/plans/plan-2026-12-13-001/result.md`
