//! The build-time demand solver of the living start (spec 5.1, 7.6): how much of each good a region
//! wants in a week at the anchor price, and which facilities, in which regions, make it. A pure
//! function of the data, the map, the households and the world seed; nothing here touches the
//! world, and integers only.
//!
//! Choices the spec leaves open (spec 8):
//! - A *region* is a city with the villages below it. Goods are summed over grades: a recipe line
//!   names one grade, but the households split a base good over four, so demand, need and output
//!   are all counted on the base good (a base-good index, `GoodId::base_index`).
//! - Household demand is `demand_forecast::at_anchor` over each node's market cells, with the
//!   necessity weight scaled by the era's population multiplier and the luxury weight by its
//!   population and income multipliers (spec 7.7).
//! - Vehicles are bought by merchant groups, not households: `vehicles.rs` adds their replacement
//!   demand per continent (groups x wear rate), at least one a week, so every vehicle good has a
//!   maker on every continent.
//! - Industry demand is solved from finished goods back to raws by repeated passes (the tool
//!   chains loop: mines need hand tools, toolsmiths need iron): each pass routes every region's
//!   demand for a good to the facilities that make it, turns their runs into input and aid demand
//!   in their regions, and starts again, until the demand stops changing. A facility's own seed
//!   (an aid of the good it makes) is no demand. Aids are taken as always bought.
//! - A region's demand is made in the region when some node there allows the facility; otherwise
//!   by the nearest region of the continent that can (the lowest common ancestor decides, then the
//!   map order). Where several types make a good, the demand is split evenly. An exclusive
//!   specialty is sized by the continent's whole demand and spread over the regions with its tag.
//! - A facility's runs are the demand divided by its level-1 weekly output, times the region's
//!   balance factor, applied to the count only (the inputs a facility asks for come from the
//!   unscaled need, so the factor does not compound up the chain; the one exception is a primary
//!   producer's aids, which follow the size it is placed at, so the tools it needs are made). The factor is 1000 permille, plus `AFFINITY_RAISE_PERMILLE` where the
//!   region's terrain favours one of the facility's goods (surplus, export regions), plus a seeded
//!   spread within `start.balance_spread_permille` either way.
//! - Counts round half up, except hand-tools makers round up to protect small tool chains. If a
//!   demanded good rounds to no maker on a continent, its first eligible maker gets one at level 1.
//!   Land-bound primary producers stay at level 1. When a tier's facilities in a region
//!   outnumber the slots of its nodes (`producers.*`), the type with the most facilities rises a
//!   level at a time up to the era's cap; the slots are a soft cap that never goes below one
//!   facility per type, and what still does not fit is placed beyond them (spec 7.6).
use crate::agents::demand_forecast::at_anchor;
use crate::agents::investment::output_scale;
use crate::clock::SimClock;
use crate::economy::pricing::demand::DemandParams;
use crate::economy::{CurrencyState, HouseholdState, MarketStore};
use crate::world::{NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, IndustryTier, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{RecipeLine, SpecialtyKind};
use std::collections::BTreeMap;

/// What terrain that favours a good adds to the balance factor of the facilities making it.
pub const AFFINITY_RAISE_PERMILLE: i32 = 500;
/// The most passes the industry demand gets to settle (the chains are about seven deep).
const PASSES: usize = 24;
const TIERS: usize = 3;
/// A run, in thousandths of a level-1 facility at full output.
const RUN: i64 = 1000;

/// A city and the villages below it: the unit demand is sized in (economy-flow 12.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub city: i32,
    /// The city first, then its villages, in node order.
    pub nodes: Vec<i32>,
}

/// Every city with its descendant villages, in node order; nodes above city level belong to no
/// region.
pub fn regions(nodes: &NodeTable) -> Vec<Region> {
    let mut out = Vec::new();
    for city in 0..nodes.count() as i32 {
        if nodes.level_of(city) != WorldLevel::City {
            continue;
        }
        let mut below = Vec::new();
        nodes.collect_subtree(city, &mut below);
        out.push(Region { city, nodes: below });
    }
    out
}

/// Facilities of one type placed in one region, all at one level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub region: usize,
    pub facility_def: i32,
    pub count: i32,
    pub level: i32,
}

/// Weekly units per region and base good: what is wanted, and what the placements make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartDemand {
    goods: usize,
    regions: usize,
    weekly: Vec<i64>,
    supply: Vec<i64>,
    settled: bool,
    #[cfg(feature = "testing")]
    industry: Vec<i64>,
    #[cfg(feature = "testing")]
    industry_milli: Vec<i64>,
}

