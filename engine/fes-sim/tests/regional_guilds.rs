//! Guilds belong to a region: a craft guild for each trade worked there and one merchant guild
//! (regional guilds design 8.1, 8.2).
use crate::common::metals::set_turn;
use crate::common::{build_sample, sample_config};
use crate::consignment_bills::{scene_with, Scene};
use fes_core::{Fx, WorldLevel};
use fes_data::database::GameDatabase;
use fes_sim::agents::credit::issue_bill;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::development::SubsidyPolicy;
use fes_sim::agents::facilities::{NewFacility, MODE_AUTOMATED, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::groups::{
    KIND_COMPANY, KIND_GUILD, KIND_PRIVATE_ENTERPRISE, KIND_STATE_ENTERPRISE,
};
use fes_sim::agents::merchant_membership::MerchantMembershipSystem;
use fes_sim::agents::places::allowed;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::private_banks::postal::has_post_office;
use fes_sim::agents::regional_guilds::{
    guild_region, member_of, trade_of, GuildIndex, MERCHANT_TRADE,
};
use fes_sim::agents::subsidies::SubsidySystem;
use fes_sim::agents::trip_insurance::{trip_insurer, InsuredTrip};
use fes_sim::agents::{
    AgentTable, BankState, BillRoom, DevelopmentState, FacilityTable, GroupTable,
    GuildMembershipTable, PurseState,
};
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore};
use fes_sim::stats::disclosure::can_see_group;
use fes_sim::stats::{Account, Accrual, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::views::settlement;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;
use std::collections::{BTreeMap, BTreeSet};

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get::<NodeTable>()
}

fn groups(sim: &mut Simulation) -> &mut GroupTable {
    sim.context_mut().world.get_mut::<GroupTable>()
}

fn index(sim: &Simulation) -> GuildIndex {
    GuildIndex::of(sim.world().get::<GroupTable>())
}

fn at_level(sim: &Simulation, level: WorldLevel) -> Vec<i32> {
    let nodes = nodes(sim);
    let all = 0..nodes.count() as i32;
    all.filter(|&n| nodes.level_of(n) == level).collect()
}

/// The regions with their cities.
fn regions(sim: &Simulation) -> BTreeMap<i32, Vec<i32>> {
    let mut regions = BTreeMap::<i32, Vec<i32>>::new();
    for city in at_level(sim, WorldLevel::City) {
        let region = nodes(sim).ancestor_at(city, WorldLevel::Region);
        regions.entry(region).or_default().push(city);
    }
    regions
}

/// The first type that makes goods of a trade other than `not`.
fn maker(db: &GameDatabase, not: i32) -> usize {
    (0..db.facilities.len())
        .find(|&def| ![MERCHANT_TRADE, not].contains(&trade_of(db, def as i32)))
        .expect("a type")
}

fn a_facility(db: &GameDatabase, node: i32, def: usize) -> NewFacility {
    NewFacility {
        node,
        def_index: def as i32,
        owner: OWNER_NPC,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: 0,
        method: db.facilities[def].method(db.era()).era,
        method_turn: -1,
    }
}

/// The data of the sample, with 1,000 start coins a guild.
fn round_coins(sim: &Simulation) -> GameDatabase {
    let mut db = (*sim.context().services.database).clone();
    db.config.group_start_cash[KIND_GUILD as usize] = 1_000;
    db
}

/// The guilds of a world of these facilities: the start coins of each trade by region.
fn founded(
    nodes: &NodeTable,
    db: &GameDatabase,
    makers: &[(i32, usize)],
) -> BTreeMap<i32, BTreeMap<i32, i64>> {
    let mut facilities = FacilityTable::default();
    for &(node, def) in makers {
        facilities.add(a_facility(db, node, def));
    }
    let groups = GroupTable::found(nodes, db, &facilities);
    let mut coins = BTreeMap::<i32, BTreeMap<i32, i64>>::new();
    for g in (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD) {
        let region = coins.entry(groups.node[g]).or_default();
        let twice = region.insert(groups.category[g], groups.cash[g]);
        assert_eq!(twice, None, "one guild a region and trade");
    }
    coins
}

