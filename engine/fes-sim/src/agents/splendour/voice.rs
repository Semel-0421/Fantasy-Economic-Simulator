//! The pot of the yearly review: what each holder with a voice showed in the year speaks for it
//! (splendour design SV1, SV2).
use super::ladder::voiced;
use super::{Host, Splendour};
use crate::agents::investing::permille;
use crate::context::Services;
use crate::world::WorldState;

/// The part of each in the pot, a share of the influence of all the others, by what it has `shown`.
pub fn pot_parts(influence: i64, shown: &[i64], voice_permille: i64) -> Vec<i64> {
    let pot = i128::from(permille(influence, voice_permille));
    let all: i128 = shown.iter().copied().map(i128::from).sum();
    let part = |&own: &i64| (pot * i128::from(own)).checked_div(all).unwrap_or(0) as i64;
    shown.iter().map(part).collect()
}

/// Each holder with a voice in a nation, by index, and what it showed in the four closed quarters.
pub(crate) fn shown(world: &WorldState, services: &Services, nation: i32) -> (Vec<Host>, Vec<i64>) {
    let books = world.get::<Splendour>();
    let hosts = voiced(world, services, nation);
    let years = hosts.iter().map(|&host| books.row(host).year()).collect();
    (hosts, years)
}
