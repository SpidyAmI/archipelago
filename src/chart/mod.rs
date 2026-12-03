mod world_map;

use crate::chart::world_map::WorldMap;
use clues::Clue;
use geometry::{Cell, Map};
use island::island::Island;
use shared::{IslandId, Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{format, Debug};

// TODO Types to implement
struct GenError {}
struct Action {}
struct Event {
    message: String,
}
struct ValidatedAction {}
struct Rejection {}
struct ShipView {}
struct SpectatorView {}
struct Outcome {}

pub struct Report {
    pub to: BTreeSet<ShipId>,
    pub event: Event,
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
    pub rounds_waited: u32,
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
    type ValidatedAction = ();

    fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        todo!()
    } //TODO

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        //TODO(@SpidyAml)
        todo!()
    }

    fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report> {
        todo!()
    }

    fn advance_round(&mut self) -> Vec<Report> {
        let mut report_advance: Vec<Report> = Vec::new();

        // Increase the round number therefore the wind direction gets updated.
        self.round += 1;
        report_advance.push(Report {
            to: self.ships
                .iter()
                .filter(|(_, status)| {matches!(status, ShipStatus::Afloat {..})})
                .map(|(id, _)| *id)
                .collect(),
            event: Event {
                message: format!("The round as advanced at {}", self.round),
            },
        });

        // Advance every island turn
        self.islands.iter_mut().for_each(|(_, island)| {island.round_advance(self.round)});

        // Check of all the ending conditions
        // ALL SHIPS ARE SUNK





        // The apply() function update the GameEndingReason and the advance_round() understand it
        match &self.game_end {
            None => {
                if self.ships.values().all(|s| matches!(s, ShipStatus::Sunk {..}))
                {
                    self.game_end = Some(GameEndReason::AllShipsSunk { round: self.round });
                    report_advance.push(Report{
                                    to: self.ships
                                        .iter()
                                        .filter(|(_, status)| {matches!(status, ShipStatus::Afloat {..})})
                                        .map(|(id, _)| *id)
                                        .collect(),
                                    event: Event {
                                        message: format!("Tutte le navi sono affondate nel round {:?}!", self.round),
                                    },
                                })

                }else if self.round >= self.params.round_cap{
                    self.game_end = Some(GameEndReason::RoundCapReached);
                    // Message for the log
                    report_advance.push(Report{
                        to: self.ships
                            .iter()
                            .filter(|(_, status)| {matches!(status, ShipStatus::Afloat {..})})
                            .map(|(id, _)| *id)
                            .collect(),
                        event: Event {
                            message: "Il round limite è stato raggiunto!".to_string(),
                        },
                    })
                }
            }
            Some(GameEndReason::Declared { winner, round }) => {
                report_advance.push(Report{
                                to: self.ships.iter().map(|(id, _)| {
                                    *id
                                }).collect(),
                                event: Event {
                                    message: format!("La nave {:?} ha trovato il tesoro nel round {:?}! Il gioco è concluso", winner, round),
                                },
                            })
            },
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
