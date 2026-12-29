//! Local services, using player holdings and command validation for availability.
use fes_sim::{
    SimContext,
    agents::{
        cargo::{CargoTable, guild_hall_holder},
        groups::{GroupTable, GuildMembershipTable, KIND_GUILD},
        regional_guilds::{guild_region, halls_of},
    },
    commands::{
        Command, CommandResult,
        bank::{BankTransfer, TakeLoan},
        places::{JoinGuild, MoveGuildHallCargo},
        support::{branch, local_coins, local_continent, nodes, player},
        trade::{ConsignGoods, WithdrawConsignment},
    },
    views,
    world::NodeBanks,
};
use serde_json::{Value, json};

pub fn actions(ctx: &SimContext) -> Vec<Value> {
    let p = player(ctx);
    let db = &ctx.services.database;
    let cfg = &db.config;
    let cash = local_coins(ctx);
    let cart = views::cargo(ctx).cart;
    let valid = |cmd: &dyn Command| matches!(cmd.validate(ctx), CommandResult::Ok);
    let item = |g: i32| db.goods[g as usize].key().to_string();
    let mut consign = vec![];
    let mut withdraw = vec![];
    for &(good, q) in &cart {
        if valid(&ConsignGoods { good, quantity: 1 }) {
            consign
                .push(json!({"label":format!("{} · 수레 {q}개",item(good)),"args":{"good":good}}));
        }
    }
    for c in views::consignments(ctx) {
        if c.market == p.node
            && c.available > 0
            && valid(&WithdrawConsignment {
                good: c.good,
                quantity: 1,
            })
        {
            withdraw.push(json!({"label":format!("{} · 회수 가능 {}개 · 담보 {}개",item(c.good),c.available,c.pledged),"args":{"good":c.good}}));
        }
    }
    let groups = ctx.world.get::<GroupTable>();
    let members = ctx.world.get::<GuildMembershipTable>();
    let cargo = ctx.world.get::<CargoTable>();
    let mut join = vec![];
    let mut hall = vec![];
    let region = guild_region(nodes(ctx), p.node);
    for i in 0..groups.count() {
        if groups.kind[i] != KIND_GUILD || groups.node[i] != region || p.is_travelling() {
            continue;
        }
        let guild = i as i32;
        let active = members.is_member(guild, ctx.turn());
        let status = members.find(guild).filter(|_| active).map_or_else(
            || "가입".to_string(),
            |r| format!("갱신 · {}주 차 만료", members.expires_turn[r] + 1),
        );
        if valid(&JoinGuild { guild }) {
            join.push(json!({"label":format!("길드 {guild} · {status}"),"args":{"guild":guild}}));
        }
        if !active || !halls_of(nodes(ctx), guild, groups).contains(&p.node) {
            continue;
        }
        for good in 0..db.goods.len() as i32 {
            for (to_hall, q, direction) in [
                (
                    true,
                    cargo.quantity_of(fes_sim::agents::cargo::PLAYER_CART, good),
                    "맡기기",
                ),
                (
                    false,
                    cargo.quantity_of(guild_hall_holder(p.node), good),
                    "찾기",
                ),
            ] {
                if q > 0
                    && valid(&MoveGuildHallCargo {
                        guild,
                        good,
                        quantity: 1,
                        to_hall,
                    })
                {
                    hall.push(json!({"label":format!("길드 {guild} · {direction} · {} {q}개",item(good)),"args":{"guild":guild,"good":good,"to_hall":to_hall}}));
                }
            }
        }
    }
    let purse = views::purse(ctx);
    let mut transfer = vec![];
    let mut borrow = vec![];
    let mut repay = vec![];
    let mut account = "은행 지점에서 이용할 수 있습니다.".to_string();
    if let Ok(n) = branch(ctx) {
        let deposit = purse.deposits[n];
        account = format!("현금 {cash} · 예금 {deposit}");
        if valid(&BankTransfer { amount: 1 }) {
            transfer.push(json!({"label":format!("입금 · 현금 {cash}"),"args":{}}));
        }
        if valid(&BankTransfer { amount: -1 }) {
            transfer
                .push(json!({"label":format!("출금 · 예금 {deposit}"),"negative":true,"args":{}}));
        }
        if let Some(l) = purse.loans.iter().find(|l| l.lender == n as i32) {
            account.push_str(&format!(
                " · 대출 잔액 {} · 주당 {} · 납부 예정액 {} · 연체 {}주",
                l.balance, l.weekly_payment, l.due, l.overdue_weeks
            ));
            if cash > 0 {
                repay.push(
                    json!({"label":format!("상환 · 잔액 {}",l.balance),"args":{"lender":l.lender}}),
                );
            }
        } else if valid(&TakeLoan {
            lender: n as i32,
            amount: 1,
        }) {
            borrow.push(json!({"label":format!("신규 대출 · {}주 분할 상환",cfg.loan_term_weeks),"args":{"lender":n}}));
        }
    }
    let mut exchange = vec![];
    if !p.is_travelling()
        && ctx
            .services
            .get::<NodeBanks>()
            .is_international_bank(nodes(ctx), p.node)
    {
        let local = local_continent(ctx);
        for (from, &balance) in p.coins.iter().enumerate() {
            for to in 0..p.coins.len() {
                if balance > 0 && from != to && (from == local || to == local) {
                    exchange.push(json!({"label":format!("대륙 {from} → 대륙 {to} · 보유 {balance}"),"args":{"from_continent":from,"to_continent":to}}));
                }
            }
        }
    }
    let quantity = json!({"key":"quantity","label":"수량","min":1});
    let amount = json!({"key":"amount","label":"금액","min":1});
    vec![
        json!({"op":"ConsignGoods","title":"판매 위탁","note":"판매 후 정산됩니다. 시장 여유에 따라 일부만 맡길 수 있습니다.","options":consign,"input":quantity}),
        json!({"op":"WithdrawConsignment","title":"위탁품 회수","note":"담보 물품은 회수할 수 없습니다. 수레 여유 공간을 확인하세요.","options":withdraw,"input":quantity}),
        json!({"op":"JoinGuild","title":"길드 가입·갱신","note":format!("1년 회비 {} · 현금 {cash}",cfg.guild_fee),"options":join}),
        json!({"op":"MoveGuildHallCargo","title":"길드 창고 이용","note":"현지 길드 회원만 이용할 수 있습니다. 적재 한도에 따라 일부만 이동합니다.","options":hall,"input":quantity}),
        json!({"op":"BankTransfer","title":"예금 입출금","note":format!("{account} · 증거금과 은행 사정에 따라 출금이 제한됩니다."),"options":transfer,"input":amount}),
        json!({"op":"Exchange","title":"환전","note":format!("국제은행에서 현지 통화와 교환합니다. 환산액 10,000당 수수료 {}",cfg.exchange_fee.mul_int(10000)),"options":exchange,"input":amount}),
        json!({"op":"TakeLoan","title":"대출 신청","note":format!("{account} · 이자가 포함된 금액을 {}주 동안 갚습니다. 담보와 은행 사정에 따라 제한됩니다.",cfg.loan_term_weeks),"options":borrow,"input":amount}),
        json!({"op":"RepayLoan","title":"대출 상환","note":account,"options":repay,"input":amount}),
    ]
}
