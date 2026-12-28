//! A boom of the prehistory builds only what the nation knows (era change U1).
use super::*;
use crate::agents::start::demand::regions;
use crate::testing::eras::{finish, four_eras};
use fes_data::database::GameDatabase;

#[test]
fn a_boom_builds_no_unknown_type() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    // Nothing of the first era is left to build.
    let types = &mut std::sync::Arc::make_mut(&mut ctx.services.database).facilities;
    types
        .iter_mut()
        .for_each(|def| def.state_owned |= def.era == 1);
    ctx.world.get_mut::<GroupTable>().cash.fill(1_000_000_000);
    let nodes = ctx.services.get::<NodeTable>();
    let region = regions(nodes).remove(0);
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(nodes, region.city);
    assert_eq!(boom(ctx, &region, 1, false), None);

    let mill = |db: &GameDatabase| {
        let mill = db
            .facilities
            .iter()
            .find(|d| d.key == "paper_mill")
            .unwrap();
        (mill.index, db.tech(mill, 2).expect("a node of era 2"))
    };
    let (mill, tech) = mill(&ctx.services.database);
    finish(&mut ctx.world, nation, tech);
    let (_, built, _) = boom(ctx, &region, 1, false).expect("a paper mill");
    assert_eq!(built, mill);
}
