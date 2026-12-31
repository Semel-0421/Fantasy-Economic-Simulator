use super::*;
use crate::agents::buildings::temple::around_the_market;
use crate::agents::money_ledger::state_account;
use crate::agents::purses_systems::settle_spending;
use crate::agents::{groups::KIND_PRIVATE_ENTERPRISE, BankState, GroupTable};
use crate::economy::pricing::{demand::CurveMemo, foreign::MarketExchange};
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::{Account, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{SimContext, Simulation};

#[path = "chest_tests.rs"]
mod chest_tests;
#[path = "name_tests.rs"]
mod name_tests;
#[path = "withheld_tax_tests.rs"]
mod withheld_tax;

struct MarketFixture {
    sim: Simulation,
    market: usize,
    cell: usize,
    payer: usize,
    home: i32,
    operator: Account,
}

impl MarketFixture {
    fn new(reserve: i64, available: i64, allowance: i64) -> Self {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
        config.luxury_tax = Fx::from_permille(100);
        config.exchange_fee = Fx::from_permille(50);
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let market = (0..nodes.count())
            .find(|&node| {
                nodes.continent[node] == 0
                    && banks.nation_of(nodes, node as i32) >= 0
                    && ctx.world.get::<MarketStore>().market_cell_count[node] > 0
            })
            .unwrap();
        let home = nodes
            .continent
            .iter()
            .position(|&currency| currency == 1)
            .unwrap() as i32;
        let groups = ctx.world.get_mut::<GroupTable>();
        let operator = groups.market_operator(market as i32);
        let operator = operator.unwrap_or_else(|| groups.add_wholesaler(market as i32));
        let operator = Account::Group(operator);
        let currency = ctx.world.get_mut::<CurrencyState>();
        currency.exchange_rate[0] = Fx::ONE;
        currency.exchange_rate[1] = Fx::from_ratio(1, 2);
        ctx.world.get_mut::<BankState>().international_reserve[1] = reserve;
        let payer = ctx.world.household_account_node(market as i32) as usize;
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.cash[payer] = available;
        cash.desired_necessity[payer] = allowance;
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.lots = Default::default();
        let cell = markets.market_cell_start[market] as usize;
        markets.price[cell] = 20;
        ctx.world.journal.clear();
        Self {
            sim,
            market,
            cell,
            payer,
            home,
            operator,
        }
    }

    fn seller(&mut self, foreign: bool, units: i32, intake: i32) -> Account {
        let ctx = self.sim.context_mut();
        let at = if foreign {
            self.home
        } else {
            self.market as i32
        };
        let seller = Account::Group(ctx.world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            at,
            -1,
            0,
            false,
        ));
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[self.cell] = intake;
        assert!(markets.consign_owned(self.cell, seller, units));
        markets.price[self.cell] = 20;
        seller
    }

    fn buy(&mut self, units: i64) -> i64 {
        self.buy_of(units, units)
    }

    /// They want `units` and need so many of them; the week is paid as the pass does.
    fn buy_of(&mut self, units: i64, needed: i64) -> i64 {
        let ctx = self.sim.context_mut();
        let market_store = ctx.world.get_mut::<MarketStore>();
        let mut markets = std::mem::replace(market_store, MarketStore::new(0, 0, 0));
        let household = ctx.world.get_mut::<HouseholdCash>();
        let mut cash = std::mem::replace(household, HouseholdCash::new(0, 0));
        let mut books = Books {
            fx: MarketExchange::new(
                &mut ctx.world,
                &ctx.services,
                &markets,
                0,
                Default::default(),
            ),
            markets: &mut markets,
            cash: &mut cash,
            necessity_wanted: &mut [],
            necessity_met: &mut [],
            unmet: &mut [],
            curve: &mut CurveMemo::default(),
        };
        let at = (self.market, self.cell);
        let bought = buy(&mut books, self.market, at, (units, needed));
        let mut reservations = books.fx.finish().0;
        *ctx.world.get_mut::<MarketStore>() = markets;
        *ctx.world.get_mut::<HouseholdCash>() = cash;
        around_the_market(ctx, |ctx| settle_spending(ctx, Some(&mut reservations)));
        reservations.finish(&mut ctx.world);
        bought
    }
}

