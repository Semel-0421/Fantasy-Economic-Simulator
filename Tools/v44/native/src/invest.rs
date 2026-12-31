use fes_data::money::LEAST_BOND_PART;
use fes_sim::{
    SimContext,
    agents::{
        asset_prices::{share_price, venture_price},
        groups::{GroupTable, KIND_POSTAL_BANK},
        purses::PurseState,
        share_capital::{ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer, outstanding},
        shorts::{short_continent, short_households},
    },
    clock::WEEKS_PER_YEAR,
    commands::{
        CommandResult,
        player_command::PlayerCommand as P,
        support::{branch, refs},
    },
    views,
    world::NodeBanks,
};
use serde_json::{Value, json};

pub fn short_book(ctx: &SimContext) -> Value {
    let cfg = &ctx.services.database.config;
    let markets: Vec<_> = views::stock_markets(ctx).into_iter().map(|m| {
        let traded = m.first_trade >= 0;
        json!({
            "continent":m.continent, "licensed":m.licensed, "tradable":m.tradable,
            "firstWeek":traded.then_some(m.first_trade + 1),
            "ageWeeks":traded.then_some(ctx.turn() - m.first_trade),
            "remainingWeeks":traded.then_some((cfg.short_licence_weeks - (ctx.turn() - m.first_trade)).max(0))
        })
    }).collect();
    let mut margins = std::collections::BTreeMap::new();
    let positions: Vec<_> = views::shares(ctx)
        .shorts
        .into_iter()
        .map(|short| {
            margins.entry(short.bank).or_insert_with(|| {
                json!({
                    "bank":short.bank,
                    "margin":crate::trade::amount(short.margin),
                    "marginRequired":crate::trade::amount(short.margin_required),
                    "callLine":crate::trade::amount(short.call_line),
                    "coverTurn":short.cover_turn,
                    "underCallLine":short.margin < short.call_line,
                })
            });
            let h = short.holding;
            let notional = i128::from(h.count) * i128::from(h.price);
            json!({
                "venture":h.venture, "asset":h.asset, "continent":h.continent, "bank":short.bank,
                "count":h.count, "outstanding":crate::trade::amount(h.outstanding),
                "price":crate::trade::amount(h.price), "notional":notional.to_string(),
                "proceeds":crate::trade::amount(short.proceeds),
                "entryPrice":crate::trade::amount(short.entry_price),
                "canBorrow":short.can_borrow,
            })
        })
        .collect();
    json!({
        "markets":markets, "positions":positions, "margins":margins.into_values().collect::<Vec<_>>(),
        "terms":{
            "licenceWeeks":cfg.short_licence_weeks,
            "licenceDeposit":crate::trade::amount(cfg.short_licence_deposit),
            "licenceFee":crate::trade::amount(cfg.short_licence_fee),
            "openPermille":cfg.short_open_share.mul_int(1000),
            "callPermille":cfg.short_call_share.mul_int(1000),
            "annualFeePermille":cfg.short_fee.mul_int(1000),
            "callWeeks":cfg.margin_call_weeks
        }
    })
}

pub fn holdings(ctx: &SimContext) -> Value {
    let world = &ctx.world;
    let r = refs(ctx);
    let Some(capital) = world.try_get::<ShareCapital>() else {
        return json!([]);
    };
    let shares = views::shares(ctx);
    let mut positions = std::collections::BTreeMap::new();
    for h in shares.shares.into_iter().chain(shares.ventures) {
        positions.insert(
            (if h.venture { 2 } else { 1 }, h.asset),
            (h.count, h.price, h.continent, h.outstanding, h.change),
        );
    }
    let mut rights = std::collections::BTreeMap::<_, Vec<_>>::new();
    for right in &capital.rights {
        let (kind, asset) = (right.issuer_kind, right.issuer);
        let (venture, issuer) = match ShareIssuer::from_code(kind, asset) {
            Some(issuer @ ShareIssuer::Facility(_)) => (false, issuer),
            Some(issuer @ ShareIssuer::Venture(_)) => (true, issuer),
            _ => continue,
        };
        positions.entry((kind, asset)).or_insert_with(|| {
            let price = if venture {
                venture_price(world, &r.db.config, asset as usize)
            } else {
                share_price(world, r, asset as usize)
            };
            (
                0,
                price,
                short_continent(world, r, venture, asset),
                outstanding(world, &r.db.config, issuer),
                0,
            )
        });
        rights.entry((kind, asset)).or_default().push(json!({
            "week":right.lapses_turn + 1,"count":right.count.to_string(),
            "priceE4":right.price.mul_int(10_000).to_string()
        }));
    }
    let mut records = std::collections::BTreeMap::<_, Vec<_>>::new();
    for record in capital
        .records
        .iter()
        .rev()
        .filter(|r| r.turn > ctx.turn() - WEEKS_PER_YEAR)
    {
        let key = (record.issuer_kind, record.issuer);
        if positions.contains_key(&key) {
            records.entry(key).or_default().push(record);
        }
    }
    Value::Array(
        positions
            .into_iter()
            .map(
                |(key @ (kind, asset), (held, price, continent, outstanding, change))| {
                    let history = records
                        .remove(&key)
                        .map_or_else(Vec::new, |rows| share_history(outstanding, rows));
                    json!({"venture":kind == 2,"asset":asset,"continent":continent,
            "held":held.to_string(),"price":price.to_string(),"outstanding":outstanding.to_string(),
            "change":history.first().and_then(|r|r["change"].as_u64()).unwrap_or(u64::from(change)),
            "history":history,"rights":rights.remove(&key).unwrap_or_default()})
                },
            )
            .collect(),
    )
}

