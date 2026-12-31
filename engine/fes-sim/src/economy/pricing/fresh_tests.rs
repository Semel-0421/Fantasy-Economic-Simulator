//! Food groups: how a need is split, and what one market is asked for fresh and preserved.
use super::*;
use crate::agents::merchants::needs::{household_wish, WishPart};
use crate::economy::modifier_fold::rebuild_flows;
use crate::economy::modifiers::{MarketModifier, MarketModifierTable};
use crate::economy::pricing::scratch;
use crate::world::NodeTable;
use crate::{Simulation, SimulationBuilder};
use fes_core::WorldLevel;
use fes_data::defs::ModifierTarget;
use fes_data::{FileDataSource, MapDef};

fn member(cell: usize, wanted: i64, luxury: i64, price: i64, shelf: i64, home: i64) -> Member {
    Member {
        cell,
        at_anchor: WeeklyWish {
            units: wanted + luxury,
            wanted,
            met: wanted,
        },
        anchor: 10,
        ratio: price * 1000 / 10,
        shelf,
        home,
    }
}

fn settled(fresh: &[Member], kept: &[Member]) -> FreshGroups {
    let mut groups = FreshGroups {
        cells: vec![None; 8],
    };
    groups.settle(fresh, kept, 1500);
    groups
}

#[test]
fn the_need_is_home_plus_fresh_plus_preserved() {
    for (price, home, pickles) in [
        (10, 0, 0),
        (12, 7, 0),
        (13, 40, 9),
        (20, 90, 200),
        (50, 3, 5),
    ] {
        for shelf in [0, 11] {
            let fresh = [
                member(0, 61, 0, price, 5, home),
                member(1, 23, 4, price + 1, 9, 0),
            ];
            let kept = [
                member(2, 17, 0, 10, shelf, pickles),
                member(3, 9, 3, 11, shelf, 0),
            ];
            let groups = settled(&fresh, &kept);
            let sum =
                |of: fn(Portion) -> i64| groups.cells.iter().flatten().map(|&p| of(p)).sum::<i64>();
            assert_eq!(sum(|p| p.home + p.necessity), 61 + 23 + 17 + 9);
            assert_eq!(sum(|p| p.luxury), 7);
        }
    }
}

#[test]
fn missing_members_leave_the_whole_need() {
    let only_fresh = settled(&[member(0, 16, 0, 90, 5, 0)], &[]);
    assert_eq!(only_fresh.portion(0).unwrap().necessity, 16);
    let only_kept = settled(&[], &[member(2, 20, 0, 10, 0, 0)]);
    assert_eq!(only_kept.portion(2).unwrap().necessity, 20);
    let bare_shelf = settled(&[member(0, 16, 0, 90, 5, 0)], &[member(2, 20, 0, 10, 0, 0)]);
    assert_eq!(bare_shelf.portion(0).unwrap().necessity, 36);
    assert_eq!(bare_shelf.portion(2).unwrap().necessity, 0);
}

/// Whether `side` is given a part of the need only where it asked for some of it.
fn only_askers(groups: &FreshGroups, side: &[Member]) -> bool {
    let asks = |of: fn(&Member) -> i64| side.iter().map(of).sum::<i64>() > 0;
    let given = side.iter().map(|c| groups.portion(c.cell).unwrap());
    let (need, fine) = given.fold((0, 0), |g, p| (g.0 + p.necessity, g.1 + p.luxury));
    (need == 0 || asks(Member::necessity)) && (fine == 0 || asks(Member::luxury))
}

/// Every mix of cells that ask for necessities, for luxuries only, or for nothing.
#[test]
fn no_unit_of_the_need_is_lost() {
    let asks = [(0, 0), (0, 10), (7, 0), (7, 3)];
    let sides = |first: usize| -> Vec<Vec<Member>> {
        let one = asks.map(|(n, l)| vec![member(first, n, l, 12, 5, 0)]);
        let two = asks.map(|(n, l)| {
            let bare = member(first + 1, 0, 0, 10, 5, 0);
            vec![member(first, n, l, 12, 5, 2), bare]
        });
        std::iter::once(Vec::new()).chain(one).chain(two).collect()
    };
    for fresh in &sides(0) {
        for kept in &sides(2) {
            let asked = |of: fn(&Member) -> i64| fresh.iter().chain(kept).map(of).sum::<i64>();
            let groups = settled(fresh, kept);
            let sum =
                |of: fn(Portion) -> i64| groups.cells.iter().flatten().map(|&p| of(p)).sum::<i64>();
            let case = groups.cells.clone();
            assert_eq!(
                sum(|p| p.home + p.necessity),
                asked(|c| c.at_anchor.wanted),
                "{case:?}"
            );
            let luxury = asked(|c| c.at_anchor.units - c.at_anchor.met);
            assert_eq!(sum(|p| p.luxury), luxury, "{case:?}");
            assert!(
                only_askers(&groups, fresh) && only_askers(&groups, kept),
                "{case:?}"
            );
        }
    }
}

