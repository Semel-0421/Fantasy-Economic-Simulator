//! Session-local order identity and observed command movements. Neither is saved here.
use crate::agents::{BankState, PlayerState};
use crate::commands::support::{branch, local_continent, player};
use crate::commands::trade::{BuyGoods, ConsignmentChanged, GoodsTraded};
use crate::commands::{Command, CommandResult};
use crate::preview::CommandPreview;
use crate::{PlayerCommand, SimContext, Simulation};

/// Cash is always used first. The command separately requests whether to draw a shortfall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Funding {
    pub currency: i32,
    pub allow_deposit: bool,
    pub max_debit: i64,
}

/// All fields belong to one confirmation, including the side and units in command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub session: u64,
    pub actor: u32,
    pub turn: i32,
    pub revision: usize,
    pub reference: u64,
    pub site: i32,
    pub command: PlayerCommand,
    pub funding: Option<Funding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub order: Order,
    pub execution_turn: i32,
    pub error: Option<String>,
    pub trades: Vec<GoodsTraded>,
    pub consignments: Vec<ConsignmentChanged>,
    /// Nonzero (currency, signed change) pairs, including split sales.
    pub cash: Vec<(i32, i64)>,
    /// Local branch index and signed player deposit movement.
    pub deposit: Option<(usize, i64)>,
    pub lots: Vec<(u64, i32)>,
}

pub(crate) struct Before {
    lots: std::collections::BTreeMap<u64, i32>,
    start: usize,
    turn: i32,
    cash: Vec<i64>,
    deposit: Option<(usize, i64)>,
}

fn player_lots(ctx: &SimContext, order: &Order) -> std::collections::BTreeMap<u64, i32> {
    let good = match order.command {
        PlayerCommand::ConsignGoods { good, .. }
        | PlayerCommand::WithdrawConsignment { good, .. } => good,
        _ => return Default::default(),
    };
    if order.site != player(ctx).node {
        return Default::default();
    }
    let markets = ctx.world.get::<crate::economy::MarketStore>();
    let Some(cell) = markets.try_find_cell(order.site as usize, good) else {
        return Default::default();
    };
    // LotBook assigns sequences globally. Keep only this player's titles in the order cell.
    markets
        .titled_lots()
        .filter_map(|(at, l)| {
            (at == cell && matches!(l.owner, crate::stats::Account::Player(_)))
                .then_some((l.sequence, l.units))
        })
        .collect()
}
impl Before {
    pub(crate) fn new(ctx: &SimContext, order: &Order) -> Self {
        Self {
            lots: player_lots(ctx, order),
            start: ctx.events.pending_len(),
            turn: ctx.turn(),
            cash: ctx.world.get::<PlayerState>().coins.clone(),
            deposit: branch(ctx)
                .ok()
                .map(|n| (n, ctx.world.get::<BankState>().player_deposit[n])),
        }
    }
    pub(crate) fn finish(self, ctx: &SimContext, order: Order, error: Option<String>) -> Outcome {
        let cash = player(ctx)
            .coins
            .iter()
            .zip(self.cash)
            .enumerate()
            .filter_map(|(i, (&after, before))| {
                (after != before).then_some((i as i32, after - before))
            })
            .collect();
        let deposit = self.deposit.and_then(|(n, before)| {
            let delta = ctx.world.get::<BankState>().player_deposit[n] - before;
            (delta != 0).then_some((n, delta))
        });
        let lots = if error.is_none()
            && matches!(
                order.command,
                PlayerCommand::ConsignGoods { .. } | PlayerCommand::WithdrawConsignment { .. }
            ) {
            let after = player_lots(ctx, &order);
            let (larger, smaller) = if matches!(order.command, PlayerCommand::ConsignGoods { .. }) {
                (after, self.lots)
            } else {
                (self.lots, after)
            };
            larger
                .into_iter()
                .filter_map(|(seq, n)| {
                    let diff = n - smaller.get(&seq).copied().unwrap_or_default();
                    (diff > 0).then_some((seq, diff))
                })
                .collect()
        } else {
            Vec::new()
        };
        Outcome {
            lots,
            order,
            execution_turn: self.turn,
            error,
            cash,
            deposit,
            trades: ctx.events.pending_since(self.start).copied().collect(),
            consignments: ctx.events.pending_since(self.start).copied().collect(),
        }
    }
}

