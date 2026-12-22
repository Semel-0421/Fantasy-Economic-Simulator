//! Package C1b: state bond service first, from the fund and the wallet, and arrears (A5, A6).
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_sim::agents::credit_system::{state_arrears, state_debt, weekly_accrual, CreditSystem};
use fes_sim::agents::{BondTable, CreditStats, GroupTable, PurseState};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::fiscal_math::share_shortfall;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::{Simulation, SimulationBuilder, System};

const BONDS_OFF: &str = "credit.state_debt_permille,0";

fn accrual(sim: &Simulation, nation: usize, base: i64) -> i64 {
    let config = &sim.context().services.database.config;
    weekly_accrual(sim.world(), config, !(nation as i32), base)
}

fn weeks(sim: &Simulation) -> i64 {
    i64::from(sim.context().services.database.config.state_bond_weeks)
}

/// What a row with nothing unpaid is owed in its next service.
fn owed_next(sim: &Simulation, nation: usize, face: i64) -> i64 {
    accrual(sim, nation, face) + (face / weeks(sim)).max(1)
}

fn behind_now(sim: &Simulation, nation: usize) -> u8 {
    sim.world().get::<Credibility>().behind_now[nation]
}

fn load(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
}

/// Nation 0 with one player row of 104,000, an empty wallet and one service missed.
fn behind_world() -> Simulation {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 104_000);
    drain_wallet(&mut sim, 0);
    assert!(serve(&mut sim).is_empty(), "nothing was paid");
    sim
}

#[test]
fn service_is_the_first_payment_of_the_week() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 104_000);
    assert!(raw_excess_of(&sim, 0) > 1_000, "the wallet is above target");
    sim.step().unwrap();
    let records = turn_records(&sim);
    let first = records
        .iter()
        .find(|r| r.payer == wallet(0) || r.payer == Account::DebtFund(0))
        .expect("the state paid something");
    assert!(
        matches!(
            first.kind,
            TransferKind::Interest | TransferKind::BondRedeem
        ),
        "{first:?}"
    );
    assert_eq!(first.payer, wallet(0), "the fund is empty");
}

#[test]
fn service_draws_the_fund_before_the_wallet() {
    let mut sim = build_sample(&[]);
    sim.context_mut().world.get_mut::<Credibility>().fiscal[0] = 1_000;
    push_player_state_bond(&mut sim, 0, 14_560);
    assert_eq!(owed_next(&sim, 0, 14_560), 25);
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::InternalFunding;
    assert_eq!(
        transfer(world, wallet(0), Account::DebtFund(0), 10, kind),
        10
    );
    let records = serve(&mut sim);
    assert_eq!(service_paid(&records, 0), (10, 15));
    assert_eq!(fund_of(&sim, 0), 0);
    assert_eq!(fiscal(&sim).paid_from_fund[0], 10);
    assert_eq!(fiscal(&sim).paid_from_excess[0], 15);
    assert_eq!(state_rows(&sim, 0), [(14_560 - 14, 0, 0)]);
    assert_conserved(&sim, "after the service");
}

#[test]
fn the_wallet_goes_under_its_target_for_service() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 104_000);
    let owed = owed_next(&sim, 0, 104_000);
    let above = raw_excess_of(&sim, 0);
    take_from_wallet(&mut sim, 0, above + 5);
    assert_eq!(raw_excess_of(&sim, 0), -5);
    assert!(wallet_of(&sim, 0) > owed);
    let records = serve(&mut sim);
    assert_eq!(service_paid(&records, 0), (0, owed));
    let f = fiscal(&sim);
    assert_eq!(f.paid_under_target[0], owed);
    assert_eq!((f.paid_from_fund[0], f.paid_from_excess[0]), (0, 0));
    assert_eq!(f.arrears[0], 0);
    assert_eq!(behind_now(&sim, 0), 0);
}

#[test]
fn a_shortfall_is_carried_with_interest() {
    let mut sim = behind_world();
    assert_eq!(crown_of(&sim, 0), 0);
    let rows = state_rows(&sim, 0);
    let i = rows[0].1;
    assert!(i > 0);
    assert_eq!(rows, [(104_000, i, 100)]);
    assert_eq!(fiscal(&sim).arrears[0], i + 100);
    assert_eq!(behind_now(&sim, 0), 1);
    let more = accrual(&sim, 0, 104_000 + i);
    assert!(serve(&mut sim).is_empty());
    assert_eq!(state_rows(&sim, 0), [(104_000, i + more, 200)]);
    assert!(more >= i, "the unpaid interest bore interest");
    assert_eq!(fiscal(&sim).arrears[0], i + more + 200);
    let bonds = sim.world().get::<BondTable>();
    assert_eq!(bonds.behind_weeks[state_row_indices(&sim, 0)[0]], 2);
}

