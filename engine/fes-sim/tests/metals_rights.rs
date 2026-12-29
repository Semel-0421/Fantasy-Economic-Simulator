//! Plan 4m Task 1: mining rights and quotas (spec G2 to G6). Both nations of the shipped sample
//! have sites of solith and argen.
use crate::common;

use common::metals::{
    capacity_of, idle_week, mines, move_coins, pin_production, remove_mines, rights,
    set_facility_cash, set_metal_price, set_turn, stage_output,
};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::{GoodId, QualityGrade};
use fes_save::{read_save, write_save, RawSection};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::production::lines_of;
use fes_sim::agents::requests::post::economics;
use fes_sim::agents::{BankState, IncomeTaxState, PlayerState};
use fes_sim::commands::mining::BuyMiningRight;
use fes_sim::economy::coinage::{Coinage, ARGEN, SOLITH};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::metals_math::mine_share;
use fes_sim::economy::mining_rights::{
    allowed_this_week, close_year, grant, offer, record_dug, set_up_rights, MiningRights,
    MiningRightsSystem, RightRefused,
};
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::System;
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::views::metals;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, SimError, SimEventRecord, Simulation};
use std::collections::BTreeMap;

const YEAR: i32 = 52;
const TERM: i32 = 5 * YEAR;
/// 40 units x 1250 permille x 52 weeks.
const CAPACITY: i64 = 2600;
/// 10_000 coins x 800 permille x 100 permille.
const FEE_OF_A_UNIT: i64 = 800;
/// Of a mine that dug all it can.
const SOLITH_FEE: i64 = CAPACITY * FEE_OF_A_UNIT;

fn world() -> Simulation {
    build_sample(&[])
}

fn step(sim: &mut Simulation) -> Vec<SimEventRecord> {
    sim.step().expect("step").events
}

fn run_until(sim: &mut Simulation, turn: i32) -> Vec<SimEventRecord> {
    let mut events = Vec::new();
    while sim.turn() < turn {
        events.extend(step(sim));
    }
    events
}

/// One week of the rights alone, at `turn`: their system and the end of the week.
fn run_rights(sim: &mut Simulation, turn: i32) {
    set_turn(sim, turn);
    MiningRightsSystem
        .execute(sim.context_mut())
        .expect("rights");
    close_year(sim.context_mut());
}

fn read(sim: &Simulation) -> &MiningRights {
    sim.world().get::<MiningRights>()
}

fn row(sim: &Simulation, facility: usize) -> usize {
    read(sim).row(facility).expect("a right")
}

fn dug(sim: &Simulation, facility: usize) -> i64 {
    read(sim).dug[row(sim, facility)]
}

fn dug_last_year(sim: &Simulation, facility: usize) -> i64 {
    read(sim).dug_last_year[row(sim, facility)]
}

fn allowed(sim: &Simulation, facility: usize) -> Option<i64> {
    allowed_this_week(sim.world(), &sim.context().services, facility)
}

fn all_mines(sim: &Simulation) -> Vec<usize> {
    [mines(sim, SOLITH), mines(sim, ARGEN)].concat()
}

fn key_of(sim: &Simulation, facility: usize) -> usize {
    let r = read(sim);
    let row = row(sim, facility);
    MiningRights::key(r.nation[row] as usize, usize::from(r.metal[row]))
}

/// The mines by nation and metal.
fn mines_by_key(sim: &Simulation) -> BTreeMap<usize, Vec<usize>> {
    let mut by_key: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for f in all_mines(sim) {
        by_key.entry(key_of(sim, f)).or_default().push(f);
    }
    by_key
}

/// The year opens as if the nations had let their mines dig half of what they can.
fn halve_quotas(sim: &mut Simulation) {
    for (key, mines) in mines_by_key(sim) {
        let capacities: Vec<i64> = mines.iter().map(|&f| capacity_of(sim, f)).collect();
        let r = rights(sim);
        r.quota[key] = r.open_capacity[key] / 2;
        r.open_quota[key] = r.quota[key];
        for (&f, share) in mines.iter().zip(mine_share(r.quota[key], &capacities)) {
            let row = r.row(f).expect("a right");
            r.share[row] = share;
        }
    }
}

/// Ends the right at `turn` with no cash to renew it. The mine dug all it can last year.
fn end_right(sim: &mut Simulation, facility: usize, turn: i32) {
    let row = row(sim, facility);
    rights(sim).expires_turn[row] = turn;
    set_dug_last_year(sim, facility, CAPACITY);
    set_facility_cash(sim, facility, 0);
}

fn set_dug_last_year(sim: &mut Simulation, facility: usize, units: i64) {
    let row = row(sim, facility);
    rights(sim).dug_last_year[row] = units;
}

fn buy(sim: &mut Simulation, facility: usize) -> Result<i64, RightRefused> {
    let ctx = sim.context_mut();
    grant(&mut ctx.world, &ctx.services, facility).map(|granted| granted.fee)
}

/// Units the facilities of this type listed as made this quarter, of one good.
fn listed(sim: &Simulation, facility: usize, good: i32) -> i64 {
    let def = sim.world().get::<FacilityTable>().def_index[facility];
    let class = ProductionClass::FacilityListOutput as u8;
    let totals = &sim.world().production_evidence().current.totals;
    totals
        .iter()
        .filter(|(key, _)| (key.1, key.2, key.3) == (def, good, class))
        .map(|(_, row)| row.quantity)
        .sum()
}

fn item(sim: &Simulation, key: &str, grade: QualityGrade) -> i32 {
    let db = &sim.context().services.database;
    db.try_get_good(key, grade).expect("a good").0
}

fn wallet(sim: &Simulation, facility: usize) -> i64 {
    let nation = read(sim).nation[row(sim, facility)] as usize;
    sim.world().get::<BankState>().reserve[nation]
}

/// What the mine keeps for its costs before it pays a dividend: 26 full weeks of them.
fn buffer_of(sim: &Simulation, facility: usize) -> i64 {
    let (world, db) = (sim.world(), &sim.context().services.database);
    let (facilities, markets) = (world.get::<FacilityTable>(), world.get::<MarketStore>());
    let week = economics(db, facilities, markets, &lines_of(sim.context()), facility);
    (week.upkeep + week.inputs) * 26
}

