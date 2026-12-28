//! W4: isolate a single smith, including the grade mix of the units actually consumed.
use crate::common::{clear_market_cell, written_roads_config};
use fes_core::QualityGrade;
use fes_core::{
    Fx, GoodId,
    QualityGrade::{Best, High, Low, Mid},
    SimDetail,
};
use fes_data::defs::RecipeDef;
use fes_data::{database::GameDatabase, MapDef};
use fes_sim::agents::{DemandForecast, FacilityTable, InputStore, LodState, ProductionSystem};
use fes_sim::economy::{metal_flows::MetalFlows, MarketFlows, MarketStore};
use fes_sim::pipeline::System;
use fes_sim::stats::Account;
use fes_sim::{SimContext, SimulationBuilder};

#[test]
fn pieces_never_hold_more_metal_than_went_in() {
    let source = written_roads_config(&[
        "production.variance_permille,0",
        "facility.aided_grade_up_permille,0",
    ]);
    for era in 1..=4 {
        for (metal, key) in ["goldsmith", "silversmith"].into_iter().enumerate() {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            let def = db.facilities.iter().position(|d| d.key == key).unwrap();
            let recipe = db.recipes[db.facilities[def].method(db.era()).recipe].clone();
            let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
                .with_default_modules()
                .unwrap()
                .build()
                .unwrap();
            let ctx = sim.context_mut();
            let fs = ctx.world.get_mut::<FacilityTable>();
            let f = fs.def_index.iter().position(|&d| d == def as i32).unwrap();

            fs.level.fill(0);
            fs.level[f] = 1;
            let markets = ctx.world.get_mut::<MarketStore>();
            for c in 0..markets.cell_count() {
                clear_market_cell(markets, c);
            }
            run_cases(ctx, f, metal, &recipe);
        }
    }
}

fn run_cases(ctx: &mut SimContext, f: usize, metal: usize, recipe: &RecipeDef) {
    let node = ctx.world.get::<FacilityTable>().node[f] as usize;
    for detail in [SimDetail::Detailed as u8, SimDetail::Aggregate as u8] {
        ctx.services.get_mut::<LodState>().detail[node] = detail;
        for multiplier in [1000, 1500] {
            ctx.services
                .get_mut::<MarketFlows>()
                .multipliers
                .fill(Fx::from_permille(multiplier).raw());
            let mixes = [[Mid; 3], [Low; 3], [High; 3], [Low, Mid, High]];
            let cases = [1000, 900, 500]
                .into_iter()
                .flat_map(|rate| mixes.map(|grades| (rate, grades)));
            for (rate, grades) in cases {
                let throughput = Fx::from_permille(rate);
                let (used, made) = produce(ctx, f, metal, recipe, throughput, grades);
                check_outputs(ctx, recipe, grades, rate, multiplier, used, made);
            }
        }
    }
}

fn produce(
    ctx: &mut SimContext,
    f: usize,
    metal: usize,
    recipe: &RecipeDef,
    throughput: Fx,
    grades: [QualityGrade; 3],
) -> (i64, i64) {
    let node = ctx.world.get::<FacilityTable>().node[f] as usize;
    let raw = recipe.inputs[0].good.base_index();
    let n = throughput.mul_int(i64::from(recipe.inputs[0].quantity));
    let fs = ctx.world.get_mut::<FacilityTable>();
    fs.cash[f] = 1_000_000;
    fs.efficiency[f] = throughput.raw();
    let forecast = ctx.world.get_mut::<DemandForecast>();
    forecast.plan.fill(Fx::ONE_RAW);
    forecast.produced.fill(0);
    let store = ctx.world.get_mut::<InputStore>();
    *store = InputStore::default();
    for line in recipe.inputs.iter().skip(1).chain(&recipe.aids) {
        let good = GoodId::from(line.good.base_index(), Best).0;
        store.set_cap(f, good, 100);
        assert_eq!(store.add(f, good, 100), 0);
    }
    let [stored, own, bought] = grades.map(|g| GoodId::from(raw, g).0);
    store.set_cap(f, stored, 100);
    assert_eq!(store.add(f, stored, 1), 0);
    let m = ctx.world.get_mut::<MarketStore>();
    for (good, owner, units) in [
        (own, Account::Facility(f as i32), 1),
        (bought, Account::Households(node as i32), n as i32 - 2),
    ] {
        let c = m.try_find_cell(node, good).unwrap();
        assert!(m.consign_owned(c, owner, units));
    }
    let flows = ctx.world.get::<MetalFlows>();
    let before = (flows.worked_in[metal], flows.pieces_out[metal]);
    ProductionSystem.execute(ctx).unwrap();
    let flows = ctx.world.get::<MetalFlows>();
    let used = flows.worked_in[metal] - before.0;
    let made = flows.pieces_out[metal] - before.1;
    let [a, b, c] = grades.map(|g| match g {
        Low => 600,
        Mid => 1000,
        High => 1800,
        Best => unreachable!(),
    });
    assert_eq!(
        used,
        a + b + c * (n - 2),
        "{} {grades:?} {throughput:?}",
        recipe.key
    );
    assert!(made > 0 && made <= used);

    (used, made)
}

fn check_outputs(
    ctx: &SimContext,
    recipe: &RecipeDef,
    grades: [QualityGrade; 3],
    rate: i64,
    multiplier: i64,
    used: i64,
    made: i64,
) {
    let piece = recipe.outputs[0].good.base_index();
    let m = ctx.world.get::<MarketStore>();
    let mut pieces = 0;
    let mut fittings = 0;
    for (&good, &units) in m
        .cell_good
        .iter()
        .zip(&ctx.world.get::<DemandForecast>().produced)
    {
        if GoodId(good).base_index() == piece {
            pieces += units;
        } else if recipe
            .outputs
            .iter()
            .any(|l| l.good.base_index() == GoodId(good).base_index())
        {
            fittings += units;
        }
    }
    if grades == [Low; 3] && recipe.key == "goldsmith_e1" && rate == 900 {
        assert_eq!((used, made, pieces), (3000, 2400, 2));
    }
    if grades == [Low; 3] && recipe.key == "silversmith_e2" && rate == 500 && multiplier == 1000 {
        assert_eq!((used, made, pieces, fittings), (4800, 4800, 4, 3));
    }
    if grades == [Mid; 3] && recipe.key == "goldsmith_e4" && rate == 1000 {
        assert_eq!((used, made, pieces), (24000, 20000, 12));
    }
}
