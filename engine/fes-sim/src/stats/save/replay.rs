//! Append-only evidence used when replay skips a system during a turn.

use super::super::inventory::ExternalInventoryCost;
use super::{
    invalid, Accrual, ForeignFlow, ForeignHouseholdSale, FreightDelivery, GoodsRecord, Journal,
    Reader, Record, TransferKind, Wire, Writer,
};
use crate::stats::{journal::TitleChange, Account};
use crate::{economy::markets::InventoryBasis, SimError};
use std::{collections::BTreeMap, io};

/// Absolute posting positions keep links valid across both skipped and executed steps.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct JournalCursor {
    start: Positions,
    inventory: usize,
    turn: i32,
    /// Changes of title made in `turn` so far.
    titles: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Positions {
    cash: usize,
    goods: usize,
    accruals: usize,
}

wire_struct!(Positions {
    cash: usize,
    goods: usize,
    accruals: usize,
});

wire_struct!(TitleChange {
    turn: i32,
    facility: i32,
    owner: i32,
    group: i32,
    cash: usize,
    accruals: usize,
    goods: usize,
});

struct HouseholdSale {
    flow: ForeignFlow,
    sale: ForeignHouseholdSale,
}

wire_struct!(HouseholdSale {
    flow: ForeignFlow,
    sale: ForeignHouseholdSale
});

/// The save journal keeps book valuations only. Replay also needs the original tax basis.
struct InventoryCost(ExternalInventoryCost);

impl Wire for InventoryCost {
    const MIN_BYTES: usize = usize::MIN_BYTES + 2 * i32::MIN_BYTES + u8::MIN_BYTES;

    fn write(&self, writer: &mut Writer) -> io::Result<()> {
        self.0.goods_index.write(writer)?;
        self.0.group.write(writer)?;
        self.0.continent.write(writer)?;
        InventoryBasis::write(self.0.basis, writer);
        Ok(())
    }

    fn read(reader: &mut Reader) -> Result<Self, SimError> {
        Ok(Self(ExternalInventoryCost {
            goods_index: usize::read(reader)?,
            group: i32::read(reader)?,
            continent: i32::read(reader)?,
            basis: InventoryBasis::read(reader)?,
        }))
    }
}

struct Observations {
    start: Positions,
    records: Vec<Record>,
    goods: Vec<GoodsRecord>,
    accruals: Vec<Accrual>,
    carriage_links: BTreeMap<usize, Vec<(i32, i32)>>,
    goods_currencies: BTreeMap<usize, i32>,
    withheld_taxes: BTreeMap<usize, i64>,
    freight_services: BTreeMap<usize, FreightDelivery>,
    external_inventory: Vec<InventoryCost>,
    household_sales: Vec<HouseholdSale>,
    titles: Vec<TitleChange>,
}

wire_struct!(Observations {
    start: Positions,
    records: Vec<Record>,
    goods: Vec<GoodsRecord>,
    accruals: Vec<Accrual>,
    carriage_links: BTreeMap<usize, Vec<(i32, i32)>>,
    goods_currencies: BTreeMap<usize, i32>,
    withheld_taxes: BTreeMap<usize, i64>,
    freight_services: BTreeMap<usize, FreightDelivery>,
    external_inventory: Vec<InventoryCost>,
    household_sales: Vec<HouseholdSale>,
    titles: Vec<TitleChange>,
});

impl Positions {
    fn of(journal: &Journal) -> Self {
        Self {
            cash: journal.records.len(),
            goods: journal.goods.len(),
            accruals: journal.accruals.len(),
        }
    }
}

impl JournalCursor {
    pub(crate) fn new(journal: &Journal, turn: i32) -> Self {
        Self {
            start: Positions::of(journal),
            inventory: journal.external_inventory_costs.len(),
            turn,
            titles: journal.title_changes(turn).count(),
        }
    }

