//! Households' money (C# `HouseholdCash`, section `economy.household_cash`, version 9; DEC-061, P13b).
//! The settlement and budget maths serve `economy.pricing`.
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::clock::WEEKS_PER_YEAR;
use crate::world::{Component, EditLog, EditUndo, PartialUndo, RollbackRegion, SettlementEdits};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;

/// Income quintiles per node (C# `HouseholdDemand.Quintiles`).
pub const QUINTILES: usize = 5;

/// A good the market has never offered: older than any memory of it.
pub const NEVER_OFFERED: i32 = -1_000_000;

/// A priced sale waiting for household spending to settle it this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ConsumptionSale {
    /// The arrival sequence of the lot it was sold from.
    pub sequence: u64,
    pub agency: Option<super::markets::ShelfCustody>,
    pub basis: Option<super::markets::InventoryBasis>,
    pub basis_currency: Option<i32>,
    pub buyer: i32,
    pub seller: crate::stats::Account,
    pub market: i32,
    pub good: i32,
    pub quantity: i64,
    /// So many of the units are necessities.
    pub needed: i64,
    pub value: i64,
    /// Under a protected name in force.
    pub named: bool,
    /// The reserved FX pair when the seller holds title in another currency.
    pub exchange: Option<super::settlement::exchange::CurrencyPair>,
}

