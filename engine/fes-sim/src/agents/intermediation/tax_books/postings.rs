//! V37 and V49 entries for this week's cash postings, accrued charges and goods sales.
use super::taxpayers::Taxpayers;
use super::{account_currency, has_company_tax, rate_raw};
use crate::agents::intermediation::tax::{TaxAccrual, TaxAmount, TaxEntryKind, TaxPeriodKey};
use crate::agents::ContractTable;
use crate::clock::SimClock;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use crate::stats::{Account, Lane, TransferKind, WeekStart};
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeSet;
use std::iter::Peekable;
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
    accrue_week_on(world, nodes, ForkJoin::new(1));
}

/// `accrue_week`, reading this week's cash postings and goods sales on the threads of `fork`.
/// The rows are cut into contiguous parts whose entries are joined in row order, so the
/// entries are the one-thread entries for any worker count.
pub(crate) fn accrue_week_on(world: &mut WorldState, nodes: &NodeTable, fork: ForkJoin) {
    if !has_company_tax(world) {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    let start = world.journal.week_start(turn);
    let mut week = Week::new(world, nodes, turn, start, true);
    week.fork = fork;
    let entries = week.entries();
    #[cfg(feature = "testing")]
    assert!(
        entries == Week::new(world, nodes, turn, start, false).entries(),
        "the memoised reading of week {turn} differs from the plain one"
    );
    let probe = world.probe();
    probe.count(Counter::TaxWeekEntries, entries.len() as u64);
    let mark = probe.timer();
    let mut booked = 0;
    for entry in entries {
        // Booking only appends accruals, which no entry's period or rate reads.
        #[cfg(feature = "testing")]
        assert_eq!(
            entry.booking,
            super::booking(world, entry.taxpayer, turn, entry.currency),
            "stale period or rate of {:?}",
            entry.actor
        );
        if let Some(accrual) = entry.accrual(turn) {
            let ledger = &mut world.get_mut::<ContractTable>().company_tax;
            booked += u64::from(ledger.accrue(accrual));
        }
    }
    let probe = world.probe();
    probe.stop("company_tax/book", mark);
    probe.count(Counter::TaxWeekBooked, booked);
    let marks = &mut world.get_mut::<ContractTable>().company_tax.capitalized;
    marks.indices.clear();
}

#[derive(Debug, PartialEq)]
struct Entry {
    actor: Account,
    /// The company that answered for the actor when the event was posted.
    taxpayer: Account,
    kind: TaxEntryKind,
    currency: i32,
    amount: TaxAmount,
    links: Vec<(i32, i32)>,
    /// The period the entry books to and the rate into its jurisdiction, if it has both.
    booking: Option<(TaxPeriodKey, i64)>,
}

impl Entry {
    /// What `book` accrues for this event in `week`.
    fn accrual(self, week: i32) -> Option<TaxAccrual> {
        let (period, to_jurisdiction_raw) = self.booking.filter(|_| self.amount.raw() > 0)?;
        Some(TaxAccrual {
            actor: self.actor,
            week,
            period,
            currency: self.currency,
            to_jurisdiction_raw,
            kind: self.kind,
            amount: self.amount,
            links: self.links,
        })
    }
}

/// Looks up ascending keys in entries sorted by key, walking them once.
struct Ascending<I: Iterator>(Peekable<I>);

impl<V, I: Iterator<Item = (usize, V)>> Ascending<I> {
    fn at(&mut self, key: usize) -> Option<V> {
        while self.0.next_if(|&(next, _)| next < key).is_some() {}
        self.0
            .next_if(|&(next, _)| next == key)
            .map(|(_, value)| value)
    }
}

/// A posting's list and its index there.
type Posting = (Lane, usize);

/// This week's entries, collected from the journal of one world.
struct Week<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    turn: i32,
    /// Where this week's rows start in each journal lane.
    start: WeekStart,
    taxpayers: Taxpayers<'a>,
    out: Vec<Entry>,
    /// Threads for the cash and goods rows; the plain reader always uses one.
    fork: ForkJoin,
}

impl<'a> Week<'a> {
    /// The plain reader resolves every party and index anew; the memoised one must agree.
    fn new(
        world: &'a WorldState,
        nodes: &'a NodeTable,
        turn: i32,
        start: WeekStart,
        memoised: bool,
    ) -> Self {
        let taxpayers = match memoised {
            true => Taxpayers::memoised(world, turn),
            false => Taxpayers::resolving(world, turn),
        };
        Self {
            world,
            nodes,
            turn,
            start,
            taxpayers,
            out: Vec::new(),
            fork: ForkJoin::new(1),
        }
    }

