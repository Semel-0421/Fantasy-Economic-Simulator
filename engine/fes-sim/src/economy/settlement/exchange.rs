//! Turn-local international reserve capacity and cash settlement.
use super::funded_units;
use crate::stats::{Account, Journal, Record, TransferKind};
use fes_core::Fx;
use std::collections::BTreeMap;

/// A directed pair of source and destination currency IDs.
pub(crate) type CurrencyPair = (i32, i32);

/// One budget per turn, shared by all participating settlement paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExchangeBudget {
    free: Vec<i64>,
    held: BTreeMap<CurrencyPair, i64>,
}

impl ExchangeBudget {
    /// Save form, for a week left open (`core.turn_opening`).
    pub(crate) fn write(&self, w: &mut fes_core::io::DotNetWriter<Vec<u8>>) {
        w.write_i32(self.free.len() as i32).unwrap();
        self.free.iter().for_each(|&f| w.write_i64(f).unwrap());
        w.write_i32(self.held.len() as i32).unwrap();
        for (&(from, to), &amount) in &self.held {
            w.write_i32(from).unwrap();
            w.write_i32(to).unwrap();
            w.write_i64(amount).unwrap();
        }
    }

    /// Reads `write`'s form. The caller checks `currencies` against the world's reserves.
    pub(crate) fn read(r: &mut fes_core::io::DotNetReader) -> Result<Self, fes_core::io::IoError> {
        let bad = || fes_core::io::IoError::InvalidLength;
        let currencies = usize::try_from(r.read_i32()?).map_err(|_| bad())?;
        if currencies > 1024 {
            return Err(bad());
        }
        let free = (0..currencies)
            .map(|_| r.read_i64())
            .collect::<Result<Vec<_>, _>>()?;
        let held_len = usize::try_from(r.read_i32()?).map_err(|_| bad())?;
        if held_len > currencies * currencies || free.iter().any(|&f| f < 0) {
            return Err(bad());
        }
        let mut held = BTreeMap::new();
        for _ in 0..held_len {
            let pair = (r.read_i32()?, r.read_i32()?);
            let amount = r.read_i64()?;
            let valid = |c: i32| usize::try_from(c).is_ok_and(|c| c < currencies);
            if !valid(pair.0) || !valid(pair.1) || pair.0 == pair.1 || amount < 0 {
                return Err(bad());
            }
            if held.insert(pair, amount).is_some() {
                return Err(bad());
            }
        }
        // Releasing every hold must fit: free plus all holds into a currency stays an i64.
        let mut gross = free.clone();
        for (&(_, to), &amount) in &held {
            gross[to as usize] = gross[to as usize].checked_add(amount).ok_or_else(bad)?;
        }
        Ok(Self { free, held })
    }

    #[cfg(feature = "testing")]
    pub(crate) fn live_limits(&self) -> Vec<i64> {
        let mut limits = vec![self.free.len() as i64];
        limits.extend_from_slice(&self.free);
        for (&(from, to), &amount) in &self.held {
            limits.extend([i64::from(from), i64::from(to), amount]);
        }
        limits
    }
    /// Borrow the turn's budget across a buffered job. Return it with `put_back`.
    pub(crate) fn take(world: &mut crate::WorldState) -> Self {
        let turn = world.get::<crate::SimClock>().turn;
        if let Some((opened, budget)) = world.exchange_budget.take() {
            if opened == turn {
                return budget;
            }
        }
        Self::new(
            world
                .try_get::<crate::agents::BankState>()
                .map_or(&[], |bank| bank.international_reserve.as_slice()),
        )
    }

    /// Return the budget before another settlement path runs.
    pub(crate) fn put_back(self, world: &mut crate::WorldState) {
        debug_assert!(world.exchange_budget.is_none());
        world.exchange_budget = Some((world.get::<crate::SimClock>().turn, self));
    }

    /// Snapshot the international reserves in currency ID order before the first reservation.
    pub(crate) fn new(reserves: &[i64]) -> Self {
        Self {
            free: reserves.iter().map(|&cash| cash.max(0)).collect(),
            held: BTreeMap::new(),
        }
    }

