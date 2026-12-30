//! An owner in a nation without a node buys its use from a holder abroad (era change R14).
use crate::common;

use common::credibility::TwoNations;
use common::eras::{build_in, db, know_one, made, mid, price_by_grade, still, STILL};
use common::place::Place;
use common::research::{grant, owners, research_week, tech, Lab};
use common::{assert_conserved, assert_saved_and_loaded, coin_gap, written_roads_config};
use fes_core::{Fx, GoodId, WorldLevel};
use fes_data::{DataError, DataSource, EraSpan};
use fes_sim::agents::groups::{HABIT_CALCULATING, HABIT_CUSTOMARY};
use fes_sim::agents::research::{group_ended, may_use, Giver, Purse, Research, RoyaltyYear, Use};
use fes_sim::agents::{BankState, ProductionSystem};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::eras::{finish, set_base_price};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{PlayerCommand, Simulation, SimulationBuilder};

/// More than anything here costs.
const PLENTY: i64 = 100_000_000;
/// A tenth of the 5,000,000 coins that the 25,000 points of food take.
const FEE: i64 = 500_000;
/// What a unit of anything a bakery makes usually costs.
const PRICE: i32 = 40;

/// The nations by number: `HOME` and `NEAR` share a coin.
const ISLE: i32 = 0;
const HOME: i32 = 1;
const NEAR: i32 = 2;
/// The exchange's coins of the isle and of the two others.
const THEIRS: Account = Account::InternationalReserve(0);
const OURS: Account = Account::InternationalReserve(1);

/// The map of `TwoNations` with the second continent first: the keys settle the order.
struct IsleFirst(TwoNations);

impl DataSource for IsleFirst {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        Ok(match name.starts_with("map_") {
            true => text.replace("bor", "abo"),
            false => text,
        })
    }
}

/// Bakeries of one owner in a world of three nations of which none knows the way of era 2. Bread is
/// so dear that this way repays the fee and all else within a year.
struct Abroad {
    place: Place,
    food: u8,
    buyer: i32,
}

impl Abroad {
    /// A bakery in each of these nations; its owner lives in the first.
    fn new(nations: &[i32]) -> Self {
        Self::with(nations, &[])
    }

    fn with(nations: &[i32], lines: &[&str]) -> Self {
        let lines: Vec<&str> = STILL.iter().chain(lines).copied().collect();
        let source = IsleFirst(TwoNations(written_roads_config(&lines)));
        let sim = SimulationBuilder::from_data_in(&source, EraSpan { start: 1, last: 2 }, 42);
        let sim = sim.expect("builder").build().expect("build");
        let (sim, rows) = still(sim, &vec!["bakery"; nations.len()]);
        let (food, buyer) = (tech(&sim, "food", 2), owners(&sim, nations[0])[0]);
        let mut abroad = Self {
            place: Place { sim, rows },
            food,
            buyer,
        };
        for (i, &nation) in nations.iter().enumerate() {
            abroad.move_to(i, nation);
        }
        abroad.set_prices();
        abroad.set_exchange(PLENTY);
        abroad
            .place
            .set_owner(abroad.place.rows[0], HABIT_CALCULATING, PLENTY);
        abroad
    }

    /// Puts bakery `i` into a city of `nation`, beside all it eats and gears for one change.
    fn move_to(&mut self, i: usize, nation: i32) {
        let f = self.place.rows[i];
        let services = &self.place.sim.context().services;
        let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
        let gears = mid(&self.place.sim, "mill_gear").0;
        let first = nodes.level_start(WorldLevel::City);
        let cities = first..first + nodes.level_count(WorldLevel::City);
        let mut cities = cities.filter(|&city| {
            let market = self.place.markets().try_find_cell(city as usize, gears);
            banks.nation_of(nodes, city) == nation && market.is_some()
        });
        let city = cities.next().expect("a city that sells gears");
        let buyer = self.buyer;
        let table = self.place.table_mut();
        (table.node[f], table.group[f]) = (city, buyer);
        for (key, units) in [("flour", 10_000), ("produce", 10_000), ("mill_gear", 26)] {
            self.place.shelve_for(f, key, units);
        }
    }

    fn set_prices(&mut self) {
        price_by_grade(&mut self.place.sim);
        self.place.ask("bread", 1_000);
        self.set_base_prices();
    }

