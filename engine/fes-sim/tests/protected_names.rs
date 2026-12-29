//! Names of the goods of a region (regional guilds design 8.4: PN1 to PN3, PN6).
use crate::common::eras::mid;
use crate::common::land::{node, MIDDLE, VILLAGE, WEST};
use crate::common::place::Place;
use crate::common::{build_sample, coin_gap, market_seller, open_guilds};
use crate::walk::{traveller, Traveller};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::money_ledger::state_account;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::books::GuildBooks;
use fes_sim::agents::regional_guilds::names::{may_be_named, seals, Name};
use fes_sim::agents::regional_guilds::types::CLOSED;
use fes_sim::agents::regional_guilds::{guild_region, member_of};
use fes_sim::agents::requests::{
    least::open_entry, player::PLAYER_GROUP, NewRequest, Poster, RequestBoard,
};
use fes_sim::agents::{FacilityTable, GroupTable, ProductionSystem};
use fes_sim::commands::travel::{try_quote, Travel};
use fes_sim::commands::Command;
use fes_sim::economy::markets::LotMark;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::names::{self, Units};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeSpecialties, NodeTable};
use fes_sim::{CommandResult, PlayerCommand, Simulation, WorldState};
use std::collections::BTreeMap;

const YEAR: i32 = 52;

fn world(sim: &mut Simulation) -> &mut WorldState {
    &mut sim.context_mut().world
}

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get()
}

fn graded(sim: &Simulation, key: &str, grade: QualityGrade) -> GoodId {
    GoodId::from(mid(sim, key).base_index(), grade)
}

fn region_of(sim: &Simulation, place: &str) -> i32 {
    guild_region(nodes(sim), node(sim, place))
}

fn craft_guild(sim: &Simulation, region: i32) -> i32 {
    let groups = sim.world().get::<GroupTable>();
    let of_region = |&g: &usize| groups.is_craft_guild(g) && groups.node[g] == region;
    (0..groups.count()).find(of_region).expect("a guild") as i32
}

/// These base goods and no others grow in the region.
fn grow(sim: &mut Simulation, region: i32, keys: &[&str]) {
    let goods: Vec<i32> = keys.iter().map(|key| mid(sim, key).base_index()).collect();
    let all = 0..nodes(sim).count() as i32;
    let places: Vec<i32> = all
        .filter(|&n| guild_region(nodes(sim), n) == region)
        .collect();
    let grown = sim.context_mut().services.get_mut::<NodeSpecialties>();
    for &place in &places {
        grown.count[place as usize] = 0;
    }
    grown.start[places[0] as usize] = grown.base_good.len() as i32;
    grown.count[places[0] as usize] = goods.len() as i32;
    grown.base_good.extend(goods);
}

const RAW: [&str; 11] = [
    "grain",
    "timber",
    "ore",
    "livestock",
    "salt",
    "fibre",
    "clay",
    "stone",
    "luneth",
    "argen",
    "saffra",
];

#[test]
fn only_luxuries_of_the_region_may_be_named() {
    let mut sim = build_sample(&[]);
    let region = region_of(&sim, "aur_n1_r1_c1");
    grow(&mut sim, region, &RAW);
    let named = |sim: &Simulation, key: &str| {
        let ctx = sim.context();
        may_be_named(
            &ctx.world,
            &ctx.services,
            region,
            mid(sim, key).base_index(),
        )
    };
    for key in ["ale", "furniture", "luneth_silk", "saffra"] {
        assert!(named(&sim, key), "{key}");
    }
    for key in ["bread", "brick", "malt", "argen", "argen_plate"] {
        assert!(!named(&sim, key), "{key}");
    }
    // The barrels of the ale, the boards of the furniture and the charcoal of the silk are timber.
    for (missing, still) in [
        ("timber", [false, false, false]),
        ("luneth", [true, true, false]),
    ] {
        let rest: Vec<&str> = RAW.into_iter().filter(|&key| key != missing).collect();
        grow(&mut sim, region, &rest);
        let left = ["ale", "furniture", "luneth_silk"].map(|key| named(&sim, key));
        assert_eq!(left, still, "without {missing}");
    }
}