fn money(ctx: &SimContext) -> [i64; 2] {
    let nodes = ctx.services.get::<NodeTable>();
    let mut total = [0; 2];
    for (account, amount) in Account::balances(&ctx.world) {
        total[nodes.continent[account.node(&ctx.world) as usize] as usize] += amount;
    }
    total
}

fn posted(ctx: &SimContext, kind: TransferKind) -> i64 {
    ctx.world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == kind)
        .map(|record| record.amount)
        .sum()
}

fn sign_storage_agency(
    ctx: &mut SimContext,
    (market, cell): (i32, usize),
    (consignor, custodian, agent_row): (Account, Account, i32),
    unit_floor: i64,
) -> i32 {
    use crate::agents::intermediation::agency::{self, ShelfAgreement};
    use crate::agents::intermediation::expected_profit::{
        expected_profit, ExpectedProfit, ProfitForecast,
    };
    use crate::agents::intermediation::tax::TaxAmount;

    let good = ctx.world.get::<MarketStore>().cell_good[cell];
    let gain = expected_profit(
        ProfitForecast {
            revenue: TaxAmount::from_coins(1),
            ..ProfitForecast::default()
        },
        0,
        ExpectedProfit::ZERO,
    );
    agency::sign(
        ctx,
        ShelfAgreement {
            consignor,
            custodian,
            agent_row,
            destination: market,
            good,
            units: 4,
            eta: 0,
            weeks: 10,
            unit_floor,
            minimum_units: 0,
            minimum_revenue: 0,
            commission_permille: 100,
            penalty_permille: 0,
            waive_penalty: false,
        },
        gain,
        gain,
    )
    .unwrap()
}

fn assert_agency_shelf_settled(
    ctx: &SimContext,
    id: i32,
    (consignor, custodian): (Account, Account),
) {
    use crate::agents::intermediation::DebtKind;
    use crate::agents::ContractTable;

    let contracts = ctx.world.get::<ContractTable>();
    let shelf = &contracts.agency_shelf[&id];
    assert_eq!(
        (
            shelf.storage_withheld,
            shelf.reimbursement_due,
            shelf.reimbursement_paid
        ),
        (8, 16, 12)
    );
    assert!(contracts
        .custody
        .claims
        .iter()
        .any(|claim| claim.contract == id
            && claim.debt.kind == DebtKind::Consignor
            && claim.debt.debtor == custodian
            && claim.debt.creditor == consignor
            && claim.debt.currency == 1
            && claim.debt.outstanding == 4));
    let sale = &contracts.intermediation.agencies[&id].sales[0];
    assert_eq!((sale.gross, sale.commission), (120, 12));
}

#[test]
fn foreign_agency_storage_reimbursement_retains_only_its_unfunded_principal() {
    use crate::agents::AgentTable;

    let mut rig = MarketFixture::new(120, 60, 0);
    let consignor = rig.seller(true, 1, 20);
    let ctx = rig.sim.context_mut();
    let group = ctx.world.get_mut::<GroupTable>().add(
        crate::agents::groups::KIND_TRADING_COMPANY,
        rig.market as i32,
        -1,
        6,
        false,
    );
    let custodian = Account::Group(group);
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(
        rig.market as i32,
        crate::agents::facilities::OWNER_NPC,
        0,
        0,
        0,
    );
    agents.group[row] = group;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.storage_permille_per_week = 100;
    markets.commission_permille = 50;
    let id = sign_storage_agency(
        ctx,
        (rig.market as i32, rig.cell),
        (consignor, custodian, row as i32),
        30,
    );
    assert!(crate::agents::intermediation::agency::place_shelf(
        ctx, id, 4, None, None
    ));
    // Remove the earlier ordinary lot from sale for this fill without transferring
    // the prior week's arrears to the separate agency custody.
    crate::economy::settlement::accrue_storage(ctx).unwrap();
    assert_eq!(
        ctx.world
            .get_mut::<MarketStore>()
            .withdraw_owned(rig.cell, consignor, 1),
        1
    );
    let before = money(ctx);
    ctx.world.get_mut::<MarketStore>().price[rig.cell] = 14;
    assert_eq!(rig.buy(3), 0);
    let ctx = rig.sim.context_mut();
    assert_eq!(money(ctx), before);
    ctx.world.get_mut::<MarketStore>().price[rig.cell] = 20;
    assert_eq!(rig.buy(3), 3);
    let ctx = rig.sim.context();
    assert_eq!(money(ctx), before);
    assert_eq!(posted(ctx, TransferKind::Tax), 6);
    assert_eq!(posted(ctx, TransferKind::MarketCommission), 2);
    assert_eq!(posted(ctx, TransferKind::StorageFee), 8);
    assert_eq!(posted(ctx, TransferKind::FxFee), 5);
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .storage_owed(rig.cell, consignor),
        2
    );
    assert_eq!(consignor.spendable(&ctx.world), Some(83));
    assert_eq!(custodian.spendable(&ctx.world), Some(6));
    assert_agency_shelf_settled(ctx, id, (consignor, custodian));
}

