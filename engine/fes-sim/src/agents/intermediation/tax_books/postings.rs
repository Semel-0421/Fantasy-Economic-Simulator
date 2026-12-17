//! V37 and V49 entries for this week's cash postings, accrued charges and goods sales.
use super::{account_currency, book, has_company_tax};
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount, TaxEntryKind};
use crate::agents::ContractTable;
use crate::clock::SimClock;
use crate::probe::Counter;
use crate::stats::{Account, TransferKind, WeekStart};
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeSet;
use std::ops::Range;

/// This week's journal postings whose amount is already in a lot's cost basis, such as the
/// freight, exchange fee, toll and flow wage of a mode 2 import. They are deducted only
/// through the lot's cost at sale or loss (V48), never when paid.
///
/// Transient: marks belong to the turn that wrote them and are not saved, so equality
/// ignores them.
#[derive(Clone, Debug, Default)]
pub struct CapitalizedPostings {
    turn: i32,
    indices: BTreeSet<usize>,
}

impl PartialEq for CapitalizedPostings {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for CapitalizedPostings {}

#[cfg(feature = "testing")]
impl CapitalizedPostings {
    pub(crate) fn indices_at(&self, turn: i32) -> impl Iterator<Item = usize> + '_ {
        self.indices
            .iter()
            .copied()
            .filter(move |_| self.turn == turn)
    }
}

impl CapitalizedPostings {
    pub(crate) fn extend_at(&mut self, turn: i32, indices: impl Iterator<Item = usize>) {
        if self.turn != turn {
            self.indices.clear();
            self.turn = turn;
        }
        self.indices.extend(indices);
    }
}

