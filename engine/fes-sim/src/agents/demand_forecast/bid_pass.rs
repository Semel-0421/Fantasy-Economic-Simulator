//! The retail queue of one wholesale bid pass: the result of `retail_queue_at`, with what does
//! not change during the pass worked out once. Nothing here outlives the pass or is shared with
//! another stage.
use super::{wholesale_retail, RetailPrice, RetailProjection, RetailQueue};
use crate::agents::buildings::temple::{chest_of, purse_with_chest};
use crate::agents::splendour::{place_pace, shows};
use crate::context::{Services, SimContext};
use crate::economy::pricing::demand::{
    cell_base, weekly_memo, CurveMemo, DemandParams, WeeklyWish,
};
use crate::economy::pricing::fresh::FreshGroups;
use crate::economy::pricing::luxury::{luxury_weights, LuxuryWeights};
use crate::economy::pricing::luxury_share;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketFlows, MarketStore};
use crate::probe::Counter;
use crate::stats::Account;
use crate::type_map::IntMap;
use crate::world::{NodeTable, RoadDistances, WorldState};
use fes_core::Fx;
use std::ops::Range;

/// One retail queue in this many is timed by part (`wholesale_bids/retail_queue_sampled/*`).
const QUEUE_SAMPLE_EVERY: u64 = 64;

/// Per bid target: the sub-regions its next clearance serves, in node order. Read-only once
/// built, so evaluations may share it.
pub(crate) struct RetailRegions {
    turn: i32,
    slot: Vec<u32>,
    regions: Vec<Region>,
    members: Vec<Member>,
    climbs: Vec<i32>,
    shared: Vec<SharedOrders>,
}

type Order = (i64, i64, i64);

#[derive(Default)]
struct SharedOrders {
    start: usize,
    orders: Vec<Option<Order>>,
}

struct Region {
    next_clearance: i32,
    period: i32,
    due: bool,
    members: Range<usize>,
}

/// The nodes whose clearing falls on one turn, and the roads between them.
struct ClearingPass<'a> {
    ctx: &'a SimContext,
    nodes: &'a NodeTable,
    roads: &'a RoadDistances,
    closing: i32,
}

impl ClearingPass<'_> {
    fn is_due(&self, node: i32) -> bool {
        self.ctx
            .schedule
            .is_due(self.nodes.level_of(node), self.closing)
    }

    fn joins(&self, node: i32, target: i32) -> bool {
        self.is_due(node) && self.roads.cost(node, target).is_some()
    }

    fn reaches(&self, node: i32, to: i32) -> bool {
        self.is_due(to) && self.roads.cost(node, to).is_some()
    }
}

struct Member {
    node: i32,
    payer: i32,
    /// Ancestors up to the target that this node can buy from, nearest first.
    climbs: Range<usize>,
}

impl RetailRegions {
    pub(crate) fn build(ctx: &SimContext, targets: &[i32]) -> Self {
        let nodes = ctx.services.get::<NodeTable>();
        let roads = ctx.services.get::<RoadDistances>();
        let turn = ctx.turn();
        let mut regions = Self {
            turn,
            slot: vec![0; nodes.count()],
            regions: Vec::with_capacity(targets.len()),
            members: Vec::new(),
            climbs: Vec::new(),
            shared: Vec::new(),
        };
        let mut subtree = Vec::new();
        for &target in targets {
            let cadence = ctx.schedule.cadence(nodes.level_of(target));
            let next_clearance = (-(i64::from(turn) + i64::from(cadence.offset)))
                .rem_euclid(i64::from(cadence.period)) as i32;
            let closing = turn.saturating_add(next_clearance);
            let pass = ClearingPass {
                ctx,
                nodes,
                roads,
                closing,
            };
            let first = regions.members.len();
            let due = pass.is_due(target);
            subtree.clear();
            if due {
                nodes.collect_subtree(target, &mut subtree);
                subtree.sort_unstable();
            }
            for &node in &subtree {
                regions.push_member(&pass, target, node);
            }
            regions.regions.push(Region {
                next_clearance,
                period: cadence.period,
                due,
                members: first..regions.members.len(),
            });
            regions.slot[target as usize] = regions.regions.len() as u32;
        }
        regions
    }

