//! What is due on a loan and not paid bears the loan's own rate until it is paid or the loan ends
//! (order W7, design 2026-12-26 sections 1 and 2).
use crate::common;

use common::banks::{
    found_player_company, fund_national_bank, player_at_branch, without_bank_types,
};
use common::{assert_saved_and_loaded, build_sample, continent_count, continent_money};
use fes_core::Fx;
use fes_save::{read_save, write_save};
use fes_sim::agents::asset_prices::{facility_value, Refs};
use fes_sim::agents::bank_npc::lend;
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
use fes_sim::agents::private_banks::lender::{loan_rate, LenderId};
use fes_sim::agents::{
    AuctionTable, FacilityTable, FinanceState, GroupTable, LandState, LoanTable, NpcLoanTable,
    PlayerState,
};
use fes_sim::commands::bank::TakeLoan;
use fes_sim::stats::TransferKind;
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation};
use std::sync::Arc;

const NATION: usize = 1;
/// The rate the loans of these tests are made at.
const RATE: i64 = 100;
const QUIET: &[&str] = &[
    "road.upkeep,0",
    "bank.npc_max_reserve_share_permille,1000",
    "finance.event_chance_permille,0",
    "bank.state_spending_permille,0",
];

fn refs(sim: &Simulation) -> Refs<'_> {
    let services = &sim.context().services;
    Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    }
}

fn set_every_rate(sim: &mut Simulation, permille: i64) {
    without_bank_types(sim);
    let finance = sim.context_mut().world.get_mut::<FinanceState>();
    finance.lender_rate.fill(Fx::from_permille(permille).raw());
}

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

/// One week of the banks; no rule in it makes or loses a coin.
fn week(sim: &mut Simulation) {
    let before = money(sim);
    let ctx = sim.context_mut();
    run_alone(&mut BankSystem, ctx).expect("banks");
    ctx.clock_mut().advance();
    assert_eq!(money(sim), before, "a week of the banks keeps the coins");
}

/// One week of the test rate on `unpaid`.
fn growth(unpaid: i64) -> i64 {
    Fx::from_permille(RATE).mul_int(unpaid) / 52
}

/// The player owes the national bank of `NATION` a loan of 40,000 coins and holds none.
fn player_loan() -> Simulation {
    let mut sim = build_sample(QUIET);
    player_at_branch(&mut sim, NATION);
    found_player_company(&mut sim);
    let node = sim.world().get::<PlayerState>().node as usize;
    let nodes = sim.context().services.get::<NodeTable>();
    let continent = nodes.continent[node] as usize;
    fund_national_bank(&mut sim, 1_000_000);
    set_every_rate(&mut sim, RATE);
    let bank = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::BankState>();
    common::banks::set_deposit(bank, NATION, 100_000);
    let loan = TakeLoan {
        lender: NATION as i32,
        amount: 40_000,
    };
    assert_eq!(loan.validate(sim.context()), CommandResult::Ok);
    loan.apply(sim.context_mut());
    let world = &mut sim.context_mut().world;
    common::banks::set_deposit(world.get_mut(), NATION, 0);
    world.get_mut::<PlayerState>().coins[continent] = 0;
    world.get_mut::<LandState>().player_plots.fill(0);
    sim
}

/// The player's coins on the continent of `NATION`.
fn set_player_coins(sim: &mut Simulation, coins: i64) {
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.coins.fill(coins);
}

/// Balance, interest and what is due of the player's one loan.
fn player_owes(sim: &Simulation) -> (i64, i64, i64) {
    let loans = sim.world().get::<LoanTable>();
    (loans.balance[0], loans.interest[0], loans.due[0])
}

/// An NPC facility of `NATION` that owes the cheapest lender `amount` coins and holds none.
fn npc_loan(amount: i64) -> (Simulation, usize) {
    let mut sim = build_sample(QUIET);
    let r = refs(&sim);
    let facilities = sim.world().get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| {
            facilities.owner[f] == OWNER_NPC
                && r.banks.nation_of(r.nodes, facilities.node[f]) == NATION as i32
        })
        .expect("a facility of the nation");
    let banks = sim.world().get::<fes_sim::agents::PrivateBanks>();
    let postal = banks.of_nation(NATION as i32)[0] as usize;
    set_every_rate(&mut sim, RATE);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<GroupTable>().cash[postal] += 10 * amount;
    ctx.world.get_mut::<FacilityTable>().group[f] = -1;
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let lent = lend(&mut ctx.world, r, f as i32, NATION as i32, amount);
    assert_eq!(lent, amount);
    // The banks of the test weeks serve this loan and make no other.
    Arc::make_mut(&mut ctx.services.database)
        .config
        .npc_loan_max_reserve_share = Fx::ZERO;
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    for row in (0..loans.count()).rev() {
        if loans.borrower[row] != f as i32 {
            loans.remove_row_swap_back(row);
        }
    }
    set_facility_cash(&mut sim, f, 0);
    (sim, f)
}

