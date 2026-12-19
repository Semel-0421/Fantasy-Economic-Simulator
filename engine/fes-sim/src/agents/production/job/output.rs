use super::survey::CellMarks;
use super::{
    clamp, InventoryBasis, Observation, Observe, ProductionClass, ProductionCost, ProductionJob,
};
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::lines::{
    input_grades, OutputMarket, AID_QUALITY, AID_QUANTITY, INPUT_LINE,
};
use crate::stats::{Account, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};

pub(super) struct Output {
    pub(super) good: i32,
    pub(super) cell: i32,
    pub(super) haul: i32,
    pub(super) units: i32,
    pub(super) stored: i32,
    /// Units kept as the facility's own seed, and the input line's good whose slot takes them.
    pub(super) kept: i32,
    pub(super) seed_line: i32,
}

impl Output {
    pub(super) fn handed(&self) -> i32 {
        if self.cell >= 0 {
            self.units - self.stored - self.kept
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
            upgraded = (specialty + aid).min(quantity);
            let (good, cell, modifier, haul) = (
                self.lines.up_good[k],
                self.lines.up_cell[k],
                self.lines.up_modifier[k],
                self.lines.up_haul[k],
            );
            let target = self.capped_output(k, (good, cell, modifier, haul), lowest);
            outputs.extend(self.output(target, upgraded));
        }
        let (good, cell, modifier, haul) = (
            self.lines.good[k],
            self.lines.cell[k],
            self.lines.modifier[k],
            self.lines.haul[k],
        );
        outputs.extend(self.output(
            self.capped_output(k, (good, cell, modifier, haul), lowest),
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

    fn capped_output(&self, k: usize, target: OutputMarket, lowest: QualityGrade) -> OutputMarket {
        if GoodId(target.0).grade() <= lowest {
            return target;
        }
        self.lines
            .output_grades
            .get(k)
            .map_or(target, |grades| grades[lowest as usize])
    }

    fn output(
        &self,
        (good, cell, modifier, haul): (i32, i32, i32, i32),
        mut quantity: i64,
    ) -> Option<Output> {
        if cell >= 0 {
            quantity = Fx::mul_int_raw(quantity, self.modifier_mul[modifier as usize]);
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
        })
    }

    /// G5: a mine of a coin metal puts out no more than its allowance of the week. What is above it
    /// goes from the lowest grade first, the last such output on a tie, and is not dug.
    pub(super) fn cap_metal(&mut self, f: usize, outputs: &mut Vec<Output>) {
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
        self.metal_dug.push((f, total.min(allowance)));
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

    pub(super) fn plan_storage(&self, f: usize, outputs: &mut [Output]) {
        let holder = warehouse_holder(f as i32);
        let m = &self.markets;
        let mut load = self.cargo.load_of(holder, &m.good_weight, &m.good_size);
        for i in 0..outputs.len() {
            let good = outputs[i].good;
            let previously_stored: i32 = outputs[..i]
                .iter()
                .filter(|out| out.good == good)
                .map(|out| out.stored)
                .sum();
            let (weight, size) = (m.good_weight[good as usize], m.good_size[good as usize]);
            let room = self
                .warehouse
                .max_additional(load, weight, size)
                .min(i32::MAX - self.cargo.quantity_of(holder, good) - previously_stored);
            let stored = (outputs[i].units - outputs[i].kept).min(room);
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
            let handed = i64::from(out.handed());
            let haul = handed * i64::from(out.haul.max(0));
            let market_basis = total
                .filter(|_| handed > 0 && self.local_market(f, out.cell as usize))
                .and_then(|total| {
                    cost.allocate(
                        start + stored + kept,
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

    fn output_cost_weight(&self, f: usize, cell: i32, joint: bool) -> Option<i64> {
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
        } = out;
        let qty = i64::from(units);
        if kept > 0 {
            let left = self
                .store
                .add_under(f, seed_line, good, i64::from(kept), kept_basis);
            assert_eq!(left, 0, "planned seed fits its slot");
        }
        if cell >= 0 {
            self.cell_produced[cell as usize] += qty - i64::from(kept);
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
            self.cargo.add_lot(
                warehouse_holder(f as i32),
                good,
                CargoLot::in_currency(stored, stored_basis, Some(currency)),
            );
        }
        let handed = out.handed();
        if handed > 0 {
            marks.mark(cell as usize);
            self.consign_to_market(f, good, cell as usize, handed, market_basis, observe);
            self.pay_haul(f, i64::from(handed) * i64::from(haul), observe);
        }
    }

    /// Delivered output stays the facility's until a funded buyer takes it.
    fn consign_to_market(
        &mut self,
        f: usize,
        good: i32,
        cell: usize,
        clamped: i32,
        basis: Option<InventoryBasis>,
        observe: &mut Observe,
    ) {
        let traders = self.node_float[self.facility_node[f] as usize] as usize;
        // C# `clamped * Price[cell]` is an `int` product, widened afterwards.
        let list = i64::from(clamped.wrapping_mul(self.markets.price[cell]));
        if self.facility_owner[f] != OWNER_PLAYER {
            observe(Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                i64::from(clamped),
                Some(list.max(0)),
            ));
        }
        let seller = Account::Facility(f as i32);
        let consigned = match basis {
            Some(basis) => self
                .markets
                .consign_owned_with_basis(cell, seller, clamped, basis),
            None => self.markets.consign_owned(cell, seller, clamped),
        };
        assert!(consigned);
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
}
