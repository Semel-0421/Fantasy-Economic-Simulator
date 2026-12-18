//! DEC-139: a merchant's per-unit carriage is the route charge times cost over capacity, the
//! per-trip fee stays times cost. These tests reach the private job to read the fee it charges.
use super::*;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::merchants::statics::unit_factor;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_core::Fx;
use fes_data::{FileDataSource, MapDef};

const PACK: u8 = 0;
const CART: u8 = 1;
const WAGON: u8 = 2;

#[path = "carriage_delivery_tests.rs"]
mod carriage_delivery_tests;
#[path = "detailed_freight_tests.rs"]
mod detailed_freight_tests;
#[path = "payment_tests.rs"]
mod payment_tests;
#[path = "wholesale_fx_tests.rs"]
mod wholesale_fx_tests;

fn world() -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

/// A world with the system's statics and route caches ready, and a group with a route to leave by.
struct Rig {
    sim: Simulation,
    system: MerchantSystem,
    group: usize,
    node: i32,
    route: i32,
    good: i32,
}

impl Rig {
    fn new() -> Self {
        let mut sim = world();
        let ctx = sim.context_mut();
        let mut system = MerchantSystem {
            statics: Some(Statics::new(ctx)),
            ..MerchantSystem::default()
        };
        refresh_tolls(ctx);
        system.caches.prepare_routes(ctx);
        system.caches.prepare_coins(ctx);
        system.prepare_scratch(ctx);
        system.caches.refresh_insurers(ctx);
        let agents = ctx.world.get::<AgentTable>();
        let routes = ctx.services.get::<RouteTable>();
        let group = (0..agents.count())
            .find(|&a| routes.out_count[agents.node[a] as usize] > 0)
            .expect("a group at a node with routes");
        let node = agents.node[group];
        let route = routes.route_index[routes.out_start[node as usize] as usize];
        Self {
            sim,
            system,
            group,
            node,
            route,
            good: 0,
        }
    }

    /// Runs `f` on the job with this group holding `units` of one good, in `vehicle`.
    fn with_job<T>(
        &mut self,
        vehicle: u8,
        units: impl Into<Option<i32>>,
        weigh_sales: bool,
        f: impl FnOnce(&mut DetailedJob, usize) -> T,
    ) -> T {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<AgentTable>().vehicle[self.group] = vehicle;
        let traits = MerchantTraitTable::new(&ctx.services.database.config);
        let mut state = JobState::take_from(&mut ctx.world);
        let mut rules = job_rules(ctx);
        rules.weigh_sales = weigh_sales;
        if let Some(units) = units.into() {
            state.cargo_holder = vec![MERCHANT_HOLDER_BASE + self.group as i32];
            state.cargo_good = vec![self.good];
            state.cargo_quantity = vec![units];
        }
        let statics = self.system.statics.as_ref().expect("statics");
        let places = places(ctx, statics, &self.system.caches);
        let in_company_tax = |account, turn| {
            crate::agents::intermediation::tax::quarterly_taxpayer(&ctx.world, account, turn)
                .is_some()
        };
        let groups = groups_of(ctx, statics, &traits, &in_company_tax);
        let scratch = &mut self.system.scratch;
        scratch.rows = vec![0];
        let mut job = DetailedJob {
            r: &rules,
            p: &places,
            g: &groups,
            s: &mut state,
            x: scratch,
        };
        let result = f(&mut job, self.group);
        state.restore(&mut ctx.world);
        result
    }

    fn fee(&mut self, vehicle: u8, units: i32) -> i64 {
        let route = self.route;
        self.with_job(vehicle, units, false, |job, a| {
            job.trip_charges(a, route).fee
        })
    }

    fn base(&self) -> i64 {
        let routes = self.sim.context().services.get::<RouteTable>();
        i64::from(routes.base_fee[self.route as usize])
    }
}