#[test]
fn one_craft_guild_a_region_and_trade_and_one_merchant_guild() {
    let sim = build_sample(&[]);
    let (world, db) = (sim.world(), &sim.context().services.database);
    let facilities = world.get::<FacilityTable>();
    let mut due: BTreeSet<(i32, i32)> = (0..facilities.count())
        .map(|f| {
            let region = nodes(&sim).ancestor_at(facilities.node[f], WorldLevel::Region);
            (region, trade_of(db, facilities.def_index[f]))
        })
        .collect();
    let regions = at_level(&sim, WorldLevel::Region);
    due.extend(regions.iter().map(|&region| (region, MERCHANT_TRADE)));
    let groups = world.get::<GroupTable>();
    let guilds = (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD);
    let mut rows: Vec<_> = guilds
        .map(|g| (groups.node[g], groups.category[g]))
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, due.into_iter().collect::<Vec<_>>());
}

#[test]
fn the_opening_sum_stays() {
    let sim = build_sample(&[]);
    let db = round_coins(&sim);
    let (region, cities) = regions(&sim)
        .into_iter()
        .find(|(_, cities)| cities.len() > 1)
        .unwrap();
    let first = maker(&db, -1);
    let one = trade_of(&db, first as i32);
    let second = maker(&db, one);
    let two = trade_of(&db, second as i32);
    let makers = [(cities[0], first), (cities[0], second), (cities[1], first)];
    let mut coins = founded(nodes(&sim), &db, &makers);
    let due = BTreeMap::from([(MERCHANT_TRADE, 900), (one, 1_400), (two, 700)]);
    assert_eq!(coins.remove(&region), Some(due));
    let empty = BTreeMap::from([(MERCHANT_TRADE, 0)]);
    assert!(coins.values().all(|guilds| *guilds == empty), "{coins:?}");
}

#[test]
fn the_part_of_a_by_product_goes_to_the_merchants_unless_its_trade_has_a_guild() {
    let sim = build_sample(&[]);
    let mut db = round_coins(&sim);
    let city = at_level(&sim, WorldLevel::City)[0];
    let region = guild_region(nodes(&sim), city);
    let mixed = maker(&db, -1);
    let main = trade_of(&db, mixed as i32);
    let own = maker(&db, main);
    let by = trade_of(&db, own as i32);
    let line = db.starting_recipe(own as i32).outputs[0];
    let recipe = db.starting_recipe(mixed as i32).index as usize;
    db.recipes[recipe].outputs.truncate(1);
    db.recipes[recipe].outputs.push(line);
    let coins = founded(nodes(&sim), &db, &[(city, mixed)]);
    let due = BTreeMap::from([(MERCHANT_TRADE, 1_300), (main, 700)]);
    assert_eq!(coins[&region], due);
    let coins = founded(nodes(&sim), &db, &[(city, mixed), (city, own)]);
    let due = BTreeMap::from([(MERCHANT_TRADE, 600), (main, 700), (by, 700)]);
    assert_eq!(coins[&region], due);
}

#[test]
fn a_part_for_the_merchants_over_the_whole_is_refused() {
    let key = "guild.merchant_start_permille";
    for (value, taken) in [(-1, false), (0, true), (1000, true), (1001, false)] {
        let rows = sample_config(&[&format!("{key},{value}")]);
        assert_eq!(GameDatabase::load(&rows).is_ok(), taken, "{value}");
    }
}

#[test]
fn makers_are_members_state_enterprises_are_not() {
    let mut sim = build_sample(&[]);
    let state = groups(&mut sim)
        .kind
        .iter()
        .position(|&k| k == KIND_STATE_ENTERPRISE);
    let state = state.unwrap() as i32;
    sim.context_mut().world.get_mut::<FacilityTable>().group[0] = state;
    let ctx = sim.context();
    let (facilities, groups) = (
        ctx.world.get::<FacilityTable>(),
        ctx.world.get::<GroupTable>(),
    );
    let mut members = 0;
    for f in 0..facilities.count() {
        let guild = member_of(&ctx.world, &ctx.services, f);
        if groups.kind[facilities.group[f] as usize] == KIND_STATE_ENTERPRISE {
            assert_eq!(guild, None, "{f}");
            continue;
        }
        let guild = guild.expect("a guild") as usize;
        assert_eq!(
            groups.node[guild],
            guild_region(nodes(&sim), facilities.node[f])
        );
        let trade = trade_of(&ctx.services.database, facilities.def_index[f]);
        assert_eq!(
            (groups.kind[guild], groups.category[guild]),
            (KIND_GUILD, trade)
        );
        members += 1;
    }
    assert!(members > 0);
}

