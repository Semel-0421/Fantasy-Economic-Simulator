use crate::common;

use fes_core::io::{DotNetReader, DotNetWriter};
use fes_sim::agents::AgentTable;
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::{Component, NodeTable};
use fes_sim::{SimError, Simulation};

#[test]
fn a_live_saved_market_resumes_with_the_same_funds_and_titled_goods() {
    let mut live = common::build_sample(&["world.sized_start,1"]);
    for _ in 0..3 {
        live.step().unwrap();
    }
    let mut resumed = Simulation::load(
        (*live.context().services.database).clone(),
        (*live.context().services.map).clone(),
        &live.save(),
    )
    .unwrap();
    for _ in 0..4 {
        live.step().unwrap();
        resumed.step().unwrap();
        let left = live.world();
        let right = resumed.world();
        assert_eq!(
            Account::balances(left).collect::<Vec<_>>(),
            Account::balances(right).collect::<Vec<_>>()
        );
        let market = left.get::<MarketStore>();
        let other = right.get::<MarketStore>();
        for cell in 0..market.cell_count() {
            assert_eq!(
                market.quote_owned(cell, Account::Genesis, i32::MAX),
                other.quote_owned(cell, Account::Genesis, i32::MAX)
            );
        }
        assert!(right.journal.records().iter().all(
            |r| !matches!(r.payer, Account::Float(_)) && !matches!(r.payee, Account::Float(_))
        ));
        common::assert_conserved(&resumed, "resumed titled market");
    }
}

#[test]
fn pledged_units_keep_their_owner_and_intake_price_through_loss_and_reload() {
    let mut m = MarketStore::new(1, 1, 1);
    let owner = Account::Facility(0);
    let buyer = Account::Merchant(0);
    m.price[0] = 20;
    assert!(m.consign_owned(0, owner, 10));
    m.price[0] = 40;
    assert_eq!(m.collateral_value(0, owner, 10), 200);
    assert!(m.pledge(0, owner, 8, 7));
    assert!(!m.pledge(0, owner, 3, 8));
    assert_eq!(m.withdraw_owned(0, owner, 10), 2);
    // A lien, not a lock: the pledged units stay on sale.
    assert_eq!(m.quote_owned(0, buyer, 10)[0].units, 8);
    let (_, losses) = m.spoil_with_owners(0, 3);
    assert_eq!((losses[0].owner, losses[0].units), (owner, 3));
    let mut w = DotNetWriter::new(Vec::new());
    m.write(&mut w);
    let mut loaded = MarketStore::new(1, 1, 1);
    loaded
        .read(&mut DotNetReader::new(&w.into_inner()), m.version())
        .unwrap();
    assert_eq!(loaded.pledged_units(7), 5);
    assert!(!loaded.consume_pledge(7, 6));
    assert!(loaded.consume_pledge(7, 3));
    loaded.release_pledge(7);
    loaded.price[0] = 10;
    assert_eq!(loaded.collateral_value(0, owner, 2), 20);
    assert_eq!(loaded.owned_by(0, owner), 2);
    assert_eq!(loaded.sold_owned[0], 3);
}

/// Free lots beside another one of the same shelf, owner, price and kind of cost.
fn lots_left_apart(sim: &Simulation) -> usize {
    let mut known = Vec::new();
    let lots = sim.world().get::<MarketStore>().titled_lots();
    for (cell, lot) in lots.filter(|(_, lot)| lot.agency.is_none()) {
        let kind = lot.basis.map(|b| {
            let (group, tax) = (b.group.map(|g| g.0), b.tax.map(|t| t.group));
            (b.book_cost().is_some(), group, tax)
        });
        let terms = (lot.owner, lot.intake_price, lot.basis_currency, kind);
        known.push((cell, terms));
    }
    let lots = known.len();
    known.sort_unstable();
    known.dedup();
    lots - known.len()
}

#[test]
fn deliveries_left_apart_in_a_save_join_as_in_the_world_that_went_on() {
    let mut sim = common::build_sample(&["world.sized_start,1"]);
    sim.step().unwrap();
    let held = sim.world().get::<MarketStore>().pledges().count();
    assert_eq!((held, lots_left_apart(&sim)), (0, 0));

    let owner = Account::Facility(0);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[0] as usize;
    for units in [5, 6, 7] {
        assert!(markets.consign_owned(cell, owner, units));
    }
    let apart = lots_left_apart(&sim);
    assert!(apart >= 2);
    let mut resumed = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_eq!(lots_left_apart(&resumed), apart);
    resumed.step().unwrap();
    sim.step().unwrap();
    assert_eq!(lots_left_apart(&resumed), 0);
    assert!(resumed.save() == sim.save(), "the saves differ");
}

