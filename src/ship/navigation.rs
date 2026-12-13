//! This file only contains navigation related algorithms

use geometry::{Cell, Map};

pub struct Navigator {
    map: Box<dyn Map>,
}

impl Navigator {
    pub fn navigate(&self, from: Cell, to: NavigationTarget) -> Cell {
        //TODO, temporary return, to adapt with a match on `to` of type NavigationTarget
        Cell { q: 0, r: 0 }
    }

    pub fn is_water(&self, to_validate: Cell) -> bool {
        self.map.is_water(to_validate)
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
