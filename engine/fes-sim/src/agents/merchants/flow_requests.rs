//! Aggregate regions fill requests by flow (economy-flow spec 6.5). Each week an open request at a
//! node that is not stepped one by one is filled, by the same share the flow job moves goods with
//! (`merchants.flow_permille` and the pooled traits of the source's idle groups), scaled by the
//! margin of the reward over the cheapest source's price plus transport. The units leave that
//! source market's real stock and are reserved on the request as a flight; the escrow pays the
//! source its price when they set off and the rest of the reward stays with the flow, split the way
//! the flow job splits its margin (wages to the source's households, the rest to the destination's
//! traders). They arrive after the road travel time (`settle::land_flights`); no bond applies.
//!
//! Requests run before the ordinary flow and take their weight off the same pooled capacity, so
//! the flow gets what they leave. Only sources on the request's continent fill it, which keeps
//! each continent's money whole.
use super::aggregate::{FlowInputs, Pool};
use crate::agents::requests::{Poster, Request, RequestBoard};
use crate::agents::{FacilityTable, InputStore, LodState, PolicyState, PurseState};
use crate::context::SimContext;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{Account, GoodsRecord, Journal, Record, TransferKind};
use crate::world::{NodeTable, NodeTolls, RoadDistances, RouteTable};
use fes_core::{Fx, QualityGrade, SimDetail};
use std::mem::take;

/// One source market a request could be filled from.
struct Source {
    node: i32,
    cell: usize,
    turns: i32,
    price: i64,
    margin_raw: i64,
}

/// What the road charges per unit: the per-unit charges (raw Fx) and the sum of the toll rates at
/// the ends of its hops.
struct Road {
    unit_raw: i64,
    toll_raw: i64,
}

/// What the flow fills each week: every open request at an aggregate node.
pub fn fill_requests(ctx: &mut SimContext, pool: &mut Pool, inputs: &FlowInputs) {
    if ctx.world.get::<RequestBoard>().is_empty() {
        return;
    }
    let w = &mut ctx.world;
    let mut board = take(w.get_mut::<RequestBoard>());
    let mut households = take(&mut w.get_mut::<HouseholdCash>().cash);
    let mut float = take(&mut w.get_mut::<PurseState>().float);
    let markets = w.get_mut::<MarketStore>();
    let (mut stock, mut supply, mut demand) = (
        take(&mut markets.stock),
        take(&mut markets.supply),
        take(&mut markets.demand),
    );
    let mut journal = Journal::default();
    Fill {
        ctx,
        journal: &mut journal,
        pool,
        inputs,
        board: &mut board,
        households: &mut households,
        float: &mut float,
        stock: &mut stock,
        supply: &mut supply,
        demand: &mut demand,
    }
    .run();
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.stock = stock;
    markets.supply = supply;
    markets.demand = demand;
    ctx.world.get_mut::<PurseState>().float = float;
    ctx.world.get_mut::<HouseholdCash>().cash = households;
    *ctx.world.get_mut::<RequestBoard>() = board;
    ctx.world.journal.append(journal);
}

struct Fill<'a> {
    ctx: &'a SimContext,
    journal: &'a mut Journal,
    pool: &'a mut Pool,
    inputs: &'a FlowInputs<'a>,
    board: &'a mut RequestBoard,
    households: &'a mut [i64],
    float: &'a mut [i64],
    stock: &'a mut [i32],
    supply: &'a mut [i32],
    demand: &'a mut [i32],
}