fn scaled(value: i64, permille: i64) -> i64 {
    Fx::mul_int_raw(value, Fx::from_permille(permille).raw())
}

fn assert_close(a: i64, b: i64, what: &str) {
    assert!((a - b).abs() <= 1, "{what}: {a} against {b}");
}

#[test]
fn wagon_pays_0_6_of_a_cart_per_unit() {
    let mut rig = Rig::new();
    let (base, units) = (rig.base(), 2000);
    let (wagon, cart) = (rig.fee(WAGON, units), rig.fee(CART, units));
    let cart_units = cart - base;
    assert!(cart_units > 10, "a load that pays something per unit");
    assert_close(
        wagon - scaled(base, 1800),
        scaled(cart_units, 600),
        "wagon per-unit part",
    );
}

#[test]
fn pack_pays_1_2_of_a_cart_per_unit() {
    let mut rig = Rig::new();
    let (base, units) = (rig.base(), 2000);
    let (pack, cart) = (rig.fee(PACK, units), rig.fee(CART, units));
    assert_close(
        pack - scaled(base, 600),
        scaled(cart - base, 1200),
        "pack per-unit part",
    );
}

#[test]
fn base_fee_still_scales_with_cost() {
    let mut rig = Rig::new();
    let base = rig.base();
    assert!(base > 0);
    assert_eq!(scaled(base, 1800), rig.fee(WAGON, 0));
    assert_eq!(scaled(base, 600), rig.fee(PACK, 0));
    assert_eq!(base, rig.fee(CART, 0));
}

#[test]
fn charge_matches_the_search() {
    let mut rig = Rig::new();
    // No tolls, so the planned cost is the fee alone.
    {
        let tolls = rig.sim.context_mut().services.get_mut::<NodeTolls>();
        tolls.tariff.fill(0);
        tolls.specialty_surcharge.fill(0);
    }
    let (node, route) = (rig.node, rig.route);
    for vehicle in [PACK, CART, WAGON] {
        let (fee, planned) = rig.with_job(vehicle, 25, false, |job, a| {
            let reach = job.reach_of(a, node);
            (
                job.trip_charges(a, route).fee,
                job.carry_worth(a, node, route, &reach).1,
            )
        });
        assert_eq!(fee, planned, "vehicle {vehicle}");
    }
}

#[test]
fn aggregate_pool_means_the_unit_factor() {
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    ctx.services.get_mut::<LodState>().detail.fill(0);
    let node = rig.node;
    let agents = ctx.world.get_mut::<AgentTable>();
    let here: Vec<usize> = (0..agents.count())
        .filter(|&a| agents.node[a] == node)
        .collect();
    assert!(here.len() >= 2, "two groups at one node");
    for (i, &a) in here.iter().enumerate() {
        agents.home[a] = node;
        agents.mode[a] = MODE_AUTOMATED;
        agents.destination[a] = if i < 2 { -1 } else { 0 };
        agents.vehicle[a] = if i == 0 { WAGON } else { PACK };
    }
    let statics = rig.system.statics.as_ref().unwrap();
    let traits = MerchantTraitTable::new(&ctx.services.database.config);
    let mut pool = Pool::default();
    pool.pool_idle_groups(ctx, &traits, statics);
    let (wagon, pack) = (
        statics.vehicle_unit[usize::from(WAGON)],
        statics.vehicle_unit[usize::from(PACK)],
    );
    assert_eq!(2, pool.groups[node as usize]);
    assert_eq!((wagon + pack) / 2, pool.vehicle_unit[node as usize]);
    let mean = Fx::from_permille(900).raw();
    assert!((pool.vehicle_unit[node as usize] - mean).abs() <= 2);
}

