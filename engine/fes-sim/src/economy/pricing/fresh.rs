//! `economy.fresh_groups`: what each cell of a food group is asked for, settled once a pass.
//! The group's need at anchor prices is met by home produce first; the rest is split between the
//! fresh and the preserved cells in whole units. Each cell then answers its own price.
use super::consumption::Scratch;
use super::demand::{weekly_settled, CurveMemo, DemandParams, WeeklyWish};
use crate::economy::{HouseholdCash, MarketStore};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;

/// The most units a portion may ask for: a cell's wish is a Q16 product, so at most 2^47, and a
/// group has fewer than 64 cells. A thousand times this stays inside `i64`.
const MOST_WANTED: i64 = 1 << 53;

/// A grouped cell's part of the need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Portion {
    /// Units to buy at the anchor price, as a necessity and as a luxury.
    pub necessity: i64,
    pub luxury: i64,
    pub anchor: i64,
    /// Units of the households' own to eat this pass.
    pub home: i64,
}

/// Per market cell; `None` for a good in no group. Empty before the first pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FreshGroups {
    cells: Vec<Option<Portion>>,
}

/// 1000 up to a ratio of 1000, 0 from `premium`, a straight line between.
pub fn fresh_share_permille(ratio: i64, premium: i64) -> i64 {
    ((premium - ratio) * 1000 / (premium - 1000)).clamp(0, 1000)
}

/// `total` in whole units by weight, the largest remainders first, then the first cell.
pub fn allocate(total: i64, weights: &[i64]) -> Vec<i64> {
    let sum: i128 = weights.iter().map(|&w| i128::from(w)).sum();
    if sum == 0 {
        return vec![0; weights.len()];
    }
    let part = |w: i64| i128::from(total) * i128::from(w);
    let mut out: Vec<i64> = weights.iter().map(|&w| (part(w) / sum) as i64).collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(part(weights[i]) % sum), i));
    let left = total - out.iter().sum::<i64>();
    for &i in order.iter().take(left as usize) {
        out[i] += 1;
    }
    out
}

/// A member cell as the pass finds it.
struct Member {
    cell: usize,
    at_anchor: WeeklyWish,
    anchor: i64,
    ratio: i64,
    shelf: i64,
    home: i64,
}

impl FreshGroups {
    pub fn portion(&self, cell: usize) -> Option<Portion> {
        self.cells.get(cell).copied().flatten()
    }

    /// The cell's wish at `price`, already net of home produce: the one rule of every reader.
    pub fn wish(
        &self,
        cell: usize,
        p: &DemandParams,
        memo: Option<&mut CurveMemo>,
        price: i32,
    ) -> Option<WeeklyWish> {
        let part = self.portion(cell)?;
        let settled = (part.necessity, part.luxury);
        Some(weekly_settled(p, memo, settled, price, part.anchor))
    }

    fn settle(&mut self, fresh: &[Member], kept: &[Member], premium: i64) {
        let share = share_of(fresh, kept, premium);
        let all = || fresh.iter().chain(kept);
        let mut need: i64 = all().map(|c| c.at_anchor.wanted).sum();
        let luxury: i64 = all().map(|c| c.at_anchor.units - c.at_anchor.met).sum();
        for c in all() {
            let home = c.home.min(need);
            need -= home;
            self.cells[c.cell] = Some(Portion {
                anchor: c.anchor,
                home,
                ..Portion::default()
            });
        }
        let (fresh_need, fresh_luxury) = (need * share / 1000, luxury * share / 1000);
        self.give(fresh, fresh_need, fresh_luxury);
        self.give(kept, need - fresh_need, luxury - fresh_luxury);
    }

    fn give(&mut self, side: &[Member], necessity: i64, luxury: i64) {
        let plain: Vec<i64> = side.iter().map(|c| c.at_anchor.wanted).collect();
        let fine: Vec<i64> = side
            .iter()
            .map(|c| c.at_anchor.units - c.at_anchor.met)
            .collect();
        let fine = if fine.iter().any(|&w| w > 0) {
            &fine
        } else {
            &plain
        };
        let parts = allocate(necessity, &plain)
            .into_iter()
            .zip(allocate(luxury, fine));
        for (c, (necessity, luxury)) in side.iter().zip(parts) {
            let part = self.cells[c.cell].as_mut().expect("a member's cell");
            (part.necessity, part.luxury) = (necessity, luxury);
        }
    }
}

