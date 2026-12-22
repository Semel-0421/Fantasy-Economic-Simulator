use super::*;
use crate::{counter, trade::Game};
use fes_sim::{
    agents::{
        NpcLoanTable,
        banks::AuctionTable,
        facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER},
        investment::{expansion_possible, may_stand},
        player::PlayerState,
        policy::PolicyState,
    },
    commands::support::{local_continent, nodes, player_nation_node},
    world::NodeBanks,
};

struct Fixture(fn(&mut SimContext, usize), usize);

impl std::fmt::Debug for Fixture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AssetFixture")
    }
}

impl fes_sim::commands::Command for Fixture {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        (self.0)(ctx, self.1);
    }
}

fn fixture(game: &mut Game, setup: fn(&mut SimContext, usize), index: usize) -> Result<(), String> {
    game.0.queue(Box::new(Fixture(setup, index)));
    game.0.step().map_err(|e| e.to_string())?;
    Ok(())
}

fn place_and_fund(ctx: &mut SimContext, node: i32) {
    ctx.world.get_mut::<PlayerState>().node = node;
    let continent = local_continent(ctx);
    ctx.world.get_mut::<PlayerState>().coins[continent] = 1_000_000;
}

fn restore(game: &Game) -> Result<Game, String> {
    let loaded = Game::from_bytes(&game.bytes()?)?;
    assert_eq!(loaded.view()?, game.view()?);
    Ok(loaded)
}

fn local_site(game: &Game, eligible: impl Fn(usize) -> bool) -> usize {
    let ctx = game.0.context();
    let table = ctx.world.get::<FacilityTable>();
    let loans = ctx.world.get::<NpcLoanTable>();
    (0..table.count())
        .find(|&f| {
            table.owner[f] == OWNER_NPC
                && table.level[f] > 0
                && loans.find(f as i32).is_none()
                && nodes(ctx).continent[table.node[f] as usize] >= 0
                && eligible(f)
        })
        .expect("eligible fixture facility")
}

#[test]
fn expansion_and_repurpose_apply_and_survive_restore() -> Result<(), String> {
    let mut game = Game::new()?;
    let ctx = game.0.context();
    let table = ctx.world.get::<FacilityTable>();
    let db = &ctx.services.database;
    let other_use = |f: usize| {
        db.facilities.iter().find(|def| {
            def.index != table.def_index[f] && may_stand(def, nodes(ctx), table.node[f])
        })
    };
    let f = local_site(&game, |f| {
        expansion_possible(
            &db.facilities[table.def_index[f] as usize],
            table.level[f],
            &db.config,
        ) && other_use(f).is_some()
    });
    let target = other_use(f).unwrap().clone();
    fixture(
        &mut game,
        |ctx, f| {
            let node = ctx.world.get::<FacilityTable>().node[f];
            place_and_fund(ctx, node);
            let table = ctx.world.get_mut::<FacilityTable>();
            table.owner[f] = OWNER_PLAYER;
            table.repurposable[f] = 1;
        },
        f,
    )?;
    let level = game.0.world().get::<FacilityTable>().level[f];

    let expand = json!({"kind":"ExpandFacility","facility":f});
    let repurpose = json!({"kind":"RepurposeFacility","facility":f,"def_key":target.key});
    for (payload, expected_level) in [(expand, level + 1), (repurpose.clone(), 1)] {
        let before = game.bytes()?;
        let turn = game.0.turn();
        let quote = operate(&mut game.0, &payload, false)?;
        assert_eq!(quote["committed"], false);
        assert_eq!(game.bytes()?, before);
        let receipt = operate(&mut game.0, &payload, true)?;
        assert_eq!(receipt["cost"], quote["cost"]);
        assert_eq!(receipt["committed"], true);
        assert_eq!(game.0.turn(), turn + 1);
        game = restore(&game)?;
        assert_eq!(
            game.0.world().get::<FacilityTable>().level[f],
            expected_level
        );
    }
    let table = game.0.world().get::<FacilityTable>();
    assert_eq!(table.def_index[f], target.index);
    assert_eq!(table.repurposable[f], 0);
    let before = game.bytes()?;
    assert!(operate(&mut game.0, &repurpose, true).is_err());
    assert_eq!(game.bytes()?, before);
    Ok(())
}

fn counter_payload(game: &Game, op: &str, value: &str) -> Result<(Value, Value), String> {
    let actions = game.view()?["actions"].clone();
    let action = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["op"] == op)
        .unwrap();
    assert!(!action["options"].as_array().unwrap().is_empty(), "{op}");
    Ok((actions, json!({"op":op,"index":0,"value":value})))
}

fn commit_counter(game: &mut Game, actions: &Value, payload: &Value) -> Result<(), String> {
    let before = game.bytes()?;
    let turn = game.0.turn();
    let quote = counter::execute(&mut game.0, actions, payload, false)?;
    assert_eq!(game.bytes()?, before);
    let receipt = counter::execute(&mut game.0, actions, payload, true)?;
    assert_eq!(receipt["kind"], payload["op"]);
    assert_eq!(receipt["args"], quote["args"]);
    assert_eq!(game.0.turn(), turn + 1);
    Ok(())
}

