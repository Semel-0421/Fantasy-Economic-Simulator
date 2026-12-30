//! Package C1b: the fiscal state, the two accounts, receipts and `E`, the room and the pledge.
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::WorldLevel;
use fes_sim::agents::bond_desk::{allotment, group_holder, raise};
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::credit_system::{
    state_arrears, state_debt, state_service_due, weekly_accrual, CreditSystem, BOND_PLAYER_HOLDER,
};
use fes_sim::agents::finance::MoneyTotals;
use fes_sim::agents::groups::group_start_cash;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::private_banks::invest::{liquidity_floor, sell_for_liquidity};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{BondTable, GroupTable, PurseState};
use fes_sim::commands::bonds::{BuyBond, SellBond};
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::fiscal::{
    is_tax_outflow, receipt_class, week_net_tax, Fiscal, FiscalYear, ReceiptClass,
};
use fes_sim::economy::fiscal_math::{debt_ratio, expected_receipts, service_year};
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation, System};
use std::collections::BTreeMap;

fn load(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
}

fn nation_total(sim: &mut Simulation, nation: usize) -> i64 {
    let ctx = sim.context_mut();
    let mut totals = MoneyTotals::new(0, 0);
    std::mem::swap(&mut totals, ctx.services.get_mut::<MoneyTotals>());
    let nodes = ctx.services.get::<NodeTable>();
    totals.recompute(&ctx.world, nodes, ctx.services.get::<NodeBanks>());
    let total = totals.nation_total(nation);
    *ctx.services.get_mut::<MoneyTotals>() = totals;
    total
}

/// Moves 70 of nation 0's wallet into its fund and 30 into its crown purse.
fn fill_both(sim: &mut Simulation) {
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::InternalFunding;
    assert_eq!(
        transfer(world, wallet(0), Account::DebtFund(0), 70, kind),
        70
    );
    assert_eq!(
        transfer(world, wallet(0), Account::CrownPurse(0), 30, kind),
        30
    );
}

#[test]
fn the_fund_and_the_purse_start_empty() {
    let sim = build_sample(&[]);
    let f = fiscal(&sim);
    assert!(f.nation_count() > 0);
    assert_eq!(f, &Fiscal::new(f.nation_count()));
    assert!(f.fund.iter().chain(&f.crown).all(|&coins| coins == 0));
    assert!(f.expected.iter().chain(&f.arrears).all(|&v| v == 0));
    assert!(f.published.iter().all(|p| p.year == -1));
}

#[test]
fn coins_in_the_fund_and_the_purse_are_counted() {
    let mut sim = build_sample(&[]);
    assert!(wallet_of(&sim, 0) >= 100, "the wallet opens with coins");
    let total = nation_total(&mut sim, 0);
    fill_both(&mut sim);
    assert_conserved(&sim, "after the two moves");
    let held = |account: Account| -> i64 {
        let all = Account::balances(sim.world());
        all.filter(|&(a, _)| a == account).map(|(_, c)| c).sum()
    };
    assert_eq!(held(Account::DebtFund(0)), 70);
    assert_eq!(held(Account::CrownPurse(0)), 30);
    assert_eq!((fund_of(&sim, 0), crown_of(&sim, 0)), (70, 30));
    assert_eq!(nation_total(&mut sim, 0), total);
}

#[test]
fn the_fund_is_not_spendable() {
    let mut sim = build_sample(&[]);
    let excess = excess_of(&sim, 0);
    fill_both(&mut sim);
    assert_eq!(Account::DebtFund(0).spendable(sim.world()), None);
    assert_eq!(Account::CrownPurse(0).spendable(sim.world()), None);
    assert_eq!(excess_of(&sim, 0), excess - 100);
}

/// Every column of nation 0 set to a distinct value in range.
fn distinct(f: &mut Fiscal) {
    f.fund[0] = 11;
    f.crown[0] = 12;
    f.expected[0] = 13;
    f.receipts_year[0] = -14;
    f.last_receipts[0] = 15;
    f.pending[0] = -16;
    f.remainder[0] = 999;
    f.arrears[0] = 0;
    f.paid_from_fund[0] = 18;
    f.paid_from_excess[0] = 19;
    f.paid_under_target[0] = 20;
    f.crown_received[0] = 21;
    f.crown_granted[0] = 22;
    f.crown_spent[0] = 23;
    f.published[0] = FiscalYear {
        year: 3,
        expected: 31,
        receipts: -32,
        service_due: 33,
        pledge_cap: 34,
        fund: 35,
        tax_cover: Some(36),
        room: 37,
        debt_ratio: 38,
        arrears: 39,
        weeks_behind: 40,
        paid_from_fund: 41,
        paid_from_excess: 42,
        paid_under_target: 43,
        crown_received: 44,
        crown_granted: 45,
        crown_spent: 46,
    };
}

#[test]
fn fiscal_is_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    distinct(fiscal_mut(&mut sim));
    let before = fiscal(&sim).clone();
    assert_saved_and_loaded(&sim);
    let loaded = load(&sim).expect("load");
    assert_eq!(loaded.world().get::<Fiscal>(), &before);
    assert_eq!(before.published[1].tax_cover, None);
}

#[test]
fn a_save_with_a_bad_fiscal_section_is_refused() {
    let spoil: [fn(&mut Fiscal); 9] = [
        |f| f.fund[0] = -1,
        |f| f.crown[0] = -1,
        |f| f.remainder[0] = 1000,
        |f| f.remainder[0] = -1,
        |f| f.arrears[0] = -1,
        |f| f.expected[0] = -1,
        |f| f.published[0].year = -2,
        |f| f.published[0].debt_ratio = 1001,
        |f| f.published[0].room = -1,
    ];
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        assert!(load(&sim).is_ok(), "the unspoiled save loads");
        spoil(fiscal_mut(&mut sim));
        assert!(load(&sim).is_err(), "spoil {i}");
    }
}

#[test]
fn the_new_accounts_round_trip_in_the_journal() {
    let mut sim = build_sample(&[]);
    fill_both(&mut sim);
    let loaded = load(&sim).expect("load");
    let payees: Vec<Account> = loaded
        .world()
        .journal
        .records()
        .iter()
        .map(|r| r.payee)
        .collect();
    assert!(payees.contains(&Account::DebtFund(0)));
    assert!(payees.contains(&Account::CrownPurse(0)));
    assert_eq!(loaded.world_hash(), sim.world_hash());
    assert_eq!((fund_of(&loaded, 0), crown_of(&loaded, 0)), (70, 30));
}

// Task 3: what counts as tax, the year's receipts and `E`.

fn kinds_classed(class: ReceiptClass, payer: Account) -> Vec<TransferKind> {
    let all = fes_sim::stats::transfer_kinds();
    assert!(all.len() >= 47, "the save table knows every kind");
    all.into_iter()
        .filter(|&k| receipt_class(k, payer) == class)
        .collect()
}

