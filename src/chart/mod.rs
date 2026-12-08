mod world_map;

use crate::chart::world_map::WorldMap;
use clues::Clue;
use geometry::{Cell, Map, Terrain};
use island::island::{Island, IslandResponse, OptionalServiceResponse};
use shared::{IslandId, Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use views::{Event, Rejection, Report, ShipView, SpectatorView};

// TODO Types to import once `messages` crate is populated
/// Error returned when world generation fails.
#[derive(Debug)]
pub struct GenError {}

/// Action submitted by a Ship for a round.
#[non_exhaustive]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Action {
    Move { to: Cell },
    Moor { island: IslandId },
    AskClue,
    Bombard { target: ShipId },
    ProposeAlliance { to: ShipId },
    AcceptAlliance { proposer: ShipId },
    BreakAlliance,
    Declare,
    Hold,
}

/// Final outcome of a finished game.
#[derive(Debug)]
pub struct Outcome {}

pub trait Chart: Sized {
    type ValidatedAction: Debug;
    fn generate(seed: Seed, params: &Params) -> Result<Self, GenError>;
    /// Decide whether an action is legal. The only way to obtain a ValidatedAction.
    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection>;
    /// Apply an already validated action. Cannot fail.
    fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report>;
    /// End of round: the round number advances and the Islands take their turn.
    fn advance_round(&mut self) -> Vec<Report>;
    /// What a Ship is permitted to see.
    fn view_for(&self, ship: ShipId) -> Option<ShipView>;
    /// What a spectator sees: everything.
    fn spectator_view(&self) -> SpectatorView;
    fn outcome(&self) -> Option<Outcome>;
    fn params(&self) -> Params;
    fn map(&self) -> &impl Map;
    fn weather_seed(&self) -> Seed;
    fn round(&self) -> Round;
}

#[derive(Clone)]
struct MooringInfo {
    island: IslandId,
}

enum InternalShipStatus {
    Afloat {
        position: Cell,
        hull: u32,
        moored: Option<MooringInfo>,
        ally: Option<ShipId>,
        outgoing_proposal: Option<ShipId>, // I only keep this as the source of truth
        owned_clues: BTreeSet<Clue>,
    },
    Sunk {
        sunk_round: Round,
        full_strength_clues_at_sinking: usize,
    },
}

pub struct WorldChart<M: Map = WorldMap> {
    // Map and params
    map: M,
    params: Params,

    ships: BTreeMap<ShipId, InternalShipStatus>,
    islands: BTreeMap<IslandId, Box<dyn Island>>,

    // Secrets and original clues
    treasure: Cell,
    original_clues: BTreeSet<Clue>, // Max strength clues generated at the start

    // Status of turn and weather
    round: Round,
    weather_seed: Seed, // A different seed from the one used to generate the map

    game_end: Option<GameEndReason>,

    // History
    log: Vec<Report>,
}

pub enum GameEndReason {
    Declared { winner: ShipId, round: Round },
    RoundCapReached,
    AllShipsSunk { round: Round },
}

enum SinkingCause {
    Bombard { attacker: ShipId },
    Rocks,
}

struct SunkCleanup {
    position: Cell, // se serve per la visibilità dei Report
    moored: Option<MooringInfo>,
    ally: Option<ShipId>,
    stolen_clues: BTreeSet<Clue>,
}

impl WorldChart {
    /// Returns all afloat ships not in `exclude` that can see `pos` directly or via an afloat ally.
    fn witness_at(&self, pos: Cell, exclude: &[ShipId]) -> BTreeSet<ShipId> {
        let mut witnesses = BTreeSet::new();
        for (ship_id, status) in &self.ships {
            if exclude.contains(ship_id) {
                continue;
            }
            if let InternalShipStatus::Afloat { position, ally, .. } = status {
                let can_see = geometry::visible(&self.map, *position, pos, self.params.vision_range);
                let ally_can_see = ally.is_some_and(|ally_id| {
                    matches!(
                        self.ships.get(&ally_id),
                        Some(InternalShipStatus::Afloat { position: ally_pos, .. })
                            if geometry::visible(
                                &self.map,
                                *ally_pos,
                                pos,
                                self.params.vision_range,
                            )
                    )
                });
                if can_see || ally_can_see {
                    witnesses.insert(*ship_id);
                }
            }
        }
        witnesses
    }