/// Free data, seed 1, with the service step run by hand before each turn: nation 0 gets a bond
/// whose weekly service is about twice its weekly tax, and its wallet is emptied once.
/// `check` runs right after each service step.
fn overburdened(mut check: impl FnMut(&Simulation)) {
    let source = FileDataSource::new(free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .remove_system("agents.debt_service")
        .build()
        .expect("build");
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let weekly_tax = fiscal(&sim).expected[0] / 52;
    assert!(weekly_tax > 0, "nation 0 collects tax");
    push_player_state_bond(&mut sim, 0, weekly_tax * 1_156);
    drain_wallet(&mut sim, 0);
    let (mut behind, mut paid) = (0, 0);
    for _ in 0..60 {
        let records = serve(&mut sim);
        let (from_fund, from_wallet) = service_paid(&records, 0);
        paid += from_fund + from_wallet;
        behind += i32::from(fiscal(&sim).arrears[0] > 0);
        check(&sim);
        sim.step().unwrap();
    }
    assert!(behind > 0, "the nation fell behind");
    assert!(paid > 0, "and it paid what it had");
}

#[test]
fn no_payment_is_skipped_while_the_state_holds_a_coin() {
    overburdened(|sim| {
        for n in 0..fiscal(sim).nation_count() {
            if fiscal(sim).arrears[n] > 0 {
                assert_eq!((fund_of(sim, n), wallet_of(sim, n)), (0, 0), "nation {n}");
            }
        }
    });
}

#[test]
fn coins_are_conserved_through_arrears() {
    overburdened(|sim| assert_conserved(sim, "after the service"));
}

#[test]
fn the_arrears_figure_matches_the_bond_table() {
    overburdened(|sim| {
        for n in 0..fiscal(sim).nation_count() {
            let arrears = state_arrears(sim.world(), n as i32);
            assert_eq!(fiscal(sim).arrears[n], arrears, "nation {n}");
            assert_eq!(behind_now(sim, n), u8::from(arrears > 0), "nation {n}");
        }
    });
}

#[test]
fn holders_share_a_shortfall_in_proportion() {
    let mut sim = build_sample(&[]);
    // Three groups hold the rows: a group is paid into its own cash.
    let groups = [0, 1, 2];
    let holders = groups.map(fes_sim::agents::bond_desk::group_holder);
    let faces = [60_000, 30_000, 10_000];
    for (&holder, face) in holders.iter().zip(faces) {
        add_state_bond(&mut sim, 0, holder, face);
    }
    let owed: Vec<i64> = faces.iter().map(|&f| owed_next(&sim, 0, f)).collect();
    let half = owed.iter().sum::<i64>() / 2;
    let held = wallet_of(&sim, 0);
    take_from_wallet(&mut sim, 0, held - half);
    assert_eq!(crown_of(&sim, 0) + fund_of(&sim, 0), 0);
    let records = serve(&mut sim);
    let shares = share_shortfall(&owed, half);
    assert_eq!(shares.iter().sum::<i64>(), half);
    let rows = state_rows(&sim, 0);
    for (i, &group) in groups.iter().enumerate() {
        let received: i64 = records
            .iter()
            .filter(|r| r.payee == Account::Group(group))
            .map(|r| r.amount)
            .sum();
        assert_eq!(received, shares[i], "holder {i}");
        assert_eq!(rows[i].1 + rows[i].2, owed[i] - received, "row {i}");
    }
    assert_eq!(wallet_of(&sim, 0), 0);
    assert_eq!(behind_now(&sim, 0), 1);
    assert_conserved(&sim, "after the shared shortfall");
}

#[test]
fn arrears_end_by_themselves_when_tax_returns() {
    let mut sim = behind_world();
    let arrears = fiscal(&sim).arrears[0];
    let (face, interest, overdue) = state_rows(&sim, 0)[0];
    // Twice the arrears and the week's own service on top.
    pay_tax(&mut sim, 0, 2 * arrears + 1_000);
    let week = accrual(&sim, 0, face + interest) + (face / weeks(&sim)).max(1).min(face - overdue);
    let records = serve(&mut sim);
    assert_eq!(service_paid(&records, 0), (0, arrears + week));
    let rows = state_rows(&sim, 0);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].1, rows[0].2), (0, 0));
    assert_eq!(rows[0].0, face - overdue - 100);
    assert_eq!(fiscal(&sim).arrears[0], 0);
    assert_eq!(behind_now(&sim, 0), 0);
    let bonds = sim.world().get::<BondTable>();
    assert_eq!(bonds.behind_weeks[state_row_indices(&sim, 0)[0]], 0);
}

