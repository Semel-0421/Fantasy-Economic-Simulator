//! A place of a few still workshops, whose owners take up other methods (era change M3 to M9).
use super::credibility::add_supply;
use super::eras::{db, fund, mid, still_in, ERAS};
use super::{assert_conserved, coin_gap, set_market_offer};
use fes_core::{GoodId, QualityGrade};
use fes_data::defs::RecipeDef;
use fes_sim::agents::eras::{EraCtx, MethodChange, MethodChanged, MethodReviewSystem, NoChange};
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::{group_start_cash, KIND_COMPANY};
use fes_sim::agents::investment::repurpose_cost;
use fes_sim::agents::production::lines::input_sources;
use fes_sim::agents::requests::{least::open_entry, NewRequest, Poster};
use fes_sim::agents::{BondTable, FacilityTable, GroupTable, PlayerState, PurseState};
use fes_sim::economy::MarketStore;
use fes_sim::seasons::crops::{CropLine, StandingCrops};
use fes_sim::stats::Account;
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::{views, Simulation};

/// Workshops of one place, every coin of their world on the books.
pub struct Place {
    pub sim: Simulation,
    pub rows: Vec<usize>,
}

impl Place {
    /// Still workshops of these kinds, beside empty shelves.
    pub fn new(kinds: &[&str]) -> Self {
        Self::in_eras(ERAS, kinds)
    }

    pub fn in_eras(span: (u8, u8), kinds: &[&str]) -> Self {
        let (sim, rows) = still_in(span, kinds);
        let mut place = Self { sim, rows };
        place.settle();
        place
    }

    /// Puts every coin of the world on the books, after a test has moved some by hand.
    pub fn settle(&mut self) {
        for (continent, gap) in coin_gap(&self.sim).into_iter().enumerate() {
            add_supply(&mut self.sim.context_mut().world, continent, gap);
        }
    }

    pub fn table(&self) -> &FacilityTable {
        self.sim.world().get()
    }

    pub fn table_mut(&mut self) -> &mut FacilityTable {
        self.sim.context_mut().world.get_mut()
    }

    pub fn markets(&self) -> &MarketStore {
        self.sim.world().get()
    }

    pub fn set_turn(&mut self, turn: i32) {
        self.sim.context_mut().clock_mut().turn = turn;
    }

    pub fn method(&self, f: usize) -> (u8, i32) {
        (self.table().method[f], self.table().method_turn[f])
    }

    /// Where the place buys a good, nearest first: `(good, cell, haul)`.
    pub fn sources(&self, key: &str) -> Vec<(i32, usize, i32)> {
        self.sources_of(self.rows[0], key)
    }

    fn sources_of(&self, f: usize, key: &str) -> Vec<(i32, usize, i32)> {
        let services = &self.sim.context().services;
        let (nodes, roads) = (services.get(), services.get::<RoadDistances>());
        let (node, good) = (self.table().node[f], mid(&self.sim, key));
        input_sources(nodes, self.markets(), roads, node, good)
    }

    /// Sets what a dealer offers of a good in mid grade at the nearest market; its cell.
    pub fn shelve(&mut self, key: &str, units: i32) -> usize {
        self.shelve_for(self.rows[0], key, units)
    }

    /// `shelve` at the market nearest to workshop `f`.
    pub fn shelve_for(&mut self, f: usize, key: &str, units: i32) -> usize {
        let good = mid(&self.sim, key).0;
        let sources = self.sources_of(f, key);
        let (_, cell, _) = *sources.iter().find(|s| s.0 == good).expect("a market");
        set_market_offer(&mut self.sim, cell, units);
        cell
    }

    /// Moves the first workshop to a village of its city. The village sells the lower grades; the
    /// others are a road away, in the city.
    pub fn move_to_village(&mut self) {
        let f = self.rows[0];
        let nodes = self.sim.context().services.get::<NodeTable>();
        let city = self.table().node[f];
        let village = nodes.parent.iter().position(|&parent| parent == city);
        self.table_mut().node[f] = village.expect("a village") as i32;
    }

