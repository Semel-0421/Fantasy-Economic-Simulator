//! One worker's best-sale comparisons in the remote sale pass.
//!
//! The evaluator owns every per-pass lookup it fills (carriage inputs, retail terms and the
//! quote scratch), so several evaluators compare lots on several threads without sharing a
//! `RefCell`. Each lookup is a memo of the unchanged world: a fresh evaluator reads the same
//! values as the one the sequential pass carried from lot to lot.
use super::{Choice, Comparison, FacilityLot, PassRows, QuoteScratch};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::CarriageQuoteInputs;
use crate::SimContext;

pub(in crate::agents::facilities::remote_sale) struct SaleEvaluator {
    carriage: CarriageQuoteInputs,
    retail: FacilityRetailQuotes,
    scratch: QuoteScratch,
}

impl SaleEvaluator {
    pub(in crate::agents::facilities::remote_sale) fn new(carriage: CarriageQuoteInputs) -> Self {
        Self {
            carriage,
            retail: FacilityRetailQuotes::default(),
            scratch: QuoteScratch::default(),
        }
    }

    /// Forgets every lookup a sale can change and takes `carriage`, the pass's commitments
    /// after a sale. The unit values stay (see `QuoteScratch::after_sale`).
    pub(in crate::agents::facilities::remote_sale) fn reset(
        &mut self,
        carriage: CarriageQuoteInputs,
    ) {
        self.carriage = carriage;
        self.retail = FacilityRetailQuotes::default();
        self.scratch.after_sale();
    }

    /// `best_sale` with this evaluator's lookups, for a lot staged in the cargo table.
    pub(in crate::agents::facilities::remote_sale) fn staged(
        &self,
        ctx: &SimContext,
        rows: PassRows<'_>,
        lot: FacilityLot,
    ) -> Option<Choice> {
        let view = rows.with(&self.carriage);
        Comparison::new(
            ctx,
            lot,
            false,
            &self.retail,
            Some(view),
            Some(&self.scratch),
        )?
        .best_sale()
    }

    /// `best_sale` of the lot offered to the quotes as staged cargo of its market holder; the
    /// cargo table is only read. Equal to `staged` while the holder carries none of the good.
    pub(in crate::agents::facilities::remote_sale) fn survey(
        &mut self,
        ctx: &SimContext,
        rows: PassRows<'_>,
        lot: FacilityLot,
    ) -> Option<Choice> {
        self.carriage.stage(Some(lot.staged_title()));
        let choice = self.staged(ctx, rows, lot);
        self.carriage.stage(None);
        choice
    }
}
