//! Household purchases of stock titled in another currency area.
use super::exchange_setup::{self, Readers};
use super::titles::PassTitles;
use crate::agents::buildings::temple::purse_with_chest;
use crate::agents::intermediation::{
    agency::{self, ShelfSale},
    tax::{TaxAmount, TaxEntryKind},
    tax_books,
};
use crate::agents::labor::LaborState;
use crate::agents::merchants::exits::estate::{note_receipt, Receipt};
use crate::agents::money_ledger::state_account;
use crate::agents::purses::PurseState;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::markets::{
    is_sovereign, CellTitles, KeptOwnerCurrencies, LotFill, ShelfOffer, ShelfWalk,
};
use crate::economy::name_demand::Asked;
use crate::economy::settlement::exchange::{
    CurrencyPair, ExchangeBudget, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::economy::settlement::take_operator_charges;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::probe::Counter;
use crate::stats::{transfer_from_buffer, Account, GoodsRecord, Journal, Record, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{Services, SimContext, WorldState};
use fes_core::Fx;
use std::cell::RefCell;

pub(super) struct MarketExchange<'a> {
    pub world: &'a mut WorldState,
    nodes: &'a NodeTable,
    room: ExchangeRoom,
    reservations: MarketReservations,
    /// Per cell: its home-currency offer, kept until the pass changes the shelf.
    offers: RefCell<Vec<Option<KeptOffer>>>,
    /// The currency of every titled account, read once for the pass.
    owners: KeptOwnerCurrencies,
    /// Every cell's titled stock, kept until the pass changes the cell's shelf.
    titles: PassTitles,
}

/// A pass's per-cell tables, handed on to the next pass, which refills their memory instead of
/// allocating it again (the contents never carry over).
#[derive(Default)]
pub(super) struct CellTables {
    offers: Vec<Option<KeptOffer>>,
    titles: Vec<CellTitles>,
    /// The pass converted currencies: the next one reads offers only if it needs them.
    foreign: bool,
}

/// A cell's kept home-currency offer. After its households took back their own lots it holds
/// for them only: their lots never count in what they are offered, and no other lot changed.
#[derive(Default)]
struct KeptOffer {
    offer: ShelfOffer,
    only_for: Option<i32>,
}

/// One quote's own view of the conversion room. It copies the pass's budget only when it first
/// draws on it, so it must not outlive a change to that budget (`reserve_fill`).
#[derive(Default)]
pub(super) struct SupplyDraft(Option<ExchangeBudget>);

impl SupplyDraft {
    fn room<'a>(&'a self, shared: &'a ExchangeBudget) -> &'a ExchangeBudget {
        self.0.as_ref().unwrap_or(shared)
    }
}

/// What households may still convert for their purchases of the week, and on what terms.
pub(crate) struct ExchangeRoom {
    available: ExchangeBudget,
    fee_rate: Fx,
    turn: i32,
}

/// What the households of a purse take from a seller with another currency.
#[derive(Clone, Copy)]
pub(crate) struct ForeignFill {
    pub purse: i32,
    pub seller: Account,
    pub pair: CurrencyPair,
    pub asked: Asked,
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
        tables: CellTables,
    ) -> Self {
        let nodes = services.get::<NodeTable>();
        let mut budget = ExchangeBudget::take(world);
        let owners = KeptOwnerCurrencies::new(world, nodes);
        let readers = Readers {
            world,
            nodes,
            owners: &owners,
            markets,
        };
        // Offers are read with everything else unless the last pass converted currencies, when
        // they would most likely go unused.
        let offers_read = !tables.foreign;
        let mut survey = exchange_setup::survey(services, readers, &budget, offers_read);
        // Only home-currency purchases: every cell's offer is kept from the survey.
        let home_only = survey.pairs.is_empty();
        if home_only && !offers_read {
            world.probe().count(Counter::PricingSurveyAgainForOffers, 1);
            survey.cells = exchange_setup::survey(services, readers, &budget, true).cells;
        } else if !home_only && offers_read {
            world.probe().count(Counter::PricingSurveyOffersUnused, 1);
        }
        let CellTables {
            mut offers,
            titles: kept_titles,
            ..
        } = tables;
        let cells = markets.cell_count();
        offers.clear();
        offers.resize_with(cells, || home_only.then(KeptOffer::default));
        let surveyed = survey.cells.into_iter().map(|(cell, titles, offer)| {
            if home_only {
                offers[cell] = offer.map(|offer| KeptOffer {
                    offer,
                    only_for: None,
                });
            }
            (cell, titles)
        });
        let titles = PassTitles::new(cells, surveyed, kept_titles);
        if home_only {
            let prefilled = offers.iter().filter(|offer| offer.is_some()).count();
            world
                .probe()
                .count(Counter::PricingOfferPrefilled, prefilled as u64);
        }
        let pairs = survey.pairs;
        for (&pair, &want) in &pairs {
            budget.reserve(pair, want);
        }
        Self {
            world,
            nodes,
            room: ExchangeRoom {
                available: budget.clone(),
                fee_rate: services.database.config.exchange_fee,
                turn,
            },
            reservations: MarketReservations {
                budget,
                pairs: pairs.into_keys().collect(),
            },
            offers: RefCell::new(offers),
            owners,
            titles,
        }
    }

    /// `MarketStore::open_units_where` of home-currency sellers, sovereign ones included, scanned
    /// once per cell until `shelf_changed`.
    pub(super) fn domestic_offer(&self, markets: &MarketStore, cell: usize, buyer: Account) -> i64 {
        let local = |markets: &MarketStore| self.local(markets.market_for_cell(cell));
        let Account::Households(household) = buyer else {
            return i64::from(markets.open_units_where(cell, buyer, local(markets)));
        };
        let mut offers = self.offers.borrow_mut();
        let slot = &mut offers[cell];
        if slot
            .as_ref()
            .is_some_and(|kept| kept.only_for.is_some_and(|only| only != household))
        {
            self.world.probe().count(Counter::PricingOfferForOthers, 1);
            *slot = None;
        }
        let kept = slot.get_or_insert_with(|| {
            let probe = self.world.probe();
            probe.count(Counter::PricingOfferScans, 1);
            probe.count_with(Counter::PricingOfferLots, || {
                markets.titled_lot_count(cell) as u64
            });
            KeptOffer {
                offer: markets.shelf_offer(cell, local(markets)),
                only_for: None,
            }
        });
        let units = kept.offer.to_household(household);
        #[cfg(feature = "testing")]
        assert_eq!(
            units,
            i64::from(markets.open_units_where(cell, buyer, local(markets))),
            "kept shelf offer differs from the shelf"
        );
        units
    }

    /// The pass took lots from `cell`, or cut them.
    pub(super) fn shelf_changed(&mut self, markets: &MarketStore, cell: usize) {
        self.offers.get_mut()[cell] = None;
        self.titles.refresh(self.world, markets, cell);
    }

    /// The cell's titled stock now (`PassTitles`).
    pub(super) fn titles(&self, markets: &MarketStore, cell: usize) -> CellTitles {
        self.titles.get(self.world, markets, cell)
    }

    /// Every cell's titled stock, for a read-only survey.
    pub(super) fn all_titles(&self) -> &[CellTitles] {
        self.titles.all()
    }

    /// The households of account `household` took back only their own lots of `cell`
    /// (`MarketStore::withdraw_owned`): the kept offer still holds for them.
    pub(super) fn own_withdrawn(&mut self, markets: &MarketStore, cell: usize, household: i32) {
        self.titles.refresh(self.world, markets, cell);
        let slot = &mut self.offers.get_mut()[cell];
        match slot {
            Some(kept) if kept.only_for.is_none_or(|only| only == household) => {
                kept.only_for = Some(household);
                self.world
                    .probe()
                    .count(Counter::PricingOfferKeptForOwner, 1);
            }
            _ => *slot = None,
        }
    }

    /// The reservations for settlement, and the pass's tables for the next pass to refill.
    pub(super) fn finish(self) -> (MarketReservations, CellTables) {
        let tables = CellTables {
            foreign: self.has_foreign(),
            offers: self.offers.into_inner(),
            titles: self.titles.into_buffer(),
        };
        (self.reservations, tables)
    }

    pub(super) fn pair(&self, market: i32, owner: Account) -> Option<CurrencyPair> {
        let from = self.nodes.continent[market as usize];
        self.owners
            .of(self.world, self.nodes, owner)
            .map(|to| (from, to))
    }

    pub(super) fn has_foreign(&self) -> bool {
        !self.reservations.pairs.is_empty()
    }

    fn listed<'s>(&'s self, markets: &MarketStore, cell: usize) -> impl Fn(&LotFill) -> bool + 's {
        let currency = self.nodes.continent[markets.market_for_cell(cell) as usize];
        let price = i64::from(markets.price[cell]);
        move |lot| {
            agency::listed_at(self.world, lot, currency, price)
                && (!is_sovereign(lot.owner)
                    || self.owners.of(self.world, self.nodes, lot.owner) == Some(currency))
        }
    }

    fn local(&self, market: i32) -> impl Fn(Account) -> bool + '_ {
        let home = self.nodes.continent[market as usize];
        move |owner| self.owners.of(self.world, self.nodes, owner) == Some(home)
    }

    /// Every listed fill of the cell in shelf order, read from the shelf as it is asked for.
    pub(super) fn shelf<'s>(
        &'s self,
        markets: &'s MarketStore,
        cell: usize,
        buyer: Account,
    ) -> impl Iterator<Item = LotFill> + 's {
        let probe = self.world.probe();
        probe.count(Counter::PricingShelfReads, 1);
        probe.count_with(Counter::PricingShelfLots, || {
            markets.titled_lot_count(cell) as u64
        });
        markets
            .shelf_fills(cell, buyer, i32::MAX, self.listed(markets, cell))
            .inspect(move |_| probe.count(Counter::PricingShelfLotsRead, 1))
    }

    /// The fills a household purchase is offered: every listed lot when a currency or an agency
    /// is involved, otherwise home-currency stock up to `funded` units.
    pub(super) fn open_purchase(
        &self,
        markets: &MarketStore,
        market: i32,
        cell: usize,
        buyer: Account,
        funded: i64,
    ) -> ShelfWalk {
        let probe = self.world.probe();
        probe.count(Counter::PricingBuyWalks, 1);
        probe.count_with(Counter::PricingBuyLots, || {
            markets.titled_lot_count(cell) as u64
        });
        if self.has_foreign() || self.titles(markets, cell).agency {
            markets.walk_shelf(cell, buyer, i32::MAX, self.listed(markets, cell))
        } else {
            let units = MarketStore::clamp_to_non_negative_int(funded);
            markets.walk_owned_where(cell, buyer, units, self.local(market))
        }
    }

    pub(super) fn next_fill(
        &self,
        markets: &MarketStore,
        market: i32,
        walk: &mut ShelfWalk,
    ) -> Option<LotFill> {
        let fill = if walk.local() {
            let local = self.local(market);
            markets.next_fill(walk, |lot| local(lot.owner))
        } else {
            let listed = self.listed(markets, walk.cell());
            markets.next_fill(walk, listed)
        };
        if fill.is_some() {
            self.world.probe().count(Counter::PricingBuyLotsRead, 1);
        }
        fill
    }

    /// Shadow check: the fills the purchase left unread still equal the copied quote.
    #[cfg(feature = "testing")]
    pub(super) fn close_purchase(&self, markets: &MarketStore, market: i32, walk: ShelfWalk) {
        if walk.local() {
            let local = self.local(market);
            markets.finish_walk(walk, |lot| local(lot.owner));
        } else {
            let listed = self.listed(markets, walk.cell());
            markets.finish_walk(walk, listed);
        }
    }

    pub(super) fn quote_stock(
        &self,
        markets: &MarketStore,
        cell: usize,
        buyer: Account,
        want: i32,
        supply: &mut SupplyDraft,
    ) -> i64 {
        let market = markets.market_for_cell(cell);
        let price = i64::from(markets.price[cell]);
        let mut total = 0;
        for lot in self.shelf(markets, cell, buyer) {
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
            let units =
                units.min(supply.room(&self.room.available).source_limit(pair, rate) / price);
            let gross = rate.mul_int(price * units);
            if gross > 0 {
                self.draw(supply).use_capacity(pair, gross);
                total += units;
            }
        }
        total
    }

    fn draw<'d>(&self, supply: &'d mut SupplyDraft) -> &'d mut ExchangeBudget {
        supply.0.get_or_insert_with(|| {
            self.world.probe().count(Counter::PricingBudgetCopies, 1);
            self.room.available.clone()
        })
    }

    /// `ExchangeRoom::reserve_fill` in the clearing pass, which holds the households' cash.
    pub(super) fn reserve_fill(
        &mut self,
        cash: &HouseholdCash,
        (purse, seller): (i32, Account),
        pair: CurrencyPair,
        price: i64,
        units: i64,
    ) -> i64 {
        let funds = purse_with_chest(self.world, cash, purse);
        let funds = (funds, cash.cash.as_slice());
        let fill = ForeignFill {
            purse,
            seller,
            pair,
            asked: Asked::plain(price),
        };
        self.room.reserve_fill(self.world, funds, fill, units)
    }
}

