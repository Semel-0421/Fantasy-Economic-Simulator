use super::{u, Account, FlowJob, Fx, Record, Settlement, TransferKind};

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
    tariff: i64,
    freight_raw: i64,
    loss_raw: i64,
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
        let to = self.route_to[u(route)];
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
        let tariff = Fx::mul_int_raw(i64::from(self.price[dest]), self.toll_rate(to, good)).max(0);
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
            tariff,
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
            if self.continent[u(ledger.owners.merchant_home[importer])] == route.there {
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
        let freight = |q| Fx::mul_int_raw(q, route.freight_raw).max(0);
        let convert = |local| Fx::mul_int_raw(local, route.rate.raw());
        let exchange_fee = |principal| Fx::mul_int_raw(principal, self.exchange_fee_raw);
        let units = crate::economy::settlement::funded_units(max, |mid| {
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
        let owners = &mut ledger.owners;
        let good = self.cell_good[u(route.from_cell)];
        let buyer = Account::Merchant(trade.importer as i32);
        let fills =
            owners
                .lots
                .quote_before(u(route.from_cell), buyer, trade.units as i32, owners.cutoff);
        assert_eq!(
            fills.iter().map(|f| i64::from(f.units)).sum::<i64>(),
            trade.units
        );
        let turn = ledger.turn;
        let first = ledger.journal.records().len();
        let reserve = Account::InternationalReserve(route.here);
        let destination_reserve = Account::InternationalReserve(route.there);
        let value =
            |units| Fx::mul_int_raw(units * route.price, route.rate.raw()).min(trade.principal);
        let goods_cost = value(trade.units);
        // Preserve the rounded combined quote, assigning its remainder to freight.
        let freight_cost = trade.principal - goods_cost;
        for (amount, kind) in [
            (goods_cost, TransferKind::Purchase),
            (freight_cost, TransferKind::Fee),
        ] {
            assert_eq!(
                ledger.journal.transfer_buffered(
                    import_payment(turn, buyer, destination_reserve, amount, kind),
                    &mut owners.merchant_cash[trade.importer],
                    &mut self.international[u(route.there)]
                ),
                amount
            );
        }
        owners.pay_sellers(
            route.from,
            u(route.from_cell),
            &fills,
            buyer,
            reserve,
            &mut self.international[u(route.here)],
            self.household_cash,
            route.price,
            good,
            route.here,
            turn,
            ledger.journal,
        );
        let carrier_account = Account::Merchant(trade.carrier as i32);
        assert_eq!(
            ledger.journal.transfer_buffered(
                import_payment(
                    turn,
                    reserve,
                    carrier_account,
                    trade.freight,
                    TransferKind::Fee
                ),
                &mut self.international[u(route.here)],
                &mut owners.merchant_cash[trade.carrier]
            ),
            trade.freight
        );
        ledger
            .journal
            .link_quoted_purchase(route.there, route.here, first);
        let tariff = self.pay_import_charges(
            route,
            &trade,
            ledger,
            buyer,
            carrier_account,
            destination_reserve,
        );
        let extra = freight_cost + trade.exchange_fee + tariff;
        self.consign_import(route, &trade, &mut ledger.owners, fills, buyer, extra);
    }

    fn pay_import_charges(
        &mut self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        ledger: &mut Settlement,
        buyer: Account,
        carrier_account: Account,
        destination_reserve: Account,
    ) -> i64 {
        let owners = &mut ledger.owners;
        let turn = ledger.turn;
        assert_eq!(
            ledger.journal.transfer_buffered(
                import_payment(
                    turn,
                    buyer,
                    destination_reserve,
                    trade.exchange_fee,
                    TransferKind::FxFee
                ),
                &mut owners.merchant_cash[trade.importer],
                &mut self.international[u(route.there)]
            ),
            trade.exchange_fee
        );
        let tariff = trade.units * route.tariff;
        self.pay_toll(
            route.to,
            buyer,
            &mut owners.merchant_cash[trade.importer],
            tariff,
            turn,
            ledger.journal,
        );
        self.pay_freight_wage(
            carrier_account,
            &mut owners.merchant_cash[trade.carrier],
            route.provider,
            Fx::mul_int_raw(trade.freight, self.wage_raw).clamp(0, trade.freight),
            turn,
            ledger.journal,
        );
        tariff
    }

    fn consign_import(
        &mut self,
        route: &ImportRoute,
        trade: &ImportSettlement,
        owners: &mut super::OwnedFlow<'_>,
        fills: Vec<super::LotFill>,
        buyer: Account,
        extra: i64,
    ) {
        let value =
            |units| Fx::mul_int_raw(units * route.price, route.rate.raw()).min(trade.principal);
        let charges =
            |units| (i128::from(extra) * i128::from(units) / i128::from(trade.units)) as i64;
        let mut shipped = 0;
        for fill in fills {
            let surviving = i64::from(fill.units).min(trade.arrived - shipped) as i32;
            if surviving <= 0 {
                break;
            }
            let next = shipped + i64::from(fill.units);
            let basis = owners.acquired_basis(
                buyer,
                fill,
                value(next) - value(shipped),
                charges(next) - charges(shipped),
                route.rate,
            );
            let price = self.price[route.dest];
            assert!(match basis {
                Some(cost) => owners.lots.consign_with_basis(
                    route.dest,
                    buyer,
                    surviving,
                    price,
                    cost.allocate(surviving, fill.units),
                ),
                None => owners.lots.consign_at(route.dest, buyer, surviving, price),
            });
            shipped = next;
        }
        let source = u(route.from_cell);
        owners.sold[source] = owners.sold[source].saturating_add(trade.units as i32);
        owners.deposited[route.dest] =
            owners.deposited[route.dest].saturating_add(trade.arrived as i32);
        self.imports[u(self.node_float[u(route.to)])] += trade.principal + trade.exchange_fee;
    }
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
