use super::{u, DetailedJob};
use crate::agents::cargo::{CargoCapacity, CargoLot};
use crate::agents::credit::PaidLot;
use crate::agents::intermediation::carriage::settlement::{
    choose_replacement, freight_share, ReplacementQuote, ReplacementTerms,
};
use crate::agents::intermediation::carriage::AggregateRoute;
use crate::agents::intermediation::{LossCause, Replacement, SettlementStatus};
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::stats::{Account, GoodsRecord, TransferKind};

mod purchase;

impl DetailedJob<'_> {
    pub(super) fn carriage_hop_target(&mut self, row: usize, node: i32) -> Option<i32> {
        let ids = self.carriage_ids(row);
        let &first = ids.first()?;
        let destination = self.s.carriage_assignments[&first].destination;
        let loaded = ids
            .iter()
            .any(|&id| self.original_held(id) > 0 || self.replacement_held(id) > 0);
        if loaded && node != destination {
            return Some(destination);
        }
        for id in ids {
            if let Some(target) = self
                .plan_replacement(row, id, node)
                .filter(|&target| target != node)
            {
                return Some(target);
            }
        }
        (node != destination).then_some(destination)
    }

    fn plan_replacement(&mut self, row: usize, id: i32, node: i32) -> Option<i32> {
        let (cause, units) = self.replacement_request(id)?;
        let quote = self.select_replacement(row, id, node)?;
        if quote.node != node {
            self.s
                .carriage_progress
                .get_mut(&id)
                .unwrap()
                .replacement_source = Some(quote.node);
            return Some(quote.node);
        }
        if !self.buy_replacement(row, id, quote, cause, units) {
            return None;
        }
        let destination = self.s.carriage_assignments[&id].destination;
        if destination == node {
            let accepted = self.accept_freight(id);
            self.settle_carriage_week(id, accepted);
        }
        Some(destination)
    }

    pub(in crate::agents::merchants) fn select_replacement(
        &self,
        row: usize,
        id: i32,
        node: i32,
    ) -> Option<ReplacementQuote> {
        let (cause, units) = self.replacement_request(id)?;
        let order = self.replacement_terms(id, cause, units)?;
        if order.deadline < self.r.turn {
            return None;
        }
        let terms = &self.s.carriage_terms[&id];
        let assignment = &self.s.carriage_assignments[&id];
        let payer = if cause == LossCause::Raid {
            terms.shipper
        } else {
            terms.carrier
        };
        let aggregate = self.s.aggregate_carriage.contains_key(&id);
        let room = if aggregate {
            self.aggregate_replacement_room(row, assignment.good)
        } else {
            self.replacement_room(row, assignment.good)
        };
        if room < units {
            return None;
        }
        let held = !aggregate
            && self
                .carriage_ids(row)
                .into_iter()
                .any(|other| self.original_held(other) > 0 || self.replacement_held(other) > 0);
        let reposition = if held {
            0
        } else {
            order.deadline - self.r.turn
        };
        let reachable = self.p.roads.within(node, reposition);
        let quotes = [(node, 0)]
            .into_iter()
            .chain(reachable.iter().copied())
            .filter_map(|(source, travel)| {
                let travel = if aggregate && source != node {
                    AggregateRoute::between(self.p.roads, self.p.routes, node, source)?.weeks
                } else {
                    travel
                };
                self.quote_replacement(
                    row,
                    payer,
                    id,
                    source,
                    self.r.turn.checked_add(travel)?,
                    units,
                )
            });
        choose_replacement(order, quotes)
    }

    fn replacement_terms(&self, id: i32, cause: LossCause, units: i32) -> Option<ReplacementTerms> {
        let terms = &self.s.carriage_terms[&id];
        let assignment = &self.s.carriage_assignments[&id];
        let payer = if cause == LossCause::Raid {
            terms.shipper
        } else {
            terms.carrier
        };
        let cell = self.find_nearest_cell(assignment.destination, assignment.good);
        let destination_value = if cell >= 0 {
            let price = i64::from(self.p.price[u(cell)].max(0));
            let here = self.p.continent[u(assignment.destination)];
            i128::from(self.coins_in(
                price * i64::from(units),
                here,
                self.carriage_currency(payer),
            ))
        } else {
            0
        };
        Some(ReplacementTerms {
            cause,
            units,
            deadline: terms.replacement_deadline_turn,
            destination_value,
            extra_freight: if cause == LossCause::Raid {
                freight_share(terms.freight, units, terms.signed_units)
            } else {
                0
            },
            budget: super::super::job_coins::job_balance(self.s, payer)?,
        })
    }

    fn quote_replacement(
        &self,
        row: usize,
        payer: Account,
        id: i32,
        source: i32,
        reaches_source: i32,
        units: i32,
    ) -> Option<ReplacementQuote> {
        let assignment = &self.s.carriage_assignments[&id];
        if !self.carriage_licence(row, source, assignment.destination, assignment.good) {
            return None;
        }
        let travel = if self.s.aggregate_carriage.contains_key(&id) {
            AggregateRoute::between(self.p.roads, self.p.routes, source, assignment.destination)?
                .weeks
        } else {
            self.p.roads.turns(source, assignment.destination)?
        };
        let arrival_turn = reaches_source.checked_add(travel)?;
        if arrival_turn > self.s.carriage_terms[&id].replacement_deadline_turn {
            return None;
        }
        let cell = usize::try_from(self.find_cell(source, assignment.good)).ok()?;
        let fills = self.s.lots.quote(cell, payer, units);
        let available_units = fills.iter().map(|lot| lot.units).sum();
        if available_units < units {
            return None;
        }
        let purchase_cost = self.preview_replacement_purchase(payer, source, cell, &fills)?;
        Some(ReplacementQuote {
            node: source,
            cell,
            arrival_turn,
            available_units,
            purchase_cost,
        })
    }

    fn replacement_room(&self, row: usize, good: i32) -> i32 {
        let limits = &self.g.levels[usize::from(self.g.scale[row])];
        let capacity = CargoCapacity {
            max_weight: self.capacity(row, limits.max_weight),
            max_size: self.capacity(row, limits.max_size),
        };
        let mut load = (0, 0);
        let mut quantity = 0;
        for r in self.x.rows.iter().map(|&r| u(r)) {
            let g = self.s.cargo_good[r];
            let units = self.s.cargo_quantity[r];
            load.0 += i64::from(units) * i64::from(self.p.good_weight[u(g)]);
            load.1 += i64::from(units) * i64::from(self.p.good_size[u(g)]);
            if g == good {
                quantity = units;
            }
        }
        capacity
            .max_additional(load, self.p.good_weight[u(good)], self.p.good_size[u(good)])
            .min(i32::MAX - quantity)
    }

    pub(in crate::agents::merchants) fn buy_replacement(
        &mut self,
        row: usize,
        id: i32,
        quote: ReplacementQuote,
        cause: LossCause,
        units: i32,
    ) -> bool {
        let terms = &self.s.carriage_terms[&id];
        let owner = if cause == LossCause::Raid {
            terms.shipper
        } else {
            terms.carrier
        };
        let currency = self.carriage_currency(owner);
        let good = self.s.carriage_assignments[&id].good;
        let dispatch = self.progress(id).replacement_dispatch;
        let links = [(id, dispatch)];
        let order = self.replacement_terms(id, cause, units).unwrap();
        let fills = self.s.lots.quote(quote.cell, owner, units);
        let Some(cost) = self.preview_replacement_purchase(owner, quote.node, quote.cell, &fills)
        else {
            return false;
        };
        if fills.iter().map(|fill| fill.units).sum::<i32>() != units
            || choose_replacement(
                order,
                [ReplacementQuote {
                    purchase_cost: cost,
                    ..quote
                }],
            )
            .is_none()
        {
            return false;
        }
        assert!(self.s.lots.consume(quote.cell, &fills));
        self.s.sold_owned[quote.cell] = self.s.sold_owned[quote.cell].saturating_add(units);
        for fill in fills {
            self.acquire_replacement(row, id, quote, (owner, currency), fill);
        }
        assert_eq!(
            self.carriage_payment(
                (owner, Account::ContractEscrow(id)),
                (order.extra_freight, currency),
                TransferKind::Deposit,
                &links
            ),
            order.extra_freight
        );
        self.s
            .carriage_progress
            .get_mut(&id)
            .unwrap()
            .replacement_source = None;
        let terms = self.s.carriage_terms.get_mut(&id).unwrap();
        terms.status = SettlementStatus::Replacement;
        terms.replacement = Some(Replacement {
            cause,
            buyer: owner,
            funder: owner,
            owner,
            ordered_units: units,
            delivered_units: 0,
            waived_units: 0,
            shipment: Some(dispatch),
            freight_deposited: order.extra_freight,
            freight_paid: 0,
            freight_refunded: 0,
            status: SettlementStatus::Replacement,
        });
        debug_assert_eq!(good, self.p.cell_good[quote.cell]);
        true
    }

    fn acquire_replacement(
        &mut self,
        row: usize,
        id: i32,
        quote: ReplacementQuote,
        (owner, currency): (Account, i32),
        fill: LotFill,
    ) {
        let here = self.p.continent[u(quote.node)];
        let good = self.p.cell_good[quote.cell];
        let units = i64::from(fill.units);
        let value = units * i64::from(self.p.price[quote.cell]);
        let book = self.pay_replacement_supplier(
            owner,
            fill.owner,
            here,
            value,
            (id, self.progress(id).replacement_dispatch),
        );
        let paid = PaidLot::whole(quote.cell, &fill, value);
        self.s.settle_liens(fill.owner, paid, self.r.turn);
        let goods = GoodsRecord {
            seller: fill.owner,
            buyer: owner,
            good,
            qty: units,
            value,
            turn: self.r.turn,
        };
        self.s.journal.record_goods_in_currency(goods, here);
        self.s
            .journal
            .record_consignment_sale(quote.node, goods, value, 0);
        let lot = CargoLot::loaded(
            fill.units,
            Some(InventoryBasis {
                book,
                group: None,
                tax: None,
            }),
            quote.node,
        );
        let mut lot = lot.with_carriage_title(owner, id, true).sealed(fill.mark);
        lot.basis_currency = Some(currency);
        self.add_cargo(row, good, lot);
    }
}