    /// The cell of a good in low grade at the nearest market.
    pub fn coarse(&self, key: &str) -> usize {
        let low = GoodId::from(mid(&self.sim, key).base_index(), QualityGrade::Low).0;
        let sources = self.sources(key);
        let (_, cell, haul) = *sources.iter().find(|s| s.0 == low).expect("a market");
        assert_eq!(haul, 0, "the nearest market");
        cell
    }

    /// The cell of a good in mid grade a road away, and what the road takes a unit.
    pub fn further(&self, key: &str) -> (usize, i32) {
        let good = mid(&self.sim, key).0;
        let away = |s: &&(i32, usize, i32)| s.0 == good && s.2 > 0;
        let sources = self.sources(key);
        let (_, cell, haul) = *sources.iter().find(away).expect("a market further off");
        (cell, haul)
    }

    pub fn price(&self, cell: usize) -> i64 {
        i64::from(self.markets().price[cell])
    }

    pub fn quote(&self, f: usize, to: u8) -> Result<MethodChange, NoChange> {
        let ctx = self.sim.context();
        MethodChange::quote(&ctx.world, &ctx.services, f, to)
    }

    pub fn carry_out(&mut self, change: MethodChange, payer: Account) -> i64 {
        change.carry_out(&mut EraCtx::of(self.sim.context_mut()), payer)
    }

    /// Changes a workshop for coins its owner gets for it.
    pub fn change(&mut self, f: usize, to: u8) -> i64 {
        let change = self.quote(f, to).expect("a change");
        let owner = self.owner_with(f, change.total());
        self.carry_out(change, owner)
    }

    /// The owner of a workshop, given `coins`.
    pub fn owner_with(&mut self, f: usize, coins: i64) -> Account {
        let group = self.table().group[f];
        fund(
            &mut self.sim,
            usize::try_from(group).expect("a group"),
            coins,
        );
        Account::Group(group)
    }

    /// The households the place's builders belong to.
    pub fn builders(&self) -> Account {
        let here = Account::Households(self.table().node[self.rows[0]]);
        Account::Households(here.node(self.sim.world()))
    }

    /// Puts the player in charge of a workshop, there and with `coins`.
    pub fn hand_over(&mut self, f: usize, coins: i64) -> Account {
        self.table_mut().owner[f] = OWNER_PLAYER;
        let node = self.table().node[f];
        let nodes = self.sim.context().services.get::<NodeTable>();
        let continent = nodes.continent[node as usize] as usize;
        let world = &mut self.sim.context_mut().world;
        let player = world.get_mut::<PlayerState>();
        let had = std::mem::replace(&mut player.coins[continent], coins);
        player.node = node;
        add_supply(world, continent, coins - had);
        Account::Player(continent as i32)
    }

    pub fn view(&self, f: usize) -> Vec<views::MethodView> {
        views::method_view(self.sim.context(), f as i32)
    }

    pub fn works(&self, f: usize) -> i64 {
        let db = db(&self.sim);
        repurpose_cost(
            &db.facilities[self.table().def_index[f] as usize],
            &db.config,
        )
    }

    /// The recipe of a workshop's type in an era.
    pub fn recipe(&self, f: usize, era: u8) -> RecipeDef {
        let db = db(&self.sim);
        let method = db.facilities[self.table().def_index[f] as usize].method(era);
        db.recipes[method.recipe].clone()
    }

    pub fn crop(&self, f: usize) -> Vec<CropLine> {
        self.sim.world().get::<StandingCrops>().lines(f).to_vec()
    }

    /// A request of a workshop for `units`, its escrow out of its cash; its index.
    pub fn post(&mut self, f: usize, key: &str, units: i64) -> usize {
        let request = NewRequest {
            poster: Poster::Facility(f as i32),
            node: self.table().node[f],
            good: mid(&self.sim, key).0,
            min_grade: QualityGrade::Low,
            quantity: units,
            reward: 50,
            posted: 0,
            deadline: 8,
        };
        let paid = [(Account::Facility(f as i32), 50 * units)];
        let ctx = self.sim.context_mut();
        open_entry(&mut ctx.world, &ctx.services, request, &paid).expect("a paid entry")
    }

