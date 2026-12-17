//! The statistics section as an in-memory rollback point. Archived journal periods change only
//! at a quarter close, so a rollback inside one turn leaves them in place instead of copying them.
use super::{read_section, write_section, Periods};
use crate::{SimError, WorldState};
use fes_save::RawSection;

pub(crate) struct StatsRollback {
    section: RawSection,
    skipped: usize,
    #[cfg(feature = "testing")]
    full: RawSection,
}

fn borrowed(section: &RawSection) -> RawSection<&[u8]> {
    RawSection {
        key: section.key.clone(),
        version: section.version,
        bytes: section.bytes.as_slice(),
    }
}

impl StatsRollback {
    pub(crate) fn capture(world: &WorldState) -> Self {
        let rollback = Self {
            section: write_section(world, Periods::Live),
            skipped: world.journal_archive.stored_len(),
            #[cfg(feature = "testing")]
            full: super::save_section(world),
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            rollback.section.bytes.len() + rollback.skipped,
            rollback.full.bytes.len(),
            "the rollback section is the saved section without the archived periods"
        );
        rollback
    }

    /// Bytes held by the rollback point, the comparison copy included.
    pub(crate) fn bytes(&self) -> u64 {
        #[cfg(feature = "testing")]
        let shadow = self.full.bytes.len();
        #[cfg(not(feature = "testing"))]
        let shadow = 0;
        (self.section.bytes.len() + shadow) as u64
    }

    /// Bytes of archived periods the rollback point copied: only the comparison copy has them.
    pub(crate) fn archive_bytes(&self) -> u64 {
        if cfg!(feature = "testing") {
            self.skipped as u64
        } else {
            0
        }
    }

    /// Bytes of archived periods the rollback point left in the world.
    pub(crate) fn skipped_bytes(&self) -> u64 {
        self.skipped as u64
    }

    pub(crate) fn restore(&self, world: &mut WorldState) -> Result<(), SimError> {
        read_section(world, &borrowed(&self.section), Periods::Live)?;
        #[cfg(feature = "testing")]
        self.check_against_full_restore(world)?;
        Ok(())
    }

    /// Replays the restore from the whole saved section and compares the two saved results.
    #[cfg(feature = "testing")]
    fn check_against_full_restore(&self, world: &mut WorldState) -> Result<(), SimError> {
        let kept = super::save_section(world);
        super::load_section(world, &borrowed(&self.full))?;
        let reread = super::save_section(world);
        assert!(
            kept.version == reread.version && kept.bytes == reread.bytes,
            "restoring without the archived periods must match a full restore"
        );
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn rollback_keeps_archived_periods_and_matches_the_saved_section() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..15 {
        sim.step().unwrap();
    }
    let world = &mut sim.context_mut().world;
    let periods = world.journal_archive.closing_turns().count();
    assert!(periods > 0);
    let saved = super::save_section(world);
    let rollback = StatsRollback::capture(world);
    assert!(rollback.skipped_bytes() > 0);

    world.journal.clear();
    world.stats_history = Default::default();
    assert_ne!(super::save_section(world).bytes, saved.bytes);

    rollback.restore(world).unwrap();
    let restored = super::save_section(world);
    assert_eq!(restored.version, saved.version);
    assert_eq!(restored.bytes, saved.bytes);
    assert_eq!(world.journal_archive.closing_turns().count(), periods);
}
