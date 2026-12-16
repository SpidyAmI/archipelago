use crate::ship::strategy::behaviour::situation::CurrentSituation;
use crate::ship::strategy::behaviour::*;
use shared::ShipId;

#[derive(Debug, Default)]
pub(crate) struct BehaviourController {
    /// Rounds spent in the current behaviour state (prevents rapid oscillation).
    rounds_in_state: u32,
    /// Attack advantage score at the moment we entered Opportunistic.
    opp_enter_advantage: f64,
}

impl BehaviourController {
    /// Evaluates `CurrentSituation` and transitions `BehaviourState` if needed.
    pub(crate) fn update(&mut self, current: BehaviourState, sit: &CurrentSituation) -> BehaviourState {
        // First, we filter all the cases that override the situation, then at the end, we call `select_target()`
        let pace = sit.pace_ratio();
        let threat_high = sit.is_threat_high();
        let best_opp = sit.best_attack_opportunity();
        let guaranteed_kill = best_opp.map_or(false, |(_, _, g)| g);

        // ----------------------------------------------------------------------------------
        // The treasure location is already narrowed to 1 cell: stay safe if threatened, else Bold (run to the location).
        if sit.unfiltered_cells == 1 {
            let target = if threat_high {
                BehaviourState::Prudent(Behaviour::<Prudent>::new())
            } else {
                BehaviourState::Bold(Behaviour::<Bold>::new())
            };
            return self.apply_transition(current, target, 0.0);
        }
        // ----------------------------------------------------------------------------------

        // ----------------------------------------------------------------------------------
        // Lethal danger. 1 HP left + danger -> Prudent
        if sit.hits_until_death <= 1 && threat_high && !guaranteed_kill {
            return self.apply_transition(current, BehaviourState::Prudent(Behaviour::<Prudent>::new()), 0.0);
        }
        // ----------------------------------------------------------------------------------

        // ----------------------------------------------------------------------------------
        // Leaving an island resets its wait timer (moor lock).
        // If we are safely moored and almost done waiting, hold state so we don't abandon it.
        if sit.is_moored && !threat_high && !sit.hard_reset && sit.moored_remaining_wait.map_or(false, |w| w <= 2) {
            self.rounds_in_state += 1;
            return current;
        }
        // ----------------------------------------------------------------------------------

        // ----------------------------------------------------------------------------------
        // Dwell and opportunistic timeout (3-4 rounds max chase/fight).
        let min_dwell = if matches!(current, BehaviourState::Opportunistic(_)) {
            1
        } else {
            2
        };

        let opp_timed_out = matches!(current, BehaviourState::Opportunistic(_)) && self.rounds_in_state >= 4;

        if !sit.hard_reset && !opp_timed_out && self.rounds_in_state < min_dwell {
            self.rounds_in_state += 1;
            return current;
        }
        // ----------------------------------------------------------------------------------

        // ----------------------------------------------------------------------------------
        // Target state selection (separate enter/exit thresholds)
        let target = self.select_target(current, pace, threat_high, best_opp, opp_timed_out, sit);
        let opp_adv = best_opp.map_or(0.0, |(_, adv, _)| adv);

        self.apply_transition(current, target, opp_adv)
        // ----------------------------------------------------------------------------------
    }

