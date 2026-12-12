//! Clue and trust (allies) related logic

use clues::Clue;
use geometry::Cell;
use shared::{IslandId, ShipId};
use std::collections::{BTreeMap, BTreeSet};

struct Beliefs {
    valid_treasure_cell: BTreeSet<Cell>,
    trusty_clues: BTreeMap<IslandId, Clue>,
    untrusty_clues: BTreeMap<ShipId, Vec<Clue>>, // TODO, we'll need to define if these should be taken into consideration, and when to remove them
    liars: Vec<ShipId>, // A list of ships that have lied to us in the past, therefore mortal enemies
}
