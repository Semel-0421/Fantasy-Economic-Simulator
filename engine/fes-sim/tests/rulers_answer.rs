//! How rulers answer a discontent people (regional guilds design 8.5, DC6; plan Q-o).
use crate::common::assert_saved_and_loaded;
use crate::common::bank_kit::NATION;
use crate::common::fiscal::set_short;
use crate::common::land::{node, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::lord_relief::Fief;
use crate::lord_toll::Land;
use crate::royal_vote::Realm;
use fes_core::WorldLevel;
use fes_sim::agents::discontent::{restless, Discontent};
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::economy::HouseholdState;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Simulation, WorldState};

const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
const MATCHER: u8 = 2;
/// What a house of these worlds keeps.
const KEEP: i64 = 39_000;
/// The voters beside the king, for neither side.
const OTHERS: [(i64, i32); 1] = [(1_000, 0)];

fn set_figure(world: &mut WorldState, place: i32, figure: i32) {
    world.get_mut::<Discontent>().figure[place as usize] = figure;
}

fn set_all(world: &mut WorldState, figure: i32) {
    world.get_mut::<Discontent>().figure.fill(figure);
}

fn set_tax(rule: &mut LocalRule, house: i32, year: i64, last: i64) {
    rule.tax_year[house as usize] = year;
    rule.tax_last[house as usize] = last;
}

#[test]
fn an_improver_relieves_a_discontent_place() {
    let mut fief = Fief::of(IMPROVER);
    fief.rule_mut().supply_last.fill(1_000);
    let [west, village, middle] = [WEST, VILLAGE, MIDDLE].map(|place| fief.at(place));
    set_figure(fief.world(), west, 300);
    set_figure(fief.world(), village, 301);
    set_figure(fief.world(), middle, 301);
    assert_eq!(fief.review(), [0, 1, 1, 0, 0, 0]);
    set_figure(fief.world(), middle, 300);
    assert_eq!(fief.review(), [0, 2, 0, 0, 0, 0]);
    assert_eq!(fief.review(), [0, 2, 0, 0, 0, 0], "no more than he may");
    fief.purses(KEEP - 1);
    assert_eq!(fief.review(), [0, 1, 0, 0, 0, 0], "nor from his keep");
    let mut fief = Fief::of(EXTRACTOR);
    set_all(fief.world(), 1_000);
    assert_eq!(fief.review(), [0; 6], "an extractor gives nothing");
}

#[test]
fn an_improver_holds_the_toll_while_his_cities_are_restless() {
    let mut land = Land::new([IMPROVER; 3]);
    let [west, middle] = [WEST, MIDDLE].map(|place| node(&land.sim, place));
    set_figure(land.world(), west, 300);
    set_figure(land.world(), middle, 301);
    assert_eq!(land.review(), [1, 0, 1], "with empty purses");
    set_figure(land.world(), west, 301);
    assert_eq!(land.review(), [1, 0, 2]);
    land.treasuries(0);
    land.purse(KEEP);
    assert_eq!(land.review(), [0, -1, 1], "he may still lower it");
}

/// The mean counts each city once, however many live there.
#[test]
fn an_improver_king_votes_for_no_higher_toll_then() {
    let mut realm = Realm::new(IMPROVER);
    let cities = cities_of(&realm.sim, NATION as i32);
    let people = realm.world().get_mut::<HouseholdState>();
    people.population[cities[0] as usize] += 1_000_000;
    set_short(&mut realm.sim, NATION, 1_000);
    let mut left = 300 * cities.len() as i32;
    for &city in &cities {
        set_figure(realm.world(), city, left.min(1_000));
        left -= left.min(1_000);
    }
    let steps = |realm: &Realm| {
        let policy = realm.policy();
        (policy.toll_step[NATION], policy.license_price_step[NATION])
    };
    realm.review(1, &OTHERS);
    assert_eq!(steps(&realm), (1, 1), "300 on the mean");
    set_figure(realm.world(), *cities.last().unwrap(), 1);
    realm.review(2, &OTHERS);
    assert_eq!(steps(&realm), (1, 2), "licences are no toll");
    set_short(&mut realm.sim, NATION, 0);
    realm.review(3, &OTHERS);
    assert_eq!(steps(&realm), (0, 1), "he may still vote for a lower one");
}

fn cities_of(sim: &Simulation, nation: i32) -> Vec<i32> {
    let s = &sim.context().services;
    let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    let first = nodes.level_start(WorldLevel::City);
    let cities = first..first + nodes.level_count(WorldLevel::City);
    cities
        .filter(|&city| banks.nation_of(nodes, city) == nation)
        .collect()
}

#[test]
fn an_extractor_turns_when_tax_falls_more_than_the_toll_brings() {
    for (tax, step) in [(700, -1), (900, 1), (800, 0)] {
        let mut land = Land::new([EXTRACTOR; 3]);
        land.incomes(400, 200);
        for house in land.houses {
            set_tax(land.rule_mut(), house, tax, 1_000);
        }
        assert_eq!(land.review(), [step; 3], "tax {tax}");
    }
}

