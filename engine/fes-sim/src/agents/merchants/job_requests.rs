//! Merchants take requests (economy-flow spec 6.4): a group with no cargo weighs its best visible
//! request beside its best free load by the same measure, pledges a bond for a lot, buys at the
//! cheapest source, carries the goods hop by hop along the shortest road path and delivers them
//! for the escrowed reward. Bankruptcy and the deadline end a lot on the board's side.
use super::job::{u, DetailedJob, SOLD};
use super::job_coins::GroupReach;
use super::job_search::{trip_score, TripSearch};
use crate::agents::bank_npc::internal_sale_basis;
use crate::agents::cargo::CargoLot;
#[cfg(feature = "testing")]
use crate::agents::requests::tally::RequestOutcome;
use crate::agents::requests::{count_tally, Poster, Request, RequestBoard};
use crate::economy::markets::InventoryBasis;
use crate::stats::{Account, TransferKind};
use fes_core::Fx;

/// The cost basis a delivered lot enters the facility's store with.
fn delivery_basis(
    lot_basis: Option<InventoryBasis>,
    internal_group: Option<i32>,
    value: i64,
    paid: bool,
) -> Option<InventoryBasis> {
    if let Some(group) = internal_group {
        lot_basis.map(|basis| internal_sale_basis(basis, group, value))
    } else {
        paid.then_some(InventoryBasis {
            book: value,
            group: None,
            tax: None,
        })
    }
}

/// Why a weighed request was not picked, in the order the checks run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// Past the deadline, abroad or unlicensed.
    Barred,
    PosterFull,
    NoSource,
    NoRoad,
    UnderFixedCost,
    NoLot,
    NoProfit,
}

#[cfg(feature = "testing")]
impl From<Refusal> for RequestOutcome {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Barred => Self::Barred,
            Refusal::PosterFull => Self::PosterFull,
            Refusal::NoSource => Self::NoSource,
            Refusal::NoRoad => Self::NoRoad,
            Refusal::UnderFixedCost => Self::UnderFixedCost,
            Refusal::NoLot => Self::NoLot,
            Refusal::NoProfit => Self::NoProfit,
        }
    }
}

/// The request a group would take, the lot it would reserve and where it would buy.
#[derive(Clone, Copy, Debug)]
pub(super) struct RequestPick {
    pub request: usize,
    pub lot: i64,
    #[allow(dead_code)] // the plan names it; the lot is bought by `source`
    pub source_cell: i32,
    pub source: i32,
    pub score: i64,
}

/// A stretch of road: its turns and what it charges the group, in the group's coins.
#[derive(Default)]
pub(super) struct Leg {
    pub turns: i32,
    /// Base fees of the hops.
    pub fixed: i64,
    /// Per-unit charges of the hops (raw Fx a unit) and the sum of the toll rates at their ends.
    pub unit_raw: i64,
    pub toll_raw: i64,
    pub routes: Vec<i32>,
}

/// A market a request's goods could be bought at, ranked before the exact weighing.
#[derive(Clone, Copy)]
struct Source {
    rough: i64,
    turns: i32,
    node: i32,
    cell: i32,
}

impl Source {
    /// Better sources first.
    fn key(&self) -> (i64, i32, i32) {
        (-self.rough, self.turns, self.node)
    }
}

/// Keeps `best` the two smallest keys seen, smallest first.
fn keep_best_two(best: &mut [Option<Source>; 2], source: Source) {
    let key = source.key();
    match best {
        [None, _] => best[0] = Some(source),
        [Some(first), _] if key < first.key() => {
            best[1] = best[0];
            best[0] = Some(source);
        }
        [_, None] => best[1] = Some(source),
        [_, Some(second)] if key < second.key() => best[1] = Some(source),
        _ => {}
    }
}

