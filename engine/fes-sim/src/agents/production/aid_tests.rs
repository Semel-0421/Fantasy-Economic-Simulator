//! Aid policies through the production week (aid redesign 5.3, DEC-150): funding, the shared
//! cap, the serial and the forked job, and the weekly counters.
use super::job::survey::Batching;
use super::lines::output_cells;
use super::lines_cache::shared_lines;
use super::{
    aid_week, ensure_rows, open_aid_week, open_subsidies, refresh_subsidy_rates, run_production,
    seasonal_output, ProductionSystem, Week,
};
use crate::agents::development::{AidPolicy, SubsidyPolicy, AID_MANDATE, AID_SUBSIDY};
use crate::agents::groups::{HABIT_CUSTOMARY, HABIT_FRUGAL};
use crate::agents::money_ledger::state_excess;
use crate::agents::{BankState, DevelopmentState, FacilityTable, GroupTable, PurseState};
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::MarketStore;
use crate::pipeline::System;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{survey_definitions_in, Simulation, SimulationBuilder};
use fes_core::testing::written_roads_data_dir;
use std::sync::Arc;

/// The survey world after six weeks: every owner `habit`, every facility rich, no product
/// subsidy, every nation well above its reserve target.
fn world(habit: u8) -> Simulation {
    let (db, map) = survey_definitions_in(written_roads_data_dir());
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
        *cash += 100_000_000;
    }
    w.get_mut::<DevelopmentState>().subsidies.clear();
    for reserve in &mut w.get_mut::<BankState>().reserve {
        *reserve += 1_000_000_000;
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
        let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe];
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

/// Whether facility `f`'s recipe has an aid line.
fn has_aid(sim: &Simulation, f: usize) -> bool {
    let db = &sim.context().services.database;
    let def = sim.world().get::<FacilityTable>().def_index[f] as usize;
    !db.recipes[db.facilities[def].method(db.era()).recipe]
        .aids
        .is_empty()
}

/// Every (nation, first output) of a facility without an aid line that no recipe with an aid line
/// makes, so a product subsidy on them never reaches an aided facility.
fn aidless_goods(sim: &Simulation) -> Vec<(i32, i32)> {
    let db = &sim.context().services.database;
    let w = sim.world();
    let bases = db.base_good_count() as i32;
    let facilities = w.get::<FacilityTable>();
    let recipe = |f: usize| {
        &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe]
    };
    let mut out: Vec<(i32, i32)> = Vec::new();
    for (f, &key) in aid_week(w, db).key.iter().enumerate() {
        let good = recipe(f).outputs.first().map_or(-1, |o| o.good.0);
        if key >= 0 && !has_aid(sim, f) && !out.contains(&(key / bases, good)) {
            out.push((key / bases, good));
        }
    }
    for f in (0..facilities.count()).filter(|&f| has_aid(sim, f)) {
        for o in &recipe(f).outputs {
            out.retain(|&(_, g)| g != o.good.0);
        }
    }
    assert!(!out.is_empty(), "no good made only without an aid");
    out
}

/// Product subsidies on the first outputs of the facilities without an aid line.
fn add_product_subsidies(sim: &mut Simulation) {
    let goods = aidless_goods(sim);
    let subsidies = &mut sim
        .context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .subsidies;
    for (nation, good) in goods {
        subsidies.push(SubsidyPolicy {
            nation,
            good,
            end_year: 99,
        });
    }
}

