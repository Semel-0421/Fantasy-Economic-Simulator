//! Finance group C against the recorded C# turns, and the C# unit tests ported
//! (`InvestmentTests` orders, contracts and associations, `ForecastTests`, `CreditTests`,
//! `TraderLoanTests`, `PolicyTests`, `MerchantTests` generations).
mod common;

use common::{build, build_sample, sample_config};
use fes_core::testing::fixtures_dir;
use fes_core::Fx;
use fes_core::QualityGrade;
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::contract_system::{
    ContractRoute, ContractSystem, NewContract, SupplyContractBroken,
};
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::groups::{city_of, KIND_COMPANY, KIND_GUILD};
use fes_sim::agents::merchant_membership::MerchantMembershipSystem;
use fes_sim::agents::merchant_vehicles::{CART, PACK};
use fes_sim::agents::order_system::MerchantVehicleBought;
use fes_sim::agents::order_system::QUARTER_WEEKS;
use fes_sim::agents::policy::LobbyEntry;
use fes_sim::agents::policy_system::{
    scale as policy_scale, PolicyReviewed, POLICY_LICENSED_GOODS, POLICY_TOLLS,
};
use fes_sim::agents::production::lines_of;
use fes_sim::agents::strategic_subsidy::StrategicSubsidySystem;
use fes_sim::agents::{AgentTable, OrderTable};
use fes_sim::agents::{
    BankState, BondOffers, ContractTable, GroupTable, MerchantGenetics, PolicyState,
};
use fes_sim::agents::{DemandForecast, FacilityTable, PurseState};
use fes_sim::economy::HouseholdState;
use fes_sim::economy::MarketStore;
use fes_sim::replay::{replay_turn, StepFile, StepResult};
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, NodeTolls};
use fes_sim::System;
use fes_sim::{SimEvent, Simulation};
use std::sync::Arc;

const TURNS: [i32; 8] = [0, 1, 3, 51, 52, 53, 103, 104];
const NEW: &[&str] = &[
    "agents.orders",
    "agents.demand_forecast",
    "agents.merchant_membership",
];
/// Earlier askers of this turn's bond offers (C# `BondOffers`) run in Rust too, so credit sees
/// the offers they left (see `plan4-audit.md`).
const OFFER_USERS: &[&str] = &[
    "agents.ventures",
    "agents.asset_markets",
    "agents.investment",
];
const WEEKS_PER_YEAR: i32 = 52;

