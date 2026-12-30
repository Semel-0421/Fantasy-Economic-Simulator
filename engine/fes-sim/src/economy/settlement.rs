use super::markets::{lot_owner_currency, InventoryBasis, LotFill, WholesaleBids};
use super::{CurrencyState, MarketStore};
use crate::agents::groups::{business_blocked, KIND_TRADING_COMPANY};
use crate::agents::intermediation::agency::{self, ShelfSale};
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount};
use crate::agents::{FacilityTable, GroupTable, PurseState};
use crate::context::SimContext;
use crate::stats::inventory::owner_group;
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use std::collections::BTreeMap;

pub(crate) mod across;
mod charges;
pub(crate) mod exchange;
use charges::cash_sale_as;
pub(crate) use charges::market_operator;
pub(crate) use charges::{accrue_storage, cash_market_sale, charges_seller, take_operator_charges};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketOrder {
    pub buyer: Account,
    pub cell: usize,
    pub units: i32,
    /// Maximum per-unit price in the market's currency.
    pub limit: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketOrderQuote {
    pub fills: Vec<LotFill>,
    pub unfilled: i32,
    pub unit_price: i32,
    pub gross: i64,
    pub commission: i64,
    pub storage: i64,
    pub buyer_currency: i32,
    pub market_currency: i32,
    pub buyer_debit: i64,
    pub exchange_fee: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FacilityWholesaleQuote {
    pub buyer: i32,
    pub units: i32,
    pub gross: i64,
    pub net: i64,
    cell: usize,
    lot: LotFill,
    requested: i32,
    currency: i32,
    turn: i32,
}

/// A cash-only bid for one ordinary facility lot already delivered to the market.
pub(crate) fn quote_facility_wholesale(
    ctx: &SimContext,
    cell: usize,
    seller: Account,
    sequence: u64,
    units: i32,
    buyer: i32,
) -> Option<FacilityWholesaleQuote> {
    let Account::Facility(facility) = seller else {
        return None;
    };
    let world = &ctx.world;
    let facilities = world.get::<FacilityTable>();
    if *facilities.owner.get(facility as usize)? != crate::agents::facilities::OWNER_NPC
        || owner_group(world, seller) == Some(buyer)
    {
        return None;
    }
    let markets = world.get::<MarketStore>();
    let lot = markets.quote_named_lot(cell, seller, sequence, units)?;
    let market = markets.market_for_cell(cell);
    let groups = world.get::<GroupTable>();
    let company = buyer as usize;
    if *groups.kind.get(company)? != KIND_TRADING_COMPANY || groups.node[company] != market {
        return None;
    }
    let nodes = ctx.services.get::<NodeTable>();
    let currency = lot_owner_currency(world, nodes, seller)?;
    if crate::world::node_currency(nodes, market) != currency {
        return None;
    }
    let mut cash = Account::Group(buyer).spendable(world)?;
    if cash <= 0 {
        return None;
    }
    let mut schedule = WholesaleBids::for_shelf_transfer(ctx, market, cell, buyer, lot.units)?;
    let mut remaining = lot.units;
    let mut gross = 0;
    while remaining > 0 {
        let fill = schedule.quote(i64::from(remaining), cash);
        if fill.units <= 0 {
            break;
        }
        let value = fill.units * fill.price;
        gross += value;
        cash -= value;
        remaining -= fill.units as i32;
        schedule.record_fill(fill.units);
    }
    let lot = markets.quote_named_lot(cell, seller, sequence, lot.units - remaining)?;
    let (commission, storage) = check_ordinary_receipts(world, cell, [(seller, gross)])?;
    Some(FacilityWholesaleQuote {
        buyer,
        units: lot.units,
        gross,
        net: gross - commission - storage,
        cell,
        lot,
        requested: units,
        currency,
        turn: ctx.turn(),
    })
}

/// Refuse a stale offer before changing cash, title, or the journal.
pub(crate) fn accept_facility_wholesale(
    ctx: &mut SimContext,
    quote: FacilityWholesaleQuote,
) -> bool {
    let seller = quote.lot.owner;
    if quote_facility_wholesale(
        ctx,
        quote.cell,
        seller,
        quote.lot.sequence,
        quote.requested,
        quote.buyer,
    ) != Some(quote)
    {
        return false;
    }
    let world = &mut ctx.world;
    let buyer = Account::Group(quote.buyer);
    let sale = GoodsRecord {
        seller,
        buyer,
        good: world.get::<MarketStore>().cell_good[quote.cell],
        qty: i64::from(quote.units),
        value: quote.gross,
        turn: quote.turn,
    };
    let basis = acquisition_basis(world, sale, quote.lot.basis)
        .expect("an external purchase establishes a cash basis");
    if !world.get_mut::<MarketStore>().replace_named_lot(
        quote.cell,
        quote.lot,
        buyer,
        basis,
        quote.currency,
    ) {
        return false;
    }
    settle_market_purchase(world, quote.cell, sale, quote.lot);
    true
}

pub fn quote_market_order(ctx: &SimContext, order: MarketOrder) -> Option<MarketOrderQuote> {
    quote_with_funds(ctx, order, order.buyer.spendable(&ctx.world)?)
}

pub(crate) fn quote_with_funds(
    ctx: &SimContext,
    order: MarketOrder,
    funds: i64,
) -> Option<MarketOrderQuote> {
    if business_blocked(&ctx.world, order.buyer) {
        return None;
    }
    quote_funded_order(ctx, order, funds, (false, false))
}

/// The player's own purchase at its market: a sovereign lot of the market's currency may fill it.
pub(crate) fn quote_direct(
    ctx: &SimContext,
    order: MarketOrder,
    funds: i64,
) -> Option<MarketOrderQuote> {
    if business_blocked(&ctx.world, order.buyer) {
        return None;
    }
    quote_funded_order(ctx, order, funds, (false, true))
}

/// `clear_market_order` of a direct order.
pub(crate) fn clear_direct_order(
    ctx: &mut SimContext,
    order: MarketOrder,
) -> Option<MarketOrderQuote> {
    let quote = quote_direct(ctx, order, order.buyer.spendable(&ctx.world)?)?;
    settle_market_order(ctx, order, &quote, false)?;
    Some(quote)
}

/// Quote ordinary supply spot stock within the shared turn reserve allowance.
pub(crate) fn quote_supply_spot(
    ctx: &SimContext,
    order: MarketOrder,
    funds: i64,
) -> Option<MarketOrderQuote> {
    quote_funded_order(ctx, order, funds, (true, false))
}

fn quote_funded_order(
    ctx: &SimContext,
    order: MarketOrder,
    funds: i64,
    (supply_spot, direct): (bool, bool),
) -> Option<MarketOrderQuote> {
    let world = &ctx.world;
    let markets = world.get::<MarketStore>();
    let unit_price = *markets.price.get(order.cell)?;
    if order.units <= 0
        || unit_price <= 0
        || unit_price > order.limit
        || matches!(order.buyer, Account::InternationalReserve(_))
    {
        return None;
    }
    order.buyer.spendable(world)?;
    let buyer = order.buyer.canonical(world);
    let market = markets.market_for_cell(order.cell);
    let nodes = ctx.services.get::<NodeTable>();
    let buyer_currency = *nodes.continent.get(buyer.node(world) as usize)?;
    let market_currency = nodes.continent[market as usize];
    let local = buyer_currency == market_currency;
    let capacity = purchase_capacity(world, (buyer_currency, market_currency), funds, supply_spot)?;
    let price = i64::from(unit_price);
    let amount = |units| price * units;
    let currency = world.get::<CurrencyState>();
    let exchange_fee = ctx.services.database.config.exchange_fee;
    let debit = |gross| {
        let principal = currency.convert(gross, market_currency as usize, buyer_currency as usize);
        let fee = if local {
            0
        } else {
            exchange_fee.mul_int(principal).max(0)
        };
        principal
            .checked_add(fee)
            .map(|total| (principal, fee, total))
    };
    let units = funded_units(
        i64::from(order.units).min(capacity.max(0) / price),
        |units| debit(amount(units)).is_some_and(|(_, _, total)| total <= funds),
    ) as i32;
    if units == 0 {
        return None;
    }
    let fills = quote_settling_shelf(
        ctx,
        order.cell,
        buyer,
        units,
        (market_currency, local),
        (!supply_spot, direct),
    );
    let filled: i32 = fills.iter().map(|lot| lot.units).sum();
    let gross = amount(i64::from(filled));
    let (principal, exchange_fee, buyer_debit) = debit(gross)?;
    if filled == 0 || principal <= 0 {
        return None;
    }
    if !local {
        Account::InternationalReserve(buyer_currency)
            .spendable(world)?
            .checked_add(buyer_debit)?;
    }
    let (commission, storage) = check_market_receipts(world, order.cell, unit_price, &fills)?;
    Some(MarketOrderQuote {
        fills,
        unfilled: order.units - filled,
        unit_price,
        gross,
        commission,
        storage,
        buyer_currency,
        market_currency,
        buyer_debit,
        exchange_fee,
    })
}

fn purchase_capacity(
    world: &WorldState,
    pair: exchange::CurrencyPair,
    funds: i64,
    supply_spot: bool,
) -> Option<i64> {
    if pair.0 == pair.1 {
        return Some(funds);
    }
    let reserve = Account::InternationalReserve(pair.1).spendable(world)?;
    if supply_spot {
        return Some(reserve.min(exchange::ExchangeBudget::available_in_world(world, pair)));
    }
    Some(reserve)
}

fn quote_settling_shelf(
    ctx: &SimContext,
    cell: usize,
    buyer: Account,
    units: i32,
    (market_currency, local): (i32, bool),
    (agency_eligible, direct): (bool, bool),
) -> Vec<LotFill> {
    let world = &ctx.world;
    let markets = world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let unit_price = markets.price[cell];
    let eligible = |seller: Account| {
        let seller = seller.canonical(world);
        seller != buyer
            && (local || seller != Account::InternationalReserve(market_currency))
            && seller.spendable(world).is_some()
            && nodes.continent.get(seller.node(world) as usize) == Some(&market_currency)
    };
    let listed = |lot: &LotFill| {
        eligible(lot.owner) && agency::listed_at(world, lot, market_currency, i64::from(unit_price))
    };
    match (
        agency_eligible && markets.has_agency_stock(cell),
        direct && local,
    ) {
        (true, true) => markets.quote_open_shelf(cell, buyer, units, listed),
        (true, false) => markets.quote_shelf(cell, buyer, units, listed),
        (false, true) => markets.quote_open_where(cell, buyer, units, eligible),
        (false, false) => markets.quote_owned_where(cell, buyer, units, eligible),
    }
}

/// The goods shown as in stock: the market's own, every free consigned lot, and the agency lots a
/// local buyer can take at the current price.
pub(crate) fn shelf_stock(ctx: &SimContext, cell: usize) -> i32 {
    let markets = ctx.world.get::<MarketStore>();
    let own = markets.stock[cell].saturating_add(markets.owned_units(cell));
    if !markets.has_agency_stock(cell) {
        return own;
    }
    let currency = node_currency(ctx.services.get(), markets.market_for_cell(cell));
    let buyer = Account::Player(currency);
    let lots = quote_settling_shelf(ctx, cell, buyer, i32::MAX, (currency, true), (true, false));
    let agency = lots.iter().filter(|lot| lot.agency.is_some());
    own.saturating_add(agency.map(|lot| lot.units).sum())
}

pub(crate) fn check_market_receipts(
    world: &WorldState,
    cell: usize,
    unit_price: i32,
    fills: &[LotFill],
) -> Option<(i64, i64)> {
    if fills.iter().any(|lot| lot.agency.is_some()) {
        return check_agency_receipts(world, cell, unit_price, fills);
    }
    let mut total_by_seller = BTreeMap::new();
    for lot in fills {
        *total_by_seller
            .entry(lot.owner.canonical(world))
            .or_insert(0) += i64::from(unit_price) * i64::from(lot.units);
    }
    check_ordinary_receipts(world, cell, total_by_seller)
}

fn check_ordinary_receipts(
    world: &WorldState,
    cell: usize,
    total_by_seller: impl IntoIterator<Item = (Account, i64)>,
) -> Option<(i64, i64)> {
    let markets = world.get::<MarketStore>();
    let operator = market_operator(world, markets, markets.market_for_cell(cell));
    let mut commission = 0;
    let mut storage = 0;
    let mut operator_proceeds = 0;
    for (seller, value) in total_by_seller {
        let (fee, rent) =
            if operator.is_some_and(|operator| charges_seller(world, operator, seller)) {
                let fee = markets.preview_commission(cell, seller, value);
                let rent = markets.storage_owed(cell, seller).min(value - fee);
                (fee, rent)
            } else {
                (0, 0)
            };
        seller.spendable(world)?.checked_add(value - fee - rent)?;
        if operator == Some(seller) {
            operator_proceeds = value;
        }
        commission += fee;
        storage += rent;
    }
    if let Some(operator) = operator.filter(|_| commission + storage > 0) {
        operator
            .spendable(world)?
            .checked_add(operator_proceeds + commission + storage)?;
    }
    Some((commission, storage))
}

fn check_agency_receipts(
    world: &WorldState,
    cell: usize,
    unit_price: i32,
    fills: &[LotFill],
) -> Option<(i64, i64)> {
    let markets = world.get::<MarketStore>();
    let operator = market_operator(world, markets, markets.market_for_cell(cell));
    let mut sale_value = BTreeMap::<Account, i64>::new();
    let mut withheld = BTreeMap::<(Account, Option<i32>), i64>::new();
    let mut credits = BTreeMap::<Account, i64>::new();
    let mut commission = 0;
    let mut storage = 0;
    for lot in fills {
        let seller = lot.owner.canonical(world);
        let value = i64::from(unit_price) * i64::from(lot.units);
        let mut fee = 0;
        let mut rent = 0;
        if let Some(operator) = operator {
            if charges_seller(world, operator, seller) {
                let sold = sale_value.entry(seller).or_default();
                fee = markets.preview_commission(cell, seller, *sold + value)
                    - markets.preview_commission(cell, seller, *sold);
                *sold += value;
            }
            if charges_seller(
                world,
                operator,
                lot.agency.map_or(seller, |agency| agency.custodian),
            ) {
                let used = withheld
                    .entry((seller, lot.agency.map(|agency| agency.contract)))
                    .or_default();
                rent =
                    (markets.storage_owed_for(cell, seller, lot.agency) - *used).min(value - fee);
                *used += rent;
            }
            *credits.entry(operator).or_default() += fee + rent;
        }
        *credits.entry(seller).or_default() += value - fee - rent;
        commission += fee;
        storage += rent;
    }
    for (payee, credit) in credits {
        payee.spendable(world)?.checked_add(credit)?;
    }
    Some((commission, storage))
}

/// Requote live funds and title before clearing. A refused order leaves every book untouched.
pub fn clear_market_order(ctx: &mut SimContext, order: MarketOrder) -> Option<MarketOrderQuote> {
    let quote = quote_market_order(ctx, order)?;
    settle_market_order(ctx, order, &quote, false)?;
    Some(quote)
}

/// Commit the spot quote screened alongside a supply carriage leg.
pub(crate) fn clear_supply_spot(
    ctx: &mut SimContext,
    order: MarketOrder,
    quote: &MarketOrderQuote,
) {
    assert!(settle_market_order(ctx, order, quote, true).is_some());
}

fn settle_market_order(
    ctx: &mut SimContext,
    order: MarketOrder,
    quote: &MarketOrderQuote,
    supply_spot: bool,
) -> Option<()> {
    let markets = ctx.world.get_mut::<MarketStore>();
    if !markets.consume_owned(order.cell, &quote.fills) {
        return None;
    }
    settle_market_money(ctx, order, quote, supply_spot);
    Some(())
}

/// Every payment, charge and record of a purchase whose goods have left the shelf.
pub(crate) fn settle_market_money(
    ctx: &mut SimContext,
    order: MarketOrder,
    quote: &MarketOrderQuote,
    supply_spot: bool,
) {
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let good = world.get::<MarketStore>().cell_good[order.cell];
    let foreign = quote.buyer_currency != quote.market_currency;
    let supply_budget = (foreign && supply_spot).then(|| exchange::ExchangeBudget::take(world));
    let origin = Account::InternationalReserve(quote.buyer_currency);
    let payer = if foreign {
        Account::InternationalReserve(quote.market_currency)
    } else {
        order.buyer
    };
    let first = world.journal.records().len();
    if foreign {
        let principal = quote.buyer_debit - quote.exchange_fee;
        assert_eq!(
            transfer(
                world,
                order.buyer,
                origin,
                principal,
                TransferKind::Purchase
            ),
            principal
        );
    }
    let shelf_sales = settle_quote_fills(world, order, quote, payer, good, turn);
    if foreign {
        world
            .journal
            .link_quoted_purchase(quote.buyer_currency, quote.market_currency, first);
        assert_eq!(
            transfer(
                world,
                order.buyer,
                origin,
                quote.exchange_fee,
                TransferKind::FxFee
            ),
            quote.exchange_fee
        );
    }
    if let Some(mut budget) = supply_budget {
        budget.use_capacity((quote.buyer_currency, quote.market_currency), quote.gross);
        budget.put_back(world);
    }
    if !shelf_sales.is_empty() {
        let mut budget = exchange::ExchangeBudget::take(world);
        for sale in shelf_sales {
            agency::settle_sale(world, &ctx.services, &mut budget, sale);
        }
        budget.put_back(world);
    }
}

fn settle_quote_fills(
    world: &mut WorldState,
    order: MarketOrder,
    quote: &MarketOrderQuote,
    payer: Account,
    good: i32,
    turn: i32,
) -> Vec<ShelfSale> {
    let mut shelf_sales = Vec::new();
    for &lot in &quote.fills {
        let gross = i64::from(lot.units) * i64::from(quote.unit_price);
        let sale = GoodsRecord {
            seller: lot.owner,
            buyer: order.buyer,
            good,
            qty: i64::from(lot.units),
            value: gross,
            turn,
        };
        let payment = (payer, TransferKind::Purchase);
        let storage = settle_market_fill(world, order.cell, payment, sale, lot);
        if let Some(custody) = lot.agency {
            shelf_sales.push(ShelfSale {
                custody,
                units: lot.units,
                currency: quote.market_currency,
                gross,
                storage,
            });
        }
    }
    shelf_sales
}

/// Allocate a funded purchase once. Only units offered by a named seller can fill.
pub(crate) fn take_purchase(
    markets: &mut MarketStore,
    cell: usize,
    buyer: Account,
    units: i32,
) -> Vec<LotFill> {
    let lots = markets.quote_owned(cell, buyer, units);
    assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), units);
    assert!(markets.consume_owned(cell, &lots));
    lots
}

