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
