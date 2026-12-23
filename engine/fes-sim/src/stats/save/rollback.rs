//! The statistics section as an in-memory rollback point. A rollback region inside the quarter
//! opening posts to the journal and leaves the other evidence alone, and archived journal periods
//! change only at a quarter close, so the point copies the journal and keeps the rest in place.
use super::{read_section, write_section, JournalParts, Periods};
use crate::{SimError, WorldState};
use fes_save::RawSection;

pub(crate) struct StatsRollback {
    journal: JournalParts,
    skipped: usize,
    /// The section the earlier rollback point copied whole.
    #[cfg(feature = "testing")]
    live: RawSection,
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
            journal: JournalParts::capture(world),
            skipped: world.journal_archive.settled_len(),
            #[cfg(feature = "testing")]
            live: write_section(world, Periods::Live, None),
            #[cfg(feature = "testing")]
            full: super::save_section(world),
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            rollback.live.bytes.len() + world.journal_archive.stored_len(),
            rollback.full.bytes.len(),
            "the rollback section is the saved section without the archived periods"
        );
        rollback
    }

    /// Bytes the rollback point copied.
    pub(crate) fn bytes(&self) -> u64 {
        self.journal.bytes() as u64
    }

    /// Bytes of archived periods the rollback point copied: only the comparison copy has them.
    pub(crate) fn archive_bytes(&self) -> u64 {
        if cfg!(feature = "testing") {
            self.skipped as u64
        } else {
            0
        }
    }

    /// Bytes of archived periods the rollback point left in the world, without a period that is
    /// still compressing.
    pub(crate) fn skipped_bytes(&self) -> u64 {
        self.skipped as u64
    }

    /// The section at the rollback point: the copied journal beside the evidence left in place.
    fn section(&self, world: &WorldState) -> RawSection {
        let section = write_section(world, Periods::Live, Some(&self.journal));
        #[cfg(feature = "testing")]
        assert!(
            section == self.live,
            "a rollback region changed statistics outside the journal"
        );
        section
    }

    /// Checks that only the journal changed since the capture.
    #[cfg(feature = "testing")]
    pub(crate) fn assert_restorable(&self, world: &WorldState) {
        self.section(world);
    }

    /// The section the earlier rollback point would copy now.
    #[cfg(feature = "testing")]
    pub(crate) fn live_section(world: &WorldState) -> RawSection {
        write_section(world, Periods::Live, None)
    }

    /// The earlier restore: reads the section copied whole at the capture.
    #[cfg(feature = "testing")]
    pub(crate) fn restore_whole(&self, world: &mut WorldState) -> Result<(), SimError> {
        read_section(world, &borrowed(&self.live), Periods::Live, true)
    }

    pub(crate) fn restore(&self, world: &mut WorldState) -> Result<(), SimError> {
        read_section(world, &borrowed(&self.section(world)), Periods::Live, true)?;
        #[cfg(feature = "testing")]
        self.check_against_full_restore(world)?;
        Ok(())
    }

    /// Replays the restore from the whole saved section and compares the two saved results.
    #[cfg(feature = "testing")]
    fn check_against_full_restore(&self, world: &mut WorldState) -> Result<(), SimError> {
        let kept = super::save_section(world);
        read_section(world, &borrowed(&self.full), Periods::Stored, true)?;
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
    assert_ne!(super::save_section(world).bytes, saved.bytes);

    rollback.restore(world).unwrap();
    let restored = super::save_section(world);
    assert_eq!(restored.version, saved.version);
    assert_eq!(restored.bytes, saved.bytes);
    assert_eq!(world.journal_archive.closing_turns().count(), periods);
}

/// The series are in the live section a restore writes and reads back, and not in the copy.
#[cfg(test)]
#[test]
fn rollback_leaves_the_series_as_they_are() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..15 {
        sim.step().unwrap();
    }
    let world = &mut sim.context_mut().world;
    world.stats_series.shares.observe(
        1,
        1,
        &[crate::stats::series::shares::Listed {
            facility: 0,
            continent: 0,
            price: 7,
            shares: 3,
            since: crate::stats::series::shares::Since::UNCHANGED,
        }],
    );
    let issuer = std::collections::BTreeMap::from([(-1, (0, 5))]);
    world.stats_series.rates.observe(1, &issuer);
    let kind = crate::stats::TransferKind::Wage;
    let source = crate::stats::macro_accounts::record::PublicWageSource::Roads;
    crate::stats::macro_accounts::record::PublicWageMarks::pay(world, source, |world| {
        let reserve = crate::stats::Account::BankReserve(0);
        crate::stats::transfer(
            world,
            reserve,
            crate::stats::Account::Households(0),
            1,
            kind,
        )
    });
    let continents = world
        .get::<crate::economy::CurrencyState>()
        .continent_count();
    world.stats_series.reference = crate::stats::macro_accounts::real::ReferencePrices {
        good_q16: [(0, 1)].into(),
        rate: vec![1; continents],
    };
    let mut period = crate::stats::macro_accounts::MacroPeriod {
        year: 9,
        quarter: 1,
        ..Default::default()
    };
    let figures = crate::stats::macro_accounts::MacroFigures {
        real: Some(crate::stats::macro_accounts::real::Real {
            gdp: 5,
            goods_deflator: fes_core::Fx::ONE,
            deflator: fes_core::Fx::ONE,
        }),
        ..Default::default()
    };
    let world_scope = crate::stats::aggregate::Scope::World;
    period.by_scope.insert(world_scope, figures);
    world.stats_series.figures.push(period);
    let okun = world.stats_series.okun.entry(world_scope).or_default();
    okun.observe_year(fes_core::Fx::ONE, 7, fes_core::Fx::ONE);
    let demand = &mut world.stats_series.demand;
    let units = std::collections::BTreeMap::from([((crate::stats::aggregate::Scope::World, 0), 9)]);
    crate::stats::series::demand_moments::observe_week(demand, &units, fes_core::Fx::ONE);
    let idle = world
        .stats_series
        .idle
        .current
        .rows
        .entry((0, 0))
        .or_default();
    idle.record(crate::stats::series::idle::Outcome::Ran as u8, 5, 4);
    let series = world.stats_series.clone();
    assert!(!series.shares.price.is_empty() && series.rates.rate.contains_key(&-1));
    assert!(!series.boundary.current.rows.is_empty() && !series.public_wages.ranges.is_empty());
    assert!(series.reference.is_set() && series.figures != Default::default());
    assert!(!series.prices.mean.is_empty() && !series.demand.is_empty());
    let saved = super::save_section(world);
    let rollback = StatsRollback::capture(world);

    world.journal.clear();
    rollback.restore(world).unwrap();
    assert_eq!(world.stats_series, series);
    assert_eq!(super::save_section(world).bytes, saved.bytes);
}
