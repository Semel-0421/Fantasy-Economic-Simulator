//! A workshop takes up another method: what that costs, what stands against it and what it leaves
//! behind (era change M3 to M5, M7, M8, C1, C2).
use crate::common;
use common::bank_kit::cash;
use common::credibility::add_supply;
use common::eras::{db, fund, know_all, mid, price_by_grade, still_in, worth, ERAS};
use common::seasons::Farmland;
use common::{assert_conserved, assert_saved_and_loaded, coin_gap, free_config, set_market_offer};
use fes_core::{GoodId, QualityGrade};
use fes_data::defs::RecipeDef;
use fes_data::EraSpan;
use fes_sim::agents::eras::{EraCtx, Machines, MethodChange, MethodChanged, NoChange, Shut};
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_PLAYER};
use fes_sim::agents::investment::repurpose_cost;
use fes_sim::agents::production::lines::input_sources;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard};
use fes_sim::agents::{FacilityTable, InputStore, PlayerState};
use fes_sim::commands::method::ChangeMethod;
use fes_sim::commands::RejectCode;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::crops::{CropLine, StandingCrops};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::{views, Command, CommandResult, Simulation, SimulationBuilder};

/// Three years, in weeks.
const REST: i32 = 156;

/// Workshops of one place, every coin of their world on the books.
struct Place {
    sim: Simulation,
    rows: Vec<usize>,
}

impl Place {
    /// Still workshops of these kinds, beside empty shelves.
    fn new(kinds: &[&str]) -> Self {
        Self::in_eras(ERAS, kinds)
    }

    fn in_eras(span: (u8, u8), kinds: &[&str]) -> Self {
        let (mut sim, rows) = still_in(span, kinds);
        for (continent, gap) in coin_gap(&sim).into_iter().enumerate() {
            add_supply(&mut sim.context_mut().world, continent, gap);
        }
        Self { sim, rows }
    }

    fn table(&self) -> &FacilityTable {
        self.sim.world().get()
    }

    fn table_mut(&mut self) -> &mut FacilityTable {
        self.sim.context_mut().world.get_mut()
    }

    fn markets(&self) -> &MarketStore {
        self.sim.world().get()
    }

    fn set_turn(&mut self, turn: i32) {
        self.sim.context_mut().clock_mut().turn = turn;
    }

    fn method(&self, f: usize) -> (u8, i32) {
        (self.table().method[f], self.table().method_turn[f])
    }

    /// Where the place buys a good, nearest first: `(good, cell, haul)`.
    fn sources(&self, key: &str) -> Vec<(i32, usize, i32)> {
        let services = &self.sim.context().services;
        let (nodes, roads) = (services.get(), services.get::<RoadDistances>());
        let (node, good) = (self.table().node[self.rows[0]], mid(&self.sim, key));
        input_sources(nodes, self.markets(), roads, node, good)
    }

    /// Sets what a dealer offers of a good in mid grade at the nearest market; its cell.
    fn shelve(&mut self, key: &str, units: i32) -> usize {
        let good = mid(&self.sim, key).0;
        let sources = self.sources(key);
        let (_, cell, _) = *sources.iter().find(|s| s.0 == good).expect("a market");
        set_market_offer(&mut self.sim, cell, units);
        cell
    }

    /// Moves the first workshop to a village of its city. The village sells the lower grades; the
    /// others are a road away, in the city.
    fn move_to_village(&mut self) {
        let f = self.rows[0];
        let nodes = self.sim.context().services.get::<NodeTable>();
        let city = self.table().node[f];
        let village = nodes.parent.iter().position(|&parent| parent == city);
        self.table_mut().node[f] = village.expect("a village") as i32;
    }

    /// The cell of a good in low grade at the nearest market.
    fn coarse(&self, key: &str) -> usize {
        let low = GoodId::from(mid(&self.sim, key).base_index(), QualityGrade::Low).0;
        let sources = self.sources(key);
        let (_, cell, haul) = *sources.iter().find(|s| s.0 == low).expect("a market");
        assert_eq!(haul, 0, "the nearest market");
        cell
    }

