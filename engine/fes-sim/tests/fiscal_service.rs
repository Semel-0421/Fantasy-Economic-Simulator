//! Package C1b: state bond service first, from the fund and the wallet, and arrears (A5, A6).
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::testing::free_data_dir;
use fes_core::Fx;
use fes_data::money::{LEAST_COMPANY_PRINCIPAL, LEAST_STATE_PRINCIPAL};
use fes_data::FileDataSource;
use fes_sim::agents::credit_system::{state_arrears, state_debt, weekly_accrual, CreditSystem};
use fes_sim::agents::development::StateProject;
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::private_banks::lender::{take_repayment, LenderId, Owed};
use fes_sim::agents::production::upkeep::pass_on_dividends;
use fes_sim::agents::sites::promised;
use fes_sim::agents::state_projects::{is_mine, StateProjectSystem};
use fes_sim::agents::{
    BankState, BondTable, CreditStats, DevelopmentState, FacilityTable, GroupTable, PurseState,
};
use fes_sim::commands::bonds::BuyBond;
use fes_sim::economy::coinage::{Coinage, CoinageRules, ARGEN, SOLITH};
use fes_sim::economy::coinage_system::CoinageSystem;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::fiscal_math::share_shortfall;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, SettlementLand, WorkHolder};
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
    accrual(sim, nation, face) + (face / weeks(sim)).max(LEAST_STATE_PRINCIPAL)
}

fn behind_now(sim: &Simulation, nation: usize) -> u8 {
    sim.world().get::<Credibility>().behind_now[nation]
}

fn load(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
}

/// Nation 0 with one player row of 10,400,000, an empty wallet and one service missed.
fn behind_world() -> Simulation {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 10_400_000);
    drain_wallet(&mut sim, 0);
    assert!(serve(&mut sim).is_empty(), "nothing was paid");
    sim
}

#[test]
fn service_is_the_first_payment_of_the_week() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 10_400_000);
    assert!(
        raw_excess_of(&sim, 0) > 100_000,
        "the wallet is above target"
    );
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
    push_player_state_bond(&mut sim, 0, 1_456_000);
    let interest = Fx::from_permille(40).mul_int(1_456_000) / 52;
    let owed = interest + 1400;
    assert_eq!(owed_next(&sim, 0, 1_456_000), owed);
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::InternalFunding;
    assert_eq!(
        transfer(world, wallet(0), Account::DebtFund(0), 1000, kind),
        1000
    );
    let records = serve(&mut sim);
    assert_eq!(service_paid(&records, 0), (1000, owed - 1000));
    assert_eq!(fund_of(&sim, 0), 0);
    assert_eq!(fiscal(&sim).paid_from_fund[0], 1000);
    assert_eq!(fiscal(&sim).paid_from_excess[0], owed - 1000);
    assert_eq!(state_rows(&sim, 0), [(1_456_000 - 1400, 0, 0)]);
    assert_conserved(&sim, "after the service");
}

#[test]
fn the_wallet_goes_under_its_target_for_service() {
    let mut sim = build_sample(&[]);
    push_player_state_bond(&mut sim, 0, 10_400_000);
    let owed = owed_next(&sim, 0, 10_400_000);
    let above = raw_excess_of(&sim, 0);
    take_from_wallet(&mut sim, 0, above + 500);
    assert_eq!(raw_excess_of(&sim, 0), -500);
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
    assert_eq!(rows, [(10_400_000, i, 10_000)]);
    assert_eq!(fiscal(&sim).arrears[0], i + 10_000);
    assert_eq!(behind_now(&sim, 0), 1);
    let more = accrual(&sim, 0, 10_400_000 + i);
    assert!(serve(&mut sim).is_empty());
    assert_eq!(state_rows(&sim, 0), [(10_400_000, i + more, 20_000)]);
    assert!(more >= i, "the unpaid interest bore interest");
    assert_eq!(fiscal(&sim).arrears[0], i + more + 20_000);
    let bonds = sim.world().get::<BondTable>();
    assert_eq!(bonds.behind_weeks[state_row_indices(&sim, 0)[0]], 2);
}

/// Free data, seed 1, with the service step run by hand before each turn: nation 0 gets a bond
/// whose weekly service is about twice its weekly tax, and its wallet is emptied once.
/// `check` runs right after each service step.
fn overburdened(check: impl FnMut(&Simulation)) {
    overburdened_weeks(check, |_, _| {});
}

