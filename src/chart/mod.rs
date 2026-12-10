mod world_map;

use crate::chart::world_map::WorldMap;
use clues::Clue;

use shared::{IslandId, Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet};

use std::fmt::Debug;
use geometry::{visible, Cell, Map, Terrain};
use island::island::{Island, IslandResponse, OptionalServiceResponse};

use views::{ Rejection, SpectatorView, ShipStatus, ShipView};

// TODO Types to implement
struct GenError {}
struct Action {}
struct ValidatedAction {}
struct Outcome {}

struct Report{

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
    type ValidatedAction = (); //TODO
    
    fn generate(seed: Seed, params: &Params) -> Result<WorldChart, GenError> {
        //TODO(@TizioGrigio0)
        todo!()
    }

    fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection> {
        //TODO(@SpidyAml)
        todo!()
    }

    fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report> {
        //TODO(@Fr4nk40016)
        todo!()
    }

    fn advance_round(&mut self) -> Vec<Report> {
        //TODO(@Fr4nk40016)
        todo!()
    }

    fn view_for(&self, ship: ShipId) -> Option<ShipView> {
        let status = self.ships.get(&ship)?;
        let (my_cell,ally) = match status {
            &ShipStatus::Sunk { .. } => {return None;}
            &ShipStatus::Afloat { position:my_cell,ally,.. } => {(my_cell,ally)}
        };
        let allay_cell = match ally {
            Some(ally_id) => match self.ships.get(&ally_id){
                Some(&ShipStatus::Afloat {position,..}) => {Some(position)}
               _=> {None}

            },
            None => {None}
        };
        let mut view =Vec::new();

        for (&other_id, other_status) in &self.ships{
            match other_status{
                &ShipStatus::Afloat { position:other_cell,.. } => {
                    let seen_by_self = visible(&self.map, *my_cell, other_cell, self.params.vision_range);
                    let seen_by_ally = match allay_cell {
                        None => {false}
                        Some(a_cell) => {visible(&self.map,*a_cell,other_cell,self.params.vision_range)}
                    };
                    if seen_by_ally || seen_by_self{
                        view.push((other_id,other_cell));
                    }
                }
                &ShipStatus::Sunk { .. } => {}
            }
        }
        Some(ShipView{ view, ship_status: status.clone() })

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
