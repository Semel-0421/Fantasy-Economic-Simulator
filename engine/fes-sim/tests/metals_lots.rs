//! Plan 4m Task 3A, the market half: lots owned by a noble or a nation ("sovereign lots"). Only
//! the routes that ask for them see them, they sell in the first rank, their owner is paid where
//! they are consumed, and each sale leaves one row in a queue that the end of the Markets and
//! Cleanup phases empties. A nation's raw metal on
//! offer comes out of its bullion and goes back to it.
use crate::common;

use common::metals::set_turn;
use common::sovereign_lots::{self, other_capital, Capital};
use fes_sim::agents::defense::DefenseSystem;
use fes_sim::agents::order_system::{place_buy_order, OrderSystem};
use fes_sim::agents::production::lines::find_nearest_market;
use fes_sim::agents::receipts::ReceiptBook;
use fes_sim::agents::ventures::VentureSystem;
use fes_sim::agents::{
    AgentTable, BankState, DemandForecast, FacilityTable, HouseholdSpendingSystem, NobleState,
    ProductionSystem, VentureTable,
};
use fes_sim::economy::coinage::{Coinage, ARGEN, SOLITH};
use fes_sim::economy::coinage_system::CoinageSystem;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::markets::{is_sovereign, SovereignFill};
use fes_sim::economy::metal_purchases::{offer_bullion_lots, withdraw_bullion_lots};
use fes_sim::economy::sovereign_sales::{held_by_open_receipts, settle_sovereign_sales};
use fes_sim::economy::{
    clear_market_order, HouseholdCash, MarketOrder, MarketStore, PricingSystem,
};
use fes_sim::replay::{replay_turn, StepFile};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Command, CommandResult, PlayerCommand, SimContext, Simulation, System};

const NO_CHARGES: [&str; 2] = [
    "households.luxury_tax_permille,0",
    "market.commission_permille,0",
];

/// The capital with its three cells at a price of 2,500.
fn capital(config: &[&str]) -> Capital {
    let mut c = sovereign_lots::capital(config);
    for cell in [c.mid, c.high, c.produce] {
        c.clear(cell, 2_500);
    }
    c
}

fn reload(c: &mut Capital) {
    let services = &c.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let live = c.sim.world().get::<MarketStore>().clone();
    let mut sim = Simulation::load(db, map, &c.sim.save()).expect("load");
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_demand.clone_from(&live.good_base_demand);
    markets.good_base_price.clone_from(&live.good_base_price);
    markets.good_usual_price.clone_from(&live.good_usual_price);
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
    let buyer = c.dealer(1_000_000);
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

/// One ordinary unit beside the sovereign ones, at a price of 2,500.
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
    mix_survives_removal_reload_and_previews(c, cell);
    let cash = |c: &Capital| {
        c.sim
            .world()
            .get::<fes_sim::agents::GroupTable>()
            .cash
            .clone()
    };
    let before = cash(c);
    let sale = clear_market_order(c.sim.context_mut(), order).expect("one ordinary unit");
    assert_eq!((sale.unfilled, sale.gross), (4, 2_500));
    assert!(sale.fills.iter().all(|lot| lot.owner == seller));
    let Account::Group(g) = buyer else {
        unreachable!()
    };
    assert_eq!(before[g as usize] - cash(c)[g as usize], 2_500);
    assert_eq!(mixed(c), (0, 1));
    assert_eq!(c.markets_mut().withdraw_owned(cell, crown, 1), 1);
    assert!(c.markets_mut().consign_owned(cell, seller, 1));
    assert_eq!(
        mixed(c),
        (1, 1),
        "fast path once the last sovereign unit left"
    );
}

/// A partial removal of the nation's stock, a reload and both preview restores keep the mixed
/// cell's (closed, physical) counts at (1, 2).
fn mix_survives_removal_reload_and_previews(c: &mut Capital, cell: usize) {
    let crown = c.crown();
    let mixed = |c: &Capital| {
        let m = c.markets();
        (m.owned_units(cell), m.shelf_units(cell))
    };
    assert!(c.consign(cell, crown, 2));
    assert_eq!(mixed(c), (1, 4));
    assert_eq!(c.markets_mut().withdraw_owned(cell, crown, 2), 2);
    assert_eq!(mixed(c), (1, 2), "after a partial removal");
    reload(c);
    assert_eq!(mixed(c), (1, 2), "after a reload");
    previews_keep_the_mix(c, cell);
}

