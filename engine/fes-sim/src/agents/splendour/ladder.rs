//! Whom a host looks at, and how fast that makes it spend (splendour design SR1 to SR3). All of it
//! reads the last closed quarter.
use super::{Host, Splendour, CALM};
use crate::agents::dispositions::{Dispositions, Investing, Ruling};
use crate::agents::groups::{
    GroupTable, HABIT_CALCULATING, HABIT_CUSTOMARY, KIND_CARRIER, KIND_COMPANY,
    KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY,
};
use crate::agents::NobleState;
use crate::commands::facility::player_company;
use crate::context::{Services, SimContext};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::WorldLevel;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// Those who look at each other.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Circle {
    /// Of a continent.
    Kings(i32),
    /// Of one level in a nation.
    Houses(u8, i32),
    /// Of a nation, the player among them.
    Owners(i32),
    /// Of a nation.
    Cities(i32),
    /// Of a region.
    Villages(i32),
}

impl Circle {
    /// `None` outside every nation: nobody is there to look at.
    fn of(world: &WorldState, services: &Services, host: Host) -> Option<Self> {
        let nodes = services.get::<NodeTable>();
        let nation = nation_of(world, services, host)?;
        Some(match host {
            Host::House(node) => match nodes.level_of(node) {
                WorldLevel::Nation => Self::Kings(nodes.ancestor_at(node, WorldLevel::Continent)),
                level => Self::Houses(level as u8, nation),
            },
            Host::Owner(_) | Host::Player(_) => Self::Owners(nation),
            Host::Place(node) => match nodes.level_of(node) {
                WorldLevel::City => Self::Cities(nation),
                _ => Self::Villages(nodes.ancestor_at(node, WorldLevel::Region)),
            },
        })
    }
}

/// The nation in which a host shows, by index.
fn nation_of(world: &WorldState, services: &Services, host: Host) -> Option<i32> {
    let node = match host {
        Host::House(node) | Host::Place(node) => node,
        Host::Owner(group) => world.get::<GroupTable>().node[group as usize],
        Host::Player(nation) => return Some(nation),
    };
    let nation = services
        .get::<NodeBanks>()
        .nation_of(services.get::<NodeTable>(), node);
    (nation >= 0).then_some(nation)
}

/// A private firm that does business; one that closes changes its kind. The player shows in a row of
/// his own.
pub(super) fn has_owner(groups: &GroupTable, group: i32) -> bool {
    let kinds = [
        KIND_COMPANY,
        KIND_PRIVATE_ENTERPRISE,
        KIND_TRADING_COMPANY,
        KIND_CARRIER,
    ];
    let group = group as usize;
    kinds.contains(&groups.kind[group]) && groups.is_player[group] == 0
}

/// Everybody who may show today, in the order of `Host`.
fn living<'a>(world: &'a WorldState, services: &'a Services) -> impl Iterator<Item = Host> + 'a {
    let nodes = services.get::<NodeTable>();
    let groups = world.get::<GroupTable>();
    let houses = world.get::<NobleState>().houses(nodes).map(Host::House);
    let owners = 0..groups.count() as i32;
    let owners = owners.filter(|&group| has_owner(groups, group));
    let places = (0..nodes.count() as i32)
        .filter(|&node| matches!(nodes.level_of(node), WorldLevel::City | WorldLevel::Village));
    let nations = 0..nodes.level_count(WorldLevel::Nation);
    let hosts = houses.chain(owners.map(Host::Owner));
    let hosts = hosts.chain(places.map(Host::Place));
    hosts.chain(nations.map(Host::Player))
}

/// Who looks at whom (SR1), each set in the order of `Host`.
pub fn peers(world: &WorldState, services: &Services) -> Vec<Vec<Host>> {
    let mut circles = BTreeMap::<Circle, Vec<Host>>::new();
    for host in living(world, services) {
        if let Some(circle) = Circle::of(world, services, host) {
            circles.entry(circle).or_default().push(host);
        }
    }
    circles.into_values().collect()
}