impl StartDemand {
    /// The industry demand of the last pass's runs by `region * goods + good`, rounded, and in
    /// thousandths of a unit before rounding.
    #[cfg(feature = "testing")]
    pub fn industry(&self) -> &[i64] {
        &self.industry
    }

    #[cfg(feature = "testing")]
    pub fn industry_milli(&self) -> &[i64] {
        &self.industry_milli
    }

    /// Whether the industry demand stopped changing within `PASSES` passes.
    pub fn settled(&self) -> bool {
        self.settled
    }

    fn cell(&self, region: usize, good: i32) -> Option<usize> {
        let good = usize::try_from(good).ok()?;
        (region < self.regions && good < self.goods).then(|| region * self.goods + good)
    }

    /// Weekly units of a base good the region's households and the facilities placed for it want
    /// at the anchor price.
    pub fn weekly(&self, region: usize, good: i32) -> i64 {
        self.cell(region, good).map_or(0, |c| self.weekly[c])
    }

    /// Weekly units of a base good the placements in the region make at level-1 efficiency 1
    /// (the base for the start stock, spec 5.2).
    pub fn supply(&self, region: usize, good: i32) -> i64 {
        self.cell(region, good).map_or(0, |c| self.supply[c])
    }

    pub fn region_count(&self) -> usize {
        self.regions
    }
}

/// A region's balance factor for a facility type, in permille: 1000, plus `raise`, plus a seeded
/// draw within `spread` either way.
pub fn balance_permille(seed: u64, region: usize, def: i32, raise: i32, spread: i32) -> i32 {
    let draw = if spread > 0 {
        let stream = det_hash::of("start.balance");
        let mut rng = DetRandom::for_key(seed, 0, stream, region as i32, def as u32);
        rng.next_int_range(-spread, spread + 1)
    } else {
        0
    };
    1000 + raise + draw
}

/// A facility type reduced to base goods.
struct DefInfo {
    index: i32,
    tier: usize,
    exclusive: bool,
    round_up: bool,
    /// Weekly output per base good at level 1.
    outs: Vec<(usize, i64)>,
    /// Weekly input and aid need per base good at level 1.
    ins: Vec<(usize, i64)>,
}

fn merged(lines: &[RecipeLine], skip: &[(usize, i64)]) -> Vec<(usize, i64)> {
    let mut by_good = BTreeMap::new();
    for line in lines {
        let good = line.good.base_index() as usize;
        if !skip.iter().any(|&(g, _)| g == good) {
            *by_good.entry(good).or_insert(0i64) += i64::from(line.quantity);
        }
    }
    by_good.into_iter().collect()
}

fn def_infos(db: &GameDatabase) -> Vec<DefInfo> {
    let mut out = Vec::new();
    let tools = db
        .try_get_good("hand_tools", QualityGrade::Mid)
        .map(|g| g.base_index() as usize);
    for def in &db.facilities {
        let recipe = &db.recipes[def.recipe];
        if recipe.outputs.is_empty() {
            continue;
        }
        let outs = merged(&recipe.outputs, &[]);
        let mut ins = merged(&recipe.inputs, &outs);
        for (good, qty) in merged(&recipe.aids, &outs) {
            match ins.iter_mut().find(|(g, _)| *g == good) {
                Some(line) => line.1 += qty,
                None => ins.push((good, qty)),
            }
        }
        out.push(DefInfo {
            index: def.index,
            tier: def.tier as usize,
            exclusive: def.terrain_mask & db.exclusive_tag_mask() != 0,
            round_up: tools.is_some_and(|g| outs.iter().any(|&(good, _)| good == g)),
            outs,
            ins,
        });
    }
    out
}

/// How near two cities are: the level of their lowest common ancestor, deeper is nearer; `-1`
/// when they share none.
fn closeness(nodes: &NodeTable, a: i32, b: i32) -> i32 {
    if a == b {
        return i32::MAX;
    }
    let mut up = nodes.parent[b as usize];
    while up >= 0 {
        if nodes.is_ancestor_or_self(up, a) {
            return i32::from(nodes.level[up as usize]);
        }
        up = nodes.parent[up as usize];
    }
    -1
}

