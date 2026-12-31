//! Save format of request records: payload, turn, the receipt made, and the events returned.
//!
//! Only successes are stored, so the result is `Ok(Option<ReceiptId>)`. Immediate trades and
//! walks save their events in full for a retry after loading.
//! Any other event keeps its name only (`SimEventRecord::Other`).
use super::{ReceiptId, RequestRecord};
use crate::agents::player::MAX_WALK_STEPS;
use crate::agents::travel::PlayerArrived;
use crate::commands::player_command::PlayerCommand;
use crate::commands::trade::{CargoMoved, ConsignmentChanged, GoodsTraded, PurchaseCancelled};
use crate::commands::walk::{PlayerWalked, TollPaid};
use crate::event_record::SimEventRecord;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

type W = DotNetWriter<Vec<u8>>;

fn bad<T>() -> Result<T, IoError> {
    Err(IoError::InvalidLength)
}

fn ints(w: &mut W, values: &[i32]) {
    values.iter().for_each(|&v| w.write_i32(v).unwrap());
}

fn write_command(w: &mut W, cmd: &Option<PlayerCommand>) {
    use PlayerCommand as P;
    match cmd {
        Some(P::BuyGoods {
            good,
            quantity,
            pay_from_deposit,
        }) => {
            w.write_u8(1).unwrap();
            ints(w, &[*good, *quantity]);
            w.write_bool(*pay_from_deposit).unwrap();
        }
        Some(P::SellGoods { good, quantity }) => {
            w.write_u8(2).unwrap();
            ints(w, &[*good, *quantity]);
        }
        Some(P::ConsignGoods { good, quantity }) => {
            w.write_u8(3).unwrap();
            ints(w, &[*good, *quantity]);
        }
        Some(P::WithdrawConsignment { good, quantity }) => {
            w.write_u8(4).unwrap();
            ints(w, &[*good, *quantity]);
        }
        Some(P::MoveCargo {
            facility,
            good,
            quantity,
            to_warehouse,
        }) => {
            w.write_u8(5).unwrap();
            ints(w, &[*facility, *good, *quantity]);
            w.write_bool(*to_warehouse).unwrap();
        }
        Some(P::CancelPurchase { receipt }) => {
            w.write_u8(6).unwrap();
            w.write_u64(receipt.0).unwrap();
        }
        Some(P::WalkTiles { tiles, guards }) => {
            w.write_u8(7).unwrap();
            w.write_i32(tiles.len() as i32).unwrap();
            ints(w, tiles);
            w.write_bool(*guards).unwrap();
        }
        // Only immediate commands are stored; any other command is kept as unknown.
        _ => w.write_u8(0).unwrap(),
    }
}

fn read_command(r: &mut DotNetReader) -> Result<Option<PlayerCommand>, IoError> {
    use PlayerCommand as P;
    Ok(Some(match r.read_u8()? {
        0 => return Ok(None),
        1 => P::BuyGoods {
            good: r.read_i32()?,
            quantity: r.read_i32()?,
            pay_from_deposit: r.read_bool()?,
        },
        2 => P::SellGoods {
            good: r.read_i32()?,
            quantity: r.read_i32()?,
        },
        3 => P::ConsignGoods {
            good: r.read_i32()?,
            quantity: r.read_i32()?,
        },
        4 => P::WithdrawConsignment {
            good: r.read_i32()?,
            quantity: r.read_i32()?,
        },
        5 => P::MoveCargo {
            facility: r.read_i32()?,
            good: r.read_i32()?,
            quantity: r.read_i32()?,
            to_warehouse: r.read_bool()?,
        },
        6 => P::CancelPurchase {
            receipt: ReceiptId(r.read_u64()?),
        },
        7 => {
            let count = r.read_i32()?;
            if !(1..=MAX_WALK_STEPS).contains(&count) {
                return bad();
            }
            let tiles = (0..count).map(|_| r.read_i32()).collect::<Result<_, _>>()?;
            P::WalkTiles {
                tiles,
                guards: r.read_bool()?,
            }
        }
        _ => return bad(),
    }))
}

fn write_event(w: &mut W, e: &SimEventRecord) {
    match e {
        SimEventRecord::GoodsTraded(t) => {
            w.write_u8(1).unwrap();
            ints(w, &[t.market, t.good]);
            w.write_bool(t.bought).unwrap();
            ints(w, &[t.requested, t.filled, t.price]);
            w.write_bool(t.price_continent.is_some()).unwrap();
            ints(w, &[t.price_continent.unwrap_or(0), t.turn]);
        }
        SimEventRecord::CargoMoved(m) => {
            w.write_u8(2).unwrap();
            ints(w, &[m.facility, m.good]);
            w.write_bool(m.to_warehouse).unwrap();
            ints(w, &[m.requested, m.moved]);
        }
        SimEventRecord::ConsignmentChanged(c) => {
            w.write_u8(3).unwrap();
            ints(w, &[c.market, c.good, c.requested, c.change, c.pending]);
        }
        SimEventRecord::CommandApplied { command, turn } => {
            w.write_u8(4).unwrap();
            write_command(w, command);
            w.write_i32(*turn).unwrap();
        }
        SimEventRecord::PurchaseCancelled(c) => {
            w.write_u8(5).unwrap();
            w.write_u64(c.receipt.0).unwrap();
            ints(w, &[c.market, c.good, c.units]);
            w.write_i64(c.refund).unwrap();
            ints(w, &[c.currency, c.turn]);
        }
        SimEventRecord::PlayerWalked(p) => {
            w.write_u8(6).unwrap();
            ints(w, &[p.from, p.to]);
            w.write_i64(p.carriage).unwrap();
            w.write_i64(p.base_fee).unwrap();
            w.write_i64(p.guards).unwrap();
            ints(w, &[p.currency, p.turn]);
        }
        SimEventRecord::TollPaid(t) => {
            w.write_u8(7).unwrap();
            w.write_i32(t.node).unwrap();
            w.write_i64(t.coins).unwrap();
            ints(w, &[t.currency, t.turn]);
        }
        SimEventRecord::PlayerArrived(a) => {
            w.write_u8(8).unwrap();
            ints(w, &[a.node, a.turn]);
        }
        other => {
            w.write_u8(0).unwrap();
            w.write_string(other.name()).unwrap();
        }
    }
}

