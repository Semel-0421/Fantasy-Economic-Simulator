use crate::common;

use common::{build_sample, clear_market_cell, market_seller};
use fes_core::{Fx, QualityGrade};
use fes_sim::agents::{
    cargo::PLAYER_CART, groups::KIND_PRIVATE_ENTERPRISE, BankState, CargoTable, FacilityTable,
    GroupTable, PlayerState,
};
use fes_sim::commands::trade::SellGoods;
use fes_sim::economy::{
    clear_market_order, quote_market_order, CurrencyState, HouseholdCash, MarketOrder, MarketStore,
};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::eras::set_base_price;
use fes_sim::world::NodeTable;
use fes_sim::{Command, Simulation, TurnPipeline};

struct Market {
    sim: Simulation,
    order: MarketOrder,
    household: Account,
    seller: Account,
    operator: Account,
}

fn scene(funds: i64) -> Market {
    scene_with_storage(funds, "market.storage_permille_per_week,0")
}

fn scene_with_storage(funds: i64, storage: &str) -> Market {
    let mut sim = build_sample(&[
        "market.commission_permille,40",
        "bank.exchange_fee_permille,100",
        storage,
    ]);
    let node = sim.world().get::<FacilityTable>().node[0];
    let cell = sim.world().get::<MarketStore>().market_cell_start[node as usize] as usize;
    let operator = market_seller(&mut sim, node as usize);
    let household = Account::Households(Account::Households(node).node(sim.world()));
    let seller = Account::Facility(0);
    let world = &mut sim.context_mut().world;
    let buyer = Account::Group(world.get_mut::<GroupTable>().add(
        KIND_PRIVATE_ENTERPRISE,
        node,
        -1,
        funds,
        false,
    ));
    world.get_mut::<FacilityTable>().group[0] = -1;
    let market = world.get_mut::<MarketStore>();
    clear_market_cell(market, cell);
    market.price[cell] = 25;
    assert!(market.consign_owned(cell, seller, 5));
    assert!(market.consign_owned(cell, household, 2));
    Market {
        sim,
        order: MarketOrder {
            buyer,
            cell,
            units: 4,
            limit: 25,
        },
        household,
        seller,
        operator,
    }
}

#[test]
fn storage_accrues_after_the_first_week_and_is_paid_from_sale_proceeds() {
    let mut m = scene_with_storage(100, "market.storage_permille_per_week,100");
    assert_eq!(
        quote_market_order(m.sim.context(), m.order)
            .unwrap()
            .storage,
        0
    );
    let seller = cash(&m.sim, m.seller);
    let household = cash(&m.sim, m.household);
    let operator = cash(&m.sim, m.operator);
    TurnPipeline::new(Vec::new())
        .advance(m.sim.context_mut())
        .unwrap();
    assert_eq!(cash(&m.sim, m.seller), seller);
    assert_eq!(cash(&m.sim, m.household), household);
    assert_eq!(cash(&m.sim, m.operator), operator);
    let quote = quote_market_order(m.sim.context(), m.order).unwrap();
    assert_eq!((quote.commission, quote.storage), (4, 17));
    assert_eq!(
        clear_market_order(m.sim.context_mut(), m.order),
        Some(quote)
    );
    assert_eq!(cash(&m.sim, m.seller) - seller, 36);
    assert_eq!(cash(&m.sim, m.household) - household, 43);
    assert_eq!(cash(&m.sim, m.operator) - operator, 21);
}

fn cash(sim: &Simulation, account: Account) -> i64 {
    let world = sim.world();
    match account {
        Account::Group(id) => world.get::<GroupTable>().cash[id as usize],
        Account::Facility(id) => world.get::<FacilityTable>().cash[id as usize],
        Account::Households(id) => world.get::<HouseholdCash>().cash[id as usize],
        _ => unreachable!(),
    }
}

