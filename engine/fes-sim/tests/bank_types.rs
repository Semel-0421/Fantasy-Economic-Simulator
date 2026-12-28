//! Trade banks by type, their funds in a dear market, and who pays for lobbying (dispositions
//! design 7.6 and 7.8).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_full_reserve, assert_shares_identity};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_data::SimulationConfig;
use fes_sim::agents::asset_prices::{households_holder, share_price, PLAYER_HOLDER};
use fes_sim::agents::dispositions::{Dispositions, NO_TYPE};
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::finance_system::base_rate;
use fes_sim::agents::groups::{
    HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL, HABIT_UNDRAWN, KIND_COMPANY,
};
use fes_sim::agents::policy_system::PolicySystem;
use fes_sim::agents::private_banks::fund::{fund_holder, subscribe, FundTable, FundVentureShares};
use fes_sim::agents::private_banks::lender::{column, loan_rate, LenderId};
use fes_sim::agents::private_banks::shares::{fundamental_price, policy, BankShareTable};
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::private_banks::types::type_policy;
use fes_sim::agents::private_banks::{BankPolicy, PrivateBanks};
use fes_sim::agents::{
    AssetMarkets, FacilityTable, FinanceState, GroupTable, PolicyState, ShareTable, VentureTable,
};
use fes_sim::commands::private_bank::SetBankPolicy;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{Command, CommandResult, SimClock, Simulation, System};

const EXPANDER: u8 = 0;
const PRUDENT: u8 = 1;
const MATCHER: u8 = 2;

fn by_type(offset: i32, margin: i32, invest: i32) -> BankPolicy {
    BankPolicy {
        term_margin_permille: margin,
        loan_rate_offset_permille: offset,
        invest_share_permille: invest,
        ..BankPolicy::defaults(&SimulationConfig::defaults())
    }
}

fn policy_of(sim: &Simulation, bank: i32) -> BankPolicy {
    policy(sim.world(), &sim.context().services.database.config, bank)
}

fn set_style(sim: &mut Simulation, bank: i32, style: u8) {
    let types = sim.context_mut().world.get_mut::<Dispositions>();
    types.set_style(bank, style);
}

/// The banks' week in the first week of quarter `quarter`.
fn open_quarter(sim: &mut Simulation, quarter: i32) {
    let ctx = sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 13 * quarter;
    PrivateBankSystem.execute(ctx).unwrap();
}

#[test]
fn each_type_has_its_policy() {
    let (config, rate) = (SimulationConfig::defaults(), Fx::from_permille(60));
    let of = |style| type_policy(style, rate, rate, &config);
    assert_eq!(of(EXPANDER), by_type(-100, 150, 40));
    assert_eq!(of(PRUDENT), by_type(50, 250, 10));
    assert_eq!(of(MATCHER), by_type(-1, 200, 20));
    assert_eq!(of(NO_TYPE), BankPolicy::defaults(&config));
}

#[test]
fn the_matcher_ends_just_under_the_postal_rate() {
    let config = SimulationConfig::defaults();
    let offset = |own, postal| {
        let (own, postal) = (Fx::from_raw(own), Fx::from_raw(postal));
        type_policy(MATCHER, own, postal, &config).loan_rate_offset_permille
    };
    for (postal, expected) in [(900, -101), (1_000, -1), (1_500, 200), (600, -200)] {
        assert_eq!(offset(1_000, postal), expected, "{postal}");
    }
    assert_eq!((offset(1_000, 1_200), offset(1_000, 1_201)), (199, 200));
    assert_eq!((offset(1_000, 800), offset(1_000, 801)), (-200, -200));
    assert_eq!((offset(0, 900), offset(1_000, 0)), (200, -200));
    for own in 3_000..3_100 {
        let under = |offset: i32| own * i64::from(1_000 + offset) / 1_000 < 3_050;
        let offset = offset(own, 3_050);
        assert!(under(offset) && !under(offset + 1), "{own}");
    }
}

#[test]
fn the_postal_bank_and_the_base_rate_do_not_move() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let config = SimulationConfig::defaults();
    let [post, own] = [postal, trade].map(LenderId::bank);
    let (dear, cheap) = (Fx::from_permille(80), Fx::from_permille(60));
    for (style, offset) in [(EXPANDER, -100), (PRUDENT, 50), (MATCHER, -200)] {
        set_style(&mut sim, trade, style);
        let columns = [post, own].map(|lender| column(sim.world(), lender));
        let finance = sim.context_mut().world.get_mut::<FinanceState>();
        for (at, rate) in columns.into_iter().zip([cheap, dear]) {
            finance.lender_rate[at] = rate.raw();
        }
        let national = loan_rate(sim.world(), LenderId::national(NATION as i32));
        open_quarter(&mut sim, 1);
        assert_eq!(policy_of(&sim, postal), BankPolicy::defaults(&config));
        assert_eq!(loan_rate(sim.world(), post), cheap);
        assert_eq!(
            loan_rate(sim.world(), LenderId::national(NATION as i32)),
            national
        );
        assert_eq!(policy_of(&sim, trade).loan_rate_offset_permille, offset);
        let asked = dear.raw() * i64::from(1_000 + offset) / 1_000;
        assert_eq!(loan_rate(sim.world(), own).raw(), asked);
        assert_eq!(base_rate(&config), config.loan_interest_per_year);
    }
    set_style(&mut sim, trade, NO_TYPE);
    open_quarter(&mut sim, 2);
    assert_eq!(policy_of(&sim, trade), BankPolicy::defaults(&config));
}

