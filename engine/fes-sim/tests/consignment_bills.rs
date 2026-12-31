use crate::common;

use fes_sim::agents::credit::{fill_pledged, issue_bill, CollateralOrder};
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_WHOLESALER};
use fes_sim::agents::regional_guilds::{guild_region, GuildIndex};
use fes_sim::agents::{BillRoom, CreditStats, FacilityTable, GroupTable, PrivateBanks};
use fes_sim::economy::{markets::InventoryBasis, MarketStore};
use fes_sim::stats::{Account, Accrual, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{SimContext, Simulation, System};

/// Ten units of a facility's goods, worth 200, and who could lend on them: the nation's postal bank
/// and the merchant guild of the region as the facility's owner, with 98 coins each. The trade bank has none.
pub(crate) struct Scene {
    pub(crate) sim: Simulation,
    pub(crate) borrower: Account,
    pub(crate) bank: Account,
    pub(crate) guild: i32,
    pub(crate) buyer: i32,
    operator: i32,
    pub(crate) cell: usize,
}

fn bank_cash(ctx: &SimContext, bank: Account) -> i64 {
    bank.spendable(&ctx.world).expect("a bank")
}

#[test]
fn an_empty_wallet_with_unpaid_wages_can_use_funded_consignment_credit() {
    let mut s = scene();
    let ctx = s.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .bill_producers = true;
    ctx.world
        .get_mut::<fes_sim::economy::HouseholdCash>()
        .desired
        .fill(100);
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let payee = Account::Households(ctx.world.get::<FacilityTable>().node[f as usize]);
    CreditSystem::default().execute(ctx).unwrap();
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    let turn = ctx.turn();
    ctx.world.journal.accrue(Accrual {
        week: turn,
        payer: s.borrower,
        payee,
        amount: 100,
        kind: TransferKind::Wage,
    });
    let bank_before = bank_cash(ctx, s.bank);
    let guild_before = ctx.world.get::<GroupTable>().cash[s.guild as usize];
    CreditSystem::default().execute(ctx).unwrap();
    let bill = &ctx.world.get::<BillRoom>().secured[0];
    assert_eq!(bill.borrower, s.borrower);
    assert_eq!(bill.advance, 98);
    assert_eq!(ctx.world.get::<MarketStore>().pledged_units(bill.id), 10);
    assert_eq!(
        ctx.world.get::<FacilityTable>().cash[f as usize],
        bill.advance
    );
    let bank_after = bank_cash(ctx, s.bank);
    let guild_after = ctx.world.get::<GroupTable>().cash[s.guild as usize];
    assert_eq!(
        bank_before + guild_before - bank_after - guild_after,
        bill.advance
    );
}

pub(crate) fn scene() -> Scene {
    scene_with(&[], 20)
}

/// The scene with the goods at `price` a unit.
pub(crate) fn scene_with(extra: &[&str], price: i32) -> Scene {
    scene_seeded(extra, price, 42)
}

/// `scene_with` on the world of `seed`.
pub(crate) fn scene_seeded(extra: &[&str], price: i32, seed: u64) -> Scene {
    let mut config = vec![
        "credit.bill_cap_weeks,8",
        "credit.bill_discount_permille,20",
        "credit.working_weeks,0",
        "credit.state_debt_permille,0",
        "credit.company_debt_permille,0",
        "credit.bill_producers,0",
        // The bill scenes lend from capital a test sets, not from capital above the floor.
        "bank.liquidity_floor_permille,0",
    ];
    config.extend_from_slice(extra);
    let mut sim = common::build(&common::sample_config(&config), seed);
    let ctx = sim.context_mut();
    let market = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .copied()
        .find(|&node| {
            ctx.services
                .get::<NodeBanks>()
                .nation_of(ctx.services.get::<NodeTable>(), node)
                >= 0
                && ctx.world.get::<MarketStore>().market_cell_count[node as usize] > 0
        })
        .unwrap();
    let f = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&node| node == market)
        .unwrap();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), market);
    let region = guild_region(ctx.services.get::<NodeTable>(), market);
    let groups = ctx.world.get_mut::<GroupTable>();
    let guild = GuildIndex::of(groups).merchants(region).unwrap();
    groups.cash[guild as usize] = 98;
    let buyer = groups.add(KIND_PRIVATE_ENTERPRISE, market, -1, 120, false);
    let operator = (0..groups.count())
        .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == market)
        .map(|g| g as i32)
        .unwrap_or_else(|| groups.add_wholesaler(market));
    groups.cash[operator as usize] = 0;
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.group[f] = guild;
    facilities.cash[f] = 0;
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[market as usize] as usize;
    markets.price[cell] = price;
    let borrower = Account::Facility(f as i32);
    assert!(markets.consign_owned_with_basis(
        cell,
        borrower,
        10,
        InventoryBasis {
            book: 80,
            group: None,
            tax: None
        },
    ));
    let room = ctx.world.get_mut::<BillRoom>();
    room.room[nation as usize] = 1_000;
    let [postal, trade] = ctx.world.get::<PrivateBanks>().of_nation(nation);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.cash[postal as usize] = 98;
    groups.cash[trade as usize] = 0;
    Scene {
        sim,
        borrower,
        bank: Account::Group(postal),
        buyer,
        operator,
        cell,
        guild,
    }
}

