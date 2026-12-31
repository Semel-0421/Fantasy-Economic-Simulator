//! Plan 4c Task 1A: national credibility from national custody (spec 5.1b, E2–E8).
use crate::common;

use common::banks::{assert_full_reserve, found_player_company, player_at_branch, set_deposit};
use common::credibility::{
    build_two_nations, claim, entrusting_group, give_claim, interest_to_player, records_since,
    served_interest, state_interest_to_player,
};
use common::fiscal::without_spare_coins;
use common::{assert_conserved, build_sample, sample_config};
use fes_core::{Fx, GuidanceAxis};
use fes_save::RawSection;
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::credit_system::{weekly_accrual, BOND_PLAYER_HOLDER};
use fes_sim::agents::facilities::{FacilityTable, OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::private_banks::term::{self, TermBuckets};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    AgentTable, BankState, BondTable, GroupTable, LoanTable, NpcLoanTable, PlayerState,
};
use fes_sim::commands::facility::FoundCompany;
use fes_sim::economy::credibility::{update_credibility, Credibility};
use fes_sim::economy::credibility_math::{bond_spread, relieved_spread, weekly_spread};
use fes_sim::economy::national_credibility::{
    count_entrusted, entrusts_at, keep_level, move_custody, player_debt,
    update_national_credibility, GroupDebts, GroupDeposits,
};
use fes_sim::replay::{replay_turn, replay_turn_with, StepFile};
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::office::{office_table, Period, Table};
use fes_sim::stats::visibility::EconomicActor;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{
    Module, SimBuilder, SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System,
};
use std::sync::{Arc, Mutex};

const NATION: usize = 1;

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn config(sim: &Simulation) -> std::sync::Arc<fes_data::database::GameDatabase> {
    std::sync::Arc::clone(&sim.context().services.database)
}

/// Sets the group's cash to `keep + spare` by a journal transfer with the households of its node.
fn set_spare(sim: &mut Simulation, g: usize, spare: i64) {
    let db = config(sim);
    let world = &mut sim.context_mut().world;
    let target = keep_level(world, &db.config, g) + spare;
    let (cash, node) = {
        let groups = world.get::<GroupTable>();
        (groups.cash[g], groups.node[g])
    };
    let (from, to, coins) = if cash > target {
        (
            Account::Group(g as i32),
            Account::Households(node),
            cash - target,
        )
    } else {
        (
            Account::Households(node),
            Account::Group(g as i32),
            target - cash,
        )
    };
    assert_eq!(transfer(world, from, to, coins, TransferKind::Wage), coins);
    assert_eq!(world.get::<GroupTable>().cash[g], target);
}

/// One weekly move with `placing` for group `g`; what each group paid in.
fn weekly_move(sim: &mut Simulation, g: usize, placing: i64) -> Vec<i64> {
    let db = config(sim);
    let nation = NATION as i32;
    let placing = vec![(Account::Group(g as i32), nation, placing)];
    let deposits = GroupDeposits::of(sim.world());
    let world = &mut sim.context_mut().world;
    move_custody(world, &db.config, &placing, &deposits)
}

/// The share `count_entrusted` adds this week for the nation.
fn weeks_share(sim: &mut Simulation, nation: usize) -> i64 {
    let db = config(sim);
    let before = cred(sim).entrusted_sum[nation];
    let deposits = GroupDeposits::of(sim.world());
    count_entrusted(&mut sim.context_mut().world, &db.config, &deposits);
    cred(sim).entrusted_sum[nation] - before
}

fn new_year(sim: &mut Simulation) {
    let db = config(sim);
    update_credibility(&mut sim.context_mut().world, &db.config);
    update_national_credibility(&mut sim.context_mut().world, &db.config);
}

/// A group at `NATION` with `spare` over its keep level and its claim set to `held`.
fn group_with(sim: &mut Simulation, spare: i64, held: i64) -> usize {
    let g = entrusting_group(sim, NATION);
    set_spare(sim, g, spare + held);
    if held > 0 {
        give_claim(sim, g, NATION, held);
    }
    g
}

/// A facility the group runs, if any.
fn facility_of(sim: &Simulation, g: usize) -> Option<usize> {
    let f = sim.world().get::<FacilityTable>();
    (0..f.count()).find(|&i| f.group[i] == g as i32 && f.owner[i] == OWNER_NPC)
}

#[test]
fn custody_starts_empty_and_the_figure_at_zero() {
    let mut sim = build_sample(&[]);
    let db = config(&sim);
    for turn in 0..52 {
        let c = cred(&sim);
        assert!(c.national.iter().all(|&n| n == 0), "turn {turn}");
        assert!(c.custody_share.iter().all(|&n| n == 0), "turn {turn}");
        let bank = sim.world().get::<BankState>();
        assert!(bank.group_custody.iter().all(|&c| c == 0), "turn {turn}");
        let spread = bond_spread(c.fiscal[0], db.config.credibility.bond_spread_permille);
        let rate = db.config.state_bond_interest;
        let plain = rate.mul_int(5200) / 52 + weekly_spread(5200, spread);
        assert_eq!(weekly_accrual(sim.world(), &db.config, !0, 5200), plain);
        sim.step().expect("step");
    }
}

#[test]
fn custody_is_the_sum_of_its_holders_claims() {
    let mut sim = build_sample(&[]);
    let mut seen = 0;
    for turn in 0..104 {
        cred_mut(&mut sim).custody_share.fill(500);
        sim.step().expect("step");
        assert_full_reserve(&sim, &format!("turn {turn}"));
        assert_conserved(&sim, &format!("turn {turn}"));
        seen = seen.max(
            sim.world()
                .get::<BankState>()
                .group_custody
                .iter()
                .sum::<i64>(),
        );
    }
    assert!(seen > 0, "some group entrusted coins");
}

