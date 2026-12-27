//! The price of a seasonal good that keeps: its stock is read as a year's supply, not as a glut.
use super::*;
use crate::economy::pricing::scratch;
use crate::economy::HouseholdCash;
use crate::seasons::calendar::Calendar;
use crate::seasons::offer::KeptShelf;
use crate::{Simulation, SimulationBuilder};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

/// One market's shelf of a farm good, whose weeks a test writes itself.
struct Shelf {
    sim: Simulation,
    market: usize,
    cell: usize,
    /// Units standing on the shelf.
    stock: i64,
    demand: i64,
    /// Turns between two price steps.
    elapsed: i32,
    turn: i32,
}

impl Shelf {
    /// `key` at its first market, `weeks` before its next start, at its anchor.
    fn new(key: &str, keep_permille: i32, weeks: i32) -> Self {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/free");
        let source = FileDataSource::new(root);
        let mut db = GameDatabase::load(&source).expect("database");
        db.config.world_prehistory_weeks = 0;
        db.config.seasons_keep_spoil_permille = keep_permille;
        let sim = SimulationBuilder::new(db, MapDef::load(&source).expect("map"), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .expect("start");
        let ctx = sim.context();
        let markets = ctx.world.get::<MarketStore>();
        let goods = &ctx.services.database.goods;
        let cell = (0..markets.cell_count())
            .find(|&c| {
                goods[markets.cell_good[c] as usize].base_key == key
                    && markets.cell_specialty[c] == 0
            })
            .expect("a shelf");
        let market = markets.market_for_cell(cell);
        let base = goods[markets.cell_good[cell] as usize].id.base_index();
        let calendar = ctx.services.get::<Calendar>();
        let next = |turn| calendar.weeks_to_next_start(market, base, turn).unwrap();
        let turn = (0..200)
            .find(|&turn| next(turn) == weeks)
            .expect("the week");
        let mut shelf = Self {
            sim,
            market: market as usize,
            cell,
            stock: 0,
            demand: 100,
            elapsed: 1,
            turn,
        };
        let anchor = shelf.anchor();
        let markets = shelf.markets();
        (markets.price[cell], markets.prev_price[cell]) = (anchor, anchor);
        shelf
    }

    fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut()
    }

    fn anchor(&mut self) -> i32 {
        let good = self.sim.world().get::<MarketStore>().cell_good[self.cell];
        self.markets().good_base_price[good as usize]
    }

    fn price(&self) -> i32 {
        self.sim.world().get::<MarketStore>().price[self.cell]
    }

    /// Price over anchor, in permille.
    fn ratio(&mut self) -> i32 {
        self.price() * 1000 / self.anchor()
    }

    /// The step the shelf's market would make now, with what its farms still bring.
    fn stepped(&mut self, sold: i64, deposited: i64, due: i64) -> Stepped {
        let (cell, elapsed) = (self.cell, self.elapsed);
        let markets = self.markets();
        markets.sold_owned[cell] = sold as i32;
        markets.deposited_owned[cell] = deposited as i32;
        (markets.cleared_demand[cell], markets.demand[cell]) = (0, 0);
        let ctx = self.sim.context_mut();
        let none = HouseholdCash::new(0, 0);
        let mut cash = std::mem::replace(ctx.world.get_mut(), none);
        let mut pass = scratch(&ctx.services, &ctx.world, self.turn, &mut cash);
        let markets = ctx.world.get::<MarketStore>();
        pass.kept = KeptShelf::of(ctx, markets, self.turn);
        if let Some(shelf) = &mut pass.kept[cell] {
            shelf.due = due;
        }
        let reprice = Reprice {
            params: PriceParams::from_config(&ctx.services.database.config),
            due_level_mask: 0,
            inline_level_mask: 0,
            level_elapsed: vec![elapsed; fes_core::WorldLevel::COUNT],
            fork: ctx.services.fork_join,
            step_markets: 0,
        };
        let level = usize::from(pass.level[self.market]);
        let stepped = reprice.stepped(&pass, self.market, cell, level, markets, self.stock);
        *ctx.world.get_mut::<HouseholdCash>() = cash;
        stepped
    }

