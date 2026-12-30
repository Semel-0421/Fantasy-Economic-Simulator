//! Royalties: what a workshop owes for its method, who gets it, and what came of it in a year (era
//! change R12, S5).
use super::{read_count, Giver, Research};
use crate::agents::asset_prices::Refs;
use crate::agents::columns::Elem;
use crate::agents::recipe_profit::Terms;
use crate::agents::FacilityTable;
use crate::clock::SimClock;
use crate::context::Services;
use crate::economy::metals_math::permille_of;
use crate::economy::settlement::across::{CoinRoute, Exact};
use crate::stats::{Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use fes_data::research::TechId;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// Whose books a royalty stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Purse {
    Group(i32),
    Nation(i32),
}

/// One calendar year. Of a group: the royalties and fees it got, and what it paid for research and
/// fees. Of a nation: the royalties its people and its state got, and those they paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoyaltyYear {
    pub got: i64,
    pub paid: i64,
}

impl RoyaltyYear {
    pub fn got(coins: i64) -> Self {
        Self {
            got: coins,
            paid: 0,
        }
    }

    pub fn paid(coins: i64) -> Self {
        Self {
            got: 0,
            paid: coins,
        }
    }

    /// What is taxed of it, if above nothing.
    pub fn net(self) -> i64 {
        self.got - self.paid
    }
}

type Books = BTreeMap<Purse, RoyaltyYear>;

/// The books of the calendar year of the last entry and of the year before it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoyaltyBooks {
    year: i32,
    this: Books,
    last: Books,
}

impl RoyaltyBooks {
    /// Adds an entry; the first one of a new year turns the page.
    pub(crate) fn book(&mut self, year: i32, purse: Purse, entry: RoyaltyYear) {
        if entry == RoyaltyYear::default() {
            return;
        }
        if year != self.year {
            let before = std::mem::take(&mut self.this);
            let follows = year == self.year + 1;
            self.last = if follows { before } else { Books::new() };
            self.year = year;
        }
        let row = self.this.entry(purse).or_default();
        row.got += entry.got;
        row.paid += entry.paid;
    }

    /// What `purse` got and paid in `year`: known of the last two years, else nothing.
    pub fn of(&self, year: i32, purse: Purse) -> RoyaltyYear {
        let books = match self.year - year {
            0 => &self.this,
            1 => &self.last,
            _ => return RoyaltyYear::default(),
        };
        books.get(&purse).copied().unwrap_or_default()
    }

    /// The groups that got more in `year` than they paid, and by how much.
    pub(crate) fn gains(&self, year: i32) -> BTreeMap<i32, i64> {
        let rows = self.purses().filter_map(|&purse| match purse {
            Purse::Group(group) => Some((group, self.of(year, purse).net())),
            Purse::Nation(_) => None,
        });
        rows.filter(|&(_, gain)| gain > 0).collect()
    }

    pub(super) fn purses(&self) -> impl Iterator<Item = &Purse> {
        self.this.keys().chain(self.last.keys())
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.year.put(w);
        for books in [&self.this, &self.last] {
            (books.len() as i32).put(w);
            for (&purse, row) in books {
                let (kind, id) = match purse {
                    Purse::Group(group) => (0u8, group),
                    Purse::Nation(nation) => (1, nation),
                };
                kind.put(w);
                id.put(w);
                [row.got, row.paid].put(w);
            }
        }
    }

