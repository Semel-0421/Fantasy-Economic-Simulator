//! What the workshops and the carriers of a week need to know of the names in force: what proves an
//! origin (PN3, Q-s), which goods get a seal, and what the maker of sealed goods is due (PN6).
use super::carrying::MakersPart;
use super::{seals, Name};
use crate::agents::cargo::CargoLot;
use crate::agents::facilities::FacilityTable;
use crate::agents::regional_guilds::books::GuildBooks;
use crate::agents::regional_guilds::types::{craft_style, seals_from};
use crate::agents::regional_guilds::{guild_region, GuildIndex};
use crate::context::Services;
use crate::economy::markets::LotMark;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade};
use fes_data::defs::GoodTags;
use std::collections::{BTreeMap, BTreeSet};

const NOWHERE: i32 = -1;

/// The region of every place and of every workshop that stands.
#[derive(Clone, Debug, Default)]
pub(crate) struct Origins {
    place: Vec<i32>,
    workshop: Vec<i32>,
}

impl Origins {
    fn read(world: &WorldState, nodes: &NodeTable) -> Self {
        let place: Vec<i32> = (0..nodes.count() as i32)
            .map(|node| guild_region(nodes, node))
            .collect();
        let facilities = world.get::<FacilityTable>();
        let stands = facilities.level.iter().zip(&facilities.node);
        let workshop = stands
            .map(|(&level, &node)| {
                if level > 0 {
                    place[node as usize]
                } else {
                    NOWHERE
                }
            })
            .collect();
        Self { place, workshop }
    }

    fn of_workshop(&self, facility: i32) -> i32 {
        let region = self.workshop.get(facility as usize);
        region.copied().unwrap_or(NOWHERE)
    }

    /// Goods prove where they come from only when a workshop of the region sells them itself:
    /// households and dealers also sell what comes from elsewhere.
    fn proves(&self, seller: Account, region: i32) -> bool {
        let Account::Facility(facility) = seller else {
            return false;
        };
        region != NOWHERE && self.of_workshop(facility) == region
    }
}

/// `NameLaw::proves_origin` for a single question.
pub(crate) fn proves_origin(
    world: &WorldState,
    nodes: &NodeTable,
    seller: Account,
    place: i32,
) -> bool {
    let Account::Facility(facility) = seller else {
        return false;
    };
    let facilities = world.get::<FacilityTable>();
    let home = facilities.node[facility as usize];
    let region = guild_region(nodes, place);
    region >= 0 && facilities.level[facility as usize] > 0 && guild_region(nodes, home) == region
}

/// For those who carry goods.
#[derive(Clone, Debug, Default)]
pub struct NameLaw {
    maker_permille: i64,
    origins: Origins,
    names: Vec<Name>,
}

impl NameLaw {
    pub(crate) fn read(world: &WorldState, services: &Services) -> Self {
        let books = world.try_get::<GuildBooks>();
        let nodes = services.get::<NodeTable>();
        Self {
            maker_permille: services.database.config.regional.name_maker_permille,
            origins: Origins::read(world, nodes),
            names: books.map_or_else(Vec::new, |books| books.names.clone()),
        }
    }

    /// Whether goods that `seller` sells to someone at `place` count as made in the region there.
    pub(crate) fn proves_origin(&self, seller: Account, place: i32) -> bool {
        self.origins
            .proves(seller, self.origins.place[place as usize])
    }

    /// PN6: what `payer` owes for sealed goods bought for `worth` that go from one place to another.
    /// Nothing unless they leave the region of their name, and nothing for the maker's own load.
    pub(crate) fn makers_part(
        &self,
        mark: Option<LotMark>,
        payer: Account,
        worth: i64,
        (from, to): (i32, i32),
    ) -> Option<MakersPart> {
        let mark = mark?;
        let name = self.names.get(usize::from(mark.name))?;
        let place = &self.origins.place;
        let leaves = place[from as usize] == name.region && place[to as usize] != name.region;
        if !leaves || payer == Account::Facility(mark.maker) {
            return None;
        }
        let stands = self.origins.of_workshop(mark.maker) != NOWHERE;
        let coins = i128::from(worth.max(0)) * i128::from(self.maker_permille) / 1000;
        (coins > 0).then_some(MakersPart {
            maker: if stands { mark.maker } else { -1 },
            guild: name.guild,
            coins: coins as i64,
        })
    }
}

