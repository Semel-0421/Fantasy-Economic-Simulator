//! Whom a host looks at, how fast that makes it spend, and the public ladder (splendour design SR1
//! to SR3, SV7).
use crate::common::build_sample;
use crate::common::land::{EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::splendour::{Show, QUARTER_END};
use fes_core::WorldLevel;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::groups::{
    HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL, HABIT_UNDRAWN, KIND_CARRIER,
    KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_GUILD, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY,
};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::splendour::ladder::{pace, peers, rivals, voiced, zeal};
use fes_sim::agents::splendour::{Host, CALM};
use fes_sim::agents::{GroupTable, NobleState};
use fes_sim::views::{ladder, settlement, PlaceShow, Rung};
use fes_sim::world::NodeTable;
use std::collections::BTreeSet;

const KING: &str = "x_n1";
const OTHER_KING: &str = "x_n2";
const FAR_VILLAGE: &str = "x_n1_r2_c1_v1";
const EAST_VILLAGE: &str = "x_n2_r1_c1_v1";
/// The first nation.
const WESTERN: i32 = 0;

// As `Dispositions` keeps the kinds of rulers and of households.
const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
const MATCHER: u8 = 2;
const TREND: u8 = 0;
const VALUE: u8 = 1;
const SAFE: u8 = 2;

impl Show {
    fn rules(&mut self, place: &str, ruling: u8) {
        let node = self.at(place) as usize;
        self.world().get_mut::<Dispositions>().ruling[node] = ruling;
    }

    fn firm(&mut self, kind: u8, place: &str, is_player: bool) -> i32 {
        let node = self.at(place);
        let groups = self.world().get_mut::<GroupTable>();
        groups.add(kind, node, -1, 0, is_player)
    }

    /// The host closed its last quarters on these figures, the newest first.
    fn closed_on(&mut self, host: Host, quarters: [i64; 4]) {
        self.row_mut(host).quarters = quarters;
    }

    fn ladder(&self) -> Vec<Rung> {
        let ctx = self.sim.context();
        ladder(&ctx.world, &ctx.services, WESTERN)
    }

    fn rung(&self, host: Host) -> Rung {
        let found = self.ladder().into_iter().find(|rung| rung.host == host);
        found.expect("on the ladder")
    }

    fn voiced(&self) -> Vec<Host> {
        let ctx = self.sim.context();
        voiced(&ctx.world, &ctx.services, WESTERN)
    }

    fn peers(&self) -> Vec<Vec<Host>> {
        let ctx = self.sim.context();
        peers(&ctx.world, &ctx.services)
    }
}

#[test]
fn the_pace_of_the_spec() {
    for (mine, rival, zeal, want) in [
        (900, 1_000, 1_000, 1_900),
        (100, 1_000, 1_000, 1_100),
        (900, 1_000, 500, 1_450),
        (900, 1_000, 0, 1_000),
        (0, 0, 1_000, 1_000),
        (0, 1_000, 1_000, 1_000),
        (1 << 60, 1 << 60, 1_000, 2_000),
    ] {
        assert_eq!(pace(mine, rival, zeal, 1_000), want);
        assert_eq!(pace(rival, mine, zeal, 1_000), want, "either way round");
        assert_eq!(pace(mine, rival, zeal, 0), CALM, "no race");
    }
}

/// The first looks at the second, and of two alike the lower id stands higher.
#[test]
fn one_looks_one_rung_up() {
    let looks = rivals(&[500, 900, 900, 100]);
    assert_eq!(looks, [Some(2), Some(2), Some(1), Some(0)]);
    assert_eq!(rivals(&[]), []);
}

#[test]
fn who_stands_alone_does_not_race() {
    assert_eq!(rivals(&[700]), [None]);
    let mut show = Show::new();
    let city = Host::Place(show.at(EAST));
    let node = show.at(EAST) as usize;
    show.world().get_mut::<Dispositions>().household[node] = TREND;
    show.row_mut(city).used = 1_000_000;
    show.close();
    let row = show.row(city);
    assert!(row.quarters[0] > 0);
    assert_eq!(row.pace, CALM);
}

#[test]
fn zeal_follows_the_type() {
    let mut show = Show::new();
    let (house, king, city) = (show.at(VILLAGE), show.at(KING), show.at(WEST));
    let firm = show.firm(KIND_COMPANY, WEST, false);
    let types = [
        (EXTRACTOR, HABIT_CUSTOMARY, TREND, 1_000),
        (MATCHER, HABIT_CALCULATING, VALUE, 500),
        (IMPROVER, HABIT_FRUGAL, SAFE, 0),
    ];
    for (ruling, habit, investing, want) in types {
        let world = show.world();
        world.get_mut::<GroupTable>().aid_habit[firm as usize] = habit;
        let minds = world.get_mut::<Dispositions>();
        minds.household[city as usize] = investing;
        for node in [house, king] {
            minds.ruling[node as usize] = ruling;
        }
        let hosts = [
            Host::House(house),
            Host::House(king),
            Host::Owner(firm),
            Host::Place(city),
        ];
        assert_eq!(hosts.map(|host| zeal(show.sim.world(), host)), [want; 4]);
    }
    let groups = show.world().get_mut::<GroupTable>();
    groups.aid_habit[firm as usize] = HABIT_UNDRAWN;
    assert_eq!(zeal(show.sim.world(), Host::Owner(firm)), 0);
    assert_eq!(zeal(show.sim.world(), Host::Player(WESTERN)), 0);
}

#[test]
fn peers_are_of_the_same_kind() {
    let mut show = Show::new();
    let firms = [
        (KIND_COMPANY, WEST),
        (KIND_GUILD, WEST),
        (KIND_CARRIER, MIDDLE),
        (KIND_PRIVATE_ENTERPRISE, VILLAGE),
        (KIND_TRADING_COMPANY, WEST),
    ]
    .map(|(kind, place)| show.firm(kind, place, false));
    let groups = show.world().get_mut::<GroupTable>();
    for other in 0..firms[0] as usize {
        groups.kind[other] = KIND_GUILD; // those of the map itself
    }
    show.firm(KIND_COMPANY, WEST, true);

    let at = |place| show.at(place);
    let [company, _, carrier, private, trader] = firms.map(Host::Owner);
    let expected = [
        vec![Host::House(at(KING)), Host::House(at(OTHER_KING))],
        vec![Host::House(at(MIDDLE))], // West City is the king's
        vec![Host::House(at(VILLAGE)), Host::House(at(FAR_VILLAGE))],
        vec![Host::House(at(EAST_VILLAGE))],
        vec![company, carrier, private, trader, Host::Player(WESTERN)],
        vec![Host::Player(1)],
        vec![Host::Place(at(WEST)), Host::Place(at(MIDDLE))],
        vec![Host::Place(at(EAST))],
        vec![Host::Place(at(VILLAGE))],
        vec![Host::Place(at(FAR_VILLAGE))],
        vec![Host::Place(at(EAST_VILLAGE))],
    ];
    let found: BTreeSet<Vec<Host>> = show.peers().into_iter().collect();
    assert_eq!(show.peers().len(), found.len());
    assert_eq!(found, BTreeSet::from(expected));
}

/// In the sample world everybody who may show has his peers, and nobody twice.
#[test]
fn everybody_has_one_set_of_peers() {
    let sim = build_sample(&[]);
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let of_level = |level| (0..nodes.count() as i32).filter(move |&n| nodes.level_of(n) == level);
    let mut everybody: Vec<Host> = (ctx.world.get::<NobleState>().houses(nodes))
        .map(Host::House)
        .collect();
    everybody.extend(of_level(WorldLevel::City).map(Host::Place));
    everybody.extend(of_level(WorldLevel::Village).map(Host::Place));
    everybody.extend((0..nodes.level_count(WorldLevel::Nation)).map(Host::Player));
    let groups = ctx.world.get::<GroupTable>();
    let kinds = [
        KIND_COMPANY,
        KIND_PRIVATE_ENTERPRISE,
        KIND_TRADING_COMPANY,
        KIND_CARRIER,
    ];
    let owners = (0..groups.count())
        .filter(|&g| kinds.contains(&groups.kind[g]) && groups.is_player[g] == 0)
        .map(|g| Host::Owner(g as i32));
    everybody.extend(owners);
    everybody.sort_unstable();
    let mut found = peers(&ctx.world, &ctx.services).concat();
    found.sort_unstable();
    assert_eq!(found, everybody);
}

#[test]
fn a_closed_firm_leaves_the_ladder() {
    let mut show = Show::new();
    let firms = [300, 200, 100].map(|figure| {
        let firm = show.firm(KIND_COMPANY, WEST, false);
        show.closed_on(Host::Owner(firm), [figure, 0, 0, 0]);
        firm
    });
    let [first, second, third] = firms.map(Host::Owner);
    let seen = show.rung(third);
    assert_eq!((seen.rival, seen.missing), (Some(second), 101));
    assert_eq!(seen.share_permille, 166);
    show.world().get_mut::<GroupTable>().kind[firms[1] as usize] = KIND_CLOSED_COMPANY;
    let seen = show.rung(third);
    assert_eq!((seen.rival, seen.missing), (Some(first), 201));
    assert_eq!(seen.share_permille, 250, "the others share its part");
    assert_eq!(show.rung(first).rival, Some(third));
    assert!(show.ladder().iter().all(|rung| rung.host != second));
    assert!(!show.voiced().contains(&second));
}

#[test]
fn who_left_the_ladder_is_calm() {
    let mut show = Show::new();
    let firms = [(); 2].map(|()| show.firm(KIND_COMPANY, WEST, false));
    let groups = show.world().get_mut::<GroupTable>();
    for firm in firms {
        groups.aid_habit[firm as usize] = HABIT_CUSTOMARY;
    }
    for firm in firms {
        show.row_mut(Host::Owner(firm)).sum = 13 * 500;
    }
    show.close();
    let paces = |show: &Show| firms.map(|firm| show.row(Host::Owner(firm)).pace);
    assert_eq!(paces(&show), [2_000; 2]);
    show.world().get_mut::<GroupTable>().kind[firms[0] as usize] = KIND_CLOSED_COMPANY;
    show.close();
    assert_eq!(paces(&show), [CALM; 2]);
}

#[test]
fn the_pace_holds_for_a_quarter() {
    let mut show = Show::new();
    let [mine, other] = [VILLAGE, FAR_VILLAGE].map(|place| Host::House(show.at(place)));
    show.rules(VILLAGE, EXTRACTOR);
    show.rules(FAR_VILLAGE, IMPROVER);
    show.row_mut(mine).sum = 13 * 900;
    show.row_mut(other).sum = 13 * 1_000;
    show.close();
    assert_eq!(show.row(mine).quarters[0], 900);
    assert_eq!((show.row(mine).pace, show.row(other).pace), (1_900, CALM));

    set_turn(&mut show.sim, QUARTER_END + 3);
    show.row_mut(other).used = 50_000_000;
    show.step(1);
    assert_eq!(show.row(mine).pace, 1_900, "until the next close");
    set_turn(&mut show.sim, 2 * QUARTER_END + 1);
    show.step(1);
    assert!(show.row(other).quarters[0] > 1_000_000);
    assert_eq!(show.row(mine).pace, CALM, "far ahead");
}

#[test]
fn the_highest_stands_first() {
    let mut show = Show::new();
    let house = |show: &Show, place| Host::House(show.at(place));
    let king = house(&show, KING);
    let [near, far] = [VILLAGE, FAR_VILLAGE].map(|place| house(&show, place));
    show.closed_on(near, [400, 0, 0, 0]);
    show.closed_on(far, [900, 0, 0, 0]);
    show.closed_on(king, [600, 0, 0, 0]);
    let other = house(&show, OTHER_KING);
    show.closed_on(other, [650, 0, 0, 0]);
    let rungs = show.ladder();
    let top: Vec<Host> = rungs.iter().map(|rung| rung.host).take(3).collect();
    assert_eq!(top, [far, king, near]);
    assert!(rungs.is_sorted_by_key(|rung| -rung.figure));
    let looks = |host| {
        let rung = show.rung(host);
        (rung.rival, rung.missing)
    };
    assert_eq!(looks(near), (Some(far), 501));
    assert_eq!(looks(far), (Some(near), 0), "the first");
    assert_eq!(looks(king), (Some(other), 51), "a king looks abroad");
    assert_eq!(looks(house(&show, MIDDLE)), (None, 0), "no peer");
}

/// What a host says of all that is said reads the year; its place reads the last quarter.
#[test]
fn the_part_of_the_pot_reads_a_year() {
    let mut show = Show::new();
    let [near, far] = [VILLAGE, FAR_VILLAGE].map(|place| Host::House(show.at(place)));
    show.closed_on(near, [100, 0, 0, 0]);
    show.closed_on(far, [0, 100, 100, 100]);
    assert_eq!(show.ladder()[0].host, near);
    assert_eq!(show.rung(near).share_permille, 250);
    assert_eq!(show.rung(far).share_permille, 750);
    let abroad = Host::House(show.at(OTHER_KING));
    show.closed_on(abroad, [1_000; 4]);
    assert_eq!(show.rung(near).share_permille, 250, "of its own nation");
}

#[test]
fn where_nobody_shines_nobody_has_a_part() {
    let rungs = Show::new().ladder();
    assert!(rungs.len() > 1);
    assert!(rungs
        .iter()
        .all(|rung| (rung.figure, rung.share_permille) == (0, 0)));
}

/// A firm's pace would tell its hidden habit.
#[test]
fn the_ladder_shows_no_pace_and_no_type() {
    let mut show = Show::new();
    let firm = show.firm(KIND_COMPANY, WEST, false);
    let house = Host::House(show.at(VILLAGE));
    for (host, figure) in [(Host::Owner(firm), 400), (house, 300)] {
        show.closed_on(host, [figure; 4]);
    }
    let before = show.ladder();
    // Every field there is: a new one has to be judged here.
    let Rung {
        host: _,
        figure: _,
        buildings: _,
        share_permille: _,
        rival: _,
        missing: _,
    } = before[0];
    show.rules(VILLAGE, EXTRACTOR);
    show.world().get_mut::<GroupTable>().aid_habit[firm as usize] = HABIT_CALCULATING;
    for host in [Host::Owner(firm), house] {
        show.row_mut(host).pace = 1_700;
    }
    assert_eq!(show.ladder(), before);
}

#[test]
fn the_player_without_a_company_has_no_voice() {
    let mut show = Show::new();
    let (player, house) = (Host::Player(WESTERN), Host::House(show.at(VILLAGE)));
    for host in [player, house] {
        show.closed_on(host, [500, 0, 0, 0]);
    }
    let seen = show.rung(player);
    assert_eq!((seen.figure, seen.share_permille), (500, 0));
    assert_eq!(show.rung(house).share_permille, 1_000);
    assert!(!show.voiced().contains(&player));

    let firm = show.firm(KIND_COMPANY, EAST, true);
    assert_eq!(show.rung(player).share_permille, 500);
    assert!(show.voiced().contains(&player));
    assert!(!show.voiced().contains(&Host::Owner(firm)), "his own row");
}

#[test]
fn a_place_sees_where_its_people_stand() {
    let mut show = Show::new();
    let [west, middle, village] = [WEST, MIDDLE, VILLAGE].map(|place| show.at(place));
    for (node, figure) in [(west, 100), (middle, 300), (village, 900)] {
        show.closed_on(Host::Place(node), [figure, 0, 0, 0]);
    }
    for (node, per_thousand, rank, peers) in
        [(west, 100, 2, 2), (middle, 300, 1, 2), (village, 900, 1, 1)]
    {
        let player = show.world().get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (node, -1);
        let want = PlaceShow {
            per_thousand,
            rank,
            peers,
        };
        assert_eq!(settlement(&show.sim).unwrap().splendour, want);
    }
}
