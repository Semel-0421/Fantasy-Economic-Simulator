//! A plot to build on: whether a place has one, what it costs and how it is taken (DEC-128).
use super::asset_prices::land_price;
use super::land::LandState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_data::SimulationConfig;

/// Where a founder may build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plot {
    /// A free plot of the place at the day's price of its land, paid to its households.
    Town { price: i64 },
}

impl Plot {
    /// All the founder needs for it.
    pub fn cost(&self) -> i64 {
        match *self {
            Self::Town { price } => price,
        }
    }
}

/// The plot that `_buyer` could take at `node`; none in a full place.
pub(crate) fn plot_for(
    world: &WorldState,
    (nodes, config): (&NodeTable, &SimulationConfig),
    node: i32,
    _buyer: Account,
) -> Option<Plot> {
    let n = node as usize;
    let is_free = world.get::<LandState>().free(n) > 0;
    is_free.then(|| Plot::Town {
        price: land_price(world, nodes, config, n),
    })
}

/// `buyer` pays for the plot and builds on it; the coins paid.
pub(crate) fn take_plot(
    world: &mut WorldState,
    plot: Plot,
    node: i32,
    buyer: Account,
    kind: TransferKind,
) -> i64 {
    let Plot::Town { price } = plot;
    let land = world.get_mut::<LandState>();
    if land.free(node as usize) > 0 {
        land.used[node as usize] += 1;
    }
    transfer(world, buyer, Account::Households(node), price, kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::GroupTable;
    use crate::stats::journal_tests::fixture;

    #[test]
    fn a_full_place_sells_no_plot_and_keeps_its_count() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let (node, buyer) = (ctx.world.get::<GroupTable>().node[0], Account::Group(0));
        let n = node as usize;
        ctx.world.get_mut::<GroupTable>().cash[0] = 1000;
        let land = ctx.world.get_mut::<LandState>();
        land.plots[n] = land.used[n] + land.player_plots[n] + 1;
        let used = land.used[n];
        let config = &ctx.services.database.config;
        let on_sale = |world: &WorldState| {
            let nodes = ctx.services.get::<NodeTable>();
            let price = land_price(world, nodes, config, n);
            (plot_for(world, (nodes, config), node, buyer), price)
        };
        let (plot, price) = on_sale(&ctx.world);
        assert_eq!(plot, Some(Plot::Town { price }));
        let plot = Plot::Town { price: 300 };
        assert_eq!(plot.cost(), 300);
        // The second is for whoever was promised one before the place was full.
        for (paid, count) in [(300, used + 1), (600, used + 1)] {
            let kind = TransferKind::Construction;
            assert_eq!(take_plot(&mut ctx.world, plot, node, buyer, kind), 300);
            assert_eq!(ctx.world.get::<GroupTable>().cash[0], 1000 - paid);
            assert_eq!(ctx.world.get::<LandState>().used[n], count);
            assert_eq!(on_sale(&ctx.world).0, None);
        }
    }
}
