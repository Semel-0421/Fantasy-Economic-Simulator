//! The free stock of a stopped company, including goods still with a carrier (NC26).
use crate::agents::intermediation::carriage::dispatch::holder_node;
use crate::agents::merchants::exits::estate::{shelve_lot, StoredGoods};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{CargoTable, GroupTable};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use std::collections::BTreeSet;

pub(super) fn step(ctx: &mut SimContext, group: i32, expired: bool) {
    let home = ctx.world.get::<GroupTable>().node[group as usize];
    let owner = Account::Group(group);
    let heirs = Account::Households(home);
    let currency = node_currency(ctx.services.get(), home);
    unload(ctx, group, currency, expired.then_some(heirs));

    let markets = ctx.world.get::<MarketStore>();
    let lots = markets.free_lots(owner, None);
    if expired {
        let mut chosen: Vec<_> = lots
            .map(|(cell, lot)| (cell, lot.sequence, lot.units))
            .collect();
        chosen
            .sort_unstable_by_key(|&(cell, sequence, _)| (markets.market_for_cell(cell), sequence));
        MarketStore::move_titled(ctx, owner, heirs, &chosen);
        crate::agents::plots::pass_on(&mut ctx.world, owner, heirs);
    } else {
        let nodes = ctx.services.get::<NodeTable>();
        let abroad: BTreeSet<_> = lots
            .map(|(cell, _)| cell)
            .filter(|&cell| node_currency(nodes, markets.market_for_cell(cell)) != currency)
            .collect();
        let markets = ctx.world.get_mut::<MarketStore>();
        for cell in abroad {
            markets.lots.reserve_for_foreign_settlement(cell, owner);
        }
    }
}

/// A contract or a journey holds only the loads it covers. Taking the company's whole
/// stock here would remove those titles from the carrier as well.
fn unload(ctx: &mut SimContext, group: i32, currency: i32, heirs: Option<Account>) {
    let owner = Account::Group(group);
    let cargo = ctx.world.get::<CargoTable>();
    let loads: BTreeSet<_> = cargo
        .basis_lots()
        .filter(|(_, _, lot)| lot.title() == Some(owner) && lot.contract_id().is_none())
        .map(|(holder, good, _)| (holder, good))
        .collect();
    for (holder, good) in loads {
        let Some(node) = holder_node(&ctx.world, holder) else {
            continue;
        };
        let markets = ctx.world.get::<MarketStore>();
        let shelf = find_nearest_market(ctx.services.get(), markets, node, good);
        let available = ctx
            .world
            .get::<CargoTable>()
            .available_title(holder, good, owner);
        let room = shelf.map_or(0, |(_, cell)| markets.consign_room(cell));
        let units = if heirs.is_some() {
            available
        } else {
            available.min(room)
        };
        if units == 0 {
            continue;
        }
        CargoTable::drop_exit_stock(ctx);
        let loads = ctx
            .world
            .get_mut::<CargoTable>()
            .take_available_title(holder, good, owner, units);
        for lot in loads {
            let mut goods = StoredGoods {
                batch: ctx.turn(),
                node,
                good,
                lot,
                pledged_to: None,
            };
            shelve_lot(ctx, (group, currency), &mut goods);
            // An unsold load without shelf space changes owner in place at the limit.
            let mut rest = goods.lot;
            if rest.units > 0 {
                rest.basis_currency = rest.basis_currency.or(rest.basis.map(|_| currency));
                ctx.world.get_mut::<CargoTable>().add_titled_lot(
                    holder,
                    good,
                    heirs.unwrap_or(owner),
                    None,
                    rest,
                );
            }
        }
    }
}
