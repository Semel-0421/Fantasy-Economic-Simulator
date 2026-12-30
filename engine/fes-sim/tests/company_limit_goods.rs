//! Stock of a stopped company before and at its sale limit (NC26).
use crate::common::companies::{families, merchants, plant, Plant};
use crate::common::metals::set_turn;
use crate::common::{build, build_sample, clear_market_cell, written_roads_config};
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::companies::CompanyState::{Bankrupt, WindingUp};
use fes_sim::agents::{AgentTable, CargoTable, GroupTable, HouseholdSpendingSystem};
use fes_sim::economy::markets::InventoryBasis;
use fes_sim::economy::{MarketStore, PricingSystem};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::stand;
use fes_sim::world::node_currency;
use fes_sim::{Simulation, System, TurnPipeline};

fn week(sim: &mut Simulation) {
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .expect("a week");
}

#[test]
fn goods_in_another_currency_are_settled_there() {
    let mut sim = build(
        &written_roads_config(&["bank.exchange_fee_permille,30"]),
        42,
    );
    let markets = sim.world().get::<MarketStore>();
    let nodes = sim.context().services.get();
    let home = (0..markets.market_count())
        .find(|&i| markets.market_cell_count[i] > 0)
        .unwrap() as i32;
    let abroad: Vec<_> = (0..markets.market_count())
        .filter(|&i| {
            markets.market_cell_count[i] > 0
                && node_currency(nodes, i as i32) != node_currency(nodes, home)
        })
        .collect();
    let group = plant(&mut sim, home, Plant::default());
    let seller = Account::Group(group);
    let row = merchants(&sim).next().expect("a carrier");
    let world = &mut sim.context_mut().world;
    stand(world, group, (Bankrupt, false));
    let markets = world.get_mut::<MarketStore>();
    for &place in &abroad {
        let start = markets.market_cell_start[place] as usize;
        for cell in start..start + markets.market_cell_count[place] as usize {
            clear_market_cell(markets, cell);
            assert!(markets.consign_owned(cell, seller, 100));
        }
    }
    let place = abroad[0];
    let cell = markets.market_cell_start[place] as usize;
    let good = markets.cell_good[cell];
    let agents = world.get_mut::<AgentTable>();
    agents.node[row as usize] = place as i32;
    agents.destination[row as usize] = -1;
    let holder = merchant_holder(row);
    let cargo = world.get_mut::<CargoTable>();
    cargo.change(holder, good, 1);
    let lot = cargo.take_with_basis(holder, good, 1)[0];
    cargo.add_titled_lot(holder, good, seller, None, lot);
    week(&mut sim);
    assert_eq!(sim.world().get::<MarketStore>().owned_by(cell, seller), 101);
    PricingSystem::default()
        .execute(sim.context_mut())
        .expect("pricing");
    HouseholdSpendingSystem
        .execute(sim.context_mut())
        .expect("spending");
    assert!(sim
        .world()
        .journal
        .records()
        .iter()
        .any(|r| r.payer == seller && r.kind == TransferKind::FxFee && r.amount > 0));
    week(&mut sim);
}