fn facility_cash(sim: &Simulation, facility: usize) -> i64 {
    sim.world().get::<FacilityTable>().cash[facility]
}

#[test]
fn start_mines_hold_a_free_right() {
    let sim = world();
    let all = all_mines(&sim);
    assert!(!mines(&sim, SOLITH).is_empty() && !mines(&sim, ARGEN).is_empty());
    let mut held: Vec<usize> = read(&sim).facility.iter().map(|&f| f as usize).collect();
    held.sort_unstable();
    let mut expected = all.clone();
    expected.sort_unstable();
    assert_eq!(held, expected);
    assert!(read(&sim).expires_turn.iter().all(|&t| t == TERM));
    let records = sim.world().journal.records();
    assert!(records.iter().all(|r| r.kind != TransferKind::MiningRight));
}

#[test]
fn first_quota_is_what_the_mines_can_dig() {
    let sim = world();
    for (key, mines) in mines_by_key(&sim) {
        assert!(mines.iter().all(|&f| capacity_of(&sim, f) == CAPACITY));
        assert_eq!(read(&sim).quota[key], CAPACITY * mines.len() as i64);
        assert_eq!(read(&sim).open_quota[key], read(&sim).quota[key]);
        assert_eq!(read(&sim).open_capacity[key], read(&sim).quota[key]);
    }
}

#[test]
fn mine_digs_no_more_than_its_share() {
    let mut sim = world();
    halve_quotas(&mut sim);
    run_until(&mut sim, YEAR);
    for (key, mines) in mines_by_key(&sim) {
        let mut total = 0;
        for &f in &mines {
            let share = read(&sim).share[row(&sim, f)];
            let dug = dug_last_year(&sim, f);
            assert!(dug <= share, "{dug} over {share}");
            total += dug;
        }
        assert!(total > 0);
        assert!(total <= read(&sim).quota[key]);
    }
}

#[test]
fn quota_counts_every_grade() {
    let mut sim = world();
    run_until(&mut sim, YEAR);
    let year = sim.world().production_evidence().yearly.back();
    let totals = &year.expect("a closed year").totals;
    for (metal, name) in [(SOLITH, "solith"), (ARGEN, "argen")] {
        let mid = item(&sim, name, QualityGrade::Mid);
        let units = |above_mid: bool| -> i64 {
            totals
                .iter()
                .filter(|(key, _)| key.3 == ProductionClass::FacilityListOutput as u8)
                .filter(|(key, _)| {
                    key.2 >= 0 && GoodId(key.2).base_index() == GoodId(mid).base_index()
                })
                .filter(|(key, _)| !above_mid || key.2 > mid)
                .map(|(_, row)| row.quantity)
                .sum()
        };
        let mines = mines(&sim, metal);
        let dug: i64 = mines.iter().map(|&f| dug_last_year(&sim, f)).sum();
        assert!(units(true) > 0, "part of the {name} is a grade higher");
        assert_eq!(dug, units(false), "{name}");
        let published = metals(sim.context()).nations;
        let published: i64 = published.iter().map(|nation| nation.dug[metal]).sum();
        assert_eq!(published, dug, "{name} of the published year");
    }
}

#[test]
fn mine_without_a_right_stands_idle() {
    let mut sim = world();
    let mines = mines(&sim, SOLITH);
    for &mine in &mines {
        end_right(&mut sim, mine, 0);
    }
    run_until(&mut sim, 10);
    for grade in [QualityGrade::Mid, QualityGrade::High] {
        let solith = item(&sim, "solith", grade);
        assert_eq!(listed(&sim, mines[0], solith), 0);
    }
    assert_eq!(allowed(&sim, mines[0]), Some(0));
    assert_eq!(dug(&sim, mines[0]), 0);
}

#[test]
fn lapsed_right_stops_the_mine_at_once() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let others: Vec<usize> = all_mines(&sim).into_iter().filter(|&f| f != mine).collect();
    run_until(&mut sim, 20);
    let shares = |sim: &Simulation| -> Vec<i64> {
        others
            .iter()
            .map(|&f| read(sim).share[row(sim, f)])
            .collect()
    };
    let (before, shared) = (dug(&sim, mine), shares(&sim));
    assert!(before > 0);
    end_right(&mut sim, mine, 20);
    let events = run_until(&mut sim, 30);
    assert_eq!(dug(&sim, mine), before);
    assert_eq!(shares(&sim), shared);
    let lapsed: Vec<i32> = events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::MiningRightLapsed(l) => Some(l.facility),
            _ => None,
        })
        .collect();
    assert_eq!(lapsed, vec![mine as i32]);
}

#[test]
fn missed_week_is_lost() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    pin_production(&mut sim, mine);
    idle_week(&mut sim, mine, 5);
    run_until(&mut sim, YEAR);
    let year = dug_last_year(&sim, mine);
    assert_eq!(year, CAPACITY - CAPACITY / i64::from(YEAR));
}

#[test]
fn npc_mine_renews_when_it_can_pay() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let left = buffer_of(&sim, mine) + 700;
    end_right(&mut sim, mine, 3 + YEAR);
    set_facility_cash(&mut sim, mine, SOLITH_FEE + left);
    let before = wallet(&sim, mine);
    run_rights(&mut sim, 2);
    assert_eq!(
        facility_cash(&sim, mine),
        SOLITH_FEE + left,
        "not before its last year"
    );
    run_rights(&mut sim, 3);
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 3 + YEAR + TERM);
    assert_eq!(facility_cash(&sim, mine), left);
    assert_eq!(wallet(&sim, mine), before + SOLITH_FEE);
    assert_eq!(allowed(&sim, mine), Some(CAPACITY / i64::from(YEAR)));
}

