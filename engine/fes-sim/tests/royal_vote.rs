//! What houses lend their state and how they and the king vote (dispositions design G8, G9, G14 and
//! G15, plan P-n).
use crate::common::bank_kit::{issue, refs, with, NATION};
use crate::common::fiscal::*;
use crate::common::land::LandMap;
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_data::{RoadGrade, SimulationConfig};
use fes_sim::agents::bond_desk::{allotment, raise};
use fes_sim::agents::credit::{BondOffers, BondTable};
use fes_sim::agents::dispositions::{Dispositions, Ruling};
use fes_sim::agents::investing::{self, house_holder};
use fes_sim::agents::local_rule::{keep, LocalRule};
use fes_sim::agents::policy::{LobbyEntry, PolicyState};
use fes_sim::agents::policy_system::{stance, PolicySystem, Stance, VoteFacts, POLICY_TOLLS};
use fes_sim::agents::splendour::{Host, Splendour};
use fes_sim::agents::state_projects::{project_share, StateProjectSystem};
use fes_sim::agents::{AssetMarkets, DevelopmentState, NobleState};
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::state_loans::StateLoan;
use fes_sim::economy::HouseholdState;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{TileGround, TileRoads, TileWorks, WorkHolder, WorkKind};
use fes_sim::{Simulation, WorldState};

const NATION_ID: i32 = NATION as i32;
const STATE: i32 = !NATION_ID;
pub(crate) const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
pub(crate) const MATCHER: u8 = 2;
const ALL: [u8; 3] = [IMPROVER, EXTRACTOR, MATCHER];
/// Groups have no say: only what is lobbied, houses and kings count.
pub(crate) const QUIET: [&str; 4] = [
    "policy.asset_weight_permille,0",
    "policy.influence_per_job,0",
    "policy.npc_lobby_share_permille,0",
    "policy.lobby_weight_permille,1000",
];
/// A house keeps three quarters of it.
const INCOME: i64 = 52_000;
const KEEP: i64 = 39_000;

/// A nation alone on its continent. All its houses are of one type, have empty purses, hold what
/// they have invested and have no road left to pave.
pub(crate) struct Realm {
    pub(crate) sim: Simulation,
    pub(crate) king: i32,
    /// Two nobles who invest in the year's first week.
    pub(crate) nobles: [i32; 2],
}

impl Realm {
    pub(crate) fn new(kind: u8) -> Self {
        Self::of(build_sample(&QUIET), kind)
    }

    pub(crate) fn of(mut sim: Simulation, kind: u8) -> Self {
        let r = refs(&sim);
        let king = r.banks.nation_node(r.nodes, NATION_ID);
        let nobles = sim.world().get::<NobleState>();
        let own = |&n: &i32| n != king && r.banks.nation_of(r.nodes, n) == NATION_ID;
        let houses: Vec<i32> = nobles.houses(r.nodes).filter(own).collect();
        let mut first = houses.iter().copied().filter(|n| n % 13 == 0);
        let nobles = std::array::from_fn(|_| first.next().expect("two houses of one week"));
        let world = &mut sim.context_mut().world;
        let types = world.get_mut::<Dispositions>();
        types.ruling.fill(kind);
        types.house.fill(0);
        world.get_mut::<AssetMarkets>().expectation.fill(0);
        let mut realm = Self { sim, king, nobles };
        for house in houses.into_iter().chain([king]) {
            realm.fill(house, 0);
        }
        realm.pave();
        realm
    }

    /// Every road that is not paved becomes a stretch nobody holds.
    fn pave(&mut self) {
        let ctx = self.sim.context_mut();
        let ground = TileGround::of(&ctx.services).unwrap();
        let (works, roads) = ctx.world.get2_mut::<TileWorks, TileRoads>();
        let open = |&tile: &u32| roads.grade(tile as usize) == RoadGrade::Road;
        let tiles = (0..roads.now().len() as u32).filter(open).collect();
        let ends = (self.king, self.king);
        works.begin(ground.work(WorkKind::Paving, tiles, WorkHolder::Nobody, ends, 0));
        works.finish(works.count() - 1, roads);
    }

    pub(crate) fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    pub(crate) fn rule(&self) -> &LocalRule {
        self.sim.world().get::<LocalRule>()
    }

    pub(crate) fn rule_mut(&mut self) -> &mut LocalRule {
        self.world().get_mut::<LocalRule>()
    }

