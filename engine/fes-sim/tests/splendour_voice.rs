//! The voice by share of splendour in the yearly review (splendour design SV1 to SV6).
use crate::common::bank_kit::{refs, NATION};
use crate::common::build_sample;
use crate::common::fiscal::{cap_of, service_due, set_short, turn_records};
use crate::common::metals::set_turn;
use crate::common::pressed::{build_pressed, press_nation};
use crate::royal_vote::{Realm, IMPROVER, MATCHER, QUIET};
use fes_core::WorldLevel;
use fes_sim::agents::groups::{KIND_CLOSED_COMPANY, KIND_COMPANY};
use fes_sim::agents::policy::{LobbyEntry, PolicyState};
use fes_sim::agents::policy_system::{
    PolicySystem, POLICY_LICENSED_GOODS, POLICY_LICENSE_PRICE, POLICY_TOLLS,
};
use fes_sim::agents::splendour::voice::pot_parts;
use fes_sim::agents::splendour::{Host, Splendour};
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::Coinage;
use fes_sim::testing::run_alone;
use fes_sim::views;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

const NATION_ID: i32 = NATION as i32;
/// What is lobbied for in a review in all; the pot is 300 of it.
const LOBBIED: i64 = 1_000;
/// The least net push that moves a policy where the pot was given out: a tenth of 1_950, which is
/// the lobbying, the pot and the king's half of both.
const LEAST: i64 = 195;

impl Realm {
    /// The kings and nobles want nothing, but for the first noble: it wants higher tolls.
    fn heard() -> Self {
        Self::heard_in(build_sample(&QUIET))
    }

    fn heard_in(sim: Simulation) -> Self {
        let mut realm = Self::of(sim, MATCHER);
        realm.ruled(realm.nobles[0], IMPROVER);
        set_short(&mut realm.sim, NATION, 1_000);
        realm
    }

    fn shows(&mut self, host: Host, quarters: [i64; 4]) {
        let books = self.world().get_mut::<Splendour>();
        books.row_mut(host).quarters = quarters;
    }

    fn firm(&mut self, node: i32, is_player: bool) -> i32 {
        let groups = self.world().get_mut::<GroupTable>();
        groups.add(KIND_COMPANY, node, -1, 0, is_player)
    }

    /// The first review after `coins` were lobbied for one side of a policy, and the rest of
    /// `LOBBIED` for neither.
    fn pushed(&mut self, (policy, base_good): (u8, i32), coins: i64) {
        let sides = [
            (coins.abs(), coins.signum() as i32),
            (LOBBIED - coins.abs(), 0),
        ];
        let rows = sides.map(|(amount, direction)| LobbyEntry {
            group: 0,
            nation: NATION_ID,
            policy,
            base_good,
            direction,
            amount,
        });
        self.world().get_mut::<PolicyState>().lobbying.extend(rows);
        set_turn(&mut self.sim, 52);
        run_alone(&mut PolicySystem, self.sim.context_mut()).unwrap();
    }
}

/// The realm's hosts push the tolls up by exactly `want` in the first review.
fn assert_push(realm: impl Fn() -> Realm, want: i64) {
    let step = |lobbied: i64| {
        let mut realm = realm();
        realm.pushed((POLICY_TOLLS, -1), lobbied);
        let policy = realm.policy();
        assert_eq!(
            policy.last_influence[NATION], 1_950,
            "the pot was given out"
        );
        policy.toll_step[NATION]
    };
    let steps = [LEAST - want, LEAST - want - 1].map(step);
    assert_eq!(steps, [1, 0], "a push of {want}");
}

#[test]
fn the_pot_of_the_spec() {
    let parts = pot_parts(1_000, &[400, 250, 150, 200], 300);
    assert_eq!(parts, [120, 75, 45, 60]);
}

#[test]
fn nobody_shines_no_pot() {
    assert_eq!(pot_parts(1_000, &[0, 0], 300), [0, 0]);
    assert_eq!(pot_parts(0, &[5, 5], 300), [0, 0]);
    assert_eq!(pot_parts(1_000, &[5, 5], 0), [0, 0]);
    assert!(pot_parts(1_000, &[], 300).is_empty());
    let most = 1 << 58;
    assert_eq!(pot_parts(most, &[most; 3], 1_000), [most / 3; 3]);

    let mut dark = Realm::heard();
    dark.pushed((POLICY_TOLLS, -1), 0);
    assert_eq!(dark.policy().last_influence[NATION], 1_500);
    let mut alone = Realm::heard();
    alone.shows(Host::House(alone.nobles[0]), [1_000; 4]);
    assert_eq!(alone.review(1, &[]), 0);
    assert_eq!(alone.policy().last_influence[NATION], 0);
}

