//! `agents.splendour`: how much fine goods, treasure and buildings each host shows (splendour
//! design 8.1, building race design BK5).
//! What was bought counts in full in its week and then fades; a quarter closes on the mean of its
//! weeks.
use super::buildings::show;
use super::cargo::CargoTable;
use super::columns::{read_col, read_list, write_col, Elem};
use super::groups::GroupTable;
use super::regional_guilds::names::is_named;
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::{Services, SimContext};
use crate::economy::markets::LotMark;
use crate::economy::pricing::luxury_share;
use crate::economy::treasure::{base_worth, Holder};
use crate::economy::HouseholdState;
use crate::stats::{record_goods, Account, GoodsRecord};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, GoodId, QualityGrade, WorldLevel};
use fes_data::config::SplendourRules;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use std::cmp::Reverse;

pub mod houses;
pub mod ladder;
pub mod owners;
pub mod voice;

/// The pace of a host who follows nobody.
pub const CALM: i32 = 1000;
/// No host spends faster than at twice the ordinary pace (SR2).
const FASTEST: i32 = 2 * CALM;
/// The most a save may state: the sum of a quarter's weeks still fits.
const MOST: i64 = 1 << 56;

/// Who shows: the house or the people of a node, a group, the player in a nation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Host {
    House(i32),
    Owner(i32),
    Place(i32),
    Player(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// What is left of the food, drink, spice and perfume.
    pub used: i64,
    /// What is left of the goods that last.
    pub lasting: i64,
    /// The figures of this quarter's weeks.
    pub sum: i64,
    /// The mean figure of the last quarters, the newest first; of a place, for a thousand heads.
    pub quarters: [i64; 4],
    pub pace: i32,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            used: 0,
            lasting: 0,
            sum: 0,
            quarters: [0; 4],
            pace: CALM,
        }
    }
}

impl Row {
    fn close_week(&mut self, figure: i64, rules: &SplendourRules) {
        self.sum += figure;
        self.used = faded(self.used, rules.used_weeks);
        self.lasting = faded(self.lasting, rules.lasting_weeks);
    }

    /// `heads` of a place, whose figure is for a thousand of them.
    fn close_quarter(&mut self, heads: Option<i64>) {
        let (times, parts) = heads.map_or((1, 1), |heads| (1000, heads));
        let weeks = i128::from(WEEKS_PER_QUARTER) * i128::from(parts);
        self.quarters.rotate_right(1);
        self.quarters[0] = nearest(i128::from(self.sum) * times, weeks);
        self.sum = 0;
        self.pace = CALM;
    }

    /// What it showed in the four closed quarters.
    pub(crate) fn year(&self) -> i64 {
        self.quarters.iter().sum()
    }

    fn is_sound(&self) -> bool {
        let figures = [self.used, self.lasting, self.sum];
        let mut figures = figures.iter().chain(&self.quarters);
        figures.all(|figure| (0..=MOST).contains(figure)) && (CALM..=FASTEST).contains(&self.pace)
    }
}

impl Elem for Row {
    const SIZE: usize = 7 * i64::SIZE + i32::SIZE;

    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        for part in [self.used, self.lasting, self.sum] {
            part.put(w);
        }
        self.quarters.put(w);
        self.pace.put(w);
    }

    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        let row = Self {
            used: Elem::get(r)?,
            lasting: Elem::get(r)?,
            sum: Elem::get(r)?,
            quarters: Elem::get(r)?,
            pace: Elem::get(r)?,
        };
        row.is_sound().then_some(row).ok_or(IoError::InvalidLength)
    }
}

/// Section `agents.splendour`, version 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Splendour {
    /// By node. The king is the house of his nation's node.
    pub houses: Vec<Row>,
    /// By node: its households.
    pub places: Vec<Row>,
    /// By group; one founded since the last close may have no row yet.
    pub owners: Vec<Row>,
    /// By nation.
    pub player: Vec<Row>,
    /// By group: what its business cost in this quarter, then in the last four (S-k).
    pub costs: Vec<[i64; 5]>,
    /// By group: the quarters it has closed, up to those of a year.
    pub closed: Vec<u8>,
    /// By node: what its house paid this week because of a rival. Empty between weeks, not saved.
    pub(crate) race: Vec<i64>,
}

impl Splendour {
    pub fn new(nodes: usize, groups: usize, nations: usize) -> Self {
        Self {
            houses: vec![Row::default(); nodes],
            places: vec![Row::default(); nodes],
            owners: vec![Row::default(); groups],
            player: vec![Row::default(); nations],
            costs: vec![[0; 5]; groups],
            closed: vec![0; groups],
            race: vec![0; nodes],
        }
    }

    fn column(&self, host: Host) -> (&[Row], usize) {
        let (rows, row) = match host {
            Host::House(node) => (&self.houses, node),
            Host::Owner(group) => (&self.owners, group),
            Host::Place(node) => (&self.places, node),
            Host::Player(nation) => (&self.player, nation),
        };
        (rows, row as usize)
    }

