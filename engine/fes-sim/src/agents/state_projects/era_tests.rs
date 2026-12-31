//! A state looks only at the mines its nation knows (era change U1).
use super::*;
use crate::testing::eras::{finish, four_eras, make_dear};
use fes_core::QualityGrade;

#[test]
fn a_state_looks_only_at_mines_it_knows() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let stone = db.try_get_good("aether_stone", QualityGrade::Mid).unwrap();
    make_dear(&mut ctx.world, stone, 50);
    let looked_at = |ctx: &mut SimContext, nation: i32| {
        let mut count = Vec::new();
        let p = Planner::new(ctx, &mut count);
        let known = p.known_types(nation).any(|def| def.key == "aether_mine");
        (known, p.mined_goods_dearness_permille(nation) > 0)
    };
    assert_eq!(looked_at(ctx, 0), (false, false));
    let mine = db.facilities.iter().find(|d| d.key == "aether_mine");
    let tech = db.tech(mine.unwrap(), 3).expect("a node of era 3");
    finish(&mut ctx.world, 0, tech);
    assert_eq!(looked_at(ctx, 0), (true, false), "not on sale yet");
    ctx.world.get_mut::<MarketStore>().good_in_trade[stone.0 as usize] = 1;
    assert_eq!(looked_at(ctx, 0), (true, true));
    assert_eq!(looked_at(ctx, 1), (false, false), "its neighbour has not");
}
