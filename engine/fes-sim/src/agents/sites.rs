//! `agents.sites`: each work under way buys the material of its next week of work, hauls it in and
//! pays its hands (building race design, BM2 to BM4).
use super::banks::{pay_from_deposit, BankState};
use super::buildings::BuildingState;
use super::development::DevelopmentState;
use super::local_rule::toll::unpaid_parts;
use super::local_rule::{above_keep, LocalRule};
use super::player::PlayerState;
use super::production::lines::input_sources;
use crate::context::{Services, SimContext};
use crate::economy::markets::lot_owner_currency;
use crate::economy::settlement::settle_site_purchase;
use crate::economy::{HouseholdState, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, GoodsRecord, TransferKind};
use crate::world::{
    bill_of, Bill, NodeBanks, NodeTable, RoadDistances, Site, TileWorks, Work, WorkHolder,
    WorkKind, WorldState,
};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;

/// After production, before `RequestSystem`: the harvest is on the shelves, and the bids the sites
/// leave are read the same week (K-a).
pub const ORDER: i32 = sim_order::LATE - 1;

/// A work that stood still for `site.idle_weeks` was given up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WorkGivenUp {
    pub kind: u8,
    pub from: i32,
    pub turn: i32,
}

/// What a work takes: at the price and weeks it was begun at, or those of today.
pub fn bill(db: &GameDatabase, work: &Work) -> Bill {
    let config = &db.config;
    let (price, weeks) = match (&work.site, work.holder) {
        (Some(site), _) => (site.price, site.weeks),
        (None, WorkHolder::Player) => (
            work.kind.price(config, work.tiles.len()),
            config.road_build_weeks,
        ),
        (None, _) => (
            work.kind.price(config, work.tiles.len()),
            config.state_project_weeks,
        ),
    };
    bill_of(db, db.buildings.get(work.kind.key()), price, weeks)
}

/// Begins a work that is paid week by week.
pub fn open_site(world: &mut WorldState, db: &GameDatabase, mut work: Work) {
    let bill = bill(db, &work);
    let works = world.get_mut::<TileWorks>();
    work.site = Some(Site {
        id: works.free_site(),
        price: bill.price,
        weeks: bill.weeks,
        steps: 0,
        got: vec![0; bill.goods.len()],
        idle: 0,
    });
    works.begin(work);
}

/// What the open sites of a holder still need; nothing in a set whose tiles hold no roads.
pub fn promised(world: &WorldState, holder: WorkHolder) -> i64 {
    let works = world.try_get::<TileWorks>();
    works.map_or(0, |works| works.promised(|work| work.holder == holder))
}

/// K-j: whether every good of the kind's bill has a market in reach of the place.
pub fn can_supply(world: &WorldState, services: &Services, place: i32, kind: WorkKind) -> bool {
    let (nodes, roads) = (services.get::<NodeTable>(), services.get::<RoadDistances>());
    let markets = world.get::<MarketStore>();
    let is_sold = |&(good, _): &(i32, i64)| {
        let good = GoodId::from(good, QualityGrade::Mid);
        !input_sources(nodes, markets, roads, place, good).is_empty()
    };
    let def = services.database.buildings.get(kind.key());
    def.is_known && def.bill.iter().all(is_sold)
}

/// K-i: as many people as live on this week's wages of the sites at a place.
pub fn hands(world: &WorldState, node: i32) -> i64 {
    let wages = world.get::<BuildingState>().wages_week[node as usize];
    let income = world.get::<HouseholdState>().income_per_head[node as usize];
    if income <= 0 {
        return 0;
    }
    let hands = i128::from(wages) * i128::from(Fx::ONE_RAW) / i128::from(income);
    hands.min(i128::from(i32::MAX)) as i64
}

/// The account that pays for a work.
fn payer(nodes: &NodeTable, work: &Work) -> Account {
    match work.holder {
        WorkHolder::Nation(nation) => Account::BankReserve(nation),
        WorkHolder::House(house) => Account::Noble(house),
        // Nobody holds only old paving, which has no site.
        WorkHolder::Player | WorkHolder::Nobody => {
            Account::Player(nodes.continent[work.from as usize])
        }
    }
}

