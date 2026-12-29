use super::*;
use crate::agents::orders::RecipePlan;
use crate::agents::{DemandForecast, InputStore};
use crate::testing::eras::{finish, four_eras, make_dear, open_row, toolsmith};
use crate::Simulation;
use fes_core::QualityGrade;
use std::sync::Arc;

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
    let permille = Fx::from_permille;
    let used = |plan| used_at(permille(plan), permille(800), permille(300));
    assert_eq!([799, 800].map(used), [permille(300), Fx::ONE]);
    let same = |old, new| same_units(permille(500), old, new);
    assert_eq!(same(8, 12).raw(), permille(500).raw() * 8 / 12);
    assert_eq!(same(12, 4), Fx::ONE, "never more than all");
    assert_eq!(same(0, 12), Fx::ZERO, "no room for what it never sold");
}

/// A workshop of the first era beside others whose plans a test sets.
struct Workshop {
    sim: Simulation,
    f: usize,
}

impl Workshop {
    fn new(kind: &str) -> Self {
        let sim = four_eras();
        let f = open_row(&sim, kind);
        Self { sim, f }
    }

    fn look(&self) -> Look<'_> {
        let ctx = self.sim.context();
        Look::new(&ctx.world, &ctx.services, self.f, Habit::Calculating)
    }

    fn runs(&mut self, era: u8) {
        let table = self.sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(self.f, era, -1);
    }

    fn method(&self, era: u8) -> Method {
        self.look().def.method(era)
    }

    /// The cell where it sells its first output.
    fn cell(&self) -> usize {
        let look = self.look();
        let site = look.today().site;
        let good = look.recipe().outputs[0].good;
        let market = site.sold_at.find(site.node, good);
        market.expect("a market").1
    }

    /// Sets what the makers there plan by the methods of eras 1 and 2, in permille.
    fn plan(&mut self, plans: [i64; 2]) {
        let cell = self.cell() as i32;
        let recipes = [1, 2].map(|era| self.method(era).recipe as u32);
        let forecast = self.sim.context_mut().world.get_mut::<DemandForecast>();
        for (recipe, plan) in recipes.into_iter().zip(plans) {
            let plan = Fx::from_permille(plan).raw();
            let row = RecipePlan { plan, used: plan };
            forecast.by_recipe.insert((cell, recipe), row);
        }
    }

    /// The share it uses today and the one it would use by the method of `era`.
    fn shares(&self, era: u8) -> [Fx; 2] {
        let (look, today) = (self.look(), self.look().today());
        let recipe = &look.services.database.recipes[self.method(era).recipe];
        let site = RecipeSite::after_change((look.world, look.services), (self.f, recipe));
        [today.used, look.used_by(recipe, &site, &today)]
    }

    /// What it earns today and what it would earn by the method of `era`.
    fn gains(&self, era: u8) -> [i64; 2] {
        let (look, today) = (self.look(), self.look().today());
        [
            look.gain_today(&today),
            look.gain_by(self.method(era), &today),
        ]
    }
}

/// A tailor sews 28 clothes a run by its first method and 42 by the second.
#[test]
fn a_new_method_sells_the_units_of_today_below_the_least_plan() {
    let mut tailor = Workshop::new("tailor");
    let units = |share: Fx, made: i64| share.raw() * made;
    for plans in [[700, 400], [400, 700]] {
        for (from, to, old, new) in [(1, 2, 28, 42), (2, 1, 42, 28)] {
            tailor.runs(from);
            tailor.plan(plans);
            let [today, then] = tailor.shares(to);
            let own = plans[usize::from(from) - 1];
            assert_eq!(today, Fx::from_permille(own), "{plans:?} from {from}");
            let sold = units(today, old).min(units(Fx::ONE, new));
            let lost = sold - units(then, new);
            assert!((0..new).contains(&lost), "{plans:?} from {from}: {lost}");
        }
    }
}

