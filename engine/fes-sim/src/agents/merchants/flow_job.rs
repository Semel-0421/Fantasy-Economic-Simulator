//! C# `MerchantFlowJob`: aggregate merchant trade (DEC-003). For every aggregate node, along every
//! route, each good both markets trade moves when the destination price beats the origin's plus
//! the per-unit charge and toll, as a share of the origin's stock within the node's pooled cargo
//! capacity. Nodes, cells and routes run in order; the Burst job runs here as a plain loop.
use crate::agents::credit::{Liens, PaidLot};
use crate::agents::local_rule::toll::TollsTaken;
use crate::agents::regional_guilds::names::carrying::MakersPart;
use crate::agents::regional_guilds::names::law::NameLaw;
use crate::economy::markets::is_sovereign;
use crate::economy::markets::{InventoryBasis, LotBook, LotFill};
use crate::economy::settlement::{adjust_acquisition_tax_basis, inventory_sale_cost};
use crate::economy::sovereign_sales::SovereignPurses;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, GoodsRecord, Journal, Record, TransferKind};
use crate::world::{Levy, RouteTable};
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
    pub parent: &'a [i32],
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
    pub tolls_taken: &'a mut TollsTaken,
}

#[cfg(test)]
mod aggregate_tests;
mod imports;
mod shares;

use shares::Outlet;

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
    pub names: &'a NameLaw,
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
struct TripPay<'a> {
    from: i32,
    to: i32,
    source: usize,
    good: i32,
    price: i64,
    provider: i32,
    wage: i64,
    units: i64,
    dues: &'a Dues,
}

