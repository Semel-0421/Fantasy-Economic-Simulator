//! C# `TraderMarginTests`: the traders' margin, idle coins and far flows paying their carriers.
use crate::common;

use common::{build, continent_count, continent_money, sample_config};
use fes_core::{QualityGrade, WorldLevel};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::{AgentTable, CargoTable, ContractTable, GroupTable, MerchantSystem};
use fes_sim::commands::trade::SellGoods;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{Command, Simulation, System};

fn money(sim: &Simulation) -> i64 {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .sum()
}

fn good(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .database
        .try_get_good(key, QualityGrade::Mid)
        .expect("good")
        .0
}

#[test]
fn the_player_sells_at_the_dealer_bid_without_the_legacy_spread() {
    let mut sim = build(&sample_config(&["markets.trader_spread_permille,300"]), 42);
    let bread = good(&sim, "bread");
    let node = sim.world().get::<PlayerState>().node;
    let continent = sim.context().services.get::<NodeTable>().continent[node as usize] as usize;
    let cell = {
        let ctx = sim.context();
        fes_sim::agents::production::lines::find_nearest_market(
            ctx.services.get::<NodeTable>(),
            ctx.world.get::<MarketStore>(),
            node,
            bread,
        )
        .expect("a market")
        .1
    };
    let world = &mut sim.context_mut().world;
    world.get_mut::<CargoTable>().change(PLAYER_CART, bread, 10);
    let markets = world.get_mut::<MarketStore>();
    markets.price[cell] = 100;
    markets.good_base_price[bread as usize] = 100;
    markets.good_base_demand[bread as usize] = 5_000;
    let buyer = Account::Group(world.get_mut::<GroupTable>().add_wholesaler(node));
    assert_eq!(
        transfer(
            world,
            Account::Households(node),
            buyer,
            990,
            TransferKind::Transfer
        ),
        990
    );
    let coins = world.get::<PlayerState>().coins[continent];
    let sale = SellGoods {
        good: bread,
        quantity: 10,
    };
    let spread = sim.context().services.database.config.trader_spread;
    std::sync::Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .trader_spread = fes_core::Fx::ZERO;
    let without_legacy_spread = sim.preview_queued(&sale);
    assert_eq!(without_legacy_spread.error, None);
    std::sync::Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .trader_spread = spread;
    assert_eq!(
        sim.preview_queued(&sale).trades,
        without_legacy_spread.trades
    );
    sale.apply(sim.context_mut());
    assert_eq!(
        coins + 10 * 99,
        sim.world().get::<PlayerState>().coins[continent]
    );
}

#[test]
fn production_consigns_its_goods_without_a_float_purchase() {
    for spread in ["300", "0"] {
        let spread = format!("markets.trader_spread_permille,{spread}");
        let mut sim = build(&sample_config(&[&spread, "credit.working_weeks,0"]), 42);
        sim.context_mut().world.journal.clear();
        fes_sim::agents::ProductionSystem
            .execute(sim.context_mut())
            .unwrap();
        let world = sim.world();
        let market = world.get::<MarketStore>();
        assert!((0..market.cell_count()).any(|c| market.owned_units(c) > 0));
        assert!(world
            .journal
            .records()
            .iter()
            .all(|r| !(matches!(r.payer, Account::Float(_))
                && matches!(r.payee, Account::Facility(_))
                && r.kind == TransferKind::Purchase)));
    }
}

