//! H3: the rate every bond issuer's debt accrues at, and its spread over the continent's lowest.
//! Bonds have no price here, so this is an accrual rate and no market yield.
use super::shares::Ring;
use crate::agents::credit_system::BondRate;
use crate::agents::BondTable;
use crate::context::SimContext;
use crate::stats::bond_evidence::seat;
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

/// By issuer: a group row, or `!nation` for a state. An issuer without a bond at a quarter end
/// leaves the table, so a ring has no gap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RateHistory {
    /// Raw `Fx` per year.
    pub rate: BTreeMap<i32, Ring>,
    /// Over the lowest rate of the issuer's continent that quarter.
    pub spread: BTreeMap<i32, Ring>,
}

impl RateHistory {
    pub(crate) fn close_quarter(&mut self, ctx: &SimContext) {
        let world = &ctx.world;
        let Some(bonds) = world.try_get::<BondTable>() else {
            return;
        };
        let nodes = ctx.services.get::<NodeTable>();
        let config = &ctx.services.database.config;
        let mut issuers = BTreeMap::new();
        for (&issuer, _) in bonds.issuer.iter().zip(&bonds.face).filter(|(_, &f)| f > 0) {
            issuers.entry(issuer).or_insert_with(|| {
                let continent = nodes.continent[seat(world, issuer) as usize];
                let rate = BondRate::of(world, config, issuer).yearly();
                (continent, rate.raw())
            });
        }
        self.observe(Ring::closing_quarter(ctx.turn()), &issuers);
    }

    /// `issuers` holds each one's continent and rate.
    pub(crate) fn observe(&mut self, quarter: i32, issuers: &BTreeMap<i32, (i32, i64)>) {
        let mut lowest = BTreeMap::new();
        for &(continent, rate) in issuers.values() {
            let low = lowest.entry(continent).or_insert(rate);
            *low = rate.min(*low);
        }
        self.rate.retain(|issuer, _| issuers.contains_key(issuer));
        self.spread.retain(|issuer, _| issuers.contains_key(issuer));
        for (&issuer, &(continent, rate)) in issuers {
            let over = rate - lowest[&continent];
            self.rate.entry(issuer).or_default().push(quarter, rate);
            self.spread.entry(issuer).or_default().push(quarter, over);
        }
    }

    /// The continent's lowest rate at the last quarter end.
    pub fn lowest(&self, continent: i32, nodes: &NodeTable, world: &WorldState) -> Option<Fx> {
        self.rate
            .iter()
            .filter(|(&issuer, _)| nodes.continent[seat(world, issuer) as usize] == continent)
            .filter_map(|(_, ring)| ring.last())
            .min()
            .map(Fx::from_raw)
    }

    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        let groups = world
            .try_get::<crate::agents::GroupTable>()
            .map_or(0, |groups| groups.count());
        let nations = world
            .try_get::<crate::agents::BankState>()
            .map_or(0, |banks| banks.reserve.len());
        let known = |issuer: i32| {
            let (id, count) = if issuer < 0 {
                (!issuer, nations)
            } else {
                (issuer, groups)
            };
            (id as usize) < count
        };
        self.rate.keys().eq(self.spread.keys())
            && self.rate.iter().all(|(&issuer, rate)| {
                let spread = &self.spread[&issuer];
                known(issuer)
                    && rate.valid()
                    && !rate.values.is_empty()
                    && (rate.first_quarter, rate.values.len())
                        == (spread.first_quarter, spread.values.len())
                    && rate
                        .values
                        .iter()
                        .zip(&spread.values)
                        .all(|(rate, over)| (0..=*rate).contains(over))
            })
    }
}