    fn push_member(&mut self, pass: &ClearingPass, target: i32, node: i32) {
        if node != target && !pass.joins(node, target) {
            return;
        }
        let climbs = self.climbs.len();
        let mut ancestor = if node == target {
            -1
        } else {
            pass.nodes.parent[node as usize]
        };
        while ancestor >= 0 {
            if pass.reaches(node, ancestor) {
                self.climbs.push(ancestor);
            }
            if ancestor == target {
                break;
            }
            ancestor = pass.nodes.parent[ancestor as usize];
        }
        self.members.push(Member {
            node,
            payer: pass.ctx.world.household_account_node(node),
            climbs: climbs..self.climbs.len(),
        });
    }

    fn region(&self, target: i32) -> &Region {
        let slot = self.slot[target as usize];
        assert!(slot > 0, "node {target} is not a target of this bid pass");
        &self.regions[slot as usize - 1]
    }

    /// Per node, the chunk and target of every bid target it is a member of.
    fn consumers_by_node(
        &self,
        targets: &[i32],
        chunk: usize,
        active: impl Fn(i32) -> bool,
    ) -> Vec<Vec<(usize, usize)>> {
        let mut consumers = vec![Vec::new(); self.slot.len()];
        for (index, &target) in targets.iter().enumerate() {
            if !active(target) {
                continue;
            }
            for member in &self.members[self.region(target).members.clone()] {
                consumers[member.node as usize].push((index / chunk, target as usize));
            }
        }
        consumers
    }

