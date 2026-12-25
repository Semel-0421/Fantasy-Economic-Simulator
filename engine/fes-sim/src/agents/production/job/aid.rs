//! Whether a facility buys its aid this week: its owner's habit, the state's aid policy and the
//! profit test (aid redesign 5.2 and 5.3, DEC-149 and DEC-150).
use super::{Observation, Observe, ProductionClass, ProductionJob, Spend};
use crate::agents::groups::{HABIT_CUSTOMARY, HABIT_FRUGAL};
use crate::agents::production::lines::AID_LINE;
use crate::stats::{Account, Record, TransferKind};
use fes_core::Fx;

/// What a facility does about its aid this week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AidChoice {
    /// Runs unaided.
    Skip,
    /// Bids for the short aid.
    Bid,
    /// Buys it; the state pays `grant` of its cost.
    Buy { grant: i64 },
}

impl ProductionJob<'_> {
    /// The facility's aid line, if its recipe has one.
    pub(super) fn aid_line(&self, f: usize) -> Option<usize> {
        self.input_range(f)
            .find(|&k| self.lines.is_input[k] == AID_LINE)
    }

    /// The choice for aid line `k`: `cost` is its spend in reach, `None` when it is short. A
    /// frugal owner never buys or bids; a customary one buys whenever it can pay; a calculating
    /// one when the aid pays. The habit already reads customary under a mandate.
    pub(super) fn choose_aid(
        &self,
        f: usize,
        k: usize,
        output: Fx,
        spend: Spend,
        cost: Option<Spend>,
        need: i64,
    ) -> AidChoice {
        if self.aid.habit[f] == HABIT_FRUGAL {
            return AidChoice::Skip;
        }
        let Some(cost) = cost else {
            return if self.may_bid_for_aid(f, k, output, spend, need) {
                AidChoice::Bid
            } else {
                AidChoice::Skip
            };
        };
        let (own, grant) = self.aid_cost(f, cost.total());
        if self.aid_wanted(f, output, spend, own) {
            AidChoice::Buy { grant }
        } else {
            AidChoice::Skip
        }
    }

    /// A short aid is bid for when it would be bought at its own cell's price; a customary owner
    /// keeps the earlier limit of an aid worth less than its output.
    fn may_bid_for_aid(&self, f: usize, k: usize, output: Fx, spend: Spend, need: i64) -> bool {
        let cell = self.lines.cell[k];
        if cell < 0 {
            return false;
        }
        let full = need.saturating_mul(i64::from(self.markets.price[cell as usize]));
        let (own, _) = self.aid_cost(f, full);
        self.aid_wanted(f, output, spend, own)
            && (self.aid.habit[f] != HABIT_CUSTOMARY
                || self.worth(k, output) < self.output_worth(f, output))
    }

    /// Worth of the outputs that have a market, at `output`.
    pub(super) fn output_worth(&self, f: usize, output: Fx) -> i64 {
        self.range(f)
            .filter(|&k| self.lines.is_input[k] == 0 && self.lines.cell[k] >= 0)
            .map(|k| self.worth(k, output))
            .sum()
    }

    /// What the facility pays of an aid that costs `full` this week, and what the state pays:
    /// under a live aid subsidy its share, out of the week's subsidy room of the facility's float
    /// as far as that reaches.
    pub(super) fn aid_cost(&self, f: usize, full: i64) -> (i64, i64) {
        let share = self.aid.subsidy[f];
        if share <= 0 || full <= 0 {
            return (full, 0);
        }
        let float = self.node_float[self.facility_node[f] as usize] as usize;
        let room = match (self.subsidy_left.get(float), self.bank_reserve.get(float)) {
            (Some(&left), Some(&reserve)) => left.min(reserve).max(0),
            _ => 0,
        };
        let grant = Fx::from_raw(share).mul_int(full).min(room);
        (full - grant, grant)
    }

    /// A customary owner buys whenever its cash covers the inputs and its part of the aid; any
    /// other only when the aid also pays.
    fn aid_wanted(&self, f: usize, output: Fx, spend: Spend, own: i64) -> bool {
        if self.aid.habit[f] == HABIT_CUSTOMARY {
            self.affordable(f, spend, own)
        } else {
            self.aid_pays(f, output, spend, own)
        }
    }

    fn affordable(&self, f: usize, spend: Spend, cost: i64) -> bool {
        spend
            .total()
            .checked_add(cost)
            .is_some_and(|total| total <= self.facility_cash[f])
    }

    /// The aid pays when what it adds under the inputs' grade cap is worth more than its `cost`
    /// to the facility this week and the cash covers the inputs' `spend` and the aid.
    pub(super) fn aid_pays(&self, f: usize, output: Fx, spend: Spend, cost: i64) -> bool {
        let (price, terms) = (&self.markets.price, self.p.aid_terms());
        self.affordable(f, spend, cost)
            && self.lines.aid_gain(f, output, price, terms, spend.lowest) > cost
    }

    /// The state's part of the aid, paid to the facility before it buys (`ProductionClass::AidSubsidy`).
    pub(super) fn pay_aid_grant(&mut self, f: usize, grant: i64, observe: &mut Observe) {
        if grant <= 0 {
            return;
        }
        let float = self.node_float[self.facility_node[f] as usize] as usize;
        let paid = self.journal.transfer_buffered(
            Record {
                payer: Account::BankReserve(float as i32),
                payee: Account::Facility(f as i32),
                amount: grant,
                kind: TransferKind::Subsidy,
                turn: self.p.turn,
            },
            &mut self.bank_reserve[float],
            &mut self.facility_cash[f],
        );
        self.subsidy_left[float] -= paid;
        if paid > 0 {
            observe(Observation::coins(ProductionClass::AidSubsidy, paid));
        }
    }

    /// Counts a facility that runs this week, whether aided and whether its recipe has an aid line,
    /// for its float and good.
    pub(super) fn count_run(&mut self, f: usize, aided: bool) {
        let Ok(key) = usize::try_from(self.aid.key[f]) else {
            return;
        };
        self.aid_runs[key] += 1;
        self.aid_aided[key] += i32::from(aided);
        self.aid_lined[key] += i32::from(self.aid_line(f).is_some());
    }
}
