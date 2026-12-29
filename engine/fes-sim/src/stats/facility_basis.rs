use crate::agents::asset_prices::facility_value;
use crate::agents::FacilityTable;
use crate::clock::WEEKS_PER_YEAR;
use crate::SimContext;
use std::collections::BTreeMap;

/// Noncash building basis in local coins. The key follows the facility through owner changes.
/// Absence means that the building's original cost is unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FacilityBasis {
    pub(super) vintages: BTreeMap<usize, Vec<(i32, i64)>>,
}

impl FacilityBasis {
    /// The placed buildings are endowed at the engine's tier and level value.
    /// Their separately seeded operating cash is already in the transfer journal.
    pub(crate) fn seed(ctx: &SimContext) -> Self {
        let mut basis = Self::default();
        let facilities = ctx.world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            if facilities.level[f] > 0 {
                basis.found(
                    f,
                    ctx.turn(),
                    facility_value(&ctx.services.database, facilities, f),
                );
            }
        }
        basis
    }

    pub(crate) fn found(&mut self, f: usize, turn: i32, cost: i64) {
        self.vintages.insert(f, vec![(turn, cost)]);
    }

    pub(crate) fn add(&mut self, f: usize, turn: i32, cost: i64) {
        if let Some(layers) = self.vintages.get_mut(&f) {
            layers.push((turn, cost));
        }
    }

    pub(crate) fn reset(&mut self, f: usize) {
        self.vintages.remove(&f);
    }

    /// Each addition depreciates from its own week; round its carrying value down to whole coins.
    pub(crate) fn value(&self, f: usize, turn: i32, years: u32) -> Option<i64> {
        let life = i64::from(years) * i64::from(WEEKS_PER_YEAR);
        if life == 0 {
            return None;
        }
        let mut total = 0i128;
        for &(placed, cost) in self.vintages.get(&f)? {
            let age = (i64::from(turn) - i64::from(placed)).clamp(0, life);
            total += i128::from(cost) * i128::from(life - age) / i128::from(life);
        }
        i64::try_from(total).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layer_depreciates_to_zero_over_twenty_years() {
        let mut basis = FacilityBasis::default();
        basis.found(8, 0, 1040);
        basis.add(8, 520, 520);
        assert_eq!(basis.value(8, 520, 20), Some(1040));
        assert_eq!(basis.value(8, 1040, 20), Some(260));
        assert_eq!(basis.value(8, 1560, 20), Some(0));
        basis.reset(8);
        basis.add(8, 1561, 4);
        assert_eq!(basis.value(8, 1561, 20), None);
    }
}

#[cfg(test)]
mod construction_tests {
    use crate::agents::investment::{found_facility, Founding};
    use crate::agents::plots::Plot;
    use crate::agents::production::seed::needs_seed;
    use crate::agents::{FacilityTable, GroupTable};
    use crate::stats::journal_tests::fixture;

    #[test]
    fn private_construction_excludes_the_plot_and_working_cash() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let sample = ctx.world.get::<FacilityTable>();
        // A type without seed: the founding moves no goods, only the building, plot and cash.
        let db = &ctx.services.database;
        let first = (0..sample.count())
            .find(|&f| !needs_seed(db, sample.def_index[f]))
            .expect("a type without seed stands");
        let (node, def_index) = (sample.node[first], sample.def_index[first]);
        let tier = ctx.services.database.facilities[def_index as usize].tier as usize;
        let config = &ctx.services.database.config;
        let building = config.facility_value[tier];
        let working_cash = config.facility_start_cash[tier];
        let plot = Plot::Town { price: 173 };
        let cost = building + working_cash + plot.cost();
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(0, node, 0, cost * 100, false);
        let f = found_facility(
            (&mut ctx.world, &mut ctx.events),
            (&ctx.services.database, &ctx.services),
            Founding {
                node,
                group,
                def_index,
                method: ctx.services.database.facilities[def_index as usize].methods[0],
                equipped: true,
                plot,
                cost: building + working_cash,
                opens: 1,
            },
        )
        .expect("the group pays for it");
        assert_eq!(
            ctx.world.facility_basis.value(f, ctx.turn(), 20),
            Some(building)
        );
        assert_eq!(ctx.world.get::<FacilityTable>().cash[f], working_cash);
        let period = crate::stats::aggregate::current_quarter(
            &ctx.world,
            ctx.services.get::<crate::world::NodeTable>(),
        );
        let statement =
            crate::stats::disclosure::true_statement(ctx, group as usize, &period, None, None)
                .unwrap();
        assert_eq!(statement.cash_flow.investing, -(cost - working_cash));
        assert_eq!(statement.cash_flow.operating, 0);
        assert!(!statement
            .income
            .cash_received
            .contains_key(&crate::stats::TransferKind::Seeding));
        assert_eq!(
            statement
                .income
                .cash_paid
                .get(&crate::stats::TransferKind::Seeding)
                .copied()
                .unwrap_or(0),
            ctx.world
                .journal
                .records()
                .iter()
                .filter(|r| r.payer == crate::stats::Account::Group(group)
                    && matches!(r.payee, crate::stats::Account::Group(_))
                    && r.kind == crate::stats::TransferKind::Seeding)
                .map(|r| r.amount)
                .sum::<i64>()
        );
    }
}
