//! Per-section state digest: CSV `dataset,phase,turn,section,version,bytes,sha256`, one row per
//! save section after the opening assignment and after every week, in save order. The first row of
//! each turn is the pseudo-section `#header` (format version in `version`, the hash of the data
//! hash, seed and turn). `compare.py --sections` names the sections that differ at the first
//! differing turn. `SectionDump` writes the raw section bytes of one turn for a byte-level diff.
use crate::{Observer, Stage};
use fes_save::{read_save_borrowed, BorrowedSection, SaveHeader};
use fes_sim::{SimError, SimEventRecord, Simulation};
use sha2::{Digest as _, Sha256};
use std::io::Write;
use std::path::PathBuf;

pub(crate) fn hex(hash: impl AsRef<[u8]>) -> String {
    hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn invalid(what: &str, e: impl std::fmt::Display) -> SimError {
    SimError::Invalid(format!("{what}: {e}"))
}

/// One section of a save: key, version, byte length, SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionHash {
    pub key: String,
    pub version: i32,
    pub bytes: usize,
    pub sha256: String,
}

fn header_row(header: &SaveHeader) -> SectionHash {
    let text = format!("{},{},{}", header.data_hash, header.seed, header.turn);
    SectionHash {
        key: "#header".into(),
        version: header.format_version,
        bytes: 0,
        sha256: hex(Sha256::digest(text.as_bytes())),
    }
}

fn split(save: &[u8]) -> Result<(SaveHeader, Vec<BorrowedSection<'_>>), SimError> {
    read_save_borrowed(save).map_err(|e| invalid("save bytes", format!("{e:?}")))
}

/// The header row and every section of `save`, in save order.
pub fn section_hashes(save: &[u8]) -> Result<Vec<SectionHash>, SimError> {
    let (header, sections) = split(save)?;
    let mut rows = vec![header_row(&header)];
    rows.extend(sections.iter().map(|s| SectionHash {
        key: s.key.clone(),
        version: s.version,
        bytes: s.bytes.len(),
        sha256: hex(Sha256::digest(s.bytes)),
    }));
    Ok(rows)
}

/// The sections that differ between two saves: `key (a bytes, b bytes)`, or `only in a/b`.
pub fn differing_sections(a: &[u8], b: &[u8]) -> Result<Vec<String>, SimError> {
    let (a, b) = (section_hashes(a)?, section_hashes(b)?);
    let mut out = Vec::new();
    for row in &a {
        match b.iter().find(|other| other.key == row.key) {
            None => out.push(format!("{} (missing in the second)", row.key)),
            Some(other) if other != row => out.push(format!(
                "{} ({} bytes v{}, {} bytes v{})",
                row.key, row.bytes, row.version, other.bytes, other.version
            )),
            Some(_) => {}
        }
    }
    for row in &b {
        if !a.iter().any(|other| other.key == row.key) {
            out.push(format!("{} (missing in the first)", row.key));
        }
    }
    Ok(out)
}

pub struct SectionDigest<'a> {
    dataset: &'a str,
    out: &'a mut dyn Write,
}

impl<'a> SectionDigest<'a> {
    pub const HEADER: &'static str = "dataset,phase,turn,section,version,bytes,sha256";

    pub fn new(dataset: &'a str, out: &'a mut dyn Write) -> Self {
        Self { dataset, out }
    }
}

impl Observer for SectionDigest<'_> {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        _events: &[SimEventRecord],
    ) -> Result<(), SimError> {
        let (phase, turn) = (stage.phase(), stage.turn());
        for row in section_hashes(&sim.save())? {
            writeln!(
                self.out,
                "{},{phase},{turn},{},{},{},{}",
                self.dataset, row.key, row.version, row.bytes, row.sha256
            )
            .map_err(|e| invalid("section digest output", e))?;
        }
        self.out
            .flush()
            .map_err(|e| invalid("section digest output", e))
    }
}

/// Writes the raw bytes of every section after the week that ran turn `turn` (-1: the opening)
/// to `dir/<section key>.v<version>.bin`, for `compare.py --dump`.
pub struct SectionDump {
    pub turn: i32,
    pub dir: PathBuf,
}

impl Observer for SectionDump {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        _events: &[SimEventRecord],
    ) -> Result<(), SimError> {
        if stage.turn() != self.turn {
            return Ok(());
        }
        let save = sim.save();
        let (_, sections) = split(&save)?;
        std::fs::create_dir_all(&self.dir).map_err(|e| invalid("section dump", e))?;
        for s in sections {
            let name = format!("{}.v{}.bin", s.key, s.version);
            std::fs::write(self.dir.join(name), s.bytes).map_err(|e| invalid("section dump", e))?;
        }
        Ok(())
    }
}