fn round_trip_market(market: &MarketStore) -> MarketStore {
    let mut writer = DotNetWriter::new(Vec::new());
    market.write(&mut writer);
    let bytes = writer.into_inner();
    let mut loaded = MarketStore::new(1, 2, 2);
    loaded
        .read(&mut DotNetReader::new(&bytes), market.version())
        .unwrap();
    assert_eq!(*market, loaded);
    loaded
}

#[test]
fn household_priority_fifo_withdrawal_and_save_preserve_title() {
    let mut market = MarketStore::new(1, 2, 2);
    let a = Account::Facility(0);
    let b = Account::Facility(1);
    let h = Account::Households(0);
    let buyer = Account::Merchant(2);
    assert!(market.consign_owned(0, a, 3));
    assert!(market.consign_owned(0, h, 2));
    assert!(market.consign_owned(0, b, 4));
    assert!(market.consign_owned(1, b, 7));
    assert_eq!(
        (market.stock[0], market.supply[0], market.consigned[0]),
        (0, 0, 0)
    );
    let fills = market.quote_owned(0, buyer, 4);
    assert_eq!(
        fills.iter().map(|f| (f.owner, f.units)).collect::<Vec<_>>(),
        [(h, 2), (a, 2)]
    );
    assert!(market.consume_owned(0, &fills));
    assert!(!market.consume_owned(0, &fills));
    assert_eq!(market.owned_units(0), 5);
    assert_eq!(market.owned_units(1), 7);
    assert_eq!(market.quote_owned(0, a, 3)[0].owner, b);
    let mut loaded = round_trip_market(&market);
    assert_eq!(loaded.withdraw_owned(0, b, 20), 4);
    assert_eq!(loaded.owned_by(0, a), 1);
    assert_eq!(loaded.owned_by(0, b), 0);
}

#[test]
fn decay_remainders_follow_arrival_across_owners() {
    let mut market = MarketStore::new(1, 1, 1);
    for f in 0..3 {
        assert!(market.consign_owned(0, Account::Facility(f), 1));
    }
    market.stock[0] = 2;
    let (household, lost) = market.spoil_with_owners(0, 2);
    assert_eq!(household, 0);
    assert_eq!(
        lost.iter().map(|f| (f.owner, f.units)).collect::<Vec<_>>(),
        [(Account::Facility(0), 1), (Account::Facility(1), 1)]
    );
    assert_eq!(market.owned_by(0, Account::Facility(2)), 1);
    assert_eq!(market.stock[0], 2);
}

#[test]
fn failed_allocations_preserve_all_lots_and_price_signals() {
    let mut market = MarketStore::new(1, 1, 1);
    assert!(market.consign_owned(0, Account::Facility(0), i32::MAX));
    let snapshot = market.clone();
    assert!(!market.consign_owned(0, Account::Facility(1), 1));
    assert!(!market.consign_owned(1, Account::Facility(1), 1));
    assert!(!market.consign_owned(0, Account::Float(0), 1));
    let quote = market.quote_owned(0, Account::Player(0), 1);
    let first = quote[0];
    assert!(!market.consume_owned(0, &[first, first]));
    assert!(!market.consume_owned(1, &quote));
    let mut other = first;
    other.owner = Account::Facility(1);
    assert!(!market.consume_owned(0, &[other]));
    assert_eq!(market, snapshot);
    assert_eq!(
        market.withdraw_owned(0, Account::Facility(0), i32::MAX),
        i32::MAX
    );
    assert_eq!(market.sold_owned[0], 0);
    assert!(market.quote_owned(0, Account::Merchant(0), 1).is_empty());
}

#[test]
fn rejects_corrupt_lots_and_loads_old_stock_without_inventing_owners() {
    let mut market = MarketStore::new(1, 1, 1);
    market.stock[0] = 9;
    market.consigned[0] = 3;
    assert!(market.consign_owned(0, Account::Facility(0), 5));
    let mut writer = DotNetWriter::new(Vec::new());
    market.write(&mut writer);
    let original = writer.into_inner();
    let end = original.len() - 27; // The intake price, unknown basis tag, no agency, no receipt tag, empty holds, pledges and sovereign fills, and the quarter's first arrival follow the original lot fields.
    for (offset, bytes) in [
        (end - 17, u64::MAX.to_le_bytes().to_vec()),
        (end - 9, vec![8]),
        (end - 8, (-1_i32).to_le_bytes().to_vec()),
        (end - 4, 0_i32.to_le_bytes().to_vec()),
        (end + 4, vec![3]),
    ] {
        let mut corrupt = original.clone();
        corrupt[offset..offset + bytes.len()].copy_from_slice(&bytes);
        assert!(market
            .read(&mut DotNetReader::new(&corrupt), market.version())
            .is_err());
    }
    // Version 4 ends immediately after the weekly demand column.
    let v4 = &original[..end - (16 + 12 + 8 + 17)];
    market.read(&mut DotNetReader::new(v4), 4).unwrap();
    assert_eq!((market.stock[0], market.consigned[0]), (9, 3));
    assert_eq!(market.owned_units(0), 0);
    assert_eq!((market.deposited_owned[0], market.sold_owned[0]), (0, 0));
}

