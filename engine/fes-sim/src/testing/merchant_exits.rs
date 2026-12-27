//! What must hold in a running world for the exits of merchants (design 11), for the measurement.
use crate::agents::bank_npc::merchant_of;
use crate::agents::intermediation::partnership::assets::working_cash;
use crate::agents::intermediation::partnership::quarter::unpaid_after_opening;
use crate::agents::intermediation::partnership::week::plan_top_ups;
use crate::agents::merchants::exits::list_bankrupts;
use crate::agents::{AgentTable, BillRoom, NpcLoanTable};
use crate::stats::Account;
use crate::{SimContext, SimError};

/// Opens the week as its first system would. The week then runs from there.
pub fn open_week(ctx: &mut SimContext) -> Result<(), SimError> {
    crate::turn_opening::open(ctx)
}

/// The rows that are bankrupt now and stand still.
pub fn standing_bankrupts(ctx: &SimContext) -> Vec<i32> {
    let destination = &ctx.world.get::<AgentTable>().destination;
    let rows = list_bankrupts(ctx).into_iter().map(|(row, _)| row);
    rows.filter(|&row| destination[row as usize] < 0).collect()
}

/// Loans and recourse bills of merchants: the row and the weeks past the limit of its kind.
pub fn overdue_credit(ctx: &SimContext) -> Vec<(i32, i32)> {
    let limits = &ctx.services.database.config.merchant_exits;
    let loans = ctx.world.get::<NpcLoanTable>();
    let loans = loans.borrower.iter().zip(&loans.overdue_weeks);
    let loans = loans.filter_map(|(&borrower, &weeks)| {
        Some((merchant_of(borrower)?, weeks - limits.loan_default_weeks))
    });
    let bills = ctx.world.get::<BillRoom>().secured.iter();
    let bills = bills
        .filter(|bill| bill.recourse)
        .filter_map(|bill| match bill.borrower {
            Account::Merchant(row) => {
                Some((row, ctx.turn() - bill.due - limits.bill_default_weeks))
            }
            _ => None,
        });
    loans.chain(bills).filter(|&(_, late)| late > 0).collect()
}

/// The coins a member works with: a top-up never brings it above them.
pub fn member_working_cash(ctx: &SimContext, row: i32) -> i64 {
    working_cash(&ctx.world, &ctx.services.database.config, row)
}

/// Members at a market that end the week below their working cash though their company could pay,
/// and the coins they lack.
pub fn unfilled_members(ctx: &SimContext) -> Vec<(i32, i64)> {
    plan_top_ups(ctx).into_iter().collect()
}

/// Companies that hold after an opening what it had to pay, and what that is.
pub fn unpaid_companies(ctx: &mut SimContext) -> Vec<(i32, &'static str, i64)> {
    unpaid_after_opening(ctx)
}
