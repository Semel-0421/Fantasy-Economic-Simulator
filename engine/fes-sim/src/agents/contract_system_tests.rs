//! The cached gap scan of a signing run against the plain scan it replaces, step by step, and
//! the supplier-carried arrival settlement (R-45).
use super::*;
use crate::agents::groups::GroupTable;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::FileDataSource;

#[path = "contract_system_tests/carriers.rs"]
mod carriers;

fn delivery_world() -> crate::Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    SimulationBuilder::from_data(&source, 1)
        .and_then(|b| b.build())
        .unwrap()
}

#[test]
fn prepaid_delivery_releases_sellers_cost_and_books_full_consideration() {
    use crate::economy::markets::InventoryBasis;

    let mut sim = delivery_world();
    let ctx = sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let (from, to) = (0..markets.cell_count())
        .find_map(|from| {
            let node = markets.market_for_cell(from);
            let purses = ctx.world.get::<PurseState>();
            let nation = purses.node_float[node as usize] as usize;
            let to = purses.nation_nodes.get(nation)?.iter().find_map(|&to| {
                (to != node)
                    .then(|| markets.try_find_cell(to as usize, markets.cell_good[from]))
                    .flatten()
            })?;
            Some((from, to))
        })
        .unwrap();
    let db = std::sync::Arc::make_mut(&mut ctx.services.database);
    db.config.contract_deposit_share = Fx::from_ratio(1, 2);
    let (seller, buyer, id) = supply_between(ctx, (from, to), 4, 1, 20);
    ctx.world.get_mut::<GroupTable>().cash[buyer as usize] = 100;
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned_with_basis(
        from,
        Account::Group(seller),
        4,
        InventoryBasis {
            book: 24,
            group: None,
            tax: None
        },
    ));
    let leg = 9_999;
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .supply
        .get_mut(&id)
        .unwrap()
        .dispatch_schedule
        .push(crate::agents::intermediation::SupplyDispatch {
            shipment: leg,
            dispatch_turn: 0,
            units: 4,
        });
    let basis = InventoryBasis {
        book: 24,
        group: None,
        tax: None,
    };
    let lot = crate::agents::cargo::CargoLot::in_currency(4, Some(basis), None);
    let markets = ctx.world.get_mut::<MarketStore>();
    let fill = markets.withdraw_owned_with_basis(from, Account::Group(seller), 4);
    assert_eq!(fill.iter().map(|lot| lot.units).sum::<i32>(), 4);
    markets.lots.reserve_intake_room(to, lot.units);
    let currency = node_currency(ctx.services.get::<NodeTable>(), markets.market_for_cell(to));
    let payment = SupplyPayment::new(ctx, Account::Group(buyer), Account::Group(seller), currency);
    let paid = payment.pay(ctx, 20, TransferKind::Purchase);
    let mut arrival = SupplyArrival::new(leg, to, Account::Group(seller), 4);
    arrival.row = Some(id);
    arrival.purchased = 4;
    arrival.draw = 20;
    arrival.payment = paid;
    arrival.lots.push(lot);
    accept_supply_arrivals(ctx, vec![arrival]);
    assert_eq!(ctx.world.get::<GroupTable>().cash[buyer as usize], 80);
    let entry = ctx.world.journal.external_inventory_costs().last().unwrap();
    assert_eq!(entry.basis.unwrap().book, 24);
    assert_eq!(ctx.world.journal.goods()[entry.goods_index].value, 40);
    let market = ctx.world.get::<MarketStore>();
    let lot = market
        .titled_lots()
        .find(|&(cell, lot)| cell == to && lot.owner == Account::Group(buyer))
        .unwrap()
        .1;
    assert_eq!((lot.units, lot.basis.unwrap().book), (4, 40));
}