    fn set_base_prices(&mut self) {
        let bakes = ["bread", "pastries"].map(|key| mid(&self.place.sim, key).base_index());
        let world = &mut self.place.sim.context_mut().world;
        let markets = world.get_mut::<MarketStore>();
        let goods = 0..markets.good_usual_price.len() as i32;
        let baked = goods.filter(|&good| bakes.contains(&GoodId(good).base_index()));
        baked.for_each(|good| set_base_price(markets, good, PRICE));
    }

    /// The exchange can give out so many coins of either kind.
    fn set_exchange(&mut self, coins: i64) {
        let world = &mut self.place.sim.context_mut().world;
        world
            .get_mut::<BankState>()
            .international_reserve
            .fill(coins);
        self.place.settle();
    }

    /// So many coins of the isle for one of the others.
    fn set_rate(&mut self, coins: i64) {
        let world = &mut self.place.sim.context_mut().world;
        let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
        rates[1] = rates[0] * Fx::from_int(coins);
    }

    /// An owner in `nation` other than the buyer.
    fn stranger(&self, nation: i32) -> i32 {
        let mut others = owners(&self.place.sim, nation).into_iter();
        let stranger = others.find(|&group| group != self.buyer);
        stranger.expect("another owner")
    }

    /// `nation` finishes the node; its right is one of an owner there and for sale.
    fn sells(&mut self, nation: i32) -> i32 {
        let holder = self.stranger(nation);
        self.grant(nation, Giver::Group(holder), false);
        holder
    }

    fn grant(&mut self, nation: i32, holder: Giver, kept: bool) {
        let node = (nation, self.food);
        grant(&mut self.place.sim, node, (holder, kept), &[]);
    }

    fn research(&mut self) -> &mut Research {
        self.place.sim.context_mut().world.get_mut()
    }

    /// The right of `nation` ends in so many weeks.
    fn ends_in(&mut self, nation: i32, weeks: i32) {
        let (key, until) = ((nation, self.food), self.place.sim.turn() + weeks);
        let right = self.research().rights.rows.get_mut(&key);
        right.expect("a right").until = until;
    }

    /// The owner of bakery `i` looks at it, in its week; what moved, and what it then runs.
    fn look(&mut self, i: usize) -> (Vec<Record>, u8) {
        let f = self.place.rows[i];
        self.place.wait_for(f);
        self.look_now(i)
    }

    fn look_now(&mut self, i: usize) -> (Vec<Record>, u8) {
        let first = self.place.sim.world().journal.records().len();
        self.place.look();
        assert_conserved(&self.place.sim, "after the look");
        let records = self.place.sim.world().journal.records()[first..].to_vec();
        (records, self.place.method(self.place.rows[i]).0)
    }

    fn nothing_moves(&mut self, why: &str) {
        let f = self.place.rows[0];
        self.place.look_changes_nothing(f, why);
    }

    /// The nation whose right the owner bought.
    fn bought(&self) -> Option<i32> {
        let rights = &self.place.sim.world().get::<Research>().rights;
        rights.abroad.get(&(self.buyer, self.food)).copied()
    }

    /// On what terms the owner may use the node in `nation`.
    fn terms(&self, nation: i32) -> Option<Use> {
        let db = db(&self.place.sim);
        let bakery = db.facilities.iter().find(|def| def.key == "bakery");
        let world = self.place.sim.world();
        may_use(
            world,
            self.buyer,
            nation,
            bakery.expect("a type"),
            self.food,
        )
    }

    /// The bakeries run the way of era 2 on a use bought in `nation`.
    fn works_by(&mut self, nation: i32) {
        let key = (self.buyer, self.food);
        self.research().rights.abroad.insert(key, nation);
        for f in self.place.rows.clone() {
            self.place.table_mut().set_method(f, 2, -1);
        }
    }

    /// The production of a week: the royalties that left each bakery, and those that came to
    /// anybody.
    fn work(&mut self) -> Vec<Record> {
        let sim = &mut self.place.sim;
        let first = sim.world().journal.records().len();
        run_alone(&mut ProductionSystem, sim.context_mut()).expect("production");
        assert_conserved(sim, "after the production");
        royalties(&sim.world().journal.records()[first..])
    }

