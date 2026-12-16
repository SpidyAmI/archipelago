use crate::ship::belief::Beliefs;
use geometry::Cell;
use shared::{Round, ShipId};
use views::{ShipStatus, ShipView};

/// Lightweight summary of a visible rival ship.
#[derive(Debug, Clone)]
pub(crate) struct CloseEnemy {
    pub id: ShipId,
    pub cell: Cell,
    pub distance: u32,
    /// Hits needed to sink this enemy: `ceil(enemy_hull / our_bombard_damage)`.
    /// Tracked from observed Hit/StruckRock/Repaired events (default to max hull if unseen).
    pub hits_to_kill: u32,
    /// True if moored at an island, cornered, or blocked (chases preserve distance forever).
    pub is_pinned: bool,
    /// Rough estimate of how many clues this rival carries (e.g. observed island visits).
    pub estimated_clues: f64,
}

/// `GUESSING_CELLS_LIMIT` defines what's the maximum amount of valid cells that we can use to brute-force the treasure instead of looking for clues
/// Never go over 12 because it could make it too slow for protocol requirements
const GUESSING_CELLS_LIMIT: u64 = 10;

/// Struct containing all that's needed by `BehaviourController` for the current round.
#[derive(Debug, Clone)]
pub(crate) struct CurrentSituation {
    /// Time related info
    pub rounds_left: u32,
    pub initial_candidates: u64,
    pub unfiltered_cells: u64,

    /// Survival
    pub hit_range: u32,
    pub hits_until_death: u32,
    pub can_survive_rock: bool,
    pub rock_on_planned_route: bool,
    pub is_moored: bool,
    pub moored_remaining_wait: Option<u32>,
    /// Remaining wait rounds if currently moored at an island (`None` if not moored).

    /// Estimated rounds to gather enough clues and reach the candidate area.
    pub time_to_gather: f64,
    /// Cost (in rounds) of acquiring one useful clue from the best available island.
    pub best_island_cost: f64,
    /// Estimated rounds to brute-force declare remaining candidates (INFINITY if n > `GUESSING_CELLS_LIMIT`).
    pub time_to_guess: f64,
    // The distance to the treasure, `None` if we don't know the treasure position
    pub distance_to_treasure: Option<u32>,

    // Enemy information
    pub close_enemies: Vec<CloseEnemy>,
    /// Set true on events that should immediately re-evaluate behaviour (new clue, failed declaration, or any ship sunk).
    pub hard_reset: bool,
}

