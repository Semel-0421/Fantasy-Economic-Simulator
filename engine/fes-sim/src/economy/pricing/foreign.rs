//! Household purchases of stock titled in another currency area.
use crate::agents::intermediation::{
    agency::{self, ShelfSale},
    tax::{TaxAmount, TaxEntryKind},
    tax_books,
};
use crate::agents::labor::LaborState;
use crate::agents::money_ledger::state_account;
use crate::agents::purses::PurseState;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::settlement::exchange::{
    CurrencyPair, ExchangeBudget, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::economy::settlement::take_operator_charges;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::stats::{transfer_from_buffer, Account, GoodsRecord, Journal, Record, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{Services, SimContext, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

pub(super) struct MarketExchange<'a> {
    pub world: &'a mut WorldState,
    nodes: &'a NodeTable,
    available: ExchangeBudget,
    reservations: MarketReservations,
    fee_rate: Fx,
    turn: i32,
}

/// Pair reservations shared by market clearing and weekly household settlement.
pub(crate) struct MarketReservations {
    budget: ExchangeBudget,
    pairs: Vec<CurrencyPair>,
}

impl<'a> MarketExchange<'a> {
    pub(super) fn new(
        world: &'a mut WorldState,
        services: &'a Services,
        markets: &MarketStore,
        turn: i32,
    ) -> Self {
        let nodes = services.get::<NodeTable>();
        let mut budget = ExchangeBudget::take(world);
        let mut pairs = BTreeMap::<CurrencyPair, i64>::new();
        for (cell, lot) in markets.titled_lots() {
            let market = markets.market_for_cell(cell);
            let Some(pair) = currency_pair(world, nodes, market, lot.owner) else {
                continue;
            };
            if pair.0 == pair.1 {
                continue;
            }
            if !agency::listed_at(world, &lot, pair.0, i64::from(markets.price[cell])) {
                continue;
            }
            let rate = exchange_rate(world, pair);
            let max_source = budget.source_limit(pair, rate);
            let gross = i64::from(markets.price[cell]).max(0) * i64::from(lot.units);
            let total = pairs.entry(pair).or_default();
            // Separate fills can round the same gross value differently.
            *total = total
                .saturating_add(rate.mul_int(gross.min(max_source)))
                .saturating_add(i64::from(lot.units));
        }
        for (&pair, &want) in &pairs {
            budget.reserve(pair, want);
        }
        Self {
            world,
            nodes,
            available: budget.clone(),
            reservations: MarketReservations {
                budget,
                pairs: pairs.into_keys().collect(),
            },
            fee_rate: services.database.config.exchange_fee,
            turn,
        }
    }

    pub(super) fn finish(self) -> MarketReservations {
        self.reservations
    }

    pub(super) fn pair(&self, market: i32, owner: Account) -> Option<CurrencyPair> {
        currency_pair(self.world, self.nodes, market, owner)
    }

    pub(super) fn supply_budget(&self) -> ExchangeBudget {
        self.available.clone()
    }

    pub(super) fn has_foreign(&self) -> bool {
        !self.reservations.pairs.is_empty()
    }

    pub(super) fn quote_shelf(
        &self,
        markets: &MarketStore,
        cell: usize,
        buyer: Account,
        want: i32,
    ) -> Vec<LotFill> {
        let currency = self.nodes.continent[markets.market_for_cell(cell) as usize];
        let price = i64::from(markets.price[cell]);
        markets.quote_shelf(cell, buyer, want, |lot| {
            agency::listed_at(self.world, lot, currency, price)
        })
    }

    pub(super) fn quote_stock(
        &self,
        markets: &MarketStore,
        cell: usize,
        buyer: Account,
        want: i32,
        supply: &mut ExchangeBudget,
    ) -> i64 {
        let market = markets.market_for_cell(cell);
        let price = i64::from(markets.price[cell]);
        let mut total = 0;
        for lot in self.quote_shelf(markets, cell, buyer, i32::MAX) {
            let remaining = i64::from(want) - total;
            if remaining <= 0 {
                break;
            }
            let Some(pair) = self.pair(market, lot.owner) else {
                continue;
            };
            let units = remaining.min(i64::from(lot.units));
            if pair.0 == pair.1 {
                total += units;
                continue;
            }
            if price <= 0 {
                continue;
            }
            let rate = exchange_rate(self.world, pair);
            let units = units.min(supply.source_limit(pair, rate) / price);
            let gross = rate.mul_int(price * units);
            if gross > 0 {
                supply.use_capacity(pair, gross);
                total += units;
            }
        }
        total
    }

    /// Commit gross capacity for a whole-unit fill in the clearing pass only.
    /// Weekly settlement spends the actual net from the original reservations.
    pub(super) fn reserve_fill(
        &mut self,
        cash: &HouseholdCash,
        buyer: Account,
        seller: Account,
        pair: CurrencyPair,
        price: i64,
        units: i64,
    ) -> i64 {
        let Account::Households(node) = buyer else {
            unreachable!("household fill");
        };
        let rate = exchange_rate(self.world, pair);
        let mut ledger = HouseholdLedger {
            world: self.world,
            buyer,
            funds: cash.cash[node as usize],
            household_cash: &cash.cash,
        };
        let payment = ExchangePayment {
            pair,
            payer: buyer,
            payee: seller,
            amount: price * units,
            destination_limit: i64::MAX,
            rate,
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: self.turn,
        };
        let Some(fill) = self.available.quote_payment(&mut ledger, payment) else {
            return 0;
        };
        let units = fill.source / price;
        let gross = rate.mul_int(price * units);
        if gross == 0 {
            return 0;
        }
        self.available.use_capacity(pair, gross);
        units
    }
}

impl MarketReservations {
    pub(crate) fn settle(
        &mut self,
        ctx: &mut SimContext,
        sale: ConsumptionSale,
        buyer: Account,
        funds: &mut i64,
        tax: i64,
    ) -> i64 {
        let pair = sale.exchange.expect("foreign household fill");
        let turn = ctx.turn();
        let rate = exchange_rate(&ctx.world, pair);
        let mut ledger = HouseholdLedger {
            world: &mut ctx.world,
            buyer,
            funds: *funds,
            household_cash: &[],
        };
        let first = ledger.world.journal.records().len();
        let tax_account = state_account(
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<NodeBanks>(),
            sale.market,
        );
        ledger.pay(tax_account, tax, TransferKind::Tax, turn);
        let (commission, storage) = operator_charges(&mut ledger, sale, tax, turn);
        let net = sale.value - tax - commission - storage;
        let payment = ExchangePayment {
            pair,
            payer: buyer,
            payee: sale.seller,
            amount: net,
            destination_limit: i64::MAX,
            rate,
            fee_rate: ctx.services.database.config.exchange_fee,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn,
        };
        let converted = self.settle_net(&mut ledger, payment);
        *funds = ledger.funds;
        let goods = GoodsRecord {
            seller: sale.seller,
            buyer,
            good: sale.good,
            qty: sale.quantity,
            value: sale.value,
            turn,
        };
        // External inventory costs refer to the next goods row.
        if let Some(group) = crate::stats::inventory::owner_group(ledger.world, goods.seller) {
            ledger.world.journal.note_external_inventory(
                group,
                sale.basis_currency.unwrap_or(pair.1),
                sale.basis,
            );
        }
        if let Some(fill) = &converted {
            ledger
                .world
                .journal
                .record_foreign_household_sale(goods, pair.0, first, fill.fee);
        } else {
            ledger.world.journal.record_goods_in_currency(goods, pair.0);
            // There is no two-sided FX link from which the weekly collector can recover this fee.
            tax_books::book(
                ledger.world,
                sale.seller,
                TaxEntryKind::Fee,
                pair.0,
                TaxAmount::from_coins(commission),
                Vec::new(),
            );
        }
        record_delivery(
            ledger.world,
            sale,
            goods,
            pair,
            converted.as_ref(),
            commission + storage,
        );
        storage
    }

    fn settle_net(
        &mut self,
        ledger: &mut HouseholdLedger<'_>,
        payment: ExchangePayment,
    ) -> Option<ExchangeFill> {
        if payment.rate.mul_int(payment.amount) > 0 {
            let fill = self
                .budget
                .convert_and_pay(ledger, payment)
                .expect("the gross household fill reserved the net conversion");
            assert_eq!(fill.source, payment.amount);
            return Some(fill);
        }
        if payment.amount > 0 {
            // The rounded home receipt and recipient-paid fee are both zero.
            let first = ledger.world.journal.records().len();
            ledger.pay(
                Account::InternationalReserve(payment.pair.0),
                payment.amount,
                payment.kind,
                payment.turn,
            );
            ledger
                .world
                .journal
                .link_foreign(payment.pair.0, payment.pair.1, first);
        }
        None
    }

    pub(crate) fn settle_agency(&mut self, ctx: &mut SimContext, sales: Vec<ShelfSale>) {
        self.release_sales();
        for sale in sales {
            agency::settle_sale(&mut ctx.world, &ctx.services, &mut self.budget, sale);
        }
    }

    fn release_sales(&mut self) {
        for pair in self.pairs.drain(..) {
            self.budget.release(pair);
        }
    }

    pub(crate) fn finish(mut self, world: &mut WorldState) {
        self.release_sales();
        self.budget.put_back(world);
    }
}

fn currency_pair(
    world: &WorldState,
    nodes: &NodeTable,
    market: i32,
    owner: Account,
) -> Option<CurrencyPair> {
    let from = nodes.continent[market as usize];
    lot_owner_currency(world, nodes, owner).map(|to| (from, to))
}

fn exchange_rate(world: &WorldState, (from, to): CurrencyPair) -> Fx {
    world
        .get::<CurrencyState>()
        .rate(from as usize, to as usize)
}

fn operator_charges(
    ledger: &mut HouseholdLedger<'_>,
    sale: ConsumptionSale,
    tax: i64,
    turn: i32,
) -> (i64, i64) {
    let markets = ledger.world.get::<MarketStore>();
    let cell = markets
        .try_find_cell(sale.market as usize, sale.good)
        .expect("cleared household market");
    let untaxed = sale.value - tax;
    let Some(charges) =
        take_operator_charges(ledger.world, cell, sale.seller, sale.agency, untaxed)
    else {
        return (0, 0);
    };
    ledger.pay(
        charges.operator,
        charges.commission,
        TransferKind::MarketCommission,
        turn,
    );
    ledger.pay(
        charges.operator,
        charges.storage,
        TransferKind::StorageFee,
        turn,
    );
    (charges.commission, charges.storage)
}

fn record_delivery(
    world: &mut WorldState,
    sale: ConsumptionSale,
    goods: GoodsRecord,
    pair: CurrencyPair,
    converted: Option<&ExchangeFill>,
    operator_fee: i64,
) {
    let purse = world.get::<PurseState>().node_float[sale.market as usize];
    world.get_mut::<LaborState>().quarter_spending[purse as usize] += goods.value;
    world
        .price_evidence
        .record_delivery(sale.buyer, sale.market, goods.good, goods.qty);
    if matches!(goods.seller, Account::Player(_)) {
        let receipt_fee =
            world
                .get::<CurrencyState>()
                .convert(operator_fee, pair.0 as usize, pair.1 as usize);
        let proceeds = converted.map_or(0, |fill| fill.destination - fill.fee);
        world
            .journal
            .record_consignment_sale(sale.market, goods, proceeds, receipt_fee);
        world.journal.note_player_sale_costs([(
            goods.qty,
            sale.basis_currency
                .zip(sale.basis.and_then(|basis| basis.book_cost())),
        )]);
    }
}

struct HouseholdLedger<'a> {
    world: &'a mut WorldState,
    buyer: Account,
    funds: i64,
    /// Cash belonging to other households while the pricing pass holds their table.
    household_cash: &'a [i64],
}

impl HouseholdLedger<'_> {
    fn pay(&mut self, payee: Account, amount: i64, kind: TransferKind, turn: i32) {
        if amount > 0 {
            let entry = Record {
                payer: self.buyer,
                payee,
                amount,
                kind,
                turn,
            };
            assert_eq!(self.post(entry), amount);
        }
    }
}

impl ExchangeLedger for HouseholdLedger<'_> {
    fn balance(&mut self, account: Account) -> Option<i64> {
        match account {
            Account::Households(_) if account == self.buyer => Some(self.funds),
            Account::Households(node) => self
                .household_cash
                .get(node as usize)
                .copied()
                .or_else(|| self.world.balance(account)),
            _ => self.world.balance(account),
        }
    }

    fn post(&mut self, entry: Record) -> i64 {
        if entry.payer == self.buyer {
            transfer_from_buffer(self.world, entry, &mut self.funds)
        } else {
            self.world.post(entry)
        }
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.world.journal
    }
}
