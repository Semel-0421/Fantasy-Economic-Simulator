//! Refused player commands carry a stable code, the player's own figures and the old message.
mod common;

use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_sim::agents::asset_prices::{asking_price, Refs};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC};
use fes_sim::agents::policy::PolicyState;
use fes_sim::agents::{CargoTable, PlayerState};
use fes_sim::commands::facility::BuyFacility;
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::commands::travel::Travel;
use fes_sim::commands::{CommandResult, RejectCode, RejectReason};
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeBanks, NodeTable, StartMark};
use fes_sim::{Command, SimContext, SimEventRecord, Simulation, SimulationBuilder};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The sample world at arrival, with 10 units on offer at 10 coins in the start market's first
/// cell (the sample keeps no stock there before any week ran).
fn sample() -> Simulation {
    let mut sim =
        SimulationBuilder::from_data(&common::sample_config(&["world.prehistory_weeks,0"]), 1)
            .unwrap()
            .build()
            .unwrap();
    let node = sim.world().get::<PlayerState>().node as usize;
    let cell = sim.world().get::<MarketStore>().market_cell_start[node] as usize;
    common::set_market_offer(&mut sim, cell, 10);
    sim.context_mut().world.get_mut::<MarketStore>().price[cell] = 10;
    sim
}

/// A cell of the player's market and its good, which the player can buy one unit of now.
fn stocked_good(sim: &Simulation) -> (usize, i32) {
    let node = sim.world().get::<PlayerState>().node as usize;
    let m = sim.world().get::<MarketStore>();
    let start = m.market_cell_start[node] as usize;
    (start..start + m.market_cell_count[node] as usize)
        .map(|c| (c, m.cell_good[c]))
        .find(|&(_, g)| buy(g, 1).validate(sim.context()) == CommandResult::Ok)
        .expect("a good the player can buy at the start market")
}

fn buy(good: i32, quantity: i32) -> BuyGoods {
    BuyGoods {
        good,
        quantity,
        pay_from_deposit: false,
    }
}

/// The refusal, checked to keep the old message and to leave the world untouched.
#[track_caller]
fn refused(sim: &mut Simulation, cmd: &dyn Command, code: RejectCode, text: &str) -> RejectReason {
    let saved = sim.save();
    let r = cmd.validate(sim.context()).reject().expect("refused");
    assert_eq!((r.code, r.text.as_str()), (code, text));
    // The player's own figures only: no account, group or balance of anyone else.
    for (key, _) in &r.args {
        assert!(["room", "need", "have"].contains(&key.as_str()), "{key}");
    }
    assert_eq!(sim.preview(cmd).reject(), Some(r.clone()));
    assert_eq!(sim.save(), saved, "a refusal changes nothing");
    r
}

#[test]
fn rejects_before_arrival_with_not_arrived() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    let turn = sim.turn();
    sim.context_mut().world.get_mut::<StartMark>().turn = turn + 5;
    sim.queue(Box::new(buy(good, 1)));
    let report = sim.step().unwrap();
    let rejected: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CommandRejected {
                code, args, reason, ..
            } => Some((*code, args.clone(), reason.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        rejected,
        vec![(
            RejectCode::NotArrived,
            vec![],
            "The player has not arrived.".to_string()
        )]
    );
}

#[test]
fn zero_quantity_is_invalid_quantity() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    refused(
        &mut sim,
        &buy(good, 0),
        RejectCode::InvalidQuantity,
        "Quantity must be positive.",
    );
}

#[test]
fn buy_without_cash_is_no_funds() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    for c in sim
        .context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .iter_mut()
    {
        *c = 0;
    }
    refused(
        &mut sim,
        &buy(good, 1),
        RejectCode::NoFunds,
        "Nothing can be bought: no stock, room or cash.",
    );
}

#[test]
fn buy_with_full_cart_is_cart_full() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    let heavy = {
        let m = sim.world().get::<MarketStore>();
        (0..m.good_weight.len())
            .max_by_key(|&g| m.good_weight[g])
            .unwrap() as i32
    };
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, heavy, 1_000_000);
    refused(
        &mut sim,
        &buy(good, 1),
        RejectCode::CartFull,
        "Nothing can be bought: no stock, room or cash.",
    );
}

#[test]
fn sell_without_bidder_is_no_bidder() {
    let mut sim = sample();
    let (cell, good) = stocked_good(&sim);
    let ctx = sim.context_mut();
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 3);
    ctx.world.get_mut::<MarketStore>().price[cell] = 0; // C5: no dealer offer.
    refused(
        &mut sim,
        &SellGoods { good, quantity: 3 },
        RejectCode::NoBidder,
        "No funded buyer is bidding for this good here.",
    );
}