/// The bank week alone (`PrivateBankSystem`, so `npc_deposits`): what group `g` paid into custody
/// and into time deposits.
fn bank_week(sim: &mut Simulation, g: usize) -> (i64, i64) {
    let start = sim.world().journal.records().len();
    PrivateBankSystem
        .execute(sim.context_mut())
        .expect("the banks' week");
    let me = Account::Group(g as i32);
    let records = records_since(sim, start);
    let paid = |to: &dyn Fn(Account) -> bool| -> i64 {
        records
            .iter()
            .filter(|r| r.0 == me && to(r.1) && r.3 == TransferKind::Deposit)
            .map(|r| r.2)
            .sum()
    };
    (
        paid(&|a| a == Account::NationalCustody(NATION as i32)),
        paid(&|a| matches!(a, Account::BankTerm(_))),
    )
}

#[test]
fn group_pays_in_at_the_pace_of_its_placing() {
    // Through `npc_deposits`: the week's placing is split between custody and the time deposit.
    for (spare, held, custody) in [(100_000, 0, None), (55_000, 45_000, Some(5000))] {
        let mut sim = build_sample(&[]);
        cred_mut(&mut sim).custody_share.fill(500);
        let g = group_with(&mut sim, spare, held);
        let placing = config(&sim).config.bond_buy_share.mul_int(spare);
        assert!(placing > 0, "the group places something");
        let (paid, term) = bank_week(&mut sim, g);
        assert!(paid > 0, "spare {spare}: custody is paid first");
        if let Some(custody) = custody {
            assert_eq!(
                paid,
                custody.min(placing),
                "spare {spare}: up to the target"
            );
        }
        assert_eq!(
            paid + term,
            placing,
            "spare {spare}: the rest goes to time deposits"
        );
        assert_eq!(claim(&sim, g), (held + paid, NATION as i32));
        assert_full_reserve(&sim, "after the bank week");
    }
}

#[test]
fn group_over_its_target_takes_out_at_once() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    let g = group_with(&mut sim, 300, 700);
    assert_eq!(weekly_move(&mut sim, g, 0)[g], 0);
    assert_eq!(claim(&sim, g).0, 500);
    assert_full_reserve(&sim, "after the move");
}

#[test]
fn a_short_group_takes_custody_back_first() {
    for (share, left) in [(1000, 670), (715, 500)] {
        let mut sim = build_sample(&[]);
        cred_mut(&mut sim).custody_share.fill(share);
        let g = group_with(&mut sim, 0, 700);
        set_spare(&mut sim, g, -30);
        assert_eq!(weekly_move(&mut sim, g, 100)[g], 0, "share {share}");
        assert_eq!(claim(&sim, g).0, left, "share {share}");
    }
}

/// A bucket at `NATION`'s banks with idle coins, after a week of deposits.
fn bucket_at_nation(sim: &Simulation) -> usize {
    let (buckets, banks) = (
        sim.world().get::<TermBuckets>(),
        sim.world().get::<PrivateBanks>(),
    );
    (0..buckets.count())
        .find(|&b| banks.nation_of(buckets.bank[b]) == NATION as i32 && buckets.idle[b] > 0)
        .expect("a bucket at the nation")
}

#[test]
fn loss_raises_the_custody_share_next_year() {
    let shares: Vec<i64> = [false, true]
        .into_iter()
        .map(|lose| {
            let mut sim = build_sample(&[]);
            sim.step().expect("a week of deposits");
            if lose {
                // A loss of lent principal, booked by `term::lose` as the bank books it.
                let b = bucket_at_nation(&sim);
                let world = &mut sim.context_mut().world;
                let buckets = world.get_mut::<TermBuckets>();
                let amount = buckets.idle[b].min(10);
                buckets.idle[b] -= amount;
                buckets.lent[b] += amount;
                let before = world.get::<Credibility>().term_written_off[NATION];
                term::lose(world, b as i32, amount);
                assert_eq!(
                    world.get::<Credibility>().term_written_off[NATION],
                    before + amount
                );
            }
            // An average principal of 1 a week: any loss outweighs the best rate.
            let c = cred_mut(&mut sim);
            c.entrusted_weeks.fill(52);
            c.term_principal_sum.fill(52);
            new_year(&mut sim);
            let share = cred(&sim).custody_share[NATION];
            if lose {
                // Coins move into custody in year 2.
                let g = group_with(&mut sim, 1000, 0);
                assert!(weekly_move(&mut sim, g, 100)[g] > 0);
            }
            share
        })
        .collect();
    assert_eq!(shares[1], 1000);
    assert!(shares[0] < shares[1]);
}

#[test]
fn arrears_drain_custody_at_the_flight_pace() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(1000);
    let g = group_with(&mut sim, 1000, 1000);
    cred_mut(&mut sim).behind_now[NATION] = 1;
    for left in [750, 563, 423] {
        assert_eq!(weekly_move(&mut sim, g, 100)[g], 0, "nothing is paid in");
        assert_eq!(claim(&sim, g).0, left);
    }
}

#[test]
fn arrears_lower_the_years_figure() {
    let figure = |behind: bool| {
        let mut sim = build_sample(&[]);
        cred_mut(&mut sim).custody_share.fill(1000);
        without_spare_coins(&mut sim, NATION);
        let g = group_with(&mut sim, 0, 1000);
        for week in 0..52 {
            cred_mut(&mut sim).behind_now[NATION] = u8::from(behind && week >= 10);
            weekly_move(&mut sim, g, 0);
            weeks_share(&mut sim, NATION);
        }
        new_year(&mut sim);
        cred(&sim).national[NATION]
    };
    assert!(figure(true) < figure(false));
}

#[test]
fn debasement_leaves_the_custody_share_alone() {
    let share = |fineness: i32| {
        let mut sim = build_sample(&[]);
        let c = cred_mut(&mut sim);
        c.fineness.fill(fineness);
        c.entrusted_weeks.fill(52);
        new_year(&mut sim);
        cred(&sim).custody_share.clone()
    };
    assert_eq!(share(900), share(1000));
}

