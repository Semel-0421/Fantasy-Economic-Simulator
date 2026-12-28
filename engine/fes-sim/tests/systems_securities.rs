//! Ventures, asset markets, finance records and short sales against the C# unit tests
//! (`VentureTests`, `AssetMarketTests`, `RentTests`, `FinanceTests`, `ShortTests`). Commands are not
//! ported yet, so holdings are set as the commands' `Apply` leaves them, and the systems run alone,
//! one turn per run, unless a test says otherwise.
use crate::common;

use common::build_sample;
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, WorldLevel};
use fes_sim::agents::asset_markets::{AssetMarketKind, MarketBurst, MarketHeated, BUST, HEATED};
use fes_sim::agents::asset_prices::{
    land_price, share_fundamental, share_price, venture_price, Refs,
};
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::finance::event_kind::{CREDIT_CRUNCH, NONE, RATE_SPIKE};
use fes_sim::agents::finance::reserve_ratio;
use fes_sim::agents::finance_system::{
    loan_rate, FinancialEventEnded, FinancialEventStarted, StatisticsPublished,
};
use fes_sim::agents::groups::is_bank;
use fes_sim::agents::private_banks::fund::{subscribe, FundTable};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::securities::{
    AssetMarkets, ShareTable, ShortLicences, ShortTable, VentureTable,
};
use fes_sim::agents::shorts::{short_price, ShortCalled, ShortSystem, ShortsCovered};
use fes_sim::agents::ventures::{venture_fundamental, VentureSystem};
use fes_sim::agents::{
    AgentTable, BankState, FacilityTable, FinanceState, GroupTable, LandState, LoanTable,
    MoneyTotals, NpcLoanTable, PlayerState,
};
use fes_sim::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketStore};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{SimEvent, Simulation, System};
use std::sync::Arc;

const WEEKS_PER_YEAR: i32 = 52;
const WEEKS_PER_QUARTER: i32 = 13;

fn refs(sim: &Simulation) -> Refs<'_> {
    let services = &sim.context().services;
    Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    }
}

fn of<E: Clone + 'static>(events: &[Arc<dyn SimEvent>]) -> Vec<E> {
    events
        .iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<E>().cloned())
        .collect()
}

fn step(sim: &mut Simulation) -> Vec<Arc<dyn SimEvent>> {
    sim.step().expect("step");
    sim.context().events.turn_log().to_vec()
}

fn markets(sim: &mut Simulation) -> &mut AssetMarkets {
    sim.context_mut().world.get_mut::<AssetMarkets>()
}

/// C# `HoldUntilQuarterEnd`: advances until a quarter has closed with the market's premium held
/// at `premium` the turn before; returns the events.
fn hold_until_quarter_end(sim: &mut Simulation, m: usize, premium: Fx) -> Vec<Arc<dyn SimEvent>> {
    let published = sim.world().get::<AssetMarkets>().published_premium[m];
    let mut events = Vec::new();
    for _ in 0..=13 {
        markets(sim).premium[m] = premium.raw();
        events.extend(step(sim));
        if sim.world().get::<AssetMarkets>().published_premium[m] != published {
            break;
        }
    }
    events
}

/// The stock market of a nation's continent (DEC-152).
fn stock_of_nation(sim: &Simulation, nation: usize) -> usize {
    let markets = sim.world().get::<AssetMarkets>();
    markets.stock(markets.nation_continent[nation])
}

fn nation_of(sim: &Simulation, node: i32) -> i32 {
    let r = refs(sim);
    r.banks.nation_of(r.nodes, node)
}

/// C# `RentTests.PopulatedNode`.
fn populated_node(sim: &Simulation) -> usize {
    let population = &sim.world().get::<HouseholdState>().population;
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<AssetMarkets>();
    (0..population.len())
        .find(|&n| {
            nation_of(sim, n as i32) >= 0 && population[n] > 0 && markets.households(nodes, n) == n
        })
        .expect("a populated node")
}

fn ventures(sim: &Simulation) -> &VentureTable {
    sim.world().get::<VentureTable>()
}

fn venture_nation(sim: &Simulation, v: usize) -> i32 {
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    services
        .get::<NodeBanks>()
        .nation_of(nodes, ventures(sim).port[v])
}

#[test]
fn ventures_are_founded_at_ports_with_a_route_across_the_sea() {
    let sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>();
    let table = ventures(&sim);
    assert!(table.count() > 0);
    for v in 0..table.count() {
        let port = table.port[v] as usize;
        assert_eq!(table.continent[v], nodes.continent[port]);
        assert_ne!(
            nodes.continent[port],
            nodes.continent[table.far[v] as usize]
        );
        assert!(venture_nation(&sim, v) >= 0);
    }
}

fn clear_offers(markets: &mut MarketStore) {
    for at in 0..markets.cell_count() {
        for lot in markets.quote_owned(at, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(at, lot.owner, lot.units);
        }
    }
}

fn venture_markets(sim: &Simulation, port: i32, far: i32) -> (usize, usize) {
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let mut market = far as usize;
    while markets.market_cell_count[market] == 0 {
        market = nodes.parent[market] as usize;
    }
    let start = markets.market_cell_start[market] as usize;
    (start..start + markets.market_cell_count[market] as usize)
        .find_map(|cell| {
            let good = markets.cell_good[cell];
            fes_sim::agents::production::lines::find_nearest_market(nodes, markets, port, good)
                .map(|(_, home_cell)| (cell, home_cell))
        })
        .unwrap()
}

