//! Aggregate regions fill requests by flow (economy-flow spec 6.5). Each week an open request at a
//! node that is not stepped one by one is filled, by the same share the flow job moves goods with
//! (`merchants.flow_permille` and the pooled traits of the source's idle groups), scaled by the
//! margin of the reward over the cheapest source's price plus transport. The units leave that
//! source market's real stock and are reserved on the request as a flight; the escrow pays the
//! source its price when they set off, then the luxury tax, and the rest of the reward stays with
//! the flow, split the way the flow job splits its margin (wages to the source's households, the
//! rest to the participating carrier). They arrive after the road travel time
//! (`settle::land_flights`); no bond applies.
//!
//! Requests run before the ordinary flow and take their weight off the same pooled capacity, so
//! the flow gets what they leave. Only sources on the request's continent fill it, which keeps
//! each continent's money whole.
use super::aggregate::{FlowInputs, Pool};
use crate::agents::buildings::checkpoint::count_untolled;
use crate::agents::credit::{settle_liens, PaidLot};
use crate::agents::intermediation::tax::quarterly_taxpayer;
use crate::agents::local_rule::toll::count_toll;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::regional_guilds::names::law::proves_origin;
use crate::agents::requests::{request_id, settle::poster_account, Poster, Request, RequestBoard};
use crate::agents::splendour::record_shown_goods;
use crate::agents::{AgentTable, FacilityTable, InputStore, LodState, PolicyState};
use crate::context::SimContext;
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::{adjust_acquisition_tax_basis, note_inventory_sale_cost};
use crate::economy::sovereign_sales::sovereign_sale_paid;
use crate::economy::MarketStore;
use crate::stats::inventory::owner_group;
use crate::stats::{transfer_from_buffer, Account, GoodsRecord, Record, TransferKind};
use crate::world::{Levy, NodeBanks, NodeTable, NodeTolls, RoadDistances, RouteTable, WorldState};
use fes_core::{Fx, QualityGrade, SimDetail};
use std::mem::take;

/// One source market a request could be filled from.
struct Source {
    node: i32,
    cell: usize,
    turns: i32,
    price: i64,
    /// What a unit of the order leaves at least after the luxury tax, in a lot of any size.
    reward: i64,
    margin_raw: i64,
    tolls: Vec<Toll>,
    untolled: Vec<(u32, i64)>,
}

/// What a place takes on a unit, for its treasury.
struct Toll {
    place: i32,
    treasury: Account,
    per_unit: i64,
}

/// What the road charges per unit: the per-unit charges (raw Fx) and the sum of the toll rates at
/// the ends of its hops.
struct Road {
    unit_raw: i64,
    tolls: Vec<Toll>,
    /// What nobody asks for, by the tile where the way enters a territory without a gate.
    untolled: Vec<(u32, i64)>,
}

/// What the flow fills each week: every open request at an aggregate node.
pub fn fill_requests(ctx: &mut SimContext, pool: &mut Pool, inputs: &FlowInputs) {
    if ctx.world.get::<RequestBoard>().is_empty() {
        return;
    }
    let mut board = take(ctx.world.get_mut::<RequestBoard>());
    Fill {
        ctx,
        pool,
        inputs,
        board: &mut board,
    }
    .run();
    *ctx.world.get_mut::<RequestBoard>() = board;
}

struct Fill<'a> {
    ctx: &'a mut SimContext,
    pool: &'a mut Pool,
    inputs: &'a FlowInputs<'a>,
    board: &'a mut RequestBoard,
}