fn advance_against_ten_units(s: &mut Scene, lender: Account, expected_cash: i64) -> u64 {
    let ctx = s.sim.context_mut();
    assert!(issue_bill(ctx, s.cell, s.borrower, lender, 10, 101, true).is_none());
    let id = issue_bill(ctx, s.cell, s.borrower, lender, 10, 100, true).unwrap();
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f as usize], 98);
    assert_eq!(bank_cash(ctx, s.bank), expected_cash);
    assert_eq!(ctx.world.get::<BillRoom>().secured[0].advance, 98);
    assert_eq!(ctx.world.get::<MarketStore>().pledged_units(id), 10);
    assert!(issue_bill(ctx, s.cell, s.borrower, Account::Group(s.guild), 1, 1, true).is_none());
    assert_eq!(
        ctx.world
            .get_mut::<MarketStore>()
            .withdraw_owned(s.cell, s.borrower, 1),
        0
    );
    id
}

fn check_sale_journal(s: &Scene, lender: Account) {
    let ctx = s.sim.context();
    let legs: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .map(|r| (r.payer, r.payee, r.amount, r.kind))
        .collect();
    assert_eq!(
        legs,
        vec![
            (
                Account::Group(s.buyer),
                s.borrower,
                120,
                TransferKind::Purchase
            ),
            (
                s.borrower,
                Account::Group(s.operator),
                2,
                TransferKind::MarketCommission
            ),
            (
                s.borrower,
                Account::Group(s.operator),
                3,
                TransferKind::StorageFee
            ),
            (s.borrower, lender, 98, TransferKind::Repay),
            (s.borrower, lender, 2, TransferKind::Interest),
        ]
    );
    let goods = ctx.world.journal.goods();
    assert_eq!(
        (
            goods[0].seller,
            goods[0].buyer,
            goods[0].value,
            goods[0].qty
        ),
        (s.borrower, Account::Group(s.buyer), 120, 10)
    );
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .owned_by(s.cell, Account::Group(s.buyer)),
        10
    );
    assert_eq!(
        ctx.world.journal.external_inventory_costs()[0]
            .basis
            .unwrap()
            .book,
        80
    );
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .titled_lots()
            .find(|&(cell, lot)| cell == s.cell && lot.owner == Account::Group(s.buyer))
            .and_then(|(_, lot)| lot.basis)
            .unwrap()
            .book,
        120
    );
}

#[test]
fn live_collateral_sale_collects_configured_charges_before_servicing_the_bill() {
    use fes_sim::economy::HouseholdCash;
    use fes_sim::economy::{quote_market_order, MarketOrder};
    use fes_sim::pipeline::TurnPipeline;
    use fes_sim::TierSchedule;

    let charges = [
        "market.commission_permille,20",
        "market.storage_permille_per_week,15",
    ];
    let mut s = scene_with(&charges, 2_000);
    let lender = s.bank;
    let id = advance_against_ten_units(&mut s, lender, 0);
    let ctx = s.sim.context_mut();
    let operator = Account::Group(s.operator);
    let payer = Account::Households(s.borrower.node(&ctx.world)).node(&ctx.world) as usize;
    ctx.world.get_mut::<HouseholdCash>().cash[payer] = 10_000_000;
    ctx.schedule = TierSchedule::every_turn();
    TurnPipeline::new(Vec::new()).advance(ctx).unwrap();

    let markets = ctx.world.get_mut::<MarketStore>();
    let good = markets.cell_good[s.cell];
    markets.price[s.cell] = 1_300;
    fes_sim::testing::eras::set_base_price(markets, good, 1_300);
    markets.good_base_demand[good as usize] = 5_000;
    ctx.world.get_mut::<GroupTable>().cash[s.operator as usize] = 12_000;
    ctx.world.journal.clear();

    CreditSystem::default().execute(ctx).unwrap();

    let legs: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .map(|r| (r.payer, r.payee, r.amount, r.kind))
        .collect();
    assert_eq!(
        legs,
        [
            (operator, s.borrower, 12_000, TransferKind::Purchase),
            (s.borrower, operator, 240, TransferKind::MarketCommission),
            (s.borrower, operator, 300, TransferKind::StorageFee),
            (s.borrower, lender, 98, TransferKind::Repay),
            (s.borrower, lender, 2, TransferKind::Interest),
        ]
    );
    assert_eq!(ctx.world.get::<GroupTable>().cash[s.operator as usize], 540);
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f as usize], 11_458);
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.pledged_units(id), 0);
    assert_eq!(markets.owned_by(s.cell, operator), 10);

    let markets = ctx.world.get_mut::<MarketStore>();
    for lot in markets.quote_owned(s.cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(s.cell, lot.owner, lot.units);
    }
    markets.price[s.cell] = 3_000;
    assert!(markets.consign_owned(s.cell, s.borrower, 1));
    let next = quote_market_order(
        ctx,
        MarketOrder {
            buyer: Account::Households(payer as i32),
            cell: s.cell,
            units: 1,
            limit: 3_000,
        },
    )
    .unwrap();
    assert_eq!((next.commission, next.storage), (60, 0));
}