/// Mark world journal postings of this turn as capitalized into a lot.
pub fn mark_capitalized(world: &mut WorldState, postings: Range<usize>) {
    if postings.is_empty() || !has_company_tax(world) {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    world
        .get_mut::<ContractTable>()
        .company_tax
        .capitalized
        .extend_at(turn, postings);
}

/// Append a buffered job's journal whose every cost posting is carried in the cost basis
/// of the lots the job moved, such as the mode 2 flow job's freight wage, toll, freight fee
/// and exchange fee.
pub(crate) fn append_capitalized(world: &mut WorldState, journal: crate::stats::Journal) {
    let first = world.journal.records().len();
    world.journal.append(journal);
    let last = world.journal.records().len();
    mark_capitalized(world, first..last);
}

/// Book this week's V37 deductions and income, the V49 damages, penalties and freight of
/// both parties, goods revenue and the tax cost of goods sold.
///
/// Call once per turn after every posting of the turn's activity and the week's storage
/// accrual, and before arrears collected for earlier weeks are posted: an arrear is deducted
/// when it accrues, never again when it is paid.
pub fn accrue_week(world: &mut WorldState, nodes: &NodeTable) {
    if !has_company_tax(world) {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    let start = world.journal.week_start(turn);
    let entries = week_entries(world, nodes, turn, start);
    let probe = world.probe();
    probe.count(Counter::TaxWeekEntries, entries.len() as u64);
    let mark = probe.timer();
    let mut booked = 0;
    for entry in entries {
        booked += u64::from(book(
            world,
            entry.actor,
            entry.kind,
            entry.currency,
            entry.amount,
            entry.links,
        ));
    }
    let probe = world.probe();
    probe.stop("company_tax/book", mark);
    probe.count(Counter::TaxWeekBooked, booked);
    let marks = &mut world.get_mut::<ContractTable>().company_tax.capitalized;
    marks.indices.clear();
}

struct Entry {
    actor: Account,
    kind: TaxEntryKind,
    currency: i32,
    amount: TaxAmount,
    links: Vec<(i32, i32)>,
}

fn week_entries(world: &WorldState, nodes: &NodeTable, turn: i32, start: WeekStart) -> Vec<Entry> {
    let mut week = Week {
        world,
        nodes,
        turn,
        start,
        out: Vec::new(),
    };
    let probe = world.probe();
    probe.time("company_tax/read_cash", || week.cash_postings());
    probe.time("company_tax/read_accrued", || week.accrued_charges());
    probe.time("company_tax/read_freight", || week.earned_freight());
    probe.time("company_tax/read_sales", || week.sales());
    week.out
}

/// This week's entries, collected from the journal of one world.
struct Week<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    turn: i32,
    /// Where this week's rows start in each journal lane.
    start: WeekStart,
    out: Vec<Entry>,
}

impl Week<'_> {
    fn push(&mut self, account: Account, kind: TaxEntryKind, amount: i64, links: &[(i32, i32)]) {
        let currency = account_currency(self.world, self.nodes, account);
        self.push_in_currency(account, kind, amount, links, currency);
    }

    fn push_in_currency(
        &mut self,
        account: Account,
        kind: TaxEntryKind,
        amount: i64,
        links: &[(i32, i32)],
        currency: Option<i32>,
    ) {
        let Some(actor) = taxpayer(self.world, account) else {
            return;
        };
        let Some(currency) = currency else {
            return;
        };
        self.out.push(Entry {
            actor,
            kind,
            currency,
            amount: TaxAmount::from_coins(amount),
            links: links.to_vec(),
        });
    }

    fn earned_freight(&mut self) {
        let services = || self.world.journal.freight_services();
        let probe = self.world.probe();
        probe.count_with(Counter::TaxWeekFreight, || services().count() as u64);
        for (entry, delivery) in services() {
            if entry.week != self.turn || same_taxpayer(self.world, entry.payer, entry.payee) {
                continue;
            }
            let links = [(delivery.contract, delivery.dispatch)];
            self.push_in_currency(
                entry.payee,
                TaxEntryKind::FreightRevenue,
                entry.amount,
                &links,
                Some(delivery.currency),
            );
            if delivery.unallocated_fee > 0 {
                self.push_in_currency(
                    entry.payer,
                    TaxEntryKind::Fee,
                    delivery.unallocated_fee,
                    &links,
                    Some(delivery.currency),
                );
            }
        }
    }

    /// Paid charges, damages, penalties, freight, claims and carrier-funded replacements.
    fn cash_postings(&mut self) {
        let (world, turn) = (self.world, self.turn);
        let marks = &world.get::<ContractTable>().company_tax.capitalized;
        let journal = &world.journal;
        let probe = world.probe();
        probe.count(Counter::TaxWeekScans, 1);
        probe.count(Counter::TaxWeekCapitalized, marks.indices.len() as u64);
        let links = journal.carriage_links().len() as u64;
        probe.count(Counter::TaxWeekCarriageLinks, links);
        let rows = self.start.records;
        probe.count(Counter::TaxWeekRecords, rows.visited(journal.records()));
        probe.count_with(Counter::TaxWeekRecordsMatched, || {
            this_week(rows.rows(journal.records()), |record| record.turn == turn)
        });
        for (index, record) in rows.rows(journal.records()) {
            if record.turn != turn
                || record.amount <= 0
                // Storage is deducted when the market assesses it. A cash leg pays that claim.
                || record.kind == TransferKind::StorageFee
                || marks.turn == turn && marks.indices.contains(&index)
                || same_taxpayer(world, record.payer, record.payee)
            {
                continue;
            }
            let links = journal
                .carriage_links()
                .get(&index)
                .map_or(&[][..], Vec::as_slice);
            let replacement = record.kind == TransferKind::Purchase
                && funds_replacement(world, record.payer, links);
            let cost = deduction(record.kind).or(replacement.then_some(TaxEntryKind::Replacement));
            if let Some(kind) = cost {
                self.push(record.payer, kind, record.amount, links);
            }
            if let Some(kind) = income(record.kind) {
                self.push(record.payee, kind, record.amount, links);
            }
        }
    }

    /// Charges accrued unpaid this week, such as toll arrears. Wage shortfalls become debts
    /// paid later as weekly wages, so they are deducted when paid.
    fn accrued_charges(&mut self) {
        let (world, turn) = (self.world, self.turn);
        let probe = world.probe();
        let (rows, accruals) = (self.start.accruals, world.journal.accruals());
        probe.count(Counter::TaxWeekAccruals, rows.visited(accruals));
        probe.count_with(Counter::TaxWeekAccrualsMatched, || {
            this_week(rows.rows(accruals), |accrual| accrual.week == turn)
        });
        for (_, accrual) in rows.rows(accruals) {
            if accrual.week != self.turn
                || accrual.amount <= 0
                || matches!(accrual.kind, TransferKind::Wage | TransferKind::WeeklyWage)
                || same_taxpayer(world, accrual.payer, accrual.payee)
            {
                continue;
            }
            let Some(kind) = deduction(accrual.kind) else {
                continue;
            };
            let denominating_account = match accrual.kind {
                TransferKind::StorageFee => accrual.payee,
                _ => accrual.payer,
            };
            let currency = account_currency(world, self.nodes, denominating_account);
            self.push_in_currency(accrual.payer, kind, accrual.amount, &[], currency);
        }
    }

    /// Goods revenue in full, and the tax cost of noted external sales.
    fn sales(&mut self) {
        let (world, turn) = (self.world, self.turn);
        let goods = world.journal.goods();
        let probe = world.probe();
        let rows = self.start.goods;
        probe.count(Counter::TaxWeekGoods, rows.visited(goods));
        probe.count_with(Counter::TaxWeekGoodsMatched, || {
            this_week(rows.rows(goods), |sale| sale.turn == turn)
        });
        for (index, sale) in rows.rows(goods) {
            if sale.turn == turn && sale.value > 0 && !same_taxpayer(world, sale.seller, sale.buyer)
            {
                let currency = world
                    .journal
                    .goods_currency(index)
                    .or_else(|| account_currency(world, self.nodes, sale.seller));
                self.push_in_currency(
                    sale.seller,
                    TaxEntryKind::GoodsRevenue,
                    sale.value,
                    &[],
                    currency,
                );
            }
        }
        let notes = world.journal.external_inventory_costs();
        probe.count(Counter::TaxWeekExternalNotes, notes.len() as u64);
        for note in notes {
            let sold = goods.get(note.goods_index).filter(|sale| {
                sale.turn == turn
                    && !same_taxpayer(world, sale.seller, sale.buyer)
                    && active_taxpayer(world, sale.seller) == Some(Account::Group(note.group))
            });
            if let (Some(sale), Some(basis)) = (sold, note.basis) {
                self.out.push(Entry {
                    actor: sale.seller,
                    kind: TaxEntryKind::CostOfGoodsSold,
                    currency: note.continent,
                    amount: TaxAmount::from_raw(basis.tax_cost_raw(note.group)),
                    links: Vec::new(),
                });
            }
        }
        for (sale, currency, commission) in world.journal.foreign_household_commissions() {
            if sale.turn == turn {
                self.push_in_currency(
                    sale.seller,
                    TaxEntryKind::Fee,
                    commission,
                    &[],
                    Some(currency),
                );
            }
        }
    }
}

