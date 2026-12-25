//! The quarter fold over the journal lanes, on one thread or several.
//!
//! Every posting adds whole coins to `BTreeMap` totals; no posting reads another's total. Cut
//! into contiguous parts, each part folds into its own `QuarterStats`, and the parts are added
//! into the result in lane and index order. Integer sums do not depend on their grouping and
//! every key a posting touches still appears, so the result equals the one-thread fold.
use super::{Fold, ForeignPosting, GroupFlows, Posting, QuarterStats, TransferKind};
use crate::agents::GroupTable;
use crate::parallel::ranges;
use crate::probe::Counter;
use crate::stats::Account;
use std::ops::Range;

/// Below this many postings a quarter is folded on the calling thread.
const PARALLEL_MIN: usize = 4096;

#[derive(Clone, Copy)]
enum Part {
    Records,
    Accruals,
    Goods,
}

impl Fold<'_> {
    /// The currency an accrued posting is booked in: its freight delivery's, else the
    /// continent of the payee of a storage fee.
    fn accrual_currency(&self, payee: Account, kind: TransferKind, index: usize) -> Option<i32> {
        let delivery = self.journal.freight_services.get(&index);
        delivery.map(|delivery| delivery.currency).or_else(|| {
            (kind == TransferKind::StorageFee)
                .then(|| {
                    self.party(payee, super::Lane::Accrual, index)
                        .place
                        .continent
                })
                .flatten()
        })
    }

    pub(super) fn collect(&self, stats: &mut QuarterStats, foreign: &[Option<ForeignPosting>]) {
        let lanes = [
            (Part::Records, self.journal.records().len()),
            (Part::Accruals, self.journal.accruals().len()),
            (Part::Goods, self.journal.goods().len()),
        ];
        let total: usize = lanes.iter().map(|&(_, len)| len).sum();
        let workers = self.fork.workers_for(total / PARALLEL_MIN);
        let probe = self.world.probe();
        if workers <= 1 {
            probe.count(Counter::StatsFoldSerial, 1);
            for (part, len) in lanes {
                self.collect_part(stats, foreign, part, 0..len);
            }
            return;
        }
        probe.count(Counter::StatsFoldParallel, 1);
        let parts: Vec<(Part, Range<usize>)> = lanes
            .into_iter()
            .flat_map(|(part, len)| {
                let step = len.div_ceil(workers);
                ranges(0..len, step).map(move |rows| (part, rows))
            })
            .collect();
        probe.count(Counter::StatsFoldParts, parts.len() as u64);
        let groups = self.world.get::<GroupTable>().count();
        let mut scratch = vec![(); workers];
        let folded = self
            .fork
            .map(probe, &parts, 1, &mut scratch, |_, _, (part, rows)| {
                let mut partial = QuarterStats {
                    by_group: vec![GroupFlows::default(); groups],
                    ..Default::default()
                };
                self.collect_part(&mut partial, foreign, *part, rows.clone());
                partial
            });
        #[cfg(feature = "testing")]
        let before = stats.clone();
        for partial in &folded {
            stats.add_flows(partial);
        }
        #[cfg(feature = "testing")]
        {
            let mut serial = before;
            for (part, len) in lanes {
                self.collect_part(&mut serial, foreign, part, 0..len);
            }
            assert!(
                *stats == serial,
                "the quarter fold on {workers} workers must equal the one-thread fold"
            );
        }
    }

    fn collect_part(
        &self,
        stats: &mut QuarterStats,
        foreign: &[Option<ForeignPosting>],
        part: Part,
        rows: Range<usize>,
    ) {
        match part {
            Part::Records => {
                let records = &self.journal.records()[rows.clone()];
                for (index, entry) in rows.zip(records) {
                    self.add_cash(
                        stats,
                        Posting {
                            payer: entry.payer,
                            payee: entry.payee,
                            amount: entry.amount,
                            kind: entry.kind,
                            index,
                            accrued: false,
                            currency: None,
                            foreign: foreign[index],
                        },
                    );
                }
            }
            Part::Accruals => {
                let accruals = &self.journal.accruals()[rows.clone()];
                for (index, entry) in rows.zip(accruals) {
                    self.add_cash(
                        stats,
                        Posting {
                            payer: entry.payer,
                            payee: entry.payee,
                            amount: entry.amount,
                            kind: entry.kind,
                            index,
                            accrued: true,
                            currency: self.accrual_currency(entry.payee, entry.kind, index),
                            foreign: None,
                        },
                    );
                }
            }
            Part::Goods => {
                let goods = &self.journal.goods()[rows.clone()];
                for (index, entry) in rows.clone().zip(goods) {
                    self.add_goods(stats, index, entry);
                }
                let mark = self.world.probe().timer();
                for (index, entry) in rows.zip(goods) {
                    self.add_seller(stats, index, entry);
                }
                self.world.probe().stop("quarter_close/seller_units", mark);
            }
        }
    }

    /// Fold with the caller's threads.
    pub(super) fn with_fork(mut self, fork: crate::parallel::ForkJoin) -> Self {
        self.fork = fork;
        self
    }
}
