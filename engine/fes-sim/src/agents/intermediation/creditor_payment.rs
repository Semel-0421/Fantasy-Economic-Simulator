//! A debt paid in the coins its creditor uses: the creditor may have moved to another currency, or
//! live in another one than the company that made the debt.
use super::hiring::Conversion;
use super::tax_books::account_currency;
use super::Debt;
use crate::economy::settlement::exchange::{
    cost_with_fee, source_to_cover, ExchangePayment, FeePayer,
};
use crate::economy::settlement::funded_units;
use crate::economy::CurrencyState;
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;

/// What a debt costs in the payee's coins. A part of `n` coins of the debt costs what the rest is
/// worth less, so the parts add up to the whole whatever they are.
#[derive(Clone, Copy)]
pub(crate) struct CreditorPayment {
    pub(crate) payee: Account,
    /// Coins of the payee that end the debt.
    pub(crate) whole: i64,
    currency: i32,
    owed: i64,
    /// Coins of the payee for one of the debt.
    rate: Fx,
}

/// What a payment did: the payer's coins with the fee, the payee's, and those of the debt.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Paid {
    pub(crate) spent: i64,
    pub(crate) received: i64,
    pub(crate) discharged: i64,
    /// The payer had the coins for more, the exchange had not.
    pub(crate) waits: bool,
}

impl CreditorPayment {
    pub(crate) fn new(
        world: &WorldState,
        nodes: &NodeTable,
        payee: Account,
        (owed, signed): (i64, i32),
    ) -> Self {
        let currency = match payee {
            Account::Households(node) => Some(node_currency(nodes, node)),
            _ => account_currency(world, nodes, payee),
        };
        let currency = currency.unwrap_or(signed);
        let rates = world.get::<CurrencyState>();
        let rate = rates.rate(signed as usize, currency as usize);
        Self {
            payee,
            whole: worth(owed, rate),
            currency,
            owed,
            rate,
        }
    }

    /// Coins of the payer's currency that end the debt.
    pub(crate) fn cost(&self, world: &WorldState, fee_rate: Fx, from: i32) -> i64 {
        let terms = Terms::of(world, fee_rate, (from, self.currency));
        cost_with_fee(self.whole, terms.rate, terms.fee_rate)
    }

    /// `cost`, of the part the exchange can pay now.
    pub(crate) fn cost_now(&self, world: &WorldState, conversion: &Conversion, from: i32) -> i64 {
        let pair = (from, self.currency);
        let terms = Terms::of(world, conversion.fee_rate, pair);
        if terms.rate <= Fx::ZERO {
            return 0;
        }
        let available = conversion.budget.available_now(world, pair);
        let part = funded_units(self.owed, |part| self.price(part) <= available);
        cost_with_fee(self.price(part), terms.rate, terms.fee_rate)
    }

    /// Coins of the payee for `part` of the debt.
    fn price(&self, part: i64) -> i64 {
        self.whole - worth(self.owed - part, self.rate)
    }

    /// Pays the largest part of the debt that `limit` coins of the payer and the exchange reach.
    /// Less than one coin of the debt is not paid.
    pub(crate) fn pay(
        &self,
        world: &mut WorldState,
        nodes: &NodeTable,
        conversion: &mut Conversion,
        (payer, kind): (Account, TransferKind),
        limit: i64,
    ) -> Paid {
        let Some(from) = account_currency(world, nodes, payer) else {
            return Paid::default();
        };
        let pair = (from, self.currency);
        let terms = Terms::of(world, conversion.fee_rate, pair);
        let funds = payer.spendable(world).unwrap_or(0).min(limit);
        let reaches = |part| cost_with_fee(self.price(part), terms.rate, terms.fee_rate) <= funds;
        let wanted = funded_units(self.owed, reaches);
        let available = conversion.budget.available_now(world, pair);
        let part = funded_units(wanted, |part| self.price(part) <= available);
        let mut paid = Paid {
            waits: part < wanted,
            ..Paid::default()
        };
        let received = self.price(part);
        if received == 0 {
            return paid;
        }
        let payment = ExchangePayment {
            pair,
            payer,
            payee: self.payee.canonical(world),
            amount: source_to_cover(received, terms.rate),
            destination_limit: received,
            rate: terms.rate,
            fee_rate: terms.fee_rate,
            fee_payer: FeePayer::Payer,
            kind,
            turn: world.get::<SimClock>().turn,
        };
        if let Some(fill) = conversion.budget.pay_exactly(world, payment) {
            paid.spent = fill.source + fill.fee;
            paid.received = received;
            paid.discharged = part;
        }
        paid
    }
}

/// A debt costs at least `LEAST_DEBT_COST` of the creditor's coins, or as many as it has units.
fn worth(owed: i64, rate: Fx) -> i64 {
    match owed {
        ..=0 => 0,
        _ => rate
            .mul_int(owed)
            .max(fes_data::money::LEAST_DEBT_COST.min(owed)),
    }
}

/// The rate and the fee between a payer and a payee; one currency has no fee.
struct Terms {
    rate: Fx,
    fee_rate: Fx,
}

impl Terms {
    fn of(world: &WorldState, fee_rate: Fx, (from, to): (i32, i32)) -> Self {
        let rates = world.get::<CurrencyState>();
        Self {
            rate: rates.rate(from as usize, to as usize),
            fee_rate: if from == to { Fx::ZERO } else { fee_rate },
        }
    }
}

/// Pays a debt in the creditor's coins. Returns what it discharges.
pub(crate) fn pay_creditor(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (debt, kind): (&Debt, TransferKind),
) -> i64 {
    let owed = (debt.outstanding, debt.currency);
    let payment = CreditorPayment::new(world, nodes, debt.creditor, owed);
    let parties = (debt.debtor, kind);
    let paid = payment.pay(world, nodes, conversion, parties, i64::MAX);
    paid.discharged
}
