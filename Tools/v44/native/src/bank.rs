//! Private bank orders are selected from the session's snapshot, never from client arguments.
use crate::session::Refusal;
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation,
    agents::{
        asset_prices::{PLAYER_HOLDER, households_holder},
        balance_sheet::{margin_shortfall, nation_continent},
        banks::MarginState,
        groups::KIND_POSTAL_BANK,
        private_banks::{
            BankPolicy, PrivateBanks,
            deposits::MAIN_NATIONAL,
            fund::{FundTable, fund_bank, fund_holder},
            shares::{HOLDER_TREASURY, controller_is_player},
        },
        share_capital::ShareCapital,
        trade_place::{TradePlace, trade_place},
    },
    commands::support::{local_coins, player_has_company, refs},
    views::{self, BankHere, BankView},
    world::NodeTable,
};
use serde_json::{Value, json};

const INVALID: &str = "은행과 거래 조건을 다시 선택하세요.";

pub fn company_rights(ctx: &SimContext) -> Value {
    let mut options = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    // Rights can outlive a holding. The command exercises the first right per issuer.
    if let Some(capital) = ctx.world.try_get::<ShareCapital>() {
        for right in &capital.rights {
            let kind = match right.issuer_kind {
                1 => "시설",
                2 => "선단",
                _ => continue,
            };
            if !seen.insert((right.issuer_kind, right.issuer)) {
                continue;
            }
            let price = right.price.mul_int(10_000);
            let label = format!(
                "{kind} #{} · {}주 · 주당 약 {}.{:04} 코인 · {}주차 만료",
                right.issuer,
                right.count,
                price / 10_000,
                price % 10_000,
                right.lapses_turn + 1
            );
            options.push(json!({"label":label,"args":{
                "issuer_kind":right.issuer_kind,"issuer":right.issuer
            }}));
        }
    }
    json!({"op":"TakeUpRight","title":"시설·선단 신주인수권 행사",
        "note":"발행사별 첫 권리부터 행사합니다. 발행 대륙의 현금과 권리 수량에 따라 일부만 인수할 수 있습니다.",
        "options":options,"input":{"key":"quantity","label":"청약 수량","min":1}})
}

fn policy_values(p: BankPolicy) -> [i32; 4] {
    [
        p.term_margin_permille,
        p.loan_rate_offset_permille,
        p.dividend_permille,
        p.invest_share_permille,
    ]
}

pub fn loan_margin(ctx: &SimContext) -> Value {
    let Some(state) = ctx
        .world
        .try_get::<MarginState>()
        .filter(|m| m.called_turn >= 0)
    else {
        return json!([]);
    };
    let loans = views::purse(ctx).loans;
    let Some(first) = loans.first() else {
        return json!([]);
    };
    let refs = refs(ctx);
    let continent = nation_continent(refs, first.nation);
    let shortfall = margin_shortfall(&ctx.world, refs, continent).max(0);
    json!([{
        "continent":continent,
        "shortfall":shortfall.to_string(),
        "saleWeek":state.called_turn + refs.db.config.margin_call_weeks + 1
    }])
}

fn account(ctx: &SimContext, nation: i32, id: i32) -> Value {
    let banks = ctx.world.get::<PrivateBanks>();
    let fund = fund_bank(id);
    let bank = fund.unwrap_or(id);
    let continent = nation_continent(refs(ctx), nation);
    if id == MAIN_NATIONAL && player_has_company(&ctx.world) {
        json!({"kind":"national","nation":nation,"continent":continent})
    } else if id == MAIN_NATIONAL {
        json!({"kind":"deposit","nation":nation,"continent":continent,
            "bank":banks.of_nation(nation)[0],"postal":true})
    } else if fund.is_some() && ctx.world.get::<FundTable>().of_bank(bank).is_some() {
        json!({"kind":"fund","nation":nation,"continent":continent,"bank":bank,
            "postal":banks.postal.contains(&bank)})
    } else if id >= 0 {
        json!({"kind":"deposit","nation":nation,"continent":continent,"bank":bank,
            "postal":banks.postal.contains(&bank)})
    } else {
        json!({"kind":"wallet","nation":nation,"continent":continent})
    }
}