/// Everything the passes read.
struct Model<'a> {
    db: &'a GameDatabase,
    defs: Vec<DefInfo>,
    regions: usize,
    goods: usize,
    continents: usize,
    /// Regions of each continent, in order.
    in_continent: Vec<Vec<usize>>,
    /// Per region: the regions of its continent, nearest first (itself first).
    near: Vec<Vec<usize>>,
    /// `[def * regions + region]`: some node of the region lets the type stand.
    eligible: Vec<bool>,
    /// `[def * continents + continent]`: the type can stand somewhere there.
    can_stand: Vec<bool>,
    /// `[def * regions + region]`: balance factor in permille.
    balance: Vec<i64>,
    /// Per base good: the `(def, output)` pairs making it.
    makers: Vec<Vec<(usize, usize)>>,
    /// First output slot of each def.
    slot_start: Vec<usize>,
    households: Vec<i64>,
}

struct Pass {
    total: Vec<i64>,
    served: Vec<i64>,
}

impl Model<'_> {
    fn slot(&self, def: usize, output: usize) -> usize {
        self.slot_start[def] + output
    }

    fn eligible_at(&self, def: usize, region: usize) -> bool {
        self.eligible[def * self.regions + region]
    }

    /// The region that makes what `region` wants of a type: itself, or the nearest that can.
    fn nearest(&self, def: usize, region: usize) -> usize {
        self.near[region]
            .iter()
            .copied()
            .find(|&t| self.eligible_at(def, t))
            .unwrap_or(region)
    }

    /// Splits `amount` over `n` makers; the first takes the remainder.
    fn share(amount: i64, k: usize, n: i64) -> i64 {
        amount / n + if k == 0 { amount % n } else { 0 }
    }

    fn route_exclusive(
        &self,
        pass: &mut Pass,
        maker: (usize, usize),
        c: usize,
        g: usize,
        part: (usize, i64),
    ) {
        let (def, output) = maker;
        let sum: i64 = self.in_continent[c]
            .iter()
            .map(|&r| pass.total[r * self.goods + g])
            .sum();
        let at: Vec<usize> = self.in_continent[c]
            .iter()
            .copied()
            .filter(|&r| self.eligible_at(def, r))
            .collect();
        let mine = Self::share(sum, part.0, part.1);
        let slot = self.slot(def, output) * self.regions;
        let n = at.len() as i64;
        for (k, &r) in at.iter().enumerate() {
            pass.served[slot + r] += Self::share(mine, k, n);
        }
    }

    fn route_open(
        &self,
        pass: &mut Pass,
        maker: (usize, usize),
        c: usize,
        g: usize,
        part: (usize, i64),
    ) {
        let (def, output) = maker;
        let slot = self.slot(def, output) * self.regions;
        for &r in &self.in_continent[c] {
            let wanted = pass.total[r * self.goods + g];
            if wanted > 0 {
                let to = self.nearest(def, r);
                pass.served[slot + to] += Self::share(wanted, part.0, part.1);
            }
        }
    }

    fn route_good(&self, pass: &mut Pass, g: usize) {
        for c in 0..self.continents {
            let active: Vec<(usize, usize)> = self.makers[g]
                .iter()
                .copied()
                .filter(|&(d, _)| self.can_stand[d * self.continents + c])
                .collect();
            let n = active.len() as i64;
            for (k, &maker) in active.iter().enumerate() {
                self.route_maker(pass, maker, (c, g), (k, n));
            }
        }
    }

    fn route_maker(
        &self,
        pass: &mut Pass,
        maker: (usize, usize),
        at: (usize, usize),
        part: (usize, i64),
    ) {
        if self.defs[maker.0].exclusive {
            self.route_exclusive(pass, maker, at.0, at.1, part);
        } else {
            self.route_open(pass, maker, at.0, at.1, part);
        }
    }

    /// Demand per `[region * goods + good]` routed to the makers: units a week per output slot
    /// and region.
    fn route(&self, total: Vec<i64>) -> Pass {
        let slots = self.slot_start.last().copied().unwrap_or(0)
            + self.defs.last().map_or(0, |d| d.outs.len());
        let mut pass = Pass {
            total,
            served: vec![0; slots * self.regions],
        };
        for g in 0..self.goods {
            self.route_good(&mut pass, g);
        }
        pass
    }

    /// Runs (thousandths of a level-1 facility) per `[def * regions + region]`.
    fn runs(&self, pass: &Pass) -> Vec<i64> {
        let mut runs = vec![0; self.defs.len() * self.regions];
        for d in 0..self.defs.len() {
            for r in 0..self.regions {
                let need = self.need_of(pass, d, r);
                runs[d * self.regions + r] = need;
            }
        }
        runs
    }

    /// The runs a region's demand for a type's outputs asks of it: the most any output asks.
    fn need_of(&self, pass: &Pass, d: usize, r: usize) -> i64 {
        let outs = self.defs[d].outs.iter().enumerate();
        outs.map(|(o, &(_, qty))| {
            pass.served[self.slot(d, o) * self.regions + r] * RUN / qty.max(1)
        })
        .max()
        .unwrap_or(0)
    }

    /// The input and aid demand the runs put on their regions, rounded once per continent and
    /// good (`largest_remainder`), so small demands spread over many regions are not lost.
    fn industry(&self, runs: &[i64]) -> Vec<i64> {
        let milli = self.industry_milli(runs);
        let mut ind = vec![0; self.regions * self.goods];
        for regions in &self.in_continent {
            for g in 0..self.goods {
                self.round_continent(&milli, &mut ind, regions, g);
            }
        }
        ind
    }

    fn round_continent(&self, milli: &[i64], ind: &mut [i64], regions: &[usize], g: usize) {
        let values: Vec<i64> = regions.iter().map(|&r| milli[r * self.goods + g]).collect();
        for (&r, units) in regions.iter().zip(largest_remainder(&values)) {
            ind[r * self.goods + g] = units;
        }
    }

    /// The same demand in thousandths of a unit, before rounding.
    fn industry_milli(&self, runs: &[i64]) -> Vec<i64> {
        let mut milli = vec![0; self.regions * self.goods];
        for (d, def) in self.defs.iter().enumerate() {
            for r in 0..self.regions {
                let run = self.input_run(d, r, runs[d * self.regions + r]);
                add_inputs(
                    &mut milli[r * self.goods..(r + 1) * self.goods],
                    &def.ins,
                    run,
                );
            }
        }
        milli
    }

    /// The runs a type's inputs and aids are asked for at. Land-bound primary producers have only
    /// aids (tools, seed) and nothing below them feeds back up the chain, so their aid demand
    /// follows the size they are placed at; every other type asks from the unscaled need.
    fn input_run(&self, d: usize, r: usize, need: i64) -> i64 {
        if self.defs[d].tier == IndustryTier::Primary as usize {
            need * self.balance[d * self.regions + r] / 1000
        } else {
            need
        }
    }

    fn total_with(&self, industry: &[i64]) -> Vec<i64> {
        self.households
            .iter()
            .zip(industry)
            .map(|(h, i)| h + i)
            .collect()
    }

    /// Passes until the industry demand stops changing: the last pass and its runs.
    fn settle(&self) -> (Pass, Vec<i64>, bool) {
        let mut ind = vec![0; self.regions * self.goods];
        let mut settled = false;
        for _ in 0..PASSES {
            let pass = self.route(self.total_with(&ind));
            let next = self.industry(&self.runs(&pass));
            if next == ind {
                settled = true;
                break;
            }
            ind = next;
        }
        let pass = self.route(self.total_with(&ind));
        let runs = self.runs(&pass);
        (pass, runs, settled)
    }

    /// The runs a region's facilities are sized to: the need times the balance factor. Only the
    /// count carries the factor; the inputs a region's facilities ask for come from the need.
    fn balanced(&self, runs: Vec<i64>) -> Vec<i64> {
        runs.iter()
            .zip(&self.balance)
            .map(|(&run, &factor)| run * factor / 1000)
            .collect()
    }
}

