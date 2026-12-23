//! GDP by production and by income, and the memo lines beside it. Every value is Q16 of the
//! scope's coins; the world's is in reference coins.
use super::lines::{production_role, BoundaryLine, ProductionRole};
use super::record::{line_total, BoundaryTotals};
use crate::stats::aggregate::Scope;
use crate::stats::production_accounts::{ProductionAmount, ProductionClass, ProductionPeriod};
use crate::stats::series::period::PeriodRows;
use crate::world::NodeTable;
use std::collections::BTreeMap;

pub type Boundary = PeriodRows<(i32, u8), BoundaryTotals>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Production {
    pub market_output: i128,
    pub own_account: i128,
    pub government: i128,
    pub construction: i128,
    pub intermediate: i128,
}

impl Production {
    pub(super) fn amounts(&self) -> [i128; 5] {
        [
            self.market_output,
            self.own_account,
            self.government,
            self.construction,
            self.intermediate,
        ]
    }

    pub fn market_value_added(&self) -> i128 {
        self.market_output - self.intermediate
    }

    pub fn gdp(&self) -> i128 {
        self.market_value_added() + self.own_account + self.government + self.construction
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income {
    pub wages: i128,
    pub public_wages: i128,
    pub construction_pay: i128,
    pub own_account: i128,
    pub dividends: i128,
    /// The closing line: value added that reached neither wages nor final dividends.
    pub retained_and_margin: i128,
}

impl Income {
    pub(super) fn amounts(&self) -> [i128; 6] {
        [
            self.wages,
            self.public_wages,
            self.construction_pay,
            self.own_account,
            self.dividends,
            self.retained_and_margin,
        ]
    }

    fn recorded(&self) -> i128 {
        self.wages + self.public_wages + self.construction_pay + self.own_account + self.dividends
    }

    pub fn gdp(&self) -> i128 {
        self.recorded() + self.retained_and_margin
    }
}

/// Figures in neither side of GDP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memo {
    pub product_subsidy: i128,
    pub aid_subsidy: i128,
    pub subsidy_paid: i128,
    pub shipper_toll: i128,
    pub road_toll: i128,
    pub company_tax: i128,
    pub tax_households: i128,
    pub tax_merchants: i128,
    pub tax_other: i128,
    pub service_wages: i128,
    pub company_dividends: i128,
    pub passed_on_dividends: i128,
    pub transport_bought_in: i128,
    /// The next four are the parts of `Income::public_wages`.
    pub wages_from_excess: i128,
    pub wages_to_towns: i128,
    pub wages_from_bonds: i128,
    pub wages_for_roads: i128,
    /// Output without a price lowers GDP; an input without one raises it.
    pub unpriced_output_units: i64,
    pub unpriced_input_units: i64,
}

impl Memo {
    pub(super) fn amounts(&self) -> [i128; 17] {
        [
            self.product_subsidy,
            self.aid_subsidy,
            self.subsidy_paid,
            self.shipper_toll,
            self.road_toll,
            self.company_tax,
            self.tax_households,
            self.tax_merchants,
            self.tax_other,
            self.service_wages,
            self.company_dividends,
            self.passed_on_dividends,
            self.transport_bought_in,
            self.wages_from_excess,
            self.wages_to_towns,
            self.wages_from_bonds,
            self.wages_for_roads,
        ]
    }
}

type Rows = BTreeMap<(i32, ProductionClass), ProductionAmount>;

fn amounts(rows: &Rows, role: ProductionRole) -> impl Iterator<Item = &ProductionAmount> {
    let of_role =
        move |(&(_, class), _): &(&(i32, ProductionClass), _)| production_role(class) == role;
    rows.iter().filter(of_role).map(|(_, amount)| amount)
}

pub fn production(
    period: &ProductionPeriod,
    boundary: &Boundary,
    nodes: &NodeTable,
    scope: Scope,
) -> Production {
    let rows = period.by_industry(nodes, scope);
    let value = |role| amounts(&rows, role).map(|amount| amount.value_q16).sum();
    let line = |line| line_total(boundary, nodes, scope, line);
    Production {
        market_output: value(ProductionRole::MarketOutput),
        own_account: value(ProductionRole::OwnAccountOutput),
        government: line(BoundaryLine::PublicWages),
        construction: line(BoundaryLine::Construction),
        intermediate: value(ProductionRole::Intermediate),
    }
}

/// Market and own-account value added; industry -1 holds the home output and the transport.
pub fn by_industry_value_added(
    period: &ProductionPeriod,
    nodes: &NodeTable,
    scope: Scope,
) -> BTreeMap<i32, i128> {
    let mut result = BTreeMap::new();
    for ((industry, class), amount) in period.by_industry(nodes, scope) {
        let value = match production_role(class) {
            ProductionRole::MarketOutput | ProductionRole::OwnAccountOutput => amount.value_q16,
            ProductionRole::Intermediate => -amount.value_q16,
            ProductionRole::Memo | ProductionRole::Comparator => continue,
        };
        *result.entry(industry).or_default() += value;
    }
    result
}

pub fn income(
    production: &Production,
    boundary: &Boundary,
    nodes: &NodeTable,
    scope: Scope,
) -> Income {
    let mut income = Income {
        wages: line_total(boundary, nodes, scope, BoundaryLine::PrivateWages),
        public_wages: production.government,
        construction_pay: production.construction,
        own_account: production.own_account,
        dividends: line_total(boundary, nodes, scope, BoundaryLine::Dividends),
        retained_and_margin: 0,
    };
    income.retained_and_margin = production.gdp() - income.recorded();
    income
}

pub fn memo(
    period: &ProductionPeriod,
    boundary: &Boundary,
    nodes: &NodeTable,
    scope: Scope,
) -> Memo {
    use BoundaryLine as L;
    use ProductionRole as R;
    let rows = period.by_industry(nodes, scope);
    let class = |wanted| {
        let of_class = rows.iter().filter(|((_, class), _)| *class == wanted);
        of_class.map(|(_, amount)| amount.value_q16).sum()
    };
    let unpriced = |role| -> i64 {
        let units = amounts(&rows, role).map(|amount| amount.unpriced_quantity);
        units.sum()
    };
    let line = |line| line_total(boundary, nodes, scope, line);
    Memo {
        product_subsidy: class(ProductionClass::ProductSubsidy),
        aid_subsidy: class(ProductionClass::AidSubsidy),
        subsidy_paid: line(L::Subsidy),
        shipper_toll: line(L::ShipperToll),
        road_toll: line(L::RoadToll),
        company_tax: line(L::CompanyTax),
        tax_households: line(L::TaxHouseholds),
        tax_merchants: line(L::TaxMerchants),
        tax_other: line(L::TaxOther),
        service_wages: line(L::ServiceWages),
        company_dividends: line(L::CompanyDividends),
        passed_on_dividends: line(L::PassedOnDividends),
        transport_bought_in: class(ProductionClass::TransportIntermediate),
        wages_from_excess: line(L::WagesFromExcess),
        wages_to_towns: line(L::WagesToTowns),
        wages_from_bonds: line(L::WagesFromBonds),
        wages_for_roads: line(L::WagesForRoads),
        unpriced_output_units: unpriced(R::MarketOutput) + unpriced(R::OwnAccountOutput),
        unpriced_input_units: unpriced(R::Intermediate),
    }
}
