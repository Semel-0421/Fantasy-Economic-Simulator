//! A world that holds four eras and starts in the first: what no nation knows does not stand, is
//! not founded and is not asked for, until its door opens (era change U1 to U3, L4, C3, T3).
use crate::common;
use common::eras::{build_in, build_with, fund, know, know_all, know_one, mid, open_rows, shelve};
use common::{assert_conserved, assert_saved_and_loaded, clear_market_cell, sample_config};
use fes_core::{Fx, GoodId, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{MarketProfileRule, RecipeLine};
use fes_data::{EraSpan, MapDef};
use fes_save::RawSection;
use fes_sim::agents::eras::TradeState;
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
use fes_sim::agents::merchant_vehicles::{CART, WAGON};
use fes_sim::agents::orders::{DemandForecast, OrderTable};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::policy_system::POLICY_LICENSED_GOODS;
use fes_sim::agents::production::bankruptcy::FacilityBankrupt;
use fes_sim::agents::requests::RequestBoard;
use fes_sim::agents::research::usable;
use fes_sim::agents::{AgentTable, BankState, GroupTable, PurseState};
use fes_sim::commands::facility::RepurposeFacility;
use fes_sim::commands::licenses::{BuyLicense, Lobby};
use fes_sim::commands::trade::BuyGoods;
use fes_sim::economy::pricing::fresh::FreshGroups;
use fes_sim::economy::MarketStore;
use fes_sim::stats::prices::{price_cells, PriceCellTotals, PricePeriod};
use fes_sim::stats::Account;
use fes_sim::testing::buy_open_lots;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{views, Command, CommandResult, Simulation, SimulationBuilder};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn db(sim: &Simulation) -> Arc<GameDatabase> {
    sim.context().services.database.clone()
}

fn markets(sim: &Simulation) -> &MarketStore {
    sim.world().get::<MarketStore>()
}

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get::<NodeTable>()
}

fn in_trade(sim: &Simulation, good: GoodId) -> bool {
    let state = sim.world().get::<TradeState>();
    let base = state.in_trade[good.base_index() as usize] != 0;
    let graded = markets(sim).good_in_trade[good.0 as usize] != 0;
    assert_eq!(base, graded, "the markets hold what the state says");
    base
}

/// Every market cell of a good of a later era than the first.
fn later_cells(sim: &Simulation) -> Vec<usize> {
    let (db, markets) = (db(sim), markets(sim));
    let later = |&c: &usize| db.goods[markets.cell_good[c] as usize].era > 1;
    (0..markets.cell_count()).filter(later).collect()
}

/// Every facility is of a type of the first era.
fn assert_only_first_types(sim: &Simulation, what: &str) {
    let (db, table) = (db(sim), sim.world().get::<FacilityTable>());
    for &def in &table.def_index {
        let def = &db.facilities[def as usize];
        assert_eq!(def.era, 1, "{what}: a {} stands", def.key);
    }
}

/// The cells of `good` in the markets of `level`, with their market.
fn cells_at(sim: &Simulation, good: GoodId, level: WorldLevel) -> Vec<(usize, usize)> {
    let nodes = nodes(sim);
    (0..nodes.count())
        .filter(|&n| nodes.level_of(n as i32) == level)
        .filter_map(|n| Some((n, markets(sim).try_find_cell(n, good.0)?)))
        .collect()
}

fn nation_of(sim: &Simulation, node: usize) -> i32 {
    let banks = sim.context().services.get::<NodeBanks>();
    banks.nation_of(nodes(sim), node as i32)
}

fn nation_count(sim: &Simulation) -> i32 {
    sim.world().get::<PurseState>().nation_nodes.len() as i32
}

/// The market a cell belongs to.
fn market_of(markets: &MarketStore, cell: usize) -> i32 {
    let starts = &markets.market_cell_start;
    starts.partition_point(|&start| start as usize <= cell) as i32 - 1
}