    /// The cell of a good in mid grade a road away, and what the road takes a unit.
    fn further(&self, key: &str) -> (usize, i32) {
        let good = mid(&self.sim, key).0;
        let away = |s: &&(i32, usize, i32)| s.0 == good && s.2 > 0;
        let sources = self.sources(key);
        let (_, cell, haul) = *sources.iter().find(away).expect("a market further off");
        (cell, haul)
    }

    fn price(&self, cell: usize) -> i64 {
        i64::from(self.markets().price[cell])
    }

    fn quote(&self, f: usize, to: u8) -> Result<MethodChange, NoChange> {
        let ctx = self.sim.context();
        MethodChange::quote(&ctx.world, &ctx.services, f, to)
    }

    fn carry_out(&mut self, change: MethodChange, payer: Account) -> i64 {
        change.carry_out(&mut EraCtx::of(self.sim.context_mut()), payer)
    }

    /// Changes a workshop for coins its owner gets for it.
    fn change(&mut self, f: usize, to: u8) -> i64 {
        let change = self.quote(f, to).expect("a change");
        let owner = self.owner_with(f, change.total());
        self.carry_out(change, owner)
    }

    /// The owner of a workshop, given `coins`.
    fn owner_with(&mut self, f: usize, coins: i64) -> Account {
        let group = self.table().group[f];
        fund(
            &mut self.sim,
            usize::try_from(group).expect("a group"),
            coins,
        );
        Account::Group(group)
    }

    /// The households the place's builders belong to.
    fn builders(&self) -> Account {
        let here = Account::Households(self.table().node[self.rows[0]]);
        Account::Households(here.node(self.sim.world()))
    }

    /// Puts the player in charge of a workshop, there and with `coins`.
    fn hand_over(&mut self, f: usize, coins: i64) -> Account {
        self.table_mut().owner[f] = OWNER_PLAYER;
        let node = self.table().node[f];
        let nodes = self.sim.context().services.get::<NodeTable>();
        let continent = nodes.continent[node as usize] as usize;
        let world = &mut self.sim.context_mut().world;
        let player = world.get_mut::<PlayerState>();
        let had = std::mem::replace(&mut player.coins[continent], coins);
        player.node = node;
        add_supply(world, continent, coins - had);
        Account::Player(continent as i32)
    }

    fn view(&self, f: usize) -> Vec<views::MethodView> {
        views::method_view(self.sim.context(), f as i32)
    }

    fn works(&self, f: usize) -> i64 {
        let db = db(&self.sim);
        repurpose_cost(
            &db.facilities[self.table().def_index[f] as usize],
            &db.config,
        )
    }

    /// The recipe of a workshop's type in an era.
    fn recipe(&self, f: usize, era: u8) -> RecipeDef {
        let db = db(&self.sim);
        let method = db.facilities[self.table().def_index[f] as usize].method(era);
        db.recipes[method.recipe].clone()
    }

    fn crop(&self, f: usize) -> Vec<CropLine> {
        self.sim.world().get::<StandingCrops>().lines(f).to_vec()
    }

    /// A request of a workshop for `units`, its escrow out of its cash; its index.
    fn post(&mut self, f: usize, key: &str, units: i64) -> usize {
        let request = NewRequest {
            poster: Poster::Facility(f as i32),
            node: self.table().node[f],
            good: mid(&self.sim, key).0,
            min_grade: QualityGrade::Low,
            quantity: units,
            reward: 50,
            posted: 0,
            deadline: 8,
        };
        let paid = [(Account::Facility(f as i32), 50 * units)];
        let world = &mut self.sim.context_mut().world;
        fes_sim::agents::requests::least::open_entry(world, request, &paid).expect("a paid entry")
    }

    /// Whether the events of the week tell of this change.
    fn told_of(&mut self, f: usize, method: u8) -> bool {
        let ctx = self.sim.context_mut();
        ctx.dispatch_events().expect("events");
        let facility = f as i32;
        let changed = MethodChanged { facility, method };
        let mut log = ctx.events.turn_log().iter();
        log.any(|e| (**e).as_any().downcast_ref() == Some(&changed))
    }
}

