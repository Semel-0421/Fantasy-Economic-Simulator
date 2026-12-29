//! What a project is judged to earn: at the markets its facility would sell and buy at, with the
//! uses of the node as they are once it stands.
use super::cap_tests::with_investor;
use super::plan_tests::Village;
use super::*;
use crate::agents::production::lines::{find_nearest_market, OutputMarkets};
use crate::economy::MarketStore;
use crate::world::{RoadDistances, RouteTable};
use fes_core::GoodId;
use fes_data::defs::AidKind;

fn margin(v: &mut Village) -> i64 {
    let (node, recipe) = (v.node, v.db.starting_recipe(v.def.index));
    with_investor(&mut v.sim, &v.db, |i| {
        i.site_at(node).unit_margin(recipe, Fx::ONE, Terms::PLAIN)
    })
}

fn nearest(v: &Village, good: i32) -> usize {
    let ctx = v.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let found = find_nearest_market(nodes, ctx.world.get(), v.node, good);
    found.unwrap().1
}

/// Where the village sells `good`: the cell and the road charge.
fn sold(v: &Village, good: GoodId) -> (usize, i64) {
    let ctx = v.sim.context();
    let sold_at = OutputMarkets::of(&ctx.services, ctx.world.get(), ctx.world.get());
    let (_, cell, charge) = sold_at.find(v.node, good).unwrap();
    (cell, i64::from(charge))
}

/// The unaided week as production settles it: the town's price less the road charge and the
/// output wage for each unit made, less inputs at the nearest market, which charges no road.
#[test]
fn the_margin_is_the_towns_price_less_the_road() {
    let mut v = Village::new();
    let recipe = v.db.recipes[v.def.method(v.db.era()).recipe].clone();
    for line in &recipe.aids {
        let cell = nearest(&v, line.good.0);
        v.markets().price[cell] = 100_000_000;
    }
    let (town, charge) = sold(&v, v.good);
    assert!(charge > 0, "the town is a road away");
    let (own, base) = (v.own, v.base);
    (v.markets().price[own], v.markets().price[town]) = (base * 7, base * 3);
    let inputs = recipe.inputs.iter().map(|l| {
        let cell = nearest(&v, l.good.0);
        let price = v.sim.world().get::<MarketStore>().price[cell];
        i64::from(l.quantity) * i64::from(price)
    });
    let inputs: i64 = inputs.sum();
    let config = v.db.config.clone();
    let made = i64::from(recipe.outputs[0].quantity);
    let wage = config.facility_output_wage.mul_int(made * i64::from(base));
    let output = made * (i64::from(base * 3) - charge) - wage;
    let output = match recipe.aid_kind {
        AidKind::Quantity => config.facility_unaided_output.mul_int(output),
        _ => output,
    };
    assert_eq!(margin(&mut v), output - inputs);
}

/// The share a quality aid lifts a grade is sold, and hauled, to where that grade sells.
#[test]
fn the_higher_grade_is_priced_at_the_town() {
    let mut v = Village::of(|recipe| recipe.aids.len() == 1);
    let method = v.def.method(v.db.era());
    let recipe = &mut v.db.recipes[method.recipe];
    (recipe.aid_kind, recipe.inputs) = (AidKind::Quality, vec![]);
    let made = i64::from(recipe.outputs[0].quantity);
    let (tool, tools, tool_price) = (recipe.aids[0].good, recipe.aids[0].quantity, 100);
    let (own, base) = (v.own, v.base);
    let (town, charge) = sold(&v, v.good);
    let (better, up_charge) = sold(&v, GoodId(v.good.0 + 1));
    v.markets().price[own] = base * 7;
    v.markets().price[town] = base * 3;
    v.markets().price[better] = base * 9;
    let tools_at = nearest(&v, tool.0);
    v.markets().price[tools_at] = tool_price;
    let (net, up_net) = (
        i64::from(base * 3) - charge,
        i64::from(base * 9) - up_charge,
    );
    let config = &v.db.config;
    let wage = config.facility_output_wage.mul_int(made * i64::from(base));
    let moved = config.facility_aided_grade_up.mul_int(made);
    let raised = moved * (up_net - net) - i64::from(tools * tool_price);
    assert!(raised > 0, "the aid pays: {raised}");
    let expected = made * net - wage + raised;
    assert_eq!(margin(&mut v), expected);
}

/// An input no market in reach carries is no free input: the type cannot run.
#[test]
fn an_input_out_of_reach_earns_nothing() {
    let mut v = Village::of(|recipe| !recipe.inputs.is_empty());
    let input = v.db.recipes[v.def.method(v.db.era()).recipe].inputs[0]
        .good
        .0;
    let (own, base) = (v.own, v.base);
    let ctx = v.sim.context();
    let markets = ctx.world.get::<MarketStore>();
    assert!(markets.try_find_cell(v.node as usize, input).is_none());
    let cut = RoadDistances::build(ctx.services.get(), ctx.services.get::<RouteTable>(), 0);
    *v.sim.context_mut().services.get_mut::<RoadDistances>() = cut;
    v.markets().price[own] = base * 1000;
    assert_eq!(margin(&mut v), 0);
}

/// The present type's own inputs are gone once the use has changed: they do not keep the sale
/// at the village.
#[test]
fn a_change_of_use_is_judged_without_the_present_inputs() {
    let mut v = Village::new();
    let f = v.found(v.user());
    let (own, town, low) = (v.own, v.town, v.db.config.forecast_min_plan);
    let maker = v.def.index;
    let offered = |v: &mut Village| {
        with_investor(&mut v.sim, &v.db, |i| {
            let mut uses = i.uses_of(f as usize, false);
            uses.any(|new| new.def.index == maker && i.ways(&new).next().is_some())
        })
    };
    v.plan(own, low);
    assert!(offered(&mut v), "sold at the town after the change");
    v.plan(own, Fx::ONE);
    v.plan(town, low);
    assert!(!offered(&mut v), "the town is planned under the minimum");
    v.plan(town, Fx::ONE);
    let base = v.base;
    let mut best_at = |cell: usize| {
        v.markets().price[cell] = base * 1000;
        let best = with_investor(&mut v.sim, &v.db, |i| {
            let mut best = Project::default();
            i.weigh_uses_of(f as usize, (0, i64::MAX / 4), false, &mut best);
            best
        });
        v.markets().price[cell] = base;
        (best.def == maker, best.gain)
    };
    let (village, at_town) = (best_at(own), best_at(town));
    assert!(at_town.0 && at_town.1 > village.1, "priced at the town");
}

/// A facility that becomes a user of the good is seen by the next project of the same run.
#[test]
fn a_change_of_use_moves_the_market_asked() {
    let mut v = Village::new();
    let f = v.found(v.def.index);
    v.plan(v.own, v.db.config.forecast_min_plan);
    let (node, group, user) = (v.node, v.group(), v.user());
    let maker = v.db.starting_recipe(v.def.index);
    with_investor(&mut v.sim, &v.db, |i| {
        assert!(i.site_at(node).wanted(maker, Fx::ONE), "sold at the town");
        let def = &i.db.facilities[user as usize];
        i.repurpose(group, &Village::project(f, def));
        assert!(
            !i.site_at(node).wanted(maker, Fx::ONE),
            "sold at the village"
        );
    });
}