#[test]
fn nothing_of_a_later_era_stands_at_the_start() {
    // The flat start, the start sized to demand, and that with a history before week 0.
    let sized = &["world.sized_start,1"][..];
    let lived = &["world.sized_start,1", "world.prehistory_weeks,52"][..];
    for lines in [&[][..], sized, lived] {
        let sim = build_with((1, 4), 42, lines);
        let (db, markets) = (db(&sim), markets(&sim));
        assert!(db.goods.iter().any(|g| g.era == 4), "later goods are held");
        assert!(!later_cells(&sim).is_empty(), "and have their cells");
        assert_only_first_types(&sim, &format!("{lines:?}"));
        for c in later_cells(&sim) {
            let held = i64::from(markets.stock[c]) + i64::from(markets.owned_units(c));
            assert_eq!(held, 0, "{lines:?}: {}", markets.cell_good[c]);
        }
    }
}

#[test]
fn a_shut_good_keeps_its_price_and_nobody_asks_for_it() {
    let mut sim = build_in((1, 4), 42);
    let (db, cells) = (db(&sim), later_cells(&sim));
    let special = db.config.specialty_price_multiplier;
    // What a workshop looks for in vain does not pile up until the good comes into trade.
    let in_city =
        |&c: &usize| nodes(&sim).level_of(market_of(markets(&sim), c)) == WorldLevel::City;
    let sought: Vec<usize> = cells.iter().copied().filter(in_city).collect();
    assert!(!sought.is_empty());
    let held = sim.context_mut().world.get_mut::<MarketStore>();
    sought.iter().for_each(|&c| held.input_bid[c] = 50);
    for week in 1..=26 {
        sim.step().unwrap();
        let (markets, world) = (markets(&sim), sim.world());
        for &c in &cells {
            let base = markets.good_base_price[markets.cell_good[c] as usize];
            let anchor = if markets.cell_specialty[c] != 0 {
                special
            } else {
                Fx::ONE
            };
            let price = i64::from(markets.price[c]);
            assert_eq!(price, anchor.mul_int(i64::from(base)), "week {week}");
            let asked = [
                markets.demand[c],
                markets.weekly_demand[c],
                markets.input_bid[c],
            ];
            assert_eq!(asked, [0; 3], "week {week}, cell {c}");
            assert_eq!(world.get::<DemandForecast>().forecast[c], 0, "week {week}");
            let (good, board) = (markets.cell_good[c], world.get::<RequestBoard>());
            let short = board.short_weeks(market_of(markets, c), good);
            assert_eq!(short, 0, "week {week}: a town misses {good}");
        }
        let later = |good: i32| db.goods[good as usize].era > 1;
        let requests = world.get::<RequestBoard>().requests();
        assert!(!requests.iter().any(|r| later(r.good)), "week {week}");
        let orders = &world.get::<OrderTable>().cell;
        let good = |&c: &i32| markets.cell_good[c as usize];
        assert!(!orders.iter().map(good).any(later), "week {week}");
    }
}