/// The toll step after five reviews in which all others abstain and the king, who wants more
/// income, has that part of the splendour.
fn step_of_a_king(permille: i64) -> i32 {
    let mut realm = Realm::new(IMPROVER);
    realm.ruled(realm.nobles[0], MATCHER);
    set_short(&mut realm.sim, NATION, 1_000);
    realm.shows(Host::House(realm.king), [permille, 0, 0, 0]);
    let rest = [1_000 - permille, 0, 0, 0];
    realm.shows(Host::House(realm.nobles[0]), rest);
    (1..=5).fold(0, |_, year| realm.review(year, &[(1_000_000, 0)]))
}

#[test]
fn the_brightest_king_reaches_step_four_and_never_five() {
    assert_eq!([433, 434, 1_000].map(step_of_a_king), [3, 4, 4]);
}

#[test]
fn an_outshone_king_reaches_step_three() {
    assert_eq!(step_of_a_king(0), 3);
}

/// It placed nothing with the state.
#[test]
fn a_house_that_shines_is_heard() {
    let shining = || {
        let mut realm = Realm::heard();
        realm.shows(Host::House(realm.nobles[0]), [1_000; 4]);
        realm
    };
    assert_push(shining, 300);
}

#[test]
fn the_people_of_a_place_never_enter() {
    let beside_the_people = || {
        let mut realm = Realm::heard();
        realm.shows(Host::House(realm.nobles[0]), [1_000; 4]);
        let nodes = realm.sim.context().services.get::<NodeTable>();
        for place in 0..nodes.count() as i32 {
            realm.shows(Host::Place(place), [1_000_000; 4]);
        }
        realm
    };
    assert_push(beside_the_people, 300);
}

#[test]
fn a_show_in_the_last_quarter_counts_a_quarter() {
    let late = || {
        let mut realm = Realm::heard();
        let [late, steady] = realm.nobles.map(Host::House);
        realm.shows(late, [400, 0, 0, 0]);
        realm.shows(steady, [400; 4]);
        realm
    };
    assert_push(late, 60);
}

#[test]
fn a_closed_firms_share_goes_to_the_others() {
    let beside_a_firm = |is_closed: bool| {
        move || {
            let mut realm = Realm::heard();
            let firm = realm.firm(realm.king, false);
            for host in [Host::House(realm.nobles[0]), Host::Owner(firm)] {
                realm.shows(host, [500; 4]);
            }
            if is_closed {
                let groups = realm.world().get_mut::<GroupTable>();
                groups.kind[firm as usize] = KIND_CLOSED_COMPANY;
            }
            realm
        }
    };
    assert_push(beside_a_firm(false), 150);
    assert_push(beside_a_firm(true), 300);
}

/// A firm of the nation, and the player whose company sits abroad.
#[test]
fn a_firm_without_trade_here_abstains() {
    let own = |realm: &mut Realm| Host::Owner(realm.firm(realm.king, false));
    let abroad = |realm: &mut Realm| {
        let r = refs(&realm.sim);
        let seat = r.banks.nation_node(r.nodes, NATION_ID + 1);
        realm.firm(seat, true);
        Host::Player(NATION_ID)
    };
    let after = |host: &dyn Fn(&mut Realm) -> Host, policy, coins| {
        let mut realm = Realm::heard();
        let host = host(&mut realm);
        realm.shows(host, [1_000; 4]);
        realm.pushed(policy, coins);
        let after = realm.policy();
        assert_eq!(after.last_influence[NATION], 1_950);
        after.clone()
    };
    let hosts: [&dyn Fn(&mut Realm) -> Host; 2] = [&own, &abroad];
    for host in hosts {
        for (coins, step) in [(LEAST, 1), (LEAST - 1, 0), (1 - LEAST, 0), (-LEAST, -1)] {
            let tolls = after(host, (POLICY_TOLLS, -1), coins);
            assert_eq!(tolls.toll_step[NATION], step, "tolls at {coins}");
            let prices = after(host, (POLICY_LICENSE_PRICE, -1), coins);
            assert_eq!(prices.license_price_step[NATION], step, "prices at {coins}");
        }
        for (coins, is_licensed) in [(LEAST, 1), (LEAST - 1, 0)] {
            let goods = after(host, (POLICY_LICENSED_GOODS, 0), coins);
            let row = NATION * goods.base_good_count;
            assert_eq!(goods.licensed[row], is_licensed, "a good at {coins}");
        }
    }
}