#[test]
fn save_validates_the_actual_merchant_and_currency_of_its_lot() {
    let mut sim = common::build_sample(&[]);
    let db = (*sim.context().services.database).clone();
    let map = (*sim.context().services.map).clone();
    let market = sim.world().get::<MarketStore>();
    let nodes = sim.context().services.get::<NodeTable>();
    let agents = sim.world().get::<AgentTable>();
    let home = agents.home[0] as usize;
    let cell = market.market_cell_start[home] as usize;
    assert!(market.market_cell_count[home] > 0);
    let foreign = (0..nodes.count())
        .find(|&node| {
            nodes.continent[node] != nodes.continent[home] && market.market_cell_count[node] > 0
        })
        .map(|node| market.market_cell_start[node] as usize)
        .expect("a market using the other currency");
    let seller = Account::Merchant(0);
    let invalid = Account::Merchant(agents.count() as i32);
    assert!(sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, seller, 3));
    let loaded = Simulation::load(db.clone(), map.clone(), &sim.save())
        .expect("real owner in local currency");
    assert_eq!(
        loaded.world().get::<MarketStore>().owned_by(cell, seller),
        3
    );
    for (target, owner) in [(foreign, seller), (cell, invalid)] {
        assert!(sim
            .context_mut()
            .world
            .get_mut::<MarketStore>()
            .consign_owned(target, owner, 1));
        let loaded = Simulation::load(db.clone(), map.clone(), &sim.save());
        if owner == seller {
            let loaded = loaded.expect("real owner in foreign currency");
            let shelf = loaded.world().get::<MarketStore>();
            assert_eq!(shelf.owned_by(target, seller), 1);
            assert!(shelf
                .quote_owned(target, Account::Genesis, i32::MAX)
                .iter()
                .all(|fill| fill.owner != seller));
        } else {
            assert!(
                matches!(loaded, Err(SimError::Invalid(reason)) if reason.contains("market lot owner"))
            );
        }
        assert_eq!(
            sim.context_mut()
                .world
                .get_mut::<MarketStore>()
                .withdraw_owned(target, owner, 1),
            1
        );
    }
}

/// A facility that produces always has output on the shelf: it fails with it (DEC-051). An NPC's
/// lots stay in its name, a player's go back into the warehouse (DEC-052).
#[test]
fn a_facility_with_unsold_output_goes_bankrupt() {
    use fes_sim::agents::{
        cargo::warehouse_holder,
        facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER},
        production::bankruptcy::go_bankrupt,
        AuctionTable, CargoTable, FacilityTable, GroupTable,
    };
    for (owner, successor) in [(OWNER_PLAYER, OWNER_BANK), (OWNER_NPC, OWNER_NPC)] {
        let mut sim = common::build_sample(&[]);
        let f = 0;
        let world = &mut sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        (facilities.owner[f], facilities.cash[f]) = (owner, -5);
        let group = facilities.group[f];
        if owner == OWNER_NPC {
            world.get_mut::<GroupTable>().cash[group as usize] = 1_000_000;
        }
        let seller = Account::Facility(f as i32);
        assert!(world.get_mut::<MarketStore>().consign_owned(0, seller, 2));
        let (gap, lots) = (common::coin_gap(&sim), sim.world().get::<MarketStore>());
        let lots: Vec<_> = lots.titled_lots().collect();

        go_bankrupt(sim.context_mut(), f);

        let world = sim.world();
        let facilities = world.get::<FacilityTable>();
        assert_eq!(facilities.owner[f], successor);
        assert_eq!(facilities.cash[f] > 0, owner == OWNER_NPC);
        let auctioned = usize::from(owner == OWNER_PLAYER);
        assert_eq!(world.get::<AuctionTable>().count(), auctioned);
        let kept: Vec<_> = world.get::<MarketStore>().titled_lots().collect();
        let returned = world
            .get::<CargoTable>()
            .collect(warehouse_holder(f as i32));
        let units: i32 = returned.iter().map(|&(_, units)| units).sum();
        if owner == OWNER_NPC {
            assert_eq!((kept, units), (lots, 0));
        } else {
            assert_eq!((kept, units), (Vec::new(), 2));
        }
        assert_eq!(common::coin_gap(&sim), gap);
    }
}