/// Both preview restores (the player's command alone, then behind a command that reloads every
/// section) put a mixed cell back as it was, though the previewed purchase emptied it.
fn previews_keep_the_mix(c: &mut Capital, cell: usize) {
    c.player_here(1_000_000);
    let good = c.markets().cell_good[cell];
    let buy = PlayerCommand::BuyGoods {
        good,
        quantity: 2,
        pay_from_deposit: false,
    }
    .into_command();
    for reload in [false, true] {
        if reload {
            c.sim.queue(Box::new(Noop));
        }
        let preview = c.sim.preview_queued(buy.as_ref());
        assert_eq!(preview.error, None, "reload {reload}");
        let shelf = preview.stock.iter().find(|s| s.0 == good).map(|s| s.1);
        assert_eq!(
            shelf,
            Some(0),
            "the preview bought both units, reload {reload}"
        );
        let m = c.markets();
        assert_eq!(
            (m.owned_units(cell), m.shelf_units(cell)),
            (1, 2),
            "after a preview, reload {reload}"
        );
    }
}

/// What `seller` sold, as (buyer, units, value) per sale.
fn sold_by(c: &Capital, seller: Account) -> Vec<(Account, i64, i64)> {
    c.sim
        .world()
        .journal
        .goods()
        .iter()
        .filter(|g| g.seller == seller)
        .map(|g| (g.buyer, g.qty, g.value))
        .collect()
}

/// A capital whose produce cell (price 2,500) holds a noble's and a nation's unit, or, `mixed`, a
/// dealer's ordinary unit beside the nation's. Returns the dealer.
fn route_scene(mixed: bool) -> (Capital, Account) {
    let mut c = capital(&NO_CHARGES);
    let (cell, noble, crown) = (c.produce, c.noble(), c.crown());
    let dealer = c.dealer(0);
    assert!(c.consign(cell, crown, 1));
    if mixed {
        assert!(c.markets_mut().consign_owned(cell, dealer, 1));
    } else {
        assert!(c.consign(cell, noble, 1));
    }
    let m = c.markets();
    assert_eq!(
        (m.owned_units(cell), m.shelf_units(cell)),
        (i32::from(mixed), 2)
    );
    (c, dealer)
}

/// The route took nothing from the sovereign stock; beside it, it bought the one ordinary unit
/// for 2,500.
fn assert_route_bought(c: &Capital, dealer: Account, buyer: Account, mixed: bool) {
    let (cell, noble, crown) = (c.produce, c.noble(), c.crown());
    assert_eq!(sold_by(c, noble), [], "mixed {mixed}");
    assert_eq!(sold_by(c, crown), [], "mixed {mixed}");
    assert!(c.queue().is_empty());
    let m = c.markets();
    assert_eq!(m.owned_by(cell, crown), 1, "mixed {mixed}");
    if mixed {
        assert_eq!(sold_by(c, dealer), [(buyer, 1, 2_500)]);
        assert_eq!((m.owned_units(cell), m.shelf_units(cell)), (0, 1));
    } else {
        assert_eq!(m.owned_by(cell, noble), 1);
        assert_eq!((m.owned_units(cell), m.shelf_units(cell)), (0, 2));
    }
}

#[test]
fn defence_never_buys_a_sovereign_lot() {
    for mixed in [false, true] {
        let (mut c, dealer) = route_scene(mixed);
        let crown = c.crown();
        let ctx = c.sim.context_mut();
        ctx.world
            .get_mut::<BankState>()
            .reserve
            .fill(100_000_000_000_000);
        let mut defense = DefenseSystem::default();
        defense.initialize(ctx).expect("init");
        defense.execute(ctx).expect("defense");
        assert_route_bought(&c, dealer, crown, mixed);
    }
}

#[test]
fn standing_order_never_buys_a_sovereign_lot() {
    for mixed in [false, true] {
        let (mut c, dealer) = route_scene(mixed);
        let (market, cell, buyer) = (c.market, c.produce, c.household());
        let ctx = c.sim.context_mut();
        ctx.world.get_mut::<HouseholdCash>().cash[market] = 1_000_000;
        let turn = ctx.turn();
        place_buy_order(ctx, market as i32, cell as i32, 5, 2_500, turn + 4).expect("an order");
        OrderSystem.execute(ctx).expect("orders");
        assert_route_bought(&c, dealer, buyer, mixed);
    }
}

