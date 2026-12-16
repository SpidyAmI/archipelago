//! Concrete leaf handlers (micro objectives)

use crate::ship::belief::Beliefs;
use crate::ship::navigation::NavigationTarget::{MaximalCautiousness, MaximalPriority, Suicide};
use crate::ship::navigation::{NavigationTarget, Navigator};
use crate::ship::strategy::macro_obj::macro_obj::{Declaration, Defensive, Gathering, Hunting, Sabotage, ShipMacroObj};
use geometry::{Cell, Map};
use messages::harness_prelude::Action;
use messages::harness_prelude::Action::{
    AcceptAlliance, AskClue, Bombard, BreakAlliance, Declare, Hold, Moor, Move, ProposeAlliance,
};
use std::marker::PhantomData;
use views::ShipStatus;
use views::ShipStatus::Afloat;

pub(crate) struct Combat {}
pub(crate) struct Seppuku {}
pub(crate) struct Evade {}
pub(crate) struct Islands {}
pub(crate) struct Claim {}
pub(crate) struct Alliances {}

pub trait AtomicAction {}

impl AtomicAction for Combat {}
impl AtomicAction for Seppuku {}
impl AtomicAction for Evade {}
impl AtomicAction for Islands {}
impl AtomicAction for Claim {}
impl AtomicAction for Alliances {}

pub struct Leaf<'a, M: Map, S: ShipMacroObj, A: AtomicAction> {
    _marker1: PhantomData<S>,
    _marker2: PhantomData<A>,
    beliefs: &'a mut Beliefs,
    ship_status: ShipStatus,
    navigator: Navigator<M>,
}

// Here starts Sabotage

impl<'a, M: Map> Leaf<'a, M, Sabotage, Combat> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, .. } = self.ship_status else {
            return Hold;
        };

        if let Some((to_betray, pos)) = self.beliefs.to_betray {
            if position.distance(pos) <= self.beliefs.bombard_range {
                Bombard { target: to_betray }
            }
            // Otherwise we try to get closer
            else {
                Move {
                    to: self.navigator.navigate(position, MaximalCautiousness(pos)),
                }
            }
        } else {
            Hold
        }
    }
}

impl<'a, M: Map> Leaf<'a, M, Sabotage, Seppuku> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, .. } = self.ship_status else {
            return Hold;
        };
        Move {
            to: self.navigator.navigate(position, Suicide),
        }
    }
}

// Here starts Defensive

impl<'a, M: Map> Leaf<'a, M, Defensive, Alliances> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { ally, .. } = self.ship_status else {
            return Hold;
        };

        // We can't risk to reveal our position if we are in defense so we break alliance in advance
        if let Some(ally) = ally { BreakAlliance } else { Hold }
    }
}

impl<'a, M: Map> Leaf<'a, M, Defensive, Evade> {
    pub fn get_action(&mut self) -> Action {
        let Afloat {
            position, hull, moored, ..
        } = self.ship_status
        else {
            return Hold;
        };

        // We try to heal or preventive heal finding closest island
        let (ciid, c) = self
            .beliefs
            .island_position
            .iter()
            .min_by_key(|(_, c)| position.distance(*c))
            .unwrap();

        // if we are next to an island we moor to heal.
        // TODO ..
        // potentially mooring being already moored is not invalid
        // since an island may not fully restore our hull. If we move to make the combination illegal
        // a && ! moored is required in the if and is also needed to move away from the cell we are moored at in order to being able to moor again, resulting in changing the else branch
        // TODO ..
        if position.neighbours().contains(c) {
            Moor { island: *ciid }
        }
        // otherwise we move towards it
        else {
            Move {
                to: self.navigator.navigate(position, MaximalCautiousness(*c)),
            }
        }
    }
}

// Here starts Hunting
impl<'a, M: Map> Leaf<'a, M, Hunting, Combat> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, .. } = self.ship_status else {
            return Hold;
        };
        // If the enemy is in bombard_range we fire
        if let Some((eid, pos)) = self.beliefs.targetEnemy {
            if position.distance(pos) <= self.beliefs.bombard_range {
                Bombard { target: eid }
            }
            // Otherwise we try to get closer
            else {
                Move {
                    to: self.navigator.navigate(position, MaximalPriority(pos)),
                }
            }
        } else {
            Hold
        }
    }
}