fn households(
    db: &GameDatabase,
    nodes: &NodeTable,
    world: &WorldState,
    regions: &[Region],
    era: u8,
) -> Vec<i64> {
    let seed = world.get::<SimClock>().seed;
    let config = &db.config;
    let scale = db.era_scale(era);
    let (pop_pm, income_pm) = (
        i64::from(scale.population_permille),
        i64::from(scale.income_permille),
    );
    let goods = db.good_count() / QualityGrade::COUNT;
    let params = DemandParams::from_config(config);
    let markets = world.get::<MarketStore>();
    let people = world.get::<HouseholdState>();
    let currency = world.get::<CurrencyState>();
    let mut out = vec![0; regions.len() * goods];
    for (r, region) in regions.iter().enumerate() {
        for &n in &region.nodes {
            let node = n as usize;
            let level = usize::from(nodes.level[node]);
            let index = currency.price_index[nodes.continent[node] as usize].raw();
            let necessity = people.necessity_weight(node, level, config).raw() * pop_pm / 1000;
            let luxury =
                people.luxury_weight(node, level, config).raw() * pop_pm * income_pm / 1_000_000;
            let start = markets.market_cell_start[node] as usize;
            for c in start..start + markets.market_cell_count[node] as usize {
                let good = &db.goods[markets.cell_good[c] as usize];
                let units = at_anchor(&params, config, level, good, index, necessity, luxury);
                out[r * goods + good.id.base_index() as usize] += units;
            }
        }
    }
    super::vehicles::add_demand(db, nodes, regions, seed, goods, &mut out);
    out
}

