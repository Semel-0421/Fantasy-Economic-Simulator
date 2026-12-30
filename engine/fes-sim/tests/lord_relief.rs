//! What a house forgoes of its share of the tax at its place (dispositions design G3, plan P-o).
use crate::common::build_sample;
use crate::common::fiscal::{systems_of, turn_records, wallet};
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use fes_core::RouteTerrain;
use fes_data::config::{DispositionRules, RegionalRules};
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::dispositions::{Dispositions, Ruling};
use fes_sim::agents::intermediation::Debt;
use fes_sim::agents::local_rule::relief::{relief_move, relieved, ReliefFacts};
use fes_sim::agents::local_rule::{keep, LocalRule, LocalRuleSystem};
use fes_sim::agents::nobles::collect_tax;
use fes_sim::agents::{ContractTable, FacilityTable, IncomeTaxState, NobleState};
use fes_sim::economy::{HouseholdCash, HouseholdState};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::RouteTable;
use fes_sim::{Simulation, WorldState};

const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
const MATCHER: u8 = 2;
const MIDDLE_VILLAGE: &str = "x_n1_r2_c1_v1";
const EAST_VILLAGE: &str = "x_n2_r1_c1_v1";
const PLACES: [&str; 6] = [WEST, VILLAGE, MIDDLE, MIDDLE_VILLAGE, EAST, EAST_VILLAGE];
/// The king takes a tenth everywhere, the house of the city a fifth, that of a village a fifth.
const SHARES: [&str; 3] = [
    "noble.royal_share_permille,100",
    "noble.city_share_permille,200",
    "noble.village_share_permille,200",
];
/// A house keeps three quarters of it.
const INCOME: i64 = 52_000;
const KEEP: i64 = 39_000;

/// Six places, each with a house; West City and East City belong to their kings.
pub(crate) struct Fief {
    pub(crate) sim: Simulation,
}

impl Fief {
    fn new(kept: &[&str]) -> Self {
        Self {
            sim: systems_of(&LandMap::new(&SHARES), kept),
        }
    }

    /// Of one type, every place in need.
    pub(crate) fn of(kind: u8) -> Self {
        let mut fief = Self::new(&[]);
        fief.world().get_mut::<Dispositions>().ruling.fill(kind);
        fief.rule_mut().income_last.fill(INCOME);
        fief.rule_mut().supply_last.fill(899);
        fief.purses(KEEP);
        let config = &fief.sim.context().services.database.config;
        assert_eq!(keep(fief.sim.world(), config, fief.at(VILLAGE)), KEEP);
        fief
    }

    pub(crate) fn at(&self, place: &str) -> i32 {
        node(&self.sim, place)
    }

    pub(crate) fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    pub(crate) fn rule_mut(&mut self) -> &mut LocalRule {
        self.world().get_mut::<LocalRule>()
    }

    pub(crate) fn purses(&mut self, coins: i64) {
        self.world().get_mut::<NobleState>().cash.fill(coins);
    }

    fn set_step(&mut self, place: &str, step: i8) {
        let place = self.at(place) as usize;
        self.rule_mut().relief_step[place] = step;
    }

    fn steps(&self) -> [i8; 6] {
        let steps = &self.sim.world().get::<LocalRule>().relief_step;
        PLACES.map(|place| steps[self.at(place) as usize])
    }

    pub(crate) fn review(&mut self) -> [i8; 6] {
        set_turn(&mut self.sim, 52);
        run_alone(&mut LocalRuleSystem, self.sim.context_mut()).unwrap();
        self.steps()
    }

    /// Raises 1,000 from the people of `place`: what they paid, and to whom.
    fn tax(&mut self, place: &str) -> (i64, Vec<(Account, i64)>) {
        let place = self.at(place);
        self.world().get_mut::<HouseholdCash>().cash[place as usize] += 10_000;
        let first = self.sim.world().journal.records().len();
        let ctx = self.sim.context_mut();
        let payer = Account::Households(place);
        let paid = collect_tax(&mut ctx.world, &ctx.services, place, payer, 1_000);
        let records = &self.sim.world().journal.records()[first..];
        assert_eq!(records.iter().map(|r| r.amount).sum::<i64>(), paid);
        let rows = records.iter().filter(|r| r.payer == payer);
        (paid, rows.map(|r| (r.payee, r.amount)).collect())
    }
}