fn main_bank(ctx: &SimContext, nation: i32) -> i32 {
    ctx.world.get::<PrivateBanks>().player_main_bank[nation as usize]
}

pub fn enrich(ctx: &SimContext, b: &BankView, base: &mut Value) {
    let world = &ctx.world;
    let enabled = world.get::<FundTable>().of_bank(b.bank).is_some();
    base["mainAccount"] = account(ctx, b.nation, main_bank(ctx, b.nation));
    base["fund"] = enabled.then(|| json!({
        "units":b.fund_units.to_string(),"unitPriceE4":b.unit_value.mul_int(10_000).to_string()
    })).into();
    let buckets: Vec<_> = b
        .buckets
        .iter()
        .map(|&(end, idle, lent)| json!([end, idle.to_string(), lent.to_string()]))
        .collect();
    base["capitalReport"] = json!({
        "bookCapital":b.book_capital.to_string(),"demandDeposits":b.demand_deposits.to_string(),
        "buckets":buckets,"guaranteeReserve":b.guarantee_reserve.to_string(),
        "guaranteedFace":b.guaranteed_face.to_string()
    });
    let holders: Vec<_> = b
        .holders
        .iter()
        .map(|&(id, count)| {
            let count = count.to_string();
            match id {
                PLAYER_HOLDER => json!({"kind":"player","count":count}),
                HOLDER_TREASURY => json!({"kind":"treasury","nation":b.nation,"count":count}),
                id if id == households_holder(b.nation) => {
                    json!({"kind":"households","nation":b.nation,"count":count})
                }
                _ => json!({"kind":"other","count":count}),
            }
        })
        .collect();
    base["equity"] = json!({
        "outstanding":b.shares_outstanding.to_string(),"limit":b.share_cap.to_string(),
        "remaining":b.share_cap.saturating_sub(b.player.shares).max(0).to_string(),
        "holders":holders
    });
}

fn stock_orders(ctx: &SimContext, b: &BankView) -> Vec<Value> {
    use PlayerCommand::{BuyBankShare, SellBankShare};
    let continent = nation_continent(refs(ctx), b.nation);
    let Ok(place) = trade_place(ctx, continent) else {
        return Vec::new();
    };
    let (market, home) = match place {
        TradePlace::Local => ("local", continent),
        TradePlace::Unified { home, .. } => ("unified", home),
    };
    let bank = b.bank;
    let valid = |cmd: PlayerCommand| cmd.into_command().validate(ctx).reject().is_none();
    let mut orders = Vec::new();
    if valid(BuyBankShare { bank, count: 1 }) {
        orders.push(
            json!({"op":"BuyBankShare","title":"은행주 매수","field":"매수 수량","arg":0,
                "stockTrade":{"market":market,"listingContinent":continent,"paymentContinent":home}
            }),
        );
    }
    if valid(SellBankShare { bank, count: 1 }) {
        let destination = if place == TradePlace::Local {
            account(ctx, b.nation, -1)
        } else {
            account(ctx, b.nation, main_bank(ctx, b.nation))
        };
        orders.push(json!({"op":"SellBankShare","title":"은행주 매도","field":"매도 신청 수량","arg":0,
            "stockTrade":{"market":market,"listingContinent":continent,"paymentContinent":continent,
                "destination":destination}
        }));
    }
    orders
}