fn market_of_cell(markets: &MarketStore, cell: usize) -> usize {
    (0..markets.market_count())
        .find(|&node| {
            let start = markets.market_cell_start[node] as usize;
            (start..start + markets.market_cell_count[node] as usize).contains(&cell)
        })
        .unwrap()
}

fn assert_outfit_sailed(
    sim: &Simulation,
    cell: usize,
    seller: Account,
    (home, foreign): (usize, usize),
    home_reserve: i64,
) {
    let seller_node = seller.node(sim.world()) as usize;
    let w = sim.world();
    let table = ventures(sim);
    assert_eq!(
        (table.units[0], table.stake[0], table.cash[0]),
        (4, 2_100, 7_900)
    );
    let markets = w.get::<MarketStore>();
    let loading_market = market_of_cell(markets, cell);
    assert_eq!(table.cargo_source[0], loading_market as i32 + 1);
    assert!(w
        .venture_freight
        .quarter(1, 1)
        .unwrap()
        .delivered
        .is_empty());
    assert_eq!(markets.stock[cell], 90);
    assert_eq!(markets.owned_by(cell, seller), 6);
    assert_eq!(w.get::<HouseholdCash>().cash[seller_node], 4_000);
    let reserve = &w.get::<BankState>().international_reserve;
    assert_eq!(
        (reserve[home], reserve[foreign]),
        (home_reserve + 2_100, 500)
    );
    let goods = w.journal.goods().last().unwrap();
    assert_eq!(
        (goods.seller, goods.buyer, goods.qty, goods.value),
        (seller, Account::Venture(0), 4, 4_000)
    );
    let flow = w.journal.foreign_flows().last().unwrap();
    assert_eq!(
        (flow.origin, flow.destination),
        (home as i32, foreign as i32)
    );
    assert_eq!((flow.paid.len(), flow.received.len()), (1, 1));
}

#[test]
fn venture_outfit_requires_funded_coins_and_title_at_the_far_port() {
    let mut sim = build_sample(&["venture.capital,10000", "bank.exchange_fee_permille,50"]);
    let table = ventures(&sim);
    let (port, far, home) = (table.port[0], table.far[0], table.continent[0] as usize);
    let nodes = sim.context().services.get::<NodeTable>();
    let foreign = nodes.continent[far as usize] as usize;
    let (cell, home_cell) = venture_markets(&sim, port, far);
    let seller = Account::Households(Account::Households(far).node(sim.world()));
    let w = &mut sim.context_mut().world;
    let table = w.get_mut::<VentureTable>();
    table.sail_until[1..].fill(i32::MAX);
    table.cash[0] = 10_000;
    let markets = w.get_mut::<MarketStore>();
    clear_offers(markets);
    markets.stock.fill(0);
    markets.stock[cell] = 90;
    markets.price[cell] = 1_000;
    markets.price[home_cell] = 10_000;
    let rates = &mut w.get_mut::<CurrencyState>().exchange_rate;
    rates[home] = Fx::from_int(2);
    rates[foreign] = Fx::ONE;
    w.get_mut::<BankState>().international_reserve[foreign] = 4_500;
    let home_reserve = w.get::<BankState>().international_reserve[home];
    w.get_mut::<HouseholdCash>().cash.fill(0);
    let run = |sim: &mut Simulation| VentureSystem.execute(sim.context_mut()).unwrap();
    run(&mut sim);
    assert_eq!(ventures(&sim).sail_until[0], -1, "anonymous stock");

    let w = &mut sim.context_mut().world;
    assert!(w.get_mut::<MarketStore>().consign_owned(cell, seller, 10));
    w.get_mut::<VentureTable>().cash[0] = 0;
    run(&mut sim);
    assert_eq!(ventures(&sim).sail_until[0], -1, "no venture capital");
    let w = &mut sim.context_mut().world;
    w.get_mut::<VentureTable>().cash[0] = 10_000;
    w.get_mut::<BankState>().international_reserve[foreign] = 900;
    run(&mut sim);
    assert_eq!(
        ventures(&sim).sail_until[0],
        -1,
        "under one unit of FX reserves"
    );
    assert_eq!(sim.world().get::<MarketStore>().owned_by(cell, seller), 10);
    sim.context_mut()
        .world
        .get_mut::<BankState>()
        .international_reserve[foreign] = 4_500;
    run(&mut sim);
    assert_outfit_sailed(&sim, cell, seller, (home, foreign), home_reserve);
}

#[test]
#[ignore = "long gate: runs up to three years"]
fn a_venture_raises_its_capital_sails_and_comes_home() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 * WEEKS_PER_YEAR {
        sim.step().expect("step");
        if ventures(&sim).at_sea(0, sim.context().turn()) {
            break;
        }
    }
    let table = ventures(&sim);
    let arrival = table.sail_until[0];
    assert!(arrival > sim.context().turn(), "it fitted out a voyage");
    let cargo = table.units[0];
    assert!(cargo > 0);
    while sim.context().turn() <= arrival {
        sim.step().expect("step");
    }
    let table = ventures(&sim);
    assert!(!table.at_sea(0, sim.context().turn()));
    if table.voyages[0] == 0 {
        assert_eq!(table.sail_until[0], arrival);
        assert!(
            (1..=cargo).contains(&table.units[0]),
            "unsold cargo is still owned in port"
        );
    } else {
        assert_eq!(table.units[0], 0, "the first voyage is closed");
    }
}

