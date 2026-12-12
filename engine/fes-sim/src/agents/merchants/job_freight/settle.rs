use super::DetailedJob;
use crate::agents::intermediation::carriage::settlement::{
    deadline_damages, delay_penalty, freight_settlement,
};
use crate::agents::intermediation::{
    CarriageTerms, LossCause, Replacement, Settlement, SettlementStatus,
};
use crate::stats::{Account, TransferKind};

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
        if terms.replacement.is_some()
            || self.r.turn < terms.deadline_turn
            || self.original_held(id) > 0
        {
            return None;
        }
        let fault = self.required_fault_replacement(id);
        if fault > 0 {
            return Some((LossCause::Spoilage, fault));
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
        terms.replacement.is_some()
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
        let currency = terms.currency;
        let carrier = terms.carrier;
        let owner = terms.owner;
        let shipper = terms.shipper;
        let link = [(id, progress.dispatch)];
        let damages_paid = self.carriage_payment(
            (carrier, owner),
            (due_damages, currency),
            TransferKind::CarriageDamages,
            &link,
        );
        let penalty_paid = self.carriage_payment(
            (carrier, shipper),
            (due_penalty, currency),
            TransferKind::DelayPenalty,
            &link,
        );
        {
            let progress = self.s.carriage_progress.get_mut(&id).unwrap();
            progress.damages_paid += damages_paid;
            progress.penalties_paid += penalty_paid;
        }
        self.s.carriage_terms.get_mut(&id).unwrap().penalty = penalty;
        self.record_carriage_settlement(
            id,
            Settlement {
                turn: self.r.turn,
                currency,
                units: 0,
                payment: 0,
                refund: 0,
                damages: damages_paid,
                penalty: penalty_paid,
            },
        );
        damages_paid == due_damages && penalty_paid == due_penalty
    }

    fn settle_original_freight(&mut self, id: i32, accepted: i32, close: bool) -> bool {
        let terms = &self.s.carriage_terms[&id];
        let progress = self.progress(id);
        let (eligible, settled_units) = self.original_freight_units(id, close);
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
        let (paid, refunded) =
            self.post_escrow_share(id, progress.dispatch, (delta.pay, delta.refund));
        let currency = self.s.carriage_terms[&id].currency;
        let progress = self.s.carriage_progress.get_mut(&id).unwrap();
        progress.original_paid += paid;
        progress.original_refunded += refunded;
        self.record_carriage_settlement(
            id,
            cash_and_acceptance(self.r.turn, currency, accepted, paid, refunded),
        );
        settled_units && paid == delta.pay && refunded == delta.refund
    }

    fn original_freight_units(&self, id: i32, close: bool) -> (i32, bool) {
        let terms = &self.s.carriage_terms[&id];
        if !close {
            return (terms.delivered_units, false);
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
        let compensated = self.s.carriage_assignments[&id]
            .deadline_value
            .as_ref()
            .map_or(0, |value| {
                crate::economy::settlement::funded_units(i64::from(due_units), |units| {
                    deadline_damages(units as i32, value)
                        .is_some_and(|claim| claim <= self.progress(id).damages_paid)
                }) as i32
            });
        (
            terms.delivered_units + allowed + replaced + compensated,
            compensated == due_units,
        )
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
        let (paid, refunded) = self.post_escrow_share(
            id,
            self.progress(id).replacement_dispatch,
            (delta.pay, delta.refund),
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