#[test]
fn npc_mine_saves_the_fee_and_renews_in_its_last_year() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let paid = |sim: &Simulation| sim.world().get::<IncomeTaxState>().facility_dividends[mine];
    let ends = |sim: &Simulation| read(sim).expires_turn[row(sim, mine)];
    let last_year = 3;
    end_right(&mut sim, mine, last_year + YEAR);
    let saved = SOLITH_FEE * i64::from(TERM - YEAR - last_year) / i64::from(TERM);
    let mut events = Vec::new();
    let mut idle_week_with = |sim: &mut Simulation, coins| {
        set_facility_cash(sim, mine, coins);
        idle_week(sim, mine, sim.turn());
        events.extend(step(sim));
    };
    idle_week_with(&mut sim, saved);
    assert_eq!(paid(&sim), 0, "the saved part of the fee is no dividend");
    idle_week_with(&mut sim, 2 * saved);
    assert!(paid(&sim) > 0, "what it has above that is");

    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    run_rights(&mut sim, last_year - 1);
    assert_eq!(ends(&sim), last_year + YEAR, "not before its last year");
    set_turn(&mut sim, last_year);
    let whole = SOLITH_FEE + buffer_of(&sim, mine);
    idle_week_with(&mut sim, SOLITH_FEE);
    assert_eq!(ends(&sim), last_year + YEAR, "not without its buffer");
    idle_week_with(&mut sim, whole);
    assert_eq!(ends(&sim), last_year + YEAR + TERM, "in its last year");
    events.extend(run_until(&mut sim, last_year + YEAR + 1));
    let lapsed = |e: &SimEventRecord| matches!(e, SimEventRecord::MiningRightLapsed(_));
    assert!(!events.iter().any(lapsed));
}

#[test]
fn an_early_renewal_leaves_the_mine_its_buffer() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    pin_production(&mut sim, mine);
    let ends = |sim: &Simulation| read(sim).expires_turn[row(sim, mine)];
    let week_with = |sim: &mut Simulation, coins| {
        set_facility_cash(sim, mine, coins);
        step(sim);
        let world = sim.world();
        let payer = Account::Facility(mine as i32);
        let wages = |r: &&Record| r.payer == payer && r.kind == TransferKind::Wage;
        let paid: i64 = world
            .journal
            .records()
            .iter()
            .filter(wages)
            .map(|r| r.amount)
            .sum();
        assert!(paid > 0, "the week's wages are paid");
        assert!(world.journal.accruals().iter().all(|a| a.payer != payer));
        assert_eq!(world.get::<FacilityTable>().negative_cash_weeks[mine], 0);
    };
    let last = sim.turn() + 5;
    end_right(&mut sim, mine, last);
    let whole = SOLITH_FEE + buffer_of(&sim, mine);
    week_with(&mut sim, SOLITH_FEE + 500);
    week_with(&mut sim, whole - 1);
    assert_eq!(ends(&sim), last, "the fee would take its working cash");
    week_with(&mut sim, whole);
    assert_eq!(ends(&sim), last + TERM);
}

#[test]
fn a_right_that_ends_is_renewed_with_the_fee_alone() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 3);
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    run_rights(&mut sim, 2);
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 3);
    run_rights(&mut sim, 3);
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 3 + TERM);
}

/// The two mines of the flat start that held the fee, were refused for the buffer and paid the fee
/// out: one never held both, one came short of it by little for a while.
#[test]
fn a_mine_refused_only_for_its_buffer_keeps_what_the_renewal_asks() {
    let weeks = 8;
    let renewed_after = |held: &dyn Fn(i64) -> i64, found: i64| {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        let (first, whole) = (sim.turn(), SOLITH_FEE + buffer_of(&sim, mine));
        let end = first + weeks;
        end_right(&mut sim, mine, end);
        set_facility_cash(&mut sim, mine, held(whole));
        let mut renewed = None;
        for turn in first..=end {
            if turn == first + 3 {
                move_coins(&mut sim, Account::Facility(mine as i32), mine, found);
            }
            idle_week(&mut sim, mine, turn);
            step(&mut sim);
            let ends = read(&sim).expires_turn[row(&sim, mine)];
            renewed = renewed.or((ends > end).then_some(turn - first));
            let paid = sim.world().get::<IncomeTaxState>().facility_dividends[mine];
            assert!(renewed.is_some() || paid == 0, "a dividend from the fee");
        }
        assert_conserved(&sim, "a mine that saves for its right");
        renewed
    };
    let half = |whole| (whole + SOLITH_FEE) / 2;
    assert_eq!(renewed_after(&half, 0), Some(weeks), "with the fee alone");
    let short = renewed_after(&|whole| whole - 90_000, 160_000);
    assert_eq!(short, Some(3), "with what it kept and earned");
    let poor = renewed_after(&|_| SOLITH_FEE - 1, 0);
    assert_eq!(poor, None, "it never holds the fee");
}

/// The fee the mine paid in these events, if it renewed.
fn fee_paid(events: &[SimEventRecord]) -> Option<i64> {
    events.iter().find_map(|event| match event {
        SimEventRecord::MiningRightGranted(granted) => Some(granted.fee),
        _ => None,
    })
}

fn dividends(sim: &Simulation, mine: usize) -> i64 {
    sim.world().get::<IncomeTaxState>().facility_dividends[mine]
}

#[test]
fn a_mine_keeps_all_that_the_renewal_asks_only_in_its_last_year() {
    for units in [CAPACITY, CAPACITY / 6] {
        let fee = units * FEE_OF_A_UNIT;
        let week_with = |left: i32, short: i64| {
            let mut sim = world();
            let mine = mines(&sim, SOLITH)[0];
            let (turn, buffer) = (sim.turn(), buffer_of(&sim, mine));
            end_right(&mut sim, mine, turn + left);
            set_dug_last_year(&mut sim, mine, units);
            set_facility_cash(&mut sim, mine, fee + buffer - short);
            idle_week(&mut sim, mine, turn);
            let events = step(&mut sim);
            (sim, mine, fee_paid(&events))
        };
        let (sim, mine, paid) = week_with(YEAR + 1, 1);
        assert_eq!(paid, None);
        assert!(
            dividends(&sim, mine) > 0,
            "before its last year the part that passed"
        );
        let (sim, mine, paid) = week_with(YEAR, 1);
        assert_eq!((paid, dividends(&sim, mine)), (None, 0));

        let (mut sim, mine, paid) = week_with(YEAR, 0);
        assert_eq!(paid, Some(fee));
        let (turn, buffer) = (sim.turn(), buffer_of(&sim, mine));
        let before = dividends(&sim, mine);
        set_facility_cash(&mut sim, mine, buffer + 700);
        idle_week(&mut sim, mine, turn);
        step(&mut sim);
        assert!(
            dividends(&sim, mine) > before,
            "the dividends go on after the renewal"
        );
    }
}

