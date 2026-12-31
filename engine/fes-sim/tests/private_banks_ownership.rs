//! Bank shares, dividends, control and recapitalisation (Plan 4a Task 10, rules O1–O9, B1, B2, N7,
//! N8; the first refusal of Task 10A, K4a).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_full_reserve, assert_shares_identity, player_at_branch};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use fes_sim::agents::bond_desk::offered;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::private_banks::deposits::{deposit, withdraw, CustodyTable};
use fes_sim::agents::private_banks::fund::{fund_holder, subscribe, units_held, FundTable};
use fes_sim::agents::private_banks::invest::{liquidity_floor, weekly_offer};
use fes_sim::agents::private_banks::lender::{lendable, LenderId};
use fes_sim::agents::private_banks::shares::{
    book_capital, controller_is_player, cost_of, fundamental_price, proceeds_of, share_price,
    BankShareTable, HOLDER_TREASURY,
};
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::private_banks::term::{mature, open_deposit, TermBuckets, TermDeposits};
use fes_sim::agents::private_banks::{BankPolicy, PrivateBanks};
use fes_sim::agents::share_capital::{IssueRight, ShareCapital, ShareChange, ShareCountChanged};
use fes_sim::agents::{AssetMarkets, BankState, PlayerState};
use fes_sim::commands::private_bank::{
    BuyBankShare, RedeemFundUnits, SellBankShare, SetBankPolicy,
};
use fes_sim::commands::securities::TakeUpRight;
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::Account;
use fes_sim::testing::run_alone;
use fes_sim::{Command, CommandResult, Simulation};
use std::sync::Arc;

/// A world whose banks rest for good once under their floor.
fn world() -> Simulation {
    build_sample(&["bank.resolution_weeks,1000", "bank.term_weeks,1,52,104"])
}

fn shares(sim: &Simulation) -> &BankShareTable {
    sim.world().get::<BankShareTable>()
}

fn held(sim: &Simulation, bank: i32, holder: i32) -> i64 {
    shares(sim).held(bank, holder)
}

fn outstanding(sim: &Simulation, bank: i32) -> i64 {
    sim.world().get::<PrivateBanks>().shares_outstanding[bank as usize]
}

fn households() -> i32 {
    households_holder(NATION as i32)
}

/// Moves `count` of the households' shares of `bank` to the player.
fn give_player(sim: &mut Simulation, bank: i32, count: i64) {
    let table = sim.context_mut().world.get_mut::<BankShareTable>();
    table.add(bank, households(), -count);
    table.add(bank, PLAYER_HOLDER, count);
}

fn start(sim: &Simulation, bank: i32) -> i64 {
    sim.world().get::<PrivateBanks>().start_capital[bank as usize]
}

fn book(sim: &Simulation, bank: i32) -> i64 {
    book_capital(sim.world(), refs(sim), bank)
}

/// The share-count events published since the last call.
fn changes(sim: &mut Simulation) -> Vec<ShareCountChanged> {
    let ctx = sim.context_mut();
    let before = ctx.events.turn_log().len();
    ctx.dispatch_events().expect("events");
    ctx.events.turn_log()[before..]
        .iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<ShareCountChanged>().copied())
        .collect()
}

fn kinds(events: &[ShareCountChanged]) -> Vec<u8> {
    events.iter().map(|e| e.change).collect()
}

fn idle_households(sim: &mut Simulation, extra: i64) {
    let config = Arc::clone(&sim.context().services.database);
    let keep = i64::from(config.config.bond_keep_weeks);
    let nodes = sim
        .world()
        .get::<fes_sim::agents::PurseState>()
        .nation_nodes[NATION]
        .clone();
    // The node whose households hold their own coins, not those of a core node they joined.
    let table = refs(sim).nodes;
    let own = |n: i32| !table.absorbed() || table.core[n as usize] == n;
    let first = *nodes.iter().find(|&&n| own(n)).expect("a node of its own");
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    let mut moved = 0;
    for &n in &nodes {
        let target = keep * cash.desired[n as usize] + if n == first { extra } else { 0 };
        let n = n as usize;
        moved += target - cash.cash[n];
        cash.cash[n] = target;
    }
    issue(sim, moved);
}

