//! The cheapest, the fastest and the safest way of a planned journey, and which of the three is
//! recommended (tile territory, spec 7.4).
#[cfg(test)]
mod tests;
use super::tile_costs::{WayCost, SILVER};
use fes_core::Fx;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// What a player can rank ways by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Criterion {
    Cost,
    Time,
    Safety,
}

impl Criterion {
    /// The default order.
    pub const ALL: [Self; 3] = [Self::Cost, Self::Time, Self::Safety];

    /// `order` with this one first: how the best way by it chooses among equals.
    fn leading(self, order: [Self; 3]) -> [Self; 3] {
        let mut others = order.into_iter().filter(|&other| other != self);
        let mut next = || others.next().unwrap_or(self);
        [self, next(), next()]
    }
}

/// What the steps of a way add up to; none is negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaySum {
    pub cost: WayCost,
    /// With what the armies leave of it.
    pub danger: Fx,
    /// Tolls, surcharge and base fee.
    pub coins: i64,
}

impl WaySum {
    fn and(self, step: Self) -> Self {
        Self {
            cost: self.cost + step.cost,
            danger: self.danger + step.danger,
            coins: self.coins + step.coins,
        }
    }

    /// What a cart of `units` pays: carriage, rounded once for the whole way, and coins.
    pub fn price(&self, units: i64) -> i64 {
        let carriage = if units > 0 {
            units * self.cost.charge()
        } else {
            0
        };
        carriage + self.coins
    }
}

/// Where the ways lead: the steps from a place, and which places are the end.
pub trait Ground {
    type Place: Copy + Ord;
    fn steps(&mut self, from: Self::Place) -> Vec<(Self::Place, WaySum)>;
    fn is_end(&self, place: Self::Place) -> bool;
}

struct Label<P> {
    place: P,
    sum: WaySum,
    /// The label before this one on the way.
    before: Option<usize>,
}

/// The best way for a cart of `units`.
#[derive(Clone, Copy, Debug)]
pub struct WaySearch {
    pub units: i64,
    /// The next criterion only chooses among equals.
    pub order: [Criterion; 3],
}

impl WaySearch {
    /// The best by `first`; equals go by the others in the player's `order`.
    pub fn by(first: Criterion, order: [Criterion; 3], units: i64) -> Self {
        let order = first.leading(order);
        Self { units, order }
    }

    /// The places of the best way from `start` to an end, both included.
    pub fn best<G: Ground>(&self, ground: &mut G, start: G::Place) -> Option<Vec<G::Place>> {
        let mut labels = vec![Label {
            place: start,
            sum: WaySum::default(),
            before: None,
        }];
        let mut closed: BTreeMap<G::Place, Vec<WaySum>> = BTreeMap::new();
        let mut open = BinaryHeap::from([Reverse((self.rank(&WaySum::default()), start, 0))]);
        while let Some(Reverse((_, place, at))) = open.pop() {
            let sum = labels[at].sum;
            let known = closed.entry(place).or_default();
            if known.iter().any(|other| self.replaces(other, &sum)) {
                continue;
            }
            known.push(sum);
            if ground.is_end(place) {
                return Some(way_to(&labels, at));
            }
            for (next, step) in ground.steps(place) {
                let sum = sum.and(step);
                let known = closed.get(&next).into_iter().flatten();
                if known.into_iter().any(|other| self.replaces(other, &sum)) {
                    continue;
                }
                open.push(Reverse((self.rank(&sum), next, labels.len())));
                labels.push(Label {
                    place: next,
                    sum,
                    before: Some(at),
                });
            }
        }
        None
    }

    /// Never falls along a way, so the first end taken is the best.
    fn rank(&self, sum: &WaySum) -> [i64; 3] {
        self.order.map(|criterion| match criterion {
            Criterion::Cost => sum.price(self.units),
            Criterion::Time => sum.cost.half_permille(),
            Criterion::Safety => sum.danger.raw(),
        })
    }

    /// However both ways go on from here, `a` ends no worse than `b`.
    fn replaces(&self, a: &WaySum, b: &WaySum) -> bool {
        for criterion in self.order {
            let ahead = match criterion {
                Criterion::Cost => self.least_saved(a, b),
                Criterion::Time => b.cost.half_permille() - a.cost.half_permille(),
                Criterion::Safety => b.danger.raw() - a.danger.raw(),
            };
            if ahead != 0 {
                return ahead > 0;
            }
        }
        true
    }

    /// The least that `a` is cheaper than `b` at the end. The carriage is rounded there only, so
    /// two ways can come nearer by less than a silver a unit, or part by as much.
    fn least_saved(&self, a: &WaySum, b: &WaySum) -> i64 {
        let charge = b.cost.doubled_charge() - a.cost.doubled_charge();
        self.units * charge.div_euclid(SILVER) + b.coins - a.coins
    }
}

fn way_to<P: Copy>(labels: &[Label<P>], end: usize) -> Vec<P> {
    let before = |&at: &usize| labels[at].before;
    let back = std::iter::successors(Some(end), before);
    let mut way: Vec<P> = back.map(|at| labels[at].place).collect();
    way.reverse();
    way
}

/// What the recommendation compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WayMarks {
    pub price: i64,
    pub weeks: i32,
    pub danger: Fx,
}

/// How much worse a way may be and still count as equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance {
    /// Permille of the lowest price.
    pub price_permille: i64,
    pub danger: Fx,
}

/// The first of `ways` left after dropping, criterion by criterion in `order`, those that are
/// worse than the best of the rest by more than the tolerance.
pub fn recommend(ways: &[WayMarks], order: [Criterion; 3], tolerance: Tolerance) -> Option<usize> {
    let mut left: Vec<usize> = (0..ways.len()).collect();
    for criterion in order {
        let mark = |&at: &usize| match criterion {
            Criterion::Cost => i128::from(ways[at].price) * 1000,
            Criterion::Time => i128::from(ways[at].weeks),
            Criterion::Safety => i128::from(ways[at].danger.raw()),
        };
        let best = left.iter().map(mark).min()?;
        let most = match criterion {
            Criterion::Cost => best + best / 1000 * i128::from(tolerance.price_permille),
            Criterion::Time => best,
            Criterion::Safety => best + i128::from(tolerance.danger.raw()),
        };
        left.retain(|at| mark(at) <= most);
    }
    left.first().copied()
}