/// The count of the year that ended is the fee from the new year's first week on, for the renewal
/// and for the dividend of that week alike.
#[test]
fn a_mine_renews_across_a_year_that_changes_its_fee() {
    let last = CAPACITY / 2;
    for permille in [900, 1_100] {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        let end = YEAR + 3;
        end_right(&mut sim, mine, end);
        set_dug_last_year(&mut sim, mine, last);
        let dug = last * permille / 1_000;
        let of_mine = row(&sim, mine);
        rights(&mut sim).dug[of_mine] = dug;
        set_turn(&mut sim, YEAR - 1);
        close_year(sim.context_mut());
        set_turn(&mut sim, YEAR);
        let new = dug * FEE_OF_A_UNIT;
        let held = last * FEE_OF_A_UNIT + buffer_of(&sim, mine) - 1;
        set_facility_cash(&mut sim, mine, held);

        let mut renewed = None;
        for turn in YEAR..=end {
            idle_week(&mut sim, mine, turn);
            let fee = fee_paid(&step(&mut sim));
            renewed = renewed.or(fee.map(|fee| (turn, fee)));
            assert!(renewed.is_some() || dividends(&sim, mine) == 0);
        }
        let when = if permille < 1_000 { YEAR } else { end };
        assert_eq!(renewed, Some((when, new)), "at {permille}");
        assert_conserved(&sim, "a year with another fee");
    }
}

/// The mine's nation has the coins and the need to take all its metal of the week.
fn crown_buys(sim: &mut Simulation, mine: usize) {
    let nation = read(sim).nation[row(sim, mine)] as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<Credibility>().emergency_weeks_left[nation] = 0;
    let coinage = world.get_mut::<Coinage>();
    for metal in [SOLITH, ARGEN] {
        coinage.start[metal][nation] -= coinage.bullion[metal][nation];
        coinage.bullion[metal][nation] = 0;
        coinage.cost[metal][nation] = 0;
    }
    move_coins(sim, Account::BankReserve(nation as i32), mine, 10_000_000);
}

/// What the mine digs in the last week of the year, and what the crown pays it for a unit.
const LAST_WEEK: i64 = CAPACITY / YEAR as i64;
const CROWN_PRICE: i64 = 8_000;

/// The last week of a year in which the mine digs all it can and with which its right ends. The
/// crown buys what it digs. The mine begins the week one coin short of an early renewal at the fee
/// of the year before, in which it dug `last` units, given its buffer. Returns what the week's
/// dividend took.
fn last_week(last: impl Fn(i64) -> i64) -> (Simulation, usize, i64) {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let ore = item(&sim, "solith", QualityGrade::Mid);
    // The first step opens the books that count the dividends.
    set_turn(&mut sim, YEAR - 2);
    step(&mut sim);
    let buffer = buffer_of(&sim, mine);
    let last = last(buffer);
    assert!((1..=CAPACITY).contains(&last), "{last}");
    end_right(&mut sim, mine, YEAR);
    set_dug_last_year(&mut sim, mine, last);
    let of_mine = row(&sim, mine);
    rights(&mut sim).dug[of_mine] = CAPACITY - LAST_WEEK;
    stage_output(&mut sim, mine, YEAR - 1, &[(ore, LAST_WEEK)]);
    crown_buys(&mut sim, mine);
    set_facility_cash(&mut sim, mine, last * FEE_OF_A_UNIT + buffer - 1);
    assert_eq!(fee_paid(&step(&mut sim)), None);
    assert_eq!(dug_last_year(&sim, mine), CAPACITY);
    let paid = dividends(&sim, mine);
    (sim, mine, paid)
}

/// The renewal in the new year's first week asks the fee of the year that just ended, its last week
/// included: the mine saved for it, not for the poorer year before.
#[test]
fn a_mine_whose_output_grows_holds_the_fee_on_the_day_it_is_asked() {
    // With what the crown pays the mine has the fee and two weeks' costs, of which it pays one.
    let enough = |buffer| {
        let cash = SOLITH_FEE - LAST_WEEK * CROWN_PRICE + 2 * buffer / 26;
        (cash - buffer) / FEE_OF_A_UNIT + 1
    };
    let (mut sim, mine, paid) = last_week(enough);
    let left = facility_cash(&sim, mine) - SOLITH_FEE;
    assert!(left >= 0, "{left}");
    assert_eq!(paid, 0, "a dividend from the fee");
    assert_eq!(fee_paid(&step(&mut sim)), Some(SOLITH_FEE));
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], YEAR + TERM);
    assert_conserved(&sim, "a year of growing output");

    let (_, _, paid) = last_week(|_| CAPACITY);
    assert!(
        paid > left,
        "the same week's dividend of a mine that has saved"
    );
}

#[test]
fn savings_for_the_largest_fee_stay_in_range() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, TERM / 2);
    set_dug_last_year(&mut sim, mine, i64::MAX);
    let dividends = |sim: &Simulation| sim.world().get::<IncomeTaxState>().facility_dividends[mine];
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    step(&mut sim);
    assert_eq!(dividends(&sim), 0, "it saves for a fee it can never pay");
}

/// User rule 2026-12-27: a renewal is paid by what the mine dug in the last whole year.
#[test]
fn a_renewal_costs_what_the_mine_dug_last_year() {
    for units in [1, 433, CAPACITY / 2, CAPACITY, 2 * CAPACITY] {
        let mut sim = world();
        halve_quotas(&mut sim);
        let mine = mines(&sim, SOLITH)[0];
        end_right(&mut sim, mine, 3);
        set_dug_last_year(&mut sim, mine, units);
        let this_year = row(&sim, mine);
        rights(&mut sim).dug[this_year] = 77;
        let fee = units * FEE_OF_A_UNIT;
        set_facility_cash(&mut sim, mine, fee - 1);
        assert_eq!(buy(&mut sim, mine), Err(RightRefused::NoFunds));
        set_facility_cash(&mut sim, mine, fee);
        let before = wallet(&sim, mine);
        assert_eq!(buy(&mut sim, mine), Ok(fee), "{units} units");
        assert_eq!(wallet(&sim, mine), before + fee);
        assert_eq!(facility_cash(&sim, mine), 0);
    }
    let argen = |units| {
        let mut sim = world();
        let mine = mines(&sim, ARGEN)[0];
        end_right(&mut sim, mine, 3);
        set_dug_last_year(&mut sim, mine, units);
        set_facility_cash(&mut sim, mine, SOLITH_FEE);
        buy(&mut sim, mine)
    };
    assert_eq!(argen(100), Ok(100 * FEE_OF_A_UNIT * 80 / 100), "at its par");
}

