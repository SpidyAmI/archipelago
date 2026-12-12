use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use crossbeam_channel::{Receiver, RecvTimeoutError, Select, Sender, TryRecvError, TrySendError};
use crate::chart::Chart;
use messages::{
    Action, AdmiraltyToCartographer, AdmiraltyToShip, CartographerToAdmiralty, Delivered,
    EndReason, Event, Letter, Outcome, Rejection, Relayed, Report, ShipToAdmiralty, TurnMode,
     TurnToken, Welcome,
 };
use shared::{Params, Round, Seed, ShipId};
const MAX_OUTBOX_LETTERS: usize = 3;
const MAX_CLUES_PER_LETTER: usize = 4;
const MAX_TEXT_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipConnStatus {
    Active,
    Disconnected,
    Sunk,
}
pub struct ShipEndpoint {
    pub texter:  Sender<AdmiraltyToShip>,
    pub reciver: Receiver<ShipToAdmiralty>,
    pub status: ShipConnStatus,
    expected_token: Option<u64>,
}
pub struct TurnToken(pub u64);

impl ShipEndpoint {
    #[must_use]
    pub fn new(tx: Sender<AdmiraltyToShip>, rx: Receiver<ShipToAdmiralty>) -> Self {
        ShipEndpoint{
            texter:tx,
            reciver:rx,
            status:ShipConnStatus::Active,
            expected_token:None,
        }
    }
}

pub struct CartographerEndpoint {
    pub texter: Sender<AdmiraltyToCartographer>,
    pub reciver: Receiver<CartographerToAdmiralty>,
}

#[derive(Debug, Default, Clone, Copy)]
struct ControlState {
    paused: bool,
    step_once: bool,
}
struct TokenGenerator {
    counter: u64,
    salt: u64,
}

impl TokenGenerator {
    const fn new(seed: Seed) -> Self {
        TokenGenerator{
            counter: 1 ,
            salt:seed,
        }
    }
    fn next_token(&mut self, round: Round, ship: ShipId) -> (u64, TurnToken) {
        let mut x = self.salt.wrapping_add(self.counter);
        self.counter= self.counter.wrapping_add(1);
        if x == 0{
            x=1;
        }
        x = x.wrapping_mul(31).wrapping_add(u64::from(round));
        x = x.wrapping_mul(131).wrapping_add(u64::from(ship.0));

        for _ in 0..5 {
            x = x.wrapping_mul(997).wrapping_add(17);
            x = x.wrapping_add(x / 1000);
        }
        (x,TurnToken(x))

    }
}
#[derive(Debug, Clone)]
pub struct GameRecord {
    pub seed: Seed,
    pub params: Params,
    pub initial_mode: TurnMode,
    pub accepted_actions: Vec<(Round, ShipId, Action)>,
    pub relayed_messages: Vec<Relayed>,
}
enum ReadyEvent{
    Timeout,
    Cartographer,
    Ship(ShipId),
    Spurious,
}
pub struct Admiralty<C: Chart> {
    chart: C,
    game_seed: Seed,
    roster: Vec<ShipId>,
    conflict_order: Vec<ShipId>,
    ships: BTreeMap<ShipId, ShipEndpoint>,
    cartographer: Option<CartographerEndpoint>,
    mode: TurnMode,
    deadline_ms: u32,
    control: ControlState,
    token_gen: TokenGenerator,
    record: GameRecord,
}

impl<C: Chart> Admiralty<C> {
    #[must_use]
    pub fn new(chart: C, game_seed: Seed, ships: BTreeMap<ShipId, ShipEndpoint>,
               cartographer: Option<CartographerEndpoint>, initial_mode: TurnMode, ) -> Self {
        let params = chart.params();
        let deadline = params.round_deadline_ms;
        let roster: Vec<ShipId> = ships.keys().copied().collect();
        let conflict_order = Self::initial_conflict_order(&roster, game_seed);

        Self{
            chart,
            game_seed,
            roster,
            conflict_order,
            ships,
            cartographer,
            mode:initial_mode,
            deadline_ms:deadline,
            control: ControlState::default(),
            token_gen:TokenGenerator::new(game_seed),
            record:GameRecord {
                seed: game_seed, params,
                initial_mode, accepted_actions: Vec::new(),
                relayed_messages: Vec::new() },
        }
    }

