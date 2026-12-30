//! `agents.buildings`: what the sites and buildings of each place do for it (building race design),
//! and who builds where an order of the board or a payment of the quarter names a site.
use super::columns::{read_col, write_col};
use super::intermediation::state::Wire;
use super::requests::{Poster, RequestBoard};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{Component, TileWorks};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::GoodId;
use std::collections::BTreeMap;

/// A site that has ordered material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orderer {
    pub place: i32,
    /// Who pays for the site.
    pub builder: Account,
    /// Its bill: base goods and units.
    pub goods: Vec<(i32, i32)>,
}

impl Orderer {
    /// The line of its bill a good belongs to, in any grade.
    pub(crate) fn line_of(&self, good: i32) -> Option<usize> {
        let base = GoodId(good).base_index();
        self.goods.iter().position(|&(line, _)| line == base)
    }
}

impl Wire for Orderer {
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.place.write(w);
        self.builder.write(w);
        self.goods.write(w);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            place: Wire::read(r)?,
            builder: Wire::read(r)?,
            goods: Wire::read(r)?,
        })
    }
}

/// Section `agents.buildings`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingState {
    /// By node: the wages that work on its sites paid this week.
    pub wages_week: Vec<i64>,
    /// By the number of the site. A row outlives its site until the books of the quarter close.
    orderers: BTreeMap<i32, Orderer>,
}

impl BuildingState {
    pub fn new(nodes: usize) -> Self {
        Self {
            wages_week: vec![0; nodes],
            orderers: BTreeMap::new(),
        }
    }

    pub fn orderer(&self, site: i32) -> Option<&Orderer> {
        self.orderers.get(&site)
    }

    pub(crate) fn orderers(&self) -> impl Iterator<Item = (i32, &Orderer)> {
        self.orderers.iter().map(|(&site, orderer)| (site, orderer))
    }

    /// Who pays for a site that has ordered.
    pub(crate) fn builder(&self, site: i32) -> Account {
        self.orderer(site).expect("a site that has ordered").builder
    }

    pub(crate) fn note_orderer(&mut self, site: i32, orderer: impl FnOnce() -> Orderer) {
        self.orderers.entry(site).or_insert_with(orderer);
    }
}

/// The books of the quarter are closed: a site that is gone and of which the board holds nothing
/// leaves its number to the next.
pub(crate) fn forget_orderers(ctx: &mut SimContext) {
    let is_closed = ctx.clock().is_quarter_end();
    let world = &mut ctx.world;
    let Some(state) = world.try_get::<BuildingState>().filter(|_| is_closed) else {
        return;
    };
    let board = world.get::<RequestBoard>();
    let works = world.try_get::<TileWorks>();
    let is_open = |id: i32| works.is_some_and(|works| works.sites().any(|(_, site)| site.id == id));
    let gone = |id: &i32| !is_open(*id) && !board.knows(Poster::Site(*id));
    let gone: Vec<i32> = state.orderers.keys().copied().filter(gone).collect();
    let state = world.get_mut::<BuildingState>();
    state.orderers.retain(|id, _| !gone.contains(id));
}

impl Component for BuildingState {
    fn key(&self) -> &'static str {
        "agents.buildings"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.wages_week);
        self.orderers.write(w);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.wages_week)?;
        self.orderers = Wire::read(r)?;
        let is_sound = self.wages_week.iter().all(|&coins| coins >= 0);
        is_sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wages_and_orderers_are_read_as_written() {
        let read = |wages_week: Vec<i64>| {
            let mut written = BuildingState {
                wages_week,
                ..BuildingState::new(2)
            };
            let orderer = |place, builder| Orderer {
                place,
                builder,
                goods: vec![(7, 50), (3, 1)],
            };
            written.note_orderer(4, || orderer(1, Account::Noble(1)));
            written.note_orderer(0, || orderer(0, Account::BankReserve(0)));
            written.note_orderer(4, || unreachable!("a row stands"));
            let mut w = DotNetWriter::new(Vec::new());
            written.write(&mut w);
            let mut read = BuildingState::new(2);
            let bytes = w.into_inner();
            let done = read.read(&mut DotNetReader::new(&bytes), 1);
            done.map(|()| read == written)
        };
        assert_eq!(read(vec![5, 0]), Ok(true));
        assert!(read(vec![5, -1]).is_err());
        assert!(read(vec![5]).is_err());
    }
}
