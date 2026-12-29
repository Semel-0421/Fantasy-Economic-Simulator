//! A workshop that has just changed its method finds the same prices, shelves and plans: its owner
//! does not choose the way back.
use super::*;
use crate::agents::groups::{HABIT_CUSTOMARY, HABIT_FRUGAL};
use crate::testing::eras::set_price;

/// What a smith sells first and its machine, then what it buys.
const GOODS: [&str; 5] = ["hand_tools", "mill_gear", "iron", "lumber", "charcoal"];

/// Gears unsold: none; more than a smith of level one has room for without its aid (104) and with
/// it (156), but fewer than one of level two (260 and 390) or five; full.
const SHELVES: [i32; 4] = [0, 130, 200, 100_000];

/// What the makers plan of the tools and of the gears, in permille.
const PLANS: [[i64; 2]; 6] = [
    [1_000, 1_000],
    [1_000, 100],
    [500, 1_000],
    [500, 100],
    [100, 1_000],
    [100, 100],
];

/// What the owner finds when it looks.
#[derive(Clone, Copy, Debug)]
struct State {
    habit: Habit,
    level: i32,
    /// In permille of usual, by `GOODS`.
    prices: [i64; 5],
    gears: i32,
    plans: [i64; 2],
    /// Nobody there works by the other method.
    is_alone: bool,
}

impl State {
    /// Every price at nine tenths, all and eleven tenths of usual, all by all.
    fn prices() -> impl Iterator<Item = [i64; 5]> {
        (0..3_usize.pow(5)).map(|n| {
            let nth = |k: u32| [900, 1_000, 1_100][n / 3_usize.pow(k) % 3];
            [0, 1, 2, 3, 4].map(nth)
        })
    }

    /// Every state of an owner of this habit.
    fn all(habit: Habit) -> impl Iterator<Item = Self> {
        let levels = [1, 2, 5].into_iter();
        let priced = levels.flat_map(|level| Self::prices().map(move |prices| (level, prices)));
        let stocked = priced.flat_map(|at| SHELVES.map(|gears| (at, gears)));
        let planned = stocked.flat_map(|at| PLANS.map(|plans| (at, plans)));
        planned.flat_map(move |(((level, prices), gears), plans)| {
            [true, false].map(|is_alone| Self {
                habit,
                level,
                prices,
                gears,
                plans,
                is_alone,
            })
        })
    }
}

impl Workshop {
    /// A rich smith that knows two methods, every price as usual, while the rest of its trade works
    /// by the second.
    fn followed() -> Self {
        let mut smith = Self::rich_smith();
        let (f, def) = (smith.f, smith.look().def.index);
        let ctx = smith.sim.context_mut();
        let (banks, nodes) = (ctx.services.get::<NodeBanks>(), ctx.services.get());
        let table = ctx.world.get_mut::<FacilityTable>();
        let node = table.node[f];
        let nation = |row: usize| banks.nation_of(nodes, table.node[row]);
        let is_other = |&row: &usize| {
            table.level[row] > 0 && table.node[row] != node && nation(row) == nation(f)
        };
        let other = (0..table.count()).find(is_other).expect("another workshop");
        table.change_use(other, def, 2);
        table.level[other] = 5;
        for row in (0..table.count()).filter(|&row| row != f) {
            if table.def_index[row] == def {
                table.set_method(row, 2, -1);
            }
        }
        smith
    }

    fn finds(&mut self, state: State) {
        self.stands_at(state.level);
        for (key, permille) in GOODS.into_iter().zip(state.prices) {
            let good = self.good(key);
            set_price(&mut self.sim.context_mut().world, good, permille);
        }
        let gears = Market {
            price: state.prices[1],
            stock: state.gears,
            plan: state.plans[1],
        };
        self.set_market("mill_gear", gears);
        let habit = match state.habit {
            Habit::Thrifty => HABIT_FRUGAL,
            Habit::Calculating => HABIT_CALCULATING,
            Habit::Customary => HABIT_CUSTOMARY,
        };
        let world = &mut self.sim.context_mut().world;
        let group = world.get::<FacilityTable>().group[self.f] as usize;
        world.get_mut::<GroupTable>().aid_habit[group] = habit;
    }

    /// Whether the week's review would have it leave the method of `from` for that of `to`.
    fn leaves(&mut self, (from, to): (u8, u8), state: State) -> bool {
        let plans = state.plans.map(Market::asking);
        self.runs_alone(from, plans);
        if !state.is_alone {
            let (key, row) = self.makers_of(to, plans);
            let world = &mut self.sim.context_mut().world;
            world.get_mut::<DemandForecast>().by_recipe.insert(key, row);
        }
        let mut review = Review::new(self.sim.context_mut());
        let owner = Owner::of(&review.ctx.world, &review.ctx.services, self.f);
        let choices = review.choices_of(&owner.expect("an owner"), self.f);
        review.close();
        choices.iter().any(|choice| choice.method.era == to)
    }
}

fn no_way_back(mut smith: Workshop) {
    for habit in [Habit::Thrifty, Habit::Calculating, Habit::Customary] {
        let mut changes = [0; 2];
        for state in State::all(habit) {
            smith.finds(state);
            let leaves = [(1, 2), (2, 1)].map(|way| smith.leaves(way, state));
            assert_ne!(leaves, [true; 2], "there and back again: {state:?}");
            (0..2).for_each(|way| changes[way] += i32::from(leaves[way]));
        }
        assert!(changes[0] > 0, "{habit:?} never takes up the gears");
    }
}

#[test]
fn a_change_is_not_undone_at_the_same_state() {
    no_way_back(Workshop::followed());
}

#[test]
fn nor_where_no_aid_is_in_reach() {
    let mut smith = Workshop::followed();
    smith.no_aid_in_reach();
    no_way_back(smith);
}

/// 130 gears leave room for a first maker with its aid and none for one without: the aid is weighed
/// at the use of the smith that has it.
#[test]
fn a_first_maker_is_not_refused_for_the_room_it_lacks_without_its_aid() {
    let state = State {
        habit: Habit::Calculating,
        level: 1,
        prices: [1_000; 5],
        gears: 130,
        plans: [100, 1_000],
        is_alone: true,
    };
    let mut smith = Workshop::followed();
    smith.finds(state);
    assert!(smith.leaves((1, 2), state));
    assert_eq!(smith.reviewed(), 2);
}

/// The aid is weighed by the run, as production weighs it: by the week, each of these methods would
/// be better than the other.
#[test]
fn the_two_last_methods_of_a_smith_do_not_take_turns() {
    let mut smith = Workshop::supplied("toolsmith");
    let [tools, machines] = [500, 100].map(Market::asking);
    for machine in ["rune_gears", "precision_runetools"] {
        smith.set_market(machine, machines);
    }
    smith.no_way_back(&[3, 4], ["hand_tools", "mill_gear"], [tools, machines]);
}
