//! Aid policies through the production week (aid redesign 5.3, DEC-150): funding, the shared
//! cap, the serial and the forked job, and the weekly counters.
use super::job::survey::Batching;
use super::{
    aid_week, ensure_rows, open_aid_week, open_subsidies, refresh_subsidy_rates, run_production,
    ProductionSystem, Week,
};
use crate::agents::development::{AidPolicy, SubsidyPolicy, AID_MANDATE, AID_SUBSIDY};
use crate::agents::groups::{HABIT_CUSTOMARY, HABIT_FRUGAL};
use crate::agents::money_ledger::state_excess;
use crate::agents::{BankState, DevelopmentState, FacilityTable, GroupTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::MarketStore;
use crate::pipeline::System;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{survey_definitions, Simulation, SimulationBuilder};
use std::sync::Arc;

/// The survey world after six weeks: every owner `habit`, every facility rich, no product
/// subsidy, every nation well above its reserve target.
fn world(habit: u8) -> Simulation {
    let (db, map) = survey_definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    for _ in 0..6 {
        sim.step().unwrap();
    }
    let w = &mut sim.context_mut().world;
    w.get_mut::<GroupTable>().aid_habit.fill(habit);
    for cash in &mut w.get_mut::<FacilityTable>().cash {
        *cash += 1_000_000;
    }
    w.get_mut::<DevelopmentState>().subsidies.clear();
    for reserve in &mut w.get_mut::<BankState>().reserve {
        *reserve += 10_000_000;
    }
    sim
}

/// Every (nation, base good) whose facilities have an aid, and the first output of one of them.
fn aided_goods(sim: &Simulation) -> Vec<(i32, i32, i32)> {
    let db = &sim.context().services.database;
    let w = sim.world();
    let bases = db.base_good_count() as i32;
    let facilities = w.get::<FacilityTable>();
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    for (f, &key) in aid_week(w, db).key.iter().enumerate() {
        let (nation, base) = (key / bases, key % bases);
        let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
        if key >= 0
            && !recipe.aids.is_empty()
            && !out.iter().any(|&(n, b, _)| (n, b) == (nation, base))
        {
            out.push((nation, base, recipe.outputs[0].good.0));
        }
    }
    assert!(!out.is_empty(), "no aided facility");
    out
}

fn add_aid_policies(sim: &mut Simulation, kind: u8) {
    let goods = aided_goods(sim);
    let policies = &mut sim
        .context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .aid_policies;
    for (nation, good, _) in goods {
        policies.push(AidPolicy {
            kind,
            nation,
            good,
            end_year: 99,
        });
    }
}

fn add_product_subsidies(sim: &mut Simulation) {
    let goods = aided_goods(sim);
    let subsidies = &mut sim
        .context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .subsidies;
    for (nation, _, good) in goods {
        if !subsidies
            .iter()
            .any(|p| p.nation == nation && p.good == good)
        {
            subsidies.push(SubsidyPolicy {
                nation,
                good,
                end_year: 99,
            });
        }
    }
}

/// What `ProductionSystem` does before the job: rates, books, habits, counters and room.
fn open(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    let goods = ctx.world.get::<MarketStore>().good_base_price.len();
    refresh_subsidy_rates(
        ctx.world.get_mut::<DevelopmentState>(),
        goods,
        db.config.subsidy_rate.raw(),
    );
    ensure_rows(&mut ctx.world);
    let seed = ctx.seed();
    open_aid_week(&mut ctx.world, &db, seed);
    open_subsidies(ctx);
}

/// One week's cap of `nation`, as `open_subsidies` computes it.
fn cap(sim: &Simulation, nation: i32) -> i64 {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let config = &ctx.services.database.config;
    let excess = state_excess(&ctx.world, nodes, banks, config, nation);
    config.subsidy_share.mul_int(excess.max(0)) / i64::from(WEEKS_PER_YEAR)
}

/// The subsidies the state paid to facilities in `records`, per nation.
fn paid(records: &[Record], nations: usize) -> Vec<i64> {
    let mut paid = vec![0; nations];
    for r in records {
        if let (Account::BankReserve(n), Account::Facility(_), TransferKind::Subsidy) =
            (r.payer, r.payee, r.kind)
        {
            paid[n as usize] += r.amount;
        }
    }
    paid
}

fn left(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<DevelopmentState>().subsidy_left.clone()
}

#[test]
fn an_aid_subsidy_alone_is_funded_and_pays() {
    let mut sim = world(HABIT_CUSTOMARY);
    add_aid_policies(&mut sim, AID_SUBSIDY);
    let nations: Vec<i32> = aided_goods(&sim).iter().map(|g| g.0).collect();
    open(&mut sim);
    let before = left(&sim);
    for &n in &nations {
        assert_eq!(before[n as usize], cap(&sim, n), "nation {n}");
        assert!(before[n as usize] > 0, "nation {n} has room");
    }
    let start = sim.world().journal.records().len();
    run_production(sim.context_mut(), Batching::RELEASE);
    let after = left(&sim);
    let paid = paid(&sim.world().journal.records()[start..], before.len());
    assert!(paid.iter().sum::<i64>() > 0, "an aid grant is paid");
    for n in 0..before.len() {
        assert_eq!(paid[n], before[n] - after[n], "nation {n}: room taken");
        assert!(after[n] >= 0);
    }
}

#[test]
fn product_and_aid_subsidies_share_one_cap() {
    let mut sim = world(HABIT_CUSTOMARY);
    add_aid_policies(&mut sim, AID_SUBSIDY);
    add_product_subsidies(&mut sim);
    open(&mut sim);
    let before = left(&sim);
    let nations: Vec<i32> = aided_goods(&sim).iter().map(|g| g.0).collect();
    for &n in &nations {
        assert_eq!(before[n as usize], cap(&sim, n), "one cap, not one a kind");
    }
    // A small room that both kinds draw on runs out within the week.
    let room = 40;
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    for &n in &nations {
        development.subsidy_left[n as usize] = room;
    }
    let start = sim.world().journal.records().len();
    run_production(sim.context_mut(), Batching::RELEASE);
    let after = left(&sim);
    let paid = paid(&sim.world().journal.records()[start..], before.len());
    for &n in &nations {
        let n = n as usize;
        assert_eq!(paid[n], room - after[n], "nation {n}");
        assert!(paid[n] <= room && after[n] >= 0, "nation {n}");
    }
    assert!(
        nations.iter().any(|&n| after[n as usize] == 0),
        "a room runs out"
    );
}

/// The week's results the serial and the forked job must agree on.
#[derive(Debug, PartialEq)]
struct Outcome {
    week: Week,
    records: Vec<Record>,
    cash: i64,
    reserve: Vec<i64>,
    left: Vec<i64>,
    runs: Vec<i32>,
    aided: Vec<i32>,
    observations: crate::stats::production_accounts::ProductionEvidence,
    hash: u64,
    save: Vec<u8>,
}

/// A funded week with one nation's reserve below its room and the others' room nearly gone.
fn funded_week(workers: usize, sizes: Batching) -> Outcome {
    let mut sim = world(HABIT_CUSTOMARY);
    add_aid_policies(&mut sim, AID_SUBSIDY);
    add_product_subsidies(&mut sim);
    open(&mut sim);
    let nations: Vec<i32> = aided_goods(&sim).iter().map(|g| g.0).collect();
    let w = &mut sim.context_mut().world;
    let partial = nations[0] as usize;
    let room = w.get::<DevelopmentState>().subsidy_left[partial];
    w.get_mut::<BankState>().reserve[partial] = room / 3;
    for &n in &nations[1..] {
        w.get_mut::<DevelopmentState>().subsidy_left[n as usize] = 25;
    }
    sim.set_workers(workers);
    let start = sim.world().journal.records().len();
    let week = run_production(sim.context_mut(), sizes);
    let w = sim.world();
    let development = w.get::<DevelopmentState>();
    Outcome {
        week,
        records: w.journal.records()[start..].to_vec(),
        cash: w.get::<FacilityTable>().cash.iter().sum(),
        reserve: w.get::<BankState>().reserve.clone(),
        left: development.subsidy_left.clone(),
        runs: development.aid_runs.clone(),
        aided: development.aid_aided.clone(),
        observations: w.production_evidence().clone(),
        hash: sim.world_hash(),
        save: sim.save(),
    }
}

#[test]
fn the_forked_job_pays_aid_grants_as_the_serial_job() {
    let serial = funded_week(1, Batching::RELEASE);
    let paid = paid(&serial.records, serial.left.len());
    assert!(paid.iter().sum::<i64>() > 0, "grants are paid");
    assert!(
        serial.aided.iter().sum::<i32>() > 0,
        "aided runs are counted"
    );
    assert!(serial.left.contains(&0), "a room runs out");
    for workers in [2, 4] {
        let sizes = Batching {
            batch: 8,
            chunk: 3,
            min_forked: 0,
        };
        let forked = funded_week(workers, sizes);
        assert!(
            forked == serial,
            "{workers} workers: the forked week differs"
        );
    }
}

#[test]
fn a_mandate_alone_makes_frugal_owners_buy_and_make_more() {
    let week = |mandate: bool| {
        let mut sim = world(HABIT_FRUGAL);
        if mandate {
            add_aid_policies(&mut sim, AID_MANDATE);
        }
        open(&mut sim);
        let start = sim.world().journal.records().len();
        let week = run_production(sim.context_mut(), Batching::RELEASE);
        let w = sim.world();
        let aided: i32 = w.get::<DevelopmentState>().aid_aided.iter().sum();
        let records = &w.journal.records()[start..];
        let nations = w.get::<BankState>().reserve.len();
        assert_eq!(
            paid(records, nations).iter().sum::<i64>(),
            0,
            "a mandate pays nothing"
        );
        let mut spent = vec![0i64; week.input_cost.len()];
        for r in records {
            if let Account::Facility(f) = r.payer {
                spent[f as usize] += r.amount;
            }
        }
        (week, aided, spent)
    };
    let (without, none, spent_without) = week(false);
    let (with, aided, spent_with) = week(true);
    assert_eq!(none, 0, "frugal owners never buy");
    assert!(aided > 0, "under a mandate they buy");
    let bought = (0..with.input_cost.len()).find(|&f| {
        spent_with[f] > spent_without[f] && with.output_wage[f] > without.output_wage[f]
    });
    assert!(
        bought.is_some(),
        "a facility pays for its aid and makes more"
    );
}

#[test]
fn the_counters_start_again_each_week() {
    let mut sim = world(HABIT_CUSTOMARY);
    ProductionSystem.execute(sim.context_mut()).unwrap();
    let first: i32 = sim.world().get::<DevelopmentState>().aid_runs.iter().sum();
    assert!(first > 0, "a week counts runs");
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.aid_runs.fill(1_000);
    development.aid_aided.fill(1_000);
    ProductionSystem.execute(sim.context_mut()).unwrap();
    let facilities = sim.world().get::<FacilityTable>().count() as i32;
    let development = sim.world().get::<DevelopmentState>();
    let runs: i32 = development.aid_runs.iter().sum();
    assert!(
        runs > 0 && runs <= facilities,
        "{runs} runs of {facilities}"
    );
    assert!(development
        .aid_aided
        .iter()
        .zip(&development.aid_runs)
        .all(|(a, r)| a <= r));
}