    pub(crate) fn capture(&self, journal: &Journal) -> Vec<u8> {
        if *self == Self::new(journal, self.turn) {
            return Vec::new();
        }
        // Each observed system appends postings. The archive fold runs separately in Rust.
        let start = self.start;
        let observations = Observations {
            start,
            records: journal.records[start.cash..].to_vec(),
            goods: journal.goods[start.goods..].to_vec(),
            accruals: journal.accruals[start.accruals..].to_vec(),
            carriage_links: journal
                .carriage_links
                .range(start.cash..)
                .map(|(&index, links)| (index, links.clone()))
                .collect(),
            goods_currencies: journal
                .goods_currencies
                .range(start.goods..)
                .map(|(&index, &currency)| (index, currency))
                .collect(),
            withheld_taxes: journal
                .withheld_taxes
                .range(start.goods..)
                .map(|(&index, &tax)| (index, tax))
                .collect(),
            freight_services: journal
                .freight_services
                .range(start.accruals..)
                .map(|(&index, &delivery)| (index, delivery))
                .collect(),
            external_inventory: journal.external_inventory_costs[self.inventory..]
                .iter()
                .copied()
                .map(InventoryCost)
                .collect(),
            household_sales: journal
                .foreign_household_sales
                .iter()
                .filter(|(_, sale)| sale.goods >= start.goods)
                .map(|(&index, sale)| HouseholdSale {
                    flow: journal.foreign[index].clone(),
                    sale: ForeignHouseholdSale {
                        goods: sale.goods,
                        first_charge: sale.first_charge,
                        fee: sale.fee,
                    },
                })
                .collect(),
            titles: journal
                .title_changes(self.turn)
                .skip(self.titles)
                .copied()
                .collect(),
        };
        let mut writer = Writer::new(Vec::new());
        observations.write(&mut writer).expect("writing to Vec");
        writer.into_inner()
    }
}

pub(crate) fn apply_journal_observations(
    bytes: &[u8],
    journal: &mut Journal,
    turn: i32,
) -> Result<(), SimError> {
    if bytes.is_empty() {
        return Ok(());
    }
    let mut reader = Reader::new(bytes);
    let observations = Observations::read(&mut reader)?;
    if reader.remaining() != 0 || observations.start != Positions::of(journal) {
        return Err(invalid("replay journal observation position or length"));
    }
    observations.validate(turn)?;
    journal.records.extend(observations.records);
    journal.goods.extend(observations.goods);
    journal.accruals.extend(observations.accruals);
    journal.carriage_links.extend(observations.carriage_links);
    journal
        .goods_currencies
        .extend(observations.goods_currencies);
    journal
        .freight_services
        .extend(observations.freight_services);
    journal.external_inventory_costs.extend(
        observations
            .external_inventory
            .into_iter()
            .map(|cost| cost.0),
    );
    for HouseholdSale { flow, sale } in observations.household_sales {
        // Only sales flows are replayed, so their flow indices are local to this journal.
        journal
            .foreign_household_sales
            .insert(journal.foreign.len(), sale);
        journal.foreign.push(flow);
    }
    for (index, tax) in observations.withheld_taxes {
        journal.note_withheld_tax(index, tax);
    }
    for change in observations.titles {
        journal.change_title(change);
    }
    Ok(())
}

impl Observations {
    fn validate(&self, turn: i32) -> Result<(), SimError> {
        if self.carriage_links.iter().any(|(&index, links)| {
            offset(index, self.start.cash, &self.records).is_none()
                || links.is_empty()
                || links
                    .iter()
                    .any(|&(contract, dispatch)| contract < 0 || dispatch < 0)
                || !links.windows(2).all(|pair| pair[0] < pair[1])
        }) {
            return Err(invalid("invalid replay carriage posting link"));
        }
        if self.goods_currencies.iter().any(|(&index, &currency)| {
            currency < 0 || offset(index, self.start.goods, &self.goods).is_none()
        }) || self.withheld_taxes.iter().any(|(&index, tax)| {
            offset(index, self.start.goods, &self.goods)
                .is_none_or(|sale| !(1..=sale.value).contains(tax))
        }) || self.external_inventory.iter().any(|InventoryCost(cost)| {
            offset(cost.goods_index, self.start.goods, &self.goods).is_none()
                || cost.group < 0
                || cost.continent < 0
                || !cost.basis.is_some_and(|basis| basis.is_valid())
        }) || !self
            .external_inventory
            .windows(2)
            .all(|pair| pair[0].0.goods_index < pair[1].0.goods_index)
        {
            return Err(invalid("invalid replay goods posting evidence"));
        }
        if self.freight_services.iter().any(|(&index, delivery)| {
            delivery.contract < 0
                || delivery.dispatch < 0
                || delivery.currency < 0
                || delivery.destination < 0
                || offset(index, self.start.accruals, &self.accruals).is_none_or(|entry| {
                    entry.kind != TransferKind::CarriageFreight
                        || !matches!(entry.payee, Account::Group(_))
                        || entry.payer == entry.payee
                        || entry.amount <= 0
                        || !(0..=entry.amount).contains(&delivery.unallocated_fee)
                })
        }) {
            return Err(invalid("invalid replay freight service evidence"));
        }
        if self
            .household_sales
            .iter()
            .any(|sale| !self.valid_sale(sale))
            || !self
                .household_sales
                .windows(2)
                .all(|pair| pair[0].sale.goods < pair[1].sale.goods)
        {
            return Err(invalid("invalid replay foreign household sale evidence"));
        }
        let at = |change: &TitleChange| [change.cash, change.accruals, change.goods];
        let rises = |[was, now]: [[usize; 3]; 2]| was.iter().zip(now).all(|(was, now)| *was <= now);
        if self
            .titles
            .iter()
            .any(|change| change.turn != turn || !self.valid_title(change))
            || !self
                .titles
                .windows(2)
                .all(|pair| rises([at(&pair[0]), at(&pair[1])]))
        {
            return Err(invalid("invalid replay change of title"));
        }
        Ok(())
    }