#[test]
fn a_change_costs_half_a_building_a_level_and_its_machines() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.table_mut().level[f] = 2;
    let cell = place.shelve("mill_gear", 60);
    let (good, price) = (mid(&place.sim, "mill_gear"), place.price(cell));
    let change = place.quote(f, 2).expect("a change");
    assert_eq!(change.works, 2 * place.works(f));
    let machines = Machines { good, units: 52 };
    assert_eq!(change.machines, Some((machines, 52 * price)));
    assert_eq!(change.total(), change.works + 52 * price);

    let owner = place.owner_with(f, change.total());
    let dealer = place.markets().quote_owned(cell, Account::Genesis, 1)[0].owner;
    let accounts = [owner, place.builders(), dealer, Account::Facility(f as i32)];
    let before = accounts.map(|account| cash(&place.sim, account));
    assert_eq!(place.carry_out(change, owner), change.total());
    let mut moved = accounts.map(|account| cash(&place.sim, account));
    moved
        .iter_mut()
        .zip(before)
        .for_each(|(now, had)| *now -= had);
    assert_eq!(moved, [-change.total(), change.works, 52 * price, 0]);
    assert_eq!(place.markets().owned_units(cell), 8, "the rest stays");
    let turn = place.sim.turn();
    assert_eq!(place.method(f), (2, turn));
    assert_eq!(place.table().level[f], 2, "no level is lost");
    assert!(place.told_of(f, 2));
    assert_conserved(&place.sim, "after the change");
}

#[test]
fn machines_come_in_every_grade_from_every_market_in_reach() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.move_to_village();
    let good = mid(&place.sim, "mill_gear");
    let near = place.shelve("mill_gear", 10);
    let (coarse, (far, haul)) = (place.coarse("mill_gear"), place.further("mill_gear"));
    set_market_offer(&mut place.sim, coarse, 5);
    set_market_offer(&mut place.sim, far, 30);
    let from_far = 11 * (place.price(far) + i64::from(haul));
    let coins = 10 * place.price(near) + 5 * place.price(coarse) + from_far;
    let machines = Machines { good, units: 26 };
    let change = place.quote(f, 2).expect("a change");
    assert_eq!(change.machines, Some((machines, coins)));
    assert_eq!(place.change(f, 2), change.total());
    let left = [near, coarse, far].map(|cell| place.markets().owned_units(cell));
    assert_eq!(left, [0, 0, 19]);
    assert_conserved(&place.sim, "after the change");
}

/// Gears that lie on the shelf under the workshop's own title cost it nothing.
#[test]
fn its_own_gears_come_first() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    let cell = place.shelve("mill_gear", 20);
    let row = Account::Facility(f as i32);
    let markets = place.sim.context_mut().world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, row, 10));
    let coins = 16 * place.price(cell);
    let change = place.quote(f, 2).expect("a change");
    assert_eq!(change.machines.map(|(_, coins)| coins), Some(coins));
    assert_eq!(place.change(f, 2), change.total());
    let left = (
        place.markets().owned_by(cell, row),
        place.markets().owned_units(cell),
    );
    assert_eq!(left, (0, 4));
    assert_conserved(&place.sim, "after the change");
}

/// The coins for the machines are the payer's, whatever the workshop itself holds or owes.
#[test]
fn a_workshop_in_debt_gets_its_machines() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    let had = std::mem::replace(&mut place.table_mut().cash[f], -700);
    let node = place.table().node[f] as usize;
    let continent = place.sim.context().services.get::<NodeTable>().continent[node];
    add_supply(
        &mut place.sim.context_mut().world,
        continent as usize,
        -700 - had,
    );
    let cell = place.shelve("mill_gear", 26);
    let total = place.quote(f, 2).expect("a change").total();
    assert_eq!(place.change(f, 2), total);
    assert_eq!(place.markets().owned_units(cell), 0);
    assert_eq!(place.table().cash[f], -700);
    assert_conserved(&place.sim, "after the change");
}

