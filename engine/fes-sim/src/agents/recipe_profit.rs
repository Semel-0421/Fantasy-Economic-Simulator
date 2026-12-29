//! What a recipe earns a week at a place and whether it is worth running there, for whoever weighs
//! one: an investor, an owner who thinks of another method, a screen.
use super::investment::output_scale;
use super::orders::DemandForecast;
use super::production::lines::{find_nearest_market, input_price, GoodsUsed, OutputMarkets};
use super::production::seed::is_seed;
use super::FacilityTable;
use crate::context::Services;
use crate::economy::MarketStore;
use crate::seasons::offer::{free_stock, kept_weeks};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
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

/// How much of what a run makes of a good finds buyers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sells {
    part: Fx,
    /// Only while less than some weeks of it lie unsold.
    needs_room: bool,
}

/// The share of its capacity a workshop uses by a recipe, and what a maker of machines sells of its
/// runs: of the machine and of the rest (era change N3). Other recipes sell all they make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub share: Fx,
    machine: Sells,
    rest: Sells,
}

impl Use {
    /// As a founder counts: all of it, for the machine, and the rest while its market has room.
    const FOUNDED: Self = Self {
        share: Fx::ONE,
        machine: Sells {
            part: Fx::ONE,
            needs_room: false,
        },
        rest: Sells {
            part: Fx::ONE,
            needs_room: true,
        },
    };

    /// Of a maker whose market takes these shares of its capacity: it runs for the greater, for the
    /// rest on a tie, and the other sells no more than its own share, while its market has room.
    pub fn greater([machine, rest]: [Fx; 2]) -> Self {
        let share = machine.max(rest);
        let of_run = |used: Fx, needs_room: bool| Sells {
            part: if used == share { Fx::ONE } else { used / share },
            needs_room,
        };
        Self {
            share,
            machine: of_run(machine, machine <= rest),
            rest: of_run(rest, rest < machine),
        }
    }

    pub fn at_most(self, share: Fx) -> Self {
        Self {
            share: Fx::min(self.share, share),
            ..self
        }
    }
}

