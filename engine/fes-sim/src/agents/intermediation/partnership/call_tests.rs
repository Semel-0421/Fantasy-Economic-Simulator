use super::super::rig::{Firm, OPENING};
use super::*;
use crate::agents::intermediation::arrears::{
    collect_arrears, collect_claims, collect_operating_arrears,
};
use crate::agents::intermediation::hiring::{run_payroll, Conversion};
use crate::agents::intermediation::DebtKind;
use crate::agents::BankState;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::{SimClock, Simulation};
use fes_core::Fx;

/// Runs a payment pass with the turn's budget and no exchange fee.
fn pass(firm: &mut Firm, run: impl FnOnce(&mut WorldState, &NodeTable, &mut Conversion)) {
    let ctx = firm.ctx_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: Fx::ZERO,
    };
    run(&mut ctx.world, nodes, &mut conversion);
    budget.put_back(&mut ctx.world);
}

fn payroll(firm: &mut Firm) {
    let table = firm.table_mut();
    table.intermediation.payroll_turn = None;
    pass(firm, |world, nodes, conversion| {
        run_payroll(world, nodes, 0, Some(conversion), None);
    });
}

fn owed(firm: &Firm) -> i64 {
    let debts = firm.table().intermediation.debts.iter();
    let debts = debts.filter(|debt| debt.debtor == Account::Group(firm.company));
    debts.map(|debt| debt.outstanding).sum()
}

/// (coins, K, S, S0) of a partner.
fn partner(firm: &Firm, row: usize) -> (i64, i64, i64, i64) {
    let stake = firm.stake(row);
    (
        firm.cash(row),
        firm.account(row).own,
        stake.stake,
        stake.base,
    )
}

fn example_4(wages: i64) -> Firm {
    Firm::trading()
        .partner(150, 300, 100, 50)
        .partner(130, 100, 100, 30)
        .wages(wages)
}

#[test]
fn example_4_a_call_by_the_first_stake() {
    let mut firm = example_4(260);
    let total = firm.total_coins();
    payroll(&mut firm);
    assert_eq!(partner(&firm, 0), (5, 5, 345, 300));
    assert_eq!(partner(&firm, 1), (15, 15, 115, 100));
    assert_eq!((owed(&firm), firm.total_coins()), (0, total));
}

/// Its late claims, commissions and tolls call the members as its wages do.
#[test]
fn a_late_debt_of_each_kind_calls_the_members() {
    let late = [
        DebtKind::Claim,
        DebtKind::Commission,
        DebtKind::AdvanceRefund,
        DebtKind::Toll,
    ];
    for kind in late {
        let mut firm = example_4(0).owes(kind, Account::Group(1), 260);
        let total = firm.total_coins();
        firm.world_mut().get_mut::<SimClock>().turn += 1;
        pass(&mut firm, |world, nodes, conversion| {
            collect_claims(world, nodes, conversion);
            collect_arrears(world, nodes, conversion);
        });
        assert_eq!(partner(&firm, 0), (5, 5, 345, 300), "{kind:?}");
        assert_eq!(partner(&firm, 1), (15, 15, 115, 100), "{kind:?}");
        assert_eq!((owed(&firm), firm.total_coins()), (0, total));
    }
}

/// The reserve holds 40 coins, fewer than the debt of 100 and than the allowance of the week. The call
/// brings what the exchange takes of the company's coins, with its fee, and no more.
#[test]
fn a_late_debt_abroad_calls_for_what_the_exchange_can_pay() {
    let late = [
        (DebtKind::Claim, 78),
        (DebtKind::Commission, 80),
        (DebtKind::AdvanceRefund, 80),
    ];
    for (kind, rest) in late {
        let (mut firm, [_, foreign]) = Firm::abroad(0, 0, 0);
        let company = firm.company as usize;
        let creditor = firm.world().get::<GroupTable>().count() as i32;
        let mut areas = firm.nodes().continent.iter();
        let abroad = areas.position(|&area| area as usize == foreign);
        let groups = firm.world_mut().get_mut::<GroupTable>();
        groups.cash[company] = 0;
        groups.add(0, abroad.unwrap() as i32, -1, 0, false);
        let mut firm = firm
            .partner(400, 400, 400, 0)
            .owes(kind, Account::Group(creditor), 100);
        let ctx = firm.ctx_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        let nodes = ctx.services.get::<NodeTable>();
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        ctx.world.get_mut::<BankState>().international_reserve[foreign] = 40;
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::from_permille(100),
        };
        collect_claims(&mut ctx.world, nodes, &mut conversion);
        budget.put_back(&mut ctx.world);
        assert_eq!(
            (firm.cash(1), firm.company_cash(), owed(&firm)),
            (400 - 22, 0, rest),
            "{kind:?}"
        );
    }
}

