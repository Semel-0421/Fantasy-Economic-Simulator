//! One bankruptcy: what the row holds is sold where it stands, its coins are paid by rank, and what
//! is left of its goods and debts passes to its estate (merchant exits, design 6.3 to 6.5).
use super::estate::{fill_batch, EstateClaim, StoredGoods};
use super::own_debts::{self, write_off_own_debts};
use super::PayRank;
use crate::agents::bank_npc::{close_npc_loan, merchant_borrower, take_from_merchant};
use crate::agents::bank_seizure::{dealer_bid, DealerBid};
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::credit::{end_bills_of, pay_ended_bill, write_off_bill, EndedBill};
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::split::split;
use crate::agents::intermediation::{custody, tax_books};
use crate::agents::merchant_vehicles::{vehicle_good, PACK};
use crate::agents::private_banks::lender::LenderId;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{AgentTable, CargoTable, ContractTable, NpcLoanTable};
use crate::economy::markets::LotFill;
use crate::economy::settlement::exchange::{ExchangeBudget, ExchangePayment, FeePayer};
use crate::economy::settlement::{
    acquisition_basis, cash_market_sale, funded_units, note_inventory_sale_cost, record_shelf_sale,
};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimContext;
use fes_data::SimulationConfig;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Settles the row's bankruptcy. It carries no goods of others any more and stands at a node;
/// `titled` says whether it has goods on a shelf. No debt of the row is left.
pub(crate) fn settle_bankruptcy(ctx: &mut SimContext, row: i32, titled: bool) {
    let agents = ctx.world.get::<AgentTable>();
    let (node, home) = (agents.node[row as usize], agents.home[row as usize]);
    let nodes = ctx.services.get::<NodeTable>();
    let (here, currency) = (node_currency(nodes, node), node_currency(nodes, home));
    Liquidation {
        ctx,
        row,
        account: Account::Merchant(row),
        node,
        here,
        currency,
        unsold: Vec::new(),
        claims: Vec::new(),
    }
    .run(titled);
}

struct Liquidation<'a> {
    ctx: &'a mut SimContext,
    row: i32,
    account: Account,
    node: i32,
    /// The currency where the row stands, and that of its coins.
    here: i32,
    currency: i32,
    unsold: Vec<StoredGoods>,
    claims: Vec<EstateClaim>,
}

