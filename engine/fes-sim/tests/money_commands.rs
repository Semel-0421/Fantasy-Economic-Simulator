//! The command cases of C# `MoneyTests`: player actions conserve money, selling is capped by the
//! local wholesaler's available coins, the owner's deposit and withdrawal against the income tax, and exchange needs
//! coins at the international bank.
use crate::common;

use common::{assert_conserved, build_sample};
use fes_core::{GuidanceAxis, QualityGrade};
use fes_sim::agents::asset_prices::{asking_price, Refs};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::groups::{GroupTable, KIND_GUILD};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::policy_system::POLICY_TOLLS;
use fes_sim::agents::production::bankruptcy::restart_facility;
use fes_sim::agents::regional_guilds::guild_region;
use fes_sim::agents::{BankState, CargoTable, IncomeTaxState, PlayerState};
use fes_sim::commands::bank::{BankTransfer, Exchange, TakeLoan};
use fes_sim::commands::facility::{BuyFacility, FoundCompany, MoveFacilityCash};
use fes_sim::commands::licenses::{BuyLicense, Lobby};
use fes_sim::commands::places::{BuildRoad, JoinGuild};
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::commands::travel::Travel;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation, System, TurnReport};

fn pay_households(world: &mut fes_sim::WorldState, _nodes: &NodeTable, node: i32, coins: i64) {
    let at = Account::Households(node).node(world) as usize;
    world.get_mut::<fes_sim::economy::HouseholdCash>().cash[at] += coins;
}

const CITY: &str = "aur_n1_r1_c1";

fn node(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .get::<NodeTable>()
        .try_find(key)
        .expect(key)
        .0
}

fn good(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .database
        .try_get_good(key, QualityGrade::Mid)
        .expect(key)
        .0
}

/// Puts the player at `node` with only these local coins; households absorb the difference.
fn set_coins(sim: &mut Simulation, at: i32, coins: i64) {
    let nodes = sim.context().services.get::<NodeTable>().clone();
    let continents = sim.world().get::<PlayerState>().coins.len();
    for c in 0..continents {
        let any = (0..nodes.count() as i32)
            .find(|&n| nodes.continent[n as usize] as usize == c)
            .expect("a node");
        let held = sim.world().get::<PlayerState>().coins[c];
        let world = &mut sim.context_mut().world;
        pay_households(world, &nodes, any, held);
        world.get_mut::<PlayerState>().coins[c] = 0;
    }
    let local = nodes.continent[at as usize] as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<PlayerState>().node = at;
    world.get_mut::<PlayerState>().coins[local] = coins;
    pay_households(world, &nodes, at, -coins);
}

fn local_continent(sim: &Simulation) -> usize {
    let at = sim.world().get::<PlayerState>().node;
    sim.context().services.get::<NodeTable>().continent[at as usize] as usize
}

fn local_coins(sim: &Simulation) -> i64 {
    sim.world().get::<PlayerState>().coins[local_continent(sim)]
}

