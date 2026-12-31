//! The week's opening and the player's input window (V44 Plan A, Task 3).
//!
//! A week runs opening (`begin_turn`, once) → the input window of immediate trades → the rest of
//! the pipeline. `Simulation::open_week` runs the opening early; `step` then skips it and closes
//! the window (`ReceiptBook::close_window`) before any system runs.
use crate::agents::cargo::CargoTable;
use crate::agents::receipts::{ReceiptBook, ReceiptId, RequestRecord};
use crate::commands::player_command::PlayerCommand;
use crate::commands::{CommandApplied, RejectCode, RejectReason};
use crate::context::SimContext;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::event_record::SimEventRecord;
use crate::simulation::Simulation;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::sync::Arc;

/// Section `core.turn_opening`, version 2. `opened_turn` is -1 until this turn's opening ran.
/// Version 2 adds the exchange budget of a week saved with its input window open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOpening {
    pub opened_turn: i32,
    pub window_closed: bool,
    /// Read from a save; `WorldState` moves it to `exchange_budget` once every section is read.
    pub(crate) loaded_budget: Option<ExchangeBudget>,
    /// True while `apply_now` runs a command; never saved.
    trading_now: bool,
    /// `begin_turn` calls since this world was built or loaded (tests); not saved.
    runs: u64,
}

impl Default for TurnOpening {
    fn default() -> Self {
        Self {
            opened_turn: -1,
            window_closed: false,
            loaded_budget: None,
            trading_now: false,
            runs: 0,
        }
    }
}

impl Component for TurnOpening {
    fn key(&self) -> &'static str {
        "core.turn_opening"
    }

    fn version(&self) -> i32 {
        2
    }

    /// Without the world's exchange budget; `WorldState` saves through `write_with_budget`.
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.write_with_budget(w, None);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let opened_turn = r.read_i32()?;
        let window_closed = r.read_bool()?;
        let budget = if version >= 2 && r.read_bool()? {
            Some(ExchangeBudget::read(r)?)
        } else {
            None
        };
        // Only a week left open (opened, window not yet closed) carries a budget.
        let open = opened_turn >= 0 && !window_closed;
        if opened_turn < -1 || (opened_turn == -1 && window_closed) || (budget.is_some() && !open) {
            return Err(IoError::InvalidLength);
        }
        self.opened_turn = opened_turn;
        self.window_closed = window_closed;
        self.loaded_budget = budget;
        Ok(())
    }
}

impl TurnOpening {
    /// `budget`: the world's exchange budget when it belongs to this open week.
    pub(crate) fn write_with_budget(
        &self,
        w: &mut DotNetWriter<Vec<u8>>,
        budget: Option<&ExchangeBudget>,
    ) {
        w.write_i32(self.opened_turn).unwrap();
        w.write_bool(self.window_closed).unwrap();
        w.write_bool(budget.is_some()).unwrap();
        if let Some(budget) = budget {
            budget.write(w);
        }
    }

    /// The budget to save: the world's, when this week is open and the budget is this week's.
    pub(crate) fn open_budget<'a>(
        &self,
        turn: i32,
        budget: &'a Option<(i32, ExchangeBudget)>,
    ) -> Option<&'a ExchangeBudget> {
        let open = self.opened_turn == turn && !self.window_closed;
        budget
            .as_ref()
            .filter(|(t, _)| open && *t == turn)
            .map(|(_, b)| b)
    }
}

fn opened(ctx: &SimContext) -> bool {
    ctx.world
        .try_get::<TurnOpening>()
        .is_some_and(|o| o.opened_turn == ctx.turn())
}

/// Runs this turn's opening unless it already ran. The one guard of every pipeline path.
pub(crate) fn open(ctx: &mut SimContext) -> Result<(), SimError> {
    if opened(ctx) {
        return Ok(());
    }
    ctx.events.begin_turn();
    crate::pipeline::begin_turn(ctx)?;
    crate::agents::known_quotes::record(ctx);
    let turn = ctx.turn();
    if let Some(o) = ctx.world.try_get_mut::<TurnOpening>() {
        o.opened_turn = turn;
        o.runs += 1;
    }
    Ok(())
}

