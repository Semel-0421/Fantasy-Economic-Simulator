//! Only selections from the server-owned, versioned snapshot reach the engine.
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation, commands::support::local_coins,
    stats::fraud::FraudMethod, views,
};
use serde_json::{Value, json};
pub(crate) mod audit;

const INVALID: &str = "목록을 다시 열고 대상과 수량을 확인하세요.";

fn command(op: &str, a: &Value, amount: i64) -> Result<PlayerCommand, &'static str> {
    use PlayerCommand::*;
    let id = |key: &str| {
        a[key]
            .as_i64()
            .and_then(|x| i32::try_from(x).ok())
            .ok_or(INVALID)
    };
    let byte = |key: &str| u8::try_from(id(key)?).map_err(|_| INVALID);
    let flag = |key: &str| a[key].as_bool().ok_or(INVALID);
    let units = || i32::try_from(amount).map_err(|_| INVALID);
    Ok(match op {
        "ConsignGoods" => ConsignGoods {
            good: id("good")?,
            quantity: units()?,
        },
        "WithdrawConsignment" => WithdrawConsignment {
            good: id("good")?,
            quantity: units()?,
        },
        "JoinGuild" => JoinGuild {
            guild: id("guild")?,
        },
        "MoveGuildHallCargo" => MoveGuildHallCargo {
            guild: id("guild")?,
            good: id("good")?,
            quantity: units()?,
            to_hall: flag("to_hall")?,
        },
        "BankTransfer" => BankTransfer { amount },
        "Exchange" => Exchange {
            from_continent: id("from_continent")?,
            to_continent: id("to_continent")?,
            amount,
        },
        "BuyHoard" => BuyHoard {
            bank: id("bank")?,
            coins: amount,
        },
        "SellHoard" => SellHoard {
            bank: id("bank")?,
            issuer: id("issuer")?,
            fineness: id("fineness")?,
            coins: amount,
        },
        "TakeLoan" => TakeLoan {
            lender: id("lender")?,
            amount,
        },
        "RepayLoan" => RepayLoan {
            lender: id("lender")?,
            amount,
        },
        "BuyPlot" => BuyPlot,
        "SellPlot" => SellPlot,
        "BuyShip" => BuyShip,
        "SellShip" => SellShip,
        "BuyLicense" => BuyLicense { good: id("good")? },
        "BuyTradeLicense" => BuyTradeLicense { kind: id("kind")? },
        "Bid" => Bid {
            facility: id("facility")?,
            amount,
        },
        "BuildRoad" => BuildRoad {
            destination: id("destination")?,
        },
        "SetDisclosure" => SetDisclosure {
            group: id("group")?,
            method: match a["method"].as_str() {
                Some("FinancingAsOperating") => FraudMethod::FinancingAsOperating,
                Some("InsuranceReserve") => FraudMethod::InsuranceReserve,
                _ => return Err(INVALID),
            },
            amount,
        },
        "Lobby" => Lobby {
            nation: id("nation")?,
            policy: byte("policy")?,
            direction: id("direction")?,
            base_good: id("base_good")?,
            amount,
        },
        "TakeUpRight" => TakeUpRight {
            issuer_kind: byte("issuer_kind")?,
            issuer: id("issuer")?,
            count: amount,
        },
        "BuyBond" => BuyBond {
            issuer: id("issuer")?,
            amount,
        },
        "SellBond" => SellBond {
            issuer: id("issuer")?,
            amount,
        },
        "BuyShare" => BuyShare {
            facility: id("facility")?,
            count: units()?,
        },
        "SellShare" => SellShare {
            facility: id("facility")?,
            count: units()?,
        },
        "BuyCompanyShare" => BuyCompanyShare {
            company: id("company")?,
            count: amount,
        },
        "SellCompanyShare" => SellCompanyShare {
            company: id("company")?,
            count: amount,
        },
        "BuyVentureShare" => BuyVentureShare {
            venture: id("venture")?,
            count: units()?,
        },
        "SellVentureShare" => SellVentureShare {
            venture: id("venture")?,
            count: units()?,
        },
        "BuyShortLicence" => BuyShortLicence {
            continent: id("continent")?,
            bank: id("bank")?,
        },
        "SellShort" => SellShort {
            venture: flag("venture")?,
            asset: id("asset")?,
            count: units()?,
            bank: id("bank")?,
        },
        "CoverShort" => CoverShort {
            venture: flag("venture")?,
            asset: id("asset")?,
            count: units()?,
        },
        _ => return Err(INVALID),
    })
}

fn selection<'a>(
    actions: &'a Value,
    p: &Value,
) -> Result<(&'a Value, &'a Value, i64), &'static str> {
    let op = p["op"].as_str().ok_or(INVALID)?;
    let action = actions
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .find(|x| x["op"] == op)
        .ok_or(INVALID)?;
    let index = p["index"]
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or(INVALID)?;
    let option = action["options"].get(index).ok_or(INVALID)?;
    let has_input = !action["input"].is_null();
    if p.as_object().ok_or(INVALID)?.len() != if has_input { 3 } else { 2 } {
        return Err(INVALID);
    }
    let mut amount = 0;
    if has_input {
        let raw = p["value"]
            .as_str()
            .filter(|s| s.len() <= 19 && s.bytes().all(|c| c.is_ascii_digit()))
            .ok_or(INVALID)?;
        amount = raw.parse::<i64>().map_err(|_| INVALID)?;
        if amount < action["input"]["min"].as_i64().unwrap_or(1) {
            return Err(INVALID);
        }
        if option["negative"] == true {
            amount = -amount
        }
    }
    Ok((action, option, amount))
}

