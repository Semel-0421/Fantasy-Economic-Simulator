use crate::agents::credit::{settle_liens, PaidLot};
use crate::agents::{groups::KIND_WHOLESALER, AgentTable, FacilityTable, GroupTable};
use crate::economy::markets::ShelfCustody;
use crate::economy::MarketStore;
use crate::stats::inventory::owner_group;
use crate::stats::{
    distribute_proceeds_as, transfer, transfer_from_buffer, Account, Accrual, GoodsRecord, Record,
    TransferKind,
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

pub(crate) struct SaleCharges {
    pub operator: Account,
    pub commission: i64,
    pub storage: i64,
}

pub(crate) fn take_operator_charges(
    world: &mut WorldState,
    cell: usize,
    seller: Account,
    custody: Option<ShelfCustody>,
    value: i64,
) -> Option<SaleCharges> {
    let markets = world.get::<MarketStore>();
    let operator = market_operator(world, markets, markets.market_for_cell(cell))?;
    let charge_commission = charges_seller(world, operator, seller);
    let payer = custody.map_or(seller, |agency| agency.custodian);
    let charge_storage = charges_seller(world, operator, payer);
    let markets = world.get_mut::<MarketStore>();
    let commission = if charge_commission {
        markets.charge_commission(cell, seller, value)
    } else {
        0
    };
    let storage = if charge_storage {
        markets
            .storage_owed_for(cell, seller, custody)
            .min(value - commission)
    } else {
        0
    };
    markets.record_storage_payment_for(cell, seller, custody, storage);
    Some(SaleCharges {
        operator,
        commission,
        storage,
    })
}

/// Pays the seller's actual proceeds, using only the agreed gross payment to cover charges, then
/// the bills on the lot's pledged units out of them. `lot` is its arrival sequence and custody.
pub(crate) fn cash_market_sale(
    world: &mut WorldState,
    cell: usize,
    sale: GoodsRecord,
    buyer_funds: Option<&mut i64>,
    lot: (u64, Option<ShelfCustody>),
) -> (i64, i64) {
    let kind = TransferKind::Purchase;
    cash_sale_as(kind, world, cell, sale, buyer_funds, lot)
}

/// `cash_market_sale` with the buyer's payment booked as `kind`.
pub(super) fn cash_sale_as(
    kind: TransferKind,
    world: &mut WorldState,
    cell: usize,
    sale: GoodsRecord,
    buyer_funds: Option<&mut i64>,
    (sequence, custody): (u64, Option<ShelfCustody>),
) -> (i64, i64) {
    let seller = sale.seller.canonical(world);
    let (paid, storage) = pay_market_sale(kind, world, cell, sale, buyer_funds, custody);
    if let Account::BankReserve(nation) = seller {
        crate::economy::sovereign_sales::nation_sale_paid(world, nation as usize, paid);
    }
    let lot = PaidLot {
        cell,
        sequence,
        units: sale.qty as i32,
        value: sale.value,
        net: paid,
    };
    settle_liens(world, seller, lot);
    (paid, storage)
}

fn pay_market_sale(
    kind: TransferKind,
    world: &mut WorldState,
    cell: usize,
    sale: GoodsRecord,
    buyer_funds: Option<&mut i64>,
    custody: Option<ShelfCustody>,
) -> (i64, i64) {
    let seller = sale.seller.canonical(world);
    if let Some(charges) = take_operator_charges(world, cell, seller, custody, sale.value) {
        let SaleCharges {
            operator,
            commission: fee,
            storage: rent,
        } = charges;
        if fee + rent > 0 {
            distribute_proceeds_as(
                kind,
                world,
                sale,
                &[
                    (operator, fee, TransferKind::MarketCommission),
                    (operator, rent, TransferKind::StorageFee),
                ],
                buyer_funds,
            );
            return (sale.value - fee - rent, rent);
        }
    }
    let paid = if let Some(funds) = buyer_funds {
        transfer_from_buffer(
            world,
            Record {
                payer: sale.buyer,
                payee: seller,
                amount: sale.value,
                kind,
                turn: sale.turn,
            },
            funds,
        )
    } else {
        transfer(world, sale.buyer, seller, sale.value, kind)
    };
    assert_eq!(
        paid, sale.value,
        "committed market sale exceeded its funding"
    );
    (paid, 0)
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
