//! Whole shares are subscribed before the first coin leaves a purse (NC21).
use crate::common::assert_saved_and_loaded;
use crate::company_guilds::millers;
use crate::company_kinds::{cost, fund, town};
use crate::era_founding::Town;
use fes_sim::agents::companies::shares::{merchant_holder, CompanyShareTable};
use fes_sim::agents::companies::{Companies, CompanyFounded, CompanyKind};
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::private_banks::fund::{fund_holder, FundTable};
use fes_sim::agents::{GroupTable, PrivateBanks};
use fes_sim::stats::statement_history::published;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::share_offer;
use fes_sim::testing::dispatch_alone;
use std::sync::Arc;

fn funds(t: &mut Town, amounts: [i64; 2]) -> [i32; 2] {
    let mut banks = t
        .sim
        .world()
        .get::<PrivateBanks>()
        .of_nation(t.nation() as i32);
    banks.sort();
    let table = t.sim.context_mut().world.get_mut::<FundTable>();
    table.coins.fill(0);
    for (bank, amount) in banks.into_iter().zip(amounts) {
        table.coins[bank as usize] = amount;
    }
    banks
}

#[test]
fn with_one_coin_too_few_in_the_funds_nothing_happens() {
    let mut t = town();
    let amount = cost();
    let price = 1 + (amount - 1) / 1000;
    fund(&mut t, [400 * price]);
    funds(&mut t, [600 * price - 1, 0]);
    let row = t.sim.world().get::<GroupTable>().count();
    let before = t.sim.world().get::<FundTable>().coins.clone();
    assert!(t.run(&mut InvestmentSystem::default()).is_empty());
    let world = t.sim.world();
    assert_eq!(world.get::<GroupTable>().count(), row);
    assert_eq!(world.get::<CompanyShareTable>().count(), 0);
    assert_eq!(world.get::<FundTable>().coins, before);
    assert!(!world
        .journal
        .records()
        .iter()
        .any(|r| r.kind == TransferKind::ShareIssue));
}

#[test]
fn the_founders_need_their_part_in_whole_shares() {
    let mut t = town();
    let [a, b] = funds(&mut t, [400_000, 400_000]);
    let nation = t.nation() as i32;
    let plan = |t: &Town, cost, spare: &[i64]| share_offer(t.sim.context(), cost, spare, nation);
    assert!(plan(&t, 507_001, &[30_450; 5]).is_none());
    let offer = plan(&t, 507_001, &[30_480; 5]).unwrap();
    assert_eq!(offer.price, 508);
    assert_eq!(offer.founders, [60; 5]);
    assert_eq!(offer.funds, [(a, 700)]);
    Arc::make_mut(&mut t.sim.context_mut().services.database)
        .config
        .company
        .shares = 500;
    assert!(plan(&t, 50_000, &[14_999]).is_none());
    let offer = plan(&t, 50_000, &[15_000]).unwrap();
    assert_eq!(offer.founders, [150]);
    assert_eq!(offer.funds, [(a, 350)]);
    funds(&mut t, [10_000, 25_000]);
    assert_eq!(
        plan(&t, 50_000, &[15_000]).unwrap().funds,
        [(b, 250), (a, 100)]
    );
}