fn rejections(report: &TurnReport) -> Vec<String> {
    report
        .events
        .iter()
        .filter_map(|e| match e {
            fes_sim::SimEventRecord::CommandRejected { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

/// A turn with these commands; nothing may be rejected and the coins stay conserved.
fn step(sim: &mut Simulation, what: &str, cmds: Vec<Box<dyn Command>>) {
    for c in cmds {
        sim.queue(c);
    }
    let report = sim.step().expect("step");
    assert!(
        rejections(&report).is_empty(),
        "{what}: {:?}",
        rejections(&report)
    );
    assert_conserved(sim, what);
}

#[test]
fn player_actions_conserve_money() {
    let mut sim = build_sample(&[]);
    let city = node(&sim, CITY);
    set_coins(&mut sim, city, 5_000_000);
    assert_conserved(&sim, "setup");
    // Hand tools are a common good now (Task 8c); a precious specialty still needs a licence.
    let licensed = good(&sim, "solith_jewellery");
    let bread = good(&sim, "bread");
    // The cheapest facility in the city, so the purchase fits the player's coins.
    let facility = {
        let ctx = sim.context();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let t = sim.world().get::<FacilityTable>();
        (0..t.count())
            .filter(|&f| t.node[f] == city)
            .min_by_key(|&f| (asking_price(&ctx.world, r, f), f))
            .expect("facility")
    };
    // Goods, not money: stock put on the shelf changes no continent's money.
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(city as usize, bread)
        .expect("cell");
    let world = &mut sim.context_mut().world;
    let buyer = Account::Group(world.get_mut::<GroupTable>().add_wholesaler(city));
    world.get_mut::<MarketStore>().good_base_demand[bread as usize] = 5_000;
    assert!(world.get_mut::<MarketStore>().consign_owned(cell, buyer, 1));
    step(
        &mut sim,
        "deposit and buy",
        vec![
            Box::new(FoundCompany {
                headquarters: city,
                focus: GuidanceAxis::Trade as u8,
                cost: 100_000,
            }),
            Box::new(BankTransfer { amount: 500_000 }),
            Box::new(BuyGoods {
                good: bread,
                quantity: 1,
                pay_from_deposit: false,
            }),
        ],
    );
    // The test's resale needs both a dealer wallet and a retail buyer beyond current stock.
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
    markets.price[cell] = 1_000;
    fes_sim::testing::eras::set_base_price(markets, bread, 1_000);
    assert_eq!(
        transfer(
            world,
            Account::Households(city),
            buyer,
            2_000,
            TransferKind::Transfer
        ),
        2_000
    );
    step(
        &mut sim,
        "sell, license, company",
        vec![
            Box::new(SellGoods {
                good: bread,
                quantity: 1,
            }),
            Box::new(BuyLicense { good: licensed }),
        ],
    );
    facility_and_policy(&mut sim, city, facility);
    travel_and_road(&mut sim);
}

fn facility_and_policy(sim: &mut Simulation, city: i32, facility: usize) {
    let price = {
        let ctx = sim.context();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        asking_price(&ctx.world, r, facility)
    };
    let guild = {
        let g = sim.world().get::<GroupTable>();
        let region = guild_region(sim.context().services.get::<NodeTable>(), city);
        (0..g.count())
            .find(|&i| g.kind[i] == KIND_GUILD && g.node[i] == region)
            .expect("a guild") as i32
    };
    step(
        sim,
        "facility and guild",
        vec![
            Box::new(BuyFacility {
                facility: facility as i32,
                price,
                axis: GuidanceAxis::Industry as u8,
            }),
            Box::new(JoinGuild { guild }),
        ],
    );
    let nation = {
        let nodes = sim.context().services.get::<NodeTable>();
        nodes.ancestor_at(city, fes_core::WorldLevel::Nation)
    };
    let lender = common::banks::national_lender(sim);
    step(
        sim,
        "loan and lobbying",
        vec![
            Box::new(TakeLoan {
                lender,
                amount: 50_000,
            }),
            Box::new(Lobby {
                nation,
                policy: POLICY_TOLLS,
                direction: 1,
                amount: 30_000,
                base_good: -1,
            }),
        ],
    );
}

fn travel_and_road(sim: &mut Simulation) {
    let home = local_continent(sim) as i32;
    step(
        sim,
        "exchange",
        vec![Box::new(Exchange {
            from_continent: home,
            to_continent: 1 - home,
            amount: 100_000,
        })],
    );
    let village = node(sim, "aur_n1_r1_c1_v1");
    step(
        sim,
        "road",
        vec![Box::new(BuildRoad {
            destination: village,
        })],
    );
    let there = node(sim, "aur_n1_r1_c2");
    step(
        sim,
        "travel",
        vec![Box::new(Travel {
            destination: there,
            way: None,
            guards: true,
            insurance: true,
        })],
    );
    for t in 0..12 {
        step(sim, &format!("after, week {t}"), vec![]);
    }
}

#[test]
fn player_resale_is_capped_by_the_local_wholesalers_cash() {
    let mut sim = build_sample(&["markets.trader_spread_permille,250"]);
    let city = node(&sim, CITY);
    set_coins(&mut sim, city, 100_000);
    let player = Account::Player(local_continent(&sim) as i32);
    let bread = good(&sim, "bread");
    let (local, cell) = buy_then_empty_dealer(&mut sim, city, bread);
    let buyer = Account::Group(local);
    let counterparty = Account::Households(city);
    let sale = SellGoods {
        good: bread,
        quantity: 10,
    };
    let saved = sim.save();
    assert!(sim.preview_queued(&sale).error.is_some());
    assert_eq!(sim.save(), saved);
    assert_eq!(
        sim.world()
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, bread),
        10
    );

    // Three units at 9,900 and the fourth at 9,800 spend all 39,500 coins.
    let world = &mut sim.context_mut().world;
    assert_eq!(
        transfer(world, counterparty, buyer, 39_500, TransferKind::Transfer),
        39_500
    );
    let saved = sim.save();
    let cash_records = sim.world().journal.records().to_vec();
    let goods = sim.world().journal.goods().to_vec();
    let preview = sim.preview_queued(&sale);
    assert_eq!(preview.error, None);
    assert_eq!(preview.purse.coins[local_continent(&sim)], 39_500);
    assert!(preview.cargo.cart.contains(&(bread, 6)));
    assert_eq!(sim.save(), saved);
    assert_eq!(sim.world().journal.records(), cash_records);
    assert_eq!(sim.world().journal.goods(), goods);

    sale.apply(sim.context_mut());
    assert_eq!(
        local_coins(&sim),
        preview.purse.coins[local_continent(&sim)]
    );
    let world = sim.world();
    assert_eq!(world.get::<GroupTable>().cash[local as usize], 0);
    let remaining = world.get::<CargoTable>().quantity_of(PLAYER_CART, bread);
    assert!(preview.cargo.cart.contains(&(bread, remaining)));
    assert_eq!(world.get::<MarketStore>().owned_by(cell, buyer), 4);

    assert_sale_legs(
        world,
        (cash_records.len(), goods.len()),
        (buyer, player),
        bread,
    );
    assert_conserved(&sim, "partial player sale");
}

fn assert_sale_legs(
    world: &fes_sim::WorldState,
    (records_before, goods_before): (usize, usize),
    (buyer, player): (Account, Account),
    bread: i32,
) {
    let payments = &world.journal.records()[records_before..];
    let titles = &world.journal.goods()[goods_before..];
    let expected_legs = [(3, 3 * 9_900), (1, 9_800)];
    assert_eq!(payments.len(), expected_legs.len());
    assert_eq!(titles.len(), expected_legs.len());
    let mut dealer_cash = 39_500;
    for ((payment, lot), (units, amount)) in payments.iter().zip(titles).zip(expected_legs) {
        assert_eq!(
            (payment.payer, payment.payee, payment.amount, payment.kind),
            (buyer, player, amount, TransferKind::Purchase)
        );
        assert_eq!(
            (lot.seller, lot.buyer, lot.good, lot.qty, lot.value),
            (player, buyer, bread, units, amount)
        );
        dealer_cash -= payment.amount;
        assert!(dealer_cash >= 0);
    }
}

fn buy_then_empty_dealer(sim: &mut Simulation, city: i32, bread: i32) -> (i32, usize) {
    let world = &mut sim.context_mut().world;
    let local = world.get_mut::<GroupTable>().add_wholesaler(city);
    let buyer = Account::Group(local);
    let counterparty = Account::Households(city);
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(city as usize, bread).unwrap();
    markets.price[cell] = 10_000;
    fes_sim::testing::eras::set_base_price(markets, bread, 10_000);
    markets.good_base_demand[bread as usize] = 5_000;
    assert!(markets.consign_owned(cell, buyer, 10));
    BuyGoods {
        good: bread,
        quantity: 10,
        pay_from_deposit: false,
    }
    .apply(sim.context_mut());
    let world = &mut sim.context_mut().world;
    assert_eq!(world.get::<GroupTable>().cash[local as usize], 100_000);
    assert_eq!(
        transfer(world, buyer, counterparty, 100_000, TransferKind::Transfer),
        100_000
    );
    (local, cell)
}

/// Steps to a new year and gives the player a facility at the city.
fn own_facility_at_the_city(sim: &mut Simulation) -> usize {
    sim.step().expect("step");
    while !sim.context().clock().is_new_year() {
        sim.step().expect("step");
    }
    let city = node(sim, CITY);
    let t = sim.context_mut().world.get_mut::<FacilityTable>();
    let f = (0..t.count())
        .find(|&i| t.node[i] == city)
        .expect("facility");
    t.owner[f] = OWNER_PLAYER;
    f
}

#[test]
fn income_tax_does_not_count_the_owners_deposit() {
    let mut sim = build_sample(&[]);
    let f = own_facility_at_the_city(&mut sim);
    let city = node(&sim, CITY);
    set_coins(&mut sim, city, 50_000);
    let world = &mut sim.context_mut().world;
    restart_facility(world.get_mut::<IncomeTaxState>(), f, 1_000);
    world.get_mut::<FacilityTable>().cash[f] = 1_000;
    let deposit = MoveFacilityCash {
        facility: f as i32,
        amount: 10_000,
    };
    assert_eq!(CommandResult::Ok, deposit.validate(sim.context()));
    deposit.apply(sim.context_mut());
    IncomeTaxSystem
        .execute(sim.context_mut())
        .expect("income tax");
    assert_eq!(11_000, sim.world().get::<FacilityTable>().cash[f]);
}

#[test]
fn withdrawal_leaves_the_tax_on_the_years_profit() {
    let mut sim = build_sample(&[]);
    let f = own_facility_at_the_city(&mut sim);
    let city = node(&sim, CITY);
    set_coins(&mut sim, city, 0);
    let world = &mut sim.context_mut().world;
    // A discontented place lets collect only a part of the tax.
    world.get_mut::<Discontent>().figure[city as usize] = 0;
    restart_facility(world.get_mut::<IncomeTaxState>(), f, 0);
    world.get_mut::<FacilityTable>().cash[f] = 10_000; // a profit of 10,000, so 1,000 owed
    let too_much = MoveFacilityCash {
        facility: f as i32,
        amount: -10_000,
    };
    assert_ne!(CommandResult::Ok, too_much.validate(sim.context()));
    let withdrawal = MoveFacilityCash {
        facility: f as i32,
        amount: -9_000,
    };
    assert_eq!(CommandResult::Ok, withdrawal.validate(sim.context()));
    withdrawal.apply(sim.context_mut());
    IncomeTaxSystem
        .execute(sim.context_mut())
        .expect("income tax");
    assert_eq!(
        0,
        sim.world().get::<FacilityTable>().cash[f],
        "the whole tax was paid"
    );
}

#[test]
fn exchange_needs_coins_at_the_international_banks() {
    let mut sim = build_sample(&[]);
    let city = node(&sim, CITY);
    set_coins(&mut sim, city, 1_000);
    let home = local_continent(&sim);
    let other = 1 - home;
    sim.context_mut()
        .world
        .get_mut::<BankState>()
        .international_reserve[other] = 0;
    sim.queue(Box::new(Exchange {
        from_continent: home as i32,
        to_continent: other as i32,
        amount: 1_000,
    }));
    let report = sim.step().expect("step");
    assert_eq!(1, rejections(&report).len());
}
