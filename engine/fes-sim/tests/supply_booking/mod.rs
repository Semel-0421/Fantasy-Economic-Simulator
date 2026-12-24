use super::{add_row, scene, Account, AgentTable, ContractTable, DeliveryTerm, MarketStore, BUYER};
use fes_sim::world::RoadDistances;

fn booked_round_trip(detailed: bool) {
    let mut s = scene(detailed, 0, 0, 100_000);
    let row = add_row(&mut s.sim, s.from, -1);
    let roads = s.sim.context().services.get::<RoadDistances>();
    let repeat = 1 + roads.turns(s.from, s.to).unwrap() + roads.turns(s.to, s.from).unwrap();
    let first = s.sim.context().turn();
    let units = repeat + 1;
    let world = &mut s.sim.context_mut().world;
    world.get_mut::<AgentTable>().home[row as usize] = s.from;
    assert!(world
        .get_mut::<MarketStore>()
        .consign_owned(s.cell, Account::Merchant(row), units));
    let id = s.contract(DeliveryTerm::SupplierCarries, 1, units, 0);
    let table = s.sim.context_mut().world.get_mut::<ContractTable>();
    table.seller[0] = !row;
    let terms = table.intermediation.supply.get_mut(&id).unwrap();
    terms.shipper = Some(Account::Merchant(row));
    terms.linked_shipment = Some(row);

    for _ in 0..units {
        s.turn();
    }
    let schedule = &s.world_contracts().intermediation.supply[&id].dispatch_schedule;
    let loads: Vec<_> = schedule
        .iter()
        .map(|load| (load.dispatch_turn, load.units))
        .collect();
    assert_eq!(loads, [(first, 1), (first + repeat, repeat)]);
    s.run_out(repeat + 2);
    assert_eq!(s.shelf(Account::Group(BUYER)), units);
    assert!(s.breaches.is_empty(), "{:?}", s.breaches);
}

#[test]
fn booked_detailed_row_returns_for_the_last_dispatch() {
    booked_round_trip(true);
}

#[test]
fn booked_aggregate_row_reserves_the_empty_return_interval() {
    booked_round_trip(false);
}

fn restore_between_legs(s: &super::Scene) -> super::Scene {
    use super::{LodState, Scene, Simulation};

    let services = &s.sim.context().services;
    let mut restored = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("restore between the outbound leg and return");
    // The normal pipeline recomputes LOD each week. This fixture runs only the merchant and
    // supply passes and fixes that unsaved service to exercise one mode throughout.
    restored
        .context_mut()
        .services
        .get_mut::<LodState>()
        .detail
        .clone_from(&s.sim.context().services.get::<LodState>().detail);
    Scene {
        sim: restored,
        from: s.from,
        to: s.to,
        cell: s.cell,
        to_cell: s.to_cell,
        carrier: s.carrier,
        breaches: s.breaches.clone(),
    }
}

fn company_competition(detailed: bool, members: usize) {
    use super::{GroupTable, KIND_TRADING_COMPANY, SELLER};

    let mut s = scene(detailed, 0, 0, 1_000_000);
    s.sim.context_mut().world.get_mut::<GroupTable>().kind[SELLER as usize] = KIND_TRADING_COMPANY;
    let rows: Vec<_> = (0..members)
        .map(|_| add_row(&mut s.sim, s.from, SELLER))
        .collect();
    let roads = s.sim.context().services.get::<RoadDistances>();
    let repeat = 1 + roads.turns(s.from, s.to).unwrap() + roads.turns(s.to, s.from).unwrap();
    let first = s.sim.context().turn();
    let weeks = repeat + members as i32;
    assert!(s
        .sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(s.cell, Account::Group(SELLER), weeks * 2));
    let old = s.contract(DeliveryTerm::SupplierCarries, 1, weeks, 0);
    let new = (members == 1).then(|| s.contract(DeliveryTerm::SupplierCarries, 1, weeks, 0));
    s.turn();

    let mut restored = restore_between_legs(&s);
    for _ in 0..(2 * repeat + 3) {
        s.turn();
        restored.turn();
        assert_eq!(s.sim.world_hash(), restored.sim.world_hash());
    }
    let table = s.world_contracts();
    let loads = |id| {
        table.intermediation.supply[&id]
            .dispatch_schedule
            .iter()
            .map(|load| {
                (
                    load.dispatch_turn,
                    table.detailed_carriage[&load.shipment].row,
                    load.units,
                )
            })
            .collect::<Vec<_>>()
    };
    let primary = loads(old);
    assert_eq!(primary[0], (first, rows[0], 1));
    assert!(primary
        .iter()
        .any(|&(turn, row, _)| turn == first + repeat && row == rows[0]));
    if let Some(new) = new {
        // Lower contract ID takes the vehicle on both eligible dates.
        assert_eq!(
            primary,
            [(first, rows[0], 1), (first + repeat, rows[0], repeat)]
        );
        assert!(loads(new).is_empty());
        assert_eq!(s.breaches, [(SELLER, weeks as i64, 0)]);
    } else {
        // The members stagger weekly departures, then repeat after each empty return.
        assert_eq!(
            primary,
            [
                (first, rows[0], 1),
                (first + 1, rows[1], 1),
                (first + repeat, rows[0], repeat - 1),
                (first + repeat + 1, rows[1], 1),
            ]
        );
        assert!(s.breaches.is_empty(), "{:?}", s.breaches);
    }
    assert_eq!(s.shelf(Account::Group(BUYER)), weeks);
    assert_eq!(table.count(), 0);
}

#[test]
fn detailed_company_calendar_resolves_overlapping_lanes_by_contract_id() {
    company_competition(true, 1);
}

#[test]
fn aggregate_company_calendar_resolves_overlapping_lanes_by_contract_id() {
    company_competition(false, 1);
}

#[test]
fn detailed_company_members_stagger_and_return_across_reload() {
    company_competition(true, 2);
}

#[test]
fn aggregate_company_members_stagger_and_return_across_reload() {
    company_competition(false, 2);
}
