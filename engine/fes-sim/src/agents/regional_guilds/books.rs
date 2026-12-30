//! `agents.regional_guilds`: what became of the orders each guild received in this year, what its
//! members sold and paid it, and what the statistics office published of the last year (regional
//! guilds design 8.1, CG5; 8.3, RB8).
use super::names::{seals::seals_are_sound, Name, WEAK_YEARS};
use super::types::{craft_style, gives_up, CLOSED};
use super::GuildIndex;
use crate::agents::columns::{read_list, write_col, Elem};
use crate::agents::companies::owner_is_bankrupt;
use crate::agents::facilities::closing::heir_of;
use crate::agents::facilities::FacilityTable;
use crate::agents::groups::{GroupTable, KIND_GUILD};
use crate::agents::production::lines_cache::shared_lines;
use crate::agents::requests::post::{economics, spendable};
use crate::agents::requests::tally::{GuildOrders, OrderTally, ENDED, RAN_OUT};
use crate::agents::requests::RequestBoard;
use crate::agents::VentureTable;
use crate::context::SimContext;
use crate::economy::markets::LotMark;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::office::{by_region, RegionOrders};
use crate::stats::{is_financing, transfer, Account, TransferKind};
use crate::world::{Component, NodeTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::QualityGrade;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuildBooks {
    /// By guild: entries made, ended, and run out with units open.
    pub entries: Vec<[i32; 3]>,
    /// By guild: units ordered, filled, and left open.
    pub units: Vec<[i64; 3]>,
    /// By craft guild: the coins it spent in this year.
    pub spent_year: Vec<i64>,
    /// By guild: whether a closed one has given up its members' first right for this year.
    pub right_off: Vec<bool>,
    /// By facility: what it sold for in this year, in the coins of its place.
    pub sales_year: Vec<i64>,
    /// By facility: the dues it paid at the end of the year before, and the guild that took them.
    pub dues_year: Vec<i64>,
    pub dues_to: Vec<i32>,
    /// The last closed year, by region.
    pub published: Vec<RegionOrders>,
    /// Every name ever given, in the order they were: the seals name the row.
    pub names: Vec<Name>,
    /// By guild and base good: what its members made of the better grades since the last review.
    pub made: BTreeMap<(i32, i32), i64>,
    /// What they made in the open week; the week's close adds it.
    pub made_now: BTreeMap<(i32, i32), i64>,
    /// The sealed part of what the ventures at sea carry.
    pub aboard: Vec<SealedCargo>,
}

/// Units of one seal in the hold of a venture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SealedCargo {
    pub venture: i32,
    pub good: i32,
    pub name: u16,
    pub maker: i32,
    pub units: i32,
}

impl SealedCargo {
    pub(crate) fn mark(&self) -> LotMark {
        LotMark {
            name: self.name,
            maker: self.maker,
        }
    }
}

/// Takes over what the board counted this week, and what the members sold and the guilds spent.
pub(crate) fn close_week(ctx: &mut SimContext) {
    let world = &mut ctx.world;
    if world.try_get::<GuildBooks>().is_none() || world.try_get::<RequestBoard>().is_none() {
        return;
    }
    let tally = world.get_mut::<RequestBoard>().take_tally();
    let mut books = std::mem::take(world.get_mut::<GuildBooks>());
    books.fit(world);
    books.count_orders(&tally);
    books.count_coins(ctx);
    add(&mut books.made, std::mem::take(&mut books.made_now));
    if ctx.clock().is_year_end() {
        books.close_year(ctx);
    }
    *ctx.world.get_mut::<GuildBooks>() = books;
}

type Made = BTreeMap<(i32, i32), i64>;

fn add(made: &mut Made, more: Made) {
    for (trade, units) in more {
        *made.entry(trade).or_default() += units;
    }
}

/// CG5: what a member pays its guild for a year's sales.
pub fn dues(sales: i64, permille: i64) -> i64 {
    share(sales.max(0), permille, 1000)
}

