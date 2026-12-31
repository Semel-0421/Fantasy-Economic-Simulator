//! The toll a lord sets on his territory and his part of it (dispositions design G1 and G2, plan P-c
//! to P-e and P-n).
use crate::common::credibility::start_emergency;
use crate::common::fiscal::*;
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::metals_purchases::{crown, slack_market};
use crate::walk::Traveller;
use fes_core::QualityGrade::Mid;
use fes_core::{DetRandom, Fx, GoodId, RouteTerrain, WorldLevel};
use fes_sim::agents::development::SubsidyPolicy;
use fes_sim::agents::dispositions::{Dispositions, Ruling};
use fes_sim::agents::groups::KIND_COMPANY;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::local_rule::toll::{
    holder_of, refresh_tolls, toll_move, TollFacts, TollParts,
};
use fes_sim::agents::local_rule::{keep, LocalRule, LocalRuleSystem};
use fes_sim::agents::policy::PolicyState;
use fes_sim::agents::production::ProductionSystem;
use fes_sim::agents::{
    AgentTable, ContractTable, DevelopmentState, FacilityTable, GroupTable, NobleState,
};
use fes_sim::commands::travel::Travel;
use fes_sim::commands::Command;
use fes_sim::economy::fiscal::{week_receipts, Fiscal};
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::replay_services::service_checks;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{node_currency, NodeBanks, NodeTable, NodeTolls, RouteTable, Way};
use fes_sim::{Component, Simulation, WorldState};
use std::collections::BTreeSet;

const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
const MATCHER: u8 = 2;
const REGIONS: [&str; 3] = ["x_n1_r1", "x_n1_r2", "x_n2_r1"];
/// A house keeps three quarters of it.
const INCOME: i64 = 52_000;
const KEEP: i64 = 39_000;

/// Three territories, each with roads to the others: a king's, one of a noble of his, and abroad
/// another king's. Every fact but the type is even, and no house has what it wants to keep.
pub(crate) struct Land {
    pub(crate) sim: Simulation,
    pub(crate) regions: [usize; 3],
    pub(crate) houses: [i32; 3],
}

impl Land {
    pub(crate) fn new(kinds: [u8; 3]) -> Self {
        Self::with(&[], kinds)
    }

    /// Runs the lords' parts and the systems of `kept`.
    pub(crate) fn with(kept: &[&str], kinds: [u8; 3]) -> Self {
        let kept = [&["agents.toll_parts"], kept].concat();
        Self::of(systems_of(&LandMap::new(&[]), &kept), kinds)
    }

    fn of(mut sim: Simulation, kinds: [u8; 3]) -> Self {
        let regions = REGIONS.map(|key| node(&sim, key));
        let nobles = sim.world().get::<NobleState>();
        let nodes = sim.context().services.get::<NodeTable>();
        let houses = regions.map(|region| holder_of(nodes, nobles, region).unwrap());
        let world = &mut sim.context_mut().world;
        for (house, kind) in houses.into_iter().zip(kinds) {
            world.get_mut::<Dispositions>().ruling[house as usize] = kind;
            world.get_mut::<LocalRule>().income_last[house as usize] = INCOME;
        }
        let regions = regions.map(|region| region as usize);
        let mut land = Self {
            sim,
            regions,
            houses,
        };
        land.treasuries(-1);
        land.purse(KEEP - 1);
        land
    }

    pub(crate) fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn rule(&self) -> &LocalRule {
        self.sim.world().get::<LocalRule>()
    }

    pub(crate) fn rule_mut(&mut self) -> &mut LocalRule {
        self.world().get_mut::<LocalRule>()
    }

    /// Leaves both treasuries that far above their targets.
    pub(crate) fn treasuries(&mut self, excess: i64) {
        for nation in 0..2 {
            set_short(&mut self.sim, nation, -excess);
        }
    }

    /// Leaves the noble that many coins.
    pub(crate) fn purse(&mut self, coins: i64) {
        let house = self.houses[1];
        self.world().get_mut::<NobleState>().cash[house as usize] = coins;
        let config = &self.sim.context().services.database.config;
        assert_eq!(keep(self.sim.world(), config, house), KEEP);
    }

