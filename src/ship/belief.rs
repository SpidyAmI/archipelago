//! Clue and trust (allies) related logic

use clues::Clue;
use geometry::Cell;
use shared::{IslandId, ShipId};
use std::collections::{BTreeMap, BTreeSet};

// Will be borrowed every round to the new leaf
pub(crate) struct Beliefs {
    pub treasure: Option<Cell>,
    pub valid_treasure_cells: BTreeSet<Cell>,
    pub actual_berth: Option<IslandId>,
    pub turn_waited_berth: Option<u32>,
    // As you identify the island, the value it holds is a list of Clue and for each Clue the cells that holds
    pub trusty_clues: BTreeMap<IslandId, Clue>,
    pub untrusty_clues: BTreeMap<ShipId, Vec<Clue>>, // TODO, we'll need to define if these should be taken into consideration, and when to remove them
    pub liars: Vec<ShipId>, // A list of ships that have lied to us in the past, therefore mortal enemies
    // Tuple of enemy and last position known.
    // TODO fix ..
    // Last position known can be derived based on where our ship spawned since ships are spawned clockwise
    // TODO ..
    pub targetEnemy: Option<(ShipId, Cell)>,
    // tuple of island, cell and potential stay
    pub targetIsland: Option<(IslandId, Cell, u32)>,
    pub island_position: Vec<(IslandId, Cell)>,
    pub max_ships_hull: u32,
    pub total_rounds: u32,
    pub other_failed_declarations: u32,
    pub bombard_damage: u32,
    pub bombard_range: u32,
    pub total_cells: u32,
    pub starting_clear_cells: u64,
    pub to_ally: Option<ShipId>,
    pub to_betray: Option<(ShipId, Cell)>,
    pub incoming_proposals: BTreeSet<ShipId>,
    pub ship_position: Vec<Option<Cell>>,
}
