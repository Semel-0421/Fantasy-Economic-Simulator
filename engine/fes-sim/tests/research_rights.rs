//! Who holds the right to a finished node, who may use it, what that brings and when it ends (era
//! change R10 to R13, M6, S5).
use crate::common;

use common::bank_kit::cash;
use common::eras::{db, know_one, made, mid, still_unlearned};
use common::place::Place;
use common::research::{grant, owners, research_week, tech, Lab, PLENTY, TERM};
use common::{assert_conserved, assert_saved_and_loaded, coin_gap};
use fes_core::WorldLevel;
use fes_data::defs::FacilityDef;
use fes_sim::agents::asset_prices::{share_fundamental, weekly_earnings, Refs};
use fes_sim::agents::eras::{NoChange, Shut};
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::research::{
    group_ended, may_found, may_use, Giver, PatentKept, Purse, Research, Right, RightSold,
    RoyaltyYear, Use,
};
use fes_sim::agents::{GroupTable, ProductionSystem};
use fes_sim::economy::{fiscal, MarketStore};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::eras::{book_royalties, set_base_price};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{PlayerCommand, Simulation};

fn right(sim: &Simulation, nation: i32, tech: u8) -> Option<&Right> {
    let rights = &sim.world().get::<Research>().rights;
    rights.rows.get(&(nation, tech))
}

fn is_over(sim: &Simulation, nation: i32, tech: u8) -> bool {
    let research = sim.world().get::<Research>();
    research.rights.over(&research.tree, nation, tech)
}

fn def<'a>(db: &'a fes_data::database::GameDatabase, key: &str) -> &'a FacilityDef {
    let mut defs = db.facilities.iter();
    defs.find(|def| def.key == key).expect("a type")
}

/// On what terms `group` may take up what a node opens for a type.
fn terms(sim: &Simulation, group: i32, (nation, tech): (i32, u8), key: &str) -> Option<Use> {
    let db = db(sim);
    may_use(sim.world(), group, nation, def(&db, key), tech)
}

impl Lab {
    /// Fills the bar of a node and lets the week come in which it is finished.
    fn finish_by(&mut self, tech: u8, parts: &[(Giver, i64)]) -> Option<&Right> {
        for &(giver, points) in parts {
            self.research().tree.give(0, tech, giver, points);
        }
        self.week();
        assert!(self.research().tree.finished(0, tech));
        right(&self.sim, 0, tech)
    }

    /// The records of one run of the yearly tax in week `turn` in which `group` pays.
    fn taxed(&mut self, turn: i32, group: i32) -> Vec<Record> {
        self.set_turn(turn);
        let first = self.sim.world().journal.records().len();
        run_alone(&mut IncomeTaxSystem, self.sim.context_mut()).expect("the tax");
        let records = &self.sim.world().journal.records()[first..];
        let paid = records.iter().filter(|r| r.payer == Account::Group(group));
        paid.copied().collect()
    }

    /// A world whose tax books are open, and an owner who got `coins` for a right in `year`.
    fn with_gain(year: i32, coins: i64) -> (Self, i32) {
        let (mut lab, owner) = Self::first();
        run_alone(&mut IncomeTaxSystem, lab.sim.context_mut()).expect("the books open");
        lab.fund(owner, PLENTY);
        lab.book(year, owner, RoyaltyYear::got(coins));
        (lab, owner)
    }

    fn book(&mut self, year: i32, group: i32, entry: RoyaltyYear) {
        book_royalties(&mut self.sim.context_mut().world, year, group, entry);
    }
}

fn is_tax(record: &&Record) -> bool {
    record.kind == TransferKind::Tax
}

fn sum<'a>(records: impl Iterator<Item = &'a Record>) -> i64 {
    records.map(|r| r.amount).sum()
}

