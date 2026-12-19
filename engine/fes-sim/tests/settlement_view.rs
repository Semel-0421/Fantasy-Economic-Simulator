//! The settlement view (V44 Plan A Task 9): places where the player stands and each action's lock.
use crate::common;

use common::build_sample;
use fes_core::GuidanceAxis;
use fes_sim::agents::asset_prices::asking_price;
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::bank::BankTransfer;
use fes_sim::commands::facility::BuyFacility;
use fes_sim::commands::places::{BuyPlot, JoinGuild, SellPlot};
use fes_sim::commands::support::refs;
use fes_sim::views::{settlement, PlaceAction, SettlementView};
use fes_sim::world::NodeTable;
use fes_sim::{Command, RejectCode, Simulation};

fn place(sim: &mut Simulation, node: i32, coins: i64) {
    let p = sim.context_mut().world.get_mut::<PlayerState>();
    p.node = node;
    p.travel_destination = -1;
    p.coins.iter_mut().for_each(|c| *c = coins);
}

fn node_count(sim: &Simulation) -> i32 {
    sim.context().services.get::<NodeTable>().count() as i32
}

fn view(sim: &Simulation) -> SettlementView {
    settlement(sim).expect("at a node")
}

/// The id after `prefix:` in a place key.
fn id(key: &str, prefix: &str) -> i32 {
    key.strip_prefix(prefix).unwrap().parse().unwrap()
}

fn command(sim: &Simulation, action: PlaceAction, key: &str) -> Box<dyn Command> {
    match action {
        PlaceAction::Deposit => Box::new(BankTransfer { amount: 1 }),
        PlaceAction::Withdraw => Box::new(BankTransfer { amount: -1 }),
        PlaceAction::BuyFacility => {
            let f = id(key, "facility:");
            let ctx = sim.context();
            Box::new(BuyFacility {
                facility: f,
                price: asking_price(&ctx.world, refs(ctx), f as usize),
                axis: GuidanceAxis::Industry as u8,
            })
        }
        PlaceAction::JoinGuild => Box::new(JoinGuild {
            guild: id(key, "guild:"),
        }),
        PlaceAction::BuyPlot => Box::new(BuyPlot),
        PlaceAction::SellPlot => Box::new(SellPlot),
    }
}

#[test]
fn branch_absent_and_present() {
    let mut sim = build_sample(&[]);
    let mut seen = (false, false);
    for node in 0..node_count(&sim) {
        place(&mut sim, node, 100);
        let v = view(&sim);
        let banks = v
            .places
            .iter()
            .filter(|p| p.key.starts_with("bank:"))
            .count();
        assert_eq!(banks, usize::from(v.bank_branch.is_some()));
        if v.bank_branch.is_some() {
            seen.0 = true;
        } else {
            seen.1 = true;
        }
    }
    assert_eq!(
        seen,
        (true, true),
        "the sample has nodes with and without a branch"
    );
}

fn assert_locks_match_validators(sim: &Simulation, node: i32) {
    for entry in view(sim).places {
        for (action, code) in entry.actions {
            let cmd = command(sim, action, &entry.key);
            let expected = cmd.validate(sim.context()).reject().map(|r| r.code);
            assert_eq!(code, expected, "{} {action:?} at node {node}", entry.key);
        }
    }
}

#[test]
fn locks_match_validators() {
    let mut sim = build_sample(&[]);
    for node in 0..node_count(&sim) {
        for coins in [0, 1_000_000] {
            place(&mut sim, node, coins);
            assert_locks_match_validators(&sim, node);
        }
    }
}

#[test]
fn facility_purchase_lock() {
    let mut sim = build_sample(&[]);
    let (node, f, price) = (0..node_count(&sim))
        .find_map(|node| {
            place(&mut sim, node, 1_000_000_000);
            let open = view(&sim).places.into_iter().find(|p| {
                p.actions
                    .iter()
                    .any(|&(a, code)| a == PlaceAction::BuyFacility && code.is_none())
            })?;
            let f = id(&open.key, "facility:");
            let ctx = sim.context();
            Some((node, f, asking_price(&ctx.world, refs(ctx), f as usize)))
        })
        .expect("a facility the player can buy");
    assert!(price > 0);
    place(&mut sim, node, price - 1);
    let key = format!("facility:{f}");
    let entry = view(&sim)
        .places
        .into_iter()
        .find(|p| p.key == key)
        .unwrap();
    assert_eq!(
        entry.actions,
        vec![(PlaceAction::BuyFacility, Some(RejectCode::NoFunds))]
    );
    let node_of = sim.world().get::<FacilityTable>().node[f as usize];
    assert_eq!(node_of, node);
}

#[test]
fn travelling_player_gets_remote_node() {
    let mut sim = build_sample(&[]);
    place(&mut sim, 0, 100);
    sim.context_mut()
        .world
        .get_mut::<PlayerState>()
        .travel_destination = 1;
    let refused = settlement(&sim).expect_err("travelling");
    assert_eq!(refused.code, RejectCode::RemoteNode);
}

#[test]
fn view_is_read_only() {
    let mut sim = build_sample(&[]);
    place(&mut sim, 0, 1_000_000);
    let before = sim.save();
    view(&sim);
    assert_eq!(sim.save(), before);
}
