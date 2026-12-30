//! Save format of `agents.receipts`, version 4. Version 2 has no liens: a pledged unit was not for
//! sale; 4 adds the seal of a lot.
use super::{
    Escrow, ReceiptBook, ReceiptFill, ReceiptId, ReceiptStatus, SettlementLeg, Side, TradeReceipt,
};
use crate::economy::markets::{HeldLien, InventoryBasis, LotFill, LotMark, ShelfCustody};
use crate::economy::{MarketOrder, MarketOrderQuote};
use crate::stats::{read_account_code, read_kind_code, write_account_code, write_kind_code};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

type W = DotNetWriter<Vec<u8>>;

fn bad<T>() -> Result<T, IoError> {
    Err(IoError::InvalidLength)
}

fn write_len(w: &mut W, n: usize) {
    w.write_u32(u32::try_from(n).expect("receipt count fits u32"))
        .unwrap();
}

/// Each element takes at least one byte, so a count above the remaining bytes is corrupt.
fn read_len(r: &mut DotNetReader) -> Result<usize, IoError> {
    let n = r.read_u32()? as usize;
    if n > r.remaining() {
        return bad();
    }
    Ok(n)
}

fn write_cell(w: &mut W, cell: usize) {
    w.write_u32(u32::try_from(cell).expect("cell fits u32"))
        .unwrap();
}

fn write_opt_i32(w: &mut W, v: Option<i32>) {
    w.write_bool(v.is_some()).unwrap();
    if let Some(v) = v {
        w.write_i32(v).unwrap();
    }
}

fn read_opt_i32(r: &mut DotNetReader) -> Result<Option<i32>, IoError> {
    Ok(if r.read_bool()? {
        Some(r.read_i32()?)
    } else {
        None
    })
}

fn write_lot(w: &mut W, f: &LotFill) {
    w.write_u64(f.sequence).unwrap();
    write_account_code(f.owner, w);
    w.write_i32(f.units).unwrap();
    w.write_i32(f.intake_price).unwrap();
    InventoryBasis::write(f.basis, w);
    write_opt_i32(w, f.basis_currency);
    w.write_bool(f.agency.is_some()).unwrap();
    if let Some(a) = f.agency {
        w.write_i32(a.contract).unwrap();
        write_account_code(a.custodian, w);
    }
    LotMark::write_alone(f.mark, w);
}

fn read_lot(r: &mut DotNetReader, version: i32) -> Result<LotFill, IoError> {
    let sequence = r.read_u64()?;
    let owner = read_account_code(r)?;
    let units = r.read_i32()?;
    let intake_price = r.read_i32()?;
    let basis = InventoryBasis::read(r)?;
    let basis_currency = read_opt_i32(r)?;
    let agency = if r.read_bool()? {
        Some(ShelfCustody {
            contract: r.read_i32()?,
            custodian: read_account_code(r)?,
        })
    } else {
        None
    };
    let mark = if version >= 4 {
        LotMark::read_alone(r)?
    } else {
        None
    };
    if units <= 0 {
        return bad();
    }
    Ok(LotFill {
        sequence,
        owner,
        units,
        intake_price,
        basis,
        basis_currency,
        agency,
        on_order: false,
        mark,
    })
}

fn write_lots(w: &mut W, lots: &[LotFill]) {
    write_len(w, lots.len());
    lots.iter().for_each(|f| write_lot(w, f));
}

fn read_lots(r: &mut DotNetReader, version: i32) -> Result<Vec<LotFill>, IoError> {
    (0..read_len(r)?).map(|_| read_lot(r, version)).collect()
}

fn write_fill(w: &mut W, f: &ReceiptFill) {
    w.write_bool(f.source.is_some()).unwrap();
    if let Some(source) = &f.source {
        write_lot(w, source);
    }
    write_cell(w, f.cell);
    w.write_i32(f.units).unwrap();
    w.write_i32(f.unit_price).unwrap();
    w.write_i32(f.currency).unwrap();
}

fn read_fill(r: &mut DotNetReader, version: i32) -> Result<ReceiptFill, IoError> {
    let source = if r.read_bool()? {
        Some(read_lot(r, version)?)
    } else {
        None
    };
    let fill = ReceiptFill {
        source,
        cell: r.read_u32()? as usize,
        units: r.read_i32()?,
        unit_price: r.read_i32()?,
        currency: r.read_i32()?,
    };
    if fill.units <= 0 || fill.unit_price < 0 {
        return bad();
    }
    Ok(fill)
}

