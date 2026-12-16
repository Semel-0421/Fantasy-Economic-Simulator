mod common;
use fes_sim::client::orders::Accepted;
use fes_sim::client::orders::{Funding, Order, Outcome};
use fes_sim::commands::CommandRejected;
use fes_sim::scenario::{Opening, ScenarioRules};

use fes_core::QualityGrade;
use fes_sim::agents::{cargo::PLAYER_CART, policy::PolicyState};
use fes_sim::agents::{BankState, CargoTable, GroupTable, PlayerState};
use fes_sim::commands::{support::local_coins, CommandSystem};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{PlayerCommand as P, Simulation, System};

struct Market {
    sim: Simulation,
    good: i32,
    site: i32,
    currency: i32,
    bank: usize,
    cell: usize,
}

impl Market {
    fn new(stock: i32, price: i32, cash: i64) -> Self {
        let mut sim = common::build_sample(&[]);
        let ctx = sim.context_mut();
        ctx.clock_mut().turn = 25;
        let nodes = ctx.services.get::<NodeTable>();
        let site = nodes.try_find("aur_n1_r1_c1").unwrap().0;
        let currency = nodes.continent[site as usize];
        let bank =
            usize::try_from(ctx.services.get::<NodeBanks>().branch_nation(nodes, site)).unwrap();
        let good = ctx
            .services
            .database
            .try_get_good("grain", QualityGrade::Mid)
            .unwrap()
            .0;
        let player = ctx.world.get_mut::<PlayerState>();
        player.node = site;
        player.coins[currency as usize] = cash;
        let banks = ctx.world.get_mut::<BankState>();
        banks.player_deposit[bank] = 100;
        banks.reserve[bank] = 1000;
        let seller = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(site));
        let market = ctx.world.get_mut::<MarketStore>();
        let cell = market.try_find_cell(site as usize, good).unwrap();
        let lots = market.quote_owned(cell, Account::Player(currency), i32::MAX);
        if !lots.is_empty() {
            assert!(market.consume_owned(cell, &lots));
        }
        market.price[cell] = price;
        market.good_weight[good as usize] = 1;
        market.good_size[good as usize] = 1;
        if stock > 0 {
            assert!(market.consign_owned(cell, seller, stock));
        }
        assert_eq!(market.owned_units(cell), stock);
        Self {
            sim,
            good,
            site,
            currency,
            bank,
            cell,
        }
    }

    fn order(&self, quantity: i32, max_debit: i64, reference: u64) -> Order {
        Order {
            session: 7,
            actor: 1,
            turn: self.sim.turn(),
            revision: self.sim.context().commands.len(),
            site: self.site,
            command: self.buy(quantity),
            reference,
            funding: Some(Funding {
                currency: self.currency,
                allow_deposit: false,
                max_debit,
            }),
        }
    }
    fn outcomes(&self) -> &[Outcome] {
        self.sim.context().commands.outcomes()
    }
    fn cash(&self) -> i64 {
        local_coins(self.sim.context())
    }
    fn buy(&self, quantity: i32) -> P {
        P::BuyGoods {
            good: self.good,
            quantity,
            pay_from_deposit: false,
        }
    }
    fn execute(&mut self) {
        CommandSystem.execute(self.sim.context_mut()).unwrap();
    }
    fn price(&mut self, price: i32) {
        self.sim.context_mut().world.get_mut::<MarketStore>().price[self.cell] = price;
    }
}

