//! Spec 5.2a: a command's preview, made after other commands were queued the same week, equals the
//! player's position once the next Commands phase applied them all (coins, cargo, stock).
#![cfg(feature = "scenario")]
use crate::common;
use crate::walk::{traveller, Traveller};

use common::data_dir;
use common::land::EAST;
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::GroupTable;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::Command;
use fes_sim::economy::pricing::fresh::FreshGroups;
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::{SimPhase, System};
use fes_sim::preview::{position, CommandPreview};
use fes_sim::scenario::ScenarioDef;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{Criterion, NodeTable};
use fes_sim::{
    Module, PlayerCommand as P, RejectReason, SimBuilder, SimContext, SimError,
    SimEventRecord as E, Simulation, SimulationBuilder,
};

const VILLAGE: &str = "aur_n1_r1_c1_v1";
const CITY: &str = "aur_n1_r1_c1";

/// The player's position right after the Commands phase and its event dispatch.
#[derive(Default)]
struct Probe(Option<CommandPreview>);

struct ProbeSystem;

impl System for ProbeSystem {
    fn id(&self) -> &'static str {
        "test.probe"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Lod
    }

    fn order(&self) -> i32 {
        i32::MIN
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let seen = position(ctx, None);
        ctx.services.get_mut::<Probe>().0 = Some(seen);
        Ok(())
    }
}

struct ProbeModule;

impl Module for ProbeModule {
    fn id(&self) -> &'static str {
        "test.probe"
    }

    fn requires(&self) -> &[&'static str] {
        &[]
    }

    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.services.add(Probe::default())?;
        b.add_system(Box::new(ProbeSystem))
    }
}

fn build(start: &str) -> Simulation {
    let text = format!(
        r#"(id: "p", title: "P", seed: 5, start_node: "{start}", start_coins: 40000, weeks: 30,
        objectives: [], events: [])"#
    );
    let def = ScenarioDef::parse(&text).expect("scenario");
    let source = FileDataSource::new(data_dir());
    // Nothing spoils: a dealer takes the expected loss off its bid, for produce down to no bid.
    let mut db = GameDatabase::load(&source).expect("database");
    fes_sim::testing::stop_spoilage(&mut db);
    let map = MapDef::load(&source).expect("map");
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(|b| b.add_module(Box::new(ProbeModule)))
        .expect("builder")
        .scenario(def)
        .build()
        .expect("build");
    sim.step().expect("first week");
    stock_produce(&mut sim);
    sim
}

/// The fields of a flat start release nothing before their harvest: a dealer lists a crop at the
/// player's market. The week's food shares are dropped, since they do not know the demand a test sets.
fn stock_produce(sim: &mut Simulation) {
    let market = sim.world().get::<PlayerState>().node;
    let db = &sim.context().services.database;
    let good = db.try_get_good("produce", QualityGrade::Mid).unwrap().0;
    let world = &mut sim.context_mut().world;
    *world.get_mut::<FreshGroups>() = FreshGroups::default();
    let dealer = Account::Group(world.get_mut::<GroupTable>().add_wholesaler(market));
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(market as usize, good).unwrap();
    assert!(markets.consign_owned(cell, dealer, 80));
}

fn node(sim: &Simulation, key: &str) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    nodes.try_find(key).expect(key).0
}