#[test]
#[ignore = "long gate: runs up to two years"]
fn a_wrecked_venture_comes_home_with_nothing_and_pays_nothing() {
    let mut sim = build_sample(&["venture.loss_permille,1000"]);
    while ventures(&sim).sail_until[0] < 0 {
        assert!(sim.context().turn() < 2 * WEEKS_PER_YEAR, "it never sailed");
        sim.step().expect("step");
    }
    assert_eq!(ventures(&sim).lost[0], 1);
    let nation = venture_nation(&sim, 0) as usize;
    let deposit = sim.world().get::<BankState>().player_deposit[nation];
    for _ in 0..WEEKS_PER_YEAR {
        sim.step().expect("step");
        if ventures(&sim).voyages[0] > 0 {
            break;
        }
    }
    let table = ventures(&sim);
    assert_eq!((table.voyages[0], table.wrecks[0]), (1, 1));
    assert!(table.profit_year[0] < 0, "the stake was lost");
    assert_eq!(
        sim.world().get::<BankState>().player_deposit[nation],
        deposit
    );
}

#[test]
fn a_share_is_the_ventures_value_over_its_shares_times_the_exchange_premium() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let world = &mut sim.context_mut().world;
    let table = world.get_mut::<VentureTable>();
    table.cash[0] = 10_000;
    table.stake[0] = 4_000;
    table.profit_year[0] = 3_000;
    let continent = table.continent[0];
    let fundamental = (10_000 + 4_000 + i64::from(config.venture_value_years) * 3_000)
        / i64::from(config.venture_shares);
    assert_eq!(venture_fundamental(world, &config, 0), fundamental);
    let markets = world.get_mut::<AssetMarkets>();
    let m = markets.stock(continent);
    markets.premium[m] = Fx::from_int(3).raw();
    assert_eq!(venture_price(world, &config, 0), 3 * fundamental);
}

#[test]
fn a_share_price_is_its_fundamental_times_the_exchange_premium() {
    let mut sim = build_sample(&[]);
    let f = {
        let facilities = sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .find(|&f| {
                facilities.owner[f] == OWNER_NPC
                    && facilities.group[f] >= 0
                    && nation_of(&sim, facilities.node[f]) >= 0
            })
            .expect("a group facility")
    };
    let nation = nation_of(&sim, sim.world().get::<FacilityTable>().node[f]) as usize;
    let fundamental = share_fundamental(sim.world(), refs(&sim), f);
    assert_eq!(share_price(sim.world(), refs(&sim), f), fundamental);
    let m = stock_of_nation(&sim, nation);
    markets(&mut sim).premium[m] = Fx::from_int(2).raw();
    assert_eq!(share_price(sim.world(), refs(&sim), f), 2 * fundamental);
}

#[test]
fn a_land_price_is_its_fundamental_times_the_property_premium() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let n = (0..sim.world().get::<LandState>().plots.len())
        .find(|&n| nation_of(&sim, n as i32) >= 0)
        .expect("a node in a nation");
    let (m, fundamental) = {
        let nodes = sim.context().services.get::<NodeTable>();
        let land = sim.world().get::<LandState>();
        let households = sim.world().get::<HouseholdState>();
        let m = sim.world().get::<AssetMarkets>().property(nodes, n);
        (m, land.fundamental(nodes, households, &config, n))
    };
    markets(&mut sim).premium[m] = Fx::from_permille(1500).raw();
    let nodes = sim.context().services.get::<NodeTable>();
    assert_eq!(
        land_price(sim.world(), nodes, &config, n),
        Fx::from_permille(1500).mul_int(fundamental)
    );
}

#[test]
fn a_market_heats_above_the_first_line() {
    let mut sim = build_sample(&[]);
    let events = hold_until_quarter_end(&mut sim, 0, Fx::from_permille(1800));
    let heated = of::<MarketHeated>(&events);
    assert_eq!(heated.len(), 1);
    assert_eq!(heated[0].kind, AssetMarketKind::Stock);
    assert!(of::<MarketBurst>(&events).is_empty());
    assert_eq!(sim.world().get::<AssetMarkets>().phase[0], HEATED);
}

#[test]
fn the_players_plots_earn_rent_from_the_households() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let n = populated_node(&sim);
    let nation = nation_of(&sim, n as i32);
    let deposit = common::banks::player_deposits(&sim, nation);
    let world = &mut sim.context_mut().world;
    // Pre-cut population keeps three plots' weekly rent above the integer coin floor. Kept in
    // living-start Task 8: at the shipped (cut) population the rent still rounds to 0 coins.
    world.get_mut::<HouseholdState>().population[n] *= 28;
    world.get_mut::<LandState>().player_plots[n] = 3;
    let year = world
        .get::<LandState>()
        .year_rent(world.get::<HouseholdState>(), &config, n);
    let week = 3 * year / 52;
    assert!(week > 0);
    sim.step().expect("step");
    let now = common::banks::player_deposits(&sim, nation);
    assert!((now - (deposit + week)).abs() <= 2, "{now}");
}