/// Works and machines both come out of the one purse.
#[test]
fn a_workshop_can_pay_for_itself() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    let change = place.quote(f, 2).expect("a change");
    let owner = place.owner_with(f, change.total());
    let row = Account::Facility(f as i32);
    let world = &mut place.sim.context_mut().world;
    transfer(world, owner, row, change.total(), TransferKind::Seeding);
    let had = place.table().cash[f];
    assert_eq!(place.carry_out(change, row), change.total());
    assert_eq!(place.table().cash[f], had - change.total());
    assert_conserved(&place.sim, "after the change");
}

#[test]
fn the_toolsmith_needs_no_gears() {
    let mut place = Place::new(&["toolsmith"]);
    let f = place.rows[0];
    let change = place.quote(f, 2).expect("a change");
    assert_eq!((change.machines, change.total()), (None, place.works(f)));
    assert_eq!(place.change(f, 2), place.works(f));
    assert_eq!(place.method(f).0, 2);
    assert_conserved(&place.sim, "after the change");
}

#[test]
fn going_back_needs_no_gears() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.table_mut().set_method(f, 2, -1);
    let change = place.quote(f, 1).expect("a change");
    assert_eq!((change.machines, change.total()), (None, place.works(f)));
    assert_eq!(place.change(f, 1), place.works(f));
    assert_eq!(place.method(f).0, 1);
    assert_conserved(&place.sim, "after the change");
}

#[test]
fn without_gears_nothing_changes_and_nothing_is_paid() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 25);
    place.hand_over(f, 100_000_000);
    let good = mid(&place.sim, "mill_gear");
    let missing = NoChange::NoMachines {
        good,
        units: 26,
        missing: 1,
    };
    assert_eq!(place.quote(f, 2), Err(missing));
    let before = place.sim.save();
    let command = ChangeMethod {
        facility: f as i32,
        method: 2,
    };
    let CommandResult::Rejected(why) = command.validate(place.sim.context()) else {
        panic!("one gear is missing");
    };
    assert_eq!(why.code, RejectCode::NoStock);
    assert!(place.sim.preview_queued(&command).error.is_some());
    assert_eq!(place.sim.save(), before);
}

