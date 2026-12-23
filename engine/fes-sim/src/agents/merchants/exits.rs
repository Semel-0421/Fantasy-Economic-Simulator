//! What is saved of merchants that fail, wait or start again (merchant exits, parts B and C).
use crate::agents::intermediation::state::{saved_record, Reader, Wire, Writer};
use crate::agents::AgentTable;
use crate::world::WorldState;
use crate::SimClock;
use fes_core::io::IoError;
use std::collections::BTreeMap;

saved_record!(
    #[derive(Default)]
    ExitRecord {
        dormant_since: Option<i32>,
        bankrupt_week: Option<i32>,
        restart_from: Option<i32>,
        credit_lost_week: Option<i32>,
        waiting_since: Option<i32>,
    }
);

saved_record!(
    #[derive(Default)]
    ExitBook {
        rows: BTreeMap<i32, ExitRecord>,
    }
);

impl ExitBook {
    pub(crate) fn write_all(&self, writer: &mut Writer) {
        self.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<Self, IoError> {
        Self::read(reader)
    }

    pub(crate) fn valid(&self, world: &WorldState) -> bool {
        let rows = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
        let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
        self.rows.iter().all(|(&row, record)| {
            (row as usize) < rows
                && record.restart_from.is_none_or(|week| week >= 0)
                && [
                    record.dormant_since,
                    record.bankrupt_week,
                    record.credit_lost_week,
                    record.waiting_since,
                ]
                .into_iter()
                .flatten()
                .all(|week| (0..=turn).contains(&week))
        })
    }
}