    /// Hold up to `want` destination coins. Repeating the call returns the same hold's remainder.
    pub(crate) fn reserve(&mut self, pair: CurrencyPair, want: i64) -> i64 {
        if pair.0 == pair.1 {
            return want.clamp(0, self.available(pair));
        }
        let free = self.available(pair);
        if !self.valid(pair) {
            return 0;
        }
        *self.held.entry(pair).or_insert_with(|| {
            let amount = want.clamp(0, free);
            self.free[pair.1 as usize] -= amount;
            amount
        })
    }

    /// Destination coins available to the pair, before checking live cash at settlement.
    pub(crate) fn available(&self, pair: CurrencyPair) -> i64 {
        if !self.valid(pair) {
            return 0;
        }
        if pair.0 == pair.1 {
            return i64::MAX;
        }
        self.held
            .get(&pair)
            .copied()
            .unwrap_or(self.free[pair.1 as usize])
    }

    /// Read the shared allowance without opening or detaching the turn's budget.
    pub(crate) fn available_in_world(world: &crate::WorldState, pair: CurrencyPair) -> i64 {
        let turn = world.get::<crate::SimClock>().turn;
        if let Some((opened, budget)) = &world.exchange_budget {
            if *opened == turn {
                return budget.available(pair);
            }
        }
        if pair.0 == pair.1 {
            return i64::MAX;
        }
        Account::InternationalReserve(pair.1)
            .spendable(world)
            .unwrap_or(0)
            .max(0)
    }

    /// Largest principal whose rounded gross conversion fits the pair's remaining budget.
    pub(crate) fn source_limit(&self, pair: CurrencyPair, rate: Fx) -> i64 {
        if pair.0 == pair.1 {
            self.available(pair)
        } else {
            source_capacity(self.available(pair), rate)
        }
    }

    /// `source_limit` of what the pair can really pay now.
    pub(crate) fn source_limit_now(
        &self,
        world: &crate::WorldState,
        pair: CurrencyPair,
        rate: Fx,
    ) -> i64 {
        match self.available_now(world, pair) {
            i64::MAX => i64::MAX,
            available => source_capacity(available, rate),
        }
    }

    /// Release unused capacity to all pairs with the same destination. Spent capacity stays spent.
    pub(crate) fn release(&mut self, pair: CurrencyPair) {
        if let Some(unused) = self.held.remove(&pair) {
            self.free[pair.1 as usize] += unused;
        }
    }

    /// Quote the largest payable principal within both request caps, live cash and this budget.
    /// The quote leaves balances, journal and budget unchanged.
    pub(crate) fn quote_payment(
        &self,
        ledger: &mut impl ExchangeLedger,
        payment: ExchangePayment,
    ) -> Option<ExchangeFill> {
        let (from, to) = payment.pair;
        if !self.valid(payment.pair) || payment.payer == payment.payee {
            return None;
        }
        let funds = ledger.balance(payment.payer)?;
        let target_cash = ledger.balance(payment.payee)?;
        let target_room = i64::MAX.saturating_sub(target_cash);
        let target = payment.destination_limit.min(target_room);
        let source = payment.amount.min(funds);
        if from == to {
            let amount = source.min(target);
            return (amount > 0).then_some(ExchangeFill {
                source: amount,
                destination: amount,
                fee: 0,
            });
        }
        let origin = Account::InternationalReserve(from);
        let destination = Account::InternationalReserve(to);
        if payment.payer == origin || !(Fx::ZERO..=Fx::ONE).contains(&payment.fee_rate) {
            return None;
        }
        let origin_room = i64::MAX.saturating_sub(ledger.balance(origin)?);
        let reserve = ledger
            .balance(destination)?
            .min(self.available(payment.pair));
        let limit = if payment.payee == destination {
            if payment.fee_payer == FeePayer::Recipient {
                return None;
            }
            payment.destination_limit
        } else {
            target
        };
        let high = source.min(source_capacity(reserve.min(limit), payment.rate));
        let fee_from_source = payment.fee_payer == FeePayer::Payer;
        let amount = funded_units(high, |candidate| {
            let fee = if fee_from_source {
                payment.fee_rate.mul_int(candidate)
            } else {
                0
            };
            candidate
                .checked_add(fee)
                .is_some_and(|debit| debit <= funds.min(origin_room))
        });
        let gross = payment.rate.mul_int(amount);
        (gross > 0).then(|| ExchangeFill {
            source: amount,
            destination: gross,
            fee: payment
                .fee_rate
                .mul_int(if fee_from_source { amount } else { gross }),
        })
    }

