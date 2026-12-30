//! Every facility's recipe lines resolved to market cells (C# `ProductionSystem.BuildLines`).
//! C# caches them until the facility table changes; the cache key omits `LandLevel`, but in every
//! reachable case they are a pure function of saved state, so they are rebuilt every turn.
use super::seed::SeedSite;
use crate::agents::{DevelopmentState, FacilityTable};
use crate::context::Services;
use crate::economy::mining_rights::METAL_KEYS;
use crate::economy::{MarketFlows, MarketStore};
use crate::type_map::{IntMap, IntSet};
use crate::world::{NodeSpecialties, NodeTable, RoadDistances};
use fes_core::{Fx, GoodId, IndustryTier, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::defs::{AidKind, RecipeDef, RecipeLine};
use std::borrow::Cow;

/// Specialty and aid may upgrade a coin metal, but the owner's research cannot.
pub(crate) fn quality_applies(db: &GameDatabase, good: GoodId) -> bool {
    db.last_era() > 1 && !METAL_KEYS.contains(&db.good(good).base_key.as_str())
}

/// `Lines::is_input` of a required input.
pub const INPUT_LINE: u8 = 1;
/// `Lines::is_input` of a tool or seed line (C# `ProductionJob.AidLine`).
pub const AID_LINE: u8 = 2;
/// `Lines::aid_kind` of a recipe without an aid, with a quantity aid and with a quality aid.
pub const AID_NONE: u8 = 0;
pub const AID_QUANTITY: u8 = 1;
pub const AID_QUALITY: u8 = 2;
/// `ModifierTarget.Supply`.
const SUPPLY: usize = 0;

/// Recipe grade first, then nearest grades; an equal distance prefers the higher grade.
pub fn input_grades(good: i32) -> [i32; QualityGrade::COUNT] {
    let grade = good % QualityGrade::COUNT as i32;
    let base = good - grade;
    let mut grades = [0i32, 1, 2, 3];
    grades.sort_by_key(|&g| ((g - grade).abs(), -g));
    grades.map(|g| base + g)
}

/// Where an input line of `good` at `node` buys, in market order, then grade preference:
/// `(good, cell, haul)` (`Lines::input_cells`).
pub fn input_sources(
    nodes: &NodeTable,
    markets: &MarketStore,
    roads: &RoadDistances,
    node: i32,
    good: GoodId,
) -> Vec<(i32, usize, i32)> {
    let mut sources = Vec::new();
    let own = market_in_reach(nodes, markets, roads, node, node, good.0).map(|(m, ..)| m as i32);
    let mut market = node;
    let grades = input_grades(good.0);
    while market >= 0 {
        let at = market;
        market = nodes.parent[at as usize];
        let Some(road) = roads.cost(node, at) else {
            continue; // out of reach is no market
        };
        // Only the nearest market of the recipe's own grade is free.
        let haul = if Some(at) == own { 0 } else { road };
        let cells = markets.grade_cells(at as usize, good.0 - good.0 % QualityGrade::COUNT as i32);
        sources.extend(grades.into_iter().filter_map(|g| {
            let c = cells[(g % QualityGrade::COUNT as i32) as usize]?;
            Some((g, c, haul))
        }));
    }
    sources
}

/// Where an input line at `node` buys `good` first, and what a unit costs there: at the nearest
/// market in reach of its own grade, free of the road charge, else another grade with it. `None`
/// when no market in reach carries it.
pub(crate) fn first_source(
    nodes: &NodeTable,
    markets: &MarketStore,
    roads: &RoadDistances,
    node: i32,
    good: GoodId,
) -> Option<(usize, i64)> {
    let sources = input_sources(nodes, markets, roads, node, good);
    let own_grade = sources.iter().find(|&&(g, ..)| g == good.0);
    let &(_, cell, haul) = own_grade.or(sources.first())?;
    Some((cell, i64::from(markets.price[cell]) + i64::from(haul)))
}

/// What a unit costs at the `first_source`.
pub(crate) fn input_price(
    nodes: &NodeTable,
    markets: &MarketStore,
    roads: &RoadDistances,
    node: i32,
    good: GoodId,
) -> Option<i64> {
    first_source(nodes, markets, roads, node, good).map(|(_, price)| price)
}

/// Where an output is sold: market, cell and road charge, if any.
type MarketHop = Option<(usize, usize, i32)>;

/// An output's good, cell, supply modifier and haul charge.
pub type OutputMarket = (i32, i32, i32, i32);

/// Lines of every facility, inputs, aids, then outputs: `start[f] .. start[f + 1]`. Cell -1 = no market.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    pub start: Vec<usize>,
    pub cell: Vec<i32>,
    pub good: Vec<i32>,
    pub modifier: Vec<i32>,
    pub quantity: Vec<i32>,
    pub is_input: Vec<u8>,
    /// Raw Fx: specialty and land multiplier (outputs only; one otherwise).
    pub output_mul: Vec<i64>,
    /// The next grade, cell and modifier, or -1. Specialties and quality aids use it in
    /// every world, and other non-metal outputs can use it where research is available.
    pub up_good: Vec<i32>,
    pub up_cell: Vec<i32>,
    pub up_modifier: Vec<i32>,
    /// Outputs only: the road's per-unit charge from the facility's node to the market the output
    /// is sold at (0 when it sells at its own node), paid by the producer (economy-flow 12.3).
    pub haul: Vec<i32>,
    /// `haul` of the one-grade-higher good's market.
    pub up_haul: Vec<i32>,
    /// Input sources in market order, then grade preference: `(good, cell, haul)`.
    pub input_cells: Vec<Vec<(i32, usize, i32)>>,
    /// Output destinations indexed by line, then grade (including downgraded outputs).
    pub output_grades: Vec<[OutputMarket; QualityGrade::COUNT]>,
    /// 1 when the specialty grade-up share applies to the line.
    pub specialty: Vec<u8>,
    /// The recipe's `AID_*`, on every line.
    pub aid_kind: Vec<u8>,
}