/// Queues all but the last command, previews the last, then applies the week and compares.
/// Returns whether the last command applied.
fn check(start: &str, family: &str, commands: &[P]) -> bool {
    let mut sim = build(start);
    let (last, before) = commands.split_last().expect("a command");
    if let P::SellGoods { good, .. } = last {
        let market = node(&sim, start);
        let continent = sim.context().services.get::<NodeTable>().continent[market as usize];
        let world = &mut sim.context_mut().world;
        let buyer = Account::Group(world.get_mut::<GroupTable>().add_wholesaler(market));
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(market as usize, *good).unwrap();
        markets.good_base_demand[*good as usize] = 30_000;
        let budget = i64::from(markets.price[cell]) * 9;
        assert_eq!(
            transfer(
                world,
                Account::Player(continent),
                buyer,
                budget,
                TransferKind::Transfer
            ),
            budget
        );
        // The scenario took the player's purse from this market's households: without coins
        // they fund no retail purchase, and a sale has no room beside the shelf's own stock.
        transfer(
            world,
            Account::Player(continent),
            Account::Households(market),
            20_000,
            TransferKind::Transfer,
        );
    }
    for c in before {
        sim.queue(c.clone().into_command());
    }
    let hash = sim.world_hash();
    let preview = sim.preview_queued(last.clone().into_command().as_ref());
    assert_eq!(
        sim.world_hash(),
        hash,
        "{family}: the preview changed the world"
    );
    sim.queue(last.clone().into_command());
    let report = sim.step().expect("step");
    let applied = sim
        .context()
        .services
        .get::<Probe>()
        .0
        .clone()
        .expect("probe");
    let rejected = report.events.iter().find_map(|e| match e {
        E::CommandRejected {
            command: Some(c),
            reason,
            code,
            args,
            ..
        } if c == last => Some(RejectReason {
            code: *code,
            args: args.clone(),
            text: reason.clone(),
        }),
        _ => None,
    });
    assert_eq!(preview.error, rejected, "{family}: answer");
    assert_eq!(preview.purse, applied.purse, "{family}: purse");
    assert_eq!(preview.cargo, applied.cargo, "{family}: cargo");
    assert_eq!(preview.stock, applied.stock, "{family}: stock");
    assert_eq!(
        preview.consignments, applied.consignments,
        "{family}: consignments"
    );
    let trades: Vec<_> = report
        .events
        .iter()
        .filter_map(|event| match event {
            E::GoodsTraded(trade) => Some(*trade),
            _ => None,
        })
        .collect();
    assert!(trades.ends_with(&preview.trades), "{family}: quoted fills");
    preview.error.is_none()
}

fn buyable(start: &str) -> i32 {
    let mut sim = build(start);
    let goods = sim.context().services.database.goods.len() as i32;
    (0..goods)
        .find(|&good| {
            let buy = P::BuyGoods {
                good,
                quantity: 3,
                pay_from_deposit: false,
            };
            sim.preview_queued(buy.into_command().as_ref())
                .error
                .is_none()
        })
        .expect("a good to buy")
}

#[test]
fn trade_orders_on_the_same_stock() {
    let good = buyable(VILLAGE);
    let buy = |quantity| P::BuyGoods {
        good,
        quantity,
        pay_from_deposit: false,
    };
    let sell = P::SellGoods { good, quantity: 4 };
    assert!(check(VILLAGE, "buy", &[buy(3)]));
    assert!(check(VILLAGE, "buy twice", &[buy(3), buy(5)]));
    assert!(check(VILLAGE, "buy, buy, sell", &[buy(3), buy(5), sell]));
    // Selling more than the cart will hold once the queue ran: the preview sees the queue.
    check(
        VILLAGE,
        "sell too much",
        &[buy(2), P::SellGoods { good, quantity: 9 }],
    );
}

#[test]
fn consign_and_withdraw_queued_goods_without_a_funded_bid() {
    let good = buyable(VILLAGE);
    let mut sim = build(VILLAGE);
    let market = node(&sim, VILLAGE);
    let buy = P::BuyGoods {
        good,
        quantity: 3,
        pay_from_deposit: false,
    };
    let purchase = sim
        .preview_queued(buy.clone().into_command().as_ref())
        .trades[0];
    assert_eq!(purchase.filled, 3);
    sim.queue(buy.into_command());
    let post = P::ConsignGoods { good, quantity: 5 };
    let hash = sim.world_hash();
    let listed = sim.preview_queued(post.clone().into_command().as_ref());
    assert_eq!(listed.consignment_changes[0].change, 3);
    assert!(listed.trades.is_empty());
    assert_eq!(sim.world_hash(), hash);
    sim.queue(post.into_command());
    let withdraw = P::WithdrawConsignment { good, quantity: 2 };
    let quote = sim.preview_queued(withdraw.clone().into_command().as_ref());
    assert_eq!(quote.consignment_changes[0].change, -2);
    assert_eq!(quote.consignment_changes[0].market, market);
    assert_eq!(quote.consignment_changes[0].pending, 1);
    assert_eq!(quote.purse, listed.purse);
    sim.queue(withdraw.into_command());
    let report = sim.step().unwrap();
    assert!(report
        .events
        .contains(&E::ConsignmentChanged(quote.consignment_changes[0])));
    let applied = sim.context().services.get::<Probe>().0.as_ref().unwrap();
    assert_eq!(quote.consignments, applied.consignments);
    assert_eq!(quote.cargo, applied.cargo);
    let cart = sim.world().get::<CargoTable>();
    let (units, cost) = cart
        .basis_lots()
        .filter(|&(holder, g, _)| holder == PLAYER_CART && g == good)
        .fold((0, 0), |(units, cost), (_, _, lot)| {
            (
                units + lot.units,
                cost + lot.basis.expect("paid acquisition basis").book,
            )
        });
    assert_eq!((units, cost), (2, 2 * i64::from(purchase.price)));
}