#[test]
fn no_investor_state_or_player_founds_an_unknown_type() {
    const PLENTY: i64 = 1_000_000_000;
    let mut sim = build_in((1, 4), 42);
    sim.step().unwrap();
    for g in 0..sim.world().get::<GroupTable>().count() {
        fund(&mut sim, g, PLENTY);
    }
    for nation in 0..nation_count(&sim) as usize {
        let continent = sim.world().get::<PurseState>().continent_of(nation) as usize;
        let world = &mut sim.context_mut().world;
        world.get_mut::<BankState>().reserve[nation] += PLENTY;
        common::credibility::add_supply(world, continent, PLENTY);
    }
    let before = sim.world().get::<FacilityTable>().count();
    for _ in 0..53 {
        sim.step().unwrap();
    }
    let table = sim.world().get::<FacilityTable>();
    assert!(table.count() > before, "somebody founds something");
    assert_only_first_types(&sim, "after a year");

    let f = (0..table.count())
        .find(|&f| table.level[f] > 0 && nodes(&sim).level_of(table.node[f]) == WorldLevel::City)
        .expect("a workshop in a city");
    let node = table.node[f];
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    (table.owner[f], table.repurposable[f]) = (0, 1);
    let continent = nodes(&sim).continent[node as usize] as usize;
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = node;
    player.coins[continent] = PLENTY;
    let paper = RepurposeFacility {
        facility: f as i32,
        def_key: "paper_mill".into(),
    };
    let refused = CommandResult::Error("That use is not known here.".into());
    assert_eq!(paper.validate(sim.context()), refused);
    let nation = nation_of(&sim, node as usize);
    know(&mut sim, nation, 2);
    assert_eq!(paper.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn the_first_unit_on_any_shelf_opens_the_door_for_all() {
    let mut sim = build_in((1, 4), 42);
    sim.step().unwrap();
    let soap = mid(&sim, "soap");
    let cells = cells_at(&sim, soap, WorldLevel::City);
    let here = cells[0].0;
    let continent = |sim: &Simulation, n: usize| nodes(sim).continent[n];
    let there: Vec<_> = cells
        .iter()
        .filter(|&&(n, _)| continent(&sim, n) != continent(&sim, here))
        .copied()
        .collect();
    assert!(!there.is_empty(), "soap is sold on another continent");
    let nation = nation_of(&sim, here);
    know(&mut sim, nation, 2);
    sim.step().unwrap();
    assert!(!in_trade(&sim, soap), "a node alone opens nothing");
    let good = |sim: &Simulation| {
        let goods = views::goods(sim.context());
        (goods[soap.0 as usize].known, goods.last().unwrap().known)
    };
    assert_eq!(good(&sim), (true, false), "it is known before it is sold");

    shelve(&mut sim, here, soap, 1);
    let wanted = |sim: &Simulation| {
        let demand = |&(_, c): &(usize, usize)| i64::from(markets(sim).weekly_demand[c]);
        there.iter().map(demand).sum::<i64>()
    };
    sim.step().unwrap();
    assert!(in_trade(&sim, soap));
    assert_eq!(
        wanted(&sim),
        0,
        "the door opens after the market of the week"
    );
    sim.step().unwrap();
    assert!(wanted(&sim) > 0, "and lets everybody ask the week after");
}

#[test]
fn a_unit_sold_in_the_week_it_came_opens_the_door_too() {
    let mut sim = build_in((1, 4), 42);
    sim.step().unwrap();
    let soap = mid(&sim, "soap");
    let (here, cell) = cells_at(&sim, soap, WorldLevel::City)[0];
    let nation = nation_of(&sim, here);
    know(&mut sim, nation, 2);
    shelve(&mut sim, here, soap, 1);
    let world = &mut sim.context_mut().world;
    let buyer = Account::Households(here as i32);
    assert_eq!(buy_open_lots(world, cell, buyer, None, 1), 1);
    assert_eq!(markets(&sim).shelf_units(cell), 0);
    sim.step().unwrap();
    assert!(in_trade(&sim, soap));
}

#[test]
fn an_unknown_good_on_a_shelf_opens_nothing() {
    let mut sim = build_in((1, 4), 42);
    sim.step().unwrap();
    let soap = mid(&sim, "soap");
    let (here, cell) = cells_at(&sim, soap, WorldLevel::City)[0];
    shelve(&mut sim, here, soap, 1);
    for _ in 0..3 {
        sim.step().unwrap();
        assert!(!in_trade(&sim, soap));
        assert_eq!(markets(&sim).weekly_demand[cell], 0);
    }
}

/// Lays `units` of a good down in a city and sells them in the same week.
fn pass_through(sim: &mut Simulation, (node, cell): (usize, usize), good: GoodId, units: i32) {
    shelve(sim, node, good, units);
    let world = &mut sim.context_mut().world;
    let buyer = Account::Households(node as i32);
    let bought = buy_open_lots(world, cell, buyer, None, units);
    assert_eq!(bought, i64::from(units));
}

#[test]
fn an_unknown_good_that_is_gone_again_opens_nothing_when_it_becomes_known() {
    let mut sim = build_in((1, 4), 42);
    sim.step().unwrap();
    let soap = mid(&sim, "soap");
    let there = cells_at(&sim, soap, WorldLevel::City)[0];
    pass_through(&mut sim, there, soap, 3);
    sim.step().unwrap();
    know_all(&mut sim, 2);
    for week in 0..3 {
        sim.step().unwrap();
        assert!(!in_trade(&sim, soap), "week {week}");
    }
}

#[test]
fn the_first_week_of_trade_counts_nothing_from_before() {
    // What lies in a city when the door opens elsewhere: nothing, or much laid down and sold.
    let first_week = |before: i32| {
        let mut sim = build_in((1, 4), 42);
        sim.step().unwrap();
        let soap = mid(&sim, "soap");
        let cities = cells_at(&sim, soap, WorldLevel::City);
        let (first, other) = (cities[0], cities[1].1);
        let held = sim.context_mut().world.get_mut::<MarketStore>();
        (held.deposited_owned[other], held.sold_owned[other]) = (before, before);
        know_all(&mut sim, 2);
        pass_through(&mut sim, first, soap, 3);
        sim.step().unwrap();
        assert!(in_trade(&sim, soap));
        let held = markets(&sim);
        let of_soap = |&c: &usize| GoodId(held.cell_good[c]).base_index() == soap.base_index();
        for c in (0..held.cell_count()).filter(of_soap) {
            let marks = (held.deposited_owned[c], held.sold_owned[c]);
            assert_eq!(marks, (0, 0), "cell {c}, {before} before");
        }
        sim.step().unwrap();
        let held = markets(&sim);
        (held.price[other], held.weekly_demand[other])
    };
    assert_eq!(first_week(1000), first_week(0));
}

/// The section `key` of the world as it stands.
fn section(sim: &Simulation, key: &str) -> RawSection {
    let mut sections = sim.world().sections().into_iter();
    sections.find(|s| s.key == key).expect("a section")
}

#[test]
fn an_older_section_shuts_the_door_again() {
    let mut sim = build_in((1, 4), 42);
    let soap = mid(&sim, "soap");
    let state = |sim: &Simulation| {
        let held = markets(sim);
        let good = soap.0 as usize;
        (held.good_in_trade[good], held.good_base_demand[good])
    };
    let (before, shut) = (section(&sim, "agents.eras"), state(&sim));
    assert_eq!(shut, (0, 0));
    know_all(&mut sim, 2);
    let city = cells_at(&sim, soap, WorldLevel::City)[0].0;
    shelve(&mut sim, city, soap, 1);
    sim.step().unwrap();
    assert!(in_trade(&sim, soap) && state(&sim).1 > 0);
    sim.context_mut().world.load_section(&before).unwrap();
    assert!(!in_trade(&sim, soap));
    assert_eq!(state(&sim), shut);
}

#[test]
fn a_damaged_section_of_doors_or_nodes_is_refused() {
    let mut sim = build_in((1, 4), 42);
    let [doors, nodes] = ["agents.eras", "agents.research"].map(|key| section(&sim, key));
    let refused = |sim: &mut Simulation, damaged: &RawSection| {
        let result = sim.context_mut().world.load_section(damaged);
        assert!(result.is_err(), "{}: {:?}", damaged.key, damaged.bytes);
    };
    // A column is its length and its items: one byte a door, four a figure or a turn.
    let with_last = |section: &RawSection, item: &[u8]| {
        let mut damaged = section.clone();
        let kept = damaged.bytes.len() - item.len();
        damaged.bytes.truncate(kept);
        damaged.bytes.extend(item);
        damaged
    };
    let mut half_open = doors.clone();
    half_open.bytes[4] = 2;
    refused(&mut sim, &half_open);
    refused(&mut sim, &with_last(&doors, &0i32.to_le_bytes()));
    refused(&mut sim, &with_last(&nodes, &(-2i32).to_le_bytes()));
    for section in [&doors, &nodes] {
        for change in [-1, 1] {
            let mut damaged = section.clone();
            let first = i32::from_le_bytes(damaged.bytes[..4].try_into().unwrap());
            damaged.bytes[..4].copy_from_slice(&(first + change).to_le_bytes());
            refused(&mut sim, &damaged);
        }
        let mut short = section.clone();
        short.bytes.pop();
        refused(&mut sim, &short);
    }
    for section in [&doors, &nodes] {
        sim.context_mut().world.load_section(section).unwrap();
    }
}

/// The world (1, 4) with other data.
fn world_with(change: impl FnOnce(&mut GameDatabase)) -> Simulation {
    let source = sample_config(&[]);
    let mut db = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 4 }).unwrap();
    change(&mut db);
    let map = MapDef::load(&source).unwrap();
    let builder = SimulationBuilder::new(db, map, 42).with_default_modules();
    builder.unwrap().build().unwrap()
}