pub fn orders(
    ctx: &SimContext,
    here: &BankHere,
    b: &BankView,
    branch: bool,
    debt: i64,
) -> Vec<Value> {
    if here.on_the_road {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut add = |op: &str, title: &str, field: &str, arg: i32| {
        items.push(json!({"op":op,"title":title,"field":field,"arg":arg}));
    };
    if branch {
        add("PrivateBankTransfer", "보통예금 입금", "입금액", 1);
        if b.player.deposit > 0 {
            add("PrivateBankTransfer", "보통예금 출금", "출금액", -1);
        }
        let percent = |bps: i64| format!("{}.{:02}%", bps / 100, bps % 100);
        for &(weeks, rate) in &b.terms {
            let advertised = percent(rate.mul_int(10_000));
            add(
                "OpenTermDeposit",
                &format!("정기예금 가입 · {weeks}주 · 공시 연 {advertised}"),
                "예치액",
                weeks,
            );
        }
        if b.loan_room > 0 {
            let rate = percent(b.loan_rate.mul_int(10_000));
            add(
                "TakeLoan",
                &format!("신규 대출 · 연 {rate}"),
                "대출액",
                b.lender,
            );
        }
        if debt > 0 {
            add("RepayLoan", "대출 상환", "상환액", b.lender);
        }
        if ctx.world.get::<FundTable>().of_bank(b.bank).is_some() {
            add("BuyFundUnits", "펀드 매수", "매수 한도", 0);
            if b.player.units > 0 {
                add("RedeemFundUnits", "펀드 환매", "신청 좌수", 0);
            }
        }
    }
    if b.bank == here.postal && here.post_office {
        for &to in &here.order_destinations {
            let name = ctx.services.get::<NodeTable>().name_of(to);
            let fee = here.order_fee_permille;
            add(
                "SendMoneyOrder",
                &format!("우편환 · {name} #{to} · 수수료 {fee}‰"),
                "송금액",
                to,
            );
        }
    }
    if b.player.right > 0 {
        add("TakeUpRight", "신주인수권 행사", "청약 수량", 0);
    }
    items.extend(stock_orders(ctx, b));
    let current = main_bank(ctx, b.nation);
    let fund = ctx.world.get::<FundTable>().of_bank(b.bank).is_some();
    let main_targets = [
        (b.bank, true, "예금 계좌"),
        (fund_holder(b.bank), fund, "펀드"),
        (
            MAIN_NATIONAL,
            player_has_company(&ctx.world),
            "국립은행 보관금",
        ),
    ];
    for (id, available, name) in main_targets {
        if available
            && id != current
            && (PlayerCommand::SetMainBank {
                nation: b.nation,
                bank: id,
            })
            .into_command()
            .validate(ctx)
            .reject()
            .is_none()
        {
            items.push(
                json!({"op":"SetMainBank","title":format!("주거래 계좌 지정 · {name}"),
                "field":"","arg":b.nation,"accountId":id,"account":account(ctx,b.nation,id)}),
            );
        }
    }
    if b.kind != KIND_POSTAL_BANK && controller_is_player(&ctx.world, b.bank) {
        items.push(json!({"op":"SetBankPolicy","title":"은행 정책 변경","field":"","arg":0,
            "current":policy_values(b.policy),"min":policy_values(b.policy_min),"max":policy_values(b.policy_max)}));
    }
    items
}

fn command(
    bank: i32,
    item: &Value,
    amount: i64,
    policy: Option<BankPolicy>,
) -> Result<PlayerCommand, &'static str> {
    use PlayerCommand::*;
    let arg = i32::try_from(item["arg"].as_i64().ok_or(INVALID)?).map_err(|_| INVALID)?;
    Ok(match item["op"].as_str().ok_or(INVALID)? {
        "PrivateBankTransfer" => PrivateBankTransfer {
            bank,
            amount: amount * i64::from(arg),
        },
        "OpenTermDeposit" => OpenTermDeposit {
            bank,
            term_weeks: arg,
            amount,
        },
        "TakeLoan" => TakeLoan {
            lender: arg,
            amount,
        },
        "RepayLoan" => RepayLoan {
            lender: arg,
            amount,
        },
        "SetMainBank" => SetMainBank {
            nation: arg,
            bank: i32::try_from(item["accountId"].as_i64().ok_or(INVALID)?).map_err(|_| INVALID)?,
        },
        "SendMoneyOrder" => SendMoneyOrder {
            to_node: arg,
            amount,
        },
        "BuyFundUnits" => BuyFundUnits {
            bank,
            coins: amount,
        },
        "RedeemFundUnits" => RedeemFundUnits {
            bank,
            units: amount,
        },
        "BuyBankShare" => BuyBankShare {
            bank,
            count: amount,
        },
        "SellBankShare" => SellBankShare {
            bank,
            count: amount,
        },
        "TakeUpRight" => TakeUpRight {
            issuer_kind: 0,
            issuer: bank,
            count: amount,
        },
        "SetBankPolicy" => SetBankPolicy {
            bank,
            policy: policy.ok_or(INVALID)?,
        },
        _ => return Err(INVALID),
    })
}

