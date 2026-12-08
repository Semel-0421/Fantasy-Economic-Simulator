//! Weekly facility production in facility order (C# `ProductionJob`, ported from the Burst job).
//! Two passes per facility: check every input's stock and the total cost, then buy, pay and produce.
use super::lines::{input_grades, Lines, AID_LINE, INPUT_LINE};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::{BillTable, InputStore};
use crate::economy::MarketStore;
use crate::stats::production_accounts::{Observation, ProductionClass};
use crate::stats::{Account, Accrual, GoodsRecord, Journal, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};

/// C# `BillHolders.Bank`.
pub const BILL_HOLDER_BANK: i32 = -1;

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
    pub spread_raw: i64,
    pub bill_producers: bool,
    pub bill_discount_raw: i64,
    pub bill_weeks: i32,
    /// Weeks of a recipe's need an input store may hold.
    pub store_cap_weeks: i64,
}

/// What a facility's purchases cost: coins to the market's traders, and the road's per-unit charge
/// for units bought from a market above its node (economy-flow 12.4).
#[derive(Clone, Copy, Debug, Default)]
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

/// Output of a player-owned facility, stored in its warehouse after the job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerOutput {
    pub facility: i32,
    pub good: i32,
    pub cell: i32,
    pub quantity: i32,
    /// The road charge a unit pays to reach `cell` (economy-flow 12.3).
    pub haul: i32,
}

/// What the job reads and writes. Field names follow the C# job.
pub struct ProductionJob<'a> {
    pub p: JobParams,
    pub lines: &'a Lines,
    pub cell_plan: &'a [i64],
    pub good_base_price: &'a [i32],
    pub facility_node: &'a [i32],
    pub facility_owner: &'a [i32],
    pub facility_level: &'a [i32],
    pub facility_efficiency: &'a [i64],
    pub node_float: &'a [i32],
    pub household_account_node: &'a [i32],
    pub float_reserve: &'a [i64],
    pub subsidy_rate: &'a [i64],
    pub node_detail: &'a [u8],
    pub modifier_mul: &'a [i64],
    pub price: &'a [i32],

    pub cell_produced: &'a mut [i64],
    pub facility_output_wage: &'a mut [i64],
    pub facility_output_capacity: &'a mut [i64],
    pub facility_handed: &'a mut [i64],
    pub facility_input_cost: &'a mut [i64],
    pub facility_cash: &'a mut [i64],
    pub float: &'a mut [i64],
    pub household_cash: &'a mut [i64],
    pub bank_reserve: &'a mut [i64],
    pub subsidy_left: &'a mut [i64],
    pub stock: &'a mut [i32],
    pub supply: &'a mut [i32],
    pub demand: &'a mut [i32],
    pub input_bid: &'a mut [i32],
    pub bill_room: &'a mut [i64],
    pub bill_bank_room: &'a mut [i64],
    pub bills: &'a mut BillTable,
    pub store: &'a mut InputStore,
    pub player_output: &'a mut Vec<PlayerOutput>,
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

type Observe<'a> = dyn FnMut(Observation) + 'a;

