//! Wire values for the free-mode input window. Scenario commands stay on the weekly queue.
use crate::{
    session::Refusal,
    trade::{amount, holding},
};
use fes_sim::{
    PlayerCommand, SimEventRecord as Event, Simulation,
    agents::receipts::{ReceiptId, ReceiptStatus, Side},
    views,
};
use serde_json::{Value, json};

pub fn open(sim: &mut Simulation) -> Result<(), Refusal> {
    sim.open_week()
        .map_err(|_| "이번 주 거래를 시작할 수 없습니다.")??;
    Ok(())
}

pub fn deposit(p: &Value) -> Result<bool, Refusal> {
    match p.get("payFromDeposit") {
        None => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        _ => Err("예금 사용 여부를 확인하세요.".into()),
    }
}

pub fn board(sim: &Simulation, p: &Value) -> Result<Value, Refusal> {
    let good = p["good"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or("품목을 확인하세요.")?;
    let b = views::trade_board(sim, good, deposit(p)?)?;
    let cancellable: Vec<_> = b
        .cancellable
        .into_iter()
        .map(|(id, units, refund)| json!({"receipt":id.0,"units":units,"refund":amount(refund)}))
        .collect();
    let bids: Vec<_> = b
        .bids
        .into_iter()
        .map(|(price, units)| json!({"price":price,"units":units}))
        .collect();
    Ok(
        json!({"good":b.good,"price":b.price,"currency":b.currency,"stock":b.stock,
        "buyMax":b.buy_max,"buyLimit":b.buy_limit.map(|c|c.as_str()),"cartOrdinary":b.cart_ordinary,
        "cancellable":cancellable,"saleable":b.saleable,"bids":bids,
        "sellLimit":b.sell_limit.map(Refusal::from),"weekOpen":b.week_open}),
    )
}

pub fn id(p: &Value) -> Result<ReceiptId, Refusal> {
    p["receipt"]
        .as_u64()
        .map(ReceiptId)
        .ok_or_else(|| "영수증 번호를 확인하세요.".into())
}

pub fn receipt(sim: &Simulation, id: ReceiptId) -> Value {
    let Some(r) = views::receipt(sim, id) else {
        return Value::Null;
    };
    let fills: Vec<_> = r
        .fills
        .into_iter()
        .map(
            |(units, price, currency)| json!({"units":units,"unitPrice":price,"currency":currency}),
        )
        .collect();
    let wallet: Vec<_> = r
        .wallet
        .into_iter()
        .map(|(currency, n)| json!({"currency":currency,"amount":amount(n)}))
        .collect();
    let status = match r.status {
        ReceiptStatus::Open => "open",
        ReceiptStatus::Cancelled => "cancelled",
        ReceiptStatus::Closed => "closed",
    };
    json!({"id":r.id.0,"week":r.turn+1,"marketKey":r.market_key,"good":r.good,
        "side":if r.side==Side::Buy {"buy"} else {"sell"},"requested":r.requested,"filled":r.filled,
        "fills":fills,"gross":amount(r.gross),"buyerCosts":amount(r.buyer_costs),"sellerCharges":amount(r.seller_charges),
        "tax":amount(r.tax),"net":amount(r.net),"wallet":wallet,"deposit":amount(r.deposit),
        "basis":r.basis.map(|(n,currency)|json!({"amount":amount(n),"currency":currency})),"status":status})
}

fn event(e: &Event) -> Option<Value> {
    Some(match e {
        Event::GoodsTraded(t) => {
            json!({"kind":"goodsTraded","market":t.market,"good":t.good,"bought":t.bought,
            "requested":t.requested,"filled":t.filled,"price":t.price,"priceContinent":t.price_continent,"week":t.turn+1})
        }
        Event::PurchaseCancelled(t) => {
            json!({"kind":"purchaseCancelled","receipt":t.receipt.0,"market":t.market,
            "good":t.good,"units":t.units,"refund":amount(t.refund),"currency":t.currency,"week":t.turn+1})
        }
        Event::ConsignmentChanged(t) => {
            json!({"kind":"consignmentChanged","market":t.market,"good":t.good,
            "requested":t.requested,"change":t.change,"pending":t.pending})
        }
        Event::CargoMoved(t) => json!({"kind":"cargoMoved","facility":t.facility,"good":t.good,
            "toWarehouse":t.to_warehouse,"requested":t.requested,"moved":t.moved}),
        Event::CommandApplied { turn, .. } => json!({"kind":"commandApplied","week":turn+1}),
        _ => return None,
    })
}

pub fn apply(
    sim: &mut Simulation,
    cmd: PlayerCommand,
    request: u64,
    mut row: Value,
) -> Result<(Value, Value), Refusal> {
    let out = sim
        .apply_now(cmd, Some(request))
        .map_err(|_| "거래를 처리할 수 없습니다.")?;
    let id = out.result?;
    let events: Vec<_> = out.events.iter().filter_map(event).collect();
    let outcome = json!({"receipt":id.map(|v|v.0),"events":events,"replayed":out.replayed,"eventsExpired":out.events_expired});
    if let Some(id) = id {
        let r = views::receipt(sim, id).ok_or("거래 영수증을 확인할 수 없습니다.")?;
        let bought = r.side == Side::Buy;
        let fills: Vec<_> = r
            .fills
            .iter()
            .map(|(qty, price, _)| json!({"qty":qty,"price":price}))
            .collect();
        let price = r
            .fills
            .first()
            .map(|f| f.1)
            .filter(|p| r.fills.iter().all(|f| f.1 == *p));
        let ctx = sim.context();
        row = json!({"side":if bought {"buy"} else {"sell"},"good":r.good,"name":ctx.services.database.goods[r.good as usize].key(),
            "requested":r.requested,"qty":r.filled,"price":price,"fills":fills,"gross":amount(r.gross),
            "fee":amount(r.buyer_costs+r.seller_charges+r.tax),"tax":amount(r.tax),"total":amount(if bought {-r.net} else {r.net}),
            "holding":holding(&views::cargo(ctx),r.good),"orderWeek":r.turn+1,"week":r.turn+1});
    }
    for e in out.events {
        match e {
            Event::ConsignmentChanged(t) => {
                row["detail"] = json!(format!(
                    "변동 {}개 · 처리 직후 위탁 {}개",
                    t.change, t.pending
                ))
            }
            Event::CargoMoved(t) => row["moved"] = json!(t.moved),
            Event::PurchaseCancelled(t) => {
                row = json!({"action":"cancelPurchase","cancelledReceipt":t.receipt.0,"good":t.good,"qty":t.units,"refund":amount(t.refund)})
            }
            _ => {}
        }
    }
    row["receipt"] = outcome["receipt"].clone();
    Ok((row, outcome))
}
