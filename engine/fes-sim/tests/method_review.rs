//! Once a year an owner looks at the method of a workshop (era change M1, M2, M5 to M7, M9).
use crate::common;
use common::eras::{build_in, db, fund, know_all, mid, open_rows, price_by_grade, ERAS};
use common::place::Place;
use common::{assert_conserved, assert_saved_and_loaded, coin_gap, set_market_offer};
use fes_core::Fx;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::credit_system::working_cash_need;
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::eras::{MethodReviewSystem, TradeState};
use fes_sim::agents::groups::{
    group_start_cash, HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL, KIND_COMPANY,
    KIND_STATE_ENTERPRISE,
};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::orders::RecipePlan;
use fes_sim::agents::{
    BondTable, DemandForecast, FacilityTable, GroupTable, IncomeTaxState, PurseState,
};
use fes_sim::commands::method::ChangeMethod;
use fes_sim::economy::mining_rights::{yearly_capacity, MiningRights, METAL_KEYS};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::testing::run_alone;
use fes_sim::world::WorldState;
use fes_sim::{Simulation, System};

/// More than any change here costs.
const PLENTY: i64 = 100_000_000;

impl Place {
    /// Workshops of owners who reckon, with bread so dear that every newer way of baking repays in
    /// a year, and all a bakery eats on the shelves. Machines are not there.
    fn baking(span: (u8, u8), kinds: &[&str]) -> Self {
        let mut place = Self::in_eras(span, kinds);
        price_by_grade(&mut place.sim);
        place.ask("bread", 1_000);
        for key in ["flour", "produce"] {
            place.shelve(key, 10_000);
        }
        for f in place.rows.clone() {
            place.set_owner(f, HABIT_CALCULATING, PLENTY);
        }
        place
    }

    /// Sets what every market asks for a good in any grade.
    fn ask(&mut self, key: &str, price: i32) {
        let base = mid(&self.sim, key).base_index();
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.price);
        let of_good = cells.filter(|(&good, _)| fes_core::GoodId(good).base_index() == base);
        of_good.for_each(|(_, asked)| *asked = price);
    }

    fn group(&self, f: usize) -> usize {
        usize::try_from(self.table().group[f]).expect("a group")
    }

    /// What the owner of a workshop holds above its reserve.
    fn purse(&self, f: usize) -> i64 {
        let (groups, g) = (self.sim.world().get::<GroupTable>(), self.group(f));
        let config = &db(&self.sim).config;
        groups.cash[g] - group_start_cash(config, groups.kind[g])
    }

    /// Gives a workshop's owner a habit and exactly `coins` above its reserve.
    fn set_owner(&mut self, f: usize, habit: u8, coins: i64) {
        let g = self.group(f);
        self.sim
            .context_mut()
            .world
            .get_mut::<GroupTable>()
            .aid_habit[g] = habit;
        let more = coins - self.purse(f);
        fund(&mut self.sim, g, more);
    }

    /// Goes on to the next week in which workshop `f` is due.
    fn wait_for(&mut self, f: usize) {
        let turn = self.sim.turn() + 1;
        let wait = (-(turn + f as i32)).rem_euclid(52);
        self.set_turn(turn + wait);
    }

    /// The looks of this week.
    fn look(&mut self) {
        run_alone(&mut MethodReviewSystem, self.sim.context_mut()).expect("the looks");
    }

    /// `look` in the next week workshop `f` is due, and nothing in the world moves.
    fn look_changes_nothing(&mut self, f: usize, why: &str) {
        self.wait_for(f);
        let before = self.sim.save();
        self.look();
        assert!(self.sim.save() == before, "{why}");
    }

    /// `look` in the next week workshop `f` is due; its method and since when.
    fn look_at(&mut self, f: usize) -> (u8, i32) {
        self.wait_for(f);
        self.look();
        assert_conserved(&self.sim, "after the look");
        self.method(f)
    }

    /// Another owner of the nation of the owner of `f`: a company.
    fn other_company(&self, f: usize) -> usize {
        let world = self.sim.world();
        let (groups, float) = (
            world.get::<GroupTable>(),
            &world.get::<PurseState>().node_float,
        );
        let nation = |g: usize| float[groups.node[g] as usize];
        let own = self.group(f);
        let mut others = (0..groups.count()).filter(|&g| g != own);
        let company = others.find(|&g| groups.kind[g] == KIND_COMPANY && nation(g) == nation(own));
        company.expect("a company")
    }

    /// Lets that company put many coins into bonds.
    fn add_saver(&mut self, f: usize) {
        let saver = self.other_company(f);
        fund(&mut self.sim, saver, 10_000_000_000);
    }

    fn debt(&self, f: usize) -> i64 {
        let (bonds, issuer) = (self.sim.world().get::<BondTable>(), self.group(f) as i32);
        let rows = bonds.issuer.iter().zip(&bonds.face);
        rows.filter(|(&by, _)| by == issuer)
            .map(|(_, face)| face)
            .sum()
    }

    /// The machines owners asked for in vain at a cell: the week's bid and the forecast's wish.
    fn asked_for(&self, cell: usize) -> (i32, i64) {
        let wishes = &self.sim.world().get::<TradeState>().wishes;
        let wished = wishes.get(&(cell as i32)).copied();
        (self.markets().input_bid[cell], wished.unwrap_or(0))
    }

    /// Opens a second workshop like `f` before it in the table, of another owner, that is due in
    /// the same weeks.
    fn twin(&mut self, f: usize) -> usize {
        let (owner, twin) = (self.other_company(f), f - 52);
        let table = self.table_mut();
        (table.node[twin], table.def_index[twin]) = (table.node[f], table.def_index[f]);
        (table.level[twin], table.efficiency[twin]) = (1, Fx::ONE_RAW);
        table.group[twin] = owner as i32;
        self.settle();
        self.set_owner(twin, HABIT_CALCULATING, PLENTY);
        twin
    }
}