    /// What one bakery owes for a week of work, of so many alike.
    fn due(&self, bakeries: i64) -> i64 {
        let units: i64 = made(&self.place.sim, ["bread", "pastries"]).iter().sum();
        assert!(units > 0 && units % bakeries == 0);
        units / bakeries * i64::from(PRICE) * 50 / 1000
    }

    fn books(&self, purse: Purse) -> RoyaltyYear {
        let sim = &self.place.sim;
        let year = sim.context().clock().year();
        sim.world().get::<Research>().rights.books.of(year, purse)
    }

    /// The same world once more, through a save. That holds no base price: these come from the data.
    fn copy(&self) -> Self {
        let services = &self.place.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let sim = Simulation::load(db, map, &self.place.sim.save()).expect("load");
        let rows = self.place.rows.clone();
        let mut copy = Self {
            place: Place { sim, rows },
            ..*self
        };
        copy.set_base_prices();
        copy
    }

    fn cash(&self, account: Account) -> i64 {
        account.spendable(self.place.sim.world()).expect("coins")
    }
}

fn royalties(records: &[Record]) -> Vec<Record> {
    let of_kind = records.iter().filter(|r| r.kind == TransferKind::Royalty);
    of_kind.copied().collect()
}

/// Who paid whom, and what.
fn paid(records: &[Record]) -> Vec<(Account, Account, i64)> {
    let row = |r: &Record| (r.payer, r.payee, r.amount);
    records.iter().map(row).collect()
}

fn bakery(f: usize) -> Account {
    Account::Facility(f as i32)
}

#[test]
fn an_owner_buys_the_use_from_abroad() {
    let mut abroad = Abroad::new(&[HOME, HOME]);
    abroad.nothing_moves("nobody has the node");
    assert_eq!(abroad.terms(HOME), None);
    let holder = Account::Group(abroad.sells(NEAR));
    let (buyer, f) = (Account::Group(abroad.buyer), abroad.place.rows[0]);
    let before = abroad.place.purse(f);
    let (moved, method) = abroad.look(0);
    assert_eq!(method, 2);
    assert_eq!(paid(&royalties(&moved)), [(buyer, holder, FEE)]);
    let spent: i64 = moved
        .iter()
        .filter(|r| r.payer == buyer)
        .map(|r| r.amount)
        .sum();
    assert_eq!(before - abroad.place.purse(f), spent);
    assert!(spent > FEE, "the works and the machines too");
    assert_eq!(abroad.bought(), Some(NEAR));
    assert_eq!(abroad.terms(HOME), Some(Use::Royalty { nation: NEAR }));

    // The use is the owner's: its next bakery pays no entry.
    let second = abroad.place.rows[1];
    abroad.place.shelve_for(second, "mill_gear", 26);
    let (moved, method) = abroad.look(1);
    assert_eq!((method, royalties(&moved).len()), (2, 0));
}

#[test]
fn then_it_owes_the_royalty_abroad() {
    let mut abroad = Abroad::new(&[HOME]);
    let holder = abroad.sells(NEAR);
    abroad.look(0);
    let purses = [abroad.buyer, holder].map(Purse::Group);
    let books = purses.map(|purse| abroad.books(purse));
    assert_eq!(books, [RoyaltyYear::paid(FEE), RoyaltyYear::got(FEE)]);

    let (weekly, f) = (abroad.work(), bakery(abroad.place.rows[0]));
    let due = abroad.due(1);
    assert_eq!(paid(&weekly), [(f, Account::Group(holder), due)]);
    assert_eq!(abroad.books(purses[1]), RoyaltyYear::got(FEE + due));
    let books = [NEAR, HOME].map(|nation| abroad.books(Purse::Nation(nation)));
    assert_eq!(books, [RoyaltyYear::got(due), RoyaltyYear::paid(due)]);
    let year = crate::era_statistics::next_year(&mut abroad.place.sim);
    let entries = &year.royalties;
    let got: i64 = entries.iter().map(|r| r.royalties_got).sum();
    let paid: i64 = entries.iter().map(|r| r.royalties_paid).sum();
    assert_eq!((got, paid), (due, due));
}

