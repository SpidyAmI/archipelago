mod types;
mod world_map;

use crate::chart::world_map::WorldMap;
use clues::{Axis, Bound, Clue};
use geometry::{Cell, Map, Terrain};
use island::island::Island;
use rand::RngExt;
use rand::seq::IteratorRandom;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use shared::{IslandId, Params, Round, Seed, ShipId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Debug;
use std::mem;
use views::{Rejection, Report, ShipView, SpectatorView};

/* NOTE: ALL OF THE FOLLOWING SHOULD BE DELETED AFTER IT GETS IMPLEMENTED IN THE COMMON CODE */
// Rely on ‘thiserror’ crate
use thiserror::Error;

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

#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// Generator error item
pub enum GenErrItem {
    Island,
    Cliff,
    Rock,
    Treasure,
}

#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
/// Generator error
pub enum GenError {
    /// Fails step 2
    #[error("‘archipelago_radius‘ <= ‘vision_range‘.")]
    VisionRangeTooHigh,
    /// Fails steps 3-5 and 7
    #[error("Cannot place ‘{item:?}‘, the sea might be too crowded.")]
    CantPlace { item: GenErrItem },
    /// Fails step 6
    #[error("The water is not connected by clear water alone.")]
    WaterNotConnected,
    /// Fails step 9
    #[error("The Clues do not narrow the sea down to a single cell.")]
    Unsolvable,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct ShipStanding {
    pub ship: ShipId,
    pub full_clues: u8,
    /// None if still afloat at game end; Some(r) if sunk on round r.
    pub sunk_round: Option<Round>,
}
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// A Ship declared the Treasure’s cell correctly.
    Declared { winner: ShipId, treasure: Cell },
    /// The round limit was reached without a correct declaration.
    RoundCap { ranking: [ShipStanding; 6] },
    /// Every Ship sank before a correct declaration or the round cap.
    AllSunk { ranking: [ShipStanding; 6] },
}

/* ----------------------------------------------------------------------- */

const ISLAND_MAX_SIZE: usize = 3;
const CLIFF_MAX_SIZE: usize = 4;
const MAX_ROCK_FORMATION_LENGTH: usize = 5;
const GENERATE_MAX_ATTEMPTS: usize = 10;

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

impl WorldChart {
    // TODO: Implement methods for island placing, cliff placing and rock placing

    /// Returns `true` if all the [`Terrain::Clear`] cells are connected and can be reached
    /// Returns `false` if it's not possible, or if there are no [`Terrain::Clear`] cells
    fn is_clear_water_connected(grid: &WorldMap) -> bool {
        let Some(start) = grid.clear_cells().next() else {
            return false; // If there are no clear cells something has clearly gone wrong
        };

        let mut visited = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);

        // Run BFS to check if all water is connected
        while let Some(current) = queue.pop_front() {
            for neighbor in current.neighbours() {
                if grid.terrain(neighbor) == Some(Terrain::Clear) && visited.insert(neighbor) {
                    queue.push_back(neighbor);
                }
            }
        }

        visited.len() == grid.clear_cells().count()
    }
}
impl Chart for WorldChart {
    type ValidatedAction = (); //TODO

