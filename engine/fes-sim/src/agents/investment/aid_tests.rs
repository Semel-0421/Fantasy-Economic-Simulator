//! Aid redesign 5.2 in the investor: a recipe is valued at the better of aided and unaided, and a
//! farm needs only a week of its seed on the market.
use super::cap_tests::with_investor;
use super::*;
use crate::agents::orders::DemandForecast;
use crate::agents::production::lines::{find_nearest_market, OutputMarkets};
use crate::economy::MarketStore;
use crate::Simulation;
use fes_core::GoodId;
use fes_data::defs::{AidKind, RecipeDef, RecipeLine};

pub(crate) fn world() -> Simulation {
    crate::stats::journal_tests::fixture()
}

/// The node of the first facility: where the tests price goods.
pub(crate) fn node(sim: &Simulation) -> i32 {
    sim.world().get::<FacilityTable>().node[0]
}

fn cell_of(sim: &Simulation, good: i32) -> Option<usize> {
    let markets = sim.world().get::<MarketStore>();
    find_nearest_market(
        sim.context().services.get::<NodeTable>(),
        markets,
        node(sim),
        good,
    )
    .map(|(_, cell)| cell)
}

fn set_price(sim: &mut Simulation, good: i32, price: i32) {
    if let Some(cell) = cell_of(sim, good) {
        sim.context_mut().world.get_mut::<MarketStore>().price[cell] = price;
    }
}

/// The first facility type whose recipe has an aid of `kind` and whose outputs all sell nearby.
pub(crate) fn def_with(sim: &Simulation, kind: AidKind) -> FacilityDef {
    def_where(sim, kind, |_| true)
}

/// `def_with`, of a recipe that also passes `keep`.
fn def_where(sim: &Simulation, kind: AidKind, keep: impl Fn(&RecipeDef) -> bool) -> FacilityDef {
    let db = &sim.context().services.database;
    db.facilities
        .iter()
        .find(|d| {
            let r = &db.recipes[d.method(db.era()).recipe];
            r.aid_kind == kind
                && r.outputs.iter().all(|l| cell_of(sim, l.good.0).is_some())
                && keep(r)
        })
        .cloned()
        .expect("a recipe with that aid")
}

/// Whether an output of `r` may move a grade up under its inputs' lowest grade.
fn may_grade_up(r: &RecipeDef) -> bool {
    let cap = r.inputs.iter().map(|l| l.good.grade()).min();
    let cap = cap.unwrap_or(fes_core::QualityGrade::Best);
    r.outputs.iter().any(|l| l.good.grade() < cap)
}

fn margin(sim: &mut Simulation, def: &FacilityDef) -> i64 {
    let db = (*sim.context().services.database).clone();
    let at = node(sim);
    with_investor(sim, &db, |i| {
        i.site_at(at)
            .unit_margin(db.starting_recipe(def.index), Fx::ONE, Terms::PLAIN)
    })
}

pub(crate) fn price_aid(sim: &mut Simulation, def: &FacilityDef, price: i32) {
    let aids = sim.context().services.database.recipes
        [def.method(sim.context().services.database.era()).recipe]
        .aids
        .clone();
    for line in aids {
        set_price(sim, line.good.0, price);
    }
}

/// Every output at 1,000 and its next grade `gap` above.
pub(crate) fn price_grades(sim: &mut Simulation, def: &FacilityDef, gap: i32) {
    let outputs = sim.context().services.database.recipes
        [def.method(sim.context().services.database.era()).recipe]
        .outputs
        .clone();
    for line in outputs {
        set_price(sim, line.good.0, 1_000);
        if line.good.grade() < fes_core::QualityGrade::Best {
            set_price(sim, GoodId(line.good.0 + 1).0, 1_000 + gap);
        }
    }
}

#[test]
fn a_quantity_recipe_runs_unaided_when_the_aid_costs_more() {
    let mut sim = world();
    let def = def_with(&sim, AidKind::Quantity);
    price_grades(&mut sim, &def, 0);
    price_aid(&mut sim, &def, 1_000_000);
    let dear = margin(&mut sim, &def);
    price_aid(&mut sim, &def, 10_000_000);
    assert_eq!(
        margin(&mut sim, &def),
        dear,
        "the unaided run ignores the aid's price"
    );
    price_aid(&mut sim, &def, 0);
    assert!(margin(&mut sim, &def) > dear, "a free aid restores the cut");
}