#[test]
fn borrowed_custody_adds_nothing() {
    let mut sim = build_sample(&[]);
    let g = group_with(&mut sim, 1000, 0);
    let other = (0..sim.world().get::<GroupTable>().count())
        .find(|&o| o != g && entrusts_at(sim.world(), o) == Some(NATION as i32))
        .expect("a second group");
    set_spare(&mut sim, other, 1000);
    give_claim(&mut sim, other, NATION, 400);
    let before = weeks_share(&mut sim, NATION);
    let f = facility_of(&sim, g).expect("a facility of the group");
    sim.context_mut()
        .world
        .get_mut::<NpcLoanTable>()
        .add(f as i32, NATION as i32, 300, 10);
    give_claim(&mut sim, g, NATION, 300);
    assert_eq!(
        weeks_share(&mut sim, NATION),
        before,
        "a group's borrowed custody"
    );
    sim.context_mut()
        .world
        .get_mut::<LoanTable>()
        .add(NATION as i32, 300, 10);
    set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, 300);
    assert_full_reserve(&sim, "the player's deposit beside the claims");
    assert_eq!(
        weeks_share(&mut sim, NATION),
        before,
        "the player's borrowed custody"
    );
}

#[test]
fn debt_is_netted_at_its_principal() {
    // E5, E6: a loan's interest is not debt netted from custody; a merchant row counts for its group.
    let mut sim = build_sample(&[]);
    without_spare_coins(&mut sim, NATION);
    let g = group_with(&mut sim, 1000, 0);
    let f = facility_of(&sim, g).expect("a facility of the group");
    let a = (0..sim.world().get::<AgentTable>().count())
        .next()
        .expect("a merchant row");
    sim.context_mut().world.get_mut::<AgentTable>().group[a] = g as i32;
    let lender = NATION as i32;
    let world = &mut sim.context_mut().world;
    let loans = world.get_mut::<NpcLoanTable>();
    loans.add(f as i32, lender, 300, 10);
    loans.add(merchant_borrower(a as i32), lender, 200, 10);
    let n = loans.count();
    for (l, interest) in [(n - 2, 60), (n - 1, 20)] {
        loans.interest[l] = interest;
    }
    assert_eq!(GroupDebts::of(sim.world()).at(g, lender), 240 + 180);
    let loans = sim.context_mut().world.get_mut::<LoanTable>();
    loans.add(lender, 300, 10);
    let l = loans.count() - 1;
    loans.interest[l] = 45;
    assert_eq!(player_debt(sim.world(), lender), 255);
    // A claim under its principal debt counts nothing; one over it counts the rest.
    let before = weeks_share(&mut sim, NATION);
    give_claim(&mut sim, g, NATION, 420);
    assert_eq!(weeks_share(&mut sim, NATION), before);
    let netted = cred(&sim).debt_netted_sum[NATION];
    give_claim(&mut sim, g, NATION, 100);
    assert!(weeks_share(&mut sim, NATION) > before);
    assert_eq!(cred(&sim).debt_netted_sum[NATION] - netted, 420);
}

const SPIKE: i64 = 1_000_000_000_000;

#[test]
fn a_player_spike_moves_the_year_by_one_capped_week() {
    // The player pays in a huge sum in the year's last week and takes it out in week 1.
    let figure = |spike: bool| {
        let mut sim = build_sample(&[]);
        group_with(&mut sim, 600, 400);
        let mut last = (0, 0, 0);
        for week in 0..52 {
            let deposit = if spike && week == 51 { SPIKE } else { 0 };
            set_deposit(
                sim.context_mut().world.get_mut::<BankState>(),
                NATION,
                deposit,
            );
            assert_full_reserve(&sim, &format!("week {week}"));
            let (cut, counted) = (
                cred(&sim).player_cut_sum[NATION],
                cred(&sim).player_custody_sum[NATION],
            );
            let share = weeks_share(&mut sim, NATION);
            if week == 51 {
                let c = cred(&sim);
                last = (
                    share,
                    c.player_cut_sum[NATION] - cut,
                    c.player_custody_sum[NATION] - counted,
                );
            }
        }
        new_year(&mut sim);
        set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, 0);
        assert_full_reserve(&sim, "withdrawn in week 1");
        (cred(&sim).national[NATION], last)
    };
    let ((with, (spiked, cut, counted)), (without, (plain, _, _))) = (figure(true), figure(false));
    // The cap holds the counted part to the largest group's placeable money.
    assert!(counted > 0 && cut > 0, "the cap cut the spike");
    assert_eq!(counted + cut, SPIKE);
    assert!(spiked < 1000, "a capped week is not a full week");
    assert!(with >= without);
    assert!(with - without <= (spiked - plain + 51) / 52);
}

#[test]
fn the_player_never_lowers_the_figure() {
    let mut sim = build_sample(&[]);
    without_spare_coins(&mut sim, NATION);
    group_with(&mut sim, 600, 400);
    let groups_alone = weeks_share(&mut sim, NATION);
    assert!((1..1000).contains(&groups_alone));
    // A player company with spare cash and nothing in custody is no group that may entrust: its
    // idle cash is not placeable money.
    player_at_branch(&mut sim, NATION);
    found_player_company(&mut sim);
    let company = {
        let groups = sim.world().get::<GroupTable>();
        (0..groups.count())
            .find(|&g| groups.is_player[g] != 0)
            .expect("the player's company")
    };
    let db = config(&sim);
    let world = &mut sim.context_mut().world;
    let cash = keep_level(world, &db.config, company) + 5000;
    let (wallet, purse) = (
        Account::BankReserve(NATION as i32),
        Account::Group(company as i32),
    );
    let short = cash - world.get::<GroupTable>().cash[company];
    assert_eq!(
        transfer(world, wallet, purse, short, TransferKind::Transfer),
        short
    );
    assert_eq!(entrusts_at(sim.world(), company), None);
    assert_eq!(weeks_share(&mut sim, NATION), groups_alone);
    for deposit in [0, 1, 100, 400, 5000, SPIKE] {
        set_deposit(
            sim.context_mut().world.get_mut::<BankState>(),
            NATION,
            deposit,
        );
        assert_full_reserve(&sim, &format!("deposit {deposit}"));
        let share = weeks_share(&mut sim, NATION);
        assert!(share >= groups_alone, "deposit {deposit}: {share}");
        if deposit == SPIKE {
            assert!(share > groups_alone, "a capped deposit raises the share");
        }
    }
    // Debt at the national bank as large as the deposit leaves the groups' figure.
    sim.context_mut()
        .world
        .get_mut::<LoanTable>()
        .add(NATION as i32, 5000, 10);
    set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, 5000);
    assert_eq!(weeks_share(&mut sim, NATION), groups_alone);
}