/// New coins of a saver of `nation` in each of its funds.
fn fill_funds(sim: &mut Simulation, nation: i32, coins: i64) {
    let saver = {
        let population = &sim.world().get::<HouseholdState>().population;
        let of_nation = |&n: &usize| population[n] > 0 && nation_of(sim, n as i32) == nation;
        (0..population.len()).find(of_nation).expect("a saver")
    };
    let continent = sim.world().get::<AssetMarkets>().nation_continent[nation as usize];
    let world = &mut sim.context_mut().world;
    for bank in world.get::<PrivateBanks>().of_nation(nation) {
        world.get_mut::<HouseholdCash>().cash[saver] += coins;
        common::credibility::add_supply(world, continent as usize, coins);
        let fund = world.get::<FundTable>().of_bank(bank).expect("a fund");
        subscribe(world, fund, Account::Households(saver as i32), coins);
    }
}

/// The funds get their coins in the quarter's last week: the continent's venture takes its capital
/// first, and facilities short of cash issue new shares all quarter.
#[test]
fn on_a_dear_exchange_groups_list_their_shares() {
    let mut sim = build_sample(&[]);
    advance_to(&mut sim, WEEKS_PER_QUARTER - 1);
    let capital = sim.context().services.database.config.venture_capital;
    fill_funds(&mut sim, 0, capital);
    let outside = |sim: &Simulation| -> i32 {
        let shares = sim.world().get::<ShareTable>();
        let facilities = sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .filter(|&f| {
                let nation = nation_of(sim, facilities.node[f]);
                nation >= 0 && stock_of_nation(sim, nation as usize) == 0
            })
            .map(|f| shares.outside(f as i32))
            .sum()
    };
    let before = outside(&sim);
    hold_until_quarter_end(&mut sim, 0, Fx::from_permille(1600));
    assert_eq!(sim.turn(), WEEKS_PER_QUARTER);
    assert!(outside(&sim) > before);
    let sellers = common::fiscal::turn_records(&sim);
    let own_shares =
        |r: &Record| r.kind == TransferKind::ShareIssue && matches!(r.payee, Account::Group(_));
    assert!(sellers.iter().any(own_shares), "the groups sold them");
}

/// C# `AFall_CallsTheHouseholdsMargin`, on land (no shares are listed before credit is ported):
/// a market all but worthless calls its debt down to the loan-to-value.
#[test]
fn a_fall_calls_the_households_margin() {
    let mut sim = build_sample(&[]);
    let n = populated_node(&sim);
    let nation = nation_of(&sim, n as i32) as usize;
    let (book, m) = {
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = sim.world().get::<AssetMarkets>();
        (markets.land_book(nodes, n), markets.property(nodes, n))
    };
    let debt = 1_000_000;
    markets(&mut sim).debt[book] = debt;
    markets(&mut sim).debt_by_bank[book] = [debt, 0];
    markets(&mut sim).premium[m] = 1;
    let written_off = sim.world().get::<AssetMarkets>().written_off[nation];
    sim.step().expect("step");
    let markets = sim.world().get::<AssetMarkets>();
    assert!(markets.debt[book] < debt / 2, "{}", markets.debt[book]);
    assert!(markets.written_off[nation] >= written_off);
}

const CITY: &str = "aur_n1_r1_c1";
/// C# `FinanceTests.BuildCalm`.
const CALM: &[&str] = &["road.upkeep,0", "finance.event_chance_permille,0"];

fn city(sim: &Simulation) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    nodes.try_find(CITY).expect(CITY).0
}

fn advance_to(sim: &mut Simulation, turn: i32) -> Vec<Arc<dyn SimEvent>> {
    let mut events = Vec::new();
    while sim.context().turn() < turn {
        events = step(sim);
    }
    events
}

fn city_facility(sim: &Simulation) -> usize {
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .find(|&f| facilities.node[f] == city(sim))
        .expect("a facility in the city")
}

fn recompute(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let mut totals = MoneyTotals::new(0, 0);
    std::mem::swap(&mut totals, ctx.services.get_mut::<MoneyTotals>());
    let nodes = ctx.services.get::<NodeTable>();
    totals.recompute(&ctx.world, nodes, ctx.services.get::<NodeBanks>());
    *ctx.services.get_mut::<MoneyTotals>() = totals;
}

/// Positive cash of every holder standing in `nation`, plus the player's `player` coins.
fn nation_cash(sim: &Simulation, nation: i32, player: i64) -> i64 {
    let in_nation = |node: i32| nation_of(sim, node) == nation;
    let world = sim.world();
    let facilities = world.get::<FacilityTable>();
    let agents = world.get::<AgentTable>();
    let groups = world.get::<GroupTable>();
    let households = world.get::<HouseholdCash>();
    let nodes = sim.context().services.get::<NodeTable>();
    let facility_cash: i64 = (0..facilities.count())
        .filter(|&f| in_nation(facilities.node[f]))
        .map(|f| facilities.cash[f].max(0))
        .sum();
    let agent_cash: i64 = (0..agents.count())
        .filter(|&a| in_nation(agents.node[a]))
        .map(|a| agents.cash[a].max(0))
        .sum();
    let group_cash: i64 = (0..groups.count())
        .filter(|&g| in_nation(groups.node[g]) && !is_bank(groups.kind[g]))
        .map(|g| groups.cash[g].max(0))
        .sum();
    let household_cash: i64 = (0..nodes.count())
        .filter(|&node| in_nation(node as i32))
        .map(|node| households.cash[node].max(0))
        .sum();
    let nobles = world.get::<fes_sim::agents::NobleState>();
    let noble_cash: i64 = (0..nodes.count())
        .filter(|&node| in_nation(node as i32))
        .map(|node| nobles.cash[node].max(0))
        .sum();
    let ventures = world.get::<fes_sim::agents::VentureTable>();
    let venture_cash: i64 = (0..ventures.count())
        .filter(|&v| in_nation(ventures.port[v]))
        .map(|v| ventures.cash[v].max(0))
        .sum();
    let escrow: i64 = world
        .get::<fes_sim::agents::RequestBoard>()
        .escrow_by_node()
        .filter(|&(node, _)| in_nation(node))
        .map(|(_, coins)| coins)
        .sum();
    player
        + facility_cash
        + agent_cash
        + group_cash
        + household_cash
        + noble_cash
        + venture_cash
        + escrow
}

