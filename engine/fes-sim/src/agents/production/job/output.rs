use super::{clamp, InventoryBasis, Observation, Observe, ProductionClass, ProductionJob};
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::lines::OutputMarket;
use crate::stats::{Account, Record, TransferKind};
use fes_core::{DetRandom, Fx, GoodId, QualityGrade, SimDetail};

pub(super) struct Output {
    pub(super) good: i32,
    pub(super) cell: i32,
    pub(super) haul: i32,
    pub(super) units: i32,
    pub(super) stored: i32,
}

impl Output {
    pub(super) fn handed(&self) -> i32 {
        if self.cell >= 0 {
            self.units - self.stored
        } else {
            0
        }
    }
}

impl ProductionJob<'_> {
    pub(super) fn plan_output(
        &self,
        f: usize,
        k: usize,
        quantity: i64,
        unaided: bool,
        lowest: QualityGrade,
        outputs: &mut Vec<Output>,
    ) {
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
        })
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
            let stored = outputs[i].units.min(room);
            outputs[i].stored = stored;
            load.0 += i64::from(weight) * i64::from(stored);
            load.1 += i64::from(size) * i64::from(stored);
        }
    }

    pub(super) fn emit(
        &mut self,
        f: usize,
        out: Output,
        player_owned: bool,
        (stored_basis, market_basis): (Option<InventoryBasis>, Option<InventoryBasis>),
        observe: &mut Observe,
    ) {
        let Output {
            good,
            cell,
            haul,
            units,
            stored,
        } = out;
        let qty = i64::from(units);
        if cell >= 0 {
            self.cell_produced[cell as usize] += qty;
        }
        let price = (cell >= 0).then(|| self.markets.price[cell as usize]);
        observe(Observation::goods(
            ProductionClass::FacilityListOutput,
            good,
            qty,
            price.map(|p| qty * i64::from(p)),
        ));
        if player_owned || cell < 0 {
            let value = price.map(|p| qty * i64::from(p));
            observe(Observation::goods(
                ProductionClass::FacilityOutput,
                good,
                qty,
                value,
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
