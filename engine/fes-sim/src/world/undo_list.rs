//! A list that takes back its appends and removals since a mark without having been copied.
use std::ops::Deref;

/// Entries change only by `push` and `retain`. While marked, a `retain` keeps what it removes.
#[derive(Clone, Debug)]
pub(crate) struct UndoList<T> {
    items: Vec<T>,
    mark: Option<Mark<T>>,
}

#[derive(Clone, Debug)]
struct Mark<T> {
    len: usize,
    removals: Vec<Removal<T>>,
}

/// One `retain`: the length it found and each entry it removed with its position then.
#[derive(Clone, Debug)]
struct Removal<T> {
    len: usize,
    removed: Vec<(usize, T)>,
}

#[cfg(feature = "probe")]
impl<T> UndoList<T> {
    pub(crate) fn capacity(&self) -> usize {
        self.items.capacity()
    }
}

impl<T> Default for UndoList<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl<T> From<Vec<T>> for UndoList<T> {
    fn from(items: Vec<T>) -> Self {
        Self { items, mark: None }
    }
}

impl<T> Deref for UndoList<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.items
    }
}

impl<T: PartialEq> PartialEq for UndoList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<T: Eq> Eq for UndoList<T> {}

impl<T> UndoList<T> {
    pub(crate) fn push(&mut self, item: T) {
        self.items.push(item);
    }

    /// Keeps the entries `keep` accepts, asking once for each in order as `Vec::retain` does.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let Some(mark) = &mut self.mark else {
            return self.items.retain(keep);
        };
        let len = self.items.len();
        let mut position = 0;
        let mut positions = Vec::new();
        let removed: Vec<T> = self
            .items
            .extract_if(.., |item| {
                let removed = !keep(item);
                if removed {
                    positions.push(position);
                }
                position += 1;
                removed
            })
            .collect();
        if !removed.is_empty() {
            let removed = positions.into_iter().zip(removed).collect();
            mark.removals.push(Removal { len, removed });
        }
    }

    /// Starts remembering what leaves the list.
    pub(crate) fn mark(&mut self) {
        assert!(self.mark.is_none(), "one mark at a time");
        let len = self.items.len();
        self.mark = Some(Mark {
            len,
            removals: Vec::new(),
        });
    }

    /// Entries held for the mark.
    pub(crate) fn held(&self) -> usize {
        let removals = self.mark.iter().flat_map(|mark| &mark.removals);
        removals.map(|removal| removal.removed.len()).sum()
    }

    /// Drops the mark and keeps the list as it is.
    pub(crate) fn release(&mut self) {
        self.mark = None;
    }

    /// Puts the list back as it was at the mark and drops the mark.
    pub(crate) fn undo(&mut self) {
        let mark = self.mark.take().expect("a marked list");
        for removal in mark.removals.into_iter().rev() {
            self.items.truncate(removal.len - removal.removed.len());
            let mut kept = std::mem::take(&mut self.items).into_iter();
            let mut removed = removal.removed.into_iter().peekable();
            self.items = (0..removal.len)
                .map(
                    |position| match removed.next_if(|&(at, _)| at == position) {
                        Some((_, item)) => item,
                        None => kept.next().expect("an entry the removal kept"),
                    },
                )
                .collect();
        }
        self.items.truncate(mark.len);
    }
}

#[cfg(test)]
mod tests {
    use super::UndoList;

    #[test]
    fn undo_takes_back_appends_and_removals_in_any_order() {
        let mut list = UndoList::from(vec![1, 2, 3, 4, 5, 6]);
        list.retain(|&item| item != 2);
        let start = list.to_vec();
        list.mark();
        list.push(7);
        list.retain(|&item| item % 3 != 0);
        list.push(8);
        list.retain(|_| true);
        list.retain(|&item| item != 1 && item != 8);
        list.push(9);
        assert_eq!(list.to_vec(), [4, 5, 7, 9]);
        assert_eq!(list.held(), 4);
        let mut kept = list.clone();
        list.undo();
        assert_eq!(list.to_vec(), start);
        assert_eq!(list.held(), 0);

        kept.release();
        assert_eq!(kept.to_vec(), [4, 5, 7, 9]);
        kept.mark();
        kept.undo();
        assert_eq!(kept.to_vec(), [4, 5, 7, 9]);
    }

    #[test]
    fn a_marked_retain_asks_for_each_entry_once_in_order() {
        let mut list = UndoList::from(vec![10, 11, 12, 13]);
        list.mark();
        let mut asked = Vec::new();
        list.retain(|&item| {
            asked.push(item);
            item % 2 == 1
        });
        assert_eq!(asked, [10, 11, 12, 13]);
        assert_eq!(list.to_vec(), [11, 13]);
    }
}