    pub(crate) fn incomes(&mut self, year: i64, last: i64) {
        for region in self.regions {
            self.rule_mut().toll_year[region] = year;
            self.rule_mut().toll_last[region] = last;
        }
    }

    pub(crate) fn set_steps(&mut self, steps: [i8; 3]) {
        for (region, step) in self.regions.into_iter().zip(steps) {
            self.rule_mut().toll_step[region] = step;
        }
    }

    pub(crate) fn steps(&self) -> [i8; 3] {
        self.regions.map(|region| self.rule().toll_step[region])
    }

    pub(crate) fn review(&mut self) -> [i8; 3] {
        set_turn(&mut self.sim, 52);
        run_alone(&mut LocalRuleSystem, self.sim.context_mut()).unwrap();
        self.steps()
    }

    /// Each of these places took that much this week, already in its treasury.
    fn take(&mut self, taken: &[(&str, i64)]) {
        for &(place, coins) in taken {
            let place = node(&self.sim, place) as usize;
            self.rule_mut().toll_week[place] = coins;
        }
    }

    fn close(&mut self, taken: &[(&str, i64)]) -> Vec<Record> {
        self.take(taken);
        self.sim.step().unwrap();
        turn_records(&self.sim)
    }

    fn tolls(&self) -> &NodeTolls {
        self.sim.context().services.get::<NodeTolls>()
    }

    fn tariffs(&self) -> [i64; 3] {
        let tariff = &self.tolls().tariff;
        self.regions.map(|region| parts_of(tariff[region]))
    }
}

fn parts(records: &[Record]) -> Vec<(Account, Account, i64)> {
    let part = |r: &&Record| r.kind == TransferKind::TollPart;
    let rows = records.iter().filter(part);
    rows.map(|r| (r.payer, r.payee, r.amount)).collect()
}

#[test]
fn each_ruler_moves_by_his_facts() {
    let facts = TollFacts {
        covers_keep: false,
        restless: false,
        income: (5, 5),
        last_dir: 1,
        own: 1,
        neighbours: (0, 0),
    };
    let earned = |income, last_dir| TollFacts {
        income,
        last_dir,
        ..facts
    };
    let covered = TollFacts {
        covers_keep: true,
        ..facts
    };
    let beside = |neighbours| TollFacts {
        neighbours,
        ..facts
    };
    let rows = [
        (Ruling::Improver, covered, -1),
        (Ruling::Improver, facts, 1),
        (Ruling::Extractor, facts, 0),
        (Ruling::Extractor, earned((6, 5), 1), 1),
        (Ruling::Extractor, earned((6, 5), -1), -1),
        (Ruling::Extractor, earned((4, 5), 1), -1),
        (Ruling::Extractor, earned((4, 5), -1), 1),
        (Ruling::Matcher, facts, 0),
        (Ruling::Matcher, beside((3, 2)), 1),
        (Ruling::Matcher, beside((1, 2)), -1),
        (Ruling::Matcher, beside((2, 2)), 0),
    ];
    for (kind, facts, moved) in rows {
        assert_eq!(toll_move(kind, facts), moved, "{kind:?} {facts:?}");
    }
}

#[test]
fn a_king_asks_by_his_treasury_and_a_noble_by_its_purse() {
    let mut land = Land::new([IMPROVER; 3]);
    assert_eq!(land.review(), [1, 1, 1]);
    land.treasuries(0);
    assert_eq!(land.review(), [0, 2, 0]);
    land.treasuries(-1);
    land.purse(KEEP);
    assert_eq!(land.review(), [1, 1, 1]);
}

#[test]
fn an_extractor_first_asks_more_and_turns_when_it_brings_less() {
    let mut land = Land::new([EXTRACTOR; 3]);
    assert_eq!(land.review(), [0; 3], "no road brought a coin");
    for ((year, last), step) in [((9, 0), 1), ((9, 9), 1), ((8, 9), 0), ((9, 8), -1)] {
        land.incomes(year, last);
        assert_eq!(land.review(), [step; 3], "{year} after {last}");
    }
}

