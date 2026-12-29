//! What the demand forecast's plan of a cell lets an investor build.
use super::aid_tests::open_markets;
use super::cap_tests::with_investor;
use super::*;
use crate::agents::demand_forecast::DemandForecastSystem;
use crate::agents::orders::DemandForecast;
use crate::agents::production::lines::{find_nearest_market, output_cells, OutputMarkets};
use crate::agents::production::lines_of;
use crate::economy::MarketStore;
use crate::{Simulation, System};
use fes_core::GoodId;
use fes_data::defs::{RecipeDef, RecipeLine};

#[test]
fn a_cell_whose_only_maker_closed_is_wanted_again() {
    let mut sim = crate::stats::journal_tests::fixture();
    let db = (*sim.context().services.database).clone();
    let lines = lines_of(sim.context());
    let facilities = sim.world().get::<FacilityTable>();
    let sells_at = |f: usize| output_cells(&lines, f).next().filter(|&cell| cell >= 0);
    let def_of = |f: usize| &db.facilities[facilities.def_index[f] as usize];
    let (f, cell) = (0..facilities.count())
        .filter(|&f| facilities.level[f] > 0 && facilities.owner[f] == OWNER_NPC)
        .filter(|&f| (lines.start[f]..lines.start[f + 1]).all(|k| lines.cell[k] >= 0))
        .find_map(|f| {
            let cell = sells_at(f)?;
            let alone = (0..facilities.count()).all(|g| g == f || sells_at(g) != Some(cell));
            alone.then_some((f, cell as usize))
        })
        .expect("the only maker of a cell");
    let (node, def) = (facilities.node[f], def_of(f).clone());
    sim.context_mut().clock_mut().turn = 13;
    open_markets(&mut sim, node, &def, 4);
    let wanted = |sim: &mut Simulation| {
        with_investor(sim, &db, |i| {
            i.site_at(node)
                .wanted(db.starting_recipe(def.index), Fx::ONE)
        })
    };
    assert!(wanted(&mut sim), "at the full plan");
    let world = &mut sim.context_mut().world;
    world.get_mut::<DemandForecast>().plan[cell] = db.config.forecast_min_plan.raw();
    assert!(!wanted(&mut sim), "at the minimum plan");

    sim.context_mut().world.get_mut::<FacilityTable>().level[f] = 0;
    // Its inputs have a user less at the node, which may move where another maker sells.
    let lines = lines_of(sim.context());
    let elsewhere = |g: usize| output_cells(&lines, g).next() != Some(cell as i32);
    assert!((0..lines.start.len() - 1).all(|g| g == f || elsewhere(g)));
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    assert!(wanted(&mut sim), "its maker is closed");
}

/// A village that carries a good nobody there uses, and a type that makes it from open markets.
pub(super) struct Village {
    pub sim: Simulation,
    pub db: GameDatabase,
    pub node: i32,
    pub def: FacilityDef,
    pub good: GoodId,
    pub base: i32,
    pub own: usize,
    pub town: usize,
}

impl Village {
    pub fn new() -> Self {
        Self::of(|_| true)
    }

    /// The first village whose type's recipe passes `keep`.
    pub fn of(keep: impl Fn(&RecipeDef) -> bool) -> Self {
        let mut sim = crate::stats::journal_tests::fixture();
        let db = (*sim.context().services.database).clone();
        let ctx = sim.context();
        let (nodes, markets) = (ctx.services.get::<NodeTable>(), ctx.world.get());
        let sold_at = OutputMarkets::of(&ctx.services, markets, ctx.world.get());
        let nearest = |node, good: GoodId| find_nearest_market(nodes, markets, node, good.0);
        let site = |node: i32, def: &FacilityDef| {
            let recipe = &db.recipes[def.method(db.era()).recipe];
            let [output] = &recipe.outputs[..] else {
                return None;
            };
            if !keep(recipe) {
                return None;
            }
            let bought = |l: &RecipeLine| {
                l.good.base_index() != output.good.base_index() && nearest(node, l.good).is_some()
            };
            if !may_stand(def, nodes, node) {
                return None;
            }
            let own = nearest(node, output.good)
                .filter(|&(at, _)| at as i32 == node)?
                .1;
            let town = sold_at.find(node, output.good)?.1;
            (own != town && recipe.inputs.iter().all(bought)).then_some((output.good, own, town))
        };
        let (node, def, (good, own, town)) = (0..nodes.count() as i32)
            .flat_map(|node| db.facilities.iter().map(move |def| (node, def)))
            .find_map(|(node, def)| Some((node, def.clone(), site(node, def)?)))
            .expect("a village that sells at its town");
        open_markets(&mut sim, node, &def, 4);
        let base = sim.world().get::<MarketStore>().good_base_price[good.0 as usize];
        let mut village = Self {
            sim,
            db,
            node,
            def,
            good,
            base,
            own,
            town,
        };
        village.clear(own, base);
        assert!(village.wanted(), "every market open");
        village
    }