    /// A chunk stays on one worker. Only members in multiple chunks can miss
    /// more than one memo, so prepare those rows before pricing the targets.
    pub(crate) fn prepare_orders(
        &mut self,
        ctx: &SimContext,
        workers: &mut [&mut RetailScratch<'_>],
        targets: &[i32],
        chunk: usize,
        active: impl Fn(i32) -> bool,
    ) {
        let probe = ctx.world.probe();
        let mark = probe.timer();
        let markets = ctx.world.get::<MarketStore>();
        let consumers = self.consumers_by_node(targets, chunk, active);
        let nodes: Vec<_> = consumers
            .iter()
            .enumerate()
            .filter(|(_, uses)| uses.len() > 1 && uses[0].0 != uses.last().unwrap().0)
            .map(|(node, _)| node)
            .collect();
        if !nodes.is_empty() {
            let rows = ctx
                .services
                .fork_join
                .map(probe, &nodes, 8, workers, |worker, _, &node| {
                    shared_orders_at(ctx, markets, &consumers[node], worker, node)
                });
            self.shared
                .resize_with(self.slot.len(), SharedOrders::default);
            for (node, row) in nodes.into_iter().zip(rows) {
                self.shared[node] = row;
            }
        }
        probe.stop("wholesale_bids/shared_orders_wall", mark);
    }

    /// `RetailProjection::at` for a target of this pass.
    pub(crate) fn projection(
        &self,
        ctx: &SimContext,
        scratch: &mut RetailScratch<'_>,
        target: i32,
        cell: usize,
    ) -> RetailProjection {
        assert_eq!(self.turn, ctx.turn(), "bid pass used in another turn");
        let region = self.region(target);
        let queue = self.queue(&ctx.world, &ctx.services, scratch, target, cell);
        #[cfg(feature = "testing")]
        assert_eq!(
            queue,
            super::retail_queue_at(
                &ctx.world,
                &crate::economy::markets::ShelfView::live(ctx.world.get()),
                &ctx.services,
                &ctx.schedule,
                target,
                cell,
                self.turn.saturating_add(region.next_clearance),
            ),
            "retail queue of cell {cell} at node {target}"
        );
        let markets = ctx.world.get::<MarketStore>();
        let price = wholesale_retail(ctx, target as usize, cell);
        let observed_units = i64::from(markets.weekly_demand[cell]) * i64::from(region.period);
        let funded_sales = match price {
            RetailPrice::Anchor(_) => queue.units,
            RetailPrice::Observed(_) => queue.units.min(observed_units),
        };
        RetailProjection {
            queue,
            price,
            funded_sales,
            next_clearance: region.next_clearance,
            period: region.period,
        }
    }

    /// `projection` when its queue would hold units, otherwise `None`. Units are only counted
    /// where a member's order or its shortfall is served at `cell`, and a shortfall never exceeds
    /// the member's order; so when no member's order is due the queue holds none, and the
    /// shelves, wallets and climbs are not worked through.
    pub(crate) fn projection_if_sold(
        &self,
        ctx: &SimContext,
        scratch: &mut RetailScratch<'_>,
        target: i32,
        cell: usize,
    ) -> Option<RetailProjection> {
        let probe = ctx.world.probe();
        let worked = scratch.demand.worked;
        let due = self.any_order_due(&ctx.world, &ctx.services, scratch, target, cell);
        probe.count(
            Counter::WholesaleQueueOrdersWorked,
            scratch.demand.worked - worked,
        );
        if !due {
            probe.count(Counter::WholesaleQueuesWithoutDue, 1);
            #[cfg(feature = "testing")]
            assert!(
                self.projection(ctx, scratch, target, cell).queue.units <= 0,
                "queue of cell {cell} at node {target} holds units with no order due"
            );
            return None;
        }
        let projection = self.projection(ctx, scratch, target, cell);
        (projection.queue.units > 0).then_some(projection)
    }

    /// Whether any member of the target's due region orders the good this week (the orders are
    /// kept in the scratch for the queue that follows).
    fn any_order_due(
        &self,
        world: &WorldState,
        services: &Services,
        scratch: &mut RetailScratch<'_>,
        target: i32,
        cell: usize,
    ) -> bool {
        let region = self.region(target);
        if !region.due {
            return false;
        }
        let cols = OrderCols::of(world, services);
        let markets = cols.markets;
        for member in &self.members[region.members.clone()] {
            let own = own_cell(markets, target, member.node, cell);
            let Some(own) = own else {
                continue;
            };
            let (_, due, _) =
                scratch
                    .demand
                    .weekly_order(world, services, cols, member, own, &self.shared);
            if due > 0 {
                return true;
            }
        }
        false
    }

    /// Serve each short member from its ancestors, nearest first; returns the serves made.
    fn climb(
        &self,
        service: &mut PassService<'_>,
        shorts: &[(usize, i64)],
        members: &[Member],
        good: i32,
    ) -> u64 {
        shorts
            .iter()
            .map(|&(at, short)| self.climb_member(service, &members[at], short, good))
            .sum()
    }

    fn climb_member(
        &self,
        service: &mut PassService<'_>,
        member: &Member,
        mut short: i64,
        good: i32,
    ) -> u64 {
        let mut climbed = 0;
        for &ancestor in &self.climbs[member.climbs.clone()] {
            if short <= 0 {
                break;
            }
            if let Some(at) = service.markets.try_find_cell(ancestor as usize, good) {
                short = service.serve(at, member.payer, short, 0, 0);
                climbed += 1;
            }
        }
        climbed
    }

    fn queue(
        &self,
        world: &WorldState,
        services: &Services,
        scratch: &mut RetailScratch<'_>,
        target: i32,
        cell: usize,
    ) -> RetailQueue {
        let region = self.region(target);
        if !region.due {
            return RetailQueue::default();
        }
        let probe = world.probe();
        let sampled = probe.sampled(Counter::WholesaleQueues, QUEUE_SAMPLE_EVERY);
        let whole = sampled.timer();
        let cols = OrderCols::of(world, services);
        let markets = cols.markets;
        let nodes = services.get::<NodeTable>();
        let good = markets.cell_good[cell];
        let members = &self.members[region.members.clone()];
        let worked = scratch.demand.worked;
        let mark = sampled.timer();
        scratch.asks.clear();
        for (at, member) in members.iter().enumerate() {
            let own = if member.node == target {
                #[cfg(feature = "testing")]
                assert_eq!(
                    markets.try_find_cell(target as usize, good),
                    Some(cell),
                    "cell {cell} is not the cell of its good at node {target}"
                );
                Some(cell)
            } else {
                markets.try_find_cell(member.node as usize, good)
            };
            let Some(own) = own else {
                continue;
            };
            let order =
                scratch
                    .demand
                    .weekly_order(world, services, cols, member, own, &self.shared);
            scratch.asks.push(Ask { at, own, order });
        }
        sampled.stop("wholesale_bids/retail_queue_sampled/orders", mark);
        let mark = sampled.timer();
        let mut service = PassService {
            world,
            cash: cols.cash,
            nodes,
            markets,
            target,
            cell,
            ledger: scratch.ledger.open(),
            room: 0,
            units: 0,
            taxed: 0,
        };
        scratch.shorts.clear();
        for ask in &scratch.asks {
            let member = &members[ask.at];
            let (owned, order, luxury) = ask.order;
            let short = service.serve(ask.own, member.payer, order, owned, luxury);
            if short > 0 && member.node != target {
                scratch.shorts.push((ask.at, short));
            }
        }
        sampled.stop("wholesale_bids/retail_queue_sampled/serve", mark);
        let mark = sampled.timer();
        let climbed = self.climb(&mut service, &scratch.shorts, members, good);
        sampled.stop("wholesale_bids/retail_queue_sampled/climb", mark);
        let mark = sampled.timer();
        let queue = service.finish();
        sampled.stop("wholesale_bids/retail_queue_sampled/finish", mark);
        probe.count(Counter::WholesaleQueueMembers, members.len() as u64);
        probe.count(Counter::WholesaleQueueOrders, scratch.asks.len() as u64);
        probe.count(
            Counter::WholesaleQueueOrdersWorked,
            scratch.demand.worked - worked,
        );
        probe.count(Counter::WholesaleQueueShorts, scratch.shorts.len() as u64);
        probe.count(Counter::WholesaleQueueClimbs, climbed);
        let (read, reset) = scratch.ledger.take_lot_counts();
        probe.count(Counter::WholesaleShelfLotsRead, read);
        probe.count(Counter::WholesaleShelfLotsReset, reset);
        sampled.stop("wholesale_bids/retail_queue_sampled/total", whole);
        queue
    }
}

/// The orders of one node's cells that a bid target in another chunk also needs.
fn shared_orders_at(
    ctx: &SimContext,
    markets: &MarketStore,
    consumers: &[(usize, usize)],
    worker: &mut RetailScratch<'_>,
    node: usize,
) -> SharedOrders {
    let cols = OrderCols::of(&ctx.world, &ctx.services);
    let start = markets.market_cell_start[node] as usize;
    let end = start + markets.market_cell_count[node] as usize;
    let buyer = Account::Households(ctx.world.household_account_node(node as i32));
    let mut orders = Vec::with_capacity(end - start);
    let before = worker.demand.worked;
    for cell in start..end {
        let wanted = cell_wanted(markets, consumers, node, cell);
        orders.push(wanted.then(|| {
            worker
                .demand
                .work_out(&ctx.world, &ctx.services, cols, node, cell, buyer)
        }));
    }
    let worked = worker.demand.worked - before;
    ctx.world
        .probe()
        .count(Counter::WholesaleQueueOrdersWorked, worked);
    SharedOrders { start, orders }
}

fn cell_wanted(
    markets: &MarketStore,
    consumers: &[(usize, usize)],
    node: usize,
    cell: usize,
) -> bool {
    // Either the due check exhausts the members or the queue visits all.
    let eligible = |at: usize| {
        markets.price[at] > fes_data::money::MOST_PRICE_WITHOUT_BID && markets.consign_room(at) > 0
    };
    consumers.iter().rev().any(|&(_, target)| {
        if target == node {
            eligible(cell)
        } else {
            markets
                .try_find_cell(target, markets.cell_good[cell])
                .is_some_and(eligible)
        }
    })
}

/// The cell a queue member buys from: the target's own, or the member node's cell of that good.
fn own_cell(markets: &MarketStore, target: i32, node: i32, cell: usize) -> Option<usize> {
    let good = markets.cell_good[cell];
    if node == target {
        #[cfg(feature = "testing")]
        assert_eq!(
            markets.try_find_cell(target as usize, good),
            Some(cell),
            "cell {cell} is not the cell of its good at node {target}"
        );
        Some(cell)
    } else {
        markets.try_find_cell(node as usize, good)
    }
}

/// A member's own cell and its weekly order, waiting to be served.
struct Ask {
    at: usize,
    own: usize,
    order: (i64, i64, i64),
}

/// What one evaluator keeps between cells of a pass. Each parallel evaluator would own one.
pub(crate) struct RetailScratch<'a> {
    demand: NodeDemands<'a>,
    ledger: Ledger,
    asks: Vec<Ask>,
    shorts: Vec<(usize, i64)>,
}

