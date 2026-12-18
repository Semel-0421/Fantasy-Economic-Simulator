//! Opt-in turn profiling (cargo feature `probe`, off by default).
//!
//! Each `WorldState` owns one unsaved `Probe`. `TurnPipeline::advance_clocked` opens it for the
//! turn; meanwhile timers add labelled rows (read with the clock set by
//! `Simulation::set_probe_clock`) and `count`/`set` fill per-turn counters. The probe never reads
//! or writes the RNG or saved state, and it is not a component, so saves, checkpoints and hashes
//! never see it. Without the feature `Probe` is a unit struct with empty inline methods.
//!
//! Inside a parallel section (`crate::parallel::ForkJoin`) each worker thread records into its
//! own `WorkerSink`; the sinks are summed into the probe in worker order when the section ends,
//! so a timer row filled by workers is CPU time over all of them, not elapsed time.
//!
//! Labels: top-level rows are `begin:*` and `finish:*`; sub-timers contain a `/` and are nested
//! inside a top-level row or a system row, so a profiler sums only labels without `/`. The
//! opening assignment (`SimulationBuilder::pause_before_prehistory`) is probed too: `opening:*`.
use crate::context::SimContext;
use crate::world::WorldState;
#[cfg(feature = "probe")]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(feature = "probe")]
use std::sync::{Mutex, PoisonError};

macro_rules! counters {
    ($($variant:ident => $label:literal,)*) => {
        /// A per-turn probe counter; `label` is its name in `Simulation::probe_counters`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[cfg_attr(not(feature = "probe"), allow(dead_code))]
        pub(crate) enum Counter {
            $($variant,)*
        }

        #[cfg_attr(not(feature = "probe"), allow(dead_code))]
        impl Counter {
            pub(crate) const ALL: &'static [Counter] = &[$(Counter::$variant,)*];

            pub(crate) const fn label(self) -> &'static str {
                match self {
                    $(Counter::$variant => $label,)*
                }
            }
        }
    };
}