#[test]
fn book_capital_ignores_the_exchange_premium() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    let before = (
        book(&sim, trade),
        fundamental_price(sim.world(), refs(&sim), trade),
    );
    sim.context_mut().world.get_mut::<AssetMarkets>().premium[NATION] = 2 * Fx::ONE_RAW;
    assert_eq!(book(&sim, trade), before.0);
    assert_eq!(fundamental_price(sim.world(), refs(&sim), trade), before.1);
    assert_eq!(
        share_price(sim.world(), refs(&sim), trade),
        before.1 * Fx::from_int(2)
    );
}

#[test]
fn player_controls_the_trade_bank_with_more_than_half() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 5_000);
    assert!(!controller_is_player(sim.world(), trade));
    give_player(&mut sim, trade, 1);
    assert!(controller_is_player(sim.world(), trade));
}

#[test]
fn player_cannot_hold_more_than_half_of_the_postal_shares() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    assert_eq!(held(&sim, postal, HOLDER_TREASURY), 5_000);
    assert_eq!(held(&sim, postal, households()), 5_000);
    give_player(&mut sim, postal, 4_999);
    player_at_branch(&mut sim, NATION);
    give_coins(&mut sim, 1_000_000);
    let two = BuyBankShare {
        bank: postal,
        count: 2,
    };
    assert!(two.validate(sim.context()).reject().is_some());
    let one = BuyBankShare {
        bank: postal,
        count: 1,
    };
    assert_eq!(one.validate(sim.context()), CommandResult::Ok);
    one.apply(sim.context_mut());
    assert_eq!(held(&sim, postal, PLAYER_HOLDER), 5_000);
    assert!(!controller_is_player(sim.world(), postal));
    assert_conserved(&sim, "after the purchase");
    assert_shares_identity(&sim, "after the purchase");
}

/// Gives the player an open right of `count` shares of `bank` at its price.
fn open_right(sim: &mut Simulation, bank: i32, count: i64) {
    let price = fundamental_price(sim.world(), refs(sim), bank);
    let turn = sim.context().clock().turn;
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .rights
        .push(IssueRight {
            issuer_kind: 0,
            issuer: bank,
            count,
            price,
            lapses_turn: turn + 1,
        });
}

#[test]
fn a_fund_that_took_a_lapsed_right_offers_what_is_left() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    fill_funds(&mut sim, 1_000_000);
    open_right(&mut sim, trade, 140);
    let lapses = sim.turn() + 1;
    common::metals::set_turn(&mut sim, lapses);
    run_alone(&mut PrivateBankSystem, sim.context_mut()).unwrap();
    let in_funds = banks(&sim).map(|b| held(&sim, trade, fund_holder(b)));
    assert_eq!(in_funds.iter().sum::<i64>(), 140);
    let funds = sim.world().get::<FundTable>();
    let coins: i64 = banks(&sim).map(|b| funds.coins[b as usize]).iter().sum();
    let mut offers = sim.context().services.get::<BondOffers>().clone();
    assert_eq!(offers.turn, lapses);
    offers.groups.fill(0);
    offers.nobles.fill(0);
    let n = NATION as i32;
    let left = with(&mut sim, |w, c| offered(&mut offers, w, c, lapses, n, !n));
    assert_eq!(left, coins);
}

#[test]
fn right_never_lifts_the_player_over_half_of_the_postal_bank() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    give_player(&mut sim, postal, 4_900);
    open_right(&mut sim, postal, 1_000);
    give_coins(&mut sim, 1_000_000);
    let take = TakeUpRight {
        issuer_kind: 0,
        issuer: postal,
        count: 1_000,
    };
    assert_eq!(take.validate(sim.context()), CommandResult::Ok);
    take.apply(sim.context_mut());
    assert_eq!(held(&sim, postal, PLAYER_HOLDER), 5_100);
    assert_eq!(outstanding(&sim, postal), 10_200);
    assert!(
        take.validate(sim.context()).reject().is_some(),
        "half is reached"
    );
    assert_conserved(&sim, "after the take-up");
    assert_shares_identity(&sim, "after the take-up");
}

