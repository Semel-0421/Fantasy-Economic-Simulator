//! Bids for goods a market lacks (C# `MerchantJobTrips.cs`: `AddBid`, `BidForWhatIsMissing`,
//! `MostPaidNearby`, `PrepareBidBounds`, `WeighBid`; DEC-095, DEC-096).
use super::job::{u, DetailedJob};
use super::job_beyond::NodeValues;
use super::job_coins::GroupReach;
use super::job_search::{CellOffer, TripSearch};
use crate::economy::MarketStore;
use crate::probe::Counter;
use fes_core::{Fx, QualityGrade};

/// The best bid found so far (C# `BestBid`).
struct BestBid {
    cell: i32,
    profit: i64,
    units: i64,
}

/// `WeighUnit`'s test with no tolls or carriage, which only lower a margin.
fn could_show_margin(sell: i64, buy: i64, min_margin_raw: i64) -> bool {
    sell > buy && (sell - buy) << Fx::FRACTION_BITS >= min_margin_raw * buy
}

/// As many units as could be paid for, each at that margin, with no fee.
fn could_beat_bid(sell: i64, buy: i64, fit: i64, budget: i64, beat: i64) -> bool {
    let units = fit.min(budget / buy.max(1));
    units > 0 && units * (sell - buy) > beat
}

fn goods(base_good_count: i32) -> usize {
    u(base_good_count) * QualityGrade::COUNT
}

