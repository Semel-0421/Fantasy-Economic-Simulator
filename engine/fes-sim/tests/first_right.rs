//! Who orders decides whether a closed guild keeps an order (regional guilds design 8.1, CG6): what
//! a workshop needs to make a necessity is open to everybody at once, whatever the good.
use crate::common::eras::{db, mid, still_in};
use crate::common::metals::set_turn;
use fes_core::GoodId;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::types::CLOSED;
use fes_sim::agents::regional_guilds::{guild_region, GuildIndex};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::{request_id, NewRequest, Poster, RequestBoard};
use fes_sim::agents::{FacilityTable, GroupTable, InputStore};
use fes_sim::commands::requests::TakeRequest;
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::{Command, CommandResult, Simulation};

const POSTED: i32 = 10;
const UNITS: i64 = 5;
const REWARD: i64 = 50_000;

/// Three workshops at one place under closed guilds, one for the trade of every good they order.
struct Place {
    sim: Simulation,
    node: i32,
    rows: Vec<usize>,
}

impl Place {
    fn new() -> Self {
        let (mut sim, rows) = still_in((1, 3), &["bakery", "toolsmith", "mill"]);
        let node = sim.world().get::<FacilityTable>().node[rows[0]];
        let player = sim.context_mut().world.get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (node, -1);
        player.coins.fill(1_000_000_000);
        let mut place = Self { sim, node, rows };
        for key in ["flour", "aether_fuel", "iron", "grain"] {
            place.close_guild(key);
        }
        set_turn(&mut place.sim, POSTED);
        place
    }

    /// The craft guild that receives orders for a good: that of the region, or one moved there.
    fn close_guild(&mut self, key: &str) {
        let good = mid(&self.sim, key).0;
        let trade = db(&self.sim).goods[good as usize].category_index;
        let ctx = self.sim.context();
        let region = guild_region(ctx.services.get::<NodeTable>(), self.node);
        let groups = ctx.world.get::<GroupTable>();
        let guild = GuildIndex::of(groups).craft(region, trade);
        let guild = guild.unwrap_or_else(|| {
            let away = |&g: &usize| groups.is_craft_guild(g) && groups.node[g] != region;
            (0..groups.count()).find(away).expect("a guild") as i32
        });
        let world = &mut self.sim.context_mut().world;
        let groups = world.get_mut::<GroupTable>();
        let row = guild as usize;
        (groups.node[row], groups.category[row]) = (region, trade);
        world.get_mut::<Dispositions>().set_style(guild, CLOSED);
    }

    fn row(&self, kind: &str) -> usize {
        let (db, table) = (db(&self.sim), self.sim.world().get::<FacilityTable>());
        let is = |&&f: &&usize| db.facilities[table.def_index[f] as usize].key == kind;
        *self.rows.iter().find(is).expect("a workshop")
    }

    /// The workshop orders a good this week; the id of the order.
    fn post(&mut self, kind: &str, key: &str) -> i32 {
        let (f, good) = (self.row(kind), mid(&self.sim, key).0);
        let turn = self.sim.turn();
        let new = NewRequest {
            poster: Poster::Facility(f as i32),
            node: self.node,
            good,
            min_grade: GoodId(good).grade(),
            quantity: UNITS,
            reward: REWARD,
            posted: turn,
            deadline: turn + 8,
        };
        let paid = [(Account::Facility(f as i32), REWARD * UNITS)];
        let ctx = self.sim.context_mut();
        let r = open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
        let guild = ctx.world.get::<RequestBoard>().requests()[r].guild;
        assert!(ctx.world.get::<GroupTable>().is_craft_guild(guild as usize));
        request_id(new.poster, good)
    }

    /// Whether the merchants of the place find the order `week` weeks after its making.
    fn is_open(&self, id: i32, week: i32) -> bool {
        let ctx = self.sim.context();
        let board = ctx.world.get::<RequestBoard>();
        let roads = ctx.services.get::<RoadDistances>();
        let mut rows = board.visible_from(self.node, roads, 4, POSTED + week);
        rows.any(|r| {
            let q = board.requests()[r];
            request_id(q.poster, q.good) == id
        })
    }

    /// The weeks from the first on in which nobody but the members takes it.
    fn weeks_closed(&self, id: i32) -> usize {
        (1..=8).take_while(|&week| !self.is_open(id, week)).count()
    }

    /// The player, no member, asks for the whole order in the week after its making.
    fn fill(&mut self, id: i32, key: &str) -> CommandResult {
        let good = mid(&self.sim, key).0;
        set_turn(&mut self.sim, POSTED + 1);
        let cart = self.sim.context_mut().world.get_mut::<CargoTable>();
        cart.clear(PLAYER_CART);
        cart.change(PLAYER_CART, good, UNITS as i32);
        let take = TakeRequest {
            request: id,
            quantity: UNITS,
        };
        let answer = take.validate(self.sim.context());
        self.sim.queue(Box::new(take));
        self.sim.step().expect("step");
        answer
    }

    fn held(&self, kind: &str, key: &str) -> i64 {
        let store = self.sim.world().get::<InputStore>();
        store.held(self.row(kind), mid(&self.sim, key).0)
    }
}

#[test]
fn an_outsider_fills_a_bakerys_orders_in_the_first_week() {
    for key in ["flour", "aether_fuel"] {
        let mut place = Place::new();
        let bakery = place.row("bakery");
        let turn = place.sim.turn();
        let table = place.sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(bakery, 3, turn);
        let id = place.post("bakery", key);
        assert_eq!(place.weeks_closed(id), 0, "{key}");
        let taken = place.fill(id, key);
        assert_eq!(taken.reject(), None, "{key}");
        assert_eq!(place.held("bakery", key), UNITS, "{key}");
    }
}

#[test]
fn the_chain_is_not_followed_further_down() {
    for (kind, key) in [("toolsmith", "iron"), ("mill", "grain")] {
        let mut place = Place::new();
        let id = place.post(kind, key);
        assert_eq!(place.weeks_closed(id), 3, "{key}");
        let taken = place.fill(id, key);
        assert!(taken.reject().is_some(), "{key}");
        assert_eq!(place.held(kind, key), 0, "{key}");
    }
}

#[test]
fn a_workshop_of_the_player_orders_like_any_other() {
    let mut place = Place::new();
    let table = place.sim.context_mut().world.get_mut::<FacilityTable>();
    table.owner.fill(OWNER_PLAYER);
    let (bakery, mill) = (place.post("bakery", "flour"), place.post("mill", "grain"));
    let weeks = [bakery, mill].map(|id| place.weeks_closed(id));
    assert_eq!(weeks, [0, 3]);
}