#[test]
fn withdrawal_preview_and_apply_leave_pledged_units_in_the_market() {
    let good = buyable(VILLAGE);
    let mut sim = build(VILLAGE);
    let market = node(&sim, VILLAGE);
    let continent = sim.context().services.get::<NodeTable>().continent[market as usize];
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(market as usize, good).unwrap();
    let seller = Account::Player(continent);
    assert!(markets.consign_owned(cell, seller, 3));
    // Supply hypothetical collateral directly to test withdrawal's title checks.
    assert!(markets.pledge(cell, seller, 2, 123));
    let withdraw = P::WithdrawConsignment { good, quantity: 3 };
    let cmd = withdraw.into_command();
    let quote = sim.preview_queued(cmd.as_ref());
    assert_eq!(quote.consignment_changes[0].change, -1);
    assert_eq!(quote.consignment_changes[0].pending, 2);
    assert_eq!(quote.consignments[0].pledged, 2);
    assert_eq!(quote.consignments[0].available, 0);
    assert_eq!(
        sim.context()
            .world
            .get::<MarketStore>()
            .owned_by(cell, seller),
        1
    );
    cmd.apply(sim.context_mut());
    assert_eq!(
        fes_sim::views::consignments(sim.context()),
        quote.consignments
    );
}

#[test]
fn travel_after_buying() {
    let good = buyable(VILLAGE);
    let sim = build(VILLAGE);
    let destination = node(&sim, CITY);
    let buy = P::BuyGoods {
        good,
        quantity: 2,
        pay_from_deposit: false,
    };
    let travel = |guards, insurance| P::PlannedJourney {
        destination,
        way: Criterion::Cost,
        order: Criterion::ALL,
        guards,
        insurance,
    };
    assert!(check(VILLAGE, "travel", &[buy.clone(), travel(true, true)]));
    check(VILLAGE, "trade on the road", &[travel(false, false), buy]);
}

#[test]
fn bank_orders() {
    let found = P::FoundCompany {
        headquarters: node(&build(CITY), CITY),
        focus: 0,
        cost: 0,
    };
    let deposit = P::BankTransfer { amount: 1_000 };
    let withdraw = P::BankTransfer { amount: -400 };
    assert!(check(
        CITY,
        "deposit then withdraw",
        &[found.clone(), deposit, withdraw]
    ));
    check(
        CITY,
        "loan and repay",
        &[
            found,
            P::TakeLoan {
                lender: 0,
                amount: 2_000,
            },
            P::RepayLoan {
                lender: 0,
                amount: 500,
            },
        ],
    );
    check(
        CITY,
        "exchange",
        &[P::Exchange {
            from_continent: 0,
            to_continent: 1,
            amount: 1_000,
        }],
    );
}

#[test]
fn bond_and_share_orders() {
    check(
        CITY,
        "bonds",
        &[
            P::BuyBond {
                issuer: -1,
                amount: 500,
            },
            P::SellBond {
                issuer: -1,
                amount: 200,
            },
        ],
    );
    let sim = build(CITY);
    let city = node(&sim, CITY);
    let facilities = sim.world().get::<FacilityTable>();
    let near = (0..facilities.count() as i32)
        .find(|&f| facilities.node[f as usize] == city)
        .unwrap_or(0);
    check(
        CITY,
        "shares",
        &[
            P::BuyShare {
                facility: near,
                count: 5,
            },
            P::BuyShare {
                facility: near,
                count: 3,
            },
            P::SellShare {
                facility: near,
                count: 2,
            },
        ],
    );
    check(
        CITY,
        "venture",
        &[P::BuyVentureShare {
            venture: 0,
            count: 2,
        }],
    );
}