fn set_facility_cash(sim: &mut Simulation, f: usize, coins: i64) {
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = coins;
}

fn npc_owes(sim: &Simulation, f: usize) -> (i64, i64, i64) {
    let loans = sim.world().get::<NpcLoanTable>();
    let row = loans.find(f as i32).expect("the loan");
    (loans.balance[row], loans.interest[row], loans.due[row])
}

#[test]
fn a_missed_instalment_of_the_player_bears_the_loans_rate_each_week() {
    let mut sim = player_loan();
    let weekly = sim.world().get::<LoanTable>().weekly_payment[0];
    week(&mut sim);
    let (mut balance, mut interest, mut due) = player_owes(&sim);
    assert_eq!((balance, due), (44_000, weekly), "due this week, not late");
    // The bank's rate of today is not the loan's.
    set_every_rate(&mut sim, 400);
    for _ in 0..3 {
        week(&mut sim);
        let late = growth(due);
        assert!(late > 0);
        (balance, interest, due) = (balance + late, interest + late, due + late + weekly);
        assert_eq!(player_owes(&sim), (balance, interest, due));
    }
    assert_saved_and_loaded(&sim);

    // Paid up, the loan is as it would have been: nothing due, nothing more to grow.
    set_player_coins(&mut sim, 100_000);
    week(&mut sim);
    let paid = due + growth(due) + weekly;
    let rest = balance + growth(due) - paid;
    assert_eq!(player_owes(&sim).0, rest);
    week(&mut sim);
    assert_eq!(player_owes(&sim).0, rest - weekly);
}

#[test]
fn a_loan_of_the_player_paid_on_time_keeps_its_schedule() {
    let mut sim = player_loan();
    set_player_coins(&mut sim, 1_000_000);
    let weekly = sim.world().get::<LoanTable>().weekly_payment[0];
    let mut balance = 40_000 + 4_000;
    while balance > 0 {
        assert_eq!(player_owes(&sim).0, balance);
        week(&mut sim);
        balance = (balance - weekly).max(0);
    }
    assert_eq!(sim.world().get::<LoanTable>().count(), 0);
}

#[test]
fn a_missed_instalment_of_a_facility_bears_the_loans_rate_each_week() {
    let (mut sim, f) = npc_loan(26_000);
    let weekly = sim.world().get::<NpcLoanTable>().weekly_payment[0];
    week(&mut sim);
    let (mut balance, mut interest, mut due) = npc_owes(&sim, f);
    assert_eq!((balance, due), (27_300, weekly), "due this week, not late");
    set_every_rate(&mut sim, 400);
    for _ in 0..3 {
        set_facility_cash(&mut sim, f, 0);
        week(&mut sim);
        let late = growth(due);
        assert!(late > 0);
        (balance, interest, due) = (balance + late, interest + late, due + late + weekly);
        assert_eq!(npc_owes(&sim, f), (balance, interest, due));
    }
    set_facility_cash(&mut sim, f, 100_000);
    week(&mut sim);
    let paid = due + growth(due) + weekly;
    let rest = balance + growth(due) - paid;
    assert_eq!((npc_owes(&sim, f).0, npc_owes(&sim, f).2), (rest, 0));
}

#[test]
fn a_loan_of_a_facility_paid_on_time_keeps_its_schedule() {
    let (mut sim, f) = npc_loan(26_000);
    set_facility_cash(&mut sim, f, 1_000_000);
    let weekly = sim.world().get::<NpcLoanTable>().weekly_payment[0];
    let mut balance = 26_000 + 1_300;
    while balance > 0 {
        assert_eq!(npc_owes(&sim, f).0, balance);
        week(&mut sim);
        balance = (balance - weekly).max(0);
    }
    assert_eq!(sim.world().get::<NpcLoanTable>().count(), 0);
}