fn policy_input(value: &Value) -> Result<BankPolicy, &'static str> {
    let values = value
        .as_array()
        .filter(|items| items.len() == 4)
        .ok_or(INVALID)?;
    let read = |i: usize| {
        let raw = values[i]
            .as_str()
            .filter(|s| s.len() <= 11)
            .ok_or(INVALID)?;
        let number = raw.parse::<i32>().map_err(|_| INVALID)?;
        (raw == number.to_string()).then_some(number).ok_or(INVALID)
    };
    let policy = BankPolicy {
        term_margin_permille: read(0)?,
        loan_rate_offset_permille: read(1)?,
        dividend_permille: read(2)?,
        invest_share_permille: read(3)?,
    };
    policy
        .in_bounds()
        .then_some(policy)
        .ok_or("정책 범위를 확인하세요.")
}

fn prepare(
    game: &mut Simulation,
    banks: &Value,
    p: &Value,
) -> Result<(PlayerCommand, Value), Refusal> {
    let id = i32::try_from(p["bank"].as_i64().ok_or(INVALID)?).map_err(|_| INVALID)?;
    let bank = banks
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .find(|b| b["bank"] == id)
        .ok_or(INVALID)?;
    let index = usize::try_from(p["index"].as_u64().ok_or(INVALID)?).map_err(|_| INVALID)?;
    let item = bank["orders"].get(index).ok_or(INVALID)?;
    let has_value = item["field"] != "";
    let is_policy = item["op"] == "SetBankPolicy";
    if p.as_object().ok_or(INVALID)?.len() != if has_value || is_policy { 3 } else { 2 } {
        return Err(INVALID.into());
    }
    let amount = if has_value {
        let raw = p["value"]
            .as_str()
            .filter(|s| s.len() <= 19)
            .ok_or(INVALID)?;
        let value = raw.parse::<i64>().map_err(|_| INVALID)?;
        if raw != value.to_string()
            || value < item["min"].as_i64().unwrap_or(1)
            || value > item["max"].as_i64().unwrap_or(i64::MAX)
        {
            return Err("거래 수량이나 정책 범위를 확인하세요.".into());
        }
        value
    } else {
        0
    };
    let policy = is_policy.then(|| policy_input(&p["policy"])).transpose()?;
    let requested = command(id, item, amount, policy)?;
    let (preview, receipts) = game.preview_counter(requested.clone().into_command().as_ref());
    if let Some(reason) = preview.error {
        return Err(reason.into());
    }
    let purse = views::purse(game.context());
    let mut changes = Vec::new();
    for (i, (&from, &to)) in purse.coins.iter().zip(&preview.purse.coins).enumerate() {
        if from != to {
            changes.push(format!("대륙 {i} 현금 {from} → {to}"));
        }
    }
    let name = if bank["postal"] == true {
        "우편은행"
    } else {
        "무역은행"
    };
    let nation = bank["nation"].as_i64().ok_or(INVALID)?;
    let mut row = json!({"kind":item["op"], "title":item["title"], "field":item["field"],
        "target":format!("국가 {nation} · {name} #{id}"), "bank":id, "value":p["value"],
        "before":local_coins(game.context()).to_string(), "projection":changes});
    if let Some(policy) = policy {
        row["bankPolicy"] = json!({"before":item["current"],"after":policy_values(policy)});
    }
    if let Some(route) = item.get("stockTrade") {
        row["stockTrade"] = route.clone();
        // The order lists the intended account. The receipt records where the proceeds went.
        row["stockTrade"]
            .as_object_mut()
            .ok_or(INVALID)?
            .remove("destination");
    }
    if let Some(account) = item.get("account") {
        row["mainAccount"] = account.clone();
    }
    if crate::counter::audit::has_receipt(&requested) {
        row["audit"] = crate::counter::audit::receipt(&requested, &receipts)
            .ok_or("은행 업무의 처리 금액을 확인할 수 없습니다.")?;
    }
    Ok((requested, row))
}