/// The player's coins in the bank of the nation a place lies in.
fn deposit(world: &WorldState, services: &Services, place: i32) -> Option<(i32, i64)> {
    let nation = services.get::<NodeBanks>().nation_of(services.get(), place);
    let held = world.get::<BankState>().player_deposit.get(nation as usize);
    held.map(|&coins| (nation, coins))
}

/// `agents.sites`.
pub struct SiteSystem;

impl System for SiteSystem {
    fn id(&self) -> &'static str {
        "agents.sites"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    fn order(&self) -> i32 {
        ORDER
    }

    /// By place, then by number; a new site may have the number of one that is gone. Every kind of
    /// today serves; BB1 puts those before the ones for show.
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.world.get_mut::<BuildingState>().wages_week.fill(0);
        let sites = ctx.world.get::<TileWorks>().sites();
        let open = sites.filter(|(_, site)| !site.is_done());
        let mut order: Vec<(i32, i32)> = open.map(|(work, site)| (work.from, site.id)).collect();
        order.sort_unstable();
        if order.is_empty() {
            return Ok(());
        }
        // No toll comes in while the sites buy.
        let unpaid = unpaid_parts(&ctx.world, &ctx.services);
        let mut lacks = Vec::new();
        for (_, id) in order {
            let works = ctx.world.get::<TileWorks>();
            let is_it = |work: &Work| work.site.as_ref().is_some_and(|site| site.id == id);
            let at = works.find_begun(is_it).expect("an open site");
            let (idle, lacking) = SiteWeek::new(ctx, at, &unpaid).pass();
            if idle >= ctx.services.database.config.buildings.site_idle_weeks {
                give_up(ctx, at);
            } else {
                lacks.extend(lacking);
            }
        }
        leave_bids(ctx, &unpaid, lacks);
        Ok(())
    }
}

/// What the next week of work of a site still lacks of a good, and where it would buy it.
struct Lack {
    payer: Account,
    place: i32,
    cell: usize,
    cost: i64,
    units: i32,
}

/// Once every site has bought and built, a builder bids with what its purse still holds, and with
/// each coin once: the first site first.
fn leave_bids(ctx: &mut SimContext, unpaid: &[i64], lacks: Vec<Lack>) {
    let mut pledged = BTreeMap::<Account, i64>::new();
    for lack in lacks {
        let builder = (lack.payer, lack.place);
        let purse = purse_left(&ctx.world, &ctx.services, unpaid, builder);
        let pledged = pledged.entry(lack.payer).or_default();
        // A player may hold less where this site stands than another site has pledged.
        let units = i64::from(lack.units).min((purse - *pledged).max(0) / lack.cost);
        *pledged += units * lack.cost;
        let bid = &mut ctx.world.get_mut::<MarketStore>().input_bid[lack.cell];
        *bid = MarketStore::clamp_to_non_negative_int(i64::from(*bid) + units);
    }
}

/// The coins a builder can pay at a place this week: the treasury's (K-f) without the lords' parts,
/// the player's deposit and purse (K-g), or what a house has above its keep (K-h).
fn purse_left(
    world: &WorldState,
    services: &Services,
    unpaid: &[i64],
    (payer, place): (Account, i32),
) -> i64 {
    match payer {
        Account::BankReserve(nation) => {
            let nation = nation as usize;
            (world.get::<BankState>().spendable(nation) - unpaid[nation]).max(0)
        }
        Account::Player(continent) => {
            let saved = deposit(world, services, place).map_or(0, |(_, coins)| coins);
            (saved + world.get::<PlayerState>().coins[continent as usize]).max(0)
        }
        Account::Noble(house) => above_keep(world, &services.database.config, house),
        _ => 0,
    }
}