    fn read_year(r: &mut DotNetReader) -> Result<Books, IoError> {
        let mut books = Books::new();
        for _ in 0..read_count(r)? {
            let (kind, id) = (u8::get(r)?, i32::get(r)?);
            let purse = match kind {
                0 => Purse::Group(id),
                1 => Purse::Nation(id),
                _ => return Err(IoError::InvalidLength),
            };
            let [got, paid] = <[i64; 2]>::get(r)?;
            let is_sound = id >= 0 && got.min(paid) >= 0;
            let is_first = books.insert(purse, RoyaltyYear { got, paid }).is_none();
            if !(is_sound && is_first) {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(books)
    }

    pub(super) fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let mut read = Self {
            year: i32::get(r)?,
            ..Self::default()
        };
        for books in [&mut read.this, &mut read.last] {
            *books = Self::read_year(r)?;
        }
        (read.year >= 0)
            .then_some(read)
            .ok_or(IoError::InvalidLength)
    }
}

/// What the method of a workshop costs its owner, and whom it pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Dues {
    /// Where the workshop stands, -1 outside every nation.
    home: i32,
    tech: TechId,
    /// Whose right it is.
    nation: i32,
    holder: Giver,
    /// Of the usual worth of all it makes.
    pub permille: i64,
}

impl Dues {
    /// Of a workshop of type `def` whose `group` owns it in `nation` and that runs, or would run,
    /// the method of `era`; none where it is free.
    pub fn of(
        world: &WorldState,
        db: &GameDatabase,
        (def, era): (&FacilityDef, u8),
        (group, nation): (i32, i32),
    ) -> Option<Self> {
        let tech = db.tech(def, era)?;
        let right = world.get::<Research>().right_for(group, nation, tech)?;
        Self::under(world, db, (right, tech), (group, nation))
    }

    /// Of a workshop that `group` owns in `home` and that uses the right of `nation` to a node.
    pub fn under(
        world: &WorldState,
        db: &GameDatabase,
        (nation, tech): (i32, TechId),
        (group, home): (i32, i32),
    ) -> Option<Self> {
        let rights = &world.get::<Research>().rights;
        let (nation, holder) = rights.owed_to(group, nation, tech)?;
        Some(Self {
            home,
            nation,
            tech,
            holder,
            permille: db.config.research.royalty_permille,
        })
    }

    /// Of workshop `f` as it is. One that came to an owner without the use goes on and pays (R12).
    pub fn of_workshop(world: &WorldState, r: Refs, f: usize) -> Option<Self> {
        let research = world.try_get::<Research>()?;
        if research.rights.rows.is_empty() {
            return None;
        }
        let facilities = world.get::<FacilityTable>();
        let def = &r.db.facilities[facilities.def_index[f] as usize];
        let tech = r.db.tech(def, facilities.method[f])?;
        let (group, home) = (
            facilities.group[f],
            r.banks.nation_of(r.nodes, facilities.node[f]),
        );
        let right = research.right_for(group, home, tech);
        let right = right.or_else(|| research.rights.right_taken_over(group, tech))?;
        Self::under(world, r.db, (right, tech), (group, home))
    }

    /// Of workshop `f` by the method of `era`: as it is if it runs that, else as it would be.
    pub fn by_method(world: &WorldState, r: Refs, (f, era): (usize, u8)) -> Option<Self> {
        let facilities = world.get::<FacilityTable>();
        if era == facilities.method[f] {
            return Self::of_workshop(world, r, f);
        }
        let def = &r.db.facilities[facilities.def_index[f] as usize];
        let nation = r.banks.nation_of(r.nodes, facilities.node[f]);
        Self::of(world, r.db, (def, era), (facilities.group[f], nation))
    }

    /// By row, of every workshop that owes something.
    pub fn of_all(world: &WorldState, services: &Services) -> BTreeMap<usize, Self> {
        let refs = Refs {
            db: &services.database,
            nodes: services.get(),
            banks: services.get(),
        };
        let rows = 0..world.get::<FacilityTable>().count();
        let owes = |f| Some((f, Self::of_workshop(world, refs, f)?));
        rows.filter_map(owes).collect()
    }

    /// The royalty on what usually costs `worth`.
    pub fn on(self, worth: i64) -> i64 {
        permille_of(worth, self.permille)
    }

