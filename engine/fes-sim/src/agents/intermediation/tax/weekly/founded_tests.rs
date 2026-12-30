//! The tax on the profit of a founded company that is open, winds up or is bankrupt.
use super::tests::{assess_at_opening, enter, fixture, open, settle};
use super::*;
use crate::agents::companies::freeze::{self, Looked};
use crate::agents::companies::{Companies, CompanyState};
use crate::agents::{BankState, GroupTable};
use crate::testing::companies::stand;
use CompanyState::{Bankrupt, Open, WindingUp};

/// What the state has got, what the company has left and what it owes of a kind.
type Accounts = (i64, i64, Vec<(DebtKind, i64)>);

fn accounts(world: &WorldState, reserve: i64) -> Accounts {
    let debts = world.get::<ContractTable>().intermediation.debts.iter();
    (
        world.get::<BankState>().reserve[0] - reserve,
        world.get::<GroupTable>().cash[0],
        debts.map(|debt| (debt.kind, debt.outstanding)).collect(),
    )
}

/// A profit of 100 in the last week of a quarter; the company stands so from then on.
fn play(at_the_week: CompanyState, at_the_opening: CompanyState) -> [Accounts; 2] {
    let (mut world, nodes) = fixture(200);
    world.add(Companies::default()).expect("a book");
    stand(&mut world, 0, (at_the_week, false));
    let reserve = world.get::<BankState>().reserve[0];
    let period = open(&mut world, 0, 0, 200);
    enter(&mut world, period, 12, 100);
    settle(&mut world, &nodes);
    freeze::check(&world, Looked::default());
    let in_advance = accounts(&world, reserve);
    stand(&mut world, 0, (at_the_opening, false));
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    freeze::check(&world, Looked::default());
    [in_advance, accounts(&world, reserve)]
}

#[test]
fn only_a_bankrupt_company_pays_no_tax_in_advance_and_owes_it_at_the_opening() {
    for state in [Open, WindingUp] {
        let paid = (20, 180, Vec::new());
        assert_eq!(play(state, state), [paid.clone(), paid], "{state:?}");
    }
    let [in_advance, at_the_opening] = play(Bankrupt, Bankrupt);
    assert_eq!(in_advance, (0, 200, Vec::new()));
    assert_eq!(at_the_opening, (0, 200, vec![(DebtKind::Tax, 20)]));
}
