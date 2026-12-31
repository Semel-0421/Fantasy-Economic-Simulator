use fes_sim::{
    SimContext,
    agents::{
        asset_prices::land_price,
        balance_sheet::nation_continent,
        banks::AuctionTable,
        facilities::FacilityTable,
        groups::GroupTable,
        land::LandState,
        licenses::{TRADE_LICENSE_INTERCONTINENTAL, TRADE_LICENSE_INTERNATIONAL},
        policy_system::{POLICY_LICENSE_PRICE, POLICY_LICENSED_GOODS, POLICY_TOLLS},
        private_banks::deposits::{player_accounts, spendable_in},
        ship::PlayerShip,
    },
    commands::{
        CommandResult,
        facility::player_company,
        licenses::{BuyShip, license_player_price},
        places::BuildRoad,
        support::{
            known_good, local_coins, needs_license, nodes, player, player_nation_node, port_check,
            refs,
        },
    },
    world::{NodeBanks, RouteTable, Way},
};
use serde_json::{Value, json};

fn option(label: impl Into<String>, args: Value) -> Value {
    json!({"label":label.into(),"args":args})
}
fn single(enabled: bool, label: String) -> Vec<Value> {
    enabled
        .then(|| option(label, json!({})))
        .into_iter()
        .collect()
}

// All local lots settle on this continent. spendable_in excludes holds and short margin.
fn auction_funds(ctx: &SimContext) -> i64 {
    let r = refs(ctx);
    let continent = r.nodes.continent[player(ctx).node as usize];
    (0..r.banks.nation_count(r.nodes))
        .filter(|&nation| nation_continent(r, nation) == continent)
        .flat_map(|nation| player_accounts(&ctx.world, nation))
        .map(|account| spendable_in(&ctx.world, r, account))
        .fold(local_coins(ctx), i64::saturating_add)
}

pub fn ship_status(ctx: &SimContext) -> Value {
    let cargo = fes_sim::views::cargo(ctx);
    let p = player(ctx);
    let dock = cargo.ship_docked_at;
    let routes = ctx.services.get::<RouteTable>();
    let voyage = cargo.ship_owned
        && dock >= 0
        && p.travel_destination == dock
        && routes.trip(p.node, dock, Some(Way::Water)).is_some();
    let parallel_land = voyage && routes.trip(p.node, dock, Some(Way::Land)).is_some();
    let state = if cargo.ship_owned && dock >= 0 {
        "docked"
    } else if cargo.ship_owned {
        "available"
    } else if !ctx
        .world
        .get::<fes_sim::agents::BankState>()
        .seized_ships
        .is_empty()
    {
        "seized"
    } else {
        "none"
    };
    json!({"state":state,"dock":(cargo.ship_owned && dock >= 0).then_some(dock),"voyage":voyage,"parallelLand":parallel_land})
}

