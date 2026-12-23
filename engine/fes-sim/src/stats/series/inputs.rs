//! H7: what the industries of a scope used of each other's goods in a year, read from the yearly
//! production accounts.
use crate::stats::aggregate::Scope;
use crate::stats::production_accounts::{ProductionClass, ProductionPeriod};
use crate::world::NodeTable;
use fes_core::Fx;
use std::collections::{BTreeMap, BTreeSet};

/// The households' own making, the industry the production accounts give them.
pub const HOUSEHOLDS: i32 = -1;
/// The import row of the scope: goods nobody in it made.
pub const IMPORTS: i32 = -2;

/// Row `i` supplies column `j`: `use_q16[i * n + j]` with `n` industries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputMatrix {
    pub industries: Vec<i32>,
    pub use_q16: Vec<i128>,
    pub output_q16: Vec<i128>,
}

impl InputMatrix {
    /// What industry `j` uses of industry `i` for each coin of its output.
    pub fn coefficient(&self, i: usize, j: usize) -> Option<Fx> {
        let output = self.output_q16[j];
        let used = self.use_q16[i * self.industries.len() + j];
        (output > 0)
            .then(|| used * i128::from(Fx::ONE_RAW) / output)
            .and_then(|raw| i64::try_from(raw).ok())
            .map(Fx::from_raw)
    }
}

/// Units by (good, industry).
type Units = BTreeMap<(i32, i32), i64>;

/// Splits a good's use among its makers by the units each made; the parts sum to `used`.
fn split(used: i128, makers: &[(i32, i64)], mut book: impl FnMut(i32, i128)) {
    let total: i128 = makers.iter().map(|&(_, units)| i128::from(units)).sum();
    if total == 0 {
        book(IMPORTS, used);
        return;
    }
    let (mut made, mut booked) = (0, 0);
    for &(industry, units) in makers {
        made += i128::from(units);
        let upto = used * made / total;
        book(industry, upto - booked);
        booked = upto;
    }
}

/// `value` is the worth of so many units of a good, in Q16 coins.
pub fn input_matrix(
    year: &ProductionPeriod,
    nodes: &NodeTable,
    scope: Scope,
    value: impl Fn(i32, i64) -> i128,
) -> InputMatrix {
    let (mut made, mut used) = (Units::new(), Units::new());
    for ((_, industry, good, class), row) in year.rows_in(nodes, scope) {
        let units = match class {
            ProductionClass::FacilityOutput | ProductionClass::HomeOutput => &mut made,
            ProductionClass::PurchasedInput
            | ProductionClass::StoredInput
            | ProductionClass::PurchasedAid
            | ProductionClass::StoredAid => &mut used,
            _ => continue,
        };
        *units.entry((good, industry)).or_default() += row.quantity;
    }
    let mut cells: BTreeMap<(i32, i32), i128> = BTreeMap::new();
    for (&(good, user), &units) in &used {
        let makers: Vec<_> = made
            .range((good, i32::MIN)..=(good, i32::MAX))
            .map(|(&(_, maker), &units)| (maker, units))
            .collect();
        split(value(good, units), &makers, |maker, part| {
            *cells.entry((maker, user)).or_default() += part;
        });
    }
    let rows = cells.keys().flat_map(|&(maker, user)| [maker, user]);
    let industries: BTreeSet<i32> = rows.chain(made.keys().map(|&(_, maker)| maker)).collect();
    let industries: Vec<i32> = industries.into_iter().collect();
    let n = industries.len();
    let at = |industry: i32| {
        industries
            .binary_search(&industry)
            .expect("a listed industry")
    };
    let mut use_q16 = vec![0; n * n];
    for (&(maker, user), &part) in &cells {
        use_q16[at(maker) * n + at(user)] = part;
    }
    let mut output_q16 = vec![0; n];
    for (&(good, maker), &units) in &made {
        output_q16[at(maker)] += value(good, units);
    }
    InputMatrix {
        industries,
        use_q16,
        output_q16,
    }
}
