//! The public receipt view: the player's own amounts only, no counterparty account or seller net.
use crate::agents::receipts::{Escrow, ReceiptBook, ReceiptId, ReceiptStatus, SettlementLeg, Side};
use crate::simulation::Simulation;
use crate::stats::{Account, TransferKind};
use crate::world::NodeTable;
use std::collections::BTreeMap;

/// `status: Open` means the counterparty settlement is still pending.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ReceiptView {
    pub id: ReceiptId,
    pub turn: i32,
    pub market_key: String,
    pub good: i32,
    pub side: Side,
    pub requested: i32,
    pub filled: i32,
    /// (units, unit price, currency) per fill.
    pub fills: Vec<(i32, i32, i32)>,
    pub gross: i64,
    /// Fees the player paid on a purchase beyond the goods' price.
    pub buyer_costs: i64,
    /// Charges the player paid as seller (commission, storage and other fees).
    pub seller_charges: i64,
    pub tax: i64,
    /// The player's cash result: received minus paid, deposit draws excluded.
    pub net: i64,
    /// The player's cash change per currency.
    pub wallet: Vec<(i32, i64)>,
    /// Drawn from the player's deposit to pay.
    pub deposit: i64,
    /// Book cost of bought goods and its currency.
    pub basis: Option<(i64, i32)>,
    pub status: ReceiptStatus,
}

/// The player's own postings an open purchase will make: the deposit drawn, the price paid.
fn pending_legs(escrow: &Escrow) -> Vec<SettlementLeg> {
    let quote = &escrow.quote;
    let leg = |from, to, amount, kind| SettlementLeg {
        from,
        to,
        amount,
        currency: quote.market_currency,
        kind,
    };
    let buyer = escrow.order.buyer;
    let draw = escrow
        .deposit
        .map(|(custody, amount)| leg(custody, buyer, amount, TransferKind::Withdraw));
    let sellers = quote.fills.iter().map(|lot| {
        let price = i64::from(lot.units) * i64::from(quote.unit_price);
        leg(buyer, lot.owner, price, TransferKind::Purchase)
    });
    draw.into_iter().chain(sellers).collect()
}

pub fn receipt(sim: &Simulation, id: ReceiptId) -> Option<ReceiptView> {
    let ctx = sim.context();
    let r = ctx.world.get::<ReceiptBook>().get(id)?;
    let is_player = |a: Account| matches!(a, Account::Player(_));
    let (mut paid, mut received, mut deposit, mut tax, mut costs) = (0i64, 0i64, 0i64, 0i64, 0i64);
    let mut wallet = BTreeMap::<i32, i64>::new();
    let pending = r.escrow.as_ref().map(pending_legs);
    for leg in pending.as_ref().unwrap_or(&r.legs) {
        if is_player(leg.to) {
            *wallet.entry(leg.currency).or_default() += leg.amount;
            if leg.kind == TransferKind::Withdraw {
                deposit += leg.amount;
            } else {
                received += leg.amount;
            }
        }
        if is_player(leg.from) {
            *wallet.entry(leg.currency).or_default() -= leg.amount;
            paid += leg.amount;
            match leg.kind {
                TransferKind::Tax => tax += leg.amount,
                TransferKind::Purchase if r.side == Side::Buy => {}
                _ => costs += leg.amount,
            }
        }
    }
    let gross = r
        .fills
        .iter()
        .map(|f| i64::from(f.units) * i64::from(f.unit_price))
        .sum();
    let (buyer_costs, seller_charges) = match r.side {
        Side::Buy => (costs, 0),
        Side::Sell => (0, costs),
    };
    let net = received - paid;
    let basis = (r.side == Side::Buy && paid > 0)
        .then(|| r.fills.first().map(|f| (paid - received, f.currency)))
        .flatten();
    Some(ReceiptView {
        id: r.id,
        turn: r.turn,
        market_key: ctx.services.get::<NodeTable>().key_of(r.market).to_string(),
        good: r.good,
        side: r.side,
        requested: r.requested,
        filled: r.filled,
        fills: r
            .fills
            .iter()
            .map(|f| (f.units, f.unit_price, f.currency))
            .collect(),
        gross,
        buyer_costs,
        seller_charges,
        tax,
        net,
        wallet: wallet.into_iter().filter(|&(_, v)| v != 0).collect(),
        deposit,
        basis,
        status: r.status,
    })
}