pub fn actions(ctx: &SimContext, free_play: bool) -> Vec<Value> {
    let db = &ctx.services.database;
    let config = &db.config;
    let n = nodes(ctx);
    let banks = ctx.services.get::<NodeBanks>();
    let here = player(ctx).node;
    let nation = player_nation_node(ctx);
    let company = player_company(ctx.world.get::<GroupTable>());
    let land = ctx.world.get::<LandState>();
    let price = land_price(&ctx.world, n, config, here as usize);
    let held = land.player_plots[here as usize];
    let free = land.free(here as usize);
    let plot = format!("한 필지 {price} 코인 · 보유 {held}필지 · 잔여 {free}필지");
    let ship = ctx.world.get::<PlayerShip>();
    let port = port_check(ctx).is_none();
    let resale = config.ship_resale_share.mul_int(config.ship_price);
    let issue = nation >= 0
        && (!n.absorbed()
            || n.is_seat(here)
            || fes_sim::scenario::rules::licences_anywhere(&ctx.services));
    let mut trade = Vec::new();
    if issue {
        for (kind, name, cost) in [
            (
                TRADE_LICENSE_INTERNATIONAL,
                "국가 간",
                config.international_license_price,
            ),
            (
                TRADE_LICENSE_INTERCONTINENTAL,
                "대륙 간",
                config.intercontinental_license_price,
            ),
        ] {
            trade.push(option(
                format!("{name} · {cost} 코인"),
                json!({"kind":kind}),
            ));
        }
    }
    let mut licenses = Vec::new();
    let mut lobby = Vec::new();
    let mut policy_options = |policy: u8, base_good: i32, name: &str| {
        if company >= 0 && nation >= 0 {
            for direction in [1, -1] {
                let change = match (policy, direction) {
                    (POLICY_LICENSED_GOODS, 1) => "추가",
                    (POLICY_LICENSED_GOODS, _) => "해제",
                    (_, 1) => "확대",
                    _ => "축소",
                };
                lobby.push(option(format!("{name} {change}"),json!({"nation":nation,"policy":policy,"direction":direction,"base_good":base_good})));
            }
        }
    };
    for (policy, name) in [
        (POLICY_TOLLS, "통행료"),
        (POLICY_LICENSE_PRICE, "면허 가격"),
    ] {
        policy_options(policy, -1, name);
    }
    // Older scenario snapshots persist option indices, so their unused legacy entries stay hidden in the UI.
    if !free_play {
        policy_options(3, -1, "화폐 발행량");
    }
    for base in 0..db.base_good_count() as i32 {
        let good = base * 4;
        if free_play && !known_good(ctx, good) {
            continue;
        }
        let key = db.goods[good as usize].key();
        let name = key.split('@').next().unwrap_or_default();
        policy_options(POLICY_LICENSED_GOODS, base, &format!("면허 대상 {name}"));
        if issue && needs_license(&ctx.world, n, banks, good, here) {
            let cost = license_player_price(&ctx.world, db, n, banks, base, nation, ctx.turn());
            licenses.push(option(
                format!("품목 {name} · {cost} 코인"),
                json!({"good":good}),
            ));
        }
    }
    let mut roads = Vec::new();
    let routes = ctx.services.get::<RouteTable>();
    for &index in routes.out_of(here as usize) {
        let i = index as usize;
        let destination = routes.to[i];
        if !routes.is_water(i)
            && routes.trip(here, destination, None) == Some(i)
            && matches!(
                fes_sim::commands::Command::validate(&BuildRoad { destination }, ctx),
                CommandResult::Ok
            )
        {
            let Some((cost, staged)) = (BuildRoad { destination }).quote(ctx) else {
                continue;
            };
            let mut road = option(
                format!("{} 방면 · {cost} 코인", n.name_of(destination)),
                json!({"destination":destination}),
            );
            if free_play {
                road["label"] = json!(format!(
                    "{} 방면 · 기준 공사비 {cost} 코인",
                    n.name_of(destination)
                ));
                road["road"] =
                    json!({"estimate":cost.to_string(),"staged":staged,"destination":destination});
            }
            roads.push(road);
        }
    }
    let auctions = ctx.world.get::<AuctionTable>();
    let sites = ctx.world.get::<FacilityTable>();
    let mut bids = Vec::new();
    for i in 0..auctions.count() {
        let facility = auctions.facility[i];
        if sites.node[facility as usize] == here {
            let turn = ctx.turn();
            let reserve = auctions.reserve_at(i, config, turn);
            let own = auctions.player_bid[i].max(0);
            let minimum = reserve.max(own.saturating_add(1));
            let arrears = 0_i64.saturating_sub(sites.cash[facility as usize]).max(0);
            let closes = i64::from(auctions.closes_turn[i]);
            let interval = i64::from(config.auction_cut_weeks);
            let cuts = (i64::from(turn) - closes).max(0) / interval;
            let next_turn = closes + (cuts + 1) * interval;
            let next = i32::try_from(next_turn).ok().and_then(|at| {
                let price = auctions.reserve_at(i, config, at);
                (price < reserve).then(|| json!({"weeks":at-turn,"reserve":price.to_string()}))
            });
            bids.push(json!({
                "label":format!("시설 #{facility} · 최소 {minimum} 코인 · 내 입찰 {own} 코인"),
                "args":{"facility":facility}, "minimum":minimum.to_string(),
                "reserve":reserve.to_string(), "arrears":arrears.to_string(), "next":next
            }));
        }
    }
    let available = (!bids.is_empty()).then(|| auction_funds(ctx).to_string());
    let mut disclosure = Vec::new();
    if company >= 0 {
        for (method, label) in [
            ("FinancingAsOperating", "재무 활동을 영업 활동으로"),
            ("InsuranceReserve", "보험 준비금"),
        ] {
            disclosure.push(option(label, json!({"group":company,"method":method})));
        }
    }
    // Keep the text in saved scenario views stable for replay.
    let weeks = config.road_build_weeks;
    let road_note = if free_play && routes.on_tiles() {
        format!(
            "인접한 육로를 포장합니다. 공사에는 최소 {weeks}주가 걸리며 자재와 인력에 따라 더 걸릴 수 있습니다."
        )
    } else {
        format!("인접한 육로를 포장합니다. 공사 기간은 {weeks}주입니다.")
    };
    let mut ship_choices = single(
        port && !ship.owned,
        format!("선박 정가 · {} 코인", config.ship_price),
    );
    if free_play && let Some(offer) = ship_choices.first_mut() {
        let (price, seized) = BuyShip::offer(ctx);
        let label = if seized {
            "압류선 경매가"
        } else {
            "신조선 가격"
        };
        offer["label"] = json!(format!("{label} · {price} 코인"));
        offer["ship"] = json!({"price":price.to_string(),"seized":seized,
            "continent":fes_sim::commands::support::local_continent(ctx)});
    }
    vec![
        json!({"op":"BuyPlot","title":"토지 매입","note":plot,"options":single(free>0,format!("한 필지 매입 · {price} 코인"))}),
        json!({"op":"SellPlot","title":"토지 매각","note":plot,"options":single(held>0,format!("한 필지 매각 · {price} 코인"))}),
        json!({"op":"BuyLicense","title":"품목 면허 구입","note":"면허 발급지에서 현지 규제 품목의 면허를 1년간 취득하거나 갱신합니다.","options":licenses}),
        json!({"op":"BuyTradeLicense","title":"무역 면허 구입","note":"면허 발급지에서 국외 운송 면허를 1년간 취득하거나 갱신합니다.","options":trade}),
        json!({"op":"BuyShip","title":"선박 구입","note":"항구에서 한 척만 보유할 수 있습니다. 압류선은 가격이 다를 수 있습니다.","options":ship_choices}),
        json!({"op":"SellShip","title":"선박 매각","note":"선박이 정박한 항구에서 매각합니다.","options":single(port&&ship.available_at(here),format!("선박 매각 · {resale} 코인"))}),
        json!({"op":"Lobby","title":"정책 로비","note":"회사 설립 후 현지 정부에 정책 변경을 요청합니다. 비용을 지불해도 변경이 보장되지 않습니다.","options":lobby,"input":{"key":"amount","label":"로비 비용","min":1}}),
        json!({"op":"BuildRoad","title":"도로 포장","note":road_note,"options":roads}),
        json!({"op":"Bid","title":"경매 입찰","note":"낙찰되면 입찰액과 시설의 현금 부족분을 함께 냅니다. 부족분은 마감 전까지 바뀔 수 있습니다.","options":bids,"available":available,"input":{"key":"amount","label":"입찰액","min":1}}),
        json!({"op":"SetDisclosure","title":"공시 조정","note":"회사 설립 후 공시를 조정하면 적발 위험이 있습니다. 0 실버를 입력하면 해제합니다.","options":disclosure,"input":{"key":"amount","label":"조정액","min":0}}),
    ]
}
