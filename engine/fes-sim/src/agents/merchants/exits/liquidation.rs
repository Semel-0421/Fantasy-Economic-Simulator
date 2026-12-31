//! One bankruptcy: what the row holds is sold where it stands, its coins are paid by rank, and what
//! is left of its goods and debts passes to its estate (merchant exits, design 6.3 to 6.5).
use super::dealer_sale::DealerSale;
use super::dormancy::rests;
use super::estate::{fill_batch, EstateClaim, StoredGoods};
use super::own_debts::{self, write_off_own_debts};
use super::PayRank;
use crate::agents::bank_npc::{close_npc_loan, merchant_borrower, take_from_merchant};
use crate::agents::bank_seizure::DealerBid;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::credit::{
    end_bills_of, free_collateral, pay_ended_bill, write_off_bill, EndedBill,
};
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::{split::split, week::vehicle_sold};
use crate::agents::intermediation::{custody, tax_books};
use crate::agents::merchant_vehicles::{vehicle_good, PACK};
use crate::agents::merchants::coins_at_bank::bring_home;
use crate::agents::private_banks::lender::LenderId;
use crate::agents::{AgentTable, CargoTable, ContractTable, NpcLoanTable};
use crate::economy::markets::LotFill;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::settlement::{cash_market_sale, record_shelf_sale};
use crate::economy::MarketStore;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{Account, GoodsRecord, TransferKind};
use crate::world::{NodeTable, WorldState};
use crate::SimContext;
use fes_data::SimulationConfig;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Settles the row's bankruptcy. It carries no goods of others any more and stands at a node;
/// `titled` says whether it has goods on a shelf. No debt of the row is left. Its coins at the bank
/// and under way by post are in the estate.
pub(crate) fn settle_bankruptcy(ctx: &mut SimContext, row: i32, titled: bool) {
    bring_home(&mut ctx.world, row);
    Liquidation::of(ctx, row).run(titled);
    // A batch left from an earlier bankruptcy does not take a new stake.
    let estate = ctx
        .world
        .get::<ContractTable>()
        .exits
        .estates
        .get(&row)
        .filter(|e| e.batches.last().is_some_and(|b| b.week == ctx.turn()))
        .map(|e| e.group);
    crate::agents::companies::estates::to_estate(&mut ctx.world, row, estate);
}

/// Two weeks before the limit the vehicle goes one step down, if the dealer where the row stands
/// bids for it. The coins are the row's.
pub(crate) fn step_down_vehicle(ctx: &mut SimContext, row: i32) -> bool {
    let db = Arc::clone(&ctx.services.database);
    let agents = ctx.world.get::<AgentTable>();
    let vehicle = agents.vehicle[row as usize];
    if agents.destination[row as usize] >= 0 || rests(&ctx.world, row) {
        return false;
    }
    let Some(good) = vehicle_good(&db, vehicle) else {
        return false;
    };
    let had = ctx.world.get::<AgentTable>().cash[row as usize];
    let mut seller = Liquidation::of(ctx, row);
    let Some(bid) = seller.quote(good, 1) else {
        return false;
    };
    seller.sell(good, vec![CargoLot::new(1, None)], Some(bid), None);
    seller.ctx.world.get_mut::<AgentTable>().vehicle[row as usize] = vehicle - 1;
    let nodes = seller.ctx.services.get::<NodeTable>();
    tax_books::dispose_vehicle(&mut seller.ctx.world, nodes, row);
    let has = ctx.world.get::<AgentTable>().cash[row as usize];
    vehicle_sold(&mut ctx.world, row, has - had);
    true
}

struct Liquidation<'a> {
    ctx: &'a mut SimContext,
    row: i32,
    account: Account,
    sale: DealerSale,
    unsold: Vec<StoredGoods>,
    claims: Vec<EstateClaim>,
}

impl<'a> Liquidation<'a> {
    fn of(ctx: &'a mut SimContext, row: i32) -> Self {
        let sale = DealerSale::of(&ctx.world, &ctx.services, row);
        Self {
            ctx,
            row,
            account: Account::Merchant(row),
            sale,
            unsold: Vec::new(),
            claims: Vec::new(),
        }
    }