/// Without gears an owner only asks for them, so each look of the year leaves its mark.
#[test]
fn every_workshop_is_looked_at_once_a_year() {
    let mut place = Place::baking(ERAS, &["bakery", "bakery"]);
    let cell = place.shelve("mill_gear", 0);
    let mut looks = vec![Vec::new(); 2];
    let mut asked = 0;
    for turn in 1..=52 {
        place.set_turn(turn);
        place.look();
        let now = place.asked_for(cell).1;
        let due: Vec<usize> = (0..2)
            .filter(|&i| (turn as usize + place.rows[i]).is_multiple_of(52))
            .collect();
        assert_eq!(now - asked, 26 * due.len() as i64, "week {turn}");
        due.into_iter().for_each(|i| looks[i].push(turn));
        asked = now;
    }
    assert!(looks.iter().all(|weeks| weeks.len() == 1), "{looks:?}");
}

#[test]
fn an_owner_pays_for_the_method_that_repays() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    let total = place.quote(f, 2).expect("a change").total();
    place.set_owner(f, HABIT_CALCULATING, total);
    assert_eq!(place.look_at(f), (2, place.sim.turn()));
    assert_eq!((place.purse(f), place.debt(f)), (0, 0));
}

#[test]
fn what_does_not_repay_is_left() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.ask("bread", 1);
    place.look_changes_nothing(f, "bread is worth nothing");
}

/// With bread at 140 both ways of baking end below nothing, the newer one so much nearer to it
/// that the difference would repay the change; at 180 the newer one earns.
#[test]
fn a_smaller_loss_is_no_gain() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.ask("bread", 140);
    place.look_changes_nothing(f, "it would lose by both");
    place.ask("bread", 180);
    assert_eq!(place.look_at(f).0, 2);
}

#[test]
fn a_thrifty_one_pays_from_its_own_coins() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.add_saver(f);
    let total = place.quote(f, 2).expect("a change").total();
    place.set_owner(f, HABIT_FRUGAL, total - 1);
    place.look_changes_nothing(f, "a coin is missing");
    place.set_owner(f, HABIT_FRUGAL, total);
    assert_eq!(place.look_at(f).0, 2);
}