/// Per base good, the terrain bits whose tags favour it.
fn affinity_masks(db: &GameDatabase, goods: usize) -> Vec<u64> {
    let mut masks = vec![0u64; goods];
    for rule in db
        .specialties()
        .filter(|r| r.kind == SpecialtyKind::Affinity)
    {
        let bit = db.tag_bit(&rule.tag).unwrap_or(0);
        for &g in &rule.base_goods {
            masks[g as usize] |= bit;
        }
    }
    masks
}

impl<'a> Model<'a> {
    fn new(
        db: &'a GameDatabase,
        nodes: &NodeTable,
        world: &WorldState,
        regions: &[Region],
        era: u8,
    ) -> Self {
        let defs = def_infos(db);
        let goods = db.good_count() / QualityGrade::COUNT;
        let continents = nodes.continent_count() as usize;
        let mut model = Self {
            db,
            regions: regions.len(),
            goods,
            continents,
            in_continent: vec![Vec::new(); continents],
            near: Vec::new(),
            eligible: vec![false; defs.len() * regions.len()],
            can_stand: vec![false; defs.len() * continents],
            balance: vec![1000; defs.len() * regions.len()],
            makers: vec![Vec::new(); goods],
            slot_start: Vec::new(),
            households: households(db, nodes, world, regions, era),
            defs,
        };
        model.index_regions(nodes, regions);
        model.index_defs(nodes, regions);
        model.set_balance(nodes, regions, world.get::<SimClock>().seed);
        model
    }

    fn index_regions(&mut self, nodes: &NodeTable, regions: &[Region]) {
        let continent = |r: usize| nodes.continent[regions[r].city as usize] as usize;
        for r in 0..regions.len() {
            self.in_continent[continent(r)].push(r);
        }
        for r in 0..regions.len() {
            let mut order = self.in_continent[continent(r)].clone();
            order.sort_by_key(|&t| {
                let near = closeness(nodes, regions[r].city, regions[t].city);
                (std::cmp::Reverse(near), t)
            });
            self.near.push(order);
        }
    }

    fn index_defs(&mut self, nodes: &NodeTable, regions: &[Region]) {
        let mut slots = 0;
        for d in 0..self.defs.len() {
            self.slot_start.push(slots);
            slots += self.defs[d].outs.len();
            for (o, &(good, _)) in self.defs[d].outs.iter().enumerate() {
                self.makers[good].push((d, o));
            }
            self.mark_eligible(d, nodes, regions);
        }
    }

    fn mark_eligible(&mut self, d: usize, nodes: &NodeTable, regions: &[Region]) {
        let def = &self.db.facilities[self.defs[d].index as usize];
        for (r, region) in regions.iter().enumerate() {
            if !super::spawn::sites(def, nodes, region).is_empty() {
                self.eligible[d * regions.len() + r] = true;
                let c = nodes.continent[region.city as usize] as usize;
                self.can_stand[d * self.continents + c] = true;
            }
        }
    }

    fn set_balance(&mut self, nodes: &NodeTable, regions: &[Region], seed: u64) {
        let favoured = affinity_masks(self.db, self.goods);
        let spread = self.db.config.start_balance_spread_permille;
        for (r, region) in regions.iter().enumerate() {
            let tags = region
                .nodes
                .iter()
                .fold(0, |mask, &n| mask | nodes.tag_mask[n as usize]);
            for (d, def) in self.defs.iter().enumerate() {
                let raise = raise_for(def, &favoured, tags);
                self.balance[d * regions.len() + r] =
                    i64::from(balance_permille(seed, r, def.index, raise, spread));
            }
        }
    }
}