counters! {
    PlanDirectLots => "plan_direct.lots",
    PlanDirectRows => "plan_direct.candidate_rows",
    PlanDirectDestinations => "plan_direct.destinations",
    DirectTrip => "direct_trip.calls",
    DirectTripZeroCapacity => "direct_trip.zero_capacity",
    DirectTripHiring => "direct_trip.hiring.calls",
    DirectTripHiringZero => "direct_trip.hiring.zero_capacity",
    DirectTripSale => "direct_trip.sale.calls",
    DirectTripSaleZero => "direct_trip.sale.zero_capacity",
    DirectTripOpening => "direct_trip.opening.calls",
    DirectTripOpeningZero => "direct_trip.opening.zero_capacity",
    HireLotsWithoutGroup => "queue_facility_hires.lots_without_group",
    PlanDirectRowsZero => "plan_direct.rows_all_zero_capacity",
    PlanDirectZeroRowDestinations => "plan_direct.destinations_in_zero_rows",
    PlanDirectLotDestinations => "plan_direct.lot_distinct_destinations",
    HireLotKeys => "queue_facility_hires.distinct_origin_good",
    SaleLotKeys => "facility_remote_sale.distinct_origin_good",
    BestSaleLots => "best_sale_direct.lots",
    BestSaleDestinations => "best_sale_direct.destinations",
    OpeningDirectLots => "opening_direct.lots",
    OpeningDirectDestinations => "opening_direct.destinations",
    LicensedForLoad => "licensed_for_load.calls",
    NegotiationNew => "negotiation_new.calls",
    ProspectiveCost => "prospective_cost.calls",
    GroupUtilisation => "group_utilisation.calls",
    CalendarRebuild => "company_calendar_rebuild.calls",
    FundGroupCashScan => "fund_group_cash.full_scans",
    PayableWithoutReserveScan => "payable_without_reserve_limit.scans",
    NpcLoanFind => "npc_loan.find_calls",
    CheckpointCapture => "open_quarter.checkpoint_captures",
    CheckpointBytes => "open_quarter.checkpoint_bytes",
    CheckpointRestore => "open_quarter.checkpoint_restores",
    CaptureOpenQuarter => "checkpoint.capture.open_quarter",
    CaptureCompanyExit => "checkpoint.capture.company_exit",
    CaptureClosing => "checkpoint.capture.succession_closing",
    RestoreOpeningError => "checkpoint.restore.open_quarter_error",
    RestoreOpeningDeclined => "checkpoint.restore.open_quarter_declined",
    RestoreExitFinalRow => "checkpoint.restore.company_exit_final_row",
    RestoreExitUnpaid => "checkpoint.restore.company_exit_unpaid",
    RestoreClosing => "checkpoint.restore.succession_closing",
    OpeningApplyRounds => "open_quarter.apply_rounds",
    OpeningRoleCandidates => "open_quarter.role_candidates",
    CarriageProgress => "merchants.carriage_progress_len",
    OperatingArrearsDebts => "operating_arrears.debts_paid",
    CargoLookups => "cargo.lookups",
    CargoLookupRows => "cargo.lookup_table_rows",
    AggregateCarriageMode => "aggregate.carriage_mode",
    AggregatePooledRows => "aggregate.pooled_rows",
    AggregateFlowNodes => "aggregate.flow_job_nodes",
    AggregateFlowRequests => "aggregate.flow_requests",
    Agents => "size.agents",
    Facilities => "size.facilities",
    Groups => "size.groups",
    CargoRows => "size.cargo_rows",
    Contracts => "size.contracts",
    Loans => "size.loans",
    NpcLoans => "size.npc_loans",
    Debts => "size.debts",
    CustodyClaims => "size.custody_claims",
    Orders => "size.orders",
    JournalRecords => "journal.records",
    JournalGoods => "journal.goods",
    JournalAccruals => "journal.accruals",
    JournalForeign => "journal.foreign",
    JournalRateSpans => "journal.rate_spans",
    JournalOwnership => "journal.ownership",
    FundGroupCashCalls => "fund_group_cash.calls",
    FundGroupCashEarlyExits => "fund_group_cash.early_exits",
    FundGroupCashCompleteScans => "fund_group_cash.complete_scans",
    FundGroupCashRows => "fund_group_cash.rows_visited",
    FundGroupCashMatched => "fund_group_cash.rows_matched",
    PayableCalls => "payable_without_reserve_limit.calls",
    PayableEarlyExits => "payable_without_reserve_limit.early_exits",
    PayableFullScans => "payable_without_reserve_limit.full_scans",
    PayableRows => "payable_without_reserve_limit.rows_visited",
    PayableMatched => "payable_without_reserve_limit.rows_matched",
    TaxWeekScans => "company_tax_week.scans",
    TaxWeekRecords => "company_tax_week.records_visited",
    TaxWeekRecordsMatched => "company_tax_week.records_this_week",
    TaxWeekAccruals => "company_tax_week.accruals_visited",
    TaxWeekAccrualsMatched => "company_tax_week.accruals_this_week",
    TaxWeekGoods => "company_tax_week.goods_visited",
    TaxWeekGoodsMatched => "company_tax_week.goods_this_week",
    TaxWeekTaxpayerLookups => "company_tax_week.taxpayer_lookups",
    TaxWeekCapitalized => "company_tax_week.capitalized_marks",
    TaxWeekCarriageLinks => "company_tax_week.carriage_links",
    TaxWeekFreight => "company_tax_week.freight_services_visited",
    TaxWeekExternalNotes => "company_tax_week.external_notes_visited",
    TaxWeekEntries => "company_tax_week.entries",
    TaxWeekBooked => "company_tax_week.entries_booked",
    TaxVehicleBooks => "company_tax.vehicle_books",
    TaxLedgerAccruals => "company_tax.ledger_accruals",
    TaxArrearClaims => "company_tax.arrear_claims",
    TaxPrepayments => "company_tax.prepayments",
    AuctionRows => "auctions.rows",
    AuctionDue => "auctions.rows_due",
    AuctionClosed => "auctions.closed",
    AuctionFailTitle => "auctions.fail_pending_title",
    AuctionFailReserve => "auctions.fail_cross_continent_reserve",
    AuctionFailBuyer => "auctions.fail_no_family_or_cash",
    AuctionFailAsking => "auctions.fail_asking_price",
    PendingTitleCalls => "auctions.pending_title.calls",
    PendingTitleLotHits => "auctions.pending_title.lot_hits",
    PendingTitleBillHits => "auctions.pending_title.bill_hits",
    PendingTitleFlightHits => "auctions.pending_title.flight_hits",
    PendingTitleLotRows => "auctions.pending_title.lot_rows",
    PendingTitleBillRows => "auctions.pending_title.bill_rows",
    PendingTitleFlightRows => "auctions.pending_title.flight_rows",
    CheckpointArchiveBytes => "open_quarter.checkpoint_archive_bytes",
    CheckpointArchiveSkipped => "open_quarter.checkpoint_archive_bytes_skipped",
    CheckpointSections => "open_quarter.checkpoint_sections",
    CaptureSkipped => "checkpoint.capture.skipped",
    CheckpointUndos => "open_quarter.checkpoint_typed_undos",
    CheckpointUndoBytes => "open_quarter.checkpoint_typed_undo_bytes",
    CopiedAgentsAssetMarkets => "checkpoint.copied_bytes.agents.asset_markets",
    CopiedAgentsBanks => "checkpoint.copied_bytes.agents.banks",
    CopiedAgentsBillRoom => "checkpoint.copied_bytes.agents.bill_room",
    CopiedAgentsCargo => "checkpoint.copied_bytes.agents.cargo",
    CopiedAgentsContracts => "checkpoint.copied_bytes.agents.contracts",
    CopiedAgentsDemandForecast => "checkpoint.copied_bytes.agents.demand_forecast",
    CopiedAgentsDevelopment => "checkpoint.copied_bytes.agents.development",
    CopiedAgentsFinance => "checkpoint.copied_bytes.agents.finance",
    CopiedAgentsGuidance => "checkpoint.copied_bytes.agents.guidance",
    CopiedAgentsIncomeTax => "checkpoint.copied_bytes.agents.income_tax",
    CopiedAgentsInputStore => "checkpoint.copied_bytes.agents.input_store",
    CopiedAgentsLabor => "checkpoint.copied_bytes.agents.labor",
    CopiedAgentsLand => "checkpoint.copied_bytes.agents.land",
    CopiedAgentsMargin => "checkpoint.copied_bytes.agents.margin",
    CopiedAgentsMerchantGenetics => "checkpoint.copied_bytes.agents.merchant_genetics",
    CopiedAgentsMigration => "checkpoint.copied_bytes.agents.migration",
    CopiedAgentsNobles => "checkpoint.copied_bytes.agents.nobles",
    CopiedAgentsOrders => "checkpoint.copied_bytes.agents.orders",
    CopiedAgentsPlayer => "checkpoint.copied_bytes.agents.player",
    CopiedAgentsPolicy => "checkpoint.copied_bytes.agents.policy",
    CopiedAgentsPurses => "checkpoint.copied_bytes.agents.purses",
    CopiedAgentsRequests => "checkpoint.copied_bytes.agents.requests",
    CopiedAgentsShip => "checkpoint.copied_bytes.agents.ship",
    CopiedAgentsShortLicences => "checkpoint.copied_bytes.agents.short_licences",
    CopiedAgentsTraderLoans => "checkpoint.copied_bytes.agents.trader_loans",
    CopiedCoreClock => "checkpoint.copied_bytes.core.clock",
    CopiedEconomyCurrency => "checkpoint.copied_bytes.economy.currency",
    CopiedEconomyHouseholdCash => "checkpoint.copied_bytes.economy.household_cash",
    CopiedEconomyHouseholds => "checkpoint.copied_bytes.economy.households",
    CopiedEconomyMarkets => "checkpoint.copied_bytes.economy.markets",
    CopiedEconomyModifiers => "checkpoint.copied_bytes.economy.modifiers",
    CopiedWorldHistory => "checkpoint.copied_bytes.world.history",
    CopiedWorldRoads => "checkpoint.copied_bytes.world.roads",
    CopiedWorldStartMark => "checkpoint.copied_bytes.world.start_mark",
    CopiedStatsJournal => "checkpoint.copied_bytes.stats.journal",
    CopiedOther => "checkpoint.copied_bytes.other",
    SaleCurrencyRefresh => "refresh_sale_currencies.calls",
    SaleCurrencyLots => "refresh_sale_currencies.lots_visited",
    SaleCurrencyRetitles => "refresh_sale_currencies.retitled_calls",
    SaleCurrencyRetitledCells => "refresh_sale_currencies.retitled_cells",
    SaleCurrencyRetitledLots => "refresh_sale_currencies.retitled_lots_visited",
    OwnerWalkIndexed => "shelf_owner_walk.indexed_calls",
    OwnerWalkFull => "shelf_owner_walk.full_calls",
    OwnerWalkLots => "shelf_owner_walk.lots_on_cells_read",
    PricingShelfReads => "pricing.shelf_quote.calls",
    PricingShelfLots => "pricing.shelf_quote.lots_on_shelf",
    PricingShelfLotsRead => "pricing.shelf_quote.lots_read",
    PricingBuyWalks => "pricing.buy.calls",
    PricingBuyLots => "pricing.buy.lots_on_shelf",
    PricingBuyLotsRead => "pricing.buy.lots_read",
    PricingBudgetCopies => "pricing.budget_copies",
    PricingSetupLots => "pricing.exchange_setup.lots_visited",
    PricingServedCells => "pricing.serve_own.cells",
    PricingWithdrawLots => "pricing.withdraw.lots_on_shelf",
    PricingOfferCalls => "pricing.offer.calls",
    PricingOfferReachCalls => "pricing.offer.reach_calls",
    PricingOfferScans => "pricing.offer.shelf_scans",
    PricingOfferLots => "pricing.offer.lots_scanned",
    PricingFillShelfLots => "pricing.buy.lots_on_shelf_per_fill",
    PricingStepCells => "pricing.step.cells",
    PricingSpoilCells => "pricing.step.spoiled_cells",
    PricingSpoilLots => "pricing.step.spoiled_lots_on_shelf",
    WholesaleCells => "wholesale_bids.cells",
    WholesaleProjections => "wholesale_bids.retail_queue.projections",
    WholesaleQueues => "wholesale_bids.retail_queue.walked",
    WholesaleQueueMembers => "wholesale_bids.retail_queue.members",
    WholesaleQueueOrders => "wholesale_bids.retail_queue.orders",
    WholesaleQueueOrdersWorked => "wholesale_bids.retail_queue.orders_worked",
    WholesaleQueueShorts => "wholesale_bids.retail_queue.shorts",
    WholesaleQueueClimbs => "wholesale_bids.retail_queue.climb_serves",
    WholesaleShelfLotsRead => "wholesale_bids.retail_queue.shelf_lots_read",
    WholesaleShelfLotsReset => "wholesale_bids.retail_queue.shelf_lots_restored",
    WholesaleSchedules => "wholesale_bids.schedules",
    MerchantStep => "merchants_execute.rows_stepped",
    MerchantCellsWeighed => "merchants_execute.cells_weighed",
    MerchantRoutesWeighed => "merchants_execute.cell_route_pairs",
    BankruptRows => "merchants.bankrupt.rows",
    BankruptDismissal => "merchants.bankrupt.dismissal_pending",
    BankruptHeld => "merchants.bankrupt.custody_opened_this_turn",
    BankruptUnsettled => "merchants.bankrupt.unsettled_or_custody",
    BankruptAssets => "merchants.bankrupt.assets_or_title",
    BankruptCashShort => "merchants.bankrupt.group_cash_short",
    BankruptRecapitalized => "merchants.bankrupt.recapitalized",
    ProductionFacility => "production_job.facilities_run",
    ArchiveResolveWaits => "quarter_close.archive_resolves_waited",
    WholesaleWorkers => "wholesale_bids.workers",
    ContractPlanWaves => "contracts.plan_ahead.waves",
    ContractPlansAhead => "contracts.plan_ahead.planned",
    ContractPlansAheadUsed => "contracts.plan_ahead.used",
    ContractPlansAheadDiscarded => "contracts.plan_ahead.discarded",
    HireWorkers => "queue_facility_hires.workers",
    HireLotsSurveyed => "queue_facility_hires.lots_surveyed_in_parallel",
    HireLotsRedecided => "queue_facility_hires.lots_redecided_after_a_row_was_taken",
    HireLotsStaged => "queue_facility_hires.lots_compared_staged",
    RequestsVisited => "requests.raise.visited",
    RequestsFacilityPriced => "requests.raise.facility_priced",
    RequestsRaised => "requests.raise.raised",
    FinanceEntries => "credit.finance.entries",
    FinanceGuildLookups => "credit.finance.guild_lookups",
    FinanceBills => "credit.finance.bills",
    SaleWorkers => "facility_remote_sale.workers",
    SaleLotsSurveyed => "facility_remote_sale.lots_surveyed_in_parallel",
    SaleLotsDiscarded => "facility_remote_sale.lots_discarded_after_a_sale",
    SaleResurveys => "facility_remote_sale.resurveys",
    SaleLotsStaged => "facility_remote_sale.lots_compared_staged",
    SaleChoices => "facility_remote_sale.choices",
    SaleSold => "facility_remote_sale.sold",
    HireRowsSkipped => "queue_facility_hires.rows_not_takeable",
    HireRowsScreenedOut => "queue_facility_hires.rows_without_room_screened_out",
    HireRowScreens => "queue_facility_hires.row_room_screens_computed",
    MerchantBeyondReused => "merchants_execute.beyond_node_values_reused",
    WholesaleQueuesWithoutDue => "wholesale_bids.retail_queue.skipped_without_due",
    PricingSetupWorkers => "pricing.exchange_setup.workers",
    PricingOfferPrefilled => "pricing.offer.prefilled_in_parallel",
    PricingOfferKeptForOwner => "pricing.offer.kept_after_own_withdrawal",
    PricingOfferForOthers => "pricing.offer.rescanned_for_another_buyer",
    PricingWishSurveyed => "pricing.wish.surveyed_in_parallel",
    ClosingRetirementsDeferred => "closing.accruals.retirements_deferred",
    ClosingRetirementPasses => "closing.accruals.retirement_passes",
    ExitInventoryShelfIndexed => "closing.exit_inventory.shelf_indexed",
    ExitInventoryShelfFull => "closing.exit_inventory.shelf_full_scans",
    CustodyRanksRun => "custody.settle_estate.debt_ranks_run",
    CustodyRanksSkipped => "custody.settle_estate.debt_ranks_skipped",
    StatsFoldSerial => "quarter_close.fold_serial",
    StatsFoldParallel => "quarter_close.fold_parallel",
    StatsFoldParts => "quarter_close.fold_parts",
    TaxWeekReadSerial => "company_tax_week.read_serial",
    TaxWeekReadParallel => "company_tax_week.read_parallel",
    SaleCurrencySerial => "refresh_sale_currencies.serial",
    SaleCurrencyParallel => "refresh_sale_currencies.parallel",
    LinesCacheHits => "lines_cache.hits",
    LinesCacheBuilds => "lines_cache.builds",
    RequestsEconomicsWorked => "requests.economics_worked",
    FinanceCandidateChunks => "credit.finance.candidate_chunks",
    WorkingCashSurveyed => "credit.keep_in_cash.surveyed_in_parallel",
    ContractOutsidePriced => "contracts.outside_quotes.priced",
    ContractOutsideReused => "contracts.outside_quotes.reused",
    ContractPartyScans => "contracts.parties.indexed_lookups",
    BankruptTitleIndexBuilds => "merchants.bankrupt.title_index.builds",
    BankruptTitleIndexed => "merchants.bankrupt.title_index.lookups",
    BankruptTitleLotsRead => "merchants.bankrupt.title_index.lots_read",
    CustodyDueReused => "custody.close.due_ranks_reused",
    CustodyDueRescanned => "custody.close.due_ranks_rescanned",
    MerchantBidRoutesKept => "merchants_execute.bid_routes_kept_from_search",
    ProductionSerialRuns => "production_job.serial_runs",
    ProductionBatches => "production_job.batches_surveyed",
    ProductionPlans => "production_job.facilities_surveyed_in_parallel",
    ProductionLinesReused => "production_job.lines_reused",
    ProductionLinesReread => "production_job.lines_reread_after_a_change",
    BankruptTitleScans => "production.bankrupt.title_scans",
    OpeningScanSerial => "opening_scans.serial",
    OpeningScanParallel => "opening_scans.parallel",
    OpeningScanRows => "opening_scans.rows",
    OpeningGroupRowsIndexed => "opening_scans.group_rows_indexed",
    ClosingDebtPassSkipped => "closing.debts.pass_skipped",
    ClosingDebtPassRun => "closing.debts.pass_run",
    ContractUtilisationRead => "contracts.outside_quotes.utilisation_read",
    ContractUtilisationReused => "contracts.outside_quotes.utilisation_reused",
    ContractOutsideRowsScreened => "contracts.outside_quotes.rows_screened",
    PricingTitledCells => "pricing.titles.titled_cells_read",
    PricingTitlesRefreshed => "pricing.titles.cells_refreshed",
    PricingWithdrawSkipped => "pricing.withdraw.skipped_without_own_lots",
    PricingBuyEmptySkipped => "pricing.buy.skipped_without_free_units",
    PricingReachCellsKept => "pricing.reach.cells_kept",
    PricingStepSurveyed => "pricing.step.surveyed_in_parallel",
    PricingStepSerial => "pricing.step.serial_passes",
    QuoteServiceRoomsComputed => "facility_quotes.service_rooms_computed",
    QuoteServiceRoomsReused => "facility_quotes.service_rooms_reused",
    NonDirectCalls => "facility_quotes.non_direct.calls",
    SaleEmployedRowListsBuilt => "facility_remote_sale.employed_row_lists_built",
    HireRowPlansBuilt => "queue_facility_hires.row_plans_built",
    HireRowPlansReused => "queue_facility_hires.row_plans_reused",
    FacilityStockSharedLines => "facility_stock.shared_lines",
    ExitStockBuild => "closing.cargo_index.builds",
    ExitStockLookup => "closing.cargo_index.lookups",
    ExitStockScan => "closing.cargo_index.full_scans",
    ProfitParallel => "company_tax.profit.parallel",
    ProfitSerial => "company_tax.profit.serial",
    MerchantStopBuilt => "merchants_execute.stop_values_built",
    MerchantStopReused => "merchants_execute.stop_values_reused",
    MerchantStopChanged => "merchants_execute.stop_values_changed",
    WholesaleQueueSharedReads => "wholesale_bids.retail_queue.shared_reads",
    OpeningCandidatesParallel => "opening_candidates.parallel",
    OpeningCandidatesFallback => "opening_candidates.serial_fallback",
    OpeningCandidatesResurvey => "opening_candidates.resurveyed",
    DispatchUtilisationRead => "contracts.dispatch_utilisation.read",
    DispatchUtilisationReused => "contracts.dispatch_utilisation.reused",
    MerchantSearchSlotsKept => "merchants_execute.search_slots_kept",
    OpeningScanLotLists => "opening_scans.cargo_lot_lists",
    SaleLotsSkipped => "facility_remote_sale.lots_skipped_after_a_sale",
    RequestsShortLines => "requests.post.short_lines",
    PriceCellsObserved => "stats.prices.cells",
    NpcLoanEvidenceBatched => "bank.npc_loans.evidence_batched",
    PricingSurveyAgainForOffers => "pricing.exchange_setup.surveyed_again_for_offers",
    PricingSurveyOffersUnused => "pricing.exchange_setup.offers_read_unused",
    PricingReachOffersKept => "pricing.offer.reach_offers_kept",
    PricingBuyRefreshesSaved => "pricing.buy.title_refreshes_saved",
    MerchantBidStockReused => "merchants_execute.bid_stock_reused_from_search",
}

