//! Read-only projections. Keep money as decimal strings across the JS boundary.
use fes_data::WorldLevel;
use fes_sim::{
    SimContext,
    stats::{
        aggregate::Scope,
        office::{Period, Table, office_table},
        visibility::EconomicActor,
    },
    views,
    world::NodeTable,
};
use serde_json::{Value, json};

pub fn view(ctx: &SimContext) -> Value {
    let nodes = ctx.services.get::<NodeTable>();
    let mut reports = Vec::new();
    let mut economy = Vec::new();
    for filing in views::company_filings(ctx) {
        for (annual, report) in [(false, filing.quarterly), (true, filing.annual)] {
            if let Some(s) = report {
                reports.push(json!({"group":filing.group,"owned":filing.owned,"year":s.year,"quarter":if annual {0}else{s.quarter},"cash":s.balance.cash.to_string(),"loans":s.balance.loans.to_string(),"bonds":s.balance.bonds.to_string()}));
            }
        }
        if filing.owned {
            let actor = EconomicActor::Group(filing.group as i32);
            let history = &ctx.world.stats_history;
            for obs in history
                .quarters
                .iter()
                .rev()
                .chain(history.yearly.iter().rev())
            {
                let period = if obs.quarter == 0 {
                    Period::Year(obs.year)
                } else {
                    Period::Quarter(obs.year, obs.quarter)
                };
                for &scope in obs.by_scope.keys() {
                    let Scope::Region(id) = scope else { continue };
                    if let Some(table) = office_table(ctx, actor, scope, period, Table::Employment)
                    {
                        for (metric, values) in table.rows {
                            if let Some(amount) = values.first() {
                                economy.push(json!({"group":filing.group,"region":nodes.name_of(id),"year":obs.year,"quarter":obs.quarter,"metric":metric,"amount":amount.to_string()}));
                            }
                        }
                    }
                }
            }
        }
    }
    let mut news = Vec::new();
    for issue in views::newspapers(ctx) {
        for a in issue.articles {
            news.push(json!({"continent":issue.continent,"week":issue.turn+1,"paper":format!("{:?}",issue.paper),"subject":a.subject,"kind":format!("{:?}",a.kind),"tone":a.tone}));
        }
    }
    let history: Vec<_> = views::chronicle(ctx)
        .into_iter()
        .map(|e| json!({"kind":e.kind,"place":e.place,"turn":e.turn}))
        .collect();
    let routes: Vec<_> = views::caravans(ctx)
        .into_iter()
        .map(|r| json!({"from":r.from,"to":r.to,"arrival":r.arrival_turn+1}))
        .collect();
    json!({"reports":reports,"economy":economy,"news":news,"history":history,"routes":routes})
}

pub fn macro_reports(ctx: &SimContext) -> Value {
    let nodes = ctx.services.get::<NodeTable>();
    let purse = views::purse(ctx);
    let continent = nodes.ancestor_at(purse.node, WorldLevel::Continent);
    let nation = nodes.ancestor_at(purse.node, WorldLevel::Nation);
    let region = nodes.ancestor_at(purse.node, WorldLevel::Region);
    let scopes = [
        ("world", Scope::World, None),
        (
            "continent",
            Scope::Continent(purse.local_continent),
            Some(continent),
        ),
        ("nation", Scope::Nation(nation), Some(nation)),
        ("region", Scope::Region(region), Some(region)),
    ];
    let history = &ctx.world.stats_history;
    let reports = scopes
        .into_iter()
        .filter(|(_, _, node)| node.is_none_or(|id| id >= 0))
        .filter_map(|(kind, scope, node)| {
            let releases: Vec<_> = history
                .quarters
                .iter()
                .rev()
                .chain(history.yearly.iter().rev())
                .filter_map(|obs| {
                    let period = if obs.quarter == 0 {
                        Period::Year(obs.year)
                    } else {
                        Period::Quarter(obs.year, obs.quarter)
                    };
                    views::macro_release(ctx, scope, period)
                })
                .collect();
            // A closed observation only supplies a candidate period. The macro view checks publication.
            (!releases.is_empty()).then(
                || json!({"kind":kind,"name":node.map(|id| nodes.name_of(id)),"releases":releases}),
            )
        })
        .collect();
    Value::Array(reports)
}
