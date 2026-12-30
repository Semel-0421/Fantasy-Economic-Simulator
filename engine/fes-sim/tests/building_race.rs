//! Villas and castles against a rival (building race design BC1 to BC3; plan K-t and K-v).
use crate::common::fiscal::set_short;
use crate::common::land::{node, LandMap, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::on_tiles;
use crate::lord_works::{Manor, EXTRACTOR, IMPROVER, MATCHER};
use fes_core::testing::free_data_dir;
use fes_core::WorldLevel;
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::local_rule::lists::villa_or_castle;
use fes_sim::agents::local_rule::works::saving_share;
use fes_sim::agents::local_rule::{keep, LocalRule, LocalRuleSystem};
use fes_sim::agents::splendour::{figure, Host, Splendour};
use fes_sim::agents::{BankState, NobleState};
use fes_sim::stats::Account;
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeTable, TileRoads, TileWorks, WorkHolder, WorkKind};
use fes_sim::Simulation;
use WorkKind::{Castle, Farmland, Temple, Villa, Wall};

const MIDDLE_VILLAGE: &str = "x_n1_r2_c1_v1";
const VILLA: i64 = 300_000;

impl Manor {
    /// Its rival, the other village of its nation, stands so much above it that it lacks `coins`. It
    /// built what pays last.
    pub(crate) fn behind(coins: i64) -> Self {
        let mut manor = Self::of(&LandMap::new(&[]), VILLAGE, EXTRACTOR);
        let (house, rival) = (manor.house, node(&manor.sim, MIDDLE_VILLAGE));
        let books = manor.world_mut::<Splendour>();
        books.row_mut(Host::House(house)).quarters[0] = 1_000;
        books.row_mut(Host::House(rival)).quarters[0] = 999 + coins;
        manor.stands(Temple, 1, 2);
        manor
    }

    fn paced(&mut self, pace: i32) {
        let host = Host::House(self.house);
        self.world_mut::<Splendour>().row_mut(host).pace = pace;
    }

    /// So many levels of its own stand at its place since week `turn`.
    fn stands(&mut self, kind: WorkKind, levels: usize, turn: i32) {
        let (own, place) = (self.own(), [MIDDLE, VILLAGE, WEST]);
        let place = place
            .into_iter()
            .find(|key| node(&self.sim, key) == self.place);
        for _ in 0..levels {
            self.saw(kind, own, place.expect("its place"), turn);
        }
    }

    /// A lord whose town is angry and pays much: a wall is worth its price.
    fn taxing() -> Self {
        let mut manor = Self::new(EXTRACTOR);
        manor.figure(410);
        manor.taxed(3_000_000);
        manor
    }

    fn begun(&self) -> Option<WorkKind> {
        let mut works = self.sim.world().get::<TileWorks>().iter();
        let own = works.find(|work| !work.finished && work.holder == self.own());
        own.map(|work| work.kind)
    }

    /// The king left so much lacking, and the treasury lacks it still.
    fn state_lacks(&mut self, coins: i64) {
        self.world_mut::<LocalRule>().short_after_king[0] = coins;
        set_short(&mut self.sim, 0, coins);
    }
}

#[test]
fn the_share_of_the_spec() {
    assert_eq!(saving_share(400, 1_900, true), 760);
    assert_eq!(saving_share(400, 1_900, false), 400);
    assert_eq!(saving_share(800, 2_000, true), 1_000);
}

#[test]
fn villa_when_it_is_enough() {
    let (villa, castle) = (Some(VILLA), Some(600_000));
    assert_eq!(villa_or_castle(0, villa, castle), Some(Villa));
    assert_eq!(villa_or_castle(250_000, villa, castle), Some(Villa));
    assert_eq!(villa_or_castle(300_001, villa, castle), Some(Castle));
    assert_eq!(villa_or_castle(900_000, villa, castle), Some(Castle));
    assert_eq!(villa_or_castle(900_000, villa, None), Some(Villa));
    assert_eq!(villa_or_castle(0, None, castle), Some(Castle));
    assert_eq!(villa_or_castle(0, None, None), None);

    let chosen = |missing, levels: &[(WorkKind, usize)]| {
        let mut manor = Manor::behind(missing);
        for &(kind, levels) in levels {
            manor.stands(kind, levels, 1);
        }
        let chosen = manor.choice().map(|(work, price)| (work.kind(), price));
        chosen.filter(|(kind, _)| kind.is_for_show())
    };
    let (villa, castle) = (Some((Villa, VILLA)), Some((Castle, 600_000)));
    assert_eq!(chosen(250_000, &[]), villa);
    assert_eq!(chosen(350_000, &[]), castle);
    assert_eq!(chosen(900_000, &[]), castle);
    assert_eq!(chosen(900_000, &[(Castle, 5)]), villa);
    assert_eq!(chosen(250_000, &[(Villa, 3)]), castle);
    assert_eq!(chosen(250_000, &[(Villa, 3), (Castle, 5)]), None);
    assert_eq!(chosen(0, &[]), villa, "it is the first");
}

