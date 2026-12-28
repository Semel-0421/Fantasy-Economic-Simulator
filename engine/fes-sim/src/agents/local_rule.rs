//! `agents.local_rule`: what each house took in, by which it keeps, invests and rules.
use super::columns::{read_col, write_col};
use super::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::HouseholdState;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{Component, NodeTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

/// Version 1, by node: the house seated there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalRule {
    /// Its income since the first week of this year, and that of the year before.
    pub income_year: Vec<i64>,
    pub income_last: Vec<i64>,
}

impl LocalRule {
    /// Before its first year is over a house counts on a year of its tax at the opening's incomes.
    pub(crate) fn at_start(
        world: &WorldState,
        nodes: &NodeTable,
        config: &SimulationConfig,
    ) -> Self {
        let (nobles, people) = (world.get::<NobleState>(), world.get::<HouseholdState>());
        Self {
            income_year: vec![0; nodes.count()],
            income_last: nobles.opening_purses(nodes, people, config, WEEKS_PER_YEAR),
        }
    }

    fn close_year(&mut self) {
        std::mem::swap(&mut self.income_last, &mut self.income_year);
        self.income_year.fill(0);
    }
}

impl Component for LocalRule {
    fn key(&self) -> &'static str {
        "agents.local_rule"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.income_year);
        write_col(w, &self.income_last);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.income_year)?;
        read_col(r, &mut self.income_last)?;
        let mut coins = self.income_year.iter().chain(&self.income_last);
        let sound = coins.all(|&coins| coins >= 0);
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

/// The coins a house holds back: some weeks of last year's income.
pub fn keep(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let income = world.get::<LocalRule>().income_last[house as usize];
    let weeks = config.dispositions.house_keep_weeks;
    (i128::from(income) * i128::from(weeks) / i128::from(WEEKS_PER_YEAR)) as i64
}

/// The part of `keep` that has still to last until the next tax, in the year's first week.
pub fn needs(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let left = WEEKS_PER_YEAR - world.get::<SimClock>().week();
    let keep = i128::from(keep(world, config, house));
    (keep * i128::from(left) / i128::from(WEEKS_PER_YEAR)) as i64
}

/// The house that lives on this payment. What only comes back to it is no income: what it sold,
/// lent or had invested.
fn earner(record: &Record) -> Option<i32> {
    let Account::Noble(house) = record.payee else {
        return None;
    };
    let earned = match record.kind {
        TransferKind::Tax
        | TransferKind::CompanyTaxDistribution
        | TransferKind::Dividend
        | TransferKind::Interest => true,
        TransferKind::Transfer => {
            matches!(record.payer, Account::Noble(_) | Account::Households(_))
        }
        _ => false,
    };
    earned.then_some(house)
}

/// Adds the week's income while the journal still holds it. The year's tax is paid in the first
/// week of the next one, so the year closes after that week.
pub(crate) fn close_week(ctx: &mut SimContext) {
    if ctx.world.try_get::<LocalRule>().is_none() {
        return;
    }
    let clock = ctx.clock();
    let (turn, closes) = (clock.turn, clock.turn > 0 && clock.is_new_year());
    let records = ctx.world.journal.week_records(turn).iter();
    let earned: Vec<_> = records
        .filter_map(|record| Some((earner(record)?, record.amount)))
        .collect();
    let rule = ctx.world.get_mut::<LocalRule>();
    for (house, coins) in earned {
        rule.income_year[house as usize] += coins;
    }
    if closes {
        rule.close_year();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{transfer, Account, TransferKind};
    use crate::SimClock;
    use TransferKind::*;

    const HOUSE: Account = Account::Noble(0);

    /// Closes week `turn`, in which each of these reached the house.
    fn week(ctx: &mut SimContext, turn: i32, paid: &[(Account, i64, TransferKind)]) {
        ctx.world.get_mut::<SimClock>().turn = turn;
        for &(payer, coins, kind) in paid {
            transfer(&mut ctx.world, Account::Genesis, payer, coins, Seeding);
            assert_eq!(transfer(&mut ctx.world, payer, HOUSE, coins, kind), coins);
        }
        close_week(ctx);
    }

    fn books(ctx: &SimContext) -> (i64, i64) {
        let rule = ctx.world.get::<LocalRule>();
        (rule.income_year[0], rule.income_last[0])
    }

    #[test]
    fn a_house_lives_on_its_tax_aid_and_capital() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<LocalRule>().income_last[0] = 9;
        let (people, state) = (Account::Households(0), Account::BankReserve(0));
        week(
            ctx,
            1,
            &[
                (people, 1, Tax),
                (state, 20, CompanyTaxDistribution),
                (people, 300, Transfer),
                (Account::Noble(1), 4_000, Transfer),
                (Account::Group(0), 50_000, Dividend),
                (state, 600_000, Interest),
            ],
        );
        assert_eq!(books(ctx), (654_321, 9));
        week(
            ctx,
            2,
            &[
                (people, 1, Purchase),
                (state, 1, BondRedeem),
                (state, 1, Repay),
                (state, 1, Transfer),
                (Account::Group(0), 1, Withdraw),
                (Account::Noble(1), 1, BondSale),
            ],
        );
        assert_eq!(books(ctx), (654_321, 9), "its own coins coming back");
    }

    #[test]
    fn the_first_week_belongs_to_the_year_before() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<LocalRule>().income_last[0] = 9;
        let tax = |coins| [(Account::Households(0), coins, Tax)];
        week(ctx, 0, &tax(5));
        assert_eq!(books(ctx), (5, 9), "no year ended before the start");
        week(ctx, 51, &tax(70));
        assert_eq!(books(ctx), (75, 9));
        week(ctx, 52, &tax(1_000));
        assert_eq!(books(ctx), (0, 1_075));
        week(ctx, 53, &tax(3));
        assert_eq!(books(ctx), (3, 1_075));
    }
}
