//! Standing crops are separate from transferable warehouse stock.
use fes_sim::{SimContext, views};
use serde_json::{Value, json};

pub fn attach(ctx: &SimContext, sites: &mut [Value]) {
    let goods = &ctx.services.database.goods;
    for site in sites.iter_mut().filter(|site| site["owned"] == true) {
        let Some(id) = site["id"].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            continue;
        };
        let rows: Vec<_> = views::crop_view(ctx, id)
            .into_iter()
            .filter_map(|row| {
                let good = goods
                    .iter()
                    .find(|g| g.id.base_index() == row.good && g.grade() as u8 == row.grade)?;
                Some(json!({
                    "good":good.id.0, "name":good.key(), "growing":row.growing.to_string(),
                    "released":row.released.to_string(), "target":row.target.to_string()
                }))
            })
            .collect();
        if !rows.is_empty() {
            site["crops"] = Value::Array(rows);
        }
    }
}

// Chapter saves authenticate the complete replay snapshot. Enrich only the outgoing copy.
pub fn chapter_reply(ctx: &SimContext, reply: &mut Value) {
    let view = if reply.get("view").is_some() {
        &mut reply["view"]
    } else {
        reply
    };
    if let Some(sites) = view
        .get_mut("holdings")
        .and_then(|h| h.get_mut("facilities"))
        .and_then(Value::as_array_mut)
    {
        attach(ctx, sites);
    }
}
