//! `agents.regional_guilds`: what became of the orders each guild received in this year, and what
//! the statistics office published of the last (regional guilds design 8.3, RB8).
use crate::agents::columns::{read_list, write_col, Elem};
use crate::agents::groups::{GroupTable, KIND_GUILD};
use crate::agents::requests::tally::GuildOrders;
use crate::agents::requests::RequestBoard;
use crate::context::SimContext;
use crate::stats::office::{by_region, RegionOrders};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// By group; a row that is no guild's stays empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuildBooks {
    /// Entries made, ended, and run out with units open.
    pub entries: Vec<[i32; 3]>,
    /// Units ordered, filled, and left open.
    pub units: Vec<[i64; 3]>,
    /// The last closed year, by region.
    pub published: Vec<RegionOrders>,
}

/// Takes over what the board counted this week. At the year's end the office publishes the year and
/// a new one begins.
pub(crate) fn close_week(ctx: &mut SimContext) {
    let world = &mut ctx.world;
    if world.try_get::<GuildBooks>().is_none() || world.try_get::<RequestBoard>().is_none() {
        return;
    }
    let tally = world.get_mut::<RequestBoard>().take_tally();
    let mut books = std::mem::take(world.get_mut::<GuildBooks>());
    books.fit(world);
    for (guild, orders) in tally.rows() {
        let mut row = books.row(guild as usize);
        row.add(orders);
        books.set_row(guild as usize, row);
    }
    if ctx.clock().is_year_end() {
        let groups = ctx.world.get::<GroupTable>();
        books.published = by_region(groups, books.rows());
        books.entries.fill([0; 3]);
        books.units.fill([0; 3]);
    }
    *ctx.world.get_mut::<GuildBooks>() = books;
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

/// Whether the saved counts, on the board and in the books, are those of guilds.
pub(crate) fn books_are_sound(world: &WorldState) -> bool {
    let Some(groups) = world.try_get::<GroupTable>() else {
        return true;
    };
    let is_guild = |g: usize| groups.kind.get(g) == Some(&KIND_GUILD);
    let counted = world.try_get::<RequestBoard>();
    let of_guilds = counted.is_none_or(|board| {
        let mut rows = board.tally().rows();
        rows.all(|(guild, _)| is_guild(guild as usize))
    });
    let books = world.try_get::<GuildBooks>();
    of_guilds
        && books.is_none_or(|books| {
            let is_region =
                |region: i32| (0..groups.count()).any(|g| is_guild(g) && groups.node[g] == region);
            books.entries.len() <= groups.count()
                && books.rows().all(|(guild, _)| is_guild(guild))
                && books.published.iter().all(|row| is_region(row.region))
        })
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

impl Component for GuildBooks {
    fn key(&self) -> &'static str {
        "agents.regional_guilds"
    }

    fn version(&self) -> i32 {
        1
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.entries);
        write_col(w, &self.units);
        write_col(w, &self.published);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.entries)?;
        read_list(r, &mut self.units)?;
        read_list(r, &mut self.published)?;
        let positive =
            |row: &RegionOrders| [row.ordered, row.filled, row.left].iter().all(|&n| n >= 0);
        let sound = self.entries.len() == self.units.len()
            && self.rows().all(|(_, row)| row.is_sound())
            && self.published.iter().all(positive)
            && self.published.is_sorted_by(|a, b| a.region < b.region);
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}
