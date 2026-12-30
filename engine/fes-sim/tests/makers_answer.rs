//! Makers answer the orders of their region (regional guilds design 8.3, RB6-RB8): a member of the
//! guild that received an order fills it from the week's output, an open order lifts what the
//! members plan, and the year's orders are published by region.
use crate::common::metals::{capacity_of, set_turn, stage_output};
use crate::common::{
    assert_saved_and_loaded, clear_market_cell, coin_gap, overfill_with_another_grade,
    set_owner_offer,
};
use crate::requests_post::posting_sample;

use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::intermediation::tax_books::accrue_week;
use fes_sim::agents::orders::RecipePlan;
use fes_sim::agents::production::{lines_of, ProductionSystem};
use fes_sim::agents::regional_guilds::books::GuildBooks;
use fes_sim::agents::regional_guilds::{guild_region, member_of, GuildIndex};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::makers::{lifted, MakerSystem};
use fes_sim::agents::requests::{request_id, NewRequest, Poster, RequestBoard, RequestSystem};
use fes_sim::agents::sites::open_site;
use fes_sim::agents::{DemandForecast, FacilityTable, GroupTable, InputStore};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::office::RegionOrders;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::company_tax::{put_under_company, revenue_and_fees};
use fes_sim::testing::requests::post_funded;
use fes_sim::testing::run_alone;
use fes_sim::world::{
    NodeBanks, NodeTable, SettlementLand, TileGround, TileWorks, WorkHolder, WorkKind,
};
use fes_sim::Simulation;

/// Nobody orders on its own account, output does not vary and no lot is dearer than its price.
const QUIET: [&str; 4] = [
    "request.town_short_weeks,1000",
    "request.weekly_rise_permille,0",
    "production.variance_permille,0",
    "facility.dividend_permille,0",
];

/// The one maker at work: a member of the guild that receives orders for what it makes, which sells
/// at its own place and has all it needs.
pub(crate) struct Works {
    pub(crate) sim: Simulation,
    f: usize,
    pub(crate) node: i32,
    pub(crate) good: i32,
}

impl Works {
    fn new() -> Self {
        Self::making(|_, _| true)
    }

    /// `is` takes the definitions and the base good.
    pub(crate) fn making(is: impl Fn(&GameDatabase, i32) -> bool) -> Self {
        let mut sim = posting_sample(&QUIET);
        let (f, node, good) = Self::find(&sim, is);
        let world = &mut sim.context_mut().world;
        let levels = &mut world.get_mut::<FacilityTable>().level;
        for (id, level) in levels.iter_mut().enumerate() {
            *level *= i32::from(id == f);
        }
        let mut works = Self { sim, f, node, good };
        works.supply();
        works
    }

    fn find(sim: &Simulation, is: impl Fn(&GameDatabase, i32) -> bool) -> (usize, i32, i32) {
        let ctx = sim.context();
        let (db, nodes) = (&ctx.services.database, ctx.services.get::<NodeTable>());
        let (lines, markets) = (lines_of(ctx), ctx.world.get::<MarketStore>());
        let guilds = GuildIndex::of(ctx.world.get());
        let facilities = ctx.world.get::<FacilityTable>();
        let place = |f: usize| {
            let node = facilities.node[f];
            let [output] = &facilities.recipe_of(db, f).outputs[..] else {
                return None;
            };
            let good = output.good.0;
            let own = markets.try_find_cell(node as usize, good)? as i32;
            let k = (lines.start[f]..lines.start[f + 1]).find(|&k| lines.is_input[k] == 0)?;
            let guild = guilds.receiver((nodes, db), node, good);
            let fits = is(db, output.good.base_index())
                && !db.is_seasonal(output.good.base_index())
                && lines.cell[k] == own
                && guild.is_some()
                && guild == member_of(&ctx.world, &ctx.services, f);
            fits.then_some((f, node, good))
        };
        (0..facilities.count()).find_map(place).expect("a maker")
    }