impl CurrentSituation {
    /// Creates a new CurrentSituation
    /// `nearest_island_dist` and `nearest_island_wait` should come from the same island to prevent unexpected behaviour
    pub(crate) fn new(
        beliefs: &Beliefs,
        view: &ShipView,
        current_round: Round,
        close_enemies: Vec<CloseEnemy>,
        nearest_island_dist: u32,
        nearest_island_wait: Option<u32>,
        moored_remaining_wait: Option<u32>,
        rock_on_planned_route: bool,
        hard_reset: bool,
    ) -> Self {
        // TODO: Add an ETA of enemies to the treasure, and not only the time needed to beat the rounds

        let (position, hull, is_moored) = match view.ship_status {
            ShipStatus::Afloat {
                position, hull, moored, ..
            } => (position, hull, moored),
            ShipStatus::Sunk { .. } => (Cell { q: 0, r: 0 }, 0, false),
        };

        let rounds_left = beliefs.total_rounds.saturating_sub(current_round as u32); // rounds left until the end of the game, including this one
        let dmg = beliefs.bombard_damage.max(1);
        let range = beliefs.bombard_range.max(1);
        let hits_until_death = hull.div_ceil(dmg);

        // A rock deals ceil(max_hull / 2) damage (es: 2 damage on a 3-hull ship).
        let rock_damage = beliefs.max_ships_hull.div_ceil(2);
        let can_survive_rock = hull > rock_damage;

        /// n = How many cells we have that could have the treasure
        let n = (beliefs.valid_treasure_cells.len() as u64).max(1); // We do this to never get division by 0, shouldn't happen anyway
        /// n0 = How many cells we had at the start that could have the treasure
        let n0 = beliefs.starting_clear_cells.max(n); // Same reason as before
        let total_islands = beliefs.island_position.len();

        // Remaining uncertainty in bits (Shannon entropy): H(n) = log2(max(n, 1))
        let initial_bits = (n0 as f64).log2();
        let bits_remaining = (n as f64).log2();

        // Since all `I` full-strength clues intersect to 1 cell, each clue averages `H0 / I` bits.
        let avg_clue_bits = if total_islands > 0 {
            (initial_bits / total_islands as f64).max(0.1)
        } else {
            1.0
        };
        /// This is simply an estimate of how many clues are still needed to win
        let clues_needed = bits_remaining / avg_clue_bits;

        // IMPORTANT:
        // Here we could have ran a wind-aware A* to every island, but because of the fear that it would take too much time in big maps,
        // and therefore timeout the response to admiralty, itr would slow down the algorithm too much, so a constant factor is better
        // Normal movement is 1 hex/round, upwind is 2 rounds/hex -> 1.33 average.
        // We bump it to 1.35 to `simulate` it avoiding obstacles
        const WIND_AVG_FACTOR: f64 = 1.35;

        let best_island_cost = if is_moored {
            // If already moored only pay remaining wait (leaving resets the timer)
            // TODO: do something if the island has an absurd waiting time
            moored_remaining_wait.unwrap_or(1).max(1) as f64
        } else {
            let travel = (f64::from(nearest_island_dist)) * WIND_AVG_FACTOR;
            let wait = f64::from(nearest_island_wait.unwrap_or(2));
            travel + wait + 1.0 // +1.0 round for the Moor/Ask action
        };

        // Distance from current position to any valid candidate cell so we don't
        // finish clues on the next to last round with no time left to sail to the treasure.
        let dist_to_candidates = f64::from(
            beliefs
                .valid_treasure_cells
                .iter()
                .map(|c| c.distance(position))
                .min()
                .unwrap_or(0),
        ) * WIND_AVG_FACTOR;

        // ESTIMATED time to gather clues and reach the treasure (big emphasis on estimated, since island implementations are all different)
        let time_to_gather = if n == 1 {
            // If there is one candidate
            dist_to_candidates // The treasure is just the closest candidate
        } else {
            // Otherwise we estimate the time to find everything and get the treasure
            (clues_needed * best_island_cost) + dist_to_candidates
        };

        // Brute-forcing requires sailing to each cell and spending 1 round on `Declare`.
        // Only viable when n <= 12; for larger n, set to INFINITY.
        let time_to_guess = if n > 1 && n <= GUESSING_CELLS_LIMIT {
            let candidates: Vec<Cell> = beliefs.valid_treasure_cells.iter().copied().collect();
            let tour_rounds = greedy_tour_rounds(position, &candidates, WIND_AVG_FACTOR);
            // On average, we find the treasure halfway through the candidates: (n + 1) / 2
            // Add a 2.0 penalty because a wrong Declare broadcasts our position and eliminates a cell for others.
            // We don't need to add another round for the declaration, because we will already be standing on it, and others cannot therefore guess
            (tour_rounds * 0.5) + ((n as f64 + 1.0) / 2.0) + 2.0
        } else {
            f64::INFINITY
        };

        let mut distance_to_treasure = None;
        if n == 1 {
            distance_to_treasure = Some(position.distance(*beliefs.valid_treasure_cells.iter().next().unwrap()));
        }

        CurrentSituation {
            rounds_left,
            initial_candidates: n0,
            unfiltered_cells: n,
            hit_range: range,
            hits_until_death,
            can_survive_rock,
            rock_on_planned_route,
            is_moored,
            moored_remaining_wait,
            time_to_gather,
            best_island_cost,
            time_to_guess,
            distance_to_treasure,
            close_enemies,
            hard_reset,
        }
    }

    /// Best expected rounds to be standing on the treasure and able to declare.
    pub(crate) fn time_to_win(&self) -> f64 {
        self.time_to_gather.min(self.time_to_guess)
    }

