use super::super::purse::tagged_debt_paid;
use super::super::rig::{Firm, OPENING};
use super::super::{CapitalDebt, StakeForm};
use super::*;
use crate::agents::groups::KIND_TRADING_COMPANY;
use crate::agents::intermediation::DebtKind;
use crate::agents::merchants::exits::own_debts::collect_own_debts;
use crate::agents::{AgentTable, BankState, GroupTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::CurrencyState;
use crate::stats::TransferKind;
use fes_core::DetRandom;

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
fn rounding_leaves_at_most_one_coin_distributable() {
    let mut firm = Firm::trading()
        .partner(100, 3, 100, 0)
        .partner(95, 10, 95, 0)
        .partner(98, 9, 98, 0)
        .company_coins(7);
    let paid = paid_out(&mut firm);
    let (company, surplus) = (firm.company, firm.figures().gain(&firm.stakes()));
    let left = Desk::open(firm.ctx_mut(), |desk| {
        Distributable::of(desk, company).after(0)
    });
    assert_eq!(paid + firm.company_cash(), 7);
    assert!(paid > 0 && surplus > 0);
    assert!((0..=1).contains(&left), "{left}");
}

/// Group 5902 of the full start in week 13: two equal partners, one without a coin.
#[test]
fn equal_stakes_draw_equally_while_one_lacks_working_cash() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .partner(27_230, 100, 27_230, 0)
        .company_coins(13_461);
    let database = &mut firm.ctx_mut().services.database;
    std::sync::Arc::make_mut(database).config.merchant_upkeep = [500; 5];
    let total = firm.total_coins();
    pay_out(firm.ctx_mut());
    assert_eq!((firm.account(0).own, firm.account(1).own), (3462, 3461));
    // What the first still lacks to 10,000 stays with the company.
    assert_eq!((firm.company_cash(), firm.cash(0)), (10_000 - 3462, 3462));
    assert_eq!(firm.total_coins(), total);
    let records = firm.world().journal.records().iter();
    let payouts = records.filter(|record| record.kind == TransferKind::PartnerDistribution);
    assert_eq!(payouts.count(), 2);
}

