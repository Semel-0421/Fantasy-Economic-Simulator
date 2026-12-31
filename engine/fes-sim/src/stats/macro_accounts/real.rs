//! Real GDP by double deflation, linked when the CPI basket changes.
use super::gdp::Production;
use super::lines::{production_role, ProductionRole};
use crate::stats::aggregate::{Scope, MAX_SUM_Q16};
use crate::stats::production_accounts::{ProductionPeriod, ProductionTotals};
use crate::world::NodeTable;
use fes_core::Fx;
use std::collections::BTreeMap;

pub(crate) const REFERENCE_YEAR: i32 = 2;

/// Captured at the close of a reference year. Earlier periods keep their original figures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencePrices {
    pub year: i32,
    /// By graded good: reference coins a unit, raw `Fx`, the world's mean.
    pub good_q16: BTreeMap<i32, i64>,
    /// By continent: reference coins a local coin, raw `Fx`; 0 for a continent without output.
    pub rate: Vec<i64>,
    /// Old real GDP over new real GDP in this year, absent for scopes starting a series.
    pub link: BTreeMap<Scope, (i64, i64)>,
}

/// The value and the quantity a price is the quotient of.
#[derive(Clone, Copy, Default)]
struct Priced {
    value: i128,
    quantity: i128,
}

impl Priced {
    fn add(&mut self, value: i128, quantity: i128) {
        self.value += value;
        self.quantity += quantity;
    }

    fn price(self) -> Option<i64> {
        let price = self.value.checked_div(self.quantity)?;
        i64::try_from(price).ok().filter(|&price| price > 0)
    }
}

fn is_output(role: ProductionRole) -> bool {
    matches!(
        role,
        ProductionRole::MarketOutput | ProductionRole::OwnAccountOutput
    )
}

fn priced_quantity(row: &ProductionTotals) -> i128 {
    i128::from(row.quantity) - i128::from(row.unpriced_quantity)
}

/// The scope's rows of goods in GDP: the good, whether it is output, and the row.
fn goods_rows<'a>(
    period: &'a ProductionPeriod,
    nodes: &'a NodeTable,
    scope: Scope,
) -> impl Iterator<Item = (i32, bool, &'a ProductionTotals)> {
    let rows = period.rows_in(nodes, scope);
    rows.filter_map(|((_, _, good, class), row)| {
        let role = production_role(class);
        let counted = is_output(role) || role == ProductionRole::Intermediate;
        (good >= 0 && counted).then_some((good, is_output(role), row))
    })
}

impl ReferencePrices {
    pub(crate) fn from_reference_year(year: &ProductionPeriod, nodes: &NodeTable) -> Self {
        let mut goods: BTreeMap<i32, [Priced; 2]> = BTreeMap::new();
        for (good, output, row) in goods_rows(year, nodes, Scope::World) {
            let sums = goods.entry(good).or_default();
            sums[usize::from(!output)].add(row.reference_q16, priced_quantity(row));
        }
        let price = |[made, used]: [Priced; 2]| {
            if made.quantity > 0 {
                made.price()
            } else {
                used.price()
            }
        };
        let good_q16 = goods.into_iter();
        let good_q16 = good_q16.filter_map(|(good, sums)| Some((good, price(sums)?)));
        let rate = |continent| {
            let mut output = Priced::default();
            for (_, _, row) in
                goods_rows(year, nodes, Scope::Continent(continent)).filter(|row| row.1)
            {
                output.add(row.reference_q16, row.local_value);
            }
            output.price().unwrap_or(0)
        };
        Self {
            year: year.year,
            good_q16: good_q16.collect(),
            rate: (0..nodes.continent_count()).map(rate).collect(),
            link: BTreeMap::new(),
        }
    }

    pub fn is_set(&self) -> bool {
        !self.rate.is_empty()
    }

    pub(crate) fn valid_for(&self, goods: i32, nodes: usize, continents: usize) -> bool {
        self.is_set()
            && self.rate.len() == continents
            && self.rate.iter().all(|&rate| rate >= 0)
            && self
                .link
                .iter()
                .all(|(&scope, &(old, new))| scope.exists(nodes, continents) && old > 0 && new > 0)
            && self
                .good_q16
                .iter()
                .all(|(good, &price)| (0..goods).contains(good) && price > 0)
    }

