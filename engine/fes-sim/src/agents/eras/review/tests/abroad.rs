//! What research still brings to an owner that has bought the use of the node abroad (era change
//! R8, R14).
use super::*;
use crate::agents::research::{Giver, Right};

#[test]
fn with_the_use_from_abroad_research_saves_the_royalty() {
    let mut bakery = Workshop::supplied("bakery");
    for key in ["bread", "pastries"] {
        bakery.set_market(key, Market::SHORT);
    }
    let (f, food) = (bakery.f, bakery.method(2));
    let db = bakery.sim.context().services.database.clone();
    let tech = db.tech(bakery.look().def, 2).expect("a node");
    let abroad = 1 - bakery.look().nation();
    let world = &mut bakery.sim.context_mut().world;
    let group = world.get::<FacilityTable>().group[f];
    assert!(group >= 0);
    finish(world, abroad, tech);
    let right = Right {
        holder: Giver::State,
        kept: false,
        until: 260,
        free: vec![],
    };
    let rights = &mut world.get_mut::<Research>().rights;
    rights.rows.insert((abroad, tech), right);

    let brings = |bakery: &Workshop| {
        let ctx = bakery.sim.context();
        gain_of_node(&ctx.world, &ctx.services, f, tech)
    };
    let royalty = usual_week(bakery.sim.world(), &db, f, food) * 50 / 1000;
    let all = brings(&bakery);
    assert!(all > royalty, "{all}: the whole gain of the way");
    let world = &mut bakery.sim.context_mut().world;
    let uses = &mut world.get_mut::<Research>().rights.abroad;
    uses.insert((group, tech), abroad);
    assert_eq!(brings(&bakery), royalty);
    bakery.runs(2);
    assert_eq!(brings(&bakery), royalty, "it works by it already");
}
