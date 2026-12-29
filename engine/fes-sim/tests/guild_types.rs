//! Craft guilds are open or closed (regional guilds design 8.1, CG6): who may take an order in its
//! first weeks, when a closed guild gives that right up, and how the types are drawn.
use crate::common::fiscal::world_of_systems;
use crate::common::metals::set_turn;
use crate::common::trails::node;
use crate::common::{assert_saved_and_loaded, build_sample, build_written_roads, sample_config};
use crate::one_board::{post_again, taken};
use crate::requests_aggregate as flows;
use crate::requests_merchants as groups;

use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_save::{read_save, write_save};
use fes_sim::agents::dispositions::{draw, Dispositions};
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::books::GuildBooks;
use fes_sim::agents::regional_guilds::types::{members_until, seals_from, CLOSED, OPEN};
use fes_sim::agents::regional_guilds::{guild_region, member_of, trade_of, GuildIndex};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard, Take};
use fes_sim::agents::{FacilityTable, GroupTable, GuildMembershipTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::views;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::Simulation;

const CITY: &str = "aur_n1_r2_c1";
const POSTED: i32 = 10;
const REWARD: i64 = 50_000;
const YEAR_END: i32 = 51;
const FIRST: &str = "The members of the guild come first.";

fn set_style(sim: &mut Simulation, guild: i32, style: u8) {
    let types = sim.context_mut().world.get_mut::<Dispositions>();
    types.set_style(guild, style);
}

fn is_necessity(sim: &Simulation, good: i32) -> bool {
    let goods = &sim.context().services.database.goods;
    goods[good as usize].traits.is_necessity
}

/// The player stands in a city that orders a good from `guild`.
pub struct Order {
    pub sim: Simulation,
    pub place: i32,
    pub good: i32,
    pub guild: i32,
}

impl Order {
    /// A necessity or not, received by a craft guild of `style` or by the merchants.
    pub fn new(necessity: bool, crafts: bool, style: u8) -> Self {
        let mut order = Self::planned(necessity, crafts, style);
        order.post();
        order
    }

    /// The same before the order is made.
    fn planned(necessity: bool, crafts: bool, style: u8) -> Self {
        let mut sim = build_written_roads(&["facility.dividend_permille,0"]);
        let place = node(&sim, CITY);
        let player = sim.context_mut().world.get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (place, -1);
        let (good, guild) = Self::find(&sim, place, (necessity, crafts));
        set_style(&mut sim, guild, style);
        set_turn(&mut sim, POSTED);
        Self {
            sim,
            place,
            good,
            guild,
        }
    }

    fn find(sim: &Simulation, place: i32, wanted: (bool, bool)) -> (i32, i32) {
        let ctx = sim.context();
        let (db, nodes) = (&ctx.services.database, ctx.services.get::<NodeTable>());
        let groups = ctx.world.get::<GroupTable>();
        let guilds = GuildIndex::of(groups);
        let markets = ctx.world.get::<MarketStore>();
        let received = |good: i32| {
            markets.try_find_cell(place as usize, good)?;
            let guild = guilds.receiver((nodes, db), place, good)?;
            let is = (
                is_necessity(sim, good),
                groups.is_craft_guild(guild as usize),
            );
            (is == wanted).then_some((good, guild))
        };
        let mut goods = 0..db.goods.len() as i32;
        goods.find_map(received).expect("such a good")
    }

    fn post(&mut self) {
        let new = NewRequest {
            poster: Poster::Town(self.place),
            node: self.place,
            good: self.good,
            min_grade: GoodId(self.good).grade(),
            quantity: 10,
            reward: REWARD,
            posted: self.sim.context().turn(),
            deadline: self.sim.context().turn() + 8,
        };
        let payer = Account::Households(self.place);
        let ctx = self.sim.context_mut();
        let (coins, kind) = (REWARD * 10, TransferKind::Seeding);
        transfer(&mut ctx.world, Account::Genesis, payer, coins, kind);
        open_entry(&mut ctx.world, &ctx.services, new, &[(payer, coins)]).expect("a paid entry");
    }

    /// What the player reads, and whether merchants of the place find it, `week` weeks later.
    pub fn after(&mut self, week: i32) -> (Take, bool) {
        let turn = POSTED + week;
        set_turn(&mut self.sim, turn);
        let ctx = self.sim.context();
        let board = ctx.world.get::<RequestBoard>();
        let roads = ctx.services.get::<RoadDistances>();
        let mut rows = board.visible_from(self.place, roads, 4, turn);
        let lines = views::requests(ctx).requests;
        (lines[0].take, rows.next().is_some())
    }

    fn weeks(&mut self) -> Vec<(Take, bool)> {
        (1..=5).map(|week| self.after(week)).collect()
    }
}

#[test]
fn a_closed_guild_keeps_an_order_three_weeks_for_its_members() {
    assert_eq!(members_until(Some(CLOSED), false, false, 10, 3), 13);
    assert_eq!(members_until(Some(CLOSED), false, false, 10, 0), 0);
    let mut order = Order::new(false, true, CLOSED);
    let first = |weeks| (Take::MembersFirst(weeks), false);
    let free = (Take::Now, true);
    assert_eq!(
        order.weeks(),
        [first(3), first(2), first(1), free, free],
        "the three weeks after its making"
    );
    order.after(1);
    assert_eq!(Take::MembersFirst(3).refusal(), Some(FIRST));
    assert_saved_and_loaded(&order.sim);
}

/// Whether somebody outside the guild takes the entry of a scene, made `weeks` ago.
fn is_taken((sim, f, good): (&mut Simulation, usize, i32), style: u8, weeks: i32) -> bool {
    assert!(!is_necessity(sim, good));
    let guild = sim.world().get::<RequestBoard>().requests()[0].guild;
    let groups = sim.world().get::<GroupTable>();
    assert!(groups.is_craft_guild(guild as usize));
    set_style(sim, guild, style);
    set_turn(sim, weeks);
    post_again(sim, f, weeks);
    taken(sim)
}

#[test]
fn merchants_and_flows_wait_for_the_members() {
    for (style, weeks, free) in [(OPEN, 1, true), (CLOSED, 3, false), (CLOSED, 4, true)] {
        let mut s = groups::scene(&[], 4_000, true);
        let merchants = is_taken((&mut s.sim, s.f, s.good), style, weeks);
        let mut s = flows::scene(&[], 20, 6, 1, 1);
        let flows = is_taken((&mut s.sim, s.f, s.good), style, weeks);
        assert_eq!((merchants, flows), (free, free), "{style}, week {weeks}");
    }
}

#[test]
fn a_necessity_is_open_at_once_under_both_types() {
    for style in [OPEN, CLOSED] {
        assert_eq!(members_until(Some(style), false, true, 10, 3), 0);
        let mut order = Order::new(true, true, style);
        assert_eq!(order.weeks(), [(Take::Now, true); 5], "style {style}");
    }
}

#[test]
fn an_open_guild_has_no_first_right() {
    for style in [Some(OPEN), None] {
        assert_eq!(members_until(style, false, false, 10, 3), 0);
    }
    let mut order = Order::new(false, true, OPEN);
    assert_eq!(order.weeks(), [(Take::Now, true); 5]);
    // The second type of a merchant guild is a cartel, which keeps no order.
    let mut order = Order::new(false, false, 1);
    assert_eq!(order.weeks(), [(Take::Now, true); 5]);
}

#[test]
fn a_workshop_of_the_player_counts_as_a_member() {
    let mut order = Order::new(false, true, CLOSED);
    let services = std::sync::Arc::clone(&order.sim.context().services.database);
    let ctx = order.sim.context();
    let (nodes, groups) = (ctx.services.get::<NodeTable>(), ctx.world.get());
    let facilities = ctx.world.get::<FacilityTable>();
    let guilds = GuildIndex::of(groups);
    let of = |f: usize| {
        let region = guild_region(nodes, facilities.node[f]);
        guilds.craft(region, trade_of(&services, facilities.def_index[f]))
    };
    let own = (0..facilities.count())
        .find(|&f| facilities.level[f] > 0 && of(f) == Some(order.guild))
        .expect("a workshop of the guild");
    let world = &mut order.sim.context_mut().world;
    world.get_mut::<FacilityTable>().owner[own] = OWNER_PLAYER;
    assert_eq!(order.after(1).0, Take::MembersFirst(3), "no fee paid");
    let world = &mut order.sim.context_mut().world;
    let fees = world.get_mut::<GuildMembershipTable>();
    fees.extend(order.guild, POSTED);
    assert_eq!(order.after(1), (Take::Now, false), "but no merchant");
    let ctx = order.sim.context();
    assert_eq!(member_of(&ctx.world, &ctx.services, own), Some(order.guild));
    let world = &mut order.sim.context_mut().world;
    world.get_mut::<FacilityTable>().level[own] = 0;
    assert_eq!(order.after(1).0, Take::MembersFirst(3), "it has closed");
}

/// The counts of a guild's year, then the close of that year.
fn close_year(sim: &mut Simulation, guild: i32, year: i32, entries: [i32; 3]) -> bool {
    set_turn(sim, year * 52 + YEAR_END);
    let books = sim.context_mut().world.get_mut::<GuildBooks>();
    books.entries[guild as usize] = entries;
    sim.step().unwrap();
    assert_saved_and_loaded(sim);
    sim.world().get::<GuildBooks>().right_off[guild as usize]
}

#[test]
fn it_gives_the_right_up_after_a_bad_year_and_takes_it_back() {
    let mut sim = world_of_systems(&[], &[]);
    sim.step().unwrap();
    let groups = sim.world().get::<GroupTable>();
    let row = |crafts: bool| {
        let of = |&g: &usize| match crafts {
            true => groups.is_craft_guild(g),
            false => groups.is_merchant_guild(g),
        };
        (0..groups.count()).find(of).expect("a guild") as i32
    };
    let (guild, merchants) = (row(true), row(false));
    set_style(&mut sim, guild, CLOSED);
    assert!(close_year(&mut sim, guild, 0, [6, 5, 3]), "3 of 5 ran out");
    assert!(!close_year(&mut sim, guild, 1, [6, 5, 2]), "2 of 5");
    assert!(close_year(&mut sim, guild, 2, [6, 5, 5]));
    assert!(!close_year(&mut sim, guild, 3, [0; 3]), "a year without");
    assert!(!close_year(&mut sim, guild, 4, [6, 4, 2]), "just half");
    set_style(&mut sim, merchants, 1);
    assert!(!close_year(&mut sim, merchants, 5, [6, 5, 5]), "a cartel");
    set_style(&mut sim, guild, OPEN);
    assert!(!close_year(&mut sim, guild, 6, [6, 5, 5]), "an open one");
}

#[test]
fn an_order_made_in_a_year_without_the_right_is_open() {
    assert_eq!(members_until(Some(CLOSED), true, false, 10, 3), 0);
    let mut order = Order::planned(false, true, CLOSED);
    let world = &mut order.sim.context_mut().world;
    let groups = world.get::<GroupTable>().count();
    let books = world.get_mut::<GuildBooks>();
    books.right_off.resize(groups, false);
    books.right_off[order.guild as usize] = true;
    order.post();
    assert_eq!(order.weeks(), [(Take::Now, true); 5]);
}

#[test]
fn craft_shares_and_merchant_shares_are_drawn_apart() {
    let drawn = |config: &[&str], crafts: bool| -> Vec<(i32, Option<u8>)> {
        let sim = build_sample(config);
        let types = sim.world().get::<Dispositions>();
        let groups = sim.world().get::<GroupTable>();
        let of = |&g: &usize| match crafts {
            true => groups.is_craft_guild(g),
            false => groups.is_merchant_guild(g),
        };
        let rows = (0..groups.count()).filter(of).map(|g| g as i32);
        rows.map(|g| (g, types.style(g))).collect()
    };
    let all = |rows: Vec<(i32, Option<u8>)>, style: u8| {
        !rows.is_empty() && rows.iter().all(|&(_, of)| of == Some(style))
    };
    let closed_undercutters = [
        "guild.open_permille,0",
        "guild.closed_permille,1000",
        "guild.undercut_permille,1000",
        "guild.cartel_permille,0",
    ];
    assert!(all(drawn(&closed_undercutters, true), CLOSED));
    assert!(all(drawn(&closed_undercutters, false), 0));
    let own_stream = |(g, style): (i32, Option<u8>)| {
        style == Some(draw(42, "agents.dispositions.craft", g, &[500, 500]))
    };
    assert!(drawn(&[], true).into_iter().all(own_stream));
    let uneven = GameDatabase::load(&sample_config(&["guild.open_permille,400"]));
    assert!(uneven.is_err(), "the shares are the whole");
}

#[test]
fn an_open_guild_seals_high_and_best_a_closed_one_best_only() {
    assert_eq!(seals_from(Some(OPEN)), QualityGrade::High);
    assert_eq!(seals_from(None), QualityGrade::High);
    assert_eq!(seals_from(Some(CLOSED)), QualityGrade::Best);
}

#[test]
fn the_view_shows_the_type() {
    let mut order = Order::new(false, true, CLOSED);
    for style in [CLOSED, OPEN] {
        set_style(&mut order.sim, order.guild, style);
        let view = views::dispositions(order.sim.context());
        let mut lines = view.groups.iter();
        let line = lines.find(|line| line.group == order.guild);
        assert_eq!(line.expect("the guild").style, Some(style));
    }
}

/// The last field of an entry: the first one starts after the count, and holds 82 bytes.
const FIRST_RIGHT: std::ops::Range<usize> = 78..82;

#[test]
fn a_right_no_guild_can_give_cannot_be_loaded() {
    let order = Order::new(false, true, CLOSED);
    let services = &order.sim.context().services;
    let (header, sections) = read_save(&order.sim.save()).expect("a save");
    let loads = |guild: i32, until: i32| {
        let mut sections = sections.clone();
        let mut board = sections.iter_mut().filter(|s| s.key == "agents.requests");
        let data = &mut board.next().expect("the board").bytes;
        assert_eq!(data[FIRST_RIGHT], (POSTED + 3).to_le_bytes());
        data[66..70].copy_from_slice(&guild.to_le_bytes());
        data[FIRST_RIGHT].copy_from_slice(&until.to_le_bytes());
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &write_save(&header, &sections)).is_ok()
    };
    let groups = order.sim.world().get::<GroupTable>();
    let merchants = (0..groups.count()).find(|&g| groups.is_merchant_guild(g));
    assert!(loads(order.guild, POSTED + 1) && loads(-1, 0));
    assert!(!loads(order.guild, POSTED), "over before it was read");
    assert!(!loads(order.guild, -1));
    assert!(!loads(-1, POSTED + 3), "no guild");
    assert!(!loads(merchants.unwrap() as i32, POSTED + 3));
}

#[test]
fn a_year_without_the_right_is_a_craft_guilds() {
    let mut sim = world_of_systems(&[], &[]);
    sim.step().unwrap();
    let groups = sim.world().get::<GroupTable>();
    let craft = (0..groups.count()).find(|&g| groups.is_craft_guild(g));
    let merchants = (0..groups.count()).find(|&g| groups.is_merchant_guild(g));
    let (db, map) = {
        let services = &sim.context().services;
        (services.database.clone(), services.map.clone())
    };
    let mut loads = |change: &dyn Fn(&mut Vec<bool>)| {
        let books = sim.context_mut().world.get_mut::<GuildBooks>();
        let sound = books.right_off.clone();
        change(&mut books.right_off);
        let save = sim.save();
        let books = sim.context_mut().world.get_mut::<GuildBooks>();
        books.right_off = sound;
        Simulation::load((*db).clone(), (*map).clone(), &save).is_ok()
    };
    assert!(loads(&|off| off[craft.unwrap()] = true));
    assert!(!loads(&|off| off[merchants.unwrap()] = true));
    assert!(!loads(&|off| off.push(false)));
}