#[test]
fn what_is_shut_or_tied_up_does_not_change() {
    let mut place = Place::in_eras((1, 3), &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    assert_eq!(place.quote(f, 1), Err(NoChange::SameMethod));
    let shut = Err(NoChange::NotOpen(Shut::NotFinished));
    assert_eq!(place.quote(f, 3), shut);
    assert_eq!(place.quote(f, 4), shut, "an era the game does not hold");
    let owner = std::mem::replace(&mut place.table_mut().owner[f], OWNER_BANK);
    assert_eq!(place.quote(f, 2), Err(NoChange::Busy));
    place.table_mut().owner[f] = owner;
    assert!(place.quote(f, 2).is_ok());

    let request = place.post(f, "flour", 5);
    let board = place.sim.context_mut().world.get_mut::<RequestBoard>();
    board.send_flight(request, 5, 0, 9).expect("a flight");
    assert_eq!(place.quote(f, 2), Err(NoChange::Busy), "goods on the way");
    place.table_mut().level[f] = 0;
    assert_eq!(place.quote(f, 2), Err(NoChange::Closed));
}

#[test]
fn two_at_a_place_and_no_third() {
    let mut place = Place::new(&["bakery"; 3]);
    let [a, b, c] = place.rows[..] else {
        panic!("three bakeries");
    };
    place.shelve("mill_gear", 100);
    let turn = place.sim.turn();
    place.change(a, 2);
    place.change(b, 2);
    assert_eq!(place.quote(c, 2), Err(NoChange::PlaceFull));
    place.set_turn(turn + 51);
    assert_eq!(place.quote(c, 2), Err(NoChange::PlaceFull));
    place.set_turn(turn + 52);
    place.change(c, 2);
    assert_eq!(place.method(c), (2, turn + 52));
    assert_conserved(&place.sim, "after three changes");
}

#[test]
fn three_years_of_rest_unless_an_input_failed() {
    let mut place = Place::new(&["toolsmith", "bakery", "bakery", "bakery"]);
    let [smith, a, b, c] = place.rows[..] else {
        panic!("four workshops");
    };
    for key in ["iron", "lumber", "charcoal", "mill_gear"] {
        place.shelve(key, 200);
    }
    let turn = place.sim.turn();
    place.change(smith, 2);
    let rest = |until| Err(NoChange::Resting { until });
    place.set_turn(turn + REST - 1);
    assert_eq!(place.quote(smith, 1), rest(turn + REST));
    place.set_turn(turn + REST);
    assert!(place.quote(smith, 1).is_ok());

    // The place is full and the smith rests, but there is no fuel.
    place.set_turn(turn + 10);
    place.change(a, 2);
    assert_eq!(place.quote(b, 2), Err(NoChange::PlaceFull));
    assert_eq!(place.quote(smith, 1), rest(turn + REST));
    place.shelve("charcoal", 0);
    place.change(smith, 1);
    assert_eq!(place.method(smith), (1, turn + 10));
    // It is counted: the smith and `a` still fill the place in the last week of the year.
    place.set_turn(turn + 61);
    assert_eq!(place.quote(b, 2), Err(NoChange::PlaceFull));
    place.set_turn(turn + 62);
    place.change(b, 2);
    place.change(c, 2);
    // No failed input opens the way forward.
    place.shelve("iron", 0);
    assert_eq!(place.quote(smith, 2), rest(turn + 10 + REST));
    assert_conserved(&place.sim, "after five changes");
}

/// A workshop of a village that took up its second method ten weeks ago.
fn changed_of_late(kind: &str) -> (Place, usize) {
    let mut place = Place::new(&[kind]);
    place.move_to_village();
    let (f, turn) = (place.rows[0], place.sim.turn());
    place.table_mut().set_method(f, 2, turn);
    place.set_turn(turn + 10);
    (place, f)
}

/// A toolsmith that has all it needs but charcoal, of which it burns 4 a week.
fn smith_without_fuel() -> (Place, usize) {
    let (mut place, f) = changed_of_late("toolsmith");
    for key in ["iron", "lumber"] {
        place.shelve(key, 200);
    }
    (place, f)
}

impl Place {
    /// Whether the way back has to wait; it is open otherwise.
    fn rests(&self, f: usize) -> bool {
        match self.quote(f, 1) {
            Ok(_) => false,
            Err(NoChange::Resting { .. }) => true,
            Err(other) => panic!("{other:?}"),
        }
    }
}

#[test]
fn an_input_of_another_grade_has_not_failed() {
    let (mut place, f) = smith_without_fuel();
    assert!(!place.rests(f), "no fuel at all");
    let coarse = place.coarse("charcoal");
    set_market_offer(&mut place.sim, coarse, 15);
    assert!(!place.rests(f), "a unit short of four weeks");
    set_market_offer(&mut place.sim, coarse, 16);
    assert!(place.rests(f));
}

#[test]
fn an_input_further_in_reach_has_not_failed() {
    let (mut place, f) = smith_without_fuel();
    let (far, _) = place.further("charcoal");
    set_market_offer(&mut place.sim, far, 15);
    assert!(!place.rests(f), "a unit short of four weeks");
    set_market_offer(&mut place.sim, far, 16);
    assert!(place.rests(f));
    set_market_offer(&mut place.sim, far, 6);
    place.shelve("charcoal", 10);
    assert!(place.rests(f), "both markets together");
}

#[test]
fn the_own_store_counts_as_in_reach() {
    let (mut place, f) = smith_without_fuel();
    let coal = mid(&place.sim, "charcoal").0;
    place.shelve("charcoal", 8);
    let store_8 = |place: &mut Place, f: usize| {
        let store = place.sim.context_mut().world.get_mut::<InputStore>();
        store.set_cap(f, coal, 30);
        assert_eq!(store.add(f, coal, 8), 0);
    };
    store_8(&mut place, f + 1);
    assert!(!place.rests(f), "the store of another");
    store_8(&mut place, f);
    assert!(place.rests(f));
    place.shelve("charcoal", 7);
    assert!(!place.rests(f), "a unit short of four weeks");
}

/// The harvest feeds a farm after its first week.
#[test]
fn a_farm_asks_for_seed_of_one_week() {
    let (mut place, f) = changed_of_late("grain_farm");
    let [seed] = &place.recipe(f, 2).inputs[..] else {
        panic!("seed only");
    };
    place.shelve("grain", seed.quantity - 1);
    assert!(!place.rests(f));
    place.shelve("grain", seed.quantity);
    assert!(place.rests(f));
}

#[test]
fn what_the_new_way_does_not_use_goes_on_sale() {
    let mut place = Place::new(&["toolsmith"]);
    let f = place.rows[0];
    place.table_mut().set_method(f, 2, -1);
    let [iron, coal] = ["iron", "charcoal"].map(|key| mid(&place.sim, key).0);
    let store = place.sim.context_mut().world.get_mut::<InputStore>();
    for good in [iron, coal] {
        store.set_cap(f, good, 30);
        assert_eq!(store.add(f, good, 30), 0);
    }
    let held = place.table().cash[f];
    place.post(f, "charcoal", 10);
    assert_eq!(place.table().cash[f], held - 500);
    let cell = place.shelve("charcoal", 0);
    place.change(f, 1);
    let store = place.sim.world().get::<InputStore>();
    assert_eq!([iron, coal].map(|good| store.held(f, good)), [30, 0]);
    let own = Account::Facility(f as i32);
    assert_eq!(place.markets().owned_by(cell, own), 30);
    let board = place.sim.world().get::<RequestBoard>();
    assert_eq!(board.escrow_of(f as i32), 0);
    assert_eq!(place.table().cash[f], held, "the escrow is back");
    assert_conserved(&place.sim, "after the change");
}

#[test]
fn a_farm_saved_in_the_week_of_its_change_goes_on_the_same() {
    let source = free_config(&["world.prehistory_weeks,0"]);
    let span = EraSpan { start: 1, last: 2 };
    let builder = SimulationBuilder::from_data_in(&source, span, 42).expect("builder");
    let mut sim = builder.build().expect("build");
    know_all(&mut sim, 2);
    let mut land = Farmland::of(sim, "grain_farm");
    land.step(20);
    let in_field = |&f: &usize| land.growing(f) > 0 && land.left(f) == 0;
    let mut place = Place {
        rows: land.farms.iter().copied().filter(in_field).collect(),
        sim: land.sim,
    };
    let free = |&f: &usize| matches!(place.quote(f, 2), Err(NoChange::NoMachines { .. }));
    let f = place.rows.iter().copied().find(free);
    let f = f.expect("a farm with a crop in the field that waits for gears");
    place.rows = vec![f];
    place.shelve("mill_gear", 40);
    let standing = place.crop(f);
    let turn = place.sim.turn();
    place.change(f, 2);
    assert_eq!(place.method(f), (2, turn));
    assert_eq!(place.crop(f), standing);
    assert_conserved(&place.sim, "after the change");

    assert_saved_and_loaded(&place.sim);
    let services = &place.sim.context().services;
    let held = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Simulation::load(held.0, held.1, &place.sim.save()).expect("load");
    for week in 1..=8 {
        place.sim.step().expect("step");
        loaded.step().expect("step");
        assert_eq!(loaded.world_hash(), place.sim.world_hash(), "week {week}");
    }
    assert_eq!(place.method(f), (2, turn));
}

#[test]
fn the_player_pays_what_the_preview_said() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    let cell = place.shelve("mill_gear", 30);
    let player = place.hand_over(f, 100_000_000);
    let cost = place.view(f)[1].cost.expect("nothing is missing");
    let command = ChangeMethod {
        facility: f as i32,
        method: 2,
    };
    let (before, shelves) = (place.sim.save(), place.markets().clone());
    let preview = place.sim.preview_queued(&command);
    assert_eq!(preview.error, None);
    let Account::Player(continent) = player else {
        unreachable!("the player's purse");
    };
    let said = preview.purse.coins[continent as usize];
    assert_eq!(said, 100_000_000 - cost);
    assert_eq!(place.sim.save(), before, "a preview leaves nothing behind");
    assert!(*place.markets() == shelves, "nor on the shelves");
    assert_eq!(place.method(f), (1, -1));

    let dealer = place.markets().quote_owned(cell, Account::Genesis, 1)[0].owner;
    let paid = [place.builders(), dealer];
    let had = paid.map(|account| cash(&place.sim, account));
    assert_eq!(command.validate(place.sim.context()), CommandResult::Ok);
    command.apply(place.sim.context_mut());
    assert_eq!(cash(&place.sim, player), said);
    let have = paid.map(|account| cash(&place.sim, account));
    let machines = 26 * place.price(cell);
    assert_eq!(have, [had[0] + cost - machines, had[1] + machines]);
    assert_eq!(place.method(f).0, 2);
    assert!(place.told_of(f, 2));
    assert_conserved(&place.sim, "after the command");
}