impl<'a> RetailScratch<'a> {
    /// `curve` may hold factors of earlier passes and turns; it is keyed by the price ratio and
    /// the demand parameters only.
    pub(crate) fn new(ctx: &SimContext, curve: &'a mut CurveMemo) -> Self {
        let nodes = ctx.services.get::<NodeTable>().count();
        let params = DemandParams::from_config(&ctx.services.database.config);
        curve.prepare(&params);
        Self {
            demand: NodeDemands {
                params,
                curve,
                terms: vec![None; nodes],
                orders: vec![None; ctx.world.get::<MarketStore>().cell_count()],
                #[cfg(test)]
                reused: 0,
                worked: 0,
                shared_reads: 0,
            },
            ledger: Ledger {
                round: 0,
                wallets: vec![(0, 0); nodes],
                shelf_of: IntMap::default(),
                shelves: Vec::new(),
                owners: Vec::new(),
                stock: Vec::new(),
                left: Vec::new(),
                lots_read: 0,
                lots_reset: 0,
            },
            asks: Vec::new(),
            shorts: Vec::new(),
        }
    }

    pub(crate) fn shared_reads(&self) -> u64 {
        self.demand.shared_reads
    }
}

#[cfg(feature = "testing")]
impl RetailScratch<'_> {
    pub(crate) fn wish(&mut self, ctx: &SimContext, node: usize, cell: usize) -> WeeklyWish {
        let cols = OrderCols::of(&ctx.world, &ctx.services);
        self.demand
            .wish(&ctx.world, &ctx.services, cols, node, cell)
    }
}