#[test]
fn every_kind_has_a_decided_class() {
    use TransferKind::*;
    let group = Account::Group(0);
    assert_eq!(
        kinds_classed(ReceiptClass::Tax, group),
        [
            Tax,
            Fee,
            ShipperToll,
            LobbyFee,
            CompanyTax,
            CompanyTaxDistribution,
            MiningRight,
            RoadToll
        ]
    );
    assert_eq!(
        kinds_classed(ReceiptClass::Crown, group),
        [Interest, Dividend, CrownGrant, Royalty]
    );
    assert_eq!(
        kinds_classed(ReceiptClass::Sale, group),
        [Purchase, MetalPurchase, SiteGoods, OwnerConsumption]
    );
    assert_eq!(
        receipt_class(Transfer, Account::CompanyTaxHold(0)),
        ReceiptClass::Tax
    );
    assert_eq!(receipt_class(Transfer, group), ReceiptClass::Return);
    assert_eq!(receipt_class(EstateRecovery, group), ReceiptClass::Return);
    // What a state laid into the order of its site comes back to it.
    assert_eq!(
        receipt_class(Withdraw, Account::RequestEscrow(0)),
        ReceiptClass::Return
    );
    assert_eq!(receipt_class(Withdraw, group), ReceiptClass::Unexpected);
    for kind in [ProfitShare, PartnerDistribution, TollPart] {
        assert_eq!(receipt_class(kind, group), ReceiptClass::Unexpected);
    }
    assert!(is_tax_outflow(CompanyTaxRefund, group));
    assert!(is_tax_outflow(TollPart, Account::Noble(0)));
    assert!(is_tax_outflow(Transfer, Account::CompanyTaxHold(0)));
    assert!(!is_tax_outflow(Transfer, group));
}

#[test]
fn no_undecided_kind_reaches_a_wallet() {
    let source = fes_data::FileDataSource::new(fes_core::testing::free_data_dir());
    let mut sim = crate::common::build(&source, 1);
    for _ in 0..104 {
        let turn = sim.turn();
        sim.step().unwrap();
        let records = turn_records(&sim);
        if turn % 13 == 12 {
            assert!(!records.is_empty(), "turn {turn} has records");
        }
        for r in records {
            if matches!(r.payee, Account::BankReserve(_)) && r.payer != r.payee {
                let class = receipt_class(r.kind, r.payer);
                assert!(
                    class != ReceiptClass::Unexpected,
                    "{:?} from {:?}",
                    r.kind,
                    r.payer
                );
            }
        }
    }
}

/// Twin worlds that differ only in the kind of what the test pays: same balances everywhere.
fn twins() -> (Simulation, Simulation) {
    let mut a = build_sample(&[]);
    let mut b = build_sample(&[]);
    for sim in [&mut a, &mut b] {
        fund_own_account(sim, 0, 1_000);
    }
    (a, b)
}

fn step_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().unwrap();
    }
}

#[test]
fn receipts_are_tax_net_of_refunds() {
    let (mut a, mut b) = twins();
    let own = own_account(&a, 0);
    let before = week_net_tax(&mut a.context_mut().world)[0];
    // The scripted world: 100 of tax, 40 of crown income, 30 of tax going back.
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut a, 0, 40, TransferKind::Dividend);
    let world = &mut a.context_mut().world;
    assert_eq!(
        transfer(world, wallet(0), own, 30, TransferKind::CompanyTaxRefund),
        30
    );
    assert_eq!(week_net_tax(world)[0], before + 70);
    // The twin moves the same coins under kinds that are no tax.
    pay_wallet(&mut b, 0, 140, TransferKind::InternalFunding);
    let world = &mut b.context_mut().world;
    assert_eq!(
        transfer(world, wallet(0), own, 30, TransferKind::Transfer),
        30
    );
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 70
    );
}

#[test]
fn two_weeks_of_one_quarter_are_each_counted_once() {
    let (mut a, mut b) = twins();
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 100
    );
    pay_tax(&mut a, 0, 60);
    pay_wallet(&mut b, 0, 60, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 160
    );
}

#[test]
fn the_week_that_closes_a_quarter_is_counted() {
    let (mut a, mut b) = twins();
    step_to(&mut a, 12);
    step_to(&mut b, 12);
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert!(fiscal(&b).receipts_year[0] > 0 && fiscal(&b).expected[0] > 0);
    assert_eq!(fiscal(&a).expected[0], fiscal(&b).expected[0] + 400);
    assert!(a.world().journal.records().iter().all(|r| r.turn != 12));

    step_to(&mut a, 51);
    step_to(&mut b, 51);
    let lead = fiscal(&a).receipts_year[0] - fiscal(&b).receipts_year[0];
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).last_receipts[0],
        fiscal(&b).last_receipts[0] + lead + 100
    );
    assert!(a.world().journal.records().iter().all(|r| r.turn != 51));
}

#[test]
fn e_follows_the_first_estimate_and_the_new_year() {
    let mut sim = build_sample(&[]);
    for turn in 0..12 {
        sim.step().unwrap();
        assert!(fiscal(&sim).expected.iter().all(|&e| e == 0), "turn {turn}");
    }
    sim.step().unwrap();
    let f = fiscal(&sim).clone();
    assert!(
        f.receipts_year.iter().any(|&r| r > 0),
        "some nation collected tax"
    );
    for n in 0..f.nation_count() {
        assert_eq!(f.expected[n], f.receipts_year[n].max(0) * 4, "nation {n}");
    }
    // E does not move inside a year.
    for turn in 13..51 {
        sim.step().unwrap();
        assert_eq!(fiscal(&sim).expected, f.expected, "turn {turn}");
    }
    // It is fixed again at the new year, from the receipts the close of week 51 kept.
    let before = fiscal(&sim).clone();
    sim.step().unwrap();
    let after = fiscal(&sim);
    for n in 0..after.nation_count() {
        let r = after.last_receipts[n];
        assert_eq!(
            after.expected[n],
            expected_receipts(before.expected[n], r, 500)
        );
        assert_eq!(after.receipts_year[n], 0);
    }
}

const BONDS_OFF: &str = "credit.state_debt_permille,0";

fn debt(sim: &Simulation, nation: usize) -> i64 {
    state_debt(sim.world(), nation as i32)
}

/// One pass of the credit system alone, then the next week begins.
fn credit_week(sim: &mut Simulation) {
    CreditSystem::default().execute(sim.context_mut()).unwrap();
    sim.context_mut().clock_mut().advance();
}

/// The first town of `nation` wants `coins` of wage money it does not hold.
fn short_town(sim: &mut Simulation, nation: usize, coins: i64) {
    let town = first_town(sim, nation);
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.desired_necessity[town as usize] = coins;
}

fn first_town(sim: &Simulation, nation: usize) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    *sim.world().get::<PurseState>().nation_nodes[nation]
        .iter()
        .find(|&&n| nodes.level_of(n) != WorldLevel::Village)
        .expect("a town")
}

/// The yearly service of the nation's rows, each scheduled by itself.
fn service_by_hand(sim: &Simulation, nation: usize) -> i64 {
    let config = &sim.context().services.database.config;
    let weeks = i64::from(config.state_bond_weeks);
    let issuer = !(nation as i32);
    let bonds = sim.world().get::<BondTable>();
    state_row_indices(sim, nation)
        .into_iter()
        .map(|r| {
            service_year(bonds.face[r], weeks, |face| {
                weekly_accrual(sim.world(), config, issuer, face)
            })
            .0
        })
        .sum()
}