impl ProductionJob<'_> {
    pub fn execute(&mut self) {
        self.execute_observed(|_, _| {});
    }

    pub(crate) fn execute_observed(&mut self, mut observe: impl FnMut(usize, Observation)) {
        for f in 0..self.facility_node.len() {
            self.run_facility(f, &mut |event| observe(f, event));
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

    fn run_facility(&mut self, f: usize, observe: &mut Observe) {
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
        let Some(spend) = self.inputs_in_stock(f, output) else {
            self.bid_for_inputs(f, output, input_cost);
            return;
        };
        if spend.total() > self.facility_cash[f] {
            return;
        }
        let (aided, has_aids, aid) = self.try_aids(f, output, spend.total());
        let aided = aided && spend.total() + aid.total() <= self.facility_cash[f];
        self.make_goods(f, output, aided, has_aids && !aided, observe);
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

    /// Units of line `k` on offer in its own cell and the markets above it, which a facility may
    /// buy from after its store (12.4).
    fn reach_stock(&self, k: usize) -> i64 {
        self.lines
            .inputs(k)
            .map(|(_, c, _)| i64::from(self.stock[c]).max(0))
            .sum::<i64>()
    }

    /// What `need` units of line `k` cost: the own cell first, then each market above it, nearest
    /// first, each as far as it holds. The caller has checked `reach_stock(k) >= need`.
    fn spend_on(&self, k: usize, need: i64) -> Spend {
        let mut spend = Spend::default();
        self.draw(k, need, |cell, units, haul| {
            spend.pay += units * i64::from(self.price[cell]);
            spend.haul += units * i64::from(haul);
        });
        spend
    }

    /// Splits `need` units over line `k`'s cells in buying order, calling `each(cell, units, haul)`.
    fn draw(&self, k: usize, need: i64, mut each: impl FnMut(usize, i64, i32)) {
        let mut left = need;
        for (_, c, haul) in self.lines.inputs(k) {
            if left == 0 {
                return;
            }
            let units = left.min(i64::from(self.stock[c]).max(0));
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
        self.units(k, output) * i64::from(self.price[self.lines.cell[k] as usize])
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
            if self.reach_stock(k) < need {
                return None;
            }
            cost += self.spend_on(k, need);
        }
        Some(cost)
    }

    fn bid(&mut self, cell: usize, need: i64) {
        self.input_bid[cell] =
            clamp(i64::from(self.input_bid[cell]) + need - i64::from(self.stock[cell]));
    }

    /// What it could not buy still bids the price up, while it could pay and the output is worth
    /// the inputs (DEC-078).
    fn bid_for_inputs(&mut self, f: usize, output: Fx, input_cost: i64) {
        let output_value: i64 = self
            .range(f)
            .filter(|&k| self.lines.is_input[k] == 0 && self.lines.cell[k] >= 0)
            .map(|k| self.worth(k, output))
            .sum();
        if input_cost >= self.offer_on(output_value) || input_cost > self.facility_cash[f] {
            return;
        }
        for k in self.input_range(f) {
            let cell = self.lines.cell[k];
            if cell < 0 || self.lines.is_input[k] == AID_LINE {
                continue;
            }
            let need = self.market_need(f, k, output);
            if need > 0 && self.reach_stock(k) < need {
                self.bid(cell as usize, need);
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
            let short = need > 0 && self.reach_stock(k) < need;
            if !short {
                aid_cost += self.spend_on(k, need);
                continue;
            }
            aided = false;
            if cell >= 0 && may_bid {
                self.bid(cell as usize, need);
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
        aid_value < self.offer_on(output_worth) && cost + aid_value <= self.facility_cash[f]
    }

    fn make_goods(
        &mut self,
        f: usize,
        output: Fx,
        aided: bool,
        unaided: bool,
        observe: &mut Observe,
    ) {
        let mut lowest = QualityGrade::Best;
        for k in self.range(f) {
            let quantity = self.units(k, output);
            let kind = self.lines.is_input[k];
            if kind == AID_LINE && !aided {
                continue;
            }
            if kind == 0 {
                self.make_output(f, k, quantity, unaided, lowest, observe);
                continue;
            }
            let grade = self.use_input(f, k, quantity, observe);
            if kind == INPUT_LINE {
                lowest = lowest.min(grade);
            }
        }
    }

    /// The store goes first; only the rest is bought from the market, then from the markets above.
    fn use_input(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        observe: &mut Observe,
    ) -> QualityGrade {
        let mut lowest = QualityGrade::Best;
        let mut left = quantity;
        for good in input_grades(self.lines.good[k]) {
            let taken = self.store.take(f, good, left);
            if taken == 0 {
                continue;
            }
            let quote = self.lines.inputs(k).find(|&(g, _, _)| g == good);
            let cost = quote.map(|(_, cell, _)| i64::from(self.price[cell]) * taken);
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
        let lines = self.lines;
        for (good, c, haul) in lines.inputs(k) {
            let units = left.min(i64::from(self.stock[c]).max(0));
            if units == 0 {
                continue;
            }
            lowest = lowest.min(GoodId(good).grade());
            // C# `Stock[cell] -= (int)quantity`: truncating and wrapping.
            self.stock[c] = self.stock[c].wrapping_sub(units as i32);
            self.supply[c] = clamp(i64::from(self.supply[c]) + units);
            self.demand[c] = clamp(i64::from(self.demand[c]) + units);
            let cost = units * i64::from(self.price[c]);
            self.buy_input(f, good, units, cost);
            observe(Observation::goods(
                ProductionClass::input(self.lines.is_input[k] == AID_LINE, false),
                good,
                units,
                Some(cost),
            ));
            self.pay_haul(f, units * i64::from(haul), observe);
            left -= units;
        }
        lowest
    }

    fn buy_input(&mut self, f: usize, good: i32, qty: i64, amount: i64) {
        let purse = self.node_float[self.facility_node[f] as usize];
        let buyer = Account::Facility(f as i32);
        let seller = Account::Float(purse);
        let turn = self.p.turn;
        let value = self.journal.transfer_buffered(
            Record {
                payer: buyer,
                payee: seller,
                amount,
                kind: TransferKind::Purchase,
                turn,
            },
            &mut self.facility_cash[f],
            &mut self.float[purse as usize],
        );
        self.journal.record_goods(GoodsRecord {
            seller,
            buyer,
            good,
            qty,
            value,
            turn,
        });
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

    fn make_output(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        unaided: bool,
        lowest: QualityGrade,
        observe: &mut Observe,
    ) {
        let player_owned = self.facility_owner[f] == OWNER_PLAYER;
        let mut quantity = Fx::mul_int_raw(quantity, self.lines.output_mul[k]);
        if unaided {
            quantity = Fx::mul_int_raw(quantity, self.p.unaided_output_raw);
        }
        let mut upgraded = 0;
        if self.lines.up_good[k] >= 0 {
            if self.node_detail[self.facility_node[f] as usize] != SimDetail::Detailed as u8 {
                upgraded = Fx::mul_int_raw(quantity, self.p.grade_up_chance_raw);
            } else if DetRandom::for_key(
                self.p.seed,
                self.p.turn,
                self.p.grade_stream,
                f as i32,
                k as u32,
            )
            .next_fx01()
            .raw()
                < self.p.grade_up_chance_raw
            {
                upgraded = quantity;
            }
            let (good, cell, modifier, haul) = (
                self.lines.up_good[k],
                self.lines.up_cell[k],
                self.lines.up_modifier[k],
                self.lines.up_haul[k],
            );
            let target = self.capped_output(k, (good, cell, modifier, haul), lowest);
            self.emit(f, target, upgraded, player_owned, observe);
        }
        let (good, cell, modifier, haul) = (
            self.lines.good[k],
            self.lines.cell[k],
            self.lines.modifier[k],
            self.lines.haul[k],
        );
        self.emit(
            f,
            self.capped_output(k, (good, cell, modifier, haul), lowest),
            quantity - upgraded,
            player_owned,
            observe,
        );
    }

    fn capped_output(
        &self,
        k: usize,
        target: super::lines::OutputMarket,
        lowest: QualityGrade,
    ) -> super::lines::OutputMarket {
        if GoodId(target.0).grade() <= lowest {
            return target;
        }
        self.lines
            .output_grades
            .get(k)
            .map_or(target, |grades| grades[lowest as usize])
    }

    /// Puts output on the market `(good, cell, modifier, haul)` names; the producer pays the
    /// road's per-unit charge `haul` for each unit it sells away from its node (12.3).
    fn emit(
        &mut self,
        f: usize,
        (good, cell, modifier, haul): (i32, i32, i32, i32),
        mut quantity: i64,
        player_owned: bool,
        observe: &mut Observe,
    ) {
        if cell >= 0 {
            quantity = Fx::mul_int_raw(quantity, self.modifier_mul[modifier as usize]);
        }
        let clamped = clamp(quantity);
        if clamped == 0 {
            return;
        }
        // C# `clamped * GoodBasePrice[good]` is an `int` product, widened afterwards.
        let worth = i64::from(clamped.wrapping_mul(self.good_base_price[good as usize]));
        self.facility_output_wage[f] += Fx::mul_int_raw(worth, self.p.output_wage_raw);
        if cell >= 0 {
            self.cell_produced[cell as usize] += i64::from(clamped);
        }
        let qty = i64::from(clamped);
        let price = (cell >= 0).then(|| self.price[cell as usize]);
        observe(Observation::goods(
            ProductionClass::FacilityListOutput,
            good,
            qty,
            price.map(|p| qty * i64::from(p)),
        ));
        if player_owned || cell < 0 {
            let offer = price.map(|p| {
                qty * i64::from(crate::economy::markets::trader_offer(
                    Fx::from_raw(self.p.spread_raw),
                    p,
                ))
            });
            observe(Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                qty,
                offer,
            ));
        }
        if player_owned {
            self.player_output.push(PlayerOutput {
                facility: f as i32,
                good,
                cell,
                quantity: clamped,
                haul,
            });
        } else if cell >= 0 {
            self.sell_to_market(f, good, cell as usize, clamped, observe);
            self.pay_haul(f, i64::from(clamped) * i64::from(haul), observe);
        }
    }

    /// What traders pay a seller for goods at this list worth (DEC-098).
    fn offer_on(&self, worth: i64) -> i64 {
        worth - Fx::mul_int_raw(worth, self.p.spread_raw)
    }

    /// All of it reaches the market; the producer is paid as far as the float can (DEC-061).
    fn sell_to_market(
        &mut self,
        f: usize,
        good: i32,
        cell: usize,
        clamped: i32,
        observe: &mut Observe,
    ) {
        let traders = self.node_float[self.facility_node[f] as usize] as usize;
        // C# `clamped * Price[cell]` is an `int` product, widened afterwards.
        let list = i64::from(clamped.wrapping_mul(self.price[cell]));
        let worth = self.offer_on(list);
        observe(Observation::goods(
            ProductionClass::FacilityOutput,
            good,
            i64::from(clamped),
            Some(worth.max(0)),
        ));
        let amount = worth.min((self.float[traders] - self.float_reserve[traders]).max(0));
        self.supply[cell] = clamp(i64::from(self.supply[cell]) + i64::from(clamped));
        self.facility_handed[f] += i64::from(clamped);
        let buyer = Account::Float(traders as i32);
        let seller = Account::Facility(f as i32);
        let turn = self.p.turn;
        let paid = self.journal.transfer_buffered(
            Record {
                payer: buyer,
                payee: seller,
                amount,
                kind: TransferKind::Purchase,
                turn,
            },
            &mut self.float[traders],
            &mut self.facility_cash[f],
        );
        self.journal.record_goods(GoodsRecord {
            seller,
            buyer,
            good,
            qty: i64::from(clamped),
            value: worth.max(0),
            turn,
        });
        let face = if self.p.bill_producers && self.facility_owner[f] != OWNER_PLAYER {
            self.take_bill(f, traders, worth - paid)
        } else {
            0
        };
        Observation::delivery(
            good,
            i64::from(clamped),
            worth.max(0),
            paid,
            face,
            &mut *observe,
        );
        let rate = self.subsidy_rate[traders * self.p.good_count + good as usize];
        if rate <= 0 || traders >= self.bank_reserve.len() {
            return;
        }
        let grant = Fx::mul_int_raw(list, rate).min(self.subsidy_left[traders]);
        let paid = self.journal.transfer_buffered(
            Record {
                payer: Account::BankReserve(traders as i32),
                payee: seller,
                amount: grant,
                kind: TransferKind::Subsidy,
                turn,
            },
            &mut self.bank_reserve[traders],
            &mut self.facility_cash[f],
        );
        self.subsidy_left[traders] -= paid;
        if paid > 0 {
            observe(Observation::coins(ProductionClass::ProductSubsidy, paid));
        }
    }

    fn take_bill(&mut self, f: usize, traders: usize, unpaid: i64) -> i64 {
        let face = unpaid.min(self.bill_room[traders]);
        if face <= 0 {
            return 0;
        }
        self.bill_room[traders] -= face;
        let discounted = face - Fx::mul_int_raw(face, self.p.bill_discount_raw);
        let bank = self.bill_bank_room[traders] >= discounted
            && self
                .bank_reserve
                .get(traders)
                .is_some_and(|&cash| cash >= discounted);
        self.bills.holder.push(if bank {
            BILL_HOLDER_BANK
        } else {
            bill_holder_facility(f as i32)
        });
        self.bills.purse.push(traders as i32);
        self.bills.face.push(face);
        self.bills.due_turn.push(self.p.turn + self.p.bill_weeks);
        if !bank {
            return face;
        }
        self.bill_bank_room[traders] -= discounted;
        self.journal.transfer_buffered(
            Record {
                payer: Account::BankReserve(traders as i32),
                payee: Account::Facility(f as i32),
                amount: discounted,
                kind: TransferKind::Purchase,
                turn: self.p.turn,
            },
            &mut self.bank_reserve[traders],
            &mut self.facility_cash[f],
        );
        face
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_core::Fx;

    /// One NPC facility with one 100-unit output line whose specialty can come out a grade higher.
    fn run(
        detailed: bool,
        funds: i64,
        spread_raw: i64,
        bill_room: i64,
    ) -> (Vec<i32>, Vec<i64>, Vec<i64>, Vec<Observation>) {
        let lines = Lines {
            start: vec![0, 1],
            cell: vec![0],
            good: vec![0],
            modifier: vec![0],
            quantity: vec![100],
            is_input: vec![0],
            output_mul: vec![Fx::ONE_RAW],
            up_good: vec![1],
            up_cell: vec![1],
            up_modifier: vec![1],
            haul: vec![0],
            up_haul: vec![0],
            ..Lines::default()
        };
        let p = JobParams {
            seed: 1,
            turn: 0,
            stream: 7,
            grade_stream: 8,
            variance_permille: 100,
            good_count: 2,
            grade_up_chance_raw: Fx::ONE_RAW / 4,
            expansion_bonus_raw: 0,
            unaided_output_raw: Fx::ONE_RAW,
            output_wage_raw: Fx::ONE_RAW / 2,
            spread_raw,
            bill_producers: bill_room > 0,
            bill_discount_raw: Fx::ONE_RAW / 2,
            bill_weeks: 0,
            store_cap_weeks: 8,
        };
        let (mut produced, mut wage, mut input_cost, mut cash) =
            (vec![0; 2], vec![0], vec![0], vec![0]);
        let (mut float, mut left) = (vec![funds], vec![0]);
        let (mut stock, mut supply, mut demand, mut bid) =
            (vec![0; 2], vec![0; 2], vec![0; 2], vec![0; 2]);
        let (mut room, mut bank_room) = (vec![bill_room], vec![bill_room]);
        let mut player = Vec::new();
        let mut observed = Vec::new();
        ProductionJob {
            p,
            lines: &lines,
            cell_plan: &[Fx::ONE_RAW; 2],
            good_base_price: &[4, 8],
            facility_node: &[0],
            facility_owner: &[-1],
            facility_level: &[1],
            facility_efficiency: &[Fx::ONE_RAW],
            node_float: &[0],
            household_account_node: &[0],
            float_reserve: &[0],
            subsidy_rate: &[0, 0],
            node_detail: &[u8::from(detailed)],
            modifier_mul: &[Fx::ONE_RAW; 2],
            price: &[10, 20],
            cell_produced: &mut produced,
            facility_output_wage: &mut wage,
            facility_output_capacity: &mut [0],
            facility_handed: &mut [0],
            facility_input_cost: &mut input_cost,
            facility_cash: &mut cash,
            float: &mut float,
            household_cash: &mut [0],
            bank_reserve: &mut [bill_room],
            subsidy_left: &mut left,
            stock: &mut stock,
            supply: &mut supply,
            demand: &mut demand,
            input_bid: &mut bid,
            bill_room: &mut room,
            bill_bank_room: &mut bank_room,
            bills: &mut BillTable::default(),
            store: &mut InputStore::default(),
            player_output: &mut player,
            journal: &mut Journal::default(),
        }
        .execute_observed(|_, event| observed.push(event));
        (supply, cash, wage, observed)
    }

    #[test]
    fn an_aggregate_facility_makes_the_expected_output_and_grade_up_share() {
        // No variance: 100 units; a quarter of them one grade higher.
        let (supply, cash, wage, _) = run(false, 1_000_000, 0, 0);
        assert_eq!(supply, vec![75, 25]);
        assert_eq!(cash, vec![75 * 10 + 25 * 20]);
        assert_eq!(wage, vec![25 * 8 / 2 + 75 * 4 / 2]);
    }

    #[test]
    fn producer_offers_and_list_prices_follow_actual_graded_output_with_an_empty_float() {
        let (_, cash, _, observations) = run(false, 0, Fx::ONE_RAW / 2, 0);
        assert_eq!(cash, vec![0]);
        for (good, units, list, offer) in [(0, 75, 750, 375), (1, 25, 500, 250)] {
            assert!(observations.contains(&Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                units,
                Some(offer)
            )));
            assert!(observations.contains(&Observation::goods(
                ProductionClass::FacilityListOutput,
                good,
                units,
                Some(list)
            )));
        }
    }

    #[test]
    fn accepted_delivery_keeps_float_coins_and_the_face_of_a_discounted_bill_separate() {
        let (_, cash, _, rows) = run(false, 10, 0, 100);
        // Upgraded output is emitted first. Of its 500-coin offer, 10 is paid by the
        // float and 100 is billed, discounted at the bank for 50 more coins in cash.
        assert_eq!(cash, vec![60]);
        for (class, value) in [
            (ProductionClass::DeliveredOffer, 500),
            (ProductionClass::DeliveryFloatCoins, 10),
            (ProductionClass::DeliveryBillFace, 100),
        ] {
            assert!(rows.contains(&Observation::goods(class, 1, 25, Some(value))));
        }
        assert!(rows.contains(&Observation::goods(
            ProductionClass::DeliveryFloatCoins,
            0,
            75,
            Some(0)
        )));
        assert_eq!(
            rows.iter()
                .filter(|row| row.class == ProductionClass::DeliveryBillFace)
                .count(),
            1
        );
    }

    #[test]
    fn a_detailed_facility_rolls_variance_and_grades_all_or_nothing() {
        let (supply, _, _, _) = run(true, 1_000_000, 0, 0);
        let total = supply[0] + supply[1];
        assert!((90..=110).contains(&total), "{total}");
        assert!(supply[0] == 0 || supply[1] == 0, "{supply:?}");
    }
}