    pub fn row(&self, host: Host) -> Row {
        let (rows, row) = self.column(host);
        rows.get(row).copied().unwrap_or_default()
    }

    /// The figure of the last closed quarter.
    pub fn last(&self, host: Host) -> i64 {
        self.row(host).quarters[0]
    }

    /// The higher figure first, and of two alike the earlier host.
    pub(crate) fn standing(&self, host: Host) -> (Reverse<i64>, Host) {
        (Reverse(self.last(host)), host)
    }

    /// What a host lacks to stand above the rival it looks at; 0 for the first.
    pub(crate) fn missing(&self, host: Host, rival: Option<Host>) -> i64 {
        let above = rival.filter(|&rival| self.standing(rival) < self.standing(host));
        above.map_or(0, |rival| self.last(rival) - self.last(host) + 1)
    }

    pub fn row_mut(&mut self, host: Host) -> &mut Row {
        match host {
            Host::House(node) => &mut self.houses[node as usize],
            Host::Owner(group) => {
                self.fit(group as usize + 1);
                &mut self.owners[group as usize]
            }
            Host::Place(node) => &mut self.places[node as usize],
            Host::Player(nation) => &mut self.player[nation as usize],
        }
    }

    /// Every host, in the order of the columns.
    fn hosts(&self) -> impl Iterator<Item = Host> {
        let rows = |rows: &[Row]| 0..rows.len() as i32;
        let houses = rows(&self.houses).map(Host::House);
        let places = rows(&self.places).map(Host::Place);
        let owners = rows(&self.owners).map(Host::Owner);
        let player = rows(&self.player).map(Host::Player);
        houses.chain(places).chain(owners).chain(player)
    }

    /// Rows for the groups founded since the last call; a group is never removed.
    fn fit(&mut self, groups: usize) {
        let rows = self.owners.len().max(groups);
        self.owners.resize(rows, Row::default());
        self.costs.resize(rows, [0; 5]);
        self.closed.resize(rows, 0);
    }

    /// Whether every owner is a group; asked after a load.
    pub(crate) fn owners_are_sound(&self, groups: &GroupTable) -> bool {
        self.owners.len() <= groups.count()
    }
}

/// Whether a good shows (S-c): High or Best, at least in part a luxury, and nothing to build with.
pub fn shows(db: &GameDatabase, good: i32) -> bool {
    let good = db.good(GoodId(good));
    good.grade() >= QualityGrade::High
        && !good.tags.has(GoodTags::CAPITAL)
        && luxury_share(&db.config, good) > Fx::ZERO
}

/// Whether a good shows once, by its purchase. Treasure counts from the stock instead (S-e).
pub(crate) fn shows_in_use(db: &GameDatabase, good: i32) -> bool {
    !db.good(GoodId(good)).tags.has(GoodTags::TREASURE) && shows(db, good)
}

/// What units of a graded good show, of which `share` is luxury.
pub fn worth(units: i64, base_price: i64, share: Fx, named_permille: i64) -> i64 {
    let coins = i128::from(units) * i128::from(base_price);
    let shown = coins * i128::from(named_permille) * i128::from(share.raw());
    nearest(shown, 1000 * i128::from(Fx::ONE_RAW))
}

/// What is left of a stock after a week. The last unit goes too.
pub fn faded(stock: i64, weeks: i64) -> i64 {
    stock - (stock + weeks - 1) / weeks
}

/// 0 where there is nothing to divide by.
pub(crate) fn nearest(value: i128, parts: i128) -> i64 {
    if parts <= 0 {
        return 0;
    }
    ((value + parts / 2) / parts).min(i128::from(i64::MAX)) as i64
}

/// The host uses up what it has bought.
pub fn count(
    world: &mut WorldState,
    db: &GameDatabase,
    host: Host,
    good: i32,
    units: i64,
    named: bool,
) {
    if !shows_in_use(db, good) {
        return;
    }
    let def = db.good(GoodId(good));
    let weight = if named {
        db.config.splendour.named_permille
    } else {
        1000
    };
    let share = luxury_share(&db.config, def);
    let shown = worth(units, i64::from(def.base_price), share, weight);
    let Some(books) = world.try_get_mut::<Splendour>() else {
        return;
    };
    let row = books.row_mut(host);
    if def.tags.has(GoodTags::LASTING) {
        row.lasting += shown;
    } else {
        row.used += shown;
    }
}

/// What households bought, with the seal on it, shows at their place. No other buyer counts here.
pub(crate) fn count_homes(
    world: &mut WorldState,
    db: &GameDatabase,
    buyer: Account,
    (good, units): (i32, i64),
    mark: Option<LotMark>,
) {
    if let Account::Households(node) = buyer.canonical(world) {
        let named = is_named(world, mark);
        count(world, db, Host::Place(node), good, units, named);
    }
}