#[test]
fn a_quarter_of_foreign_malt_costs_a_quarter_of_the_seals() {
    assert_eq!(seals(100, &[(75, 100), (4, 4)]), 75);
    assert_eq!(seals(100, &[(75, 100), (0, 4)]), 0);
    assert_eq!(seals(100, &[]), 100, "a raw specialty");
    assert_eq!(seals(10, &[(2, 3)]), 6, "rounded down");
    assert_eq!(seals(100, &[(0, 0)]), 100, "nothing used, nothing foreign");
}

/// A brewery of an open guild that holds the name of its ale, with a malthouse and a cooperage
/// that sell to it. All three stand still.
struct Brewery {
    place: Place,
    guild: i32,
    name: u16,
}

impl Brewery {
    fn new() -> Self {
        let mut place = Place::new(&["brewery", "malthouse", "cooperage"]);
        open_guilds(&mut place.sim);
        let brewery = place.rows[0];
        place.table_mut().efficiency[brewery] = 10 * Fx::ONE_RAW;
        let ctx = place.sim.context();
        let guild = member_of(&ctx.world, &ctx.services, brewery).expect("a brewers' guild");
        let region = ctx.world.get::<GroupTable>().node[guild as usize];
        let ale = mid(&place.sim, "ale").base_index();
        let name = names::grant(world(&mut place.sim), (region, guild), ale);
        Self { place, guild, name }
    }

    fn row(&self) -> usize {
        self.place.rows[0]
    }

    fn malthouse(&self) -> Account {
        Account::Facility(self.place.rows[1] as i32)
    }

    fn dealer(&mut self) -> Account {
        let node = self.place.table().node[self.row()] as usize;
        market_seller(&mut self.place.sim, node)
    }

    /// Offers units of an input at the brewery's market, in the best grade: a lower one would lower
    /// the ale.
    fn offer(&mut self, key: &str, seller: Account, units: i32) {
        let good = graded(&self.place.sim, key, QualityGrade::Best).0;
        let sources = self.place.sources(key);
        let (_, cell, _) = *sources.iter().find(|s| s.0 == good).expect("a market");
        let world = world(&mut self.place.sim);
        world.get_mut::<MarketStore>().price[cell] = 10;
        names::shelve(world, cell, seller, (units, None), 10);
    }

    fn offer_barrels(&mut self) {
        self.offer("barrels", Account::Facility(self.place.rows[2] as i32), 10);
    }

    /// Runs a week of the workshops: of each grade of the ale the units without and with a seal.
    fn brew(&mut self) -> [(i32, i32); 4] {
        self.place.settle();
        run_alone(&mut ProductionSystem, self.place.sim.context_mut()).unwrap();
        let mark = LotMark {
            name: self.name,
            maker: self.row() as i32,
        };
        let own = Account::Facility(self.row() as i32);
        let grades = [
            QualityGrade::Low,
            QualityGrade::Mid,
            QualityGrade::High,
            QualityGrade::Best,
        ];
        grades
            .map(|grade| {
                let good = graded(&self.place.sim, "ale", grade).0;
                let markets = self.place.markets();
                let lots = markets
                    .titled_lots()
                    .filter(|(cell, lot)| markets.cell_good[*cell] == good && lot.owner == own);
                let (sealed, plain): (Vec<_>, Vec<_>) =
                    lots.map(|(_, lot)| lot).partition(|lot| lot.mark.is_some());
                assert!(sealed.iter().all(|lot| lot.mark == Some(mark)));
                [plain, sealed].map(|lots| lots.iter().map(|lot| lot.units).sum())
            })
            .map(|[plain, sealed]| (plain, sealed))
    }
}

#[test]
fn only_good_enough_units_are_sealed() {
    for style in [None, Some(CLOSED)] {
        let mut brewery = Brewery::new();
        if let Some(style) = style {
            let types = world(&mut brewery.place.sim).get_mut::<Dispositions>();
            types.set_style(brewery.guild, style);
        }
        brewery.offer("malt", brewery.malthouse(), 300);
        brewery.offer_barrels();
        let [low, middle, high, best] = brewery.brew();
        assert!(low.0 > 0 && middle.0 > 0);
        assert_eq!((low.1, middle.1), (0, 0));
        assert_eq!((high.0 + high.1, best.0 + best.1), (30, 10));
        let is_open = style.is_none();
        assert_eq!(high.1, if is_open { 30 } else { 0 });
        assert_eq!(best.1, 10);
        let books = brewery.place.sim.world().get::<GuildBooks>();
        let ale = mid(&brewery.place.sim, "ale").base_index();
        assert_eq!(books.made_now[&(brewery.guild, ale)], 40);
    }
}