#[test]
fn finance_c_matches_on_every_sampled_turn() {
    let source = FileDataSource::new(common::data_dir());
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    for t in TURNS {
        let path = fixtures_dir().join(format!(
            "runs/Default_Seed1_ThirtyYears/steps/turn_{t}.bin.gz"
        ));
        let step = StepFile::read(&path).expect("step file");
        let rust: Vec<&str> = OFFER_USERS.iter().chain(NEW).copied().collect();
        let report = replay_turn(&step, &db, &map, &rust).expect("replay");
        assert_eq!(report.first_difference(), None, "turn {t}");
        for id in NEW {
            let label = format!("system:{id}");
            assert!(
                report
                    .steps
                    .iter()
                    .any(|s| matches!(s, StepResult::Equal { label: l } if *l == label)),
                "turn {t}: {id} did not run in Rust"
            );
        }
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

// ---- orders (InvestmentTests) ----

#[test]
fn merchants_buy_better_vehicles_from_the_market() {
    let mut sim = build_sample(&[]);
    // The free-mode start has no working cart maker (lumber and iron do not reach one), so the
    // shelves hold the vehicles the merchants buy.
    stock_all(&mut sim, "cart", QualityGrade::Mid, 1_000);
    let mut bought = 0;
    for _ in 0..3 * WEEKS_PER_YEAR {
        bought += of::<MerchantVehicleBought>(&step(&mut sim)).len();
    }
    assert!(bought > 0);
    let agents = sim.context().world.get::<AgentTable>();
    let mut kinds = agents.vehicle.clone();
    kinds.sort_unstable();
    kinds.dedup();
    assert!(kinds.len() > 1, "merchants differ in what they carry with");
}

#[test]
fn order_reserves_stock_then_is_collected_after_the_lead_time() {
    let mut sim = build_sample(&[]);
    let db = sim.context().services.database.clone();
    let cart = db.try_get_good("cart", QualityGrade::Mid).expect("cart").0;
    let lead = db.config.order_lead_weeks;
    let (home, cell) = {
        let world = &sim.context().world;
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = world.get::<MarketStore>();
        let home = world.get::<AgentTable>().home[0];
        let mut m = home;
        while markets.try_find_cell(m as usize, cart).is_none() {
            m = nodes.parent[m as usize];
        }
        (home, markets.try_find_cell(m as usize, cart).unwrap())
    };
    common::set_market_offer(&mut sim, cell, 5);
    let world = &mut sim.context_mut().world;
    let agents = world.get_mut::<AgentTable>();
    agents.cash[0] = 1_000_000;
    agents.vehicle[0] = PACK;
    world
        .get_mut::<OrderTable>()
        .add(0, home, cell as i32, 1, 0, CART);
    step(&mut sim);
    assert_eq!(sim.context().world.get::<AgentTable>().vehicle[0], PACK);
    for _ in 0..=lead {
        step(&mut sim);
    }
    assert_eq!(sim.context().world.get::<AgentTable>().vehicle[0], CART);
}

// ---- demand forecast (ForecastTests) ----

/// A quarter's planning on empty markets where nothing has lately sold.
fn at_quarter(lines: &[&str]) -> Simulation {
    let mut sim = build_sample(lines);
    loop {
        step(&mut sim);
        if sim.context().turn() % QUARTER_WEEKS == 0 {
            break;
        }
    }
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        common::clear_market_cell(markets, cell);
    }
    let forecast = world.get_mut::<DemandForecast>();
    forecast.forecast.fill(0);
    forecast.stock_at_start.fill(0);
    forecast.produced.fill(0);
    sim
}

fn plan(sim: &mut Simulation) {
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
}

fn config_mut(sim: &mut Simulation) -> &mut fes_data::SimulationConfig {
    &mut Arc::make_mut(&mut sim.context_mut().services.database).config
}

/// The cells the NPC facilities of a kind read their plans at, one per market.
fn plan_cells(sim: &Simulation, facility: &str) -> Vec<usize> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let lines = lines_of(ctx);
    let facilities = ctx.world.get::<FacilityTable>();
    let mut cells = Vec::new();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        if def.key != facility || facilities.owner[f] != OWNER_NPC {
            continue;
        }
        // The forecast plans a maker at its first output line's production cell (the market it sells to).
        let k = (lines.start[f]..lines.start[f + 1])
            .find(|&k| lines.is_input[k] == 0)
            .unwrap();
        let cell = lines.cell[k] as usize;
        if !cells.contains(&cell) {
            cells.push(cell);
        }
    }
    assert!(!cells.is_empty(), "no {facility}");
    cells
}

fn plan_of(sim: &Simulation, facility: &str) -> i64 {
    sim.context().world.get::<DemandForecast>().plan[plan_cells(sim, facility)[0]]
}

/// The plans of all the type's markets added up.
fn plan_total(sim: &Simulation, facility: &str) -> i64 {
    let plan = &sim.context().world.get::<DemandForecast>().plan;
    plan_cells(sim, facility).iter().map(|&c| plan[c]).sum()
}

fn min_plan(sim: &Simulation) -> i64 {
    sim.context()
        .services
        .database
        .config
        .forecast_min_plan
        .raw()
}

fn stock_all(sim: &mut Simulation, good: &str, grade: QualityGrade, quantity: i32) {
    let id = sim
        .context()
        .services
        .database
        .try_get_good(good, grade)
        .unwrap()
        .0;
    for c in 0..sim.world().get::<MarketStore>().cell_count() {
        if sim.world().get::<MarketStore>().cell_good[c] == id {
            common::set_market_offer(sim, c, quantity);
        }
    }
}

#[test]
fn plan_follows_what_households_want_though_nothing_sold() {
    let mut sim = at_quarter(&[]);
    plan(&mut sim);
    assert!(plan_of(&sim, "bakery") > min_plan(&sim));
    config_mut(&mut sim).forecast_household_weight = Fx::ZERO;
    plan(&mut sim);
    assert_eq!(plan_of(&sim, "bakery"), min_plan(&sim));
}