/// The type `key` appears with its method of era 2.
fn begin_in_era_2(db: &mut GameDatabase, key: &str) {
    let def = db.facilities.iter_mut().find(|d| d.key == key).unwrap();
    def.methods.remove(0);
    def.era = def.methods[0].era;
}

/// The world in which the cartwright is a type of era 2: its first method makes wagons.
fn wagon_world() -> Simulation {
    world_with(|db| begin_in_era_2(db, "cartwright"))
}

/// Turns a workshop at `node` into one of type `key`, so that no table has to learn of a new row.
fn convert(sim: &mut Simulation, node: i32, key: &str) {
    let def = db(sim)
        .facilities
        .iter()
        .find(|d| d.key == key)
        .unwrap()
        .index;
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    let row = (0..table.count()).find(|&f| table.node[f] == node);
    table.def_index[row.expect("a workshop there")] = def;
}

#[test]
fn a_good_made_to_order_opens_with_its_first_workshop() {
    let mut sim = wagon_world();
    let wagon = mid(&sim, "wagon");
    know_all(&mut sim, 2);
    sim.step().unwrap();
    assert!(!in_trade(&sim, wagon), "no workshop makes it yet");
    let node = cells_at(&sim, wagon, WorldLevel::City)[0].0;
    convert(&mut sim, node as i32, "cartwright");
    sim.step().unwrap();
    assert!(in_trade(&sim, wagon));
}