/// One that sells and buys nothing wants higher tolls. Its part counts in what it weighs at home.
#[test]
fn a_firm_speaks_by_its_trade() {
    let miller = |is_player: bool| {
        let mut realm = Realm::heard();
        let r = refs(&realm.sim);
        let db = &realm.sim.context().services.database;
        let facilities = realm.sim.world().get::<FacilityTable>();
        let sells_only = |&row: &usize| {
            let recipe = facilities.recipe_of(db, row);
            let nation = r.banks.nation_of(r.nodes, facilities.node[row]);
            nation == NATION_ID && facilities.level[row] > 0 && recipe.inputs.is_empty()
        };
        let row = (0..facilities.count()).find(sells_only).expect("a farm");
        let firm = realm.firm(realm.king, is_player);
        realm.world().get_mut::<FacilityTable>().group[row] = firm;
        let host = match is_player {
            true => Host::Player(NATION_ID),
            false => Host::Owner(firm),
        };
        realm.shows(host, [1_000; 4]);
        (realm, firm as usize)
    };
    for is_player in [false, true] {
        assert_push(|| miller(is_player).0, 300);
        let (mut realm, firm) = miller(is_player);
        realm.review(1, &[(LOBBIED, 0)]);
        assert_eq!(realm.policy().last_group_influence[firm], 300);
    }
}

/// What moves the tolls grows from a tenth of 1_500 to a tenth of 1_950.
#[test]
fn the_same_bribe_weighs_less() {
    let step = |rows: &[&str], bribe: i64| {
        let mut realm = Realm::heard_in(build_sample(&[&QUIET, rows].concat()));
        realm.shows(Host::House(realm.nobles[1]), [1_000; 4]);
        realm.pushed((POLICY_TOLLS, -1), bribe);
        realm.policy().toll_step[NATION]
    };
    let silent = ["splendour.voice_permille,0"];
    assert_eq!([149, 150].map(|bribe| step(&silent, bribe)), [0, 1]);
    assert_eq!([150, 194, 195].map(|bribe| step(&[], bribe)), [0, 0, 1]);
}

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

/// The first week of a year in which a state debases its coin, once with empty rows and once with
/// full ones.
#[test]
fn the_money_rules_do_not_read_splendour() {
    let mut worlds = [0, 1_000_000_000].map(|shown| {
        let mut sim = build_pressed(&[]);
        press_nation(&mut sim, NATION);
        let books = sim.context_mut().world.get_mut::<Splendour>();
        let rows = books.houses.iter_mut().chain(&mut books.places);
        let rows = rows.chain(&mut books.owners).chain(&mut books.player);
        for row in rows {
            (row.used, row.lasting) = (shown, shown);
            row.quarters = [shown; 4];
        }
        sim
    });
    for sim in &mut worlds {
        sim.step().unwrap();
        assert!(cred(sim).fineness[NATION] < 1_000, "it debased");
    }
    let [dark, bright] = &worlds;
    let influence = |sim: &Simulation| sim.world().get::<PolicyState>().last_influence.clone();
    assert_ne!(influence(dark), influence(bright), "the review reads it");
    assert_eq!(turn_records(dark), turn_records(bright));
    assert_eq!(cred(dark), cred(bright));
    let coins = |sim: &Simulation| sim.world().get::<Coinage>().clone();
    assert_eq!(coins(dark), coins(bright));
    let views = |sim: &Simulation| {
        let ctx = sim.context();
        (views::credibility(ctx), views::fiscal(ctx))
    };
    assert_eq!(views(dark), views(bright));
    let nodes = dark.context().services.get::<NodeTable>();
    for nation in 0..nodes.level_count(WorldLevel::Nation) as usize {
        let limits = |sim: &Simulation| (service_due(sim, nation, &[]), cap_of(sim, nation));
        assert_eq!(limits(dark), limits(bright));
    }
}
