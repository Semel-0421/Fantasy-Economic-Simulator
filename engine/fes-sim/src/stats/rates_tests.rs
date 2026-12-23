use crate::agents::credit_system::{state_spread, BondRate, CreditSystem};
use crate::agents::debt_service::DebtServiceSystem;
use crate::agents::{BankState, BondTable, GroupTable};
use crate::economy::credibility::Credibility;
use crate::pipeline::System;
use crate::stats::bond_evidence::seat;
use crate::stats::journal_tests::fixture;
use crate::stats::series::rates::RateHistory;
use crate::world::NodeTable;
use crate::{SimContext, Simulation};
use fes_core::Fx;

const STATE: i32 = !0;

/// The fixture with state 0's credibility known and no bond but the given ones.
fn rig(fiscal: i64, issuers: &[i32]) -> Simulation {
    let mut sim = fixture();
    let world = &mut sim.context_mut().world;
    let cred = world.get_mut::<Credibility>();
    cred.fiscal.fill(1000);
    cred.national.fill(0);
    cred.fiscal[0] = fiscal;
    let bonds = world.get_mut::<BondTable>();
    *bonds = BondTable::default();
    for &issuer in issuers {
        bonds.add(issuer, 0, 52_000_000);
    }
    sim
}

fn close(history: &mut RateHistory, ctx: &mut SimContext, turn: i32) {
    ctx.clock_mut().turn = turn;
    history.close_quarter(ctx);
}

fn closed(sim: &mut Simulation) -> RateHistory {
    let mut history = RateHistory::default();
    close(&mut history, sim.context_mut(), 12);
    history
}

fn last(ring: &crate::stats::series::shares::Ring) -> i64 {
    ring.last().unwrap()
}

/// A company seated on, or off, the continent of state 0.
fn company(world: &crate::WorldState, nodes: &NodeTable, with_state: bool) -> i32 {
    let continent = |issuer| nodes.continent[seat(world, issuer) as usize];
    (0..world.get::<GroupTable>().count() as i32)
        .find(|&group| (continent(group) == continent(STATE)) == with_state)
        .unwrap()
}

#[test]
fn a_state_issuer_carries_the_state_rate_and_a_company_the_company_rate() {
    let mut sim = rig(1000, &[STATE, 0]);
    let history = closed(&mut sim);
    let config = &sim.context().services.database.config;
    assert_eq!(
        last(&history.rate[&STATE]),
        config.state_bond_interest.raw()
    );
    assert_eq!(last(&history.rate[&0]), config.company_bond_interest.raw());
}

#[test]
fn an_issuer_without_bonds_has_no_point() {
    let mut sim = rig(1000, &[STATE, 0]);
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.face[1] = 0;
    bonds.interest[1] = 9;
    let history = closed(&mut sim);
    assert_eq!(history.rate.keys().copied().collect::<Vec<_>>(), [STATE]);
}

#[test]
fn the_spread_is_the_rate_less_the_continents_lowest() {
    let sim = fixture();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let near = company(&ctx.world, nodes, true);
    let far = company(&ctx.world, nodes, false);
    let mut sim = rig(1000, &[STATE, near, far]);
    let history = closed(&mut sim);
    let ctx = sim.context();
    let config = &ctx.services.database.config;
    let over = config.company_bond_interest - config.state_bond_interest;
    assert!(over > Fx::ZERO);
    assert_eq!(last(&history.spread[&STATE]), 0);
    assert_eq!(last(&history.spread[&near]), over.raw());
    assert_eq!(last(&history.spread[&far]), 0);
    let nodes = ctx.services.get::<NodeTable>();
    let continent = nodes.continent[seat(&ctx.world, STATE) as usize];
    let lowest = history.lowest(continent, nodes, &ctx.world);
    assert_eq!(lowest, Some(config.state_bond_interest));
    assert_eq!(history.lowest(-1, nodes, &ctx.world), None);
}

#[test]
fn the_series_is_the_rate_the_bond_really_accrued() {
    let mut sim = rig(300, &[STATE, 0]);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<GroupTable>().cash[0] = 0;
    let banks = ctx.world.get_mut::<BankState>();
    banks.reserve.fill(0);
    let face = ctx.world.get::<BondTable>().face.clone();
    DebtServiceSystem.execute(ctx).unwrap();
    CreditSystem::default().execute(ctx).unwrap();
    let history = closed(&mut sim);
    let bonds = sim.world().get::<BondTable>();
    for (row, issuer) in [STATE, 0].into_iter().enumerate() {
        assert_eq!(bonds.issuer[row], issuer);
        let rate = Fx::from_raw(last(&history.rate[&issuer]));
        let off = bonds.interest[row] - rate.mul_int(face[row]) / 52;
        assert!(bonds.interest[row] > 0);
        assert!(
            off.abs() <= 3 + face[row] / (52 * 65_536),
            "{issuer}: {off}"
        );
    }
    let config = &sim.context().services.database.config;
    assert!(last(&history.rate[&STATE]) > config.state_bond_interest.raw());
}

#[test]
fn the_rate_moves_when_the_issuers_spread_moves() {
    let mut sim = rig(900, &[STATE]);
    let mut history = RateHistory::default();
    close(&mut history, sim.context_mut(), 12);
    let ctx = sim.context_mut();
    let config = ctx.services.database.config.clone();
    let before = state_spread(&ctx.world, &config, 0);
    ctx.world.get_mut::<Credibility>().fiscal[0] = 400;
    let after = state_spread(&ctx.world, &config, 0);
    close(&mut history, ctx, 25);
    let ring = &history.rate[&STATE];
    assert!(after > before);
    assert_eq!(
        ring.at(1).unwrap() - ring.at(0).unwrap(),
        Fx::from_permille(after).raw() - Fx::from_permille(before).raw()
    );
}

#[test]
fn two_state_issuers_can_differ() {
    let mut sim = rig(300, &[STATE, !1]);
    let history = closed(&mut sim);
    assert!(last(&history.rate[&STATE]) > last(&history.rate[&!1]));
}

#[test]
fn a_company_has_no_spread() {
    let sim = rig(300, &[]);
    let ctx = sim.context();
    let rate = BondRate::of(&ctx.world, &ctx.services.database.config, 0);
    assert_eq!(rate.spread_permille, 0);
}
