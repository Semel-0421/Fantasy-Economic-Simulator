//! What a recipe earns a week at a place and whether it is worth running there, for whoever weighs
//! one: an investor, an owner who thinks of another method, a screen.
use super::input_store::InputStore;
use super::investment::output_scale;
use super::orders::DemandForecast;
use super::production::lines::{find_nearest_market, input_price, GoodsUsed, OutputMarkets};
use crate::context::Services;
use crate::economy::MarketStore;
use crate::seasons::offer::{free_stock, kept_weeks};
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::defs::{AidKind, FacilityDef, RecipeDef, RecipeLine};
use std::borrow::Cow;

const STOCK_WEEKS_ENOUGH: i64 = 26;
const INPUT_WEEKS_AT_HAND: i64 = 4;

/// What an owner does about a recipe's aid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AidUse {
    /// Buys it when it pays.
    Best,
    /// Runs without, as the thrifty do.
    Never,
}

/// What an owner counts on beside the prices of the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    pub aids: AidUse,
    /// What it owes of the usual worth of all it makes.
    pub royalty_permille: i64,
}

impl Terms {
    pub const PLAIN: Self = Self {
        aids: AidUse::Best,
        royalty_permille: 0,
    };
}

/// A place a recipe is judged at, and where its facilities sell with the project standing.
pub(crate) struct RecipeSite<'a> {
    pub node: i32,
    pub sold_at: OutputMarkets<'a>,
    world: &'a WorldState,
    services: &'a Services,
    db: &'a GameDatabase,
    turn: i32,
}

impl<'a> RecipeSite<'a> {
    /// `node` with the goods its facilities use.
    pub fn new(
        (world, services): (&'a WorldState, &'a Services),
        db: &'a GameDatabase,
        (node, turn): (i32, i32),
        used: Cow<'a, GoodsUsed>,
    ) -> Self {
        Self {
            node,
            sold_at: OutputMarkets::over(services, world.get(), used),
            world,
            services,
            db,
            turn,
        }
    }

    /// What a facility of type `def` at `level` earns a week with `recipe`, its upkeep paid.
    pub fn weekly_gain(
        &self,
        def: &FacilityDef,
        recipe: &RecipeDef,
        level: i32,
        terms: Terms,
    ) -> i64 {
        let config = &self.db.config;
        output_scale(level, config).mul_int(self.unit_margin(recipe, terms))
            - config.facility_upkeep[def.tier as usize] * i64::from(level)
    }

    /// A week's output of one level one facility at what it brings where it sells, less its inputs
    /// where it buys them, run with its aid or without, whichever earns more (aid redesign 5.2);
    /// 0 when an input is not in reach, as it cannot run.
    pub fn unit_margin(&self, recipe: &RecipeDef, terms: Terms) -> i64 {
        let config = &self.db.config;
        let markets = self.world.get::<MarketStore>();
        let (nodes, roads) = (self.services.get(), self.services.get());
        let cost = |lines: &[RecipeLine]| -> Option<i64> {
            let price = |good| input_price(nodes, markets, roads, self.node, good);
            lines
                .iter()
                .map(|l| Some(i64::from(l.quantity) * price(l.good)?))
                .sum()
        };
        let Some(inputs) = cost(&recipe.inputs) else {
            return 0;
        };
        // A new facility's run at the recipe as written: its inputs' lowest grade caps the output.
        let cap = recipe.inputs.iter().map(|l| l.good.grade()).min();
        let cap = cap.unwrap_or(QualityGrade::Best);
        let mut output = 0i64;
        let mut gap = 0i64;
        for line in &recipe.outputs {
            let price = self.sold_at.net_price(self.node, line.good);
            output += i64::from(line.quantity) * price;
            let base_price = markets.good_base_price[line.good.0 as usize];
            let base = i64::from(line.quantity) * i64::from(base_price);
            output -= config.facility_output_wage.mul_int(base);
            output -= base * terms.royalty_permille / 1000;
            if line.good.grade() < cap {
                let moved = config
                    .facility_aided_grade_up
                    .mul_int(i64::from(line.quantity));
                let higher = GoodId(line.good.0 + 1);
                gap += moved * (self.sold_at.net_price(self.node, higher) - price);
            }
        }
        let unaided = match recipe.aid_kind {
            AidKind::Quantity => config.facility_unaided_output.mul_int(output),
            AidKind::None | AidKind::Quality => output,
        };
        if terms.aids == AidUse::Never {
            return unaided - inputs;
        }
        let aided = cost(&recipe.aids).map(|aid| match recipe.aid_kind {
            AidKind::None => output,
            AidKind::Quantity => output - aid,
            AidKind::Quality => output + gap - aid,
        });
        aided.map_or(unaided, |aided| aided.max(unaided)) - inputs
    }

    /// Whether the markets ask for what `recipe` makes at `scale` and its inputs are at hand.
    pub fn wanted(&self, recipe: &RecipeDef, scale: Fx) -> bool {
        let markets = self.world.get::<MarketStore>();
        let min_plan = self.db.config.investment_min_plan.raw();
        for (i, line) in recipe.outputs.iter().enumerate() {
            let Some((at, cell, _)) = self.sold_at.find(self.node, line.good) else {
                return false;
            };
            // The forecast plans a maker at the market of its first output.
            let forecast = self.world.get::<DemandForecast>();
            if i == 0 && forecast.plan_of(self.db, cell, recipe.index as usize) < min_plan {
                return false;
            }
            // The market's own price shows it is short; the road charge is `unit_margin`'s.
            if markets.price[cell] < markets.good_base_price[line.good.0 as usize] {
                return false;
            }
            let enough = scale.mul_int(i64::from(line.quantity)) * STOCK_WEEKS_ENOUGH;
            let stock = i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell));
            let weeks = kept_weeks(self.services, at as i32, line.good.0, self.turn);
            let weekly = i64::from(markets.weekly_demand[cell]);
            if free_stock(stock, weekly, weeks) > enough {
                return false;
            }
        }
        self.inputs_at_hand(recipe, scale, None)
    }

    /// Whether the nearest markets, with the store of facility `store_of`, hold some weeks of
    /// every input `recipe` cannot run without.
    pub fn inputs_at_hand(&self, recipe: &RecipeDef, scale: Fx, store_of: Option<usize>) -> bool {
        let markets = self.world.get::<MarketStore>();
        let store = self.world.get::<InputStore>();
        let nodes = self.services.get::<NodeTable>();
        recipe.inputs.iter().all(|line| {
            let nearest = find_nearest_market(nodes, markets, self.node, line.good.0);
            let on_sale = nearest.map_or(0, |(_, cell)| {
                i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell))
            });
            let held = store_of.map_or(0, |f| store.held_in_any_grade(f, line.good.0));
            // A farm's seed is asked for one week: its harvest feeds it after that.
            let seed = recipe
                .outputs
                .iter()
                .any(|o| o.good.base_index() == line.good.base_index());
            let weeks = if seed { 1 } else { INPUT_WEEKS_AT_HAND };
            on_sale + held >= scale.mul_int(i64::from(line.quantity)) * weeks
        })
    }
}

#[cfg(test)]
mod tests;
