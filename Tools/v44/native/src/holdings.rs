//! Player facilities and local asking prices. Only command validation confirms a sale.
use fes_sim::{
    SimContext,
    agents::{
        RequestBoard,
        asset_prices::asking_price,
        facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER},
        groups::GroupTable,
    },
    commands::{facility::player_company, support::refs},
    economy::MiningRights,
    views,
};
use serde_json::{Value, json};

// Scenario replay compares whole views, so older progress files must not gain a field.
pub fn holdings(ctx: &SimContext, here: Option<i32>, show_details: bool) -> Value {
    let db = &ctx.services.database;
    let groups = ctx.world.get::<GroupTable>();
    let company = usize::try_from(player_company(groups)).ok();
    let sites = ctx.world.get::<FacilityTable>();
    let board = ctx.world.get::<RequestBoard>();
    let cargo = views::cargo(ctx);
    let item = |good: i32, qty: i32| {
        json!({
            "good":good, "name":db.goods[good as usize].key(), "qty":qty.to_string()
        })
    };
    let cart: Vec<_> = cargo.cart.into_iter().map(|(g, q)| item(g, q)).collect();
    let rights = ctx.world.get::<MiningRights>();
    let mut facilities = Vec::new();
    for f in 0..sites.count() {
        let owned = sites.owner[f] == OWNER_PLAYER;
        let claim = !owned && sites.warehouse_claim_until[f] >= 0;
        let offer =
            Some(sites.node[f]) == here && sites.owner[f] == OWNER_NPC && sites.level[f] > 0;
        if !owned && !claim && !offer {
            continue;
        }
        let def = &db.facilities[sites.def_index[f] as usize];
        if !owned && !claim && def.state_owned {
            continue;
        }
        let stock: Vec<_> = cargo
            .warehouses
            .iter()
            .filter(|&&(id, _, _)| (owned || claim) && id == f as i32)
            .map(|&(_, g, q)| item(g, q))
            .collect();
        let mut site = json!({
            "id":f, "node":sites.node[f], "key":def.key, "owned":owned, "level":sites.level[f],
            "claim":claim, "ask":(offer && !def.state_owned).then(|| asking_price(&ctx.world, refs(ctx), f).to_string()),
            "cash":owned.then(|| sites.cash[f].to_string()),
            "mode":if owned { i32::from(sites.mode[f]) } else { -1 },
            "requests":owned && board.is_opted_in(f as i32), "stock":stock
        });
        // The expiry is exclusive and turns start at zero, so it is the last displayed week.
        if show_details
            && owned
            && let Some(row) = rights.row(f)
        {
            site["rightThrough"] = json!(rights.expires_turn[row]);
        }
        facilities.push(site);
    }
    if show_details {
        crate::crops::attach(ctx, &mut facilities);
    }
    let uses: Vec<_> = db.facilities.iter().map(|def| &def.key).collect();
    json!({
        "company":company, "headquarters":company.map(|g| groups.node[g]),
        "companyCash":company.map(|g| groups.cash[g].to_string()),
        "facilities":facilities, "uses":uses, "cart":cart
    })
}
