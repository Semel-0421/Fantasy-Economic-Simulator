//! How an estate's receipts reach its creditors: the liens of the lot, the ranks of its batch, the
//! other batches, then the owner.
use super::{EstateBatch, EstateClaim, LotKey, MerchantEstate, PayRank, Receipt};
use crate::agents::intermediation::creditor_payment::CreditorPayment;
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::split::split;
use crate::agents::merchants::exits::own_debts::credit_capital;
use crate::agents::{AgentTable, GroupTable};
use crate::economy::settlement::exchange::{ExchangeBudget, ExchangePayment, FeePayer};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use fes_core::Fx;
use std::collections::BTreeMap;

pub(super) struct Payout<'a> {
    ctx: &'a mut SimContext,
    budget: &'a mut ExchangeBudget,
    estate: &'a mut MerchantEstate,
    row: i32,
    currency: i32,
    fee_rate: Fx,
    /// The exchange is out of coins: what a senior claim waits for goes to no junior one.
    blocked: bool,
    /// Coins of sold pledges that wait for the exchange, by batch and claim.
    held: BTreeMap<(usize, usize), i64>,
    /// The units they were paid for: pledged again once every sale has been paid out.
    waiting: Vec<(usize, usize, Receipt)>,
}

impl<'a> Payout<'a> {
    pub(super) fn new(
        ctx: &'a mut SimContext,
        budget: &'a mut ExchangeBudget,
        (row, estate): (i32, &'a mut MerchantEstate),
    ) -> Self {
        let home = ctx.world.get::<GroupTable>().node[estate.group as usize];
        let currency = node_currency(ctx.services.get::<NodeTable>(), home);
        let fee_rate = ctx.services.database.config.exchange_fee;
        Self {
            ctx,
            budget,
            estate,
            row,
            currency,
            fee_rate,
            blocked: false,
            held: BTreeMap::new(),
            waiting: Vec::new(),
        }
    }

    /// Returns whether coins from outside a sale still wait for the exchange.
    pub(super) fn run(mut self) -> bool {
        let receipts = std::mem::take(&mut self.estate.receipts);
        let sold: i64 = receipts.iter().map(|receipt| receipt.net).sum();
        let spare = self.cash() - sold;
        let mut unsold = BTreeMap::<LotKey, i32>::new();
        for receipt in &receipts {
            if let Some(lot) = receipt.lot() {
                let there = unsold.entry(lot);
                *there.or_insert_with(|| self.on_shelf(lot)) += receipt.units;
            }
        }
        for receipt in receipts {
            match receipt.sold {
                super::Sold::Lot { cell, sequence } => {
                    let key = (cell, sequence);
                    let there = unsold.get_mut(&key).expect("a counted lot");
                    let before = *there;
                    *there -= receipt.units;
                    self.pay_receipt(receipt, key, before);
                }
                super::Sold::Plot { week, .. } => {
                    let batch = self
                        .estate
                        .batches
                        .iter()
                        .position(|b| b.week == week)
                        .expect("a sold plot has its batch");
                    let coins = receipt.net;
                    self.pay_sale(receipt, batch, coins);
                }
            }
        }
        // Coins from outside a sale belong to the last bankruptcy.
        let waits = spare > 0 && self.pay_batches(self.estate.batches.len() - 1, spare) > 0;
        self.keep_pledged();
        self.settle_book();
        waits
    }

    fn cash(&self) -> i64 {
        self.ctx.world.get::<GroupTable>().cash[self.estate.group as usize]
    }

    fn on_shelf(&self, (cell, sequence): LotKey) -> i32 {
        let markets = self.ctx.world.get::<MarketStore>();
        markets.lot_units(cell as usize, sequence)
    }

    /// A sale out of a lot of `there` units: the free ones went first.
    fn pay_receipt(&mut self, receipt: Receipt, key: LotKey, there: i32) {
        let batches = &self.estate.batches;
        let batch = batches.iter().position(|batch| batch.lots.contains(&key));
        let batch = batch.expect("a sold lot has its batch");
        let free = there - self.estate.batches[batch].lower_liens(key, there);
        let mut pledged = (receipt.units - free).max(0);
        let mut left = receipt.net;
        for at in 0..self.estate.batches[batch].claims.len() {
            let claim = &mut self.estate.batches[batch].claims[at];
            let Some(lien) = claim.liens.iter_mut().find(|lien| lien.lot() == key) else {
                continue;
            };
            let units = lien.units.min(pledged);
            if units == 0 {
                continue;
            }
            lien.units -= units;
            pledged -= units;
            let price = i128::from(receipt.value) * i128::from(units);
            let price = ((price / i128::from(receipt.units)) as i64).min(left);
            self.blocked = false;
            let spent = self.pay_claim((batch, at), price);
            left -= spent;
            if self.blocked {
                let held = self.need((batch, at)).min(price - spent);
                left -= held;
                self.hold((batch, at), receipt.for_pledged(units, held));
            }
        }
        self.pay_sale(receipt, batch, left);
    }

    fn pay_sale(&mut self, receipt: Receipt, batch: usize, coins: i64) {
        let left = self.pay_batches(batch, coins);
        if left > 0 {
            self.estate.receipts.push(Receipt {
                units: 0,
                value: left,
                net: left,
                ..receipt
            });
        }
    }

    /// The exchange could not pay the lien: what its claim still needs of the price waits.
    fn hold(&mut self, (batch, at): (usize, usize), rest: Receipt) {
        if rest.net > 0 {
            *self.held.entry((batch, at)).or_default() += rest.net;
            self.waiting.push((batch, at, rest));
        }
    }

    /// The units whose price waits stay pledged.
    fn keep_pledged(&mut self) {
        for (batch, at, rest) in std::mem::take(&mut self.waiting) {
            let liens = &mut self.estate.batches[batch].claims[at].liens;
            let lien = liens.iter_mut().find(|lien| Some(lien.lot()) == rest.lot());
            lien.expect("a pledged lot").units += rest.units;
            self.estate.receipts.push(rest);
        }
    }

    /// What a claim costs beyond the coins that wait for it.
    fn need(&self, (batch, at): (usize, usize)) -> i64 {
        let held = self.held.get(&(batch, at)).copied().unwrap_or(0);
        let claim = &self.estate.batches[batch].claims[at];
        (self.cost(claim) - held).max(0)
    }

    /// Pays the ranks of `first`, then of the older batches, oldest first, then of the newer ones;
    /// a surplus goes to the owner. Returns what waits for the exchange.
    fn pay_batches(&mut self, first: usize, mut left: i64) -> i64 {
        self.blocked = false;
        let others = (0..self.estate.batches.len()).filter(|&at| at != first);
        let order: Vec<_> = std::iter::once(first)
            .chain(others)
            .flat_map(|at| {
                self.estate.batches[at]
                    .in_order()
                    .map(move |tied| (at, tied))
            })
            .collect();
        for (batch, tied) in order {
            left = self.pay_tied(batch, &tied, left);
            if self.blocked {
                return left;
            }
        }
        let spent = self.pay_owner(self.estate.batches[first].owner, left);
        if self.blocked {
            left - spent
        } else {
            0
        }
    }

    /// Pays claims of equal right in full, or by what each is owed.
    fn pay_tied(&mut self, batch: usize, tied: &[usize], left: i64) -> i64 {
        let needs: Vec<i64> = tied.iter().map(|&at| self.need((batch, at))).collect();
        let total: i128 = needs.iter().map(|&need| i128::from(need)).sum();
        let shares = if i128::from(left) >= total {
            needs
        } else {
            split(left, &needs)
        };
        let mut spent = 0;
        for (&at, share) in tied.iter().zip(shares) {
            spent += self.pay_claim((batch, at), share);
        }
        left - spent
    }

    /// What it takes of the estate's coins to pay a claim in full.
    fn cost(&self, claim: &EstateClaim) -> i64 {
        self.parts(claim).iter().map(|part| part.1).sum()
    }

    /// Who is paid for a claim, each in its own coins, and what that costs the estate.
    fn parts(&self, claim: &EstateClaim) -> Vec<(CreditorPayment, i64)> {
        let (world, nodes) = (&self.ctx.world, self.ctx.services.get());
        let payees = claim.payees().into_iter();
        payees
            .map(|(payee, owed)| {
                let part = CreditorPayment::new(world, nodes, payee, (owed, claim.currency));
                (part, part.cost(world, self.fee_rate, self.currency))
            })
            .collect()
    }

    fn with_fee(&self, principal: i64) -> i64 {
        principal.saturating_add(self.fee_rate.mul_int(principal))
    }

    /// Pays up to `share` coins on a claim, to those who bore its loss. Returns the coins spent.
    fn pay_claim(&mut self, (batch, at): (usize, usize), share: i64) -> i64 {
        let claim = &self.estate.batches[batch].claims[at];
        let rank = claim.rank;
        let (parts, costs): (Vec<_>, Vec<_>) = self.parts(claim).into_iter().unzip();
        let shares = split(share.min(costs.iter().sum()), &costs);
        let payer = Account::Group(self.estate.group);
        let mut conversion = Conversion {
            budget: &mut *self.budget,
            fee_rate: self.fee_rate,
        };
        let (mut spent, mut discharged) = (0, Vec::new());
        for (part, share) in parts.into_iter().zip(shares) {
            let (world, nodes) = (&mut self.ctx.world, self.ctx.services.get());
            let parties = (payer, TransferKind::EstateRecovery);
            let paid = part.pay(world, nodes, &mut conversion, parties, share);
            if rank == PayRank::Capital {
                credit_capital(world, part.payee, paid.received);
            }
            self.blocked |= paid.waits;
            spent += paid.spent;
            discharged.push(paid.discharged);
        }
        self.estate.batches[batch].claims[at].discharge(&discharged);
        MerchantExitStats::recovered(&mut self.ctx.world, discharged.iter().sum());
        spent
    }

    /// The owner of the row, or the row itself without one. What is too little to be exchanged
    /// stays with the estate.
    fn pay_owner(&mut self, owner: i32, share: i64) -> i64 {
        let world = &self.ctx.world;
        let (payee, node) = if owner < 0 {
            let home = world.get::<AgentTable>().home[self.row as usize];
            (Account::Merchant(self.row), home)
        } else {
            let node = world.get::<GroupTable>().node[owner as usize];
            (Account::Group(owner), node)
        };
        let currency = node_currency(self.ctx.services.get::<NodeTable>(), node);
        let payer = Account::Group(self.estate.group);
        if share <= 0 {
            return 0;
        }
        if currency == self.currency {
            let kind = TransferKind::Transfer;
            return transfer(&mut self.ctx.world, payer, payee, share, kind);
        }
        let rates = self.ctx.world.get::<CurrencyState>();
        let rate = rates.rate(self.currency as usize, currency as usize);
        let amount = self.affordable(share);
        if rate.mul_int(amount) == 0 {
            return 0;
        }
        let payment = ExchangePayment {
            pair: (self.currency, currency),
            payer,
            payee: payee.canonical(&self.ctx.world),
            amount,
            destination_limit: i64::MAX,
            rate,
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Payer,
            kind: TransferKind::Transfer,
            turn: self.ctx.turn(),
        };
        let fill = self.budget.convert_and_pay(&mut self.ctx.world, payment);
        let (source, fee) = fill.map_or((0, 0), |fill| (fill.source, fill.fee));
        self.blocked |= source < amount;
        source + fee
    }

    /// The largest principal that `share` pays with its fee.
    fn affordable(&self, share: i64) -> i64 {
        let one = i128::from(Fx::ONE_RAW);
        let gross = one + i128::from(self.fee_rate.raw());
        // The fee is rounded, so the quotient may be one off either way.
        let near = (i128::from(share) * one / gross) as i64;
        let mut tried = [near + 1, near].into_iter();
        let fits = tried.find(|&principal| self.with_fee(principal) <= share);
        fits.unwrap_or(near - 1)
    }

    /// Drops what is paid or gone. A claim whose lot spoiled stays open at its rank.
    fn settle_book(&mut self) {
        let markets = self.ctx.world.get::<MarketStore>();
        let mut waiting = BTreeMap::<LotKey, i32>::new();
        for receipt in &self.estate.receipts {
            if let Some(lot) = receipt.lot() {
                *waiting.entry(lot).or_default() += receipt.units;
            }
        }
        let left = |key: &LotKey| {
            markets.lot_units(key.0 as usize, key.1) + waiting.get(key).copied().unwrap_or(0)
        };
        for batch in &mut self.estate.batches {
            for key in batch.lots.clone() {
                batch.lower_liens(key, left(&key));
            }
            let lots = &mut batch.lots;
            lots.retain(|key| left(key) > 0 || waiting.contains_key(key));
            batch.claims.retain(|claim| claim.open > 0);
            for claim in &mut batch.claims {
                claim.liens.retain(|lien| lien.units > 0);
            }
        }
    }
}

impl EstateBatch {
    /// Cuts the liens on a lot to the `there` units it has, the first claims kept longest; the
    /// units still pledged.
    fn lower_liens(&mut self, key: LotKey, there: i32) -> i32 {
        let mut pledged = 0;
        let liens = self.claims.iter_mut().flat_map(|claim| &mut claim.liens);
        for lien in liens.filter(|lien| lien.lot() == key) {
            lien.units = lien.units.min(there - pledged);
            pledged += lien.units;
        }
        pledged
    }

    fn in_order(&self) -> impl Iterator<Item = Vec<usize>> + '_ {
        PayRank::ALL.into_iter().flat_map(|rank| self.tied(rank))
    }

    /// The open claims of a rank, by those that share its coins: lenders and former partners with
    /// each other, every other claim alone.
    fn tied(&self, rank: PayRank) -> Vec<Vec<usize>> {
        let claims = self.claims.iter().enumerate();
        let open: Vec<usize> = claims
            .filter(|(_, claim)| claim.rank == rank && claim.open > 0)
            .map(|(at, _)| at)
            .collect();
        match rank {
            _ if open.is_empty() => Vec::new(),
            PayRank::Credit | PayRank::Capital => vec![open],
            _ => open.into_iter().map(|at| vec![at]).collect(),
        }
    }
}