#[test]
fn a_right_that_ends_with_the_year_is_paid_by_that_year() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, YEAR);
    run_until(&mut sim, YEAR);
    let ended = read(&sim).dug_last_year.clone();
    let units = dug_last_year(&sim, mine);
    assert!(units > 0 && units != CAPACITY, "{units}");
    assert!(read(&sim).dug.iter().all(|&dug| dug == 0));
    set_facility_cash(&mut sim, mine, units * FEE_OF_A_UNIT);
    let events = step(&mut sim);
    let fees: Vec<(i32, i64)> = events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::MiningRightGranted(g) => Some((g.facility, g.fee)),
            _ => None,
        })
        .collect();
    assert_eq!(fees, vec![(mine as i32, units * FEE_OF_A_UNIT)]);
    assert_eq!(read(&sim).dug_last_year, ended);
    let week = allowed(&sim, mine).expect("a mine");
    assert!(dug(&sim, mine) <= week, "the new year counts from nothing");
}

#[test]
fn a_mine_that_dug_nothing_renews_for_nothing() {
    for coins in [0, 5_000] {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        end_right(&mut sim, mine, 3);
        set_dug_last_year(&mut sim, mine, 0);
        set_facility_cash(&mut sim, mine, coins);
        let before = wallet(&sim, mine);
        run_rights(&mut sim, 3);
        assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 3 + TERM);
        assert_eq!(facility_cash(&sim, mine), coins);
        assert_eq!(wallet(&sim, mine), before);
    }
}

#[test]
fn a_lapsed_mine_comes_back_after_an_idle_year() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 20);
    let of_mine = row(&sim, mine);
    rights(&mut sim).dug[of_mine] = 500;
    for turn in 20..2 * YEAR {
        run_rights(&mut sim, turn);
        assert_eq!(allowed(&sim, mine), Some(0), "week {turn}");
        if turn == YEAR {
            assert_eq!(dug_last_year(&sim, mine), 500);
        }
    }
    run_rights(&mut sim, 2 * YEAR);
    assert_eq!(read(&sim).expires_turn[of_mine], 2 * YEAR + TERM);
    assert_eq!(facility_cash(&sim, mine), 0);

    pin_production(&mut sim, mine);
    set_facility_cash(&mut sim, mine, 100_000);
    step(&mut sim);
    assert!(dug(&sim, mine) > 0, "it digs again");
}

#[test]
fn a_mine_with_no_right_before_pays_for_its_share() {
    let mut sim = world();
    halve_quotas(&mut sim);
    let mine = mines(&sim, SOLITH)[0];
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    let held = row(&sim, mine);
    rights(&mut sim).remove_row(held);
    assert_eq!(buy(&mut sim, mine), Ok(SOLITH_FEE / 2));
    assert_eq!(dug_last_year(&sim, mine), 0);
}

#[test]
fn npc_mine_waits_when_it_cannot_pay() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 3);
    run_rights(&mut sim, 3);
    assert_eq!(allowed(&sim, mine), Some(0));
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    run_rights(&mut sim, 4);
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 4 + TERM);
    assert!(allowed(&sim, mine) > Some(0));
}

/// Gives the mine to the player, who stands there with `coins`.
fn own_mine(sim: &mut Simulation, mine: usize, coins: i64) {
    let world = &mut sim.context_mut().world;
    let facilities = world.get_mut::<FacilityTable>();
    facilities.owner[mine] = OWNER_PLAYER;
    let node = facilities.node[mine];
    world.get_mut::<PlayerState>().node = node;
    set_player_coins(sim, mine, coins);
}

fn purse(sim: &Simulation, mine: usize) -> i32 {
    let node = sim.world().get::<FacilityTable>().node[mine] as usize;
    sim.context().services.get::<NodeTable>().continent[node]
}

fn player_coins(sim: &Simulation, mine: usize) -> i64 {
    sim.world().get::<PlayerState>().coins[purse(sim, mine) as usize]
}

fn set_player_coins(sim: &mut Simulation, mine: usize, coins: i64) {
    let player = Account::Player(purse(sim, mine));
    let held = player_coins(sim, mine);
    move_coins(sim, player, mine, coins - held);
    assert_eq!(player_coins(sim, mine), coins);
}

fn refusal(sim: &Simulation, facility: usize) -> Option<String> {
    let command = BuyMiningRight {
        facility: facility as i32,
    };
    let result = command.validate(sim.context());
    result.reject().map(|reason| reason.text)
}

#[test]
fn player_buys_and_renews_a_right() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 0);
    own_mine(&mut sim, mine, SOLITH_FEE - 1);
    assert_eq!(refusal(&sim, mine).as_deref(), Some("Not enough cash."));
    set_player_coins(&mut sim, mine, 2 * SOLITH_FEE);

    let before = wallet(&sim, mine);
    let buy = BuyMiningRight {
        facility: mine as i32,
    };
    assert_eq!(buy.validate(sim.context()), CommandResult::Ok);
    buy.apply(sim.context_mut());
    assert_eq!(player_coins(&sim, mine), SOLITH_FEE);
    assert_eq!(wallet(&sim, mine), before + SOLITH_FEE);
    // The old right ended this very turn, so it runs on from here.
    let ends = read(&sim).expires_turn[row(&sim, mine)];
    assert_eq!(ends, TERM);
    let events = step(&mut sim);
    let granted = events.iter().any(|e| {
        matches!(e, SimEventRecord::MiningRightGranted(g)
            if (g.facility, g.expires_turn, g.fee) == (mine as i32, TERM, SOLITH_FEE))
    });
    assert!(granted);

    let early = "The right has more than a year left.";
    set_turn(&mut sim, ends - YEAR - 1);
    assert_eq!(refusal(&sim, mine).as_deref(), Some(early));
    set_turn(&mut sim, ends - YEAR);
    set_player_coins(&mut sim, mine, SOLITH_FEE);
    assert_eq!(refusal(&sim, mine), None);
    buy.apply(sim.context_mut());
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], ends + TERM);

    let node = sim.world().get::<FacilityTable>().node[mine];
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    let other = (0..facilities.count()).find(|&f| facilities.node[f] != node);
    let other = other.expect("another facility");
    facilities.node[other] = node;
    facilities.owner[other] = OWNER_PLAYER;
    let not_a_mine = "Only a solith or argen mine needs a mining right.";
    assert_eq!(refusal(&sim, other).as_deref(), Some(not_a_mine));
}

