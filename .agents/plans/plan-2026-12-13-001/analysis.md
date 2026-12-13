# Behaviour transitions: a mathematical decision framework

Scope: the four general behaviours in `../../../src/ship/strategy/behaviour/mod.rs`
(`Prudent`, `Bold`, `Desperate`, `Opportunistic`). This document derives when a
transition makes sense from the rules in `src/ship/docs/`, not from intuition
about cell counts. It does not modify any source file.

Notation used throughout:

| Symbol | Meaning |
|---|---|
| `N0` | number of cells that could hold the Treasure when the game starts (the initial candidate set, **not** every water cell) |
| `n` | current number of candidate cells (`valid_treasure_cell.len()`) |
| `H(n)` | remaining uncertainty in bits, `log2(max(n,1))` |
| `H0` | initial uncertainty, `log2(N0)` |
| `I` | number of Islands, hence number of Clues in the world |
| `g` | expected information per full-strength Clue, in bits |
| `k` | expected number of full-strength Clues still needed, `H / g` |
| `L` | rounds left, `round_cap - current_round` |
| `h` | hits until death, `ceil(hull / bombard_damage)` |
| `c` | expected rounds to acquire one useful Clue (travel + moor + wait + risk) |
| `T_gather` | expected rounds to reach certainty by acquiring Clues |
| `T_guess` | expected rounds to find the cell by declaring on candidates |
| `T_steal` | expected rounds to get enough information by sinking a rival |
| `T_win` | best expected rounds to be standing on the Treasure and able to declare |
| `λ_d` | your death hazard per round under a behaviour |
| `λ_r` | rival win hazard per round (someone else declares correctly) |

---

## 1. Rules that drive the mathematics

These facts are not opinions; they come from the specification and they change
the shape of every transition.

1. **One action per round.** Moving, mooring, asking, firing, declaring and
   holding all cost the same unit: one round. Time is the only currency.
2. **Movement is one cell per round, and upwind costs two rounds per cell.**
   Distance is not Euclidean; use the wind-aware travel time, not hex distance.
3. **You cannot "check" a cell.** The Treasure is invisible. The only test is
   `Declare`, which claims the cell you are standing on. Brute force therefore
   means sailing to each candidate and spending a declaration round there, not
   inspecting cells.
4. **A wrong declaration is public and reveals the cell you named.** Because
   `Declare` names your current cell, it also reveals your position. Every rival
   learns that the named cell is not the Treasure. This is a real cost, not a
   detail.
5. **A chase preserves distance.** Both ships move one cell per round. A mobile
   target that wants to escape can keep the distance forever. You can only
   reliably hit a ship that is moored, cornered, blocked, or already so damaged
   that one shot finishes it.
6. **Bombard range is 2, vision range is 6, damage is 1, hull is 3, rock damage
   is 2 (with the recommended parameters).** If you can bombard a target, the
   target can see you: vision is symmetric and much larger than bombard range.
   There is no hidden sniper.
7. **A rock takes half a full hull, rounded up.** With hull 3, one rock leaves
   you at 1 hull: one hit from death. At hull 2 or 1, a rock kills you. A rock is
   a shortcut you may decline, never a free move.
8. **Sinking a ship gives you all of its Clues, without provenance.** They may
   contain lies. The information is valuable but must be discounted and checked
   for consistency.
9. **Islands may weaken and delay, but must eventually sell the full-strength
   Clue.** Leaving an Island before the wait finishes resets the wait. A wait is
   an investment; switching away from it has a real cost.
10. **There are `I` Clues and the full set intersects to exactly one cell.**
    Each Clue is tight on average: the whole set contains `H0` bits, so the
    average full-strength Clue is worth `H0 / I` bits, not a fixed one bit.
11. **The round cap is fixed by `Params`, but the map radius has no maximum.**
    A larger map does not give you more rounds. It gives you longer distances
    and (usually) a larger `H0`, hence stronger Clues but more travel.
12. **If nobody wins, ranking is by full-strength Clues held.** Survival has
    value for ranking even when winning is impossible, but only if the team's
    utility function includes ranking.

Consequences:

- The decision is a **race under uncertainty**, not a single-objective
  optimisation.
- Cell count alone is not a difficulty measure; **expected rounds** are.
- Risk tolerance should rise when you are behind and fall when you are ahead.
- A Clue's value depends on the map size (through `H0/I`) and on the race
  pressure, not just on how many cells it removes.

---

## 2. Why the candidate ratio is the wrong control variable

The current code computes:

```
unfiltered_cells      = n
unfiltered_cells_ratio = n / N0
```

That ratio is a **progress** measure, not a **remaining work** measure. It is
also not linear in information:

- Eliminating 70% of the cells does **not** eliminate 70% of the uncertainty.
- The remaining uncertainty is `log2(n)`, not `n`.
- The information gained so far is `log2(N0 / n) = H0 - H(n)`.

Define instead:

```
cell ratio       ρ_cells = n / N0
information ratio ρ_info = H(n) / H0 = log2(n) / log2(N0)
progress          = 1 - ρ_info
```

Two games can have the same `ρ_cells` and completely different remaining work.

Example: `ρ_cells = 0.3` in three different seas.

| `N0` | `n` | `ρ_cells` | `H(n)` bits | `H0` bits | `ρ_info` | What it means |
|---:|---:|---:|---:|---:|---:|---|
| 10 | 3 | 0.30 | 1.58 | 3.32 | 0.48 | 3 cells left; one or two Clues, or a short brute force |
| 30 | 9 | 0.30 | 3.17 | 4.91 | 0.65 | 9 cells left; several Clues or a long brute force |
| 10,000 | 3,000 | 0.30 | 11.55 | 13.29 | 0.87 | 3,000 cells left; most of the information is still missing |

The same ratio covers "almost done" and "barely started". That is the core
reason a threshold on `unfiltered_cells_ratio` cannot decide a behaviour.

The correct replacement is:

```
H = log2(max(n,1))
T_gather = expected rounds to reduce H to 0 by gathering Clues
T_guess  = expected rounds to find the cell by declaring candidates
T_win    = min(T_gather, T_guess, T_steal) + expected final travel
```

