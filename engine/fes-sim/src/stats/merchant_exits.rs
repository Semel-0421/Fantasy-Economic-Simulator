//! How merchants leave: counters of what happened since the start, and what stands today
//! (merchant exits, design 10).
use crate::agents::groups::KIND_CARRIER;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::partnership::entry::is_partnership;
use crate::agents::intermediation::state::{saved_enum, saved_record, Reader, Wire, Writer};
use crate::agents::intermediation::DismissalCause;
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::stats::Account;
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

pub use crate::agents::merchants::exits::PayRank;

/// 1: nothing on the merchants of companies that stopped.
const VERSION: i32 = 2;

saved_enum!(
    /// Who loses a debt that is written off.
    #[derive(PartialOrd, Ord)]
    Bearer { 0 => Households, 1 => Treasury, 2 => Client, 3 => Lender, 4 => Partner }
);

saved_record!(
    /// Coins are counted in the currency they were paid or owed in, without an exchange.
    #[derive(Default)]
    MerchantExitStats {
        /// Completed, by cause: own debt, loan, bill.
        bankruptcies: [i64; 3],
        /// Completed, in the order of `DismissalCause`, but for those of `stopped`.
        dismissals: [i64; 6],
        written_off: BTreeMap<(PayRank, Bearer), i64>,
        /// What estates paid on written-off debts.
        recovered: i64,
        /// Rows that rest, summed over the weeks.
        dormant_weeks: i64,
        /// Own coins of partners for debts of their company.
        calls: i64,
        /// Profit paid to partners, in the coins of the company.
        distributions: i64,
        /// The rows' parts of settled profits: trading companies, carriers.
        working_shares: [i64; 2];
        stopped: i64,
    }
);

impl Bearer {
    fn of(rank: PayRank, creditor: Account) -> Self {
        match (rank, creditor) {
            (PayRank::Credit, _) => Self::Lender,
            (PayRank::Capital, _) => Self::Partner,
            (_, Account::Households(_)) => Self::Households,
            (PayRank::Tax, _) | (_, Account::BankReserve(_) | Account::InternationalReserve(_)) => {
                Self::Treasury
            }
            _ => Self::Client,
        }
    }
}

impl MerchantExitStats {
    /// A world without the section counts nothing.
    fn note(world: &mut WorldState, count: impl FnOnce(&mut Self)) {
        if let Some(stats) = world.try_get_mut::<Self>() {
            count(stats);
        }
    }

    /// Nothing is ever counted down, and a loss is noted only when coins are lost.
    fn is_sound(&self) -> bool {
        let coins = [
            self.recovered,
            self.dormant_weeks,
            self.calls,
            self.distributions,
            self.stopped,
        ];
        let counters = self.bankruptcies.iter().chain(&self.dismissals);
        let mut counters = counters.chain(&self.working_shares).chain(&coins);
        counters.all(|&count| count >= 0) && self.written_off.values().all(|&lost| lost > 0)
    }

    pub(crate) fn bankrupt(world: &mut WorldState, cause: BankruptcyCause) {
        Self::note(world, |stats| stats.bankruptcies[cause as usize] += 1);
    }

    pub(crate) fn dismissed(world: &mut WorldState, cause: DismissalCause) {
        Self::note(world, |stats| {
            let count = stats.dismissals.get_mut(cause as usize);
            *count.unwrap_or(&mut stats.stopped) += 1;
        });
    }

    pub(crate) fn lost(world: &mut WorldState, rank: PayRank, creditor: Account, coins: i64) {
        if coins > 0 {
            let key = (rank, Bearer::of(rank, creditor));
            Self::note(world, |stats| {
                *stats.written_off.entry(key).or_default() += coins
            });
        }
    }

    pub(crate) fn recovered(world: &mut WorldState, coins: i64) {
        Self::note(world, |stats| stats.recovered += coins);
    }

    pub(crate) fn rested(world: &mut WorldState, rows: usize) {
        Self::note(world, |stats| stats.dormant_weeks += rows as i64);
    }

    pub(crate) fn called(world: &mut WorldState, coins: i64) {
        if coins > 0 {
            Self::note(world, |stats| stats.calls += coins);
        }
    }

    pub(crate) fn distributed(world: &mut WorldState, coins: i64) {
        Self::note(world, |stats| stats.distributions += coins);
    }

    pub(crate) fn shared(world: &mut WorldState, company: i32, coins: i64) {
        let kind = kind_of(world, company);
        Self::note(world, |stats| stats.working_shares[kind] += coins);
    }
}

/// 0 for a trading company, 1 for a carrier.
fn kind_of(world: &WorldState, company: i32) -> usize {
    usize::from(world.get::<GroupTable>().kind[company as usize] == KIND_CARRIER)
}