/// Luxuries as `[fresh, preserved]`.
fn luxuries(fresh: Member, kept: Member) -> [i64; 2] {
    let (fresh, kept) = ([fresh], [kept]);
    let groups = settled(&fresh, &kept);
    [&fresh, &kept].map(|side| groups.portion(side[0].cell).unwrap().luxury)
}

#[test]
fn luxuries_alone_follow_price_and_shelf() {
    let at = |price, shelf| {
        luxuries(
            member(0, 0, 10, price, 50, 0),
            member(2, 0, 10, 10, shelf, 0),
        )
    };
    assert_eq!(at(10, 0), [20, 0], "nothing preserved to buy");
    assert_eq!(at(10, 5), [20, 0]);
    assert_eq!(at(20, 5), [0, 20]);
    assert_eq!(at(20, 0), [20, 0]);
}

#[test]
fn luxuries_go_to_the_side_that_asks_for_them() {
    for home in [0, 10] {
        let fresh = member(0, 0, 10, 20, 50, home);
        assert_eq!(luxuries(fresh, member(2, 10, 0, 10, 5, 0)), [10, 0]);
        let kept = member(2, 0, 10, 10, 0, 0);
        assert_eq!(luxuries(member(0, 10, 0, 10, 50, home), kept), [0, 10]);
    }
}

#[test]
fn a_price_of_nothing_is_the_cheapest() {
    let at = |fresh: i64, kept: i64| {
        let groups = settled(
            &[member(0, 10, 0, fresh, 5, 0)],
            &[member(2, 10, 0, kept, 5, 0)],
        );
        [0, 2].map(|c| groups.portion(c).unwrap().necessity)
    };
    assert_eq!(at(0, 0), [20, 0]);
    assert_eq!(at(0, 10), [20, 0]);
    assert_eq!(at(10, 0), [0, 20]);
}

#[test]
fn the_dearest_and_fullest_shelf_is_counted_without_overflow() {
    let (price, shelf) = (i64::from(i32::MAX), 2 * i64::from(i32::MAX));
    let mut fresh = member(0, 10, 0, price, shelf, 0);
    (fresh.anchor, fresh.ratio) = (1, price * 1000);
    let groups = settled(&[fresh], &[member(2, 10, 0, 10, 5, 0)]);
    assert_eq!(groups.portion(0).unwrap().necessity, 0);
}

fn saved(cells: i32, rows: &[(i32, [i64; 4])]) -> Result<FreshGroups, IoError> {
    let mut w = DotNetWriter::new(Vec::new());
    w.write_i32(cells).unwrap();
    w.write_i32(rows.len() as i32).unwrap();
    for (cell, units) in rows {
        w.write_i32(*cell).unwrap();
        for units in units {
            w.write_i64(*units).unwrap();
        }
    }
    let mut groups = FreshGroups::default();
    groups.read(&mut DotNetReader::new(&w.into_inner()), 1)?;
    Ok(groups)
}

#[test]
fn portions_the_engine_cannot_write_are_refused() {
    let plain = [1, 1, 10, 0];
    let int = i64::from(i32::MAX);
    assert!(saved(3, &[(0, plain), (2, [MOST_WANTED, MOST_WANTED, int, int])]).is_ok());
    for rows in [
        &[(-1, plain)][..],
        &[(3, plain)],
        &[(1, plain), (1, plain)],
        &[(2, plain), (1, plain)],
        &[(1, [-1, 1, 10, 0])],
        &[(1, [1, -1, 10, 0])],
        &[(1, [1, 1, 0, 0])],
        &[(1, [1, 1, 10, -1])],
        &[(1, [MOST_WANTED + 1, 1, 10, 0])],
        &[(1, [1, MOST_WANTED + 1, 10, 0])],
        &[(1, [1, 1, int + 1, 0])],
        &[(1, [1, 1, 10, int + 1])],
    ] {
        assert!(saved(3, rows).is_err(), "{rows:?}");
    }
    assert!(saved(-1, &[]).is_err() && saved(0, &[(0, plain)]).is_err());
}

#[test]
fn the_share_is_a_straight_line() {
    let share = [800, 1000, 1250, 1500, 2000].map(|r| fresh_share_permille(r, 1500));
    assert_eq!(share, [1000, 1000, 500, 0, 0]);
    assert_eq!(allocate(10, &[1, 1, 1]), [4, 3, 3]);
    assert_eq!(allocate(5, &[0, 0]), [0, 0]);
}

/// One market whose food shelves and prices a test sets.
struct Stall {
    sim: Simulation,
    node: usize,
}