fn write_leg(w: &mut W, l: &SettlementLeg) {
    write_account_code(l.from, w);
    write_account_code(l.to, w);
    w.write_i64(l.amount).unwrap();
    w.write_i32(l.currency).unwrap();
    write_kind_code(l.kind, w);
}

fn read_leg(r: &mut DotNetReader) -> Result<SettlementLeg, IoError> {
    let leg = SettlementLeg {
        from: read_account_code(r)?,
        to: read_account_code(r)?,
        amount: r.read_i64()?,
        currency: r.read_i32()?,
        kind: read_kind_code(r)?,
    };
    if leg.amount <= 0 || leg.from == leg.to {
        return bad();
    }
    Ok(leg)
}

fn write_order(w: &mut W, o: &MarketOrder) {
    write_account_code(o.buyer, w);
    write_cell(w, o.cell);
    w.write_i32(o.units).unwrap();
    w.write_i32(o.limit).unwrap();
}

fn read_order(r: &mut DotNetReader) -> Result<MarketOrder, IoError> {
    Ok(MarketOrder {
        buyer: read_account_code(r)?,
        cell: r.read_u32()? as usize,
        units: r.read_i32()?,
        limit: r.read_i32()?,
    })
}

fn write_quote(w: &mut W, q: &MarketOrderQuote) {
    write_lots(w, &q.fills);
    for v in [q.unfilled, q.unit_price] {
        w.write_i32(v).unwrap();
    }
    for v in [q.gross, q.commission, q.storage] {
        w.write_i64(v).unwrap();
    }
    for v in [q.buyer_currency, q.market_currency] {
        w.write_i32(v).unwrap();
    }
    for v in [q.buyer_debit, q.exchange_fee] {
        w.write_i64(v).unwrap();
    }
}

fn read_quote(r: &mut DotNetReader, version: i32) -> Result<MarketOrderQuote, IoError> {
    Ok(MarketOrderQuote {
        fills: read_lots(r, version)?,
        unfilled: r.read_i32()?,
        unit_price: r.read_i32()?,
        gross: r.read_i64()?,
        commission: r.read_i64()?,
        storage: r.read_i64()?,
        buyer_currency: r.read_i32()?,
        market_currency: r.read_i32()?,
        buyer_debit: r.read_i64()?,
        exchange_fee: r.read_i64()?,
    })
}

pub(super) fn write_escrow(w: &mut W, e: &Escrow) {
    write_order(w, &e.order);
    write_quote(w, &e.quote);
    write_len(w, e.coins.len());
    for &(currency, amount) in &e.coins {
        w.write_i32(currency).unwrap();
        w.write_i64(amount).unwrap();
    }
    w.write_bool(e.deposit.is_some()).unwrap();
    if let Some((account, amount)) = e.deposit {
        write_account_code(account, w);
        w.write_i64(amount).unwrap();
    }
    write_len(w, e.liens.len());
    for lien in &e.liens {
        w.write_u64(lien.bill).unwrap();
        w.write_u64(lien.sequence).unwrap();
        w.write_i32(lien.units).unwrap();
    }
}

fn read_lien(r: &mut DotNetReader) -> Result<HeldLien, IoError> {
    let lien = HeldLien {
        bill: r.read_u64()?,
        sequence: r.read_u64()?,
        units: r.read_i32()?,
    };
    if lien.units <= 0 {
        return bad();
    }
    Ok(lien)
}