/// One sell-side cell's pairs, scanned as before the candidates were cached.
fn reference_group(
    s: &mut Signer<'_>,
    (a, c): (i32, usize),
    nodes: &[i32],
    best: &mut (i64, ContractRoute),
) {
    let min = s.db().config.contract_min_stock;
    for &b in nodes.iter().filter(|&&b| b != a) {
        let markets = s.markets();
        let good = markets.cell_good[c];
        let Some(d) = markets.try_find_cell(b as usize, good) else {
            continue;
        };
        let gap = s.settled_price(b, d) - i64::from(markets.price[c]);
        let table = s.ctx.world.get::<ContractTable>();
        let contracted = (0..table.count())
            .any(|r| table.from_cell[r] == c as i32 && table.to_cell[r] == d as i32);
        let refused = s.sys.refused.contains(&refuse_key(c as i32, d as i32));
        let skip = gap <= best.0 || markets.owned_units(d) >= min || contracted || refused;
        if skip || s.weekly_demand(b, d) < 2 {
            continue;
        }
        let pair = ContractRoute {
            from_cell: c as i32,
            to_cell: d as i32,
            from_node: a,
            to_node: b,
        };
        let Some(plan) = s.plan(pair) else {
            continue;
        };
        if gap - plan.unit_cost > best.0 {
            *best = (gap - plan.unit_cost, pair);
        }
    }
}

/// The scan as it was before the candidates were cached: every sign rescans every cell pair.
fn reference_gap(s: &mut Signer<'_>, nation: i32) -> Option<ContractRoute> {
    let nodes = s.ctx.world.get::<PurseState>().nation_nodes[nation as usize].clone();
    let markets = s.markets();
    let min = s.db().config.contract_min_stock;
    let cells: Vec<(i32, usize)> = nodes
        .iter()
        .flat_map(|&a| {
            let start = markets.market_cell_start[a as usize] as usize;
            let end = start + markets.market_cell_count[a as usize] as usize;
            (start..end).map(move |c| (a, c))
        })
        .filter(|&(_, c)| markets.owned_units(c) >= min)
        .collect();
    let mut best = (0i64, ContractRoute::default());
    for (a, c) in cells {
        let reach = s.anchor_of(a, c) - i64::from(s.markets().price[c]);
        if reach > best.0 {
            reference_group(s, (a, c), &nodes, &mut best);
        }
    }
    (best.0 > 0).then_some(best.1)
}

/// One carrier group with one row at every node, so every pair has an outside quote.
fn add_carriers(ctx: &mut SimContext) {
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::KIND_CARRIER;
    use crate::agents::merchants::AgentTable;
    let nodes = ctx.services.get::<NodeTable>().count() as i32;
    let carrier = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, 0, -1, 100_000_000, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    for node in 0..nodes {
        let row = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 100_000);
        agents.group[row] = carrier;
    }
}

/// The flat world a year in, set up so that pairs are profitable and signing is exercised.
fn signing_world(workers: usize) -> crate::Simulation {
    // The warm-up year is stepped once per test process (one worker) and loaded for each run, so
    // the worker counts compared below differ only in the signing itself.
    static YEAR_IN: std::sync::OnceLock<(
        fes_data::database::GameDatabase,
        fes_data::MapDef,
        Vec<u8>,
    )> = std::sync::OnceLock::new();
    let (db, map, bytes) = YEAR_IN.get_or_init(|| {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut sim = SimulationBuilder::from_data(&source, 1)
            .and_then(|b| b.workers(1).build())
            .expect("build");
        for _ in 0..WEEKS_PER_YEAR {
            sim.step().expect("step");
        }
        (
            fes_data::database::GameDatabase::load(&source).expect("database"),
            fes_data::MapDef::load(&source).expect("map"),
            sim.save(),
        )
    });
    let mut sim = crate::Simulation::load(db.clone(), map.clone(), bytes).expect("load");
    sim.set_workers(workers);
    for c in &mut sim.context_mut().world.get_mut::<GroupTable>().cash {
        *c += 100_000_000;
    }
    let ctx = sim.context_mut();
    add_carriers(ctx);
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.labor_weekly_wage = 0;
    config
        .merchant_upkeep
        .iter_mut()
        .for_each(|upkeep| *upkeep = 0);
    sim
}