#[test]
fn money_totals_count_cash_where_it_is_and_deposits_only_once() {
    let mut sim = build_sample(CALM);
    let at = city(&sim);
    let n = nation_of(&sim, at) as usize;
    let continent = sim.context().services.get::<NodeTable>().continent[at as usize] as usize;
    {
        let player = sim.context_mut().world.get_mut::<PlayerState>();
        player.coins.fill(0);
        player.node = at;
        player.coins[continent] = 1_000;
    }
    recompute(&mut sim);
    let cash = nation_cash(&sim, n as i32, 1_000);
    let totals = sim.context().services.get::<MoneyTotals>();
    assert_eq!(totals.nation_cash[n], cash);
    let total = totals.nation_total(n);
    let own_money = |sim: &Simulation| {
        let private = sim.world().get::<PrivateBanks>().of_nation(n as i32);
        let capital = private.map(|b| sim.world().get::<GroupTable>().cash[b as usize]);
        let fiscal = sim.world().get::<fes_sim::economy::fiscal::Fiscal>();
        sim.world().get::<BankState>().reserve[n]
            + fiscal.fund[n]
            + fiscal.crown[n]
            + capital.iter().sum::<i64>()
    };
    assert_eq!(total, cash + own_money(&sim));

    // A deposit moves coins from cash into custody.
    fes_sim::Command::apply(
        &fes_sim::commands::bank::BankTransfer { amount: 400 },
        sim.context_mut(),
    );
    recompute(&mut sim);
    let totals = sim.context().services.get::<MoneyTotals>();
    let bank = sim.world().get::<BankState>();
    assert_eq!(totals.nation_deposits[n], 400);
    assert_eq!(totals.nation_reserve[n], own_money(&sim));
    assert_eq!(totals.nation_total(n), total);
    let r = refs(&sim);
    let mut expected = bank.international_reserve[continent] + totals.continent_loose[continent];
    for k in 0..bank.reserve.len() {
        let node = r.banks.nation_node(r.nodes, k as i32);
        if r.nodes.continent[node as usize] == continent as i32 {
            expected += totals.nation_total(k);
        }
    }
    assert_eq!(totals.continent_total[continent], expected);
}

#[test]
#[ignore = "long gate: runs years until history is full"]
fn records_are_taken_each_quarter_and_statistics_published_each_year() {
    let mut sim = build_sample(CALM);
    let n = nation_of(&sim, city(&sim)) as usize;
    advance_to(&mut sim, WEEKS_PER_YEAR);
    let finance = sim.world().get::<FinanceState>();
    let turns: Vec<i32> = finance.records.iter().map(|r| r.turn).collect();
    assert_eq!(turns, [12, 25, 38, 51]);
    assert_eq!(finance.published_year, -1);

    let events = step(&mut sim); // turn 52, the new year
    let finance = sim.world().get::<FinanceState>();
    assert_eq!(finance.published_year, 0);
    assert_eq!(of::<StatisticsPublished>(&events).len(), 1);
    let last = finance.latest().expect("a record");
    assert_eq!(finance.published_nation_total[n], last.nation_total[n]);
    assert_eq!(
        finance.published_reserve_ratio[n],
        last.reserve_ratio(n).raw()
    );
    let index = Fx::from_raw(last.price_index[0]);
    assert_eq!(finance.published_inflation[0], (index - Fx::ONE).raw());

    let kept = sim
        .context()
        .services
        .database
        .config
        .finance_history_quarters;
    advance_to(&mut sim, (kept / 4 + 1) * WEEKS_PER_YEAR);
    assert_eq!(
        sim.world().get::<FinanceState>().records.len(),
        kept as usize
    );
}

#[test]
fn loan_rate_rises_as_the_reserve_is_lent_out() {
    let sim = build_sample(&[]);
    let config = &sim.context().services.database.config;
    let target = config.target_reserve_ratio;
    let base = config.loan_interest_per_year;
    assert_eq!(loan_rate(config, Fx::ONE, NONE), base);
    assert_eq!(loan_rate(config, target, NONE), base);
    let half = Fx::from_raw(target.raw() / 2);
    assert_eq!(loan_rate(config, half, NONE), base * Fx::from_int(2));
    let most = base * config.max_loan_rate_multiplier;
    assert_eq!(loan_rate(config, Fx::ZERO, NONE), most);
    let spiked = base * config.rate_spike_multiplier;
    assert_eq!(loan_rate(config, Fx::ONE, RATE_SPIKE), spiked);
    // DEC-134: a crunch lifts rates too (C# `RentTests.ACrunch_LiftsLoanRates`).
    assert_eq!(loan_rate(config, Fx::ONE, CREDIT_CRUNCH), spiked);
    assert_eq!(reserve_ratio(0, 0), Fx::ONE);
    assert_eq!(reserve_ratio(100, 300), Fx::from_permille(250));
}