#[test]
fn a_player_renews_by_what_the_mine_dug() {
    for units in [0, 433] {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        end_right(&mut sim, mine, 0);
        set_dug_last_year(&mut sim, mine, units);
        let fee = units * FEE_OF_A_UNIT;
        if fee > 0 {
            own_mine(&mut sim, mine, fee - 1);
            assert_eq!(refusal(&sim, mine).as_deref(), Some("Not enough cash."));
        }
        own_mine(&mut sim, mine, fee);
        assert_eq!(refusal(&sim, mine), None);
        let buy = BuyMiningRight {
            facility: mine as i32,
        };
        buy.apply(sim.context_mut());
        assert_eq!(player_coins(&sim, mine), 0);
        assert_eq!(read(&sim).expires_turn[row(&sim, mine)], TERM);
    }
}

/// The player's command runs before the week's renewals, and its preview before the week.
#[test]
fn a_new_years_first_command_pays_by_the_year_that_ended() {
    for (older, ended) in [(0, 1_000), (1_000, 100), (1_000, 0)] {
        let mut sim = world();
        let [mine, other] = mines(&sim, SOLITH)[..2] else {
            panic!("two solith mines")
        };
        set_turn(&mut sim, YEAR - 1);
        for f in [mine, other] {
            end_right(&mut sim, f, YEAR);
            set_dug_last_year(&mut sim, f, older);
            record_dug(&mut sim.context_mut().world, f, ended);
            idle_week(&mut sim, f, YEAR - 1);
        }
        own_mine(&mut sim, mine, 0);
        assert_eq!(fee_paid(&step(&mut sim)), None);
        assert_eq!(sim.turn(), YEAR);

        let fee = ended * FEE_OF_A_UNIT;
        let buy = BuyMiningRight {
            facility: mine as i32,
        };
        if fee > 0 {
            set_player_coins(&mut sim, mine, fee - 1);
            assert!(sim.preview(&buy).reject().is_some(), "a coin short");
        }
        set_player_coins(&mut sim, mine, fee);
        set_facility_cash(&mut sim, other, fee);
        assert_eq!(sim.preview(&buy), CommandResult::Ok);
        let shown = offer(sim.world(), &sim.context().services, mine);
        assert_eq!(shown.map(|offer| offer.fee), Ok(fee), "{older}, {ended}");
        sim.queue(Box::new(buy));
        let events = step(&mut sim);
        for f in [mine, other] {
            let asked = events.iter().find_map(|e| match e {
                SimEventRecord::MiningRightGranted(g) if g.facility == f as i32 => Some(g.fee),
                _ => None,
            });
            assert_eq!(asked, Some(fee), "mine {f}: {older}, {ended}");
        }
        assert_eq!(player_coins(&sim, mine), 0);
    }
}

#[test]
fn a_renewal_for_nothing_is_not_repeated() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 3);
    set_dug_last_year(&mut sim, mine, 0);
    assert_eq!(buy(&mut sim, mine), Ok(0));
    assert_eq!(buy(&mut sim, mine), Err(RightRefused::TooEarly));
    assert_eq!(read(&sim).expires_turn[row(&sim, mine)], 3 + TERM);
}

#[test]
fn the_counts_of_another_metal_are_not_read() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let argen = mines(&sim, ARGEN)[0];
    end_right(&mut sim, mine, 3);
    let held = row(&sim, mine);
    rights(&mut sim).dug[held] = 2 * CAPACITY;
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.def_index[mine] = facilities.def_index[argen];
    set_facility_cash(&mut sim, mine, 2 * SOLITH_FEE);
    // The nations let their mines dig all they can, so the share is the capacity.
    let first = capacity_of(&sim, mine) * FEE_OF_A_UNIT * 80 / 100;
    let offered = offer(sim.world(), &sim.context().services, mine);
    assert_eq!(offered.map(|offer| offer.fee), Ok(first));
    run_rights(&mut sim, 1);
    assert_eq!(facility_cash(&sim, mine), 2 * SOLITH_FEE - first);
    let new = row(&sim, mine);
    assert_eq!((read(&sim).dug[new], read(&sim).dug_last_year[new]), (0, 0));
}

#[test]
fn right_follows_the_mine_to_a_new_owner() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let before = read(&sim).clone();
    own_mine(&mut sim, mine, 0);
    let wallet_before = wallet(&sim, mine);
    run_rights(&mut sim, 1);
    assert_eq!(read(&sim).facility, before.facility);
    assert_eq!(read(&sim).expires_turn, before.expires_turn);
    assert_eq!(wallet(&sim, mine), wallet_before);
}

#[test]
fn right_bought_mid_year_digs_its_part_of_the_year() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    assert_eq!(capacity_of(&sim, mine), CAPACITY);
    pin_production(&mut sim, mine);
    end_right(&mut sim, mine, 0);
    run_until(&mut sim, YEAR / 2);
    assert_eq!(dug(&sim, mine), 0);
    let key = key_of(&sim, mine);
    let quota = read(&sim).quota[key];
    set_facility_cash(&mut sim, mine, SOLITH_FEE + 100_000);
    step(&mut sim);
    assert_eq!(read(&sim).share[row(&sim, mine)], CAPACITY / 2);
    // The lapsed right's share of the year goes as the new one comes.
    assert_eq!(read(&sim).quota[key], quota - CAPACITY + CAPACITY / 2);
    assert_eq!(dug(&sim, mine), 50);
    while sim.turn() < YEAR {
        assert_eq!(allowed(&sim, mine), Some(50));
        step(&mut sim);
    }
    assert_eq!(dug_last_year(&sim, mine), CAPACITY / 2);
}

