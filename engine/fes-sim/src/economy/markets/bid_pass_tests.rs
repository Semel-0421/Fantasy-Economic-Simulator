use super::*;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn world() -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

/// Every node with a wholesaler, with its last one (the dealer the merchant pass bids for).
fn dealers(ctx: &SimContext) -> Vec<(i32, i32)> {
    let groups = ctx.world.get::<GroupTable>();
    let mut last = std::collections::BTreeMap::new();
    for group in 0..groups.count() {
        if groups.kind[group] == KIND_WHOLESALER && groups.node[group] >= 0 {
            last.insert(groups.node[group], group as i32);
        }
    }
    last.into_iter().collect()
}

fn single_bids(ctx: &SimContext, node: i32, dealer: i32) -> Vec<(usize, WholesaleBids)> {
    let markets = ctx.world.get::<MarketStore>();
    let start = markets.market_cell_start[node as usize] as usize;
    let end = start + markets.market_cell_count[node as usize] as usize;
    (start..end)
        .filter_map(|cell| WholesaleBids::at(ctx, node, cell, dealer).map(|bids| (cell, bids)))
        .collect()
}

#[test]
fn node_bids_match_single_bids_in_either_target_order() {
    let mut sim = world();
    let mut curve = CurveMemo::default();
    let (mut priced, mut reused) = (0, 0);
    for _ in 0..8 {
        sim.step().unwrap();
        let ctx = sim.context();
        let mut order = dealers(ctx);
        let targets: Vec<i32> = order.iter().map(|&(node, _)| node).collect();
        for _ in 0..2 {
            let pass = WholesaleBidPass::build(ctx, &targets);
            let mut scratch = pass.scratch(ctx, &mut curve);
            for &(node, dealer) in &order {
                let mut bids = Vec::new();
                pass.node_bids(ctx, &mut scratch, node, dealer, &mut bids);
                assert_eq!(bids, single_bids(ctx, node, dealer), "node {node}");
                priced += bids.len();
            }
            reused += scratch.retail.orders_reused();
            order.reverse();
        }
    }
    assert!(priced > 0, "no cell was priced");
    assert!(reused > 0, "no order was read back from the pass");
}

#[test]
fn a_second_pass_over_a_changed_world_starts_from_nothing() {
    let mut sim = world();
    let mut curve = CurveMemo::default();
    let mut seen = Vec::new();
    for _ in 0..4 {
        sim.step().unwrap();
        let ctx = sim.context();
        let order = dealers(ctx);
        let targets: Vec<i32> = order.iter().map(|&(node, _)| node).collect();
        let pass = WholesaleBidPass::build(ctx, &targets);
        let mut scratch = pass.scratch(ctx, &mut curve);
        assert_eq!(scratch.retail.orders_reused(), 0);
        let mut bids = Vec::new();
        for &(node, dealer) in &order {
            pass.node_bids(ctx, &mut scratch, node, dealer, &mut bids);
        }
        let single: Vec<_> = order
            .iter()
            .flat_map(|&(node, dealer)| single_bids(ctx, node, dealer))
            .collect();
        assert_eq!(bids, single);
        seen.push(bids);
    }
    assert!(seen.windows(2).any(|pair| pair[0] != pair[1]));
}

/// `target_bids` over every dealer node of `sim` as `workers` workers price it.
fn bids_with(sim: &mut Simulation, workers: usize) -> Vec<(usize, WholesaleBids)> {
    sim.set_workers(workers);
    let ctx = sim.context();
    let order = dealers(ctx);
    let targets: Vec<i32> = order.iter().map(|&(node, _)| node).collect();
    let mut by_node = vec![-1; ctx.services.get::<NodeTable>().count()];
    for &(node, dealer) in &order {
        by_node[node as usize] = dealer;
    }
    assert!(targets.len() > 8, "too few dealer nodes to share out");
    let used = ctx.services.fork_join.workers_for(targets.len());
    assert_eq!(used, workers.min(targets.len()), "workers for the targets");
    let mut curves: Vec<CurveMemo> = (0..used).map(|_| CurveMemo::default()).collect();
    let pass = WholesaleBidPass::build(ctx, &targets);
    let mut evaluators: Vec<_> = curves
        .iter_mut()
        .map(|curve| pass.scratch(ctx, curve))
        .collect();
    pass.target_bids(ctx, &mut evaluators, &targets, &by_node)
}

#[test]
fn target_bids_are_the_same_for_any_worker_count() {
    let mut sim = world();
    let mut priced = 0;
    for _ in 0..6 {
        sim.step().unwrap();
        let ctx = sim.context();
        let single: Vec<_> = dealers(ctx)
            .into_iter()
            .flat_map(|(node, dealer)| single_bids(ctx, node, dealer))
            .collect();
        for workers in [1, 2, 3, 8] {
            assert_eq!(bids_with(&mut sim, workers), single, "{workers} workers");
        }
        priced += single.len();
    }
    assert!(priced > 0, "no cell was priced");
}

#[test]
fn turns_are_the_same_for_any_worker_count() {
    let mut serial = world();
    serial.set_workers(1);
    let mut parallel = world();
    parallel.set_workers(5);
    for turn in 0..10 {
        assert_eq!(serial.step().unwrap(), parallel.step().unwrap());
        assert_eq!(serial.world_hash(), parallel.world_hash(), "turn {turn}");
    }
    assert!(serial.save() == parallel.save(), "the saves differ");
}