    /// The scope's reference rate, one for the world; none without output that year.
    fn scope_rate(&self, nodes: &NodeTable, scope: Scope) -> Option<i64> {
        let rate = match scope.continent(nodes) {
            Some(continent) => *self.rate.get(usize::try_from(continent).ok()?)?,
            None => Fx::ONE_RAW,
        };
        (self.is_set() && rate > 0).then_some(rate)
    }
}

/// Goods with a reference price, at the period's prices and the reference year's, in Q16 of the scope's
/// coins.
#[derive(Clone, Copy, Default)]
struct Revalued {
    nominal: i128,
    real: i128,
}

/// The output and the inputs of the scope.
fn revalued(
    period: &ProductionPeriod,
    prices: &ReferencePrices,
    nodes: &NodeTable,
    scope: Scope,
) -> Option<[Revalued; 2]> {
    let rate = i128::from(prices.scope_rate(nodes, scope)?);
    let mut sums = [Revalued::default(); 2];
    for (good, output, row) in goods_rows(period, nodes, scope) {
        let Some(&price) = prices.good_q16.get(&good) else {
            continue;
        };
        let sum = &mut sums[usize::from(!output)];
        sum.nominal += row.value_q16(scope);
        sum.real = priced_quantity(row)
            .checked_mul(i128::from(price))?
            .checked_add(sum.real)?;
    }
    for sum in &mut sums {
        sum.real = sum.real.checked_mul(i128::from(Fx::ONE_RAW))? / rate;
    }
    (sums[0].nominal > 0 && sums[0].real > 0).then_some(sums)
}

/// Nominal and real goods output, in Q16 of the scope's coins; below the world in local coins
/// throughout, so that an exchange rate moves no real figure.
pub fn real_goods_output(
    period: &ProductionPeriod,
    prices: &ReferencePrices,
    nodes: &NodeTable,
    scope: Scope,
) -> Option<(i128, i128)> {
    let [output, _] = revalued(period, prices, nodes, scope)?;
    Some((output.nominal, output.real))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Real {
    /// Q16 of the scope's coins at the start of its linked series.
    pub gdp: i128,
    /// Of gross goods output. Reference prices are the world's means, so below the world the level
    /// holds the scope's relative prices too.
    pub goods_deflator: Fx,
    pub deflator: Fx,
}

impl Real {
    /// The real GDP that is stored; outside it there is no figure.
    const HELD: std::ops::RangeInclusive<i128> = 1..=MAX_SUM_Q16;

    pub(super) fn valid(&self) -> bool {
        Self::HELD.contains(&self.gdp) && self.goods_deflator > Fx::ZERO && self.deflator > Fx::ZERO
    }
}

/// `value / base` where it is above zero and fits.
fn ratio(value: i128, base: i128) -> Option<Fx> {
    let ratio = value.checked_mul(i128::from(Fx::ONE_RAW))?;
    let ratio = i64::try_from(ratio.checked_div(base)?).ok()?;
    (ratio > 0).then_some(Fx::from_raw(ratio))
}

pub fn real(
    period: &ProductionPeriod,
    nominal: &Production,
    prices: &ReferencePrices,
    nodes: &NodeTable,
    scope: Scope,
) -> Option<Real> {
    let [output, inputs] = revalued(period, prices, nodes, scope)?;
    // Services, public output, construction and goods without a reference price.
    let deflated = |rest: i128| Some(rest.checked_mul(output.real)? / output.nominal);
    let made =
        nominal.market_output + nominal.own_account + nominal.government + nominal.construction;
    let made = output.real.checked_add(deflated(made - output.nominal)?)?;
    let used = deflated(nominal.intermediate - inputs.nominal)?.checked_add(inputs.real)?;
    let mut gdp = made.checked_sub(used)?;
    if let Some(&(old, new)) = prices.link.get(&scope) {
        let (old, new) = (i128::from(old), i128::from(new));
        // Split off whole multiples so even a large GDP need not fit when multiplied by old.
        let whole = gdp.checked_div(new)?.checked_mul(old)?;
        gdp = whole.checked_add(gdp % new * old / new)?;
    }
    if !Real::HELD.contains(&gdp) {
        return None;
    }
    Some(Real {
        gdp,
        goods_deflator: ratio(output.nominal, output.real)?,
        deflator: ratio(nominal.gdp(), gdp)?,
    })
}