impl ConsumptionSale {
    pub(crate) fn value_of_needed(&self) -> i64 {
        let part = i128::from(self.value) * i128::from(self.needed);
        (part / i128::from(self.quantity.max(1))) as i64
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HouseholdCash {
    /// Per node: the households' coins.
    pub cash: Vec<i64>,
    /// Per node: cash reserved for priced sales until the pricing pass pays the sellers.
    pub spent: Vec<i64>,
    /// Per node: last turn's wished consumption the markets could deliver, before the budget.
    pub desired: Vec<i64>,
    /// Per node: the part of `desired` that is necessities, bought first (DEC-083).
    pub desired_necessity: Vec<i64>,
    /// Per node: last turn's wished necessities at base prices, whatever the markets had of them.
    pub necessity_at_base: Vec<i64>,
    /// Per cell: household demand accumulated since the market last repriced.
    pub pending_units: Vec<i32>,
    /// Pending units that will satisfy a measured necessity when physically delivered.
    pub(crate) pending_necessity: Vec<i32>,
    /// Per cell: the last turn the market offered the good (P13d).
    pub last_offered: Vec<i32>,
    /// Per node: paid for consumption since the year began (P13c).
    pub spent_year: Vec<i64>,
    /// Per node: cash when the year began.
    pub cash_year_start: Vec<i64>,
    /// Per node: lent out since the year began, less what came back, with the interest earned.
    pub saved_year: Vec<i64>,
    /// Per node and income quintile, poorest first: each one's part of `cash` at the last settlement (DEC-115).
    pub quintile_cash: Vec<i64>,
    /// Per node: `spent_year` and `spent` as of the last settlement.
    pub spent_settled: Vec<i64>,
    /// Per cell: what households made and have not eaten (DEC-117, DEC-118).
    pub home_grown: Vec<i32>,
    /// Per market: value of household purchases from below this turn.
    pub reach_in: Vec<i64>,
    /// Per node: the part of `spent` its households paid to the markets above them this turn (the
    /// same hand-over). Not saved.
    pub reach_out: Vec<i64>,
    pub(crate) consumption_sales: Vec<ConsumptionSale>,
    /// Includes direct merchant purchases already owned by households. Snapshot before
    /// this week's harvest, used only to bound the origin of later consignments.
    pub(crate) before_harvest: Vec<i32>,
    pub(crate) spoilage: Vec<crate::stats::losses::MarketSpoilage>,
    /// The balances a closing settlement replaced, by node.
    cash_log: EditLog<usize, i64>,
}

impl HouseholdCash {
    pub fn new(node_count: usize, cell_count: usize) -> Self {
        Self {
            cash: vec![0; node_count],
            spent: vec![0; node_count],
            desired: vec![0; node_count],
            desired_necessity: vec![0; node_count],
            necessity_at_base: vec![0; node_count],
            pending_units: vec![0; cell_count],
            pending_necessity: vec![0; cell_count],
            last_offered: vec![NEVER_OFFERED; cell_count],
            spent_year: vec![0; node_count],
            cash_year_start: vec![0; node_count],
            saved_year: vec![0; node_count],
            quintile_cash: vec![0; node_count * QUINTILES],
            spent_settled: vec![0; node_count],
            home_grown: vec![0; cell_count],
            reach_in: vec![0; node_count],
            reach_out: vec![0; node_count],
            consumption_sales: Vec::new(),
            before_harvest: Vec::new(),
            spoilage: Vec::new(),
            cash_log: EditLog::default(),
        }
    }

    /// Earmark cash inside the same household account until the sale settles.
    pub(crate) fn reserve_for_consumption(&mut self, market: usize, spent: i64, reach: i64) {
        self.cash[market] -= spent;
        self.spent[market] += spent;
        self.reach_out[market] += reach;
    }

    /// A node's coins for a payment, the one write a closing settlement makes here.
    pub(crate) fn balance_mut(&mut self, node: usize) -> &mut i64 {
        self.cash_log.keep(node, self.cash[node]);
        &mut self.cash[node]
    }
}

impl SettlementEdits for HouseholdCash {
    type Place = usize;
    type Value = i64;

    fn edit_log(&self) -> &EditLog<usize, i64> {
        &self.cash_log
    }

    fn edit_log_mut(&mut self) -> &mut EditLog<usize, i64> {
        &mut self.cash_log
    }

    fn edited_mut(&mut self, node: usize) -> &mut i64 {
        &mut self.cash[node]
    }
}

impl Component for HouseholdCash {
    fn key(&self) -> &'static str {
        "economy.household_cash"
    }

    fn version(&self) -> i32 {
        9
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_i64s(w, &self.cash);
        write_i64s(w, &self.spent);
        write_i64s(w, &self.desired);
        write_i32s(w, &self.pending_units);
        write_i64s(w, &self.spent_year);
        write_i64s(w, &self.cash_year_start);
        write_i32s(w, &self.last_offered);
        write_i64s(w, &self.desired_necessity);
        write_i64s(w, &self.saved_year);
        write_i64s(w, &self.quintile_cash);
        write_i64s(w, &self.spent_settled);
        write_i32s(w, &self.home_grown);
        write_i32s(w, &self.pending_necessity);
        write_i64s(w, &self.necessity_at_base);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_i64s(r, &mut self.cash)?;
        read_i64s(r, &mut self.spent)?;
        read_i64s(r, &mut self.desired)?;
        read_i32s(r, &mut self.pending_units)?;
        read_i64s(r, &mut self.spent_year)?;
        read_i64s(r, &mut self.cash_year_start)?;
        read_i32s(r, &mut self.last_offered)?;
        read_i64s(r, &mut self.desired_necessity)?;
        read_i64s(r, &mut self.saved_year)?;
        read_i64s(r, &mut self.quintile_cash)?;
        read_i64s(r, &mut self.spent_settled)?;
        read_i32s(r, &mut self.home_grown)?;
        if version >= 8 {
            read_i32s(r, &mut self.pending_necessity)?;
            if self
                .pending_necessity
                .iter()
                .zip(&self.pending_units)
                .any(|(&necessity, &units)| !(0..=units).contains(&necessity))
            {
                return Err(IoError::InvalidLength);
            }
        } else {
            // Earlier versions counted these wishes toward fulfilment when they were placed.
            self.pending_necessity.fill(0);
        }
        if version >= 9 {
            read_i64s(r, &mut self.necessity_at_base)?;
        } else {
            self.necessity_at_base.fill(0);
        }
        Ok(())
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        EditUndo::begin(self, region)
    }
}

impl HouseholdCash {
    /// What a node's households received since the year began: wages, dividends, public wages and the like.
    pub fn year_income(&self, node: usize) -> i64 {
        self.cash[node] + self.spent[node] - self.cash_year_start[node]
            + self.spent_year[node]
            + self.saved_year[node]
    }

