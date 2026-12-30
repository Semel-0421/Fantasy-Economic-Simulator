use super::survey::CellMarks;
use super::{
    clamp, Batch, InventoryBasis, Observation, Observe, ProductionClass, ProductionCost,
    ProductionJob,
};
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::input_store::InputLot;
use crate::agents::production::lines::{input_grades, AID_QUALITY, AID_QUANTITY, INPUT_LINE};
use crate::agents::regional_guilds::names::law::Seals;
use crate::economy::metal_purchases::Preempted;
use crate::economy::metals_math::{cut_to_metal, preempt_units};
use crate::stats::{Account, GoodsRecord, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};
use std::collections::BTreeMap;

pub(super) struct Output {
    pub(super) good: i32,
    pub(super) cell: i32,
    pub(super) haul: i32,
    pub(super) units: i32,
    pub(super) stored: i32,
    /// Units kept as the facility's own seed, and the input line's good whose slot takes them.
    pub(super) kept: i32,
    pub(super) seed_line: i32,
    /// Units the crown takes at the mine (Plan 4m P1).
    pub(super) taken: i32,
}

impl Output {
    /// Units consigned to the market.
    pub(super) fn sent(&self) -> i32 {
        if self.cell >= 0 {
            self.units - self.stored - self.kept - self.taken
        } else {
            0
        }
    }
}

/// Cost bases of an output's stored, kept and consigned units.
type Bases = (
    Option<InventoryBasis>,
    Option<InventoryBasis>,
    Option<InventoryBasis>,
);