/// `run` on a signer of `signing_world`, as the year's signing starts.
pub(super) fn with_signer<R>(workers: usize, run: impl FnOnce(&mut Signer<'_>) -> R) -> R {
    let mut sim = signing_world(workers);
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let turn = ctx.turn();
    let seed = ctx.seed();
    let mut system = ContractSystem::default();
    let carriers = carriage_plan::SigningRows::new(ctx, turn + 1);
    let calendar = carriage_plan::CompanyCalendar::rebuild_in(ctx, carriers.pass());
    let parties = super::parties::PartyIndex::new(&ctx.world);
    let mut s = Signer {
        carriers,
        sys: &mut system,
        ctx,
        demand: DemandParams::from_config(&db.config),
        seed,
        turn,
        contracted: HashSet::new(),
        scan: None,
        plans: HashMap::new(),
        ahead: speculation::Ahead::default(),
        outside: carriage_plan::OutsideCosts::default(),
        parties,
        calendar,
    };
    let table = s.ctx.world.get::<ContractTable>();
    for r in 0..table.count() {
        s.contracted
            .insert(route_key(table.from_cell[r], table.to_cell[r]));
    }
    run(&mut s)
}

fn signs_per_nation(s: &Signer<'_>) -> i32 {
    s.db().config.contracts_per_nation.max(8) * 2
}

fn compare_nation_scans(s: &mut Signer<'_>, n: i32, compared: &mut i32) {
    for _ in 0..signs_per_nation(s) {
        let expected = reference_gap(s, n);
        let got = s.widest_gap(n);
        assert_eq!(expected, got, "nation {n} after {compared} scans");
        *compared += 1;
        if !s.sign(n) {
            break;
        }
    }
}

fn sign_nation_routes(s: &mut Signer<'_>, n: i32, routes: &mut Vec<Option<ContractRoute>>) {
    for _ in 0..signs_per_nation(s) {
        routes.push(s.widest_gap(n));
        if !s.sign(n) {
            break;
        }
    }
}

/// Runs inside `signing_is_the_same_for_any_worker_count`: both need the year-in world, which each
/// nextest process steps again.
fn cached_gap_scan_matches_the_plain_scan_through_signs_and_refusals() {
    let compared = with_signer(1, |s| {
        let mut compared = 0;
        for n in 0..s.banks().nation_count(s.nodes()) {
            compare_nation_scans(s, n, &mut compared);
        }
        compared
    });
    assert!(
        compared > 5,
        "cached_gap_scan_matches_the_plain_scan: the run scanned: {compared}"
    );
}

/// What a signing run leaves: each scan's route, the contract table, the refusals and the cash.
#[derive(Debug, PartialEq, Eq)]
struct Signed {
    routes: Vec<Option<ContractRoute>>,
    contracts: Vec<[i64; 8]>,
    refused: Vec<i64>,
    cash: Vec<i64>,
    events: usize,
    hash: u64,
}

fn signing_run(workers: usize) -> (Signed, u64) {
    with_signer(workers, |s| {
        let before = s.ctx.world.get::<ContractTable>().count();
        let mut routes = Vec::new();
        for n in 0..s.banks().nation_count(s.nodes()) {
            sign_nation_routes(s, n, &mut routes);
        }
        let table = s.ctx.world.get::<ContractTable>();
        let contracts: Vec<[i64; 8]> = (before..table.count())
            .map(|r| {
                [
                    i64::from(table.seller[r]),
                    i64::from(table.buyer[r]),
                    i64::from(table.from_cell[r]),
                    i64::from(table.to_cell[r]),
                    i64::from(table.quantity[r]),
                    table.unit_price[r],
                    i64::from(table.end_turn[r]),
                    table.prepaid[r],
                ]
            })
            .collect();
        let mut refused: Vec<i64> = s.sys.refused.iter().copied().collect();
        refused.sort_unstable();
        let signed = Signed {
            routes,
            contracts,
            refused,
            cash: s.ctx.world.get::<GroupTable>().cash.clone(),
            events: s.ctx.events.turn_log().len(),
            hash: s.ctx.world.hash(),
        };
        (signed, s.ahead.planned())
    })
}

#[test]
fn signing_is_the_same_for_any_worker_count() {
    cached_gap_scan_matches_the_plain_scan_through_signs_and_refusals();
    let (serial, ahead) = signing_run(1);
    assert_eq!(ahead, 0, "one worker plans nothing ahead");
    assert!(serial.contracts.len() > 2, "signed: {:?}", serial.contracts);
    let (parallel, ahead) = signing_run(5);
    assert!(ahead > 0, "5 workers planned nothing ahead");
    assert_eq!(parallel, serial, "5 workers");
}

#[test]
#[ignore = "long gate: worker-count determinism over a year opening"]
fn a_year_opening_saves_the_same_for_any_worker_count() {
    let mut serial = signing_world(1);
    let mut parallel = signing_world(5);
    let contracts = |sim: &crate::Simulation| sim.context().world.get::<ContractTable>().count();
    let before = contracts(&serial);
    assert!(serial.context().clock().is_new_year(), "the year opens");
    assert_eq!(serial.step().unwrap(), parallel.step().unwrap());
    assert!(contracts(&serial) > before + 2, "the turn signed contracts");
    assert_eq!(serial.world_hash(), parallel.world_hash());
    assert!(serial.save() == parallel.save(), "the saves differ");
}

/// V25: units a raid takes from a supplier-carried leg leave transit and rejoin the next tender
/// exactly once; after expiry they are the supplier's fault.
#[test]
fn raid_losses_leave_transit_and_rejoin_the_tender_once() {
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::KIND_CARRIER;
    use crate::agents::intermediation::{DeliveryTerm, Loss, LossCause, Settlement};
    use crate::agents::merchants::AgentTable;

    let mut sim = delivery_world();
    let ctx = sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let (from, to) = (0..markets.cell_count())
        .find_map(|from| {
            let node = markets.market_for_cell(from);
            let parent = ctx.services.get::<NodeTable>().parent[node as usize];
            let to = markets.try_find_cell(parent as usize, markets.cell_good[from])?;
            (parent >= 0 && parent != node).then_some((from, to))
        })
        .unwrap();
    let turn = ctx.turn();
    let (seller, buyer, id) = supply_between(ctx, (from, to), 8, turn + 2, 0);
    let from_node = ctx.world.get::<MarketStore>().market_for_cell(from);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.cash[seller as usize] = 100_000;
    groups.cash[buyer as usize] = 100_000;
    let carrier = groups.add(KIND_CARRIER, from_node, -1, 100_000_000, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(from_node, OWNER_NPC, 1, MODE_AUTOMATED, 0);
    agents.group[row] = carrier;
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(from, Account::Group(seller), 8));
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.supply.get_mut(&id).unwrap().term = Some(DeliveryTerm::SupplierCarries);
    supply_week::run_week(ctx);
    let leg = {
        let terms = &ctx.world.get::<ContractTable>().intermediation.supply[&id];
        assert_eq!(terms.in_transit_units, 8);
        terms.dispatch_schedule[0].shipment
    };
    // The leg arrives with 6 units accepted and 2 raided (V25: no replacement is ordered).
    let table = ctx.world.get_mut::<ContractTable>();
    let carriage = table.intermediation.carriage.get_mut(&leg).unwrap();
    carriage.losses.push(Loss {
        cause: LossCause::Raid,
        units: 2,
    });
    carriage.delivered_units = 6;
    carriage.status = crate::agents::intermediation::SettlementStatus::Closed;
    let terms = table.intermediation.supply.get_mut(&id).unwrap();
    terms.settled_units = 6;
    terms.settlements.push(Settlement {
        turn: turn + 1,
        currency: 0,
        units: 6,
        payment: 60,
        refund: 0,
        damages: 0,
        penalty: 0,
    });
    ctx.world.get_mut::<crate::clock::SimClock>().turn += 1;
    supply_week::run_week(ctx);
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.supply[&id];
    assert_eq!(terms.in_transit_units, 0);
    // The second week tenders its 8 units plus the 2 lost ones; no stock is left to offer.
    assert_eq!(table.undelivered[0], 10);
    assert_eq!(terms.unoffered_units, 10);
}

/// A new seller and buyer wholesaler at the two cells' markets and a supply row between them at
/// 10 coins a unit; returns (seller, buyer, supply id).
pub(crate) fn supply_between(
    ctx: &mut SimContext,
    (from, to): (usize, usize),
    quantity: i32,
    end_turn: i32,
    prepaid: i64,
) -> (i32, i32, i32) {
    let markets = ctx.world.get::<MarketStore>();
    let from_node = markets.market_for_cell(from);
    let to_node = markets.market_for_cell(to);
    let groups = ctx.world.get_mut::<GroupTable>();
    let seller = groups.add_wholesaler(from_node);
    let buyer = groups.add_wholesaler(to_node);
    let table = ctx.world.get_mut::<ContractTable>();
    table.add(NewContract {
        seller,
        buyer,
        route: ContractRoute {
            from_cell: from as i32,
            to_cell: to as i32,
            from_node,
            to_node,
        },
        quantity,
        unit_price: 10,
        end_turn,
        prepaid,
    });
    (
        seller,
        buyer,
        *table.intermediation.supply_ids.last().unwrap(),
    )
}

/// A grain contract delivers no more a week than the seller's stock holds out to the next
/// harvest; without the rule it runs on the whole shelf.
#[test]
fn a_grain_contract_leaves_the_stock_until_the_next_harvest() {
    let quantities = [5, 0].map(|keep| {
        with_signer(1, |s| {
            let db = std::sync::Arc::make_mut(&mut s.ctx.services.database);
            db.config.seasons_keep_spoil_permille = keep;
            let goods = db.goods.clone();
            let stock_weeks = db.config.contract_stock_weeks;
            let markets = s.markets();
            let cells: Vec<usize> = (0..markets.cell_count())
                .filter(|&c| goods[markets.cell_good[c] as usize].base_key == "grain")
                .collect();
            let nation = |c: usize| s.banks().nation_of(s.nodes(), markets.market_for_cell(c));
            let from = cells[0];
            let to = *cells[1..]
                .iter()
                .find(|&&c| {
                    nation(c) == nation(from) && markets.cell_good[c] == markets.cell_good[from]
                })
                .expect("two grain markets of a nation");
            let route = ContractRoute {
                from_cell: from as i32,
                to_cell: to as i32,
                from_node: markets.market_for_cell(from),
                to_node: markets.market_for_cell(to),
            };
            let base = goods[markets.cell_good[from] as usize].id.base_index();
            let calendar = s.ctx.services.get::<crate::seasons::calendar::Calendar>();
            let wait = calendar.weeks_to_next_start(route.from_node, base, s.ctx.turn());
            let wait = wait.unwrap();
            assert!(wait > stock_weeks, "a harvest too near to tell");
            let (seller, buyer) = (0, 1);
            let markets = s.ctx.world.get_mut::<MarketStore>();
            let held = markets.owned_units(from);
            let units = 100 * wait * stock_weeks - held;
            assert!(markets.consign_owned(from, Account::Group(seller), units));
            (markets.price[from], markets.price[to]) = (100, 10_000);
            s.ctx.world.get_mut::<DemandForecast>().forecast[to] = 1 << 30;
            s.ctx.world.get_mut::<GroupTable>().cash[buyer as usize] = 1 << 40;
            let terms = s.agree_terms(route, buyer, seller).expect("terms");
            (terms.quantity, 100 * stock_weeks, 100 * wait)
        })
    });
    let [(kept, share, _), (whole, _, all)] = quantities;
    assert_eq!((kept, whole), (share, all));
}

#[test]
fn left_behind_workshop_cannot_sign_as_seller_or_buyer() {
    use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
    use crate::seasons::crops::{Closing, StandingCrops};

    with_signer(1, |s| {
        let table = s.ctx.world.get::<FacilityTable>();
        let f = (0..table.count())
            .find(|&f| {
                table.owner[f] == OWNER_NPC
                    && table.group[f] >= 0
                    && table.level[f] > 0
                    && !table.recipe_of(s.db(), f).outputs.is_empty()
            })
            .unwrap();
        let node = table.node[f];
        let good = table.recipe_of(s.db(), f).outputs[0].good.0;
        // Give this workshop its own group, rich enough to win the buyer's turn.
        let group = s.ctx.world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            node,
            -1,
            i64::MAX,
            false,
        );
        s.ctx.world.get_mut::<FacilityTable>().group[f] = group;
        assert_eq!(s.seller_at(node, good), group);
        assert_eq!(s.buyer_at(node, 1, -1), group);

        s.ctx
            .world
            .get_mut::<StandingCrops>()
            .set_closing(f, Closing::WhenFree);
        assert_ne!(s.seller_at(node, good), group);
        assert_ne!(s.buyer_at(node, 1, -1), group);
    });
}