/// As `overburdened`; `week` runs after each whole turn with the turn's records from the service
/// step on.
fn overburdened_weeks(
    mut check: impl FnMut(&Simulation),
    mut week: impl FnMut(&Simulation, &[Record]),
) {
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
        week(&sim, &turn_records(&sim));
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
    overburdened(|sim| {
        assert_conserved(sim, "after the service");
        assert_fiscal_state(sim, "after the service");
    });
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
    let faces = [6_000_000, 3_000_000, 1_000_000];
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
    pay_tax(&mut sim, 0, 2 * arrears + 100_000);
    let week = accrual(&sim, 0, face + interest)
        + (face / weeks(&sim))
            .max(LEAST_STATE_PRINCIPAL)
            .min(face - overdue);
    let records = serve(&mut sim);
    assert_eq!(service_paid(&records, 0), (0, arrears + week));
    let rows = state_rows(&sim, 0);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].1, rows[0].2), (0, 0));
    assert_eq!(rows[0].0, face - overdue - 10_000);
    assert_eq!(fiscal(&sim).arrears[0], 0);
    assert_eq!(behind_now(&sim, 0), 0);
    let bonds = sim.world().get::<BondTable>();
    assert_eq!(bonds.behind_weeks[state_row_indices(&sim, 0)[0]], 0);
}

#[test]
fn a_behind_nation_sells_no_bond() {
    let mut sim = behind_world();
    give_expected(&mut sim, 0, 100_000_000_000);
    assert_eq!(player_room(&sim, 0), 0);
    assert_eq!(desk_room(&sim, 0), 0);
    let nodes = sim.world().get::<PurseState>().nation_nodes[0].clone();
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    for node in nodes {
        cash.desired_necessity[node as usize] = 100_000_000;
    }
    let owed = state_debt(sim.world(), 0);
    CreditSystem::default().execute(sim.context_mut()).unwrap();
    assert_eq!(state_debt(sim.world(), 0), owed);
    assert_eq!(state_row_indices(&sim, 0).len(), 1);
}

#[test]
fn a_bond_bought_in_a_week_without_coins_for_service_is_refused() {
    let mut sim = build_sample(&[]);
    let s = &sim.context().services;
    let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    let branch = (0..nodes.count() as i32)
        .find(|&x| banks.branch_nation(nodes, x) == 0)
        .expect("a branch of nation 0");
    sim.context_mut().world.get_mut::<PlayerState>().node = branch;
    give_expected(&mut sim, 0, 40_000_000);
    push_player_state_bond(&mut sim, 0, 50_000_000);
    fund_own_account(&mut sim, 0, 1_000_000);
    drain_wallet(&mut sim, 0);
    let amount = 1_000_000;
    let buy = BuyBond { issuer: !0, amount };
    assert!(
        player_room(&sim, 0) >= amount,
        "last week's figures allow it"
    );
    sim.queue(Box::new(buy));
    let report = sim.step().unwrap();
    let refused = report.events.iter().any(|e| e.name() == "CommandRejected");
    assert!(refused, "the nation is behind this week");
    assert!(fiscal(&sim).arrears[0] > 0);
    assert_eq!(state_debt(sim.world(), 0), 50_000_000);
}