fn read_event(r: &mut DotNetReader) -> Result<SimEventRecord, IoError> {
    Ok(match r.read_u8()? {
        0 => SimEventRecord::Other {
            type_name: r.read_string()?,
        },
        1 => {
            let (market, good, bought) = (r.read_i32()?, r.read_i32()?, r.read_bool()?);
            let (requested, filled, price) = (r.read_i32()?, r.read_i32()?, r.read_i32()?);
            let has_continent = r.read_bool()?;
            let continent = r.read_i32()?;
            SimEventRecord::GoodsTraded(GoodsTraded {
                market,
                good,
                bought,
                requested,
                filled,
                price,
                price_continent: has_continent.then_some(continent),
                turn: r.read_i32()?,
            })
        }
        2 => SimEventRecord::CargoMoved(CargoMoved {
            facility: r.read_i32()?,
            good: r.read_i32()?,
            to_warehouse: r.read_bool()?,
            requested: r.read_i32()?,
            moved: r.read_i32()?,
        }),
        3 => SimEventRecord::ConsignmentChanged(ConsignmentChanged {
            market: r.read_i32()?,
            good: r.read_i32()?,
            requested: r.read_i32()?,
            change: r.read_i32()?,
            pending: r.read_i32()?,
        }),
        4 => SimEventRecord::CommandApplied {
            command: read_command(r)?,
            turn: r.read_i32()?,
        },
        5 => SimEventRecord::PurchaseCancelled(PurchaseCancelled {
            receipt: ReceiptId(r.read_u64()?),
            market: r.read_i32()?,
            good: r.read_i32()?,
            units: r.read_i32()?,
            refund: r.read_i64()?,
            currency: r.read_i32()?,
            turn: r.read_i32()?,
        }),
        6 => SimEventRecord::PlayerWalked(PlayerWalked {
            from: r.read_i32()?,
            to: r.read_i32()?,
            carriage: r.read_i64()?,
            base_fee: r.read_i64()?,
            guards: r.read_i64()?,
            currency: r.read_i32()?,
            turn: r.read_i32()?,
        }),
        7 => SimEventRecord::TollPaid(TollPaid {
            node: r.read_i32()?,
            coins: r.read_i64()?,
            currency: r.read_i32()?,
            turn: r.read_i32()?,
        }),
        8 => SimEventRecord::PlayerArrived(PlayerArrived {
            node: r.read_i32()?,
            turn: r.read_i32()?,
        }),
        _ => return bad(),
    })
}

pub(super) fn write_request(w: &mut W, id: u64, rec: &RequestRecord) {
    w.write_u64(id).unwrap();
    w.write_u32(u32::try_from(rec.payload.len()).expect("payload fits u32"))
        .unwrap();
    w.write_bytes(&rec.payload).unwrap();
    w.write_i32(rec.turn).unwrap();
    let receipt = rec
        .result
        .as_ref()
        .expect("only successful requests are stored");
    w.write_bool(receipt.is_some()).unwrap();
    if let Some(receipt) = receipt {
        w.write_u64(receipt.0).unwrap();
    }
    w.write_bool(rec.events.is_some()).unwrap();
    if let Some(events) = &rec.events {
        w.write_u32(u32::try_from(events.len()).expect("events fit u32"))
            .unwrap();
        events.iter().for_each(|e| write_event(w, e));
    }
}

pub(super) fn read_request(r: &mut DotNetReader) -> Result<(u64, RequestRecord), IoError> {
    let id = r.read_u64()?;
    let len = r.read_u32()? as usize;
    let payload = r.read_bytes(len)?.to_vec();
    let turn = r.read_i32()?;
    let receipt = if r.read_bool()? {
        Some(ReceiptId(r.read_u64()?))
    } else {
        None
    };
    let events = if r.read_bool()? {
        let n = r.read_u32()? as usize;
        if n > r.remaining() {
            return bad();
        }
        Some(
            (0..n)
                .map(|_| read_event(r))
                .collect::<Result<Vec<_>, _>>()?,
        )
    } else {
        None
    };
    if turn < 0 || payload.is_empty() {
        return bad();
    }
    Ok((
        id,
        RequestRecord {
            payload,
            turn,
            result: Ok(receipt),
            events,
        },
    ))
}
