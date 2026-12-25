//! C# `MerchantSaleTests` ported: a group weighs selling here against carrying the load on
//! (DEC-093), sells to households first (DEC-124), with cover (DEC-099).
use crate::common;

use common::{build_sample, continent_count, continent_money};
use fes_core::QualityGrade;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::KIND_COMPANY;
use fes_sim::agents::merchants::traits::{trait_of, AGGRESSIVE, EXPEDITION};
use fes_sim::agents::{
    AgentTable, BillRoom, BillTable, CargoTable, ContractTable, GroupTable, MerchantSystem,
    MerchantTripStats, PrivateBanks, PurseState,
};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::Simulation;

const PLENTY: i64 = 100_000_000;
const MERCHANT_HOLDER_BASE: i32 = 2 << 28;
const MODE_MANUAL: u8 = 0;

/// One group at the start of a route, every other group still, and no stock at its node.
struct Scene {
    sim: Simulation,
    good: i32,
    a: usize,
    here: i32,
}

struct Options<'a> {
    same_purse: bool,
    bills: bool,
    spread: i32,
    good: &'a str,
    extra: &'a [&'a str],
}

const DEFAULT: Options = Options {
    same_purse: true,
    bills: false,
    spread: 100,
    good: "grain",
    extra: &[],
};