    /// Requote and post the maximal fill. Failed quotes change neither cash nor budget.
    /// Link the two principal legs when both reserves move cash. A reserve creditor
    /// receives the source deposit. Post the FX fee separately in its own currency.
    pub(crate) fn convert_and_pay<L: ExchangeLedger>(
        &mut self,
        ledger: &mut L,
        payment: ExchangePayment,
    ) -> Option<ExchangeFill> {
        let fill = self.quote_payment(ledger, payment)?;
        self.post_fill(ledger, payment, &fill);
        Some(fill)
    }

    /// Destination coins the pair can really pay now: the allowance and the live reserve.
    pub(crate) fn available_now(&self, world: &crate::WorldState, pair: CurrencyPair) -> i64 {
        if pair.0 == pair.1 {
            return i64::MAX;
        }
        let reserve = Account::InternationalReserve(pair.1).spendable(world);
        self.available(pair).min(reserve.unwrap_or(0)).max(0)
    }

    /// Pays the payee exactly `destination_limit` for `amount` of the payer, or nothing. What the
    /// last source coin buys above that stays with the reserve.
    pub(crate) fn pay_exactly(
        &mut self,
        world: &mut crate::WorldState,
        payment: ExchangePayment,
    ) -> Option<ExchangeFill> {
        let fill = self.quote_exactly(world, payment, 0)?;
        self.post_fill(world, payment, &fill);
        Some(fill)
    }

    /// What `pay_exactly` would pay with the payer's coins less `promised`; nothing moves. One
    /// currency has no fee.
    pub(crate) fn quote_exactly(
        &self,
        world: &crate::WorldState,
        payment: ExchangePayment,
        promised: i64,
    ) -> Option<ExchangeFill> {
        let (source, destination) = (payment.amount, payment.destination_limit);
        let fee_base = match payment.fee_payer {
            FeePayer::Payer => source,
            FeePayer::Recipient => destination,
        };
        let fill = ExchangeFill {
            source,
            destination,
            fee: if payment.pair.0 == payment.pair.1 {
                0
            } else {
                payment.fee_rate.mul_int(fee_base)
            },
        };
        let funds = payment.payer.spendable(world).unwrap_or(0);
        let funds = funds.saturating_sub(promised);
        let available = self.available(payment.pair);
        let balance = |account: Account| account.spendable(world);
        Self::exact_fill_fits(payment, &fill, funds, available, balance).then_some(fill)
    }

    /// Check exact principals rounded independently from a common contract denomination.
    /// The same destination reserve and live balance limits apply as for a source quote.
    pub(crate) fn exact_fill_fits(
        payment: ExchangePayment,
        fill: &ExchangeFill,
        funds: i64,
        available: i64,
        mut balance: impl FnMut(Account) -> Option<i64>,
    ) -> bool {
        let (from, to) = payment.pair;
        let debit = if payment.fee_payer == FeePayer::Payer {
            fill.source.checked_add(fill.fee)
        } else {
            Some(fill.source)
        };
        let Some(debit) = debit else {
            return false;
        };
        if payment.payer == payment.payee
            || debit > funds
            || balance(payment.payee)
                .is_none_or(|cash| cash.checked_add(fill.destination).is_none())
        {
            return false;
        }
        if from == to {
            return fill.source == fill.destination;
        }
        let source_room = balance(Account::InternationalReserve(from))
            .is_some_and(|cash| cash.checked_add(debit).is_some());
        let destination_funds = balance(Account::InternationalReserve(to)).unwrap_or(0);
        source_room && fill.destination <= available.min(destination_funds)
    }

