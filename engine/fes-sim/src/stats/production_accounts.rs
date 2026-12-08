//! Goods are observed when physically made or used. Fees record both industries' legs;
//! list-price and cash-only lanes are workbook comparators and never extra production.
use super::aggregate::{Scope, QUARTER_HISTORY, YEAR_HISTORY};
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ProductionClass {
    FacilityOutput,
    FacilityListOutput,
    PurchasedInput,
    StoredInput,
    PurchasedAid,
    StoredAid,
    FacilityHaul,
    TransportOutput,
    TransportPaid,
    HomeOutput,
    ProductSubsidy,
    StoredDeliveryQuote,
    /// Accepted deliveries, valued at the producers' offers even when under-settled.
    DeliveredOffer,
    /// Coins transferred by the purchasing float for those same deliveries.
    DeliveryFloatCoins,
    /// Face of a bill actually issued for the delivery, regardless of its holder or discount.
    DeliveryBillFace,
}

impl ProductionClass {
    const ALL: [Self; 15] = [
        Self::FacilityOutput,
        Self::FacilityListOutput,
        Self::PurchasedInput,
        Self::StoredInput,
        Self::PurchasedAid,
        Self::StoredAid,
        Self::FacilityHaul,
        Self::TransportOutput,
        Self::TransportPaid,
        Self::HomeOutput,
        Self::ProductSubsidy,
        Self::StoredDeliveryQuote,
        Self::DeliveredOffer,
        Self::DeliveryFloatCoins,
        Self::DeliveryBillFace,
    ];

    pub(crate) fn input(aid: bool, stored: bool) -> Self {
        match (aid, stored) {
            (false, false) => Self::PurchasedInput,
            (false, true) => Self::StoredInput,
            (true, false) => Self::PurchasedAid,
            (true, true) => Self::StoredAid,
        }
    }

    pub(crate) fn is_transport_provider(self) -> bool {
        matches!(self, Self::TransportOutput | Self::TransportPaid)
    }

