//! `agents.buildings`: what the sites and buildings of each place do for it (building race design).
use super::columns::{read_col, write_col};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// Section `agents.buildings`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingState {
    /// By node: the wages that work on its sites paid this week.
    pub wages_week: Vec<i64>,
}

impl BuildingState {
    pub fn new(nodes: usize) -> Self {
        Self {
            wages_week: vec![0; nodes],
        }
    }
}

impl Component for BuildingState {
    fn key(&self) -> &'static str {
        "agents.buildings"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.wages_week);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.wages_week)?;
        let is_sound = self.wages_week.iter().all(|&coins| coins >= 0);
        is_sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wages_are_read_as_written_and_never_negative() {
        let read = |wages_week: Vec<i64>| {
            let written = BuildingState { wages_week };
            let mut w = DotNetWriter::new(Vec::new());
            written.write(&mut w);
            let mut read = BuildingState::new(2);
            let bytes = w.into_inner();
            let done = read.read(&mut DotNetReader::new(&bytes), 1);
            done.map(|()| read == written)
        };
        assert_eq!(read(vec![5, 0]), Ok(true));
        assert!(read(vec![5, -1]).is_err());
        assert!(read(vec![5]).is_err());
    }
}
