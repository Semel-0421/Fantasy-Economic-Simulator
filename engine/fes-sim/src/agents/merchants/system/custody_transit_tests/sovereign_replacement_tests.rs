//! Plan 4m Task 3A: a raided cargo's replacement is bought through the lot book's closed `quote`
//! (`job_freight/replacement.rs`), so it never buys a noble's or a nation's lot.
use super::super::carriage_tests::sovereign_route_tests::sovereigns_near;
use super::DispatchRig;
use crate::agents::intermediation::{CarriageIntake, RiskTerms};
use crate::agents::ContractTable;
use crate::economy::markets::consign_sovereign;
use crate::economy::MarketStore;
use crate::stats::Account;

/// The raided cargo's loss, and the units sold by each of `owners` over the run, as
/// (units, value).
struct Outcome {
    ordered: Option<i32>,
    sold: Vec<(i64, i64)>,
}

/// Signs `units` from the origin and runs eight weeks with the origin's cell of the good holding
/// `sovereign` units of a noble and of a nation each and `ordinary` units of the origin's
/// households, all at 9.
fn raided_run(units: i32, sovereign: i32, ordinary: i32) -> (DispatchRig, usize, Outcome) {
    let mut rig = DispatchRig::new();
    let (destination, good) = rig.destinations[0];
    let origin = rig.origin;
    let ctx = rig.sim.context_mut();
    let (noble, crown) = sovereigns_near(ctx, origin as usize);
    let markets = ctx.world.get_mut::<MarketStore>();
    let source = markets.try_find_cell(origin as usize, good).unwrap();
    let destination_cell = markets.try_find_cell(destination as usize, good).unwrap();
    markets.lots = Default::default();
    markets.price[source] = 9;
    markets.price[destination_cell] = 12;
    let households = Account::Households(origin);
    if ordinary > 0 {
        assert!(markets.consign_owned(source, households, ordinary));
    }
    for owner in [noble, crown].into_iter().filter(|_| sovereign > 0) {
        assert!(consign_sovereign(ctx, source, owner, sovereign, 9));
    }
    let id = rig.sign_with(
        0,
        units,
        50,
        CarriageIntake::MarketShelf,
        RiskTerms {
            replacement_weeks: 4,
            weekly_penalty_permille: 500,
            ..RiskTerms::default()
        },
    );
    for week in 0..=7 {
        rig.run(week);
    }
    let world = rig.sim.world();
    let terms = &world.get::<ContractTable>().intermediation.carriage[&id];
    let sold = [noble, crown, households]
        .map(|owner| {
            world
                .journal
                .goods()
                .iter()
                .filter(|g| g.seller == owner)
                .fold((0, 0), |(q, v), g| (q + g.qty, v + g.value))
        })
        .to_vec();
    let ordered = terms.replacement.as_ref().map(|extra| extra.ordered_units);
    (rig, source, Outcome { ordered, sold })
}

#[test]
fn raid_replacement_never_buys_a_sovereign_lot() {
    // With ordinary stock the same run orders a replacement of what the raid took.
    let (_, _, plain) = raided_run(100, 0, 100);
    let lost = plain.ordered.expect("the raid's loss is replaced");
    assert!(lost > 0);

    let (rig, source, only) = raided_run(100, 50, 0);
    assert_eq!(only.ordered, None, "nothing to replace from");
    assert_eq!(only.sold, [(0, 0); 3]);
    let markets = rig.sim.world().get::<MarketStore>();
    assert_eq!(
        (markets.owned_units(source), markets.shelf_units(source)),
        (0, 100)
    );

    let (rig, source, mixed) = raided_run(100, 1, lost);
    assert_eq!(mixed.ordered, Some(lost));
    let value = i64::from(lost) * 9;
    assert_eq!(mixed.sold, [(0, 0), (0, 0), (i64::from(lost), value)]);
    let markets = rig.sim.world().get::<MarketStore>();
    assert_eq!(
        (markets.owned_units(source), markets.shelf_units(source)),
        (0, 2)
    );
    assert!(markets.sovereign_fills().is_empty());
}