/// The seals for a part of a batch, handed out over its lots in turn.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Seals {
    mark: Option<LotMark>,
    units: i32,
}

impl Seals {
    /// The units of `lot` without a seal, then those that get one.
    pub(crate) fn put_on(&mut self, lot: CargoLot) -> impl Iterator<Item = CargoLot> {
        let units = self.units.min(lot.units);
        self.units -= units;
        let sealed = lot.allocate(units);
        let parts = [lot.without(sealed), sealed.sealed(self.mark)];
        parts.into_iter().filter(|part| part.units > 0)
    }
}

/// For the workshops of one week: who may seal what, the origin of the batch in work, and what the
/// members of the guilds made in the better grades.
#[derive(Clone, Debug, Default)]
pub struct NameWeek {
    origins: Origins,
    /// By facility: its craft guild, -1 for none.
    guild: Vec<i32>,
    /// By guild and base good: the row of the name, and the lowest grade that gets the seal.
    held: BTreeMap<(i32, i32), (u16, QualityGrade)>,
    /// The base goods that are fuel.
    fuel: BTreeSet<i32>,
    /// By ingredient of the batch: the units of proven origin, and all.
    batch: Vec<(i64, i64)>,
    counts_line: bool,
    made: BTreeMap<(i32, i32), i64>,
}

impl NameWeek {
    pub(crate) fn read(world: &WorldState, services: &Services) -> Self {
        let Some(books) = world.try_get::<GuildBooks>() else {
            return Self::default();
        };
        let (nodes, db) = (services.get::<NodeTable>(), &*services.database);
        let guilds = GuildIndex::of(world.get());
        let member = |f| guilds.member_of(world, (nodes, db), f).unwrap_or(-1);
        let facilities = world.get::<FacilityTable>().count();
        let held = books.names.iter().enumerate();
        let held = held.filter(|(_, name)| name.is_held()).map(|(row, name)| {
            let lowest = seals_from(craft_style(world, name.guild));
            ((name.guild, name.good), (row as u16, lowest))
        });
        let fuel = db
            .goods
            .iter()
            .filter(|good| good.tags.has(GoodTags::POWER));
        Self {
            origins: Origins::read(world, nodes),
            guild: (0..facilities).map(member).collect(),
            held: held.collect(),
            fuel: fuel.map(|good| good.id.base_index()).collect(),
            ..Self::default()
        }
    }

    pub(crate) fn begin_batch(&mut self) {
        self.batch.clear();
        self.counts_line = false;
    }

    /// What is used from now on belongs to a line of `base`; fuel is no ingredient.
    pub(crate) fn begin_line(&mut self, base: i32, is_ingredient: bool) {
        self.counts_line = is_ingredient && !self.fuel.contains(&base);
        if self.counts_line {
            self.batch.push((0, 0));
        }
    }

    pub(crate) fn note_used(&mut self, units: i64, regional: bool) {
        if let Some((proven, all)) = self.batch.last_mut().filter(|_| self.counts_line) {
            *all += units;
            *proven += if regional { units } else { 0 };
        }
    }

    /// Whether what workshop `f` buys from `seller` comes from its own region.
    pub(crate) fn proves_origin(&self, seller: Account, f: usize) -> bool {
        self.origins
            .proves(seller, self.origins.of_workshop(f as i32))
    }

    /// Books `units` of the batch's output, and the seals for them.
    pub(crate) fn examine(&mut self, f: usize, good: i32, units: i32) -> Seals {
        let (good, guild) = (GoodId(good), self.guild.get(f).copied().unwrap_or(-1));
        if guild < 0 || good.grade() < QualityGrade::High || units <= 0 {
            return Seals::default();
        }
        let key = (guild, good.base_index());
        *self.made.entry(key).or_default() += i64::from(units);
        match self.held.get(&key) {
            Some(&(name, lowest)) if good.grade() >= lowest => Seals {
                mark: Some(LotMark {
                    name,
                    maker: f as i32,
                }),
                units: seals(i64::from(units), &self.batch) as i32,
            },
            _ => Seals::default(),
        }
    }

    /// What the members made, by guild and base good.
    pub(crate) fn into_made(self) -> BTreeMap<(i32, i32), i64> {
        self.made
    }
}