#[test]
fn matchers_look_at_the_steps_before_anyone_moved() {
    let mut land = Land::new([MATCHER; 3]);
    land.set_steps([0, 1, 1]);
    assert_eq!(land.review(), [1, 0, 0]);
}

#[test]
fn steps_stay_within_two() {
    let mut land = Land::new([IMPROVER; 3]);
    let mut random = DetRandom::new(7);
    let mut seen = BTreeSet::new();
    for _ in 0..200 {
        for house in land.houses {
            let kind = random.next_int(3) as u8;
            land.world().get_mut::<Dispositions>().ruling[house as usize] = kind;
        }
        land.treasuries(i64::from(random.next_int(2)) - 1);
        land.purse(KEEP - i64::from(random.next_int(2)));
        let [year, last] = [(); 2].map(|()| i64::from(random.next_int(3)));
        land.incomes(year, last);
        let before = land.steps();
        for (old, new) in before.into_iter().zip(land.review()) {
            assert!((new - old).abs() <= 1);
            seen.insert(new);
        }
    }
    assert_eq!(Vec::from_iter(seen), [-2, -1, 0, 1, 2]);
}

/// Parts in ten thousand of a raw rate, to the nearest.
fn parts_of(rate: i64) -> i64 {
    (rate * 10_000 + Fx::ONE_RAW / 2) / Fx::ONE_RAW
}

#[test]
fn the_rate_is_map_times_nation_times_lord() {
    let map = LandMap::new(&["policy.step_permille,150"]);
    let mut land = Land::of(systems_of(&map, &[]), [IMPROVER; 3]);
    let village = node(&land.sim, VILLAGE) as usize;
    for (nation, lord, tariffs, surcharge) in [
        (0, [0, 0, 0], [300, 500, 800], 1_000),
        (1, [0, 2, 0], [345, 690, 800], 1_150),
        (-1, [-2, -2, 1], [204, 340, 880], 680),
    ] {
        land.world().get_mut::<PolicyState>().toll_step[0] = nation;
        land.set_steps(lord);
        refresh_tolls(land.sim.context_mut());
        assert_eq!(land.tariffs(), tariffs);
        let rates = &land.tolls().specialty_surcharge;
        assert_eq!(parts_of(rates[village]), surcharge);
    }
}

#[test]
fn a_review_sets_the_rates_of_the_year() {
    let mut land = Land::new([IMPROVER; 3]);
    assert_eq!(land.tariffs(), [300, 500, 800]);
    assert_eq!(land.review(), [1; 3]);
    assert_eq!(land.tariffs(), [330, 550, 880]);
}

#[test]
fn three_tenths_go_to_the_house_and_none_to_the_king() {
    let mut land = Land::new([IMPROVER; 3]);
    let village = "x_n1_r2_c1_v1";
    let taken = [(WEST, 1_000), (MIDDLE, 600), (village, 400), (EAST, 1_000)];
    let records = land.close(&taken);
    let house = land.houses[1];
    assert_eq!(parts(&records), [(wallet(0), Account::Noble(house), 300)]);
    let rule = land.rule();
    assert_eq!(land.regions.map(|r| rule.toll_year[r]), [1_000; 3]);
    assert!(rule.toll_week.iter().all(|&coins| coins == 0));
    assert_eq!(rule.income_year[house as usize], 300, "it lives on it");
    assert_eq!(parts(&land.close(&[])), []);
}

#[test]
fn an_empty_treasury_pays_no_part_and_owes_none() {
    let mut land = Land::new([IMPROVER; 3]);
    let held = wallet_of(&land.sim, 0);
    take_from_wallet(&mut land.sim, 0, held - 120);
    let records = land.close(&[(MIDDLE, 1_000)]);
    let house = Account::Noble(land.houses[1]);
    assert_eq!(parts(&records), [(wallet(0), house, 120)]);
    assert_eq!(parts(&land.close(&[])), []);
}

