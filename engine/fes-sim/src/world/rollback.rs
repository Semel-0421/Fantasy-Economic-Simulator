//! Rollback points that copy a component's section the first time it is written after the point
//! opened. A point that is never rewound costs only the sections its region wrote. A component
//! with a typed undo for the point's region copies only the parts that region writes.
#[cfg(feature = "testing")]
use super::Component;
use super::WorldState;
use crate::probe::Counter;
use crate::SimError;
use fes_save::RawSection;
use std::any::Any;
use std::borrow::Cow;
use std::sync::Arc;

/// What the region guarded by a rollback point may write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackRegion {
    /// Anything: every written section is copied whole.
    Any,
    /// One company's closing settlement, up to the title transfer.
    Settlement,
}

/// A component's typed copy of the parts a region writes, taken in place of its section.
pub trait PartialUndo: Send + Sync {
    /// Bytes held for the undo.
    fn bytes(&self, component: &dyn Any) -> u64;
    /// Puts `component` back as it was when the undo began. The undo ends.
    fn undo(&self, component: &mut dyn Any);
    /// Ends the undo and keeps `component` as it is.
    fn release(&self, component: &mut dyn Any);
    /// A copy of `component` as the undo would leave it.
    #[cfg(feature = "testing")]
    fn undone(&self, component: &dyn Any) -> Box<dyn Component>;
}

struct Parts {
    undo: Box<dyn PartialUndo>,
    /// The section the earlier rollback point copied whole.
    #[cfg(feature = "testing")]
    whole: RawSection,
}

enum Copied {
    Section(Arc<RawSection>),
    Parts(Parts),
}

struct Point {
    region: RollbackRegion,
    copies: Vec<Option<Copied>>,
    /// Typed undos a rewind already used.
    used: RollbackCost,
}

/// Open rollback points, outermost first. An inner point's copies are a subset of every outer one.
#[derive(Default)]
pub(super) struct RollbackPoints(Vec<Point>);

/// What a closed rollback point had copied.
#[derive(Clone, Copy, Default)]
pub(crate) struct RollbackCost {
    pub(crate) sections: u64,
    pub(crate) bytes: u64,
}

impl RollbackCost {
    fn add(&mut self, bytes: u64) {
        self.sections += 1;
        self.bytes += bytes;
    }
}

impl WorldState {
    /// Opens a rollback point and returns its depth. Points close innermost first, and no point
    /// opens inside a region narrower than `Any`.
    pub(crate) fn open_rollback(&mut self, region: RollbackRegion) -> usize {
        let points = &mut self.rollback.0;
        assert!(
            points
                .last()
                .is_none_or(|point| point.region == RollbackRegion::Any),
            "a typed undo belongs to the innermost point"
        );
        points.push(Point {
            region,
            copies: (0..self.components.len()).map(|_| None).collect(),
            used: RollbackCost::default(),
        });
        points.len()
    }

    pub(crate) fn close_rollback(&mut self, depth: usize) -> RollbackCost {
        assert_eq!(depth, self.rollback.0.len(), "rollback points nest");
        let point = self.rollback.0.pop().expect("an open rollback point");
        let mut cost = point.used;
        for (index, copy) in point.copies.into_iter().enumerate() {
            match copy {
                // A copy shared with an outer point is counted when that point closes.
                Some(Copied::Section(copy)) if Arc::strong_count(&copy) == 1 => {
                    let bytes = copy.bytes.len() as u64;
                    self.probe().count(Counter::copied_bytes(&copy.key), bytes);
                    cost.add(bytes);
                }
                Some(Copied::Parts(parts)) => {
                    #[cfg(feature = "testing")]
                    self.assert_undoes(index, &parts);
                    let bytes = self.undo_bytes(index, &parts);
                    parts.undo.release(self.components[index].as_mut());
                    cost.add(bytes);
                }
                _ => {}
            }
        }
        cost
    }

    fn undo_bytes(&self, index: usize, parts: &Parts) -> u64 {
        let component = self.components[index].as_ref();
        let bytes = parts.undo.bytes(component);
        let probe = self.probe();
        probe.count(Counter::CheckpointUndos, 1);
        probe.count(Counter::CheckpointUndoBytes, bytes);
        probe.count(Counter::copied_bytes(component.key()), bytes);
        bytes
    }