    fn generate(seed: Seed, params: &Params) -> Result<WorldChart, GenError> {
        // TODO: make a macro to retry instead of doing continue 'attempt and adding a count every time
        let radius = params.archipelago_radius;
        // Immediatly fail if the vision range is too high
        if params.vision_range >= radius {
            return Err(GenError::VisionRangeTooHigh);
        }

        // Generate different seeds for weather and map generation to avoid
        // N.B.: This fix was proposed by AI, when asking about how to have randomness correctly considered the possibility to reverse engineer it.
        let mut root_rng = ChaCha8Rng::seed_from_u64(seed);
        let gen_seed: u64 = root_rng.random();
        let weather_seed: Seed = root_rng.random(); // The seed that the wind will use
        let mut rng = ChaCha8Rng::seed_from_u64(gen_seed); // The seed used to generate everything

        let island_count = params.island_count;
        let cliff_count = params.cliff_count;
        let rock_count = params.rock_count;

        let mut current_attempt = 0; // Generate should only try generating the map GENERATE_ATTEMPTS time, after that it should fail
        let mut current_error: GenError = GenError::Unsolvable;

        let base_grid = WorldMap::new(radius);
        let base_grid = match base_grid {
            Ok(x) => x,
            Err(x) => todo!(), // TODO: parse the MapError into a GenError
        };

        let ship_position = base_grid.corners().map(|x| Some(x));
        let ships: BTreeMap<ShipId, ShipStatus> = ship_position
            .iter()
            .enumerate()
            .map(|(id, position)| (ShipId(id as u8), ShipStatus::Afloat {
                position: position.unwrap(),
                hull: params.hull_strength,
                moored: None,
                ally: None,
                outgoing_proposal: None,
                owned_clues: Default::default(),
            })).collect();

        'attempt: while current_attempt < GENERATE_MAX_ATTEMPTS {
            // We label this loop because we might have to restart from inside another loop
            let mut grid = base_grid.clone();

            // TODO: If the current attempt is not the first, log the saved error
            // Parameters for building the chart at the end
            let mut islands: BTreeMap<IslandId, Box<dyn Island>> = BTreeMap::new();


            let mut valid_cells = grid.valid_start_generation_cells(); // These are the cells that are valid to place the treasure and the islands
            let mut rock_valid_cells = valid_cells.clone(); // These are the cells that are valid to place rocks
            // The cells that are valid to place cliffs are defined further in

            // We place `island_count` islands
            for island_id in 0..island_count {
                // We decide the starting position of the island
                let Some(&start_cell) = valid_cells.iter().choose(&mut rng) else {
                    current_error = GenError::CantPlace {
                        item: GenErrItem::Island,
                    };
                    current_attempt += 1;
                    continue 'attempt;
                };

                // We pick the size of the island, and we iterate over that length
                let island_size = rng.random_range(1..=ISLAND_MAX_SIZE);
                let mut footprint = BTreeSet::from([start_cell]); // The list of all the cells that are invalid after this island creation

                // Grow the island up to the generated size `island_size`
                while footprint.len() < island_size {
                    let available: BTreeSet<Cell> = footprint
                        .iter()
                        .flat_map(|&c| c.neighbours()) // Get the neighbors
                        .filter(|n| valid_cells.contains(n) && !footprint.contains(n)) // Filter invalid cells
                        .collect();

                    let Some(&next_cell) = available.iter().choose(&mut rng) else {
                        break; // Stop early if there is no available spots, a smaller connected footprint is still valid
                    };

                    footprint.insert(next_cell);
                }

                // Write the island to the grid and invalidate the cells
                for &cell in &footprint {
                    grid.set(cell, Terrain::Island(IslandId(island_id)));
                    valid_cells.remove(&cell);
                    rock_valid_cells.remove(&cell);
                    for neighbor in cell.neighbours() {
                        valid_cells.remove(&neighbor);
                    }
                }

                // TODO: Make generate assign island implementations to island IDs
                // Generate a random number that dictates which implementation will be used
                // Assign it
                // islands.insert(IslandId(island_id), todo!());
            }

            // TODO: Make the cliff generation cooler
            // We place `cliff_count` cliffs
            let mut placed_cliffs = 0;
            // Cliff valid cells branches from a snapshot after the islands were already generated
            let mut cliff_valid_cells = valid_cells.clone();
            while placed_cliffs < cliff_count {
                // We decide the starting position of the cliff
                let Some(&start_cell) = cliff_valid_cells.iter().choose(&mut rng) else {
                    current_error = GenError::CantPlace {
                        item: GenErrItem::Cliff,
                    };
                    current_attempt += 1;
                    continue 'attempt;
                };

                // We pick the size of the cliff, and we iterate over that length
                let remaining = usize::from(cliff_count - placed_cliffs);
                let cliff_size = rng.random_range(1..=CLIFF_MAX_SIZE).min(remaining);
                let mut footprint = BTreeSet::from([start_cell]); // The list of all the cells that are invalid after this cliff creation
                placed_cliffs += 1;
                // Grow the cliff up to the generated size `cliff_size`
                while footprint.len() < cliff_size {
                    let available: BTreeSet<Cell> = footprint
                        .iter()
                        .flat_map(|&c| c.neighbours()) // Get the neighbors
                        .filter(|n| cliff_valid_cells.contains(n) && !footprint.contains(n)) // Filter invalid cells
                        .collect();

                    let Some(&next_cell) = available.iter().choose(&mut rng) else {
                        break; // Stop early if there is no available spots, a smaller connected footprint is still valid
                    };

                    footprint.insert(next_cell);
                    placed_cliffs += 1;
                }

                // Write the cliff to the grid and invalidate the cells
                // Note: things can spawn close to a cliff, even other cliffs
                for &cell in &footprint {
                    grid.set(cell, Terrain::Cliff);
                    valid_cells.remove(&cell);
                    cliff_valid_cells.remove(&cell);
                    rock_valid_cells.remove(&cell);
                    for neighbor in cell.neighbours() {
                        valid_cells.remove(&neighbor);
                    }
                }
            }
            drop(cliff_valid_cells); // We drop it to make sure we don't use it later

            // TODO: Make the rock generation cooler (it should be a big line)
            // We place `rock_count` rocks
            let mut placed_rocks: u16 = 0;
            while placed_rocks < rock_count {
                // We decide the starting position of the rock
                let Some(&start_cell) = rock_valid_cells.iter().choose(&mut rng) else {
                    current_error = GenError::CantPlace { item: GenErrItem::Rock };
                    current_attempt += 1;
                    continue 'attempt;
                };

                // We pick the size of the rock, and we iterate over that length
                let remaining = usize::from(rock_count - placed_rocks);
                let rock_formation_len = rng.random_range(1..=MAX_ROCK_FORMATION_LENGTH).min(remaining);
                let mut footprint = BTreeSet::from([start_cell]); // The list of all the cells that are invalid after this rock formation creation
                placed_rocks += 1;
                // Grow the island up to the generated size `rock_formation_len`
                while footprint.len() < rock_formation_len {
                    let available: BTreeSet<Cell> = footprint
                        .iter()
                        .flat_map(|&c| c.neighbours()) // Get the neighbors
                        .filter(|n| rock_valid_cells.contains(n) && !footprint.contains(n)) // Filter invalid cells
                        .collect();

                    let Some(&next_cell) = available.iter().choose(&mut rng) else {
                        break; // Stop early if there is no available spots, a smaller connected footprint is still valid
                    };

                    footprint.insert(next_cell);
                    placed_rocks += 1;
                }

                // Write the rock formation to the grid and invalidate the cells
                // Note: rocks don't invalidate the space around them
                for &cell in &footprint {
                    grid.set(cell, Terrain::Rock);
                    valid_cells.remove(&cell);
                    rock_valid_cells.remove(&cell);
                }
            }
            drop(rock_valid_cells); // We drop it to make sure we don't use it later

            // We check if every water cell is reachable
            let Some(start) = grid.clear_cells().next() else {
                // This step is part of the rejection loop, if it fails, retry
                current_error = GenError::WaterNotConnected;
                current_attempt += 1;
                continue;
            };

            if !Self::is_clear_water_connected(&grid) {
                // This step is part of the rejection loop, if it fails, retry
                current_error = GenError::WaterNotConnected;
                current_attempt += 1;
                continue;
            }

            // We place the treasure
            let Some(&treasure) = valid_cells.iter().choose(&mut rng) else {
                // This step is part of the rejection loop, if it fails, retry
                current_error = GenError::CantPlace {
                    item: GenErrItem::Treasure,
                };
                current_attempt += 1;
                continue;
            };

            // Generate the clues (greedy approach)
            let mut clues = BTreeSet::new();
            let mut possible_cells: BTreeSet<Cell> = grid.clear_cells().collect();
            for (&island_id, _) in islands.iter() {
                // We select a random cell of the island `island_id`
                let Some(source) = grid.get_island_cells(island_id).choose(&mut rng) else {
                    // This should never panic, but an extra guard never hurts
                    current_error = GenError::CantPlace {
                        item: GenErrItem::Island,
                    };
                    current_attempt += 1;
                    continue 'attempt;
                };
                // Pick a random cell from a different island (for `Clue::Nearer`)
                // NOTE: other_source could be None if we only have one island.
                let other_source = (0..island_count)
                    .map(|x| IslandId(x))
                    .filter(|&id| id != island_id)
                    .choose(&mut rng)
                    .and_then(|other_id| grid.get_island_cells(other_id).choose(&mut rng));

                // We test all types of clues, and pick the one that removes the most cells from the current positions
                let dist = source.distance(treasure);
                let mut candidates = vec![
                    Clue::Within {
                        centre: source,
                        radius: dist,
                    },
                    Clue::HalfPlane {
                        axis: Axis::Q,
                        bound: Bound::AtLeast(treasure.q),
                    },
                    Clue::HalfPlane {
                        axis: Axis::Q,
                        bound: Bound::AtMost(treasure.q),
                    },
                    Clue::HalfPlane {
                        axis: Axis::R,
                        bound: Bound::AtLeast(treasure.r),
                    },
                    Clue::HalfPlane {
                        axis: Axis::R,
                        bound: Bound::AtMost(treasure.r),
                    },
                    Clue::HalfPlane {
                        axis: Axis::S,
                        bound: Bound::AtLeast(treasure.s()),
                    },
                    Clue::HalfPlane {
                        axis: Axis::S,
                        bound: Bound::AtMost(treasure.s()),
                    },
                ];

                if let Some(beyond_radius) = dist.checked_sub(1) {
                    candidates.push(Clue::Beyond {
                        centre: source,
                        radius: beyond_radius,
                    });
                }

                // If there is another source, we try generating clues with those too
                if let Some(other_source) = other_source {
                    let other_dist = other_source.distance(treasure);
                    if dist < other_dist {
                        candidates.push(Clue::Nearer {
                            a: source,
                            b: other_source,
                        });
                    } else if dist > other_dist {
                        candidates.push(Clue::Nearer {
                            a: other_source,
                            b: source,
                        });
                    }
                }

                let Some(best_clue) = candidates
                    .into_iter()
                    .filter(|clue| !clues.contains(clue))
                    .max_by_key(|&clue| {
                        possible_cells
                            .iter()
                            .filter(|&&cell| !clue.holds(cell))
                            .count()
                    })
                else { // This shouldn't happen, but again, better to have a guard than not (just don't use unwrap())
                    current_error = GenError::Unsolvable;
                    current_attempt += 1;
                    continue 'attempt;
                };

                possible_cells.retain(|&cell| best_clue.holds(cell));
                clues.insert(best_clue);
            }

            // Check for solvability (clues only point to one cell)
            if possible_cells.len() != 1 || clues.len() != usize::from(island_count) {
                current_error = GenError::Unsolvable;
                current_attempt += 1;
                continue 'attempt;
            }

            let chart = WorldChart {
                map: grid,
                params: *params,
                ships,
                islands,
                treasure,
                original_clues: clues,
                round: 0,
                weather_seed,
                log: todo!(), // Add the log
                game_end: None,
            };

            return Ok(chart);
        }
        // TODO: Log the fact that this was the last try
        Err(current_error)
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