/// Books a sale of units under one seal, or under none.
pub(crate) fn record_shown_goods(
    world: &mut WorldState,
    db: &GameDatabase,
    goods: GoodsRecord,
    mark: Option<LotMark>,
) {
    record_goods(world, goods);
    count_homes(world, db, goods.buyer, (goods.good, goods.qty), mark);
}

/// What the host shows now; of a place, all its households together.
pub fn figure(world: &WorldState, services: &Services, host: Host) -> i64 {
    figure_of_goods(world, services, host) + show::shown(world, services, host)
}

fn figure_of_goods(world: &WorldState, services: &Services, host: Host) -> i64 {
    let row = world.get::<Splendour>().row(host);
    row.used + row.lasting + treasure_part(world, services, host)
}

fn treasure_part(world: &WorldState, services: &Services, host: Host) -> i64 {
    let db = &services.database;
    let kept = |holder| i128::from(base_worth(world, db, holder));
    let worth = match host {
        Host::House(node) => {
            let crown = crown_of(services, node).map_or(0, kept);
            kept(Holder::Noble(node)) + crown
        }
        Host::Place(node) => kept(Holder::Households(node)),
        Host::Player(nation) => on_show_worth(world, services, nation),
        Host::Owner(_) => return 0,
    };
    nearest(
        worth * i128::from(db.config.splendour.treasure_permille),
        1000,
    )
}

/// What the player has on show in a nation, at base prices.
fn on_show_worth(world: &WorldState, services: &Services, nation: i32) -> i128 {
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let price = |good| i128::from(services.database.good(GoodId(good)).base_price);
    let shown = world.get::<CargoTable>().on_show();
    let here = shown.filter(|&(place, ..)| banks.nation_of(nodes, place) == nation);
    here.map(|(_, good, units)| i128::from(units) * price(good))
        .sum()
}

/// Whether treasure alone is on show, in cities and villages; asked after a load.
fn shows_are_sound(world: &WorldState, services: &Services) -> bool {
    let nodes = services.get::<NodeTable>();
    let goods = &services.database.goods;
    let is_treasure = |good: i32| {
        let good = goods.get(good as usize);
        good.is_some_and(|good| good.tags.has(GoodTags::TREASURE))
    };
    let mut shown = world.get::<CargoTable>().on_show();
    shown.all(|(place, good, _)| {
        place < nodes.count() as i32
            && nodes.level_of(place) >= WorldLevel::City
            && is_treasure(good)
    })
}

/// The crown of the king whose house is at the node of a nation.
fn crown_of(services: &Services, node: i32) -> Option<Holder> {
    let nodes = services.get::<NodeTable>();
    let is_king = nodes.level_of(node) == WorldLevel::Nation;
    is_king.then(|| Holder::Crown(services.get::<NodeBanks>().nation_index(nodes, node)))
}

/// The pace of the households of a node, as the last close set it.
pub(crate) fn place_pace(world: &WorldState, node: usize) -> i32 {
    let books = world.try_get::<Splendour>();
    books.map_or(CALM, |books| books.row(Host::Place(node as i32)).pace)
}

/// After the week's last sale.
pub(crate) fn close_week(ctx: &mut SimContext) {
    let groups = ctx
        .world
        .try_get::<GroupTable>()
        .map_or(0, GroupTable::count);
    let Some(books) = ctx.world.try_get_mut::<Splendour>() else {
        return;
    };
    books.fit(groups);
    let (world, services) = (&ctx.world, &ctx.services);
    let built = show::by_host(world, services);
    let figure = |host| {
        let built = built.get(&host).copied().unwrap_or(0);
        (host, figure_of_goods(world, services, host) + built)
    };
    let figures: Vec<_> = world.get::<Splendour>().hosts().map(figure).collect();
    let is_quarter_end = ctx.clock().is_quarter_end();
    let rules = &ctx.services.database.config.splendour;
    let (books, people) = ctx.world.get2_mut::<Splendour, HouseholdState>();
    books.race.fill(0);
    for (host, figure) in figures {
        let row = books.row_mut(host);
        row.close_week(figure, rules);
        if is_quarter_end {
            row.close_quarter(match host {
                Host::Place(node) => Some(people.population[node as usize]),
                _ => None,
            });
        }
    }
    owners::close_week(ctx);
    if is_quarter_end {
        ladder::set_paces(ctx);
    }
}

impl Component for Splendour {
    fn key(&self) -> &'static str {
        "agents.splendour"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for rows in [&self.houses, &self.places, &self.owners, &self.player] {
            write_col(w, rows);
        }
        write_col(w, &self.costs);
        write_col(w, &self.closed);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.houses)?;
        read_col(r, &mut self.places)?;
        read_list(r, &mut self.owners)?;
        read_col(r, &mut self.player)?;
        read_list(r, &mut self.costs)?;
        read_list(r, &mut self.closed)?;
        let is_sound = owners::are_sound(&self.costs, &self.closed, self.owners.len());
        is_sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}
