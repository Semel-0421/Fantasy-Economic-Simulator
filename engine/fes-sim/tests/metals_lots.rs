//! Plan 4m Task 3A, the market half: lots owned by a noble or a nation ("sovereign lots"). Only
//! the routes that ask for them see them, they sell in the first rank, their owner is paid where
//! they are consumed, and each sale leaves one row in a queue that the end of the Markets and
//! Cleanup phases empties. The counters of `Coinage` and the mint's purchase wait for the join.
use crate::common;

use common::sovereign_lots::{capital, other_capital, Capital};
use fes_sim::agents::receipts::ReceiptBook;
use fes_sim::agents::HouseholdSpendingSystem;
use fes_sim::economy::coinage::SOLITH;
use fes_sim::economy::markets::{is_sovereign, SovereignFill};
use fes_sim::economy::sovereign_sales::{
    held_by_open_receipts, settle_sovereign_sales, testing_log,
};
use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore, PricingSystem};
use fes_sim::replay::{replay_turn, StepFile};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{Command, CommandResult, PlayerCommand, SimContext, Simulation, System};

const NO_CHARGES: [&str; 2] = [
    "households.luxury_tax_permille,0",
    "market.commission_permille,0",
];

fn reload(c: &mut Capital) {
    let services = &c.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let live = c.sim.world().get::<MarketStore>().clone();
    let mut sim = Simulation::load(db, map, &c.sim.save()).expect("load");
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_demand.clone_from(&live.good_base_demand);
    markets.good_base_price.clone_from(&live.good_base_price);
    c.sim = sim;
}

fn paid_to(c: &Capital, payee: Account, from: usize) -> Vec<(Account, i64)> {
    c.sim.world().journal.records()[from..]
        .iter()
        .filter(|r| r.payee == payee && r.kind == TransferKind::Purchase)
        .map(|r| (r.payer, r.amount))
        .collect()
}

/// The households' pricing pass and their payment, as the Markets phase runs them.
fn households_buy(c: &mut Capital) {
    let ctx = c.sim.context_mut();
    PricingSystem::default().execute(ctx).expect("pricing");
    HouseholdSpendingSystem.execute(ctx).expect("spending");
}

#[test]
fn noble_and_nation_can_own_a_lot() {
    let mut c = capital(&[]);
    let (mid, noble, crown) = (c.mid, c.noble(), c.crown());
    assert!(is_sovereign(noble) && is_sovereign(crown));
    assert!(!is_sovereign(c.household()) && !is_sovereign(Account::Player(0)));
    assert!(c.consign(mid, noble, 3));
    assert!(c.consign(mid, crown, 5));
    let m = c.markets();
    assert_eq!((m.owned_by(mid, noble), m.owned_by(mid, crown)), (3, 5));
    assert_eq!(m.shelf_units(mid), 8);
    assert!(!c.consign(mid, Account::Noble(-1), 1));
    assert!(!c.consign(mid, Account::BankReserve(-1), 1));
    assert!(!c.consign(mid, Account::BankReserve(10_000), 1));
    assert_eq!(c.markets().shelf_units(mid), 8);
}

#[test]
fn sovereign_lots_sell_in_the_first_rank() {
    let mut c = capital(&[]);
    let (cell, crown, household) = (c.produce, c.crown(), c.household());
    let merchant = c.dealer(0);
    let buyer = Account::Player(0);
    assert!(c.markets_mut().consign_owned(cell, merchant, 1));
    assert!(c.consign(cell, crown, 1));
    assert!(c.markets_mut().consign_owned(cell, household, 1));
    let m = c.markets();
    let owners = |units| -> Vec<Account> {
        m.quote_open_where(cell, buyer, units, |_| true)
            .iter()
            .map(|lot| lot.owner)
            .collect()
    };
    assert_eq!(owners(1), [crown]);
    assert_eq!(owners(2), [crown, household]);
    assert_eq!(owners(3), [crown, household, merchant]);
    let closed: Vec<Account> = m
        .quote_owned(cell, buyer, 3)
        .iter()
        .map(|l| l.owner)
        .collect();
    assert_eq!(closed, [household, merchant]);
}

#[test]
fn other_routes_never_see_a_sovereign_lot() {
    let mut c = capital(&[]);
    let (cell, noble, crown) = (c.produce, c.noble(), c.crown());
    assert!(c.consign(cell, noble, 1));
    assert!(c.consign(cell, crown, 1));
    let buyer = c.dealer(10_000);
    let order = MarketOrder {
        buyer,
        cell,
        units: 5,
        limit: i32::MAX,
    };
    sovereign_stock_only(&mut c, order);
    beside_ordinary_stock(&mut c, order);
}

