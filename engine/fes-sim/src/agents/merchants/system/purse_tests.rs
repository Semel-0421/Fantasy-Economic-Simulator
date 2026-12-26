//! The detached job books a movement between a company and its member as the world does.
use super::carriage_delivery_tests::{carrier_fault_rig, run_carriage};
use super::*;
use crate::agents::intermediation::partnership::purse::{
    move_coins, MemberPurse, Purpose, WorldPurse,
};
use crate::agents::intermediation::partnership::{
    Liability, PartnershipBook, Stake, StakeForm, WorkingAccount,
};
use crate::agents::ContractTable;
use crate::stats::{Account, Record, TransferKind};
use crate::WorldState;

fn open_account(world: &mut WorldState, nodes: &NodeTable, company: i32, row: usize) {
    let agents = world.get_mut::<AgentTable>();
    agents.group[row] = company;
    let currency = nodes.continent[agents.home[row] as usize];
    let book = &mut world.get_mut::<ContractTable>().partnership;
    book.forms.insert(company, StakeForm::Closed);
    let account = WorkingAccount {
        company,
        capital: 0,
        own: 0,
        held: 0,
        lost: 0,
        share: 500,
        currency,
        since: 0,
        stalled: 0,
        idle: 0,
    };
    book.accounts.insert(row as i32, account);
    let stake = Stake {
        company,
        stake: 100,
        base: 100,
        owed: 0,
        currency,
        liability: Liability::Unlimited,
    };
    book.stakes.insert(row as i32, stake);
}

/// The rig's merchant with an account in a new trading company beside it.
fn member(coins: i64, company_coins: i64) -> (Rig, i32) {
    let mut rig = Rig::new();
    let row = rig.group;
    let ctx = rig.sim.context_mut();
    let home = ctx.world.get::<AgentTable>().home[row];
    let kind = crate::agents::groups::KIND_TRADING_COMPANY;
    let groups = ctx.world.get_mut::<GroupTable>();
    let company = groups.add(kind, home, -1, company_coins, false);
    ctx.world.get_mut::<AgentTable>().cash[row] = coins;
    open_account(&mut ctx.world, ctx.services.get(), company, row);
    ctx.world.journal.clear();
    (rig, company)
}

fn script(purse: &mut impl MemberPurse, company: i32, row: i32) -> Vec<i64> {
    let steps = [
        (90, Purpose::Capital),
        (30, Purpose::CapitalReturn),
        (25, Purpose::Unshared),
        (40, Purpose::HeldPaid),
        (15, Purpose::ProfitShare),
        (35, Purpose::Payout),
        (12, Purpose::OwnCalled),
        (8, Purpose::CargoProtection),
        (5, Purpose::Levy),
        // More than the row has.
        (10_000, Purpose::CapitalReturn),
    ];
    let steps = steps.into_iter();
    steps
        .map(|(coins, purpose)| move_coins(purse, company, row, coins, purpose))
        .collect()
}

type Outcome = (Vec<i64>, PartnershipBook, Vec<Record>, (i64, i64));

fn after(rig: &Rig, company: i32, moved: Vec<i64>) -> Outcome {
    let world = rig.sim.world();
    let coins = (
        world.get::<AgentTable>().cash[rig.group],
        world.get::<GroupTable>().cash[company as usize],
    );
    let book = world.get::<ContractTable>().partnership.clone();
    (moved, book, world.journal.records().to_vec(), coins)
}

#[test]
fn the_job_and_the_world_book_the_same() {
    let (mut rig, company) = member(50, 200);
    let moved = rig.with_job(CART, None, false, |job, row| {
        script(job, company, row as i32)
    });
    let in_job = after(&rig, company, moved);

    let (mut rig, company) = member(50, 200);
    let row = rig.group as i32;
    let world = &mut rig.sim.context_mut().world;
    let moved = script(&mut WorldPurse { world }, company, row);
    assert_eq!(in_job, after(&rig, company, moved));
}

#[test]
fn an_outlay_on_the_road_is_company_capital() {
    let (mut rig, company) = member(10, 200);
    rig.with_job(CART, None, false, |job, row| {
        let node = job.s.node[row];
        let kind = TransferKind::RouteFee;
        job.pay_employer_operating_cost(row, node, 30, kind, (company, &[]));
        assert_eq!(
            (job.s.cash[row], job.s.group_cash[company as usize]),
            (0, 180)
        );
    });
    let book = &rig.sim.world().get::<ContractTable>().partnership;
    assert_eq!(book.accounts[&(rig.group as i32)].capital, 20);
}

/// Freight is held for the row; damages, penalties and outlays are its capital.
#[test]
fn a_contract_is_booked_to_the_row_that_carried_it() {
    let (mut rig, id, _, _) = carrier_fault_rig(0, 4);
    let row = rig.group;
    let ctx = rig.sim.context_mut();
    let terms = &ctx.world.get::<ContractTable>().intermediation.carriage[&id];
    let Account::Group(carrier) = terms.carrier else {
        unreachable!()
    };
    open_account(&mut ctx.world, ctx.services.get(), carrier, row);
    ctx.world.journal.clear();
    for turn in 0..=4 {
        run_carriage(&mut rig, turn);
    }
    let world = rig.sim.world();
    let company = Account::Group(carrier);
    let paid = |payer, payee: Option<Account>, kind| -> i64 {
        let records = world.journal.records().iter();
        records
            .filter(|record| record.kind == kind && record.payer == payer)
            .filter(|record| payee.is_none_or(|payee| record.payee == payee))
            .map(|record| record.amount)
            .sum()
    };
    let member = Account::Merchant(row as i32);
    let funding = TransferKind::InternalFunding;
    let funded = paid(company, Some(member), funding) - paid(member, Some(company), funding);
    let liability = paid(company, None, TransferKind::CarriageDamages)
        + paid(company, None, TransferKind::DelayPenalty);
    assert_eq!(liability, 106);
    let account = &world.get::<ContractTable>().partnership.accounts[&(row as i32)];
    assert_eq!((account.capital, account.held), (funded + liability, 50));
}