#[test]
fn player_alone_adds_nothing() {
    // Review Focus 6: with no group that may entrust, the cap is 0.
    let mut sim = build_sample(&[]);
    let groups = sim.world().get::<GroupTable>().count();
    for g in 0..groups {
        if entrusts_at(sim.world(), g) == Some(NATION as i32) {
            sim.context_mut().world.get_mut::<GroupTable>().kind[g] = KIND_CLOSED_COMPANY;
        }
    }
    set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, 5000);
    assert_full_reserve(&sim, "the player's deposit alone");
    assert_eq!(weeks_share(&mut sim, NATION), 0);
    assert_eq!(cred(&sim).player_cut_sum[NATION], 5000);
}

#[test]
fn full_national_credibility_halves_the_spread() {
    // Served by the credit system: the interest it pays on a state bond of face 5200.
    let paid = |national: i64| {
        let mut sim = build_sample(&[]);
        let c = cred_mut(&mut sim);
        c.fiscal[0] = 500;
        c.national[0] = national;
        served_interest(&mut sim, !0, 5200)
    };
    assert_eq!(paid(1000), 6);
    assert_eq!(paid(0), 9);
}

#[test]
fn coin_and_fiscal_credibility_read_no_custody() {
    let figures = |claims: bool| {
        let mut sim = build_sample(&[]);
        if claims {
            group_with(&mut sim, 0, 900);
        }
        new_year(&mut sim);
        let c = cred(&sim);
        (
            c.base.clone(),
            c.bonus.clone(),
            c.fiscal.clone(),
            c.coin(NATION),
        )
    };
    assert_eq!(figures(true), figures(false));
}

/// The custody coins the national bank took for overdue loans this turn.
fn set_off(sim: &Simulation) -> i64 {
    let custody = Account::NationalCustody(NATION as i32);
    let wallet = Account::BankReserve(NATION as i32);
    sim.world()
        .journal
        .records()
        .iter()
        .filter(|e| {
            e.kind == TransferKind::CollateralSeizure && e.payer == custody && e.payee == wallet
        })
        .map(|e| e.amount)
        .sum()
}

#[test]
fn an_overdue_national_loan_takes_the_groups_claim_first() {
    for (held, lender, taken, seized) in [
        (500, NATION as i32, 300, false),
        (100, NATION as i32, 100, true),
        (500, -1, 0, true),
    ] {
        let mut sim = build_sample(&[]);
        cred_mut(&mut sim).custody_share.fill(1000);
        let g = group_with(&mut sim, 1000, held);
        let f = facility_of(&sim, g).expect("a facility of the group");
        // A private lender's loan: the first private bank of the nation.
        let lender = if lender >= 0 {
            lender
        } else {
            !sim.world()
                .get::<fes_sim::agents::PrivateBanks>()
                .of_nation(NATION as i32)[0]
        };
        let grace = config(&sim).config.loan_grace_weeks;
        let world = &mut sim.context_mut().world;
        world.get_mut::<FacilityTable>().cash[f] = NO_CASH;
        let loans = world.get_mut::<NpcLoanTable>();
        loans.add(f as i32, lender, 300, 300);
        let l = loans.count() - 1;
        loans.overdue_weeks[l] = grace + 5;
        loans.due[l] = 300;
        sim.step().expect("step");
        assert_eq!(set_off(&sim), taken, "claim {held}, lender {lender}");
        let owner = sim.world().get::<FacilityTable>().owner[f];
        assert_eq!(owner == OWNER_BANK, seized, "claim {held}, lender {lender}");
        assert_full_reserve(&sim, "after the set-off");
    }
}

#[test]
fn a_claim_at_another_nation_goes_home() {
    // Review Focus 7, on a continent with two nations: the claim comes home whole in one week.
    let mut sim = build_two_nations(&[]);
    let s = &sim.context().services;
    let (nodes, seats) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    let continent = |n: i32| nodes.continent[seats.nation_node(nodes, n) as usize];
    let nations = seats.nation_count(nodes);
    let (home, away) = (0..nations)
        .flat_map(|a| (0..nations).map(move |b| (a, b)))
        .find(|&(a, b)| {
            a != b
                && continent(a) == continent(b)
                && (0..sim.world().get::<GroupTable>().count())
                    .any(|g| entrusts_at(sim.world(), g) == Some(a))
        })
        .expect("two nations on one continent");
    cred_mut(&mut sim).custody_share.fill(1000);
    let g = entrusting_group(&sim, home as usize);
    set_spare(&mut sim, g, 2000);
    give_claim(&mut sim, g, away as usize, 500);
    let db = config(&sim);
    let move_week = |sim: &mut Simulation| {
        let placing = vec![(Account::Group(g as i32), home, 100)];
        let deposits = GroupDeposits::of(sim.world());
        let world = &mut sim.context_mut().world;
        move_custody(world, &db.config, &placing, &deposits)[g]
    };
    assert_eq!(move_week(&mut sim), 0, "nothing is paid in at home");
    assert_eq!(claim(&sim, g), (0, -1));
    assert_eq!(move_week(&mut sim), 100, "paid in once it is empty");
    assert_eq!(claim(&sim, g), (100, home));
    assert_full_reserve(&sim, "after going home");
    assert_conserved(&sim, "after going home");
}