#[test]
fn a_far_flow_pays_its_margin_as_wages_at_the_origin() {
    let wages = |share: &str| -> (i64, i64) {
        let share = format!("merchants.flow_wage_permille,{share}");
        let mut sim = build(&sample_config(&["lod.mode,2", &share]), 42);
        sim.step().expect("step");
        let bread = good(&sim, "bread");
        let (from, cell, dear) = {
            let ctx = sim.context();
            let nodes = ctx.services.get::<NodeTable>();
            let routes = ctx.services.get::<RouteTable>();
            let markets = ctx.world.get::<MarketStore>();
            let r = (0..routes.count())
                .find(|&r| {
                    nodes.level_of(routes.from[r]) == WorldLevel::Village
                        && nodes.level_of(routes.to[r]) == WorldLevel::City
                        && markets
                            .try_find_cell(routes.from[r] as usize, bread)
                            .is_some()
                        && markets
                            .try_find_cell(routes.to[r] as usize, bread)
                            .is_some()
                })
                .expect("a village to city route");
            let (from, to) = (routes.from[r] as usize, routes.to[r] as usize);
            (
                from,
                markets.try_find_cell(from, bread).unwrap(),
                markets.try_find_cell(to, bread).unwrap(),
            )
        };
        let world = &mut sim.context_mut().world;
        let agents = world.get::<AgentTable>();
        let kinds = &world.get::<GroupTable>().kind;
        let contracts = world.get::<ContractTable>();
        let terms = &contracts.intermediation;
        let trader = (0..agents.count())
            .find(|&a| {
                let row = a as i32;
                agents.mode[a] == MODE_AUTOMATED
                    && agents.owner[a] == OWNER_NPC
                    && agents.destination[a] < 0
                    && matches!(
                        kinds.get(agents.group[a] as usize),
                        Some(&(KIND_COMPANY | KIND_PRIVATE_ENTERPRISE))
                    )
                    && !terms.employment.contains_key(&row)
                    && !terms.loads.contains_key(&row)
                    && !terms
                        .supply
                        .values()
                        .any(|s| s.linked_shipment == Some(row))
                    && !terms.shipments.values().any(|s| s.carrying_row == row)
                    && !contracts.detailed_carriage.values().any(|s| s.row == row)
            })
            .expect("an idle ordinary NPC trader without bookings or commitments");
        let merchant = world.get_mut::<AgentTable>();
        merchant.mode.fill(0);
        merchant.mode[trader] = MODE_AUTOMATED;
        merchant.node[trader] = from as i32;
        merchant.home[trader] = from as i32;
        merchant.destination[trader] = -1;
        merchant.cash[trader] = 1_000_000_000;
        let provider = Account::Households(from as i32).node(world);
        let seller = Account::Group(world.get_mut::<GroupTable>().add_wholesaler(from as i32));
        let markets = world.get_mut::<MarketStore>();
        for c in 0..markets.cell_count() {
            for lot in markets.quote_owned(c, Account::Genesis, i32::MAX) {
                markets.withdraw_owned(c, lot.owner, lot.units);
            }
        }
        assert!(markets.consign_owned(cell, seller, 1_000));
        markets.price[cell] = 10;
        markets.price[dear] = 1_000;
        let before = world.get::<HouseholdCash>().cash[provider as usize];
        let start = world.journal.records().len();
        let total = money(&sim);
        MerchantSystem::default()
            .execute(sim.context_mut())
            .expect("merchants");
        let moved = 1_000 - i64::from(sim.world().get::<MarketStore>().owned_by(cell, seller));
        assert_eq!(total, money(&sim));
        let origin = Account::Households(provider);
        let mut wage = 0;
        let mut shared_costs = 0;
        for p in &sim.world().journal.records()[start..] {
            if p.payee != origin {
                continue;
            }
            match p.kind {
                TransferKind::Wage if p.payer == Account::Merchant(trader as i32) => {
                    wage += p.amount;
                }
                TransferKind::RouteFee | TransferKind::Upkeep => shared_costs += p.amount,
                _ => {}
            }
        }
        assert_eq!(
            sim.world().get::<HouseholdCash>().cash[provider as usize] - before,
            wage + shared_costs
        );
        (wage, moved)
    };
    let (paid, units) = wages("1000");
    assert!(units > 0);
    assert!(paid > 0);
    assert_eq!(0, wages("0").0);
}