#[test]
fn unit_factor_matches_the_table() {
    let rig = Rig::new();
    let statics = rig.system.statics.as_ref().unwrap();
    let permille = |p: i64| Fx::from_permille(p).raw();
    for (vehicle, expected) in [(PACK, 1200), (CART, 1000), (WAGON, 600)] {
        let got = statics.vehicle_unit[usize::from(vehicle)];
        assert!(
            (got - permille(expected)).abs() <= 1,
            "vehicle {vehicle}: {got} against {expected} permille"
        );
    }
}

#[test]
fn capacity_zero_falls_back_to_cost() {
    assert_eq!(1800, unit_factor(1800, 0));
    assert_eq!(1800, unit_factor(1800, -5));
}

#[test]
fn detailed_carrier_does_not_start_an_own_account_purchase() {
    use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
    use crate::agents::merchants::job::u;
    use crate::agents::PolicyState;
    use crate::stats::Account;
    use crate::world::NodeBanks;
    use std::sync::Arc;

    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.merchant_traits_enabled = false;
    config.merchant_rumors_enabled = false;
    config.merchant_count_trip_costs = false;
    config.merchant_judge_coin_units = 0;
    config.merchant_must_act = false;
    ctx.services
        .get_mut::<LodState>()
        .detail
        .fill(fes_core::SimDetail::Detailed as u8);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let (from, to, source, destination) = (0..routes.count())
        .find_map(|route| {
            let from = routes.from[route];
            let to = routes.to[route];
            let nation = banks.nation_of(nodes, from);
            if nation < 0 || nation != banks.nation_of(nodes, to) {
                return None;
            }
            let start = u(markets.market_cell_start[u(from)]);
            let count = u(markets.market_cell_count[u(from)]);
            (start..start + count).find_map(|cell| {
                let good = markets.cell_good[cell];
                markets
                    .try_find_cell(u(to), good)
                    .map(|dest| (from, to, cell, dest))
            })
        })
        .expect("a domestic route with a good sold at both ends");
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, from, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.mode.fill(MODE_AUTOMATED + 1);
    agents.mode[rig.group] = MODE_AUTOMATED;
    agents.group[rig.group] = group;
    agents.home[rig.group] = from;
    agents.node[rig.group] = from;
    ctx.world.get_mut::<PolicyState>().licensed.fill(0);
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(0);
    tolls.specialty_surcharge.fill(0);
    let markets = ctx.world.get_mut::<MarketStore>();
    rig.good = markets.cell_good[source];
    markets.lots = Default::default();
    markets.price[source] = 1;
    markets.price[destination] = 100;
    assert!(markets.consign_owned(source, Account::Households(from), 50));
    for kind in [KIND_CARRIER, KIND_TRADING_COMPANY] {
        rig.sim.context_mut().world.get_mut::<GroupTable>().kind[u(group)] = kind;
        rig.with_job(WAGON, 0, false, |job, row| {
            job.s.cash[row] = 100_000;
            job.x.household_need.resize(job.p.price.len(), 0);
            job.x.household_need[destination] = 100;
            let Account::Households(buyer) = job.household(to) else {
                unreachable!();
            };
            job.s.household_cash[u(buyer)] = 100_000;
            assert_eq!(job.sale_unit_price(row, to, destination as i32), 100);
            assert!(job.may_go(row, from, to, &job.reach_of(row, from)));
            job.execute();
            assert_eq!(job.s.lots.units(source) < 50, kind == KIND_TRADING_COMPANY);
        });
    }
}