pub(crate) fn selected_command(actions: &Value, p: &Value) -> Result<PlayerCommand, &'static str> {
    let (action, option, amount) = selection(actions, p)?;
    command(
        action["op"].as_str().ok_or(INVALID)?,
        &option["args"],
        amount,
    )
}

pub(crate) fn run_week(
    game: &mut Simulation,
    requested: PlayerCommand,
) -> Result<fes_sim::TurnReport, crate::session::Refusal> {
    let turn = game.turn();
    game.queue(requested.clone().into_command());
    let report = game.step().map_err(|_| "주간 처리에 실패했습니다.")?;
    crate::session::check_report(&report)?;
    if report.turn!=turn || game.turn()!=turn+1 || !report.events.iter().any(|event|
        matches!(event,SimEventRecord::CommandApplied{command:Some(c),turn:t} if c==&requested && *t==turn)){
        return Err("처리 결과가 일치하지 않아 변경을 취소했습니다.".into())
    }
    Ok(report)
}

fn share_sale(
    row: &mut Value,
    sale: &fes_sim::commands::securities::SharesSold,
    (facility, count): (i32, i32),
    turn: i32,
) -> Result<(), crate::session::Refusal> {
    let invalid = "주식 매도 결과를 확인할 수 없습니다.";
    let filled = sale
        .to_group
        .checked_add(sale.to_households)
        .ok_or(invalid)?;
    if sale.facility != facility
        || sale.requested != count
        || sale.turn != turn
        || sale.to_group < 0
        || sale.to_households < 0
        || !(1..=count).contains(&filled)
    {
        return Err(invalid.into());
    }
    row["filled"] = json!(filled);
    row["shareSale"] = json!({
        "facility":sale.facility,"requested":count,"filled":filled,
        "toGroup":sale.to_group,"toHouseholds":sale.to_households,"remaining":count-filled,
        "price":sale.price.to_string(),"coins":sale.coins.to_string(),
        "continent":sale.continent,"turn":sale.turn
    });
    Ok(())
}

fn company_cash_changes(before: &[i64], after: &[i64]) -> Vec<Value> {
    before
        .iter()
        .zip(after)
        .enumerate()
        .filter_map(|(continent, (&before, &after))| {
            let coins = i128::from(after) - i128::from(before);
            (coins != 0).then(|| json!({"continent":continent,"coins":coins.to_string()}))
        })
        .collect()
}