and compare `T_win` to `L`.

A useful normalised variable is:

```
σ = L / T_win
```

- `σ > 1`: you can finish in time on average.
- `σ < 1`: you cannot finish on average.
- With uncertainty, use a pessimistic and an optimistic estimate:
  `σ_pess = L / T_pess`, `σ_opt = L / T_opt`.

Use `σ`, not the cell ratio.

### 2.1 How map size actually enters

Map size does **not** enter through `n/N0`. It enters through four channels:

1. **Initial entropy `H0 = log2(N0)`.** A bigger sea means more possible cells,
   so the full set of Clues must contain more bits.
2. **Clue strength `g ≈ H0 / I`.** With a fixed number of Islands, a bigger map
   forces the Chart to make each Clue tighter, so each full-strength Clue is
   worth more bits. On a small map, Clues are worth fewer bits.
3. **Travel cost `c`.** Islands are farther apart and the Treasure may be far
   from the last Island, so `T_gather` grows.
4. **Encounter density.** Six ships on a bigger sea meet less often: `λ_d` and
   the rate of visible events both fall. A bigger map is not automatically
   "more opportunities"; it is usually fewer encounters, longer voyages.

So a gigantic map with a low cell ratio can still be a very hard position: you
may have eliminated most cells but still have many bits and a long way to sail.
Conversely, a tiny map with a high cell ratio can be nearly solved because the
absolute number of cells and the absolute `H` are small.

---

## 3. Information model

### 3.1 Clues as constraints

The candidate set is the intersection of the predicates of all Clues you
believe:

```
C = { cell in valid treasure cells : every trusted clue holds for cell }
n = |C|
```

Each true Clue can only shrink `C`. A Clue that removes nothing is worthless
even if true. A false Clue can empty `C`; that is a signal that somebody lied,
not a signal that the Treasure does not exist.

For each Clue actually received, measure its realised gain:

```
g_i = log2(n_before / n_after)
```

This is the only honest measure of a Clue's value. Do not count a weakened Clue
as a full one. The ranking at the end also distinguishes full-strength from
weakened Clues; the two notions of value are different:

- **For winning**, any true Clue that reduces `n` helps.
- **For ranking**, only full-strength original Clues count.

### 3.2 Average Clue strength and remaining Clue count

The Chart guarantees that the full set of `I` Clues intersects to one cell.
Therefore:

```
H0 ≈ sum of full-strength gains of all I Clues
g_full ≈ H0 / I
k_remaining ≈ H(n) / g_full
```

Examples with `I = 8`:

| `N0` | `H0` bits | `g_full` bits per Clue |
|---:|---:|---:|
| 10 | 3.32 | 0.42 |
| 30 | 4.91 | 0.61 |
| 435 | 8.76 | 1.10 |
| 469 | 8.87 | 1.11 |
| 10,000 | 13.29 | 1.66 |

This is important and counter-intuitive: **Clues are weaker on small maps and
stronger on large maps**, because the Chart must fit the whole truth into the
same number of Islands. A "one more Clue" plan is less attractive on a tiny map
than on a huge one. That is one reason brute force can be right on a small map
and wrong on a large one.

### 3.3 Cost of the next Clue

For each usable Island `i`, estimate:

```
d_i = wind-aware travel rounds from current position to an anchorage
w_i = expected wait before the Clue (from the Island's policy, a previous
      visit, or an AskClue answer)
r_i = risk premium for the route (enemy exposure, rocks, detours)
g_i = expected full-strength gain, default g_full; reduced if the Island is
      known to weaken, or if you will not wait for full strength

c_i = d_i + w_i + 1 + r_i
```

The `+1` is the mooring/asking overhead. If you are already moored and waiting,
`remaining_wait` is the relevant number; leaving resets it, so include the lost
progress in the cost of switching.

A good plan is not "visit all Islands"; it is a scheduling problem. Greedily
choose Islands by **information per round**:

```
score_i = g_i / c_i
```

Sort descending, take Islands until the cumulative `g` covers `H`, and

```
T_gather = sum of c_i over the chosen Islands + d_declare
```

where `d_declare` is the expected travel from the last chosen Island to the
candidate set (centroid or mean distance; use a high percentile for a
conservative estimate). Without `d_declare`, you can "finish the Clues" at round
195 and still lose because you cannot reach the cell by round 200.

This greedy is not guaranteed optimal (it is a stochastic scheduling problem),
but with at most `I` Islands it is a reasonable and fast approximation. If
`I` is large, use a heap and only keep the best few.

### 3.4 Weakened Clues and revisits

An Island may answer with a weaker form. If you accept it:

- its realised gain is smaller than `g_full`;
- it does not count for ranking;
- the Island still owes you the full-strength Clue eventually, so a revisit may
  be necessary.

Model a revisit as a new Island entry with:

```
g_revisit = g_full - g_weak_already_obtained
c_revisit = travel + new wait + 1
```

If the Island has `NothingMore`, remove it. If it `Refused`, it may still sell
later; keep it with a lower probability or a higher wait estimate. If the wait
is long and another Island has a better `g/c`, go elsewhere; the wait is not
worth starting.

### 3.5 Trust and stolen Clues

Island Clues are always true. Rival Clues may be lies. Keep two sets:

- `trusted`: Island Clues and Clues from a source you have reason to trust;
- `untrusted`: everything else.

Compute the candidate set from `trusted` first. For each untrusted Clue, check
whether it is consistent with the trusted set. If it is, it may still be false
but useful; assign a trust weight `τ ∈ [0,1]`. If it is inconsistent, it is a
lie, or the trusted set is wrong; discard it and record the liar.

For a stolen set of `m` Clues, the expected useful information is not simply
`m * g`. Use:

```
H_stolen ≈ τ_trust * m * g
```

and then verify consistency. If adding the set empties the candidate set, the
effective gain may be zero or negative until you identify which Clues to drop.
A conservative default is `τ_trust = 0.5` to `0.8` for rivals, higher for an
ally who has repeatedly traded true Clues, lower for a known liar.

