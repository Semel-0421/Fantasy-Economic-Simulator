#![cfg(feature = "scenario")]
#[path = "scenario_restore/files.rs"]
mod files;
use crate::common;
use crate::scenario_play;
use fes_sim::{
    stats::{transfer, Account, TransferKind},
    world::{node_currency, NodeTable},
    WarmedSimulation,
};
use scenario_play::shared_world;
use scenario_play::*;

const S1: &str = "s1_first_venture";
const S2: &str = "s2_shares_and_bonds";
const S3: &str = "s3_licences_abroad";

fn copies(name: &str) -> (WarmedSimulation, WarmedSimulation) {
    let mut a = warm(def(name));
    let turn = match name {
        S1 => 53,
        S2 => 26,
        S3 => 56,
        _ => unreachable!(),
    };
    assert_eq!(a.simulation().turn(), turn);
    let b = restore(def(name), &a.snapshot().unwrap());
    (a, b)
}
fn year(name: &str) {
    let (mut a, mut b) = copies(name);
    common::future::same_future(a.simulation(), b.simulation(), 52)
        .unwrap_or_else(|d| panic!("{name} turn {} difference {}", d.turn, d.what));
}
fn play(name: &str, world: WarmedSimulation) -> Vec<PlayedWeek> {
    let mut sim = world.arrive().unwrap();
    let mut weeks = Vec::new();
    match name {
        S1 => {
            golden_s1(&mut sim, Some(&mut weeks));
        }
        S2 => {
            golden_s2(&mut sim, Some(&mut weeks));
        }
        S3 => {
            let result = golden_s3(&mut sim, Some(&mut weeks));
            assert_eq!((result.guarded, result.units_sold), (CARGO, CARGO));
        }
        _ => unreachable!(),
    }
    weeks
}
fn played(name: &str) {
    let (a, b) = copies(name);
    let left = play(name, a);
    let right = play(name, b);
    for (x, y) in left.iter().zip(&right) {
        if x != y {
            let section = x.sections.iter().zip(&y.sections).find(|(a, b)| a != b);
            panic!("{name} turn {} section {section:?}, preview {}, queue {}, events {}, objectives {}, statement {}",x.turn,x.previews!=y.previews,x.queued!=y.queued,x.events!=y.events,x.objectives!=y.objectives,x.statement!=y.statement);
        }
    }
    assert_eq!(left.len(), right.len());
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_world_matches_for_a_year_s1() {
    year(S1)
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_scenario_plays_the_same_s1() {
    played(S1)
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_world_matches_for_a_year_s2() {
    year(S2)
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_scenario_plays_the_same_s2() {
    played(S2)
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_world_matches_for_a_year_s3() {
    year(S3)
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn restored_scenario_plays_the_same_s3() {
    played(S3)
}

fn currency_zero(world: &mut WarmedSimulation) -> i64 {
    let sim = world.simulation();
    let nodes = sim.context().services.get::<NodeTable>();
    Account::balances(sim.world())
        .filter(|(a, _)| node_currency(nodes, a.node(sim.world())) == 0)
        .map(|(_, coins)| coins)
        .sum()
}
/// Moves what the buyer has besides the hold to the households of its place.
fn empty_buyer(world: &mut WarmedSimulation, buyer: Account) {
    let world = &mut world.simulation().context_mut().world;
    let home = Account::Households(buyer.node(world));
    transfer(world, buyer, home, i64::MAX, TransferKind::Transfer);
}
#[test]
#[ignore = "long gate: full-scale scenario copies"]
fn dropping_the_buyers_hold_is_noticed() {
    let (mut a, mut b) = copies(S1);
    empty_buyer(&mut a, Account::Group(0));
    empty_buyer(&mut b, Account::Group(0));
    let expected = Some((Account::Group(0), 0, 16_000));
    assert_eq!(a.hold(), expected);
    assert_eq!(b.hold(), expected);
    let total = currency_zero(&mut a);
    assert_eq!(currency_zero(&mut b), total);
    b.clear_hold();
    assert_eq!(currency_zero(&mut b), total - 16_000);
    let original = opening_week(&mut a.arrive().unwrap());
    let missing = opening_week(&mut b.arrive().unwrap());
    assert_eq!(original[1].previews[0].1.error, None);
    assert_eq!(
        missing[1].previews[0].1.error.as_ref().unwrap().text,
        "The buyer and the local noble cannot fund the guaranteed first resale."
    );
    assert_eq!(original[1].queued.len(), 1);
    assert!(missing[1].queued.is_empty());
    assert_ne!(original[1].events, missing[1].events);
    assert!(original != missing);
}
