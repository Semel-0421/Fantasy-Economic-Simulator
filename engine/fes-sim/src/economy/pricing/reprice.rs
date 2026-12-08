//! The price step of one market cell (C# `PriceParams`, `PriceCell`, `PriceKernel`) and C#
//! `PriceUpdateJob`, ported as a plain loop over markets in order.
use super::consumption::{Books, Scratch, Tally};
use super::decay::decay_loss;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::MarketStore;
use fes_core::Fx;
use fes_data::SimulationConfig;

/// Pricing constants in raw Q16.
#[derive(Clone, Copy, Debug)]
pub struct PriceParams {
    pub adjust_raw: i64,
    pub max_step_raw: i64,
    pub anchor_raw: i64,
    pub stock_pressure_raw: i64,
    pub min_price: i32,
    /// The traders' spread, which the households' consigned units are paid less (spec 12.2).
    pub spread: Fx,
    /// Share of raw stock above cover lost a week, in permille (0 = no storage loss).
    pub decay_permille: i32,
    /// Weeks of a cell's own weekly demand that stay safe from the storage loss.
    pub decay_cover_weeks: i32,
}

impl PriceParams {
    pub fn from_config(c: &SimulationConfig) -> Self {
        Self {
            adjust_raw: c.price_adjust_rate.raw(),
            max_step_raw: c.price_max_step.raw(),
            anchor_raw: c.price_anchor_rate.raw(),
            stock_pressure_raw: c.stock_pressure.raw(),
            min_price: c.min_price,
            spread: c.trader_spread,
            decay_permille: c.market_decay_permille,
            decay_cover_weeks: c.market_decay_cover_weeks,
        }
    }
}

/// One market cell's numbers, as a price step takes and leaves them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PriceCell {
    pub price: i32,
    pub prev_price: i32,
    pub stock: i32,
    pub supply: i32,
    pub demand: i32,
}

/// C# `PriceKernel.Step`: one market cell's price step, integer-only with symmetric rounding.
pub fn step(
    p: &PriceParams,
    base_price: i32,
    anchor_mul_raw: i64,
    elapsed_turns: i32,
    cell: &mut PriceCell,
    input_bid: i32,
) {
    let s = i64::from(cell.supply);
    let d = i64::from(cell.demand);
    let st = i64::from(cell.stock);
    let elapsed = i64::from(elapsed_turns);

    // Pressure in [-1, 1]: positive when demand outruns supply (stock counts partially as supply).
    let effective_supply = s + Fx::round_shift(st.wrapping_mul(p.stock_pressure_raw));
    let wanted = d + i64::from(input_bid);
    let total = wanted + effective_supply;
    let pressure_raw = if total == 0 {
        0
    } else {
        ((wanted - effective_supply) << Fx::FRACTION_BITS) / total
    };

    let max_step = p.max_step_raw.wrapping_mul(elapsed);
    let mut step_raw =
        Fx::round_shift(pressure_raw.wrapping_mul(p.adjust_raw)).wrapping_mul(elapsed);
    if step_raw > max_step {
        step_raw = max_step;
    }
    if step_raw < -max_step {
        step_raw = -max_step;
    }

    // Pull toward the anchor; at least one coin per update unless the market presses the other way.
    let anchor = Fx::round_shift(i64::from(base_price).wrapping_mul(anchor_mul_raw));
    let current = i64::from(cell.price);
    let gap = anchor - current;
    let mut pull = Fx::round_shift(gap.wrapping_mul(p.anchor_raw).wrapping_mul(elapsed));
    if pull == 0
        && gap != 0
        && p.anchor_raw != 0
        && (pressure_raw == 0 || (pressure_raw > 0) == (gap > 0))
    {
        pull = if gap > 0 { 1 } else { -1 };
    }

    let mut next = current + Fx::round_shift(current.wrapping_mul(step_raw)) + pull;
    if next < i64::from(p.min_price) {
        next = i64::from(p.min_price);
    }
    if next > i64::from(i32::MAX) {
        next = i64::from(i32::MAX);
    }

    let available = s + st;
    let traded = d.min(available);
    let remaining = available - traded;

    cell.prev_price = cell.price;
    cell.price = next as i32;
    cell.stock = remaining.min(i64::from(i32::MAX)) as i32;
    cell.supply = 0;
    cell.demand = 0;
}

