//! Read-only scans of the large tables at a quarter opening, cut into row ranges for several
//! threads. Every scan returns what the serial scan finds, in the same row order, so the caller
//! applies it exactly as before; testing builds run the serial scan too and compare.
use crate::agents::cargo::{holder_owns, merchant_holder, warehouse_holder, CargoLot, CargoTable};
use crate::agents::intermediation::Debt;
use crate::agents::{AgentTable, ContractTable};
use crate::probe::Counter;
use crate::stats::Account;
use crate::SimContext;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Rows per range. A table shorter than one range is scanned on the calling thread. Tests pass
/// smaller steps to the `*_by` scans to reach the parallel path on a small world.
const DEBT_STEP: usize = 1 << 16;
const CARGO_STEP: usize = 1 << 15;
const AGENT_STEP: usize = 1 << 15;

/// `f` over the ranges of `0..len`, in range order, timed under `label`, counting which path ran.
fn ranges<R: Send>(
    ctx: &SimContext,
    label: &'static str,
    len: usize,
    step: usize,
    f: impl Fn(Range<usize>) -> R + Sync,
) -> Vec<R> {
    let probe = ctx.world.probe();
    let parallel = len > step && ctx.services.fork_join.workers() > 1;
    let counter = if parallel {
        Counter::OpeningScanParallel
    } else {
        Counter::OpeningScanSerial
    };
    probe.count(counter, 1);
    probe.count(Counter::OpeningScanRows, len as u64);
    probe.time(label, || {
        ctx.services.fork_join.map_ranges(probe, 0..len, step, f)
    })
}

/// The cargo lots `account` owns as `transfer_values` reads them: titled to it at any holder, or
/// untitled at its own holder. Same lots and order as filtering `CargoTable::basis_lots`.
pub(super) fn owned_cargo(ctx: &SimContext, account: Account) -> Vec<(i32, CargoLot)> {
    let keep = |holder, lot: &CargoLot| {
        lot.title.map_or_else(
            || holder_owns(holder, account),
            |(title, _)| title == account,
        )
    };
    // `holder_owns` accepts one holder for these accounts; a player owns several.
    let own = match account {
        Account::Merchant(id) => merchant_holder(id),
        Account::Facility(id) => warehouse_holder(id),
        _ => return cargo_lots(ctx, CARGO_STEP, keep),
    };
    lot_lists(ctx, Some(own), keep)
}

/// The cargo lots whose legal title is `owner`, in `basis_lots` order.
pub(super) fn titled_cargo(ctx: &SimContext, owner: Account) -> Vec<(i32, CargoLot)> {
    lot_lists(ctx, None, |_, lot| lot.title() == Some(owner))
}

/// `cargo_lots` read from the lot lists (`CargoTable::lots_where`) instead of one lot lookup
/// per cargo row: the same lots in the same order.
fn lot_lists(
    ctx: &SimContext,
    own_holder: Option<i32>,
    keep: impl Fn(i32, &CargoLot) -> bool,
) -> Vec<(i32, CargoLot)> {
    let cargo = ctx.world.get::<CargoTable>();
    let probe = ctx.world.probe();
    probe.count(Counter::OpeningScanLotLists, 1);
    let lots = probe.time("opening_scans/cargo_lists", || {
        cargo.lots_where(own_holder, &keep)
    });
    #[cfg(feature = "testing")]
    assert!(
        cargo
            .basis_lots()
            .filter(|(holder, _, lot)| keep(*holder, lot))
            .map(|(_, good, lot)| (good, lot))
            .eq(lots.iter().copied()),
        "the lot-list scan must find the row scan's lots"
    );
    lots
}

fn cargo_lots(
    ctx: &SimContext,
    step: usize,
    keep: impl Fn(i32, &CargoLot) -> bool + Sync,
) -> Vec<(i32, CargoLot)> {
    let cargo = ctx.world.get::<CargoTable>();
    let (holders, goods, units) = (cargo.holders(), cargo.goods(), cargo.quantities());
    let parts = ranges(ctx, "opening_scans/cargo", cargo.count(), step, |rows| {
        let mut found = Vec::new();
        for row in rows {
            let (holder, good) = (holders[row], goods[row]);
            found.extend(
                cargo
                    .basis
                    .lots((holder, good), units[row])
                    .filter(|lot| keep(holder, lot))
                    .map(|lot| (good, lot)),
            );
        }
        found
    });
    let lots: Vec<_> = parts.into_iter().flatten().collect();
    #[cfg(feature = "testing")]
    assert!(
        cargo
            .basis_lots()
            .filter(|(holder, _, lot)| keep(*holder, lot))
            .map(|(_, good, lot)| (good, lot))
            .eq(lots.iter().copied()),
        "the parallel cargo scan must find the serial scan's lots"
    );
    lots
}

