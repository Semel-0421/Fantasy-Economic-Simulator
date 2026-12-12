//! Household purchases of stock titled in another currency area.
use crate::agents::labor::LaborState;
use crate::agents::money_ledger::state_account;
use crate::agents::purses::PurseState;
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::settlement::exchange::{
    CurrencyPair, ExchangeBudget, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::economy::settlement::{charges_seller, funded_units, market_operator};
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::stats::{
    transfer_from_buffer, transfer_to_buffer, Account, GoodsRecord, Journal, Record, TransferKind,
};
use crate::world::{NodeBanks, NodeTable};
use crate::{Services, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

pub(super) struct MarketExchange<'a> {
    pub world: &'a mut WorldState,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    budget: ExchangeBudget,
    pairs: BTreeMap<CurrencyPair, i64>,
    luxury_rate: i64,
    fee_rate: Fx,
    turn: i32,
}

struct Withholding {
    gross: i64,
    tax: i64,
    commission: i64,
    storage: i64,
}

impl Withholding {
    fn net(&self) -> i64 {
        self.gross - self.tax - self.commission - self.storage
    }
}

/// Temporary spending and charge balances used by non-mutating supply quotes.
pub(super) struct SupplyBudget {
    budget: ExchangeBudget,
    charges: BTreeMap<(i32, Account), (i64, i64)>,
}

impl<'a> MarketExchange<'a> {
    pub(super) fn new(
        world: &'a mut WorldState,
        services: &'a Services,
        markets: &MarketStore,
        turn: i32,
    ) -> Self {
        let budget = ExchangeBudget::take(world);
        let mut fx = Self {
            world,
            nodes: services.get::<NodeTable>(),
            banks: services.get::<NodeBanks>(),
            budget,
            pairs: BTreeMap::new(),
            luxury_rate: services.database.config.luxury_tax.raw(),
            fee_rate: services.database.config.exchange_fee,
            turn,
        };
        for (cell, lot) in markets.titled_lots() {
            let market = markets.market_for_cell(cell);
            let Some(pair) = fx.pair(market, lot.owner) else {
                continue;
            };
            if pair.0 == pair.1 {
                continue;
            }
            let rate = fx.rate(pair);
            let max_source = fx.budget.source_limit(pair, rate);
            let liability = rate.mul_int(
                (i64::from(markets.price[cell]).max(0) * i64::from(lot.units)).min(max_source),
            );
            let total = fx.pairs.entry(pair).or_default();
            // The gross shelf value is an upper bound even if charges round separately.
            *total = total
                .saturating_add(liability)
                .saturating_add(i64::from(lot.units));
        }
        for (&pair, &want) in &fx.pairs {
            fx.budget.reserve(pair, want);
        }
        fx
    }

    pub(super) fn finish(mut self) {
        for &pair in self.pairs.keys() {
            self.budget.release(pair);
        }
        self.budget.put_back(self.world);
    }

    pub(super) fn pair(&self, market: i32, owner: Account) -> Option<CurrencyPair> {
        let from = self.nodes.continent[market as usize];
        lot_owner_currency(self.world, self.nodes, owner).map(|to| (from, to))
    }

    fn rate(&self, (from, to): CurrencyPair) -> Fx {
        self.world
            .get::<CurrencyState>()
            .rate(from as usize, to as usize)
    }

    pub(super) fn supply_budget(&self) -> SupplyBudget {
        SupplyBudget {
            budget: self.budget.clone(),
            charges: BTreeMap::new(),
        }
    }

    pub(super) fn has_foreign(&self) -> bool {
        !self.pairs.is_empty()
    }

    pub(super) fn quote_stock(
        &self,
        markets: &MarketStore,
        cell: usize,
        buyer: Account,
        want: i32,
        supply: &mut SupplyBudget,
    ) -> i64 {
        let market = markets.market_for_cell(cell);
        let price = i64::from(markets.price[cell]);
        let mut total = 0;
        for lot in markets.quote_household(cell, buyer, i32::MAX) {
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
            let rate = self.rate(pair);
            let limit = supply.budget.source_limit(pair, rate);
            let operator = self.operator(markets, market, lot.owner);
            let prior = supply.charges.entry((market, lot.owner)).or_default();
            let quote = |units| {
                household_withholding(
                    markets,
                    cell,
                    lot.owner,
                    operator,
                    price * units,
                    self.luxury_rate,
                    *prior,
                )
            };
            let units = funded_units(units, |units| quote(units).net() <= limit);
            let amounts = quote(units);
            let converted = rate.mul_int(amounts.net());
            if converted > 0 {
                supply.budget.use_capacity(pair, converted);
                prior.0 = prior.0.saturating_add(amounts.gross - amounts.tax);
                prior.1 = prior.1.saturating_add(amounts.storage);
                total += units;
            }
        }
        total
    }

    fn operator(&self, markets: &MarketStore, market: i32, seller: Account) -> Option<Account> {
        market_operator(self.world, markets, market)
            .filter(|&operator| charges_seller(self.world, operator, seller))
    }

    fn request(
        &self,
        pair: CurrencyPair,
        rate: Fx,
        payer: Account,
        payee: Account,
    ) -> ExchangePayment {
        ExchangePayment {
            pair,
            payer,
            payee,
            amount: 0,
            destination_limit: i64::MAX,
            rate,
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: self.turn,
        }
    }

    /// Pay a whole-lot fill from the detached household cash and book every leg immediately.
    pub(super) fn buy(
        &mut self,
        markets: &mut MarketStore,
        cash: &mut HouseholdCash,
        buyer_node: i32,
        cell: usize,
        lot: LotFill,
    ) -> i64 {
        let market = markets.market_for_cell(cell);
        let payer = self.world.household_account_node(buyer_node);
        let buyer = Account::Households(payer);
        let pair = self.pair(market, lot.owner).expect("eligible lot owner");
        let rate = self.rate(pair);
        let price = i64::from(markets.price[cell]);
        let tax_account = state_account(self.nodes, self.banks, market);
        let operator = self.operator(markets, market, lot.owner);
        let payment = self.request(pair, rate, buyer, lot.owner);
        let request = |amount| ExchangePayment { amount, ..payment };
        let mut ledger = HouseholdLedger {
            world: &mut *self.world,
            cash: &mut cash.cash,
        };
        let limit = self.budget.source_limit(pair, rate);
        let amounts_for = |units| {
            let gross = units * price;
            household_withholding(
                markets,
                cell,
                lot.owner,
                operator,
                gross,
                self.luxury_rate,
                (0, 0),
            )
        };
        let units = funded_units(i64::from(lot.units), |units| {
            let amounts = amounts_for(units);
            ledger.can_fund(request(amounts.net()), tax_account, operator, &amounts)
                && amounts.net() <= limit
                && (rate.mul_int(amounts.net()) == 0
                    || self
                        .budget
                        .quote_payment(&mut ledger, request(amounts.net()))
                        .is_some_and(|fill| fill.source == amounts.net()))
        });
        let amounts = amounts_for(units);
        if units == 0 || rate.mul_int(amounts.net()) == 0 {
            return 0;
        }
        let fill = markets.clip_fill(cell, lot, units as i32);
        assert!(markets.consume_owned(cell, &[fill]));
        let first = ledger.journal().records().len();
        let payment = request(amounts.net());
        ledger.post_withholding(payment, tax_account, operator, &amounts);
        if operator.is_some() {
            assert_eq!(
                markets.charge_commission(cell, lot.owner, amounts.gross - amounts.tax),
                amounts.commission
            );
            markets.record_storage_payment(cell, lot.owner, amounts.storage);
        }
        let converted = self
            .budget
            .convert_and_pay(&mut ledger, payment)
            .expect("preflighted foreign household purchase");
        assert_eq!(converted.source, amounts.net());
        let goods = GoodsRecord {
            seller: lot.owner,
            buyer,
            good: markets.cell_good[cell],
            qty: units,
            value: amounts.gross,
            turn: self.turn,
        };
        let evidence = SaleEvidence {
            goods,
            fill,
            pair,
            converted,
            first,
            operator_fee: amounts.commission + amounts.storage,
        };
        record_sale(ledger.world, market, buyer_node, evidence);
        cash.spent_year[payer as usize] += amounts.gross;
        if buyer_node != market {
            cash.reach_in[market as usize] += amounts.gross;
        }
        units
    }
}

struct SaleEvidence {
    goods: GoodsRecord,
    fill: LotFill,
    pair: CurrencyPair,
    converted: ExchangeFill,
    first: usize,
    operator_fee: i64,
}

fn record_sale(world: &mut WorldState, market: i32, buyer_node: i32, sale: SaleEvidence) {
    let SaleEvidence {
        goods,
        fill,
        pair,
        converted,
        first,
        operator_fee,
    } = sale;
    let purse = world.get::<PurseState>().node_float[market as usize];
    world.get_mut::<LaborState>().quarter_spending[purse as usize] += goods.value;
    world
        .price_evidence
        .record_delivery(buyer_node, market, goods.good, goods.qty);
    if let Some(group) = crate::stats::inventory::owner_group(world, goods.seller) {
        world.journal.note_external_inventory(
            group,
            fill.basis_currency.unwrap_or(pair.1),
            fill.basis,
        );
    }
    world
        .journal
        .record_foreign_household_sale(goods, pair.0, first, converted.fee);
    if matches!(goods.seller, Account::Player(_)) {
        let receipt_fee =
            world
                .get::<CurrencyState>()
                .convert(operator_fee, pair.0 as usize, pair.1 as usize);
        world.journal.record_consignment_sale(
            market,
            goods,
            converted.destination - converted.fee,
            receipt_fee,
        );
        world
            .journal
            .note_player_sale_costs([(goods.qty, fill.sale_cost())]);
    }
}

fn household_withholding(
    markets: &MarketStore,
    cell: usize,
    seller: Account,
    operator: Option<Account>,
    gross: i64,
    rate: i64,
    prior: (i64, i64),
) -> Withholding {
    let tax = Fx::mul_int_raw(gross, rate).clamp(0, gross);
    let untaxed = gross - tax;
    let (commission, storage) = if operator.is_some() {
        let commission =
            (markets.preview_commission(cell, seller, prior.0.saturating_add(untaxed))
                - markets.preview_commission(cell, seller, prior.0))
            .min(untaxed);
        let storage = markets
            .storage_owed(cell, seller)
            .saturating_sub(prior.1)
            .clamp(0, untaxed - commission);
        (commission, storage)
    } else {
        (0, 0)
    };
    Withholding {
        gross,
        tax,
        commission,
        storage,
    }
}

struct HouseholdLedger<'a> {
    world: &'a mut WorldState,
    cash: &'a mut [i64],
}

