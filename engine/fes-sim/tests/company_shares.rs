//! The share register and the value of a joint-stock company (NC22).
use crate::common::companies::{add_workshop, families, merchants, plant, Plant, WORKSHOP};
use crate::common::credibility::{give_claim, records_since};
use crate::common::metals::set_turn;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::asset_prices::{asking_price, households_holder, Refs, PLAYER_HOLDER};
use fes_sim::agents::bond_desk::group_holder;
use fes_sim::agents::companies::{
    shares::{merchant_holder, CompanyShareTable},
    Companies, CompanyKind, CompanyState,
};
use fes_sim::agents::intermediation::{partnership::StakeForm, Debt, DebtKind};
use fes_sim::agents::private_banks::fund::{subscribe, worth_of, FundTable};
use fes_sim::agents::private_banks::term::open_deposit;
use fes_sim::agents::production::upkeep::pass_on_dividends;
use fes_sim::agents::share_capital::{
    lent_share_limit, listing_room, outstanding, with_desk, ShareIssuer,
};
use fes_sim::agents::{
    AgentTable, AssetMarkets, BondTable, ContractTable, GroupTable, NpcLoanTable, PrivateBanks,
    ShareTable,
};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{entry_mut, share_values, stand, stop};
use fes_sim::world::{node_currency, NodeBanks};
use fes_sim::{SimError, Simulation, TurnPipeline};
use Account::{Group, Households};
use CompanyState::{Bankrupt, WindingUp};

struct Firm {
    sim: Simulation,
    company: i32,
    family: i32,
    node: i32,
    nation: i32,
}

impl Firm {
    fn new(cash: i64) -> Self {
        let mut sim = build_sample(&["company.shares,1000"]);
        set_turn(&mut sim, 4);
        let family = families(&sim).next().unwrap();
        let node = sim.world().get::<GroupTable>().node[family as usize];
        let company = plant(
            &mut sim,
            node,
            Plant {
                kind: CompanyKind::JointStock,
                cash,
                ..Plant::default()
            },
        );
        let ctx = sim.context_mut();
        let nation = ctx
            .services
            .get::<NodeBanks>()
            .nation_of(ctx.services.get(), node);
        let firm = entry_mut(&mut ctx.world, company);
        firm.form = StakeForm::Traded;
        firm.shares = 1000;
        ctx.world
            .get_mut::<CompanyShareTable>()
            .add(company, family, 1000);
        Self {
            sim,
            company,
            family,
            node,
            nation,
        }
    }

    fn put(&mut self, holder: i32, count: i64) {
        let table = self.sim.context_mut().world.get_mut::<CompanyShareTable>();
        table.add(self.company, self.family, -count);
        table.add(self.company, holder, count);
    }

    fn refuses(&self) {
        let services = &self.sim.context().services;
        let loaded = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &self.sim.save(),
        );
        assert!(matches!(loaded, Err(SimError::Invalid(_))));
    }

    fn values(&self) -> (i64, Option<i64>, i64) {
        share_values(self.sim.context(), self.company)
    }

    fn shop(&mut self) -> usize {
        add_workshop(&mut self.sim, self.node, self.company, WORKSHOP)
    }
}

#[test]
fn the_shares_come_back_from_a_save_and_bad_ones_are_refused() {
    let mut f = Firm::new(100);
    let merchant = merchants(&f.sim).next().unwrap();
    f.put(merchant_holder(merchant), 400);
    f.put(households_holder(f.nation), 100);
    f.put(PLAYER_HOLDER, 10);
    assert_saved_and_loaded(&f.sim);
    let issuer = ShareIssuer::Company(f.company);
    assert_eq!(
        ShareIssuer::from_code(issuer.code().0, issuer.code().1),
        Some(issuer)
    );
    let ctx = f.sim.context();
    assert_eq!(
        outstanding(&ctx.world, &ctx.services.database.config, issuer),
        1000
    );
    assert_eq!(
        lent_share_limit(&ctx.world, &ctx.services.database.config, issuer),
        0
    );
    let initial = ctx.world.get::<CompanyShareTable>().clone();
    let unknown = merchant_holder(ctx.world.get::<AgentTable>().count() as i32);
    for case in 0..9 {
        let table = f.sim.context_mut().world.get_mut::<CompanyShareTable>();
        *table = initial.clone();
        match case {
            0 => table.count[0] += 1,
            1 => table.holder[0] = unknown,
            2 => table.company[0] = f.family,
            3 => table.holder[0] = table.holder[1],
            4 => {
                let rest = table.count[0];
                table.count[1] += rest;
                table.count[0] = 0;
            }
            5 => table.count[0] = i64::MAX,
            6 => table.since[0] = 1,
            7 => table.holder[0] = f.company,
            _ => table.holder[0] = i32::MAX,
        }
        f.refuses();
    }
}