#[test]
fn settlement_rechecks_the_confirmed_ceiling() {
    for (cost, expected) in [(30, 70), (31, 100)] {
        let mut m = Market::new(1, 30, 100);
        let order = m.order(1, 30, 1);
        let quote = order.preview(&mut m.sim, 7, 1).unwrap();
        assert_eq!(quote.position.error, None);
        assert_eq!(quote.projected.trades[0].price, 30);
        order.submit(&mut m.sim, 7, 1).unwrap();
        m.price(cost);
        m.execute();
        if cost == 31 {
            let mut control = Market::new(1, 30, 100);
            control.price(31);
            unchanged(&mut m, control, "LIMIT_EXCEEDED");
        } else {
            assert_eq!(m.outcomes(), [quote.projected]);
        }
        assert_eq!(
            m.cash(),
            expected,
            "a 30 coin authorization cannot pay {cost}"
        );
    }
}
fn unchanged(m: &mut Market, mut control: Market, reason: &str) {
    control.execute();
    assert_eq!(
        m.sim.context().services.try_get::<ScenarioRules>(),
        control.sim.context().services.try_get::<ScenarioRules>()
    );
    m.sim.context_mut().dispatch_events().unwrap();
    let events = m.sim.context().events.turn_log();
    assert_eq!(
        events
            .iter()
            .filter_map(|e| e.as_ref().as_any().downcast_ref::<CommandRejected>())
            .map(|e| e.reason.as_str())
            .collect::<Vec<_>>(),
        [reason]
    );
    assert!(
        m.sim.save() == control.sim.save(),
        "world changed on refusal"
    );
    assert_eq!(m.outcomes().len(), 1);
    let outcome = &m.outcomes()[0];
    assert_eq!(outcome.order.reference, 1);
    assert_eq!(outcome.error.as_deref(), Some(reason));
    assert!(outcome.trades.is_empty() && outcome.cash.is_empty() && outcome.deposit.is_none());
    assert!(m.sim.context().commands.applied_this_turn().is_empty());
}

#[test]
fn uncapped_preview_and_prequeue_refusals() {
    let mut m = Market::new(5, 10, 100);
    let mut raw = m.order(5, 30, 1);
    raw.funding = None;
    assert_eq!(
        raw.preview(&mut m.sim, 7, 1).unwrap().projected.cash,
        [(m.currency, -50)]
    );
    assert_eq!(
        raw.submit(&mut m.sim, 7, 1).unwrap_err().reason,
        "CONSENT_REQUIRED"
    );
    for quantity in [4, 5] {
        assert_eq!(
            m.order(quantity, 30, 1)
                .submit(&mut m.sim, 7, 1)
                .unwrap_err()
                .reason,
            "LIMIT_EXCEEDED"
        );
    }
    assert_eq!(
        m.order(1, 30, 0)
            .submit(&mut m.sim, 7, 1)
            .unwrap_err()
            .reason,
        "REFERENCE_REQUIRED"
    );
    assert_eq!(
        m.order(1, 30, 1)
            .submit(&mut m.sim, 8, 1)
            .unwrap_err()
            .reason,
        "SESSION_CHANGED"
    );
    assert!(m.sim.context().commands.is_empty() && m.outcomes().is_empty());
    assert_eq!(m.cash(), 100);
}

#[test]
fn stock_limits_purchase_and_invalidates_old_quotes() {
    let mut m = Market::new(3, 10, 100);
    let a = m.order(5, 30, 1);
    let b = m.order(5, 30, 2);
    let preview = a.preview(&mut m.sim, 7, 1).unwrap();
    assert!(preview.eligible(&m.sim, 7, 1));
    assert_eq!(preview.projected.trades[0].filled, 3);
    assert_eq!(
        a.submit(&mut m.sim, 7, 1),
        Ok(Accepted {
            reference: 1,
            revision: 1
        })
    );
    assert!(!preview.eligible(&m.sim, 7, 1));
    assert_eq!(
        b.submit(&mut m.sim, 7, 1).unwrap_err().reason,
        "STALE_REVISION"
    );
    assert_eq!(
        m.order(4, 30, 1)
            .submit(&mut m.sim, 7, 1)
            .unwrap_err()
            .reason,
        "REF_CONFLICT"
    );
    let second = m.order(5, 30, 2).preview(&mut m.sim, 7, 1).unwrap();
    assert!(!second.eligible(&m.sim, 7, 1));
    assert_eq!(m.cash(), 100);
    m.sim.context_mut().clock_mut().advance();
    m.execute();
    assert_eq!(m.cash(), 70);
    let mut expected = preview.projected;
    expected.execution_turn = 26;
    expected.trades[0].turn = 26;
    assert_eq!(m.outcomes(), [expected]);
    assert_eq!(
        P::from_command(m.sim.context().commands.applied_this_turn()[0].as_ref()),
        Some(m.buy(5))
    );
}