/// The probe clock: milliseconds from any origin. Fork-join workers read it too.
#[cfg(feature = "probe")]
pub type ProbeClock = Box<dyn Fn() -> f64 + Send + Sync>;

/// The start of a timed span (`Probe::timer`), closed by `Probe::stop`.
#[cfg(feature = "probe")]
pub(crate) type Mark = Option<f64>;
#[cfg(not(feature = "probe"))]
pub(crate) type Mark = ();

#[cfg_attr(not(feature = "probe"), allow(dead_code))]
impl Counter {
    const COPIED: &'static str = "checkpoint.copied_bytes.";

    /// Counts the bytes rollback points copied of the section `key`.
    pub(crate) fn copied_bytes(key: &str) -> Counter {
        let section = |counter: &&Counter| counter.label().strip_prefix(Self::COPIED) == Some(key);
        *Self::ALL
            .iter()
            .find(section)
            .unwrap_or(&Counter::CopiedOther)
    }
}

/// Timer rows: label, milliseconds and calls.
#[cfg(feature = "probe")]
#[derive(Default)]
struct Rows {
    rows: Vec<(&'static str, f64, u64)>,
    /// Row slot by label address and length, so a hot `add` skips the string search.
    slots: std::collections::HashMap<(usize, usize), usize>,
}

#[cfg(feature = "probe")]
impl Rows {
    fn clear(&mut self) {
        self.rows.clear();
        self.slots.clear();
    }