#[test]
fn policy_outside_bounds_is_refused() {
    let mut sim = world();
    let [postal, trade] = banks(&sim);
    let fair = BankPolicy {
        term_margin_permille: 300,
        loan_rate_offset_permille: -200,
        dividend_permille: 1000,
        invest_share_permille: 100,
    };
    let set = |bank, policy| SetBankPolicy { bank, policy };
    assert!(
        set(trade, fair).validate(sim.context()).reject().is_some(),
        "no control"
    );
    give_player(&mut sim, trade, 6_000);
    for bad in [
        BankPolicy {
            term_margin_permille: 501,
            ..fair
        },
        BankPolicy {
            loan_rate_offset_permille: 201,
            ..fair
        },
        BankPolicy {
            dividend_permille: -1,
            ..fair
        },
        BankPolicy {
            invest_share_permille: 101,
            ..fair
        },
    ] {
        assert!(
            set(trade, bad).validate(sim.context()).reject().is_some(),
            "{bad:?}"
        );
    }
    assert_eq!(set(trade, fair).validate(sim.context()), CommandResult::Ok);
    set(trade, fair).apply(sim.context_mut());
    let config = &sim.context().services.database.config;
    let policy = fes_sim::agents::private_banks::shares::policy(sim.world(), config, trade);
    assert_eq!(policy, fair);
    give_player(&mut sim, postal, 5_000);
    assert!(
        set(postal, fair).validate(sim.context()).reject().is_some(),
        "postal"
    );
}

#[test]
fn sale_is_filled_only_by_households_idle_money() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_000);
    player_at_branch(&mut sim, NATION);
    idle_households(&mut sim, 0);
    let sale = SellBankShare {
        bank: trade,
        count: 1_000,
    };
    assert!(
        sale.validate(sim.context()).reject().is_some(),
        "no idle money"
    );
    let price = share_price(sim.world(), refs(&sim), trade);
    // Ten shares' worth of idle money, before the share of it the households offer.
    let share = sim.context().services.database.config.bond_buy_share;
    let extra = (Fx::from_int(cost_of(price, 10)) / share).mul_int(1) + 2;
    idle_households(&mut sim, extra);
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
    let coins = sim.world().get::<PlayerState>().coins[continent(&sim)];
    sale.apply(sim.context_mut());
    let sold = 1_000 - held(&sim, trade, PLAYER_HOLDER);
    assert_eq!(sold, 10);
    let paid = sim.world().get::<PlayerState>().coins[continent(&sim)] - coins;
    assert_eq!(paid, proceeds_of(price, sold));
    // A paid issue of the bank is taken by the funds, not the households.
    let before = held(&sim, trade, households());
    fill_funds(&mut sim, 1_000_000);
    let placed = desk(&mut sim, |d| d.issue_shares(trade, 100, price));
    assert_eq!(placed, 100 - right_of(&sim, trade));
    assert_eq!(held(&sim, trade, households()), before);
    let funds: i64 = banks(&sim)
        .iter()
        .map(|&b| held(&sim, trade, fund_holder(b)))
        .sum();
    assert_eq!(funds, 100 - right_of(&sim, trade));
    assert_conserved(&sim, "after the sale");
    assert_shares_identity(&sim, "after the sale");
}

#[test]
fn one_share_sells_at_a_fractional_price() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 10);
    player_at_branch(&mut sim, NATION);
    sim.context_mut().world.get_mut::<AssetMarkets>().premium[NATION] = Fx::ONE_RAW + 19_661;
    let price = share_price(sim.world(), refs(&sim), trade);
    assert_ne!(price.raw() & (Fx::ONE_RAW - 1), 0, "a fractional price");
    let share = sim.context().services.database.config.bond_buy_share;
    let extra = (Fx::from_int(cost_of(price, 10)) / share).mul_int(1) + 2;
    idle_households(&mut sim, extra);
    let sale = SellBankShare {
        bank: trade,
        count: 1,
    };
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
    sale.apply(sim.context_mut());
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 9);
    assert_conserved(&sim, "after the sale");
}

