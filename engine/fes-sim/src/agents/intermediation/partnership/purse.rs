//! The one way coins move between a company and a member, and what each movement books
//! (design 5.4).
use super::split::split;
use super::{PartnershipBook, WorkingAccount};
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Company to row: top-ups and outlays.
    Capital,
    /// Row to company.
    CapitalReturn,
    /// Row to company: coins that are neither capital nor the row's own.
    Unshared,
    /// Row to company: the company's part of a settled profit.
    ProfitShare,
    /// Company to row: what it holds for the row, at most that.
    HeldPaid,
    /// Row to company: a partner's own coins for the company's debts.
    OwnCalled,
    /// Company to row: a partner's part of the profit, or an old claim on the company.
    Payout,
    /// Company to row, then spent: a cost of the company.
    CargoProtection,
    /// Row to households; the levy posts the coins.
    Levy,
}

impl Purpose {
    /// Whether the coins go to the row, and their transfer kind.
    pub(super) fn transfer(self) -> Option<(bool, TransferKind)> {
        Some(match self {
            Self::Capital | Self::CargoProtection => (true, TransferKind::InternalFunding),
            Self::CapitalReturn | Self::Unshared | Self::OwnCalled => {
                (false, TransferKind::InternalFunding)
            }
            Self::ProfitShare => (false, TransferKind::ProfitShare),
            Self::HeldPaid => (true, TransferKind::ProfitShare),
            Self::Payout => (true, TransferKind::PartnerDistribution),
            Self::Levy => return None,
        })
    }
}

/// Where the coins and the book of the partnerships are: the world, or a job that detached them.
pub(crate) trait MemberPurse {
    fn book(&mut self) -> &mut PartnershipBook;
    /// Returns the coins moved.
    fn post(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) -> i64;
}

pub(crate) struct WorldPurse<'a> {
    pub world: &'a mut WorldState,
}

impl MemberPurse for WorldPurse<'_> {
    fn book(&mut self) -> &mut PartnershipBook {
        &mut self.world.get_mut::<ContractTable>().partnership
    }

    fn post(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) -> i64 {
        transfer(self.world, from, to, coins, kind)
    }
}

/// Moves coins of one currency and books what moved.
pub(crate) fn move_coins(
    purse: &mut impl MemberPurse,
    company: i32,
    row: i32,
    coins: i64,
    purpose: Purpose,
) -> i64 {
    let coins = match account(purse.book(), company, row) {
        Some(account) if purpose == Purpose::HeldPaid => coins.min(account.held),
        _ => coins,
    };
    let (group, merchant) = (Account::Group(company), Account::Merchant(row));
    let moved = match purpose.transfer() {
        Some((true, kind)) => purse.post(group, merchant, coins, kind),
        Some((false, kind)) => purse.post(merchant, group, coins, kind),
        None => coins,
    };
    book_move(purse.book(), company, row, moved, purpose);
    moved
}

/// Books coins the caller moved by an exchange or with a carriage link, in the row's currency.
/// Another company's coins book nothing: a carriage is funded by the carrier of its contract.
pub(crate) fn book_move(
    book: &mut PartnershipBook,
    company: i32,
    row: i32,
    coins: i64,
    purpose: Purpose,
) {
    if purpose == Purpose::OwnCalled {
        return own_called(book, company, row, (coins, coins));
    }
    let Some(account) = account(book, company, row) else {
        return;
    };
    match purpose {
        Purpose::Capital => account.capital += coins,
        Purpose::CapitalReturn => account.capital = (account.capital - coins).max(0),
        Purpose::Unshared => account.held += coins,
        Purpose::HeldPaid => account.held = (account.held - coins).max(0),
        Purpose::Payout => account.own += coins,
        Purpose::Levy => account.own = (account.own - coins).max(0),
        Purpose::ProfitShare | Purpose::CargoProtection | Purpose::OwnCalled => {}
    }
}

/// Own coins in the row's currency and in the company's: the stake shows who paid, its base what
/// was paid in without a call.
pub(crate) fn own_called(
    book: &mut PartnershipBook,
    company: i32,
    row: i32,
    (coins, to_stake): (i64, i64),
) {
    if let Some(account) = account(book, company, row) {
        account.own = (account.own - coins).max(0);
        if let Some(stake) = book.stakes.get_mut(&row) {
            stake.stake += to_stake;
        }
    }
}

