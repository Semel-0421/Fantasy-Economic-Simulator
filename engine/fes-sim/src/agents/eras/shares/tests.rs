use super::*;
use crate::testing::eras::four_eras;

/// Seven open workshops of one trade in one nation, every other one closed: four of a type with a
/// method of era 2, three of a type without; the rows of the four, their nation and the node.
fn trade_of_seven() -> (crate::Simulation, Vec<usize>, i32, TechId) {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = Arc::make_mut(&mut ctx.services.database);
    let of_key = |db: &GameDatabase, key: &str| {
        let def = db.facilities.iter().position(|def| def.key == key);
        def.expect("a type")
    };
    let bakery = of_key(db, "bakery");
    let trade = db.trade(&db.facilities[bakery]);
    let mut same = (0..db.facilities.len()).filter(|&d| d != bakery);
    let other = same.find(|&d| db.trade(&db.facilities[d]) == trade);
    let other = other.expect("a second type of the trade");
    db.facilities[other].methods.truncate(1);
    let tech = db.tech(&db.facilities[bakery], 2).expect("a node");

    let table = ctx.world.get_mut::<FacilityTable>();
    let first = table.def_index.iter().position(|&d| d as usize == bakery);
    let node = table.node[first.expect("a bakery")];
    table.level.fill(0);
    for f in 0..7 {
        let def = if f < 4 { bakery } else { other };
        (table.def_index[f], table.node[f], table.level[f]) = (def as i32, node, 1);
        table.set_method(f, 1, -1);
    }
    let services = &ctx.services;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), node);
    assert!(nation >= 0);
    (sim, (0..4).collect(), nation, tech)
}

#[test]
fn the_share_counts_only_types_that_can_change() {
    let (mut sim, bakeries, nation, tech) = trade_of_seven();
    let shares = |sim: &crate::Simulation| {
        let ctx = sim.context();
        MethodShares::of(&ctx.world, &ctx.services)
    };
    let trade = sim.context().services.database.techs()[usize::from(tech)].trade;
    let none = shares(&sim);
    assert_eq!(none.used_permille(nation, tech), 0);
    assert_eq!(none.used_permille(nation + 1, tech), 0, "nobody there");
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.set_method(bakeries[0], 2, 0);
    let one = shares(&sim);
    assert_eq!(one.used_permille(nation, tech), 250);
    assert_eq!(one.newer_permille(nation, trade, 1), 250);
    assert_eq!(one.newer_permille(nation, trade, 2), 0);
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.set_method(bakeries[1], 3, 0);
    table.level[bakeries[3]] = 0;
    let two = shares(&sim);
    assert_eq!(
        two.used_permille(nation, tech),
        666,
        "a newer one counts too"
    );
    assert_eq!(two.newer_permille(nation, trade, 2), 333);
}

/// What the trade could make by a method: all levels at full capacity, whatever method they run.
#[test]
fn the_value_is_the_capacity_of_the_whole_trade_at_usual_prices() {
    let (mut sim, bakeries, nation, tech) = trade_of_seven();
    let ctx = sim.context_mut();
    ctx.world.get_mut::<FacilityTable>().level[bakeries[0]] = 3;
    let db = ctx.services.database.clone();
    let usual = &ctx.world.get::<MarketStore>().good_usual_price;
    let bakery = ctx.world.get::<FacilityTable>().def_index[bakeries[0]] as usize;
    let recipe = &db.recipes[db.facilities[bakery].method(2).recipe];
    let lines = recipe.outputs.iter();
    let run: i64 = lines
        .map(|l| i64::from(l.quantity) * i64::from(usual[l.good.0 as usize]))
        .sum();
    let level = |level| output_scale(level, &db.config).mul_int(run);
    let shares = MethodShares::of(&ctx.world, &ctx.services);
    assert_eq!(shares.value(nation, tech), level(3) + 3 * level(1));
}