---

## 4. Race and survival model

### 4.1 A compact win-probability approximation

Let `T` be your expected rounds to be ready to declare, `λ_d` your death hazard
per round, and `λ_r` the rival win hazard per round. If the hazards are roughly
constant over the horizon:

```
P_survive(T)        ≈ exp(-λ_d * T)
P_no_rival_wins(T)  ≈ exp(-λ_r * T)
P_win(T)            ≈ exp(-(λ_d + λ_r) * T)      if T ≤ L
P_win(T)            = 0                         if T > L
```

This is an approximation, but it captures the three-way trade-off correctly:

- more speed (`smaller T`) helps;
- more survival (`smaller λ_d`) helps;
- a rival who is close (`large λ_r`) makes speed more valuable and survival
  less valuable.

If `T = H / v`, where `v` is your information rate in bits per round, then
maximising `P_win` is approximately maximising:

```
u = v / (λ_d + λ_r)
```

`u` is the "win-probability growth rate" of a behaviour. A behaviour is better
when it produces information faster per unit of total hazard.

### 4.2 Prudent vs Bold: the crossover

Suppose:

- Prudent: rate `v_P`, death hazard `λ_P`
- Bold: rate `v_B > v_P`, death hazard `λ_B > λ_P`

Bold is better exactly when:

```
v_B / (λ_B + λ_r) > v_P / (λ_P + λ_r)
```

Let:

```
s = v_B / v_P > 1     (Bold's speed advantage)
r = λ_B / λ_P > 1     (Bold's risk multiplier)
x = λ_r / λ_P         (rival pressure relative to your base risk)
```

The inequality becomes:

```
s > (r + x) / (1 + x)
```

and the crossover is:

```
λ_r* = λ_P * (r - s) / (s - 1)
```

Interpretation:

- If `r ≤ s`, Bold's speed advantage is at least as large as its risk
  multiplier; Bold dominates at every rival pressure. (A risky behaviour that is
  proportionally no more dangerous per unit of information is simply better.)
- If `r > s`, Prudent is better while `λ_r < λ_r*`; once the rival hazard
  exceeds the threshold, Bold becomes better.
- Early game, `λ_r ≈ 0`, so Prudent is favoured only when `r` is large.
  At the start of the game, with no enemies in sight, `λ_d ≈ 0` for both, so
  Bold dominates. **The default behaviour should not be Prudent at round 1.**
- Late game, `λ_r` grows, the denominator difference shrinks, and speed wins.
  This is the mathematical reason risk tolerance should increase with game
  progress when you are behind.

This formula is a design guide, not a precise controller: `λ_d` and `λ_r` are
estimates. But the structure is right, and it gives a principled way to set
thresholds.

### 4.3 Desperate is a deadline condition, not a hull condition

Desperate is not "low hull" and it is not "few Clues". It is:

```
no safe or moderately risky plan can finish within L
```

Concretely:

```
T_opt(safe) > L
```

or, if you use expected values:

```
P_win(Bold/Prudent) < ε
```

When the deadline binds, `P_win` of every safe plan is zero, so a risky plan
with any chance of finishing is better. That is the entire mathematical
justification for Desperate. It is a boundary condition of the race, not a
reaction to danger.

Two different failure modes must not be conflated:

- **Survival problem:** hull low, enemies close. The answer is Prudent (or
  evade/repair), not Desperate, as long as a safe plan still fits in `L`.
- **Time problem:** hull fine, but `T_win > L`. The answer is Desperate (or
  Opportunistic if a target is available), not Prudent.

If both are true, the decision depends on the utility function:

- **Win-only utility:** if safe play cannot win, take the gamble; survival has
  no value for first place.
- **Win + ranking utility:** if winning is impossible, Prudent may still improve
  the final rank by gathering full-strength Clues safely. Then
  `Desperate -> Prudent` is a legitimate transition.

### 4.4 Opportunistic is a one-step deviation

Opportunistic is not a permanent risk posture. It is a short-lived option on a
transient event. In log-win terms, an opportunity is worth taking when:

```
Δ ln P_win ≈ (λ_d + λ_r) * ΔT - Δλ_d * τ > 0
```

where:

- `ΔT` is the rounds saved by the stolen information or by removing the rival;
- `τ` is the duration of the attempt;
- `Δλ_d` is the extra death hazard during the attempt.

Equivalently, in "Clue rate" terms, if the target holds `m` useful Clues and you
can kill it in `τ` rounds with probability `P_kill`:

```
clue rate of the attack ≈ P_kill * τ_trust * m / τ
clue rate of gathering   ≈ 1 / c
```

Attack when the former is clearly larger and the risk is acceptable. This is
the cleanest operational criterion for Opportunistic.

### 4.5 Risk-seeking when behind, risk-averse when ahead

There is a second, complementary argument. Win probability is
`P(T_you < T_rival)`. If you are the underdog, a mean-preserving increase in the
variance of your finish time tends to increase your win probability; if you are
the favourite, it tends to decrease it. This is the same logic as "shoot for
the win when behind, protect the lead when ahead".

Mapping to behaviours:

| Behaviour | Mean finish time | Variance | When it is rational |
|---|---|---|---|
| Prudent | slow | low | ahead, or survival-critical while still on track |
| Bold | medium | medium | default; on track, not far ahead or behind |
| Opportunistic | event-dependent | high (short burst) | a specific high-value event is visible |
| Desperate | fast if it works, otherwise zero | very high | no safe plan can finish in time |

So the transition is not just "more danger = Desperate". It is:

- **ahead** -> lower variance (Prudent), unless a free opportunity appears;
- **behind but feasible** -> medium variance (Bold);
- **behind and infeasible** -> high variance (Desperate), or targeted variance
  (Opportunistic) if a target exists.

### 4.6 Estimating the hazards

`λ_d` (death hazard) is mainly driven by:

- enemies within bombard range 2 and line of sight;
- whether you are visible (if you can see them, they can see you);
- how many legal escape moves you have (a pinned ship is in danger; a ship with
  an open retreat is not, even if an enemy is at range 2);
- your `h` and whether a rock is on your route;
- whether you are moored and waiting (a stationary target).

`λ_r` (rival win hazard) is not directly observable. Estimate it from:

- the round number and `L` (it rises as the game approaches its end);
- public evidence of rival progress: islands visited, trades, failed
  declarations, sinkings, Inherited clues (if visible), positions heading toward
  a region;
- a symmetric prior: if you are on track, assume a typical rival is too, unless
  you have evidence otherwise.

A simple practical model:

```
T_rival_est ≈ your T_win, adjusted by observed rival progress
λ_r(t) ≈ 0                         while t + T_rival_est << L
λ_r(t) ≈ 1 / (T_rival_est - t + 1) as the rival's finish approaches
```

The exact curve matters less than the trend: **the value of one saved round
increases as the game progresses and as rivals get closer.**

---

## 5. Brute force: when "three cells left" is actually cheap

### 5.1 The real cost

You cannot inspect a cell. To test a candidate you must:

1. sail to it (wind-aware, one cell per round, upwind costs two per cell);
2. spend one round on `Declare`;
3. if wrong, accept that everyone learns the cell is wrong and learns where you
   are.

So brute force is a **minimum-latency route problem** (also called the traveling
repairman problem): choose an order to visit the candidate cells that minimises
the expected arrival time at the true one. It is not just `n` rounds.

For a uniform prior over `n` candidates and a route that visits all of them:

```
T_guess ≈ E[travel time to the true cell along the route]
        + E[number of declarations before success]
        = E[arrival time] + (n + 1) / 2
```

A simple conservative upper bound:

```
T_guess_ub = D_route + n
```

where `D_route` is the length of a wind-aware route from your position visiting
all candidates. A lower bound is the distance to the nearest candidate plus one.

For `n <= 12`, solve the small TSP/DP or use a nearest-neighbour route; 500 ms is
plenty. For larger `n`, brute force is almost never competitive; set
`T_guess = infinity` and stop considering it.

### 5.2 The public-information cost of a wrong declaration

Each wrong declaration gives every rival:

- one eliminated cell: `log2(n / (n-1))` bits, which is small for large `n` but
  large for small `n` (for `n = 3`, about 0.415 bits out of 1.58);
- your exact position (because you declared the cell you are standing on);
- the knowledge that you thought you were close.

If you are ahead, this can cost you the game. If you are behind and out of
options, it is cheap. Add a penalty `κ_reveal` per declaration, or compare the
win probability directly.

### 5.3 The decision rule

```
guess if:
    T_guess + κ_reveal < min(T_gather, T_steal, L)
and n is small enough to solve the route
and (you are behind, or the guess is dramatically cheaper than the alternative)
```

Do **not** guess just because `n` is small. Three cells spread across a
24-cell-wide sea can cost 24+ rounds to visit; one more Clue may cost 10. Three
cells clustered next to you can cost 3 rounds; then guessing is clearly better.

### 5.4 Examples

- `n = 3`, all within 2 cells of you: `T_guess` about 2-4 rounds. If the next
  Clue costs 10 rounds, guess, unless you are far ahead and cannot afford the
  reveal.
- `n = 3`, spread across the map: `T_guess` about 24-48 rounds. Get the Clue.
- `n = 30`, even if clustered: `T_guess` at least 15+ rounds and the reveal cost
  grows; get Clues or trade.
- `n = 1`: do not guess; navigate to the cell and declare. This is a macro
  objective (`Declaration`), not a behaviour transition.

---

## 6. Opportunistic: when attacking is mathematically worth it

### 6.1 Kill probability

Let:

- `h_e` = target's hits until death;
- `π` = probability the target is pinned for the next `h_e` rounds (moored,
  cornered against land/edge, blocked by another ship, or unable to escape);
- `p` = hit probability per shot (usually 1 if the target stays; less if the
  conflict order lets it move first);
- `P_order` = probability your shot resolves before the target's move, if the
  target is mobile and at `h_e = 1`.

Then approximately:

```
P_kill ≈ π * p^{h_e} + (1 - π) * [h_e == 1] * p * P_order
```

The second term is the "one-shot window": if the target is already at 1 hull,
you can kill it before it escapes, even if it is mobile, provided your action
resolves first. If `h_e >= 2` and the target is mobile, `P_kill ≈ 0`: after the
first hit it flees, and a chase preserves distance forever.

This is why the rare events in the diagram matter:

- **Enemy hit a rock:** with hull 3, rock damage 2, the enemy is at `h_e = 1`.
  One shot kills. This is the best opportunity in the game.
- **Two enemies fighting:** one may be at `h_e = 1` or pinned; attack the
  weakened one, preferably the one with more Clues or the leader.
- **Enemy moored:** stationary while waiting; but it can unmoor and move, so
  `π` is high only if it is committed to the wait or cornered.
- **Enemy cornered/blocked:** `π ≈ 1`; even `h_e = 2` or 3 can be finished.
- **Enemy repairing:** low hull, stationary; attack to deny the repair and take
  the Clues.

### 6.2 Value of the kill

Let `m` be the target's estimated number of useful Clues, `g` the average bits
per Clue, and `τ_trust` the trust discount. The information value is:

```
H_stolen ≈ τ_trust * m * g
```

Equivalent rounds of gathering saved:

```
ΔT ≈ H_stolen / v = H_stolen * c / g
```

The kill also removes a rival, which reduces `λ_r`; add a denial/removal bonus
`D_e` (larger if the target is the leader or is about to win). In "Clue rate"
terms:

```
attack_value_per_round ≈ P_kill * (τ_trust * m + D_e / g) / τ_attempt
gather_value_per_round = 1 / c
```

Attack when:

```
P_kill * (τ_trust * m + D_e / g) / τ_attempt > 1 / c
```

and the death risk is acceptable. If the target is healthy and mobile,
`P_kill ≈ 0`, so the left side is zero no matter how rich the target is. **Do
not chase.**