    /// Fills its input store.
    fn supply(&mut self) {
        let store = self.sim.context_mut().world.get_mut::<InputStore>();
        let slots = store.slots(self.f).iter();
        let room: Vec<_> = slots.map(|slot| (slot.good, slot.cap - slot.qty)).collect();
        for (good, units) in room {
            store.add(self.f, good, units);
        }
    }

    /// Another workshop with `coins` and a store for `cap` units of the good.
    fn workshop(&mut self, cap: i64, coins: i64) -> i32 {
        let world = &mut self.sim.context_mut().world;
        let facilities = world.get::<FacilityTable>();
        let mut others = (0..facilities.count()).filter(|&f| f != self.f);
        let buyer = others.find(|&f| facilities.cash[f] >= coins);
        let buyer = buyer.expect("a workshop with coins");
        let store = world.get_mut::<InputStore>();
        store.set_cap(buyer, self.good, cap);
        buyer as i32
    }

    fn account(&self) -> Account {
        Account::Facility(self.f as i32)
    }

    fn town(&self) -> Account {
        Account::Households(self.node)
    }

    fn cell(&self, good: i32) -> usize {
        let markets = self.sim.world().get::<MarketStore>();
        markets.try_find_cell(self.node as usize, good).unwrap()
    }

    fn new_order(&self, poster: Poster, units: i64, reward: i64) -> NewRequest {
        let turn = self.sim.context().turn();
        NewRequest {
            poster,
            node: self.node,
            good: self.good,
            min_grade: GoodId(self.good).grade(),
            quantity: units,
            reward,
            posted: turn,
            deadline: turn + 8,
        }
    }

    fn order_of(&mut self, poster: Poster, payer: Account, units: i64, reward: i64) {
        let new = self.new_order(poster, units, reward);
        let ctx = self.sim.context_mut();
        let paid = [(payer, units * reward)];
        open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid order");
    }

    /// The households of the place order `units` of the good at `reward`.
    pub(crate) fn order(&mut self, units: i64, reward: i64) {
        let node = self.node;
        self.order_of(Poster::Town(node), Account::Households(node), units, reward);
    }

    /// A week of production and the board in which the maker finishes `made`.
    pub(crate) fn week_of(&mut self, made: &[(i32, i64)]) {
        let turn = self.sim.context().turn();
        stage_output(&mut self.sim, self.f, turn, made);
        self.run();
    }

    fn week(&mut self, units: i64) {
        self.week_of(&[(self.good, units)]);
    }

    fn run(&mut self) {
        let gap = coin_gap(&self.sim);
        let ctx = self.sim.context_mut();
        run_alone(&mut ProductionSystem, ctx).expect("production");
        run_alone(&mut MakerSystem, ctx).expect("makers");
        run_alone(&mut RequestSystem::default(), ctx).expect("requests");
        assert_eq!(coin_gap(&self.sim), gap, "coins stay");
    }

    fn on_shelf(&self, owner: Account, good: i32) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.owned_by(self.cell(good), owner)
    }

    fn open(&self) -> i64 {
        let board = self.sim.world().get::<RequestBoard>();
        board.requests().iter().map(|q| q.open).sum()
    }

    /// What the order pays now: the board raises a reward below the least that brings goods.
    fn reward(&self) -> i64 {
        self.sim.world().get::<RequestBoard>().requests()[0].reward
    }

    /// What the order of `poster` paid the maker as `kind`.
    fn paid(&self, poster: Poster, kind: TransferKind) -> i64 {
        let escrow = Account::RequestEscrow(request_id(poster, self.good));
        let records = self.sim.world().journal.records().iter();
        let ours = records.filter(|entry| {
            (entry.payer, entry.payee, entry.kind) == (escrow, self.account(), kind)
        });
        ours.map(|entry| entry.amount).sum()
    }

    fn tax(&self) -> i64 {
        let escrow = Account::RequestEscrow(request_id(Poster::Town(self.node), self.good));
        let records = self.sim.world().journal.records().iter();
        let taxes = records.filter(|r| (r.payer, r.kind) == (escrow, TransferKind::Tax));
        taxes.map(|entry| entry.amount).sum()
    }

    /// What the order of the town paid for goods, the tax included.
    fn sold(&self) -> i64 {
        self.paid(Poster::Town(self.node), TransferKind::Purchase) + self.tax()
    }

    /// The forecast asks for this share of full output of all that is made at the place.
    fn plan(&mut self, permille: i64) {
        let cell = self.cell(self.good);
        let forecast = self.sim.context_mut().world.get_mut::<DemandForecast>();
        let plan = Fx::from_permille(permille).raw();
        forecast.plan[cell] = plan;
        for (_, own) in forecast.by_recipe.range_mut((cell as i32, 0)..) {
            *own = RecipePlan::new(plan, plan);
        }
    }

    /// The units a week by the recipe brings to the shelf and to orders.
    fn made(&mut self) -> i64 {
        self.supply();
        let cell = self.cell(self.good);
        let produced = |sim: &Simulation| sim.world().get::<DemandForecast>().produced[cell];
        let before = produced(&self.sim);
        self.run();
        produced(&self.sim) - before
    }
}