/// CG5: what a guild that holds `cash` and spent `spent` in the year gives back to each who paid
/// `dues`. Rounded down; the rest stays.
pub fn returned(cash: i64, spent: i64, dues: &[(usize, i64)]) -> Vec<(usize, i64)> {
    let surplus = cash.saturating_sub(spent).max(0);
    let paid = dues.iter().map(|&(_, coins)| i128::from(coins)).sum();
    let back = |&(f, coins): &(usize, i64)| (f, share(surplus, coins, paid));
    dues.iter().map(back).collect()
}

fn share(whole: i64, part: i64, of: i128) -> i64 {
    (i128::from(whole) * i128::from(part) / of.max(1)) as i64
}

/// Whether coins that leave a guild are gone for good. What it lends, saves or pays back is not, nor
/// is a bond it buys from another holder, which is a `Transfer`.
fn is_spending(kind: TransferKind) -> bool {
    !is_financing(kind) && kind != TransferKind::Transfer
}

impl GuildBooks {
    pub(crate) fn at_start(world: &WorldState) -> Self {
        let mut books = Self::default();
        books.fit(world);
        books
    }

    fn fit(&mut self, world: &WorldState) {
        let groups = world.get::<GroupTable>().count();
        self.entries.resize(groups, [0; 3]);
        self.units.resize(groups, [0; 3]);
        self.spent_year.resize(groups, 0);
        self.right_off.resize(groups, false);
        let facilities = world.get::<FacilityTable>().count();
        self.sales_year.resize(facilities, 0);
        self.dues_year.resize(facilities, 0);
        self.dues_to.resize(facilities, -1);
    }

    fn count_orders(&mut self, tally: &OrderTally) {
        for (guild, orders) in tally.rows() {
            let mut row = self.row(guild as usize);
            row.add(orders);
            self.set_row(guild as usize, row);
        }
    }

    fn count_coins(&mut self, ctx: &mut SimContext) {
        let (turn, world) = (ctx.turn(), &mut ctx.world);
        let week = world.journal.week_start(turn);
        let groups = world.get::<GroupTable>();
        for (_, record) in week.records.rows(world.journal.records()) {
            let Account::Group(guild) = record.payer else {
                continue;
            };
            let guild = guild as usize;
            if record.turn == turn && is_spending(record.kind) && groups.is_craft_guild(guild) {
                let spent = &mut self.spent_year[guild];
                *spent = spent.saturating_add(record.amount);
            }
        }
        let continent = &ctx.services.get::<NodeTable>().continent;
        let nodes = &world.get::<FacilityTable>().node;
        let rates = world.get::<CurrencyState>();
        for (at, sale) in week.goods.rows(world.journal.goods()) {
            let Account::Facility(f) = sale.seller else {
                continue;
            };
            let f = f as usize;
            if sale.turn == turn {
                let own = continent[nodes[f] as usize] as usize;
                let coin = world.journal.goods_currency(at);
                let value = rates.convert(sale.value, coin.map_or(own, |coin| coin as usize), own);
                self.sales_year[f] = self.sales_year[f].saturating_add(value);
            }
        }
    }

    /// The new year of the guilds, in this order: each gives back what it holds above its spending
    /// of the year, by the dues it took a year ago; the members pay the dues of this year; the
    /// closed guilds are judged by their orders; the office publishes these; the counts start again.
    /// What the workshops made of the better grades, before the week closes.
    pub(crate) fn note_made(&mut self, made: Made) {
        add(&mut self.made_now, made);
    }

    fn close_year(&mut self, ctx: &mut SimContext) {
        self.give_back(&mut ctx.world);
        self.collect_dues(ctx);
        self.judge(&ctx.world);
        self.published = by_region(ctx.world.get::<GroupTable>(), self.rows());
        self.entries.fill([0; 3]);
        self.units.fill([0; 3]);
        self.spent_year.fill(0);
        self.sales_year.fill(0);
    }