    fn entries(mut self) -> Vec<Entry> {
        let Some(probe) = self.probe() else {
            self.cash_postings();
            self.accrued_charges();
            self.earned_freight();
            self.sales();
            return self.out;
        };
        probe.time("company_tax/read_cash", || self.cash_postings());
        probe.time("company_tax/read_accrued", || self.accrued_charges());
        probe.time("company_tax/read_freight", || self.earned_freight());
        probe.time("company_tax/read_sales", || self.sales());
        self.out
    }

    /// The probe of the reading that counts: the plain one only checks it.
    fn probe(&self) -> Option<&'a Probe> {
        self.taxpayers.is_memoised().then(|| self.world.probe())
    }

    fn push(
        &mut self,
        account: Account,
        posting: Posting,
        kind: TaxEntryKind,
        amount: i64,
        links: &[(i32, i32)],
    ) {
        let currency = account_currency(self.world, self.nodes, account);
        self.push_in_currency(account, posting, kind, amount, links, currency);
    }

    fn push_in_currency(
        &mut self,
        account: Account,
        posting: Posting,
        kind: TaxEntryKind,
        amount: i64,
        links: &[(i32, i32)],
        currency: Option<i32>,
    ) {
        let Some(party) = self.party(account, posting) else {
            return;
        };
        let Some(currency) = currency else {
            return;
        };
        self.book(party, kind, currency, TaxAmount::from_coins(amount), links);
    }

    fn book(
        &mut self,
        (actor, taxpayer): (Account, Account),
        kind: TaxEntryKind,
        currency: i32,
        amount: TaxAmount,
        links: &[(i32, i32)],
    ) {
        let jurisdiction = self.taxpayers.jurisdiction(taxpayer);
        let booking = jurisdiction
            .and_then(|(period, target)| Some((period, rate_raw(self.world, currency, target)?)));
        self.out.push(Entry {
            actor,
            taxpayer,
            kind,
            currency,
            amount,
            links: links.to_vec(),
            booking,
        });
    }

    fn earned_freight(&mut self) {
        let world = self.world;
        let services = || world.journal.freight_services();
        if let Some(probe) = self.probe() {
            probe.count_with(Counter::TaxWeekFreight, || services().count() as u64);
        }
        for (index, entry, delivery) in services() {
            let posting = (Lane::Accrual, index);
            if entry.week != self.turn || self.same_taxpayer(entry.payer, entry.payee, posting) {
                continue;
            }
            let links = [(delivery.contract, delivery.dispatch)];
            self.push_in_currency(
                entry.payee,
                posting,
                TaxEntryKind::FreightRevenue,
                entry.amount,
                &links,
                Some(delivery.currency),
            );
            if delivery.unallocated_fee > 0 {
                self.push_in_currency(
                    entry.payer,
                    posting,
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
        let rows = self.start.records;
        if let Some(probe) = self.probe() {
            probe.count(Counter::TaxWeekScans, 1);
            probe.count(Counter::TaxWeekCapitalized, marks.indices.len() as u64);
            let links = journal.carriage_links().len() as u64;
            probe.count(Counter::TaxWeekCarriageLinks, links);
            probe.count(Counter::TaxWeekRecords, rows.visited(journal.records()));
            probe.count_with(Counter::TaxWeekRecordsMatched, || {
                this_week(rows.rows(journal.records()), |record| record.turn == turn)
            });
        }
        let end = journal.records().len();
        let first = rows
            .rows(journal.records())
            .next()
            .map_or(end, |(at, _)| at);
        self.read_rows(first..end, Week::cash_rows);
    }

    /// Reads `rows` with `read`, on several threads when the rows are many. Each part has its
    /// own memo of taxpayers, which only caches answers about the unchanged world.
    fn read_rows(&mut self, rows: Range<usize>, read: fn(&mut Self, Range<usize>)) {
        let parts = rows.len() / PARALLEL_ROWS;
        let workers = self.fork.workers_for(parts);
        let probe = self.world.probe();
        if !self.taxpayers.is_memoised() || workers <= 1 {
            probe.count(Counter::TaxWeekReadSerial, 1);
            read(self, rows);
            return;
        }
        probe.count(Counter::TaxWeekReadParallel, 1);
        let step = rows.len().div_ceil(workers);
        let (world, nodes, turn, start) = (self.world, self.nodes, self.turn, self.start);
        let entries = self.fork.flat_map_ranges(probe, rows, step, |part| {
            let mut reader = Week::new(world, nodes, turn, start, true);
            read(&mut reader, part);
            reader.out
        });
        self.out.extend(entries);
    }

    /// The cash postings at `rows`, which hold every row of this week from their start on.
    fn cash_rows(&mut self, rows: Range<usize>) {
        let (world, turn) = (self.world, self.turn);
        let marks = &world.get::<ContractTable>().company_tax.capitalized;
        let journal = &world.journal;
        let memoised = self.taxpayers.is_memoised();
        let first = rows.start;
        let records = &journal.records()[rows.clone()];
        let mut marked = Ascending(marks.indices.range(first..).map(|&at| (at, ())).peekable());
        let links = journal.carriage_links();
        let mut linked = Ascending(
            links
                .range(first..)
                .map(|(&at, tags)| (at, tags))
                .peekable(),
        );
        for (index, record) in rows.zip(records) {
            let capitalized = match memoised {
                true => marked.at(index).is_some(),
                false => marks.indices.contains(&index),
            };
            let tags = match memoised {
                true => linked.at(index),
                false => links.get(&index),
            };
            let posting = (Lane::Cash, index);
            if record.turn != turn
                || record.amount <= 0
                // Storage is deducted when the market assesses it. A cash leg pays that claim.
                || record.kind == TransferKind::StorageFee
                || marks.turn == turn && capitalized
                || self.same_taxpayer(record.payer, record.payee, posting)
            {
                continue;
            }
            let links = tags.map_or(&[][..], Vec::as_slice);
            let replacement = record.kind == TransferKind::Purchase
                && self.funds_replacement(record.payer, posting, links);
            let cost = deduction(record.kind).or(replacement.then_some(TaxEntryKind::Replacement));
            if let Some(kind) = cost {
                self.push(record.payer, posting, kind, record.amount, links);
            }
            if let Some(kind) = income(record.kind) {
                self.push(record.payee, posting, kind, record.amount, links);
            }
        }
    }

    /// Charges accrued unpaid this week, such as toll arrears. Wage shortfalls become debts
    /// paid later as weekly wages, so they are deducted when paid.
    fn accrued_charges(&mut self) {
        let (world, turn) = (self.world, self.turn);
        let (rows, accruals) = (self.start.accruals, world.journal.accruals());
        if let Some(probe) = self.probe() {
            probe.count(Counter::TaxWeekAccruals, rows.visited(accruals));
            probe.count_with(Counter::TaxWeekAccrualsMatched, || {
                this_week(rows.rows(accruals), |accrual| accrual.week == turn)
            });
        }
        for (index, accrual) in rows.rows(accruals) {
            let posting = (Lane::Accrual, index);
            if accrual.week != self.turn
                || accrual.amount <= 0
                || matches!(accrual.kind, TransferKind::Wage | TransferKind::WeeklyWage)
                || self.same_taxpayer(accrual.payer, accrual.payee, posting)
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
            self.push_in_currency(accrual.payer, posting, kind, accrual.amount, &[], currency);
        }
    }

    /// Goods revenue in full, what was withheld from it, and the tax cost of noted external sales.
    fn sales(&mut self) {
        let (world, turn) = (self.world, self.turn);
        let goods = world.journal.goods();
        let rows = self.start.goods;
        let notes = world.journal.external_inventory_costs();
        if let Some(probe) = self.probe() {
            probe.count(Counter::TaxWeekGoods, rows.visited(goods));
            probe.count_with(Counter::TaxWeekGoodsMatched, || {
                this_week(rows.rows(goods), |sale| sale.turn == turn)
            });
            probe.count(Counter::TaxWeekExternalNotes, notes.len() as u64);
        }
        let first = rows.rows(goods).next().map_or(goods.len(), |(at, _)| at);
        self.read_rows(first..goods.len(), Week::goods_rows);
        for note in notes {
            let (posting, taxpayer) = ((Lane::Goods, note.goods_index), Account::Group(note.group));
            let sold = goods.get(note.goods_index).filter(|sale| {
                sale.turn == turn
                    && !self.same_taxpayer(sale.seller, sale.buyer, posting)
                    && self.taxpayers.at(sale.seller, posting) == Some(taxpayer)
            });
            if let (Some(sale), Some(basis)) = (sold, note.basis) {
                let cost = TaxAmount::from_raw(basis.tax_cost_raw(note.group));
                let kind = TaxEntryKind::CostOfGoodsSold;
                self.book((sale.seller, taxpayer), kind, note.continent, cost, &[]);
            }
        }
        for (index, currency, commission) in world.journal.foreign_household_commissions() {
            let sale = &goods[index];
            if sale.turn == turn {
                self.push_in_currency(
                    sale.seller,
                    (Lane::Goods, index),
                    TaxEntryKind::Fee,
                    commission,
                    &[],
                    Some(currency),
                );
            }
        }
    }
}

impl Week<'_> {
    /// Goods revenue of the sales at `rows`, and the luxury tax the shop withheld from each.
    fn goods_rows(&mut self, rows: Range<usize>) {
        let (world, turn) = (self.world, self.turn);
        let goods = &world.journal.goods()[rows.clone()];
        for (index, sale) in rows.zip(goods) {
            let posting = (Lane::Goods, index);
            if sale.turn != turn
                || sale.value <= 0
                || self.same_taxpayer(sale.seller, sale.buyer, posting)
            {
                continue;
            }
            let currency = world
                .journal
                .goods_currency(index)
                .or_else(|| account_currency(world, self.nodes, sale.seller));
            let withheld = world.journal.withheld_tax(index);
            let revenue = (TaxEntryKind::GoodsRevenue, sale.value);
            let tax = withheld.map(|tax| (TaxEntryKind::Fee, tax));
            for (kind, amount) in std::iter::once(revenue).chain(tax) {
                self.push_in_currency(sale.seller, posting, kind, amount, &[], currency);
            }
        }
    }
}

/// Below this many rows per worker a lane is read on the calling thread.
const PARALLEL_ROWS: usize = 8192;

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
        T::RouteFee
        | T::Fee
        | T::MarketCommission
        | T::AgencyCommission
        | T::MakersPart
        | T::Royalty => E::Fee,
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
        T::MakersPart => E::NameRevenue,
        _ => return None,
    })
}

