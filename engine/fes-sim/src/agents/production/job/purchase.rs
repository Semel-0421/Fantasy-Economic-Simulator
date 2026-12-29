//! Taking a recipe's inputs: the facility's store first, then its own lots and the sellers in reach.
use super::survey::CellMarks;
use super::{clamp, Observation, Observe, ProductionClass, ProductionCost, ProductionJob};
use crate::agents::credit::PaidLot;
use crate::agents::production::lines::{input_grades, AID_LINE};
use crate::economy::markets::LotFill;
use crate::economy::settlement::inventory_sale_cost;
use crate::stats::{Account, GoodsRecord, Record, TransferKind};
use fes_core::{Fx, GoodId, QualityGrade};

impl ProductionJob<'_> {
    fn use_stored_input(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        observe: &mut Observe,
        basis: &mut ProductionCost,
        used: &mut [i64; 2],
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
                self.names.note_used(lot.units, lot.regional);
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
            if let Some(raw) = self.metal.goods.get(&good) {
                used[raw.metal] += taken * raw.grade;
            }
            left -= taken;
        }
        (left, lowest)
    }

    /// The store goes first; only the rest is bought from the market, then from the markets above.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn use_input(
        &mut self,
        f: usize,
        k: usize,
        quantity: i64,
        observe: &mut Observe,
        basis: &mut ProductionCost,
        used: &mut [i64; 2],
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        marks: &mut CellMarks,
    ) -> QualityGrade {
        let (mut left, mut lowest) = self.use_stored_input(f, k, quantity, observe, basis, used);
        let lines = self.lines;
        for (good, c, haul) in lines.inputs(k) {
            if left == 0 {
                break;
            }
            let price = i64::from(self.markets.price[c]);
            let local = self.local_market(f, c);
            marks.mark(c);
            let own_lots =
                self.markets
                    .withdraw_owned_with_basis(c, Account::Facility(f as i32), clamp(left));
            let own = own_lots
                .iter()
                .map(|fill| i64::from(fill.units))
                .sum::<i64>();
            self.names.note_used(own, true);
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
            if let Some(raw) = self.metal.goods.get(&good) {
                used[raw.metal] += (own + units) * raw.grade;
            }
            if units == 0 {
                continue;
            }
            lowest = lowest.min(GoodId(good).grade());
            marks.mark(c);
            assert!(self.markets.consume_owned(c, &fills));
            for fill in fills {
                let regional = self.names.proves_origin(fill.owner, f);
                self.names.note_used(i64::from(fill.units), regional);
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

    pub(super) fn input_basis(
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

    /// Moves a purchase's coins from the facility to an eligible seller; what was paid.
    fn pay_seller(&mut self, f: usize, record: Record) -> i64 {
        let (payer, payee) = match record.payee {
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
            Account::Noble(id) => (&mut self.facility_cash[f], self.sovereign.noble_cash(id)),
            Account::CrownPurse(id) => (&mut self.facility_cash[f], self.sovereign.crown_cash(id)),
            Account::BankReserve(nation) => (
                &mut self.facility_cash[f],
                &mut self.bank_reserve[nation as usize],
            ),
            _ => unreachable!("eligible input seller"),
        };
        self.journal.transfer_buffered(record, payer, payee)
    }

    /// Pays the bills on a sold lot out of what its seller, a facility or a merchant, received.
    fn settle_liens(&mut self, lot: PaidLot, seller: Account) {
        self.liens.note(seller, lot);
        let cash = match seller {
            Account::Facility(id) => &mut self.facility_cash[id as usize],
            Account::Merchant(id) => &mut self.merchant_cash[id as usize],
            _ => return,
        };
        self.liens.settle(
            &mut self.markets.lots,
            lot,
            self.journal,
            (seller, self.p.turn),
            (cash, self.group_cash),
        );
    }

    pub(super) fn buy_input(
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
        let value = self.pay_seller(
            f,
            Record {
                payer: buyer,
                payee: seller,
                amount: qty * price,
                kind: TransferKind::Purchase,
                turn,
            },
        );
        assert_eq!(
            value,
            qty * price,
            "facility input purchase was fully funded"
        );
        self.sovereign.paid(seller, value);
        self.settle_liens(PaidLot::whole(cell, &lot, value), seller);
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
}