// Evade in the best direction based on other ships positions
impl<'a, M: Map> Leaf<'a, M, Hunting, Evade> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, hull, .. } = self.ship_status else {
            return Hold;
        };

        // No one to run
        if self.beliefs.ship_position.iter().all(|s| s.is_none()) {
            Hold
        } else {
            if let Some((best_direction, _)) = position
                .neighbours()
                .into_iter()
                // Iter on each neighbour cell and return a tuple of the cell + its minimum distance from enemies
                .map(|c| {
                    (
                        c,
                        self.beliefs
                            .ship_position
                            .iter()
                            .flatten()
                            .map(|c2| c2.distance(c))
                            .min(),
                    )
                })
                .filter(|(cell, _)| self.navigator.is_water(*cell))
                // Finds cell in neighbours that is further from enemies
                .max_by_key(|(_, d)| d.unwrap())
            {
                Move { to: best_direction }
            } else {
                Hold
            }
        }
    }
}

// Here starts Gathering

// # Architectural Note (Delegated Control)
// This leaf acts purely as a low-level actuator and does **not** handle strategic
// fallback or state transitions internally:
// - **Clue reception:** Upper BT nodes monitor `beliefs.trusty_clues` and are responsible
//   for updating targetIsland manually if they want to force the target or transitioning to another state (e.g., Combat) as soon
//   as a new clue arrives.
// - **Stay expiration:** When `stay` reaches `0` and we are mooreda at an island that has not gave us the Clue yet,
//   in move_to_target it will be selected as the closest not "explored" yet and may cause an infinite loop if the island never give the clue and
//   upper BT nodes do not change manually the target or switch node/state/behaviour
impl<'a, M: Map> Leaf<'a, M, Gathering, Islands> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, .. } = self.ship_status else {
            return Hold;
        };
        // Tries to ask for clues and manage the stay on the island
        if let Some(iid) = self.beliefs.actual_berth {
            if let Some((target_iid, _, stay)) = &mut self.beliefs.targetIsland {
                if iid == *target_iid {
                    if *stay <= 0 {
                        self.beliefs.targetIsland = None;
                        // Will move to closest non visited island
                        self.move_to_target()
                    } else {
                        // TODO, move this decrement in the pre round update since the action can be not valid!!
                        *stay -= 1;
                        AskClue
                    }
                } else {
                    // Will move to target
                    self.move_to_target()
                }
            } else {
                // move to closest non visited island
                self.move_to_target()
            }
        } else {
            self.move_to_target()
        }
    }

    fn move_to_target(&mut self) -> Action {
        let Afloat { position, .. } = self.ship_status else {
            return Hold;
        };

        if let Some((iid, c, stay)) = &self.beliefs.targetIsland {
            if position.neighbours().contains(c) {
                Moor { island: *iid }
            } else {
                Move {
                    to: self.navigator.navigate(position, MaximalCautiousness(*c)),
                }
            }
        } else {
            let closest_notseen_island = self
                .beliefs
                .island_position
                .iter()
                .filter(|(iid, _)| !self.beliefs.trusty_clues.contains_key(iid))
                .min_by_key(|(_, c)| position.distance(*c));
            if let Some((iid, cell)) = closest_notseen_island {
                // Estimates the average travel cost between two consecutive islands as sqrt(N / M).
                // According to the BHH (Beardwood–Halton–Hammersley) theorem on the asymptotic length
                // of shortest paths in the plane, the tour required to visit M points across an
                // area of N tiles scales as sqrt(M * N), yielding an average step distance of `sqrt(N / M)`.
                if self.beliefs.island_position.len() == 0 {
                    return Hold;
                }
                let travel_cost = (self.beliefs.total_cells / self.beliefs.island_position.len() as u32).isqrt();
                let stay = self.beliefs.total_rounds / (travel_cost + self.beliefs.island_position.len() as u32);
                self.beliefs.targetIsland = Some((*iid, *cell, stay));
                if position.neighbours().contains(cell) {
                    Moor { island: *iid }
                } else {
                    Move {
                        to: self
                            .navigator
                            .navigate(position, MaximalCautiousness(self.beliefs.targetIsland.unwrap().1)),
                    }
                }
            } else {
                Hold
            }
        }
    }
}

impl<'a, M: Map> Leaf<'a, M, Gathering, Alliances> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { ally, .. } = self.ship_status else {
            return Hold;
        };

        if let Some(ally) = ally {
            if self.beliefs.liars.contains(&ally) || self.beliefs.to_ally.is_some() {
                BreakAlliance
            } else {
                Hold
            }
        } else if let Some(to_ally) = self.beliefs.to_ally {
            // TODO, to_ally must be changed to None if we allied with the right ship otherwise we might have problems
            ProposeAlliance { to: to_ally }
        } else {
            for i in &self.beliefs.incoming_proposals {
                if !self.beliefs.liars.contains(i) {
                    return AcceptAlliance { proposer: *i };
                }
            }
            Hold
        }
    }
}

