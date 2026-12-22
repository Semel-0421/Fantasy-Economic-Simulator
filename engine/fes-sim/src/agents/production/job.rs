//! Weekly facility production in facility order (C# `ProductionJob`, ported from the Burst job).
//! Two passes per facility: check every input's stock and the total cost, then buy, pay and produce.
use super::lines::{input_grades, AidTerms, Lines, AID_LINE, INPUT_LINE};
use super::upkeep::wages_due;
use crate::agents::cargo::{warehouse_holder, CargoCapacity};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::{CargoTable, InputStore};
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::metal_purchases::MetalWeek;
use crate::economy::sovereign_sales::SovereignPurses;
use crate::economy::MarketStore;
use crate::probe::{Counter, Probe, Sampled};
use crate::stats::production_accounts::{Observation, ProductionClass};
use crate::stats::{Account, Accrual, Journal, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};
use std::collections::BTreeMap;

/// C# `BillHolders.Bank`.
pub const BILL_HOLDER_BANK: i32 = -1;
/// One in this many facilities is timed in parts (the others only counted).
const FACILITY_SAMPLE_EVERY: u64 = 32;

/// C# `BillHolders.Facility`.
pub fn bill_holder_facility(facility: i32) -> i32 {
    -3 - facility
}

/// Config and turn constants of the job.
#[derive(Clone, Copy, Debug)]
pub struct JobParams {
    pub seed: u64,
    pub turn: i32,
    pub stream: u32,
    pub grade_stream: u32,
    pub variance_permille: i32,
    pub good_count: usize,
    pub grade_up_chance_raw: i64,
    pub expansion_bonus_raw: i64,
    pub unaided_output_raw: i64,
    /// Share of a quality-aided line made one grade higher.
    pub aided_grade_up_raw: i64,
    pub output_wage_raw: i64,
    /// Weeks of a recipe's need an input store may hold.
    pub store_cap_weeks: i64,
}

impl JobParams {
    fn aid_terms(&self) -> AidTerms {
        AidTerms {
            unaided_output: Fx::from_raw(self.unaided_output_raw),
            aided_grade_up: Fx::from_raw(self.aided_grade_up_raw),
        }
    }
}

/// What a facility's purchases cost: coins to the market's traders, and the road's per-unit charge
/// for units bought from a market above its node (economy-flow 12.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spend {
    pay: i64,
    haul: i64,
    /// The lowest grade taken, from the store or the reach: the outputs' cap.
    lowest: QualityGrade,
}

impl Default for Spend {
    fn default() -> Self {
        Self {
            pay: 0,
            haul: 0,
            lowest: QualityGrade::Best,
        }
    }
}

impl Spend {
    fn total(self) -> i64 {
        self.pay + self.haul
    }
}

impl std::ops::AddAssign for Spend {
    fn add_assign(&mut self, other: Spend) {
        self.pay += other.pay;
        self.haul += other.haul;
        self.lowest = self.lowest.min(other.lowest);
    }
}

/// What the job reads and writes. Field names follow the C# job.
pub struct ProductionJob<'a> {
    pub p: JobParams,
    pub lines: &'a Lines,
    pub cell_plan: &'a [i64],
    pub facility_node: &'a [i32],
    pub facility_owner: &'a [i32],
    pub facility_group: &'a [i32],
    pub facility_base_wage: &'a [i64],
    pub facility_level: &'a [i32],
    pub facility_efficiency: &'a [i64],
    pub node_float: &'a [i32],
    pub markets: &'a mut MarketStore,
    pub continent: &'a [i32],
    pub merchant_home: &'a [i32],
    pub merchant_group: &'a [i32],
    pub merchant_cash: &'a mut [i64],
    pub player_cash: &'a mut [i64],
    pub group_node: &'a [i32],
    pub group_cash: &'a mut [i64],
    pub household_account_node: &'a [i32],
    pub subsidy_rate: &'a [i64],
    pub node_detail: &'a [u8],
    pub modifier_mul: &'a [i64],

    pub cell_produced: &'a mut [i64],
    pub facility_output_wage: &'a mut [i64],
    pub facility_output_capacity: &'a mut [i64],
    pub facility_handed: &'a mut [i64],
    pub facility_input_cost: &'a mut [i64],
    pub facility_cash: &'a mut [i64],
    pub household_cash: &'a mut [i64],
    pub bank_reserve: &'a mut [i64],
    pub sovereign: &'a mut SovereignPurses,
    pub subsidy_left: &'a mut [i64],
    pub store: &'a mut InputStore,
    pub cargo: &'a mut CargoTable,
    pub warehouse: CargoCapacity,
    pub journal: &'a mut Journal,
    /// Units each mine of a coin metal may dig this week, by facility (Plan 4m G5).
    pub metal_allowance: &'a BTreeMap<usize, i64>,
    /// What the nations may still take of coin metal, and what the mines dug and sold to them.
    pub metal: &'a mut MetalWeek,
    #[cfg(feature = "testing")]
    pub staged: Option<&'a super::StagedOutputs>,
}

