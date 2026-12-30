//! A payment to somebody who may hold another coin. The payer bears the exchange's fee.
use super::exchange::{
    cost_with_fee, source_to_cover, CurrencyPair, ExchangeBudget, ExchangeFill, ExchangePayment,
    FeePayer,
};
use crate::agents::intermediation::tax::defer_tax_fx_fee;
use crate::economy::markets::lot_owner_currency;
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;
use fes_data::SimulationConfig;

/// How far an amount is owed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exact {
    /// The payee gets the amount, in its own coin, or nobody pays anything.
    Whole,
    /// The amount is in the payer's coin and paid as far as its cash and the exchange reach.
    AsFar,
}

/// The way of coins from one purse to another at this week's rate.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CoinRoute {
    payer: Account,
    payee: Account,
    pair: CurrencyPair,
    rate: Fx,
    fee_rate: Fx,
}

impl CoinRoute {
    pub fn between(
        world: &WorldState,
        (nodes, config): (&NodeTable, &SimulationConfig),
        (payer, payee): (Account, Account),
    ) -> Option<Self> {
        let coin = |purse| lot_owner_currency(world, nodes, purse);
        let pair = (coin(payer)?, coin(payee)?);
        let rates = world.get::<CurrencyState>();
        let rate = rates.rate(pair.0 as usize, pair.1 as usize);
        (rate > Fx::ZERO).then_some(Self {
            payer,
            payee,
            pair,
            rate,
            fee_rate: config.exchange_fee,
        })
    }

    pub fn is_one_coin(&self) -> bool {
        self.pair.0 == self.pair.1
    }

    /// What it takes from the payer that the payee gets `amount`.
    pub fn cost(&self, amount: i64) -> i64 {
        if self.is_one_coin() {
            return amount;
        }
        cost_with_fee(amount, self.rate, self.fee_rate)
    }

    /// `coins` of the payer with the fee of the exchange on them.
    pub fn with_fee(&self, coins: i64) -> i64 {
        if self.is_one_coin() {
            return coins;
        }
        coins.saturating_add(self.fee_rate.mul_int(coins))
    }

    /// Whether the exchange can still give the payee `amount` this week.
    pub fn reaches(&self, world: &WorldState, amount: i64) -> bool {
        let reserve = Account::InternationalReserve(self.pair.1).spendable(world);
        let left = ExchangeBudget::available_in_world(world, self.pair);
        self.is_one_coin() || amount <= left.min(reserve.unwrap_or(0))
    }

    /// Pays; what left the payer, what came to the payee, and the fee.
    pub fn pay(
        &self,
        world: &mut WorldState,
        (amount, kind): (i64, TransferKind),
        how: Exact,
    ) -> ExchangeFill {
        if self.is_one_coin() {
            return self.hand_over(world, (amount, kind), how);
        }
        let (source, destination_limit) = match how {
            Exact::Whole => (source_to_cover(amount, self.rate), amount),
            Exact::AsFar => (amount, i64::MAX),
        };
        let payment = ExchangePayment {
            pair: self.pair,
            payer: self.payer,
            payee: self.payee,
            amount: source,
            destination_limit,
            rate: self.rate,
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Payer,
            kind,
            turn: world.get::<SimClock>().turn,
        };
        let first = world.journal.records().len();
        let mut budget = ExchangeBudget::take(world);
        let fill = match how {
            Exact::Whole => budget.pay_exactly(world, payment),
            Exact::AsFar => budget.convert_and_pay(world, payment),
        };
        budget.put_back(world);
        defer_tax_fx_fee(world, first);
        fill.unwrap_or_default()
    }

    fn hand_over(
        &self,
        world: &mut WorldState,
        (amount, kind): (i64, TransferKind),
        how: Exact,
    ) -> ExchangeFill {
        let held = self.payer.spendable(world).unwrap_or(0);
        if how == Exact::Whole && held < amount {
            return ExchangeFill::default();
        }
        let coins = transfer(world, self.payer, self.payee, amount, kind);
        ExchangeFill {
            source: coins,
            destination: coins,
            fee: 0,
        }
    }
}