#[test]
fn a_dealer_proves_no_origin() {
    let mut brewery = Brewery::new();
    let dealer = brewery.dealer();
    brewery.offer("malt", dealer, 300);
    brewery.offer_barrels();
    assert_eq!(brewery.brew()[2..], [(30, 0), (10, 0)], "a dealer's malt");

    let mut brewery = Brewery::new();
    let malthouse = brewery.place.rows[1];
    let foreign = node(&brewery.place.sim, "aur_n1_r2_c1");
    brewery.offer("malt", brewery.malthouse(), 300);
    brewery.offer_barrels();
    brewery.place.table_mut().node[malthouse] = foreign;
    assert_eq!(
        brewery.brew()[2..],
        [(30, 0), (10, 0)],
        "a malthouse of elsewhere"
    );
}

#[test]
fn stored_malt_keeps_its_origin() {
    let mut brewery = Brewery::new();
    let f = brewery.row();
    let malt = graded(&brewery.place.sim, "malt", QualityGrade::Best).0;
    brewery.offer_barrels();
    let world = world(&mut brewery.place.sim);
    for lot in [(225, true), (75, false)] {
        names::store(world, f, malt, lot);
    }
    assert_eq!(brewery.brew()[2..], [(8, 22), (3, 7)]);
}

/// A region with a guild, four luxuries that grow there, and a place to sell them to.
struct Region {
    sim: Simulation,
    id: i32,
    guild: i32,
    goods: [GoodId; 3],
}

impl Region {
    fn new(lines: &[&str]) -> Self {
        let mut sim = build_sample(lines);
        let id = region_of(&sim, "aur_n1_r1_c1");
        let keys = ["saffra", "mirel", "luneth"];
        grow(&mut sim, id, &keys);
        let goods = keys.map(|key| graded(&sim, key, QualityGrade::High));
        assert!(goods.is_sorted());
        let guild = craft_guild(&sim, id);
        Self {
            sim,
            id,
            guild,
            goods,
        }
    }

    /// A year in which the guild made 1,000 units of the good, and `units` went abroad.
    fn export(&mut self, year: i32, good: GoodId, units: i64) {
        let way = (
            node(&self.sim, "aur_n1_r1_c1"),
            node(&self.sim, "aur_n1_r2_c1"),
        );
        let world = world(&mut self.sim);
        let made = &mut world.get_mut::<GuildBooks>().made;
        made.insert((self.guild, good.base_index()), 1_000);
        names::deliver(world, (year - 1) * YEAR + 20, way, (good, units));
    }

    /// The review at the end of a year.
    fn review(&mut self, year: i32) -> Vec<Name> {
        let ctx = self.sim.context_mut();
        ctx.clock_mut().turn = year * YEAR;
        names::review(ctx);
        ctx.world.get::<GuildBooks>().names.clone()
    }

    fn held(&mut self, year: i32) -> Vec<i32> {
        let names = self.review(year).into_iter();
        names.filter(Name::is_held).map(|name| name.good).collect()
    }
}

#[test]
fn a_guild_earns_a_name_by_its_exports() {
    let mut region = Region::new(&[]);
    let good = region.goods[0];
    region.export(1, good, 199);
    region.export(1, GoodId(good.0 - 1), 1_000);
    assert_eq!(region.review(1), [], "199 of 1,000, and more in mid grade");
    region.export(2, good, 200);
    let name = Name {
        region: region.id,
        good: good.base_index(),
        guild: region.guild,
        since: 2 * YEAR,
        weak_years: 0,
        lost: -1,
    };
    assert_eq!(region.review(2), [name]);

    // What stays in the region is no export.
    let mut region = Region::new(&[]);
    region.export(1, good, 199);
    let way = (
        node(&region.sim, "aur_n1_r1_c1"),
        node(&region.sim, "aur_n1_r1_c2"),
    );
    names::deliver(world(&mut region.sim), 20, way, (good, 1_000));
    assert_eq!(region.review(1), []);
}

#[test]
fn two_names_a_region_the_larger_exports_first() {
    let mut region = Region::new(&[]);
    let [first, second, third] = region.goods;
    for (good, units) in [(first, 300), (second, 500), (third, 400)] {
        region.export(1, good, units);
    }
    assert_eq!(region.held(1), [second.base_index(), third.base_index()]);

    let mut region = Region::new(&[]);
    for good in region.goods {
        region.export(1, good, 300);
    }
    assert_eq!(region.held(1), [first.base_index(), second.base_index()]);
}