#[cfg(test)]
impl RetailScratch<'_> {
    /// Orders answered from the pass instead of being worked out again.
    pub(crate) fn orders_reused(&self) -> u64 {
        self.demand.reused
    }
}

/// The world columns a weekly order reads, looked up once per queue instead of once per order.
#[derive(Clone, Copy)]
struct OrderCols<'w> {
    markets: &'w MarketStore,
    cash: &'w HouseholdCash,
    flows: &'w MarketFlows,
}

impl<'w> OrderCols<'w> {
    fn of(world: &'w WorldState, services: &'w Services) -> Self {
        Self {
            markets: world.get::<MarketStore>(),
            cash: world.get::<HouseholdCash>(),
            flows: services.get::<MarketFlows>(),
        }
    }
}

/// The part of a node's weekly order that is the same for every good.
#[derive(Clone, Copy)]
struct NodeDemand {
    level_weight: i64,
    price_index: i64,
    necessity_weight: i64,
    luxury_weight: LuxuryWeights,
    necessity_budget: i64,
    luxury_budget: i64,
}

impl NodeDemand {
    fn of(world: &WorldState, services: &Services, node: usize) -> Self {
        let cash = world.get::<HouseholdCash>();
        let config = &services.database.config;
        let nodes = services.get::<NodeTable>();
        let level = usize::from(nodes.level[node]);
        let population = world.get::<HouseholdState>();
        let pace = place_pace(world, node);
        Self {
            level_weight: config.level_demand_weight[level].raw(),
            price_index: world.get::<CurrencyState>().price_index[nodes.continent[node] as usize]
                .raw(),
            necessity_weight: population.necessity_weight(node, level, config).raw(),
            luxury_weight: luxury_weights(cash, population, node, level, pace, config),
            necessity_budget: cash.necessity_budget_factor(
                node,
                config.household_budget_weeks,
                config.household_alms_share.raw(),
                chest_of(world, node as i32),
            ),
            luxury_budget: cash.luxury_budget_factor(node, config.household_budget_weeks),
        }
    }
}

