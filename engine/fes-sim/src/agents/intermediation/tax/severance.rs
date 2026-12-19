//! V40 tax events on a completed in-kind dismissal.
use super::{quarterly_taxpayer, TaxAmount, TaxEntryKind};
use crate::agents::income_tax::assess_severance_tax;
use crate::agents::intermediation::tax_books::{account_currency, book};
use crate::stats::Account;
use crate::world::NodeTable;
use crate::SimContext;

/// Record the award after the row has joined the receiving group. The old employer
/// deducts the positive book value under company tax, and the receiver recognizes it
/// once under its own effective tax regime.
pub(crate) fn settle_severance(
    ctx: &mut SimContext,
    row: i32,
    previous_group: i32,
    receiving_group: i32,
    award: TaxAmount,
) {
    if award.raw() <= 0 || previous_group == receiving_group {
        return;
    }
    let employer = Account::Group(previous_group);
    let receiver = Account::Group(receiving_group);
    let nodes = ctx.services.get::<NodeTable>();
    let currency = account_currency(&ctx.world, nodes, Account::Merchant(row))
        .expect("dismissed row has a home currency");
    let turn = ctx.turn();
    if quarterly_taxpayer(&ctx.world, employer, turn).is_some() {
        assert!(book(
            &mut ctx.world,
            employer,
            TaxEntryKind::Severance,
            currency,
            award,
            Vec::new(),
        ));
    }
    if quarterly_taxpayer(&ctx.world, receiver, turn).is_some() {
        assert!(book(
            &mut ctx.world,
            receiver,
            TaxEntryKind::SeveranceIncome,
            currency,
            award,
            Vec::new(),
        ));
    } else {
        assess_severance_tax(ctx, row, award);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::cargo::merchant_holder;
    use crate::agents::facilities::OWNER_NPC;
    use crate::agents::finance::IncomeTaxState;
    use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
    use crate::agents::intermediation::arrears::collect_arrears;
    use crate::agents::intermediation::hiring::Conversion;
    use crate::agents::intermediation::tax::{
        assess_company_tax, prepare_company_tax_periods, TaxVehicleBook,
    };
    use crate::agents::intermediation::tax_books::transfer_row_tax_bases;
    use crate::agents::intermediation::{Debt, DebtKind};
    use crate::agents::{AgentTable, CargoTable, ContractTable, GroupTable};
    use crate::economy::markets::InventoryBasis;
    use crate::economy::settlement::exchange::ExchangeBudget;
    use crate::stats::{record_goods, transfer, GoodsRecord, TransferKind};
    use crate::world::node_currency;
    use crate::SimClock;
    use fes_core::Fx;
    use std::sync::Arc;

    fn pair(ctx: &mut SimContext, receiver_kind: u8) -> (i32, i32, i32, i32) {
        ctx.world.get_mut::<SimClock>().turn = 13;
        let agents = ctx.world.get::<AgentTable>();
        let row = agents
            .owner
            .iter()
            .position(|&owner| owner == OWNER_NPC)
            .unwrap();
        let home = agents.home[row];
        let groups = ctx.world.get_mut::<GroupTable>();
        let payer = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let receiver = groups.add(receiver_kind, home, -1, 0, false);
        ctx.world.get_mut::<AgentTable>().group[row] = payer;
        prepare_company_tax_periods(ctx);
        (row as i32, home, payer, receiver)
    }

    fn add_vehicle_book(ctx: &mut SimContext, row: i32, (payer_account, currency): (Account, i32)) {
        ctx.world
            .get_mut::<ContractTable>()
            .company_tax
            .vehicle_books
            .insert(
                row,
                TaxVehicleBook {
                    taxpayer: payer_account,
                    currency,
                    purchase_turn: 1,
                    life_weeks: Some(100),
                    basis: TaxAmount::from_coins(30),
                    depreciated: TaxAmount::from_coins(2),
                },
            );
    }

    #[test]
    fn company_recipient_accrues_severance_and_inherits_tax_books() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (row, home, payer, recipient) = pair(ctx, KIND_CARRIER);
        let currency = node_currency(ctx.services.get::<NodeTable>(), home);
        let payer_account = Account::Group(payer);
        let receiver_account = Account::Group(recipient);
        let payer_stock = InventoryBasis {
            book: 80,
            group: None,
            tax: None,
        }
        .with_tax(payer, TaxAmount::from_coins(60).raw());
        ctx.world.get_mut::<CargoTable>().add_with_basis(
            merchant_holder(row),
            0,
            1,
            Some(payer_stock),
        );
        add_vehicle_book(ctx, row, (payer_account, currency));
        ctx.world.get_mut::<AgentTable>().group[row as usize] = recipient;
        transfer_row_tax_bases(&mut ctx.world, row, payer, recipient);
        settle_severance(ctx, row, payer, recipient, TaxAmount::from_coins(80));
        let ledger = &ctx.world.get::<ContractTable>().company_tax;
        let [deduction, receipt] = ledger.accruals() else {
            panic!("one severance deduction and one receipt")
        };
        assert_eq!(
            (deduction.actor, deduction.kind, deduction.week),
            (payer_account, TaxEntryKind::Severance, 13)
        );
        assert_eq!(
            (receipt.actor, receipt.kind, receipt.week),
            (receiver_account, TaxEntryKind::SeveranceIncome, 13)
        );
        assert_eq!(
            assess_company_tax(
                TaxAmount::from_raw(TaxAmount::from_coins(100).raw() - deduction.amount.raw()),
                200
            ),
            4
        );
        assert_eq!(assess_company_tax(receipt.amount, 200), 16);
        assert_eq!(ledger.vehicle_books[&row].taxpayer, receiver_account);
        assert_eq!(
            ledger.vehicle_books[&row].remaining_book_value(),
            TaxAmount::from_coins(28)
        );
        let basis = ctx
            .world
            .get::<CargoTable>()
            .basis_lots()
            .find(|(holder, _, _)| *holder == merchant_holder(row))
            .unwrap()
            .2
            .basis
            .unwrap();
        assert_eq!(
            basis.tax_cost_raw(recipient),
            TaxAmount::from_coins(60).raw()
        );
        assert_eq!(basis.book_cost(), Some(80));
        let entries = ledger.accruals().len();
        settle_severance(ctx, row, payer, recipient, TaxAmount::from_coins(-1));
        assert_eq!(
            ctx.world
                .get::<ContractTable>()
                .company_tax
                .accruals()
                .len(),
            entries
        );
    }

    fn sell_the_cargo(world: &mut crate::WorldState, row: i32, home: i32, merchant: Account) {
        let buyer = Account::Households(home);
        transfer(world, Account::Genesis, buyer, 30, TransferKind::Seeding);
        let sold = world
            .get_mut::<CargoTable>()
            .take_with_basis(merchant_holder(row), 0, 1);
        assert_eq!(sold[0].units, 1);
        assert_eq!(
            transfer(world, buyer, merchant, 30, TransferKind::Purchase),
            30
        );
        record_goods(
            world,
            GoodsRecord {
                seller: merchant,
                buyer,
                good: 0,
                qty: 1,
                value: 30,
                turn: 14,
            },
        );
    }

    #[test]
    fn annual_tax_arrears_preserve_the_later_sale_in_annual_profit() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        Arc::make_mut(&mut ctx.services.database).config.tax_company = Fx::from_permille(100);
        let (row, home, payer, recipient) = pair(ctx, KIND_PRIVATE_ENTERPRISE);
        let index = row as usize;
        let merchant = Account::Merchant(row);
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.cash[index] = 2;
        agents.group[index] = recipient;
        ctx.world.get_mut::<CargoTable>().add_with_basis(
            merchant_holder(row),
            0,
            1,
            Some(InventoryBasis {
                book: 60,
                group: None,
                tax: None,
            }),
        );
        settle_severance(ctx, row, payer, recipient, TaxAmount::from_coins(80));
        assert_eq!(ctx.world.get::<AgentTable>().cash[index], 0);
        assert_eq!(ctx.world.get::<IncomeTaxState>().merchant_start[index], 0);
        let [claim] = &ctx.world.get::<ContractTable>().intermediation.debts[..] else {
            panic!("exactly one outstanding annual tax claim")
        };
        assert_eq!(claim.kind, DebtKind::SeveranceTax);
        assert_eq!(claim.outstanding, 6);
        let (creditor, currency) = (claim.creditor, claim.currency);

        ctx.world.get_mut::<SimClock>().turn = 14;
        let nodes = ctx.services.get::<NodeTable>();
        let mut budget = ExchangeBudget::new(&vec![0; nodes.continent_count() as usize]);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        sell_the_cargo(&mut ctx.world, row, home, merchant);
        assert_eq!(collect_arrears(&mut ctx.world, nodes, &mut conversion), 6);
        let cash = ctx.world.get::<AgentTable>().cash[index];
        let opening = ctx.world.get::<IncomeTaxState>().merchant_start[index];
        assert_eq!((cash, opening), (24, -6));
        assert_eq!(
            ctx.services
                .database
                .config
                .tax_company
                .mul_int(cash - opening),
            3
        );
        assert_eq!(collect_arrears(&mut ctx.world, nodes, &mut conversion), 0);
        let collected: i64 = ctx
            .world
            .journal
            .records()
            .iter()
            .filter(|record| {
                record.payer == merchant
                    && record.payee == creditor
                    && record.kind == TransferKind::Tax
            })
            .map(|record| record.amount)
            .sum();
        assert_eq!(collected, 8);

        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(Debt {
                debtor: merchant,
                creditor,
                currency,
                kind: DebtKind::Toll,
                accrual_turn: 14,
                row: Some(row),
                outstanding: 1,
            });
        assert_eq!(collect_arrears(&mut ctx.world, nodes, &mut conversion), 1);
        assert_eq!(ctx.world.get::<IncomeTaxState>().merchant_start[index], -6);
    }
}