/// Whom each of some peers looks at: the next above it, and the first at the second. Of two alike
/// the earlier stands higher.
pub fn rivals(figures: &[i64]) -> Vec<Option<usize>> {
    let mut standing: Vec<usize> = (0..figures.len()).collect();
    standing.sort_by_key(|&peer| (Reverse(figures[peer]), peer));
    let mut looks = vec![None; figures.len()];
    for (place, &peer) in standing.iter().enumerate() {
        let next = place.checked_sub(1).unwrap_or(1);
        looks[peer] = standing.get(next).copied();
    }
    looks
}

/// Every host that has peers, with the one it looks at.
pub(crate) fn looks(world: &WorldState, services: &Services) -> Vec<(Host, Option<Host>)> {
    let books = world.get::<Splendour>();
    let mut looks = Vec::new();
    for peers in peers(world, services) {
        let figures: Vec<i64> = peers.iter().map(|&host| books.last(host)).collect();
        let rivals = rivals(&figures).into_iter();
        let rivals = rivals.map(|rival| rival.map(|at| peers[at]));
        looks.extend(peers.iter().copied().zip(rivals));
    }
    looks
}

/// The closer the two figures, the faster (SR2).
pub fn pace(mine: i64, rival: i64, zeal: i64, race_permille: i64) -> i32 {
    let (smaller, larger) = (mine.min(rival), mine.max(rival));
    if smaller <= 0 {
        return CALM;
    }
    let race = i128::from(race_permille) * i128::from(zeal);
    CALM + (race * i128::from(smaller) / (1000 * i128::from(larger))) as i32
}

/// How much a host minds its rival, in thousandths, by the type it has anyway (SR3).
pub fn zeal(world: &WorldState, host: Host) -> i64 {
    let minds = world.get::<Dispositions>();
    match host {
        Host::House(node) => match minds.ruler(node) {
            Ruling::Extractor => 1000,
            Ruling::Matcher => 500,
            Ruling::Improver => 0,
        },
        Host::Place(node) => match minds.households(node) {
            Investing::Trend => 1000,
            Investing::Value => 500,
            Investing::Safe => 0,
        },
        Host::Owner(group) => match world.get::<GroupTable>().aid_habit[group as usize] {
            HABIT_CUSTOMARY => 1000,
            HABIT_CALCULATING => 500,
            _ => 0,
        },
        Host::Player(_) => 0,
    }
}

/// Sets the pace of the coming quarter. Who left the ladder is calm.
pub(super) fn set_paces(ctx: &mut SimContext) {
    let looks = looks(&ctx.world, &ctx.services);
    let race = ctx.services.database.config.splendour.race_permille;
    let books = ctx.world.get::<Splendour>();
    let figures = looks.into_iter().map(|(host, rival)| {
        let toward = |rival| {
            let zeal = zeal(&ctx.world, host);
            pace(books.last(host), books.last(rival), zeal, race)
        };
        (host, rival.map_or(CALM, toward))
    });
    let paces: Vec<_> = figures.collect();
    let books = ctx.world.get_mut::<Splendour>();
    for (host, pace) in paces {
        books.row_mut(host).pace = pace;
    }
}

/// Those whose splendour speaks in a nation (by index): its houses, its king, its owners, and the
/// player when he has a company anywhere.
pub fn voiced(world: &WorldState, services: &Services, nation: i32) -> Vec<Host> {
    let has_company = player_company(world.get::<GroupTable>()) >= 0;
    let speaks = |host: &Host| match host {
        Host::House(_) | Host::Owner(_) => true,
        Host::Player(_) => has_company,
        Host::Place(_) => false,
    };
    living(world, services)
        .filter(speaks)
        .filter(|&host| nation_of(world, services, host) == Some(nation))
        .collect()
}
