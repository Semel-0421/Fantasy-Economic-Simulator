//! Player trade receipts (V44 Plan A, Task 2), saved as `agents.receipts`.
//!
//! Every player purchase or sale writes one `TradeReceipt`: its fills and the journal postings
//! (legs) made while it settled. Ids are monotonic per save slot; previews never issue one.
use crate::commands::RejectReason;
use crate::context::SimContext;
use crate::economy::markets::{HeldLien, LotFill, LotMark};
use crate::economy::{MarketOrder, MarketOrderQuote};
use crate::event_record::SimEventRecord;
use crate::stats::{Account, TransferKind};
use crate::world::{Component, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

mod codec;

impl ReceiptBook {
    /// Closed receipts refer to their original trade forever. Only an open purchase may be undone.
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        use super::facilities::rows::{mark, mark_account};
        let Self {
            next: _,
            receipts: _,
            requests: _,
        } = self;
        let lots = self.open().flat_map(|receipt| {
            let fills = receipt.fills.iter().filter_map(|fill| fill.source);
            let orders = receipt
                .escrow
                .iter()
                .flat_map(|e| e.quote.fills.iter().copied());
            fills.chain(orders)
        });
        for lot in lots {
            mark_account(used, lot.owner);
            if let Some(agency) = lot.agency {
                mark_account(used, agency.custodian);
            }
            if let Some(seal) = lot.mark {
                mark(used, seal.maker);
            }
        }
    }
}

#[cfg(test)]
mod lien_tests;
mod requests;
mod validation;
#[cfg(test)]
mod validation_tests;
mod window;
#[cfg(test)]
mod window_tests;
pub(crate) use validation::validate;
pub(crate) use window::{cancel_receipt, escrowed_coins, park, reserved_deposit, settle_open};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ReceiptId(pub u64);

/// The open-window purchase a lot came from, and the lot's number within that receipt.
pub type ReceiptTag = (ReceiptId, u16);

/// Writes a lot's tag if the section's format has one (`saved`).
pub(crate) fn write_tag(saved: bool, tag: Option<ReceiptTag>, w: &mut DotNetWriter<Vec<u8>>) {
    if !saved {
        return;
    }
    w.write_bool(tag.is_some()).unwrap();
    if let Some((id, lot)) = tag {
        w.write_u64(id.0).unwrap();
        w.write_i32(i32::from(lot)).unwrap();
    }
}

pub(crate) fn read_tag(r: &mut DotNetReader) -> Result<Option<ReceiptTag>, IoError> {
    if !r.read_bool()? {
        return Ok(None);
    }
    let id = ReceiptId(r.read_u64()?);
    let lot = u16::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
    Ok(Some((id, lot)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Side {
    Buy,
    Sell,
}

/// `Open`: the counterparty settlement is still pending (immediate purchases).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ReceiptStatus {
    Open,
    Cancelled,
    Closed,
}

/// One journal posting made while the receipt settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettlementLeg {
    pub from: Account,
    pub to: Account,
    pub amount: i64,
    pub currency: i32,
    pub kind: TransferKind,
}

/// `source` is the market lot taken on a buy; a sale takes cart lots and has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReceiptFill {
    pub source: Option<LotFill>,
    pub cell: usize,
    pub units: i32,
    pub unit_price: i32,
    pub currency: i32,
}

/// The player's parked funds of an immediate purchase until the window closes. The deposit part
/// (the custody account that holds it, amount) is reserved, not drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Escrow {
    pub order: MarketOrder,
    pub quote: MarketOrderQuote,
    pub coins: Vec<(i32, i64)>,
    pub deposit: Option<(Account, i64)>,
    /// The bills' claims on the pledged units it took.
    pub liens: Vec<HeldLien>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeReceipt {
    pub id: ReceiptId,
    pub request: Option<u64>,
    pub turn: i32,
    pub market: i32,
    pub good: i32,
    pub side: Side,
    pub requested: i32,
    pub filled: i32,
    pub fills: Vec<ReceiptFill>,
    pub legs: Vec<SettlementLeg>,
    pub escrow: Option<Escrow>,
    pub status: ReceiptStatus,
}

/// A request's stored outcome. `events` is `None` once expired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestRecord {
    pub payload: Vec<u8>,
    pub turn: i32,
    pub result: Result<Option<ReceiptId>, RejectReason>,
    pub events: Option<Vec<SimEventRecord>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReceiptBook {
    next: u64,
    receipts: BTreeMap<u64, TradeReceipt>,
    requests: BTreeMap<u64, RequestRecord>,
}

#[cfg(feature = "probe")]
impl ReceiptBook {
    pub(crate) fn census(&self, census: &mut crate::probe::census::Census) {
        census.count("receipts.receipts", self.receipts.len());
        census.count("receipts.requests", self.requests.len());
    }
}

impl ReceiptBook {
    pub fn get(&self, id: ReceiptId) -> Option<&TradeReceipt> {
        self.receipts.get(&id.0)
    }

    /// Only purchases of the last receipt's turn can be open: `step` closes them all, and the
    /// receipts, which are kept for good, follow the turns (`validate`).
    pub fn open(&self) -> impl Iterator<Item = &TradeReceipt> {
        let last = self.receipts.last_key_value().map(|(_, r)| r.turn);
        let latest = self.receipts.iter().rev();
        let first = latest
            .take_while(|(_, r)| Some(r.turn) == last)
            .last()
            .map_or(self.next, |(&id, _)| id);
        let window = self.receipts.range(first..).map(|(_, r)| r);
        window.filter(|r| r.status == ReceiptStatus::Open)
    }