#[test]
fn bonds_bring_what_an_owner_lacks_or_nothing_is_sold() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.add_saver(f);
    let total = place.quote(f, 2).expect("a change").total();
    place.set_owner(f, HABIT_CALCULATING, total - PLENTY);
    place.look_changes_nothing(f, "no company may borrow so much");
    place.set_owner(f, HABIT_CALCULATING, total - 100_000);
    assert_eq!(place.look_at(f).0, 2);
    let (left, debt) = (place.purse(f), place.debt(f));
    assert_eq!(left, debt - 100_000, "all the bonds brought");
    assert!(
        (0..1_000).contains(&left),
        "no more than the parts take: {left}"
    );
}

#[test]
fn no_gears_no_change_but_a_bid() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    let cell = place.shelve("mill_gear", 0);
    let mut plain = Place::baking(ERAS, &["bakery"]);
    let purse = place.purse(f);
    assert_eq!(place.look_at(f), (1, -1));
    assert_eq!(place.asked_for(cell), (26, 26));
    assert_eq!(place.purse(f), purse);
    assert_saved_and_loaded(&place.sim);

    let industry = |place: &mut Place| {
        place.set_turn(13);
        let mut forecast = DemandForecastSystem::default();
        forecast
            .execute(place.sim.context_mut())
            .expect("a forecast");
        let values = forecast.live_values();
        let held = values
            .iter()
            .find(|v| v.name == "DemandForecastSystem.industry");
        held.expect("the industry").values.clone()
    };
    let mut expected = industry(&mut plain);
    expected[cell] += 26;
    assert_eq!(industry(&mut place), expected);
    assert_eq!(place.asked_for(cell), (26, 0), "a wish is told once");
}

/// Whether a save of the place is taken once `damage` was done to it.
fn loads(place: &Place, damage: impl FnOnce(&mut WorldState)) -> bool {
    let services = &place.sim.context().services;
    let load = |save: &[u8]| {
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, save)
    };
    let mut other = load(&place.sim.save()).expect("a sound save");
    damage(&mut other.context_mut().world);
    load(&other.save()).is_ok()
}

#[test]
fn a_wish_at_no_market_is_refused() {
    let place = Place::baking(ERAS, &["bakery"]);
    let cells = place.markets().cell_count() as i32;
    let load = |cell: i32| {
        loads(&place, |world| {
            world.get_mut::<TradeState>().wishes = [(cell, 26)].into();
        })
    };
    assert_eq!([cells - 1, cells, -1].map(load), [true, false, false]);
}

#[test]
fn a_figure_no_year_leaves_is_refused() {
    let place = Place::baking(ERAS, &["bakery"]);
    let load = |key: &str, figure: i32| {
        let good = mid(&place.sim, key).base_index() as usize;
        loads(&place, |world| {
            world.get_mut::<TradeState>().figure[good] = figure;
        })
    };
    let floor = db(&place.sim).config.eras.figure_floor_permille as i32;
    assert_eq!([floor, floor - 1].map(|f| load("bread", f)), [true, false]);
    for key in METAL_KEYS {
        assert_eq!(
            [1000, 999, 1001].map(|f| load(key, f)),
            [true, false, false],
            "{key}"
        );
    }
}

#[test]
fn a_plan_of_no_recipe_or_market_is_refused() {
    let place = Place::baking(ERAS, &["bakery"]);
    let cells = place.markets().cell_count() as i32;
    let recipes = db(&place.sim).recipes.len() as u32;
    let load = |(key, asked, rest, used)| {
        loads(&place, |world| {
            let forecast = world.get_mut::<DemandForecast>();
            forecast.by_recipe = [(key, RecipePlan { asked, rest, used })].into();
        })
    };
    let last = (cells - 1, recipes - 1);
    assert!(load((last, 0, 0, 0)));
    assert!(load((last, Fx::ONE_RAW, Fx::ONE_RAW, Fx::ONE_RAW)));
    let damaged = [
        ((cells, 0), 0, 0, 0),
        ((-1, 0), 0, 0, 0),
        ((0, recipes), 0, 0, 0),
        (last, -1, 0, 0),
        (last, 0, -1, 0),
        (last, 0, 0, -1),
        (last, Fx::ONE_RAW + 1, 0, 0),
        (last, 0, Fx::ONE_RAW + 1, 0),
        (last, 0, 0, Fx::ONE_RAW + 1),
    ];
    for row in damaged {
        assert!(!load(row), "{row:?}");
    }
    let of_cell = |plan: i64| {
        loads(&place, |world| {
            world.get_mut::<DemandForecast>().plan[0] = plan;
        })
    };
    assert_eq!(
        [0, Fx::ONE_RAW, -1, Fx::ONE_RAW + 1].map(of_cell),
        [true, true, false, false]
    );
}

