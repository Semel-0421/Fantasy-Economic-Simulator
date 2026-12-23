use super::super::purse::tagged_debt_paid;
use super::super::rig::{Firm, OPENING};
use super::super::CapitalDebt;
use super::*;
use crate::agents::intermediation::DebtKind;
use crate::agents::{AgentTable, BankState};
use crate::economy::CurrencyState;
use fes_core::Fx;

/// Settles, then pays out. Returns the coins the partners got for good.
fn opening(firm: &mut Firm) -> i64 {
    settle_members(firm.ctx_mut());
    paid_out(firm)
}

fn paid_out(firm: &mut Firm) -> i64 {
    let own = |firm: &Firm| -> i64 {
        let rows = 0..firm.rows.len();
        rows.map(|row| firm.account(row).own).sum()
    };
    let before = own(firm);
    pay_out(firm.ctx_mut());
    own(firm) - before
}

fn set(firm: &mut Firm, row: usize, change: impl FnOnce(&mut WorkingAccount)) {
    let row = firm.rows[row];
    let book = &mut firm.table_mut().partnership;
    change(book.accounts.get_mut(&row).unwrap());
}

fn own_left(firm: &Firm, row: usize) -> i64 {
    let (account, assets) = (firm.account(row), &firm.assets(row));
    RowFigures { account, assets }.own_left()
}

fn deposit(firm: &mut Firm, coins: i64) {
    let (company, buyer) = (firm.company, firm.next_row());
    let home = firm.world().get::<AgentTable>().home[firm.rows[0] as usize];
    let table = firm.table_mut();
    table.seller.push(company);
    table.buyer.push(!buyer);
    table.from_node.push(home);
    table.to_node.push(home);
    table.prepaid.push(coins);
}

#[test]
fn example_1_profit_for_work_and_for_the_stake() {
    let mut firm = Firm::trading()
        .partner(180, 300, 100, 0)
        .partner(100, 100, 100, 0)
        .company_coins(200);
    let total = firm.total_coins();
    opening(&mut firm);
    let row = |at| (firm.cash(at), firm.account(at).own);
    assert_eq!(
        (firm.company_cash(), row(0), row(1)),
        (240, (130, 70), (110, 10))
    );
    assert_eq!(firm.total_coins(), total);
}

#[test]
fn example_2_a_loss_is_earned_back_first() {
    let mut firm = Firm::trading().partner(100, 300, 150, 0).company_coins(150);
    assert_eq!(opening(&mut firm), 0);
    let row = firm.rows[0] as usize;
    firm.world_mut().get_mut::<AgentTable>().cash[row] += 90;
    opening(&mut firm);
    let end = (firm.company_cash(), firm.cash(0), firm.account(0).own);
    assert_eq!(end, (220, 120, 40));
}

#[test]
fn example_3_top_up_and_sale_share_only_the_profit() {
    let mut firm = Firm::trading().partner(210, 100, 190, 0);
    settle_members(firm.ctx_mut());
    let account = firm.account(0);
    assert_eq!((account.own, account.capital, firm.cash(0)), (10, 90, 100));
}

#[test]
fn example_5_an_unpaid_cost_is_no_profit() {
    let home = Firm::trading().partner(0, 0, 0, 0);
    let home = home.world().get::<AgentTable>().home[home.rows[0] as usize];
    let mut firm = Firm::trading().partner(160, 100, 100, 0).owes(
        DebtKind::EmployerUpkeep,
        Account::Households(home),
        30,
    );
    let row = firm.rows[0];
    firm.table_mut().intermediation.debts[0].row = Some(row);
    settle_members(firm.ctx_mut());
    let account = firm.account(0);
    assert_eq!((account.own, account.capital, firm.cash(0)), (15, 55, 100));
    let debt = firm.table_mut().intermediation.debts.remove(0);
    tagged_debt_paid(firm.world_mut(), &debt, 30);
    let debts = firm.assets(0).tagged_debts;
    assert_eq!((firm.account(0).capital, debts), (85, 0));
}

#[test]
fn example_9_open_f_is_settled_after_the_call() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    set(&mut firm, 0, |account| account.held = 60);
    settle_members(firm.ctx_mut());
    let account = firm.account(0);
    let equity = firm.figures().equity();
    assert_eq!((account.own, account.held, equity), (30, 30, -30));
}