#[test]
fn what_is_late_grows_at_the_auction_and_ends_with_the_write_off() {
    use fes_sim::seasons::crops::{Closing, StandingCrops};
    let (mut sim, f) = npc_loan(26_000);
    let w = &mut sim.context_mut().world;
    w.get_mut::<FacilityTable>().due[f] = 0;
    fes_sim::testing::eras::set_closing(w, f, Closing::WhenFree);
    let config = sim.context().services.database.config.clone();
    for _ in 0..=config.loan_grace_weeks {
        set_facility_cash(&mut sim, f, 0);
        week(&mut sim);
    }
    let facilities = sim.world().get::<FacilityTable>();
    assert_eq!(facilities.owner[f], OWNER_BANK, "seized");
    assert_eq!(
        sim.world().get::<StandingCrops>().closing(f),
        Closing::NotDue
    );
    // The sale brings a tenth of what is lent.
    sim.context_mut()
        .world
        .get_mut::<AuctionTable>()
        .reserve_price
        .fill(2_600);
    let (balance, interest, due) = npc_owes(&sim, f);
    week(&mut sim);
    let late = growth(due);
    assert!(late > 0);
    let waiting = (balance + late, interest + late, due + late);
    assert_eq!(npc_owes(&sim, f), waiting, "no instalment, one week more");

    let node = sim.world().get::<FacilityTable>().node[f];
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 1_000_000, false);
    let ctx = sim.context();
    let value = facility_value(&ctx.services.database, ctx.world.get(), f);
    assert!(value > 2_600);
    for _ in 0..config.auction_weeks {
        week(&mut sim);
    }
    let world = sim.world();
    assert_eq!(world.get::<NpcLoanTable>().find(f as i32), None);
    assert_eq!(world.get::<AuctionTable>().count(), 0);
    let t = world.get::<FacilityTable>();
    assert_eq!((t.owner[f], t.due[f], t.closed[f]), (OWNER_NPC, 0, -1));
    assert_eq!(world.get::<StandingCrops>().closing(f), Closing::NotDue);
    let lost = world.journal.accruals().iter();
    let lost = lost.filter(|entry| entry.kind == TransferKind::WriteOff);
    let lost: i64 = lost.map(|entry| entry.amount).sum();
    assert!(
        (1..26_000).contains(&lost),
        "only principal is lost: {lost}"
    );
}

/// The last saved column of a loan table, taken off: the section as version 2 wrote it.
fn without_rates(bytes: &[u8]) -> Vec<u8> {
    let rows = i32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    bytes[..bytes.len() - 4 - 8 * rows].to_vec()
}

#[test]
fn a_loan_of_an_older_save_takes_its_lenders_rate_of_the_week_it_is_loaded() {
    let load = |sim: &Simulation, edit: &dyn Fn(&mut Vec<fes_save::RawSection>)| {
        let (header, mut sections) = read_save(&sim.save()).unwrap();
        edit(&mut sections);
        let services = &sim.context().services;
        Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &write_save(&header, &sections),
        )
    };
    let (mut npc, f) = npc_loan(26_000);
    set_every_rate(&mut npc, 70);
    let mut player = player_loan();
    set_every_rate(&mut player, 70);
    for (sim, key) in [(&npc, "agents.npc_loans"), (&player, "agents.loans")] {
        let older = load(sim, &|sections| {
            let section = sections.iter_mut().find(|s| s.key == key).unwrap();
            assert_eq!(section.version, 3, "{key}");
            section.bytes = without_rates(&section.bytes);
            section.version = 2;
        })
        .expect("an older save loads");
        let world = older.world();
        let (rates, lenders) = if key == "agents.loans" {
            let loans = world.get::<LoanTable>();
            (&loans.rate, &loans.lender)
        } else {
            let loans = world.get::<NpcLoanTable>();
            assert_eq!(loans.find(f as i32), Some(0));
            (&loans.rate, &loans.lender)
        };
        assert_eq!(*rates, [Fx::from_permille(70)], "{key}");
        assert_eq!(rates[0], loan_rate(world, LenderId(lenders[0])));
        assert_eq!(older.save(), {
            let again = load(&older, &|_| ()).expect("the filled rate is saved");
            again.save()
        });
        let refused = load(sim, &|sections| {
            let section = sections.iter_mut().find(|s| s.key == key).unwrap();
            let last = section.bytes.len() - 8;
            section.bytes[last..].copy_from_slice(&(-5i64).to_le_bytes());
        });
        assert!(refused.is_err(), "{key}: a rate below 0");
    }
}