/// How many of `pending` household units the market delivers: every other unit of demand is a
/// purchase already taken from the stock.
fn delivered_units(m: &MarketStore, c: usize, pending: i32) -> i64 {
    let others = (i64::from(m.demand[c]) - i64::from(pending)).max(0);
    (i64::from(m.supply[c]) + i64::from(m.stock[c]) - others)
        .min(i64::from(pending))
        .max(0)
}

/// What one node's households paid this step: `own` for units its own cells delivered, `reach` for
/// units bought from markets above (already credited to those markets, economy-flow 13.1).
#[derive(Clone, Copy, Default)]
struct Paid {
    own: i64,
    reach: i64,
}

/// Units one cell's households wished and its own cell could not deliver.
struct Short {
    market: usize,
    cell: usize,
    units: i64,
}

/// C# `PriceUpdateJob` constants.
pub struct Reprice {
    pub params: PriceParams,
    /// Bit l set = markets of level l are due.
    pub due_level_mask: i32,
    /// Bit l set = markets of level l reprice every turn and consume here.
    pub inline_level_mask: i32,
    /// Per level: turns since that level last repriced.
    pub level_elapsed: Vec<i32>,
}

impl Reprice {
    fn due(&self, s: &Scratch<'_>, market: usize) -> bool {
        self.due_level_mask & (1 << usize::from(s.level[market])) != 0
    }

    /// Steps every cell of every market whose level is due, paying for the households' units.
    /// Three passes so that what households buy up the chain settles in the turn it is paid for
    /// (economy-flow 13.1): every market consumes and serves its own households first, then the
    /// units an own cell could not deliver are bought from the markets above (nearest first), and
    /// only then every market's price is stepped, the sellers' sales included.
    pub fn run(&self, s: &Scratch<'_>, b: &mut Books) {
        let count = b.markets.market_count();
        let mut paid = vec![Paid::default(); count];
        let mut shorts = Vec::new();
        for (market, paid) in paid.iter_mut().enumerate() {
            if self.due(s, market) {
                self.serve_own(s, market, b, paid, &mut shorts);
            }
        }
        for short in &shorts {
            self.buy_up_chain(s, short, b, &mut paid[short.market]);
        }
        for (market, paid) in paid.into_iter().enumerate() {
            if self.due(s, market) {
                self.step_market(s, market, b, paid);
            }
        }
    }

    /// Pass one: the market's households consume (or take what is pending) and are served from the
    /// own cells; what the cells could not deliver is noted in `shorts`.
    fn serve_own(
        &self,
        s: &Scratch<'_>,
        market: usize,
        b: &mut Books,
        paid: &mut Paid,
        shorts: &mut Vec<Short>,
    ) {
        let start = b.markets.market_cell_start[market] as usize;
        let end = start + b.markets.market_cell_count[market] as usize;
        let inline = self.inline_level_mask & (1 << usize::from(s.level[market])) != 0;
        let mut tally = Tally::default();
        for c in start..end {
            let pending = if inline {
                let value_mul = s.value_mul(market, c, b.markets);
                let consumed = s.consume_cell(market, c, value_mul, b, &mut tally);
                MarketStore::clamp_to_non_negative_int(consumed)
            } else {
                std::mem::take(&mut b.cash.pending_units[c])
            };
            if pending <= 0 {
                continue;
            }
            let own = delivered_units(b.markets, c, pending);
            let value = own.wrapping_mul(i64::from(b.markets.price[c]));
            paid.own += value;
            if own > 0 {
                b.cash.consumption_sales.push(ConsumptionSale {
                    buyer: market as i32,
                    market: market as i32,
                    good: b.markets.cell_good[c],
                    quantity: own,
                    value,
                });
            }
            let units = i64::from(pending) - own;
            if units > 0 {
                shorts.push(Short {
                    market,
                    cell: c,
                    units,
                });
            }
        }
        b.necessity_wanted[market] += tally.wanted;
        b.necessity_met[market] += tally.met;
        if inline {
            b.cash.desired[market] = tally.desired;
            b.cash.desired_necessity[market] = tally.desired_necessity;
        }
    }