/// Freight the company received, held for the rows by the units each carried.
pub(crate) fn credit_freight(
    book: &mut PartnershipBook,
    company: i32,
    coins: i64,
    carried: &[(i32, i64)],
) {
    let units: Vec<i64> = carried.iter().map(|&(_, units)| units).collect();
    for (part, &(row, _)) in split(coins, &units).into_iter().zip(carried) {
        if let Some(account) = account(book, company, row) {
            account.held += part;
        }
    }
}

/// A debt of the company that names the row ended at the company's cost: capital of the row.
pub(crate) fn tagged_debt_ended(book: &mut PartnershipBook, company: i32, row: i32, coins: i64) {
    book_move(book, company, row, coins, Purpose::Capital);
}

/// Whether a debt of this kind is a cost of the row it names. Wages and taxes are the company's.
pub(crate) fn charged_to_row(kind: DebtKind) -> bool {
    matches!(
        kind,
        DebtKind::EmployerUpkeep
            | DebtKind::EmployerRouteFee
            | DebtKind::Toll
            | DebtKind::Shipper
            | DebtKind::Consignor
    )
}

/// `tagged_debt_ended` for coins paid on the debt in its own currency.
pub(crate) fn tagged_debt_paid(world: &mut WorldState, debt: &Debt, coins: i64) {
    let (Account::Group(company), Some(row), true) =
        (debt.debtor, debt.row, charged_to_row(debt.kind))
    else {
        return;
    };
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    let Some(account) = accounts.get(&row).filter(|_| coins > 0) else {
        return;
    };
    let rates = world.get::<CurrencyState>();
    let coins = rates.convert(coins, debt.currency as usize, account.currency as usize);
    let book = &mut world.get_mut::<ContractTable>().partnership;
    tagged_debt_ended(book, company, row, coins);
}

fn account(book: &mut PartnershipBook, company: i32, row: i32) -> Option<&mut WorkingAccount> {
    let account = book.accounts.get_mut(&row);
    account.filter(|account| account.company == company)
}

#[cfg(test)]
mod tests {
    use super::super::assets::row_assets;
    use super::super::figures::RowFigures;
    use super::super::rig::Firm;
    use super::*;
    use crate::agents::intermediation::arrears;
    use crate::agents::intermediation::custody::ClaimCause;
    use crate::agents::intermediation::hiring::Conversion;
    use crate::economy::settlement::exchange::ExchangeBudget;
    use fes_core::Fx;

    /// A 100, K 50, F 10 and coins on both sides.
    fn firm() -> Firm {
        let mut firm = Firm::trading()
            .partner(200, 100, 100, 50)
            .company_coins(200);
        let row = firm.rows[0];
        let book = &mut firm.table_mut().partnership;
        book.accounts.get_mut(&row).unwrap().held = 10;
        firm
    }

    fn moved(firm: &mut Firm, coins: i64, purpose: Purpose) -> i64 {
        let (company, row) = (firm.company, firm.rows[0]);
        let world = firm.world_mut();
        move_coins(&mut WorldPurse { world }, company, row, coins, purpose)
    }

    fn profit(firm: &Firm) -> i64 {
        let assets = row_assets(firm.world(), firm.nodes(), &[], firm.rows[0]);
        let figures = RowFigures {
            account: firm.account(0),
            assets: &assets,
        };
        figures.profit()
    }

    #[test]
    fn each_purpose_books_what_the_design_says() {
        use Purpose::*;
        // The change of A, K, F, then of the row's and the company's coins.
        for (purpose, expected) in [
            (Capital, [20, 0, 0, 20, -20]),
            (CapitalReturn, [-20, 0, 0, -20, 20]),
            (Unshared, [0, 0, 20, -20, 20]),
            (HeldPaid, [0, 0, -10, 10, -10]),
            (ProfitShare, [0, 0, 0, -20, 20]),
            (OwnCalled, [0, -20, 0, -20, 20]),
            (Payout, [0, 20, 0, 20, -20]),
            (CargoProtection, [0, 0, 0, 20, -20]),
            (Levy, [0, -20, 0, 0, 0]),
        ] {
            let mut firm = firm();
            let total = firm.total_coins();
            moved(&mut firm, 20, purpose);
            let account = firm.account(0);
            let change = [
                account.capital - 100,
                account.own - 50,
                account.held - 10,
                firm.cash(0) - 200,
                firm.company_cash() - 200,
            ];
            assert_eq!(change, expected, "{purpose:?}");
            assert_eq!(firm.total_coins(), total);
        }
    }