impl Stall {
    /// A market of `level` that trades every good of `keys`, none as its specialty.
    fn at(level: WorldLevel, keys: &[&str]) -> Self {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/free");
        let source = FileDataSource::new(root);
        let mut db = GameDatabase::load(&source).expect("database");
        db.config.world_prehistory_weeks = 0;
        let sim = SimulationBuilder::new(db, MapDef::load(&source).expect("map"), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .expect("start");
        let mut stall = Self { sim, node: 0 };
        let nodes = stall.sim.context().services.get::<NodeTable>();
        stall.node = (0..nodes.count())
            .filter(|&n| nodes.level_of(n as i32) == level)
            .find(|&n| keys.iter().all(|key| stall.sells(n, key)))
            .expect("a market with the goods");
        stall
    }

    /// Whether `node` trades the good and none of its grades is a specialty there.
    fn sells(&self, node: usize, key: &str) -> bool {
        let cells = self.cells_at(node, key);
        let special = &self.sim.world().get::<MarketStore>().cell_specialty;
        !cells.is_empty() && cells.iter().all(|&c| special[c] == 0)
    }

    fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut()
    }

    fn cells_at(&self, node: usize, key: &str) -> Vec<usize> {
        let ctx = self.sim.context();
        let good = ctx.services.database.try_get_good(key, QualityGrade::Low);
        let base = good.expect("a good").base_index();
        let markets = ctx.world.get::<MarketStore>();
        (0..QualityGrade::COUNT as u8)
            .filter_map(QualityGrade::from_u8)
            .filter_map(|grade| markets.try_find_cell(node, GoodId::from(base, grade).0))
            .collect()
    }

    fn cells(&self, key: &str) -> Vec<usize> {
        self.cells_at(self.node, key)
    }

    /// Prices `key` at `permille` of its base price.
    fn price(&mut self, key: &str, permille: i32) {
        for c in self.cells(key) {
            let markets = self.markets();
            let base = markets.good_base_price[markets.cell_good[c] as usize];
            markets.price[c] = base * permille / 1000;
        }
    }

    fn stock(&mut self, key: &str, units: i32) {
        for c in self.cells(key) {
            self.markets().stock[c] = units;
        }
    }

    fn grow_at_home(&mut self, key: &str, units: i32) {
        let cell = self.cells(key)[0];
        let cash = self.sim.context_mut().world.get_mut::<HouseholdCash>();
        cash.home_grown[cell] = units;
    }

    /// An event of one category at the market, on `target`.
    fn event(&mut self, key: &str, target: ModifierTarget, permille: i64) {
        let cell = self.cells(key)[0];
        let good = self.markets().cell_good[cell] as usize;
        let ctx = self.sim.context_mut();
        let category = ctx.services.database.goods[good].category_index;
        ctx.world
            .get_mut::<MarketModifierTable>()
            .add(MarketModifier {
                node: self.node as i32,
                category,
                target,
                multiplier: Fx::from_raw(permille * Fx::ONE_RAW / 1000),
                expires_turn: i32::MAX,
                source_event: -1,
            });
        rebuild_flows(ctx);
    }

    /// The groups as the next pricing pass would settle them.
    fn settle(&mut self) {
        let ctx = self.sim.context_mut();
        let turn = ctx.turn();
        let none = HouseholdCash::new(0, 0);
        let mut cash = std::mem::replace(ctx.world.get_mut(), none);
        let mut pass = scratch(&ctx.services, &ctx.world, turn, &mut cash);
        let mut curve = CurveMemo::default();
        curve.prepare(&pass.demand);
        let markets = ctx.world.get::<MarketStore>();
        pass.settle_groups(&ctx.services.database, (markets, &cash), &mut curve);
        let groups = std::mem::take(&mut pass.groups);
        *ctx.world.get_mut::<FreshGroups>() = groups;
        *ctx.world.get_mut::<HouseholdCash>() = cash;
    }

    fn portions(&self, key: &str) -> Vec<Option<Portion>> {
        let groups = self.sim.world().get::<FreshGroups>();
        self.cells(key)
            .into_iter()
            .map(|c| groups.portion(c))
            .collect()
    }

    /// Necessities to buy of `key` at the anchor price, and units eaten from home.
    fn asked(&self, key: &str) -> (i64, i64) {
        let parts = self.portions(key).into_iter().flatten();
        parts.fold((0, 0), |(buy, home), p| (buy + p.necessity, home + p.home))
    }

    /// What the merchants and the towns read.
    fn wish(&self, key: &str) -> i64 {
        let mut wish = Vec::new();
        household_wish(
            self.sim.context(),
            &mut wish,
            &mut CurveMemo::default(),
            |_, _| Some(WishPart::Necessities),
        );
        self.cells(key).into_iter().map(|c| wish[c]).sum()
    }
}