impl DetailedJob<'_> {
    /// The best request this group could take from `node`, by `trip_score` over the whole trip.
    #[allow(dead_code)] // the entry the plan names; the search calls `weigh_requests_with`
    pub(super) fn weigh_requests(&self, a: usize, node: i32) -> Option<RequestPick> {
        self.weigh_requests_with(a, &self.new_search(a, node))
    }

    pub(super) fn weigh_requests_with(&self, a: usize, search: &TripSearch) -> Option<RequestPick> {
        let node = search.node;
        if search.budget <= 0 || self.abroad(a, node) || self.s.board.is_empty() {
            count_tally!(self.s.board.tally(), decide(RequestOutcome::NoBudget));
            return None;
        }
        let mut best: Option<RequestPick> = None;
        let visible = self
            .s
            .board
            .visible_from(node, self.p.roads, self.r.request_reach);
        for r in visible {
            let weighed = self.weigh_request(a, r, search);
            count_tally!(
                self.s.board.tally(),
                weighed(weighed.err().map(RequestOutcome::from))
            );
            let Ok(pick) = weighed else {
                continue;
            };
            if best.is_none_or(|b| pick.score > b.score) {
                best = Some(pick);
            }
        }
        best
    }

    fn weigh_request(
        &self,
        a: usize,
        r: usize,
        search: &TripSearch,
    ) -> Result<RequestPick, Refusal> {
        let q = self.s.board.requests()[r];
        if self.barred(a, &q, search) {
            return Err(Refusal::Barred);
        }
        let taken = self.poster_room(&q).ok_or(Refusal::PosterFull)?;
        let fit = self
            .fit(q.good, search.room_weight, search.room_size)
            .max(0)
            .min(taken)
            .min(q.open);
        let upkeep = self.upkeep(a);
        // The two best sources by `(-rough, turns, node)`, kept as found: each node comes once,
        // so the keys differ and the two are those a full sort would put first.
        let mut best: [Option<Source>; 2] = [None, None];
        #[cfg(feature = "testing")]
        let mut sources: Vec<Source> = Vec::new();
        let near = self.p.roads.within(search.node, self.r.request_reach);
        for (s, t1) in std::iter::once((search.node, 0)).chain(near.iter().copied()) {
            let cell = self.find_cell(s, q.good);
            if cell < 0 || self.abroad(a, s) || self.available_to(a, cell) <= 0 {
                continue;
            }
            let Some(t2) = self.p.roads.turns(s, q.node) else {
                continue;
            };
            if self.r.turn + t1 + t2 >= q.deadline {
                continue;
            }
            let price = i64::from(self.p.price[u(cell)]);
            let units = fit.min(self.available_to(a, cell));
            let source = Source {
                rough: (q.reward - price) * units - i64::from(t1 + t2) * upkeep,
                turns: t1 + t2,
                node: s,
                cell,
            };
            #[cfg(feature = "testing")]
            sources.push(source);
            keep_best_two(&mut best, source);
        }
        #[cfg(feature = "testing")]
        {
            sources.sort_by_key(Source::key);
            let kept: Vec<_> = best.iter().flatten().map(Source::key).collect();
            let sorted: Vec<_> = sources.iter().take(2).map(Source::key).collect();
            assert_eq!(kept, sorted, "best sources of request {r}");
        }
        let mut pick: Option<RequestPick> = None;
        let mut refusal = Refusal::NoSource;
        for (i, source) in best.iter().flatten().enumerate() {
            match self.weigh_source(a, r, source, search, fit) {
                Ok(p) if pick.is_none_or(|b| p.score > b.score) => pick = Some(p),
                Ok(_) => {}
                Err(why) if i == 0 => refusal = why,
                Err(_) => {}
            }
        }
        pick.ok_or(refusal)
    }

    /// Past the deadline, abroad or unlicensed.
    pub(super) fn barred(&self, a: usize, q: &Request, search: &TripSearch) -> bool {
        self.r.turn >= q.deadline
            || self.abroad(a, q.node)
            || (!search.reach.licensed && self.needs_license(q.node, q.good))
    }

    /// How many units the poster takes; `None` when it takes none.
    pub(super) fn poster_room(&self, q: &Request) -> Option<i64> {
        match q.poster {
            Poster::Facility(f) => {
                let store = &self.s.input_store;
                let room = store.cap(f as usize, q.good) - store.held(f as usize, q.good);
                (room > 0).then_some(room)
            }
            Poster::Town(_) => (self.find_cell(q.node, q.good) >= 0).then_some(i64::MAX),
        }
    }

    /// The exact profit of taking request `r` and buying at `source`.
    fn weigh_source(
        &self,
        a: usize,
        r: usize,
        source: &Source,
        search: &TripSearch,
        fit: i64,
    ) -> Result<RequestPick, Refusal> {
        let q = self.s.board.requests()[r];
        let to_source = self
            .walk(a, search.node, source.node, q.good, &search.reach)
            .ok_or(Refusal::NoRoad)?;
        let to_poster = self
            .walk(a, source.node, q.node, q.good, &search.reach)
            .ok_or(Refusal::NoRoad)?;
        let buy = i64::from(self.p.price[u(source.cell)]);
        let bond = RequestBoard::bond_for(self.r.bond_permille, q.reward, 1);
        let unit_cost = (buy
            + bond
            + Fx::mul_int_raw(1, to_poster.unit_raw)
            + Fx::mul_int_raw(buy, to_poster.toll_raw))
        .max(1);
        let fixed = to_source.fixed + to_poster.fixed;
        if search.budget <= fixed {
            return Err(Refusal::UnderFixedCost);
        }
        let stock = self.available_to(a, source.cell);
        let lot = fit.min(stock).min((search.budget - fixed) / unit_cost);
        if lot <= 0 {
            return Err(Refusal::NoLot);
        }
        let turns = to_source.turns + to_poster.turns;
        let mut profit = q.reward * lot
            - buy * lot
            - fixed
            - Fx::mul_int_raw(lot, to_poster.unit_raw)
            - Fx::mul_int_raw(buy * lot, to_poster.toll_raw);
        profit -= i64::from(turns) * self.upkeep(a);
        if self.r.count_trip_costs {
            let worth = q.reward * lot;
            for &route in &to_poster.routes {
                let chance = self.encounter_chance(a, route, worth);
                profit -=
                    Fx::mul_int_raw(Fx::mul_int_raw(worth, self.r.cargo_loss_raw), chance) / 2;
            }
        }
        if profit <= 0 {
            return Err(Refusal::NoProfit);
        }
        Ok(RequestPick {
            request: r,
            lot,
            source_cell: source.cell,
            source: source.node,
            score: trip_score(profit, turns, search.power),
        })
    }

    /// The shortest road path from `from` to `to`, hop by hop, with what each hop charges; `None`
    /// when the group may not go all the way.
    pub(super) fn walk(
        &self,
        a: usize,
        from: i32,
        to: i32,
        good: i32,
        reach: &GroupReach,
    ) -> Option<Leg> {
        let vehicle = self.vehicle_cost(a);
        let unit = self.vehicle_unit_cost(a);
        let mut leg = Leg::default();
        let mut at = from;
        while at != to {
            let route = self.p.roads.next_hop(self.p.routes, at, to)?;
            let next = self.p.route_to[u(route)];
            if leg.routes.len() >= 16 || !self.may_go(a, at, next, reach) {
                return None;
            }
            leg.turns += self.p.route_turns[u(route)];
            leg.fixed += Fx::mul_int_raw(i64::from(self.p.route_base_fee[u(route)]), vehicle);
            leg.unit_raw += Fx::round_shift(self.p.route_cost_raw[u(route)].wrapping_mul(unit));
            leg.toll_raw += self.toll_rate(next, good);
            leg.routes.push(route);
            at = next;
        }
        Some(leg)
    }

    /// Reserves the lot of `pick`, pledging its bond, and sets off. False when the lot could not
    /// be taken.
    pub(super) fn take_request(&mut self, a: usize, pick: &RequestPick) -> bool {
        let q = self.s.board.requests()[pick.request];
        let bond = RequestBoard::bond_for(self.r.bond_permille, q.reward, pick.lot);
        if self.s.cash[a] < bond
            || !self
                .s
                .board
                .take_lot(pick.request, a as i32, pick.lot, 0, pick.source)
        {
            return false;
        }
        let entry = self.entry(
            Self::merchant(a),
            Account::request_pending(q.node),
            bond,
            TransferKind::Deposit,
        );
        let mut held = 0;
        self.s.transfer_to_detached(entry, &mut held);
        self.s.board.set_lot_bond(a as i32, held);
        self.serve_lot(a, self.s.node[a]);
        true
    }

    /// Carries on with the lot a group holds: goes to its source, buys, goes to the poster, delivers.
    /// True while the group is on the road for it.
    pub(super) fn serve_lot(&mut self, a: usize, node: i32) -> bool {
        let Some(lot) = self.s.board.lot_of(a as i32).copied() else {
            return false;
        };
        let q = self.s.board.requests()[lot.request];
        if lot.source >= 0 {
            if node != lot.source {
                return self.go_toward(a, node, lot.source);
            }
            if !self.buy_for_lot(a, node, q.good) {
                return false;
            }
        }
        if node == q.node {
            self.deliver_lot(a);
            return false;
        }
        self.go_toward(a, node, q.node)
    }

    fn go_toward(&mut self, a: usize, node: i32, to: i32) -> bool {
        match self.p.roads.next_hop(self.p.routes, node, to) {
            Some(route) => {
                self.depart(a, node, route);
                true
            }
            None => {
                self.cancel_lot(a);
                false
            }
        }
    }

    /// Buys the lot at the source as far as stock, cash and the vehicle allow.
    fn buy_for_lot(&mut self, a: usize, node: i32, good: i32) -> bool {
        let Some(lot) = self.s.board.lot_of(a as i32).copied() else {
            return false;
        };
        let cell = self.find_cell(node, good);
        if cell < 0 {
            self.cancel_lot(a);
            return false;
        }
        let price = i64::from(self.p.price[u(cell)]);
        let afford = if price > 0 {
            self.s.cash[a].max(0) / price
        } else {
            i64::MAX
        };
        let search = self.new_search(a, node);
        let fit = self.fit(good, search.room_weight, search.room_size).max(0);
        let units = lot
            .units
            .min(self.available_to(a, cell))
            .min(afford)
            .min(fit);
        if units <= 0 {
            self.cancel_lot(a);
            return false;
        }
        if units < lot.units {
            let mut refund = self.s.board.shrink_lot(a as i32, units);
            let node = self.s.board.requests()[lot.request].node;
            let entry = self.entry(
                Account::request_pending(node),
                Self::merchant(a),
                refund,
                TransferKind::Withdraw,
            );
            self.s.transfer_from_detached(entry, &mut refund);
        }
        if !self.buy_load(a, node, cell, units) {
            self.cancel_lot(a);
            return false;
        }
        self.s.board.set_bought(a as i32);
        true
    }

    /// Hands the goods over; the escrow pays and the bond comes back (pro rata for goods lost on
    /// the way, the rest goes to the poster).
    fn deliver_lot(&mut self, a: usize) {
        let Some(lot) = self.s.board.lot_of(a as i32).copied() else {
            return;
        };
        let q = self.s.board.requests()[lot.request];
        let have = self.cargo_of(a, q.good);
        let want = lot.units.min(have);
        let deliverable = want.min(q.outstanding());
        let units = match q.poster {
            Poster::Facility(f) => {
                let store = &self.s.input_store;
                deliverable
                    .min((store.cap(f as usize, q.good) - store.held(f as usize, q.good)).max(0))
            }
            Poster::Town(_) => self.consign_to_town(q.node, q.good, deliverable),
        };
        let mut coins = self.s.board.deliver(lot.request, units);
        let delivered = self.remove_cargo(a, q.good, units);
        let merchant = Self::merchant(a);
        let escrow = Account::RequestEscrow(crate::agents::requests::request_id(q.poster, q.good));
        let entry = self.entry(escrow, merchant, coins, TransferKind::Purchase);
        let paid = self.s.transfer_from_detached(entry, &mut coins);
        let recipient = crate::agents::requests::settle::poster_account(q.poster, q.payer);
        let seller_group = self.group_of(merchant);
        let buyer_group = self.group_of(recipient);
        let continent = self.p.continent[u(self.g.home[a])];
        let mut count = 0;
        let mut allocated = 0;
        for lot in delivered {
            let quantity = i64::from(lot.units);
            count += quantity;
            let next = (i128::from(paid) * i128::from(count) / i128::from(units)) as i64;
            let value = next - allocated;
            allocated = next;
            if let Poster::Facility(f) = q.poster {
                let internal = buyer_group.filter(|&group| Some(group) == seller_group);
                let basis = delivery_basis(lot.basis, internal, value, paid > 0);
                let basis = self.acquisition_tax_basis(merchant, recipient, value, basis);
                let spill = self
                    .s
                    .input_store
                    .add_with_basis(f as usize, q.good, quantity, basis);
                assert_eq!(spill, 0);
            }
            self.note_inventory_sale_cost(merchant, recipient, continent, lot.basis);
            self.observe_unload(q.node, q.good, lot);
            self.goods(merchant, recipient, q.good, quantity, value);
        }
        self.x.trip_stats[SOLD] += paid;
        if let Some(end) = self.s.board.end_lot(a as i32, units, lot.units - want) {
            self.refund_bond(a, q.node, end.back);
            self.s.board.forfeit_to_poster(lot.request, end.forfeit);
        }
    }

    /// Puts what a town asked for on its shelf, as far as the shelf has room.
    fn consign_to_town(&mut self, node: i32, good: i32, deliverable: i64) -> i64 {
        match self.find_cell(node, good) {
            cell if cell >= 0 => {
                let c = u(cell);
                let units = deliverable.min(i64::from(self.s.lots.consign_room(c))) as i32;
                if units > 0 {
                    assert!(self.s.lots.consign_at(
                        c,
                        self.household(node),
                        units,
                        self.p.price[c]
                    ));
                    self.s.deposited_owned[c] = self.s.deposited_owned[c].saturating_add(units);
                }
                i64::from(units)
            }
            _ => 0,
        }
    }

    /// Ends the lot with the bond back: the group could not carry it out.
    fn cancel_lot(&mut self, a: usize) {
        if let Some(end) = self.s.board.end_lot(a as i32, 0, 0) {
            let node = self.s.board.requests()[end.lot.request].node;
            self.refund_bond(a, node, end.back);
        }
    }

    fn refund_bond(&mut self, a: usize, node: i32, mut amount: i64) {
        let entry = self.entry(
            Account::request_pending(node),
            Self::merchant(a),
            amount,
            TransferKind::Withdraw,
        );
        self.s.transfer_from_detached(entry, &mut amount);
    }

    pub(super) fn cargo_of(&self, a: usize, good: i32) -> i64 {
        let mut total = 0;
        let mut r = self.x.first_row[a];
        while r >= 0 {
            if self.s.cargo_good[u(r)] == good {
                total += i64::from(self.s.cargo_quantity[u(r)]);
            }
            r = self.x.next_row[u(r)];
        }
        total
    }

    /// Takes `units` of `good` off the group's rows and their share off its load cost.
    fn remove_cargo(&mut self, a: usize, good: i32, units: i64) -> Vec<CargoLot> {
        let mut lots = Vec::new();
        if units <= 0 {
            return lots;
        }
        let (mut all, mut left) = (0i64, units);
        let mut r = self.x.first_row[a];
        while r >= 0 {
            let row = u(r);
            all += i64::from(self.s.cargo_quantity[row]);
            if self.s.cargo_good[row] == good && left > 0 {
                let take = left.min(i64::from(self.s.cargo_quantity[row]));
                lots.extend(self.take_cargo_at(row, take as i32));
                left -= take;
            }
            r = self.x.next_row[row];
        }
        if all > 0 {
            self.s.load_cost[a] -= self.s.load_cost[a] * units / all;
        }
        lots
    }
}