/// The work goes, and so does what was to stand there: the project of the state or a house's farm.
fn give_up(ctx: &mut SimContext, at: usize) {
    let works = ctx.world.get_mut::<TileWorks>();
    let work = works.get(at).clone();
    works.give_up(at);
    let projects = &mut ctx.world.get_mut::<DevelopmentState>().projects;
    projects.retain(|project| project.done_turn < 0 || !project.is_of(&work));
    if let WorkHolder::House(house) = work.holder {
        ctx.world.get_mut::<LocalRule>().farm[house as usize] = -1;
    }
    ctx.events.publish(WorkGivenUp {
        kind: work.kind as u8,
        from: work.from,
        turn: ctx.turn(),
    });
}

/// Where a unit can be had.
struct Source {
    cell: usize,
    market: i32,
    price: i64,
    haul: i64,
}

impl Source {
    fn cost(&self) -> i64 {
        self.price + self.haul
    }
}

/// One site in its week.
struct SiteWeek<'a> {
    world: &'a mut WorldState,
    services: &'a Services,
    nodes: &'a NodeTable,
    /// The work in `TileWorks`.
    at: usize,
    place: i32,
    payer: Account,
    bill: Bill,
    turn: i32,
    /// By nation, the lords' parts of the week.
    unpaid: &'a [i64],
}

impl<'a> SiteWeek<'a> {
    fn new(ctx: &'a mut SimContext, at: usize, unpaid: &'a [i64]) -> Self {
        let turn = ctx.turn();
        let nodes = ctx.services.get::<NodeTable>();
        let work = ctx.world.get::<TileWorks>().get(at);
        Self {
            place: work.from,
            payer: payer(nodes, work),
            bill: bill(&ctx.services.database, work),
            world: &mut ctx.world,
            services: &ctx.services,
            nodes,
            at,
            turn,
            unpaid,
        }
    }

    fn purse_left(&self) -> i64 {
        let builder = (self.payer, self.place);
        purse_left(self.world, self.services, self.unpaid, builder)
    }

    fn work(&self) -> &Work {
        self.world.get::<TileWorks>().get(self.at)
    }

    fn site(&self) -> &Site {
        self.work().site.as_ref().expect("an open site")
    }

    fn site_mut(&mut self) -> &mut Site {
        let work = self.world.get_mut::<TileWorks>().get_mut(self.at);
        work.site.as_mut().expect("an open site")
    }

    /// Buys and builds; returns the weeks in a row without a unit or a step, and what it lacks.
    fn pass(mut self) -> (i64, Vec<Lack>) {
        let mut bought = 0;
        let mut lacks = Vec::new();
        for i in 0..self.bill.goods.len() {
            let (units, lack) = self.supply(i);
            bought += units;
            lacks.extend(lack);
        }
        let moved = self.build() || bought > 0;
        let site = self.site_mut();
        site.idle = if moved {
            0
        } else {
            site.idle.saturating_add(1)
        };
        (i64::from(site.idle), lacks)
    }

    /// Buys what the next week of work lacks of a good, the cheapest first. Returns the units bought
    /// and the rest.
    fn supply(&mut self, i: usize) -> (i32, Option<Lack>) {
        let needed = self.bill.needed(i, self.site().steps + 1);
        let lacking = needed - self.site().got[i];
        let mut sources = self.sources(self.bill.goods[i].0);
        let Some((cell, cost)) = sources.first().map(|s| (s.cell, s.cost())) else {
            return (0, None);
        };
        sources.sort_by_key(Source::cost);
        let mut missing = lacking.max(0);
        for source in &sources {
            missing -= self.take(source, missing);
        }
        let bought = lacking.max(0) - missing;
        self.site_mut().got[i] += bought;
        let lack = Lack {
            payer: self.payer,
            place: self.place,
            cell,
            cost,
            units: missing,
        };
        (bought, (missing > 0).then_some(lack))
    }