impl Fill<'_> {
    fn run(&mut self) {
        for r in 0..self.board.len() {
            let q = self.board.requests()[r];
            let aggregate = self.ctx.services.get::<LodState>().detail[q.node as usize]
                != SimDetail::Detailed as u8;
            let turn = self.ctx.turn();
            let free = q.is_read(turn, 1) && q.members_weeks(turn) == 0;
            let offered = !q.closed && q.open > 0 && free && turn < q.deadline;
            if offered && aggregate {
                let probe = self.ctx.world.probe();
                probe.count(crate::probe::Counter::AggregateFlowRequests, 1);
                self.fill(r, &q);
            }
        }
    }

    /// How many units the poster takes now; zero when it takes none.
    fn room(&self, q: &Request) -> i64 {
        let world = &self.ctx.world;
        match q.poster {
            Poster::Facility(f) if (f as usize) < world.get::<FacilityTable>().count() => {
                let room = world.get::<InputStore>().room_under(f as usize, q.good);
                room - self.board.in_flight_to(q.poster, q.good)
            }
            Poster::Town(_)
                if world
                    .get::<MarketStore>()
                    .try_find_cell(q.node as usize, q.good)
                    .is_some() =>
            {
                i64::MAX
            }
            Poster::Site(_) => i64::MAX,
            _ => 0,
        }
    }

    fn fill(&mut self, r: usize, q: &Request) {
        let room = self.room(q);
        if room <= 0 || q.reward <= 0 {
            return;
        }
        let Some(source) = self.best_source(q) else {
            return;
        };
        let mut remaining = self.quantity(q, &source).min(room).min(q.escrow / q.reward);
        let n = source.node as usize;
        let weight = i64::from(self.ctx.world.get::<MarketStore>().good_weight[q.good as usize]);
        let arrives = self.ctx.turn() + source.turns.max(1);
        for index in 0..self.pool.carriers[n].len() {
            if remaining <= 0 {
                break;
            }
            let (carrier, capacity) = self.pool.carriers[n][index];
            let qty = if weight > 0 {
                remaining.min(capacity / weight)
            } else {
                remaining
            };
            if qty <= 0 || !self.local_carrier(n, carrier) {
                continue;
            }
            self.take_goods(r, q, &source, carrier, qty, arrives);
            let used = qty * weight;
            self.pool.carriers[n][index].1 -= used;
            self.pool.capacity[n] -= used;
            remaining -= qty;
        }
    }

    fn local_carrier(&self, node: usize, merchant: usize) -> bool {
        let continents = &self.ctx.services.get::<NodeTable>().continent;
        let home = self.ctx.world.get::<AgentTable>().home[merchant] as usize;
        continents[node] == continents[home]
    }

    fn fills(&self, q: &Request, cell: usize, units: i32) -> Vec<crate::economy::markets::LotFill> {
        let w = &self.ctx.world;
        let continents = &self.ctx.services.get::<NodeTable>().continent;
        w.get::<MarketStore>().quote_open_where(
            cell,
            poster_account(w, q.poster, q.payer),
            units,
            |owner| continents[owner.node(w) as usize] == continents[q.node as usize],
        )
    }

    fn available(&self, q: &Request, cell: usize) -> i64 {
        let w = &self.ctx.world;
        let markets = w.get::<MarketStore>();
        let continents = &self.ctx.services.get::<NodeTable>().continent;
        let units = markets.open_units_where(cell, poster_account(w, q.poster, q.payer), |owner| {
            continents[owner.node(w) as usize] == continents[q.node as usize]
        });
        i64::from(units)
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
        if nodes.continent[n] != nodes.continent[q.node as usize]
            || self.pool.capacity[n] <= 0
            || self.board.on_order(s, q.good)
        {
            return None;
        }
        let cell = markets.try_find_cell(n, q.good)?;
        let turns = self.ctx.services.get::<RoadDistances>().turns(s, q.node)?;
        if !self.pool.carriers[n]
            .iter()
            .any(|&(a, cap)| cap > 0 && self.local_carrier(n, a))
            || self.available(q, cell) <= 0
            || self.ctx.turn() + turns.max(1) >= q.deadline
        {
            return None;
        }
        let price = i64::from(markets.price[cell]);
        let road = self.road(s, q, price)?;
        let toll: i64 = road.tolls.iter().map(|toll| toll.per_unit).sum();
        let reward = q.reward - q.tax_of_unit(&self.ctx.world, &self.ctx.services);
        let margin_raw = ((reward - price - toll) << Fx::FRACTION_BITS) - road.unit_raw;
        if margin_raw <= 0 || margin_raw < self.pool.min_margin[n] * price {
            return None;
        }
        Some(Source {
            node: s,
            cell,
            turns,
            price,
            reward,
            margin_raw,
            tolls: road.tolls,
            untolled: road.untolled,
        })
    }

    fn luxury_tax(&self, q: &Request, coins: i64) -> (i64, Account) {
        q.luxury_tax(&self.ctx.world, &self.ctx.services, coins)
    }

    /// The charges along the way of the table from `s` to the request's node; `None` when there is
    /// no path of at most 16 hops.
    fn road(&self, s: i32, q: &Request, price: i64) -> Option<Road> {
        let routes = self.ctx.services.get::<RouteTable>();
        let roads = self.ctx.services.get::<RoadDistances>();
        let vehicle = self.pool.vehicle_unit[s as usize];
        let nodes = self.ctx.services.get::<NodeTable>();
        let banks = self.ctx.services.get::<NodeBanks>();
        let (mut tolls, mut untolled) = (Vec::new(), Vec::new());
        let mut unit_raw = 0i64;
        let path = roads.path(routes, s, q.node)?;
        if path.len() > 16 {
            return None;
        }
        for route in path.into_iter().map(|route| route as usize) {
            unit_raw += Fx::round_shift(self.inputs.route_cost[route].wrapping_mul(vehicle));
            if nodes.continent[routes.to[route] as usize] != nodes.continent[s as usize] {
                return None;
            }
            let paid = |(place, per_unit)| Toll {
                place,
                treasury: crate::agents::money_ledger::state_account(nodes, banks, place),
                per_unit,
            };
            let levies = routes.levies(route);
            let dues = levies.map(|levy| (levy.market, self.levy_on(&levy, q.good, price)));
            tolls.extend(dues.filter(|&(_, toll)| toll > 0).map(paid));
            let missed = routes.untolled(route).iter();
            untolled.extend(missed.map(|(tile, levy)| (*tile, self.levy_on(levy, q.good, price))));
        }
        Some(Road {
            unit_raw,
            tolls,
            untolled,
        })
    }

    /// What a levy takes of a unit. Without roads on the tiles it counts the unit's price at the
    /// source.
    fn levy_on(&self, levy: &Levy, good: i32, price: i64) -> i64 {
        let nodes = self.ctx.services.get::<NodeTable>();
        let tolls = self.ctx.services.get::<NodeTolls>();
        let markets = self.ctx.world.get::<MarketStore>();
        let statics = self.inputs.statics;
        let category = markets.good_category[good as usize] as usize;
        let rate = levy.rate(&tolls.tariff, &tolls.specialty_surcharge, |node| {
            let at = node as usize * statics.category_count + category;
            statics.category_specialty[at] != 0
        });
        let value = if self.ctx.services.get::<RouteTable>().on_tiles() {
            let market = find_nearest_market(nodes, markets, levy.market, good);
            market.map_or(0, |(_, cell)| i64::from(markets.price[cell]))
        } else {
            price
        };
        Fx::mul_int_clamped(value, rate)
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
        let den = i128::from(source.reward) << (2 * Fx::FRACTION_BITS);
        let want = (i128::from(q.open) * share * i128::from(source.margin_raw) + den - 1) / den;
        let mut qty = (want.min(i128::from(i64::MAX)) as i64)
            .min(q.open)
            .min(self.available(q, source.cell));
        let weight = i64::from(markets.good_weight[q.good as usize]);
        if weight > 0 {
            qty = qty.min(self.pool.capacity[n] / weight);
        }
        qty
    }

    /// The poster buys the goods with committed escrow and pays the participating carrier.
    fn take_goods(
        &mut self,
        r: usize,
        q: &Request,
        source: &Source,
        carrier: usize,
        qty: i64,
        arrives: i32,
    ) {
        let cell = source.cell;
        let fills = self.fills(q, cell, qty.min(i64::from(i32::MAX)) as i32);
        let owned: i64 = fills.iter().map(|fill| i64::from(fill.units)).sum();
        assert_eq!(qty, owned);
        let turn = self.ctx.turn();
        let wage_raw = self.ctx.services.database.config.merchant_flow_wage.raw();
        let continent = self.ctx.services.get::<NodeTable>().continent[source.node as usize];
        let coins = qty * q.reward;
        // `q` is a copy: an earlier source may have drawn on the account since.
        let tax = self.luxury_tax(&self.board.requests()[r], coins);
        let (margin, wage) = freight_margin(source, qty, coins - tax.0, wage_raw);
        let w = &mut self.ctx.world;
        let market = w.get_mut::<MarketStore>();
        let market_node = market.market_for_cell(cell);
        assert!(market.consume_owned(cell, &fills));
        let buyer = poster_account(w, q.poster, q.payer);
        let buyer_group = owner_group(w, buyer);
        let carrier = Account::Merchant(carrier as i32);
        let carrier_group = owner_group(w, carrier);
        let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
        let mut balance = 0;
        let internal_freight =
            buyer_group.is_some() && buyer_group == carrier_group && margin > wage;
        for fill in fills {
            let (seller, units) = (fill.owner, i64::from(fill.units));
            let (value, book) = (units * source.price, units * q.reward);
            let seller_group = owner_group(w, seller);
            let groups = (buyer_group, seller_group);
            let basis = fill_basis(fill.basis, internal_freight, groups, (book, value));
            let basis = if buyer_group.is_some() && buyer_group == seller_group {
                adjust_acquisition_tax_basis(
                    basis,
                    book,
                    quarterly_taxpayer(w, seller, turn),
                    quarterly_taxpayer(w, buyer, turn),
                )
            } else {
                basis
            };
            let nodes = self.ctx.services.get::<NodeTable>();
            let origin = (proves_origin(w, nodes, seller, q.node), fill.mark);
            let mut proceeds_buffer = self
                .board
                .send_flight_with_basis(r, units, (source.node, arrives), basis, origin)
                .expect("funded request covers every source fill");
            assert_eq!(proceeds_buffer, book);
            let proceeds = transfer_from_buffer(
                w,
                Record {
                    payer: escrow,
                    payee: seller,
                    amount: value,
                    kind: q.poster.pays_as(),
                    turn,
                },
                &mut proceeds_buffer,
            );
            assert_eq!(proceeds, value);
            sovereign_sale_paid(w, seller, proceeds);
            settle_liens(w, seller, PaidLot::whole(cell, &fill, value));
            balance += proceeds_buffer;
            let goods = GoodsRecord {
                seller,
                buyer,
                good: q.good,
                qty: units,
                value,
                turn,
            };
            w.journal
                .record_consignment_sale(market_node, goods, proceeds, 0);
            note_inventory_sale_cost(w, goods, continent, fill.basis);
            record_shown_goods(w, &self.ctx.services.database, goods, fill.mark);
            if matches!(seller, Account::Player(_)) && value > 0 {
                w.journal
                    .note_player_sale_costs([(units, fill.sale_cost())]);
            }
        }
        pay_tax(w, escrow, tax, &mut balance, turn);
        pay_tolls(w, source, qty, escrow, &mut balance, turn);
        pay_wage_and_fee(w, source.node, escrow, carrier, wage, &mut balance, turn);
    }
}