/// What an aid is judged by: the unaided share of a quantity recipe's output and the share of a
/// quality recipe's output an aid moves one grade up (aid redesign 5.2).
#[derive(Clone, Copy, Debug)]
pub struct AidTerms {
    pub unaided_output: Fx,
    pub aided_grade_up: Fx,
}

impl AidTerms {
    pub fn of(c: &fes_data::SimulationConfig) -> Self {
        Self {
            unaided_output: c.facility_unaided_output,
            aided_grade_up: c.facility_aided_grade_up,
        }
    }
}

impl Lines {
    pub fn inputs(&self, k: usize) -> impl Iterator<Item = (i32, usize, i32)> + '_ {
        self.input_cells[k].iter().copied()
    }

    /// Where line `k`'s output of `target` lands: no output is of a higher grade than `lowest`,
    /// the lowest grade of the required inputs used (aid redesign 5.2).
    pub fn capped(&self, k: usize, target: OutputMarket, lowest: QualityGrade) -> OutputMarket {
        if GoodId(target.0).grade() <= lowest {
            return target;
        }
        self.output_grades
            .get(k)
            .map_or(target, |grades| grades[lowest as usize])
    }

    /// The lowest grade facility `f`'s required inputs are written in: the cap of a run that
    /// finds every input in its recipe grade.
    pub fn recipe_cap(&self, f: usize) -> QualityGrade {
        (self.start[f]..self.start[f + 1])
            .filter(|&k| self.is_input[k] == INPUT_LINE)
            .map(|k| GoodId(self.good[k]).grade())
            .min()
            .unwrap_or(QualityGrade::Best)
    }

    /// What facility `f`'s aid adds at `output` and the cells' list `price`s: its aided worth less
    /// its unaided worth, both where the output lands under the input-grade cap `lowest`. A
    /// quantity aid restores the unaided cut; a quality aid moves its share one grade up, which
    /// adds nothing when the cap brings it back down. The one rule production, requests and the
    /// opening forecast decide by.
    pub fn aid_gain(
        &self,
        f: usize,
        output: Fx,
        price: &[i32],
        terms: AidTerms,
        lowest: QualityGrade,
    ) -> i64 {
        let worth = |k: usize, good: i32, cell: i32, units: i64| {
            let (_, cell, _, _) = self.capped(k, (good, cell, -1, 0), lowest);
            if cell < 0 {
                return 0;
            }
            units.saturating_mul(i64::from(price[cell as usize]))
        };
        (self.start[f]..self.start[f + 1])
            .filter(|&k| self.is_input[k] == 0 && self.cell[k] >= 0)
            .map(|k| {
                let units = Fx::mul_int_raw(i64::from(self.quantity[k]), output.raw());
                let units = Fx::from_raw(self.output_mul[k]).mul_int(units);
                let normal = |units: i64| worth(k, self.good[k], self.cell[k], units);
                match self.aid_kind[k] {
                    AID_QUANTITY => normal(units - terms.unaided_output.mul_int(units)),
                    AID_QUALITY if self.up_cell[k] >= 0 => {
                        let moved = terms.aided_grade_up.mul_int(units).min(units);
                        worth(k, self.up_good[k], self.up_cell[k], moved)
                            .saturating_sub(normal(moved))
                    }
                    _ => 0,
                }
            })
            .fold(0i64, i64::saturating_add)
    }
}

