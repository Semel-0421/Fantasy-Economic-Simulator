//! Setting off and what happens on the road (C# `DetailedMerchantJob`: `SetOff`, `HeadHome`,
//! `EncounterChance`, `TripCharges`, `Depart`, `BuyProtection`, `RollEncounter`, `TakePremium`,
//! `RefundFrom`; DEC-015, DEC-026, DEC-061, DEC-095, DEC-096, DEC-099, DEC-106).
use super::coins_at_bank::Leave;
use super::job::{u, DetailedJob};
use super::job_coins::{job_balance, CashPreview, Limit};
use super::job_risk::MeanChance;
use crate::agents::intermediation::carriage::{allocate_raid_loss, load_values};
use crate::agents::intermediation::DebtKind;
use crate::agents::merchants::VEHICLE_PACK;
use crate::agents::trip_insurance::{crosses, Membership};
use crate::economy::settlement::exchange::{principal_within, ExchangePayment, FeePayer};
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, TransferKind};
use fes_core::{DetRandom, Fx};
use std::collections::BTreeMap;

/// What a route charges the collected rows, in the group's coins.
pub(super) struct Charges {
    pub fee: i64,
    pub tolls: i64,
    /// The same tolls before any exchange: by the place that takes them, in its coins.
    pub toll_due: BTreeMap<i32, i64>,
}

/// A load valued at its destination: the whole of it, and the part owned by the row or its
/// groups, by owner.
struct Load {
    total: i64,
    own: i64,
    owners: Vec<(Account, i64)>,
    /// How likely the price of the own part falls on the way, by the value of its goods (raw).
    fall_chance: i64,
    /// Coins of the group that do not travel with it.
    coins_left: i64,
}

/// Add a positive own value to its owner's sum.
fn add_to(owners: &mut Vec<(Account, i64)>, owner: Account, value: i64) {
    if value <= 0 {
        return;
    }
    match owners.iter_mut().find(|(account, _)| *account == owner) {
        Some((_, sum)) => *sum += value,
        None => owners.push((owner, value)),
    }
}