#[test]
fn the_lords_part_is_no_tax_of_the_state() {
    let mut land = Land::new([IMPROVER; 3]);
    pay_wallet(&mut land.sim, 0, 1_000, TransferKind::RoadToll);
    assert_eq!(week_receipts(land.world()).net_tax[0], 1_000);
    land.close(&[(MIDDLE, 1_000)]);
    let fiscal = land.sim.world().get::<Fiscal>();
    assert_eq!(fiscal.receipts_year[0], 700);
}

/// The state never counts the part as its own: 300 over its target are the lord's, and one coin
/// less leaves it short.
#[test]
fn the_part_is_gone_before_the_state_looks_at_its_treasury() {
    for (over, left, step) in [(300, 0, -1), (299, -1, 1)] {
        let mut land = Land::with(&["agents.local_rule"], [IMPROVER; 3]);
        land.treasuries(over);
        land.take(&[(MIDDLE, 1_000)]);
        run_alone(&mut TollParts, land.sim.context_mut()).unwrap();
        assert_eq!(raw_excess_of(&land.sim, 0), left);

        let mut land = Land::with(&["agents.local_rule"], [IMPROVER; 3]);
        land.treasuries(over);
        set_turn(&mut land.sim, 52);
        land.close(&[(MIDDLE, 1_000)]);
        assert_eq!(land.steps()[0], step, "the king with {over} over");
    }
}

#[test]
fn an_emergency_leaves_the_lord_his_part() {
    let mut land = Land::with(&["economy.emergency"], [IMPROVER; 3]);
    let held = wallet_of(&land.sim, 0);
    take_from_wallet(&mut land.sim, 0, held - 1_000);
    start_emergency(&mut land.sim, 0, 2);
    let records = land.close(&[(MIDDLE, 1_000)]);
    let house = Account::Noble(land.houses[1]);
    assert_eq!(parts(&records), [(wallet(0), house, 300)]);
    let bill = records.iter().filter(|r| r.payer == wallet(0));
    let bill = bill.filter(|r| r.kind == TransferKind::Wage);
    assert_eq!(bill.map(|r| r.amount).sum::<i64>(), 700);
    assert_eq!(wallet_of(&land.sim, 0), 0);
}

#[test]
fn the_year_of_tolls_closes_after_the_review() {
    let mut land = Land::with(&["agents.local_rule"], [EXTRACTOR; 3]);
    let books = |land: &Land| {
        let rule = land.rule();
        let region = land.regions[1];
        (rule.toll_year[region], rule.toll_last[region])
    };
    land.incomes(5, 6);
    set_turn(&mut land.sim, 51);
    land.close(&[(MIDDLE, 3)]);
    assert_eq!((books(&land), land.steps()[1]), ((8, 6), 0));
    land.close(&[(MIDDLE, 7)]);
    assert_eq!(
        (books(&land), land.steps()[1]),
        ((7, 8), 1),
        "two whole years"
    );
    land.close(&[(MIDDLE, 2)]);
    assert_eq!((books(&land), land.steps()[1]), ((9, 8), 1));
}

#[test]
fn a_territory_without_people_or_roads_stands_still() {
    let ready = |kind| {
        let mut land = Land::new([kind; 3]);
        land.set_steps([0, 1, 1]);
        land.incomes(9, 0);
        land
    };
    for kind in [IMPROVER, EXTRACTOR, MATCHER] {
        let moved = ready(kind).review();
        assert_ne!(moved[1], 1, "type {kind} moves");

        let mut empty = ready(kind);
        empty.world().get_mut::<HouseholdState>().population.fill(0);
        empty.rule_mut().income_last.fill(0);
        assert_eq!(empty.review(), [0, 1, 1], "type {kind} without people");

        let mut cut_off = ready(kind);
        let west = node(&cut_off.sim, WEST);
        let routes = cut_off.sim.context_mut().services.get_mut::<RouteTable>();
        routes.from.fill(west);
        let steps = cut_off.review();
        assert_eq!(steps[1..], [1, 1], "type {kind} without a road");
    }
}