#[test]
fn four_units_move_forty_coins_from_merchant_to_consignor() {
    use crate::agents::FacilityTable;
    use crate::stats::Account;

    let mut rig = Rig::new();
    let node = rig.node;
    let ctx = rig.sim.context_mut();
    ctx.world.journal.clear();
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    let facility = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&n| ctx.services.get::<NodeTable>().continent[n as usize] == currency)
        .unwrap();
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[node as usize] as usize;
    rig.good = markets.cell_good[cell];
    let category = markets.good_category[rig.good as usize];
    markets.stock[cell] = 0;
    markets.price[cell] = 10;
    let seller = Account::Facility(facility as i32);
    assert!(markets.consign_owned(cell, seller, 10));
    rig.with_job(PACK, 0, false, |job, a| {
        job.s.cash[a] = 100;
        let before = job.s.facility_cash[facility];
        let households = job.s.household_cash.clone();
        assert!(job.s.journal.goods().is_empty());
        job.buy_load(a, node, cell as i32, 4);
        assert_eq!(job.s.cash[a], 60);
        assert_eq!(job.s.facility_cash[facility], before + 40);
        assert_eq!(job.s.lots.owned_by(cell, seller), 6);
        assert_eq!(job.s.cargo_quantity.iter().sum::<i32>(), 4);
        assert_eq!(job.s.household_cash, households);
        assert_eq!(job.s.journal.records().len(), 1);
        let entry = &job.s.journal.records()[0];
        assert_eq!(
            (entry.payer, entry.payee, entry.amount),
            (Account::Merchant(a as i32), seller, 40)
        );
        let goods = &job.s.journal.goods()[0];
        assert_eq!(
            (goods.buyer, goods.seller, goods.qty, goods.value),
            (entry.payer, seller, 4, 40)
        );
    });

    assert_published_merchant_sale(&mut rig, currency, category);
}

fn assert_published_merchant_sale(rig: &mut Rig, currency: i32, category: i32) {
    use crate::clock::WEEKS_PER_QUARTER;
    use crate::stats::aggregate::{current_quarter, Scope};
    use crate::stats::office::{published_cash_by_counterparty, CashTurnover, Period};
    use crate::stats::{Sector::S11, TransferKind::Purchase};

    let ctx = rig.sim.context_mut();
    let scope = Scope::Continent(currency);
    let weekly = current_quarter(&ctx.world, ctx.services.get::<NodeTable>());
    let flows = &weekly.by_scope[&scope];
    assert_eq!(
        flows.cash.iter().collect::<Vec<_>>(),
        [(&(S11, S11, Purchase), &40)]
    );
    assert_eq!(
        flows.goods.iter().collect::<Vec<_>>(),
        [(&(category, S11, S11), &40)]
    );
    assert!(ctx.world.price_evidence.current.deliveries.is_empty());
    for _ in 0..WEEKS_PER_QUARTER {
        crate::stats::finish_turn(ctx);
        ctx.clock_mut().advance();
    }
    let closed = ctx.world.stats_history.quarters.back().unwrap();
    assert_eq!(&closed.by_scope[&scope], flows);
    assert!(ctx
        .world
        .price_evidence
        .quarters
        .back()
        .unwrap()
        .deliveries
        .is_empty());
    let published = published_cash_by_counterparty(
        &ctx.world.stats_history,
        scope,
        Period::Quarter(1, 1),
        ctx.turn(),
        0,
    )
    .unwrap();
    assert_eq!(
        published.into_iter().collect::<Vec<_>>(),
        [(
            S11,
            CashTurnover {
                received: 40,
                paid: 40
            }
        )]
    );
}

#[test]
fn foreign_purchase_needs_a_positive_debit_in_the_merchants_currency() {
    use crate::stats::Account;
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let home = ctx.world.get::<AgentTable>().home[rig.group] as usize;
    let nodes = ctx.services.get::<NodeTable>();
    let currency = nodes.continent[home];
    let markets = ctx.world.get::<MarketStore>();
    let node = (0..nodes.count())
        .find(|&n| nodes.continent[n] != currency && markets.market_cell_count[n] > 0)
        .unwrap();
    let cell = markets.market_cell_start[node] as usize;
    let foreign = nodes.continent[node];
    let continents = nodes.continent_count() as usize;
    rig.system.caches.coin_rate[foreign as usize * continents + currency as usize] =
        Fx::from_permille(250).raw();
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 1;
    markets.stock[cell] = 0;
    let owner = Account::Households(node as i32);
    assert!(markets.consign_owned(cell, owner, 1));
    rig.with_job(PACK, 0, false, |job, a| {
        job.s.cash[a] = 10;
        job.s.international[foreign as usize] = 100;
        assert!(!job.buy_load(a, node as i32, cell as i32, 1));
        assert_eq!(job.s.lots.owned_by(cell, owner), 1);
        assert_eq!(job.s.international[foreign as usize], 100);
        assert_eq!(job.s.cash[a], 10);
        assert!(job.s.journal.records().is_empty());
    });
}

