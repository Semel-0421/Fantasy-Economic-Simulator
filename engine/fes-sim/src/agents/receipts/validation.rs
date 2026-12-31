//! Load checks of the input window (V44 Plan A): `step`, `CancelPurchase` and `views::trade_board`
//! trust open purchases and receipt tags, so a save that breaks them is refused here.
use super::{Escrow, ReceiptBook, ReceiptStatus, ReceiptTag, Side, TradeReceipt};
use crate::agents::cargo::{warehouse_holder, CargoTable, PLAYER_CART};
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::private_banks::deposits::{custody_accounts, player_deposit_in};
use crate::agents::BillRoom;
use crate::context::SimContext;
use crate::economy::markets::{admits_fill, lot_owner_currency, HeldLien, LotFill};
use crate::economy::settlement::market_operator;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::stats::Account;
use crate::turn_opening::{window_closed, window_open};
use crate::world::{node_currency, NodeBanks, NodeTable};
use std::collections::{BTreeMap, BTreeSet};

/// Refuses a save whose open purchases could not settle or be cancelled, or whose receipt tags
/// name no purchase of this input window.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let book = ctx.world.try_get::<ReceiptBook>();
    let refuse = |text: &str| Err(SimError::Invalid(text.into()));
    let Some(visits) = crate::commands::walk::visited_markets(ctx) else {
        return refuse("Invalid walk in the open week.");
    };
    let mut stops = BTreeMap::new();
    if let Some(book) = book {
        let paired = |r: &TradeReceipt| r.escrow.is_some() == (r.status == ReceiptStatus::Open);
        let mut open = book.all().filter(|r| r.status == ReceiptStatus::Open);
        if !book.all().all(paired) || !open.all(|r| can_settle(ctx, r)) {
            return refuse("Invalid purchase escrow.");
        }
        // Each purchase and every later transfer must fit the order of actual market stops.
        let mut remaining = visits.as_slice();
        for receipt in book.open() {
            let Some(at) = remaining.iter().position(|&node| node == receipt.market) else {
                return refuse("Invalid purchase escrow.");
            };
            remaining = &remaining[at..];
            stops.insert(receipt.id.0, remaining);
        }
        if funds_cover(ctx, book).is_none() {
            return refuse("Invalid purchase escrow: the funds do not cover it.");
        }
        let bought: Vec<(usize, LotFill)> = book
            .open()
            .flat_map(|r| &r.fills)
            .filter_map(|fill| Some((fill.cell, fill.source?)))
            .collect();
        let liens: Vec<_> = book.held_liens().collect();
        if !bought
            .iter()
            .all(|(cell, lot)| admits_fill(ctx, *cell, lot))
        {
            return refuse("Invalid sovereign lot of an open purchase.");
        }
        if !ctx.world.get::<MarketStore>().can_restore(&bought, &liens) {
            return refuse("Invalid lots of an open purchase.");
        }
        // `bought_in` reads the book from its end.
        let turns = book.all().map(|r| r.turn).chain([ctx.turn()]);
        if !turns.is_sorted() {
            return refuse("Invalid trade receipt turn.");
        }
    }
    if tags_match(ctx, book, &stops).is_none() {
        return refuse("Invalid receipt tag.");
    }
    Ok(())
}