#[test]
fn a_method_its_type_does_not_have_is_refused() {
    let place = Place::baking(ERAS, &["bakery"]);
    let load = |era: u8| {
        loads(&place, |world| {
            world.get_mut::<FacilityTable>().method[place.rows[0]] = era;
        })
    };
    assert_eq!([0, 1, 2, 3].map(load), [false, true, true, false]);
}

#[test]
fn a_method_taken_up_after_the_save_is_refused() {
    let place = Place::baking(ERAS, &["bakery"]);
    let turn = place.sim.turn();
    let load = |taken_up: i32| {
        loads(&place, |world| {
            world.get_mut::<FacilityTable>().method_turn[place.rows[0]] = taken_up;
        })
    };
    let loaded = [-2, -1, turn, turn + 1].map(load);
    assert_eq!(loaded, [false, true, true, false]);
}

/// An owner who could not pay for the machines does not ask for them.
#[test]
fn who_cannot_pay_asks_for_nothing() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 25);
    place.set_owner(f, HABIT_FRUGAL, 1_000);
    place.look_changes_nothing(f, "the works alone cost more");
}

#[test]
fn two_owners_and_the_last_gears() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let second = place.rows[0];
    let first = place.twin(second);
    let cell = place.shelve("mill_gear", 30);
    let purse = place.purse(second);
    assert_eq!(place.look_at(first), (2, place.sim.turn()));
    assert_eq!(place.method(second), (1, -1));
    assert_eq!(place.purse(second), purse);
    assert_eq!(place.markets().owned_units(cell), 4);
    assert_eq!(place.asked_for(cell), (22, 22), "the four left are counted");
}

/// Its fuel has failed: neither the rest nor the room at the place holds it back, and the best of
/// the older ways is taken.
#[test]
fn an_owner_without_fuel_goes_back() {
    let mut place = Place::baking((3, 3), &["bakery"]);
    let f = place.rows[0];
    place.wait_for(f);
    let turn = place.sim.turn();
    place.table_mut().set_method(f, 3, turn - 10);
    place.shelve("aether_fuel", 1_000);
    place.look();
    assert_eq!(place.method(f), (3, turn - 10), "with fuel it stays");
    place.shelve("aether_fuel", 0);
    let total = place.quote(f, 2).expect("a way back").total();
    assert_eq!(total, place.works(f), "no machines");
    place.set_owner(f, HABIT_CALCULATING, total);
    place.look();
    assert_eq!(place.method(f), (2, turn));
    assert_eq!(place.purse(f), 0);
    assert_conserved(&place.sim, "after the way back");
}

#[test]
fn a_workshop_without_group_keeps_its_working_cash() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.table_mut().group[f] = -1;
    let ctx = place.sim.context();
    let database = db(&place.sim);
    let refs = Refs {
        db: &database,
        nodes: ctx.services.get(),
        banks: ctx.services.get(),
    };
    let keeps = working_cash_need(&ctx.world, refs, f);
    assert!(keeps > 0);
    let total = place.quote(f, 2).expect("a change").total();
    let hold = |place: &mut Place, coins: i64| {
        place.table_mut().cash[f] = coins;
        place.settle();
    };
    hold(&mut place, keeps + total - 1);
    place.look_changes_nothing(f, "it would touch its working cash");
    hold(&mut place, keeps + total);
    assert_eq!(place.look_at(f).0, 2);
    assert_eq!(place.table().cash[f], keeps);
}