    pub(crate) fn ruled(&mut self, house: i32, kind: u8) {
        self.world().get_mut::<Dispositions>().ruling[house as usize] = kind;
    }

    /// Leaves `coins` in the house's purse, the change counted as issued.
    fn fill(&mut self, house: i32, coins: i64) {
        let purse = &mut self.world().get_mut::<NobleState>().cash[house as usize];
        let had = std::mem::replace(purse, coins);
        issue(&mut self.sim, coins - had);
    }

    /// The nobles keep `KEEP` and have that much above it.
    fn spare(&mut self, spare: [i64; 2]) {
        for (house, spare) in self.nobles.into_iter().zip(spare) {
            self.rule_mut().income_last[house as usize] = INCOME;
            let config = &self.sim.context().services.database.config;
            assert_eq!(keep(self.sim.world(), config, house), KEEP);
            self.fill(house, KEEP + spare);
        }
    }

    fn invest(&mut self, turn: i32) {
        set_turn(&mut self.sim, turn);
        investing::step(self.sim.context_mut());
    }

    /// The king left the treasury `after_king` short of its target, and `now` is lacking.
    fn short(&mut self, after_king: i64, now: i64) {
        self.rule_mut().short_after_king[NATION] = after_king;
        set_short(&mut self.sim, NATION, now);
    }

    /// Lets the houses invest while the king leaves the treasury that short: what each noble has on
    /// offer for the state's bonds, and what it lent.
    fn help(&mut self, short: i64) -> [(i64, i64); 2] {
        self.short(short, short);
        self.helped()
    }

    fn helped(&mut self) -> [(i64, i64); 2] {
        self.invest(0);
        let offers = &self.sim.context().services.get::<BondOffers>().nobles_state;
        self.nobles.map(|house| {
            let lent = |loan: &&StateLoan| loan.lender == Account::Noble(house);
            let loans = self.rule().loans.iter().filter(lent);
            (offers[house as usize], loans.map(|l| l.principal).sum())
        })
    }

    /// The review of that year: what is lobbied for (1), against (-1) or for neither side of the
    /// tolls counts as the votes of all others. The toll step it leaves.
    pub(crate) fn review(&mut self, year: i32, others: &[(i64, i32)]) -> i32 {
        lobby(&mut self.sim, NATION_ID, others);
        set_turn(&mut self.sim, 52 * year);
        run_alone(&mut PolicySystem, self.sim.context_mut()).unwrap();
        self.policy().toll_step[NATION]
    }

    pub(crate) fn policy(&self) -> &PolicyState {
        self.sim.world().get::<PolicyState>()
    }
}

fn lobby(sim: &mut Simulation, nation: i32, sums: &[(i64, i32)]) {
    let policy = sim.context_mut().world.get_mut::<PolicyState>();
    let rows = sums.iter().map(|&(amount, direction)| LobbyEntry {
        group: 0,
        nation,
        policy: POLICY_TOLLS,
        base_good: -1,
        direction,
        amount,
    });
    policy.lobbying.extend(rows);
}

/// A free loan of a house of the nation.
fn loan(house: i32, principal: i64) -> StateLoan {
    StateLoan {
        nation: NATION_ID,
        lender: Account::Noble(house),
        principal,
        interest: 0,
        bears_interest: false,
        asked: false,
    }
}

#[test]
fn alone_the_king_reaches_step_three() {
    let mut realm = Realm::new(IMPROVER);
    set_short(&mut realm.sim, NATION, 1_000);
    let steps = [1, 2, 3, 4, 5].map(|year| {
        let tolls = realm.review(year, &[(1_000, 0)]);
        assert_eq!(realm.policy().license_price_step[NATION], tolls);
        assert_eq!(realm.policy().last_influence[NATION], 1_500);
        tolls
    });
    assert_eq!(steps, [1, 2, 3, 3, 3]);
}

#[test]
fn two_thirds_of_the_others_turn_him_back() {
    let against = |votes: i64| {
        let mut realm = Realm::new(IMPROVER);
        set_short(&mut realm.sim, NATION, 1_000);
        realm.review(1, &[(votes, -1), (1_000 - votes, 0)])
    };
    assert_eq!([330, 640, 670].map(against), [1, 0, -1]);
}

