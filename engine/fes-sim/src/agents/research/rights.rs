//! Who holds the right to a finished node and who else may use it (era change R10 to R13, M6).
use super::royalties::RoyaltyBooks;
use super::{read_count, Giver, Research, ResearchTree, Use};
use crate::agents::columns::{read_col, write_col, Elem};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::Services;
use crate::economy::metals_math::permille_of;
use crate::world::WorldState;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::research::TechId;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// A nation and a node.
type Key = (i32, TechId);

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Right {
    pub holder: Giver,
    /// Nobody else there may take up what the node opens. Only a group keeps its right.
    pub kept: bool,
    /// The turn it ends.
    pub until: i32,
    /// Who gave a tenth or more of the points: the holder first of all. They pay nothing.
    pub free: Vec<Giver>,
}

impl Right {
    pub(super) fn is_free_for(&self, group: i32) -> bool {
        self.free.contains(&Giver::Group(group))
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.holder.put(w);
        self.kept.put(w);
        self.until.put(w);
        write_col(w, &self.free);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let mut right = Self {
            holder: Giver::get(r)?,
            kept: bool::get(r)?,
            until: i32::get(r)?,
            free: Vec::new(),
        };
        crate::agents::columns::read_list(r, &mut right.free)?;
        right
            .is_sound()
            .then_some(right)
            .ok_or(IoError::InvalidLength)
    }