#[test]
fn types_hold_from_the_first_day() {
    let sim = build_sample(&[]);
    let banks = &sim.world().get::<PrivateBanks>().trade;
    let types = sim.world().get::<Dispositions>();
    let config = SimulationConfig::defaults();
    let rate = base_rate(&config);
    for &bank in banks {
        let style = types.style(bank).expect("a trade bank has a type");
        let own = type_policy(style, rate, rate, &config);
        assert_eq!(policy_of(&sim, bank), own, "{style}");
    }
}

/// Moves `count` of the households' shares of `bank` to the player.
fn give_player(sim: &mut Simulation, bank: i32, count: i64) {
    let table = sim.context_mut().world.get_mut::<BankShareTable>();
    table.add(bank, households_holder(NATION as i32), -count);
    table.add(bank, PLAYER_HOLDER, count);
}

#[test]
fn a_player_who_takes_the_bank_over_sets_it_and_the_type_returns_next_quarter() {
    let mut sim = build_sample(&[]);
    let [_, trade] = banks(&sim);
    set_style(&mut sim, trade, EXPANDER);
    open_quarter(&mut sim, 1);
    let own = by_type(-100, 150, 40);
    give_player(&mut sim, trade, 6_000);
    assert_eq!(policy_of(&sim, trade), own, "it starts from the type's");
    let policy = BankPolicy {
        term_margin_permille: 300,
        loan_rate_offset_permille: 120,
        dividend_permille: 900,
        invest_share_permille: 60,
    };
    let set = SetBankPolicy {
        bank: trade,
        policy,
    };
    assert_eq!(set.validate(sim.context()), CommandResult::Ok);
    set.apply(sim.context_mut());
    assert_eq!(policy_of(&sim, trade), policy, "at once");
    open_quarter(&mut sim, 2);
    assert_eq!(policy_of(&sim, trade), policy, "as long as they hold it");
    give_player(&mut sim, trade, -3_000);
    assert_eq!(policy_of(&sim, trade), policy, "until the quarter is over");
    open_quarter(&mut sim, 3);
    assert_eq!(policy_of(&sim, trade), own);
    assert_shares_identity(&sim, "after the player's time");
}

/// Which funds of the nation, the postal bank's first, take new shares of the trade bank, of a
/// company and of a venture while last quarter's premium was `premium` permille. The trade bank's
/// fund has more coins, so it is asked first.
fn who_buys(style: u8, premium: i64, player: i64) -> [[bool; 2]; 3] {
    let mut sim = build_sample(&[]);
    let both = banks(&sim);
    let trade = both[1];
    set_style(&mut sim, trade, style);
    give_player(&mut sim, trade, player);
    fill_funds(&mut sim, 1_000_000);
    let fund = sim.world().get::<FundTable>().of_bank(trade).unwrap();
    let saver = savers(&mut sim, 1, 1_000_000)[0];
    with(&mut sim, |w, _| subscribe(w, fund, saver, 1_000_000));
    let stock = continent(&sim);
    let markets = sim.context_mut().world.get_mut::<AssetMarkets>();
    markets.quarter_premium[stock] = (Fx::from_int(premium) / Fx::from_int(1_000)).raw();
    let f = company(&sim);
    let v = venture(&sim);
    let price = fundamental_price(sim.world(), refs(&sim), trade);
    let coins = 4 * share_price(sim.world(), refs(&sim), f);
    desk(&mut sim, |d| {
        assert!(d.issue_shares(trade, 100, price) > 0);
        assert!(d.paid_issue_facility(f, (Account::Facility(f as i32), coins)) > 0);
        assert!(d.paid_issue_venture(v, 1_000) > 0);
    });
    assert_conserved(&sim, "after the issues");
    assert_shares_identity(&sim, "after the issues");
    let world = sim.world();
    let (shares, facilities) = (world.get::<BankShareTable>(), world.get::<ShareTable>());
    let ventures = world.get::<FundVentureShares>();
    let of_fund = |bank: i32| world.get::<FundTable>().of_bank(bank).unwrap() as i32;
    [
        both.map(|bank| shares.held(trade, fund_holder(bank)) > 0),
        both.map(|bank| facilities.held(f as i32, fund_holder(bank)) > 0),
        both.map(|bank| ventures.fund.contains(&of_fund(bank))),
    ]
}

fn company(sim: &Simulation) -> usize {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let owned = |f: &usize| {
        facilities.group[*f] >= 0
            && facilities.owner[*f] == OWNER_NPC
            && !db.facilities[facilities.def_index[*f] as usize].state_owned
    };
    let all = (0..).map(|n| facility(sim, n) as usize);
    all.into_iter().find(owned).unwrap()
}