    /// Transitions `victim` to `InternalShipStatus::Sunk`, cleans up its relations,
    /// transfers clues if caused by bombardment, and appends visibility-filtered reports.
    fn sink_ship(&mut self, victim: ShipId, cause: SinkingCause, report_apply: &mut Vec<Report>) {
        let mut cleanup: Option<SunkCleanup> = None;

        if let Some(target_ship) = self.ships.get_mut(&victim) {
            if let InternalShipStatus::Afloat {
                moored,
                owned_clues,
                ally,
                position,
                ..
            } = target_ship
            {
                cleanup = Some(SunkCleanup {
                    position: *position,
                    moored: moored.clone(),
                    ally: *ally,
                    stolen_clues: owned_clues.clone(),
                });
                let clues_count = owned_clues.iter().filter(|x| self.original_clues.contains(x)).count();
                *target_ship = InternalShipStatus::Sunk {
                    sunk_round: self.round,
                    full_strength_clues_at_sinking: clues_count,
                };
            }
        }

        let Some(cleanup) = cleanup else {
            return;
        };

        // Cleanup of the mooring
        if let Some(info) = cleanup.moored {
            if let Some(island) = self.islands.get_mut(&info.island) {
                island.leave_berth(victim);
            }
        }

        // Cleanup of the ally
        if let Some(ally_id) = cleanup.ally {
            if let Some(InternalShipStatus::Afloat { ally, .. }) = self.ships.get_mut(&ally_id) {
                *ally = None;
            }
        }

        // Cleanup of any outgoing proposals targeting victim
        for status in self.ships.values_mut() {
            if let InternalShipStatus::Afloat { outgoing_proposal, .. } = status
                && *outgoing_proposal == Some(victim)
            {
                *outgoing_proposal = None;
            }
        }

        // Transfer of the owned clues and attacker-only reports
        if let SinkingCause::Bombard { attacker } = cause {
            if let Some(InternalShipStatus::Afloat { owned_clues, .. }) = self.ships.get_mut(&attacker) {
                owned_clues.extend(cleanup.stolen_clues.iter().copied());
            }
            report_apply.push(Report {
                to: BTreeSet::from([attacker]),
                event: Event::Hit {
                    target: victim,
                    hull_left: 0,
                },
            });
            report_apply.push(Report {
                to: BTreeSet::from([attacker]),
                event: Event::Inherited {
                    from: victim,
                    clues: cleanup.stolen_clues,
                },
            });
        }

        // Report Sunk to attacker (if bombard), victim, ex-ally (if afloat), and onlookers
        let mut witnesses = self.witness_at(cleanup.position, &[victim]);
        witnesses.insert(victim);
        if let SinkingCause::Bombard { attacker } = cause {
            witnesses.insert(attacker);
        }
        if let Some(ex_ally) = cleanup.ally {
            if matches!(self.ships.get(&ex_ally), Some(InternalShipStatus::Afloat { .. })) {
                witnesses.insert(ex_ally);
            }
        }
        let by = match cause {
            SinkingCause::Bombard { attacker } => Some(attacker),
            SinkingCause::Rocks => None,
        };
        report_apply.push(Report {
            to: witnesses,
            event: Event::Sunk { ship: victim, by },
        });
    }

    fn afloat_ships(&self) -> BTreeSet<ShipId> {
        self.ships
            .iter()
            .filter(|(_, status)| matches!(status, InternalShipStatus::Afloat { .. }))
            .map(|(id, _)| *id)
            .collect()
    }
}

#[derive(Debug)]
pub struct ValidatedAction {
    ship: ShipId,
    action: Action,
}

impl Chart for WorldChart {
    type ValidatedAction = ValidatedAction;

    fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        todo!()
    } //TODO

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        //TODO(@SpidyAml)
        todo!()
    }

    fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report> {
        //! Remember to add the message for the Report!!

        let mut report_apply: Vec<Report> = Vec::new();

        let author = action.ship;
        let action = action.action;

        match action {
            Action::Move { to } => {
                if let Some(InternalShipStatus::Afloat { position, moored, .. }) = self.ships.get_mut(&author) {
                    *position = to;
                    if let Some(info) = moored.take() {
                        if let Some(island) = self.islands.get_mut(&info.island) {
                            island.leave_berth(author);
                        }
                    }
                }

                if self.map.terrain(to) == Some(Terrain::Rock) {
                    if let Some(InternalShipStatus::Afloat { hull, .. }) = self.ships.get_mut(&author) {
                        *hull = hull.saturating_sub(self.params.rock_damage());
                        if *hull == 0 {
                            self.sink_ship(author, SinkingCause::Rocks, &mut report_apply);
                        } else {
                            let mut witnesses = self.witness_at(to, &[]);
                            witnesses.insert(author);
                            report_apply.push(Report {
                                to: witnesses,
                                event: Event::StruckRock { ship: author },
                            });
                        }
                    }
                }
            }
            Action::Moor { island } => {
                let mut previous_island: Option<IslandId> = None;
                if let Some(InternalShipStatus::Afloat { moored, .. }) = self.ships.get_mut(&author) {
                    if let Some(prev) = moored.take() {
                        previous_island = Some(prev.island);
                    }
                    *moored = Some(MooringInfo { island });
                }

                if let Some(prev_id) = previous_island {
                    if let Some(prev_island) = self.islands.get_mut(&prev_id) {
                        prev_island.leave_berth(author);
                    }
                }

                let mut repaired_points: Option<u32> = None;
                let mut disclosed_history = None;

                if let Some(island_ref) = self.islands.get_mut(&island) {
                    island_ref.moor(author);

                    if let OptionalServiceResponse::Accepted(points) = island_ref.repair_hull(author) {
                        repaired_points = Some(points);
                    }
                    if let OptionalServiceResponse::Accepted(history) = island_ref.ask_history(author) {
                        disclosed_history = Some(history);
                    }
                }

                report_apply.push(Report {
                    to: BTreeSet::from([author]),
                    event: Event::Moored { island },
                });

                if let Some(points) = repaired_points {
                    if let Some(InternalShipStatus::Afloat { hull, .. }) = self.ships.get_mut(&author) {
                        *hull = hull.saturating_add(points).min(self.params.hull_strength);
                        let new_hull = *hull;
                        report_apply.push(Report {
                            to: BTreeSet::from([author]),
                            event: Event::Repaired { island, hull: new_hull },
                        });
                    }
                }

                if let Some(visits) = disclosed_history {
                    report_apply.push(Report {
                        to: BTreeSet::from([author]),
                        event: Event::Visitors { island, visits },
                    });
                }
            }
            Action::AskClue => {
                if let Some(InternalShipStatus::Afloat {
                    moored, owned_clues, ..
                }) = self.ships.get_mut(&author)
                {
                    if let Some(mooring_info) = moored {
                        let island_id = mooring_info.island;
                        if let Some(island) = self.islands.get_mut(&island_id) {
                            let response = island.ask_clue(author);
                            if let IslandResponse::Respond(clue) = response {
                                owned_clues.insert(clue);
                            }
                            report_apply.push(Report {
                                to: BTreeSet::from([author]),
                                event: Event::Answered {
                                    island: island_id,
                                    answer: response,
                                },
                            });
                        }
                    }
                }
            }
            Action::Bombard { target } => {
                let mut sunk = false;
                if let Some(InternalShipStatus::Afloat { hull, .. }) = self.ships.get_mut(&target) {
                    *hull = hull.saturating_sub(self.params.bombard_damage);
                    if *hull == 0 {
                        sunk = true;
                    }
                }

                if sunk {
                    self.sink_ship(target, SinkingCause::Bombard { attacker: author }, &mut report_apply);
                } else if let Some(InternalShipStatus::Afloat { hull, position, .. }) = self.ships.get(&target) {
                    let remaining_hull = *hull;
                    let target_pos = *position;

                    // Report to attacker (hit, not sunk)
                    report_apply.push(Report {
                        to: BTreeSet::from([author]),
                        event: Event::Hit {
                            target,
                            hull_left: remaining_hull,
                        },
                    });

                    // Report to victim and onlookers who can see the victim's cell (directly or via ally)
                    let mut witnesses = self.witness_at(target_pos, &[author, target]);
                    witnesses.insert(target);
                    report_apply.push(Report {
                        to: witnesses,
                        event: Event::Fired { by: author, target },
                    });
                } else {
                    // Target not found / missed
                    report_apply.push(Report {
                        to: BTreeSet::from([author]),
                        event: Event::Missed { target },
                    });
                }
            }
            Action::ProposeAlliance { to } => {
                if let Some(InternalShipStatus::Afloat { outgoing_proposal, .. }) = self.ships.get_mut(&author) {
                    *outgoing_proposal = Some(to);
                }
                // TODO(WG): views::Event has no variant for alliance proposals; notify WG if `to`
                // needs to be informed via Event or ShipView.
            }
            Action::AcceptAlliance { proposer } => {
                if let Some(InternalShipStatus::Afloat {
                    outgoing_proposal,
                    ally,
                    ..
                }) = self.ships.get_mut(&proposer)
                {
                    *outgoing_proposal = None;
                    *ally = Some(author);
                }

                if let Some(InternalShipStatus::Afloat {
                    outgoing_proposal,
                    ally,
                    ..
                }) = self.ships.get_mut(&author)
                {
                    *outgoing_proposal = None;
                    *ally = Some(proposer);
                }

                report_apply.push(Report {
                    to: self.afloat_ships(),
                    event: Event::AllianceFormed {
                        proposer,
                        accepter: author,
                    },
                });
            }
            Action::BreakAlliance => {
                let mut cleanup_ally: Option<ShipId> = None;
                if let Some(InternalShipStatus::Afloat { ally, .. }) = self.ships.get_mut(&author) {
                    cleanup_ally = ally.take();
                }

                if let Some(ex_ally) = cleanup_ally {
                    if let Some(InternalShipStatus::Afloat { ally, .. }) = self.ships.get_mut(&ex_ally) {
                        *ally = None;
                    }
                    report_apply.push(Report {
                        to: self.afloat_ships(),
                        event: Event::AllianceBroken {
                            by: author,
                            with: ex_ally,
                        },
                    });
                }
            }
            Action::Declare => {
                if let Some(InternalShipStatus::Afloat { position, .. }) = self.ships.get_mut(&author) {
                    let declared_cell = *position;
                    if *position == self.treasure {
                        self.game_end = Some(GameEndReason::Declared {
                            winner: author,
                            round: self.round,
                        });
                    }
                    report_apply.push(Report {
                        to: self.afloat_ships(),
                        event: Event::Declared {
                            ship: author,
                            cell: declared_cell,
                        },
                    });
                }
            }
            Action::Hold => {}
        }

        report_apply
    }

    fn advance_round(&mut self) -> Vec<Report> {
        let finished_round = self.round;

        // Increase the round number therefore the wind direction gets updated.
        self.round += 1;

        // Advance every island turn in ascending IslandId order.
        self.islands
            .iter_mut()
            .for_each(|(_, island)| island.round_advance(self.round));

        // Check end-of-game conditions if no winner was declared during the round.
        if self.game_end.is_none() {
            if self
                .ships
                .values()
                .all(|s| matches!(s, InternalShipStatus::Sunk { .. }))
            {
                self.game_end = Some(GameEndReason::AllShipsSunk { round: finished_round });
            } else if self.round > self.params.round_cap {
                self.game_end = Some(GameEndReason::RoundCapReached);
            }
        }

        Vec::new()
    }

    fn view_for(&self, ship: ShipId) -> Option<ShipView> {
        //TODO(@Davide)
        todo!()
    }

    fn spectator_view(&self) -> SpectatorView {
        //TODO(@SpidyAml)
        todo!()
    }

    fn outcome(&self) -> Option<Outcome> {
        //TODO(@Davide)
        todo!()
    }

    fn params(&self) -> Params {
        todo!()
    }

    fn map(&self) -> &impl Map {
        &self.map
    }

    fn weather_seed(&self) -> Seed {
        todo!()
    }

    fn round(&self) -> Round {
        todo!()
    }
}
