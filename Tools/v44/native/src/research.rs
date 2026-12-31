//! Player-facing research, quoted in the currency of the company.
use fes_sim::{
    PlayerCommand, SimContext,
    agents::{
        GroupTable,
        facilities::{FacilityTable, OWNER_PLAYER},
        research::{Giver, House, Research, TERMS, extra_permille, may_use},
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
    let research = ctx.world.get::<Research>();
    let patent = &research.rights;
    let sites = ctx.world.get::<FacilityTable>();
    let workshops: Vec<_> = (0..sites.count())
        .filter(|&f| {
            company >= 0
                && sites.owner[f] == OWNER_PLAYER
                && sites.group[f] == company
                && sites.level[f] > 0
        })
        .collect();
    let mut row = json!(read);
    let name = |nation| nodes.name_of(banks.nation_node(nodes, nation));
    // A home patent can cover workshops where the local nation has not finished the tech.
    let offers: Vec<_> = patent.rows.iter().filter_map(|(&(nation,tech),right)| {
        let (cash,cost) = quote(ctx,&PlayerCommand::BuyUse{nation,tech})?;
        Some(json!({
            "nation":nation,"country":name(nation),"tech":tech,"until":right.until,"holder":right.holder,
            "cost":cost.to_string(),"affordable":cash>=cost,"free":right.free.contains(&Giver::Group(company))
        }))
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
    for (i, n) in read.nations.iter().enumerate() {
        row["nations"][i]["country"] = json!(name(n.nation));
    }
    // All money and accumulated work cross the JS boundary as decimal strings.
    for (i, t) in read.techs.iter().enumerate() {
        let node = &mut row["techs"][i];
        if let Some(&nation) = patent.abroad.get(&(company, t.tech)) {
            let right = patent.rows.get(&(nation, t.tech));
            node["licence"] = json!({
                "country":name(nation),"holder":right.map(|r| r.holder),"until":right.map(|r| r.until)
            });
        }
        node["workshops"] = Value::Array(workshops.iter().filter_map(|&f| {
            let def = &db.facilities[sites.def_index[f] as usize];
            let method = db.method_of(def, t.tech)?;
            let nation = banks.nation_of(nodes, sites.node[f]);
            Some(json!({
                "id":f,"place":nodes.name_of(sites.node[f]),"running":sites.method[f] == method.era,
                "local":research.tree.finished(nation,t.tech),
                "usable":may_use(&ctx.world,company,nation,def,t.tech).is_some()
            }))
        }).collect());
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