    // TOD(verifica): confermare se restituire `(Outcome, GameRecord)`, solo `Outcome` o solo `GameRecord`.
    pub fn run(mut self) -> (Outcome, GameRecord) {
        //apertura partita: Welcome immediato alle navi (nessun handshake) e stato iniziale al Cartographer.
        let initial_round = self.chart.round();
        self.send_welcome();
        self.send_cartographer_state(initial_round,self.mode,&[], Vec::new());

        if let Some(outcome) = self.chart.outcome(){
            self.finish_game(initial_round,&outcome);
            return(outcome, self.record)
        }
        //Ciclo principale dei round: controllo pausa/step, pulizia canali ed esecuzione turno.
        loop {
            self.drain_cartographer_commands();

           self.wait_if_paused();
            self.drain_all_ships();

            let round = self.chart.round().saturating_add(1);
            let order = self.conflict_order.clone();
            let round_mode = self.mode;

            let letter_by_ship = match round_mode {
                TurnMode::Sequential => self.run_sequential_round(round, &order),
                TurnMode::Simultaneous => self.run_simultaneous_round(round, &order),
            };

            // chiude il round sul chart, smista, la posta, invia il roundResult alle navi e state al cartographer
            let reports = self.chart.advance_round();
            self.sync_sunken_ships(round);
            let (mut inboxes, relayed_letter) = self.relay_messages(round,letter_by_ship);

            self.send_round_results(round,&reports, &mut inboxes);

            self.send_cartographer_state(round,round_mode,&reports,relayed_letter);

            //verifica fine partita e ruota ciclicamente l'ordine di risoluzione conflitti.
            if let Some(outcome) = self.chart.outcome(){
                self.finish_game(round,&outcome);
                return(outcome, self.record)
            }

            if self.conflict_order.len() > 1 {
                self.conflict_order.rotate_left(1);
            }
        }
    }

    fn send_welcome(&mut self) {
        let roster:Vec<ShipId> = self.roster.clone();
        let params = self.chart.params();
        let weather_seed = self.chart.weather_seed();
        let map = self.chart.map().clone();

        for &ship_id in &roster{
            let welcome= Welcome{
                ship:ship_id,
                roster:roster.clone(),
                params,
                map:map.clone(),
                weather_seed,
            };
            let _ = self.send_to_ship(ship_id,AdmiraltyToShip::Welcome(welcome));
        }
    }