#[test]
fn each_king_votes_by_his_facts() {
    let calm = VoteFacts::default();
    let gates = |year, last, last_dir| VoteFacts {
        income: (year, last),
        last_dir,
        ..calm
    };
    let steps = |own_step, other_steps| VoteFacts {
        own_step,
        other_steps,
        ..calm
    };
    let rich = VoteFacts {
        treasury_at_target: true,
        ..calm
    };
    let table = [
        (Ruling::Improver, rich, (-1, -1)),
        (Ruling::Improver, calm, (1, 1)),
        (Ruling::Extractor, gates(0, 0, 0), (1, 1)),
        (Ruling::Extractor, gates(11, 10, 1), (1, 1)),
        (Ruling::Extractor, gates(11, 10, -1), (-1, -1)),
        (Ruling::Extractor, gates(10, 10, 1), (-1, -1)),
        (Ruling::Extractor, gates(9, 10, -1), (1, 1)),
        (Ruling::Matcher, steps(1, (3, 2)), (1, 0)),
        (Ruling::Matcher, steps(1, (1, 2)), (-1, 0)),
        (Ruling::Matcher, steps(-2, (-4, 2)), (0, 0)),
        (Ruling::Matcher, steps(2, (0, 0)), (0, 0)),
    ];
    for (kind, facts, (tolls, licences)) in table {
        let expected = Stance { tolls, licences };
        assert_eq!(stance(kind, facts), expected, "{kind:?} {facts:?}");
    }
}

#[test]
fn an_extractor_turns_when_the_gates_bring_no_more() {
    let mut realm = Realm::new(EXTRACTOR);
    let years = [(5, 0, 1), (9, 5, 2), (9, 9, 1), (4, 9, 2), (3, 4, 1)];
    for (year, (income, last, step)) in (1..).zip(years) {
        let rule = realm.rule_mut();
        rule.gate_income_year[NATION] = income;
        rule.gate_income_last[NATION] = last;
        assert_eq!(realm.review(year, &[(1_000, 0)]), step, "year {year}");
    }
    assert_eq!(realm.rule().vote_dir[NATION], -1);
}

#[test]
fn an_improver_lowers_the_tolls_of_a_full_treasury() {
    let mut realm = Realm::new(IMPROVER);
    set_short(&mut realm.sim, NATION, 0);
    assert_eq!(realm.review(1, &[(1_000, 0)]), -1);
}

#[test]
fn the_matcher_reads_last_years_steps_only() {
    for steps in [[0, 1], [1, 0]] {
        let mut sim = LandMap::new(&QUIET).build();
        let world = &mut sim.context_mut().world;
        world.get_mut::<Dispositions>().ruling.fill(MATCHER);
        world.get_mut::<PolicyState>().toll_step = steps.to_vec();
        for nation in [0, 1] {
            lobby(&mut sim, nation, &[(1_000, 0)]);
        }
        set_turn(&mut sim, 52);
        run_alone(&mut PolicySystem, sim.context_mut()).unwrap();
        let after = &sim.world().get::<PolicyState>().toll_step;
        assert_eq!(*after, [steps[1], steps[0]]);
    }
}

#[test]
fn a_house_that_placed_and_showed_nothing_has_no_voice() {
    // The king, a matcher without neighbours, counts in the whole and pushes nowhere.
    let voiced_after = |place: fn(&mut LocalRule, usize, usize), shown| {
        let mut realm = Realm::new(MATCHER);
        let (house, king) = (realm.nobles[0], realm.king);
        realm.ruled(house, IMPROVER);
        set_short(&mut realm.sim, NATION, 1_000);
        place(realm.rule_mut(), house as usize, king as usize);
        let books = realm.world().get_mut::<Splendour>();
        books.row_mut(Host::House(house)).quarters = [shown, 0, 0, 0];
        let step = realm.review(1, &[(1_000, 0)]);
        (step, realm.policy().last_influence[NATION])
    };
    let voiced = |place| voiced_after(place, 0);
    assert_eq!(voiced(|_, _, _| ()), (0, 1_500));
    assert_eq!(voiced_after(|_, _, _| (), 1), (1, 1_950), "it shone alone");
    let year = voiced(|rule, house, _| rule.placed_sum[house] = 52 * 1_000);
    assert_eq!(year, (1, 3_000), "the average of its year");
    let both = voiced_after(|rule, house, _| rule.placed_sum[house] = 52 * 1_000, 1);
    assert_eq!(both, (1, 3_900), "the pot grows with what was placed");
    let gift = voiced(|rule, house, _| rule.gifts_year[house] = 1_000);
    assert_eq!(gift, (1, 3_000));
    let royal = voiced(|rule, _, king| rule.placed_sum[king] = 52 * 1_000);
    assert_eq!(royal, (0, 1_500), "the king has his vote already");
}

