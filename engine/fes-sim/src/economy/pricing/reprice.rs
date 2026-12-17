//! The price step of one market cell (C# `PriceParams`, `PriceCell`, `PriceKernel`) and C#
//! `PriceUpdateJob`, ported as a plain loop over markets in order.
use super::consumption::{Books, Scratch, Tally};
use super::decay::decay_loss;
use super::foreign::SupplyDraft;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::MarketStore;
use crate::probe::Counter;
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

    cell.prev_price = cell.price;
    cell.price = next as i32;
    cell.supply = 0;
    cell.demand = 0;
}

/// One served cell in this many is timed (`pricing/serve_own/cell_sampled/*`).
const CELL_SAMPLE_EVERY: u64 = 16;

/// Reserve only whole units covered by the buyer's remaining coins. The pricing pass holds
/// exclusive access to both books until settlement.
fn buy(b: &mut Books<'_>, buyer_node: usize, market: usize, cell: usize, want: i64) -> i64 {
    use crate::stats::Account;

    let payer = b.fx.world.household_account_node(buyer_node as i32);
    let buyer = Account::Households(payer);
    let price = i64::from(b.markets.price[cell]);
    if price <= 0 {
        return 0;
    }
    let funded = want.min(b.cash.cash[payer as usize].max(0) / price);
    if funded == 0 {
        return 0;
    }
    let mut fills =
        b.fx.open_purchase(b.markets, market as i32, cell, buyer, funded);
    let mut taken = 0;
    while let Some(lot) = b.fx.next_fill(b.markets, market as i32, &mut fills) {
        let units = i64::from(lot.units).min(funded - taken);
        if units == 0 {
            break;
        }
        let Some((from, to)) = b.fx.pair(market as i32, lot.owner) else {
            continue;
        };
        let exchange = (from != to).then_some((from, to));
        let units = exchange.map_or(units, |pair| {
            b.fx.reserve_fill(b.cash, buyer, lot.owner, pair, price, units)
        });
        if units == 0 {
            continue;
        }
        let probe = b.fx.world.probe();
        probe.count_with(Counter::PricingFillShelfLots, || {
            b.markets.titled_lot_count(cell) as u64
        });
        let lot = b.markets.clip_fill(cell, lot, units as i32);
        assert!(b.markets.consume_owned(cell, &[lot]));
        b.fx.shelf_changed(cell);
        let value = units * price;
        b.cash.consumption_sales.push(ConsumptionSale {
            agency: lot.agency,
            basis: lot.basis,
            basis_currency: lot.basis_currency,
            buyer: buyer_node as i32,
            seller: lot.owner,
            market: market as i32,
            good: b.markets.cell_good[cell],
            quantity: units,
            value,
            exchange,
        });
        let reach = if buyer_node == market { 0 } else { value };
        b.cash.reach_in[market] += reach;
        b.cash.reserve_for_consumption(payer as usize, value, reach);
        taken += units;
    }
    #[cfg(feature = "testing")]
    b.fx.close_purchase(b.markets, market as i32, fills);
    taken
}

