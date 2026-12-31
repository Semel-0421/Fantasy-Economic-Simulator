//! What an owner puts a research house to work on: once a year it looks for what brings most for
//! its coins (era change R8).
use super::houses::TERMS;
use super::{price_of, Aim, Giver, House, NewHouse, Project, QualityLevels, Research};
use crate::agents::companies::{keeps_out, reserve_of};
use crate::agents::eras::{gain_of_node, usual_week, Habit, MethodShares};
use crate::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use crate::agents::investment::output_scale;
use crate::agents::private_banks::postal::nation_at;
use crate::agents::production::{
    lines::{quality_applies, Lines},
    lines_cache::shared_lines,
};
use crate::agents::{FacilityTable, GroupTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{NodeBanks, WorldState};
use fes_core::{Fx, GoodId};
use fes_data::config::ResearchRules;
use fes_data::defs::FacilityDef;
use fes_data::research::TechId;
use std::collections::BTreeSet;

const YEAR: i64 = WEEKS_PER_YEAR as i64;

/// What an owner could research.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prospect {
    pub aim: Aim,
    /// The coins it brings in a year of the right.
    pub a_year: i64,
    /// The pay for the missing points, and a house where none is idle.
    pub cost: i64,
    /// The weeks of a house until it is done.
    pub weeks: i64,
}

impl Prospect {
    /// Whether the years of the right bring so many times the cost as an owner asks.
    pub fn pays(&self, rules: &ResearchRules) -> bool {
        let brings = i128::from(self.a_year) * i128::from(rules.right_years);
        brings * 1000 >= i128::from(self.cost) * i128::from(rules.least_return_permille)
    }

    /// Whether it brings more for a coin than another; equal ones go by their aim.
    pub fn better_than(&self, other: &Self) -> bool {
        let mine = i128::from(self.a_year) * i128::from(other.cost);
        let others = i128::from(other.a_year) * i128::from(self.cost);
        mine > others || (mine == others && self.aim < other.aim)
    }
}

/// What the others owe in a year of the right, on average, if they make so much a year and go over
/// to the method evenly until all have.
fn from_others(value_of_others_a_year: i64, rules: &ResearchRules) -> i64 {
    let [right, adoption] = [rules.right_years, rules.adoption_years].map(i128::from);
    let growing = right.min(adoption);
    // The years of the whole trade at work, twice.
    let whole = growing * growing + 2 * adoption * (right - growing);
    let owed = i128::from(value_of_others_a_year) * i128::from(rules.royalty_permille) / 1000;
    i64::try_from(owed * whole / (2 * adoption * right)).unwrap_or(i64::MAX)
}

/// The longest term an owner can pay whole, as far as there is work for it; else the shortest.
fn term(spare_coins: i64, weeks_missing: i64, pay_a_week: i64) -> u8 {
    let is_paid = |years: &u8| {
        let weeks = weeks_missing.min(i64::from(*years) * YEAR);
        weeks * pay_a_week <= spare_coins
    };
    let longest = TERMS.into_iter().rev().find(is_paid);
    longest.unwrap_or(TERMS[0])
}

/// The house of the next project of an owner.
enum Site {
    Idle(u8),
    New(NewHouse),
}

impl Site {
    /// `None` where it can neither use nor build one.
    fn of(world: &WorldState, services: &Services, group: i32) -> Option<Self> {
        let mut houses = world.get::<Research>().houses.of(group);
        let idle = houses.find(|(_, house)| house.project.is_none());
        match idle {
            Some((slot, _)) => Some(Self::Idle(slot)),
            None => NewHouse::quote(world, services, group).ok().map(Self::New),
        }
    }

    fn cost(&self) -> i64 {
        match self {
            Self::Idle(_) => 0,
            Self::New(house) => house.cost(),
        }
    }

    /// The nation it works for and its level.
    fn place(&self, world: &WorldState, group: i32) -> (i32, i64) {
        let (node, level) = match self {
            Self::Idle(slot) => {
                let house = &world.get::<Research>().houses.rows[&(group, *slot)];
                (house.node, house.level)
            }
            Self::New(_) => (world.get::<GroupTable>().node[group as usize], 1),
        };
        (nation_at(world, node), i64::from(level))
    }
}