#[test]
fn company_bonds_are_served_as_before() {
    let mut sim = build_sample(&[BONDS_OFF, "credit.working_weeks,0"]);
    let config = sim.context().services.database.config.clone();
    let group = {
        let groups = sim.world().get::<GroupTable>();
        (0..groups.count())
            .find(|&g| groups.is_player[g] == 0 && groups.cash[g] > 100_000)
            .expect("a group with cash") as i32
    };
    let row = {
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        bonds.push_holding(
            group,
            fes_sim::agents::credit_system::BOND_PLAYER_HOLDER,
            1_000_000,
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
    let part = (1_000_000 / i64::from(config.company_bond_weeks)).max(LEAST_COMPANY_PRINCIPAL);
    assert_eq!(
        paid,
        weekly_accrual(sim.world(), &config, group, 1_000_000) + part
    );
    let bonds = sim.world().get::<BondTable>();
    assert_eq!((bonds.face[row], bonds.overdue[row]), (1_000_000 - part, 0));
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

fn held(sim: &Simulation, nation: usize) -> bool {
    sim.world().get::<BankState>().held(nation)
}

fn spendable(sim: &Simulation, nation: usize) -> i64 {
    sim.world().get::<BankState>().spendable(nation)
}

/// A payment a state behind on its bonds still makes: its bonds, and other parties' money.
fn passes_the_hold(r: &Record) -> bool {
    match r.kind {
        TransferKind::Interest | TransferKind::BondRedeem => true,
        TransferKind::CompanyTaxRefund | TransferKind::TollPart => true,
        TransferKind::MarketCommission | TransferKind::StorageFee => true,
        TransferKind::InternalFunding => matches!(r.payee, Account::DebtFund(_)),
        TransferKind::Transfer => matches!(
            r.payee,
            Account::CompanyTaxHold(_)
                | Account::Player(_)
                | Account::NationalCustody(_)
                | Account::BankVault(_)
                | Account::Group(_)
                | Account::Households(_)
                | Account::BankFund(_)
        ),
        _ => false,
    }
}

#[test]
fn a_behind_state_spends_nothing() {
    let (mut weeks, mut closes, mut refilled) = (0, 0, 0);
    overburdened_weeks(
        |_| {},
        |sim, records| {
            // The service of the turn just run left these arrears: nothing serves within a turn.
            for n in (0..fiscal(sim).nation_count()).filter(|&n| fiscal(sim).arrears[n] > 0) {
                weeks += 1;
                closes += i32::from((sim.turn() - 1) % 13 == 12);
                refilled += i32::from(wallet_of(sim, n) > 0);
                for r in records.iter().filter(|r| r.payer == wallet(n)) {
                    assert!(passes_the_hold(r), "turn {}: {r:?}", r.turn);
                }
            }
        },
    );
    assert!(weeks > 0, "no week began behind");
    assert!(closes > 0, "none of them closed a quarter");
    assert!(
        refilled > 0,
        "the state never held a coin it could have spent"
    );
}

/// A reserved mine project of nation 0 on one of its nodes that holds a mine, with `done_turn`.
fn mine_project(sim: &mut Simulation, done_turn: i32) -> StateProject {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    let purses = ctx.world.get::<PurseState>();
    let f = (0..facilities.count())
        .find(|&f| {
            purses.node_float[facilities.node[f] as usize] == 0
                && is_mine(&db.facilities[facilities.def_index[f] as usize])
        })
        .expect("a mine of nation 0");
    let land = ctx.services.get::<SettlementLand>();
    let tile = land.tile_of(facilities.node[f]).expect("its tile");
    let project = StateProject {
        kind: project_kind::MINE,
        nation: 0,
        node: facilities.node[f],
        to: -1,
        tiles: vec![tile as u32],
        paves: false,
        def_index: facilities.def_index[f],
        done_turn,
    };
    let world = &mut sim.context_mut().world;
    world.get_mut::<DevelopmentState>().projects = vec![project.clone()];
    project
}

/// One pass of the state projects alone; the journal records it wrote.
fn run_projects(sim: &mut Simulation) -> Vec<Record> {
    let start = sim.world().journal.records().len();
    StateProjectSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    sim.world().journal.records()[start..].to_vec()
}

fn projects(sim: &Simulation) -> &[StateProject] {
    &sim.world().get::<DevelopmentState>().projects
}

fn sizes(sim: &Simulation) -> (usize, usize) {
    let world = sim.world();
    (
        world.get::<FacilityTable>().count(),
        world.get::<GroupTable>().count(),
    )
}

#[test]
fn a_behind_state_starts_no_project() {
    for behind in [true, false] {
        let mut sim = if behind {
            behind_world()
        } else {
            build_sample(&[])
        };
        mine_project(&mut sim, -1);
        let cost = sim.context().services.database.config.state_mine_cost;
        pay_tax(&mut sim, 0, 2 * cost);
        assert_eq!(held(&sim, 0), behind);
        let records = run_projects(&mut sim);
        // A site is paid week by week: the start promises the price and spends nothing.
        assert!(records.iter().all(|r| r.payer != wallet(0)));
        let site = promised(sim.world(), WorkHolder::Nation(0));
        assert_eq!(site, if behind { 0 } else { cost });
        assert_eq!(projects(&sim)[0].done_turn < 0, behind);
    }
}

#[test]
fn a_finished_project_waits_while_the_state_is_behind() {
    let mut sim = behind_world();
    let project = mine_project(&mut sim, 0);
    pay_tax(&mut sim, 0, 20_000_000);
    let (facilities, groups) = sizes(&sim);
    assert!(run_projects(&mut sim).is_empty());
    assert_eq!(sizes(&sim), (facilities, groups));
    assert_eq!(projects(&sim), std::slice::from_ref(&project));

    serve(&mut sim);
    assert!(!held(&sim, 0), "the tax paid the arrears");
    let records = run_projects(&mut sim);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let tier = db.facilities[project.def_index as usize].tier as usize;
    let opened = Account::Facility(facilities as i32);
    let start: i64 = records
        .iter()
        .filter(|r| r.payee == opened && r.kind == TransferKind::Subsidy)
        .map(|r| r.amount)
        .sum();
    assert_eq!(sizes(&sim).0, facilities + 1);
    assert_eq!(start, db.config.facility_start_cash[tier]);
    assert!(projects(&sim).is_empty());
    assert_conserved(&sim, "after the opening");
}

#[test]
fn the_hold_ends_in_the_week_the_arrears_are_paid() {
    let mut sim = behind_world();
    assert!(fiscal(&sim).arrears[0] > 0);
    assert_eq!(spendable(&sim, 0), 0);
    let target = -raw_excess_of(&sim, 0);
    let arrears = fiscal(&sim).arrears[0];
    pay_tax(&mut sim, 0, target + 2 * arrears + 1_000_000);
    assert_eq!(spendable(&sim, 0), 0, "held until the service");
    assert_eq!(excess_of(&sim, 0), 0);
    serve(&mut sim);
    assert_eq!(fiscal(&sim).arrears[0], 0);
    assert!(wallet_of(&sim, 0) > 0);
    assert_eq!(spendable(&sim, 0), wallet_of(&sim, 0));
    assert!(raw_excess_of(&sim, 0) > 0);
    assert_eq!(excess_of(&sim, 0), raw_excess_of(&sim, 0));
}

#[test]
fn the_hold_is_set_again_after_a_load() {
    let mut sim = behind_world();
    pay_tax(&mut sim, 0, 5_000);
    let back = load(&sim).expect("loads");
    assert!(held(&back, 0));
    assert_eq!(spendable(&back, 0), 0);
    assert_eq!(wallet_of(&back, 0), 5_000);
    assert!(!held(&back, 1));
    assert_eq!(spendable(&back, 1), wallet_of(&back, 1));
    assert_eq!(
        back.world().get::<BankState>(),
        sim.world().get::<BankState>()
    );
}

// Task 7a: the crown's income and its grant.

/// Nation 0 mints 100 units of solith that cost `permille` of par; its `Mint` coins to
/// (wallet, purse).
fn mint_at(permille: i64) -> (Simulation, i64, i64) {
    let mut sim = build_sample(&[]);
    let par = CoinageRules::of(&sim.context().services.database.config).par[SOLITH];
    let c = sim.context_mut().world.get_mut::<Coinage>();
    for metal in [SOLITH, ARGEN] {
        for column in [&mut c.start, &mut c.bullion, &mut c.cost] {
            column[metal].fill(0);
        }
    }
    c.start[SOLITH][0] = 100;
    c.bullion[SOLITH][0] = 100;
    c.cost[SOLITH][0] = 100 * par * permille / 1000;
    crate::common::metals::set_turn(&mut sim, 52);
    CoinageSystem.execute(sim.context_mut()).unwrap();
    let to = |payee| -> i64 {
        let records = sim.world().journal.records().iter();
        records
            .filter(|r| r.kind == TransferKind::Mint && r.payee == payee)
            .inspect(|r| assert!(r.payer == Account::Genesis && r.amount > 0))
            .map(|r| r.amount)
            .sum()
    };
    let (state, crown) = (to(wallet(0)), to(Account::CrownPurse(0)));
    (sim, state, crown)
}

#[test]
fn the_mints_gain_goes_to_the_purse_and_the_rest_to_the_wallet() {
    let (sim, state, crown) = mint_at(800);
    let c = sim.world().get::<Coinage>();
    assert!(c.mint_gain[0] > 0);
    assert_eq!(crown, c.mint_gain[0]);
    assert_eq!(state + crown, c.minted_last_year[0]);
    assert!(state > 0);
    assert_eq!(crown_of(&sim, 0), crown);
    assert_conserved(&sim, "after the mint");
}

#[test]
fn a_loss_at_the_mint_leaves_the_purse_alone() {
    let (sim, state, crown) = mint_at(1_200);
    let c = sim.world().get::<Coinage>();
    assert!(c.mint_gain[0] < 0);
    assert_eq!((state, crown), (c.minted_last_year[0], 0));
    assert_eq!(crown_of(&sim, 0), 0);
}

#[test]
fn the_crowns_assets_pay_the_purse() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let groups = ctx.world.get::<GroupTable>();
    let state = (0..groups.count())
        .find(|&g| {
            groups.kind[g] == KIND_STATE_ENTERPRISE
                && banks.nation_of(nodes, groups.node[g]) == 0
                && groups.cash[g] >= 100
        })
        .expect("a rich state enterprise");
    let mut dividends = vec![0; groups.count()];
    dividends[state] = 100;
    pass_on_dividends(&mut ctx.world, nodes, banks, &db, &dividends);
    let levy = db.config.state_facility_levy.mul_int(100);
    assert!(levy > 0);
    let owed = Owed {
        lender: LenderId(0),
        borrower: 0,
        balance: 110,
        capital_part: 110,
        interest: 10,
    };
    let payer = Account::Group(state as i32);
    ctx.world.journal.clear();
    let before = ctx.world.get::<BankState>().reserve[0];
    take_repayment(&mut ctx.world, owed, payer, 110);
    let legs = ctx.world.journal.records().to_vec();
    let leg = |kind| {
        let found = legs.iter().find(|r| r.kind == kind).expect("a leg");
        (found.payee, found.amount)
    };
    assert_eq!(leg(TransferKind::Interest), (Account::CrownPurse(0), 10));
    assert_eq!(leg(TransferKind::Repay), (wallet(0), 100));
    assert_eq!(wallet_of(&sim, 0), before + 100);
    assert_eq!(crown_of(&sim, 0), levy + 10);
}

#[test]
fn the_purse_gives_what_the_wallet_is_short() {
    for (purse, given) in [(800, 500), (200, 200)] {
        let mut sim = quiet_world();
        fill_purse(&mut sim, 0, purse);
        set_short(&mut sim, 0, 500);
        sim.step().unwrap();
        assert_eq!(grants(&turn_records(&sim), 0), [given]);
        assert_eq!(crown_of(&sim, 0), purse - given);
        assert_eq!(raw_excess_of(&sim, 0), given - 500);
        assert_eq!(fiscal(&sim).crown_granted[0], given);
        assert_eq!(fiscal(&sim).crown_received[0], purse);
    }
}

#[test]
fn a_nation_behind_is_given_its_arrears_too() {
    for (purse, given) in [(200_000, 80_000), (60_000, 60_000)] {
        // No service runs in this world but the one by hand.
        let mut sim = world_of_systems(&[], &[]);
        push_player_state_bond(&mut sim, 0, 10_400_000);
        let row = state_row_indices(&sim, 0)[0];
        sim.context_mut().world.get_mut::<BondTable>().overdue[row] = 30_000;
        fiscal_mut(&mut sim).arrears[0] = 30_000;
        fill_purse(&mut sim, 0, purse);
        set_short(&mut sim, 0, 50_000);
        sim.step().unwrap();
        assert_eq!(grants(&turn_records(&sim), 0), [given]);
        assert_eq!(crown_of(&sim, 0), purse - given);
        if crown_of(&sim, 0) > 0 {
            assert!(raw_excess_of(&sim, 0) >= fiscal(&sim).arrears[0]);
        }
        serve(&mut sim);
        assert_eq!(fiscal(&sim).arrears[0], 0);
    }
}

#[test]
fn a_full_wallet_receives_nothing() {
    let mut sim = quiet_world();
    fill_purse(&mut sim, 0, 800);
    assert!(raw_excess_of(&sim, 0) >= 0);
    assert_eq!(fiscal(&sim).arrears[0], 0);
    sim.step().unwrap();
    assert!(grants(&turn_records(&sim), 0).is_empty());
    assert_eq!(crown_of(&sim, 0), 800);
}

#[test]
fn a_grant_serves_the_debt_next_week() {
    let paid = |purse: i64| {
        let mut sim = quiet_world();
        push_player_state_bond(&mut sim, 0, 10_400_000);
        if purse > 0 {
            fill_purse(&mut sim, 0, purse);
        }
        drain_wallet(&mut sim, 0);
        sim.step().unwrap();
        let given: i64 = grants(&turn_records(&sim), 0).iter().sum();
        assert_eq!(given, purse, "the grant at the close");
        assert!(fiscal(&sim).arrears[0] > purse);
        sim.step().unwrap();
        fiscal(&sim).paid_from_excess[0] + fiscal(&sim).paid_under_target[0]
    };
    assert_eq!(paid(10_000), paid(0) + 10_000);

    // Here the week's own crown income is given with the 10,000 coins.
    let mut sim = behind_world();
    let before = fiscal(&sim).crown_received[0] + crown_of(&sim, 0);
    fill_purse(&mut sim, 0, 10_000);
    sim.step().unwrap();
    let given = fiscal(&sim).crown_received[0] - before;
    assert!(given >= 10_000);
    assert_eq!(grants(&turn_records(&sim), 0), [given]);
    sim.step().unwrap();
    let records = turn_records(&sim);
    let first = records.iter().find(|r| r.payer == wallet(0));
    let kind = first.expect("the wallet paid").kind;
    assert!(matches!(
        kind,
        TransferKind::Interest | TransferKind::BondRedeem
    ));
}