#[test]
fn untitled_stock_cannot_be_bought_by_a_detailed_merchant() {
    let mut rig = Rig::new();
    let node = rig.node;
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[node as usize] as usize;
    for fill in markets.quote_owned(cell, crate::stats::Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, fill.owner, fill.units);
    }
    markets.stock[cell] = 3;
    markets.price[cell] = 10;
    rig.with_job(PACK, 0, false, |job, a| {
        job.s.cash[a] = 100;
        assert!(!job.buy_load(a, node, cell as i32, 3));
        assert_eq!(job.s.cash[a], 100);
        assert!(job.s.journal.goods().is_empty());
    });
}

#[test]
fn foreign_sale_requires_local_dealer_money_and_settles_only_funded_home_coins() {
    use crate::stats::Account;
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.continent[ctx.world.get::<AgentTable>().home[rig.group] as usize];
    let market = ctx.world.get::<MarketStore>();
    let node = (0..nodes.count())
        .find(|&n| nodes.continent[n] != home && market.market_cell_count[n] > 0)
        .unwrap();
    let cell = market.market_cell_start[node] as usize;
    rig.good = market.cell_good[cell];
    let local = nodes.continent[node] as usize;
    let groups = ctx.world.get_mut::<GroupTable>();
    let dealer = groups.add_wholesaler(node as i32) as usize;
    rig.system.caches.refresh_insurers(ctx);
    ctx.world.get_mut::<MarketStore>().price[cell] = 10;
    rig.with_job(PACK, 4, false, |job, a| {
        let buyer = Account::Group(dealer as i32);
        let start = job.s.lots.owned_by(cell, buyer);
        let mut carried = 4;
        job.x.resale_room.insert(cell, 4);
        job.s.group_cash[dealer] = 32;
        job.s.cash[a] = 0;
        job.s.international[local] = 3;
        job.s.international[home as usize] = 0;
        job.sell_for_coins(a, node as i32, 0, cell as i32, 8, &mut carried);
        assert_eq!(
            (carried, job.s.cargo_quantity[0], job.s.group_cash[dealer]),
            (4, 4, 32)
        );
        assert!(job.s.journal.records().is_empty());
        let home_coins = job.earn(a, node as i32, 16);
        assert!(home_coins > 0 && job.earn(a, node as i32, 24) > home_coins);
        job.s.international[home as usize] = home_coins;
        job.sell_for_coins(a, node as i32, 0, cell as i32, 8, &mut carried);
        assert_eq!(
            (carried, job.s.cargo_quantity[0], job.s.group_cash[dealer]),
            (2, 2, 16)
        );
        assert_eq!(job.s.lots.owned_by(cell, buyer), start + 2);
        assert_eq!(
            (
                job.s.cash[a],
                job.s.international[home as usize],
                job.s.international[local]
            ),
            (home_coins, 0, 19)
        );
        let goods = &job.s.journal.goods()[0];
        assert_eq!(
            (goods.buyer, goods.seller, goods.qty, goods.value),
            (buyer, Account::Merchant(a as i32), 2, 16)
        );
        let flow = &job.s.journal.foreign_flows()[0];
        assert_eq!(
            (
                flow.origin,
                flow.destination,
                flow.paid.len(),
                flow.received.len()
            ),
            (local as i32, home, 1, 1)
        );
    });
}

