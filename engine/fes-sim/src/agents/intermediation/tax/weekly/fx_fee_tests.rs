//! The exchange fee of a tax or toll paid in another currency lowers the taxable profit once.
use super::*;
use crate::agents::intermediation::arrears::claim_tests::close_week;
use crate::agents::intermediation::partnership::closing::{pay_retained, tests::block};
use crate::agents::intermediation::partnership::leaving::tests::dismiss;
use crate::agents::intermediation::partnership::rig::{Firm, OPENING};
use crate::agents::intermediation::tax::TaxEntryKind;
use crate::agents::{BankState, GroupTable};
use crate::world::node_currency;
use fes_core::WorldLevel;

const FEE_PERMILLE: i64 = 100;

/// A company that owes `coins` to a treasury of another currency area since the opening.
struct Abroad(Firm);

impl Abroad {
    fn owes(kind: DebtKind, coins: i64) -> Self {
        let mut firm = Firm::trading().partner(100, 100, 0, 0).company_coins(400);
        firm.tax_period();
        let (nodes, home) = (firm.nodes(), firm.currency());
        let nations = nodes.level_start(WorldLevel::Nation);
        let foreign = |nation: &i32| node_currency(nodes, nations + nation) != home;
        let nation = (0..).find(foreign).unwrap();
        let currency = node_currency(nodes, nations + nation);
        let world = firm.world_mut();
        world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
        let reserves = &mut world.get_mut::<BankState>().international_reserve;
        reserves.fill(1_000);
        let debtor = match kind {
            DebtKind::SeveranceTax => Account::Merchant(firm.rows[0]),
            _ => Account::Group(firm.company),
        };
        firm.table_mut().intermediation.debts.push(Debt {
            debtor,
            creditor: Account::BankReserve(nation),
            currency,
            kind,
            accrual_turn: OPENING,
            row: None,
            outstanding: coins,
        });
        Self(firm)
    }

    /// The end of the given week after the opening, as `finish_turn` does it.
    fn finish_week(&mut self, week: i32) {
        let ctx = self.0.ctx_mut();
        ctx.world.get_mut::<SimClock>().turn = OPENING + week;
        pay_retained(ctx);
        close_week(ctx, Fx::from_permille(FEE_PERMILLE));
    }

    fn fees_paid(&self) -> Vec<i64> {
        let records = self.0.world().journal.records().iter();
        let fees = records.filter(|record| record.kind == TransferKind::FxFee);
        fees.map(|record| record.amount).collect()
    }

    /// The week after the opening and the coins of each exchange fee in the tax books.
    fn fees_deducted(&self) -> Vec<(i32, i64)> {
        let entries = self.0.table().company_tax.accruals().iter();
        let fees = entries.filter(|entry| entry.kind == TaxEntryKind::ExchangeFee);
        let coins = TaxAmount::from_coins(1).raw();
        fees.map(|fee| (fee.week - OPENING, (fee.amount.raw() / coins) as i64))
            .collect()
    }

    fn paid_and_deducted(kind: DebtKind) -> (Vec<i64>, Vec<(i32, i64)>) {
        let mut abroad = Self::owes(kind, 40);
        for week in 1..=3 {
            abroad.finish_week(week);
        }
        assert!(abroad.0.table().intermediation.debts.is_empty());
        (abroad.fees_paid(), abroad.fees_deducted())
    }
}

#[test]
fn the_fee_of_a_late_company_tax_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::Tax);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

#[test]
fn the_fee_of_a_late_toll_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::Toll);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

#[test]
fn the_fee_of_a_late_severance_tax_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::SeveranceTax);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

#[test]
fn a_retained_company_deducts_the_fee_of_its_tax_once() {
    let mut abroad = Abroad::owes(DebtKind::Tax, 40);
    block(&mut abroad.0);
    dismiss(&mut abroad.0, 0);
    let estates = &abroad.0.table().intermediation.company_estates;
    assert!(estates.contains_key(&abroad.0.company));
    let company = abroad.0.company as usize;
    abroad.0.world_mut().get_mut::<GroupTable>().cash[company] = 100;
    for week in 1..=3 {
        abroad.finish_week(week);
    }
    assert_eq!(abroad.fees_paid().len(), 1);
    assert_eq!(abroad.fees_deducted(), [(1, abroad.fees_paid()[0])]);
}