#[test]
fn plan_carries_demand_up_the_chain_to_raw_goods() {
    let mut sim = at_quarter(&[]);
    plan(&mut sim);
    for kind in ["mill", "grain_farm", "mine"] {
        // Makers now plan at the market they sell to, so a kind may sell at several markets, some
        // without demand: the chain reaches the kind if any of its markets plans above the least.
        let plans = &sim.context().world.get::<DemandForecast>().plan;
        let top = plan_cells(&sim, kind)
            .iter()
            .map(|&c| plans[c])
            .max()
            .unwrap();
        assert!(top > min_plan(&sim), "{kind}");
    }
}

#[test]
fn plan_stock_at_the_market_cuts_it_to_the_least() {
    let mut sim = at_quarter(&[]);
    stock_all(&mut sim, "grain", QualityGrade::Mid, 10_000_000);
    plan(&mut sim);
    assert_eq!(plan_of(&sim, "grain_farm"), min_plan(&sim));
    assert!(plan_of(&sim, "mill") > min_plan(&sim));
}

#[test]
fn plan_stock_elsewhere_does_not_stop_makers_serving_their_own_market() {
    let mut sim = at_quarter(&["production.forecast_cover_permille,0"]);
    // Pre-cut demand keeps these plans above the minimum, where stock can affect them. Kept in
    // living-start Task 8: the shipped populations are still the cut ones, so the plans round low.
    for p in &mut sim
        .context_mut()
        .world
        .get_mut::<HouseholdState>()
        .population
    {
        *p *= 28;
    }
    let cells = plan_cells(&sim, "porridge_kitchen");
    assert!(cells.len() > 1);
    plan(&mut sim);
    let before = sim.context().world.get::<DemandForecast>().plan[cells[1]];
    let glut = cells[0];
    let db = sim.context().services.database.clone();
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let node = (0..markets.market_count())
        .find(|&n| {
            let start = markets.market_cell_start[n] as usize;
            glut >= start && glut < start + markets.market_cell_count[n] as usize
        })
        .unwrap();
    for grade in [
        QualityGrade::Low,
        QualityGrade::Mid,
        QualityGrade::High,
        QualityGrade::Best,
    ] {
        let porridge = db.try_get_good("porridge", grade).unwrap().0;
        if let Some(c) = sim
            .world()
            .get::<MarketStore>()
            .try_find_cell(node, porridge)
        {
            common::set_market_offer(&mut sim, c, 10_000_000);
        }
    }
    plan(&mut sim);
    let p = &sim.context().world.get::<DemandForecast>().plan;
    assert!(p[glut] < p[cells[1]]);
    assert!(p[cells[1]] > min_plan(&sim));
    assert!(p[cells[1]] <= before);
}

#[test]
fn plan_demand_of_markets_without_makers_falls_to_makers_with_capacity_to_spare() {
    let mut sim = at_quarter(&["production.forecast_cover_permille,0"]);
    // One eighth of pre-cut demand leaves spare capacity above the integer rounding floor. Kept in
    // living-start Task 8 for the same reason: at the shipped scale the plans sit at the floor.
    for p in &mut sim
        .context_mut()
        .world
        .get_mut::<HouseholdState>()
        .population
    {
        *p = *p * 28 / 8;
    }
    plan(&mut sim);
    let before = plan_total(&sim, "porridge_kitchen");
    assert!(before < Fx::ONE_RAW * plan_cells(&sim, "porridge_kitchen").len() as i64);
    let seats: Vec<usize> = {
        let nodes = sim.context().services.get::<NodeTable>();
        (0..nodes.count())
            .filter(|&n| nodes.is_seat(n as i32))
            .collect()
    };
    let population = &mut sim
        .context_mut()
        .world
        .get_mut::<HouseholdState>()
        .population;
    for n in seats {
        population[n] *= 20;
    }
    plan(&mut sim);
    assert!(plan_total(&sim, "porridge_kitchen") > before);
}

