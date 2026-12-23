//! W2a. Weekly purchases of jewellery and plate for the treasury and noble houses.
use super::coinage::Coinage;
use super::markets::{lot_owner_currency, MarketStore};
use super::metal_purchases::need;
use super::metals_math::permille_of;
use super::settlement::settle_market_purchase;
use super::treasure::{is_piece, keep, Holder, Treasure};
use crate::agents::NobleState;
use crate::context::Services;
use crate::stats::{Account, GoodsRecord};
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimClock;

pub fn noble_purchases(world: &mut WorldState, services: &Services, noble: usize, outflow: i64) {
    let budget = permille_of(outflow, services.database.config.treasure.noble_permille)
        .min(world.get::<NobleState>().cash[noble]);
    buy(
        world,
        services.get(),
        noble,
        Account::Noble(noble as i32),
        Holder::Noble(noble as i32),
        budget,
    );
}

pub fn crown_purchases(world: &mut WorldState, services: &Services, nation: usize) {
    if world.get::<Coinage>().suspended[nation] {
        return;
    }
    let need = need(world, services, nation);
    if need.gap_value > 0 {
        return;
    }
    let budget = permille_of(
        need.excess,
        services.database.config.treasure.crown_permille,
    );
    let nodes = services.get::<NodeTable>();
    let capital = services
        .get::<NodeBanks>()
        .nation_node(nodes, nation as i32);
    buy(
        world,
        nodes,
        capital as usize,
        Account::BankReserve(nation as i32),
        Holder::Crown(nation as i32),
        budget,
    );
}

/// Offers on a market as (price, item, cell), in item order.
pub(super) fn pieces(world: &WorldState, market: usize) -> Vec<(i64, i32, usize)> {
    let markets = world.get::<MarketStore>();
    world
        .get::<Treasure>()
        .items
        .iter()
        .copied()
        .filter(|&item| is_piece(world, item))
        .filter_map(|item| {
            let cell = markets.try_find_cell(market, item)?;
            let price = i64::from(markets.price[cell]);
            (price > 0).then_some((price, item, cell))
        })
        .collect()
}

fn buy(
    world: &mut WorldState,
    nodes: &NodeTable,
    node: usize,
    buyer: Account,
    holder: Holder,
    mut budget: i64,
) {
    if budget <= 0 {
        return;
    }
    let mut offers = pieces(world, nodes.core[node] as usize);
    offers.sort_unstable();
    let turn = world.get::<SimClock>().turn;
    for (price, good, cell) in offers {
        if price > budget {
            break;
        }
        let units = (budget / price).min(i64::from(i32::MAX)) as i32;
        let lots = world
            .get::<MarketStore>()
            .quote_open_where(cell, buyer, units, |owner| {
                lot_owner_currency(world, nodes, owner) == Some(nodes.continent[node])
            });
        if lots.is_empty() {
            continue;
        }
        assert!(world.get_mut::<MarketStore>().consume_owned(cell, &lots));
        for lot in lots {
            let qty = i64::from(lot.units);
            let value = qty * price;
            let goods = GoodsRecord {
                seller: lot.owner,
                buyer,
                good,
                qty,
                value,
                turn,
            };
            settle_market_purchase(world, cell, goods, lot);
            keep(world, holder, good, qty);
            budget -= value;
        }
    }
}