impl ExchangeRoom {
    /// Commit gross capacity for a whole-unit fill, as far as the `funds` of its purse go; the
    /// units. `others` is the cash of all purses while the caller holds it. Weekly settlement
    /// spends the actual net from the original reservations.
    pub(crate) fn reserve_fill(
        &mut self,
        world: &mut WorldState,
        (funds, others): (i64, &[i64]),
        fill: ForeignFill,
        units: i64,
    ) -> i64 {
        let ForeignFill { pair, asked, .. } = fill;
        let buyer = Account::Households(fill.purse);
        let rate = exchange_rate(world, pair);
        let mut ledger = HouseholdLedger {
            world,
            buyer,
            funds,
            household_cash: others,
        };
        let payment = ExchangePayment {
            pair,
            payer: buyer,
            payee: fill.seller,
            amount: asked.worth(units),
            destination_limit: i64::MAX,
            rate,
            fee_rate: self.fee_rate,
            fee_payer: FeePayer::Recipient,
            kind: TransferKind::Purchase,
            turn: self.turn,
        };
        let Some(quote) = self.available.quote_payment(&mut ledger, payment) else {
            return 0;
        };
        let units = asked.units_for(quote.source);
        let gross = rate.mul_int(asked.worth(units));
        if gross == 0 {
            return 0;
        }
        self.available.use_capacity(pair, gross);
        units
    }
}