    /// A typed undo must leave the section the earlier rollback point copied whole: a part it
    /// does not cover was written otherwise.
    #[cfg(feature = "testing")]
    fn assert_undoes(&self, index: usize, parts: &Parts) {
        let undone = parts.undo.undone(self.components[index].as_ref());
        assert!(
            self.section_of(undone.as_ref()) == parts.whole,
            "{} changed outside its typed undo",
            parts.whole.key
        );
    }

    /// Whether the point at `depth` copied the section before a write.
    #[cfg(feature = "testing")]
    pub(crate) fn rollback_copied(&self, depth: usize, key: &str) -> bool {
        self.by_key
            .get(key)
            .is_some_and(|&index| self.rollback.0[depth - 1].copies[index].is_some())
    }

    /// Whether the innermost point holds a typed undo of the section in place of a copy.
    #[cfg(test)]
    pub(crate) fn rollback_undoes(&self, key: &str) -> bool {
        let point = self.rollback.0.last().expect("an open rollback point");
        matches!(point.copies[self.by_key[key]], Some(Copied::Parts(_)))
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

    fn copied(&self, index: usize) -> bool {
        let point = self.rollback.0.last();
        point.is_some_and(|point| point.copies[index].is_some())
    }

    #[cold]
    fn copy_for_rollback(&mut self, index: usize) {
        if self.copied(index) {
            return;
        }
        let mark = self.probe().timer();
        // The contracts section carries the cargo titles, so it is copied before cargo changes.
        let titles = (self.components[index].key() == "agents.cargo")
            .then(|| self.by_key.get("agents.contracts").copied())
            .flatten();
        for index in titles.into_iter().chain([index]) {
            if !self.copied(index) {
                self.copy_section(index);
            }
        }
        self.probe().stop("open_quarter/checkpoint_capture", mark);
    }

    /// The innermost point takes the component's typed undo of its region when there is one.
    /// Every other point without a copy shares one copy of the section.
    fn copy_section(&mut self, index: usize) {
        let innermost = self.rollback.0.len() - 1;
        let region = self.rollback.0[innermost].region;
        #[cfg(feature = "testing")]
        let whole = (region != RollbackRegion::Any).then(|| self.section(index));
        let undo = self.components[index].begin_undo(region);
        let whole_points = innermost + usize::from(undo.is_none());
        let uncopied = |point: &Point| point.copies[index].is_none();
        if self.rollback.0[..whole_points].iter().any(uncopied) {
            let section = Arc::new(self.section(index));
            for point in &mut self.rollback.0[..whole_points] {
                point.copies[index].get_or_insert_with(|| Copied::Section(Arc::clone(&section)));
            }
        }
        if let Some(undo) = undo {
            self.rollback.0[innermost].copies[index] = Some(Copied::Parts(Parts {
                undo,
                #[cfg(feature = "testing")]
                whole: whole.expect("a typed undo has a region"),
            }));
        }
    }

    /// Applies the typed undos of the innermost point. A later write starts a new one.
    fn undo_parts(&mut self) {
        for index in 0..self.components.len() {
            let point = self.rollback.0.last_mut().expect("an open rollback point");
            let Some(Copied::Parts(_)) = &point.copies[index] else {
                continue;
            };
            let Some(Copied::Parts(parts)) = point.copies[index].take() else {
                unreachable!()
            };
            let bytes = self.undo_bytes(index, &parts);
            parts.undo.undo(self.components[index].as_mut());
            #[cfg(feature = "testing")]
            assert!(
                self.section(index) == parts.whole,
                "{} changed outside its typed undo",
                parts.whole.key
            );
            let point = self.rollback.0.last_mut().expect("an open rollback point");
            point.used.add(bytes);
        }
    }

    /// Reloads every component as it was when the innermost point opened: copied sections from
    /// their copies, the unwritten and the undone ones from their own current bytes. The point
    /// stays open.
    pub(crate) fn rewind(&mut self, depth: usize) -> Result<(), SimError> {
        assert_eq!(depth, self.rollback.0.len(), "rollback points nest");
        self.undo_parts();
        let copies: Vec<_> = self.rollback.0[depth - 1]
            .copies
            .iter()
            .map(|copy| match copy {
                Some(Copied::Section(copy)) => Some(Arc::clone(copy)),
                _ => None,
            })
            .collect();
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
