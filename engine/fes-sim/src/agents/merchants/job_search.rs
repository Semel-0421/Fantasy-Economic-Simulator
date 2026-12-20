//! How a group chooses a load and a route (C# `MerchantJobTrips.cs`; SYS-MERCHANTS, DEC-093,
//! DEC-095, DEC-096, DEC-122).
use super::job::{may_buy_for_own_trade, u, DetailedJob};
use super::job_beyond::NodeValues;
use super::job_coins::GroupReach;
use crate::agents::cargo::CargoLot;
use crate::agents::requests::count_tally;
#[cfg(feature = "testing")]
use crate::agents::requests::tally::RequestOutcome;
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::probe::{Counter, Sampled};
use crate::stats::{Account, TransferKind};
use fes_core::Fx;

/// What a group asks of a load, and the best it has found (C# `TripSearch`).
#[derive(Clone, Copy, Debug)]
pub(super) struct TripSearch {
    pub node: i32,
    pub power: i32,
    pub reach: GroupReach,
    pub memory: super::NodeMemory,
    pub budget: i64,
    pub room_weight: i64,
    pub room_size: i64,
    pub min_margin_raw: i64,
    pub index_raw: i64,
    pub route: i32,
    pub cell: i32,
    pub quantity: i64,
    pub score: i64,
    pub wanted: i64,
    pub profit: i64,
}

/// A good a group could take from its node, what a unit costs it and how many would fit.
#[derive(Clone, Copy, Debug)]
pub(super) struct CellOffer {
    pub cell: i32,
    pub good: i32,
    pub buy: i64,
    pub fit: i64,
    pub cap: i64,
}

/// What a unit brings on a route (C# `UnitOnRoute`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct UnitOnRoute {
    pub sell: i64,
    pub base_fee: i64,
    pub margin_raw: i64,
    pub unit_cost: i64,
}

/// The running state of paying for the fills of one purchase.
struct PurchaseRun {
    merchant: Account,
    payer: Account,
    price: i64,
    good: i32,
    here: i32,
    home: i32,
    remaining_units: i64,
    remaining_cost: i64,
    remaining_fee: i64,
}

