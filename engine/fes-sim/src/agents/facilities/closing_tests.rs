use super::*;
use crate::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchants::exits::estate::{
    hold_for_clients, inherit_claims, pay_estates, ClientGoods, EstateClaim,
};
use crate::agents::merchants::exits::PayRank;
use crate::agents::private_banks::deposits::{deposit, player_deposit_in};
use crate::agents::private_banks::PrivateBanks;
use crate::agents::share_capital::{with_desk, IssueRight, ShareCapital};
use crate::agents::share_income::{Holding, ShareIncome};
use crate::agents::{
    AgentTable, GroupTable, IncomeTaxState, PlayerState, RequestBoard, ShareTable, ShortTable,
};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::HouseholdCash;
use crate::stats::macro_accounts::lines::{boundary_line, BoundaryLine};
use crate::world::NodeBanks;
use crate::{Simulation, SimulationBuilder};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

/// A world and an NPC facility with unsold goods that is free to close.
fn scene(storage_permille: i32) -> (Simulation, usize) {
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_storage_permille_per_week = storage_permille;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    for _ in 0..3 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let f = (0..ctx.world.get::<FacilityTable>().count())
        .find(|&f| {
            ctx.world.get::<FacilityTable>().group[f] >= 0
                && can_close(&ctx.world, nodes, f)
                && ctx
                    .world
                    .get::<MarketStore>()
                    .has_title(Account::Facility(f as i32))
        })
        .unwrap();
    (sim, f)
}

#[test]
fn a_refund_for_a_closed_company_goes_to_the_local_households() {
    let (mut sim, f) = scene(0);
    let facilities = sim.world().get::<FacilityTable>();
    let (group, node) = (facilities.group[f], facilities.node[f]);
    sim.context_mut().world.get_mut::<GroupTable>().kind[group as usize] =
        crate::agents::groups::KIND_CLOSED_COMPANY;
    assert_eq!(
        heir_of(sim.world(), f),
        Account::Households(sim.world().household_account_node(node))
    );
}

fn close(sim: &mut Simulation, f: usize) {
    with_desk(sim.context_mut(), |desk| close_facility(desk, f));
}

fn is_free(sim: &Simulation, f: usize) -> bool {
    let ctx = sim.context();
    can_close(&ctx.world, ctx.services.get::<NodeTable>(), f)
}

#[test]
fn storage_fees_follow_the_goods_to_the_owner() {
    let (mut sim, f) = scene(100);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let owed = |sim: &Simulation, payer| {
        let markets = sim.world().get::<MarketStore>();
        let claims = markets.storage_claims();
        claims.filter(|c| c.1 == payer).map(|c| c.3).sum::<i64>()
    };
    let (own, inherited) = (owed(&sim, row), owed(&sim, heir));
    assert!(own > 0);

    close(&mut sim, f);

    assert_eq!(owed(&sim, row), 0);
    assert_eq!(owed(&sim, heir), own + inherited);
}

#[test]
fn a_pledged_lot_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let (cell, lot) = markets.lots_owned_by(row, None).next().unwrap();
    assert!(markets.pledge(cell, row, lot.units, u64::MAX));
    assert!(!is_free(&sim, f));
}

#[test]
fn goods_in_its_own_warehouse_go_on_sale_for_the_owner() {
    let (mut sim, f) = scene(0);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let world = &mut sim.context_mut().world;
    let cell = world
        .get::<MarketStore>()
        .lots_owned_by(row, None)
        .next()
        .unwrap()
        .0;
    let good = world.get::<MarketStore>().cell_good[cell];
    let holder = warehouse_holder(f as i32);
    world.get_mut::<CargoTable>().change(holder, good, 4);
    assert!(is_free(&sim, f));

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 0);
    let mut listed = world.get::<MarketStore>().lots_owned_by(heir, None);
    assert!(listed.any(|(_, lot)| lot.units == 4));
}