/// Gives `count` buying groups of `nation` idle money through the journal, so that group `i`
/// offers about `offer(i)` coins a week. The coins come out of the nation's wallet.
fn fund_groups(sim: &mut Simulation, nation: usize, count: usize, offer: impl Fn(i64) -> i64) {
    let config = sim.context().services.database.config.clone();
    let chosen: Vec<(i32, i64)> = {
        let groups = sim.world().get::<GroupTable>();
        let float = &sim.world().get::<PurseState>().node_float;
        (0..groups.count())
            .filter(|&g| {
                groups.is_player[g] == 0
                    && group_start_cash(&config, groups.kind[g]) > 0
                    && float[groups.node[g] as usize] == nation as i32
            })
            .take(count)
            .map(|g| {
                let keep = i64::from(config.bond_group_keep_times)
                    * group_start_cash(&config, groups.kind[g]);
                (g as i32, keep - groups.cash[g])
            })
            .collect()
    };
    assert_eq!(chosen.len(), count, "nation {nation} has {count} groups");
    let own = own_account(sim, nation);
    for (i, (group, to_keep)) in chosen.into_iter().enumerate() {
        let coins = to_keep.max(0) + offer(i as i64) * 200;
        take_from_wallet(sim, nation, coins);
        let world = &mut sim.context_mut().world;
        let kind = TransferKind::Transfer;
        assert_eq!(
            transfer(world, own, Account::Group(group), coins, kind),
            coins
        );
    }
}

/// Puts the player at a branch of `nation`'s bank.
fn player_at_branch(sim: &mut Simulation, nation: i32) {
    let branch = {
        let s = &sim.context().services;
        let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
        (0..nodes.count() as i32)
            .find(|&x| banks.branch_nation(nodes, x) == nation)
            .expect("a branch of the nation")
    };
    sim.context_mut().world.get_mut::<PlayerState>().node = branch;
}

fn refusal(sim: &Simulation, cmd: &dyn Command) -> Option<String> {
    match cmd.validate(sim.context()) {
        CommandResult::Ok => None,
        CommandResult::Error(text) => Some(text),
        CommandResult::Rejected(reason) => Some(reason.text),
    }
}

#[test]
fn no_bond_before_week_14() {
    let mut sim = build_sample(&["credit.state_debt_permille,300"]);
    player_at_branch(&mut sim, 0);
    fund_own_account(&mut sim, 0, 1000);
    let buy = BuyBond {
        issuer: !0,
        amount: 100,
    };
    let nations = fiscal(&sim).nation_count();
    for turn in 0..=12 {
        short_town(&mut sim, 0, 100_000_000);
        for n in 0..nations {
            assert_eq!(player_room(&sim, n), 0, "turn {turn}, nation {n}");
            assert_eq!(desk_room(&sim, n), 0, "turn {turn}, nation {n}");
            assert_eq!(debt(&sim, n), 0, "turn {turn}, nation {n}");
        }
        assert_eq!(
            refusal(&sim, &buy).as_deref(),
            Some("The issuer may owe only 0 silver more."),
            "turn {turn}"
        );
        sim.step().unwrap();
    }
    assert!(debt(&sim, 0) == 0, "nothing was sold in turn 12 itself");
    assert!(fiscal(&sim).expected[0] > 0);
    assert!(player_room(&sim, 0) > 0);
}

#[test]
fn the_room_follows_expected_tax() {
    let mut sim = build_sample(&[]);
    give_expected(&mut sim, 0, 4_000_000);
    let r1 = player_room(&sim, 0);
    give_expected(&mut sim, 0, 8_000_000);
    let r2 = player_room(&sim, 0);
    assert!(r2 > r1 && r1 > 0, "{r1} then {r2}");
    give_expected(&mut sim, 0, 0);
    assert_eq!(player_room(&sim, 0), 0);
    assert_eq!(desk_room(&sim, 0), 0);
}

#[test]
fn service_never_exceeds_the_pledge_when_a_bond_is_sold() {
    let mut sim = build_sample(&[]);
    give_expected(&mut sim, 0, 4_000_000);
    fund_groups(&mut sim, 0, 20, |i| 2000 + 200 * i);
    short_town(&mut sim, 0, 10_000_000_000);
    let small = desk_split(&sim, 0, 10_000_000_000)
        .iter()
        .filter(|part| (1..104_000).contains(&part.1))
        .count();
    assert!(small >= 20, "{small} buyers take fewer than 104,000 coins");
    let cap = cap_of(&sim, 0);
    let (mut sales, mut small_row) = (0, false);
    for week in 0..30 {
        let before = debt(&sim, 0);
        short_town(&mut sim, 0, 10_000_000_000);
        credit_week(&mut sim);
        if debt(&sim, 0) <= before {
            continue;
        }
        sales += 1;
        let service = service_by_hand(&sim, 0);
        assert!(service <= cap, "week {week}: {service} above {cap}");
        let bonds = sim.world().get::<BondTable>();
        small_row |= state_row_indices(&sim, 0)
            .iter()
            .any(|&r| bonds.face[r] < 104_000);
    }
    assert!(sales > 0, "a bond was sold");
    assert!(small_row, "a row under 104,000 coins exists after a sale");
    assert_conserved(&sim, "after the sales");
}

/// No payment takes more than the payer holds, so the engine never writes a wallet under 0.
#[test]
fn a_negative_wallet_is_refused() {
    let mut sim = build_sample(&[]);
    for (coins, passes) in [(0, true), (-1, false)] {
        let bank = sim
            .context_mut()
            .world
            .get_mut::<fes_sim::agents::BankState>();
        bank.reserve[0] = coins;
        assert_eq!(load(&sim).is_ok(), passes, "{coins}");
    }
}

/// The weekly sale for the towns counts as a bill's does; two sales of a week that see the same
/// room count once, by the larger lack.
#[test]
fn a_town_sale_without_buyers_counts_as_unsold() {
    const LACK: i64 = 20_000;
    // The companies sell before the state and would take the buyers' coins.
    let no_companies = [
        "credit.company_debt_permille,0",
        "facility.max_outside_permille,0",
    ];
    for (buyers, unsold) in [(true, 0), (false, LACK)] {
        let mut sim = build_sample(&no_companies);
        give_expected(&mut sim, 0, 10_000_000_000);
        assert!(desk_room(&sim, 0) > LACK, "buyers for all of it");
        if !buyers {
            drain_buyers(&mut sim, 0);
        }
        let towns = sim.world().get::<PurseState>().nation_nodes[0].clone();
        let config = sim.context().services.database.config.clone();
        let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
        for town in towns {
            cash.desired_necessity[town as usize] = 0;
        }
        let town = first_town(&sim, 0);
        let held = sim.world().get::<HouseholdCash>().cash[town as usize].max(0);
        let budget = held / i64::from(config.household_budget_weeks.max(1));
        short_town(&mut sim, 0, budget + LACK);
        credit_week(&mut sim);
        assert_eq!(unsold_of(&sim, 0), unsold, "buyers: {buyers}");
        if !buyers {
            drain_wallet(&mut sim, 0);
            for bill in [LACK + 10_000, LACK] {
                fes_sim::economy::emergency::pay_bill(sim.context_mut(), 0, bill);
                assert_eq!(unsold_of(&sim, 0), LACK + 10_000, "bill {bill}");
            }
        }
    }
}