fn assert_tax_goes_to_the_state(ctx: &SimContext, market: i32) {
    let tax_account = state_account(
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
        market,
    );
    for leg in ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == TransferKind::Tax)
    {
        assert_eq!(leg.payee, tax_account);
    }
}

fn assert_reload_and_archive(rig: &mut MarketFixture, second: Account) {
    crate::pipeline::finish_turn(rig.sim.context_mut()).unwrap();
    let db = (*rig.sim.context().services.database).clone();
    let map = (*rig.sim.context().services.map).clone();
    let bytes = rig.sim.save();
    let mut loaded = Simulation::load(db, map, &bytes).unwrap();
    let shelf = loaded.world().get::<MarketStore>();
    assert_eq!(shelf.owned_by(rig.cell, second), 1);
    assert!(shelf
        .quote_owned(rig.cell, Account::Households(rig.payer as i32), 1)
        .is_empty());
    assert_eq!(loaded.save(), bytes);
    let records = loaded.world().journal.records().to_vec();
    let closing_turn = loaded.context().turn();
    crate::stats::JournalArchive::close(loaded.context_mut(), Default::default());
    let archived = loaded
        .world()
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(archived.journal.records(), records);
}

#[test]
fn foreign_household_lots_share_the_destination_reserve() {
    // Five units require 200 H of gross capacity. After the 20 M allowance,
    // the 8 M tax, 5 M commission and 5 M storage leave 82 M to convert.
    let mut rig = MarketFixture::new(200, 120, 20);
    let first = rig.seller(true, 3, 20);
    let second = rig.seller(true, 3, 14);
    let ctx = rig.sim.context_mut();
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.market_commission_permille = 56;
    config.market_storage_permille_per_week = 50;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.commission_permille = 56;
    markets.storage_permille_per_week = 50;
    markets
        .assess_storage_week(0, |_, _| Some(rig.operator))
        .unwrap();
    assert_eq!(markets.storage_owed(rig.cell, first), 3);
    assert_eq!(markets.storage_owed(rig.cell, second), 2);
    let opening = money(ctx);
    let market_reserve = ctx.world.get::<BankState>().international_reserve[0];
    assert_eq!(rig.buy(6), 5);
    let ctx = rig.sim.context();
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(rig.cell, first), 0);
    assert_eq!(markets.owned_by(rig.cell, second), 1);
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[rig.payer], 20);
    assert_eq!(money(ctx), opening);
    let reserves = &ctx.world.get::<BankState>().international_reserve;
    assert_eq!(reserves, &[market_reserve + 82, 44]);
    assert_tax_goes_to_the_state(ctx, rig.market as i32);
    assert_eq!(posted(ctx, TransferKind::Tax), 8);
    assert_eq!(posted(ctx, TransferKind::MarketCommission), 5);
    assert_eq!(posted(ctx, TransferKind::StorageFee), 5);
    assert_eq!(posted(ctx, TransferKind::FxFee), 8);
    assert_eq!(
        ctx.world
            .journal
            .goods()
            .iter()
            .map(|sale| sale.value)
            .sum::<i64>(),
        100
    );

    assert_reload_and_archive(&mut rig, second);
}

