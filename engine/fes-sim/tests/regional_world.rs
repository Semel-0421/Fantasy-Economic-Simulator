//! What the rules of the regional guilds keep in a world that runs (regional guilds, Task R17). The
//! tests its plan shares with the dispositions are in `dispositions_world`.
use crate::common::eras::mid;
use crate::common::land::LandMap;
use crate::common::trails::node;
use crate::common::{market_seller, sample_config};
use crate::dispositions_world::{begin, worlds};
use crate::guild_types::Order;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::DataSource;
use fes_sim::agents::discontent::{pace, Discontent};
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::facilities::OWNER_BANK;
use fes_sim::agents::groups::KIND_TRADING_COMPANY;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::books::GuildBooks;
use fes_sim::agents::regional_guilds::types::CLOSED;
use fes_sim::agents::regional_guilds::{member_of, MERCHANT_TRADE};
use fes_sim::agents::requests::least::best_price_around;
use fes_sim::agents::requests::{RequestBoard, Take};
use fes_sim::agents::{
    AgentTable, FacilityTable, GroupTable, GuildMembershipTable, MigrationState,
};
use fes_sim::economy::markets::LotMark;
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::sim_order;
use fes_sim::testing::{lay_to_rest, names};
use fes_sim::views::{
    dispositions, requests, settlement, GroupLine, GuildFacts, NameView, SettlementView,
};
use fes_sim::world::RouteTable;
use fes_sim::{
    Module, SimBuilder, SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System,
    WorldState,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const REGION: &str = "aur_n1_r2";
const VILLAGE: &str = "aur_n1_r2_c1_v1";

fn world(sim: &mut Simulation) -> &mut WorldState {
    &mut sim.context_mut().world
}

fn line(sim: &Simulation, group: i32) -> GroupLine {
    let lines = dispositions(sim.context()).groups;
    let mut own = lines.into_iter().filter(|line| line.group == group);
    own.next().expect("a line")
}

fn facts(sim: &Simulation, guild: i32) -> GuildFacts {
    line(sim, guild).guild.expect("a guild")
}

/// What the player sees of the place it stands in.
fn seen_from(sim: &mut Simulation, place: i32) -> SettlementView {
    world(sim).get_mut::<PlayerState>().node = place;
    settlement(sim).expect("a settlement")
}

/// The open workshops of a guild.
fn workshops(sim: &Simulation, guild: i32) -> Vec<usize> {
    let ctx = sim.context();
    let table = ctx.world.get::<FacilityTable>();
    let open = (0..table.count()).filter(|&f| table.level[f] > 0);
    open.filter(|&f| member_of(&ctx.world, &ctx.services, f) == Some(guild))
        .collect()
}

/// Reads the board in the week, when its entries are made and before a price moves. It counts the
/// entries it compared.
#[derive(Clone, Default)]
struct RewardCheck(Arc<AtomicU64>);

impl Module for RewardCheck {
    fn id(&self) -> &'static str {
        "test.rewards"
    }
    fn requires(&self) -> &[&'static str] {
        &["agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(self.clone()))
    }
}

impl System for RewardCheck {
    fn id(&self) -> &'static str {
        "test.rewards"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }
    fn order(&self) -> i32 {
        sim_order::LATE + 1
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let markets = ctx.world.get::<MarketStore>();
        let routes = ctx.services.get::<RouteTable>();
        let board = ctx.world.get::<RequestBoard>().requests().iter();
        for q in board.filter(|q| !q.closed && q.open > 0 && q.reserved == 0) {
            let around = best_price_around(markets, routes, q.node, q.good);
            assert!(
                around.is_none_or(|price| q.reward > price),
                "{q:?} {around:?}"
            );
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

#[test]
fn every_entry_pays_more_than_every_price_around_it() {
    let (sample, land) = (sample_config(&[]), LandMap::new(&[]));
    for source in [&sample as &dyn DataSource, &land] {
        let check = RewardCheck::default();
        let builder = SimulationBuilder::from_data(source, 42).unwrap();
        let builder = builder.add_module(Box::new(check.clone())).unwrap();
        let mut sim = builder.build().unwrap();
        begin(&mut sim);
        for _ in 0..52 {
            sim.step().unwrap();
        }
        assert!(check.0.load(Ordering::Relaxed) > 0, "no entry was compared");
    }
}

/// Goods on the road were paid when they set off, so their units hold no coins, and an entry that
/// ended was paid back.
fn assert_accounts(board: &RequestBoard) {
    let mut unpaid: Vec<i64> = board.requests().iter().map(|q| q.outstanding()).collect();
    for flight in board.flights().iter().filter(|flight| flight.request >= 0) {
        unpaid[flight.request as usize] -= flight.qty;
    }
    for (q, units) in board.requests().iter().zip(unpaid) {
        let units = if q.closed { 0 } else { units };
        assert_eq!(q.escrow, q.reward * units, "{q:?}");
    }
}

#[test]
fn every_account_holds_reward_times_units() {
    for mut sim in worlds(&[]) {
        for _ in 0..52 {
            sim.step().unwrap();
            assert_accounts(sim.world().get::<RequestBoard>());
        }
    }
}

/// The order of the scene as a player who is no member reads it.
fn see_the_order(order: &Order) {
    let row = requests(order.sim.context()).requests[0];
    assert_eq!(
        (row.node, row.good, row.open),
        (order.place, order.good, 10)
    );
    assert_eq!((row.reward, row.deadline, row.turns_away), (50_000, 18, 0));
    assert_eq!((row.guild, row.take), (order.guild, Take::MembersFirst(3)));
}

/// The region of another craft guild and the guild.
fn craft_elsewhere(sim: &Simulation, region: i32) -> (i32, i32) {
    let groups = sim.world().get::<GroupTable>();
    let mut guilds = (0..groups.count()).filter(|&g| groups.is_craft_guild(g));
    let other = guilds.find(|&g| groups.node[g] != region);
    let other = other.expect("a craft guild elsewhere");
    (groups.node[other], other as i32)
}

/// A craft guild of the region with one of two names left, and a third name in another region.
fn see_the_craft(sim: &mut Simulation, (region, guild): (i32, i32), named: i32) {
    let shops = workshops(sim, guild);
    assert!(shops.len() > 1);
    let groups = sim.world().get::<GroupTable>().count();
    names::grant(world(sim), (region, guild), named + 1);
    let books = world(sim).get_mut::<GuildBooks>();
    books.names.last_mut().unwrap().lost = 9;
    let other = craft_elsewhere(sim, region);
    names::grant(world(sim), other, named + 2);
    let books = world(sim).get_mut::<GuildBooks>();
    books.units.resize(groups, [0; 3]);
    books.units[guild as usize] = [40, 7, 5];
    books.right_off.resize(groups, false);
    let seen = GuildFacts {
        region,
        trade: sim.world().get::<GroupTable>().category[guild as usize],
        members: shops.len() as i32,
        orders_open: 1,
        units_open: 10,
        units_filled: 7,
        names: vec![named],
        first_right_off: false,
        ..facts(sim, guild)
    };
    assert_eq!(facts(sim, guild), seen);
    assert_eq!(line(sim, guild).style, Some(CLOSED));
    world(sim).get_mut::<FacilityTable>().owner[shops[0]] = OWNER_BANK;
    world(sim).get_mut::<GuildBooks>().right_off[guild as usize] = true;
    let less = facts(sim, guild);
    let expected = (seen.members - 1, true);
    assert_eq!((less.members, less.first_right_off), expected);
}

fn see_the_merchants(sim: &mut Simulation, region: i32) {
    let merchants = sim.world().get::<GroupTable>().merchant_guild_of(region);
    let merchants = merchants.expect("the merchants");
    let agents = world(sim).get_mut::<AgentTable>();
    agents.association.fill(-1);
    agents.association[..3].fill(merchants);
    let seen = facts(sim, merchants);
    assert_eq!((seen.region, seen.trade), (region, MERCHANT_TRADE));
    assert_eq!(
        (seen.companies_permille, seen.largest_owner_permille),
        (0, 0)
    );
    assert_eq!((seen.members, seen.orders_open), (3, 0));
    assert!(seen.names.is_empty(), "the names are the craft's");
    let turn = sim.turn();
    let fees = world(sim).get_mut::<GuildMembershipTable>();
    fees.extend(merchants, turn);
    assert_eq!(facts(sim, merchants).members, 4, "and the player");
    lay_to_rest(sim.context_mut(), 0);
    world(sim).get_mut::<AgentTable>().association[0] = merchants;
    assert_eq!(facts(sim, merchants).members, 3, "one trades no more");
}

/// Twenty sealed units on the shelf of the place, which lies in the region of the name.
fn see_the_shelf(sim: &mut Simulation, (region, place): (i32, i32), (name, good): (u16, i32)) {
    let cell = {
        let best = GoodId::from(good, QualityGrade::High).0;
        let markets = sim.world().get::<MarketStore>();
        markets.try_find_cell(place as usize, best).expect("a cell")
    };
    let mark = LotMark { name, maker: 0 };
    let dealer = market_seller(sim, place as usize);
    names::shelve(world(sim), cell, dealer, (20, Some(mark)), 100);
    let shelf = NameView {
        region,
        good,
        stock: 20,
        premium_permille: 0,
    };
    assert_eq!(seen_from(sim, place).names, [shelf]);
}

/// A town, whose people are free, and a village before and after its people are.
fn see_the_people(sim: &mut Simulation, town: i32, village: i32) {
    let figures = &mut world(sim).get_mut::<Discontent>().figure;
    (figures[town as usize], figures[village as usize]) = (410, 800);
    world(sim).get_mut::<MigrationState>().free_share[village as usize] = 0;
    let seen = seen_from(sim, town).discontent;
    assert_eq!((seen.figure, seen.pace_permille), (410, None));
    let rules = &sim.context().services.database.config.regional;
    let bound = Some(pace(800, rules));
    assert_eq!(seen_from(sim, village).discontent.pace_permille, bound);
    world(sim).get_mut::<MigrationState>().free_share[village as usize] = Fx::ONE_RAW;
    assert_eq!(seen_from(sim, village).discontent.pace_permille, None);
}

#[test]
fn the_views_show_all_that_v3_lists_and_no_hidden_type() {
    let mut order = Order::new(false, true, CLOSED);
    order.after(1);
    see_the_order(&order);
    let (place, guild) = (order.place, order.guild);
    let sim = &mut order.sim;
    let [region, village] = [REGION, VILLAGE].map(|key| node(sim, key));
    let ale = mid(sim, "ale").base_index();
    let name = names::grant(world(sim), (region, guild), ale);
    see_the_craft(sim, (region, guild), ale);
    see_the_merchants(sim, region);
    see_the_shelf(sim, (region, place), (name, ale));
    see_the_people(sim, place, village);

    let groups = world(sim).get_mut::<GroupTable>();
    let firm = groups.add(KIND_TRADING_COMPANY, place, -1, 0, false);
    world(sim).get_mut::<Dispositions>().set_style(firm, 2);
    let firm = line(sim, firm);
    let seen = (firm.style, firm.step_permille, firm.guild);
    assert_eq!(seen, (None, None, None));
}
