//! The week's opening and immediate trades (V44 Plan A Task 3): `open_week` runs `begin_turn`
//! once, `apply_now` trades in the input window, and request ids make resends safe.
mod common;

use common::{build_sample, clear_market_cell, market_seller};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptStatus, Side};
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::commands::trade::{BuyGoods, CargoMoved, ConsignmentChanged, GoodsTraded};
use fes_sim::commands::CommandApplied;
use fes_sim::economy::MarketStore;
use fes_sim::error::SimError;
use fes_sim::pipeline::{SimPhase, System, TurnPipeline};
use fes_sim::world::NodeTable;
use fes_sim::{
    ApplyOutcome, PlayerCommand, RejectCode, SimContext, SimEventRecord, Simulation, TurnOpening,
};
use std::sync::{Arc, Mutex};

/// The player at the first market, price 1, 20 units from the local seller, 1000 coins.
fn market_sim() -> (Simulation, i32, usize) {
    let mut sim = build_sample(&[]);
    let n = sim.context().services.get::<NodeTable>().count() as i32;
    let node = {
        let m = sim.world().get::<MarketStore>();
        (0..n)
            .find(|&x| m.market_cell_count[x as usize] > 0)
            .expect("a market")
    };
    let seller = market_seller(&mut sim, node as usize);
    let ctx = sim.context_mut();
    let m = ctx.world.get_mut::<MarketStore>();
    let cell = m.market_cell_start[node as usize] as usize;
    m.price[cell] = 1;
    clear_market_cell(m, cell);
    assert!(m.consign_owned(cell, seller, 20));
    let good = m.cell_good[cell];
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.iter_mut().for_each(|c| *c = 1_000);
    (sim, good, cell)
}

fn buy(good: i32, quantity: i32) -> PlayerCommand {
    PlayerCommand::BuyGoods {
        good,
        quantity,
        pay_from_deposit: false,
    }
}

fn open(sim: &mut Simulation) -> Vec<SimEventRecord> {
    sim.open_week().expect("open").expect("free mode")
}

fn code(o: &ApplyOutcome) -> RejectCode {
    o.result.as_ref().expect_err("refused").code
}

fn coins(sim: &Simulation) -> i64 {
    sim.world().get::<PlayerState>().coins.iter().sum()
}

fn reload(sim: &Simulation, bytes: &[u8]) -> Simulation {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), bytes).expect("load")
}

fn names(events: &[SimEventRecord]) -> Vec<String> {
    let mut v: Vec<_> = events.iter().map(|e| format!("{e:?}")).collect();
    v.sort();
    v
}

#[test]
fn apply_before_open_is_week_not_open() {
    let (mut sim, good, _) = market_sim();
    let before = sim.save();
    let o = sim.apply_now(buy(good, 1), None).unwrap();
    assert_eq!(code(&o), RejectCode::WeekNotOpen);
    assert_eq!(sim.save(), before);
}

#[test]
fn queue_not_empty_is_refused() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    sim.queue(Box::new(BuyGoods {
        good,
        quantity: 1,
        pay_from_deposit: false,
    }));
    let o = sim.apply_now(buy(good, 1), None).unwrap();
    assert_eq!(code(&o), RejectCode::QueueNotEmpty);
}

#[cfg(feature = "scenario")]
mod scenario_play;

#[cfg(feature = "scenario")]
#[test]
fn scenario_mode_is_refused() {
    let mut sim = scenario_play::start(scenario_play::def("s3_licences_abroad"));
    let refused = sim.open_week().unwrap().expect_err("refused");
    assert_eq!(refused.code, RejectCode::ScenarioUnsupported);
    let o = sim.apply_now(buy(0, 1), None).unwrap();
    assert_eq!(code(&o), RejectCode::ScenarioUnsupported);
}

#[test]
fn non_trade_command_is_not_immediate() {
    let (mut sim, _, _) = market_sim();
    open(&mut sim);
    let travel = PlayerCommand::Travel {
        destination: 0,
        guards: false,
        insurance: false,
    };
    assert_eq!(
        code(&sim.apply_now(travel, None).unwrap()),
        RejectCode::NotImmediate
    );
}

#[test]
fn two_buys_in_one_week_keep_the_price() {
    let (mut sim, good, cell) = market_sim();
    open(&mut sim);
    let price = sim.world().get::<MarketStore>().price[cell];
    let a = sim.apply_now(buy(good, 2), None).unwrap();
    let b = sim.apply_now(buy(good, 2), None).unwrap();
    let book = sim.world().get::<ReceiptBook>();
    for o in [a, b] {
        let id = o.result.unwrap().expect("a receipt");
        let r = book.get(id).unwrap();
        assert_eq!(r.filled, 2);
        assert!(r.fills.iter().all(|f| f.unit_price == price));
    }
}

