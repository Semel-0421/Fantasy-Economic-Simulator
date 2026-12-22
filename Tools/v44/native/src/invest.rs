use fes_sim::{
    SimContext,
    agents::{
        asset_prices::venture_price,
        groups::GroupTable,
        purses::PurseState,
        securities::{AssetMarkets, VentureTable},
        ventures::household_shares,
    },
    commands::{
        CommandResult,
        player_command::PlayerCommand as P,
        support::{branch, nodes, player},
    },
    views,
    world::NodeBanks,
};
use serde_json::{Value, json};

pub fn actions(ctx: &SimContext) -> Vec<Value> {
    let valid = |cmd: P| matches!(cmd.into_command().validate(ctx), CommandResult::Ok);
    let mut bonds = vec![];
    let mut sales = vec![];
    if let Ok(n) = branch(ctx) {
        let groups = ctx.world.get::<GroupTable>();
        let purses = ctx.world.get::<PurseState>();
        let purse = views::purse(ctx);
        let local = (0..groups.count()).filter(|&i| {
            groups.is_player[i] == 0 && purses.node_float[groups.node[i] as usize] == n as i32
        });
        for issuer in std::iter::once(!(n as i32)).chain(local.map(|i| i as i32)) {
            let held: i64 = purse
                .bonds
                .iter()
                .filter(|b| b.0 == issuer)
                .map(|b| b.1)
                .sum();
            let name = if issuer < 0 {
                format!("국채 #{}", n)
            } else {
                format!("상단 #{} 회사채", issuer)
            };
            let opt =
                json!({"label":format!("{name} · 보유 액면 {held}"),"args":{"issuer":issuer}});
            if valid(P::BuyBond { issuer, amount: 1 }) {
                bonds.push(opt.clone());
            }
            if held > 0 {
                sales.push(opt);
            }
        }
    }
    let cfg = &ctx.services.database.config;
    let mut buy = [vec![], vec![]];
    let mut sell = [vec![], vec![]];
    let mut shorts = vec![];
    let mut covers = vec![];
    let positions = views::shares(ctx).shorts;
    let mut list = |venture: bool, asset: i32, price: i64, held: i32, room: i32| {
        let name = if venture { "선단" } else { "시설" };
        let label = format!("{name} #{asset} · 주당 {price} · 보유 {held}주");
        let args = if venture {
            json!({"venture":asset})
        } else {
            json!({"facility":asset})
        };
        if room > 0 {
            buy[venture as usize]
                .push(json!({"label":format!("{label} · 매물 {room}주"),"args":args}));
        }
        if held > 0 {
            sell[venture as usize].push(json!({"label":label,"args":args}));
        }
        let args = json!({"venture":venture,"asset":asset});
        if valid(P::SellShort {
            venture,
            asset,
            count: 1,
        }) {
            shorts.push(json!({"label":label,"args":args}));
        }
        if let Some((h, _)) = positions
            .iter()
            .find(|(h, _)| h.venture == venture && h.asset == asset)
        {
            covers.push(json!({"label":format!("{label} · 미상환 {}주",h.count),"args":args}));
        }
    };
    for f in views::exchange(ctx) {
        list(false, f.facility, f.price, f.held, f.room);
    }
    let p = player(ctx);
    if !p.is_travelling() {
        let markets = ctx.world.get::<AssetMarkets>();
        let v = ctx.world.get::<VentureTable>();
        for i in 0..v.count() {
            if markets.exchange_node(nodes(ctx), ctx.services.get::<NodeBanks>(), v.continent[i])
                == p.node
            {
                list(
                    true,
                    i as i32,
                    venture_price(&ctx.world, cfg, i),
                    v.player_shares[i],
                    household_shares(&ctx.world, cfg, i),
                );
            }
        }
    }
    let licences: Vec<_> = [(0, "시설 주식"), (2, "선단 주식")]
        .into_iter()
        .filter(|&(kind, _)| valid(P::BuyShortLicence { kind }))
        .map(|(kind, label)| json!({"label":label,"args":{"kind":kind}}))
        .collect();
    let action = |op: &str, title: &str, note: &str, options: &[Value]| {
        let input = if op.ends_with("Bond") {
            json!({"key":"amount","label":"액면 금액","min":1})
        } else {
            json!({"key":"count","label":"수량(주)","min":1})
        };
        json!({"op":op,"title":title,"note":note,"options":options,"input":input})
    };
    vec![
        action(
            "BuyBond",
            "채권 매수",
            "현지 은행에서 발행 여력이 있는 채권을 현금으로 매수합니다.",
            &bonds,
        ),
        action(
            "SellBond",
            "채권 매도",
            "현지 은행에서 매수 제안이 있어야 매도할 수 있습니다.",
            &sales,
        ),
        action(
            "BuyShare",
            "시설 주식 매수",
            "현지 은행에서 거래합니다. 매물과 현금을 확인하세요.",
            &buy[0],
        ),
        action(
            "SellShare",
            "시설 주식 매도",
            "상단의 현금이 부족하면 매도할 수 없습니다.",
            &sell[0],
        ),
        json!({"op":"BuyShortLicence","title":"공매도 면허 구입","note":format!("첫 거래 후 {}주 · 최소 예금 {} · 비용 {}",cfg.short_licence_weeks,cfg.short_licence_deposit,cfg.short_licence_fee),"options":licences}),
        action(
            "SellShort",
            "공매도",
            "면허와 예금 증거금이 필요합니다. 주가가 오르면 손실이 발생합니다.",
            &shorts,
        ),
        action(
            "CoverShort",
            "공매도 상환",
            "예금으로 주식을 다시 사서 빌린 주식을 갚습니다.",
            &covers,
        ),
        action(
            "BuyVentureShare",
            "선단 주식 매수",
            "대륙 거래소에서 거래합니다. 매물과 현금을 확인하세요.",
            &buy[1],
        ),
        action(
            "SellVentureShare",
            "선단 주식 매도",
            "대륙 거래소에서 보유한 수량까지 매도할 수 있습니다.",
            &sell[1],
        ),
    ]
}