    /// One period: its demand is sold off the shelf, then the price steps.
    fn period(&mut self) {
        let sold = (self.demand * i64::from(self.elapsed)).min(self.stock);
        self.stock -= sold;
        self.turn += self.elapsed;
        let stepped = self.stepped(sold, 0, 0);
        let cell = self.cell;
        let markets = self.markets();
        markets.price[cell] = stepped.price;
        markets.prev_price[cell] = stepped.prev_price;
    }
}

/// 100 sold and 900 left, 300 of them new, 20 weeks to the next start, four turns since the last
/// step: the price moves as for a shelf that offered 176; the demand it leaves is the same.
#[test]
fn the_price_cell_of_a_kept_good() {
    let mut kept = Shelf::new("grain", 5, 20);
    (kept.stock, kept.elapsed) = (900, 4);
    let mut plain = Shelf::new("grain", 0, 20);
    (plain.stock, plain.elapsed) = (900 - 824, 4);
    let cell = kept.cell;
    for shelf in [&mut kept, &mut plain] {
        shelf.markets().input_bid[cell] = 3;
    }
    let (a, b) = (kept.stepped(100, 300, 0), plain.stepped(100, 176, 0));
    assert_eq!(a, b);
    // Harvest still to come counts like stock on the shelf.
    kept.stock -= 200;
    assert_eq!(kept.stepped(100, 300, 200), a);
}

#[test]
fn the_keep_line_is_the_spoil_rate() {
    for (key, keep, kept) in [
        ("grain", 1, true),
        ("grain", 0, false),
        ("produce", 5, false),
        ("produce", 79, false),
        ("produce", 80, true),
    ] {
        let shelf = Shelf::new(key, keep, 20);
        let ctx = shelf.sim.context();
        let shelves = KeptShelf::of(ctx, ctx.world.get(), shelf.turn);
        assert_eq!(shelves[shelf.cell].is_some(), kept, "{key} at {keep}");
    }
}

/// A year's grain comes in one week.
#[test]
fn a_harvest_does_not_crash_the_grain_price() {
    let [kept, plain] = [5, 0].map(|keep| {
        let mut shelf = Shelf::new("grain", keep, 50);
        shelf.stock = 5200;
        for _ in 0..4 {
            shelf.period();
        }
        shelf.ratio()
    });
    assert!(kept > 800, "{kept}");
    assert!(plain < 800, "without the rule: {plain}");
}

/// A step below one gold is no longer rounded away, so the price drifts a little under the anchor.
#[test]
fn a_market_with_a_years_grain_sits_at_its_anchor() {
    for elapsed in [1, 4] {
        let mut shelf = Shelf::new("grain", 5, 50);
        (shelf.stock, shelf.elapsed) = (5000, elapsed);
        for _ in 0..8 {
            shelf.period();
            let ratio = shelf.ratio();
            assert!((890..=1050).contains(&ratio), "{ratio} of {elapsed}");
        }
    }
}

/// A market that steps every four turns, with the start in the middle of its period: the new
/// harvest is read over the new year, on the shelf or still in the fields.
#[test]
fn a_slow_market_keeps_its_price_across_a_season_start() {
    for due in [0, 4000] {
        let mut shelf = Shelf::new("grain", 5, 2);
        shelf.elapsed = 4;
        // Two weeks' grain was left; 200 of the harvest are sold.
        shelf.stock = 5000 - due;
        shelf.turn += 2;
        let price = shelf.stepped(400, 5200 - due, due).price;
        let ratio = price * 1000 / shelf.anchor();
        assert!((950..=1050).contains(&ratio), "{ratio} with {due} due");
    }
}

#[test]
fn produce_is_priced_on_its_whole_stock() {
    let mut shelf = Shelf::new("produce", 5, 40);
    shelf.stock = 5000;
    let glut = shelf.stepped(100, 0, 0).price;
    shelf.stock = 0;
    let balanced = shelf.stepped(100, 0, 0).price;
    assert!(glut < balanced, "{glut} against {balanced}");
}
