use super::DetailedJob;
use crate::agents::cargo::CargoLot;
use crate::agents::intermediation::carriage::settlement::{
    deadline_damages, delay_penalty, freight_settlement, freight_share, FreightSettlement,
};
use crate::agents::intermediation::partnership::purse::{
    credit_freight, tagged_debt_ended, MemberPurse,
};
use crate::agents::intermediation::{
    CarriageTerms, LateLiability, LoadingState, LossCause, Replacement, Settlement,
    SettlementStatus,
};
use crate::economy::markets::InventoryBasis;
use crate::stats::freight::FreightDelivery;
use crate::stats::{Account, Accrual, TransferKind};
use fes_core::Fx;

impl DetailedJob<'_> {
    pub(super) fn original_raid_losses(&self, id: i32) -> i32 {
        self.s.carriage_terms[&id]
            .losses
            .iter()
            .filter(|loss| loss.cause == LossCause::Raid)
            .map(|loss| loss.units)
            .sum()
    }

    pub(super) fn required_fault_replacement(&self, id: i32) -> i32 {
        let terms = &self.s.carriage_terms[&id];
        (terms.signed_units
            - terms.delivered_units
            - self.original_held(id)
            - self.original_raid_losses(id)
            - terms.allowance_units)
            .max(0)
    }

    /// The outstanding units eligible to be sourced, after the signed allowance.
    pub(in crate::agents::merchants) fn replacement_request(
        &self,
        id: i32,
    ) -> Option<(LossCause, i32)> {
        let terms = &self.s.carriage_terms[&id];
        // V25: a supply leg never orders a V15 replacement.
        if self.own_leg(id)
            || self.s.supply_legs.contains_key(&id)
            || terms.replacement.is_some()
            || self.r.turn < terms.deadline_turn
            || self.original_held(id) > 0
        {
            return None;
        }
        let fault = self.required_fault_replacement(id);
        if fault > 0 {
            return Some((LossCause::Spoilage, fault));
        }
        if self.s.carriage_agencies.contains_key(&id) {
            return None;
        }
        let nonraid =
            (terms.signed_units - terms.delivered_units - self.original_raid_losses(id)).max(0);
        let available_allowance = (terms.allowance_units - nonraid).max(0);
        let raid = (self.original_raid_losses(id) - available_allowance).max(0);
        (raid > 0).then_some((LossCause::Raid, raid))
    }

    pub(in crate::agents::merchants) fn settle_carriage_week(
        &mut self,
        id: i32,
        (original, replacement): (i32, i32),
    ) {
        let replacement_raided = self.s.carriage_assignments[&id]
            .replacement_losses
            .iter()
            .filter(|loss| loss.cause == LossCause::Raid)
            .map(|loss| loss.units)
            .sum::<i32>();
        {
            let terms = self.s.carriage_terms.get_mut(&id).unwrap();
            terms.delivered_units += original;
            if let Some(extra) = &mut terms.replacement {
                record_replacement_acceptance(extra, replacement, replacement_raided);
            }
        }
        self.count_deadline_fault(id);
        let close = self.carriage_cargo_closed(id);
        if close {
            if let Some(agency) = self.s.carriage_agencies.get(&id) {
                self.s.agency_terms.get_mut(agency).unwrap().loading = LoadingState::Unloaded;
            }
        }
        let claims_done = !close || self.pay_carriage_liability(id);
        let original_done = self.settle_original_freight(id, original, close);
        let replacement_done = self.settle_replacement_freight(id, replacement, close);
        if close && claims_done && original_done && replacement_done {
            let terms = self.s.carriage_terms.get_mut(&id).unwrap();
            terms.status = SettlementStatus::Closed;
            terms.closed_turn = Some(self.r.turn);
            if let Some(extra) = &mut terms.replacement {
                extra.status = SettlementStatus::Closed;
            }
        }
    }

    /// Freight for received units follows the lot to its sale, with the same cumulative
    /// rounding as escrow settlement. A carrier-funded replacement has already lost its
    /// tax basis in the week of the original cargo loss.
    pub(super) fn carriage_tax_basis(&self, id: i32, mut lot: CargoLot, accepted: i32) -> CargoLot {
        let terms = &self.s.carriage_terms[&id];
        if !lot.is_replacement()
            && (self.s.aggregate_carriage.contains_key(&id)
                || self.s.carriage_agencies.contains_key(&id))
        {
            return lot;
        }
        let Some(group) = self.group_of(terms.owner) else {
            return lot;
        };
        let mut basis = lot
            .basis
            .unwrap_or_else(|| InventoryBasis::tax_only(group, 0));
        let (principal, signed, delivered) = if lot.is_replacement() {
            let extra = terms.replacement.as_ref().expect("replacement cargo");
            if extra.cause != LossCause::Raid {
                lot.basis = Some(basis.with_tax(group, 0));
                return lot;
            }
            if self.s.aggregate_carriage.contains_key(&id) {
                return lot;
            }
            (
                extra.freight_deposited,
                extra.ordered_units,
                extra.delivered_units,
            )
        } else {
            (terms.freight, terms.signed_units, terms.delivered_units)
        };
        let prior = delivered + accepted;
        let freight = freight_share(principal, prior + lot.units, signed)
            - freight_share(principal, prior, signed);
        if freight > 0 {
            let basis_currency = lot.basis_currency.unwrap_or(terms.currency);
            let rate = if basis_currency == terms.currency {
                Fx::ONE_RAW
            } else {
                self.rate(terms.currency, basis_currency).raw()
            };
            let added = i128::from(freight) * i128::from(rate);
            basis = basis.with_tax(group, basis.tax_cost_raw(group).saturating_add(added));
            lot.basis = Some(basis);
            lot.basis_currency = Some(basis_currency);
        }
        lot
    }

    fn count_deadline_fault(&mut self, id: i32) {
        let terms = &self.s.carriage_terms[&id];
        if self.r.turn <= terms.deadline_turn || self.original_held(id) > 0 {
            return;
        }
        let relieved = terms
            .replacement
            .as_ref()
            .filter(|extra| extra.cause != LossCause::Raid)
            .map_or(0, |extra| extra.delivered_units + self.replacement_held(id));
        if self.r.turn <= terms.replacement_deadline_turn
            && self.required_fault_replacement(id) > relieved
        {
            self.count_carrier_fault(id);
        }
    }

    fn carriage_cargo_closed(&self, id: i32) -> bool {
        if self.original_held(id) > 0 || self.replacement_held(id) > 0 {
            return false;
        }
        let terms = &self.s.carriage_terms[&id];
        // R-43: a supply leg closes once nothing is held; raid losses stay due under supply.
        self.own_leg(id)
            || self.s.supply_legs.contains_key(&id)
            || self.s.carriage_agencies.contains_key(&id)
                && self.required_fault_replacement(id) == 0
            || terms.replacement.is_some()
            || self.r.turn > terms.replacement_deadline_turn
            || self.r.turn == terms.replacement_deadline_turn
                && self
                    .select_replacement(
                        self.s.carriage_assignments[&id].row as usize,
                        id,
                        if self.s.aggregate_carriage.contains_key(&id) {
                            self.aggregate_replacement_location(id)
                        } else {
                            self.s.node[self.s.carriage_assignments[&id].row as usize]
                        },
                    )
                    .is_none()
            || terms.delivered_units == terms.signed_units
            || self.r.turn >= terms.deadline_turn && self.replacement_request(id).is_none()
    }

    fn pay_carriage_liability(&mut self, id: i32) -> bool {
        if self.own_leg(id) {
            return true;
        }
        let terms = &self.s.carriage_terms[&id];
        let replaced = terms
            .replacement
            .as_ref()
            .filter(|extra| extra.cause != LossCause::Raid)
            .map_or(0, |extra| extra.delivered_units);
        let claim_units = (self.required_fault_replacement(id) - replaced).max(0);
        let damages = if claim_units == 0 {
            0
        } else {
            let Some(damages) = self.s.carriage_assignments[&id]
                .deadline_value
                .as_ref()
                .and_then(|valuation| deadline_damages(claim_units, valuation))
            else {
                return false;
            };
            damages
        };
        let progress = self.progress(id);
        let penalty = delay_penalty(
            terms.freight,
            terms.risk.weekly_penalty_permille,
            progress.fault_weeks,
            LossCause::Late,
        );
        let due_damages = damages - progress.damages_paid;
        let due_penalty = penalty - progress.penalties_paid;
        let late = progress.late_liability;
        let mut late = late.unwrap_or_else(|| LateLiability::since(self.r.turn));
        let owed_damages = due_damages + late.damages_interest;
        let owed_penalty = due_penalty + late.penalty_interest;
        let currency = terms.currency;
        let damages_currency = self.carriage_damages_currency(id);
        let carrier = terms.carrier;
        let owner = terms.owner;
        let shipper = terms.shipper;
        let link = [(id, progress.dispatch)];
        let damages_paid = self.carriage_payment(
            (carrier, owner),
            (owed_damages, damages_currency),
            TransferKind::CarriageDamages,
            &link,
        );
        let penalty_paid = self.carriage_payment(
            (carrier, shipper),
            (owed_penalty, currency),
            TransferKind::DelayPenalty,
            &link,
        );
        if let Account::Group(company) = carrier {
            let row = self.s.carriage_assignments[&id].row;
            for paid in [(damages_paid, damages_currency), (penalty_paid, currency)] {
                let coins = self.in_row_currency(row as usize, paid);
                tagged_debt_ended(self.book(), company, row, coins);
            }
        }
        let settled = damages_paid == owed_damages && penalty_paid == owed_penalty;
        {
            // Interest is paid last, so that it never counts as damages made good.
            let principal = |paid: i64, due: i64| paid.min(due.max(0));
            let damages_principal = principal(damages_paid, due_damages);
            let penalty_principal = principal(penalty_paid, due_penalty);
            late.damages_interest -= damages_paid - damages_principal;
            late.penalty_interest -= penalty_paid - penalty_principal;
            let progress = self.s.carriage_progress.get_mut(&id).unwrap();
            progress.damages_paid += damages_principal;
            progress.penalties_paid += penalty_principal;
            progress.late_liability = (!settled).then_some(late);
        }
        self.s.carriage_terms.get_mut(&id).unwrap().penalty = penalty;
        self.record_cash_relief(id, claim_units);
        self.record_liability_settlement(
            id,
            (currency, damages_currency),
            (damages_paid, penalty_paid),
        );
        settled
    }

    fn record_cash_relief(&mut self, id: i32, claim_units: i32) {
        let Some(agency) = self.s.carriage_agencies.get(&id) else {
            return;
        };
        let compensated = self.funded_damage_units(id, claim_units);
        let terms = self.s.agency_terms.get_mut(agency).unwrap();
        if terms.closed_turn.is_none() {
            terms.cash_compensated_units = terms.cash_compensated_units.max(compensated);
        }
    }

    fn record_liability_settlement(
        &mut self,
        id: i32,
        (currency, damages_currency): (i32, i32),
        (damages_paid, penalty_paid): (i64, i64),
    ) {
        if damages_currency != currency && damages_paid > 0 {
            self.record_carriage_settlement(
                id,
                Settlement {
                    damages: damages_paid,
                    ..cash_and_acceptance(self.r.turn, damages_currency, 0, 0, 0)
                },
            );
        }
        self.record_carriage_settlement(
            id,
            Settlement {
                turn: self.r.turn,
                currency,
                units: 0,
                payment: 0,
                refund: 0,
                damages: if damages_currency == currency {
                    damages_paid
                } else {
                    0
                },
                penalty: penalty_paid,
            },
        );
    }

    pub(super) fn carriage_damages_currency(&self, id: i32) -> i32 {
        self.s.carriage_agencies.get(&id).map_or_else(
            || self.s.carriage_terms[&id].currency,
            |agency| self.s.agency_terms[agency].currency,
        )
    }

    fn settle_original_freight(&mut self, id: i32, accepted: i32, close: bool) -> bool {
        let terms = &self.s.carriage_terms[&id];
        let progress = self.progress(id);
        let (eligible, fulfilled, settled_units) = self.original_freight_units(id, close);
        let close = close && settled_units;
        let delta = freight_settlement(
            terms.freight,
            eligible,
            terms.signed_units,
            progress.original_paid,
            progress.original_refunded,
            close,
        )
        .expect("original freight balance matches settlement history");
        let previously_delivered = freight_share(
            terms.freight,
            terms.delivered_units - accepted,
            terms.signed_units,
        );
        let freight_with_delivery = freight_share(terms.freight, fulfilled, terms.signed_units);
        let currency = terms.currency;
        let (paid, refunded) = self.settle_earned_freight(
            id,
            progress.dispatch,
            delta,
            progress.original_paid,
            previously_delivered,
            freight_with_delivery,
        );
        let progress = self.s.carriage_progress.get_mut(&id).unwrap();
        progress.original_paid += paid;
        progress.original_refunded += refunded;
        self.record_carriage_settlement(
            id,
            cash_and_acceptance(self.r.turn, currency, accepted, paid, refunded),
        );
        settled_units && paid == delta.pay && refunded == delta.refund
    }

    fn original_freight_units(&self, id: i32, close: bool) -> (i32, i32, bool) {
        let terms = &self.s.carriage_terms[&id];
        if !close {
            return (terms.delivered_units, terms.delivered_units, false);
        }
        let nonraid_missing =
            terms.signed_units - self.original_raid_losses(id) - terms.delivered_units;
        let allowed = terms.allowance_units.min(nonraid_missing);
        let replaced = terms
            .replacement
            .as_ref()
            .filter(|extra| extra.cause != LossCause::Raid)
            .map_or(0, |extra| extra.delivered_units);
        let due_units = (nonraid_missing - allowed - replaced).max(0);
        let compensated = self.funded_damage_units(id, due_units);
        let fulfilled = terms.delivered_units + replaced;
        (
            fulfilled + allowed + compensated,
            fulfilled,
            compensated == due_units,
        )
    }

    fn funded_damage_units(&self, id: i32, due_units: i32) -> i32 {
        self.s.carriage_assignments[&id]
            .deadline_value
            .as_ref()
            .map_or(0, |value| {
                crate::economy::settlement::funded_units(i64::from(due_units), |units| {
                    deadline_damages(units as i32, value)
                        .is_some_and(|claim| claim <= self.progress(id).damages_paid)
                }) as i32
            })
    }

    fn settle_replacement_freight(&mut self, id: i32, accepted: i32, close: bool) -> bool {
        let terms = &self.s.carriage_terms[&id];
        let Some(replacement) = &terms.replacement else {
            return true;
        };
        let delta = freight_settlement(
            replacement.freight_deposited,
            replacement.delivered_units,
            replacement.ordered_units,
            replacement.freight_paid,
            replacement.freight_refunded,
            close,
        )
        .expect("replacement freight balance matches settlement history");
        let previously_delivered = freight_share(
            replacement.freight_deposited,
            replacement.delivered_units - accepted,
            replacement.ordered_units,
        );
        let (paid, refunded) = self.settle_earned_freight(
            id,
            self.progress(id).replacement_dispatch,
            delta,
            replacement.freight_paid,
            previously_delivered,
            replacement.freight_paid + delta.pay,
        );
        let terms = self.s.carriage_terms.get_mut(&id).unwrap();
        let currency = terms.currency;
        let replacement = terms.replacement.as_mut().unwrap();
        replacement.freight_paid += paid;
        replacement.freight_refunded += refunded;
        self.record_carriage_settlement(
            id,
            cash_and_acceptance(self.r.turn, currency, accepted, paid, refunded),
        );
        paid == delta.pay && refunded == delta.refund
    }

    fn settle_earned_freight(
        &mut self,
        id: i32,
        dispatch: i32,
        delta: FreightSettlement,
        previously_paid: i64,
        previously_delivered: i64,
        freight_with_delivery: i64,
    ) -> (i64, i64) {
        let unpaid = self
            .s
            .earned_freight_unpaid
            .get(&dispatch)
            .copied()
            .unwrap_or(0);
        // The delivered share also covers carriage saved before earnings were journaled.
        let recorded = (previously_paid + unpaid).max(previously_delivered);
        let earned = previously_paid + delta.pay;
        let new_earnings = earned - recorded;
        if new_earnings > 0 {
            let terms = &self.s.carriage_terms[&id];
            self.s.journal.accrue_freight(
                Accrual {
                    week: self.r.turn,
                    payer: terms.shipper,
                    payee: terms.carrier,
                    amount: new_earnings,
                    kind: TransferKind::CarriageFreight,
                },
                FreightDelivery {
                    contract: id,
                    dispatch,
                    destination: self.s.carriage_assignments[&id].destination,
                    currency: terms.currency,
                    unallocated_fee: earned - recorded.max(freight_with_delivery),
                },
            );
        }
        let (paid, refunded) = self.post_escrow_share(id, dispatch, (delta.pay, delta.refund));
        let unpaid = delta.pay - paid;
        if unpaid > 0 {
            self.s.earned_freight_unpaid.insert(dispatch, unpaid);
        } else {
            self.s.earned_freight_unpaid.remove(&dispatch);
        }
        (paid, refunded)
    }

    fn post_escrow_share(
        &mut self,
        id: i32,
        dispatch: i32,
        (earned, refund): (i64, i64),
    ) -> (i64, i64) {
        let terms: &CarriageTerms = &self.s.carriage_terms[&id];
        let (carrier, shipper, currency) = (terms.carrier, terms.shipper, terms.currency);
        let escrow = Account::ContractEscrow(id);
        let links = [(id, dispatch)];
        let paid = self.carriage_payment(
            (escrow, carrier),
            (earned, currency),
            TransferKind::CarriageFreight,
            &links,
        );
        if let Account::Group(company) = carrier {
            let row = self.s.carriage_assignments[&id].row;
            let coins = self.in_row_currency(row as usize, (paid, currency));
            credit_freight(self.book(), company, coins, &[(row, 1)]);
        }
        let refunded = self.carriage_payment(
            (escrow, shipper),
            (refund, currency),
            TransferKind::Withdraw,
            &links,
        );
        (paid, refunded)
    }

    fn record_carriage_settlement(&mut self, id: i32, entry: Settlement) {
        if entry.units > 0
            || entry.payment > 0
            || entry.refund > 0
            || entry.damages > 0
            || entry.penalty > 0
        {
            self.s
                .carriage_terms
                .get_mut(&id)
                .unwrap()
                .settlements
                .push(entry);
        }
    }
}

fn record_replacement_acceptance(extra: &mut Replacement, accepted: i32, raided: i32) {
    extra.delivered_units += accepted;
    if extra.cause == LossCause::Raid {
        extra.waived_units = raided;
    }
}

fn cash_and_acceptance(
    turn: i32,
    currency: i32,
    units: i32,
    payment: i64,
    refund: i64,
) -> Settlement {
    Settlement {
        turn,
        currency,
        units,
        payment,
        refund,
        damages: 0,
        penalty: 0,
    }
}
