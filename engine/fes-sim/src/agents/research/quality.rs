//! An owner's quality follows it from one workshop to the next (R15, R16).
use super::{read_count, ResearchTree};
use crate::agents::columns::Elem;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::research::TechId;
use std::collections::BTreeMap;

/// The save needs only the points. Both the scale and the leaders can be recovered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualityLevels {
    pub points: BTreeMap<(i32, i32), i64>,
    pub best: Vec<i32>,
    step: i64,
    per_step: i64,
}

impl QualityLevels {
    pub(super) fn at_start(db: &GameDatabase) -> Self {
        let rules = &db.config.research;
        Self {
            points: BTreeMap::new(),
            best: vec![0; db.categories.len()],
            step: rules.quality_step_permille,
            per_step: rules.quality_points,
        }
    }

    fn level(&self, points: i64) -> i64 {
        (i128::from(points) * i128::from(self.step) / i128::from(self.per_step)) as i64
    }

    pub fn permille(&self, group: i32, trade: i32) -> i64 {
        self.points
            .get(&(group, trade))
            .map_or(0, |&p| self.level(p))
    }

    fn steps(db: &GameDatabase, tree: &ResearchTree, nation: i32, trade: i32) -> i64 {
        if !(0..tree.nations()).contains(&nation)
            || trade as usize >= db.categories.len()
            || db.config.research.quality_step_permille == 0
        {
            return 0;
        }
        let nodes = db
            .techs()
            .iter()
            .enumerate()
            .filter(|(i, t)| t.trade == trade && tree.finished(nation, *i as TechId));
        1 + nodes.count() as i64
    }

    pub fn limit(db: &GameDatabase, tree: &ResearchTree, nation: i32, trade: i32) -> i64 {
        Self::steps(db, tree, nation, trade) * db.config.research.quality_step_permille
    }

    pub(super) fn cap(db: &GameDatabase, tree: &ResearchTree, nation: i32, trade: i32) -> i64 {
        Self::steps(db, tree, nation, trade).saturating_mul(db.config.research.quality_points)
    }

    pub(crate) fn can_learn(
        &self,
        db: &GameDatabase,
        tree: &ResearchTree,
        owner: (i32, i32),
        trade: i32,
    ) -> bool {
        self.missing(db, tree, owner, trade) > 0
    }

    pub(super) fn missing(
        &self,
        db: &GameDatabase,
        tree: &ResearchTree,
        (group, nation): (i32, i32),
        trade: i32,
    ) -> i64 {
        let cap = Self::cap(db, tree, nation, trade);
        (cap - self.points.get(&(group, trade)).copied().unwrap_or(0)).max(0)
    }

    /// Apply catch-up to this week's work, including the last week's extra.
    pub(crate) fn learn(
        &mut self,
        db: &GameDatabase,
        tree: &ResearchTree,
        owner: (i32, i32),
        trade: i32,
        points: i64,
    ) -> bool {
        let missing = self.missing(db, tree, owner, trade);
        if missing == 0 {
            return true;
        }
        let (group, _) = owner;
        let best = i64::from(self.best[trade as usize]);
        let own = self.permille(group, trade);
        let extra = i128::from(points) * i128::from((best - own).max(0)) / i128::from(best.max(1));
        let given = points.saturating_add(extra as i64).min(missing);
        if given > 0 {
            *self.points.entry((group, trade)).or_default() += given;
            self.best[trade as usize] = best.max(self.permille(group, trade)) as i32;
        }
        given == missing
    }

    fn rank(&mut self) {
        self.best.fill(0);
        for (&(_, trade), &points) in &self.points {
            let level = self.level(points) as i32;
            self.best[trade as usize] = self.best[trade as usize].max(level);
        }
    }

    pub(super) fn forget(&mut self, group: i32) {
        let before = self.points.len();
        self.points.retain(|&(g, _), _| g != group);
        if before != self.points.len() {
            self.rank();
        }
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        (self.points.len() as i32).put(w);
        for (&(group, trade), &points) in &self.points {
            group.put(w);
            trade.put(w);
            points.put(w);
        }
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        self.points.clear();
        for _ in 0..read_count(r)? {
            let key = (i32::get(r)?, i32::get(r)?);
            let points = i64::get(r)?;
            if key.0 < 0
                || key.1 as usize >= self.best.len()
                || points <= 0
                || self.points.insert(key, points).is_some()
            {
                return Err(IoError::InvalidLength);
            }
        }
        self.rank();
        Ok(())
    }
}