/// C6: a share sold for less than a coin is still a trade: its cost leaves the basis as a loss
/// and the licence clock starts.
#[test]
fn a_share_sold_below_a_coin_closes_its_basis() {
    use fes_sim::agents::securities::ShortLicences;
    use fes_sim::agents::share_income::{Holding, ShareIncome};
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1);
    player_at_branch(&mut sim, NATION);
    let income = sim.context_mut().world.get_mut::<ShareIncome>();
    income.opened(Holding::Bank(trade), 100);
    let fundamental = fundamental_price(sim.world(), refs(&sim), trade);
    let half = Fx::from_permille(500) / fundamental;
    let markets = sim.context_mut().world.get_mut::<AssetMarkets>();
    let m = markets.stock(markets.nation_continent[NATION]);
    markets.premium[m] = half.raw();
    let price = share_price(sim.world(), refs(&sim), trade);
    assert!(price.raw() > 0 && price < Fx::ONE, "a price below a coin");
    idle_households(&mut sim, 1_000);
    let c = continent(&sim);
    sim.context_mut()
        .world
        .get_mut::<ShortLicences>()
        .first_trade[c] = -1;
    let sale = SellBankShare {
        bank: trade,
        count: 1,
    };
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
    sale.apply(sim.context_mut());
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 0);
    let income = sim.world().get::<ShareIncome>();
    assert_eq!(income.year_income[NATION], -100, "the cost is a loss");
    let turn = sim.context().turn();
    assert_eq!(sim.world().get::<ShortLicences>().first_trade[c], turn);
    assert_conserved(&sim, "after the sale");
}

fn right_of(sim: &Simulation, bank: i32) -> i64 {
    let rights = &sim.world().get::<ShareCapital>().rights;
    rights
        .iter()
        .filter(|r| r.issuer_kind == 0 && r.issuer == bank)
        .map(|r| r.count)
        .sum()
}

/// Gives `bank` a quarter's profit of `profit`, its cash at `cash`.
fn profit(sim: &mut Simulation, bank: i32, cash: i64, profit: i64) {
    set_capital(sim, bank, cash);
    let book = book(sim, bank);
    sim.context_mut()
        .world
        .get_mut::<PrivateBanks>()
        .quarter_book[bank as usize] = book - profit;
}

#[test]
fn treasury_dividend_goes_to_the_purse() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    let cash = 4 * start(&sim, postal);
    profit(&mut sim, postal, cash, 100_000);
    let wallet = sim.world().get::<BankState>().reserve[NATION];
    let purse = sim.world().get::<Fiscal>().crown[NATION];
    desk(&mut sim, |d| d.pay_dividends());
    let dividend = 100_000 * 500 / 1000;
    let gained = sim.world().get::<Fiscal>().crown[NATION] - purse;
    assert_eq!(gained, dividend / 2);
    assert_eq!(sim.world().get::<BankState>().reserve[NATION], wallet);
    assert_conserved(&sim, "after the dividend");
    assert_shares_identity(&sim, "after the dividend");
}

#[test]
fn dividend_never_takes_cash_under_the_liquidity_floor() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    let floor = with(&mut sim, |w, c| liquidity_floor(w, c, trade));
    profit(&mut sim, trade, floor + 7, 1_000_000);
    desk(&mut sim, |d| d.pay_dividends());
    assert_eq!(cash(&sim, Account::Group(trade)), floor);
    assert_conserved(&sim, "after the dividend");
    assert_shares_identity(&sim, "after the dividend");
}

#[test]
fn bank_under_floor_stops_new_business_but_serves_customers() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    let purse = Account::Player(continent(&sim) as i32);
    give_coins(&mut sim, 3_000);
    with(&mut sim, |w, _| deposit(w, purse, postal, 1_000));
    with(&mut sim, |w, c| open_deposit(w, c, purse, postal, 1, 1_000));
    let fund = sim.world().get::<FundTable>().of_bank(postal).unwrap();
    let units = with(&mut sim, |w, _| subscribe(w, fund, purse, 1_000));
    set_capital(&mut sim, postal, 1);
    sim.step().expect("step");
    assert!(sim.world().get::<PrivateBanks>().weeks_under[postal as usize] > 0);
    let r = refs(&sim);
    assert_eq!(lendable(sim.world(), r, LenderId::bank(postal), None), 0);
    assert_eq!(with(&mut sim, |w, c| weekly_offer(w, c, postal)), 0);
    let coins = 10 * start(&sim, postal);
    set_capital(&mut sim, postal, coins);
    let r = refs(&sim);
    assert_eq!(
        lendable(sim.world(), r, LenderId::bank(postal), None),
        0,
        "resting"
    );
    // Customers are served: the deposit, the matured time deposit and the fund's units.
    let before = cash(&sim, purse);
    assert_eq!(
        with(&mut sim, |w, _| withdraw(w, purse, postal, 1_000)),
        1_000
    );
    let turn = turn(&sim);
    with(&mut sim, |w, _| mature(w, turn + 2));
    assert_eq!(cash(&sim, purse), before + 2_000);
    player_at_branch(&mut sim, NATION);
    fill_funds(&mut sim, 1_000_000);
    let back = RedeemFundUnits {
        bank: postal,
        units,
    };
    assert_eq!(back.validate(sim.context()), CommandResult::Ok);
    let before = cash(&sim, purse);
    back.apply(sim.context_mut());
    assert!(cash(&sim, purse) > before, "the fund paid out");
    assert_full_reserve(&sim, "a resting bank");
    assert_conserved(&sim, "a resting bank");
    assert_shares_identity(&sim, "a resting bank");
}