    /// Whether the events of the week tell of this change.
    pub fn told_of(&mut self, f: usize, method: u8) -> bool {
        let ctx = self.sim.context_mut();
        ctx.dispatch_events().expect("events");
        let facility = f as i32;
        let changed = MethodChanged { facility, method };
        let mut log = ctx.events.turn_log().iter();
        log.any(|e| (**e).as_any().downcast_ref() == Some(&changed))
    }
}

/// What the tests of the yearly look do to an owner.
impl Place {
    /// Sets what every market asks for a good in any grade.
    pub fn ask(&mut self, key: &str, price: i32) {
        let base = mid(&self.sim, key).base_index();
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.cell_good.iter().zip(&mut markets.price);
        let of_good = cells.filter(|(&good, _)| fes_core::GoodId(good).base_index() == base);
        of_good.for_each(|(_, asked)| *asked = price);
    }

    pub fn group(&self, f: usize) -> usize {
        usize::try_from(self.table().group[f]).expect("a group")
    }

    /// What the owner of a workshop holds above its reserve.
    pub fn purse(&self, f: usize) -> i64 {
        let (groups, g) = (self.sim.world().get::<GroupTable>(), self.group(f));
        let config = &db(&self.sim).config;
        groups.cash[g] - group_start_cash(config, groups.kind[g])
    }

    /// Gives a workshop's owner a habit and exactly `coins` above its reserve.
    pub fn set_owner(&mut self, f: usize, habit: u8, coins: i64) {
        let g = self.group(f);
        self.sim
            .context_mut()
            .world
            .get_mut::<GroupTable>()
            .aid_habit[g] = habit;
        let more = coins - self.purse(f);
        fund(&mut self.sim, g, more);
    }

    /// Goes on to the next week in which workshop `f` is due.
    pub fn wait_for(&mut self, f: usize) {
        let turn = self.sim.turn() + 1;
        let wait = (-(turn + f as i32)).rem_euclid(52);
        self.set_turn(turn + wait);
    }

    /// The looks of this week.
    pub fn look(&mut self) {
        run_alone(&mut MethodReviewSystem, self.sim.context_mut()).expect("the looks");
    }

    /// `look` in the next week workshop `f` is due, and nothing in the world moves.
    pub fn look_changes_nothing(&mut self, f: usize, why: &str) {
        self.wait_for(f);
        let before = self.sim.save();
        self.look();
        assert!(self.sim.save() == before, "{why}");
    }

    /// `look` in the next week workshop `f` is due; its method and since when.
    pub fn look_at(&mut self, f: usize) -> (u8, i32) {
        self.wait_for(f);
        self.look();
        assert_conserved(&self.sim, "after the look");
        self.method(f)
    }

    /// Another owner of the nation of the owner of `f`: a company.
    pub fn other_company(&self, f: usize) -> usize {
        let world = self.sim.world();
        let (groups, float) = (
            world.get::<GroupTable>(),
            &world.get::<PurseState>().node_float,
        );
        let nation = |g: usize| float[groups.node[g] as usize];
        let own = self.group(f);
        let mut others = (0..groups.count()).filter(|&g| g != own);
        let company = others.find(|&g| groups.kind[g] == KIND_COMPANY && nation(g) == nation(own));
        company.expect("a company")
    }

    /// Lets that company put many coins into bonds.
    pub fn add_saver(&mut self, f: usize) {
        let saver = self.other_company(f);
        fund(&mut self.sim, saver, 10_000_000_000);
    }

    pub fn debt(&self, f: usize) -> i64 {
        let (bonds, issuer) = (self.sim.world().get::<BondTable>(), self.group(f) as i32);
        let rows = bonds.issuer.iter().zip(&bonds.face);
        rows.filter(|(&by, _)| by == issuer)
            .map(|(_, face)| face)
            .sum()
    }
}
