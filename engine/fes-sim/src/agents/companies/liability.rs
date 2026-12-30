//! Calls on the unlimited members of a bankrupt company (NC11, C-ad).
use super::{entry, Member};
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::partnership::assets::row_assets;
use crate::agents::intermediation::partnership::figures::RowFigures;
use crate::agents::intermediation::partnership::purse::{book_move, Purpose};
use crate::agents::intermediation::partnership::split::split;
use crate::agents::intermediation::partnership::Liability;
use crate::agents::intermediation::tax_books::mark_capitalized;
use crate::agents::merchants::coins_at_bank::{ready_coins, top_up};
use crate::agents::{ContractTable, GroupTable, IncomeTaxState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::NodeTable;
use crate::{SimContext, WorldState};

/// A direct hire has no capital of its own. A working account answers only up to K*.
pub(crate) fn answers_with(world: &WorldState, nodes: &NodeTable, member: &Member) -> i64 {
    if member.liability != Liability::Unlimited {
        return 0;
    }
    match member.holder {
        Account::Group(group) => {
            let groups = world.get::<GroupTable>();
            if groups.kind[group as usize] == KIND_PRIVATE_ENTERPRISE {
                groups.cash[group as usize].max(0)
            } else {
                0
            }
        }
        Account::Merchant(row) => {
            let ready = ready_coins(world, row as usize);
            let Some(table) = world.try_get::<ContractTable>() else {
                return ready;
            };
            let Some(employer) = payroll_employer(world, row) else {
                return ready;
            };
            let account = table.partnership.accounts.get(&row);
            let Some(account) = account.filter(|a| a.company == employer && a.own > 0) else {
                return 0;
            };
            let assets = &row_assets(world, nodes, &[], row);
            RowFigures { account, assets }.own_left().min(ready)
        }
        _ => 0,
    }
}

/// Members replace the missing capital on the row before it pays its creditors again.
pub(super) fn collect(ctx: &mut SimContext, group: i32, due: i64) -> Vec<(Account, i64)> {
    pay_from_members(
        &mut ctx.world,
        ctx.services.get(),
        group,
        due,
        Account::Group(group),
        TransferKind::ShareIssue,
    )
}

/// Divide the call by base, then take the shortfall in book order. Post only once per member.
pub(crate) fn pay_from_members(
    world: &mut WorldState,
    nodes: &NodeTable,
    group: i32,
    due: i64,
    payee: Account,
    kind: TransferKind,
) -> Vec<(Account, i64)> {
    if due <= 0 {
        return Vec::new();
    }
    let members = &entry(world, group).expect("a founded company").members;
    let (mut payers, bases): (Vec<_>, Vec<_>) = members
        .iter()
        .filter(|member| member.liability == Liability::Unlimited)
        .map(|member| {
            (
                (member.holder, answers_with(world, nodes, member)),
                member.base,
            )
        })
        .unzip();
    let mut parts = split(due, &bases);
    let mut missing = due;
    for (part, &(_, limit)) in parts.iter_mut().zip(&payers) {
        *part = (*part).min(limit);
        missing -= *part;
    }
    for (call, part) in payers.iter_mut().zip(parts) {
        let (payer, limit) = *call;
        let more = missing.min(limit - part);
        missing -= more;
        let coins = part + more;
        call.1 = coins;
        if coins == 0 {
            continue;
        }
        top_up(world, payer, coins);
        let posting = world.journal.records().len();
        let paid = transfer(world, payer, payee, coins, kind);
        assert_eq!(paid, coins, "the member has the coins");
        if let Account::Merchant(row) = payer {
            if kind == TransferKind::Fee {
                // The merchant paid from its own capital. Its employer cannot deduct this fee.
                mark_capitalized(world, posting..posting + 1);
            }
            world
                .get_mut::<IncomeTaxState>()
                .move_merchant_capital(row as usize, -paid);
            let Some(table) = world.try_get_mut::<ContractTable>() else {
                continue;
            };
            let book = &mut table.partnership;
            if let Some(company) = book.accounts.get(&row).map(|a| a.company) {
                book_move(book, company, row, paid, Purpose::Levy);
            }
        }
    }
    payers.retain(|&(_, paid)| paid > 0);
    payers
}

/// A shortage at the exchange can leave part of a call unused. Only its payers get it back.
/// Returns the net contribution reaching creditors.
pub(super) fn return_unused(world: &mut WorldState, group: i32, calls: &[(Account, i64)]) -> i64 {
    let total: i64 = calls.iter().map(|&(_, paid)| paid).sum();
    let unused = world.get::<GroupTable>().cash[group as usize].clamp(0, total);
    if unused == 0 {
        return total;
    }
    let weights: Vec<_> = calls.iter().map(|&(_, paid)| paid).collect();
    for (&(payer, _), refund) in calls.iter().zip(split(unused, &weights)) {
        if refund == 0 {
            continue;
        }
        let returned = transfer(
            world,
            Account::Group(group),
            payer,
            refund,
            TransferKind::Transfer,
        );
        assert_eq!(
            returned, refund,
            "unspent calls are still on the company row"
        );
        if let Account::Merchant(row) = payer {
            world
                .get_mut::<IncomeTaxState>()
                .move_merchant_capital(row as usize, returned);
            if world.try_get::<ContractTable>().is_some() {
                crate::agents::merchants::exits::own_debts::credit_capital(world, payer, returned);
            }
        }
    }
    total - unused
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use crate::agents::companies::{week, CompanyState::Bankrupt, Member};
    use crate::agents::groups::KIND_COMPANY;
    use crate::agents::intermediation::partnership::{figures::RowFigures, rig::Firm, Liability};
    use crate::agents::{BondTable, GroupTable};
    use crate::stats::Account;
    use crate::testing::companies::{entry_mut, stand};

    fn employed_member() -> (Firm, i32) {
        let mut firm = Firm::trading().hire(130, 100, 70);
        let (home, row) = (firm.home, firm.rows[0]);
        let world = firm.world_mut();
        let group = world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, home, -1, 0, false);
        stand(world, group, (Bankrupt, false));
        entry_mut(world, group).members.push(Member {
            holder: Account::Merchant(row),
            stake: 100,
            base: 100,
            liability: Liability::Unlimited,
            estate_since: -1,
        });
        (firm, group)
    }

    #[test]
    fn a_merchant_of_a_trading_company_pays_from_its_own_capital_only() {
        let (mut firm, group) = employed_member();
        let home = firm.home;
        firm.world_mut()
            .get_mut::<BondTable>()
            .add(group, home, 100);
        let profit = |firm: &Firm| {
            RowFigures {
                account: firm.account(0),
                assets: &firm.assets(0),
            }
            .profit()
        };
        let before = profit(&firm);
        week::close_week(firm.ctx_mut());
        // Only 30 of the 70 remain above the employer's 100.
        assert_eq!((firm.cash(0), firm.account(0).own), (100, 40));
        assert_eq!(profit(&firm), before);
    }

    #[test]
    fn the_unused_call_restores_a_working_merchants_own_capital_and_tax_basis() {
        use crate::agents::IncomeTaxState;
        use crate::stats::{transfer, TransferKind};
        let (mut firm, group) = employed_member();
        let (row, home) = (firm.rows[0] as usize, firm.home);
        let ctx = firm.ctx_mut();
        ctx.world
            .get_mut::<IncomeTaxState>()
            .merchant_start
            .resize(row + 1, 0);
        let start = ctx.world.get::<IncomeTaxState>().merchant_start[row];
        let calls = super::collect(ctx, group, 30);
        assert_eq!(calls, [(Account::Merchant(row as i32), 30)]);
        assert_eq!(
            transfer(
                &mut ctx.world,
                Account::Group(group),
                Account::Households(home),
                7,
                TransferKind::WeeklyWage
            ),
            7
        );
        assert_eq!(super::return_unused(&mut ctx.world, group, &calls), 7);
        assert_eq!(
            ctx.world.get::<IncomeTaxState>().merchant_start[row],
            start - 7
        );
        assert_eq!((firm.cash(0), firm.account(0).own), (123, 63));
    }

    #[test]
    fn a_members_postage_is_no_deduction_for_its_employer() {
        use crate::agents::intermediation::{tax::TaxAmount, tax_books::accrue_week};
        use crate::agents::PrivateBanks;
        use crate::stats::{transfer, TransferKind::Fee};

        let (mut firm, group) = employed_member();
        firm.tax_period();
        let merchant = Account::Merchant(firm.rows[0]);
        let post = Account::Group(firm.world().get::<PrivateBanks>().postal[0]);
        let ctx = firm.ctx_mut();
        let nodes = ctx.services.get();
        assert_eq!(
            super::pay_from_members(&mut ctx.world, nodes, group, 20, post, Fee),
            [(merchant, 20)]
        );
        assert_eq!(transfer(&mut ctx.world, merchant, post, 3, Fee), 3);
        accrue_week(&mut ctx.world, nodes);
        let entries = firm.table().company_tax.accruals();
        let costs: Vec<_> = entries
            .iter()
            .filter(|e| e.actor == merchant)
            .map(|e| e.amount)
            .collect();
        assert_eq!(costs, [TaxAmount::from_coins(3)]);
    }
}