/// What a unit owes on a way.
struct Dues {
    /// The tolls by the place that takes them.
    tolls: Vec<(i32, i64)>,
    /// Those nobody asks for, by the tile where the way enters without a gate.
    untolled: Vec<(u32, i64)>,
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
        (fill, surviving): (&LotFill, i32),
        basis: Option<InventoryBasis>,
    ) -> Option<FlowLoss> {
        let units = fill.units;
        let landed = basis.map(|cost| cost.allocate(surviving, units));
        let owner = key.owner;
        if surviving > 0 {
            assert!(match landed {
                Some(cost) =>
                    self.lots
                        .consign_with_basis(destination, owner, surviving, price, cost),
                None => self.lots.consign_at(destination, owner, surviving, price),
            });
            self.lots.seal_last(destination, fill.mark);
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
                (&fill, surviving),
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

    /// Pays a maker's part as far as the coins go.
    fn pay_maker(
        &mut self,
        part: MakersPart,
        (payer, coins): (Account, &mut i64),
        turn: i32,
        journal: &mut Journal,
    ) {
        let cash = match part.payee() {
            Account::Facility(id) => &mut self.facility_cash[u(id)],
            _ => &mut self.group_cash[u(part.guild)],
        };
        let record = Record {
            payer,
            payee: part.payee(),
            amount: part.coins.min(*coins),
            kind: TransferKind::MakersPart,
            turn,
        };
        journal.transfer_buffered(record, coins, cash);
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
            if self.detail[n] == SimDetail::Detailed as u8 || self.capacity[n] <= 0 {
                continue;
            }
            for outlet in self.share_capacity(n, &ledger.owners) {
                self.flow(&outlet, &mut ledger);
            }
        }
        ledger.losses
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
    fn flow(&mut self, outlet: &Outlet, ledger: &mut Settlement) {
        let Outlet {
            from,
            cell,
            to_cell,
            route,
            per_unit_raw,
            margin_raw,
            ..
        } = *outlet;
        let mut budget = self.route_budget[u(route)];
        let domestic = ledger
            .owners
            .domestic_units(u(cell), self.continent[u(from)]);
        if budget <= 0 || domestic <= 0 {
            return;
        }
        let held = if outlet.cross {
            ledger
                .owners
                .lots
                .units_before(u(cell), ledger.owners.cutoff)
        } else {
            domestic
        };
        let want = self.flow_quantity(outlet, budget, i64::from(held));
        if want <= 0 {
            return;
        }
        let buy = i64::from(self.price[u(cell)]);
        if outlet.cross {
            self.import_owned(
                from,
                cell,
                to_cell,
                route,
                want,
                buy,
                per_unit_raw,
                &mut budget,
                ledger,
            );
        } else {
            self.move_owned(
                from,
                cell,
                to_cell,
                route,
                want,
                buy,
                margin_raw,
                &mut budget,
                ledger,
            );
        }
        self.route_budget[u(route)] = budget;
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
        let dues = self.dues(route, good);
        let toll_per_unit: i64 = dues.tolls.iter().map(|&(_, toll)| toll).sum();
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
                to: self.routes.to[u(route)],
                source,
                good,
                price,
                provider,
                wage: wage_for(i64::from(units)),
                units: i64::from(units),
                dues: &dues,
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
        self.pay_tolls(
            (trip.dues, trip.units),
            buyer,
            &mut balance,
            ledger.turn,
            ledger.journal,
        );
        for fill in fills {
            let worth = i64::from(fill.units) * trip.price;
            let way = (trip.from, trip.to);
            let part = ledger
                .owners
                .names
                .makers_part(fill.mark, buyer, worth, way);
            if let Some(part) = part {
                let turn = ledger.turn;
                let owners = &mut ledger.owners;
                owners.pay_maker(part, (buyer, &mut balance), turn, ledger.journal);
            }
        }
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

    fn pay_tolls(
        &mut self,
        (dues, units): (&Dues, i64),
        payer: Account,
        cash: &mut i64,
        turn: i32,
        journal: &mut Journal,
    ) {
        for &(place, toll) in &dues.tolls {
            self.pay_toll(place, payer, cash, units * toll, turn, journal);
        }
        for &(tile, toll) in &dues.untolled {
            self.tolls_taken.miss(tile, units * toll);
        }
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
        self.tolls_taken.add(node, amount);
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

    /// What a unit owes over a route: each place that takes a share, with the amount in its coin.
    fn dues(&self, route: i32, good: i32) -> Dues {
        let levies = self.routes.levies(u(route));
        let tolls = levies.filter_map(|levy| Some((levy.market, self.levy_on(&levy, good)?)));
        let untolled = self.routes.untolled(u(route)).iter();
        let untolled = untolled.filter_map(|(tile, levy)| Some((*tile, self.levy_on(levy, good)?)));
        Dues {
            tolls: tolls.collect(),
            untolled: untolled.collect(),
        }
    }

    /// What a levy takes of a unit.
    fn levy_on(&self, levy: &Levy, good: i32) -> Option<i64> {
        let category = self.good_category[u(good)];
        let rate = levy.rate(self.tariff, self.surcharge, |node| {
            self.category_specialty[u(node * self.category_count + category)] != 0
        });
        let up = |&node: &i32| Some(self.parent[u(node)]).filter(|&node| node >= 0);
        let mut places = std::iter::successors((rate != 0).then_some(levy.market), up);
        let cell = places.find_map(|node| Some(self.find_cell(node, good)).filter(|&c| c >= 0))?;
        let toll = Fx::mul_int_clamped(i64::from(self.price[u(cell)]), rate);
        Some(toll.max(0))
    }

    /// Units of the outlet's good that go this week with `budget` left on the way and `stock` held.
    fn flow_quantity(&self, outlet: &Outlet, budget: i64, stock: i64) -> i64 {
        let (from, to) = (outlet.from, outlet.to);
        let good = self.cell_good[u(outlet.cell)];
        let share = Fx::round_shift(self.flow_share_raw.wrapping_mul(self.spend_raw[u(from)]));
        let asked = Fx::mul_int_raw(stock, share);
        let mut quantity = earned_units(asked, outlet.margin_raw, outlet.sell);
        let row =
            self.license_row[u(to)] * self.base_good_count + good / QualityGrade::COUNT as i32;
        if self.licensed[u(row)] != 0 {
            quantity = Fx::mul_int_raw(quantity, self.licensed_share_raw);
        }
        if outlet.cross {
            quantity = Fx::mul_int_raw(quantity, self.cross_flow_raw);
        }
        let weight = i64::from(self.good_weight[u(good)]);
        if weight > 0 {
            quantity = quantity.min(budget / weight);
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
