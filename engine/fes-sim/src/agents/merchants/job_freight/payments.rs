use super::{u, DetailedJob};
use crate::agents::cargo::CargoLot;
use crate::agents::intermediation::partnership::purse::{book_move, MemberPurse, Purpose};
use crate::agents::intermediation::partnership::PartnershipBook;
use crate::agents::intermediation::{CarriageTollArrear, Debt, DebtKind};
use crate::agents::merchants::job_coins::Limit;
use crate::agents::regional_guilds::names::carrying::Departure;
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeFill, ExchangePayment, FeePayer,
};
use crate::stats::{Account, TransferKind};
use fes_core::Fx;
use std::collections::BTreeMap;

impl MemberPurse for DetailedJob<'_> {
    fn book(&mut self) -> &mut PartnershipBook {
        &mut self.s.partnership
    }

    fn post(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) -> i64 {
        self.pay(from, to, coins, kind)
    }
}

impl DetailedJob<'_> {
    pub(in crate::agents::merchants) fn carriage_currency(&self, account: Account) -> i32 {
        let node = match account {
            Account::Households(node) => node,
            Account::Group(group) => self.g.group_nodes[u(group)],
            Account::Facility(facility) => self.g.facility_nodes[u(facility)],
            Account::Merchant(row) => self.g.home[u(row)],
            Account::Player(currency) | Account::InternationalReserve(currency) => return currency,
            Account::ContractEscrow(id) => return self.s.carriage_terms[&id].currency,
            _ => unreachable!("carriage account has a named currency"),
        };
        self.p.continent[u(node)]
    }

    /// Settle up to a nominal obligation in one of the parties' currencies. A zero
    /// conversion fill retains the claim and consumes no reserve budget.
    pub(in crate::agents::merchants) fn carriage_payment(
        &mut self,
        parties: (Account, Account),
        obligation: (i64, i32),
        kind: TransferKind,
        links: &[(i32, i32)],
    ) -> i64 {
        let currencies = (
            self.carriage_currency(parties.0),
            self.carriage_currency(parties.1),
        );
        self.carriage_payment_at(
            parties,
            currencies,
            obligation,
            (kind, FeePayer::Recipient),
            links,
        )
    }

    fn carriage_payment_at(
        &mut self,
        (payer, payee): (Account, Account),
        (from, to): (i32, i32),
        (due, currency): (i64, i32),
        (kind, fee_payer): (TransferKind, FeePayer),
        links: &[(i32, i32)],
    ) -> i64 {
        if due <= 0 {
            return 0;
        }
        assert!(currency == from || currency == to);
        let first = self.s.journal.records().len();
        let paid = if from == to {
            self.pay(payer, payee, due, kind)
        } else {
            let rate = self.rate(from, to);
            let payment = ExchangePayment {
                pair: (from, to),
                payer,
                payee,
                amount: if currency == from {
                    due
                } else {
                    source_to_cover(due, rate)
                },
                destination_limit: if currency == to { due } else { i64::MAX },
                rate,
                fee_rate: Fx::from_raw(self.r.exchange_fee_raw),
                fee_payer,
                kind,
                turn: self.r.turn,
            };
            let mut budget = self
                .s
                .exchange
                .take()
                .expect("the detailed job has the turn FX budget");
            let fill = budget.convert_and_pay(&mut *self.s, payment);
            self.s.exchange = Some(budget);
            fill.map_or(0, |fill| obligation_currency(fill, from == currency))
        };
        self.link_carriage_from(first, links);
        paid
    }

    pub(in crate::agents::merchants) fn link_carriage_from(
        &mut self,
        first: usize,
        links: &[(i32, i32)],
    ) {
        let end = self.s.journal.records().len();
        self.s.journal.link_carriage(first..end, links);
    }

    /// P7 funds one row outlay and links it to every eligible dispatch. The caller
    /// posts the actual payment once and sweeps the unused newly funded balance.
    pub(in crate::agents::merchants) fn fund_carriage_row(
        &mut self,
        row: usize,
        group: i32,
        amount: i64,
        links: &[(i32, i32)],
    ) -> i64 {
        if self.s.bankrupt.contains(&group) {
            return 0;
        }
        let merchant = Self::merchant(row);
        let currency = self.carriage_currency(merchant);
        let carrier = Account::Group(group);
        let funded = self.carriage_payment_at(
            (carrier, merchant),
            (self.carriage_currency(carrier), currency),
            (amount, currency),
            (TransferKind::InternalFunding, FeePayer::Payer),
            links,
        );
        book_move(self.book(), group, row as i32, funded, Purpose::Capital);
        funded
    }

    pub(in crate::agents::merchants) fn return_spare_funding(
        &mut self,
        row: usize,
        group: i32,
        spare: i64,
        links: &[(i32, i32)],
    ) {
        let merchant = Self::merchant(row);
        let returned = self.carriage_payment(
            (merchant, Account::Group(group)),
            (spare, self.carriage_currency(merchant)),
            TransferKind::InternalFunding,
            links,
        );
        let purpose = Purpose::CapitalReturn;
        book_move(self.book(), group, row as i32, returned, purpose);
    }

    /// Coins in the currency of the row's account.
    pub(in crate::agents::merchants) fn in_row_currency(
        &self,
        row: usize,
        (coins, currency): (i64, i32),
    ) -> i64 {
        let own = self.carriage_currency(Self::merchant(row));
        if own == currency {
            return coins;
        }
        self.rate(currency, own).mul_int(coins)
    }

    fn pay_carriage_operating_cost(
        &mut self,
        row: usize,
        node: i32,
        amount: i64,
        kind: TransferKind,
    ) -> i64 {
        let links = self.carriage_links(row);
        let id = self.carriage_ids(row)[0];
        self.pay_linked_carriage_cost(row, node, amount, kind, (id, &links))
    }

    pub(in crate::agents::merchants) fn pay_linked_carriage_cost(
        &mut self,
        row: usize,
        node: i32,
        amount: i64,
        kind: TransferKind,
        (id, links): (i32, &[(i32, i32)]),
    ) -> i64 {
        let Account::Group(group) = self.s.carriage_terms[&id].carrier else {
            // R-46: a merchant row carrying for itself pays its own operating costs.
            return self.pay_own_operating_cost(row, node, amount, kind);
        };
        let merchant = Self::merchant(row);
        let carrier = Account::Group(group);
        let currency = self.carriage_currency(merchant);
        let initial = self.s.cash[row];
        let funded = self.fund_carriage_row(row, group, amount, links);
        let first = self.s.journal.records().len();
        let household = self.household(node);
        let limit = Limit {
            own: funded,
            local: i64::MAX,
        };
        let fill = self.convert_pay(merchant, currency, node, household, limit, kind);
        let paid = fill.source + fill.fee;
        self.link_carriage_from(first, links);
        if funded > paid {
            let spare = (self.s.cash[row] - initial).clamp(0, funded - paid);
            self.return_spare_funding(row, group, spare, links);
        }
        if self.s.intermediation_rows.get(&row) == Some(&group) {
            let due = self.cost_in_local_coins(row, node, amount);
            self.accrue_employer_operating_cost(row, node, group, due - fill.destination, kind);
        } else {
            self.unpaid(carrier, household, amount - paid, kind);
        }
        paid
    }

    pub(in crate::agents::merchants) fn pay_carriage_upkeep(&mut self, row: usize) {
        let upkeep = self.upkeep(row);
        let paid =
            self.pay_carriage_operating_cost(row, self.s.node[row], upkeep, TransferKind::Upkeep);
        self.x.trip_stats[14] += paid;
    }

    pub(in crate::agents::merchants) fn pay_carriage_route(
        &mut self,
        row: usize,
        node: i32,
        route: i32,
        fee: i64,
    ) -> (i64, i64) {
        let paid = self.pay_carriage_operating_cost(row, node, fee, TransferKind::RouteFee);
        let toll = self.pay_carriage_tolls(row, route);
        (paid, toll)
    }

    fn pay_carriage_tolls(&mut self, row: usize, route: i32) -> i64 {
        let mut loads = BTreeMap::new();
        for index in self.x.rows.iter().map(|&index| u(index)) {
            let good = self.s.cargo_good[index];
            let key = (self.s.cargo_holder[index], good);
            for lot in self.s.cargo_basis.lots(key, self.s.cargo_quantity[index]) {
                *loads
                    .entry((lot.contract_id(), lot.is_replacement(), good))
                    .or_insert(0i64) += i64::from(lot.units);
            }
        }
        let mut paid = 0;
        for ((contract, replacement, good), units) in loads {
            let contract = contract.filter(|id| self.s.carriage_progress.contains_key(id));
            let tolls: Vec<_> = self.tolls_by(route, good, units).collect();
            for (place, due) in tolls {
                let treasury = self.state_account(place);
                paid += match contract {
                    Some(id) => self.pay_contract_toll(id, replacement, place, treasury, due),
                    None => self.pay_toll(row, place, treasury, due, TransferKind::ShipperToll),
                };
            }
        }
        paid
    }

    pub(in crate::agents::merchants) fn pay_contract_toll(
        &mut self,
        id: i32,
        replacement: bool,
        destination: i32,
        treasury: Account,
        due: i64,
    ) -> i64 {
        let terms = &self.s.carriage_terms[&id];
        let progress = self.progress(id);
        let dispatch = if replacement {
            progress.replacement_dispatch
        } else {
            progress.dispatch
        };
        let shipper = if replacement && !self.s.carriage_agencies.contains_key(&id) {
            terms.replacement.as_ref().unwrap().owner
        } else {
            terms.shipper
        };
        let from = self.carriage_currency(shipper);
        let here = self.p.continent[u(destination)];
        let link = (id, dispatch);
        let paid = self.carriage_payment_at(
            (shipper, treasury),
            (from, here),
            (due, here),
            (TransferKind::ShipperToll, FeePayer::Payer),
            &[link],
        );
        self.s.tolls_taken.add(destination, paid);
        if paid < due {
            self.unpaid(
                shipper,
                treasury,
                source_to_cover(due - paid, self.rate(from, here)),
                TransferKind::ShipperToll,
            );
            let debt = Debt {
                debtor: shipper,
                creditor: treasury,
                currency: here,
                kind: DebtKind::Toll,
                accrual_turn: self.r.turn,
                row: None,
                outstanding: due - paid,
            };
            let progress = self.s.carriage_progress.get_mut(&id).unwrap();
            progress.toll_arrears.push(CarriageTollArrear {
                dispatch: link.1,
                debt,
            });
        }
        paid
    }

    pub(in crate::agents::merchants) fn pay_facility_toll(
        &mut self,
        owner: Account,
        destination: i32,
        due: i64,
    ) -> i64 {
        let treasury = self.state_account(destination);
        let from = self.carriage_currency(owner);
        let here = self.p.continent[u(destination)];
        let paid = self.carriage_payment_at(
            (owner, treasury),
            (from, here),
            (due, here),
            (TransferKind::ShipperToll, FeePayer::Payer),
            &[],
        );
        self.s.tolls_taken.add(destination, paid);
        if paid < due {
            self.unpaid(
                owner,
                treasury,
                source_to_cover(due - paid, self.rate(from, here)),
                TransferKind::ShipperToll,
            );
            self.s.job_debts.push(Debt {
                debtor: owner,
                creditor: treasury,
                currency: here,
                kind: DebtKind::Toll,
                accrual_turn: self.r.turn,
                row: None,
                outstanding: due - paid,
            });
        }
        paid
    }

    /// The maker's part of the sealed goods among the collected rows that leave now: from the coins
    /// of their owner or the row, as far as these go.
    pub(in crate::agents::merchants) fn pay_makers(
        &mut self,
        row: usize,
        way: (i32, i32),
        leaves: impl Fn(&CargoLot) -> bool,
    ) {
        let here = self.p.continent[u(way.0)];
        let names = self.g.names;
        let mut load = Departure::new(names, way, &self.s.board, row as i32);
        for index in self.x.rows.iter().map(|&index| u(index)) {
            let good = self.s.cargo_good[index];
            let key = (self.s.cargo_holder[index], good);
            let lots = self.s.cargo_basis.lots(key, self.s.cargo_quantity[index]);
            for lot in lots.filter(&leaves) {
                let payer = lot.title().unwrap_or(Self::merchant(row));
                load.add((good, &lot), payer, self.bought_for(&lot, good, way.0));
            }
        }
        for ((payer, payee), part) in load.due() {
            let from = self.carriage_currency(payer);
            self.carriage_payment_at(
                (payer, payee),
                (from, here),
                (part.coins, here),
                (TransferKind::MakersPart, FeePayer::Payer),
                &[],
            );
        }
    }

    /// The price of a lot on the shelf it was bought from, in the coin of `node`; without a record
    /// what it costs there.
    fn bought_for(&self, lot: &CargoLot, good: i32, node: i32) -> i64 {
        let here = self.p.continent[u(node)];
        if let Some(book) = lot.basis.and_then(|basis| basis.book_cost()) {
            let coin = lot.basis_currency.unwrap_or(here);
            return self.rate(coin, here).mul_int(book);
        }
        let cell = self.find_nearest_cell(node, good);
        let price = (cell >= 0).then(|| i64::from(self.p.price[u(cell)]));
        i64::from(lot.units) * price.unwrap_or(0)
    }
}

fn obligation_currency(fill: ExchangeFill, source: bool) -> i64 {
    if source {
        fill.source
    } else {
        fill.destination
    }
}