#[test]
fn nothing_payable_is_left_by_rounding() {
    let mut firm = Firm::trading()
        .partner(100, 3, 100, 0)
        .partner(95, 10, 95, 0)
        .partner(98, 9, 98, 0)
        .company_coins(7);
    assert!(paid_out(&mut firm) > 0);
    let (company, surplus) = (firm.company, firm.figures().gain(&firm.stakes()));
    let coins = Desk::open(firm.ctx_mut(), |desk| Distributable::of(desk, company));
    assert!(surplus > 0);
    assert_eq!(largest_payout(|payout| coins.after(payout), surplus), 0);
}

#[test]
fn example_7_a_carrier_is_paid_from_its_freight() {
    let mut firm = Firm::carrier().partner(100, 300, 230, 0).company_coins(370);
    set(&mut firm, 0, |account| account.held = 300);
    opening(&mut firm);
    let account = firm.account(0);
    let end = (
        firm.company_cash(),
        firm.cash(0),
        account.capital,
        account.held,
    );
    assert_eq!(end, (300, 170, 0, 0));
}

#[test]
fn example_13_a_payout_does_not_fill_the_hole_twice() {
    let mut firm = Firm::trading()
        .partner(100, 300, 150, 0)
        .partner(100, 300, 100, 0)
        .company_coins(500);
    paid_out(&mut firm);
    let state = (firm.account(0).lost, own_left(&firm, 0));
    assert_eq!((state, firm.figures().equity()), ((50, 50), 600));
    let paid = opening(&mut firm);
    assert_eq!((firm.cash(0), own_left(&firm, 0)), (100, 50));
    assert_eq!((firm.figures().equity(), paid), (600, 0));
}

#[test]
fn a_deposit_is_never_paid_out() {
    let mut firm = Firm::trading().partner(100, 20, 100, 0).company_coins(80);
    deposit(&mut firm, 80);
    assert_eq!(firm.figures().gain(&firm.stakes()), 80);
    let coins = company_coins(firm.world(), &firm.ctx().services, firm.company);
    assert_eq!((coins.free, coins.payable), (80, 0));
    assert_eq!(paid_out(&mut firm), 0);
}

#[test]
fn open_f_comes_before_profit() {
    let mut firm = Firm::trading().partner(100, 10, 100, 50).company_coins(20);
    set(&mut firm, 0, |account| account.held = 50);
    let paid = paid_out(&mut firm);
    assert_eq!((firm.account(0).held, paid, firm.cash(0)), (30, 0, 120));
}

/// A company with 400 coins and a member abroad, where a coin of the company buys two.
fn abroad(coins: i64, s: i64, a: i64) -> (Firm, [usize; 2]) {
    let mut firm = Firm::trading().partner(coins, s, a, 0).company_coins(400);
    let (row, domestic) = (firm.rows[0], firm.currency());
    let nodes = firm.nodes();
    let node = (0..nodes.count())
        .find(|&node| nodes.continent[node] != domestic)
        .unwrap();
    let foreign = nodes.continent[node];
    let world = firm.world_mut();
    world
        .get_mut::<BankState>()
        .international_reserve
        .fill(1000);
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates.fill(Fx::ONE);
    rates[domestic as usize] = Fx::from_int(2);
    let agents = world.get_mut::<AgentTable>();
    agents.home[row as usize] = node as i32;
    agents.node[row as usize] = node as i32;
    set(&mut firm, 0, |account| account.currency = foreign);
    (firm, [domestic as usize, foreign as usize])
}

/// The company's coins and the row's, each with the reserve of its currency.
fn by_currency(firm: &Firm, [domestic, foreign]: [usize; 2]) -> (i64, i64) {
    let reserve = &firm.world().get::<BankState>().international_reserve;
    let home = firm.company_cash() + reserve[domestic];
    (home, firm.cash(0) + reserve[foreign])
}