#[test]
fn venture_never_loads_a_sovereign_lot() {
    for mixed in [false, true] {
        let (mut c, dealer) = route_scene(mixed);
        venture_fits_out(&mut c);
        let ventures = c.sim.world().get::<VentureTable>();
        let loaded = (ventures.units[0], ventures.stake[0]);
        assert_eq!(loaded, if mixed { (1, 2_500) } else { (0, 0) });
        assert_eq!(ventures.sail_until[0] >= 0, mixed);
        assert_route_bought(&c, dealer, Account::Venture(0), mixed);
    }
}

/// Venture 0 fits out at the capital, the only cell of which on sale is the produce cell, with a
/// port on the same continent where produce sells dear; every other venture is at sea.
fn venture_fits_out(c: &mut Capital) {
    let (market, cell) = (c.market, c.produce);
    let ctx = c.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.continent[market];
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let (port, dear) = (0..nodes.count() as i32)
        .filter(|&n| n as usize != market && nodes.continent[n as usize] == home)
        .find_map(|n| {
            find_nearest_market(nodes, markets, n, good)
                .filter(|&(_, c)| c != cell)
                .map(|(_, c)| (n, c))
        })
        .expect("a port selling produce elsewhere on the continent");
    let capital = ctx.services.database.config.venture_capital;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[dear] = 100_000;
    let start = markets.market_cell_start[market] as usize;
    for other in start..start + markets.market_cell_count[market] as usize {
        if other != cell {
            markets.price[other] = 0;
        }
    }
    let ventures = ctx.world.get_mut::<VentureTable>();
    ventures.sail_until.fill(i32::MAX);
    ventures.sail_until[0] = -1;
    ventures.continent[0] = home;
    ventures.port[0] = port;
    ventures.far[0] = market as i32;
    ventures.cash[0] = capital;
    VentureSystem.execute(ctx).expect("ventures");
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
    production_skips_an_unheld_owner();
}

/// A noble of the capital's continent that is not the capital's house, holds no market of its own
/// and hosts no facility.
fn spare_noble(c: &Capital) -> usize {
    let nodes = c.sim.context().services.get::<NodeTable>();
    let world = c.sim.world();
    let facilities = &world.get::<FacilityTable>().node;
    let home = nodes.continent[c.market];
    (0..world.get::<NobleState>().cash.len())
        .find(|&n| {
            let core = nodes.core[n];
            n != c.house
                && core >= 0
                && core as usize != n
                && nodes.continent[core as usize] == home
                && !facilities.contains(&(n as i32))
        })
        .expect("a spare noble on the capital's continent")
}

/// The production job holds the purse of no owner whose seat lies off the buyer's continent: a
/// noble's lot is admitted, then the noble's seat is moved abroad. The facility buys from the
/// nation's lot beside it; the noble's lot, its purse and the journal never see it.
fn production_skips_an_unheld_owner() {
    let mut c = capital(&[NO_CHARGES[0], NO_CHARGES[1], "request.start_store_weeks,0"]);
    let (f, cell) = c.input_buyer();
    let crown = c.crown();
    c.clear(cell, 2_500);
    let house = spare_noble(&c);
    let noble = Account::Noble(house as i32);
    assert!(
        c.consign(cell, noble, 1_000),
        "admitted while its seat is home"
    );
    assert!(c.consign(cell, crown, 100_000));
    let (_, abroad) = other_capital(&c, false).expect("a capital on another continent");
    let ctx = c.sim.context_mut();
    ctx.services.get_mut::<NodeTable>().core[house] = abroad as i32;
    let purse = |c: &Capital| c.sim.world().get::<NobleState>().cash[house];
    let (before, from) = (purse(&c), c.sim.world().journal.records().len());
    ProductionSystem
        .execute(c.sim.context_mut())
        .expect("production");
    let facility = Account::Facility(f as i32);
    let bought: i64 = paid_to(&c, crown, from)
        .iter()
        .filter(|p| p.0 == facility)
        .map(|p| p.1)
        .sum();
    assert!(bought > 0, "the facility bought the nation's lot");
    assert!(c.markets().owned_by(cell, crown) < 100_000);
    assert_eq!(c.markets().owned_by(cell, noble), 1_000);
    assert_eq!(purse(&c), before);
    let records = &c.sim.world().journal.records()[from..];
    assert!(!records.iter().any(|r| r.payer == noble || r.payee == noble));
    assert_eq!(sold_by(&c, noble), []);
    assert!(c.queue().iter().all(|row| row.owner == crown));
}