#[test]
fn a_bank_that_lent_most_charges_more_from_the_next_quarter() {
    let mut sim = build_sample(&[
        "road.upkeep,0",
        "finance.event_chance_permille,0",
        "bank.npc_max_reserve_share_permille,0",
    ]);
    let n = nation_of(&sim, city(&sim)) as usize;
    let f = city_facility(&sim) as i32;
    let world = &mut sim.context_mut().world;
    let reserve = world.get::<BankState>().reserve[n];
    world
        .get_mut::<NpcLoanTable>()
        .add(f, n as i32, 3 * reserve, 1);
    let config = sim.context().services.database.config.clone();
    let base = config.loan_interest_per_year.raw();
    assert_eq!(sim.world().get::<FinanceState>().loan_rate[n], base);
    advance_to(&mut sim, 13);
    let finance = sim.world().get::<FinanceState>();
    let ratio = finance.latest().expect("a record").reserve_ratio(n);
    assert!(ratio < config.target_reserve_ratio);
    assert_eq!(finance.loan_rate[n], loan_rate(&config, ratio, NONE).raw());
    assert!(finance.loan_rate[n] > base);
}

/// The sample data draws no random events (`finance.event_chance_permille = 0`); this covers the
/// dead branch: every nation draws an event at the first quarter's end, of the kind the stream
/// gives, and events end once the quarter has passed and reserves are fine.
#[test]
fn financial_events_start_at_random_and_end_once_reserves_recover() {
    let mut sim = build_sample(&[
        "road.upkeep,0",
        "finance.event_chance_permille,1000",
        "bank.npc_max_reserve_share_permille,0",
    ]);
    let nations = sim.world().get::<FinanceState>().nation_count;
    let config = sim.context().services.database.config.clone();
    let seed = sim.context().seed();
    let events = advance_to(&mut sim, 13);
    let started = of::<FinancialEventStarted>(&events);
    assert_eq!(started.len(), nations);
    let stream = det_hash::of("agents.finance.events");
    let finance = sim.world().get::<FinanceState>();
    for (k, e) in started.iter().enumerate() {
        // Hand-computed from the stream: the chance roll, then the kind.
        let mut rng = DetRandom::for_key(seed, 12, stream, k as i32, 0);
        assert!(rng.chance_permille(1000));
        let kind = [CREDIT_CRUNCH, RATE_SPIKE][rng.next_int(2) as usize];
        assert_eq!(e.kind, kind, "nation {k}");
        assert_eq!(finance.event_of(k), kind);
        assert_eq!(finance.event_start[k], 12);
        let lifted = kind == RATE_SPIKE || (kind == CREDIT_CRUNCH && config.crunch_lifts_rates);
        let rate = if lifted {
            config.loan_interest_per_year * config.rate_spike_multiplier
        } else {
            config.loan_interest_per_year
        };
        assert_eq!(finance.loan_rate[k], rate.raw());
    }

    // One nation's bank has lent nearly everything, so its event outlasts the quarter.
    let n = nation_of(&sim, city(&sim)) as usize;
    let f = city_facility(&sim);
    let world = &mut sim.context_mut().world;
    let reserve = world.get::<BankState>().reserve[n];
    world
        .get_mut::<NpcLoanTable>()
        .add(f as i32, n as i32, 100 * reserve, 1);
    world.get_mut::<FacilityTable>().cash[f] = 1_000_000; // keeps paying, so no default
    let events = advance_to(&mut sim, 26);
    let ended = of::<FinancialEventEnded>(&events);
    let city_nation = {
        let nodes = sim.context().services.get::<NodeTable>();
        nodes.ancestor_at(city(&sim), WorldLevel::Nation)
    };
    assert_eq!(ended.len(), nations - 1);
    assert!(ended.iter().all(|e| e.nation != city_nation));
    assert_ne!(sim.world().get::<FinanceState>().event_of(n), NONE);
}

/// C# `AMarket_BurstsAboveTheSecondLine_AndItsNationsCreditStops`, on nation 0's continent.
#[test]
fn a_market_bursts_above_the_second_line_and_its_nations_credit_stops() {
    let mut sim = build_sample(&[]);
    let m = stock_of_nation(&sim, 0);
    let events = hold_until_quarter_end(&mut sim, m, Fx::from_int(3));
    let burst = of::<MarketBurst>(&events);
    assert_eq!(burst.len(), 1);
    let (nation_node, continent_node) = {
        let r = refs(&sim);
        (
            r.banks.nation_node(r.nodes, 0),
            r.nodes.level_start(WorldLevel::Continent) + m as i32,
        )
    };
    assert_eq!(burst[0].node, continent_node);
    let markets = sim.world().get::<AssetMarkets>();
    assert_eq!(markets.phase[m], BUST);
    assert!(
        markets.premium[m] < Fx::from_int(3).raw(),
        "the price falls at once"
    );
    assert!(markets.expectation[m] < 0, "and buyers expect it to fall");
    let started = of::<FinancialEventStarted>(&events);
    let crunch = started.iter().find(|e| e.nation == nation_node);
    assert_eq!(crunch.expect("an event").kind, CREDIT_CRUNCH);
    assert_eq!(sim.world().get::<FinanceState>().event_of(0), CREDIT_CRUNCH);
}

