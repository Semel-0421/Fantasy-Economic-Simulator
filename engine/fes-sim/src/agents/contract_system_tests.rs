//! The cached gap scan of a signing run against the plain scan it replaces, step by step.
use super::*;
use crate::agents::groups::GroupTable;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::FileDataSource;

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
        let skip = gap <= best.0 || markets.stock[d] >= min || contracted || refused;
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
    for (a, c) in cells.filter(|&(_, c)| markets.stock[c] >= min) {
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