#[test]
fn a_behind_nation_sells_no_bond() {
    let mut sim = behind_world();
    give_expected(&mut sim, 0, 1_000_000_000);
    assert_eq!(player_room(&sim, 0), 0);
    assert_eq!(desk_room(&sim, 0), 0);
    let nodes = sim.world().get::<PurseState>().nation_nodes[0].clone();
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    for node in nodes {
        cash.desired_necessity[node as usize] = 1_000_000;
    }
    let owed = state_debt(sim.world(), 0);
    CreditSystem::default().execute(sim.context_mut()).unwrap();
    assert_eq!(state_debt(sim.world(), 0), owed);
    assert_eq!(state_row_indices(&sim, 0).len(), 1);
}

#[test]
fn company_bonds_are_served_as_before() {
    let mut sim = build_sample(&[BONDS_OFF, "credit.working_weeks,0"]);
    let config = sim.context().services.database.config.clone();
    let group = {
        let groups = sim.world().get::<GroupTable>();
        (0..groups.count())
            .find(|&g| groups.is_player[g] == 0 && groups.cash[g] > 1_000)
            .expect("a group with cash") as i32
    };
    let row = {
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        bonds.push_holding(
            group,
            fes_sim::agents::credit_system::BOND_PLAYER_HOLDER,
            10_000,
        )
    };
    assert!(
        serve(&mut sim).is_empty(),
        "the debt service leaves company rows alone"
    );
    assert_eq!(sim.world().get::<BondTable>().interest[row], 0);
    let start = sim.world().journal.records().len();
    CreditSystem::default().execute(sim.context_mut()).unwrap();
    let paid: i64 = sim.world().journal.records()[start..]
        .iter()
        .filter(|r| {
            r.payer == Account::Group(group)
                && matches!(r.kind, TransferKind::Interest | TransferKind::BondRedeem)
        })
        .map(|r| r.amount)
        .sum();
    let part = (10_000 / i64::from(config.company_bond_weeks)).max(1);
    assert_eq!(
        paid,
        weekly_accrual(sim.world(), &config, group, 10_000) + part
    );
    let bonds = sim.world().get::<BondTable>();
    assert_eq!((bonds.face[row], bonds.overdue[row]), (10_000 - part, 0));
    // Without cash it falls behind week by week and defaults at the limit.
    let own = own_account(&sim, 0);
    let world = &mut sim.context_mut().world;
    let cash = world.get::<GroupTable>().cash[group as usize];
    transfer(
        world,
        Account::Group(group),
        own,
        cash,
        TransferKind::Transfer,
    );
    let defaults = sim.context().services.get::<CreditStats>().defaults;
    for week in 1..=config.company_default_weeks {
        let bonds = sim.world().get::<BondTable>();
        assert_eq!(bonds.issuer[row], group, "week {week}: not yet in default");
        assert_eq!(bonds.overdue[row], 0);
        CreditSystem::default().execute(sim.context_mut()).unwrap();
    }
    let bonds = sim.world().get::<BondTable>();
    assert!((0..bonds.count()).all(|r| bonds.issuer[r] != group));
    assert_eq!(
        sim.context().services.get::<CreditStats>().defaults,
        defaults + 1
    );
}

#[test]
fn a_behind_nation_is_saved_and_loaded() {
    let mut sim = behind_world();
    assert!(fiscal(&sim).arrears[0] > 0 && state_rows(&sim, 0)[0].2 > 0);
    assert_saved_and_loaded(&sim);
    let mut loaded = load(&sim).expect("load");
    for turn in 0..5 {
        sim.step().unwrap();
        loaded.step().unwrap();
        assert!(sim.save() == loaded.save(), "turn {turn}");
    }
}

#[test]
fn a_save_with_wrong_arrears_is_refused() {
    let sim = behind_world();
    assert!(load(&sim).is_ok(), "the unspoiled save loads");
    for off in [-1, 1] {
        let mut bad = load(&sim).unwrap();
        fiscal_mut(&mut bad).arrears[0] += off;
        assert!(load(&bad).is_err(), "arrears off by {off}");
    }
}