    /// Pace ratio `sigma = L / T_win`
    /// - `> 1.0`: ahead of the round cap, by keeping the pace we don't lose to time
    /// - `< 1.0`: behind schedule, probably won't be able to win in time
    pub(crate) fn pace_ratio(&self) -> f64 {
        let t_win = self.time_to_win();
        if t_win <= 0.0 {
            f64::INFINITY
        } else if t_win.is_infinite() {
            0.0
        } else {
            (self.rounds_left as f64) / t_win
        }
    }

    /// True when we are 1 hit from death with an enemy nearby, or heading into a lethal rock.
    pub(crate) fn is_threat_high(&self) -> bool {
        if self.rock_on_planned_route && !self.can_survive_rock {
            return true;
        }
        // Vision range is 6, bombard range is 2. If we have 1 HP left and any enemy is
        // close enough to threaten us, survival is critical (example numbers).
        let enemy_close = self.close_enemies.iter().any(|e| e.distance <= self.hit_range + 1);
        self.hits_until_death <= 1 && enemy_close
    }

    /// Evaluates whether attacking a visible enemy yields clues faster than island gathering.
    /// Returns `(best_advantage_ratio, is_guaranteed_kill)`.
    // Note: This methods logic development was AI assisted
    pub(crate) fn best_attack_opportunity(&self) -> Option<(ShipId, f64, bool)> {
        if self.best_island_cost <= 0.0 {
            return None;
        }
        let gather_clues_per_round = 1.0 / self.best_island_cost;

        // Stolen clues may contain lies; discount their value by 0.65.
        // This value was taken arbitrary from what was said in analisis.md
        const TRUST_DISCOUNT: f64 = 0.65;

        let mut best: Option<(ShipId, f64, bool)> = None;

        for enemy in &self.close_enemies {
            // Only consider targets within 1 move of range.
            if enemy.distance > self.hit_range + 1 {
                continue;
            }

            // Both ships move 1 hex/round, so a healthy mobile enemy escapes forever.
            // Only engage if pinned (moored/blocked) or already at 1 hit to kill.
            let p_kill = if enemy.is_pinned {
                // These values were also chosen randomly to make the probability function meaningful
                0.90f64 * 0.95f64.powi(enemy.hits_to_kill as i32)
            } else if enemy.hits_to_kill == 1 {
                // Mobile 1-HP target: ~50% chance our shot resolves before they move.
                0.45
            } else {
                continue;
            };

            let is_guaranteed_kill = enemy.hits_to_kill == 1 && enemy.distance <= 2 && enemy.is_pinned;

            // Never gamble at 1 HP unless the kill is guaranteed before retaliation.
            if self.hits_until_death <= 1 && !is_guaranteed_kill {
                continue;
            }

            let attempt_rounds = (enemy.distance.saturating_sub(2) + enemy.hits_to_kill).max(1) as f64;
            // Add 0.5 clue bonus for denying a rival.
            let expected_stolen_clues = (TRUST_DISCOUNT * enemy.estimated_clues) + 0.5;
            let attack_clues_per_round = (p_kill * expected_stolen_clues) / attempt_rounds;

            // We need a big advantage before proceeding, because fighting could actually result in hull loss
            let advantage = attack_clues_per_round / gather_clues_per_round;
            if advantage > 1.25 && best.map_or(true, |(_, b_adv, _)| advantage > b_adv) {
                best = Some((enemy.id, advantage, is_guaranteed_kill));
            }
        }

        best
    }
}

/// Fast nearest-neighbour tour over the given cells (it's suggested to not use more than 12, as complexity grows exponentially).
/// Returns the length of the path used to reach every given cell (greedy approach), taking wind into consideration
/// We use greedy approach because the closest clue that we can get could also be the most useful.
fn greedy_tour_rounds(start: Cell, targets: &[Cell], wind_factor: f64) -> f64 {
    let mut unvisited = targets.to_vec();
    let mut curr = start;
    let mut total_rounds = 0.0;

    while !unvisited.is_empty() {
        let (idx, dist) = unvisited
            .iter()
            .enumerate()
            .map(|(i, &c)| (i, c.distance(curr)))
            .min_by_key(|&(_, d)| d)
            .unwrap();
        total_rounds += (f64::from(dist)) * wind_factor;
        curr = unvisited.swap_remove(idx); // Change the starting point to the new node
    }

    total_rounds
}
