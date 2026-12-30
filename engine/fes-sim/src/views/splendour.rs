//! The public ladder of splendour (splendour design SV7). Pace and zeal stay hidden: a firm's would
//! tell its habit.
use crate::agents::splendour::ladder::{looks, peers, voiced};
use crate::agents::splendour::{Host, Splendour};
use crate::agents::CargoTable;
use crate::context::Services;
use crate::world::WorldState;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// One host on the ladder of a nation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rung {
    pub host: Host,
    /// Of the last closed quarter.
    pub figure: i64,
    /// Its part of what all who have a voice here showed in a year.
    pub share_permille: i32,
    /// The next above it among its peers, for a king abroad; for the first the second.
    pub rival: Option<Host>,
    /// What it lacks to stand above its rival; 0 for the first.
    pub missing: i64,
}

/// How the rich of a place stand among those of its peers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlaceShow {
    /// The figure of the last closed quarter for a thousand heads.
    pub per_thousand: i64,
    /// 1 for the first.
    pub rank: i32,
    /// The place itself among them.
    pub peers: i32,
}

/// Treasure of the player that stands at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OnShow {
    pub place: i32,
    pub good: i32,
    pub quantity: i32,
}

/// What the player has on show, by place and good.
pub fn on_show(world: &WorldState) -> Vec<OnShow> {
    let shown = world.get::<CargoTable>().on_show();
    let mut shown: Vec<_> = shown
        .map(|(place, good, quantity)| OnShow {
            place,
            good,
            quantity,
        })
        .collect();
    shown.sort_unstable();
    shown
}

/// The higher figure first, and of two alike the earlier host.
fn standing(books: &Splendour, host: Host) -> (Reverse<i64>, Host) {
    (Reverse(books.last(host)), host)
}

/// The ladder of a nation, by index, the highest first.
pub fn ladder(world: &WorldState, services: &Services, nation: i32) -> Vec<Rung> {
    let books = world.get::<Splendour>();
    let looks: BTreeMap<Host, Option<Host>> = looks(world, services).into_iter().collect();
    let mut hosts = voiced(world, services, nation);
    let player = Host::Player(nation);
    let is_silent = !hosts.contains(&player);
    if is_silent {
        hosts.push(player);
    }
    let year = |host| match is_silent && host == player {
        true => 0,
        false => i128::from(books.row(host).year()),
    };
    let said: i128 = hosts.iter().map(|&host| year(host)).sum();
    hosts.sort_by_key(|&host| standing(books, host));
    let rung = |host| {
        let rival = looks.get(&host).copied().flatten();
        let above = rival.filter(|&rival| standing(books, rival) < standing(books, host));
        Rung {
            host,
            figure: books.last(host),
            share_permille: (year(host) * 1000).checked_div(said).unwrap_or(0) as i32,
            rival,
            missing: above.map_or(0, |rival| books.last(rival) - books.last(host) + 1),
        }
    };
    hosts.into_iter().map(rung).collect()
}

pub(super) fn place_show(world: &WorldState, services: &Services, node: i32) -> PlaceShow {
    let books = world.get::<Splendour>();
    let place = Host::Place(node);
    let sets = peers(world, services).into_iter();
    let mut sets = sets.filter(|peers| peers.contains(&place));
    let peers = sets.next().unwrap_or_else(|| vec![place]);
    let mine = standing(books, place);
    let above = peers.iter().filter(|&&peer| standing(books, peer) < mine);
    PlaceShow {
        per_thousand: books.last(place),
        rank: above.count() as i32 + 1,
        peers: peers.len() as i32,
    }
}