#[test]
fn trails_are_no_roads() {
    for kind in [IMPROVER, EXTRACTOR, MATCHER] {
        let mut land = Land::new([kind; 3]);
        land.set_steps([0, 1, 1]);
        land.incomes(9, 0);
        let routes = land.sim.context_mut().services.get_mut::<RouteTable>();
        routes.terrain.fill(RouteTerrain::Trail as u8);
        assert_eq!(land.review(), [0, 1, 1], "type {kind}");
    }
}

/// Land without a lord has no step of its own.
#[test]
fn a_matcher_looks_at_the_land_of_lords_alone() {
    let mut land = Land::new([MATCHER; 3]);
    land.set_steps([1, 2, 0]);
    assert_eq!(land.review()[0], 1, "between the two");
    let mut land = Land::new([MATCHER; 3]);
    land.set_steps([1, 2, 0]);
    let town = node(&land.sim, EAST) as usize;
    land.world().get_mut::<NobleState>().city_holder[town] = -1;
    assert_eq!(land.review()[0], 2);
}

/// The tolls the treasuries took, by nation, and who paid them.
#[derive(Default)]
struct Paid {
    coins: [i64; 2],
    payers: BTreeSet<&'static str>,
}

impl Paid {
    fn add(&mut self, records: &[Record]) {
        for record in records {
            let kind = matches!(
                record.kind,
                TransferKind::RoadToll | TransferKind::ShipperToll
            );
            let (true, Account::BankReserve(nation)) = (kind, record.payee) else {
                continue;
            };
            self.coins[nation as usize] += record.amount;
            self.payers.insert(match record.payer {
                Account::Player(_) => "player",
                Account::Merchant(_) => "merchant",
                Account::Group(_) => "company",
                Account::Facility(_) => "workshop",
                Account::RequestEscrow(_) => "request",
                _ => "other",
            });
        }
    }
}

/// A toll of an earlier week that a company of nation 0 still owes; a week adds no interest to it.
const LATE: i64 = 100;

fn owe_a_late_toll(sim: &mut Simulation) {
    let currency = node_currency(sim.context().services.get::<NodeTable>(), node(sim, WEST));
    let world = &mut sim.context_mut().world;
    let groups = world.get::<GroupTable>();
    let mut companies = (0..groups.count()).filter(|&g| groups.kind[g] == KIND_COMPANY);
    let debtor = companies.next().expect("a company") as i32;
    let table = world.get_mut::<ContractTable>();
    table.intermediation.debts.push(Debt {
        debtor: Account::Group(debtor),
        creditor: Account::BankReserve(0),
        currency,
        kind: DebtKind::Toll,
        accrual_turn: -1,
        row: None,
        outstanding: LATE,
    });
}

/// Nobody is short of coins for a toll, so none is paid late.
fn enrich(sim: &mut Simulation) {
    let world = &mut sim.context_mut().world;
    let more = |purses: &mut [i64]| purses.iter_mut().for_each(|cash| *cash += 1_000_000);
    more(&mut world.get_mut::<AgentTable>().cash);
    more(&mut world.get_mut::<GroupTable>().cash);
    more(&mut world.get_mut::<FacilityTable>().cash);
}

/// Runs half a year and returns what was paid and what was counted for the territories. Each week
/// the lord's part is of all that his land took in it, so no toll comes after the part.
fn half_a_year(sim: &mut Simulation) -> (Paid, [i64; 2]) {
    let mut paid = Paid::default();
    let [west, middle, east] = REGIONS.map(|key| node(sim, key) as usize);
    let lords = |sim: &Simulation| sim.world().get::<LocalRule>().toll_year[middle];
    owe_a_late_toll(sim);
    for _ in 0..26 {
        enrich(sim);
        let before = lords(sim);
        sim.step().unwrap();
        let records = turn_records(sim);
        let part: i64 = parts(&records).iter().map(|part| part.2).sum();
        assert_eq!(part, (lords(sim) - before) * 3 / 10);
        paid.add(&records);
    }
    let year = &sim.world().get::<LocalRule>().toll_year;
    (paid, [year[west] + year[middle], year[east]])
}