#[test]
fn recapitalisation_keeps_customer_accounts() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    let saver = savers(&mut sim, 1, 3_000)[0];
    with(&mut sim, |w, _| deposit(w, saver, trade, 1_000));
    with(&mut sim, |w, c| open_deposit(w, c, saver, trade, 52, 1_000));
    let fund = sim.world().get::<FundTable>().of_bank(trade).unwrap();
    let units = with(&mut sim, |w, _| subscribe(w, fund, saver, 1_000));
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let coins = start(&sim, trade) / 20;
    set_capital(&mut sim, trade, coins);
    let accounts = |sim: &Simulation| {
        let w = sim.world();
        let term = w
            .get::<TermDeposits>()
            .held(w.get::<TermBuckets>(), saver, trade);
        (
            w.get::<CustodyTable>().claim(saver, trade),
            term,
            units_held(w, fund, saver),
        )
    };
    let before = accounts(&sim);
    assert_eq!(before.2, units);
    desk(&mut sim, |d| d.recapitalise(trade));
    assert_eq!(accounts(&sim), before);
    assert!(outstanding(&sim, trade) > 10_000 / 10);
    assert!(
        book(&sim, trade) >= start(&sim, trade) - 100,
        "{}",
        book(&sim, trade)
    );
    assert_full_reserve(&sim, "after recapitalisation");
    assert_conserved(&sim, "after recapitalisation");
    assert_shares_identity(&sim, "after recapitalisation");
}

#[test]
fn postal_recapitalisation_is_paid_half_by_the_wallet() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    let coins = 10 * start(&sim, postal);
    fill_funds(&mut sim, coins);
    let start = start(&sim, postal);
    player_at_branch(&mut sim, NATION);
    common::banks::fund_national_bank(&mut sim, 10 * start);
    set_capital(&mut sim, postal, 0);
    let wallet = sim.world().get::<BankState>().reserve[NATION];
    desk(&mut sim, |d| d.recapitalise(postal));
    assert_eq!(outstanding(&sim, postal), 10_000);
    assert_eq!(held(&sim, postal, HOLDER_TREASURY), 5_000);
    assert_eq!(held(&sim, postal, households()), 0);
    let paid = wallet - sim.world().get::<BankState>().reserve[NATION];
    assert!((paid - start / 2).abs() <= 1, "{paid}");
    assert!((cash(&sim, Account::Group(postal)) - start).abs() <= 2);
    assert_conserved(&sim, "after recapitalisation");
    assert_shares_identity(&sim, "after recapitalisation");
}

#[test]
fn one_share_costs_about_a_ten_thousandth_of_the_capital() {
    let sim = world();
    for bank in banks(&sim) {
        let price = fundamental_price(sim.world(), refs(&sim), bank);
        let expected = Fx::from_ratio(start(&sim, bank), 10_000);
        assert_eq!(price, expected);
        assert_eq!(outstanding(&sim, bank), 10_000);
    }
}

#[test]
fn issue_dilutes_but_keeps_the_players_shares() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_200);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    desk(&mut sim, |d| d.issue_shares(trade, 2_000, price));
    assert_eq!(outstanding(&sim, trade), 11_760);
    assert_eq!(right_of(&sim, trade), 240);
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 1_200);
    for _ in 0..2 {
        sim.step().expect("step");
    }
    assert_eq!(right_of(&sim, trade), 0);
    assert_eq!(outstanding(&sim, trade), 12_000);
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 1_200);
    assert_saved_and_loaded(&sim);
}

