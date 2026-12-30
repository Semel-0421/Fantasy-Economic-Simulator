//! History effects reuse closing and paid investment.
use super::{AppliedHistoryEvent, HistoryEvent, HistoryKind, RoadChange, RoadGain};
use crate::agents::production::seed::{needs_seed, seed_cost, SeedSite, SeedTaken};
use crate::agents::research::may_found;
use crate::agents::road_works::RoadPlan;
use crate::agents::start::demand::Region;
use crate::agents::start::methods::StartMethods;
use crate::agents::{
    facilities::closing::{can_close, close_facility},
    groups::*,
    investment,
    plots::{plot_for, Plot},
    share_capital::with_desk,
    FacilityTable, LandState,
};
use crate::context::SimContext;
use crate::economy::mining_rights::first_fee;
use crate::stats::Account;
use crate::world::{
    NodeBanks, NodeTable, RoadDistances, RouteTable, TileGround, TileRoads, TileWorks, Way,
    WorkHolder,
};
use fes_core::det::det_hash;
use fes_core::{DetRandom, IndustryTier};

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
                && facilities
                    .recipe_of(db, f)
                    .outputs
                    .iter()
                    .any(|l| matches!(db.good(l.good).base_key.as_str(), "ore" | "salt"))
                && can_close(&ctx.world, nodes, f)
        })
        .collect()
}
fn roads(ctx: &SimContext, region: &Region) -> Vec<usize> {
    let routes = ctx.services.get::<RouteTable>();
    // On tiles the event builds what a road there still lacks; else it makes a route shorter.
    let gains = |r: usize| match routes.on_tiles() {
        true => road_plan(ctx, r).is_some(),
        false => !routes.is_trail(r) && routes.travel_turns[r] > 1,
    };
    (0..routes.count())
        .filter(|&r| {
            gains(r)
                && routes.cost_per_unit[r] > 0
                && (region.nodes.contains(&routes.from[r]) || region.nodes.contains(&routes.to[r]))
        })
        .collect()
}
/// `None` where a road is whole or work on one is under way.
fn road_plan(ctx: &SimContext, route: usize) -> Option<RoadPlan> {
    let way = &ctx.services.get::<RouteTable>().entry(route)?.tiles;
    if ctx.world.get::<TileWorks>().is_road_begun(way) {
        return None;
    }
    RoadPlan::road(way, ctx.world.get(), &ctx.services.database.config)
}
/// Lays or paves the way at once; the nation where it starts keeps it.
fn build_road(ctx: &mut SimContext, route: usize) -> Option<RoadChange> {
    let plan = road_plan(ctx, route)?;
    let ground = TileGround::of(&ctx.services)?;
    let routes = ctx.services.get::<RouteTable>();
    let (from, to) = (routes.from[route], routes.to[route]);
    let holder = WorkHolder::Nation(ground.banks.nation_of(ground.nodes, from));
    let tiles = plan.tiles.clone();
    let work = ground.work(plan.kind, plan.tiles, holder, (from, to), ctx.turn());
    let (works, roads) = ctx.world.get2_mut::<TileWorks, TileRoads>();
    works.begin(work);
    works.finish(works.count() - 1, roads);
    let gain = RoadGain::Tiles(tiles);
    Some(RoadChange { from, to, gain })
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
    // Only investors with a former plot of their own need a separate quote.
    let mut sites = std::collections::BTreeMap::new();
    let closed = &ctx.world.get::<LandState>().closed;
    for g in investors {
        let owns = closed
            .iter()
            .any(|p| p.owner == Account::Group(g as i32) && region.nodes.contains(&p.node));
        let buyer = if owns { g as i32 } else { -1 };
        for def in &db.facilities {
            if def.state_owned || !may_found(&ctx.world, db, def, g as i32, nation) {
                continue;
            }
            let site = sites
                .entry((buyer, def.index))
                .or_insert_with(|| boom_sites(ctx, region, def, count, seed, buyer));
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
    buyer: i32,
) -> BoomSites {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get::<GroupTable>();
    let land = ctx.world.get::<LandState>();
    let mut places = Vec::new();
    let mut cost = 0;
    let mut projected_land = land.clone();
    let mut taken = SeedTaken::new();
    let seeded = seed && needs_seed(db, def.index);
    let methods = ctx.services.get::<StartMethods>();
    let method = methods.of(nodes.continent[region.city as usize], def.index);
    for &node in &region.nodes {
        if !investment::may_stand(def, nodes, node) {
            continue;
        }
        let site = SeedSite::new_at(&ctx.world, node, def.index, method.era);
        let Some(fee) = first_fee(&ctx.world, &ctx.services, site) else {
            continue; // no right for sale
        };
        let mut slots = land.offered(node as usize).min(count - places.len() as i32);
        if seeded {
            // As many as the lots in reach left by the batch's earlier places can seed.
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
            let plot = projected_land.quote_plot(
                &ctx.world,
                (nodes, &db.config),
                node,
                Account::Group(buyer),
            )?;
            cost += db.config.facility_value[tier]
                + db.config.facility_start_cash[tier]
                + plot.cost()
                + fee;
            match plot {
                Plot::Town { .. } => projected_land.used[node as usize] += 1,
                Plot::Own { at } | Plot::Former { at, .. } => {
                    projected_land.closed.remove(at);
                }
            }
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
            if ctx.services.get::<RouteTable>().on_tiles() {
                applied.roads.push(build_road(ctx, r)?);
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
                from: routes.from[r],
                to: routes.to[r],
                gain: RoadGain::Route {
                    way: if routes.is_water(r) {
                        Way::Water
                    } else {
                        Way::Land
                    },
                    cost: routes.cost_per_unit[r],
                    turns: routes.travel_turns[r],
                },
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
            let with = (nodes, &db.config);
            let Some(plot) = plot_for(&ctx.world, with, node, Account::Group(group)) else {
                break;
            };
            let methods = ctx.services.get::<StartMethods>();
            let founding = investment::Founding {
                node,
                group,
                def_index,
                method: methods.of(nodes.continent[node as usize], def_index),
                equipped: true,
                plot,
                cost: db.config.facility_value[tier] + db.config.facility_start_cash[tier],
                opens: ctx.turn(),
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
            plan = boom_sites(
                ctx,
                region,
                &db.facilities[def_index as usize],
                rest,
                true,
                group,
            )
            .filter(|&(cost, _)| cost <= cash)
            .map(|(_, places)| places);
        }
    }
    facilities
}

#[cfg(test)]
#[path = "effects_era_tests.rs"]
mod era_tests;

#[cfg(test)]
#[path = "effects_seed_tests.rs"]
mod seed_tests;

#[cfg(test)]
#[path = "effects_tile_tests.rs"]
mod tile_tests;