pub fn execute(
    game: &mut Simulation,
    actions: &Value,
    p: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let (action, option, amount) = selection(actions, p)?;
    let op = action["op"].as_str().ok_or(INVALID)?;
    let requested = command(op, &option["args"], amount)?;
    // Short trades and venture sales can settle in part. No engine event names their size.
    let position = |game: &Simulation| {
        let args = &option["args"];
        let book = views::shares(game.context());
        if let PlayerCommand::SellVentureShare { venture, .. } = &requested {
            return book
                .ventures
                .iter()
                .find(|h| h.asset == *venture)
                .map_or(0, |h| h.count);
        }
        book.shorts
            .iter()
            .find(|short| {
                args["asset"] == short.holding.asset && args["venture"] == short.holding.venture
            })
            .map_or(0, |short| short.holding.count)
    };
    if let Some(reason) = game
        .preview(requested.clone().into_command().as_ref())
        .reject()
    {
        return Err(reason.into());
    }
    let mut row = json!({"kind":op,"title":action["title"],"target":option["label"],"field":action["input"]["label"],
        "value":p["value"],"before":local_coins(game.context()).to_string(),"args":option["args"]});
    let road = match &requested {
        PlayerCommand::BuildRoad { destination } => audit::road_quote(game, *destination),
        _ => None,
    };
    let share_order = match &requested {
        PlayerCommand::SellShare { facility, count } => Some((*facility, *count)),
        _ => None,
    };
    let quote = match &requested {
        PlayerCommand::BuyHoard { bank, coins } => {
            Some(views::buy_hoard_quote(game.context(), *bank, *coins))
        }
        PlayerCommand::SellHoard {
            bank,
            issuer,
            fineness,
            coins,
        } => Some(views::sell_hoard_quote(
            game.context(),
            *bank,
            *issuer,
            *fineness,
            *coins,
        )),
        _ => None,
    };
    // Use the same market as the engine and isolate the debit from any pending orders.
    let purchase = match &requested {
        PlayerCommand::BuyShare { facility, .. } => Some((false, *facility)),
        PlayerCommand::BuyVentureShare { venture, .. } => Some((true, *venture)),
        _ => None,
    }
    .filter(|_| !commit && game.context().commands.queued().is_empty());
    let project_cash = quote.is_some() || purchase.is_some();
    if let Some(quote) = quote {
        let quote = quote?;
        let (price, fee) = (i128::from(quote.price), i128::from(quote.fee));
        let total = if op == "BuyHoard" {
            price + fee
        } else {
            price - fee
        };
        row["price"] = json!(quote.price.to_string());
        row["fee"] = json!(quote.fee.to_string());
        row["total"] = json!(total.to_string());
    }
    if project_cash {
        let projected = game.preview_queued(requested.clone().into_command().as_ref());
        if let Some(reason) = projected.error {
            return Err(reason.into());
        }
        let local = projected.purse.local_continent as usize;
        let after = projected.purse.coins[local];
        row["cashAfterOrder"] = json!(after.to_string());
        if let Some((venture, asset)) = purchase {
            use fes_sim::{agents::shorts::short_continent, commands::support::refs};
            let ctx = game.context();
            let continent = short_continent(&ctx.world, refs(ctx), venture, asset);
            row["priceContinent"] = json!(continent);
            row["paymentContinent"] = json!(local);
            let debit = i128::from(local_coins(ctx)) - i128::from(after);
            row["total"] = json!(debit.to_string());
        }
    }
    let company_order = match &requested {
        PlayerCommand::BuyCompanyShare { company, count }
        | PlayerCommand::SellCompanyShare { company, count } => Some((*company, *count)),
        _ => None,
    };
    if !commit {
        if let Some((company, _)) = company_order {
            let ctx = game.context();
            let includes_queued = !ctx.commands.queued().is_empty();
            let purse = views::purse(ctx);
            let unit_price = (!includes_queued)
                .then(|| views::CompanyView::of(ctx, company).and_then(|firm| firm.price))
                .flatten();
            let (projected, receipts) =
                game.preview_counter(requested.clone().into_command().as_ref());
            if let Some(reason) = projected.error {
                return Err(reason.into());
            }
            let local = purse.local_continent as usize;
            if matches!(requested, PlayerCommand::SellCompanyShare { .. }) {
                row["audit"] = audit::receipt(&requested, &receipts)
                    .ok_or("주식 매도 대금의 입금처를 확인할 수 없습니다.")?;
            }
            let changes = if includes_queued {
                Vec::new()
            } else {
                company_cash_changes(&purse.coins, &projected.purse.coins)
            };
            row["companyQuote"] = json!({
                "unitPrice":unit_price.map(|price| price.to_string()),
                "priceContinent":option["continent"],"includesQueued":includes_queued,
                "cashContinent":purse.local_continent,"cashAfter":projected.purse.coins[local].to_string(),
                "changes":changes
            });
        }
        if audit::has_receipt(&requested) && company_order.is_none() {
            let (projected, receipts) =
                game.preview_counter(requested.clone().into_command().as_ref());
            if let Some(reason) = projected.error {
                return Err(reason.into());
            }
            row["audit"] = audit::receipt(&requested, &receipts)
                .ok_or("업무 처리 수량이나 금액을 확인할 수 없습니다.")?;
        }
        if let Some(road) = road {
            row["audit"] = road;
        }
        if let Some(order) = share_order {
            let projected = game.preview_queued(requested.into_command().as_ref());
            if let Some(reason) = projected.error {
                return Err(reason.into());
            }
            let [sale] = projected.share_sales.as_slice() else {
                return Err("주식 매도 결과를 확인할 수 없습니다.".into());
            };
            share_sale(&mut row, sale, order, game.turn())?;
        }
        return Ok(row);
    }
    let label = match op {
        "SellShort" | "CoverShort" => Some("미상환 수량"),
        "SellVentureShare" => Some("보유 수량"),
        _ => None,
    };
    let before = label.map(|_| position(game));
    let company_position = company_order.map(|(company, count)| {
        (
            company,
            count,
            crate::equities::held(game.context(), company),
        )
    });
    let report = run_week(game, requested.clone())?;
    if audit::has_receipt(&requested) {
        row["audit"] = audit::report_receipt(&requested, &report.events)
            .ok_or("업무 처리 결과를 확인할 수 없습니다.")?;
    }
    if let Some(road) = road {
        let from = road["from"].as_i64().ok_or(INVALID)? as i32;
        let to = road["to"].as_i64().ok_or(INVALID)? as i32;
        row["audit"] = audit::road_receipt(&report.events, from, to)
            .ok_or("이번 주 도로 공사 결과를 확인할 수 없습니다.")?;
    }
    if let Some((company, count, before)) = company_position {
        let after = crate::equities::held(game.context(), company);
        row["companyTrade"] = json!({
            "company":company,"requested":count.to_string(),
            "before":before.to_string(),"after":after.to_string()
        });
        row["detail"] = json!(format!("보유 수량 {before}주 → {after}주"));
    }
    if let Some(order) = share_order {
        let sale = report
            .events
            .iter()
            .find_map(|event| match event {
                SimEventRecord::SharesSold(sale) if sale.facility == order.0 => Some(sale),
                _ => None,
            })
            .ok_or("주식 매도 결과를 확인할 수 없습니다.")?;
        share_sale(&mut row, sale, order, report.turn)?;
    }
    if let (Some(label), Some(before)) = (label, before) {
        let after = position(game);
        row["filled"] = json!((after - before).abs());
        row["detail"] = json!(format!("{label} {before}주 → {after}주"));
    }
    row["messages"] = crate::story::messages(&report);
    for event in report.events {
        let detail = match event {
            SimEventRecord::ConsignmentChanged(x)
                if matches!(op, "ConsignGoods" | "WithdrawConsignment") =>
            {
                format!("변동 {}개 · 처리 직후 위탁 {}개", x.change, x.pending)
            }
            SimEventRecord::CoinsExchanged(x) if op == "Exchange" => {
                format!("지불 {} · 수령 {} · 수수료 {}", x.paid, x.received, x.fee)
            }
            SimEventRecord::LoanTaken(x) if op == "TakeLoan" => {
                format!("대출 잔액 {} · 주당 상환 {}", x.balance, x.weekly_payment)
            }
            SimEventRecord::GuildJoined(x) if op == "JoinGuild" => {
                format!("회비 {} · 만료 {}주차", x.fee, x.expires_turn + 1)
            }
            SimEventRecord::ShareCountChanged(x)
                if op == "TakeUpRight"
                    && option["args"]["issuer_kind"] == x.issuer_kind
                    && option["args"]["issuer"] == x.issuer
                    && x.turn == report.turn
                    && x.change == 1
                    && x.player_coins < 0 =>
            {
                format!("{}주 인수 · {} 코인 지불", x.count, -x.player_coins)
            }
            SimEventRecord::BondTraded(x) if matches!(op, "BuyBond" | "SellBond") => {
                format!("거래 액면 {}", x.face)
            }
            _ => continue,
        };
        row["detail"] = json!(detail);
    }
    Ok(row)
}