/// The quarter's profit so far: book capital over the last quarter end's.
fn quarter_profit(sim: &Simulation, bank: i32) -> i64 {
    book(sim, bank) - sim.world().get::<PrivateBanks>().quarter_book[bank as usize]
}

#[test]
fn paid_in_capital_is_not_the_quarters_profit() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_200);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    let profit = quarter_profit(&sim, trade);
    desk(&mut sim, |d| d.issue_shares(trade, 2_000, price));
    assert_eq!(quarter_profit(&sim, trade), profit, "the funds' coins");
    let coins = 10 * start(&sim, trade);
    give_coins(&mut sim, coins);
    let purse = Account::Player(continent(&sim) as i32);
    let taken = desk(&mut sim, |d| d.take_up_bank_right(trade, 100, purse));
    assert_eq!(taken, 100);
    assert_eq!(quarter_profit(&sim, trade), profit, "the player's coins");
    desk(&mut sim, |d| d.sell_lapsed_bank_right(trade, 140));
    assert_eq!(quarter_profit(&sim, trade), profit, "the lapsed right");
}

#[test]
fn a_new_issue_keeps_an_open_right_for_its_term() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_200);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    desk(&mut sim, |d| d.issue_shares(trade, 2_000, price));
    assert_eq!(right_of(&sim, trade), 240);
    desk(&mut sim, |d| d.issue_shares(trade, 1_000, price));
    let later = 1_000 * 1_200 / 11_760;
    assert_eq!(right_of(&sim, trade), 240 + later);
    assert_eq!(outstanding(&sim, trade), 11_760 + 1_000 - later);
    assert_shares_identity(&sim, "after the issues");
}

#[test]
fn bank_consolidation_scales_an_open_right() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    open_right(&mut sim, trade, 100);
    let price = sim.world().get::<ShareCapital>().rights[0].price;
    desk(&mut sim, |d| d.consolidate_shares(trade, 10));
    let right = sim.world().get::<ShareCapital>().rights[0];
    assert_eq!((right.count, right.price), (10, price * Fx::from_int(10)));
}

#[test]
fn consolidation_moves_no_share_of_the_bank() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_205);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    let purse = Account::Player(continent(&sim) as i32);
    let main = sim.world().get::<PrivateBanks>().player_main_bank[NATION];
    sim.context_mut()
        .world
        .get_mut::<PrivateBanks>()
        .player_main_bank[NATION] = -1;
    let coins = cash(&sim, purse);
    desk(&mut sim, |d| d.consolidate_shares(trade, 10));
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 120);
    assert_eq!(cash(&sim, purse) - coins, proceeds_of(price, 5));
    assert_eq!(held(&sim, trade, households()), (10_000 - 1_205) / 10);
    assert_eq!(outstanding(&sim, trade), 120 + (10_000 - 1_205) / 10);
    sim.context_mut()
        .world
        .get_mut::<PrivateBanks>()
        .player_main_bank[NATION] = main;
    assert_conserved(&sim, "after the consolidation");
    assert_shares_identity(&sim, "after the consolidation");
}

#[test]
fn a_consolidation_leaves_the_bank_a_share() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    for left in [1_000, 100, 10, 1, 1] {
        desk(&mut sim, |d| d.consolidate_shares(trade, 10));
        assert_eq!(outstanding(&sim, trade), left);
    }
    assert_shares_identity(&sim, "after the consolidations");
}

#[test]
fn consolidation_comes_before_an_issue_when_the_price_is_low() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let coins = start(&sim, trade) / 20;
    set_capital(&mut sim, trade, coins);
    changes(&mut sim);
    desk(&mut sim, |d| d.recapitalise(trade));
    let events = changes(&mut sim);
    assert_eq!(
        kinds(&events),
        [
            ShareChange::Consolidation as u8,
            ShareChange::PaidIssue as u8
        ]
    );
    assert_eq!(events[0].count, 1_000 - 10_000);
}

#[test]
fn buy_back_cancels_household_shares_and_raises_the_players_part() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_000);
    let start = start(&sim, trade);
    profit(&mut sim, trade, 3 * start, start);
    let households_before = held(&sim, trade, households());
    desk(&mut sim, |d| d.buy_back());
    let cancelled = 10_000 - outstanding(&sim, trade);
    assert!(cancelled > 0);
    assert_eq!(
        held(&sim, trade, households()),
        households_before - cancelled
    );
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 1_000);
    assert_conserved(&sim, "after the buy-back");
    assert_shares_identity(&sim, "after the buy-back");
}