/// What the taxed reward leaves after the source price and tolls, and the wage taken from it.
fn freight_margin(source: &Source, qty: i64, reward: i64, wage_raw: i64) -> (i64, i64) {
    let tolls: i64 = source.tolls.iter().map(|toll| toll.per_unit * qty).sum();
    let margin = reward - source.price * qty - tolls;
    let wage =
        Fx::mul_int_clamped(Fx::mul_int_clamped(qty, source.margin_raw), wage_raw).clamp(0, margin);
    (margin, wage)
}

/// The basis a filled lot carries on its flight; `groups` are the buyer's and the seller's
/// and `amounts` the book and paid values.
fn fill_basis(
    basis: Option<InventoryBasis>,
    internal_freight: bool,
    (buyer_group, seller_group): (Option<i32>, Option<i32>),
    (book, value): (i64, i64),
) -> Option<InventoryBasis> {
    if internal_freight {
        // shortcut: the carrier's own cost is unknown on internal aggregate freight.
        basis.filter(|basis| basis.book_cost().is_none() && buyer_group == seller_group)
    } else if let Some(group) = buyer_group.filter(|&group| Some(group) == seller_group) {
        carry_group_basis(basis, group, book, value)
    } else {
        Some(InventoryBasis {
            book,
            group: None,
            tax: None,
        })
    }
}

