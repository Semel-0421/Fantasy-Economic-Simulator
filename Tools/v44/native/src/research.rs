//! Player-facing research, quoted in the currency of the company.
use fes_sim::{
    PlayerCommand, SimContext,
    agents::{
        GroupTable,
        research::{Giver, House, Research, TERMS, extra_permille},
    },
    clock::WEEKS_PER_YEAR,
    commands::{facility::player_company, research::quote},
    views::research_view,
    world::{NodeBanks, NodeTable},
};
use serde_json::{Value, json};

pub fn view(ctx: &SimContext) -> Value {
    let db = &ctx.services.database;
    let rules = &db.config.research;
    let groups = ctx.world.get::<GroupTable>();
    let company = player_company(groups);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let read = research_view(ctx);
    let patent = &ctx.world.get::<Research>().rights;
    let mut row = json!(read);
    let name = |nation| nodes.name_of(banks.nation_node(nodes, nation));
    let offers: Vec<_>=patent.rows.iter().filter_map(|(&(nation,tech),right)| {
        if nation==read.nation {return None}
        let (_,cost)=quote(ctx,&PlayerCommand::BuyUse{nation,tech})?;
        Some(json!({"nation":nation,"country":name(nation),"tech":tech,"until":right.until,"holder":right.holder,
            "cost":cost.to_string(),"free":right.free.contains(&Giver::Group(company))}))
    }).collect();
    let config = &db.config;
    row["company"] = json!(company);
    if company >= 0 {
        row["cash"] = json!(groups.cash[company as usize].to_string());
        row["currency"] = json!(nodes.continent[groups.node[company as usize] as usize]);
    }
    if read.nation >= 0 {
        row["country"] = json!(name(read.nation));
    }
    row["offers"] = json!(offers);
    row["terms"] =
        json!(TERMS.map(|years| json!({"years":years,"extra":extra_permille(rules,years)})));
    row["weeks"] = json!(WEEKS_PER_YEAR);
    row["turn"] = json!(ctx.turn());
    row["pay"] = json!(rules.pay_a_week.to_string());
    row["upkeep"] = json!(House::upkeep_per_level(config).to_string());
    row["points"] = json!(rules.points_a_week.to_string());
    row["royalty"] = json!(rules.royalty_permille);
    row["trades"] = json!(db.categories.iter().map(|c| &c.key).collect::<Vec<_>>());
    // All money and accumulated work cross the JS boundary as decimal strings.
    for (i, t) in read.techs.iter().enumerate() {
        let node = &mut row["techs"][i];
        node["opens"] = json!(
            t.opens
                .iter()
                .map(|&f| &db.facilities[f as usize].key)
                .collect::<Vec<_>>()
        );
        node["points"] = json!(t.points.to_string());
        node["of"] = json!(t.of.to_string());
        node["worth_a_year"] = json!(t.worth_a_year.to_string());
        for (j, (_, given)) in t.givers.iter().enumerate() {
            node["givers"][j][1] = json!(given.to_string());
        }
    }
    for (i, h) in read.houses.iter().enumerate() {
        row["houses"][i]["given"] = json!(h.given.to_string());
    }
    row
}