#[test]
fn bankrupt_carrier_lists_unsold_cargo_without_replacing_its_owner() {
    use crate::agents::{cargo::CargoLot, CargoTable};
    use crate::economy::markets::InventoryBasis;
    use crate::stats::Account;
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let a = rig.group;
    let node = rig.node;
    let good = ctx.world.get::<MarketStore>().cell_good
        [ctx.world.get::<MarketStore>().market_cell_start[node as usize] as usize];
    let cell = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(node as usize, good)
        .unwrap();
    let source = ctx.services.get::<RouteTable>().to[rig.route as usize];
    assert_ne!(source, node);
    let owner = Account::Merchant(a as i32);
    let holder = MERCHANT_HOLDER_BASE + a as i32;
    let group = ctx
        .world
        .get::<GroupTable>()
        .kind
        .iter()
        .position(|k| *k == crate::agents::groups::KIND_COMPANY)
        .unwrap();
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[a] = node;
    agents.destination[a] = -1;
    agents.vehicle[a] = PACK;
    agents.cash[a] = -1;
    agents.group[a] = group as i32;
    ctx.world.get_mut::<GroupTable>().cash[group] = 1_000_000;
    let cargo = ctx.world.get_mut::<CargoTable>();
    let key = (holder, good);
    cargo.change(holder, good, 4);
    cargo.basis.add(
        key,
        0,
        CargoLot::loaded(
            4,
            Some(InventoryBasis {
                book: 25,
                group: None,
                tax: None,
            }),
            source,
        ),
    );
    cargo.basis.mark_dispatched(key, 4);
    let other = Account::Group(group as i32);
    let markets = ctx.world.get_mut::<MarketStore>();
    let fill = markets.consign_room(cell) - 2;
    assert!(markets.consign_owned(cell, other, fill));
    ctx.world.journal.clear();
    super::go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<CargoTable>().quantity_of(holder, good), 2);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, owner), 2);
    let freight = (source, node, good);
    assert_eq!(
        ctx.world.merchant_freight.quarter(1, 1).unwrap().delivered[&freight],
        2
    );

    assert_eq!(
        ctx.world
            .get_mut::<MarketStore>()
            .withdraw_owned(cell, other, 2),
        2
    );
    super::go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<CargoTable>().quantity_of(holder, good), 0);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, owner), 4);
    let total_cost: i64 = ctx
        .world
        .get::<MarketStore>()
        .titled_lots()
        .filter(|&(at, lot)| at == cell && lot.owner == owner)
        .map(|(_, lot)| lot.basis.unwrap().book)
        .sum();
    assert_eq!(total_cost, 25);

    super::go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], -1);
    assert_eq!(
        ctx.world.merchant_freight.quarter(1, 1).unwrap().delivered[&freight],
        4
    );
    assert!(ctx.world.journal.goods().is_empty());
    assert!(ctx.world.journal.records().is_empty());
}