#[test]
fn every_payout_is_the_stakes_part_of_what_is_paid() {
    let mut firm = (0..4).fold(Firm::trading(), |firm, _| firm.partner(0, 1, 0, 0));
    let (rows, company) = (firm.rows.clone(), firm.company as usize);
    let mut rng = DetRandom::new(5902);
    let mut draw = |below| i64::from(rng.next_int(below));
    let mut paid_cases = 0;
    for _ in 0..300 {
        let stakes: Vec<_> = rows.iter().map(|_| 1 + draw(50)).collect();
        let total = draw(600);
        firm.world_mut().get_mut::<GroupTable>().cash[company] = total;
        for (at, &row) in rows.iter().enumerate() {
            let coins = draw(150);
            firm.world_mut().get_mut::<AgentTable>().cash[row as usize] = coins;
            set(&mut firm, at, |account| {
                (account.capital, account.own, account.lost) = (coins, 0, 0);
            });
            let stake = firm.table_mut().partnership.stakes.get_mut(&row).unwrap();
            (stake.stake, stake.base) = (stakes[at], stakes[at]);
        }
        pay_out(firm.ctx_mut());
        let parts: Vec<_> = (0..rows.len()).map(|at| firm.account(at).own).collect();
        let (paid, all) = (parts.iter().sum::<i64>(), stakes.iter().sum::<i64>());
        assert_eq!(paid + firm.company_cash(), total);
        for (part, stake) in parts.iter().zip(&stakes) {
            assert!(
                (part * all - stake * paid).abs() < all,
                "{parts:?} by {stakes:?}"
            );
        }
        paid_cases += i32::from(paid > 0);
    }
    assert!(paid_cases > 50, "{paid_cases}");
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
    firm.deposit(80);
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

#[test]
fn a_settlement_across_currencies_conserves_both() {
    let (mut firm, currencies) = Firm::abroad(200, 300, 100);
    let before = firm.by_currency(currencies);
    settle_members(firm.ctx_mut());
    assert_eq!(firm.by_currency(currencies), before);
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
    let (mut firm, currencies) = Firm::abroad(100, 300, 100);
    let before = firm.by_currency(currencies);
    let gain = firm.figures().gain(&firm.stakes());
    let paid = paid_out(&mut firm);
    assert_eq!(firm.by_currency(currencies), before);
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
    let (mut firm, _) = Firm::abroad(200, 300, 100);
    let reserves = firm.world_mut().get_mut::<BankState>();
    reserves.international_reserve.fill(0);
    opening(&mut firm);
    let account = firm.account(0);
    assert_eq!((account.capital, account.own), (150, 50));
    assert_eq!((firm.cash(0), firm.company_cash()), (200, 400));
}

fn fill_reserves(firm: &mut Firm, coins: i64) {
    let world = firm.world_mut();
    let reserves = world.get_mut::<BankState>();
    reserves.international_reserve.fill(coins);
    // The budget of the week was counted from the old reserve.
    world.exchange_budget = None;
}

#[test]
fn what_the_exchange_leaves_unpaid_stays_owed_to_its_partner() {
    let (firm, currencies) = Firm::abroad(100, 300, 100);
    let mut firm = firm.partner(100, 100, 100, 0);
    fill_reserves(&mut firm, 0);
    let gain = firm.figures().gain(&firm.stakes());
    let home = gain / 4;
    for _ in 0..3 {
        pay_out(firm.ctx_mut());
        assert_eq!((firm.account(0).own, firm.account(1).own), (0, home));
    }
    // New profit is shared by the stakes, and the old share waits beside it.
    let coins = firm.company_cash() + 40;
    firm = firm.company_coins(coins);
    pay_out(firm.ctx_mut());
    assert_eq!((firm.account(0).own, firm.account(1).own), (0, home + 10));

    fill_reserves(&mut firm, 1000);
    let before = firm.by_currency(currencies);
    let coins = firm.company_cash();
    pay_out(firm.ctx_mut());
    assert_eq!(firm.by_currency(currencies), before);
    assert_eq!(firm.account(1).own, home + 10);
    assert_eq!(coins - firm.company_cash(), gain - home + 30);
    assert_eq!(
        (firm.figures().gain(&firm.stakes()), firm.stake(0).owed),
        (0, 0)
    );
}

/// The part of a leaver holds what it is owed, and lost capital is earned back before it is paid.
#[test]
fn an_owed_share_belongs_to_its_partner_and_waits_for_the_capital() {
    let (firm, _) = Firm::abroad(100, 300, 100);
    let mut firm = firm.partner(100, 100, 100, 0);
    fill_reserves(&mut firm, 0);
    pay_out(firm.ctx_mut());
    let owed = firm.stake(0).owed;
    assert!(owed > 0);
    let parts = |firm: &Firm| firm.figures().parts(&firm.stakes());
    assert_eq!(parts(&firm), [300 + owed, 100]);

    fill_reserves(&mut firm, 1000);
    let coins = firm.company_cash();
    firm = firm.company_coins(coins - owed - 40);
    assert_eq!(parts(&firm)[1], 100 - (owed + 40) / 4);
    assert_eq!(paid_out(&mut firm), 0);
    assert_eq!(firm.stake(0).owed, owed);
}

/// A 100, K 50, X 0 and 20 coins: K* is 0 and must stay 0 while the row earns back 40.
fn assert_no_hole_is_marked(firm: &mut Firm) {
    pay_out(firm.ctx_mut());
    assert_eq!((firm.cash(0), firm.account(0).own), (20, 50));
    assert_eq!((firm.account(0).lost, own_left(firm, 0)), (0, 0));
    let row = firm.rows[0] as usize;
    firm.world_mut().get_mut::<AgentTable>().cash[row] += 40;
    assert_eq!(own_left(firm, 0), 0);
}

#[test]
fn an_owed_share_without_coins_to_pay_it_marks_no_hole() {
    let mut firm = Firm::trading().partner(20, 100, 100, 50);
    let row = firm.rows[0];
    let stake = firm.table_mut().partnership.stakes.get_mut(&row);
    stake.unwrap().owed = 30;
    assert_no_hole_is_marked(&mut firm);
    assert_eq!(firm.stake(0).owed, 30);
}

#[test]
fn a_profit_the_exchange_cannot_change_marks_no_hole() {
    let (mut firm, _) = Firm::abroad(20, 100, 100);
    set(&mut firm, 0, |account| account.own = 50);
    fill_reserves(&mut firm, 0);
    assert_no_hole_is_marked(&mut firm);
    assert!(firm.stake(0).owed > 0);
}

#[test]
fn a_capital_debt_without_coins_to_pay_it_marks_no_hole() {
    let (mut firm, _) = owed_abroad();
    let row = firm.rows[0] as usize;
    firm.world_mut().get_mut::<AgentTable>().cash[row] = 20;
    set(&mut firm, 0, |account| {
        (account.capital, account.own) = (100, 50);
    });
    fill_reserves(&mut firm, 0);
    assert_no_hole_is_marked(&mut firm);
    assert_eq!(firm.table().partnership.capital_debts[0].outstanding, 40);
}

/// What waits for a partner fills its working cash: the company keeps the larger of the two back
/// from the others' profit, not their sum.
#[test]
fn an_owed_share_and_the_working_cash_it_fills_are_reserved_once() {
    let company = |coins: &dyn Fn(i64) -> i64| {
        let (firm, [home, abroad]) = Firm::abroad(0, 100, 0);
        let mut firm = firm.partner(500, 100, 500, 0);
        fill_reserves(&mut firm, 0);
        let row = firm.rows[0];
        let stake = firm.table_mut().partnership.stakes.get_mut(&row);
        stake.unwrap().owed = 30;
        let wanted = working_cash(firm.world(), firm.config(), row);
        let rates = firm.world().get::<CurrencyState>();
        let lack = rates.convert(wanted, abroad, home);
        let coins = coins(lack);
        (firm.company_coins(coins), coins, lack)
    };
    let cases: [&dyn Fn(i64) -> i64; 3] = [&|lack| lack + 20, &|lack| lack + 35, &|lack| 3 * lack];
    for coins in cases {
        let (mut firm, coins, lack) = company(coins);
        assert!(lack > 40, "{lack}");
        let surplus = firm.figures().gain(&firm.stakes());
        pay_out(firm.ctx_mut());
        let (paid, owed) = (firm.account(1).own, firm.stake(0).owed);
        assert!(paid > 0 && 2 * paid < surplus - 1, "{paid} of {surplus}");
        let kept = firm.company_cash();
        assert_eq!(kept + paid, coins);
        let reserve = lack.max(owed);
        assert!((0..=1).contains(&(kept - reserve)), "{kept} for {reserve}");
    }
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

/// A partner at home, a former one abroad that works for another company, and 40 owed to it.
fn owed_abroad() -> (Firm, [usize; 2]) {
    let (firm, pair) = Firm::abroad(0, 0, 0);
    let mut firm = firm.partner(100, 500, 100, 0);
    let former = firm.rows[0];
    let node = firm.world().get::<AgentTable>().home[former as usize];
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let other = groups.add(KIND_TRADING_COMPANY, node, -1, 0, false);
    firm.world_mut().get_mut::<AgentTable>().group[former as usize] = other;
    set(&mut firm, 0, |account| account.company = other);
    let debt = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: Account::Merchant(former),
        currency: firm.currency(),
        made: OPENING - 13,
        outstanding: 40,
        taken_over: None,
        before_successor: false,
    };
    let book = &mut firm.table_mut().partnership;
    book.stakes.remove(&former);
    book.forms.insert(other, StakeForm::Closed);
    book.capital_debts.push(debt);
    (firm, pair)
}

#[test]
fn a_former_partner_abroad_is_paid_in_its_own_coins() {
    let (mut firm, pair) = owed_abroad();
    let total = firm.by_currency(pair);
    pay_out(firm.ctx_mut());
    assert_eq!((firm.cash(0), firm.account(0).own), (80, 80));
    assert_eq!(firm.by_currency(pair), total);
    assert!(firm.table().partnership.capital_debts.is_empty());
}

#[test]
fn a_debt_to_a_former_partner_abroad_waits_for_the_exchange() {
    let (mut firm, pair) = owed_abroad();
    let reserves = &mut firm
        .world_mut()
        .get_mut::<BankState>()
        .international_reserve;
    reserves[pair[1]] = 30;
    let total = firm.by_currency(pair);
    pay_out(firm.ctx_mut());
    assert_eq!((firm.cash(0), firm.account(0).own), (30, 30));
    assert_eq!(firm.table().partnership.capital_debts[0].outstanding, 25);
    assert_eq!(firm.by_currency(pair), total);
}

/// A row that took the debt over pays it the same way.
#[test]
fn a_row_pays_a_former_partner_abroad_in_its_own_coins() {
    let (mut firm, pair) = owed_abroad();
    let debtor = firm.next_row();
    firm.table_mut().partnership.capital_debts[0].debtor = Account::Merchant(debtor);
    let home = firm.home;
    let agents = firm.world_mut().get_mut::<AgentTable>();
    agents.home[debtor as usize] = home;
    agents.destination[debtor as usize] = -1;
    agents.cash[debtor as usize] = 100;
    let total = firm.by_currency(pair).1;
    let ctx = firm.ctx_mut();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    collect_own_debts(ctx, &mut budget);
    budget.put_back(&mut ctx.world);
    assert_eq!((firm.cash(0), firm.account(0).own), (80, 80));
    assert_eq!(firm.by_currency(pair).1, total);
    let left = firm.world().get::<AgentTable>().cash[debtor as usize];
    assert!((50..=60).contains(&left), "40 and the fee: {left}");
}
