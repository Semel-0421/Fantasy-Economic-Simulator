//! Read-only projections. Keep money as decimal strings across the JS boundary.
use fes_data::WorldLevel;
use fes_sim::{
    SimContext,
    stats::{
        aggregate::Scope,
        news::ArticleKind::{EraEntered, NodeFinished, PatentKept, RightSold},
        office::{Period, Table, office_table},
        visibility::EconomicActor,
    },
    views,
    world::{NodeBanks, NodeTable},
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
            let mut article = json!({"continent":issue.continent,"week":issue.turn+1,"paper":format!("{:?}",issue.paper),"subject":a.subject,"kind":format!("{:?}",a.kind),"tone":a.tone});
            if matches!(a.kind, NodeFinished | EraEntered | PatentKept | RightSold) {
                article["nation"] = json!(a.nation);
            }
            news.push(article);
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
    json!({"reports":reports,"economy":economy,"news":news,"history":history,
        "routes":routes})
}

// Keep the actual next start out of the wire data until the forecast is public.
pub(crate) fn local_harvest(ctx: &SimContext) -> Vec<Value> {
    let here = views::purse(ctx);
    if here.on_the_road {
        return Vec::new();
    }
    let reports = views::forecast_view(ctx, here.node);
    let goods = &ctx.services.database.goods;
    views::calendar_view(ctx, here.node)
        .into_iter()
        .filter_map(|crop| {
            let item = goods.iter().find(|g| g.id.base_index() == crop.good)?;
            let forecast = reports.iter().find(|f| f.good == crop.good).map(
                |f| json!({"shift":f.shift, "band":f.band, "drought":f.drought, "bumper":f.bumper}),
            );
            Some(json!({
                "key":item.base_key, "startWeek":crop.start_week + 1,
                "length":crop.length, "active":crop.in_season, "forecast":forecast
            }))
        })
        .collect()
}

/// Read the public standing for one nation only when its ladder is opened.
pub fn splendour(ctx: &SimContext, payload: &Value) -> Result<Value, &'static str> {
    use fes_sim::agents::splendour::Host;
    const INVALID: &str = "국가를 확인하세요.";
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let count = banks.nation_count(nodes);
    let fields = payload.as_object().ok_or(INVALID)?;
    let nation = match fields.get("nation") {
        None if fields.is_empty() => banks.nation_of(nodes, views::purse(ctx).node).max(0),
        Some(id) if fields.len() == 1 => id
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(INVALID)?,
        _ => return Err(INVALID),
    };
    if !(0..count).contains(&nation) {
        return Err(INVALID);
    }
    let nations: Vec<_> = (0..count)
        .map(|i| nodes.name_of(banks.nation_node(nodes, i)))
        .collect();
    let name = |host| match host {
        Host::House(node) => json!({"house":nodes.name_of(node)}),
        Host::Owner(group) => json!({"owner":group}),
        Host::Place(node) => json!({"place":nodes.name_of(node)}),
        Host::Player(id) => json!({"player":id}),
    };
    let rows:Vec<_>=views::ladder(&ctx.world,&ctx.services,nation).into_iter().map(|r|{
        json!({"host":name(r.host),"figure":r.figure.to_string(),"buildings":r.buildings.to_string(),
            "share":r.share_permille,"rival":r.rival.map(name),"missing":r.missing.to_string()})
    }).collect();
    Ok(json!({"nation":nation,"nations":nations,"rows":rows}))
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
    let mut reports: Vec<_> = scopes
        .into_iter()
        .filter(|(_, _, node)| node.is_none_or(|id| id >= 0))
        .map(|(kind, scope, node)| {
            let calendar = views::macro_calendar(ctx, scope);
            let (quarters, years) = calendar.split_at(calendar.partition_point(|p| p.quarter != 0));
            let releases: Vec<_> = quarters
                .iter()
                .rev()
                .chain(years.iter().rev())
                .filter(|p| p.status == views::MacroStatus::Released)
                .filter_map(|p| {
                    let period = if p.quarter == 0 {
                        Period::Year(p.year)
                    } else {
                        Period::Quarter(p.year, p.quarter)
                    };
                    views::macro_release(ctx, scope, period)
                })
                .collect();
            json!({"kind":kind,"name":node.map(|id| nodes.name_of(id)),"releases":releases,"calendar":calendar})
        })
        .collect();
    let last = ctx.services.database.last_era();
    if last > 1 {
        let banks = ctx.services.get::<NodeBanks>();
        let nations: Vec<_> = (0..banks.nation_count(nodes))
            .map(|n| {
                let id = banks.nation_node(nodes, n);
                json!({"name":nodes.name_of(id),"currency":nodes.continent[id as usize]})
            })
            .collect();
        let eras = views::era_statistics(ctx);
        let royalties: Vec<_> = eras
            .royalties
            .iter()
            .map(|r| {
                json!({"nation":r.nation,"year":r.year,
                    "royalties_got":r.royalties_got.to_string(),"royalties_paid":r.royalties_paid.to_string()})
            })
            .collect();
        // World is always the first scope. Fetch annual data only on opening the office.
        reports[0]["eras"] = json!({"local":banks.nation_of(nodes,purse.node).max(0),"last":last,
            "nations":nations,"curve":eras.curve,"royalties":royalties});
    }
    Value::Array(reports)
}