fn fish_stall(fresh: i32, preserved: i32) -> Stall {
    let mut stall = Stall::at(WorldLevel::City, &["fish", "salt_fish", "bread", "cheese"]);
    stall.price("fish", fresh);
    stall.price("salt_fish", preserved);
    stall.stock("salt_fish", 50);
    stall
}

#[test]
fn cheap_fresh_fish_empties_the_salt_fish_wish() {
    let mut stall = fish_stall(800, 1000);
    stall.settle();
    assert!(stall.wish("fish") > 0);
    assert_eq!(stall.wish("salt_fish"), 0);
}

#[test]
fn dear_fresh_fish_moves_the_wish_to_salt_fish() {
    let mut stall = fish_stall(800, 1000);
    stall.settle();
    let need = stall.asked("fish").0;
    stall.price("fish", 1600);
    stall.settle();
    assert_eq!(stall.wish("fish"), 0);
    assert_eq!(stall.asked("salt_fish").0, need);
    assert!(stall.wish("salt_fish") > 0);
}

#[test]
fn each_good_answers_its_own_price() {
    let mut stall = fish_stall(1250, 1000);
    stall.settle();
    let (fish, salted) = (stall.wish("fish"), stall.wish("salt_fish"));
    assert!(fish > 0 && salted > 0);
    stall.price("salt_fish", 2000);
    assert_eq!(stall.wish("fish"), fish);
    assert!(stall.wish("salt_fish") < salted);
}

#[test]
fn goods_outside_the_groups_are_untouched() {
    let mut stall = fish_stall(1600, 1000);
    let before = (stall.wish("bread"), stall.wish("cheese"));
    stall.settle();
    assert_eq!((stall.wish("bread"), stall.wish("cheese")), before);
    assert!(stall.portions("bread").iter().all(Option::is_none));
}

/// A feast of one category raises the group's need by that member's part alone, and the split
/// still follows the prices.
#[test]
fn an_event_on_one_category_moves_the_need_not_the_split() {
    let need = |stall: &Stall| stall.asked("fish").0 + stall.asked("salt_fish").0;
    let mut stall = fish_stall(1600, 1000);
    stall.settle();
    let plain = need(&stall);
    stall.event("salt_fish", ModifierTarget::Demand, 2000);
    stall.settle();
    let feast = need(&stall);
    assert!(plain < feast && feast < 2 * plain, "{plain} then {feast}");
    assert_eq!(stall.asked("fish").0, 0);
    stall.price("fish", 800);
    stall.settle();
    assert_eq!(
        (stall.asked("fish").0, stall.asked("salt_fish").0),
        (feast, 0)
    );
}

/// Households value one category twice as high: its price is judged against that anchor.
#[test]
fn a_value_event_on_one_category_moves_the_split() {
    let mut stall = fish_stall(1600, 1000);
    stall.settle();
    assert_eq!(stall.asked("fish").0, 0);
    stall.event("fish", ModifierTarget::Value, 2000);
    stall.settle();
    assert_eq!(stall.asked("salt_fish").0, 0);
}

/// Home produce covers half the need at a price nobody buys at, and the other half is asked for
/// as pickles.
#[test]
fn home_produce_is_eaten_at_the_choke_price() {
    let mut stall = Stall::at(WorldLevel::Village, &["produce", "pickles"]);
    stall.price("produce", 5000);
    stall.price("pickles", 1000);
    stall.stock("pickles", 50);
    stall.settle();
    let need = stall.asked("pickles").0;
    assert!(need > 1);
    let half = need / 2;
    stall.grow_at_home("produce", half as i32);
    stall.settle();
    assert_eq!(stall.asked("produce"), (0, half));
    assert_eq!(stall.asked("pickles").0, need - half);
    stall.grow_at_home("produce", 2 * need as i32);
    stall.settle();
    assert_eq!(stall.asked("produce"), (0, need));
    assert_eq!(stall.asked("pickles").0, 0);
}

/// A price event no price can reach leaves the anchor at the dearest price, not below zero.
#[test]
fn an_anchor_never_wraps() {
    let mut stall = fish_stall(1000, 1000);
    let fish = stall
        .sim
        .context()
        .services
        .database
        .try_get_good("fish", QualityGrade::Mid);
    let fish = fish.unwrap().0 as usize;
    crate::testing::eras::set_base_price(stall.markets(), fish as i32, i32::MAX);
    stall.event("fish", ModifierTarget::Value, 3000);
    stall.settle();
    let anchors: Vec<i64> = stall
        .portions("fish")
        .iter()
        .flatten()
        .map(|p| p.anchor)
        .collect();
    assert!(anchors.contains(&i64::from(i32::MAX)), "{anchors:?}");
    assert!(anchors
        .iter()
        .all(|a| (1..=i64::from(i32::MAX)).contains(a)));
}