#[test]
fn a_foreign_fund_cannot_hold_a_domestic_company_in_a_save() {
    let mut f = Firm::new(100);
    let banks = f.sim.world().get::<PrivateBanks>();
    let (home, foreign) = (
        banks.of_nation(f.nation)[0],
        banks.of_nation(i32::from(f.nation == 0))[0],
    );
    f.put(fund_holder(home), 1);
    assert_saved_and_loaded(&f.sim);
    f.put(fund_holder(foreign), 1);
    f.refuses();
}

#[test]
fn a_save_without_the_group_share_register_is_refused() {
    let sim = build_sample(&[]);
    let (header, mut sections) = fes_save::read_save(&sim.save()).unwrap();
    sections.retain(|s| s.key != "agents.company_shares");
    let services = &sim.context().services;
    let save = fes_save::write_save(&header, &sections);
    let loaded = Simulation::load((*services.database).clone(), (*services.map).clone(), &save);
    assert!(matches!(loaded,Err(SimError::MissingSection(key)) if key=="agents.company_shares"));
}

#[test]
fn the_price_is_what_the_company_is_worth_per_share() {
    let mut f = Firm::new(100_000);
    let (company, nation) = (f.company, f.nation);
    let shop = f.shop();
    let other = add_workshop(&mut f.sim, f.node, f.family, WORKSHOP);
    let ctx = f.sim.context_mut();
    let refs = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get(),
        banks: ctx.services.get(),
    };
    let shop_value = asking_price(&ctx.world, refs, shop);
    let bank = ctx.world.get::<PrivateBanks>().of_nation(nation)[0];
    let row = Group(company);
    let markets = ctx.world.get_mut::<AssetMarkets>();
    let exchange = markets.stock(markets.nation_continent[nation as usize]);
    markets.premium[exchange] = Fx::from_int(2).raw();
    ctx.world
        .get_mut::<ShareTable>()
        .add(other as i32, company, 12);
    let held = 12 * fes_sim::agents::asset_prices::share_price(&ctx.world, refs, other);
    let fund = ctx.world.get::<FundTable>().of_bank(bank).unwrap();
    let units = subscribe(&mut ctx.world, fund, row, 3_000);
    let stake = worth_of(units, ctx.world.get::<FundTable>().price[fund]);
    assert!(stake > 0 && held > 0);
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    loans.add(shop as i32, nation, 3000, 3000);
    let bonds = ctx.world.get_mut::<BondTable>();
    bonds.push_holding(!nation, group_holder(company), 2000);
    let issued = bonds.push_holding(company, f.node, 400);
    bonds.interest[issued] = 17;
    let currency = node_currency(ctx.services.get(), f.node);
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: row,
            creditor: Households(f.node),
            currency,
            kind: DebtKind::Commission,
            accrual_turn: 3,
            row: None,
            outstanding: 29,
        });
    assert_eq!(
        open_deposit(
            &mut ctx.world,
            &ctx.services.database.config,
            row,
            bank,
            26,
            4000
        ),
        4000
    );
    give_claim(&mut f.sim, company as usize, nation as usize, 900);
    assert_eq!(row.spendable(f.sim.world()), Some(92_100));
    let worth = shop_value - 3000 + 92_100 + held + stake + 4000 + 900 + 2000 - 400 - 17 - 29;
    assert_eq!(f.values(), (worth, Some(worth / 1000 * 2), worth / 1000));
    stand(&mut f.sim.context_mut().world, company, (WindingUp, false));
    assert_eq!(f.values(), (worth, None, worth / 1000));
}

