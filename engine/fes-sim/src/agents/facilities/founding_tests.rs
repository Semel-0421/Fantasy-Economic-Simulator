//! A trade that comes to a region founds its guild there, whoever brings it.
use super::super::OWNER_PLAYER;
use super::*;
use crate::agents::banks::{change_group_claim, claims_fit};
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::{
    GroupTable, KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_GUILD, KIND_STATE_ENTERPRISE,
};
use crate::agents::investment::right_tests::MineSite;
use crate::agents::investment::{found_facility, has_crop, may_stand, Founding};
use crate::agents::land::LandState;
use crate::agents::player::PlayerState;
use crate::agents::plots::plot_for;
use crate::agents::regional_guilds::books::{close_week, dues, GuildBooks};
use crate::agents::regional_guilds::{guild_region, member_of, trade_of, MERCHANT_TRADE};
use crate::agents::research::may_found;
use crate::agents::state_projects::on_land::Opening;
use crate::agents::BankState;
use crate::commands::facility::RepurposeFacility;
use crate::commands::{Command, CommandResult};
use crate::stats::{Account, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{SimClock, Simulation};
use fes_core::{IndustryTier, WorldLevel};
use fes_data::defs::FacilityDef;
use std::sync::Arc;

/// The rows and coins of the guilds of a trade in a region.
fn guilds(sim: &Simulation, region: i32, trade: i32) -> Vec<(i32, i64)> {
    let groups = sim.world().get::<GroupTable>();
    let of = |&g: &usize| {
        (groups.kind[g], groups.node[g], groups.category[g]) == (KIND_GUILD, region, trade)
    };
    let rows = (0..groups.count()).filter(of);
    rows.map(|g| (g as i32, groups.cash[g])).collect()
}

fn guild_of(sim: &Simulation, f: usize) -> Option<i32> {
    member_of(sim.world(), &sim.context().services, f)
}

/// A region with a trade that nobody works there yet, and a workshop of it for two of its cities.
struct NewTrade {
    sim: Simulation,
    region: i32,
    cities: [i32; 2],
    def: i32,
    trade: i32,
}

impl NewTrade {
    fn new() -> Self {
        let sim = crate::stats::journal_tests::fixture();
        let services = &sim.context().services;
        let (nodes, db) = (services.get::<NodeTable>(), &services.database);
        let start = nodes.level_start(WorldLevel::City);
        let cities = || start..start + nodes.level_count(WorldLevel::City);
        let nation = |city| services.get::<NodeBanks>().nation_of(nodes, city);
        let is_new = |def: &&FacilityDef, city: i32| {
            let trade = trade_of(db, def.index);
            def.tier != IndustryTier::Primary
                && !def.state_owned
                && trade != MERCHANT_TRADE
                && may_found(sim.world(), db, def, -1, nation(city))
                && may_stand(def, nodes, city)
                && guilds(&sim, guild_region(nodes, city), trade).is_empty()
        };
        let pairs = cities().flat_map(|a| (a + 1..cities().end).map(move |b| [a, b]));
        let (cities, def) = pairs
            .filter(|&[a, b]| guild_region(nodes, a) == guild_region(nodes, b))
            .find_map(|pair| {
                let mut types = db.facilities.iter();
                let def = types.find(|def| pair.iter().all(|&city| is_new(def, city)))?;
                Some((pair, def.index))
            })
            .expect("a trade that a region of two cities lacks");
        let (region, trade) = (guild_region(nodes, cities[0]), trade_of(db, def));
        Self {
            sim,
            region,
            cities,
            def,
            trade,
        }
    }

    fn rows(&self) -> Vec<(i32, i64)> {
        guilds(&self.sim, self.region, self.trade)
    }

    /// A company with coins enough for any workshop.
    fn investor(&mut self) -> i32 {
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        groups.add(KIND_COMPANY, groups.node[0], -1, 10_000_000, false)
    }

    fn invest(&mut self, city: usize) -> usize {
        let group = self.investor();
        let ctx = self.sim.context_mut();
        let db = Arc::clone(&ctx.services.database);
        let tier = db.facilities[self.def as usize].tier as usize;
        let (node, def) = (self.cities[city], &db.facilities[self.def as usize]);
        let land = ctx.world.get_mut::<LandState>();
        land.plots[node as usize] = land.used[node as usize] + 1;
        let place = (ctx.services.get::<NodeTable>(), &db.config);
        let plot = plot_for(&ctx.world, place, node, Account::Group(group));
        let founding = Founding {
            node,
            group,
            def_index: self.def,
            method: def.method(db.era()),
            equipped: false,
            plot: plot.expect("a plot"),
            cost: db.config.facility_value[tier] + db.config.facility_start_cash[tier],
            opens: ctx.turn() + 1,
        };
        let world = (&mut ctx.world, &mut ctx.events);
        found_facility(world, (&db, &ctx.services), founding).expect("a workshop")
    }

    /// As a house opens a farm (`owner` none) and a state its works, on new land of the first city.
    fn open(&mut self, owner: Option<i32>) -> usize {
        let payer = Account::Group(self.investor());
        let ctx = self.sim.context_mut();
        let db = &ctx.services.database;
        let opening = Opening {
            plot: None,
            node: self.cities[0],
            def: self.def,
            method: db.facilities[self.def as usize].method(db.era()),
            owner,
            payer,
            kind: TransferKind::Seeding,
            first: Default::default(),
        };
        let turn = ctx.turn();
        opening.open((&mut ctx.world, &mut ctx.events), &ctx.services, turn)
    }

    fn reload(&mut self) {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let saved = self.sim.save();
        self.sim = Simulation::load(db, map, &saved).unwrap();
        assert!(self.sim.save() == saved, "the saves differ");
    }
}

#[test]
fn an_investors_workshop_brings_the_guild_of_its_trade() {
    let mut new = NewTrade::new();
    assert_eq!(new.rows(), []);
    let f = new.invest(0);
    let rows = new.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, 0, "it starts without coins");
    assert_eq!(guild_of(&new.sim, f), Some(rows[0].0), "from the same step");
}