/// A workshop at work by a recipe, as its owner counts it: with the aid or without.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its runs of level one.
    scale: Fx,
    /// The part it makes of the outputs as written: less than all without an aid of quantity.
    made: Fx,
    pub used: Use,
    /// What a run of level one earns.
    pub margin: i64,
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
    /// What no market has a price for yet counts at its usual one.
    is_guess: bool,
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
            is_guess: false,
        }
    }

    /// Counts a good at its usual price where it is not in trade or no market in reach carries it.
    pub fn guessing(self, is_guess: bool) -> Self {
        Self { is_guess, ..self }
    }

    /// The node of workshop `f` once `f` runs `recipe`.
    pub fn after_change(
        (world, services): (&'a WorldState, &'a Services),
        (f, recipe): (usize, &RecipeDef),
    ) -> Self {
        let (db, facilities) = (&*services.database, world.get::<FacilityTable>());
        let node = facilities.node[f];
        let here = |&row: &i32| facilities.node[row as usize] == node;
        let rows: Vec<i32> = (0..facilities.count() as i32).filter(here).collect();
        let used = GoodsUsed::after_change(db, facilities, &rows, (f, recipe));
        let turn = world.get::<SimClock>().turn;
        Self::new((world, services), db, (node, turn), Cow::Owned(used))
    }

    /// What a facility of type `def` at `level` earns a week with `recipe`, its upkeep paid.
    pub fn weekly_gain(
        &self,
        def: &FacilityDef,
        recipe: &RecipeDef,
        level: i32,
        terms: Terms,
    ) -> i64 {
        let scale = output_scale(level, &self.db.config);
        scale.mul_int(self.unit_margin(recipe, scale, terms)) - self.upkeep(def, level)
    }

    /// `weekly_gain` of a facility that works like `run`. What does not pay its inputs is not made.
    /// The upkeep counts whole at any use, though hands without work get no wage: hands a newer
    /// method saves in a full market are no gain, else every farm of a full region would change
    /// (era change M2).
    pub fn gain_of(&self, def: &FacilityDef, level: i32, run: &Run) -> i64 {
        (run.scale * run.used.share).mul_int(run.margin.max(0)) - self.upkeep(def, level)
    }

    fn upkeep(&self, def: &FacilityDef, level: i32) -> i64 {
        self.db.config.facility_upkeep[def.tier as usize] * i64::from(level)
    }

    /// The `Run::margin` of a facility at `scale` as a founder counts.
    pub fn unit_margin(&self, recipe: &RecipeDef, scale: Fx, terms: Terms) -> i64 {
        self.run(recipe, scale, terms, |_| Use::FOUNDED).margin
    }

    /// The week of a facility at `scale`: its output at what it brings where it sells, less its
    /// inputs where it buys them, with its aid where that adds more than it costs (aid redesign 5.2);
    /// it earns 0 when an input is not in reach, as it cannot run. A maker of machines counts what
    /// else it makes only while that sells (era change N3). `used` says how it is used, by the part
    /// it makes of its outputs.
    pub fn run(
        &self,
        recipe: &RecipeDef,
        scale: Fx,
        terms: Terms,
        used: impl Fn(Fx) -> Use,
    ) -> Run {
        let cost = |lines: &[RecipeLine]| -> Option<i64> {
            lines
                .iter()
                .map(|l| Some(i64::from(l.quantity) * self.bought_at(l.good)?))
                .sum()
        };
        let run = |made: Fx| Run {
            scale,
            made,
            used: used(made),
            margin: 0,
        };
        let part = match recipe.aid_kind {
            AidKind::Quantity => self.db.config.facility_unaided_output,
            AidKind::None | AidKind::Quality => Fx::ONE,
        };
        // The same output with the aid and without it, as production weighs it: a run without it
        // may be used otherwise.
        let with_aid = |aid: i64| {
            let run = run(Fx::ONE);
            let [output, gap] = self.brings(recipe, terms, &run);
            let better = match recipe.aid_kind {
                AidKind::Quality => gap,
                AidKind::None | AidKind::Quantity => 0,
            };
            let margin = output + better - aid;
            (margin > part.mul_int(output)).then_some(Run { margin, ..run })
        };
        let without = || {
            let run = run(part);
            let [output, _] = self.brings(recipe, terms, &run);
            let margin = part.mul_int(output);
            Run { margin, ..run }
        };
        let may_aid = terms.aids == AidUse::Best && !recipe.aids.is_empty();
        let aid = cost(&recipe.aids).filter(|_| may_aid);
        let run = aid.and_then(with_aid).unwrap_or_else(without);
        let margin = cost(&recipe.inputs).map_or(0, |inputs| run.margin - inputs);
        Run { margin, ..run }
    }

    /// What a unit of an input costs there.
    fn bought_at(&self, good: GoodId) -> Option<i64> {
        let (nodes, roads) = (self.services.get(), self.services.get());
        let price = || input_price(nodes, self.world.get(), roads, self.node, good);
        self.guess(good, || price().is_some()).or_else(price)
    }

    /// What a unit of an output brings there.
    fn brings_a_unit(&self, good: GoodId) -> i64 {
        let guess = self.guess(good, || self.sold_at.find(self.node, good).is_some());
        guess.unwrap_or_else(|| self.sold_at.net_price(self.node, good))
    }

    /// The usual price of a good that has no market price yet, if this site counts so.
    fn guess(&self, good: GoodId, has_market: impl Fn() -> bool) -> Option<i64> {
        let (markets, id) = (self.world.get::<MarketStore>(), good.0 as usize);
        let has_price = || markets.good_in_trade[id] != 0 && has_market();
        (self.is_guess && !has_price()).then(|| i64::from(markets.good_usual_price[id]))
    }

    /// What the outputs of a run as written bring, their wage and royalty paid, and what an aid of
    /// quality adds.
    fn brings(&self, recipe: &RecipeDef, terms: Terms, run: &Run) -> [i64; 2] {
        let config = &self.db.config;
        let markets = self.world.get::<MarketStore>();
        // A new facility's run at the recipe as written: its inputs' lowest grade caps the output.
        let cap = recipe.inputs.iter().map(|l| l.good.grade()).min();
        let cap = cap.unwrap_or(QualityGrade::Best);
        let mut output = 0i64;
        let mut gap = 0i64;
        for (line, part) in self.lines_that_sell(recipe, run) {
            let price = self.brings_a_unit(line.good);
            output += part.mul_int(i64::from(line.quantity) * price);
            let usual = markets.good_usual_price[line.good.0 as usize];
            let made = part.mul_int(i64::from(line.quantity) * i64::from(usual));
            output -= config.facility_output_wage.mul_int(made);
            output -= made * terms.royalty_permille / 1000;
            if line.good.grade() < cap {
                let moved = config
                    .facility_aided_grade_up
                    .mul_int(i64::from(line.quantity));
                let higher = GoodId(line.good.0 + 1);
                let more = self.brings_a_unit(higher) - price;
                gap += part.mul_int(moved * more);
            }
        }
        [output, gap]
    }

    /// The units of `good` that sell for each run `run` has the capacity for, in raw Fx: of the part
    /// it makes, at the share it is used.
    pub fn sells(&self, recipe: &RecipeDef, run: &Run, good: GoodId) -> i64 {
        let counts = run.used.share * run.made;
        let lines = self.lines_that_sell(recipe, run);
        units(lines.map(|(line, part)| (line, part * counts)), good)
    }

    /// Whether the markets ask for what `recipe` makes at `scale` and its inputs are at hand.
    pub fn wanted(&self, recipe: &RecipeDef, scale: Fx) -> bool {
        self.is_planned(recipe)
            && self.is_asked_for(recipe, scale)
            && self.inputs_at_hand(recipe, scale)
    }

    /// Whether the market is short of what `recipe` is run for and has room for a maker at `scale`.
    pub fn is_asked_for(&self, recipe: &RecipeDef, scale: Fx) -> bool {
        let mut asked = self.lines_asked(recipe);
        asked.all(|line| self.is_short(line) && self.has_room_for(line, scale))
    }

    /// Whether `recipe` makes a machine for a market where the forecast knows no maker of it.
    pub fn is_first_maker(&self, recipe: &RecipeDef) -> bool {
        let made_by = recipe.index as usize;
        let is_first = |line: &RecipeLine| {
            let market = self.sold_at.find(self.node, line.good);
            let forecast = self.world.get::<DemandForecast>();
            let asked = |(_, cell, _)| forecast.asked_there(self.db, cell, made_by);
            market.is_some_and(|market| asked(market).is_none())
        };
        self.db.machine_made(made_by).is_some() && recipe.outputs.first().is_some_and(is_first)
    }

    /// The outputs `recipe` is founded for: the machine alone where it makes one (era change N3).
    fn lines_asked<'r>(&self, recipe: &'r RecipeDef) -> impl Iterator<Item = &'r RecipeLine> {
        let machine = self.db.machine_output(recipe.index as usize);
        let lines = recipe.outputs.iter().enumerate();
        lines
            .filter(move |&(i, _)| machine.is_none_or(|machine| machine == i))
            .map(|(_, line)| line)
    }

    /// The outputs a run brings coins for, each with the part of it that sells.
    fn lines_that_sell<'r>(
        &'r self,
        recipe: &'r RecipeDef,
        run: &Run,
    ) -> impl Iterator<Item = (&'r RecipeLine, Fx)> + 'r {
        let (used, scale) = (run.used, run.scale * run.made);
        let machine = self.db.machine_output(recipe.index as usize);
        let lines = recipe.outputs.iter().enumerate();
        lines.filter_map(move |(i, line)| {
            let Sells { part, needs_room } = match machine {
                None => return Some((line, Fx::ONE)),
                Some(machine) if machine == i => used.machine,
                Some(_) => used.rest,
            };
            (!needs_room || self.has_room_for(line, scale)).then_some((line, part))
        })
    }

    /// The good `recipe` is founded for.
    pub fn asked_for(&self, recipe: &RecipeDef) -> Option<GoodId> {
        self.lines_asked(recipe).next().map(|line| line.good)
    }

    /// The good `recipe` makes beside a machine, or all it makes where it makes no machine.
    pub fn rest_of(&self, recipe: &RecipeDef) -> Option<GoodId> {
        let makes_rest = self.db.machine_output(recipe.index as usize) != Some(0);
        let first = recipe.outputs.first().filter(|_| makes_rest);
        first.map(|line| line.good)
    }

    /// The share of its capacity that the forecast plans for a maker of `recipe` by what it is
    /// founded for, at the market of its first output; `None` when it has none.
    pub fn asked_plan(&self, recipe: &RecipeDef) -> Option<Fx> {
        self.planned(recipe, DemandForecast::asked_plan)
    }

    /// `asked_plan` by what `recipe` sells there beside a machine; `None` when that is nothing.
    pub fn rest_plan(&self, recipe: &RecipeDef) -> Option<Fx> {
        self.rest_of(recipe)?;
        self.planned(recipe, DemandForecast::rest_plan)
    }

    fn planned(
        &self,
        recipe: &RecipeDef,
        by: impl Fn(&DemandForecast, &GameDatabase, usize, usize) -> i64,
    ) -> Option<Fx> {
        let Some(line) = recipe.outputs.first() else {
            return Some(Fx::ONE);
        };
        let (_, cell, _) = self.sold_at.find(self.node, line.good)?;
        let plan = by(self.world.get(), self.db, cell, recipe.index as usize);
        Some(Fx::from_raw(plan))
    }

    /// Whether the forecast plans enough of what `recipe` is founded for.
    fn is_planned(&self, recipe: &RecipeDef) -> bool {
        let plan = self.asked_plan(recipe);
        plan.is_some_and(|plan| plan >= self.db.config.investment_min_plan)
    }

    /// Whether the market's own price shows it is short; the road charge is `unit_margin`'s.
    fn is_short(&self, line: &RecipeLine) -> bool {
        let markets = self.world.get::<MarketStore>();
        let usual = markets.good_usual_price[line.good.0 as usize];
        let market = self.sold_at.find(self.node, line.good);
        market.is_some_and(|(_, cell, _)| markets.price[cell] >= usual)
    }

    /// Whether the market of an output holds no more of it than some weeks of a maker at `scale`.
    fn has_room_for(&self, line: &RecipeLine, scale: Fx) -> bool {
        let markets = self.world.get::<MarketStore>();
        let Some((at, cell, _)) = self.sold_at.find(self.node, line.good) else {
            return false;
        };
        let enough = scale.mul_int(i64::from(line.quantity)) * STOCK_WEEKS_ENOUGH;
        let stock = i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell));
        let weeks = kept_weeks(self.services, at as i32, line.good.0, self.turn);
        let weekly = i64::from(markets.weekly_demand[cell]);
        free_stock(stock, weekly, weeks) <= enough
    }

    /// Whether the nearest markets hold some weeks of every input `recipe` cannot run without.
    fn inputs_at_hand(&self, recipe: &RecipeDef, scale: Fx) -> bool {
        let markets = self.world.get::<MarketStore>();
        let nodes = self.services.get::<NodeTable>();
        recipe.inputs.iter().all(|line| {
            let nearest = find_nearest_market(nodes, markets, self.node, line.good.0);
            let on_sale = nearest.map_or(0, |(_, cell)| {
                i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell))
            });
            on_sale >= enough_of(recipe, line, scale)
        })
    }
}

/// The units of `good` in any grade that a run of `recipe` makes at the part `made`, in raw Fx.
pub fn makes(recipe: &RecipeDef, made: Fx, good: GoodId) -> i64 {
    units(recipe.outputs.iter().map(|line| (line, made)), good)
}

/// The units of `good` in any grade in `lines`, each with the part of it that counts, in raw Fx.
fn units<'r>(lines: impl Iterator<Item = (&'r RecipeLine, Fx)>, good: GoodId) -> i64 {
    let alike = lines.filter(|(line, _)| line.good.base_index() == good.base_index());
    alike
        .map(|(line, part)| i64::from(line.quantity) * part.raw())
        .sum()
}

/// The units of input `line` that count as at hand for runs of `recipe` at `scale`: some weeks of
/// it, but one of a farm's seed, as its harvest feeds it after that.
pub(crate) fn enough_of(recipe: &RecipeDef, line: &RecipeLine, scale: Fx) -> i64 {
    let weeks = if is_seed(recipe, line) {
        1
    } else {
        INPUT_WEEKS_AT_HAND
    };
    scale.mul_int(i64::from(line.quantity)) * weeks
}

#[cfg(test)]
mod tests;
