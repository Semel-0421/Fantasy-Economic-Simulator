//! An unsold plot or any other live obligation delays reuse, even in a full town.
use crate::common::{assert_conserved, eras::build_in, saved_and_loaded};
use fes_core::Fx;
use fes_sim::agents::facilities::{founding, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::land::ClosedPlot;
use fes_sim::agents::{FacilityTable, LandState};
use fes_sim::stats::Account;
use fes_sim::Simulation;

fn workshop(sim: &Simulation) -> NewFacility {
    let table = sim.world().get::<FacilityTable>();
    let f = (0..table.count())
        .find(|&f| table.level[f] > 0 && table.group[f] >= 0 && table.owner[f] == OWNER_NPC)
        .unwrap();
    NewFacility {
        node: table.node[f],
        def_index: table.def_index[f],
        owner: OWNER_NPC,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: 0,
        method: table.method[f],
        method_turn: table.method_turn[f],
    }
}

fn row(sim: &mut Simulation, turn: i32) -> usize {
    let new = workshop(sim);
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = turn;
    let t = ctx.world.get::<FacilityTable>();
    let g = (0..t.count())
        .find(|&f| t.node[f] == new.node && t.group[f] >= 0)
        .map(|f| t.group[f])
        .unwrap();
    founding::found(&mut ctx.world, &ctx.services, new, g)
}

fn retired(sim: &mut Simulation, when: i32) -> usize {
    let new = workshop(sim);
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    let f = table.add(new);
    table.level[f] = 0;
    table.closed[f] = when;
    table.due[f] = when;
    f
}

#[test]
fn the_row_closed_longest_after_two_years() {
    let mut sim = build_in((1, 4), 42);
    let newer = retired(&mut sim, 1);
    let oldest = retired(&mut sim, 0);
    let next = retired(&mut sim, 0);
    let len = sim.world().get::<FacilityTable>().count();
    assert_eq!(row(&mut sim, 103), len);
    let node = sim.world().get::<FacilityTable>().node[oldest];
    let land = sim.context_mut().world.get_mut::<LandState>();
    land.closed.push(ClosedPlot {
        node,
        since: 0,
        owner: Account::Group(0),
        facility: oldest as i32,
        reserved: false,
        estate_week: -1,
    });
    assert_eq!(row(&mut sim, 104), next);
    sim.context_mut()
        .world
        .get_mut::<LandState>()
        .closed
        .clear();
    assert_eq!(row(&mut sim, 105), oldest);
    assert_eq!(row(&mut sim, 105), newer);
    let table = sim.world().get::<FacilityTable>();
    for f in [newer, oldest, next] {
        assert_eq!((table.closed[f], table.due[f], table.level[f]), (-1, -1, 1));
    }
}

#[test]
fn the_table_does_not_grow() {
    let mut sim = build_in((1, 4), 42);
    let f = retired(&mut sim, 0);
    for i in 1..=30 {
        assert_eq!(row(&mut sim, i * 104), f);
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        assert_eq!(table.count(), f + 1);
        table.level[f] = 0;
        table.closed[f] = i * 104;
    }
}

#[test]
fn at_era_one_alone_no_row_is_used_again() {
    let mut sim = build_in((1, 1), 42);
    let f = retired(&mut sim, 0);
    assert_eq!(row(&mut sim, 104), f + 1);
}

#[test]
fn an_old_receipt_stays_as_it_was() {
    use crate::trade_receipts::{apply, buy, empty_market, stock};
    use fes_sim::agents::{receipts::ReceiptBook, PlayerState};
    let mut sim = build_in((1, 4), 42);
    let (good, cell) = empty_market(&mut sim);
    let node = sim.world().get::<PlayerState>().node;
    let f = retired(&mut sim, 11);
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = 10;
    let table = ctx.world.get_mut::<FacilityTable>();
    table.node[f] = node;
    table.level[f] = 1;
    table.closed[f] = -1;
    stock(&mut sim, cell, Account::Facility(f as i32), 3);
    apply(&mut sim, &buy(good, 3));
    let old = sim
        .world()
        .get::<ReceiptBook>()
        .all()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        old.fills[0].source.unwrap().owner,
        Account::Facility(f as i32)
    );
    let before = fes_sim::views::receipt(&sim, old.id).unwrap();
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.level[f] = 0;
    table.closed[f] = 11;
    table.cash[f] = 0;
    assert_eq!(row(&mut sim, 200), f);
    assert_eq!(sim.world().get::<ReceiptBook>().get(old.id), Some(&old));
    assert_eq!(fes_sim::views::receipt(&sim, old.id), Some(before));
}

#[test]
fn a_used_row_saves_and_goes_on_the_same() {
    let mut one = build_in((1, 4), 42);
    let f = retired(&mut one, 0);
    let node = one.world().get::<FacilityTable>().node[f] as usize;
    let land = one.context_mut().world.get_mut::<LandState>();
    land.plots[node] += 1;
    land.used[node] += 1;
    assert_eq!(row(&mut one, 104), f);
    let mut eight = saved_and_loaded(&one);
    assert_eq!(
        fes_sim::testing::facility_row(one.world(), f),
        fes_sim::testing::facility_row(eight.world(), f)
    );
    one.set_workers(1);
    eight.set_workers(8);
    for week in 1..=26 {
        one.step().unwrap();
        eight.step().unwrap();
        assert_conserved(&one, "reopened workshop");
        assert!(one.save() == eight.save(), "week {week}");
    }
}

#[test]
fn a_reused_workshop_owes_no_tax_on_its_starting_cash() {
    use crate::era_founding::Town;
    use fes_sim::agents::{investment::InvestmentSystem, IncomeTaxState};

    let mut town = Town::new(&["mill"]);
    town.ready_for("bakery", 26);
    let f = retired(&mut town.sim, 0);
    let ctx = town.sim.context_mut();
    ctx.clock_mut().turn = 104;
    let tax = ctx.world.get_mut::<IncomeTaxState>();
    tax.facility_start.resize(f + 1, 9);
    tax.facility_dividends.resize(f + 1, 3);
    assert!(town.run(&mut InvestmentSystem::default()).is_empty());
    assert_eq!(town.table().level[f], 1);
    let cash = town.table().cash[f];
    assert!(cash > 0);
    let tax = town.sim.world().get::<IncomeTaxState>();
    assert_eq!(tax.facility_profit(f, cash), 0);
}
