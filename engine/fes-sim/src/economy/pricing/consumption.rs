//! Household consumption per market cell, shared by the repricing pass of markets that reprice
//! every turn and by C# `ConsumptionJob` for the others (ported as a plain loop over markets in
//! order).
use super::demand::{cell_base, weekly_memo, CurveMemo, DemandParams};
use super::foreign::{MarketExchange, SupplyDraft};
use super::luxury::LuxuryWeights;
use crate::economy::markets::{CellTitles, MODIFIER_TARGETS};
use crate::economy::treasure::metal_content;
use crate::economy::{HouseholdCash, MarketStore};
use crate::probe::Counter;
use fes_core::Fx;

/// C# `ModifierTarget.Value` and `ModifierTarget.Demand`.
const TARGET_VALUE: usize = 2;
const TARGET_DEMAND: usize = 1;

/// Per-turn numbers the pricing jobs read (C# `PricingSystem` scratch arrays and job constants).
pub struct Scratch<'a> {
    pub demand: DemandParams,
    pub category_count: usize,
    pub specialty_anchor_mul_raw: i64,
    pub turn: i32,
    pub need_memory_weeks: i32,
    /// Per node: level.
    pub level: &'a [u8],
    /// Per node: currency price index of its continent (raw Q16).
    pub anchor_mul: Vec<i64>,
    pub necessity_weight: Vec<i64>,
    pub luxury_weight: Vec<LuxuryWeights>,
    pub budget: Vec<i64>,
    pub luxury_budget: Vec<i64>,
    /// Per good: how far it is bought like a luxury (raw Q16).
    pub good_luxury_share: Vec<i64>,
    /// Per good: whether it shows.
    pub good_shows: Vec<bool>,
    /// Per level demand weight (raw Q16).
    pub level_weight: Vec<i64>,
    /// `MarketFlows::multipliers`.
    pub modifier_mul: &'a [i64],
    /// Per node: the ancestor markets within road reach, nearest first, as
    /// `reach_market[reach_start[n]..reach_start[n + 1]]` (economy-flow 13.1).
    pub reach_start: Vec<u32>,
    pub reach_market: Vec<i32>,
    /// Per cell surveyed (`survey_wishes`): `(start, len)` of its good's cells in the markets of
    /// `ancestors`, in `reach_cells`; `None` where it was not.
    pub reach_span: Vec<Option<(u32, u32)>>,
    /// `(market, cell)` of a surveyed cell's good in each market above it that has the good, in
    /// the order of `ancestors`.
    pub reach_cells: Vec<(u32, u32)>,
    /// Per cell: its households' weekly wish, worked out before the pass changes anything
    /// (`survey_wishes`); empty or `None` where it was not.
    pub wishes: Vec<Option<super::demand::WeeklyWish>>,
    /// The food groups' cells, settled before the pass changes anything.
    pub groups: super::fresh::FreshGroups,
    /// Per cell of a kept seasonal good; empty where no price is stepped.
    pub kept: Vec<Option<crate::seasons::offer::KeptShelf>>,
    pub min_offer_weeks: i32,
}

/// The mutable state a pricing job works on.
pub struct Books<'a> {
    pub(super) fx: MarketExchange<'a>,
    pub markets: &'a mut MarketStore,
    pub cash: &'a mut HouseholdCash,
    pub necessity_wanted: &'a mut [i64],
    pub necessity_met: &'a mut [i64],
    /// `WeekDemand::unmet`: per cell, the wish no shelf in reach filled.
    pub unmet: &'a mut [i64],
    /// `prepare`d with `Scratch::demand` before the first cell.
    pub curve: &'a mut CurveMemo,
}

/// The cells of a cell's good in the markets above its own (`Scratch::reach_cells`).
pub(super) enum ReachCells<'s> {
    Kept(&'s [(u32, u32)]),
    Found(Vec<(u32, u32)>),
}

impl ReachCells<'_> {
    pub(super) fn as_slice(&self) -> &[(u32, u32)] {
        match self {
            Self::Kept(kept) => kept,
            Self::Found(found) => found,
        }
    }
}

/// Reach cells whose home-currency offer one served cell keeps.
const REACH_KEPT: usize = 8;

/// The home-currency offer of each of a served cell's reach cells (`reach_cells`), read once
/// for all of its `reach_offer`s: between them nothing changes a shelf.
#[derive(Default)]
pub(super) struct ReachOffers([Option<i64>; REACH_KEPT]);

