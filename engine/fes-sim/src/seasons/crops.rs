//! `agents.standing_crops`: what each seasonal facility has grown and not yet brought in. A crop
//! is not stock: it has no lot, no shelf, no collateral value and does not spoil.
use super::calendar::{released, Calendar};
use crate::economy::markets::InventoryBasis;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// The most units a line holds, growing or due; `grow` and `begin` stop there. A run adds at most
/// `i32::MAX`, so no game grows this much, and what multiplies it (a yield of up to 1,210 permille, a release weight of up to
/// 420) stays inside `i64`.
pub(super) const MOST_UNITS: i64 = 1 << 50;

/// The harvest a facility's place brings in or brought in last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonNow {
    pub harvest: i32,
    pub yield_permille: i32,
    pub length: i32,
    /// Weeks of the season worked by the end of this turn; `length` outside a season.
    pub weeks_done: i32,
}

impl SeasonNow {
    pub fn at(calendar: &Calendar, node: i32, base_good: i32, turn: i32) -> Option<Self> {
        let mut last = calendar.harvest(node, base_good, turn)?;
        if last.start_turn > turn {
            last = calendar.harvest_at(node, base_good, last.index - 1)?;
        }
        Some(Self {
            harvest: last.index,
            yield_permille: last.yield_permille,
            length: last.length,
            weeks_done: (turn - last.start_turn + 1).min(last.length),
        })
    }
}

/// One good (a grade of a base good) of one facility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropLine {
    pub good: i32,
    pub growing: i64,
    pub growing_cost: InventoryBasis,
    pub target: i64,
    pub taken: i64,
    /// Cost of `target - taken`.
    pub cost: InventoryBasis,
}

impl CropLine {
    fn left(&self) -> i64 {
        self.target - self.taken
    }

    /// What `grow`, `begin` and `take` leave: a part without units has no cost, a finished harvest
    /// is cleared, and a line without either is gone.
    fn is_valid(&self) -> bool {
        let free = InventoryBasis::FREE;
        let grown = match self.growing {
            0 => self.growing_cost == free,
            units => (1..=MOST_UNITS).contains(&units),
        };
        let due = match self.target {
            0 => self.taken == 0 && self.cost == free,
            units => units <= MOST_UNITS && (0..units).contains(&self.taken),
        };
        self.good >= 0 && grown && due && self.growing + self.target > 0
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.good);
        for units in [self.growing, self.target, self.taken] {
            let _ = w.write_i64(units);
        }
        InventoryBasis::write(Some(self.growing_cost), w);
        InventoryBasis::write(Some(self.cost), w);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let known = |r: &mut DotNetReader| {
            InventoryBasis::read(r)?
                .filter(|basis| basis.book_cost().is_some())
                .ok_or(IoError::InvalidLength)
        };
        let line = Self {
            good: r.read_i32()?,
            growing: r.read_i64()?,
            target: r.read_i64()?,
            taken: r.read_i64()?,
            growing_cost: known(r)?,
            cost: known(r)?,
        };
        line.is_valid()
            .then_some(line)
            .ok_or(IoError::InvalidLength)
    }
}

/// Where a facility whose closing is due stands. It sows nothing from the day it is due.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Closing {
    #[default]
    NotDue,
    /// Closes in the week its crop is in.
    AfterHarvest,
    /// The crop is in, but the facility was not free to close: asked again at the year's end.
    AtYearEnd,
    /// A non-seasonal workshop can still produce while waiting to settle its obligations.
    WhenFree,
}

