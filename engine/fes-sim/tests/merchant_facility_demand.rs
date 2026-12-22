//! Merchants count the input demand of production facilities (user, 2026-12-22): grain cheap in
//! one market, a facility short of grain in the next one with only its own demand for it and no
//! dealer that can buy. A merchant carries the grain, consigns it on the shelf under its title
//! (lead's answer 1), and the facility buys it there in its weekly run, paying the merchant;
//! coins stay conserved and no grain is made on the way.
use crate::common;

use common::{build_sample, continent_money};
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_WHOLESALER};
use fes_sim::agents::{
    AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, InputStore,
};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::Simulation;

const PLENTY: i64 = 1_000_000;
const MODE_MANUAL: u8 = 0;
const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

struct Scene {
    sim: Simulation,
    /// Grain, every grade.
    grain: [i32; QualityGrade::COUNT],
    facility: usize,
    a: usize,
    here: i32,
    there: i32,
}

fn grain_ids(sim: &Simulation) -> [i32; QualityGrade::COUNT] {
    let db = &sim.context().services.database;
    let mid = db
        .try_get_good("grain", QualityGrade::Mid)
        .expect("grain")
        .0;
    let base = mid - mid % QualityGrade::COUNT as i32;
    std::array::from_fn(|g| base + g as i32)
}

/// Per continent, money less coin supply: the coins the staging handed out, which play must keep.
fn coin_gap(sim: &Simulation) -> Vec<i64> {
    let supply = &sim.world().get::<CurrencyState>().coin_supply;
    let gap = |(c, coins): (usize, &i64)| continent_money(sim, c) - coins;
    supply.iter().enumerate().map(gap).collect()
}