/// Orders of furniture in a quarter; with `later`, furniture is a good of era 2.
fn furniture_orders(later: bool) -> usize {
    let mut sim = world_with(|db| {
        let base = db.try_get_good("furniture", QualityGrade::Mid).unwrap();
        let grades = db.goods.iter_mut();
        let grades = grades.filter(|g| g.id.base_index() == base.base_index());
        if later {
            grades.for_each(|good| good.era = 2);
            begin_in_era_2(db, "joinery");
        }
    });
    let furniture = mid(&sim, "furniture");
    let mut placed = 0;
    for _ in 0..14 {
        sim.step().unwrap();
        let orders = &sim.world().get::<OrderTable>().cell;
        let good = |&&c: &&i32| markets(&sim).cell_good[c as usize] == furniture.0;
        placed = placed.max(orders.iter().filter(good).count());
    }
    assert_eq!(in_trade(&sim, furniture), !later);
    placed
}

#[test]
fn nobody_orders_a_shut_good_made_to_order() {
    assert!(furniture_orders(false) > 0);
    assert_eq!(furniture_orders(true), 0);
}

/// Wagons that rich merchants with a cart order at the first new year.
fn wagon_orders(made: bool) -> usize {
    let mut sim = wagon_world();
    let wagon = mid(&sim, "wagon");
    know_all(&mut sim, 2);
    if made {
        let node = cells_at(&sim, wagon, WorldLevel::City)[0].0;
        convert(&mut sim, node as i32, "cartwright");
    }
    for _ in 0..51 {
        sim.step().unwrap();
    }
    let homes = sim.world().get::<AgentTable>().home.clone();
    for (a, &home) in homes.iter().enumerate() {
        let continent = nodes(&sim).continent[home as usize] as usize;
        let world = &mut sim.context_mut().world;
        let merchants = world.get_mut::<AgentTable>();
        merchants.vehicle[a] = CART;
        merchants.cash[a] += 10_000_000;
        common::credibility::add_supply(world, continent, 10_000_000);
    }
    let mut placed = 0;
    for _ in 0..2 {
        sim.step().unwrap();
        let orders = &sim.world().get::<OrderTable>().cell;
        let good = |&&c: &&i32| markets(&sim).cell_good[c as usize] == wagon.0;
        placed = placed.max(orders.iter().filter(good).count());
    }
    assert_eq!(in_trade(&sim, wagon), made);
    placed
}

#[test]
fn no_merchant_orders_a_vehicle_nobody_makes() {
    assert!(wagon_orders(true) > 0);
    assert_eq!(wagon_orders(false), 0);
}

#[test]
fn merchants_start_on_a_vehicle_the_world_knows() {
    let start = |span| {
        let sim = build_with(span, 42, &["merchants.era_start_vehicle,1"]);
        sim.world().get::<AgentTable>().vehicle.clone()
    };
    let known = start((1, 4));
    assert!(known.contains(&CART) && !known.contains(&WAGON));
    assert_eq!(known, start((1, 1)));
    assert!(start((2, 4)).contains(&WAGON), "era 2 knows the wagon");
}