#[test]
fn one_more_coin_would_not_fit() {
    let mut sim = build_sample(&[]);
    give_expected(&mut sim, 0, 4_000_000);
    add_state_bond(&mut sim, 0, 0, 700_000);
    let cap = cap_of(&sim, 0);
    for holder in [BOND_PLAYER_HOLDER, 0] {
        let r = room_for(&sim, 0, holder);
        assert!(r > 0);
        assert!(service_due(&sim, 0, &[(holder, r)]) <= cap);
        assert!(service_due(&sim, 0, &[(holder, r + 1)]) > cap);
    }
}

#[test]
fn one_more_coin_would_not_fit_with_the_desks_split() {
    let mut sim = build_sample(&[]);
    // Room for more than the postal bank's 250,000, which it takes first.
    give_expected(&mut sim, 0, 160_000);
    fund_groups(&mut sim, 0, 6, |i| 15_000 + 1000 * i);
    let cap = cap_of(&sim, 0);
    let r = desk_room(&sim, 0);
    let offered: i64 = desk_split(&sim, 0, i64::MAX / 4).iter().map(|p| p.1).sum();
    assert!(r > 0 && offered > 2 * r, "room {r}, offered {offered}");
    let (fits, over) = (desk_split(&sim, 0, r), desk_split(&sim, 0, r + 1));
    assert!(fits.len() >= 3, "several buyers: {fits:?}");
    // The desk rounds each share down, so the parts may sum to a little less than the issue.
    let sum = |parts: &[(i32, i64)]| parts.iter().map(|p| p.1).sum::<i64>();
    assert!(sum(&fits) > 0 && sum(&fits) <= r && sum(&over) <= r + 1);
    assert!(service_due(&sim, 0, &fits) <= cap);
    assert!(service_due(&sim, 0, &over) > cap);
}

/// The search for the room rests on this: no buyer's part falls as the amount grows.
/// A postal bank whose offer stands far above the others' takes no share of an amount under one
/// gold: what is sold never passes what was asked.
#[test]
fn an_issue_never_sells_more_than_was_asked() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let postal = sim.world().get::<PrivateBanks>().postal[0] as usize;
    let other = {
        let table = sim.world().get::<GroupTable>();
        let float = &sim.world().get::<PurseState>().node_float;
        (0..table.count())
            .find(|&g| g != postal && float[table.node[g] as usize] == 0 && table.is_player[g] == 0)
            .expect("a second buyer")
    };
    let mut offers = offers_now(&sim);
    offers.groups.fill(0);
    drain_funds(&mut sim.context_mut().world, 0);
    for (g, offer) in [(postal, 10_000), (other, 100)] {
        offers.groups[g] = offer;
        sim.context_mut().world.get_mut::<GroupTable>().cash[g] = offer;
    }
    for amount in 1..=300 {
        let issue = (wallet(0), amount);
        let parts = allotment(sim.world(), &offers, &config, (!0, 0), issue, false);
        let sold: i64 = parts.iter().map(|part| part.1).sum();
        assert!(sold <= amount, "{amount} asked, {sold} sold");
    }
    assert!(!allotment(
        sim.world(),
        &offers,
        &config,
        (!0, 0),
        (wallet(0), 100),
        false
    )
    .is_empty());
}

#[test]
fn no_part_of_the_desks_split_falls_as_the_amount_grows() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let groups: Vec<usize> = {
        let table = sim.world().get::<GroupTable>();
        let float = &sim.world().get::<PurseState>().node_float;
        let of_nation = |&g: &usize| float[table.node[g] as usize] == 0 && table.is_player[g] == 0;
        (0..table.count()).filter(of_nation).take(8).collect()
    };
    let postal = sim.world().get::<PrivateBanks>().postal[0] as usize;
    let mut seed = 7u64;
    let mut draw = |below: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as i64 % below
    };
    let mut several = 0;
    for round in 0..40 {
        let mut offers = offers_now(&sim);
        offers.groups.fill(0);
        drain_funds(&mut sim.context_mut().world, 0);
        for &g in groups.iter().chain([&postal]) {
            offers.groups[g] = draw(600);
            sim.context_mut().world.get_mut::<GroupTable>().cash[g] = draw(800);
        }
        let split = |amount| {
            let issue = (wallet(0), amount);
            let mut parts = BTreeMap::new();
            for (holder, part) in allotment(sim.world(), &offers, &config, (!0, 0), issue, false) {
                *parts.entry(holder).or_insert(0) += part;
            }
            parts
        };
        let offered: i64 = offers.groups.iter().sum();
        let mut before = split(0);
        for amount in 1..=offered + 1 {
            let parts = split(amount);
            for (holder, part) in &before {
                let now = parts.get(holder).copied().unwrap_or(0);
                assert!(
                    now >= *part,
                    "round {round}, {amount} coins: {holder} falls from {part} to {now}"
                );
            }
            before = parts;
        }
        several += usize::from(before.len() >= 3);
    }
    assert!(several > 20, "most rounds have several buyers: {several}");
}

/// A3 at every size of a sale: what fits at the room fits below it, because no part falls as the
/// amount grows. A split by largest remainder passes the cap here.
#[test]
fn a_sale_below_the_room_fits_the_pledge_too() {
    let mut sim = build_sample(&[]);
    fund_groups(&mut sim, 0, 6, |i| 9000 + 1300 * i);
    give_expected(&mut sim, 0, 200_000);
    let (cap, room) = (cap_of(&sim, 0), desk_room(&sim, 0));
    assert!(room > 2000);
    for amount in room - 2000..=room {
        let service = service_due(&sim, 0, &desk_split(&sim, 0, amount));
        assert!(
            service <= cap,
            "{amount} of room {room}: {service} over {cap}"
        );
    }
}

#[test]
fn a_buyer_short_of_coins_leaves_no_one_above_their_offer() {
    use crate::common::bank_kit::{banks, NATION};
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let issue = (wallet(NATION), 1_500);
    let (n, turn) = (NATION as i32, sim.turn());
    let config = sim.context().services.database.config.clone();
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    (groups.cash[postal as usize], groups.cash[trade as usize]) = (400, 2_000);
    let mut offers = offers_now(&sim);
    offers.groups.fill(0);
    drain_funds(&mut sim.context_mut().world, NATION);
    for bank in [postal, trade] {
        offers.groups[bank as usize] = 1_000;
    }
    let split = allotment(sim.world(), &offers, &config, (!n, n), issue, false);
    let parts = [(group_holder(postal), 400), (group_holder(trade), 1_000)];
    assert_eq!(split, parts);
    let world = &mut sim.context_mut().world;
    assert_eq!(
        raise(world, &mut offers, &config, turn, !n, n, issue),
        1_400
    );
    let bonds = sim.world().get::<BondTable>();
    let sold: Vec<(i32, i64)> = state_row_indices(&sim, NATION)
        .into_iter()
        .map(|r| (bonds.holder[r], bonds.face[r]))
        .collect();
    assert_eq!(sold, parts);
}

