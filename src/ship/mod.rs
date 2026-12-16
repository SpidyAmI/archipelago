//! This file will only contain public API for the ship (configuration and shiptrait)

mod belief;
mod navigation;
mod strategy;
mod tactics;

use crate::ship::strategy::behaviour::*;
use crate::ship::strategy::big_controller::BigController;
use crate::ship::strategy::diplomacy::*;
use crate::ship::strategy::macro_obj::macro_obj::{Gathering, MacroObj, MacroObjState};
use geometry::Map;
use messages::harness_prelude::{AdmiraltyToShip, ShipChannelManager, ShipMessageManager};
use messages::harness_prelude::AdmiraltyToShip::Welcome;
use messages::harness_prelude::CommsOutcome::Success;
use shared::ShipId;
use shiptrait::ship_trait::ShipTrait;
use crate::ship::navigation::Navigator;

// The ship name is "IllSinkYourMom". Until we get a better name we'll keep this one.
struct IllSinkYourMom<'a, M: Map> {
    big_controller: BigController<'a, M>,
    map: M,
    behaviour: BehaviourState,
    behaviour_locked: bool, // If we want to lock the behaviour to a single one we can do it through this
    macro_obj: MacroObjState,
    diplomacy: DiplomacyState,
    max_hull: u32,
    bombard_range: u32,
    bombard_damage: u32,
    vision_range: u32,
    roster: Vec<ShipId>,
    my_ship_id: ShipId, // TODO: revise if the following are useful
}

/// `Config` is used to change the gameplay behaviour of `IllSinkYourMom` ship before the game starts.
/// Note: This could also become useful for testing different situations
struct Config {
    starting_behaviour: BehaviourState,
    behaviour_locked: bool,
}

impl Config {
    /// Creates the default configuration for `IllSinkYourMom` ship
    pub fn new_default() -> Self {
        Self {
            starting_behaviour: BehaviourState::Prudent(Behaviour::<Prudent>::new()),
            behaviour_locked: false,
        }
    }

    /// Creates a configuration for `IllSinkYourMom` ship where its general behaviour will not change for the entirety of the game
    pub fn new_fixed_behaviour(behaviour: BehaviourState) -> Self {
        Self {
            starting_behaviour: behaviour,
            behaviour_locked: true,
        }
    }
}

impl<'a, T: Map + Send + PartialEq + Clone> IllSinkYourMom<'a, T> {
    fn new(config: Config, welcome: AdmiraltyToShip<T>, big_controller: BigController<'a, T>) -> Self {
        let (my_ship_id, roster, params, map, _) = match welcome {
            AdmiraltyToShip::Welcome {
                ship,
                roster,
                params,
                map,
                weather_seed,
            } => (ship, roster, params, map, weather_seed),
            _ => {
                todo!();
                panic!()
            }
        };

        IllSinkYourMom {
            big_controller,
            map,
            behaviour: config.starting_behaviour,
            behaviour_locked: config.behaviour_locked,
            macro_obj: MacroObjState::Gathering(MacroObj::<Gathering>::new()),
            diplomacy: DiplomacyState::Friendly(Diplomacy::<Friendly>::new()),
            max_hull: params.hull_strength,
            bombard_range: params.bombard_range,
            bombard_damage: params.bombard_damage,
            vision_range: params.vision_range,
            roster,
            my_ship_id,
        }
    }

    pub fn config(&mut self) {
        // Example of configurations could include fixing it to a single personality instead of it being "smart"
    }
}

pub struct ProxyIllSinkYourMom<'a, T: Map + Send + PartialEq + Clone> {
    channels: ShipChannelManager<T>,
    ship: Option<IllSinkYourMom<'a, T>>,
}

impl<'a, T: Map + Send + PartialEq + Clone> ShipTrait<T> for ProxyIllSinkYourMom<'a, T> {
    fn new(channels: ShipChannelManager<T>) -> Self {
        ProxyIllSinkYourMom { channels, ship: None }
    }