fn share_history(outstanding: i64, rows: Vec<&ShareChangeRecord>) -> Vec<Value> {
    let mut after = outstanding;
    let mut history = Vec::new();
    for record in rows {
        let written_off = record.change == ShareChange::WriteOff as u8;
        let next = if written_off { 0 } else { after };
        let Some(before) = next.checked_sub(record.shares).filter(|&n| n >= 0) else {
            break;
        };
        history.push(json!({"week":record.turn+1,"change":record.change,
            "shares":record.shares.to_string(),"before":before.to_string(),"after":next.to_string()}));
        if written_off {
            break;
        }
        after = before;
    }
    history
}

pub fn actions(ctx: &SimContext, private_banks: &[views::BankView]) -> Vec<Value> {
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
            if valid(P::BuyBond {
                issuer,
                amount: LEAST_BOND_PART,
            }) {
                bonds.push(opt.clone());
            }
            if held >= LEAST_BOND_PART {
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
    let markets = views::stock_markets(ctx);
    let r = refs(ctx);
    let bank_label = |bank: &views::BankView| {
        let name = if bank.kind == KIND_POSTAL_BANK {
            "우편은행"
        } else {
            "무역은행"
        };
        format!("{name} #{}", bank.bank)
    };
    let mut list = |venture: bool, asset: i32, price: i64, held: i32, room: i32, tradable: u8| {
        let name = if venture { "선단" } else { "시설" };
        let label = format!("{name} #{asset} · 주당 {price} · 보유 {held}주");
        let args = if venture {
            json!({"venture":asset})
        } else {
            json!({"facility":asset})
        };
        if room > 0 {
            buy[venture as usize].push(
                json!({"label":format!("{label} · 매물 {room}주"),"args":args,"tradable":tradable}),
            );
        }
        if held > 0 {
            sell[venture as usize].push(json!({"label":label,"args":args,"tradable":tradable}));
        }
        let args = json!({"venture":venture,"asset":asset});
        let nation = short_households(&ctx.world, r, venture, asset);
        for bank in private_banks.iter().filter(|bank| bank.nation == nation) {
            let max = positions
                .iter()
                .find(|short| {
                    short.bank == bank.bank
                        && short.holding.venture == venture
                        && short.holding.asset == asset
                })
                .map(|short| short.can_borrow);
            if max.map_or_else(
                || {
                    valid(P::SellShort {
                        venture,
                        asset,
                        count: 1,
                        bank: bank.bank,
                    })
                },
                |count| count > 0,
            ) {
                shorts.push(json!({
                    "label":format!("{label} · {}",bank_label(bank)),
                    "args":{"venture":venture,"asset":asset,"bank":bank.bank},
                    "max":max,"tradable":tradable,
                }));
            }
        }
        if let Some(short) = positions
            .iter()
            .find(|short| short.holding.venture == venture && short.holding.asset == asset)
        {
            covers.push(
                json!({"label":format!("{label} · 미상환 {}주",short.holding.count),"args":args,"tradable":tradable}),
            );
        }
    };
    for market in markets.iter().filter(|market| market.tradable != 0) {
        for f in views::exchange_of(ctx, market.continent) {
            list(false, f.facility, f.price, f.held, f.room, market.tradable);
        }
        for v in views::venture_exchange_of(ctx, market.continent) {
            list(
                true,
                v.venture,
                v.price,
                v.held,
                v.on_offer,
                market.tradable,
            );
        }
    }
    let mut licences = Vec::new();
    let nodes = r.nodes;
    let banks = ctx.services.get::<NodeBanks>();
    for bank in private_banks {
        let continent = nodes.continent[banks.nation_node(nodes, bank.nation) as usize];
        if valid(P::BuyShortLicence {
            continent,
            bank: bank.bank,
        }) {
            licences.push(json!({
                "label":format!("대륙 #{continent} · {}",bank_label(bank)),
                "args":{"continent":continent,"bank":bank.bank}
            }));
        }
    }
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
            "상장 대륙의 은행 지점이나 통합 거래소에서 거래합니다.",
            &buy[0],
        ),
        action(
            "SellShare",
            "시설 주식 매도",
            "회사가 먼저 사고 현지 가계도 여유 자금으로 매수합니다. 체결되지 않은 주식은 계속 보유합니다.",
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
            "상장 대륙의 은행 지점이나 통합 거래소에서 거래합니다.",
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

fn action(op: &str, title: &str, note: &str, options: &[Value]) -> Value {
    let input = if op.ends_with("Bond") {
        json!({"key":"amount","label":"액면 금액","min":LEAST_BOND_PART})
    } else {
        json!({"key":"count","label":"수량(주)","min":1})
    };
    json!({"op":op,"title":title,"note":note,"options":options,"input":input})
}

pub fn add_company_actions(ctx: &SimContext, actions: &mut Vec<Value>) {
    let [buy_company, sell_company] = crate::equities::options(ctx);
    if !buy_company.is_empty() {
        actions.push(action(
            "BuyCompanyShare",
            "상회 주식 매수",
            "상장 대륙의 은행 지점이나 통합 거래소에서 거래합니다.",
            &buy_company,
        ));
    }
    if !sell_company.is_empty() {
        actions.push(action(
            "SellCompanyShare",
            "상회 주식 매도",
            "가계의 매수 자금에 따라 일부만 체결될 수 있습니다.",
            &sell_company,
        ));
    }
}

/// Published market data is fetched by the counter without changing the replay view.
pub fn publication(ctx: &SimContext) -> Value {
    use fes_sim::world::NodeTable;

    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let exchanges: Vec<_> = views::unified_exchanges(ctx)
        .into_iter()
        .enumerate()
        .filter(|&(_, node)| node >= 0)
        .map(|(nation, node)| {
            let nation = banks.nation_node(nodes, nation as i32);
            json!({"nation":nation,"node":node,"continent":nodes.continent[node as usize]})
        })
        .collect();
    let markets: Vec<_> = views::stock_markets(ctx)
        .into_iter()
        .map(|market| {
            let continent = market.continent;
            let facilities: Vec<_> = views::exchange_of(ctx, continent)
                .into_iter()
                .map(|f| {
                    json!({"id":f.facility,"key":f.name,"node":f.node,
                    "price":f.price.to_string(),"held":f.held,"room":f.room,"nation":f.nation})
                })
                .collect();
            let fleet: Vec<_> = views::venture_exchange_of(ctx, continent)
                .into_iter()
                .map(|v| {
                    json!({"id":v.venture,"node":v.port,"destination":v.destination,
                        "price":v.price.to_string(),"held":v.held,"room":v.on_offer})
                })
                .collect();
            json!({
                "continent":continent,"tradable":market.tradable,"phase":market.phase,
                "premium":market.premium.mul_int(10_000),
                "leverage":market.leverage.mul_int(10_000),
                "creditGrowth":market.credit_growth.mul_int(10_000),
                "shortInterest":market.short_interest.mul_int(10_000),
                "licensed":market.licensed,"firstTrade":market.first_trade,
                "facilities":facilities,"fleet":fleet,
            })
        })
        .collect();
    json!({"markets":markets,"exchanges":exchanges,"companies":crate::equities::companies(ctx)})
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn issuance_history_checks_outstanding_walk_back_to_the_last_writeoff() {
        for start in [1, 100, i64::MAX - 15] {
            let changes = [
                ShareChangeRecord {
                    shares: -30,
                    change: ShareChange::WriteOff as u8,
                    ..Default::default()
                },
                ShareChangeRecord {
                    shares: 8,
                    change: ShareChange::PaidIssue as u8,
                    ..Default::default()
                },
                ShareChangeRecord {
                    shares: -3,
                    change: ShareChange::BuyBack as u8,
                    ..Default::default()
                },
            ];
            let history = share_history(start + 5, changes.iter().rev().collect());
            let [latest, issued, written_off] = history.as_slice() else {
                panic!("all statements through the write-off must be shown");
            };
            assert_eq!(latest["after"], (start + 5).to_string());
            assert_eq!(latest["before"], issued["after"]);
            assert_eq!(issued["before"], start.to_string());
            assert_eq!(written_off["before"], "30");
            assert_eq!(written_off["after"], "0");
        }
    }
}