    fn add(&mut self, label: &'static str, ms: f64, calls: u64) {
        let rows = &mut self.rows;
        let slot = *self
            .slots
            .entry((label.as_ptr() as usize, label.len()))
            .or_insert_with(|| {
                rows.iter()
                    .position(|row| row.0 == label)
                    .unwrap_or_else(|| {
                        rows.push((label, 0.0, 0));
                        rows.len() - 1
                    })
            });
        let row = &mut rows[slot];
        row.1 += ms;
        row.2 += calls;
    }
}

/// What one fork-join worker records, until the calling thread merges it into the probe
/// (`wasm32` never forks).
#[cfg(feature = "probe")]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct WorkerSink {
    rows: Rows,
    counters: Vec<u64>,
}

/// What one fork-join worker records (nothing without the feature).
#[cfg(not(feature = "probe"))]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct WorkerSink;

#[cfg(feature = "probe")]
thread_local! {
    static SINK: std::cell::RefCell<Option<WorkerSink>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "probe")]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl WorkerSink {
    /// Runs `f` with this thread's probe calls recorded apart, and returns the record.
    pub(crate) fn record<R>(f: impl FnOnce() -> R) -> (R, WorkerSink) {
        let sink = WorkerSink {
            rows: Rows::default(),
            counters: vec![0; Counter::ALL.len()],
        };
        SINK.with(|slot| *slot.borrow_mut() = Some(sink));
        let result = f();
        let sink = SINK.with(|slot| slot.borrow_mut().take());
        (result, sink.expect("the worker sink is taken once"))
    }
}