/// Node demand terms and cell orders, each worked out on its first use of the pass. The world
/// is not written during a pass, so they hold until the scratch is dropped at its end.
struct NodeDemands<'a> {
    params: DemandParams,
    curve: &'a mut CurveMemo,
    terms: Vec<Option<NodeDemand>>,
    /// Per cell: the weekly order of the cell's own households.
    orders: Vec<Option<Order>>,
    shared_reads: u64,
    #[cfg(test)]
    reused: u64,
    /// Orders worked out so far, for the probe.
    worked: u64,
}

impl NodeDemands<'_> {
    /// `weekly_order` of a cell for the households of its own node, from the pass when the cell
    /// was asked before.
    fn weekly_order(
        &mut self,
        world: &WorldState,
        services: &Services,
        cols: OrderCols<'_>,
        member: &Member,
        cell: usize,
        shared: &[SharedOrders],
    ) -> Order {
        let node = member.node as usize;
        let buyer = Account::Households(member.payer);
        let order = match shared.get(node).filter(|row| !row.orders.is_empty()) {
            Some(row) => {
                self.shared_reads += u64::from(cfg!(feature = "probe"));
                row.orders[cell - row.start].expect("eligible order missing from shared row")
            }
            None => match self.orders[cell] {
                Some(order) => {
                    #[cfg(test)]
                    {
                        self.reused += 1;
                    }
                    order
                }
                None => {
                    let order = self.work_out(world, services, cols, node, cell, buyer);
                    self.orders[cell] = Some(order);
                    order
                }
            },
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            order,
            super::weekly_order(
                world,
                &super::ShelfView::live(world.get()),
                services,
                node,
                cell,
                buyer
            ),
            "weekly order of cell {cell} at node {node}"
        );
        order
    }

    /// `weekly_wish` with the node's part taken from the pass.
    fn wish(
        &mut self,
        world: &WorldState,
        services: &Services,
        cols: OrderCols<'_>,
        node: usize,
        cell: usize,
    ) -> WeeklyWish {
        let terms = *self.terms[node].get_or_insert_with(|| NodeDemand::of(world, services, node));
        let OrderCols {
            markets,
            flows: modifiers,
            ..
        } = cols;
        let config = &services.database.config;
        let good = markets.cell_good[cell] as usize;
        let category = markets.good_category[good] as usize;
        let demand_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 1)];
        let value_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 2)];
        let mut value = Fx::from_raw(value_mul) * Fx::from_raw(terms.price_index);
        if markets.cell_specialty[cell] != 0 {
            value = value * config.specialty_price_multiplier;
        }
        let (base, anchor) = cell_base(
            markets.good_base_demand[good],
            markets.good_base_price[good],
            terms.level_weight,
            demand_mul,
            value.raw(),
        );
        let groups = world.get::<FreshGroups>();
        let grouped = groups.wish(cell, &self.params, Some(self.curve), markets.price[cell]);
        grouped.unwrap_or_else(|| {
            weekly_memo(
                &self.params,
                self.curve,
                base,
                markets.price[cell],
                anchor,
                luxury_share(config, &services.database.goods[good]).raw(),
                terms.necessity_weight,
                terms
                    .luxury_weight
                    .of(shows(&services.database, good as i32)),
            )
        })
    }

    /// `weekly_order` with the node's part taken from the pass.
    fn work_out(
        &mut self,
        world: &WorldState,
        services: &Services,
        cols: OrderCols<'_>,
        node: usize,
        cell: usize,
        buyer: Account,
    ) -> (i64, i64, i64) {
        let wish = self.wish(world, services, cols, node, cell);
        let terms = *self.terms[node].get_or_insert_with(|| NodeDemand::of(world, services, node));
        self.worked += u64::from(cfg!(feature = "probe"));
        let OrderCols { markets, cash, .. } = cols;
        let home = i64::from(cash.home_grown[cell]).min(wish.met).max(0);
        let owned = i64::from(markets.owned_by(cell, buyer))
            .min(wish.units - home)
            .max(0);
        let necessity = (wish.met - home - owned).max(0);
        let luxury = (wish.units - home - owned - necessity).max(0);
        let necessities = Fx::mul_int_raw(necessity, terms.necessity_budget);
        let luxuries = Fx::mul_int_raw(luxury, terms.luxury_budget);
        let due = (necessities + luxuries).saturating_add(i64::from(cash.pending_units[cell]));
        (
            owned,
            i64::from(MarketStore::clamp_to_non_negative_int(due)),
            luxuries,
        )
    }
}

