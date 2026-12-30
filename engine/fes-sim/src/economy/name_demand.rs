//! What a protected name is worth outside its region (regional guilds design 8.4: PN4, PN5).
//! Households buy it from what all their other wishes leave them, noble houses before goods of the
//! same grade without a name.
use super::household_cash::ConsumptionSale;
use super::markets::{is_sovereign, lot_owner_currency, LotFill};
use super::pricing::{ExchangeRoom, ForeignFill, MarketReservations};
use super::{HouseholdCash, MarketStore};
use crate::agents::demand_forecast::weekly_wish;
use crate::agents::intermediation::agency;
use crate::agents::purses_systems::{settle_sales, Taxed};
use crate::agents::regional_guilds::books::GuildBooks;
use crate::agents::regional_guilds::guild_region;
use crate::agents::regional_guilds::names::is_named;
use crate::agents::regional_guilds::types::{craft_style, CLOSED};
use crate::context::{Services, SimContext};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade};
use std::collections::BTreeMap;

const WHOLE: i128 = 1000;

/// The thousandths over the shelf price that a name brings: the most when nothing is on the shelf,
/// and none from `cover_weeks` of the weekly wish on.
pub fn premium(highest: i64, stock: i64, weekly_wish: i64, cover_weeks: i64) -> i64 {
    let full = i128::from(weekly_wish.max(0)) * i128::from(cover_weeks.max(0));
    let open = full - i128::from(stock.max(0));
    if open <= 0 {
        return 0;
    }
    (i128::from(highest) * open / full) as i64
}

/// What a seller asks for a unit: the shelf price, and the premium of a name on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    /// Thousandths of a coin a unit.
    unit: i128,
}

impl Asked {
    pub(crate) fn plain(price: i64) -> Self {
        Self::named(price, 0)
    }

    pub(crate) fn named(price: i64, premium: i64) -> Self {
        Self {
            unit: i128::from(price) * (WHOLE + i128::from(premium)),
        }
    }

    /// The coins for so many units. The payment, the goods record, the luxury tax, the commissions
    /// and the seller's company tax all start from this one sum.
    pub(crate) fn worth(self, units: i64) -> i64 {
        (i128::from(units) * self.unit / WHOLE) as i64
    }

    /// The most units that `coins` pay for.
    pub(crate) fn units_for(self, coins: i64) -> i64 {
        if coins <= 0 || self.unit <= 0 {
            return 0;
        }
        let units = ((i128::from(coins) + 1) * WHOLE - 1) / self.unit;
        units.min(i128::from(i64::MAX)) as i64
    }
}

/// The cells of all grades of a base good in a market.
fn grades(markets: &MarketStore, market: usize, base: i32) -> impl Iterator<Item = usize> {
    let lowest = GoodId::from(base, QualityGrade::Low).0;
    let cells = markets.grade_cells(market, lowest);
    cells.into_iter().flatten()
}

/// What the people of a market want of all names of a base good in a week.
pub fn wish(world: &WorldState, services: &Services, market: usize, base: i32) -> i64 {
    let markets = world.get::<MarketStore>();
    let ordinary: i64 = grades(markets, market, base)
        .filter(|&cell| !markets.rests(cell))
        .map(|cell| weekly_wish(world, services, market, cell).units)
        .sum();
    ordinary.max(0) * services.database.config.regional.name_want_permille / WHOLE as i64
}

/// A name on the shelf of a market.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NamedStock {
    pub name: u16,
    pub region: i32,
    /// The base good.
    pub good: i32,
    pub stock: i64,
    /// Whether the market lies outside the region.
    pub abroad: bool,
    pub premium: i64,
}

/// The names on the shelf of a market in the order they were given, and what people want of each
/// base good that has one from elsewhere.
pub(crate) struct NameShelf {
    names: Vec<NamedStock>,
    wishes: BTreeMap<i32, i64>,
}