#[test]
fn plan_leaves_primary_producers_running_when_they_do_not_plan() {
    let mut sim = build_sample(&["production.forecast_primary,0"]);
    for _ in 0..=QUARTER_WEEKS {
        step(&mut sim);
    }
    assert_eq!(plan_of(&sim, "grain_farm"), Fx::ONE_RAW);
}

#[test]
fn plan_adds_open_orders_from_anywhere_in_the_nation() {
    let mut sim = at_quarter(&[]);
    let db = sim.context().services.database.clone();
    let cart = db.try_get_good("cart", QualityGrade::Mid).unwrap().0;
    plan(&mut sim);
    assert_eq!(plan_of(&sim, "cartwright"), min_plan(&sim));
    let turn = sim.context().turn();
    let world = &mut sim.context_mut().world;
    let facilities = world.get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&i| db.facilities[facilities.def_index[i] as usize].key == "cartwright")
        .unwrap();
    let purses = world.get::<PurseState>();
    let nation = purses.node_float[facilities.node[f] as usize] as usize;
    let markets = world.get::<MarketStore>();
    let order_node = *purses.nation_nodes[nation]
        .iter()
        .find(|&&n| markets.try_find_cell(n as usize, cart).is_some())
        .unwrap();
    let cell = markets.try_find_cell(order_node as usize, cart).unwrap();
    world
        .get_mut::<OrderTable>()
        .add(-1, order_node, cell as i32, 100_000, turn, 0);
    plan(&mut sim);
    assert_eq!(plan_of(&sim, "cartwright"), Fx::ONE_RAW);
}

// ---- merchant membership (InvestmentTests) ----

#[test]
fn association_helps_a_member_running_short() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    let guild = (0..groups.count())
        .find(|&g| groups.kind[g] == KIND_GUILD)
        .unwrap();
    groups.cash[guild] = 100_000;
    let agents = world.get_mut::<AgentTable>();
    let a = (0..agents.count())
        .find(|&i| agents.owner[i] == OWNER_NPC)
        .unwrap();
    agents.association[a] = guild as i32;
    agents.cash[a] = 0;
    MerchantMembershipSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let world = &sim.context().world;
    let given = 100_000 - world.get::<GroupTable>().cash[guild];
    assert!(given > 0);
    assert_eq!(world.get::<AgentTable>().cash[a], given, "no coins made");
}

#[test]
fn every_group_joins_the_richest_open_guild_or_company_when_all_join() {
    use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};

    let mut sim = build_sample(&["merchants.join_permille,1000"]);
    step(&mut sim);
    while !sim.context().clock().is_new_year() {
        step(&mut sim);
    }
    {
        let agents = sim.context_mut().world.get_mut::<AgentTable>();
        agents.association.fill(-1);
    }
    MerchantMembershipSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let agents = ctx.world.get::<AgentTable>();
    let groups = ctx.world.get::<GroupTable>();
    let employment = &ctx.world.get::<ContractTable>().intermediation.employment;
    let mut joined = 0;
    let mut excluded = 0;
    for a in 0..agents.count() {
        if agents.owner[a] != OWNER_NPC {
            continue;
        }
        let payroll = employment.contains_key(&(a as i32))
            || matches!(
                groups.kind.get(agents.group[a] as usize),
                Some(&(KIND_TRADING_COMPANY | KIND_CARRIER))
            );
        if payroll {
            assert_eq!(agents.association[a], -1, "payroll agent {a}");
            excluded += 1;
            continue;
        }
        let home = agents.home[a];
        let city = city_of(nodes, home);
        let (kind, at) = if city >= 0 {
            (KIND_GUILD, city)
        } else {
            (KIND_COMPANY, nodes.ancestor_at(home, WorldLevel::Nation))
        };
        let open: Vec<usize> = (0..groups.count())
            .filter(|&g| groups.kind[g] == kind && groups.node[g] == at && groups.is_player[g] == 0)
            .collect();
        let expected = open.iter().copied().fold(-1i32, |best, g| {
            if best < 0 || groups.cash[g] > groups.cash[best as usize] {
                g as i32
            } else {
                best
            }
        });
        assert_eq!(agents.association[a], expected, "agent {a}");
        if expected >= 0 {
            joined += 1;
        }
    }
    assert!(joined > 0, "the fixture must exercise joining");
    assert!(excluded > 0, "the fixture must exercise V09 exclusion");
}