    /// Pass two: buys what the own cell could not deliver from the markets above, nearest first,
    /// each as far as it holds and as far as the households can still pay at its price. Demand is
    /// booked on the market that sells, and the own cell loses the demand for those units.
    fn buy_up_chain(&self, s: &Scratch<'_>, short: &Short, b: &mut Books, paid: &mut Paid) {
        let good = b.markets.cell_good[short.cell];
        let mut bought = 0i64;
        for &a in s.ancestors(short.market) {
            if bought == short.units {
                break;
            }
            // A reach sale must settle before producers or merchants can take its paid stock.
            // So a slow-tier ancestor (region, nation, continent) is reached only on its own
            // repricing turns: about half (region) or a quarter (nation, continent) of the reach
            // a city gets, and a due turn buys only that turn's shortfall, with no catch-up.
            if !self.due(s, a as usize) {
                continue;
            }
            let m = &mut *b.markets;
            let Some(cell) = m.try_find_cell(a as usize, good) else {
                continue;
            };
            let available = (i64::from(m.supply[cell]) + i64::from(m.stock[cell])
                - i64::from(m.demand[cell]))
            .max(0);
            let room = (b.cash.cash[short.market].max(0) - paid.own - paid.reach).max(0);
            let price = i64::from(m.price[cell]).max(1);
            let take = (short.units - bought).min(available).min(room / price);
            if take == 0 {
                continue;
            }
            m.demand[cell] =
                MarketStore::clamp_to_non_negative_int(i64::from(m.demand[cell]) + take);
            bought += take;
            let pay = take * price;
            paid.reach += pay;
            b.cash.reach_in[a as usize] += pay;
            b.cash.consumption_sales.push(ConsumptionSale {
                buyer: short.market as i32,
                market: a,
                good,
                quantity: take,
                value: pay,
            });
        }
        let m = &mut *b.markets;
        m.demand[short.cell] =
            MarketStore::clamp_to_non_negative_int(i64::from(m.demand[short.cell]) - bought);
    }

    /// Pass three: the households pay (never more than they hold; the markets above were paid
    /// first) and every cell of the market takes its price step.
    fn step_market(&self, s: &Scratch<'_>, market: usize, b: &mut Books, paid: Paid) {
        let level = usize::from(s.level[market]);
        let start = b.markets.market_cell_start[market] as usize;
        let end = start + b.markets.market_cell_count[market] as usize;
        for c in start..end {
            self.step_cell(s, market, c, level, b);
        }
        let cash = b.cash.cash[market];
        let own = paid.own.min((cash.max(0) - paid.reach).max(0));
        let spent = own + paid.reach;
        b.cash.reserve_for_consumption(market, spent, paid.reach);
    }

    fn step_cell(&self, s: &Scratch<'_>, market: usize, c: usize, level: usize, b: &mut Books) {
        let value_mul = s.value_mul(market, c, b.markets);
        let m = &mut *b.markets;
        // What leaves the cell in this step is `min(demand, supply + stock)`; consigned units go first.
        let available = i64::from(m.supply[c]) + i64::from(m.stock[c]);
        m.sell_out(c, i64::from(m.demand[c]).min(available), self.params.spread);
        m.cleared_demand[c] = m.demand[c];
        m.weekly_demand[c] = m.demand[c] / self.level_elapsed[level].max(1);
        let mut cell = PriceCell {
            price: m.price[c],
            prev_price: m.prev_price[c],
            stock: m.stock[c],
            supply: m.supply[c],
            demand: m.demand[c],
        };
        let base_price = m.good_base_price[m.cell_good[c] as usize];
        step(
            &self.params,
            base_price,
            value_mul,
            self.level_elapsed[level],
            &mut cell,
            m.input_bid[c],
        );
        m.input_bid[c] = 0;
        m.price[c] = cell.price;
        m.prev_price[c] = cell.prev_price;
        m.stock[c] = cell.stock;
        m.supply[c] = cell.supply;
        m.demand[c] = cell.demand;
        if self.params.decay_permille > 0 && m.good_raw[m.cell_good[c] as usize] == 1 {
            let loss = decay_loss(
                i64::from(m.stock[c]),
                i64::from(m.weekly_demand[c]),
                i64::from(self.params.decay_cover_weeks),
                i64::from(self.params.decay_permille),
                i64::from(self.level_elapsed[level]),
            );
            let stock = m.stock[c];
            let consigned = m.spoil(c, loss);
            let quantity = i64::from(stock) - i64::from(m.stock[c]);
            if quantity > 0 {
                b.cash.spoilage.push(crate::stats::losses::Spoilage {
                    market,
                    cell: c,
                    quantity,
                    consigned,
                    remaining_consigned: m.consigned[c],
                });
            }
        }
        // Units that left through paths that never took demand cannot stay consigned.
        m.consigned[c] = m.consigned[c].min(i64::from(cell.stock));
    }
}