pub(crate) fn settle_funded_purchase(world: &mut WorldState, goods: GoodsRecord) {
    let paid = transfer(
        world,
        goods.buyer,
        goods.seller,
        goods.value,
        TransferKind::Purchase,
    );
    assert_eq!(paid, goods.value, "committed purchase exceeded its funding");
    record_goods(world, goods);
}

pub(crate) fn settle_market_purchase(
    world: &mut WorldState,
    cell: usize,
    goods: GoodsRecord,
    lot: LotFill,
) {
    settle_table_purchase(world, cell, TransferKind::Purchase, goods, lot);
}

/// A lot somebody rich bought for his table, booked as `kind`.
pub(crate) fn settle_table_purchase(
    world: &mut WorldState,
    cell: usize,
    kind: TransferKind,
    goods: GoodsRecord,
    lot: LotFill,
) {
    debug_assert!(
        lot.agency.is_none(),
        "agency fills require the shelf settlement"
    );
    settle_market_fill(world, cell, (goods.buyer, kind), goods, lot);
}

/// A lot of coin metal the mint bought, booked as `MetalPurchase` (Plan 4m P3, P3a).
pub(crate) fn settle_metal_purchase(
    world: &mut WorldState,
    cell: usize,
    goods: GoodsRecord,
    lot: LotFill,
) {
    let payment = (goods.buyer, TransferKind::MetalPurchase);
    settle_market_fill(world, cell, payment, goods, lot);
}