#[test]
fn a_quality_recipe_counts_the_grade_gap_when_it_pays() {
    let mut sim = world();
    let def = def_where(&sim, AidKind::Quality, may_grade_up);
    price_grades(&mut sim, &def, 0);
    price_aid(&mut sim, &def, 1_000_000);
    let flat = margin(&mut sim, &def);
    price_aid(&mut sim, &def, 1);
    assert_eq!(
        margin(&mut sim, &def),
        flat,
        "no gap: the aid is not bought"
    );
    price_grades(&mut sim, &def, 1_000_000);
    assert!(margin(&mut sim, &def) > flat, "the gap pays for the aid");
}

#[test]
fn a_grade_gap_past_the_input_cap_buys_nothing() {
    let mut sim = world();
    let def = def_where(&sim, AidKind::Quality, |r| !may_grade_up(r));
    price_grades(&mut sim, &def, 0);
    price_aid(&mut sim, &def, 1);
    let flat = margin(&mut sim, &def);
    price_grades(&mut sim, &def, 1_000_000);
    assert_eq!(margin(&mut sim, &def), flat, "the cap takes the gap away");
}

/// Every market `def` at `at` would buy and sell at is empty at the base price and the full plan, but for
/// `weeks` of each input.
pub(crate) fn open_markets(sim: &mut Simulation, at: i32, def: &FacilityDef, weeks: i32) {
    let recipe = sim.context().services.database.starting_recipe(def.index);
    open_markets_of(sim, at, &recipe.clone(), weeks);
}

/// `open_markets` for what `recipe` takes and yields.
pub(crate) fn open_markets_of(sim: &mut Simulation, at: i32, recipe: &RecipeDef, weeks: i32) {
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let sold_at = OutputMarkets::of(&ctx.services, markets, ctx.world.get());
    let bought = |l: &RecipeLine| find_nearest_market(nodes, markets, at, l.good.0).unwrap();
    let sold = |l: &RecipeLine| sold_at.find(at, l.good).unwrap().1;
    let inputs: Vec<_> = recipe
        .inputs
        .iter()
        .map(|l| (bought(l).1, l.quantity))
        .collect();
    let outputs: Vec<_> = recipe
        .outputs
        .iter()
        .map(|l| (sold(l), l.quantity))
        .collect();
    let markets = ctx.world.get_mut::<MarketStore>();
    for &(cell, _) in inputs.iter().chain(&outputs) {
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        let good = markets.cell_good[cell] as usize;
        markets.price[cell] = markets.good_base_price[good].max(1);
        markets.stock[cell] = 0;
    }
    for &(cell, quantity) in &inputs {
        markets.stock[cell] += weeks * quantity;
    }
    let plan = &mut ctx.world.get_mut::<DemandForecast>().plan;
    for (cell, _) in inputs.into_iter().chain(outputs) {
        plan[cell] = Fx::ONE_RAW;
    }
}

#[test]
fn a_farm_is_wanted_with_a_week_of_seed_on_the_market() {
    let mut sim = world();
    let db = (*sim.context().services.database).clone();
    let def = db
        .facilities
        .iter()
        .find(|d| {
            let r = &db.recipes[d.method(db.era()).recipe];
            r.inputs.iter().any(|i| {
                r.outputs
                    .iter()
                    .any(|o| o.good.base_index() == i.good.base_index())
            }) && r
                .inputs
                .iter()
                .chain(&r.outputs)
                .all(|l| cell_of(&sim, l.good.0).is_some())
        })
        .cloned()
        .expect("a farm");
    let at = node(&sim);
    // Two weeks of each input in stock, short of the four asked of other inputs.
    open_markets(&mut sim, at, &def, 2);
    assert!(with_investor(&mut sim, &db, |i| i
        .site_at(at)
        .wanted(db.starting_recipe(def.index), Fx::ONE)));
}