impl HouseholdLedger<'_> {
    fn can_fund(
        &mut self,
        payment: ExchangePayment,
        tax: Account,
        operator: Option<Account>,
        amounts: &Withholding,
    ) -> bool {
        if !self
            .balance(payment.payer)
            .is_some_and(|balance| balance >= amounts.gross)
        {
            return false;
        }
        let tax_credit = if tax == Account::InternationalReserve(payment.pair.0) {
            amounts.tax + amounts.net()
        } else {
            amounts.tax
        };
        (tax_credit == 0
            || self
                .balance(tax)
                .and_then(|cash| cash.checked_add(tax_credit))
                .is_some())
            && operator.is_none_or(|operator| {
                self.balance(operator)
                    .and_then(|cash| cash.checked_add(amounts.commission + amounts.storage))
                    .is_some()
            })
    }

    fn post_withholding(
        &mut self,
        payment: ExchangePayment,
        tax: Account,
        operator: Option<Account>,
        amounts: &Withholding,
    ) {
        let mut post = |payee, amount, kind| {
            if amount > 0 {
                let entry = Record {
                    payer: payment.payer,
                    payee,
                    amount,
                    kind,
                    turn: payment.turn,
                };
                assert_eq!(self.post(entry), amount);
            }
        };
        post(tax, amounts.tax, TransferKind::Tax);
        if let Some(operator) = operator {
            post(operator, amounts.commission, TransferKind::MarketCommission);
            post(operator, amounts.storage, TransferKind::StorageFee);
        }
    }
}

impl ExchangeLedger for HouseholdLedger<'_> {
    fn balance(&mut self, account: Account) -> Option<i64> {
        match account {
            Account::Households(node) => self.cash.get(node as usize).copied(),
            _ => self.world.balance(account),
        }
    }

    fn post(&mut self, entry: Record) -> i64 {
        match (entry.payer, entry.payee) {
            (Account::Households(node), _) => {
                transfer_from_buffer(self.world, entry, &mut self.cash[node as usize])
            }
            (_, Account::Households(node)) => {
                transfer_to_buffer(self.world, entry, &mut self.cash[node as usize])
            }
            _ => self.world.post(entry),
        }
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.world.journal
    }
}