#[test]
fn foreign_household_admission_uses_gross_and_settlement_shares_weekly_tax() {
    // The assessed foreign receipt converts 19 M for 38 H, but admission
    // requires 40 H to cover the gross price of 20 M.
    for (reserve, expected) in [(39, 0), (40, 1)] {
        let mut rig = MarketFixture::new(reserve, 40, 20);
        let foreign = rig.seller(true, 1, 20);
        let domestic = rig.seller(false, 1, 20);
        assert_eq!(rig.buy(2), expected + 1);
        let ctx = rig.sim.context();
        assert_eq!(posted(ctx, TransferKind::Tax), 2 * expected);
        assert_eq!(
            ctx.world.get::<MarketStore>().owned_by(rig.cell, foreign),
            1 - expected as i32
        );
        let journal = &ctx.world.journal;
        let domestic_receipt = journal
            .records()
            .iter()
            .find(|record| record.payee == domestic && record.kind == TransferKind::Purchase)
            .unwrap();
        assert_eq!(domestic_receipt.amount, 20 - expected);
        assert_eq!(journal.foreign_flows().len(), expected as usize);
        if let Some(flow) = journal.foreign_flows().first() {
            assert_eq!(flow.paid.len(), 1);
            assert_eq!(journal.records()[flow.paid[0]].amount, 19);
        }
    }
}

fn assert_external_costs_survive_reload(
    rig: &mut MarketFixture,
    (foreign, local): (Account, Account),
    (foreign_basis, local_basis): (
        crate::economy::markets::InventoryBasis,
        crate::economy::markets::InventoryBasis,
    ),
) {
    crate::pipeline::finish_turn(rig.sim.context_mut()).unwrap();
    let ctx = rig.sim.context();
    let bytes = rig.sim.save();
    let loaded = Simulation::load(
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
        &bytes,
    )
    .unwrap();
    assert_eq!(loaded.save(), bytes);
    let journal = &loaded.world().journal;
    let [foreign_cost, local_cost] = journal.external_inventory_costs() else {
        panic!("both sales carry their own external inventory cost");
    };
    for (index, cost, owner, currency, basis) in [
        (0, foreign_cost, foreign, 1, foreign_basis),
        (1, local_cost, local, 0, local_basis),
    ] {
        assert_eq!(cost.goods_index, index);
        assert_eq!(journal.goods()[index].seller, owner);
        assert_eq!(Account::Group(cost.group), owner);
        assert_eq!(cost.continent, currency);
        assert_eq!(cost.basis, Some(basis));
    }
}

#[test]
fn foreign_household_basis_and_next_local_sale_round_trip() {
    use crate::economy::markets::InventoryBasis;

    for rounded_to_zero in [false, true] {
        let mut rig = MarketFixture::new(40, 50, 20);
        let foreign = rig.seller(true, 1, 20);
        let ctx = rig.sim.context_mut();
        let markets = ctx.world.get_mut::<MarketStore>();
        assert_eq!(markets.withdraw_owned(rig.cell, foreign, 1), 1);
        let foreign_basis = InventoryBasis {
            book: 11,
            group: None,
            tax: None,
        };
        if rounded_to_zero {
            markets.price[rig.cell] = 80;
            markets.storage_permille_per_week = 250;
        }
        assert!(markets.consign_owned_at(rig.cell, foreign, 1, Some(foreign_basis), Some(1)));
        markets.price[rig.cell] = 20;
        if rounded_to_zero {
            markets
                .assess_storage_week(0, |_, _| Some(rig.operator))
                .unwrap();
        }
        assert_eq!(rig.buy(1), 1);

        let local = rig.seller(false, 1, 20);
        let ctx = rig.sim.context_mut();
        let markets = ctx.world.get_mut::<MarketStore>();
        assert_eq!(markets.withdraw_owned(rig.cell, local, 1), 1);
        let local_basis = InventoryBasis {
            book: 7,
            ..foreign_basis
        };
        assert!(markets.consign_owned_at(rig.cell, local, 1, Some(local_basis), Some(0)));
        assert_eq!(rig.buy(1), 1);

        assert_eq!(
            foreign.spendable(rig.sim.world()) == Some(0),
            rounded_to_zero
        );
        assert_external_costs_survive_reload(
            &mut rig,
            (foreign, local),
            (foreign_basis, local_basis),
        );
    }
}