#[test]
fn pays_then_shows_then_pays() {
    let mut manor = Manor::taxing();
    let mut built = Vec::new();
    for week in 1..=4 {
        let kind = manor.kind().expect("a work");
        manor.stands(kind, 1, week);
        built.push(kind);
    }
    assert_eq!(built, [Wall, Villa, Wall, Villa]);
}

#[test]
fn no_show_candidate_gives_the_turn_back() {
    let mut manor = Manor::taxing();
    manor.stands(Villa, 3, 1);
    manor.stands(Castle, 5, 1);
    manor.stands(Wall, 1, 2);
    assert_eq!(manor.kind(), Some(Wall), "nothing more can show");
    manor.stands(Wall, 1, 3);
    assert_eq!(manor.kind(), None);
    let calm = Manor::new(EXTRACTOR);
    assert_eq!(calm.kind(), Some(Villa), "nothing pays");
}

#[test]
fn an_improver_never_builds_one() {
    for place in [MIDDLE, WEST] {
        let mut manor = Manor::of(&LandMap::new(&[]), place, IMPROVER);
        let mut built = 0;
        for year in 0..30 {
            manor.figure(year * 1_000 / 29);
            let supply = if year % 2 == 0 { 500 } else { 1_000 };
            manor.world_mut::<LocalRule>().supply_last.fill(supply);
            let Some(kind) = manor.kind() else {
                continue;
            };
            assert!(!kind.is_for_show(), "{kind:?} in year {year}");
            manor.stands(kind, 1, 52 * year);
            built += 1;
        }
        assert!(built > 3, "{built} in {place}");
    }
}

/// A king who extracts leaves what pays to his state.
#[test]
fn a_king_only_shows() {
    let mut king = Manor::of(&LandMap::new(&[]).fertile(), MIDDLE, EXTRACTOR);
    king.stock_of("grain");
    assert_eq!(king.kind(), Some(Farmland), "the field of a lord");
    let (royal, place) = (node(&king.sim, "x_n1"), king.place as usize);
    let holders = &mut king.world_mut::<NobleState>().city_holder;
    holders.fill(-1);
    holders[place] = royal;
    king.house = royal;
    for week in 1..=2 {
        assert_eq!(king.kind(), Some(Villa));
        king.stands(Villa, 1, week);
    }
    king.stands(Villa, 1, 3);
    king.stands(Castle, 5, 3);
    assert_eq!(king.kind(), None);
}

/// The first years of a house whose rival is close, and of one that nobody looks at.
#[test]
fn a_purse_at_its_keep_starts_nothing() {
    let mut manor = Manor::behind(250_000);
    manor.paced(2_000);
    assert_eq!(manor.review(0), 0);
    manor.set_aside(VILLA);
    assert_eq!(manor.review(0), 0);
    assert_eq!(manor.begun(), None);
    assert_eq!(manor.review(100_000), 80_000, "twice 400 permille");
    manor.set_aside(0);
    manor.paced(1_000);
    assert_eq!(manor.review(100_000), 40_000);
    manor.set_aside(250_000);
    assert_eq!(manor.review(VILLA), VILLA);
    assert_eq!(manor.begun(), Some(Villa));
}

#[test]
fn the_king_waits_for_his_treasury() {
    let mut king = Manor::of(&LandMap::new(&[]), WEST, EXTRACTOR);
    let treasury = |king: &mut Manor, coins| king.world_mut::<BankState>().reserve[0] = coins;
    treasury(&mut king, 0);
    assert_eq!(king.review(100_000), 0);
    king.set_aside(4 * VILLA);
    assert_eq!(king.review(4 * VILLA), 4 * VILLA, "he keeps what he has");
    assert_eq!(king.begun(), None);
    assert_eq!(king.review(VILLA), VILLA, "no more than he still holds");
    treasury(&mut king, 100_000_000);
    king.set_aside(0);
    assert_eq!(king.review(100_000), 40_000);
    king.set_aside(4 * VILLA);
    king.review(4 * VILLA);
    assert_eq!(king.begun(), Some(Villa));

    let mut copies = Manor::of(&LandMap::new(&[]), WEST, MATCHER);
    let neighbour = copies.house_of(MIDDLE);
    copies.saw(Temple, neighbour, MIDDLE, 51);
    treasury(&mut copies, 0);
    assert_eq!(copies.review(100_000), 50_000, "a temple is no show");
    copies.saw(Villa, neighbour, MIDDLE, 103);
    assert_eq!(copies.review(100_000), 50_000, "a villa is one");
}

