//! The merchant guild of a region: its halls, its members and what a membership brings (regional
//! guilds design 8.2, MG2).
use crate::common::build_sample;
use crate::common::metals::set_turn;
use crate::systems_banks::{borrow, of, own_city_facility, place_at, refs, run_until, CITY, QUIET};
use fes_core::{QualityGrade, WorldLevel};
use fes_sim::agents::balance_sheet::collateral_value;
use fes_sim::agents::bank_system::{CollateralKind, CollateralSeized};
use fes_sim::agents::cargo::{guild_hall_holder, PLAYER_CART};
use fes_sim::agents::groups::KIND_GUILD;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::{guild_region, halls_of, MERCHANT_TRADE};
use fes_sim::agents::{CargoTable, GroupTable, GuildMembershipTable};
use fes_sim::commands::licenses::member_of_trade;
use fes_sim::commands::places::{JoinGuild, MoveGuildHallCargo};
use fes_sim::commands::travel::member_here;
use fes_sim::commands::{Command, CommandResult};
use fes_sim::economy::MarketStore;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

/// A world, the region of the first city and that region's guilds. Its people buy the `good`.
struct Region {
    sim: Simulation,
    good: i32,
    cities: Vec<i32>,
    region: i32,
    merchants: i32,
    craft: i32,
}

impl Region {
    fn new(config: &[&str]) -> Self {
        let sim = build_sample(config);
        let nodes = nodes(&sim);
        let first = nodes.try_find(CITY).unwrap().0;
        let region = guild_region(nodes, first);
        let cities = places(&sim, WorldLevel::City, |n| guild_region(nodes, n) == region);
        assert!(cities.len() > 1);
        let guilds = guilds_of(&sim, region);
        let trade = |g: i32| sim.world().get::<GroupTable>().category[g as usize];
        let find = |merchant| {
            let mut all = guilds.iter().copied();
            all.find(|&g| (trade(g) == MERCHANT_TRADE) == merchant)
                .unwrap()
        };
        let (merchants, craft) = (find(true), find(false));
        let db = &sim.context().services.database;
        let bread = db.try_get_good("bread", QualityGrade::Mid);
        Self {
            good: bread.expect("bread").0,
            sim,
            cities,
            region,
            merchants,
            craft,
        }
    }

    fn stand(&mut self, node: i32) {
        let player = self.sim.context_mut().world.get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (node, -1);
    }

    fn pay_fee(&mut self, guild: i32) {
        let turn = self.sim.turn();
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<GuildMembershipTable>().extend(guild, turn);
    }

    fn may_join(&self, guild: i32) -> bool {
        JoinGuild { guild }.validate(self.sim.context()) == CommandResult::Ok
    }

    /// Moves goods to or from the hall where the player stands, if that is allowed.
    fn move_goods(&mut self, guild: i32, quantity: i32, to_hall: bool) -> bool {
        let order = MoveGuildHallCargo {
            guild,
            good: self.good,
            quantity,
            to_hall,
        };
        let taken = order.validate(self.sim.context()) == CommandResult::Ok;
        if taken {
            order.apply(self.sim.context_mut());
        }
        taken
    }

    fn put(&mut self, holder: i32, quantity: i32) {
        let world = &mut self.sim.context_mut().world;
        world
            .get_mut::<CargoTable>()
            .change(holder, self.good, quantity);
    }

    fn stock(&self, holder: i32) -> i32 {
        let cargo = self.sim.world().get::<CargoTable>();
        cargo.quantity_of(holder, self.good)
    }

    fn in_halls(&self) -> Vec<i32> {
        let halls = self.cities.iter().map(|&city| guild_hall_holder(city));
        halls.map(|hall| self.stock(hall)).collect()
    }
}

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get::<NodeTable>()
}

fn places(sim: &Simulation, level: WorldLevel, keep: impl Fn(i32) -> bool) -> Vec<i32> {
    let nodes = nodes(sim);
    let all = 0..nodes.count() as i32;
    all.filter(|&n| nodes.level_of(n) == level && keep(n))
        .collect()
}