#[test]
fn the_spread_uses_the_new_figure_from_the_second_week() {
    // The debt is served first in the week, and the mint fixes the year's figure later in the same
    // turn: the new year's own turn still pays last year's spread, the next turn the new one.
    let mut sim = build_sample(&[]);
    while sim.turn() < 52 {
        sim.step().expect("step");
    }
    let c = cred_mut(&mut sim);
    c.entrusted_sum.fill(52 * 1000);
    c.entrusted_weeks.fill(52);
    c.fiscal.fill(500);
    let spread_now = |sim: &Simulation| {
        let (c, rules) = (cred(sim), &config(sim).config.credibility);
        let spread = bond_spread(c.fiscal[0], rules.bond_spread_permille);
        relieved_spread(spread, c.national[0], rules.custody_spread_relief_permille)
    };
    let owed = |sim: &Simulation, face: i64, spread: i64| {
        config(sim).config.state_bond_interest.mul_int(face) / 52 + weekly_spread(face, spread)
    };
    let old = spread_now(&sim);
    let first = state_interest_to_player(&mut sim, 0, 5200, |sim| {
        sim.step().expect("new year");
    });
    assert_eq!(cred(&sim).national[0], 1000);
    let new = spread_now(&sim);
    assert!(new > 0, "the fiscal credit is not full");
    let permille = config(&sim).config.credibility.bond_spread_permille;
    let unrelieved = bond_spread(cred(&sim).fiscal[0], permille);
    assert!(weekly_spread(5200, new) < weekly_spread(5200, unrelieved));
    assert_eq!(first, owed(&sim, 5200, old));
    assert_ne!(first, owed(&sim, 5200, new));

    let bonds = sim.world().get::<BondTable>();
    let row = (0..bonds.count())
        .find(|&r| bonds.issuer[r] == !0 && bonds.holder[r] == BOND_PLAYER_HOLDER)
        .expect("the bond");
    let face = bonds.face[row];
    sim.step().expect("the second week");
    let second = interest_to_player(&sim, 0) - first;
    assert_eq!(second, owed(&sim, face, new));
    assert_ne!(second, owed(&sim, face, old));
}

#[test]
fn claims_are_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    group_with(&mut sim, 1000, 300);
    sim.step().expect("step");
    let s = &sim.context().services;
    let mut loaded =
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).expect("load");
    for _ in 0..3 {
        sim.step().expect("step");
        loaded.step().expect("step");
    }
    assert_eq!(sim.world_hash(), loaded.world_hash());
    // A version 6 section (no claim) loads with no group claim.
    use fes_core::io::{DotNetReader, DotNetWriter};
    use fes_sim::world::Component;
    let mut bank = sim.world().get::<BankState>().clone();
    bank.group_custody.fill(0);
    bank.group_custody_nation.fill(-1);
    bank.national_custody[0] = 1;
    assert_eq!(bank.version(), 6);
    let mut w = DotNetWriter::new(Vec::new());
    bank.write(&mut w);
    let mut back = sim.world().get::<BankState>().clone();
    let bytes = w.into_inner();
    back.read(&mut DotNetReader::new(&bytes), 6)
        .expect("version 6");
    assert!(back.group_custody.is_empty() && back.group_custody_nation.is_empty());
    assert_eq!(back.claims_at(NATION), Some(0));
    // Version 7 is written only while a claim exists: one with empty claim columns is refused.
    let mut w = DotNetWriter::new(bytes.clone());
    let _ = w.write_i32(0);
    let _ = w.write_i32(0);
    assert!(back
        .read(&mut DotNetReader::new(&w.into_inner()), 7)
        .is_err());
    // So is one whose claims are all 0.
    let mut w = DotNetWriter::new(bytes);
    let _ = w.write_i32(2);
    let _ = (w.write_i64(0), w.write_i64(0));
    let _ = w.write_i32(2);
    let _ = (w.write_i32(-1), w.write_i32(-1));
    assert!(back
        .read(&mut DotNetReader::new(&w.into_inner()), 7)
        .is_err());
    // A whole save with no claim loads with both columns at the group table's length.
    let mut sim = build_sample(&[]);
    sim.step().expect("step");
    let s = &sim.context().services;
    let loaded =
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).expect("load");
    let groups = loaded.world().get::<GroupTable>().count();
    let bank = loaded.world().get::<BankState>();
    assert_eq!(bank.group_custody, vec![0; groups]);
    assert_eq!(bank.group_custody_nation, vec![-1; groups]);
    assert_eq!(bank, sim.world().get::<BankState>());
}

#[test]
fn claim_columns_follow_the_group_table_from_turn_0() {
    // A new world holds its claim columns at the group table's length, as a loaded one does.
    let sim = build_sample(&[]);
    assert_eq!(sim.turn(), 0);
    let groups = sim.world().get::<GroupTable>().count();
    let bank = sim.world().get::<BankState>().clone();
    assert_eq!(bank.group_custody, vec![0; groups]);
    assert_eq!(bank.group_custody_nation, vec![-1; groups]);
    let s = &sim.context().services;
    let loaded =
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).expect("load");
    assert_eq!(loaded.world().get::<BankState>(), &bank);
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

fn company_at_the_player(sim: &Simulation) -> FoundCompany {
    FoundCompany {
        headquarters: sim.world().get::<PlayerState>().node,
        focus: GuidanceAxis::Trade as u8,
        cost: 0,
    }
}

/// Plays into year 2 until some group holds a custody claim.
fn step_to_the_first_claim(sim: &mut Simulation) {
    let held = |sim: &Simulation| {
        let bank = sim.world().get::<BankState>();
        bank.group_custody.iter().any(|&coins| coins > 0)
    };
    while !held(sim) {
        assert!(sim.turn() < 60, "a group entrusts early in year 2");
        sim.step().expect("step");
    }
    assert!(sim.turn() > 52);
}

