use super::*;
use crate::agents::intermediation::partnership::rig::{Firm, OPENING};
use crate::agents::intermediation::{DebtKind, Employment};
use crate::pipeline::finish_turn;
use crate::stats::macro_accounts::lines::BoundaryLine;
use std::sync::Arc;

const BUFFER: i64 = 300;

/// Buffer 300 and rate 10% at full employment for the first row, which alone has a surplus.
fn levied(mut firm: Firm) -> Firm {
    let (row, seed) = (firm.rows[0], firm.ctx().seed());
    let above = |fraction: Fx| Fx::from_raw(fraction.raw() + 1);
    let services = &mut firm.ctx_mut().services;
    let config = &mut Arc::make_mut(&mut services.database).config;
    let start = capital_start(config, seed, row);
    config.labor_merchant_buffer = above(Fx::from_ratio(BUFFER, start));
    assert_eq!(config.labor_merchant_buffer.mul_int(start), BUFFER);
    config.labor_merchant_wage = above(Fx::from_permille(100));
    let world = firm.world_mut();
    world.get_mut::<LaborState>().employment.fill(Fx::ONE_RAW);
    let agents = world.get_mut::<AgentTable>();
    for (at, coins) in agents.cash.iter_mut().enumerate() {
        if at != row as usize {
            *coins = 0;
        }
    }
    firm
}

fn levy_of(firm: &Firm) -> i64 {
    let payer = Account::Merchant(firm.rows[0]);
    let records = firm.world().journal.records().iter();
    let levies = records.filter(|record| {
        record.kind == TransferKind::SurplusLevy
            && record.payer == payer
            && matches!(record.payee, Account::Households(_))
    });
    levies.map(|record| record.amount).sum()
}

#[test]
fn the_levy_takes_a_part_of_the_own_capital() {
    let mut firm = levied(Firm::trading().partner(500, 100, 100, 400));
    let (stake, total) = (firm.stake(0).clone(), firm.total_coins());
    let equity = firm.figures().equity();
    levy_surplus(firm.ctx_mut());
    let account = firm.account(0);
    assert_eq!(
        (account.own, firm.cash(0), account.capital),
        (390, 490, 100)
    );
    let after = firm.stake(0);
    assert_eq!((after.stake, after.base), (stake.stake, stake.base));
    assert_eq!(firm.figures().equity(), equity);
    assert_eq!((levy_of(&firm), firm.total_coins()), (10, total));
}

#[test]
fn no_levy_after_a_loss() {
    let mut firm = levied(Firm::trading().partner(300, 100, 100, 400));
    let owner = [Account::Merchant(firm.rows[0])];
    let reader = AssetReader::new(firm.world(), firm.nodes(), &[], owner);
    assert_eq!(own_coins(firm.world(), &reader, firm.rows[0]), 200);
    levy_surplus(firm.ctx_mut());
    assert_eq!((firm.account(0).own, firm.cash(0)), (400, 300));
}

/// Coins that the company has in the row are never levied.
#[test]
fn the_companys_capital_is_not_levied() {
    let mut firm = levied(Firm::trading().partner(900, 700, 700, 200));
    levy_surplus(firm.ctx_mut());
    assert_eq!((levy_of(&firm), firm.cash(0)), (0, 900));
}

#[test]
fn a_direct_hire_pays_no_levy() {
    for employed in [true, false] {
        let mut firm = levied(Firm::trading().hire(500, 0, 0));
        let (row, home) = (firm.rows[0], firm.world().get::<AgentTable>().home[0]);
        let groups = firm.world_mut().get_mut::<super::super::GroupTable>();
        let owner = groups.add(crate::agents::groups::KIND_COMPANY, home, -1, 0, false);
        firm.world_mut().get_mut::<AgentTable>().group[row as usize] = owner;
        firm.table_mut().partnership.accounts.clear();
        if employed {
            let work = Employment {
                employer: owner,
                pre_hire_group: None,
            };
            firm.table_mut().intermediation.employment.insert(row, work);
        }
        levy_surplus(firm.ctx_mut());
        assert_eq!(levy_of(&firm), if employed { 0 } else { 20 });
    }
}

#[test]
fn creditors_come_before_the_levy() {
    let treasury = Account::BankReserve(0);
    let firm = Firm::trading().partner(350, 100, 0, 350);
    let mut firm = levied(firm.owes(DebtKind::Tax, treasury, 100));
    firm.table_mut().intermediation.debts[0].accrual_turn = OPENING - 1;
    finish_turn(firm.ctx_mut()).unwrap();
    assert!(firm.table().intermediation.debts.is_empty());
    assert_eq!((levy_of(&firm), firm.cash(0)), (0, 250));
}

#[test]
fn the_levy_is_in_the_weeks_statistics() {
    let mut firm = levied(Firm::trading().partner(500, 100, 100, 400));
    let wages = |firm: &Firm| {
        let rows = &firm.world().stats_series.boundary.current.rows;
        let own = rows
            .iter()
            .filter(|(key, _)| key.1 == BoundaryLine::PrivateWages as u8);
        own.map(|(_, totals)| totals.local).sum::<i128>()
    };
    let before = wages(&firm);
    finish_turn(firm.ctx_mut()).unwrap();
    assert_eq!(levy_of(&firm), 10);
    assert_eq!(wages(&firm) - before, 10);
}