#[test]
fn foreign_necessity_offer_matches_domestic_when_gross_conversion_is_funded() {
    for (foreign, reserve, expected) in [
        (false, 0, 20),
        (true, 40, 20),
        (true, 39, 0),
        (true, 80, 40),
    ] {
        let mut rig = MarketFixture::new(reserve, 40, 0);
        let seller = rig.seller(foreign, 1, 20);
        let ctx = rig.sim.context_mut();
        let mut markets = std::mem::replace(
            ctx.world.get_mut::<MarketStore>(),
            MarketStore::new(0, 0, 0),
        );
        let mut cash = std::mem::replace(
            ctx.world.get_mut::<HouseholdCash>(),
            HouseholdCash::new(0, 0),
        );
        let good = markets.cell_good[rig.cell] as usize;
        markets.good_base_demand[good] = 2;
        crate::testing::eras::set_base_price(&mut markets, good as i32, 20);
        let mut scratch = super::super::scratch(&ctx.services, &ctx.world, 0, &mut cash);
        scratch.level_weight.fill(Fx::ONE.raw());
        scratch.necessity_weight[rig.market] = Fx::ONE.raw();
        scratch.good_luxury_share[good] = 0;
        if foreign {
            let nodes = ctx.services.get::<NodeTable>();
            let (ancestor, shelf) = nodes
                .continent
                .iter()
                .enumerate()
                .filter(|&(node, currency)| node != rig.market && *currency == 0)
                .find_map(|(node, _)| {
                    markets
                        .try_find_cell(node, good as i32)
                        .map(|cell| (node, cell))
                })
                .unwrap();
            markets.price[shelf] = 20;
            assert!(markets.consign_owned(shelf, seller, 1));
            scratch.reach_market = vec![ancestor as i32];
            scratch.reach_start[..=rig.market].fill(0);
            scratch.reach_start[rig.market + 1..].fill(1);
        }
        let mut curve = CurveMemo::default();
        curve.prepare(&scratch.demand);
        let mut books = Books {
            fx: MarketExchange::new(
                &mut ctx.world,
                &ctx.services,
                &markets,
                0,
                Default::default(),
            ),
            markets: &mut markets,
            cash: &mut cash,
            necessity_wanted: &mut [],
            necessity_met: &mut [],
            unmet: &mut [],
            curve: &mut curve,
        };
        let mut tally = Tally::default();
        scratch.consume_cell(
            rig.market,
            rig.cell,
            Some(Fx::ONE.raw()),
            &mut books,
            &mut tally,
        );
        assert_eq!(tally.desired_necessity, expected);
        books.fx.finish().0.finish(&mut ctx.world);
    }
}

#[test]
fn gross_funded_foreign_sale_posts_only_actual_cash_when_home_receipt_is_zero() {
    for (intake, net) in [(6, 1), (8, 0)] {
        let mut rig = MarketFixture::new(1, 4, 4);
        let seller = rig.seller(true, 1, intake);
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_int(4);
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[rig.cell] = 4;
        markets.storage_permille_per_week = 500;
        markets
            .assess_storage_week(0, |_, _| Some(rig.operator))
            .unwrap();
        let opening = money(ctx);
        let market_reserve = ctx.world.get::<BankState>().international_reserve[0];
        assert_eq!(rig.buy(1), 1);
        let ctx = rig.sim.context();
        assert_eq!(posted(ctx, TransferKind::StorageFee), 4 - net);
        assert_eq!(seller.spendable(&ctx.world), Some(0));
        assert_eq!(money(ctx), opening);
        assert_eq!(
            ctx.world.get::<BankState>().international_reserve,
            [market_reserve + net, 1]
        );
        assert_eq!(ctx.world.journal.goods_currency(0), Some(0));
        assert_eq!(ctx.world.journal.foreign_flows().len(), net as usize);
        if let Some(flow) = ctx.world.journal.foreign_flows().first() {
            assert!(flow.received.is_empty());
            assert_eq!(ctx.world.journal.records()[flow.paid[0]].amount, net);
        }
    }
}

