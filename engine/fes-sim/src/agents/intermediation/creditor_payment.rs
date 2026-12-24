//! A debt paid in the coins its creditor uses: the creditor may have moved to another currency, or
//! live in another one than the company that made the debt.
use super::hiring::{pay_from_unit_with, Conversion};
use super::partnership::call::Funding;
use super::tax_books::account_currency;
use super::Debt;
use crate::economy::settlement::exchange::cost_with_fee;
use crate::economy::CurrencyState;
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::Fx;

#[derive(Clone, Copy)]
pub(crate) struct CreditorPayment {
    pub(crate) payee: Account,
    /// Coins to pay now, in the payee's currency.
    pub(crate) due: i64,
    pub(crate) currency: i32,
    /// The payment that ends the debt.
    whole: i64,
    /// The debt and its currency.
    owed: (i64, i32),
}

impl CreditorPayment {
    pub(crate) fn new(
        world: &WorldState,
        nodes: &NodeTable,
        payee: Account,
        owed: (i64, i32),
    ) -> Self {
        let currency = match payee {
            Account::Households(node) => Some(node_currency(nodes, node)),
            _ => account_currency(world, nodes, payee),
        };
        let currency = currency.unwrap_or(owed.1);
        let whole = if currency == owed.1 || owed.0 <= 0 {
            owed.0
        } else {
            let rates = world.get::<CurrencyState>();
            // A debt below one coin of the creditor ends with that coin.
            let coins = rates.convert(owed.0, owed.1 as usize, currency as usize);
            coins.max(1)
        };
        Self {
            payee,
            due: whole,
            currency,
            whole,
            owed,
        }
    }

    pub(crate) fn of(world: &WorldState, nodes: &NodeTable, debt: &Debt) -> Self {
        let owed = (debt.outstanding, debt.currency);
        Self::new(world, nodes, debt.creditor, owed)
    }

    /// Coins of the payer's currency that end the debt.
    pub(crate) fn cost(&self, world: &WorldState, fee_rate: Fx, from: i32) -> i64 {
        if self.currency == from {
            return self.whole;
        }
        let rates = world.get::<CurrencyState>();
        let rate = rates.rate(from as usize, self.currency as usize);
        cost_with_fee(self.whole, rate, fee_rate)
    }

    /// Pays no more than `coins` of the payer's currency reach.
    pub(crate) fn within(
        mut self,
        world: &WorldState,
        conversion: &Conversion,
        (coins, from): (i64, i32),
    ) -> Self {
        let reach = conversion.reach(world, coins, (from, self.currency));
        self.due = self.whole.min(reach);
        self
    }

    /// Returns the coins received; what the exchange does not give stays owed.
    pub(crate) fn pay(
        &self,
        world: &mut WorldState,
        nodes: &NodeTable,
        conversion: &mut Conversion,
        (debt, kind): (&Debt, TransferKind),
        funding: Funding,
    ) -> i64 {
        let payment = Debt {
            currency: self.currency,
            outstanding: self.due,
            ..debt.clone()
        };
        pay_from_unit_with(world, nodes, Some(conversion), &payment, kind, funding)
    }

    /// What coins the payee got discharge of the debt, in its currency.
    pub(crate) fn discharged(&self, world: &WorldState, received: i64) -> i64 {
        if received == self.whole {
            return self.owed.0;
        }
        let rates = world.get::<CurrencyState>();
        let coins = rates.convert(received, self.currency as usize, self.owed.1 as usize);
        coins.min(self.owed.0)
    }
}

/// Pays a debt in the creditor's coins. Returns what it discharges.
pub(crate) fn pay_creditor(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (debt, kind): (&Debt, TransferKind),
    funding: Funding,
) -> i64 {
    let payment = CreditorPayment::of(world, nodes, debt);
    let received = payment.pay(world, nodes, conversion, (debt, kind), funding);
    payment.discharged(world, received)
}
