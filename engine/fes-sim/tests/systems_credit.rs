//! `agents.credit` C# unit tests ported (`CreditTests`, `BillMarketTests`), coin conservation included.
use crate::common;

use common::{build, continent_count, continent_money, sample_config};
use fes_core::WorldLevel;
use fes_sim::agents::credit_system::{CreditSystem, BILL_BANK};
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::{
    BankState, BillTable, BondTable, CreditStats, FacilityTable, GroupTable, PurseState,
};
use fes_sim::economy::HouseholdCash;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

const ALL_OFF: &[&str] = &[
    "credit.bill_cap_weeks,0",
    "credit.state_debt_permille,0",
    "credit.company_debt_permille,0",
    "credit.working_weeks,0",
    "households.luxury_tax_permille,0",
    "facility.max_outside_permille,0",
    "venture.per_continent,0",
];

/// Only the credit a test names is on.
fn build_with(extras: &[&str]) -> Simulation {
    let key = |l: &str| l.split(',').next().unwrap().to_string();
    let mut lines: Vec<&str> = ALL_OFF
        .iter()
        .copied()
        .filter(|off| !extras.iter().any(|e| key(e) == key(off)))
        .collect();
    lines.extend_from_slice(extras);
    build(&sample_config(&lines), 42)
}

fn run(sim: &mut Simulation) {
    CreditSystem::default().execute(sim.context_mut()).unwrap();
}

/// The week's debt service, which serves state bonds (package C1b), then the credit system.
fn serve_and_run(sim: &mut Simulation) {
    fes_sim::agents::debt_service::DebtServiceSystem
        .execute(sim.context_mut())
        .unwrap();
    run(sim);
}

fn town(sim: &Simulation, nation: usize) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    *sim.context().world.get::<PurseState>().nation_nodes[nation]
        .iter()
        .find(|&&n| nodes.level_of(n) == WorldLevel::City)
        .unwrap()
}

fn add_bill(sim: &mut Simulation, holder: i32, purse: i32, face: i64, due: i32) {
    let bills = sim.context_mut().world.get_mut::<BillTable>();
    bills.holder.push(holder);
    bills.purse.push(purse);
    bills.face.push(face);
    bills.due_turn.push(due);
}

fn debt_of(sim: &Simulation, issuer: i32) -> i64 {
    let b = sim.context().world.get::<BondTable>();
    (0..b.count())
        .filter(|&r| b.issuer[r] == issuer)
        .map(|r| b.face[r])
        .sum()
}

#[test]
fn legacy_paper_never_draws_a_new_counterparty_or_erases_the_old_claim() {
    let mut sim = build_with(&["credit.bill_cap_weeks,8"]);
    let due = sim.turn() - sim.context().services.database.config.bill_default_weeks;
    add_bill(&mut sim, BILL_BANK, 0, 300, due);
    sim.context_mut().world.get_mut::<PurseState>().float[0] = 1_000;
    let reserve = sim.world().get::<BankState>().reserve[0];
    run(&mut sim);
    let w = sim.world();
    assert_eq!(w.get::<BillTable>().face, [300]);
    assert_eq!(w.get::<BankState>().reserve[0], reserve);
    assert_eq!(w.get::<PurseState>().float[0], 1_000);
}

fn clear_nation(sim: &mut Simulation, nation: usize) {
    let w = &mut sim.context_mut().world;
    let nodes = w.get::<PurseState>().nation_nodes[nation].clone();
    let cash = w.get_mut::<HouseholdCash>();
    for n in nodes {
        let n = n as usize;
        cash.cash[n] = 0;
        cash.desired[n] = 0;
        cash.desired_necessity[n] = 0;
    }
}

#[test]
fn state_bonds_move_idle_money_to_short_towns() {
    let mut sim = build_with(&["credit.state_debt_permille,300"]);
    let t = town(&sim, 0) as usize;
    let rich = {
        let nodes = sim.context().services.get::<NodeTable>();
        *sim.context().world.get::<PurseState>().nation_nodes[0]
            .iter()
            .find(|&&n| nodes.level_of(n) == WorldLevel::Village)
            .unwrap() as usize
    };
    clear_nation(&mut sim, 0);
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.cash[rich] = 1_000_000;
    cash.desired_necessity[t] = 1_000;
    // Package C1b: the room follows expected tax, which is 0 before week 14.
    common::fiscal::give_expected(&mut sim, 0, 1_000_000);
    assert!(common::fiscal::desk_room(&sim, 0) >= 1_000);
    run(&mut sim);
    assert_eq!(debt_of(&sim, !0), 1_000);
    let cash = sim.context().world.get::<HouseholdCash>();
    assert_eq!(cash.cash[t], 1_000);
    // The idle money reaches the bonds through the funds and the postal bank (Plan 4a P3, N6):
    // no household holds the state's bonds directly.
    let bonds = sim.world().get::<BondTable>();
    assert!((0..bonds.count()).all(|r| bonds.issuer[r] != !0 || bonds.holder[r] < 0));
}

