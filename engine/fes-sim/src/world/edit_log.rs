//! Values edited in place since a mark, kept so a closing settlement is undone without a copy of
//! the section they belong to.
use super::{Component, PartialUndo, RollbackRegion};
use std::any::Any;
use std::marker::PhantomData;
use std::mem::size_of;

/// While marked, each replaced value with its place, oldest first. A log is no part of its
/// owner's state: any two logs are equal.
#[derive(Clone, Debug)]
pub(crate) struct EditLog<P, V>(Option<Vec<(P, V)>>);

impl<P, V> Default for EditLog<P, V> {
    fn default() -> Self {
        Self(None)
    }
}

impl<P, V> PartialEq for EditLog<P, V> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<P, V> Eq for EditLog<P, V> {}

impl<P, V: Copy + PartialEq> EditLog<P, V> {
    fn mark(&mut self) {
        assert!(self.0.is_none(), "one mark at a time");
        self.0 = Some(Vec::new());
    }

    /// Keeps `value`, which a write at `place` is about to replace.
    pub(crate) fn keep(&mut self, place: P, value: V) {
        if let Some(kept) = &mut self.0 {
            kept.push((place, value));
        }
    }

    /// Runs `edit` on the value at `place` and keeps what it replaced.
    pub(crate) fn edit(&mut self, place: P, value: &mut V, edit: impl FnOnce(&mut V)) {
        let old = *value;
        edit(value);
        if *value != old {
            self.keep(place, old);
        }
    }

    fn held(&self) -> usize {
        self.0.as_ref().map_or(0, Vec::len)
    }
}

/// A component whose every write in a closing settlement goes through its edit log.
pub(crate) trait SettlementEdits: Component + Clone {
    type Place: Copy + Send + Sync + 'static;
    type Value: Copy + PartialEq + Send + Sync + 'static;

    fn edit_log(&self) -> &EditLog<Self::Place, Self::Value>;
    fn edit_log_mut(&mut self) -> &mut EditLog<Self::Place, Self::Value>;
    /// The logged value at `place`, which no settlement moves.
    fn edited_mut(&mut self, place: Self::Place) -> &mut Self::Value;
}

/// The typed undo of a closing settlement for a component that logs its edits.
pub(crate) struct EditUndo<C>(PhantomData<fn(C)>);

impl<C: SettlementEdits> EditUndo<C> {
    /// Marks the log for a closing settlement. Any other region has the section copied whole.
    pub(crate) fn begin(component: &mut C, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        (region == RollbackRegion::Settlement).then(|| {
            component.edit_log_mut().mark();
            Box::new(Self(PhantomData)) as Box<dyn PartialUndo>
        })
    }

    fn apply(component: &mut C) {
        let kept = component.edit_log_mut().0.take().expect("a marked log");
        for (place, value) in kept.into_iter().rev() {
            *component.edited_mut(place) = value;
        }
    }
}

fn of<C: SettlementEdits>(component: &dyn Any) -> &C {
    component.downcast_ref().expect("the logging component")
}

fn of_mut<C: SettlementEdits>(component: &mut dyn Any) -> &mut C {
    component.downcast_mut().expect("the logging component")
}

impl<C: SettlementEdits> PartialUndo for EditUndo<C> {
    fn bytes(&self, component: &dyn Any) -> u64 {
        (of::<C>(component).edit_log().held() * size_of::<(C::Place, C::Value)>()) as u64
    }

    fn undo(&self, component: &mut dyn Any) {
        Self::apply(of_mut(component));
    }

    fn release(&self, component: &mut dyn Any) {
        of_mut::<C>(component).edit_log_mut().0 = None;
    }

    #[cfg(feature = "testing")]
    fn undone(&self, component: &dyn Any) -> Box<dyn Component> {
        let mut undone = of::<C>(component).clone();
        Self::apply(&mut undone);
        Box::new(undone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::HouseholdCash;

    #[test]
    fn the_undo_puts_back_each_replaced_value_and_a_release_keeps_the_edits() {
        let mut cash = HouseholdCash::new(3, 0);
        cash.cash = vec![5, 6, 7];
        assert!(EditUndo::begin(&mut cash, RollbackRegion::Any).is_none());
        *cash.balance_mut(0) = 4;
        let start = cash.clone();

        let undo = EditUndo::begin(&mut cash, RollbackRegion::Settlement).unwrap();
        *cash.balance_mut(1) += 3;
        let read = *cash.balance_mut(2);
        *cash.balance_mut(1) -= read;
        assert_eq!(cash.cash, [4, 2, 7]);
        assert_eq!(undo.bytes(&cash), 3 * 16);
        let mut kept = cash.clone();
        undo.undo(&mut cash);
        assert_eq!(cash.cash, start.cash);
        assert_eq!(undo.bytes(&cash), 0);

        undo.release(&mut kept);
        assert_eq!(kept.cash, [4, 2, 7]);
        let again = EditUndo::begin(&mut kept, RollbackRegion::Settlement).unwrap();
        again.undo(&mut kept);
        assert_eq!(kept.cash, [4, 2, 7]);
    }
}
