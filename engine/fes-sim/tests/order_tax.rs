//! The luxury tax on orders of households (regional guilds design 8.3, RB4) on each way goods are
//! brought to them: by a merchant, by the flows of places that are not detailed, by the player.
//! A maker's output is in `makers_answer`, a load that arrives in `order_tests` of the merchants.
use crate::common::fiscal::turn_records;
use crate::common::{clear_market_cell, coin_gap};
use crate::requests_aggregate as flows;
use crate::requests_merchants as groups;
use crate::requests_player as player;

use fes_core::{Fx, GoodId};
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::settle::withdraw_facility;
use fes_sim::agents::requests::{request_id, NewRequest, Poster, RequestBoard};
use fes_sim::agents::MerchantSystem;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, GoodsRecord, Record, TransferKind};
use fes_sim::testing::company_tax::{company, put_under_company, revenue_and_fees};
use fes_sim::testing::requests::make_semi;
use fes_sim::world::NodeTolls;
use fes_sim::{PlayerCommand, Simulation, System};

/// The households of a place in the stead of its workshop: they order the same at the same reward.
pub(crate) struct Town {
    pub(crate) sim: Simulation,
    poster: Poster,
    good: i32,
    /// All that is laid in.
    coins: i64,
    gap: Vec<i64>,
}

impl Town {
    fn instead_of(sim: Simulation, f: usize) -> Self {
        let q = sim.world().get::<RequestBoard>().requests()[0];
        Self::ordering(sim, f, (q.open, q.reward))
    }

    fn ordering(sim: Simulation, f: usize, terms: (i64, i64)) -> Self {
        let good = sim.world().get::<RequestBoard>().requests()[0].good;
        Self::ordering_good(sim, f, good, terms)
    }

    pub(crate) fn ordering_good(
        mut sim: Simulation,
        f: usize,
        good: i32,
        (quantity, reward): (i64, i64),
    ) -> Self {
        let (turn, q) = (sim.turn(), sim.world().get::<RequestBoard>().requests()[0]);
        let coins = quantity * reward;
        let ctx = sim.context_mut();
        withdraw_facility(&mut ctx.world, &mut ctx.events, turn, f);
        let payer = Account::Households(q.node);
        let payer = Account::Households(payer.node(&ctx.world));
        let kind = TransferKind::Seeding;
        transfer(&mut ctx.world, Account::Genesis, payer, coins, kind);
        let poster = Poster::Town(q.node);
        let new = NewRequest {
            poster,
            node: q.node,
            good,
            min_grade: GoodId(good).grade(),
            quantity,
            reward,
            posted: q.posted,
            deadline: q.deadline,
        };
        let paid = [(payer, coins)];
        make_semi(&mut ctx.services, good);
        open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
        let gap = coin_gap(&sim);
        Self {
            sim,
            poster,
            good,
            coins,
            gap,
        }
    }

    fn escrow(&self) -> Account {
        Account::RequestEscrow(request_id(self.poster, self.good))
    }

    /// Weeks until the order has paid; the payments of that week.
    pub(crate) fn payments(&mut self) -> Vec<Record> {
        let own = self.escrow();
        for _ in 0..12 {
            self.sim.step().expect("step");
            assert_eq!(coin_gap(&self.sim), self.gap, "coins stay");
            let mut records = turn_records(&self.sim);
            records.retain(|r| r.payer == own && r.kind != TransferKind::Withdraw);
            if !records.is_empty() {
                return records;
            }
        }
        panic!("nobody brought anything");
    }

    fn due(&self, coins: i64) -> i64 {
        let config = &self.sim.context().services.database.config;
        Fx::mul_int_clamped(coins, config.luxury_tax.raw())
    }

    /// The state gets the tax on all that was paid, once; what the others got.
    fn assert_taxed(&self, records: &[Record]) -> i64 {
        let total: i64 = records.iter().map(|r| r.amount).sum();
        let taxes = records.iter().filter(|r| r.kind == TransferKind::Tax);
        let taxes: Vec<_> = taxes.map(|r| (r.payee, r.amount)).collect();
        assert!(
            matches!(taxes[..], [(Account::BankReserve(_), due)] if due == self.due(total)),
            "{taxes:?} of {total}"
        );
        total - taxes[0].1
    }

