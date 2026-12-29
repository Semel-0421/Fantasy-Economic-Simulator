use super::{take, view};
use crate::{slot::Snapshot, trade::Game};
use fes_sim::{
    Command, CommandResult, SimContext,
    agents::{
        AgentTable, InputStore,
        cargo::{CargoTable, PLAYER_CART},
        dispositions::Dispositions,
        facilities::{FacilityTable, MODE_AUTOMATED, OWNER_PLAYER},
        player::PlayerState,
        regional_guilds::{GuildIndex, types::OPEN},
        requests::{
            NewRequest, Poster, RequestBoard,
            least::{least_reward, open_entry},
            request_id,
        },
    },
    context::Services,
    economy::MarketStore,
    stats::Account,
    world::{NodeTable, RouteTable, WorldState},
};
use serde_json::{Value, json};

const UNITS: i64 = 12;

#[derive(Debug)]
struct PostFixture {
    request: NewRequest,
    currency: usize,
    with_cargo: bool,
}

impl Command for PostFixture {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let world = &mut ctx.world;
        let Self {
            request,
            currency,
            with_cargo,
        } = *self;
        let Poster::Facility(facility) = request.poster else {
            unreachable!()
        };
        let facility = facility as usize;
        let node = request.node;
        let good = request.good;
        world.get_mut::<AgentTable>().mode.fill(MODE_AUTOMATED + 1);
        let store = world.get_mut::<InputStore>();
        store.take(facility, good, store.held(facility, good));
        let paid = [(
            Account::Facility(facility as i32),
            request.reward * request.quantity,
        )];
        // A closed guild would keep the order for its members first.
        if let Some(guild) = receiver(world, &ctx.services, node, good) {
            world.get_mut::<Dispositions>().set_style(guild, OPEN);
        }
        open_entry(world, &ctx.services, request, &paid).expect("a paid entry");
        let player = world.get_mut::<PlayerState>();
        player.node = node;
        player.travel_destination = -1;
        // Keep the game's starting cash and economy totals while making it local to the fixture.
        let cash = player.coins.iter().sum();
        player.coins.fill(0);
        player.coins[currency] = cash;
        let cart = world.get_mut::<CargoTable>();
        cart.clear(PLAYER_CART);
        if with_cargo {
            cart.change(PLAYER_CART, good, UNITS as i32);
        }
    }
}

fn receiver(world: &WorldState, services: &Services, node: i32, good: i32) -> Option<i32> {
    let data = (services.get::<NodeTable>(), &*services.database);
    GuildIndex::of(world.get()).receiver(data, node, good)
}

/// Whether a maker of the place would fill an order for the good from its output of the week.
fn has_maker(world: &WorldState, services: &Services, node: i32, good: i32) -> bool {
    let data = (services.get::<NodeTable>(), &*services.database);
    let guilds = GuildIndex::of(world.get());
    let guild = guilds.receiver(data, node, good);
    let facilities = world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| facilities.node[f] == node)
        .any(|f| guild.is_some() && guilds.member_of(world, data, f) == guild)
}

#[derive(Debug)]
struct GiveCargo(i32);

impl Command for GiveCargo {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, self.0, UNITS as i32);
    }
}

struct Delivery {
    game: Game,
    payload: Value,
    good: i32,
    reward: i64,
    currency: usize,
}