/// Value for a player even while every house is busy. NPCs use the same return.
pub(crate) fn prospects(
    world: &WorldState,
    services: &Services,
    group: i32,
    home: i32,
) -> Vec<i64> {
    let db = &services.database;
    if group < 0 || db.techs().is_empty() {
        return vec![0; db.techs().len()];
    }
    let table = world.get::<FacilityTable>();
    let own: Vec<_> = (0..table.count())
        .filter(|&f| table.group[f] == group && table.level[f] > 0)
        .collect();
    let shares = MethodShares::of(world, services);
    (0..db.techs().len())
        .map(|id| node_gain(world, services, home, &own, &shares, id as TechId))
        .collect()
}

/// Own workshops in the nation and royalties from the rest.
fn node_gain(
    world: &WorldState,
    services: &Services,
    home: i32,
    workshops: &[usize],
    shares: &MethodShares,
    tech: TechId,
) -> i64 {
    let db = &services.database;
    let (facilities, banks) = (world.get::<FacilityTable>(), services.get::<NodeBanks>());
    let nation = |f: usize| banks.nation_of(services.get(), facilities.node[f]);
    let (mut gain, mut others) = (0i64, shares.value(home, tech));
    for &f in workshops {
        let method = db.method_of(&db.facilities[facilities.def_index[f] as usize], tech);
        let Some(method) = method.filter(|_| nation(f) == home) else {
            continue;
        };
        gain = gain.saturating_add(gain_of_node(world, services, f, tech));
        others -= usual_week(world, db, f, method);
    }
    let a_year = |a_week: i64| a_week.saturating_mul(YEAR);
    a_year(gain).saturating_add(from_others(a_year(others.max(0)), &db.config.research))
}

/// An owner who looks for a project.
struct Owner<'a> {
    world: &'a WorldState,
    services: &'a Services,
    group: i32,
    site: Site,
    nation: i32,
    level: i64,
    /// Its open workshops, wherever they stand.
    workshops: Vec<usize>,
}

impl<'a> Owner<'a> {
    fn of(world: &'a WorldState, services: &'a Services, group: i32) -> Option<Self> {
        let site = Site::of(world, services, group)?;
        let (nation, level) = site.place(world, group);
        let facilities = world.get::<FacilityTable>();
        let is_own = |&f: &usize| facilities.group[f] == group && facilities.level[f] > 0;
        (nation >= 0).then(|| Self {
            world,
            services,
            group,
            site,
            nation,
            level,
            workshops: (0..facilities.count()).filter(is_own).collect(),
        })
    }

