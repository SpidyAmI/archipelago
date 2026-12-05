mod world_map;

use crate::chart::world_map::WorldMap;
use clues::Clue;
use geometry::{Cell, Map};
use island::island::{Island, IslandResponse};
use shared::{IslandId, Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

// TODO Types to implement
struct GenError {}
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
struct Event {
    message: String,
}
struct Rejection {}
struct ShipView {}
struct SpectatorView {}
struct Outcome {}

pub struct Report {
    pub to: BTreeSet<ShipId>,
    pub event: Event,
}

impl Report {
    fn new(to: BTreeSet<ShipId>, message: String) -> Self {
        Report {
            to,
            event: Event { message },
        }
    }
}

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
pub struct MooringInfo {
    pub island: IslandId,
}

pub enum ShipStatus {
    Afloat {
        position: Cell,
        hull: u32,
        moored: Option<MooringInfo>,
        ally: Option<ShipId>,
        incoming_proposal: Option<ShipId>, // Add to permit to receive ally request
        outgoing_proposal: Option<ShipId>,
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

    ships: BTreeMap<ShipId, ShipStatus>,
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

impl Chart for WorldChart {
    type ValidatedAction = (ShipId, Action);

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

        match action.1 {
            Action::Move { to } => {
                let ship_status = self.ships.get_mut(&action.0).unwrap();
                match ship_status {
                    ShipStatus::Afloat { position, moored, .. } => {
                        *position = to;
                        match moored {
                            Some(info) => {
                                let island = self.islands.get_mut(&info.island).unwrap();
                                island.leave_berth(action.0);
                            }
                            None => {}
                        }
                    }
                    _ => {}
                }

                report_apply.push(Report::new(
                    BTreeSet::from([action.0]),
                    format!("The ship {:?} moved to {:?}", action.0, to),
                ));
            }
            Action::Moor { island } => {
                let ship_status = self.ships.get_mut(&action.0).unwrap();
                match ship_status {
                    ShipStatus::Afloat { moored, .. } => *moored = Some(MooringInfo { island }),
                    _ => {}
                }
                self.islands.get_mut(&island).unwrap().moor(action.0);
                report_apply.push(Report::new(
                    BTreeSet::from([action.0]),
                    format!("The ship {:?} is now moored at island {:?}", action.0, island),
                ));
            }
            Action::AskClue => {
                let ship_status = self.ships.get_mut(&action.0).unwrap();
                match ship_status {
                    ShipStatus::Afloat {
                        moored, owned_clues, ..
                    } => {
                        if let Some(mooring_info) = moored {
                            let island_id = &mooring_info.island;
                            let response = self.islands.get_mut(island_id).unwrap().ask_clue(action.0);
                            match response {
                                IslandResponse::Respond(clue) => {
                                    owned_clues.insert(clue);
                                    report_apply.push(Report::new(
                                        BTreeSet::from([action.0]),
                                        format!("The ship {:?} received this clue {:?}", action.0, clue),
                                    ));
                                }
                                IslandResponse::Refused => report_apply.push(Report::new(
                                    BTreeSet::from([action.0]),
                                    format!("The ship {:?} has been refused by island {:?}", action.0, island_id),
                                )),
                                IslandResponse::Wait(round_to_wait) => {
                                    report_apply.push(Report::new(
                                        BTreeSet::from([action.0]),
                                        format!(
                                            "The ship {:?} must wait {:?} at island {:?}",
                                            action.0, round_to_wait, island_id
                                        ),
                                    ));
                                }
                                IslandResponse::NothingMore => report_apply.push(Report::new(
                                    BTreeSet::from([action.0]),
                                    format!(
                                        "The {:?} ship has already received the full strength clue by the {:?} island",
                                        action.0, island_id
                                    ),
                                )),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Action::Bombard { target } => {
                struct SunkCleanup {
                    position: Cell, // se serve per la visibilità dei Report
                    moored: Option<MooringInfo>,
                    ally: Option<ShipId>,
                    incoming_proposal: Option<ShipId>,
                    outgoing_proposal: Option<ShipId>,
                    stolen_clues: BTreeSet<Clue>,
                }

                let mut cleanup: Option<SunkCleanup> = None;

                if let Some(target_ship) = self.ships.get_mut(&target) {
                    if let ShipStatus::Afloat {
                        hull,
                        moored,
                        owned_clues,
                        incoming_proposal,
                        outgoing_proposal,
                        ally,
                        position,
                    } = target_ship
                    {
                        *hull -= self.params.bombard_damage;
                        if *hull <= 0 {
                            cleanup = Some(SunkCleanup {
                                position: position.clone(),
                                moored: moored.clone(),
                                ally: ally.clone(),
                                incoming_proposal: incoming_proposal.clone(),
                                outgoing_proposal: outgoing_proposal.clone(),
                                stolen_clues: owned_clues.clone(),
                            });
                            let clues_count = owned_clues.iter().filter(|x| self.original_clues.contains(x)).count();
                            *target_ship = ShipStatus::Sunk {
                                sunk_round: self.round,
                                full_strength_clues_at_sinking: clues_count,
                            };
                        }
                    }

                    if let Some(cleanup) = cleanup {
                        // Cleanup of the ally
                        if let Some(ally_id) = cleanup.ally {
                            if let Some(ally_ship) = self.ships.get_mut(&ally_id) {
                                if let ShipStatus::Afloat { ally, .. } = ally_ship {
                                    *ally = None;
                                }
                            }
                            if let Some(ShipStatus::Afloat { ally, .. }) = self.ships.get_mut(&action.0) {
                                *ally = None;
                            }
                        }

                        // cleanup of the incoming proposal
                        if let Some(incoming_proposal_id) = cleanup.incoming_proposal {
                            if let Some(incoming_proposal) = self.ships.get_mut(&incoming_proposal_id) {
                                if let ShipStatus::Afloat { outgoing_proposal, .. } = incoming_proposal {
                                    *outgoing_proposal = None;
                                }
                            }
                            if let Some(ShipStatus::Afloat { incoming_proposal, .. }) = self.ships.get_mut(&action.0) {
                                *incoming_proposal = None;
                            }
                        }

                        // cleanup of the outgoing proposal
                        if let Some(outgoing_proposal_id) = cleanup.outgoing_proposal {
                            if let Some(outgoing_proposal) = self.ships.get_mut(&outgoing_proposal_id) {
                                if let ShipStatus::Afloat { incoming_proposal, .. } = outgoing_proposal {
                                    *incoming_proposal = None;
                                }
                            }
                            if let Some(ShipStatus::Afloat { outgoing_proposal, .. }) = self.ships.get_mut(&action.0) {
                                *outgoing_proposal = None;
                            }
                        }

                        // transfer of the owned

                        if let Some(target_ship) = self.ships.get_mut(&target) {
                            if let ShipStatus::Afloat { owned_clues, .. } = target_ship {
                                owned_clues.extend(cleanup.stolen_clues);
                            }
                        }

                        // Report to attacker (hit and sunk)
                        report_apply.push(Report::new(
                            BTreeSet::from([action.0]),
                            format!("The ship {:?} hit and sunk {:?}", action.0, target),
                        ));

                        // Report to victim and onlookers who can see the victim's cell (directly or via ally)
                        let mut witnesses = BTreeSet::from([target]);
                        for (ship_id, status) in &self.ships {
                            if *ship_id == action.0 || *ship_id == target {
                                continue;
                            }
                            if let ShipStatus::Afloat { position, ally, .. } = status {
                                let can_see =
                                    geometry::visible(&self.map, *position, cleanup.position, self.params.vision_range);
                                let ally_can_see = ally.is_some_and(|ally_id| {
                                    matches!(
                                        self.ships.get(&ally_id),
                                        Some(ShipStatus::Afloat { position: ally_pos, .. })
                                            if geometry::visible(
                                                &self.map,
                                                *ally_pos,
                                                cleanup.position,
                                                self.params.vision_range,
                                            )
                                    )
                                });
                                if can_see || ally_can_see {
                                    witnesses.insert(*ship_id);
                                }
                            }
                        }
                        report_apply.push(Report::new(
                            witnesses,
                            format!("The ship {:?} fired at {:?} and sunk it", action.0, target),
                        ));
                    } else if let Some(ShipStatus::Afloat { hull, position, .. }) = self.ships.get(&target) {
                        let remaining_hull = *hull;
                        let target_pos = *position;

                        // Report to attacker (hit, not sunk)
                        report_apply.push(Report::new(
                            BTreeSet::from([action.0]),
                            format!(
                                "The ship {:?} hit {:?} (remaining hull: {})",
                                action.0, target, remaining_hull
                            ),
                        ));

                        // Report to victim and onlookers who can see the victim's cell (directly or via ally)
                        let mut witnesses = BTreeSet::from([target]);
                        for (ship_id, status) in &self.ships {
                            if *ship_id == action.0 || *ship_id == target {
                                continue;
                            }
                            if let ShipStatus::Afloat { position, ally, .. } = status {
                                let can_see =
                                    geometry::visible(&self.map, *position, target_pos, self.params.vision_range);
                                let ally_can_see = ally.is_some_and(|ally_id| {
                                    matches!(
                                        self.ships.get(&ally_id),
                                        Some(ShipStatus::Afloat { position: ally_pos, .. })
                                            if geometry::visible(
                                                &self.map,
                                                *ally_pos,
                                                target_pos,
                                                self.params.vision_range,
                                            )
                                    )
                                });
                                if can_see || ally_can_see {
                                    witnesses.insert(*ship_id);
                                }
                            }
                        }
                        report_apply.push(Report::new(
                            witnesses,
                            format!("The ship {:?} fired at {:?}", action.0, target),
                        ));
                    }
                } else {
                    // Target not found / missed
                    report_apply.push(Report::new(
                        BTreeSet::from([action.0]),
                        format!("The ship {:?} missed {:?}", action.0, target),
                    ));
                }
            }
            Action::ProposeAlliance { to } => {
                if let Some(ship_receiving_an_alliance_proposal) = self.ships.get_mut(&to) {
                    if let ShipStatus::Afloat { incoming_proposal, .. } = ship_receiving_an_alliance_proposal {
                        *incoming_proposal = Some(action.0);
                    }
                }
                report_apply.push(Report::new(
                    BTreeSet::from([action.0, to]),
                    format!("The ship {:?} proposed an alliance to {:?}", action.0, to),
                ));
            }
            Action::AcceptAlliance { proposer } => {
                // ! Ask the team if it's necessary to cancel the outgoing and the incoming for the related ships

                if let Some(proposer_ship) = self.ships.get_mut(&proposer) {
                    if let ShipStatus::Afloat {
                        outgoing_proposal,
                        ally,
                        ..
                    } = proposer_ship
                    {
                        *outgoing_proposal = None;
                        *ally = Some(action.0);
                    }
                }

                if let Some(this_ship) = self.ships.get_mut(&action.0) {
                    if let ShipStatus::Afloat {
                        incoming_proposal,
                        ally,
                        ..
                    } = this_ship
                    {
                        *incoming_proposal = None;
                        *ally = Some(action.0);
                    }
                }

                let all_ships: BTreeSet<ShipId> = self.ships.keys().copied().collect();
                report_apply.push(Report::new(
                    all_ships,
                    format!(
                        "The ship {:?} accepted the alliance proposal from {:?}",
                        action.0, proposer
                    ),
                ));
            }
            Action::BreakAlliance => {
                let mut cleanup_ally: Option<ShipId> = None;
                if let Some(this_ship) = self.ships.get_mut(&action.0) {
                    if let ShipStatus::Afloat { ally, .. } = this_ship {
                        if let Some(ally) = ally {
                            cleanup_ally = Some(ally.clone());
                        }

                        *ally = None;
                    }
                }

                if let Some(ex_ally) = cleanup_ally {
                    if let Some(ex_ally_ship) = self.ships.get_mut(&ex_ally) {
                        if let ShipStatus::Afloat { ally, .. } = ex_ally_ship {
                            *ally = None;
                        }
                    }
                    let all_ships: BTreeSet<ShipId> = self.ships.keys().copied().collect();
                    report_apply.push(Report::new(
                        all_ships,
                        format!("The ship {:?} broke its alliance with {:?}", action.0, ex_ally),
                    ));
                }
            }
            Action::Declare => {
                if let Some(this_ship) = self.ships.get_mut(&action.0) {
                    if let ShipStatus::Afloat { position, .. } = this_ship {
                        let declared_cell = *position;
                        if *position == self.treasure {
                            self.game_end = Some(GameEndReason::Declared {
                                winner: action.0,
                                round: self.round,
                            })
                        }
                        let all_ships: BTreeSet<ShipId> = self.ships.keys().copied().collect();
                        report_apply.push(Report::new(
                            all_ships,
                            format!("The ship {:?} declared the treasure at {:?}", action.0, declared_cell),
                        ));
                    }
                }
            }
            Action::Hold => {}
        }

        report_apply
    }

    fn advance_round(&mut self) -> Vec<Report> {
        let mut report_advance: Vec<Report> = Vec::new();

        // Increase the round number therefore the wind direction gets updated.
        self.round += 1;
        report_advance.push(Report {
            to: self
                .ships
                .iter()
                .filter(|(_, status)| matches!(status, ShipStatus::Afloat { .. }))
                .map(|(id, _)| *id)
                .collect(),
            event: Event {
                message: format!("The round as advanced at {}", self.round),
            },
        });

        // Advance every island turn
        self.islands
            .iter_mut()
            .for_each(|(_, island)| island.round_advance(self.round));

        // The apply() function update the GameEndingReason and the advance_round() understand it
        match &self.game_end {
            None => {
                if self.ships.values().all(|s| matches!(s, ShipStatus::Sunk { .. })) {
                    self.game_end = Some(GameEndReason::AllShipsSunk { round: self.round });
                    report_advance.push(Report {
                        to: self
                            .ships
                            .iter()
                            .filter(|(_, status)| matches!(status, ShipStatus::Afloat { .. }))
                            .map(|(id, _)| *id)
                            .collect(),
                        event: Event {
                            message: format!("Tutte le navi sono affondate nel round {:?}!", self.round),
                        },
                    })
                } else if self.round >= self.params.round_cap {
                    self.game_end = Some(GameEndReason::RoundCapReached);
                    // Message for the log
                    report_advance.push(Report {
                        to: self
                            .ships
                            .iter()
                            .filter(|(_, status)| matches!(status, ShipStatus::Afloat { .. }))
                            .map(|(id, _)| *id)
                            .collect(),
                        event: Event {
                            message: "Il round limite è stato raggiunto!".to_string(),
                        },
                    })
                }
            }
            Some(GameEndReason::Declared { winner, round }) => report_advance.push(Report {
                to: self.ships.iter().map(|(id, _)| *id).collect(),
                event: Event {
                    message: format!(
                        "La nave {:?} ha trovato il tesoro nel round {:?}! Il gioco è concluso",
                        winner, round
                    ),
                },
            }),
            _ => {}
        }

        report_advance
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