impl Scene {
    fn new(o: Options) -> Self {
        let bills = format!("credit.bill_cap_weeks,{}", if o.bills { 8 } else { 0 });
        let spread = format!("markets.trader_spread_permille,{}", o.spread);
        let mut lines = vec!["lod.mode,1", "merchants.must_act,0", &bills, &spread];
        lines.extend_from_slice(o.extra);
        let mut sim = build_sample(&lines);
        sim.step().expect("step"); // LOD is set on the first turn
        let db = std::sync::Arc::clone(&sim.context().services.database);
        let good = db.try_get_good(o.good, QualityGrade::Mid).expect("good").0;
        let ctx = sim.context();
        let (nodes, routes) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<RouteTable>(),
        );
        let (markets, purses) = (
            ctx.world.get::<MarketStore>(),
            ctx.world.get::<PurseState>(),
        );
        let route = (0..routes.count())
            .find(|&r| {
                let (from, to) = (routes.from[r] as usize, routes.to[r] as usize);
                nodes.continent[from] == nodes.continent[to]
                    && routes.travel_turns[r] <= 2
                    && (purses.node_float[from] == purses.node_float[to]) == o.same_purse
                    && markets.carries(from, good)
                    && markets.carries(to, good)
            })
            .expect("a route");
        let here = routes.from[route];
        let agents = ctx.world.get::<AgentTable>();
        let groups = ctx.world.get::<GroupTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let state = &contracts.intermediation;
        let a = (0..agents.count())
            .find(|&a| {
                let row = a as i32;
                let account = Account::Merchant(row);
                let group = agents.group[a];
                agents.owner[a] == OWNER_NPC
                    && agents.mode[a] == MODE_AUTOMATED
                    && agents.destination[a] < 0
                    && (group < 0 || groups.kind[group as usize] == KIND_COMPANY)
                    && !state.employment.contains_key(&row)
                    && !state.loads.contains_key(&row)
                    && !state.shipments.values().any(|s| s.carrying_row == row)
                    && !contracts.detailed_carriage.values().any(|c| c.row == row)
                    && !state.carriage.values().any(|c| c.carrier == account)
                    && !state.agencies.values().any(|c| c.agent_row == row)
                    && !contracts.seller.contains(&row)
                    && !contracts.buyer.contains(&row)
            })
            .expect("an automated, unbooked NPC row trading on its own account");
        let mut scene = Self { sim, good, a, here };
        scene.stage();
        scene
    }

    fn stage(&mut self) {
        self.sim.context_mut().schedule = fes_sim::schedule::TierSchedule::every_turn();
        let (a, here, holder) = (self.a, self.here, self.holder());
        let w = &mut self.sim.context_mut().world;
        let agents = w.get_mut::<AgentTable>();
        for (i, mode) in agents.mode.iter_mut().enumerate() {
            if i != a {
                *mode = MODE_MANUAL;
            }
        }
        agents.node[a] = here;
        agents.home[a] = here;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.trait_id[a] = trait_of(AGGRESSIVE, EXPEDITION);
        agents.cash[a] = PLENTY;
        w.get_mut::<CargoTable>().clear(holder);
        let markets = w.get_mut::<MarketStore>();
        let start = markets.market_cell_start[here as usize] as usize;
        let end = start + markets.market_cell_count[here as usize] as usize;
        markets.stock[start..end].fill(0);
        for cell in start..end {
            let lots =
                markets.quote_owned(cell, fes_sim::stats::Account::Merchant(a as i32), i32::MAX);
            for lot in lots {
                markets.withdraw_owned(cell, lot.owner, lot.units);
            }
        }
        let n = markets.market_count();
        let groups = w.get_mut::<GroupTable>();
        for node in 0..n as i32 {
            let g = (0..groups.count())
                .find(|&g| {
                    groups.kind[g] == fes_sim::agents::groups::KIND_WHOLESALER
                        && groups.node[g] == node
                })
                .unwrap_or_else(|| groups.add_wholesaler(node) as usize);
            groups.cash[g] = PLENTY;
        }
        let household = self.sim.context_mut().world.get_mut::<HouseholdCash>();
        household.cash.fill(1_000_000_000);
    }

    fn holder(&self) -> i32 {
        MERCHANT_HOLDER_BASE + self.a as i32
    }

    fn agents(&self) -> &AgentTable {
        self.sim.world().get::<AgentTable>()
    }

    fn agents_mut(&mut self) -> &mut AgentTable {
        self.sim.context_mut().world.get_mut::<AgentTable>()
    }

    fn stats(&self) -> &MerchantTripStats {
        self.sim.context().services.get::<MerchantTripStats>()
    }

    fn purse(&self) -> usize {
        self.sim.world().get::<PurseState>().node_float[self.here as usize] as usize
    }

    /// The postal and the trade bank of the group's home nation.
    fn banks(&self) -> [i32; 2] {
        let banks = self.sim.world().get::<PrivateBanks>();
        banks.of_nation(self.purse() as i32)
    }

    fn dealer(&self, node: i32) -> usize {
        let groups = self.sim.world().get::<GroupTable>();
        (0..groups.count())
            .find(|&g| {
                groups.kind[g] == fes_sim::agents::groups::KIND_WHOLESALER && groups.node[g] == node
            })
            .unwrap()
    }

    fn clear_dealer_cash(&mut self) {
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        for (g, &kind) in groups.kind.iter().enumerate() {
            if kind == fes_sim::agents::groups::KIND_WHOLESALER {
                groups.cash[g] = 0;
            }
        }
    }

    fn set_dealer_cash(&mut self, node: i32, coins: i64) {
        let g = self.dealer(node);
        self.sim.context_mut().world.get_mut::<GroupTable>().cash[g] = coins;
    }

    fn list(&mut self, cell: usize, units: i32) {
        let seller = fes_sim::stats::Account::Group(self.dealer(self.here) as i32);
        assert!(self
            .sim
            .context_mut()
            .world
            .get_mut::<MarketStore>()
            .consign_owned(cell, seller, units));
    }

    fn cell(&self, node: i32) -> usize {
        let markets = self.sim.world().get::<MarketStore>();
        markets
            .try_find_cell(node as usize, self.good)
            .expect("cell")
    }

    fn load(&mut self, units: i32, cost: i64) {
        let (holder, good, a) = (self.holder(), self.good, self.a);
        let w = &mut self.sim.context_mut().world;
        w.get_mut::<CargoTable>().change(holder, good, units);
        w.get_mut::<AgentTable>().load_cost[a] = cost;
    }

    /// Observed retail prices and funded orders at the local and reachable markets.
    fn prices(&mut self, here: i32, elsewhere: i32) {
        let routes = self.sim.context().services.get::<RouteTable>().clone();
        let first = routes.out_start[self.here as usize] as usize;
        for k in first..first + routes.out_count[self.here as usize] as usize {
            let to = routes.to[routes.route_index[k] as usize] as usize;
            let markets = self.sim.world().get::<MarketStore>();
            if let Some(cell) = markets.try_find_cell(to, self.good) {
                self.retail_order(cell, elsewhere);
            }
        }
        let own = self.cell(self.here);
        self.retail_order(own, here);
    }

    fn retail_order(&mut self, cell: usize, price: i32) {
        let world = &mut self.sim.context_mut().world;
        let markets = world.get_mut::<MarketStore>();
        markets.price[cell] = price;
        markets.weekly_demand[cell] = 200_000;
        world.get_mut::<HouseholdCash>().pending_units[cell] = 200_000;
    }

    fn run(&mut self) -> &[Record] {
        let ctx = self.sim.context_mut();
        let start = ctx.world.journal.records().len();
        *ctx.services.get_mut::<MerchantTripStats>() = MerchantTripStats::default();
        MerchantSystem::default().run_detailed(ctx);
        &ctx.world.journal.records()[start..]
    }

    fn carried(&self) -> i64 {
        let cargo = self.sim.world().get::<CargoTable>();
        (0..cargo.count())
            .filter(|&r| cargo.holders()[r] == self.holder())
            .map(|r| i64::from(cargo.quantities()[r]))
            .sum()
    }

    fn travelling(&self) -> bool {
        self.agents().destination[self.a] >= 0
    }

    fn money(&self) -> Vec<i64> {
        (0..continent_count(&self.sim))
            .map(|currency| continent_money(&self.sim, currency))
            .collect()
    }

    fn run_with_row_upkeep(&mut self) -> i64 {
        let row = Account::Merchant(self.a as i32);
        self.run()
            .iter()
            .filter(|p| p.payer == row && p.kind == TransferKind::Wage)
            .map(|p| p.amount)
            .sum()
    }
}

