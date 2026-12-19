use super::*;
use crate::agents::asset_prices::{land_price, share_price, venture_price, PLAYER_HOLDER};
use crate::agents::bond_desk::take_from_households;
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::facilities::OWNER_BANK;
use crate::agents::shorts::{buy_back, short_bank};
use crate::agents::{CargoTable, LandState, ShareTable, VentureTable};
use crate::agents::{PlayerShip, PurseState, ShortTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::HouseholdCash;
use crate::economy::MarketStore;
use crate::stats::PlayerSaleCost;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.international_balance = false;
    db.config.npc_loan_max_reserve_share = Fx::from_permille(0);
    db.config.deposit_interest_per_year = Fx::from_permille(500);
    (db, MapDef::load(&source).unwrap())
}

fn fixture() -> Simulation {
    let (db, map) = definitions();
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn ship_stays_in_bank_custody_until_an_actual_purchase() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let ship = world.get_mut::<PlayerShip>();
    ship.owned = true;
    ship.bought_continent = nation_continent(r, 0);
    world.get_mut::<PurseState>().float[0] = 3;
    let reserve = world.get::<BankState>().reserve[0];
    let loans = world.get_mut::<LoanTable>();
    loans.nation.push(0);
    loans.balance.push(7);
    loans.weekly_payment.push(1);
    loans.due.push(5);
    loans.overdue_weeks.push(0);
    world.journal.clear();

    Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        services: &ctx.services,
        schedule: &ctx.schedule,
        turn,
        spent_loans: 0,
    }
    .seize(0);

    assert_eq!(world.get::<PurseState>().float[0], 3);
    assert_eq!(world.get::<BankState>().reserve[0], reserve);
    assert_eq!(world.get::<LoanTable>().balance[0], 7);
    assert_eq!(world.get::<BankState>().seized_ships[0].nation, 0);
    assert!(!world.get::<PlayerShip>().owned);
    assert!(world.journal.records().is_empty());
    let continent = nation_continent(r, 0);
    let port = ctx
        .services
        .get::<crate::world::NodePorts>()
        .is_port
        .iter()
        .enumerate()
        .find(|(n, is_port)| **is_port && r.nodes.continent[*n] == continent)
        .unwrap()
        .0;
    let price =
        r.db.config
            .auction_reserve_share
            .mul_int(r.db.config.ship_price);
    let player = world.get_mut::<PlayerState>();
    player.node = port as i32;
    player.coins[continent as usize] = price;
    use crate::commands::{licenses::BuyShip, Command, CommandResult};
    assert_eq!(BuyShip.validate(ctx), CommandResult::Ok);
    BuyShip.apply(ctx);
    assert!(ctx.world.get::<BankState>().seized_ships.is_empty());
    assert!(ctx.world.get::<PlayerShip>().owned);
    assert_eq!(
        ctx.world.get::<PlayerState>().coins[continent as usize],
        price - 7
    );
    assert_eq!(ctx.world.get::<BankState>().reserve[0], reserve + 7);
    assert_eq!(ctx.world.get::<LoanTable>().count(), 0);
}

#[test]
fn deposit_interest_accrues_without_moving_cash() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let continent = nation_continent(
        Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        },
        0,
    );
    let week = ctx.turn();
    let reserve = ctx.world.get::<BankState>().reserve.clone();
    let coins = ctx.world.get::<PlayerState>().coins.clone();
    ctx.world.get_mut::<BankState>().player_deposit[0] = 5200;
    ctx.world.journal.clear();

    BankSystem.execute(ctx).unwrap();

    let bank = ctx.world.get::<BankState>();
    assert_eq!(bank.player_deposit[0], 5250);
    assert_eq!(bank.reserve, reserve);
    assert_eq!(ctx.world.get::<PlayerState>().coins, coins);
    assert!(ctx.world.journal.records().is_empty());
    assert_eq!(
        ctx.world.journal.accruals(),
        &[Accrual {
            week,
            payer: Account::BankReserve(0),
            payee: Account::Player(continent),
            amount: 50,
            kind: TransferKind::Interest,
        }]
    );
}

