use super::*;

fn send(s: &mut Session, op: &str, payload: Value) -> Value {
    s.handle(Request {
        session: Some(s.key.clone()),
        version: s.version,
        id: s.last + 1,
        op: op.into(),
        payload,
    })
}

pub(super) fn request(s: &mut Session, op: &str, payload: Value) -> Value {
    let reply = send(s, op, payload);
    assert_eq!(reply["ok"], true, "{op}: {}", reply["error"]);
    reply["value"].clone()
}

fn check_starts(large: bool) {
    use fes_sim::{agents::seeding::continent_money, economy::CurrencyState, world::NodeTable};

    let (new, open) = if large {
        ("startLarge", "loadLarge")
    } else {
        ("start", "load")
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manual.slot");
    let mut s = Session::new(path.clone());
    let choices = request(&mut s, "freeEras", json!({}));
    assert_eq!(choices, json!([1, 2, 3, 4]));
    assert_eq!(s.version, 0);
    for era in choices.as_array().unwrap() {
        let reply = send(&mut s, new, json!({"startEra": era}));
        assert_eq!(reply["ok"], true, "{new} in era {era}: {}", reply["error"]);
        let start = &reply["value"];
        assert_eq!(&start["startEra"], era);
        assert_eq!(start["large"] == true, large);
        request(&mut s, "save", json!({}));
        s = Session::new(path.clone());
        let loaded = request(&mut s, open, json!({}));
        assert_eq!(&loaded, start, "{open} in era {era}");
        let restored = s
            .live
            .take()
            .unwrap_or_else(|| s.current.as_ref().unwrap().game().unwrap());
        let ctx = restored.0.context();
        assert_eq!(json!(ctx.services.database.era()), *era);
        let nodes = ctx.services.get::<NodeTable>();
        for (c, &issued) in ctx
            .world
            .get::<CurrencyState>()
            .coin_supply
            .iter()
            .enumerate()
        {
            assert_eq!(
                continent_money(&ctx.world, nodes, c),
                issued,
                "{open} in era {era}, continent {c}"
            );
        }
    }
}

#[test]
fn the_menu_offers_real_free_starts_and_saves_reopen_in_their_own_era() {
    check_starts(false);
}

#[test]
#[ignore = "builds four five-continent worlds with prehistory"]
fn large_free_games_reopen_in_every_offered_era() {
    check_starts(true);
}

#[test]
fn invalid_start_eras_preserve_the_active_game_and_its_version() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::new(dir.path().join("manual.slot"));
    let before = request(&mut s, "start", json!({}));
    assert_eq!(before["startEra"], 1);
    let version = s.version;
    for op in ["start", "startLarge"] {
        for malformed in [
            json!([]),
            json!(null),
            json!({"era":3}),
            json!({"startEra":1,"seed":2}),
        ] {
            assert_eq!(send(&mut s, op, malformed)["ok"], false);
            assert_eq!(s.version, version);
        }
        for era in [
            json!(0),
            json!(5),
            json!(-1),
            json!(257),
            json!("2"),
            json!(2.5),
            json!(true),
            Value::Null,
        ] {
            let reply = send(&mut s, op, json!({"startEra":era}));
            assert_eq!(reply["ok"], false, "{op} accepted {era}");
            assert_eq!(s.version, version);
        }
    }
    assert_eq!(request(&mut s, "view", json!({})), before);
}