#[test]
fn auction_bid_wins_and_restores_ownership() -> Result<(), String> {
    let mut game = Game::new()?;
    let ctx = game.0.context();
    let table = ctx.world.get::<FacilityTable>();
    let f = local_site(&game, |f| {
        !ctx.world
            .get::<fes_sim::economy::MarketStore>()
            .titled_lots()
            .any(|(_, lot)| lot.owner == fes_sim::stats::Account::Facility(f as i32))
            && ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes(ctx), table.node[f])
                >= 0
    });
    fixture(
        &mut game,
        |ctx, f| {
            let node = ctx.world.get::<FacilityTable>().node[f];
            let nation = ctx.services.get::<NodeBanks>().nation_of(nodes(ctx), node);
            place_and_fund(ctx, node);
            let closes = ctx.turn() + 2;
            ctx.world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
            let auctions = ctx.world.get_mut::<AuctionTable>();
            auctions.facility.push(f as i32);
            auctions.lender.push(nation);
            auctions.closes_turn.push(closes);
            auctions.reserve_price.push(100);
            auctions.player_bid.push(0);
            auctions.for_player_loan.push(0);
        },
        f,
    )?;

    let (actions, p) = counter_payload(&game, "Bid", "100")?;
    assert_eq!(
        actions
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["op"] == "Bid")
            .unwrap()["options"][0]["args"]["facility"],
        f
    );
    commit_counter(&mut game, &actions, &p)?;
    game = restore(&game)?;
    assert_eq!(game.0.world().get::<AuctionTable>().player_bid[0], 100);
    for _ in 0..8 {
        game.0.step().map_err(|e| e.to_string())?;
        if !game
            .0
            .world()
            .get::<AuctionTable>()
            .facility
            .contains(&(f as i32))
        {
            break;
        }
    }
    let mut game = restore(&game)?;
    assert!(
        !game
            .0
            .world()
            .get::<AuctionTable>()
            .facility
            .contains(&(f as i32))
    );
    let ctx = game.0.context();
    let owned = ctx.world.get::<FacilityTable>();
    assert_eq!(owned.owner[f], OWNER_PLAYER);
    assert_eq!(owned.repurposable[f], 1);
    let target = ctx
        .services
        .database
        .facilities
        .iter()
        .find(|d| d.index != owned.def_index[f] && may_stand(d, nodes(ctx), owned.node[f]))
        .expect("eligible replacement")
        .clone();
    let payload = json!({"kind":"RepurposeFacility","facility":f,"def_key":target.key});
    let before = game.bytes()?;
    operate(&mut game.0, &payload, false)?;
    assert_eq!(before, game.bytes()?);
    operate(&mut game.0, &payload, true)?;
    let reopened = restore(&game)?;
    assert_eq!(
        reopened.0.world().get::<FacilityTable>().def_index[f],
        target.index
    );
    Ok(())
}

#[test]
fn lobbying_and_disclosure_use_founded_company() -> Result<(), String> {
    let mut game = Game::new()?;
    let node = fes_sim::views::purse(game.0.context()).node;
    assert!(player_nation_node(game.0.context()) >= 0);
    let found = json!({"kind":"FoundCompany","headquarters":node,"focus":0,"cost":"1"});
    operate(&mut game.0, &found, true)?;
    let (actions, p) = counter_payload(&game, "Lobby", "10")?;
    commit_counter(&mut game, &actions, &p)?;
    game = restore(&game)?;
    assert_eq!(game.0.world().get::<PolicyState>().lobbying[0].amount, 10);

    let (actions, p) = counter_payload(&game, "SetDisclosure", "0")?;
    let entry = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["op"] == "SetDisclosure")
        .unwrap();
    assert_eq!(entry["locked"], true);
    let before = game.bytes()?;
    assert!(counter::execute(&mut game.0, &actions, &p, true).is_err());
    assert_eq!(game.bytes()?, before);
    // Simulate eligible financing and an enabled ruleset in this test only.
    let group = entry["options"][0]["args"]["group"].as_u64().unwrap() as usize;
    fixture(
        &mut game,
        |ctx, group| {
            use fes_sim::stats::{Account, TransferKind, transfer};
            let node = ctx.world.get::<fes_sim::agents::GroupTable>().node[group];
            let paid = transfer(
                &mut ctx.world,
                Account::Households(node),
                Account::Group(group as i32),
                7,
                TransferKind::BondIssue,
            );
            assert_eq!(paid, 7);
            std::sync::Arc::make_mut(&mut ctx.services.database)
                .config
                .statistics_fraud_enabled = true;
        },
        group,
    )?;
    let (actions, p) = counter_payload(&game, "SetDisclosure", "7")?;
    commit_counter(&mut game, &actions, &p)?;
    let adjusted = game.bytes()?;
    assert_eq!(Game::from_bytes(&adjusted)?.bytes()?, adjusted);
    let (actions, p) = counter_payload(&game, "SetDisclosure", "0")?;
    commit_counter(&mut game, &actions, &p)?;
    let loaded = Game::from_bytes(&game.bytes()?)?;
    assert_eq!(loaded.bytes()?, game.bytes()?);
    Ok(())
}