### 6.3 Risk and diplomatic cost

Subtract:

- expected damage/retaliation during the attempt;
- the reveal cost (firing tells the victim and onlookers who fired; the victim
  learns your identity, though not from where);
- reputation cost if you attack an ally or a known honest trader;
- the risk of inheriting lies (already in `τ_trust`).

If you are ahead and can win by gathering, the risk-adjusted value of an
opportunity must be very high to justify it. If you are behind, it can be worth
a lot. This is the same risk-seeking/risk-averse logic as Section 4.5.

### 6.4 Event detection

Because `ShipView` gives you the positions of visible ships but not their hulls,
you must infer hull from events:

- `StruckRock { ship }` for a visible ship: subtract rock damage;
- `Hit { target, hull_left }` if you can see the target's cell / receive the
  event: update hull;
- `Sunk`: remove the target;
- `Repaired`: the target is no longer weak;
- `Moored`: the target is stationary at an island; a possible target.

If you cannot observe the event, do not assume the target is damaged. A target
that looks healthy and mobile is not an opportunity.

---

## 7. Every transition, with conditions

The current skeleton has:

```
Prudent  -> Bold
Bold     -> Prudent, Opportunistic, Desperate
Opportunistic -> Bold, Opportunistic, Desperate
Desperate -> Bold, Opportunistic, Desperate
```

The self-transitions on `Opportunistic` and `Desperate` look like copy-paste
artifacts; they are not consistent with the other states. More importantly, the
graph is a hub-and-spoke: `Bold` is the equilibrium, and the other three are
deviations. That is a good design, provided transitions are evaluated in one
decision (not one per round) and provided the missing safety edges are added.

Below, `P` = Prudent, `B` = Bold, `O` = Opportunistic, `D` = Desperate.

### 7.1 `Bold -> Prudent`

Enter Prudent when one of these holds:

1. **Survival:** `h <= 1` and at least one enemy can plausibly hit you this
   round, and you do not have a guaranteed kill/win. With `h = 3`, a rock also
   puts you at `h = 1`; treat a planned rock as a survival event.
2. **Expected death is too high:** `P_death(Bold over T_win) > θ_death`
   (e.g., 0.2-0.3), while `P_death(Prudent over T_win)` is much lower.
3. **Lead protection:** `T_win + margin < L` and you are ahead of the estimated
   rival finish (`T_win + margin < T_rival_est`), and there is no high-value
   opportunity. You have a near-certain win; protect it.
4. **Repair is worth it:** `hull < max`, a repair Island is reachable in `r`
   rounds, `r` is small relative to `T_gather`, and the threat is non-trivial.
   The expected survival gain exceeds the time cost.

Do **not** enter Prudent merely because:

- `unfiltered_cells_ratio` is low (that is progress, not remaining work);
- `n` is small but you are behind and a rival may declare first (you may need
  to guess/declare, not hide);
- the map is large (large maps are often more dangerous in travel time, not
  less);
- you are at full hull with no visible enemies (there is no risk to reduce).

### 7.2 `Prudent -> Bold`

Enter Bold when:

1. **The threat has passed:** `h >= 2`, no enemy within bombard range, enough
   escape routes, and no immediate danger.
2. **You need speed:** `T_gather(Prudent) > L - margin` or
   `T_win(Bold) < T_win(Prudent) - margin`, while the extra risk is acceptable.
   Safety that misses the deadline is not safety; it is a loss.
3. **The lead is safe enough:** you are ahead but not so far ahead that a
   slightly faster, slightly riskier plan is unnecessary. If you are far ahead,
   stay Prudent.
4. **Repair complete:** hull restored, no camped enemies at the Island.

Do **not** enter Bold while:

- pinned with `h <= 1`;
- moored and one round from a Clue, unless the Island is under immediate threat
  (leaving resets the wait and throws away the investment);
- a known enemy is waiting just outside vision to ambush the route.

### 7.3 `Bold -> Desperate`

Enter Desperate when:

```
T_opt(safe) > L
```

i.e., even the optimistic safe plan cannot reach a declaration in time, or

```
P_win(Bold) < ε
```

and there is no specific high-value target that would justify `O` instead.

This is the "the clock is the enemy" transition. The safe behaviours have
`P_win ≈ 0`, so the usual risk aversion no longer applies.

Do **not** enter Desperate merely because:

- `unfiltered_cells_ratio` is high;
- you have few Clues (that is a reason to gather/trade, not to panic);
- hull is low (that is Prudent's territory, unless time is also terminal);
- one more Clue or one trade would fit in `L`.

### 7.4 `Desperate -> Bold`

Enter Bold when a success or a change in the situation makes safe play feasible
again:

- a stolen Clue or a correct guess reduces `H` so `T_win <= L`;
- a trade or a new Island becomes available;
- a rival is sunk, reducing `λ_r`;
- the deadline estimate was pessimistic and a safe plan now fits.

This is the "the emergency is over" edge. It is important: Desperate should not
be absorbing, or the ship will take unnecessary risks after it has already
recovered.

### 7.5 `Bold -> Opportunistic`

Enter O when a **specific, visible event** gives a risk-adjusted information
rate above gathering:

```
P_kill * (τ_trust * m + D_e / g) / τ_attempt > 1 / c
```

and one of the concrete triggers holds:

- an enemy is at `h_e = 1` and within bombard range/LOS;
- an enemy is pinned (moored, cornered, blocked) and `h_e` is small enough to
  finish;
- two enemies are fighting and one is weakened;
- an enemy is repairing at an Island, stationary and vulnerable;
- an enemy carrying many Clues (estimated from public progress) is pinned.

Do **not** enter O when:

- the target is healthy and mobile (`P_kill ≈ 0`; the chase preserves distance);
- the target's Clue count is likely low (early game; the payoff does not cover
  the risk);
- you are ahead and safe (protect the lead; the reveal/grudge cost is high);
- you are at `h = 1` and cannot guarantee the kill before retaliation;
- the "event" is only a guess (you did not observe the damage).

### 7.6 `Opportunistic -> Bold`

