//! Relief (dispositions design G3). The house of a place may forgo part of its own share of the
//! tax there; it moves that by a step a year, by its type.
use super::{covers_keep, keep_ruled, neighbours, roads_between, toward_mean, LocalRule};
use crate::agents::discontent::Discontent;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::NobleState;
use crate::context::SimContext;
use crate::economy::HouseholdState;
use crate::world::{NodeTable, RouteTable, WorldState};
use fes_core::WorldLevel;
use fes_data::config::{DispositionRules, RegionalRules};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReliefFacts {
    /// How much of their necessities the people of the place got last year.
    pub supply_permille: i64,
    /// How discontent they are.
    pub figure: i32,
    pub covers_keep: bool,
    pub own: i8,
    /// The sum of the steps of the neighbours, and how many they are.
    pub neighbours: (i64, i64),
}

/// The way a house moves its relief this year: -1, 0 or 1.
pub fn relief_move(
    kind: Ruling,
    facts: ReliefFacts,
    rules: &DispositionRules,
    regional: &RegionalRules,
) -> i8 {
    let need = facts.supply_permille < rules.relief_need_permille
        || i64::from(facts.figure) > regional.discontent_answer_permille;
    match kind {
        Ruling::Improver if need && facts.covers_keep => 1,
        Ruling::Improver | Ruling::Extractor => -1,
        Ruling::Matcher => toward_mean(facts.own, facts.neighbours),
    }
}

/// What is left to pay of a house's share.
pub fn relieved(share: i64, step: i8, rules: &DispositionRules) -> i64 {
    share - permille(share, i64::from(step) * rules.relief_step_permille)
}

pub(super) fn most_steps(rules: &DispositionRules) -> i8 {
    let most = rules
        .relief_max_permille
        .checked_div(rules.relief_step_permille);
    i8::try_from(most.unwrap_or(0)).unwrap_or(i8::MAX)
}

/// The share the payer at `node` still owes the house seated there.
pub(crate) fn share_at(world: &WorldState, rules: &DispositionRules, node: i32, share: i64) -> i64 {
    let rule = world.try_get::<LocalRule>();
    rule.map_or(share, |rule| {
        relieved(share, rule.relief_step[node as usize], rules)
    })
}

/// How much of their necessities the people of each place got this year.
pub(super) fn supply(people: &HouseholdState) -> Vec<i64> {
    let places = 0..people.node_count();
    places
        .map(|n| people.necessity_supplied_permille(n))
        .collect()
}

/// The places with people whose house takes a share of its own there, and that house.
fn seats<'a>(world: &'a WorldState, nodes: &'a NodeTable) -> impl Iterator<Item = (i32, i32)> + 'a {
    let (nobles, people) = (world.get::<NobleState>(), world.get::<HouseholdState>());
    let peopled = (0..nodes.count() as i32).filter(|&n| people.population[n as usize] > 0);
    let seats = peopled.filter_map(|place| match nodes.level_of(place) {
        _ if nodes.ancestor_at(place, WorldLevel::Nation) < 0 => None,
        WorldLevel::Village => Some((place, place)),
        WorldLevel::City => Some((place, nobles.city_holder[place as usize])),
        _ => None,
    });
    seats.filter(|&(_, house)| house >= 0)
}

/// Every house goes by the steps as they stood before any of them moved.
pub(super) fn review(ctx: &mut SimContext) {
    let (s, world) = (&ctx.services, &ctx.world);
    let config = &s.database.config;
    let (rules, rule) = (&config.dispositions, world.get::<LocalRule>());
    let types = world.get::<Dispositions>();
    let discontent = world.try_get::<Discontent>();
    let seats: Vec<_> = seats(world, s.get::<NodeTable>()).collect();
    let mut roads = roads_between(s.get::<RouteTable>(), |node| node);
    keep_ruled(&mut roads, &seats.iter().map(|seat| seat.0).collect());
    let most = most_steps(rules);
    let moves = seats.into_iter().map(|(place, house)| {
        let own = rule.relief_step[place as usize];
        let facts = ReliefFacts {
            supply_permille: rule.supply_last[place as usize],
            figure: discontent.map_or(0, |books| books.figure[place as usize]),
            covers_keep: covers_keep(world, config, house),
            own,
            neighbours: neighbours(&roads, place, &rule.relief_step),
        };
        let way = relief_move(types.ruler(house), facts, rules, &config.regional);
        (place, own.saturating_add(way).clamp(0, most))
    });
    let steps: Vec<_> = moves.collect();
    let rule = ctx.world.get_mut::<LocalRule>();
    for (place, step) in steps {
        rule.relief_step[place as usize] = step;
    }
}