#[test]
fn load_worth_more_elsewhere_is_carried_on_and_money_stays_put() {
    let mut s = Scene::new(DEFAULT);
    s.load(10, 100_000);
    s.prices(1_000, 100_000);
    let (money, cash) = (s.money(), s.agents().cash[s.a]);
    s.run();
    assert!(s.travelling());
    assert!(s.carried() > 0);
    assert!(s.agents().cash[s.a] < cash, "the trip is paid for");
    assert_eq!(s.stats().carried_on, 1);
    assert_eq!(s.stats().loss_sales, 0);
    assert_eq!(s.money(), money);
}

#[test]
fn gap_smaller_than_the_trip_sells_here_below_cost_and_counts_the_loss() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 1_000_000);
    s.prices(5_000, 5_000);
    let (money, cash) = (s.money(), s.agents().cash[s.a]);
    s.run();
    assert!(!s.travelling());
    assert_eq!(s.carried(), 0);
    assert_eq!(s.stats().loss_sales, 1);
    assert_eq!(
        s.stats().loss_amount,
        1_000_000 - 100 * 4_900,
        "sold a gold under the price"
    );
    assert_eq!(s.agents().load_cost[s.a], 0);
    assert!(s.agents().cash[s.a] > cash);
    assert_eq!(s.money(), money);
}

#[test]
fn sale_above_cost_is_no_loss() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 100_000);
    s.prices(5_000, 5_000);
    s.run();
    assert_eq!(s.carried(), 0);
    assert_eq!(s.stats().loss_sales, 0);
    assert_eq!(s.stats().loss_amount, 0);
}

#[test]
fn group_that_would_not_last_the_trip_sells_here_whatever_it_loses() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 1_000_000);
    s.prices(1_000, 100_000);
    let weeks = s
        .sim
        .context()
        .services
        .database
        .config
        .merchant_bankrupt_weeks;
    let a = s.a;
    s.agents_mut().cash[a] = -1;
    common::owe_upkeep(&mut s.sim, a, weeks - 1, 1);
    s.run();
    assert_eq!(s.stats().sold, 100 * 900);
    assert_eq!(s.stats().forced_sales, 1);
    assert_eq!(s.stats().loss_sales, 1);
    assert!(s.agents().cash[a] > 0, "the sale saved it");
    let debts = &s.sim.world().get::<ContractTable>().intermediation.debts;
    let debtor = Account::Merchant(a as i32);
    assert!(debts.iter().all(|debt| debt.debtor != debtor), "and paid");
}

#[test]
fn group_in_debt_with_time_left_may_still_carry_on() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 1_000_000);
    s.prices(1_000, 100_000);
    let a = s.a;
    s.agents_mut().cash[a] = -1;
    s.run();
    assert!(s.travelling());
    assert_eq!(s.stats().forced_sales, 0);
}

#[test]
fn traders_who_cannot_pay_are_not_worth_a_trip() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 1_000_000);
    s.prices(1_000, 100_000);
    s.sim
        .context_mut()
        .world
        .get_mut::<GroupTable>()
        .cash
        .fill(0);
    s.sim
        .context_mut()
        .world
        .get_mut::<HouseholdCash>()
        .cash
        .fill(0);
    let cash = s.agents().cash[s.a];
    s.run();
    assert!(
        !s.travelling(),
        "it waits instead of paying for a trip to no buyer"
    );
    assert_eq!(s.carried(), 100);
    assert!(s.agents().cash[s.a] > cash - 100_000, "only upkeep went");
}