#[test]
fn the_fee_goes_to_the_treasury_and_a_poor_guild_waits() {
    let mut region = Region::new(&["name.charter_fee,500"]);
    let (good, guild) = (region.goods[0], region.guild as usize);
    let banks = region.sim.context().services.get::<NodeBanks>();
    let treasury = state_account(nodes(&region.sim), banks, region.id);
    let coins = |region: &Region| {
        let all: BTreeMap<_, _> = Account::balances(region.sim.world()).collect();
        (all[&Account::Group(guild as i32)], all[&treasury])
    };
    world(&mut region.sim).get_mut::<GroupTable>().cash[guild] = 499;
    let before = coins(&region);
    region.export(1, good, 500);
    assert!(region.held(1).is_empty());
    assert_eq!(coins(&region), before);
    world(&mut region.sim).get_mut::<GroupTable>().cash[guild] = 600;
    region.export(2, good, 500);
    assert_eq!(region.held(2), [good.base_index()]);
    assert_eq!(coins(&region), (100, before.1 + 500));
}

#[test]
fn two_weak_years_end_it_one_does_not() {
    let mut region = Region::new(&[]);
    let good = region.goods[0];
    names::grant(
        world(&mut region.sim),
        (region.id, region.guild),
        good.base_index(),
    );
    let mut weak = Vec::new();
    for (year, units) in [(1, 99), (2, 100), (3, 99), (4, 99)] {
        region.export(year, good, units);
        weak.push(region.review(year)[0].weak_years);
    }
    assert_eq!(weak, [1, 0, 1, 2]);
    region.export(5, good, 1_000);
    let names = region.review(5);
    assert_eq!((names[0].lost, names[0].is_held()), (4 * YEAR, false));
    assert_eq!(
        (names[1].since, names[1].is_held()),
        (5 * YEAR, true),
        "a new one"
    );
}

/// The player in West City with goods sealed by a workshop there.
struct Trader {
    walk: Traveller,
    good: i32,
    mark: LotMark,
    guild: i32,
}

impl Trader {
    fn new() -> Self {
        let mut walk = traveller(&[]);
        let good = walk.traded_good(false);
        let sim = &walk.sim;
        let region = region_of(sim, WEST);
        let table = sim.world().get::<FacilityTable>();
        let in_region = |&f: &usize| guild_region(nodes(sim), table.node[f]) == region;
        let maker = (0..table.count())
            .filter(|&f| table.level[f] > 0)
            .find(in_region)
            .expect("a workshop") as i32;
        let guild = craft_guild(sim, region);
        let base = GoodId(good).base_index();
        let name = names::grant(world(&mut walk.sim), (region, guild), base);
        let mark = LotMark { name, maker };
        Self {
            walk,
            good,
            mark,
            guild,
        }
    }

    fn load(&mut self, lot: Units, price: i64) {
        names::load(
            world(&mut self.walk.sim),
            (PLAYER_CART, self.good),
            lot,
            price,
        );
    }

    fn cart(&self) -> Vec<Units> {
        names::held(self.walk.sim.world(), PLAYER_CART, self.good)
    }

    /// The cell of the good on the shelf of West City.
    fn cell(&self) -> usize {
        let west = node(&self.walk.sim, WEST) as usize;
        let markets = self.walk.sim.world().get::<MarketStore>();
        markets.try_find_cell(west, self.good).expect("a cell")
    }

    fn shelf(&self) -> Vec<Units> {
        let lots = names::shelf(self.walk.sim.world(), self.cell());
        lots.into_iter().map(|(_, lot)| lot).collect()
    }

    fn act(&mut self, command: PlayerCommand) {
        let command = command.into_command();
        assert_eq!(command.validate(self.walk.sim.context()), CommandResult::Ok);
        command.apply(self.walk.sim.context_mut());
    }

    /// Who got a maker's part since the start, and how much.
    fn paid(&self) -> Vec<(Account, i64)> {
        let records = self.walk.sim.world().journal.records().iter();
        let parts = records.filter(|r| r.kind == TransferKind::MakersPart);
        parts.map(|r| (r.payee, r.amount)).collect()
    }

