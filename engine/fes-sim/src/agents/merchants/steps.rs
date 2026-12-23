//! Whether the detailed job steps a row: one rule, read by the job and at the end of the week.
use super::state::booked_rows;
use super::AgentTable;
use crate::agents::contract_system::company_job_bookings;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::SettlementStatus;
use crate::agents::requests::RequestBoard;
use crate::agents::{ContractTable, LodState};
use crate::world::WorldState;
use crate::SimContext;
use fes_core::SimDetail;
use std::collections::BTreeMap;

pub(crate) trait RowSteps {
    fn automated(&self, row: usize) -> bool;
    fn travels(&self, row: usize) -> bool;
    fn holds_lot(&self, row: usize) -> bool;
    fn carries(&self, row: usize) -> bool;
    fn detailed(&self, row: usize) -> bool;
    /// A booked departure waits at another node than the row's.
    fn booked_elsewhere(&self, row: usize) -> bool;

    fn is_stepped(&self, row: usize) -> bool {
        self.automated(row)
            && (self.travels(row)
                || self.holds_lot(row)
                || self.carries(row)
                || self.detailed(row)
                || self.booked_elsewhere(row))
    }
}

pub(crate) struct WorldSteps<'a> {
    world: &'a WorldState,
    detail: &'a [u8],
    booked: BTreeMap<usize, i32>,
}

impl<'a> WorldSteps<'a> {
    pub(crate) fn new(ctx: &'a SimContext) -> Self {
        let mut booked = booked_rows(&ctx.world, ctx.turn());
        booked.extend(company_job_bookings(ctx).detailed);
        Self {
            world: &ctx.world,
            detail: &ctx.services.get::<LodState>().detail,
            booked,
        }
    }

    fn agents(&self) -> &AgentTable {
        self.world.get()
    }
}

impl RowSteps for WorldSteps<'_> {
    fn automated(&self, row: usize) -> bool {
        self.agents().mode[row] == MODE_AUTOMATED
    }

    fn travels(&self, row: usize) -> bool {
        self.agents().destination[row] >= 0
    }

    fn holds_lot(&self, row: usize) -> bool {
        let board = self.world.get::<RequestBoard>();
        board.lot_of(row as i32).is_some()
    }

    fn carries(&self, row: usize) -> bool {
        let table = self.world.get::<ContractTable>();
        table.carriage_progress.keys().any(|id| {
            let terms = &table.intermediation.carriage[id];
            table.detailed_carriage[id].row == row as i32
                && terms.status != SettlementStatus::Closed
                && !table.aggregate_carriage.contains_key(id)
        })
    }

    fn detailed(&self, row: usize) -> bool {
        let agents = self.agents();
        let detailed = SimDetail::Detailed as u8;
        [agents.node[row], agents.home[row]]
            .iter()
            .any(|&node| self.detail[node as usize] == detailed)
    }

    fn booked_elsewhere(&self, row: usize) -> bool {
        let source = self.booked.get(&row);
        source.is_some_and(|&source| self.agents().node[row] != source)
    }
}
