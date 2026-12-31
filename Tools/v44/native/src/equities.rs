use fes_sim::{
    PlayerCommand, SimContext,
    agents::{
        AssetMarkets, GroupTable,
        companies::{Companies, CompanyKind, CompanyState},
        purses::PurseState,
        trade_place::{TradePlace, trade_place},
    },
    stats::Account,
    views::{self, CompanyView},
};
use serde_json::{Value, json};

pub(crate) fn held(ctx: &SimContext, company: i32) -> i64 {
    CompanyView::of(ctx, company).map_or(0, |firm| player_shares(&firm))
}

fn player_shares(firm: &CompanyView) -> i64 {
    firm.owners
        .iter()
        .find(|owner| matches!(owner.holder, Account::Player(_)))
        .map_or(0, |owner| owner.amount)
}

fn listing_continent(ctx: &SimContext, node: i32) -> Option<i32> {
    let purses = ctx.world.get::<PurseState>();
    let nation = *purses.node_float.get(usize::try_from(node).ok()?)?;
    ctx.world
        .get::<AssetMarkets>()
        .nation_continent
        .get(usize::try_from(nation).ok()?)
        .copied()
}

pub fn companies(ctx: &SimContext) -> Value {
    let purse = views::purse(ctx);
    let rows = ctx.world.get::<Companies>().iter().filter_map(|(company, _)| {
        let firm = CompanyView::of(ctx, company)?;
        let continent = listing_continent(ctx, firm.node)?;
        let held = player_shares(&firm);
        let bond_face: i64 = purse.bonds.iter().filter(|(issuer, _)| *issuer == company).map(|(_, face)| face).sum();
        let venue = firm.price.is_some() && trade_place(ctx, continent).is_ok();
        if !(venue || held > 0 || bond_face > 0 || (!purse.on_the_road && firm.node == purse.node)) {
            return None;
        }
        let owners: Vec<_> = firm.owners.iter().map(|owner| json!({
            "holder":owner.holder,"amount":owner.amount.to_string(),"permille":owner.permille
        })).collect();
        Some(json!({
            "company":company,"node":firm.node,"continent":continent,"kind":firm.kind,
            "state":firm.state,"owners":owners,"price":firm.price.map(|price| price.to_string()),
            "held":held.to_string(),"bondFace":bond_face.to_string(),"venue":venue
        }))
    });
    Value::Array(rows.collect())
}

pub(crate) fn options(ctx: &SimContext) -> [Vec<Value>; 2] {
    let mut buy = Vec::new();
    let mut sell = Vec::new();
    let groups = ctx.world.get::<GroupTable>();
    for (company, entry) in ctx.world.get::<Companies>().iter() {
        if entry.kind != CompanyKind::JointStock || entry.state != CompanyState::Open {
            continue;
        }
        let Some(continent) = listing_continent(ctx, groups.node[company as usize]) else {
            continue;
        };
        let venue = match trade_place(ctx, continent) {
            Ok(TradePlace::Local) => 1,
            Ok(TradePlace::Unified { .. }) => 2,
            Err(_) => continue,
        };
        let Some(firm) = CompanyView::of(ctx, company) else {
            continue;
        };
        let Some(price) = firm.price else {
            continue;
        };
        let held = player_shares(&firm);
        let option = json!({
            "label":format!("상회 #{company} · 주당 {price} · 보유 {held}주"),
            "args":{"company":company},
            "price":price.to_string(),"held":held.to_string(),"continent":continent,"tradable":venue
        });
        if (PlayerCommand::BuyCompanyShare { company, count: 1 })
            .into_command()
            .validate(ctx)
            .reject()
            .is_none()
        {
            buy.push(option.clone());
        }
        if (PlayerCommand::SellCompanyShare { company, count: 1 })
            .into_command()
            .validate(ctx)
            .reject()
            .is_none()
        {
            sell.push(option);
        }
    }
    [buy, sell]
}
