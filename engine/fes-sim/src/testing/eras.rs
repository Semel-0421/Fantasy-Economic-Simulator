//! What the tests of the era change do to a world by hand.
use crate::agents::eras::TradeState;
use crate::agents::research::{Purse, Research, RoyaltyYear};
use crate::agents::{FacilityTable, PurseState};
use crate::economy::MarketStore;
use crate::stats::prices::{BasketYear, PricePeriod};
use crate::world::{NodeTable, WorldState};
use crate::{Simulation, SimulationBuilder};
use fes_core::GoodId;
use fes_data::research::TechId;
use fes_data::{EraSpan, FileDataSource};

/// The flat sample world that starts in era 1 and holds all four.
pub fn four_eras() -> Simulation {
    let source = FileDataSource::new(fes_core::testing::flat_free_data_dir());
    let builder = SimulationBuilder::from_data_in(&source, EraSpan { start: 1, last: 4 }, 42);
    builder.expect("builder").build().expect("build")
}

/// `four_eras` with era 2 known everywhere, and a toolsmith of it, which needs no machines.
pub fn toolsmith() -> (Simulation, usize) {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let world = &mut sim.context_mut().world;
    let nations = world.get::<PurseState>().nation_nodes.len() as i32;
    let techs = db.techs().iter().enumerate();
    for (tech, _) in techs.filter(|(_, tech)| tech.era == 2) {
        (0..nations).for_each(|nation| finish(world, nation, tech as TechId));
    }
    let f = open_row(&sim, "toolsmith");
    (sim, f)
}

/// The first open workshop of a type.
pub fn open_row(sim: &Simulation, key: &str) -> usize {
    let (db, table) = (
        &sim.context().services.database,
        sim.world().get::<FacilityTable>(),
    );
    let is_open =
        |&f: &usize| db.facilities[table.def_index[f] as usize].key == key && table.level[f] > 0;
    let found = (0..table.count()).find(is_open);
    found.expect("an open workshop")
}

/// Asks `times` the usual price for a good in every market.
pub fn make_dear(world: &mut WorldState, good: GoodId, times: i32) {
    set_price(world, good, i64::from(times) * 1000);
}

/// Asks so many thousandths of the usual price for a good in every market.
pub fn set_price(world: &mut WorldState, good: GoodId, permille: i64) {
    let markets = world.get_mut::<MarketStore>();
    let usual = i64::from(markets.good_usual_price[good.0 as usize]);
    let cells = markets.cell_good.iter().zip(&mut markets.price);
    for (_, asked) in cells.filter(|(&held, _)| held == good.0) {
        *asked = (usual * permille / 1000) as i32;
    }
}

/// Gives a good another base price, which is also what it usually costs.
pub fn set_base_price(markets: &mut MarketStore, good: i32, price: i32) {
    markets.good_base_price[good as usize] = price;
    markets.good_usual_price[good as usize] = price;
}

/// Gives the base good of `good` a cost figure, in permille of its base price.
pub fn set_figure(world: &mut WorldState, good: GoodId, figure: i32) {
    let trade = world.get_mut::<TradeState>();
    trade.figure[good.base_index() as usize] = figure;
    let trade = trade.clone();
    world.get_mut::<MarketStore>().apply_eras(&trade);
}

/// Finishes a node of the research tree in `nation`.
pub fn finish(world: &mut WorldState, nation: i32, tech: TechId) {
    let turn = world.get::<crate::SimClock>().turn;
    let research = world.get_mut::<Research>();
    research.tree.finish(nation, tech, turn);
}

/// Books what `group` got and paid for rights and research in `year`.
pub fn book_royalties(world: &mut WorldState, year: i32, group: i32, entry: RoyaltyYear) {
    let books = &mut world.get_mut::<Research>().rights.books;
    books.book(year, Purse::Group(group), entry);
}

/// The index of the whole world, base 10000, of `year` against the basket of `base`.
pub fn price_index(sim: &mut Simulation, [base, year]: [PricePeriod; 2]) -> Option<i128> {
    let period = (year.year, year.quarter);
    let ctx = sim.context_mut();
    ctx.world.price_evidence.baskets = vec![BasketYear {
        year: base.year,
        period: base,
        link: Default::default(),
    }];
    ctx.world.price_evidence.yearly = [year].into();
    let nodes = ctx.services.get::<NodeTable>();
    crate::stats::office::world_price_index(ctx, nodes, period)
}

/// Give a fixture a workshop waiting for its commitments to end.
pub fn set_closing(world: &mut WorldState, f: usize, state: crate::seasons::crops::Closing) {
    world
        .get_mut::<crate::seasons::crops::StandingCrops>()
        .set_closing(f, state);
}
