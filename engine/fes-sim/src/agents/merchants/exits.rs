//! What is saved of merchants that fail, wait or start again (merchant exits, parts B and C).
pub(crate) mod credit;
pub(crate) mod dealer_sale;
pub(crate) mod dormancy;
pub(crate) mod estate;
pub(crate) mod liquidation;
pub(crate) mod own_debts;
#[cfg(test)]
pub(crate) mod rig;
pub(crate) mod waits;

use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::state::{saved_record, Reader, Wire, Writer};
use crate::agents::intermediation::DebtKind;
use crate::agents::AgentTable;
use crate::world::WorldState;
use crate::{SimClock, SimContext};
use estate::Estates;
use fes_core::io::IoError;
use std::collections::BTreeMap;

saved_record!(
    #[derive(Default)]
    ExitRecord {
        dormant_since: Option<i32>,
        bankrupt_week: Option<i32>,
        restart_from: Option<i32>,
        credit_lost_week: Option<i32>,
        waiting_since: Option<i32>,
    }
);

saved_record!(
    #[derive(Default)]
    ExitBook {
        rows: BTreeMap<i32, ExitRecord>,
        /// By row; one entry for each row that was ever bankrupt.
        estates: Estates,
    }
);

impl ExitBook {
    pub(crate) fn write_all(&self, writer: &mut Writer) {
        self.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<Self, IoError> {
        Self::read(reader)
    }

    pub(crate) fn valid(&self, world: &WorldState) -> bool {
        let rows = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
        let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
        self.rows.iter().all(|(&row, record)| {
            (row as usize) < rows
                && record.restart_from.is_none_or(|week| week >= 0)
                && [
                    record.dormant_since,
                    record.bankrupt_week,
                    record.credit_lost_week,
                    record.waiting_since,
                ]
                .into_iter()
                .flatten()
                .all(|week| (0..=turn).contains(&week))
        }) && estate::estates_valid(world, self, rows)
    }
}

/// The order in which an insolvent row's debts are paid (design 6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PayRank {
    Wage = 2,
    Client = 3,
    Tax = 4,
    Operating = 6,
    Credit = 7,
    Capital = 8,
}

impl PayRank {
    pub(crate) const ALL: [Self; 6] = [
        Self::Wage,
        Self::Client,
        Self::Tax,
        Self::Operating,
        Self::Credit,
        Self::Capital,
    ];
}

pub(crate) fn rank_of(kind: DebtKind) -> PayRank {
    match kind {
        DebtKind::Wage => PayRank::Wage,
        DebtKind::Shipper | DebtKind::Consignor | DebtKind::AdvanceRefund | DebtKind::Claim => {
            PayRank::Client
        }
        DebtKind::Tax | DebtKind::AnnualTax | DebtKind::SeveranceTax | DebtKind::TaxRefund => {
            PayRank::Tax
        }
        DebtKind::EmployerUpkeep
        | DebtKind::EmployerRouteFee
        | DebtKind::Toll
        | DebtKind::OwnUpkeep
        | DebtKind::OwnRouteFee
        | DebtKind::Commission => PayRank::Operating,
        DebtKind::SpinOff => PayRank::Capital,
    }
}

/// Whether the row trades for itself: it is neither a member of a company nor a direct hire.
pub(crate) fn on_own_account(world: &WorldState, row: i32) -> bool {
    payroll_employer(world, row).is_none()
}

/// Why a row is bankrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BankruptcyCause {
    OwnDebt,
    Loan,
    Bill,
}

/// The bankrupts of the week, in row order: rows on their own account whose oldest own debt has
/// reached the limit, or whose loan or recourse bill is past its own.
pub(crate) fn list_bankrupts(ctx: &SimContext) -> Vec<(i32, BankruptcyCause)> {
    let config = &ctx.services.database.config;
    let limit = config.merchant_bankrupt_weeks;
    let mut causes = credit::overdue_rows(&ctx.world, config);
    causes.retain(|&row, _| on_own_account(&ctx.world, row));
    for (row, age) in (0..).zip(own_debts::debt_ages(&ctx.world)) {
        if age > 0 && age >= limit {
            causes.insert(row, BankruptcyCause::OwnDebt);
        }
    }
    causes.retain(|&row, _| !dormancy::is_dormant(&ctx.world, row));
    causes.into_iter().collect()
}

/// Two weeks before the limit a row gives up a step of its vehicle.
pub(crate) fn step_down_vehicles(ctx: &mut SimContext) {
    let warning = ctx.services.database.config.merchant_bankrupt_weeks - 2;
    let ages = (0..).zip(own_debts::debt_ages(&ctx.world));
    for (row, _) in ages.filter(|&(_, age)| age > 0 && age == warning) {
        liquidation::step_down_vehicle(ctx, row);
    }
}