#[test]
fn the_coins_too_many_are_the_first_cash_of_the_company() {
    let mut t = town();
    let amount = cost();
    let shares = 997;
    Arc::make_mut(&mut t.sim.context_mut().services.database)
        .config
        .company
        .shares = shares;
    let price = 1 + (amount - 1) / shares;
    let paid = price * shares;
    assert!(paid > amount);
    let [founder] = fund(&mut t, [400 * price]);
    let Account::Merchant(row) = founder else {
        unreachable!()
    };
    let [a, b] = funds(&mut t, [200 * price, 397 * price]);
    let rows = t.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    let group = t.table().group[rows[0]];
    let world = t.sim.world();
    let firm = world.get::<Companies>().get(group).unwrap();
    assert_eq!(firm.kind, CompanyKind::JointStock);
    assert_eq!(firm.shares, shares);
    assert_eq!(
        world.get::<GroupTable>().cash[group as usize],
        paid - amount
    );
    assert!(firm.members.is_empty());
    let reg = world.get::<CompanyShareTable>();
    assert_eq!(reg.held(group, merchant_holder(row)), 400);
    assert_eq!(reg.held(group, fund_holder(b)), 397);
    assert_eq!(reg.held(group, fund_holder(a)), 200);
    assert!(published(t.sim.context(), group as usize).is_some());
    dispatch_alone(t.sim.context_mut()).unwrap();
    let founding = t
        .sim
        .context()
        .events
        .turn_log()
        .iter()
        .find_map(|e| e.as_any().downcast_ref::<CompanyFounded>())
        .unwrap();
    assert_eq!(
        founding.owners,
        [
            (founder, 400),
            (Account::BankFund(b), 397),
            (Account::BankFund(a), 200)
        ]
    );
    assert_saved_and_loaded(&t.sim);
}

#[test]
fn a_guild_that_can_pay_comes_before_the_market() {
    let amount = cost();
    let mut t = millers([amount * 2 / 3, amount / 2]).0;
    fund(&mut t, [amount / 2]);
    funds(&mut t, [amount, amount]);
    let rows = t.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    let group = t.table().group[rows[0]];
    let world = t.sim.world();
    assert_eq!(
        world.get::<Companies>().get(group).unwrap().kind,
        CompanyKind::LimitedCompany
    );
    assert_eq!(world.get::<CompanyShareTable>().count(), 0);
}

#[test]
fn founding_obeys_the_prudent_funds_wait_and_national_border() {
    use fes_sim::agents::dispositions::Dispositions;
    use fes_sim::agents::AssetMarkets;
    let mut t = town();
    let nation = t.nation() as i32;
    let [postal, trade] = t.sim.world().get::<PrivateBanks>().of_nation(nation);
    let ctx = t.sim.context_mut();
    let funds = ctx.world.get_mut::<FundTable>();
    funds.coins.fill(1_000_000);
    funds.coins[postal as usize] = 0;
    ctx.world.get_mut::<Dispositions>().set_style(trade, 1);
    let markets = ctx.world.get_mut::<AssetMarkets>();
    let stock = markets.stock(markets.nation_continent[nation as usize]);
    markets.quarter_premium[stock] = fes_core::Fx::from_int(2).raw();
    assert!(share_offer(ctx, 100_000, &[40_000], nation).is_none());
    ctx.world.get_mut::<AssetMarkets>().quarter_premium[stock] = fes_core::Fx::ONE.raw();
    assert_eq!(
        share_offer(ctx, 100_000, &[40_000], nation).unwrap().funds,
        [(trade, 600)]
    );
}

#[test]
fn the_largest_founder_sets_the_habit_even_if_funds_hold_more() {
    use fes_sim::agents::groups::{group_start_cash, HABIT_FRUGAL, KIND_PRIVATE_ENTERPRISE};
    use fes_sim::agents::money_ledger::family_at_node;
    let mut t = town();
    let price = 1 + (cost() - 1) / 1000;
    let row = family_at_node(t.sim.world(), t.node) as usize;
    let ctx = t.sim.context_mut();
    let keep = group_start_cash(&ctx.services.database.config, KIND_PRIVATE_ENTERPRISE);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.aid_habit[row] = HABIT_FRUGAL;
    groups.cash[row] = keep + 300 * price;
    fund(&mut t, [100 * price]);
    funds(&mut t, [600 * price, 0]);
    let rows = t.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    let group = t.table().group[rows[0]];
    assert_eq!(
        t.sim
            .world()
            .get::<CompanyShareTable>()
            .held(group, row as i32),
        300
    );
    assert_eq!(
        t.sim.world().get::<GroupTable>().aid_habit[group as usize],
        HABIT_FRUGAL
    );
}