#[test]
fn underfunded_auction_refuses_atomically() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    world.get_mut::<HouseholdCash>().cash.fill(0);
    world.get_mut::<GroupTable>().cash.fill(0);
    let facilities = world.get_mut::<FacilityTable>();
    let f = facilities
        .node
        .iter()
        .position(|&node| r.banks.nation_of(r.nodes, node) == 0)
        .unwrap();
    facilities.owner[f] = OWNER_BANK;
    let auctions = world.get_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.nation.push(0);
    auctions.closes_turn.push(turn);
    auctions.reserve_price.push(5);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(1);
    world.journal.clear();
    let opening = world.hash();
    let pending = ctx.events.pending_len();

    Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        services: &ctx.services,
        schedule: &ctx.schedule,
        turn,
        spent_loans: 0,
    }
    .close_due_auctions();

    assert_eq!(world.hash(), opening);
    assert_eq!(ctx.events.pending_len(), pending);
    assert!(world.journal.records().is_empty());
}

#[test]
fn subscription_charges_only_whole_units_to_a_cash_short_seller() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let node = world.get::<PurseState>().nation_nodes[0]
        .iter()
        .copied()
        .find(|&node| world.household_account_node(node) == node)
        .unwrap() as usize;
    let mut offers = BondOffers {
        turn: 0,
        houses: vec![0; world.get::<HouseholdCash>().cash.len()],
        nations: vec![13; world.get::<PurseState>().nation_count],
        ..BondOffers::default()
    };
    offers.houses[node] = 13;
    world.get_mut::<HouseholdCash>().cash[node] = 13;
    world.get_mut::<GroupTable>().cash[0] = -100;
    world.journal.clear();

    let paid = take_from_households(
        world,
        &mut offers,
        &ctx.services.database.config,
        0,
        0,
        (Account::Group(0), 20, 10),
        TransferKind::ShareIssue,
    );

    assert_eq!(paid, 10);
    assert_eq!(world.get::<HouseholdCash>().cash[node], 3);
    assert_eq!(world.get::<GroupTable>().cash[0], -90);
    assert_eq!(offers.houses[node], 3);
    assert_eq!(world.journal.records().len(), 1);
    assert_eq!(world.journal.records()[0].amount, 10);
}

#[test]
fn forced_short_cover_leaves_unfunded_shares_open() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let world = &mut ctx.world;
    let f = (0..world.get::<FacilityTable>().count() as i32)
        .find(|&f| short_bank(world, r, false, f) == 0)
        .unwrap();
    world.get_mut::<PlayerState>().coins.fill(0);
    world.get_mut::<BankState>().reserve[0] = 0;
    world.get_mut::<ShortTable>().add(false, f, 0, 2);
    world.journal.clear();

    assert_eq!(buy_back(world, r, false, f, 2, true), (0, 0));
    assert_eq!(world.get::<ShortTable>().held(false, f), 2);
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    assert!(world.journal.records().is_empty());
}

#[derive(Clone, Copy, Debug)]
enum Asset {
    Deposit,
    Shares,
    Venture,
    Land,
    Cargo,
}