/// What a workshop pays for its own change is no loss: the year taxes the same profit and counts
/// no year of loss, also when the change falls in the week of the tax.
#[test]
fn a_workshop_that_pays_for_itself_had_no_bad_year() {
    let year = |change_in: Option<i32>| {
        let mut place = Place::baking(ERAS, &["bakery"]);
        let f = place.rows[0];
        place.shelve("mill_gear", 26);
        let total = place.quote(f, 2).expect("a change").total();
        (place.table_mut().group[f], place.table_mut().cash[f]) = (-1, 10 * total);
        place.settle();
        IncomeTaxSystem
            .execute(place.sim.context_mut())
            .expect("the books open");
        place.table_mut().cash[f] += 50_000;
        place.settle();
        let taxes = |place: &Place| {
            let world = place.sim.world();
            let (books, cash) = (world.get::<IncomeTaxState>(), place.table().cash[f]);
            (books.facility_profit(f, cash), cash)
        };
        if let Some(turn) = change_in {
            place.set_turn(turn);
            let change = place.quote(f, 2).expect("a change");
            place.carry_out(change, Account::Facility(f as i32));
        }
        place.set_turn(52);
        let (profit, cash) = taxes(&place);
        IncomeTaxSystem
            .execute(place.sim.context_mut())
            .expect("the tax");
        let paid = cash - place.table().cash[f];
        assert_conserved(&place.sim, "after the tax");
        (profit, paid, place.table().loss_years[f])
    };
    let plain = year(None);
    assert_eq!((plain.0, plain.2), (50_000, 0));
    assert!(plain.1 > 0, "a tax");
    assert_eq!([30, 52].map(|turn| year(Some(turn))), [plain; 2]);
}

#[test]
fn the_states_mines_pay_from_their_enterprise() {
    let mut place = Place::baking(ERAS, &["mine", "bakery"]);
    let (f, bakery) = (place.rows[0], place.rows[1]);
    let (kinds, nodes) = {
        let groups = place.sim.world().get::<GroupTable>();
        (groups.kind.clone(), groups.node.clone())
    };
    let float = place.sim.world().get::<PurseState>().node_float.clone();
    let here = float[place.table().node[f] as usize];
    let state = (0..kinds.len())
        .find(|&g| kinds[g] == KIND_STATE_ENTERPRISE && float[nodes[g] as usize] == here);
    place.table_mut().group[f] = state.expect("a state enterprise") as i32;
    place.table_mut().level[bakery] = 0;
    place.ask("ore", 1_000);
    place.shelve("mill_gear", 26);
    place.add_saver(f);
    let total = place.quote(f, 2).expect("a change").total();
    place.set_owner(f, HABIT_CUSTOMARY, total - 1);
    place.look_changes_nothing(f, "no bond and no treasury helps the enterprise");
    place.set_owner(f, HABIT_CUSTOMARY, total);
    assert_eq!(place.look_at(f).0, 2);
    assert_eq!((place.purse(f), place.debt(f)), (0, 0));
}