/// Called at the same boundary for speculative and real commands.
pub(crate) fn execute(
    ctx: &mut SimContext,
    cmd: &dyn Command,
    order: Option<&Order>,
) -> CommandResult {
    if let Some(order) = order {
        if order.site != player(ctx).node {
            return CommandResult::Error("SITE_CHANGED".into());
        }
        if let Some(buy) = (cmd as &dyn std::any::Any).downcast_ref::<BuyGoods>() {
            if order
                .funding
                .is_some_and(|funding| funding.currency != local_continent(ctx) as i32)
            {
                return CommandResult::Error("FUNDING_CHANGED".into());
            }
            return match buy.purchase(ctx, order.funding) {
                Ok(plan) => {
                    buy.settle(ctx, plan);
                    CommandResult::Ok
                }
                Err(reason) => CommandResult::Error(reason.into()),
            };
        }
    }
    let result = cmd.validate(ctx);
    if matches!(result, CommandResult::Ok) {
        cmd.apply(ctx)
    }
    result
}

#[derive(Debug)]
pub struct OrderPreview {
    pub revision: usize,
    pub position: CommandPreview,
    pub projected: Outcome,
}
impl OrderPreview {
    pub fn eligible(&self, sim: &Simulation, session: u64, actor: u32) -> bool {
        self.projected.error.is_none() && self.projected.order.check(sim, session, actor).is_ok()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Accepted {
    pub reference: u64,
    pub revision: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub reference: u64,
    pub reason: String,
}

impl Order {
    fn check(&self, sim: &Simulation, session: u64, actor: u32) -> Result<(), String> {
        if self.session != session || self.actor != actor {
            return Err("SESSION_CHANGED".into());
        }
        if self.turn != sim.turn() {
            return Err("STALE_WEEK".into());
        }
        let queue = &sim.context().commands;
        if self.revision != queue.len() {
            return Err("STALE_REVISION".into());
        }
        if !sim.context().player_started() {
            return Err("The player has not arrived.".into());
        }
        Ok(())
    }

    /// Session owners provide the active session and actor, not values from the request.
    pub fn preview(
        &self,
        sim: &mut Simulation,
        session: u64,
        actor: u32,
    ) -> Result<OrderPreview, String> {
        self.check(sim, session, actor)?;
        let command = self.command.clone().into_command();
        let (position, projected) = sim.preview_with_order(command.as_ref(), Some(self));
        Ok(OrderPreview {
            revision: self.revision,
            position,
            projected: projected.expect("order preview"),
        })
    }

    /// Task 4 looks up cached replies before calling this new-order path.
    pub fn submit(
        self,
        sim: &mut Simulation,
        session: u64,
        actor: u32,
    ) -> Result<Accepted, Refusal> {
        let reference = self.reference;
        self.enqueue(sim, session, actor)
            .map(|revision| Accepted {
                reference,
                revision,
            })
            .map_err(|reason| Refusal { reference, reason })
    }

    fn enqueue(self, sim: &mut Simulation, session: u64, actor: u32) -> Result<usize, String> {
        self.check(sim, session, actor)?;
        if self.reference == 0 {
            return Err("REFERENCE_REQUIRED".into());
        }
        if sim.history().contains(self.reference)
            || sim
                .context()
                .commands
                .orders
                .values()
                .any(|o| o.reference == self.reference)
        {
            return Err("REF_CONFLICT".into());
        }
        if matches!(self.command, PlayerCommand::BuyGoods { .. }) && self.funding.is_none() {
            return Err("CONSENT_REQUIRED".into());
        }
        if let Some(reason) = self.preview(sim, session, actor)?.position.error {
            return Err(reason);
        }
        let queue = &mut sim.ctx.commands;
        let index = queue.len();
        queue.enqueue_boxed(self.command.clone().into_command());
        queue.orders.insert(index, self);
        Ok(queue.len())
    }
}