#[test]
fn the_payer_keeps_what_the_house_forgoes() {
    let mut fief = Fief::new(&[]);
    let [king, city, village] = ["x_n1", MIDDLE, MIDDLE_VILLAGE].map(|place| fief.at(place));
    let noble = Account::Noble;
    let split = |own| {
        let lords = [(noble(king), 100), (noble(city), 200)];
        Vec::from_iter(
            lords
                .into_iter()
                .chain([(noble(village), own), (wallet(0), 500)]),
        )
    };
    assert_eq!(fief.tax(MIDDLE_VILLAGE), (1_000, split(200)));
    fief.set_step(MIDDLE_VILLAGE, 1);
    assert_eq!(fief.tax(MIDDLE_VILLAGE), (950, split(150)));
    fief.set_step(MIDDLE_VILLAGE, 2);
    // Relief is given by the house of the place alone, so that of its city changes nothing here.
    fief.set_step(MIDDLE, 2);
    assert_eq!(fief.tax(MIDDLE_VILLAGE), (900, split(100)));
    let split = vec![(noble(king), 100), (noble(city), 100), (wallet(0), 700)];
    assert_eq!(fief.tax(MIDDLE), (900, split));
}

/// Whole coins: what is forgone is rounded down.
#[test]
fn a_share_is_relieved_by_quarters_up_to_half() {
    let rules = DispositionRules::default();
    let left = |share| [0, 1, 2].map(|step| relieved(share, step, &rules));
    assert_eq!(left(200), [200, 150, 100]);
    assert_eq!(left(7), [7, 6, 4]);
    assert_eq!(left(1), [1; 3]);
    assert_eq!(left(0), [0; 3]);
}

#[test]
fn the_kings_share_everywhere_is_untouched() {
    let mut fief = Fief::new(&[]);
    let (king, village) = (Account::Noble(fief.at("x_n1")), fief.at(VILLAGE));
    fief.set_step(WEST, 2);
    // His city: a tenth as king, and half of a fifth as its lord.
    let split = vec![(king, 100), (king, 100), (wallet(0), 700)];
    assert_eq!(fief.tax(WEST), (900, split));
    let split = [(king, 100), (king, 200), (Account::Noble(village), 200)];
    let split = Vec::from_iter(split.into_iter().chain([(wallet(0), 500)]));
    assert_eq!(fief.tax(VILLAGE), (1_000, split));
}

#[test]
fn each_ruler_moves_by_need() {
    let facts = ReliefFacts {
        supply_permille: 899,
        figure: 0,
        covers_keep: true,
        own: 1,
        neighbours: (0, 0),
    };
    let fed = ReliefFacts {
        supply_permille: 900,
        ..facts
    };
    let poor = ReliefFacts {
        covers_keep: false,
        ..facts
    };
    let beside = |neighbours| ReliefFacts {
        neighbours,
        ..facts
    };
    let rows = [
        (Ruling::Improver, facts, 1),
        (Ruling::Improver, fed, -1),
        (Ruling::Improver, poor, -1),
        (Ruling::Extractor, facts, -1),
        (Ruling::Matcher, beside((3, 2)), 1),
        (Ruling::Matcher, beside((1, 2)), -1),
        (Ruling::Matcher, facts, 0),
    ];
    let (rules, regional) = (DispositionRules::default(), RegionalRules::default());
    for (kind, facts, moved) in rows {
        assert_eq!(
            relief_move(kind, facts, &rules, &regional),
            moved,
            "{kind:?} {facts:?}"
        );
    }
}

#[test]
fn improvers_give_while_their_place_is_in_need() {
    let mut fief = Fief::of(IMPROVER);
    assert_eq!(fief.review(), [1; 6]);
    assert_eq!(fief.review(), [2; 6]);
    assert_eq!(fief.review(), [2; 6], "half at most");
    let village = fief.at(VILLAGE) as usize;
    fief.rule_mut().supply_last[village] = 900;
    assert_eq!(
        fief.review(),
        [2, 1, 2, 2, 2, 2],
        "each place by its own need"
    );
    fief.purses(KEEP - 1);
    assert_eq!(fief.review(), [1, 0, 1, 1, 1, 1]);
    assert_eq!(fief.review(), [0; 6]);
    assert_eq!(fief.review(), [0; 6], "nothing at least");
}

#[test]
fn extractors_take_it_back() {
    let mut fief = Fief::of(EXTRACTOR);
    assert_eq!(fief.review(), [0; 6]);
    fief.rule_mut().relief_step.fill(2);
    assert_eq!(fief.review(), [1; 6]);
    assert_eq!(fief.review(), [0; 6]);
}