#[test]
fn a_member_fills_the_order_before_the_shelf() {
    let mut works = Works::new();
    works.order(30, 20);
    works.week(50);
    assert_eq!(works.sold(), 600);
    assert_eq!(works.on_shelf(works.account(), works.good), 20);
    assert_eq!(works.on_shelf(works.town(), works.good), 30);
    assert_eq!(works.open(), 0);
}

/// Whether households pay the luxury tax for the base good.
fn is_taxed(db: &GameDatabase, base: i32) -> bool {
    let traits = &db.goods[base as usize * QualityGrade::COUNT].traits;
    traits.is_luxury || traits.is_semi
}

#[test]
fn the_makers_get_the_rest_when_the_luxury_tax_is_paid() {
    for (necessity, tax) in [(false, 60), (true, 0)] {
        let is = |db: &GameDatabase, base: i32| is_taxed(db, base) != necessity;
        let mut works = Works::making(is);
        works.order(30, 20);
        works.week(50);
        assert_eq!((works.sold(), works.tax()), (600, tax));
        let goods = works.sim.world().journal.goods().iter();
        let own = goods.filter(|sale| sale.seller == works.account());
        assert_eq!(own.map(|sale| sale.value).sum::<i64>(), 600 - tax);
    }
}

/// The order books what is left after the luxury tax, so company tax deducts nothing more for it.
#[test]
fn company_tax_of_a_maker_counts_the_luxury_tax_once() {
    let mut works = Works::making(is_taxed);
    let maker = works.account();
    put_under_company(works.sim.context_mut(), maker);
    works.order(30, 20);
    works.week(50);
    assert_eq!((works.sold(), works.tax()), (600, 60));
    let ctx = works.sim.context_mut();
    accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
    let week = ctx.turn();
    assert_eq!(revenue_and_fees(&ctx.world, maker, week), (540, 0));
}

/// The state lays out a farm where the maker works; what it has got of the good.
fn lay_out_a_farm(works: &mut Works) {
    let services = &works.sim.context().services;
    let node = works.node;
    let tile = services.get::<SettlementLand>().tile_of(node).unwrap() as u32;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), node);
    let holder = WorkHolder::Nation(nation);
    let ground = TileGround::of(services).unwrap();
    let work = ground.work(
        WorkKind::Farmland,
        vec![tile],
        holder,
        (node, node),
        i32::MAX,
    );
    let ctx = works.sim.context_mut();
    open_site(&mut ctx.world, &ctx.services.database, work);
}

/// A workshop beside a farm whose bill holds what it makes, in a world without that good, and the
/// line of the bill.
fn beside_a_farm() -> (Works, usize) {
    let part_of_a_farm = |db: &GameDatabase, base: i32| {
        let bill = &db.buildings.get(WorkKind::Farmland.key()).bill;
        bill.iter().position(|&(good, _)| good == base)
    };
    let mut works = Works::making(|db, base| part_of_a_farm(db, base).is_some());
    let base = GoodId(works.good).base_index();
    let part = part_of_a_farm(&works.sim.context().services.database, base).unwrap();
    let markets = works.sim.context_mut().world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        if GoodId(markets.cell_good[cell]).base_index() == base {
            clear_market_cell(markets, cell);
        }
    }
    lay_out_a_farm(&mut works);
    (works, part)
}

