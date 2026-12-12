use crate::agents::{groups::KIND_WHOLESALER, AgentTable, FacilityTable, GroupTable};
use crate::economy::MarketStore;
use crate::stats::inventory::owner_group;
use crate::stats::{
    distribute_sale_proceeds, transfer, transfer_from_buffer, Account, Accrual, GoodsRecord,
    Record, TransferKind,
};
use crate::{SimContext, SimError, WorldState};
use std::collections::BTreeMap;

pub(crate) fn market_operator(
    world: &WorldState,
    store: &MarketStore,
    market: i32,
) -> Option<Account> {
    if !store.commission_enabled() && !store.has_storage_charges() {
        return None;
    }
    let groups = world.get::<GroupTable>();
    (0..groups.count())
        .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == market)
        .map(|g| Account::Group(g as i32))
}

pub(crate) fn charges_seller(world: &WorldState, operator: Account, seller: Account) -> bool {
    owner_group(world, operator) != owner_group(world, seller)
}

/// Pays the seller's actual proceeds, using only the agreed gross payment to cover charges.
pub(crate) fn cash_market_sale(
    world: &mut WorldState,
    cell: usize,
    sale: GoodsRecord,
    buyer_funds: Option<&mut i64>,
) -> i64 {
    let market = world.get::<MarketStore>().market_for_cell(cell);
    let seller = sale.seller.canonical(world);
    if let Some(operator) = market_operator(world, world.get::<MarketStore>(), market)
        .filter(|&operator| charges_seller(world, operator, seller))
    {
        let markets = world.get_mut::<MarketStore>();
        let fee = markets.charge_commission(cell, seller, sale.value);
        let rent = markets.storage_owed(cell, seller).min(sale.value - fee);
        if fee + rent > 0 {
            distribute_sale_proceeds(
                world,
                sale,
                &[
                    (operator, fee, TransferKind::MarketCommission),
                    (operator, rent, TransferKind::StorageFee),
                ],
                buyer_funds,
            );
            if rent > 0 {
                world
                    .get_mut::<MarketStore>()
                    .record_storage_payment(cell, seller, rent);
            }
            return sale.value - fee - rent;
        }
    }
    let paid = if let Some(funds) = buyer_funds {
        transfer_from_buffer(
            world,
            Record {
                payer: sale.buyer,
                payee: seller,
                amount: sale.value,
                kind: TransferKind::Purchase,
                turn: sale.turn,
            },
            funds,
        )
    } else {
        transfer(
            world,
            sale.buyer,
            seller,
            sale.value,
            TransferKind::Purchase,
        )
    };
    assert_eq!(
        paid, sale.value,
        "committed market sale exceeded its funding"
    );
    paid
}

pub(crate) fn accrue_storage(ctx: &mut SimContext) -> Result<(), SimError> {
    if !ctx
        .world
        .try_get::<MarketStore>()
        .is_some_and(MarketStore::storage_enabled)
    {
        return Ok(());
    }
    let groups = ctx.world.get::<GroupTable>();
    let mut operators = BTreeMap::new();
    for g in 0..groups.count() {
        if groups.kind[g] == KIND_WHOLESALER {
            operators.entry(groups.node[g]).or_insert(g as i32);
        }
    }
    let merchants = ctx.world.get::<AgentTable>().group.clone();
    let facilities = ctx.world.get::<FacilityTable>().group.clone();
    let turn = ctx.turn();
    let visible_operator = |market, seller| {
        let g = *operators.get(&market)?;
        let seller_group = match seller {
            Account::Group(id) => Some(id),
            Account::Merchant(id) => merchants.get(id as usize).copied(),
            Account::Facility(id) => facilities.get(id as usize).copied(),
            _ => None,
        };
        (seller_group != Some(g)).then_some(Account::Group(g))
    };
    let amounts = ctx
        .world
        .get_mut::<MarketStore>()
        .assess_storage_week(turn, visible_operator)?;
    for (market, payer, amount) in amounts {
        ctx.world.journal.accrue(Accrual {
            week: turn,
            payer,
            payee: Account::Group(operators[&market]),
            kind: TransferKind::StorageFee,
            amount,
        });
    }
    Ok(())
}