#[test]
fn a_cap_past_the_range_of_coins_does_not_overflow() {
    let mut sim = build_sample(&[]);
    add_player_state_bond(&mut sim, 0, 7_000);
    give_expected(&mut sim, 0, 40_000_000_000_000_000);
    let room = player_room(&sim, 0);
    assert!(room > 0);
    assert!(service_due(&sim, 0, &[(BOND_PLAYER_HOLDER, room)]) <= cap_of(&sim, 0));
    let twice = [(BOND_PLAYER_HOLDER, i64::MAX); 2];
    assert!(service_due(&sim, 0, &twice) > cap_of(&sim, 0));
}

#[test]
fn the_desks_room_ends_at_what_is_offered() {
    let mut sim = build_sample(&[]);
    give_expected(&mut sim, 0, 4_000_000_000);
    fund_groups(&mut sim, 0, 3, |i| 15_000 + 1000 * i);
    let mut offers = offers_now(&sim);
    let offered: i64 = desk_split(&sim, 0, i64::MAX / 4).iter().map(|p| p.1).sum();
    let room = desk_room(&sim, 0);
    assert!(offered > 0 && room >= offered);
    assert!(
        room < player_room(&sim, 0),
        "{room} is no more than offered"
    );
    offers.groups.fill(0);
    drain_funds(&mut sim.context_mut().world, 0);
    assert_eq!(desk_room_of(&sim, 0, &mut offers), 0);
}

#[test]
fn a_world_without_bonds_has_no_service() {
    let config = fes_data::SimulationConfig::default();
    let world = fes_sim::world::WorldState::new();
    assert_eq!(state_service_due(&world, &config, 0, &[]), 0);
}

#[test]
fn a_nation_over_the_cap_sells_nothing_and_does_not_panic() {
    // Company bonds are sold first and would take what the funds offer this week.
    let mut sim = build_sample(&["credit.company_debt_permille,0"]);
    add_player_state_bond(&mut sim, 0, 5_000_000);
    give_expected(&mut sim, 0, 100_000);
    give_expected(&mut sim, 1, 100_000_000);
    assert!(service_due(&sim, 0, &[]) > cap_of(&sim, 0));
    assert!(desk_room(&sim, 1) > 0);
    short_town(&mut sim, 0, 100_000_000);
    short_town(&mut sim, 1, 100_000_000);
    let (rows, owed) = (state_row_indices(&sim, 0).len(), debt(&sim, 0));
    credit_week(&mut sim);
    assert_eq!(state_row_indices(&sim, 0).len(), rows);
    assert_eq!(debt(&sim, 0), owed);
    assert!(debt(&sim, 1) > 0, "the nation with room sold");
}

#[test]
fn the_schedule_matches_what_the_engine_charges() {
    for fiscal_credit in [1_000, 500] {
        let mut sim = lending_free(build_sample(&[BONDS_OFF]));
        sim.context_mut().world.get_mut::<Credibility>().fiscal[0] = fiscal_credit;
        for face in [10_400_000, 70_000, 3000, 100] {
            push_player_state_bond(&mut sim, 0, face);
        }
        assert_eq!(state_row_indices(&sim, 0).len(), 4);
        let due = service_due(&sim, 0, &[]);
        assert_eq!(due, service_by_hand(&sim, 0));
        let mut paid = 0;
        for _ in 0..52 {
            sim.step().unwrap();
            let (from_fund, from_wallet) = service_paid(&turn_records(&sim), 0);
            paid += from_fund + from_wallet;
        }
        assert_eq!(paid, due, "fiscal credit {fiscal_credit}");
    }
}

#[test]
fn many_small_rows_cost_more_than_one_large_one() {
    let mut sim = build_sample(&[]);
    for _ in 0..100 {
        push_player_state_bond(&mut sim, 0, 1000);
    }
    add_player_state_bond(&mut sim, 1, 100_000);
    let config = sim.context().services.database.config.clone();
    let weeks = i64::from(config.state_bond_weeks);
    let interest_of_a_row = service_year(1000, weeks, |face| {
        weekly_accrual(sim.world(), &config, !0, face)
    })
    .0 - 1000;
    let (many, one) = (service_due(&sim, 0, &[]), service_due(&sim, 1, &[]));
    assert_eq!(many, 100_000 + 100 * interest_of_a_row);
    assert!(many > one, "{many} against {one}");
    give_expected(&mut sim, 0, 4_000_000);
    give_expected(&mut sim, 1, 4_000_000);
    assert!(player_room(&sim, 0) < player_room(&sim, 1));
}

#[test]
fn the_switch_at_zero_sells_nothing() {
    let mut sim = build_sample(&[BONDS_OFF]);
    give_expected(&mut sim, 0, 100_000_000);
    assert_eq!(player_room(&sim, 0), 0);
    assert_eq!(desk_room(&sim, 0), 0);
    short_town(&mut sim, 0, 100_000_000);
    credit_week(&mut sim);
    assert_eq!(debt(&sim, 0), 0);
}

#[test]
fn the_year_end_ratio_is_service_over_pledge() {
    let mut sim = build_sample(&[BONDS_OFF, "fiscal.expect_keep_permille,1000"]);
    add_player_state_bond(&mut sim, 0, 5_000_000);
    let ratio =
        |sim: &Simulation, n: usize| sim.world().get::<Credibility>().year_end_debt_ratio[n];
    let pledge = sim
        .context()
        .services
        .database
        .config
        .fiscal
        .pledge_permille;
    step_to(&mut sim, 51);
    give_expected(&mut sim, 0, 4_000_000);
    sim.step().unwrap();
    assert_eq!(
        fiscal(&sim).expected[0],
        4_000_000,
        "E is kept whole in this test"
    );
    let due = service_due(&sim, 0, &[]);
    assert_eq!(ratio(&sim, 0), debt_ratio(due, 4_000_000, pledge));
    assert!((1..=1000).contains(&ratio(&sim, 0)));
    assert_eq!(ratio(&sim, 1), 0, "no debt");
    step_to(&mut sim, 103);
    give_expected(&mut sim, 0, 0);
    sim.step().unwrap();
    assert!(debt(&sim, 0) > 0);
    assert_eq!(ratio(&sim, 0), 1000, "debt and no expected tax");
}

/// Sets the overdue principal and the unpaid interest of row `row`.
fn owe(sim: &mut Simulation, row: usize, overdue: i64, interest: i64) {
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.overdue[row] = overdue;
    bonds.interest[row] = interest;
}

/// Σ overdue and Σ interest of the nation's state rows; every row is sound.
fn owed_sums(sim: &Simulation, nation: usize) -> (i64, i64) {
    let bonds = sim.world().get::<BondTable>();
    let rows = state_row_indices(sim, nation);
    for &r in &rows {
        let (face, overdue) = (bonds.face[r], bonds.overdue[r]);
        assert!(
            0 <= overdue && overdue <= face,
            "row {r}: {overdue} of {face}"
        );
    }
    assert_eq!(
        fiscal(sim).arrears[nation],
        state_arrears(sim.world(), nation as i32)
    );
    (
        rows.iter().map(|&r| bonds.overdue[r]).sum(),
        rows.iter().map(|&r| bonds.interest[r]).sum(),
    )
}