#[test]
fn the_players_facility_is_a_member_while_the_fee_runs() {
    let mut sim = build_sample(&[]);
    let guild = |sim: &Simulation| member_of(sim.world(), &sim.context().services, 0);
    let groups = groups(&mut sim);
    let house = groups.add(KIND_PRIVATE_ENTERPRISE, groups.node[0], -1, 0, false);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[0] = house;
    let own = guild(&sim).expect("a guild");
    sim.context_mut().world.get_mut::<FacilityTable>().owner[0] = OWNER_PLAYER;
    assert_eq!(guild(&sim), None, "no fee paid");
    let merchants = index(&sim).merchants(sim.world().get::<GroupTable>().node[own as usize]);
    let world = &mut sim.context_mut().world;
    let paid = world.get_mut::<GuildMembershipTable>();
    paid.extend(merchants.unwrap(), 0);
    assert_eq!(guild(&sim), None, "the fee of another guild");
    sim.context_mut()
        .world
        .get_mut::<GuildMembershipTable>()
        .extend(own, 0);
    set_turn(&mut sim, 51);
    assert_eq!(guild(&sim), Some(own));
    set_turn(&mut sim, 52);
    assert_eq!(guild(&sim), None, "the year is over");
}

/// Nation 0 alone has coins to found with, and one subsidy on what `def` makes. Its households lack
/// necessities only at `place`.
fn open_at(sim: &mut Simulation, def: usize, place: i32, turn: i32) {
    set_turn(sim, turn);
    let db = sim.context().services.database.clone();
    let good = db.starting_recipe(def as i32).outputs[0].good.0;
    let world = &mut sim.context_mut().world;
    let policy = SubsidyPolicy {
        nation: 0,
        good,
        end_year: 9_999,
    };
    world.get_mut::<DevelopmentState>().subsidies = vec![policy];
    let reserve = &mut world.get_mut::<BankState>().reserve;
    reserve.fill(0);
    reserve[0] = 100_000_000;
    let towns = world.get::<PurseState>().nation_nodes[0].clone();
    let households = world.get_mut::<HouseholdState>();
    for town in towns {
        households.necessity_wanted[town as usize] = 1000;
        households.necessity_met[town as usize] = if town == place { 0 } else { 1000 };
    }
    let before = world.get::<FacilityTable>().count();
    run_alone(&mut SubsidySystem::default(), sim.context_mut()).unwrap();
    let facilities = sim.world().get::<FacilityTable>();
    assert_eq!(facilities.node[before..], [place]);
}

#[test]
fn a_new_trade_founds_its_guild_once() {
    let mut sim = build_sample(&["state.subsidy_max_per_nation,1"]);
    let db = sim.context().services.database.clone();
    let towns = sim.world().get::<PurseState>().nation_nodes[0].clone();
    let guilds = index(&sim);
    let (region, cities, def) = regions(&sim)
        .into_iter()
        .filter(|(_, cities)| cities.len() > 1 && towns.contains(&cities[0]))
        .find_map(|(region, cities)| {
            let new = |&def: &usize| {
                let kind = &db.facilities[def];
                !kind.state_owned
                    && !db.starting_recipe(def as i32).outputs.is_empty()
                    && guilds.craft(region, trade_of(&db, def as i32)).is_none()
                    && cities.iter().all(|&city| allowed(kind, nodes(&sim), city))
            };
            let def = (0..db.facilities.len()).find(new)?;
            Some((region, cities, def))
        })
        .expect("a trade that a region of two cities lacks");
    let trade = trade_of(&db, def as i32);
    let rows = |sim: &Simulation| {
        let groups = sim.world().get::<GroupTable>();
        let of = |&g: &usize| {
            (groups.kind[g], groups.node[g], groups.category[g]) == (KIND_GUILD, region, trade)
        };
        (0..groups.count()).filter(of).count()
    };
    assert_eq!(rows(&sim), 0);
    open_at(&mut sim, def, cities[0], 52);
    assert_eq!(rows(&sim), 1);
    let guild = index(&sim).craft(region, trade).unwrap();
    let start = db.config.group_start_cash[KIND_GUILD as usize];
    assert_eq!(groups(&mut sim).cash[guild as usize], start);
    open_at(&mut sim, def, cities[1], 104);
    assert_eq!(rows(&sim), 1, "the second city works under the same guild");
}