#[test]
fn the_price_floor_does_not_raise_the_book_value() {
    let mut f = Firm::new(0);
    f.sim
        .context_mut()
        .world
        .get_mut::<BondTable>()
        .add(f.company, f.node, 300);
    assert_eq!(
        f.values(),
        (-300, Some(fes_data::money::LEAST_SHARE_PRICE), 0)
    );
    stand(&mut f.sim.context_mut().world, f.company, (Bankrupt, false));
    assert_eq!(f.values(), (-300, None, 0));
}

#[test]
fn a_joint_stock_company_lists_no_shares_of_its_facilities() {
    let mut f = Firm::new(0);
    let shop = f.shop();
    let ctx = f.sim.context_mut();
    let conf = &ctx.services.database.config;
    assert_eq!(listing_room(&ctx.world, conf, shop), 0);
    assert_eq!(
        lent_share_limit(&ctx.world, conf, ShareIssuer::Facility(shop as i32)),
        0
    );
    let paid = with_desk(ctx, |desk| {
        desk.paid_issue_facility(shop, (Group(f.company), 1_000_000))
    });
    assert_eq!(paid, 0);
}

#[test]
fn a_dividend_goes_by_shares_and_a_family_passes_on_its_part() {
    let mut f = Firm::new(100_000);
    let merchant = merchants(&f.sim).next().unwrap();
    f.put(merchant_holder(merchant), 250);
    let ctx = f.sim.context_mut();
    let mut income = vec![0; ctx.world.get::<GroupTable>().count()];
    income[f.company as usize] = 8_000;
    let share = ctx.services.database.config.group_payout_share;
    let coins = share.mul_int(8_000);
    let start = ctx.world.journal.records().len();
    pass_on_dividends(
        &mut ctx.world,
        ctx.services.get(),
        ctx.services.get(),
        &ctx.services.database,
        &income,
    );
    let rows = records_since(&f.sim, start);
    let paid = |a, b, n| rows.contains(&(a, b, n, TransferKind::Dividend));
    assert!(paid(Group(f.company), Group(f.family), 3 * coins / 4));
    assert!(paid(
        Group(f.company),
        Account::Merchant(merchant),
        coins / 4
    ));
    assert!(paid(
        Group(f.family),
        Households(f.node),
        share.mul_int(3 * coins / 4)
    ));
    assert_conserved(&f.sim, "company payout");
}

#[test]
fn shareholders_pay_nothing_in_a_bankruptcy_and_lose_their_shares() {
    let mut f = Firm::new(4);
    let owner = Group(f.family);
    let before = owner.spendable(f.sim.world());
    let ctx = f.sim.context_mut();
    ctx.world.get_mut::<BondTable>().add(f.company, f.node, 200);
    stop(ctx, f.company, Bankrupt);
    TurnPipeline::new(Vec::new()).advance(ctx).unwrap();
    let world = f.sim.world();
    assert_eq!(owner.spendable(world), before);
    assert!(world.get::<Companies>().get(f.company).is_none());
    assert_eq!(world.get::<CompanyShareTable>().count(), 0);
    assert_conserved(&f.sim, "bankrupt company");
}

#[test]
fn the_last_distribution_leaves_nothing_on_the_old_row() {
    let mut f = Firm::new(101);
    let merchant = merchants(&f.sim).next().unwrap();
    f.put(merchant_holder(merchant), 500);
    let ctx = f.sim.context_mut();
    let first = ctx.world.journal.records().len();
    stop(ctx, f.company, WindingUp);
    TurnPipeline::new(Vec::new()).advance(ctx).unwrap();
    let paid = records_since(&f.sim, first);
    let from = Group(f.company);
    assert!(paid.contains(&(from, Group(f.family), 51, TransferKind::Transfer)));
    assert!(paid.contains(&(
        from,
        Account::Merchant(merchant),
        50,
        TransferKind::Transfer
    )));
    assert_eq!(from.spendable(f.sim.world()), Some(0));
    assert_eq!(f.sim.world().get::<CompanyShareTable>().count(), 0);
    assert_conserved(&f.sim, "last distribution");
}