/// C# `ABurst_OnAPropertyMarket_StopsItsNationsCredit`.
#[test]
fn a_burst_on_a_property_market_stops_its_nations_credit() {
    let mut sim = build_sample(&[]);
    let (n, m) = {
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = sim.world().get::<AssetMarkets>();
        let n = (0..sim.world().get::<LandState>().plots.len())
            .find(|&x| nation_of(&sim, x as i32) >= 0 && markets.households(nodes, x) == x)
            .expect("a node");
        (n, markets.property(nodes, n))
    };
    let events = hold_until_quarter_end(&mut sim, m, Fx::from_int(3));
    let burst = of::<MarketBurst>(&events);
    assert_eq!(burst.len(), 1);
    assert_eq!(burst[0].kind, AssetMarketKind::Property);
    let nation = nation_of(&sim, n as i32) as usize;
    let event = sim.world().get::<FinanceState>().event_of(nation);
    assert_eq!(event, CREDIT_CRUNCH);
}

/// C# `VentureTests.AContinentalBurst_StopsCreditInEveryNationOfTheContinent`, on the one stock
/// market of the continent (DEC-152): the unsaved `AssetMarkets.burst_nation`, written by
/// asset_markets at the quarter's end, read by finance.
#[test]
fn a_continental_burst_stops_credit_in_every_nation_of_the_continent() {
    let mut sim = build_sample(&[]);
    let continent = ventures(&sim).continent[0];
    let m = sim.world().get::<AssetMarkets>().stock(continent);
    let events = hold_until_quarter_end(&mut sim, m, Fx::from_int(3));
    let burst = of::<MarketBurst>(&events);
    assert_eq!(burst.len(), 1);
    assert_eq!(burst[0].kind, AssetMarketKind::Stock);
    let r = refs(&sim);
    let finance = sim.world().get::<FinanceState>();
    let markets = sim.world().get::<AssetMarkets>();
    let mut on_continent = 0;
    for k in 0..finance.nation_count {
        let node = r.banks.nation_node(r.nodes, k as i32);
        let here = r.nodes.continent[node as usize] == continent;
        assert_eq!(markets.burst_nation[k], here, "nation {k}");
        if here {
            on_continent += 1;
            assert_eq!(finance.event_of(k), CREDIT_CRUNCH, "nation {k}");
        }
    }
    assert!(on_continent > 0);
}

/// One turn of `system` alone; returns the events it published.
fn run_alone(sim: &mut Simulation, system: &mut dyn System) -> Vec<Arc<dyn SimEvent>> {
    let ctx = sim.context_mut();
    let before = ctx.events.turn_log().len();
    system.execute(ctx).expect("system");
    ctx.dispatch_events().expect("events");
    let events = ctx.events.turn_log()[before..].to_vec();
    ctx.clock_mut().advance();
    events
}

/// A group's facility in a nation, and that nation.
fn group_facility(sim: &Simulation) -> (usize, usize) {
    let facilities = sim.world().get::<FacilityTable>();
    let db = &sim.context().services.database;
    let f = (0..facilities.count())
        .find(|&f| {
            facilities.owner[f] == OWNER_NPC
                // A workshop: a farm's share is worth too little for a week's fee to round above 0.
                && db.facilities[facilities.def_index[f] as usize].tier != fes_core::IndustryTier::Primary
                && facilities.group[f] >= 0
                && facilities.level[f] > 0
                && nation_of(sim, facilities.node[f]) >= 0
        })
        .expect("a group facility");
    (f, nation_of(sim, facilities.node[f]) as usize)
}

/// The private bank that holds the margin of the player's shorts in these tests.
fn margin_bank(sim: &Simulation, nation: usize) -> i32 {
    sim.world()
        .get::<fes_sim::agents::private_banks::PrivateBanks>()
        .of_nation(nation as i32)[0]
}

/// The player's demand deposit at the margin bank.
fn vault(sim: &Simulation, nation: usize) -> i64 {
    let account = fes_sim::stats::Account::BankVault(margin_bank(sim, nation));
    fes_sim::agents::private_banks::deposits::player_deposit_in(sim.world(), account)
}

/// `count` shares of `f` sold short, as `SellShort` leaves them, with `deposit` at the margin
/// bank (new coins of the player's, booked as issued).
fn sell_short(sim: &mut Simulation, f: usize, nation: usize, count: i32, deposit: i64) {
    use fes_sim::agents::private_banks::deposits::{deposit as pay_in, withdraw};
    let bank = margin_bank(sim, nation);
    let had = vault(sim, nation);
    let continent = sim.world().get::<AssetMarkets>().nation_continent[nation];
    let purse = fes_sim::stats::Account::Player(continent);
    let world = &mut sim.context_mut().world;
    let holder = fes_sim::agents::asset_prices::households_holder(nation as i32);
    world.get_mut::<ShareTable>().add(f as i32, holder, count);
    let seller = fes_sim::agents::asset_prices::PLAYER_HOLDER;
    world
        .get_mut::<ShortTable>()
        .add(seller, false, f as i32, bank, count);
    if deposit > had {
        world.get_mut::<PlayerState>().coins[continent as usize] += deposit - had;
        common::credibility::add_supply(world, continent as usize, deposit - had);
        pay_in(world, purse, bank, deposit - had);
    } else {
        withdraw(world, purse, bank, had - deposit);
    }
}

#[test]
fn with_no_shorts_the_calls_are_cleared() {
    let mut sim = build_sample(&[]);
    sim.context_mut()
        .world
        .get_mut::<ShortLicences>()
        .called_turn
        .fill(5);
    run_alone(&mut sim, &mut ShortSystem);
    let called = &sim.world().get::<ShortLicences>().called_turn;
    assert!(called.iter().all(|&t| t == -1));
}