    /// The cells a workshop of the place buys from, as far as price and haul stay under the cap.
    fn sources(&self, good: i32) -> Vec<Source> {
        let good = GoodId::from(good, QualityGrade::Mid);
        let db = &self.services.database;
        let cap = i64::from(db.good(good).base_price) * db.config.buildings.site_price_cap_permille;
        let markets = self.world.get::<MarketStore>();
        let roads = self.services.get::<RoadDistances>();
        let source = |(_, cell, _): (i32, usize, i32)| {
            let market = markets.market_for_cell(cell);
            Source {
                cell,
                market,
                price: i64::from(markets.price[cell]),
                // A workshop hauls free from its nearest market; a site pays every road.
                haul: roads.cost(self.place, market).map_or(0, i64::from),
            }
        };
        let sources = input_sources(self.nodes, markets, roads, self.place, good);
        let sources = sources.into_iter().map(source);
        sources
            .filter(|s| s.price > 0 && s.cost() * 1000 <= cap)
            .collect()
    }

    /// Buys up to `wanted` units that others offer there and has them hauled in.
    fn take(&mut self, source: &Source, wanted: i32) -> i32 {
        let coins = self.purse_left();
        let units = i64::from(wanted).min(coins / source.cost()) as i32;
        if units <= 0 {
            return 0;
        }
        let currency = self.nodes.continent[source.market as usize];
        let markets = self.world.get::<MarketStore>();
        let lots = markets.quote_open_where(source.cell, self.payer, units, |owner| {
            lot_owner_currency(self.world, self.nodes, owner) == Some(currency)
        });
        let units: i32 = lots.iter().map(|lot| lot.units).sum();
        if units == 0 || !self.fund(i64::from(units) * source.cost()) {
            return 0;
        }
        let markets = self.world.get_mut::<MarketStore>();
        let good = markets.cell_good[source.cell];
        assert!(markets.consume_owned(source.cell, &lots));
        for lot in lots {
            let qty = i64::from(lot.units);
            let goods = GoodsRecord {
                seller: lot.owner,
                buyer: self.payer,
                good,
                qty,
                value: qty * source.price,
                turn: self.turn,
            };
            settle_site_purchase(self.world, source.cell, goods, lot);
        }
        let carriers = Account::Households(self.world.household_account_node(self.place));
        self.pay(carriers, i64::from(units) * source.haul, TransferKind::Fee);
        units
    }

    /// Pays the hands and does a week of work once its material lies there.
    fn build(&mut self) -> bool {
        if !self.bill.can_step(self.site()) {
            return false;
        }
        let wage = self.bill.wage(self.site().steps + 1);
        if !self.fund(wage) {
            return false;
        }
        let hands = Account::Households(self.place);
        self.pay(hands, wage, TransferKind::Construction);
        self.world.get_mut::<BuildingState>().wages_week[self.place as usize] += wage;
        let turn = self.turn;
        let work = self.world.get_mut::<TileWorks>().get_mut(self.at);
        work.step(turn);
        true
    }

    /// Whether the purse holds so many coins, which are paid next: the player's deposit goes first,
    /// and what a house has set aside falls by them.
    fn fund(&mut self, coins: i64) -> bool {
        if self.purse_left() < coins {
            return false;
        }
        if let Account::Noble(house) = self.payer {
            let aside = &mut self.world.get_mut::<LocalRule>().set_aside[house as usize];
            *aside = (*aside - coins).max(0);
        }
        let Account::Player(continent) = self.payer else {
            return true;
        };
        if let Some((nation, saved)) = deposit(self.world, self.services, self.place) {
            let (coins, kind) = (saved.min(coins), TransferKind::Withdraw);
            pay_from_deposit(self.world, nation, self.payer, coins, kind);
        }
        self.world.get::<PlayerState>().coins[continent as usize] >= coins
    }

    fn pay(&mut self, payee: Account, coins: i64, kind: TransferKind) {
        let paid = transfer(self.world, self.payer, payee, coins, kind);
        assert_eq!(paid, coins, "a site paid more than its purse held");
    }
}

#[cfg(test)]
mod tests;