Return to Bold when:

- the target is sunk, escaped, repaired, or no longer visible;
- the time-box for the attempt expires (e.g., 3-5 rounds) without a kill;
- the opportunity score falls below the exit threshold;
- the risk/reveal cost rises (another enemy appears, you take damage).

Do not keep chasing. A chase preserves distance; if the target is mobile, the
attempt has already failed.

### 7.7 `Opportunistic -> Desperate`

Enter D when the attempt failed **and** the clock is now terminal:

```
T_opt(safe) > L
```

or the failed attempt cost you enough time/hull that no safe plan remains. This
is the "targeted risk failed; only unconditional risk is left" edge.

### 7.8 `Desperate -> Opportunistic`

Enter O when a concrete target appears and targeted risk dominates blind risk:

```
O_score > threshold
```

This is a good edge: it replaces "do something reckless" with "do this specific
high-value thing". It should be preferred over staying Desperate whenever the
opportunity is real.

### 7.9 `Opportunistic -> Prudent` (missing in the skeleton)

Add this edge. After a fight:

- you may be at `h <= 1`;
- the fight revealed you to onlookers and created a grudge;
- the target's ally may now be hunting you;
- you may have inherited lies and need to repair beliefs.

In all these cases, the correct next state is Prudent, not Bold. Going through
Bold is acceptable only if the transition is instantaneous; otherwise the ship
spends a round in a balanced state while it is one hit from death. Add
`into_prudent` on `Behaviour<Opportunistic>`.

### 7.10 `Prudent -> Opportunistic` (missing in the skeleton)

This edge is defensible only for an exceptionally safe, exceptionally valuable
opportunity:

- `P_kill ≈ 1` (target pinned or `h_e = 1` with the shot resolving first);
- `P_retaliation ≈ 0` (target cannot see you or cannot reach you; but note
  vision symmetry, so if you can bombard it, it can usually see you);
- the target carries many Clues or is the leader;
- you are not at `h = 1`;
- the reveal cost is acceptable.

In practice, such an opportunity is rare. It is usually cleaner to let Prudent
go through Bold, evaluate the opportunity, and then enter O. The important thing
is not to forbid the decision; the hub-and-spoke graph is a conceptual model,
not a rule that must cost a round.

### 7.11 `Prudent -> Desperate` (missing in the skeleton)

If you are Prudent and the deadline becomes terminal (`T_opt > L`), you must
abandon safety. With instantaneous transitions, `P -> B -> D` in one decision
is fine and costs no extra round. If the implementation forces one transition
per round, add a direct edge; otherwise you lose a round at exactly the worst
moment.

### 7.12 `Desperate -> Prudent` (missing in the skeleton)

Add this edge only if the utility includes ranking, or if a successful
Desperate action leaves you alive but low and needing repair before the final
gather. Otherwise, if winning is the only objective and winning is impossible,
Prudent has no value for first place. Decide the utility function explicitly.

### 7.13 Self-transitions

`Opportunistic -> Opportunistic` and `Desperate -> Desperate` are probably
intended as "stay". If so, make "stay" explicit for every state (or have the
controller return the current state when no transition condition fires). Do not
have self-methods on only two of the four states; it is confusing and makes the
transition graph inconsistent.

### 7.14 Summary table

| From -> To | Core condition | Why |
|---|---|---|
| B -> P | `h<=1` + threat; or expected death too high; or ahead + on track; or repair worth it | Stop risking a winning position |
| P -> B | `h>=2`, threat low, and safety is now the bottleneck (time/info) | Speed is worth more than extra caution |
| B -> D | `T_opt(safe) > L`; safe play cannot win | The deadline forces risk |
| D -> B | A success/new info makes `T_win <= L` | The emergency is over |
| B -> O | Specific target with `P_kill` high and clue rate > gathering rate | Targeted high-value risk |
| O -> B | Event over / attempt timed out / score below exit | Opportunity gone |
| O -> D | Attempt failed and `T_opt > L` | Targeted risk failed; only blind risk left |
| D -> O | Concrete target with high `O_score` | Replace blind risk with targeted risk |
| O -> P | Post-fight `h<=1` / revealed / grudge / lies | Survival and belief repair |
| P -> O | Near-free, very high-value kill only | Rare exception; otherwise go through B |
| P -> D | Time terminal while Prudent | The deadline forces risk |
| D -> P | Ranking matters, or post-success repair needed | Preserve rank/hull when win is impossible |

---

## 8. A centralised decision algorithm

The current `Behaviour<T>` methods each contain their own `decide_macro`, which
duplicates logic and makes thresholds inconsistent. Prefer one controller that
computes the situation once and returns a `BehaviourState` (or a transition
decision), with the behaviour types holding only parameters.

Pseudo-code:

```
fn decide(situation) -> BehaviourState {
    let n = max(situation.unfiltered_cells, 1);
    let L = situation.rounds_left;
    let H = log2(n);
    let g = estimate_full_clue_bits();        // H0 / I, adjusted by observed
    let plan = best_plan(n, g, L);            // T_gather, T_guess, T_steal
    let threat = threat_score(situation);     // h, enemies, escape routes, rocks
    let opportunity = opportunity_score(situation);

    // 0. Already solved: navigate and declare, not a behaviour decision.
    if n == 1 { return DeclarationMacro; }

    // 1. Immediate survival: one hit from death and not a guaranteed kill.
    if situation.hits_until_death <= 1
        && threat.is_high()
        && !opportunity.is_guaranteed_kill()
    {
        return Prudent;
    }

    // 2. Terminal time deficit: no safe plan fits.
    if plan.best_safe_time() > L {
        if opportunity.is_high_value_and_fast() { return Opportunistic; }
        return Desperate;
    }

    // 3. High-value transient event.
    if opportunity.is_worth_it(plan.gather_rate())
        && threat.acceptable_for(opportunity)
    {
        return Opportunistic;
    }

    // 4. On track and safe: protect the lead or repair.
    if plan.time_to_win + margin < L
        && (threat.is_high() || situation.is_ahead_of_rivals())
    {
        return Prudent;
    }

    // 5. Default balanced state.
    Bold
}
```