impl MarketReservations {
    /// For purchases after the clearing pass: nothing is held for a pair beforehand.
    pub(crate) fn open(ctx: &mut SimContext) -> (ExchangeRoom, Self) {
        let budget = ExchangeBudget::take(&mut ctx.world);
        let room = ExchangeRoom {
            available: budget.clone(),
            fee_rate: ctx.services.database.config.exchange_fee,
            turn: ctx.turn(),
        };
        let pairs = Vec::new();
        (room, Self { budget, pairs })
    }

    pub(crate) fn settle(
        &mut self,
        ctx: &mut SimContext,
        sale: ConsumptionSale,
        buyer: Account,
        funds: &mut i64,
        tax: i64,
    ) -> i64 {
        // A bill is drawn only on goods in the borrower's own nation, so no lien crosses here.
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
        let proceeds = converted
            .as_ref()
            .map_or(0, |fill| fill.destination - fill.fee);
        let markets = ledger.world.get::<MarketStore>();
        if let Some(cell) = markets.try_find_cell(sale.market as usize, sale.good) {
            let receipt = Receipt::converted((cell, sale.sequence), sale.quantity as i32, proceeds);
            note_receipt(ledger.world, sale.seller, receipt);
        }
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

pub(super) fn exchange_rate(world: &WorldState, (from, to): CurrencyPair) -> Fx {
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