    /// C# `HouseholdCash.StartYear`: starts measuring a new year's income.
    pub fn start_year(&mut self) {
        for n in 0..self.cash.len() {
            self.cash_year_start[n] = self.cash[n] + self.spent[n];
            self.spent_settled[n] -= self.spent_year[n];
            self.spent_year[n] = 0;
            self.saved_year[n] = 0;
        }
    }
}

/// C# `HouseholdCash.Share`: the share (raw Q16, at most 1) of `desired` that `budget` pays for.
fn share(budget: i64, desired: i64) -> i64 {
    if desired <= 0 {
        return Fx::ONE_RAW;
    }
    if budget <= 0 {
        return 0;
    }
    if desired <= budget {
        return Fx::ONE_RAW;
    }
    (budget << Fx::FRACTION_BITS) / desired
}

/// How a node's necessities of a week are paid for: by each fifth's own coins, then by the alms of
/// the top fifth, then by the chest for the poor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreadMoney {
    /// What the five fifths wish.
    pub wished: i64,
    /// What they can pay themselves.
    pub own: i64,
    /// What the four lower fifths cannot.
    pub short: i64,
    /// The most the top fifth gives as alms.
    pub alms_limit: i64,
}

impl BreadMoney {
    /// What the alms and what the `chest` add to necessities for `bought` coins.
    pub fn added(&self, bought: i64, chest: i64) -> (i64, i64) {
        let short = (bought - self.own).clamp(0, self.short);
        let alms = short.min(self.alms_limit);
        (alms, (short - alms).min(chest.max(0)))
    }
}

impl HouseholdCash {
    pub fn bread_money(&self, node: usize, budget_weeks: i32, alms_raw: i64) -> BreadMoney {
        let start = node * QUINTILES;
        let top = start + QUINTILES - 1;
        let fifth = self.desired_necessity[node] / QUINTILES as i64;
        let (mut own, mut short) = (0i64, 0i64);
        for row in start..=top {
            let paid = self.week_budget(row, budget_weeks).min(fifth);
            own += paid;
            if row != top {
                short += fifth - paid;
            }
        }
        BreadMoney {
            wished: fifth * QUINTILES as i64,
            own,
            short,
            alms_limit: Fx::mul_int_clamped(self.quintile_cash[top].max(0), alms_raw),
        }
    }

    /// The top fifth alone gives `coins` away.
    pub fn take_from_top(&mut self, node: usize, coins: i64) {
        self.quintile_cash[node * QUINTILES + QUINTILES - 1] -= coins;
    }

    /// The lower fifths that cannot pay their week's necessities get `coins`, each by what it lacks,
    /// or all four in equal parts when none is short. The poorest get what does not divide.
    pub fn give_to_short(&mut self, node: usize, coins: i64, budget_weeks: i32) {
        const LOWER: usize = QUINTILES - 1;
        let start = node * QUINTILES;
        let fifth = self.desired_necessity[node] / QUINTILES as i64;
        let mut lacks: [i64; LOWER] =
            std::array::from_fn(|q| (fifth - self.week_budget(start + q, budget_weeks)).max(0));
        if lacks == [0; LOWER] {
            lacks = [1; LOWER];
        }
        let total: i64 = lacks.iter().sum();
        let mut left = coins;
        for (q, lack) in lacks.iter().enumerate() {
            let part = (i128::from(coins) * i128::from(*lack) / i128::from(total)) as i64;
            self.quintile_cash[start + q] += part;
            left -= part;
        }
        let poorest = lacks.iter().position(|&lack| lack > 0);
        self.quintile_cash[start + poorest.expect("one of them is short")] += left;
    }

    fn week_budget(&self, row: usize, budget_weeks: i32) -> i64 {
        self.quintile_cash[row].max(0) / i64::from(budget_weeks.max(1))
    }

