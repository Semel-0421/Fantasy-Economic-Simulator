//! Goods of a merchant row sold to the dealer where it stands. Abroad the price is converted into
//! the row's own currency.
use crate::agents::bank_seizure::{dealer_bid, DealerBid};
use crate::agents::cargo::CargoLot;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::AgentTable;
use crate::context::Services;
use crate::economy::settlement::exchange::{ExchangeBudget, ExchangePayment, FeePayer};
use crate::economy::settlement::{acquisition_basis, funded_units, note_inventory_sale_cost};
use crate::economy::{CurrencyState, MarketStore};
use crate::schedule::TierSchedule;
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;

#[derive(Clone, Copy)]
pub(crate) struct DealerSale {
    row: i32,
    pub node: i32,
    /// The currency where the row stands, and that of its coins.
    pub here: i32,
    pub currency: i32,
    fee_rate: Fx,
}

impl DealerSale {
    pub fn of(world: &WorldState, services: &Services, row: i32) -> Self {
        let agents = world.get::<AgentTable>();
        let (node, home) = (agents.node[row as usize], agents.home[row as usize]);
        let nodes = services.get::<NodeTable>();
        Self {
            row,
            node,
            here: node_currency(nodes, node),
            currency: node_currency(nodes, home),
            fee_rate: services.database.config.exchange_fee,
        }
    }

    pub fn is_abroad(&self) -> bool {
        self.here != self.currency
    }

    fn account(&self) -> Account {
        Account::Merchant(self.row)
    }

    /// The shelf of `good` where the row stands.
    pub fn cell(&self, world: &WorldState, services: &Services, good: i32) -> Option<usize> {
        let nodes = services.get::<NodeTable>();
        let market = find_nearest_market(nodes, world.get::<MarketStore>(), self.node, good);
        let market = market.filter(|&(at, _)| at as i32 == self.node);
        market.map(|(_, cell)| cell)
    }

    /// The dealer's bid, for no more units than the row can be paid for.
    pub fn bid(
        &self,
        world: &mut WorldState,
        (services, schedule): (&Services, &TierSchedule),
        cell: usize,
        quantity: i32,
    ) -> Option<DealerBid> {
        let mut bid = dealer_bid(world, services, schedule, self.node, cell, quantity)?;
        let cash = world.get::<AgentTable>().cash[self.row as usize].max(0);
        let units = i64::from(bid.units).min(i64::MAX.saturating_sub(cash) / bid.price);
        let budget = ExchangeBudget::take(world);
        let units = funded_units(units, |units| {
            self.received(world, &budget, &bid, units).is_some()
        });
        budget.put_back(world);
        bid.units = units as i32;
        (units > 0).then_some(bid)
    }

    /// The bid for no more units than it takes for the row to receive `coins`; none if the row
    /// would receive nothing.
    pub fn bid_for(
        &self,
        world: &mut WorldState,
        mut bid: DealerBid,
        coins: i64,
    ) -> Option<DealerBid> {
        let budget = ExchangeBudget::take(world);
        let most = i64::from(bid.units);
        let mut received = |units| {
            let coins = self.received(world, &budget, &bid, units);
            coins.unwrap_or(0)
        };
        let pays = received(most) > 0;
        let short = funded_units(most, |units| received(units) < coins);
        budget.put_back(world);
        bid.units = most.min(short + 1) as i32;
        pays.then_some(bid)
    }

    /// What the row would receive for `units`, if the exchange can take their whole price.
    fn received(
        &self,
        world: &mut WorldState,
        budget: &ExchangeBudget,
        bid: &DealerBid,
        units: i64,
    ) -> Option<i64> {
        let gross = units * bid.price;
        if !self.is_abroad() {
            return Some(gross);
        }
        let payment = self.payment(world, bid.buyer, gross);
        let fill = budget.quote_payment(world, payment)?;
        (fill.source == gross).then_some(fill.destination - fill.fee)
    }

    fn payment(&self, world: &WorldState, buyer: Account, amount: i64) -> ExchangePayment {
        let rates = world.get::<CurrencyState>();
        ExchangePayment {
            pair: (self.here, self.currency),
            payer: buyer,
            payee: self.account(),
            amount,
            destination_limit: i64::MAX,
            rate: rates.rate(self.here as usize, self.currency as usize),
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: world.get::<SimClock>().turn,
        }
    }

    /// The buyer pays for the bid; what reaches the row in its own currency.
    pub fn take_price(&self, world: &mut WorldState, bid: &DealerBid) -> i64 {
        let gross = i64::from(bid.units) * bid.price;
        if !self.is_abroad() {
            let kind = TransferKind::Purchase;
            let paid = transfer(world, bid.buyer, self.account(), gross, kind);
            assert_eq!(paid, gross, "the dealer bids with its own coins");
            return paid;
        }
        let payment = self.payment(world, bid.buyer, gross);
        let mut budget = ExchangeBudget::take(world);
        let fill = budget.convert_and_pay(world, payment);
        budget.put_back(world);
        let fill = fill.expect("a quoted sale");
        assert_eq!(fill.source, gross, "a quoted sale");
        fill.destination - fill.fee
    }

    /// Moves goods the dealer has paid for to its shelf.
    pub fn deliver(
        &self,
        world: &mut WorldState,
        (cell, good): (usize, i32),
        bid: &DealerBid,
        lot: CargoLot,
    ) {
        let units = i64::from(lot.units);
        let sale = GoodsRecord {
            seller: self.account(),
            buyer: bid.buyer,
            good,
            qty: units,
            value: units * bid.price,
            turn: world.get::<SimClock>().turn,
        };
        let basis = acquisition_basis(world, sale, lot.basis);
        let markets = world.get_mut::<MarketStore>();
        assert!(
            markets.consign_owned_at(cell, bid.buyer, lot.units, basis, None),
            "the dealer bids for no more than its shelf holds"
        );
        markets.seal_last(cell, lot.mark);
        let count = markets.market_count();
        if let Some(source) = lot.freight_source().filter(|&source| {
            source == crate::stats::freight::UNKNOWN_SOURCE || (source as usize) < count
        }) {
            let freight = &mut world.merchant_freight;
            freight.record(sale.turn, source, self.node, good, units);
        }
        let paid_in = lot.basis_currency.unwrap_or(self.currency);
        note_inventory_sale_cost(world, sale, paid_in, lot.basis);
        if self.is_abroad() {
            world.journal.record_goods_in_currency(sale, self.here);
        } else {
            record_goods(world, sale);
        }
    }
}
