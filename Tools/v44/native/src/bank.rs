//! Private bank orders are selected from the session's snapshot, never from client arguments.
use crate::session::Refusal;
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation,
    agents::{
        groups::KIND_POSTAL_BANK,
        private_banks::{BankPolicy, fund::FundTable, shares::controller_is_player},
        share_capital::ShareCapital,
    },
    commands::support::local_coins,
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

pub fn orders(
    ctx: &SimContext,
    here: &BankHere,
    b: &BankView,
    branch: bool,
    is_main: bool,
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
        add("BuyBankShare", "은행주 매수", "매수 수량", 0);
        if b.player.shares > 0 {
            add("SellBankShare", "은행주 매도", "매도 신청 수량", 0);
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
    if !is_main {
        add("SetMainBank", "주거래은행 지정", "", b.nation);
    }
    if b.player.right > 0 {
        add("TakeUpRight", "신주인수권 행사", "청약 수량", 0);
    }
    if b.kind != KIND_POSTAL_BANK && controller_is_player(&ctx.world, b.bank) {
        let current = policy_values(b.policy);
        let min = policy_values(b.policy_min);
        let max = policy_values(b.policy_max);
        for (i, name) in ["정기예금 마진", "대출금리 조정", "배당률", "투자 비중"]
            .iter()
            .enumerate()
        {
            items.push(
                json!({"op":"SetBankPolicy","title":format!("{name} 변경 · 현재 {}‰",current[i]),
                "field":"변경값(‰)","arg":i,"current":current,"min":min[i],"max":max[i]}),
            );
        }
    }
    items
}

fn command(bank: i32, item: &Value, amount: i64) -> Result<PlayerCommand, &'static str> {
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
        "SetMainBank" => SetMainBank { nation: arg, bank },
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
        "SetBankPolicy" => {
            let mut values: [i32; 4] =
                serde_json::from_value(item["current"].clone()).map_err(|_| INVALID)?;
            *values.get_mut(arg as usize).ok_or(INVALID)? =
                i32::try_from(amount).map_err(|_| INVALID)?;
            let [
                term_margin_permille,
                loan_rate_offset_permille,
                dividend_permille,
                invest_share_permille,
            ] = values;
            SetBankPolicy {
                bank,
                policy: BankPolicy {
                    term_margin_permille,
                    loan_rate_offset_permille,
                    dividend_permille,
                    invest_share_permille,
                },
            }
        }
        _ => return Err(INVALID),
    })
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
    if p.as_object().ok_or(INVALID)?.len() != if has_value { 3 } else { 2 } {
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
    let requested = command(id, item, amount)?;
    let preview = game.preview_queued(requested.clone().into_command().as_ref());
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
    let row = json!({"kind":item["op"], "title":item["title"], "field":item["field"],
        "target":format!("국가 {nation} · {name} #{id}"), "bank":id, "value":p["value"],
        "before":local_coins(game.context()).to_string(), "projection":changes});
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
    let report = crate::counter::run_week(game, requested)?;
    match row["kind"].as_str() {
        Some("RedeemFundUnits") => row["detail"] = json!("신청 좌수 전액 환매"),
        Some("SetMainBank") => row["detail"] = json!("해당 국가의 주거래은행 지정"),
        Some("SendMoneyOrder") => row["detail"] = json!("우편환 발송 · 목적지 우체국에서 수령"),
        Some("OpenTermDeposit") => row["detail"] = json!("정기예금 가입 · 만기 시 지급"),
        Some("SetBankPolicy") => row["detail"] = json!("정책 변경 명령 적용"),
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
