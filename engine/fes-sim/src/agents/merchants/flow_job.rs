//! C# `MerchantFlowJob`: aggregate merchant trade (DEC-003). For every aggregate node, along every
//! route, each good both markets trade moves when the destination price beats the origin's plus
//! the per-unit charge and toll, as a share of the origin's stock within the node's pooled cargo
//! capacity. Nodes, cells and routes run in order; the Burst job runs here as a plain loop.
use crate::agents::credit::{Liens, PaidLot};
use crate::economy::markets::is_sovereign;
use crate::economy::markets::{InventoryBasis, LotBook, LotFill};
use crate::economy::settlement::{adjust_acquisition_tax_basis, inventory_sale_cost};
use crate::economy::sovereign_sales::SovereignPurses;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, GoodsRecord, Journal, Record, TransferKind};
use crate::world::{arrival_levies_apply, RouteTable};
use fes_core::{Fx, QualityGrade, SimDetail};

pub(super) fn road_loss_raw(expected: i64, vehicle_danger: i64) -> i64 {
    Fx::round_shift(expected.wrapping_mul(vehicle_danger))
}

/// The flow job's inputs and outputs, as slices of the C# job's arrays.
pub struct FlowJob<'a> {
    pub category_count: i32,
    pub flow_share_raw: i64,
    pub licensed_share_raw: i64,
    pub base_good_count: i32,
    /// Share of the normal flow between continents (raw Fx); zero is none.
    pub cross_flow_raw: i64,
    pub continent_count: i32,
    pub coin_rate: &'a [i64],
    pub exchange_fee_raw: i64,
    pub international: &'a mut [i64],
    pub national: &'a mut [i64],
    /// Share of a flow's margin the traders pay as wages at the origin (raw Fx, DEC-098).
    pub wage_raw: i64,
    pub household_cash: &'a mut [i64],
    pub detail: &'a [u8],
    pub continent: &'a [i32],
    pub capacity: &'a [i64],
    pub spend_raw: &'a [i64],
    pub min_margin_raw: &'a [i64],
    pub vehicle_unit_raw: &'a [i64],
    pub vehicle_danger_raw: &'a [i64],
    pub category_specialty: &'a [u8],
    pub tariff: &'a [i64],
    pub surcharge: &'a [i64],
    pub out_start: &'a [i32],
    pub out_count: &'a [i32],
    pub route_index: &'a [i32],
    pub routes: &'a RouteTable,
    pub route_cost_raw: &'a [i64],
    pub route_budget: &'a mut [i64],
    pub route_expected_loss: &'a [i64],
    pub cell_start: &'a [i32],
    pub cell_count: &'a [i32],
    pub cell_good: &'a [i32],
    pub good_category: &'a [i32],
    pub good_weight: &'a [i32],
    pub license_row: &'a [i32],
    pub licensed: &'a [u8],
    pub price: &'a [i32],
    pub node_float: &'a [i32],
    pub imports: &'a mut [i64],
}

#[cfg(test)]
mod aggregate_tests;
mod imports;

fn u(i: i32) -> usize {
    i as usize
}

/// The part of `units` that goes by a margin's part of the price it sells at.
fn earned_units(units: i64, margin_raw: i64, sell: i64) -> i64 {
    let price_raw = i128::from(sell) << Fx::FRACTION_BITS;
    (i128::from(units) * i128::from(margin_raw) / price_raw) as i64
}

pub struct OwnedFlow<'a> {
    pub lots: &'a mut LotBook,
    pub cutoff: u64,
    pub sold: &'a mut [i32],
    pub deposited: &'a mut [i32],
    pub carriers: &'a mut [Vec<(usize, i64)>],
    pub merchant_cash: &'a mut [i64],
    pub merchant_home: &'a [i32],
    pub facility_cash: &'a mut [i64],
    pub group_cash: &'a mut [i64],
    pub liens: &'a mut Liens,
    pub player_cash: &'a mut [i64],
    pub merchant_group: &'a [i32],
    pub facility_group: &'a [i32],
    pub sovereign: &'a mut SovereignPurses,
}

struct Settlement<'a> {
    owners: OwnedFlow<'a>,
    journal: &'a mut Journal,
    turn: i32,
    household_core: Option<&'a [i32]>,
    in_company_tax: &'a dyn Fn(Account, i32) -> bool,
    may_buy: &'a dyn Fn(usize) -> bool,
    losses: Vec<FlowLoss>,
}