#[test]
fn partial_sale_keeps_the_books_of_what_is_left() {
    let mut s = Scene::new(DEFAULT);
    s.load(100, 200_000);
    s.prices(1_000, 1_000);
    s.clear_dealer_cash();
    s.set_dealer_cash(s.here, 50 * 900);
    s.run();
    assert_eq!(s.carried(), 50);
    assert_eq!(s.agents().load_cost[s.a], 100_000);
    assert_eq!(s.stats().loss_sales, 1);
    assert_eq!(s.stats().loss_amount, 100_000 - 50 * 900);
}

#[test]
fn unfunded_sale_keeps_cargo_and_creates_no_bill_even_with_credit_room() {
    for bank_cash in [0, PLENTY] {
        let mut s = Scene::new(Options {
            bills: true,
            ..DEFAULT
        });
        s.load(100, 50_000);
        s.prices(1_000, 1_000);
        s.clear_dealer_cash();
        let purse = s.purse();
        let a = s.a;
        s.agents_mut().hedge_floor[a] = 80_000;
        let room = s.sim.context_mut().world.get_mut::<BillRoom>();
        room.room[purse] = PLENTY;
        let [postal, _] = s.banks();
        s.sim.context_mut().world.get_mut::<GroupTable>().cash[postal as usize] = bank_cash;
        let bills = s.sim.context_mut().world.get_mut::<BillTable>();
        bills.holder.push(a as i32);
        bills.purse.push(purse as i32);
        bills.face.push(6_000);
        bills.due_turn.push(100);
        let before = bills.count();
        let cash = s.agents().cash[a];
        let money = s.money();

        let upkeep = s.run_with_row_upkeep();

        assert_eq!(s.carried(), 100);
        assert_eq!(s.agents().load_cost[a], 50_000);
        assert_eq!(s.agents().hedge_floor[a], 80_000);
        let bills = s.sim.world().get::<BillTable>();
        assert_eq!(bills.count(), before);
        assert_eq!(bills.holder[before - 1], a as i32);
        assert_eq!(bills.face[before - 1], 6_000);
        assert_eq!(s.stats().sold, 0);
        assert_eq!(s.stats().hedge_paid, 0);
        assert!(upkeep > 0);
        assert_eq!(s.agents().cash[a], cash - upkeep);
        assert_eq!(s.stats().loss_sales, 0);
        assert_eq!(s.money(), money);
    }
}

#[test]
fn price_cover_makes_up_a_sale_below_the_floor() {
    let extra = ["merchants.hedge_fee_permille,50"];
    let mut s = Scene::new(Options {
        extra: &extra,
        ..DEFAULT
    });
    s.load(100, 50_000);
    s.prices(1_000, 1_000);
    s.set_dealer_cash(s.here, PLENTY);
    let (a, [_, trade]) = (s.a, s.banks());
    let short = 150_000 - 100 * 900;
    s.sim.context_mut().world.get_mut::<GroupTable>().cash[trade as usize] = 100_000_000;
    s.agents_mut().hedge_floor[a] = 150_000;
    s.agents_mut().hedge_bank[a] = trade;
    let (cash, money) = (s.agents().cash[a], s.money());
    let (bank, row) = (Account::Group(trade), Account::Merchant(a as i32));
    let claims = s
        .run()
        .iter()
        .filter(|r| r.kind == TransferKind::Claim && r.payer == bank);
    let claims: Vec<_> = claims.map(|r| (r.payee, r.amount)).collect();
    assert_eq!(claims, [(row, short)], "the bank pays what is short");
    assert_eq!(s.carried(), 0);
    assert_eq!(s.agents().hedge_floor[a], 0);
    assert_eq!(
        s.sim.world().get::<GroupTable>().cash[trade as usize],
        100_000_000 - short,
        "the claim comes out of the capital of the bank that sold the cover"
    );
    assert!(s.agents().cash[a] > cash + 140_000);
    assert_eq!(s.money(), money);
}

#[test]
fn a_funded_dealer_uses_the_local_bid_without_the_legacy_spread() {
    let mut s = Scene::new(Options {
        spread: 300,
        ..DEFAULT
    });
    s.load(100, 50_000);
    s.prices(1_000, 1_000);
    s.set_dealer_cash(s.here, PLENTY);
    let (cash, money) = (s.agents().cash[s.a], s.money());
    s.run();
    assert_eq!(s.carried(), 0);
    let cash_after = s.sim.world().get::<GroupTable>().cash[s.dealer(s.here)];
    assert_eq!(cash_after, PLENTY - 100 * 900, "a gold under the price");
    assert!(s.agents().cash[s.a] > cash + 100 * 900 - 10_000);
    assert!(s.agents().cash[s.a] < cash + 100 * 900 + 1);
    assert_eq!(s.money(), money);
}