fn got(works: &Works, part: usize) -> Vec<i32> {
    let sites = works.sim.world().get::<TileWorks>().sites();
    sites.map(|(_, site)| site.got[part]).collect()
}

#[test]
fn an_order_is_filled_before_a_site_of_the_place_buys() {
    let (mut works, part) = beside_a_farm();
    let buyer = works.workshop(30, 600);
    let poster = Poster::Facility(buyer);
    works.order_of(poster, Account::Facility(buyer), 30, 20);
    let turn = works.sim.context().turn();
    stage_output(&mut works.sim, works.f, turn, &[(works.good, 31)]);
    works.sim.step().unwrap();
    let left = works
        .sim
        .world()
        .get::<RequestBoard>()
        .find(poster, works.good);
    assert_eq!(
        (left, works.paid(poster, TransferKind::Purchase)),
        (None, 600)
    );
    assert_eq!(got(&works, part), [1], "the site has what the order leaves");
}

/// A member fills the order of a site from its output, as any order of the place.
#[test]
fn a_member_fills_the_order_of_a_site() {
    let (mut works, part) = beside_a_farm();
    let make = |works: &mut Works, units: i64| {
        let turn = works.sim.context().turn();
        stage_output(&mut works.sim, works.f, turn, &[(works.good, units)]);
        works.sim.step().unwrap();
    };
    make(&mut works, 1);
    let poster = Poster::Site(0);
    let board = works.sim.world().get::<RequestBoard>();
    let order = board.requests()[board.find(poster, works.good).expect("an order")];
    assert!(order.open >= 5 && order.guild >= 0);
    let had = got(&works, part)[0];
    make(&mut works, 5);
    assert_eq!(
        works.paid(poster, TransferKind::SiteGoods),
        5 * order.reward
    );
    assert_eq!(got(&works, part), [had + 5]);
}

#[test]
fn a_better_grade_fills_and_stays_what_it_is() {
    let mut works = Works::new();
    let (base, grade) = (
        GoodId(works.good).base_index() * 4,
        QualityGrade::Mid as i32,
    );
    works.good = base + grade;
    let (lower, better) = (works.good - 1, works.good + 1);
    works.order(30, 20);
    works.week_of(&[(lower, 40), (better, 25)]);
    assert_eq!(works.sold(), 500, "a lower grade does not fill");
    assert_eq!(works.on_shelf(works.town(), better), 25);
    assert_eq!(works.on_shelf(works.account(), lower), 40);
    assert_eq!(works.open(), 5);
}

#[test]
fn a_workshop_stores_a_better_grade_under_the_cap_of_its_slot() {
    let mut works = Works::new();
    works.good = GoodId(works.good).base_index() * 4 + QualityGrade::Mid as i32;
    let (good, better) = (works.good, works.good + 1);
    let id = works.workshop(30, 600);
    let (buyer, poster) = (id as usize, Poster::Facility(id));
    let store = works.sim.context_mut().world.get_mut::<InputStore>();
    store.add(buyer, good, 10);
    works.order_of(poster, Account::Facility(id), 30, 20);
    works.week_of(&[(better, 25)]);
    let store = works.sim.world().get::<InputStore>();
    assert_eq!(store.held(buyer, better), 20);
    assert_eq!(works.paid(poster, TransferKind::Purchase), 400);
    assert_eq!(works.on_shelf(works.account(), better), 5);
}

#[test]
fn a_workshop_full_of_another_grade_takes_none_of_the_wanted_one() {
    let mut works = Works::new();
    let buyer = works.workshop(30, 600);
    let (good, poster) = (works.good, Poster::Facility(buyer));
    overfill_with_another_grade(&mut works.sim, buyer as usize, good);
    works.order_of(poster, Account::Facility(buyer), 30, 20);
    works.week(25);
    assert_eq!(works.paid(poster, TransferKind::Purchase), 0);
    assert_eq!(works.on_shelf(works.account(), good), 25);
}

