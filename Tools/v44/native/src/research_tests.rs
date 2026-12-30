use super::*;

#[test]
fn strict_research_commands_and_terms() {
    let commands = [
        json!({"kind":"FoundResearchHouse"}),
        json!({"kind":"RaiseResearchHouse","slot":0}),
        json!({"kind":"StartResearch","slot":1,"tech":0,"years":1}),
        json!({"kind":"StartResearch","slot":1,"trade":2,"years":8}),
        json!({"kind":"StopResearch","slot":1}),
        json!({"kind":"SellRight","nation":0,"tech":1}),
        json!({"kind":"BuyUse","nation":1,"tech":2}),
    ];
    for mut value in commands {
        assert!(crate::business::parse(&value).is_ok(), "{value}");
        value["cost"] = json!("0");
        assert!(crate::business::parse(&value).is_err());
    }
    for bad in [
        json!({"kind":"StartResearch","slot":0,"trade":1,"tech":1,"years":2}),
        json!({"kind":"StartResearch","slot":0,"tech":1,"years":3}),
        json!({"kind":"StartResearch","slot":0,"tech":"1","years":4}),
        json!({"kind":"StopResearch","slot":256}),
        json!({"kind":"BuyUse","nation":-1,"tech":1}),
    ] {
        assert!(crate::business::parse(&bad).is_err(), "{bad}");
    }
}

fn queue_research(game: &mut Game, payload: Value) -> Result<Value, String> {
    use fes_sim::{agents::GroupTable, commands::facility::player_company};
    let before = game.bytes()?;
    let turn = game.0.turn();
    let groups = game.0.context().world.get::<GroupTable>();
    let coins = groups.cash[player_company(groups) as usize];
    let quote = crate::business::operate(&mut game.0, &payload, false)
        .map_err(|e| format!("{} ({coins}): {e:?}", payload["kind"]))?;
    assert_eq!(quote["before"], coins.to_string());
    assert_eq!(quote["companyFunds"], true);
    assert_eq!(game.bytes()?, before);
    let done = crate::business::operate(&mut game.0, &payload, true)?;
    assert_eq!(done["balance"], quote["balance"]);
    assert_eq!(done["cost"], quote["cost"]);
    assert_eq!(game.0.turn(), turn + 1);
    Ok(quote)
}

#[test]
fn research_commands_use_company_funds_and_queue_once() -> Result<(), String> {
    use fes_sim::{
        agents::{
            GroupTable,
            research::{Giver, Research, Right},
        },
        commands::{facility::player_company, support::player},
    };
    let mut game = Game::new()?;
    let seat = player(game.0.context()).node;
    crate::region_tests::visit(&mut game, seat, |ctx| {
        let i = fes_sim::commands::support::local_continent(ctx);
        ctx.world.get_mut::<fes_sim::agents::PlayerState>().coins[i] = 100_000_000;
    })?;
    let found = json!({"kind":"FoundCompany","headquarters":seat,"focus":0,"cost":"90000000"});
    crate::business::operate(&mut game.0, &found, true)?;
    use super::era_tests::request;
    crate::immediate::open(&mut game.0)?;
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::new(dir.path().join("manual.slot"));
    session.current = Some(Snapshot::capture(&game, json!([]))?);
    session.live = Some(game);
    let before = request(&mut session, "research", json!({}));
    let build = json!({"kind":"FoundResearchHouse"});
    let building = request(&mut session, "previewBusiness", build.clone());
    assert_ne!(building["cost"], "0");
    assert_eq!(building["before"], before["cash"]);
    assert_eq!(request(&mut session, "research", json!({})), before);
    assert_eq!(session.version, 0);
    let result = request(&mut session, "business", build);
    assert_eq!(session.version, 1);
    let row = result["ledger"].as_array().unwrap().last().unwrap();
    assert_eq!(row["companyFunds"], true);
    assert_eq!(row["cost"], building["cost"]);
    assert_eq!(
        request(&mut session, "research", json!({}))["houses"][0]["level"],
        1
    );
    let mut game = session.current.as_ref().unwrap().game()?;
    let raising = queue_research(&mut game, json!({"kind":"RaiseResearchHouse","slot":0}))?;
    assert_ne!(raising["cost"], "0");
    let read = fes_sim::views::research_view(game.0.context());
    let tech = read.techs.iter().find(|t| t.open).unwrap().tech;
    let paper = crate::research::view(game.0.context());
    assert!(paper["techs"][tech as usize]["points"].is_string());
    assert_eq!(paper["houses"][0]["level"], 2);
    assert_eq!(paper["terms"].as_array().unwrap().len(), 4);
    assert_eq!(read.houses[0].level, 2);
    let start = json!({"kind":"StartResearch","slot":0,"tech":tech,"years":4});
    assert_eq!(queue_research(&mut game, start.clone())?["cost"], "0");
    assert!(crate::business::operate(&mut game.0, &start, false).is_err());
    assert_eq!(
        fes_sim::views::research_view(game.0.context()).houses[0].years,
        4
    );
    queue_research(&mut game, json!({"kind":"StopResearch","slot":0}))?;
    assert!(
        fes_sim::views::research_view(game.0.context()).houses[0]
            .aim
            .is_none()
    );
    crate::region_tests::visit(&mut game, seat, |ctx| {
        let company = player_company(ctx.world.get::<GroupTable>());
        let nation = fes_sim::views::research_view(ctx).nation;
        let until = ctx.turn() + 208;
        let rights = &mut ctx.world.get_mut::<Research>().rights;
        let holder = Giver::Group(company);
        rights.rows.insert(
            (nation, 0),
            Right {
                holder,
                kept: true,
                until,
                free: vec![holder],
            },
        );
        rights.rows.insert(
            (i32::from(nation == 0), 1),
            Right {
                holder: Giver::State,
                kept: false,
                until,
                free: vec![Giver::State],
            },
        );
    })?;
    let nation = read.nation;
    let foreign = i32::from(nation == 0);
    let paper = crate::research::view(game.0.context());
    assert!(
        paper["offers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["nation"] == foreign && o["tech"] == 1)
    );
    let sale = json!({"kind":"SellRight","nation":nation,"tech":0});
    queue_research(&mut game, sale.clone())?;
    assert!(crate::business::operate(&mut game.0, &sale, false).is_err());
    let buy = json!({"kind":"BuyUse","nation":foreign,"tech":1});
    let use_right = queue_research(&mut game, buy.clone())?;
    assert_ne!(use_right["cost"], "0");
    assert!(crate::business::operate(&mut game.0, &buy, false).is_err());
    Ok(())
}
