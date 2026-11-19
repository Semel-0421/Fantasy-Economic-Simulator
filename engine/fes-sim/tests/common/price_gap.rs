//! The price-gap measure of the economy-flow success test, shared by `economy_health` (year 3) and
//! `living_start` (the player's arrival).
use fes_core::{QualityGrade, WorldLevel};
use fes_data::defs::GoodStage;
use fes_sim::economy::MarketStore;
use fes_sim::world::extras::NodeTolls;
use fes_sim::world::nodes::NodeTable;
use fes_sim::world::routes::RouteTable;

pub fn allowed_gap(
    per_unit: f64,
    toll: f64,
    base_fee: f64,
    trip_upkeep: f64,
    lot: f64,
    spread: f64,
    dearer: f64,
) -> f64 {
    per_unit + toll + (base_fee + trip_upkeep) / lot + spread * dearer
}

/// Price gaps between cities a road joins (spec section 9), read at the end of year 3. An entry is
/// a (city pair, raw good both markets carry); it passes when the gap is no wider than what a
/// merchant weighs per unit for the hop plus the traders' margin: the route's per-unit charge, the
/// destination's toll (tariff plus the specialty surcharge, on the dearer end's price), the route's
/// base fee and trip upkeep spread over a typical lot (a cart of the middle merchant level, by
/// the good's weight and size) and `trader_spread` of the dearer price. A cart costs 1.0 of the
/// route's figures (`merchants.vehicle1.cost_permille` 1000). Returns the (passed, checked) entries
/// and the keys of the goods that failed in some pair.
pub fn price_gap(sim: &fes_sim::simulation::Simulation) -> (usize, usize, Vec<String>) {
    let ctx = sim.context();
    let (nodes, routes, tolls, m) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<RouteTable>(),
        ctx.services.get::<NodeTolls>(),
        ctx.world.get::<MarketStore>(),
    );
    let db = &ctx.services.database;
    let share = |raw: i64| raw as f64 / fes_core::Fx::ONE_RAW as f64;
    let spread = share(db.config.trader_spread.raw());
    let raws: Vec<i32> = (0..db.base_good_count() as i32)
        .filter(|&b| {
            let id = fes_core::GoodId(b * QualityGrade::COUNT as i32 + QualityGrade::Mid as i32);
            db.good(id).stage == GoodStage::Raw
        })
        .collect();
    let price_of = |node: usize, base: i32| -> Option<f64> {
        let (start, count) = (
            m.market_cell_start[node] as usize,
            m.market_cell_count[node] as usize,
        );
        (start..start + count)
            .find(|&c| {
                m.cell_good[c] == base * QualityGrade::COUNT as i32 + QualityGrade::Mid as i32
            })
            .map(|c| f64::from(m.price[c]))
    };
    let lot_of = |base: i32| -> f64 {
        let g = db.good(fes_core::GoodId(base * QualityGrade::COUNT as i32));
        let by_weight = db.config.merchant_max_weight[2] / i64::from(g.traits.weight.max(1));
        let by_size = db.config.merchant_max_size[2] / i64::from(g.traits.size.max(1));
        by_weight.min(by_size).max(1) as f64
    };
    let mut seen = std::collections::BTreeSet::new();
    let (mut passed, mut checked) = (0, 0);
    let mut failing = std::collections::BTreeSet::new();
    for r in 0..routes.count() {
        let (a, b) = (routes.from[r] as usize, routes.to[r] as usize);
        if nodes.level_of(a as i32) != WorldLevel::City
            || nodes.level_of(b as i32) != WorldLevel::City
            || !seen.insert((a.min(b), a.max(b)))
        {
            continue;
        }
        let per_unit = f64::from(routes.cost_per_unit[r]);
        let base_fee = f64::from(routes.base_fee[r]);
        let trip_upkeep = db.config.merchant_upkeep[2] as f64 * routes.travel_turns[r] as f64;
        for &base in &raws {
            let (Some(pa), Some(pb)) = (price_of(a, base), price_of(b, base)) else {
                continue;
            };
            // The dearer end is the destination; its toll applies.
            let (hi, to) = if pa >= pb { (pa, a) } else { (pb, b) };
            let toll = hi * (share(tolls.tariff[to]) + share(tolls.specialty_surcharge[to]));
            let allowed = allowed_gap(
                per_unit,
                toll,
                base_fee,
                trip_upkeep,
                lot_of(base),
                spread,
                hi,
            );
            checked += 1;
            if (pa - pb).abs() <= allowed {
                passed += 1;
            } else {
                let id = fes_core::GoodId(base * QualityGrade::COUNT as i32);
                failing.insert(db.good(id).base_key.clone());
            }
        }
    }
    (passed, checked, failing.into_iter().collect())
}