#[test]
fn a_second_workshop_founds_no_second_guild() {
    let mut new = NewTrade::new();
    let first = new.invest(0);
    let second = new.invest(1);
    assert_eq!(new.rows().len(), 1);
    assert_eq!(guild_of(&new.sim, second), guild_of(&new.sim, first));
}

#[test]
fn a_houses_farm_brings_its_guild() {
    let mut new = NewTrade::new();
    let f = new.open(None);
    let rows = new.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(guild_of(&new.sim, f), Some(rows[0].0));
}

/// As on the first day: the works are no member, but the guild is there for whoever buys them.
#[test]
fn the_works_of_a_state_bring_a_guild_without_a_member() {
    let mut new = NewTrade::new();
    let groups = new.sim.world().get::<GroupTable>();
    let state = groups.kind.iter().position(|&k| k == KIND_STATE_ENTERPRISE);
    let f = new.open(state.map(|g| g as i32));
    let rows = new.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(guild_of(&new.sim, f), None, "a state enterprise");
    let buyer = new.investor();
    let world = &mut new.sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[f] = buyer;
    assert_eq!(guild_of(&new.sim, f), Some(rows[0].0), "sold");
}

/// The player, in the first city, turns a workshop there into one of the new trade.
fn change_by_command(new: &mut NewTrade) {
    let city = new.cities[0];
    let ctx = new.sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    let world = &mut ctx.world;
    let rows = 0..world.get::<FacilityTable>().count();
    let f = rows.rev().find(|&f| !has_crop(world, f)).unwrap();
    let facilities = world.get_mut::<FacilityTable>();
    facilities.node[f] = city;
    facilities.owner[f] = OWNER_PLAYER;
    facilities.repurposable[f] = 1;
    let player = world.get_mut::<PlayerState>();
    player.node = city;
    player.coins.fill(10_000_000);
    let change = RepurposeFacility {
        facility: f as i32,
        def_key: db.facilities[new.def as usize].key.clone(),
    };
    assert_eq!(change.validate(ctx), CommandResult::Ok);
    change.apply(ctx);
}

#[test]
fn a_players_change_of_use_brings_the_guild_of_the_new_trade() {
    let mut new = NewTrade::new();
    let turn = new.sim.turn();
    change_by_command(&mut new);
    let rows = new.rows();
    assert_eq!((rows.len(), new.sim.turn()), (1, turn), "in the same step");
}

/// The claims at the national bank have a row for each group before anything of the week follows.
#[test]
fn a_save_right_after_the_players_command_loads() {
    let mut new = NewTrade::new();
    let world = &mut new.sim.context_mut().world;
    let bank = world.get_mut::<BankState>();
    bank.reserve[0] -= 5;
    bank.national_custody[0] += 5;
    change_group_claim(world, 0, 0, 5);
    change_by_command(&mut new);
    assert_eq!(new.rows().len(), 1);
    assert!(claims_fit(new.sim.world()));
    new.reload();
}

