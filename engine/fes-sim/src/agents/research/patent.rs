//! What the holder of a patent does with it: keep it, or sell its use to everybody (era change R11).
use super::Research;
use crate::agents::eras::{gain_of_node, usual_week, MethodShares};
use crate::agents::investment::output_scale;
use crate::agents::production::lines::OutputMarkets;
use crate::agents::{FacilityTable, GroupTable};
use crate::context::{Services, SimContext};
use crate::economy::metals_math::permille_of;
use crate::economy::MarketStore;
use crate::world::{NodeBanks, WorldState};
use fes_data::defs::{Method, RecipeDef};
use fes_data::research::TechId;
use std::collections::BTreeMap;

/// The first holder of a right keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PatentKept {
    pub nation: i32,
    pub tech: TechId,
}

/// The holder of a patent sells its use to everybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RightSold {
    pub nation: i32,
    pub tech: TechId,
}

/// Whether an owner sells: it takes in more than it loses by being no longer alone.
fn sells(royalties_a_week: i64, lost_alone_a_week: i64) -> bool {
    royalties_a_week > lost_alone_a_week
}

/// The choice at the beginning of a right.
pub(super) fn weigh_first(ctx: &mut SimContext, nation: i32, tech: TechId) {
    weigh(ctx, nation, tech);
    let rights = &ctx.world.get::<Research>().rights;
    if rights.keeper(nation, tech).is_some() {
        ctx.events.publish(PatentKept { nation, tech });
    }
}

/// The choice of a new year, of all who still keep a right.
pub(super) fn weigh_again(ctx: &mut SimContext) {
    let rows = &ctx.world.get::<Research>().rights.rows;
    let kept = rows.iter().filter(|(_, right)| right.kept);
    let kept: Vec<_> = kept.map(|(&key, _)| key).collect();
    for (nation, tech) in kept {
        weigh(ctx, nation, tech);
    }
}

/// The holder sells if that pays; the player decides by hand.
fn weigh(ctx: &mut SimContext, nation: i32, tech: TechId) {
    let keeper = ctx.world.get::<Research>().rights.keeper(nation, tech);
    let is_player = |group: i32| ctx.world.get::<GroupTable>().is_player[group as usize] != 0;
    let Some(holder) = keeper.filter(|&group| !is_player(group)) else {
        return;
    };
    let shares = MethodShares::of_week(ctx);
    let trade = Trade::of(&ctx.world, &ctx.services, nation, tech);
    if sells(trade.royalties(&shares), trade.lost_alone(holder)) {
        sell(ctx, nation, tech);
    }
}

/// The holder sells the use for good.
pub(crate) fn sell(ctx: &mut SimContext, nation: i32, tech: TechId) {
    let rights = &mut ctx.world.get_mut::<Research>().rights;
    if rights.sell(nation, tech) {
        ctx.events.publish(RightSold { nation, tech });
    }
}

/// The workshops of a nation that could work by a node.
struct Trade<'a> {
    world: &'a WorldState,
    services: &'a Services,
    nation: i32,
    tech: TechId,
    /// Each with its method of the node.
    rows: Vec<(usize, Method)>,
}

impl<'a> Trade<'a> {
    fn of(world: &'a WorldState, services: &'a Services, nation: i32, tech: TechId) -> Self {
        let mut trade = Self {
            world,
            services,
            nation,
            tech,
            rows: Vec::new(),
        };
        let (facilities, banks) = (world.get::<FacilityTable>(), services.get::<NodeBanks>());
        let is_there = |f: usize| {
            facilities.level[f] > 0 && banks.nation_of(services.get(), facilities.node[f]) == nation
        };
        let rows = (0..facilities.count()).filter(|&f| is_there(f));
        trade.rows = rows.filter_map(|f| Some((f, trade.method(f)?))).collect();
        trade
    }

    /// The method of the node that workshop `f` could run.
    fn method(&self, f: usize) -> Option<Method> {
        let (db, facilities) = (&self.services.database, self.world.get::<FacilityTable>());
        let def = &db.facilities[facilities.def_index[f] as usize];
        let mut methods = def.methods.iter().copied();
        methods.find(|method| db.tech(def, method.era) == Some(self.tech))
    }

