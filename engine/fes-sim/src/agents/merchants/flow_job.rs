//! C# `MerchantFlowJob`: aggregate merchant trade (DEC-003). For every aggregate node, along every
//! route, each good both markets trade moves when the destination price beats the origin's plus
//! the per-unit charge and toll, as a share of the origin's stock within the node's pooled cargo
//! capacity. Nodes, cells and routes run in order; the Burst job runs here as a plain loop.
use crate::economy::markets::{InventoryBasis, LotBook, LotFill};
use crate::stats::{Account, GoodsRecord, Journal, Record, TransferKind};
use fes_core::{Fx, QualityGrade, SimDetail};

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
    pub route_to: &'a [i32],
    pub route_turns: &'a [i32],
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

mod imports;

fn u(i: i32) -> usize {
    i as usize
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
    pub player_cash: &'a mut [i64],
    pub merchant_group: &'a [i32],
    pub facility_group: &'a [i32],
}

struct DomesticRoute {
    from: i32,
    source: usize,
    good: i32,
    provider: i32,
    to: i32,
    wage_per_unit: Fx,
    toll_per_unit: i64,
    turn: i32,
}

struct DomesticShipment {
    buyer: Account,
    destination: usize,
    price: i64,
    units: i32,
    arrived: i32,
}

impl FlowJob<'_> {
    fn settle_domestic(
        &mut self,
        route: &DomesticRoute,
        owners: &mut OwnedFlow<'_>,
        carrier: usize,
        shipment: DomesticShipment,
        fills: Vec<LotFill>,
        journal: &mut Journal,
    ) {
        let DomesticRoute {
            from,
            source,
            good,
            provider,
            to,
            wage_per_unit,
            toll_per_unit,
            turn,
        } = *route;
        let DomesticShipment {
            buyer,
            price,
            units,
            ..
        } = shipment;
        let wage_for = |units| wage_per_unit.mul_int(units).max(0);
        let mut balance = std::mem::take(&mut owners.merchant_cash[carrier]);
        owners.pay_sellers(
            from,
            source,
            &fills,
            buyer,
            buyer,
            &mut balance,
            self.household_cash,
            price,
            good,
            self.continent[u(from)],
            turn,
            journal,
        );
        self.pay_freight_wage(
            buyer,
            &mut balance,
            provider,
            wage_for(i64::from(units)),
            turn,
            journal,
        );
        self.pay_toll(
            to,
            buyer,
            &mut balance,
            i64::from(units) * toll_per_unit,
            turn,
            journal,
        );
        owners.merchant_cash[carrier] = balance;
        let charges = wage_for(i64::from(units)) + i64::from(units) * toll_per_unit;
        self.consign_domestic(owners, shipment, fills, charges);
    }

    fn consign_domestic(
        &self,
        owners: &mut OwnedFlow<'_>,
        shipment: DomesticShipment,
        fills: Vec<LotFill>,
        charges: i64,
    ) {
        let DomesticShipment {
            buyer,
            destination,
            price,
            units,
            arrived,
        } = shipment;
        let share = |prefix: i32| -> i64 {
            (i128::from(charges) * i128::from(prefix) / i128::from(units)) as i64
        };
        let mut prefix = 0;
        for fill in fills {
            let surviving = fill.units.min(arrived.saturating_sub(prefix));
            let extra = share(prefix + fill.units) - share(prefix);
            prefix += fill.units;
            if surviving == 0 {
                continue;
            }
            let basis =
                owners.acquired_basis(buyer, fill, price * i64::from(fill.units), extra, Fx::ONE);
            let intake = self.price[destination];
            assert!(match basis {
                Some(cost) => owners.lots.consign_with_basis(
                    destination,
                    buyer,
                    surviving,
                    intake,
                    cost.allocate(surviving, fill.units),
                ),
                None => owners
                    .lots
                    .consign_at(destination, buyer, surviving, intake),
            });
        }
    }
}

struct Settlement<'a> {
    owners: OwnedFlow<'a>,
    journal: &'a mut Journal,
    turn: i32,
    household_core: Option<&'a [i32]>,
}