    fn run(mut self, titled: bool) {
        let lots: Vec<(usize, LotFill)> = if titled {
            let markets = self.ctx.world.get::<MarketStore>();
            markets.lots_owned_by(self.account, None).collect()
        } else {
            Vec::new()
        };
        self.sell_cargo();
        let bills = end_bills_of(self.ctx, self.account);
        // The dealer may have coins again from the fees of the collateral: none for pledged lots.
        self.sell_shelf_lots(&lots);
        free_collateral(&mut self.ctx.world, &bills);
        self.sell_vehicle();
        self.pay_ranks(bills);
        for claim in &self.claims {
            let world = &mut self.ctx.world;
            MerchantExitStats::lost(world, claim.rank, claim.creditor, claim.open);
        }
        let markets = self.ctx.world.get::<MarketStore>();
        let remains = |(cell, lot): &(usize, LotFill)| markets.lot_units(*cell, lot.sequence) > 0;
        let capital = &self
            .ctx
            .world
            .get::<ContractTable>()
            .partnership
            .capital_debts;
        if lots.iter().any(remains)
            || crate::agents::plots::holds_plot(&self.ctx.world, self.account)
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
        let bid = self.quote(good, quantity);
        self.sell(good, lots, bid, lender)
    }

    fn quote(&mut self, good: i32, quantity: i32) -> Option<(usize, DealerBid)> {
        let ctx = &mut *self.ctx;
        let cell = self.sale.cell(&ctx.world, &ctx.services, good)?;
        let dealers = (&ctx.services, &ctx.schedule);
        let bid = self.sale.bid(&mut ctx.world, dealers, cell, quantity)?;
        Some((cell, bid))
    }

    fn sell(
        &mut self,
        good: i32,
        lots: Vec<CargoLot>,
        bid: Option<(usize, DealerBid)>,
        lender: Option<Account>,
    ) -> i64 {
        let (sale, turn) = (self.sale, self.ctx.turn());
        let world = &mut self.ctx.world;
        let proceeds = bid.as_ref();
        let proceeds = proceeds.map_or(0, |(_, bid)| sale.take_price(world, bid));
        let mut wanted = bid.as_ref().map_or(0, |(_, bid)| bid.units);
        for mut lot in lots {
            if let Some((cell, bid)) = bid.as_ref().filter(|_| wanted > 0) {
                let sold = lot.allocate(lot.units.min(wanted));
                wanted -= sold.units;
                lot = lot.without(sold);
                sale.deliver(world, (*cell, good), bid, sold);
            }
            if lot.units > 0 {
                self.unsold.push(StoredGoods {
                    batch: turn,
                    node: sale.node,
                    good,
                    lot,
                    pledged_to: lender,
                });
            }
        }
        proceeds
    }

    /// The row's free lots on the shelf where it stands, with their market charges.
    fn sell_shelf_lots(&mut self, lots: &[(usize, LotFill)]) {
        if self.sale.is_abroad() {
            return;
        }
        let markets = self.ctx.world.get::<MarketStore>();
        let cells = lots.iter().filter(|(_, lot)| lot.agency.is_none());
        let cells: BTreeSet<usize> = cells
            .map(|&(cell, _)| cell)
            .filter(|&cell| markets.market_for_cell(cell) == self.sale.node)
            .collect();
        for cell in cells {
            let markets = self.ctx.world.get::<MarketStore>();
            let good = markets.cell_good[cell];
            let free = markets.quote_own(cell, self.account, i32::MAX);
            let free = free.iter().map(|lot| lot.units).sum();
            let ctx = &mut *self.ctx;
            let dealers = (&ctx.services, &ctx.schedule);
            let bid = self.sale.bid(&mut ctx.world, dealers, cell, free);
            let Some(bid) = bid else {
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
            let claim = end_loan(&mut self.ctx.world, config, (at, share), self.sale.currency);
            self.claims.extend(claim);
        }
        for (ended, share) in bills.iter_mut().zip(shares) {
            pay_ended_bill(self.ctx, &mut ended.bill, share);
            if ended.bill.balance > 0 {
                write_off_bill(self.ctx, ended.bill);
                let owed = (ended.bill.balance, self.sale.currency);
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
    Some(EstateClaim::new(PayRank::Credit, creditor, (lost, currency)).borne_by(bearers))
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
pub(super) mod tests;