/// A lot of material for a work under way, booked as `SiteGoods` (building race, K-e).
pub(crate) fn settle_site_purchase(
    world: &mut WorldState,
    cell: usize,
    goods: GoodsRecord,
    lot: LotFill,
) {
    let payment = (goods.buyer, TransferKind::SiteGoods);
    settle_market_fill(world, cell, payment, goods, lot);
}

fn settle_market_fill(
    world: &mut WorldState,
    cell: usize,
    (payer, kind): (Account, TransferKind),
    goods: GoodsRecord,
    lot: LotFill,
) -> i64 {
    note_market_cost(world, cell, goods, lot.basis);
    let payment = GoodsRecord {
        buyer: payer,
        ..goods
    };
    let (net, storage) = cash_sale_as(kind, world, cell, payment, None, (lot.sequence, lot.agency));
    record_goods(world, goods);
    note_player_market_cost(world, goods, lot);
    if matches!(goods.seller, Account::Player(_)) {
        let market = world.get::<MarketStore>().market_for_cell(cell);
        world
            .journal
            .record_consignment_sale(market, goods, net, goods.value - net);
    }
    storage
}

fn note_player_market_cost(world: &mut WorldState, sale: GoodsRecord, lot: LotFill) {
    if matches!(sale.seller, Account::Player(_)) && sale.value > 0 {
        world
            .journal
            .note_player_sale_costs([(sale.qty, lot.sale_cost())]);
    }
}

