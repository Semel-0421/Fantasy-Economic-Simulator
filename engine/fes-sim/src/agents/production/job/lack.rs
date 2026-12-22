//! What a facility still lacks of an input this week, and the most a unit of it may cost for the
//! facility's run to pass its guard (`input_cost < output_value`, `input_cost <= cash`). The
//! merchants' dealers bid for these units (user, 2026-12-22: merchants count the input demand of
//! every production facility at a destination).
use super::ProductionJob;
use crate::agents::production::lines::AID_LINE;
use fes_core::Fx;

/// Units of one input a facility lacks in the cell its line buys in, and its price cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacilityLack {
    pub cell: i32,
    pub units: i64,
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
        let in_reach: i64 = self
            .lines
            .inputs(k)
            .map(|(_, c, _)| self.available(f, c))
            .sum();
        let units = need - in_reach;
        if units <= 0 {
            return;
        }
        let line_units = self.units(k, output);
        let rest = input_cost - line_units * i64::from(self.markets.price[cell as usize]);
        let cap = guard_cap(rest, line_units, output_value, self.facility_cash[f]);
        if cap > 0 {
            self.facility_lack.push(FacilityLack { cell, units, cap });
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
    use super::guard_cap;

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