#[test]
fn funded_loan_and_sale_waterfall_conserve_coins_and_title_for_each_lender() {
    for (bank, cash_after_advance, opening) in [(true, 0, 0), (false, 98, -200)] {
        let mut s = scene();
        let lender = if bank {
            s.bank
        } else {
            Account::Group(s.guild)
        };
        let id = advance_against_ten_units(&mut s, lender, cash_after_advance);
        let Account::Facility(f) = s.borrower else {
            unreachable!()
        };
        let ctx = s.sim.context_mut();
        ctx.world.get_mut::<FacilityTable>().cash[f as usize] = opening;
        ctx.world.journal.clear();
        assert!(fill_pledged(
            ctx,
            id,
            CollateralOrder {
                buyer: Account::Group(s.buyer),
                units: 10,
                price: 12,
                commission: 2,
                storage: 3
            }
        ));
        assert!(ctx.world.get::<BillRoom>().secured.is_empty());
        assert_eq!(bank_cash(ctx, lender), 100);
        let groups = ctx.world.get::<GroupTable>();
        assert_eq!(groups.cash[s.operator as usize], 5);
        assert_eq!(groups.cash[s.buyer as usize], 0);
        assert_eq!(
            ctx.world.get::<FacilityTable>().cash[f as usize],
            opening + 15
        );
        check_sale_journal(&s, lender);
    }
}

fn check_persisted_write_off(reopened: &Simulation, s: &Scene, turn: i32) {
    let ctx = reopened.context();
    assert!(ctx.world.journal.accruals().iter().any(|a| a.week == turn
        && a.payer == s.bank
        && a.payee == s.borrower
        && a.kind == TransferKind::WriteOff
        && a.amount == 30));
    let saved = Simulation::load(
        (*reopened.context().services.database).clone(),
        (*reopened.context().services.map).clone(),
        &reopened.save(),
    )
    .unwrap();
    assert_eq!(
        saved.world().journal.accruals(),
        reopened.world().journal.accruals()
    );
}

#[test]
fn debtor_and_creditor_keep_the_same_deficiency_or_record_a_nonrecourse_loss() {
    for recourse in [true, false] {
        let mut s = scene();
        let ctx = s.sim.context_mut();
        let id = issue_bill(ctx, s.cell, s.borrower, s.bank, 10, 100, recourse).unwrap();
        let Account::Facility(f) = s.borrower else {
            unreachable!()
        };
        ctx.world.get_mut::<FacilityTable>().cash[f as usize] = 0;
        assert!(fill_pledged(
            ctx,
            id,
            CollateralOrder {
                buyer: Account::Group(s.buyer),
                units: 5,
                price: 7,
                commission: 0,
                storage: 0
            }
        ));
        assert_eq!(ctx.world.get::<MarketStore>().pledged_units(id), 5);
        let save = s.sim.save();
        let mut reopened = Simulation::load(
            (*s.sim.context().services.database).clone(),
            (*s.sim.context().services.map).clone(),
            &save,
        )
        .unwrap();
        let ctx = reopened.context_mut();
        assert_eq!(ctx.world.get::<BillRoom>().secured[0].balance, 65);
        assert_eq!(ctx.world.get::<MarketStore>().pledged_units(id), 5);
        assert!(fill_pledged(
            ctx,
            id,
            CollateralOrder {
                buyer: Account::Group(s.buyer),
                units: 5,
                price: 7,
                commission: 0,
                storage: 0
            }
        ));
        let turn = ctx.turn();
        ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
        CreditSystem::default().execute(ctx).unwrap();
        if recourse {
            assert_eq!(ctx.world.get::<BillRoom>().secured[0].balance, 30);
            let stmt = fes_sim::stats::disclosure::true_statement(
                ctx,
                s.guild as usize,
                &Default::default(),
                None,
                None,
            )
            .unwrap();
            assert_eq!(stmt.balance.loans, 30);
            assert_eq!(stmt.balance.receivables, 0);
        } else {
            assert!(ctx.world.get::<BillRoom>().secured.is_empty());
            assert_eq!(ctx.services.get::<CreditStats>().bills_lost, 30);
        }
        assert_eq!(ctx.world.get::<GroupTable>().cash[s.buyer as usize], 50);
        if !recourse {
            check_persisted_write_off(&reopened, &s, turn);
        }
    }
}