pub fn bank_here(here: &views::BankHere) -> Value {
    json!({
        "onTheRoad":here.on_the_road,"nation":here.nation,"nationalBranch":here.national_branch,"nationalOpen":here.national_open,
        "custody":here.custody.to_string(),"policyRateBps":here.policy_rate.mul_int(10_000),
        "policyRoom":here.policy_room.to_string(),"policyRefused":here.policy_refused,
        "postal":here.postal,"trade":here.trade,"postalBranch":here.postal_branch,"tradeBranch":here.trade_branch,
        "postOffice":here.post_office,"mainBank":here.main_bank,"payBank":here.pay_bank,
        "orderFeePermille":here.order_fee_permille,"destinations":here.order_destinations
    })
}

pub fn private_banks(ctx: &SimContext, view: views::PrivateBanksView) -> Value {
    use fes_sim::agents::groups::KIND_POSTAL_BANK;
    let here = view.here;
    let mut banks = Vec::new();
    let loans = views::purse(ctx).loans;
    let main = &ctx
        .world
        .get::<fes_sim::agents::private_banks::PrivateBanks>()
        .player_main_bank;
    for b in view.banks {
        let p = &b.player;
        let local = b.nation == here.nation;
        let branch = (b.bank == here.postal && here.postal_branch)
            || (b.bank == here.trade && here.trade_branch);
        let terms: Vec<_> = p
            .term_deposits
            .iter()
            .map(|(end, principal)| json!([end, principal.to_string()]))
            .collect();
        let rights: Vec<_> = p
            .rights
            .iter()
            .map(|(count, price, end)| {
                json!([end, count.to_string(), price.mul_int(10_000).to_string()])
            })
            .collect();
        let loan = loans.iter().find(|l| l.lender == b.lender);
        let debt = loan.map_or(0, |l| l.balance);
        let margin = &b.margin_terms;
        let advertised: Vec<_> = b
            .terms
            .iter()
            .map(|(weeks, rate)| json!([weeks, rate.mul_int(10_000)]))
            .collect();
        let is_main = main.get(b.nation as usize) == Some(&b.bank);
        let orders = crate::bank::orders(ctx, &here, &b, branch, debt);
        let transfers: Vec<_> = p
            .orders
            .iter()
            .map(|(node, amount)| json!([node, amount.to_string()]))
            .collect();
        let mut row = json!({
            "orders":orders, "debt":debt.to_string(),
            "bank":b.bank, "nation":b.nation, "lender":b.lender,
            "postal":b.kind == KIND_POSTAL_BANK, "local":local, "branch":branch,
            "main":is_main, "transfers":transfers, "deposit":p.deposit.to_string(),
            "terms":terms, "loanRoom":b.loan_room.to_string(), "refused":b.loan_refused,
            "credit":{"loanRateBps":b.loan_rate.mul_int(10_000),"lendable":b.lendable.to_string(),
                "outstanding":b.loans_out.to_string(),"lending":b.lending,"underFloorWeeks":b.under_floor_weeks},
            "loan":loan.map(|l| json!({"weekly":l.weekly_payment.to_string(),"due":l.due.to_string(),"overdue":l.overdue_weeks})),
            "advertised":advertised,"termLentPermille":b.term_lent_permille,
            "margin":{"creditShare":margin.credit_share_permille,"leverage":margin.leverage_limit_permille,
                "call":margin.call_permille,"weeks":margin.call_weeks,"ltv":margin.loan_to_value_permille},
            "fundValue":b.fund_value.to_string(), "feePermille":b.fund_fee_permille,
            "units":p.units.to_string(), "unitsValue":p.units_value.to_string(),
            "shares":p.shares.to_string(), "dividend":p.last_dividend.to_string(),
            "sharePriceE4":b.share_price.mul_int(10_000).to_string(), "rights":rights
        });
        crate::bank::enrich(ctx, &b, &mut row);
        banks.push(row);
    }
    Value::Array(banks)
}

