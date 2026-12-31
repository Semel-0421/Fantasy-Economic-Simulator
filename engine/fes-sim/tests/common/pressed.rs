//! A nation in fiscal trouble at a year's end (Plan 4c Task 3): no metal, a wallet under its target
//! and a chosen debt ratio, left by a system that runs after every other of the year's last week.
use super::coinage::assert_metal_identity;
use super::credibility::{add_supply, start_emergency_in};
use super::fiscal::own_account_in;
use super::metals::assert_physical_balance;
use fes_sim::agents::credit_system::{state_debt, state_service_due, BOND_PLAYER_HOLDER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::{BankState, BondTable, PurseState};
use fes_sim::economy::coinage::{Coinage, CoinageRules, ARGEN, SOLITH};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::fiscal_math::debt_ratio;
use fes_sim::economy::metal_flows::MetalFlows;
use fes_sim::economy::metal_purchases::{offer_bullion_lots, withdraw_bullion_lots};
use fes_sim::economy::sovereign_sales::settle_sovereign_sales;
use fes_sim::economy::treasure::{metal_content, offer, take_back, Holder, Treasure};
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::sim_order;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::buy_open_lots;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{
    Module, SimBuilder, SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System,
    WorldState,
};

const YEAR: i32 = 52;
const FACE: i64 = 5_000_000;

/// What the next run of the system leaves.
#[derive(Clone, Copy)]
struct Order {
    nation: usize,
    emergency: bool,
    ratio: i64,
}

#[derive(Default)]
struct Pending(Option<Order>);

struct Press;

impl Module for Press {
    fn id(&self) -> &'static str {
        "test.press"
    }
    fn requires(&self) -> &[&'static str] {
        &["agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.services.add(Pending::default())?;
        b.add_system(Box::new(Press))
    }
}

impl System for Press {
    fn id(&self) -> &'static str {
        "test.press"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
    /// After the credit system.
    fn order(&self) -> i32 {
        sim_order::LATE + 29
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if let Some(order) = ctx.services.get_mut::<Pending>().0.take() {
            press(ctx, order);
        }
        Ok(())
    }
}

/// The sample with the pressing system; expected tax stays as the tests set it, and emergencies are
/// not drawn unless `rows` says so.
pub fn build_pressed(rows: &[&str]) -> Simulation {
    let mut all = vec!["fiscal.expect_keep_permille,1000"];
    if !rows
        .iter()
        .any(|r| r.starts_with("emergency.chance_permille"))
    {
        all.push("emergency.chance_permille,0");
    }
    all.extend_from_slice(rows);
    SimulationBuilder::from_data(&super::sample_config(&all), 42)
        .expect("builder")
        .add_module(Box::new(Press))
        .expect("module")
        .build()
        .expect("build")
}

/// Plays the rest of the year and leaves `nation` in an emergency, a new one of three years when
/// none runs, with all that D1a asks for: a debt ratio of 600 and no metal.
pub fn press_nation(sim: &mut Simulation, nation: usize) {
    press_year_end(sim, nation, true, 600);
    assert!(sim.world().get::<Credibility>().emergency_weeks_left[nation] > 0);
}

/// `press_nation` with the debt ratio of the test, and no emergency started unless asked for.
pub fn press_year_end(sim: &mut Simulation, nation: usize, emergency: bool, ratio: i64) {
    while sim.turn() % YEAR != YEAR - 1 {
        sim.step().expect("step");
    }
    sim.context_mut().services.get_mut::<Pending>().0 = Some(Order {
        nation,
        emergency,
        ratio,
    });
    sim.step().expect("the year's last week");
    let par = CoinageRules::of(&sim.context().services.database.config).par;
    let c = sim.world().get::<Credibility>();
    let left = c.year_end_target[nation] + c.year_end_excess[nation];
    assert!(c.year_end_target[nation] * 300 / 52_000 > 0, "a bill");
    assert!(c.year_end_excess[nation] < 0, "a deficit year");
    assert!(left * 2 < c.year_end_target[nation], "a deep one");
    assert_eq!(c.year_end_debt_ratio[nation], ratio);
    let coinage = sim.world().get::<Coinage>();
    assert_eq!(coinage.metal_value(nation, par), 0);
    assert_metal_identity(sim, "pressed");
    assert_physical_balance(sim, "pressed");
}

fn press(ctx: &mut SimContext, order: Order) {
    let n = order.nation;
    let running = ctx.world.get::<Credibility>().emergency_weeks_left[n] > 0;
    if order.emergency && !running {
        start_emergency_in(&mut ctx.world, n, 3 * YEAR);
    }
    sell_all_metal(ctx, n);
    owe(ctx, n, order.ratio);
}

/// Takes back what the nation and its crown have on offer and sells it with all they hold to the
/// test's own account; the coins leave the nation.
pub fn sell_all_metal(ctx: &mut SimContext, n: usize) {
    let holders = [Holder::State(n as i32), Holder::Crown(n as i32)];
    withdraw_bullion_lots(ctx, n);
    for holder in holders {
        take_back(&mut ctx.world, holder);
    }
    for metal in [SOLITH, ARGEN] {
        while ctx.world.get::<Coinage>().bullion[metal][n] > 0 {
            let units = offer_bullion_lots(ctx, n, metal, i64::MAX);
            assert!(units > 0, "the market takes the metal");
            sell_out(ctx, n);
        }
    }
    for holder in holders {
        while offer(ctx, holder, i64::MAX) > 0 {
            sell_out(ctx, n);
        }
    }
    drain(ctx, n);
}

/// The test's own account buys every lot of the nation and its crown and takes the coins back. They
/// are lent for the sale, so neither the price of the metal nor the people's cash decides it.
fn sell_out(ctx: &mut SimContext, n: usize) {
    let own = own_account_in(&ctx.world, n);
    let mut lent = 0;
    let market = {
        let nodes = ctx.services.get::<NodeTable>();
        let capital = ctx.services.get::<NodeBanks>().nation_node(nodes, n as i32);
        nodes.core[capital as usize] as usize
    };
    for seller in [
        Account::BankReserve(n as i32),
        Account::CrownPurse(n as i32),
    ] {
        for item in ctx.world.get::<Treasure>().items.clone() {
            let markets = ctx.world.get::<MarketStore>();
            let Some(cell) = markets.try_find_cell(market, item) else {
                continue;
            };
            let (units, price) = (markets.owned_by(cell, seller), markets.price[cell]);
            if units == 0 {
                continue;
            }
            let due = i64::from(units) * i64::from(price);
            lend(&mut ctx.world, n, due);
            lent += due;
            let bought = buy_open_lots(&mut ctx.world, cell, own, Some(seller), units);
            assert_eq!(bought, i64::from(units));
            let (metal, mils) = metal_content(&ctx.world, item).expect("treasure");
            ctx.world.get_mut::<MetalFlows>().other_out[metal] += bought * mils;
        }
    }
    settle_sovereign_sales(ctx);
    drain(ctx, n);
    let home = Account::Households(capital_home(&ctx.world, n));
    let back = transfer(&mut ctx.world, home, own, lent, TransferKind::Transfer);
    assert_eq!(back, lent);
    lend(&mut ctx.world, n, -lent);
}

/// Coins from outside the world for the test's own account; with a minus it gives them back.
fn lend(world: &mut WorldState, n: usize, coins: i64) {
    let continent = world.get::<PurseState>().continent_of(n) as usize;
    world.get_mut::<PlayerState>().coins[continent] += coins;
    add_supply(world, continent, coins);
}

fn capital_home(world: &WorldState, n: usize) -> i32 {
    world.get::<PurseState>().nation_nodes[n][0]
}

/// The wallet's and the purse's coins go back to the capital's households.
fn drain(ctx: &mut SimContext, n: usize) {
    let home = capital_home(&ctx.world, n);
    let wallet = ctx.world.get::<BankState>().reserve[n].max(0);
    let purse = ctx.world.get::<Fiscal>().crown[n];
    for (from, coins) in [
        (Account::BankReserve(n as i32), wallet),
        (Account::CrownPurse(n as i32), purse),
    ] {
        let to = Account::Households(home);
        let moved = transfer(&mut ctx.world, from, to, coins, TransferKind::Transfer);
        assert_eq!(moved, coins);
    }
}

/// Leaves the nation with a debt and the expected tax that makes its service `ratio` of the pledge.
fn owe(ctx: &mut SimContext, n: usize, ratio: i64) {
    if state_debt(&ctx.world, n as i32) == 0 {
        let bonds = ctx.world.get_mut::<BondTable>();
        bonds.push_holding(!(n as i32), BOND_PLAYER_HOLDER, FACE);
    }
    let config = &ctx.services.database.config;
    let pledge = config.fiscal.pledge_permille;
    let due = state_service_due(&ctx.world, config, n as i32, &[]);
    assert!(due > 0);
    let guess = due * 1_000_000 / (ratio * pledge);
    let expected = (guess - 20..=guess + 20).find(|&e| debt_ratio(due, e, pledge) == ratio);
    let expected = expected.expect("an expectation with this ratio");
    ctx.world.get_mut::<Fiscal>().expected[n] = expected;
}
