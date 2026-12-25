//! A player's facility whose output has no market in reach makes what its warehouse takes.
use super::*;
use crate::agents::production::job::survey::Batching;
use crate::parallel::ForkJoin;
use crate::stats::series::idle::Outcome;

const INPUT: i32 = 7;
const BY_PRODUCT: i32 = 9;

/// 100 units of an input make 100 of a good; no aid, no higher grade.
const PLAYER: AidCase = AidCase {
    kind: 0,
    up: false,
    input: Some(INPUT),
    owner: OWNER_PLAYER,
    ..AID_CASE
};

#[derive(Debug, PartialEq, Eq)]
struct Week {
    outcome: u8,
    made: i64,
    used: i64,
    /// Of the good and its by-product, in the warehouse.
    stored: [i32; 2],
    sent: i32,
}

/// The lines of the case with a by-product of `quantity` units that sells at `cell`.
fn lines_with(case: AidCase, by_product: Option<(i32, i32)>) -> Lines {
    let mut lines = aid_lines(case);
    if case.input.is_some() {
        lines.quantity[0] = 100;
    }
    if let Some((quantity, cell)) = by_product {
        lines.start[1] += 1;
        lines.cell.push(cell);
        lines.good.push(BY_PRODUCT);
        lines.modifier.push(0);
        lines.quantity.push(quantity);
        lines.is_input.push(0);
        lines.output_mul.push(Fx::ONE_RAW);
        lines.up_good.push(-1);
        lines.up_cell.push(-1);
        lines.up_modifier.push(-1);
        lines.haul.push(0);
        lines.up_haul.push(0);
        lines.input_cells.push(Vec::new());
        lines
            .output_grades
            .push([8, 9, 10, 11].map(|g| (g, cell, 0, 0)));
        lines.specialty.push(0);
        lines.aid_kind.push(case.kind);
    }
    lines
}

fn week(case: AidCase, lines: &Lines, room: i64) -> Week {
    let input = case.input.unwrap();
    let mut done = None;
    let run = run_job_on(case, lines, |job| {
        job.warehouse = CargoCapacity {
            max_weight: room,
            max_size: room,
        };
        job.store.set_cap(0, input, 100);
        job.store.add(0, input, 99);
        job.execute_observed(|_| true, |_, _| false, |_, _| {});
        let stored = [1, BY_PRODUCT].map(|good| job.cargo.quantity_of(warehouse_holder(0), good));
        let used = 100 - job.store.held(0, input);
        done = Some((job.idle.outcome[0], job.idle.made[0], used, stored));
    });
    let (outcome, made, used, stored) = done.unwrap();
    Week {
        outcome,
        made,
        used,
        stored,
        sent: run.week.made.iter().sum(),
    }
}

fn assert_nothing_vanished(week: &Week) {
    let kept = week.stored.iter().sum::<i32>() + week.sent;
    assert_eq!(week.made, i64::from(kept), "{week:?}");
}

#[test]
fn a_week_larger_than_the_warehouse_runs_at_a_smaller_scale() {
    let case = AidCase {
        unsold: true,
        ..PLAYER
    };
    let lines = lines_with(case, None);
    for room in [1, 30, 99, 100, 500] {
        let week = week(case, &lines, room);
        assert_nothing_vanished(&week);
        assert_eq!(week.outcome, Outcome::Ran as u8);
        assert_eq!(week.stored, [room.min(100) as i32, 0]);
        assert_eq!(week.used, room.min(100), "inputs follow the scale");
    }
    let idle = week(case, &lines, 0);
    assert_eq!((idle.outcome, idle.made), (Outcome::NoDemand as u8, 0));
    assert_eq!(idle.used, 0);
}

#[test]
fn outputs_that_fit_one_by_one_are_counted_together() {
    let case = AidCase {
        unsold: true,
        ..PLAYER
    };
    let week = week(case, &lines_with(case, Some((60, -1))), 120);
    assert_nothing_vanished(&week);
    assert!((119..=120).contains(&week.made), "{week:?}");
    assert!(week.stored.iter().all(|&units| units > 0));
}

#[test]
fn a_line_without_a_market_beside_one_that_sells_fits_the_warehouse() {
    let lines = lines_with(PLAYER, Some((50, -1)));
    let week = |room| week(PLAYER, &lines, room);
    let scaled = week(20);
    assert_nothing_vanished(&scaled);
    assert_eq!(scaled.stored, [0, 20], "what cannot be sold comes first");
    assert!((40..=41).contains(&scaled.sent), "{scaled:?}");
    let whole = week(70);
    assert_nothing_vanished(&whole);
    assert_eq!((whole.stored, whole.sent), ([20, 50], 80));
    let full = week(0);
    assert_nothing_vanished(&full);
    assert_eq!(full.stored, [0, 0]);
}

/// The output's own grade has a market and the lower one has none: the inputs' grade decides.
#[test]
fn a_grade_without_a_market_goes_to_the_warehouse_only_when_it_is_made() {
    let with_input = |input| {
        let case = AidCase {
            input: Some(input),
            ..PLAYER
        };
        let mut lines = lines_with(case, None);
        lines.output_grades.last_mut().unwrap()[0].1 = -1;
        week(case, &lines, 0)
    };
    let sold = with_input(INPUT);
    assert_nothing_vanished(&sold);
    assert_eq!((sold.sent, sold.stored), (100, [0, 0]));
    let low = with_input(GoodId::from(GoodId(INPUT).base_index(), QualityGrade::Low).0);
    assert_eq!((low.outcome, low.made), (Outcome::NoDemand as u8, 0));
    assert_eq!(low.used, 0);
}

/// The crown wants 100 units of the good at 80 coins each, and its wallet just covers them.
const CROWN: AidCase = AidCase {
    unsold: true,
    input: None,
    wallet: 8_000,
    ..PLAYER
};

fn open_crown_budget(job: &mut ProductionJob) {
    let good = MetalGood {
        metal: 0,
        grade: 1000,
        par: 100,
        preempt: 80,
    };
    job.metal.goods.insert(1, good);
    job.metal.budget = PreemptBudget {
        gap_value: vec![10_000],
        floor: vec![0],
    };
}

/// The state's part of the aid comes out of the wallet before the crown buys.
#[test]
fn metal_the_crown_cannot_pay_for_beside_the_aid_is_not_dug() {
    for allowance in [Some(100), None] {
        let case = AidCase {
            kind: 1,
            aid_subsidy: 1000,
            room: 1_000,
            aid_quantity: 50,
            aid_stock: 50,
            prices: [10, 20, 2],
            allowance,
            ..CROWN
        };
        let run = run_aid_job(case, |job| {
            open_crown_budget(job);
            job.execute_observed(|_| true, |_, _| false, |_, _| {});
            let taken: i64 = job.metal.taken.iter().map(|sale| sale.units).sum();
            assert_eq!((job.idle.made[0], taken), (98, 98), "{allowance:?}");
        });
        assert_eq!(run.wallet, 8_000 - 98 - 98 * 80);
    }
}

#[test]
fn works_that_share_the_crowns_budget_plan_alike_on_several_threads() {
    let case = AidCase { copies: 2, ..CROWN };
    for workers in [1, 4] {
        run_aid_job(case, |job| {
            open_crown_budget(job);
            let sizes = Batching {
                batch: 2,
                chunk: 1,
                min_forked: 0,
            };
            let (fork, probe) = (ForkJoin::new(workers), Probe::default());
            job.execute_forked(fork, sizes, &probe, |_| true, |_, _| false, |_, _| {});
            assert_eq!(job.idle.made, [100, 0], "{workers} workers");
        });
    }
}
