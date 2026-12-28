//! How far the workshops of a trade in a nation have come (era change M6, X1): counted at most once
//! a week, by the first who asks.
use crate::agents::investment::output_scale;
use crate::agents::FacilityTable;
use crate::context::{Services, SimContext};
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::database::GameDatabase;
use fes_data::defs::Method;
use fes_data::research::TechId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Of the open workshops whose type can do a thing, how many do it. The others count neither way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    able: i64,
    doing: i64,
}

impl Tally {
    fn add(&mut self, does: bool) {
        self.able += 1;
        self.doing += i64::from(does);
    }

    fn permille(self) -> i64 {
        self.doing * 1000 / self.able.max(1)
    }
}

/// The workshops of each trade in each nation by their methods. Places outside every nation stand
/// under nation -1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MethodShares {
    /// By nation and node of research: who works by its method or a newer one.
    used: BTreeMap<(i32, TechId), Tally>,
    /// By nation, trade and era: who works by a newer method.
    newer: BTreeMap<(i32, i32, u8), Tally>,
    /// By nation and node of research: the coins a week.
    value: BTreeMap<(i32, TechId), i64>,
}

impl MethodShares {
    pub fn of(world: &WorldState, services: &Services) -> Self {
        let (db, facilities) = (&services.database, world.get::<FacilityTable>());
        let (banks, nodes) = (services.get::<NodeBanks>(), services.get::<NodeTable>());
        let mut shares = Self::default();
        for f in (0..facilities.count()).filter(|&f| facilities.level[f] > 0) {
            let nation = banks.nation_of(nodes, facilities.node[f]);
            shares.count(world, db, f, nation);
        }
        shares
    }

    /// The shares of this week, as they stood at its first question. Not saved, so never kept for
    /// another week: a loaded world would hold others.
    pub(crate) fn of_week(ctx: &mut SimContext) -> Arc<Self> {
        let turn = ctx.turn();
        if ctx.services.try_get::<WeekShares>().is_none() {
            let added = ctx.services.add(WeekShares::default());
            added.expect("the shares are added once");
        }
        let held = ctx.services.get::<WeekShares>();
        if let Some((_, shares)) = held.0.as_ref().filter(|(week, _)| *week == turn) {
            return Arc::clone(shares);
        }
        ctx.world.probe().count(Counter::MethodSharesBuilt, 1);
        let shares = Arc::new(Self::of(&ctx.world, &ctx.services));
        ctx.services.get_mut::<WeekShares>().0 = Some((turn, Arc::clone(&shares)));
        shares
    }

    fn count(&mut self, world: &WorldState, db: &GameDatabase, f: usize, nation: i32) {
        let facilities = world.get::<FacilityTable>();
        let def = &db.facilities[facilities.def_index[f] as usize];
        let (runs, scale) = (
            facilities.method[f],
            output_scale(facilities.level[f], &db.config),
        );
        let usual = &world.get::<MarketStore>().good_usual_price;
        let worth = |method: &Method| -> i64 {
            let outputs = db.recipes[method.recipe].outputs.iter();
            let price = |good: fes_core::GoodId| i64::from(usual[good.0 as usize]);
            outputs.map(|l| i64::from(l.quantity) * price(l.good)).sum()
        };
        for method in &def.methods {
            if let Some(tech) = db.tech(def, method.era) {
                let key = (nation, tech);
                self.used.entry(key).or_default().add(runs >= method.era);
                *self.value.entry(key).or_default() += scale.mul_int(worth(method));
            }
        }
        let (Some(trade), Some(newest)) = (db.trade(def), def.methods.last()) else {
            return;
        };
        for than in 1..newest.era {
            let key = (nation, trade, than);
            self.newer.entry(key).or_default().add(runs > than);
        }
    }

    /// The part of the workshops of `tech`'s trade in `nation` that took up its method, of those
    /// whose type has one.
    pub fn used_permille(&self, nation: i32, tech: TechId) -> i64 {
        let tally = self.used.get(&(nation, tech)).copied();
        tally.unwrap_or_default().permille()
    }

    /// The part of `trade` in `nation` that works by a newer method than that of the era `than`, of
    /// those whose type has one.
    pub fn newer_permille(&self, nation: i32, trade: i32, than: u8) -> i64 {
        let tally = self.newer.get(&(nation, trade, than)).copied();
        tally.unwrap_or_default().permille()
    }

    /// What the whole trade in `nation` would make a week by the method of `tech`, at full capacity
    /// and usual prices.
    pub fn value(&self, nation: i32, tech: TechId) -> i64 {
        self.value.get(&(nation, tech)).copied().unwrap_or(0)
    }
}

/// The last shares counted and their week. A service: never saved.
#[derive(Default)]
struct WeekShares(Option<(i32, Arc<MethodShares>)>);

#[cfg(test)]
mod tests;
