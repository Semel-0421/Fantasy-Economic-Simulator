//! What a site orders on the common board (building race design, BM2 and K-d): the part of its next
//! four weeks of work that no market in its reach offers under the cap. An order never asks for
//! more than the bill still lacks, so whatever is on its way finds room at the site.
use super::{fund, payer, price_cap, purse_left, SiteWeek};
use crate::agents::buildings::{BuildingState, Orderer};
use crate::agents::nobles::NobleState;
use crate::agents::production::lines::first_source;
use crate::agents::requests::least::{self, best_price_around, open_entry, Offer};
use crate::agents::requests::post::start_reward;
use crate::agents::requests::{settle, NewRequest, Poster, RequestBoard, RequestPosted};
use crate::context::{Services, SimContext};
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::stats::Account;
use crate::world::{Bill, NodeBanks, NodeTable, Site, TileWorks, Work, WorldState};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;

/// Weeks of work an order looks ahead.
const WEEKS_AHEAD: i32 = 4;

/// The units of the bill's good `i` that the next weeks of work need over what lies at the site and
/// is on order.
pub fn wanted_on_order(bill: &Bill, site: &Site, i: usize, outstanding: i64) -> i64 {
    let steps = (site.steps + WEEKS_AHEAD).min(bill.weeks);
    let missing = i64::from(bill.needed(i, steps) - site.got[i]);
    (missing - outstanding).max(0)
}

/// The good a site orders for a base good: the lowest grade a recipe makes, as a place does.
pub(super) fn ordered_good(db: &GameDatabase, base: i32) -> i32 {
    let grades = QualityGrade::ALL.iter();
    let grades = grades.map(|&grade| GoodId::from(base, grade));
    db.grade_to_order(grades).expect("a good has grades").0
}

/// What these works still need beyond the coins in the accounts of their orders.
pub(crate) fn promised(world: &WorldState, of: impl Fn(&Work) -> bool) -> i64 {
    let Some(works) = world.try_get::<TileWorks>() else {
        return 0;
    };
    let board = world.get::<RequestBoard>();
    let left = |site: &Site| (site.promised() - board.held_for(Poster::Site(site.id))).max(0);
    let sites = works.sites().filter(|(work, _)| of(work));
    sites.map(|(_, site)| left(site)).sum()
}

/// Lays units of a good at a site as far as its bill takes them. Returns how many: none when the
/// site is gone.
pub(crate) fn receive(world: &mut WorldState, site: i32, good: i32, units: i64) -> i64 {
    let orderer = world.get::<BuildingState>().orderer(site);
    let orderer = orderer.expect("a site that has ordered");
    let i = orderer.line_of(good).expect("a good of its bill");
    let whole = orderer.goods[i].1;
    let Some(site) = world.get_mut::<TileWorks>().site_mut(site) else {
        return 0;
    };
    let units = units.min(i64::from(whole - site.got[i]));
    if units > 0 {
        site.got[i] += units as i32;
        site.idle = 0;
    }
    units
}

/// The site is given up: its orders end, and their coins go back to its builder.
pub(super) fn withdraw(ctx: &mut SimContext, site: i32) {
    let turn = ctx.turn();
    settle::withdraw(&mut ctx.world, &mut ctx.events, turn, Poster::Site(site));
}

/// The week of one site at the board.
pub(super) struct Desk<'a> {
    ctx: &'a mut SimContext,
    /// The work in `TileWorks`.
    at: usize,
    poster: Poster,
    /// Who pays, and the place.
    builder: (Account, i32),
    bill: Bill,
    /// By nation, the lords' parts of the week.
    unpaid: &'a [i64],
    /// The coins of its purse that this week's bids are for.
    pledged: i64,
}

impl<'a> Desk<'a> {
    pub(super) fn new(
        ctx: &'a mut SimContext,
        at: usize,
        unpaid: &'a [i64],
        pledged: &BTreeMap<Account, i64>,
    ) -> Self {
        let work = ctx.world.get::<TileWorks>().get(at);
        let payer = payer(ctx.services.get(), work);
        Self {
            at,
            poster: Poster::Site(work.site.as_ref().expect("an open site").id),
            builder: (payer, work.from),
            bill: super::bill(&ctx.services.database, work),
            unpaid,
            pledged: pledged.get(&payer).copied().unwrap_or(0),
            ctx,
        }
    }