impl NameShelf {
    pub(crate) fn of(world: &WorldState, services: &Services, market: usize) -> Self {
        let here = guild_region(services.get::<NodeTable>(), market as i32);
        let mut names = Self::stocked(world, market, here);
        let mut stock = BTreeMap::<i32, i64>::new();
        for named in names.iter().filter(|named| named.abroad) {
            *stock.entry(named.good).or_default() += named.stock;
        }
        let wishes: BTreeMap<_, _> = stock
            .keys()
            .map(|&good| (good, wish(world, services, market, good)))
            .collect();
        let rules = &services.database.config.regional;
        let books = world.try_get::<GuildBooks>();
        for named in names.iter_mut().filter(|named| named.abroad) {
            let guild = books.map_or(-1, |books| books.names[usize::from(named.name)].guild);
            let highest = if craft_style(world, guild) == Some(CLOSED) {
                rules.name_premium_closed_permille
            } else {
                rules.name_premium_open_permille
            };
            let (stock, wish) = (stock[&named.good], wishes[&named.good]);
            named.premium = premium(highest, stock, wish, rules.name_cover_weeks);
        }
        Self { names, wishes }
    }

    fn stocked(world: &WorldState, market: usize, here: i32) -> Vec<NamedStock> {
        let Some(books) = world.try_get::<GuildBooks>() else {
            return Vec::new();
        };
        let markets = world.get::<MarketStore>();
        let start = markets.market_cell_start[market] as usize;
        let cells = start..start + markets.market_cell_count[market] as usize;
        let mut stock = BTreeMap::<u16, i64>::new();
        for cell in markets.sealed_cells(cells) {
            let sealed = |lot: &LotFill| lot.mark.is_some();
            for lot in markets.quote_open_shelf(cell, Account::Genesis, i32::MAX, sealed) {
                let name = lot.mark.expect("a sealed lot").name;
                *stock.entry(name).or_default() += i64::from(lot.units);
            }
        }
        let shown = |(name, stock)| {
            let held = &books.names[usize::from(name)];
            NamedStock {
                name,
                region: held.region,
                good: held.good,
                stock,
                abroad: held.region != here,
                premium: 0,
            }
        };
        stock.into_iter().map(shown).collect()
    }

    pub(crate) fn names(&self) -> &[NamedStock] {
        &self.names
    }

    /// The names of a base good, the cheaper first.
    pub(crate) fn of_good(&self, good: i32) -> Vec<NamedStock> {
        let mut names = self.names.clone();
        names.retain(|named| named.good == good);
        names.sort_by_key(|named| named.premium);
        names
    }

    /// The cells where a name from elsewhere may be, the cheaper goods first.
    fn offers(&self, markets: &MarketStore, market: usize) -> Vec<(Asked, usize, NamedStock)> {
        let mut offers = Vec::new();
        for &named in self.names.iter().filter(|named| named.abroad) {
            for cell in grades(markets, market, named.good) {
                let asked = Asked::named(i64::from(markets.price[cell]), named.premium);
                offers.push((asked, cell, named));
            }
        }
        offers.sort_by_key(|&(asked, cell, named)| (asked.unit, cell, named.name));
        offers
    }
}

/// Every market with a name on its shelf, in order.
fn places(world: &WorldState, services: &Services) -> Vec<(usize, NameShelf)> {
    let markets = world.get::<MarketStore>();
    let cells = markets.sealed_cells(0..markets.cell_count()).into_iter();
    let mut places: Vec<_> = cells.map(|cell| markets.market_for_cell(cell)).collect();
    places.dedup();
    let shelf = |market: i32| {
        let market = market as usize;
        (market, NameShelf::of(world, services, market))
    };
    places.into_iter().map(shelf).collect()
}

/// The households of all markets on their way for names.
struct Shoppers {
    /// By purse: the coins beyond a week of all other wishes.
    spare: Vec<i64>,
    room: ExchangeRoom,
}

impl Shoppers {
    fn new(world: &WorldState, room: ExchangeRoom) -> Self {
        let cash = world.get::<HouseholdCash>();
        let mut spare = cash.cash.clone();
        for (node, &desired) in cash.desired.iter().enumerate() {
            spare[world.household_account_node(node as i32) as usize] -= desired;
        }
        Self { spare, room }
    }

