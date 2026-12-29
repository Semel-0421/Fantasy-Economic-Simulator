//! What goods usually cost (era change P1 to P6): the base price times a cost figure that follows
//! the cost of the methods in use. How much is wanted at a price still goes by the base price.
use super::mining_rights::METAL_KEYS;
use super::MarketStore;
use crate::agents::eras::TradeState;
use crate::agents::investment::output_scale;
use crate::agents::FacilityTable;
use crate::world::WorldState;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::config::EraRules;
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, GoodDef, Method, RecipeLine};
use fes_data::money::LEAST_GOOD_PRICE;
use std::collections::BTreeMap;

/// The figure of a good that costs its base price; the whole of a share.
const WHOLE: i64 = 1000;
/// Rounds in which the figures of a start settle: a chain of goods is far shorter.
const START_ROUNDS: usize = 64;

/// The usual price of a good with this base price and cost figure.
pub fn usual_price(base: i32, figure: i32) -> i32 {
    let price = i64::from(base) * i64::from(figure) / WHOLE;
    price.clamp(LEAST_GOOD_PRICE, i64::from(i32::MAX)) as i32
}

/// What a method costs, in permille of what it makes at base prices: its inputs and aids at their
/// `usual` prices and what a run of the type's first recipe leaves above its own at base prices.
pub fn method_figure(db: &GameDatabase, usual: &[i32], def: &FacilityDef, method: Method) -> i64 {
    let base = |good: GoodId| db.good(good).base_price;
    let first = &db.recipes[def.methods[0].recipe];
    let margin =
        worth(&first.outputs, base) - worth(&first.inputs, base) - worth(&first.aids, base);
    let recipe = &db.recipes[method.recipe];
    let now = |good: GoodId| usual[good.0 as usize];
    let cost = worth(&recipe.inputs, now) + worth(&recipe.aids, now) + margin;
    cost * WHOLE / worth(&recipe.outputs, base).max(1)
}

fn worth(lines: &[RecipeLine], price: impl Fn(GoodId) -> i32) -> i64 {
    let each = |line: &RecipeLine| i64::from(line.quantity) * i64::from(price(line.good));
    lines.iter().map(each).sum()
}

/// Moves every figure a step toward what its makers cost at the usual prices of the year before.
pub fn close_year(world: &mut WorldState, db: &GameDatabase) {
    let facilities = world.get::<FacilityTable>();
    let mut costs = Costs::new(db, &world.get::<MarketStore>().good_usual_price);
    for f in (0..facilities.count()).filter(|&f| facilities.level[f] > 0) {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let scale = output_scale(facilities.level[f], &db.config);
        costs.add(def, def.method(facilities.method[f]), scale);
    }
    let figures = costs.figures(&world.get::<TradeState>().figure, &db.config.eras);
    let trade = world.get_mut::<TradeState>();
    trade.figure = figures;
    let trade = trade.clone();
    world.get_mut::<MarketStore>().apply_eras(&trade);
}

/// The figures of a world in which every type works by the newest method of the era it starts in.
pub fn at_start(db: &GameDatabase) -> Vec<i32> {
    let at_once = EraRules {
        figure_step_permille: WHOLE,
        ..db.config.eras
    };
    let mut figures = vec![WHOLE as i32; db.goods.len() / QualityGrade::COUNT];
    for _ in 0..START_ROUNDS {
        let price = |(good, def): (usize, &GoodDef)| {
            usual_price(def.base_price, figures[good / QualityGrade::COUNT])
        };
        let usual: Vec<i32> = db.goods.iter().enumerate().map(price).collect();
        let mut costs = Costs::new(db, &usual);
        for def in db.start_types() {
            costs.add(def, def.method(db.era()), Fx::ONE);
        }
        let next = costs.figures(&figures, &at_once);
        if next == figures {
            break;
        }
        figures = next;
    }
    figures
}

/// Whether every figure is one a year can leave behind.
pub(crate) fn figures_are_sound(figures: &[i32], db: &GameDatabase) -> bool {
    let floor = db.config.eras.figure_floor_permille;
    let is_sound = |(base, &figure): (usize, &i32)| match is_coin_metal(db, base) {
        true => i64::from(figure) == WHOLE,
        false => i64::from(figure) >= floor,
    };
    figures.iter().enumerate().all(is_sound)
}

/// Whether the base good is a metal of coins: its price follows the coin.
fn is_coin_metal(db: &GameDatabase, base: usize) -> bool {
    let key = &db.goods[base * QualityGrade::COUNT].base_key;
    METAL_KEYS.contains(&key.as_str())
}

/// The figures of the methods in use, summed by the base good made and weighted by how much.
struct Costs<'a> {
    db: &'a GameDatabase,
    usual: &'a [i32],
    /// By type and era of the method.
    known: BTreeMap<(i32, u8), i64>,
    sum: Vec<i128>,
    weight: Vec<i128>,
}

impl<'a> Costs<'a> {
    fn new(db: &'a GameDatabase, usual: &'a [i32]) -> Self {
        let goods = db.goods.len() / QualityGrade::COUNT;
        Self {
            db,
            usual,
            known: BTreeMap::new(),
            sum: vec![0; goods],
            weight: vec![0; goods],
        }
    }

    /// A workshop that makes `scale` times what the recipe of its method says.
    fn add(&mut self, def: &FacilityDef, method: Method, scale: Fx) {
        let of_method = || method_figure(self.db, self.usual, def, method);
        let known = self.known.entry((def.index, method.era));
        let figure = i128::from(*known.or_insert_with(of_method));
        for line in &self.db.recipes[method.recipe].outputs {
            let made = i128::from(scale.raw()) * i128::from(line.quantity);
            let base = line.good.base_index() as usize;
            self.sum[base] += figure * made;
            self.weight[base] += made;
        }
    }

    /// The figures a step after `old`. A good nobody makes keeps its own, and so do the metals of
    /// coins.
    fn figures(&self, old: &[i32], rules: &EraRules) -> Vec<i32> {
        let next = |(base, &old): (usize, &i32)| {
            if self.weight[base] == 0 || is_coin_metal(self.db, base) {
                return old;
            }
            let average = (self.sum[base] / self.weight[base]) as i64;
            let old = i64::from(old);
            let moved = old + (average - old) * rules.figure_step_permille / WHOLE;
            moved.clamp(rules.figure_floor_permille, i64::from(i32::MAX)) as i32
        };
        old.iter().enumerate().map(next).collect()
    }
}