/// Probe only: how many journal rows belong to the booked week.
fn this_week<'a, T: 'a>(
    rows: impl Iterator<Item = (usize, &'a T)>,
    in_week: impl Fn(&T) -> bool,
) -> u64 {
    rows.filter(|(_, row)| in_week(row)).count() as u64
}

/// The cost a payer deducts when it pays (or accrues) this kind of posting.
fn deduction(kind: TransferKind) -> Option<TaxEntryKind> {
    use TaxEntryKind as E;
    use TransferKind as T;
    Some(match kind {
        T::RouteFee | T::Fee | T::MarketCommission | T::AgencyCommission => E::Fee,
        T::EscortFee => E::Escort,
        T::Premium => E::InsurancePremium,
        T::Upkeep => E::Upkeep,
        T::Wage | T::WeeklyWage => E::Wage,
        T::Interest => E::Interest,
        T::StorageFee => E::Storage,
        T::FxFee => E::ExchangeFee,
        T::ShipperToll => E::Toll,
        T::StolenCash => E::CashLoss,
        T::CarriageDamages => E::Compensation,
        T::DelayPenalty | T::AgencyPenalty => E::Penalty,
        // Freight outside lot costs is deducted from the earnings evidence (R-20).
        // The lobby fee is never deductible (V37).
        _ => return None,
    })
}

/// The revenue a payee recognizes when it receives this kind of posting.
fn income(kind: TransferKind) -> Option<TaxEntryKind> {
    use TaxEntryKind as E;
    use TransferKind as T;
    Some(match kind {
        T::CarriageDamages => E::CompensationIncome,
        T::DelayPenalty | T::AgencyPenalty => E::PenaltyIncome,
        T::AgencyCommission => E::AgencyRevenue,
        T::Claim => E::InsuranceIncome,
        _ => return None,
    })
}

/// The taxable account behind a posting party: a carriage escrow stands for its principal.
fn taxpayer(world: &WorldState, account: Account) -> Option<Account> {
    let account = principal(world, account)?;
    active_taxpayer(world, account).map(|_| account)
}

fn principal(world: &WorldState, account: Account) -> Option<Account> {
    match account {
        Account::ContractEscrow(id) => world
            .get::<ContractTable>()
            .intermediation
            .escrows
            .get(&id)
            .map(|escrow| escrow.principal),
        _ => Some(account),
    }
}

/// Both parties belong to one taxpayer group: an internal movement, not a taxable event.
fn same_taxpayer(world: &WorldState, payer: Account, payee: Account) -> bool {
    let taxpayer = |account| principal(world, account).and_then(|a| active_taxpayer(world, a));
    matches!((taxpayer(payer), taxpayer(payee)), (Some(a), Some(b)) if a == b)
}

fn active_taxpayer(world: &WorldState, actor: Account) -> Option<Account> {
    world.probe().count(Counter::TaxWeekTaxpayerLookups, 1);
    quarterly_taxpayer(world, actor, world.get::<SimClock>().turn)
}

/// A carriage-linked purchase by a party outside the shipper's group buys replacement goods
/// at the carrier's expense (V49).
fn funds_replacement(world: &WorldState, payer: Account, links: &[(i32, i32)]) -> bool {
    let Some(taxpayer) = active_taxpayer(world, payer) else {
        return false;
    };
    let escrows = &world.get::<ContractTable>().intermediation.escrows;
    links.iter().any(|(contract, _)| {
        escrows
            .get(contract)
            .is_some_and(|escrow| active_taxpayer(world, escrow.principal) != Some(taxpayer))
    })
}
