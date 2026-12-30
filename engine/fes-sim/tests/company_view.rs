//! What the front end is told of a founded company (founding design NC17).
use crate::common::build_sample;
use crate::common::companies::{families, merchants, plant, Plant};
use fes_sim::agents::companies::{CompanyKind, CompanyState};
use fes_sim::agents::intermediation::partnership::Liability::{Limited, Unlimited};
use fes_sim::agents::GroupTable;
use fes_sim::stats::Account;
use fes_sim::testing::companies::set_state;
use fes_sim::views::{CompanyView, OwnerView};
use fes_sim::Simulation;

/// A company of a house, a family and a merchant at the seat of the family; its group and owners.
fn shared(sim: &mut Simulation, stakes: [i64; 3]) -> (i32, [Account; 3]) {
    let family = families(sim).next().expect("a family");
    let merchant = merchants(sim).next().expect("a merchant");
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let owners = [
        Account::Noble(seat),
        Account::Group(family),
        Account::Merchant(merchant),
    ];
    let liability = [Limited, Unlimited, Limited];
    let members = (0..3).map(|at| (owners[at], stakes[at], liability[at]));
    let company = Plant {
        kind: CompanyKind::LimitedPartnership,
        members: members.collect(),
        ..Plant::default()
    };
    (plant(sim, seat, company), owners)
}

#[test]
fn the_view_shows_owners_with_parts_that_add_up() {
    let mut sim = build_sample(&[]);
    let stakes = [100, 100, 100];
    let (company, holders) = shared(&mut sim, stakes);
    let view = CompanyView::of(sim.context(), company).expect("a founded company");
    let parts = [334, 333, 333];
    let owners = (0..3).map(|at| OwnerView {
        holder: holders[at],
        amount: stakes[at],
        permille: parts[at],
    });
    let expected = CompanyView {
        node: sim.world().get::<GroupTable>().node[company as usize],
        kind: CompanyKind::LimitedPartnership,
        state: CompanyState::Open,
        owners: owners.collect(),
        price: None,
    };
    assert_eq!(view, expected);

    for state in [CompanyState::WindingUp, CompanyState::Bankrupt] {
        set_state(&mut sim.context_mut().world, company, state, 1);
        let view = CompanyView::of(sim.context(), company).expect("until it ends");
        assert_eq!((view.state, view.owners), (state, expected.owners.clone()));
    }
    let family = families(&sim).next().expect("a family");
    assert_eq!(CompanyView::of(sim.context(), family), None);
}

#[test]
fn the_view_shows_the_company_of_a_house_a_family_and_a_merchant() {
    let mut sim = build_sample(&[]);
    let (company, holders) = shared(&mut sim, [500, 300, 200]);
    let of = |holder| CompanyView::company_of(sim.context(), holder);
    assert_eq!(holders.map(of), [Some(company); 3]);
    let family = families(&sim).nth(1).expect("another family");
    let merchant = merchants(&sim).nth(1).expect("another merchant");
    for other in [Account::Group(family), Account::Merchant(merchant)] {
        assert_eq!(of(other), None);
    }
}