/// A facility's output before variance and the demand plan, from its efficiency (raw Fx), level and
/// the expansion bonus (raw Fx).
pub fn capacity_output(efficiency_raw: i64, level: i32, expansion_bonus_raw: i64) -> Fx {
    let level = i64::from(level);
    Fx::from_raw(efficiency_raw)
        * Fx::from_int(level)
        * (Fx::ONE + Fx::from_raw(expansion_bonus_raw) * Fx::from_int(level - 1))
}

fn clamp(value: i64) -> i32 {
    MarketStore::clamp_to_non_negative_int(value)
}

mod output;
mod purchase;
mod reach;
pub(crate) mod survey;

use survey::CellMarks;

/// Finished outputs, and whether several output lines share the batch's cost.
type Batch = (Vec<output::Output>, bool);

/// What a facility is about to make.
struct WeekPlan {
    output: Fx,
    aided: bool,
    /// A coin-metal mine's finished outputs, planned before the room check.
    metal: Option<Batch>,
}

type Observe<'a> = dyn FnMut(Observation) + 'a;

#[derive(Clone, Copy)]
struct FinancialCost {
    book: i64,
    group: i64,
}

#[derive(Clone, Copy)]
struct ProductionCost {
    financial: Option<FinancialCost>,
    tax_raw: i128,
}

impl ProductionCost {
    const UNVALUED: Self = Self {
        financial: None,
        tax_raw: 0,
    };

    fn add(&mut self, cost: Self) {
        self.financial = self
            .financial
            .zip(cost.financial)
            .and_then(|(total, cost)| {
                Some(FinancialCost {
                    book: total.book.checked_add(cost.book)?,
                    group: total.group.checked_add(cost.group)?,
                })
            });
        self.tax_raw = self.tax_raw.saturating_add(cost.tax_raw);
    }

    fn external(cost: i64) -> Self {
        Self {
            financial: (cost >= 0).then_some(FinancialCost {
                book: cost,
                group: cost,
            }),
            tax_raw: i128::from(cost.max(0)) * i128::from(Fx::ONE_RAW),
        }
    }

    /// Payroll and local haul fees are already deducted as company operating expenses.
    fn operating_expense(cost: i64) -> Self {
        Self {
            tax_raw: 0,
            ..Self::external(cost)
        }
    }

    fn from_inventory(
        basis: Option<InventoryBasis>,
        group: Option<i32>,
        price: Option<i64>,
    ) -> Self {
        let Some(basis) = basis else {
            return Self::UNVALUED;
        };
        Self {
            financial: basis.book_cost().map(|book| FinancialCost {
                book: price.unwrap_or(book),
                group: basis
                    .group
                    .filter(|&(id, _)| Some(id) == group)
                    .map_or(book, |(_, cost)| cost),
            }),
            tax_raw: group.map_or(0, |group| basis.tax_cost_raw(group)),
        }
    }