#[test]
fn every_toll_path_is_counted() {
    let mut payers = BTreeSet::new();
    for (mode, on_foot) in [("lod.mode,1", true), ("lod.mode,2", false)] {
        let mut walk = Traveller::loaded(&[mode]);
        if on_foot {
            walk.stand(walk.tile(1, 4), REGIONS[0]);
            walk.go(&walk.row(1, 5..=7));
        } else {
            let trip = Travel {
                destination: node(&walk.sim, MIDDLE),
                way: Some(Way::Land),
                guards: false,
                insurance: false,
            };
            trip.apply(walk.sim.context_mut());
        }
        let (paid, counted) = half_a_year(&mut walk.sim);
        // The late one is paid too, and counts for no territory (P-c).
        assert_eq!(paid.coins, [counted[0] + LATE, counted[1]], "{mode}");
        assert!(counted.iter().all(|&coins| coins > 0), "{counted:?}");
        assert!(paid.payers.contains("player"), "{mode}");
        payers.extend(paid.payers);
    }
    let every = ["company", "merchant", "player", "request", "workshop"];
    assert_eq!(Vec::from_iter(payers), every);
}

#[test]
fn a_loaded_world_charges_the_lords_tolls() {
    let mut walk = Traveller::loaded(&[]);
    let sim = &mut walk.sim;
    let regions = REGIONS.map(|key| node(sim, key) as usize);
    let before = sim.context().services.get::<NodeTolls>().clone();
    let world = &mut sim.context_mut().world;
    world.get_mut::<PolicyState>().toll_step[0] = 1;
    for (region, step) in regions.into_iter().zip([2, -1, 1]) {
        world.get_mut::<LocalRule>().toll_step[region] = step;
    }
    refresh_tolls(sim.context_mut());
    let loaded = load(sim, |_| {}).expect("load");
    let rates = |sim: &Simulation| {
        let tolls = sim.context().services.get::<NodeTolls>();
        (tolls.tariff.clone(), tolls.specialty_surcharge.clone())
    };
    assert_eq!(rates(&loaded), rates(sim));
    for region in regions {
        assert_ne!(rates(&loaded).0[region], before.tariff[region]);
    }
    let checks = service_checks();
    let of_tolls = checks
        .iter()
        .filter(|check| check.label == "service:NodeTolls");
    let of_tolls = of_tolls.inspect(|check| {
        assert_eq!((check.differ)(loaded.context()), None);
        assert!(check.sources.contains(&"agents.local_rule"));
    });
    let writers: Vec<_> = of_tolls.map(|check| check.writer).collect();
    assert_eq!(writers, ["agents.policy", "agents.local_rule"]);
}

#[test]
fn a_week_after_a_load_is_the_week_without_it() {
    let mut walk = Traveller::loaded(&[]);
    let sim = &mut walk.sim;
    let [west, middle, _] = REGIONS.map(|key| node(sim, key) as usize);
    let places = [VILLAGE, MIDDLE].map(|key| node(sim, key) as usize);
    let rule = sim.context_mut().world.get_mut::<LocalRule>();
    (rule.toll_step[west], rule.toll_step[middle]) = (2, -1);
    (rule.relief_step[places[0]], rule.relief_step[places[1]]) = (1, 2);
    (rule.toll_week[places[0]], rule.toll_week[places[1]]) = (500, 1_000);
    refresh_tolls(sim.context_mut());
    let mut loaded = load(sim, |_| {}).expect("load");
    for sim in [&mut *sim, &mut loaded] {
        sim.step().unwrap();
        assert!(parts(&turn_records(sim))[0].2 >= 300);
    }
    assert_eq!(loaded.save(), sim.save());
}

