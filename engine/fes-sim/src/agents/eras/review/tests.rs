use super::*;
use crate::agents::companies::CompanyState;
use crate::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use crate::agents::orders::RecipePlan;
use crate::agents::{DemandForecast, InputStore};
use crate::economy::mining_rights::{yearly_capacity, MiningRights};
use crate::testing::companies::{stand, Standing};
use crate::testing::eras::{finish, four_eras, make_dear, open_row, toolsmith};
use crate::Simulation;
use fes_core::QualityGrade;
use std::sync::Arc;

mod abroad;
mod way_back;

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
    assert_eq!(Habit::Thrifty.aids(), AidUse::Never);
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
    let same = |old, new| same_units(permille(500).raw() * old, Fx::ONE_RAW * new);
    assert_eq!(same(8, 12).raw(), permille(500).raw() * 8 / 12);
    assert_eq!(same(12, 4), Fx::ONE, "never more than all");
    assert_eq!(same(0, 12), Fx::ZERO, "no room for what it never sold");
}

/// How the market of a good stands, with what its makers plan.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Market {
    /// In thousandths of the usual price.
    price: i64,
    stock: i32,
    /// In permille of capacity.
    plan: i64,
}

impl Market {
    /// Dear, its shelf empty.
    const SHORT: Self = Self::at(2000, 0, 1000);
    /// Less than the usual price is paid, though the shelf is empty.
    const CHEAP: Self = Self::at(900, 0, 100);
    const FULL: Self = Self::at(1000, 1_000_000, 100);

    const fn at(price: i64, stock: i32, plan: i64) -> Self {
        Self { price, stock, plan }
    }

    /// At the usual price with an empty shelf it asks, for `plan` of what its makers could make.
    const fn asking(plan: i64) -> Self {
        Self::at(1000, 0, plan)
    }

    fn row(self) -> RecipePlan {
        let plan = Fx::from_permille(self.plan).raw();
        RecipePlan::new(plan, plan)
    }
}

/// A workshop of the first era beside others whose plans a test sets.
struct Workshop {
    sim: Simulation,
    f: usize,
    habit: Habit,
}

impl Workshop {
    fn new(kind: &str) -> Self {
        let sim = four_eras();
        let f = open_row(&sim, kind);
        let habit = Habit::Calculating;
        Self { sim, f, habit }
    }

    /// A workshop of any kind with the inputs of all its methods, every good at its usual price.
    fn supplied(kind: &str) -> Self {
        let mut workshop = Self::new("toolsmith");
        let (f, db) = (workshop.f, workshop.sim.context().services.database.clone());
        let def = db.facilities.iter().find(|def| def.key == kind);
        let def = def.expect("a type");
        let world = &mut workshop.sim.context_mut().world;
        let table = world.get_mut::<FacilityTable>();
        table.change_use(f, def.index, def.methods[0].era);
        let markets = world.get_mut::<MarketStore>();
        for (price, &good) in markets.price.iter_mut().zip(&markets.cell_good) {
            *price = markets.good_usual_price[good as usize];
        }
        workshop.fill_store();
        workshop
    }

    /// A toolsmith that may take up the gears, its owner rich and calculating.
    fn rich_smith() -> Self {
        let (sim, f) = toolsmith();
        let habit = Habit::Calculating;
        let mut smith = Self { sim, f, habit };
        let world = &mut smith.sim.context_mut().world;
        let group = world.get::<FacilityTable>().group[f] as usize;
        let groups = world.get_mut::<GroupTable>();
        (groups.cash[group], groups.aid_habit[group]) = (100_000_000, HABIT_CALCULATING);
        smith.fill_store();
        smith
    }

    fn fill_store(&mut self) {
        let db = self.sim.context().services.database.clone();
        let recipes = self.look().def.methods.iter();
        let recipes: Vec<_> = recipes.map(|method| &db.recipes[method.recipe]).collect();
        let store = self.sim.context_mut().world.get_mut::<InputStore>();
        for good in recipes.iter().flat_map(|recipe| &recipe.inputs) {
            let good = good.good.0;
            store.set_cap(self.f, good, 1_000);
            store.add(self.f, good, 1_000 - store.held(self.f, good));
        }
    }