/// The highest price of a gear at which the owner still changes; 26 go into a bakery.
fn dearest_gear(abroad: &Abroad) -> i32 {
    let changes = |price: i32| {
        let mut copy = abroad.copy();
        copy.place.ask("mill_gear", price);
        copy.look(0).1 == 2
    };
    let (mut low, mut high) = (1, 1_000_000);
    assert!(changes(low) && !changes(high));
    while high - low > 1 {
        let middle = (low + high) / 2;
        if changes(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

#[test]
fn the_fee_counts_in_the_payback() {
    let mut bought = Abroad::new(&[HOME]);
    bought.sells(NEAR);
    // The same royalty is owed at home, where no entry is paid.
    let mut open = Abroad::new(&[HOME]);
    open.sells(HOME);
    let [with_fee, without] = [&bought, &open].map(dearest_gear);
    let less = i64::from(without - with_fee) * 26;
    assert!((FEE - 26..=FEE + 26).contains(&less), "{less}");
    bought.place.ask("mill_gear", with_fee + 1);
    bought.nothing_moves("a coin a gear too much");
}

/// The fee is not paid before the gears are there, but it counts whether they are worth waiting for.
#[test]
fn a_wish_for_gears_counts_the_fee() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(NEAR);
    let dearest = dearest_gear(&abroad);
    for (price, asks) in [(dearest, 26), (dearest + 1, 0)] {
        let mut copy = abroad.copy();
        copy.place.ask("mill_gear", price);
        let cell = copy.place.shelve_for(copy.place.rows[0], "mill_gear", 0);
        assert_eq!(copy.look(0), (vec![], 1));
        assert_eq!(copy.place.markets().input_bid[cell], asks, "{price}");
        assert_eq!(copy.bought(), None);
    }
}

/// The nation a bakery in `at` buys from: both others sell, for so many weeks more.
fn seller(at: i32, weeks: [(i32, i32); 2], lines: &[&str]) -> Option<i32> {
    let mut abroad = Abroad::with(&[at], lines);
    let f = abroad.place.rows[0];
    abroad.place.wait_for(f);
    for (nation, weeks) in weeks {
        abroad.sells(nation);
        abroad.ends_in(nation, weeks);
    }
    abroad.look_now(0);
    abroad.bought()
}

#[test]
fn the_cheapest_seller_wins() {
    let of = |at, weeks| seller(at, weeks, &[]);
    assert_eq!(of(ISLE, [(HOME, 208), (NEAR, 52)]), Some(NEAR));
    assert_eq!(of(ISLE, [(HOME, 52), (NEAR, 208)]), Some(HOME));
    assert_eq!(of(ISLE, [(HOME, 104), (NEAR, 104)]), Some(HOME));
    // Without the exchange's fee both cost the same.
    let free = ["bank.exchange_fee_permille,0"];
    let near = seller(HOME, [(ISLE, 104), (NEAR, 104)], &free);
    assert_eq!(near, Some(NEAR), "the same coin before the lower number");
    let isle = seller(HOME, [(ISLE, 52), (NEAR, 208)], &free);
    assert_eq!(isle, Some(ISLE), "what costs less comes first");
}

/// The buyer pays the exchange's fee on the royalties too, 30 permille: a right that runs a little
/// longer under its own coin costs less.
#[test]
fn the_exchanges_fee_counts_for_every_week_of_the_right() {
    let mut works = Abroad::new(&[HOME]);
    works.sells(NEAR);
    works.works_by(NEAR);
    works.work();
    let (fee, free) = (
        "bank.exchange_fee_permille,30",
        "bank.exchange_fee_permille,0",
    );
    // The isle's entry fee costs as much more as so many weeks.
    let weeks = (FEE * 30 / 1000 / works.due(1)) as i32;
    let sellers = [(ISLE, 200), (NEAR, 200 + weeks + 3)];
    assert_eq!(seller(HOME, sellers, &[fee]), Some(NEAR));
    assert_eq!(seller(HOME, sellers, &[free]), Some(ISLE));
    let sellers = [(ISLE, 200), (NEAR, 200 + weeks + 9)];
    assert_eq!(seller(HOME, sellers, &[fee]), Some(ISLE));
}

#[test]
fn a_kept_right_is_not_for_sale_abroad() {
    let mut abroad = Abroad::new(&[HOME]);
    let holder = abroad.stranger(NEAR);
    abroad.grant(NEAR, Giver::Group(holder), true);
    abroad.nothing_moves("it is kept");
    abroad.grant(NEAR, Giver::Group(holder), false);
    assert_eq!(abroad.look(0).1, 2);
}

/// Its own right costs an owner nothing abroad either, kept or not.
#[test]
fn a_holder_uses_its_right_abroad() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(ISLE);
    abroad.grant(NEAR, Giver::Group(abroad.buyer), true);
    let (moved, method) = abroad.look(0);
    assert_eq!((method, royalties(&moved).len()), (2, 0));
    assert_eq!(abroad.bought(), Some(NEAR));
    assert_eq!(abroad.terms(HOME), Some(Use::Free));
    assert_eq!(abroad.work(), []);
}

#[test]
fn a_customary_owner_waits_for_its_trade() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(NEAR);
    let f = abroad.place.rows[0];
    abroad.place.set_owner(f, HABIT_CUSTOMARY, PLENTY);
    abroad.nothing_moves("nobody at home works by it");
}