impl ReachOffers {
    fn offer(&mut self, fx: &MarketExchange<'_>, at: usize, read: impl FnOnce() -> i64) -> i64 {
        let Some(slot) = self.0.get_mut(at) else {
            return read();
        };
        if let Some(kept) = *slot {
            fx.world.probe().count(Counter::PricingReachOffersKept, 1);
            #[cfg(feature = "testing")]
            assert_eq!(
                kept,
                crate::probe::WorkerSink::record(read).0,
                "kept reach offer differs from the shelf"
            );
            return kept;
        }
        *slot.insert(read())
    }
}

/// One cell's consumption, as the market tallies it.
#[derive(Default)]
pub struct Tally {
    pub wanted: i64,
    pub met: i64,
    pub desired: i64,
    pub desired_necessity: i64,
    pub necessity_at_base: i64,
}

impl Tally {
    /// So many necessities of a cell are wanted, and so many are eaten already.
    fn note_need(&mut self, m: &MarketStore, cell: usize, wanted: i64, eaten: i64) {
        let base = m.good_base_price[m.cell_good[cell] as usize];
        self.wanted += wanted;
        self.met += eaten;
        self.necessity_at_base += wanted * i64::from(base);
    }

    pub(super) fn note_wish(&self, cash: &mut HouseholdCash, market: usize) {
        cash.desired[market] = self.desired;
        cash.desired_necessity[market] = self.desired_necessity;
        cash.necessity_at_base[market] = self.necessity_at_base;
    }
}

/// Takes the buyer's own free lots off the cell's shelf, up to `units`; returns the units taken.
/// Without own free lots the withdrawal takes nothing and changes nothing.
/// Treasure stays on the shelf: its stock falls only by sale (4m W3, W6).
fn withdraw_own_lots(
    fx: &MarketExchange<'_>,
    m: &mut MarketStore,
    c: usize,
    buyer: crate::stats::Account,
    units: i64,
    titles: CellTitles,
) -> i64 {
    if titles.own > 0 && metal_content(fx.world, m.cell_good[c]).is_some() {
        return 0;
    }
    if titles.owned > 0 && titles.own > 0 {
        let probe = fx.world.probe();
        probe.count_with(Counter::PricingWithdrawLots, || {
            m.titled_lot_count(c) as u64
        });
        return i64::from(m.withdraw_owned(
            c,
            buyer,
            MarketStore::clamp_to_non_negative_int(units),
        ));
    }
    if titles.owned > 0 {
        let probe = fx.world.probe();
        probe.count(Counter::PricingWithdrawSkipped, 1);
    }
    #[cfg(feature = "testing")]
    assert!(
        titles.owned <= 0 || m.owned_by(c, buyer) <= 0,
        "a skipped withdrawal would have taken units"
    );
    0
}