    fn visit(&mut self, ctx: &mut SimContext, market: usize, shelf: &NameShelf) {
        let mut wishes = shelf.wishes.clone();
        for (asked, cell, named) in shelf.offers(ctx.world.get(), market) {
            let wish = wishes.get_mut(&named.good).expect("a wish for the good");
            for lot in listed(ctx, cell, named.name) {
                *wish -= self.take(ctx, (market, cell), lot, (asked, *wish));
            }
        }
    }

    /// Buys what the wish, the purse and the exchange allow of a lot; the units.
    fn take(
        &mut self,
        ctx: &mut SimContext,
        (market, cell): (usize, usize),
        lot: LotFill,
        (asked, wish): (Asked, i64),
    ) -> i64 {
        let world = &mut ctx.world;
        let purse = world.household_account_node(market as i32) as usize;
        let units = i64::from(lot.units).min(wish);
        let units = units.min(asked.units_for(self.spare[purse]));
        let nodes = ctx.services.get::<NodeTable>();
        let Some(to) = lot_owner_currency(world, nodes, lot.owner) else {
            return 0;
        };
        let pair = (nodes.continent[market], to);
        let exchange = (pair.0 != pair.1).then_some(pair);
        let fill = ForeignFill {
            purse: purse as i32,
            seller: lot.owner,
            pair,
            asked,
        };
        let units = match exchange {
            Some(_) if units > 0 => {
                let funds = world.get::<HouseholdCash>().cash[purse];
                self.room.reserve_fill(world, (funds, &[]), fill, units)
            }
            _ => units,
        };
        if units <= 0 {
            return 0;
        }
        let markets = world.get_mut::<MarketStore>();
        let lot = markets.clip_fill(cell, lot, units as i32);
        assert!(markets.consume_owned(cell, &[lot]));
        let good = markets.cell_good[cell];
        let value = asked.worth(units);
        let named = is_named(world, lot.mark);
        let sale = ConsumptionSale {
            sequence: lot.sequence,
            agency: lot.agency,
            basis: lot.basis,
            basis_currency: lot.basis_currency,
            buyer: market as i32,
            seller: lot.owner,
            market: market as i32,
            good,
            quantity: units,
            needed: 0,
            value,
            named,
            exchange,
        };
        let cash = world.get_mut::<HouseholdCash>();
        cash.consumption_sales.push(sale);
        cash.reserve_for_consumption(purse, value, 0);
        self.spare[purse] -= value;
        units
    }
}

/// The lots of a name in a cell that its households may buy.
fn listed(ctx: &SimContext, cell: usize, name: u16) -> Vec<LotFill> {
    let world = &ctx.world;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = world.get::<MarketStore>();
    let market = markets.market_for_cell(cell);
    let currency = nodes.continent[market as usize];
    let price = i64::from(markets.price[cell]);
    let buyer = Account::Households(world.household_account_node(market));
    markets.quote_open_shelf(cell, buyer, i32::MAX, |lot| {
        lot.mark.is_some_and(|mark| mark.name == name)
            && agency::listed_at(world, lot, currency, price)
            && (!is_sovereign(lot.owner)
                || lot_owner_currency(world, nodes, lot.owner) == Some(currency))
    })
}

/// Households buy the names of other regions with the coins that are left when all their other
/// wishes are met, and pay the premium with the price.
pub(crate) fn buy_names(ctx: &mut SimContext) {
    let places = places(&ctx.world, &ctx.services);
    if places.is_empty() {
        return;
    }
    let (room, mut reservations) = MarketReservations::open(ctx);
    let mut shoppers = Shoppers::new(&ctx.world, room);
    for (market, shelf) in &places {
        shoppers.visit(ctx, *market, shelf);
    }
    settle_sales(ctx, Some(&mut reservations), Taxed::Whole);
    reservations.finish(&mut ctx.world);
}