    /// What the books of `seller` show for what the households ordered.
    fn sold(&self, seller: Account) -> i64 {
        let Poster::Town(node) = self.poster else {
            unreachable!("a town posts");
        };
        let homes = Account::Households(Account::Households(node).node(self.sim.world()));
        let goods = self.sim.world().journal.goods().iter();
        let sold = (seller, homes, self.good, self.sim.turn() - 1);
        let own = |sale: &&GoodsRecord| (sale.seller, sale.buyer, sale.good, sale.turn) == sold;
        goods.filter(own).map(|sale| sale.value).sum()
    }
}

#[test]
fn a_merchant_gets_the_rest_of_the_reward() {
    let s = groups::scene(&[], 4_000, true);
    let (merchant, units) = (Account::Merchant(s.a as i32), groups::UNITS);
    let mut town = Town::instead_of(s.sim, s.f);
    let reward = town.coins / units;
    let records = town.payments();
    let rest = town.assert_taxed(&records);
    assert_eq!((rest + town.due(town.coins)) % reward, 0, "whole units");
    let got = |r: &&Record| (r.payee, r.kind) == (merchant, TransferKind::Purchase);
    assert_eq!(records.iter().find(got).map(|r| r.amount), Some(rest));
    assert_eq!(town.sold(merchant), rest);
}

#[test]
fn a_flow_pays_it_out_of_its_margin() {
    let s = flows::scene(&[], 20, 60, 1, 1);
    let source = s.source;
    let mut town = Town::instead_of(s.sim, s.f);
    let records = town.payments();
    town.assert_taxed(&records);
    let seller = Account::Households(Account::Households(source).node(town.sim.world()));
    let of = |kind| records.iter().filter(move |r| r.kind == kind);
    let price: i64 = of(TransferKind::Purchase).map(|r| r.amount).sum();
    assert_eq!(town.sold(seller), price, "the source gets its price");
    assert!(of(TransferKind::Fee).all(|r| r.amount > 0));
}

/// The order books what is left after the luxury tax, so company tax deducts nothing more for it:
/// the fees are those the merchant paid itself.
#[test]
fn company_tax_of_a_merchant_counts_the_luxury_tax_once() {
    let mut s = groups::scene(&[], 4_000, true);
    let merchant = Account::Merchant(s.a as i32);
    put_under_company(s.sim.context_mut(), merchant);
    let mut town = Town::instead_of(s.sim, s.f);
    let records = town.payments();
    let rest = town.assert_taxed(&records);
    let fees = turn_records(&town.sim).into_iter().filter(|r| {
        let kinds = [TransferKind::RouteFee, TransferKind::Fee];
        r.payer == merchant && kinds.contains(&r.kind)
    });
    let fees: i64 = fees.map(|r| r.amount).sum();
    let week = town.sim.turn() - 1;
    let booked = revenue_and_fees(town.sim.world(), merchant, week);
    assert_eq!(booked, (rest, fees));
}

/// The flow bears the tax: the books of a company that sold to it show its price and no fee.
#[test]
fn company_tax_of_a_flows_source_knows_no_luxury_tax() {
    let mut s = flows::scene(&[], 20, 60, 1, 1);
    let ctx = s.sim.context_mut();
    let seller = Account::Group(company(ctx, s.source));
    let ordered = ctx.world.get::<RequestBoard>().requests()[0].open as i32;
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(s.source as usize, s.good).unwrap();
    clear_market_cell(markets, cell);
    assert!(markets.consign_owned(cell, seller, ordered));
    let mut town = Town::instead_of(s.sim, s.f);
    let records = town.payments();
    town.assert_taxed(&records);
    let goods = records.iter().filter(|r| r.kind == TransferKind::Purchase);
    let price: i64 = goods.map(|r| r.amount).sum();
    assert!(price > 0);
    assert_eq!(town.sold(seller), price);
    let (world, week) = (town.sim.world(), town.sim.turn() - 1);
    let sales = world.journal.goods().iter();
    let sales = sales.filter(|sale| (sale.seller, sale.turn) == (seller, week));
    let sold: i64 = sales.map(|sale| sale.value).sum();
    assert_eq!(revenue_and_fees(world, seller, week), (sold, 0));
}

