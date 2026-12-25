//! The end of a week of free movement: its danger, then the arrival.
use super::lose_goods;
use super::rules::WalkRules;
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::player::{PlayerState, WalkWeek};
use crate::commands::travel::{roll_encounter, TripEncounter, LOSS_CARGO, LOSS_CASH, LOSS_NONE};
use crate::context::SimContext;
use crate::scenario::rules::encounters_off;
use crate::stats::{transfer, Account, TransferKind};
use fes_core::Fx;

/// One roll for a week with a step, with the danger of all its steps.
pub(crate) fn close_week(ctx: &mut SimContext) {
    let week = std::mem::take(&mut ctx.world.get_mut::<PlayerState>().week);
    if week == WalkWeek::default() || encounters_off(&ctx.services) {
        return;
    }
    let player = ctx.world.get::<PlayerState>();
    let destination = player.travel_destination;
    let Some(rules) = WalkRules::new(ctx) else {
        return;
    };
    let region = rules.region_of(player);
    let chance = rules.encounter_chance(&week, region);
    let turn = ctx.turn();
    let loss = roll_encounter(ctx.seed(), turn, 0, 0, chance.raw());
    let loss_value = match loss {
        LOSS_NONE => return,
        LOSS_CASH => lose_coins(ctx),
        _ => lose_cargo(ctx, region),
    };
    debug_assert!(loss == LOSS_CASH || loss == LOSS_CARGO);
    ctx.events.publish(TripEncounter {
        destination,
        loss,
        loss_value,
        refund: 0,
        turn,
    });
}

fn lose_coins(ctx: &mut SimContext) -> i64 {
    let share = ctx.services.database.config.encounter_cash_loss;
    let node = ctx.world.get::<PlayerState>().node;
    let currency = crate::commands::support::local_continent(ctx);
    let coins = ctx.world.get::<PlayerState>().coins[currency];
    transfer(
        &mut ctx.world,
        Account::Player(currency as i32),
        Account::Households(node),
        share.mul_int(coins.max(0)),
        TransferKind::Seizure,
    )
}

/// The value of what was taken, at the prices of `region`.
fn lose_cargo(ctx: &mut SimContext, region: i32) -> i64 {
    let value = |ctx: &SimContext| WalkRules::new(ctx).map_or(0, |r| r.cargo_value(region));
    let before = value(ctx);
    let share: Fx = ctx.services.database.config.encounter_cargo_loss;
    for (good, units) in ctx.world.get::<CargoTable>().collect(PLAYER_CART) {
        lose_goods(ctx, good, share.mul_int(i64::from(units)) as i32);
    }
    before - value(ctx)
}