#[test]
fn the_books_see_one_payout_to_the_owner_and_no_loss() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().cash[f] = 500;
    let profit = |world: &WorldState| {
        let money =
            world.get::<FacilityTable>().cash[f] + world.get::<RequestBoard>().escrow_of(f as i32);
        world.get::<IncomeTaxState>().facility_profit(f, money)
    };
    let (before, since) = (profit(world), world.journal.records().len());

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(profit(world), before, "a payout is no loss of the tax year");
    let lines: Vec<_> = world.journal.records()[since..]
        .iter()
        .filter(|r| r.payer == row)
        .map(boundary_line)
        .collect();
    assert_eq!(lines, [Some(BoundaryLine::CompanyDividends)]);
}

#[test]
fn an_owners_payment_into_the_closing_is_no_profit() {
    let (mut sim, f) = scene(0);
    let world = &mut sim.context_mut().world;
    let group = world.get::<FacilityTable>().group[f] as usize;
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    world.get_mut::<FacilityTable>().cash[f] = -300 - escrow;
    world.get_mut::<GroupTable>().cash[group] = 300;
    let books = |world: &WorldState, money| world.get::<IncomeTaxState>().facility_profit(f, money);
    let before = books(world, -300);

    close(&mut sim, f);

    assert_eq!(books(sim.world(), 0), before);
}

/// The nation of `f` and a private bank of it.
fn exchange(sim: &Simulation, f: usize) -> (i32, i32) {
    let ctx = sim.context();
    let node = ctx.world.get::<FacilityTable>().node[f];
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
    (nation, ctx.world.get::<PrivateBanks>().of_nation(nation)[0])
}

fn set_cash(sim: &mut Simulation, f: usize, coins: i64) {
    let world = &mut sim.context_mut().world;
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    world.get_mut::<FacilityTable>().cash[f] = coins - escrow;
}

#[test]
fn the_players_shares_end_with_their_part_as_income_and_their_cost_as_loss() {
    let (mut sim, f) = scene(0);
    let (nation, _) = exchange(&sim, f);
    set_cash(&mut sim, f, 1_000);
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<ShareTable>()
        .add(f as i32, PLAYER_HOLDER, 10);
    let books = world.get_mut::<ShareIncome>();
    books.opened(Holding::Facility(f as i32), 70);
    let before = books.year_income[nation as usize];
    world.get_mut::<ShareCapital>().rights.push(IssueRight {
        issuer_kind: 1,
        issuer: f as i32,
        count: 3,
        price: fes_core::Fx::ONE,
        lapses_turn: 99,
    });

    close(&mut sim, f);

    let world = sim.world();
    let books = world.get::<ShareIncome>();
    assert_eq!(books.year_income[nation as usize] - before, 100 - 70);
    assert!(!books.asset.contains(&(f as i32)));
    assert_eq!(world.get::<ShareTable>().held(f as i32, PLAYER_HOLDER), 0);
    assert_eq!(world.get::<ShareCapital>().rights.len(), 0);
}

#[test]
fn a_short_sale_of_the_players_ends_with_its_proceeds_less_the_part_it_owes() {
    let (mut sim, f) = scene(0);
    let (nation, bank) = exchange(&sim, f);
    set_cash(&mut sim, f, 1_000);
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[f] as usize;
    let continent = ctx.services.get::<NodeTable>().continent[node];
    let world = &mut ctx.world;
    world.get_mut::<PlayerState>().coins[continent as usize] += 5_000;
    deposit(world, Account::Player(continent), bank, 5_000);
    let homes = households_holder(nation);
    world.get_mut::<ShareTable>().add(f as i32, homes, 10);
    let shorts = world.get_mut::<ShortTable>();
    shorts.add(PLAYER_HOLDER, false, f as i32, bank, 10);
    let books = world.get_mut::<ShareIncome>();
    books.opened(Holding::ShortFacility(f as i32), 800);
    let before = books.year_income[nation as usize];
    let vault = Account::BankVault(bank);
    let deposited = player_deposit_in(world, vault);

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(player_deposit_in(world, vault), deposited - 100);
    let books = world.get::<ShareIncome>();
    assert_eq!(books.year_income[nation as usize] - before, 800 - 100);
    assert_eq!(world.get::<ShortTable>().total_held(false, f as i32), 0);
}