/// A cell whose only stock is a noble's and a nation's lot.
fn sovereign_stock_only(c: &mut Capital, order: MarketOrder) {
    let (cell, buyer, noble, crown) = (order.cell, order.buyer, c.noble(), c.crown());
    let m = c.markets();
    assert_eq!(m.owned_units(cell), 0);
    assert!(m.quote_owned(cell, buyer, 5).is_empty());
    assert!(m.quote_owned_where(cell, buyer, 5, |_| true).is_empty());
    assert_eq!(m.eligible_owned_units(cell, buyer, |_| true), 0);
    assert_eq!(m.shelf_units(cell), 2);
    assert_eq!((m.owned_by(cell, noble), m.owned_by(cell, crown)), (1, 1));
    assert!(clear_market_order(c.sim.context_mut(), order).is_none());
    assert_eq!(c.markets().shelf_units(cell), 2);
}

/// One ordinary unit beside the sovereign ones, at a price of 25.
fn beside_ordinary_stock(c: &mut Capital, order: MarketOrder) {
    let (cell, buyer, noble, crown) = (order.cell, order.buyer, c.noble(), c.crown());
    assert_eq!(c.markets_mut().withdraw_owned(cell, noble, 1), 1);
    let seller = c.household();
    assert!(c.markets_mut().consign_owned(cell, seller, 1));
    let mixed = |c: &Capital| {
        let m = c.markets();
        (m.owned_units(cell), m.shelf_units(cell))
    };
    assert_eq!(mixed(c), (1, 2));
    reload(c);
    assert_eq!(mixed(c), (1, 2), "after a reload");
    let cash = |c: &Capital| {
        c.sim
            .world()
            .get::<fes_sim::agents::GroupTable>()
            .cash
            .clone()
    };
    let before = cash(c);
    let sale = clear_market_order(c.sim.context_mut(), order).expect("one ordinary unit");
    assert_eq!((sale.unfilled, sale.gross), (4, 25));
    assert!(sale.fills.iter().all(|lot| lot.owner == seller));
    let Account::Group(g) = buyer else {
        unreachable!()
    };
    assert_eq!(before[g as usize] - cash(c)[g as usize], 25);
    assert_eq!(mixed(c), (0, 1));
    assert_eq!(c.markets_mut().withdraw_owned(cell, crown, 1), 1);
    assert!(c.markets_mut().consign_owned(cell, seller, 1));
    assert_eq!(
        mixed(c),
        (1, 1),
        "fast path once the last sovereign unit left"
    );
}

#[test]
fn owner_sees_and_withdraws_what_buyers_cannot() {
    let mut c = capital(&[]);
    let (cell, crown) = (c.mid, c.crown());
    assert!(c.consign(cell, crown, 10));
    let buyer = Account::Player(0);
    let fills = c.markets().quote_open_where(cell, buyer, 6, |_| true);
    assert_eq!(fills.iter().map(|l| l.units).sum::<i32>(), 6);
    assert!(c.markets_mut().consume_owned(cell, &fills));
    assert_eq!(c.queued_units(), 6);
    let m = c.markets();
    assert_eq!((m.owned_by(cell, crown), m.shelf_units(cell)), (4, 4));
    assert_eq!(m.owned_units(cell), 0);
    assert!(m.quote_owned(cell, buyer, 4).is_empty());
    let back = c.markets_mut().withdraw_owned_with_basis(cell, crown, 10);
    assert_eq!(back.iter().map(|l| l.units).sum::<i32>(), 4);
    assert_eq!(c.queued_units(), 6, "a withdrawal writes no row");
}

#[test]
fn unpayable_fill_is_dropped_before_anything_moves() {
    let mut c = capital(&[]);
    let (cell, noble, crown) = (c.produce, c.noble(), c.crown());
    assert!(c.consign(cell, crown, 2));
    assert!(c.consign(cell, noble, 2));
    let buyer = Account::Player(0);
    let held = |owner: Account| owner != crown;
    let fills = c.markets().quote_open_where(cell, buyer, 4, held);
    assert!(fills.iter().all(|lot| lot.owner == noble));
    assert_eq!(c.markets().open_units_where(cell, buyer, held), 2);
    let wallet = c.wallet();
    assert!(c.markets_mut().consume_owned(cell, &fills));
    assert_eq!(c.markets().owned_by(cell, crown), 2);
    assert_eq!(c.wallet(), wallet);
}

#[test]
fn owner_is_paid_on_every_route_that_asks() {
    households_pay_at_the_sale();
    player_pays_at_the_close();
    facility_pays_for_its_input();
}