/// The nations with an aided good, each once.
fn funded_nations(sim: &Simulation) -> Vec<i32> {
    let mut nations: Vec<i32> = aided_goods(sim).iter().map(|g| g.0).collect();
    nations.sort_unstable();
    nations.dedup();
    nations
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

/// The subsidies paid per nation to facilities with an aid line (aid grants: product subsidies
/// never reach them) and to the others (product subsidies: they buy no aid).
fn paid_kinds(sim: &Simulation, records: &[Record]) -> [Vec<i64>; 2] {
    let nations = left(sim).len();
    let mut paid = [vec![0; nations], vec![0; nations]];
    for r in records {
        if let (Account::BankReserve(n), Account::Facility(f), TransferKind::Subsidy) =
            (r.payer, r.payee, r.kind)
        {
            paid[usize::from(!has_aid(sim, f as usize))][n as usize] += r.amount;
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
    let nations = funded_nations(&sim);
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

/// One week with aid subsidies on the aided goods and product subsidies on the aidless ones, as
/// asked; `room` replaces each funded nation's room. Per nation: the aid grants and the product
/// subsidies paid, and the room left.
fn subsidy_week(aid: bool, product: bool, room: Option<&[i64]>) -> [Vec<i64>; 3] {
    let mut sim = world(HABIT_CUSTOMARY);
    if aid {
        add_aid_policies(&mut sim, AID_SUBSIDY);
    }
    if product {
        add_product_subsidies(&mut sim);
    }
    open(&mut sim);
    let nations = funded_nations(&sim);
    for &n in &nations {
        assert_eq!(
            left(&sim)[n as usize],
            cap(&sim, n),
            "one cap, not one a kind"
        );
    }
    if let Some(room) = room {
        let development = sim.context_mut().world.get_mut::<DevelopmentState>();
        for &n in &nations {
            development.subsidy_left[n as usize] = room[n as usize];
        }
    }
    let start = sim.world().journal.records().len();
    run_production(sim.context_mut(), Batching::RELEASE);
    let [grants, products] = paid_kinds(&sim, &sim.world().journal.records()[start..]);
    [grants, products, left(&sim)]
}

#[test]
fn product_and_aid_subsidies_share_one_cap() {
    let [grants_alone, none, _] = subsidy_week(true, false, None);
    assert!(
        none.iter().all(|&p| p == 0),
        "no product subsidy without a policy"
    );
    let [none, products_alone, _] = subsidy_week(false, true, None);
    assert!(
        none.iter().all(|&p| p == 0),
        "no aid grant without a policy"
    );
    // One coin short of what both kinds pay on their own: the shared room runs out, and each
    // kind still draws on it.
    let room: Vec<i64> = (0..grants_alone.len())
        .map(|n| grants_alone[n] + products_alone[n] - 1)
        .collect();
    let [grants, products, after] = subsidy_week(true, true, Some(&room));
    let both: Vec<usize> = (0..room.len())
        .filter(|&n| grants_alone[n] > 0 && products_alone[n] > 0)
        .collect();
    assert!(!both.is_empty(), "a nation pays both kinds");
    for n in both {
        assert!(
            grants[n] > 0 && products[n] > 0,
            "nation {n}: both kinds paid"
        );
        assert_eq!(grants[n] + products[n], room[n], "nation {n}: one room");
        assert_eq!(after[n], 0, "nation {n}: the room runs out");
    }
}

/// The week's results the serial and the forked job must agree on.
#[derive(Debug, PartialEq)]
struct Outcome {
    week: Week,
    records: Vec<Record>,
    cash: i64,
    reserve: Vec<i64>,
    /// The room before the week, and after.
    room: Vec<i64>,
    left: Vec<i64>,
    runs: Vec<i32>,
    aided: Vec<i32>,
    observations: crate::stats::production_accounts::ProductionEvidence,
    hash: u64,
    save: Vec<u8>,
}

/// The coins the nation of `Funding::Short` keeps in its reserve.
const SHORT_RESERVE: i64 = 5;
/// The room the other funded nation has left in `Funding::Short`.
const SHORT_ROOM: i64 = 25;

/// What the aided nation of a funded week meets.
#[derive(Clone, Copy, Debug)]
enum Funding {
    /// Every funded nation as it opened the week.
    Open,
    /// Its reserve below its first grant, the other nation's room nearly gone.
    Short,
    /// Every output cell of its facilities full.
    Blocked,
}

/// The output cells of `nation`'s facilities; no other facility sells in those cells.
fn nation_cells(sim: &mut Simulation, nation: usize) -> Vec<usize> {
    let lines = shared_lines(sim.context_mut());
    let w = sim.world();
    let float = &w.get::<PurseState>().node_float;
    let facilities = w.get::<FacilityTable>();
    let mine: Vec<usize> = (0..facilities.count())
        .filter(|&f| float[facilities.node[f] as usize] == nation as i32)
        .collect();
    let mut cells: Vec<usize> = mine
        .iter()
        .flat_map(|&f| output_cells(&lines, f))
        .filter_map(|c| usize::try_from(c).ok())
        .collect();
    cells.sort_unstable();
    cells.dedup();
    for f in (0..facilities.count()).filter(|f| !mine.contains(f)) {
        assert!(
            output_cells(&lines, f).all(|c| !cells.contains(&(c as usize))),
            "facility {f} of another nation sells in a blocked cell"
        );
    }
    cells
}

/// A field is worked whatever room the shelves have; without a coin it buys no aid.
fn empty_the_fields(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let db = &ctx.services.database;
    let facilities = ctx.world.get_mut::<FacilityTable>();
    for f in 0..facilities.count() {
        let method = db.facilities[facilities.def_index[f] as usize].method(db.era());
        if seasonal_output(db, &db.recipes[method.recipe]).is_some() {
            facilities.cash[f] = 0;
        }
    }
}

/// A funded week with aid subsidies on the aided goods and product subsidies on the aidless
/// ones of every nation but `aided`, so that `aided` pays aid grants only.
fn funded_week(workers: usize, sizes: Batching, aided: usize, funding: Funding) -> Outcome {
    let mut sim = world(HABIT_CUSTOMARY);
    add_aid_policies(&mut sim, AID_SUBSIDY);
    add_product_subsidies(&mut sim);
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.subsidies.retain(|p| p.nation as usize != aided);
    open(&mut sim);
    let nations = funded_nations(&sim);
    assert_eq!(nations.len(), 2, "two funded nations");
    match funding {
        Funding::Open => {}
        Funding::Short => {
            let other = other_of(&nations, aided);
            let w = &mut sim.context_mut().world;
            w.get_mut::<BankState>().reserve[aided] = SHORT_RESERVE;
            w.get_mut::<DevelopmentState>().subsidy_left[other] = SHORT_ROOM;
        }
        Funding::Blocked => {
            let cells = nation_cells(&mut sim, aided);
            let markets = sim.context_mut().world.get_mut::<MarketStore>();
            for cell in cells {
                let room = markets.consign_room(cell);
                assert!(markets.consign_owned(cell, Account::Households(0), room));
            }
            empty_the_fields(&mut sim);
        }
    }
    let room = left(&sim);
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
        room,
        left: development.subsidy_left.clone(),
        runs: development.aid_runs.clone(),
        aided: development.aid_aided.clone(),
        observations: w.production_evidence().clone(),
        hash: sim.world_hash(),
        save: sim.save(),
    }
}

fn other_of(nations: &[i32], nation: usize) -> usize {
    nations
        .iter()
        .map(|&n| n as usize)
        .find(|&n| n != nation)
        .unwrap()
}

/// The serial week, after checking that a forced fork gives the same.
fn forked_as_serial(aided: usize, funding: Funding) -> Outcome {
    let serial = funded_week(1, Batching::RELEASE, aided, funding);
    for workers in [2, 4] {
        let sizes = Batching {
            batch: 8,
            chunk: 3,
            min_forked: 0,
        };
        let forked = funded_week(workers, sizes, aided, funding);
        assert!(
            forked == serial,
            "{funding:?}, {workers} workers: the forked week differs"
        );
    }
    serial
}

/// The nation that pays aid grants when only aid is subsidised, and the other funded nation.
fn aided_and_other() -> (usize, usize) {
    let [grants, _, _] = subsidy_week(true, false, None);
    let nations = funded_nations(&world(HABIT_CUSTOMARY));
    let aided = grants
        .iter()
        .position(|&g| g > 0)
        .expect("a nation pays aid grants");
    (aided, other_of(&nations, aided))
}

/// The subsidies `nation` paid to facilities, in order.
fn subsidies(week: &Outcome, nation: usize) -> Vec<i64> {
    week.records
        .iter()
        .filter(|r| {
            r.payer == Account::BankReserve(nation as i32)
                && matches!(r.payee, Account::Facility(_))
                && r.kind == TransferKind::Subsidy
        })
        .map(|r| r.amount)
        .collect()
}

#[test]
fn a_short_reserve_and_a_short_room_bind_alike_serial_and_forked() {
    let (short, other) = aided_and_other();
    let open = funded_week(1, Batching::RELEASE, short, Funding::Open);
    let grant = subsidies(&open, short)[0];
    assert!(SHORT_RESERVE < grant && grant < open.room[short]);
    assert!(SHORT_ROOM < open.room[other]);

    let week = forked_as_serial(short, Funding::Short);
    assert_eq!(
        subsidies(&week, short),
        [SHORT_RESERVE],
        "the reserve binds"
    );
    assert_eq!(week.reserve[short], 0);
    assert_eq!(week.left[short], week.room[short] - SHORT_RESERVE);
    assert_eq!((week.room[other], week.left[other]), (SHORT_ROOM, 0));
    assert_eq!(subsidies(&week, other).iter().sum::<i64>(), SHORT_ROOM);
    assert!(week.aided.iter().sum::<i32>() > 0, "aided runs are counted");
}

#[test]
fn a_blocked_destination_gets_no_grant_serial_and_forked() {
    let (blocked, other) = aided_and_other();
    let week = forked_as_serial(blocked, Funding::Blocked);
    assert!(subsidies(&week, blocked).is_empty(), "no grant");
    assert!(week.room[blocked] > 0);
    assert_eq!(week.left[blocked], week.room[blocked], "room unchanged");
    assert!(
        !subsidies(&week, other).is_empty(),
        "the other nation still pays"
    );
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
