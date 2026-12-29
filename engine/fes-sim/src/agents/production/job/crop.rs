//! A seasonal facility's week: its run grows a crop, and the season brings the crop in.
use super::output::Output;
use super::survey::CellMarks;
use super::{clamp, Observe, ProductionCost, ProductionJob};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::upkeep::wages_due;
use crate::seasons::crops::{SeasonNow, StandingCrops};
use crate::stats::Account;
use fes_core::{Fx, GoodId, QualityGrade};

/// A week at full capacity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FullWeek {
    /// Wages and inputs, what a seasonal owner's reserve is counted in.
    pub cost: i64,
    /// What all it makes usually costs.
    pub worth: i64,
}

/// The crops, and per facility the harvest its place is at (`None` for a trade without seasons).
pub struct Harvests<'a> {
    pub season: &'a [Option<SeasonNow>],
    pub crops: &'a mut StandingCrops,
}

impl<'a> Harvests<'a> {
    pub fn new(season: &'a [Option<SeasonNow>], crops: &'a mut StandingCrops) -> Self {
        Self { season, crops }
    }

    fn season_of(&self, f: usize) -> Option<SeasonNow> {
        self.season.get(f).copied().flatten()
    }

    /// Opens the harvests that start this week, for every facility: a blocked one too.
    fn begin_all(&mut self) {
        for (f, season) in self.season.iter().enumerate() {
            if let Some(now) = season {
                self.crops.begin(f, now.harvest, now.yield_permille);
            }
        }
    }
}

impl ProductionJob<'_> {
    pub(super) fn is_seasonal(&self, f: usize) -> bool {
        self.harvests.season_of(f).is_some()
    }

    /// The run's outputs join the crop with their part of its cost; the units count as the
    /// week's work, so the payroll paid is the payroll booked.
    pub(super) fn grow(
        &mut self,
        f: usize,
        outputs: &[Output],
        joint: bool,
        cost: ProductionCost,
        tax_group: Option<i32>,
    ) {
        let group = self.group_of(Account::Facility(f as i32));
        let weights: Option<Vec<i64>> = outputs
            .iter()
            .map(|out| Some(i64::from(out.units) * self.output_cost_weight(f, out.cell, joint)?))
            .collect();
        let total = weights.as_ref().map_or(0, |w| w.iter().sum());
        let mut start = 0;
        for (i, out) in outputs.iter().enumerate() {
            let basis = weights.as_ref().filter(|_| total > 0).and_then(|w| {
                let basis = cost.allocate(start, w[i], total, group, tax_group, 0);
                start += w[i];
                basis
            });
            let units = i64::from(out.units);
            self.harvests.crops.grow(f, out.good, units, basis);
        }
    }

    /// Brings in what the season has due and has room for. Comes before anything of the week's run
    /// is read: it fills the seed store, takes shelf room and costs haul.
    pub(super) fn release_harvest(
        &mut self,
        f: usize,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut Observe,
        marks: &mut CellMarks,
    ) -> bool {
        let Some(season) = self.harvests.season_of(f) else {
            return false;
        };
        let due = self.harvests.crops.due(f, season);
        if due.is_empty() {
            return false;
        }
        self.set_store_caps(f);
        self.names.begin_batch();
        let owner = Account::Facility(f as i32);
        let group = self.group_of(owner);
        let tax_group = group.filter(|&group| in_company_tax(owner, group));
        for (good, units) in due {
            let Some(out) = self.placed(f, good, units) else {
                continue;
            };
            let basis = self.harvests.crops.take(f, good, i64::from(out.units));
            let cost = ProductionCost::from_inventory(basis, group, None);
            let (cell, stored) = (out.cell, i64::from(out.stored));
            self.emit_costed(f, vec![out], false, cost, tax_group, observe, marks);
            // The forecast counts what reached the shelf.
            if cell >= 0 {
                self.cell_produced[cell as usize] -= stored;
            }
        }
        true
    }

    /// Where `due` units of a grown good go by the facility's current route: its seed store, the
    /// player's warehouse, then the shelf. What finds no room is left out.
    fn placed(&self, f: usize, good: i32, due: i64) -> Option<Output> {
        let id = GoodId(good);
        let k = self.range(f).find(|&k| {
            self.lines.is_input[k] == 0
                && GoodId(self.lines.good[k]).base_index() == id.base_index()
        })?;
        let (_, cell, _, haul) = self.lines.output_grades[k][id.grade() as usize];
        let mut out = [Output {
            good,
            cell,
            haul,
            units: clamp(due),
            stored: 0,
            kept: 0,
            seed_line: -1,
            taken: 0,
        }];
        self.plan_seed(f, &mut out);
        if self.facility_owner[f] == OWNER_PLAYER {
            self.plan_storage(f, &mut out);
        }
        let [mut out] = out;
        let room = match cell {
            0.. => self.markets.consign_room(cell as usize),
            _ => 0,
        };
        out.units = out.stored + out.kept + (out.units - out.stored - out.kept).min(room);
        (out.units > 0).then_some(out)
    }

    /// What an output of a week usually costs.
    pub(super) fn usual_worth(&self, out: &Output) -> i64 {
        i64::from(out.units) * i64::from(self.markets.good_usual_price[out.good as usize])
    }

    fn full_week(&self, f: usize) -> FullWeek {
        let output = self.capacity_output(f);
        let (outputs, _) = self.plan_outputs(f, output, Some(0), QualityGrade::Best, [0; 2]);
        let units = outputs.iter().map(|out| i64::from(out.units)).sum();
        let worth = outputs.iter().map(|out| self.usual_worth(out)).sum();
        let wage = Fx::mul_int_clamped(worth, self.p.output_wage_raw);
        let base = self.facility_base_wage.get(f).copied().unwrap_or(0);
        FullWeek {
            cost: self.input_cost(f, output) + wages_due(base, units, units, wage),
            worth,
        }
    }

    /// Opens the week's harvests; the full week of each seasonal facility, else nothing.
    pub(crate) fn open_harvests(&mut self) -> Vec<FullWeek> {
        self.harvests.begin_all();
        (0..self.facility_node.len())
            .map(|f| match self.is_seasonal(f) {
                true => self.full_week(f),
                false => FullWeek::default(),
            })
            .collect()
    }
}