fn households_pay_at_the_sale() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown, noble) = (c.mid, c.crown(), c.noble());
    assert!(c.consign(cell, crown, 10));
    assert!(c.consign(cell, noble, 10));
    c.rich_households();
    let (wallet, purse) = (c.wallet(), c.purse());
    let from = c.sim.world().journal.records().len();
    households_buy(&mut c);
    let sold = 20 - c.markets().shelf_units(cell);
    assert!(sold > 0, "the households bought solith");
    let paid: i64 = [crown, noble]
        .iter()
        .flat_map(|&owner| paid_to(&c, owner, from))
        .map(|(_, amount)| amount)
        .sum();
    assert_eq!(c.wallet() - wallet + c.purse() - purse, paid);
    assert_eq!(
        paid,
        i64::from(sold) * 25,
        "what a household seller would have received"
    );
    assert_eq!(c.queued_units(), sold);
}

/// The player: goods taken at the order, paid at the window's close.
fn player_pays_at_the_close() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown) = (c.mid, c.crown());
    assert!(c.consign(cell, crown, 10));
    c.sim.open_week().unwrap().unwrap();
    c.player_here(10_000);
    let good = c.markets().cell_good[cell];
    let wallet = c.wallet();
    let out = c
        .sim
        .apply_now(
            PlayerCommand::BuyGoods {
                good,
                quantity: 3,
                pay_from_deposit: false,
            },
            None,
        )
        .unwrap();
    let id = out.result.expect("bought").expect("a receipt");
    assert_eq!(
        c.sim.world().get::<ReceiptBook>().get(id).unwrap().filled,
        3
    );
    assert_eq!(c.markets().owned_by(cell, crown), 7);
    assert_eq!(
        (c.wallet(), c.queued_units()),
        (wallet, 0),
        "paid at the close"
    );
    let held = |c: &Capital| {
        let db = &c.sim.context().services.database;
        held_by_open_receipts(c.sim.world(), db, c.nation, SOLITH)
    };
    assert_eq!(held(&c), 3, "still the nation's until the window closes");
    let from = c.sim.world().journal.records().len();
    c.sim.step().expect("step");
    let paid = paid_to(&c, crown, from);
    assert!(paid.contains(&(Account::Player(0), 75)), "{paid:?}");
    assert_eq!(held(&c), 0);
    assert!(c.queue().is_empty(), "the turn ends with an empty queue");
}

fn facility_pays_for_its_input() {
    let mut c = capital(&[NO_CHARGES[0], NO_CHARGES[1], "request.start_store_weeks,0"]);
    let (f, cell) = c.input_buyer();
    let crown = c.crown();
    c.clear(cell, 25);
    assert!(c.consign(cell, crown, 100_000));
    let from = c.sim.world().journal.records().len();
    testing_log::take_paid();
    c.sim.step().expect("step");
    let paid = paid_to(&c, crown, from);
    let facility = Account::Facility(f as i32);
    let bought: i64 = paid.iter().filter(|p| p.0 == facility).map(|p| p.1).sum();
    assert!(
        bought > 0,
        "the facility bought its input from the nation: {paid:?}"
    );
    let total: i64 = paid.iter().map(|p| p.1).sum();
    let reported = testing_log::take_paid();
    assert!(reported.iter().all(|&(n, _)| n == c.nation));
    assert_eq!(
        reported.iter().map(|r| r.1).sum::<i64>(),
        total,
        "each payment reported once"
    );
    assert!(c.queue().is_empty());
}

#[test]
fn title_is_booked_after_the_sale_is_paid() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown) = (c.mid, c.crown());
    assert!(c.consign(cell, crown, 10));
    c.rich_households();
    let wallet = c.wallet();
    households_buy(&mut c);
    let left = c.markets().owned_by(cell, crown);
    let sold = 10 - left;
    assert!(sold > 0);
    assert_eq!(c.wallet() - wallet, i64::from(sold) * 25);
    assert_eq!(c.queued_units(), sold);
    assert!(c
        .queue()
        .iter()
        .all(|row| row.owner == crown && row.cell as usize == cell));
    let paid = c.wallet();
    settle_sovereign_sales(c.sim.context_mut());
    assert!(c.queue().is_empty());
    assert_eq!(c.wallet(), paid, "the settling moves no coins");
    assert_eq!(c.markets().owned_by(cell, crown), left);
}

#[test]
fn partly_sold_lot_settles_once() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown) = (c.mid, c.crown());
    assert!(c.consign(cell, crown, 10));
    let buyer = Account::Player(0);
    for units in [4, 6] {
        let fills = c.markets().quote_open_where(cell, buyer, units, |_| true);
        assert!(c.markets_mut().consume_owned(cell, &fills));
        assert_eq!(
            c.queue(),
            [SovereignFill {
                owner: crown,
                cell: cell as u32,
                units
            }]
        );
        settle_sovereign_sales(c.sim.context_mut());
        assert!(c.queue().is_empty());
        settle_sovereign_sales(c.sim.context_mut());
    }
    assert_eq!(c.markets().shelf_units(cell), 0);
}