#[test]
fn the_players_workshop_is_left_alone() {
    let mut place = Place::baking(ERAS, &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    place.hand_over(f, PLENTY);
    place.look_changes_nothing(f, "the player decides");
}

/// One place is left under M5. The player's command runs before the looks of the week.
#[test]
fn the_players_command_goes_first() {
    let run = |commands: bool| {
        let mut place = Place::baking(ERAS, &["bakery", "bakery", "bakery"]);
        let [player, owner, changed] = place.rows[..] else {
            unreachable!("three bakeries");
        };
        place.wait_for(owner);
        let turn = place.sim.turn();
        place.table_mut().set_method(changed, 2, turn - 5);
        place.shelve("mill_gear", 60);
        place.hand_over(player, PLENTY);
        if commands {
            let command = ChangeMethod {
                facility: player as i32,
                method: 2,
            };
            place.sim.context_mut().commands.enqueue(command);
        }
        place.sim.step().expect("a week");
        [place.method(player).0, place.method(owner).0]
    };
    assert_eq!(run(true), [2, 1]);
    assert_eq!(run(false), [1, 2], "the look was due");
}

/// A solith mine of the sample world, every other workshop closed, gears beside it.
fn solith_mine() -> Place {
    let mut sim = build_in(ERAS, 42);
    know_all(&mut sim, 2);
    let f = open_rows(&sim, "solith_mine")[0];
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<fes_sim::agents::DemandForecast>()
        .plan
        .fill(Fx::ONE_RAW);
    let table = world.get_mut::<FacilityTable>();
    let level = table.level[f];
    table.level.fill(0);
    table.level[f] = level;
    let mut place = Place { sim, rows: vec![f] };
    place.settle();
    price_by_grade(&mut place.sim);
    place.ask("solith", 1_000);
    place.shelve("mill_gear", 26 * level);
    place.shelve("hand_tools", 1_000);
    place.set_owner(f, HABIT_CALCULATING, PLENTY);
    place
}

#[test]
fn a_solith_mine_under_a_full_quota_sees_no_gain() {
    let mut place = solith_mine();
    let f = place.rows[0];
    place.wait_for(f);
    let ctx = place.sim.context_mut();
    let today = yearly_capacity(&ctx.world, &ctx.services, f);
    let (turn, rights) = (ctx.turn(), ctx.world.get_mut::<MiningRights>());
    let row = rights.row(f).expect("a right");
    (rights.share[row], rights.share_weeks[row]) = (today, 52);
    rights.expires_turn[row] = turn + 520;
    let before = place.sim.save();
    place.look();
    assert!(place.sim.save() == before, "it may dig no more than today");
    let ctx = place.sim.context_mut();
    ctx.world.get_mut::<MiningRights>().share[row] = 2 * today;
    place.look();
    assert_eq!(place.method(f), (2, turn));
    assert_conserved(&place.sim, "after the change");
}

/// The sample world with era 2 known everywhere, rich owners, and gears for two workshops in every
/// market that carries them.
fn known() -> Simulation {
    let mut sim = build_in(ERAS, 42);
    know_all(&mut sim, 2);
    (0..sim.world().get::<GroupTable>().count()).for_each(|g| fund(&mut sim, g, PLENTY));
    let gears = mid(&sim, "mill_gear");
    let cells = sim.world().get::<MarketStore>().cell_good.clone();
    let cells = cells
        .iter()
        .enumerate()
        .filter(|(_, &good)| good == gears.0);
    cells.for_each(|(cell, _)| set_market_offer(&mut sim, cell, 52));
    sim
}

/// How many workshops changed their method, and how many machines were looked for in vain.
fn stirred(sim: &Simulation) -> (usize, i64) {
    let changed = &sim.world().get::<FacilityTable>().method_turn;
    let wished = sim.world().get::<TradeState>().wishes.values();
    (changed.iter().filter(|&&t| t >= 0).count(), wished.sum())
}

#[test]
fn one_and_eight_workers_agree() {
    let run = |workers| {
        let mut sim = known();
        sim.set_workers(workers);
        let gap = coin_gap(&sim);
        let mut wished = 0;
        for week in 1..=60 {
            sim.step().expect("a week");
            assert_eq!(coin_gap(&sim), gap, "week {week}");
            wished += stirred(&sim).1;
        }
        (sim.save(), stirred(&sim).0, wished)
    };
    let one = run(1);
    assert!(one.1 > 0, "some owner changed");
    assert!(one.2 > 0, "some owner found no machines");
    assert!(one == run(8));
}

#[test]
fn a_save_between_two_reviews_goes_on_the_same() {
    let mut sim = known();
    let services = &sim.context().services;
    let held = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Vec::new();
    for turn in 1..=20 {
        sim.step().expect("a week");
        for loaded in &mut loaded {
            let loaded: &mut Simulation = loaded;
            loaded.step().expect("a week");
            assert_eq!(loaded.world_hash(), sim.world_hash(), "week {turn}");
        }
        if turn == 5 || turn == 13 {
            assert!(stirred(&sim).0 > 0, "week {turn}");
            let (db, map) = held.clone();
            loaded.push(Simulation::load(db, map, &sim.save()).expect("load"));
        }
    }
}