    /// Gives back what is no longer missing, then raises its rewards and orders what it lacks.
    pub(super) fn pass(mut self) {
        let db = &self.ctx.services.database;
        let goods = self.bill.goods.iter();
        let goods: Vec<i32> = goods.map(|&(base, _)| ordered_good(db, base)).collect();
        for (i, &good) in goods.iter().enumerate() {
            self.shrink(i, good);
        }
        for (i, &good) in goods.iter().enumerate() {
            self.raise(good);
            self.order(i, good);
        }
    }

    fn board(&self) -> &RequestBoard {
        self.ctx.world.get()
    }

    fn site(&self) -> &Site {
        let work = self.ctx.world.get::<TileWorks>().get(self.at);
        work.site.as_ref().expect("an open site")
    }

    /// The coins it may lay into orders.
    fn free(&self) -> i64 {
        let (world, services) = (&self.ctx.world, &self.ctx.services);
        (purse_left(world, services, self.unpaid, self.builder) - self.pledged).max(0)
    }

    /// Whoever pays more into an account asks for the coins first.
    fn fund(&mut self, coins: i64) -> bool {
        let (world, services) = (&mut self.ctx.world, &self.ctx.services);
        coins == 0 || fund(world, services, self.unpaid, self.builder, coins)
    }

    /// The least reward, over the markets around the place and the market it buys at (RB5). `None`
    /// where it is over the cap, or no market carries the good.
    fn least(&self, good: i32) -> Option<i64> {
        let (world, services) = (&self.ctx.world, &self.ctx.services);
        let (db, place) = (&services.database, self.builder.1);
        let (nodes, markets) = (services.get(), world.get::<MarketStore>());
        let around = best_price_around(markets, services.get(), place, good);
        let own = first_source(nodes, markets, services.get(), place, GoodId(good));
        let own = own.map(|(cell, _)| i64::from(markets.price[cell]));
        let least = start_reward(db, around.max(own)?);
        (least <= price_cap(db, GoodId(good).base_index())).then_some(least)
    }

    fn shrink(&mut self, i: usize, good: i32) {
        let board = self.board();
        let Some(r) = board.find(self.poster, good) else {
            return;
        };
        let missing = i64::from(self.bill.goods[i].1 - self.site().got[i]);
        let room = (missing - board.coming_to(self.poster, good)).max(0);
        let over = board.requests()[r].open - room;
        if over > 0 {
            least::shrink(self.ctx, r, over);
        }
    }

    /// The week of an entry nobody has taken from. One whose least reward is over the cap ends.
    fn raise(&mut self, good: i32) {
        let board = self.board();
        let Some(r) = board.find(self.poster, good) else {
            return;
        };
        let q = board.requests()[r];
        if q.reserved > 0 || q.posted == self.ctx.turn() {
            return;
        }
        let Some(least) = self.least(good) else {
            return least::end(self.ctx, r);
        };
        let db = &self.ctx.services.database;
        let payers = [(self.builder.0, self.free())];
        let offer = Offer {
            least,
            ceiling: price_cap(db, GoodId(good).base_index()),
            payers: &payers,
        };
        let next = offer.week_of(db, &q);
        if self.fund(next.pay_in) {
            least::settle_week(self.ctx, r, next, &payers);
        }
    }

    /// Orders as many units of what it lacks as its purse pays for.
    fn order(&mut self, i: usize, good: i32) {
        let board = self.board();
        let live = board.find(self.poster, good);
        let entry = live.map(|r| board.requests()[r]);
        let asked = entry.map_or(0, |q| q.open) + board.coming_to(self.poster, good);
        let mut wanted = wanted_on_order(&self.bill, self.site(), i, asked);
        if wanted > 0 {
            wanted -= SiteWeek::new(self.ctx, self.at, self.unpaid).offered(i, wanted);
        }
        if wanted <= 0 {
            return;
        }
        let Some(reward) = entry.map(|q| q.reward).or_else(|| self.least(good)) else {
            return;
        };
        let units = wanted.min(self.free() / reward);
        if units <= 0 || !self.fund(units * reward) {
            return;
        }
        let paid = [(self.builder.0, units * reward)];
        match live {
            Some(r) => least::add_units(&mut self.ctx.world, r, units, &paid),
            None => self.post(good, (units, reward), &paid),
        }
    }