    /// C# `NecessityBudgetFactor` with alms (DEC-083, DEC-115, DEC-127) and the coins of the `chest`
    /// for the poor: the share (raw Q16, at most 1) of their wished necessities a node's households
    /// can pay for this week.
    pub fn necessity_budget_factor(
        &self,
        node: usize,
        budget_weeks: i32,
        alms_raw: i64,
        chest: i64,
    ) -> i64 {
        let money = self.bread_money(node, budget_weeks, alms_raw);
        let (alms, helped) = money.added(money.wished, chest);
        share(money.own + alms + helped, money.wished)
    }

    /// C# `LuxuryWealthMul` (DEC-127): luxury demand grows with what the top quintile holds.
    pub fn luxury_wealth_mul(
        &self,
        node: usize,
        weekly_income: i64,
        per_year_raw: i64,
        cap_raw: i64,
    ) -> i64 {
        let held = self.quintile_cash[node * QUINTILES + QUINTILES - 1].max(0);
        let years = Fx::from_ratio(
            held,
            weekly_income.wrapping_mul(i64::from(WEEKS_PER_YEAR)).max(1),
        )
        .raw();
        let mul = Fx::ONE_RAW + Fx::mul_int_clamped(years, per_year_raw);
        mul.min(cap_raw)
    }

    /// C# `LuxuryBudgetFactor`: the share of their wished luxuries what each quintile has left after
    /// necessities pays for.
    pub fn luxury_budget_factor(&self, node: usize, budget_weeks: i32) -> i64 {
        let start = node * QUINTILES;
        let fifth = self.desired_necessity[node] / QUINTILES as i64;
        let mut spare = 0i64;
        for row in start..start + QUINTILES {
            spare += (self.week_budget(row, budget_weeks) - fifth).max(0);
        }
        share(spare, self.desired[node] - self.desired_necessity[node])
    }

    /// C# `Settle`: brings a node's quintiles up to its cash. Income since the last settlement goes
    /// by income share; what was spent comes first from each one's fifth of the necessities, the
    /// rest from whoever still holds money. A refund goes back to those who hold the money.
    pub fn settle(&mut self, node: usize, income_shares: &[Fx]) {
        let start = node * QUINTILES;
        let spent_now = self.spent_year[node] + self.spent[node];
        let spent = spent_now - self.spent_settled[node];
        self.spent_settled[node] = spent_now;
        let held: i64 = self.quintile_cash[start..start + QUINTILES].iter().sum();
        let income = self.cash[node] - held + spent;
        if income > 0 {
            self.share_income(start, income, income_shares);
        }
        // In a week whose refunds are more than its spending no fifth is paid.
        let fifth = spent.min(self.desired_necessity[node]).max(0) / QUINTILES as i64;
        let mut rest = spent + (-income).max(0);
        for row in start..start + QUINTILES {
            let paid = self.quintile_cash[row].max(0).min(fifth);
            self.quintile_cash[row] -= paid;
            rest -= paid;
        }
        self.take_from_holders(start, rest);
    }

    fn share_income(&mut self, start: usize, income: i64, income_shares: &[Fx]) {
        let mut left = income;
        for (q, share) in income_shares.iter().enumerate().take(QUINTILES - 1) {
            let part = share.mul_int(income);
            self.quintile_cash[start + q] += part;
            left -= part;
        }
        self.quintile_cash[start + QUINTILES - 1] += left;
    }

