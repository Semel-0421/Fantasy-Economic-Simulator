//! A trade's result the moment the player makes it (spec 5.2a): the queued commands and then the
//! new one run on the current state, in the order the Commands phase will run them, and the
//! player's purse, cart and local stock are read; then the state is put back.
use crate::agents::credit::{BondOffers, CreditStats};
use crate::agents::player::PlayerState;
use crate::commands::player_command::PlayerCommand;
use crate::commands::securities::SharesSold;
use crate::commands::trade::{ConsignmentChanged, GoodsTraded};
use crate::commands::{Command, CommandResult, RejectReason};
use crate::context::SimContext;
use crate::economy::markets::LotBook;
use crate::economy::settlement::shelf_stock;
use crate::economy::{HouseholdCash, MarketStore};
use crate::scenario::ScenarioRules;
use crate::simulation::Simulation;
use crate::views::{self, CargoView, ConsignmentView, PurseView};

/// What the player's position would be once the queued commands and this one apply.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CommandPreview {
    /// Why this command would be rejected, or `None` when it applies.
    pub error: Option<RejectReason>,
    pub purse: PurseView,
    pub cargo: CargoView,
    /// (good, stock) of the market where the player then stands; empty when `purse.on_the_road`.
    pub stock: Vec<(i32, i32)>,
    pub consignments: Vec<ConsignmentView>,
    pub trades: Vec<GoodsTraded>,
    pub consignment_changes: Vec<ConsignmentChanged>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub share_sales: Vec<SharesSold>,
}

/// The player's position now, with `error` as the command's answer.
pub fn position(ctx: &SimContext, error: Option<RejectReason>) -> CommandPreview {
    let player = ctx.world.get::<PlayerState>();
    let (node, on_the_road) = (player.node as usize, player.is_travelling());
    let markets = ctx.world.get::<MarketStore>();
    let goods = ctx.services.database.goods.len() as i32;
    let stock = (0..goods)
        .filter(|_| !on_the_road)
        .filter_map(|g| {
            markets
                .try_find_cell(node, g)
                .map(|c| (g, shelf_stock(ctx, c)))
        })
        .collect();
    CommandPreview {
        error,
        purse: views::purse(ctx),
        cargo: views::cargo(ctx),
        stock,
        consignments: views::consignments(ctx),
        trades: Vec::new(),
        consignment_changes: Vec::new(),
        share_sales: Vec::new(),
    }
}

/// Validates then applies (only on `Ok`), as the Commands phase does; returns the rejection.
fn run(ctx: &mut SimContext, cmd: &dyn Command) -> Option<RejectReason> {
    cmd.prepare(ctx);
    let result = cmd.validate(ctx);
    if result == CommandResult::Ok {
        cmd.apply(ctx);
    }
    result.reject()
}

/// Only the large components' columns written by commands and their helpers (market flows,
/// household payments and bond/share purchases). Keep this list in sync with command writes.
#[derive(Default)]
pub(crate) struct Scratch {
    lots: LotBook,
    sold_owned: Vec<i32>,
    deposited_owned: Vec<i32>,
    stock: Vec<i32>,
    supply: Vec<i32>,
    demand: Vec<i32>,
    cash: Vec<i64>,
    saved_year: Vec<i64>,
}

/// Commands never write the forecast; the other two components use column snapshots below.
const UNSERIALIZED: [&str; 3] = [
    "agents.demand_forecast",
    "economy.markets",
    "economy.household_cash",
];

impl Scratch {
    fn take(&mut self, ctx: &SimContext) {
        if let Some(m) = ctx.world.try_get::<MarketStore>() {
            self.lots.clone_from(&m.lots);
            self.sold_owned.clone_from(&m.sold_owned);
            self.deposited_owned.clone_from(&m.deposited_owned);
            self.stock.clone_from(&m.stock);
            self.supply.clone_from(&m.supply);
            self.demand.clone_from(&m.demand);
        }
        if let Some(c) = ctx.world.try_get::<HouseholdCash>() {
            self.cash.clone_from(&c.cash);
            self.saved_year.clone_from(&c.saved_year);
        }
    }

    /// Swaps the saved columns back; the changed ones become next preview's buffers.
    fn put_back(&mut self, ctx: &mut SimContext) {
        if ctx.world.try_get::<MarketStore>().is_some() {
            let m = ctx.world.get_mut::<MarketStore>();
            std::mem::swap(&mut m.lots, &mut self.lots);
            std::mem::swap(&mut m.sold_owned, &mut self.sold_owned);
            std::mem::swap(&mut m.deposited_owned, &mut self.deposited_owned);
            std::mem::swap(&mut m.stock, &mut self.stock);
            std::mem::swap(&mut m.supply, &mut self.supply);
            std::mem::swap(&mut m.demand, &mut self.demand);
        }
        if ctx.world.try_get::<HouseholdCash>().is_some() {
            let c = ctx.world.get_mut::<HouseholdCash>();
            std::mem::swap(&mut c.cash, &mut self.cash);
            std::mem::swap(&mut c.saved_year, &mut self.saved_year);
        }
    }
}