#[test]
fn between_two_coins_the_exchange_pays() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.set_rate(2);
    let holder = abroad.sells(ISLE);
    let (moved, method) = abroad.look(0);
    assert_eq!(method, 2);
    let (buyer, seller) = (Account::Group(abroad.buyer), Account::Group(holder));
    // Half the fee in its own coin, and 30 permille of that to the exchange.
    let expected = [(buyer, OURS, FEE / 2), (THEIRS, seller, FEE)];
    assert_eq!(paid(&royalties(&moved)), expected);
    let to_exchange = moved.iter().filter(|r| r.kind == TransferKind::FxFee);
    let to_exchange: Vec<Record> = to_exchange.copied().collect();
    assert_eq!(paid(&to_exchange), [(buyer, OURS, 7_500)]);
    let books = [abroad.buyer, holder].map(|group| abroad.books(Purse::Group(group)));
    assert_eq!(books, [RoyaltyYear::paid(257_500), RoyaltyYear::got(FEE)]);
}

#[test]
fn no_exchange_no_use() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(ISLE);
    abroad.set_exchange(FEE - 1);
    abroad.nothing_moves("a coin of the fee cannot be changed");
    abroad.set_exchange(FEE);
    let (_, method) = abroad.look(0);
    assert_eq!((method, abroad.bought()), (2, Some(ISLE)));
    assert_eq!(abroad.cash(THEIRS), 0);
}

#[test]
fn a_seller_the_exchange_cannot_reach_is_passed_over() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(ISLE);
    abroad.sells(NEAR);
    let f = abroad.place.rows[0];
    abroad.place.wait_for(f);
    abroad.ends_in(ISLE, 1);
    // Four coins of the isle for one: its fee is by far the lower one.
    abroad.set_rate(4);
    let seller = |coins: i64| {
        let mut copy = abroad.copy();
        copy.set_exchange(coins);
        copy.look_now(0);
        copy.bought()
    };
    assert_eq!([FEE - 1, FEE].map(seller), [Some(NEAR), Some(ISLE)]);
}

#[test]
fn no_bond_is_raised_for_a_use_that_cannot_be_paid() {
    let mut abroad = Abroad::new(&[HOME]);
    let f = abroad.place.rows[0];
    abroad.sells(ISLE);
    abroad.place.add_saver(f);
    let total = {
        let mut copy = abroad.copy();
        let before = copy.place.purse(f);
        assert_eq!(copy.look(0).1, 2);
        before - copy.place.purse(f)
    };
    abroad
        .place
        .set_owner(f, HABIT_CALCULATING, total - 100_000);
    abroad.set_exchange(FEE - 1);
    abroad.nothing_moves("no bond for what cannot be paid");
    assert_eq!(abroad.place.debt(f), 0);
    abroad.set_exchange(FEE);
    assert_eq!(abroad.look(0).1, 2);
    let (left, debt) = (abroad.place.purse(f), abroad.place.debt(f));
    assert!(debt >= 100_000);
    assert_eq!(left, debt - 100_000, "all the bonds brought");
}