#[test]
fn queued_projection_is_reversible_and_cash_bounds_the_second_fill() {
    for (cash, units) in [(70, 2), (100, 5)] {
        let mut m = Market::new(10, 10, cash);
        assert_eq!(
            m.order(5, 50, 1).submit(&mut m.sim, 7, 1),
            Ok(Accepted {
                reference: 1,
                revision: 1
            })
        );
        let b = m.order(5, 50, 2);
        check_projection(&mut m, &b, units);
        assert_eq!(
            b.submit(&mut m.sim, 7, 1),
            Ok(Accepted {
                reference: 2,
                revision: 2
            })
        );
        m.execute();
        assert_eq!(m.cash(), 0);
        assert_eq!(
            m.sim
                .world()
                .get::<CargoTable>()
                .quantity_of(PLAYER_CART, m.good),
            5 + units
        );
        assert_eq!(m.outcomes().len(), 2);
        for (i, n) in [5, units].into_iter().enumerate() {
            let result = &m.outcomes()[i];
            assert_eq!(result.order.reference, i as u64 + 1);
            assert_eq!(result.cash, [(m.currency, -10 * i64::from(n))]);
            assert_eq!(result.trades.len(), 1);
            assert_eq!(result.trades[0].filled, n);
        }
    }
}

#[test]
fn exhaustion_at_execution_records_one_rejection() {
    let mut m = Market::new(10, 10, 100);
    for r in 1..=2 {
        m.order(5, 50, r).submit(&mut m.sim, 7, 1).unwrap();
    }
    let market = m.sim.context_mut().world.get_mut::<MarketStore>();
    let lots = market.quote_owned(m.cell, Account::Player(m.currency), 5);
    assert!(market.consume_owned(m.cell, &lots));
    m.execute();
    assert_eq!(m.cash(), 50);
    assert_eq!(m.outcomes().len(), 2);
    let refused = &m.outcomes()[1];
    assert_eq!(refused.order.reference, 2);
    assert!(refused.error.as_ref().unwrap().contains("no stock"));
    assert!(refused.cash.is_empty() && refused.trades.is_empty() && refused.deposit.is_none());
}

#[test]
fn deposit_permission_is_checked_again_before_withdrawal() {
    for allow in [false, true] {
        let mut m = Market::new(1, 30, 100);
        let mut order = m.order(1, 30, 1);
        order.command = P::BuyGoods {
            good: m.good,
            quantity: 1,
            pay_from_deposit: true,
        };
        order.funding.as_mut().unwrap().allow_deposit = allow;
        order.submit(&mut m.sim, 7, 1).unwrap();
        m.sim.context_mut().world.get_mut::<PlayerState>().coins[m.currency as usize] = 10;
        m.execute();
        if allow {
            let o = &m.outcomes()[0];
            assert_eq!(o.cash, [(m.currency, -10)]);
            assert_eq!(o.deposit, Some((m.bank, -20)));
            assert_eq!(m.sim.world().get::<BankState>().reserve[m.bank], 980);
        } else {
            unchanged(&mut m, Market::new(1, 30, 10), "FUNDING_CHANGED");
        }
    }
}