#[test]
fn the_player_cannot_trade_license_or_lobby_for_a_good_nobody_knows() {
    let mut sim = build_in((1, 4), 42);
    let spirits = mid(&sim, "spirits");
    let table = nodes(&sim);
    let is_seat = |&n: &i32| table.is_seat(n) && table.level_of(n) == WorldLevel::City;
    let home = (0..table.count() as i32)
        .find(is_seat)
        .expect("a core town");
    let continent = table.continent[home as usize] as usize;
    let nation = table.ancestor_at(home, WorldLevel::Nation);
    let world = &mut sim.context_mut().world;
    let player = world.get_mut::<PlayerState>();
    player.node = home;
    player.coins[continent] += 1_000_000;
    common::credibility::add_supply(world, continent, 1_000_000);
    common::banks::found_player_company(&mut sim);
    let licence = BuyLicense { good: spirits.0 };
    let lobby = Lobby {
        nation,
        policy: POLICY_LICENSED_GOODS,
        direction: 1,
        amount: 100,
        base_good: spirits.base_index(),
    };
    let order = BuyGoods {
        good: spirits.0,
        quantity: 1,
        pay_from_deposit: false,
    };
    let answers = |sim: &Simulation| {
        let ctx = sim.context();
        let known = views::goods(ctx)[spirits.0 as usize].known;
        let order = order.validate(ctx).reject().expect("none on the shelf");
        assert_eq!(order.text == "Unknown good.", !known);
        [licence.validate(ctx), lobby.validate(ctx)]
    };
    let unknown = CommandResult::Error("Unknown good.".into());
    assert_eq!(answers(&sim), [unknown.clone(), unknown]);
    know_all(&mut sim, 2);
    assert_eq!(answers(&sim), [CommandResult::Ok, CommandResult::Ok]);
}

/// No market carries the goods of `category` by its level.
fn drop_category(db: &mut GameDatabase, category: i32) {
    let others = (0..db.categories.len() as i32).filter(|&other| other != category);
    let named = |rule: MarketProfileRule| -> Vec<MarketProfileRule> {
        let with = |category_index| MarketProfileRule {
            category_index,
            ..rule
        };
        match rule.category_index {
            -1 => others.clone().map(with).collect(),
            _ => vec![rule],
        }
    };
    let rules = std::mem::take(&mut db.market_profiles);
    let kept = rules.into_iter().flat_map(named);
    db.market_profiles = kept.filter(|r| r.category_index != category).collect();
}

#[test]
fn a_market_has_room_for_what_later_methods_of_its_villages_yield() {
    // No market carries tools by its level, and the farms of era 2 yield one.
    let sim = world_with(|db| {
        let good = db.try_get_good("rune_frame", QualityGrade::Mid).unwrap();
        let tools = db.good(good).category_index;
        drop_category(db, tools);
        let farm = db.facilities.iter().find(|d| d.key == "grain_farm");
        let recipe = farm.unwrap().methods[1].recipe;
        let line = RecipeLine { good, quantity: 1 };
        db.recipes[recipe].outputs.push(line);
    });
    let tool = |key| mid(&sim, key).0;
    let held = &markets(&sim).cell_good;
    assert!(held.contains(&tool("rune_frame")));
    assert!(!held.contains(&tool("rune_lathe")));
}

#[test]
fn a_workshop_plans_for_nobody_while_its_good_is_shut() {
    let mut sim = build_in((1, 4), 42);
    // The first output of the recipe, whose cell holds the plan.
    let canned = db(&sim).try_get_good("canned_food", QualityGrade::Low);
    let canned = canned.unwrap();
    let (node, cell) = cells_at(&sim, canned, WorldLevel::City)[0];
    sim.step().unwrap();
    convert(&mut sim, node as i32, "cannery");
    for _ in 0..13 {
        sim.step().unwrap();
    }
    assert!(!in_trade(&sim, canned));
    let least = db(&sim).config.forecast_min_plan.raw();
    let plan = |sim: &Simulation| sim.world().get::<DemandForecast>().plan[cell];
    assert_eq!(plan(&sim), least);
    know_all(&mut sim, 3);
    shelve(&mut sim, node, canned, 1);
    for _ in 0..13 {
        sim.step().unwrap();
    }
    assert!(in_trade(&sim, canned));
    assert!(plan(&sim) > least, "now it plans for the households");
}