/// The services a command may change while it applies.
struct Saved {
    credit: Option<CreditStats>,
    offers: Option<BondOffers>,
    rules: Option<ScenarioRules>,
    opening_reserve: Option<crate::scenario::rules::OpeningReserve>,
}

impl Saved {
    fn take(ctx: &SimContext) -> Self {
        Self {
            credit: ctx.services.try_get::<CreditStats>().cloned(),
            offers: ctx.services.try_get::<BondOffers>().cloned(),
            rules: ctx.services.try_get::<ScenarioRules>().cloned(),
            opening_reserve: ctx.world.opening_reserve,
        }
    }

    fn put_back(self, ctx: &mut SimContext) {
        restore(ctx, self.credit);
        restore(ctx, self.offers);
        restore(ctx, self.rules);
        ctx.world.opening_reserve = self.opening_reserve;
    }
}

fn restore<T: std::any::Any + Send + Sync>(ctx: &mut SimContext, saved: Option<T>) {
    if let (Some(value), Some(slot)) = (saved, ctx.services.try_get_mut::<T>()) {
        *slot = value;
    }
}

impl Simulation {
    /// The result of `cmd` if queued now: every command already queued this week runs first, in
    /// order, then `cmd`, exactly as the next Commands phase will run them. Nothing changes: the
    /// world, the services commands touch (the bond-offer cache included) and the event queue are
    /// put back.
    pub fn preview_queued(&mut self, cmd: &dyn Command) -> CommandPreview {
        self.preview_queued_impl(cmd, None)
    }

    /// Like `preview_queued`, also reporting exact receipts caused by the new counter order.
    pub fn preview_counter(
        &mut self,
        cmd: &dyn Command,
    ) -> (CommandPreview, Vec<crate::event_record::SimEventRecord>) {
        let mut receipts = Vec::new();
        let view = self.preview_queued_impl(cmd, Some(&mut receipts));
        (view, receipts)
    }

    fn preview_queued_impl(
        &mut self,
        cmd: &dyn Command,
        receipts: Option<&mut Vec<crate::event_record::SimEventRecord>>,
    ) -> CommandPreview {
        let ctx = &mut self.ctx;
        // Previewed transactions belong to the hypothetical run.
        let journal = std::mem::take(&mut ctx.world.journal);
        let bonds = std::mem::take(&mut ctx.world.bond_evidence);
        let wages = std::mem::take(&mut ctx.world.stats_series.public_wages);
        let fraud = ctx.world.fraud.clone();
        let losses = ctx.world.loss_evidence.clone();
        let reported = ctx.world.group_statements.reported.clone();
        let filing_count = ctx.world.group_statements.len();
        let basis = ctx.world.facility_basis.clone();
        // Taken before `prepare`, which fills the unsaved bond-offer cache for this turn.
        let saved = Saved::take(ctx);
        cmd.prepare(ctx);
        let queued = ctx.commands.queued().to_vec();
        let columns_only = PlayerCommand::from_command(cmd).is_some()
            && queued
                .iter()
                .all(|q| PlayerCommand::from_command(q.as_ref()).is_some());
        // Custom commands may write other columns: preserve their previous restoration coverage.
        let skip: &[&str] = if columns_only {
            &UNSERIALIZED
        } else {
            &["agents.demand_forecast"]
        };
        let world = ctx.world.sections_except(skip);
        if columns_only {
            self.preview_scratch.take(ctx);
        }
        let events = ctx.events.pending_len();
        for q in &queued {
            run(ctx, q.as_ref());
        }
        let trade_start = ctx.events.pending_len();
        let error = run(ctx, cmd);
        let mut out = position(ctx, error);
        out.trades = ctx.events.pending_since(trade_start).copied().collect();
        out.consignment_changes = ctx.events.pending_since(trade_start).copied().collect();
        out.share_sales = ctx.events.pending_since(trade_start).copied().collect();
        if let Some(outcomes) = receipts {
            use crate::event_record::SimEventRecord as Event;
            macro_rules! collect {
                ($($variant:ident),+ $(,)?) => {
                    $(outcomes.extend(ctx.events.pending_since(trade_start).copied().map(Event::$variant));)+
                };
            }
            collect!(
                CoinsExchanged,
                GuildHallCargoMoved,
                PlayerLoanPayment,
                ShipBought,
                PlayerEquitySale
            );
        }
        for s in &world {
            ctx.world
                .load_section(s)
                .expect("a world reads back its own sections");
        }
        debug_assert!(crate::agents::banks::claims_fit(&ctx.world));
        if columns_only {
            self.preview_scratch.put_back(ctx);
        }
        saved.put_back(ctx);
        ctx.events.truncate_pending(events);
        ctx.world.journal = journal;
        ctx.world.facility_basis = basis;
        ctx.world.bond_evidence = bonds;
        ctx.world.stats_series.public_wages = wages;
        ctx.world.fraud = fraud;
        ctx.world.loss_evidence = losses;
        ctx.world.group_statements.truncate(filing_count);
        ctx.world.group_statements.reported = reported;
        out
    }
}
