//! The investor weighs a workshop that stands by the method it runs.
use super::aid_tests::{open_markets, open_markets_of};
use super::cap_tests::with_investor;
use super::*;
use crate::economy::MarketStore;
use crate::Simulation;
use fes_core::{GoodId, QualityGrade};

/// Two bakeries of one owner at one place, the second on its method of era 2.
struct Bakeries {
    sim: Simulation,
    db: GameDatabase,
    rows: [usize; 2],
    node: i32,
    owner: i32,
}

impl Bakeries {
    fn new() -> Self {
        let mut sim = crate::testing::eras::four_eras();
        let db = (*sim.context().services.database).clone();
        let def = db.facilities.iter().find(|d| d.key == "bakery").unwrap();
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        let mut standing = (0..table.count()).filter(|&f| table.level[f] > 0);
        let old = standing.find(|&f| table.def_index[f] == def.index);
        let old = old.expect("a bakery");
        let new = (0..table.count()).find(|&f| f != old && table.level[f] > 0);
        let new = new.unwrap();
        let (node, owner) = (table.node[old], table.group[old]);
        // The owner has nothing else here.
        for f in (0..table.count()).filter(|&f| table.node[f] == node) {
            table.group[f] = -1;
        }
        for f in [old, new] {
            (table.node[f], table.def_index[f]) = (node, def.index);
            (table.group[f], table.owner[f]) = (owner, OWNER_NPC);
            (table.level[f], table.repurposable[f]) = (1, 0);
        }
        table.set_method(new, 2, 0);
        open_markets_of(&mut sim, node, &db.recipes[def.method(2).recipe], 100);
        Self {
            sim,
            db,
            rows: [old, new],
            node,
            owner,
        }
    }

    fn table(&mut self) -> &mut FacilityTable {
        self.sim.context_mut().world.get_mut()
    }

    /// Every market asks `coins` more for a unit of produce.
    fn raise_produce(&mut self, coins: i32) {
        let base = |good: i32| GoodId(good).base_index();
        let produce = self.db.try_get_good("produce", QualityGrade::Mid);
        let produce = base(produce.unwrap().0);
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.price);
        for (_, price) in cells.filter(|(&good, _)| base(good) == produce) {
            *price += coins;
        }
    }

    /// The best project of the owner by `weigh`, with row `f` as all it owns.
    fn best(&mut self, f: usize, weigh: impl Fn(&Investor, i32, i32, &mut Project)) -> Project {
        let (node, owner, rows) = (self.node, self.owner, self.rows);
        for row in rows {
            self.table().group[row] = if row == f { owner } else { -1 };
        }
        with_investor(&mut self.sim, &self.db, |i| {
            let mut best = Project {
                facility: -1,
                def: -1,
                ..Project::default()
            };
            weigh(i, node, owner, &mut best);
            best
        })
    }
}

/// What a level more earns, or what a workshop earns before a new use, moves with the price of
/// what the method of the row takes.
#[test]
fn an_expansion_weighs_the_method_that_runs() {
    const DEARER: i64 = 3;
    let mut b = Bakeries::new();
    let expand = |i: &Investor, node: i32, group: i32, best: &mut Project| {
        i.weigh_expansions(node, group, i64::MAX / 4, best);
    };
    let step = output_scale(2, &b.db.config) - output_scale(1, &b.db.config);
    let [old, new] = b.rows;
    let before = [old, new].map(|f| b.best(f, expand));
    assert_eq!(before.map(|p| p.facility), [old as i32, new as i32]);
    assert!(before[1].gain > before[0].gain, "the new way yields more");
    b.raise_produce(DEARER as i32);
    let after = [old, new].map(|f| b.best(f, expand));
    assert_eq!(after[0].gain, before[0].gain, "no produce in its bread");
    let lost = step.mul_int(6 * DEARER);
    assert!((before[1].gain - after[1].gain - lost).abs() <= 1);
}

/// What a maker of machines sells beside them is held against the level it grows to.
#[test]
fn an_expansion_has_the_room_of_its_next_level() {
    let mut b = Bakeries::new();
    let (node, smith) = (b.node, b.rows[1]);
    let def = b.db.facilities.iter().find(|d| d.key == "toolsmith");
    let def = def.expect("a toolsmith").clone();
    let recipe = b.db.recipes[def.method(2).recipe].clone();
    b.table().change_use(smith, def.index, 2);
    b.table().level[smith] = 1;
    open_markets_of(&mut b.sim, node, &recipe, 100);
    let mut gain = |tools: i32| {
        let markets = b.sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.stock);
        let shelves = cells.filter(|(&good, _)| good == recipe.outputs[0].good.0);
        shelves.for_each(|(_, stock)| *stock = tools);
        let expand = |i: &Investor, node: i32, group: i32, best: &mut Project| {
            i.weigh_expansions(node, group, i64::MAX / 4, best);
        };
        b.best(smith, expand).gain
    };
    let [none, some, many] = [0, 500, 100_000].map(&mut gain);
    assert_eq!(some, none, "room at level two, none at level one");
    assert!(many < none);
}

#[test]
fn a_new_use_is_weighed_against_the_method_that_runs() {
    const DEARER: i64 = 3;
    let mut b = Bakeries::new();
    let [old, new] = b.rows;
    b.table().repurposable[old] = 1;
    b.table().repurposable[new] = 1;
    // One other use, which takes no produce.
    let toolsmith = b.db.facilities.iter().find(|d| d.key == "toolsmith");
    let toolsmith = toolsmith.expect("a toolsmith").index;
    let node = b.node;
    let def = b.db.facilities[toolsmith as usize].clone();
    open_markets(&mut b.sim, node, &def, 100);
    let markets = b.sim.context_mut().world.get_mut::<MarketStore>();
    for line in &b.db.recipes[def.methods[0].recipe].outputs {
        for cell in 0..markets.cell_count() {
            if markets.cell_good[cell] == line.good.0 {
                markets.price[cell] *= 20;
            }
        }
    }
    let change = |i: &Investor, node: i32, group: i32, best: &mut Project| {
        i.weigh_new_uses(node, group, i64::MAX / 4, best);
    };
    let before = [old, new].map(|f| b.best(f, change));
    assert_eq!(before.map(|p| p.def), [toolsmith; 2]);
    b.raise_produce(DEARER as i32);
    let after = [old, new].map(|f| b.best(f, change));
    assert_eq!(after.map(|p| p.def), [toolsmith; 2]);
    assert_eq!(after[0].gain, before[0].gain);
    assert_eq!(
        after[1].gain,
        before[1].gain + 6 * DEARER,
        "it gives up less"
    );
}
