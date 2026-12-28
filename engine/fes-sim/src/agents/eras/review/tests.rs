use super::*;
use crate::testing::eras::{finish, four_eras};

fn rules() -> EraRules {
    four_eras().context().services.database.config.eras.clone()
}

#[test]
fn every_workshop_is_due_once_a_year() {
    for f in 0..120 {
        let weeks: Vec<i32> = (0..104).filter(|&turn| is_due(f, turn)).collect();
        assert_eq!(weeks.len(), 2, "workshop {f}");
        assert_eq!((weeks[0] + f as i32) % 52, 0);
        assert_eq!(weeks[1], weeks[0] + 52);
    }
}

#[test]
fn a_calculating_owner_changes_when_it_repays_in_eight_years() {
    let pays = |gain, cost| repays(Habit::Calculating, gain, cost, &rules(), 8);
    assert_eq!(
        [416_000, 416_001].map(|cost| pays(1_000, cost)),
        [true, false]
    );
    assert!(!pays(0, 0), "no gain, no change");
    assert!(pays(i64::MAX / 2, i64::MAX), "wide coins do not wrap");
}

#[test]
fn a_thrifty_one_wants_two_years() {
    let pays = |cost| repays(Habit::Thrifty, 1_000, cost, &rules(), 8);
    assert_eq!([104_000, 104_001].map(pays), [true, false]);
    assert_eq!(Habit::Thrifty.terms().aids, AidUse::Never);
}

#[test]
fn a_customary_one_waits_for_a_quarter_or_the_end_of_the_right() {
    let follows = |used, over| customary_follows(used, over, &rules());
    assert_eq!([249, 250].map(|used| follows(used, false)), [false, true]);
    assert!(follows(0, true), "the right is over");
}

#[test]
fn a_full_market_gives_no_gain_from_more_of_the_same() {
    let share = |plan| runs(Fx::from_permille(plan), Fx::from_permille(800), 8, 12);
    assert_eq!(share(500).raw(), Fx::from_permille(500).raw() * 8 / 12);
    assert_eq!(share(799).raw(), Fx::from_permille(799).raw() * 8 / 12);
    assert_eq!(share(800), Fx::ONE);
    let less = runs(Fx::from_permille(500), Fx::from_permille(800), 12, 4);
    assert_eq!(less, Fx::ONE, "never more than all");
    let new = runs(Fx::from_permille(500), Fx::from_permille(800), 0, 12);
    assert_eq!(
        new,
        Fx::ZERO,
        "what it never sold has no room in a full market"
    );
}

/// The habits of the table, and that of the state's own enterprise, which its column calls
/// customary.
#[test]
fn habits_are_the_groups_own_but_the_state_reckons() {
    let mut sim = four_eras();
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    let state = groups.kind.iter().position(|&k| k == KIND_STATE_ENTERPRISE);
    let state = state.expect("a state enterprise") as i32;
    assert_eq!(groups.aid_habit[state as usize], HABIT_CUSTOMARY);
    let other = groups.add(crate::agents::groups::KIND_COMPANY, 0, -1, 0, false);
    let undrawn = groups.aid_habit[other as usize];
    assert_eq!(undrawn, HABIT_UNDRAWN);
    let ctx = sim.context();
    let habit = |group| Habit::of_group(&ctx.world, &ctx.services, group);
    assert_eq!(habit(state), Habit::Calculating);
    let config = &ctx.services.database.config;
    let drawn = match draw_habit(ctx.seed(), other, config) {
        HABIT_CALCULATING => Habit::Calculating,
        HABIT_CUSTOMARY => Habit::Customary,
        _ => Habit::Thrifty,
    };
    assert_eq!(habit(other), drawn);
}

/// Every customary owner of a week asks for the shares; one count serves them all.
#[cfg(feature = "probe")]
#[test]
fn the_shares_are_built_once_a_week() {
    let mut sim = four_eras();
    let techs = sim.context().services.database.techs().len() as TechId;
    let ctx = sim.context_mut();
    let nations = ctx.world.get::<PurseState>().nation_nodes.len() as i32;
    for (nation, tech) in (0..nations).flat_map(|n| (0..techs).map(move |t| (n, t))) {
        finish(&mut ctx.world, nation, tech);
    }
    let built = |ctx: &mut SimContext, asks: usize| {
        let ask = |ctx: &mut SimContext| (0..asks).for_each(|_| drop(MethodShares::of_week(ctx)));
        crate::testing::probed(ctx, ask).1["method_shares.builds"]
    };
    assert_eq!(built(ctx, 3), 1);
    assert_eq!(built(ctx, 2), 0, "the same week");
    ctx.clock_mut().turn += 1;
    assert_eq!(built(ctx, 2), 1, "anew the week after");
}