impl ProductionJob<'_> {
    /// The batch the recipe finishes this week, and what of each output is kept, taken by the crown
    /// and stored. `aid` is what the state still has to pay of the aid, `None` without one.
    pub(super) fn plan_outputs(
        &self,
        f: usize,
        output: Fx,
        aid: Option<i64>,
        lowest: QualityGrade,
        used: [i64; 2],
    ) -> Batch {
        let mut outputs = Vec::new();
        let mut output_lines = 0;
        for k in self.range(f).filter(|&k| self.lines.is_input[k] == 0) {
            let previous_outputs = outputs.len();
            self.plan_output(
                f,
                k,
                self.units(k, output),
                aid.is_some(),
                lowest,
                &mut outputs,
            );
            output_lines += usize::from(outputs.len() > previous_outputs);
        }
        #[cfg(feature = "testing")]
        if let Some(staged) = self.staged.and_then(|s| s.of(f, self.p.turn)) {
            outputs = self.staged_outputs(f, staged);
        }
        self.split_outputs(f, &mut outputs, used, aid.unwrap_or(0));
        (outputs, output_lines > 1)
    }

    /// W4: the finished pieces of each metal hold no more of it than the batch used.
    fn cut_pieces(&self, outputs: &mut Vec<Output>, used: [i64; 2]) {
        for (metal, used) in used.into_iter().enumerate() {
            let (rows, mut lines): (Vec<usize>, Vec<(i64, i64)>) = outputs
                .iter()
                .enumerate()
                .filter_map(|(i, out)| {
                    let &(of, fine) = self.metal.pieces.get(&out.good)?;
                    (of == metal).then_some((i, (fine, i64::from(out.units))))
                })
                .unzip();
            cut_to_metal(used, &mut lines);
            for (row, (_, units)) in rows.into_iter().zip(lines) {
                outputs[row].units = units as i32;
            }
        }
        outputs.retain(|out| out.units > 0);
    }

    /// The week's count of coin metal (Y5): what the batch used, and the gross of what it made.
    pub(super) fn record_metal(&mut self, f: usize, outputs: &[Output], used: [i64; 2]) {
        let mut pieces = [0; 2];
        let mut raw = [0; 2];
        let mut dug = 0;
        for out in outputs {
            let units = i64::from(out.units);
            dug += units;
            if let Some(&(metal, fine)) = self.metal.pieces.get(&out.good) {
                pieces[metal] += units * fine;
            }
            if let Some(good) = self.metal.goods.get(&out.good) {
                raw[good.metal] += units * good.grade;
            }
        }
        let mine = self.metal_allowance.contains_key(&f);
        for metal in 0..2 {
            assert!(pieces[metal] <= used[metal], "pieces hold what went in");
            self.metal.worked_in[metal] += used[metal];
            self.metal.pieces_out[metal] += pieces[metal];
            if mine {
                self.metal.mined_fine[metal] += raw[metal];
            } else {
                self.metal.made_fine[metal] += raw[metal];
            }
        }
        if mine {
            self.metal.dug.push((f, dug));
        }
    }

    fn split_outputs(&self, f: usize, outputs: &mut Vec<Output>, used: [i64; 2], grant: i64) {
        self.cap_metal(f, outputs);
        self.cut_pieces(outputs, used);
        self.plan_seed(f, outputs);
        self.plan_pre_emption(f, outputs, grant);
        if self.facility_owner[f] == OWNER_PLAYER && !outputs.is_empty() {
            self.plan_storage(f, outputs);
        }
    }

    /// Whether the cells have room for all the batch sends them, and for all that any other batch
    /// the week could still bring would send.
    pub(super) fn outputs_fit(&self, f: usize, outputs: &[Output]) -> bool {
        // No shipped recipe leaves its batch of coin metal open; a test can stage such batches.
        #[cfg(feature = "testing")]
        if let Some(others) = self.staged.and_then(|s| s.possible.get(&f)) {
            let fits = others.iter().all(|staged| {
                let mut outputs = self.staged_outputs(f, staged);
                self.split_outputs(f, &mut outputs, [0; 2], 0);
                self.sent_fits(&outputs)
            });
            if !fits {
                return false;
            }
        }
        #[cfg(not(feature = "testing"))]
        let _ = f;
        self.sent_fits(outputs)
    }

    fn sent_fits(&self, outputs: &[Output]) -> bool {
        let mut sent = BTreeMap::new();
        for out in outputs.iter().filter(|out| out.sent() > 0) {
            *sent.entry(out.cell as usize).or_insert(0) += i64::from(out.sent());
        }
        sent.into_iter()
            .all(|(cell, units)| units <= i64::from(self.markets.consign_room(cell)))
    }

    /// P1, P2: what the crown takes of the batch's coin metal, lowest grade first, on one copy of
    /// its nation's budget, which pays the aid `grant` first.
    fn plan_pre_emption(&self, f: usize, outputs: &mut [Output], grant: i64) {
        let nation = self.node_float[self.facility_node[f] as usize] as usize;
        let budget = &self.metal.budget;
        if nation >= budget.gap_value.len() {
            return;
        }
        let mut gap = budget.gap_value[nation];
        let mut spendable = (self.bank_reserve[nation] - grant - budget.floor[nation]).max(0);
        let mut order: Vec<usize> = (0..outputs.len()).collect();
        order.sort_by_key(|&i| GoodId(outputs[i].good).grade() as u8);
        for i in order {
            let out = &mut outputs[i];
            let Some(good) = self.metal.goods.get(&out.good) else {
                continue;
            };
            let offered = i64::from(out.units - out.kept);
            let units = preempt_units(offered, good.preempt, gap, good.par, spendable);
            out.taken = units as i32;
            gap -= units * good.par;
            spendable -= units * good.preempt;
        }
    }

    /// P1: the nation pays the mine for what its crown takes; its budget falls. What it cannot pay
    /// for stays with the mine.
    pub(super) fn sell_to_crown(
        &mut self,
        f: usize,
        outputs: &mut [Output],
        observe: &mut Observe,
    ) {
        let nation = self.node_float[self.facility_node[f] as usize] as usize;
        for out in outputs.iter_mut().filter(|out| out.taken > 0) {
            let good = self.metal.goods[&out.good];
            let units = i64::from(out.taken);
            let coins = units * good.preempt;
            if self.bank_reserve[nation] < coins {
                out.taken = 0;
                continue;
            }
            let paid = self.journal.transfer_buffered(
                Record {
                    payer: Account::BankReserve(nation as i32),
                    payee: Account::Facility(f as i32),
                    amount: coins,
                    kind: TransferKind::MetalPurchase,
                    turn: self.p.turn,
                },
                &mut self.bank_reserve[nation],
                &mut self.facility_cash[f],
            );
            assert_eq!(paid, coins, "the crown pays for all it takes");
            self.metal.budget.gap_value[nation] -= units * good.par;
            self.facility_handed[f] += units;
            self.metal.taken.push(Preempted {
                nation: nation as i32,
                facility: f as i32,
                item: out.good,
                units,
                coins,
            });
            // `emit` observes the whole output of a player's facility or of one without a market.
            if self.facility_owner[f] != OWNER_PLAYER && out.cell >= 0 {
                observe(Observation::goods(
                    ProductionClass::FacilityOutput,
                    out.good,
                    units,
                    Some(coins),
                ));
            }
        }
    }

    pub(super) fn plan_output(
        &self,
        f: usize,
        k: usize,
        quantity: i64,
        aided: bool,
        lowest: QualityGrade,
        outputs: &mut Vec<Output>,
    ) {
        let kind = self.lines.aid_kind[k];
        let mut quantity = Fx::mul_int_raw(quantity, self.lines.output_mul[k]);
        if kind == AID_QUANTITY && !aided {
            quantity = Fx::mul_int_raw(quantity, self.p.unaided_output_raw);
        }
        let mut upgraded = 0;
        if self.lines.up_good[k] >= 0 {
            let specialty = if self.lines.specialty[k] == 0 {
                0
            } else {
                self.specialty_share(f, k, quantity)
            };
            let aid = if kind == AID_QUALITY && aided {
                Fx::mul_int_raw(quantity, self.p.aided_grade_up_raw)
            } else {
                0
            };
            let level = self.facility_quality.get(f).copied().unwrap_or(0);
            let quality = if level > 0 && !self.metal.goods.contains_key(&self.lines.good[k]) {
                crate::economy::metals_math::permille_of(quantity, level)
            } else {
                0
            };
            upgraded = (specialty + aid + quality).min(quantity);
            let (good, cell, modifier, haul) = (
                self.lines.up_good[k],
                self.lines.up_cell[k],
                self.lines.up_modifier[k],
                self.lines.up_haul[k],
            );
            let target = self.lines.capped(k, (good, cell, modifier, haul), lowest);
            outputs.extend(self.output(target, upgraded));
        }
        let (good, cell, modifier, haul) = (
            self.lines.good[k],
            self.lines.cell[k],
            self.lines.modifier[k],
            self.lines.haul[k],
        );
        outputs.extend(self.output(
            self.lines.capped(k, (good, cell, modifier, haul), lowest),
            quantity - upgraded,
        ));
    }

    /// The specialty's grade-up share of `quantity`: expected on an aggregate node, all or nothing
    /// by a draw on a detailed one.
    fn specialty_share(&self, f: usize, k: usize, quantity: i64) -> i64 {
        if self.node_detail[self.facility_node[f] as usize] != SimDetail::Detailed as u8 {
            return Fx::mul_int_raw(quantity, self.p.grade_up_chance_raw);
        }
        let draw = DetRandom::for_key(
            self.p.seed,
            self.p.turn,
            self.p.grade_stream,
            f as i32,
            k as u32,
        )
        .next_fx01();
        if draw.raw() < self.p.grade_up_chance_raw {
            quantity
        } else {
            0
        }
    }

    pub(super) fn output_modifier(&self, good: i32, modifier: i32) -> i64 {
        let mul = self.modifier_mul[modifier as usize];
        if mul > Fx::ONE_RAW && self.metal.pieces.contains_key(&good) {
            Fx::ONE_RAW
        } else {
            mul
        }
    }

    fn output(
        &self,
        (good, cell, modifier, haul): (i32, i32, i32, i32),
        mut quantity: i64,
    ) -> Option<Output> {
        if cell >= 0 {
            quantity = Fx::mul_int_raw(quantity, self.output_modifier(good, modifier));
        }
        let units = clamp(quantity);
        (units > 0).then_some(Output {
            good,
            cell,
            haul,
            units,
            stored: 0,
            kept: 0,
            seed_line: -1,
            taken: 0,
        })
    }

    /// G5: a mine of a coin metal puts out no more than its allowance of the week. What is above it
    /// goes from the lowest grade first, the last such output on a tie, and is not dug.
    fn cap_metal(&self, f: usize, outputs: &mut Vec<Output>) {
        let Some(&allowance) = self.metal_allowance.get(&f) else {
            return;
        };
        let total: i64 = outputs.iter().map(|out| i64::from(out.units)).sum();
        let mut over = (total - allowance).max(0);
        let mut order: Vec<usize> = (0..outputs.len()).collect();
        order.sort_by_key(|&i| (GoodId(outputs[i].good).grade(), std::cmp::Reverse(i)));
        for i in order {
            let cut = over.min(i64::from(outputs[i].units));
            outputs[i].units -= cut as i32;
            over -= cut;
        }
        outputs.retain(|out| out.units > 0);
    }

    /// The outputs a test staged, sold where the recipe's own output would be.
    #[cfg(feature = "testing")]
    pub(super) fn staged_outputs(&self, f: usize, staged: &[(i32, i64)]) -> Vec<Output> {
        let k = self
            .range(f)
            .find(|&k| self.lines.is_input[k] == 0)
            .expect("an output line");
        staged
            .iter()
            .map(|&(good, units)| {
                let (good, cell, _, haul) =
                    self.lines.output_grades[k][GoodId(good).grade() as usize];
                Output {
                    good,
                    cell,
                    haul,
                    units: units as i32,
                    stored: 0,
                    kept: 0,
                    seed_line: -1,
                    taken: 0,
                }
            })
            .collect()
    }

    /// Before storage or sale, output refills each input line of the same base good up to its
    /// slot's cap, lowest grade first (aid redesign 5.1).
    pub(super) fn plan_seed(&self, f: usize, outputs: &mut [Output]) {
        for k in self.input_range(f) {
            if self.lines.is_input[k] != INPUT_LINE {
                continue;
            }
            let line = self.lines.good[k];
            let base = GoodId(line).base_index();
            let held: i64 = input_grades(line)
                .iter()
                .map(|&g| self.store.held(f, g))
                .sum();
            let mut room = (self.store.cap(f, line) - held).max(0);
            let mut seeds: Vec<usize> = (0..outputs.len())
                .filter(|&i| GoodId(outputs[i].good).base_index() == base && outputs[i].kept == 0)
                .collect();
            seeds.sort_by_key(|&i| outputs[i].good);
            for i in seeds {
                let kept = room.min(i64::from(outputs[i].units)) as i32;
                outputs[i].kept = kept;
                outputs[i].seed_line = line;
                room -= i64::from(kept);
            }
        }
    }

    /// Fills the player's warehouse, first with what has no market.
    pub(super) fn plan_storage(&self, f: usize, outputs: &mut [Output]) {
        let holder = warehouse_holder(f as i32);
        let m = &self.markets;
        let mut load = self.cargo.load_of(holder, &m.good_weight, &m.good_size);
        let mut order: Vec<usize> = (0..outputs.len()).collect();
        order.sort_by_key(|&i| outputs[i].cell >= 0);
        for i in order {
            let good = outputs[i].good;
            let previously_stored: i32 = outputs
                .iter()
                .filter(|out| out.good == good)
                .map(|out| out.stored)
                .sum();
            let (weight, size) = (m.good_weight[good as usize], m.good_size[good as usize]);
            let room = self
                .warehouse
                .max_additional(load, weight, size)
                .min(i32::MAX - self.cargo.quantity_of(holder, good) - previously_stored);
            let left = outputs[i].units - outputs[i].kept - outputs[i].taken;
            let stored = left.min(room);
            outputs[i].stored = stored;
            load.0 += i64::from(weight) * i64::from(stored);
            load.1 += i64::from(size) * i64::from(stored);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_costed(
        &mut self,
        f: usize,
        outputs: Vec<Output>,
        joint: bool,
        cost: ProductionCost,
        tax_group: Option<i32>,
        observe: &mut Observe,
        marks: &mut CellMarks,
    ) {
        let total = (cost.financial.is_some() || tax_group.is_some())
            .then(|| {
                outputs.iter().try_fold(0i64, |total, out| {
                    let weight = self.output_cost_weight(f, out.cell, joint)?;
                    total.checked_add(i64::from(out.units) * weight)
                })
            })
            .flatten();
        let group = self.group_of(Account::Facility(f as i32));
        let player_owned = self.facility_owner[f] == OWNER_PLAYER;
        let mut start = 0;
        for out in outputs {
            let weight = total
                .and_then(|_| self.output_cost_weight(f, out.cell, joint))
                .unwrap_or(0);
            let stored = i64::from(out.stored) * weight;
            let stored_basis =
                total.and_then(|total| cost.allocate(start, stored, total, group, tax_group, 0));
            let kept = i64::from(out.kept) * weight;
            let kept_basis = total
                .and_then(|total| cost.allocate(start + stored, kept, total, group, tax_group, 0));
            let taken = i64::from(out.taken) * weight;
            if out.taken > 0 {
                let from = start + stored + kept;
                let basis =
                    total.and_then(|total| cost.allocate(from, taken, total, group, tax_group, 0));
                self.note_crown_sale(f, &out, basis);
            }
            let handed = i64::from(out.sent());
            let haul = handed * i64::from(out.haul.max(0));
            let market_basis = total
                .filter(|_| handed > 0 && self.local_market(f, out.cell as usize))
                .and_then(|total| {
                    cost.allocate(
                        start + stored + kept + taken,
                        handed * weight,
                        total,
                        group,
                        tax_group,
                        haul,
                    )
                });
            start += i64::from(out.units) * weight;
            let bases = (stored_basis, kept_basis, market_basis);
            self.emit(f, out, player_owned, bases, observe, marks);
        }
    }

    /// The mine's sale of what the crown took, recorded with its cost after the job.
    fn note_crown_sale(&mut self, f: usize, out: &Output, basis: Option<InventoryBasis>) {
        let nation = self.node_float[self.facility_node[f] as usize];
        let units = i64::from(out.taken);
        let sale = GoodsRecord {
            seller: Account::Facility(f as i32),
            buyer: Account::BankReserve(nation),
            good: out.good,
            qty: units,
            value: units * self.metal.goods[&out.good].preempt,
            turn: self.p.turn,
        };
        self.metal.sales.push((sale, basis));
    }

    pub(super) fn output_cost_weight(&self, f: usize, cell: i32, joint: bool) -> Option<i64> {
        if !joint {
            return Some(1);
        }
        // Use relative sales values at production in the facility's currency for joint products.
        let cell = usize::try_from(cell).ok()?;
        let price = self.markets.price[cell];
        (price > 0 && self.local_market(f, cell)).then_some(i64::from(price))
    }

    fn emit(
        &mut self,
        f: usize,
        out: Output,
        player_owned: bool,
        (stored_basis, kept_basis, market_basis): Bases,
        observe: &mut Observe,
        marks: &mut CellMarks,
    ) {
        let Output {
            good,
            cell,
            haul,
            units,
            stored,
            kept,
            seed_line,
            taken,
        } = out;
        let qty = i64::from(units);
        let handed = out.sent();
        let mut seals = self.names.examine(f, good, stored + handed);
        if kept > 0 {
            let seed = InputLot {
                regional: true,
                ..InputLot::new(i64::from(kept), kept_basis)
            };
            let left = self.store.add_lot_under(f, (seed_line, good), seed);
            assert_eq!(left, 0, "planned seed fits its slot");
        }
        if cell >= 0 {
            self.cell_produced[cell as usize] += qty - i64::from(kept) - i64::from(taken);
        }
        let price = (cell >= 0).then(|| self.markets.price[cell as usize]);
        observe(Observation::goods(
            ProductionClass::FacilityListOutput,
            good,
            qty,
            price.map(|p| qty * i64::from(p)),
        ));
        // Kept seed is output the facility uses itself; consigned units are observed on handover.
        let observed = if player_owned || cell < 0 {
            Some(qty)
        } else {
            (kept > 0).then_some(i64::from(kept))
        };
        if let Some(observed) = observed {
            observe(Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                observed,
                price.map(|p| observed * i64::from(p)),
            ));
        }
        if stored > 0 {
            let currency = self.continent[self.facility_node[f] as usize];
            let lot = CargoLot::in_currency(stored, stored_basis, Some(currency));
            for part in seals.put_on(lot) {
                self.cargo.add_lot(warehouse_holder(f as i32), good, part);
            }
        }
        if handed > 0 {
            marks.mark(cell as usize);
            let lot = CargoLot::new(handed, market_basis);
            self.consign_to_market(f, good, cell as usize, (lot, seals), observe);
            self.pay_haul(f, i64::from(handed) * i64::from(haul), observe);
        }
    }

    /// Delivered output stays the facility's until a funded buyer takes it.
    fn consign_to_market(
        &mut self,
        f: usize,
        good: i32,
        cell: usize,
        (lot, mut seals): (CargoLot, Seals),
        observe: &mut Observe,
    ) {
        let clamped = lot.units;
        let traders = self.node_float[self.facility_node[f] as usize] as usize;
        let list = i64::from(clamped) * i64::from(self.markets.price[cell]);
        if self.facility_owner[f] != OWNER_PLAYER {
            observe(Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                i64::from(clamped),
                Some(list.max(0)),
            ));
        }
        let seller = Account::Facility(f as i32);
        for part in seals.put_on(lot) {
            assert!(self.markets.consign_cargo(cell, seller, part));
        }
        self.facility_handed[f] += i64::from(clamped);
        observe(Observation::goods(
            ProductionClass::ConsignedOutput,
            good,
            i64::from(clamped),
            Some(i64::from(clamped) * i64::from(self.markets.price[cell])),
        ));
        if self.facility_owner[f] == OWNER_PLAYER {
            return;
        }
        let turn = self.p.turn;
        let rate = self.subsidy_rate[traders * self.p.good_count + good as usize];
        if rate <= 0 || traders >= self.bank_reserve.len() {
            return;
        }
        let grant = Fx::mul_int_clamped(list, rate).min(self.subsidy_left[traders]);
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
}
