use std::marker::PhantomData;

pub(crate) struct Prudent {}
pub(crate) struct Bold {}
pub(crate) struct Opportunistic {}
pub(crate) struct Desperate {}

pub(crate) trait ShipBehaviour {}

impl ShipBehaviour for Prudent {}
impl ShipBehaviour for Bold {}
impl ShipBehaviour for Opportunistic {}
impl ShipBehaviour for Desperate {}

pub(crate) struct Behaviour<T: ShipBehaviour> {
    _marker: PhantomData<T>,
}

impl Behaviour<Prudent> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    fn change_behaviour<B: ShipBehaviour>(self) -> Behaviour<B> {
        Behaviour::<Bold>::new()
    }
}

impl Behaviour<Bold> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    fn change_behaviour<B: ShipBehaviour>(self) -> Behaviour<B> {
        Behaviour::new::<Bold>()
    }
}

impl Behaviour<Opportunistic> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    fn change_behaviour<B: ShipBehaviour>(self) -> Behaviour<B> {
        //TODO
        // Behaviour::new::<Desperate>()
        Behaviour::new::<Bold>()
    }
}

impl Behaviour<Desperate> {
    pub(crate) fn new() -> Self {
        Behaviour { _marker: PhantomData }
    }

    fn change_behaviour<B: ShipBehaviour>(self) -> Behaviour<B> {
        //TODO
        // Behaviour::new::<Opportunistic>()
        Behaviour::new::<Bold>()
    }
}

pub(crate) enum BehaviourState {
    Prudent(Behaviour<Prudent>),
    Bold(Behaviour<Bold>),
    Opportunistic(Behaviour<Opportunistic>),
    Desperate(Behaviour<Desperate>),
}