    /// Workshop `f` pays what it still holds of `coins` and the exchange can change this week; the
    /// rest is lost and never owed (R12, R14).
    pub fn pay(
        self,
        world: &mut WorldState,
        money: (&NodeTable, &SimulationConfig),
        f: usize,
        coins: i64,
    ) {
        let ends = (
            Account::Facility(f as i32),
            self.holder.account(self.nation),
        );
        let Some(route) = CoinRoute::between(world, money, ends) else {
            return;
        };
        let fill = route.pay(world, (coins, TransferKind::Royalty), Exact::AsFar);
        world.note_era(crate::agents::eras::EraPosting::Royalty {
            home: self.home,
            nation: self.nation,
            tech: self.tech,
            holder: self.holder,
            paid: fill.source,
            received: fill.destination,
            exchange_fee: fill.fee,
        });
        let year = world.get::<SimClock>().year();
        let books = &mut world.get_mut::<Research>().rights.books;
        let got = RoyaltyYear::got(fill.destination);
        if let Giver::Group(group) = self.holder {
            books.book(year, Purse::Group(group), got);
        }
        books.book(year, Purse::Nation(self.nation), got);
        if self.home >= 0 {
            let paid = RoyaltyYear::paid(fill.source);
            books.book(year, Purse::Nation(self.home), paid);
        }
    }
}

/// What an owner who uses aids counts on who owes these dues.
pub(crate) fn terms_of(dues: Option<Dues>) -> Terms {
    Terms {
        royalty_permille: dues.map_or(0, |dues| dues.permille),
        ..Terms::PLAIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLDER: Purse = Purse::Group(4);

    #[test]
    fn the_first_entry_of_a_year_turns_the_page() {
        let mut books = RoyaltyBooks::default();
        books.book(2, HOLDER, RoyaltyYear::got(100));
        books.book(2, HOLDER, RoyaltyYear { got: 1, paid: 30 });
        let second = RoyaltyYear { got: 101, paid: 30 };
        assert_eq!((books.of(2, HOLDER), second.net()), (second, 71));
        assert_eq!(books.of(2, Purse::Nation(4)), RoyaltyYear::default());
        // An entry of nothing leaves the page.
        books.book(3, HOLDER, RoyaltyYear::default());
        assert_eq!(books.year, 2);
        books.book(3, Purse::Nation(4), RoyaltyYear::paid(5));
        assert_eq!(books.of(2, HOLDER), second);
        assert_eq!(books.of(3, HOLDER), RoyaltyYear::default());
        // A year without an entry stands between them.
        books.book(5, HOLDER, RoyaltyYear::got(7));
        assert_eq!(books.of(5, HOLDER), RoyaltyYear::got(7));
        for year in [2, 3, 4, 6] {
            assert_eq!(books.of(year, HOLDER), RoyaltyYear::default(), "{year}");
        }
    }

    #[test]
    fn books_that_cannot_be_are_refused() {
        let read = |books: &RoyaltyBooks| {
            let mut w = DotNetWriter::new(Vec::new());
            books.write(&mut w);
            RoyaltyBooks::read(&mut DotNetReader::new(&w.into_inner())).ok()
        };
        let row = RoyaltyYear { got: 9, paid: 3 };
        let sound = RoyaltyBooks {
            year: 3,
            this: [(HOLDER, row), (Purse::Nation(0), row)].into(),
            last: [(HOLDER, row)].into(),
        };
        assert_eq!(read(&sound), Some(sound.clone()));
        let damage: [fn(&mut RoyaltyBooks); 4] = [
            |b| b.year = -1,
            |b| *b.this.entry(Purse::Group(-1)).or_default() = RoyaltyYear::got(1),
            |b| *b.last.entry(HOLDER).or_default() = RoyaltyYear::got(-1),
            |b| *b.last.entry(HOLDER).or_default() = RoyaltyYear::paid(-1),
        ];
        for damage in damage {
            let mut books = sound.clone();
            damage(&mut books);
            assert_eq!(read(&books), None, "{books:?}");
        }
    }
}