impl OwnedFlow<'_> {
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
    ) -> Option<InventoryBasis> {
        let group = self.group_of(buyer);
        let group_basis = match group.filter(|g| Some(*g) == self.group_of(fill.owner)) {
            Some(group) => {
                let prior = fill.basis?;
                let cost = prior
                    .group
                    .filter(|&(owner, _)| owner == group)
                    .map_or(prior.book, |(_, cost)| cost);
                Some((group, origin_rate.mul_int(cost).saturating_add(extra)))
            }
            None => None,
        };
        Some(InventoryBasis {
            book: book.saturating_add(extra),
            group: group_basis,
        })
    }

    fn domestic_quote(
        &self,
        carrier: usize,
        source: usize,
        max: i64,
        landed_price: i64,
        wage: Fx,
    ) -> Vec<crate::economy::markets::LotFill> {
        let funded =
            domestic_affordable(self.merchant_cash[carrier].max(0), max, landed_price, wage);
        self.lots.quote_before(
            source,
            Account::Merchant(carrier as i32),
            funded,
            self.cutoff,
        )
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
        price: i64,
        good: i32,
        coin: i32,
        turn: i32,
        journal: &mut Journal,
    ) {
        assert!(self.lots.consume(source, fills));
        for fill in fills {
            let payee = match fill.owner {
                Account::Facility(id) => &mut self.facility_cash[u(id)],
                Account::Households(id) => &mut households[u(id)],
                Account::Merchant(id) => &mut self.merchant_cash[u(id)],
                Account::Group(id) => &mut self.group_cash[u(id)],
                Account::Player(id) => &mut self.player_cash[u(id)],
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
            let sale = GoodsRecord {
                seller: fill.owner,
                buyer,
                good,
                qty: i64::from(fill.units),
                value: amount,
                turn,
            };
            journal.record_consignment_sale(market, sale, amount, 0);
            if let Some(group) = self
                .group_of(fill.owner)
                .filter(|&group| Some(group) != self.group_of(buyer))
            {
                journal.note_external_inventory(group, coin, fill.basis);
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
        let mut ledger = Settlement {
            owners,
            journal,
            turn,
            household_core,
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
    }

    /// Each route open to the node's groups gets its part of their capacity, less the longer it
    /// takes. False when none is open.
    fn share_capacity(&mut self, n: usize) -> bool {
        let first = u(self.out_start[n]);
        let last = first + u(self.out_count[n]);
        let routes = (first..last)
            .filter(|&k| {
                self.cross_flow_raw > 0
                    || self.continent[u(self.route_to[u(self.route_index[k])])] == self.continent[n]
            })
            .count() as i64;
        if routes == 0 {
            return false;
        }
        for k in first..last {
            let r = u(self.route_index[k]);
            let cross = self.continent[u(self.route_to[r])] != self.continent[n];
            self.route_budget[r] = if self.cross_flow_raw <= 0 && cross {
                0
            } else {
                self.capacity[n] / (routes * i64::from(self.route_turns[r].max(1)))
            };
        }
        true
    }

    fn move_cell(&mut self, n: usize, c: i32, ledger: &mut Settlement) {
        let first = u(self.out_start[n]);
        let last = first + u(self.out_count[n]);
        let mut k = first;
        while k < last && ledger.owners.lots.units_before(u(c), ledger.owners.cutoff) > 0 {
            let r = self.route_index[k];
            k += 1;
            if self.route_budget[u(r)] <= 0 {
                continue;
            }
            let to_cell = self.find_cell(self.route_to[u(r)], self.cell_good[u(c)]);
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
        let to = self.route_to[u(r)];
        let good = self.cell_good[u(from_cell)];
        let cross = self.continent[u(from)] != self.continent[u(to)];
        let sell = self.in_origin_coin(from, to, i64::from(self.price[u(to_cell)]));
        if cross && sell <= 0 {
            return;
        }
        let buy = i64::from(self.price[u(from_cell)]);
        let vehicle = self.vehicle_unit_raw[u(from)];
        let per_unit_raw = Fx::round_shift(self.route_cost_raw[u(r)].wrapping_mul(vehicle));
        let toll = Fx::mul_int_raw(sell, self.toll_rate(to, good));
        let margin_raw = ((sell - buy - toll) << Fx::FRACTION_BITS) - per_unit_raw;
        if margin_raw <= 0 || margin_raw < self.min_margin_raw[u(from)] * buy {
            return;
        }
        if buy <= 0 || from_cell == to_cell {
            return;
        }
        let held = ledger
            .owners
            .lots
            .units_before(u(from_cell), ledger.owners.cutoff);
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
        let owners = &mut ledger.owners;
        let n = u(from);
        let source = u(from_cell);
        let destination = u(to_cell);
        let good = self.cell_good[source];
        let weight = i64::from(self.good_weight[u(good)]);
        let to = self.route_to[u(route)];
        let toll_per_unit =
            Fx::mul_int_raw(i64::from(self.price[destination]), self.toll_rate(to, good)).max(0);
        let provider = ledger.household_core.map_or(from, |core| core[n]);
        let loss_raw = Fx::round_shift(
            self.route_expected_loss[u(route)].wrapping_mul(self.vehicle_danger_raw[n]),
        );
        let wage_per_unit = Fx::from_raw(margin_raw) * Fx::from_raw(self.wage_raw);
        let terms = DomesticRoute {
            from,
            source,
            good,
            provider,
            to,
            wage_per_unit,
            toll_per_unit,
            turn: ledger.turn,
        };
        for i in 0..owners.carriers[n].len() {
            let (carrier, room) = owners.carriers[n][i];
            if self.continent[u(owners.merchant_home[carrier])] != self.continent[n] {
                continue;
            }
            let buyer = Account::Merchant(carrier as i32);
            let max = want
                .min(i64::from(owners.lots.consign_room(destination)))
                .min(if weight > 0 { room / weight } else { want });
            let fills =
                owners.domestic_quote(carrier, source, max, price + toll_per_unit, wage_per_unit);
            let units: i32 = fills.iter().map(|f| f.units).sum();
            if units == 0 {
                continue;
            }
            let arrived = units
                - Fx::mul_int_raw(i64::from(units), loss_raw).clamp(0, i64::from(units)) as i32;
            self.settle_domestic(
                &terms,
                owners,
                carrier,
                DomesticShipment {
                    buyer,
                    destination,
                    price,
                    units,
                    arrived,
                },
                fills,
                ledger.journal,
            );
            owners.sold[source] = owners.sold[source].saturating_add(units);
            owners.deposited[destination] = owners.deposited[destination].saturating_add(arrived);
            let used = i64::from(units) * weight;
            *budget -= used;
            owners.carriers[n][i].1 -= used;
            want -= i64::from(units);
            if want == 0 {
                break;
            }
        }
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
            kind: TransferKind::Tax,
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
        let value = Fx::mul_int_raw(
            price,
            self.coin_rate[u(to_coin * self.continent_count + from_coin)],
        );
        value - Fx::mul_int_raw(value, self.exchange_fee_raw)
    }

    fn toll_rate(&self, to: i32, good: i32) -> i64 {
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
        let mut quantity = Fx::mul_int_raw(stock, share) * margin_raw / (sell << Fx::FRACTION_BITS);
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
