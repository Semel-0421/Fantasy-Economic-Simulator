//! A rollback point for the quarter opening: the saved sections plus the unsaved state an
//! opening attempt touches.
use crate::agents::intermediation::tax_books;
use crate::agents::orders::MerchantTripStats;
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::{SimContext, SimError};
use fes_save::RawSection;

pub(super) struct OpeningCheckpoint {
    sections: Vec<RawSection>,
    stats: RawSection,
    budget: Option<(i32, ExchangeBudget)>,
    trip_stats: MerchantTripStats,
    capitalized: tax_books::CapitalizedPostings,
    events: usize,
}

impl OpeningCheckpoint {
    /// `site` counts the capture by call site.
    pub(super) fn capture(ctx: &SimContext, site: Counter) -> Self {
        let mark = ctx.world.probe().timer();
        let checkpoint = Self {
            sections: ctx.world.sections(),
            stats: crate::stats::save_section(&ctx.world),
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
        probe.count(Counter::CheckpointBytes, checkpoint.bytes());
        checkpoint
    }

    fn bytes(&self) -> u64 {
        let sections = self.sections.iter().map(|s| s.bytes.len()).sum::<usize>();
        (sections + self.stats.bytes.len()) as u64
    }

    /// `site` counts the restore by call site.
    pub(super) fn restore(&self, ctx: &mut SimContext, site: Counter) -> Result<(), SimError> {
        let mark = ctx.world.probe().timer();
        ctx.world.probe().count(Counter::CheckpointRestore, 1);
        ctx.world.probe().count(site, 1);
        ctx.world.load_sections(&self.sections)?;
        crate::stats::load_section(
            &mut ctx.world,
            &RawSection {
                key: self.stats.key.clone(),
                version: self.stats.version,
                bytes: self.stats.bytes.as_slice(),
            },
        )?;
        ctx.world.exchange_budget = self.budget.clone();
        ctx.world.get_mut::<ContractTable>().company_tax.capitalized = self.capitalized.clone();
        MarketStore::refresh_sale_currencies(ctx);
        *ctx.services.get_mut::<MerchantTripStats>() = self.trip_stats.clone();
        ctx.events.truncate_pending(self.events);
        ctx.world
            .probe()
            .stop("open_quarter/checkpoint_restore", mark);
        Ok(())
    }
}