    fn allocate(
        self,
        from: i64,
        weight: i64,
        total: i64,
        group: Option<i32>,
        tax_group: Option<i32>,
        haul: i64,
    ) -> Option<InventoryBasis> {
        let total = i128::from(total);
        let share = |cost: i128, quantity: i64| {
            let quantity = i128::from(quantity);
            (cost / total) * quantity + (cost % total) * quantity / total
        };
        let part = |cost| share(cost, from + weight) - share(cost, from);
        let financial = self.financial.and_then(|cost| {
            Some(FinancialCost {
                book: (part(i128::from(cost.book)) as i64).checked_add(haul)?,
                group: (part(i128::from(cost.group)) as i64).checked_add(haul)?,
            })
        });
        let Some(financial) = financial else {
            return tax_group.map(|group| InventoryBasis::tax_only(group, part(self.tax_raw)));
        };
        let basis = InventoryBasis {
            book: financial.book,
            group: group.map(|group| (group, financial.group)),
            tax: None,
        };
        Some(tax_group.map_or(basis, |group| basis.with_tax(group, part(self.tax_raw))))
    }
}

impl ProductionJob<'_> {
    pub fn execute(&mut self) {
        self.execute_observed(|_| true, |_, _| false, |_, _| {});
    }

    pub(crate) fn execute_observed(
        &mut self,
        may_produce: impl Fn(usize) -> bool,
        in_company_tax: impl Fn(Account, i32) -> bool,
        observe: impl FnMut(usize, Observation),
    ) {
        self.execute_probed(&Probe::default(), may_produce, in_company_tax, observe);
    }

    /// `execute_observed` with one facility in `FACILITY_SAMPLE_EVERY` timed in parts.
    pub(crate) fn execute_probed(
        &mut self,
        probe: &Probe,
        may_produce: impl Fn(usize) -> bool,
        in_company_tax: impl Fn(Account, i32) -> bool,
        mut observe: impl FnMut(usize, Observation),
    ) {
        let mut marks = CellMarks::off();
        for f in 0..self.facility_node.len() {
            let sampled = probe.sampled(Counter::ProductionFacility, FACILITY_SAMPLE_EVERY);
            let total = sampled.timer();
            let allowed = may_produce(f);
            sampled.stop("production/job/facility_sampled/may_produce", total);
            if allowed {
                let on_event = &mut |event| observe(f, event);
                self.run_facility(f, &in_company_tax, on_event, &sampled, &mut marks);
            }
            sampled.stop("production/job/facility_sampled/total", total);
        }
    }

    fn range(&self, f: usize) -> std::ops::Range<usize> {
        self.lines.start[f]..self.lines.start[f + 1]
    }

    /// Input and aid lines come first: the C# loops `k < end && LineIsInput[k] != 0`.
    fn input_range(&self, f: usize) -> std::ops::Range<usize> {
        let r = self.range(f);
        let end = r
            .clone()
            .find(|&k| self.lines.is_input[k] == 0)
            .unwrap_or(r.end);
        r.start..end
    }

    fn run_facility(
        &mut self,
        f: usize,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut Observe,
        sampled: &Sampled<'_>,
        marks: &mut CellMarks,
    ) {
        let mark = sampled.timer();
        self.facility_output_capacity[f] = self.output_capacity(f);
        self.facility_handed[f] = 0;
        self.facility_output_wage[f] = 0;
        let node = self.facility_node[f] as usize;
        let detailed = self.node_detail[node] == SimDetail::Detailed as u8;
        let output = self.planned_output(f, detailed);
        self.set_store_caps(f);
        let input_cost = self.input_cost(f, output);
        self.facility_input_cost[f] = input_cost;
        sampled.stop("production/job/facility_sampled/plan", mark);
        let mark = sampled.timer();
        let Some(spend) = self.inputs_in_stock(f, output) else {
            self.bid_for_inputs(f, output, input_cost);
            sampled.stop("production/job/facility_sampled/bid_for_inputs", mark);
            return;
        };
        if spend.total() > self.facility_cash[f] {
            return;
        }
        let aided = self.try_aids(f, output, spend);
        let week = self.week_with_room(f, output, aided);
        sampled.stop("production/job/facility_sampled/inputs_aids_room", mark);
        if let Some(week) = week {
            let mark = sampled.timer();
            self.make_goods(f, week, in_company_tax, observe, marks);
            sampled.stop("production/job/facility_sampled/make_goods", mark);
        }
    }

    /// Units the facility's outputs make at capacity, after their multipliers.
    fn output_capacity(&self, f: usize) -> i64 {
        self.output_units(f, self.capacity_output(f))
    }

    /// Units the facility's outputs make at `output` with its aid, after their multipliers.
    fn output_units(&self, f: usize, output: Fx) -> i64 {
        self.range(f)
            .filter(|&k| self.lines.is_input[k] == 0)
            .map(|k| {
                let mut units = Fx::mul_int_raw(self.units(k, output), self.lines.output_mul[k]);
                let modifier = self.lines.modifier[k];
                if modifier >= 0 {
                    units =
                        Fx::mul_int_raw(units, self.output_modifier(self.lines.good[k], modifier));
                }
                units.max(0)
            })
            .sum()
    }

    /// The week's work, or `None` when a full destination must delay it before the recipe uses its
    /// inputs. A mine's batch is known by then: it is planned whole, and only what the crown and
    /// the store leave of it needs room (Plan 4m P1).
    fn week_with_room(&self, f: usize, output: Fx, aided: bool) -> Option<WeekPlan> {
        let metal = self
            .metal_allowance
            .contains_key(&f)
            .then(|| self.plan_outputs(f, output, aided, QualityGrade::Best, [0; 2]));
        let room = match &metal {
            Some((outputs, _)) => self.outputs_fit(f, outputs),
            None => self.has_output_room(f, output),
        };
        room.then_some(WeekPlan {
            output,
            aided,
            metal,
        })
    }

    /// A full destination must delay production before recipes consume their inputs.
    fn has_output_room(&self, f: usize, output: Fx) -> bool {
        let lines = self.range(f).filter(|&k| self.lines.is_input[k] == 0);
        let count = lines.clone().count() as i64;
        lines.into_iter().all(|k| {
            let units = Fx::mul_int_raw(self.units(k, output), self.lines.output_mul[k]);
            let normal = (
                self.lines.good[k],
                self.lines.cell[k],
                self.lines.modifier[k],
                0,
            );
            let upgrade = (
                self.lines.up_good[k],
                self.lines.up_cell[k],
                self.lines.up_modifier[k],
                0,
            );
            let grades = self
                .lines
                .output_grades
                .get(k)
                .map_or(&[][..], |g| g.as_slice());
            [normal, upgrade]
                .iter()
                .chain(grades)
                .filter(|(_, cell, _, _)| *cell >= 0)
                .all(|&(good, cell, modifier, _)| {
                    // Several recipe outputs may land in the same cell after a quality downgrade.
                    let upper = i64::from(clamp(Fx::mul_int_raw(
                        units,
                        self.output_modifier(good, modifier),
                    ))) * count;
                    let room = i64::from(self.markets.consign_room(cell as usize));
                    upper <= room
                        || (count == 1
                            && self.facility_owner[f] == OWNER_PLAYER
                            && upper <= room + i64::from(self.warehouse_room(f, good)))
                })
        })
    }

    fn warehouse_room(&self, f: usize, good: i32) -> i32 {
        let holder = warehouse_holder(f as i32);
        let m = &self.markets;
        let load = self.cargo.load_of(holder, &m.good_weight, &m.good_size);
        self.warehouse
            .max_additional(
                load,
                m.good_weight[good as usize],
                m.good_size[good as usize],
            )
            .min(i32::MAX - self.cargo.quantity_of(holder, good))
    }

    /// The week's output, for which the facility buys its inputs and aid.
    fn planned_output(&self, f: usize, detailed: bool) -> Fx {
        let full = self.full_output(f, detailed);
        let market = self.market_output(f, full);
        let Some(&allowance) = self.metal_allowance.get(&f) else {
            return market;
        };
        // G5a: the crown's need comes on top of what the market asks for.
        let wanted = match self.metal.crown_shares.get(&f) {
            Some(&share) if share > 0 => {
                self.output_under(f, full, self.output_units(f, market) + share)
            }
            _ => market,
        };
        self.output_under(f, wanted, allowance)
    }

    /// The least output that still makes `wanted` units, at most `output`. For a mine's allowance
    /// (G5) `cap_metal` cuts what the rounding leaves over it.
    fn output_under(&self, f: usize, output: Fx, wanted: i64) -> Fx {
        let units = self.output_units(f, output);
        if units <= wanted {
            return output;
        }
        let part = |n: i64| i128::from(output.raw()) * i128::from(n) / i128::from(units);
        // At most `output.raw()`, as `n` is at most `units`.
        (wanted..units)
            .map(|n| Fx::from_raw(part(n) as i64 + 1))
            .find(|&less| self.output_units(f, less) >= wanted)
            .unwrap_or(output)
    }

    /// The week's output at capacity. Aggregate facilities use the expected output: no variance draw.
    fn full_output(&self, f: usize, detailed: bool) -> Fx {
        let output = self.capacity_output(f);
        if !detailed {
            return output;
        }
        output
            * DetRandom::for_key(self.p.seed, self.p.turn, self.p.stream, f as i32, 0)
                .next_spread(self.p.variance_permille)
    }

    /// The part of `output` the market's forecast asks for; the player's facilities do not follow it.
    fn market_output(&self, f: usize, mut output: Fx) -> Fx {
        if self.facility_owner[f] == OWNER_PLAYER {
            return output;
        }
        if let Some(k) = self.range(f).find(|&k| self.lines.is_input[k] == 0) {
            let cell = self.lines.cell[k];
            if cell >= 0 {
                output = output * Fx::from_raw(self.cell_plan[cell as usize]);
            }
        }
        output
    }

    /// The facility's output before variance and the demand plan: what its stores are sized to.
    fn capacity_output(&self, f: usize) -> Fx {
        capacity_output(
            self.facility_efficiency[f],
            self.facility_level[f],
            self.p.expansion_bonus_raw,
        )
    }

    /// An input store holds at most `store_cap_weeks` of the recipe's need.
    fn set_store_caps(&mut self, f: usize) {
        let capacity = self.capacity_output(f);
        for k in self.input_range(f) {
            let cap = self.units(k, capacity) * self.p.store_cap_weeks;
            self.store.set_cap(f, self.lines.good[k], cap);
        }
    }

    /// What line `k` still needs from the market after the facility's store: the store goes first.
    fn market_need(&self, f: usize, k: usize, output: Fx) -> i64 {
        let need = self.units(k, output);
        let held: i64 = input_grades(self.lines.good[k])
            .iter()
            .map(|&g| self.store.held(f, g))
            .sum();
        need - held.min(need)
    }

    /// The lowest grade the store gives line `k` toward `output`, as `use_stored_input` takes it.
    fn stored_grade(&self, f: usize, k: usize, output: Fx) -> QualityGrade {
        let mut left = self.units(k, output);
        let mut lowest = QualityGrade::Best;
        for good in input_grades(self.lines.good[k]) {
            let taken = left.min(self.store.held(f, good));
            if taken > 0 {
                lowest = lowest.min(GoodId(good).grade());
                left -= taken;
            }
        }
        lowest
    }

    fn eligible_owner(&self, f: usize, owner: Account) -> bool {
        let home = self.continent[self.facility_node[f] as usize];
        if let Account::Player(coin) = owner {
            return coin == home;
        }
        if let Some(seat) = self.sovereign.continent(owner) {
            return seat == home;
        }
        let node = match owner {
            Account::Facility(id) => self.facility_node.get(id as usize).copied(),
            Account::Merchant(id) => self.merchant_home.get(id as usize).copied(),
            Account::Group(id) => self.group_node.get(id as usize).copied(),
            Account::Households(node) if (node as usize) < self.household_cash.len() => Some(node),
            _ => None,
        };
        node.and_then(|n| self.continent.get(n as usize)) == Some(&home)
    }

    fn owned_inputs(&self, f: usize, cell: usize, units: i32) -> Vec<LotFill> {
        self.markets
            .quote_open_where(cell, Account::Facility(f as i32), units, |owner| {
                self.eligible_owner(f, owner)
            })
    }

    fn available(&self, f: usize, cell: usize) -> i64 {
        let (others, own) = self.on_offer(f, cell);
        others + own
    }

    /// Units `f` may buy in `cell` from other sellers, and its own units there.
    fn on_offer(&self, f: usize, cell: usize) -> (i64, i64) {
        let buyer = Account::Facility(f as i32);
        let eligible = |owner| self.eligible_owner(f, owner);
        let (others, own) = self.markets.buyable_units(cell, buyer, eligible);
        (i64::from(others), i64::from(own))
    }

    fn units(&self, k: usize, output: Fx) -> i64 {
        Fx::mul_int_raw(i64::from(self.lines.quantity[k]), output.raw())
    }

    fn worth(&self, k: usize, output: Fx) -> i64 {
        self.units(k, output) * i64::from(self.markets.price[self.lines.cell[k] as usize])
    }

    fn input_cost(&self, f: usize, output: Fx) -> i64 {
        self.input_range(f)
            .filter(|&k| self.lines.cell[k] >= 0)
            .map(|k| self.worth(k, output))
            .sum()
    }

    /// The cost of the required inputs, or `None` when one is short of stock or has no market.
    fn inputs_in_stock(&self, f: usize, output: Fx) -> Option<Spend> {
        let mut cost = Spend::default();
        for k in self.input_range(f) {
            if self.lines.is_input[k] == AID_LINE {
                continue;
            }
            cost.lowest = cost.lowest.min(self.stored_grade(f, k, output));
            let need = self.market_need(f, k, output);
            if need == 0 {
                continue;
            }
            cost += self.spend_in_reach(f, k, need)?;
        }
        Some(cost)
    }

    fn bid(&mut self, f: usize, cell: usize, need: i64) {
        self.markets.input_bid[cell] =
            clamp(i64::from(self.markets.input_bid[cell]) + need - self.available(f, cell));
    }

    /// What it could not buy still bids the price up, while it could pay and the output is worth
    /// the inputs (DEC-078).
    fn bid_for_inputs(&mut self, f: usize, output: Fx, input_cost: i64) {
        let output_value: i64 = self
            .range(f)
            .filter(|&k| self.lines.is_input[k] == 0 && self.lines.cell[k] >= 0)
            .map(|k| self.worth(k, output))
            .sum();
        // Seasons base line (scratch): what the facility wants, before the guard.
        #[cfg(feature = "testing")]
        for k in self.input_range(f) {
            let cell = self.lines.cell[k];
            if cell < 0 || self.lines.is_input[k] == AID_LINE {
                continue;
            }
            let need = self.market_need(f, k, output);
            if need > 0 && self.reach_short(f, k, need) {
                let cells = self.markets.price.len();
                crate::seasons_baseline::add_bid(cells, f, cell as usize, need);
            }
        }
        if input_cost >= output_value || input_cost > self.facility_cash[f] {
            return;
        }
        for k in self.input_range(f) {
            let cell = self.lines.cell[k];
            if cell < 0 || self.lines.is_input[k] == AID_LINE {
                continue;
            }
            let need = self.market_need(f, k, output);
            if need > 0 && self.reach_short(f, k, need) {
                #[cfg(feature = "testing")]
                crate::seasons_baseline::add_placed(
                    self.markets.price.len(),
                    f,
                    cell as usize,
                    need,
                );
                self.bid(f, cell as usize, need);
            }
        }
    }

    /// Whether the facility buys its aid this week; a short aid is bid for when buying it would
    /// pay (aid redesign 5.2).
    fn try_aids(&mut self, f: usize, output: Fx, spend: Spend) -> bool {
        let Some(k) = self
            .input_range(f)
            .find(|&k| self.lines.is_input[k] == AID_LINE)
        else {
            return false;
        };
        let need = self.market_need(f, k, output);
        let cost = if need > 0 {
            self.spend_in_reach(f, k, need)
        } else {
            Some(Spend::default())
        };
        if let Some(cost) = cost {
            return self.aid_pays(f, output, spend, cost.total());
        }
        if self.may_bid_for_aid(f, k, output, spend, need) {
            self.bid(f, self.lines.cell[k] as usize, need);
        }
        false
    }

    /// A short aid is bid for when it would pay at its own cell's price; the player's facilities
    /// keep the earlier limit of an aid worth less than their output.
    fn may_bid_for_aid(&self, f: usize, k: usize, output: Fx, spend: Spend, need: i64) -> bool {
        let cell = self.lines.cell[k];
        if cell < 0 {
            return false;
        }
        let cost = need.saturating_mul(i64::from(self.markets.price[cell as usize]));
        self.aid_pays(f, output, spend, cost)
            && (self.facility_owner[f] != OWNER_PLAYER
                || self.worth(k, output) < self.output_worth(f, output))
    }

    fn output_worth(&self, f: usize, output: Fx) -> i64 {
        self.range(f)
            .filter(|&k| self.lines.is_input[k] == 0 && self.lines.cell[k] >= 0)
            .map(|k| self.worth(k, output))
            .sum()
    }

    /// The aid is bought when what it adds under the inputs' grade cap is worth more than its
    /// `cost` this week and the cash covers the inputs' `spend` and the aid. The player's
    /// facilities buy whenever they can.
    fn aid_pays(&self, f: usize, output: Fx, spend: Spend, cost: i64) -> bool {
        let affordable = spend
            .total()
            .checked_add(cost)
            .is_some_and(|total| total <= self.facility_cash[f]);
        let (price, terms) = (&self.markets.price, self.p.aid_terms());
        affordable
            && (self.facility_owner[f] == OWNER_PLAYER
                || self.lines.aid_gain(f, output, price, terms, spend.lowest) > cost)
    }

    fn make_goods(
        &mut self,
        f: usize,
        week: WeekPlan,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut Observe,
        marks: &mut CellMarks,
    ) {
        let mut lowest = QualityGrade::Best;
        let mut cost = ProductionCost::external(0);
        let mut used = [0; 2];
        for k in self.range(f) {
            let quantity = self.units(k, week.output);
            let kind = self.lines.is_input[k];
            if kind == 0 || kind == AID_LINE && !week.aided {
                continue;
            }
            let grade = self.use_input(
                f,
                k,
                quantity,
                observe,
                &mut cost,
                &mut used,
                in_company_tax,
                marks,
            );
            if kind == INPUT_LINE {
                lowest = lowest.min(grade);
            }
        }
        let (mut outputs, joint) = week
            .metal
            .unwrap_or_else(|| self.plan_outputs(f, week.output, week.aided, lowest, used));
        self.record_metal(f, &outputs, used);
        // The crown pays before anything else of the batch moves.
        self.sell_to_crown(f, &mut outputs, observe);
        let handed = outputs
            .iter()
            .map(|out| i64::from(out.taken) + i64::from(out.sent()))
            .sum();
        self.facility_output_wage[f] = outputs
            .iter()
            .map(|out| {
                // C# `clamped * GoodBasePrice[good]` is an `int` product, widened afterwards.
                let value = i64::from(
                    out.units
                        .wrapping_mul(self.markets.good_base_price[out.good as usize]),
                );
                Fx::mul_int_raw(value, self.p.output_wage_raw)
            })
            .sum();
        let payroll = self.facility_base_wage.get(f).map(|&base| {
            ProductionCost::operating_expense(wages_due(
                base,
                self.facility_output_capacity[f],
                handed,
                self.facility_output_wage[f],
            ))
        });
        cost.add(payroll.unwrap_or(ProductionCost::UNVALUED));
        let owner = Account::Facility(f as i32);
        let tax_group = self
            .group_of(owner)
            .filter(|&group| in_company_tax(owner, group));
        self.emit_costed(f, outputs, joint, cost, tax_group, observe, marks);
    }

    fn group_of(&self, owner: Account) -> Option<i32> {
        match owner {
            Account::Facility(id) => self.facility_group.get(id as usize).copied(),
            Account::Merchant(id) => self.merchant_group.get(id as usize).copied(),
            Account::Group(id) => Some(id),
            _ => None,
        }
        .filter(|&group| group >= 0)
    }

    fn local_market(&self, f: usize, cell: usize) -> bool {
        let market = self.markets.market_for_cell(cell) as usize;
        self.continent.get(market) == Some(&self.continent[self.facility_node[f] as usize])
    }

    fn pay_haul(&mut self, f: usize, amount: i64, observe: &mut Observe) {
        if amount <= 0 {
            return;
        }
        let node = self.household_account_node[self.facility_node[f] as usize];
        let payer = Account::Facility(f as i32);
        let payee = Account::Households(node);
        let kind = TransferKind::Fee;
        let turn = self.p.turn;
        let paid = self.journal.transfer_buffered(
            Record {
                payer,
                payee,
                amount,
                kind,
                turn,
            },
            &mut self.facility_cash[f],
            &mut self.household_cash[node as usize],
        );
        Observation::haul(amount, paid, observe);
        self.journal.accrue(Accrual {
            week: turn,
            payer,
            payee,
            amount: amount - paid,
            kind,
        });
    }
}

#[cfg(test)]
mod tests;
