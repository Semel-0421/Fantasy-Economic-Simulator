use crate::{counter::execute, trade::Game};
use fes_sim::{
    CommandResult, SimContext,
    agents::{
        cargo::{CargoTable, PLAYER_CART, guild_hall_holder},
        groups::{GroupTable, GuildMembershipTable, KIND_GUILD},
        land::LandState,
        licenses::LicenseTable,
        player::PlayerState,
        policy::PolicyState,
        regional_guilds::{guild_region, halls_of},
        ship::PlayerShip,
    },
    clock::WEEKS_PER_YEAR,
    commands::support::{local_continent, nodes, player_nation_node},
    economy::HouseholdCash,
    stats::Account,
    world::{NodeBanks, NodePorts},
};
use serde_json::{Value, json};

struct Visit {
    node: i32,
    setup: fn(&mut SimContext),
}

impl std::fmt::Debug for Visit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Visit")
            .field("node", &self.node)
            .finish()
    }
}

impl fes_sim::commands::Command for Visit {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<PlayerState>().node = self.node;
        let continent = local_continent(ctx);
        ctx.world.get_mut::<PlayerState>().coins[continent] = 1_000_000;
        let household = Account::Households(self.node).node(&ctx.world) as usize;
        let cash = &mut ctx.world.get_mut::<HouseholdCash>().cash[household];
        *cash = (*cash).max(1_000_000);
        (self.setup)(ctx);
    }
}

pub(crate) fn visit(game: &mut Game, node: i32, setup: fn(&mut SimContext)) -> Result<(), String> {
    game.0.queue(Box::new(Visit { node, setup }));
    game.0.step().map_err(|error| error.to_string())?;
    Ok(())
}
fn settle(game: &mut Game, op: &str, args: Value, amount: Option<&str>) -> Result<(), String> {
    let before = game.bytes()?;
    let view = game.view()?;
    let actions = &view["actions"];
    let index = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["op"] == op)
        .and_then(|action| {
            action["options"]
                .as_array()?
                .iter()
                .position(|option| option["args"] == args)
        })
        .unwrap_or_else(|| panic!("missing {op} option for {args}"));
    let mut selection = json!({"op":op,"index":index});
    if let Some(amount) = amount {
        selection["value"] = json!(amount);
    }
    let turn = game.0.turn();
    let quote = execute(&mut game.0, actions, &selection, false)
        .map_err(|error| format!("{op} preview: {error}"))?;
    assert_eq!(quote["kind"], op);
    assert_eq!(quote["args"], args);
    assert_eq!(game.0.turn(), turn);
    assert_eq!(game.bytes()?, before, "{op} preview changed the save");

    let receipt = execute(&mut game.0, actions, &selection, true)
        .map_err(|error| format!("{op} settlement: {error}"))?;
    assert_eq!(receipt["kind"], op);
    assert_eq!(receipt["args"], args);
    if op == "MoveGuildHallCargo" {
        assert_eq!(quote["audit"], receipt["audit"]);
        assert_eq!(receipt["audit"]["requested"], 10);
        assert_eq!(receipt["audit"]["moved"], 2);
        assert_eq!(receipt["audit"]["sourceBefore"], 2);
        assert_eq!(receipt["audit"]["sourceAfter"], 0);
    }
    assert_eq!(game.0.turn(), turn + 1);
    let restored = Game::from_bytes(&game.bytes()?)?;
    assert_eq!(restored.view()?, game.view()?, "{op} restored view");
    assert_eq!(restored.0.turn(), turn + 1);
    *game = restored;
    Ok(())
}

#[test]
fn plot_purchase_and_sale_survive_restore() -> Result<(), String> {
    let mut game = Game::new()?;
    let node = fes_sim::commands::support::player(game.0.context()).node;
    visit(&mut game, node, |_| {})?;
    let held = |game: &Game| game.0.world().get::<LandState>().player_plots[node as usize];
    let initial = held(&game);
    settle(&mut game, "BuyPlot", json!({}), None)?;
    assert_eq!(held(&game), initial + 1);
    settle(&mut game, "SellPlot", json!({}), None)?;
    assert_eq!(held(&game), initial);
    Ok(())
}