    /// The method it runs after its owner's look.
    fn reviewed(&mut self) -> u8 {
        let mut review = Review::new(self.sim.context_mut());
        review.look_at(self.f);
        review.close();
        self.sim.world().get::<FacilityTable>().method[self.f]
    }

    fn good(&self, key: &str) -> GoodId {
        let db = &self.sim.context().services.database;
        db.try_get_good(key, QualityGrade::Mid).expect("a good")
    }

    fn look(&self) -> Look<'_> {
        let ctx = self.sim.context();
        Look::new(&ctx.world, &ctx.services, self.f, self.habit)
    }

    fn runs(&mut self, era: u8) {
        let table = self.sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(self.f, era, -1);
    }

    fn stands_at(&mut self, level: i32) {
        let table = self.sim.context_mut().world.get_mut::<FacilityTable>();
        table.level[self.f] = level;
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

    /// Its recipes ask for an aid that no market has.
    fn no_aid_in_reach(&mut self) {
        let methods = self.look().def.methods.clone();
        let db = Arc::make_mut(&mut self.sim.context_mut().services.database);
        let unknown = GoodId(db.goods.len() as i32);
        db.goods.push(db.goods[0].clone());
        for method in methods {
            let aids = &mut db.recipes[method.recipe].aids;
            aids.iter_mut().for_each(|aid| aid.good = unknown);
        }
    }

    /// Sets what the makers there plan by the methods of eras 1 and 2, in permille.
    fn plan(&mut self, plans: [i64; 2]) {
        let cell = self.cell() as i32;
        let recipes = [1, 2].map(|era| self.method(era).recipe as u32);
        let forecast = self.sim.context_mut().world.get_mut::<DemandForecast>();
        for (recipe, plan) in recipes.into_iter().zip(plans) {
            let plan = Fx::from_permille(plan).raw();
            let row = RecipePlan::new(plan, plan);
            forecast.by_recipe.insert((cell, recipe), row);
        }
    }

    fn set_market(&mut self, key: &str, state: Market) {
        let good = self.good(key);
        let site = self.look().today().site;
        let cell = site.sold_at.find(site.node, good).expect("a market").1;
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let usual = i64::from(markets.good_usual_price[good.0 as usize]);
        markets.price[cell] = (usual * state.price / 1000) as i32;
        markets.stock[cell] = state.stock;
    }

    /// Runs the method of `era` alone at its market: the forecast has its row and no other, by the
    /// markets of what it sells first and of its machine.
    fn runs_alone(&mut self, era: u8, states: [Market; 2]) {
        self.runs(era);
        let ((cell, recipe), row) = self.makers_of(era, states);
        let forecast = self.sim.context_mut().world.get_mut::<DemandForecast>();
        forecast.plan[cell as usize] = states[0].row().asked;
        forecast.by_recipe = [((cell, recipe), row)].into();
    }

    /// The row of the makers by the method of `era` in the forecast.
    fn makers_of(&self, era: u8, [first, machine]: [Market; 2]) -> ((i32, u32), RecipePlan) {
        let recipe = self.method(era).recipe;
        let row = match self.sim.context().services.database.machine_made(recipe) {
            Some(_) => RecipePlan::of_machine(machine.row(), first.row()),
            None => first.row(),
        };
        ((self.cell() as i32, recipe as u32), row)
    }

    /// Of the methods of `eras` none is better than another that is better than it, while the
    /// markets of what it sells first and of its machine stand like `states`.
    fn no_way_back(&mut self, eras: &[u8], goods: [&str; 2], states: [Market; 2]) {
        let set = |(key, state)| self.set_market(key, state);
        goods.into_iter().zip(states).for_each(set);
        let mut changes = 0;
        let pairs = eras.iter().flat_map(|a| eras.iter().map(move |b| (*a, *b)));
        for (from, to) in pairs.filter(|(from, to)| from != to) {
            self.runs_alone(from, states);
            let gain = self.gain_from(to);
            if gain <= 0 {
                continue;
            }
            changes += 1;
            self.runs_alone(to, states);
            let back = self.gain_from(from);
            let case = format!("{from} and {to}, {goods:?} {states:?}");
            assert!(back <= 0, "{case}: {gain} and {back}");
        }
        assert!(changes > 0, "{goods:?} {states:?}: something is better");
    }

    /// What a week by the method of `era` brings more than today's, as the review counts it.
    fn gain_from(&self, era: u8) -> i64 {
        let [today, then] = self.gains(era);
        then - today.max(0)
    }

    /// The share it uses today and the one it would use by the method of `era`.
    fn shares(&self, era: u8) -> [Fx; 2] {
        let (look, today) = (self.look(), self.look().today());
        let then = look.by_method(self.method(era), &today);
        [today, then].map(|working| working.run.used.share)
    }

    /// The units of `good` it sells a run today and would sell by the method of `era`, in raw Fx.
    fn sold(&self, era: u8, good: &str) -> [i64; 2] {
        let (look, today) = (self.look(), self.look().today());
        let good = self.good(good);
        let then = look.by_method(self.method(era), &today);
        [today, then].map(|working| working.site.sells(working.recipe, &working.run, good))
    }

    /// The tools and gears it sells a run by the second method, in tenths, while their markets stand
    /// like `states`.
    fn tenths_sold(&mut self, states: [Market; 2]) -> [i64; 2] {
        let goods = ["hand_tools", "mill_gear"];
        let set = |(key, state)| self.set_market(key, state);
        goods.into_iter().zip(states).for_each(set);
        self.runs_alone(2, states);
        goods.map(|key| self.sold(3, key)[0] * 10 / Fx::ONE_RAW)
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
        today.site.unit_margin(recipe, Fx::ONE, Terms::PLAIN)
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

/// Of the hand tools a smith makes beside its gears no more are sold than their market takes, and
/// none while too many lie there.
#[test]
fn what_lies_unsold_today_is_not_sold_by_an_older_method() {
    let mut smith = Workshop::supplied("toolsmith");
    let gears = Market::asking(1000);
    let tenth = same_units(Fx::from_permille(100).raw() * 12, Fx::ONE_RAW * 8);
    for (tools, then) in [
        (Market::asking(1000), Fx::ONE),
        (Market::asking(100), tenth),
        (Market::FULL, Fx::ZERO),
    ] {
        smith.set_market("hand_tools", tools);
        smith.set_market("mill_gear", gears);
        smith.runs_alone(2, [tools, gears]);
        assert_eq!(smith.shares(1), [Fx::ONE, then], "{tools:?}");
    }
}

/// The thrifty make seven tenths of what a method with an aid of quantity says, and so do others
/// whose aid no market in reach has: 12 barrels by the first method, 12.6 by the second.
#[test]
fn what_is_made_without_the_aid_is_what_is_sold() {
    for habit in [Habit::Thrifty, Habit::Calculating] {
        let mut cooper = Workshop::supplied("cooperage");
        cooper.habit = habit;
        cooper.no_aid_in_reach();
        cooper.plan([500, 500]);
        let made = [12_000, 18 * 700].map(|thousandths| Fx::from_permille(thousandths).raw());
        for (from, to) in [(1, 2), (2, 1)] {
            cooper.runs(from);
            let [today, then] = cooper.shares(to);
            assert_eq!(today, Fx::from_permille(500));
            let [sold, after] = [(from, today), (to, then)]
                .map(|(era, share)| share.mul_int(made[usize::from(era) - 1]));
            assert!(
                (0..20).contains(&(sold - after)),
                "{habit:?} from {from}: {sold} units sold today, {after} then"
            );
        }
    }
}

/// A mine whose right covers less than its market takes counts what it may dig today, and no more
/// by the first method.
#[test]
fn a_mine_counts_what_its_right_covers() {
    let mut mine = Workshop::supplied("solith_mine");
    mine.habit = Habit::Thrifty;
    mine.plan([600, 600]);
    mine.runs(2);
    let ctx = mine.sim.context_mut();
    let yearly = yearly_capacity(&ctx.world, &ctx.services, mine.f);
    let (turn, solith) = (ctx.turn(), 0);
    let rights = ctx.world.get_mut::<MiningRights>();
    rights.hold_for_test(mine.f, 0, solith, turn + 520);
    let row = rights.row(mine.f).expect("its right");
    (rights.share[row], rights.share_weeks[row]) = (yearly * 3 / 10, 52);
    let sold = mine.sold(1, "solith").map(|units| units * 10 / Fx::ONE_RAW);
    assert_eq!(sold, [125, 125], "three tenths of 60, made without the aid");
}

/// Seven tenths of the tools and gears of the second method are fewer than are written, so the way
/// back does not find buyers for the rest.
#[test]
fn a_thrifty_smith_does_not_pay_twice() {
    let mut smith = Workshop::supplied("toolsmith");
    smith.habit = Habit::Thrifty;
    let (goods, states) = (["hand_tools", "mill_gear"], [500, 100].map(Market::asking));
    smith.no_way_back(&[1, 2], goods, states);
}

/// Gears that a workshop of its level has room for when it looks at them have room once it makes
/// them.
#[test]
fn a_larger_smith_finds_the_same_room_after_the_change() {
    let mut smith = Workshop::supplied("toolsmith");
    smith.habit = Habit::Thrifty;
    smith.stands_at(2);
    let gears = Market {
        stock: 200,
        ..Market::asking(100)
    };
    for tools in [1000, 500].map(Market::asking) {
        smith.no_way_back(&[1, 2], ["hand_tools", "mill_gear"], [tools, gears]);
    }
}

/// Prices and shelves stay as they are, and the method that runs is the only one with makers: what
/// is worth a change is not worth the way back.
#[test]
fn no_two_methods_are_each_better_than_the_other() {
    let states = [Market::SHORT, Market::CHEAP, Market::FULL];
    let mut foundry = Workshop::supplied("gear_foundry");
    for gears in states {
        foundry.no_way_back(&[3, 4], ["rune_gears"; 2], [gears; 2]);
    }
    let mut smith = Workshop::supplied("toolsmith");
    let both = states.map(|tools| states.map(|gears| [tools, gears]));
    // The usual prices, by what is planned of each and what lies there.
    let tools = [(0, 1000), (600, 1000), (0, 300)];
    let gears = [0, 400].map(|stock| [100, 500, 700, 1000].map(|plan| (stock, plan)));
    let usual = |(stock, plan)| Market::at(1000, stock, plan);
    let usual = tools.map(|tools| {
        gears
            .concat()
            .into_iter()
            .map(move |gears| [tools, gears].map(usual))
    });
    for states in both.concat().into_iter().chain(usual.into_iter().flatten()) {
        smith.no_way_back(&[1, 2, 3, 4], ["hand_tools", "mill_gear"], states);
    }
}

/// Little is planned of a machine whose price and shelf still ask for it: another method for the
/// same machine does not sell more of it.
#[test]
fn a_new_way_to_the_same_machine_finds_its_makers_plan() {
    let mut foundry = Workshop::supplied("gear_foundry");
    foundry.no_way_back(&[3, 4], ["rune_gears"; 2], [Market::asking(100); 2]);
    let mut smith = Workshop::supplied("toolsmith");
    let goods = ["hand_tools", "mill_gear"];
    smith.no_way_back(&[2, 3, 4], goods, [Market::SHORT, Market::asking(100)]);
}

/// By any method for both, a smith counts as used for the good that sells more of its runs. The
/// other one counts for what its market takes, while its shelf has room. In tenths of a unit.
#[test]
fn a_smith_counts_for_the_good_that_sells_more() {
    let mut smith = Workshop::supplied("toolsmith");
    let (wanted, little) = (Market::asking(1000), Market::asking(100));
    let cases = [
        ([wanted, little], [120, 6]),
        ([wanted, Market::FULL], [120, 0]),
        ([little, wanted], [12, 60]),
        ([Market::FULL, wanted], [0, 60]),
    ];
    for (states, sold) in cases {
        assert_eq!(smith.tenths_sold(states), sold, "{states:?}");
        assert_eq!(smith.shares(3), [Fx::ONE; 2], "{states:?}");
    }
}

/// Runs its market wants no less for the tools are not runs for the gears, which then need room.
#[test]
fn a_smith_wanted_the_same_for_both_runs_for_the_tools() {
    let mut smith = Workshop::supplied("toolsmith");
    let full = |plan| Market {
        plan,
        ..Market::FULL
    };
    for (plan, [tools, gears]) in [(1000, [120, 60]), (100, [12, 6])] {
        let asked = Market::asking(plan);
        assert_eq!(smith.tenths_sold([asked; 2]), [tools, gears]);
        assert_eq!(smith.tenths_sold([asked, full(plan)]), [tools, 0]);
        assert_eq!(smith.tenths_sold([full(plan), asked]), [tools, gears]);
    }
}

/// The market holds gears for 26 weeks of a smith without its aid, 4 a week, or of one with it, 6.
#[test]
fn a_smith_without_its_aid_finds_room_for_fewer_gears() {
    let mut smith = Workshop::supplied("toolsmith");
    let mut sold = |habit, stock| {
        smith.habit = habit;
        let gears = Market {
            stock,
            ..Market::asking(100)
        };
        smith.tenths_sold([Market::asking(1000), gears])
    };
    assert_eq!(
        [104, 105].map(|n| sold(Habit::Thrifty, n)),
        [[83, 4], [83, 0]]
    );
    let aided = [156, 157].map(|n| sold(Habit::Calculating, n));
    assert_eq!(aided, [[120, 6], [120, 0]]);
}

/// A foundry makes nothing beside its machines, so what lies unsold of them counts the same before
/// and after a change.
#[test]
fn a_foundry_sells_the_machines_of_today() {
    let mut foundry = Workshop::supplied("gear_foundry");
    let gears = Market {
        plan: 500,
        ..Market::FULL
    };
    foundry.set_market("rune_gears", gears);
    for (from, to, made) in [(3, 4, 64), (4, 3, 40)] {
        foundry.runs_alone(from, [gears; 2]);
        let [today, then] = foundry.sold(to, "rune_gears");
        assert!(today > 0, "from {from}");
        let sold = today.min(made * Fx::ONE_RAW);
        assert!((0..made).contains(&(sold - then)), "{from}: {sold} {then}");
    }
}

/// No smith makes gears there yet: they count only where the market asks for them, and without them
/// a new method sells the tools of today.
#[test]
fn a_smith_takes_up_gears_only_where_they_are_asked_for() {
    for gears in [Market::SHORT, Market::CHEAP, Market::FULL] {
        let mut smith = Workshop::rich_smith();
        smith.set_market("hand_tools", Market::FULL);
        smith.set_market("mill_gear", gears);
        smith.runs_alone(1, [Market::FULL, gears]);
        let [today, then] = smith.shares(2);
        let (used, method) = match gears {
            Market::SHORT => (Fx::ONE, 2),
            _ => (same_units(today.raw() * 8, Fx::ONE_RAW * 12), 1),
        };
        assert_eq!(then, used, "{gears:?}");
        assert_eq!(smith.reviewed(), method, "{gears:?}");
    }
}

/// The shares of a week are those from before its first change, whoever asks first.
#[test]
fn a_change_does_not_move_the_shares_of_its_week() {
    let mut smith = Workshop::rich_smith();
    let gears = smith.good("mill_gear");
    let ctx = smith.sim.context_mut();
    let before = MethodShares::of(&ctx.world, &ctx.services);
    make_dear(&mut ctx.world, gears, 100);
    assert_eq!(smith.reviewed(), 2, "a change");
    let ctx = smith.sim.context_mut();
    assert_ne!(MethodShares::of(&ctx.world, &ctx.services), before);
    assert_eq!(*MethodShares::of_week(ctx), before);
}

/// A founded company pays for a method from what it holds above the reserve of a family.
#[test]
fn a_founded_company_spends_above_the_reserve_of_a_family() {
    let mut smith = Workshop::rich_smith();
    let ctx = smith.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.group_start_cash[usize::from(KIND_PRIVATE_ENTERPRISE)] = 100_000;
    config.group_start_cash[usize::from(KIND_COMPANY)] = 900_000;
    let company = ctx.world.get::<FacilityTable>().group[smith.f];
    let own = STANDS.map(|stands| {
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.kind[company as usize] = KIND_COMPANY;
        groups.cash[company as usize] = 1_000_000;
        if let Some(stands) = stands {
            stand(&mut ctx.world, company, stands);
        }
        Owner::of(&ctx.world, &ctx.services, smith.f).map(|owner| owner.own)
    });
    assert_eq!(own, [Some(100_000), Some(900_000), None, None]);
}

/// No founded company; an open one, one behind on a debt and one that winds up.
const STANDS: [Option<Standing>; 4] = [
    None,
    Some((CompanyState::Open, false)),
    Some((CompanyState::Open, true)),
    Some((CompanyState::WindingUp, false)),
];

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
    let other = groups.add(KIND_COMPANY, 0, -1, 0, false);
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