fn guilds_of(sim: &Simulation, region: i32) -> Vec<i32> {
    let groups = sim.world().get::<GroupTable>();
    let of = |&g: &usize| (groups.kind[g], groups.node[g]) == (KIND_GUILD, region);
    (0..groups.count()).filter(of).map(|g| g as i32).collect()
}

#[test]
fn goods_left_in_one_hall_are_not_in_another() {
    let mut r = Region::new(&[]);
    let (here, there) = (r.cities[0], r.cities[1]);
    r.pay_fee(r.merchants);
    r.stand(here);
    r.put(PLAYER_CART, 3 - r.stock(PLAYER_CART));
    assert!(r.move_goods(r.merchants, 2, true));
    assert_eq!((r.stock(PLAYER_CART), r.in_halls()), (1, vec![2, 0]));
    r.stand(there);
    assert!(!r.move_goods(r.merchants, 1, false), "nothing lies here");
    assert!(r.move_goods(r.merchants, 1, true));
    assert_eq!(r.in_halls(), [2, 1]);
    r.stand(here);
    assert!(r.move_goods(r.merchants, 2, false));
    assert_eq!((r.stock(PLAYER_CART), r.in_halls()), (2, vec![0, 1]));
}

#[test]
fn every_city_of_the_region_has_the_hall() {
    let mut r = Region::new(&[
        "guild.hall_max_weight,1000000",
        "guild.hall_max_size,1000000",
    ]);
    let halls = |guild| {
        let groups = r.sim.world().get::<GroupTable>();
        halls_of(nodes(&r.sim), guild, groups)
    };
    assert_eq!(halls(r.merchants), r.cities);
    assert!(halls(r.craft).is_empty());
    r.pay_fee(r.merchants);
    r.pay_fee(r.craft);
    for city in r.cities.clone() {
        r.stand(city);
        r.put(PLAYER_CART, 1);
        assert!(!r.move_goods(r.craft, 1, true), "a craft guild has no hall");
        assert!(r.move_goods(r.merchants, 1, true));
    }
    assert_eq!(r.in_halls(), vec![1; r.cities.len()]);
}

#[test]
fn a_full_hall_leaves_the_room_of_the_next() {
    let mut r = Region::new(&[]);
    let markets = r.sim.world().get::<MarketStore>();
    let config = &r.sim.context().services.database.config;
    let by_weight =
        config.guild_hall_max_weight / i64::from(markets.good_weight[r.good as usize]).max(1);
    let by_size = config.guild_hall_max_size / i64::from(markets.good_size[r.good as usize]).max(1);
    let room = by_weight.min(by_size) as i32;
    r.pay_fee(r.merchants);
    r.put(guild_hall_holder(r.cities[0]), room);
    r.put(PLAYER_CART, 1);
    r.stand(r.cities[0]);
    assert!(!r.move_goods(r.merchants, 1, true), "full");
    r.stand(r.cities[1]);
    assert!(r.move_goods(r.merchants, 1, true));
}

#[test]
fn the_player_joins_in_any_city_of_the_region() {
    let mut r = Region::new(&[]);
    let fee = r.sim.context().services.database.config.guild_fee;
    let coins = &mut r.sim.context_mut().world.get_mut::<PlayerState>().coins;
    coins.fill(fee);
    for city in places(&r.sim, WorldLevel::City, |_| true) {
        r.stand(city);
        for guild in [r.merchants, r.craft] {
            assert_eq!(r.may_join(guild), r.cities.contains(&city), "{city}");
        }
    }
    let village = places(&r.sim, WorldLevel::Village, |n| {
        guild_region(nodes(&r.sim), n) == r.region
    })[0];
    r.stand(village);
    assert!(!r.may_join(r.merchants), "guilds sit in cities");
    let guilds = |r: &Region| r.sim.world().get::<GroupTable>().cash[r.craft as usize];
    let before = guilds(&r);
    r.stand(r.cities[1]);
    JoinGuild { guild: r.craft }.apply(r.sim.context_mut());
    assert_eq!(guilds(&r), before + fee);
    let paid = r.sim.world().get::<GuildMembershipTable>();
    assert!(paid.is_member(r.craft, r.sim.turn()));
    assert!(!paid.is_member(r.merchants, r.sim.turn()));
}

