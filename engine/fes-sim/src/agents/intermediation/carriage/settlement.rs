//! Whole-coin carriage settlement amounts in the principal currency.

use crate::agents::intermediation::{CarriageProgress, CarriageTerms, DeadlineValue, LossCause};
use fes_core::Fx;

/// Floor the earned freight for one escrow leg or the additional deposit for replacement units.
/// `eligible` is the number of units that qualify under that leg's terms.
pub fn freight_share(deposit: i64, eligible: i32, signed: i32) -> i64 {
    assert!(deposit >= 0 && signed > 0 && (0..=signed).contains(&eligible));
    (i128::from(deposit) * i128::from(eligible) / i128::from(signed)) as i64
}

/// Exact fixed-cost component of an aggregate quote, as a numerator and denominator.
/// The utilization fraction must already include the V45 floor or the opening observation.
pub fn aggregate_fixed_cost(
    weekly_wage: i64,
    weekly_upkeep: i64,
    travel_weeks: i32,
    (utilized, available): (i64, i64),
) -> (i128, i64) {
    assert!(weekly_wage >= 0 && weekly_upkeep >= 0 && travel_weeks >= 0);
    assert!(0 < utilized && utilized <= available);
    let wage = i128::from(weekly_wage) * i128::from(available);
    let upkeep = i128::from(weekly_upkeep) * i128::from(utilized);
    ((wage + upkeep) * i128::from(travel_weeks), utilized)
}

/// The cumulative capped penalty for an original or replacement leg.
/// Pass the cause of the underlying shortfall. V43 exempts both raid legs.
pub fn delay_penalty(freight: i64, weekly_permille: i32, late_weeks: i32, cause: LossCause) -> i64 {
    assert!(freight >= 0 && weekly_permille >= 0 && late_weeks >= 0);
    if cause == LossCause::Raid {
        return 0;
    }
    let freight = i128::from(freight);
    let accrued = freight * i128::from(weekly_permille) * i128::from(late_weeks) / 1_000;
    accrued.min(freight) as i64
}