fn note_market_cost(
    world: &mut WorldState,
    cell: usize,
    goods: GoodsRecord,
    basis: Option<InventoryBasis>,
) {
    if basis.is_none() {
        return;
    }
    let market = world.get::<MarketStore>().market_for_cell(cell);
    let purses = world.get::<PurseState>();
    let continent = purses.continent_of(purses.node_float[market as usize] as usize);
    note_inventory_sale_cost(world, goods, continent, basis);
}

pub(crate) fn note_inventory_sale_cost(
    world: &mut WorldState,
    sale: GoodsRecord,
    continent: i32,
    basis: Option<InventoryBasis>,
) {
    let groups = (
        owner_group(world, sale.seller),
        owner_group(world, sale.buyer),
    );
    let in_company_tax =
        |actor, group| quarterly_taxpayer(world, actor, sale.turn) == Some(Account::Group(group));
    if let Some((group, basis)) =
        inventory_sale_cost(sale.seller, sale.buyer, groups, basis, in_company_tax)
    {
        world
            .journal
            .note_external_inventory(group, continent, Some(basis));
    }
}

pub(crate) fn inventory_sale_cost(
    seller: Account,
    buyer: Account,
    (seller_group, buyer_group): (Option<i32>, Option<i32>),
    basis: Option<InventoryBasis>,
    in_company_tax: impl Fn(Account, i32) -> bool,
) -> Option<(i32, InventoryBasis)> {
    let group = seller_group?;
    let basis = basis?;
    if buyer_group != Some(group) {
        Some((group, basis))
    } else if in_company_tax(seller, group) && !in_company_tax(buyer, group) {
        // Preserve the tax deduction while the legal group's financial books stay consolidated.
        Some((
            group,
            InventoryBasis::tax_only(group, basis.tax_cost_raw(group)),
        ))
    } else {
        None
    }
}