#[test]
fn the_largest_giver_holds_it_for_five_years() {
    let (mut lab, food) = Lab::at_food();
    let [b, a, c] = [0, 1, 2].map(|i| lab.owners(0)[i]);
    let parts = [
        (Giver::Group(b), 7_500),
        (Giver::Group(a), 15_000),
        (Giver::Group(c), 2_499),
        (Giver::State, 1),
    ];
    let held = lab.finish_by(food, &parts).expect("a right").clone();
    assert_eq!(held.holder, Giver::Group(a));
    assert_eq!(held.free, [b, a].map(Giver::Group));
    assert_eq!(held.until, 1 + TERM);
    lab.set_turn(TERM - 1);
    lab.week();
    assert!(right(&lab.sim, 0, food).is_some());
    assert!(!is_over(&lab.sim, 0, food), "week 259");
    lab.week();
    assert_eq!(right(&lab.sim, 0, food), None);
    assert!(is_over(&lab.sim, 0, food), "week 260");
    assert_eq!(terms(&lab.sim, c, (0, food), "bakery"), Some(Use::Free));
}

#[test]
fn equal_points_go_to_the_lower_number_and_the_state_is_last() {
    let holder = |parts: fn(i32, i32) -> [(Giver, i64); 2]| {
        let (mut lab, food) = Lab::at_food();
        let [low, high] = [0, 1].map(|i| lab.owners(0)[i]);
        let held = lab.finish_by(food, &parts(low, high)).expect("a right");
        assert_eq!(held.free.len(), 2);
        let is_kept_by_state = held.holder == Giver::State && held.kept;
        assert!(!is_kept_by_state);
        match held.holder {
            Giver::Group(group) if group == low => "low",
            Giver::Group(group) if group == high => "high",
            _ => "state",
        }
    };
    use Giver::{Group, State};
    assert_eq!(
        holder(|a, b| [(Group(b), 12_500), (Group(a), 12_500)]),
        "low"
    );
    assert_eq!(holder(|_, b| [(State, 12_500), (Group(b), 12_500)]), "high");
    assert_eq!(
        holder(|a, _| [(State, 15_000), (Group(a), 10_000)]),
        "state"
    );
}

#[test]
fn a_tenth_is_enough() {
    let (mut lab, food) = Lab::at_food();
    let owners = lab.owners(0)[..10].to_vec();
    let parts = owners.iter().map(|&g| (Giver::Group(g), 2_500));
    let parts: Vec<_> = parts.collect();
    let held = lab.finish_by(food, &parts).expect("a right");
    assert_eq!(held.holder, Giver::Group(owners[0]));
    assert_eq!(held.free.len(), 10);
}

#[test]
fn a_node_filled_by_the_gift_alone_is_free_at_once() {
    // By nobody at all, and by ten who each gave less than a tenth.
    for givers in [0, 10] {
        let (mut lab, food) = Lab::at_food();
        let owners = lab.owners(0);
        let parts: Vec<_> = owners[..givers]
            .iter()
            .map(|&g| (Giver::Group(g), 2_499))
            .collect();
        let given = parts.iter().map(|part| part.1).sum::<i64>();
        lab.research().tree.gift(0, food, 25_000 - given);
        assert_eq!(lab.finish_by(food, &parts), None);
        assert!(is_over(&lab.sim, 0, food));
        let research = lab.research();
        assert!(research.tree.bar(0, food).givers.is_empty());
        assert!(research.rights.gifts[usize::from(food)]);
        let node = (0, food);
        assert_eq!(terms(&lab.sim, owners[11], node, "bakery"), Some(Use::Free));
    }
}

#[cfg(feature = "probe")]
#[test]
fn the_choice_of_the_holder_takes_the_shares_of_the_week() {
    let mut lab = Lab::new();
    let nodes = [("tools", 2), ("wood", 2)].map(|(trade, era)| lab.tech(trade, era));
    let owner = lab.owners(0)[0];
    for tech in nodes {
        let need = db(&lab.sim).techs()[usize::from(tech)].points;
        lab.research().tree.give(0, tech, Giver::Group(owner), need);
    }
    lab.sim.step_clocked(&mut || 0.0).expect("a week");
    assert!(nodes.iter().all(|&tech| right(&lab.sim, 0, tech).is_some()));
    let counters = lab.sim.probe_counters();
    let built = counters.iter().find(|row| row.0 == "method_shares.builds");
    assert_eq!(built.expect("a counter").1, 1);
}

/// What a unit of anything a bakery makes usually costs.
const PRICE: i64 = 40;