#[test]
fn both_methods_count_whole_from_the_least_plan_on() {
    let mut tailor = Workshop::new("tailor");
    tailor.plan([850, 850]);
    assert_eq!(tailor.shares(2), [Fx::ONE; 2]);
    tailor.plan([799, 800]);
    assert_eq!(tailor.shares(2), [Fx::from_permille(799), Fx::ONE]);
}

/// The second method is made to earn nine tenths of the first a run.
#[test]
fn a_worse_method_is_no_gain_at_any_plan() {
    let mut tailor = Workshop::new("tailor");
    let [first, second] = [1, 2].map(|era| tailor.method(era).recipe);
    let ctx = tailor.sim.context_mut();
    let clothes = ctx.services.database.recipes[first].outputs[0].good;
    ctx.world.get_mut::<MarketStore>().price.fill(100);
    make_dear(&mut ctx.world, clothes, 4);
    let margin = |tailor: &Workshop, recipe: usize| {
        let (look, today) = (tailor.look(), tailor.look().today());
        let recipe = &look.services.database.recipes[recipe];
        today.site.unit_margin(recipe, Terms::PLAIN)
    };
    let whole = margin(&tailor, first);
    let recipes = &mut Arc::make_mut(&mut tailor.sim.context_mut().services.database).recipes;
    let mut worse = recipes[first].clone();
    worse.index = recipes[second].index;
    worse.inputs[0].quantity += (whole / 1000) as i32;
    recipes[second] = worse;
    let less = margin(&tailor, second);
    assert!(
        (880..920).contains(&(less * 1000 / whole)),
        "{less} of {whole}"
    );
    for plan in [500, 850, 1000] {
        tailor.plan([plan, plan]);
        let [today, then] = tailor.gains(2);
        assert!(then < today, "at a plan of {plan}: {then} for {today}");
    }
}

/// Hand tools a smith makes beside its gears are sold only while their market has room.
#[test]
fn what_lies_unsold_today_is_not_sold_by_an_older_method() {
    let mut smith = Workshop::new("toolsmith");
    smith.runs(2);
    smith.plan([100, 1000]);
    let cell = smith.cell();
    for (stock, then) in [(0, Fx::ONE), (1_000_000, Fx::ZERO)] {
        let markets = smith.sim.context_mut().world.get_mut::<MarketStore>();
        markets.stock[cell] = stock;
        assert_eq!(smith.shares(1), [Fx::ONE, then], "{stock} on the shelf");
    }
}

/// The shares of a week are those from before its first change, whoever asks first.
#[test]
fn a_change_does_not_move_the_shares_of_its_week() {
    let (mut sim, f) = toolsmith();
    let ctx = sim.context_mut();
    let before = MethodShares::of(&ctx.world, &ctx.services);
    let group = ctx.world.get::<FacilityTable>().group[f] as usize;
    let groups = ctx.world.get_mut::<GroupTable>();
    (groups.cash[group], groups.aid_habit[group]) = (100_000_000, HABIT_CALCULATING);
    let gears = ctx
        .services
        .database
        .try_get_good("mill_gear", QualityGrade::Mid);
    make_dear(&mut ctx.world, gears.expect("a good"), 100);
    let db = ctx.services.database.clone();
    let def = ctx.world.get::<FacilityTable>().def_index[f] as usize;
    let recipe = &db.recipes[db.facilities[def].method(2).recipe];
    let store = ctx.world.get_mut::<InputStore>();
    for line in &recipe.inputs {
        store.set_cap(f, line.good.0, 1_000);
        store.add(f, line.good.0, 1_000);
    }
    let mut review = Review::new(ctx);
    review.look_at(f);
    review.close();
    assert_eq!(ctx.world.get::<FacilityTable>().method[f], 2, "a change");
    assert_ne!(MethodShares::of(&ctx.world, &ctx.services), before);
    assert_eq!(*MethodShares::of_week(ctx), before);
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