    /// Sets off to a town and stands there at once.
    fn travel(&mut self, town: &str) {
        let (destination, money) = (node(&self.walk.sim, town), self.walk.money());
        let order = Travel {
            destination,
            way: None,
            guards: false,
            insurance: false,
        };
        let quote = try_quote(self.walk.sim.context(), destination, None, false, false).unwrap();
        let coins = self.walk.coins();
        assert_eq!(order.validate(self.walk.sim.context()), CommandResult::Ok);
        order.apply(self.walk.sim.context_mut());
        assert_eq!(
            self.walk.coins(),
            coins - quote.departure_cost() - quote.toll,
            "as quoted"
        );
        assert_eq!(self.walk.money(), money, "coins are conserved");
        let player = world(&mut self.walk.sim).get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (destination, -1);
    }
}

#[test]
fn the_maker_gets_its_part_when_goods_leave() {
    let mut trader = Trader::new();
    let maker = Account::Facility(trader.mark.maker);
    trader.load((10, Some(trader.mark)), 50);
    trader.load((10, None), 50);
    trader.travel(VILLAGE);
    assert_eq!(trader.paid(), [], "still in the region");
    trader.travel(MIDDLE);
    assert_eq!(trader.paid(), [(maker, 50)]);
    trader.travel(WEST);
    assert_eq!(trader.paid().len(), 1, "on the way home nothing is due");
}

#[test]
fn goods_on_the_carriers_own_order_owe_nothing() {
    let mut trader = Trader::new();
    let sim = &mut trader.walk.sim;
    let middle = node(sim, MIDDLE);
    let request = NewRequest {
        poster: Poster::Town(middle),
        node: middle,
        good: trader.good,
        min_grade: QualityGrade::Low,
        quantity: 4,
        reward: 50,
        posted: 0,
        deadline: 8,
    };
    let ctx = sim.context_mut();
    let paid = [(Account::Households(middle), 200)];
    let r = open_entry(&mut ctx.world, &ctx.services, request, &paid).expect("a paid entry");
    let board = ctx.world.get_mut::<RequestBoard>();
    assert!(board.take_lot(r, PLAYER_GROUP, 4, 0, -1));
    trader.load((10, Some(trader.mark)), 50);
    trader.travel(MIDDLE);
    let maker = Account::Facility(trader.mark.maker);
    assert_eq!(trader.paid(), [(maker, 30)], "six of the ten units");
}

#[test]
fn it_is_due_on_foot_too_and_goes_to_the_guild_when_the_maker_is_gone() {
    let mut trader = Trader::new();
    trader.load((10, Some(trader.mark)), 50);
    let sim = &mut trader.walk.sim;
    world(sim).get_mut::<FacilityTable>().level[trader.mark.maker as usize] = 0;
    // The last tile of the crown's land on the road, and the first of the next region.
    let border = trader.walk.row(1, 6..=7);
    trader.walk.stand(border[0], "x_n1_r1");
    trader.walk.go(&border[1..]);
    assert_eq!(trader.paid(), [(Account::Group(trader.guild), 50)]);
}

#[test]
fn the_mark_survives_cart_hold_shelf_split_and_save() {
    let mut trader = Trader::new();
    let (good, mark) = (trader.good, Some(trader.mark));
    let west = node(&trader.walk.sim, WEST) as usize;
    let cell = trader.cell();
    let sim = &mut trader.walk.sim;
    let dealer = market_seller(sim, west);
    crate::common::set_owner_offer(world(sim).get_mut(), cell, dealer, 0);
    for lot in [(10, mark), (10, None)] {
        names::shelve(world(sim), cell, dealer, lot, 50);
    }
    trader.act(PlayerCommand::BuyGoods {
        good,
        quantity: 15,
        pay_from_deposit: false,
    });
    let sim = &mut trader.walk.sim;
    let gap = coin_gap(sim);
    sim.step().unwrap();
    assert_eq!(coin_gap(sim), gap);
    let sealed = |lots: &[Units]| -> (i32, i32) {
        let part = |has: bool| {
            let of = lots.iter().filter(|lot| lot.1.is_some() == has);
            of.map(|lot| lot.0).sum()
        };
        (part(false), part(true))
    };
    assert_eq!(sealed(&trader.cart()), (10, 5), "ordinary units first");
    trader.act(PlayerCommand::ConsignGoods { good, quantity: 12 });
    let own = |trader: &Trader| -> Vec<Units> {
        let lots = names::shelf(trader.walk.sim.world(), trader.cell()).into_iter();
        let own = lots.filter(|(owner, _)| matches!(owner, Account::Player(_)));
        own.map(|(_, lot)| lot).collect()
    };
    let (shelf, cart) = (sealed(&own(&trader)), sealed(&trader.cart()));
    assert_eq!((shelf.0 + cart.0, shelf.1 + cart.1), (10, 5));
    assert_eq!((shelf.0 + shelf.1, cart.0 + cart.1), (12, 3));

    let services = &trader.walk.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let saved = trader.walk.sim.save();
    let (lots, held) = (trader.shelf(), trader.cart());
    trader.walk.sim = Simulation::load(db, map, &saved).expect("a sound save");
    assert_eq!((trader.shelf(), trader.cart()), (lots, held));
    trader.act(PlayerCommand::WithdrawConsignment { good, quantity: 12 });
    assert_eq!(sealed(&trader.cart()), (10, 5), "all come back");
}