    fn has_good(self) -> bool {
        matches!(
            self,
            Self::FacilityOutput
                | Self::FacilityListOutput
                | Self::PurchasedInput
                | Self::StoredInput
                | Self::PurchasedAid
                | Self::StoredAid
                | Self::HomeOutput
                | Self::DeliveredOffer
                | Self::DeliveryFloatCoins
                | Self::DeliveryBillFace
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    pub class: ProductionClass,
    good: i32,
    quantity: i64,
    value: Option<i64>,
}

impl Observation {
    pub(crate) fn goods(
        class: ProductionClass,
        good: i32,
        quantity: i64,
        value: Option<i64>,
    ) -> Self {
        Self {
            class,
            good,
            quantity,
            value,
        }
    }

    pub(crate) fn coins(class: ProductionClass, value: i64) -> Self {
        Self {
            class,
            good: -1,
            quantity: 0,
            value: Some(value),
        }
    }

    pub(crate) fn delivery(
        good: i32,
        quantity: i64,
        offer: i64,
        paid: i64,
        face: i64,
        mut observe: impl FnMut(Self),
    ) {
        observe(Self::goods(
            ProductionClass::DeliveredOffer,
            good,
            quantity,
            Some(offer),
        ));
        observe(Self::goods(
            ProductionClass::DeliveryFloatCoins,
            good,
            quantity,
            Some(paid),
        ));
        if face > 0 {
            observe(Self::goods(
                ProductionClass::DeliveryBillFace,
                good,
                quantity,
                Some(face),
            ));
        }
    }

    pub(crate) fn haul(charge: i64, paid: i64, mut observe: impl FnMut(Self)) {
        if charge > 0 {
            observe(Self::coins(ProductionClass::FacilityHaul, charge));
            observe(Self::coins(ProductionClass::TransportOutput, charge));
            if paid > 0 {
                observe(Self::coins(ProductionClass::TransportPaid, paid));
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProductionTotals {
    pub quantity: i64,
    pub unpriced_quantity: i64,
    pub local_value: i128,
    pub reference_q16: i128,
}

impl ProductionTotals {
    fn add(&mut self, row: Self) {
        self.quantity += row.quantity;
        self.unpriced_quantity += row.unpriced_quantity;
        self.local_value += row.local_value;
        self.reference_q16 += row.reference_q16;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProductionAmount {
    pub quantity: i64,
    pub unpriced_quantity: i64,
    pub value_q16: i128,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProductionPeriod {
    pub year: i32,
    pub quarter: u8,
    pub weeks: u32,
    /// Posting region (or higher-level node), facility definition (-1 for households), graded good
    /// (-1 for services and subsidies), and production class.
    pub totals: BTreeMap<(i32, i32, i32, u8), ProductionTotals>,
}

impl ProductionPeriod {
    pub fn complete(&self) -> bool {
        self.weeks
            == if self.quarter == 0 {
                WEEKS_PER_YEAR
            } else {
                WEEKS_PER_QUARTER
            } as u32
    }

    pub fn by_industry(
        &self,
        nodes: &NodeTable,
        scope: Scope,
    ) -> BTreeMap<(i32, ProductionClass), ProductionAmount> {
        let mut result = BTreeMap::new();
        for (&(node, industry, _, code), row) in &self.totals {
            let included = match scope {
                Scope::World => true,
                Scope::Continent(c) => nodes.continent[node as usize] == c,
                Scope::Nation(n) => n >= 0 && nodes.ancestor_at(node, WorldLevel::Nation) == n,
                Scope::Region(r) => r >= 0 && r == node,
            };
            if !included {
                continue;
            }

            let class = ProductionClass::ALL[usize::from(code)];
            let sum: &mut ProductionAmount = result.entry((industry, class)).or_default();
            sum.quantity += row.quantity;
            sum.unpriced_quantity += row.unpriced_quantity;
            sum.value_q16 += if scope == Scope::World {
                row.reference_q16
            } else {
                row.local_value * i128::from(Fx::ONE_RAW)
            };
        }
        result
    }

    pub(crate) fn record_facility(
        &mut self,
        nodes: &NodeTable,
        rates: &[Fx],
        facility_node: i32,
        provider_node: i32,
        industry: i32,
        event: Observation,
    ) {
        let (node, industry) = if event.class.is_transport_provider() {
            (provider_node, -1)
        } else {
            (facility_node, industry)
        };
        self.record(nodes, rates, node, industry, event);
    }

    pub(crate) fn record(
        &mut self,
        nodes: &NodeTable,
        rates: &[Fx],
        node: i32,
        industry: i32,
        event: Observation,
    ) {
        if event.quantity == 0 && event.value.unwrap_or(0) == 0 {
            return;
        }
        let region = nodes.ancestor_at(node, WorldLevel::Region);
        let place = if region >= 0 { region } else { node };
        let local = i128::from(event.value.unwrap_or(0));
        self.totals
            .entry((place, industry, event.good, event.class as u8))
            .or_default()
            .add(ProductionTotals {
                quantity: event.quantity,
                unpriced_quantity: if event.value.is_none() {
                    event.quantity
                } else {
                    0
                },
                local_value: local,
                reference_q16: local
                    * i128::from(rates[nodes.continent[node as usize] as usize].raw()),
            });
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProductionEvidence {
    pub current: ProductionPeriod,
    pub quarters: VecDeque<ProductionPeriod>,
    pub yearly: VecDeque<ProductionPeriod>,
}

impl ProductionEvidence {
    pub(crate) fn finish_week(&mut self, clock: &SimClock) {
        self.current.year = clock.year() + 1;
        self.current.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        self.current.weeks += 1;
        if !clock.is_quarter_end() {
            return;
        }
        let closed = std::mem::take(&mut self.current);
        let (year, quarter) = (closed.year, closed.quarter);
        self.quarters.push_back(closed);
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
        if quarter != 4 {
            return;
        }

        let mut annual = ProductionPeriod {
            year,
            ..Default::default()
        };
        for q in self.quarters.iter().filter(|q| q.year == year) {
            annual.weeks += q.weeks;
            for (&key, &row) in &q.totals {
                annual.totals.entry(key).or_default().add(row);
            }
        }
        self.yearly.push_back(annual);
        if self.yearly.len() > YEAR_HISTORY {
            self.yearly.pop_front();
        }
    }

    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        let Some(markets) = world.try_get::<MarketStore>() else {
            return self == &Self::default();
        };
        let key = |p: &ProductionPeriod| (p.year, p.quarter);
        let valid = |p: &ProductionPeriod, annual: bool| {
            let weeks = if annual {
                WEEKS_PER_YEAR
            } else {
                WEEKS_PER_QUARTER
            } as u32;
            let valid_quarter = if annual {
                p.quarter == 0
            } else {
                (1..=4).contains(&p.quarter)
            };
            (1..=i32::MAX / WEEKS_PER_YEAR + 1).contains(&p.year)
                && valid_quarter
                && (1..=weeks).contains(&p.weeks)
                && valid_rows(p, markets)
        };
        let valid_series = |series: &VecDeque<ProductionPeriod>, annual: bool| {
            series.iter().map(key).is_sorted_by(|a, b| a < b)
                && series.iter().all(|p| valid(p, annual))
        };
        ((key(&self.current) == (0, 0)
            && self.current.weeks == 0
            && valid_rows(&self.current, markets))
            || (valid(&self.current, false)
                && self.current.weeks < WEEKS_PER_QUARTER as u32
                && self
                    .quarters
                    .back()
                    .is_none_or(|p| key(p) < key(&self.current))))
            && self.quarters.len() <= QUARTER_HISTORY
            && valid_series(&self.quarters, false)
            && self.yearly.len() <= YEAR_HISTORY
            && valid_series(&self.yearly, true)
    }
}

fn valid_rows(p: &ProductionPeriod, markets: &MarketStore) -> bool {
    let (mut quantity, mut local, mut reference) = (0_i64, 0_i128, 0_i128);
    p.totals.iter().all(|(&(node, industry, good, code), row)| {
        let Some(&class) = ProductionClass::ALL.get(usize::from(code)) else {
            return false;
        };
        let household = class.is_transport_provider() || class == ProductionClass::HomeOutput;
        let valid_good = if class.has_good() {
            (good as usize) < markets.good_base_price.len() && row.quantity > 0
        } else {
            good == -1 && row.quantity == 0 && row.local_value > 0
        };
        // Leave room for subsequent postings, annual sums and local-to-Q16 display.
        quantity = quantity.saturating_add(row.quantity);
        local = local.saturating_add(row.local_value);
        reference = reference.saturating_add(row.reference_q16);
        (node as usize) < markets.market_count()
            && (if household {
                industry == -1
            } else {
                industry >= 0
            })
            && valid_good
            && (0..=row.quantity).contains(&row.unpriced_quantity)
            && row.local_value >= 0
            && row.reference_q16 >= 0
            && quantity <= i64::MAX / i64::from(WEEKS_PER_YEAR)
            && local <= i128::MAX / i128::from(Fx::ONE_RAW) / i128::from(WEEKS_PER_YEAR)
            && reference <= i128::MAX / i128::from(WEEKS_PER_YEAR)
    })
}

#[cfg(test)]
#[path = "production_accounts_tests.rs"]
mod tests;