#[test]
fn sovereign_lots_cannot_be_pledged_held_or_stored() {
    let mut c = capital(&[]);
    let (mid, high, produce, crown, noble) = (c.mid, c.high, c.produce, c.crown(), c.noble());
    assert!(
        !c.markets_mut().consign_owned(produce, crown, 1),
        "a plain deposit"
    );
    assert!(!c.markets_mut().consign_owned(produce, noble, 1));
    assert!(
        !c.consign(high, crown, 1),
        "a nation's raw metal is of the mid grade"
    );
    assert!(c.consign(high, noble, 1), "a noble's need not be");
    assert!(c.consign(produce, crown, 2));
    assert!(!c.markets_mut().pledge(produce, crown, 1, 7));
    assert!(c.markets().pledges().next().is_none());
    if let Some((_, market)) = other_capital(&c, false) {
        let good = c.markets().cell_good[produce];
        let cell = c.markets().try_find_cell(market, good).unwrap();
        assert!(!c.consign(cell, crown, 1), "another continent's market");
        assert!(!c.consign(cell, noble, 1));
    }
    if let Some((_, market)) = other_capital(&c, true) {
        let good = c.markets().cell_good[mid];
        let cell = c.markets().try_find_cell(market, good).unwrap();
        assert!(!c.consign(cell, crown, 1), "another nation's capital");
    }
    assert_eq!(c.markets().shelf_units(mid), 0);
}

#[test]
fn sovereign_lots_are_saved_and_loaded() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown, noble) = (c.mid, c.crown(), c.noble());
    assert!(c.consign(cell, crown, 10));
    assert!(c.consign(c.high, noble, 2));
    let hash = c.sim.world_hash();
    reload(&mut c);
    assert_eq!(c.sim.world_hash(), hash);
    assert_eq!(c.markets().owned_by(cell, crown), 10);
    let mut unbroken = capital(&NO_CHARGES);
    assert!(unbroken.consign(cell, crown, 10));
    assert!(unbroken.consign(unbroken.high, noble, 2));
    for sim in [&mut c.sim, &mut unbroken.sim] {
        sim.step().expect("step");
    }
    assert_eq!(c.sim.world_hash(), unbroken.sim.world_hash());
    assert!(c.queue().is_empty());

    // A save with a row in the queue is refused.
    let fills = c
        .markets()
        .quote_open_where(cell, Account::Player(0), 1, |_| true);
    assert!(c.markets_mut().consume_owned(cell, &fills));
    assert_eq!(c.queued_units(), 1);
    let services = &c.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    assert!(Simulation::load(db, map, &c.sim.save()).is_err());
}

/// A command outside the player's, so the queued preview reloads every section.
#[derive(Debug)]
struct Noop;

impl Command for Noop {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, _: &mut SimContext) {}
}

#[test]
fn step_records_and_previews_carry_the_queue() {
    let mut c = capital(&[]);
    let (cell, crown) = (c.produce, c.crown());
    assert!(c.consign(cell, crown, 10));
    let step = StepFile::record(&mut c.sim).expect("a recorded turn");
    let sold = 10 - c.markets().owned_by(cell, crown);
    assert!(sold > 0, "the households bought the nation's produce");
    assert!(c.queue().is_empty(), "the turn ends with an empty queue");
    let services = &c.sim.context().services;
    let ids: Vec<&str> = c.sim.system_infos().iter().map(|s| s.0).collect();
    for ported in [&[][..], &ids[..]] {
        let report = replay_turn(&step, &services.database, &services.map, ported)
            .expect("the turn replays");
        assert_eq!(report.first_difference(), None, "ported {}", ported.len());
    }

    // A preview of the player's purchase leaves the lots and the queue as they were.
    c.sim.open_week().unwrap().unwrap();
    c.player_here(10_000);
    let good = c.markets().cell_good[cell];
    let buy = PlayerCommand::BuyGoods {
        good,
        quantity: 3,
        pay_from_deposit: false,
    }
    .into_command();
    let before = (c.markets().owned_by(cell, crown), c.queue());
    for reload in [false, true] {
        if reload {
            c.sim.queue(Box::new(Noop));
        }
        let preview = c.sim.preview_queued(buy.as_ref());
        assert_eq!(preview.error, None, "reload {reload}");
        assert_eq!((c.markets().owned_by(cell, crown), c.queue()), before);
    }
}