#[test]
fn a_founder_cannot_also_join_a_second_company() {
    let mut f = Firm::new(10);
    plant(
        &mut f.sim,
        f.node,
        Plant {
            members: vec![(
                Group(f.family),
                50_000,
                fes_sim::agents::intermediation::partnership::Liability::Limited,
            )],
            ..Plant::default()
        },
    );
    f.refuses();
}

#[test]
fn a_dividend_leaves_the_undivided_coin_on_the_row() {
    let mut f = Firm::new(100_000);
    f.put(households_holder(f.nation), 500);
    let ctx = f.sim.context_mut();
    let mut income = vec![0; ctx.world.get::<GroupTable>().count()];
    income[f.company as usize] = 8002;
    let coins = ctx
        .services
        .database
        .config
        .group_payout_share
        .mul_int(8002);
    assert_eq!(coins % 2, 1);
    pass_on_dividends(
        &mut ctx.world,
        ctx.services.get(),
        ctx.services.get(),
        &ctx.services.database,
        &income,
    );
    assert_eq!(
        Group(f.company).spendable(&ctx.world),
        Some(100_000 - (coins - 1))
    );
    assert_conserved(&f.sim, "dividend remainder");
}

use crate::common::bank_kit::refs;
use crate::common::banks::player_at_branch;
use crate::common::credibility::add_supply;
use fes_sim::agents::private_banks::fund::{fund_holder, fund_value};
use fes_sim::agents::share_income::ShareIncome;
use fes_sim::agents::PlayerState;
use fes_sim::commands::private_bank::{BuyCompanyShare, SellCompanyShare};
use fes_sim::stats::disclosure::must_disclose;
use fes_sim::views::CompanyView;
use fes_sim::{Command, CommandResult};

impl Firm {
    fn held(&self, holder: i32) -> i64 {
        self.sim
            .world()
            .get::<CompanyShareTable>()
            .held(self.company, holder)
    }

    fn banks(&self) -> [i32; 2] {
        let mut banks = self
            .sim
            .world()
            .get::<PrivateBanks>()
            .of_nation(self.nation);
        banks.sort();
        banks
    }

    fn at_branch(&mut self) {
        player_at_branch(&mut self.sim, self.nation as usize);
        let world = &mut self.sim.context_mut().world;
        let c = world.get::<AssetMarkets>().nation_continent[self.nation as usize] as usize;
        world.get_mut::<PlayerState>().coins[c] += 1_000_000;
        add_supply(world, c, 1_000_000);
    }
}

#[test]
fn an_order_larger_than_the_households_hold_takes_the_rest_from_the_funds() {
    let mut f = Firm::new(100_000);
    let company = f.company;
    f.at_branch();
    let [first, other] = f.banks();
    let homes = households_holder(f.nation);
    f.put(homes, 5);
    f.put(fund_holder(other), 25);
    f.put(fund_holder(first), 15);
    let price = f.values().1.unwrap();
    let view = CompanyView::of(f.sim.context(), company).unwrap();
    assert_eq!(view.price, Some(price));
    assert_eq!(view.owners.iter().map(|o| o.amount).sum::<i64>(), 1000);
    assert_eq!(view.owners.iter().map(|o| o.permille).sum::<i64>(), 1000);
    let coins = |f: &Firm, b| Account::BankFund(b).spendable(f.sim.world()).unwrap();
    let before = coins(&f, other);
    for count in [0, -1, 46, i64::MAX] {
        assert!(BuyCompanyShare { company, count }
            .validate(f.sim.context())
            .reject()
            .is_some());
    }
    let purchase = BuyCompanyShare { company, count: 20 };
    assert_eq!(purchase.validate(f.sim.context()), CommandResult::Ok);
    purchase.apply(f.sim.context_mut());
    assert_eq!(f.held(PLAYER_HOLDER), 20);
    assert_eq!(f.held(homes), 0);
    assert_eq!(f.held(fund_holder(other)), 10);
    assert_eq!(f.held(fund_holder(first)), 15);
    assert_eq!(coins(&f, other) - before, 15 * price);
    assert_saved_and_loaded(&f.sim);
    assert_conserved(&f.sim, "mixed supply");
}