#[test]
fn four_units_pay_named_sellers_and_the_market_operator() {
    let mut m = scene(100);
    let household = cash(&m.sim, m.household);
    let seller = cash(&m.sim, m.seller);
    let operator = cash(&m.sim, m.operator);
    let before = m.sim.save();
    let quote = quote_market_order(m.sim.context(), m.order).unwrap();
    assert_eq!((quote.gross, quote.commission, quote.unfilled), (100, 4, 0));
    assert_eq!(
        quote
            .fills
            .iter()
            .map(|f| (f.owner, f.units))
            .collect::<Vec<_>>(),
        [(m.household, 2), (m.seller, 2)]
    );
    assert_eq!(m.sim.save(), before);
    assert_eq!(
        clear_market_order(m.sim.context_mut(), m.order),
        Some(quote)
    );
    assert_eq!(cash(&m.sim, m.order.buyer), 0);
    assert_eq!(cash(&m.sim, m.household) - household, 48);
    assert_eq!(cash(&m.sim, m.seller) - seller, 48);
    assert_eq!(cash(&m.sim, m.operator) - operator, 4);
    let market = m.sim.world().get::<MarketStore>();
    assert_eq!(market.owned_by(m.order.cell, m.seller), 3);
}

#[test]
fn consignment_receipt_reports_paid_operator_fee() {
    let mut m = scene(100);
    let ctx = m.sim.context_mut();
    let market = ctx.world.get::<FacilityTable>().node[0];
    let currency = ctx.services.get::<NodeTable>().continent[market as usize];
    let store = ctx.world.get_mut::<MarketStore>();
    let good = store.cell_good[m.order.cell];
    clear_market_cell(store, m.order.cell);
    assert!(store.consign_owned_with_basis(
        m.order.cell,
        Account::Player(currency),
        1,
        fes_sim::economy::markets::InventoryBasis {
            book: 17,
            group: None,
            tax: None
        }
    ));
    clear_market_order(ctx, m.order).unwrap();
    TurnPipeline::new(Vec::new()).advance(ctx).unwrap();
    let receipt = fes_sim::SimEventRecord::PlayerConsignmentSettled(
        fes_sim::stats::PlayerConsignmentSettled {
            market,
            good,
            filled: 1,
            proceeds: 24,
            operator_fee: 1,
            continent: currency,
            turn: 0,
        },
    );
    assert!(ctx
        .events
        .turn_log()
        .iter()
        .any(|event| fes_sim::SimEventRecord::of(event.as_ref()) == receipt));
    let journal = &ctx.world.journal;
    let index = journal
        .goods()
        .iter()
        .position(|sale| sale.seller == Account::Player(currency))
        .unwrap();
    assert_eq!(
        (journal.goods()[index].qty, journal.goods()[index].value),
        (1, 25)
    );
    assert_eq!(
        journal.player_sale_costs()[&index],
        [fes_sim::stats::PlayerSaleCost {
            units: 1,
            valuation: Some((currency, 17)),
        }]
    );
}

#[test]
fn partial_buy_consumes_only_whole_units_and_a_refused_order_changes_nothing() {
    let mut m = scene(74);
    let refused = MarketOrder {
        limit: 24,
        ..m.order
    };
    let before = m.sim.save();
    assert!(clear_market_order(m.sim.context_mut(), refused).is_none());
    assert_eq!(m.sim.save(), before);
    let own_order = MarketOrder {
        buyer: m.household,
        ..m.order
    };
    if let Some(quote) = quote_market_order(m.sim.context(), own_order) {
        assert!(quote.fills.iter().all(|lot| lot.owner != m.household));
    }
    let fill = clear_market_order(m.sim.context_mut(), m.order).unwrap();
    assert_eq!(
        (fill.gross, fill.unfilled, cash(&m.sim, m.order.buyer)),
        (50, 2, 24)
    );
    let before = m.sim.save();
    assert!(clear_market_order(m.sim.context_mut(), m.order).is_none());
    assert_eq!(m.sim.save(), before);
}

