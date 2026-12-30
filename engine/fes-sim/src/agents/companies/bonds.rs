//! Rank two at a company's end: all principal and unpaid interest fall due together (NC11).
use crate::agents::credit_system::{default_company, pay_company_bond};
use crate::agents::intermediation::partnership::split::split;
use crate::agents::{BondTable, CreditStats, GroupTable};
use crate::{SimContext, WorldState};

fn claims(world: &WorldState, group: i32) -> impl Iterator<Item = (usize, i64)> + '_ {
    let bonds = world.get::<BondTable>();
    (0..bonds.count())
        .filter(move |&row| bonds.issuer[row] == group)
        .map(move |row| (row, bonds.face[row] + bonds.interest[row]))
}

pub(super) fn owed(world: &WorldState, group: i32) -> i64 {
    claims(world, group).map(|(_, amount)| amount).sum()
}

pub(super) fn pay(ctx: &mut SimContext, group: i32) -> i64 {
    let world = &mut ctx.world;
    let (rows, weights): (Vec<_>, Vec<_>) = claims(world, group).unzip();
    let cash = world.get::<GroupTable>().cash[group as usize].max(0);
    let parts = split(cash.min(weights.iter().sum()), &weights);
    let mut paid = 0;
    for (&row, part) in rows.iter().zip(parts) {
        paid += pay_company_bond(world, row, part);
    }
    // A removal moves the last row, so remove from the back only after all holders were paid.
    let bonds = world.get_mut::<BondTable>();
    for row in rows.into_iter().rev() {
        if bonds.face[row] == 0 && bonds.interest[row] == 0 {
            bonds.remove_row_swap_back(row);
        }
    }
    ctx.services.get_mut::<CreditStats>().bonds_paid += paid;
    paid
}

pub(super) fn write_off(ctx: &mut SimContext, group: i32) {
    let turn = ctx.turn();
    let stats = ctx.services.get_mut::<CreditStats>();
    default_company(&mut ctx.world, &mut ctx.events, stats, turn, group);
}