/// A place on no nation has no region, and a type that makes nothing has no trade.
#[test]
fn without_a_region_or_a_trade_there_is_no_guild() {
    let mut new = NewTrade::new();
    let (city, def) = (new.cities[0], new.def);
    let ctx = new.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let mut places = 0..nodes.count() as i32;
    let nowhere = places.find(|&node| guild_region(nodes, node) < 0);
    let db = Arc::make_mut(&mut ctx.services.database);
    let idle = (0..db.facilities.len() as i32)
        .find(|&other| other != def)
        .unwrap();
    for method in &db.facilities[idle as usize].methods {
        db.recipes[method.recipe].outputs.clear();
    }
    assert_eq!(trade_of(db, idle), MERCHANT_TRADE);
    let before = ctx.world.get::<GroupTable>().count();
    for (node, def) in [(nowhere.expect("a place on no nation"), def), (city, idle)] {
        ctx.world.get_mut::<FacilityTable>().node[0] = node;
        let method = ctx.services.database.facilities[def as usize].methods[0].era;
        change_use(&mut ctx.world, &ctx.services, 0, def, method);
        assert_eq!(
            ctx.world.get::<GroupTable>().count(),
            before,
            "{node} {def}"
        );
    }
}

#[test]
fn an_investors_change_of_use_brings_the_guild_of_the_new_trade() {
    let mut site = MineSite::new();
    let group = site.investor(site.building() + 10 * site.fee());
    let f = site.convertible(group);
    let nodes = site.sim.context().services.get::<NodeTable>();
    let place = (guild_region(nodes, site.node), trade_of(&site.db, site.def));
    // The mines of the first day have brought it: it is taken away.
    for (g, _) in guilds(&site.sim, place.0, place.1) {
        let groups = site.sim.context_mut().world.get_mut::<GroupTable>();
        groups.kind[g as usize] = KIND_CLOSED_COMPANY;
    }
    assert!(site.invest());
    let facilities = site.sim.world().get::<FacilityTable>();
    assert_eq!(facilities.def_index[f], site.def, "it became a mine");
    let rows = guilds(&site.sim, place.0, place.1);
    assert_eq!(rows.len(), 1);
    assert_eq!(guild_of(&site.sim, f), Some(rows[0].0));
}

#[test]
fn a_save_in_between_keeps_the_guild() {
    let mut new = NewTrade::new();
    let first = new.invest(0);
    let before = new.rows();
    new.reload();
    assert_eq!(new.rows(), before);
    let second = new.invest(1);
    assert_eq!(new.rows(), before, "still one");
    let guild = Some(before[0].0);
    assert_eq!([first, second].map(|f| guild_of(&new.sim, f)), [guild; 2]);
}

/// An order of the same step meets an open or a closed guild, and the draw is the one of its row.
#[test]
fn the_new_guild_has_its_type_at_once() {
    let mut new = NewTrade::new();
    new.invest(0);
    let guild = new.rows()[0].0;
    let ctx = new.sim.context();
    let (nodes, groups) = (ctx.services.get::<NodeTable>(), ctx.world.get());
    let mut weekly = Dispositions::default();
    let rules = &ctx.services.database.config.dispositions;
    weekly.fit(ctx.seed(), nodes.count(), groups, rules);
    let style = ctx.world.get::<Dispositions>().style(guild);
    assert!(style.is_some(), "drawn");
    assert_eq!(style, weekly.style(guild));
}

#[test]
fn the_new_guild_takes_dues_from_its_first_year_on() {
    let mut new = NewTrade::new();
    let f = new.invest(0);
    let ctx = new.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 51;
    close_week(ctx);
    assert_eq!(new.rows()[0].1, 0, "nothing sold");
    let sales = 1_000_000;
    let ctx = new.sim.context_mut();
    ctx.world.get_mut::<FacilityTable>().cash[f] = 100_000_000;
    ctx.world.get_mut::<GuildBooks>().sales_year[f] = sales;
    close_week(ctx);
    let permille = ctx.services.database.config.regional.guild_dues_permille;
    let due = dues(sales, permille);
    assert!(due > 0);
    assert_eq!(new.rows()[0].1, due);
}