/// What terrain favouring one of a type's goods adds to its balance factor.
fn raise_for(def: &DefInfo, favoured: &[u64], tags: u64) -> i32 {
    if def.outs.iter().any(|&(g, _)| favoured[g] & tags != 0) {
        AFFINITY_RAISE_PERMILLE
    } else {
        0
    }
}

/// Facilities of a type that `runs` thousandths of a level-1 facility need at `level`: rounded
/// half up (up for tools), and one when at least half a level-1 facility is needed.
fn count_at(runs: i64, level: i32, db: &GameDatabase, round_up: bool) -> i64 {
    let scale = output_scale(level, &db.config).raw();
    let den = RUN * scale;
    if round_up {
        return (runs * Fx::ONE_RAW + den - 1) / den;
    }
    let count = (2 * runs * Fx::ONE_RAW + den) / (2 * den);
    if count == 0 && runs >= RUN / 2 {
        1
    } else {
        count
    }
}

impl Model<'_> {
    /// Preserve tiny chains: one maker per demanded good and continent, only where it can stand.
    fn keep_makers(&self, out: &mut Vec<Placement>, pass: &Pass) {
        for c in 0..self.continents {
            for g in 0..self.goods {
                self.keep_maker(out, pass, c, g);
            }
        }
    }

    fn keep_maker(&self, out: &mut Vec<Placement>, pass: &Pass, c: usize, g: usize) {
        let regions = &self.in_continent[c];
        if !regions.iter().any(|&r| pass.total[r * self.goods + g] > 0) {
            return;
        }
        if out.iter().any(|p| {
            regions.contains(&p.region)
                && self.makers[g]
                    .iter()
                    .any(|&(d, _)| self.defs[d].index == p.facility_def)
        }) {
            return;
        }
        let site = self.makers[g].iter().find_map(|&(d, _)| {
            regions
                .iter()
                .copied()
                .find(|&r| self.eligible_at(d, r))
                .map(|r| (d, r))
        });
        if let Some((d, region)) = site {
            out.push(Placement {
                region,
                facility_def: self.defs[d].index,
                count: 1,
                level: 1,
            });
        }
    }

    /// Slots the nodes of a region have for a tier (`producers.<level>.<tier>`).
    fn slots(&self, nodes: &NodeTable, region: &Region, tier: usize) -> i64 {
        region
            .nodes
            .iter()
            .filter(|&&n| {
                let level = if tier == IndustryTier::Primary as usize {
                    WorldLevel::Village
                } else {
                    WorldLevel::City
                };
                nodes.level_of(n) == level
            })
            .map(|&n| {
                i64::from(self.db.config.producers_per_node[nodes.level[n as usize] as usize][tier])
            })
            .sum()
    }

    /// The level of each facility type a region has of one tier. Land-bound primary producers
    /// stay at 1. Otherwise, while the tier's facilities outnumber its slots, the type with the
    /// most facilities rises a level (up to the era's cap), so the count drops; a slot is a soft
    /// cap that never goes below one facility per type, and what is still over it stays.
    fn levels_for(
        &self,
        slots: i64,
        cap: i32,
        tier: usize,
        runs: &[i64],
        defs: &[usize],
    ) -> Vec<i32> {
        let mut levels = vec![1; runs.len()];
        if tier == IndustryTier::Primary as usize {
            return levels;
        }
        let room = slots.max(runs.len() as i64);
        loop {
            let counts: Vec<i64> = runs
                .iter()
                .zip(&levels)
                .enumerate()
                .map(|(i, (&n, &l))| count_at(n, l, self.db, self.defs[defs[i]].round_up))
                .collect();
            if counts.iter().sum::<i64>() <= room {
                return levels;
            }
            let pick = (0..runs.len())
                .filter(|&i| counts[i] > 1 && levels[i] < cap)
                .max_by_key(|&i| (counts[i], std::cmp::Reverse(i)));
            match pick {
                Some(i) => levels[i] += 1,
                None => return levels,
            }
        }
    }

    fn place(
        &self,
        nodes: &NodeTable,
        regions: &[Region],
        runs: &[i64],
        cap: i32,
    ) -> Vec<Placement> {
        let mut out = Vec::new();
        for (r, region) in regions.iter().enumerate() {
            for tier in 0..TIERS {
                self.place_tier(
                    &mut out,
                    (r, tier),
                    (self.slots(nodes, region, tier), cap),
                    runs,
                );
            }
        }
        out
    }

    /// One region's facilities of one tier, all at the level the tier's slots call for.
    fn place_tier(
        &self,
        out: &mut Vec<Placement>,
        at: (usize, usize),
        slots_cap: (i64, i32),
        runs: &[i64],
    ) {
        let (r, tier) = at;
        let defs: Vec<usize> = (0..self.defs.len())
            .filter(|&d| self.defs[d].tier == tier && runs[d * self.regions + r] > 0)
            .collect();
        let wanted: Vec<i64> = defs.iter().map(|&d| runs[d * self.regions + r]).collect();
        let levels = self.levels_for(slots_cap.0, slots_cap.1, tier, &wanted, &defs);
        for ((&d, &n), &level) in defs.iter().zip(&wanted).zip(&levels) {
            let count = count_at(n, level, self.db, self.defs[d].round_up) as i32;
            let facility_def = self.defs[d].index;
            out.extend((count > 0).then_some(Placement {
                region: r,
                facility_def,
                count,
                level,
            }));
        }
    }

    /// Weekly units the placements make, per `[region * goods + good]`.
    fn supply(&self, placements: &[Placement]) -> Vec<i64> {
        let mut supply = vec![0; self.regions * self.goods];
        let config = &self.db.config;
        for p in placements {
            let def = self.defs.iter().find(|d| d.index == p.facility_def);
            let scale = output_scale(p.level, config).raw();
            for &(good, qty) in def.map_or(&[][..], |d| &d.outs) {
                supply[p.region * self.goods + good] +=
                    i64::from(p.count) * scale * qty / Fx::ONE_RAW;
            }
        }
        supply
    }
}

