//! Replay-only inputs for the weekly accrual and opening settlement.
use crate::agents::ContractTable;
use crate::stats::{apply_journal_observations, JournalCursor};
use crate::{SimClock, SimError, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_save::RawSection;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const DIGEST_SIZE: usize = 32;

pub(super) struct Cursor {
    journal: JournalCursor,
    capitalized: BTreeSet<usize>,
    turn: i32,
}

impl Cursor {
    pub(super) fn new(world: &WorldState) -> Self {
        let turn = world.get::<SimClock>().turn;
        Self {
            journal: JournalCursor::new(&world.journal, turn),
            capitalized: capitalized(world, turn).collect(),
            turn,
        }
    }

    pub(super) fn capture(&self, world: &WorldState) -> Vec<u8> {
        let journal = self.journal.capture(&world.journal);
        let mut writer = DotNetWriter::new(Vec::new());
        writer
            .write_u32(u32::try_from(journal.len()).expect("journal observation length"))
            .expect("writing to Vec");
        writer.write_bytes(&journal).expect("writing to Vec");
        for index in capitalized(world, self.turn).filter(|i| !self.capitalized.contains(i)) {
            writer
                .write_u32(u32::try_from(index).expect("journal observation index"))
                .expect("writing to Vec");
        }
        writer.into_inner()
    }
}

fn capitalized(world: &WorldState, turn: i32) -> impl Iterator<Item = usize> + '_ {
    world
        .try_get::<ContractTable>()
        .into_iter()
        .flat_map(move |table| table.company_tax.capitalized.indices_at(turn))
}

fn digest(label: &str, payload: &[u8]) -> [u8; DIGEST_SIZE] {
    let mut hasher = Sha256::new();
    hasher.update(label.as_bytes());
    hasher.update(payload);
    hasher.finalize().into()
}

pub(super) fn encode(label: &str, payload: Vec<u8>) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(DIGEST_SIZE + payload.len());
    encoded.extend(digest(label, &payload));
    encoded.extend(payload);
    encoded
}

pub(super) fn verify<'a>(encoded: &'a [u8], label: &str) -> Result<&'a [u8], SimError> {
    if let Some((checksum, payload)) = encoded.split_at_checked(DIGEST_SIZE) {
        if checksum == digest(label, payload) {
            return Ok(payload);
        }
    }
    Err(super::invalid(format!(
        "{label}: replay observation checksum differs"
    )))
}

pub(super) fn apply(world: &mut WorldState, payload: &[u8]) -> Result<(), SimError> {
    let mut reader = DotNetReader::new(payload);
    let size = reader.read_u32()? as usize;
    let turn = world.get::<SimClock>().turn;
    apply_journal_observations(reader.read_bytes(size)?, &mut world.journal, turn)?;
    let mut marks = Vec::new();
    while reader.remaining() != 0 {
        let index = reader.read_u32()? as usize;
        if index >= world.journal.records().len() || marks.last().is_some_and(|last| *last >= index)
        {
            return Err(super::invalid("invalid capitalized posting observation"));
        }
        marks.push(index);
    }
    if !marks.is_empty() {
        world
            .get_mut::<ContractTable>()
            .company_tax
            .capitalized
            .extend_at(turn, marks.into_iter());
    }
    Ok(())
}

/// A component resync restores its serialized fields. Capitalization already observed
/// earlier in the week still belongs to the live journal.
pub(super) fn load_section(
    world: &mut WorldState,
    section: &RawSection,
    observing: bool,
) -> Result<(), SimError> {
    if !observing || section.key != "agents.contracts" {
        return world.load_section(section);
    }
    let marks = std::mem::take(&mut world.get_mut::<ContractTable>().company_tax.capitalized);
    let result = world.load_section(section);
    world.get_mut::<ContractTable>().company_tax.capitalized = marks;
    result
}
