pub(crate) mod behaviour_controller;
pub(crate) mod situation;

use crate::ship::strategy::behaviour::situation::CurrentSituation;
use crate::ship::strategy::macro_obj::macro_obj::MacroObjState;
use std::marker::PhantomData;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub(crate) struct Prudent {}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub(crate) struct Bold {}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub(crate) struct Opportunistic {}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub(crate) struct Desperate {}

/// Marker trait used for the states of the behaviour
pub(crate) trait ShipBehaviour {}

impl ShipBehaviour for Prudent {}
impl ShipBehaviour for Bold {}
impl ShipBehaviour for Opportunistic {}
impl ShipBehaviour for Desperate {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Behaviour<T: ShipBehaviour> {
    _marker: PhantomData<T>,
}

impl Behaviour<Prudent> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    pub(crate) fn into_bold(self) -> Behaviour<Bold> {
        Behaviour::<Bold>::new()
    }

    pub(crate) fn decide_macro(&self, situation: CurrentSituation) -> MacroObjState {
        todo!()
    }
}

impl Behaviour<Bold> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    pub(crate) fn into_prudent(self) -> Behaviour<Prudent> {
        Behaviour::<Prudent>::new()
    }

    pub(crate) fn into_opportunistic(self) -> Behaviour<Opportunistic> {
        Behaviour::<Opportunistic>::new()
    }

    pub(crate) fn into_desperate(self) -> Behaviour<Desperate> {
        Behaviour::<Desperate>::new()
    }

    pub(crate) fn decide_macro(&self, situation: CurrentSituation) -> MacroObjState {
        todo!()
    }
}

impl Behaviour<Opportunistic> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    pub(crate) fn into_bold(self) -> Behaviour<Bold> {
        Behaviour::<Bold>::new()
    }

    pub(crate) fn into_prudent(self) -> Behaviour<Prudent> {
        Behaviour::<Prudent>::new()
    }

    pub(crate) fn into_desperate(self) -> Behaviour<Desperate> {
        Behaviour::<Desperate>::new()
    }
}

impl Behaviour<Desperate> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    pub(crate) fn into_bold(self) -> Behaviour<Bold> {
        Behaviour::<Bold>::new()
    }

    pub(crate) fn into_opportunistic(self) -> Behaviour<Opportunistic> {
        Behaviour::<Opportunistic>::new()
    }

    pub(crate) fn into_prudent(self) -> Behaviour<Prudent> {
        Behaviour::<Prudent>::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub(crate) enum BehaviourState {
    Prudent(Behaviour<Prudent>),
    Bold(Behaviour<Bold>),
    Opportunistic(Behaviour<Opportunistic>),
    Desperate(Behaviour<Desperate>),
}

impl Default for BehaviourState {
    fn default() -> Self {
        Self::Bold(Behaviour::<Bold>::new())
    }
}