/// Workshops at one place, each of another owner, with coins and all they eat.
pub(crate) struct Trade {
    pub(crate) place: Place,
    nation: i32,
    pub(crate) groups: Vec<i32>,
}

impl Trade {
    /// Era 2 is known. The workshops run the first methods of their types.
    fn new(kinds: &[&str]) -> Self {
        let mut place = Place::new(kinds);
        let services = &place.sim.context().services;
        let node = place.table().node[place.rows[0]];
        let nation = services.get::<NodeBanks>().nation_of(services.get(), node);
        let groups = owners(&place.sim, nation)[..kinds.len()].to_vec();
        for (&f, &group) in place.rows.clone().iter().zip(&groups) {
            place.table_mut().group[f] = group;
        }
        for key in ["flour", "produce", "mill_gear"] {
            place.shelve(key, 10_000);
        }
        let bakes = ["bread", "pastries"].map(|key| mid(&place.sim, key).base_index());
        let markets = place.sim.context_mut().world.get_mut::<MarketStore>();
        for good in 0..markets.good_usual_price.len() as i32 {
            if bakes.contains(&fes_core::GoodId(good).base_index()) {
                set_base_price(markets, good, PRICE as i32);
            }
        }
        place.settle();
        Self {
            place,
            nation,
            groups,
        }
    }

    /// Three bakeries on the method of era 2, whose node is the right of the first owner's; the
    /// second one gave a tenth.
    pub(crate) fn baking(kept: bool) -> Self {
        let mut trade = Self::new(&["bakery"; 3]);
        for f in trade.place.rows.clone() {
            trade.place.table_mut().set_method(f, 2, -1);
        }
        let [holder, free, _] = trade.groups[..] else {
            panic!("three owners");
        };
        trade.grant("food", (Giver::Group(holder), kept), &[free]);
        trade
    }

    fn node(&self, trade: &str) -> (i32, u8) {
        (self.nation, tech(&self.place.sim, trade, 2))
    }

    fn grant(&mut self, trade: &str, holder: (Giver, bool), free: &[i32]) {
        let node = self.node(trade);
        grant(&mut self.place.sim, node, holder, free);
    }

    /// The production of a week: what each workshop paid, in order.
    pub(crate) fn work(&mut self) -> Vec<Vec<Record>> {
        let sim = &mut self.place.sim;
        let first = sim.world().journal.records().len();
        run_alone(&mut ProductionSystem, sim.context_mut()).expect("production");
        assert_conserved(sim, "after the week");
        let records = &sim.world().journal.records()[first..];
        let of = |&f: &usize| {
            let paid = records
                .iter()
                .filter(|r| r.payer == Account::Facility(f as i32));
            paid.copied().collect()
        };
        self.place.rows.iter().map(of).collect()
    }

    /// What each workshop makes in a week, in units of any good.
    fn units_each(&self) -> i64 {
        let all: i64 = made(&self.place.sim, ["bread", "pastries"]).iter().sum();
        let each = all / self.place.rows.len() as i64;
        assert!(each > 0 && all % each == 0);
        each
    }
}

pub(crate) fn royalties(paid: &[Record]) -> Vec<(Account, i64)> {
    let of_kind = paid.iter().filter(|r| r.kind == TransferKind::Royalty);
    of_kind.map(|r| (r.payee, r.amount)).collect()
}

#[test]
fn a_kept_patent_stops_the_new_way_and_not_the_old() {
    let mut trade = Trade::new(&["bakery"; 3]);
    let [holder, other, runs] = trade.groups[..] else {
        panic!("three owners");
    };
    let [first, old, new] = trade.place.rows[..] else {
        panic!("three bakeries");
    };
    trade.place.table_mut().set_method(new, 2, -1);
    let patent = (Giver::Group(holder), true);
    trade.grant("food", patent, &[]);
    assert!(trade.place.quote(first, 2).is_ok());
    let shut = Err(NoChange::NotOpen(Shut::Kept));
    assert_eq!(trade.place.quote(old, 2), shut);

    let db = db(&trade.place.sim);
    let is_new = |def: &&FacilityDef| def.methods[0].era == 2 && def.tier as usize != 0;
    let late = db.facilities.iter().find(is_new).expect("a type of era 2");
    let node = db.tech(late, 2).expect("its node");
    let nation = trade.nation;
    grant(&mut trade.place.sim, (nation, node), patent, &[]);
    let world = trade.place.sim.world();
    let founds = [holder, other].map(|group| may_found(world, &db, late, group, nation));
    assert_eq!(founds, [true, false], "{}", late.key);

    let paid = trade.work();
    assert_eq!(royalties(&paid[1]), [], "the old way stays free");
    let [bread] = made(&trade.place.sim, ["bread"]);
    assert!(bread > 0);
    let to_holder = royalties(&paid[2]);
    assert_eq!(to_holder.len(), 1, "group {runs} goes on and pays");
    assert_eq!(to_holder[0].0, Account::Group(holder));
}