/// The basis a lot keeps when the goods change hands inside one group.
fn carry_group_basis(
    basis: Option<InventoryBasis>,
    group: i32,
    book: i64,
    value: i64,
) -> Option<InventoryBasis> {
    basis.and_then(|basis| {
        let Some(prior_book) = basis.book_cost() else {
            return Some(basis.carry_tax_only(group, Fx::ONE, book - value));
        };
        let carried = basis
            .group
            .filter(|&(id, _)| id == group)
            .map_or(prior_book, |(_, cost)| cost);
        Some(InventoryBasis {
            book,
            group: Some((group, carried.checked_add(book - value)?)),
            tax: basis.carried_tax(group, carried, carried, book - value),
        })
    })
}

fn pay_tax(
    w: &mut WorldState,
    escrow: Account,
    (amount, state): (i64, Account),
    balance: &mut i64,
    turn: i32,
) {
    let record = Record {
        payer: escrow,
        payee: state,
        amount,
        kind: TransferKind::Tax,
        turn,
    };
    assert_eq!(transfer_from_buffer(w, record, balance), amount);
}

fn pay_tolls(
    w: &mut WorldState,
    source: &Source,
    qty: i64,
    escrow: Account,
    balance: &mut i64,
    turn: i32,
) {
    for toll in &source.tolls {
        let amount = toll.per_unit * qty;
        let record = Record {
            payer: escrow,
            payee: toll.treasury,
            amount,
            kind: TransferKind::RoadToll,
            turn,
        };
        assert_eq!(transfer_from_buffer(w, record, balance), amount);
        count_toll(w, toll.place, amount);
    }
    let untolled = source.untolled.iter();
    count_untolled(w, untolled.map(|&(tile, toll)| (tile, toll * qty)));
}

fn pay_wage_and_fee(
    w: &mut WorldState,
    node: i32,
    escrow: Account,
    carrier: Account,
    wage: i64,
    balance: &mut i64,
    turn: i32,
) {
    let households = Account::Households(w.household_account_node(node));
    for (payee, amount, kind) in [
        (households, wage, TransferKind::Wage),
        (carrier, *balance - wage, TransferKind::Fee),
    ] {
        let record = Record {
            payer: escrow,
            payee,
            amount,
            kind,
            turn,
        };
        transfer_from_buffer(w, record, balance);
    }
}