#[test]
fn owner_is_paid_on_every_route_that_asks() {
    households_pay_at_the_sale();
    player_pays_at_the_close();
    facility_pays_for_its_input();
    facility_pays_a_noble_for_its_input();
    facility_pays_the_crowns_purse_for_its_input();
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
        i64::from(sold) * 2_500,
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
    c.player_here(1_000_000);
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
    c.assert_offer("held by an open purchase");
    load(&c).expect("a save with an open purchase of the nation's metal");
    let from = c.sim.world().journal.records().len();
    c.sim.step().expect("step");
    let paid = paid_to(&c, crown, from);
    assert!(paid.contains(&(Account::Player(0), 3 * 2_500)), "{paid:?}");
    assert_eq!(held(&c), 0);
    assert!(c.queue().is_empty(), "the turn ends with an empty queue");
}

fn facility_pays_for_its_input() {
    let mut c = capital(&[NO_CHARGES[0], NO_CHARGES[1], "request.start_store_weeks,0"]);
    let (f, cell) = c.input_buyer();
    let crown = c.crown();
    c.clear(cell, 2_500);
    assert!(c.consign(cell, crown, 100_000));
    let from = c.sim.world().journal.records().len();
    let proceeds = c.sale_proceeds();
    c.sim.step().expect("step");
    let paid = paid_to(&c, crown, from);
    let facility = Account::Facility(f as i32);
    let bought: i64 = paid.iter().filter(|p| p.0 == facility).map(|p| p.1).sum();
    assert!(
        bought > 0,
        "the facility bought its input from the nation: {paid:?}"
    );
    let total: i64 = paid.iter().map(|p| p.1).sum();
    let reported = c.sale_proceeds() - proceeds;
    assert_eq!(reported, total, "each payment reported once");
    assert!(c.queue().is_empty());
}

/// A noble's input lot: each of the facility's purchases moves its coins in exactly one transfer,
/// into the noble's purse.
fn facility_pays_a_noble_for_its_input() {
    facility_pays_a_purse_for_its_input(Capital::noble);
}

/// The same for the crown, into its purse.
fn facility_pays_the_crowns_purse_for_its_input() {
    let sales = facility_pays_a_purse_for_its_input(Capital::privy_purse);
    assert!(sales > 0);
}

fn facility_pays_a_purse_for_its_input(owner: fn(&Capital) -> Account) -> i64 {
    let mut c = capital(&[NO_CHARGES[0], NO_CHARGES[1], "request.start_store_weeks,0"]);
    let (f, cell) = c.input_buyer();
    let noble = owner(&c);
    c.clear(cell, 2_500);
    assert!(c.consign(cell, noble, 100_000));
    let held = |c: &Capital| match noble {
        Account::CrownPurse(n) => crate::common::fiscal::crown_of(&c.sim, n as usize),
        _ => c.purse(),
    };
    let (purse, from) = (held(&c), c.sim.world().journal.records().len());
    ProductionSystem
        .execute(c.sim.context_mut())
        .expect("production");
    let facility = Account::Facility(f as i32);
    let transfers: Vec<(Account, i64)> = c.sim.world().journal.records()[from..]
        .iter()
        .filter(|r| r.payee == noble)
        .map(|r| {
            assert_eq!(r.kind, TransferKind::Purchase);
            (r.payer, r.amount)
        })
        .collect();
    let sales: Vec<(Account, i64)> = sold_by(&c, noble)
        .into_iter()
        .map(|(buyer, _, value)| (buyer, value))
        .collect();
    assert!(
        transfers.iter().any(|t| t.0 == facility),
        "the facility bought"
    );
    let sold = 100_000 - i64::from(c.markets().owned_by(cell, noble));
    assert_eq!(transfers.iter().map(|t| t.1).sum::<i64>(), 2_500 * sold);
    assert_eq!(transfers, sales, "one transfer per sale");
    assert_eq!(held(&c) - purse, transfers.iter().map(|t| t.1).sum::<i64>());
    let sales = c.sim.world().get::<Credibility>().crown_sales[c.nation];
    let of_crown = i64::from(noble == c.privy_purse()) * 2_500 * sold;
    assert_eq!(sales, of_crown, "each payment to the crown reported once");
    sales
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
    assert_eq!(c.wallet() - wallet, i64::from(sold) * 2_500);
    assert_eq!(c.queued_units(), sold);
    let bullion = c.solith().0;
    assert_eq!(c.solith(), (bullion, 10, 0));
    assert_eq!(c.sale_proceeds(), i64::from(sold) * 2_500);
    assert!(c
        .queue()
        .iter()
        .all(|row| row.owner == crown && row.cell as usize == cell));
    let paid = c.wallet();
    settle_sovereign_sales(c.sim.context_mut());
    assert!(c.queue().is_empty());
    assert_eq!(c.wallet(), paid, "the settling moves no coins");
    assert_eq!(c.solith(), (bullion, i64::from(left), i64::from(sold)));
    assert_eq!(c.markets().owned_by(cell, crown), left);
}

