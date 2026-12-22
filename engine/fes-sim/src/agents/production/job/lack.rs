//! What a facility still lacks of an input this week, and the most a unit of it may cost for the
//! facility's run to pass its guard (`input_cost < output_value`, `input_cost <= cash`). The
//! merchants' dealers bid for these units (user, 2026-12-22: merchants count the input demand of
//! every production facility at a destination).
use super::{input_grades, ProductionJob};
use crate::agents::production::lines::AID_LINE;
use fes_core::Fx;

/// Units of one input a facility lacks in the cell its line buys in, and its price cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacilityLack {
    pub cell: i32,
    /// Units missing for this week's run.
    pub units: i64,
    /// Units the facility can still take: its input store's cap less what it holds and less the
    /// units on offer already counted for it. Never under `units`.
    pub room: i64,
    /// The highest unit price of this input at which the run still passes the guard, the other
    /// inputs at their prices now.
    pub cap: i64,
}

/// The highest unit price `p` with `rest + units * p < output_value` and
/// `rest + units * p <= cash`, or 0 when no price of at least 1 passes.
pub(crate) fn guard_cap(rest: i64, units: i64, output_value: i64, cash: i64) -> i64 {
    if units <= 0 {
        return 0;
    }
    let by_value = (output_value - rest - 1).div_euclid(units);
    let by_cash = (cash - rest).div_euclid(units);
    by_value.min(by_cash).max(0)
}

/// The week's lacks, and per cell the units on offer already counted for a facility: several
/// facilities buy from one shelf, and a unit there covers the need of one of them only.
#[derive(Debug, Default, PartialEq)]
pub struct LackBook {
    lacks: Vec<FacilityLack>,
    claimed: std::collections::BTreeMap<usize, i64>,
}

impl LackBook {
    pub fn lacks(&self) -> &[FacilityLack] {
        &self.lacks
    }

    pub(crate) fn into_lacks(self) -> Vec<FacilityLack> {
        self.lacks
    }

    /// Counts for one facility up to `want` of the units `offers` holds (cell, units on offer to
    /// it) that no earlier facility counted, and returns how many.
    pub(crate) fn claim(&mut self, offers: impl Iterator<Item = (usize, i64)>, want: i64) -> i64 {
        let mut left = want.max(0);
        for (cell, offered) in offers {
            let claimed = self.claimed.entry(cell).or_default();
            let take = (offered - *claimed).clamp(0, left);
            *claimed += take;
            left -= take;
        }
        want.max(0) - left
    }
}

impl ProductionJob<'_> {
    /// Notes line `k`'s lack when it is short in reach and some price lets the run pass.
    pub(super) fn note_lack(
        &mut self,
        f: usize,
        k: usize,
        (output, need): (Fx, i64),
        (input_cost, output_value): (i64, i64),
    ) {
        let cell = self.lines.cell[k];
        if cell < 0 || need <= 0 || self.lines.is_input[k] == AID_LINE {
            return;
        }
        let line_units = self.units(k, output);
        let rest = input_cost - line_units * i64::from(self.markets.price[cell as usize]);
        let cap = guard_cap(rest, line_units, output_value, self.facility_cash[f]);
        if cap <= 0 {
            return;
        }
        // What the facility can take: this week's need, or its store's room when that is more.
        let good = self.lines.good[k];
        let held: i64 = input_grades(good)
            .iter()
            .map(|&g| self.store.held(f, g))
            .sum();
        let store = self.units(k, self.capacity_output(f)) * self.p.store_cap_weeks;
        let want = need.max(store - held);
        let offers: Vec<(usize, i64)> = self
            .lines
            .inputs(k)
            .map(|(_, c, _)| (c, self.available(f, c)))
            .collect();
        let counted = self.facility_lack.claim(offers.into_iter(), want);
        let units = need - counted.min(need);
        if units > 0 {
            let room = want - counted;
            let lack = FacilityLack {
                cell,
                units,
                room,
                cap,
            };
            self.facility_lack.lacks.push(lack);
        }
    }

    /// Every input line's lack (`bid_for_inputs` and `bid_from_plan` call it before their guard).
    pub(super) fn note_lacks(&mut self, f: usize, output: Fx, input_cost: i64, output_value: i64) {
        for k in self.input_range(f) {
            let need = self.market_need(f, k, output);
            self.note_lack(f, k, (output, need), (input_cost, output_value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{guard_cap, LackBook};

    #[test]
    fn the_cap_passes_the_guard_and_one_more_coin_does_not() {
        // rest 40, 10 units, worth 200, cash 1,000: 40 + 10 * 15 = 190 < 200; 16 gives 200.
        assert_eq!(guard_cap(40, 10, 200, 1_000), 15);
        // Cash 120: 40 + 10 * 8 = 120 <= 120.
        assert_eq!(guard_cap(40, 10, 200, 120), 8);
        assert_eq!(guard_cap(200, 10, 200, 1_000), 0);
        assert_eq!(guard_cap(0, 0, 200, 1_000), 0);
    }

    #[test]
    fn a_unit_on_offer_is_counted_for_one_facility_only() {
        let mut book = LackBook::default();
        // Nine units on the shelf of cell 4; two facilities need 19 and 23.
        assert_eq!(book.claim([(4, 9)].into_iter(), 19), 9);
        assert_eq!(book.claim([(4, 9)].into_iter(), 23), 0);
        // A second cell in reach still has its units; a claim stops at what is wanted.
        assert_eq!(book.claim([(4, 9), (7, 30)].into_iter(), 12), 12);
        assert_eq!(book.claim([(7, 30)].into_iter(), 100), 18);
        let mut rng = fes_core::DetRandom::new(5);
        for _ in 0..500 {
            let mut book = LackBook::default();
            let offered = i64::from(rng.next_int(200));
            let mut counted = 0;
            for _ in 0..rng.next_int(6) {
                counted += book.claim([(0, offered)].into_iter(), i64::from(rng.next_int(90)));
                assert!(counted <= offered, "no unit is counted twice");
            }
        }
    }

    #[test]
    fn no_cap_lets_the_guard_fail_at_any_input_mix() {
        let mut rng = fes_core::DetRandom::new(1);
        for _ in 0..2_000 {
            let rest = i64::from(rng.next_int(500));
            let units = i64::from(rng.next_int(40));
            let value = i64::from(rng.next_int(2_000));
            let cash = i64::from(rng.next_int(2_000));
            let cap = guard_cap(rest, units, value, cash);
            if cap > 0 {
                assert!(rest + units * cap < value && rest + units * cap <= cash);
                assert!(rest + units * (cap + 1) >= value || rest + units * (cap + 1) > cash);
            }
        }
    }
}