    fn run_simultaneous_round(&mut self, round: Round, order: &[ShipId], ) -> BTreeMap<ShipId, Vec<Letter>> {
        if self.chart.outcome().is_some() {
            return BTreeMap::new()
        }

        let mut pending = BTreeSet::new();
        let mut submissions = BTreeMap::new();

        for &ship_id in order {
            let Some(ep) = self.ships.get(&ship_id) else{
                continue;
            };
            if ep.status == ShipConnStatus::Sunk || self.chart.is_sunken(ship_id) {
                continue;
            }

            if ep.status == ShipConnStatus::Disconnected{
                submissions.insert(ship_id,(Action::Hold, Vec::new()));
                continue;
            }

            if self.send_round_open(round,ship_id){
                pending.insert(ship_id);
            }else{
                submissions.insert(ship_id,(Action::Hold, Vec::new()));
            }
        }

        let round_start = Instant::now();

        while !pending.is_empty(){
            let deadline = round_start.checked_add(Duration::from_millis(u64::from(self.deadline_ms)));
            if deadline.is_some_and(|end| Instant::now() >= end){
                break;
            }

            match self.select_next_ready(&pending,deadline){
                ReadyEvent::Timeout => {break;}
                ReadyEvent::Spurious => {}
                ReadyEvent::Cartographer => {
                    let recv_res = self.cartographer.as_ref().map(|carto| carto.reciver.try_recv());
                    match recv_res {
                        Some(Ok(cmd)) => {
                            self.handle_cartographer_cmd(cmd, Some(&mut pending), Some(&mut submissions),);
                        }
                        Some(Err(TryRecvError::Disconnected)) => {
                            self.cartographer = None;
                            self.control.paused = false;
                            self.control.step_once = false;
                        }
                        Some(Err(TryRecvError::Empty)) =>{}
                        None => {}
                    }
                }
                ReadyEvent::Ship(ship_id) =>{
                    let recv_res = self.ships.get(&ship_id).map(|ep| ep.reciver.try_recv());
                    match recv_res {
                        Some(Ok(msg)) => {
                            if let Some(sub) = self.process_ship_message(round,ship_id, msg){
                                submissions.insert(ship_id,sub);
                                pending.remove(&ship_id);
                            }else if self.ships.get(&ship_id).is_none_or(|ep| ep.status != ShipConnStatus::Active){
                                self.clear_token(ship_id);
                                pending.remove(&ship_id);
                                submissions.insert(ship_id,(Action::Hold,Vec::new()));

                            }
                        }
                        Some(Err(TryRecvError::Disconnected)) => {
                            self.mark_disconnected(ship_id);
                            pending.remove(&ship_id);
                            submissions.insert(ship_id, (Action::Hold, Vec::new()));
                        }
                        Some(Err(TryRecvError::Empty)) =>{}
                        None => {}
                    }
                }
            }
        }
        for ship_id in pending{
            self.clear_token(ship_id);
            submissions.insert(ship_id, (Action::Hold, Vec::new()));
        }
        // risoluzione deterministica nel conflict order, saltando navi affondate nel frattempo.
        let mut accept_mail = BTreeMap::new();

        for &ship_id in order{
            if self.chart.outcome().is_some(){
                break;
            }

            let Some(ep) = self.ships.get(&ship_id) else {
                continue;
            };

            if ep.status == ShipConnStatus::Sunk || self.chart.is_sunken(ship_id){
                continue;
            }

            let (action,outbox) = submissions.remove(&ship_id).unwrap_or((Action::Hold,Vec::new()));

            if self.validate_and_apply(round,ship_id,action) && !outbox.is_empty(){
                accept_mail.insert(ship_id,outbox);
            }
        }

        accept_mail

    }

    //funzione ausiliaria di run_simultaneous_round
    fn select_next_ready(&self,pending:&BTreeSet<ShipId>, deadline:Option<Instant>) -> ReadyEvent {
        //registro i canali delle navi in attesa
        let mut sel = Select::new();
        let mut ship_indices = Vec::with_capacity(pending.len());

        for &ship_id in pending {
            if let Some(ep) = self.ships.get(&ship_id) {
                ship_indices.push((sel.recv(&ep.reciver), ship_id));
            }
        }

        if ship_indices.is_empty() {
            return ReadyEvent::Timeout;
        }
        //registro il cartographer se è collegato
        let carto_idx = self.cartographer.as_ref().map(|carto| sel.recv(&carto.reciver));

        //aspetta il primo canale pronto (o la scadenza)
        let ready_idx = if let Some(end) = deadline {
            let Ok(idx) = sel.ready_deadline(end) else {
                return ReadyEvent::Timeout;
            };
            idx
        } else {
            sel.ready()
        };

        //traduce l'indice numerico di Select nel nostro enum
        if carto_idx == Some(ready_idx) {
            return ReadyEvent::Cartographer
        }
        ship_indices.iter()
            .find_map(|&(idx, ship_id)| (idx == ready_idx).then_some(ReadyEvent::Ship(ship_id)))
            .unwrap_or(ReadyEvent::Spurious)
    }

