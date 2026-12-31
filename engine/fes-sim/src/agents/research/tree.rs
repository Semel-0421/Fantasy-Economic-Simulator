//! The research tree of every nation: what is finished, and who has given what for the rest
//! (era change R1 to R3, R6, R9).
use super::read_count;
use crate::agents::columns::{read_len, Elem};
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::research::TechId;
use std::collections::{BTreeMap, BTreeSet};

/// The turn of a node that is not finished.
const OPEN: i32 = -1;

/// The state among the givers of a save.
const STATE: i32 = -1;

/// Who gives points for a node. This order settles equal points: the lower number, the state last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Giver {
    Group(i32),
    #[default]
    State,
}

impl Giver {
    /// Where the holder of a right of `nation` is paid.
    pub(super) fn account(self, nation: i32) -> Account {
        match self {
            Self::Group(group) => Account::Group(group),
            Self::State => Account::BankReserve(nation),
        }
    }
}

impl Elem for Giver {
    const SIZE: usize = i32::SIZE;

    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        match self {
            Self::Group(group) => group.put(w),
            Self::State => STATE.put(w),
        }
    }

    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        match i32::get(r)? {
            STATE => Ok(Self::State),
            group if group >= 0 => Ok(Self::Group(group)),
            _ => Err(IoError::InvalidLength),
        }
    }
}

/// What one nation has given for one node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    /// They may run over what the node takes: whoever worked in its last week counts.
    pub points: i64,
    /// The part of each giver; the rest is in nobody's name.
    pub givers: BTreeMap<Giver, i64>,
    /// The turn it was finished, 0 for what the world starts with; -1 before.
    pub finished: i32,
}