/// Opens the turn if needed, then closes the input window before any system runs.
pub(crate) fn start_systems(ctx: &mut SimContext) -> Result<(), SimError> {
    open(ctx)?;
    crate::agents::receipts::settle_open(ctx);
    if let Some(player) = ctx
        .world
        .try_get_mut::<crate::agents::player::PlayerState>()
    {
        player.week_path = None;
    }
    let turn = ctx.turn();
    if let Some(book) = ctx.world.try_get_mut::<ReceiptBook>() {
        book.close_window(turn);
    }
    if let Some(o) = ctx.world.try_get_mut::<TurnOpening>() {
        o.window_closed = true;
    }
    Ok(())
}

/// Whether this turn's input window is open.
pub(crate) fn window_open(ctx: &SimContext) -> bool {
    ctx.world
        .try_get::<TurnOpening>()
        .is_some_and(|o| o.opened_turn == ctx.turn() && !o.window_closed)
}

/// Whether this turn's input window was opened and then closed: a step ran, or stopped halfway.
pub(crate) fn window_closed(ctx: &SimContext) -> bool {
    ctx.world
        .try_get::<TurnOpening>()
        .is_some_and(|o| o.opened_turn == ctx.turn() && o.window_closed)
}

/// Whether the running command is an immediate trade, not one of the weekly queue.
pub(crate) fn trading_now(ctx: &SimContext) -> bool {
    ctx.world
        .try_get::<TurnOpening>()
        .is_some_and(|o| o.trading_now)
}

fn set_trading_now(ctx: &mut SimContext, on: bool) {
    if let Some(o) = ctx.world.try_get_mut::<TurnOpening>() {
        o.trading_now = on;
    }
}

/// From the next turn this turn's purchases are ordinary cargo.
fn clear_receipt_tags(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let bought = ctx.world.try_get::<ReceiptBook>();
    if !bought.is_some_and(|book| book.bought_in(turn)) {
        return;
    }
    if let Some(cargo) = ctx.world.try_get_mut::<CargoTable>() {
        cargo.clear_receipts();
    }
    if let Some(markets) = ctx.world.try_get_mut::<MarketStore>() {
        markets.clear_receipts();
    }
}

/// Called by `finish_turn`: the next turn starts unopened.
pub(crate) fn reset(ctx: &mut SimContext) {
    clear_receipt_tags(ctx);
    if let Some(o) = ctx.world.try_get_mut::<TurnOpening>() {
        o.opened_turn = -1;
        o.window_closed = false;
    }
}

/// What `apply_now` did. `replayed`: the stored outcome of an earlier identical request;
/// `events_expired`: that outcome's events are no longer kept.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ApplyOutcome {
    pub result: Result<Option<ReceiptId>, RejectReason>,
    pub events: Vec<SimEventRecord>,
    pub replayed: bool,
    pub events_expired: bool,
}

impl ApplyOutcome {
    fn refused(code: RejectCode, text: &str) -> Self {
        Self {
            result: Err(RejectReason::new(code, &[], text)),
            events: Vec::new(),
            replayed: false,
            events_expired: false,
        }
    }
}

fn immediate(cmd: &PlayerCommand) -> bool {
    matches!(
        cmd,
        PlayerCommand::BuyGoods { .. }
            | PlayerCommand::SellGoods { .. }
            | PlayerCommand::MoveCargo { .. }
            | PlayerCommand::ConsignGoods { .. }
            | PlayerCommand::WithdrawConsignment { .. }
            | PlayerCommand::CancelPurchase { .. }
            | PlayerCommand::WalkTiles { .. }
    )
}

/// The request's canonical payload: the command's debug form, stable for equal commands.
fn payload(cmd: &PlayerCommand) -> Vec<u8> {
    format!("{cmd:?}").into_bytes()
}

fn take_events(ctx: &mut SimContext, start: usize) -> Vec<SimEventRecord> {
    ctx.events
        .take_pending_since(start)
        .iter()
        .map(|e| SimEventRecord::of(e.as_ref()))
        .collect()
}

