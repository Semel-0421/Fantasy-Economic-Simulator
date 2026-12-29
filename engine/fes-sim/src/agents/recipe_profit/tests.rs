//! The terms an owner counts on, and what is at hand at a place.
use super::*;
use crate::agents::investment::aid_tests::{
    def_with, node, open_markets, open_markets_of, price_aid, price_grades, world,
};
use crate::agents::orders::RecipePlan;
use crate::testing::eras::{four_eras, set_base_price, set_figure};
use crate::world::{RoadDistances, RouteTable};
use crate::Simulation;

const THRIFTY: Terms = Terms {
    aids: AidUse::Never,
    ..Terms::PLAIN
};

/// `ask` of the place of the first facility.
fn at_first<T>(sim: &Simulation, ask: impl FnOnce(&RecipeSite) -> T) -> T {
    let (ctx, db) = (sim.context(), &*sim.context().services.database);
    let used = GoodsUsed::of(db, ctx.world.get());
    let place = (node(sim), ctx.turn());
    ask(&RecipeSite::new(
        (&ctx.world, &ctx.services),
        db,
        place,
        Cow::Owned(used),
    ))
}

fn recipe(sim: &Simulation, def: &FacilityDef) -> RecipeDef {
    let db = &sim.context().services.database;
    db.starting_recipe(def.index).clone()
}

fn margin(sim: &Simulation, def: &FacilityDef, terms: Terms) -> i64 {
    at_first(sim, |site| {
        site.unit_margin(&recipe(sim, def), Fx::ONE, terms)
    })
}

#[test]
fn thrifty_owners_count_no_aid() {
    let mut sim = world();
    let def = def_with(&sim, AidKind::Quantity);
    price_grades(&mut sim, &def, 0);
    price_aid(&mut sim, &def, 1_000_000);
    let unaided = margin(&sim, &def, Terms::PLAIN);
    price_aid(&mut sim, &def, 0);
    assert!(margin(&sim, &def, Terms::PLAIN) > unaided, "the aid pays");
    assert_eq!(margin(&sim, &def, THRIFTY), unaided);
}

#[test]
fn an_input_out_of_reach_makes_no_profit() {
    let mut sim = world();
    let ctx = sim.context();
    let (db, markets) = (&ctx.services.database, ctx.world.get::<MarketStore>());
    let here = node(&sim) as usize;
    let far = |line: &RecipeLine| markets.try_find_cell(here, line.good.0).is_none();
    let brought = |d: &&FacilityDef| db.starting_recipe(d.index).inputs.iter().any(far);
    let def = db.facilities.iter().find(brought);
    let def = def
        .expect("a type with an input from another market")
        .clone();
    let gain = |sim: &Simulation| {
        let recipe = recipe(sim, &def);
        at_first(sim, |site| site.weekly_gain(&def, &recipe, 1, Terms::PLAIN))
    };
    let upkeep = db.config.facility_upkeep[def.tier as usize];
    assert_ne!(gain(&sim), -upkeep);
    let services = &mut sim.context_mut().services;
    let cut = RoadDistances::build(services.get(), services.get::<RouteTable>(), 0);
    *services.get_mut::<RoadDistances>() = cut;
    assert_eq!(gain(&sim), -upkeep);
}

#[test]
fn a_royalty_comes_off_the_gain() {
    let mut sim = world();
    let db = sim.context().services.database.clone();
    let def = def_with(&sim, AidKind::None);
    let mut recipe = db.starting_recipe(def.index).clone();
    recipe.outputs.truncate(1);
    recipe.outputs[0].quantity = 100;
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    set_base_price(markets, recipe.outputs[0].good.0, 100);
    let patent = Terms {
        royalty_permille: 50,
        ..Terms::PLAIN
    };
    let [free, owing] = [Terms::PLAIN, patent]
        .map(|terms| at_first(&sim, |site| site.weekly_gain(&def, &recipe, 1, terms)));
    assert_eq!(free - owing, 500);
}

#[test]
fn a_market_is_short_by_the_usual_price() {
    let mut sim = world();
    let def = def_with(&sim, AidKind::None);
    let recipe = recipe(&sim, &def);
    let here = node(&sim);
    open_markets(&mut sim, here, &def, 8);
    let goods: Vec<GoodId> = recipe.outputs.iter().map(|line| line.good).collect();
    let mut asked = |permille: i32, figure: i32| {
        let world = &mut sim.context_mut().world;
        for &good in &goods {
            set_figure(world, good, figure);
            let markets = world.get_mut::<MarketStore>();
            let base = markets.good_base_price[good.0 as usize];
            let cells = markets.cell_good.iter().zip(&mut markets.price);
            let of_good = cells.filter(|(&held, _)| held == good.0);
            of_good.for_each(|(_, price)| *price = base / 100 * permille / 10);
        }
        at_first(&sim, |site| {
            let margin = site.unit_margin(&recipe, Fx::ONE, Terms::PLAIN);
            (site.wanted(&recipe, Fx::ONE), margin)
        })
    };
    let [whole, half] = [asked(600, 1000), asked(600, 500)];
    assert_eq!((whole.0, half.0), (false, true));
    assert!(half.1 > whole.1, "a smaller wage on the same output");
}

