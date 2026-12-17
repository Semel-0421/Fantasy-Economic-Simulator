//! Rollback points that copy a component's section the first time it is written after the point
//! opened. A point that is never rewound costs only the sections its region wrote.
use super::WorldState;
use crate::SimError;
use fes_save::RawSection;
use std::borrow::Cow;
use std::sync::Arc;

type Copies = Vec<Option<Arc<RawSection>>>;

/// Open rollback points, outermost first. An inner point's copies are a subset of every outer one.
#[derive(Default)]
pub(super) struct RollbackPoints(Vec<Copies>);

/// What a closed rollback point had copied.
#[derive(Clone, Copy, Default)]
pub(crate) struct RollbackCost {
    pub(crate) sections: u64,
    pub(crate) bytes: u64,
}

impl WorldState {
    /// Opens a rollback point and returns its depth. Points close innermost first.
    pub(crate) fn open_rollback(&mut self) -> usize {
        self.rollback.0.push(vec![None; self.components.len()]);
        self.rollback.0.len()
    }

    pub(crate) fn close_rollback(&mut self, depth: usize) -> RollbackCost {
        assert_eq!(depth, self.rollback.0.len(), "rollback points nest");
        let copies = self.rollback.0.pop().expect("an open rollback point");
        // A copy shared with an outer point is counted when that point closes.
        copies
            .iter()
            .flatten()
            .filter(|copy| Arc::strong_count(copy) == 1)
            .fold(RollbackCost::default(), |cost, copy| RollbackCost {
                sections: cost.sections + 1,
                bytes: cost.bytes + copy.bytes.len() as u64,
            })
    }

    /// Whether the point at `depth` copied the section before a write.
    #[cfg(feature = "testing")]
    pub(crate) fn rollback_copied(&self, depth: usize, key: &str) -> bool {
        self.by_key
            .get(key)
            .is_some_and(|&index| self.rollback.0[depth - 1][index].is_some())
    }

    /// Reads every section without copying for the open points: the earlier whole-world restore.
    #[cfg(feature = "testing")]
    pub(crate) fn reload_whole(&mut self, sections: &[RawSection]) -> Result<(), SimError> {
        self.read_unrecorded(sections)
    }

    /// A reload to an open point's own start leaves nothing new to copy.
    fn read_unrecorded<B: AsRef<[u8]>>(
        &mut self,
        sections: &[RawSection<B>],
    ) -> Result<(), SimError> {
        let points = std::mem::take(&mut self.rollback.0);
        let loaded = self.read_sections(sections);
        self.rollback.0 = points;
        loaded
    }

    #[inline]
    pub(super) fn before_write(&mut self, index: usize) {
        if !self.rollback.0.is_empty() {
            self.copy_for_rollback(index);
        }
    }

    #[cold]
    fn copy_for_rollback(&mut self, index: usize) {
        let copied = |world: &Self, index: usize| {
            world
                .rollback
                .0
                .last()
                .is_some_and(|point| point[index].is_some())
        };
        if copied(self, index) {
            return;
        }
        let mark = self.probe().timer();
        // The contracts section carries the cargo titles, so it is copied before cargo changes.
        let titles = (self.components[index].key() == "agents.cargo")
            .then(|| self.by_key.get("agents.contracts").copied())
            .flatten();
        for index in titles.into_iter().chain([index]) {
            if copied(self, index) {
                continue;
            }
            let section = Arc::new(self.section(index));
            for point in &mut self.rollback.0 {
                point[index].get_or_insert_with(|| Arc::clone(&section));
            }
        }
        self.probe().stop("open_quarter/checkpoint_capture", mark);
    }

    /// Reloads every component as it was when the innermost point opened: copied sections from
    /// their copies, the unwritten ones from their own current bytes. The point stays open.
    pub(crate) fn rewind(&mut self, depth: usize) -> Result<(), SimError> {
        assert_eq!(depth, self.rollback.0.len(), "rollback points nest");
        let copies = self.rollback.0[depth - 1].clone();
        let mut sections: Vec<RawSection<Cow<[u8]>>> = copies
            .iter()
            .enumerate()
            .map(|(index, copy)| match copy {
                Some(copy) => RawSection {
                    key: copy.key.clone(),
                    version: copy.version,
                    bytes: Cow::Borrowed(copy.bytes.as_slice()),
                },
                None => {
                    let section = self.section(index);
                    RawSection {
                        key: section.key,
                        version: section.version,
                        bytes: Cow::Owned(section.bytes),
                    }
                }
            })
            .collect();
        sections.sort_by(|a, b| a.key.encode_utf16().cmp(b.key.encode_utf16()));
        self.read_unrecorded(&sections)
    }
}