    /// The part of a workshop that has closed goes to its owner, as all it held did.
    fn give_back(&self, world: &mut WorldState) {
        let mut paid = BTreeMap::<i32, Vec<(usize, i64)>>::new();
        let rows = self.dues_to.iter().zip(&self.dues_year).enumerate();
        for (f, (&guild, &coins)) in rows.filter(|(_, (_, &coins))| coins > 0) {
            paid.entry(guild).or_default().push((f, coins));
        }
        for (guild, dues) in paid {
            let cash = world.get::<GroupTable>().cash[guild as usize];
            for (f, coins) in returned(cash, self.spent_year[guild as usize], &dues) {
                let open = world.get::<FacilityTable>().level[f] > 0;
                let payee = match open {
                    true => Account::Facility(f as i32),
                    false => heir_of(world, f),
                };
                let guild = Account::Group(guild);
                transfer(world, guild, payee, coins, TransferKind::Transfer);
            }
        }
    }

    fn collect_dues(&mut self, ctx: &mut SimContext) {
        self.dues_year.fill(0);
        self.dues_to.fill(-1);
        let (db, lines) = (Arc::clone(&ctx.services.database), shared_lines(ctx));
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        let guilds = GuildIndex::of(world.get());
        for (f, &sales) in self.sales_year.iter().enumerate() {
            let due = dues(sales, db.config.regional.guild_dues_permille);
            if due == 0 || owner_is_bankrupt(world, f) {
                continue;
            }
            let Some(guild) = guilds.member_of(world, (nodes, &db), f) else {
                continue;
            };
            let facilities = world.get::<FacilityTable>();
            let week = economics(&db, facilities, world.get::<MarketStore>(), &lines, f);
            let able = spendable(&db, facilities.cash[f], &week);
            let (member, payee) = (Account::Facility(f as i32), Account::Group(guild));
            let paid = transfer(world, member, payee, due.min(able), TransferKind::Fee);
            if paid > 0 {
                (self.dues_year[f], self.dues_to[f]) = (paid, guild);
            }
        }
    }

    fn judge(&mut self, world: &WorldState) {
        for (guild, orders) in self.entries.iter().enumerate() {
            let closed = craft_style(world, guild as i32) == Some(CLOSED);
            self.right_off[guild] = closed && gives_up(orders[ENDED], orders[RAN_OUT]);
        }
    }

    fn row(&self, guild: usize) -> GuildOrders {
        GuildOrders {
            entries: self.entries[guild],
            units: self.units[guild],
        }
    }

    fn set_row(&mut self, guild: usize, row: GuildOrders) {
        (self.entries[guild], self.units[guild]) = (row.entries, row.units);
    }

    /// The guilds that had orders, with these.
    fn rows(&self) -> impl Iterator<Item = (usize, GuildOrders)> + '_ {
        let rows = (0..self.entries.len()).map(|guild| (guild, self.row(guild)));
        rows.filter(|(_, orders)| *orders != GuildOrders::default())
    }
}

/// Whether the saved counts, on the board and in the books, are those of guilds and facilities.
pub(crate) fn books_are_sound(world: &WorldState) -> bool {
    let Some(groups) = world.try_get::<GroupTable>() else {
        return true;
    };
    let counted = world.try_get::<RequestBoard>();
    let of_guilds = counted.is_none_or(|board| {
        let mut rows = board.tally().rows();
        rows.all(|(guild, _)| groups.kind.get(guild as usize) == Some(&KIND_GUILD))
    });
    let facilities = world.try_get::<FacilityTable>();
    let facilities = facilities.map_or(0, FacilityTable::count);
    let books = world.try_get::<GuildBooks>();
    of_guilds
        && books.is_none_or(|books| books.fits(groups, facilities) && books.names_fit(world))
        && seals_are_sound(world)
}

impl GuildBooks {
    fn fits(&self, groups: &GroupTable, facilities: usize) -> bool {
        let is_guild = |g: usize| groups.kind[g] == KIND_GUILD;
        let is_region =
            |region: i32| (0..groups.count()).any(|g| is_guild(g) && groups.node[g] == region);
        let is_craft = |g: usize| g < groups.count() && groups.is_craft_guild(g);
        let mut spent = self.spent_year.iter().enumerate();
        let mut right_off = self.right_off.iter().enumerate();
        self.entries.len() <= groups.count()
            && self.rows().all(|(guild, _)| is_guild(guild))
            && self.published.iter().all(|row| is_region(row.region))
            && spent.all(|(g, &coins)| coins == 0 || is_craft(g))
            && right_off.all(|(g, &off)| !off || is_craft(g))
            && self.sales_year.len() <= facilities
            && self.dues_to.iter().all(|&g| g < 0 || is_craft(g as usize))
    }