    fn run_sequential_round(&mut self, round: Round, order: &[ShipId], ) -> BTreeMap<ShipId, Vec<Letter>> {
        let mut accepted_mail: BTreeMap<ShipId, Vec<Letter>> = BTreeMap::new();

        for &ship_id in order {
            if self.chart.outcome().is_some() {
                break;
            }

            let Some(ep) = self.ships.get(&ship_id) else {
                continue;
            };

            if ep.status == ShipConnStatus::Sunk || self.chart.is_sunken(ship_id) {
                continue;
            }

            if ep.status == ShipConnStatus::Disconnected {
                let _ = self.validate_and_apply(round, ship_id, Action::Hold);
                continue;
            }

            if !self.send_round_open(round, ship_id) {
                let _ = self.validate_and_apply(round, ship_id, Action::Hold);
                continue;
            }

            let (action, outbox) = self.wait_single_submission(round, ship_id);
            if self.validate_and_apply(round, ship_id, action) && !outbox.is_empty() {
                accepted_mail.insert(ship_id, outbox);
            }
        }

        accepted_mail
    }

    fn wait_single_submission(&mut self, round: Round, ship_id: ShipId) -> (Action, Vec<Letter>) {
        let deadline = Instant::now() + Duration::from_millis(u64::from(self.deadline_ms));

        let submission = loop {
            let Some(ep) = self.ships.get(&ship_id) else {
                break (Action::Hold, Vec::new())
            };

            if ep.status != ShipConnStatus::Active {
                break (Action::Hold, Vec::new());
            }

            match ep.reciver.recv_deadline(deadline) {
                Ok(msg) => {
                    if let Some(valid) = self.process_ship_message(round,ship_id,msg){
                        break valid;
                    }
                }
                Err(RecvTimeoutError::Timeout) =>{ break (Action::Hold,Vec::new())}
                Err(RecvTimeoutError::Disconnected) =>{
                    self.mark_disconnected(ship_id);
                    break(Action::Hold,Vec::new())
                }
            }

        };
        if let Some(ep) = self.ships.get_mut(&ship_id) {
            ep.expected_token = None;
        }

        submission

    }

    fn send_round_open(&mut self, round: Round, ship_id: ShipId) -> bool {
        if self.chart.outcome().is_some() {
            return false;
        }

        let Some(ep) = self.ships.get(&ship_id) else{
            return false
        };
        if ep.status != ShipConnStatus::Active || self.chart.is_sunken(ship_id){
            return false
        }
        let max_drain = ep.reciver.capacity().unwrap_or_else(|| ep.reciver.len());
        let mut disconected = false;

        for _ in 0..=max_drain {
            match ep.reciver.try_recv() {
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconected = true;
                    break;
                }
            }
        }
        if disconected{
            self.mark_disconnected(ship_id);
            return false;
        }
        let Some(view) = self.chart.view_for(ship_id) else{
            return false;
        };

        let (token_value, token) = self.token_gen.next_token(round, ship_id);

        let sent = self.send_to_ship(ship_id,AdmiraltyToShip::RoundOpen {
            round,
            deadline_ms: self.deadline_ms,
            view,
            token, },
        );

