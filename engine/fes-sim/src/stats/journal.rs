use super::Account;
use crate::agents::{
    AgentTable, BankState, FacilityTable, GroupTable, NobleState, PlayerState, PurseState,
    RequestBoard, VentureTable,
};
use crate::economy::HouseholdCash;
use crate::{SimClock, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TransferKind {
    /// Purchases of goods and services.
    Purchase,
    /// Compensation of employees.
    Wage,
    /// Rent.
    Rent,
    /// Taxes and compulsory levies.
    Tax,
    /// Subsidies.
    Subsidy,
    /// Interest.
    Interest,
    /// Dividends.
    Dividend,
    /// Issuance of shares.
    ShareIssue,
    /// Issuance of bonds.
    BondIssue,
    /// Redemption of bonds.
    BondRedeem,
    /// Loan principal advanced.
    Loan,
    /// Loan principal repaid.
    Repay,
    /// Cash deposited.
    Deposit,
    /// Deposits withdrawn.
    Withdraw,
    /// Insurance premiums.
    Premium,
    /// Insurance claims paid.
    Claim,
    /// Fees and commissions.
    Fee,
    /// Proceeds from seizure.
    Seizure,
    /// Other transfers.
    Transfer,
    /// Opening capital.
    Seeding,
    /// Coin issuance.
    Mint,
    /// Coin write-offs.
    WriteOff,
    /// Payments for facility construction, expansion or conversion, including its plot.
    Construction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodsRecord {
    pub seller: Account,
    pub buyer: Account,
    pub good: i32,
    pub qty: i64,
    pub value: i64,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accrual {
    pub week: i32,
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
}

/// The cash legs of a cross-border payment. Indices refer to `Journal::records`.
/// Each side remains in its own currency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignFlow {
    pub origin: i32,
    pub destination: i32,
    pub paid: Vec<usize>,
    pub received: Vec<usize>,
}

/// Exclusive record positions immediately before the engine changed its exchange rates.
pub(super) struct RateSpan {
    pub cash: usize,
    pub goods: usize,
    pub accruals: usize,
    pub rates: Vec<Fx>,
}

/// The prior owning group for records before this facility changed hands.
pub(super) struct OwnerChange {
    pub facility: i32,
    pub previous: i32,
    pub cash: usize,
    pub accruals: usize,
}

/// Transient world resource. Its records are excluded from saves and determinism hashes.
#[derive(Default)]
pub struct Journal {
    pub(super) records: Vec<Record>,
    pub(super) goods: Vec<GoodsRecord>,
    pub(super) accruals: Vec<Accrual>,
    pub(super) foreign: Vec<ForeignFlow>,
    pub(super) rate_spans: Vec<RateSpan>,
    pub(super) ownership: Vec<OwnerChange>,
    pub(super) goods_currencies: BTreeMap<usize, i32>,
}

impl Journal {
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn goods(&self) -> &[GoodsRecord] {
        &self.goods
    }

    pub fn accruals(&self) -> &[Accrual] {
        &self.accruals
    }

    pub fn foreign_flows(&self) -> &[ForeignFlow] {
        &self.foreign
    }

    pub(crate) fn link_foreign(&mut self, origin: i32, destination: i32, start: usize) {
        debug_assert_ne!(origin, destination);
        let mut flow = ForeignFlow {
            origin,
            destination,
            paid: Vec::new(),
            received: Vec::new(),
        };
        for (offset, entry) in self.records[start..].iter().enumerate() {
            if entry.payee == Account::InternationalReserve(origin) {
                flow.paid.push(start + offset);
            }
            if entry.payer == Account::InternationalReserve(destination) {
                flow.received.push(start + offset);
            }
        }
        if !flow.paid.is_empty() || !flow.received.is_empty() {
            self.foreign.push(flow);
        }
    }

    pub fn accrue(&mut self, entry: Accrual) {
        if entry.amount > 0 {
            self.accruals.push(entry);
        }
    }

    /// Transfer between actual cash slots borrowed by a simulation job.
    pub(crate) fn transfer_buffered(
        &mut self,
        mut entry: Record,
        payer_balance: &mut i64,
        payee_balance: &mut i64,
    ) -> i64 {
        if entry.payer == entry.payee {
            return 0;
        }
        entry.amount = payable(entry.amount, *payer_balance);
        if entry.amount == 0 {
            return 0;
        }
        credit(payee_balance, entry.amount);
        *payer_balance -= entry.amount;
        self.records.push(entry);
        entry.amount
    }

    pub(crate) fn append(&mut self, mut other: Self) {
        let offset = self.records.len();
        let goods_offset = self.goods.len();
        for flow in &mut other.foreign {
            for index in flow.paid.iter_mut().chain(&mut flow.received) {
                *index += offset;
            }
        }
        self.records.append(&mut other.records);
        self.goods.append(&mut other.goods);
        self.accruals.append(&mut other.accruals);
        self.foreign.append(&mut other.foreign);
        self.goods_currencies.extend(
            other
                .goods_currencies
                .into_iter()
                .map(|(index, currency)| (goods_offset + index, currency)),
        );
        // Buffered jobs run at a fixed ownership and exchange-rate boundary.
        debug_assert!(other.ownership.is_empty() && other.rate_spans.is_empty());
    }

    pub(crate) fn record_goods(&mut self, record: GoodsRecord) {
        if record.qty > 0 {
            self.goods.push(record);
        }
    }

    pub(crate) fn record_goods_in_currency(&mut self, record: GoodsRecord, currency: i32) {
        if record.qty > 0 {
            self.goods_currencies.insert(self.goods.len(), currency);
            self.goods.push(record);
        }
    }

    pub(crate) fn close_rate_span(&mut self, rates: &[Fx]) {
        let (cash, goods, accruals) = (self.records.len(), self.goods.len(), self.accruals.len());
        if self
            .rate_spans
            .last()
            .map_or((0, 0, 0), |span| (span.cash, span.goods, span.accruals))
            != (cash, goods, accruals)
        {
            self.rate_spans.push(RateSpan {
                cash,
                goods,
                accruals,
                rates: rates.to_vec(),
            });
        }
    }

    pub fn clear(&mut self) {
        self.records.clear();
        self.goods.clear();
        self.accruals.clear();
        self.foreign.clear();
        self.rate_spans.clear();
        self.ownership.clear();
        self.goods_currencies.clear();
    }
}

pub(crate) fn set_facility_group(world: &mut WorldState, facility: usize, group: i32) {
    let current = &mut world.get_mut::<FacilityTable>().group[facility];
    if *current != group {
        let previous = std::mem::replace(current, group);
        let journal = &mut world.journal;
        journal.ownership.push(OwnerChange {
            facility: facility as i32,
            previous,
            cash: journal.records.len(),
            accruals: journal.accruals.len(),
        });
    }
}

fn payable(want: i64, cash: i64) -> i64 {
    want.max(0).min(cash.max(0))
}

fn credit(balance: &mut i64, amount: i64) {
    *balance = balance.checked_add(amount).expect("cash balance overflow");
}

/// The payer is cash held temporarily by the caller on behalf of the named account.
pub(crate) fn transfer_from_buffer(
    world: &mut WorldState,
    mut entry: Record,
    payer_balance: &mut i64,
) -> i64 {
    entry.payer = entry.payer.canonical(world);
    entry.payee = entry.payee.canonical(world);
    let mut journal = std::mem::take(&mut world.journal);
    let paid = journal.transfer_buffered(entry, payer_balance, balance_mut(world, entry.payee));
    world.journal = journal;
    paid
}

/// The payee is cash held temporarily by the caller on behalf of the named account.
pub(crate) fn transfer_to_buffer(
    world: &mut WorldState,
    mut entry: Record,
    payee_balance: &mut i64,
) -> i64 {
    entry.payer = entry.payer.canonical(world);
    entry.payee = entry.payee.canonical(world);
    let mut journal = std::mem::take(&mut world.journal);
    let paid = journal.transfer_buffered(entry, balance_mut(world, entry.payer), payee_balance);
    world.journal = journal;
    paid
}

fn balance_mut(world: &mut WorldState, account: Account) -> &mut i64 {
    match account {
        Account::Households(id) => &mut world.get_mut::<HouseholdCash>().cash[id as usize],
        Account::Merchant(id) => &mut world.get_mut::<AgentTable>().cash[id as usize],
        Account::Facility(id) => &mut world.get_mut::<FacilityTable>().cash[id as usize],
        Account::Group(id) => &mut world.get_mut::<GroupTable>().cash[id as usize],
        Account::Venture(id) => &mut world.get_mut::<VentureTable>().cash[id as usize],
        Account::Noble(id) => &mut world.get_mut::<NobleState>().cash[id as usize],
        Account::Player(id) => &mut world.get_mut::<PlayerState>().coins[id as usize],
        Account::Float(id) => &mut world.get_mut::<PurseState>().float[id as usize],
        Account::BankReserve(id) => &mut world.get_mut::<BankState>().reserve[id as usize],
        Account::InternationalReserve(id) => {
            &mut world.get_mut::<BankState>().international_reserve[id as usize]
        }
        Account::RequestEscrow(id) => world.get_mut::<RequestBoard>().reward_escrow_mut(id),
        Account::Genesis => unreachable!("Genesis holds no balance"),
    }
}

/// Move up to the payer's available cash. Genesis is the explicit source or sink for coins.
pub fn transfer(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    want: i64,
    kind: TransferKind,
) -> i64 {
    transfer_cash(world, payer, payee, want, kind, false)
}

/// Settle the destination-currency part of an existing international payment.
/// The international clearing account can carry a debit balance.
pub(crate) fn settle_international_payment(
    world: &mut WorldState,
    continent: i32,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    transfer_cash(
        world,
        Account::InternationalReserve(continent),
        payee,
        amount,
        kind,
        true,
    )
}

fn transfer_cash(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    want: i64,
    kind: TransferKind,
    allow_clearing_debit: bool,
) -> i64 {
    if want <= 0 {
        return 0;
    }
    let payer = payer.canonical(world);
    let payee = payee.canonical(world);
    if payer == payee {
        return 0;
    }

    if payer == Account::Genesis {
        assert!(matches!(kind, TransferKind::Seeding | TransferKind::Mint));
    }
    if payee == Account::Genesis {
        assert_eq!(kind, TransferKind::WriteOff);
    }

    let amount = if payer == Account::Genesis || allow_clearing_debit {
        want
    } else {
        payable(want, *balance_mut(world, payer))
    };
    if amount == 0 {
        return 0;
    }
    let closing = (payee != Account::Genesis).then(|| {
        balance_mut(world, payee)
            .checked_add(amount)
            .expect("cash balance overflow")
    });
    let turn = world.get::<SimClock>().turn;
    if payer != Account::Genesis {
        let balance = balance_mut(world, payer);
        *balance = balance.checked_sub(amount).expect("cash balance underflow");
    }
    if let Some(closing) = closing {
        *balance_mut(world, payee) = closing;
    }
    world.journal.records.push(Record {
        payer,
        payee,
        amount,
        kind,
        turn,
    });
    amount
}

pub fn record_goods(world: &mut WorldState, mut record: GoodsRecord) {
    if record.qty > 0 {
        record.seller = record.seller.canonical(world);
        record.buyer = record.buyer.canonical(world);
        world.journal.record_goods(record);
    }
}