#[test]
fn overdue_moves_with_the_face_sold() {
    let mut sim = build_sample(&[BONDS_OFF]);
    player_at_branch(&mut sim, 0);
    // Three buyers with equal offers: the desk rounds shares down, so the faces sold divide by 3.
    without_spare_coins(&mut sim, 0);
    fund_groups(&mut sim, 0, 3, |_| 400);
    push_player_state_bond(&mut sim, 0, 900);
    let row = state_row_indices(&sim, 0)[0];
    owe(&mut sim, row, 7, 3);
    fiscal_mut(&mut sim).arrears[0] = 10;
    let sell = |sim: &mut Simulation, amount: i64| {
        let cmd = SellBond { issuer: !0, amount };
        // The week's offers are a cache by turn: built anew, as at the start of a turn.
        *sim.context_mut().services.get_mut::<BondOffers>() = BondOffers::default();
        cmd.prepare(sim.context_mut());
        assert_eq!(refusal(sim, &cmd), None);
        cmd.apply(sim.context_mut());
    };
    sell(&mut sim, 300);
    assert!(state_row_indices(&sim, 0).len() >= 4, "three buyers");
    assert_eq!(owed_sums(&sim, 0), (7, 3));
    let held = |sim: &Simulation| sim.world().get::<BondTable>().face[row];
    assert_eq!(held(&sim), 600);
    for _ in 0..20 {
        if held(&sim) == 0 {
            break;
        }
        let rest = held(&sim);
        sell(&mut sim, rest);
        assert_eq!(owed_sums(&sim, 0), (7, 3));
    }
    let bonds = sim.world().get::<BondTable>();
    assert_eq!((bonds.face[row], bonds.overdue[row]), (0, 0));
    assert_eq!(
        bonds.interest[row], 3,
        "unpaid interest stays with the seller"
    );
    assert_eq!(debt(&sim, 0), 900);
    assert_conserved(&sim, "after the resales");
}

#[test]
fn a_forced_sale_takes_each_rows_own_face() {
    use crate::common::bank_kit::{banks, refs, savers, set_capital, with, NATION};
    use fes_sim::agents::private_banks::fund::{subscribe, FundTable};
    let mut sim = build_sample(&[BONDS_OFF]);
    let [postal, trade] = banks(&sim);
    let fund = sim
        .world()
        .get::<FundTable>()
        .of_bank(trade)
        .expect("a fund");
    let saver = savers(&mut sim, 1, 1_000_000)[0];
    with(&mut sim, |w, _| subscribe(w, fund, saver, 1_000_000));
    let issuer = !(NATION as i32);
    let rows: Vec<usize> = [10_000, 500]
        .into_iter()
        .map(|face| {
            let bonds = sim.context_mut().world.get_mut::<BondTable>();
            bonds.push_holding(issuer, group_holder(postal), face)
        })
        .collect();
    owe(&mut sim, rows[0], 7, 0);
    fiscal_mut(&mut sim).arrears[NATION] = 7;
    let config = sim.context().services.database.config.clone();
    let floor = liquidity_floor(sim.world(), &config, postal);
    for short in [300, 5_000, 50_000] {
        set_capital(&mut sim, postal, floor - short);
        let before: Vec<i64> = {
            let bonds = sim.world().get::<BondTable>();
            rows.iter().map(|&r| bonds.face[r]).collect()
        };
        let turn = sim.context().turn();
        let mut offers = BondOffers::default();
        let r = refs(&sim);
        let (db, nodes, node_banks) = (r.db.clone(), r.nodes.clone(), r.banks.clone());
        let r = fes_sim::agents::asset_prices::Refs {
            db: &db,
            nodes: &nodes,
            banks: &node_banks,
        };
        sell_for_liquidity(&mut sim.context_mut().world, &mut offers, (r, turn), postal);
        let bonds = sim.world().get::<BondTable>();
        let sold: i64 = rows
            .iter()
            .zip(&before)
            .map(|(&r, &was)| {
                assert!(bonds.face[r] >= 0 && bonds.face[r] <= was, "row {r}");
                was - bonds.face[r]
            })
            .sum();
        assert!(sold > 0 && sold <= short, "short {short}: sold {sold}");
        assert_eq!(owed_sums(&sim, NATION), (7, 0));
    }
    let bonds = sim.world().get::<BondTable>();
    assert_eq!((bonds.face[rows[0]], bonds.overdue[rows[0]]), (0, 0));
    assert_eq!((bonds.face[rows[1]], bonds.overdue[rows[1]]), (0, 0));
    assert_eq!(debt(&sim, NATION), 10_500);
}

#[test]
fn overdue_principal_is_counted_once() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 10_400_000);
    let row = state_row_indices(&sim, 0)[0];
    owe(&mut sim, row, 30_000, 4000);
    fiscal_mut(&mut sim).arrears[0] = 34_000;
    let config = sim.context().services.database.config.clone();
    let scheduled = service_year(10_370_000, i64::from(config.state_bond_weeks), |face| {
        weekly_accrual(sim.world(), &config, !0, face)
    })
    .0;
    assert_eq!(service_due(&sim, 0, &[]), 34_000 + scheduled);
}

#[test]
fn a_save_with_bad_overdue_is_refused() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 1_000);
    let state_row = state_row_indices(&sim, 0)[0];
    let company_row = {
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        bonds.push_holding(0, BOND_PLAYER_HOLDER, 1_000)
    };
    assert!(load(&sim).is_ok(), "the unspoiled save loads");
    for (row, overdue) in [(state_row, -1), (state_row, 1_001), (company_row, 1)] {
        let mut bad = load(&sim).unwrap();
        let bonds = bad.context_mut().world.get_mut::<BondTable>();
        bonds.overdue[row] = overdue;
        // The arrears follow, so that only the row's own bound refuses the save.
        let arrears = state_arrears(bad.world(), 0);
        fiscal_mut(&mut bad).arrears[0] = arrears;
        assert!(load(&bad).is_err(), "row {row} with overdue {overdue}");
    }
}

#[test]
fn a_save_with_a_negative_bond_row_is_refused() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 1_000);
    let state = state_row_indices(&sim, 0)[0];
    let company = {
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        bonds.push_holding(0, BOND_PLAYER_HOLDER, 1_000)
    };
    let refused = |what: &str, spoil: &dyn Fn(&mut BondTable)| {
        let mut bad = load(&sim).expect("the unspoiled save loads");
        spoil(bad.context_mut().world.get_mut::<BondTable>());
        assert_eq!(state_arrears(bad.world(), 0), 0, "{what}: no arrears show");
        assert!(load(&bad).is_err(), "{what}");
    };
    refused("interest of a state row", &|b| {
        (b.interest[state], b.overdue[state]) = (-100, 100);
    });
    refused("interest of a company row", &|b| b.interest[company] = -1);
    refused("face of a company row", &|b| b.face[company] = -1);
}