/// A facility's output cells in recipe order, including -1 for an unavailable market.
pub(crate) fn output_cells(lines: &Lines, f: usize) -> impl Iterator<Item = i32> + '_ {
    cells_where(lines, f, |kind| kind == 0)
}

/// The cells of a facility's inputs, then its aids, as `output_cells`.
pub(crate) fn input_cells(lines: &Lines, f: usize) -> impl Iterator<Item = i32> + '_ {
    cells_where(lines, f, |kind| kind != 0)
}

fn cells_where(lines: &Lines, f: usize, keep: fn(u8) -> bool) -> impl Iterator<Item = i32> + '_ {
    (lines.start[f]..lines.start[f + 1])
        .filter(move |&k| keep(lines.is_input[k]))
        .map(|k| lines.cell[k])
}

/// The nearest market (the node, then its ancestors) trading `good`, at any distance: `(market,
/// cell)`. For its price; what a facility trades at follows `market_in_reach`.
pub fn find_nearest_market(
    nodes: &NodeTable,
    markets: &MarketStore,
    node: i32,
    good: i32,
) -> Option<(usize, usize)> {
    let mut market = node;
    while market >= 0 {
        if let Some(cell) = markets.try_find_cell(market as usize, good) {
            return Some((market as usize, cell));
        }
        market = nodes.parent[market as usize];
    }
    None
}

/// The nearest market that carries `good` among `first` and its ancestors, and what the road
/// charges a unit from `node` to it. A market out of reach is no market.
fn market_in_reach(
    nodes: &NodeTable,
    markets: &MarketStore,
    roads: &RoadDistances,
    node: i32,
    first: i32,
    good: i32,
) -> MarketHop {
    let mut market = first;
    while market >= 0 {
        if let Some(cell) = markets.try_find_cell(market as usize, good) {
            if let Some(cost) = roads.cost(node, market) {
                return Some((market as usize, cell, cost));
            }
        }
        market = nodes.parent[market as usize];
    }
    None
}

/// Where the facilities sell what they make.
pub(crate) struct OutputMarkets<'a> {
    nodes: &'a NodeTable,
    markets: &'a MarketStore,
    roads: &'a RoadDistances,
    used: Cow<'a, GoodsUsed>,
    /// By (node, good): pure within one build, asked again by the line, its grades and its upgrade.
    memo: std::cell::RefCell<IntMap<(i32, i32), MarketHop>>,
}

impl<'a> OutputMarkets<'a> {
    pub(crate) fn of(
        services: &'a Services,
        markets: &'a MarketStore,
        facilities: &FacilityTable,
    ) -> Self {
        let used = GoodsUsed::of(&services.database, facilities);
        Self::new(services.get(), markets, services.get(), Cow::Owned(used))
    }

    pub(crate) fn over(
        services: &'a Services,
        markets: &'a MarketStore,
        used: Cow<'a, GoodsUsed>,
    ) -> Self {
        Self::new(services.get(), markets, services.get(), used)
    }

    fn new(
        nodes: &'a NodeTable,
        markets: &'a MarketStore,
        roads: &'a RoadDistances,
        used: Cow<'a, GoodsUsed>,
    ) -> Self {
        Self {
            nodes,
            markets,
            roads,
            used,
            memo: Default::default(),
        }
    }