/// What one carrier's trip pays for out of its cash.
struct TripPay {
    from: i32,
    source: usize,
    good: i32,
    price: i64,
    provider: i32,
    to: i32,
    wage: i64,
    toll: i64,
}

/// What one carrier's trip puts down at the destination market.
struct Landing {
    source: usize,
    destination: usize,
    destination_price: i32,
    price: i64,
    units: i32,
    arrived: i32,
    charges: i64,
}

type FlowLoss = (CarryingLossKey, i64, Option<InventoryBasis>);

impl OwnedFlow<'_> {
    /// A sovereign owner sells here when its seat lies on the continent `coin` names.
    fn sells_here(&self, owner: Account, coin: i32) -> bool {
        !is_sovereign(owner) || self.sovereign.continent(owner) == Some(coin)
    }

    /// Units on offer to the domestic flow at `cell` before the arrival cutoff.
    fn domestic_units(&self, cell: usize, coin: i32) -> i32 {
        self.lots
            .open_units_before(cell, self.cutoff, |owner| self.sells_here(owner, coin))
    }

    fn group_of(&self, owner: Account) -> Option<i32> {
        match owner {
            Account::Merchant(id) => self.merchant_group.get(u(id)).copied(),
            Account::Facility(id) => self.facility_group.get(u(id)).copied(),
            Account::Group(id) => Some(id),
            _ => None,
        }
        .filter(|&group| group >= 0)
    }

    fn acquired_basis(
        &self,
        buyer: Account,
        fill: LotFill,
        book: i64,
        extra: i64,
        origin_rate: Fx,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> Option<InventoryBasis> {
        let shared_group = self
            .group_of(buyer)
            .filter(|g| Some(*g) == self.group_of(fill.owner));
        let company = |actor| {
            shared_group
                .filter(|&group| in_company_tax(actor, group))
                .map(Account::Group)
        };
        let book = book.saturating_add(extra);
        let (group_basis, tax) = match shared_group {
            Some(group) => {
                let prior = fill
                    .basis
                    .unwrap_or_else(|| InventoryBasis::tax_only(group, 0));
                let Some(prior_book) = prior.book_cost() else {
                    let carried = in_company_tax(buyer, group)
                        .then(|| prior.carry_tax_only(group, origin_rate, extra));
                    return adjust_acquisition_tax_basis(
                        carried,
                        book,
                        company(fill.owner),
                        company(buyer),
                    );
                };
                let cost = prior
                    .group
                    .filter(|&(owner, _)| owner == group)
                    .map_or(prior_book, |(_, cost)| cost);
                let converted = origin_rate.mul_int(cost);
                (
                    Some((group, converted.saturating_add(extra))),
                    prior.carried_tax(group, cost, converted, extra),
                )
            }
            None => (None, None),
        };
        let basis = InventoryBasis {
            book,
            group: group_basis,
            tax,
        };
        adjust_acquisition_tax_basis(Some(basis), book, company(fill.owner), company(buyer))
    }

    fn road_loss_key(
        &self,
        owner: Account,
        node: i32,
        good: i32,
        currency: i32,
    ) -> CarryingLossKey {
        CarryingLossKey {
            group: self.group_of(owner),
            node,
            good,
            owner,
            currency,
            cause: CarryingLossCause::RoadTheft,
        }
    }

    fn land_fill(
        &mut self,
        destination: usize,
        price: i32,
        key: CarryingLossKey,
        units: i32,
        surviving: i32,
        basis: Option<InventoryBasis>,
    ) -> Option<FlowLoss> {
        let landed = basis.map(|cost| cost.allocate(surviving, units));
        let owner = key.owner;
        if surviving > 0 {
            assert!(match landed {
                Some(cost) =>
                    self.lots
                        .consign_with_basis(destination, owner, surviving, price, cost),
                None => self.lots.consign_at(destination, owner, surviving, price),
            });
        }
        let lost = units - surviving;
        if lost == 0 {
            return None;
        }
        // The lost units retain the remainder of the split basis.
        let lost_basis = basis.zip(landed).map(|(mut cost, kept)| {
            cost.subtract(kept);
            cost
        });
        Some((key, i64::from(lost), lost_basis))
    }

    /// Lands the carried fills at the destination, the road's charges split over them in order.
    fn land_fills(
        &mut self,
        fills: Vec<LotFill>,
        buyer: Account,
        key: CarryingLossKey,
        landing: &Landing,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        losses: &mut Vec<FlowLoss>,
    ) {
        let Landing {
            units,
            arrived,
            charges,
            ..
        } = *landing;
        let share = |prefix: i32| -> i64 {
            (i128::from(charges) * i128::from(prefix) / i128::from(units)) as i64
        };
        let mut prefix = 0;
        for fill in fills {
            let surviving = fill.units.min((arrived - prefix).max(0));
            let extra = share(prefix + fill.units) - share(prefix);
            prefix += fill.units;
            let basis = self.acquired_basis(
                buyer,
                fill,
                landing.price * i64::from(fill.units),
                extra,
                Fx::ONE,
                in_company_tax,
            );
            losses.extend(self.land_fill(
                landing.destination,
                landing.destination_price,
                key,
                fill.units,
                surviving,
                basis,
            ));
        }
        self.sold[landing.source] = self.sold[landing.source].saturating_add(units);
        self.deposited[landing.destination] =
            self.deposited[landing.destination].saturating_add(arrived);
    }

    fn domestic_quote(
        &self,
        carrier: usize,
        source: usize,
        max: i64,
        landed_price: i64,
        wage: Fx,
        coin: i32,
    ) -> Vec<crate::economy::markets::LotFill> {
        let funded =
            domestic_affordable(self.merchant_cash[carrier].max(0), max, landed_price, wage);
        self.lots.quote_open_before(
            source,
            Account::Merchant(carrier as i32),
            funded,
            self.cutoff,
            |owner| self.sells_here(owner, coin),
        )
    }

    /// Pays the bills on a sold lot out of what its seller, a facility or a merchant, received.
    fn settle_liens(&mut self, seller: Account, lot: PaidLot, journal: &mut Journal, turn: i32) {
        self.liens.note(seller, lot);
        let cash = match seller {
            Account::Facility(id) => &mut self.facility_cash[u(id)],
            Account::Merchant(id) => &mut self.merchant_cash[u(id)],
            _ => return,
        };
        self.liens.settle(
            self.lots,
            lot,
            journal,
            (seller, turn),
            (cash, self.group_cash),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn pay_sellers(
        &mut self,
        market: i32,
        source: usize,
        fills: &[crate::economy::markets::LotFill],
        buyer: Account,
        payer: Account,
        balance: &mut i64,
        households: &mut [i64],
        national: &mut [i64],
        price: i64,
        good: i32,
        coin: i32,
        turn: i32,
        journal: &mut Journal,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) {
        assert!(self.lots.consume(source, fills));
        for fill in fills {
            let payee = match fill.owner {
                Account::Facility(id) => &mut self.facility_cash[u(id)],
                Account::Households(id) => &mut households[u(id)],
                Account::Merchant(id) => &mut self.merchant_cash[u(id)],
                Account::Group(id) => &mut self.group_cash[u(id)],
                Account::Player(id) => &mut self.player_cash[u(id)],
                Account::Noble(id) => self.sovereign.noble_cash(id),
                Account::CrownPurse(id) => self.sovereign.crown_cash(id),
                Account::BankReserve(id) => &mut national[u(id)],
                _ => unreachable!("market lot owner"),
            };
            let amount = price * i64::from(fill.units);
            let entry = Record {
                payer,
                payee: fill.owner,
                amount,
                kind: TransferKind::Purchase,
                turn,
            };
            assert_eq!(journal.transfer_buffered(entry, balance, payee), amount);
            self.sovereign.paid(fill.owner, amount);
            self.settle_liens(
                fill.owner,
                PaidLot::whole(source, fill, amount),
                journal,
                turn,
            );
            let sale = GoodsRecord {
                seller: fill.owner,
                buyer,
                good,
                qty: i64::from(fill.units),
                value: amount,
                turn,
            };
            journal.record_consignment_sale(market, sale, amount, 0);
            let groups = (self.group_of(fill.owner), self.group_of(buyer));
            if let Some((group, basis)) =
                inventory_sale_cost(fill.owner, buyer, groups, fill.basis, in_company_tax)
            {
                journal.note_external_inventory(group, coin, Some(basis));
            }
            journal.record_goods_in_currency(sale, coin);
            if matches!(fill.owner, Account::Player(_)) && amount > 0 {
                journal.note_player_sale_costs([(sale.qty, fill.sale_cost())]);
            }
        }
    }
}

impl FlowJob<'_> {
    pub fn execute_recording(
        &mut self,
        journal: &mut Journal,
        turn: i32,
        household_core: Option<&[i32]>,
        owners: OwnedFlow<'_>,
    ) {
        self.execute_with_losses(
            journal,
            turn,
            household_core,
            &|_, _| false,
            &|_| true,
            owners,
        );
    }

    pub(super) fn execute_with_losses(
        &mut self,
        journal: &mut Journal,
        turn: i32,
        household_core: Option<&[i32]>,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        may_buy: &dyn Fn(usize) -> bool,
        owners: OwnedFlow<'_>,
    ) -> Vec<FlowLoss> {
        let mut ledger = Settlement {
            owners,
            journal,
            turn,
            household_core,
            in_company_tax,
            may_buy,
            losses: Vec::new(),
        };
        for n in 0..self.detail.len() {
            if self.detail[n] == SimDetail::Detailed as u8
                || self.capacity[n] <= 0
                || !self.share_capacity(n)
            {
                continue;
            }
            let start = self.cell_start[n];
            for c in start..start + self.cell_count[n] {
                self.move_cell(n, c, &mut ledger);
            }
        }
        ledger.losses
    }

    /// Each route open to the node's groups gets its part of their capacity, less the longer it
    /// takes. False when none is open.
    fn share_capacity(&mut self, n: usize) -> bool {
        let first = u(self.out_start[n]);
        let last = first + u(self.out_count[n]);
        let routes = (first..last)
            .filter(|&k| {
                self.cross_flow_raw > 0
                    || self.continent[u(self.routes.to[u(self.route_index[k])])]
                        == self.continent[n]
            })
            .count() as i64;
        if routes == 0 {
            return false;
        }
        for k in first..last {
            let r = u(self.route_index[k]);
            let cross = self.continent[u(self.routes.to[r])] != self.continent[n];
            self.route_budget[r] = if self.cross_flow_raw <= 0 && cross {
                0
            } else {
                self.capacity[n] / (routes * i64::from(self.routes.travel_turns[r].max(1)))
            };
        }
        true
    }

    fn move_cell(&mut self, n: usize, c: i32, ledger: &mut Settlement) {
        let first = u(self.out_start[n]);
        let last = first + u(self.out_count[n]);
        let mut k = first;
        let coin = self.continent[n];
        while k < last && ledger.owners.domestic_units(u(c), coin) > 0 {
            let r = self.route_index[k];
            k += 1;
            if self.route_budget[u(r)] <= 0 {
                continue;
            }
            let to_cell = self.find_cell(self.routes.to[u(r)], self.cell_good[u(c)]);
            if to_cell < 0 {
                continue;
            }
            let mut budget = self.route_budget[u(r)];
            self.flow(n as i32, c, to_cell, r, &mut budget, ledger);
            self.route_budget[u(r)] = budget;
        }
    }

    fn find_cell(&self, market: i32, good: i32) -> i32 {
        let mut lo = self.cell_start[u(market)];
        let mut hi = lo + self.cell_count[u(market)] - 1;
        while lo <= hi {
            let mid = (lo + hi) >> 1;
            let g = self.cell_good[u(mid)];
            if g == good {
                return mid;
            }
            if g < good {
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        -1
    }

    /// C# `Move`.
    fn flow(
        &mut self,
        from: i32,
        from_cell: i32,
        to_cell: i32,
        r: i32,
        budget: &mut i64,
        ledger: &mut Settlement,
    ) {
        let to = self.routes.to[u(r)];
        let good = self.cell_good[u(from_cell)];
        let cross = self.continent[u(from)] != self.continent[u(to)];
        let sell = self.in_origin_coin(from, to, i64::from(self.price[u(to_cell)]));
        if cross && sell <= 0 {
            return;
        }
        let buy = i64::from(self.price[u(from_cell)]);
        let vehicle = self.vehicle_unit_raw[u(from)];
        let per_unit_raw = Fx::round_shift(self.route_cost_raw[u(r)].wrapping_mul(vehicle));
        let toll = Fx::mul_int_clamped(sell, self.toll_rate_by(r, good));
        let margin_raw = ((sell - buy - toll) << Fx::FRACTION_BITS) - per_unit_raw;
        if margin_raw <= 0 || margin_raw < self.min_margin_raw[u(from)] * buy {
            return;
        }
        if buy <= 0 || from_cell == to_cell {
            return;
        }
        let held = if cross {
            ledger
                .owners
                .lots
                .units_before(u(from_cell), ledger.owners.cutoff)
        } else {
            ledger
                .owners
                .domestic_units(u(from_cell), self.continent[u(from)])
        };
        let want = self.flow_quantity(
            from,
            from_cell,
            to,
            sell,
            margin_raw,
            *budget,
            i64::from(held),
        );
        if want > 0 {
            if cross {
                self.import_owned(
                    from,
                    from_cell,
                    to_cell,
                    r,
                    want,
                    buy,
                    per_unit_raw,
                    budget,
                    ledger,
                );
            } else {
                self.move_owned(
                    from, from_cell, to_cell, r, want, buy, margin_raw, budget, ledger,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn move_owned(
        &mut self,
        from: i32,
        from_cell: i32,
        to_cell: i32,
        route: i32,
        mut want: i64,
        price: i64,
        margin_raw: i64,
        budget: &mut i64,
        ledger: &mut Settlement,
    ) {
        let n = u(from);
        let source = u(from_cell);
        let destination = u(to_cell);
        let good = self.cell_good[source];
        let weight = i64::from(self.good_weight[u(good)]);
        let to = self.routes.to[u(route)];
        let there = i64::from(self.price[destination]);
        let toll_per_unit = Fx::mul_int_clamped(there, self.toll_rate_by(route, good)).max(0);
        let provider = ledger.household_core.map_or(from, |core| core[n]);
        let road_loss = self.route_expected_loss[u(route)];
        let danger = self.vehicle_danger_raw[n];
        let loss_raw = road_loss_raw(road_loss, danger);
        let wage_per_unit = Fx::from_raw(margin_raw) * Fx::from_raw(self.wage_raw);
        let wage_for = |units| wage_per_unit.mul_int(units).max(0);
        for i in 0..ledger.owners.carriers[n].len() {
            let (carrier, room) = ledger.owners.carriers[n][i];
            if !(ledger.may_buy)(carrier)
                || self.continent[u(ledger.owners.merchant_home[carrier])] != self.continent[n]
            {
                continue;
            }
            let buyer = Account::Merchant(carrier as i32);
            let max = want
                .min(i64::from(ledger.owners.lots.consign_room(destination)))
                .min(if weight > 0 { room / weight } else { want });
            let fills = ledger.owners.domestic_quote(
                carrier,
                source,
                max,
                price + toll_per_unit,
                wage_per_unit,
                self.continent[n],
            );
            let units: i32 = fills.iter().map(|f| f.units).sum();
            if units == 0 {
                continue;
            }
            let arrived = units
                - Fx::mul_int_raw(i64::from(units), loss_raw).clamp(0, i64::from(units)) as i32;
            let trip = TripPay {
                from,
                source,
                good,
                price,
                provider,
                to,
                wage: wage_for(i64::from(units)),
                toll: i64::from(units) * toll_per_unit,
            };
            self.pay_trip(ledger, carrier, &fills, &trip);
            let landing = Landing {
                source,
                destination,
                destination_price: self.price[destination],
                price,
                units,
                arrived,
                charges: wage_for(i64::from(units)) + i64::from(units) * toll_per_unit,
            };
            let key = ledger
                .owners
                .road_loss_key(buyer, from, good, self.continent[n]);
            ledger.owners.land_fills(
                fills,
                buyer,
                key,
                &landing,
                ledger.in_company_tax,
                &mut ledger.losses,
            );
            let used = i64::from(units) * weight;
            *budget -= used;
            ledger.owners.carriers[n][i].1 -= used;
            want -= i64::from(units);
            if want == 0 {
                break;
            }
        }
    }

    /// Pays the sellers of the carrier's fills, the freight wage and the road toll from its cash.
    fn pay_trip(
        &mut self,
        ledger: &mut Settlement,
        carrier: usize,
        fills: &[LotFill],
        trip: &TripPay,
    ) {
        let buyer = Account::Merchant(carrier as i32);
        let mut balance = std::mem::take(&mut ledger.owners.merchant_cash[carrier]);
        ledger.owners.pay_sellers(
            trip.from,
            trip.source,
            fills,
            buyer,
            buyer,
            &mut balance,
            self.household_cash,
            self.national,
            trip.price,
            trip.good,
            self.continent[u(trip.from)],
            ledger.turn,
            ledger.journal,
            ledger.in_company_tax,
        );
        self.pay_freight_wage(
            buyer,
            &mut balance,
            trip.provider,
            trip.wage,
            ledger.turn,
            ledger.journal,
        );
        self.pay_toll(
            trip.to,
            buyer,
            &mut balance,
            trip.toll,
            ledger.turn,
            ledger.journal,
        );
        ledger.owners.merchant_cash[carrier] = balance;
    }

    fn pay_freight_wage(
        &mut self,
        payer: Account,
        balance: &mut i64,
        provider: i32,
        wage: i64,
        turn: i32,
        journal: &mut Journal,
    ) {
        journal.transfer_buffered(
            Record {
                payer,
                payee: Account::Households(provider),
                amount: wage,
                kind: TransferKind::Wage,
                turn,
            },
            balance,
            &mut self.household_cash[u(provider)],
        );
    }

    fn pay_toll(
        &mut self,
        node: i32,
        payer: Account,
        cash: &mut i64,
        amount: i64,
        turn: i32,
        journal: &mut Journal,
    ) {
        if amount == 0 {
            return;
        }
        let purse = self.node_float[u(node)];
        let coin = self.continent[u(node)];
        let (payee, reserve) = if u(purse) < self.national.len() {
            (Account::BankReserve(purse), &mut self.national[u(purse)])
        } else {
            (
                Account::InternationalReserve(coin),
                &mut self.international[u(coin)],
            )
        };
        let record = Record {
            payer,
            payee,
            amount,
            kind: TransferKind::ShipperToll,
            turn,
        };
        assert_eq!(journal.transfer_buffered(record, cash, reserve), amount);
    }

    /// A destination price in the origin's coin after the exchange fee.
    fn in_origin_coin(&self, from: i32, to: i32, price: i64) -> i64 {
        let (from_coin, to_coin) = (self.continent[u(from)], self.continent[u(to)]);
        if from_coin == to_coin {
            return price;
        }
        let value = Fx::mul_int_clamped(
            price,
            self.coin_rate[u(to_coin * self.continent_count + from_coin)],
        );
        value - Fx::mul_int_clamped(value, self.exchange_fee_raw)
    }

    /// The toll rate at the end of a route, for goods arriving by it.
    fn toll_rate_by(&self, route: i32, good: i32) -> i64 {
        if !arrival_levies_apply(self.routes, u(route)) {
            return 0;
        }
        let to = self.routes.to[u(route)];
        let mut rate = self.tariff[u(to)];
        let category = self.good_category[u(good)];
        if self.category_specialty[u(to * self.category_count + category)] != 0 {
            rate += self.surcharge[u(to)];
        }
        rate
    }

    #[allow(clippy::too_many_arguments)]
    fn flow_quantity(
        &self,
        from: i32,
        from_cell: i32,
        to: i32,
        sell: i64,
        margin_raw: i64,
        budget: i64,
        stock: i64,
    ) -> i64 {
        let good = self.cell_good[u(from_cell)];
        let share = Fx::round_shift(self.flow_share_raw.wrapping_mul(self.spend_raw[u(from)]));
        let mut quantity = earned_units(Fx::mul_int_raw(stock, share), margin_raw, sell);
        let row =
            self.license_row[u(to)] * self.base_good_count + good / QualityGrade::COUNT as i32;
        if self.licensed[u(row)] != 0 {
            quantity = Fx::mul_int_raw(quantity, self.licensed_share_raw);
        }
        let weight = i64::from(self.good_weight[u(good)]);
        if weight > 0 {
            quantity = quantity.min(budget / weight);
        }
        if self.continent[u(from)] != self.continent[u(to)] {
            quantity = Fx::mul_int_raw(quantity, self.cross_flow_raw);
        }
        quantity.min(stock) // good vehicles can ask for more than there is
    }
}

fn domestic_affordable(cash: i64, max: i64, landed_price: i64, wage_per_unit: Fx) -> i32 {
    let unit_raw =
        (i128::from(landed_price) << Fx::FRACTION_BITS) + i128::from(wage_per_unit.raw().max(0));

    ((i128::from(cash) * i128::from(Fx::ONE_RAW) + i128::from(Fx::ONE_RAW / 2) - 1) / unit_raw)
        .min(i128::from(max))
        .max(0) as i32
}