    /// In proportion to what each holds; a remainder falls on the top quintile, so the parts always
    /// add up to the cash.
    fn take_from_holders(&mut self, start: usize, amount: i64) {
        let rows = start..start + QUINTILES;
        let total: i64 = self.quintile_cash[rows.clone()]
            .iter()
            .map(|c| (*c).max(0))
            .sum();
        let mut left = amount;
        if total > 0 {
            for row in rows {
                let held = self.quintile_cash[row].max(0);
                let cut = (i128::from(amount) * i128::from(held) / i128::from(total)) as i64;
                self.quintile_cash[row] -= cut;
                left -= cut;
            }
        }
        self.quintile_cash[start + QUINTILES - 1] -= left;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_necessities_survive_save_without_recounting_pre_v8_wishes() {
        let mut cash = HouseholdCash::new(1, 1);
        cash.pending_units[0] = 5;
        cash.pending_necessity[0] = 2;
        cash.necessity_at_base[0] = 7;
        let mut writer = DotNetWriter::new(Vec::new());
        cash.write(&mut writer);
        let bytes = writer.into_inner();
        let mut restored = HouseholdCash::new(1, 1);
        restored.read(&mut DotNetReader::new(&bytes), 9).unwrap();
        assert_eq!(restored, cash);
        // v8 ends before the appended length and one i64 element, v7 before one i32 element more.
        let older = |version: i32, restored: &mut HouseholdCash| {
            let end = bytes.len() - if version == 8 { 12 } else { 20 };
            let read = restored.read(&mut DotNetReader::new(&bytes[..end]), version);
            read.unwrap();
        };
        older(8, &mut restored);
        assert_eq!(restored.necessity_at_base, [0]);
        assert_eq!(restored.pending_necessity, [2]);
        older(7, &mut restored);
        assert_eq!(restored.pending_units, [5]);
        assert_eq!(restored.pending_necessity, [0]);
    }

    /// What is taken goes by what each quintile holds, past a node of 30 million gold as well.
    fn check_cuts(total: i64, amount: i64) {
        let mut cash = HouseholdCash::new(1, 1);
        let held = [total / 20, total / 10, total / 8, total / 10 * 6];
        cash.quintile_cash[..4].copy_from_slice(&held);
        cash.quintile_cash[4] = total - held.iter().sum::<i64>();
        let before = cash.quintile_cash.clone();
        cash.take_from_holders(0, amount);
        let mut taken = 0;
        for (q, (had, has)) in before.iter().zip(&cash.quintile_cash).enumerate() {
            let cut = had - has;
            assert!(
                (0..=*had).contains(&cut),
                "{amount} of {total}: {cut} from quintile {q} with {had}"
            );
            taken += cut;
        }
        assert_eq!(taken, amount, "{amount} of {total}");
    }

    #[test]
    fn a_cut_from_the_holders_stays_within_what_each_holds() {
        const GOLD: i64 = 100;
        for total in [1_000, 30_000_000 * GOLD, 50_000_000 * GOLD, 1 << 50] {
            for amount in [1, total / 3, total / 2 + 1, total / 10 * 9, total] {
                check_cuts(total, amount);
            }
        }
    }

    /// An order comes mostly from those who hold the most, and so its refund goes back to them.
    #[test]
    fn a_refund_goes_back_to_those_who_paid() {
        let mut cash = HouseholdCash::new(1, 1);
        cash.quintile_cash = vec![400, 800, 1_600, 3_200, 14_000];
        cash.cash[0] = 20_000;
        cash.desired_necessity[0] = 500;
        let mut week = |paid: i64| {
            cash.cash[0] -= paid;
            cash.spent_year[0] += paid;
            cash.settle(0, &[]);
            assert_eq!(cash.quintile_cash.iter().sum::<i64>(), cash.cash[0]);
            cash.quintile_cash.clone()
        };
        let order = 6_000;
        week(500 + order);
        let after = week(-order);
        for (has, had) in after.iter().zip([300, 700, 1_500, 3_100, 13_900]) {
            assert!((has - had).abs() <= 1, "{after:?}");
        }
    }

    /// Without income any holding is many years' worth: the demand stops at the cap.
    #[test]
    fn wealth_without_income_gives_the_most_luxury() {
        let cap = Fx::from_int(4).raw();
        for held in [100, 3_000_000_000, 5_000_000_000, 1 << 46] {
            let mut cash = HouseholdCash::new(1, 1);
            cash.quintile_cash[QUINTILES - 1] = held;
            assert_eq!(
                cash.luxury_wealth_mul(0, 0, Fx::ONE_RAW, cap),
                cap,
                "{held}"
            );
        }
    }
}
