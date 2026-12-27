//! Selling a load (C# `DetailedMerchantJob`: `SellOrCarry`, `ValueHere`, `SellHere`,
//! `SellToHouseholds`, `SellForCoins`, `ClaimCover`, `BuyCover`, `BookSale`,
//! `CountImport`; DEC-093, DEC-097, DEC-098, DEC-099, DEC-124).
use super::job::{u, DetailedJob, SOLD};
use crate::agents::cargo::CargoLot;
use crate::agents::private_banks::lender::cover_seller;
use crate::economy::{markets::InventoryBasis, MarketStore};
use crate::stats::{Account, GoodsRecord, TransferKind};
use fes_core::Fx;

/// What each lot of a load sold to a dealer shares with the others.
struct ResoldLot {
    node: i32,
    cell: usize,
    merchant: Account,
    buyer: Account,
    dealer: i32,
    price: i64,
    /// The group's home continent and the one the dealer trades on.
    continents: (i32, i32),
    good: i32,
    internal: bool,
}

impl DetailedJob<'_> {
    /// Sells here when that beats carrying on, or when the group would not last the trip.
    /// Returns the route to carry the load on, or -1.
    pub(super) fn sell_or_carry(&mut self, a: usize, node: i32) -> i32 {
        self.collect_rows(a);
        if self.x.rows.is_empty() {
            return -1;
        }
        let route = if self.r.weigh_sales {
            self.carry_on(a, node)
        } else {
            -1
        };
        if route < 0 {
            self.sell_here(a, node);
        }
        route
    }

    /// The route to carry the load on when it is worth more there and the group lasts the
    /// trip, or -1 (counting carried-on loads and forced sales).
    fn carry_on(&mut self, a: usize, node: i32) -> i32 {
        let (route, net, trip_cost) = self.best_carry(a, node);
        if route < 0 || net <= self.value_here(a, node) {
            return -1;
        }
        if self.lasts_the_trip(a, route, trip_cost) {
            self.x.trip_stats[6] += 1;
            return route;
        }
        self.x.trip_stats[7] += 1;
        -1
    }

    /// What the load brings here now.
    fn value_here(&self, a: usize, node: i32) -> i64 {
        let licensed = self.holds_licenses(a);
        let Account::Households(house) = self.household(node) else {
            unreachable!()
        };
        let mut household_cash = if self.abroad(a, node) {
            0
        } else {
            self.s.household_cash[u(house)].max(0)
        };
        let mut dealer_cash = self.trader_cash(node);
        let mut value = 0;
        // Units this valuation already consigns per cell, so two rows of a good share the room.
        let mut consigned: Vec<(usize, i64)> = Vec::new();
        for &row in &self.x.rows {
            let good = self.s.cargo_good[u(row)];
            if !licensed && self.needs_license(node, good) {
                continue;
            }
            let cell = self.find_cell(node, good);
            if cell < 0 {
                continue;
            }
            let c = u(cell);
            let price = i64::from(self.p.price[c]);
            if price <= 0 {
                continue;
            }
            let qty = i64::from(self.s.cargo_quantity[u(row)]);
            let home = qty
                .min(self.x.household_need[c])
                .min(household_cash / price);
            household_cash -= home * price;
            value += home * price;
            let ahead = consigned
                .iter()
                .find(|&&(at, _)| at == c)
                .map_or(0, |&(_, n)| n);
            let left = self.consign_units(a, node, cell, qty - home, ahead);
            value += self.x.consign.value(c, ahead, left);
            match consigned.iter_mut().find(|(at, _)| *at == c) {
                Some((_, n)) => *n += left,
                None => consigned.push((c, left)),
            }
            let rest = (home, qty - home - left);
            let offered = self.dealer_value(cell, rest, dealer_cash, ahead + left);
            dealer_cash -= offered;
            value += offered;
        }
        let proceeds = self.earn(a, node, value);
        if self.abroad(a, node) {
            let home = self.p.continent[u(self.g.home[a])];
            proceeds.min(self.s.international[u(home)].max(0))
        } else {
            proceeds
        }
    }

    /// The bank makes up what a sale brings below the part of the guarantee on these units.
    fn claim_cover(&mut self, a: usize, units: i64, carried: i64, proceeds: i64, abroad: bool) {
        if self.s.hedge[a] <= 0 || carried <= 0 {
            return;
        }
        let share = self.s.hedge[a] * units / carried;
        self.s.hedge[a] -= share;
        if abroad || proceeds >= share {
            return;
        }
        let bank = self.s.hedge_bank[a];
        let nation = self.p.banks.nation_of(bank);
        // A row that has moved to another currency since has lost its cover.
        if nation < 0 || self.abroad(a, self.g.group_nodes[u(bank)]) {
            return;
        }
        let place = usize::from(self.p.banks.of_nation(nation)[0] != bank);
        let paid = (share - proceeds).min(self.x.hedge_room[u(nation)][place]);
        if paid <= 0 {
            return;
        }
        let paid = self.pay(
            Account::Group(bank),
            Self::merchant(a),
            paid,
            TransferKind::Claim,
        );
        self.x.hedge_room[u(nation)][place] -= paid;
        self.x.trip_stats[19] += paid;
    }

    /// A group covers a load when the fall it fears, weighed by its loss aversion, is worth more
    /// than the fee (DEC-099).
    pub(super) fn buy_cover(&mut self, a: usize, destination: i32, offer: i64, chance_raw: i64) {
        if self.r.hedge_fee_raw <= 0 || self.s.hedge[a] > 0 || self.abroad(a, destination) {
            return;
        }
        let nation = self.p.node_float[u(self.g.home[a])];
        let Some(&room) = self.x.hedge_room.get(u(nation)) else {
            return;
        };
        let Some(bank) = cover_seller(self.p.banks.of_nation(nation), room) else {
            return;
        };
        let fee = Fx::mul_int_clamped(offer, self.r.hedge_fee_raw);
        if fee <= 0 || self.s.cash[a] < fee {
            return;
        }
        let floor = Fx::mul_int_clamped(offer, self.r.hedge_floor_raw);
        let would_lose =
            offer - Fx::mul_int_clamped(offer, self.r.hedge_fall_raw) < self.s.load_cost[a];
        let aversion = i64::from(self.g.traits.loss_aversion[usize::from(self.g.trait_id[a])]);
        let fear =
            Fx::mul_int_clamped(offer - floor, chance_raw) * if would_lose { aversion } else { 1 };
        if fear <= fee {
            return;
        }
        let fee = self.pay(
            Self::merchant(a),
            Account::Group(bank),
            fee,
            TransferKind::Premium,
        );
        self.s.hedge[a] = floor;
        self.s.hedge_bank[a] = bank;
        self.x.trip_stats[18] += fee;
    }

    fn book_sale(&mut self, a: usize, units: i64, proceeds: i64, carried: &mut i64) {
        let cost = self.s.load_cost[a] * units / *carried;
        self.s.load_cost[a] -= cost;
        *carried -= units;
        if proceeds >= cost {
            return;
        }
        self.x.trip_stats[4] += 1;
        self.x.trip_stats[5] += cost - proceeds;
    }

    /// Whether the group gets there before its oldest debt makes it bankrupt.
    pub(super) fn lasts_the_trip(&self, a: usize, route: i32, trip_cost: i64) -> bool {
        self.s.cash[a] >= trip_cost
            || self.s.debt_age[a] + self.p.route_turns[u(route)] < self.r.bankrupt_weeks
    }

    /// Sells at what the traders here offer, as far as they can pay; unsellable goods stay on board.
    fn sell_here(&mut self, a: usize, node: i32) {
        self.collect_rows(a);
        let mut carried: i64 = self
            .x
            .rows
            .iter()
            .map(|&r| i64::from(self.s.cargo_quantity[u(r)]))
            .sum();
        for i in 0..self.x.rows.len() {
            let row = self.x.rows[i];
            let good = self.s.cargo_good[u(row)];
            if self.needs_license(node, good) && !self.holds_licenses(a) {
                continue;
            }
            let cell = self.find_cell(node, good);
            if cell < 0 {
                continue;
            }
            self.sell_to_households(a, node, row, cell, &mut carried);
            self.consign_for_facilities(a, node, row, cell, &mut carried);
            self.sell_to_dealer(a, node, row, cell, &mut carried);
        }
    }

    /// Leaves units on the shelf under the group's title for the facilities that lack them, when
    /// a consigned unit is worth more than the dealer offers. Not a sale: the lots keep their
    /// cost, and a facility that buys them pays the group in its own weekly run.
    fn consign_for_facilities(
        &mut self,
        a: usize,
        node: i32,
        row: i32,
        cell: i32,
        carried: &mut i64,
    ) {
        let c = u(cell);
        if self.consign_value(a, node, cell) <= self.offer_at(cell) {
            return;
        }
        let units = i64::from(self.s.cargo_quantity[u(row)])
            .min(self.x.consign.units(c))
            .min(i64::from(self.s.lots.consign_room(c)));
        if units <= 0 || *carried <= 0 {
            return;
        }
        let merchant = Self::merchant(a);
        let good = self.s.cargo_good[u(row)];
        for lot in self.take_cargo_at(u(row), units as i32) {
            assert!(self.s.lots.deposit(
                c,
                merchant,
                lot.units,
                self.p.price[c],
                lot.basis,
                lot.basis_currency
            ));
            self.observe_unload(node, good, lot);
        }
        self.s.deposited_owned[c] = self.s.deposited_owned[c].saturating_add(units as i32);
        self.x.consign.take(c, units);
        // The dealer no longer bids for the units the facilities find on the shelf.
        if let Some(bids) = self.x.wholesale_bids.get_mut(&c) {
            bids.yield_facility(units);
        }
        self.x.node_values.invalidate_stop(c);
        let cost = self.s.load_cost[a] * units / *carried;
        self.s.load_cost[a] -= cost;
        *carried -= units;
    }

    fn sell_to_dealer(&mut self, a: usize, node: i32, row: i32, cell: i32, carried: &mut i64) {
        loop {
            let price = self.offer_at(cell);
            if self.sell_for_coins(a, node, row, cell, price, carried) <= 0 {
                break;
            }
        }
    }

    /// DEC-124: households take the necessities they wish for first, at the price, as far as
    /// their cash goes; only at home on the group's continent.
    fn sell_to_households(&mut self, a: usize, node: i32, row: i32, cell: i32, carried: &mut i64) {
        let price = i64::from(self.p.price[u(cell)]);
        let need = self.x.household_need[u(cell)];
        if need <= 0 || price <= 0 || self.abroad(a, node) {
            return;
        }
        let quantity = i64::from(self.s.cargo_quantity[u(row)]);
        let household = self.household(node);
        let Account::Households(cash_node) = household else {
            unreachable!()
        };
        let units = quantity
            .min(need)
            .min(self.s.household_cash[u(cash_node)].max(0) / price);
        if units <= 0 {
            return;
        }
        let merchant = Self::merchant(a);
        let paid = self.pay(household, merchant, units * price, TransferKind::Purchase);
        let good = self.s.cargo_good[u(row)];
        let continent = self.p.continent[u(node)];
        let group = self.group_of(merchant);
        for lot in self.take_cargo_at(u(row), units as i32) {
            self.observe_unload(node, good, lot);
            if let Some(group) = group {
                self.s
                    .journal
                    .note_external_inventory(group, continent, lot.basis);
            }
            let units = i64::from(lot.units);
            self.goods(merchant, household, good, units, units * price);
        }
        self.s.household_deliveries.push((node, good, units));
        self.x.household_need[u(cell)] -= units;
        self.x.node_values.invalidate_stop(u(cell));
        if let Some(room) = self.x.resale_room.get_mut(&u(cell)) {
            *room = room.saturating_sub(units as i32).max(0);
        }
        if let Some(bids) = self.x.wholesale_bids.get_mut(&u(cell)) {
            bids.record_fill(units);
        }
        let grown = i64::from(self.s.home_grown[u(cell)]) + units;
        self.s.home_grown[u(cell)] = MarketStore::clamp_to_non_negative_int(grown);
        self.count_import(a, node, paid);
        self.x.trip_stats[SOLD] += paid;
        self.claim_cover(a, units, *carried, paid, false);
        self.book_sale(a, units, paid, carried);
    }

    pub(super) fn sell_for_coins(
        &mut self,
        a: usize,
        node: i32,
        row: i32,
        cell: i32,
        price: i64,
        carried: &mut i64,
    ) -> i64 {
        let c = u(cell);
        if price <= 0
            || (!self.x.wholesale_bids.contains_key(&c) && price >= i64::from(self.p.price[c]))
        {
            return 0;
        }
        let dealer = self.p.dealer[u(node)];
        if dealer < 0 {
            return 0;
        }
        let cash = self.trader_cash(node);
        let capacity =
            i64::from(self.s.cargo_quantity[u(row)]).min(i64::from(self.s.lots.consign_room(c)));
        let mut units = if let Some(bids) = self.x.wholesale_bids.get(&c) {
            let fill = bids.quote(capacity, cash);
            if fill.price != price {
                return 0;
            }
            fill.units
        } else {
            capacity
                .min(cash / price)
                .min(i64::from(*self.x.resale_room.get(&c).unwrap_or(&0)))
        };
        let abroad = self.abroad(a, node);
        let home = self.p.continent[u(self.g.home[a])];
        // Apply the same rounded quote to every candidate when the paying reserve is short.
        if abroad {
            let bank = self.s.international[u(home)].max(0);
            units = crate::economy::settlement::funded_units(units, |q| {
                self.earn(a, node, q * price) <= bank
            });
        }
        let mut proceeds = self.earn(a, node, units * price);
        if units <= 0 || proceeds <= 0 {
            return 0;
        }
        let buyer = Account::Group(dealer);
        self.s.deposited_owned[c] = self.s.deposited_owned[c].saturating_add(units as i32);
        if let Some(bids) = self.x.wholesale_bids.get_mut(&c) {
            // Units the dealer takes for the facilities are no longer lacked on the shelf.
            let for_facilities = bids.facility_part(units);
            bids.record_fill(units);
            self.x.consign.take(c, for_facilities);
            self.x.node_values.invalidate_stop(c);
        } else if let Some(room) = self.x.resale_room.get_mut(&c) {
            *room -= units as i32;
        }
        let merchant = Self::merchant(a);
        let here = self.p.continent[u(node)];
        if abroad {
            self.pay_resale_abroad(buyer, merchant, (here, home), (units * price, proceeds));
        } else {
            proceeds = self.pay(buyer, merchant, units * price, TransferKind::Purchase);
        }
        let ctx = ResoldLot {
            node,
            cell: c,
            merchant,
            buyer,
            dealer,
            price,
            continents: (home, here),
            good: self.s.cargo_good[u(row)],
            internal: self.group_of(merchant) == Some(dealer),
        };
        for lot in self.take_cargo_at(u(row), units as i32) {
            self.settle_resold_lot(lot, &ctx);
        }
        self.count_import(a, node, units * price);
        self.x.trip_stats[SOLD] += proceeds;
        self.claim_cover(a, units, *carried, proceeds, abroad);
        self.book_sale(a, units, proceeds, carried);
        units
    }

    /// Pays a resale across continents through the international reserves of both.
    fn pay_resale_abroad(
        &mut self,
        buyer: Account,
        merchant: Account,
        (here, home): (i32, i32),
        (gross_paid, proceeds): (i64, i64),
    ) {
        let first = self.s.journal.records().len();
        let paid = self.pay(
            buyer,
            Account::InternationalReserve(here),
            gross_paid,
            TransferKind::Purchase,
        );
        assert_eq!(paid, gross_paid);
        let net = self.pay(
            Account::InternationalReserve(home),
            merchant,
            proceeds,
            TransferKind::Purchase,
        );
        assert_eq!(net, proceeds);
        let gross = self.coins_in(gross_paid, here, home);
        self.s
            .journal
            .link_resale(here, home, first, gross - proceeds);
    }

    fn settle_resold_lot(&mut self, lot: CargoLot, ctx: &ResoldLot) {
        let (home, here) = ctx.continents;
        let units = i64::from(lot.units);
        let book = units * ctx.price;
        let basis = if ctx.internal {
            lot.basis
                .map(|prior| self.resold_group_basis(prior, ctx, book))
        } else {
            Some(InventoryBasis {
                book,
                group: None,
                tax: None,
            })
        };
        let basis = self.acquisition_tax_basis(ctx.merchant, ctx.buyer, book, basis);
        let price = self.p.price[ctx.cell];
        assert!(match basis {
            Some(basis) => self
                .s
                .lots
                .consign_with_basis(ctx.cell, ctx.buyer, lot.units, price, basis),
            None => self
                .s
                .lots
                .consign_at(ctx.cell, ctx.buyer, lot.units, price),
        });
        self.observe_unload(ctx.node, ctx.good, lot);
        self.note_inventory_sale_cost(ctx.merchant, ctx.buyer, home, lot.basis);
        self.s.journal.record_goods_in_currency(
            GoodsRecord {
                seller: ctx.merchant,
                buyer: ctx.buyer,
                good: ctx.good,
                qty: units,
                value: book,
                turn: self.r.turn,
            },
            here,
        );
    }

    /// The basis of a lot the group sells to its own dealer: its cost, converted to the dealer's coins.
    fn resold_group_basis(
        &self,
        prior: InventoryBasis,
        ctx: &ResoldLot,
        book: i64,
    ) -> InventoryBasis {
        let (home, here) = ctx.continents;
        let dealer = ctx.dealer;
        let Some(prior_book) = prior.book_cost() else {
            return prior.carry_tax_only(dealer, self.rate(home, here), 0);
        };
        let cost = prior
            .group
            .filter(|&(group, _)| group == dealer)
            .map_or(prior_book, |(_, cost)| cost);
        let converted = self.coins_in(cost, home, here);
        InventoryBasis {
            book,
            group: Some((dealer, converted)),
            tax: prior.carried_tax(dealer, cost, converted, 0),
        }
    }

    /// A sale to traders outside the group's home nation is their import.
    fn count_import(&mut self, a: usize, node: i32, paid: i64) {
        let payer = self.p.node_float[u(node)];
        if payer != self.p.node_float[u(self.g.home[a])] {
            self.s.imports[u(payer)] += paid;
        }
    }
}
