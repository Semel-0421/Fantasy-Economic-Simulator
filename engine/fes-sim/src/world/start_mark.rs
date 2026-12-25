//! The player's arrival on the world's continuous calendar.
use super::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// Section `world.start_mark`, version 1: the placement turn (i32).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartMark {
    pub turn: i32,
}

impl Component for StartMark {
    fn key(&self) -> &'static str {
        "world.start_mark"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.turn);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        let turn = r.read_i32()?;
        if turn < 0 {
            return Err(IoError::InvalidLength);
        }
        self.turn = turn;
        Ok(())
    }
}
