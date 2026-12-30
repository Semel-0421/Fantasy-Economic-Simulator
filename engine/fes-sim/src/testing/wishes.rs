//! What households wish of a good in a week, as each of its readers works it out.
use crate::agents::demand_forecast::{weekly_wish, RetailScratch};
use crate::context::SimContext;
use crate::economy::pricing::demand::{CurveMemo, WeeklyWish};
use crate::economy::pricing::fresh::FreshGroups;
use crate::economy::pricing::scratch;
use crate::economy::{HouseholdCash, MarketStore};

/// A shelf of a place: the wish of the pricing step, of the forecast and of a merchant's bid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wishes {
    pub node: usize,
    pub cell: usize,
    pub readers: [WeeklyWish; 3],
}

/// By shelf, before the budget. Foods of a group are left out: all readers take theirs from
/// `FreshGroups`. Settles the households, as the pricing step does first.
pub fn wishes(ctx: &mut SimContext) -> Vec<Wishes> {
    let mut cash = ctx.world.get::<HouseholdCash>().clone();
    let pass = scratch(&ctx.services, &ctx.world, ctx.turn(), &mut cash);
    let mut curve = CurveMemo::default();
    curve.prepare(&pass.demand);
    let markets = ctx.world.get::<MarketStore>();
    let groups = ctx.world.get::<FreshGroups>();
    let mut wishes = Vec::new();
    for node in 0..markets.market_count() {
        let start = markets.market_cell_start[node] as usize;
        let cells = start..start + markets.market_cell_count[node] as usize;
        for cell in cells.filter(|&cell| groups.portion(cell).is_none()) {
            let (good, price) = (markets.cell_good[cell] as usize, markets.price[cell]);
            let value = pass.value_mul(node, cell, markets);
            let wish = pass.own_wish(node, good, price, value, markets, &mut curve);
            let readers = [wish; 3];
            wishes.push(Wishes {
                node,
                cell,
                readers,
            });
        }
    }
    *ctx.world.get_mut::<HouseholdCash>() = cash;
    let mut bids = RetailScratch::new(ctx, &mut curve);
    for Wishes {
        node,
        cell,
        readers,
    } in &mut wishes
    {
        readers[1] = weekly_wish(&ctx.world, &ctx.services, *node, *cell);
        readers[2] = bids.wish(ctx, *node, *cell);
    }
    wishes
}