    pub fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut()
    }

    /// Nothing on offer in `cell`, at `price`.
    fn clear(&mut self, cell: usize, price: i32) {
        let markets = self.markets();
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        (markets.stock[cell], markets.price[cell]) = (0, price);
    }

    pub fn plan(&mut self, cell: usize, plan: Fx) {
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<DemandForecast>().plan[cell] = plan.raw();
    }

    /// A type that uses the good and does not make it.
    pub fn user(&self) -> i32 {
        let is_good = |l: &RecipeLine| l.good.base_index() == self.good.base_index();
        let uses = |def: &&FacilityDef| {
            let recipe = &self.db.recipes[def.method(self.db.era()).recipe];
            recipe.inputs.iter().any(is_good) && !recipe.outputs.iter().any(is_good)
        };
        self.db.facilities.iter().find(uses).unwrap().index
    }

    pub fn group(&self) -> i32 {
        let groups = self.sim.world().get::<GroupTable>();
        let group = (0..groups.count()).find(|&g| groups.is_player[g] == 0);
        group.unwrap() as i32
    }

    /// A founding of `def` without cost, or a change of `facility` to it.
    pub fn project(facility: i32, def: &FacilityDef) -> Project {
        Project {
            facility,
            def: def.index,
            method: Some(def.methods[0]),
            repurpose: facility >= 0,
            plot: Some(Plot::Town { price: 0 }),
            ..Project::default()
        }
    }

    /// A facility of type `def` founded at the village.
    pub fn found(&mut self, def: i32) -> i32 {
        let (node, group) = (self.node, self.group());
        with_investor(&mut self.sim, &self.db, |i| {
            let def = &i.db.facilities[def as usize];
            i.found(node, group, &Self::project(-1, def));
            i.sys.facilities_at[node as usize].last().copied().unwrap()
        })
    }

    pub fn wanted(&mut self) -> bool {
        let (node, recipe) = (self.node, self.db.starting_recipe(self.def.index));
        with_investor(&mut self.sim, &self.db, |i| {
            i.site_at(node).wanted(recipe, Fx::ONE)
        })
    }
}

#[test]
fn the_plan_of_the_town_a_village_sells_at_decides() {
    let mut v = Village::new();
    let low = v.db.config.forecast_min_plan;
    v.plan(v.town, low);
    assert!(!v.wanted(), "the town is planned under the minimum");
    v.plan(v.town, Fx::ONE);
    v.plan(v.own, low);
    assert!(v.wanted(), "nobody sells at the village");
}

#[test]
fn the_price_and_the_stock_of_the_town_decide() {
    let mut v = Village::new();
    let (own, town, base) = (v.own, v.town, v.base);
    for (cell, wanted) in [(town, false), (own, true)] {
        v.markets().price[cell] = base - 1;
        assert_eq!(v.wanted(), wanted, "a low price");
        v.markets().price[cell] = base;
        v.markets().stock[cell] = 1_000_000;
        assert_eq!(v.wanted(), wanted, "a full shelf");
        v.markets().stock[cell] = 0;
    }
}

/// The founding of a user of the good is seen by the next project of the same run.
#[test]
fn a_user_founded_at_the_village_moves_the_market_asked() {
    let mut v = Village::new();
    v.plan(v.own, v.db.config.forecast_min_plan);
    assert!(v.wanted(), "sold at the town");
    let (node, group, user) = (v.node, v.group(), v.user());
    let maker = v.db.starting_recipe(v.def.index);
    with_investor(&mut v.sim, &v.db, |i| {
        let def = &i.db.facilities[user as usize];
        i.found(node, group, &Village::project(-1, def));
        assert!(
            !i.site_at(node).wanted(maker, Fx::ONE),
            "sold at the village"
        );
    });
}