/// `(currency, outstanding)` of the intermediation debts, then the carriage toll arrears, that
/// `keep` accepts, in the order of `debts.iter().chain(tolls)`.
pub(super) fn debt_amounts(
    ctx: &SimContext,
    keep: impl Fn(&Debt) -> bool + Sync,
) -> Vec<(i32, i64)> {
    debt_amounts_by(ctx, DEBT_STEP, keep)
}

fn debt_amounts_by(
    ctx: &SimContext,
    step: usize,
    keep: impl Fn(&Debt) -> bool + Sync,
) -> Vec<(i32, i64)> {
    let table = ctx.world.get::<ContractTable>();
    let debts = &table.intermediation.debts;
    let parts = ranges(ctx, "opening_scans/debts", debts.len(), step, |part| {
        debts[part]
            .iter()
            .filter(|debt| keep(debt))
            .map(|debt| (debt.currency, debt.outstanding))
            .collect::<Vec<_>>()
    });
    let tolls = table
        .carriage_progress
        .values()
        .flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
    let amounts: Vec<_> = parts
        .into_iter()
        .flatten()
        .chain(
            tolls
                .filter(|debt| keep(debt))
                .map(|debt| (debt.currency, debt.outstanding)),
        )
        .collect();
    #[cfg(feature = "testing")]
    {
        let tolls = table
            .carriage_progress
            .values()
            .flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
        assert!(
            debts
                .iter()
                .chain(tolls)
                .filter(|debt| keep(debt))
                .map(|debt| (debt.currency, debt.outstanding))
                .eq(amounts.iter().copied()),
            "the parallel debt scan must find the serial scan's debts"
        );
    }
    amounts
}

/// Whether any intermediation debt (not toll arrear) satisfies `test`.
pub(super) fn any_debt(ctx: &SimContext, test: impl Fn(&Debt) -> bool + Sync) -> bool {
    any_debt_by(ctx, DEBT_STEP, test)
}

fn any_debt_by(ctx: &SimContext, step: usize, test: impl Fn(&Debt) -> bool + Sync) -> bool {
    let debts = &ctx.world.get::<ContractTable>().intermediation.debts;
    let found = ranges(ctx, "opening_scans/debts", debts.len(), step, |part| {
        debts[part].iter().any(&test)
    })
    .contains(&true);
    #[cfg(feature = "testing")]
    assert_eq!(found, debts.iter().any(&test), "parallel debt test");
    found
}

/// The rows of each listed group in ascending row order; a listed group without rows is absent.
pub(super) fn group_rows(ctx: &SimContext, wanted: &BTreeSet<i32>) -> BTreeMap<i32, Vec<i32>> {
    group_rows_by(ctx, AGENT_STEP, wanted)
}

fn group_rows_by(ctx: &SimContext, step: usize, wanted: &BTreeSet<i32>) -> BTreeMap<i32, Vec<i32>> {
    let mut rows = BTreeMap::<i32, Vec<i32>>::new();
    if wanted.is_empty() {
        return rows;
    }
    let owners = &ctx.world.get::<AgentTable>().group;
    let parts = ranges(ctx, "opening_scans/agents", owners.len(), step, |part| {
        let start = part.start;
        owners[part]
            .iter()
            .enumerate()
            .filter(|&(_, &owner)| wanted.contains(&owner))
            .map(|(at, &owner)| (owner, (start + at) as i32))
            .collect::<Vec<_>>()
    });
    for (owner, row) in parts.into_iter().flatten() {
        rows.entry(owner).or_default().push(row);
    }
    ctx.world
        .probe()
        .count(Counter::OpeningGroupRowsIndexed, wanted.len() as u64);
    rows
}

/// Sum of the positive cash of the rows `count` accepts, saturating at `i64::MAX`. Every term is
/// at least zero, so the sum does not depend on how the rows are grouped.
pub(super) fn positive_row_cash(ctx: &SimContext, count: impl Fn(usize) -> bool + Sync) -> i64 {
    positive_row_cash_by(ctx, AGENT_STEP, count)
}

fn positive_row_cash_by(
    ctx: &SimContext,
    step: usize,
    count: impl Fn(usize) -> bool + Sync,
) -> i64 {
    let cash = &ctx.world.get::<AgentTable>().cash;
    let parts = ranges(ctx, "opening_scans/agents", cash.len(), step, |part| {
        part.filter(|&row| count(row))
            .fold(0i64, |sum, row| sum.saturating_add(cash[row].max(0)))
    });
    let total = parts.into_iter().fold(0i64, i64::saturating_add);
    #[cfg(feature = "testing")]
    assert_eq!(
        total,
        (0..cash.len())
            .filter(|&row| count(row))
            .fold(0i64, |sum, row| sum.saturating_add(cash[row].max(0))),
        "parallel row cash"
    );
    total
}

#[cfg(test)]
#[path = "scans_tests.rs"]
mod tests;