    /// The liens on the pledged units open purchases took.
    pub(crate) fn held_liens(&self) -> impl Iterator<Item = HeldLien> + '_ {
        let escrows = self.open().filter_map(|receipt| receipt.escrow.as_ref());
        escrows.flat_map(|escrow| escrow.liens.iter().copied())
    }

    /// Every seal on goods that an open purchase may still give back, with the good.
    pub(crate) fn seals(&self) -> impl Iterator<Item = (i32, LotMark)> + '_ {
        self.open().flat_map(|receipt| {
            let sources = receipt.fills.iter().filter_map(|fill| fill.source);
            let quoted = receipt.escrow.iter().flat_map(|own| &own.quote.fills);
            let marks = sources.chain(quoted.copied()).filter_map(|lot| lot.mark);
            marks.map(|mark| (receipt.good, mark))
        })
    }

    pub fn all(&self) -> impl Iterator<Item = &TradeReceipt> {
        self.receipts.values()
    }

    /// Whether a purchase was made in `turn`: only then can a lot carry a receipt tag.
    pub(crate) fn bought_in(&self, turn: i32) -> bool {
        self.receipts
            .values()
            .rev()
            .take_while(|r| r.turn == turn)
            .any(|r| r.side == Side::Buy)
    }

    pub(crate) fn issue(&mut self) -> ReceiptId {
        let id = ReceiptId(self.next);
        self.next = self.next.checked_add(1).expect("receipt id overflow");
        id
    }

    pub(crate) fn insert(&mut self, receipt: TradeReceipt) {
        assert!(receipt.id.0 < self.next, "receipt id was not issued");
        assert!(self.receipts.insert(receipt.id.0, receipt).is_none());
    }

    /// Replaces a stored receipt, for save-format tests.
    #[cfg(any(test, feature = "testing"))]
    pub fn replace_for_tests(&mut self, receipt: TradeReceipt) {
        assert!(receipt.id.0 < self.next);
        self.receipts.insert(receipt.id.0, receipt);
    }

    /// The id the next receipt will get.
    pub(crate) fn next_id(&self) -> u64 {
        self.next
    }

    /// Ties a receipt to the request that made it.
    pub(crate) fn set_request(&mut self, id: ReceiptId, request: u64) {
        if let Some(receipt) = self.receipts.get_mut(&id.0) {
            receipt.request = Some(request);
        }
    }

    pub(crate) fn request(&self, id: u64) -> Option<&RequestRecord> {
        self.requests.get(&id)
    }

    pub(crate) fn record_request(&mut self, id: u64, record: RequestRecord) {
        self.requests.insert(id, record);
    }

    /// Open → Closed; drops the events of requests made before `turn`. `settle_open` runs first.
    pub(crate) fn close_window(&mut self, turn: i32) {
        for receipt in self.receipts.values_mut() {
            if receipt.status == ReceiptStatus::Open {
                debug_assert!(receipt.escrow.is_none(), "parked funds are paid first");
                receipt.status = ReceiptStatus::Closed;
            }
        }
        for record in self.requests.values_mut() {
            if record.turn < turn {
                record.events = None;
            }
        }
    }
}

impl Component for ReceiptBook {
    fn key(&self) -> &'static str {
        "agents.receipts"
    }

    fn version(&self) -> i32 {
        4
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        codec::write_book(self, w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        *self = codec::read_book(r, version)?;
        Ok(())
    }
}

/// Collects the journal postings of one settling trade: every transfer, buffered or not, pushes
/// exactly one journal record, so the records appended since `start` are the trade's legs.
pub(crate) struct ReceiptRecorder {
    first: usize,
}

impl ReceiptRecorder {
    pub(crate) fn start(ctx: &SimContext) -> Self {
        Self {
            first: ctx.world.journal.records().len(),
        }
    }

    pub(crate) fn legs(self, ctx: &SimContext, fallback_currency: i32) -> Vec<SettlementLeg> {
        let nodes = ctx.services.get::<NodeTable>();
        ctx.world.journal.records()[self.first..]
            .iter()
            // A same-owner move (an opening refund between restricted and spendable cash) is no leg.
            .filter(|r| r.payer != r.payee)
            .map(|r| SettlementLeg {
                from: r.payer,
                to: r.payee,
                amount: r.amount,
                currency: leg_currency(ctx, nodes, r.payer, r.payee).unwrap_or(fallback_currency),
                kind: r.kind,
            })
            .collect()
    }
}

fn leg_currency(ctx: &SimContext, nodes: &NodeTable, from: Account, to: Account) -> Option<i32> {
    let own = |a: Account| match a {
        Account::Player(c) | Account::InternationalReserve(c) => Some(c),
        _ => crate::agents::intermediation::tax_books::account_currency(&ctx.world, nodes, a),
    };
    own(from).or_else(|| own(to))
}

/// Issues an id and stores the receipt; returns its id.
pub(crate) fn record_receipt(ctx: &mut SimContext, mut receipt: TradeReceipt) -> ReceiptId {
    let book = ctx.world.get_mut::<ReceiptBook>();
    receipt.id = book.issue();
    let id = receipt.id;
    book.insert(receipt);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_refund_is_no_leg() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let recorder = ReceiptRecorder::start(ctx);
        let buyer = Account::Player(0);
        crate::stats::refund_opening_buyer_cash(&mut ctx.world, buyer, 5);
        crate::stats::transfer(
            &mut ctx.world,
            buyer,
            Account::BankReserve(0),
            3,
            TransferKind::Purchase,
        );
        let legs = recorder.legs(ctx, 0);
        assert_eq!(legs.len(), 1);
        assert_eq!((legs[0].from, legs[0].to), (buyer, Account::BankReserve(0)));
    }
}