/// Sizes the start: the weekly demand of every region, and the facilities that serve it (spec
/// 5.1). `era` picks the row of the era scale table (spec 5.5). The seed comes from the world's
/// clock; `nodes` is the node table the world was built with.
pub fn solve(
    db: &GameDatabase,
    nodes: &NodeTable,
    world: &WorldState,
    era: u8,
) -> (StartDemand, Vec<Placement>) {
    let regions = regions(nodes);
    let model = Model::new(db, nodes, world, &regions, era);
    let (pass, runs, settled) = model.settle();
    #[cfg(feature = "testing")]
    let (industry, industry_milli) = (model.industry(&runs), model.industry_milli(&runs));
    let runs = model.balanced(runs);
    let cap = db.era_scale(era).facility_level_cap;
    let mut placements = model.place(nodes, &regions, &runs, cap);
    model.keep_makers(&mut placements, &pass);
    let supply = model.supply(&placements);
    let demand = StartDemand {
        goods: model.goods,
        regions: regions.len(),
        weekly: pass.total,
        supply,
        settled,
        #[cfg(feature = "testing")]
        industry,
        #[cfg(feature = "testing")]
        industry_milli,
    };
    (demand, placements)
}

/// Adds a run's input and aid lines to a region's demand, in thousandths of a unit.
fn add_inputs(region: &mut [i64], ins: &[(usize, i64)], run: i64) {
    for &(good, qty) in ins {
        region[good] += run * qty;
    }
}

/// Splits one good's demand over a continent's regions, in thousandths of a unit, into whole
/// units: each region keeps its floor, and the units the rounded total still owes go one each to
/// the largest remainders, ties to the lower index.
fn largest_remainder(milli: &[i64]) -> Vec<i64> {
    let mut units: Vec<i64> = milli.iter().map(|v| v / RUN).collect();
    let owed = (milli.iter().sum::<i64>() + RUN / 2) / RUN - units.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..milli.len()).collect();
    order.sort_by_key(|&i| (-(milli[i] % RUN), i));
    for &i in order.iter().take(usize::try_from(owed).unwrap_or(0)) {
        units[i] += 1;
    }
    units
}

#[cfg(test)]
mod tests {
    use super::largest_remainder;

    #[test]
    fn largest_remainder_rounds_the_total_once() {
        assert_eq!(largest_remainder(&[400, 400, 400]), [1, 0, 0]);
        assert_eq!(largest_remainder(&[1500, 500]), [2, 0]);
        assert_eq!(largest_remainder(&[999, 1]), [1, 0]);
        assert_eq!(largest_remainder(&[0, 0]), [0, 0]);
        assert_eq!(largest_remainder(&[2000, 3000]), [2, 3]);
    }
}