#[test]
fn a_sold_right_and_the_states_let_everybody_in() {
    for is_states in [false, true] {
        let mut trade = Trade::new(&["bakery"; 2]);
        let (holder, f) = (trade.groups[0], trade.place.rows[1]);
        let (giver, payee) = match is_states {
            true => (Giver::State, Account::BankReserve(trade.nation)),
            false => (Giver::Group(holder), Account::Group(holder)),
        };
        trade.grant("food", (giver, false), &[]);
        let node = trade.node("food");
        let use_of = Some(Use::Royalty { nation: node.0 });
        let sim = &trade.place.sim;
        assert_eq!(terms(sim, trade.groups[1], node, "bakery"), use_of);
        trade.place.change(f, 2);
        let paid = royalties(&trade.work()[1]);
        assert_eq!(paid.iter().map(|row| row.0).collect::<Vec<_>>(), [payee]);
        // The nation's people pay it and it stays in the nation.
        let books = &trade.place.sim.world().get::<Research>().rights.books;
        let coins = paid[0].1;
        let both = RoyaltyYear {
            got: coins,
            paid: coins,
        };
        assert_eq!(books.of(0, Purse::Nation(node.0)), both);
        let got = if is_states { 0 } else { coins };
        assert_eq!(books.of(0, Purse::Group(holder)), RoyaltyYear::got(got));
    }
}

#[test]
fn the_royalty_is_a_twentieth_at_the_usual_price() {
    let mut trade = Trade::baking(false);
    let f = trade.place.rows[2];
    trade.place.table_mut().cash[f] = PLENTY;
    trade.place.settle();
    // The price of the day does not matter.
    let markets = trade.place.sim.context_mut().world.get_mut::<MarketStore>();
    markets.price.iter_mut().for_each(|asked| *asked *= 3);
    let paid = trade.work();
    let due = trade.units_each() * PRICE / 20;
    assert_eq!(royalties(&paid[0]), [], "the holder's own");
    assert_eq!(royalties(&paid[1]), [], "it gave a tenth");
    let holder = Account::Group(trade.groups[0]);
    assert_eq!(royalties(&paid[2]), [(holder, due)]);
    let at = |kind| paid[2].iter().rposition(|r: &Record| r.kind == kind);
    let order = [
        TransferKind::Wage,
        TransferKind::Royalty,
        TransferKind::Dividend,
    ]
    .map(at);
    assert!(order.iter().all(Option::is_some) && order.is_sorted());
}

#[test]
fn the_player_sees_the_royalty_a_workshop_pays() {
    let mut trade = Trade::baking(false);
    let [holders, free, owing] = trade.place.rows[..] else {
        panic!("three bakeries");
    };
    let mut seen = |f: usize| {
        trade.place.hand_over(f, 0);
        let [old, new] = trade.place.view(f)[..] else {
            panic!("two methods");
        };
        assert_eq!((old.royalty_permille, new.running), (0, true));
        (new.royalty_permille, new.gain)
    };
    let (nothing, gain) = seen(holders);
    assert_eq!((nothing, seen(free)), (0, (0, gain)));
    let (permille, less) = seen(owing);
    assert_eq!(permille, 50);
    let paid = royalties(&trade.work()[2]);
    assert_eq!(gain - less, 52 * paid[0].1, "what it pays in a week");
    // It would owe the same if it were to change yet.
    trade.place.table_mut().set_method(owing, 1, -1);
    let rows = trade.place.view(owing);
    let told = rows.iter().map(|m| (m.running, m.royalty_permille));
    assert_eq!(told.collect::<Vec<_>>(), [(true, 0), (false, 50)]);
}

