//! Plan 4m Task 1: mining rights and quotas (spec G2 to G6). Both nations of the shipped sample
//! have sites of solith and argen.
use crate::common;

use common::metals::{
    capacity_of, idle_week, mines, move_coins, pin_production, remove_mines, rights,
    set_facility_cash, set_metal_price, set_turn, stage_output,
};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::production::lines_of;
use fes_sim::agents::requests::post::economics;
use fes_sim::agents::{BankState, IncomeTaxState, PlayerState};
use fes_sim::commands::mining::BuyMiningRight;
use fes_sim::economy::coinage::{ARGEN, SOLITH};
use fes_sim::economy::metals_math::mine_share;
use fes_sim::economy::mining_rights::{
    allowed_this_week, grant, set_up_rights, MiningRights, MiningRightsSystem, RightRefused,
};
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::System;
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, SimEventRecord, Simulation};
use std::collections::BTreeMap;

const YEAR: i32 = 52;
const TERM: i32 = 5 * YEAR;
/// 40 units x 1250 permille x 52 weeks.
const CAPACITY: i64 = 2600;
/// CAPACITY x 10_000 coins x 800 permille x 100 permille.
const SOLITH_FEE: i64 = 2_080_000;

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

/// One week of the rights' own system alone, at `turn`.
fn run_rights(sim: &mut Simulation, turn: i32) {
    set_turn(sim, turn);
    MiningRightsSystem
        .execute(sim.context_mut())
        .expect("rights");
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

/// Ends the right at `turn` with no cash to renew it.
fn end_right(sim: &mut Simulation, facility: usize, turn: i32) {
    let row = row(sim, facility);
    rights(sim).expires_turn[row] = turn;
    set_facility_cash(sim, facility, 0);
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
            assert!(dug(&sim, f) <= share, "{} over {share}", dug(&sim, f));
            total += dug(&sim, f);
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
        let dug: i64 = mines(&sim, metal).iter().map(|&f| dug(&sim, f)).sum();
        assert!(units(true) > 0, "part of the {name} is a grade higher");
        assert_eq!(dug, units(false), "{name}");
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
    assert_eq!(dug(&sim, mine), CAPACITY - CAPACITY / i64::from(YEAR));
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
    let week_with = |left: i32, short: i64| {
        let mut sim = world();
        let mine = mines(&sim, SOLITH)[0];
        let (turn, buffer) = (sim.turn(), buffer_of(&sim, mine));
        end_right(&mut sim, mine, turn + left);
        set_facility_cash(&mut sim, mine, SOLITH_FEE + buffer - short);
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
    assert_eq!(paid, Some(SOLITH_FEE));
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

/// The renewal of a year's first week asks the old year's fee, the dividend after it keeps the new
/// one: no mine loses its right by it.
#[test]
fn a_mine_renews_across_a_year_that_changes_its_fee() {
    for (price, permille) in [(7_500, 900), (11_000, 1_100)] {
        let mut sim = world();
        halve_quotas(&mut sim);
        let mine = mines(&sim, SOLITH)[0];
        let (key, end) = (key_of(&sim, mine), YEAR + 3);
        end_right(&mut sim, mine, end);
        let r = rights(&mut sim);
        (r.price_sum[key], r.price_weeks[key]) = (price * i64::from(YEAR), YEAR);
        set_turn(&mut sim, YEAR);
        let (old, buffer) = (SOLITH_FEE / 2, buffer_of(&sim, mine));
        let (new, held) = (old * permille / 1_000, old + buffer - 1);
        set_facility_cash(&mut sim, mine, held);

        idle_week(&mut sim, mine, YEAR);
        assert_eq!(fee_paid(&step(&mut sim)), None, "a coin short of it");
        let above = (held - new - buffer).max(0);
        let share = sim.context().services.database.config.dividend_share;
        let of_mine = |r: &&Record| r.payer == Account::Facility(mine as i32) && r.turn == YEAR;
        let records = sim.world().journal.records().iter().filter(of_mine);
        let paid = records.filter(|r| r.kind == TransferKind::Dividend);
        let paid: i64 = paid.map(|r| r.amount).sum();
        assert_eq!(paid, share.mul_int(above), "at {price}");
        assert_eq!(paid > 0, permille < 1_000);

        let mut renewed = None;
        for turn in YEAR + 1..=end {
            idle_week(&mut sim, mine, turn);
            let fee = fee_paid(&step(&mut sim));
            renewed = renewed.or(fee.map(|fee| (turn, fee)));
            assert!(renewed.is_some() || dividends(&sim, mine) == 0);
        }
        let when = if permille < 1_000 { YEAR + 1 } else { end };
        assert_eq!(renewed, Some((when, new)), "at {price}");
        assert_conserved(&sim, "a year with another fee");
    }
}

#[test]
fn savings_for_the_largest_fee_stay_in_range() {
    let mut sim = world();
    let mine = mines(&sim, SOLITH)[0];
    let key = key_of(&sim, mine);
    end_right(&mut sim, mine, TERM / 2);
    rights(&mut sim).open_quota[key] = i64::MAX;
    rights(&mut sim).open_capacity[key] = 1;
    let dividends = |sim: &Simulation| sim.world().get::<IncomeTaxState>().facility_dividends[mine];
    set_facility_cash(&mut sim, mine, SOLITH_FEE);
    step(&mut sim);
    assert_eq!(dividends(&sim), 0, "it saves for a fee it can never pay");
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
    assert_eq!(dug(&sim, mine), CAPACITY / 2);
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
            let ctx = sim.context_mut();
            let granted = grant(&mut ctx.world, &ctx.services, mine).expect("a right");
            assert_eq!(granted.fee, SOLITH_FEE / 2);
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
