//! Pricing, the forecast and its pass over bids read the same share of the necessities that a place
//! with a chest for the poor can pay (building race plan K-q).
use super::super::{weekly_order, weekly_wish, ShelfView};
use super::{NodeDemand, RetailRegions, RetailScratch};
use crate::agents::buildings::BuildingState;
use crate::economy::household_cash::QUINTILES;
use crate::economy::pricing;
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::Account;
use crate::world::NodeTable;
use fes_core::{Fx, GoodId, WorldLevel};

#[test]
fn the_three_readers_agree() {
    let mut sim = crate::stats::journal_tests::fixture();
    let nodes = sim.context().services.get::<NodeTable>();
    let mut cities = 0..nodes.count() as i32;
    let city = cities.find(|&n| nodes.level_of(n) == WorldLevel::City);
    let node = city.expect("a city") as usize;
    let mut shares = Vec::new();
    for chest in [0, 400, 1_000_000] {
        let world = &mut sim.context_mut().world;
        world.get_mut::<BuildingState>().chest[node] = chest;
        let homes = world.get_mut::<HouseholdCash>();
        homes.desired_necessity[node] = 1_000;
        homes.home_grown.fill(0);
        homes.pending_units.fill(0);
        homes.cash[node] = 0;
        homes.quintile_cash[node * QUINTILES..][..QUINTILES].fill(0);
        homes.spent_settled[node] = homes.spent_year[node] + homes.spent[node];

        let ctx = sim.context();
        let (world, services) = (&ctx.world, &ctx.services);
        let mut settled = world.get::<HouseholdCash>().clone();
        let share = pricing::scratch(services, world, ctx.turn(), &mut settled).budget[node];
        let bids = NodeDemand::of(world, services, node);
        assert_eq!(bids.necessity_budget, share, "chest {chest}");

        let markets = world.get::<MarketStore>();
        let start = markets.market_cell_start[node] as usize;
        let cells = start..start + markets.market_cell_count[node] as usize;
        let shelf = ShelfView::live(markets);
        let buyer = Account::Households(node as i32);
        let mut ordered = 0;
        let goods = &services.database.goods;
        let is_bread = |cell: &usize| {
            let good = GoodId(markets.cell_good[*cell]).base_index();
            goods[good as usize].traits.is_necessity
        };
        for cell in cells.filter(is_bread) {
            let wish = weekly_wish(world, services, node, cell);
            let order = weekly_order(world, &shelf, services, node, cell, buyer);
            let bread = (wish.met - order.owned).max(0);
            let order = order.units - order.luxury;
            assert_eq!(order, Fx::mul_int_raw(bread, share), "cell {cell}");
            ordered += order;
        }
        shares.push((share, ordered));
    }
    assert_eq!(shares[0], (0, 0), "nobody has a coin");
    assert_eq!(shares[1].0, Fx::ONE_RAW * 2 / 5);
    assert_eq!(shares[2].0, Fx::ONE_RAW * 4 / 5, "the poor alone");
    assert!(0 < shares[1].1 && shares[1].1 < shares[2].1, "{shares:?}");
}

/// The purse is empty and the chest full: the bids count on the bread it waits for and on no luxury.
/// `projection` compares both ways of working the queue out.
#[test]
fn no_bid_counts_on_the_chest_for_a_luxury() {
    let mut sim = crate::stats::journal_tests::fixture();
    let nodes = sim.context().services.get::<NodeTable>();
    let mut cities = 0..nodes.count() as i32;
    let city = cities.find(|&n| nodes.level_of(n) == WorldLevel::City);
    let city = city.expect("a city");
    let node = city as usize;
    let markets = sim.world().get::<MarketStore>();
    let start = markets.market_cell_start[node] as usize;
    let mut cells = start..start + markets.market_cell_count[node] as usize;
    let goods = &sim.context().services.database.goods;
    let luxury = cells.find(|&cell| goods[markets.cell_good[cell] as usize].traits.is_luxury);
    let cell = luxury.expect("a luxury");

    let mut sold = |needed: i32| {
        let world = &mut sim.context_mut().world;
        world.get_mut::<BuildingState>().chest[node] = 1_000_000;
        let homes = world.get_mut::<HouseholdCash>();
        homes.cash.fill(0);
        homes.quintile_cash.fill(0);
        homes.pending_units.fill(0);
        homes.pending_necessity.fill(0);
        (homes.pending_units[cell], homes.pending_necessity[cell]) = (5, needed);
        let markets = world.get_mut::<MarketStore>();
        markets.price[cell] = 20;
        let ctx = sim.context();
        let regions = RetailRegions::build(ctx, &[city]);
        let mut curve = CurveMemo::default();
        let mut scratch = RetailScratch::new(ctx, &mut curve);
        regions
            .projection(ctx, &mut scratch, city, cell)
            .queue
            .units
    };
    assert_eq!([sold(0), sold(3)], [0, 3]);
}