pub fn accounts(ctx: &SimContext, include_lender: bool) -> Vec<Value> {
    let mut rows = vec![];
    let purse = views::purse(ctx);
    for (i, cash) in purse.coins.iter().enumerate() {
        rows.push(json!(["현금", format!("대륙 {i}"), cash.to_string()]))
    }
    for (i, deposit) in purse.deposits.iter().enumerate() {
        rows.push(json!(["예금", format!("국가 {i}"), deposit.to_string()]))
    }
    for l in purse.loans {
        let mut loan = vec![
            json!("대출"),
            format!(
                "국가 {} · 주당 {} · 연체 {}주",
                l.nation, l.weekly_payment, l.overdue_weeks
            )
            .into(),
            l.balance.to_string().into(),
        ];
        if include_lender {
            loan[1] = json!(format!(
                "국가 {} · 주당 {} · 납부 예정액 {} · 연체 {}주",
                l.nation, l.weekly_payment, l.due, l.overdue_weeks
            ));
            loan.push(json!(l.lender));
        }
        rows.push(Value::Array(loan));
    }
    for (issuer, face) in purse.bonds {
        rows.push(json!([
            "채권",
            if issuer < 0 {
                format!("국채 #{}", !issuer)
            } else {
                format!("회사채 #{issuer}")
            },
            face.to_string()
        ]))
    }
    let shares = views::shares(ctx);
    for h in shares.shares.into_iter().chain(shares.ventures) {
        rows.push(json!([
            "주식",
            format!(
                "{} #{} · 주당 {}",
                if h.venture { "선단" } else { "시설" },
                h.asset,
                h.price
            ),
            format!("{}주", h.count)
        ]))
    }
    for short in shares.shorts {
        let h = short.holding;
        let bank = short.bank;
        rows.push(json!([
            "공매도",
            format!(
                "{} #{} · 은행 {bank}",
                if h.venture { "선단" } else { "시설" },
                h.asset
            ),
            format!("{}주", h.count)
        ]))
    }
    for c in views::consignments(ctx) {
        rows.push(json!([
            "위탁",
            format!(
                "거점 {} · {} · 담보 {}개",
                c.market,
                ctx.services.database.goods[c.good as usize].key(),
                c.pledged
            ),
            format!("{}개", c.quantity)
        ]))
    }
    for b in views::player_bills(ctx) {
        rows.push(json!([
            "어음",
            format!(
                "거점 {} · 담보 {}개 · 만기 {}주차",
                b.market,
                b.pledged,
                b.due + 1
            ),
            b.outstanding.to_string()
        ]))
    }
    for l in views::licences(ctx) {
        rows.push(json!([
            "면허",
            format!(
                "국가 {} · {} #{}",
                l.nation,
                if l.base_good < 0 { "교역" } else { "판매" },
                l.base_good
            ),
            format!("{}주차 만료", l.expires_turn + 1)
        ]))
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::{Game, Side};
    use fes_data::money::LEAST_BOND_PART;
    use fes_sim::CommandResult;
    #[test]
    fn branch_and_asset_operations_with_test_capital() -> Result<(), String> {
        use fes_sim::{
            agents::{
                player::PlayerState,
                private_banks::{PrivateBanks, deposits::deposit, fund::FundVentureShares},
                securities::VentureTable,
                ventures::household_shares,
            },
            commands::support::{branch, local_continent, nodes},
            stats::Account,
            world::NodeBanks,
        };
        #[derive(Debug)]
        struct VisitBank;
        impl fes_sim::commands::Command for VisitBank {
            fn validate(&self, _: &SimContext) -> CommandResult {
                CommandResult::Ok
            }
            fn apply(&self, ctx: &mut SimContext) {
                let banks = ctx.services.get::<NodeBanks>();
                let ventures = ctx.world.get::<VentureTable>();
                let map = nodes(ctx);
                let node = (0..map.count() as i32)
                    .filter(|&node| banks.is_branch(map, node))
                    .find(|&node| {
                        (0..ventures.count()).any(|i| {
                            ventures.continent[i] == map.continent[node as usize]
                                && household_shares(&ctx.world, &ctx.services.database.config, i)
                                    > 0
                        })
                    })
                    .expect("bank at an exchange with venture shares");
                let nation = banks.nation_of(map, node);
                let bank = ctx.world.get::<PrivateBanks>().trade[nation as usize];
                ctx.world.get_mut::<PlayerState>().node = node;
                let local = local_continent(ctx);
                ctx.world.get_mut::<PlayerState>().coins[local] = 1_000_000;
                assert_eq!(
                    deposit(&mut ctx.world, Account::Player(local as i32), bank, 600_000),
                    600_000
                );
            }
        }
        let mut game = Game::new()?;
        game.0.queue(Box::new(VisitBank));
        game.0.step().map_err(|e| e.to_string())?;
        let home = game.view()?["node"].clone();
        crate::business::operate(
            &mut game.0,
            &json!({"kind":"FoundCompany","headquarters":home,"focus":0,"cost":"100"}),
            true,
        )?;
        let bank = branch(game.0.context())?;
        let before = views::purse(game.0.context()).deposits[bank];
        let v = game.view()?;
        let p = json!({"op":"BankTransfer","index":0,"value":"10"});
        execute(&mut game.0, &v["actions"], &p, true)?;
        assert!(views::purse(game.0.context()).deposits[bank] >= before + 10);
        let v = game.view()?;
        let p = json!({"op":"BankTransfer","index":1,"value":"1"});
        let deposited_state = game.bytes()?;
        let deposit = views::purse(game.0.context()).deposits[bank];
        let excess = json!({"op":"BankTransfer","index":1,"value":(deposit+1).to_string()});
        for commit in [false, true] {
            assert!(execute(&mut game.0, &v["actions"], &excess, commit).is_err());
            assert_eq!(game.bytes()?, deposited_state);
        }
        let quote = execute(&mut game.0, &v["actions"], &p, false)?;
        assert_eq!(quote["kind"], "BankTransfer");
        assert_eq!(game.bytes()?, deposited_state);
        let turn = game.0.turn();
        execute(&mut game.0, &v["actions"], &p, true)?;
        assert_eq!(game.0.turn(), turn + 1);
        assert_eq!(views::purse(game.0.context()).deposits[bank], deposit - 1);
        // Fund collateral separately so weekly interest cannot obscure the small withdrawal.
        let v = game.view()?;
        execute(
            &mut game.0,
            &v["actions"],
            &json!({"op":"BankTransfer","index":0,"value":"5000"}),
            true,
        )?;
        let state = game.bytes()?;
        let mut seasoned = Game::from_bytes(&state)?;
        assert!(settle_available(&mut seasoned, "BuyVentureShare")?);
        assert!(!settle_available(&mut seasoned, "BuyShortLicence")?);
        let early = seasoned.view()?;
        let book = &early["shortBook"];
        let market = book["markets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|market| !market["ageWeeks"].is_null())
            .expect("recorded first trade");
        assert_eq!(market["ageWeeks"], 1);
        assert_eq!(market["licensed"], false);
        let weeks = seasoned
            .0
            .context()
            .services
            .database
            .config
            .short_licence_weeks;
        for _ in 0..weeks {
            crate::journey::advance(&mut seasoned.0)?;
        }
        if std::env::var_os("V44_REPORT_FIXTURE").is_some() {
            std::fs::write("target/mature.json", seasoned.view()?.to_string())
                .map_err(|e| e.to_string())?;
        }
        assert!(settle_available(&mut seasoned, "BuyShortLicence")?);
        assert!(
            seasoned.view()?["shortBook"]["markets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|market| market["licensed"] == true && market["remainingWeeks"] == 0)
        );
        #[derive(Debug)]
        struct FundBuyers;
        impl fes_sim::commands::Command for FundBuyers {
            fn validate(&self, _: &SimContext) -> CommandResult {
                CommandResult::Ok
            }
            fn apply(&self, ctx: &mut SimContext) {
                // Households own the residual shares. Give them stock to lend after the licence year.
                let venture = ctx
                    .world
                    .get::<VentureTable>()
                    .player_shares
                    .iter()
                    .position(|&held| held > 0)
                    .expect("purchased venture");
                let funds = ctx.world.get_mut::<FundVentureShares>();
                for (id, shares) in funds.venture.iter().zip(&mut funds.shares) {
                    if *id == venture as i32 {
                        *shares = 0;
                    }
                }
                let cash = ctx.world.get_mut::<fes_sim::economy::HouseholdCash>();
                for balance in &mut cash.cash {
                    if *balance > 0 {
                        *balance += 1_000_000;
                    }
                }
            }
        }
        seasoned.0.queue(Box::new(FundBuyers));
        seasoned.0.step().map_err(|e| e.to_string())?;
        assert!(settle_available(&mut seasoned, "SellShort")?);
        let mut resumed = Game::from_bytes(&seasoned.bytes()?)?;
        let positions = views::shares(resumed.0.context()).shorts;
        let [position] = positions.as_slice() else {
            panic!("one short after reload")
        };
        let book = resumed.view()?;
        let short = &book["shortBook"]["positions"][0];
        assert_eq!(short["bank"], position.bank);
        assert_eq!(short["count"], position.holding.count);
        assert_eq!(
            short["outstanding"],
            crate::trade::amount(position.holding.outstanding)
        );
        assert_eq!(
            short["notional"],
            (i128::from(position.holding.count) * i128::from(position.holding.price)).to_string()
        );
        assert!(settle_available(&mut resumed, "CoverShort")?);
        assert!(views::shares(resumed.0.context()).shorts.is_empty());
        assert_eq!(resumed.view()?["shortBook"]["positions"], json!([]));
        let mut credit = Game::from_bytes(&state)?;
        let v = credit.view()?;
        let loan = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|action| action["op"] == "TakeLoan")
            .unwrap();
        let minimum = loan["input"]["min"].as_i64().unwrap();
        let can_borrow = credit.0.preview(&fes_sim::commands::bank::TakeLoan {
            lender: bank as i32,
            amount: minimum,
        }) == CommandResult::Ok;
        assert_eq!(!loan["options"].as_array().unwrap().is_empty(), can_borrow);
        if can_borrow {
            assert!(settle_available(&mut credit, "TakeLoan")?);
        } else {
            let invalid = json!({"op":"TakeLoan","index":0,"value":minimum.to_string()});
            assert!(execute(&mut credit.0, &v["actions"], &invalid, true).is_err());
            assert_eq!(credit.view()?, v);
        }
        {
            use fes_sim::{
                agents::{
                    bank_system::interest,
                    banks::BankState,
                    money_ledger::{path_target, raw_state_excess},
                    private_banks::lender::{LenderId, loan_rate},
                },
                commands::support::refs,
                economy::{Coinage, CurrencyState, credibility::Credibility},
                stats::TransferKind,
            };

            #[derive(Debug)]
            struct FundPolicyReserve;
            impl fes_sim::commands::Command for FundPolicyReserve {
                fn validate(&self, _: &SimContext) -> CommandResult {
                    CommandResult::Ok
                }
                fn apply(&self, ctx: &mut SimContext) {
                    let nation = branch(ctx).expect("company is at the branch");
                    let continent = local_continent(ctx);
                    let r = refs(ctx);
                    let excess =
                        raw_state_excess(&ctx.world, r.nodes, r.banks, &r.db.config, nation as i32);
                    // Leave room for both policy lending and the fixture week's scheduled spending.
                    let added = path_target(&ctx.world, continent as i32) - excess.min(0);
                    ctx.world.get_mut::<BankState>().reserve[nation] += added;
                    ctx.world.get_mut::<CurrencyState>().coin_supply[continent] += added;
                    ctx.world.get_mut::<Credibility>().start_supply[continent] += added;
                    let coinage = ctx.world.get_mut::<Coinage>();
                    let (issuer, fineness, _) = coinage.rows(continent as i32).next().unwrap();
                    coinage.book(continent as i32, issuer, fineness, added);
                }
            }

            let mut policy = Game::from_bytes(&state)?;
            policy.0.queue(Box::new(FundPolicyReserve));
            policy.0.step().map_err(|e| e.to_string())?;
            let ctx = policy.0.context();
            let lender = LenderId::national(bank as i32);
            let term = ctx.services.database.config.loan_term_weeks;
            let principal = minimum * i64::from(term);
            let gross = principal + interest(loan_rate(&ctx.world, lender), principal, term);
            let request = fes_sim::commands::bank::TakeLoan {
                lender: lender.0,
                amount: principal,
            };
            let preview = policy.0.preview(&request);
            assert_eq!(preview, CommandResult::Ok, "funded national policy loan");
            let actions = policy.view()?["actions"].clone();
            let take = json!({"op":"TakeLoan","index":0,"value":principal.to_string()});
            let player = Account::Player(local_continent(policy.0.context()) as i32);
            let before = policy.bytes()?;
            let quote = execute(&mut policy.0, &actions, &take, false)?;
            assert_eq!(quote["args"]["lender"], lender.0);
            assert_eq!(policy.bytes()?, before);
            let receipt = execute(&mut policy.0, &actions, &take, true)?;
            assert_eq!(receipt["args"], quote["args"]);
            let paid_out: i64 = policy
                .0
                .world()
                .journal
                .records()
                .iter()
                .filter(|entry| {
                    entry.turn == policy.0.turn() - 1
                        && entry.payer == lender.capital_account()
                        && entry.payee == player
                        && entry.kind == TransferKind::Loan
                })
                .map(|entry| entry.amount)
                .sum();
            assert_eq!(paid_out, principal);
            let saved = policy.view()?;
            let mut policy = Game::from_bytes(&policy.bytes()?)?;
            assert_eq!(policy.view()?, saved);
            let purse = views::purse(policy.0.context());
            let [loan] = purse.loans.as_slice() else {
                panic!("one national policy loan after reload");
            };
            assert_eq!(loan.lender, lender.0);
            assert_eq!(
                loan.weekly_payment,
                (gross + i64::from(term) - 1) / i64::from(term)
            );
            assert!(loan.balance > 0 && loan.balance <= gross);

            let balance = loan.balance;
            let amount = balance + 500;
            let repay = json!({"op":"RepayLoan","index":0,"value":amount.to_string()});
            let before = policy.bytes()?;
            let quote = execute(&mut policy.0, &saved["actions"], &repay, false)?;
            assert_eq!(quote["args"]["lender"], lender.0);
            assert_eq!(policy.bytes()?, before);
            let receipt = execute(&mut policy.0, &saved["actions"], &repay, true)?;
            assert_eq!(receipt["audit"], quote["audit"]);
            assert_eq!(receipt["audit"]["requested"], amount.to_string());
            assert_eq!(receipt["audit"]["paid"], balance.to_string());
            assert_eq!(receipt["audit"]["after"], "0");
            // A settled week can also pay unrelated income into the wallet.
            let repaid: i64 = policy
                .0
                .world()
                .journal
                .records()
                .iter()
                .filter(|entry| {
                    entry.turn == policy.0.turn() - 1
                        && entry.payer == player
                        && ((entry.kind == TransferKind::Repay
                            && entry.payee == lender.capital_account())
                            || (entry.kind == TransferKind::Interest
                                && entry.payee == lender.interest_account()))
                })
                .map(|entry| entry.amount)
                .sum();
            assert_eq!(repaid, balance);
            let policy = Game::from_bytes(&policy.bytes()?)?;
            assert!(views::purse(policy.0.context()).loans.is_empty());
        }
        let mut completed = vec![];
        for op in [
            "BuyBond",
            "BuyShare",
            "BuyPlot",
            "BuyShortLicence",
            "BuyTradeLicense",
            "JoinGuild",
            "BuildRoad",
            "BuyVentureShare",
            "Exchange",
        ] {
            let mut test = Game::from_bytes(&state)?;
            let v = test.view()?;
            let action = v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["op"] == op)
                .unwrap();
            for index in 0..action["options"].as_array().unwrap().len().min(8) {
                let mut payload = json!({"op":op,"index":index});
                if !action["input"].is_null() {
                    payload["value"] = json!(match op {
                        "BuyBond" => (2 * LEAST_BOND_PART).to_string(),
                        "Exchange" => "100".to_owned(),
                        _ => "1".to_owned(),
                    });
                }
                let Ok(preview) = execute(&mut test.0, &v["actions"], &payload, false) else {
                    continue;
                };
                let purchase = matches!(op, "BuyShare" | "BuyVentureShare");
                if purchase {
                    let ctx = test.0.context();
                    assert_eq!(preview["paymentContinent"], local_continent(ctx));
                    assert!(preview["priceContinent"].is_number());
                    let paid = preview["total"].as_str().unwrap().parse::<i64>().unwrap();
                    assert!(paid > 0);
                    let left = local_coins(ctx) - paid;
                    assert_eq!(preview["cashAfterOrder"], left.to_string());
                    assert_eq!(test.bytes()?, state);
                }
                let receipt = execute(&mut test.0, &v["actions"], &payload, true)?;
                if purchase {
                    assert!(receipt.get("paymentContinent").is_none());
                }
                assert_eq!(receipt["kind"], op);
                assert_eq!(Game::from_bytes(&test.bytes()?)?.view()?, test.view()?);
                completed.push(op);
                let follow_up = match op {
                    "BuyBond" => Some("SellBond"),
                    "BuyShare" => Some("SellShare"),
                    "BuyVentureShare" => Some("SellVentureShare"),
                    "BuyShortLicence" => Some("SellShort"),
                    _ => None,
                };
                if let Some(next) = follow_up
                    && settle_available(&mut test, next)?
                {
                    completed.push(next);
                    if next == "SellShort" && settle_available(&mut test, "CoverShort")? {
                        completed.push("CoverShort");
                    }
                }
                break;
            }
        }
        println!("Bank fixture applied {completed:?}");
        assert!(completed.contains(&"BuyShare"));
        assert!(completed.contains(&"SellBond"));
        assert!(completed.contains(&"SellShare"));
        assert!(completed.contains(&"SellVentureShare"));
        Ok(())
    }
    #[test]
    fn catalog_round_trip_and_input_boundaries() -> Result<(), String> {
        let mut game = Game::new()?;
        let v = game.view()?;
        let actions = &v["actions"];
        let names: std::collections::BTreeSet<_> = actions
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["op"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), actions.as_array().unwrap().len());
        assert!(names.contains("BuyHoard") && names.contains("SellHoard"));
        assert!(names.contains("TakeUpRight"));
        let args = json!({"guild":0,"good":1,"to_hall":true,"issuer":-1,"issuer_kind":1,"facility":1,"kind":0,"group":1,"method":"InsuranceReserve","nation":0,"lender":0,"direction":1,"policy":0,"base_good":-1,"from_continent":0,"to_continent":1,"destination":1,"asset":0,"continent":0,"bank":0,"fineness":1000});
        for action in actions.as_array().unwrap() {
            let op = action["op"].as_str().unwrap();
            let mut sample = args.clone();
            sample["venture"] = if op.ends_with("Short") {
                json!(false)
            } else {
                json!(1)
            };
            command(op, &sample, 1).map_err(|error| format!("{op} sample: {error}"))?;
            for choice in action["options"].as_array().unwrap() {
                command(op, &choice["args"], 1).map_err(|error| format!("{op} option: {error}"))?;
            }
        }
        let fake = json!([{"op":"BankTransfer","options":[{"args":{},"negative":true}],"input":{"min":1}}]);
        let mut p = json!({"op":"BankTransfer","index":0,"value":"9007199254740993"});
        assert_eq!(selection(&fake, &p)?.2, -9_007_199_254_740_993);
        for bad in [
            json!("-1"),
            json!("0"),
            json!("1e3"),
            json!(4),
            json!("9223372036854775808"),
        ] {
            p["value"] = bad;
            assert!(selection(&fake, &p).is_err());
        }
        assert!(selection(&fake, &json!({"op":"BankTransfer","index":1,"value":"1"})).is_err());
        assert!(
            selection(
                &fake,
                &json!({"op":"BankTransfer","index":0,"value":"1","negative":false})
            )
            .is_err()
        );
        assert!(command("BuyShare", &args, 2147483648).is_err());
        game.trade(Side::Buy, true, 4, 1)?;
        let before = game.view()?;
        let actions = &before["actions"];
        let p = json!({"op":"ConsignGoods","index":0,"value":"1"});
        execute(&mut game.0, actions, &p, false)?;
        assert_eq!(game.view()?, before);
        let row = execute(&mut game.0, actions, &p, true)?;
        assert!(row["detail"].is_string());
        let after = game.view()?;
        assert_eq!(
            after["week"].as_i64(),
            Some(before["week"].as_i64().unwrap() + 1)
        );
        assert_eq!(Game::from_bytes(&game.bytes()?)?.view()?, after);
        assert!(settle_available(&mut game, "WithdrawConsignment")?);
        Ok(())
    }

    fn settle_available(game: &mut Game, op: &str) -> Result<bool, String> {
        let before = game.view()?;
        let actions = &before["actions"];
        let action = actions
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["op"] == op)
            .unwrap();
        for index in 0..action["options"].as_array().unwrap().len() {
            let mut payload = json!({"op":op,"index":index});
            if !action["input"].is_null() {
                payload["value"] = json!(match op {
                    "SellShort" => "5".to_owned(),
                    "CoverShort" => views::shares(game.0.context()).shorts[0]
                        .holding
                        .count
                        .to_string(),
                    _ => action["input"]["min"].as_i64().unwrap().to_string(),
                });
            }
            let preview = execute(&mut game.0, actions, &payload, false);
            assert_eq!(game.view()?, before);
            if preview.is_err() {
                continue;
            }
            let row = execute(&mut game.0, actions, &payload, true)?;
            assert_eq!(row["kind"], op);
            let after = game.view()?;
            assert_eq!(
                after["week"].as_i64().unwrap(),
                before["week"].as_i64().unwrap() + 1
            );
            assert_eq!(Game::from_bytes(&game.bytes()?)?.view()?, after);
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod company_equity_tests {
    use super::*;

    #[test]
    fn company_preview_keeps_signed_wallet_changes_by_currency() {
        assert_eq!(
            company_cash_changes(&[500, 100, 409], &[295, 9_007_199_254_741_093, 409]),
            vec![
                json!({"continent":0,"coins":"-205"}),
                json!({"continent":1,"coins":"9007199254740993"}),
            ]
        );
    }

    #[test]
    fn company_share_orders_use_the_listed_issuer_and_keep_large_counts() {
        let buy = json!({
            "op":"BuyCompanyShare","options":[{"args":{"company":42}}],
            "input":{"key":"count","min":1}
        });
        let sell = json!({
            "op":"SellCompanyShare","options":[{"args":{"company":42}}],
            "input":{"key":"count","min":1}
        });
        let actions = json!([buy, sell]);
        let count = 2_147_483_648;
        assert_eq!(
            selected_command(
                &actions,
                &json!({"op":"BuyCompanyShare","index":0,"value":count.to_string()})
            ),
            Ok(PlayerCommand::BuyCompanyShare { company: 42, count })
        );
        assert_eq!(
            selected_command(
                &actions,
                &json!({"op":"SellCompanyShare","index":0,"value":"2"})
            ),
            Ok(PlayerCommand::SellCompanyShare {
                company: 42,
                count: 2
            })
        );
        assert!(
            selected_command(
                &actions,
                &json!({"op":"SellCompanyShare","index":0,"value":"2","company":43})
            )
            .is_err()
        );
    }
}