#[test]
fn an_unpaid_royalty_leaves_no_debt() {
    let due = {
        let mut trade = Trade::baking(false);
        trade.work();
        trade.units_each() * PRICE / 20
    };
    let mut trade = Trade::baking(false);
    let f = trade.place.rows[2];
    let costs = {
        let mut twin = Trade::baking(false);
        let paid = twin.work().swap_remove(2);
        let after = |r: &&Record| !matches!(r.kind, TransferKind::Royalty | TransferKind::Dividend);
        sum(paid.iter().filter(after))
    };
    trade.place.table_mut().cash[f] = costs + due * 3 / 4;
    trade.place.settle();
    let paid = trade.work();
    let holder = Account::Group(trade.groups[0]);
    assert_eq!(royalties(&paid[2]), [(holder, due * 3 / 4)]);
    assert_eq!(trade.place.table().cash[f], 0);
    let owed = trade.place.sim.world().journal.accruals();
    assert!(owed.iter().all(|a| a.kind != TransferKind::Royalty));

    trade.place.set_turn(1);
    trade.place.table_mut().cash[f] = 1_000_000;
    trade.place.settle();
    assert_eq!(royalties(&trade.work()[2]), [(holder, due)]);
}

/// Gives workshop `i` to an enterprise of the state; the enterprise.
fn give_to_state(trade: &mut Trade, i: usize) -> i32 {
    let (group, f) = (trade.groups[i], trade.place.rows[i]);
    let groups = trade.place.sim.context_mut().world.get_mut::<GroupTable>();
    groups.kind[group as usize] = KIND_STATE_ENTERPRISE;
    trade.place.table_mut().group[f] = group;
    group
}

#[test]
fn the_states_mines_are_never_shut_out_and_pay() {
    let mut trade = Trade::new(&["mine", "bakery"]);
    let enterprise = give_to_state(&mut trade, 0);
    let (f, holder) = (trade.place.rows[0], trade.groups[1]);
    let db = db(&trade.place.sim);
    let mine = def(&db, "mine");
    let node = (trade.nation, db.tech(mine, 2).expect("a node"));
    grant(
        &mut trade.place.sim,
        node,
        (Giver::Group(holder), true),
        &[],
    );
    let royalty = Some(Use::Royalty { nation: node.0 });
    let sim = &trade.place.sim;
    let asked = [enterprise, -1, owners(sim, node.0)[5]];
    let asked = asked.map(|group| terms(sim, group, node, "mine"));
    assert_eq!(asked, [royalty, royalty, None]);
    // The next company has no row yet and must not receive the state's exemption.
    let next = sim.world().get::<GroupTable>().count() as i32;
    assert_eq!(terms(sim, next, node, "mine"), None);
    trade.place.change(f, 2);
    let paid = royalties(&trade.work()[0]);
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0].0, Account::Group(holder));
}

#[test]
fn a_state_enterprises_bakery_is_shut_out_like_any_other() {
    let mut trade = Trade::new(&["bakery", "mine", "bakery"]);
    let enterprise = give_to_state(&mut trade, 0);
    let patent = (Giver::Group(trade.groups[2]), true);
    let db = db(&trade.place.sim);
    let nation = trade.nation;
    let nodes = ["bakery", "mine"].map(|key| {
        let node = (nation, db.tech(def(&db, key), 2).expect("a node"));
        grant(&mut trade.place.sim, node, patent, &[]);
        (node, key)
    });
    let asked = nodes.map(|(node, key)| terms(&trade.place.sim, enterprise, node, key));
    assert_eq!(asked, [None, Some(Use::Royalty { nation })]);
}

/// Bakeries in the cities of one nation, all of the first era, every good at its usual price: so
/// many of them by city and owner. The first owner alone gave for the node of era 2.
struct Towns {
    sim: Simulation,
    node: (i32, u8),
    groups: Vec<i32>,
}