/// The fresh share of what is bought. A side that asks for nothing can be given nothing.
fn share_of(fresh: &[Member], kept: &[Member], premium: i64) -> i64 {
    let asks = |side: &[Member]| {
        side.iter()
            .any(|c| c.at_anchor.wanted > 0 || c.at_anchor.units > c.at_anchor.met)
    };
    if !asks(kept) {
        return 1000;
    }
    if !asks(fresh) {
        return 0;
    }
    let weight = |side: &[Member]| side.iter().map(|c| c.at_anchor.wanted).sum::<i64>();
    if weight(fresh) == 0 {
        return 0;
    }
    if weight(kept) == 0 {
        return 1000;
    }
    // A price ratio reaches 2^41 and a shelf 2^32, and nothing bounds their product lower.
    let mean = |side: &[Member]| {
        let units: i64 = side.iter().map(|c| c.shelf).sum();
        let worth = |c: &Member| i128::from(c.ratio) * i128::from(c.shelf);
        (units > 0).then(|| (side.iter().map(worth).sum::<i128>() / i128::from(units)) as i64)
    };
    let Some(kept_ratio) = mean(kept) else {
        return 1000;
    };
    let ratio = mean(fresh).unwrap_or(fresh[0].ratio);
    fresh_share_permille(ratio * 1000 / kept_ratio.max(1), premium)
}

impl Scratch<'_> {
    /// Settles every food group of every market, before the pass changes anything.
    pub(super) fn settle_groups(
        &mut self,
        db: &GameDatabase,
        (m, cash): (&MarketStore, &HouseholdCash),
        curve: &mut CurveMemo,
    ) {
        let premium = i64::from(db.config.households_fresh_premium_permille);
        let mut groups = std::mem::take(&mut self.groups);
        groups.cells.clear();
        groups.cells.resize(m.cell_count(), None);
        for market in 0..m.market_count() {
            for group in &db.food_groups {
                let fresh = self.members(m, cash, market, &[group.fresh], curve);
                let kept = self.members(m, cash, market, &group.preserved, curve);
                groups.settle(&fresh, &kept, premium);
            }
        }
        self.groups = groups;
    }

    /// The cells of `goods` in `market`, lowest grade first.
    fn members(
        &self,
        m: &MarketStore,
        cash: &HouseholdCash,
        market: usize,
        goods: &[i32],
        curve: &mut CurveMemo,
    ) -> Vec<Member> {
        goods
            .iter()
            .flat_map(|&base| {
                QualityGrade::ALL
                    .iter()
                    .map(move |&grade| GoodId::from(base, grade))
            })
            .filter_map(|good| m.try_find_cell(market, good.0))
            .map(|cell| {
                let good = m.cell_good[cell] as usize;
                let value = self.value_mul(market, cell, m);
                let anchor = Fx::round_shift(i64::from(m.good_base_price[good]) * value);
                // No price is above an `i32`, so an anchor above it is met by none.
                let anchor = anchor.clamp(1, i64::from(i32::MAX));
                Member {
                    cell,
                    at_anchor: self.own_wish(market, good, anchor as i32, value, m, curve),
                    anchor,
                    ratio: i64::from(m.price[cell]) * 1000 / anchor,
                    shelf: i64::from(m.stock[cell]) + i64::from(m.owned_units(cell)),
                    home: i64::from(cash.home_grown[cell]),
                }
            })
            .collect()
    }
}

impl Component for FreshGroups {
    fn key(&self) -> &'static str {
        "economy.fresh_groups"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.cells.len() as i32);
        let grouped = || {
            self.cells
                .iter()
                .enumerate()
                .filter_map(|(c, p)| Some((c, (*p)?)))
        };
        let _ = w.write_i32(grouped().count() as i32);
        for (cell, part) in grouped() {
            let _ = w.write_i32(cell as i32);
            for units in [part.necessity, part.luxury, part.anchor, part.home] {
                let _ = w.write_i64(units);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        let (cells, grouped) = (r.read_i32()?, r.read_i32()?);
        if cells < 0 || !(0..=cells).contains(&grouped) {
            return Err(IoError::InvalidLength);
        }
        self.cells = vec![None; cells as usize];
        let mut last = -1;
        let int = i64::from(i32::MAX);
        for _ in 0..grouped {
            let cell = r.read_i32()?;
            let [necessity, luxury, anchor, home] =
                [r.read_i64()?, r.read_i64()?, r.read_i64()?, r.read_i64()?];
            let valid = (last + 1..cells).contains(&cell)
                && (0..=MOST_WANTED).contains(&necessity)
                && (0..=MOST_WANTED).contains(&luxury)
                && (1..=int).contains(&anchor)
                && (0..=int).contains(&home);
            if !valid {
                return Err(IoError::InvalidLength);
            }
            last = cell;
            self.cells[cell as usize] = Some(Portion {
                necessity,
                luxury,
                anchor,
                home,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "fresh_tests.rs"]
mod tests;