#[test]
fn on_a_tie_the_lower_bank_row_sells_first_and_the_player_can_sell_back() {
    let mut f = Firm::new(100_000);
    f.at_branch();
    let company = f.company;
    let [a, b] = f.banks();
    f.put(fund_holder(b), 20);
    f.put(fund_holder(a), 20);
    let order = BuyCompanyShare { company, count: 10 };
    assert_eq!(order.validate(f.sim.context()), CommandResult::Ok);
    let buy = f.values().1.unwrap();
    order.apply(f.sim.context_mut());
    assert_eq!(f.held(fund_holder(a)), 10);
    assert_eq!(f.held(fund_holder(b)), 20);
    let sell = SellCompanyShare { company, count: 2 };
    crate::common::eras::fund(&mut f.sim, company as usize, 100_000);
    let quote = f.values().1.unwrap();
    assert!(quote > buy);
    assert_eq!(sell.validate(f.sim.context()), CommandResult::Ok);
    sell.apply(f.sim.context_mut());
    assert_eq!(f.held(PLAYER_HOLDER), 8);
    assert_eq!(f.held(households_holder(f.nation)), 2);
    assert_eq!(
        f.sim.world().get::<ShareIncome>().year_income[f.nation as usize],
        2 * (quote - buy)
    );
    assert_conserved(&f.sim, "sale to households");
}

#[test]
fn after_the_stop_nobody_trades() {
    let mut f = Firm::new(100_000);
    f.at_branch();
    let company = f.company;
    let bank = f.banks()[0];
    let fund = fund_holder(bank);
    f.put(households_holder(f.nation), 30);
    f.put(fund, 200);
    f.put(PLAYER_HOLDER, 10);
    stand(&mut f.sim.context_mut().world, company, (WindingUp, false));
    let before = f.sim.world().get::<CompanyShareTable>().clone();
    let buy = BuyCompanyShare { company, count: 1 };
    let sell = SellCompanyShare { company, count: 1 };
    assert!(buy.validate(f.sim.context()).reject().is_some());
    assert!(sell.validate(f.sim.context()).reject().is_some());
    assert_eq!(
        CompanyView::of(f.sim.context(), company).unwrap().price,
        None
    );
    assert_eq!(
        fes_sim::testing::companies::fund_sale(f.sim.context_mut(), bank, 1),
        0
    );
    assert_eq!(*f.sim.world().get::<CompanyShareTable>(), before);
}

#[test]
fn a_stopped_share_counts_at_its_value_in_a_funds_books() {
    let mut f = Firm::new(100_000);
    let bank = f.banks()[0];
    let fund = f.sim.world().get::<FundTable>().of_bank(bank).unwrap();
    let markets = f.sim.context_mut().world.get_mut::<AssetMarkets>();
    let exchange = markets.stock(markets.nation_continent[f.nation as usize]);
    markets.premium[exchange] = Fx::from_int(2).raw();
    let value = |f: &Firm| {
        let v = fund_value(f.sim.world(), refs(&f.sim), fund);
        assert_eq!(
            v,
            fes_sim::testing::companies::fund_values(f.sim.context())[fund]
        );
        v
    };
    let before = value(&f);
    f.put(fund_holder(bank), 100);
    assert_eq!(value(&f) - before, 20_000);
    stand(&mut f.sim.context_mut().world, f.company, (Bankrupt, false));
    assert_eq!(value(&f) - before, 10_000);
}

#[test]
fn a_joint_stock_company_is_public_from_the_first_day() {
    let f = Firm::new(100_000);
    assert!(must_disclose(f.sim.world(), f.company as usize));
    assert_eq!(
        CompanyView::company_of(f.sim.context(), Group(f.family)),
        Some(f.company)
    );
}