fn seed_foreign_collateral(
    world: &mut WorldState,
    r: Refs,
    f: usize,
    turn: i32,
    offers: &mut BondOffers,
    asset: Asset,
) -> i64 {
    let node = world.get::<FacilityTable>().node[f];
    let nation = r.banks.nation_of(r.nodes, node) as usize;
    let from = r.nodes.continent[node as usize];
    let v = world.get::<VentureTable>().count();
    let cell = world.get::<MarketStore>().market_cell_start[node as usize] as usize;
    let good = world.get::<MarketStore>().cell_good[cell];
    let holder = warehouse_holder(f as i32);

    world.get_mut::<HouseholdCash>().cash.fill(1_000_000);
    match asset {
        Asset::Deposit => {
            let bank = world.get_mut::<BankState>();
            bank.player_deposit[nation] = 3;
            bank.reserve[nation] = 3;
            1
        }
        Asset::Shares => {
            let group = world.get_mut::<GroupTable>().add(
                crate::agents::groups::KIND_PRIVATE_ENTERPRISE,
                node,
                -1,
                1_000_000,
                false,
            );
            world.get_mut::<FacilityTable>().group[f] = group;
            world
                .get_mut::<ShareTable>()
                .add(f as i32, PLAYER_HOLDER, 3);
            share_price(world, r, f)
        }
        Asset::Venture => {
            let ventures = world.get_mut::<VentureTable>();
            ventures.add(from, node, node);
            ventures.player_shares[v] = 3;
            ventures.cash[v] = i64::from(r.db.config.venture_shares) * 10;
            crate::agents::bond_desk::offers_of(offers, world, &r.db.config, turn);
            offers.houses.fill(0);
            let source = world.get::<PurseState>().nation_nodes[nation][0];
            offers.houses[source as usize] = 1_000_000;
            venture_price(world, &r.db.config, v)
        }
        Asset::Land => {
            world.get_mut::<LandState>().player_plots[node as usize] = 3;
            land_price(world, r.nodes, &r.db.config, node as usize)
        }
        Asset::Cargo => {
            world.get_mut::<GroupTable>().add_wholesaler(node);
            world.get_mut::<GroupTable>().cash.fill(1_000_000);
            world.get_mut::<HouseholdCash>().pending_units[cell] = 100_000;
            world.get_mut::<MarketStore>().price[cell] = 20;
            world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER;
            let cargo = world.get_mut::<CargoTable>();
            cargo.add_lot(
                holder,
                good,
                CargoLot::in_currency(
                    2,
                    Some(InventoryBasis {
                        book: 7,
                        group: None,
                        tax: None,
                    }),
                    Some(nation_continent(r, 0)),
                ),
            );
            cargo.change(holder, good, 1);
            19
        }
    }
}

fn foreign_units(world: &WorldState, r: Refs, f: usize, v: usize, asset: Asset) -> i64 {
    let node = world.get::<FacilityTable>().node[f];
    let nation = r.banks.nation_of(r.nodes, node) as usize;
    let cell = world.get::<MarketStore>().market_cell_start[node as usize] as usize;
    let good = world.get::<MarketStore>().cell_good[cell];
    let holder = warehouse_holder(f as i32);
    match asset {
        Asset::Deposit => world.get::<BankState>().player_deposit[nation],
        Asset::Shares => i64::from(world.get::<ShareTable>().held(f as i32, PLAYER_HOLDER)),
        Asset::Venture => i64::from(world.get::<VentureTable>().player_shares[v]),
        Asset::Land => i64::from(world.get::<LandState>().player_plots[node as usize]),
        Asset::Cargo => world
            .get::<CargoTable>()
            .collect(holder)
            .iter()
            .find(|(g, _)| *g == good)
            .map_or(0, |(_, q)| i64::from(*q)),
    }
}

fn assert_cargo_sale_costs(world: &WorldState, asset: Asset, funded: i32, origin: i32, dest: i32) {
    if matches!(asset, Asset::Cargo) && funded > 0 {
        let sale = &world.journal.goods()[0];
        assert_eq!(
            (sale.seller, sale.qty),
            (Account::Player(origin), i64::from(funded))
        );
        let costs = &world.journal.player_sale_costs()[&0];
        let known = i64::from(funded.min(2));
        assert_eq!(
            costs[0],
            PlayerSaleCost {
                units: known,
                valuation: Some((dest, 7 * known / 2)),
            }
        );
        assert_eq!(
            costs.get(1).copied(),
            (funded == 3).then_some(PlayerSaleCost {
                units: 1,
                valuation: None,
            })
        );
    } else {
        assert!(world.journal.player_sale_costs().is_empty(), "{asset:?}");
    }
}

