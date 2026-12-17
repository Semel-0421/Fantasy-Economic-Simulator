//! Weekly facility production in facility order (C# `ProductionJob`, ported from the Burst job).
//! Two passes per facility: check every input's stock and the total cost, then buy, pay and produce.
use super::lines::{input_grades, Lines, AID_LINE, INPUT_LINE};
use super::upkeep::wages_due;
use crate::agents::cargo::{warehouse_holder, CargoCapacity};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::{CargoTable, InputStore};
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::settlement::inventory_sale_cost;
use crate::economy::MarketStore;
use crate::probe::{Counter, Probe, Sampled};
use crate::stats::production_accounts::{Observation, ProductionClass};
use crate::stats::{Account, Accrual, GoodsRecord, Journal, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};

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
    pub output_wage_raw: i64,
    /// Weeks of a recipe's need an input store may hold.
    pub store_cap_weeks: i64,
}

/// What a facility's purchases cost: coins to the market's traders, and the road's per-unit charge
/// for units bought from a market above its node (economy-flow 12.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spend {
    pay: i64,
    haul: i64,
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
    pub subsidy_left: &'a mut [i64],
    pub store: &'a mut InputStore,
    pub cargo: &'a mut CargoTable,
    pub warehouse: CargoCapacity,
    pub journal: &'a mut Journal,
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
        for f in 0..self.facility_node.len() {
            let sampled = probe.sampled(Counter::ProductionFacility, FACILITY_SAMPLE_EVERY);
            let total = sampled.timer();
            let allowed = may_produce(f);
            sampled.stop("production/job/facility_sampled/may_produce", total);
            if allowed {
                let on_event = &mut |event| observe(f, event);
                self.run_facility(f, &in_company_tax, on_event, &sampled);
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
    ) {
        let mark = sampled.timer();
        let capacity = self.capacity_output(f);
        self.facility_output_capacity[f] = self
            .range(f)
            .filter(|&k| self.lines.is_input[k] == 0)
            .map(|k| {
                let mut units = Fx::mul_int_raw(self.units(k, capacity), self.lines.output_mul[k]);
                let modifier = self.lines.modifier[k];
                if modifier >= 0 {
                    units = Fx::mul_int_raw(units, self.modifier_mul[modifier as usize]);
                }
                units.max(0)
            })
            .sum();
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
        let (aided, has_aids, aid) = self.try_aids(f, output, spend.total());
        let aided = aided && spend.total() + aid.total() <= self.facility_cash[f];
        let room = self.has_output_room(f, output);
        sampled.stop("production/job/facility_sampled/inputs_aids_room", mark);
        if room {
            let mark = sampled.timer();
            self.make_goods(
                f,
                output,
                aided,
                has_aids && !aided,
                in_company_tax,
                observe,
            );
            sampled.stop("production/job/facility_sampled/make_goods", mark);
        }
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
                        self.modifier_mul[modifier as usize],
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

    /// Aggregate facilities use the expected output: no variance draw.
    fn planned_output(&self, f: usize, detailed: bool) -> Fx {
        let mut output = self.capacity_output(f);
        if detailed {
            output = output
                * DetRandom::for_key(self.p.seed, self.p.turn, self.p.stream, f as i32, 0)
                    .next_spread(self.p.variance_permille);
        }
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

    fn eligible_owner(&self, f: usize, owner: Account) -> bool {
        if let Account::Player(coin) = owner {
            return coin == self.continent[self.facility_node[f] as usize];
        }
        let node = match owner {
            Account::Facility(id) => self.facility_node.get(id as usize).copied(),
            Account::Merchant(id) => self.merchant_home.get(id as usize).copied(),
            Account::Group(id) => self.group_node.get(id as usize).copied(),
            Account::Households(node) if (node as usize) < self.household_cash.len() => Some(node),
            _ => None,
        };
        node.and_then(|n| self.continent.get(n as usize))
            == Some(&self.continent[self.facility_node[f] as usize])
    }

    fn owned_inputs(&self, f: usize, cell: usize, units: i32) -> Vec<LotFill> {
        self.markets
            .quote_owned_where(cell, Account::Facility(f as i32), units, |owner| {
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

    /// Units of line `k` on offer in its own cell and the markets above it, which a facility may
    /// buy from after its store (12.4).
    #[cfg(feature = "testing")]
    fn reach_stock(&self, f: usize, k: usize) -> i64 {
        self.lines
            .inputs(k)
            .map(|(_, c, _)| self.available(f, c))
            .sum::<i64>()
    }

    /// `reach_stock(f, k) < need`, reading cells only until they cover the need (a cell never
    /// offers fewer than zero units).
    fn reach_short(&self, f: usize, k: usize, need: i64) -> bool {
        let mut reach = 0;
        let short = self.lines.inputs(k).all(|(_, c, _)| {
            reach += self.available(f, c);
            reach < need
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            short,
            self.reach_stock(f, k) < need,
            "the early stop must agree"
        );
        short
    }

    /// `spend_on` when `reach_stock` covers `need`, reading each cell's stock once and no cell
    /// after the need is met: no lot offers fewer than zero units (a hold never exceeds its lot),
    /// so the cells after it could not take the reach back under the need.
    fn spend_in_reach(&self, f: usize, k: usize, need: i64) -> Option<Spend> {
        let (mut reach, mut left, mut spend) = (0, need, Spend::default());
        for (_, cell, haul) in self.lines.inputs(k) {
            if left == 0 {
                break;
            }
            let (others, owned) = self.on_offer(f, cell);
            reach += others + owned;
            let units = left.min(others + owned);
            if units > 0 {
                spend.pay += (units - owned.min(units)) * i64::from(self.markets.price[cell]);
                spend.haul += units * i64::from(haul);
                left -= units;
            }
        }
        let spend = (reach >= need).then_some(spend);
        #[cfg(feature = "testing")]
        assert_eq!(
            spend,
            (self.reach_stock(f, k) >= need).then(|| self.spend_on(f, k, need)),
            "the fused reading must match the reach test and the spend"
        );
        spend
    }

    /// What `need` units of line `k` cost: the own cell first, then each market above it, nearest
    /// first, each as far as it holds. The caller has checked `reach_stock(k) >= need`.
    #[cfg(feature = "testing")]
    fn spend_on(&self, f: usize, k: usize, need: i64) -> Spend {
        let mut spend = Spend::default();
        self.draw(f, k, need, |cell, units, haul| {
            let owned = i64::from(self.markets.owned_by(cell, Account::Facility(f as i32)));
            spend.pay += (units - owned.min(units)) * i64::from(self.markets.price[cell]);
            spend.haul += units * i64::from(haul);
        });
        spend
    }

    /// Splits `need` units over line `k`'s cells in buying order, calling `each(cell, units, haul)`.
    #[cfg(feature = "testing")]
    fn draw(&self, f: usize, k: usize, need: i64, mut each: impl FnMut(usize, i64, i32)) {
        let mut left = need;
        for (_, c, haul) in self.lines.inputs(k) {
            if left == 0 {
                return;
            }
            let units = left.min(self.available(f, c));
            if units > 0 {
                each(c, units, haul);
                left -= units;
            }
        }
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
                self.bid(f, cell as usize, need);
            }
        }
    }

    /// Tools and seed, all or none (DEC-081): `(aided, has_aids, aid_cost)`.
    fn try_aids(&mut self, f: usize, output: Fx, cost: i64) -> (bool, bool, Spend) {
        let (mut aided, mut has_aids, mut aid_cost) = (true, false, Spend::default());
        let may_bid = self.aids_are_worth_it(f, output, cost);
        for k in self.input_range(f) {
            if self.lines.is_input[k] != AID_LINE {
                continue;
            }
            has_aids = true;
            let cell = self.lines.cell[k];
            let need = self.market_need(f, k, output);
            let spend = if need > 0 {
                self.spend_in_reach(f, k, need)
            } else {
                Some(Spend::default())
            };
            if let Some(spend) = spend {
                aid_cost += spend;
                continue;
            }
            aided = false;
            if cell >= 0 && may_bid {
                self.bid(f, cell as usize, need);
            }
        }
        (aided, has_aids, aid_cost)
    }

    fn aids_are_worth_it(&self, f: usize, output: Fx, cost: i64) -> bool {
        let (mut aid_value, mut output_worth) = (0i64, 0i64);
        for k in self.range(f) {
            if self.lines.cell[k] < 0 {
                continue;
            }
            let worth = self.worth(k, output);
            if self.lines.is_input[k] == AID_LINE {
                aid_value += worth;
            } else if self.lines.is_input[k] == 0 {
                output_worth += worth;
            }
        }
        aid_value < output_worth && cost + aid_value <= self.facility_cash[f]
    }

    fn make_goods(
        &mut self,
        f: usize,
        output: Fx,
        aided: bool,
        unaided: bool,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut Observe,
    ) {
        let mut lowest = QualityGrade::Best;
        let mut cost = ProductionCost::external(0);
        let mut outputs = Vec::new();
        let mut output_lines = 0;
        for k in self.range(f) {
            let quantity = self.units(k, output);
            let kind = self.lines.is_input[k];
            if kind == AID_LINE && !aided {
                continue;
            }
            if kind == 0 {
                let previous_outputs = outputs.len();
                self.plan_output(f, k, quantity, unaided, lowest, &mut outputs);
                output_lines += usize::from(outputs.len() > previous_outputs);
                continue;
            }
            let grade = self.use_input(f, k, quantity, observe, &mut cost, in_company_tax);
            if kind == INPUT_LINE {
                lowest = lowest.min(grade);
            }
        }
        let player_owned = self.facility_owner[f] == OWNER_PLAYER;
        if player_owned && !outputs.is_empty() {
            self.plan_storage(f, &mut outputs);
        }
        let handed = outputs.iter().map(|out| i64::from(out.handed())).sum();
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
        self.emit_costed(f, outputs, output_lines > 1, cost, tax_group, observe);
    }

    fn use_stored_input(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        observe: &mut Observe,
        basis: &mut ProductionCost,
    ) -> (i64, QualityGrade) {
        let mut lowest = QualityGrade::Best;
        let mut left = quantity;
        for good in input_grades(self.lines.good[k]) {
            let owner = Account::Facility(f as i32);
            let group = self.group_of(owner);
            let lots = self.store.take_with_basis(f, good, left);
            let taken = lots.iter().map(|lot| lot.units).sum::<i64>();
            if taken == 0 {
                continue;
            }
            for lot in lots {
                basis.add(ProductionCost::from_inventory(lot.basis, group, None));
            }
            let quote = self.lines.inputs(k).find(|&(g, _, _)| g == good);
            let cost = quote.map(|(_, cell, _)| i64::from(self.markets.price[cell]) * taken);
            observe(Observation::goods(
                ProductionClass::input(self.lines.is_input[k] == AID_LINE, true),
                good,
                taken,
                cost,
            ));
            if let Some((_, _, haul)) = quote.filter(|&(_, _, haul)| haul > 0) {
                observe(Observation::coins(
                    ProductionClass::StoredDeliveryQuote,
                    i64::from(haul) * taken,
                ));
            }
            lowest = lowest.min(GoodId(good).grade());
            left -= taken;
        }
        (left, lowest)
    }

    /// The store goes first; only the rest is bought from the market, then from the markets above.
    fn use_input(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        observe: &mut Observe,
        basis: &mut ProductionCost,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> QualityGrade {
        let (mut left, mut lowest) = self.use_stored_input(f, k, quantity, observe, basis);
        let lines = self.lines;
        for (good, c, haul) in lines.inputs(k) {
            if left == 0 {
                break;
            }
            let price = i64::from(self.markets.price[c]);
            let local = self.local_market(f, c);
            let own_lots =
                self.markets
                    .withdraw_owned_with_basis(c, Account::Facility(f as i32), clamp(left));
            let own = own_lots
                .iter()
                .map(|fill| i64::from(fill.units))
                .sum::<i64>();
            for fill in own_lots {
                basis.add(self.input_basis(f, fill, None, local, in_company_tax));
            }
            if own > 0 {
                lowest = lowest.min(GoodId(good).grade());
                observe(Observation::goods(
                    ProductionClass::input(self.lines.is_input[k] == AID_LINE, true),
                    good,
                    own,
                    Some(own * price),
                ));
                self.pay_haul(f, own * i64::from(haul), observe);
                basis.add(ProductionCost::operating_expense(
                    own * i64::from(haul.max(0)),
                ));
                left -= own;
            }
            let fills = self.owned_inputs(f, c, clamp(left));
            let units: i64 = fills.iter().map(|fill| i64::from(fill.units)).sum();
            if units == 0 {
                continue;
            }
            lowest = lowest.min(GoodId(good).grade());
            assert!(self.markets.consume_owned(c, &fills));
            for fill in fills {
                self.buy_input(f, c, fill, good, price, in_company_tax);
                basis.add(self.input_basis(
                    f,
                    fill,
                    Some(i64::from(fill.units) * price),
                    local,
                    in_company_tax,
                ));
            }
            let cost = units * price;
            observe(Observation::goods(
                ProductionClass::input(self.lines.is_input[k] == AID_LINE, false),
                good,
                units,
                Some(cost),
            ));
            self.pay_haul(f, units * i64::from(haul), observe);
            basis.add(ProductionCost::operating_expense(
                units * i64::from(haul.max(0)),
            ));
            left -= units;
        }
        if left > 0 {
            basis.financial = None;
        }
        lowest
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

    fn input_basis(
        &self,
        f: usize,
        fill: LotFill,
        price: Option<i64>,
        local: bool,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> ProductionCost {
        if !local {
            return ProductionCost::UNVALUED;
        }
        let owner = Account::Facility(f as i32);
        let own_group = self.group_of(owner);
        let internal = own_group.is_some() && own_group == self.group_of(fill.owner);
        if let Some(price) = price.filter(|_| !internal) {
            return ProductionCost::external(price);
        }
        let mut cost = ProductionCost::from_inventory(fill.basis, own_group, price);
        if let (Some(price), Some(group)) = (price, own_group) {
            if in_company_tax(owner, group) && !in_company_tax(fill.owner, group) {
                cost.tax_raw = i128::from(price) * i128::from(Fx::ONE_RAW);
            }
        }
        cost
    }

    fn buy_input(
        &mut self,
        f: usize,
        cell: usize,
        lot: LotFill,
        good: i32,
        price: i64,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) {
        let seller = lot.owner;
        let qty = i64::from(lot.units);
        let buyer = Account::Facility(f as i32);
        let turn = self.p.turn;
        let (payer, payee) = match seller {
            Account::Facility(id) => {
                let id = id as usize;
                let (low, high) = self.facility_cash.split_at_mut(f.max(id));
                if f < id {
                    (&mut low[f], &mut high[0])
                } else {
                    (&mut high[0], &mut low[id])
                }
            }
            Account::Households(node) => (
                &mut self.facility_cash[f],
                &mut self.household_cash[node as usize],
            ),
            Account::Group(id) => (
                &mut self.facility_cash[f],
                &mut self.group_cash[id as usize],
            ),
            Account::Merchant(id) => (
                &mut self.facility_cash[f],
                &mut self.merchant_cash[id as usize],
            ),
            Account::Player(coin) => (
                &mut self.facility_cash[f],
                &mut self.player_cash[coin as usize],
            ),
            _ => unreachable!("eligible input seller"),
        };
        let value = self.journal.transfer_buffered(
            Record {
                payer: buyer,
                payee: seller,
                amount: qty * price,
                kind: TransferKind::Purchase,
                turn,
            },
            payer,
            payee,
        );
        assert_eq!(
            value,
            qty * price,
            "facility input purchase was fully funded"
        );
        let goods = GoodsRecord {
            seller,
            buyer,
            good,
            qty,
            value,
            turn,
        };
        if matches!(seller, Account::Player(_)) {
            self.journal.record_consignment_sale(
                self.markets.market_for_cell(cell),
                goods,
                value,
                0,
            );
        }
        let groups = (self.group_of(seller), self.group_of(buyer));
        if let Some((group, basis)) =
            inventory_sale_cost(seller, buyer, groups, lot.basis, in_company_tax)
        {
            let continent = self.continent[self.facility_node[f] as usize];
            self.journal
                .note_external_inventory(group, continent, Some(basis));
        }
        self.journal.record_goods(goods);
        if matches!(seller, Account::Player(_)) && value > 0 {
            self.journal
                .note_player_sale_costs([(qty, lot.sale_cost())]);
        }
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
