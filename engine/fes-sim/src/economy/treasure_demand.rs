//! W2a. Weekly purchases of jewellery and plate for the treasury and noble houses.
use super::coinage::Coinage;
use super::fiscal::Fiscal;
use super::markets::{lot_owner_currency, MarketStore};
use super::metal_purchases::need;
use super::metals_math::permille_of;
use super::settlement::settle_market_purchase;
use super::treasure::{is_piece, keep, location, Holder, Treasure};
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::{BankState, NobleState};
use crate::context::Services;
use crate::stats::{Account, GoodsRecord};
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimClock;

/// The house buys pieces for a part of this week's `outflow`, as far as the purse still holds it.
pub fn noble_purchases(world: &mut WorldState, services: &Services, noble: usize, outflow: i64) {
    let budget = permille_of(outflow, services.database.config.treasure.noble_permille)
        .min(world.get::<NobleState>().cash[noble]);
    buy(world, services.get(), Holder::Noble(noble as i32), budget);
}

/// The court of a nation at its bullion target buys pieces for a part of the crown's purse. The
/// state comes first: the purse keeps its coins while the nation is behind or under its target.
pub fn crown_purchases(world: &mut WorldState, services: &Services, nation: usize) {
    if world.get::<Coinage>().suspended[nation] {
        return;
    }
    if world.get::<BankState>().held(nation) || need(world, services, nation).gap_value > 0 {
        return;
    }
    let config = &services.database.config;
    let nodes = services.get::<NodeTable>();
    let id = nation as i32;
    if raw_state_excess(world, nodes, services.get::<NodeBanks>(), config, id) < 0 {
        return;
    }
    let budget = permille_of(
        world.get::<Fiscal>().crown[nation],
        config.treasure.crown_permille,
    );
    let spent = buy(world, nodes, Holder::Crown(id), budget);
    world.get_mut::<Fiscal>().crown_spent[nation] += spent;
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

/// Whole pieces on the holder's market, the cheapest item first, until the budget ends. Returns the
/// coins paid.
fn buy(world: &mut WorldState, nodes: &NodeTable, holder: Holder, mut budget: i64) -> i64 {
    if budget <= 0 {
        return 0;
    }
    let whole = budget;
    let (market, buyer) = location(world, holder);
    // The crown buys nothing its nation or its own purse offers.
    let own_lots = match holder {
        Holder::Crown(n) => Account::BankReserve(n),
        _ => buyer,
    };
    let mut offers = pieces(world, market);
    offers.sort_unstable();
    let turn = world.get::<SimClock>().turn;
    for (price, good, cell) in offers {
        if price > budget {
            break;
        }
        let units = (budget / price).min(i64::from(i32::MAX)) as i32;
        let lots = world
            .get::<MarketStore>()
            .quote_open_where(cell, own_lots, units, |owner| {
                owner != buyer
                    && lot_owner_currency(world, nodes, owner) == Some(nodes.continent[market])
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
    whole - budget
}
