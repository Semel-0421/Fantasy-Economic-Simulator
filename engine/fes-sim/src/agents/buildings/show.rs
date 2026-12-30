//! What stands shows (building race design BK5, BK6 and BB4): of each finished work the price in
//! the data, never what was paid, times its weight and its condition.
use super::price;
use crate::agents::splendour::{nearest, Host};
use crate::agents::NobleState;
use crate::context::Services;
use crate::world::roads::MAX_CONDITION;
use crate::world::{NodeBanks, NodeTable, TileWorks, Work, WorkHolder, WorkKind, WorldState};
use std::collections::BTreeMap;

/// For whom a work shows: the house that holds its place now, or the player in the nation where his
/// road starts. What a state paid for shows for nobody.
fn host_of(world: &WorldState, services: &Services, work: &Work) -> Option<Host> {
    let nodes = services.get::<NodeTable>();
    let (host, id) = match work.holder {
        WorkHolder::House(_) => {
            let house = world.get::<NobleState>().house_at(nodes, work.from);
            (Host::House(house), house)
        }
        WorkHolder::Player => {
            let nation = services.get::<NodeBanks>().nation_of(nodes, work.from);
            (Host::Player(nation), nation)
        }
        WorkHolder::Nation(_) | WorkHolder::Nobody => return None,
    };
    (id >= 0).then_some(host)
}

/// What a new level of a kind adds, by its `price`.
pub(crate) fn of_new(services: &Services, kind: WorkKind, price: i64) -> i64 {
    let weight = services.database.buildings.get(kind.key()).weight_permille;
    nearest(i128::from(price) * i128::from(weight), 1000)
}

/// Everybody for whom something stands, and what it shows.
pub(crate) fn by_host(world: &WorldState, services: &Services) -> BTreeMap<Host, i64> {
    let mut shown = BTreeMap::<Host, i128>::new();
    let works = world.try_get::<TileWorks>().into_iter();
    for work in works.flat_map(TileWorks::iter).filter(|work| work.finished) {
        let Some(host) = host_of(world, services, work) else {
            continue;
        };
        let weight = services.database.buildings.get(work.kind.key());
        let weight = i128::from(weight.weight_permille) * i128::from(work.condition);
        *shown.entry(host).or_default() += i128::from(price(services, work)) * weight;
    }
    let whole = 1000 * i128::from(MAX_CONDITION);
    let shown = shown.into_iter();
    shown
        .map(|(host, sum)| (host, nearest(sum, whole)))
        .collect()
}

/// What the finished works of one host show.
pub fn shown(world: &WorldState, services: &Services, host: Host) -> i64 {
    by_host(world, services).remove(&host).unwrap_or(0)
}