### 8.1 Hysteresis

A single threshold will oscillate. Use two thresholds and a minimum dwell:

```
σ = L / T_win
enter Prudent:   σ > 1.25  and (threat high or ahead)
exit Prudent:    σ < 1.05  or threat low
enter Desperate: σ < 0.80  or T_win is infinite
exit Desperate:  σ > 1.15
enter O:         O_score > O_enter
exit O:          O_score < 0.6 * O_enter, or event gone, or timeout
minimum dwell:   2-3 rounds for P/B/D; 1-2 for O
```

Always allow an immediate override for:

- lethal threat (`h<=1` and an enemy in range);
- a guaranteed kill/win;
- a new Clue that drastically changes `n`;
- a failed/successful declaration;
- an ally/enemy sinking.

### 8.2 Commitment and sunk costs

If you are moored and `remaining_wait` is small, the value of staying is high:

```
value of staying = g / remaining_wait
value of leaving  = g_next / c_next
```

Stay if `g / remaining_wait > g_next / c_next` and the threat is not lethal.
Leaving resets the wait (protocol), so the cost of switching includes the lost
progress. Do not switch behaviour merely because a threshold moved by a small
amount while you are one round from a Clue.

If the wait is long and the Island is exposed, leave: the cost is sunk, and
staying is a stationary target. The relevant comparison is future value, not
what you already paid.

### 8.3 Information freshness

Recompute the plan when:

- a new Clue arrives (n changes);
- a declaration fails (n changes);
- a ship is sunk or a Clue is inherited;
- an Island becomes unavailable or a wait is revealed;
- an enemy appears/disappears or a combat event occurs;
- every few rounds as `L` shrinks.

Do not recompute the full candidate set from the map every round; the docs
explicitly warn about that. Maintain `valid_treasure_cell` incrementally and use
its count.

---

## 9. Numerical examples with the recommended parameters

Assume `I = 8`, `hull = 3`, `bombard damage = 1`, `rock damage = 2`, and the
round cap `R = 200`. The travel cost `c` is an assumption; adjust it to the
actual map.

### 9.1 Default map: `N0 ≈ 435`, `H0 ≈ 8.76` bits, `g ≈ 1.10` bits, `c ≈ 10`

| `n` | `n/N0` | `H` | `k = H/g` | `T_gather` | Comment |
|---:|---:|---:|---:|---:|---|
| 300 | 0.69 | 8.23 | 7.5 | 75 | Need most Clues; on track early |
| 100 | 0.23 | 6.64 | 6.1 | 61 | Still 6 Clues; not "nearly done" in time |
| 30 | 0.07 | 4.91 | 4.5 | 45 | Mid-game |
| 10 | 0.02 | 3.32 | 3.0 | 30 | Several Clues or a medium guess |
| 3 | 0.007 | 1.58 | 1.45 | 15 | One or two Clues; brute force may be 3-10 |
| 1 | 0.002 | 0 | 0 | 0 | Declare/navigate |

At round 100 (`L = 100`), `n = 100` is on track (`61 < 100`): Bold, not
Prudent, unless threatened. At round 150 (`L = 50`), `n = 100` is desperate
(`61 > 50`) unless a trade/steal is available.

### 9.2 Large map: `N0 = 10,000`, `H0 ≈ 13.29`, `g ≈ 1.66`, `c ≈ 20`

| `n` | `n/N0` | `H` | `k` | `T_gather` | Comment |
|---:|---:|---:|---:|---:|---|
| 3,000 | 0.30 | 11.55 | 7.0 | 139 | Low ratio, but most Clues still missing |
| 1,000 | 0.10 | 9.97 | 6.0 | 120 | Still 6 Clues |
| 300 | 0.03 | 8.23 | 5.0 | 99 | Mid-game |
| 100 | 0.01 | 6.64 | 4.0 | 80 | On track only if early enough |
| 3 | 0.0003 | 1.58 | 0.95 | 19 | One Clue; but travel to the cell may be long |

This is the user's "low ratio, gigantic map" case: `n/N0 = 0.30` looks like
progress, but `n = 3000` and `T_gather ≈ 139`. At round 100 (`L = 100`), this is
not a moment for Prudent; it is already late. At round 20 (`L = 180`), it is on
track: Bold, not Prudent.

### 9.3 Small map: `N0 = 30`, `H0 ≈ 4.91`, `g ≈ 0.61`, `c ≈ 5`

| `n` | `n/N0` | `H` | `k` | `T_gather` | Comment |
|---:|---:|---:|---:|---:|---|
| 10 | 0.33 | 3.32 | 5.4 | 27 | Ratio .33 but still 5 Clues |
| 3 | 0.10 | 1.58 | 2.6 | 13 | 3 cells; brute force may be 3-10 |
| 1 | 0.03 | 0 | 0 | 0 | Declare/navigate |

On a tiny map, each Clue is worth only ~0.6 bits, so "one more Clue" is not a
magic fix. Three clustered cells can be cheaper to brute force than to tour
Islands.

### 9.4 Tiny map: `N0 = 10`, `H0 ≈ 3.32`, `g ≈ 0.42`, `c ≈ 3`

| `n` | `n/N0` | `H` | `k` | `T_gather` | Comment |
|---:|---:|---:|---:|---:|---|
| 3 | 0.30 | 1.58 | 3.8 | 11.5 | Ratio .30, 3 cells; brute force likely better |
| 2 | 0.20 | 1.00 | 2.4 | 7.2 | Guess if close; otherwise one Clue |
| 1 | 0.10 | 0 | 0 | 0 | Declare/navigate |

This is the user's "ratio .3 but 3 cells" case. The right conclusion is not
"Prudent" and not "Desperate" automatically: compute `T_guess`. If the three
cells are clustered and you are behind, brute force; if they are spread or you
are ahead, get a Clue or trade.

---

## 10. Practical code notes (no source changes made)

These are observations for the implementation, not edits.