#[test]
fn a_previewed_company_leaves_the_claim_columns_alone() {
    // A preview restores `agents.banks` before `agents.groups`: the columns must not keep the
    // previewed group's row, or the first save with a claim (year 2) does not load.
    let mut sim = build_sample(&[]);
    sim.step().expect("step");
    let found = company_at_the_player(&sim);
    let (bytes, bank) = (sim.save(), sim.world().get::<BankState>().clone());
    let groups = sim.world().get::<GroupTable>().count();
    assert_eq!(sim.preview_queued(&found).error, None);
    assert_eq!(sim.world().get::<GroupTable>().count(), groups);
    assert_eq!(sim.world().get::<BankState>(), &bank, "nothing changes");
    assert_eq!(sim.save(), bytes, "nothing changes");
    step_to_the_first_claim(&mut sim);
    let s = &sim.context().services;
    let loaded = Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
        .expect("a save with a claim loads after a preview");
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

/// The `agents.banks` and `agents.groups` sections, the bank and the group count of a world with
/// or without one more group and with or without a claim.
fn claim_state(grown: bool, held: bool) -> (Simulation, [RawSection; 2], BankState, usize) {
    let mut sim = build_sample(&[]);
    if held {
        group_with(&mut sim, 0, 500);
    }
    if grown {
        let world = &mut sim.context_mut().world;
        let node = world.get::<GroupTable>().node[0];
        world
            .get_mut::<GroupTable>()
            .add(KIND_CLOSED_COMPANY, node, -1, 0, false);
        let groups = world.get::<GroupTable>().count();
        world.get_mut::<BankState>().sync_claims(groups);
    }
    let section = |key: &str| {
        let all = sim.world().sections();
        all.into_iter().find(|s| s.key == key).expect("the section")
    };
    let sections = [section("agents.banks"), section("agents.groups")];
    let bank = sim.world().get::<BankState>().clone();
    let groups = sim.world().get::<GroupTable>().count();
    (sim, sections, bank, groups)
}

#[test]
fn claim_columns_fit_the_group_table_after_any_section_restore() {
    // From every state to every state, in both orders of the two sections: the columns end at
    // exactly the restored group table's length, with the restored claims.
    let states = [(false, false), (false, true), (true, false), (true, true)];
    for from in states {
        for to in states {
            restore_and_check(from, to, [0, 1]);
            restore_and_check(from, to, [1, 0]);
        }
    }
}

fn restore_and_check(from: (bool, bool), to: (bool, bool), order: [usize; 2]) {
    let (mut sim, ..) = claim_state(from.0, from.1);
    let (_, sections, bank, groups) = claim_state(to.0, to.1);
    let what = format!("{from:?} to {to:?} in order {order:?}");
    for i in order {
        let world = &mut sim.context_mut().world;
        world.load_section(&sections[i]).expect("one section");
    }
    assert_eq!(sim.world().get::<GroupTable>().count(), groups, "{what}");
    assert_eq!(sim.world().get::<BankState>(), &bank, "{what}");
    assert_eq!(bank.group_custody.len(), groups, "{what}");
    assert_eq!(bank.group_custody_nation.len(), groups, "{what}");
}

#[test]
fn a_claim_past_the_group_table_is_kept_and_refused() {
    // A claim is never dropped with its row: the custody check refuses the state instead.
    let (_, [_, fewer_groups], _, groups) = claim_state(false, false);
    let (mut sim, ..) = claim_state(true, false);
    let bank = sim.context_mut().world.get_mut::<BankState>();
    bank.group_custody[groups] = 500;
    bank.group_custody_nation[groups] = NATION as i32;
    let before = bank.clone();
    let world = &mut sim.context_mut().world;
    world.load_section(&fewer_groups).expect("one section");
    assert_eq!(sim.world().get::<GroupTable>().count(), groups);
    assert_eq!(sim.world().get::<BankState>(), &before);
    let s = &sim.context().services;
    let refused = Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save());
    let error = refused.err().expect("the state is refused").to_string();
    assert!(error.contains("coins in national custody"), "{error}");
}

/// Publishes one event in the finance phase, whose handler founds a company, and looks at the
/// claim columns in the next phase.
struct FoundingEvent(Arc<Mutex<Vec<(usize, usize)>>>);
struct Publish;
struct Look(Arc<Mutex<Vec<(usize, usize)>>>);

#[derive(Clone, Copy, Debug)]
struct Founded;

impl Module for FoundingEvent {
    fn id(&self) -> &'static str {
        "test.founding"
    }
    fn requires(&self) -> &[&'static str] {
        &["agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(Publish))?;
        b.add_system(Box::new(Look(Arc::clone(&self.0))))
    }
}

impl System for Publish {
    fn id(&self) -> &'static str {
        "test.publish"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
    fn order(&self) -> i32 {
        i32::MAX
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.events.publish(Founded);
        Ok(())
    }
}

impl System for Look {
    fn id(&self) -> &'static str {
        "test.look"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Guidance
    }
    fn order(&self) -> i32 {
        i32::MIN
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let groups = ctx.world.get::<GroupTable>().count();
        let columns = ctx.world.get::<BankState>().group_custody.len();
        self.0.lock().unwrap().push((groups, columns));
        Ok(())
    }
}

#[test]
fn a_group_an_event_handler_adds_has_a_claim_row_in_the_next_phase() {
    let seen: Arc<Mutex<Vec<(usize, usize)>>> = Arc::default();
    let source = sample_config(&[]);
    let mut sim = SimulationBuilder::from_data(&source, 42)
        .expect("builder")
        .add_module(Box::new(FoundingEvent(Arc::clone(&seen))))
        .expect("module")
        .build()
        .expect("build");
    let before = sim.world().get::<GroupTable>().count();
    sim.context_mut().events.subscribe::<Founded>(|_, ctx| {
        add_company(ctx);
        Ok(())
    });
    sim.step().expect("step");
    let seen = seen.lock().unwrap();
    let (groups, columns) = seen[0];
    assert!(groups > before, "the handler added a group");
    assert_eq!(columns, groups);
}

