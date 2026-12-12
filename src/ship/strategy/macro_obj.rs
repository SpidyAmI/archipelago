//! This file only contains macro objectives

use std::marker::PhantomData;

pub struct Gathering {}
pub struct Sabotage {}

pub struct Hunting {}

pub struct Declaration {}
pub struct Defensive {}

impl ShipMacroObj for Gathering {}
impl ShipMacroObj for Sabotage {}
impl ShipMacroObj for Hunting {}
impl ShipMacroObj for Declaration {}
impl ShipMacroObj for Defensive {}

pub trait ShipMacroObj {}

pub struct MacroObj<T: ShipMacroObj> {
    _marker: PhantomData<T>,
}

impl MacroObj<Gathering> {
    pub(crate) fn new() -> Self {
        MacroObj { _marker: PhantomData }
    }
}

impl MacroObj<Sabotage> {
    pub(crate) fn new() -> Self {
        MacroObj { _marker: PhantomData }
    }
}

impl MacroObj<Hunting> {
    pub(crate) fn new() -> Self {
        MacroObj { _marker: PhantomData }
    }
}

impl MacroObj<Declaration> {
    pub(crate) fn new() -> Self {
        MacroObj { _marker: PhantomData }
    }
}

impl MacroObj<Defensive> {
    pub(crate) fn new() -> Self {
        MacroObj { _marker: PhantomData }
    }
}

pub(crate) enum MacroObjState {
    Gathering(MacroObj<Gathering>),
    Sabotage(MacroObj<Sabotage>),
    Hunting(MacroObj<Hunting>),
    Declaration(MacroObj<Declaration>),
    Defensive(MacroObj<Defensive>),
}
