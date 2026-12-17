//! Read-only command targets for the isolated V44 prototype.
use fes_sim::agents::{
    asset_prices::{asking_price, land_price, venture_price},
    cargo::guild_hall_holder,
    facilities::{OWNER_NPC, OWNER_PLAYER},
    groups::KIND_GUILD,
    investment::may_stand,
    AssetMarkets, AuctionTable, CargoTable, FacilityTable, GroupTable, GuildMembershipTable,
    LandState, RequestBoard, ShortTable, VentureTable,
};
use fes_sim::commands::{
    facility::{player_company, BuyFacility},
    support::{is_at, player, player_nation_node, refs},
    Command, CommandResult,
};
use fes_sim::SimContext;
use serde_json::{json, Value};

pub fn view(ctx: &SimContext) -> Value {
    let r = refs(ctx);
    let cfg = &r.db.config;
    let world = &ctx.world;
    let node = player(ctx).node;
    let groups = world.get::<GroupTable>();
    let company = player_company(groups);
    let f = world.get::<FacilityTable>();
    let board = world.get::<RequestBoard>();
    let mut facilities = Vec::new();
    for i in 0..f.count() {
        let id = i as i32;
        let owned = f.owner[i] == OWNER_PLAYER;
        if !owned && (f.owner[i] != OWNER_NPC || !is_at(ctx, f.node[i]) || f.level[i] == 0) {
            continue;
        }
        let def = &r.db.facilities[f.def_index[i] as usize];
        let ask = if owned {
            None
        } else {
            if def.state_owned || f.group[i] < 0 {
                continue;
            }
            let price = asking_price(world, r, i);
            // Keep unaffordable listings visible but omit unavailable titles.
            match (BuyFacility {
                facility: id,
                price,
                axis: 0,
            })
            .validate(ctx)
            {
                CommandResult::Ok => {}
                CommandResult::Error(message) if message == "Not enough cash." => {}
                _ => continue,
            }
            Some(price)
        };
        facilities.push(json!({"id":id,"node":f.node[i],"key":def.key,"owned":owned,
        "level":f.level[i],"cash":owned.then_some(f.cash[i]),"mode":if owned {f.mode[i]} else {1},"ask":ask,
        "requests":owned && board.is_opted_in(id),"group":f.group[i]}));
    }
    let uses: Vec<_> =
        r.db.facilities
            .iter()
            .filter(|d| may_stand(d, r.nodes, node))
            .map(|d| &d.key)
            .collect();
    let a = world.get::<AuctionTable>();
    let auctions:Vec<_>=(0..a.count()).filter(|&i|is_at(ctx,f.node[a.facility[i] as usize])).map(|i|json!({
        "facility":a.facility[i],"reserve":a.reserve_price[i],"bid":a.player_bid[i],"end":a.closes_turn[i]
    })).collect();
    let memberships = world.get::<GuildMembershipTable>();
    let cargo = world.get::<CargoTable>();
    let guilds:Vec<_>=(0..groups.count()).filter(|&i|groups.kind[i]==KIND_GUILD && is_at(ctx,groups.node[i])).map(|i|{
        let id=i as i32;
        let hall=guild_hall_holder(id);
        let goods:Vec<_>=(0..cargo.holder.len()).filter(|&j|cargo.holder[j]==hall && cargo.quantity[j]>0).map(|j|json!({"good":cargo.good[j],"quantity":cargo.quantity[j]})).collect();
        json!({"id":id,"node":node,"fee":cfg.guild_fee,"member":memberships.is_member(id,ctx.turn()),"cargo":goods})
    }).collect();
    let v = world.get::<VentureTable>();
    let markets = world.get::<AssetMarkets>();
    let ventures: Vec<_> = (0..v.count())
        .filter(|&i| is_at(ctx, markets.exchange_node(r.nodes, r.banks, v.continent[i])))
        .map(|i| {
            json!({
                "id":i,"node":v.port[i],"price":venture_price(world,cfg,i),"held":v.player_shares[i]
            })
        })
        .collect();
    let s = world.get::<ShortTable>();
    let shorts: Vec<_> = (0..s.count())
        .filter(|&i| s.shares[i] > 0)
        .map(|i| json!({"venture":s.venture[i]!=0,"asset":s.asset[i],"held":s.shares[i]}))
        .collect();
    let land = world.get::<LandState>();
    let n = node as usize;
    json!({"company":(company>=0).then_some(company),"nation":player_nation_node(ctx),
    "companyCash":(company>=0).then(||groups.cash[company as usize]),
    "headquarters":(company>=0).then(||groups.node[company as usize]),
    "facilities":facilities,"uses":uses,"auctions":auctions,"guilds":guilds,"ventures":ventures,"shorts":shorts,
    "plots":{"node":node,"held":land.player_plots[n],"free":land.free(n),"price":land_price(world,r.nodes,cfg,n)},
    "shortLicence":{"fee":cfg.short_licence_fee,"weeks":cfg.short_licence_weeks,"deposit":cfg.short_licence_deposit},
    "ship":{"price":cfg.ship_price,"resale":cfg.ship_resale_share.mul_int(cfg.ship_price)},
    "venture_shares":cfg.venture_shares,"short_max_lent_shares":cfg.short_max_lent_shares})
}