/// A supply contract ends undelivered and the seller, a company, has spent the advance.
#[test]
fn a_company_refunds_the_rest_of_an_advance_when_it_has_coins_again() {
    use crate::agents::contract_system::ContractSystem;
    use crate::pipeline::System;
    let mut firm = Firm::trading().company_coins(40);
    firm.deposit(100);
    let buyer = Account::Merchant(firm.next_row());
    let held = |firm: &Firm| buyer.spendable(firm.world()).unwrap();
    let before = held(&firm);
    firm.world_mut().get_mut::<SimClock>().turn = OPENING + 13;
    ContractSystem::default().execute(firm.ctx_mut()).unwrap();
    let [refund] = &firm.table().intermediation.debts[..] else {
        panic!("one debt for the rest of the advance")
    };
    let seller = Account::Group(firm.company);
    assert_eq!(
        (refund.kind, refund.outstanding),
        (DebtKind::AdvanceRefund, 60)
    );
    assert_eq!((refund.debtor, refund.creditor), (seller, buyer));

    let mut firm = firm.company_coins(100);
    let collect = |firm: &mut Firm| {
        pass(firm, |world, nodes, conversion| {
            collect_claims(world, nodes, conversion);
        });
        (held(firm) - before, firm.company_cash())
    };
    assert_eq!(collect(&mut firm), (40, 100));
    firm.world_mut().get_mut::<SimClock>().turn += 1;
    assert_eq!(collect(&mut firm), (100, 40));
    assert_eq!(owed(&firm), 0);
}

#[test]
fn example_4_what_one_cannot_pay_the_other_does() {
    let mut firm = example_4(300);
    payroll(&mut firm);
    assert_eq!((firm.cash(0), firm.cash(1), owed(&firm)), (0, 0, 20));
}

#[test]
fn example_9_unshared_coins_are_called_before_own_ones() {
    let mut firm = Firm::trading().partner(160, 100, 100, 0).wages(160);
    payroll(&mut firm);
    let account = firm.account(0);
    let after = (account.capital, account.held, firm.cash(0), owed(&firm));
    assert_eq!(after, (0, 60, 0, 0));
}

#[test]
fn example_11_a_call_does_not_raise_the_payers_loss() {
    let mut firm = Firm::trading()
        .partner(80, 100, 0, 80)
        .partner(0, 100, 0, 0)
        .wages(200);
    payroll(&mut firm);
    let company = firm.figures();
    assert_eq!(
        (partner(&firm, 0), company.equity()),
        ((0, 0, 180, 100), -120)
    );
    assert_eq!(company.parts(&firm.stakes()), [-20, -100]);
}

#[test]
fn a_call_changes_neither_profit_nor_gain() {
    let mut firm = Firm::trading()
        .partner(190, 300, 100, 50)
        .partner(130, 100, 100, 30)
        .wages(290);
    let state = |firm: &Firm| {
        let profit = |row: usize| {
            let (account, assets) = (firm.account(row), &firm.assets(row));
            RowFigures { account, assets }.profit()
        };
        let gain = firm.figures().gain(&firm.stakes());
        (profit(0), profit(1), gain)
    };
    let before = state(&firm);
    payroll(&mut firm);
    // All three steps ran: capital, 40 unshared and 50 of the partners' own.
    assert_eq!((firm.account(0).held, owed(&firm)), (40, 0));
    assert_eq!(state(&firm), before);
}