#[test]
fn a_member_is_a_member_in_the_whole_region_and_not_beyond() {
    let mut r = Region::new(&[]);
    let member = |r: &Region| {
        places(&r.sim, WorldLevel::City, |_| true)
            .into_iter()
            .chain(places(&r.sim, WorldLevel::Village, |_| true))
            .filter(|&n| member_here(r.sim.world(), nodes(&r.sim), n, r.sim.turn()))
            .collect::<Vec<_>>()
    };
    r.pay_fee(r.craft);
    assert!(member(&r).is_empty(), "the merchant guild insures trips");
    r.pay_fee(r.merchants);
    let inside = |n| guild_region(nodes(&r.sim), n) == r.region;
    let mut due = r.cities.clone();
    due.extend(places(&r.sim, WorldLevel::Village, inside));
    assert!(due.len() > r.cities.len());
    assert_eq!(member(&r), due);
    set_turn(&mut r.sim, 52);
    assert!(member(&r).is_empty(), "the year is over");
}

#[test]
fn the_merchant_guild_recommends_for_the_trades_of_its_region() {
    let mut r = Region::new(&[]);
    let groups = r.sim.world().get::<GroupTable>();
    let guilds = guilds_of(&r.sim, r.region);
    let trade = |g: i32| groups.category[g as usize];
    let own = trade(r.craft);
    let mut trades: Vec<i32> = guilds.into_iter().map(trade).collect();
    trades.retain(|&trade| trade != MERCHANT_TRADE);
    trades.sort_unstable();
    let known = r.sim.world().get::<MarketStore>().good_category.iter();
    let last = *known.max().unwrap();
    assert!((trades.len() as i32) < last + 1, "a trade the region lacks");
    let nations = places(&r.sim, WorldLevel::Nation, |_| true);
    let home = nodes(&r.sim).ancestor_at(r.region, WorldLevel::Nation);
    let covered = |r: &Region, nation: i32| {
        let (world, turn) = (r.sim.world(), r.sim.turn());
        let covers = |&trade: &i32| member_of_trade(world, nodes(&r.sim), nation, trade, turn);
        (MERCHANT_TRADE..=last).filter(covers).collect::<Vec<_>>()
    };
    r.pay_fee(r.craft);
    assert_eq!(covered(&r, home), [own], "a craft guild for its own trade");
    r.pay_fee(r.merchants);
    for nation in nations {
        let due = if nation == home { &trades[..] } else { &[] };
        assert_eq!(covered(&r, nation), due);
    }
}

#[test]
fn goods_in_a_hall_count_at_the_price_of_its_city() {
    let mut r = Region::new(&[]);
    let continent = nodes(&r.sim).continent[r.region as usize];
    let value = |r: &Region| collateral_value(r.sim.world(), refs(&r.sim), continent);
    let before = value(&r);
    let mut due = 0;
    for (city, price) in r.cities.clone().into_iter().zip([10, 700]) {
        let markets = r.sim.context_mut().world.get_mut::<MarketStore>();
        let cell = markets
            .try_find_cell(city as usize, r.good)
            .expect("a market of the good");
        markets.price[cell] = price;
        r.put(guild_hall_holder(city), 2);
        due += 2 * i64::from(price);
    }
    assert_eq!(value(&r), before + due);
}

