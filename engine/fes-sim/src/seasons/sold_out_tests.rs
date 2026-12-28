use super::sold_out::{longest_sold_out, WeekDemand};
use crate::agents::production::seed::tests::clear_shelves;
use crate::agents::{FacilityTable, InputStore, ProductionSystem};
use crate::economy::{HouseholdCash, MarketStore, PricingSystem};
use crate::world::{Component, NodeTable};
use crate::{SimContext, Simulation, SimulationBuilder, System};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::testing::free_data_dir;
use fes_core::{QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

const LIMIT: usize = 8;

fn world() -> Simulation {
    world_every(1)
}

/// A world whose city markets reprice every `period` turns.
fn world_every(period: i32) -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.tier_cadences[WorldLevel::City as usize].period = period;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

fn good(ctx: &SimContext, key: &str) -> i32 {
    let db = &ctx.services.database;
    db.try_get_good(key, QualityGrade::Low).unwrap().0
}

fn week(ctx: &SimContext) -> &WeekDemand {
    ctx.world.get()
}

/// A world whose mills find no grain, with the cell one of them buys in.
struct BareMill {
    sim: Simulation,
    cell: usize,
}

impl BareMill {
    fn new() -> Self {
        let mut mill = Self {
            sim: world(),
            cell: 0,
        };
        mill.run();
        let markets = mill.sim.world().get::<MarketStore>();
        let base = good(mill.sim.context(), "grain") >> 2;
        mill.cell = (0..markets.cell_count())
            .find(|&c| markets.cell_good[c] >> 2 == base && markets.input_bid[c] > 0)
            .expect("a mill that bids");
        mill
    }

    /// One production week on bare shelves and empty stores.
    fn run(&mut self) -> bool {
        let grain = good(self.sim.context(), "grain");
        let ctx = self.sim.context_mut();
        clear_shelves(ctx, grain);
        let facilities = ctx.world.get::<FacilityTable>().count();
        let store = ctx.world.get_mut::<InputStore>();
        for f in 0..facilities {
            for g in grain..grain + QualityGrade::COUNT as i32 {
                store.clear(f, g);
            }
        }
        ctx.world.get_mut::<MarketStore>().input_bid.fill(0);
        ProductionSystem.execute(ctx).unwrap();
        clear_shelves(ctx, grain);
        week(ctx).sold_out(ctx.world.get::<MarketStore>(), &[self.cell])
    }

    fn price(&mut self, times: i32) {
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        markets.price[self.cell] *= times;
    }

    fn bid_price(&self) -> i32 {
        self.sim.world().get::<MarketStore>().input_bid[self.cell]
    }
}

#[test]
fn eight_weeks_pass_and_nine_do_not() {
    let run = |weeks: usize| [vec![false], vec![true; weeks], vec![false, true]].concat();
    assert!(longest_sold_out(&run(8)) <= LIMIT);
    assert!(longest_sold_out(&run(9)) > LIMIT);
    assert_eq!(longest_sold_out(&[]), 0);
}

#[test]
fn an_empty_grain_shelf_with_a_mills_bid_is_sold_out() {
    let mut mill = BareMill::new();
    let weeks: Vec<bool> = (0..9).map(|_| mill.run()).collect();
    assert_eq!(longest_sold_out(&weeks), 9);

    mill.price(20);
    let weeks: Vec<bool> = (0..9).map(|_| mill.run()).collect();
    assert_eq!(mill.bid_price(), 0, "grain this dear is not bid for");
    assert_eq!(longest_sold_out(&weeks), 9);

    let closed = |mill: &mut BareMill, level| {
        let table = mill.sim.context_mut().world.get_mut::<FacilityTable>();
        std::mem::replace(&mut table.level, level)
    };
    let weeks: Vec<bool> = (0..9)
        .map(|week| {
            if week != 4 {
                return mill.run();
            }
            let shut = vec![0; mill.sim.world().get::<FacilityTable>().count()];
            let open = closed(&mut mill, shut);
            let out = mill.run();
            closed(&mut mill, open);
            out
        })
        .collect();
    assert_eq!(longest_sold_out(&weeks), 4);
}

/// A city's bread cell after one pricing pass with no bread on any shelf.
fn hungry() -> (Simulation, usize) {
    let mut sim = world();
    let bread = good(sim.context(), "bread");
    clear_shelves(sim.context_mut(), bread);
    let nodes = sim.context().services.get::<NodeTable>();
    let node = (0..nodes.count()).find(|&n| {
        let markets = sim.world().get::<MarketStore>();
        nodes.level_of(n as i32) == WorldLevel::City && markets.try_find_cell(n, bread).is_some()
    });
    let markets = sim.world().get::<MarketStore>();
    let cell = markets.try_find_cell(node.unwrap(), bread).unwrap();
    PricingSystem::default().execute(sim.context_mut()).unwrap();
    (sim, cell)
}

#[test]
fn an_unmet_household_wish_is_wanted_in_its_week() {
    let (mut sim, cell) = hungry();
    let ctx = sim.context_mut();
    assert!(week(ctx).unmet[cell] > 0);
    assert!(week(ctx).sold_out(ctx.world.get::<MarketStore>(), &[cell]));

    ctx.world.get_mut::<MarketStore>().stock.fill(1_000_000);
    PricingSystem::default().execute(ctx).unwrap();
    assert_eq!(week(ctx).unmet[cell], 0);
}

#[test]
fn a_week_without_a_clearing_has_no_shortage() {
    let mut sim = world_every(4);
    while sim.context().is_due(WorldLevel::City) {
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    let bread = good(ctx, "bread");
    clear_shelves(ctx, bread);
    let markets = ctx.world.get::<MarketStore>();
    let (starts, counts) = (&markets.market_cell_start, &markets.market_cell_count);
    let nodes = ctx.services.get::<NodeTable>();
    let cells: Vec<usize> = (0..nodes.count())
        .filter(|&n| nodes.level_of(n as i32) == WorldLevel::City)
        .flat_map(|n| starts[n] as usize..(starts[n] + counts[n]) as usize)
        .collect();
    ctx.world.get_mut::<WeekDemand>().unmet.fill(9);
    ctx.world.get_mut::<HouseholdCash>().cash.fill(1_000_000);
    PricingSystem::default().execute(ctx).unwrap();
    let pending = &ctx.world.get::<HouseholdCash>().pending_units;
    assert!(cells.iter().any(|&c| pending[c] > 0));
    assert!(cells.iter().all(|&c| week(ctx).unmet[c] == 0));
}

#[test]
fn a_slow_market_does_not_reuse_last_weeks_bid() {
    let mut mill = BareMill::new();
    assert!(week(mill.sim.context()).wanted(mill.cell));
    let ctx = mill.sim.context_mut();
    ctx.world.get_mut::<FacilityTable>().level.fill(0);
    let kept = ctx.world.get::<MarketStore>().input_bid[mill.cell];
    ProductionSystem.execute(ctx).unwrap();
    // The bid waits for the market's next repricing; the need was last week's.
    assert_eq!(ctx.world.get::<MarketStore>().input_bid[mill.cell], kept);
    assert!(kept > 0 && !week(ctx).wanted(mill.cell));
}

#[test]
fn week_demand_survives_save_and_load() {
    let mut sim = world();
    sim.context_mut().world.get_mut::<WeekDemand>().unmet[3] = 5;
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_eq!(week(loaded.context()), week(sim.context()));

    let mut bad = WeekDemand::new(2);
    bad.unmet[1] = -1;
    let mut w = DotNetWriter::new(Vec::new());
    bad.write(&mut w);
    let bytes = w.into_inner();
    let read = |cells| WeekDemand::new(cells).read(&mut DotNetReader::new(&bytes), 1);
    assert!(read(2).is_err() && read(3).is_err());
}