#[test]
fn the_treasury_of_the_seller_gets_the_royalty() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.grant(ISLE, Giver::State, false);
    let [home, isle] = [HOME, ISLE].map(Account::BankReserve);
    let to = |records: &[Record], payee: Account| {
        let mut paid = royalties(records);
        paid.retain(|r| r.payee == payee);
        paid.iter().map(|r| (r.payer, r.amount)).collect::<Vec<_>>()
    };
    let (moved, _) = abroad.look(0);
    assert_eq!(to(&moved, isle), [(THEIRS, FEE)]);
    assert_eq!(to(&moved, home), []);
    let weekly = abroad.work();
    assert_eq!(to(&weekly, isle), [(THEIRS, abroad.due(1))]);
    assert_eq!(to(&weekly, home), []);
    let books = [ISLE, HOME].map(|nation| abroad.books(Purse::Nation(nation)));
    let due = abroad.due(1);
    assert_eq!(books, [RoyaltyYear::got(due), RoyaltyYear::paid(due)]);
}

#[test]
fn a_royalty_the_exchange_cannot_carry_is_not_owed() {
    let mut abroad = Abroad::new(&[HOME]);
    let holder = Account::Group(abroad.sells(ISLE));
    abroad.works_by(ISLE);
    let whole = abroad.work();
    let due = abroad.due(1);
    let f = bakery(abroad.place.rows[0]);
    let pays = |coins: i64| [(f, OURS, coins), (THEIRS, holder, coins)];
    assert_eq!(paid(&whole), pays(due));

    let next = |abroad: &mut Abroad| {
        let turn = abroad.place.sim.turn();
        abroad.place.set_turn(turn + 1);
    };
    next(&mut abroad);
    let changed = due * 6 / 10;
    abroad.set_exchange(changed);
    assert_eq!(paid(&abroad.work()), pays(changed));
    next(&mut abroad);
    abroad.set_exchange(PLENTY);
    assert_eq!(paid(&abroad.work()), pays(due), "the rest is not made up");
}

#[test]
fn the_use_outlives_the_right() {
    let mut abroad = Abroad::new(&[HOME, HOME]);
    abroad.sells(NEAR);
    assert_eq!(abroad.look(0).1, 2);
    abroad.ends_in(NEAR, 1);
    assert_eq!(abroad.work().len(), 1);
    research_week(&mut abroad.place.sim);
    assert_eq!(abroad.terms(HOME), Some(Use::Free));
    assert_eq!(abroad.work(), []);
    let second = abroad.place.rows[1];
    abroad.place.shelve_for(second, "mill_gear", 26);
    let (moved, method) = abroad.look(1);
    assert_eq!((method, royalties(&moved).len()), (2, 0));
}

/// A right that ended is no longer for sale: the gifts come instead (R13).
#[test]
fn what_is_free_abroad_is_not_for_sale() {
    let mut abroad = Abroad::new(&[HOME]);
    finish(&mut abroad.place.sim.context_mut().world, NEAR, abroad.food);
    abroad.nothing_moves("nobody holds it");
}

#[test]
fn at_home_the_right_of_the_place_counts() {
    let mut abroad = Abroad::new(&[HOME, NEAR]);
    let seller = Account::Group(abroad.sells(ISLE));
    abroad.works_by(ISLE);
    let [at_home, near] = [0, 1].map(|i| bakery(abroad.place.rows[i]));
    let abroad_from = |f, due: i64| [(f, OURS, due), (THEIRS, seller, due)];
    let week = abroad.work();
    let due = abroad.due(2);
    let both = [at_home, near].map(|f| abroad_from(f, due)).concat();
    assert_eq!(paid(&week), both);

    let rival = abroad.stranger(HOME);
    for kept in [false, true] {
        abroad.grant(HOME, Giver::Group(rival), kept);
        let at_place = (!kept).then_some(Use::Royalty { nation: HOME });
        assert_eq!(abroad.terms(HOME), at_place, "the right of the place");
        assert_eq!(abroad.terms(NEAR), Some(Use::Royalty { nation: ISLE }));
        let to_rival = (at_home, Account::Group(rival), due);
        let both = [&[to_rival][..], &abroad_from(near, due)].concat();
        assert_eq!(paid(&abroad.work()), both, "kept: {kept}");
    }
}

