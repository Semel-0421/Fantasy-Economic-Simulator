//! Per-turn state digest: CSV `dataset,phase,turn,save_sha256,events,events_sha256`, one row after
//! the opening assignment and after every week. The save bytes stand for the whole saved state;
//! the events are hashed in delivery order from their `Debug` text.
use crate::{Observer, Stage};
use fes_sim::{SimError, SimEventRecord, Simulation};
use sha2::{Digest as _, Sha256};
use std::io::Write;

pub struct Digest<'a> {
    dataset: &'a str,
    out: &'a mut dyn Write,
}

impl<'a> Digest<'a> {
    pub const HEADER: &'static str = "dataset,phase,turn,save_sha256,events,events_sha256";

    pub fn new(dataset: &'a str, out: &'a mut dyn Write) -> Self {
        Self { dataset, out }
    }

    fn hex(hash: impl AsRef<[u8]>) -> String {
        hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl Observer for Digest<'_> {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        events: &[SimEventRecord],
    ) -> Result<(), SimError> {
        let save = Self::hex(Sha256::digest(sim.save()));
        let mut hasher = Sha256::new();
        for event in events {
            hasher.update(format!("{event:?}\n").as_bytes());
        }
        let events_hash = Self::hex(hasher.finalize());
        let (phase, turn, count) = (stage.phase(), stage.turn(), events.len());
        writeln!(
            self.out,
            "{},{phase},{turn},{save},{count},{events_hash}",
            self.dataset
        )
        .and_then(|()| self.out.flush())
        .map_err(|e| SimError::Invalid(format!("digest output: {e}")))
    }
}