#[test]
fn state_bonds_pay_interest_and_a_part_and_stop_while_the_state_is_behind() {
    let mut sim = build_with(&[
        "credit.state_debt_permille,300",
        "credit.state_bond_interest_permille,520",
        "credit.state_bond_weeks,10",
    ]);
    let t = town(&sim, 0);
    let tu = t as usize;
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(!0, t, 10_000);
    clear_nation(&mut sim, 0);
    let reserve = sim.context().world.get::<BankState>().reserve[0];
    serve_and_run(&mut sim);
    let w = &sim.context().world;
    assert_eq!(w.get::<BondTable>().face[0], 9_000);
    let got = w.get::<HouseholdCash>().cash[tu];
    assert!((1_095..=1_100).contains(&got), "{got}");
    assert_eq!(w.get::<BankState>().reserve[0], reserve - got);
    let w = &mut sim.context_mut().world;
    let bank = w.get_mut::<BankState>();
    bank.reserve[0] = 0;
    let rich = *w.get::<PurseState>().nation_nodes[0]
        .iter()
        .find(|&&n| n != t)
        .unwrap() as usize;
    let cash = w.get_mut::<HouseholdCash>();
    cash.cash[tu] = 0;
    cash.desired_necessity[tu] = 500;
    cash.cash[rich] = 1_000_000;
    serve_and_run(&mut sim);
    let b = sim.context().world.get::<BondTable>();
    assert_eq!(b.count(), 1);
    assert_eq!(b.face[0], 9_000);
    assert!(b.interest[0] > 0);
    // Package C1b: the missed part is overdue principal, and the nation's arrears say so.
    assert!(b.overdue[0] > 0);
    let arrears = sim
        .world()
        .get::<fes_sim::economy::fiscal::Fiscal>()
        .arrears[0];
    assert_eq!(arrears, b.interest[0] + b.overdue[0]);
}

#[test]
fn groups_feed_their_facilities_from_their_own_money_then_from_bonds() {
    let mut sim = build_with(&["credit.working_weeks,4", "credit.company_debt_permille,500"]);
    let db = sim.context().services.database.clone();
    let w = &mut sim.context_mut().world;
    let purses = w.get::<PurseState>().clone();
    let facilities = w.get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&i| {
            facilities.group[i] >= 0
                && facilities.owner[i] == OWNER_NPC
                && db.recipes[db.facilities[facilities.def_index[i] as usize]
                    .method(db.era())
                    .recipe]
                    .inputs
                    .is_empty()
                && (purses.node_float[facilities.node[i] as usize] as usize) < purses.nation_count
        })
        .unwrap();
    let g = facilities.group[f] as usize;
    let upkeep = fes_sim::agents::asset_prices::facility_upkeep(&db, facilities, f);
    let start = db.config.group_start_cash[w.get::<GroupTable>().kind[g] as usize];
    let facilities = w.get_mut::<FacilityTable>();
    facilities.cash.fill(1_000_000_000);
    facilities.cash[f] = 0;
    w.get_mut::<GroupTable>().cash[g] = start + upkeep;
    run(&mut sim);
    let w = &sim.context().world;
    assert_eq!(
        w.get::<FacilityTable>().cash[f] - debt_of(&sim, g as i32),
        upkeep
    );
    assert_eq!(w.get::<GroupTable>().cash[g], start);
    let nation = purses.node_float[w.get::<GroupTable>().node[g] as usize] as usize;
    let first =
        fes_sim::stats::Account::Households(purses.nation_nodes[nation][0]).node(w) as usize;
    let w = &mut sim.context_mut().world;
    let cash = w.get_mut::<HouseholdCash>();
    for &n in &purses.nation_nodes[nation] {
        cash.cash[n as usize] = 0;
    }
    cash.cash[first] = 1_000_000_000;
    cash.desired[first] = 0;
    w.get_mut::<FacilityTable>().cash[f] = 0;
    let before = debt_of(&sim, g as i32);
    run(&mut sim);
    let after = debt_of(&sim, g as i32);
    assert!(after > before, "then bonds");
    assert!(sim.context().world.get::<FacilityTable>().cash[f] >= after - before);
}

