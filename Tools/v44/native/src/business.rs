//! Native business commands. Only the engine decides whether a transaction is allowed.
#[cfg(test)]
use fes_sim::{CommandResult, agents::investment::repurpose_cost};
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation,
    agents::{FacilityTable, investment::expansion_cost},
    clock::WEEKS_PER_YEAR,
    commands::support::local_coins,
};
use serde_json::{Value, json};

const INVALID: &str = "사업 명령의 입력값을 확인하세요.";

pub(crate) fn parse(p: &Value) -> Result<PlayerCommand, &'static str> {
    use PlayerCommand::*;
    let number = |key: &str| {
        p[key]
            .as_u64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(INVALID)
    };
    let code = |key: &str| u8::try_from(number(key)?).map_err(|_| INVALID);
    let flag = |key: &str| p[key].as_bool().ok_or(INVALID);
    let decimal = |key: &str| {
        let s = p[key].as_str().ok_or(INVALID)?;
        if s.len() > 20
            || !s
                .strip_prefix('-')
                .unwrap_or(s)
                .bytes()
                .all(|b| b.is_ascii_digit())
        {
            return Err(INVALID);
        }
        s.parse::<i64>().map_err(|_| INVALID)
    };
    let facility = || number("facility");
    let (cmd, count) = match p["kind"].as_str().ok_or(INVALID)? {
        "FoundCompany" => (
            FoundCompany {
                headquarters: number("headquarters")?,
                focus: code("focus")?,
                cost: decimal("cost")?,
            },
            4,
        ),
        "BuyFacility" => (
            BuyFacility {
                facility: facility()?,
                price: decimal("price")?,
                axis: code("axis")?,
            },
            4,
        ),
        "MoveFacilityCash" => (
            MoveFacilityCash {
                facility: facility()?,
                amount: decimal("amount")?,
            },
            3,
        ),
        "SetFacilityControl" => (
            SetFacilityControl {
                facility: facility()?,
                mode: code("mode")?,
            },
            3,
        ),
        "SetFacilityRequests" => (
            SetFacilityRequests {
                facility: facility()?,
                on: flag("on")?,
            },
            3,
        ),
        "BuyMiningRight" => (
            BuyMiningRight {
                facility: facility()?,
            },
            2,
        ),
        "ExpandFacility" => (
            ExpandFacility {
                facility: facility()?,
            },
            2,
        ),
        "ChangeMethod" => (
            ChangeMethod {
                facility: facility()?,
                method: code("method")?,
            },
            3,
        ),
        "RepurposeFacility" => (
            RepurposeFacility {
                facility: facility()?,
                def_key: p["def_key"].as_str().ok_or(INVALID)?.to_owned(),
            },
            3,
        ),
        "MoveCargo" => (
            MoveCargo {
                facility: facility()?,
                good: number("good")?,
                quantity: i32::try_from(decimal("quantity")?).map_err(|_| INVALID)?,
                to_warehouse: flag("to_warehouse")?,
            },
            5,
        ),
        "FoundResearchHouse" => (FoundResearchHouse, 1),
        "RaiseResearchHouse" => (
            RaiseResearchHouse {
                slot: code("slot")?,
            },
            2,
        ),
        "StartResearch" => {
            use fes_sim::agents::research::Aim;
            let years = code("years")?;
            if !fes_sim::agents::research::TERMS.contains(&years) {
                return Err(INVALID);
            }
            let aim = if p.get("tech").is_some() {
                Aim::Node(code("tech")?)
            } else {
                Aim::Quality(number("trade")?)
            };
            (
                StartResearch {
                    slot: code("slot")?,
                    aim,
                    years,
                },
                4,
            )
        }
        "StopResearch" => (
            StopResearch {
                slot: code("slot")?,
            },
            2,
        ),
        "SellRight" => (
            SellRight {
                nation: number("nation")?,
                tech: code("tech")?,
            },
            3,
        ),
        "BuyUse" => (
            BuyUse {
                nation: number("nation")?,
                tech: code("tech")?,
            },
            3,
        ),
        _ => return Err(INVALID),
    };
    // All required keys were read. Reject extra fields before copying into the journal.
    if p.as_object().ok_or(INVALID)?.len() != count {
        return Err(INVALID);
    }
    Ok(cmd)
}

