//! A subsidy looks only at what the nation knows how to make (era change U1).
use super::*;
use crate::testing::eras::{finish, four_eras, make_dear};

#[test]
fn a_nation_subsidises_only_what_it_can_make() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let paper = db.try_get_good("paper", QualityGrade::Mid).unwrap();
    make_dear(&mut ctx.world, paper, 50);
    let looked_at = |ctx: &mut crate::SimContext, nation: i32| {
        let s = &ctx.services;
        let o = Opener {
            world: &mut ctx.world,
            db: &s.database,
            services: s,
            nodes: s.get::<NodeTable>(),
            banks: s.get::<NodeBanks>(),
            count: &mut Vec::new(),
        };
        let maker = Opener::producer_of((o.world, o.db), nation, paper.0);
        (
            o.dearest_good(nation) == paper.0,
            maker.map(|def| def.key.clone()),
        )
    };
    assert_eq!(looked_at(ctx, 0), (false, None));
    let mill = db.facilities.iter().find(|d| d.key == "paper_mill");
    let tech = db.tech(mill.unwrap(), 2).expect("a node of era 2");
    finish(&mut ctx.world, 0, tech);
    assert_eq!(looked_at(ctx, 0), (true, Some("paper_mill".into())));
    assert_eq!(looked_at(ctx, 1), (false, None), "its neighbour has not");
}
