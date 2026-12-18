use super::*;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

/// A world just past its first quarter opening.
fn world() -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    while sim.turn() < 14 {
        sim.step().unwrap();
    }
    sim
}

/// Every scan with small steps, which put even a small table on several threads.
#[derive(Debug, PartialEq)]
struct Scanned {
    cargo: Vec<(i32, CargoLot)>,
    debts: Vec<(i32, i64)>,
    any_debt: bool,
    groups: BTreeMap<i32, Vec<i32>>,
    cash: i64,
}

fn scan(ctx: &SimContext, step: usize) -> Scanned {
    let wanted: BTreeSet<i32> = ctx
        .world
        .get::<AgentTable>()
        .group
        .iter()
        .copied()
        .collect();
    Scanned {
        cargo: cargo_lots(ctx, step, |_, lot| lot.title.is_some()),
        debts: debt_amounts_by(ctx, step, |debt| debt.outstanding > 0),
        any_debt: any_debt_by(ctx, step, |debt| debt.outstanding > 0),
        groups: group_rows_by(ctx, step, &wanted),
        cash: positive_row_cash_by(ctx, step, |row| row % 3 != 1),
    }
}

/// The same scans on the calling thread, written out row by row.
fn serial(ctx: &SimContext) -> Scanned {
    let agents = ctx.world.get::<AgentTable>();
    let table = ctx.world.get::<ContractTable>();
    let tolls = table
        .carriage_progress
        .values()
        .flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
    let debts = table.intermediation.debts.iter().chain(tolls);
    let mut groups = BTreeMap::<i32, Vec<i32>>::new();
    for (row, &group) in agents.group.iter().enumerate() {
        groups.entry(group).or_default().push(row as i32);
    }
    Scanned {
        cargo: ctx
            .world
            .get::<CargoTable>()
            .basis_lots()
            .filter(|(_, _, lot)| lot.title.is_some())
            .map(|(_, good, lot)| (good, lot))
            .collect(),
        debts: debts
            .filter(|debt| debt.outstanding > 0)
            .map(|debt| (debt.currency, debt.outstanding))
            .collect(),
        any_debt: table.intermediation.debts.iter().any(|d| d.outstanding > 0),
        groups,
        cash: (0..agents.cash.len())
            .filter(|row| row % 3 != 1)
            .fold(0i64, |sum, row| sum.saturating_add(agents.cash[row].max(0))),
    }
}

#[test]
fn parallel_opening_scans_find_what_the_serial_scans_find() {
    let mut sim = world();
    let expected = serial(sim.context());
    let rows = sim.context().world.get::<AgentTable>().cash.len();
    let lots = sim.context().world.get::<CargoTable>().count();
    assert!(
        rows > 4 && lots > 4,
        "tables too small to split: {rows} agents, {lots} cargo rows"
    );
    for workers in [1, 2, 4] {
        sim.set_workers(workers);
        let ctx = sim.context();
        for step in [1, 2, 3, CARGO_STEP] {
            assert_eq!(
                scan(ctx, step),
                expected,
                "{workers} workers, steps of {step}"
            );
        }
    }
}

#[test]
fn lot_list_scans_find_what_the_row_scan_finds() {
    let sim = world();
    let ctx = sim.context();
    let rows = ctx.world.get::<AgentTable>().cash.len() as i32;
    let groups = ctx.world.get::<AgentTable>().group.clone();
    let mut found = 0;
    for row in 0..rows {
        let account = Account::Merchant(row);
        let lots = owned_cargo(ctx, account);
        let by_rows = cargo_lots(ctx, CARGO_STEP, |holder, lot| {
            lot.title.map_or_else(
                || holder_owns(holder, account),
                |(title, _)| title == account,
            )
        });
        assert_eq!(lots, by_rows, "merchant {row}");
        found += lots.len();
    }
    for group in groups.into_iter().collect::<BTreeSet<_>>() {
        let owner = Account::Group(group);
        let by_rows = cargo_lots(ctx, CARGO_STEP, |_, lot| lot.title() == Some(owner));
        assert_eq!(titled_cargo(ctx, owner), by_rows, "group {group}");
    }
    assert!(found > 0, "no merchant holds cargo");
}
