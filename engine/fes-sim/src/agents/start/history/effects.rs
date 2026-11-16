//! History effects reuse closing and paid investment; routes retain their stable ids.
use super::{AppliedHistoryEvent, HistoryEvent, HistoryKind, RoadChange};
use crate::agents::start::demand::Region;
use crate::agents::{
    asset_prices::land_price, facilities::OWNER_NPC, groups::*, investment, AssetMarkets,
    FacilityTable, LandState, NpcLoanTable,
};
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable, RoadDistances, RouteTable};
use fes_core::det::det_hash;
use fes_core::{DetRandom, IndustryTier};

fn sources(ctx: &SimContext, region: &Region) -> Vec<usize> {
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| {
            let def = &db.facilities[facilities.def_index[f] as usize];
            facilities.level[f] > 0
                && facilities.owner[f] == OWNER_NPC
                && region.nodes.contains(&facilities.node[f])
                && ctx.world.get::<NpcLoanTable>().find(f as i32).is_none()
                && def.tier == IndustryTier::Primary
                && db.recipes[def.recipe]
                    .outputs
                    .iter()
                    .any(|l| matches!(db.good(l.good).base_key.as_str(), "ore" | "salt"))
        })
        .collect()
}
fn roads(ctx: &SimContext, region: &Region) -> Vec<usize> {
    let routes = ctx.services.get::<RouteTable>();
    (0..routes.count())
        .filter(|&r| {
            routes.travel_turns[r] > 1
                && routes.cost_per_unit[r] > 0
                && (region.nodes.contains(&routes.from[r]) || region.nodes.contains(&routes.to[r]))
        })
        .collect()
}
/// A feasible paid batch, all of the same trade and group, without borrowing or minting.
fn boom(ctx: &SimContext, region: &Region, count: i32) -> Option<(i32, i32, Vec<i32>)> {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(nodes, region.city);
    let groups = ctx.world.get::<GroupTable>();
    let mut investors: Vec<_> = (0..groups.count())
        .filter(|&g| {
            groups.is_player[g] == 0
                && ((groups.kind[g] == KIND_PRIVATE_ENTERPRISE
                    && region.nodes.contains(&groups.node[g]))
                    || (matches!(groups.kind[g], KIND_COMPANY | KIND_STATE_ENTERPRISE)
                        && ctx
                            .services
                            .get::<NodeBanks>()
                            .nation_of(nodes, groups.node[g])
                            == nation))
        })
        .collect();
    investors.sort_by_key(|&g| (std::cmp::Reverse(groups.cash[g]), g));
    for g in investors {
        for def in &db.facilities {
            if def.state_owned {
                continue;
            }
            let Some((cost, places)) = boom_sites(ctx, region, def, count) else {
                continue;
            };
            if cost <= groups.cash[g] {
                return Some((g as i32, def.index, places));
            }
        }
    }
    None
}