impl<const N: usize> Wire for [i64; N] {
    fn write(&self, writer: &mut Writer) {
        self.iter().for_each(|value| value.write(writer));
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let mut values = [0; N];
        for value in &mut values {
            *value = i64::read(reader)?;
        }
        Ok(values)
    }
}

impl Component for MerchantExitStats {
    fn key(&self) -> &'static str {
        "stats.merchant_exits"
    }

    fn version(&self) -> i32 {
        VERSION
    }

    fn reads_version(&self, version: i32) -> bool {
        (1..=VERSION).contains(&version)
    }

    fn write(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        Wire::write(self, writer);
        self.stopped.write(writer);
    }

    fn read(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !self.reads_version(version) {
            return Err(IoError::InvalidLength);
        }
        let mut read = <Self as Wire>::read(reader)?;
        if version > 1 {
            read.stopped = i64::read(reader)?;
        }
        if !read.is_sound() {
            return Err(IoError::InvalidLength);
        }
        *self = read;
        Ok(())
    }
}

/// What stands today; derived, not saved. Pairs are trading companies and carriers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExitSnapshot {
    pub dormant: i32,
    pub estates: i32,
    pub estate_lots: i32,
    pub stakes: i64,
    pub capital: [i64; 2],
    pub own: [i64; 2],
}

pub fn exit_snapshot(world: &WorldState) -> ExitSnapshot {
    let table = world.get::<ContractTable>();
    let mut snapshot = ExitSnapshot::default();
    for record in table.exits.rows.values() {
        snapshot.dormant += i32::from(record.dormant_since.is_some());
    }
    let estates = table.exits.estates.values();
    for estate in estates.filter(|estate| estate.exists()) {
        let shelved: usize = estate.batches.iter().map(|batch| batch.lots.len()).sum();
        snapshot.estates += 1;
        snapshot.estate_lots += (shelved + estate.stored.len()) as i32;
    }
    for stake in table.partnership.stakes.values() {
        snapshot.stakes += stake.stake;
    }
    for account in table.partnership.accounts.values() {
        let kind = kind_of(world, account.company);
        snapshot.capital[kind] += account.capital;
        snapshot.own[kind] += account.own;
    }
    snapshot
}

/// The rows that work for a trading company or a carrier which keeps no account for them.
pub fn members_without_account(world: &WorldState) -> Vec<i32> {
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    let missing = |&row: &i32| {
        let employer = payroll_employer(world, row).filter(|&group| is_partnership(world, group));
        employer.is_some_and(|group| {
            accounts
                .get(&row)
                .is_none_or(|account| account.company != group)
        })
    };
    let rows = world.get::<AgentTable>().count() as i32;
    (0..rows).filter(missing).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(stats: &MerchantExitStats) -> bool {
        let mut writer = DotNetWriter::new(vec![]);
        Component::write(stats, &mut writer);
        let bytes = writer.into_inner();
        let mut loaded = MerchantExitStats::default();
        let read = loaded.read(&mut DotNetReader::new(&bytes), VERSION);
        read.is_ok_and(|()| loaded == *stats)
    }

    #[test]
    fn a_section_from_before_companies_stopped_is_read() {
        let mut stats = MerchantExitStats {
            dismissals: [1, 2, 3, 4, 5, 6],
            stopped: 7,
            ..MerchantExitStats::default()
        };
        let mut writer = DotNetWriter::new(vec![]);
        Wire::write(&stats, &mut writer);
        let mut loaded = MerchantExitStats::default();
        let bytes = writer.into_inner();
        let read = loaded.read(&mut DotNetReader::new(&bytes), 1);
        read.expect("version 1");
        stats.stopped = 0;
        assert_eq!(loaded, stats);
    }

    #[test]
    fn a_section_no_engine_writes_is_refused() {
        let lost = (PayRank::Tax, Bearer::Treasury);
        let sound = MerchantExitStats {
            bankruptcies: [0, 1, 2],
            written_off: BTreeMap::from([(lost, 1)]),
            ..MerchantExitStats::default()
        };
        assert!(reads(&sound) && reads(&MerchantExitStats::default()));
        let breaks: [fn(&mut MerchantExitStats); 10] = [
            |stats| stats.bankruptcies[1] = -1,
            |stats| stats.dismissals[5] = -1,
            |stats| stats.stopped = -1,
            |stats| stats.recovered = -1,
            |stats| stats.dormant_weeks = -1,
            |stats| stats.calls = -1,
            |stats| stats.distributions = -1,
            |stats| stats.working_shares[1] = -1,
            |stats| stats.written_off.values_mut().for_each(|coins| *coins = 0),
            |stats| stats.written_off.values_mut().for_each(|coins| *coins = -1),
        ];
        for (at, spoil) in breaks.into_iter().enumerate() {
            let mut stats = sound.clone();
            spoil(&mut stats);
            assert!(!reads(&stats), "case {at}");
        }
    }
}
