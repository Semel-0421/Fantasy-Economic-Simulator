//! A funded dealer still needs demand left over after competing supply and a positive margin.
use crate::common;

use common::{assert_conserved, build_sample};
use fes_core::QualityGrade;
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::{CargoTable, GroupTable, PlayerState};
use fes_sim::commands::trade::SellGoods;
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore, PricingSystem};
use fes_sim::stats::{transfer, Account, PlayerSaleCost, TransferKind};
use fes_sim::testing::eras::set_base_price;
use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
use fes_sim::{Command, CommandResult, Simulation, System, WorldState};

#[track_caller]
fn fund(world: &mut WorldState, payer: Account, recipient: Account, amount: i64) {
    assert_eq!(
        transfer(world, payer, recipient, amount, TransferKind::Transfer),
        amount
    );
}

fn assert_declined(sim: &mut Simulation, sale: &SellGoods) {
    let saved = sim.save();
    let goods = sim.world().journal.goods().len();
    let payments = sim.world().journal.records().len();
    assert_ne!(sale.validate(sim.context()), CommandResult::Ok);
    sale.apply(sim.context_mut());
    assert_eq!(sim.save(), saved);
    assert_eq!(sim.world().journal.goods().len(), goods);
    assert_eq!(sim.world().journal.records().len(), payments);
}

fn apply_and_assert_one_unit_resale(
    sim: &mut Simulation,
    sale: &SellGoods,
    good: i32,
    currency: i32,
    cell: usize,
    dealer: Account,
    rival: Account,
) {
    let cash = sim.world().get::<PlayerState>().coins[currency as usize];
    let sale_index = sim.world().journal.goods().len();
    sale.apply(sim.context_mut());
    assert_eq!(
        sim.world().journal.player_sale_costs()[&sale_index],
        [PlayerSaleCost {
            units: 1,
            valuation: None,
        }]
    );
    assert_eq!(
        sim.world().get::<PlayerState>().coins[currency as usize] - cash,
        9_900
    );
    assert_eq!(
        sim.world()
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, good),
        1
    );
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(
        (
            markets.owned_by(cell, dealer),
            markets.owned_by(cell, rival)
        ),
        (1, 4)
    );
    assert_conserved(sim, "one unit of profitable, funded resale");
}

#[test]
fn voluntary_bids_require_funded_resale_demand_and_a_margin() {
    let mut sim = build_sample(&["markets.trader_spread_permille,250"]);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    let currency = nodes.continent[node as usize];
    let good = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap()
        .0;
    let sale = SellGoods { good, quantity: 2 };
    ctx.world.get_mut::<PlayerState>().node = node;
    let population = ctx.world.get_mut::<HouseholdState>();
    for n in 0..nodes.count() {
        if n != node as usize && nodes.is_ancestor_or_self(node, n as i32) {
            population.population[n] = 0;
        }
    }
    let dealer = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(node));
    let rival = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(node));
    let household = Account::Households(node);
    let cash_node = household.node(&ctx.world) as usize;
    let all_cash = ctx.world.get::<HouseholdCash>().cash[cash_node];
    assert!(all_cash >= 100_000);
    fund(&mut ctx.world, household, dealer, all_cash);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    markets.price[cell] = 10_000;
    markets.weekly_demand[cell] = 20;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 2);
    assert_declined(&mut sim, &sale);

    let ctx = sim.context_mut();
    fund(&mut ctx.world, dealer, household, 50_000);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.good_base_demand[good as usize] = 0; // Recent player purchases alone are not retail demand.
    assert_declined(&mut sim, &sale);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    set_base_price(markets, good, 10_000);
    markets.good_base_demand[good as usize] = 100;
    markets.price[cell] = 100; // A market at this price or under gets no bid.
    assert_declined(&mut sim, &sale);

    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.price[cell] = 10_000;
    assert!(markets.consign_owned(cell, rival, 5)); // All five affordable retail sales already have stock.
    assert_declined(&mut sim, &sale);
    let no_bid = sim.preview_queued(&sale);
    assert_eq!(no_bid.error.unwrap().code, fes_sim::RejectCode::NoDemand);
    assert!(no_bid.trades.is_empty());
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(cell, rival, 1), 1);
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
    let quote = sim.preview_queued(&sale);
    assert_eq!(quote.trades.len(), 1);
    assert_eq!((quote.trades[0].filled, quote.trades[0].price), (1, 9_900));
    apply_and_assert_one_unit_resale(&mut sim, &sale, good, currency, cell, dealer, rival);
}