#[test]
fn a_seized_guild_answers_with_all_its_halls() {
    let mut r = Region::new(QUIET);
    place_at(&mut r.sim, CITY, 0);
    own_city_facility(&mut r.sim);
    borrow(&mut r.sim, 2_000);
    place_at(&mut r.sim, "aur_n1_r1_c1_v1", 0);
    for city in r.cities.clone() {
        r.put(guild_hall_holder(city), 1);
        let groups = r.sim.context_mut().world.get_mut::<GroupTable>();
        let dealer = groups.add_wholesaler(city) as usize;
        groups.cash[dealer] = 100_000;
    }
    let grace = r.sim.context().services.database.config.loan_grace_weeks;
    let events = run_until::<CollateralSeized>(&mut r.sim, grace + 3);
    let seized = of::<CollateralSeized>(&events);
    let halls = seized
        .iter()
        .filter(|s| s.kind == CollateralKind::WarehouseCargo);
    assert_eq!(halls.count(), r.cities.len(), "{seized:?}");
    assert_eq!(r.in_halls(), vec![0; r.cities.len()]);
}

fn loads(sim: &Simulation) -> bool {
    let services = &sim.context().services;
    let (db, map) = (&services.database, &services.map);
    Simulation::load((**db).clone(), (**map).clone(), &sim.save()).is_ok()
}

#[test]
fn a_hall_outside_the_cities_is_refused_at_load() {
    let mut r = Region::new(&[]);
    r.put(guild_hall_holder(r.cities[1]), 1);
    assert!(loads(&r.sim));
    for place in [r.region, nodes(&r.sim).count() as i32] {
        r.put(guild_hall_holder(place), 1);
        assert!(!loads(&r.sim), "{place}");
        r.put(guild_hall_holder(place), -1);
    }
    assert!(loads(&r.sim));
}

#[test]
fn a_membership_of_no_guild_is_refused_at_load() {
    let mut r = Region::new(&[]);
    let groups = r.sim.world().get::<GroupTable>();
    let other = (0..groups.count()).find(|&g| groups.kind[g] != KIND_GUILD);
    let strangers = [other.unwrap() as i32, groups.count() as i32, -1];
    r.pay_fee(r.merchants);
    assert!(loads(&r.sim));
    for guild in strangers {
        r.pay_fee(guild);
        assert!(!loads(&r.sim), "{guild}");
        let world = &mut r.sim.context_mut().world;
        let paid = world.get_mut::<GuildMembershipTable>();
        paid.remove_row_swap_back(1);
    }
}

/// What `change` makes of a sound save is refused.
fn is_refused(change: impl Fn(&Region, &mut GroupTable)) {
    let mut r = Region::new(&[]);
    r.pay_fee(r.merchants);
    r.pay_fee(r.craft);
    assert!(loads(&r.sim));
    let mut groups = r.sim.world().get::<GroupTable>().clone();
    change(&r, &mut groups);
    *r.sim.context_mut().world.get_mut::<GroupTable>() = groups;
    assert!(!loads(&r.sim));
}

#[test]
fn a_group_at_no_place_is_refused_at_load() {
    let end = nodes(&Region::new(&[]).sim).count() as i32;
    for place in [-1, end] {
        is_refused(|_, groups| groups.node[0] = place);
    }
}

#[test]
fn a_guild_in_a_city_is_refused_at_load() {
    is_refused(|r, groups| groups.node[r.craft as usize] = r.cities[0]);
}

#[test]
fn a_guild_of_no_trade_is_refused_at_load() {
    is_refused(|r, groups| groups.category[r.craft as usize] = MERCHANT_TRADE - 1);
}

#[test]
fn a_second_guild_of_a_region_and_trade_is_refused_at_load() {
    is_refused(|r, groups| {
        let trade = groups.category[r.craft as usize];
        groups.add(KIND_GUILD, r.region, trade, 0, false);
    });
    is_refused(|r, groups| {
        groups.add(KIND_GUILD, r.region, -1, 0, false);
    });
}

#[test]
fn a_second_membership_of_a_guild_is_refused_at_load() {
    let mut r = Region::new(&[]);
    r.pay_fee(r.merchants);
    assert!(loads(&r.sim));
    let world = &mut r.sim.context_mut().world;
    let paid = world.get_mut::<GuildMembershipTable>();
    let (guild, until) = (paid.guild[0], paid.expires_turn[0]);
    paid.guild.push(guild);
    paid.expires_turn.push(until);
    assert!(!loads(&r.sim));
}