        if let Some(ep) = self.ships.get_mut(&ship_id) {
            ep.expected_token = sent.then_some(token_value);
        }
        sent
    }

    fn process_ship_message(&mut self, current_round: Round, ship_id: ShipId, msg: ShipToAdmiralty, ) -> Option<(Action, Vec<Letter>)> {
        let ShipToAdmiralty::Submit { round, token, action, outbox } = msg;

        let (status, expected_token) = {
            let ep = self.ships.get(&ship_id)?;
            (ep.status, ep.expected_token)
        };

        if status != ShipConnStatus::Active || self.chart.is_sunken(ship_id) {
            return None;
        }
        if round != current_round {
            let _ = self.send_to_ship(ship_id, AdmiraltyToShip::Rejected {
                round: current_round,
                reason: Rejection::WrongRound { open: current_round },
            });
            return None;
        }
        if expected_token != Some(token.0) {
            let _ = self.send_to_ship(ship_id, AdmiraltyToShip::Rejected {
                round: current_round,
                reason: Rejection::StaleToken,
            }, );
            return None;
        }
        self.clear_token(ship_id);

        if !Self::is_outbox_valid(&outbox) {
            let _ = self.send_to_ship(ship_id, AdmiraltyToShip::Rejected {
                round: current_round,
                reason: Rejection::TooMuchMail,
            }, );
            return Some((Action::Hold,Vec::new()));
        }
        Some((action,outbox))
    }

    fn is_outbox_valid(outbox: &[Letter]) -> bool {
        if outbox.len()> MAX_OUTBOX_LETTERS{
            return  false
        }
        for letter in outbox{
            if letter.clues.len() > MAX_CLUES_PER_LETTER {
                return false
            }
            if letter.text.chars().nth(MAX_TEXT_CHARS).is_some(){
                return false
            }
        }
        true
    }


    fn validate_and_apply(&mut self, round: Round, ship_id: ShipId, action: Action) -> bool {
        if self.chart.outcome().is_some() || self.chart.is_sunken(ship_id) {
            return false;
        }
        if self.ship_status(ship_id).is_none_or(|s| s == ShipConnStatus::Sunk) {
            return false;
        }

        let validated = match self.chart.validate(ship_id, &action) {
            Ok(val) => val,
            Err(reason) => {
                let _ = self.send_to_ship(ship_id, AdmiraltyToShip::Rejected { round, reason });
                return false;
            }
        };
        let _ = self.chart.apply(validated);
        self.record.accepted_actions.push((round, ship_id, action));

        self.sync_sunken_ships(round);

        true
    }

    fn sync_sunken_ships(&mut self, round: Round) {
            let mut to_notify = Vec::new();
        for (&ship_id,ep) in &mut self.ships{
            if ep.status == ShipConnStatus::Sunk || !self.chart.is_sunken(ship_id){
                continue
            }
            if ep.status == ShipConnStatus::Active{
                to_notify.push(ship_id);
            }
            ep.status = ShipConnStatus::Sunk;
            ep.expected_token = None;
        }
        for ship_id in to_notify{
            let _ =self.send_to_ship(ship_id, AdmiraltyToShip::GameOver {
                round,
                reason: EndReason::Sunk,
                outcome: None,
            },
            );
        }
    }

    fn relay_messages(&mut self, round: Round,
        mut outboxes: BTreeMap<ShipId, Vec<Letter>>,) -> (BTreeMap<ShipId, Vec<Delivered>>, Vec<Relayed>) {
        let mut inboxes:BTreeMap<ShipId, Vec<Delivered>> = BTreeMap::new();
        let mut relayed:Vec<Relayed> = Vec::new();

        for &from in &self.conflict_order{
            let Some(letters) = outboxes.remove(&from) else{
                continue;
            };
            for letter in letters{
                let Letter{to,clues,text} = letter;

                let Some(dest_ep) = self.ships.get(&to) else{
                    continue;
                };
                if dest_ep.status == ShipConnStatus::Sunk || self.chart.is_sunken(to){
                    continue;
                }
                let relay_msg = Relayed{round,from,to,clues:clues.clone(),text:text.clone()};
                let delivered_msg = Delivered{round,from,clues,text};

                inboxes.entry(to).or_default().push(delivered_msg);
                self.record.relayed_messages.push(relay_msg.clone());
                relayed.push(relay_msg);
            }
        }
        (inboxes,relayed)
    }

    fn send_round_results(&mut self, round: Round, reports: &[Report], inboxes: &mut BTreeMap<ShipId, Vec<Delivered>>,) {
        let mut event_by_ship: BTreeMap<ShipId, Vec<Event>> = BTreeMap::new();
        for report in reports{
            for &ship_id in &report.to{
                if self.ship_status(ship_id) == Some(ShipConnStatus::Active){
                    event_by_ship.entry(ship_id).or_default().push(report.event.clone());
                }
            }
        }
        for (&ship_id,ep) in &mut self.ships{
            if ep.status != ShipConnStatus::Active || self.chart.is_sunken(ship_id){
                continue;
            }

            let events = event_by_ship.remove(&ship_id).unwrap_or_default();
            let inbox = inboxes.remove(&ship_id).unwrap_or_default();

            match ep.texter.try_send(AdmiraltyToShip::RoundResult{round,events,inbox}){
                Ok(()) =>{}
                Err(TrySendError::Full(_)) =>{}
                Err(TrySendError::Disconnected(_)) =>{
                    ep.status = ShipConnStatus::Disconnected;
                    ep.expected_token = None;
                }
            }
        }
        inboxes.clear();
    }

    fn drain_cartographer_commands(&mut self) {
        loop{
            let recv_res = self.cartographer.as_ref().map(|carto| carto.reciver.try_recv());

            match recv_res{
                Some(Ok(cmd)) => {
                    self.handle_cartographer_cmd(cmd, None, None);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.cartographer = None;
                    self.control.paused = false;
                    self.control.step_once = false;
                    break;
                }
                Some(Err(TryRecvError::Empty)) =>{break;}
                None => {break}
            }
        }
    }

    fn wait_if_paused(&mut self) {
        while self.control.paused && !self.control.step_once{
            let recv_res= self.cartographer.as_ref().map(|carto| carto.reciver.recv());
            match recv_res{
                Some(Ok(cmd)) => {
                    self.handle_cartographer_cmd(cmd, None, None);
                }
                Some(Err(_)) =>{
                    self.cartographer = None;
                    self.control.paused = false;
                    self.control.step_once = false;
                }
                None => {
                    self.cartographer = None;
                    self.control.paused = false;
                    self.control.step_once = false;
                }
            }
        }
        self.control.step_once = false;
    }

    fn handle_cartographer_cmd(&mut self, cmd: CartographerToAdmiralty, pending: Option<&mut BTreeSet<ShipId>>,
        submissions: Option<&mut BTreeMap<ShipId, (Action, Vec<Letter>)>>, ) {
        match cmd {
            CartographerToAdmiralty::Pause => {
                self.control.paused = true;
                self.control.step_once = false;
            }
            CartographerToAdmiralty::Resume => {
                self.control.paused = false;
                self.control.step_once = false;
            }
            CartographerToAdmiralty::Step => {
                self.control.paused = true;
                self.control.step_once = true;
            }
            CartographerToAdmiralty::SetMode { mode } => {
                self.mode = mode;
            }
            CartographerToAdmiralty::SetDeadline { deadline_ms } => {
                self.deadline_ms = deadline_ms;
            }
            CartographerToAdmiralty::ExpireTurn { ship } => {
                if let (Some(pending), Some(submissions)) = (pending, submissions) {
                    if pending.remove(&ship) {
                        self.clear_token(ship);
                        submissions.insert(ship, (Action::Hold, Vec::new()));
                    }
                }
            }
            CartographerToAdmiralty::Dump => {
                let current_round = self.chart.round();
                self.send_cartographer_state(current_round,self.mode, &[], Vec::new());
            }
        }
    }

    fn send_cartographer_state(&mut self, round: Round,mode: TurnMode, reports: &[Report], letters: Vec<Relayed>) {
        if self.cartographer.is_none() {
            return;
        }
        let events = reports.iter().map(|r| r.event.clone()).collect();
        let msg = AdmiraltyToCartographer::State {
            round,
            state: self.chart.spectator_view(),
            events,
            mode,
            letters,
        };
        let disconnected = self.cartographer.as_ref().is_some_and(|carto| {
            matches!(carto.texter.try_send(msg), Err(TrySendError::Disconnected(_)))
        });
        if disconnected {
            self.cartographer = None;
            self.control.paused = false;
            self.control.step_once = false;
        }

    }

    fn finish_game(&mut self, round: Round, outcome: &Outcome) {
        let reason = match outcome{
            Outcome::Declared { .. } => { EndReason::Victory }
            Outcome::AllSunk { .. } => {EndReason::Victory}
            Outcome::RoundCap { .. } => {EndReason::MaxRounds}
        };

        for (&ship_id ,ep) in &mut self.ships{
            ep.expected_token = None;

            if ep.status != ShipConnStatus::Active || self.chart.is_sunken(ship_id){
                continue;
            }

            match ep.texter.try_send(AdmiraltyToShip::GameOver { round, reason, outcome: Some(outcome.clone()), }) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => {ep.status = ShipConnStatus::Disconnected;}
            }
        }

        let carto_disconnected = if let Some(carto) = &self.cartographer{
            matches!(carto.texter.try_send(AdmiraltyToCartographer::GameOver {round,reason,outcome: outcome.clone(),}),
            Err(TrySendError::Disconnected(_)))
        } else {
            false
        };

        if carto_disconnected{
            self.cartographer = None;
            self.control.paused = false;
            self.control.step_once = false;
        }

    }

    fn send_to_ship(&mut self, ship_id: ShipId, msg: AdmiraltyToShip) -> bool {
        let Some(ep) = self.ships.get(&ship_id) else{
            return false
        };
        if ep.status == ShipConnStatus::Disconnected{
            return false
        }

        return match ep.texter.try_send(msg) {
            Ok(()) => { true }
            Err(TrySendError::Full(_)) => { true }
            Err(TrySendError::Disconnected(_)) => {
                self.mark_disconnected(ship_id);
                false
            }
        }
    }

    fn drain_all_ships(&mut self) {
        for ep in self.ships.values_mut() {
            let max_drain = ep.reciver.capacity().unwrap_or_else(|| ep.reciver.len());
            for _ in 0..=max_drain{
                match ep.reciver.try_recv() {
                    Ok(_) =>{}
                    Err(TryRecvError::Empty) =>{break}
                    Err(TryRecvError::Disconnected) => {
                        if ep.status == ShipConnStatus::Active {
                        ep.status = ShipConnStatus::Disconnected;
                    }
                        ep.expected_token = None;
                        break;}
                }
            }
        }
        // da chiamare prima di inviare i RoundOpen del nuovo round
        // altrimenti c'è il rischio di drenare le risposte legittime di navi veloci che hanno già rispost
    }

    fn initial_conflict_order(roster: &[ShipId], seed: Seed) -> Vec<ShipId> {
        let mut order:Vec<ShipId> = roster.to_vec();
        let mut state = seed;
        for i in (1..order.len()).rev(){
            state = state.wrapping_mul(997).wrapping_add(31);
            let mixed = state.wrapping_add(state / 1000);
            let span = u64::try_from(i + 1).unwrap_or(1);
            let j = usize::try_from(mixed % span).unwrap_or(0);
            order.swap(i, j);
        }
        order
    }

    fn ship_status(&self, ship_id: ShipId) -> Option<ShipConnStatus> {
        Some(self.ships.get(&ship_id)?.status)
    }

    fn mark_disconnected(&mut self, ship_id: ShipId) {
        if let Some(ep) = self.ships.get_mut(&ship_id){
            if ep.status == ShipConnStatus::Active{
                ep.status = ShipConnStatus::Disconnected;
            }
            ep.expected_token = None;
        }

    }

    fn clear_token(&mut self, ship_id: ShipId) {
        if let Some(ep) = self.ships.get_mut(&ship_id){
            ep.expected_token = None;
        }
    }
}