#[test]
fn village_shortfall_funds_only_units_it_can_buy_at_the_reachable_city() {
    let mut sim = build_sample(&["core.absorb,0", "tier.city.period,2", "tier.city.offset,0"]);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let village = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let city = nodes.parent[village as usize];
    let currency = nodes.continent[city as usize];
    let good = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap()
        .0;
    let payer = Account::Households(village);
    ctx.world.get_mut::<PlayerState>().node = city;
    let dealer = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(city));
    fund(&mut ctx.world, Account::Households(city), dealer, 100_000);
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 3);
    let population = ctx.world.get_mut::<HouseholdState>();
    population.population.fill(0);
    population.population[village as usize] = 1_000_000;
    let market = ctx.world.get_mut::<MarketStore>();
    let at_home = market.try_find_cell(village as usize, good).unwrap();
    let for_sale = market.try_find_cell(city as usize, good).unwrap();
    market.good_base_demand.fill(0);
    market.good_base_demand[good as usize] = 100;
    set_base_price(market, good, 10_000);
    market.price[at_home] = 5_000;
    market.price[for_sale] = 10_000;
    let cash = ctx.world.get::<HouseholdCash>().cash[village as usize];
    fund(&mut ctx.world, payer, Account::Player(currency), cash);
    let sale = SellGoods { good, quantity: 3 };
    assert_declined(&mut sim, &sale);
    let ctx = sim.context_mut();
    fund(&mut ctx.world, Account::Player(currency), payer, 25_000);
    let market = ctx.world.get_mut::<MarketStore>();
    common::set_owner_offer(market, at_home, dealer, 5); // All 25,000 coins go to the nearer shelf.
    assert_declined(&mut sim, &sale);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<MarketStore>().price[at_home] = 0; // A shelf without a price cannot sell.
    assert_eq!(sale.validate(ctx), CommandResult::Ok);
    let market = ctx.world.get_mut::<MarketStore>();
    market.price[at_home] = 5_000;
    common::set_owner_offer(market, at_home, dealer, 1);
    let no_roads = RoadDistances::build(
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<RouteTable>(),
        0,
    );
    let roads = std::mem::replace(ctx.services.get_mut::<RoadDistances>(), no_roads);
    assert_declined(&mut sim, &sale);
    let ctx = sim.context_mut();
    *ctx.services.get_mut::<RoadDistances>() = roads;
    ctx.clock_mut().turn = 1;
    assert_declined(&mut sim, &sale);
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = 0;
    assert_eq!(sale.validate(ctx), CommandResult::Ok);
    // The same payable order can also be pending from an earlier consumption week.
    ctx.world.get_mut::<MarketStore>().good_base_demand[good as usize] = 0;
    assert_declined(&mut sim, &sale);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<HouseholdCash>().pending_units[at_home] = 3;
    ctx.world.get_mut::<MarketStore>().demand[at_home] = 3;
    assert_eq!(sale.validate(ctx), CommandResult::Ok);
    sale.apply(ctx);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(for_sale, dealer), 2);
    PricingSystem::default().execute(ctx).unwrap();
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(for_sale, dealer), 0);
    assert!(ctx.world.journal.goods().iter().any(|r| r.seller == dealer
        && r.buyer == payer
        && r.good == good
        && r.qty == 2
        && r.value == 20_000));
    assert_conserved(&sim, "funded village purchases at its city");
}