#[test]
fn partly_sold_lot_settles_once() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown) = (c.mid, c.crown());
    let cost = |c: &Capital| c.sim.world().get::<Coinage>().cost[SOLITH][c.nation];
    let (held, start) = (c.solith().0, cost(&c));
    assert!(c.consign(cell, crown, 10));
    assert_eq!((c.solith(), cost(&c)), ((held - 10, 10, 0), start));
    let buyer = Account::Player(0);
    for (units, offered, sold) in [(4, 6, 4), (6, 0, 10)] {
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
        assert_eq!(c.solith(), (held - 10, offered, sold));
        // Start bullion is carried at par, so each unit leaves with 10,000.
        assert_eq!(cost(&c), start - sold * 10_000);
        c.assert_offer("settled");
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
    {
        let (_, market) = other_capital(&c, false).expect("a capital on another continent");
        let good = c.markets().cell_good[produce];
        let cell = c.markets().try_find_cell(market, good).unwrap();
        assert!(!c.consign(cell, crown, 1), "another continent's market");
        assert!(!c.consign(cell, noble, 1));
    }
    // The map has no second capital on this continent: any other market of it with mid solith
    // is off the nation's capital all the same.
    assert_eq!(other_capital(&c, true), None);
    let cell = mid_solith_off_the_capital(&c);
    assert!(!c.consign(cell, crown, 1), "off the nation's capital");
    assert!(c.consign(cell, noble, 1), "a noble's need not be");
    assert_eq!(c.markets().shelf_units(mid), 0);
}

/// Mid solith on a market of the capital's continent other than the capital.
fn mid_solith_off_the_capital(c: &Capital) -> usize {
    let nodes = c.sim.context().services.get::<NodeTable>();
    let m = c.markets();
    let good = m.cell_good[c.mid];
    (0..nodes.count())
        .filter(|&n| n != c.market && nodes.continent[n] == nodes.continent[c.market])
        .find_map(|n| m.try_find_cell(n, good))
        .expect("mid solith on another market of the continent")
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
    assert!(load(&c).is_err());

    partly_filled_lot_is_saved_and_loaded(&mut c);

    // A save whose figure on offer differs from the nation's lots is refused.
    let coinage = c.sim.context_mut().world.get_mut::<Coinage>();
    coinage.offer_bullion(0, SOLITH, 1);
    assert!(load(&c).is_err());
}

fn load(c: &Capital) -> Result<Simulation, fes_sim::SimError> {
    let services = &c.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &c.sim.save())
}

/// Once settled, a partly filled lot is saved and loaded as it stands.
fn partly_filled_lot_is_saved_and_loaded(c: &mut Capital) {
    let (cell, crown) = (c.mid, c.crown());
    // Households offer metal here too (W6), and their older lot would be sold first.
    let household = c.household();
    c.markets_mut().withdraw_owned(cell, household, i32::MAX);
    settle_sovereign_sales(c.sim.context_mut());
    let before = c.markets().owned_by(cell, crown);
    assert!(c.consign(cell, crown, 10));
    let fills = c
        .markets()
        .quote_open_where(cell, Account::Player(0), before + 4, |_| true);
    assert!(c.markets_mut().consume_owned(cell, &fills));
    settle_sovereign_sales(c.sim.context_mut());
    let (left, hash) = (c.markets().owned_by(cell, crown), c.sim.world_hash());
    assert_eq!(left, 6, "4 of the new lot's 10 sold");
    reload(c);
    assert_eq!(c.sim.world_hash(), hash);
    assert_eq!(c.markets().owned_by(cell, crown), left);
    let m = c.markets();
    assert_eq!(m.owned_units(cell), 0, "still closed to ordinary buyers");
    let open = m.quote_open_where(cell, Account::Player(0), left, |_| true);
    assert_eq!(open.iter().map(|l| l.units).sum::<i32>(), left);
}