fn boom_sites(
    ctx: &SimContext,
    region: &Region,
    def: &fes_data::defs::FacilityDef,
    count: i32,
) -> Option<(i64, Vec<i32>)> {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get::<GroupTable>();
    let land = ctx.world.get::<LandState>();
    let households = ctx.world.get::<crate::economy::HouseholdState>();
    let mut places = Vec::new();
    let mut cost = 0;
    let mut projected_land = land.clone();
    for &node in &region.nodes {
        if !investment::may_stand(def, nodes, node) {
            continue;
        }
        let slots = land.free(node as usize).min(count - places.len() as i32);
        if slots <= 0 {
            continue;
        }
        let tier = def.tier as usize;
        // Price each successive plot at its new scarcity, as investment does.
        for _ in 0..slots {
            let premium = ctx
                .world
                .get::<AssetMarkets>()
                .property_premium(nodes, node);
            let plot = premium
                .mul_int(projected_land.fundamental(nodes, households, &db.config, node as usize))
                .max(1);
            cost += db.config.facility_value[tier] + db.config.facility_start_cash[tier] + plot;
            projected_land.used[node as usize] += 1;
        }
        if !groups
            .node
            .iter()
            .enumerate()
            .any(|(i, &n)| n == node && groups.kind[i] == KIND_PRIVATE_ENTERPRISE)
        {
            cost += db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        }
        places.extend(std::iter::repeat_n(node, slots as usize));
        if places.len() == count as usize {
            break;
        }
    }
    (places.len() == count as usize).then_some((cost, places))
}
pub(super) fn can_apply(ctx: &SimContext, kind: HistoryKind, region: &Region) -> bool {
    match kind {
        HistoryKind::CropFailure => true,
        HistoryKind::WorkedOutMine => !sources(ctx, region).is_empty(),
        HistoryKind::NewRoad => !roads(ctx, region).is_empty(),
        HistoryKind::Boom => boom(ctx, region, 2).is_some(),
    }
}
pub(super) fn apply(
    ctx: &mut SimContext,
    event: HistoryEvent,
    region: &Region,
) -> Option<AppliedHistoryEvent> {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = db.history_events.iter().find(|d| d.kind == event.kind)?;
    let nodes = ctx.services.get::<NodeTable>();
    let mut rng = DetRandom::for_key(
        ctx.seed(),
        event.turn,
        det_hash::of("history"),
        nodes.continent[event.node as usize],
        event.region as u32,
    );
    let mut applied = AppliedHistoryEvent {
        event,
        turn: ctx.turn(),
        facilities: Vec::new(),
        roads: Vec::new(),
        multiplier_permille: def.multiplier_permille,
        duration_weeks: def.duration_weeks,
    };
    match event.kind {
        HistoryKind::CropFailure => {}
        HistoryKind::WorkedOutMine => {
            let candidates = sources(ctx, region);
            let &f = candidates.get(rng.next_int(candidates.len() as i32) as usize)?;
            crate::agents::income_tax::close_facility(
                &mut ctx.world,
                &mut ctx.events,
                ctx.services.get::<NodeTable>(),
                applied.turn,
                f,
            );
            applied.facilities.push(f as i32);
        }
        HistoryKind::NewRoad => {
            let candidates = roads(ctx, region);
            let &r = candidates.get(rng.next_int(candidates.len() as i32) as usize)?;
            let routes = ctx.services.get_mut::<RouteTable>();
            // One directed route; integral weeks have a floor of one.
            routes.cost_per_unit[r] = (i64::from(routes.cost_per_unit[r])
                * i64::from(def.multiplier_permille)
                / 1000) as i32;
            routes.travel_turns[r] = ((i64::from(routes.travel_turns[r])
                * i64::from(def.multiplier_permille)
                / 1000) as i32)
                .max(1);
            applied.roads.push(RoadChange {
                route: r,
                cost: routes.cost_per_unit[r],
                turns: routes.travel_turns[r],
            });
            let reach = RoadDistances::build(
                ctx.services.get::<NodeTable>(),
                ctx.services.get::<RouteTable>(),
                ctx.services.get::<RoadDistances>().max_turns(),
            );
            *ctx.services.get_mut::<RoadDistances>() = reach;
        }
        HistoryKind::Boom => {
            applied.facilities = apply_boom(ctx, region, def, &mut rng)?;
        }
    }
    Some(applied)
}

fn apply_boom(
    ctx: &mut SimContext,
    region: &Region,
    def: &fes_data::history_events::HistoryEffectDef,
    rng: &mut DetRandom,
) -> Option<Vec<i32>> {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let mut facilities = Vec::new();
    let count = rng.next_int_range(def.facilities_min, def.facilities_max + 1);
    let (group, def_index, places) =
        boom(ctx, region, count).or_else(|| boom(ctx, region, def.facilities_min))?;
    for node in places {
        let nodes = ctx.services.get::<NodeTable>();
        let tier = db.facilities[def_index as usize].tier as usize;
        let cost = db.config.facility_value[tier]
            + db.config.facility_start_cash[tier]
            + land_price(&ctx.world, nodes, &db.config, node as usize);
        ctx.world.get_mut::<GroupTable>().cash[group as usize] -= cost;
        let f = investment::found_facility(
            &mut ctx.world,
            &mut ctx.events,
            &db,
            nodes,
            investment::Founding {
                node,
                group,
                def_index,
                cost,
            },
        );
        facilities.push(f as i32);
    }
    Some(facilities)
}