#[test]
fn foreign_player_consignment_keeps_the_gross_goods_and_sale_cost_link() {
    let mut rig = MarketFixture::new(40, 20, 20);
    let seller = Account::Player(1);
    let ctx = rig.sim.context_mut();
    assert!(ctx
        .world
        .get_mut::<MarketStore>()
        .consign_owned(rig.cell, seller, 1));
    let before = seller.spendable(&ctx.world).unwrap();
    assert_eq!(rig.buy(1), 1);
    let ctx = rig.sim.context();
    assert_eq!(seller.spendable(&ctx.world), Some(before + 38));
    assert_eq!(ctx.world.journal.goods()[0].seller, seller);
    assert_eq!(ctx.world.journal.goods()[0].value, 20);
    assert_eq!(ctx.world.journal.goods_currency(0), Some(0));
}

#[test]
fn domestic_only_households_keep_weekly_luxury_tax() {
    let mut rig = MarketFixture::new(36, 40, 20);
    let first = rig.seller(false, 1, 20);
    let second = rig.seller(false, 1, 20);
    assert_eq!(rig.buy(2), 2);
    let ctx = rig.sim.context();
    assert_eq!(posted(ctx, TransferKind::Tax), 2);
    let paid = |seller| {
        ctx.world
            .journal
            .records()
            .iter()
            .find(|record| record.payee == seller)
            .unwrap()
            .amount
    };
    assert_eq!((paid(first), paid(second)), (19, 19));
    assert!(ctx.world.journal.foreign_flows().is_empty());
}

/// Plan 4m Task 3A: where exchange is open the households quote the shelf, which admits a
/// sovereign unit of the market's own currency before a foreign merchant's unit.
#[test]
fn household_buys_a_sovereign_lot_where_exchange_is_open() {
    let mut rig = MarketFixture::new(200, 1_000, 0);
    let noble = Account::Noble(rig.market as i32);
    let ctx = rig.sim.context_mut();
    assert!(crate::economy::markets::consign_sovereign(
        ctx, rig.cell, noble, 1, 20
    ));
    let foreign = rig.seller(true, 1, 20);
    let market = rig.market;
    let purse = |ctx: &SimContext| ctx.world.get::<crate::agents::NobleState>().cash[market];
    let before = purse(rig.sim.context());
    assert_eq!(rig.buy(1), 1);
    let ctx = rig.sim.context();
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(
        markets.owned_by(rig.cell, noble),
        0,
        "the sovereign unit first"
    );
    assert_eq!(markets.owned_by(rig.cell, foreign), 1);
    let paid: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payee == noble && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .sum();
    assert!(paid > 0);
    assert_eq!(purse(ctx) - before, paid);
    assert_eq!(rig.buy(1), 1, "then the merchant's, through exchange");
    let markets = rig.sim.context().world.get::<MarketStore>();
    assert_eq!(markets.owned_by(rig.cell, foreign), 0);
}