    /// The royalties of a week in which all who pay any work by the node.
    fn royalties(&self, shares: &MethodShares) -> i64 {
        let db = &self.services.database;
        let groups = &self.world.get::<FacilityTable>().group;
        let rights = &self.world.get::<Research>().rights;
        let is_free = |f: usize| rights.owed_to(groups[f], self.nation, self.tech).is_none();
        let free = self.rows.iter().filter(|&&(f, _)| is_free(f));
        let free: i64 = free
            .map(|&(f, method)| usual_week(self.world, db, f, method))
            .sum();
        let pay = shares.value(self.nation, self.tech) - free;
        permille_of(pay, db.config.research.royalty_permille)
    }

    /// What the workshops of `holder` lose in a week in which all work by the node: of the gain of
    /// each the part that others make of its first output for the same market.
    fn lost_alone(&self, holder: i32) -> i64 {
        let facilities = self.world.get::<FacilityTable>();
        let own = self
            .rows
            .iter()
            .filter(|(f, _)| facilities.group[*f] == holder);
        let own: Vec<usize> = own.map(|&(f, _)| f).collect();
        let made = Made::by(self, holder, &own);
        let gain = |f| gain_of_node(self.world, self.services, f, self.tech);
        let lost = own.into_iter().filter_map(|f| made.others_part(f, gain(f)));
        lost.sum()
    }
}

/// A market and a good in any grade.
type Goods = (usize, i32);

/// What can be made in a week for the markets of a holder.
struct Made {
    /// By own workshop: where it sells its first output.
    sold: BTreeMap<usize, Goods>,
    /// The units of the holder and those of all.
    units: BTreeMap<Goods, [i64; 2]>,
}

impl Made {
    fn by(trade: &Trade, holder: i32, own: &[usize]) -> Self {
        let (world, db) = (trade.world, &trade.services.database);
        let facilities = world.get::<FacilityTable>();
        let markets = world.get::<MarketStore>();
        let sold_at = OutputMarkets::of(trade.services, markets, facilities);
        let recipe = |f: usize| -> &RecipeDef {
            match trade.method(f) {
                Some(method) => &db.recipes[method.recipe],
                None => facilities.recipe_of(db, f),
            }
        };
        let goods = |f: usize, line: usize| -> Option<Goods> {
            let good = recipe(f).outputs.get(line)?.good;
            let (market, ..) = sold_at.find(facilities.node[f], good)?;
            Some((market, good.base_index()))
        };
        let sold = own.iter().filter_map(|&f| Some((f, goods(f, 0)?)));
        let sold: BTreeMap<usize, Goods> = sold.collect();
        let units = sold.values().map(|&goods| (goods, [0; 2]));
        let mut units: BTreeMap<Goods, [i64; 2]> = units.collect();
        for f in (0..facilities.count()).filter(|&f| facilities.level[f] > 0) {
            let scale = output_scale(facilities.level[f], &db.config);
            let is_own = i64::from(facilities.group[f] == holder);
            let lines = recipe(f).outputs.iter().enumerate();
            let sold = lines.filter_map(|(i, line)| Some((goods(f, i)?, line.quantity)));
            for (goods, quantity) in sold {
                let made = scale.mul_int(i64::from(quantity));
                units
                    .entry(goods)
                    .and_modify(|[own, all]| (*own, *all) = (*own + made * is_own, *all + made));
            }
        }
        Self { sold, units }
    }

    /// The part of `gain` that goes to the others who make what own workshop `f` makes.
    fn others_part(&self, f: usize, gain: i64) -> Option<i64> {
        let [own, all] = self.units[self.sold.get(&f)?];
        let part = i128::from(gain) * i128::from(all - own) / i128::from(all.max(1));
        i64::try_from(part).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two examples of R11, coins a week.
    #[test]
    fn an_owner_sells_when_it_takes_in_more_than_it_loses() {
        assert!(sells(64_700, 28_800), "one of twelve, two to a town");
        assert!(
            !sells(11_800, 67_300),
            "three of five, a rival in each town"
        );
        assert!(!sells(100, 100));
    }
}