// ---- contracts (ContractRuleTests, InvestmentTests) ----

fn signed_year(lines: &[&str]) -> Simulation {
    let mut sim = build(&sample_config(lines), 1);
    for _ in 0..WEEKS_PER_YEAR {
        step(&mut sim);
    }
    // In the Rust sample run of seed 1 the groups owning facilities at the buying markets hold
    // no cash by the first new year, so they are given some to sign with.
    for c in &mut sim.context_mut().world.get_mut::<GroupTable>().cash {
        *c += 1_000_000;
    }
    step(&mut sim);
    assert!(sim.context().world.get::<ContractTable>().count() > 0);
    sim
}

#[test]
fn a_contract_runs_for_the_weeks_its_deposit_pays_for() {
    let sim = signed_year(&[]);
    let c = sim.context().world.get::<ContractTable>();
    let share = sim
        .context()
        .services
        .database
        .config
        .contract_deposit_share;
    let signed = sim.context().turn() - 1;
    for r in 0..c.count() {
        let weekly = i64::from(c.quantity[r]) * c.unit_price[r];
        let weeks = i64::from(c.end_turn[r] - signed - 1);
        assert_eq!(c.prepaid[r], share.mul_int(weekly * weeks), "row {r}");
    }
}

#[test]
fn an_unlicensed_merchant_signs_for_no_licensed_good() {
    let mut sim = build(&sample_config(&["license.merchant_share_permille,0"]), 1);
    for _ in 0..WEEKS_PER_YEAR {
        step(&mut sim);
    }
    for c in &mut sim.context_mut().world.get_mut::<GroupTable>().cash {
        *c += 1_000_000;
    }
    sim.context_mut()
        .world
        .get_mut::<PolicyState>()
        .licensed
        .fill(1);
    step(&mut sim);
    let c = sim.context().world.get::<ContractTable>();
    for r in 0..c.count() {
        assert!(c.seller[r] >= 0 && c.buyer[r] >= 0, "row {r}");
    }
}

