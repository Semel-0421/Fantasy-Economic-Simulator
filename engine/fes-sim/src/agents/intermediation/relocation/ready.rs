//! Whether a row can leave with its company.
use crate::agents::intermediation::custody;
use crate::agents::merchants::coins_at_bank::coins_away;
use crate::agents::{AgentTable, ContractTable, RequestBoard};
use crate::SimContext;

/// Check live client work, coins at a bank and mandatory exits before the scheduler takes a
/// vehicle.
pub(super) fn row_ready_for_relocation(ctx: &SimContext, row: i32) -> bool {
    let world = &ctx.world;
    let table = world.get::<ContractTable>();
    world
        .get::<AgentTable>()
        .destination
        .get(row as usize)
        .is_some_and(|&destination| destination < 0)
        && world.get::<RequestBoard>().lot_of(row).is_none()
        && coins_away(world, row) == 0
        && !table.custody.pending_rows.contains_key(&row)
        && !table
            .dismissals
            .get(&row)
            .and_then(|dismissal| dismissal.trigger)
            .is_some_and(|turn| turn < ctx.turn())
        && !custody::company_estate_blocked(ctx, row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::merchants::exits::rig::Solo;
    use crate::agents::private_banks::{deposits::deposit, merchants_bank};

    #[test]
    fn a_row_with_coins_at_the_bank_does_not_move_away() {
        let mut solo = Solo::new(1_000);
        let (row, account) = (solo.row, solo.debtor());
        assert!(row_ready_for_relocation(solo.ctx(), row));
        let bank = merchants_bank(solo.world(), row).expect("a trade bank");
        assert_eq!(deposit(solo.world_mut(), account, bank, 1), 1);
        assert!(!row_ready_for_relocation(solo.ctx(), row));
    }
}