#[test]
fn foreign_foreclosure_requires_funded_exchange_for_each_sale() {
    // Build once; each of the 15 cases loads its own copy instead of rebuilding from the data files.
    let (db, map) = definitions();
    let start = fixture().save();
    for asset in [
        Asset::Deposit,
        Asset::Shares,
        Asset::Venture,
        Asset::Land,
        Asset::Cargo,
    ] {
        for funded in [0, 1, 3] {
            let mut sim = Simulation::load(db.clone(), map.clone(), &start).unwrap();
            let ctx = sim.context_mut();
            let r = Refs {
                db: &ctx.services.database,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            let turn = ctx.turn();
            let world = &mut ctx.world;
            world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
            let dest = nation_continent(r, 0);
            let facilities = world.get::<FacilityTable>();
            let f = facilities
                .node
                .iter()
                .position(|&node| {
                    r.nodes.continent[node as usize] != dest
                        && r.banks.nation_of(r.nodes, node) >= 0
                        && world.get::<MarketStore>().market_cell_count[node as usize] > 0
                        && ctx.schedule.is_due(r.nodes.level_of(node), turn)
                })
                .unwrap();
            let v = world.get::<VentureTable>().count();
            let mut offers = BondOffers::default();
            let price = seed_foreign_collateral(world, r, f, turn, &mut offers, asset);
            let reserve = world.get::<BankState>().reserve[0];
            let origin = r.nodes.continent[world.get::<FacilityTable>().node[f] as usize];
            world.get_mut::<CurrencyState>().exchange_rate[origin as usize] =
                Fx::from_permille(1500);
            let limit = convert(world, i64::from(funded) * price, origin, dest);
            world.get_mut::<BankState>().international_reserve[dest as usize] = limit;
            let debt = 10 * price;
            let loans = world.get_mut::<LoanTable>();
            loans.nation.push(0);
            loans.balance.push(debt);
            loans.due.push(debt);
            loans.weekly_payment.push(0);
            loans.overdue_weeks.push(0);
            world.journal.clear();
            Bank {
                world,
                events: &mut ctx.events,
                offers: &mut offers,
                r,
                services: &ctx.services,
                schedule: &ctx.schedule,
                turn,
                spent_loans: 0,
            }
            .seize(0);
            let left = foreign_units(world, r, f, v, asset);
            assert_eq!(left, 3 - i64::from(funded), "{asset:?} funding {funded}");
            let received = world.get::<BankState>().reserve[0] - reserve;
            assert_eq!(world.get::<LoanTable>().balance[0], debt - received);
            assert_eq!(
                world.get::<BankState>().international_reserve[dest as usize],
                limit - received
            );
            assert_eq!(received > 0, funded > 0);
            if funded == 0 {
                assert!(world.journal.records().is_empty(), "{asset:?}");
            }
            assert_cargo_sale_costs(world, asset, funded, origin, dest);
        }
    }
}

fn seed_merchant_cargo(
    world: &mut WorldState,
    a: usize,
    node: i32,
    seller_group: i32,
    good: i32,
    source: i32,
) {
    use crate::agents::cargo::merchant_holder;
    use crate::agents::AgentTable;
    let holder = merchant_holder(a as i32);
    let agents = world.get_mut::<AgentTable>();
    agents.node[a] = node;
    agents.home[a] = node;
    agents.destination[a] = -1;
    agents.cash[a] = 0;
    agents.group[a] = seller_group;
    let cargo = world.get_mut::<CargoTable>();
    cargo.change(holder, good, 3);
    cargo.basis.add(
        (holder, good),
        0,
        CargoLot::loaded(
            3,
            Some(InventoryBasis {
                book: 30,
                group: None,
                tax: None,
            }),
            source,
        ),
    );
    cargo.basis.mark_dispatched((holder, good), 3);
}

fn assert_dealer_holds_released_lot(
    world: &WorldState,
    cell: usize,
    dealer: i32,
    price: i64,
    seller_group: i32,
) {
    let dealer = Account::Group(dealer);
    let market = world.get::<MarketStore>();
    let (_, lot) = market
        .titled_lots()
        .find(|&(at, lot)| at == cell && lot.owner == dealer)
        .unwrap();
    assert_eq!(lot.units, 2);
    assert_eq!(lot.basis.unwrap().book, 2 * price);
    let [released] = world.journal.external_inventory_costs() else {
        panic!("one evidenced inventory release");
    };
    assert_eq!(released.group, seller_group);
    assert_eq!(released.basis.unwrap().book, 20);
    assert_eq!(world.journal.goods()[released.goods_index].qty, 2);
}

#[test]
fn merchant_foreclosure_counts_funded_unload_and_releases_its_basis() {
    use crate::agents::bank_npc::merchant_borrower;
    use crate::agents::cargo::merchant_holder;
    use crate::agents::NpcLoanTable;
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let markets = world.get::<MarketStore>();
    let node = (0..markets.market_count())
        .find(|&node| {
            markets.market_cell_count[node] > 0
                && r.banks.nation_of(r.nodes, node as i32) >= 0
                && ctx.schedule.is_due(r.nodes.level_of(node as i32), turn)
        })
        .unwrap() as i32;
    let cell = markets.market_cell_start[node as usize] as usize;
    let source = (0..markets.market_count() as i32)
        .find(|&n| n != node)
        .unwrap();
    let good = markets.cell_good[cell];
    let nation = r.banks.nation_of(r.nodes, node);
    let price = 19;
    let a = 0;
    let holder = merchant_holder(a as i32);
    let seller_group = world.get_mut::<GroupTable>().add(
        crate::agents::groups::KIND_PRIVATE_ENTERPRISE,
        node,
        -1,
        0,
        false,
    );
    let dealer = world.get_mut::<GroupTable>().add_wholesaler(node);
    world.get_mut::<GroupTable>().cash[dealer as usize] = 2 * price;
    let payer = world.household_account_node(node);
    let households = world.get_mut::<HouseholdCash>();
    households.pending_units[cell] = 100_000;
    households.cash[payer as usize] = 1_000_000;
    world.get_mut::<MarketStore>().price[cell] = 20;
    seed_merchant_cargo(world, a, node, seller_group, good, source);
    let loans = world.get_mut::<NpcLoanTable>();
    let l = loans.borrower.len();
    loans.add(merchant_borrower(a as i32), nation, 3 * price, 3 * price);
    loans.overdue_weeks[l] = r.db.config.loan_grace_weeks;
    let reserve = world.get::<BankState>().reserve[nation as usize];
    world.journal.clear();

    Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        services: &ctx.services,
        schedule: &ctx.schedule,
        turn,
        spent_loans: 0,
    }
    .service_npc(l);

    assert_eq!(world.get::<NpcLoanTable>().balance[l], price);
    assert_eq!(
        world.get::<BankState>().reserve[nation as usize],
        reserve + 2 * price
    );
    assert_eq!(world.get::<GroupTable>().cash[dealer as usize], 0);
    assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 1);
    let freight = world.merchant_freight.quarter(1, 1).unwrap();
    assert_eq!(freight.delivered[&(source, node, good)], 2);
    assert_dealer_holds_released_lot(world, cell, dealer, price, seller_group);
}

