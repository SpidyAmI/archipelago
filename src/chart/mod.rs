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

pub struct MooringInfo {
    pub island: IslandId,
}

pub enum ShipStatus {
    Afloat {
        position: Cell,
        hull: u32,
        moored: Option<MooringInfo>,
        ally: Option<ShipId>,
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
    original_clues: BTreeSet<Clue>, // Max strenght clues generated at the start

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
                // TO REVIEW: You need to tell to the island that you left the berth

                let ship_status = self.ships.get_mut(&action.0).unwrap();
                match ship_status {
                    ShipStatus::Afloat { position, .. } => *position = to,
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
                let mut target_ship = self.ships.get_mut(&target);
                if let Some(ShipStatus::Afloat {
                    position,
                    hull,
                    moored,
                    ally,
                    // Add incoming proposal
                    outgoing_proposal,
                    owned_clues,
                }) = target_ship
                {
                    *hull -= self.params.bombard_damage;
                    if *hull <= 0 {
                        // The ship leaves the berth if sunk
                        if let Some(mooring_info) = moored {
                            if let Some(mut island) = self.islands.get_mut(&mooring_info.island) {
                                island.leave_berth(action.0)
                            }
                        }

                        // Change the ShipStatus to Sunk
                        target_ship = Some(&mut ShipStatus::Sunk {
                            sunk_round: self.round,
                            full_strength_clues_at_sinking: owned_clues
                                .iter()
                                .filter(|x| self.original_clues.contains(x))
                                .count(),
                        });
                    }
                }
            }
            Action::ProposeAlliance { .. } => {}
            Action::AcceptAlliance { .. } => {}
            Action::BreakAlliance => {}
            Action::Declare => {}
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
