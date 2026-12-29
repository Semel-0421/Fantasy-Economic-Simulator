//! Coins between a company and its members, also of two currencies, with the week's exchange.
use super::assets::row_assets;
use super::figures::RowFigures;
use super::purse::{book_move, move_coins, Purpose, WorldPurse};
use super::PartnershipBook;
use crate::agents::intermediation::hiring::{pay_from_unit_with, Conversion};
use crate::agents::intermediation::partnership::call::Funding;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::settlement::exchange::{ExchangeBudget, ExchangePayment, FeePayer};
use crate::economy::CurrencyState;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{Services, SimClock, SimContext};
use fes_data::SimulationConfig;

pub(crate) struct Desk<'a> {
    pub world: &'a mut WorldState,
    pub services: &'a Services,
    pub conversion: Conversion<'a>,
}

impl Desk<'_> {
    /// Holds the week's exchange budget while `work` runs.
    pub(crate) fn open<T>(ctx: &mut SimContext, work: impl FnOnce(&mut Desk) -> T) -> T {
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let done = work(&mut Desk {
            conversion: Conversion {
                budget: &mut budget,
                fee_rate: ctx.services.database.config.exchange_fee,
            },
            world: &mut ctx.world,
            services: &ctx.services,
        });
        budget.put_back(&mut ctx.world);
        done
    }

    pub(crate) fn nodes(&self) -> &NodeTable {
        self.services.get()
    }

    pub(crate) fn config(&self) -> &SimulationConfig {
        &self.services.database.config
    }

    pub(crate) fn book(&self) -> &PartnershipBook {
        &self.world.get::<ContractTable>().partnership
    }

    pub(crate) fn coins(&self, row: i32) -> i64 {
        self.world.get::<AgentTable>().cash[row as usize]
    }

    /// With what the row has at the bank.
    pub(crate) fn own_coins(&self, row: i32) -> i64 {
        own_coins(self.world, row as usize)
    }

    pub(crate) fn row_currency(&self, row: i32) -> i32 {
        let home = self.world.get::<AgentTable>().home[row as usize];
        node_currency(self.nodes(), home)
    }

    pub(crate) fn company_currency(&self, company: i32) -> i32 {
        let node = self.world.get::<GroupTable>().node[company as usize];
        node_currency(self.nodes(), node)
    }

    pub(crate) fn convert(&self, coins: i64, from: i32, to: i32) -> i64 {
        let rates = self.world.get::<CurrencyState>();
        rates.convert(coins, from as usize, to as usize)
    }

    /// What `coins` of one currency pay in another after the fee.
    pub(crate) fn reach(&self, coins: i64, from: i32, to: i32) -> i64 {
        self.conversion.reach(self.world, coins, (from, to))
    }

    /// Row to company, coins of the row's currency. Returns what left the row, without the fee it
    /// pays.
    pub(crate) fn collect(&mut self, company: i32, row: i32, coins: i64, purpose: Purpose) -> i64 {
        let pair = (self.row_currency(row), self.company_currency(company));
        if pair.0 == pair.1 {
            let purse = &mut WorldPurse { world: self.world };
            return move_coins(purse, company, row, coins, purpose);
        }
        let parties = (Account::Merchant(row), Account::Group(company));
        let (moved, _) = self.exchange(pair, parties, (coins, FeePayer::Payer), purpose);
        self.booked(company, row, moved, purpose)
    }

    /// Company to row, coins of the row's currency; the company pays the fee.
    pub(crate) fn hand_out(&mut self, company: i32, row: i32, coins: i64, purpose: Purpose) -> i64 {
        let currency = self.row_currency(row);
        if currency == self.company_currency(company) {
            let purse = &mut WorldPurse { world: self.world };
            return move_coins(purse, company, row, coins, purpose);
        }
        let Some((_, kind)) = purpose.transfer() else {
            return 0;
        };
        let payment = Debt {
            debtor: Account::Group(company),
            creditor: Account::Merchant(row),
            currency,
            kind: DebtKind::SpinOff,
            accrual_turn: self.world.get::<SimClock>().turn,
            row: None,
            outstanding: coins,
        };
        let (nodes, budget) = (self.services.get(), Some(&mut self.conversion));
        let moved = pay_from_unit_with(self.world, nodes, budget, &payment, kind, Funding::Own);
        self.booked(company, row, moved, purpose)
    }

    /// A partner's part of the profit, in the company's currency; the partner pays the fee.
    /// Returns what left the company.
    pub(crate) fn distribute(&mut self, company: i32, row: i32, coins: i64) -> i64 {
        let pair = (self.company_currency(company), self.row_currency(row));
        self.payout(row, |desk| {
            if pair.0 == pair.1 {
                let purse = &mut WorldPurse { world: desk.world };
                return move_coins(purse, company, row, coins, Purpose::Payout);
            }
            let parties = (Account::Group(company), Account::Merchant(row));
            let fee = (coins, FeePayer::Recipient);
            let (moved, received) = desk.exchange(pair, parties, fee, Purpose::Payout);
            desk.booked(company, row, received, Purpose::Payout);
            moved
        })
    }

    /// Runs `pay`, which raises K of `row`. If coins reach the row, X becomes what it was directly
    /// before: they do not fill an old loss. Without coins there was no payout and X stays.
    pub(crate) fn payout<T>(&mut self, row: i32, pay: impl FnOnce(&mut Self) -> T) -> T {
        let (lost, coins) = (self.lost_capital(row), self.coins(row));
        let paid = pay(self);
        if self.coins(row) > coins {
            let book = &mut self.world.get_mut::<ContractTable>().partnership;
            if let (Some(lost), Some(account)) = (lost, book.accounts.get_mut(&row)) {
                account.lost = lost;
            }
        }
        paid
    }

    /// The company's capital in the row that is lost now; none for a row without an account.
    fn lost_capital(&self, row: i32) -> Option<i64> {
        let account = self.book().accounts.get(&row)?;
        let assets = &row_assets(self.world, self.nodes(), &[], row);
        let figures = RowFigures { account, assets };
        Some((figures.own_left() - figures.left()).max(0))
    }

    /// Source coins without the payer's fee, and what the payee keeps.
    fn exchange(
        &mut self,
        pair: (i32, i32),
        (payer, payee): (Account, Account),
        (amount, fee_payer): (i64, FeePayer),
        purpose: Purpose,
    ) -> (i64, i64) {
        let Some((_, kind)) = purpose.transfer() else {
            return (0, 0);
        };
        let rates = self.world.get::<CurrencyState>();
        let payment = ExchangePayment {
            pair,
            payer,
            payee,
            amount,
            destination_limit: i64::MAX,
            rate: rates.rate(pair.0 as usize, pair.1 as usize),
            fee_rate: self.conversion.fee_rate,
            fee_payer,
            kind,
            turn: self.world.get::<SimClock>().turn,
        };
        let fill = self.conversion.budget.convert_and_pay(self.world, payment);
        fill.map_or((0, 0), |fill| {
            let fee = match fee_payer {
                FeePayer::Payer => 0,
                FeePayer::Recipient => fill.fee,
            };
            (fill.source, fill.destination - fee)
        })
    }

    fn booked(&mut self, company: i32, row: i32, coins: i64, purpose: Purpose) -> i64 {
        let book = &mut self.world.get_mut::<ContractTable>().partnership;
        book_move(book, company, row, coins, purpose);
        coins
    }
}