#[test]
fn contract_deposit_is_drawn_down_and_the_rest_returns_at_the_end() {
    let mut sim = build_sample(&[]);
    let db = sim.context().services.database.clone();
    let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let nodes = sim.context().services.get::<NodeTable>();
    let from = (0..nodes.count())
        .find(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .unwrap();
    let to = nodes.parent[from];
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(from, grain).unwrap();
    let to_cell = markets.try_find_cell(to as usize, grain).unwrap();
    markets.stock[cell] = 0;
    let groups = world.get_mut::<GroupTable>();
    groups.cash[0] = 5000;
    let buyer = groups.cash[1];
    let route = ContractRoute {
        from_cell: cell as i32,
        to_cell: to_cell as i32,
        from_node: from as i32,
        to_node: to,
    };
    world.get_mut::<ContractTable>().add(NewContract {
        seller: 0,
        buyer: 1,
        route,
        quantity: 1,
        unit_price: 10,
        end_turn: 0,
        prepaid: 500,
    });
    step(&mut sim);
    assert_eq!(sim.context().world.get::<ContractTable>().count(), 0);
    assert!(sim.context().world.get::<GroupTable>().cash[1] >= buyer + 500 - 1000);
}

fn supply_contract(
    quantity: i32,
    offered: i32,
    buyer_cash: i64,
    prepaid: i64,
) -> (Simulation, usize, usize) {
    let mut sim = build_sample(&["contract.per_nation,0"]);
    let db = sim.context().services.database.clone();
    let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let nodes = sim.context().services.get::<NodeTable>();
    let from = (0..nodes.count())
        .find(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .unwrap();
    let to = nodes.parent[from];
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(from, grain).unwrap();
    let to_cell = markets.try_find_cell(to as usize, grain).unwrap();
    markets.stock[cell] = 0;
    markets.price[cell] = 3;
    markets.price[to_cell] = 6;
    if offered > 0 {
        assert!(markets.consign_owned(cell, Account::Facility(0), offered));
    }
    world.get_mut::<PurseState>().float.fill(0);
    let groups = world.get_mut::<GroupTable>();
    groups.node[0] = from as i32;
    groups.node[1] = to;
    groups.cash[0] = 12;
    groups.cash[1] = buyer_cash;
    world.get_mut::<ContractTable>().add(NewContract {
        seller: 0,
        buyer: 1,
        route: ContractRoute {
            from_cell: cell as i32,
            to_cell: to_cell as i32,
            from_node: from as i32,
            to_node: to,
        },
        quantity,
        unit_price: 10,
        end_turn: 2,
        prepaid,
    });
    (sim, cell, to_cell)
}

#[test]
fn contract_delivers_at_its_price() {
    let (mut sim, from, to) = supply_contract(4, 4, 40, 0);
    let source_cash = sim.world().get::<FacilityTable>().cash[0];
    ContractSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let world = sim.world();
    let m = world.get::<MarketStore>();
    assert_eq!(m.owned_units(from), 0);
    assert_eq!(m.owned_by(to, Account::Group(1)), 4);
    assert_eq!(world.get::<FacilityTable>().cash[0], source_cash + 12);
    assert_eq!(&world.get::<GroupTable>().cash[..2], &[40, 0]);
    assert!(world.get::<PurseState>().float.iter().all(|&x| x == 0));
    assert!(world
        .journal
        .goods()
        .iter()
        .any(|g| g.seller == Account::Group(0)
            && g.buyer == Account::Group(1)
            && g.qty == 4
            && g.value == 40));
}

#[test]
fn contract_separates_supplier_shortfall_from_unpaid_tendered_units() {
    let (mut sim, from, to) = supply_contract(4, 2, 15, 0);
    ContractSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    sim.context_mut().dispatch_events().unwrap();
    let world = sim.world();
    assert_eq!(world.get::<MarketStore>().owned_units(from), 1);
    assert_eq!(
        world.get::<MarketStore>().owned_by(to, Account::Group(1)),
        1
    );
    assert_eq!(&world.get::<GroupTable>().cash[..2], &[19, 5]);
    assert_eq!(world.get::<ContractTable>().count(), 0);
    let breaches: Vec<_> = sim
        .context()
        .events
        .turn_log()
        .iter()
        .filter_map(|e| e.as_ref().as_any().downcast_ref::<SupplyContractBroken>())
        .map(|e| (e.responsible, e.undelivered, e.unpaid))
        .collect();
    assert_eq!(breaches, [(0, 2, 0), (1, 1, 10)]);
}

#[test]
fn contract_unfunded_buyer_returns_unused_advance_and_records_breach() {
    let (mut sim, from, to) = supply_contract(4, 4, 0, 20);
    ContractSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    sim.context_mut().dispatch_events().unwrap();
    let world = sim.world();
    assert_eq!(world.get::<ContractTable>().prepaid, [8]);
    assert_eq!(world.get::<ContractTable>().quantity, [0]);
    assert_eq!(world.get::<MarketStore>().owned_units(from), 4);
    assert_eq!(
        world.get::<MarketStore>().owned_by(to, Account::Group(1)),
        0
    );
    assert_eq!(&world.get::<GroupTable>().cash[..2], &[0, 12]);
    assert!(world
        .journal
        .accruals()
        .iter()
        .any(|a| a.payer == Account::Group(0) && a.payee == Account::Group(1) && a.amount == 8));
    let breach = sim
        .context()
        .events
        .turn_log()
        .iter()
        .find_map(|e| e.as_ref().as_any().downcast_ref::<SupplyContractBroken>())
        .unwrap();
    assert_eq!((breach.responsible, breach.undelivered), (1, 4));
    assert!(breach.unpaid > 0);
    sim.context_mut().world.get_mut::<GroupTable>().cash[0] = 8;
    ContractSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    assert_eq!(sim.world().get::<ContractTable>().count(), 0);
    assert_eq!(sim.world().get::<GroupTable>().cash[1], 20);
}

#[test]
fn contract_carries_unfilled_supplier_duty_until_the_following_delivery() {
    let (mut sim, from, to) = supply_contract(4, 2, 80, 0);
    let mut system = ContractSystem::default();
    system.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.world().get::<ContractTable>().undelivered, [2]);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    assert!(m.consign_owned(from, Account::Group(0), 6));
    sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn += 1;
    system.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.world().get::<ContractTable>().undelivered, [0]);
    assert_eq!(
        sim.world()
            .get::<MarketStore>()
            .owned_by(to, Account::Group(1)),
        8
    );
    assert_eq!(&sim.world().get::<GroupTable>().cash[..2], &[86, 0]);
}

