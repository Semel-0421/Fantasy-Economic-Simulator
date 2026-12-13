use super::*;

pub(super) fn validate_foreign_household_sales(journal: &Journal) -> Result<(), SimError> {
    let mut next_cash = 0;
    let mut next_goods = 0;
    for (&index, sale) in &journal.foreign_household_sales {
        let invalid_link = || invalid("invalid foreign household sale link");
        let flow = journal.foreign.get(index).ok_or_else(invalid_link)?;
        let goods = journal.goods.get(sale.goods).ok_or_else(invalid_link)?;
        let ([paid], [received]) = (&flow.paid[..], &flow.received[..]) else {
            return Err(invalid_link());
        };
        let paid_leg = journal.records.get(*paid).ok_or_else(invalid_link)?;
        let received_leg = journal.records.get(*received).ok_or_else(invalid_link)?;
        if sale.goods < next_goods
            || sale.first_charge < next_cash
            || *received != *paid + 1
            || journal.goods_currencies.get(&sale.goods) != Some(&flow.origin)
            || journal.withheld_resale_fees.contains_key(&index)
            || journal.quoted_purchases.binary_search(&index).is_ok()
            || !matches!(goods.buyer, Account::Households(_))
            || paid_leg.payer != goods.buyer
            || paid_leg.payee != Account::InternationalReserve(flow.origin)
            || received_leg.payer != Account::InternationalReserve(flow.destination)
            || received_leg.payee != goods.seller
            || [paid_leg, received_leg].iter().any(|leg| {
                leg.kind != TransferKind::Purchase || leg.turn != goods.turn || leg.amount <= 0
            })
            || !(0..=received_leg.amount).contains(&sale.fee)
        {
            return Err(invalid_link());
        }
        let charges = journal
            .records
            .get(sale.first_charge..*paid)
            .ok_or_else(invalid_link)?;
        let rank = |kind| match kind {
            TransferKind::Tax => Some(0),
            TransferKind::MarketCommission => Some(1),
            TransferKind::StorageFee => Some(2),
            _ => None,
        };
        let mut charge_rank = None;
        let gross = charges.iter().try_fold(paid_leg.amount, |gross, leg| {
            let kind = rank(leg.kind)?;
            if charge_rank.is_some_and(|previous| kind <= previous)
                || leg.payer != goods.buyer
                || leg.turn != goods.turn
                || leg.amount <= 0
            {
                return None;
            }
            charge_rank = Some(kind);
            gross.checked_add(leg.amount)
        });
        if gross != Some(goods.value) {
            return Err(invalid_link());
        }
        next_cash = *received + 1;
        next_goods = sale.goods + 1;
        if sale.fee > 0 {
            let expected = Record {
                payer: goods.seller,
                payee: Account::InternationalReserve(flow.destination),
                amount: sale.fee,
                turn: goods.turn,
                kind: TransferKind::FxFee,
            };
            if journal.records.get(next_cash) != Some(&expected) {
                return Err(invalid_link());
            }
            next_cash += 1;
        }
    }
    Ok(())
}

pub(super) fn validate_quoted_purchases(journal: &Journal) -> Result<(), SimError> {
    let quotes = &journal.quoted_purchases;
    if quotes
        .last()
        .is_some_and(|&index| index >= journal.foreign.len())
        || !quotes.windows(2).all(|pair| pair[0] < pair[1])
    {
        return Err(invalid("invalid foreign purchase quote link"));
    }
    if journal.withheld_resale_fees.iter().any(|(&flow, &fee)| {
        fee < 0
            || quotes.binary_search(&flow).is_ok()
            || !journal.foreign.get(flow).is_some_and(|flow| {
                flow.paid.len() == 1
                    && flow.received.len() == 1
                    && journal
                        .records
                        .get(flow.paid[0])
                        .is_some_and(|leg| leg.kind == TransferKind::Purchase)
                    && journal.records.get(flow.received[0]).is_some_and(|leg| {
                        leg.kind == TransferKind::Purchase
                            && leg.amount > 0
                            && leg.amount.checked_add(fee).is_some()
                    })
            })
    }) {
        return Err(invalid("invalid foreign resale fee link"));
    }
    Ok(())
}

