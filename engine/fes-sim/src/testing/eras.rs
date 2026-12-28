//! What the tests of the era change do to a world by hand.
use crate::agents::eras::TradeState;
use crate::agents::research::Research;
use crate::economy::MarketStore;
use crate::stats::prices::PricePeriod;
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

/// Asks `times` the usual price for a good in every market.
pub fn make_dear(world: &mut WorldState, good: GoodId, times: i32) {
    let markets = world.get_mut::<MarketStore>();
    let price = markets.good_usual_price[good.0 as usize] * times;
    let cells = markets.cell_good.iter().zip(&mut markets.price);
    for (_, asked) in cells.filter(|(&held, _)| held == good.0) {
        *asked = price;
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

/// The index of the whole world, base 10000, of `year` against the basket of `base`.
pub fn price_index(sim: &mut Simulation, [base, year]: [PricePeriod; 2]) -> Option<i128> {
    let period = (year.year, year.quarter);
    let ctx = sim.context_mut();
    ctx.world.price_evidence.second_year = Some(base);
    ctx.world.price_evidence.yearly = [year].into();
    let nodes = ctx.services.get::<NodeTable>();
    crate::stats::office::world_price_index(ctx, nodes, period)
}
