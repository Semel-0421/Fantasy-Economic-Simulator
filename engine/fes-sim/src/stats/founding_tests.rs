use super::{journal_tests::fixture, transfer, Account, TransferKind};
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::money_ledger::{family_at, family_at_node, group_payment_capacity};
use crate::agents::GroupTable;
use crate::world::NodeTable;

#[test]
fn company_founding_includes_its_acquired_facility_only_after_apply() {
    use crate::agents::asset_prices::{asking_price, facility_value};
    use crate::agents::facilities::OWNER_NPC;
    use crate::agents::{FacilityTable, PlayerState};
    use crate::commands::facility::{player_company, BuyFacility, FoundCompany};
    use crate::commands::{support::refs, Command, CommandResult};
    use fes_core::GuidanceAxis;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let facilities = ctx.world.get::<FacilityTable>();
    let db = &ctx.services.database;
    let facility = (0..facilities.count())
        .find(|&f| {
            facilities.owner[f] == OWNER_NPC
                && facilities.level[f] > 0
                && facilities.cash[f] > 0
                && !db.facilities[facilities.def_index[f] as usize].state_owned
        })
        .unwrap();
    let node = facilities.node[facility];
    let operating_cash = facilities.cash[facility];
    let basis = facility_value(db, facilities, facility);
    let price = asking_price(&ctx.world, refs(ctx), facility);
    let continent = ctx.services.get::<NodeTable>().continent[node as usize] as usize;
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    let stake = 17;
    player.coins[continent] = price + stake;
    let axis = GuidanceAxis::Trade as u8;
    let buy = BuyFacility {
        facility: facility as i32,
        price,
        axis,
    };
    assert_eq!(buy.validate(ctx), CommandResult::Ok);
    buy.apply(ctx);

    let found = FoundCompany {
        headquarters: node,
        focus: axis,
        cost: stake,
    };
    let before = ctx.world.group_statements.clone();
    assert_eq!(sim.preview_queued(&found).error, None);
    assert_eq!(sim.world().group_statements, before);
    let ctx = sim.context_mut();
    assert_eq!(found.validate(ctx), CommandResult::Ok);
    found.apply(ctx);
    let company = player_company(ctx.world.get::<GroupTable>());
    assert!(company >= 0);
    assert_eq!(ctx.world.get::<FacilityTable>().group[facility], company);
    let opening = ctx
        .world
        .group_statements
        .latest(company as usize, false, 0, 0)
        .unwrap();
    assert_eq!(
        opening.income.cash_received.get(&TransferKind::ShareIssue),
        Some(&stake)
    );
    assert_eq!(opening.cash_flow.financing, stake);
    assert_eq!(opening.balance.cash, stake + operating_cash);
    assert_eq!(opening.balance.facilities, Some(basis));
}

#[test]
fn runtime_family_retains_its_private_funded_opening_after_reload() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let node = (0..nodes.count() as i32)
        .find(|&n| group_payment_capacity(world, -1, n) > 0)
        .expect("a locality with household funds");
    // The fixture already seeds families. Relocate any incumbent to exercise a new founding.
    while let existing @ 0.. = family_at_node(world, node) {
        world.get_mut::<GroupTable>().node[existing as usize] = (node + 1) % nodes.count() as i32;
    }
    let mut config = ctx.services.database.config.clone();
    let requested = group_payment_capacity(world, -1, node) + 1;
    config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize] = requested;
    let family = family_at(world, &config, node);
    let id = family as usize;
    let paid = world.get::<GroupTable>().cash[id];
    assert!(paid > 0 && paid < requested);
    let opening = world
        .group_statements
        .latest(id, false, 0, 0)
        .unwrap()
        .clone();
    assert_eq!((opening.year, opening.quarter), (0, 0));
    assert_eq!(opening.balance.cash, paid);
    assert_eq!(opening.cash_flow.financing, paid);
    assert!(world
        .group_statements
        .latest_public(id, false, 0, 0)
        .is_none());

    assert_eq!(
        transfer(
            world,
            Account::Group(family),
            Account::Households(node),
            1,
            TransferKind::Transfer
        ),
        1
    );
    assert_eq!(family_at(world, &config, node), family);
    assert_eq!(world.get::<GroupTable>().cash[id], paid - 1);
    assert_eq!(
        world.group_statements.latest(id, false, 0, 0),
        Some(&opening)
    );

    let services = &sim.context().services;
    let resumed = crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let history = &resumed.world().group_statements;
    assert_eq!(history.latest(id, false, 0, 0), Some(&opening));
    assert!(history.latest_public(id, false, 0, 0).is_none());
}