#[test]
fn a_funded_dealer_buys_residual_cargo_from_the_old_merchant() {
    use crate::agents::{cargo::CargoLot, groups::KIND_WHOLESALER, CargoTable};
    use crate::economy::{markets::InventoryBasis, HouseholdCash};
    use crate::stats::{Account, TransferKind};

    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    ctx.schedule = crate::schedule::TierSchedule::every_turn();
    let (a, node) = (rig.group, rig.node);
    let source = ctx.services.get::<RouteTable>().to[rig.route as usize];
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[a] = node;
    agents.destination[a] = -1;
    agents.vehicle[a] = PACK;
    agents.cash[a] = -100;
    let seller = Account::Merchant(a as i32);
    let holder = MERCHANT_HOLDER_BASE + a as i32;

    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[node as usize] as usize;
    let good = markets.cell_good[cell];
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        assert_eq!(
            markets.withdraw_owned(cell, lot.owner, lot.units),
            lot.units
        );
    }
    markets.price[cell] = 9;
    let payer = ctx.world.household_account_node(node) as usize;
    let households = ctx.world.get_mut::<HouseholdCash>();
    households.cash[payer] = 100;
    households.pending_units[cell] = 2;

    let groups = ctx.world.get_mut::<GroupTable>();
    let dealer =
        (0..groups.count()).find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == node);
    let dealer = dealer.unwrap_or_else(|| groups.add_wholesaler(node) as usize);
    groups.cash[dealer] = 8;
    let buyer = Account::Group(dealer as i32);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.change(holder, good, 2);
    cargo.basis.add(
        (holder, good),
        0,
        CargoLot::loaded(
            2,
            Some(InventoryBasis {
                book: 10,
                group: None,
                tax: None,
            }),
            source,
        ),
    );
    cargo.basis.mark_dispatched((holder, good), 2);
    ctx.world.journal.clear();

    super::go_bankrupt_all(ctx, [a]);

    assert_eq!(ctx.world.get::<AgentTable>().cash[a], -92);
    assert_eq!(ctx.world.get::<GroupTable>().cash[dealer], 0);
    assert_eq!(ctx.world.get::<CargoTable>().quantity_of(holder, good), 0);
    let markets = ctx.world.get::<MarketStore>();
    let lots: Vec<_> = markets
        .titled_lots()
        .filter(|&(at, _)| at == cell)
        .map(|(_, lot)| (lot.owner, lot.units, lot.basis.unwrap().book))
        .collect();
    assert_eq!(lots, [(buyer, 1, 8), (seller, 1, 5)]);
    let sale = &ctx.world.journal.goods()[0];
    assert_eq!(
        (sale.seller, sale.buyer, sale.qty, sale.value),
        (seller, buyer, 1, 8)
    );
    let payment = &ctx.world.journal.records()[0];
    assert_eq!(
        (payment.payer, payment.payee, payment.amount, payment.kind),
        (buyer, seller, 8, TransferKind::Purchase)
    );
    assert_eq!(ctx.world.journal.goods().len(), 1);
    assert_eq!(ctx.world.journal.records().len(), 1);
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[payer], 100);
    assert_eq!(
        ctx.world.merchant_freight.quarter(1, 1).unwrap().delivered[&(source, node, good)],
        2,
    );
}

#[test]
fn named_owner_alone_funds_a_replacement() {
    use crate::stats::Account;
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let a = rig.group;
    let node = rig.node;
    let start = super::super::capital_start(&ctx.services.database.config, ctx.seed(), a as i32);
    let group = ctx
        .world
        .get::<GroupTable>()
        .kind
        .iter()
        .position(|k| *k == crate::agents::groups::KIND_COMPANY)
        .unwrap();
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[a] = node;
    agents.destination[a] = -1;
    agents.vehicle[a] = PACK;
    agents.cash[a] = -1;
    agents.group[a] = group as i32;
    ctx.world
        .get_mut::<crate::agents::CargoTable>()
        .clear(MERCHANT_HOLDER_BASE + a as i32);
    ctx.world.get_mut::<GroupTable>().cash[group] = start;
    let households = ctx
        .world
        .get::<crate::economy::HouseholdCash>()
        .cash
        .clone();
    ctx.world.journal.clear();
    super::go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], -1);
    assert!(ctx.world.journal.records().is_empty());
    ctx.world.get_mut::<GroupTable>().cash[group] += 1;
    super::go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], start);
    assert_eq!(ctx.world.get::<GroupTable>().cash[group], 0);
    assert_eq!(
        ctx.world.get::<crate::economy::HouseholdCash>().cash,
        households
    );
    let entry = &ctx.world.journal.records()[0];
    assert_eq!(
        (entry.payer, entry.payee, entry.amount),
        (
            Account::Group(group as i32),
            Account::Merchant(a as i32),
            start + 1
        )
    );
}