pub fn execute(
    game: &mut Simulation,
    banks: &Value,
    p: &Value,
    commit: bool,
) -> Result<Value, Refusal> {
    let (requested, mut row) = prepare(game, banks, p)?;
    if !commit {
        return Ok(row);
    }
    let turn = game.turn();
    let report = crate::counter::run_week(game, requested.clone())?;
    if crate::counter::audit::has_receipt(&requested) {
        row["audit"] = crate::counter::audit::report_receipt(&requested, &report.events)
            .ok_or("은행 업무의 처리 금액을 확인할 수 없습니다.")?;
    }
    match row["kind"].as_str() {
        Some("RedeemFundUnits") => row["detail"] = json!("신청 좌수 전액 환매"),
        Some("SendMoneyOrder") => row["detail"] = json!("우편환 발송 · 목적지 우체국에서 수령"),
        Some("OpenTermDeposit") => row["detail"] = json!("정기예금 가입 · 만기 시 지급"),
        _ => {}
    }
    for event in report.events {
        match event {
            SimEventRecord::FundRedemptionShort(x)
                if row["kind"] == "RedeemFundUnits"
                    && !x.households
                    && x.turn == turn
                    && row["bank"] == x.bank =>
            {
                row["detail"] = json!(format!("{}좌 중 {}좌 환매", x.units_asked, x.units_paid));
            }
            SimEventRecord::ShareCountChanged(x)
                if row["kind"] == "TakeUpRight"
                    && x.issuer_kind == 0
                    && x.change == 1
                    && row["bank"] == x.issuer
                    && x.turn == turn
                    && x.player_coins < 0 =>
            {
                row["detail"] = json!(format!(
                    "{}주 인수 · {} 코인 지불",
                    x.count, -x.player_coins
                ));
            }
            SimEventRecord::LoanTaken(x) if row["kind"] == "TakeLoan" => {
                row["detail"] = json!(format!(
                    "대출 잔액 {} · 주당 상환 {}",
                    x.balance, x.weekly_payment
                ));
            }
            _ => {}
        }
    }
    Ok(row)
}

// Weekly settlement can also change holdings. Do not label the difference as an execution.
pub fn settle(row: &mut Value, previous: &Value, next: &Value) {
    let Some(id) = row["bank"].as_i64() else {
        return;
    };
    let find = |view: &Value| {
        view["privateBanks"]
            .as_array()?
            .iter()
            .position(|b| b["bank"] == id)
    };
    let (Some(i), Some(j)) = (find(previous), find(next)) else {
        return;
    };
    let before = &previous["privateBanks"][i];
    let after = &next["privateBanks"][j];
    let (key, label) = match row["kind"].as_str() {
        Some("BuyFundUnits" | "RedeemFundUnits") => ("units", "펀드 좌수"),
        Some("BuyBankShare" | "SellBankShare" | "TakeUpRight") => ("shares", "보유 주식"),
        Some("PrivateBankTransfer") => ("deposit", "보통예금"),
        Some("TakeLoan" | "RepayLoan") => ("debt", "대출 잔액"),
        _ => return,
    };
    let from = before[key].as_str().unwrap_or("—");
    let to = after[key].as_str().unwrap_or("—");
    row["position"] = json!(format!("주간 정산 기준 {label} {from} → {to}"));
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn policy_requires_four_canonical_i32_values_inside_engine_bounds() {
        for policy in [
            fes_sim::agents::private_banks::shares::POLICY_MIN,
            fes_sim::agents::private_banks::shares::POLICY_MAX,
        ] {
            let input = json!(policy_values(policy).map(|x| x.to_string()));
            assert_eq!(policy_input(&input), Ok(policy));
        }
        for rejected in [
            json!({"policy":["1","2","3","4"]}),
            json!(["0", "0", "0"]),
            json!(["0", "0", "0", "0", "0"]),
            json!(["0", "0", 0, "0"]),
            json!(["0", "-0", "0", "0"]),
            json!(["0", "0", "1001", "0"]),
            json!(["2147483648", "0", "0", "0"]),
        ] {
            assert!(policy_input(&rejected).is_err(), "{rejected}");
        }
    }
}
