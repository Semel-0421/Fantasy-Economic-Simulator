//! The community register shows disclosed facts from the engine's public views.
use crate::trade::amount;
use fes_sim::{
    Simulation,
    agents::groups::{
        GroupTable, KIND_CARRIER, KIND_GUILD, KIND_TRADE_BANK, KIND_TRADING_COMPANY,
        KIND_WHOLESALER,
    },
    commands::support::{nodes, player},
    views,
    world::NodeBanks,
};
use serde_json::{Value, json};

pub fn community(sim: &Simulation) -> Value {
    let ctx = sim.context();
    let nodes = nodes(ctx);
    let banks = ctx.services.get::<NodeBanks>();
    let groups = ctx.world.get::<GroupTable>();
    let known = views::dispositions(ctx);
    // Guild names and building bills use base indices, not graded product IDs.
    let db = &ctx.services.database;
    let mut base_keys = vec![None; db.base_good_count()];
    for good in &db.goods {
        if fes_sim::agents::eras::is_known(&ctx.world, db, good) {
            base_keys[good.id.base_index() as usize] = Some(good.base_key.as_str());
        }
    }
    let trades: Vec<_> = db.categories.iter().map(|c| &c.key).collect();
    let houses: Vec<_> = known.houses.into_iter().map(|line| {
        json!({
            "node":line.node, "investing":line.investing, "ruling":line.ruling,
            "tollStep":line.toll_step, "reliefStep":line.relief_step,
            "work":line.work.map(|work| json!({
                "kind":work.kind, "tiles":work.tiles, "finishedBy":work.finished_by
            })),
            "next":line.next.map(|next| json!({
                "kind":next.kind, "saved":next.saved.to_string(), "price":next.price.to_string(), "why":next.why
            }))
        })
    }).collect();
    let groups: Vec<_> = known.groups.into_iter().filter_map(|line| {
        let group = line.group as usize;
        let kind = match groups.kind[group] {
            KIND_CARRIER => "carrier",
            KIND_GUILD => "guild",
            KIND_TRADE_BANK => "tradeBank",
            KIND_TRADING_COMPANY => "tradingCompany",
            KIND_WHOLESALER => "wholesaler",
            _ => return None,
        };
        Some(json!({
            "group":line.group, "kind":kind, "node":groups.node[group],
            "style":line.style, "stepPermille":line.step_permille,
            "record":line.record.map(|record| json!({"loads":record.loads,"faults":record.faults})),
            "guild":line.guild.map(|guild| json!({
                "region":guild.region, "trade":guild.trade, "members":guild.members,
                "companiesPermille":guild.companies_permille, "largestOwnerPermille":guild.largest_owner_permille,
                "ordersOpen":guild.orders_open, "unitsOpen":amount(guild.units_open),
                "unitsFilled":amount(guild.units_filled), "names":guild.names,
                "firstRightOff":guild.first_right_off
            }))
        }))
    }).collect();
    let nations: Vec<_> = known
        .nations
        .into_iter()
        .map(|line| {
            let node = banks.nation_node(nodes, line.nation);
            json!({
                "nation":line.nation, "node":node, "currency":nodes.continent[node as usize],
                "toCrown":line.to_crown.to_string(), "toNobles":line.to_nobles.to_string()
            })
        })
        .collect();
    let settlement = views::settlement(sim).ok().map(|town| {
        let civic = crate::civic::settlement(&town);
        let names: Vec<_> = town
            .names
            .into_iter()
            .map(|named| {
                json!({
                    "region":named.region, "good":named.good, "stock":amount(named.stock),
                    "premiumPermille":named.premium_permille
                })
            })
            .collect();
        json!({
            "node":player(ctx).node, "nodeKey":town.node_key, "market":town.market,
            "discontent":{
                "figure":town.discontent.figure,
                "causes":town.discontent.causes,
                "collectedPermille":town.discontent.collected_permille,
                "pacePermille":town.discontent.pace_permille
            },
            "names":names, "civic":civic
        })
    });
    json!({
        "settlement":settlement, "houses":houses, "groups":groups, "nations":nations,
        "trades":trades, "baseKeys":base_keys, "works":crate::civic::works(ctx, &base_keys)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::Game;

    #[test]
    fn community_preserves_public_guild_facts_and_hides_firm_styles() -> Result<(), String> {
        let mut game = Game::new()?;
        let sim = &game.0;
        let view = community(sim);
        let public = views::dispositions(sim.context());
        let groups = view["groups"].as_array().unwrap();
        assert!(groups.iter().any(|row| row["kind"] == "guild"));
        for line in public.groups {
            let row = groups
                .iter()
                .find(|row| row["group"] == line.group)
                .unwrap();
            if let Some(guild) = line.guild {
                assert_eq!(row["kind"], "guild");
                assert_eq!(row["guild"]["region"], guild.region);
                assert_eq!(row["guild"]["firstRightOff"], guild.first_right_off);
            }
            if line.record.is_some() {
                assert!(row["style"].is_null());
                assert!(row["record"].is_object());
            }
        }
        assert!(view["settlement"]["discontent"].is_object());
        let node = player(sim.context()).node;
        crate::region_tests::visit(&mut game, node, |ctx| {
            let arrival = ctx.turn() + 4;
            let player = ctx.world.get_mut::<fes_sim::agents::PlayerState>();
            player.travel_destination = player.node;
            player.arrival_turn = arrival;
        })?;
        assert!(community(&game.0)["settlement"].is_null());
        Ok(())
    }
}
