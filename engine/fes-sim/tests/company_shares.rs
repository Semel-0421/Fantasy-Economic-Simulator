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