/// The row's own debt lowers K*, so a pass that forgot the debts it holds would call own coins
/// where unshared ones are.
#[test]
fn a_pass_that_holds_the_debts_calls_the_same() {
    type Pass = fn(&mut WorldState, &NodeTable, &mut Conversion);
    let passes: [(DebtKind, Pass); 3] = [
        (DebtKind::Wage, |world, nodes, conversion| {
            world.get_mut::<ContractTable>().intermediation.payroll_turn = None;
            run_payroll(world, nodes, 0, Some(conversion), None);
        }),
        (DebtKind::Toll, |world, nodes, conversion| {
            collect_arrears(world, nodes, conversion);
        }),
        (DebtKind::EmployerUpkeep, |world, nodes, conversion| {
            collect_operating_arrears(world, nodes, conversion);
        }),
    ];
    let firm = |kind| {
        let mut firm = Firm::trading().partner(100, 100, 0, 100).wages(50);
        let own = Account::Merchant(firm.rows[0]);
        let debts = &mut firm.table_mut().intermediation.debts;
        debts[0].kind = kind;
        debts[0].accrual_turn = 0;
        let mut toll = debts[0].clone();
        (toll.debtor, toll.kind, toll.outstanding) = (own, DebtKind::OwnUpkeep, 40);
        debts.push(toll);
        firm
    };
    let outcome = |firm: &Firm| (firm.account(0).clone(), partner(firm, 0));
    for (kind, run) in passes {
        let mut direct = firm(kind);
        let (company, currency) = (direct.company, direct.currency());
        let ctx = direct.ctx_mut();
        let purse = &mut WorldPurse {
            world: &mut ctx.world,
        };
        let nodes = ctx.services.get();
        call_members(purse, nodes, Funding::ROWS, (company, currency), 50);
        assert_eq!((direct.account(0).held, direct.account(0).own), (40, 90));
        let mut by_pass = firm(kind);
        pass(&mut by_pass, run);
        assert_eq!(owed(&by_pass), 0, "{kind:?}");
        assert_eq!(outcome(&by_pass), outcome(&direct), "{kind:?}");
    }
}

#[test]
fn a_member_without_a_stake_keeps_its_own_coins() {
    let mut firm = Firm::trading().hire(80, 0, 80).wages(50);
    payroll(&mut firm);
    assert_eq!((firm.cash(0), owed(&firm)), (80, 50));
}

#[test]
fn a_limited_stake_is_loaded_and_not_called() {
    let mut firm = Firm::trading().partner(120, 100, 50, 70).wages(200);
    let row = firm.rows[0];
    let stake = firm.table_mut().partnership.stakes.get_mut(&row);
    stake.unwrap().liability = Liability::Limited;
    let ctx = firm.ctx();
    let (db, map) = (&ctx.services.database, &ctx.services.map);
    firm.sim = Simulation::load((**db).clone(), (**map).clone(), &firm.sim.save()).unwrap();
    payroll(&mut firm);
    assert_eq!((firm.cash(0), firm.account(0).own), (70, 70));
    assert_eq!(owed(&firm), 150);
}

#[test]
fn what_can_be_called_is_what_a_call_brings() {
    let mut firm = example_4(300).company_coins(7);
    let (company, currency) = (firm.company, firm.currency());
    let nodes = firm.nodes();
    let sum = callable(firm.world(), nodes, Funding::ROWS, (company, currency));
    payroll(&mut firm);
    assert_eq!((sum, owed(&firm)), (287, 13));
}

/// A wage in a currency the company does not hold and cannot buy.
#[test]
fn a_call_across_currencies_books_the_rows_side() {
    let mut firm = Firm::trading().partner(90, 100, 30, 60).wages(70);
    let (row, domestic) = (firm.rows[0], firm.currency());
    let nodes = firm.nodes();
    let foreign_node = (0..nodes.count())
        .find(|&node| nodes.continent[node] != domestic)
        .unwrap() as i32;
    let foreign = nodes.continent[foreign_node as usize];
    let world = firm.world_mut();
    world.get_mut::<BankState>().international_reserve.fill(0);
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[domestic as usize] = Fx::ONE;
    rates[foreign as usize] = Fx::from_int(2);
    let agents = world.get_mut::<AgentTable>();
    agents.home[row as usize] = foreign_node;
    agents.node[row as usize] = foreign_node;
    let table = world.get_mut::<ContractTable>();
    table.partnership.accounts.get_mut(&row).unwrap().currency = foreign;
    let debt = &mut table.intermediation.debts[0];
    (debt.creditor, debt.currency) = (Account::Households(foreign_node), foreign);
    let total = firm.total_coins();
    payroll(&mut firm);
    // 30 of capital, then 40 of its own, worth 80 in the company's currency.
    assert_eq!(partner(&firm, 0), (20, 20, 180, 100));
    assert_eq!((firm.account(0).capital, owed(&firm)), (0, 0));
    assert_eq!((firm.company_cash(), firm.total_coins()), (0, total));
}

/// An estate pays the company's claims by the same call, not from the settled row first.
#[test]
fn an_estate_calls_all_members() {
    use crate::agents::intermediation::custody;
    let mut firm = example_4(260);
    let row = firm.rows[1];
    firm.table_mut().intermediation.debts[0].row = Some(row);
    assert!(custody::close(firm.ctx_mut(), row));
    assert_eq!(partner(&firm, 0), (5, 5, 345, 300));
    assert_eq!(partner(&firm, 1), (15, 15, 115, 100));
    assert_eq!(firm.world().get::<SimClock>().turn, OPENING);
}