/// Units one cell's households wished and its own cell could not deliver.
struct Short {
    necessities: i64,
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
        let mut shorts = Vec::new();
        let mark = b.fx.world.probe().timer();
        for market in 0..count {
            if self.due(s, market) {
                self.serve_own(s, market, b, &mut shorts);
            }
        }
        b.fx.world.probe().stop("pricing/serve_own", mark);
        let mark = b.fx.world.probe().timer();
        for short in &shorts {
            self.buy_up_chain(s, short, b);
        }
        b.fx.world.probe().stop("pricing/buy_up_chain", mark);
        let mark = b.fx.world.probe().timer();
        let mut supply = SupplyDraft::default();
        for market in 0..count {
            if self.due(s, market) {
                self.step_market(s, market, b, &mut supply);
            }
        }
        b.fx.world.probe().stop("pricing/step_market", mark);
    }

    /// Pass one: the market's households consume (or take what is pending) and are served from the
    /// own cells; what the cells could not deliver is noted in `shorts`.
    fn serve_own(&self, s: &Scratch<'_>, market: usize, b: &mut Books, shorts: &mut Vec<Short>) {
        let start = b.markets.market_cell_start[market] as usize;
        let end = start + b.markets.market_cell_count[market] as usize;
        let inline = self.inline_level_mask & (1 << usize::from(s.level[market])) != 0;
        let mut tally = Tally::default();
        for c in start..end {
            b.markets.cleared_demand[c] = 0;
            let probe = b.fx.world.probe();
            let timed = probe.sample(Counter::PricingServedCells, CELL_SAMPLE_EVERY);
            let mark = timed.then(|| probe.timer());
            if inline {
                let value_mul = s.value_mul(market, c, b.markets);
                s.consume_cell(market, c, value_mul, b, &mut tally);
            }
            if let Some(mark) = mark {
                let probe = b.fx.world.probe();
                probe.stop("pricing/serve_own/cell_sampled/consume", mark);
            }
            let pending = std::mem::take(&mut b.cash.pending_units[c]);
            let necessities = i64::from(std::mem::take(&mut b.cash.pending_necessity[c]));
            if pending <= 0 {
                continue;
            }
            b.markets.demand[c] = b.markets.demand[c].saturating_sub(pending).max(0);
            let mark = timed.then(|| b.fx.world.probe().timer());
            let own = buy(b, market, market, c, i64::from(pending));
            if let Some(mark) = mark {
                let probe = b.fx.world.probe();
                probe.stop("pricing/serve_own/cell_sampled/buy", mark);
            }
            let own_met = own.min(necessities);
            tally.met += own_met;
            let units = i64::from(pending) - own;
            if units > 0 {
                shorts.push(Short {
                    necessities: necessities - own_met,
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
    fn buy_up_chain(&self, s: &Scratch<'_>, short: &Short, b: &mut Books) {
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
            bought += buy(b, short.market, a as usize, cell, short.units - bought);
        }
        b.necessity_met[short.market] += bought.min(short.necessities);
        // Unfilled wishes influence the price but cannot remove goods from either inventory.
        b.markets.cleared_demand[short.cell] = (short.units - bought) as i32;
    }

    /// Price the observed supply and demand after reserving the actual purchases.
    fn step_market(&self, s: &Scratch<'_>, market: usize, b: &mut Books, supply: &mut SupplyDraft) {
        let level = usize::from(s.level[market]);
        let start = b.markets.market_cell_start[market] as usize;
        let end = start + b.markets.market_cell_count[market] as usize;
        for c in start..end {
            self.step_cell(s, market, c, level, b, supply);
        }
    }

    fn step_cell(
        &self,
        s: &Scratch<'_>,
        market: usize,
        c: usize,
        level: usize,
        b: &mut Books,
        supply: &mut SupplyDraft,
    ) {
        let value_mul = s.value_mul(market, c, b.markets);
        b.fx.world.probe().count(Counter::PricingStepCells, 1);
        let m = &mut *b.markets;
        let sold = i64::from(std::mem::take(&mut m.sold_owned[c]));
        let available = if b.fx.has_foreign() || m.has_agency_stock(c) {
            b.fx.quote_stock(m, c, crate::stats::Account::Genesis, i32::MAX, supply)
        } else {
            i64::from(m.owned_units(c))
        };
        let offered = available + sold;
        let deposits = i64::from(std::mem::take(&mut m.deposited_owned[c])).min(offered);
        m.cleared_demand[c] = MarketStore::clamp_to_non_negative_int(
            i64::from(m.cleared_demand[c]) + i64::from(m.demand[c]) + sold,
        );
        m.weekly_demand[c] = m.cleared_demand[c] / self.level_elapsed[level].max(1);
        let mut cell = PriceCell {
            price: m.price[c],
            prev_price: m.prev_price[c],
            stock: MarketStore::clamp_to_non_negative_int(offered - deposits),
            supply: MarketStore::clamp_to_non_negative_int(deposits),
            demand: m.cleared_demand[c],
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
        m.demand[c] = cell.demand;
        if self.params.decay_permille <= 0 || m.good_raw[m.cell_good[c] as usize] != 1 {
            return;
        }
        let loss = decay_loss(
            i64::from(m.lots.physical_units(c)),
            i64::from(m.weekly_demand[c]),
            i64::from(self.params.decay_cover_weeks),
            i64::from(self.params.decay_permille),
            i64::from(self.level_elapsed[level]),
        );
        if loss <= 0 {
            return;
        }
        let probe = b.fx.world.probe();
        probe.count(Counter::PricingSpoilCells, 1);
        probe.count_with(Counter::PricingSpoilLots, || m.titled_lot_count(c) as u64);
        let (_, lots) = m.spoil_with_owners(c, loss);
        b.fx.shelf_changed(c);
        let held = m.owned_by(
            c,
            crate::stats::Account::Households(b.fx.world.household_account_node(market as i32)),
        );
        b.cash.spoilage.push(crate::stats::losses::MarketSpoilage {
            market,
            cell: c,
            remaining_consigned: i64::from(held),
            lots,
        });
    }
}

#[cfg(test)]
#[path = "reprice/market_tests.rs"]
mod tests;