// Here starts Declaration

impl<'a, M: Map> Leaf<'a, M, Declaration, Claim> {
    pub fn get_action(&mut self) -> Action {
        let Afloat { position, hull, .. } = self.ship_status else {
            return Hold;
        };
        // If the treasure cell is defined
        if let Some(c) = self.beliefs.treasure {
            // if we are on it we declare
            if c == position {
                Declare
            }
            // Otherwise we try to get closer
            else {
                Move {
                    to: self
                        .navigator
                        .navigate(position, self.get_priority_and_target(position, hull, c)),
                }
            }
        }
        // Otherwise we try to get on top of the closest one of the valid_treasure_cells
        else {
            // We try to heal if needed if we are moored when we don't have a single cell to declare
            let need_heal = hull <= self.beliefs.max_ships_hull / 2;

            if need_heal {
                let (ciid, c) = self
                    .beliefs
                    .island_position
                    .iter()
                    .min_by_key(|(_, c)| position.distance(*c))
                    .unwrap();

                if position.neighbours().contains(c) {
                    return Moor { island: *ciid };
                }
            }

            // May end in a hold if the list of valid treasure cells in beliefs is empty but those are computed at least at the start of the game ensuring it starts with some cells
            // And being empty means you excluded them all and didn't individuate the treasure Cell because we are in this else arm if treasure in self.beliefs is None.
            // It can happen to have valid cells empty but it would be a sign of a wrong reasonment by the ship encouraging it to recompute some valid treasure cells
            if let Some(closestCell) = self
                .beliefs
                .valid_treasure_cells
                .iter()
                .min_by_key(|c| position.distance(**c))
            {
                if *closestCell == position {
                    Declare
                } else {
                    Move {
                        to: self
                            .navigator
                            .navigate(position, self.get_priority_and_target(position, hull, *closestCell)),
                    }
                }
            } else {
                Hold
            }
        }
    }

    // Decides whether to continue focusing on target or if it's necessary to heal
    fn get_priority_and_target(&self, position: Cell, hull: u32, target: Cell) -> NavigationTarget {
        let need_heal = hull <= self.beliefs.max_ships_hull / 2;
        let ofd = self.beliefs.other_failed_declarations;

        if need_heal {
            let closest_island = self
                .beliefs
                .island_position
                .iter()
                .min_by_key(|(_, c)| position.distance(*c))
                .unwrap()
                .1;
            // Maximal priority to closest island
            MaximalPriority(closest_island)
        } else {
            if ofd > 5 {
                MaximalPriority(target)
            } else {
                MaximalCautiousness(target)
            }
        }
    }
}

pub enum LeafState<'a, M: Map> {
    // bombard ally to betray or get close to him cautiously
    SabotageCombat(Leaf<'a, M, Sabotage, Combat>),
    // Commit seppuku in a desperate situation in order not to give to enemies its clues
    SabotageSeppuku(Leaf<'a, M, Sabotage, Seppuku>),
    // Looks for clues in islands. Decide where to go and how many rounds to stay based on the 'targetIsland' in 'beliefs'
    // It can moor and move
    GatheringIslands(Leaf<'a, M, Gathering, Islands>),
    // Break alliancies with liars, propose if is there someone to do so in 'to_ally' in 'beliefs'
    // and accept a new alliance if not altready allied
    GatheringAlliances(Leaf<'a, M, Gathering, Alliances>),
    // Combat till death, bombard if 'targetEnemy' is visible otherwise move to last known position
    HuntingCombat(Leaf<'a, M, Hunting, Combat>),
    // Tries to get in a portion of the map without enemies moving each round to the further neighbour cell from enemies. Don't try to heal
    HuntingEvade(Leaf<'a, M, Hunting, Evade>),
    // Tries to declare at all costs whether we have isolated a 'treasure' cell or not with 'valid_treasure_cells'.
    // If needed changes priority to healings and so move towards closest island
    // and eventually moor on it since is better to win rather than loosing a cell before the goal due to being bombarded
    DeclarationClaim(Leaf<'a, M, Declaration, Claim>),
    // Looks only for an island to heal and eventually moors on it if adjacent
    DefensiveEvade(Leaf<'a, M, Defensive, Evade>),
    // Break alliance to avoid being located and betrayed if in a bad situation
    DefensiveAlliances(Leaf<'a, M, Defensive, Alliances>),
}