#[test]
fn last_weeks_stock_does_not_count_as_output() {
    let mut works = Works::new();
    works.order(30, 20);
    let (cell, owner) = (works.cell(works.good), works.account());
    set_owner_offer(works.sim.context_mut().world.get_mut(), cell, owner, 50);
    works.week_of(&[]);
    assert_eq!((works.sold(), works.open()), (0, 30));
    let reward = works.reward();
    works.week(10);
    assert_eq!((works.sold(), works.open()), (10 * reward, 20));
    assert_eq!(works.on_shelf(owner, works.good), 50);
}

#[test]
fn state_enterprises_and_strangers_do_not_fill_from_output() {
    let mut works = Works::new();
    works.order(30, 20);
    let world = &mut works.sim.context_mut().world;
    let kinds = &world.get::<GroupTable>().kind;
    let state = kinds.iter().position(|&kind| kind == KIND_STATE_ENTERPRISE);
    let facilities = world.get_mut::<FacilityTable>();
    let own = std::mem::replace(&mut facilities.group[works.f], state.unwrap() as i32);
    works.week(50);
    assert_eq!((works.sold(), works.open()), (0, 30), "a state enterprise");

    works
        .sim
        .context_mut()
        .world
        .get_mut::<FacilityTable>()
        .group[works.f] = own;
    let poster = Poster::Town(works.node);
    let board = works.sim.context_mut().world.get_mut::<RequestBoard>();
    board.set_deadline(0, 0);
    works.week_of(&[]);
    let (new, payer) = (works.new_order(poster, 30, 20), works.town());
    post_funded(&mut works.sim.context_mut().world, new, payer);
    works.week(50);
    assert_eq!(
        (works.sold(), works.open()),
        (0, 30),
        "an order of no guild"
    );
}

#[test]
fn an_order_lifts_the_plan_at_once() {
    let part = Fx::from_permille;
    assert_eq!(lifted(part(400), 160, 8, 100), part(400) + part(200));
    assert_eq!(lifted(part(400), 1_000, 8, 100), Fx::ONE);
    assert_eq!(lifted(part(400), 160, 8, 0), part(400));
    assert_eq!(lifted(part(400), 0, 8, 100), part(400));

    let mut works = Works::new();
    works.plan(1_000);
    let full = works.made();
    works.plan(250);
    let quarter = works.made();
    assert!(0 < quarter && quarter < full, "{quarter} of {full}");
    works.order(100 * full, 1);
    assert_eq!(works.made(), full);
}

#[test]
fn a_small_order_lifts_the_plan_by_its_part() {
    let mut works = Works::new();
    works.plan(250);
    let weekly = capacity_of(&works.sim, works.f) / 52;
    let turn = works.sim.context().turn();
    works.order(4 * weekly, 1);
    let board = works.sim.context_mut().world.get_mut::<RequestBoard>();
    board.set_deadline(0, turn + 7);
    let made = works.made();
    let three_quarters = weekly * 3 / 4;
    assert!(
        (three_quarters - 2..=three_quarters + 2).contains(&made),
        "{made} of {weekly}"
    );
}

#[test]
fn the_players_plant_keeps_its_own_plan() {
    let mut works = Works::new();
    works.plan(1_000);
    let full = works.made();
    let world = &mut works.sim.context_mut().world;
    world.get_mut::<FacilityTable>().owner[works.f] = OWNER_PLAYER;
    works.plan(250);
    assert_eq!(works.made(), full, "no forecast");
    works.order(100 * full, 1);
    assert_eq!(works.made(), full, "and no order");
}