use crate::economy::markets::InventoryBasis;
use crate::stats::inventory::{
    ExternalInventoryCost, InventoryNote, InventoryNotes, MarketInventory,
};
use crate::stats::PlayerSaleCost;
wire_struct!(MarketInventory {
    known_units: i64,
    unknown_units: i64,
    legal_cost: i128,
    group_cost: i128
});
wire_struct!(InventoryNote {
    continent: i32,
    inventory: MarketInventory,
    evidenced_sale_units: i64,
    evidenced_cost_of_sales: i128,
});
wire_struct!(IntragroupReconciliation {
    unmatched: usize,
    missing_basis: usize
});

pub(super) fn validate_inventory_notes(
    world: &WorldState,
    notes: &InventoryNotes,
) -> Result<(), SimError> {
    let now = world
        .try_get::<crate::SimClock>()
        .map_or(0, |clock| clock.turn);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let currencies = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let quarter = crate::clock::WEEKS_PER_QUARTER;
    if notes.len() > 5
        || notes.iter().any(|(&turn, rows)| {
            !(0..=now).contains(&turn)
                || turn % quarter != quarter - 1
                || rows.iter().any(|(&group, values)| {
                    !in_range(group, groups)
                        || !values.windows(2).all(|w| w[0].continent < w[1].continent)
                        || values.iter().any(|row| {
                            !in_range(row.continent, currencies)
                                || row.inventory.known_units < 0
                                || row.inventory.unknown_units < 0
                                || row.inventory.legal_cost < 0
                                || row.inventory.group_cost < 0
                                || row.evidenced_sale_units < 0
                                || row.evidenced_cost_of_sales < 0
                        })
                })
        })
    {
        return Err(invalid("invalid inventory filing note"));
    }
    Ok(())
}
wire_struct!(InventoryBasis { book: i64, group: Option<(i32, i64)> } defaulting tax);
wire_struct!(ExternalInventoryCost { goods_index: usize, group: i32, continent: i32, basis: Option<InventoryBasis> });
wire_struct!(PlayerSaleCost { units: i64, valuation: Option<(i32, i64)> });

/// Inventory filings retain financial valuations only. Tax cost is already in the tax ledger.
pub(super) fn write_external_inventory_costs(
    journal: &Journal,
    writer: &mut Writer,
) -> io::Result<()> {
    let financial = journal
        .external_inventory_costs
        .iter()
        .filter(|cost| cost.basis.and_then(InventoryBasis::book_cost).is_some());
    financial.clone().count().write(writer)?;
    for cost in financial {
        cost.write(writer)?;
    }
    Ok(())
}

pub(super) fn validate_player_sale_costs(
    journal: &Journal,
    currencies: usize,
) -> Result<(), SimError> {
    for (&index, lines) in &journal.player_sale_costs {
        let Some(sale) = journal.goods.get(index) else {
            return Err(invalid("invalid player sale cost link"));
        };
        let units = lines.iter().try_fold(0i64, |sum, row| {
            if row.units <= 0
                || row
                    .valuation
                    .is_some_and(|(id, cost)| !in_range(id, currencies) || cost < 0)
            {
                return None;
            }
            sum.checked_add(row.units)
        });
        if !matches!(sale.seller, Account::Player(id) if in_range(id, currencies))
            || sale.value <= 0
            || sale.qty <= 0
            || units != Some(sale.qty)
        {
            return Err(invalid("invalid player sale cost link"));
        }
    }
    Ok(())
}

pub(super) fn validate_external_inventory_costs(journal: &Journal) -> Result<(), SimError> {
    if !journal
        .external_inventory_costs
        .windows(2)
        .all(|w| w[0].goods_index < w[1].goods_index)
        || journal.external_inventory_costs.iter().any(|cost| {
            cost.goods_index >= journal.goods.len()
                || cost.group < 0
                || cost.continent < 0
                || !cost.basis.is_some_and(|b| {
                    b.book >= 0
                        && b.group
                            .is_none_or(|(g, value)| g == cost.group && value >= 0)
                })
        })
    {
        return Err(invalid("invalid external inventory cost link"));
    }
    Ok(())
}
