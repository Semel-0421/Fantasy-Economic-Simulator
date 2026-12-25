//! A player's facility with an output that no market in reach takes: such goods go to its warehouse
//! or are not made. The week runs at the largest scale at which they all fit it.
use super::ProductionJob;
use crate::agents::facilities::OWNER_PLAYER;
use fes_core::{Fx, QualityGrade};

impl ProductionJob<'_> {
    /// Crops are not asked: what a harvest finds no room for stays due.
    fn is_bound_by_warehouse(&self, f: usize) -> bool {
        let unsold = |k: usize| {
            let grades = self.lines.output_grades.get(k).into_iter().flatten();
            self.lines.cell[k] < 0 || grades.into_iter().any(|&(_, cell, _, _)| cell < 0)
        };
        self.facility_owner[f] == OWNER_PLAYER
            && !self.is_seasonal(f)
            && self
                .range(f)
                .any(|k| self.lines.is_input[k] == 0 && unsold(k))
    }

    /// The part of `output` to buy inputs for. The grades of the week, and so their markets, show
    /// only with its inputs: this takes the kindest case, and `placed_output` cuts the rest.
    pub(super) fn storable_output(&self, f: usize, output: Fx) -> Fx {
        if !self.is_bound_by_warehouse(f) {
            return output;
        }
        self.largest(f, output, |output| {
            [Some(0), None].iter().any(|&aid| {
                let mut lowest = QualityGrade::ALL.iter();
                lowest.any(|&lowest| self.has_places(f, output, aid, lowest))
            })
        })
    }

    /// The part of `output` whose every unit has a place, now that the inputs are known.
    pub(super) fn placed_output(&self, f: usize, output: Fx, aid: Option<i64>) -> Fx {
        if !self.is_bound_by_warehouse(f) {
            return output;
        }
        let mine = self.metal_allowance.contains_key(&f);
        self.largest(f, output, |output| {
            let cap = match mine {
                true => Some(QualityGrade::Best),
                false => self.inputs_in_stock(f, output).map(|spend| spend.lowest),
            };
            cap.is_some_and(|lowest| self.has_places(f, output, aid, lowest))
        })
    }

    /// The largest part of `output` that `fits`, or zero when that makes nothing.
    fn largest(&self, f: usize, output: Fx, fits: impl Fn(Fx) -> bool) -> Fx {
        if fits(output) {
            return output;
        }
        let (mut fitting, mut over) = (0, output.raw());
        while over - fitting > 1 {
            let middle = fitting + (over - fitting) / 2;
            if fits(Fx::from_raw(middle)) {
                fitting = middle;
            } else {
                over = middle;
            }
        }
        let largest = Fx::from_raw(fitting);
        if self.output_units(f, largest) > 0 {
            largest
        } else {
            Fx::ZERO
        }
    }

    /// Whether every unit without a market is kept, taken by the crown or stored. No piece of coin
    /// is cut here: the batch makes at most these.
    fn has_places(&self, f: usize, output: Fx, aid: Option<i64>, lowest: QualityGrade) -> bool {
        let (outputs, _) = self.plan_outputs(f, output, aid, lowest, [i64::MAX; 2]);
        outputs
            .iter()
            .all(|out| out.cell >= 0 || out.units == out.kept + out.taken + out.stored)
    }
}