/// What it made of what it ordered goes into its own store; its coins come back once and nothing
/// counts as sold.
#[test]
fn a_maker_paid_by_its_own_order_is_not_paid_twice() {
    let mut works = Works::new();
    let (f, good, owner) = (works.f, works.good, works.account());
    let world = &mut works.sim.context_mut().world;
    world.get_mut::<InputStore>().set_cap(f, good, 30);
    let poster = Poster::Facility(f as i32);
    works.order_of(poster, owner, 30, 20);
    works.week(50);
    assert_eq!(works.paid(poster, TransferKind::Purchase), 0);
    assert_eq!(works.paid(poster, TransferKind::Withdraw), 600);
    let world = works.sim.world();
    assert_eq!(world.get::<InputStore>().held(f, good), 30);
    let to_itself = |sale: &&fes_sim::stats::GoodsRecord| sale.seller == sale.buyer;
    assert_eq!(world.journal.goods().iter().filter(to_itself).count(), 0);
    assert_eq!(works.on_shelf(owner, good), 20);
    assert_eq!(works.open(), 0);
}

#[test]
fn the_year_is_published_by_region() {
    let mut works = Works::new();
    let nodes = works.sim.context().services.get::<NodeTable>();
    let region = guild_region(nodes, works.node);
    let markets = works.sim.world().get::<MarketStore>();
    let far = (0..nodes.count() as i32)
        .find(|&n| {
            guild_region(nodes, n) != region
                && markets.try_find_cell(n as usize, works.good).is_some()
                && works.sim.world().get::<HouseholdCash>().cash[n as usize] >= 800
        })
        .expect("a market of another region");
    let far_region = guild_region(nodes, far);
    set_turn(&mut works.sim, 51);
    works.order(30, 20);
    let here = std::mem::replace(&mut works.node, far);
    works.order(40, 20);
    works.node = here;
    works
        .sim
        .context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_deadline(1, 51);
    assert_saved_and_loaded(&works.sim);
    stage_output(&mut works.sim, works.f, 51, &[(works.good, 50)]);
    works.sim.step().unwrap();

    let books = works.sim.world().get::<GuildBooks>();
    let year = |region| {
        *books
            .published
            .iter()
            .find(|row| row.region == region)
            .unwrap()
    };
    let orders = |region, [ordered, filled, left]: [i64; 3]| RegionOrders {
        region,
        ordered,
        filled,
        left,
    };
    assert_eq!(year(region), orders(region, [30, 30, 0]));
    assert_eq!(year(far_region), orders(far_region, [40, 0, 40]));
    let others = books.published.iter().filter(|row| row.ordered > 0);
    assert_eq!(others.count(), 2);
    assert!(books.published.is_sorted_by_key(|row| row.region));
    assert!(books.units.iter().all(|row| *row == [0; 3]), "a new year");
    assert!(books.entries.iter().all(|row| *row == [0; 3]));
    assert_saved_and_loaded(&works.sim);
}

#[test]
fn counts_of_who_is_no_guild_cannot_be_loaded() {
    let mut works = Works::new();
    works.order(30, 20);
    works.sim.step().unwrap();
    assert_saved_and_loaded(&works.sim);
    let loads = |change: &dyn Fn(&mut GuildBooks)| {
        let mut changed = Works::new().sim;
        let world = &mut changed.context_mut().world;
        let mut books = works.sim.world().get::<GuildBooks>().clone();
        change(&mut books);
        *world.get_mut::<GuildBooks>() = books;
        let services = &changed.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &changed.save()).is_ok()
    };
    let kinds = &works.sim.world().get::<GroupTable>().kind;
    let state = kinds.iter().position(|&kind| kind == KIND_STATE_ENTERPRISE);
    let (state, count) = (state.unwrap(), kinds.len());
    assert!(loads(&|_| {}));
    assert!(!loads(&|books| books.units[state][0] = 1), "no guild");
    assert!(!loads(&|books| books.entries.resize(count + 1, [0; 3])));
    assert!(!loads(&|books| books
        .units
        .iter_mut()
        .for_each(|row| row[1] = -1)));
    let nowhere = RegionOrders {
        region: i32::MAX,
        ..RegionOrders::default()
    };
    assert!(!loads(&|books| books.published.push(nowhere)));
}