#[cfg(not(feature = "probe"))]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl WorkerSink {
    #[inline(always)]
    pub(crate) fn record<R>(f: impl FnOnce() -> R) -> (R, WorkerSink) {
        (f(), WorkerSink)
    }
}

/// One simulation's turn probe. The thread that owns the simulation records straight into it;
/// fork-join workers record into their `WorkerSink`.
#[cfg(feature = "probe")]
pub(crate) struct Probe {
    clock: Option<ProbeClock>,
    open: AtomicBool,
    /// Set during a parallel section: only then may a thread hold a worker sink.
    forked: AtomicBool,
    rows: Mutex<Rows>,
    counters: Box<[AtomicU64]>,
}

/// One simulation's turn probe.
#[cfg(not(feature = "probe"))]
#[derive(Default)]
pub(crate) struct Probe;

#[cfg(feature = "probe")]
impl Default for Probe {
    fn default() -> Self {
        Self {
            clock: None,
            open: AtomicBool::new(false),
            forked: AtomicBool::new(false),
            rows: Mutex::default(),
            counters: Counter::ALL.iter().map(|_| AtomicU64::new(0)).collect(),
        }
    }
}

#[cfg(feature = "probe")]
impl Probe {
    pub(crate) fn set_clock(&mut self, clock: ProbeClock) {
        self.clock = Some(clock);
    }

    fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    fn main_rows(&self) -> std::sync::MutexGuard<'_, Rows> {
        self.rows.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a turn: clears the rows and counters of the previous one.
    pub(crate) fn open(&self) {
        self.open.store(true, Ordering::Relaxed);
        self.main_rows().clear();
        for counter in self.counters.iter() {
            counter.store(0, Ordering::Relaxed);
        }
    }

    /// Ends the turn and returns its timer rows in milliseconds.
    pub(crate) fn close(&self) -> Vec<(&'static str, f64)> {
        self.open.store(false, Ordering::Relaxed);
        self.rows()
    }

    /// The timer rows of the last opened span, in milliseconds.
    pub(crate) fn rows(&self) -> Vec<(&'static str, f64)> {
        self.main_rows().rows.iter().map(|r| (r.0, r.1)).collect()
    }

    fn now(&self) -> Option<f64> {
        if !self.is_open() {
            return None;
        }
        self.clock.as_ref().map(|clock| clock())
    }

    pub(crate) fn timer(&self) -> Mark {
        self.now()
    }

    pub(crate) fn stop(&self, label: &'static str, mark: Mark) {
        if let (Some(start), Some(end)) = (mark, self.now()) {
            self.add(label, end - start);
        }
    }

    /// Adds `ms()` to the row when it is above zero; `ms` runs only while a turn is probed.
    pub(crate) fn add_with(&self, label: &'static str, ms: impl FnOnce() -> f64) {
        if self.is_open() {
            let ms = ms();
            if ms > 0.0 {
                self.add(label, ms);
            }
        }
    }