impl DetailedJob<'_> {
    pub(super) fn add_bid(&mut self, cell: i32, units: i64) {
        let bid = i64::from(self.s.input_bid[u(cell)]) + units;
        self.s.input_bid[u(cell)] = MarketStore::clamp_to_non_negative_int(bid);
    }

    /// The most paid for goods near the search node, or no bound when coins are not judged.
    fn most_paid_for_bid(&self, memo: &mut NodeValues, a: usize, search: &TripSearch) -> i64 {
        let node = search.node;
        if self.r.judge_coin_units <= 0 {
            return i64::MAX;
        }
        let paid = self.most_paid_nearby(memo, a, node, -1, &search.reach, self.r.judge_hops);
        #[cfg(feature = "testing")]
        assert_eq!(
            paid,
            self.most_paid_nearby_unmemoized(a, node, -1, &search.reach, self.r.judge_hops),
            "most paid near node {node} for group {a}"
        );
        paid
    }

    /// A group says what it would carry if the market had it, when that beats what it found.
    /// Called right after the group's trip search, whose route permissions (`may_go`, which reads
    /// only the group, its reach and the map) the node memo still holds for this search.
    pub(super) fn bid_for_what_is_missing(&mut self, a: usize, beat: i64, search: &TripSearch) {
        let mut bid = BestBid {
            cell: -1,
            profit: beat,
            units: 0,
        };
        let node = search.node;
        let continents = self.r.continent_count;
        let home = self.p.continent[u(self.g.home[a])];
        let bound_row =
            u(self.p.continent[u(node)] * continents + home) * goods(self.r.base_good_count);
        debug_assert!(
            self.x
                .node_values
                .sized_for_routes(self.p.route_index.len()),
            "bid search without begin_search for group {a}"
        );
        let mut memo = std::mem::take(&mut self.x.node_values);
        self.p.probe.count(Counter::MerchantBidRoutesKept, 1);
        let paid = self.most_paid_for_bid(&mut memo, a, search);
        let start = self.p.cell_start[u(node)];
        // The trip search just weighed the node's stocked cells for this group, in cell order,
        // and no lot changed since: their stock is reused.
        let stocked = u(self.x.stocked_start[u(node)]);
        let (mut next, mut reused) = (0usize, 0u64);
        for cell in start..start + self.p.cell_count[u(node)] {
            let stock = if next < self.x.search_stock.len()
                && self.x.stocked_cells[stocked + next] == cell
            {
                next += 1;
                reused += 1;
                let stock = self.x.search_stock[next - 1];
                #[cfg(feature = "testing")]
                assert_eq!(
                    stock,
                    self.available_to(a, cell),
                    "stock of cell {cell} for group {a}"
                );
                stock
            } else {
                self.available_to(a, cell)
            };
            if stock > 0 {
                continue;
            }
            let good = self.p.cell_good[u(cell)];
            let buy = self.spend(a, node, i64::from(self.p.price[u(cell)]));
            let sell = self.x.bid_bound[bound_row + u(good)].min(paid);
            if !could_show_margin(sell, buy, search.min_margin_raw) {
                continue;
            }
            let fit = self.fit(good, search.room_weight, search.room_size);
            if fit > 0 && could_beat_bid(sell, buy, fit, search.budget, bid.profit) {
                let offer = CellOffer {
                    cell,
                    good,
                    buy,
                    fit,
                    cap: fit,
                };
                memo.begin(self.p.continent.len());
                self.weigh_bid(a, &offer, search, &mut bid, &mut memo);
            }
        }
        debug_assert_eq!(
            next,
            self.x.search_stock.len(),
            "stocked cells of node {node}"
        );
        self.p.probe.count(Counter::MerchantBidStockReused, reused);
        memo.flush(self.p.probe);
        self.x.node_values = memo;
        if bid.cell >= 0 {
            self.add_bid(bid.cell, bid.units);
        }
    }

    /// No trader pays more for a unit than a fair lot of it fits the purse, so this bounds a
    /// group's sales at this moment, whatever the good. Route permissions come from `memo`,
    /// which holds this group's search.
    fn most_paid_nearby(
        &self,
        memo: &mut NodeValues,
        a: usize,
        at: i32,
        from: i32,
        reach: &GroupReach,
        hops: i32,
    ) -> i64 {
        let mut best = 0i64;
        for (k, _, next) in self.onward_routes(at, from) {
            if !self.may_go_slot(memo, a, k, at, reach) {
                continue;
            }
            let held = self.trader_cash(next);
            let price = (held / i64::from(self.r.judge_coin_units)).min(self.x.bid_top_price);
            best = best.max(self.earn(a, next, price));
            best = best.max(self.consign_top_at(a, next));
            if hops > 1 {
                best = best.max(self.most_paid_nearby(memo, a, next, at, reach, hops - 1));
            }
        }
        best
    }

    /// `most_paid_nearby` as it was, for the testing builds' check.
    #[cfg(feature = "testing")]
    fn most_paid_nearby_unmemoized(
        &self,
        a: usize,
        at: i32,
        from: i32,
        reach: &GroupReach,
        hops: i32,
    ) -> i64 {
        let mut best = 0i64;
        for (_, _, next) in self.onward_routes(at, from) {
            if !self.may_go(a, at, next, reach) {
                continue;
            }
            let held = self.trader_cash(next);
            let price = (held / i64::from(self.r.judge_coin_units)).min(self.x.bid_top_price);
            best = best.max(self.earn(a, next, price));
            best = best.max(self.consign_top_at(a, next));
            if hops > 1 {
                best = best.max(self.most_paid_nearby_unmemoized(a, next, at, reach, hops - 1));
            }
        }
        best
    }

    /// The most a unit consigned for the facilities at `node` is worth to the group: only at home.
    fn consign_top_at(&self, a: usize, node: i32) -> i64 {
        if self.abroad(a, node) {
            0
        } else {
            self.x.consign_top[u(node)]
        }
    }

    /// Prices hold still during the job, so this bounds every sale a group could weigh.
    pub(super) fn prepare_bid_bounds(&mut self) {
        let goods = goods(self.r.base_good_count);
        let continents = u(self.r.continent_count);
        self.x.bid_best.fill(0);
        self.x.bid_linked.fill(false);
        self.x.bid_top_price = 0;
        self.x.consign_top.clear();
        self.x.consign_top.resize(self.p.continent.len(), 0);
        for node in 0..self.p.continent.len() {
            let continent = u(self.p.continent[node]);
            let start = u(self.p.cell_start[node]);
            for c in start..start + u(self.p.cell_count[node]) {
                let i = continent * goods + u(self.p.cell_good[c]);
                let needed = self.x.household_need.get(c).copied().unwrap_or(0);
                let direct = i64::from(needed > 0) * i64::from(self.p.price[c]);
                let consign = self.x.consign.unit_value(c);
                self.x.consign_top[node] = self.x.consign_top[node].max(consign);
                let best = self.offer_at(c as i32).max(direct).max(consign);
                self.x.bid_best[i] = self.x.bid_best[i].max(best);
                self.x.bid_top_price = self.x.bid_top_price.max(i64::from(self.p.price[c]));
            }
            if self.r.cross_level >= 0 {
                self.link_routes_of(node, continent * continents);
            }
        }
        self.link_continents_across_routes();
        for from in 0..continents {
            for home in 0..continents {
                self.bound_bids_from(from, home, goods);
            }
        }
    }

    /// Marks the continents the node's routes lead to as linked from its own (row `row`).
    fn link_routes_of(&mut self, node: usize, row: usize) {
        let first = u(self.p.out_start[node]);
        for k in first..first + u(self.p.out_count[node]) {
            let to = self.p.route_to[u(self.p.route_index[k])];
            self.x.bid_linked[row + u(self.p.continent[u(to)])] = true;
        }
    }

    fn link_continents_across_routes(&mut self) {
        let count = u(self.r.continent_count);
        for c in 0..count {
            self.x.bid_linked[c * count + c] = true;
        }
        // Via outer, from inner, as C#.
        for i in 0..count * count {
            let (via, from) = (i / count, i % count);
            if self.x.bid_linked[from * count + via] {
                self.link_onward(from, via, count);
            }
        }
    }

    fn link_onward(&mut self, from: usize, via: usize, count: usize) {
        for to in 0..count {
            if self.x.bid_linked[via * count + to] {
                self.x.bid_linked[from * count + to] = true;
            }
        }
    }

    fn bound_bids_from(&mut self, from: usize, home: usize, goods: usize) {
        let count = u(self.r.continent_count);
        let row = (from * count + home) * goods;
        self.x.bid_bound[row..row + goods].fill(0);
        for there in 0..count {
            if !self.x.bid_linked[from * count + there] {
                continue;
            }
            for good in 0..goods {
                let earned = self.earn_across(
                    there as i32,
                    home as i32,
                    self.x.bid_best[there * goods + good],
                );
                self.x.bid_bound[row + good] = self.x.bid_bound[row + good].max(earned);
            }
        }
    }

    fn earn_across(&self, there: i32, home: i32, local: i64) -> i64 {
        if there == home {
            return local;
        }
        let own = self.coins_in(local, there, home);
        own - Fx::mul_int_raw(own, self.r.exchange_fee_raw)
    }

    fn weigh_bid(
        &self,
        a: usize,
        offer: &CellOffer,
        search: &TripSearch,
        bid: &mut BestBid,
        memo: &mut NodeValues,
    ) {
        let first = u(self.p.out_start[u(search.node)]);
        for k in first..first + u(self.p.out_count[u(search.node)]) {
            let r = self.p.route_index[k];
            let to = self.p.route_to[u(r)];
            if !self.may_go_slot(memo, a, k, search.node, &search.reach) {
                continue;
            }
            let to_cell = self.find_cell(to, offer.good);
            if to_cell < 0 || (!search.reach.licensed && self.needs_license(to, offer.good)) {
                continue;
            }
            let stop = self.stop_value(memo, a, to, to_cell);
            let there = self.earn(a, to, stop.sale);
            let there = if stop.pays { there } else { 0 };
            let Some(unit) = self.weigh_unit(a, r, to_cell, there, offer, search, memo) else {
                continue;
            };
            let lacked = if unit.sell == there {
                self.units_worth_there(a, to, to_cell, there, i64::MAX)
            } else {
                i64::MAX
            };
            let units = offer
                .fit
                .min((search.budget - unit.base_fee) / unit.unit_cost)
                .min(lacked);
            if units <= 0 {
                continue;
            }
            let profit = Fx::mul_int_raw(units, unit.margin_raw) - unit.base_fee;
            if profit <= bid.profit {
                continue;
            }
            bid.profit = profit;
            bid.cell = offer.cell;
            bid.units = units;
        }
    }
}