#[test]
fn the_exchange_and_quarter_count_the_issuer_once() {
    let mut f = Firm::new(100_000);
    f.at_branch();
    let shop = f.shop() as i32;
    set_turn(&mut f.sim, fes_sim::clock::WEEKS_PER_QUARTER - 1);
    let quote = f.values().1.unwrap();
    let ctx = f.sim.context_mut();
    let listed = fes_sim::views::exchange(ctx);
    assert!(!listed.is_empty());
    assert!(!listed.iter().any(|row| row.facility == shop));
    fes_sim::testing::companies::quarter_shares(ctx);
    let book = &ctx.world.stats_series().shares;
    assert!(!book.price.contains_key(&shop));
    assert_eq!(book.price[&!f.company].last(), Some(quote));
    assert_eq!(book.shares[&!f.company], 1000);
    assert_saved_and_loaded(&f.sim);
}

#[test]
fn collateral_follows_the_quote_then_the_stopped_value() {
    let mut f = Firm::new(100_000);
    let markets = f.sim.context_mut().world.get_mut::<AssetMarkets>();
    let c = markets.nation_continent[f.nation as usize];
    let stock = markets.stock(c);
    markets.premium[stock] = Fx::from_int(2).raw();
    let value =
        |f: &Firm| fes_sim::agents::balance_sheet::collateral_value(f.sim.world(), refs(&f.sim), c);
    let before = value(&f);
    f.put(PLAYER_HOLDER, 100);
    assert_eq!(value(&f) - before, 20_000);
    stand(
        &mut f.sim.context_mut().world,
        f.company,
        (WindingUp, false),
    );
    assert_eq!(value(&f) - before, 10_000);
}

#[test]
fn a_fund_raises_only_the_whole_shares_needed() {
    let mut f = Firm::new(100_000);
    let bank = f.banks()[0];
    f.put(fund_holder(bank), 100);
    let price = f.values().1.unwrap();
    assert_eq!(
        fes_sim::testing::companies::fund_sale(f.sim.context_mut(), bank, price + 1),
        2 * price
    );
    assert_eq!(f.held(fund_holder(bank)), 98);
    assert_eq!(f.held(households_holder(f.nation)), 2);
    assert_conserved(&f.sim, "fund sale");
}

#[test]
fn a_players_dividend_is_taxable_once_and_cancellation_closes_the_cost() {
    let mut f = Firm::new(100_000);
    f.at_branch();
    let company = f.company;
    f.put(households_holder(f.nation), 100);
    let order = BuyCompanyShare {
        company,
        count: 100,
    };
    let cost = 100 * f.values().1.unwrap();
    assert_eq!(order.validate(f.sim.context()), CommandResult::Ok);
    order.apply(f.sim.context_mut());
    let ctx = f.sim.context_mut();
    let mut income = vec![0; ctx.world.get::<GroupTable>().count()];
    income[company as usize] = 8000;
    pass_on_dividends(
        &mut ctx.world,
        ctx.services.get(),
        ctx.services.get(),
        &ctx.services.database,
        &income,
    );
    let n = f.nation as usize;
    assert_eq!(ctx.world.get::<ShareIncome>().year_income[n], 400);
    // The freeze check starts at the first payment of the bankrupt week.
    set_turn(&mut f.sim, 5);
    let ctx = f.sim.context_mut();
    ctx.world
        .get_mut::<BondTable>()
        .add(company, f.node, 200_000);
    stop(ctx, company, Bankrupt);
    TurnPipeline::new(Vec::new()).advance(ctx).unwrap();
    let books = ctx.world.get::<ShareIncome>();
    assert_eq!(books.year_income[n], 400 - cost);
    assert!(!books.kind.contains(&5));
    assert_conserved(&f.sim, "shareholder income");
}