/// A domestic sovereign unit beside a foreign merchant's: the closed local count is 0 though two
/// units stand on the shelf, before and after a reload.
#[test]
fn closed_local_count_skips_sovereign_and_foreign_stock() {
    let mut c = capital(&[]);
    let (cell, crown) = (c.produce, c.crown());
    let nodes = c.sim.context().services.get::<NodeTable>();
    let home = nodes.continent[c.market];
    let agents = c.sim.world().get::<AgentTable>();
    let foreigner = (0..agents.count())
        .find(|&a| nodes.continent[agents.home[a] as usize] != home)
        .expect("a merchant from another continent");
    let merchant = Account::Merchant(foreigner as i32);
    assert!(c.consign(cell, crown, 1));
    assert!(c.markets_mut().consign_owned(cell, merchant, 1));
    // The owners paid in another currency are listed when the week opens (and on a load).
    c.sim.open_week().unwrap().unwrap();
    for reloaded in [false, true] {
        if reloaded {
            reload(&mut c);
        }
        let m = c.markets();
        assert_eq!(
            (m.owned_units(cell), m.shelf_units(cell)),
            (0, 2),
            "reloaded {reloaded}"
        );
        assert_eq!(
            (m.owned_by(cell, crown), m.owned_by(cell, merchant)),
            (1, 1)
        );
        assert!(m.quote_owned(cell, Account::Player(0), 2).is_empty());
    }
}

/// The record after the households' pricing pass holds the sold units as queue rows of the
/// nation's lot beside what is left of it; the Markets phase's settling empties the queue.
fn recorded_queue(c: &Capital, step: &StepFile, sold: i32) {
    let (cell, crown) = (c.produce, c.crown());
    let after = recorded_after(c, step, "system:economy.pricing");
    let m = after.world().get::<MarketStore>();
    let rows = m.sovereign_fills();
    assert!(rows
        .iter()
        .all(|row| row.owner == crown && row.cell as usize == cell));
    let queued: i32 = rows.iter().map(|row| row.units).sum();
    assert_eq!((m.owned_by(cell, crown), queued), (10 - sold, sold));
    let settled = recorded_after(c, step, "system:economy.sovereign_sales");
    let m = settled.world().get::<MarketStore>();
    assert!(m.sovereign_fills().is_empty());
    assert_eq!(m.owned_by(cell, crown), 10 - sold);
}

/// The world of the record's save with every recorded section loaded up to the step `label`.
fn recorded_after(c: &Capital, step: &StepFile, label: &str) -> Simulation {
    let services = &c.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut sim = Simulation::load(db, map, &step.save).expect("the record's save");
    let world = &mut sim.context_mut().world;
    for record in &step.records {
        for section in record.sections.iter().filter(|s| s.key != "stats.history") {
            world.load_section(section).expect("a recorded section");
        }
        if record.label == label {
            return sim;
        }
    }
    panic!("no step {label}");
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
    recorded_queue(&c, &step, sold);
    let services = &c.sim.context().services;
    let ids: Vec<&str> = c.sim.system_infos().iter().map(|s| s.0).collect();
    let pricing = "economy.pricing";
    let others: Vec<&str> = ids.iter().copied().filter(|&id| id != pricing).collect();
    // Nothing run, the pricing system alone run, every system but it run (its sections loaded),
    // and every system run.
    for ported in [&[][..], &[pricing][..], &others[..], &ids[..]] {
        let report = replay_turn(&step, &services.database, &services.map, ported)
            .expect("the turn replays");
        assert_eq!(report.first_difference(), None, "ported {}", ported.len());
    }

    // A preview of the player's purchase leaves the lots and the queue as they were.
    c.sim.open_week().unwrap().unwrap();
    c.player_here(1_000_000);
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

#[test]
fn withdrawn_lots_return_to_bullion() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown, nation) = (c.mid, c.crown(), c.nation);
    let bullion = c.solith().0;
    let ctx = c.sim.context_mut();
    let before = ctx.world.get::<DemandForecast>().produced[cell];
    assert_eq!(offer_bullion_lots(ctx, nation, SOLITH, 10), 10);
    assert_eq!(
        ctx.world.get::<DemandForecast>().produced[cell],
        before + 10
    );
    assert_eq!(offer_bullion_lots(ctx, nation, ARGEN, 5), 5);
    assert_eq!(withdraw_bullion_lots(ctx, nation), 15);
    assert_eq!(ctx.world.get::<DemandForecast>().produced[cell], before);
    assert_eq!(c.solith(), (bullion, 0, 0));
    assert_eq!(c.markets().shelf_units(cell), 0);
    c.assert_offer("withdrawn");

    // 4 of 10 sold and still in the queue: they are booked first, 6 come back.
    assert!(c.consign(cell, crown, 10));
    let fills = c
        .markets()
        .quote_open_where(cell, Account::Player(0), 4, |_| true);
    assert!(c.markets_mut().consume_owned(cell, &fills));
    c.assert_offer("queued");
    let ctx = c.sim.context_mut();
    ctx.world.get_mut::<DemandForecast>().produced[cell] = 0;
    assert_eq!(withdraw_bullion_lots(ctx, nation), 6);
    assert_eq!(ctx.world.get::<DemandForecast>().produced[cell], -6);
    assert_eq!(c.solith(), (bullion - 4, 0, 4));
    assert!(c.queue().is_empty());
    c.assert_offer("withdrawn after a sale");
}