#[test]
fn postal_bank_never_buys_back() {
    let mut sim = world();
    let [postal, _] = banks(&sim);
    let start = start(&sim, postal);
    profit(&mut sim, postal, 3 * start, start);
    desk(&mut sim, |d| d.buy_back());
    assert_eq!(outstanding(&sim, postal), 10_000);
}

#[test]
fn write_off_cancels_every_share_when_the_capital_is_gone() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_000);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    set_capital(&mut sim, trade, 0);
    changes(&mut sim);
    desk(&mut sim, |d| d.recapitalise(trade));
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 0);
    assert_eq!(held(&sim, trade, households()), 0);
    assert_eq!(outstanding(&sim, trade), 10_000);
    let events = changes(&mut sim);
    assert_eq!(
        kinds(&events),
        [ShareChange::WriteOff as u8, ShareChange::PaidIssue as u8]
    );
    assert_eq!(events[0].count, -10_000);
    assert_conserved(&sim, "after the write-off");
    assert_shares_identity(&sim, "after the write-off");
}

#[test]
fn bonus_issue_multiplies_every_holding_and_moves_no_coin() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_200);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    let records = sim.world().journal.records().len();
    desk(&mut sim, |d| d.bonus_issue_shares(trade, 10));
    assert_eq!(held(&sim, trade, PLAYER_HOLDER), 12_000);
    assert_eq!(outstanding(&sim, trade), 100_000);
    assert_eq!(sim.world().journal.records().len(), records);
    let after = fundamental_price(sim.world(), refs(&sim), trade);
    assert_eq!(after, Fx::from_ratio(start(&sim, trade), 100_000));
    assert!(after * Fx::from_int(10) <= price);
}

#[test]
fn each_change_of_the_share_count_emits_its_own_event() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    give_player(&mut sim, trade, 1_205);
    let coins = 10 * start(&sim, trade);
    fill_funds(&mut sim, coins);
    let start = start(&sim, trade);
    changes(&mut sim);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    desk(&mut sim, |d| d.issue_shares(trade, 100, price));
    desk(&mut sim, |d| d.bonus_issue_shares(trade, 10));
    give_player(&mut sim, trade, 5);
    desk(&mut sim, |d| d.consolidate_shares(trade, 10));
    profit(&mut sim, trade, 3 * start, start);
    desk(&mut sim, |d| d.buy_back());
    set_capital(&mut sim, trade, 0);
    desk(&mut sim, |d| d.recapitalise(trade));
    let events = changes(&mut sim);
    use ShareChange::*;
    assert_eq!(
        kinds(&events),
        [
            PaidIssue,
            BonusIssue,
            Consolidation,
            BuyBack,
            WriteOff,
            PaidIssue
        ]
        .map(|c| c as u8)
    );
    assert!(events
        .iter()
        .all(|e| e.issuer_kind == 0 && e.issuer == trade));
    assert!(
        events[2].player_coins > 0,
        "the player's remainder was paid"
    );
    assert_conserved(&sim, "after every change");
    assert_shares_identity(&sim, "after every change");
}

/// Few shares of a large bank on a dear exchange: the price is still the premium times the value.
#[test]
fn a_share_price_follows_the_premium_at_any_size() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    let r = refs(&sim);
    let continent = r.nodes.continent[r.banks.nation_node(r.nodes, NATION as i32) as usize];
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<AssetMarkets>();
    let m = markets.stock(continent);
    markets.premium[m] = Fx::from_int(10).raw();
    for coins in [1_000_000, 5_000_000_000, 1 << 45] {
        set_capital(&mut sim, trade, coins);
        sim.context_mut()
            .world
            .get_mut::<PrivateBanks>()
            .shares_outstanding[trade as usize] = 20;
        let value = fundamental_price(sim.world(), refs(&sim), trade);
        assert!(value.raw() >= Fx::from_int(coins / 20).raw());
        let price = share_price(sim.world(), refs(&sim), trade);
        assert_eq!(price.raw(), 10 * value.raw(), "{coins}");
    }
}