fn load(sim: &Simulation, spoil: impl Fn(&mut LocalRule)) -> Result<Simulation, fes_sim::SimError> {
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut copy = Simulation::load(db.clone(), map.clone(), &sim.save())?;
    spoil(copy.context_mut().world.get_mut::<LocalRule>());
    Simulation::load(db, map, &copy.save())
}

#[test]
fn a_save_with_tolls_there_cannot_be_is_refused() {
    let land = Land::new([IMPROVER; 3]);
    let sound: [fn(&mut LocalRule); 3] = [
        |rule| rule.toll_step[0] = 2,
        |rule| rule.toll_step[0] = -2,
        |rule| rule.toll_dir[0] = -1,
    ];
    for change in sound {
        assert!(load(&land.sim, change).is_ok());
    }
    let spoiled: [fn(&mut LocalRule); 7] = [
        |rule| rule.toll_step[0] = 3,
        |rule| rule.toll_step[0] = -3,
        |rule| rule.toll_dir[0] = 0,
        |rule| rule.toll_dir[0] = 2,
        |rule| rule.toll_week[0] = -1,
        |rule| rule.toll_year[0] = -1,
        |rule| rule.toll_last[0] = -1,
    ];
    for (row, spoil) in spoiled.into_iter().enumerate() {
        assert!(load(&land.sim, spoil).is_err(), "row {row}");
    }
    let rule = land.rule();
    assert!(rule.reads_version(2) && !rule.reads_version(1) && !rule.reads_version(3));
}

/// The save is refused as such, before any system builds its rates from the steps.
#[test]
fn a_wrong_step_is_refused_whatever_systems_run() {
    let mut land = Land::new([IMPROVER; 3]);
    let load = |sim: &Simulation| {
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load_with(db, map, &sim.save(), |builder| {
            builder.remove_system("agents.local_rule")
        })
    };
    assert!(load(&land.sim).is_ok());
    land.set_steps([3, 0, 0]);
    let refused = load(&land.sim).err().expect("a step of 3").to_string();
    assert!(refused.contains("step of a lord"), "{refused}");
}

#[test]
fn one_and_eight_workers_count_the_same() {
    let books = |workers: usize| {
        let mut walk = Traveller::loaded(&[]);
        walk.sim.set_workers(workers);
        for _ in 0..8 {
            walk.sim.step().unwrap();
        }
        let rule = walk.sim.world().get::<LocalRule>().clone();
        (rule, walk.sim.world_hash())
    };
    let (rule, hash) = books(1);
    assert!(rule.toll_year.iter().sum::<i64>() > 0);
    assert_eq!((rule, hash), books(8));
}

/// The land of a noble in this nation took that toll this week; the noble.
pub(crate) fn take_in_a_nobles_land(sim: &mut Simulation, nation: usize, toll: i64) -> i32 {
    let services = &sim.context().services;
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let nobles = sim.world().get::<NobleState>();
    let first = nodes.level_start(WorldLevel::Region);
    let regions = first..first + nodes.level_count(WorldLevel::Region);
    let own = regions.filter(|&region| banks.nation_of(nodes, region) == nation as i32);
    let mut held = own.filter_map(|region| Some((region, holder_of(nodes, nobles, region)?)));
    let noble = held.find(|&(_, house)| nodes.level_of(house) != WorldLevel::Nation);
    let (region, house) = noble.expect("a noble's land");
    let town = nodes.core[region as usize] as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<LocalRule>().toll_week[town] = toll;
    house
}

/// Production comes before the parts are paid: what the treasury holds over its floor is a toll of
/// the player, and three tenths of it are the lord's.
#[test]
fn the_crown_takes_no_metal_for_the_lords_part() {
    for permille in [500, 0] {
        let mut crown = crown(&[&format!("mint.wallet_floor_permille,{permille}")]);
        crown.set_gap(300_000);
        crown.stage(&[(Mid, 40)]);
        let target = crown.wallet() - crown.excess();
        let floor = target * permille / 1_000;
        crown.set_excess(floor - target + 100_000);
        let house = take_in_a_nobles_land(&mut crown.sim, crown.nation, 100_000);
        crown.produce();
        assert_eq!(crown.paid(), 8 * 8_000, "a floor of {permille}");
        run_alone(&mut TollParts, crown.sim.context_mut()).unwrap();
        let paid = parts(crown.sim.world().journal.records());
        let part = (wallet(crown.nation), Account::Noble(house), 30_000);
        assert_eq!(paid, [part], "a floor of {permille}");
        assert_eq!(crown.wallet(), floor + 6_000);
    }
}