#[test]
fn group_too_long_behind_defaults_and_its_holders_lose_the_face() {
    let mut sim = build_with(&[]);
    let t = town(&sim, 0);
    let weeks = sim.context().services.database.config.company_default_weeks;
    let w = &mut sim.context_mut().world;
    let groups = w.get_mut::<GroupTable>();
    let g = (0..groups.count())
        .find(|&i| groups.is_player[i] == 0)
        .unwrap();
    groups.cash[g] = 0;
    let bonds = w.get_mut::<BondTable>();
    bonds.add(g as i32, t, 10_000);
    bonds.behind_weeks[0] = weeks - 1;
    run(&mut sim);
    assert_eq!(sim.context().world.get::<BondTable>().count(), 0);
    assert_eq!(sim.context().services.get::<CreditStats>().defaults, 1);
}

/// Order W7: unpaid interest bears the bond's rate, as with state bonds, and the default comes in
/// the same week as before.
#[test]
fn an_unpaid_coupon_of_a_company_bears_interest_until_the_default() {
    let mut sim = build_with(&[]);
    let t = town(&sim, 0);
    let config = sim.context().services.database.config.clone();
    let w = &mut sim.context_mut().world;
    let groups = w.get_mut::<GroupTable>();
    let g = (0..groups.count())
        .find(|&i| groups.is_player[i] == 0)
        .unwrap();
    w.get_mut::<BondTable>().add(g as i32, t, 1_000_000);
    let coins = |sim: &Simulation| -> Vec<i64> {
        (0..continent_count(sim))
            .map(|c| continent_money(sim, c))
            .collect()
    };
    let mut interest = 0;
    for week in 1..config.company_default_weeks {
        sim.context_mut().world.get_mut::<GroupTable>().cash[g] = 0;
        let before = coins(&sim);
        run(&mut sim);
        assert_eq!(coins(&sim), before);
        interest += config.company_bond_interest.mul_int(1_000_000 + interest) / 52;
        let bonds = sim.world().get::<BondTable>();
        assert_eq!((bonds.face[0], bonds.interest[0]), (1_000_000, interest));
        assert_eq!(bonds.behind_weeks[0], week);
    }
    sim.context_mut().world.get_mut::<GroupTable>().cash[g] = 0;
    run(&mut sim);
    assert_eq!(sim.world().get::<BondTable>().count(), 0);
}

// ---- ShareTests (deferred "Listed" test) ----

#[test]
fn a_group_short_of_cash_lists_shares_to_households() {
    let mut sim = build(
        &sample_config(&["credit.working_weeks,4", "credit.company_debt_permille,0"]),
        1,
    );
    for _ in 0..30 {
        sim.step().unwrap();
    }
    let config = &sim.context().services.database.config;
    let w = &sim.context().world;
    let shares = w.get::<fes_sim::agents::ShareTable>();
    let count = w.get::<FacilityTable>().count();
    let listed: i64 = (0..count)
        .map(|f| i64::from(shares.outside(f as i32)))
        .sum();
    assert!(listed > 0, "groups raised working cash by listing shares");
    // Spec K4: outside holders keep under the permille cap of the shares outstanding.
    let cap = |f: usize| fes_sim::agents::share_capital::outside_cap(w, config, f);
    assert!((0..count).all(|f| i64::from(shares.outside(f as i32)) <= cap(f)));
}

#[test]
#[ignore = "long gate: six-year conservation sweep"]
fn credit_conserves_coins() {
    let mut sim = build_with(&[
        "credit.bill_cap_weeks,8",
        "credit.bill_producers,1",
        "credit.state_debt_permille,300",
        "credit.working_weeks,4",
        "credit.company_debt_permille,500",
        "merchants.return_home,1",
        "markets.trader_float_permille,100",
        "lod.mode,1",
    ]);
    for t in 0..6 * 52 {
        sim.step().unwrap();
        assert_eq!(sim.world().get::<BillTable>().count(), 0, "turn {t}");
        for c in 0..continent_count(&sim) {
            let supply = sim
                .context()
                .world
                .get::<fes_sim::economy::CurrencyState>()
                .coin_supply[c];
            assert_eq!(supply, continent_money(&sim, c), "turn {t}");
        }
    }
}