/// The consignment scene of a borrower whose house is no guild, where banks have no coins: the
/// region of the market and the trade of the pledged good.
fn a_pledge() -> (Scene, i32, i32) {
    let mut s = scene_with(&[], 20);
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let region = guild_region(nodes(&s.sim), s.borrower.node(s.sim.world()));
    let world = &mut s.sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[f as usize] = s.buyer;
    let markets = world.get::<MarketStore>();
    let trade = markets.good_category[markets.cell_good[s.cell] as usize];
    let groups = world.get_mut::<GroupTable>();
    groups.cash.fill(0);
    (s, region, trade)
}

/// The guild of a trade in a region with `coins`.
fn guild_with(sim: &mut Simulation, region: i32, trade: i32, coins: i64) -> i32 {
    let known = match trade {
        MERCHANT_TRADE => index(sim).merchants(region),
        _ => index(sim).craft(region, trade),
    };
    let groups = groups(sim);
    let guild = known.unwrap_or_else(|| groups.add(KIND_GUILD, region, trade, 0, false));
    groups.cash[guild as usize] = coins;
    guild
}

#[test]
fn a_bill_goes_to_the_guild_of_its_trade_and_region() {
    let (mut s, region, trade) = a_pledge();
    let table = nodes(&s.sim);
    let nation = table.parent[region as usize];
    let other = at_level(&s.sim, WorldLevel::Region)
        .into_iter()
        .find(|&r| r != region && table.parent[r as usize] == nation)
        .expect("a second region of the nation");
    let mut lends = |region: i32, trade: i32| {
        let guild = guild_with(&mut s.sim, region, trade, 1_000);
        let lender = Account::Group(guild);
        issue_bill(
            s.sim.context_mut(),
            s.cell,
            s.borrower,
            lender,
            10,
            100,
            true,
        )
        .is_some()
    };
    assert!(!lends(region, MERCHANT_TRADE), "the merchant guild");
    assert!(!lends(region, trade + 1), "another trade");
    assert!(!lends(other, trade), "another region");
    assert!(lends(region, trade));
}

#[test]
fn the_guild_of_the_region_lends_at_the_issuers_door() {
    let (mut s, region, trade) = a_pledge();
    let guild = guild_with(&mut s.sim, region, trade, 98);
    let place = s.borrower.node(s.sim.world());
    assert!(has_post_office(s.sim.world(), place));
    let ctx = s.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .bill_producers = true;
    let week = ctx.turn();
    // What households want to spend sets the room for bills.
    ctx.world.get_mut::<HouseholdCash>().desired.fill(100);
    ctx.world.journal.accrue(Accrual {
        week,
        payer: s.borrower,
        payee: Account::Households(place),
        amount: 100,
        kind: TransferKind::Wage,
    });
    run_alone(&mut CreditSystem::default(), ctx).unwrap();
    let bills = &ctx.world.get::<BillRoom>().secured;
    let bill = bills
        .iter()
        .find(|b| b.borrower == s.borrower)
        .expect("a bill");
    assert_eq!((bill.lender, bill.payable_at), (Account::Group(guild), -1));
}