    /// Where a facility at `node` sells `good`, and the road charge a unit pays to get there: its
    /// own node when something there uses the good, else the nearest ancestor in reach that carries
    /// it, else its own node as the last resort (economy-flow 12.3).
    pub(crate) fn find(&self, node: i32, good: GoodId) -> MarketHop {
        let key = (node, good.0);
        if let Some(found) = self.memo.borrow().get(&key) {
            return *found;
        }
        let found = self.search(node, good);
        self.memo.borrow_mut().insert(key, found);
        found
    }

    /// What a unit of `good` made at `node` brings its maker: the price where it sells, less the
    /// road charge the maker pays; 0 without a market.
    pub(crate) fn net_price(&self, node: i32, good: GoodId) -> i64 {
        self.find(node, good).map_or(0, |(_, cell, charge)| {
            i64::from(self.markets.price[cell]) - i64::from(charge)
        })
    }

    fn search(&self, node: i32, good: GoodId) -> MarketHop {
        let nearest =
            |first| market_in_reach(self.nodes, self.markets, self.roads, node, first, good.0);
        // A user of the good at the node: households with demand for it there, or a facility's line.
        let household = self.markets.good_base_demand[good.0 as usize] > 0
            && self.markets.try_find_cell(node as usize, good.0).is_some();
        if household || self.used.0.contains(&(node, good.base_index())) {
            return nearest(node);
        }
        nearest(self.nodes.parent[node as usize]).or_else(|| nearest(node))
    }
}

/// Every `(node, base good)` the input and aid lines of the facilities standing there use. A
/// facility's own seed (an aid of the good it makes) is not a buyer on the market.
#[derive(Clone, Debug, Default)]
pub(crate) struct GoodsUsed(IntSet<(i32, i32)>);

impl GoodsUsed {
    pub(crate) fn of(db: &GameDatabase, facilities: &FacilityTable) -> Self {
        let mut used = Self::default();
        used.add(db, facilities, 0..facilities.count());
        used
    }

    /// The uses of the node of facility `f`, whose facilities are `rows`, once `f` runs
    /// `recipe`.
    pub(crate) fn after_change(
        db: &GameDatabase,
        facilities: &FacilityTable,
        rows: &[i32],
        (f, recipe): (usize, &RecipeDef),
    ) -> Self {
        let mut used = Self::default();
        let others = rows.iter().map(|&g| g as usize).filter(|&g| g != f);
        used.add(db, facilities, others);
        used.add_recipe(facilities.node[f], recipe);
        used
    }

    /// Reads one node again, whose facilities are `rows`.
    pub(crate) fn refresh(
        &mut self,
        db: &GameDatabase,
        facilities: &FacilityTable,
        node: i32,
        rows: &[i32],
    ) {
        self.0.retain(|&(at, _)| at != node);
        self.add(db, facilities, rows.iter().map(|&f| f as usize));
    }

    fn add(
        &mut self,
        db: &GameDatabase,
        facilities: &FacilityTable,
        rows: impl Iterator<Item = usize>,
    ) {
        // A closed facility buys nothing.
        for f in rows.filter(|&f| facilities.level[f] > 0) {
            self.add_recipe(facilities.node[f], facilities.recipe_of(db, f));
        }
    }

    fn add_recipe(&mut self, node: i32, recipe: &RecipeDef) {
        let makes = |good: i32| recipe.outputs.iter().any(|o| o.good.base_index() == good);
        let lines = recipe.inputs.iter().chain(&recipe.aids);
        let bought = lines.map(|l| l.good.base_index()).filter(|&g| !makes(g));
        self.0.extend(bought.map(|g| (node, g)));
    }

    #[cfg(feature = "testing")]
    pub(crate) fn live_rows(&self) -> Vec<i64> {
        let rows: std::collections::BTreeSet<_> = self.0.iter().copied().collect();
        let rows = rows.into_iter();
        rows.flat_map(|(node, good)| [i64::from(node), i64::from(good)])
            .collect()
    }
}

struct Builder<'a> {
    db: &'a GameDatabase,
    nodes: &'a NodeTable,
    markets: &'a MarketStore,
    flows: &'a MarketFlows,
    specialties: &'a NodeSpecialties,
    roads: &'a RoadDistances,
    outputs: OutputMarkets<'a>,
    out: Lines,
    /// The first facility of each (node, type, method): its lines depend on nothing else (the
    /// land level is per node and type), so later facilities of the three copy them.
    first_of: IntMap<(i32, i32, u8), (usize, usize)>,
}

