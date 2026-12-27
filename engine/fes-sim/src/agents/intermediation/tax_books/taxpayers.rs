//! The company-tax unit and open period of posting parties at one turn, resolved once each
//! while the world is only read.
use super::jurisdiction;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxPeriodKey};
use crate::agents::{AgentTable, ContractTable, FacilityTable, GroupTable};
use crate::probe::Counter;
use crate::stats::{Account, Lane, TitleChange};
use crate::world::WorldState;
use std::cell::Cell;
use std::collections::BTreeMap;

/// One answer per table row: not asked yet, or the answer.
type Memo<T> = Vec<Cell<Option<Option<T>>>>;

fn memo<T: Copy>(rows: usize) -> Memo<T> {
    vec![Cell::new(None); rows]
}

fn recall<T: Copy>(memo: &Memo<T>, id: i32, resolve: impl FnOnce() -> Option<T>) -> Option<T> {
    let Some(slot) = usize::try_from(id).ok().and_then(|row| memo.get(row)) else {
        return resolve();
    };
    slot.get().unwrap_or_else(|| {
        let answer = resolve();
        slot.set(Some(answer));
        answer
    })
}

/// Taxpayer answers for one borrow of the world. Without the memo every question is resolved
/// anew, as the reader did before.
pub(super) struct Taxpayers<'a> {
    world: &'a WorldState,
    turn: i32,
    memoised: bool,
    /// The facilities that changed hands this turn, each with its changes in order.
    titles: BTreeMap<i32, Vec<&'a TitleChange>>,
    merchants: Memo<Account>,
    facilities: Memo<Account>,
    groups: Memo<Account>,
    periods: Memo<(TaxPeriodKey, i32)>,
}

impl<'a> Taxpayers<'a> {
    pub(super) fn memoised(world: &'a WorldState, turn: i32) -> Self {
        let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
        Self {
            merchants: memo(world.try_get::<AgentTable>().map_or(0, AgentTable::count)),
            facilities: memo(
                world
                    .try_get::<FacilityTable>()
                    .map_or(0, FacilityTable::count),
            ),
            groups: memo(groups),
            periods: memo(groups),
            memoised: true,
            ..Self::resolving(world, turn)
        }
    }

    pub(super) fn resolving(world: &'a WorldState, turn: i32) -> Self {
        let mut titles = BTreeMap::<_, Vec<_>>::new();
        for change in world.journal.title_changes(turn) {
            titles.entry(change.facility).or_default().push(change);
        }
        Self {
            titles,
            world,
            turn,
            memoised: false,
            merchants: Vec::new(),
            facilities: Vec::new(),
            groups: Vec::new(),
            periods: Vec::new(),
        }
    }

    pub(super) fn is_memoised(&self) -> bool {
        self.memoised
    }

    /// The quarterly taxpayer of an account when the posting at `index` of `lane` was made: a
    /// facility that changed hands later in the turn answered to the holder it had then.
    pub(super) fn at(&self, account: Account, (lane, index): (Lane, usize)) -> Option<Account> {
        let changes = match account {
            Account::Facility(row) => self.titles.get(&row),
            _ => None,
        };
        match changes.and_then(|all| all.iter().find(|change| change.follows(lane, index))) {
            Some(held) if held.owner == OWNER_NPC => self.active(Account::Group(held.group)),
            Some(_) => None,
            None => self.active(account),
        }
    }

    /// The quarterly taxpayer of an account at this turn.
    pub(super) fn active(&self, account: Account) -> Option<Account> {
        let (world, turn) = (self.world, self.turn);
        let resolve = || {
            world.probe().count(Counter::TaxWeekTaxpayerLookups, 1);
            quarterly_taxpayer(world, account, turn)
        };
        match account {
            _ if !self.memoised => quarterly_taxpayer(world, account, turn),
            Account::Merchant(row) => recall(&self.merchants, row, resolve),
            Account::Facility(row) => recall(&self.facilities, row, resolve),
            Account::Group(group) => recall(&self.groups, group, resolve),
            _ => resolve(),
        }
    }

    /// The open period of a taxpayer at this turn and its jurisdiction currency.
    pub(super) fn jurisdiction(&self, taxpayer: Account) -> Option<(TaxPeriodKey, i32)> {
        let (world, turn) = (self.world, self.turn);
        if !self.memoised {
            return jurisdiction(world, taxpayer, turn);
        }
        let group = match taxpayer {
            Account::Group(group) => group,
            _ => -1,
        };
        recall(&self.periods, group, || {
            let ledger = &world.get::<ContractTable>().company_tax;
            let period = ledger.period_at(taxpayer, turn)?;
            Some((period, ledger.periods()[&period].currency))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_resolved_once_and_rows_outside_the_memo_every_time() {
        let memo = memo::<i32>(2);
        let asked = Cell::new(0);
        let ask = |id, answer| {
            recall(&memo, id, || {
                asked.set(asked.get() + 1);
                answer
            })
        };
        assert_eq!((ask(1, Some(7)), ask(1, Some(9))), (Some(7), Some(7)));
        assert_eq!((ask(0, None), ask(0, Some(3))), (None, None));
        assert_eq!(asked.get(), 2);
        assert_eq!((ask(2, Some(4)), ask(-1, Some(5))), (Some(4), Some(5)));
        assert_eq!((ask(2, None), asked.get()), (None, 5));
    }
}