#[test]
fn so_does_an_extractor_king() {
    for (tax, step) in [(700, -1), (900, 1)] {
        let mut realm = Realm::new(EXTRACTOR);
        let (king, noble) = (realm.king, realm.nobles[0]);
        let rule = realm.rule_mut();
        rule.vote_dir[NATION] = 1;
        (rule.gate_income_year[NATION], rule.gate_income_last[NATION]) = (200, 0);
        set_tax(rule, king, tax, 1_000);
        set_tax(rule, noble, 1_800 - tax, 1_000);
        assert_eq!(realm.review(1, &OTHERS), step, "tax {tax}");
        assert_eq!(realm.rule().vote_dir[NATION], step as i8);
    }
}

/// The house gets this in tax in the week `turn`, before anyone reviews the year.
fn taxed(land: &mut Land, turn: i32, coins: i64) {
    set_turn(&mut land.sim, turn);
    let (people, house) = (node(&land.sim, MIDDLE), Account::Noble(land.houses[1]));
    let (people, world) = (Account::Households(people), land.world());
    transfer(
        world,
        Account::Genesis,
        people,
        coins,
        TransferKind::Seeding,
    );
    let paid = transfer(world, people, house, coins, TransferKind::Tax);
    assert_eq!(paid, coins);
    land.sim.step().unwrap();
}

/// The yearly tax is paid in the first week of the next year, before the review.
#[test]
fn the_review_reads_two_whole_years_of_tax() {
    for (second, step) in [(950, 1), (951, 2), (949, 0)] {
        let mut land = Land::with(&["agents.local_rule"], [EXTRACTOR; 3]);
        let books = |land: &Land| {
            let (rule, house) = (land.sim.world().get::<LocalRule>(), land.houses[1]);
            (rule.tax_year[house as usize], rule.tax_last[house as usize])
        };
        taxed(&mut land, 52, 1_000);
        assert_eq!((books(&land), land.steps()[1]), ((0, 1_000), 1));
        taxed(&mut land, 60, 50);
        assert_eq!(books(&land), (50, 1_000));
        assert_saved_and_loaded(&land.sim);
        taxed(&mut land, 104, second);
        assert_eq!((books(&land), land.steps()[1]), ((0, 50 + second), step));
    }
}

#[test]
fn a_matcher_is_as_before() {
    let mut land = Land::new([MATCHER; 3]);
    land.set_steps([0, 1, 1]);
    set_all(land.world(), 1_000);
    land.rule_mut().tax_last.fill(1_000);
    assert_eq!(land.review(), [1, 0, 0]);
    let mut fief = Fief::of(MATCHER);
    set_all(fief.world(), 1_000);
    assert_eq!(fief.review(), [0; 6]);
    let mut realm = Realm::new(MATCHER);
    set_short(&mut realm.sim, NATION, 1_000);
    set_all(realm.world(), 1_000);
    realm.rule_mut().tax_last.fill(1_000);
    assert_eq!(realm.review(1, &OTHERS), 0);
}

/// Nor do its villages count.
#[test]
fn a_territory_without_a_city_is_not_restless() {
    let mut land = Land::new([IMPROVER; 3]);
    set_all(land.world(), 1_000);
    let ctx = land.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let rules = &ctx.services.database.config.regional;
    let middle = node(&land.sim, MIDDLE);
    let region = |city| nodes.ancestor_at(city, WorldLevel::Region);
    let all = restless(&ctx.world, nodes, rules, region);
    assert_eq!(Vec::from_iter(all), land.regions.map(|r| r as i32));
    let none_there = |city| if city == middle { -1 } else { region(city) };
    let others = restless(&ctx.world, nodes, rules, none_there);
    let [west, _, east] = land.regions.map(|r| r as i32);
    assert_eq!(Vec::from_iter(others), [west, east]);
    for city in [WEST, MIDDLE, EAST].map(|place| node(&land.sim, place)) {
        set_figure(land.world(), city, 0);
    }
    assert_eq!(land.review(), [1; 3]);
}

#[test]
fn a_save_with_a_tax_there_cannot_be_is_refused() {
    let land = Land::new([IMPROVER; 3]);
    let loads = |spoil: fn(&mut LocalRule)| {
        let services = &land.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let mut copy = Simulation::load(db.clone(), map.clone(), &land.sim.save()).unwrap();
        spoil(copy.context_mut().world.get_mut::<LocalRule>());
        Simulation::load(db, map, &copy.save()).is_ok()
    };
    assert!(loads(|rule| rule.tax_year[0] = 1));
    assert!(!loads(|rule| rule.tax_year[0] = -1));
    assert!(!loads(|rule| rule.tax_last[0] = -1));
}