#[test]
fn a_use_is_forgotten_when_nobody_can_ask_for_it() {
    let new_year = |abroad: &mut Abroad| {
        let turn = abroad.place.sim.turn();
        abroad.place.set_turn((turn / 52 + 1) * 52 - 1);
        research_week(&mut abroad.place.sim);
        abroad.bought()
    };
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(NEAR);
    abroad.works_by(NEAR);
    let food = abroad.food;
    finish(&mut abroad.place.sim.context_mut().world, HOME, food);
    assert_eq!(new_year(&mut abroad), Some(NEAR));
    assert_eq!(abroad.terms(ISLE), Some(Use::Royalty { nation: NEAR }));
    finish(&mut abroad.place.sim.context_mut().world, ISLE, food);
    research_week(&mut abroad.place.sim);
    assert_eq!(abroad.bought(), Some(NEAR), "not before the new year");
    assert_eq!(new_year(&mut abroad), None);

    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(NEAR);
    abroad.works_by(NEAR);
    let (buyer, stranger) = (abroad.buyer, abroad.stranger(HOME));
    let key = (stranger, food);
    abroad.research().rights.abroad.insert(key, NEAR);
    group_ended(&mut abroad.place.sim.context_mut().world, buyer);
    assert_eq!(abroad.bought(), None);
    assert_eq!(abroad.research().rights.abroad.get(&key), Some(&NEAR));
}

#[test]
fn a_use_comes_back_from_a_save() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.sells(NEAR);
    abroad.works_by(NEAR);
    assert_saved_and_loaded(&abroad.place.sim);
    assert_eq!(abroad.copy().bought(), Some(NEAR));

    let groups = {
        let world = abroad.place.sim.world();
        world.get::<fes_sim::agents::GroupTable>().count() as i32
    };
    let (buyer, food) = (abroad.buyer, abroad.food);
    let tools = tech(&abroad.place.sim, "tools", 2);
    let loads = |key: (i32, u8), nation: i32| {
        let mut other = abroad.copy();
        other.research().rights.abroad.insert(key, nation);
        let services = &other.place.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &other.place.sim.save()).is_ok()
    };
    assert!(loads((groups - 1, food), NEAR));
    assert!(!loads((groups, food), NEAR), "no such group");
    assert!(!loads((-1, food), NEAR), "nobody");
    assert!(!loads((buyer, food), 3), "no such nation");
    assert!(!loads((buyer, food), -1), "no nation");
    assert!(!loads((buyer, food), HOME), "it never had the node");
    assert!(!loads((buyer, tools), NEAR), "it has not finished that");
    assert!(!loads((buyer, 99), NEAR), "no such node");
}

/// Its new owner has not bought the use: the bakery goes on and pays the first who sells (R12).
#[test]
fn a_bakery_that_changes_hands_goes_on_and_pays() {
    let mut abroad = Abroad::new(&[HOME]);
    let holders = [ISLE, NEAR].map(|nation| abroad.sells(nation));
    abroad.works_by(NEAR);
    let new = abroad.stranger(HOME);
    let f = abroad.place.rows[0];
    abroad.place.table_mut().group[f] = new;
    let payees = |abroad: &mut Abroad| -> Vec<Account> {
        let paid = abroad.work();
        let to_groups = paid.iter().map(|r| r.payee);
        to_groups
            .filter(|payee| matches!(payee, Account::Group(_)))
            .collect()
    };
    let [isle, near] = holders.map(Account::Group);
    assert_eq!(payees(&mut abroad), [isle]);
    abroad.grant(NEAR, Giver::Group(new), true);
    assert_eq!(payees(&mut abroad), [], "its own right comes first");
    abroad.grant(NEAR, Giver::Group(holders[1]), false);
    abroad.grant(ISLE, Giver::Group(holders[0]), true);
    assert_eq!(payees(&mut abroad), [near]);
    abroad.grant(NEAR, Giver::Group(holders[1]), true);
    assert_eq!(payees(&mut abroad), [], "nobody sells to it");
    assert_eq!(abroad.place.method(f).0, 2);
    abroad.grant(ISLE, Giver::Group(holders[0]), false);
    abroad.place.hand_over(f, 0);
    let told = abroad.place.view(f)[1].royalty_permille;
    assert_eq!(told, 50, "the player sees it");
}