#[test]
fn merchants_join_the_merchant_guild() {
    let mut sim = build_sample(&["merchants.join_permille,1000"]);
    let nation = at_level(&sim, WorldLevel::Nation)[0];
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    for g in 0..groups.count() {
        if groups.kind[g] == KIND_GUILD && groups.category[g] != MERCHANT_TRADE {
            groups.cash[g] = 1_000_000_000;
        }
    }
    let company = (0..groups.count())
        .rfind(|&g| groups.kind[g] == KIND_COMPANY && groups.node[g] == nation)
        .unwrap();
    groups.cash[company] = 1_000_000_000;
    let kinds = groups.kind.clone();
    let agents = world.get_mut::<AgentTable>();
    agents.association.fill(-1);
    let free = |&a: &usize| {
        let kind = kinds[agents.group[a] as usize];
        agents.owner[a] == OWNER_NPC && matches!(kind, KIND_PRIVATE_ENTERPRISE | KIND_COMPANY)
    };
    let free: Vec<usize> = (0..agents.count()).filter(free).take(2).collect();
    let [settled, lone] = free[..] else {
        panic!("two merchants");
    };
    let home = agents.home[settled];
    agents.home[lone] = nation;
    run_alone(&mut MerchantMembershipSystem::default(), sim.context_mut()).unwrap();
    let region = guild_region(nodes(&sim), home);
    let joined = &sim.world().get::<AgentTable>().association;
    assert_eq!(Some(joined[settled]), index(&sim).merchants(region));
    assert_eq!(joined[lone], company as i32, "no region, no guild");
}

#[test]
fn a_place_outside_every_region_uses_its_nation() {
    let sim = build_sample(&[]);
    let table = nodes(&sim);
    let nation = at_level(&sim, WorldLevel::Nation)[0];
    assert_eq!(guild_region(table, nation), nation);
    for (region, cities) in regions(&sim) {
        assert!(cities
            .iter()
            .all(|&city| guild_region(table, city) == region));
    }
    let db = round_coins(&sim);
    let def = maker(&db, -1);
    let trade = trade_of(&db, def as i32);
    let coins = founded(table, &db, &[(nation, def)]);
    let guilds: Vec<i32> = coins[&nation].keys().copied().collect();
    assert_eq!(guilds, [MERCHANT_TRADE, trade]);
}

/// As a trade made outside the cities brought no start sum before, one at no region brings no guild.
#[test]
fn a_place_on_no_nation_has_no_guild() {
    let sim = build_sample(&[]);
    let table = nodes(&sim);
    let nowhere = (0..table.count() as i32).find(|&node| guild_region(table, node) < 0);
    let nowhere = nowhere.expect("a place on no nation");
    let db = round_coins(&sim);
    let def = maker(&db, -1);
    let with = founded(table, &db, &[(nowhere, def)]);
    assert_eq!(with, founded(table, &db, &[]));
}

#[test]
fn trips_from_every_place_of_a_region_are_insured_by_its_merchant_guild() {
    let sim = build_sample(&[]);
    let (guilds, table) = (index(&sim), nodes(&sim));
    let ctx = sim.context();
    for level in [WorldLevel::City, WorldLevel::Village] {
        for place in at_level(&sim, level) {
            let guild = guilds.merchants(guild_region(table, place)).unwrap();
            let trip = InsuredTrip {
                from: place,
                to: place,
                own: None,
                premium: 100,
            };
            let insurer = trip_insurer(&ctx.world, &ctx.services, &trip).unwrap();
            assert_eq!(insurer.account, Account::Group(guild));
        }
    }
}

#[test]
fn a_settlement_shows_the_guilds_of_its_region() {
    let mut sim = build_sample(&[]);
    let village = at_level(&sim, WorldLevel::Village)[0];
    let region = guild_region(nodes(&sim), village);
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    (player.node, player.travel_destination) = (village, -1);
    let view = settlement(&sim).unwrap();
    let shown: Vec<_> = view
        .places
        .iter()
        .filter(|p| p.key.starts_with("guild:"))
        .collect();
    let groups = sim.world().get::<GroupTable>();
    let due = (0..groups.count())
        .filter(|&g| (groups.kind[g], groups.node[g]) == (KIND_GUILD, region))
        .map(|g| format!("guild:{g}"));
    assert!(shown.len() > 1);
    assert!(shown.iter().map(|p| p.key.clone()).eq(due));
}

#[test]
fn a_visitor_knows_the_guilds_of_the_region_and_no_other() {
    let mut sim = build_sample(&[]);
    let village = at_level(&sim, WorldLevel::Village)[0];
    let region = guild_region(nodes(&sim), village);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().owner.fill(OWNER_NPC);
    let player = world.get_mut::<PlayerState>();
    (player.node, player.travel_destination) = (village, -1);
    let groups = sim.world().get::<GroupTable>();
    for g in (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD) {
        assert_eq!(
            can_see_group(sim.context(), g),
            groups.node[g] == region,
            "{g}"
        );
    }
}
