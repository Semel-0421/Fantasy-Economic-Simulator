//! What is saved of a partnership. Every other figure is derived (`figures.rs`).
use super::super::interest::owable;
use super::super::state::{saved_enum, saved_record, Reader, Wire, Writer};
use crate::agents::{AgentTable, GroupTable};
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::Account;
use crate::world::WorldState;
use crate::SimClock;
use fes_core::io::IoError;
use std::collections::BTreeMap;

saved_enum!(StakeForm { 0 => Closed, 1 => Traded });
saved_enum!(Liability { 0 => Unlimited, 1 => Limited });

saved_record!(
    /// A partner's capital in its company, in the company's currency. `owed` is its part of the
    /// profit shared so far that the exchange could not change.
    Stake {
        company: i32,
        stake: i64,
        base: i64,
        owed: i64,
        currency: i32,
        liability: Liability,
    }
);

saved_record!(
    /// A member row's account with its company, in the row's currency.
    WorkingAccount {
        company: i32,
        capital: i64,
        own: i64,
        held: i64,
        lost: i64,
        share: i64,
        currency: i32,
        since: i32,
        stalled: i32,
        idle: i32,
    }
);

saved_record!(
    /// A former partner's claim on its company, or the company's claim on a former partner.
    /// Junior to every other debt.
    CapitalDebt {
        debtor: Account,
        creditor: Account,
        currency: i32,
        made: i32,
        taken_over: Option<i32>,
        before_successor: bool,
        outstanding: i64,
    }
);

saved_record!(
    #[derive(Default)]
    PartnershipBook {
        forms: BTreeMap<i32, StakeForm>,
        stakes: BTreeMap<i32, Stake>,
        accounts: BTreeMap<i32, WorkingAccount>,
        capital_debts: Vec<CapitalDebt>,
    }
);

impl Stake {
    /// What is the partner's before the company's gain or deficit.
    pub(crate) fn claim(&self) -> i64 {
        self.stake + self.owed
    }
}

impl PartnershipBook {
    /// Rows with a stake in the company, in row order.
    pub fn partners(&self, company: i32) -> Vec<i32> {
        let held = self.stakes.iter();
        held.filter(|(_, stake)| stake.company == company)
            .map(|(&row, _)| row)
            .collect()
    }

    /// Rows with a working account in the company, in row order.
    pub fn members(&self, company: i32) -> Vec<i32> {
        let held = self.accounts.iter();
        held.filter(|(_, account)| account.company == company)
            .map(|(&row, _)| row)
            .collect()
    }

    pub(crate) fn write_all(&self, writer: &mut Writer) {
        self.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<Self, IoError> {
        Self::read(reader)
    }

    pub(crate) fn valid(&self, world: &WorldState) -> bool {
        let rows = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
        let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
        let currencies = world
            .try_get::<CurrencyState>()
            .map_or(0, CurrencyState::continent_count);
        let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
        let row_known = |row: i32| (row as usize) < rows;
        let group_known = |group: i32| (group as usize) < groups;
        let currency_known = |currency: i32| (currency as usize) < currencies;
        let party = |account: Account| match account {
            Account::Merchant(row) => row_known(row),
            Account::Group(group) => group_known(group),
            _ => false,
        };
        self.forms.keys().all(|&group| group_known(group))
            && self.stakes.iter().all(|(&row, stake)| {
                row_known(row)
                    && self.forms.contains_key(&stake.company)
                    && currency_known(stake.currency)
                    && stake.stake >= 0
                    && stake.base >= 0
                    && stake.owed >= 0
            })
            && self.accounts.iter().all(|(&row, account)| {
                let WorkingAccount {
                    capital,
                    own,
                    held,
                    lost,
                    ..
                } = *account;
                row_known(row)
                    && self.forms.contains_key(&account.company)
                    && currency_known(account.currency)
                    && [capital, own, held, lost].iter().all(|&sum| sum >= 0)
                    && (0..=1000).contains(&account.share)
                    && (0..=turn).contains(&account.since)
                    && account.stalled >= 0
                    && account.idle >= 0
            })
            && self.capital_debts.iter().all(|debt| {
                party(debt.debtor)
                    && (party(debt.creditor)
                        || matches!(debt.creditor, Account::Households(node) if world
                            .try_get::<HouseholdCash>()
                            .is_some_and(|homes| (node as usize) < homes.cash.len())))
                    && debt.debtor != debt.creditor
                    && currency_known(debt.currency)
                    && owable(debt.outstanding)
                    && (0..=turn).contains(&debt.made)
                    && debt
                        .taken_over
                        .is_none_or(|week| (debt.made..=turn).contains(&week))
            })
    }
}

impl CapitalDebt {
    /// The week its age counts from.
    pub(crate) fn due_since(&self) -> i32 {
        self.taken_over.unwrap_or(self.made)
    }

    /// A debt of the company that existed when its successor became its partner.
    pub(crate) fn older_than_partner(&self, company: i32) -> bool {
        self.before_successor && self.debtor == Account::Group(company)
    }
}