impl Scratch<'_> {
    fn domestic_offer(
        fx: &MarketExchange<'_>,
        m: &MarketStore,
        cell: usize,
        buyer: crate::stats::Account,
    ) -> i64 {
        let probe = fx.world.probe();
        probe.count(Counter::PricingOfferCalls, 1);
        if fx.titles(m, cell).agency {
            return fx
                .shelf(m, cell, buyer)
                .filter(|lot| {
                    fx.pair(m.market_for_cell(cell), lot.owner)
                        .is_some_and(|(from, to)| from == to)
                })
                .map(|lot| i64::from(lot.units))
                .sum();
        }
        fx.domestic_offer(m, cell, buyer)
    }

    fn modifier_base(&self, market: usize, good: usize, markets: &MarketStore) -> usize {
        (market * self.category_count + markets.good_category[good] as usize) * MODIFIER_TARGETS
    }

    /// The cell's anchor multiplier: value modifier, price index and specialty.
    pub fn value_mul(&self, market: usize, c: usize, markets: &MarketStore) -> i64 {
        let good = markets.cell_good[c] as usize;
        let k = self.modifier_base(market, good, markets);
        let mut value_mul = Fx::round_shift(
            self.modifier_mul[k + TARGET_VALUE].wrapping_mul(self.anchor_mul[market]),
        );
        if markets.cell_specialty[c] != 0 {
            value_mul = Fx::round_shift(value_mul.wrapping_mul(self.specialty_anchor_mul_raw));
        }
        value_mul
    }

    /// The markets above `market` within road reach, nearest first.
    pub fn ancestors(&self, market: usize) -> &[i32] {
        match (
            self.reach_start.get(market),
            self.reach_start.get(market + 1),
        ) {
            (Some(&from), Some(&to)) => &self.reach_market[from as usize..to as usize],
            _ => &[],
        }
    }

    /// The good's cells in the markets of `ancestors(market)` that have it, as `(market, cell)`
    /// in that order, searched one market at a time.
    pub(super) fn find_reach(&self, m: &MarketStore, market: usize, good: i32) -> Vec<(u32, u32)> {
        self.ancestors(market)
            .iter()
            .filter_map(|&a| {
                m.try_find_cell(a as usize, good)
                    .map(|cell| (a as u32, cell as u32))
            })
            .collect()
    }

    /// `find_reach` of `cell`'s good, kept by the wish survey where it ran.
    pub(super) fn reach_cells(
        &self,
        m: &MarketStore,
        market: usize,
        cell: usize,
    ) -> ReachCells<'_> {
        let good = m.cell_good[cell];
        match self.reach_span.get(cell).copied().flatten() {
            Some((from, len)) => {
                let kept = &self.reach_cells[from as usize..(from + len) as usize];
                #[cfg(feature = "testing")]
                assert_eq!(
                    kept,
                    self.find_reach(m, market, good).as_slice(),
                    "surveyed reach cells differ from the search"
                );
                ReachCells::Kept(kept)
            }
            None => ReachCells::Found(self.find_reach(m, market, good)),
        }
    }

    /// What the markets above `market` could deliver of `want` units of the good of `own` (the
    /// market's cell) now, nearest first, each as far as it holds: `(units, value at those
    /// markets' prices)`.
    fn reach_offer(
        &self,
        fx: &MarketExchange<'_>,
        m: &MarketStore,
        (market, own): (usize, usize),
        want: i64,
        supply: Option<SupplyDraft>,
        kept: &mut ReachOffers,
    ) -> (i64, i64) {
        let (mut units, mut value) = (0i64, 0i64);
        fx.world.probe().count(Counter::PricingOfferReachCalls, 1);
        let buyer =
            crate::stats::Account::Households(fx.world.household_account_node(market as i32));
        let mut supply = supply.or_else(|| fx.has_foreign().then(SupplyDraft::default));
        for (at, &(_, cell)) in self
            .reach_cells(m, market, own)
            .as_slice()
            .iter()
            .enumerate()
        {
            if units == want {
                break;
            }
            let cell = cell as usize;
            let take = if let Some(supply) = &mut supply {
                fx.quote_stock(
                    m,
                    cell,
                    buyer,
                    MarketStore::clamp_to_non_negative_int(want - units),
                    supply,
                )
            } else {
                kept.offer(fx, at, || Self::domestic_offer(fx, m, cell, buyer))
                    .min(want - units)
            };
            units += take;
            value += take.wrapping_mul(i64::from(m.price[cell]));
        }
        (units, value)
    }

    /// The cell's wish: its group's portion, or its own demand.
    pub(super) fn wish(
        &self,
        market: usize,
        c: usize,
        price: i32,
        value_mul: i64,
        m: &MarketStore,
        curve: &mut CurveMemo,
    ) -> super::demand::WeeklyWish {
        self.groups
            .wish(c, &self.demand, Some(curve), price)
            .unwrap_or_else(|| {
                let good = m.cell_good[c] as usize;
                self.own_wish(market, good, price, value_mul, m, curve)
            })
    }

    /// Demand of a good on its own, whatever group it is in.
    pub(crate) fn own_wish(
        &self,
        market: usize,
        good: usize,
        price: i32,
        value_mul: i64,
        m: &MarketStore,
        curve: &mut CurveMemo,
    ) -> super::demand::WeeklyWish {
        let k = self.modifier_base(market, good, m);
        let level = usize::from(self.level[market]);
        let (weekly_base, anchor) = cell_base(
            m.good_base_demand[good],
            m.good_base_price[good],
            self.level_weight[level],
            self.modifier_mul[k + TARGET_DEMAND],
            value_mul,
        );
        weekly_memo(
            &self.demand,
            curve,
            weekly_base,
            price,
            anchor,
            self.good_luxury_share[good],
            self.necessity_weight[market],
            self.luxury_weight[market].of(self.good_shows[good]),
        )
    }

    /// Accumulate market wishes; only goods already eaten are fulfilled here. `value_mul` is
    /// the cell's anchor multiplier, `value_mul(market, c)` when `None` (read only if the cell's
    /// wish was not surveyed). Nobody wishes for what is not in trade.
    pub fn consume_cell(
        &self,
        market: usize,
        c: usize,
        value_mul: Option<i64>,
        b: &mut Books,
        tally: &mut Tally,
    ) {
        let m = &mut *b.markets;
        if m.rests(c) {
            return;
        }
        let cash = &mut *b.cash;
        let price = m.price[c];
        let value_mul = |m: &MarketStore| value_mul.unwrap_or_else(|| self.value_mul(market, c, m));
        let wish = match self.wishes.get(c).copied().flatten() {
            Some(wish) => {
                #[cfg(feature = "testing")]
                assert_eq!(
                    wish,
                    self.wish(market, c, price, value_mul(m), m, b.curve),
                    "surveyed wish differs from the cell's"
                );
                wish
            }
            None => self.wish(market, c, price, value_mul(m), m, b.curve),
        };
        // A group's wish is net of home produce; any other cell's is not.
        let (home, wish) = match self.groups.portion(c) {
            Some(part) => (part.home, wish.with_home(part.home)),
            None => (i64::from(cash.home_grown[c]).min(wish.met), wish),
        };
        cash.home_grown[c] -= home as i32;
        let household = b.fx.world.household_account_node(market as i32);
        let buyer = crate::stats::Account::Households(household);
        let titles = b.fx.titles(m, c);
        let withdrawn = withdraw_own_lots(&b.fx, m, c, buyer, wish.units - home, titles);
        if withdrawn > 0 {
            // Only the buyer's own lots left the shelf.
            b.fx.own_withdrawn(m, c, household);
        }
        let eaten = (home + withdrawn).min(wish.met);
        let to_buy = wish.met - eaten;
        let luxuries = wish.units - home - withdrawn - to_buy;
        let mut own_supply = b.fx.has_foreign().then(SupplyDraft::default);
        let available = if let Some(supply) = &mut own_supply {
            b.fx.quote_stock(m, c, buyer, i32::MAX, supply)
        } else {
            Self::domestic_offer(&b.fx, m, c, buyer)
        };
        let p = i64::from(price);
        let own_all = available.min(to_buy + luxuries);
        let own_necessity = available.min(to_buy);
        tally.desired += own_all.wrapping_mul(p);
        tally.desired_necessity += own_necessity.wrapping_mul(p);
        // What the own cell cannot deliver, the markets above it may (economy-flow 13.1).
        let mut reach = ReachOffers::default();
        if own_all < to_buy + luxuries {
            let want = to_buy + luxuries - own_all;
            tally.desired += self
                .reach_offer(&b.fx, m, (market, c), want, None, &mut reach)
                .1;
        }
        if own_necessity < to_buy {
            // The allowance quotes one basket of this good over own and ancestor shelves.
            let want = to_buy - own_necessity;
            tally.desired_necessity += self
                .reach_offer(&b.fx, m, (market, c), want, own_supply, &mut reach)
                .1;
        }
        let cell_met = Fx::round_shift(to_buy.wrapping_mul(self.budget[market]));
        let consumed =
            cell_met + Fx::round_shift(luxuries.wrapping_mul(self.luxury_budget[market]));
        if available + home + withdrawn > 0
            || (wish.units > 0
                && self
                    .reach_offer(&b.fx, m, (market, c), 1, None, &mut reach)
                    .0
                    > 0)
        {
            cash.last_offered[c] = self.turn;
        }
        if cash.last_offered[c] >= self.turn - self.need_memory_weeks {
            tally.note_need(m, c, wish.wanted, eaten);
            cash.pending_necessity[c] = MarketStore::clamp_to_non_negative_int(
                i64::from(cash.pending_necessity[c]) + cell_met,
            );
        }
        m.demand[c] = MarketStore::clamp_to_non_negative_int(i64::from(m.demand[c]) + consumed);
        cash.pending_units[c] =
            MarketStore::clamp_to_non_negative_int(i64::from(cash.pending_units[c]) + consumed);
    }

    /// C# `ConsumptionJob`: consumption for markets of the levels in `level_mask`, paid for when
    /// the market reprices.
    pub fn consume(&self, level_mask: i32, b: &mut Books) {
        for market in 0..b.markets.market_count() {
            let level = i32::from(self.level[market]);
            if level_mask & (1 << level) == 0 {
                continue;
            }
            let start = b.markets.market_cell_start[market] as usize;
            let end = start + b.markets.market_cell_count[market] as usize;
            let mut tally = Tally::default();
            for c in start..end {
                self.consume_cell(market, c, None, b, &mut tally);
            }
            b.necessity_wanted[market] += tally.wanted;
            b.necessity_met[market] += tally.met;
            tally.note_wish(b.cash, market);
        }
    }
}