// Task 6: the pledge into the fund.

/// One quiet week of nation 0; what the service paid from its wallet.
fn quiet_week(sim: &mut Simulation, net_tax: i64) -> i64 {
    assert_eq!(week_net_tax(&mut sim.context_mut().world)[0], net_tax);
    sim.step().unwrap();
    service_paid(&turn_records(sim), 0).1
}

#[test]
fn a_nation_without_debt_sets_nothing_aside() {
    let mut sim = crate::common::build(&crate::common::sample_config(&[BONDS_OFF]), 1);
    for turn in 0..60 {
        sim.step().unwrap();
        assert!(fiscal(&sim).fund.iter().all(|&f| f == 0), "turn {turn}");
        assert!(turn_records(&sim)
            .iter()
            .all(|r| !matches!(r.payee, Account::DebtFund(_))));
    }
    assert!(fiscal(&sim).receipts_year.iter().any(|&r| r > 0));

    let mut sim = quiet_world();
    push_player_state_bond(&mut sim, 0, 1_000);
    let own = own_account(&sim, 0);
    let row = state_row_indices(&sim, 0)[0];
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::InternalFunding;
    assert_eq!(
        transfer(world, wallet(0), Account::DebtFund(0), 500, kind),
        500
    );
    let kind = TransferKind::BondRedeem;
    assert_eq!(transfer(world, wallet(0), own, 1_000, kind), 1_000);
    world.get_mut::<BondTable>().remove_row_swap_back(row);
    let before = wallet_of(&sim, 0);
    sim.step().unwrap();
    assert_eq!(fund_of(&sim, 0), 0);
    assert_eq!(wallet_of(&sim, 0), before + 500);
}

#[test]
fn a_quarter_of_the_weeks_tax_goes_to_the_fund() {
    let mut sim = quiet_world();
    push_player_state_bond(&mut sim, 0, 10_400_000);
    assert!(service_due(&sim, 0, &[]) > 500_000);
    let before = wallet_of(&sim, 0);
    pay_tax(&mut sim, 0, 100_000);
    let served = quiet_week(&mut sim, 100_000);
    assert_eq!(fiscal(&sim).receipts_year[0], 100_000, "no other tax");
    assert_eq!(fund_of(&sim, 0), 25_000);
    assert_eq!(wallet_of(&sim, 0), before + 75_000 - served);
    assert_eq!((fiscal(&sim).pending[0], fiscal(&sim).remainder[0]), (0, 0));
    assert_conserved(&sim, "after the pledge");
}

#[test]
fn the_fund_stops_at_a_years_service() {
    let mut sim = quiet_world();
    push_player_state_bond(&mut sim, 0, 10_400_000);
    let mut funds = Vec::new();
    for _ in 0..4 {
        pay_tax(&mut sim, 0, 2_000_000);
        quiet_week(&mut sim, 2_000_000);
        assert!(fund_of(&sim, 0) <= service_due(&sim, 0, &[]));
        funds.push(fund_of(&sim, 0));
    }
    assert_eq!(funds[0], 500_000, "the first week is not enough");
    assert_eq!(funds[3], service_due(&sim, 0, &[]));
}

#[test]
fn a_refund_week_pledges_nothing() {
    let mut sim = quiet_world();
    push_player_state_bond(&mut sim, 0, 10_400_000);
    let own = own_account(&sim, 0);
    pay_tax(&mut sim, 0, 10_000);
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::CompanyTaxRefund;
    assert_eq!(transfer(world, wallet(0), own, 14_000, kind), 14_000);
    quiet_week(&mut sim, -4000);
    assert_eq!((fund_of(&sim, 0), fiscal(&sim).pending[0]), (0, -4000));
    pay_tax(&mut sim, 0, 10_000);
    quiet_week(&mut sim, 10_000);
    assert_eq!((fund_of(&sim, 0), fiscal(&sim).pending[0]), (1500, 0));
}

#[test]
fn a_pledge_the_wallet_cannot_pay_is_not_lost() {
    let mut sim = quiet_world();
    push_player_state_bond(&mut sim, 0, 10_400_000);
    assert_eq!((fund_of(&sim, 0), crown_of(&sim, 0)), (0, 0));
    pay_tax(&mut sim, 0, 100_000);
    drain_wallet(&mut sim, 0);
    quiet_week(&mut sim, 100_000);
    assert_eq!((fund_of(&sim, 0), fiscal(&sim).pending[0]), (0, 100_000));
    let owed = fiscal(&sim).arrears[0];
    assert!(owed > 0);
    pay_wallet(
        &mut sim,
        0,
        3 * owed + 100_000,
        TransferKind::InternalFunding,
    );
    quiet_week(&mut sim, 0);
    assert_eq!((fund_of(&sim, 0), fiscal(&sim).pending[0]), (25_000, 0));
}

#[test]
fn short_weeks_lose_no_part_of_the_pledge() {
    for pledge in [300, 600] {
        let mut sim = quiet_world_with(&[&format!("fiscal.pledge_permille,{pledge}")]);
        push_player_state_bond(&mut sim, 0, 104_000);
        let (mut owed, mut pledged, mut short) = (0, 0, 0);
        for week in 0..9 {
            // Seven weeks that end with too few coins, then two that pay everything.
            let (net, left) = if week < 7 {
                (1000, 100 * (1 + week % 3))
            } else {
                (0, 100_000)
            };
            pay_tax(&mut sim, 0, net);
            drain_wallet(&mut sim, 0);
            pay_wallet(&mut sim, 0, left, TransferKind::InternalFunding);
            quiet_week(&mut sim, net);
            let records = turn_records(&sim);
            let into_fund = records.iter().filter(|r| r.payee == Account::DebtFund(0));
            pledged += into_fund.map(|r| r.amount).sum::<i64>();
            owed += net * pledge;
            let f = fiscal(&sim);
            let carried = f.pending[0] * pledge + f.remainder[0];
            assert_eq!(pledged * 1000 + carried, owed, "{pledge}, week {week}");
            short += i32::from(carried >= 1000);
        }
        assert!(short > 3, "{short} weeks were short");
        assert_eq!(pledged, owed / 1000);
    }
}

#[test]
fn a_refund_before_the_first_bond_is_not_held_against_it() {
    let mut sim = quiet_world();
    let own = own_account(&sim, 0);
    pay_wallet(&mut sim, 0, 1_000_000, TransferKind::InternalFunding);
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::CompanyTaxRefund;
    assert_eq!(transfer(world, wallet(0), own, 1_000_000, kind), 1_000_000);
    quiet_week(&mut sim, -1_000_000);
    assert_eq!((fiscal(&sim).pending[0], fiscal(&sim).remainder[0]), (0, 0));
    push_player_state_bond(&mut sim, 0, 10_400_000);
    pay_tax(&mut sim, 0, 1_000_000);
    quiet_week(&mut sim, 1_000_000);
    assert_eq!(fund_of(&sim, 0), 250_000);
}

