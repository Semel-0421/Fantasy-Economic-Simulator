//! History effects reuse closing and paid investment; routes retain their stable ids.
use super::{AppliedHistoryEvent, HistoryEvent, HistoryKind, RoadChange};
use crate::agents::production::seed::{needs_seed, seed_cost, SeedSite, SeedTaken};
use crate::agents::start::demand::Region;
use crate::agents::{
    asset_prices::land_price,
    facilities::closing::{can_close, close_facility},
    groups::*,
    investment,
    share_capital::with_desk,
    tile_works::{keeper, pave},
    AssetMarkets, FacilityTable, LandState,
};
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable, RoadDistances, RouteTable, TileRoads};
use fes_core::det::det_hash;
use fes_core::{DetRandom, IndustryTier};
use fes_data::RoadGrade;

fn sources(ctx: &SimContext, region: &Region) -> Vec<usize> {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| {
            let def = &db.facilities[facilities.def_index[f] as usize];
            facilities.level[f] > 0
                && region.nodes.contains(&facilities.node[f])
                && def.tier == IndustryTier::Primary
                && db.recipes[def.recipe]
                    .outputs
                    .iter()
                    .any(|l| matches!(db.good(l.good).base_key.as_str(), "ore" | "salt"))
                && can_close(&ctx.world, nodes, f)
        })
        .collect()
}
fn roads(ctx: &SimContext, region: &Region) -> Vec<usize> {
    let routes = ctx.services.get::<RouteTable>();
    let tiles = ctx.world.try_get::<TileRoads>();
    let unpaved =
        |&tile: &u32| tiles.is_some_and(|roads| roads.grade(tile as usize) < RoadGrade::Paved);
    // On tiles the event paves a road; else it makes a route shorter and cheaper.
    let gains = |r: usize| match routes.entry(r) {
        Some(entry) => entry.tiles.iter().any(unpaved),
        None => !routes.on_tiles() && routes.travel_turns[r] > 1,
    };
    (0..routes.count())
        .filter(|&r| {
            !routes.is_trail(r)
                && gains(r)
                && routes.cost_per_unit[r] > 0
                && (region.nodes.contains(&routes.from[r]) || region.nodes.contains(&routes.to[r]))
        })
        .collect()
}
/// A feasible paid batch, all of the same trade and group, without borrowing or minting.
/// With `seed`, a type with seed stands only where its seed is in reach, and pays for it; the
/// batch's places are quoted together, so two never count the same lots (user rule 2026-12-22).
fn boom(ctx: &SimContext, region: &Region, count: i32, seed: bool) -> Option<(i32, i32, Vec<i32>)> {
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
    // A type's places and cost are the same for every investor: priced once, when first asked.
    let mut sites: Vec<Option<BoomSites>> = vec![None; db.facilities.len()];
    for g in investors {
        for (def, site) in db.facilities.iter().zip(&mut sites) {
            if def.state_owned {
                continue;
            }
            let site = site.get_or_insert_with(|| boom_sites(ctx, region, def, count, seed));
            if let Some((_, places)) = site.as_ref().filter(|(cost, _)| *cost <= groups.cash[g]) {
                return Some((g as i32, def.index, places.clone()));
            }
        }
    }
    None
}

/// A type's batch in a region: its cost and its places, or none where it does not fit.
type BoomSites = Option<(i64, Vec<i32>)>;

fn boom_sites(
    ctx: &SimContext,
    region: &Region,
    def: &fes_data::defs::FacilityDef,
    count: i32,
    seed: bool,
) -> BoomSites {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get::<GroupTable>();
    let land = ctx.world.get::<LandState>();
    let households = ctx.world.get::<crate::economy::HouseholdState>();
    let mut places = Vec::new();
    let mut cost = 0;
    let mut projected_land = land.clone();
    let mut taken = SeedTaken::new();
    let seeded = seed && needs_seed(db, def.index);
    for &node in &region.nodes {
        if !investment::may_stand(def, nodes, node) {
            continue;
        }
        let mut slots = land.free(node as usize).min(count - places.len() as i32);
        if seeded {
            // As many as the lots in reach left by the batch's earlier places can seed.
            let site = SeedSite::new_at(&ctx.world, node, def.index);
            let quotes = (0..slots)
                .map_while(|_| seed_cost(&ctx.world, &ctx.services, db, site, &mut taken));
            let (held, seed) = quotes.fold((0, 0), |(held, sum), quote| (held + 1, sum + quote));
            cost += seed;
            slots = held;
        }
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
                .max(fes_data::money::LEAST_LAND_PRICE);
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
        HistoryKind::Boom => boom(ctx, region, 2, false).is_some(),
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
            with_desk(ctx, |desk| close_facility(desk, f));
            applied.facilities.push(f as i32);
        }
        HistoryKind::NewRoad => {
            let candidates = roads(ctx, region);
            let &r = candidates.get(rng.next_int(candidates.len() as i32) as usize)?;
            let routes = ctx.services.get::<RouteTable>();
            if routes.on_tiles() {
                // `agents.tile_works` writes it to the tiles, which are saved.
                let owner = keeper(&ctx.services, routes.from[r]);
                pave(&mut ctx.world, routes, r, owner);
                return Some(applied);
            }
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
    let count = rng.next_int_range(def.facilities_min, def.facilities_max + 1);
    let (group, def_index, places) =
        boom(ctx, region, count, true).or_else(|| boom(ctx, region, def.facilities_min, true))?;
    let facilities = found_places(ctx, region, (group, def_index), places);
    (!facilities.is_empty()).then_some(facilities)
}

/// Founds `places` for `group`, all of type `def_index`, each checked again by `found_facility`.
/// `boom_sites` prices every founding as `found_facility` checks it (plots in turn, the batch's
/// seed ledger, each node's family stake), so none fails on a fresh plan. Should one fail, the
/// rest goes to other places of the same type for the same group, never another type; when no
/// such places are left the boom keeps what it founded, which may be fewer than planned.
fn found_places(
    ctx: &mut SimContext,
    region: &Region,
    (group, def_index): (i32, i32),
    places: Vec<i32>,
) -> Vec<i32> {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let target = places.len();
    let mut facilities = Vec::new();
    let mut plan = Some(places);
    while let Some(places) = plan.take() {
        let before = facilities.len();
        for node in places {
            let nodes = ctx.services.get::<NodeTable>();
            let tier = db.facilities[def_index as usize].tier as usize;
            let cost = db.config.facility_value[tier]
                + db.config.facility_start_cash[tier]
                + land_price(&ctx.world, nodes, &db.config, node as usize);
            let founding = investment::Founding {
                node,
                group,
                def_index,
                cost,
            };
            let world = (&mut ctx.world, &mut ctx.events);
            let Some(f) = investment::found_facility(world, (&db, &ctx.services), founding) else {
                break;
            };
            facilities.push(f as i32);
        }
        if facilities.len() < target && facilities.len() > before {
            let rest = (target - facilities.len()) as i32;
            let cash = ctx.world.get::<GroupTable>().cash[group as usize];
            plan = boom_sites(ctx, region, &db.facilities[def_index as usize], rest, true)
                .filter(|&(cost, _)| cost <= cash)
                .map(|(_, places)| places);
        }
    }
    facilities
}

#[cfg(test)]
#[path = "effects_seed_tests.rs"]
mod seed_tests;