#[test]
fn a_known_good_nobody_makes_stays_at_its_usual_price() {
    let mut sim = build_in((1, 4), 42);
    know_all(&mut sim, 4);
    let special = db(&sim).config.specialty_price_multiplier;
    for week in 1..=52 {
        sim.step().unwrap();
        let markets = markets(&sim);
        for c in later_cells(&sim) {
            let good = markets.cell_good[c] as usize;
            if markets.good_in_trade[good] != 0 {
                continue;
            }
            let anchor = [Fx::ONE, special][usize::from(markets.cell_specialty[c] != 0)];
            let usual = anchor.mul_int(i64::from(markets.good_base_price[good]));
            assert_eq!(i64::from(markets.price[c]), usual, "week {week}, {good}");
            assert_eq!(markets.weekly_demand[c], 0, "week {week}, {good}");
        }
    }
    for key in ["soap", "paper", "aether_fuel"] {
        assert!(!in_trade(&sim, mid(&sim, key)), "nobody makes {key}");
    }
}

/// The city with the most room and one rich family, in a world whose shelves are empty but for
/// what a paper mill takes, there.
fn town_ready_for_paper(sim: &mut Simulation) -> i32 {
    let groups = sim.world().get::<GroupTable>();
    let is_family = |&g: &usize| {
        groups.kind[g] == KIND_PRIVATE_ENTERPRISE
            && groups.is_player[g] == 0
            && nodes(sim).level_of(groups.node[g]) == WorldLevel::City
    };
    let workshops = &sim.world().get::<FacilityTable>().node;
    let crowd = |&g: &usize| workshops.iter().filter(|&&n| n == groups.node[g]).count();
    let families = (0..groups.count()).filter(is_family);
    let family = families.min_by_key(crowd).expect("a family");
    let node = groups.node[family];
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    (0..markets.cell_count()).for_each(|cell| clear_market_cell(markets, cell));
    for (key, units) in [("fibre", 3_000), ("timber", 1_500)] {
        let good = mid(sim, key);
        shelve(sim, node as usize, good, units);
    }
    fund(sim, family, 100_000_000);
    family as i32
}

#[test]
fn a_first_paper_mill_is_founded_by_an_ordinary_investor() {
    // The first projects of the year go to workshops taken over at auction, and none can grow.
    let lines = ["investment.projects_per_node,4", "facility.max_level,1"];
    let mut sim = build_with((1, 4), 42, &lines);
    know_all(&mut sim, 2);
    for _ in 0..52 {
        sim.step().unwrap();
    }
    let family = town_ready_for_paper(&mut sim);
    let (paper, before) = (
        mid(&sim, "paper"),
        sim.world().get::<FacilityTable>().count(),
    );
    assert!(open_rows(&sim, "paper_mill").is_empty());
    sim.step().unwrap();
    let mills = open_rows(&sim, "paper_mill");
    let owners = &sim.world().get::<FacilityTable>().group;
    assert!(mills.iter().any(|&f| f >= before && owners[f] == family));
    assert!(!in_trade(&sim, paper), "it has made none yet");
    sim.step().unwrap();
    assert!(in_trade(&sim, paper), "the week after its first batch");
}

/// What the households of each village and city ask of the fresh good, by the node's key.
fn fresh_wishes(sim: &Simulation) -> BTreeMap<String, (i64, i64)> {
    let (groups, fresh) = (sim.world().get::<FreshGroups>(), mid(sim, "produce"));
    let cells = [WorldLevel::City, WorldLevel::Village].map(|l| cells_at(sim, fresh, l));
    let wish = |(n, c): (usize, usize)| {
        let part = groups.portion(c).expect("a cell of a food group");
        let key = nodes(sim).key_of(n as i32).to_string();
        (key, (part.necessity, part.luxury))
    };
    cells.into_iter().flatten().map(wish).collect()
}

#[test]
fn canned_food_does_not_weigh_on_fresh_greens_before_it_exists() {
    let one = {
        let mut sim = build_in((1, 1), 42);
        sim.step().unwrap();
        fresh_wishes(&sim)
    };
    let mut sim = build_in((1, 4), 42);
    let canned = mid(&sim, "canned_food");
    // Even a find nobody can make yet, cheap and on every shelf, is no part of the meal.
    for level in [WorldLevel::City, WorldLevel::Village] {
        for (n, c) in cells_at(&sim, canned, level) {
            shelve(&mut sim, n, canned, 1_000);
            sim.context_mut().world.get_mut::<MarketStore>().price[c] = 1;
        }
    }
    sim.step().unwrap();
    let four = fresh_wishes(&sim);
    assert!(one.values().any(|&(necessity, _)| necessity > 0));
    assert_eq!(one, four);
}