#[test]
fn coins_are_conserved_through_the_fund() {
    let mut sim = indebted_world();
    let nations = fiscal(&sim).nation_count();
    let mut flow = vec![0; nations];
    let mut most = 0;
    for turn in 0..104 {
        sim.step().unwrap();
        let what = format!("turn {turn}");
        assert_conserved(&sim, &what);
        assert_fiscal_state(&sim, &what);
        let records = turn_records(&sim);
        for (n, flow) in flow.iter_mut().enumerate() {
            *flow += net_flow(&records, Account::DebtFund(n as i32));
            assert_eq!(*flow, fund_of(&sim, n), "{what}, nation {n}");
            most = most.max(*flow);
        }
    }
    assert!(most > 0, "no fund ever held a coin");
}

#[test]
fn two_runs_are_equal() {
    let (mut a, mut b) = (indebted_world(), indebted_world());
    for turn in 0..104 {
        a.step().unwrap();
        b.step().unwrap();
        assert_eq!(a.world_hash(), b.world_hash(), "turn {turn}");
    }
}

#[test]
fn a_run_is_the_same_after_a_load() {
    let mut sim = indebted_world();
    let mut loaded: Vec<Simulation> = Vec::new();
    let mut funded = false;
    for turn in 0..104 {
        if turn == 30 || turn == 60 {
            funded |= fiscal(&sim).fund.iter().any(|&f| f > 0);
            loaded.push(load(&sim).expect("loads"));
        }
        sim.step().unwrap();
        for other in &mut loaded {
            other.step().unwrap();
            assert_eq!(other.world_hash(), sim.world_hash(), "turn {turn}");
        }
    }
    assert!(funded, "one save has a fund");
}

// Task 7a: the crown's income and its grant.

/// The nation's net tax in `records`, by class.
fn tax_of(records: &[Record], nation: usize) -> i64 {
    records
        .iter()
        .map(|r| {
            let into = r.payee == wallet(nation) && r.payer != r.payee;
            let tax = into && receipt_class(r.kind, r.payer) == ReceiptClass::Tax;
            let back = r.payer == wallet(nation) && is_tax_outflow(r.kind, r.payee);
            (i64::from(tax) - i64::from(back)) * r.amount
        })
        .sum()
}

#[test]
fn the_grant_never_counts_in_e() {
    let (mut a, mut b) = (build_sample(&[]), build_sample(&[]));
    for sim in [&mut a, &mut b] {
        step_to(sim, 51);
        fund_own_account(sim, 0, 500_000);
        set_short(sim, 0, 10_000_000);
    }
    fill_purse(&mut a, 0, 500_000);
    fund_own_account(&mut b, 0, 500_000);
    let (e, before) = (fiscal(&a).expected[0], fiscal(&a).receipts_year[0]);
    a.step().unwrap();
    b.step().unwrap();
    let records = turn_records(&a);
    let more = grants(&records, 0).iter().sum::<i64>();
    let base = grants(&turn_records(&b), 0).iter().sum::<i64>();
    assert_eq!(more, base + 500_000, "the purse gave its coins");
    let tax = tax_of(&records, 0);
    assert_eq!(tax, tax_of(&turn_records(&b), 0));
    let (fa, fb) = (fiscal(&a), fiscal(&b));
    assert_eq!(fa.last_receipts[0], before + tax);
    assert_eq!(fa.last_receipts, fb.last_receipts);
    assert_eq!(fa.pending, fb.pending);
    assert_eq!(fa.expected, fb.expected);
    assert_eq!(
        fa.expected[0],
        expected_receipts(e, fa.last_receipts[0], 500)
    );
}

#[test]
fn the_year_end_sees_the_grant() {
    for purse in [800, 0] {
        let mut sim = quiet_world();
        crate::common::metals::set_turn(&mut sim, 51);
        fund_own_account(&mut sim, 0, 1_000);
        if purse > 0 {
            fill_purse(&mut sim, 0, purse);
        }
        set_short(&mut sim, 0, 500);
        assert_eq!(fiscal(&sim).arrears[0], 0);
        sim.step().unwrap();
        let given = grants(&turn_records(&sim), 0);
        let c = sim.world().get::<Credibility>();
        if purse > 0 {
            assert_eq!(given, [500]);
            assert_eq!(c.year_end_excess[0], 0);
            assert_eq!(c.year_end_target[0], wallet_of(&sim, 0));
        } else {
            assert!(given.is_empty());
            assert_eq!(c.year_end_excess[0], -500);
        }
    }
}

#[test]
fn coins_are_conserved_across_purse_wallet_and_fund() {
    let mut sim = indebted_world();
    let nations = fiscal(&sim).nation_count();
    let mut flows = vec![(0, 0); nations];
    let mut received = 0;
    for turn in 0..104 {
        sim.step().unwrap();
        let what = format!("turn {turn}");
        assert_conserved(&sim, &what);
        let records = turn_records(&sim);
        for (n, (purse, fund)) in flows.iter_mut().enumerate() {
            let id = n as i32;
            *purse += net_flow(&records, Account::CrownPurse(id));
            *fund += net_flow(&records, Account::DebtFund(id));
            assert_eq!(*purse, crown_of(&sim, n), "{what}, nation {n}: the purse");
            assert_eq!(*fund, fund_of(&sim, n), "{what}, nation {n}: the fund");
        }
        for r in &records {
            let asset = matches!(r.kind, TransferKind::Dividend | TransferKind::Interest);
            let to_wallet = matches!(r.payee, Account::BankReserve(_));
            assert!(!(asset && to_wallet), "{what}: {r:?}");
            if matches!(r.payee, Account::CrownPurse(_)) {
                received += r.amount;
                let class = receipt_class(r.kind, r.payer);
                assert_ne!(class, ReceiptClass::Tax, "{what}: {r:?}");
            }
        }
        if turn % 52 == 51 {
            let purses = sim.world().get::<PurseState>();
            for n in 0..nations {
                let path =
                    sim.world().get::<Coinage>().path_target[purses.continent_of(n) as usize];
                println!(
                    "year {}, nation {n}: purse {}, wallet {}, path {path}, given {}",
                    turn / 52,
                    crown_of(&sim, n),
                    wallet_of(&sim, n),
                    fiscal(&sim).published[n].crown_granted,
                );
            }
        }
    }
    assert!(received > 0, "no purse ever received a coin");
}

#[test]
fn the_purse_is_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    fill_purse(&mut sim, 0, 10_000);
    sim.step().unwrap();
    set_short(&mut sim, 0, 5_000);
    let nodes = &sim.world().get::<PurseState>().nation_nodes[0];
    assert!(!nodes.is_empty());
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::CrownGrant;
    assert_eq!(
        transfer(world, Account::CrownPurse(0), wallet(0), 1_000, kind),
        1_000
    );
    assert!(crown_of(&sim, 0) > 0);
    assert_eq!(
        grants(sim.world().journal.records(), 0).last(),
        Some(&1_000)
    );
    assert_saved_and_loaded(&sim);
    let mut back = load(&sim).expect("loads");
    for turn in 0..5 {
        sim.step().unwrap();
        back.step().unwrap();
        assert_eq!(sim.world_hash(), back.world_hash(), "turn {turn}");
    }
}