    /// Post an exact preflighted fill through the same principal and fee legs.
    pub(crate) fn post_fill<L: ExchangeLedger>(
        &mut self,
        ledger: &mut L,
        payment: ExchangePayment,
        fill: &ExchangeFill,
    ) {
        let (from, to) = payment.pair;
        let post = |ledger: &mut L, payer, payee, amount, kind| {
            if amount > 0 {
                let entry = Record {
                    payer,
                    payee,
                    amount,
                    kind,
                    turn: payment.turn,
                };
                assert_eq!(ledger.post(entry), amount);
            }
        };
        if from == to {
            post(
                ledger,
                payment.payer,
                payment.payee,
                fill.source,
                payment.kind,
            );
            return;
        }

        let origin = Account::InternationalReserve(from);
        let destination = Account::InternationalReserve(to);
        let first = ledger.journal().records().len();
        post(ledger, payment.payer, origin, fill.source, payment.kind);
        if payment.payee != destination {
            post(
                ledger,
                destination,
                payment.payee,
                fill.destination,
                payment.kind,
            );
            ledger.journal().link_foreign(from, to, first);
        }
        let (owner, reserve) = match payment.fee_payer {
            FeePayer::Payer => (payment.payer, origin),
            FeePayer::Recipient => (payment.payee, destination),
        };
        post(ledger, owner, reserve, fill.fee, TransferKind::FxFee);

        self.use_capacity(payment.pair, fill.destination);
    }

    /// Deduct a preflighted fill. Market price previews call this only on a budget copy.
    pub(crate) fn use_capacity(&mut self, pair: CurrencyPair, destination: i64) {
        assert!((0..=self.available(pair)).contains(&destination));
        *self
            .held
            .get_mut(&pair)
            .unwrap_or(&mut self.free[pair.1 as usize]) -= destination;
    }

    pub(crate) fn currencies(&self) -> usize {
        self.free.len()
    }

    fn valid(&self, (from, to): CurrencyPair) -> bool {
        (from as usize) < self.free.len() && (to as usize) < self.free.len()
    }
}

/// Which owner pays the fee on a cross-currency settlement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeePayer {
    /// Add a source-currency fee to the payer's principal debit.
    Payer,
    /// Pay gross proceeds, then debit the fee from the receiving owner in destination currency.
    Recipient,
}

/// The largest principal whose payer-paid fee still fits within `own`.
pub(crate) fn principal_within(own: i64, fee_rate: Fx) -> i64 {
    funded_units(own, |principal| {
        principal
            .checked_add(fee_rate.mul_int(principal))
            .is_some_and(|debit| debit <= own)
    })
}

/// A payment between valid canonical cash accounts in the named currencies.
#[derive(Clone, Copy)]
pub(crate) struct ExchangePayment {
    pub(crate) pair: CurrencyPair,
    pub(crate) payer: Account,
    pub(crate) payee: Account,
    /// Maximum source principal, excluding a payer-paid fee.
    pub(crate) amount: i64,
    /// Maximum gross destination payment. Use `i64::MAX` for a source-denominated obligation.
    pub(crate) destination_limit: i64,
    /// Current turn's destination coins per source coin.
    pub(crate) rate: Fx,
    pub(crate) fee_rate: Fx,
    pub(crate) fee_payer: FeePayer,
    pub(crate) kind: TransferKind,
    pub(crate) turn: i32,
}

/// The settled principal on each side, plus the separate fee in the fee payer's currency.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ExchangeFill {
    pub(crate) source: i64,
    pub(crate) destination: i64,
    pub(crate) fee: i64,
}

/// Cash access for the world and detached job buffers. Accounts use the same journal.
pub(crate) trait ExchangeLedger {
    /// Read actual cash in a valid canonical slot, or return `None` for an unavailable slot.
    fn balance(&mut self, account: Account) -> Option<i64>;

    /// Apply one preflighted leg and append its journal record. Return the amount posted.
    fn post(&mut self, entry: Record) -> i64;

    /// Access the journal used by `post` so principal legs can be linked immediately.
    fn journal(&mut self) -> &mut Journal;
}

fn source_threshold(destination: i128, rate: Fx) -> i128 {
    let raw = i128::from(rate.raw());
    let scale = i128::from(Fx::ONE_RAW);
    ((destination * scale - scale / 2 + raw - 1) / raw).max(0)
}