/// A year in which each of `cells` was quoted every week and asked for one unit, and the others
/// never.
fn year_of(year: i32, quote: i64, cells: &[bool]) -> PricePeriod {
    let cell = |&open: &bool| {
        if !open {
            return PriceCellTotals::default();
        }
        PriceCellTotals {
            quote_sum: quote * 52,
            reference_quote_sum_q16: i128::from(quote * 52) << 16,
            quoted_weeks: 52,
            settled_demand: 1,
            ..Default::default()
        }
    };
    PricePeriod {
        year,
        weeks: 52,
        cells: cells.iter().map(cell).collect(),
        ..Default::default()
    }
}

#[test]
fn the_price_index_lives_with_shut_goods() {
    let mut sim = build_in((1, 4), 42);
    let (goods, held) = (db(&sim), markets(&sim));
    let first: Vec<bool> = price_cells(held)
        .map(|(_, c)| goods.goods[held.cell_good[c] as usize].era == 1)
        .collect();
    assert!(first.contains(&false), "shut goods have their place");
    know_all(&mut sim, 2);
    let soap = mid(&sim, "soap");
    let here = cells_at(&sim, soap, WorldLevel::City)[0].0;
    shelve(&mut sim, here, soap, 1);
    sim.step().unwrap();
    assert!(in_trade(&sim, soap));
    assert_eq!(price_cells(markets(&sim)).count(), first.len());
    // In year 3 soap has quotes, in the base year it had none.
    let all = vec![true; first.len()];
    let years = [year_of(2, 100, &first), year_of(3, 150, &all)];
    let index = fes_sim::testing::eras::price_index(&mut sim, years);
    assert_eq!(index, Some(15_000));
}

#[test]
fn a_node_opens_its_trade_in_its_nation_only() {
    let mut sim = build_in((1, 4), 42);
    let db = db(&sim);
    know_one(&mut sim, 0, "food", 2);
    let eras = |nation: i32, key: &str| {
        let def = db.facilities.iter().find(|d| d.key == key).unwrap();
        let open = usable(sim.world(), &db, def, -1, nation);
        open.iter().map(|(m, _)| m.era).collect::<Vec<_>>()
    };
    assert_eq!(eras(0, "bakery"), [1, 2]);
    assert_eq!(eras(0, "toolsmith"), [1]);
    assert_eq!(eras(1, "bakery"), [1]);
    assert!(
        eras(0, "cannery").is_empty(),
        "its first method is of era 3"
    );
    assert_eq!(eras(-1, "bakery"), [1], "not every nation knows it");
}

#[test]
fn doors_and_nodes_come_back_from_a_save() {
    let mut sim = build_in((1, 4), 42);
    know(&mut sim, 1, 2);
    let soap = mid(&sim, "soap");
    let here = cells_at(&sim, soap, WorldLevel::City)[0].0;
    shelve(&mut sim, here, soap, 1);
    sim.step().unwrap();
    assert!(in_trade(&sim, soap), "the door opens this week");
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Simulation::load(db, map, &sim.save()).unwrap();
    assert!(in_trade(&loaded, soap));
    assert_eq!(markets(&loaded), markets(&sim));
    for _ in 0..2 {
        sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(sim.world_hash(), loaded.world_hash());
    }
}

/// How many facilities go bankrupt in the first thirteen weeks; every week keeps its coins.
fn failures(last: u8) -> usize {
    let mut sim = build_in((1, last), 42);
    let seen = Arc::new(Mutex::new(0));
    let into = Arc::clone(&seen);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |_, _| {
            *into.lock().unwrap() += 1;
            Ok(())
        });
    for week in 1..=13 {
        sim.step().unwrap();
        assert_conserved(&sim, &format!("eras 1 to {last}, week {week}"));
    }
    let failed = *seen.lock().unwrap();
    failed
}

#[test]
fn four_eras_start_as_soundly_as_one() {
    let (one, four) = (failures(1), failures(4));
    assert!(one.abs_diff(four) <= 2, "{one} against {four}");
}
