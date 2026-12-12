//! This file only contains diplomacy related code

use std::marker::PhantomData;

pub(crate) struct Friendly {}
pub(crate) struct Desert {}
pub(crate) struct Predatory {}
pub(crate) struct Untrustworthy {}
pub(crate) struct Hiding {}

trait ShipDiplomacy {}

impl ShipDiplomacy for Friendly {}
impl ShipDiplomacy for Desert {}
impl ShipDiplomacy for Predatory {}
impl ShipDiplomacy for Untrustworthy {}
impl ShipDiplomacy for Hiding {}

pub(crate) struct Diplomacy<T: ShipDiplomacy> {
    _marker: PhantomData<T>,
}

impl Diplomacy<Friendly> {
    pub(crate) fn new() -> Self {
        Diplomacy { _marker: PhantomData }
    }
}

impl Diplomacy<Desert> {
    pub(crate) fn new() -> Self {
        Diplomacy { _marker: PhantomData }
    }
}

impl Diplomacy<Predatory> {
    pub(crate) fn new() -> Self {
        Diplomacy { _marker: PhantomData }
    }
}

impl Diplomacy<Untrustworthy> {
    pub(crate) fn new() -> Self {
        Diplomacy { _marker: PhantomData }
    }
}

impl Diplomacy<Hiding> {
    pub(crate) fn new() -> Self {
        Diplomacy { _marker: PhantomData }
    }
}

pub(crate) enum DiplomacyState {
    Friendly(Diplomacy<Friendly>),
    Desert(Diplomacy<Desert>),
    Predatory(Diplomacy<Predatory>),
    Untrustworthy(Diplomacy<Untrustworthy>),
    Hiding(Diplomacy<Hiding>),
}
