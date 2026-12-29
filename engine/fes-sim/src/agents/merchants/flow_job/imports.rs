use super::{u, Account, FlowJob, Fx, OwnedFlow, Record, Settlement, TransferKind};
use crate::agents::regional_guilds::names::carrying::MakersPart;
use crate::economy::markets::LotFill;
use crate::economy::settlement::funded_units;

struct ImportRoute {
    from: i32,
    from_cell: i32,
    dest: usize,
    to: i32,
    here: i32,
    there: i32,
    provider: i32,
    price: i64,
    rate: Fx,
    /// A unit's tolls by the place that takes them, and their sum.
    tolls: Vec<(i32, i64)>,
    tariff: i64,
    freight_raw: i64,
    loss_raw: i64,
}

impl ImportRoute {
    fn goods_cost(&self, units: i64, principal: i64) -> i64 {
        Fx::mul_int_clamped(units * self.price, self.rate.raw()).min(principal)
    }
}

struct ImportSettlement {
    importer: usize,
    carrier: usize,
    units: i64,
    arrived: i64,
    principal: i64,
    freight: i64,
    exchange_fee: i64,
}

impl FlowJob<'_> {
    /// A destination merchant buys in its own coin. The origin reserve pays the sellers
    /// and the hired carrier, which pays its workers out of the freight.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn import_owned(
        &mut self,
        from: i32,
        from_cell: i32,
        to_cell: i32,
        route: i32,
        mut want: i64,
        price: i64,
        freight_raw: i64,
        budget: &mut i64,
        ledger: &mut Settlement,
    ) {
        let to = self.routes.to[u(route)];
        let n = u(from);
        let dest = u(to_cell);
        let good = self.cell_good[u(from_cell)];
        let weight = i64::from(self.good_weight[u(good)]);
        let loss_raw = Fx::round_shift(
            self.route_expected_loss[u(route)].wrapping_mul(self.vehicle_danger_raw[n]),
        );
        let here = self.continent[n];
        let there = self.continent[u(to)];
        let rate = Fx::from_raw(self.coin_rate[u(here * self.continent_count + there)]);
        let provider = ledger.household_core.map_or(from, |core| core[n]);
        let tolls: Vec<_> = self.tolls_by(route, good).collect();
        let route = ImportRoute {
            from,
            from_cell,
            dest,
            to,
            here,
            there,
            provider,
            price,
            rate,
            tariff: tolls.iter().map(|&(_, toll)| toll).sum(),
            tolls,
            freight_raw,
            loss_raw,
        };
        for i in 0..ledger.owners.carriers[n].len() {
            let (carrier, room) = ledger.owners.carriers[n][i];
            if self.continent[u(ledger.owners.merchant_home[carrier])] != here {
                continue;
            }
            let remaining = if weight > 0 { room / weight } else { want };
            let shipped = self.import_for_carrier(&route, carrier, remaining.min(want), ledger);
            want -= shipped;
            *budget -= shipped * weight;
            ledger.owners.carriers[n][i].1 -= shipped * weight;
            if want == 0 {
                break;
            }
        }
    }

    fn import_for_carrier(
        &mut self,
        route: &ImportRoute,
        carrier: usize,
        available: i64,
        ledger: &mut Settlement,
    ) -> i64 {
        let mut remaining = available;
        for j in 0..ledger.owners.carriers[u(route.to)].len() {
            if remaining == 0 {
                break;
            }
            let importer = ledger.owners.carriers[u(route.to)][j].0;
            if (ledger.may_buy)(importer)
                && self.continent[u(ledger.owners.merchant_home[importer])] == route.there
            {
                remaining -= self.fill_import(route, carrier, importer, remaining, ledger);
            }
        }
        available - remaining
    }

    fn fill_import(
        &mut self,
        route: &ImportRoute,
        carrier: usize,
        importer: usize,
        max_units: i64,
        ledger: &mut Settlement,
    ) -> i64 {
        let cash = ledger.owners.merchant_cash[importer].max(0);
        let max = max_units
            .min(i64::from(ledger.owners.lots.consign_room(route.dest)))
            .min(i64::from(
                ledger
                    .owners
                    .lots
                    .units_before(u(route.from_cell), ledger.owners.cutoff),
            ));
        let freight = |q| Fx::mul_int_clamped(q, route.freight_raw).max(0);
        let convert = |local| Fx::mul_int_clamped(local, route.rate.raw());
        let exchange_fee = |principal| Fx::mul_int_clamped(principal, self.exchange_fee_raw);
        let units = funded_units(max, |mid| {
            let local = mid * route.price + freight(mid);
            let principal = convert(local);
            self.international[u(route.here)] >= local
                && principal + exchange_fee(principal) + mid * route.tariff <= cash
        });
        let freight = freight(units);
        let principal = convert(units * route.price + freight);
        let exchange_fee = exchange_fee(principal);
        let cost = principal + exchange_fee;
        let arrived = units - Fx::mul_int_raw(units, route.loss_raw).clamp(0, units);
        if units <= 0
            || cost <= 0
            || arrived * i64::from(self.price[route.dest]) <= cost + units * route.tariff
        {
            return 0;
        }
        self.settle_import(
            route,
            ImportSettlement {
                importer,
                carrier,
                units,
                arrived,
                principal: principal.min(cost),
                freight,
                exchange_fee: exchange_fee.max(0),
            },
            ledger,
        );
        units
    }

    fn settle_import(
        &mut self,
        route: &ImportRoute,
        trade: ImportSettlement,
        ledger: &mut Settlement,
    ) {
        let good = self.cell_good[u(route.from_cell)];
        let buyer = Account::Merchant(trade.importer as i32);
        let fills = import_fills(&ledger.owners, route, buyer, trade.units);
        let turn = ledger.turn;
        let first = ledger.journal.records().len();
        let reserve = Account::InternationalReserve(route.here);
        let destination_reserve = Account::InternationalReserve(route.there);
        let goods_cost = route.goods_cost(trade.units, trade.principal);
        // Preserve the rounded combined quote, assigning its remainder to freight.
        let freight_cost = trade.principal - goods_cost;
        self.pay_import_quote(route, &trade, (goods_cost, freight_cost), ledger);
        let owners = &mut ledger.owners;
        owners.pay_sellers(
            route.from,
            u(route.from_cell),
            &fills,
            buyer,
            reserve,
            &mut self.international[u(route.here)],
            self.household_cash,
            self.national,
            route.price,
            good,
            route.here,
            turn,
            ledger.journal,
            ledger.in_company_tax,
        );
        let carrier_account = Account::Merchant(trade.carrier as i32);
        transfer_whole(
            ledger.journal,
            import_payment(
                turn,
                reserve,
                carrier_account,
                trade.freight,
                TransferKind::Fee,
            ),
            &mut self.international[u(route.here)],
            &mut owners.merchant_cash[trade.carrier],
        );
        self.pay_import_makers(route, &trade, &fills, ledger);
        let owners = &mut ledger.owners;
        ledger
            .journal
            .link_quoted_purchase(route.there, route.here, first);
        transfer_whole(
            ledger.journal,
            import_payment(
                turn,
                buyer,
                destination_reserve,
                trade.exchange_fee,
                TransferKind::FxFee,
            ),
            &mut owners.merchant_cash[trade.importer],
            &mut self.international[u(route.there)],
        );
        let tariff = trade.units * route.tariff;
        self.pay_tolls(
            (&route.tolls, trade.units),
            buyer,
            &mut owners.merchant_cash[trade.importer],
            turn,
            ledger.journal,
        );
        self.pay_freight_wage(
            carrier_account,
            &mut owners.merchant_cash[trade.carrier],
            route.provider,
            Fx::mul_int_clamped(trade.freight, self.wage_raw).clamp(0, trade.freight),
            turn,
            ledger.journal,
        );
        let extra = freight_cost + trade.exchange_fee + tariff;
        self.finish_import(route, &trade, (fills, extra), ledger);
    }

    /// The makers of sealed goods get their part the way the sellers got the price, as far as the
    /// importer has coins left after the fee and the tolls, and the reserve too.
    fn pay_import_makers(
        &mut self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        fills: &[LotFill],
        ledger: &mut Settlement,
    ) {
        let buyer = Account::Merchant(trade.importer as i32);
        let reserves = [route.there, route.here].map(Account::InternationalReserve);
        let later = trade.exchange_fee + trade.units * route.tariff;
        let convert = |coins| Fx::mul_int_clamped(coins, route.rate.raw());
        for fill in fills {
            let worth = i64::from(fill.units) * route.price;
            let way = (route.from, route.to);
            let part = ledger
                .owners
                .names
                .makers_part(fill.mark, buyer, worth, way);
            let Some(part) = part else {
                continue;
            };
            let kind = TransferKind::MakersPart;
            let cash = &mut ledger.owners.merchant_cash[trade.importer];
            let most = part.coins.min(self.international[u(route.here)]);
            let coins = funded_units(most, |coins| convert(coins) <= *cash - later);
            transfer_whole(
                ledger.journal,
                import_payment(ledger.turn, buyer, reserves[0], convert(coins), kind),
                cash,
                &mut self.international[u(route.there)],
            );
            let reserve = &mut self.international[u(route.here)];
            let part = MakersPart { coins, ..part };
            let owners = &mut ledger.owners;
            owners.pay_maker(part, (reserves[1], reserve), ledger.turn, ledger.journal);
        }
    }

    /// The importer pays the destination reserve for the goods and the freight of the quote.
    fn pay_import_quote(
        &mut self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        (goods_cost, freight_cost): (i64, i64),
        ledger: &mut Settlement,
    ) {
        let buyer = Account::Merchant(trade.importer as i32);
        let destination_reserve = Account::InternationalReserve(route.there);
        for (amount, kind) in [
            (goods_cost, TransferKind::Purchase),
            (freight_cost, TransferKind::Fee),
        ] {
            transfer_whole(
                ledger.journal,
                import_payment(ledger.turn, buyer, destination_reserve, amount, kind),
                &mut ledger.owners.merchant_cash[trade.importer],
                &mut self.international[u(route.there)],
            );
        }
    }

    /// Lands the goods and counts what left the source shelf, arrived and was paid as imports.
    fn finish_import(
        &mut self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        (fills, extra): (Vec<LotFill>, i64),
        ledger: &mut Settlement,
    ) {
        self.land_import(route, trade, fills, extra, ledger);
        let owners = &mut ledger.owners;
        let source = u(route.from_cell);
        owners.sold[source] = owners.sold[source].saturating_add(trade.units as i32);
        owners.deposited[route.dest] =
            owners.deposited[route.dest].saturating_add(trade.arrived as i32);
        self.imports[u(self.node_float[u(route.to)])] += trade.principal + trade.exchange_fee;
    }

    fn land_import(
        &self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        fills: Vec<LotFill>,
        extra: i64,
        ledger: &mut Settlement,
    ) {
        let owners = &mut ledger.owners;
        let buyer = Account::Merchant(trade.importer as i32);
        let good = self.cell_good[u(route.from_cell)];
        let key = owners.road_loss_key(buyer, route.from, good, route.there);
        let value = |units| route.goods_cost(units, trade.principal);
        let charges =
            |units| (i128::from(extra) * i128::from(units) / i128::from(trade.units)) as i64;
        let price = self.price[route.dest];
        let mut shipped = 0;
        for fill in fills {
            let surviving = fill.units.min((trade.arrived - shipped).max(0) as i32);
            let next = shipped + i64::from(fill.units);
            let basis = owners.acquired_basis(
                buyer,
                fill,
                value(next) - value(shipped),
                charges(next) - charges(shipped),
                route.rate,
                ledger.in_company_tax,
            );
            ledger.losses.extend(owners.land_fill(
                route.dest,
                price,
                key,
                (&fill, surviving),
                basis,
            ));
            shipped = next;
        }
    }
}

/// Moves the whole amount of `entry` between two cash slots.
fn transfer_whole(
    journal: &mut crate::stats::Journal,
    entry: Record,
    payer_balance: &mut i64,
    payee_balance: &mut i64,
) {
    let amount = entry.amount;
    assert_eq!(
        journal.transfer_buffered(entry, payer_balance, payee_balance),
        amount
    );
}

fn import_fills(
    owners: &OwnedFlow,
    route: &ImportRoute,
    buyer: Account,
    units: i64,
) -> Vec<LotFill> {
    let fills = owners
        .lots
        .quote_before(u(route.from_cell), buyer, units as i32, owners.cutoff);
    assert_eq!(fills.iter().map(|f| i64::from(f.units)).sum::<i64>(), units);
    fills
}

fn import_payment(
    turn: i32,
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> Record {
    Record {
        turn,
        payer,
        payee,
        amount,
        kind,
    }
}
