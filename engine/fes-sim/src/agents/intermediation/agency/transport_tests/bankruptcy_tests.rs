use super::*;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::merchants::go_bankrupt_all;

#[test]
fn bankrupt_agent_releases_its_shelf_and_solvent_carrier_finishes() {
    for mode in [1, 2] {
        let (mut rig, agency, carriage, blocker, blocked) = partly_unloaded(mode);
        let agent = rig.agent_row;
        let Account::Group(group) = rig.agent else {
            unreachable!()
        };
        bankrupt(&mut rig, agent, group);
        assert!(rig.contracts().intermediation.agencies[&agency]
            .closed_turn
            .is_some());
        assert_eq!(rig.contracts().intermediation.agencies[&agency].penalty, 0);
        assert_ne!(
            rig.contracts().intermediation.carriage[&carriage].status,
            SettlementStatus::Closed
        );
        assert_eq!(rig.cargo_units(carriage, false), 12);
        assert_eq!(rig.agency_shelf_units(agency), 0);
        let market = rig.sim.context_mut().world.get_mut::<MarketStore>();
        market.withdraw_owned(rig.destination_cell, blocker, blocked);
        rig.run(4);
        rig.assert_ordinary(rig.destination_cell, 20);
        assert_eq!(rig.contracts().agency_shelf[&agency].returned, 20);
        assert_eq!(
            rig.contracts().carriage_progress[&carriage].original_paid,
            FREIGHT
        );
    }
}

#[test]
fn bankrupt_outside_carrier_returns_its_cargo_and_keeps_solvent_agency_shelf() {
    for mode in [1, 2] {
        let (mut rig, agency, carriage, _, _) = partly_unloaded(mode);
        let (row, group) = (rig.row, rig.carrier);
        bankrupt(&mut rig, row, group);
        assert_eq!(
            rig.contracts().intermediation.agencies[&agency].closed_turn,
            None
        );
        assert_eq!(rig.agency_shelf_units(agency), 8);
        assert_eq!(rig.contracts().agency_shelf[&agency].returned, 12);
        assert_eq!(rig.cargo_units(carriage, false), 0);
        let progress = &rig.contracts().carriage_progress[&carriage];
        assert_eq!(
            (progress.original_paid, progress.original_refunded),
            (400, 600)
        );
        assert_eq!(rig.contracts().intermediation.escrows[&carriage].balance, 0);
        rig.sim.context_mut().world.get_mut::<SimClock>().turn = 4;
        rig.restore();
        assert_eq!(rig.agency_shelf_units(agency), 8);
        assert_eq!(rig.contracts().agency_shelf[&agency].returned, 12);
    }
}

#[test]
fn an_agencys_cargo_without_room_passes_to_the_carriers_estate() {
    use crate::agents::merchants::exits::estate::estate_goods;
    let (mut rig, agency, carriage, _, _) = partly_unloaded(1);
    let (row, group) = (rig.row, rig.carrier);
    let world = &mut rig.sim.context_mut().world;
    world
        .get_mut::<crate::agents::FacilityTable>()
        .level
        .fill(0);
    let markets = world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        let node = markets.market_for_cell(cell);
        let room = markets.consign_room(cell);
        assert!(room == 0 || markets.consign_owned(cell, Account::Households(node), room));
    }
    let first = rig.sim.context().turn();
    bankrupt(&mut rig, row, group);
    assert_eq!(rig.contracts().agency_shelf[&agency].returned, 0);
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = first + 13;
    bankrupt(&mut rig, row, group);
    assert_eq!(rig.cargo_units(carriage, false), 0);
    rig.restore();
    assert_eq!(rig.contracts().agency_shelf[&agency].returned, 12);
    let held = estate_goods(rig.sim.world());
    assert_eq!(held.map(|(_, _, _, lot)| lot.units).sum::<i32>(), 12);
}

fn partly_unloaded(mode: i32) -> (Rig, i32, i32, Account, i32) {
    let mut rig = Rig::new(mode, false, false, false);
    let (agency, carriage) = rig.sign(20, 12);
    let blocker = Account::Households(rig.lane.destination);
    let market = rig.sim.context_mut().world.get_mut::<MarketStore>();
    let blocked = market.consign_room(rig.destination_cell) - 8;
    assert!(market.consign_owned(rig.destination_cell, blocker, blocked));
    for week in 0..=2 {
        rig.run(week);
    }
    assert_eq!(rig.agency_shelf_units(agency), 8);
    assert_eq!(rig.cargo_units(carriage, false), 12);
    (rig, agency, carriage, blocker, blocked)
}

fn bankrupt(rig: &mut Rig, row: i32, group: i32) {
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<AgentTable>().cash[row as usize] = -10_000;
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.cash[group as usize] = 0;
    // The row works for itself: a member's debts are its company's.
    groups.kind[group as usize] = KIND_COMPANY;
    go_bankrupt_all(ctx, [(row as usize, BankruptcyCause::OwnDebt)]);
}

#[test]
#[ignore = "long gate: fullscale world with foreign parties"]
fn predeadline_carrier_fault_freezes_close_turn_value_once() {
    let mut rig = Rig::new(1, false, false, true);
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let owner_currency = node_currency(nodes, rig.owner.node(rig.sim.world()));
    let carrier_currency = node_currency(nodes, Account::Group(rig.carrier).node(rig.sim.world()));
    let agent_currency = node_currency(nodes, rig.agent.node(rig.sim.world()));
    let rates = &mut rig
        .sim
        .context_mut()
        .world
        .get_mut::<CurrencyState>()
        .exchange_rate;
    rates[carrier_currency as usize] = Fx::ONE;
    rates[owner_currency as usize] = Fx::from_int(2);
    rates[agent_currency as usize] = Fx::from_int(4);
    let (agency, contract) = rig.sign(21, 12);
    rig.lose_to_carrier_fault(contract, 10);
    let (row, group) = (rig.row, rig.carrier);
    bankrupt(&mut rig, row, group);
    assert_eq!(rig.contracts().custody.returns[&contract].claim_units, 9);
    assert_eq!(rig.contracts().agency_shelf[&agency].returned, 11);
    let claim = &rig.contracts().custody.claims[0];
    assert_eq!(claim.cause, ClaimCause::Damages);
    assert_eq!(claim.debt.currency, owner_currency);
    assert_eq!((claim.paid, claim.written_off), (0, 58));
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<CurrencyState>().exchange_rate[owner_currency as usize] = Fx::from_int(4);
    ctx.world.get_mut::<MarketStore>().price[rig.destination_cell] = 31;
    ctx.world.get_mut::<SimClock>().turn = 1;
    rig.restore();
    bankrupt(&mut rig, row, group);
    let table = rig.contracts();
    assert_eq!(
        table.detailed_carriage[&contract]
            .deadline_value
            .as_ref()
            .unwrap()
            .unit_price,
        13
    );
    assert_eq!(table.custody.claims.len(), 1);
    assert_eq!(table.custody.claims[0].written_off, 58);
}