#[test]
fn buy_then_sell_old_cargo_same_week() {
    let (mut sim, good, _) = market_sim();
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 1);
    open(&mut sim);
    let bought = sim.apply_now(buy(good, 1), None).unwrap();
    assert!(bought.result.is_ok());
    let sold = sim
        .apply_now(PlayerCommand::SellGoods { good, quantity: 1 }, None)
        .unwrap();
    // Whether a funded buyer bids is the market's rule; either outcome is a typed answer.
    match sold.result {
        Ok(Some(id)) => {
            let book = sim.world().get::<ReceiptBook>();
            assert_eq!(book.get(id).unwrap().side, Side::Sell);
        }
        Ok(None) => panic!("a sale always leaves a receipt"),
        Err(r) => assert!(matches!(r.code, RejectCode::NoBidder | RejectCode::NoDemand)),
    }
}

#[test]
fn partial_fill_reports_filled() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let o = sim.apply_now(buy(good, 30), None).unwrap();
    let id = o.result.unwrap().unwrap();
    let r = sim.world().get::<ReceiptBook>().get(id).unwrap().clone();
    assert_eq!((r.requested, r.filled), (30, 20));
}

#[test]
fn refusal_after_open_changes_nothing() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let before = sim.save();
    let o = sim.apply_now(buy(good, 0), Some(3)).unwrap();
    assert_eq!(code(&o), RejectCode::InvalidQuantity);
    assert!(o.events.is_empty());
    assert_eq!(sim.save(), before);
}

#[test]
fn open_week_is_idempotent() {
    let (mut sim, _, _) = market_sim();
    let runs = sim.opening_runs();
    open(&mut sim);
    assert!(open(&mut sim).is_empty());
    assert_eq!(sim.opening_runs(), runs + 1);
    sim.step().unwrap();
    assert_eq!(sim.opening_runs(), runs + 1);
    sim.step().unwrap();
    assert_eq!(sim.opening_runs(), runs + 2);
}

/// Opening events plus the turn's report equal the events of a plain `step`, once each.
fn opening_delivered_once(weeks: i32) {
    let (mut plain, _, _) = market_sim();
    let (mut opened, _, _) = market_sim();
    for _ in 0..weeks {
        plain.step().unwrap();
        opened.step().unwrap();
    }
    let control = plain.step().unwrap().events;
    let mut events = open(&mut opened);
    events.extend(opened.step().unwrap().events);
    assert_eq!(names(&events), names(&control));
    assert_eq!(opened.world_hash(), plain.world_hash());
}

#[test]
fn opening_events_delivered_once() {
    opening_delivered_once(0);
}

#[test]
fn quarter_first_week_opening() {
    let (sim, _, _) = market_sim();
    let weeks = (WEEKS_PER_QUARTER - sim.turn().rem_euclid(WEEKS_PER_QUARTER)) % WEEKS_PER_QUARTER;
    opening_delivered_once(weeks);
}

#[test]
fn save_after_open_then_load_does_not_reopen() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    sim.apply_now(buy(good, 2), None).unwrap();
    let mut loaded = reload(&sim, &sim.save());
    assert_eq!(loaded.world().get::<TurnOpening>().opened_turn, sim.turn());
    assert!(open(&mut loaded).is_empty());
    assert_eq!(loaded.opening_runs(), 0);
    loaded.step().unwrap();
    assert_eq!(loaded.opening_runs(), 0);
}

#[test]
fn mid_week_save_equals_uninterrupted() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    sim.apply_now(buy(good, 2), Some(1)).unwrap();
    let mut loaded = reload(&sim, &sim.save());
    sim.step().unwrap();
    loaded.step().unwrap();
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

#[test]
fn lost_reply_retry_same_week() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let first = sim.apply_now(buy(good, 2), Some(7)).unwrap();
    let paid = coins(&sim);
    let again = sim.apply_now(buy(good, 2), Some(7)).unwrap();
    assert!(again.replayed && !again.events_expired);
    assert_eq!((again.result, again.events), (first.result, first.events));
    assert_eq!(coins(&sim), paid);
}