impl Builder<'_> {
    fn supply_modifier(&self, market: usize, good: i32) -> i32 {
        let category = self.db.good(GoodId(good)).category_index as usize;
        self.flows.multiplier_index(market, category, SUPPLY) as i32
    }

    fn add_lines(&mut self, node: i32, lines: &[RecipeLine], is_input: bool, kind: u8) {
        for line in lines {
            let good = line.good.0;
            let found = if is_input {
                market_in_reach(self.nodes, self.markets, self.roads, node, node, good)
            } else {
                self.outputs.find(node, line.good)
            };
            let haul = found.filter(|_| !is_input).map_or(0, |(.., cost)| cost);
            self.out.haul.push(haul);
            self.add_grade_markets(node, line.good, is_input);
            self.out.cell.push(found.map_or(-1, |(_, c, _)| c as i32));
            self.out.good.push(good);
            let modifier = match found {
                Some((market, ..)) if !is_input => self.supply_modifier(market, good),
                _ => -1,
            };
            self.out.modifier.push(modifier);
            self.out.quantity.push(line.quantity);
            self.out.is_input.push(u8::from(is_input));
            let specialty =
                !is_input && self.specialties.is_specialty(node, line.good.base_index());
            self.out.output_mul.push(if specialty {
                self.db.config.specialty_output_multiplier.raw()
            } else {
                Fx::ONE_RAW
            });
            self.out.specialty.push(u8::from(specialty));
            self.out.aid_kind.push(kind);
            let quality = !is_input && kind == AID_QUALITY;
            let research = !is_input && quality_applies(self.db, line.good);
            self.add_upgrade(node, line.good, specialty || quality || research);
        }
    }

    fn add_grade_markets(&mut self, node: i32, good: GoodId, input: bool) {
        let sources = if input {
            input_sources(self.nodes, self.markets, self.roads, node, good)
        } else {
            Vec::new()
        };
        self.out.input_cells.push(sources);
        let outputs = std::array::from_fn(|grade| {
            let g = GoodId::from(
                good.base_index(),
                QualityGrade::from_u8(grade as u8).unwrap(),
            );
            if input {
                return (g.0, -1, -1, 0);
            }
            self.outputs
                .find(node, g)
                .map_or((g.0, -1, -1, 0), |(m, c, h)| {
                    (g.0, c as i32, self.supply_modifier(m, g.0), h)
                })
        });
        self.out.output_grades.push(outputs);
    }

    /// One facility's lines: inputs, aids, then outputs.
    fn add_facility(
        &mut self,
        (node, def_index, method): (i32, i32, u8),
        development: &DevelopmentState,
    ) {
        let db = self.db;
        let def = &db.facilities[def_index as usize];
        let recipe = &db.recipes[def.method(method).recipe];
        let kind = match recipe.aid_kind {
            AidKind::None => AID_NONE,
            AidKind::Quantity => AID_QUANTITY,
            AidKind::Quality => AID_QUALITY,
        };
        self.add_lines(node, &recipe.inputs, true, kind);
        let first_aid = self.out.is_input.len();
        self.add_lines(node, &recipe.aids, true, kind);
        for k in first_aid..self.out.is_input.len() {
            self.out.is_input[k] = AID_LINE;
        }
        let first_output = self.out.output_mul.len();
        self.add_lines(node, &recipe.outputs, false, kind);
        // The state's land development raises primary output on that land (DEC-072).
        let land = if def.tier == IndustryTier::Primary {
            development.land_level[node as usize]
        } else {
            0
        };
        if land != 0 {
            let bonus = Fx::ONE + db.config.state_land_bonus * Fx::from_int(i64::from(land));
            for k in first_output..self.out.output_mul.len() {
                self.out.output_mul[k] = (Fx::from_raw(self.out.output_mul[k]) * bonus).raw();
            }
        }
    }

    /// Appends a copy of the lines `[from, to)` of an earlier facility.
    fn copy_lines(&mut self, from: usize, to: usize) {
        let o = &mut self.out;
        o.cell.extend_from_within(from..to);
        o.good.extend_from_within(from..to);
        o.modifier.extend_from_within(from..to);
        o.quantity.extend_from_within(from..to);
        o.is_input.extend_from_within(from..to);
        o.output_mul.extend_from_within(from..to);
        o.up_good.extend_from_within(from..to);
        o.up_cell.extend_from_within(from..to);
        o.up_modifier.extend_from_within(from..to);
        o.haul.extend_from_within(from..to);
        o.up_haul.extend_from_within(from..to);
        o.output_grades.extend_from_within(from..to);
        o.specialty.extend_from_within(from..to);
        o.aid_kind.extend_from_within(from..to);
        for k in from..to {
            let sources = o.input_cells[k].clone();
            o.input_cells.push(sources);
        }
    }

    fn add_upgrade(&mut self, node: i32, good: GoodId, upgrades: bool) {
        let (mut up_good, mut up_cell, mut up_modifier, mut up_haul) = (-1, -1, -1, 0);
        if upgrades && good.grade() < QualityGrade::Best {
            let grade = QualityGrade::from_u8(good.grade() as u8 + 1).expect("a higher grade");
            let higher = GoodId::from(good.base_index(), grade);
            if let Some((market, cell, cost)) = self.outputs.find(node, higher) {
                up_good = higher.0;
                up_cell = cell as i32;
                up_modifier = self.supply_modifier(market, higher.0);
                up_haul = cost;
            }
        }
        self.out.up_haul.push(up_haul);
        self.out.up_good.push(up_good);
        self.out.up_cell.push(up_cell);
        self.out.up_modifier.push(up_modifier);
    }
}