#[cfg(feature = "scenario")]
fn waiting_scenario_sim() -> Simulation {
    use fes_sim::scenario::{Opening, ScenarioRules};
    use fes_sim::SimulationBuilder;

    let mut rules = ScenarioRules::scenario();
    rules.opening = Opening::Waiting;
    SimulationBuilder::from_data(&common::sample_config(&[]), 42)
        .unwrap()
        .scenario_rules(rules)
        .build()
        .unwrap()
}

#[cfg(feature = "scenario")]
#[test]
fn accepts_the_better_funded_foreign_bid_before_rounding_to_whole_coins() {
    use fes_core::{Fx, WorldLevel};
    use fes_sim::commands::trade::BuyGoods;
    use fes_sim::economy::CurrencyState;

    let mut sim = waiting_scenario_sim();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let origin = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let home = nodes.continent[origin as usize];
    let good = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap()
        .0;
    let markets = ctx.world.get::<MarketStore>();
    let origin_cell = markets.try_find_cell(origin as usize, good).unwrap();
    let (destination, cell) = (0..nodes.count())
        .find_map(|n| {
            (nodes.level_of(n as i32) == WorldLevel::City && nodes.continent[n] != home)
                .then(|| markets.try_find_cell(n, good).map(|c| (n, c)))
                .flatten()
        })
        .unwrap();
    let foreign = nodes.continent[destination];
    let ctx = sim.context_mut();
    ctx.world.get_mut::<PlayerState>().node = origin;
    let origin_house = Account::Households(Account::Households(origin).node(&ctx.world));
    for account in [Account::Noble(origin), Account::Player(home)] {
        fund(&mut ctx.world, origin_house, account, 10_000);
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[origin_cell] = 1_000;
    assert!(markets.consign_owned(origin_cell, origin_house, 5));
    let buy = BuyGoods {
        good,
        quantity: 5,
        pay_from_deposit: false,
    };
    assert_eq!(buy.validate(ctx), CommandResult::Ok);
    buy.apply(ctx);
    assert_eq!(
        ctx.world.get::<CargoTable>().quantity_of(PLAYER_CART, good),
        5
    );

    let market = destination as i32;
    ctx.world.get_mut::<PlayerState>().node = market;
    let buyer = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(market));
    fund(&mut ctx.world, Account::Households(market), buyer, 10_000);
    let markets = ctx.world.get_mut::<MarketStore>();
    set_base_price(markets, good, 1_464);
    markets.good_base_demand[good as usize] = 100;
    markets.price[cell] = 1_464; // The local bid is 1,364 coins, worth 1,500.4 against the 1,500 of the contract.
    let currency = ctx.world.get_mut::<CurrencyState>();
    currency.exchange_rate[home as usize] = Fx::ONE;
    currency.exchange_rate[foreign as usize] = Fx::from_ratio(11, 10);
    let before = ctx.world.get::<PlayerState>().coins.clone();
    let consignment = fes_sim::commands::trade::ConsignGoods { good, quantity: 5 };
    assert!(matches!(
        consignment.validate(ctx),
        CommandResult::Rejected(reason) if reason.text.contains("guaranteed first-sale price")
    ));
    let sale = SellGoods { good, quantity: 5 };
    assert_eq!(sale.validate(ctx), CommandResult::Ok);
    let sale_index = ctx.world.journal.goods().len();
    sale.apply(ctx);
    assert_eq!(
        ctx.world.journal.player_sale_costs()[&sale_index],
        [PlayerSaleCost {
            units: 5,
            valuation: Some((home, 5_000)),
        }]
    );
    let coins = &ctx.world.get::<PlayerState>().coins;
    assert_eq!(coins[home as usize], before[home as usize]);
    assert_eq!(
        coins[foreign as usize] - before[foreign as usize],
        5 * 1_364
    );
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, buyer), 5);
    assert_conserved(&sim, "better funded bid abroad");
}
