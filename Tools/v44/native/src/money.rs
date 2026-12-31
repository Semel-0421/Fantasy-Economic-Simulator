//! Public money figures and the trade bank's hoard counter.
use fes_sim::{SimContext, views};
use serde_json::{Value, json};

pub fn view(ctx: &SimContext) -> Value {
    let purse = views::purse(ctx);
    let continent = purse.local_continent;
    let coinage = views::coinage(ctx);
    let metals = views::metals(ctx);
    let credibility = views::credibility(ctx);
    let supply = coinage.continents.iter().find(|c| c.continent == continent);
    let standard = credibility
        .continents
        .iter()
        .find(|c| c.continent == continent);
    let nations: Vec<_> = coinage.nations.iter().filter(|n| n.continent == continent).map(|n| {
        let credit = credibility.nations.iter().find(|c| c.nation == n.nation);
        let metal = metals.nations.iter().find(|m| m.nation == n.nation);
        json!({"nation":n.nation,"solith":n.bullion_solith.to_string(),"argen":n.bullion_argen.to_string(),
            "bullionTarget":n.bullion_target.to_string(),"minted":n.minted_coins.to_string(),
            "mintGain":metal.map(|m| m.mint_gain.to_string()),"spentOnMetal":metal.map(|m| m.spent_on_metal.to_string()),
            "credit":credit.map(|c| json!({"fineness":c.fineness,"coinBps":c.coin.mul_int(10_000),"fiscalBps":c.fiscal.mul_int(10_000),
              "bonusBps":c.bonus.mul_int(10_000),"debased":c.debased_this_year,"recoining":c.recoining,
              "paused":c.recoinage_paused,"emergency":c.emergency_kind,"emergencyYear":c.emergency_year}))})
    }).collect();
    json!({"continent":continent,"cash":purse.coins.get(continent as usize).map(ToString::to_string),
        "supply":supply.map(|c| json!({"target":c.path_target.to_string(),"circulating":c.coin_supply.to_string(),"gap":c.gap.to_string(),
            "issued":c.issued.iter().map(|r| json!({"issuer":r.issuer,"fineness":r.fineness,"amount":r.coins.to_string()})).collect::<Vec<_>>()})),
        "standard":standard.map(|c| json!({"issuer":c.standard_issuer,"fineness":c.standard_fineness,"qualityBps":c.quality.mul_int(10_000),
            "trustBps":c.trust.mul_int(10_000),"premiumBps":c.standard_premium.mul_int(10_000),"risk":c.risk_markup,"overPath":c.over_path.to_string()})),
        "nations":nations,"feePermille":credibility.hoard_fee_permille,"riskPermille":credibility.risk_permille,
        "hoardCounter":credibility.hoard_counter.map(|c| json!({"bank":c.bank,"nation":c.nation,
            "saleLimit":c.sale_limit.to_string(),"sold":c.sold.to_string(),"left":c.left.to_string()})),
        "hoards":credibility.player_hoards.iter().map(|h| json!({"continent":h.continent,"issuer":h.issuer,"fineness":h.fineness,
            "amount":h.coins.to_string(),"value":h.value.to_string(),"saleFee":h.sale_fee.to_string(),"premiumBps":h.premium.mul_int(10_000)})).collect::<Vec<_>>()})
}

pub fn actions(money: &Value, _here: &views::BankHere) -> [Value; 2] {
    let mut buy = vec![];
    let mut sell = vec![];
    let standard = &money["standard"];
    if let Some(bank) = money["hoardCounter"]["bank"]
        .as_i64()
        .filter(|_| !standard.is_null())
    {
        let issuer = standard["issuer"].as_i64().unwrap();
        let fineness = standard["fineness"].as_i64().unwrap();
        buy.push(json!({"label":format!("표준 주화 · 국가 {issuer} · 순도 {fineness}‰"),"args":{"bank":bank}}));
        for h in money["hoards"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h["continent"] == money["continent"])
        {
            sell.push(json!({"label":format!("국가 {} · 순도 {}‰ · 비축 {} 코인",h["issuer"],h["fineness"],h["amount"].as_str().unwrap()),
                "args":{"bank":bank,"issuer":h["issuer"],"fineness":h["fineness"]}}));
        }
    }
    let input = json!({"key":"amount","label":"비축 액면","min":1});
    let note = "무역은행 지점에서 거래합니다. 비축 주화에는 이자가 붙지 않습니다.";
    [
        json!({"op":"BuyHoard","title":"주화 비축 매수","note":note,"options":buy,"input":input}),
        json!({"op":"SellHoard","title":"주화 비축 매도","note":note,"options":sell,"input":input}),
    ]
}

