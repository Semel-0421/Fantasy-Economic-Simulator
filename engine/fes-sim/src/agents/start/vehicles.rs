//! Vehicle demand of the living start: goods merchants buy, not households. Each automated
//! merchant group that rides a cart or a wagon replaces it at the engine's wear rate
//! (`merchants.vehicle_wear_permille`, a tenth a year by default: a worn vehicle drops a step and
//! the group orders the better one back, `agents.merchant_vehicles`). So a continent wants, per
//! week, groups x wear / 52 vehicles of each kind, rounded up and never below one, which also
//! guarantees every vehicle good of the era a maker on every continent (`keep_makers`).
use super::demand::Region;
use crate::agents::merchant_vehicles::{start_vehicle_good, CART, WAGON};
use crate::agents::merchants::AgentTable;
use crate::world::NodeTable;
use fes_core::Fx;
use fes_data::database::GameDatabase;

/// Adds the weekly vehicle demand to `out` (`[region * goods + base good]`), in the region of the
/// continent that has most groups riding that vehicle (the first on a tie).
pub(super) fn add_demand(
    db: &GameDatabase,
    nodes: &NodeTable,
    regions: &[Region],
    seed: u64,
    goods: usize,
    out: &mut [i64],
) {
    let table = AgentTable::spawn(nodes, db, seed);
    let continents = nodes.continent_count() as usize;
    let mut region_of = vec![usize::MAX; nodes.count()];
    for (r, region) in regions.iter().enumerate() {
        for &n in &region.nodes {
            region_of[n as usize] = r;
        }
    }
    for kind in [CART, WAGON] {
        let Some(good) = start_vehicle_good(db, kind) else {
            continue;
        };
        let base = db.goods[good as usize].id.base_index() as usize;
        // groups per region riding this vehicle
        let mut groups = vec![0i64; regions.len()];
        for a in 0..table.count() {
            let r = region_of[table.home[a] as usize];
            if table.vehicle[a] == kind && r != usize::MAX {
                groups[r] += 1;
            }
        }
        for c in 0..continents {
            let own: Vec<usize> = (0..regions.len())
                .filter(|&r| nodes.continent[regions[r].city as usize] as usize == c)
                .collect();
            let Some(&first) = own.first() else {
                continue;
            };
            let total: i64 = own.iter().map(|&r| groups[r]).sum();
            let busiest =
                own.iter().copied().fold(
                    first,
                    |best, r| if groups[r] > groups[best] { r } else { best },
                );
            let wear = db.config.merchant_vehicle_wear.raw();
            let per_year = total * wear;
            let weekly = (per_year + 52 * Fx::ONE_RAW - 1) / (52 * Fx::ONE_RAW);
            out[busiest * goods + base] += weekly.max(1);
        }
    }
}