    /// Evaluates the current tactical and strategic metrics to choose the next desired [`BehaviourState`].
    /// States are evaluated in the following order:
    /// 1. **`Desperate`** — The round deadline is no longer reachable via safe play (`pace < 0.80`).
    /// 2. **`Opportunistic`** — A transient, high-value kill window beats peaceful clue gathering.
    /// 3. **`Prudent`** — Immediate survival threat is high, or we hold a comfortable lead worth protecting.
    /// 4. **`Bold`** — Default balanced posture when on pace and unthreatened.
    fn select_target(
        &self,
        current: BehaviourState,
        pace: f64,
        threat_high: bool,
        best_opp: Option<(ShipId, f64, bool)>,
        opp_timed_out: bool,
        sit: &CurrentSituation,
    ) -> BehaviourState {
        // 1. Desperate (deadline condition, not necessarily low hp).
        // Apply a 0.85 optimism factor to `time_to_gather` to check whether even a best-case safe plan can still finish before `rounds_left` expires.
        let optimistic_safe_time = (sit.time_to_gather * 0.85).min(sit.time_to_guess);
        let deadline_terminal = optimistic_safe_time > (sit.rounds_left as f64);

        // Enter Desperate below 0.80 pace, but require recovering above 1.10 before returning to normal play.
        let enter_desperate = deadline_terminal || pace < 0.80;
        let exit_desperate = !deadline_terminal && pace > 1.10;

        if matches!(current, BehaviourState::Desperate(_)) {
            // Prefer a concrete, high-payoff kill (> 1.25x gathering rate)
            // over blind, high-variance risk.
            if let Some((_, adv, _)) = best_opp {
                if !opp_timed_out && adv > 1.25 {
                    return BehaviourState::Opportunistic(Behaviour::<Opportunistic>::new());
                }
            }
            if !exit_desperate {
                return current;
            }
        }

        if enter_desperate {
            if let Some((_, adv, _)) = best_opp {
                if !opp_timed_out && adv > 1.20 {
                    return BehaviourState::Opportunistic(Behaviour::<Opportunistic>::new());
                }
            }
            return BehaviourState::Desperate(Behaviour::<Desperate>::new());
        }

        // 2. Opportunistic
        // If we are already comfortably ahead of the clock, avoid unnecessary fights
        // (the formula was made like this for no reason in particular, just using both an absolute and % factors to filter out both high and low round counts)
        let is_comfortably_ahead = sit.time_to_win() + 5.0 < f64::from(sit.rounds_left) * 0.75;
        if !opp_timed_out {
            if let Some((_, adv, _)) = best_opp {
                if matches!(current, BehaviourState::Opportunistic(_)) {
                    // Stay committed to the attack as long as its advantage has not degrad below 60% of the score that originally triggered it
                    if adv >= 0.60 * self.opp_enter_advantage {
                        return current;
                    }
                }
                // Enter Opportunistic only if attacking yields > 20% more clues/round than gathering
                else if adv > 1.20 && !is_comfortably_ahead {
                    return BehaviourState::Opportunistic(Behaviour::<Opportunistic>::new());
                }
            }
        }

        // 3. Prudent (survival or lead protection).
        // Require `pace > 1.25` to enter lead-protection mode, but stay in `Prudent` until `pace` drops below 1.05 (or immediately if `threat_high` clears).
        let want_prudent = if matches!(current, BehaviourState::Prudent(_)) {
            threat_high || (pace >= 1.05 && is_comfortably_ahead)
        } else {
            threat_high || (pace > 1.25 && is_comfortably_ahead)
        };

        if want_prudent {
            BehaviourState::Prudent(Behaviour::<Prudent>::new())
        } else {
            // 4. Bold
            // We enter bold if we don't have another state queued up
            BehaviourState::Bold(Behaviour::<Bold>::new())
        }
    }

    /// Commits a transition from `current` to `target`, updating dwell counters and the typestate wrappers.
    /// If `current == target`, increments `rounds_in_state` without resetting state history.
    /// If transitioning to a new state, resets `rounds_in_state` to `1` and saves `opp_adv`
    /// When entering [`BehaviourState::Opportunistic`] so [`Self::select_target`] can enforce its 60% exit threshold.
    /// Routes every state change through the compile-time `Behaviour<T>::into_*` conversions.
    fn apply_transition(&mut self, current: BehaviourState, target: BehaviourState, opp_adv: f64) -> BehaviourState {
        if current == target {
            self.rounds_in_state += 1;
            return current;
        }

        self.rounds_in_state = 1;
        if matches!(target, BehaviourState::Opportunistic(_)) {
            self.opp_enter_advantage = opp_adv;
        }

        match (current, target) {
            (BehaviourState::Bold(b), BehaviourState::Prudent(_)) => BehaviourState::Prudent(b.into_prudent()),
            (BehaviourState::Bold(b), BehaviourState::Opportunistic(_)) => {
                BehaviourState::Opportunistic(b.into_opportunistic())
            }
            (BehaviourState::Bold(b), BehaviourState::Desperate(_)) => BehaviourState::Desperate(b.into_desperate()),
            (BehaviourState::Prudent(p), BehaviourState::Bold(_)) => BehaviourState::Bold(p.into_bold()),
            (BehaviourState::Opportunistic(o), BehaviourState::Bold(_)) => BehaviourState::Bold(o.into_bold()),
            (BehaviourState::Opportunistic(o), BehaviourState::Prudent(_)) => BehaviourState::Prudent(o.into_prudent()),
            (BehaviourState::Opportunistic(o), BehaviourState::Desperate(_)) => {
                BehaviourState::Desperate(o.into_desperate())
            }
            (BehaviourState::Desperate(d), BehaviourState::Bold(_)) => BehaviourState::Bold(d.into_bold()),
            (BehaviourState::Desperate(d), BehaviourState::Prudent(_)) => BehaviourState::Prudent(d.into_prudent()),
            (BehaviourState::Desperate(d), BehaviourState::Opportunistic(_)) => {
                BehaviourState::Opportunistic(d.into_opportunistic())
            }
            (same, _) => same,
        }
    }
}