/// The crown's metal takes the wallet down to the lord's part; the subsidies paid after it take
/// nothing out of that.
#[test]
fn no_subsidy_comes_out_of_the_lords_part() {
    let mut crown = crown(&[
        "mint.wallet_floor_permille,0",
        "bank.state_reserve_target_permille,0",
        "state.subsidy_share_permille,1000",
    ]);
    crown.set_gap(400_000);
    crown.stage(&[(Mid, 40)]);
    crown.set_excess(30 * 8_000 + 90_000);
    assert_eq!(crown.wallet(), crown.excess(), "no target");
    let house = take_in_a_nobles_land(&mut crown.sim, crown.nation, 300_000);
    let base = |&good: &i32| GoodId(good).base_index();
    let before = crown.goods_made_before_the_mine();
    let before: BTreeSet<i32> = before.iter().map(base).collect();
    let world = &mut crown.sim.context_mut().world;
    let goods = 0..world.get::<MarketStore>().good_base_price.len() as i32;
    let policy = |good| SubsidyPolicy {
        nation: crown.nation as i32,
        good,
        end_year: 9_999,
    };
    let after = goods.filter(|good| !before.contains(&base(good)));
    world.get_mut::<DevelopmentState>().subsidies = after.map(policy).collect();
    crown.produce();
    assert_eq!(crown.paid(), 30 * 8_000);
    assert_eq!(crown.wallet(), 90_000);
    let development = crown.sim.world().get::<DevelopmentState>();
    let left = development.subsidy_left[crown.nation];
    assert_eq!(left, 30 * 8_000 / 52, "a subsidy was open");
    run_alone(&mut TollParts, crown.sim.context_mut()).unwrap();
    let paid = parts(crown.sim.world().journal.records());
    let part = (wallet(crown.nation), Account::Noble(house), 90_000);
    assert_eq!(paid, [part]);
}

#[test]
fn the_crown_asks_its_mines_for_nothing_on_the_lords_part() {
    let dug = [0, 300_000].map(|coins| {
        let mut crown = slack_market(4_000_000, coins);
        take_in_a_nobles_land(&mut crown.sim, crown.nation, 1_000_000);
        crown.produce();
        assert_eq!(crown.paid(), 0);
        crown.dug()
    });
    assert_eq!(dug[0], dug[1]);
}

/// The mint bids after the parts were paid.
#[test]
fn the_mint_holds_nothing_back() {
    let paid = [0, 100_000].map(|toll| {
        let mut crown = crown(&[]);
        crown.set_gap(300_000);
        crown.set_spendable(30_000);
        take_in_a_nobles_land(&mut crown.sim, crown.nation, toll);
        let mid = crown.solith(Mid);
        crown.offer(mid, 7_000, 50);
        crown.bid();
        crown.paid()
    });
    assert_eq!(paid, [28_000; 2]);
}

#[test]
fn the_cap_of_the_subsidies_leaves_the_part_out() {
    let mut land = Land::new([IMPROVER; 3]);
    land.treasuries(1_000_000);
    land.take(&[(MIDDLE, 1_000_000)]);
    let policy = SubsidyPolicy {
        nation: 0,
        good: 0,
        end_year: 9_999,
    };
    land.world().get_mut::<DevelopmentState>().subsidies = vec![policy];
    run_alone(&mut ProductionSystem, land.sim.context_mut()).unwrap();
    let share = land.sim.context().services.database.config.subsidy_share;
    let left = land.world().get::<DevelopmentState>().subsidy_left[0];
    assert_eq!(left, share.mul_int(700_000) / 52);
}