#[test]
fn a_maker_of_machines_is_asked_for_the_machine_alone() {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let smith = db.facilities.iter().find(|def| def.key == "toolsmith");
    let recipe = &db.recipes[smith.expect("a toolsmith").method(2).recipe];
    let machine = db.machine_output(recipe.index as usize).expect("a machine");
    let [gears, tools] = [machine, 1 - machine].map(|line| recipe.outputs[line].good.0);
    let here = node(&sim);
    open_markets_of(&mut sim, here, recipe, 8);
    let stock = |sim: &mut Simulation, good: i32, units: i32| {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.stock);
        let of_good = cells.filter(|(&held, _)| held == good);
        of_good.for_each(|(_, stock)| *stock = units);
    };
    let asked = |sim: &Simulation| {
        at_first(sim, |site| {
            let margin = site.unit_margin(recipe, Fx::ONE, Terms::PLAIN);
            (site.wanted(recipe, Fx::ONE), margin)
        })
    };
    let sold = asked(&sim);
    stock(&mut sim, tools, 1_000_000);
    let unsold = asked(&sim);
    assert_eq!((sold.0, unsold.0), (true, true));
    assert!(unsold.1 < sold.1, "tools without a buyer bring nothing");
    // Tools worth nothing bring no coins and cost no wage.
    stock(&mut sim, tools, 0);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    set_base_price(markets, tools, 0);
    let cells = markets.cell_good.iter().zip(&mut markets.price);
    let of_tools = cells.filter(|(&held, _)| held == tools);
    of_tools.for_each(|(_, price)| *price = 0);
    assert_eq!(asked(&sim).1, unsold.1, "nor do they cost their wage");
    stock(&mut sim, gears, 1_000_000);
    assert!(!asked(&sim).0, "gears lie unsold");
}

/// Tools on the shelf for more than 26 weeks of a workshop of level one and fewer than of level two.
#[test]
fn a_larger_workshop_has_room_for_more() {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let smith = db.facilities.iter().find(|def| def.key == "toolsmith");
    let smith = smith.expect("a toolsmith");
    let recipe = &db.recipes[smith.method(2).recipe];
    let here = node(&sim);
    open_markets_of(&mut sim, here, recipe, 8);
    let mut gains = |units: i32| {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.stock);
        let tools = cells.filter(|(&held, _)| held == recipe.outputs[0].good.0);
        tools.for_each(|(_, stock)| *stock = units);
        [1, 2].map(|level| {
            at_first(&sim, |site| {
                site.weekly_gain(smith, recipe, level, Terms::PLAIN)
            })
        })
    };
    let [none, some, many] = [0, 500, 100_000].map(&mut gains);
    assert!(some[0] < none[0], "no room at level one");
    assert_eq!(some[1], none[1], "room at level two");
    assert!(many[1] < none[1]);
}

/// Tools wanted in full keep a smith at work; they found no new one while gears are not planned.
#[test]
fn a_founder_reads_the_plan_of_the_machine_alone() {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let smith = db.facilities.iter().find(|def| def.key == "toolsmith");
    let [recipe, sibling] =
        [2, 3].map(|era| &db.recipes[smith.expect("a toolsmith").method(era).recipe]);
    let here = node(&sim);
    open_markets_of(&mut sim, here, recipe, 8);
    let cell = at_first(&sim, |site| {
        let market = site.sold_at.find(site.node, recipe.outputs[0].good);
        market.expect("a market").1
    });
    let plan = |permille: i64| {
        let plan = Fx::from_permille(permille).raw();
        RecipePlan::new(plan, plan)
    };
    for maker in [recipe, sibling] {
        let mut wanted = |gears: i64, tools: i64| {
            let forecast = sim.context_mut().world.get_mut::<DemandForecast>();
            let row = RecipePlan::of_machine(plan(gears), plan(tools));
            forecast.plan[cell] = plan(tools).asked;
            forecast.by_recipe = [((cell as i32, maker.index as u32), row)].into();
            at_first(&sim, |site| {
                let runs = site.planned(recipe, DemandForecast::plan_of);
                let runs = runs.expect("a market");
                (site.wanted(recipe, Fx::ONE), runs)
            })
        };
        assert_eq!(wanted(100, 1000), (false, Fx::ONE), "tools alone");
        assert_eq!(wanted(1000, 100), (true, Fx::ONE), "gears alone");
    }
}
