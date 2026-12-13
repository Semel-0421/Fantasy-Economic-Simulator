//! The cached gap scan of a signing run against the plain scan it replaces, step by step.
use super::*;
use crate::agents::groups::GroupTable;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::FileDataSource;

#[test]
fn prepaid_delivery_releases_sellers_cost_and_books_full_consideration() {
    use crate::economy::markets::InventoryBasis;

    let source = FileDataSource::new(flat_free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .and_then(|b| b.build())
        .unwrap();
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
    let from_node = markets.market_for_cell(from);
    let to_node = markets.market_for_cell(to);
    let groups = ctx.world.get_mut::<GroupTable>();
    let seller = groups.add_wholesaler(from_node);
    let buyer = groups.add_wholesaler(to_node);
    groups.cash[buyer as usize] = 100;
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
    let db = std::sync::Arc::make_mut(&mut ctx.services.database);
    db.config.contract_deposit_share = Fx::from_ratio(1, 2);
    ctx.world.get_mut::<ContractTable>().add(NewContract {
        seller,
        buyer,
        route: ContractRoute {
            from_cell: from as i32,
            to_cell: to as i32,
            from_node,
            to_node,
        },
        quantity: 4,
        unit_price: 10,
        end_turn: 1,
        prepaid: 20,
    });
    deliver_row(&mut ctx.world, &mut ctx.events, db, 0, 0);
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
    s: &Signer<'_>,
    (a, c): (i32, usize),
    nodes: &[i32],
    best: &mut (i64, ContractRoute),
) {
    let markets = s.markets();
    let min = s.db.config.contract_min_stock;
    let good = markets.cell_good[c];
    for &b in nodes.iter().filter(|&&b| b != a) {
        let Some(d) = markets.try_find_cell(b as usize, good) else {
            continue;
        };
        let gap = s.settled_price(b, d) - i64::from(markets.price[c]);
        let table = s.world.get::<ContractTable>();
        let contracted = (0..table.count())
            .any(|r| table.from_cell[r] == c as i32 && table.to_cell[r] == d as i32);
        let refused = s.sys.refused.contains(&refuse_key(c as i32, d as i32));
        let skip = gap <= best.0 || markets.owned_units(d) >= min || contracted || refused;
        if !skip && s.weekly_demand(b, d) >= 2 {
            *best = (
                gap,
                ContractRoute {
                    from_cell: c as i32,
                    to_cell: d as i32,
                    from_node: a,
                    to_node: b,
                },
            );
        }
    }
}

/// The scan as it was before the candidates were cached: every sign rescans every cell pair.
fn reference_gap(s: &Signer<'_>, nation: i32) -> Option<ContractRoute> {
    let purses = s.world.get::<PurseState>();
    let nodes = &purses.nation_nodes[nation as usize];
    let markets = s.markets();
    let min = s.db.config.contract_min_stock;
    let mut best = (0i64, ContractRoute::default());
    let cells = nodes.iter().flat_map(|&a| {
        let start = markets.market_cell_start[a as usize] as usize;
        let end = start + markets.market_cell_count[a as usize] as usize;
        (start..end).map(move |c| (a, c))
    });
    for (a, c) in cells.filter(|&(_, c)| markets.owned_units(c) >= min) {
        if s.anchor_of(a, c) - i64::from(markets.price[c]) > best.0 {
            reference_group(s, (a, c), nodes, &mut best);
        }
    }
    (best.0 > 0).then_some(best.1)
}

#[test]
fn cached_gap_scan_matches_the_plain_scan_through_signs_and_refusals() {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .and_then(|b| b.build())
        .expect("build");
    for _ in 0..WEEKS_PER_YEAR {
        sim.step().expect("step");
    }
    for c in &mut sim.context_mut().world.get_mut::<GroupTable>().cash {
        *c += 1_000_000;
    }
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let turn = ctx.turn();
    let seed = ctx.seed();
    let mut system = ContractSystem::default();
    let mut s = Signer {
        sys: &mut system,
        db: &db,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
        world: &mut ctx.world,
        events: &mut ctx.events,
        demand: DemandParams::from_config(&db.config),
        seed,
        turn,
        contracted: HashSet::new(),
        scan: None,
    };
    let table = s.world.get::<ContractTable>();
    for r in 0..table.count() {
        s.contracted
            .insert(route_key(table.from_cell[r], table.to_cell[r]));
    }
    let mut compared = 0;
    for n in 0..s.banks.nation_count(s.nodes) {
        for _ in 0..db.config.contracts_per_nation.max(8) * 2 {
            let expected = reference_gap(&s, n);
            let got = s.widest_gap(n);
            assert_eq!(expected, got, "nation {n} after {compared} scans");
            compared += 1;
            if !s.sign(n) {
                break;
            }
        }
    }
    assert!(compared > 5, "the run scanned: {compared}");
}