/// Test V15 after the caller finds a deadline-feasible quote for the whole quantity.
/// All values refer to the same number of units and use the principal currency.
pub fn replacement_pays(destination_value: i128, purchase_cost: i128, extra_freight: i64) -> bool {
    assert!(destination_value >= 0 && purchase_cost >= 0 && extra_freight >= 0);
    destination_value - purchase_cost > i128::from(extra_freight)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplacementTerms {
    pub cause: LossCause,
    pub units: i32,
    pub deadline: i32,
    /// Destination value of `units` in the principal currency.
    pub destination_value: i128,
    pub extra_freight: i64,
    pub budget: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplacementQuote {
    pub node: i32,
    pub cell: usize,
    pub arrival_turn: i32,
    pub available_units: i32,
    /// Total debit in the principal currency for the requested units.
    pub purchase_cost: i64,
}

/// Choose the cheapest feasible full order, with stable ties in node and cell order.
pub fn choose_replacement(
    terms: ReplacementTerms,
    quotes: impl IntoIterator<Item = ReplacementQuote>,
) -> Option<ReplacementQuote> {
    if terms.units <= 0 || terms.destination_value < 0 || terms.extra_freight < 0 {
        return None;
    }
    let purchase_budget = terms.budget.checked_sub(terms.extra_freight)?;
    quotes
        .into_iter()
        .filter(|quote| {
            quote.node >= 0
                && (0..=terms.deadline).contains(&quote.arrival_turn)
                && quote.available_units >= terms.units
                && (1..=purchase_budget).contains(&quote.purchase_cost)
                && (terms.cause != LossCause::Raid
                    || replacement_pays(
                        terms.destination_value,
                        i128::from(quote.purchase_cost),
                        terms.extra_freight,
                    ))
        })
        .min_by_key(|quote| (quote.purchase_cost, quote.node, quote.cell))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightSettlement {
    pub pay: i64,
    pub refund: i64,
    pub balance: i64,
}

/// Compute the next transfer amounts for one escrow leg from cumulative eligible units.
/// Include allowed non-raid shrinkage and settled carrier fault in original eligible units.
pub fn freight_settlement(
    deposit: i64,
    eligible: i32,
    signed: i32,
    paid: i64,
    refunded: i64,
    closed: bool,
) -> Option<FreightSettlement> {
    if deposit < 0 || signed <= 0 || !(0..=signed).contains(&eligible) {
        return None;
    }
    let earned = freight_share(deposit, eligible, signed);
    let unearned = deposit - earned;
    if !(0..=earned).contains(&paid) || !(0..=unearned).contains(&refunded) {
        return None;
    }
    let refund = if closed { unearned - refunded } else { 0 };
    Some(FreightSettlement {
        pay: earned - paid,
        refund,
        balance: unearned - refunded - refund,
    })
}

/// Floor the entire claim at the deadline valuation rate, retaining the fractional unit value.
pub fn deadline_damages(units: i32, value: &DeadlineValue) -> Option<i64> {
    if units < 0 || value.unit_price < 0 || value.to_principal_raw < 0 {
        return None;
    }
    let value_at_destination = i128::from(units) * i128::from(value.unit_price);
    let exact = value_at_destination.checked_mul(i128::from(value.to_principal_raw))?;
    i64::try_from(exact / i128::from(Fx::ONE_RAW)).ok()
}

impl CarriageTerms {
    /// The units the carrier answers for: neither delivered, held, robbed, allowed nor replaced.
    pub(crate) fn missing_units(&self, original_held: i32) -> i32 {
        let raids = self.losses.iter();
        let raids = raids.filter(|loss| loss.cause == LossCause::Raid);
        let replaced = self
            .replacement
            .as_ref()
            .filter(|extra| extra.cause != LossCause::Raid)
            .map_or(0, |extra| extra.delivered_units);
        let raided: i64 = raids.map(|loss| i64::from(loss.units)).sum();
        let settled = [
            self.delivered_units,
            original_held,
            self.allowance_units,
            replaced,
        ];
        let settled = settled.map(i64::from).iter().sum::<i64>() + raided;
        let signed = i64::from(self.signed_units.max(0));
        (signed - settled).clamp(0, signed) as i32
    }

    /// T2: whether an ended carriage was late or lost goods by the carrier's own fault. It gave
    /// back `original_held`.
    pub(crate) fn failed(&self, progress: Option<&CarriageProgress>, original_held: i32) -> bool {
        let late = progress.is_some_and(|progress| progress.fault_weeks > 0);
        let replaced = self.replacement.as_ref();
        late || replaced.is_some_and(|extra| extra.cause != LossCause::Raid)
            || self.missing_units(original_held) > 0
    }

    /// Damages and delay penalty still to pay on an open carriage that holds no goods any more.
    pub(crate) fn unpaid_liability(
        &self,
        value: Option<&DeadlineValue>,
        progress: &CarriageProgress,
    ) -> (i64, i64) {
        let damages = value.and_then(|value| deadline_damages(self.missing_units(0), value));
        (
            damages.map_or(0, |damages| (damages - progress.damages_paid).max(0)),
            (self.penalty - progress.penalties_paid).max(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        choose_replacement, deadline_damages, delay_penalty, freight_settlement, freight_share,
        replacement_pays, FreightSettlement, ReplacementQuote, ReplacementTerms,
    };
    use crate::agents::intermediation::{DeadlineValue, LossCause};
    use fes_core::Fx;

    #[test]
    fn picks_the_cheapest_whole_funded_quote_that_can_arrive_by_the_deadline() {
        let terms = ReplacementTerms {
            cause: LossCause::Raid,
            units: 18,
            deadline: 10,
            destination_value: 216,
            extra_freight: 9,
            budget: 172,
        };
        let winner = ReplacementQuote {
            node: 2,
            cell: 4,
            arrival_turn: 10,
            available_units: 18,
            purchase_cost: 162,
        };
        let quotes = [
            ReplacementQuote { node: 3, ..winner },
            ReplacementQuote { cell: 5, ..winner },
            ReplacementQuote {
                arrival_turn: 11,
                purchase_cost: 130,
                ..winner
            },
            ReplacementQuote {
                available_units: 17,
                purchase_cost: 140,
                ..winner
            },
            ReplacementQuote {
                node: 1,
                purchase_cost: 163,
                ..winner
            },
            winner,
        ];
        assert_eq!(choose_replacement(terms, quotes), Some(winner));
        assert_eq!(
            choose_replacement(terms, quotes.into_iter().rev()),
            Some(winner)
        );
        assert_eq!(
            choose_replacement(
                ReplacementTerms {
                    budget: 170,
                    ..terms
                },
                [winner]
            ),
            None
        );
        let break_even = ReplacementTerms {
            destination_value: 171,
            ..terms
        };
        assert_eq!(choose_replacement(break_even, [winner]), None);
        assert_eq!(
            choose_replacement(
                ReplacementTerms {
                    cause: LossCause::Late,
                    destination_value: 100,
                    extra_freight: 0,
                    budget: 162,
                    ..break_even
                },
                [winner]
            ),
            Some(winner)
        );
    }

    #[test]
    fn freight_releases_only_newly_earned_coins_and_refunds_at_closure() {
        assert_eq!(
            freight_settlement(50, 80, 100, 30, 0, false),
            Some(FreightSettlement {
                pay: 10,
                refund: 0,
                balance: 10
            })
        );
        assert_eq!(
            freight_settlement(50, 80, 100, 40, 0, true),
            Some(FreightSettlement {
                pay: 0,
                refund: 10,
                balance: 0
            })
        );
        assert_eq!(
            freight_settlement(50, 80, 100, 40, 10, true),
            Some(FreightSettlement {
                pay: 0,
                refund: 0,
                balance: 0
            })
        );
        assert_eq!(
            freight_settlement(9, 15, 18, 0, 0, true),
            Some(FreightSettlement {
                pay: 7,
                refund: 2,
                balance: 0
            })
        );
        assert_eq!(
            freight_settlement(50, 90 + 2 + 8, 100, 45, 0, true),
            Some(FreightSettlement {
                pay: 5,
                refund: 0,
                balance: 0
            })
        );
        assert_eq!(freight_settlement(50, 80, 100, 41, 0, true), None);
    }

    #[test]
    fn damages_floor_once_at_the_deadline_rate_and_reject_overflow() {
        let mut value = DeadlineValue {
            unit_price: 1,
            currency: 2,
            to_principal_raw: Fx::from_ratio(3, 2).raw(),
        };
        assert_eq!(deadline_damages(3, &value), Some(4));
        value.unit_price = 12;
        value.to_principal_raw = Fx::ONE_RAW;
        assert_eq!(deadline_damages(8, &value), Some(96));
        value.unit_price = i64::MAX;
        assert_eq!(deadline_damages(1, &value), Some(i64::MAX));
        assert_eq!(deadline_damages(2, &value), None);
        value.to_principal_raw = i64::MAX;
        assert_eq!(deadline_damages(i32::MAX, &value), None);
    }

    #[test]
    fn raid_escrows_match_the_original_and_replacement_legs() {
        let original = freight_share(50, 80, 100);
        let extra = freight_share(50, 18, 100);
        let replacement = freight_share(extra, 15, 18);
        assert_eq!((original, extra, replacement), (40, 9, 7));
        assert_eq!(
            50 + extra,
            original + replacement + (50 - original) + (extra - replacement)
        );
        assert_eq!(delay_penalty(50, 50, 4, LossCause::Raid), 0);
        assert_eq!(delay_penalty(extra, 50, 4, LossCause::Raid), 0);
        assert!(replacement_pays(216, 162, extra));
        assert!(!replacement_pays(162, 162, extra));
        assert!(!replacement_pays(171, 162, extra));
    }

    #[test]
    fn late_penalty_floors_once_and_caps_at_signed_freight() {
        assert_eq!(delay_penalty(11, 125, 3, LossCause::Late), 4);
        assert_eq!(delay_penalty(11, 125, 4, LossCause::Late), 5);
        assert_eq!(delay_penalty(1_000, 1, 1, LossCause::Late), 1);
        assert_eq!(delay_penalty(50, 50, 4, LossCause::Spoilage), 10);
        assert_eq!(delay_penalty(50, 50, 100, LossCause::Late), 50);
        assert_eq!(
            delay_penalty(i64::MAX, i32::MAX, i32::MAX, LossCause::Late),
            i64::MAX
        );
    }
}