impl Bar {
    fn is_finished(&self) -> bool {
        self.finished != OPEN
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.finished.put(w);
        self.points.put(w);
        (self.givers.len() as i32).put(w);
        for (&giver, &points) in &self.givers {
            giver.put(w);
            points.put(w);
        }
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let (finished, points) = (i32::get(r)?, i64::get(r)?);
        let mut givers = BTreeMap::new();
        let mut rest = points;
        for _ in 0..read_count(r)? {
            let (giver, part) = (Giver::get(r)?, i64::get(r)?);
            let is_sound = part > 0 && part <= rest;
            if !is_sound || givers.insert(giver, part).is_some() {
                return Err(IoError::InvalidLength);
            }
            rest -= part;
        }
        let bar = Self {
            points,
            givers,
            finished,
        };
        let is_sound = finished >= OPEN && points >= 0;
        is_sound.then_some(bar).ok_or(IoError::InvalidLength)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchTree {
    techs: usize,
    /// `[nation * techs + tech]`.
    bars: Vec<Bar>,
}

impl ResearchTree {
    /// Every nation has finished the nodes of the era in use and of those before it.
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self {
        let one = db.techs().iter().map(|tech| Bar {
            points: 0,
            givers: BTreeMap::new(),
            finished: if tech.era <= db.era() { 0 } else { OPEN },
        });
        let one: Vec<Bar> = one.collect();
        Self {
            techs: one.len(),
            bars: vec![one; nations].concat(),
        }
    }

    pub(crate) fn nations(&self) -> i32 {
        (self.bars.len() / self.techs.max(1)) as i32
    }

    fn row(&self, nation: usize) -> &[Bar] {
        &self.bars[nation * self.techs..][..self.techs]
    }

    fn of_tech(&self, tech: TechId) -> impl Iterator<Item = &Bar> {
        let nations = self.bars.chunks_exact(self.techs.max(1));
        nations.map(move |row| &row[usize::from(tech)])
    }

    pub fn bar(&self, nation: i32, tech: TechId) -> &Bar {
        &self.row(nation as usize)[usize::from(tech)]
    }

    fn bar_mut(&mut self, nation: i32, tech: TechId) -> &mut Bar {
        &mut self.bars[nation as usize * self.techs + usize::from(tech)]
    }

    /// Whether `nation` has finished the node; for -1, whether every nation has.
    pub fn finished(&self, nation: i32, tech: TechId) -> bool {
        match usize::try_from(nation) {
            Ok(nation) => self.row(nation)[usize::from(tech)].is_finished(),
            Err(_) => self.of_tech(tech).all(Bar::is_finished),
        }
    }

    pub fn somewhere(&self, tech: TechId) -> bool {
        self.of_tech(tech).any(Bar::is_finished)
    }

    /// Whether the nation has finished half the nodes of `era`; the first era has none (R3).
    pub fn entered(&self, db: &GameDatabase, nation: i32, era: u8) -> bool {
        let nodes = db.techs().iter().zip(self.row(nation as usize));
        let of_era = nodes.filter(|(tech, _)| tech.era == era);
        let (all, finished) = of_era.fold((0, 0), |(all, finished), (_, bar)| {
            (all + 1, finished + i32::from(bar.is_finished()))
        });
        era == 1 || finished * 2 >= all.max(1)
    }

    /// Whether the nation may work on the node: it has entered the era before, and finished what
    /// must come first, and not the node itself.
    pub fn open(&self, db: &GameDatabase, nation: i32, tech: TechId) -> bool {
        let node = &db.techs()[usize::from(tech)];
        !self.finished(nation, tech)
            && self.entered(db, nation, node.era - 1)
            && node.before.iter().all(|&tech| self.finished(nation, tech))
    }

    /// The points the node still takes.
    pub(super) fn missing(&self, db: &GameDatabase, nation: i32, tech: TechId) -> i64 {
        db.techs()[usize::from(tech)].points - self.bar(nation, tech).points
    }

    /// How many unfinished nodes of the nation wait for this one, directly or through others.
    pub(super) fn waiting(&self, db: &GameDatabase, nation: i32, tech: TechId) -> usize {
        let mut behind = BTreeSet::from([tech]);
        loop {
            let known = behind.len();
            let techs = (0..).zip(db.techs());
            let waits = |before: &[TechId]| before.iter().any(|tech| behind.contains(tech));
            let next = techs.filter(|(_, node)| waits(&node.before));
            let next: Vec<TechId> = next.map(|(tech, _)| tech).collect();
            behind.extend(next);
            if behind.len() == known {
                break;
            }
        }
        behind.remove(&tech);
        let open = behind.iter().filter(|&&tech| !self.finished(nation, tech));
        open.count()
    }

    /// The first full bar whose turn has come, by nation. One filled by gifts may wait for it.
    pub(super) fn next_full(&self, db: &GameDatabase) -> Option<(i32, TechId)> {
        (0..self.bars.len()).find_map(|i| {
            let (nation, tech) = ((i / self.techs) as i32, i % self.techs);
            let is_full = self.bars[i].points >= db.techs()[tech].points;
            let node = (nation, tech as TechId);
            (is_full && self.open(db, node.0, node.1)).then_some(node)
        })
    }

    /// Finishes the node in `nation`; one already finished keeps its turn.
    pub(crate) fn finish(&mut self, nation: i32, tech: TechId, turn: i32) {
        let bar = self.bar_mut(nation, tech);
        if !bar.is_finished() {
            bar.finished = turn;
        }
    }

    /// What a point counts in a nation that has not finished the node, as a fraction: more by the
    /// share of the other nations that have, up to double (R9).
    fn worth(&self, tech: TechId) -> (i128, i128) {
        let others = i128::from(self.nations()) - 1;
        let ahead = self.of_tech(tech).filter(|bar| bar.is_finished()).count() as i128;
        match others {
            1.. => (others + ahead, others),
            _ => (1, 1),
        }
    }

    /// The points to work for until so many `missing` ones are there.
    pub(super) fn to_give(&self, tech: TechId, missing: i64) -> i64 {
        let (counts, of) = self.worth(tech);
        // At most `missing`: a point counts one or more.
        ((i128::from(missing) * of + counts - 1) / counts) as i64
    }

    /// The most points to work for that bring no more than `room`.
    pub(super) fn within(&self, tech: TechId, room: i64) -> i64 {
        let (counts, of) = self.worth(tech);
        (i128::from(room.max(0)) * of / counts) as i64
    }

    /// Whether `giver` would have more than any other giver if it gave all that is missing.
    pub(super) fn can_lead(&self, nation: i32, tech: TechId, giver: Giver, missing: i64) -> bool {
        let givers = &self.bar(nation, tech).givers;
        let own = givers.get(&giver).copied().unwrap_or(0);
        let mut others = givers.iter().filter(|&(&other, _)| other != giver);
        others.all(|(_, &points)| own + missing > points)
    }

    /// Points in the giver's name, more of them for those behind.
    pub fn give(&mut self, nation: i32, tech: TechId, giver: Giver, points: i64) {
        let (counts, of) = self.worth(tech);
        let points = (i128::from(points) * counts / of) as i64;
        let bar = self.bar_mut(nation, tech);
        bar.points += points;
        *bar.givers.entry(giver).or_default() += points;
    }

    /// Points in nobody's name (R13).
    pub fn gift(&mut self, nation: i32, tech: TechId, points: i64) {
        self.bar_mut(nation, tech).points += points;
    }

    /// Its points stay, in nobody's name (R6).
    pub(super) fn forget_giver(&mut self, giver: Giver) {
        for bar in &mut self.bars {
            bar.givers.remove(&giver);
        }
    }

    /// The points of the node stay, all in nobody's name.
    pub(super) fn forget_givers(&mut self, nation: i32, tech: TechId) {
        self.bar_mut(nation, tech).givers.clear();
    }

    /// The largest number of a group among the givers, -1 for none.
    pub(super) fn last_group(&self) -> i32 {
        let givers = self.bars.iter().flat_map(|bar| bar.givers.keys());
        let groups = givers.map(|&giver| match giver {
            Giver::Group(group) => group,
            Giver::State => -1,
        });
        groups.max().unwrap_or(-1)
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        (self.techs as i32).put(w);
        (self.bars.len() as i32).put(w);
        self.bars.iter().for_each(|bar| bar.write(w));
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        read_len(r, self.techs)?;
        read_len(r, self.bars.len())?;
        for bar in &mut self.bars {
            *bar = Bar::read(r)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::eras::four_eras;

    #[test]
    fn those_behind_get_more_for_their_points() {
        let db = four_eras().context().services.database.clone();
        let mut tree = ResearchTree::at_start(&db, 5);
        let giver = Giver::Group(3);
        // How many of the other four nations have it, and what the bar then holds.
        for (ahead, points) in [(0, 100), (2, 250), (4, 450)] {
            (1..=ahead).for_each(|nation| tree.finish(nation, 0, 1));
            tree.give(0, 0, giver, 100);
            let bar = tree.bar(0, 0);
            assert_eq!((bar.points, bar.givers[&giver]), (points, points));
        }
        assert_eq!(tree.to_give(0, 200), 100, "all others have it");
        let mut alone = ResearchTree::at_start(&db, 1);
        alone.give(0, 0, giver, 100);
        assert_eq!(alone.bar(0, 0).points, 100);
        assert_eq!(alone.to_give(0, 100), 100);
    }

    #[test]
    fn points_already_given_make_it_cheaper() {
        let db = four_eras().context().services.database.clone();
        let mut tree = ResearchTree::at_start(&db, 4);
        tree.finish(3, 0, 1);
        tree.gift(0, 0, 10_000);
        let missing = 25_000 - tree.bar(0, 0).points;
        assert_eq!(tree.to_give(0, missing), 11_250);
        assert_eq!(tree.to_give(0, missing + 1), 11_251, "never too few");
    }
}