impl Scene {
    /// A grain-using facility, a market one short road away that sells grain, and one merchant
    /// row there; every other row stands still.
    fn new(facility_cash: i64) -> Self {
        let mut sim = build_sample(&["lod.mode,1", "merchants.must_act,0"]);
        sim.step().expect("step"); // LOD is set on the first turn
        let grain = grain_ids(&sim);
        let ctx = sim.context();
        let db = &ctx.services.database;
        let (nodes, routes) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<RouteTable>(),
        );
        let markets = ctx.world.get::<MarketStore>();
        let facilities = ctx.world.get::<FacilityTable>();
        let uses_grain = |f: usize| {
            let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
            recipe
                .inputs
                .iter()
                .any(|line| GoodId(line.good.0).base_index() == GoodId(grain[0]).base_index())
        };
        let (facility, route) = (0..facilities.count())
            .filter(|&f| uses_grain(f) && facilities.level[f] > 0)
            .find_map(|f| {
                let there = facilities.node[f];
                (0..routes.count())
                    .find(|&r| {
                        let from = routes.from[r] as usize;
                        // Facilities buy in their own node and the markets above it.
                        let mut above = nodes.parent[there as usize];
                        while above >= 0 && above != from as i32 {
                            above = nodes.parent[above as usize];
                        }
                        routes.to[r] == there
                            && above < 0
                            && nodes.continent[from] == nodes.continent[there as usize]
                            && routes.travel_turns[r] <= 2
                            && markets.carries(from, grain[QualityGrade::Mid as usize])
                    })
                    .map(|r| (f, r))
            })
            .expect("a grain-using facility one short road from a grain market");
        let (here, there) = (routes.from[route], routes.to[route]);
        let agents = ctx.world.get::<AgentTable>();
        let groups = ctx.world.get::<GroupTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let state = &contracts.intermediation;
        let a = (0..agents.count())
            .find(|&a| {
                let row = a as i32;
                let group = agents.group[a];
                agents.owner[a] == OWNER_NPC
                    && (group < 0 || groups.kind[group as usize] == KIND_COMPANY)
                    && !state.employment.contains_key(&row)
                    && !state.loads.contains_key(&row)
                    && !state.shipments.values().any(|s| s.carrying_row == row)
                    && !contracts.detailed_carriage.values().any(|c| c.row == row)
                    && !state
                        .carriage
                        .values()
                        .any(|c| c.carrier == Account::Merchant(row))
                    && !state.agencies.values().any(|c| c.agent_row == row)
                    && !contracts.seller.contains(&row)
                    && !contracts.buyer.contains(&row)
            })
            .expect("an unbooked NPC row trading on its own account");
        let mut scene = Self {
            sim,
            grain,
            facility,
            a,
            here,
            there,
        };
        scene.stage(facility_cash);
        scene
    }

    fn stage(&mut self, facility_cash: i64) {
        self.sim.context_mut().schedule = fes_sim::schedule::TierSchedule::every_turn();
        let (a, here, there, f) = (self.a, self.here, self.there, self.facility);
        let grain = self.grain;
        let parents: Vec<i32> = {
            let nodes = self.sim.context().services.get::<NodeTable>();
            let mut up = vec![there];
            let mut n = nodes.parent[there as usize];
            while n >= 0 {
                up.push(n);
                n = nodes.parent[n as usize];
            }
            up
        };
        assert!(
            !parents.contains(&here),
            "the grain market is outside the facility's reach"
        );
        let farms: Vec<usize> = {
            let ctx = self.sim.context();
            let db = &ctx.services.database;
            let facilities = ctx.world.get::<FacilityTable>();
            let makes_grain = |i: &usize| {
                let recipe = &db.recipes[db.facilities[facilities.def_index[*i] as usize].recipe];
                recipe
                    .outputs
                    .iter()
                    .any(|line| GoodId(line.good.0).base_index() == GoodId(grain[0]).base_index())
            };
            (0..facilities.count()).filter(makes_grain).collect()
        };
        let w = &mut self.sim.context_mut().world;
        let agents = w.get_mut::<AgentTable>();
        for (i, mode) in agents.mode.iter_mut().enumerate() {
            if i != a {
                *mode = MODE_MANUAL;
            }
        }
        agents.mode[a] = MODE_AUTOMATED;
        agents.node[a] = here;
        agents.home[a] = here;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = PLENTY;
        agents.negative_cash_weeks[a] = 0;
        w.get_mut::<CargoTable>()
            .clear(MERCHANT_HOLDER_BASE + a as i32);
        for good in grain {
            w.get_mut::<InputStore>().clear(f, good);
        }
        // No farm feeds the facility: every grain maker is closed.
        let facilities = w.get_mut::<FacilityTable>();
        for farm in farms {
            facilities.level[farm] = 0;
        }
        facilities.cash[f] = facility_cash;
        let markets = w.get_mut::<MarketStore>();
        // No grain anywhere the facility may buy; cheap grain at `here`.
        for &node in &parents {
            for good in grain {
                if let Some(cell) = markets.try_find_cell(node as usize, good) {
                    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
                        markets.withdraw_owned(cell, lot.owner, lot.units);
                    }
                    markets.price[cell] = 10;
                }
            }
        }
        let cell = markets
            .try_find_cell(here as usize, grain[QualityGrade::Mid as usize])
            .expect("grain at here");
        markets.price[cell] = 3;
        // The seller is a dealer founded for the test; the facility's market gets none.
        let seller = Account::Group(w.get_mut::<GroupTable>().add_wholesaler(here));
        let markets = w.get_mut::<MarketStore>();
        assert!(markets.consign_owned(cell, seller, 400));
        let groups = w.get_mut::<GroupTable>();
        for g in 0..groups.count() {
            if groups.kind[g] == KIND_WHOLESALER {
                // No dealer that can buy at the facility's market.
                let parent_of_there = parents.contains(&groups.node[g]);
                groups.cash[g] = if parent_of_there { 0 } else { PLENTY };
            }
        }
    }

    fn merchant_units_there(&self) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        let merchant = Account::Merchant(self.a as i32);
        self.grain
            .iter()
            .filter_map(|&good| markets.try_find_cell(self.there as usize, good))
            .map(|cell| i64::from(markets.owned_by(cell, merchant)))
            .sum()
    }

    fn carried(&self) -> i64 {
        let cargo = self.sim.world().get::<CargoTable>();
        let holder = MERCHANT_HOLDER_BASE + self.a as i32;
        (0..cargo.count())
            .filter(|&r| cargo.holders()[r] == holder && self.is_grain(cargo.goods()[r]))
            .map(|r| i64::from(cargo.quantities()[r]))
            .sum()
    }

    fn is_grain(&self, good: i32) -> bool {
        self.grain.contains(&good)
    }

    /// Plays `turns` turns; returns grain units (merchant bought, facility bought from the
    /// merchant, merchant sold to anyone else), checking coins every turn.
    fn play(&mut self, turns: i32) -> (i64, i64, i64) {
        let merchant = Account::Merchant(self.a as i32);
        let facility = Account::Facility(self.facility as i32);
        let (mut bought, mut used, mut sold) = (0, 0, 0);
        let gap = coin_gap(&self.sim);
        for t in 0..turns {
            let start = self.sim.world().journal.goods().len();
            self.sim.step().expect("step");
            assert_eq!(coin_gap(&self.sim), gap, "coins kept, turn {t}");
            for g in &self.sim.world().journal.goods()[start..] {
                if !self.is_grain(g.good) {
                    continue;
                }
                if g.buyer == merchant {
                    bought += g.qty;
                }
                if g.seller == merchant && g.buyer == facility {
                    used += g.qty;
                } else if g.seller == merchant {
                    sold += g.qty;
                }
            }
        }
        (bought, used, sold)
    }
}

#[test]
fn a_merchant_consigns_grain_for_a_facility_without_a_dealer() {
    let mut scene = Scene::new(PLENTY);
    let (bought, used, sold) = scene.play(10);
    assert!(used > 0, "the facility bought the consigned grain and ran");
    let left = scene.merchant_units_there() + scene.carried();
    assert!(
        used + sold + left <= bought,
        "no grain is made on the way: {used} + {sold} + {left} > {bought}"
    );
}

#[test]
fn no_trip_for_a_facility_that_cannot_pay() {
    let mut scene = Scene::new(0);
    let (_, used, _) = scene.play(10);
    assert_eq!((used, scene.merchant_units_there()), (0, 0));
}