#[test]
fn lost_reply_retry_after_week_close() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let first = sim.apply_now(buy(good, 2), Some(7)).unwrap();
    assert!(!first.events.is_empty());
    sim.step().unwrap();
    let mut loaded = reload(&sim, &sim.save());
    open(&mut loaded);
    let paid = coins(&loaded);
    let again = loaded.apply_now(buy(good, 2), Some(7)).unwrap();
    assert!(again.replayed && !again.events_expired);
    assert_eq!((again.result, &again.events), (first.result, &first.events));
    assert_eq!(coins(&loaded), paid);
    let report = loaded.step().unwrap();
    assert!(!report
        .events
        .iter()
        .any(|e| matches!(e, SimEventRecord::GoodsTraded(t) if t.good == good)));
}

#[test]
fn replay_event_expiry_boundary() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let first = sim.apply_now(buy(good, 1), Some(5)).unwrap();
    sim.step().unwrap();
    open(&mut sim);
    let next = sim.apply_now(buy(good, 1), Some(5)).unwrap();
    assert!(next.replayed && !next.events_expired);
    assert_eq!(next.events, first.events);
    sim.step().unwrap();
    open(&mut sim);
    let late = sim.apply_now(buy(good, 1), Some(5)).unwrap();
    assert!(late.replayed && late.events_expired && late.events.is_empty());
    assert_eq!(late.result, first.result);
}

#[test]
fn move_cargo_replay_without_receipt() {
    let (mut sim, good, _) = market_sim();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<PlayerState>().node;
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.owner[0] = OWNER_PLAYER;
    facilities.node[0] = node;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 2);
    open(&mut sim);
    let cmd = PlayerCommand::MoveCargo {
        facility: 0,
        good,
        quantity: 1,
        to_warehouse: true,
    };
    let first = sim.apply_now(cmd.clone(), Some(9)).unwrap();
    assert_eq!(first.result, Ok(None));
    assert!(first
        .events
        .iter()
        .any(|e| matches!(e, SimEventRecord::CargoMoved(_))));
    let again = sim.apply_now(cmd, Some(9)).unwrap();
    assert!(again.replayed);
    assert_eq!((again.result, again.events), (first.result, first.events));
    let loaded = reload(&sim, &sim.save());
    let book = loaded.world().get::<ReceiptBook>();
    assert_eq!(book.all().count(), 0);
}

#[test]
fn request_conflict_on_other_payload() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    sim.apply_now(buy(good, 1), Some(7)).unwrap();
    let o = sim.apply_now(buy(good, 2), Some(7)).unwrap();
    assert_eq!(code(&o), RejectCode::RequestConflict);
}

#[test]
fn same_save_loaded_twice_gives_same_result() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let bytes = sim.save();
    let mut a = reload(&sim, &bytes);
    let mut b = reload(&sim, &bytes);
    let x = a.apply_now(buy(good, 3), Some(1)).unwrap();
    let y = b.apply_now(buy(good, 3), Some(1)).unwrap();
    assert_eq!(x, y);
    assert_eq!(a.save(), b.save());
}

/// Records the window state and open receipts when the first system runs.
struct Probe(Arc<Mutex<Option<(bool, usize)>>>);

impl System for Probe {
    fn id(&self) -> &'static str {
        "test.probe"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Commands
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let closed = ctx.world.get::<TurnOpening>().window_closed;
        let open = ctx.world.get::<ReceiptBook>().open().count();
        *self.0.lock().unwrap() = Some((closed, open));
        Ok(())
    }
}

#[test]
fn step_closes_window_before_systems() {
    let (mut sim, good, _) = market_sim();
    open(&mut sim);
    let id = sim.apply_now(buy(good, 1), None).unwrap().result.unwrap().unwrap();
    let mut receipt = sim.world().get::<ReceiptBook>().get(id).unwrap().clone();
    receipt.status = ReceiptStatus::Open;
    let ctx = sim.context_mut();
    ctx.world.get_mut::<ReceiptBook>().replace_for_tests(receipt);
    let seen = Arc::new(Mutex::new(None));
    TurnPipeline::new(vec![Box::new(Probe(Arc::clone(&seen)))])
        .advance(ctx)
        .unwrap();
    assert_eq!(*seen.lock().unwrap(), Some((true, 0)));
    let book = sim.world().get::<ReceiptBook>();
    assert_eq!(book.get(id).unwrap().status, ReceiptStatus::Closed);
}

#[test]
fn no_handler_subscribes_trade_events() {
    let (sim, _, _) = market_sim();
    let events = &sim.context().events;
    assert!(!events.subscribed::<GoodsTraded>());
    assert!(!events.subscribed::<CargoMoved>());
    assert!(!events.subscribed::<ConsignmentChanged>());
    assert!(!events.subscribed::<CommandApplied>());
}