#[test]
fn method_quotes_are_read_only_and_only_a_successful_change_advances() -> Result<(), String> {
    use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manual.slot");
    let mut s = Session::new(path.clone());
    request(&mut s, "start", json!({"startEra":2}));
    let mut game = s.current.as_ref().unwrap().game()?;
    let ctx = game.0.context();
    let table = ctx.world.get::<FacilityTable>();
    let f = (0..table.count())
        .find(|&f| {
            let def = &ctx.services.database.facilities[table.def_index[f] as usize];
            table.owner[f] == OWNER_NPC
                && table.level[f] > 0
                && !def.state_owned
                && table.method[f] == 2
                && def.methods.iter().any(|m| m.era == 1)
                && def.methods.iter().any(|m| m.era > 2)
        })
        .expect("a second-era workshop that can return to the first method");
    let node = table.node[f];
    crate::region_tests::visit(&mut game, node, |ctx| {
        let node = fes_sim::commands::support::player(ctx).node;
        let table = ctx.world.get_mut::<FacilityTable>();
        for i in 0..table.count() {
            if table.node[i] == node && table.owner[i] == OWNER_NPC && table.method[i] == 2 {
                table.owner[i] = OWNER_PLAYER;
            }
        }
    })?;
    crate::immediate::open(&mut game.0)?;
    s.current = Some(Snapshot::capture(&game, json!([]))?);
    let before = request(&mut s, "view", json!({}));
    let sites = before["holdings"]["facilities"].as_array().unwrap();
    assert!(
        sites
            .iter()
            .all(|r| r["owned"] == true || r.get("methods").is_none())
    );
    let site = sites.iter().find(|r| r["id"] == f).unwrap();
    let rows = site["methods"]
        .as_array()
        .expect("methods on owned workshop");
    let running = rows.iter().find(|r| r["running"] == true).unwrap();
    assert_eq!(running["era"], 2);
    let target = rows.iter().find(|r| r["era"] == 1).unwrap();
    let methods = fes_sim::views::method_view(game.0.context(), f as i32);
    let first = methods.iter().find(|r| r.era == 1).unwrap();
    assert_eq!(target["gain"], first.gain.to_string());
    assert_eq!(target["royaltyPermille"], first.royalty_permille);
    assert_eq!(target["cost"], first.cost.unwrap().to_string());
    assert!(
        rows.iter()
            .any(|r| r["blocked"]["kind"] == "notOpen" && r["cost"].is_null())
    );
    let change = |method: u8| json!({"kind":"ChangeMethod","facility":f,"method":method});
    let version = s.version;
    for method in [0, 2, 3, 4, 5] {
        assert_eq!(send(&mut s, "business", change(method))["ok"], false);
    }
    let quote = request(&mut s, "previewBusiness", change(1));
    assert_eq!(quote["cost"], target["cost"]);
    assert_eq!(quote["committed"], false);
    assert_eq!(s.version, version);
    assert_eq!(request(&mut s, "view", json!({})), before);
    let after = request(&mut s, "business", change(1));
    assert_eq!(after["week"], before["week"].as_i64().unwrap() + 1);
    assert_eq!(after["ledger"][0]["cost"], quote["cost"]);
    assert_eq!(after["ledger"][0]["method"], 1);
    let current = after["holdings"]["facilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == f)
        .unwrap();
    let methods = current["methods"].as_array().unwrap();
    assert!(
        methods
            .iter()
            .any(|r| r["running"] == true && r["era"] == 1)
    );
    let blocked = &methods.iter().find(|r| r["era"] == 2).unwrap()["blocked"];
    assert_eq!(blocked["kind"], "resting");
    assert!(blocked["untilWeek"].is_number());
    assert_eq!(quote["nextChangeWeek"], blocked["untilWeek"]);
    request(&mut s, "save", json!({}));
    assert_eq!(request(&mut Session::new(path), "load", json!({})), after);
    Ok(())
}

#[test]
fn kept_workshop_method_shows_the_weeks_left_on_its_local_patent() -> Result<(), String> {
    use fes_sim::{
        agents::{
            facilities::{FacilityTable, OWNER_PLAYER},
            research::{Giver, Research, Right},
        },
        commands::support::player,
        world::NodeBanks,
    };

    let mut game = Game::free(false, 2)?;
    let here = player(game.0.context()).node;
    crate::region_tests::visit(&mut game, here, |ctx| {
        let db = &ctx.services.database;
        let sites = ctx.world.get_mut::<FacilityTable>();
        let f = (0..sites.count())
            .find(|&f| db.facilities[sites.def_index[f] as usize].key == "bakery")
            .unwrap();
        let def = &db.facilities[sites.def_index[f] as usize];
        let nation = ctx
            .services
            .get::<NodeBanks>()
            .nation_of(ctx.services.get(), sites.node[f]);
        let holder = Giver::Group(i32::from(sites.group[f] == 0));
        sites.owner[f] = OWNER_PLAYER;
        sites.set_method(f, 1, -1);
        let right = Right {
            holder,
            kept: true,
            until: ctx.turn() + 217,
            free: vec![holder],
        };
        ctx.world
            .get_mut::<Research>()
            .rights
            .rows
            .insert((nation, db.tech(def, 2).unwrap()), right);
    })?;
    let ctx = game.0.context();
    let sites = ctx.world.get::<FacilityTable>();
    let f = sites.owner.iter().position(|&o| o == OWNER_PLAYER).unwrap();
    let view = crate::holdings::holdings(ctx, Some(sites.node[f]), true);
    let rows = view["facilities"].as_array().unwrap();
    let bakery = rows.iter().find(|r| r["id"] == f).unwrap();
    let methods = bakery["methods"].as_array().unwrap();
    let blocked = &methods.iter().find(|r| r["era"] == 2).unwrap()["blocked"];
    assert_eq!(blocked["kind"], "patentKept");
    assert_eq!(blocked["weeksLeft"], 216);
    Ok(())
}

#[test]
fn licence_and_policy_choices_include_only_known_goods() -> Result<(), String> {
    use fes_sim::commands::support::{known_good, nodes};
    use fes_sim::world::NodeBanks;

    let mut game = Game::new()?;
    let ctx = game.0.context();
    let map = nodes(ctx);
    let banks = ctx.services.get::<NodeBanks>();
    let seat = (0..map.count() as i32)
        .find(|&n| map.is_seat(n) && banks.nation_of(map, n) >= 0)
        .unwrap();
    crate::region_tests::visit(&mut game, seat, |ctx| {
        ctx.world
            .get_mut::<fes_sim::agents::PolicyState>()
            .licensed
            .fill(1);
    })?;
    let found = json!({"kind":"FoundCompany","headquarters":seat,"focus":0,"cost":"1"});
    crate::business::operate(&mut game.0, &found, true)?;
    let ctx = game.0.context();
    let actions = crate::region::actions(ctx, true);
    let options = |op: &str| {
        actions.iter().find(|r| r["op"] == op).unwrap()["options"]
            .as_array()
            .unwrap()
    };
    let licences = options("BuyLicense");
    let lobby = options("Lobby");
    let bases = ctx.services.database.base_good_count() as i32;
    assert!((0..bases).any(|b| !known_good(ctx, b * 4)));
    assert!(!licences.is_empty());
    for base in 0..bases {
        let known = known_good(ctx, base * 4);
        let has_licence = licences.iter().any(|r| r["args"]["good"] == base * 4);
        let changes = lobby
            .iter()
            .filter(|r| r["args"]["policy"] == 2 && r["args"]["base_good"] == base)
            .count();
        assert_eq!(has_licence, known, "licence for base {base}");
        assert_eq!(changes, if known { 2 } else { 0 }, "policy for base {base}");
    }
    Ok(())
}

#[test]
fn observed_prices_do_not_reveal_future_goods() -> Result<(), String> {
    let game = Game::new()?;
    let known = fes_sim::views::goods(game.0.context());
    let observations = crate::journey::known_quotes(&game.0);
    let prices: Vec<_> = observations
        .iter()
        .flat_map(|market| market["prices"].as_array().unwrap())
        .collect();
    assert!(!prices.is_empty());
    assert!(known.iter().any(|good| !good.known));
    for price in prices {
        let good = known.iter().find(|good| price["good"] == good.id).unwrap();
        assert!(good.known, "observed price for {}", good.key);
    }
    Ok(())
}

#[test]
fn a_road_quote_does_not_promise_a_fixed_completion_date() -> Result<(), String> {
    let game = Game::new()?;
    let view = game.view()?;
    let road = view["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["op"] == "BuildRoad")
        .unwrap();
    let weeks = game.0.context().services.database.config.road_build_weeks;
    let note = road["note"].as_str().unwrap();
    assert!(note.contains(&format!("최소 {weeks}주")), "{note}");
    Ok(())
}

#[test]
fn method_and_research_commands_are_listed_once_in_both_guides() {
    let csv = include_str!("../commands.csv");
    let links = include_str!("../command-links.ko.tsv");
    for command in [
        "ChangeMethod",
        "FoundResearchHouse",
        "RaiseResearchHouse",
        "StartResearch",
        "StopResearch",
        "SellRight",
        "BuyUse",
    ] {
        assert_eq!(
            csv.lines()
                .filter(|line| line.split(',').next().unwrap().trim_matches('"') == command)
                .count(),
            1,
            "{command}"
        );
        assert_eq!(
            links
                .lines()
                .filter(|line| line.split('\t').next() == Some(command))
                .count(),
            1,
            "{command}"
        );
    }
}

#[test]
fn the_public_ladder_uses_the_selected_nation_without_advancing() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::new(dir.path().join("manual.slot"));
    request(&mut s, "start", json!({}));
    let version = s.version;
    let home = request(&mut s, "splendour", json!({}));
    let n = home["nations"].as_array().unwrap().len();
    assert!(n > 1);
    let away = (home["nation"].as_u64().unwrap() + 1) % n as u64;
    let ladder = request(&mut s, "splendour", json!({"nation":away}));
    assert_eq!(ladder["nation"], away);
    let game = s.current.as_ref().unwrap().game()?;
    let ctx = game.0.context();
    let rows = fes_sim::views::ladder(&ctx.world, &ctx.services, away as i32);
    assert!(!rows.is_empty());
    assert_eq!(ladder["rows"].as_array().unwrap().len(), rows.len());
    for (i, r) in rows.iter().enumerate() {
        let row = &ladder["rows"][i];
        assert_eq!(row["figure"], r.figure.to_string());
        assert_eq!(row["buildings"], r.buildings.to_string());
        assert_eq!(row["share"], r.share_permille);
        assert_eq!(row["missing"], r.missing.to_string());
        assert_eq!(row["rival"].is_null(), r.rival.is_none());
        assert_eq!(row.as_object().unwrap().len(), 6);
    }
    assert_eq!(send(&mut s, "splendour", json!({"nation":n}))["ok"], false);
    assert_eq!(s.version, version);
    Ok(())
}