1. **Do not use `unfiltered_cells_ratio` as the transition variable.** Add
   `bits_remaining`, `rounds_left`, `time_to_gather`, `time_to_guess`,
   `threat`, and `opportunity` (or methods that compute them). Keep the ratio
   only for logging.
2. **`CurrentSituation` is missing time and plan data.** It has `game_progress`
   and `unfiltered_cells`, but not `rounds_left`, `T_gather`, `T_guess`,
   `remaining_wait`, `island_status`, `escape_routes`, or `estimated_rival_progress`.
   These are the actual inputs to the transitions.
3. **`close_enemies` needs more than `(ShipId, Cell, u8)`.** Add distance, LOS,
   whether the target is pinned, whether it is moored, and an estimated hull
   from observed events. The current tuple syntax is also invalid
   (`Vec(ShipId, Cell, u8)` should be `Vec<(ShipId, Cell, u8)>`).
4. **`hits_until_death` is based on bombard damage only.** A rock does
   `ceil(hull_strength / 2)` damage, which can be more than one bombardment hit.
   Track `can_survive_rock` separately, or use a fragility measure that takes
   the minimum over the damage sources on the planned route.
5. **Use `f64`/integer log, not `f32`, for large `u64` counts.** `f32` has 24
   bits of mantissa; a large candidate set loses precision. Guard `n = 0`,
   `N0 = 0`, and `bombard_damage = 0`. Note that `f32::from(u64)`,
   `f32::from(usize)`, and `f32::from(u32)` do not compile; use `as f64` or
   `as f32` deliberately.
6. **Centralise transitions.** The `decide_macro` method inside each
   `Behaviour<T>` duplicates the decision logic. A single
   `BehaviourState::decide(&CurrentSituation) -> BehaviourState` (or a
   `BehaviourController`) is easier to test and keeps thresholds consistent.
7. **Fix the self-transitions.** `Opportunistic::into_opportunistic` and
   `Desperate::into_desperate` look like copy-paste errors. Either add a
   `stay`/`decide` mechanism for all states or replace them with the missing
   `into_prudent` transitions. The hub-and-spoke graph should be explicit.
8. **Track failed declarations' cells, not just a count.** `other_failed_declarations: u32`
   cannot eliminate the named cell. Store `BTreeSet<Cell>` of failed
   declarations; each one is free information and changes `n`.
9. **Track Island visits and waits.** `trusty_clues` is not enough to compute
   `T_gather`; you need which Islands are unvisited, which have given weakened
   Clues, which have `NothingMore`, and the remaining wait. Leaving an Island
   resets the wait, so this is a real state variable.
10. **Use deterministic containers** (`BTreeMap`/`BTreeSet`) for anything that
    affects decisions, and avoid iterating a `HashMap` where the order can
    change a tie-break.
11. **Log the decision inputs and the chosen behaviour** (`n`, `H`, `L`, `h`,
    `T_gather`, `T_guess`, `threat`, `O_score`, chosen state, reason). This is
    how you will tune thresholds and debug a surprising transition.
12. **Do not let the decision panic on missing data.** A missing enemy hull, an
    unknown Island wait, or an empty candidate set should produce a conservative
    fallback, not `unwrap`. The 500 ms deadline is generous for this math, but a
    panic loses the game.

---

## 11. Validation plan

1. **Unit tests with synthetic situations.** Construct `CurrentSituation`
   cases directly and assert the chosen behaviour:
   - full hull, no enemies, large `n`, large `L` -> Bold;
   - full hull, no enemies, large `n`, small `L` -> Desperate;
   - `h = 1`, enemy in bombard range -> Prudent;
   - `h = 3`, `n = 3` clustered, behind -> guess/Bold or Desperate depending
     race;
   - `n = 3` spread, next Clue cheap -> Bold/gather;
   - enemy at `h_e = 1`, visible, within range -> Opportunistic;
   - enemy healthy and mobile -> not Opportunistic;
   - moored with `remaining_wait = 1` -> stay, do not switch.
2. **Ratio-invariance tests.** Same `n/N0` with different `N0` must produce
   different decisions when `T_gather` differs. This is the regression test for
   the bug the current ratio would introduce.
3. **Spread tests.** Same `n = 3` with clustered versus spread candidates must
   produce different `T_guess` and possibly different behaviour.
4. **Hysteresis tests.** Feed a sequence of situations crossing a threshold
   back and forth; assert no oscillation faster than the dwell time, and that
   lethal events override immediately.
5. **Monte Carlo / simulation.** Simulate random candidate sets, Clue gains,
   Island travel times, and rival finish times; compare policies (ratio-based,
   `T`-based, always-Bold, always-Prudent, always-Desperate) over many games.
   Measure win rate, average finish round, death rate, and ranking. Tune the
   thresholds from data, not intuition.
6. **Playtest against the real Chart/harness** once the ship loop is
   implemented: different map sizes, round caps, island counts, rock counts,
   and wind seeds. The recommended parameters are not guarantees.

---

## 12. Open questions for the team

1. **Utility:** is the objective only first place, or does final ranking matter
   when winning is impossible? This decides whether `Desperate -> Prudent`
   should exist.
2. **Default behaviour:** should `BehaviourState::default()` be Bold rather than
   Prudent? At round 1 there is no threat to avoid; Prudent only makes sense if
   it means "efficient safe routing", not "passive".
3. **Can a weakened Clue from an Island be upgraded on a revisit without a new
   full wait?** The protocol says leaving resets the wait; the Main document
   says every Island must eventually sell full strength. The exact revisit cost
   affects `T_gather`.
4. **How much can you infer about rival Clue counts?** The ShipView gives
   positions, not inventories. The `λ_r` estimate depends on how much the team
   wants to model opponents versus using a time-based prior.
5. **How much trust should stolen Clues get?** A fixed `τ_trust`, or a
   consistency-based estimate that identifies liars?
6. **Do you want to model Clue types explicitly when planning Islands?** The
   average `H0/I` is simple; sampling hypothetical Clues could be more accurate
   but costs implementation time and deadline budget.