impl Towns {
    /// `rows`: the city and the owner of each bakery.
    fn new(rows: &[(usize, usize)]) -> Self {
        let (mut sim, bakeries) = still_unlearned((1, 2), &vec!["bakery"; rows.len()]);
        let ctx = sim.context();
        let (nodes, banks) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<NodeBanks>(),
        );
        let nation = 0;
        let first = nodes.level_start(WorldLevel::City);
        let cities = first..nodes.level_start(WorldLevel::Village);
        let cities: Vec<i32> = cities
            .filter(|&city| banks.nation_of(nodes, city) == nation)
            .collect();
        // Where the cities run out, villages of the last ones are towns of their own.
        let villages = (0..nodes.count() as i32).rev();
        let villages = villages.filter(|&v| cities[1..].contains(&nodes.parent[v as usize]));
        let towns: Vec<i32> = cities.iter().copied().chain(villages).collect();
        let groups = owners(&sim, nation);
        let table = sim
            .context_mut()
            .world
            .get_mut::<fes_sim::agents::FacilityTable>();
        for (&f, &(town, owner)) in bakeries.iter().zip(rows) {
            (table.node[f], table.group[f]) = (towns[town], groups[owner]);
        }
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        for (asked, &good) in markets.price.iter_mut().zip(&markets.cell_good) {
            *asked = markets.good_usual_price[good as usize];
        }
        know_one(&mut sim, nation, "tools", 2);
        let food = tech(&sim, "food", 2);
        let node = (nation, food);
        Self { sim, node, groups }
    }

    /// The first owner finishes the node; whether it keeps the right.
    fn finish(&mut self) -> bool {
        let need = db(&self.sim).techs()[usize::from(self.node.1)].points;
        let giver = Giver::Group(self.groups[0]);
        let tree = &mut self.sim.context_mut().world.get_mut::<Research>().tree;
        tree.give(self.node.0, self.node.1, giver, need);
        research_week(&mut self.sim);
        self.keeps()
    }

    fn keeps(&self) -> bool {
        right(&self.sim, self.node.0, self.node.1)
            .expect("a right")
            .kept
    }

    /// Whether the events of the week tell that it kept the right, and that it sold it.
    fn told(&mut self) -> [bool; 2] {
        let ctx = self.sim.context_mut();
        ctx.dispatch_events().expect("events");
        let (nation, tech) = self.node;
        let log = ctx.events.turn_log();
        let kept = PatentKept { nation, tech };
        let sold = RightSold { nation, tech };
        [
            log.iter()
                .any(|e| (**e).as_any().downcast_ref() == Some(&kept)),
            log.iter()
                .any(|e| (**e).as_any().downcast_ref() == Some(&sold)),
        ]
    }
}

/// Twelve bakeries of as many owners, two to a town.
fn scattered() -> Towns {
    let rows: Vec<_> = (0..12).map(|i| (i / 2, i)).collect();
    Towns::new(&rows)
}

#[test]
fn twelve_bakeries_in_six_towns_sell_and_three_of_five_keep() {
    let mut twelve = scattered();
    assert!(!twelve.finish(), "it sells");
    assert_eq!(twelve.told(), [false, true]);
    let mut five = Towns::new(&[(0, 0), (0, 0), (0, 1), (1, 0), (1, 2)]);
    assert!(five.finish(), "it keeps");
    assert_eq!(five.told(), [true, false]);
}

#[test]
fn selling_is_for_good() {
    let mut towns = scattered();
    let node = towns.node;
    let holder = Giver::Group(towns.groups[0]);
    grant(&mut towns.sim, node, (holder, true), &[]);
    towns.sim.context_mut().clock_mut().turn = 50;
    research_week(&mut towns.sim);
    assert!(towns.keeps(), "it looks again at a new year alone");
    research_week(&mut towns.sim);
    assert!(!towns.keeps());
    // Three workshops of five would keep it; what is sold stays sold.
    let table = towns
        .sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::FacilityTable>();
    table.group.fill(towns.groups[0]);
    towns.sim.context_mut().clock_mut().turn = 103;
    research_week(&mut towns.sim);
    assert!(!towns.keeps());

    let mut lab = Lab::new();
    let company = lab.players_company();
    let [own, others] = ["tools", "wood"].map(|trade| (0, lab.tech(trade, 2)));
    grant(&mut lab.sim, own, (Giver::Group(company), true), &[]);
    let other = lab.owners(0)[0];
    grant(&mut lab.sim, others, (Giver::Group(other), true), &[]);
    lab.set_turn(51);
    lab.week();
    assert!(right(&lab.sim, 0, own.1).expect("a right").kept, "by hand");
    let sell = |(nation, tech)| PlayerCommand::SellRight { nation, tech };
    assert!(lab.refuses(&sell(others)), "another's");
    assert!(lab.refuses(&sell((1, own.1))), "no right");
    lab.run(&sell(own));
    assert!(!right(&lab.sim, 0, own.1).expect("a right").kept);
    assert!(lab.refuses(&sell(own)), "it is sold");
}