fn venture(sim: &Simulation) -> usize {
    let r = refs(sim);
    let ports = sim.world().get::<VentureTable>().port.iter();
    let mut nations = ports.map(|&port| r.banks.nation_of(r.nodes, port));
    nations.position(|nation| nation == NATION as i32).unwrap()
}

#[test]
fn a_prudent_fund_waits_in_a_dear_market() {
    let (own, postal) = ([[false, true]; 3], [[true, false]; 3]);
    assert_eq!(who_buys(PRUDENT, 1_101, 0), postal, "dear");
    assert_eq!(who_buys(PRUDENT, 1_100, 0), own, "not over the limit");
    assert_eq!(who_buys(EXPANDER, 1_101, 0), own, "another type");
    assert_eq!(who_buys(PRUDENT, 1_101, 6_000), own, "the player's bank");
}

/// A company of the nation with coins, whose influence last year was `permille` of the nation's.
fn owner(sim: &mut Simulation, habit: u8, permille: i64) -> i32 {
    let r = refs(sim);
    let groups = sim.world().get::<GroupTable>();
    let of_nation = |&g: &usize| {
        groups.kind[g] == KIND_COMPANY
            && r.banks.nation_of(r.nodes, groups.node[g]) == NATION as i32
    };
    let group = (0..groups.count()).find(of_nation).unwrap();
    let rows = groups.count();
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    groups.aid_habit[group] = habit;
    groups.cash[group] = 100_000;
    let policy = world.get_mut::<PolicyState>();
    policy.last_influence[NATION] = 1_000_000;
    policy.last_group_influence.resize(rows, 0);
    policy.last_group_influence[group] = 1_000 * permille;
    group as i32
}

/// What `group` pays for lobbying at the review of the first year.
fn lobbying(sim: &mut Simulation, group: i32) -> i64 {
    let ctx = sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 52;
    let before = ctx.world.journal.records().len();
    PolicySystem.execute(ctx).unwrap();
    let paid = ctx.world.journal.records()[before..].iter();
    let own = paid.filter(|r| r.payer == Account::Group(group));
    own.filter(|r| r.kind == TransferKind::LobbyFee)
        .map(|r| r.amount)
        .sum()
}

fn lobbied(habit: u8, permille: i64) -> i64 {
    let mut sim = build_sample(&[]);
    let group = owner(&mut sim, habit, permille);
    lobbying(&mut sim, group)
}

#[test]
fn a_free_rider_pays_from_fifty_permille_on() {
    assert_eq!(lobbied(HABIT_CALCULATING, 50), 5_000, "5% of its cash");
    assert_eq!(lobbied(HABIT_CALCULATING, 49), 0);
    assert_eq!(lobbied(HABIT_CALCULATING, 0), 0);
    assert_eq!(lobbied(HABIT_CUSTOMARY, 0), 5_000, "out of custom");
}

#[test]
fn frugal_owners_pay_nothing() {
    assert_eq!(lobbied(HABIT_FRUGAL, 900), 0);
}

#[test]
fn an_owner_founded_this_week_is_judged_by_the_habit_it_gets() {
    let mut sim = build_sample(&[
        "aid.habit_calculating_permille,0",
        "aid.habit_customary_permille,0",
        "aid.habit_frugal_permille,1000",
    ]);
    let group = owner(&mut sim, HABIT_UNDRAWN, 900);
    assert_eq!(lobbying(&mut sim, group), 0);
}

#[test]
fn the_review_keeps_what_each_owner_weighed() {
    let mut sim = build_sample(&[]);
    let group = owner(&mut sim, HABIT_CUSTOMARY, 0) as usize;
    lobbying(&mut sim, group as i32);
    let policy = sim.world().get::<PolicyState>();
    let groups = sim.world().get::<GroupTable>();
    assert_eq!(policy.last_group_influence.len(), groups.count());
    let own = policy.last_group_influence[group];
    assert!(own > 0 && own < policy.last_influence[NATION], "{own}");
    // At home an owner weighs no more than its nation does; what it weighs abroad is left out.
    let r = refs(&sim);
    let mut home = vec![0; policy.nation_count];
    for (g, &influence) in policy.last_group_influence.iter().enumerate() {
        let nation = r.banks.nation_of(r.nodes, groups.node[g]);
        assert!(nation >= 0 || influence == 0);
        if nation >= 0 {
            home[nation as usize] += influence;
        }
    }
    let nations = home.iter().zip(&policy.last_influence);
    assert!(nations.clone().all(|(home, all)| home <= all), "{home:?}");
    assert_saved_and_loaded(&sim);
}

#[test]
fn full_reserves_hold() {
    let mut sim = build_sample(&[]);
    let trade = sim.world().get::<PrivateBanks>().trade.clone();
    for (&bank, style) in trade
        .iter()
        .zip([EXPANDER, PRUDENT, MATCHER].iter().cycle())
    {
        set_style(&mut sim, bank, *style);
    }
    for week in 0..14 {
        sim.step().unwrap();
        assert_full_reserve(&sim, &format!("week {week}"));
        assert_conserved(&sim, "with banks of three types");
    }
    assert_saved_and_loaded(&sim);
}