    #[test]
    fn each_movement_has_its_transfer_kind() {
        for (purpose, kind) in [
            (Purpose::Unshared, TransferKind::InternalFunding),
            (Purpose::ProfitShare, TransferKind::ProfitShare),
            (Purpose::HeldPaid, TransferKind::ProfitShare),
            (Purpose::Payout, TransferKind::PartnerDistribution),
        ] {
            let mut firm = firm();
            moved(&mut firm, 5, purpose);
            let records = firm.world().journal.records();
            assert_eq!((records.len(), records[0].kind), (1, kind));
        }
    }

    #[test]
    fn an_own_coin_called_raises_the_stake() {
        let mut firm = firm();
        moved(&mut firm, 20, Purpose::OwnCalled);
        assert_eq!((firm.stake(0).stake, firm.stake(0).base), (120, 100));
    }

    #[test]
    fn a_row_without_an_account_only_moves_coins() {
        let mut firm = firm();
        firm.table_mut().partnership.accounts.clear();
        assert_eq!(moved(&mut firm, 20, Purpose::Capital), 20);
        assert_eq!((firm.cash(0), firm.company_cash()), (220, 180));
        assert!(firm.table().partnership.accounts.is_empty());
    }

    #[test]
    fn a_row_books_only_the_coins_of_its_own_company() {
        let mut firm = firm();
        let (company, row) = (firm.company, firm.rows[0]);
        let before = firm.table().partnership.clone();
        let book = &mut firm.table_mut().partnership;
        book_move(book, company + 1, row, 20, Purpose::Capital);
        credit_freight(book, company + 1, 20, &[(row, 1)]);
        assert_eq!(*book, before);
    }

    #[test]
    fn freight_of_one_contract_is_split_by_units_carried() {
        let mut firm = Firm::carrier().hire(0, 0, 0).hire(0, 0, 0);
        let (company, rows) = (firm.company, firm.rows.clone());
        let book = &mut firm.table_mut().partnership;
        credit_freight(book, company, 30, &[(rows[0], 2), (rows[1], 1)]);
        assert_eq!((firm.account(0).held, firm.account(1).held), (20, 10));
    }

    #[test]
    fn a_tagged_debt_paid_shows_no_profit() {
        for kind in [
            DebtKind::Toll,
            DebtKind::EmployerUpkeep,
            DebtKind::EmployerRouteFee,
        ] {
            let mut firm = firm();
            let row = firm.rows[0];
            let agents = firm.world().get::<crate::agents::AgentTable>();
            let creditor = Account::Households(agents.home[row as usize]);
            firm = firm.owes(kind, creditor, 30);
            let debt = &mut firm.table_mut().intermediation.debts[0];
            (debt.row, debt.accrual_turn) = (Some(row), 0);
            let (before, capital) = (profit(&firm), firm.account(0).capital);
            collect(&mut firm);
            assert!(firm.table().intermediation.debts.is_empty());
            assert_eq!(profit(&firm), before, "{kind:?}");
            assert_eq!(firm.account(0).capital, capital + 30);
        }
    }

    #[test]
    fn a_claim_paid_shows_no_profit() {
        for cause in [ClaimCause::Damages, ClaimCause::Delay] {
            let mut firm = firm();
            let debt = Debt {
                debtor: Account::Group(firm.company),
                creditor: Account::Facility(0),
                currency: firm.currency(),
                kind: DebtKind::Shipper,
                accrual_turn: 0,
                row: Some(firm.rows[0]),
                outstanding: 30,
            };
            let ledger = &mut firm.table_mut().custody;
            ledger.add_claim(0, cause, debt.clone());
            let before = profit(&firm);
            firm.table_mut().custody.claims[0].paid += 30;
            assert_eq!(profit(&firm), before + 30);
            tagged_debt_paid(firm.world_mut(), &debt, 30);
            assert_eq!(profit(&firm), before);
        }
    }

    fn collect(firm: &mut Firm) {
        let ctx = firm.ctx_mut();
        let nodes = ctx.services.get::<crate::world::NodeTable>();
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        arrears::collect_arrears(&mut ctx.world, nodes, &mut conversion);
        arrears::collect_operating_arrears(&mut ctx.world, nodes, &mut conversion);
        budget.put_back(&mut ctx.world);
    }
}