/// Shelves as first read in the pass, and one evaluation's spending against them and against
/// the household wallets. A new round forgets the spending, never the shelves.
struct Ledger {
    round: u32,
    /// Per payer: the round it was opened in and what is left.
    wallets: Vec<(u32, i64)>,
    shelf_of: IntMap<(i32, i32), usize>,
    shelves: Vec<Shelf>,
    owners: Vec<Account>,
    stock: Vec<i32>,
    left: Vec<i32>,
    /// Lots read from the market and lots restored for a round, for the probe.
    lots_read: u64,
    lots_reset: u64,
}

struct Shelf {
    lots: Range<usize>,
    round: u32,
}

impl Ledger {
    fn open(&mut self) -> &mut Self {
        self.round += 1;
        self
    }

    fn take_lot_counts(&mut self) -> (u64, u64) {
        (
            std::mem::take(&mut self.lots_read),
            std::mem::take(&mut self.lots_reset),
        )
    }

    fn wallet(&mut self, world: &WorldState, cash: &HouseholdCash, payer: i32) -> &mut i64 {
        let wallet = &mut self.wallets[payer as usize];
        if wallet.0 != self.round {
            *wallet = (self.round, purse_with_chest(world, cash, payer));
        }
        &mut wallet.1
    }

    /// The lots of `cell` that a buyer paying in `currency` can take, untouched on the first
    /// use of a round.
    fn shelf(
        &mut self,
        world: &WorldState,
        nodes: &NodeTable,
        markets: &MarketStore,
        cell: usize,
        currency: i32,
    ) -> Range<usize> {
        let read = || {
            markets.quote_owned_where(cell, Account::Genesis, i32::MAX, |owner| {
                nodes.continent[owner.node(world) as usize] == currency
            })
        };
        let at = match self.shelf_of.get(&(cell as i32, currency)) {
            Some(&at) => at,
            None => {
                let first = self.owners.len();
                for lot in read() {
                    self.owners.push(lot.owner);
                    self.stock.push(lot.units);
                }
                self.left.resize(self.owners.len(), 0);
                if cfg!(feature = "probe") {
                    self.lots_read += (self.owners.len() - first) as u64;
                }
                self.shelves.push(Shelf {
                    lots: first..self.owners.len(),
                    round: 0,
                });
                self.shelf_of
                    .insert((cell as i32, currency), self.shelves.len() - 1);
                self.shelves.len() - 1
            }
        };
        let shelf = &mut self.shelves[at];
        let lots = shelf.lots.clone();
        if shelf.round != self.round {
            shelf.round = self.round;
            if cfg!(feature = "probe") {
                self.lots_reset += lots.len() as u64;
            }
            self.left[lots.clone()].copy_from_slice(&self.stock[lots.clone()]);
            #[cfg(feature = "testing")]
            assert!(
                read()
                    .iter()
                    .map(|lot| (lot.owner, lot.units))
                    .eq(lots.clone().map(|lot| (self.owners[lot], self.stock[lot]))),
                "shelf of cell {cell} changed during the bid pass"
            );
        }
        lots
    }

