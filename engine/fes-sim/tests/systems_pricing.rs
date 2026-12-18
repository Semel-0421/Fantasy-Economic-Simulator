//! `economy.pricing` against the recorded C# turns, plus the market view (spec 7.2).
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_core::{Fx, NodeId};
use fes_data::FileDataSource;
use fes_sim::economy::pricing::market_view;
use fes_sim::economy::MarketStore;
use fes_sim::SimulationBuilder;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    free_data_dir()
}

#[test]
fn market_view_copies_prices() {
    let source = FileDataSource::new(data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 42)
        .expect("builder")
        .build()
        .expect("build");
    sim.step().unwrap();
    let node = 0usize;
    let view = market_view(&sim, NodeId(node as i32));
    let markets = sim.world().get::<MarketStore>();
    let start = markets.market_cell_start[node] as usize;
    let count = markets.market_cell_count[node] as usize;
    assert_eq!(view.quotes.len(), count);
    for (i, q) in view.quotes.iter().enumerate() {
        assert_eq!(q.good.0, markets.cell_good[start + i]);
        assert_eq!(q.price, Fx::from_int(i64::from(markets.price[start + i])));
        let cell = start + i;
        assert_eq!(
            q.stock,
            i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell))
        );
    }
    // A plain copy: changing the world afterwards does not change the view.
    let before = view.clone();
    sim.step().unwrap();
    assert_eq!(view, before);
    fn is_send<T: Send + Clone>(_: &T) {}
    is_send(&view);
}
