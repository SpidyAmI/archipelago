use crate::ship::belief::Beliefs;
use crate::ship::navigation::Navigator;
use crate::ship::strategy::behaviour::behaviour_controller::BehaviourController;
use crate::ship::strategy::macro_obj::macro_obj_controller::MacroObjController;
use geometry::Map;
use messages::harness_prelude::Action;
use shared::Params;
use std::collections::{BTreeMap, BTreeSet};
use views::{ShipStatus, ShipView};
use crate::ship::strategy::behaviour::situation::CurrentSituation;

pub struct BigController<'a, M: Map> {
    behaviour_controller: BehaviourController,
    macro_obj_controller: MacroObjController<'a, M>,
    ship_status: ShipStatus,
    params: Params,
    beliefs: Beliefs,
    navigator: Navigator<M>,
}

impl<'a, M: Map> BigController<'a, M> {
    pub fn new(sw: ShipView, pm: Params, map: M, navigator: Navigator<M>) -> Self {
        BigController {
            behaviour_controller: BehaviourController::default(),
            macro_obj_controller: MacroObjController::new(),
            ship_status: sw.ship_status,
            params: pm,
            beliefs: Beliefs {
                treasure: None,
                valid_treasure_cells: navigator.valid_start_generation_cells(),
                actual_berth: None,
                turn_waited_berth: None,
                trusty_clues: BTreeMap::new(),
                untrusty_clues: BTreeMap::new(),
                liars: vec![],
                targetEnemy: None,
                targetIsland: None,
                island_position: navigator.island_position(),
                max_ships_hull: pm.hull_strength,
                total_rounds: pm.round_cap,
                other_failed_declarations: 0,
                bombard_damage: pm.bombard_damage,
                bombard_range: pm.bombard_range,
                total_cells: 3 * pm.archipelago_radius * (pm.archipelago_radius + 1) + 1,
                starting_clear_cells: navigator.valid_start_generation_cells().len() as u64,
                to_ally: None,
                to_betray: None,
                incoming_proposals: BTreeSet::new(),
                ship_position: sw.ship_position.iter().map(|(_, c)| *c).collect(),
            },
            navigator: navigator,
        }
    }

    pub fn compute_round_decision(&mut self) -> Action {
        // get the current behaviour and calls get_action on the macroObbj 
        // that will internally call the get_action on a new generated Leaf
        todo!()
    }
}
