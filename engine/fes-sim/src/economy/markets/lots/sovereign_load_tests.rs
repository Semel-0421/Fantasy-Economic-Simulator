//! Plan 4m Task 3A: a save whose sovereign lots `consign_sovereign` would have refused is refused
//! on load (`MarketStore::validate_sovereign_lots`). Each case writes one lot past the intake.
use super::{LotBook, ShelfCustody};
use crate::agents::{BankState, NobleState};
use crate::economy::coinage::{Coinage, SOLITH};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;

/// Nation 0's capital: its noble, its nation, the market and its mid, high solith and produce
/// cells, and a market of another continent and one of the same continent with mid solith.
struct Seats {
    noble: Account,
    crown: Account,
    mid: usize,
    high: usize,
    produce: usize,
    abroad_produce: usize,
    home_mid_off_capital: usize,
}

fn world() -> (Simulation, Seats) {
    let data = FileDataSource::new(flat_free_data_dir());
    let sim = SimulationBuilder::from_data(&data, 42)
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let house = ctx.services.get::<NodeBanks>().nation_node(nodes, 0) as usize;
    let market = nodes.core[house] as usize;
    let db = &ctx.services.database;
    let solith = db.try_get_good("solith", QualityGrade::Low).unwrap().0;
    let produce = db.try_get_good("produce", QualityGrade::Mid).unwrap().0;
    let markets = ctx.world.get::<MarketStore>();
    let grades = markets.grade_cells(market, solith);
    let mid = grades[QualityGrade::Mid as usize].unwrap();
    let mid_good = markets.cell_good[mid];
    let home = nodes.continent[market];
    let abroad_produce = (0..nodes.count())
        .filter(|&n| nodes.continent[n] != home)
        .find_map(|n| markets.try_find_cell(n, produce))
        .expect("produce on another continent");
    let home_mid_off_capital = (0..nodes.count())
        .filter(|&n| n != market && nodes.continent[n] == home)
        .find_map(|n| markets.try_find_cell(n, mid_good))
        .expect("mid solith off the capital");
    let seats = Seats {
        noble: Account::Noble(house as i32),
        crown: Account::BankReserve(0),
        mid,
        high: grades[QualityGrade::High as usize].unwrap(),
        produce: markets.try_find_cell(market, produce).unwrap(),
        abroad_produce,
        home_mid_off_capital,
    };
    (sim, seats)
}

/// Where a case writes its lot: (cell, owner, agency custodian).
type Lot = (usize, Account, Option<Account>);
type Case = fn(&Seats) -> Lot;

/// Writes one lot past the intake; with `custody`, held in agency for that custodian.
fn write_lot(book: &mut LotBook, cell: usize, owner: Account, custody: Option<Account>) {
    assert!(book.insert(cell, owner, 3, 25, (None, None)));
    if let Some(custodian) = custody {
        let sequence = book.next_sequence - 1;
        book.custody.entry(cell).or_default().insert(
            sequence,
            ShelfCustody {
                contract: 1,
                custodian,
            },
        );
    }
}

/// Whether the market validation and a load each refuse the world with this one lot written.
fn refused(edit: impl FnOnce(&Seats) -> Lot) -> (String, bool) {
    let (mut sim, seats) = world();
    let (cell, owner, custody) = edit(&seats);
    let ctx = sim.context_mut();
    write_lot(
        &mut ctx.world.get_mut::<MarketStore>().lots,
        cell,
        owner,
        custody,
    );
    if (cell, owner) == (seats.mid, seats.crown) {
        // The lot is bullion on offer.
        let coinage = ctx.world.get_mut::<Coinage>();
        assert_eq!(coinage.offer_bullion(0, SOLITH, 3), 3);
    }
    let ctx = sim.context();
    let message = match ctx.world.get::<MarketStore>().validate_sovereign_lots(ctx) {
        Err(err) => err.to_string(),
        Ok(()) => String::new(),
    };
    let services = &ctx.services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let load = Simulation::load(db, map, &sim.save()).is_err();
    (message, load)
}

#[test]
fn a_lawful_sovereign_lot_loads() {
    for edit in [
        (|s: &Seats| (s.mid, s.crown, None)) as Case,
        |s| (s.high, s.noble, None),
        |s| (s.home_mid_off_capital, s.noble, None),
        |s| (s.produce, s.crown, None),
    ] {
        assert_eq!(refused(edit), (String::new(), false));
    }
}

#[test]
fn sovereign_lots_consign_sovereign_would_refuse_are_refused_on_load() {
    let cases: [(&str, Case); 7] = [
        ("off its owner's continent", |s| {
            (s.abroad_produce, s.noble, None)
        }),
        ("a nation's, off its continent", |s| {
            (s.abroad_produce, s.crown, None)
        }),
        ("a noble id out of range", |s| {
            (s.produce, Account::Noble(i32::MAX), None)
        }),
        ("a nation id out of range", |s| {
            (s.produce, Account::BankReserve(i32::MAX), None)
        }),
        ("a nation's raw metal of another grade", |s| {
            (s.high, s.crown, None)
        }),
        ("a nation's raw metal off its capital", |s| {
            (s.home_mid_off_capital, s.crown, None)
        }),
        ("a sovereign lot in agency", |s| {
            (s.produce, s.noble, Some(Account::Group(0)))
        }),
    ];
    for (case, edit) in cases {
        let (message, load) = refused(edit);
        assert!(
            message.contains("Invalid sovereign lot"),
            "{case}: {message:?}"
        );
        assert!(load, "{case}: the load is refused");
    }
}

#[test]
fn a_sovereign_custodian_is_refused_on_load() {
    for custodian in [|s: &Seats| s.crown, |s: &Seats| s.noble] {
        let (message, load) = refused(|s| (s.produce, Account::Group(0), Some(custodian(s))));
        assert!(message.contains("Invalid sovereign lot"), "{message:?}");
        assert!(load);
    }
}

#[test]
fn the_seats_have_purses() {
    let (sim, seats) = world();
    let Account::Noble(house) = seats.noble else {
        unreachable!()
    };
    assert!((house as usize) < sim.world().get::<NobleState>().cash.len());
    assert!(!sim.world().get::<BankState>().reserve.is_empty());
}
