//! Player facilities and local asking prices. Only command validation confirms a sale.
use fes_sim::{
    SimContext,
    agents::{
        RequestBoard,
        asset_prices::asking_price,
        eras::{NoChange, Shut},
        facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER},
        groups::GroupTable,
        research::may_found,
    },
    commands::{facility::player_company, support::refs},
    economy::MiningRights,
    views,
    world::NodeBanks,
};
use serde_json::{Value, json};

fn method_options(ctx: &SimContext, facility: i32) -> Vec<Value> {
    views::method_view(ctx, facility).into_iter().map(|m| {
        let blocked = m.blocked.map(|why| match why {
            NoChange::Closed => json!({"kind":"closed"}),
            NoChange::SameMethod => json!({"kind":"sameMethod"}),
            NoChange::NotOpen(Shut::NotFinished) => json!({"kind":"notOpen"}),
            NoChange::NotOpen(Shut::Kept) => json!({"kind":"patentKept"}),
            NoChange::Resting { until } => json!({"kind":"resting","untilWeek":until+1}),
            NoChange::PlaceFull => json!({"kind":"placeFull"}),
            NoChange::Busy => json!({"kind":"busy"}),
            NoChange::NoMachines { good, units, missing } => json!({
                "kind":"noMachines", "name":ctx.services.database.goods[good.0 as usize].base_key,
                "units":units.to_string(), "missing":missing.to_string()
            }),
        });
        json!({
            "era":m.era, "running":m.running, "gain":m.gain.to_string(),
            "royaltyPermille":m.royalty_permille, "cost":m.cost.map(|cost| cost.to_string()), "blocked":blocked
        })
    }).collect()
}

// Scenario replay compares whole views, so older progress files must not gain a field.
pub fn holdings(ctx: &SimContext, here: Option<i32>, show_details: bool) -> Value {
    let db = &ctx.services.database;
    let groups = ctx.world.get::<GroupTable>();
    let group = player_company(groups);
    let company = usize::try_from(group).ok();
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
        if show_details && owned && sites.level[f] > 0 {
            site["method"] = json!(sites.method[f]);
            if Some(sites.node[f]) == here {
                site["methods"] = Value::Array(method_options(ctx, f as i32));
            }
        }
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
    let nation = here.map_or(-1, |node| {
        ctx.services
            .get::<NodeBanks>()
            .nation_of(ctx.services.get(), node)
    });
    let uses: Vec<_> = db
        .facilities
        .iter()
        .filter(|def| !show_details || may_found(&ctx.world, db, def, group, nation))
        .map(|def| &def.key)
        .collect();
    json!({
        "company":company, "headquarters":company.map(|g| groups.node[g]),
        "companyCash":company.map(|g| groups.cash[g].to_string()),
        "facilities":facilities, "uses":uses, "cart":cart
    })
}