#[test]
fn offer_is_capped_by_bullion_and_by_market_room() {
    let mut c = capital(&[]);
    let (cell, nation, bullion) = (c.mid, c.nation, c.solith().0);
    let ctx = c.sim.context_mut();
    for none in [0, i64::from(i32::MIN) * 2 + 5] {
        assert_eq!(offer_bullion_lots(ctx, nation, SOLITH, none), 0);
    }
    assert_eq!(
        offer_bullion_lots(ctx, nation, SOLITH, bullion + 5),
        bullion
    );
    assert_eq!(c.solith(), (0, bullion, 0));
    withdraw_bullion_lots(c.sim.context_mut(), nation);

    let dealer = c.dealer(0);
    assert!(c.markets_mut().consign_owned(cell, dealer, i32::MAX - 3));
    for taken in [3, 0] {
        let offered = offer_bullion_lots(c.sim.context_mut(), nation, SOLITH, 10);
        assert_eq!(offered, taken);
        assert_eq!(c.solith(), (bullion - 3, 3, 0));
        c.assert_offer("a full market");
    }
}

#[test]
fn offered_bullion_cannot_be_struck() {
    let mut c = capital(&[]);
    let nation = c.nation;
    let held = [SOLITH, ARGEN].map(|metal| {
        let ctx = c.sim.context_mut();
        offer_bullion_lots(ctx, nation, metal, i64::MAX)
    });
    assert!(held.iter().all(|&units| units > 4));
    let (cell, buyer) = (c.mid, Account::Player(0));
    let fills = c.markets().quote_open_where(cell, buyer, 4, |_| true);
    assert!(c.markets_mut().consume_owned(cell, &fills));
    let mint = |c: &mut Capital, turn: i32| {
        set_turn(&mut c.sim, turn);
        CoinageSystem
            .execute(c.sim.context_mut())
            .expect("the mint");
        c.assert_offer("after the mint");
        c.sim.world().get::<Coinage>().minted_last_year[nation]
    };
    assert_eq!(mint(&mut c, 52), 0);
    assert_eq!(c.solith().2, 4, "the mint books the sale first");
    let back = withdraw_bullion_lots(c.sim.context_mut(), nation);
    assert_eq!(back, held[0] + held[1] - 4);
    assert!(mint(&mut c, 104) > 0);
}

#[test]
fn metal_identity_holds_with_offers() {
    let mut c = capital(&NO_CHARGES);
    let (cell, crown) = (c.mid, c.crown());
    c.rich_households();
    for week in 0..4 {
        assert!(c.consign(cell, crown, 10));
        c.assert_offer("offered");
        households_buy(&mut c);
        c.assert_offer("sold and not settled");
        settle_sovereign_sales(c.sim.context_mut());
        c.assert_offer("settled");
        c.sim.step().expect("step");
        assert!(c.queue().is_empty(), "week {week}");
        c.assert_offer("the end of the week");
    }
    assert!(c.solith().2 > 0, "the nation sold metal");
    withdraw_bullion_lots(c.sim.context_mut(), 0);
    c.assert_offer("withdrawn");
    assert_eq!(c.solith().1, 0);
}
