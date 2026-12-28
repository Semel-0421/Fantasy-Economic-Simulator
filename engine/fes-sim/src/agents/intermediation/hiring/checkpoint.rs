//! A rollback point for the quarter opening. Component sections are copied when the guarded
//! region first writes them; the journal and the unsaved state a region touches are copied at
//! once. A restore saves the same world as the reload of a whole-world capture would.
use crate::agents::intermediation::tax_books;
use crate::agents::orders::MerchantTripStats;
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::StatsRollback;
use crate::world::RollbackRegion;
use crate::{SimContext, SimError};

pub(super) struct OpeningCheckpoint {
    depth: usize,
    stats: StatsRollback,
    budget: Option<(i32, ExchangeBudget)>,
    trip_stats: MerchantTripStats,
    capitalized: tax_books::CapitalizedPostings,
    events: usize,
    #[cfg(feature = "testing")]
    whole: shadow::WholeCapture,
}

impl OpeningCheckpoint {
    /// `site` counts the capture by call site. Every opened point is closed.
    pub(super) fn open(ctx: &mut SimContext, site: Counter) -> Self {
        Self::open_for(ctx, site, RollbackRegion::Any)
    }

    /// A point for a region that writes no more than `region` allows.
    pub(super) fn open_for(ctx: &mut SimContext, site: Counter, region: RollbackRegion) -> Self {
        let mark = ctx.world.probe().timer();
        let checkpoint = Self {
            #[cfg(feature = "testing")]
            whole: shadow::WholeCapture::of(ctx),
            depth: ctx.world.open_rollback(region),
            stats: StatsRollback::capture(&ctx.world),
            budget: ctx.world.exchange_budget.clone(),
            trip_stats: ctx.services.get::<MerchantTripStats>().clone(),
            capitalized: ctx
                .world
                .get::<ContractTable>()
                .company_tax
                .capitalized
                .clone(),
            events: ctx.events.pending_len(),
        };
        let probe = ctx.world.probe();
        probe.stop("open_quarter/checkpoint_capture", mark);
        probe.count(Counter::CheckpointCapture, 1);
        probe.count(site, 1);
        probe.count(
            Counter::CheckpointArchiveBytes,
            checkpoint.stats.archive_bytes(),
        );
        probe.count(
            Counter::CheckpointArchiveSkipped,
            checkpoint.stats.skipped_bytes(),
        );
        checkpoint
    }

    /// `site` counts the restore by call site. The point stays open for another attempt.
    pub(super) fn restore(&self, ctx: &mut SimContext, site: Counter) -> Result<(), SimError> {
        let mark = ctx.world.probe().timer();
        ctx.world.probe().count(Counter::CheckpointRestore, 1);
        ctx.world.probe().count(site, 1);
        ctx.world.rewind(self.depth)?;
        self.stats.restore(&mut ctx.world);
        #[cfg(feature = "testing")]
        self.whole.assert_same_restore(ctx, &self.stats)?;
        self.restore_unsaved(ctx);
        ctx.world
            .probe()
            .stop("open_quarter/checkpoint_restore", mark);
        Ok(())
    }

    fn restore_unsaved(&self, ctx: &mut SimContext) {
        ctx.world.exchange_budget = self.budget.clone();
        let capitalized = self.capitalized.clone();
        ctx.world.get_mut::<ContractTable>().company_tax.capitalized = capitalized;
        MarketStore::refresh_sale_currencies(ctx);
        *ctx.services.get_mut::<MerchantTripStats>() = self.trip_stats.clone();
        ctx.events.truncate_pending(self.events);
    }

    /// Ends the guarded region and counts what the point copied.
    pub(super) fn close(self, ctx: &mut SimContext) {
        #[cfg(feature = "testing")]
        self.whole.assert_copies_cover(ctx, self.depth, &self.stats);
        let cost = ctx.world.close_rollback(self.depth);
        let probe = ctx.world.probe();
        probe.count(Counter::CheckpointSections, cost.sections);
        let journal = || self.stats.bytes();
        probe.count_with(Counter::CheckpointBytes, || cost.bytes + journal());
        probe.count_with(Counter::CopiedStatsJournal, journal);
    }

    /// Restores and ends the region.
    pub(super) fn undo(self, ctx: &mut SimContext, site: Counter) -> Result<(), SimError> {
        let restored = self.restore(ctx, site);
        self.close(ctx);
        restored
    }

    /// Runs `region` and closes its rollback point, which exists when `guard` is set.
    pub(super) fn guarded<R>(
        ctx: &mut SimContext,
        site: Counter,
        guard: bool,
        region: impl FnOnce(&mut SimContext, Option<&Self>) -> R,
    ) -> R {
        let checkpoint = guard.then(|| Self::open(ctx, site));
        let result = region(ctx, checkpoint.as_ref());
        if let Some(checkpoint) = checkpoint {
            checkpoint.close(ctx);
        }
        result
    }
}

/// The whole-world capture this rollback point replaces, kept to check it.
#[cfg(feature = "testing")]
mod shadow {
    use crate::stats::StatsRollback;
    use crate::{SimContext, SimError, WorldState};
    use fes_save::RawSection;

    pub(super) struct WholeCapture(Vec<RawSection>);

    impl WholeCapture {
        pub(super) fn of(ctx: &SimContext) -> Self {
            Self(ctx.world.sections())
        }

        fn saved(world: &WorldState) -> (Vec<RawSection>, RawSection) {
            (world.sections(), StatsRollback::live_section(world))
        }

        /// Call after the new restore: replays the whole-world restore and compares the saves.
        pub(super) fn assert_same_restore(
            &self,
            ctx: &mut SimContext,
            stats: &StatsRollback,
        ) -> Result<(), SimError> {
            let restored = Self::saved(&ctx.world);
            ctx.world.reload_whole(&self.0)?;
            stats.with_whole_restore(&mut ctx.world, |world| {
                assert!(
                    restored == Self::saved(world),
                    "the rollback point must restore what a whole-world capture restores"
                );
            });
            Ok(())
        }

        /// Every section the point did not copy still has its captured bytes.
        pub(super) fn assert_copies_cover(
            &self,
            ctx: &SimContext,
            depth: usize,
            stats: &StatsRollback,
        ) {
            for (now, then) in ctx.world.sections().iter().zip(&self.0) {
                assert!(
                    ctx.world.rollback_copied(depth, &now.key) || now == then,
                    "{} changed without a rollback copy",
                    now.key
                );
            }
            stats.assert_restorable(&ctx.world);
        }
    }
}
