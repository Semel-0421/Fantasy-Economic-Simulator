//! Where one turn's postings start in each journal lane, so a weekly reader skips the rows
//! of earlier weeks. Derived from the rows themselves and never saved.
use super::{Account, Accrual, ForeignFlow, GoodsRecord, Journal, Record, TransferKind};
use std::collections::BTreeMap;

/// A journal row dated by the turn it belongs to.
trait Dated {
    fn turn(&self) -> i32;
}

impl Dated for Record {
    fn turn(&self) -> i32 {
        self.turn
    }
}

impl Dated for GoodsRecord {
    fn turn(&self) -> i32 {
        self.turn
    }
}

impl Dated for Accrual {
    fn turn(&self) -> i32 {
        self.week
    }
}

/// The rows of `turn`, the last one posted, found from the lane's end: rows stand in turn order.
fn last_turn<T: Dated>(rows: &[T], turn: i32) -> &[T] {
    let count = rows.iter().rev().take_while(|r| r.turn() == turn).count();
    let first = rows.len() - count;
    #[cfg(feature = "testing")]
    assert!(
        rows[..first].iter().all(|row| row.turn() != turn),
        "a row of turn {turn} stands before another turn's"
    );
    &rows[first..]
}

/// The newest turn among the rows examined so far and the position of its first row.
/// Rows are only appended, so each is examined once; a cleared lane starts over.
#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    examined: usize,
    newest: Option<(i32, usize)>,
}

impl Lane {
    fn start<T: Dated>(&mut self, rows: &[T], turn: i32) -> LaneStart {
        if self.examined > rows.len() {
            *self = Self::default();
        }
        let examined = rows.len() - self.examined;
        for (index, row) in rows.iter().enumerate().skip(self.examined) {
            if self.newest.is_none_or(|(newest, _)| row.turn() > newest) {
                self.newest = Some((row.turn(), index));
            }
        }
        self.examined = rows.len();
        let first = match self.newest {
            Some((newest, first)) if newest == turn => first,
            // A later turn is already posted: the asked turn may sit anywhere before it.
            Some((newest, _)) if newest > turn => 0,
            _ => rows.len(),
        };
        #[cfg(feature = "testing")]
        assert!(
            rows[..first].iter().all(|row| row.turn() != turn),
            "a row of turn {turn} precedes position {first}"
        );
        LaneStart { first, examined }
    }
}

/// The first position that can hold a row of the asked turn.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LaneStart {
    first: usize,
    examined: usize,
}

impl LaneStart {
    /// The rows from the start on, with their positions in the whole lane.
    pub(crate) fn rows<T>(self, rows: &[T]) -> impl Iterator<Item = (usize, &T)> {
        rows.iter().enumerate().skip(self.first)
    }