pub(crate) fn acquisition_basis(
    world: &WorldState,
    sale: GoodsRecord,
    source: Option<InventoryBasis>,
) -> Option<InventoryBasis> {
    let basis = financial_acquisition_basis(world, sale, source);
    let seller = quarterly_taxpayer(world, sale.seller, sale.turn);
    let buyer = quarterly_taxpayer(world, sale.buyer, sale.turn);
    adjust_acquisition_tax_basis(basis, sale.value, seller, buyer)
}

pub(crate) fn adjust_acquisition_tax_basis(
    basis: Option<InventoryBasis>,
    purchase: i64,
    seller: Option<Account>,
    buyer: Option<Account>,
) -> Option<InventoryBasis> {
    if buyer == seller {
        return basis;
    }
    match buyer {
        Some(Account::Group(group)) => {
            let basis = basis.unwrap_or(InventoryBasis {
                book: purchase,
                group: None,
                tax: None,
            });
            Some(basis.with_tax(group, TaxAmount::from_coins(purchase).raw()))
        }
        _ => basis
            .filter(|basis| basis.book_cost().is_some())
            .map(|basis| InventoryBasis { tax: None, ..basis }),
    }
}

fn financial_acquisition_basis(
    world: &WorldState,
    sale: GoodsRecord,
    source: Option<InventoryBasis>,
) -> Option<InventoryBasis> {
    let group = owner_group(world, sale.seller)
        .filter(|&group| Some(group) == owner_group(world, sale.buyer));
    let (carried, tax) = if let Some(group) = group {
        let source = source?;
        let Some(book) = source.book_cost() else {
            return Some(source);
        };
        let cost = source
            .group
            .filter(|&(id, _)| id == group)
            .map_or(book, |(_, cost)| cost);
        (
            Some((group, cost)),
            source.carried_tax(group, cost, cost, 0),
        )
    } else {
        (None, None)
    };
    Some(InventoryBasis {
        book: sale.value,
        group: carried,
        tax,
    })
}

