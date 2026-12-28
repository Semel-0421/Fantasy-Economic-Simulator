//! Which nodes of the research tree each nation has finished.
use crate::agents::columns::{read_items, read_len, write_items};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::research::TechId;

/// The turn of a node that is not finished.
const OPEN: i32 = -1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchTree {
    techs: usize,
    /// `[nation * techs + tech]`: the turn it was finished, 0 for what the world starts with.
    finished: Vec<i32>,
}

impl ResearchTree {
    /// Every nation has finished the nodes of the era in use and of those before it.
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self {
        let known = |era: u8| if era <= db.era() { 0 } else { OPEN };
        let one: Vec<i32> = db.techs().iter().map(|tech| known(tech.era)).collect();
        Self {
            techs: one.len(),
            finished: one.repeat(nations),
        }
    }

    fn turns(&self, tech: TechId) -> impl Iterator<Item = i32> + '_ {
        let nations = self.finished.chunks_exact(self.techs.max(1));
        nations.map(move |row| row[usize::from(tech)])
    }

    /// Whether `nation` has finished the node; for -1, whether every nation has.
    pub fn finished(&self, nation: i32, tech: TechId) -> bool {
        match usize::try_from(nation) {
            Ok(n) => self.finished[n * self.techs + usize::from(tech)] != OPEN,
            Err(_) => self.turns(tech).all(|turn| turn != OPEN),
        }
    }

    pub fn somewhere(&self, tech: TechId) -> bool {
        self.turns(tech).any(|turn| turn != OPEN)
    }

    /// Finishes the node in `nation`; one already finished keeps its turn.
    pub(crate) fn finish(&mut self, nation: i32, tech: TechId, turn: i32) {
        let turn_of = &mut self.finished[nation as usize * self.techs + usize::from(tech)];
        if *turn_of == OPEN {
            *turn_of = turn;
        }
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.techs as i32);
        let _ = w.write_i32(self.finished.len() as i32);
        write_items(w, &self.finished);
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        read_len(r, self.techs)?;
        read_len(r, self.finished.len())?;
        read_items(r, &mut self.finished)?;
        let valid = self.finished.iter().all(|&turn| turn >= OPEN);
        valid.then_some(()).ok_or(IoError::InvalidLength)
    }
}