impl Fill<'_> {
    fn run(&mut self) {
        let detail = &self.ctx.services.get::<LodState>().detail;
        for r in 0..self.board.len() {
            let q = self.board.requests()[r];
            let aggregate = detail[q.node as usize] != SimDetail::Detailed as u8;
            if !q.closed && q.open > 0 && self.ctx.turn() < q.deadline && aggregate {
                self.fill(r, &q);
            }
        }
    }

    /// How many units the poster takes now; zero when it takes none.
    fn room(&self, q: &Request) -> i64 {
        let world = &self.ctx.world;
        match q.poster {
            Poster::Facility(f) if (f as usize) < world.get::<FacilityTable>().count() => {
                let store = world.get::<InputStore>();
                let held =
                    store.held(f as usize, q.good) + self.board.in_flight_to(q.poster, q.good);
                store.cap(f as usize, q.good) - held
            }
            Poster::Town(_)
                if world
                    .get::<MarketStore>()
                    .try_find_cell(q.node as usize, q.good)
                    .is_some() =>
            {
                i64::MAX
            }
            _ => 0,
        }
    }

    fn fill(&mut self, r: usize, q: &Request) {
        let room = self.room(q);
        if room <= 0 {
            return;
        }
        let Some(source) = self.best_source(q) else {
            return;
        };
        let qty = self.quantity(q, &source).min(room);
        if qty <= 0 {
            return;
        }
        let arrives = self.ctx.turn() + source.turns.max(1);
        let Some(coins) = self.board.send_flight(r, qty, source.node, arrives) else {
            return;
        };
        self.take_goods(q, &source, qty, coins);
    }

    /// The source with the best margin over its price plus the road, then the nearest.
    fn best_source(&self, q: &Request) -> Option<Source> {
        let roads = self.ctx.services.get::<RoadDistances>();
        let reach = self.ctx.services.database.config.request_reach_turns;
        let mut best: Option<Source> = None;
        let near = roads.within(q.node, reach);
        for (s, _) in std::iter::once((q.node, 0)).chain(near.iter().copied()) {
            let Some(source) = self.source_at(q, s) else {
                continue;
            };
            let key = |b: &Source| (b.margin_raw, -b.turns, -b.node);
            if best.as_ref().is_none_or(|b| key(&source) > key(b)) {
                best = Some(source);
            }
        }
        best
    }

    fn source_at(&self, q: &Request, s: i32) -> Option<Source> {
        let nodes = self.ctx.services.get::<NodeTable>();
        let markets = self.ctx.world.get::<MarketStore>();
        let n = s as usize;
        if nodes.continent[n] != nodes.continent[q.node as usize] || self.pool.capacity[n] <= 0 {
            return None;
        }
        let cell = markets.try_find_cell(n, q.good)?;
        let turns = self.ctx.services.get::<RoadDistances>().turns(s, q.node)?;
        if self.stock[cell] <= 0 || self.ctx.turn() + turns.max(1) >= q.deadline {
            return None;
        }
        let price = i64::from(markets.price[cell]);
        let road = self.road(s, q)?;
        let toll = Fx::mul_int_raw(price, road.toll_raw);
        let margin_raw = ((q.reward - price - toll) << Fx::FRACTION_BITS) - road.unit_raw;
        if margin_raw <= 0 || margin_raw < self.pool.min_margin[n] * price {
            return None;
        }
        Some(Source {
            node: s,
            cell,
            turns,
            price,
            margin_raw,
        })
    }

    /// The charges along the shortest road from `s` to the request's node; `None` when there is
    /// no path of at most 16 hops.
    fn road(&self, s: i32, q: &Request) -> Option<Road> {
        let routes = self.ctx.services.get::<RouteTable>();
        let roads = self.ctx.services.get::<RoadDistances>();
        let vehicle = self.pool.vehicle_unit[s as usize];
        let (mut unit_raw, mut toll_raw, mut at) = (0i64, 0i64, s);
        for _ in 0..=16 {
            if at == q.node {
                return Some(Road { unit_raw, toll_raw });
            }
            let route = roads.next_hop(routes, at, q.node)? as usize;
            unit_raw += Fx::round_shift(self.inputs.route_cost[route].wrapping_mul(vehicle));
            at = routes.to[route];
            toll_raw += self.toll_rate(at, q.good);
        }
        None
    }

    fn toll_rate(&self, to: i32, good: i32) -> i64 {
        let tolls = self.ctx.services.get::<NodeTolls>();
        let markets = self.ctx.world.get::<MarketStore>();
        let statics = self.inputs.statics;
        let category = markets.good_category[good as usize] as usize;
        let mut rate = tolls.tariff[to as usize];
        if statics.category_specialty[to as usize * statics.category_count + category] != 0 {
            rate += tolls.specialty_surcharge[to as usize];
        }
        rate
    }

    /// The share of the open units the margin earns, as the flow job's share of a stock, rounded up
    /// so a small request still moves; within the source's stock and pooled capacity.
    fn quantity(&self, q: &Request, source: &Source) -> i64 {
        let config = &self.ctx.services.database.config;
        let policy = self.ctx.world.get::<PolicyState>();
        let markets = self.ctx.world.get::<MarketStore>();
        let n = source.node as usize;
        let base = config
            .merchant_flow_share
            .raw()
            .wrapping_mul(self.pool.spend[n]);
        let mut share = i128::from(Fx::round_shift(base));
        let row = self.inputs.statics.license_row[q.node as usize] * policy.base_good_count as i32
            + q.good / QualityGrade::COUNT as i32;
        if policy.licensed[row as usize] != 0 {
            let licensed = Fx::from_permille(i64::from(config.licensed_merchant_permille)).raw();
            share = (share * i128::from(licensed)) >> Fx::FRACTION_BITS;
        }
        let den = i128::from(q.reward) << (2 * Fx::FRACTION_BITS);
        let want = (i128::from(q.open) * share * i128::from(source.margin_raw) + den - 1) / den;
        let mut qty = (want.min(i128::from(i64::MAX)) as i64)
            .min(q.open)
            .min(i64::from(self.stock[source.cell]));
        let weight = i64::from(markets.good_weight[q.good as usize]);
        if weight > 0 {
            qty = qty.min(self.pool.capacity[n] / weight);
        }
        qty
    }

    /// The units leave the source market; the escrow's `coins` are paid out: the source's traders
    /// get its price, of the rest the flow's wages go to the source's households and what remains
    /// to the traders at the poster's node.
    fn take_goods(&mut self, q: &Request, source: &Source, qty: i64, coins: i64) {
        let markets = self.ctx.world.get::<MarketStore>();
        let node_float = &self.ctx.world.get::<PurseState>().node_float;
        let wage_raw = self.ctx.services.database.config.merchant_flow_wage.raw();
        let (n, cell) = (source.node as usize, source.cell);
        self.pool.capacity[n] -= qty * i64::from(markets.good_weight[q.good as usize]);
        self.stock[cell] -= qty as i32;
        let more = |v: i32| MarketStore::clamp_to_non_negative_int(i64::from(v) + qty);
        self.supply[cell] = more(self.supply[cell]);
        self.demand[cell] = more(self.demand[cell]);
        let paid = (qty * source.price).min(coins);
        let margin = coins - paid;
        let wage = Fx::mul_int_raw(Fx::mul_int_raw(qty, source.margin_raw), wage_raw);
        let wage = wage.clamp(0, margin);
        let escrow = Account::RequestEscrow(crate::agents::requests::request_id(q.poster, q.good));
        let source = Account::Float(node_float[n]);
        let destination = Account::Float(node_float[q.node as usize]);
        let household = self.ctx.world.household_account_node(n as i32);
        let turn = self.ctx.turn();
        let mut remaining = coins;
        for (payee, amount, kind, balance) in [
            (source, paid, TransferKind::Purchase, false),
            (
                Account::Households(household),
                wage,
                TransferKind::Wage,
                true,
            ),
            (destination, margin - wage, TransferKind::Fee, false),
        ] {
            let slot = if balance {
                &mut self.households[household as usize]
            } else if let Account::Float(purse) = payee {
                &mut self.float[purse as usize]
            } else {
                unreachable!()
            };
            self.journal.transfer_buffered(
                Record {
                    payer: escrow,
                    payee,
                    amount,
                    kind,
                    turn,
                },
                &mut remaining,
                slot,
            );
        }
        let buyer = crate::agents::requests::settle::poster_account(q.poster, q.payer);
        self.journal.record_goods(GoodsRecord {
            seller: source,
            buyer,
            good: q.good,
            qty,
            value: coins,
            turn,
        });
    }
}