/// The receipt, its order and its quote describe one local purchase of this input window.
fn can_settle(ctx: &SimContext, receipt: &TradeReceipt) -> bool {
    let Some(escrow) = &receipt.escrow else {
        return false;
    };
    let Escrow {
        order,
        quote,
        coins,
        deposit,
        liens,
    } = escrow;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let currency = quote.market_currency;
    let local = |owner| lot_owner_currency(&ctx.world, nodes, owner) == Some(currency);
    let sold = |lot: &LotFill| {
        let cost_currency = lot
            .basis_currency
            .is_none_or(|of| lot.basis.is_some() && (0..nodes.continent_count()).contains(&of));
        lot.owner != order.buyer && local(lot.owner) && lot.intake_price >= 0 && cost_currency
    };
    let units: i64 = quote.fills.iter().map(|f| i64::from(f.units)).sum();
    let branch = |account| {
        let seats = ctx.services.get::<NodeBanks>();
        custody_accounts(&ctx.world, nodes, seats, receipt.market).contains(&account)
    };
    window_open(ctx)
        && receipt.side == Side::Buy
        && receipt.turn == ctx.turn()
        && order.cell < markets.cell_count()
        && markets.market_for_cell(order.cell) == receipt.market
        && markets.cell_good[order.cell] == receipt.good
        && same_fills(receipt, escrow)
        && currency == node_currency(nodes, receipt.market)
        && order.buyer == Account::Player(currency)
        && quote.buyer_currency == currency
        && local(order.buyer)
        && coins.iter().all(|&(of, _)| of == currency)
        && deposit.is_none_or(|(account, _)| branch(account))
        && quote.fills.iter().all(sold)
        && liens_fit(ctx, escrow, liens)
        && quote.unit_price > 0
        && units.checked_mul(i64::from(quote.unit_price)) == Some(quote.gross)
        && quote.gross == quote.buyer_debit
        && escrow.parked() == Some(quote.buyer_debit)
}

/// Each lien is on units this purchase took, and its bill is still pledged in the cell or closed.
fn liens_fit(ctx: &SimContext, escrow: &Escrow, liens: &[HeldLien]) -> bool {
    let markets = ctx.world.get::<MarketStore>();
    let bills = ctx.world.try_get::<BillRoom>();
    let known = |lien: &HeldLien| {
        bills.is_some_and(|room| room.was_issued(lien.bill))
            && markets
                .pledge_cell(lien.bill)
                .is_none_or(|cell| cell == escrow.order.cell)
    };
    let mut taken = BTreeMap::<u64, i64>::new();
    for lien in liens {
        *taken.entry(lien.sequence).or_default() += i64::from(lien.units);
    }
    let fills = &escrow.quote.fills;
    let within = |(&sequence, &units): (&u64, &i64)| {
        let fill = fills.iter().find(|fill| fill.sequence == sequence);
        fill.is_some_and(|fill| units <= i64::from(fill.units))
    };
    liens.iter().all(known) && taken.iter().all(within)
}

/// `CancelPurchase` puts back the receipt's fills, `settle` pays for the quote's.
fn same_fills(receipt: &TradeReceipt, Escrow { order, quote, .. }: &Escrow) -> bool {
    let same = |(fill, lot): (&super::ReceiptFill, &LotFill)| {
        fill.source == Some(*lot)
            && fill.units == lot.units
            && (fill.cell, fill.unit_price) == (order.cell, quote.unit_price)
            && fill.currency == quote.market_currency
    };
    receipt.fills.len() == quote.fills.len() && receipt.fills.iter().zip(&quote.fills).all(same)
}