// ---- strategic subsidy (C# StrategicSubsidySystem) ----

#[test]
fn strategic_subsidy_moves_reserve_to_groups_without_making_coins() {
    let mut sim = build_sample(&["state.strategic_subsidy_permille,500"]);
    step(&mut sim);
    while !sim.context().clock().is_new_year() {
        step(&mut sim);
    }
    let world = &mut sim.context_mut().world;
    for r in &mut world.get_mut::<BankState>().reserve {
        *r += 10_000_000;
    }
    let before_groups: i64 = world.get::<GroupTable>().cash.iter().sum();
    let before_reserve: i64 = world.get::<BankState>().reserve.iter().sum();
    StrategicSubsidySystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let world = &sim.context().world;
    let paid = world.get::<GroupTable>().cash.iter().sum::<i64>() - before_groups;
    assert!(paid > 0);
    assert_eq!(
        world.get::<BankState>().reserve.iter().sum::<i64>(),
        before_reserve - paid
    );
}

// ---- credit (CreditTests, BillMarketTests, ClassesCoverAndBondsTests) ----

#[test]
fn the_weeks_bond_offers_are_forgotten_after_credit() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        step(&mut sim);
        assert_eq!(sim.context().services.get::<BondOffers>().turn, -1);
    }
}

// ---- policy (PolicyTests) ----

const CITY: &str = "aur_n1_r1_c1";
/// C# `PolicyTests.Build` replaces the whole config with these rows; here they are set over the
/// shipped config.
// The spread and carriers of Task 8, which the calm review below was measured with.
const POLICY_CONFIG: &[&str] = &[
    "finance.event_chance_permille,0",
    "market.credit_share_permille,0",
    "market.momentum_permille,0",
    "markets.trader_spread_permille,600",
    "merchants.region,12",
    "merchants.city,12",
    "merchants.village,4",
];

fn to_first_review(sim: &mut Simulation) -> Vec<Arc<dyn SimEvent>> {
    let mut last = Vec::new();
    while sim.context().turn() <= WEEKS_PER_YEAR {
        last = step(sim);
    }
    last
}

fn nation_of_city(sim: &Simulation) -> (i32, i32, usize) {
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<fes_sim::world::NodeBanks>();
    let city = nodes.try_find(CITY).unwrap().0;
    let nation_node = nodes.ancestor_at(city, WorldLevel::Nation);
    (
        city,
        nation_node,
        banks.nation_index(nodes, nation_node) as usize,
    )
}

#[test]
fn review_runs_yearly_and_sets_toll_rates_in_the_nation() {
    let mut sim = build_sample(POLICY_CONFIG);
    let (city, nation_node, nation) = nation_of_city(&sim);
    let base = sim.context().services.get::<NodeTolls>().tariff[city as usize];
    let events = to_first_review(&mut sim);
    let reviews = of::<PolicyReviewed>(&events);
    let banks = sim.context().services.get::<fes_sim::world::NodeBanks>();
    let nodes = sim.context().services.get::<NodeTable>();
    assert_eq!(reviews.len() as i32, banks.nation_count(nodes));
    let review = reviews.iter().find(|r| r.nation == nation_node).unwrap();
    assert_eq!(review.year, 0);
    let policy = sim.context().world.get::<PolicyState>();
    assert_eq!(review.toll_step, policy.toll_step[nation]);
    let config = &sim.context().services.database.config;
    assert_eq!(
        sim.context().services.get::<NodeTolls>().tariff[city as usize],
        policy_scale(config, review.toll_step).mul_int(base)
    );
    assert!(policy.last_influence[nation] > 0);
    let toll = review.toll_step;
    for _ in 0..10 {
        assert!(of::<PolicyReviewed>(&step(&mut sim)).is_empty());
    }
    assert_eq!(
        sim.context().world.get::<PolicyState>().toll_step[nation],
        toll
    );
}