#[test]
fn a_noble_helps_last_and_only_above_its_keep() {
    for (spare, short, coins) in [
        (10_000, 0, 0),
        (10_000, 1_000, 1_000),
        (10_000, 50_000, 2_500),
        (0, 50_000, 0),
        (-1_000, 50_000, 0),
    ] {
        for kind in ALL {
            let mut realm = Realm::new(kind);
            realm.spare([spare, 0]);
            let helped = realm.help(short);
            let by_bonds = kind == EXTRACTOR;
            let own = if by_bonds { (coins, 0) } else { (0, coins) };
            let what = format!("type {kind}, {spare} above its keep, {short} short");
            assert_eq!(helped, [own, (0, 0)], "{what}");
            assert_eq!(raw_excess_of(&realm.sim, NATION), own.1 - short, "{what}");
            assert!(realm.rule().loans.iter().all(|loan| !loan.bears_interest));
        }
    }
    let mut realm = Realm::new(MATCHER);
    realm.spare([10_000, 10_000]);
    let house = realm.nobles[0] as usize;
    realm.world().get_mut::<NobleState>().contract_holds[house] = false;
    assert_eq!(
        realm.help(50_000),
        [(0, 0), (0, 2_500)],
        "a broken contract"
    );
}

#[test]
fn what_is_set_aside_is_not_lent() {
    for (aside, lent) in [(4_000, 1_500), (12_000, 0)] {
        let mut realm = Realm::new(MATCHER);
        realm.spare([10_000, 0]);
        let house = realm.nobles[0] as usize;
        realm.rule_mut().set_aside[house] = aside;
        assert_eq!(realm.help(50_000)[0], (0, lent));
    }
}

/// R9: after the king the state may have sold bonds or taken coins in.
#[test]
fn nobles_help_only_while_the_treasury_is_still_short() {
    // What the king left, what is lacking now without the arrears, the arrears, what they give.
    for (after_king, lacking, arrears, coins) in [
        (50_000, 0, 0, 0),
        (50_000, -3_000, 0, 0),
        (50_000, 1_000, 0, 1_000),
        (50_000, -500, 1_500, 1_000),
        (1_000, 50_000, 0, 1_000),
    ] {
        for kind in ALL {
            let mut realm = Realm::new(kind);
            realm.spare([30_000, 10_000]);
            realm.short(after_king, lacking);
            realm.world().get_mut::<Fiscal>().arrears[NATION] = arrears;
            let by_bonds = kind == EXTRACTOR;
            let own = |coins| if by_bonds { (coins, 0) } else { (0, coins) };
            let what = format!("type {kind}: {after_king}, {lacking}, {arrears}");
            let shares = [own(coins * 3 / 4), own(coins / 4)];
            assert_eq!(realm.helped(), shares, "{what}");
        }
    }
}

#[test]
fn the_royal_house_gives_through_the_king_alone() {
    let mut realm = Realm::new(IMPROVER);
    let king = realm.king;
    realm.rule_mut().income_last[king as usize] = 0;
    realm.fill(king, 10_000);
    realm.short(50_000, 50_000);
    realm.invest(king % 13);
    assert!(realm.rule().loans.is_empty());
}

#[test]
fn houses_of_one_week_share_what_is_lacking() {
    let lent = |spare, short| {
        let mut realm = Realm::new(IMPROVER);
        realm.spare(spare);
        realm.help(short).map(|(_, lent)| lent)
    };
    assert_eq!(lent([30_000, 10_000], 1_000), [750, 250]);
    assert_eq!(lent([10_000, 30_000], 1_000), [250, 750]);
    assert_eq!(lent([30_000, 10_000], 50_000), [7_500, 2_500]);
}