    fn rules(&self) -> &'a ResearchRules {
        &self.services.database.config.research
    }

    fn def(&self, f: usize) -> &'a FacilityDef {
        let def = self.world.get::<FacilityTable>().def_index[f];
        &self.services.database.facilities[def as usize]
    }

    /// Nodes it can still lead and quality gains in its own trades.
    fn prospects(&self, shares: &MethodShares, lines: &Lines) -> Vec<Prospect> {
        let db = &self.services.database;
        let own_trades = || self.workshops.iter().filter_map(|&f| db.trade(self.def(f)));
        let own: BTreeSet<i32> = own_trades().collect();
        let looks_at = |trade: i32| match Habit::of_group(self.world, self.services, self.group) {
            Habit::Calculating => true,
            Habit::Customary => own.contains(&trade),
            // It looks at quality alone.
            Habit::Thrifty => false,
        };
        let nodes = db.techs().iter().enumerate();
        let nodes = nodes.filter(|(_, node)| looks_at(node.trade));
        let found = nodes.filter_map(|(tech, _)| self.node(shares, tech as TechId));
        found
            .chain(own.iter().filter_map(|&trade| self.quality(lines, trade)))
            .collect()
    }

    fn quality(&self, lines: &Lines, trade: i32) -> Option<Prospect> {
        let db = &self.services.database;
        let research = self.world.get::<Research>();
        let q = &research.quality;
        let home = super::at_home(self.world, self.group);
        let missing = q.missing(db, &research.tree, home, trade);
        if missing == 0 {
            return None;
        }
        let delta =
            QualityLevels::limit(db, &research.tree, home.1, trade) - q.permille(self.group, trade);
        let mut gain = 0i128;
        for &f in &self.workshops {
            if db.trade(self.def(f)) == Some(trade) {
                gain += self.upgrade_gain(lines, f);
            }
        }
        if gain <= 0 {
            return None;
        }
        let a_week = self.rules().points_a_week * self.level;
        let a_year = gain * i128::from(delta) * i128::from(YEAR) / 1000;
        Some(Prospect {
            aim: Aim::Quality(trade),
            a_year: i64::try_from(a_year).unwrap_or(i64::MAX),
            cost: price_of(self.rules(), missing).saturating_add(self.site.cost()),
            weeks: 1 + (missing - 1) / a_week,
        })
    }

    /// Each grade uses the same market and haul as the line that would sell it.
    fn upgrade_gain(&self, lines: &Lines, f: usize) -> i128 {
        let level = self.world.get::<FacilityTable>().level[f];
        let scale = output_scale(level, &self.services.database.config);
        let prices = &self.world.get::<MarketStore>().price;
        let price = |cell: i32, haul: i32| i64::from(prices[cell as usize]) - i64::from(haul);
        let outputs = lines.start[f]..lines.start[f + 1];
        outputs
            .filter(|&k| lines.is_input[k] == 0 && lines.cell[k] >= 0 && lines.up_cell[k] >= 0)
            .filter(|&k| quality_applies(&self.services.database, GoodId(lines.good[k])))
            .map(|k| {
                let extra =
                    price(lines.up_cell[k], lines.up_haul[k]) - price(lines.cell[k], lines.haul[k]);
                let units = Fx::mul_int_raw(
                    scale.mul_int(i64::from(lines.quantity[k])),
                    lines.output_mul[k],
                );
                i128::from(units) * i128::from(extra.max(0))
            })
            .sum()
    }

    /// `None` where the nation cannot work on the node, or another giver stays ahead.
    fn node(&self, shares: &MethodShares, tech: TechId) -> Option<Prospect> {
        let (db, tree) = (&self.services.database, &self.world.get::<Research>().tree);
        let missing = tree.missing(db, self.nation, tech);
        let giver = Giver::Group(self.group);
        let is_open = tree.open(db, self.nation, tech);
        if !is_open || !tree.can_lead(self.nation, tech, giver, missing) {
            return None;
        }
        let points = tree.to_give(tech, missing);
        let a_week = self.rules().points_a_week * self.level;
        Some(Prospect {
            aim: Aim::Node(tech),
            a_year: self.a_year(shares, tech),
            cost: price_of(self.rules(), points).saturating_add(self.site.cost()),
            weeks: (points + a_week - 1) / a_week,
        })
    }

    fn a_year(&self, shares: &MethodShares, tech: TechId) -> i64 {
        node_gain(
            self.world,
            self.services,
            self.nation,
            &self.workshops,
            shares,
            tech,
        )
    }

    /// What brings most for a coin, if it is worth it and the owner can pay a year of it, and the
    /// house, from what it holds above its reserve.
    fn choose(&self, shares: &MethodShares, lines: &Lines) -> Option<Project> {
        let better = |a: Prospect, b: Prospect| if b.better_than(&a) { b } else { a };
        let best = self.prospects(shares, lines).into_iter().reduce(better)?;
        let held = Account::Group(self.group).spendable(self.world)?;
        let reserve = reserve_of(self.world, &self.services.database.config, self.group);
        let spare = held - reserve - self.site.cost();
        let pay = self.rules().pay_a_week * self.level;
        let is_paid = best.weeks.min(YEAR) * pay <= spare;
        let years = term(spare, best.weeks, pay);
        (is_paid && best.pays(self.rules())).then(|| Project::new(best.aim, years))
    }
}