use crate::company_kinds::{cost as bakery_cost, town};
use crate::era_founding::Town;
use fes_sim::agents::groups::{group_start_cash, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::share_capital::{ShareCapital, ShareChange};
use std::sync::Arc;

struct Project {
    town: Town,
    company: i32,
    bank: i32,
    gap: i64,
    reserve: i64,
}

impl Project {
    fn new() -> Self {
        let cost = bakery_cost();
        let mut t = town();
        let bank = t
            .sim
            .world()
            .get::<PrivateBanks>()
            .of_nation(t.nation() as i32)[0];
        let group = plant(
            &mut t.sim,
            t.node,
            Plant {
                kind: CompanyKind::JointStock,
                cash: 0,
                ..Plant::default()
            },
        );
        let nation = t.nation();
        let ctx = t.sim.context_mut();
        let cfg = &mut Arc::make_mut(&mut ctx.services.database).config;
        cfg.company_debt_share = Fx::ZERO;
        cfg.investment_projects_per_node = 1;
        let reserve = group_start_cash(cfg, KIND_PRIVATE_ENTERPRISE);
        let gap = cost / 3;
        ctx.world.get_mut::<GroupTable>().cash[group as usize] = reserve + cost - gap;
        let company = entry_mut(&mut ctx.world, group);
        company.form = StakeForm::Traded;
        company.shares = 1000;
        let register = ctx.world.get_mut::<CompanyShareTable>();
        register.add(group, PLAYER_HOLDER, 100);
        register.add(group, households_holder(nation as i32), 900);
        let funds = ctx.world.get_mut::<FundTable>();
        funds.coins.fill(0);
        funds.coins[bank as usize] = cost;
        let mut project = Self {
            town: t,
            company: group,
            bank,
            gap,
            reserve,
        };
        project.premium(1000);
        project
    }
    fn premium(&mut self, n: i64) {
        let nation = self.town.nation();
        let markets = self.town.sim.context_mut().world.get_mut::<AssetMarkets>();
        let row = markets.stock(markets.nation_continent[nation]);
        markets.premium[row] = (Fx::from_int(n) / Fx::from_int(1000)).raw();
    }
    fn amount(&self) -> (i64, i64) {
        let price = share_values(self.town.sim.context(), self.company)
            .1
            .unwrap();
        let n = 1 + (self.gap - 1) / price;
        (n, n * price)
    }
    fn cash(&mut self, coins: i64) {
        self.town
            .sim
            .context_mut()
            .world
            .get_mut::<FundTable>()
            .coins[self.bank as usize] = coins;
    }
    fn refused(&mut self) {
        let w = self.town.sim.world();
        let before = w.get::<CompanyShareTable>().clone();
        let cash = w.get::<FundTable>().coins.clone();
        let own = w.get::<GroupTable>().cash[self.company as usize];
        assert!(self.town.run(&mut InvestmentSystem::default()).is_empty());
        let w = self.town.sim.world();
        assert_eq!(*w.get::<CompanyShareTable>(), before);
        assert_eq!(w.get::<FundTable>().coins, cash);
        assert_eq!(w.get::<GroupTable>().cash[self.company as usize], own);
    }
}

#[test]
fn no_issue_at_a_premium_of_600_permille() {
    let mut p = Project::new();
    p.premium(600);
    p.refused();
}

#[test]
fn an_issue_pays_for_the_project_in_the_same_week_or_does_not_happen() {
    let mut p = Project::new();
    let (count, cost) = p.amount();
    p.cash(cost - 1);
    p.refused();
    let mut p = Project::new();
    p.cash(cost);
    let rows = p.town.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    assert_eq!(p.town.table().group[rows[0]], p.company);
    let w = p.town.sim.world();
    assert_eq!(
        w.get::<GroupTable>().cash[p.company as usize],
        p.reserve + cost - p.gap
    );
    assert_eq!(w.get::<FundTable>().coins[p.bank as usize], 0);
    assert_eq!(
        w.get::<Companies>().get(p.company).unwrap().shares,
        1000 + count
    );
    assert_eq!(
        w.get::<CompanyShareTable>()
            .held(p.company, fund_holder(p.bank)),
        count
    );
    let rec = w.get::<ShareCapital>().records.last().unwrap();
    assert_eq!(
        ShareIssuer::from_code(rec.issuer_kind, rec.issuer),
        Some(ShareIssuer::Company(p.company))
    );
    assert_eq!(
        (rec.shares, rec.coins, rec.change),
        (count, cost, ShareChange::PaidIssue as u8)
    );
    assert!(w
        .journal
        .records()
        .iter()
        .any(|r| r.payer == Account::BankFund(p.bank)
            && r.payee == Group(p.company)
            && r.kind == TransferKind::ShareIssue
            && r.amount == cost));
    assert_saved_and_loaded(&p.town.sim);
}

#[test]
fn no_issue_for_working_cash_or_while_behind() {
    let mut p = Project::new();
    entry_mut(&mut p.town.sim.context_mut().world, p.company).behind = true;
    p.refused();
    let mut p = Project::new();
    entry_mut(&mut p.town.sim.context_mut().world, p.company).state = WindingUp;
    p.refused();
    let mut p = Project::new();
    let ctx = p.town.sim.context_mut();
    let cfg = &mut Arc::make_mut(&mut ctx.services.database).config;
    cfg.investment_max_per_node = 0;
    cfg.facility_max_level = 1;
    ctx.world.get_mut::<GroupTable>().cash[p.company as usize] = 10;
    p.refused();
    let mut p = Project::new();
    p.town.sim.context_mut().world.get_mut::<BondTable>().add(
        p.company,
        p.town.node,
        1_000_000_000,
    );
    assert!(share_values(p.town.sim.context(), p.company).0 <= 0);
    p.refused();
}

#[test]
fn an_issue_lowers_the_players_part_but_not_its_value() {
    let mut p = Project::new();
    p.premium(1500);
    let (worth, _, before) = share_values(p.town.sim.context(), p.company);
    let (n, paid) = p.amount();
    assert_eq!(p.town.run(&mut InvestmentSystem::default()).len(), 1);
    let w = p.town.sim.world();
    let issuer = ShareIssuer::Company(p.company);
    assert_eq!(
        w.get::<CompanyShareTable>().held(p.company, PLAYER_HOLDER),
        100
    );
    assert!(w.get::<ShareCapital>().right(issuer).is_none());
    let total = outstanding(w, &p.town.sim.context().services.database.config, issuer);
    assert_eq!(total, 1000 + n);
    let issue = w.get::<ShareCapital>().records.last().unwrap();
    assert_eq!(issue.coins, paid);
    assert!((worth + issue.coins) / total >= before);
}

#[test]
fn a_fund_cannot_spend_its_bond_payment_on_new_shares() {
    fn financed() -> (Project, i64, i64) {
        let mut p = Project::new();
        let mill = add_workshop(&mut p.town.sim, p.town.node, p.company, "mill");
        let def = p.town.table().def_index[mill] as usize;
        let ctx = p.town.sim.context_mut();
        let db = Arc::make_mut(&mut ctx.services.database);
        let tier = db.facilities[def].tier as usize;
        let debt = p.gap / 2;
        db.config.company_debt_share = Fx::ONE;
        db.config.limited_debt_share = Fx::ONE;
        db.config.facility_value[tier] = debt;
        let price = share_values(p.town.sim.context(), p.company).1.unwrap();
        let payment = (1 + (p.gap - debt - 1) / price) * price;
        (p, debt, payment)
    }

    let (mut p, bonds, shares) = financed();
    p.cash(bonds + shares - 1);
    p.refused();
    assert!(!p
        .town
        .sim
        .world()
        .get::<BondTable>()
        .issuer
        .contains(&p.company));
    let (mut p, bonds, shares) = financed();
    p.cash(bonds + shares);
    assert_eq!(p.town.run(&mut InvestmentSystem::default()).len(), 1);
    let w = p.town.sim.world();
    let payments: Vec<_> = w
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == Account::BankFund(p.bank) && r.payee == Group(p.company))
        .map(|r| (r.kind, r.amount))
        .collect();
    assert_eq!(
        payments,
        [
            (TransferKind::BondIssue, bonds),
            (TransferKind::ShareIssue, shares)
        ]
    );
    assert_eq!(w.get::<FundTable>().coins[p.bank as usize], 0);
}