/// What a house placed with bonds of its own accord comes after what it keeps for the state.
#[test]
fn an_extractor_waits_for_new_bonds_of_the_state() {
    let mut realm = Realm::new(EXTRACTOR);
    realm.spare([40_000, 0]);
    let house = realm.nobles[0];
    let safe = 2;
    realm.world().get_mut::<Dispositions>().house[house as usize] = safe;
    assert_eq!(realm.help(50_000)[0], (10_000, 0));
    let turn = realm.sim.turn();
    let mut offers = realm.sim.context().services.get::<BondOffers>().clone();
    assert_eq!(offers.nobles[house as usize], 15_000, "half of the rest");
    offers.groups.fill(0);
    drain_funds(realm.world(), NATION);
    let wallet = wallet(NATION);
    let own = own_account(&realm.sim, NATION);
    with(&mut realm.sim, |world, config| {
        let take = |issuer, resale| {
            let sale = (own, 30_000);
            let parts = allotment(world, &offers, config, (issuer, NATION_ID), sale, resale);
            parts.into_iter().collect::<Vec<_>>()
        };
        let holder = house_holder(house);
        assert_eq!(take(STATE, false), [(holder, 25_000)]);
        assert_eq!(
            take(STATE, true),
            [(holder, 15_000)],
            "a resale brings the state nothing"
        );
        let sold = raise(
            world,
            &mut offers,
            config,
            turn,
            STATE,
            NATION_ID,
            (wallet, 12_000),
        );
        assert_eq!(sold, 12_000);
        let left = (
            offers.nobles_state[house as usize],
            offers.nobles[house as usize],
        );
        assert_eq!(left, (0, 13_000));
    });
}

#[test]
fn asking_changes_the_order_not_the_sum() {
    let left = |asked: [bool; 2]| {
        let mut realm = Realm::of(world_of_systems(&[], &[]), MATCHER);
        let rows = realm.nobles.map(|house| loan(house, 1_000));
        let rule = realm.rule_mut();
        rule.loans = rows.to_vec();
        for (loan, asked) in rule.loans.iter_mut().zip(asked) {
            loan.asked = asked;
        }
        rule.stable_weeks[NATION] = 12;
        set_short(&mut realm.sim, NATION, -400);
        realm.sim.step().unwrap();
        let loans = &realm.rule().loans;
        [loans[0].principal, loans[1].principal]
    };
    assert_eq!(left([false, false]), [900, 900]);
    assert_eq!(left([false, true]), [1_000, 800]);
    assert_eq!(left([true, false]), [800, 1_000]);
}

#[test]
fn a_short_house_without_savings_asks_its_loan_back() {
    let asks = |turn: i32, coins: i64, bonds: i64| {
        let mut realm = Realm::new(IMPROVER);
        drain_buyers(&mut realm.sim, NATION);
        let house = realm.nobles[0];
        realm.spare([coins - KEEP, 0]);
        if bonds > 0 {
            add_state_bond(&mut realm.sim, NATION, house_holder(house), bonds);
        }
        let mut answers = [false, true].map(|before| {
            realm.rule_mut().loans = vec![loan(house, 1_000)];
            realm.rule_mut().loans[0].asked = before;
            realm.invest(turn);
            realm.rule().loans[0].asked
        });
        answers.sort_unstable();
        assert_eq!(answers[0], answers[1], "whatever it asked before");
        answers[0]
    };
    assert!(asks(13, 0, 0));
    assert!(asks(13, KEEP * 39 / 52 - 1, 0));
    assert!(!asks(13, KEEP * 39 / 52, 0), "enough until the next tax");
    assert!(!asks(13, 0, 5_000), "it has a bond to sell");
    assert!(!asks(52, 0, 0), "its tax comes later in the week");
}

#[test]
fn the_royal_house_never_asks() {
    let mut realm = Realm::new(IMPROVER);
    let king = realm.king;
    realm.rule_mut().income_last[king as usize] = INCOME;
    realm.rule_mut().loans = vec![loan(king, 1_000)];
    realm.invest(13 + king % 13);
    assert_eq!(realm.rule().loans, [loan(king, 1_000)]);
}

fn with_share(permille: i64) -> SimulationConfig {
    let mut config = SimulationConfig::defaults();
    config.state_project_share = Fx::from_permille(permille);
    config
}

#[test]
fn the_tilt_moves_the_share_of_royal_works() {
    let kings = [Ruling::Improver, Ruling::Extractor, Ruling::Matcher];
    let shares = |permille| kings.map(|king| project_share(&with_share(permille), king));
    let expected = |shares: [i64; 3]| shares.map(Fx::from_permille);
    assert_eq!(shares(300), expected([500, 100, 300]));
    assert_eq!(shares(900), expected([1_000, 700, 900]));
    assert_eq!(shares(100), expected([300, 0, 100]));
}

