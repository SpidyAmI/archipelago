//! This file only contains navigation related algorithms

use geometry::{Cell, Map};
use shared::IslandId;
use std::collections::{BTreeMap, BTreeSet};

pub struct Navigator<M: Map> {
    pub(crate) map: M,
}

impl<M: Map> Navigator<M> {
    pub fn navigate(&self, from: Cell, to: NavigationTarget) -> Cell {
        //TODO, temporary return, to adapt with a match on `to` of type NavigationTarget
        Cell { q: 0, r: 0 }
    }

    pub fn is_water(&self, to_validate: Cell) -> bool {
        self.map.is_water(to_validate)
    }

    pub fn valid_start_generation_cells(&self) -> BTreeSet<Cell> {
        todo!()
    }

    pub fn island_position(&self) -> Vec<(IslandId, Cell)> {
        todo!()
    }
}

pub enum NavigationTarget {
    // next cell for the fastest path, can take damage during the path both from rocks or ships
    MaximalPriority(Cell),
    // next cell for the fastest path. Avoid danger at all costs
    MaximalCautiousness(Cell),
    // next cell for the fastest path in a rock
    Suicide,
}