#[test]
fn two_rights_granted_in_one_year_get_the_same_ratio() {
    for swap in [false, true] {
        let mut sim = world();
        halve_quotas(&mut sim);
        let mines = mines(&sim, SOLITH);
        assert!(mines.len() >= 2, "the sample has two solith mines");
        let (first, second) = if swap {
            (mines[1], mines[0])
        } else {
            (mines[0], mines[1])
        };
        for (week, mine) in [(13, first), (26, second)] {
            end_right(&mut sim, mine, 0);
            set_facility_cash(&mut sim, mine, SOLITH_FEE);
            set_turn(&mut sim, week);
            assert_eq!(buy(&mut sim, mine), Ok(SOLITH_FEE), "by what it dug");
        }
        let share = |f: usize| read(&sim).share[row(&sim, f)];
        assert_eq!(share(first), CAPACITY / 2 * 39 / 52);
        assert_eq!(share(second), CAPACITY / 2 * 26 / 52);
    }
}

#[test]
fn cap_cuts_the_lowest_grade_first() {
    for mode in ["lod.mode,1", "lod.mode,2"] {
        let mut sim = build_sample(&[mode]);
        let mine = mines(&sim, SOLITH)[0];
        for other in mines(&sim, SOLITH).into_iter().filter(|&f| f != mine) {
            idle_week(&mut sim, other, 0);
        }
        let mid = item(&sim, "solith", QualityGrade::Mid);
        let high = item(&sim, "solith", QualityGrade::High);
        stage_output(&mut sim, mine, 0, &[(high, 10), (mid, 40)]);
        let row = row(&sim, mine);
        rights(&mut sim).share[row] = 40 * i64::from(YEAR);
        step(&mut sim);
        assert_eq!(listed(&sim, mine, mid), 30, "{mode}");
        assert_eq!(listed(&sim, mine, high), 10, "{mode}");
        assert_eq!(dug(&sim, mine), 40, "{mode}");
    }
}

#[test]
fn quota_is_clamped_when_capacity_fell_and_no_price_was_seen() {
    let mut sim = world();
    let key = key_of(&sim, mines(&sim, SOLITH)[0]);
    let mines = &mines_by_key(&sim)[&key];
    assert!(mines.len() >= 2, "the nation has two solith mines");
    rights(&mut sim).capital_cell[key] = -1;
    end_right(&mut sim, mines[0], 10);
    let lapsed = row(&sim, mines[0]);
    rights(&mut sim).dug[lapsed] = 1;
    for turn in 0..=YEAR {
        run_rights(&mut sim, turn);
    }
    assert_eq!(
        read(&sim).open_capacity[key],
        CAPACITY * (mines.len() as i64 - 1)
    );
    assert_eq!(read(&sim).quota[key], read(&sim).open_capacity[key]);
    assert_eq!(read(&sim).share[row(&sim, mines[0])], 0);
}

#[test]
fn quota_follows_last_years_price() {
    for (price, permille) in [(11_000, 1100), (7_500, 900), (9_000, 1000)] {
        let mut sim = world();
        halve_quotas(&mut sim);
        let mine = mines(&sim, SOLITH)[0];
        let key = key_of(&sim, mine);
        let quota = read(&sim).quota[key];
        let nation = read(&sim).nation[row(&sim, mine)];
        let services = &sim.context().services;
        let nodes = services.get::<NodeTable>();
        let capital = services.get::<NodeBanks>().nation_node(nodes, nation);
        let mid = item(&sim, "solith", QualityGrade::Mid);
        set_metal_price(&mut sim, capital as usize, mid, price);
        for turn in 0..YEAR {
            run_rights(&mut sim, turn);
        }
        assert_eq!(read(&sim).quota[key], quota);
        run_rights(&mut sim, YEAR);
        assert_eq!(read(&sim).quota[key], quota * permille / 1000, "at {price}");
        assert_eq!(read(&sim).open_quota[key], read(&sim).quota[key]);
    }
}

#[test]
fn nation_without_a_site_has_no_quota() {
    let mut sim = world();
    let first = read(&sim).nation[row(&sim, mines(&sim, SOLITH)[0])] as usize;
    remove_mines(&mut sim, first, ARGEN);
    let with = all_mines(&sim)
        .into_iter()
        .filter(|&f| sim.world().get::<FacilityTable>().level[f] > 0)
        .map(|f| key_of(&sim, f))
        .collect::<Vec<_>>();
    let without: Vec<usize> = (0..read(&sim).quota.len())
        .filter(|key| !with.contains(key))
        .collect();
    assert!(!without.is_empty());
    let events = run_until(&mut sim, 5);
    for turn in 5..=YEAR {
        run_rights(&mut sim, turn);
    }
    for &key in &without {
        assert_eq!(read(&sim).quota[key], 0);
        let rows = read(&sim).facility.len();
        assert!((0..rows).all(|row| {
            let r = read(&sim);
            MiningRights::key(r.nation[row] as usize, usize::from(r.metal[row])) != key
        }));
    }
    assert!(!events.iter().any(|e| e.name().starts_with("MiningRight")));
}

#[test]
fn sites_of_a_nationless_continent_stand_idle() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let outside = {
        let services = &sim.context().services;
        let nodes = services.get::<NodeTable>();
        let banks = services.get::<NodeBanks>();
        (0..nodes.count() as i32)
            .find(|&n| banks.nation_of(nodes, n) < 0)
            .expect("a node outside every nation")
    };
    let ctx = sim.context_mut();
    ctx.world.get_mut::<FacilityTable>().node[mine] = outside;
    set_up_rights(&mut ctx.world, &ctx.services);
    assert_eq!(read(&sim).row(mine), None);
    for turn in 0..=YEAR {
        run_rights(&mut sim, turn);
        assert_eq!(allowed(&sim, mine), Some(0));
    }
    assert_eq!(read(&sim).row(mine), None);
    let ctx = sim.context_mut();
    let refused = grant(&mut ctx.world, &ctx.services, mine);
    assert_eq!(refused, Err(RightRefused::NoNation));
}

#[test]
fn other_mines_are_not_capped() {
    let ore_mine = |sim: &Simulation| {
        let db = &sim.context().services.database;
        let facilities = sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .find(|&f| db.facilities[facilities.def_index[f] as usize].key == "mine")
            .expect("an ore mine")
    };
    let mut free = world();
    let mine = ore_mine(&free);
    assert_eq!(allowed(&free, mine), None);
    let mut capped = world();
    for f in all_mines(&capped) {
        end_right(&mut capped, f, 0);
    }
    step(&mut free);
    step(&mut capped);
    let ore = item(&free, "ore", QualityGrade::Mid);
    assert!(listed(&free, mine, ore) > 0);
    assert_eq!(listed(&capped, mine, ore), listed(&free, mine, ore));
}