pub(super) fn read_escrow(r: &mut DotNetReader, version: i32) -> Result<Escrow, IoError> {
    let order = read_order(r)?;
    let quote = read_quote(r, version)?;
    let coins = (0..read_len(r)?)
        .map(|_| -> Result<(i32, i64), IoError> { Ok((r.read_i32()?, r.read_i64()?)) })
        .collect::<Result<Vec<_>, IoError>>()?;
    let deposit = if r.read_bool()? {
        Some((read_account_code(r)?, r.read_i64()?))
    } else {
        None
    };
    if coins.iter().any(|&(_, a)| a < 0) || deposit.is_some_and(|(_, a)| a <= 0) {
        return bad();
    }
    let liens = if version >= 3 {
        (0..read_len(r)?)
            .map(|_| read_lien(r))
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    Ok(Escrow {
        order,
        quote,
        coins,
        deposit,
        liens,
    })
}

fn write_receipt(w: &mut W, t: &TradeReceipt) {
    w.write_u64(t.id.0).unwrap();
    w.write_bool(t.request.is_some()).unwrap();
    if let Some(request) = t.request {
        w.write_u64(request).unwrap();
    }
    for v in [t.turn, t.market, t.good] {
        w.write_i32(v).unwrap();
    }
    w.write_u8(match t.side {
        Side::Buy => 0,
        Side::Sell => 1,
    })
    .unwrap();
    w.write_i32(t.requested).unwrap();
    w.write_i32(t.filled).unwrap();
    write_len(w, t.fills.len());
    t.fills.iter().for_each(|f| write_fill(w, f));
    write_len(w, t.legs.len());
    t.legs.iter().for_each(|l| write_leg(w, l));
    w.write_bool(t.escrow.is_some()).unwrap();
    if let Some(escrow) = &t.escrow {
        write_escrow(w, escrow);
    }
    w.write_u8(match t.status {
        ReceiptStatus::Open => 0,
        ReceiptStatus::Cancelled => 1,
        ReceiptStatus::Closed => 2,
    })
    .unwrap();
}

fn read_receipt(r: &mut DotNetReader, version: i32) -> Result<TradeReceipt, IoError> {
    let id = ReceiptId(r.read_u64()?);
    let request = if r.read_bool()? {
        Some(r.read_u64()?)
    } else {
        None
    };
    let (turn, market, good) = (r.read_i32()?, r.read_i32()?, r.read_i32()?);
    let side = match r.read_u8()? {
        0 => Side::Buy,
        1 => Side::Sell,
        _ => return bad(),
    };
    let (requested, filled) = (r.read_i32()?, r.read_i32()?);
    let fills = (0..read_len(r)?)
        .map(|_| read_fill(r, version))
        .collect::<Result<Vec<_>, _>>()?;
    let legs = (0..read_len(r)?)
        .map(|_| read_leg(r))
        .collect::<Result<Vec<_>, _>>()?;
    let escrow = if r.read_bool()? {
        Some(read_escrow(r, version)?)
    } else {
        None
    };
    let status = match r.read_u8()? {
        0 => ReceiptStatus::Open,
        1 => ReceiptStatus::Cancelled,
        2 => ReceiptStatus::Closed,
        _ => return bad(),
    };
    let units: i64 = fills.iter().map(|f| i64::from(f.units)).sum();
    if turn < 0 || filled < 0 || requested < filled || units != i64::from(filled) {
        return bad();
    }
    Ok(TradeReceipt {
        id,
        request,
        turn,
        market,
        good,
        side,
        requested,
        filled,
        fills,
        legs,
        escrow,
        status,
    })
}

pub(super) fn write_book(book: &ReceiptBook, w: &mut W) {
    w.write_u64(book.next).unwrap();
    write_len(w, book.receipts.len());
    book.receipts.values().for_each(|t| write_receipt(w, t));
    write_len(w, book.requests.len());
    for (&id, record) in &book.requests {
        super::requests::write_request(w, id, record);
    }
}

pub(super) fn read_book(r: &mut DotNetReader, version: i32) -> Result<ReceiptBook, IoError> {
    // Version 1 names a deposit's bank by its nation.
    if !(2..=4).contains(&version) {
        return bad();
    }
    let next = r.read_u64()?;
    let mut book = ReceiptBook {
        next,
        ..ReceiptBook::default()
    };
    for _ in 0..read_len(r)? {
        let receipt = read_receipt(r, version)?;
        if receipt.id.0 >= next || book.receipts.contains_key(&receipt.id.0) {
            return bad();
        }
        book.receipts.insert(receipt.id.0, receipt);
    }
    for _ in 0..read_len(r)? {
        let (id, record) = super::requests::read_request(r)?;
        let receipt = record.result.as_ref().ok().copied().flatten();
        if receipt.is_some_and(|id| !book.receipts.contains_key(&id.0))
            || book.requests.insert(id, record).is_some()
        {
            return bad();
        }
    }
    if r.remaining() != 0 {
        return bad();
    }
    Ok(book)
}