/// Matchers with ways from West to Middle and to East, and back; the other ways end where they start.
fn matchers(ways: RouteTerrain) -> Fief {
    let mut fief = Fief::of(MATCHER);
    let [west, middle, east, village] = [WEST, MIDDLE, EAST, VILLAGE].map(|place| fief.at(place));
    let routes = fief.sim.context_mut().services.get_mut::<RouteTable>();
    let ends = [(west, middle), (west, east), (middle, west), (east, west)];
    let ends = ends
        .into_iter()
        .chain(std::iter::repeat((village, village)));
    let rows = routes.from.iter_mut().zip(&mut routes.to);
    rows.zip(ends)
        .for_each(|((from, to), end)| (*from, *to) = end);
    routes.terrain.fill(ways as u8);
    fief
}

#[test]
fn matchers_look_at_the_places_at_the_other_end_of_their_roads() {
    let mut fief = matchers(RouteTerrain::Road);
    fief.set_step(MIDDLE, 2);
    fief.set_step(VILLAGE, 1);
    // All go by the steps as they stood before: West up to Middle's, Middle down to West's.
    assert_eq!(fief.review(), [1, 1, 1, 0, 0, 0]);
}

#[test]
fn matchers_look_over_water_but_not_along_trails() {
    for (ways, west) in [(RouteTerrain::Sea, 1), (RouteTerrain::Trail, 0)] {
        let mut fief = matchers(ways);
        fief.set_step(MIDDLE, 2);
        assert_eq!(fief.review()[0], west, "{ways:?}");
    }
}

/// A place without people has no step of its own to look at.
#[test]
fn a_matcher_looks_at_ruled_places_alone() {
    let west = |people: bool| {
        let mut fief = matchers(RouteTerrain::Road);
        fief.set_step(WEST, 1);
        fief.set_step(MIDDLE, 2);
        let east = fief.at(EAST) as usize;
        if !people {
            fief.world().get_mut::<HouseholdState>().population[east] = 0;
        }
        fief.review()[0]
    };
    assert_eq!((west(true), west(false)), (1, 2));
}

#[test]
fn a_place_without_people_stands_still() {
    for kind in [IMPROVER, EXTRACTOR, MATCHER] {
        let mut fief = Fief::of(kind);
        fief.rule_mut().relief_step.fill(1);
        fief.rule_mut().income_last.fill(0);
        fief.world().get_mut::<HouseholdState>().population.fill(0);
        assert_eq!(fief.review(), [1; 6], "type {kind}");
    }
}

/// The people count their year anew before the houses review it.
#[test]
fn a_year_of_need_is_kept_for_the_review() {
    let mut fief = Fief::new(&["agents.households", "agents.local_rule"]);
    fief.world().get_mut::<Dispositions>().ruling.fill(IMPROVER);
    fief.rule_mut().income_last.fill(0);
    let village = fief.at(VILLAGE) as usize;
    let people = fief.world().get_mut::<HouseholdState>();
    people.necessity_wanted[village] = 1_000;
    people.necessity_met[village] = 899;
    let supply = |fief: &Fief| fief.sim.world().get::<LocalRule>().supply_last[village];
    set_turn(&mut fief.sim, 50);
    fief.sim.step().unwrap();
    assert_eq!(supply(&fief), 1_000, "the year is not over");
    fief.sim.step().unwrap();
    assert_eq!((supply(&fief), fief.steps()), (899, [0; 6]));
    fief.sim.step().unwrap();
    let people = fief.sim.world().get::<HouseholdState>();
    assert_eq!(people.necessity_wanted[village], 0);
    assert_eq!((supply(&fief), fief.steps()), (899, [0, 1, 0, 0, 0, 0]));
}

fn debts(sim: &Simulation) -> &[Debt] {
    &sim.world().get::<ContractTable>().intermediation.debts
}

fn taxes(sim: &Simulation) -> Vec<Record> {
    let mut records = turn_records(sim);
    records.retain(|record| record.kind == TransferKind::Tax);
    records
}