/// Builds the lines of every facility.
#[allow(clippy::too_many_arguments)]
pub fn build_lines(
    db: &GameDatabase,
    nodes: &NodeTable,
    markets: &MarketStore,
    flows: &MarketFlows,
    specialties: &NodeSpecialties,
    roads: &RoadDistances,
    facilities: &FacilityTable,
    development: &DevelopmentState,
) -> Lines {
    let mut b = Builder {
        db,
        nodes,
        markets,
        flows,
        specialties,
        roads,
        outputs: OutputMarkets::new(
            nodes,
            markets,
            roads,
            Cow::Owned(GoodsUsed::of(db, facilities)),
        ),
        out: Lines::default(),
        first_of: Default::default(),
    };
    for f in 0..facilities.count() {
        b.out.start.push(b.out.cell.len());
        let kind = (
            facilities.node[f],
            facilities.def_index[f],
            facilities.method[f],
        );
        if let Some(&(from, to)) = b.first_of.get(&kind) {
            b.copy_lines(from, to);
            continue;
        }
        let first_line = b.out.cell.len();
        b.add_facility(kind, development);
        b.first_of.insert(kind, (first_line, b.out.cell.len()));
    }
    b.out.start.push(b.out.cell.len());
    b.out
}

/// The lines of the facility at `site` alone: every facility before it has none. Its input lines are those `build_lines` gives; its outputs may sell
/// elsewhere, as other facilities' uses are not read (a seed purchase reads no output market).
#[allow(clippy::too_many_arguments)]
pub fn lines_of_one(
    db: &GameDatabase,
    nodes: &NodeTable,
    markets: &MarketStore,
    flows: &MarketFlows,
    specialties: &NodeSpecialties,
    roads: &RoadDistances,
    development: &DevelopmentState,
    site: SeedSite,
) -> Lines {
    let mut b = Builder {
        db,
        nodes,
        markets,
        flows,
        specialties,
        roads,
        outputs: OutputMarkets::new(nodes, markets, roads, Cow::default()),
        out: Lines::default(),
        first_of: Default::default(),
    };
    b.out.start = vec![0; site.facility + 1];
    b.add_facility((site.node, site.def, site.method), development);
    b.out.start.push(b.out.cell.len());
    b.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_cells_preserves_recipe_order_and_missing_markets() {
        let lines = Lines {
            start: vec![0, 5, 6],
            cell: vec![10, 11, 20, -1, 30, 40],
            is_input: vec![INPUT_LINE, AID_LINE, 0, 0, 0, 0],
            ..Lines::default()
        };
        assert_eq!(output_cells(&lines, 0).collect::<Vec<_>>(), [20, -1, 30]);
        assert_eq!(output_cells(&lines, 1).collect::<Vec<_>>(), [40]);
    }
}