#[test]
fn the_player_needs_the_coins_for_works_and_machines() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 26);
    let total = place.quote(f, 2).expect("a change").total();
    let command = ChangeMethod {
        facility: f as i32,
        method: 2,
    };
    let refused = command.validate(place.sim.context());
    assert_ne!(refused, CommandResult::Ok, "another's workshop");
    place.hand_over(f, total - 1);
    let CommandResult::Rejected(why) = command.validate(place.sim.context()) else {
        panic!("a coin is missing");
    };
    assert_eq!(why.code, RejectCode::NoFunds);
    place.hand_over(f, total);
    assert_eq!(command.validate(place.sim.context()), CommandResult::Ok);
}

#[test]
fn the_player_is_told_what_is_missing() {
    let mut place = Place::in_eras((1, 3), &["bakery"]);
    let f = place.rows[0];
    place.shelve("mill_gear", 20);
    assert!(place.view(f).is_empty(), "another's workshop");
    place.hand_over(f, 0);
    let told = |place: &Place| {
        let row = |m: &views::MethodView| (m.era, m.running, m.cost, m.blocked);
        place.view(f).iter().map(row).collect::<Vec<_>>()
    };
    let missing = NoChange::NoMachines {
        good: mid(&place.sim, "mill_gear"),
        units: 26,
        missing: 6,
    };
    let running = (1, true, None, None);
    let unknown = NoChange::NotOpen(Shut::NotFinished);
    let shut = (3, false, None, Some(unknown));
    assert_eq!(
        told(&place),
        [running, (2, false, None, Some(missing)), shut]
    );
    place.shelve("mill_gear", 26);
    let total = place.quote(f, 2).expect("a change").total();
    assert_eq!(told(&place), [running, (2, false, Some(total), None), shut]);
}

#[test]
fn the_player_sees_what_a_method_earns_a_year() {
    let mut place = Place::new(&["bakery"]);
    let f = place.rows[0];
    price_by_grade(&mut place.sim);
    place.hand_over(f, 0);
    let [old, new] = &place.view(f)[..] else {
        panic!("two methods");
    };
    let earned = |era| {
        let recipe = place.recipe(f, era);
        worth(&recipe.outputs) - worth(&recipe.inputs) - worth(&recipe.aids)
    };
    // The gears lift a part of the lowest grade by one, which brings 100 a unit more.
    let part = db(&place.sim).config.facility_aided_grade_up;
    let outputs = place.recipe(f, 2).outputs;
    let low = outputs
        .iter()
        .filter(|l| l.good.grade() == QualityGrade::Low);
    let lifted: i64 = low.map(|l| part.mul_int(i64::from(l.quantity))).sum();
    assert!(lifted > 0);
    let more = earned(2) + 100 * lifted - earned(1);
    assert_eq!(new.gain - old.gain, 52 * more);
    assert_eq!((old.royalty_permille, new.royalty_permille), (0, 0));
}