/// The whole tax week: what a house forgoes is owed by nobody, now or later.
#[test]
fn relief_leaves_no_debt() {
    let raised = |step: i8| {
        let mut fief = Fief::new(&["agents.income_tax"]);
        fief.rule_mut().relief_step.fill(step);
        let village = fief.at(VILLAGE) as usize;
        // The books of the tax open in the week before.
        set_turn(&mut fief.sim, 51);
        fief.sim.step().unwrap();
        fief.world().get_mut::<HouseholdCash>().cash[village] += 100_000;
        fief.sim.step().unwrap();
        let paid = taxes(&fief.sim);
        assert!(debts(&fief.sim).is_empty());
        fief.sim.step().unwrap();
        assert_eq!(taxes(&fief.sim), []);
        let house = Account::Noble(village as i32);
        let own = paid.iter().filter(|r| r.payee == house);
        let own: i64 = own.map(|r| r.amount).sum();
        (paid.iter().map(|r| r.amount).sum::<i64>(), own)
    };
    let ((whole, share), (less, half)) = (raised(0), raised(2));
    assert_eq!(half, share - share / 2);
    assert!(share > 0 && less < whole);
}

/// The yearly tax of a workshop that no company owns.
#[test]
fn a_workshop_with_a_profit_pays_less_and_owes_nothing() {
    let raised = |step: i8| {
        let mut fief = Fief::new(&["agents.income_tax"]);
        fief.rule_mut().relief_step.fill(step);
        let village = fief.at(VILLAGE);
        let facilities = fief.sim.world().get::<FacilityTable>();
        let mut own = (0..facilities.count()).filter(|&f| facilities.node[f] == village);
        let workshop = own.next().expect("a workshop in the village");
        set_turn(&mut fief.sim, 51);
        fief.sim.step().unwrap();
        fief.world().get_mut::<FacilityTable>().cash[workshop] += 100_000;
        fief.sim.step().unwrap();
        let mut paid = taxes(&fief.sim);
        paid.retain(|r| r.payer == Account::Facility(workshop as i32));
        assert!(debts(&fief.sim).is_empty());
        let world = fief.sim.world();
        let left = world.get::<FacilityTable>().cash[workshop];
        let books = world.get::<IncomeTaxState>();
        assert_eq!(
            books.facility_profit(workshop, left),
            0,
            "the year is closed"
        );
        fief.sim.step().unwrap();
        assert_eq!(taxes(&fief.sim), []);
        let house = Account::Noble(village);
        let own = paid.iter().filter(|r| r.payee == house);
        let own: i64 = own.map(|r| r.amount).sum();
        (paid.iter().map(|r| r.amount).sum::<i64>(), own)
    };
    let ((whole, share), (less, half)) = (raised(0), raised(2));
    assert_eq!(half, share - share / 2);
    assert_eq!(whole - less, share - half);
    assert!(share > 0);
}

/// The quarterly tax of companies is split by allotment, which knows no relief.
#[test]
fn trading_companies_pay_as_before() {
    let paid = |step: i8| {
        let mut sim = build_sample(&[]);
        let rule = sim.context_mut().world.get_mut::<LocalRule>();
        rule.relief_step.fill(step);
        let mut paid = Vec::new();
        for _ in 0..14 {
            sim.step().unwrap();
            paid.extend(turn_records(&sim));
            // Relief also lowers the figure of discontent, by which more of a tax is collected.
            let world = &mut sim.context_mut().world;
            world.get_mut::<Discontent>().figure.fill(0);
        }
        use TransferKind::{CompanyTax, CompanyTaxDistribution};
        paid.retain(|r| matches!(r.kind, CompanyTax | CompanyTaxDistribution));
        paid
    };
    let before = paid(0);
    assert!(!before.is_empty());
    assert_eq!(paid(2), before);
}

#[test]
fn a_save_with_relief_there_cannot_be_is_refused() {
    let mut fief = Fief::new(&["agents.local_rule"]);
    let village = fief.at(VILLAGE) as usize;
    fief.set_step(VILLAGE, 2);
    fief.rule_mut().supply_last[village] = 640;
    let load = |spoil: fn(&mut LocalRule, usize)| {
        let services = &fief.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let mut copy = Simulation::load(db.clone(), map.clone(), &fief.sim.save())?;
        spoil(copy.context_mut().world.get_mut::<LocalRule>(), village);
        Simulation::load(db, map, &copy.save())
    };
    let loaded = load(|_, _| {}).expect("load");
    let (saved, there) = (fief.sim.world(), loaded.world());
    assert_eq!(there.get::<LocalRule>(), saved.get::<LocalRule>());
    assert!(load(|rule, place| rule.relief_step[place] = 3).is_err());
    assert!(load(|rule, place| rule.relief_step[place] = -1).is_err());
    assert!(load(|rule, place| rule.supply_last[place] = -1).is_err());
}