    fn run(&mut self) {
        // When we receive the first message (that should be Welcome, we create the real ship and assign it to `ship`
        let Success(Some(message)) = self.channels.receive_from_admiralty() else {return;};

        // Horrible temporary variables to structure the decision making normal iteration of the loop
        // let (shipId, roaster, parameters, world_map, weatherSeed);
        // let (roundActual, deadlineRoundMS, sw, tokenRound);

        // Horrible temporary match to gather only useful variables, a similar match will be needed every round for each message type
        match message {
            AdmiraltyToShip::Welcome { ship, roster, params, map, weather_seed } => {
                // shipId = ship;
                // roaster = roster;
                // parameters = params;
                // world_map = map;
                // weatherSeed = weather_seed;
            }
            AdmiraltyToShip::RoundOpen { round, deadline_ms, view, token } => {
                // roundActual = round;
                // deadlineRoundMS = deadline_ms;
                // sw = view;
                // tokenRound = token;
            }
            AdmiraltyToShip::RoundResult { .. } => {}
            AdmiraltyToShip::GameOver { .. } => {}
        }

        // Try to initialize the ship and make a first iteration of controllers' loop gathering the turn'action
        let mut real_ship: IllSinkYourMom<T>;
        //    IllSinkYourMom::new(Config::new_default(), Welcome {
        //     ship: /*shipId*/,
        //     roster: /*roaster*/,
        //     params: /*parameters.clone()*/,
        //     map: /*world_map.clone()*/,
        //     weather_seed: /*weatherSeed*/,
        // }, BigController::new(/*sw, parameters, world_map.clone(), Navigator { map:world_map }*/));
        //
//      real_ship.big_controller.compute_round_decision();

            todo!()

    }
}

/*
    Other methods that should be implemented in one way or the other:

    // Called when the ship receives its initial Welcome message.
    // Used to initialize internal state based on the game configuration.
    fn on_welcome(&mut self, data: Welcome);

    // Called when a new round begins.
    // Processes the RoundOpen message and returns the message to submit
    // to the Admiralty.
    fn on_round_open(&mut self, data: RoundOpen) -> ShipToAdmiralty;

    // Determines which action the ship wants to perform during the current round.
    // Uses the information provided by RoundOpen to make a decision.
    fn make_decision(&mut self, data: &RoundOpen) -> Action;

    // Called when the Admiralty sends the results of a round.
    // Used to update the ship's internal state based on the outcome.
    fn on_round_result(&mut self, data: RoundResult);

    // Called when a message or action submitted by the ship is rejected.
    // Allows the ship to handle the rejection and potentially recover.
    fn on_rejected(&mut self, data: Rejected);

    // Called when the game ends.
    // Used to perform final operations and release resources if necessary.
    fn on_game_over(&mut self, data: GameOver);

    // Sends a message to the Admiralty through the communication channel.
    // Returns an error if the receiving end of the channel is disconnected.
    fn send(&self, msg: ShipToAdmiralty) -> Result<(), SendError<ShipToAdmiralty>>;

    // Waits for and receives the next message from the Admiralty.
    // Returns an error if the sending end of the channel is disconnected.
    fn recv(&self) -> Result<AdmiraltyToShip, RecvError>;

    // Checks whether a message is valid before sending it to the Admiralty.
    // Each ship implementation defines its own validation rules.
    fn check_data_to_send(&self, msg: &ShipToAdmiralty) -> bool;

    // Checks whether a message received from the Admiralty is valid.
    // Can be used to verify that the message contains consistent and usable data.
    fn check_data_received(&self, msg: &AdmiraltyToShip) -> bool;

    // Main execution loop of the ship.
    // Handles incoming messages, processes game events,
    // makes decisions and communicates with the Admiralty.
    fn run(&mut self);
}

 */