/// Transfer a paid lot to the buyer's shelf and record the seller's disposal at its old cost.
pub(crate) fn record_shelf_sale(
    world: &mut WorldState,
    source: usize,
    destination: usize,
    sale: GoodsRecord,
    lot: LotFill,
) {
    let acquired = acquisition_basis(world, sale, lot.basis);
    shelf_intake(world, destination, sale.buyer, sale.qty as i32, acquired);
    let markets = world.get_mut::<MarketStore>();
    markets.seal_last(destination, lot.mark);
    note_market_cost(world, source, sale, lot.basis);
    record_goods(world, sale);
    note_player_market_cost(world, sale, lot);
}

/// The physical side of a contract transfer: the buyer's units reach its shelf.
pub(crate) fn shelf_intake(
    world: &mut WorldState,
    cell: usize,
    owner: Account,
    units: i32,
    basis: Option<InventoryBasis>,
) {
    let market = world.get_mut::<MarketStore>();
    match basis {
        Some(cost) => assert!(market.consign_owned_with_basis(cell, owner, units, cost)),
        None => assert!(market.consign_owned(cell, owner, units)),
    }
}

/// Largest whole quantity whose rounded cash legs fit in the paying accounts.
pub(crate) fn funded_units(max: i64, mut affordable: impl FnMut(i64) -> bool) -> i64 {
    if max <= 0 {
        return 0;
    }
    if affordable(max) {
        return max;
    }
    let mut low = 0;
    let mut high = max - 1;
    while low < high {
        let mid = high - (high - low) / 2;
        if affordable(mid) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_company_tax_preserves_only_known_inventory_book_cost() {
        let group = 2;
        let seller = Some(Account::Group(group));
        let tax_cost = TaxAmount::from_coins(30).raw();
        let tax_only = InventoryBasis::tax_only(group, tax_cost);
        assert_eq!(
            adjust_acquisition_tax_basis(Some(tax_only), 80, seller, None),
            None
        );

        let known = InventoryBasis {
            book: 50,
            group: Some((group, 45)),
            tax: None,
        };
        assert_eq!(
            adjust_acquisition_tax_basis(Some(known.with_tax(group, tax_cost)), 80, seller, None),
            Some(known)
        );
    }
}