#[test]
fn the_executable_bid_counts_when_judging_a_market() {
    for (retail, buys) in [(1_100, false), (1_900, true)] {
        let mut s = Scene::new(DEFAULT);
        let good = s.good;
        let count = s.sim.world().get::<MarketStore>().market_count();
        for n in 0..count {
            let cell = s.sim.world().get::<MarketStore>().try_find_cell(n, good);
            if let Some(cell) = cell {
                s.retail_order(cell, retail);
            }
        }
        s.prices(1_000, retail);
        let cell = s.cell(s.here);
        s.list(cell, 100);
        s.run();
        assert_eq!(s.carried() > 0, buys);
    }
}

#[test]
fn buying_a_load_enters_its_cost_in_the_books() {
    let mut s = Scene::new(DEFAULT);
    s.prices(1_000, 100_000);
    let cell = s.cell(s.here);
    s.list(cell, 100);
    s.run();
    assert!(s.travelling());
    let stock = i64::from(s.sim.world().get::<MarketStore>().owned_units(cell));
    assert_eq!(s.agents().load_cost[s.a], (100 - stock) * 1_000);
    assert!(s.agents().load_cost[s.a] > 0);
}

#[test]
fn households_buy_necessities_first_even_where_traders_have_no_coins() {
    let mut s = Scene::new(Options {
        good: "bread",
        ..DEFAULT
    });
    s.load(100, 50_000);
    s.prices(1_000, 1_000);
    s.clear_dealer_cash();
    let (here, cell) = (s.here as usize, s.cell(s.here));
    s.sim.context_mut().world.get_mut::<HouseholdCash>().cash[here] = PLENTY;
    let stored = s.sim.world().get::<HouseholdCash>().home_grown[cell];
    let (cash, money) = (s.agents().cash[s.a], s.money());
    let upkeep = s.run_with_row_upkeep();
    assert!(upkeep > 0);
    let bought = i64::from(s.sim.world().get::<HouseholdCash>().home_grown[cell] - stored);
    assert!(bought > 0, "the households took some");
    assert_eq!(s.carried(), 100 - bought);
    assert_eq!(
        s.agents().cash[s.a],
        cash + bought * 1_000 - upkeep,
        "at the price, less upkeep"
    );
    assert_eq!(s.money(), money);
}

#[test]
fn what_households_do_not_need_goes_to_the_traders() {
    let mut s = Scene::new(Options {
        good: "bread",
        ..DEFAULT
    });
    s.load(100_000, 5_000_000);
    s.prices(1_000, 1_000);
    s.set_dealer_cash(s.here, PLENTY);
    let (here, cell) = (s.here as usize, s.cell(s.here));
    s.sim.context_mut().world.get_mut::<HouseholdCash>().cash[here] = PLENTY;
    let stored = s.sim.world().get::<HouseholdCash>().home_grown[cell];
    let (row, dealer) = (Account::Merchant(s.a as i32), s.dealer(s.here) as i32);
    let of_traders = |r: &&Record| r.payer == Account::Group(dealer) && r.payee == row;
    let paid: i64 = s.run().iter().filter(of_traders).map(|r| r.amount).sum();
    let bought = i64::from(s.sim.world().get::<HouseholdCash>().home_grown[cell] - stored);
    assert!(bought < 100_000, "a week's need, not the whole load");
    // It may load bread again for another town.
    assert_eq!(
        paid,
        (100_000 - bought) * 900,
        "the rest sold to the traders"
    );
}

#[test]
fn buying_a_load_keeps_two_weeks_of_upkeep() {
    let mut s = Scene::new(DEFAULT);
    s.prices(1_000, 100_000);
    let (cell, a) = (s.cell(s.here), s.a);
    s.list(cell, 100_000);
    s.agents_mut().cash[a] = 200_000;
    let upkeep = s.run_with_row_upkeep();
    assert!(upkeep > 0);
    assert!(s.agents().load_cost[a] > 0, "it bought");
    assert!(
        s.agents().cash[a] >= upkeep,
        "a week's upkeep is left after paying this week's"
    );
}

#[test]
fn off_sells_all_on_arrival() {
    let extra = ["merchants.weigh_sales,0"];
    let mut s = Scene::new(Options {
        extra: &extra,
        ..DEFAULT
    });
    s.load(100, 1_000_000);
    s.prices(1_000, 100_000);
    s.run();
    assert_eq!(s.stats().sold, 100 * 900);
    assert_eq!(s.stats().carried_on, 0);
}
