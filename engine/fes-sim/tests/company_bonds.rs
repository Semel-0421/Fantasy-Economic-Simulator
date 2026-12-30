//! Settlement of a founded company's bonds at its end (NC11).
use crate::common::build_sample;
use crate::common::companies::{families, plant, Plant};
use crate::common::credibility::records_since;
use crate::common::metals::set_turn;
use fes_sim::agents::companies::CompanyState::Bankrupt;
use fes_sim::agents::credit_system::BondDefaulted;
use fes_sim::agents::{BillRoom, BondTable, CreditStats, GroupTable};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{bond_evidence_agrees, stand};
use fes_sim::{Simulation, TurnPipeline};

fn settle(cash: i64) -> (Simulation, i32, i32, i32) {
    let mut sim = build_sample(&[]);
    let family = families(&sim).next().expect("a family");
    let node = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(
        &mut sim,
        node,
        Plant {
            cash,
            ..Plant::default()
        },
    );
    let world = &mut sim.context_mut().world;
    stand(world, group, (Bankrupt, false));
    let bonds = world.get_mut::<BondTable>();
    let first = bonds.push_holding(group, !family, 250);
    bonds.interest[first] = 50;
    bonds.add(family, node, 17);
    bonds.add(group, node, 100);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    (sim, group, family, node)
}

#[test]
fn bonds_share_what_is_left_by_face_and_interest() {
    // Two coins give equal remainders, so the first row takes the spare coin.
    for (cash, interest, first, second) in [(2, 2, 0, 0), (200, 50, 100, 50), (400, 50, 250, 100)] {
        let (sim, group, family, node) = settle(cash);
        let records = records_since(&sim, 0);
        let paid = |holder, kind| {
            records
                .iter()
                .filter(|r| r.0 == Account::Group(group) && r.1 == holder && r.3 == kind)
                .map(|r| r.2)
                .sum::<i64>()
        };
        assert_eq!(
            paid(Account::Group(family), TransferKind::Interest),
            interest
        );
        assert_eq!(
            paid(Account::Group(family), TransferKind::BondRedeem),
            first
        );
        assert_eq!(
            paid(Account::Households(node), TransferKind::BondRedeem),
            second
        );
        let stats = sim.context().services.get::<CreditStats>();
        assert_eq!(stats.bonds_paid, cash);
        assert_eq!(stats.bonds_lost, 350 - first - second);
        assert_eq!(stats.defaults, i64::from(cash < 400));
        let bonds = sim.world().get::<BondTable>();
        assert!(!bonds.issuer.contains(&group));
        assert!((0..bonds.count()).any(|i| bonds.issuer[i] == family && bonds.face[i] == 17));
    }
}

#[test]
fn unpaid_bonds_default_once_and_the_quarter_adds_up() {
    let (mut sim, group, _, _) = settle(200);
    assert_eq!(sim.world().get::<BillRoom>().defaults_of(group), 1);
    let events = sim
        .context()
        .events
        .turn_log()
        .iter()
        .filter_map(|e| e.as_ref().as_any().downcast_ref::<BondDefaulted>())
        .map(|e| e.group)
        .collect::<Vec<_>>();
    assert_eq!(events, [group]);
    set_turn(&mut sim, 12);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    assert!(bond_evidence_agrees(sim.world()));
    assert_eq!(sim.world().get::<BillRoom>().defaults_of(group), 1);
}
