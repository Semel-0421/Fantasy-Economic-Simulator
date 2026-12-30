//! The hired merchants of a company that stops (founding design NC30, NC31).
use super::*;
use crate::agents::companies::{week::stop, CompanyKind, CompanyState};
use crate::agents::intermediation::hiring::lifecycle::open_quarter;
use crate::testing::companies::{enter, open};

#[test]
fn a_hired_merchant_on_a_trip_goes_home_after_it() {
    let mut rig = SaleRig::new(1, 5_000_000);
    let (on_a_trip, at_home) = (rig.add_row(true), rig.add_row(true));
    rig.finance();
    assert!(rig.direct_units() > 0);
    let company = rig.employer;
    let ctx = rig.sim.context_mut();
    let carries = |world: &crate::WorldState, row| {
        let shipments = &world.get::<ContractTable>().intermediation.shipments;
        shipments.values().any(|leg| leg.carrying_row == row)
    };
    let rows = [on_a_trip, at_home];
    assert_eq!(rows.map(|row| carries(&ctx.world, row)), [true, false]);
    ctx.world.get_mut::<GroupTable>().kind[company as usize] = crate::agents::groups::KIND_COMPANY;
    enter(
        &mut ctx.world,
        company,
        open(CompanyKind::General, Vec::new()),
    );
    stop(ctx, company, CompanyState::WindingUp);

    let hired = |rig: &SaleRig| rows.map(|row| payroll_employer(rig.sim.world(), row));
    let open_at = |rig: &mut SaleRig, turn| {
        let ctx = rig.sim.context_mut();
        ctx.clock_mut().turn = turn;
        open_quarter(ctx).expect("an opening");
    };
    open_at(&mut rig, OPENING);
    assert_eq!(hired(&rig), [Some(company); 2], "not in the same week");
    open_at(&mut rig, OPENING + WEEKS_PER_QUARTER);
    assert_eq!(hired(&rig), [Some(company), None]);
    rig.arrive(0);
    open_at(&mut rig, OPENING + 2 * WEEKS_PER_QUARTER);
    assert_eq!(hired(&rig), [None, None]);
}