#[test]
fn a_turn_that_adds_a_group_beside_a_claim_replays() {
    // The claim columns follow the group table at every recorded step, not only at the turn's end.
    let mut sim = build_sample(&[]);
    step_to_the_first_claim(&mut sim);
    let groups = sim.world().get::<GroupTable>().count();
    sim.queue(Box::new(company_at_the_player(&sim)));
    let step = StepFile::record(&mut sim).expect("record");
    let added = step.records.iter().find(|r| {
        r.label == "system:core.commands" && r.sections.iter().any(|s| s.key == "agents.groups")
    });
    assert!(added.is_some(), "the company is founded mid-turn");
    assert!(sim.world().get::<GroupTable>().count() > groups);
    let s = &sim.context().services;
    let report = replay_turn(&step, &s.database, &s.map, &[]).expect("replay");
    assert_eq!(report.first_difference(), None);
}

/// A system that founds a company each week.
struct Founder;

impl Module for Founder {
    fn id(&self) -> &'static str {
        "test.founder"
    }
    fn requires(&self) -> &[&'static str] {
        &["agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(Founder))
    }
}

impl System for Founder {
    fn id(&self) -> &'static str {
        "test.founder"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        add_company(ctx);
        Ok(())
    }
}

fn add_company(ctx: &mut SimContext) {
    let groups = ctx.world.get_mut::<GroupTable>();
    let node = groups.node[0];
    groups.add(KIND_CLOSED_COMPANY, node, -1, 0, false);
}

#[test]
fn a_system_that_adds_a_group_replays_alone() {
    // The replay runs the system itself: the claim columns follow as they do in a turn.
    let with = |b: SimulationBuilder| b.add_module(Box::new(Founder)).expect("module");
    let source = sample_config(&[]);
    let builder = SimulationBuilder::from_data(&source, 42).expect("builder");
    let mut sim = with(builder).build().expect("build");
    let step = StepFile::record(&mut sim).expect("record");
    let s = &sim.context().services;
    let ported = ["test.founder", "agents.banks"];
    let report = replay_turn_with(&step, &s.database, &s.map, &ported, with).expect("replay");
    assert_eq!(report.first_difference(), None);
    assert_eq!(report.timings.len(), ported.len());
}

#[test]
fn every_group_is_visited_each_week() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    let g = group_with(&mut sim, 0, 800);
    let db = config(&sim);
    let deposits = GroupDeposits::of(sim.world());
    move_custody(&mut sim.context_mut().world, &db.config, &[], &deposits);
    assert_eq!(claim(&sim, g).0, 400);
    // Without 52-week deposits the move still runs, at the head of the deposits.
    let mut sim = build_sample(&["bank.term_weeks,26"]);
    let g = group_with(&mut sim, 0, 800);
    sim.step().expect("step");
    assert_eq!(claim(&sim, g).0, 0, "share 0 in the first year");
}

#[test]
fn a_group_that_may_no_longer_entrust_takes_its_claim_out() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(1000);
    let g = group_with(&mut sim, 1000, 600);
    sim.context_mut().world.get_mut::<GroupTable>().kind[g] = KIND_CLOSED_COMPANY;
    weekly_move(&mut sim, g, 0);
    assert_eq!(claim(&sim, g), (0, -1));
    assert_full_reserve(&sim, "after the closure");
}

#[test]
fn a_save_with_a_bad_claim_is_refused() {
    let load = |sim: &Simulation| {
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
    };
    let spoil: [fn(&mut BankState, usize); 9] = [
        |b, g| {
            b.group_custody[g] = -1;
        },
        |b, g| {
            b.group_custody_nation[g] = b.reserve.len() as i32;
        },
        |b, _| {
            b.player_deposit[NATION] = -1;
        },
        |b, _| {
            b.group_custody.pop();
            b.group_custody_nation.pop();
        },
        // No coins held at a nation, or coins at no nation.
        |b, g| {
            b.group_custody_nation[g + 1] = NATION as i32;
        },
        |b, g| {
            b.group_custody_nation[g] = -2;
        },
        // Longer than the group table.
        |b, _| {
            b.group_custody.push(0);
            b.group_custody_nation.push(-1);
        },
        // Two claims whose sum does not fit: refused, not wrapped.
        |b, g| {
            b.group_custody[g] = i64::MAX;
            b.group_custody[g + 1] = i64::MAX;
            b.group_custody_nation[g + 1] = NATION as i32;
            b.national_custody[NATION] = i64::MAX;
        },
        // Custody short of the claims.
        |b, _| {
            b.national_custody[NATION] -= 1;
        },
    ];
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        let g = group_with(&mut sim, 0, 500);
        assert!(load(&sim).is_ok(), "the unspoiled save loads");
        let groups = sim.world().get::<GroupTable>().count();
        assert!(g + 1 < groups, "the group is not the last");
        spoil(sim.context_mut().world.get_mut::<BankState>(), g);
        assert!(load(&sim).is_err(), "spoil {i}");
    }
}