impl Delivery {
    fn new(with_cargo: bool) -> Result<Self, String> {
        let mut game = Game::new()?;
        let ctx = game.0.context();
        let facilities = ctx.world.get::<FacilityTable>();
        let database = &ctx.services.database;
        let markets = ctx.world.get::<MarketStore>();
        let board = ctx.world.get::<RequestBoard>();
        let routes = ctx.services.get::<RouteTable>();
        let (facility, node, good, reward) = (0..facilities.count())
            .find_map(|facility| {
                let def = &database.facilities[facilities.def_index[facility] as usize];
                let recipe = &database.recipes[def.method(database.era()).recipe];
                let node = facilities.node[facility];
                let [input] = recipe.inputs.as_slice() else {
                    return None;
                };
                markets.try_find_cell(node as usize, input.good.0)?;
                let reward = least_reward(database, markets, routes, node, input.good.0)?;
                let poster = Poster::Facility(facility as i32);
                (!has_maker(&ctx.world, &ctx.services, node, input.good.0)
                    && !def.state_owned
                    && board.find(poster, input.good.0).is_none()
                    && recipe.aids.is_empty()
                    && facilities.owner[facility] != OWNER_PLAYER
                    && facilities.cash[facility] >= reward * UNITS)
                    .then_some((facility, node, input.good, reward))
            })
            .ok_or("No funded facility with one traded input")?;
        let currency = ctx.services.get::<NodeTable>().continent[node as usize] as usize;
        let poster = Poster::Facility(facility as i32);
        let request = NewRequest {
            poster,
            node,
            good: good.0,
            min_grade: good.grade(),
            quantity: UNITS,
            reward,
            posted: ctx.turn(),
            deadline: ctx.turn() + 8,
        };
        game.0.queue(Box::new(PostFixture {
            request,
            currency,
            with_cargo,
        }));
        game.0.step().map_err(|error| error.to_string())?;
        let board = game.0.world().get::<RequestBoard>();
        let r = board.find(poster, good.0).ok_or("The entry is gone")?;
        // The week may have raised it.
        let reward = board.requests()[r].reward;
        Ok(Self {
            game,
            payload: json!({"request": request_id(poster, good.0), "qty": UNITS.to_string()}),
            good: good.0,
            reward,
            currency,
        })
    }

    fn coins(&self) -> i64 {
        self.game.0.world().get::<PlayerState>().coins[self.currency]
    }

    fn assert_delivered_once(&mut self, initial_coins: i64) -> Result<(), String> {
        let sim = &mut self.game.0;
        let board = sim.world().get::<RequestBoard>();
        assert!(board.player_lot().is_none());
        // The board also holds unrelated NPC bonds. Check the player purse below.
        assert_eq!(
            sim.world()
                .get::<CargoTable>()
                .quantity_of(PLAYER_CART, self.good),
            0
        );
        let paid = initial_coins + self.reward * UNITS;
        assert_eq!(self.coins(), paid);
        let after_delivery = self.game.bytes()?;
        assert!(take(&mut self.game.0, &self.payload, true).is_err());
        assert_eq!(self.game.bytes()?, after_delivery);
        self.game.0.step().map_err(|error| error.to_string())?;
        assert_eq!(self.coins(), paid);
        Ok(())
    }
}

#[test]
fn acceptance_can_deliver_and_pay_in_the_same_week() -> Result<(), String> {
    let mut fixture = Delivery::new(true)?;
    let initial_coins = fixture.coins();
    let receipt = take(&mut fixture.game.0, &fixture.payload, true)?;
    assert_eq!(receipt["committed"], true);
    fixture.assert_delivered_once(initial_coins)
}

#[test]
fn active_lot_survives_the_native_save_and_delivers_once() -> Result<(), String> {
    let mut fixture = Delivery::new(false)?;
    let initial_coins = fixture.coins();
    let receipt = take(&mut fixture.game.0, &fixture.payload, true)?;
    let bond: i64 = receipt["bond"].as_str().unwrap().parse().unwrap();
    assert!(bond > 0);
    assert_eq!(fixture.coins(), initial_coins - bond);
    let lot = view(fixture.game.0.context())["lot"].clone();
    assert_eq!(lot["id"], fixture.payload["request"]);
    assert_eq!(lot["qty"], fixture.payload["qty"]);
    assert_eq!(lot["bond"], receipt["bond"]);

    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let save = directory.path().join("delivery.save");
    Snapshot::capture(&fixture.game, json!([]))?.save(&save)?;
    fixture.game = Snapshot::load(&save)?.game()?;
    assert_eq!(view(fixture.game.0.context())["lot"], lot);
    assert_eq!(fixture.coins(), initial_coins - bond);

    fixture.game.0.queue(Box::new(GiveCargo(fixture.good)));
    fixture.game.0.step().map_err(|error| error.to_string())?;
    fixture.assert_delivered_once(initial_coins)
}