#[test]
fn currency_change_precedes_settlement() {
    let mut m = Market::new(1, 30, 100);
    let mut control = Market::new(1, 30, 100);
    m.order(1, 30, 1).submit(&mut m.sim, 7, 1).unwrap();
    for market in [&mut m, &mut control] {
        market
            .sim
            .context_mut()
            .services
            .get_mut::<NodeTable>()
            .continent[market.site as usize] = 1 - market.currency;
    }
    m.execute();
    unchanged(&mut m, control, "FUNDING_CHANGED");
}

#[test]
fn licence_changes_sell_eligibility_only_at_the_new_revision() {
    let mut m = Market::new(0, 100, 100000);
    let ctx = m.sim.context_mut();
    let row = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), m.site) as usize;
    let policy = ctx.world.get_mut::<PolicyState>();
    policy.licensed[row * policy.base_good_count + m.good as usize / QualityGrade::COUNT] = 1;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, m.good, 1);
    let market = ctx.world.get_mut::<MarketStore>();
    market.good_base_price[m.good as usize] = 100;
    market.good_base_demand[m.good as usize] = 30000;
    let groups = ctx.world.get_mut::<GroupTable>();
    let buyer = groups.add_wholesaler(m.site) as usize;
    groups.cash[buyer] = 10000;
    let mut sell = m.order(1, 0, 2);
    sell.command = P::SellGoods {
        good: m.good,
        quantity: 1,
    };
    sell.funding = None;
    let old = sell.preview(&mut m.sim, 7, 1).unwrap();
    assert!(old.position.error.as_ref().unwrap().contains("license"));
    let license = Order {
        command: P::BuyLicense { good: m.good },
        reference: 1,
        ..sell.clone()
    };
    assert_eq!(
        license.submit(&mut m.sim, 7, 1),
        Ok(Accepted {
            reference: 1,
            revision: 1
        })
    );
    sell.revision = 1;
    let new = sell.preview(&mut m.sim, 7, 1).unwrap();
    assert_eq!(new.position.error, None);
    for replies in [[&old, &new], [&new, &old]] {
        let enabled: Vec<_> = replies
            .into_iter()
            .filter(|p| p.eligible(&m.sim, 7, 1))
            .map(|p| p.revision)
            .collect();
        assert_eq!(enabled, [1]);
    }
    assert_eq!(m.cash(), 100000);
    assert!(m.outcomes().is_empty());
    m.sim
        .context_mut()
        .world
        .get_mut::<GroupTable>()
        .cash
        .fill(0);
    assert!(!sell
        .preview(&mut m.sim, 7, 1)
        .unwrap()
        .eligible(&m.sim, 7, 1));
}

#[test]
fn protected_opening_is_still_waiting_after_refusal() {
    let mut m = Market::new(1, 30, 100);
    let mut control = Market::new(1, 30, 100);
    for market in [&mut m, &mut control] {
        let ctx = market.sim.context_mut();
        ctx.world.get_mut::<GroupTable>().cash.fill(1000);
        ctx.world
            .get_mut::<fes_sim::agents::NobleState>()
            .cash
            .fill(1000);
        ctx.services
            .add(ScenarioRules {
                opening: Opening::Waiting,
                ..ScenarioRules::scenario()
            })
            .unwrap();
    }
    m.order(1, 30, 1).submit(&mut m.sim, 7, 1).unwrap();
    m.price(31);
    control.price(31);
    m.execute();
    unchanged(&mut m, control, "LIMIT_EXCEEDED");
    assert_eq!(
        m.sim.context().services.get::<ScenarioRules>().opening,
        Opening::Waiting
    );
}

fn check_projection(m: &mut Market, b: &Order, units: i32) {
    let saved = m.sim.save();
    for _ in 0..2 {
        let p = b.preview(&mut m.sim, 7, 1).unwrap();
        assert_eq!(p.revision, 1);
        assert_eq!(p.projected.trades[0].filled, units);
        assert!(saved == m.sim.save());
        assert!(m.outcomes().is_empty());
    }
}
