use std::marker::PhantomData;
use geometry::Map;
use messages::harness_prelude::Action;
use crate::ship::strategy::behaviour::BehaviourState;
use crate::ship::strategy::macro_obj::macro_obj::{Declaration, Defensive, Gathering, Hunting, MacroObj, MacroObjState, Sabotage};
use crate::ship::tactics::leaves::{Leaf, LeafState};

pub struct MacroObjController<'a, M:Map> {
    _marker : PhantomData<&'a M>,
}

// Possible Macro Obj : pub(crate) enum MacroObjState {
//     Gathering(MacroObj<Gathering>), ---> Callable in Prudent, Opportunistic
//     Sabotage(MacroObj<Sabotage>), ---> Callable in Opportunistic, Desperate
//     Hunting(MacroObj<Hunting>), ---> Callable in Bold, Opportunistic, Desperate
//     Declaration(MacroObj<Declaration>), ---> Callable in Prudent, Bold, Desperate
//     Defensive(MacroObj<Defensive>), ---> Callable in Desperate, Prudent
// }

// Possible BehaviourState: pub(crate) enum BehaviourState {
//     Prudent(Behaviour<Prudent>), --> Calls Gathering, Declaration, Defensive
//     Bold(Behaviour<Bold>), ---> Calls Hunting, Declaration, Gathering
//     Opportunistic(Behaviour<Opportunistic>), ---> Sabotage, Hunting, Gathering
//     Desperate(Behaviour<Desperate>), ---> Hunting, Declaration, Defensive, Seppuku
// }


impl<'a, M: Map> MacroObjController<'a, M>{
    
    pub fn new() -> MacroObjController<'a, M>{
        MacroObjController{_marker : PhantomData}
    }
    
    // Update internal MacroObjState
    pub fn update(&mut self, curr_state: MacroObjState, curr_behaviour : BehaviourState) -> MacroObjState {
        match curr_behaviour {
            BehaviourState::Prudent(_) => {todo!()}
            BehaviourState::Bold(_) => {todo!()}
            BehaviourState::Opportunistic(_) => {todo!()}
            BehaviourState::Desperate(_) => {todo!()}
        };

    }

    // will create and decide which leaf to delegate the get_action to
    pub fn get_action(&mut self, curr_state: MacroObjState, curr_behaviour: BehaviourState) -> Action {
        let leaf :LeafState<'a, M> = match curr_state {
            MacroObjState::Gathering(_) => {todo!()}
            MacroObjState::Sabotage(_) => {todo!()}
            MacroObjState::Hunting(_) => {todo!()}
            MacroObjState::Declaration(_) => {todo!()}
            MacroObjState::Defensive(_) => {todo!()}
        };

        match leaf {
            LeafState::SabotageCombat(mut l) => {l.get_action()}
            LeafState::SabotageSeppuku(mut l) => {l.get_action()}
            LeafState::GatheringIslands(mut l) => {l.get_action()}
            LeafState::GatheringAlliances(mut l) => {l.get_action()}
            LeafState::HuntingCombat(mut l) => {l.get_action()}
            LeafState::HuntingEvade(mut l) => {l.get_action()}
            LeafState::DeclarationClaim(mut l) => {l.get_action()}
            LeafState::DefensiveEvade(mut l) => {l.get_action()}
            LeafState::DefensiveAlliances(mut l) => {l.get_action()}
        }
    }
}