#[test]
fn a_seal_no_name_backs_is_refused() {
    let mut trader = Trader::new();
    let ghost = LotMark {
        name: trader.mark.name + 1,
        ..trader.mark
    };
    for (mark, is_sound) in [(trader.mark, true), (ghost, false)] {
        trader.load((1, Some(mark)), 50);
        let services = &trader.walk.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let loaded = Simulation::load(db, map, &trader.walk.sim.save());
        assert_eq!(loaded.is_ok(), is_sound, "{mark:?}");
    }
}

#[test]
fn a_lost_name_turns_goods_into_ordinary_ones() {
    let mut trader = Trader::new();
    let mark = Some(trader.mark);
    let cell = trader.cell();
    let west = node(&trader.walk.sim, WEST) as usize;
    let dealer = market_seller(&mut trader.walk.sim, west);
    trader.load((10, mark), 50);
    names::shelve(world(&mut trader.walk.sim), cell, dealer, (5, mark), 50);
    for year in 1..=2 {
        assert!(trader.shelf().contains(&(5, mark)), "year {year}");
        assert_eq!(trader.cart(), [(10, mark)]);
        let ctx = trader.walk.sim.context_mut();
        ctx.clock_mut().turn = year * YEAR;
        names::review(ctx);
    }
    assert!(trader.shelf().iter().all(|lot| lot.1.is_none()));
    assert_eq!(trader.cart(), [(10, None)]);
    trader.travel(MIDDLE);
    assert_eq!(trader.paid(), [], "nothing is due any more");
}

/// Every craft guild gets a name for all its members make: the region and the good of each name, and
/// the seal of one of the workshops.
pub fn name_all(sim: &mut Simulation) -> Vec<(i32, i32, LotMark)> {
    let ctx = sim.context();
    let table = ctx.world.get::<FacilityTable>();
    let mut all = BTreeMap::new();
    for f in (0..table.count()).filter(|&f| table.level[f] > 0) {
        let Some(guild) = member_of(&ctx.world, &ctx.services, f) else {
            continue;
        };
        let recipe = table.recipe_of(&ctx.services.database, f);
        let region = guild_region(nodes(sim), table.node[f]);
        let goods = recipe.outputs.iter().map(|line| line.good.base_index());
        all.extend(goods.map(|good| ((region, good, guild), f as i32)));
    }
    let named = all.into_iter().map(|((region, good, guild), maker)| {
        let name = names::grant(world(sim), (region, guild), good);
        (region, good, LotMark { name, maker })
    });
    named.collect()
}

/// A quarter of a world in which every craft guild has a name for all it makes: its hash, and how
/// many lots carry a seal.
fn quarter(workers: usize) -> (u64, usize) {
    let mut sim = build_sample(&[]);
    sim.set_workers(workers);
    open_guilds(&mut sim);
    name_all(&mut sim);
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let lots = sim.world().get::<MarketStore>().titled_lots();
    let sealed = lots.filter(|(_, lot)| lot.mark.is_some()).count();
    (sim.world_hash(), sealed)
}

#[test]
fn one_and_eight_workers_mark_the_same() {
    let alone = quarter(1);
    assert!(alone.1 > 0, "goods with a seal are on the shelves");
    assert_eq!(quarter(8), alone);
}