#[test]
fn deposit_evidence_reconciles_with_group_claims() {
    // Blocker 1 of the review: the group claims move through the deposit evidence. Two years with
    // a custody share forced up; every quarter of year 1 and the first of year 2, each nation.
    let mut sim = build_sample(&[]);
    let mut custody_at_close = Vec::new();
    let mut paid_in = 0;
    while sim.turn() <= 64 {
        cred_mut(&mut sim).custody_share.fill(500);
        let turn = sim.turn();
        sim.step().expect("step");
        if turn % 13 == 12 {
            let bank = sim.world().get::<BankState>();
            custody_at_close.push((turn, bank.national_custody.clone()));
        }
        paid_in = paid_in.max(
            sim.world()
                .get::<BankState>()
                .group_custody
                .iter()
                .sum::<i64>(),
        );
    }
    assert!(paid_in > 0, "groups entrusted coins");
    let lag = config(&sim).config.statistics_publish_lag_weeks;
    for _ in 0..lag {
        sim.step().expect("step");
    }
    let nations = cred(&sim).nation_count() as i32;
    // The office keeps the last four quarters.
    let kept = custody_at_close.len().saturating_sub(4);
    for (turn, custody) in custody_at_close.into_iter().skip(kept) {
        let period = Period::Quarter(turn / 52 + 1, (turn % 52 / 13 + 1) as u8);
        for nation in 0..nations {
            let what = format!("turn {turn}, nation {nation}");
            let deposits = evidence(&sim, nation, period, Table::PlayerDeposits);
            assert_eq!(deposits[7], 0, "{what}: unreconciled deposits");
            assert_eq!(
                deposits[6],
                deposits[0] + deposits[1] - deposits[3],
                "{what}: closing = opening + issued - redeemed"
            );
            let held = evidence(&sim, nation, period, Table::CustodyDeposits)[6];
            assert_eq!(held, custody[nation as usize], "{what}: custody closing");
        }
    }
}

/// The rows of an evidence table of `nation` in coins.
fn evidence(sim: &Simulation, nation: i32, period: Period, table: Table) -> Vec<i64> {
    let s = &sim.context().services;
    let node = s
        .get::<NodeBanks>()
        .nation_node(s.get::<NodeTable>(), nation);
    let shown = office_table(
        sim.context(),
        EconomicActor::Bank(nation),
        Scope::Nation(node),
        period,
        table,
    )
    .unwrap_or_else(|| panic!("{table:?} is published"));
    shown
        .rows
        .iter()
        .map(|row| (row.1[0] / i128::from(Fx::ONE_RAW)) as i64)
        .collect()
}

#[test]
fn a_claim_on_another_continent_stays_put() {
    // Finding 6: coins never cross currencies; the claim waits where it is.
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(1000);
    let g = entrusting_group(&sim, NATION);
    set_spare(&mut sim, g, 2000);
    let other = 0;
    let s = &sim.context().services;
    let continent = |n: i32| {
        let nodes = s.get::<NodeTable>();
        nodes.continent[s.get::<NodeBanks>().nation_node(nodes, n) as usize]
    };
    assert_ne!(continent(other), continent(NATION as i32));
    give_claim(&mut sim, g, other as usize, 500);
    assert_eq!(weekly_move(&mut sim, g, 100)[g], 0);
    assert_eq!(claim(&sim, g), (500, other));
    assert_full_reserve(&sim, "the claim stays");
}

/// So far under zero that the week's sales leave nothing to pay a loan with.
const NO_CASH: i64 = -10_000_000;

/// Loan `l`'s borrower overdue past its grace, with no cash to pay.
fn overdue(sim: &mut Simulation, l: usize) {
    let grace = config(sim).config.loan_grace_weeks;
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.overdue_weeks[l] = grace + 5;
    loans.due[l] = loans.balance[l];
}

#[test]
fn set_off_covers_merchant_rows_and_interest() {
    // E8a: a merchant row of the group, and a loan whose balance carries interest.
    for (merchant, interest) in [(true, 0), (false, 60), (true, 40)] {
        let mut sim = build_sample(&[]);
        cred_mut(&mut sim).custody_share.fill(1000);
        let g = group_with(&mut sim, 1000, 500);
        let borrower = if merchant {
            let a = (0..sim.world().get::<AgentTable>().count())
                .next()
                .expect("a merchant row");
            let agents = sim.context_mut().world.get_mut::<AgentTable>();
            agents.group[a] = g as i32;
            agents.cash[a] = 0;
            merchant_borrower(a as i32)
        } else {
            let f = facility_of(&sim, g).expect("a facility of the group");
            sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = NO_CASH;
            f as i32
        };
        let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
        loans.add(borrower, NATION as i32, 300, 300);
        let l = loans.count() - 1;
        loans.interest[l] = interest;
        overdue(&mut sim, l);
        sim.step().expect("step");
        let what = format!("merchant {merchant}, interest {interest}");
        assert_eq!(set_off(&sim), 300, "{what}");
        let loans = sim.world().get::<NpcLoanTable>();
        assert!(
            !(0..loans.count())
                .any(|r| loans.borrower[r] == borrower && loans.lender[r] == NATION as i32),
            "{what}: the loan is paid off"
        );
        assert_full_reserve(&sim, &what);
    }
}

#[test]
fn set_off_leaves_a_claim_at_another_nation() {
    let mut sim = build_sample(&[]);
    let g = group_with(&mut sim, 1000, 0);
    give_claim(&mut sim, g, 0, 500);
    let f = facility_of(&sim, g).expect("a facility of the group");
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = NO_CASH;
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.add(f as i32, NATION as i32, 300, 300);
    let l = loans.count() - 1;
    overdue(&mut sim, l);
    sim.step().expect("step");
    assert_eq!(set_off(&sim), 0);
    assert_eq!(claim(&sim, g), (500, 0));
    assert_eq!(
        sim.world().get::<FacilityTable>().owner[f],
        OWNER_BANK,
        "the facility is seized instead"
    );
    assert_full_reserve(&sim, "after the seizure");
}

#[test]
fn custody_config_out_of_range_is_refused() {
    for line in [
        "custody.full_yield_permille,0",
        "custody.flight_permille,0",
        "custody.flight_permille,1001",
        "custody.spread_relief_permille,-1",
        "custody.spread_relief_permille,1001",
    ] {
        assert!(
            SimulationBuilder::from_data(&sample_config(&[line]), 42).is_err(),
            "{line}"
        );
    }
}