/// The player's company needs no workshop for it.
#[test]
fn the_player_buys_the_use_by_hand() {
    let mut lab = Lab {
        sim: build_in((1, 2), 42),
    };
    let food = lab.tech("food", 2);
    let buy = |nation| PlayerCommand::BuyUse { nation, tech: food };
    let (home, there) = (0, 1);
    let holder = lab.owners(there)[0];
    let right = |lab: &mut Lab, kept| {
        let node = (there, food);
        grant(&mut lab.sim, node, (Giver::Group(holder), kept), &[]);
    };
    right(&mut lab, false);
    assert!(lab.refuses(&buy(there)), "no company");
    let company = lab.players_company_in(home);
    let (payer, payee) = (Account::Group(company), Account::Group(holder));
    let set_reserve = |lab: &mut Lab, coins: i64| {
        let world = &mut lab.sim.context_mut().world;
        let reserves = &mut world.get_mut::<BankState>().international_reserve;
        reserves.fill(coins);
        world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
    };
    let fee = db(&lab.sim).config.exchange_fee.mul_int(FEE);
    lab.take_coins(company);
    lab.fund(company, FEE + fee);
    set_reserve(&mut lab, FEE - 1);
    assert!(lab.refuses(&buy(there)), "the exchange has too few coins");
    set_reserve(&mut lab, FEE);
    assert!(lab.refuses(&buy(home)), "no right there");
    right(&mut lab, true);
    assert!(lab.refuses(&buy(there)), "it is kept");
    right(&mut lab, false);
    lab.take_coins(company);
    lab.fund(company, FEE + fee - 1);
    assert!(lab.refuses(&buy(there)), "a coin short");
    lab.fund(company, 1);

    let coins = |lab: &Lab, purse: Account| purse.spendable(lab.sim.world()).expect("coins");
    let had = coins(&lab, payee);
    let gap = coin_gap(&lab.sim);
    lab.run(&buy(there));
    assert_eq!(coin_gap(&lab.sim), gap);
    assert_eq!((coins(&lab, payer), coins(&lab, payee) - had), (0, FEE));
    assert_eq!(lab.research().rights.abroad[&(company, food)], there);
    lab.fund(company, PLENTY);
    set_reserve(&mut lab, PLENTY);
    lab.set_turn(1);
    assert!(lab.refuses(&buy(there)), "it has the use");
    lab.research().rights.abroad.clear();
    assert!(!lab.refuses(&buy(there)));
    lab.finish(home, food);
    assert!(lab.refuses(&buy(there)), "every nation has it");
}

/// Whole weeks of the world, in which every bakery of the first nation works on a use from the
/// isle.
#[test]
fn whole_weeks_across_two_coins() {
    let run = |workers: usize| {
        let mut abroad = Abroad::new(&[HOME]);
        let holder = abroad.sells(ISLE);
        know_one(&mut abroad.place.sim, HOME, "tools", 2);
        abroad.works_by(ISLE);
        abroad.place.sim.set_workers(workers);
        let gap = coin_gap(&abroad.place.sim);
        for _ in 0..6 {
            abroad.place.sim.step().expect("a week");
        }
        assert_eq!(coin_gap(&abroad.place.sim), gap);
        assert!(abroad.books(Purse::Group(holder)).got > 0, "it pays");
        assert_saved_and_loaded(&abroad.place.sim);
        abroad.place.sim.save()
    };
    assert!(run(1) == run(8));
}

#[test]
fn royalties_got_equal_royalties_paid_after_exchange() {
    let mut abroad = Abroad::new(&[HOME]);
    abroad.set_rate(2);
    abroad.sells(ISLE);
    abroad.works_by(ISLE);
    let first = abroad.place.sim.world().journal.records().len();
    let legs = abroad.work();
    let f = bakery(abroad.place.rows[0]);
    let payments = &abroad.place.sim.world().journal.records()[first..];
    let spent = |kind| {
        payments
            .iter()
            .filter(|r| r.payer == f && r.kind == kind)
            .map(|r| r.amount)
            .sum::<i64>()
    };
    let (principal, fee) = (spent(TransferKind::Royalty), spent(TransferKind::FxFee));
    assert!(fee > 0 && legs.len() == 2);
    let table = crate::era_statistics::next_year(&mut abroad.place.sim);
    let got: i64 = table.royalties.iter().map(|r| r.royalties_got).sum();
    let sent: i64 = table.royalties.iter().map(|r| r.royalties_paid).sum();
    assert_eq!(sent, principal);
    assert_eq!(got, 2 * sent);
}