#[test]
fn only_the_pledged_part_and_the_contract_load_wait() {
    for state in [Bankrupt, WindingUp] {
        let mut sim = build_sample(&[]);
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let group = plant(&mut sim, seat, Plant::default());
        let owner = Account::Group(group);
        let row = merchants(&sim).next().expect("a carrier");
        let holder = merchant_holder(row);
        let world = &mut sim.context_mut().world;
        stand(world, group, (state, false));
        let agents = world.get_mut::<AgentTable>();
        agents.node[row as usize] = seat;
        agents.destination[row as usize] = -1;
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.market_cell_start[seat as usize] as usize;
        let good = markets.cell_good[cell];
        clear_market_cell(markets, cell);
        markets.price[cell] = 30;
        let basis = InventoryBasis {
            book: 71,
            group: None,
            tax: None,
        };
        assert!(markets.consign_owned_with_basis(cell, owner, 7, basis));
        assert!(markets.pledge(cell, owner, 2, 123));
        let cargo = world.get_mut::<CargoTable>();
        let cost = InventoryBasis {
            book: 59,
            group: None,
            tax: None,
        };
        cargo.add_with_basis(holder, good, 3, Some(cost));
        let lot = cargo.take_with_basis(holder, good, 3)[0];
        cargo.add_titled_lot(holder, good, owner, None, lot);
        cargo.add_titled_lot(holder, good, owner, Some(97), lot);
        set_turn(&mut sim, 156);
        week(&mut sim);
        let markets = sim.world().get::<MarketStore>();
        let lots = markets
            .titled_lots()
            .filter(|&(c, _)| c == cell)
            .map(|(_, lot)| (lot.owner, lot.units, lot.basis.expect("the cost").book))
            .collect::<Vec<_>>();
        assert!(lots.contains(&(owner, 2, 21)), "{lots:?}");
        assert!(
            lots.contains(&(Account::Households(seat), 5, 50)),
            "{lots:?}"
        );
        assert!(
            lots.contains(&(Account::Households(seat), 3, 59)),
            "{lots:?}"
        );
        assert_eq!(markets.pledged_units(123), 2);
        let left = sim
            .world()
            .get::<CargoTable>()
            .basis_lots()
            .filter(|(_, _, lot)| lot.title() == Some(owner))
            .map(|(_, _, lot)| (lot.contract_id(), lot.units, lot.basis))
            .collect::<Vec<_>>();
        assert_eq!(left, [(Some(97), 3, Some(cost))]);
        sim.context_mut()
            .world
            .get_mut::<MarketStore>()
            .release_pledge(123);
        week(&mut sim);
        assert!(!sim
            .world()
            .get::<MarketStore>()
            .titled_lots()
            .any(|(_, lot)| lot.owner == owner));
    }
}

#[test]
fn a_full_shelf_passes_the_free_load_without_losing_its_cost() {
    let mut sim = build_sample(&[]);
    let family = families(&sim).next().unwrap();
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(&mut sim, seat, Plant::default());
    let carrier = merchants(&sim).next().unwrap();
    let holder = merchant_holder(carrier);
    let world = &mut sim.context_mut().world;
    stand(world, group, (Bankrupt, false));
    let agents = world.get_mut::<AgentTable>();
    agents.node[carrier as usize] = seat;
    agents.destination[carrier as usize] = -1;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[seat as usize] as usize;
    let good = markets.cell_good[cell];
    clear_market_cell(markets, cell);
    let homes = Account::Households(seat);
    assert!(markets.consign_owned(cell, homes, markets.consign_room(cell)));
    assert_eq!(markets.consign_room(cell), 0);
    let cargo = world.get_mut::<CargoTable>();
    let basis = InventoryBasis {
        book: 59,
        group: None,
        tax: None,
    };
    cargo.add_with_basis(holder, good, 3, Some(basis));
    let lot = cargo.take_with_basis(holder, good, 3)[0];
    cargo.add_titled_lot(holder, good, Account::Group(group), None, lot);
    set_turn(&mut sim, 155);
    week(&mut sim);
    let titled = |sim: &Simulation, owner| {
        sim.world()
            .get::<CargoTable>()
            .basis_lots()
            .filter(|(at, id, lot)| *at == holder && *id == good && lot.title() == Some(owner))
            .map(|(_, _, lot)| (lot.units, lot.basis))
            .collect::<Vec<_>>()
    };
    assert_eq!(titled(&sim, Account::Group(group)), [(3, Some(basis))]);
    week(&mut sim);
    assert_eq!(titled(&sim, homes), [(3, Some(basis))]);
    assert!(titled(&sim, Account::Group(group)).is_empty());
    crate::common::assert_saved_and_loaded(&sim);
}