#[test]
fn unfunded_credit_sale_and_unsold_mature_security_preserve_rights() {
    let mut s = scene();
    let ctx = s.sim.context_mut();
    let Account::Group(bank) = s.bank else {
        unreachable!()
    };
    ctx.world.get_mut::<GroupTable>().cash[bank as usize] -= 1;
    assert!(issue_bill(ctx, s.cell, s.borrower, s.bank, 10, 100, true).is_none());
    assert_eq!(
        ctx.world.get::<MarketStore>().owned_by(s.cell, s.borrower),
        10
    );
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    let id = issue_bill(
        ctx,
        s.cell,
        s.borrower,
        Account::Group(s.guild),
        10,
        100,
        true,
    )
    .unwrap();
    let turn = ctx.turn();
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    ctx.world.get_mut::<FacilityTable>().cash[f as usize] = 0;
    ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
    let order = CollateralOrder {
        buyer: Account::Group(s.buyer),
        units: 10,
        price: 13,
        commission: 0,
        storage: 0,
    };
    assert!(!fill_pledged(ctx, id, order));
    assert!(!fill_pledged(
        ctx,
        id,
        CollateralOrder {
            buyer: Account::Group(i32::MAX),
            ..order
        }
    ));
    CreditSystem::default().execute(ctx).unwrap();
    assert_eq!(ctx.world.get::<BillRoom>().secured[0].balance, 100);
    assert_eq!(ctx.world.get::<MarketStore>().pledged_units(id), 10);
    ctx.world.get_mut::<FacilityTable>().cash[f as usize] = 100;
    CreditSystem::default().execute(ctx).unwrap();
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    assert_eq!(
        ctx.world
            .get_mut::<MarketStore>()
            .withdraw_owned(s.cell, s.borrower, 10),
        10
    );
}

#[test]
fn a_facility_sale_preserves_the_sellers_stock_and_refuses_encumbered_title() {
    use fes_sim::agents::asset_prices::{asking_price, Refs};
    use fes_sim::commands::facility::BuyFacility;
    use fes_sim::{Command, CommandResult};
    let mut s = scene();
    let ctx = s.sim.context_mut();
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let facilities = ctx.world.get::<FacilityTable>();
    let at = facilities.node[f as usize];
    let currency = ctx.services.get::<NodeTable>().continent[at as usize];
    let price = asking_price(
        &ctx.world,
        Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        },
        f as usize,
    );
    ctx.world.get_mut::<fes_sim::agents::PlayerState>().node = at;
    ctx.world.get_mut::<fes_sim::agents::PlayerState>().coins[currency as usize] = price;
    let buy = BuyFacility {
        facility: f,
        price,
        axis: 0,
    };
    assert_eq!(buy.validate(ctx), CommandResult::Ok);
    let id = issue_bill(ctx, s.cell, s.borrower, s.bank, 5, 50, true).unwrap();
    assert!(matches!(buy.validate(ctx),CommandResult::Error(reason) if reason.contains("bills")));
    assert!(fill_pledged(
        ctx,
        id,
        CollateralOrder {
            buyer: Account::Group(s.buyer),
            units: 5,
            price: 10,
            commission: 0,
            storage: 0
        }
    ));
    let price = asking_price(
        &ctx.world,
        Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        },
        f as usize,
    );
    ctx.world.get_mut::<fes_sim::agents::PlayerState>().coins[currency as usize] = price;
    let buy = BuyFacility { price, ..buy };
    assert_eq!(buy.validate(ctx), CommandResult::Ok);
    buy.apply(ctx);
    assert_eq!(
        ctx.world.get::<MarketStore>().owned_by(s.cell, s.borrower),
        0
    );
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .owned_by(s.cell, Account::Group(s.guild)),
        5
    );
}

#[test]
fn left_behind_workshop_cannot_pledge_its_stock_for_a_new_bill() {
    use fes_sim::seasons::crops::Closing;

    let mut s = scene();
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let ctx = s.sim.context_mut();
    let mut issue = |state| {
        fes_sim::testing::eras::set_closing(&mut ctx.world, f as usize, state);
        issue_bill(ctx, s.cell, s.borrower, s.bank, 10, 100, true)
    };
    assert_eq!(issue(Closing::WhenFree), None);
    assert!(issue(Closing::NotDue).is_some());
}
