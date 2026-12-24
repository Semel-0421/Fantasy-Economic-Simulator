//! What the statistics show a year at a time (Plan 4c, spec section 6): the running totals of a
//! nation in `Credibility` and `Coinage`, kept as they stood when the year began, and what the
//! year before added to them.
use super::coinage::{Coinage, ARGEN, SOLITH};
use super::credibility::Credibility;
use crate::world::WorldState;
use std::array;

const FIGURES: usize = 11;

/// One nation's totals, or what one year added to them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct YearFigures {
    /// Emergency bills by source.
    pub bill_excess: i64,
    pub bill_granted: i64,
    pub bill_bonds: i64,
    pub bill_wallet: i64,
    pub bill_dropped: i64,
    /// Coins the nation and its crown received for metal and pieces.
    pub metal_receipts: i64,
    /// Fine units of each metal, and pieces of the two treasures.
    pub sold_solith: i64,
    pub sold_argen: i64,
    pub sold_pieces: i64,
    pub remint_gain: i64,
    pub recoin_metal: i64,
}

impl YearFigures {
    /// The totals as they stand.
    fn of(world: &WorldState, nation: usize) -> Self {
        let cred = world.get::<Credibility>();
        let coinage = world.get::<Coinage>();
        Self {
            bill_excess: cred.bill_excess[nation],
            bill_granted: cred.bill_granted[nation],
            bill_bonds: cred.bill_bonds[nation],
            bill_wallet: cred.bill_wallet[nation],
            bill_dropped: cred.bill_dropped[nation],
            metal_receipts: coinage.sale_proceeds[nation] + cred.crown_sales[nation],
            sold_solith: coinage.sold[SOLITH][nation],
            sold_argen: coinage.sold[ARGEN][nation],
            sold_pieces: cred.pieces_sold[nation],
            remint_gain: cred.remint_gain[nation],
            recoin_metal: cred.recoin_metal[nation],
        }
    }

    fn values(&self) -> [i64; FIGURES] {
        [
            self.bill_excess,
            self.bill_granted,
            self.bill_bonds,
            self.bill_wallet,
            self.bill_dropped,
            self.metal_receipts,
            self.sold_solith,
            self.sold_argen,
            self.sold_pieces,
            self.remint_gain,
            self.recoin_metal,
        ]
    }

    fn from_values(v: [i64; FIGURES]) -> Self {
        Self {
            bill_excess: v[0],
            bill_granted: v[1],
            bill_bonds: v[2],
            bill_wallet: v[3],
            bill_dropped: v[4],
            metal_receipts: v[5],
            sold_solith: v[6],
            sold_argen: v[7],
            sold_pieces: v[8],
            remint_gain: v[9],
            recoin_metal: v[10],
        }
    }

    fn since(&self, start: &Self) -> Self {
        let (now, then) = (self.values(), start.values());
        Self::from_values(array::from_fn(|i| now[i] - then[i]))
    }

    /// No figure below 0 or over the same one of `total`.
    pub(super) fn within(&self, total: &Self) -> bool {
        let mut pairs = self.values().into_iter().zip(total.values());
        pairs.all(|(part, all)| (0..=all).contains(&part))
    }

    pub(super) fn flatten(rows: &[Self]) -> Vec<i64> {
        rows.iter().flat_map(Self::values).collect()
    }

    pub(super) fn unflatten(values: &[i64]) -> Vec<Self> {
        let (rows, _) = values.as_chunks::<FIGURES>();
        rows.iter().copied().map(Self::from_values).collect()
    }
}

/// Ends the statistical year of every nation, before the new year's first step.
pub fn close_year(world: &mut WorldState) {
    for n in 0..world.get::<Credibility>().nation_count() {
        let now = YearFigures::of(world, n);
        let cred = world.get_mut::<Credibility>();
        cred.last_year[n] = now.since(&cred.year_start[n]);
        cred.year_start[n] = now;
    }
}

/// On load: a year began with no more than the totals of now.
pub(super) fn valid(world: &WorldState) -> bool {
    let cred = world.get::<Credibility>();
    let mut starts = cred.year_start.iter().enumerate();
    starts.all(|(n, start)| start.within(&YearFigures::of(world, n)))
}