    /// Whether the names are those of craft guilds in their regions, and what is made and at sea is
    /// of guilds, goods and ventures that exist.
    fn names_fit(&self, world: &WorldState) -> bool {
        let groups = world.get::<GroupTable>();
        let goods = world.try_get::<MarketStore>();
        let goods = goods.map_or(0, |markets| markets.good_weight.len());
        let bases = 0..(goods / QualityGrade::COUNT) as i32;
        let is_craft =
            |g: i32| (0..groups.count() as i32).contains(&g) && groups.is_craft_guild(g as usize);
        let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
        let ventures = world.try_get::<VentureTable>();
        let mut held = BTreeSet::new();
        let mut names = self.names.iter();
        let mut made = self.made.keys().chain(self.made_now.keys());
        let at_sea = |goods: &SealedCargo| {
            let of = ventures.filter(|table| (goods.venture as usize) < table.count());
            of.is_some_and(|table| table.good[goods.venture as usize] == goods.good)
        };
        names.all(|name| {
            is_craft(name.guild)
                && groups.node[name.guild as usize] == name.region
                && bases.contains(&name.good)
                && (0..=turn).contains(&name.since)
                && (name.lost < 0 || (name.since..=turn).contains(&name.lost))
                && (name.lost >= 0 || held.insert((name.region, name.good)))
        }) && made.all(|&(guild, good)| is_craft(guild) && bases.contains(&good))
            && self.aboard.iter().all(at_sea)
            && ventures.is_none_or(|table| self.sealed_aboard_fits(&table.units))
    }

    /// Whether no venture has more sealed units than units.
    fn sealed_aboard_fits(&self, units: &[i32]) -> bool {
        let mut sealed = BTreeMap::<i32, i64>::new();
        for goods in &self.aboard {
            *sealed.entry(goods.venture).or_default() += i64::from(goods.units);
        }
        let mut sealed = sealed.into_iter();
        sealed.all(|(venture, sealed)| sealed <= i64::from(units[venture as usize]))
    }

    fn is_sound(&self) -> bool {
        let positive =
            |row: &RegionOrders| [row.ordered, row.filled, row.left].iter().all(|&n| n >= 0);
        let coins = [&self.spent_year, &self.sales_year, &self.dues_year];
        let mut dues = self.dues_to.iter().zip(&self.dues_year);
        let guilds = self.entries.len();
        let facilities = self.sales_year.len();
        (self.units.len(), self.spent_year.len()) == (guilds, guilds)
            && self.right_off.len() == guilds
            && (self.dues_year.len(), self.dues_to.len()) == (facilities, facilities)
            && coins.into_iter().flatten().all(|&coins| coins >= 0)
            && dues.all(|(&guild, &coins)| (guild >= 0) == (coins > 0) && guild >= -1)
            && self.rows().all(|(_, row)| row.is_sound())
            && self.published.iter().all(positive)
            && self.published.is_sorted_by(|a, b| a.region < b.region)
            && self.names.len() <= usize::from(u16::MAX) + 1
            && self.names.iter().all(Name::is_sound)
            && [&self.made, &self.made_now]
                .iter()
                .all(|made| made.values().all(|&units| units > 0))
            && self
                .aboard
                .iter()
                .all(|goods| goods.units > 0 && goods.maker >= 0)
    }
}

impl Elem for RegionOrders {
    const SIZE: usize = i32::SIZE + <[i64; 3]>::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        self.region.put(w);
        [self.ordered, self.filled, self.left].put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        let region = i32::get(r)?;
        let [ordered, filled, left] = <[i64; 3]>::get(r)?;
        Ok(Self {
            region,
            ordered,
            filled,
            left,
        })
    }
}

impl Elem for Name {
    const SIZE: usize = 6 * i32::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        let years = [self.since, self.weak_years, self.lost];
        [self.region, self.good, self.guild].put(w);
        years.put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        let [region, good, guild] = <[i32; 3]>::get(r)?;
        let [since, weak_years, lost] = <[i32; 3]>::get(r)?;
        Ok(Self {
            region,
            good,
            guild,
            since,
            weak_years,
            lost,
        })
    }
}