impl Simulation {
    /// Runs this turn's opening once and returns the events it published (removed from the
    /// queue, so they are delivered once); later calls in the same turn return none.
    pub fn open_week(&mut self) -> Result<Result<Vec<SimEventRecord>, RejectReason>, SimError> {
        if self.is_scenario() {
            return Ok(Err(RejectReason::new(
                RejectCode::ScenarioUnsupported,
                &[],
                "Scenarios trade through the weekly queue.",
            )));
        }
        let ctx = &mut self.ctx;
        if opened(ctx) {
            return Ok(Ok(Vec::new()));
        }
        let start = ctx.events.pending_len();
        open(ctx)?;
        Ok(Ok(take_events(ctx, start)))
    }

    /// `begin_turn` calls since this world was built or loaded.
    pub fn opening_runs(&self) -> u64 {
        self.ctx
            .world
            .try_get::<TurnOpening>()
            .map_or(0, |o| o.runs)
    }

    /// Applies an immediate trade in this turn's input window. A `request` id makes a resend
    /// safe: the same command returns the stored outcome without running again.
    pub fn apply_now(
        &mut self,
        cmd: PlayerCommand,
        request: Option<u64>,
    ) -> Result<ApplyOutcome, SimError> {
        let payload = payload(&cmd);
        let book = self.ctx.world.get::<ReceiptBook>();
        if let Some(record) = request.and_then(|id| book.request(id)) {
            if record.payload != payload {
                return Ok(ApplyOutcome::refused(
                    RejectCode::RequestConflict,
                    "This request id was used for another command.",
                ));
            }
            return Ok(ApplyOutcome {
                result: record.result.clone(),
                events: record.events.clone().unwrap_or_default(),
                replayed: true,
                events_expired: record.events.is_none(),
            });
        }
        if let Some(refusal) = self.window_refusal(&cmd) {
            return Ok(refusal);
        }
        Ok(self.run_now(cmd, request, payload))
    }

    fn window_refusal(&self, cmd: &PlayerCommand) -> Option<ApplyOutcome> {
        let ctx = &self.ctx;
        let (code, text) = if self.is_scenario() {
            (
                RejectCode::ScenarioUnsupported,
                "Scenarios trade through the weekly queue.",
            )
        } else if !window_open(ctx) {
            (RejectCode::WeekNotOpen, "The week is not open for trading.")
        } else if !ctx.commands.is_empty() {
            (
                RejectCode::QueueNotEmpty,
                "Queued commands must run with the week first.",
            )
        } else if !immediate(cmd) {
            (
                RejectCode::NotImmediate,
                "This command runs with the week, not immediately.",
            )
        } else if !ctx.player_started() {
            (RejectCode::NotArrived, "The player has not arrived.")
        } else {
            return None;
        };
        Some(ApplyOutcome::refused(code, text))
    }

    /// Prepare, validate and apply as the Commands phase does; only `Ok` applies.
    fn run_now(
        &mut self,
        cmd: PlayerCommand,
        request: Option<u64>,
        payload: Vec<u8>,
    ) -> ApplyOutcome {
        let ctx = &mut self.ctx;
        let command: Arc<dyn crate::commands::Command> = Arc::from(cmd.into_command());
        command.prepare(ctx);
        if let Some(reason) = command.validate(ctx).reject() {
            return ApplyOutcome {
                result: Err(reason),
                events: Vec::new(),
                replayed: false,
                events_expired: false,
            };
        }
        let start = ctx.events.pending_len();
        let first_id = ctx.world.get::<ReceiptBook>().next_id();
        set_trading_now(ctx, true);
        command.apply(ctx);
        set_trading_now(ctx, false);
        let turn = ctx.turn();
        ctx.events.publish(CommandApplied { command, turn });
        let events = take_events(ctx, start);
        let book = ctx.world.get_mut::<ReceiptBook>();
        let receipt = (first_id < book.next_id()).then_some(ReceiptId(first_id));
        if let (Some(id), Some(request)) = (receipt, request) {
            book.set_request(id, request);
        }
        let result = Ok(receipt);
        if let Some(request) = request {
            book.record_request(
                request,
                RequestRecord {
                    payload,
                    turn,
                    result: result.clone(),
                    events: Some(events.clone()),
                },
            );
        }
        ApplyOutcome {
            result,
            events,
            replayed: false,
            events_expired: false,
        }
    }
}