#[test]
fn a_flow_leaves_an_order_that_the_tax_makes_worthless() {
    // The reward is four prices: with nine tenths off, it is less than one.
    let rows = ["households.luxury_tax_permille,900"];
    let s = flows::scene(&rows, 20, 60, 1, 1);
    let mut town = Town::instead_of(s.sim, s.f);
    town.sim.step().expect("step");
    let own = town.escrow();
    assert!(turn_records(&town.sim).iter().all(|r| r.payer != own));
}

/// A flow with a hundred units and no least margin looks at an order for 1,034 coins a unit, a tenth
/// of which is due, at a place of figure 410. The road charges less than a coin, no toll. What it
/// paid, the tax and what stayed with the flow.
fn hundred_units_at(price: i32) -> Vec<Record> {
    let ranks = ["continent", "nation", "region", "city", "village"];
    let minds = ["cautious", "normal", "aggressive"];
    let rows: Vec<String> = (ranks
        .map(|rank| format!("{rank}.max_weight,1000000"))
        .into_iter())
    .chain(minds.map(|mind| format!("{mind}.min_margin_permille,0")))
    .chain([0, 1, 2].map(|vehicle| format!("vehicle{vehicle}.cost_permille,1")))
    .chain(["flow_permille,1000".to_owned()])
    .map(|row| format!("merchants.{row}"))
    .chain(["households.luxury_tax_permille,100".to_owned()])
    .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let s = flows::scene(&rows, 20, 100, 1, 1);
    let mut town = Town::ordering(s.sim, s.f, (1_000_000, 1_034));
    let (own, Poster::Town(node)) = (town.escrow(), town.poster) else {
        unreachable!("a town posts");
    };
    let ctx = town.sim.context_mut();
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(0);
    tolls.specialty_surcharge.fill(0);
    let home = Account::Households(node).node(&ctx.world) as usize;
    let books = ctx.world.get_mut::<Discontent>();
    (books.figure[home], books.free[home]) = (410, true);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(s.source as usize, s.good).unwrap();
    markets.price[cell] = price;
    let first = ctx.world.journal.records().len();
    MerchantSystem::default().execute(ctx).expect("a week");
    assert_eq!(coin_gap(&town.sim), town.gap, "coins stay");
    let records = town.sim.world().journal.records()[first..].iter();
    records.filter(|r| r.payer == own).copied().collect()
}

/// One unit pays 81, a hundred pay 8,221: 121 more than a hundred times as much.
#[test]
fn a_flow_weighs_a_unit_by_the_tax_of_a_lot() {
    let left = hundred_units_at(952);
    assert_eq!(left, [], "the lot would cost 21 coins more than it brings");
    let of = |kind| {
        let records = hundred_units_at(950);
        let paid = records.into_iter().filter(|r| r.kind == kind);
        paid.map(|r| r.amount).sum::<i64>()
    };
    assert_eq!(of(TransferKind::Purchase), 95_000);
    assert_eq!(of(TransferKind::Tax), 8_221);
    let rest = of(TransferKind::Wage) + of(TransferKind::Fee);
    assert_eq!(rest, 103_400 - 95_000 - 8_221);
}

#[test]
fn the_player_gets_the_rest_of_the_reward() {
    let s = player::scene(player::UNITS as i32, false);
    let mut town = Town::instead_of(s.sim, s.f);
    let take = PlayerCommand::TakeRequest {
        request: request_id(town.poster, town.good),
        quantity: player::UNITS,
    };
    town.sim.queue(take.into_command());
    let records = town.payments();
    let rest = town.assert_taxed(&records);
    assert_eq!(rest, town.coins - town.due(town.coins));
    let [seller] = records
        .iter()
        .filter(|r| r.kind == TransferKind::Purchase)
        .map(|r| r.payee)
        .collect::<Vec<_>>()[..]
    else {
        panic!("one seller: {records:?}");
    };
    assert!(matches!(seller, Account::Player(_)));
    assert_eq!(town.sold(seller), rest);
}
