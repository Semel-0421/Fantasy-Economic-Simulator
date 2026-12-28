//! A nation licenses only goods the world knows (era change U1, C3).
use super::*;
use crate::testing::eras::{finish, four_eras};
use crate::SimClock;

fn base_of(db: &GameDatabase, key: &str) -> i32 {
    let good = db.try_get_good(key, QualityGrade::Mid).expect(key);
    good.base_index()
}

/// What the yearly review of `turn` puts under licence, as (nation, base good).
fn licensed_at(ctx: &mut SimContext, turn: i32) -> Vec<(usize, i32)> {
    let goods = ctx.world.get::<PolicyState>().base_good_count;
    let before = ctx.world.get::<PolicyState>().licensed.clone();
    ctx.world.get_mut::<SimClock>().turn = turn;
    PolicySystem.execute(ctx).unwrap();
    let after = &ctx.world.get::<PolicyState>().licensed;
    let added = (0..before.len()).filter(|&i| after[i] > before[i]);
    added.map(|i| (i / goods, (i % goods) as i32)).collect()
}

#[test]
fn state_enterprises_license_no_good_nobody_knows() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    // Only state enterprises speak, and every good of the first era needs a licence already.
    ctx.world
        .get_mut::<GroupTable>()
        .kind
        .fill(KIND_STATE_ENTERPRISE);
    let policy = ctx.world.get_mut::<PolicyState>();
    let nations = policy.nation_count;
    for (i, licensed) in policy.licensed.iter_mut().enumerate() {
        let good = GoodId::from((i % policy.base_good_count) as i32, QualityGrade::Mid);
        *licensed |= u8::from(db.good(good).era == 1);
    }
    assert_eq!(licensed_at(ctx, 52), []);

    let glass = base_of(&db, "glass");
    let tech = db.tech_of_good(glass).expect("a node of era 2");
    finish(&mut ctx.world, 0, tech);
    let added = licensed_at(ctx, 104);
    assert_eq!(added.len(), nations, "one good a nation: {added:?}");
    for (_, base) in added {
        assert_eq!(db.tech_of_good(base), Some(tech));
    }
}

#[test]
fn merchants_vote_on_the_price_of_licences_they_know() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let jewellery = base_of(&db, "solith_jewellery");
    let mut price_votes = || {
        let mut tolls = NodeTolls::default();
        let review = Review::new(ctx, &mut tolls);
        let mut votes = Votes::new(review.world.get::<PolicyState>());
        let holding = Holding {
            produces: [jewellery].into(),
            unlicensed_merchants: 1,
            ..Holding::default()
        };
        review.count_goods(&holding, 0, 1_000, &mut votes);
        votes.prices[0]
    };
    // For its own good, less the half its merchants without a licence hold against it.
    assert_eq!(price_votes(), 500);
}