#[test]
fn saved_capital_cell_outside_the_markets_is_refused() {
    for cell in [i32::MAX, 0] {
        let mut sim = world();
        let cells = sim.world().get::<MarketStore>().cell_count() as i32;
        let refused = cell >= cells;
        rights(&mut sim).capital_cell[0] = cell;
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let loaded = Simulation::load(db, map, &sim.save());
        assert_eq!(loaded.is_err(), refused, "cell {cell} of {cells}");
    }
}

#[test]
fn a_single_rights_section_with_a_cell_outside_the_markets_is_refused() {
    let mut sim = world();
    rights(&mut sim).capital_cell[0] = i32::MAX;
    let section = sim
        .world()
        .sections()
        .into_iter()
        .find(|s| s.key == "economy.mining_rights")
        .unwrap();
    let mut fresh = world();
    assert!(fresh.context_mut().world.load_section(&section).is_err());
}

#[test]
fn rights_are_saved_and_loaded_and_fees_conserve_coins() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    end_right(&mut sim, mine, 10);
    run_until(&mut sim, 10);
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    let events = run_until(&mut sim, 12);
    let granted = events
        .iter()
        .any(|e| matches!(e, SimEventRecord::MiningRightGranted(_)));
    assert!(granted);
    assert_conserved(&sim, "after a fee");
    assert_saved_and_loaded(&sim);
}

fn rights_section(sim: &Simulation) -> RawSection {
    let sections = sim.world().sections();
    let of_rights = |s: &RawSection| s.key == "economy.mining_rights";
    sections.into_iter().find(of_rights).expect("the rights")
}

#[test]
fn last_years_count_is_saved_and_loaded() {
    let mut sim = world();
    for (dug, nth) in rights(&mut sim).dug_last_year.iter_mut().zip(1..) {
        *dug = 100 * nth;
    }
    assert_saved_and_loaded(&sim);
    let mut other = world();
    let section = rights_section(&sim);
    other.context_mut().world.load_section(&section).unwrap();
    assert_eq!(read(&other), read(&sim));

    let last = read(&sim).dug_last_year.clone();
    let broken = [
        [&last[..], &[1]].concat(),
        last[1..].to_vec(),
        Vec::new(),
        [&[-1], &last[1..]].concat(),
    ];
    for count in broken {
        rights(&mut sim).dug_last_year = count.clone();
        let section = rights_section(&sim);
        let loaded = other.context_mut().world.load_section(&section);
        assert!(loaded.is_err(), "{count:?}");
    }
}

#[test]
fn a_negative_output_is_not_counted() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    for (units, counted) in [(-5, 0), (7, 7), (-5, 7)] {
        record_dug(&mut sim.context_mut().world, mine, units);
        assert_eq!(dug(&sim, mine), counted);
    }
    assert_saved_and_loaded(&sim);
}

/// A save between a year's last week and the next one's first.
#[test]
fn a_save_between_two_years_goes_on_as_the_world_that_went_on() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    pin_production(&mut sim, mine);
    end_right(&mut sim, mine, YEAR);
    run_until(&mut sim, YEAR);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Simulation::load(db, map, &sim.save()).expect("load");
    assert_eq!(read(&loaded), read(&sim));
    assert_eq!(dug_last_year(&loaded, mine), CAPACITY);
    pin_production(&mut loaded, mine);
    for _ in 0..2 {
        assert_eq!(step(&mut loaded), step(&mut sim));
        assert_eq!(loaded.world_hash(), sim.world_hash());
    }
}

/// The world as its save of version 1, which ends before the count of the last year, loads it; or
/// what is left of version 2 without that count.
fn load_without_last_year(sim: &Simulation, version: i32) -> Result<Simulation, SimError> {
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let column = 4 + 8 * read(sim).facility.len();
    let of_rights = |s: &&mut RawSection| s.key == "economy.mining_rights";
    let section = sections.iter_mut().find(of_rights).expect("the rights");
    section.bytes.truncate(section.bytes.len() - column);
    section.version = version;
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &write_save(&header, &sections))
}

#[test]
fn an_older_save_counts_its_fees_on_the_share_until_its_year_turns() {
    let mut sim = world();
    halve_quotas(&mut sim);
    let mine = mines(&sim, SOLITH)[0];
    let end = YEAR - 2;
    end_right(&mut sim, mine, end);
    record_dug(&mut sim.context_mut().world, mine, 433);
    for turn in [0, end] {
        set_turn(&mut sim, turn);
        let mut old = load_without_last_year(&sim, 1).expect("an older save");
        assert_eq!(read(&old).dug_last_year, read(&old).share);
        assert_eq!(read(&old).dug, read(&sim).dug);
        set_facility_cash(&mut old, mine, SOLITH_FEE);
        assert_eq!(buy(&mut old, mine), Ok(SOLITH_FEE / 2), "at {turn}");
    }

    let mut old = load_without_last_year(&sim, 1).expect("an older save");
    for turn in end..YEAR {
        run_rights(&mut old, turn);
    }
    set_turn(&mut old, YEAR);
    set_facility_cash(&mut old, mine, SOLITH_FEE);
    assert_eq!(buy(&mut old, mine), Ok(433 * FEE_OF_A_UNIT));

    let refused = load_without_last_year(&sim, 2);
    assert!(refused.is_err(), "version 2 has the count");
}

/// Version 1 moved nothing at a year's end: its save from there holds the ended year as this year's.
#[test]
fn an_older_save_from_between_two_years_pays_by_the_year_that_ended() {
    for units in [0, 433] {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        end_right(&mut sim, mine, YEAR);
        record_dug(&mut sim.context_mut().world, mine, units);
        set_turn(&mut sim, YEAR);
        let mut old = load_without_last_year(&sim, 1).expect("an older save");
        assert_eq!(read(&old).dug_last_year, read(&sim).dug);
        assert!(read(&old).dug.iter().all(|&dug| dug == 0));
        set_facility_cash(&mut old, mine, SOLITH_FEE);
        assert_eq!(buy(&mut old, mine), Ok(units * FEE_OF_A_UNIT));
    }
}