/// `None` unless each bank can pay out what the open purchases reserved there, the purse owes
/// nothing, and the purse, every payee and who stands behind a payee's bill have room for all of
/// them together.
fn funds_cover(ctx: &SimContext, book: &ReceiptBook) -> Option<()> {
    let world = &ctx.world;
    let mut total = 0i64;
    let mut reserved = BTreeMap::<Account, i64>::new();
    for escrow in book.open().filter_map(|r| r.escrow.as_ref()) {
        total = total.checked_add(escrow.quote.gross)?;
        if let Some((account, amount)) = escrow.deposit {
            let sum = reserved.entry(account).or_default();
            *sum = sum.checked_add(amount)?;
        }
    }
    // `can_settle` found each account's branch.
    let covered =
        |(&account, &amount): (&Account, &i64)| amount <= player_deposit_in(world, account);
    reserved.iter().all(covered).then_some(())?;
    let markets = world.get::<MarketStore>();
    let secured = world.try_get::<BillRoom>().map(|room| &room.secured);
    let named: BTreeSet<u64> = book.held_liens().map(|lien| lien.bill).collect();
    let bills = || {
        let bills = secured.into_iter().flatten();
        bills.filter(|bill| named.contains(&bill.id))
    };
    // A bill paid in full frees its face from the guarantor's reserve.
    for bill in bills().filter(|bill| bill.guarantor >= 0) {
        total = total.checked_add(bill.face)?;
    }
    let guarantor = |bill: &SecuredBill| (bill.guarantor >= 0).then_some(bill.guarantor);
    let holders = bills().flat_map(|bill| [Some(bill.lender), guarantor(bill).map(Account::Group)]);
    for account in holders.flatten() {
        account.spendable(world)?.checked_add(total)?;
    }
    for receipt in book.open() {
        let buyer = receipt.escrow.as_ref()?.order.buyer;
        (buyer.spendable(world)? >= 0).then_some(())?;
        let sellers = receipt.fills.iter().filter_map(|fill| fill.source);
        let payees = sellers.flat_map(|lot| [Some(lot.owner), lot.agency.map(|a| a.custodian)]);
        let others = [Some(buyer), market_operator(world, markets, receipt.market)];
        for account in payees.chain(others).flatten() {
            let held = account.canonical(world).spendable(world)?;
            held.checked_add(total)?;
        }
    }
    Some(())
}

/// `None` unless every tag names a purchase of this turn on the player's own units of its good.
/// While the window is open, all units of every open purchase are still in the player's hands;
/// a turn that stopped behind its closed window may have used some. Before the opening there are
/// no tags.
fn tags_match(
    ctx: &SimContext,
    book: Option<&ReceiptBook>,
    stops: &BTreeMap<u64, &[i32]>,
) -> Option<()> {
    let world = &ctx.world;
    let open = window_open(ctx);
    let expected = if open {
        Some(ReceiptStatus::Open)
    } else {
        window_closed(ctx).then_some(ReceiptStatus::Closed)
    };
    let named = |tag: ReceiptTag, good: i32| {
        book?.get(tag.0).filter(|r| {
            Some(r.status) == expected
                && r.side == Side::Buy
                && r.turn == ctx.turn()
                && r.good == good
        })
    };
    let mut held = BTreeMap::<u64, i64>::new();
    let mut count = |tag: ReceiptTag, units| *held.entry(tag.0 .0).or_default() += i64::from(units);
    if let Some(cargo) = world.try_get::<CargoTable>() {
        for (holder, good, lot, tag) in cargo.tagged_lots() {
            let receipt = named(tag, good)?;
            if open {
                (lot.title.is_none() && players_store(ctx, holder, stops.get(&receipt.id.0)?))
                    .then_some(())?;
            }
            count(tag, lot.units);
        }
    }
    let markets = world.get::<MarketStore>();
    for (cell, lot, tag) in markets.tagged_lots() {
        let receipt = named(tag, markets.cell_good[cell])?;
        if open {
            let market = markets.market_for_cell(cell);
            let currency = node_currency(ctx.services.get::<NodeTable>(), market);
            (lot.agency.is_none()
                && lot.owner == Account::Player(currency)
                && stops.get(&receipt.id.0)?.contains(&market))
            .then_some(())?;
        }
        count(tag, lot.units);
    }
    let whole = |r: &TradeReceipt| held.get(&r.id.0).copied() == Some(i64::from(r.filled));
    book.is_none_or(|book| book.open().all(whole)).then_some(())
}

/// The cart or a player warehouse visited since the purchase.
fn players_store(ctx: &SimContext, holder: i32, stops: &[i32]) -> bool {
    let facilities = ctx.world.get::<FacilityTable>();
    let facility = holder.wrapping_sub(warehouse_holder(0)) as usize;
    holder == PLAYER_CART
        || facilities.owner.get(facility) == Some(&OWNER_PLAYER)
            && stops.contains(&facilities.node[facility])
}
