//! `preview_queued` on the full-scale world (Plan 6 Task 9): with several orders queued, repeated
//! previews agree and leave the world hash unchanged.
#![cfg(feature = "scenario")]
#[path = "preview_fullscale/allocations.rs"]
mod allocations;
mod scenario_play;
#[global_allocator]
static ALLOCATOR: allocations::Counting = allocations::Counting;

use fes_sim::commands::licenses::BuyTradeLicense;
use fes_sim::commands::trade::BuyGoods;
use scenario_play::*;

#[test]
fn repeated_previews_with_queued_orders_change_nothing() {
    let (mut sim, _) = allocations::measure("build scenario", || start(def("s3_licences_abroad")));
    let initial_probe = BuyGoods {
        good: good(&sim, "solith_jewellery"),
        quantity: 2,
        pay_from_deposit: false,
    };
    let (_, retained) =
        allocations::measure("first preview", || sim.preview_queued(&initial_probe));
    println!("preview retained bytes: {retained}");
    order(&mut sim, Box::new(BuyTradeLicense { kind: -1 }));
    let g = good(&sim, "solith_jewellery");
    for _ in 0..3 {
        buy(&mut sim, g, 3);
    }
    let probe = BuyGoods {
        good: g,
        quantity: 2,
        pay_from_deposit: false,
    };
    let (hash, _) = allocations::measure("world hash", || sim.world_hash());
    println!("preview_fullscale hash: {hash}");
    // Re-recorded in economy-flow Task 8a: the markets section grew by the consigned columns (version 3).
    // Re-recorded in Task 8b: village raws sell at the town, so the full-scale world's layout and stocks changed.
    // Re-recorded in Task 8c: the cap on consigned surplus (markets version 4), then inputs and aids
    // reaching up the chain and hand tools as a common good (full-scale data changed).
    // Re-recorded in living-start Task 2b: populations and demand weights divided by 28.
    // Re-recorded in living-start Task 5: the saved player-arrival marker (turn 33).
    // Re-recorded in living-start Task 8: the living start is the default (20 weeks of prehistory).
    // Re-recorded in the Task 8 fix round: the start sizes vehicle demand (a cartwright per continent).
    // Re-recorded in living-start Task 9: households buy up the chain.
    // Re-recorded in the Task 9 fix round: households settle reach purchases in the same turn.
    // Re-recorded in Task 10: inputs accept any grade; full-scale opening supply covers its balances.
    // Task 10 fix 1 restores the legacy input haul charges.
    // Task 11b improves facility cash retention with utilisation wages; this hash pins the changed world.
    // Final fixes improve paid delivery, aid grades and road charges; the hash itself has no better/worse ordering.
    // Re-recorded in economy-flow Task 9: scenario 3 starts in k0n0r0c0 after 36 warm-up weeks and trades
    // jewellery. Only 12 units are stocked there, so the probes are 2 units and the queued buys 3 x 3 (the
    // salt of 3 x 10 used before is not stocked in k0n0r0c0).
    // Forecast output-market fix: makers plan at the market they sell to; the hash pins the changed
    // world (no better/worse ordering).
    // Bulk trade (DEC-139): wagons pay less per unit, the node cap counts processors only; the hash pins the changed
    // world (no better/worse ordering).
    // The statistics-office migration changes the warm-up economy's cash settlements.
    assert_eq!(hash, 8_783_302_686_254_285_031);
    let (first, _) = allocations::measure("queued preview", || sim.preview_queued(&probe));
    for _ in 0..3 {
        assert_eq!(sim.preview_queued(&probe), first);
        assert_eq!(
            sim.world_hash(),
            hash,
            "a preview leaves the world as it was"
        );
    }
    assert_eq!(first.error, None);
    let (bytes, _) = allocations::measure("save", || sim.save());
    let source = fes_data::FileDataSource::new(fes_core::testing::fullscale_data_dir());
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    let map = fes_data::MapDef::load(&source).unwrap();
    let (loaded, _) = allocations::measure("load", || {
        fes_sim::Simulation::load(db, map, &bytes).unwrap()
    });
    assert_eq!(loaded.world_hash(), hash);
    assert!(retained <= 20_000_000, "preview retained {retained} bytes");
}