#[test]
fn heavy_lobbying_tips_the_review() {
    let mut calm = build_sample(POLICY_CONFIG);
    let mut lobbied = build_sample(POLICY_CONFIG);
    let (_, _, nation) = nation_of_city(&lobbied);
    let grain = lobbied
        .context()
        .services
        .database
        .try_get_good("grain", QualityGrade::Mid)
        .unwrap();
    step(&mut calm);
    step(&mut lobbied);
    // As `LobbyCommand.Apply` leaves them (commands are Task 8).
    let lobbying = &mut lobbied
        .context_mut()
        .world
        .get_mut::<PolicyState>()
        .lobbying;
    for (policy, base_good) in [
        (POLICY_TOLLS, -1),
        (POLICY_LICENSED_GOODS, grain.base_index()),
    ] {
        lobbying.push(LobbyEntry {
            group: 0,
            nation: nation as i32,
            policy,
            base_good,
            direction: 1,
            amount: 10_000_000,
        });
    }
    to_first_review(&mut calm);
    to_first_review(&mut lobbied);
    let p = lobbied.context().world.get::<PolicyState>();
    assert_eq!(p.toll_step[nation], 1);
    assert!(calm.context().world.get::<PolicyState>().toll_step[nation] < 1);
    assert_eq!(
        p.licensed[nation * p.base_good_count + grain.base_index() as usize],
        1
    );
    assert!(p.lobbying.is_empty(), "spent for the year");
}

#[test]
fn minting_policy_sets_the_continents_rate() {
    let mut sim = build_sample(POLICY_CONFIG);
    to_first_review(&mut sim);
    let config = &sim.context().services.database.config;
    let policy = sim.context().world.get::<PolicyState>();
    let currency = sim.context().world.get::<fes_sim::economy::CurrencyState>();
    for c in 0..policy.continent_count {
        assert_eq!(
            currency.mint_rate_multiplier[c],
            policy_scale(config, policy.mint_step[c])
        );
    }
    assert!(policy.mint_step[0] >= 0);
}

#[test]
fn status_quo_bias_stops_policies_short_of_the_limit() {
    let mut sim = build_sample(POLICY_CONFIG);
    for _ in 0..6 * WEEKS_PER_YEAR {
        step(&mut sim);
    }
    let max = sim.context().services.database.config.policy_max_steps;
    let p = sim.context().world.get::<PolicyState>();
    assert!(p.toll_step.iter().all(|s| s.abs() < max));
    assert!(p.license_price_step.iter().all(|s| s.abs() < max));
}

// ---- merchant generation (MerchantTests, deferred from Task 3) ----

#[test]
fn new_year_sets_weights_by_fitness_and_a_share_of_groups_hands_over() {
    let source = common::sample_with_config(
        "key,value\nmerchants.generation_permille,500\nmerchants.mutation_permille,0\nmerchants.fitness_capital_permille,0\n",
    );
    let mut sim = build(&source, 42);
    let player_node = sim
        .context()
        .world
        .get::<fes_sim::agents::PlayerState>()
        .node;
    let continent = sim.context().services.get::<NodeTable>().continent[player_node as usize];
    let first = continent as usize * 9;
    let uniform = sim.context().world.get::<MerchantGenetics>().weight[first];
    for _ in 0..WEEKS_PER_YEAR {
        step(&mut sim);
    }
    let before = sim.context().world.get::<AgentTable>().trait_id.clone();
    let genetics = sim.context_mut().world.get_mut::<MerchantGenetics>();
    genetics.year_bankruptcies[first..first + 9].fill(0);
    genetics.year_bankruptcies[first] = 1000;
    step(&mut sim);
    let genetics = sim.context().world.get::<MerchantGenetics>();
    assert!(
        genetics.weight[first] < uniform,
        "a failing trait is drawn less"
    );
    assert_eq!(genetics.year_bankruptcies[first], 0);
    let after = &sim.context().world.get::<AgentTable>().trait_id;
    let changed = before.iter().zip(after).filter(|(b, a)| b != a).count();
    assert!(changed > before.len() / 5, "about half hand over");
}