impl Week<'_> {
    /// The account behind a party of a posting and its taxpayer then: a carriage escrow stands
    /// for its principal.
    fn party(&self, account: Account, posting: Posting) -> Option<(Account, Account)> {
        let account = principal(self.world, account)?;
        Some((account, self.taxpayers.at(account, posting)?))
    }

    /// Both parties belong to one taxpayer group: an internal movement, not a taxable event.
    fn same_taxpayer(&self, payer: Account, payee: Account, posting: Posting) -> bool {
        let parties = (self.party(payer, posting), self.party(payee, posting));
        matches!(parties, (Some((_, a)), Some((_, b))) if a == b)
    }

    /// A carriage-linked purchase by a party outside the shipper's group buys replacement
    /// goods at the carrier's expense (V49).
    fn funds_replacement(&self, payer: Account, posting: Posting, links: &[(i32, i32)]) -> bool {
        let Some(taxpayer) = self.taxpayers.at(payer, posting) else {
            return false;
        };
        let escrows = &self.world.get::<ContractTable>().intermediation.escrows;
        links.iter().any(|(contract, _)| {
            escrows.get(contract).is_some_and(|escrow| {
                self.taxpayers.at(escrow.principal, posting) != Some(taxpayer)
            })
        })
    }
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

#[cfg(test)]
mod tests {
    use super::{deduction, Ascending, TransferKind};

    #[test]
    fn ascending_lookups_find_the_listed_keys_and_skip_the_others() {
        let listed = [2usize, 3, 7];
        let mut cursor = Ascending(listed.iter().map(|&key| (key, key * 10)).peekable());
        let asked = [0, 3, 4, 7, 8];
        let found: Vec<_> = asked.iter().map(|&key| cursor.at(key)).collect();
        assert_eq!(found, [None, Some(30), None, Some(70), None]);
    }

    #[test]
    fn a_road_toll_is_no_company_deduction() {
        assert_eq!(deduction(TransferKind::RoadToll), None);
        assert!(deduction(TransferKind::ShipperToll).is_some());
    }
}