// Called only after engine validation, which checks facility indices and allowed uses.
fn debit(ctx: &SimContext, cmd: &PlayerCommand) -> Result<i64, &'static str> {
    use PlayerCommand::*;
    let db = &ctx.services.database;
    Ok(match cmd {
        FoundCompany { cost, .. } => *cost,
        BuyFacility { price, .. } => *price,
        MoveFacilityCash { amount, .. } => *amount,
        BuyMiningRight { facility } => {
            fes_sim::economy::mining_rights::offer(&ctx.world, &ctx.services, *facility as usize)
                .map_err(|_| INVALID)?
                .fee
        }
        ExpandFacility { facility } => {
            let table = ctx.world.get::<FacilityTable>();
            let f = *facility as usize;
            expansion_cost(
                &db.facilities[table.def_index[f] as usize],
                table.level[f],
                &db.config,
            )
        }
        SetFacilityControl { .. } | SetFacilityRequests { .. } | MoveCargo { .. } => 0,
        _ => return Err(INVALID),
    })
}

pub fn operate(
    game: &mut Simulation,
    p: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let requested = parse(p)?;
    if game.is_scenario() && matches!(requested, PlayerCommand::ChangeMethod { .. }) {
        return Err(INVALID.into());
    }
    let cmd = requested.clone().into_command();
    if let Some(reason) = game.preview(cmd.as_ref()).reject() {
        return Err(reason.into());
    }
    if let PlayerCommand::BuyFacility {
        facility, price, ..
    } = requested
    {
        let ctx = game.context();
        let ask = fes_sim::agents::asset_prices::asking_price(
            &ctx.world,
            fes_sim::commands::support::refs(ctx),
            facility as usize,
        );
        if price != ask {
            return Err("시설은 매도자의 요구액으로만 매입할 수 있습니다.".into());
        }
    }
    let research = fes_sim::commands::research::quote(game.context(), &requested);
    if game.is_scenario() && research.is_some() {
        return Err(INVALID.into());
    }
    let before = research.map_or_else(|| local_coins(game.context()), |(cash, _)| cash);
    // The engine chooses and buys machines as part of a change of use or method.
    let cost = match requested {
        PlayerCommand::ChangeMethod { .. } | PlayerCommand::RepurposeFacility { .. } => {
            let preview = game.preview_queued(cmd.as_ref());
            if let Some(error) = preview.error {
                return Err(error.into());
            }
            let after = crate::trade::cash(&preview.purse)?;
            before.checked_sub(after).ok_or(INVALID)?
        }
        _ => match research {
            Some((_, cost)) => cost,
            None => debit(game.context(), &requested)?,
        },
    };
    let balance = before.checked_sub(cost).ok_or(INVALID)?;
    // This is the requested quantity for cargo. The engine may move a partial load.
    let mut row = p.clone();
    row["action"] = json!("business");
    if research.is_some() {
        row["companyFunds"] = json!(true);
    }
    row["committed"] = json!(commit);
    row["cost"] = json!(cost.to_string());
    row["before"] = json!(before.to_string());
    row["balance"] = json!(balance.to_string());
    if !commit && matches!(requested, PlayerCommand::ChangeMethod { .. }) {
        let rules = &game.context().services.database.config.eras;
        let rest_weeks = rules.change_rest_years * WEEKS_PER_YEAR;
        // The current command spends a week even when the workshop has no rest period.
        row["nextChangeWeek"] = json!(i64::from(game.turn()) + i64::from(rest_weeks.max(1)) + 1);
    }
    if let PlayerCommand::BuyMiningRight { facility } = &requested {
        let rights = game.context().world.get::<fes_sim::economy::MiningRights>();
        row["renewal"] = json!(
            rights
                .row(*facility as usize)
                .is_some_and(|i| game.turn() <= rights.expires_turn[i])
        );
    }
    if let PlayerCommand::MoveCargo { good, .. } = &requested {
        row["name"] = json!(game.context().services.database.goods[*good as usize].key());
    }
    if commit {
        let turn = game.turn();
        game.queue(cmd);
        let report = game
            .step()
            .map_err(|_| "사업 명령 처리 중 오류가 발생했습니다.")?;
        crate::session::check_report(&report)?;
        row["messages"] = crate::story::messages(&report);
        let applied=report.events.iter().any(|event|matches!(event,SimEventRecord::CommandApplied{command:Some(command),turn:t} if command==&requested && *t==turn));
        if let PlayerCommand::BuyMiningRight { facility } = &requested {
            let end = report
                .events
                .iter()
                .find_map(|event| match event {
                    SimEventRecord::MiningRightGranted(right)
                        if right.facility == *facility && right.fee == cost =>
                    {
                        Some(right.expires_turn)
                    }
                    _ => None,
                })
                .ok_or("광업권 발급 내역을 확인할 수 없습니다.")?;
            // Turns start at zero. The expiry is exclusive, so this is the last displayed week.
            row["validThrough"] = json!(end);
        }
        if let PlayerCommand::MoveCargo {
            facility,
            good,
            quantity,
            to_warehouse,
        } = &requested
        {
            let moved = report
                .events
                .iter()
                .find_map(|event| match event {
                    SimEventRecord::CargoMoved(m)
                        if (m.facility, m.good, m.requested, m.to_warehouse)
                            == (*facility, *good, *quantity, *to_warehouse) =>
                    {
                        Some(m.moved)
                    }
                    _ => None,
                })
                .filter(|n| *n > 0 && *n <= *quantity)
                .ok_or("창고 이동량을 확인할 수 없습니다.")?;
            row["moved"] = json!(moved);
        }
        if !applied || report.turn != turn || game.turn() != turn + 1 {
            return Err("사업 명령 처리 결과를 확인할 수 없습니다.".into());
        }
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::Game;

    #[test]
    fn strict_business_fields() {
        assert!(matches!(
            parse(&json!({"kind":"ChangeMethod","facility":0,"method":2})),
            Ok(PlayerCommand::ChangeMethod {
                facility: 0,
                method: 2
            })
        ));
        assert!(matches!(
            parse(&json!({"kind":"BuyMiningRight","facility":1})),
            Ok(PlayerCommand::BuyMiningRight { facility: 1 })
        ));
        for p in [
            json!({"kind":"ChangeMethod","facility":0,"method":256}),
            json!({"kind":"ChangeMethod","facility":0,"method":"2"}),
            json!({"kind":"ChangeMethod","facility":0,"method":2,"cost":"0"}),
            json!({"kind":"ChangeMethod","facility":-1,"method":2}),
            json!({"kind":"MoveFacilityCash","facility":1,"amount":123}),
            json!({"kind":"ExpandFacility","facility":4294967296_i64}),
            json!({"kind":"SetFacilityRequests","facility":0,"on":1}),
            json!({"kind":"SetFacilityControl","facility":0,"mode":256}),
            json!({"kind":"BuyFacility","facility":0,"price":"1e3","axis":0}),
            json!({"kind":"MoveCargo","facility":1,"good":0,"quantity":"2147483648","to_warehouse":true}),
            json!({"kind":"RepurposeFacility","facility":0,"def_key":"test","cost":"0"}),
            json!({"kind":"BankTransfer","amount":"100"}),
            json!({"kind":"BuyMiningRight","facility":0,"fee":"0"}),
        ] {
            assert!(parse(&p).is_err(), "{p}");
        }
        assert_eq!(
            parse(&json!({"kind":"MoveFacilityCash","facility":1,"amount":"-9007199254740993"})),
            Ok(PlayerCommand::MoveFacilityCash {
                facility: 1,
                amount: -9_007_199_254_740_993
            })
        );
    }

    #[test]
    fn warehouse_round_trip_with_funded_player() -> Result<(), String> {
        use fes_sim::{
            agents::{asset_prices::asking_price, facilities::OWNER_NPC, player::PlayerState},
            commands::support::{local_continent, player, refs},
        };

        const WAREHOUSE_CASH: i64 = 50;
        let mut game = Game::new()?;
        let good = fes_sim::views::goods(game.0.context())
            .into_iter()
            .find(|good| good.key == "cheese@low")
            .expect("test cargo")
            .id;
        game.trade(crate::trade::Side::Buy, true, good as u32, 1)?;
        super::asset_tests::fixture(
            &mut game,
            |ctx, _| {
                let table = ctx.world.get::<FacilityTable>();
                let here = player(ctx).node;
                let db = &ctx.services.database;
                let budget = (0..table.count())
                    .filter(|&f| {
                        table.node[f] == here
                            && table.owner[f] == OWNER_NPC
                            && table.level[f] > 0
                            && !db.facilities[table.def_index[f] as usize].state_owned
                    })
                    .map(|f| asking_price(&ctx.world, refs(ctx), f))
                    .max()
                    .expect("local NPC facility offers");
                let local = local_continent(ctx);
                ctx.world.get_mut::<PlayerState>().coins[local] = budget + WAREHOUSE_CASH;
            },
            0,
        )?;
        let view = game.view()?;
        let sites = view["holdings"]["facilities"].as_array().unwrap();
        let buy = sites
            .iter()
            .filter(|s| s["ask"].is_string())
            .map(|s| json!({"kind":"BuyFacility","facility":s["id"],"price":s["ask"],"axis":0}))
            .find(|p| operate(&mut game.0, p, false).is_ok())
            .expect("one eligible local facility");
        let mut excess = buy.clone();
        excess["price"] =
            json!((buy["price"].as_str().unwrap().parse::<i64>().unwrap() + 1).to_string());
        assert!(operate(&mut game.0, &excess, false).is_err());
        operate(&mut game.0, &buy, true)?;
        let id = &buy["facility"];
        // Exercise immediate moves on an independent candidate, then the weekly path below.
        let mut candidate = Game::from_bytes(&game.bytes()?)?;
        crate::immediate::open(&mut candidate.0)?;
        let week = candidate.0.turn();
        for (id, deposit) in [(1, true), (2, false)] {
            let p = json!({"kind":"MoveCargo","facility":buy["facility"],"good":good,"quantity":"2","to_warehouse":deposit});
            let quote = operate(&mut candidate.0, &p, false)
                .map_err(|e| format!("immediate cargo to warehouse={deposit}: {e}"))?;
            let (row, out) = crate::immediate::apply(&mut candidate.0, parse(&p)?, id, quote)?;
            assert_eq!(candidate.0.turn(), week);
            assert_eq!(row["moved"], 1, "immediate cargo to warehouse={deposit}");
            assert_eq!(out["events"][0]["kind"], "cargoMoved");
            assert_eq!(out["events"][0]["toWarehouse"], deposit);
        }
        for deposit in [true, false] {
            let p = json!({"kind":"MoveCargo","facility":buy["facility"],"good":good,"quantity":"2","to_warehouse":deposit});
            let before = game.bytes()?;
            let turn = game.0.turn();
            let quote = operate(&mut game.0, &p, false)
                .map_err(|e| format!("weekly cargo to warehouse={deposit}: {e}"))?;
            assert_eq!(quote["committed"], false);
            assert_eq!(quote["quantity"], "2");
            assert!(quote.get("moved").is_none());
            assert_eq!(game.bytes()?, before);
            let receipt = operate(&mut game.0, &p, true)?;
            assert_eq!(receipt["moved"], 1);
            assert_eq!(game.0.turn(), turn + 1);
            let committed = game.bytes()?;
            assert!(operate(&mut game.0, &p, true).is_err());
            assert_eq!(game.bytes()?, committed);
            let after = game.view()?;
            let site = after["holdings"]["facilities"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == buy["facility"])
                .unwrap();
            assert_eq!(site["owned"], true);
            assert_eq!(
                site["stock"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|g| g["good"] == good && g["qty"] == "1"),
                deposit
            );
            game = Game::from_bytes(&game.bytes()?)?;
            assert_eq!(game.view()?, after);
        }
        for p in [
            json!({"kind":"MoveFacilityCash","facility":id,"amount":WAREHOUSE_CASH.to_string()}),
            json!({"kind":"SetFacilityControl","facility":id,"mode":1}),
            json!({"kind":"SetFacilityRequests","facility":id,"on":true}),
        ] {
            operate(&mut game.0, &p, true)?;
        }
        Ok(())
    }

    #[test]
    fn founding_previews_then_applies_once() -> Result<(), String> {
        let mut game = Game::new()?;
        let node = fes_sim::views::purse(game.0.context()).node;
        let payload = json!({"kind":"FoundCompany","headquarters":node,"focus":0,"cost":"1"});
        let turn = game.0.turn();
        let before = game.bytes()?;
        let cash = local_coins(game.0.context());
        let quote = operate(&mut game.0, &payload, false)?;
        assert_eq!(quote["balance"], (cash - 1).to_string());
        assert_eq!(game.bytes()?, before);
        let row = operate(&mut game.0, &payload, true)?;
        assert_eq!(row["committed"], true);
        assert_eq!(row["action"], "business");
        assert_eq!(row["kind"], "FoundCompany");
        let after = game.bytes()?;
        assert!(operate(&mut game.0, &payload, true).is_err());
        assert_eq!(game.0.turn(), turn + 1);
        assert_eq!(game.bytes()?, after);
        Ok(())
    }
}

#[cfg(test)]
#[path = "asset_tests.rs"]
mod asset_tests;