/// Smallest source principal whose rounded conversion meets a destination amount.
pub(crate) fn source_to_cover(destination: i64, rate: Fx) -> i64 {
    if rate <= Fx::ZERO {
        return i64::MAX;
    }
    source_threshold(i128::from(destination), rate).min(i128::from(i64::MAX)) as i64
}

/// What `coins` pay in the other currency when the payer bears the fee.
pub(crate) fn reach(coins: i64, rate: Fx, fee_rate: Fx) -> i64 {
    let gross = i128::from(Fx::ONE_RAW + fee_rate.raw());
    let mut principal = (i128::from(coins) * i128::from(Fx::ONE_RAW) / gross) as i64;
    if principal + fee_rate.mul_int(principal) > coins {
        principal -= 1;
    }
    rate.mul_int(principal.max(0))
}

/// What paying `destination` coins costs the payer with the fee.
pub(crate) fn cost_with_fee(destination: i64, rate: Fx, fee_rate: Fx) -> i64 {
    let principal = source_to_cover(destination, rate);
    principal.saturating_add(fee_rate.mul_int(principal))
}

fn source_capacity(destination: i64, rate: Fx) -> i64 {
    if destination <= 0 || rate <= Fx::ZERO {
        return 0;
    }
    (source_threshold(i128::from(destination) + 1, rate) - 1).min(i128::from(i64::MAX)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{BankState, PlayerState};
    use crate::WorldState;

    fn ledger(reserves: &[i64]) -> WorldState {
        let mut sim = crate::stats::journal_tests::fixture();
        let mut world = std::mem::take(&mut sim.context_mut().world);
        world.get_mut::<BankState>().international_reserve = reserves.to_vec();
        world.get_mut::<PlayerState>().coins = vec![100; reserves.len()];
        world.journal.clear();
        world
    }

    fn payment(from: i32, to: i32, amount: i64) -> ExchangePayment {
        ExchangePayment {
            pair: (from, to),
            payer: Account::Player(from),
            payee: Account::Player(to),
            amount,
            destination_limit: i64::MAX,
            rate: Fx::from_ratio(2, 1),
            fee_rate: Fx::from_ratio(1, 20),
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: 0,
        }
    }

    #[test]
    fn a_week_saved_open_keeps_its_budget() {
        let mut sim = crate::stats::journal_tests::fixture();
        sim.open_week().unwrap().unwrap();
        let world = &mut sim.context_mut().world;
        let turn = world.get::<crate::SimClock>().turn;
        let currencies = world.get::<BankState>().international_reserve.len();
        assert!(currencies >= 2);
        let mut budget = ExchangeBudget::new(&vec![100; currencies]);
        assert_eq!(budget.reserve((0, 1), 30), 30);
        world.exchange_budget = Some((turn, budget.clone()));
        let sections = world.sections();
        world.exchange_budget = None;
        world.load_sections(&sections).unwrap();
        assert_eq!(world.exchange_budget, Some((turn, budget.clone())));
        // One section read back (as `preview_queued` does) restores it too.
        let opening = sections
            .iter()
            .find(|s| s.key == "core.turn_opening")
            .unwrap();
        world.exchange_budget = None;
        world.load_section(opening).unwrap();
        assert_eq!(world.exchange_budget, Some((turn, budget)));
        // Once the window closes the budget is the turn's own business and is not saved.
        world
            .get_mut::<crate::turn_opening::TurnOpening>()
            .window_closed = true;
        let sections = world.sections();
        world.exchange_budget = None;
        world.load_sections(&sections).unwrap();
        assert_eq!(world.exchange_budget, None);
    }

    #[test]
    fn two_pairs_share_one_destination_reserve() {
        let mut budget = ExchangeBudget::new(&[400, 400, 100]);
        assert_eq!(budget.reserve((0, 2), 80), 80);
        assert_eq!(budget.reserve((0, 2), 80), 80);
        assert_eq!(budget.reserve((1, 2), 60), 20);
    }

    #[test]
    fn fill_reduces_gross_capacity_and_release_returns_only_the_unused_hold() {
        let reserves = [400, 400, 100];
        let mut world = ledger(&reserves);
        let mut budget = ExchangeBudget::new(&reserves);
        assert_eq!(budget.reserve((0, 2), 80), 80);
        assert_eq!(budget.reserve((1, 2), 60), 20);
        let sale = payment(0, 2, 30);
        assert_eq!(budget.source_limit(sale.pair, sale.rate), 40);
        let fill = budget.convert_and_pay(&mut world, sale).unwrap();
        assert_eq!(
            fill,
            ExchangeFill {
                source: 30,
                destination: 60,
                fee: 3
            }
        );
        assert_eq!(budget.reserve((0, 2), 80), 20);
        assert_eq!(budget.source_limit(sale.pair, sale.rate), 10);
        budget.release((0, 2));
        budget.release((1, 2));
        assert_eq!(budget.reserve((1, 2), 60), 40);
    }

    #[test]
    fn zero_destination_reserve_blocks_payment_without_a_debit() {
        let reserves = [400, 0];
        let mut world = ledger(&reserves);
        let mut budget = ExchangeBudget::new(&reserves);
        let sale = payment(0, 1, 30);
        assert_eq!(budget.reserve(sale.pair, 50), 0);
        assert_eq!(budget.source_limit(sale.pair, sale.rate), 0);
        assert_eq!(budget.convert_and_pay(&mut world, sale), None);
        assert!(world.journal.records().is_empty());
        assert_eq!(world.get::<PlayerState>().coins, [100, 100]);
        assert_eq!(world.get::<BankState>().international_reserve, reserves);
    }

    #[test]
    fn fee_posts_separately_in_the_owners_currency_and_each_currency_balances() {
        let reserves = [400, 160];
        let mut world = ledger(&reserves);
        let mut budget = ExchangeBudget::new(&reserves);
        let sale = payment(0, 1, 80);
        assert_eq!(budget.reserve(sale.pair, 160), 160);
        let fill = budget.convert_and_pay(&mut world, sale).unwrap();
        assert_eq!(
            fill,
            ExchangeFill {
                source: 80,
                destination: 160,
                fee: 8
            }
        );
        assert_eq!(world.journal.foreign_flows()[0].paid, [0]);
        assert_eq!(world.journal.foreign_flows()[0].received, [1]);
        let entries = world.journal.records();
        assert_eq!(entries.len(), 3);
        assert_eq!(
            (
                entries[2].payer,
                entries[2].payee,
                entries[2].amount,
                entries[2].kind
            ),
            (
                Account::Player(1),
                Account::InternationalReserve(1),
                8,
                TransferKind::FxFee
            )
        );
        let coins = &world.get::<PlayerState>().coins;
        let reserves = &world.get::<BankState>().international_reserve;
        assert_eq!((coins[0], coins[1]), (20, 252));
        assert_eq!((coins[0] + reserves[0], coins[1] + reserves[1]), (500, 260));
        assert_eq!(budget.available(sale.pair), 0);
    }

    #[test]
    fn payer_fee_is_funded_in_source_currency_and_does_not_reduce_wages() {
        let reserves = [400, 400];
        let mut world = ledger(&reserves);
        let mut budget = ExchangeBudget::new(&reserves);
        let wage = ExchangePayment {
            fee_payer: FeePayer::Payer,
            kind: TransferKind::Wage,
            ..payment(0, 1, 100)
        };
        let quote = budget.quote_payment(&mut world, wage).unwrap();
        assert!(world.journal.records().is_empty());
        assert_eq!(budget.available(wage.pair), 400);
        let fill = budget.convert_and_pay(&mut world, wage).unwrap();
        assert_eq!(fill, quote);
        assert_eq!(
            fill,
            ExchangeFill {
                source: 95,
                destination: 190,
                fee: 5
            }
        );
        assert_eq!(world.get::<PlayerState>().coins, [0, 290]);
        assert_eq!(world.journal.foreign_flows()[0].paid, [0]);
        assert_eq!(world.journal.records()[2].payer, Account::Player(0));
        assert_eq!(budget.available(wage.pair), 210);
    }
}