impl Closing {
    const ALL: [Self; 4] = [
        Self::NotDue,
        Self::AfterHarvest,
        Self::AtYearEnd,
        Self::WhenFree,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Field {
    harvest: Option<i32>,
    closing: Closing,
    /// Sorted by good.
    lines: Vec<CropLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StandingCrops {
    fields: Vec<Field>,
}

impl StandingCrops {
    fn field_mut(&mut self, facility: usize) -> &mut Field {
        if self.fields.len() <= facility {
            self.fields.resize_with(facility + 1, Field::default);
        }
        &mut self.fields[facility]
    }

    pub fn lines(&self, facility: usize) -> &[CropLine] {
        self.fields.get(facility).map_or(&[], |f| &f.lines)
    }

    /// Whether anything grows or waits to be brought in.
    pub fn is_standing(&self, facility: usize) -> bool {
        self.lines(facility)
            .iter()
            .any(|line| line.growing + line.left() > 0)
    }

    pub fn closing(&self, facility: usize) -> Closing {
        self.fields
            .get(facility)
            .map_or(Closing::NotDue, |f| f.closing)
    }

    pub fn is_closing(&self, facility: usize) -> bool {
        matches!(
            self.closing(facility),
            Closing::AfterHarvest | Closing::AtYearEnd
        )
    }

    pub(crate) fn set_closing(&mut self, facility: usize, closing: Closing) {
        if self.closing(facility) != closing {
            self.field_mut(facility).closing = closing;
        }
    }

    /// The facilities to close now that their crop is in.
    pub(crate) fn harvested(&self) -> Vec<usize> {
        (0..self.fields.len())
            .filter(|&f| self.closing(f) == Closing::AfterHarvest && !self.is_standing(f))
            .collect()
    }

    pub fn harvest_begun(&self, facility: usize) -> Option<i32> {
        self.fields.get(facility).and_then(|f| f.harvest)
    }

    /// Adds a run's units. A part of unknown cost counts as free, so the crop keeps the cost it has.
    pub fn grow(&mut self, facility: usize, good: i32, units: i64, cost: Option<InventoryBasis>) {
        if units <= 0 {
            return;
        }
        let lines = &mut self.field_mut(facility).lines;
        let at = lines.binary_search_by_key(&good, |l| l.good);
        let at = at.unwrap_or_else(|at| {
            let line = CropLine {
                good,
                growing: 0,
                growing_cost: InventoryBasis::FREE,
                target: 0,
                taken: 0,
                cost: InventoryBasis::FREE,
            };
            lines.insert(at, line);
            at
        });
        let line = &mut lines[at];
        let cost = InventoryBasis::or_free(cost);
        line.growing_cost = line.growing_cost.joined(cost);
        line.growing = line.growing.saturating_add(units).min(MOST_UNITS);
    }

    /// Starts harvest `harvest` once: what is still due and the growing crop make its target.
    pub fn begin(&mut self, facility: usize, harvest: i32, yield_permille: i32) {
        let field = self.field_mut(facility);
        if field.harvest == Some(harvest) {
            return;
        }
        field.harvest = Some(harvest);
        for line in &mut field.lines {
            let left = line.left();
            let grown = match line.growing {
                0 => 0,
                units => (units * i64::from(yield_permille) / 1000).max(1),
            };
            line.cost = line.cost.joined(line.growing_cost);
            line.target = (left + grown).min(MOST_UNITS);
            (line.taken, line.growing, line.growing_cost) = (0, 0, InventoryBasis::FREE);
        }
        field.lines.retain(|line| line.target > 0);
    }

    pub fn due(&self, facility: usize, season: SeasonNow) -> Vec<(i32, i64)> {
        self.lines(facility)
            .iter()
            .map(|line| {
                let out = released(line.target, season.length, season.weeks_done);
                (line.good, out - line.taken)
            })
            .filter(|&(_, units)| units > 0)
            .collect()
    }

    /// Takes `units` of a good out of the harvest with their part of its cost.
    pub fn take(&mut self, facility: usize, good: i32, units: i64) -> Option<InventoryBasis> {
        let lines = &mut self.field_mut(facility).lines;
        let at = lines.binary_search_by_key(&good, |l| l.good).ok()?;
        let line = &mut lines[at];
        let part = line.cost.allocate_quantity(units, line.left());
        line.cost.subtract(part);
        line.taken += units;
        if line.left() == 0 {
            (line.target, line.taken, line.cost) = (0, 0, InventoryBasis::FREE);
            if line.growing == 0 {
                lines.remove(at);
            }
        }
        Some(part)
    }

    /// The facility has another owner, who decides anew whether it closes: the crop goes over at
    /// its book cost.
    pub(crate) fn hand_over(&mut self, facility: usize) {
        self.set_closing(facility, Closing::NotDue);
        self.for_each_basis(facility, |basis| *basis = basis.handed_over());
    }

    pub(crate) fn for_each_basis(
        &mut self,
        facility: usize,
        mut visit: impl FnMut(&mut InventoryBasis),
    ) {
        for line in self
            .fields
            .get_mut(facility)
            .map_or(&mut [][..], |f| &mut f.lines)
        {
            if line.growing > 0 {
                visit(&mut line.growing_cost);
            }
            if line.left() > 0 {
                visit(&mut line.cost);
            }
        }
    }
}

impl Component for StandingCrops {
    fn key(&self) -> &'static str {
        "agents.standing_crops"
    }

    fn version(&self) -> i32 {
        2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.fields.len() as i32);
        for field in &self.fields {
            let _ = w.write_i32(i32::from(field.harvest.is_some()));
            let _ = w.write_i32(field.harvest.unwrap_or(0));
            let _ = w.write_i32(field.lines.len() as i32);
            for line in &field.lines {
                line.write(w);
            }
            let _ = w.write_i32(field.closing as i32);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let count = |r: &mut DotNetReader| -> Result<i32, IoError> {
            Some(r.read_i32()?)
                .filter(|&n| n >= 0)
                .ok_or(IoError::InvalidLength)
        };
        self.fields.clear();
        for _ in 0..count(r)? {
            let harvest = match (r.read_i32()?, r.read_i32()?) {
                (0, 0) => None,
                (1, harvest) => Some(harvest),
                _ => return Err(IoError::InvalidLength),
            };
            let mut field = Field {
                harvest,
                closing: Closing::NotDue,
                lines: Vec::new(),
            };
            for _ in 0..count(r)? {
                field.lines.push(CropLine::read(r)?);
            }
            if !field.lines.is_sorted_by(|a, b| a.good < b.good) {
                return Err(IoError::InvalidLength);
            }
            // Version 1 knew no closing.
            if version > 1 {
                field.closing = *usize::try_from(r.read_i32()?)
                    .ok()
                    .and_then(|code| Closing::ALL.get(code))
                    .ok_or(IoError::InvalidLength)?;
            }
            self.fields.push(field);
        }
        Ok(())
    }
}

impl StandingCrops {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self { fields } = self;
        for (
            f,
            Field {
                harvest: _,
                closing,
                lines: _,
            },
        ) in fields.iter().enumerate()
        {
            if *closing != Closing::NotDue || self.is_standing(f) {
                crate::agents::facilities::rows::mark(used, f as i32);
            }
        }
    }
    pub(crate) fn clear_facility(&mut self, f: usize) {
        if let Some(field) = self.fields.get_mut(f) {
            *field = Field::default();
        }
    }
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        format!("{:?}", self.fields.get(f).unwrap_or(&Field::default()))
    }
}