#[test]
fn foreign_trade_requires_local_reserves_and_separately_pays_exchange_fee() {
    let mut m = scene(100);
    let ctx = m.sim.context_mut();
    let market = ctx.world.get::<FacilityTable>().node[0] as usize;
    let nodes = ctx.services.get::<NodeTable>();
    let local = nodes.continent[market] as usize;
    let home_node = nodes
        .continent
        .iter()
        .position(|&currency| currency as usize != local)
        .unwrap();
    let home = nodes.continent[home_node] as usize;
    let Account::Group(buyer) = m.order.buyer else {
        unreachable!()
    };
    ctx.world.get_mut::<GroupTable>().node[buyer as usize] = home_node as i32;
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates.fill(Fx::ONE);
    rates[local] = Fx::from_ratio(3, 2);
    ctx.world.get_mut::<BankState>().international_reserve[local] = 24;
    let before = m.sim.save();
    assert!(clear_market_order(m.sim.context_mut(), m.order).is_none());
    assert_eq!(m.sim.save(), before);
    let bank = m.sim.context_mut().world.get_mut::<BankState>();
    let before_home = bank.international_reserve[home];
    bank.international_reserve[local] = 25;
    let fill = clear_market_order(m.sim.context_mut(), m.order).unwrap();
    assert_eq!(
        (fill.gross, fill.buyer_debit, fill.exchange_fee),
        (25, 42, 4)
    );
    let world = m.sim.world();
    let bank = world.get::<BankState>();
    assert_eq!(bank.international_reserve[local], 0);
    assert_eq!(bank.international_reserve[home], before_home + 42);
    assert_eq!(cash(&m.sim, m.order.buyer), 58);
    assert_eq!(world.journal.foreign_flows().len(), 1);
    assert!(world
        .journal
        .records()
        .iter()
        .any(|entry| entry.payer == m.order.buyer
            && entry.kind == TransferKind::FxFee
            && entry.amount == 4));
}

#[test]
fn a_wholesaler_pays_with_its_own_cash_and_resells_at_a_positive_net_margin() {
    // With no observations, the anchor of 1,000 yields bids of 900 + 900 for
    // two units. The dealer with 800 coins can fund one unit at 800.
    for (opening, units, purchase) in [(2_000, 2, 1_800), (800, 1, 800)] {
        let mut sim = build_sample(&["markets.trader_spread_permille,200"]);
        let node = sim
            .context()
            .services
            .get::<NodeTable>()
            .try_find("aur_n1_r1_c1")
            .unwrap()
            .0;
        let dealer = market_seller(&mut sim, node as usize);
        let ctx = sim.context_mut();
        let good = ctx
            .services
            .database
            .try_get_good("produce", QualityGrade::Mid)
            .unwrap()
            .0;
        let household = Account::Households(Account::Households(node).node(&ctx.world));
        let Account::Households(h) = household else {
            unreachable!()
        };
        let Account::Group(g) = dealer else {
            unreachable!()
        };
        ctx.world.get_mut::<GroupTable>().cash[g as usize] = opening;
        ctx.world.get_mut::<HouseholdCash>().cash[h as usize] = 10_000;
        ctx.world.get_mut::<PlayerState>().node = node;
        ctx.world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, good, 2);
        let markets = ctx.world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(node as usize, good).unwrap();
        clear_market_cell(markets, cell);
        markets.price[cell] = 900;
        set_base_price(markets, good, 1_000);
        markets.good_base_demand[good as usize] = 100;
        SellGoods { good, quantity: 2 }.apply(ctx);
        assert_eq!(cash(&sim, dealer), opening - purchase);
        assert_eq!(
            sim.world()
                .get::<CargoTable>()
                .quantity_of(PLAYER_CART, good),
            2 - units
        );
        assert_eq!(
            sim.world().get::<MarketStore>().owned_by(cell, dealer),
            units
        );
        let ctx = sim.context_mut();
        ctx.world.get_mut::<MarketStore>().price[cell] = 1_100;
        let resale = clear_market_order(
            ctx,
            MarketOrder {
                buyer: household,
                cell,
                units,
                limit: 1_100,
            },
        )
        .unwrap();
        assert_eq!(resale.gross, 1_100 * i64::from(units));
        assert_eq!(
            transfer(
                &mut ctx.world,
                dealer,
                Account::Facility(0),
                100 * i64::from(units),
                TransferKind::Fee
            ),
            100 * i64::from(units)
        );
        let net_margin = resale.gross - purchase - 100 * i64::from(units);
        assert!(net_margin > 0);
        assert_eq!(cash(&sim, dealer), opening + net_margin);
        assert_eq!(sim.world().get::<MarketStore>().owned_by(cell, dealer), 0);
    }
}