    /// Runs `f` on this thread's worker sink and returns its answer; `None` on the thread that
    /// records straight into the probe.
    fn in_worker<R>(&self, f: impl FnOnce(&mut WorkerSink) -> R) -> Option<R> {
        if !self.forked.load(Ordering::Relaxed) {
            return None;
        }
        SINK.with(|slot| slot.borrow_mut().as_mut().map(f))
    }

    fn add(&self, label: &'static str, ms: f64) {
        if self.in_worker(|sink| sink.rows.add(label, ms, 1)).is_none() {
            self.main_rows().add(label, ms, 1);
        }
    }

    /// Changes a counter of the last opened turn; `change` returns the new value from the old.
    fn update(&self, counter: Counter, change: impl Fn(u64) -> u64) -> u64 {
        let at = counter as usize;
        let in_sink = self.in_worker(|sink| {
            sink.counters[at] = change(sink.counters[at]);
            sink.counters[at]
        });
        in_sink.unwrap_or_else(|| {
            let slot = &self.counters[at];
            let value = change(slot.load(Ordering::Relaxed));
            slot.store(value, Ordering::Relaxed);
            value
        })
    }

    pub(crate) fn count(&self, counter: Counter, n: u64) {
        if self.is_open() {
            self.update(counter, |old| old + n);
        }
    }

    /// Sets the counter. A worker's value is added to the others when its sink is merged.
    pub(crate) fn set(&self, counter: Counter, n: u64) {
        if self.is_open() {
            self.update(counter, |_| n);
        }
    }

    /// Counts one event and says whether it is the first of each `every` (a sampling gate; a
    /// worker counts its own events).
    pub(crate) fn sample(&self, counter: Counter, every: u64) -> bool {
        self.is_open() && self.update(counter, |old| old + 1).is_multiple_of(every)
    }

    /// Adds `n()` to the counter; `n` runs only while a turn is probed.
    pub(crate) fn count_with(&self, counter: Counter, n: impl FnOnce() -> u64) {
        if self.is_open() {
            let n = n();
            self.update(counter, |old| old + n);
        }
    }

    /// The counters of the last probed turn, in declaration order.
    pub(crate) fn counters(&self) -> Vec<(&'static str, u64)> {
        Counter::ALL
            .iter()
            .map(|&c| (c.label(), self.counters[c as usize].load(Ordering::Relaxed)))
            .collect()
    }

    /// How many times each timer row ran in the last probed turn.
    pub(crate) fn calls(&self) -> Vec<(&'static str, u64)> {
        self.main_rows().rows.iter().map(|r| (r.0, r.2)).collect()
    }

    /// Runs a parallel section. `section` returns its result and the sinks of its workers in
    /// worker order; their timers and counters are summed into the probe in that order.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn forked<R>(&self, section: impl FnOnce() -> (R, Vec<WorkerSink>)) -> R {
        self.forked.store(true, Ordering::Relaxed);
        let (result, sinks) = section();
        self.forked.store(false, Ordering::Relaxed);
        let mut rows = self.main_rows();
        for sink in sinks {
            for (label, ms, calls) in sink.rows.rows {
                rows.add(label, ms, calls);
            }
            for (slot, n) in self.counters.iter().zip(sink.counters) {
                slot.store(slot.load(Ordering::Relaxed) + n, Ordering::Relaxed);
            }
        }
        result
    }
}

#[cfg(not(feature = "probe"))]
impl Probe {
    #[inline(always)]
    pub(crate) fn open(&self) {}

    #[inline(always)]
    pub(crate) fn close(&self) -> Vec<(&'static str, f64)> {
        Vec::new()
    }