impl DetailedJob<'_> {
    /// A group that did nothing this turn takes to the road (DEC-106): to a market it knows
    /// nothing of if it can, for the cheapest trip it can pay for (DEC-107).
    pub(super) fn set_off(&mut self, a: usize, node: i32) {
        let reach = self.reach_of(a, node);
        self.s.memory[a].learn(node);
        let memory = self.s.memory[a];
        self.collect_rows(a);
        let coins = self.coins_for_a_fee(a);
        let (mut best, mut best_cost, mut best_new) = (-1, i64::MAX, false);
        let first = u(self.p.out_start[u(node)]);
        for k in first..first + u(self.p.out_count[u(node)]) {
            let r = self.p.route_index[k];
            let to = self.p.route_to[u(r)];
            if self.p.continent[u(to)] != self.p.continent[u(node)] || !self.may_go(a, r, &reach) {
                continue;
            }
            let charges = self.trip_charges(a, r);
            let cost = charges.fee + charges.tolls;
            if cost > coins {
                continue;
            }
            let is_new = !memory.knows(to);
            if best >= 0 && (best_new && !is_new || best_new == is_new && cost >= best_cost) {
                continue;
            }
            best = r;
            best_cost = cost;
            best_new = is_new;
        }
        if best < 0 {
            return;
        }
        self.x.trip_stats[20] += 1;
        self.depart(a, node, best);
    }

    /// Abroad a group sails home with what it holds (DEC-096); above its home it comes back down
    /// empty to where the goods are (DEC-095).
    pub(super) fn head_home(&mut self, a: usize, node: i32) {
        if self.s.destination[a] >= 0 {
            return;
        }
        let home = self.g.home[a];
        if self.abroad(a, node) {
            let way = node * self.r.continent_count + self.p.continent[u(home)];
            let route = self.p.route_toward[u(way)];
            if route >= 0 {
                self.depart(a, node, route);
            }
            return;
        }
        if self.has_cargo(a) {
            return;
        }
        let level = self.p.level;
        if !self.r.return_home || node == home || level[u(node)] >= level[u(home)] {
            return;
        }
        let first = u(self.p.out_start[u(node)]);
        for k in first..first + u(self.p.out_count[u(node)]) {
            let down = self.p.route_to[u(self.p.route_index[k])];
            if level[u(down)] <= level[u(node)] || !self.within(home, down) {
                continue;
            }
            self.depart(a, node, self.p.route_index[k]);
            return;
        }
    }

    /// The chance of an encounter with a load of this value; bigger vehicles draw more (DEC-085).
    pub(super) fn encounter_chance(&self, a: usize, route: i32, value: i64) -> i64 {
        let vehicle = self.g.vehicle_danger[usize::from(self.g.vehicle[a])];
        crate::agents::intermediation::carriage::encounter_chance_at(
            self.p.route_danger_raw[u(route)],
            vehicle,
            value,
            self.r.danger_value_scale,
        )
    }

    /// The fee of the route and the tolls at its gates.
    pub(super) fn trip_charges(&self, a: usize, route: i32) -> Charges {
        let mut units = 0i64;
        let mut due = BTreeMap::new();
        for &row in &self.x.rows {
            let good = self.s.cargo_good[u(row)];
            let quantity = i64::from(self.s.cargo_quantity[u(row)]);
            units += quantity;
            for (place, toll) in self.tolls_by(route, good, quantity) {
                *due.entry(place).or_insert(0) += toll;
            }
        }
        let own = |(&place, &toll): (&i32, &i64)| self.spend(a, place, toll);
        Charges {
            fee: self.route_fee(a, route, units),
            tolls: due.iter().map(own).sum(),
            toll_due: due,
        }
    }

    /// `note_untolled` for the collected rows.
    fn note_untolled_load(&mut self, route: i32) {
        for at in 0..self.x.rows.len() {
            let row = u(self.x.rows[at]);
            let units = i64::from(self.s.cargo_quantity[row]);
            self.note_untolled(route, self.s.cargo_good[row], units);
        }
    }

    fn pay_trip_tolls(&mut self, a: usize, due: BTreeMap<i32, i64>, kind: TransferKind) -> i64 {
        let pay = |(place, due)| self.pay_toll(a, place, self.state_account(place), due, kind);
        due.into_iter().map(pay).sum()
    }

    pub(super) fn route_fee(&self, row: usize, route: i32, units: i64) -> i64 {
        crate::agents::intermediation::carriage::route_fee(
            self.p.route_base_fee[u(route)],
            self.p.route_cost_raw[u(route)],
            self.vehicle_cost(row),
            self.vehicle_unit_cost(row),
            units,
        )
    }

    pub(super) fn vehicle_cost(&self, a: usize) -> i64 {
        self.g.vehicle_cost[usize::from(self.g.vehicle[a])]
    }

    /// The factor on a route's per-unit charge: cost over capacity (DEC-139).
    pub(super) fn vehicle_unit_cost(&self, a: usize) -> i64 {
        self.g.vehicle_unit[usize::from(self.g.vehicle[a])]
    }

    /// The same trip cost as the player's (DEC-015): merchants need no ship (DEC-034).
    pub(super) fn depart(&mut self, a: usize, node: i32, route: i32) {
        self.depart_with_owner(a, node, route, None);
    }

    pub(super) fn depart_facility(&mut self, a: usize, node: i32, route: i32, owner: Account) {
        self.depart_with_owner(a, node, route, Some(owner));
    }

    fn depart_with_owner(&mut self, a: usize, node: i32, route: i32, facility: Option<Account>) {
        let destination = self.p.route_to[u(route)];
        self.collect_rows(a);
        self.note_untolled_load(route);
        let c = self.trip_charges(a, route);
        let route_kind = self.transport_kind(a, TransferKind::Fee, TransferKind::RouteFee);
        let toll_kind = self.transport_kind(a, TransferKind::RoadToll, TransferKind::ShipperToll);
        let (fee, toll) = if let Some(owner) = facility {
            let fee = self.facility_route_fee(a, node, c.fee);
            let dues = c.toll_due.into_iter();
            let toll = dues.map(|(place, due)| self.pay_facility_toll(owner, place, due));
            let toll = toll.sum();
            (fee, toll)
        } else if self.has_executable_carriage(a) {
            self.pay_carriage_route(a, node, route, c.fee)
        } else if let Some(&employer) = self.s.intermediation_rows.get(&a) {
            let fee = self.pay_employer_operating_cost(a, node, c.fee, route_kind, (employer, &[]));
            let toll = self.pay_trip_tolls(a, c.toll_due, toll_kind);
            (fee, toll)
        } else {
            let fee = self.pay_own_operating_cost(a, node, c.fee, route_kind);
            let toll = self.pay_trip_tolls(a, c.toll_due, toll_kind);
            (fee, toll)
        };
        self.x.trip_stats[10] += fee;
        self.x.trip_stats[11] += toll;
        self.pay_makers(a, (node, destination), |_| true);
        self.s.destination[a] = destination;
        self.s.arrival_turn[a] = self.r.turn + self.p.route_turns[u(route)];
        self.mark_cargo_dispatched(a);
        // Plan 3 line 290: the whole load draws encounters and prices guards; only own cargo is
        // insured or covered against a price fall.
        let mut load = self.load_at(a, route, facility);
        let mut chance = self.encounter_chance(a, route, load.total);
        let way = match facility {
            None => self.plan_coins(a, (node, route), load.own > 0, chance),
            Some(_) => Leave::Hand,
        };
        load.coins_left = self.coins_left(way);
        self.x.trip_stats[0] += 1;
        let insurer = self.buy_protection(a, (node, route), &load, &mut chance);
        if facility.is_none() {
            self.buy_cover(a, destination, load.own, load.fall_chance);
            self.leave_coins(a, (node, route), way);
        }
        self.roll_encounter(a, node, &load, chance, insurer);
    }

    /// The collected rows valued at the destination in the row's coins, whole and own, with the
    /// own part by legal owner (plan §2: the row, its owning group or its employer).
    fn load_at(&self, a: usize, route: i32, facility: Option<Account>) -> Load {
        let destination = self.p.route_to[u(route)];
        let (row, group) = (a as i32, self.group_of(Self::merchant(a)));
        let employer = self.s.intermediation_rows.get(&a).copied();
        let (mut total, mut owners) = (0i64, Vec::<(Account, i64)>::new());
        let mut falls = MeanChance::default();
        for &r in &self.x.rows {
            let (holder, good) = (self.s.cargo_holder[u(r)], self.s.cargo_good[u(r)]);
            let cell = self.find_nearest_cell(destination, good);
            let price = if cell < 0 {
                0
            } else {
                i64::from(self.p.price[u(cell)])
            };
            let lots = self
                .s
                .cargo_basis
                .lots((holder, good), self.s.cargo_quantity[u(r)]);
            for lot in lots {
                let value = load_values(row, group, employer, [(good, lot)], |_| price);
                total += value.total;
                let own = facility
                    .filter(|&owner| lot.title() == Some(owner))
                    .map_or(value.own, |_| value.total);
                let insurable = lot
                    .contract_id()
                    .and_then(|id| self.s.carriage_agencies.get(&id))
                    .map_or(own, |_| 0);
                falls.add(insurable, self.fall_chance(a, route, good));
                add_to(
                    &mut owners,
                    lot.title().unwrap_or(Self::merchant(a)),
                    insurable,
                );
            }
        }
        for (_, value) in &mut owners {
            *value = self.earn(a, destination, *value);
        }
        Load {
            total: self.earn(a, destination, total),
            own: owners.iter().map(|&(_, value)| value).sum(),
            owners,
            fall_chance: falls.mean(),
            coins_left: 0,
        }
    }

    /// The policy first, then guards for what the group still fears, weighed by its loss aversion
    /// (DEC-099). Nobody insures a trip over a trail. Returns the insurer that took the premium.
    fn buy_protection(
        &mut self,
        a: usize,
        (node, route): (i32, i32),
        load: &Load,
        chance: &mut i64,
    ) -> Option<Account> {
        let abroad = self.abroad(a, node);
        let r = self.r;
        let mut expected =
            Fx::mul_int_clamped(Fx::mul_int_clamped(load.own, r.cargo_loss_raw), *chance) / 2;
        let aversion = i64::from(self.g.traits.loss_aversion[usize::from(self.g.trait_id[a])]);
        let standard = Fx::mul_int_clamped(
            Fx::mul_int_clamped(load.own, r.insurance_premium_raw),
            self.g.vehicle_premium[usize::from(self.g.vehicle[a])],
        );
        let relief = Fx::mul_int_clamped(expected, r.insurance_refund_raw);
        let insurable = !abroad && !self.p.routes.is_trail(u(route));
        let insurer = insurable
            .then(|| self.insurer(a, (node, route), standard))
            .filter(|&(_, premium)| relief * aversion > premium)
            .filter(|&(_, premium)| self.fund_premium(a, load, premium))
            .and_then(|(insurer, premium)| self.pay_premium(a, node, insurer, premium));
        if insurer.is_some() {
            expected -= relief;
            self.x.trip_stats[2] += 1;
        }
        let guard_cost =
            r.guard_base_cost + Fx::mul_int_clamped(load.total, r.guard_cost_share_raw);
        // The policy covers no coins: only guards keep them safe.
        let cash = (self.s.cash[a] - load.coins_left).max(0);
        let coins_at_risk =
            Fx::mul_int_clamped(Fx::mul_int_clamped(cash, r.cash_loss_raw), *chance) / 2;
        if !abroad
            && Fx::mul_int_clamped(expected + coins_at_risk, r.guard_reduction_raw) * aversion
                > guard_cost
            && self.fund_guards(a, guard_cost)
        {
            let first = self.s.journal.records().len();
            let paid = self.pay(
                Self::merchant(a),
                self.household(node),
                guard_cost,
                self.transport_kind(a, TransferKind::Fee, TransferKind::EscortFee),
            );
            if self.s.intermediation_rows.contains_key(&a) {
                let links = self.carriage_links(a);
                self.link_carriage_from(first, &links);
            }
            self.x.trip_stats[12] += paid;
            *chance -= Fx::round_shift(chance.wrapping_mul(r.guard_reduction_raw));
            self.x.trip_stats[1] += 1;
        }
        insurer
    }

    /// The insurer, once it has the premium.
    fn pay_premium(
        &mut self,
        a: usize,
        node: i32,
        insurer: Account,
        premium: i64,
    ) -> Option<Account> {
        let first = self.s.journal.records().len();
        let there = match insurer {
            Account::Group(guild) => self.g.group_nodes[u(guild)],
            _ => node,
        };
        let paid = self.pay_there(a, there, insurer, premium, TransferKind::Premium);
        if self.s.intermediation_rows.contains_key(&a) {
            let links = self.carriage_links(a);
            self.link_carriage_from(first, &links);
        }
        self.x.trip_stats[13] += paid;
        (paid > 0 || premium == 0).then_some(insurer)
    }

    /// P7: fund the group's share only after the row can cover the entire premium.
    fn fund_premium(&mut self, a: usize, load: &Load, premium: i64) -> bool {
        let orders = self.premium_orders(a, load, premium);
        self.fund_protection(a, premium, orders)
    }

    fn fund_guards(&mut self, a: usize, guard_cost: i64) -> bool {
        let Some(&employer) = self.s.intermediation_rows.get(&a) else {
            return self.s.cash[a] >= guard_cost;
        };
        let order = self.protection_order(a, Account::Group(employer), guard_cost);
        self.fund_protection(a, guard_cost, vec![order])
    }

    fn fund_protection(&mut self, a: usize, amount: i64, orders: Vec<ExchangePayment>) -> bool {
        let row = Self::merchant(a);
        if orders.is_empty() {
            return self.s.cash[a] >= amount;
        }
        let accounts = std::iter::once(row).chain(orders.iter().flat_map(|order| {
            [
                order.payer,
                Account::InternationalReserve(order.pair.0),
                Account::InternationalReserve(order.pair.1),
            ]
        }));
        let Some(mut preview) = CashPreview::new(self.s, accounts) else {
            return false;
        };
        let mut budget = self
            .s
            .exchange
            .as_ref()
            .expect("the detailed job has the turn FX budget")
            .clone();
        for &order in &orders {
            budget.convert_and_pay(&mut preview, order);
        }
        if preview.cash(row) < amount {
            return false;
        }
        let mut budget = self
            .s
            .exchange
            .take()
            .expect("the detailed job has the turn FX budget");
        let first = self.s.journal.records().len();
        for order in orders {
            budget.convert_and_pay(&mut *self.s, order);
        }
        self.s.exchange = Some(budget);
        if self.s.intermediation_rows.contains_key(&a) {
            let links = self.carriage_links(a);
            self.link_carriage_from(first, &links);
        }
        true
    }

    fn premium_orders(&self, a: usize, load: &Load, premium: i64) -> Vec<ExchangePayment> {
        let mut orders = Vec::new();
        for &(owner, value) in &load.owners {
            if !matches!(owner, Account::Group(_) | Account::Facility(_)) {
                continue;
            }
            let share = (i128::from(premium) * i128::from(value) / i128::from(load.own)) as i64;
            if share <= 0 {
                continue;
            }
            orders.push(self.protection_order(a, owner, share));
        }
        orders
    }

    fn protection_order(&self, row: usize, payer: Account, amount: i64) -> ExchangePayment {
        let from = self.carriage_currency(payer);
        let to = self.p.continent[u(self.g.home[row])];
        let funds = job_balance(self.s, payer).unwrap_or(0);
        let fee_rate = Fx::from_raw(self.r.exchange_fee_raw);
        ExchangePayment {
            pair: (from, to),
            payer,
            payee: Self::merchant(row),
            amount: if from == to {
                funds
            } else {
                principal_within(funds, fee_rate)
            },
            destination_limit: amount,
            rate: self.rate(from, to),
            fee_rate,
            fee_payer: FeePayer::Payer,
            kind: TransferKind::InternalFunding,
            turn: self.r.turn,
        }
    }

    fn roll_encounter(
        &mut self,
        a: usize,
        node: i32,
        load: &Load,
        chance: i64,
        insurer: Option<Account>,
    ) {
        let r = self.r;
        if r.encounters_off {
            return;
        }
        let mut rng = DetRandom::for_key(r.seed, r.turn, r.encounter_stream, a as i32, 1);
        if rng.next_fx01().raw() >= chance {
            return;
        }
        self.x.trip_stats[3] += 1;
        if rng.next_int(2) == 0 {
            // [Draft] Stolen coins end up spent where the trip began.
            let stolen = Fx::mul_int_clamped(self.s.cash[a].max(0), r.cash_loss_raw);
            let kind = self.transport_kind(a, TransferKind::Seizure, TransferKind::StolenCash);
            let paid = self.pay_there(a, node, self.household(node), stolen, kind);
            self.x.trip_stats[15] += paid;
            return;
        }
        for i in 0..self.x.rows.len() {
            self.raid_row(a, node, u(self.x.rows[i]));
        }
        self.s.hedge[a] -= Fx::mul_int_clamped(self.s.hedge[a], r.cargo_loss_raw);
        let Some(insurer) = insurer else {
            return;
        };
        // V37: each owner receives the claim on its own lost cargo; entrusted cargo has none.
        let from = self.carriage_currency(insurer);
        for &(owner, value) in &load.owners {
            let claim = Fx::mul_int_clamped(
                Fx::mul_int_clamped(value, r.cargo_loss_raw),
                r.insurance_refund_raw,
            );
            let claim = self.coins_in(claim, self.p.continent[u(node)], from);
            let to = match owner {
                Account::Group(group) => self.g.group_nodes[u(group)],
                Account::Facility(facility) => self.g.facility_nodes[u(facility)],
                _ => self.g.home[a],
            };
            let limit = Limit {
                own: claim,
                local: i64::MAX,
            };
            let fill = self.convert_pay(insurer, from, to, owner, limit, TransferKind::Claim);
            let refund = fill.source + fill.fee;
            let kinds = (DebtKind::Claim, TransferKind::Claim);
            self.accrue_job_debt(a, insurer, owner, (from, claim - refund), kinds);
            self.x.trip_stats[17] += refund;
        }
    }

    /// One good's raid loss, split by units over its contract buckets (plan line 290), taken
    /// lot by lot and recorded under each lot's title, leg and basis.
    fn raid_row(&mut self, a: usize, node: i32, row: usize) {
        let key = (self.s.cargo_holder[row], self.s.cargo_good[row]);
        let quantity = self.s.cargo_quantity[row];
        let lost = Fx::mul_int_raw(i64::from(quantity), self.r.cargo_loss_raw) as i32;
        let buckets: Vec<_> = self
            .s
            .cargo_basis
            .lots(key, quantity)
            .map(|lot| (lot.contract_id(), lot.units))
            .collect();
        let home = self.p.continent[u(self.g.home[a])];
        for award in allocate_raid_loss(lost, buckets) {
            let s = &mut *self.s;
            let lots = s.cargo_basis.take_carriage(
                key,
                &mut s.cargo_quantity[row],
                award.contract,
                award.units,
            );
            // One fact per leg of the contract for this raid.
            let mut legs = [0i32; 2];
            for lot in lots {
                let owner = lot.title().unwrap_or(Self::merchant(a));
                let loss = CarryingLossKey {
                    node,
                    good: key.1,
                    owner,
                    group: self.group_of(owner),
                    currency: lot.basis_currency.unwrap_or(home),
                    cause: CarryingLossCause::RoadTheft,
                };
                legs[usize::from(lot.is_replacement())] += lot.units;
                self.s.cargo_losses.push((loss, lot));
            }
            if let Some(contract) = award.contract {
                self.record_carriage_raid(contract, false, legs[0]);
                self.record_carriage_raid(contract, true, legs[1]);
            }
        }
    }

    /// Who insures a trip and for what premium: the cheapest merchant guild of its ends and the
    /// group's own (U1); without an able one the households of its start, at the `standard`.
    pub(super) fn insurer(
        &self,
        a: usize,
        (node, route): (i32, i32),
        standard: i64,
    ) -> (Account, i64) {
        let ends = [node, self.p.route_to[u(route)]];
        let ends = ends.map(|place| self.p.node_insurer[u(place)]);
        let home = self.p.continent[u(node)];
        let own = self.membership(a);
        let guild = self.p.guild_offers.cheapest(ends, own, |guild| {
            let there = self.carriage_currency(guild.account);
            let rates = (
                self.rate(home, there),
                Fx::from_raw(self.r.exchange_fee_raw),
            );
            there == home
                || crosses(
                    guild.premium(standard),
                    rates,
                    self.exchangeable(home, there),
                )
        });
        guild.map_or((self.household(node), standard), |guild| {
            (guild.account, guild.premium(standard))
        })
    }

    /// The group's own guild; its hired hands and pack carriers pay as anyone does.
    fn membership(&self, a: usize) -> Option<Membership> {
        let guild = self.g.association[a];
        let discount =
            !self.s.intermediation_rows.contains_key(&a) && self.g.vehicle[a] > VEHICLE_PACK;
        let pays_permille = if discount {
            Fx::mul_int_clamped(1_000, self.r.member_premium_raw)
        } else {
            1_000
        };
        (guild >= 0).then_some(Membership {
            guild,
            pays_permille,
        })
    }

    /// Coins of `there` that the exchange can still give for those of `home`.
    fn exchangeable(&self, home: i32, there: i32) -> i64 {
        let budget = self.s.exchange.as_ref();
        let allowed = budget.map_or(0, |budget| budget.available((home, there)));
        let reserve = job_balance(self.s, Account::InternationalReserve(there));
        allowed.min(reserve.unwrap_or(0))
    }
}