#[test]
fn the_households_of_its_node_are_the_heirs_of_a_facility_of_nobody() {
    let (mut sim, f) = scene(0);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[f] = -1;
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    world.get_mut::<FacilityTable>().cash[f] = 500 - escrow;
    let node = world.get::<FacilityTable>().node[f];
    let home = world.household_account_node(node) as usize;
    let before = world.get::<HouseholdCash>().cash.clone();

    close(&mut sim, f);

    let mut after = sim.world().get::<HouseholdCash>().cash.clone();
    after[home] -= 500;
    assert_eq!(after, before);
}

#[test]
fn an_owner_seated_on_another_continent_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let (group, node) = (facilities.group[f] as usize, facilities.node[f] as usize);
    let abroad = (0..nodes.count())
        .find(|&n| nodes.continent[n] != nodes.continent[node])
        .unwrap();
    ctx.world.get_mut::<GroupTable>().node[group] = abroad as i32;
    assert!(!is_free(&sim, f));
}

fn debt(debtor: Account, creditor: Account, kind: DebtKind) -> Debt {
    Debt {
        debtor,
        creditor,
        currency: 0,
        kind,
        accrual_turn: 0,
        row: Some(0),
        outstanding: 5,
    }
}

#[test]
fn a_claim_that_outlives_its_agreement_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    let penalty = debt(Account::Group(0), row, DebtKind::Consignor);
    contracts
        .custody
        .add_claim(0, ClaimCause::AgencyPenalty, penalty);
    assert!(!is_free(&sim, f), "it would be paid to a closed row");

    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    contracts.custody.claims[0].paid = 5;
    assert!(is_free(&sim, f));
}

#[test]
fn an_unpaid_toll_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let toll = debt(
        Account::Facility(f as i32),
        Account::BankReserve(0),
        DebtKind::Toll,
    );
    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    contracts.intermediation.debts.push(toll);
    assert!(!is_free(&sim, f));
}

#[test]
fn anothers_goods_in_its_warehouse_hold_the_closing_back() {
    let (mut sim, f) = scene(0);
    let (holder, good, guest) = (warehouse_holder(f as i32), 0, Account::Merchant(0));
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    let source = merchant_holder(1);
    cargo.change(source, good, 3);
    let lot = cargo.take_with_basis(source, good, 3)[0];
    cargo.add_titled_lot(holder, good, guest, None, lot);
    assert!(!is_free(&sim, f));

    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.take_for_owner(holder, good, guest, 3);
    assert!(is_free(&sim, f));
}

/// A guard of the invariant: it was never seen failing.
#[test]
fn an_emptied_warehouse_row_is_nothing_to_sell() {
    let (mut sim, f) = scene(0);
    let holder = warehouse_holder(f as i32);
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(holder, 0, 3);
    cargo.change(holder, 0, -3);
    assert_eq!(warehouse_goods(sim.world(), f), []);
    assert!(is_free(&sim, f));
    close(&mut sim, f);
}

#[test]
fn a_farm_due_to_close_that_a_bank_seizes_is_due_no_more() {
    let (mut sim, _) = scene(0);
    let world = sim.world();
    let f = (0..world.get::<FacilityTable>().count())
        .find(|&f| has_crop(world, f) && world.get::<FacilityTable>().owner[f] == OWNER_NPC)
        .unwrap();
    assert!(!is_free(&sim, f), "a crop holds it back");
    let ctx = sim.context_mut();
    close_after_harvest(&mut ctx.world, &mut ctx.events, 3, f);
    assert!(is_closing(&ctx.world, f));

    crate::agents::production::bankruptcy::seize_facility(ctx, f);

    assert!(!is_closing(&ctx.world, f));
}

