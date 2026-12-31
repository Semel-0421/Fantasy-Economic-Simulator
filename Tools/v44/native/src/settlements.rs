//! Player settlements belong to the week that ran, regardless of which button closed it.
use fes_sim::{
    SimContext,
    agents::{
        AuctionTable, FacilityTable, GroupTable,
        bank_system::{AuctionClosed, CollateralSeized, MarginCalled},
        production::{FacilityBankrupt, LostWarehouseCleared},
        requests::PlayerRequestSettled,
        shorts::{ShortCalled, ShortsCovered},
        sites::PlayerRoadWeek,
    },
    stats::PlayerConsignmentSettled,
    world::NodeTable,
};
use serde_json::{Value, json};

// The engine removes a sold lot before it publishes the closing price.
pub fn auctions(ctx: &SimContext) -> Vec<(i32, i64)> {
    let sale = ctx.world.get::<AuctionTable>();
    let sites = ctx.world.get::<FacilityTable>();
    let groups = ctx.world.get::<GroupTable>();
    (0..sale.count())
        .filter(|&i| {
            // Bankruptcy preserves the former group even when no player loan is involved.
            let group = sites.group[sale.facility[i] as usize];
            sale.player_bid[i] > 0
                || sale.for_player_loan[i] != 0
                || (group >= 0 && groups.is_player[group as usize] != 0)
        })
        .map(|i| (sale.facility[i], sale.player_bid[i]))
        .collect()
}

pub fn append(ctx: &SimContext, watched: &[(i32, i64)], row: &mut Value) {
    let nodes = ctx.services.get::<NodeTable>();
    let sites = ctx.world.get::<FacilityTable>();
    let currency = |node: i32| nodes.continent[node as usize];
    let name = |good: i32| ctx.services.database.goods[good as usize].key();
    let claim = |f: i32| {
        let until = sites.warehouse_claim_until[f as usize];
        (until >= 0).then_some(until + 1)
    };
    let mut lines = Vec::new();
    for event in ctx.events.turn_log() {
        let e = event.as_ref().as_any();
        let detail = if let Some(s) = e.downcast_ref::<PlayerRequestSettled>() {
            json!({"kind":"request","status":s.status,"request":s.request,"node":s.node,
                "good":s.good,"name":name(s.good),"currency":s.currency,"units":s.units.to_string(),
                "gross":s.gross.to_string(),"tax":s.tax.to_string(),"returned":s.returned.to_string(),
                "forfeited":s.forfeited.to_string()})
        } else if let Some(s) = e.downcast_ref::<PlayerConsignmentSettled>() {
            json!({"kind":"consignment","node":s.market,"name":name(s.good),"good":s.good,
                "filled":s.filled.to_string(),"proceeds":s.proceeds.to_string(),
                "fee":s.operator_fee.to_string(),"currency":s.continent})
        } else if let Some(s) = e.downcast_ref::<MarginCalled>() {
            json!({"kind":"loan","node":s.nation_node,"shortfall":s.shortfall.to_string(),
                "currency":currency(s.nation_node),"deadline":s.sale_turn+1})
        } else if let Some(s) = e.downcast_ref::<ShortCalled>() {
            json!({"kind":"short","node":s.nation,"shortfall":s.shortfall.to_string(),
                "currency":currency(s.nation),"deadline":s.cover_turn+1})
        } else if let Some(s) = e.downcast_ref::<ShortsCovered>() {
            json!({"kind":"cover","node":s.nation,"currency":currency(s.nation),
                "cost":s.cost.to_string(),"lent":s.lent.to_string()})
        } else if let Some(s) = e.downcast_ref::<CollateralSeized>() {
            json!({"kind":"seizure","node":s.nation_node,"currency":currency(s.nation_node),
                "asset":s.kind as u8,"facility":s.facility,"value":s.value.to_string()})
        } else if let Some(s) = e.downcast_ref::<AuctionClosed>() {
            let bid = if row["kind"] == "Bid" && row["args"]["facility"] == s.facility {
                Some(row["value"].clone())
            } else {
                watched
                    .iter()
                    .find(|(f, _)| *f == s.facility)
                    .map(|(_, b)| json!(b.to_string()))
            };
            if bid.is_none() && !s.won_by_player {
                continue;
            }
            let node = sites.node[s.facility as usize];
            json!({"kind":"auction","node":node,"currency":currency(node),"facility":s.facility,
                "won":s.won_by_player,"price":s.price.to_string(),"bid":bid,"claimThrough":claim(s.facility)})
        } else if let Some(s) = e.downcast_ref::<FacilityBankrupt>() {
            if !s.was_player_owned {
                continue;
            }
            json!({"kind":"bankruptcy","node":sites.node[s.facility as usize],"facility":s.facility,
                "claimThrough":claim(s.facility)})
        } else if let Some(s) = e.downcast_ref::<LostWarehouseCleared>() {
            let lost: Vec<_> = s
                .lost
                .iter()
                .map(|&(good, units)| json!({"good":good,"name":name(good),"units":units}))
                .collect();
            json!({"kind":"expiry","node":sites.node[s.facility as usize],"facility":s.facility,"lost":lost})
        } else if let Some(s) = e.downcast_ref::<PlayerRoadWeek>() {
            let mut item = crate::counter::audit::road_week(s);
            item["kind"] = json!("road");
            item
        } else {
            continue;
        };
        lines.push(detail);
    }
    if !lines.is_empty() {
        row["settlements"] = Value::Array(lines);
    }
}

#[test]
fn auction_closures_include_former_player_sites_and_bids_once() {
    use fes_sim::agents::groups::KIND_COMPANY;

    let mut game = crate::trade::Game::new().unwrap();
    let ctx = game.0.context_mut();
    let turn = ctx.turn();
    let groups = ctx.world.get_mut::<GroupTable>();
    let player = groups.add(KIND_COMPANY, 0, -1, 0, true);
    let npc = groups.add(KIND_COMPANY, 0, -1, 0, false);
    ctx.world.get_mut::<FacilityTable>().group[..4].copy_from_slice(&[player, npc, player, -1]);
    *ctx.world.get_mut::<AuctionTable>() = AuctionTable {
        facility: vec![0, 1, 2, 3],
        lender: vec![0; 4],
        closes_turn: vec![turn; 4],
        reserve_price: vec![80; 4],
        player_bid: vec![0, 0, 90, 0],
        for_player_loan: vec![0, 0, 1, 0],
    };
    let watched = auctions(ctx);
    assert_eq!(watched, [(0, 0), (2, 90)]);

    // At dispatch the buyer has already replaced the former owner.
    *ctx.world.get_mut::<AuctionTable>() = AuctionTable::default();
    ctx.world.get_mut::<FacilityTable>().group[..4].fill(npc);
    ctx.events.reset();
    for facility in 0..4 {
        ctx.events.publish(AuctionClosed {
            facility,
            won_by_player: false,
            price: 80,
            turn,
        });
    }
    ctx.dispatch_events().unwrap();
    let mut row = json!({"kind":"Bid","args":{"facility":2},"value":"100"});
    append(ctx, &watched, &mut row);
    let lines = row["settlements"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["facility"], 0);
    assert_eq!(lines[1]["facility"], 2);
    assert_eq!(lines[1]["bid"], "100");
}