#[test]
fn a_king_builds_by_his_type() {
    const FARM: i64 = 40_000;
    let plans = |kind: u8, excess: i64| {
        let farm = format!("state.farmland_cost,{FARM}");
        let rows = [
            farm.as_str(),
            "state.project_share_permille,300",
            "state.projects_per_year,1",
        ];
        let mut realm = Realm::of(build_sample(&rows), kind);
        set_short(&mut realm.sim, NATION, -excess);
        let world = realm.world();
        world.get_mut::<DevelopmentState>().projects.clear();
        let people = world.get_mut::<HouseholdState>();
        people.necessity_wanted.fill(1_000);
        people.necessity_met.fill(0);
        set_turn(&mut realm.sim, 52);
        run_alone(&mut StateProjectSystem::default(), realm.sim.context_mut()).unwrap();
        let projects = &realm.sim.world().get::<DevelopmentState>().projects;
        projects.iter().filter(|p| p.nation == NATION_ID).count()
    };
    assert_eq!(ALL.map(|kind| plans(kind, 2 * FARM)), [1, 0, 0]);
    assert_eq!(ALL.map(|kind| plans(kind, 4 * FARM)), [1, 0, 1]);
    assert_eq!(ALL.map(|kind| plans(kind, 10 * FARM)), [1, 1, 1]);
}

/// Week `turn` closes after these payments to the treasury.
fn close(realm: &mut Realm, turn: i32, paid: &[(i64, TransferKind)]) {
    set_turn(&mut realm.sim, turn);
    for &(coins, kind) in paid {
        pay_wallet(&mut realm.sim, NATION, coins, kind);
    }
    realm.sim.step().unwrap();
}

#[test]
fn the_votes_figures_close_after_the_review_has_read_them() {
    use TransferKind::{CrownGrant, Fee, LobbyFee, RoadToll, ShipperToll, Tax};
    let mut realm = Realm::of(world_of_systems(&[], &[]), IMPROVER);
    let house = realm.nobles[0];
    realm.rule_mut().loans = vec![loan(house, 100)];
    add_state_bond(&mut realm.sim, NATION, house_holder(house), 900);
    let world = realm.world();
    world
        .get_mut::<BondTable>()
        .add(0, house_holder(house), 5_000);
    let figures = |realm: &Realm| {
        let rule = realm.rule();
        let gates = (rule.gate_income_year[NATION], rule.gate_income_last[NATION]);
        let house = house as usize;
        (gates, (rule.placed_sum[house], rule.gifts_year[house]))
    };
    let kinds = [
        (1, ShipperToll),
        (20, RoadToll),
        (300, Fee),
        (4_000, LobbyFee),
        (50_000, Tax),
    ];
    close(&mut realm, 0, &kinds);
    assert_eq!(figures(&realm), ((321, 0), (1_000, 0)));
    realm.fill(house, 40);
    let (from, to) = (Account::Noble(house), wallet(NATION));
    set_turn(&mut realm.sim, 51);
    fes_sim::stats::transfer(realm.world(), from, to, 40, CrownGrant);
    close(&mut realm, 51, &[(1_000, RoadToll)]);
    assert_eq!(figures(&realm), ((1_321, 0), (2_000, 40)));
    close(&mut realm, 52, &[(7, RoadToll)]);
    assert_eq!(figures(&realm), ((7, 1_321), (1_000, 0)));
    close(&mut realm, 53, &[(2, RoadToll)]);
    assert_eq!(figures(&realm), ((9, 1_321), (2_000, 0)));
    assert_saved_and_loaded(&realm.sim);
}

#[test]
fn a_save_with_a_vote_there_cannot_be_is_refused() {
    let mut realm = Realm::new(IMPROVER);
    let mut loads = |spoil: fn(&mut LocalRule)| {
        let good = realm.rule().clone();
        spoil(realm.rule_mut());
        let services = &realm.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let loaded = Simulation::load(db, map, &realm.sim.save()).is_ok();
        *realm.rule_mut() = good;
        loaded
    };
    assert!(loads(|rule| rule.vote_dir[0] = -1));
    let spoiled: [fn(&mut LocalRule); 5] = [
        |rule| rule.vote_dir[0] = 2,
        |rule| rule.gate_income_year[0] = -1,
        |rule| rule.gate_income_last[0] = -1,
        |rule| rule.placed_sum[0] = -1,
        |rule| rule.gifts_year[0] = -1,
    ];
    for spoil in spoiled {
        assert!(!loads(spoil));
    }
}