    fn is_sound(&self) -> bool {
        let is_groups = self.holder != Giver::State;
        self.until > 0
            && (is_groups || !self.kept)
            && (!is_groups || self.free.contains(&self.holder))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rights {
    pub rows: BTreeMap<Key, Right>,
    /// By node: it is free somewhere, so whoever has not finished it gets a part of it every year.
    pub gifts: Vec<bool>,
    pub books: RoyaltyBooks,
    /// By group and node: the nation whose right it bought the use of (R14).
    pub abroad: BTreeMap<(i32, TechId), i32>,
}

impl Rights {
    pub(super) fn at_start(techs: usize) -> Self {
        Self {
            rows: BTreeMap::new(),
            gifts: vec![false; techs],
            books: RoyaltyBooks::default(),
            abroad: BTreeMap::new(),
        }
    }

    /// The largest giver of the node just finished in `nation` holds the right to it for
    /// `right_years` (R10). Where nobody gave a tenth it is free at once.
    pub(crate) fn begin(
        world: &mut WorldState,
        services: &Services,
        nation: i32,
        tech: TechId,
        turn: i32,
    ) {
        let (db, rules) = (&services.database, &services.database.config.research);
        let needs = i128::from(db.techs()[usize::from(tech)].points);
        let is_enough =
            |part: i64| i128::from(part) * 1000 >= needs * i128::from(rules.free_share_permille);
        let research = world.get_mut::<Research>();
        let givers = &research.tree.bar(nation, tech).givers;
        let free = givers.iter().filter(|(_, &part)| is_enough(part));
        let largest = free
            .clone()
            .max_by_key(|&(giver, part)| (part, Reverse(giver)));
        let Some((&holder, _)) = largest else {
            research.set_free(nation, tech);
            return;
        };
        let right = Right {
            holder,
            kept: holder != Giver::State,
            until: turn + rules.right_years * WEEKS_PER_YEAR,
            free: free.map(|(&giver, _)| giver).collect(),
        };
        research.rights.rows.insert((nation, tech), right);
    }

    /// Whether everybody in `nation` uses the finished node free of charge (M6).
    pub fn over(&self, tree: &ResearchTree, nation: i32, tech: TechId) -> bool {
        tree.finished(nation, tech) && !self.rows.contains_key(&(nation, tech))
    }

    /// Whom a workshop of `group` in `nation` that runs the method of `tech` pays, whether the
    /// right is kept or not: the nation whose right it is, and its holder.
    pub(crate) fn owed_to(&self, group: i32, nation: i32, tech: TechId) -> Option<(i32, Giver)> {
        let right = self.rows.get(&(nation, tech))?;
        (!right.is_free_for(group)).then_some((nation, right.holder))
    }

    /// On what terms `group` may take up the finished node in `nation`; `None` while another keeps
    /// it, unless it `is_never_shut_out`.
    pub(super) fn opens(
        &self,
        (group, is_never_shut_out): (i32, bool),
        nation: i32,
        tech: TechId,
    ) -> Option<Use> {
        let Some((of, _)) = self.owed_to(group, nation, tech) else {
            return Some(Use::Free);
        };
        let is_kept = self.rows[&(nation, tech)].kept;
        (!is_kept || is_never_shut_out).then_some(Use::Royalty { nation: of })
    }

    /// Everybody in `nation` may use the node from now on. False when that was so already.
    pub(crate) fn sell(&mut self, nation: i32, tech: TechId) -> bool {
        let right = self.rows.get_mut(&(nation, tech));
        right.is_some_and(|right| std::mem::replace(&mut right.kept, false))
    }

    /// The group that keeps the right to the node in `nation`.
    pub(crate) fn keeper(&self, nation: i32, tech: TechId) -> Option<i32> {
        match self.rows.get(&(nation, tech))? {
            Right {
                holder: Giver::Group(group),
                kept: true,
                ..
            } => Some(*group),
            _ => None,
        }
    }

    /// The nation whose right a workshop works by that came to `group`, which has no use of its
    /// own (R12): one it uses free of charge, else the first that sells.
    pub(super) fn right_taken_over(&self, group: i32, tech: TechId) -> Option<i32> {
        let rows = self.rows.iter().filter(|((_, of), _)| *of == tech);
        let open = rows.filter(|(_, right)| !right.kept || right.is_free_for(group));
        let first = open.min_by_key(|(&(nation, _), right)| (!right.is_free_for(group), nation));
        first.map(|(&(nation, _), _)| nation)
    }

    /// The rights of `group` go to the state until their end (R13), and the uses it bought end.
    pub(super) fn forget_group(&mut self, group: i32) {
        self.abroad.retain(|&(buyer, _), _| buyer != group);
        let gone = Giver::Group(group);
        for right in self.rows.values_mut() {
            right.free.retain(|&giver| giver != gone);
            if right.holder == gone {
                (right.holder, right.kept) = (Giver::State, false);
            }
        }
    }

    /// Whether every right, and every use bought abroad, is one to a node that is finished there,
    /// of one of `groups`.
    pub(super) fn is_sound(&self, tree: &ResearchTree, groups: i32) -> bool {
        let nations = tree.nations();
        let is_group = |giver: &Giver| match *giver {
            Giver::Group(group) => group < groups,
            Giver::State => true,
        };
        let is_right = |(&(nation, tech), right): (&Key, &Right)| {
            (0..nations).contains(&nation)
                && usize::from(tech) < self.gifts.len()
                && tree.finished(nation, tech)
                && is_group(&right.holder)
                && right.free.iter().all(is_group)
        };
        let is_purse = |purse: &super::Purse| match *purse {
            super::Purse::Group(group) => group < groups,
            super::Purse::Nation(nation) => nation < nations,
        };
        let is_use = |(&(group, tech), &nation): (&(i32, TechId), &i32)| {
            (0..groups).contains(&group)
                && (0..nations).contains(&nation)
                && usize::from(tech) < self.gifts.len()
                && tree.finished(nation, tech)
        };
        self.rows.iter().all(is_right)
            && self.books.purses().all(is_purse)
            && self.abroad.iter().all(is_use)
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        (self.rows.len() as i32).put(w);
        for (&(nation, tech), right) in &self.rows {
            nation.put(w);
            tech.put(w);
            right.write(w);
        }
        write_col(w, &self.gifts);
        self.books.write(w);
        (self.abroad.len() as i32).put(w);
        for (&(group, tech), &nation) in &self.abroad {
            group.put(w);
            tech.put(w);
            nation.put(w);
        }
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        self.rows.clear();
        for _ in 0..read_count(r)? {
            let key = (i32::get(r)?, TechId::get(r)?);
            if self.rows.insert(key, Right::read(r)?).is_some() {
                return Err(IoError::InvalidLength);
            }
        }
        read_col(r, &mut self.gifts)?;
        self.books = RoyaltyBooks::read(r)?;
        self.abroad.clear();
        for _ in 0..read_count(r)? {
            let key = (i32::get(r)?, TechId::get(r)?);
            if self.abroad.insert(key, i32::get(r)?).is_some() {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(())
    }
}

impl Research {
    /// The node belongs to nobody in `nation`, and whoever has not finished it gets a part of it
    /// every year. Who gave for it is of no more use.
    fn set_free(&mut self, nation: i32, tech: TechId) {
        self.rights.rows.remove(&(nation, tech));
        self.rights.gifts[usize::from(tech)] = true;
        self.tree.forget_givers(nation, tech);
    }

    /// Ends the rights whose time is over.
    pub(super) fn end_rights(&mut self, turn: i32) {
        let rows = self.rights.rows.iter();
        let over = rows.filter(|(_, right)| right.until <= turn);
        let over: Vec<Key> = over.map(|(&key, _)| key).collect();
        over.into_iter()
            .for_each(|(nation, tech)| self.set_free(nation, tech));
    }

    /// The part of a year of what is free elsewhere, to every nation that has not finished it, in
    /// nobody's name (R13).
    pub(super) fn give_gifts(&mut self, db: &GameDatabase) {
        let techs = db.techs().iter().enumerate();
        for (tech, node) in techs.filter(|&(tech, _)| self.rights.gifts[tech]) {
            let part = permille_of(node.points, db.config.research.gift_permille);
            let tech = tech as TechId;
            let nations = 0..self.tree.nations();
            let behind = nations.filter(|&nation| !self.tree.finished(nation, tech));
            for nation in behind.collect::<Vec<_>>() {
                self.tree.gift(nation, tech, part);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_that_cannot_be_is_refused() {
        let read = |right: &Right| {
            let mut w = DotNetWriter::new(Vec::new());
            right.write(&mut w);
            Right::read(&mut DotNetReader::new(&w.into_inner())).ok()
        };
        let (holder, other) = (Giver::Group(3), Giver::Group(5));
        let patent = Right {
            holder,
            kept: true,
            until: 260,
            free: vec![holder, Giver::State],
        };
        let states = Right {
            holder: Giver::State,
            kept: false,
            free: vec![other],
            ..patent.clone()
        };
        for right in [&patent, &states] {
            assert_eq!(read(right).as_ref(), Some(right));
        }
        type Damage = fn(&mut Right);
        let damage: [(&Right, Damage); 4] = [
            (&patent, |right| right.until = 0),
            (&patent, |right| right.free.clear()),
            (&patent, |right| right.free.push(Giver::Group(-7))),
            (&states, |right| right.kept = true),
        ];
        for (sound, damage) in damage {
            let mut right = sound.clone();
            damage(&mut right);
            assert_eq!(read(&right), None, "{right:?}");
        }
    }
}