    fn valid_title(&self, change: &TitleChange) -> bool {
        let within = |at: usize, start: usize, len: usize| {
            start
                .checked_add(len)
                .is_some_and(|end| (start..=end).contains(&at))
        };
        change.facility >= 0
            && within(change.cash, self.start.cash, self.records.len())
            && within(change.goods, self.start.goods, self.goods.len())
            && within(change.accruals, self.start.accruals, self.accruals.len())
    }

    fn valid_sale(&self, evidence: &HouseholdSale) -> bool {
        let HouseholdSale { flow, sale } = evidence;
        let ([paid], [received]) = (&flow.paid[..], &flow.received[..]) else {
            return false;
        };
        flow.origin >= 0
            && flow.destination >= 0
            && sale.fee >= 0
            && (self.start.cash..=*paid).contains(&sale.first_charge)
            && paid.checked_add(1) == Some(*received)
            && offset(*received, self.start.cash, &self.records).is_some()
            && offset(sale.goods, self.start.goods, &self.goods).is_some()
            && self.goods_currencies.get(&sale.goods) == Some(&flow.origin)
    }
}

fn offset<T>(index: usize, start: usize, rows: &[T]) -> Option<&T> {
    index.checked_sub(start).and_then(|offset| rows.get(offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_appends_tax_postings_and_remaps_only_the_foreign_flow_index() {
        let mut live = Journal::default();
        let buyer = Account::Households(3);
        let seller = Account::Group(5);
        let post = |payer, payee, kind, amount| Record {
            payer,
            payee,
            amount,
            kind,
            turn: 13,
        };
        let sale = GoodsRecord {
            seller,
            buyer,
            good: 7,
            qty: 2,
            value: 10,
            turn: 13,
        };
        let unrelated = post(seller, buyer, TransferKind::Transfer, 1);
        live.records.push(unrelated);
        live.goods.push(sale);
        live.foreign.push(ForeignFlow {
            origin: 1,
            destination: 0,
            paid: vec![0],
            received: vec![0],
        });
        let cursor = JournalCursor::new(&live, 13);
        assert!(cursor.capture(&live).is_empty());

        let origin = Account::InternationalReserve(0);
        let destination = Account::InternationalReserve(1);
        live.records.extend([
            post(buyer, Account::Group(0), TransferKind::MarketCommission, 2),
            post(buyer, origin, TransferKind::Purchase, 8),
            post(destination, seller, TransferKind::Purchase, 8),
        ]);
        live.link_carriage(2..3, &[(1, 4)]);
        live.foreign.push(ForeignFlow {
            origin: 0,
            destination: 1,
            paid: vec![2],
            received: vec![3],
        });
        live.note_external_inventory(5, 1, Some(InventoryBasis::tax_only(5, 12_345)));
        live.record_foreign_household_sale(sale, 0, 1, 0);
        live.accruals.push(Accrual {
            week: 13,
            payer: buyer,
            payee: seller,
            amount: 2,
            kind: TransferKind::CarriageFreight,
        });
        live.freight_services.insert(
            0,
            FreightDelivery {
                contract: 1,
                dispatch: 4,
                destination: 3,
                currency: 0,
                unallocated_fee: 1,
            },
        );

        let mut replayed = Journal::default();
        replayed.records.push(unrelated);
        replayed.goods.push(sale);
        apply_journal_observations(&cursor.capture(&live), &mut replayed, 13).unwrap();
        assert_eq!(replayed.records, live.records);
        assert_eq!(replayed.goods, live.goods);
        assert_eq!(replayed.accruals, live.accruals);
        assert_eq!(replayed.carriage_links, live.carriage_links);
        assert_eq!(replayed.freight_services, live.freight_services);
        assert_eq!(
            replayed.external_inventory_costs,
            live.external_inventory_costs
        );
        assert_eq!(replayed.foreign, live.foreign[1..]);
        let fees = replayed.foreign_household_commissions();
        let fees = fees.map(|(at, currency, fee)| (replayed.goods[at], currency, fee));
        assert_eq!(fees.collect::<Vec<_>>(), [(sale, 0, 2)]);
    }

    #[test]
    fn replay_brings_the_tax_withheld_from_a_sale() {
        let mut live = Journal::default();
        let cursor = JournalCursor::new(&live, 13);
        live.goods.push(GoodsRecord {
            seller: Account::Group(5),
            buyer: Account::Households(3),
            good: 7,
            qty: 2,
            value: 10,
            turn: 13,
        });
        live.note_withheld_tax(0, 1);
        let mut replayed = Journal::default();
        apply_journal_observations(&cursor.capture(&live), &mut replayed, 13).unwrap();
        assert_eq!(replayed.withheld_tax(0), Some(1));
        live.withheld_taxes.insert(0, 11);
        let beyond = apply_journal_observations(&cursor.capture(&live), &mut replayed, 13);
        assert!(beyond.is_err(), "more than the sale");
    }

    #[test]
    fn replay_brings_each_change_of_title_after_the_cursor() {
        let title = |turn, facility, cash| TitleChange {
            turn,
            facility,
            owner: 1,
            group: 2,
            cash,
            accruals: 0,
            goods: 0,
        };
        let mut live = Journal::default();
        live.change_title(title(12, 4, 0));
        let start = JournalCursor::new(&live, 13);
        live.change_title(title(13, 4, 0));
        let first = start.capture(&live);
        let next = JournalCursor::new(&live, 13);
        assert!(next.capture(&live).is_empty());
        live.change_title(title(13, 4, 0));
        let mut replayed = Journal::default();
        replayed.change_title(title(12, 4, 0));
        for observed in [first, next.capture(&live)] {
            apply_journal_observations(&observed, &mut replayed, 13).unwrap();
        }
        assert_eq!(replayed.titles, live.titles);
        assert_eq!(replayed.titles.len(), 2);

        let last = JournalCursor::new(&live, 13);
        live.change_title(title(13, 4, 1));
        let past_the_end = last.capture(&live);
        assert!(apply_journal_observations(&past_the_end, &mut replayed, 13).is_err());
        assert_eq!(replayed.titles.len(), 2);
    }

    #[test]
    fn replay_refuses_changes_of_title_of_another_turn_or_out_of_order() {
        let mut live = Journal::default();
        let cursor = JournalCursor::new(&live, 13);
        let posting = Record {
            payer: Account::Merchant(0),
            payee: Account::Group(0),
            amount: 2,
            kind: TransferKind::Transfer,
            turn: 13,
        };
        live.records.extend([posting; 2]);
        for cash in [1, 1, 2] {
            live.change_title(TitleChange {
                turn: 13,
                facility: 4,
                owner: 1,
                group: 2,
                cash,
                accruals: 0,
                goods: 0,
            });
        }
        let apply = |live: &Journal, turn| {
            apply_journal_observations(&cursor.capture(live), &mut Journal::default(), turn)
        };
        assert!(apply(&live, 13).is_ok());
        assert!(apply(&live, 14).is_err());
        live.titles.swap(0, 2);
        assert!(apply(&live, 13).is_err());
    }

    #[test]
    fn a_change_of_title_is_never_past_the_end_of_the_index_range() {
        let mut live = Journal::default();
        live.records.push(Record {
            payer: Account::Merchant(0),
            payee: Account::Group(0),
            amount: 2,
            kind: TransferKind::Transfer,
            turn: 13,
        });
        let cursor = JournalCursor::new(&Journal::default(), 13);
        let captured = cursor.capture(&live);
        let mut observations = Observations::read(&mut Reader::new(&captured)).unwrap();
        observations.start.cash = usize::MAX;
        assert!(!observations.valid_title(&TitleChange {
            turn: 13,
            facility: 4,
            owner: 1,
            group: 2,
            cash: usize::MAX,
            accruals: 0,
            goods: 0,
        }));
    }

    #[test]
    fn replay_rejects_a_link_past_the_new_posting_tail() {
        let mut live = Journal::default();
        let cursor = JournalCursor::new(&live, 13);
        live.records.push(Record {
            payer: Account::Merchant(0),
            payee: Account::Group(0),
            amount: 2,
            kind: TransferKind::Transfer,
            turn: 0,
        });
        live.carriage_links.insert(1, vec![(0, 0)]);
        let mut replayed = Journal::default();
        assert!(apply_journal_observations(&cursor.capture(&live), &mut replayed, 13).is_err());
        assert!(replayed.records.is_empty());
    }
}