#[test]
fn a_funded_bid_waits_for_the_previous_operators_paid_delivery() {
    use crate::agents::requests::{NewRequest, Poster, Request};
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let f = world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&node| r.banks.nation_of(r.nodes, node) == 0)
        .unwrap();
    let node = world.get::<FacilityTable>().node[f];
    world.get_mut::<PlayerState>().coins[nation_continent(r, 0) as usize] = 50;
    world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
    let a = world.get_mut::<AuctionTable>();
    a.facility.push(f as i32);
    a.nation.push(0);
    a.closes_turn.push(turn);
    a.reserve_price.push(10);
    a.player_bid.push(10);
    a.for_player_loan.push(1);
    let board = world.get_mut::<RequestBoard>();
    let row = board.push(Request::new(NewRequest {
        poster: Poster::Facility(f as i32),
        node,
        good: 0,
        min_grade: fes_core::QualityGrade::Low,
        quantity: 1,
        reward: 5,
        posted: turn,
        deadline: turn + 4,
    }));
    assert_eq!(board.send_flight(row, 1, node, turn + 1), Some(5));
    world.journal.clear();
    let mut bank = Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        services: &ctx.services,
        schedule: &ctx.schedule,
        turn,
        spent_loans: 0,
    };
    bank.close_due_auctions();
    assert_eq!(bank.world.get::<FacilityTable>().owner[f], OWNER_BANK);
    assert_eq!(bank.world.get::<AuctionTable>().count(), 1);
    assert!(bank.world.journal.records().is_empty());
}