#[test]
fn licences_places_and_companies() {
    let good = buyable(VILLAGE);
    check(
        CITY,
        "licence",
        &[P::BuyLicense { good }, P::BuyTradeLicense { kind: 1 }],
    );
    check(CITY, "ship", &[P::BuyShip, P::SellShip]);
    check(CITY, "plot", &[P::BuyPlot, P::SellPlot]);
    check(CITY, "guild", &[P::JoinGuild { guild: 0 }]);
    let sim = build(CITY);
    let city = node(&sim, CITY);
    check(
        CITY,
        "company",
        &[P::FoundCompany {
            headquarters: city,
            focus: 0,
            cost: 1_000,
        }],
    );
}

#[test]
fn a_preview_leaves_the_run_unchanged() {
    let good = buyable(VILLAGE);
    let buy = P::BuyGoods {
        good,
        quantity: 3,
        pay_from_deposit: false,
    };
    let run = |preview: bool| {
        let mut sim = build(VILLAGE);
        sim.queue(buy.clone().into_command());
        if preview {
            let before = sim.world().journal.records().to_vec();
            let goods = sim.world().journal.goods().to_vec();
            sim.preview_queued(buy.clone().into_command().as_ref());
            assert_eq!(sim.world().journal.records(), before);
            assert_eq!(sim.world().journal.goods(), goods);
        }
        sim.queue(buy.clone().into_command());
        for _ in 0..3 {
            sim.step().expect("step");
        }
        sim.world_hash()
    };
    assert_eq!(run(true), run(false));
}

#[derive(Debug)]
struct CustomCommand;

impl fes_sim::commands::Command for CustomCommand {
    fn validate(&self, _: &SimContext) -> fes_sim::commands::CommandResult {
        fes_sim::commands::CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<fes_sim::economy::MarketStore>().price[0] += 1;
        ctx.world.get_mut::<fes_sim::economy::HouseholdCash>().spent[0] += 1;
    }
}

#[test]
fn custom_commands_restore_columns_not_written_by_player_commands() {
    let mut sim = build(VILLAGE);
    let hash = sim.world_hash();
    sim.preview_queued(&CustomCommand);
    assert_eq!(sim.world_hash(), hash, "custom probe leaked state");
    sim.queue(Box::new(CustomCommand));
    let probe = P::BankTransfer { amount: 1 }.into_command();
    sim.preview_queued(probe.as_ref());
    assert_eq!(sim.world_hash(), hash, "queued custom command leaked state");
}

/// The player gone from the town of `traveller`: in transit on a planned trip, and on a bare tile
/// after a walk.
fn gone() -> [Traveller; 2] {
    let (mut trip, mut walk) = (traveller(&[]), traveller(&[]));
    let order = PlannedJourney {
        destination: node(&trip.sim, EAST),
        way: Criterion::Time,
        order: Criterion::ALL,
        guards: false,
        insurance: false,
    };
    assert_eq!(order.validate(trip.sim.context()).reject(), None);
    order.apply(trip.sim.context_mut());
    let next = walk.row(1, [2]);
    walk.go(&next);
    [trip, walk]
}

#[test]
fn the_town_behind_the_player_shows_no_stock() {
    let mut town = traveller(&[]).sim;
    let there = position(town.context(), None);
    assert!(!there.purse.on_the_road && !there.stock.is_empty());
    for mut away in gone() {
        let seen = position(away.sim.context(), None);
        assert!(seen.purse.on_the_road);
        assert_eq!((seen.stock, seen.purse.node), (vec![], there.purse.node));
        assert_eq!(seen.purse.deposits, there.purse.deposits);
        let wait = P::RepayLoan {
            amount: 1,
            lender: 0,
        }
        .into_command();
        assert_eq!(away.sim.preview_queued(wait.as_ref()).stock, []);
    }
    // The preview of the step itself already shows the road.
    let step = traveller(&[]).row(1, [2]);
    let walk = P::WalkTiles {
        tiles: step,
        guards: false,
    }
    .into_command();
    let seen = town.preview_queued(walk.as_ref());
    assert_eq!((seen.error, seen.stock), (None, vec![]));
    assert!(seen.purse.on_the_road);
}
