use crate::common::sovereign_lots::capital;
use fes_sim::economy::treasure::{keep, offer, take_back, wealth, Holder, Treasure};
#[test]
fn treasure_items_come_from_the_tag() {
    let c = capital(&[]);
    let t = c.sim.world().get::<Treasure>();
    assert_eq!(t.items.len(), 16);
    for i in 0..16 {
        let good = &c.sim.context().services.database.goods[t.items[i] as usize];
        let units = match good.base_key.as_str() {
            "solith" | "argen" => 1,
            "solith_jewellery" | "argen_plate" => 2,
            _ => panic!(),
        };
        assert_eq!(
            t.content[i],
            units * [600, 1000, 1800, 3500][good.grade() as usize]
        );
    }
}

use fes_core::QualityGrade::Mid;
use fes_sim::{
    economy::{
        metal_flows::fine_outside_coins, treasure::TreasureSystem, HouseholdCash, PricingSystem,
    },
    System,
};
#[test]
fn short_household_offers_raw_first_and_takes_back_unsold_pieces() {
    let mut c = capital(&[]);
    let h = Holder::Households(c.market as i32);
    let raw = c.markets().cell_good[c.mid];
    let plate = c
        .sim
        .context()
        .services
        .database
        .try_get_good("argen_plate", Mid)
        .unwrap()
        .0;
    let cell = c.markets().try_find_cell(c.market, plate).unwrap();
    c.clear(c.mid, 100);
    c.clear(cell, 100);
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, h, raw, 3);
    keep(&mut ctx.world, h, plate, 5);
    let weeks = i64::from(ctx.services.database.config.bond_keep_weeks);
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.desired[c.market] = 1000;
    cash.cash[c.market] = 1000 * weeks - 500;
    TreasureSystem.execute(ctx).unwrap();
    assert_eq!(c.markets().owned_by(c.mid, c.household()), 3);
    assert_eq!(c.markets().owned_by(cell, c.household()), 2);
    assert_eq!(wealth(c.sim.world(), h), 800);
    assert_eq!(take_back(&mut c.sim.context_mut().world, h), 5);
    assert_eq!(wealth(c.sim.world(), h), 800);
}
#[test]
fn crown_treasure_excludes_bullion() {
    let mut c = capital(&[]);
    let h = Holder::Crown(c.nation as i32);
    let plate = c
        .sim
        .context()
        .services
        .database
        .try_get_good("argen_plate", Mid)
        .unwrap()
        .0;
    let cell = c.markets().try_find_cell(c.market, plate).unwrap();
    c.clear(cell, 400);
    assert!(c.consign(c.mid, c.crown(), 10));
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, h, plate, 4);
    assert_eq!(offer(ctx, h, 5000), 4);
    assert_eq!(wealth(&ctx.world, h), 1600);
    assert_eq!(take_back(&mut ctx.world, h), 4);
    assert_eq!(c.markets().owned_by(c.mid, c.crown()), 10);
}
#[test]
fn households_keep_bought_metal_while_title_is_pending() {
    let mut c = capital(&[]);
    assert!(c.consign(c.mid, c.crown(), 4));
    c.rich_households();
    let raw = c.markets().cell_good[c.mid];
    let before = fine_outside_coins(c.sim.world(), 0);
    PricingSystem::default()
        .execute(c.sim.context_mut())
        .unwrap();
    let t = c.sim.world().get::<Treasure>();
    let sold = 4 - c.markets().owned_by(c.mid, c.crown());
    assert!(sold > 0);
    assert_eq!(
        t.household[c.market * t.items.len() + t.items.binary_search(&raw).unwrap()],
        i64::from(sold)
    );
    assert_eq!(fine_outside_coins(c.sim.world(), 0), before);
}

#[test]
fn a_households_own_wish_cannot_destroy_offered_metal() {
    let mut c = capital(&[]);
    let holder = Holder::Households(c.market as i32);
    let raw = c.markets().cell_good[c.mid];
    c.rich_households();
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, holder, raw, 4);
    assert_eq!(offer(ctx, holder, 100), 4);
    let before = fine_outside_coins(&ctx.world, 0);
    PricingSystem::default().execute(ctx).unwrap();
    assert_eq!(fine_outside_coins(&ctx.world, 0), before);
}