#[test]
fn a_settlement_across_currencies_conserves_both() {
    let (mut firm, currencies) = abroad(200, 300, 100);
    let before = by_currency(&firm, currencies);
    settle_members(firm.ctx_mut());
    assert_eq!(by_currency(&firm, currencies), before);
    let rates = firm.world().get::<CurrencyState>();
    let convert = |coins| rates.convert(coins, currencies[1], currencies[0]);
    let returned = 100 - firm.account(0).capital;
    let gained = firm.company_cash() - 400;
    assert_eq!(firm.account(0).own, 50);
    assert_eq!(gained, convert(50) + convert(returned));
    assert!(returned > 0);
}

#[test]
fn a_profit_reaches_a_partner_abroad() {
    let (mut firm, currencies) = abroad(100, 300, 100);
    let before = by_currency(&firm, currencies);
    let gain = firm.figures().gain(&firm.stakes());
    let paid = paid_out(&mut firm);
    assert_eq!(by_currency(&firm, currencies), before);
    assert!(gain > 0);
    assert_eq!(firm.company_cash(), 400 - gain);
    // The partner bears the fee of its exchange.
    assert_eq!(firm.cash(0), 100 + paid);
    let rates = firm.world().get::<CurrencyState>();
    let gross = rates.convert(gain, currencies[0], currencies[1]);
    assert_eq!(paid, gross - firm.config().exchange_fee.mul_int(gross));
}

#[test]
fn without_an_exchange_the_companys_part_stays_as_its_capital() {
    let (mut firm, _) = abroad(200, 300, 100);
    let reserves = firm.world_mut().get_mut::<BankState>();
    reserves.international_reserve.fill(0);
    opening(&mut firm);
    let account = firm.account(0);
    assert_eq!((account.capital, account.own), (150, 50));
    assert_eq!((firm.cash(0), firm.company_cash()), (200, 400));
}

#[test]
fn an_idle_partner_draws_by_its_stake() {
    let mut firm = Firm::trading()
        .partner(100, 50, 100, 0)
        .partner(100, 50, 100, 0)
        .company_coins(60);
    set(&mut firm, 0, |account| account.idle = 20);
    pay_out(firm.ctx_mut());
    assert_eq!((firm.account(0).own, firm.account(1).own), (30, 30));
}

#[test]
fn every_stake_at_zero_shares_equally() {
    let mut firm = Firm::trading()
        .partner(100, 0, 100, 0)
        .partner(100, 0, 100, 0)
        .company_coins(10);
    pay_out(firm.ctx_mut());
    assert_eq!((firm.account(0).own, firm.account(1).own), (5, 5));
}

#[test]
fn capital_debts_are_paid_without_a_surplus() {
    let mut firm = Firm::trading().partner(100, 500, 100, 0).company_coins(40);
    let former = firm.next_row();
    let debt = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: Account::Merchant(former),
        currency: firm.currency(),
        made: OPENING - 13,
        outstanding: 100,
        taken_over: None,
        before_successor: false,
    };
    firm.table_mut().partnership.capital_debts.push(debt);
    let (equity, total) = (firm.figures().equity(), firm.total_coins());
    let had = firm.world().get::<AgentTable>().cash[former as usize];
    assert_eq!(paid_out(&mut firm), 0);
    let owed = firm.table().partnership.capital_debts[0].outstanding;
    assert_eq!((owed, firm.figures().equity()), (60, equity));
    let has = firm.world().get::<AgentTable>().cash[former as usize];
    assert_eq!((has - had, firm.total_coins()), (40, total));
}

#[test]
fn coins_plus_f_equal_a_plus_k_plus_d_after_a_profit() {
    for (coins, a, k, held, debt) in [
        (180, 100, 0, 0, 0),
        (160, 100, 0, 0, 30),
        (100, 230, 0, 300, 0),
        (500, 40, 210, 15, 7),
        (0, 0, 10, 61, 0),
    ] {
        let mut firm = Firm::trading().partner(coins, 100, a, k);
        let row = firm.rows[0];
        let bank = Account::BankReserve(0);
        firm = firm.owes(DebtKind::EmployerRouteFee, bank, debt);
        firm.table_mut().intermediation.debts[0].row = Some(row);
        set(&mut firm, 0, |account| account.held = held);
        settle_members(firm.ctx_mut());
        let account = firm.account(0);
        assert!(account.own > k);
        assert_eq!(
            firm.cash(0) + account.held,
            account.capital + account.own + debt
        );
    }
}
