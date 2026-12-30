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

struct Fixture<F>(F, usize);

impl<F> std::fmt::Debug for Fixture<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AssetFixture")
    }
}

impl<F: Fn(&mut SimContext, usize) + Send + Sync + 'static> fes_sim::commands::Command
    for Fixture<F>
{
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        (self.0)(ctx, self.1);
    }
}

pub(super) fn fixture(
    game: &mut Game,
    setup: impl Fn(&mut SimContext, usize) + Send + Sync + 'static,
    index: usize,
) -> Result<(), String> {
    game.0.queue(Box::new(Fixture(setup, index)));
    game.0.step().map_err(|e| e.to_string())?;
    Ok(())
}

fn place_and_fund(ctx: &mut SimContext, node: i32, budget: i64) {
    ctx.world.get_mut::<PlayerState>().node = node;
    let continent = local_continent(ctx);
    ctx.world.get_mut::<PlayerState>().coins[continent] = budget;
}

fn restore(game: &Game) -> Result<Game, String> {
    let loaded = Game::from_bytes(&game.bytes()?)?;
    assert_eq!(loaded.view()?, game.view()?);
    Ok(loaded)
}

#[test]
fn owned_crop_matches_the_engine_by_good_and_grade_even_away_from_town() -> Result<(), String> {
    use fes_sim::{seasons::crops::StandingCrops, views};

    let mut game = Game::new()?;
    let ctx = game.0.context();
    let sites = ctx.world.get::<FacilityTable>();
    let crops = ctx.world.get::<StandingCrops>();
    let f = (0..sites.count())
        .find(|&f| sites.owner[f] == OWNER_NPC && !crops.lines(f).is_empty())
        .expect("a seeded farm");
    let before = crate::holdings::holdings(ctx, Some(sites.node[f]), true);
    let find = |h: Value| {
        h["facilities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|site| site["id"] == f)
            .unwrap()
            .clone()
    };
    assert!(find(before).get("crops").is_none());
    fixture(
        &mut game,
        |ctx, f| ctx.world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER,
        f,
    )?;
    let ctx = game.0.context();
    let farm = find(crate::holdings::holdings(ctx, None, true));
    let rows = views::crop_view(ctx, f as i32);
    assert!(!rows.is_empty());
    let shown = farm["crops"].as_array().expect("owned crop");
    assert_eq!(shown.len(), rows.len());
    for (row, item) in rows.iter().zip(shown) {
        let good = &ctx.services.database.goods[item["good"].as_u64().unwrap() as usize];
        assert_eq!(good.id.base_index(), row.good);
        assert_eq!(good.grade() as u8, row.grade);
        assert_eq!(item["name"], good.key());
        assert_eq!(item["growing"], row.growing.to_string());
        assert_eq!(item["target"], row.target.to_string());
        assert_eq!(item["released"], row.released.to_string());
    }
    let replay = find(crate::holdings::holdings(ctx, None, false));
    assert!(replay.get("crops").is_none());
    assert_eq!(farm["stock"], replay["stock"]);
    let snapshot = json!({"holdings":{"facilities":[replay]}});
    let mut shown = snapshot.clone();
    let mut purchase = json!({"view":snapshot,"outcome":{}});
    crate::crops::chapter_reply(ctx, &mut shown);
    crate::crops::chapter_reply(ctx, &mut purchase);
    assert_eq!(shown["holdings"]["facilities"][0]["crops"], farm["crops"]);
    assert_eq!(purchase["view"], shown);
    assert!(snapshot["holdings"]["facilities"][0].get("crops").is_none());
    Ok(())
}

fn local_site(game: &Game, eligible: impl Fn(usize) -> bool) -> usize {
    let ctx = game.0.context();
    let table = ctx.world.get::<FacilityTable>();
    let loans = ctx.world.get::<NpcLoanTable>();
    let db = &ctx.services.database;
    (0..table.count())
        .find(|&f| {
            let def = &db.facilities[table.def_index[f] as usize];
            table.owner[f] == OWNER_NPC
                && table.level[f] > 0
                && loans.find(f as i32).is_none()
                && nodes(ctx).continent[table.node[f] as usize] >= 0
                && !def.state_owned
                && !db.recipes[def.method(db.era()).recipe]
                    .outputs
                    .iter()
                    .any(|out| db.is_seasonal(out.good.base_index()))
                && eligible(f)
        })
        .expect("eligible fixture facility")
}

fn own_site(game: &mut Game, f: usize, budget: i64) -> Result<(), String> {
    fixture(
        game,
        move |ctx, f| {
            let node = ctx.world.get::<FacilityTable>().node[f];
            place_and_fund(ctx, node, budget);
            let table = ctx.world.get_mut::<FacilityTable>();
            table.owner[f] = OWNER_PLAYER;
            table.repurposable[f] = 1;
        },
        f,
    )
}

#[test]
fn repurpose_quote_includes_machines_for_the_new_method() -> Result<(), String> {
    let mut game = Game::free(false, 2)?;
    let ctx = game.0.context();
    let db = &ctx.services.database;
    let table = ctx.world.get::<FacilityTable>();
    let ports = ctx.services.get::<fes_sim::world::NodePorts>();
    let f = local_site(&game, |f| {
        ports.is_port[table.node[f] as usize]
            && db.facilities[table.def_index[f] as usize].key == "butchery"
    });
    let mill = db.facilities.iter().find(|d| d.key == "mill").unwrap();
    let building = repurpose_cost(mill, &db.config);
    own_site(&mut game, f, 1_000_000)?;
    let payload = json!({"kind":"RepurposeFacility","facility":f,"def_key":"mill"});
    let before = game.bytes()?;
    let quote = operate(&mut game.0, &payload, false)?;
    assert_eq!(game.bytes()?, before);
    let cost = quote["cost"].as_str().unwrap().parse::<i64>().unwrap();
    assert!(cost > building, "the port mill should buy its gears");
    assert_eq!(quote["balance"], (1_000_000 - cost).to_string());
    let receipt = operate(&mut game.0, &payload, true)?;
    assert_eq!(receipt["cost"], quote["cost"]);
    assert_eq!(game.0.world().get::<FacilityTable>().method[f], 2);
    Ok(())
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
    let budget = expansion_cost(
        &db.facilities[table.def_index[f] as usize],
        table.level[f],
        &db.config,
    ) + repurpose_cost(&target, &db.config);
    own_site(&mut game, f, budget)?;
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

fn stage_auction(ctx: &mut SimContext, f: usize, reserve: i64, budget: i64) {
    let node = ctx.world.get::<FacilityTable>().node[f];
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes(ctx), node);
    place_and_fund(ctx, node, budget);
    let closes = ctx.turn() + 2;
    ctx.world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
    let auctions = ctx.world.get_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.lender.push(nation);
    auctions.closes_turn.push(closes);
    auctions.reserve_price.push(reserve);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(0);
}

#[test]
fn auction_terms_follow_the_reserve_and_allow_an_unfunded_bid() -> Result<(), String> {
    use fes_sim::{
        agents::{BankState, PrivateBanks, private_banks::deposits::deposit},
        stats::Account,
    };

    let mut game = Game::new()?;
    let ctx = game.0.context();
    let f = local_site(&game, |f| {
        let node = ctx.world.get::<FacilityTable>().node[f];
        ctx.services.get::<NodeBanks>().nation_of(nodes(ctx), node) >= 0
    });
    fixture(
        &mut game,
        |ctx, f| {
            stage_auction(ctx, f, 10_000, 40);
            let turn = ctx.turn();
            let weeks = ctx.services.database.config.auction_cut_weeks;
            let auctions = ctx.world.get_mut::<AuctionTable>();
            let i = auctions.count() - 1;
            auctions.closes_turn[i] = turn - weeks;
            let config = &ctx.services.database.config;
            let reserve = auctions.reserve_at(i, config, turn);
            let next = auctions.reserve_at(i, config, turn + weeks);
            assert!(next < reserve && reserve < auctions.reserve_price[i]);
            let nation = auctions.lender[i];
            ctx.world.get_mut::<BankState>().player_deposit[nation as usize] = 60;
            let postal = ctx.world.get::<PrivateBanks>().of_nation(nation)[0];
            let purse = Account::Player(local_continent(ctx) as i32);
            assert_eq!(deposit(&mut ctx.world, purse, postal, 15), 15);
            ctx.world.get_mut::<FacilityTable>().cash[f] = -125;
            let bid = |ctx: &SimContext| {
                crate::region::actions(ctx, true)
                    .into_iter()
                    .find(|a| a["op"] == "Bid")
                    .unwrap()
            };
            let action = bid(ctx);
            let lot = &action["options"][0];
            assert_eq!(lot["reserve"], reserve.to_string());
            assert_eq!(lot["minimum"], reserve.to_string());
            assert_eq!(
                lot["next"],
                json!({"weeks":weeks,"reserve":next.to_string()})
            );
            assert_eq!(lot["arrears"], "125");
            assert_eq!(action["available"], "100");
            let continent = local_continent(ctx);
            let carried = local_coins(ctx);
            for cash in [-25, -80] {
                ctx.world.get_mut::<PlayerState>().coins[continent] = cash;
                assert_eq!(bid(ctx)["available"], (cash + 60 + 15).to_string());
            }
            ctx.world.get_mut::<PlayerState>().coins[continent] = carried;
            // Keep the lot open for the counter preview and submission after this fixture week.
            let auctions = ctx.world.get_mut::<AuctionTable>();
            auctions.closes_turn[i] = turn + 4;
            auctions.player_bid[i] = auctions.reserve_price[i];
            ctx.world.get_mut::<FacilityTable>().cash[f] = 50;
            let action = bid(ctx);
            assert_eq!(action["options"][0]["minimum"], "10001");
            assert_eq!(action["options"][0]["arrears"], "0");
        },
        f,
    )?;
    let (actions, p) = counter_payload(&game, "Bid", "10001")?;
    commit_counter(&mut game, &actions, &p)
}

#[test]
fn auction_bid_wins_and_restores_ownership() -> Result<(), String> {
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
        other_use(f).is_some()
            && !ctx
                .world
                .get::<fes_sim::economy::MarketStore>()
                .titled_lots()
                .any(|(_, lot)| lot.owner == fes_sim::stats::Account::Facility(f as i32))
            && ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes(ctx), table.node[f])
                >= 0
    });
    let target = other_use(f).unwrap().clone();
    let bid = 100;
    let budget = bid + repurpose_cost(&target, &db.config);
    fixture(
        &mut game,
        move |ctx, f| stage_auction(ctx, f, bid, budget),
        f,
    )?;

    let (actions, mut p) = counter_payload(&game, "Bid", &bid.to_string())?;
    let index = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["op"] == "Bid")
        .unwrap()["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["args"]["facility"] == f)
        .expect("staged auction appears in bid options");
    p["index"] = json!(index);
    commit_counter(&mut game, &actions, &p)?;
    game = restore(&game)?;
    let auctions = game.0.world().get::<AuctionTable>();
    let row = auctions
        .facility
        .iter()
        .position(|&id| id == f as i32)
        .unwrap();
    assert_eq!(auctions.player_bid[row], bid);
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