/// A quarter of what the lord has above his keep is his state's before he saves for a villa; for a
/// wall he saves first.
#[test]
fn help_for_the_state_comes_first() {
    let year = |manor: &mut Manor, lacks| {
        manor.state_lacks(lacks);
        let aside = manor.review(10_000);
        manor.invest();
        let offers = manor.sim.context().services.get::<BondOffers>();
        let offered = offers.nobles_state[manor.house as usize];
        // Who copies others lends at once.
        let loans = &manor.sim.world().get::<LocalRule>().loans;
        let own = loans
            .iter()
            .filter(|loan| loan.lender == Account::Noble(manor.house));
        (aside, offered + own.map(|loan| loan.principal).sum::<i64>())
    };
    let of = |mut manor: Manor, lacks| year(&mut manor, lacks);
    assert_eq!(of(Manor::new(EXTRACTOR), 0), (4_000, 0));
    assert_eq!(of(Manor::new(EXTRACTOR), 50_000), (3_000, 2_500));
    assert_eq!(of(Manor::new(EXTRACTOR), 1_000), (3_600, 1_000));
    assert_eq!(of(Manor::taxing(), 50_000), (4_000, 1_500));
    let mut copies = Manor::new(MATCHER);
    let village = copies.house_of(VILLAGE);
    copies.saw(Villa, village, VILLAGE, 51);
    assert_eq!(of(copies, 50_000), (3_750, 2_500));
    let mut manor = Manor::new(EXTRACTOR);
    manor.set_aside(9_000);
    assert_eq!(year(&mut manor, 50_000), (9_000, 1_000), "nothing back");
}

/// Two lords of a nation with coins to spare and towns that pay for walls, in five yearly steps;
/// what they begin stands a year later.
#[test]
fn two_extractors_build_in_turns() {
    let mut sim = on_tiles::build(free_data_dir());
    let lords = two_lords(&sim);
    let world = &mut sim.context_mut().world;
    world.get_mut::<Dispositions>().ruling.fill(IMPROVER);
    world.get_mut::<Discontent>().figure.fill(410);
    world
        .get_mut::<BuildingState>()
        .house_tax_last
        .fill(3_000_000);
    for lord in lords {
        world.get_mut::<Dispositions>().ruling[lord as usize] = EXTRACTOR;
    }
    let mut built = [Vec::new(), Vec::new()];
    for year in 1..=5 {
        set_turn(&mut sim, 52 * year);
        for lord in lords {
            let config = &sim.context().services.database.config;
            let coins = keep(sim.world(), config, lord) + 2_000_000;
            let nobles = sim.context_mut().world.get_mut::<NobleState>();
            nobles.cash[lord as usize] = coins;
        }
        fes_sim::testing::companies::year_of_works(sim.context_mut());
        run_alone(&mut LocalRuleSystem, sim.context_mut()).unwrap();
        for (lord, built) in lords.into_iter().zip(&mut built) {
            built.extend(finished(&mut sim, lord));
        }
        for lord in lords {
            let host = Host::House(lord);
            let ctx = sim.context_mut();
            let figure = figure(&ctx.world, &ctx.services, host);
            let books = ctx.world.get_mut::<Splendour>();
            books.row_mut(host).quarters[0] = figure;
        }
    }
    for kinds in &built {
        let shows: Vec<bool> = kinds.iter().map(|kind| kind.is_for_show()).collect();
        assert_eq!(shows[..4], [false, true, false, true], "{built:?}");
    }
}

/// The first two cities of one nation that have a lord of their own.
fn two_lords(sim: &Simulation) -> [i32; 2] {
    let ctx = sim.context();
    let (nodes, nobles) = (
        ctx.services.get::<NodeTable>(),
        sim.world().get::<NobleState>(),
    );
    let lords = nobles.houses(nodes);
    let lords: Vec<i32> = lords
        .filter(|&house| nodes.level_of(house) == WorldLevel::City)
        .collect();
    let nation = |lord: i32| nodes.ancestor_at(lord, WorldLevel::Nation);
    let mut pairs = lords
        .iter()
        .flat_map(|&a| lords.iter().map(move |&b| [a, b]));
    let pair = pairs.find(|&[a, b]| a < b && nation(a) == nation(b));
    pair.expect("two lords of a nation")
}

/// What a house has begun stands.
fn finished(sim: &mut Simulation, house: i32) -> Option<WorkKind> {
    let world = &mut sim.context_mut().world;
    let (works, roads) = world.get2_mut::<TileWorks, TileRoads>();
    let at = works.find_begun(|work| work.holder == WorkHolder::House(house))?;
    works.finish(at, roads);
    works.iter().nth(at).map(|work| work.kind)
}