pub(crate) fn fiscal_report(ctx: &SimContext) -> Value {
    use fes_sim::world::{NodeBanks, NodeTable};

    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let nations: Vec<_> = views::fiscal(ctx)
        .nations
        .into_iter()
        .map(|n| {
            let node = banks.nation_node(nodes, n.nation);
            json!({
                "nation": n.nation, "continent": nodes.continent[node as usize],
                "fund_now": n.fund_now.to_string(), "crown_now": n.crown_now.to_string(),
                "behind_now": n.behind_now,
                "published": (n.published.year >= 0).then(|| crate::insights::exact(n.published))
            })
        })
        .collect();
    json!({"kind":"fiscal", "week":ctx.turn()+1, "nations":nations})
}

pub(crate) fn finance_report(ctx: &SimContext) -> Value {
    use fes_sim::{
        clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR},
        stats::{aggregate::Scope, office::Period},
        world::{NodeBanks, NodeTable},
    };

    let statement = views::statement(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let released = |period| {
        views::macro_period(ctx, Scope::World, period).is_some_and(|p| {
            matches!(
                p.status,
                views::MacroStatus::Released | views::MacroStatus::NoFigures
            )
        })
    };
    let year = statement.published_year + 1;
    let published_year = (year > 0 && released(Period::Year(year))).then_some(year);
    let nations: Vec<_> = (0..banks.nation_count(nodes))
        .map(|nation| {
            let i = nation as usize;
            let node = banks.nation_node(nodes, nation);
            let read = |values: &[i64], index| {
                published_year.and_then(|_| values.get(index).map(ToString::to_string))
            };
            json!({
                "nation": nation, "continent": nodes.continent[node as usize],
                "total": read(&statement.nation_total, i),
                "reserveRatio": read(&statement.reserve_ratio, i),
                "loanRate": read(&statement.loan_rate, i),
                "lenders": (i*3..i*3+3).map(|k| read(&statement.lender_lent,k)).collect::<Vec<_>>(),
                "deposits": read(&statement.term_deposits, i),
                "fund": read(&statement.fund_value, i),
                "capital": read(&statement.bank_capital, i)
            })
        })
        .collect();
    let continents: Vec<_> = (0..nodes.continent_count())
        .map(|continent| {
            let i = continent as usize;
            let read = |values: &[i64]| {
                published_year.and_then(|_| values.get(i).map(ToString::to_string))
            };
            json!({
                "continent": continent, "total": read(&statement.continent_total),
                "priceIndex": read(&statement.price_index), "inflation": read(&statement.inflation)
            })
        })
        .collect();
    let records: Vec<_> = statement
        .records
        .into_iter()
        .rev()
        .filter(|(turn, _)| {
            let year = turn / WEEKS_PER_YEAR + 1;
            let quarter = (turn % WEEKS_PER_YEAR / WEEKS_PER_QUARTER + 1) as u8;
            released(Period::Quarter(year, quarter))
        })
        .map(|(turn, amounts)| {
            let totals: Vec<_> = amounts.iter().map(ToString::to_string).collect();
            json!({"week": turn+1, "totals": totals})
        })
        .collect();
    json!({"kind":"finance", "publishedYear":published_year, "nations":nations,
        "continents":continents, "records":records})
}

pub(crate) fn credit_report(ctx: &SimContext) -> Value {
    json!({"kind":"credit", "week":ctx.turn()+1, "year":ctx.clock().year(),
        "nations":crate::insights::exact(views::credibility(ctx).nations)})
}

pub(crate) fn metals_report(ctx: &SimContext) -> Value {
    let report = views::metals(ctx);
    json!({
        "kind": "metals", "year": ctx.clock().year(), "week": ctx.turn()+1,
        "nations": crate::insights::exact(report.nations),
        "continents": crate::insights::exact(report.continents),
        "world": crate::insights::exact(report.world)
    })
}