#[test]
fn a_right_whose_holder_ends_goes_to_the_state() {
    let mut lab = Lab::new();
    let node = (0, lab.tech("tools", 2));
    let [gone, stays] = [0, 1].map(|i| lab.owners(0)[i]);
    grant(&mut lab.sim, node, (Giver::Group(gone), true), &[stays]);
    let until = right(&lab.sim, 0, node.1).expect("a right").until;
    group_ended(&mut lab.sim.context_mut().world, gone);
    let states = Right {
        holder: Giver::State,
        kept: false,
        until,
        free: vec![Giver::Group(stays)],
    };
    assert_eq!(right(&lab.sim, 0, node.1), Some(&states));
}

#[test]
fn after_the_end_the_others_get_a_tenth_a_year() {
    let (mut lab, food) = Lab::at_food();
    let owner = lab.owners(0)[0];
    grant(&mut lab.sim, (0, food), (Giver::Group(owner), false), &[]);
    lab.set_turn(TERM - 53);
    lab.week();
    assert_eq!(lab.points(1, food), 0, "the right still runs");
    lab.set_turn(TERM - 1);
    // The only other nation has it, which would double what an owner gave.
    for years in 1..=9 {
        lab.week();
        assert_eq!(lab.points(1, food), years * 2_500);
        lab.week();
        assert_eq!(lab.points(1, food), years * 2_500, "once a year");
        lab.set_turn(TERM - 1 + 52 * years as i32);
    }
    let bar = lab.research().tree.bar(1, food);
    assert!(bar.givers.is_empty() && !lab.research().tree.finished(1, food));
    lab.week();
    assert!(is_over(&lab.sim, 1, food), "free of charge at once");
}

#[test]
fn a_royalty_is_income_and_no_tax() {
    let mut trade = Trade::baking(false);
    let state = Account::BankReserve(trade.nation);
    let gains = |trade: &mut Trade| {
        let had = cash(&trade.place.sim, state);
        let before = fiscal::week_net_tax(&mut trade.place.sim.context_mut().world);
        let paid = royalties(&trade.work()[2]);
        let after = fiscal::week_net_tax(&mut trade.place.sim.context_mut().world);
        assert_eq!(before, after, "what the bond limit follows");
        (paid[0], cash(&trade.place.sim, state) - had)
    };
    let (to_group, none) = gains(&mut trade);
    let free = trade.groups[..2].to_vec();
    trade.grant("food", (Giver::State, false), &free);
    let (to_state, got) = gains(&mut trade);
    assert_eq!((to_state.0, to_state.1), (state, to_group.1));
    assert_eq!(got - none, to_state.1);

    let (mut lab, owner) = Lab::with_gain(2, 100_000);
    let home = lab.sim.world().get::<GroupTable>().node[owner as usize];
    let home = Account::Households(home).node(lab.sim.world());
    let paid = lab.taxed(3 * 52, owner);
    let config = &db(&lab.sim).config;
    let tax = config.tax_company.mul_int(100_000);
    assert_eq!(sum(paid.iter().filter(is_tax)), tax);
    let payout: Vec<_> = paid.iter().filter(|r| !is_tax(r)).collect();
    let [payout] = payout[..] else {
        panic!("one payout: {payout:?}");
    };
    assert_eq!(
        (payout.kind, payout.payee),
        (TransferKind::Dividend, Account::Households(home))
    );
    assert_eq!(
        payout.amount,
        config.group_payout_share.mul_int(100_000 - tax)
    );
    assert!(lab.taxed(3 * 52 + 1, owner).is_empty(), "once");
}