    /// Rows read to find the start plus the rows `rows` yields.
    pub(crate) fn visited<T>(self, rows: &[T]) -> u64 {
        (self.examined + rows.len().saturating_sub(self.first)) as u64
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WeekStart {
    pub records: LaneStart,
    pub goods: LaneStart,
    pub accruals: LaneStart,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::stats) struct WeekLanes {
    records: Lane,
    goods: Lane,
    accruals: Lane,
}

impl Journal {
    /// The payments of `turn`, the last turn that posted any.
    pub(crate) fn week_records(&self, turn: i32) -> &[Record] {
        last_turn(&self.records, turn)
    }

    /// The payments among them that cross a border, each with who gets the coins on the other side.
    pub(crate) fn week_across(&self, turn: i32) -> BTreeMap<usize, Account> {
        let first = self.records.len() - self.week_records(turn).len();
        let is_of_week = |flow: &&ForeignFlow| {
            let mut legs = flow.paid.iter().chain(&flow.received);
            legs.next().is_some_and(|&leg| leg >= first)
        };
        let flows = self.foreign_flows().iter().rev().take_while(is_of_week);
        let legs = flows.flat_map(|flow| flow.paid.iter().map(move |&paid| (flow, paid)));
        legs.filter_map(|(flow, paid)| Some((paid - first, self.receiver(flow, paid)?)))
            .collect()
    }

    fn receiver(&self, flow: &ForeignFlow, paid: usize) -> Option<Account> {
        let kind = self.records[paid].kind;
        let mut legs = flow.received.iter().map(|&leg| &self.records[leg]);
        legs.find(|leg| leg.kind == kind).map(|leg| leg.payee)
    }

    /// The accruals of `turn`, the last turn that posted any.
    fn week_accruals(&self, turn: i32) -> &[Accrual] {
        last_turn(&self.accruals, turn)
    }

    /// The wages of `turn` left unpaid, by payer, without those who got a loan.
    pub(crate) fn wage_shortfalls(&self, turn: i32) -> BTreeMap<Account, i64> {
        let mut shortfalls = BTreeMap::<Account, i64>::new();
        for entry in self.week_accruals(turn) {
            let wage = entry.kind == TransferKind::Wage
                || entry.kind == TransferKind::Upkeep && !matches!(entry.payer, Account::Group(_));
            if wage && entry.amount > 0 {
                let total = shortfalls.entry(entry.payer).or_default();
                *total = total.saturating_add(entry.amount);
            }
        }
        if shortfalls.is_empty() {
            return shortfalls;
        }
        for receipt in self.week_records(turn) {
            if receipt.kind == TransferKind::Loan && receipt.amount > 0 {
                shortfalls.remove(&receipt.payee);
            }
        }
        shortfalls
    }

    /// Where the rows dated `turn` start in the cash, goods and accrual lanes.
    pub(crate) fn week_start(&mut self, turn: i32) -> WeekStart {
        WeekStart {
            records: self.week.records.start(&self.records, turn),
            goods: self.week.goods.start(&self.goods, turn),
            accruals: self.week.accruals.start(&self.accruals, turn),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Row(i32);

    impl Dated for Row {
        fn turn(&self) -> i32 {
            self.0
        }
    }

    fn rows(turns: &[i32]) -> Vec<Row> {
        turns.iter().map(|&turn| Row(turn)).collect()
    }

    fn positions(start: LaneStart, rows: &[Row]) -> Vec<usize> {
        start.rows(rows).map(|(index, _)| index).collect()
    }

    #[test]
    fn week_start_skips_only_rows_of_other_turns() {
        let mut lane = Lane::default();
        let mut posted = rows(&[3, 3, 4, 3, 4]);
        let start = lane.start(&posted, 4);
        assert_eq!(positions(start, &posted), [2, 3, 4]);
        assert_eq!(start.visited(&posted), 8);

        posted.extend(rows(&[4, 5, 4, 5]));
        let start = lane.start(&posted, 5);
        assert_eq!(positions(start, &posted), [6, 7, 8]);
        assert_eq!(start.visited(&posted), 7);
        // An older turn falls back to the whole lane; a turn not yet posted has no rows.
        assert_eq!(lane.start(&posted, 4).rows(&posted).count(), 9);
        assert_eq!(lane.start(&posted, 6).rows(&posted).count(), 0);
        assert_eq!(lane.start(&posted, 6).visited(&posted), 0);
    }

    #[test]
    fn week_start_restarts_after_the_lane_is_cleared_or_replaced() {
        let mut lane = Lane::default();
        lane.start(&rows(&[7, 7, 8, 8]), 8);
        let shorter = rows(&[8, 9]);
        assert_eq!(positions(lane.start(&shorter, 9), &shorter), [1]);

        let mut journal = Journal::default();
        let entry = |week| Accrual {
            week,
            payer: crate::stats::Account::Households(0),
            payee: crate::stats::Account::Households(1),
            amount: 1,
            kind: crate::stats::TransferKind::Fee,
        };
        (0..3).for_each(|_| journal.accrue(entry(1)));
        journal.accrue(entry(2));
        assert_eq!(journal.week_start(2).accruals.first, 3);
        journal.clear();
        (0..3).for_each(|_| journal.accrue(entry(2)));
        journal.accrue(entry(3));
        assert_eq!(journal.week_start(2).accruals.first, 0);
        assert_eq!(journal.week_start(3).accruals.first, 3);
    }

    /// `wage_shortfalls` before it read from the lanes' ends.
    fn over_the_whole_quarter(journal: &Journal, turn: i32) -> BTreeMap<Account, i64> {
        let mut shortfalls = BTreeMap::<Account, i64>::new();
        for entry in &journal.accruals {
            let wage = entry.kind == TransferKind::Wage
                || entry.kind == TransferKind::Upkeep && !matches!(entry.payer, Account::Group(_));
            if entry.week == turn && wage && entry.amount > 0 {
                let total = shortfalls.entry(entry.payer).or_default();
                *total = total.saturating_add(entry.amount);
            }
        }
        if !shortfalls.is_empty() {
            for receipt in journal.records.iter().filter(|receipt| {
                receipt.turn == turn && receipt.kind == TransferKind::Loan && receipt.amount > 0
            }) {
                shortfalls.remove(&receipt.payee);
            }
        }
        shortfalls
    }

    /// Each week one payer is short, and another was but got a loan; the next week both are as
    /// if nothing had been.
    #[test]
    fn wage_shortfalls_are_the_weeks_alone() {
        let mut sim = crate::stats::journal_tests::fixture();
        for week in 0..8 {
            sim.step().unwrap();
            let journal = &mut sim.context_mut().world.journal;
            let (short, helped) = (Account::Facility(week), Account::Facility(100 + week));
            for (payer, amount) in [(short, 7), (helped, 5), (short, 4)] {
                journal.accrue(Accrual {
                    week,
                    payer,
                    payee: Account::Households(0),
                    amount,
                    kind: TransferKind::Wage,
                });
            }
            journal.records.push(Record {
                payer: Account::BankReserve(0),
                payee: helped,
                amount: 9,
                kind: TransferKind::Loan,
                turn: week,
            });
            let shortfalls = journal.wage_shortfalls(week);
            assert!(shortfalls[&short] >= 11);
            assert!(!shortfalls.contains_key(&helped));
            assert_eq!(shortfalls, over_the_whole_quarter(journal, week));
            assert!(journal.records[0].turn == 0 && journal.accruals[0].week <= week);
            assert_eq!(journal.wage_shortfalls(week + 1), BTreeMap::new());
        }
    }
}