/// Whether `group` looks for a project this week: an owner of houses other than the player, once
/// a year, if nothing of its runs.
fn looks(world: &WorldState, group: i32, turn: i32) -> bool {
    let (groups, g) = (world.get::<GroupTable>(), group as usize);
    let is_week = (i64::from(turn) + i64::from(group)) % YEAR == 0;
    let is_at_work = |(_, house): (u8, &House)| house.project.is_some();
    is_week
        && matches!(groups.kind[g], KIND_COMPANY | KIND_PRIVATE_ENTERPRISE)
        && groups.is_player[g] == 0
        && !keeps_out(world, group)
        && !world.get::<Research>().houses.of(group).any(is_at_work)
}

/// The owners whose week it is choose, one after the other.
pub(super) fn owners_choose(ctx: &mut SimContext) {
    if ctx.services.database.config.research.points_a_week == 0 {
        return;
    }
    let turn = ctx.turn();
    let groups = 0..ctx.world.get::<GroupTable>().count() as i32;
    let looking = groups.filter(|&group| looks(&ctx.world, group, turn));
    let looking = looking.collect::<Vec<_>>();
    if looking.is_empty() {
        return;
    }
    let lines = shared_lines(ctx);
    for group in looking {
        let shares = MethodShares::of_week(ctx);
        let found = Owner::of(&ctx.world, &ctx.services, group).and_then(|owner| {
            let project = owner.choose(&shares, &lines)?;
            Some((owner.site, project))
        });
        if let Some((site, project)) = found {
            let slot = match site {
                Site::Idle(slot) => Some(slot),
                Site::New(house) => house.build(ctx),
            };
            let Some(slot) = slot else { continue };
            let houses = &mut ctx.world.get_mut::<Research>().houses.rows;
            let house = houses.get_mut(&(group, slot));
            house.expect("the house of the project").project = Some(project);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> ResearchRules {
        ResearchRules::default()
    }

    /// A node of 25,000 points for an owner with an idle house.
    fn node(a_year: i64) -> Prospect {
        Prospect {
            aim: Aim::Node(4),
            a_year,
            cost: price_of(&rules(), 25_000),
            weeks: 250,
        }
    }

    #[test]
    fn one_workshop_of_its_own_can_be_enough() {
        let pays = |a_year| node(a_year).pays(&rules());
        assert_eq!([1_999_999, 2_000_000].map(pays), [false, true]);
        assert!(!pays(0));
    }

    #[test]
    fn the_better_one_brings_more_for_a_coin() {
        let cheap = Prospect {
            aim: Aim::Node(9),
            a_year: 1_100_000,
            cost: 2_500_000,
            weeks: 125,
        };
        assert!(cheap.better_than(&node(2_000_000)));
        assert!(!node(2_000_000).better_than(&cheap));
        let of = |aim| Prospect {
            aim,
            ..node(2_000_000)
        };
        let aims = [Aim::Node(4), Aim::Node(5), Aim::Quality(0)];
        for pair in aims.map(of).windows(2) {
            assert!(pair[0].better_than(&pair[1]) && !pair[1].better_than(&pair[0]));
        }
    }

    /// Of 120 M a year the others owe 6 M once all of them have changed.
    #[test]
    fn of_the_others_a_sixth_counts() {
        let of = |right_years, adoption_years| {
            let rules = ResearchRules {
                right_years,
                adoption_years,
                ..rules()
            };
            from_others(120_000_000, &rules)
        };
        assert_eq!(of(5, 15), 1_000_000);
        assert_eq!(of(15, 15), 3_000_000);
        assert_eq!(of(30, 15), 4_500_000, "all of them in the second half");
    }

    #[test]
    fn the_longest_term_it_can_pay() {
        let years = |spare, weeks| term(spare, weeks, rules().pay_a_week);
        assert_eq!(years(4_160_000, 800), 4);
        assert_eq!(years(4_159_999, 800), 2);
        assert_eq!(years(1_040_000, 800), 1);
        assert_eq!(years(0, 800), 1);
        assert_eq!(years(4_160_000, 208), 8, "the node is full before");
    }
}