    #[inline(always)]
    pub(crate) fn timer(&self) -> Mark {}

    #[inline(always)]
    pub(crate) fn stop(&self, _label: &'static str, _mark: Mark) {}

    #[inline(always)]
    pub(crate) fn add_with(&self, _label: &'static str, _ms: impl FnOnce() -> f64) {}

    #[inline(always)]
    pub(crate) fn count(&self, _counter: Counter, _n: u64) {}

    #[inline(always)]
    pub(crate) fn set(&self, _counter: Counter, _n: u64) {}

    #[inline(always)]
    pub(crate) fn count_with(&self, _counter: Counter, _n: impl FnOnce() -> u64) {}

    #[inline(always)]
    pub(crate) fn sample(&self, _counter: Counter, _every: u64) -> bool {
        false
    }

    #[inline(always)]
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn forked<R>(&self, section: impl FnOnce() -> (R, Vec<WorkerSink>)) -> R {
        section().0
    }
}

impl Probe {
    /// Runs `f` under a timer row named `label`.
    #[inline(always)]
    pub(crate) fn time<R>(&self, label: &'static str, f: impl FnOnce() -> R) -> R {
        let mark = self.timer();
        let result = f();
        self.stop(label, mark);
        result
    }
}

/// The timers of one call picked by `Probe::sampled`; inert for the calls in between.
pub(crate) struct Sampled<'a> {
    probe: &'a Probe,
    on: bool,
}

impl Sampled<'_> {
    #[inline(always)]
    pub(crate) fn timer(&self) -> Mark {
        if self.on {
            self.probe.timer()
        } else {
            Mark::default()
        }
    }

    #[inline(always)]
    pub(crate) fn stop(&self, label: &'static str, mark: Mark) {
        if self.on {
            self.probe.stop(label, mark);
        }
    }
}

impl Probe {
    /// Counts one call and times its parts when it is the first of each `every`.
    #[inline(always)]
    pub(crate) fn sampled(&self, counter: Counter, every: u64) -> Sampled<'_> {
        Sampled {
            probe: self,
            on: self.sample(counter, every),
        }
    }
}

impl WorldState {
    /// This simulation's probe (a unit value without the feature).
    #[inline(always)]
    pub(crate) fn probe(&self) -> &Probe {
        #[cfg(feature = "probe")]
        {
            &self.probe
        }
        #[cfg(not(feature = "probe"))]
        {
            &Probe
        }
    }

    /// Runs `f` on the world under a timer row named `label`.
    #[inline(always)]
    pub(crate) fn timed<R>(&mut self, label: &'static str, f: impl FnOnce(&mut Self) -> R) -> R {
        let mark = self.probe().timer();
        let result = f(self);
        self.probe().stop(label, mark);
        result
    }
}

impl SimContext {
    /// Runs `f` on the context under a timer row named `label`.
    #[inline(always)]
    pub(crate) fn timed<R>(&mut self, label: &'static str, f: impl FnOnce(&mut Self) -> R) -> R {
        let mark = self.world.probe().timer();
        let result = f(self);
        self.world.probe().stop(label, mark);
        result
    }
}

/// Records table sizes and journal lane lengths at the end of a probed turn.
#[inline(always)]
pub(crate) fn record_sizes(ctx: &SimContext) {
    #[cfg(feature = "probe")]
    {
        use crate::agents::{
            AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, LoanTable,
            NpcLoanTable,
        };
        let w = &ctx.world;
        let size = |counter, n: Option<usize>| w.probe().set(counter, n.unwrap_or(0) as u64);
        size(
            Counter::Agents,
            w.try_get::<AgentTable>().map(|t| t.count()),
        );
        size(
            Counter::Facilities,
            w.try_get::<FacilityTable>().map(|t| t.count()),
        );
        size(
            Counter::Groups,
            w.try_get::<GroupTable>().map(|t| t.count()),
        );
        size(
            Counter::CargoRows,
            w.try_get::<CargoTable>().map(|t| t.count()),
        );
        size(
            Counter::Contracts,
            w.try_get::<ContractTable>().map(|t| t.count()),
        );
        size(Counter::Loans, w.try_get::<LoanTable>().map(|t| t.count()));
        let contracts = w.try_get::<ContractTable>();
        size(
            Counter::Debts,
            contracts.map(|t| t.intermediation.debts.len()),
        );
        size(
            Counter::CustodyClaims,
            contracts.map(|t| t.custody.claims.len()),
        );
        size(
            Counter::Orders,
            w.try_get::<crate::agents::OrderTable>().map(|t| t.count()),
        );
        size(
            Counter::NpcLoans,
            w.try_get::<NpcLoanTable>().map(|t| t.count()),
        );
        for (counter, len) in crate::stats::probe_lanes(&w.journal) {
            w.probe().set(counter, len as u64);
        }
    }
    #[cfg(not(feature = "probe"))]
    let _ = ctx;
}
