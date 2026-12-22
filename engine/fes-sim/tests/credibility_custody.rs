//! Plan 4c Task 1A: national credibility from national custody (spec 5.1b, E2–E8).
use crate::common;

use common::banks::{assert_full_reserve, set_deposit};
use common::credibility::{claim, entrusting_group, give_claim};
use common::{assert_conserved, build_sample, sample_config};
use fes_sim::agents::credit_system::weekly_accrual;
use fes_sim::agents::facilities::{FacilityTable, OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::{BankState, GroupTable, LoanTable, NpcLoanTable};
use fes_sim::economy::credibility::{update_credibility, Credibility};
use fes_sim::economy::credibility_math::{bond_spread, weekly_spread};
use fes_sim::economy::national_credibility::{
    count_entrusted, entrusts_at, keep_level, move_custody, update_national_credibility,
};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::{Simulation, SimulationBuilder};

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
    move_custody(&mut sim.context_mut().world, &db.config, &placing)
}

/// The share `count_entrusted` adds this week for the nation.
fn weeks_share(sim: &mut Simulation, nation: usize) -> i64 {
    let db = config(sim);
    let before = cred(sim).entrusted_sum[nation];
    count_entrusted(&mut sim.context_mut().world, &db.config);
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

#[test]
fn group_pays_in_at_the_pace_of_its_placing() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    let g = group_with(&mut sim, 1000, 0);
    assert_eq!(weekly_move(&mut sim, g, 100)[g], 100);
    assert_eq!(claim(&sim, g), (100, NATION as i32));
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    let g = group_with(&mut sim, 550, 450);
    assert_eq!(
        weekly_move(&mut sim, g, 100)[g],
        50,
        "the rest goes to time deposits"
    );
    assert_eq!(claim(&sim, g).0, 500);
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

#[test]
fn loss_raises_the_custody_share_next_year() {
    let shares: Vec<i64> = [0, 1_000_000_000]
        .into_iter()
        .map(|lost| {
            let mut sim = build_sample(&[]);
            let c = cred_mut(&mut sim);
            c.entrusted_weeks.fill(52);
            c.term_principal_sum.fill(52 * 1000);
            c.term_written_off.fill(lost);
            new_year(&mut sim);
            let share = cred(&sim).custody_share[NATION];
            if lost > 0 {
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
    assert_eq!(
        weeks_share(&mut sim, NATION),
        before,
        "the player's borrowed custody"
    );
}

#[test]
fn a_player_spike_moves_the_year_by_one_capped_week() {
    let figure = |spike: bool| {
        let mut sim = build_sample(&[]);
        let g = group_with(&mut sim, 600, 400);
        let mut week_share = (0, 0);
        for week in 0..52 {
            let deposit = if spike && week == 51 { 10 * 1000 } else { 0 };
            set_deposit(
                sim.context_mut().world.get_mut::<BankState>(),
                NATION,
                deposit,
            );
            let share = weeks_share(&mut sim, NATION);
            if week == 51 {
                week_share = (share, claim(&sim, g).0);
            }
        }
        new_year(&mut sim);
        (cred(&sim).national[NATION], week_share.0)
    };
    let ((with, spiked), (without, plain)) = (figure(true), figure(false));
    assert!(with >= without);
    assert!(with - without <= (spiked - plain + 51) / 52);
}

#[test]
fn the_player_never_lowers_the_figure() {
    let mut sim = build_sample(&[]);
    group_with(&mut sim, 600, 400);
    let groups_alone = weeks_share(&mut sim, NATION);
    // A player with no custody adds nothing to custody or to the placeable money.
    assert_eq!(sim.world().get::<BankState>().player_deposit[NATION], 0);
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
    assert_eq!(weeks_share(&mut sim, NATION), 0);
    assert_eq!(cred(&sim).player_cut_sum[NATION], 5000);
}

#[test]
fn full_national_credibility_halves_the_spread() {
    let mut sim = build_sample(&[]);
    let db = config(&sim);
    let c = cred_mut(&mut sim);
    c.fiscal[0] = 500;
    c.national[0] = 1000;
    assert_eq!(weekly_accrual(sim.world(), &db.config, !0, 5200), 6);
    cred_mut(&mut sim).national[0] = 0;
    assert_eq!(weekly_accrual(sim.world(), &db.config, !0, 5200), 9);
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
        world.get_mut::<FacilityTable>().cash[f] = 0;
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
    // Review Focus 7.
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(1000);
    let g = entrusting_group(&sim, NATION);
    set_spare(&mut sim, g, 2000);
    give_claim(&mut sim, g, 0, 500);
    assert_eq!(
        weekly_move(&mut sim, g, 100)[g],
        0,
        "nothing is paid in at home"
    );
    assert_eq!(claim(&sim, g), (0, -1));
    assert_eq!(
        weekly_move(&mut sim, g, 100)[g],
        100,
        "paid in once it is empty"
    );
    assert_eq!(claim(&sim, g), (100, NATION as i32));
    assert_full_reserve(&sim, "after going home");
}

#[test]
fn the_spread_uses_the_new_figure_from_week_one() {
    let mut sim = build_sample(&[]);
    while sim.turn() < 52 {
        sim.step().expect("step");
    }
    let c = cred_mut(&mut sim);
    c.entrusted_sum.fill(52 * 1000);
    c.entrusted_weeks.fill(52);
    c.fiscal.fill(500);
    sim.step().expect("new year");
    assert_eq!(cred(&sim).national[0], 1000);
    let db = config(&sim);
    let fiscal = cred(&sim).fiscal[0];
    let spread = bond_spread(fiscal, db.config.credibility.bond_spread_permille) / 2;
    let plain = db.config.state_bond_interest.mul_int(5200) / 52;
    assert_eq!(
        weekly_accrual(sim.world(), &db.config, !0, 5200),
        plain + weekly_spread(5200, spread)
    );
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
    back.read(&mut DotNetReader::new(&w.into_inner()), 6)
        .expect("version 6");
    assert!(back.group_custody.is_empty() && back.group_custody_nation.is_empty());
    assert_eq!(back.claims_at(NATION), 0);
}

#[test]
fn every_group_is_visited_each_week() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).custody_share.fill(500);
    let g = group_with(&mut sim, 0, 800);
    let db = config(&sim);
    move_custody(&mut sim.context_mut().world, &db.config, &[]);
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
    let spoil: [fn(&mut BankState, usize); 4] = [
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