impl DetailedJob<'_> {
    pub(super) fn reach_of(&self, a: usize, node: i32) -> GroupReach {
        let anchor = self.range_anchor(a);
        GroupReach {
            licensed: self.holds_licenses(a),
            anchor,
            in_range: self.within(node, anchor),
            may_cross: self.may_cross(a),
            intercontinental: self.holds_trade_license(
                a,
                self.r.intercontinental_stream,
                self.r.intercontinental_permille,
            ),
            international: self.holds_trade_license(
                a,
                self.r.international_stream,
                self.r.international_permille,
            ),
        }
    }

    /// `sampled` times the parts of the search for one call in `STEP_SAMPLE_EVERY` (rows
    /// `.../act/try_start_trip/*`).
    pub(super) fn try_start_trip(&mut self, a: usize, sampled: &Sampled) {
        const WEIGH: &str = "merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells";
        const REQUESTS: &str = "merchants/execute/rows/step_sampled/act/try_start_trip/requests";
        const BIDS: &str = "merchants/execute/rows/step_sampled/act/try_start_trip/bids";
        const LOAD: &str = "merchants/execute/rows/step_sampled/act/try_start_trip/buy_and_depart";
        let node = self.s.node[a];
        if self.s.cash[a] <= 0 {
            self.sell_or_go_home(a, node);
            return;
        }
        let mark = sampled.timer();
        let mut search = self.new_search(a, node);
        if !may_buy_for_own_trade(self.g.companies[a], self.g.group_kinds) {
            sampled.stop(WEIGH, mark);
            let mark = sampled.timer();
            let took = self.took_a_request(a, &search);
            sampled.stop(REQUESTS, mark);
            if !took {
                self.sell_or_go_home(a, node);
            }
            return;
        }
        self.weigh_stocked_cells(a, node, &mut search, sampled);
        sampled.stop(WEIGH, mark);
        let mark = sampled.timer();
        let took = self.took_a_request(a, &search);
        sampled.stop(REQUESTS, mark);
        if took {
            return;
        }
        if search.route < 0 {
            if self.r.bids {
                let mark = sampled.timer();
                self.bid_for_what_is_missing(a, 0, &search);
                sampled.stop(BIDS, mark);
            }
            self.sell_or_go_home(a, node);
            return;
        }
        if self.r.bids && search.wanted > search.quantity {
            self.add_bid(search.cell, search.wanted - search.quantity);
        }
        if self.r.bids_while_loaded {
            let mark = sampled.timer();
            self.bid_for_what_is_missing(a, search.profit, &search);
            sampled.stop(BIDS, mark);
        }
        let mark = sampled.timer();
        let quantity = self.within_the_bank_there(a, node, search.cell, search.quantity);
        if quantity <= 0 {
            self.sell_or_go_home(a, node);
            sampled.stop(LOAD, mark);
            return;
        }
        if self.buy_load(a, node, search.cell, quantity) {
            self.depart(a, node, search.route);
        }
        sampled.stop(LOAD, mark);
    }

    fn weigh_stocked_cells(
        &mut self,
        a: usize,
        node: i32,
        search: &mut TripSearch,
        sampled: &Sampled,
    ) {
        const PREPARE: &str =
            "merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells/prepare";
        let prepare = sampled.timer();
        self.list_stocked_cells(node);
        let start = u(self.x.stocked_start[u(node)]);
        let cells = u(self.x.stocked_count[u(node)]);
        self.p
            .probe
            .count_with(Counter::MerchantCellsWeighed, || cells as u64);
        self.p.probe.count_with(Counter::MerchantRoutesWeighed, || {
            (cells * u(self.p.out_count[u(node)])) as u64
        });
        // The route permissions this search learns stay valid for its bids (`begin_search` is
        // not called again before `bid_for_what_is_missing`).
        let mut memo = std::mem::take(&mut self.x.node_values);
        memo.begin_search(self.p.route_index.len());
        // The routes the group may take from here, asked once instead of once per cell: the
        // answer reads only the group, its reach and the map.
        let mut slots = std::mem::take(&mut self.x.search_slots);
        slots.clear();
        let first = u(self.p.out_start[u(node)]);
        for k in first..first + u(self.p.out_count[u(node)]) {
            if self.may_go_slot(&mut memo, a, k, node, &search.reach) {
                slots.push(k);
            }
        }
        self.p
            .probe
            .count(Counter::MerchantSearchSlotsKept, slots.len() as u64);
        sampled.stop(PREPARE, prepare);
        // What each stocked cell has for this group, kept for its bids: no lot changes between
        // the weighing and `bid_for_what_is_missing`.
        let mut stock = std::mem::take(&mut self.x.search_stock);
        stock.clear();
        for s in start..start + cells {
            let cell = self.x.stocked_cells[s];
            stock.push(self.weigh_cell(a, cell, search, &mut memo, &slots, sampled));
        }
        self.x.search_stock = stock;
        self.x.search_slots = slots;
        memo.flush(self.p.probe);
        self.x.node_values = memo;
    }

    /// A group with no cargo takes its best request when that beats its best free load; a loaded
    /// one may deliver its own cargo when loaded takes are on. One decision per call at most.
    fn took_a_request(&mut self, a: usize, search: &TripSearch) -> bool {
        count_tally!(self.s.board.tally(), decision_point());
        if self.has_cargo(a) {
            if self.r.loaded_takes {
                return self.took_a_loaded_request(a, search);
            }
            count_tally!(self.s.board.tally(), decide(RequestOutcome::HasCargo));
            return false;
        }
        if self.board_closed(a, search) {
            count_tally!(self.s.board.tally(), decide(RequestOutcome::NoBudget));
            return false;
        }
        match self.weigh_requests_with(a, search) {
            Some(pick) if pick.score > search.score => {
                let taken = self.take_request(a, &pick);
                // A lot whose bond the group cannot pledge counts as no budget.
                count_tally!(
                    self.s.board.tally(),
                    decide(if taken {
                        RequestOutcome::Taken
                    } else {
                        RequestOutcome::NoBudget
                    })
                );
                taken
            }
            Some(_) => {
                count_tally!(self.s.board.tally(), decide(RequestOutcome::LostToTrade));
                false
            }
            None => {
                count_tally!(self.s.board.tally(), all_refused());
                false
            }
        }
    }

    fn sell_or_go_home(&mut self, a: usize, node: i32) {
        self.start_selling_trip(a, node);
        self.head_home(a, node);
    }

    pub(super) fn new_search(&self, a: usize, node: i32) -> TripSearch {
        let t = usize::from(self.g.trait_id[a]);
        // DEC-122: weeks of upkeep stay in coins, so a slow sale does not ruin the group.
        let reserve = i64::from(self.r.reserve_upkeep_weeks) * self.upkeep(a);
        let cash = (self.s.cash[a] - reserve).max(0);
        let spend_raw = self.g.traits.spend_raw[t];
        let (mut load_weight, mut load_size) = (0i64, 0i64);
        let mut r = self.x.first_row[a];
        while r >= 0 {
            let good = u(self.s.cargo_good[u(r)]);
            let quantity = i64::from(self.s.cargo_quantity[u(r)]);
            load_weight += quantity * i64::from(self.p.good_weight[good]);
            load_size += quantity * i64::from(self.p.good_size[good]);
            r = self.x.next_row[u(r)];
        }
        let level = self.g.levels[usize::from(self.g.scale[a])];
        TripSearch {
            node,
            power: self.g.traits.distance_power[t],
            reach: self.reach_of(a, node),
            memory: self.s.memory[a],
            budget: if spend_raw == Fx::ONE_RAW {
                cash
            } else {
                Fx::mul_int_raw(cash, spend_raw)
            },
            room_weight: self.capacity(a, level.max_weight) - load_weight,
            room_size: self.capacity(a, level.max_size) - load_size,
            min_margin_raw: self.g.traits.min_margin_raw[t],
            index_raw: self.p.continent_index[u(self.p.continent[u(node)])],
            route: -1,
            cell: -1,
            quantity: 0,
            score: 0,
            wanted: 0,
            profit: 0,
        }
    }

    pub(super) fn capacity(&self, a: usize, at_level: i64) -> i64 {
        let traited = Fx::mul_int_raw(
            at_level,
            self.g.traits.capacity_raw[usize::from(self.g.trait_id[a])],
        );
        Fx::mul_int_raw(
            traited,
            self.g.vehicle_capacity[usize::from(self.g.vehicle[a])],
        )
    }

    /// The first group at a node lists its stocked cells (stock only falls during the job).
    fn list_stocked_cells(&mut self, node: i32) {
        let n = u(node);
        if self.x.stocked_start[n] >= 0 {
            return;
        }
        self.x.stocked_start[n] = self.x.stocked_cells.len() as i32;
        let start = self.p.cell_start[n];
        for c in start..start + self.p.cell_count[n] {
            if self.s.lots.units(u(c)) > 0 {
                self.x.stocked_cells.push(c);
            }
        }
        self.x.stocked_count[n] = self.x.stocked_cells.len() as i32 - self.x.stocked_start[n];
    }

    /// The cell's units on sale less the group's own, in one walk of its lots.
    pub(super) fn available_to(&self, a: usize, cell: i32) -> i64 {
        i64::from(self.s.lots.available_to_lean(u(cell), Self::merchant(a)))
    }

    /// `slots` are the route slots out of the search node that the group may take, in order.
    /// Returns what the cell has for the group.
    fn weigh_cell(
        &self,
        a: usize,
        cell: i32,
        search: &mut TripSearch,
        memo: &mut NodeValues,
        slots: &[usize],
        sampled: &Sampled,
    ) -> i64 {
        const STOCK: &str =
            "merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells/stock";
        const ROUTES: &str =
            "merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells/routes";
        let mark = sampled.timer();
        let stock = self.available_to(a, cell);
        sampled.stop(STOCK, mark);
        if stock <= 0 {
            return stock;
        }
        let good = self.p.cell_good[u(cell)];
        let fit = self.fit(good, search.room_weight, search.room_size).max(0);
        let cap = stock.min(fit);
        if cap <= 0 {
            return stock;
        }
        let buy = self.spend(a, search.node, i64::from(self.p.price[u(cell)]));
        let offer = CellOffer {
            cell,
            good,
            buy,
            fit,
            cap,
        };
        let mark = sampled.timer();
        memo.begin(self.p.continent.len());
        for &k in slots {
            self.weigh_route(a, k, &offer, search, memo);
        }
        sampled.stop(ROUTES, mark);
        stock
    }

    pub(super) fn fit(&self, good: i32, room_weight: i64, room_size: i64) -> i64 {
        let mut fit = i64::from(i32::MAX);
        let weight = i64::from(self.p.good_weight[u(good)]);
        let size = i64::from(self.p.good_size[u(good)]);
        if weight > 0 {
            fit = fit.min(room_weight / weight);
        }
        if size > 0 {
            fit = fit.min(room_size / size);
        }
        fit
    }

    /// The route in slot `k` of the search node's out-list, which the group may take.
    fn weigh_route(
        &self,
        a: usize,
        k: usize,
        offer: &CellOffer,
        search: &mut TripSearch,
        memo: &mut NodeValues,
    ) {
        let r = self.p.route_index[k];
        let to = self.p.route_to[u(r)];
        #[cfg(feature = "testing")]
        assert!(
            self.may_go(a, search.node, to, &search.reach),
            "slot {k} kept for group {a} that may not go to {to}"
        );
        let to_cell = self.find_cell(to, offer.good);
        if to_cell < 0 || (!search.reach.licensed && self.needs_license(to, offer.good)) {
            return;
        }
        let stop = self.stop_value(memo, a, to, to_cell);
        let mut direct = stop.sale;
        if self.r.rumors && !search.memory.knows(to) && self.p.core_strength[u(to)] == 0 {
            let base = i64::from(self.p.good_base_price[u(offer.good)]);
            direct = direct.min(Fx::round_shift(base.wrapping_mul(search.index_raw)));
        }
        let there = self.earn(a, to, direct.max(stop.bid));
        let there = if stop.pays { there } else { 0 };
        let Some(unit) = self.weigh_unit(a, r, to_cell, there, offer, search, memo) else {
            return;
        };
        let affordable = (search.budget - unit.base_fee) / unit.unit_cost;
        let quantity = offer.cap.min(affordable);
        if quantity <= 0 {
            return;
        }
        let mut profit = Fx::mul_int_raw(quantity, unit.margin_raw) - unit.base_fee;
        let turns = self.p.route_turns[u(r)];
        if self.r.count_trip_costs {
            let worth = quantity * unit.sell;
            let loss = Fx::mul_int_raw(
                Fx::mul_int_raw(worth, self.r.cargo_loss_raw),
                self.encounter_chance(a, r, worth),
            ) / 2;
            profit -= i64::from(turns) * self.upkeep(a) + loss;
            if profit <= 0 {
                return;
            }
        }
        let score = trip_score(profit, turns, search.power);
        if score <= search.score {
            return;
        }
        search.route = r;
        search.cell = offer.cell;
        search.quantity = quantity;
        search.score = score;
        search.wanted = offer.fit.min(affordable);
        search.profit = profit;
    }

    /// What a unit brings on a route at this price there; `None` when that falls short of what
    /// the group asks.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn weigh_unit(
        &self,
        a: usize,
        r: i32,
        to_cell: i32,
        there: i64,
        offer: &CellOffer,
        search: &TripSearch,
        memo: &mut NodeValues,
    ) -> Option<UnitOnRoute> {
        let to = self.p.route_to[u(r)];
        let vehicle = self.vehicle_cost(a);
        let per_unit_raw =
            Fx::round_shift(self.p.route_cost_raw[u(r)].wrapping_mul(self.vehicle_unit_cost(a)));
        let price = i64::from(self.p.price[u(to_cell)]);
        let toll = self.spend(
            a,
            to,
            Fx::mul_int_raw(price, self.toll_rate(to, offer.good)),
        );

        let beyond = self.beyond_with(
            memo,
            a,
            to,
            search.node,
            offer.good,
            &search.reach,
            self.r.judge_hops - 1,
        );
        #[cfg(feature = "testing")]
        assert_eq!(
            beyond,
            self.beyond(
                a,
                to,
                search.node,
                offer.good,
                &search.reach,
                self.r.judge_hops - 1
            ),
            "beyond of group {a} at node {to} for good {}",
            offer.good
        );
        let sell = there.max(beyond);
        let base_fee = Fx::mul_int_raw(i64::from(self.p.route_base_fee[u(r)]), vehicle);
        let margin_raw = ((sell - offer.buy - toll) << Fx::FRACTION_BITS) - per_unit_raw;
        let unit_cost = (offer.buy + toll + Fx::mul_int_raw(1, per_unit_raw)).max(1);
        let enough = margin_raw > 0 && margin_raw >= search.min_margin_raw * offer.buy;
        enough.then_some(UnitOnRoute {
            sell,
            base_fee,
            margin_raw,
            unit_cost,
        })
    }

    /// Abroad, what it pays comes out of the bank there as local coins (DEC-031).
    fn within_the_bank_there(&self, a: usize, node: i32, cell: i32, quantity: i64) -> i64 {
        let bank = self.s.international[u(self.p.continent[u(node)])];
        let price = i64::from(self.p.price[u(cell)]);
        if !self.abroad(a, node) || quantity * price <= bank {
            return quantity;
        }
        if bank > 0 && price > 0 {
            bank / price
        } else {
            0
        }
    }

    pub(super) fn buy_load(&mut self, a: usize, node: i32, cell: i32, quantity: i64) -> bool {
        let c = u(cell);
        let price = i64::from(self.p.price[c]);
        let quantity = quantity.min(self.available_to(a, cell));
        let quantity = self.within_the_bank_there(a, node, cell, quantity);
        let quantity = self.affordable_units(a, node, quantity, price);
        let cost = quantity * price;
        let own = self.spend(a, node, cost);
        if quantity == 0 || own <= 0 {
            return false;
        }
        let merchant = Self::merchant(a);
        let fills = self.s.lots.quote(c, merchant, quantity as i32);
        let titled: i32 = fills.iter().map(|fill| fill.units).sum();
        assert_eq!(i64::from(titled), quantity);
        assert!(self.s.lots.consume(c, &fills));
        if titled > 0 {
            self.s.sold_owned[c] = self.s.sold_owned[c].saturating_add(titled);
        }
        let here = self.p.continent[u(node)];
        let home = self.p.continent[u(self.g.home[a])];
        let abroad = self.abroad(a, node);
        let principal = self.coins_in(cost, here, home);
        let fee = own - principal;
        let first = self.s.journal.records().len();
        let payer = if abroad {
            let reserve = Account::InternationalReserve(home);
            assert_eq!(
                self.pay(merchant, reserve, principal, TransferKind::Purchase),
                principal
            );
            Account::InternationalReserve(here)
        } else {
            merchant
        };
        let mut run = PurchaseRun {
            merchant,
            payer,
            price,
            good: self.p.cell_good[c],
            here,
            home,
            remaining_units: quantity,
            remaining_cost: own,
            remaining_fee: fee,
        };
        for fill in fills {
            self.settle_fill(a, node, fill, &mut run);
        }
        if abroad {
            self.s
                .journal
                .link_quoted_purchase(self.p.continent[u(self.g.home[a])], here, first);
            assert_eq!(
                self.pay(
                    merchant,
                    Account::InternationalReserve(home),
                    fee,
                    TransferKind::FxFee,
                ),
                fee
            );
        }
        self.s.load_cost[a] += own;
        self.x.trip_stats[9] += own;
        true
    }

    /// The most units up to `quantity` that the group's cash covers.
    fn affordable_units(&self, a: usize, node: i32, quantity: i64, price: i64) -> i64 {
        let cash = self.s.cash[a].max(0);
        let mut low = 0;
        let mut high = quantity;
        while low < high {
            let middle = low + (high - low + 1) / 2;
            if self.spend(a, node, middle * price) <= cash {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        low
    }

    fn settle_fill(&mut self, a: usize, node: i32, fill: LotFill, run: &mut PurchaseRun) {
        let PurchaseRun {
            merchant,
            payer,
            price,
            good,
            here,
            home,
            ..
        } = *run;
        let units = i64::from(fill.units);
        let seller = fill.owner;
        let value = units * price;
        assert_eq!(
            self.pay(payer, seller, value, TransferKind::Purchase),
            value
        );
        let goods = crate::stats::GoodsRecord {
            seller,
            buyer: merchant,
            good,
            qty: units,
            value,
            turn: self.r.turn,
        };
        self.s
            .journal
            .record_consignment_sale(node, goods, value, 0);
        self.note_inventory_sale_cost(seller, merchant, here, fill.basis);
        self.s.journal.record_goods_in_currency(goods, here);
        if matches!(seller, Account::Player(_)) && value > 0 {
            self.s
                .journal
                .note_player_sale_costs([(units, fill.sale_cost())]);
        }
        let remaining_units = run.remaining_units;
        let share =
            |amount| (i128::from(amount) * i128::from(units) / i128::from(remaining_units)) as i64;
        let book = share(run.remaining_cost);
        let charge = share(run.remaining_fee);
        run.remaining_cost -= book;
        run.remaining_fee -= charge;
        run.remaining_units -= units;
        let basis = self.purchase_basis(merchant, fill, book, charge, here, home);
        let basis = self.acquisition_tax_basis(seller, merchant, book + charge, basis);
        self.add_cargo(a, goods.good, CargoLot::loaded(fill.units, basis, node));
    }

    fn purchase_basis(
        &self,
        buyer: Account,
        fill: LotFill,
        book: i64,
        fee: i64,
        here: i32,
        home: i32,
    ) -> Option<InventoryBasis> {
        let (group, tax) = if let Some(company) = self
            .group_of(buyer)
            .filter(|&id| Some(id) == self.group_of(fill.owner))
        {
            let prior = fill.basis?;
            let Some(prior_book) = prior.book_cost() else {
                return Some(prior.carry_tax_only(company, self.rate(here, home), fee));
            };
            let cost = prior
                .group
                .filter(|&(id, _)| id == company)
                .map_or(prior_book, |(_, cost)| cost);
            let converted = self.coins_in(cost, here, home);
            (
                Some((company, converted + fee)),
                prior.carried_tax(company, cost, converted, fee),
            )
        } else {
            (None, None)
        };
        Some(InventoryBasis { book, group, tax })
    }

    /// What a unit brings past a node within the hops left, after each hop's charge and toll
    /// (DEC-095). It may pass through a market that does not trade the good.
    pub(super) fn beyond(
        &self,
        a: usize,
        at: i32,
        from: i32,
        good: i32,
        reach: &GroupReach,
        hops: i32,
    ) -> i64 {
        if hops <= 0 {
            return 0;
        }
        let mut best = 0i64;
        let first = u(self.p.out_start[u(at)]);
        for k in first..first + u(self.p.out_count[u(at)]) {
            let r = self.p.route_index[k];
            let next = self.p.route_to[u(r)];
            if next == from || !self.may_go(a, at, next, reach) {
                continue;
            }
            let cell = self.find_cell(next, good);
            let here = if cell >= 0 {
                self.earn(a, next, self.sale_unit_price(a, next, cell))
            } else {
                0
            };
            let further = if hops > 1 {
                self.beyond(a, next, at, good, reach, hops - 1)
            } else {
                0
            };
            let worth = self.sold_at(a, next, cell, good, here, reach).max(further);
            if worth <= 0 {
                continue;
            }
            let carriage = Fx::round_shift(
                self.p.route_cost_raw[u(r)].wrapping_mul(self.vehicle_unit_cost(a)),
            );
            let toll = Fx::mul_int_raw(
                if cell >= 0 { here } else { worth },
                self.toll_rate(next, good),
            );
            best = best.max(worth - toll - Fx::mul_int_raw(1, carriage));
        }
        best
    }

    pub(super) fn sold_at(
        &self,
        a: usize,
        node: i32,
        cell: i32,
        good: i32,
        worth: i64,
        reach: &GroupReach,
    ) -> i64 {
        let sells = cell >= 0
            && (reach.licensed || !self.needs_license(node, good))
            && self.traders_pay(a, node, cell, i64::from(self.p.price[u(cell)]));
        if sells {
            worth
        } else {
            0
        }
    }
}

/// C# `TripScore`: profit per turn, or per turn squared, for the group's distance power.
pub(super) fn trip_score(profit: i64, route_turns: i32, power: i32) -> i64 {
    if profit <= 0 || power <= 0 {
        return profit;
    }
    let turns = i64::from(route_turns.max(1));
    let divisor = if power == 1 { turns } else { turns * turns };
    (profit << Fx::FRACTION_BITS) / divisor
}