#[test]
fn sell_without_demand_is_no_demand() {
    let source = FileDataSource::new(free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(
        (sim.turn(), sim.world().get::<PlayerState>().node),
        (26, 18)
    );
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, 4, 2);
    let r = refused(
        &mut sim,
        &SellGoods {
            good: 4,
            quantity: 2,
        },
        RejectCode::NoDemand,
        "No funded buyer is bidding for this good here.",
    );
    assert!(r.args.contains(&("room".to_string(), 0)));
}

#[test]
fn licence_missing_is_no_licence() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    let ctx = sim.context_mut();
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 1);
    let node = ctx.world.get::<PlayerState>().node;
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    let policy = ctx.world.get_mut::<PolicyState>();
    let row = if nation < 0 {
        policy.nation_count
    } else {
        nation as usize
    };
    let base = (good / fes_core::QualityGrade::COUNT as i32) as usize;
    let i = row * policy.base_good_count + base;
    policy.licensed[i] = 1;
    refused(
        &mut sim,
        &SellGoods { good, quantity: 1 },
        RejectCode::NoLicence,
        "Selling this good here needs this nation's license.",
    );
}

#[test]
fn trade_while_travelling_is_travelling() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    let ctx = sim.context_mut();
    let node = ctx.world.get::<PlayerState>().node;
    ctx.world.get_mut::<PlayerState>().travel_destination = node;
    refused(
        &mut sim,
        &buy(good, 1),
        RejectCode::Travelling,
        "Cannot trade while travelling.",
    );
    refused(
        &mut sim,
        &Travel {
            destination: 0,
            guards: false,
            insurance: false,
        },
        RejectCode::Travelling,
        "Already travelling.",
    );
}

#[test]
fn facility_purchase_short_of_cash_is_no_funds() {
    let mut sim = sample();
    let candidates: Vec<(usize, i32)> = {
        let f = sim.world().get::<FacilityTable>();
        (0..f.count())
            .filter(|&i| f.owner[i] == OWNER_NPC && f.level[i] > 0)
            .map(|i| (i, f.node[i]))
            .collect()
    };
    let found = candidates.into_iter().find_map(|(f, node)| {
        let ctx = sim.context_mut();
        ctx.world.get_mut::<PlayerState>().node = node;
        let continent = ctx.services.get::<NodeTable>().continent[node as usize] as usize;
        let ask = {
            let refs = Refs {
                db: &ctx.services.database,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            asking_price(&ctx.world, refs, f)
        };
        ctx.world.get_mut::<PlayerState>().coins[continent] = ask;
        let cmd = BuyFacility {
            facility: f as i32,
            price: ask,
            axis: 0,
        };
        (cmd.validate(sim.context()) == CommandResult::Ok).then_some((cmd, continent, ask))
    });
    let (cmd, continent, ask) = found.expect("a facility the player can buy");
    sim.context_mut().world.get_mut::<PlayerState>().coins[continent] = ask - 1;
    refused(&mut sim, &cmd, RejectCode::NoFunds, "Not enough cash.");
}

#[derive(Debug)]
struct Refused(Arc<AtomicBool>);

impl Command for Refused {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Rejected(RejectReason::new(RejectCode::Other, &[], "no"))
    }
    fn apply(&self, _: &mut SimContext) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
fn rejected_variant_never_applies() {
    let mut sim = sample();
    let applied = Arc::new(AtomicBool::new(false));
    sim.queue(Box::new(Refused(Arc::clone(&applied))));
    let preview = sim.preview_queued(&Refused(Arc::clone(&applied)));
    assert_eq!(preview.error.as_deref(), Some("no"));
    let report = sim.step().unwrap();
    assert!(!applied.load(Ordering::Relaxed));
    assert!(report.events.iter().any(|e| matches!(
        e,
        SimEventRecord::CommandRejected { code: RejectCode::Other, reason, .. } if reason == "no"
    )));
}

#[test]
fn preview_and_dispatch_agree() {
    let mut sim = sample();
    let (_, good) = stocked_good(&sim);
    for c in sim
        .context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .iter_mut()
    {
        *c = 0;
    }
    let cmd = buy(good, 2);
    let preview = sim.preview(&cmd).reject().unwrap();
    assert_eq!(
        sim.preview_queued(&cmd).error.as_deref(),
        Some(preview.text.as_str())
    );
    sim.queue(Box::new(cmd));
    let report = sim.step().unwrap();
    let event = report
        .events
        .iter()
        .find_map(|e| match e {
            SimEventRecord::CommandRejected {
                code, args, reason, ..
            } => Some(RejectReason {
                code: *code,
                args: args.clone(),
                text: reason.clone(),
            }),
            _ => None,
        })
        .unwrap();
    assert_eq!(event, preview);
}

#[test]
fn untyped_error_reads_as_other() {
    let r = CommandResult::Error("old".into()).reject().unwrap();
    assert_eq!(
        (r.code, r.code.as_str(), r.text.as_str()),
        (RejectCode::Other, "other", "old")
    );
    assert_eq!(CommandResult::Ok.reject(), None);
}