impl Name {
    /// Whether its years fit each other.
    fn is_sound(&self) -> bool {
        let weak = if self.is_held() {
            0..WEAK_YEARS
        } else {
            WEAK_YEARS..WEAK_YEARS + 1
        };
        self.lost >= -1 && weak.contains(&self.weak_years)
    }
}

impl Elem for SealedCargo {
    const SIZE: usize = 5 * i32::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        [self.venture, self.good].put(w);
        [i32::from(self.name), self.maker, self.units].put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        let [venture, good] = <[i32; 2]>::get(r)?;
        let [name, maker, units] = <[i32; 3]>::get(r)?;
        Ok(Self {
            venture,
            good,
            name: u16::try_from(name).map_err(|_| IoError::InvalidLength)?,
            maker,
            units,
        })
    }
}

/// A row of `GuildBooks::made`: guild and base good, and the units.
#[derive(Clone, Copy, Debug, Default)]
struct MadeRow((i32, i32), i64);

impl Elem for MadeRow {
    const SIZE: usize = 2 * i32::SIZE + i64::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        [self.0 .0, self.0 .1].put(w);
        self.1.put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        let [guild, good] = <[i32; 2]>::get(r)?;
        Ok(Self((guild, good), i64::get(r)?))
    }
}

fn write_made(w: &mut DotNetWriter<Vec<u8>>, made: &Made) {
    let rows = made.iter().map(|(&trade, &units)| MadeRow(trade, units));
    write_col(w, &rows.collect::<Vec<_>>());
}

/// A trade that stands twice is refused.
fn read_made(r: &mut DotNetReader) -> Result<Made, IoError> {
    let mut rows = Vec::<MadeRow>::new();
    read_list(r, &mut rows)?;
    let made: Made = rows.iter().map(|row| (row.0, row.1)).collect();
    let is_sound = made.len() == rows.len();
    is_sound.then_some(made).ok_or(IoError::InvalidLength)
}

impl Component for GuildBooks {
    fn key(&self) -> &'static str {
        "agents.regional_guilds"
    }

    fn version(&self) -> i32 {
        2
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.entries);
        write_col(w, &self.units);
        write_col(w, &self.spent_year);
        write_col(w, &self.right_off);
        write_col(w, &self.sales_year);
        write_col(w, &self.dues_year);
        write_col(w, &self.dues_to);
        write_col(w, &self.published);
        write_col(w, &self.names);
        write_made(w, &self.made);
        write_made(w, &self.made_now);
        write_col(w, &self.aboard);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.entries)?;
        read_list(r, &mut self.units)?;
        read_list(r, &mut self.spent_year)?;
        read_list(r, &mut self.right_off)?;
        read_list(r, &mut self.sales_year)?;
        read_list(r, &mut self.dues_year)?;
        read_list(r, &mut self.dues_to)?;
        read_list(r, &mut self.published)?;
        read_list(r, &mut self.names)?;
        self.made = read_made(r)?;
        self.made_now = read_made(r)?;
        read_list(r, &mut self.aboard)?;
        self.is_sound().then_some(()).ok_or(IoError::InvalidLength)
    }
}

impl GuildBooks {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            entries: _,
            units: _,
            spent_year: _,
            right_off: _,
            sales_year: _,
            dues_year: _,
            dues_to: _,
            published: _,
            names: _,
            made: _,
            made_now: _,
            aboard,
        } = self;
        for SealedCargo {
            venture: _,
            good: _,
            name: _,
            maker,
            units: _,
        } in aboard
        {
            crate::agents::facilities::rows::mark(used, *maker);
        }
    }
    pub(crate) fn clear_facility(&mut self, f: usize) {
        if f < self.sales_year.len() {
            self.sales_year[f] = 0;
            self.dues_year[f] = 0;
            self.dues_to[f] = -1;
        }
    }
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        format!(
            "{:?}",
            (
                self.sales_year.get(f).copied().unwrap_or(0),
                self.dues_year.get(f).copied().unwrap_or(0),
                self.dues_to.get(f).copied().unwrap_or(-1)
            )
        )
    }
}