    /// Units left on the shelf of `cell` in this round; none when it was not served.
    fn shelf_left(&self, cell: usize, currency: i32) -> i64 {
        self.shelf_of
            .get(&(cell as i32, currency))
            .map(|&at| &self.shelves[at])
            .filter(|shelf| shelf.round == self.round)
            .map_or(0, |shelf| {
                self.left[shelf.lots.clone()]
                    .iter()
                    .map(|&units| i64::from(units))
                    .sum()
            })
    }

    /// `allocate_shelf` over the round's remaining units.
    fn allocate(&mut self, lots: Range<usize>, buyer: Account, funded: i64, owned: i64) -> i64 {
        let mut left = funded;
        let mut home = owned;
        for lot in lots {
            let available = if self.owners[lot] == buyer {
                &mut home
            } else {
                &mut left
            };
            let units = (*available).min(i64::from(self.left[lot]));
            *available -= units;
            self.left[lot] -= units as i32;
        }
        left
    }
}

/// `RetailService` over the pass ledger.
struct PassService<'a> {
    world: &'a WorldState,
    cash: &'a HouseholdCash,
    nodes: &'a NodeTable,
    markets: &'a MarketStore,
    target: i32,
    cell: usize,
    ledger: &'a mut Ledger,
    room: i64,
    units: i64,
    taxed: i64,
}

impl PassService<'_> {
    fn currency(&self) -> i32 {
        self.nodes.continent[self.target as usize]
    }

    fn serve(&mut self, at: usize, payer: i32, want: i64, owned: i64, luxury: i64) -> i64 {
        let price = i64::from(self.markets.price[at]);
        if price <= 0 {
            return want;
        }
        let buyer = Account::Households(payer);
        let currency = self.currency();
        let lots = self
            .ledger
            .shelf(self.world, self.nodes, self.markets, at, currency);
        let funded = want.min(*self.ledger.wallet(self.world, self.cash, payer) / price);
        let mut left = self.ledger.allocate(lots, buyer, funded, owned);
        if at == self.cell {
            self.units += funded;
            if payer == self.target {
                self.taxed += (funded - (want - luxury)).max(0);
            }
            self.room += left;
            left = 0;
        }
        let taken = funded - left;
        *self.ledger.wallet(self.world, self.cash, payer) -= price * taken;
        want - taken
    }

    fn finish(self) -> RetailQueue {
        let shelf_left = self.ledger.shelf_left(self.cell, self.currency());
        RetailQueue {
            room: MarketStore::clamp_to_non_negative_int(self.room),
            units: self.units,
            ahead: self.units - self.room + shelf_left,
            taxed: self.taxed,
        }
    }
}

#[cfg(test)]
mod chest_tests;