#[test]
fn goods_license_survives_restore() -> Result<(), String> {
    let mut game = Game::new()?;
    let ctx = game.0.context();
    let map = nodes(ctx);
    let banks = ctx.services.get::<NodeBanks>();
    let node = (0..map.count() as i32)
        .find(|&node| map.is_seat(node) && banks.nation_of(map, node) >= 0)
        .expect("license issuing town");
    visit(&mut game, node, |ctx| {
        let map = nodes(ctx);
        let banks = ctx.services.get::<NodeBanks>();
        let node = fes_sim::commands::support::player(ctx).node;
        let nation_index = banks.nation_of(map, node) as usize;
        let policy = ctx.world.get_mut::<PolicyState>();
        policy.licensed[nation_index * policy.base_good_count] = 1;
    })?;
    let nation = player_nation_node(game.0.context());
    let turn = game.0.turn();
    assert_eq!(game.0.world().get::<LicenseTable>().find(0, nation), None);
    settle(&mut game, "BuyLicense", json!({"good":0}), None)?;
    let licenses = game.0.world().get::<LicenseTable>();
    let row = licenses.find(0, nation).expect("purchased goods license");
    assert_eq!(licenses.expires_turn[row], turn + WEEKS_PER_YEAR);
    Ok(())
}

#[test]
fn ship_purchase_and_sale_survive_restore() -> Result<(), String> {
    let mut game = Game::new()?;
    let node = game
        .0
        .context()
        .services
        .get::<NodePorts>()
        .is_port
        .iter()
        .position(|&is_port| is_port)
        .expect("port") as i32;
    visit(&mut game, node, |_| {})?;
    assert!(!game.0.world().get::<PlayerShip>().owned);
    settle(&mut game, "BuyShip", json!({}), None)?;
    assert!(game.0.world().get::<PlayerShip>().available_at(node));
    settle(&mut game, "SellShip", json!({}), None)?;
    let ship = game.0.world().get::<PlayerShip>();
    assert!(!ship.owned);
    assert_eq!(ship.docked_at, -1);
    Ok(())
}

/// The merchant guild of a region with a city, and that city.
fn merchants(ctx: &SimContext) -> (i32, i32) {
    let groups = ctx.world.get::<GroupTable>();
    (0..groups.count() as i32)
        .find_map(|guild| Some((guild, *halls_of(nodes(ctx), guild, groups).first()?)))
        .expect("a merchant guild")
}

fn guilds_of(ctx: &SimContext, city: i32) -> Vec<i32> {
    let groups = ctx.world.get::<GroupTable>();
    let region = guild_region(nodes(ctx), city);
    (0..groups.count())
        .filter(|&g| groups.kind[g] == KIND_GUILD && groups.node[g] == region)
        .map(|g| g as i32)
        .collect()
}

fn join_all(ctx: &mut SimContext) {
    let (turn, city) = (ctx.turn(), ctx.world.get::<PlayerState>().node);
    for guild in guilds_of(ctx, city) {
        let paid = ctx.world.get_mut::<GuildMembershipTable>();
        paid.extend(guild, turn);
    }
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.add_with_basis(PLAYER_CART, 0, 2, None);
}

#[test]
fn the_guild_desk_shows_the_region_and_a_hall_only_for_its_merchants() -> Result<(), String> {
    let mut game = Game::new()?;
    let (guild, city) = merchants(game.0.context());
    visit(&mut game, city, join_all)?;
    let guilds = guilds_of(game.0.context(), city);
    assert!(guilds.len() > 1);
    let shown = |op: &str| -> Result<Vec<i32>, String> {
        let view = game.view()?;
        let actions = view["actions"].as_array().unwrap();
        let desk = actions.iter().find(|action| action["op"] == op).unwrap();
        let options = desk["options"].as_array().unwrap().iter();
        Ok(options
            .map(|option| option["args"]["guild"].as_i64().unwrap() as i32)
            .collect())
    };
    assert_eq!(shown("JoinGuild")?, guilds);
    let halls = shown("MoveGuildHallCargo")?;
    assert!(!halls.is_empty() && halls.iter().all(|&of| of == guild));
    Ok(())
}

#[test]
fn guild_hall_cargo_moves_both_ways_after_restore() -> Result<(), String> {
    let mut game = Game::new()?;
    let (guild, city) = merchants(game.0.context());
    visit(&mut game, city, join_all)?;
    let good = 0;
    let hall = guild_hall_holder(city);
    let stocks = |game: &Game| {
        let cargo = game.0.world().get::<CargoTable>();
        (
            cargo.quantity_of(PLAYER_CART, good),
            cargo.quantity_of(hall, good),
        )
    };
    let (cart_before, hall_before) = stocks(&game);
    for (to_hall, moved) in [(true, 2), (false, 0)] {
        settle(
            &mut game,
            "MoveGuildHallCargo",
            json!({"guild":guild,"good":good,"to_hall":to_hall}),
            Some("10"),
        )?;
        assert_eq!(stocks(&game), (cart_before - moved, hall_before + moved));
    }
    Ok(())
}