/// C# `ShortTests.TheLender_IsPaidAFee_EachWeek`, with the system alone: exactly a week's fee
/// leaves the deposit, to the facility's group.
#[test]
fn the_lender_is_paid_a_fee_each_week() {
    let mut sim = build_sample(&[]);
    let (f, nation) = group_facility(&sim);
    sell_short(&mut sim, f, nation, 40, 100_000);
    let config = sim.context().services.database.config.clone();
    let price = short_price(sim.world(), refs(&sim), false, f as i32);
    let fee = config.short_fee.mul_int(40 * price) / 52;
    assert!(fee > 0);
    let group = sim.world().get::<FacilityTable>().group[f] as usize;
    let cash = sim.world().get::<GroupTable>().cash[group];
    let reserve = sim.world().get::<BankState>().reserve[nation];
    run_alone(&mut sim, &mut ShortSystem);
    assert_eq!(vault(&sim, nation), 100_000 - fee);
    assert_eq!(sim.world().get::<BankState>().reserve[nation], reserve);
    assert_eq!(sim.world().get::<GroupTable>().cash[group], cash + fee);
}

/// C# `ShortTests.ARisingPrice_CallsForMargin_ThenTheBankBuysBack`, with the system alone.
#[test]
fn a_rising_price_calls_for_margin_then_the_bank_buys_back() {
    let mut sim = build_sample(&[]);
    let (f, nation) = group_facility(&sim);
    sell_short(&mut sim, f, nation, 10, 1);
    sim.context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .fill(0);
    let weeks = sim.context().services.database.config.margin_call_weeks;
    let holder = fes_sim::agents::asset_prices::households_holder(nation as i32);
    let mut events = Vec::new();
    for _ in 0..=weeks + 1 {
        let m = stock_of_nation(&sim, nation);
        markets(&mut sim).premium[m] = Fx::from_int(4).raw();
        events.extend(run_alone(&mut sim, &mut ShortSystem));
    }
    assert_eq!(of::<ShortCalled>(&events).len(), 1);
    let covered = of::<ShortsCovered>(&events);
    assert_eq!(covered.len(), 1);
    assert!(
        covered[0].lent > 0,
        "the deposit fell short, and the bank lent the rest"
    );
    assert_eq!(sim.world().get::<ShortTable>().count(), 0);
    let loans = sim.world().get::<LoanTable>();
    assert_eq!(loans.count(), 1);
    assert_eq!(loans.balance[0], covered[0].lent);
    assert_eq!(
        loans.lender[0],
        fes_sim::agents::private_banks::lender::LenderId::bank(margin_bank(&sim, nation)).0,
        "the margin bank lent it"
    );
    let shares = sim.world().get::<ShareTable>();
    assert_eq!(
        shares.held(f as i32, holder),
        0,
        "the shares went back to the group"
    );
}

/// Buying back several shorts at one bank removes their rows by swap-back, last row first.
#[test]
fn a_call_buys_back_every_short_at_the_bank_by_swap_back() {
    let mut sim = build_sample(&[]);
    let (f, nation) = group_facility(&sim);
    let other = {
        let facilities = sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .find(|&g| {
                g != f
                    && facilities.owner[g] == OWNER_NPC
                    && facilities.group[g] >= 0
                    && nation_of(&sim, facilities.node[g]) == nation as i32
            })
            .expect("another facility in the nation")
    };
    sell_short(&mut sim, f, nation, 10, 1);
    sell_short(&mut sim, other, nation, 7, 1);
    let shorts = sim.world().get::<ShortTable>();
    assert_eq!(shorts.asset, [f as i32, other as i32]);
    let weeks = sim.context().services.database.config.margin_call_weeks;
    for _ in 0..=weeks + 1 {
        let m = stock_of_nation(&sim, nation);
        markets(&mut sim).premium[m] = Fx::from_int(4).raw();
        run_alone(&mut sim, &mut ShortSystem);
    }
    assert_eq!(sim.world().get::<ShortTable>().count(), 0);
}

/// A2 (rework 1): on a cheap exchange a group buys back only real shares of the households,
/// never those sold short.
#[test]
fn a_group_buys_back_only_real_shares() {
    let mut sim = build_sample(&[]);
    let (f, nation) = group_facility(&sim);
    let holder = fes_sim::agents::asset_prices::households_holder(nation as i32);
    let had = sim.world().get::<ShareTable>().held(f as i32, holder);
    // The households hold no real share of `f`, only the ten sold short.
    sim.context_mut()
        .world
        .get_mut::<ShareTable>()
        .add(f as i32, holder, -had);
    sell_short(&mut sim, f, nation, 10, 10_000_000);
    let group = sim.world().get::<FacilityTable>().group[f] as usize;
    let continent = sim.world().get::<AssetMarkets>().nation_continent[nation] as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<GroupTable>().cash[group] += 1_000_000_000;
    common::credibility::add_supply(world, continent, 1_000_000_000);
    let m = stock_of_nation(&sim, nation);
    hold_until_quarter_end(&mut sim, m, Fx::from_permille(500));
    let held = i64::from(sim.world().get::<ShareTable>().held(f as i32, holder));
    let shorted = sim.world().get::<ShortTable>().total_held(false, f as i32);
    assert!(held >= shorted, "held {held}, shorted {shorted}");
}