/// Row 0's estate owes the facility 40 and keeps three units of its goods.
fn estate_of_a_debtor(sim: &mut Simulation, f: usize) -> (i32, i32) {
    let ctx = sim.context_mut();
    let row = Account::Facility(f as i32);
    let nodes = ctx.services.get::<NodeTable>();
    let node = ctx.world.get::<FacilityTable>().node[f];
    let currency = lot_owner_currency(&ctx.world, nodes, row).unwrap();
    let market = ctx.world.get::<MarketStore>();
    let mut goods = 0..ctx.services.database.goods.len() as i32;
    let sold = |&good: &i32| {
        local_market(nodes, market, node, good).is_some_and(|cell| market.consign_room(cell) > 9)
    };
    let good = goods.find(sold).unwrap();
    ctx.world.get_mut::<AgentTable>().home[0] = node;
    let held = ClientGoods::new(3, row, (node, good), CargoLot::new(3, None));
    hold_for_clients(ctx, 0, vec![held]);
    let claims = [PayRank::Operating, PayRank::Credit]
        .map(|rank| EstateClaim::new(rank, row, (20, currency)));
    inherit_claims(&mut ctx.world, 0, claims.to_vec());
    let estate = &ctx.world.get::<ContractTable>().exits.estates[&0];
    (estate.group, good)
}

#[test]
fn what_an_estate_owes_a_closing_facility_goes_to_its_heir() {
    for owned in [true, false] {
        let (mut sim, f) = scene(0);
        if !owned {
            sim.context_mut().world.get_mut::<FacilityTable>().group[f] = -1;
        }
        let (estate, good) = estate_of_a_debtor(&mut sim, f);
        let estates = &mut sim.context_mut().world.get_mut::<ContractTable>().exits;
        let claims = &mut estates.estates.get_mut(&0).unwrap().batches[0].claims;
        claims[1].bearers = vec![(Account::Facility(f as i32), 20)];
        assert!(is_free(&sim, f), "an estate has no time limit");

        let heir = heir_of(sim.world(), f);
        close(&mut sim, f);
        let held = |sim: &Simulation, who: Account| -> i32 {
            let lots = sim.world().get::<MarketStore>().titled_lots();
            let own = lots.filter(|(_, lot)| lot.owner == who);
            own.map(|(_, lot)| lot.units).sum()
        };
        let ctx = sim.context_mut();
        let (coins, units) = (heir.spendable(&ctx.world).unwrap(), held(&sim, heir));
        let ctx = sim.context_mut();
        ctx.world.get_mut::<GroupTable>().cash[estate as usize] = 40;
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        pay_estates(ctx, &mut budget);
        budget.put_back(&mut ctx.world);
        assert_eq!(heir.spendable(sim.world()).unwrap() - coins, 40);
        assert_eq!(held(&sim, heir) - units, 3, "good {good}");
        assert_eq!(held(&sim, Account::Facility(f as i32)), 0);
        assert_eq!(sim.world().get::<FacilityTable>().cash[f], 0);
    }
}

#[test]
fn a_new_kind_of_owner_clears_the_state_too() {
    let (mut sim, f) = scene(0);
    let w = &mut sim.context_mut().world;
    crate::stats::set_facility_title(w, f, OWNER_NPC, -1);
    w.get_mut::<FacilityTable>().due[f] = 3;
    w.get_mut::<StandingCrops>()
        .set_closing(f, Closing::WhenFree);
    crate::stats::set_facility_title(w, f, crate::agents::facilities::OWNER_PLAYER, -1);
    assert!(!is_leaving(w, f));
    assert_eq!(w.get::<FacilityTable>().due[f], 3);
    assert_eq!(w.get::<FacilityTable>().closed[f], -1);
}
