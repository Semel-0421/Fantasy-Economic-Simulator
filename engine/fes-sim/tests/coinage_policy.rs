//! Plan 4b Task 3: the mint is out of politics (spec R1, R2, R4, R5).
use crate::common;

use common::coinage::assert_metal_identity;
use common::{assert_conserved, assert_saved_and_loaded, sample_with_config};
use fes_core::{GuidanceAxis, WorldLevel};
use fes_sim::agents::policy_system::{POLICY_LICENSED_GOODS, POLICY_LICENSE_PRICE, POLICY_TOLLS};
use fes_sim::agents::PlayerState;
use fes_sim::commands::facility::FoundCompany;
use fes_sim::commands::licenses::Lobby;
use fes_sim::economy::coinage::Coinage;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Command, SimEventRecord, Simulation, SimulationBuilder};

const CITY: &str = "aur_n1_r1_c1";
const CONFIG: &str = "key,value\nfinance.event_chance_permille,0\nmarket.credit_share_permille,0\nmarket.momentum_permille,0\n";

fn build() -> Simulation {
    SimulationBuilder::from_data(&sample_with_config(CONFIG), 42)
        .expect("builder")
        .build()
        .expect("build")
}

/// A world whose player has a company and coins in the city's nation; returns it and that nation.
fn lobbyist() -> (Simulation, i32, usize) {
    let mut sim = build();
    let nodes = sim.context().services.get::<NodeTable>();
    let city = nodes.try_find(CITY).expect(CITY).0;
    let nation = nodes.ancestor_at(city, WorldLevel::Nation);
    let continent = nodes.continent[city as usize] as usize;
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.coins.fill(0);
    player.node = city;
    player.coins[continent] = 10_000;
    sim.queue(Box::new(FoundCompany {
        headquarters: city,
        focus: GuidanceAxis::Trade as u8,
        cost: 0,
    }));
    sim.step().expect("step");
    (sim, nation, continent)
}

fn lobby(nation: i32, policy: u8, base_good: i32) -> Box<dyn Command> {
    Box::new(Lobby {
        nation,
        policy,
        direction: 1,
        amount: 100,
        base_good,
    })
}

/// The refusals of one turn of commands: (code, reason) in order.
fn refusals(sim: &mut Simulation, cmds: Vec<Box<dyn Command>>) -> Vec<(String, String)> {
    for c in cmds {
        sim.queue(c);
    }
    sim.step()
        .expect("step")
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CommandRejected { code, reason, .. } => {
                Some((format!("{code:?}"), reason.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn lobbying_for_minting_is_an_unknown_policy() {
    let (mut sim, nation, continent) = lobbyist();
    let coins = sim.world().get::<PlayerState>().coins[continent];
    let minting = refusals(&mut sim, vec![lobby(nation, 3, -1)]);
    let unknown = refusals(&mut sim, vec![lobby(nation, 99, -1)]);
    assert_eq!(minting.len(), 1);
    assert_eq!(minting, unknown);
    assert_eq!(sim.world().get::<PlayerState>().coins[continent], coins);
}

#[test]
fn other_policies_keep_their_numbers() {
    assert_eq!(
        (POLICY_TOLLS, POLICY_LICENSE_PRICE, POLICY_LICENSED_GOODS),
        (0, 1, 2)
    );
    let (mut sim, nation, _) = lobbyist();
    let cmds = vec![
        lobby(nation, POLICY_TOLLS, -1),
        lobby(nation, POLICY_LICENSE_PRICE, -1),
        lobby(nation, POLICY_LICENSED_GOODS, 0),
    ];
    assert!(refusals(&mut sim, cmds).is_empty());
}

/// Adds what each nation paid for metal in the quarter that closed with `turn`.
fn pay_for_metal(sim: &Simulation, turn: i32, paid: &mut [i64]) {
    let period = sim.world().journal_archive.read_period(turn);
    let journal = period.expect("readable").expect("a closed quarter").journal;
    for r in journal.records() {
        if r.kind == TransferKind::MetalPurchase {
            let Account::BankReserve(nation) = r.payer else {
                panic!("a nation buys the metal");
            };
            paid[nation as usize] += r.amount;
        }
    }
}

/// Ten years of the sample world, run once: policy reviews publish no minting event (R4), bullion
/// rises only by what was bought or melted (4m Y4), a year's `spent_on_metal` is what left the
/// wallet for metal, and no coin is lost.
#[test]
fn ten_years_bring_no_minting_policy_and_account_for_every_metal_unit() {
    let mut sim = build();
    let mut seen = std::collections::BTreeSet::new();
    let mut paid = vec![0; sim.world().get::<Coinage>().nation_count()];
    let mut ever_paid = 0;
    for turn in 0..10 * 52 {
        for e in sim.step().expect("step").events {
            seen.insert(e.name().to_string());
        }
        assert_conserved(&sim, "each turn");
        if turn % 13 == 12 {
            pay_for_metal(&sim, turn, &mut paid);
        }
        if turn % 52 == 51 {
            assert_metal_identity(&sim, "each year");
            assert_eq!(sim.world().get::<Coinage>().spent_on_metal, paid);
            ever_paid += paid.iter().sum::<i64>();
            paid.fill(0);
        }
    }
    assert!(seen.contains("PolicyReviewed"));
    assert!(!seen.iter().any(|e| e.contains("MintingPolicy")));
    assert!(ever_paid > 0);
    assert_saved_and_loaded(&sim);
}
