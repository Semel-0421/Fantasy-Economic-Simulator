//! Materialize the demand solver's placements on eligible nodes, preferring free tier slots.
use super::demand::{regions, solve, Region};
use crate::agents::facilities::{FacilityTable, NewFacility};
use crate::agents::places::allowed;
use crate::world::{NodeTable, WorldState};
use fes_core::{IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;

/// Primaries use village land; workshops and services use the city's core.
pub(super) fn is_site(def: &FacilityDef, nodes: &NodeTable, node: i32) -> bool {
    let level = if def.tier == IndustryTier::Primary {
        WorldLevel::Village
    } else {
        WorldLevel::City
    };
    nodes.level_of(node) == level && allowed(def, nodes, node)
}

pub(super) fn sites(def: &FacilityDef, nodes: &NodeTable, region: &Region) -> Vec<i32> {
    let here = region.nodes.iter().copied();
    here.filter(|&n| is_site(def, nodes, n)).collect()
}

pub(crate) fn sized(nodes: &NodeTable, db: &GameDatabase, world: &WorldState) -> FacilityTable {
    let (_, placements) = solve(db, nodes, world, db.era());
    let regions = regions(nodes);
    let mut rows = Vec::new();
    let mut used = vec![[0; 3]; nodes.count()];
    for p in placements {
        let def = &db.facilities[p.facility_def as usize];
        let tier = def.tier as usize;
        let sites = sites(def, nodes, &regions[p.region]);
        for _ in 0..p.count {
            let node = *sites
                .iter()
                .min_by_key(|&&n| {
                    let n = n as usize;
                    let slots = db.config.producers_per_node[nodes.level[n] as usize][tier];
                    (used[n][tier] >= slots, used[n][tier], n)
                })
                .expect("the solver places only on eligible terrain");
            used[node as usize][tier] += 1;
            rows.push(NewFacility {
                level: p.level,
                ..NewFacility::at_start(db, def, node, p.method)
            });
        }
    }
    rows.into_iter().collect()
}