impl Liquidation<'_> {
    fn run(mut self, titled: bool) {
        let lots: Vec<(usize, LotFill)> = if titled {
            let markets = self.ctx.world.get::<MarketStore>();
            markets.lots_owned_by(self.account, None).collect()
        } else {
            Vec::new()
        };
        self.sell_cargo();
        let bills = end_bills_of(self.ctx, self.account);
        self.sell_shelf_lots(&lots);
        self.sell_vehicle();
        self.pay_ranks(bills);
        let markets = self.ctx.world.get::<MarketStore>();
        let remains = |(cell, lot): &(usize, LotFill)| markets.lot_units(*cell, lot.sequence) > 0;
        let capital = &self
            .ctx
            .world
            .get::<ContractTable>()
            .partnership
            .capital_debts;
        if lots.iter().any(remains)
            || capital.iter().any(|debt| debt.creditor == self.account)
            || !self.claims.is_empty()
            || !self.unsold.is_empty()
        {
            fill_batch(self.ctx, self.row, self.claims, self.unsold);
        }
    }

    fn cash(&self) -> i64 {
        self.ctx.world.get::<AgentTable>().cash[self.row as usize].max(0)
    }

    fn loan(&self) -> Option<usize> {
        let borrower = merchant_borrower(self.row);
        self.ctx.world.get::<NpcLoanTable>().find(borrower)
    }

    /// Cargo aboard: its price pays the row's loan first.
    fn sell_cargo(&mut self) {
        let holder = merchant_holder(self.row);
        let loan = self.loan();
        let loans = self.ctx.world.get::<NpcLoanTable>();
        let lender = loan.map(|at| LenderId(loans.lender[at]).capital_account());
        let mut proceeds = 0;
        let cargo = self.ctx.world.get::<CargoTable>();
        for (good, units) in cargo.collect_owned(holder) {
            let cargo = self.ctx.world.get_mut::<CargoTable>();
            let lots = cargo.take_with_basis(holder, good, units);
            proceeds += self.offer(good, lots, lender);
        }
        if let Some(at) = loan {
            let config = &self.ctx.services.database.config;
            let kind = TransferKind::CollateralSeizure;
            take_from_merchant(&mut self.ctx.world, config, at, (proceeds, kind));
        }
    }

    fn sell_vehicle(&mut self) {
        let db = Arc::clone(&self.ctx.services.database);
        let agents = self.ctx.world.get_mut::<AgentTable>();
        let vehicle = std::mem::replace(&mut agents.vehicle[self.row as usize], PACK);
        if vehicle == PACK {
            return;
        }
        if let Some(good) = vehicle_good(&db, vehicle) {
            self.offer(good, vec![CargoLot::new(1, None)], None);
        }
        // R7: sold or left at zero lot cost, the vehicle leaves the company-tax book here.
        let nodes = self.ctx.services.get::<NodeTable>();
        tax_books::dispose_vehicle(&mut self.ctx.world, nodes, self.row);
    }

    /// Offers goods to the dealer where the row stands; what is left waits for the estate, pledged
    /// to `lender`. Returns what the row received.
    fn offer(&mut self, good: i32, lots: Vec<CargoLot>, lender: Option<Account>) -> i64 {
        let quantity = lots.iter().map(|lot| lot.units).sum();
        let nodes = self.ctx.services.get::<NodeTable>();
        let markets = self.ctx.world.get::<MarketStore>();
        let market = find_nearest_market(nodes, markets, self.node, good);
        let cell = market.filter(|&(at, _)| at as i32 == self.node);
        let bid = cell.and_then(|(_, cell)| Some((cell, self.bid(cell, quantity)?)));
        let mut proceeds = 0;
        if let Some((_, bid)) = &bid {
            proceeds = self.take_price(bid.buyer, i64::from(bid.units) * bid.price);
        }
        let mut wanted = bid.as_ref().map_or(0, |(_, bid)| bid.units);
        for mut lot in lots {
            if let Some((cell, bid)) = bid.as_ref().filter(|_| wanted > 0) {
                let sold = lot.allocate(lot.units.min(wanted));
                wanted -= sold.units;
                lot = lot.without(sold);
                self.deliver((*cell, good), bid, sold);
            }
            if lot.units > 0 {
                self.unsold.push(StoredGoods {
                    batch: self.ctx.turn(),
                    node: self.node,
                    good,
                    lot,
                    pledged_to: lender,
                });
            }
        }
        proceeds
    }

    /// The dealer's bid, for no more units than the row can be paid for.
    fn bid(&mut self, cell: usize, quantity: i32) -> Option<DealerBid> {
        let ctx = &*self.ctx;
        let services = &ctx.services;
        let mut bid = dealer_bid(
            &ctx.world,
            services,
            &ctx.schedule,
            self.node,
            cell,
            quantity,
        )?;
        let receivable = i64::MAX.saturating_sub(self.cash()) / bid.price;
        let units = i64::from(bid.units).min(receivable);
        let units = if self.here == self.currency {
            units
        } else {
            let budget = ExchangeBudget::take(&mut self.ctx.world);
            let units = funded_units(units, |units| {
                let gross = units * bid.price;
                let payment = self.payment_from_abroad(bid.buyer, gross);
                let fill = budget.quote_payment(&mut self.ctx.world, payment);
                fill.is_some_and(|fill| fill.source == gross)
            });
            budget.put_back(&mut self.ctx.world);
            units
        };
        bid.units = units as i32;
        (units > 0).then_some(bid)
    }

    fn payment_from_abroad(&self, buyer: Account, amount: i64) -> ExchangePayment {
        let rates = self.ctx.world.get::<CurrencyState>();
        ExchangePayment {
            pair: (self.here, self.currency),
            payer: buyer,
            payee: self.account,
            amount,
            destination_limit: i64::MAX,
            rate: rates.rate(self.here as usize, self.currency as usize),
            fee_rate: self.ctx.services.database.config.exchange_fee,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: self.ctx.turn(),
        }
    }

    /// The buyer pays `gross`; what reaches the row in its own currency.
    fn take_price(&mut self, buyer: Account, gross: i64) -> i64 {
        if self.here == self.currency {
            let kind = TransferKind::Purchase;
            let paid = transfer(&mut self.ctx.world, buyer, self.account, gross, kind);
            assert_eq!(paid, gross, "the dealer bids with its own coins");
            return paid;
        }
        let payment = self.payment_from_abroad(buyer, gross);
        let mut budget = ExchangeBudget::take(&mut self.ctx.world);
        let fill = budget.convert_and_pay(&mut self.ctx.world, payment);
        budget.put_back(&mut self.ctx.world);
        let fill = fill.expect("a quoted sale");
        assert_eq!(fill.source, gross, "a quoted sale");
        fill.destination - fill.fee
    }

    /// Moves goods the dealer has paid for to its shelf.
    fn deliver(&mut self, (cell, good): (usize, i32), bid: &DealerBid, lot: CargoLot) {
        let units = i64::from(lot.units);
        let sale = GoodsRecord {
            seller: self.account,
            buyer: bid.buyer,
            good,
            qty: units,
            value: units * bid.price,
            turn: self.ctx.turn(),
        };
        let world = &mut self.ctx.world;
        let basis = acquisition_basis(world, sale, lot.basis);
        let markets = world.get_mut::<MarketStore>();
        assert!(
            markets.consign_owned_at(cell, bid.buyer, lot.units, basis, None),
            "the dealer bids for no more than its shelf holds"
        );
        let count = markets.market_count();
        if let Some(source) = lot.freight_source().filter(|&source| {
            source == crate::stats::freight::UNKNOWN_SOURCE || (source as usize) < count
        }) {
            let freight = &mut world.merchant_freight;
            freight.record(sale.turn, source, self.node, good, units);
        }
        let paid_in = lot.basis_currency.unwrap_or(self.currency);
        note_inventory_sale_cost(world, sale, paid_in, lot.basis);
        if self.here == self.currency {
            record_goods(world, sale);
        } else {
            world.journal.record_goods_in_currency(sale, self.here);
        }
    }

    /// The row's free lots on the shelf where it stands, with their market charges.
    fn sell_shelf_lots(&mut self, lots: &[(usize, LotFill)]) {
        if self.here != self.currency {
            return;
        }
        let markets = self.ctx.world.get::<MarketStore>();
        let cells = lots.iter().filter(|(_, lot)| lot.agency.is_none());
        let cells: BTreeSet<usize> = cells
            .map(|&(cell, _)| cell)
            .filter(|&cell| markets.market_for_cell(cell) == self.node)
            .collect();
        for cell in cells {
            let markets = self.ctx.world.get::<MarketStore>();
            let good = markets.cell_good[cell];
            let free = markets.quote_own(cell, self.account, i32::MAX);
            let free = free.iter().map(|lot| lot.units).sum();
            let Some(bid) = self.bid(cell, free) else {
                continue;
            };
            let turn = self.ctx.turn();
            let world = &mut self.ctx.world;
            let markets = world.get_mut::<MarketStore>();
            for lot in markets.withdraw_owned_with_basis(cell, self.account, bid.units) {
                let units = i64::from(lot.units);
                let sale = GoodsRecord {
                    seller: self.account,
                    buyer: bid.buyer,
                    good,
                    qty: units,
                    value: units * bid.price,
                    turn,
                };
                cash_market_sale(world, cell, sale, None, (lot.sequence, None));
                record_shelf_sale(world, cell, cell, sale, lot);
            }
        }
    }

    /// Pays the ranks in turn and keeps what stays unpaid as claims, in the order they are paid.
    fn pay_ranks(&mut self, bills: Vec<EndedBill>) {
        let fee_rate = self.ctx.services.database.config.exchange_fee;
        let mut bills = Some(bills);
        for rank in PayRank::ALL {
            let mut budget = ExchangeBudget::take(&mut self.ctx.world);
            let lost = custody::settle_rank(self.ctx, &mut budget, self.row, rank);
            for (creditor, currency, open) in lost {
                self.claim(EstateClaim::new(rank, creditor, (open, currency)));
            }
            let nodes = self.ctx.services.get::<NodeTable>();
            let budget_of_rank = &mut Conversion {
                budget: &mut budget,
                fee_rate,
            };
            own_debts::pay_rank(&mut self.ctx.world, nodes, budget_of_rank, (self.row, rank));
            budget.put_back(&mut self.ctx.world);
            if rank == PayRank::Credit {
                self.pay_lenders(bills.take().expect("one rank of lenders"));
            }
            for claim in own_debts::open_claims(&self.ctx.world, self.row, rank) {
                self.claim(claim);
            }
        }
        write_off_own_debts(&mut self.ctx.world, self.row);
    }

    /// Adds to the last claim what is owed to the same creditor by the same right.
    fn claim(&mut self, claim: EstateClaim) {
        match self.claims.last_mut() {
            Some(last) if last.takes(&claim) => last.open += claim.open,
            _ => self.claims.push(claim),
        }
    }

    /// The loan and the bills share the coins by what is owed; the lenders lose the rest.
    fn pay_lenders(&mut self, mut bills: Vec<EndedBill>) {
        let loan = self.loan();
        let loans = self.ctx.world.get::<NpcLoanTable>();
        let owed = loan.map(|at| loans.balance[at]).into_iter();
        let owed: Vec<i64> = owed
            .chain(bills.iter().map(|ended| ended.bill.balance))
            .collect();
        let mut shares = shares_of(self.cash(), &owed).into_iter();
        if let Some(at) = loan {
            let config = &self.ctx.services.database.config;
            let share = shares.next().expect("a share of the loan");
            let claim = end_loan(&mut self.ctx.world, config, (at, share), self.currency);
            self.claims.extend(claim);
        }
        for (ended, share) in bills.iter_mut().zip(shares) {
            pay_ended_bill(self.ctx, &mut ended.bill, share);
            if ended.bill.balance > 0 {
                write_off_bill(self.ctx, ended.bill);
                let owed = (ended.bill.balance, self.currency);
                let mut claim = EstateClaim::new(PayRank::Credit, ended.bill.lender, owed);
                claim.liens = std::mem::take(&mut ended.liens);
                self.claims.push(claim);
            }
        }
    }
}

/// The loan takes its share; what is still owed is lost, and the lender's claim.
fn end_loan(
    world: &mut WorldState,
    config: &SimulationConfig,
    (at, share): (usize, i64),
    currency: i32,
) -> Option<EstateClaim> {
    take_from_merchant(world, config, at, (share, TransferKind::Repay));
    let loans = world.get::<NpcLoanTable>();
    let creditor = LenderId(loans.lender[at]).capital_account();
    let lost = loans.balance[at];
    let bearers = close_npc_loan(world, config, at, 0);
    if lost <= 0 {
        return None;
    }
    let alone = matches!(bearers[..], [(bearer, _)] if bearer == creditor);
    Some(EstateClaim {
        bearers: if alone { Vec::new() } else { bearers },
        ..EstateClaim::new(PayRank::Credit, creditor, (lost, currency))
    })
}

/// `coins` over debts of equal right: all of each, or by what is owed.
pub(super) fn shares_of(coins: i64, owed: &[i64]) -> Vec<i64> {
    let total: i128 = owed.iter().map(|&debt| i128::from(debt)).sum();
    if i128::from(coins) >= total {
        owed.to_vec()
    } else {
        split(coins, owed)
    }
}

#[cfg(test)]
mod tests;