    fn post(&mut self, good: i32, (quantity, reward): (i64, i64), paid: &[(Account, i64)]) {
        let Poster::Site(site) = self.poster else {
            unreachable!("a site is at its desk");
        };
        let (builder, place) = self.builder;
        let goods = &self.bill.goods;
        let ctx = &mut *self.ctx;
        let orderer = || Orderer {
            place,
            builder,
            goods: goods.clone(),
        };
        let state = ctx.world.get_mut::<BuildingState>();
        state.note_orderer(site, orderer);
        let turn = ctx.turn();
        let deadline = turn + ctx.services.database.config.request_deadline_weeks;
        let new = NewRequest {
            poster: self.poster,
            node: place,
            good,
            min_grade: GoodId(good).grade(),
            quantity,
            reward,
            posted: turn,
            deadline,
        };
        let entry = open_entry(&mut ctx.world, &ctx.services, new, paid);
        entry.expect("a paid order of a good that is not on order");
        ctx.events.publish(RequestPosted {
            poster: self.poster,
            node: place,
            good,
            quantity,
            reward,
            deadline,
            turn,
        });
    }
}

/// Refuses loaded orders that no site could have made: each names a row and asks for a grade its
/// site orders, a row fits its open site, and all that is on order has room there.
pub(crate) fn check_loaded(ctx: &SimContext) -> Result<(), SimError> {
    let (world, services) = (&ctx.world, &ctx.services);
    let state = world.get::<BuildingState>();
    let board = world.get::<RequestBoard>();
    let is_ordered = |row: &Orderer, good: i32| {
        let base = GoodId(good).base_index();
        row.line_of(good).is_some() && good == ordered_good(&services.database, base)
    };
    let is_known = |poster: Poster, node: i32, good: Option<i32>| {
        let Poster::Site(site) = poster else {
            return true;
        };
        let row = state.orderer(site);
        row.is_some_and(|row| row.place == node && good.is_none_or(|good| is_ordered(row, good)))
    };
    let entries = board.requests().iter();
    let flights = board.flights().iter();
    let sound = entries
        .clone()
        .all(|q| is_known(q.poster, q.node, Some(q.good)))
        && flights
            .clone()
            .all(|f| is_known(f.poster, f.node, Some(f.good)))
        && board
            .owed_posters()
            .all(|(poster, node)| is_known(poster, node, None))
        && state
            .orderers()
            .all(|(_, row)| is_possible(world, services, row))
        && state
            .orderers()
            .all(|(id, row)| fits_site(world, services, id, row));
    let error = || SimError::Invalid("invalid order of a site".into());
    sound.then_some(()).ok_or_else(error)
}

/// Whether there are such a place and such a builder.
fn is_possible(world: &WorldState, services: &Services, row: &Orderer) -> bool {
    let nodes = services.get::<NodeTable>();
    let builders = match row.builder {
        Account::BankReserve(_) => services.get::<NodeBanks>().nation_count(nodes) as usize,
        Account::Noble(_) => world.get::<NobleState>().cash.len(),
        Account::Player(_) => nodes.continent_count() as usize,
        _ => 0,
    };
    let (Account::BankReserve(id) | Account::Noble(id) | Account::Player(id)) = row.builder else {
        return false;
    };
    (0..builders as i32).contains(&id) && (0..nodes.count() as i32).contains(&row.place)
}

/// Whether the row is that of the open site with its number, and its orders have room there; an
/// entry of a site that is gone has ended.
fn fits_site(world: &WorldState, services: &Services, id: i32, row: &Orderer) -> bool {
    let board = world.get::<RequestBoard>();
    let poster = Poster::Site(id);
    let works = world.try_get::<TileWorks>();
    let open = works.and_then(|works| works.sites().find(|(_, site)| site.id == id));
    let Some((work, site)) = open else {
        return board.live_goods(poster).next().is_none();
    };
    let bill = super::bill(&services.database, work);
    let builder = payer(services.get(), work);
    let has_room = |(i, &(base, units)): (usize, &(i32, i32))| {
        let good = ordered_good(&services.database, base);
        let live = board.find(poster, good);
        let open = live.map_or(0, |r| board.requests()[r].open);
        let asked = open.checked_add(board.coming_to(poster, good));
        asked.is_some_and(|asked| asked <= i64::from(units - site.got[i]))
    };
    (row.place, row.builder, &row.goods) == (work.from, builder, &bill.goods)
        && row.goods.iter().enumerate().all(has_room)
}