#[test]
fn a_royalty_lowers_the_worth_of_the_workshop_that_pays() {
    let mut trade = Trade::baking(true);
    let node = trade.node("food");
    let worth = |trade: &Trade| {
        let sim = &trade.place.sim;
        let services = &sim.context().services;
        let refs = Refs {
            db: &services.database,
            nodes: services.get(),
            banks: services.get(),
        };
        [0, 2].map(|i| {
            let f = trade.place.rows[i];
            let world = sim.world();
            (
                weekly_earnings(world, refs, f),
                share_fundamental(world, refs, f),
            )
        })
    };
    let [holders, pays] = worth(&trade);
    let rights = &mut trade
        .place
        .sim
        .context_mut()
        .world
        .get_mut::<Research>()
        .rights;
    rights.rows.remove(&node);
    let [as_before, is_free] = worth(&trade);
    assert_eq!(as_before, holders);
    let units: i64 = {
        let recipe = trade.place.recipe(trade.place.rows[2], 2);
        recipe
            .outputs
            .iter()
            .map(|line| i64::from(line.quantity))
            .sum()
    };
    assert_eq!(is_free.0 - pays.0, units * PRICE / 20);
    assert!(is_free.1 > pays.1);
}

#[test]
fn the_first_week_of_a_year_is_not_in_the_old_tax() {
    let taxed = |books_first: bool| {
        let (mut lab, owner) = Lab::with_gain(2, 100_000);
        if books_first {
            let node = lab.tech("tools", 2);
            let house = lab.put_up(owner, 0, 1);
            lab.fund(owner, PLENTY);
            lab.start(house, node, 1);
            lab.set_turn(3 * 52 - 1);
            lab.week();
            lab.book(3, owner, RoyaltyYear::got(5_000));
            // A week of the pay, and of the upkeep of the house.
            let third = RoyaltyYear {
                got: 5_000,
                paid: 25_000,
            };
            let books = &lab.research().rights.books;
            assert_eq!(books.of(3, Purse::Group(owner)), third);
        }
        lab.taxed(3 * 52, owner)
    };
    let quiet = taxed(false);
    assert!(quiet.iter().any(|r| is_tax(&r)));
    assert_eq!(taxed(true), quiet);
}

#[test]
fn a_year_without_an_entry_is_not_taxed_twice() {
    for has_entry in [false, true] {
        let (mut lab, owner) = Lab::with_gain(2, 100_000);
        assert!(!lab.taxed(3 * 52, owner).is_empty());
        if has_entry {
            lab.book(4, owner, RoyaltyYear::got(7));
        }
        assert!(lab.taxed(4 * 52, owner).is_empty(), "entry: {has_entry}");
    }
}

#[test]
fn a_right_comes_back_from_a_save() {
    let run = |workers| {
        let mut lab = Lab::new();
        lab.sim.set_workers(workers);
        let tools = lab.tech("tools", 2);
        let [holder, free] = [0, 1].map(|i| lab.owners(0)[i]);
        grant(
            &mut lab.sim,
            (0, tools),
            (Giver::Group(holder), false),
            &[free],
        );
        lab.set_turn(TERM - 3);
        let smiths = common::eras::open_rows(&lab.sim, "toolsmith");
        let table = lab
            .sim
            .context_mut()
            .world
            .get_mut::<fes_sim::agents::FacilityTable>();
        smiths.iter().for_each(|&f| table.set_method(f, 2, 0));
        let gap = coin_gap(&lab.sim);
        lab.sim.step().expect("a week");
        lab.sim.step().expect("a week");
        let books = &lab.research().rights.books;
        assert!(books.of(4, Purse::Group(holder)).got > 0, "smiths pay");
        assert!(right(&lab.sim, 0, tools).is_some());
        assert_saved_and_loaded(&lab.sim);
        for _ in 0..3 {
            lab.sim.step().expect("a week");
        }
        assert_eq!(coin_gap(&lab.sim), gap);
        assert!(is_over(&lab.sim, 0, tools));
        lab.sim.save()
    };
    assert!(run(1) == run(8));
}