/// A domestic merchant's four agency units at `floor`, its own ordinary unit withdrawn.
fn domestic_agency(rig: &mut MarketFixture, floor: i64) -> Account {
    use crate::agents::AgentTable;

    let consignor = rig.seller(false, 1, 20);
    let ctx = rig.sim.context_mut();
    let kind = crate::agents::groups::KIND_TRADING_COMPANY;
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(kind, rig.market as i32, -1, 6, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(
        rig.market as i32,
        crate::agents::facilities::OWNER_NPC,
        0,
        0,
        0,
    );
    agents.group[row] = group;
    // Signed while the market price covers the floor.
    ctx.world.get_mut::<MarketStore>().price[rig.cell] = floor as i32;
    let at = (rig.market as i32, rig.cell);
    let id = sign_storage_agency(
        ctx,
        at,
        (consignor, Account::Group(group), row as i32),
        floor,
    );
    assert!(crate::agents::intermediation::agency::place_shelf(
        ctx, id, 4, None, None
    ));
    let markets = ctx.world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(rig.cell, consignor, 1), 1);
    consignor
}

fn paid_to(ctx: &SimContext, payee: Account) -> i64 {
    ctx.world
        .journal
        .records()
        .iter()
        .filter(|r| r.payee == payee && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .sum()
}

/// An agency lot at its floor is bought beside a sovereign lot, the sovereign one first; under
/// its floor it is neither counted nor bought.
#[test]
fn household_buys_a_sovereign_lot_beside_an_agency_lot() {
    for (price, agency_sold) in [(100, 4), (99, 0)] {
        let mut rig = MarketFixture::new(0, 100_000, 0);
        let noble = Account::Noble(rig.market as i32);
        let consignor = domestic_agency(&mut rig, 100);
        let ctx = rig.sim.context_mut();
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[rig.cell] = price;
        assert!(crate::economy::markets::consign_sovereign(
            ctx, rig.cell, noble, 1, 100
        ));
        let agency_units = |rig: &MarketFixture| {
            let markets = rig.sim.context().world.get::<MarketStore>();
            markets.shelf_units(rig.cell) - markets.owned_by(rig.cell, noble)
        };
        assert_eq!(agency_units(&rig), 4);
        assert_eq!(rig.buy(1), 1, "price {price}");
        let markets = rig.sim.context().world.get::<MarketStore>();
        assert_eq!(
            markets.owned_by(rig.cell, noble),
            0,
            "the sovereign unit first"
        );
        assert_eq!(agency_units(&rig), 4);
        assert_eq!(rig.buy(4), agency_sold as i64, "price {price}");
        assert_eq!(agency_units(&rig), 4 - agency_sold);
        let ctx = rig.sim.context();
        assert!(paid_to(ctx, noble) > 0);
        assert_eq!(
            paid_to(ctx, consignor) > 0,
            agency_sold > 0,
            "price {price}"
        );
    }
}

/// The cell's (price, previous price) after one pricing pass, its only stock 12 units of
/// `stock`: none, an ordinary seller's or a noble's.
fn stepped_with(stock: Option<bool>, step_markets: usize) -> (i32, i32) {
    use crate::pipeline::System;

    let mut rig = MarketFixture::new(0, 0, 0);
    match stock {
        Some(false) => {
            rig.seller(false, 12, 20);
        }
        Some(true) => {
            let noble = Account::Noble(rig.market as i32);
            let ctx = rig.sim.context_mut();
            assert!(crate::economy::markets::consign_sovereign(
                ctx, rig.cell, noble, 12, 20
            ));
        }
        None => {}
    }
    let mut system = crate::economy::pricing::PricingSystem {
        step_markets,
        ..Default::default()
    };
    let ctx = rig.sim.context_mut();
    system.execute(ctx).unwrap();
    let markets = ctx.world.get::<MarketStore>();
    (markets.price[rig.cell], markets.prev_price[rig.cell])
}

/// Plan 4m Task 3A: the price step counts what the households' route may buy, so a cell whose
/// only stock is a noble's lot steps as one holding an ordinary lot of the same units.
#[test]
fn sovereign_stock_steps_the_price_as_ordinary_stock() {
    for step_markets in [0, super::step_survey::STEP_MARKETS] {
        let ordinary = stepped_with(Some(false), step_markets);
        assert_ne!(
            ordinary,
            stepped_with(None, step_markets),
            "the stock counts"
        );
        assert_eq!(
            stepped_with(Some(true), step_markets),
            ordinary,
            "{step_markets} markets a piece"
        );
    }
}
