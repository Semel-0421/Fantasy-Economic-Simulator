use super::*;
use crate::agents::credit_system::BOND_PLAYER_HOLDER;
use crate::stats::aggregate::GroupFlows;
use crate::stats::journal_tests::fixture;

#[test]
fn operating_cash_converts_the_net_of_foreign_proceeds_and_withholding() {
    use fes_core::Fx;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let home = ctx.world.account_continent_node(0);
    let market = ctx.world.account_continent_node(1);
    ctx.world.get_mut::<GroupTable>().node[0] = home;
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::ONE;
    rates[1] = Fx::from_ratio(1, 2);
    let mut foreign = NodeFlows::default();
    foreign.cash_received.insert(TransferKind::Purchase, 4);
    foreign.cash_paid.insert(TransferKind::FxFee, 1);
    let mut period = QuarterStats {
        by_group: vec![GroupFlows {
            by_node: [(market, foreign)].into(),
        }],
        ..Default::default()
    };
    let filing = statement_from_balance(ctx, 0, &period, None, None, Balance::default());
    assert_eq!(filing.income.cash_received[&TransferKind::Purchase], 2);
    assert_eq!(filing.income.cash_paid[&TransferKind::FxFee], 1);
    assert_eq!(filing.cash_flow.operating, 2);
    let foreign = period.by_group[0].by_node.get_mut(&market).unwrap();
    let large = 6_000_000_000_000_000_000;
    foreign.cash_received.insert(TransferKind::Purchase, large);
    foreign.cash_received.insert(TransferKind::Fee, large);
    foreign.cash_paid.clear();
    let filing = statement_from_balance(ctx, 0, &period, None, None, Balance::default());
    assert_eq!(filing.cash_flow.operating, large);
}

#[test]
fn facility_escrow_cash_moves_out_of_group_only_when_paid_to_an_outsider() {
    use crate::agents::requests::{least::open_entry, settle::pay_detached};
    use crate::agents::requests::{request_id, NewRequest, Poster};
    use crate::agents::RequestBoard;
    use crate::stats::set_facility_group;
    use fes_core::GoodId;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    ctx.world.get_mut::<GroupTable>().node[0] = node;
    set_facility_group(&mut ctx.world, 0, 0);
    ctx.world.get_mut::<FacilityTable>().cash[0] = 100;
    let opening = balance_sheets(ctx)[0].cash;
    let poster = Poster::Facility(0);
    let request = NewRequest {
        poster,
        node,
        good: 0,
        min_grade: GoodId(0).grade(),
        quantity: 2,
        reward: 15,
        posted: ctx.turn(),
        deadline: ctx.turn() + 2,
    };
    let escrow = Account::RequestEscrow(request_id(poster, request.good));
    let paid = [(Account::Facility(0), 30)];
    let row = open_entry(&mut ctx.world, &ctx.services, request, &paid).unwrap();
    assert_eq!(balance_sheets(ctx)[0].cash, opening);
    let amount = ctx.world.get_mut::<RequestBoard>().deliver(row, 1);
    let household = Account::Households(ctx.world.household_account_node(node));
    pay_detached(
        &mut ctx.world,
        escrow,
        household,
        amount,
        TransferKind::Purchase,
    );
    assert_eq!(ctx.world.get::<RequestBoard>().escrow_of(0), 15);
    assert_eq!(balance_sheets(ctx)[0].cash, opening - 15);
}

#[test]
fn equity_is_assets_minus_liabilities_when_the_basis_is_known() {
    let mut b = Balance {
        cash: 70,
        inputs: Some(4),
        receivables: 12,
        facilities: Some(15),
        ventures: Some(6),
        loans: 17,
        bonds: 5,
        claims_due: 2,
        contract_advances: 3,
        bond_holdings: 11,
        advances_received: 9,
        equity: None,
        outside_equity: None,
    };
    assert_eq!(b.net_assets(), Some(88));
    b.inputs = None;
    assert_eq!(b.net_assets(), None);
}

#[test]
fn red_flag_raised_when_receivables_outrun_revenue() {
    let sim = fixture();
    let ctx = sim.context();
    let seat = ctx.world.get::<GroupTable>().node[0];
    let mut postings = NodeFlows::default();
    postings.cash_received.insert(TransferKind::Purchase, 110);
    postings.cash_received.insert(TransferKind::BondIssue, 25);
    postings.accrued_expense.insert(TransferKind::Claim, 3);
    let mut prior = Statement::default();
    prior
        .income
        .cash_received
        .insert(TransferKind::Purchase, 100);
    prior.balance.receivables = 10;
    prior.balance.claims_due = 2;
    let period = QuarterStats {
        year: 1,
        quarter: 2,
        by_group: vec![GroupFlows {
            by_node: [(seat, postings)].into(),
        }],
        ..Default::default()
    };
    let current = statement_from_balance(
        ctx,
        0,
        &period,
        Some(&prior),
        Some(30),
        Balance {
            receivables: 12,
            ..Default::default()
        },
    );
    assert_eq!(current.flags.receivables_outrun_revenue, Some(true));
    assert_eq!(current.flags.quarter_end_spike, Some(true));
    assert_eq!(current.cash_flow.financing, 25);
    assert_eq!(current.cash_flow.operating, 110);
    // Neither the last statement nor the quarter's accruals: only an open debt is owed.
    assert_eq!(current.balance.claims_due, 0);
}

#[test]
fn storage_fees_owed_lower_the_debtors_equity_and_never_add_up() {
    use crate::economy::{markets::InventoryBasis, MarketStore};
    let source = fes_data::FileDataSource::new(fes_core::testing::free_data_dir());
    let mut db = fes_data::database::GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_storage_permille_per_week = 1000;
    let map = fes_data::MapDef::load(&source).unwrap();
    let builder = crate::SimulationBuilder::new(db, map, 42);
    let mut sim = builder.with_default_modules().unwrap().build().unwrap();
    let ctx = sim.context_mut();
    let groups = ctx.world.get_mut::<GroupTable>();
    let seat = groups.node[0];
    let [debtor, operator] = [100, 100].map(|cash| groups.add(0, seat, 0, cash, false));
    let filing = |ctx: &SimContext, group: i32, prior| {
        let period = QuarterStats::default();
        true_statement(ctx, group as usize, &period, prior, None).unwrap()
    };
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = (0..markets.price.len())
        .find(|&cell| markets.price[cell] > 0)
        .unwrap();
    let basis = InventoryBasis {
        book: 10,
        group: None,
        tax: None,
    };
    assert!(markets.consign_owned_with_basis(cell, Account::Group(debtor), 2, basis));
    let [debtor_before, operator_before] = [debtor, operator].map(|group| filing(ctx, group, None));

    let markets = ctx.world.get_mut::<MarketStore>();
    let appointed =
        |_, payer| (payer == Account::Group(debtor)).then_some(Account::Group(operator));
    assert_eq!(markets.assess_storage_week(0, appointed).unwrap().len(), 1);
    let owes = filing(ctx, debtor, Some(&debtor_before));
    let holds = filing(ctx, operator, None);

    let equity = |statement: &Statement| statement.balance.equity.unwrap();
    let fee = equity(&debtor_before) - equity(&owes);
    assert!(fee > 0, "the fees are a liability");
    assert!(equity(&holds) > equity(&operator_before));
    assert_eq!(owes.balance.claims_due, 0, "no insurance claim is unpaid");
    assert_eq!(filing(ctx, debtor, Some(&owes)), owes);
}

#[test]
fn sale_to_the_crown_counts_in_the_closing_weeks_sales() {
    closes_with_a_sale(TransferKind::MetalPurchase);
}

#[test]
fn sale_to_an_owner_counts_in_the_closing_weeks_sales() {
    closes_with_a_sale(TransferKind::OwnerConsumption);
}

fn closes_with_a_sale(kind: TransferKind) {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let home = nodes.continent[world.get::<GroupTable>().node[0] as usize];
    let purses = world.get::<PurseState>();
    let nation = (0..purses.nation_count).find(|&n| purses.continent_of(n) == home);
    let crown = Account::BankReserve(nation.expect("a nation of the company's continent") as i32);
    world
        .get_mut::<crate::agents::BankState>()
        .reserve
        .fill(1000);
    world.journal.clear();
    world.get_mut::<crate::SimClock>().turn = crate::clock::WEEKS_PER_QUARTER - 1;
    let paid = crate::stats::transfer(world, crown, Account::Group(0), 100, kind);
    assert_eq!(paid, 100);
    crate::pipeline::finish_turn(ctx).unwrap();
    let filing = ctx.world.group_statements.rows[0].quarters.last();
    let flags = &filing.expect("a closed quarter").statement.flags;
    // All of the quarter's sales fell in its last week.
    assert_eq!(flags.quarter_end_spike, Some(true));
}

#[test]
fn only_groups_with_shares_or_bonds_publish() {
    let mut sim = fixture();
    let w = &mut sim.context_mut().world;
    let g = w.get_mut::<GroupTable>().add(0, 0, 0, 100, false) as usize;
    assert!(!must_disclose(w, g));
    w.get_mut::<BondTable>().add(g as i32, 0, 3);
    assert!(must_disclose(w, g));
    let bonds = w.get_mut::<BondTable>();
    *bonds.face.last_mut().unwrap() = 0;
    w.get_mut::<FacilityTable>().group[0] = g as i32;
    let shares = w.get_mut::<ShareTable>();
    shares.facility.push(0);
    shares.holder.push(0);
    shares.count.push(2);
    assert!(must_disclose(w, g));
}

#[test]
fn visible_only_with_presence_or_ownership() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let location = ctx.world.get::<PlayerState>().node;
    let g = ctx
        .world
        .get_mut::<GroupTable>()
        .add(0, location, 0, 0, false) as usize;
    assert!(can_see_group(ctx, g));
    ctx.world.get_mut::<PlayerState>().travel_destination = location;
    let f = ctx.world.get_mut::<FacilityTable>();
    for owner in &mut f.owner {
        if *owner == OWNER_PLAYER {
            *owner = -1;
        }
    }
    assert!(!can_see_group(ctx, g));
    ctx.world.get_mut::<GroupTable>().is_player[g] = 1;
    assert!(can_see_group(ctx, g));
}

#[test]
fn cash_matches_journal_balance_and_seeding_enters_opening_capital() {
    let sim = fixture();
    let ctx = sim.context();
    let groups = ctx.world.get::<GroupTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let agents = ctx.world.get::<AgentTable>();
    let mut expected = groups.cash.clone();
    let nodes = ctx.services.get::<NodeTable>();
    let currency = ctx.world.get::<CurrencyState>();
    for (account, amount) in super::super::Account::balances(&ctx.world) {
        use super::super::Account::*;
        let group = match account {
            Facility(id) => facilities.group[id as usize],
            Merchant(id) => agents.group[id as usize],
            _ => continue,
        };
        if group >= 0 {
            let node = account.node(&ctx.world) as usize;
            expected[group as usize] += currency.convert(
                amount,
                nodes.continent[node] as usize,
                nodes.continent[groups.node[group as usize] as usize] as usize,
            );
        }
    }
    for (g, &cash) in expected.iter().enumerate() {
        let opening = ctx.world.group_statements.latest(g, false, 0, 2).unwrap();
        assert_eq!(opening.balance.cash, cash);
        assert_eq!(opening.cash_flow.operating, 0);
        assert_eq!(opening.cash_flow.financing, cash);
    }
}

fn assert_pooling_records(
    records: &[crate::stats::Record],
    merchant: crate::stats::Account,
    pooled: i32,
) {
    use crate::stats::{Account, Record};

    assert_eq!(
        records,
        &[
            Record {
                payer: Account::Genesis,
                payee: merchant,
                amount: 300,
                kind: TransferKind::Seeding,
                turn: 0
            },
            Record {
                payer: merchant,
                payee: Account::Group(pooled),
                amount: 125,
                kind: TransferKind::InternalFunding,
                turn: 0
            },
        ]
    );
}

fn assert_pooled_statements(ctx: &SimContext, previous: i32, pooled: i32) {
    let statements = &ctx.world.group_statements;
    let before = statements.latest(previous as usize, false, 0, 2).unwrap();
    assert_eq!((before.balance.cash, before.cash_flow.financing), (0, 0));
    let after = statements.latest(pooled as usize, false, 0, 2).unwrap();
    assert_eq!((after.balance.cash, after.cash_flow.financing), (300, 300));
    assert_eq!(after.cash_flow.operating, 0);
    assert_eq!(after.income.cash_received[&TransferKind::Seeding], 300);
    assert!(!after
        .income
        .cash_received
        .contains_key(&TransferKind::InternalFunding));
}

#[test]
fn opening_row_pooling_reassigns_financing_only_in_the_opening_statement() {
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
    use crate::agents::intermediation::set_opening_member_group;
    use crate::stats::{transfer, Account};

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let home = world.get::<AgentTable>().home[0];
    let groups = world.get_mut::<GroupTable>();
    let previous = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
    let pooled = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
    let agents = world.get_mut::<AgentTable>();
    let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    agents.group[row] = previous;
    let merchant = Account::Merchant(row as i32);
    let start = world.journal.records().len();
    assert_eq!(
        transfer(
            world,
            Account::Genesis,
            merchant,
            300,
            TransferKind::Seeding
        ),
        300
    );
    set_opening_member_group(world, row as i32, pooled).unwrap();
    assert_eq!(
        transfer(
            world,
            merchant,
            Account::Group(pooled),
            125,
            TransferKind::InternalFunding
        ),
        125
    );
    let original_cash = world.journal.records().to_vec();
    assert_pooling_records(&original_cash[start..], merchant, pooled);
    let cuts = |world: &crate::WorldState| {
        world
            .journal
            .merchant_ownership
            .iter()
            .map(|cut| {
                (
                    cut.merchant,
                    cut.turn,
                    cut.previous,
                    cut.receiving,
                    cut.cash,
                    cut.accruals,
                    cut.goods,
                )
            })
            .collect::<Vec<_>>()
    };
    let original_cuts = cuts(world);
    let &(_, _, from, to, cash_cut, _, _) = original_cuts.last().unwrap();
    assert_eq!((from, to, cash_cut), (previous, pooled, start + 1));

    crate::stats::statement_history::initialize(ctx);
    assert_pooled_statements(ctx, previous, pooled);
    assert_eq!(ctx.world.journal.records(), original_cash);
    assert_eq!(cuts(&ctx.world), original_cuts);

    let quarter = crate::stats::aggregate::current_quarter(&ctx.world, ctx.services.get());
    assert_eq!(
        quarter.by_group[previous as usize].by_node[&home].cash_received[&TransferKind::Seeding],
        300
    );
    assert!(quarter.by_group[pooled as usize].by_node.is_empty());
}

#[test]
fn player_bond_holdings_are_external_to_the_group() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let g = ctx.world.get_mut::<GroupTable>().add(0, 0, 0, 500, false) as usize;
    ctx.world
        .get_mut::<BondTable>()
        .add(g as i32, BOND_PLAYER_HOLDER, 23);
    let balance = balance_sheets(ctx).swap_remove(g);
    assert_eq!((balance.bonds, balance.bond_holdings), (23, 0));
}

#[test]
fn group_balance_eliminates_internal_bonds_and_contract_advances() {
    use crate::agents::contract_system::{of_merchant, ContractRoute, NewContract};

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let group = ctx.world.get::<AgentTable>().group[0];
    assert!(group >= 0);
    let node = ctx.world.get::<GroupTable>().node[group as usize];
    let before = balance_sheets(ctx).swap_remove(group as usize);
    ctx.world.get_mut::<BondTable>().add(group, !group, 23);
    ctx.world.get_mut::<ContractTable>().add(NewContract {
        seller: group,
        buyer: of_merchant(0),
        route: ContractRoute {
            from_node: node,
            to_node: node,
            ..Default::default()
        },
        quantity: 1,
        unit_price: 10,
        end_turn: 30,
        prepaid: 10,
    });
    assert_eq!(balance_sheets(ctx).swap_remove(group as usize), before);
}

#[test]
fn nonempty_uncosted_inventory_and_undated_facilities_keep_equity_unknown() {
    use crate::agents::InputStore;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    let g = ctx
        .world
        .get_mut::<GroupTable>()
        .add(0, node, 0, 100, false) as usize;
    ctx.world.get_mut::<FacilityTable>().group[0] = g as i32;
    ctx.world.get_mut::<FacilityTable>().level[0] = 1;
    ctx.world.facility_basis.reset(0);
    let store = ctx.world.get_mut::<InputStore>();
    store.set_cap(0, 0, 5);
    store.add(0, 0, 1);
    let statement = true_statement(ctx, g, &QuarterStats::default(), None, None).unwrap();
    assert_eq!(
        (
            statement.balance.facilities,
            statement.balance.inputs,
            statement.balance.equity
        ),
        (None, None, None)
    );
    assert!(true_statement(ctx, usize::MAX, &QuarterStats::default(), None, None).is_none());
}

#[test]
fn group_statement_values_inventory_in_seat_currency_without_counting_internal_margin() {
    use crate::agents::{
        cargo::{guild_hall_holder, warehouse_holder},
        CargoTable, InputStore,
    };
    use crate::economy::{markets::InventoryBasis, MarketStore};
    use fes_core::Fx;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    let nodes = ctx.services.get::<NodeTable>();
    let local = nodes.continent[node as usize] as usize;
    let seat = nodes
        .continent
        .iter()
        .position(|&c| c as usize != local)
        .unwrap();
    let seat_currency = nodes.continent[seat] as usize;
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(0, seat as i32, 0, 100, false);
    ctx.world.get_mut::<CurrencyState>().exchange_rate[local] = Fx::from_int(2);
    ctx.world.get_mut::<CurrencyState>().exchange_rate[seat_currency] = Fx::ONE;
    ctx.world.get_mut::<FacilityTable>().group[0] = group;
    ctx.world.get_mut::<FacilityTable>().level[0] = 0;
    *ctx.world.get_mut::<InputStore>() = InputStore::default();
    let before = true_statement(ctx, group as usize, &QuarterStats::default(), None, None)
        .unwrap()
        .balance;
    assert_eq!(before.inputs, Some(0));
    let opening_equity = before.equity.unwrap();

    let inputs = ctx.world.get_mut::<InputStore>();
    inputs.set_cap(0, 0, 5);
    let basis = InventoryBasis {
        book: 20,
        group: Some((group, 11)),
        tax: None,
    };
    assert_eq!(inputs.add_with_basis(0, 0, 2, Some(basis)), 0);
    let markets = ctx.world.get_mut::<MarketStore>();
    let market = (0..markets.market_count())
        .find(|&n| nodes.continent[n] as usize == local && markets.market_cell_count[n] > 0)
        .unwrap();
    let cell = markets.market_cell_start[market] as usize;
    assert!(markets.consign_owned_with_basis(cell, Account::Group(group), 2, basis));
    let holder = guild_hall_holder(market as i32);
    ctx.world.get_mut::<CargoTable>().add_with_basis(
        holder,
        0,
        1,
        Some(InventoryBasis {
            book: 3,
            group: None,
            tax: None,
        }),
    );
    let balance = true_statement(ctx, group as usize, &QuarterStats::default(), None, None)
        .unwrap()
        .balance;
    assert_eq!(balance.inputs, Some(44));
    assert_eq!(balance.equity, Some(opening_equity + 44));
    assert_eq!(balance.cash, before.cash);

    let owner = ctx.world.get::<FacilityTable>().owner[0];
    ctx.world.get_mut::<FacilityTable>().owner[0] = crate::agents::facilities::OWNER_PLAYER;
    ctx.world
        .get_mut::<CargoTable>()
        .change(warehouse_holder(0), 0, 1);
    let personal = true_statement(ctx, group as usize, &QuarterStats::default(), None, None)
        .unwrap()
        .balance;
    assert_eq!(personal.inputs, Some(44));
    ctx.world.get_mut::<FacilityTable>().owner[0] = owner;
    let balance = true_statement(ctx, group as usize, &QuarterStats::default(), None, None)
        .unwrap()
        .balance;
    assert_eq!(balance.inputs, None);
    assert_eq!(balance.equity, None);
    assert_eq!(balance.cash, before.cash);
}

#[test]
fn depreciation_lowers_seeded_facility_value_without_a_journal_posting() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let facilities = ctx.world.get::<FacilityTable>();
    let node = facilities.node[0];
    let seeded = crate::agents::asset_prices::facility_value(&ctx.services.database, facilities, 0);
    let group = ctx.world.get_mut::<GroupTable>().add(0, node, 0, 25, false) as usize;
    ctx.world.get_mut::<FacilityTable>().group[0] = group as i32;
    let records = ctx.world.journal.records().to_vec();
    let opening = balance_sheets_at(ctx, 0).swap_remove(group);
    let halfway = balance_sheets_at(ctx, 520).swap_remove(group);
    assert_eq!(opening.facilities, Some(seeded));
    assert_eq!(halfway.facilities, Some(seeded / 2));
    assert_eq!(halfway.cash, opening.cash);
    assert_eq!(ctx.world.journal.records(), records);
}

fn consolidation_market(ctx: &SimContext) -> (usize, i32, usize) {
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<crate::economy::MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    let (facility, &node) = facilities
        .node
        .iter()
        .enumerate()
        .find(|&(_, &node)| {
            nodes.ancestor_at(node, fes_core::WorldLevel::Nation) >= 0
                && markets.market_cell_count[node as usize] > 0
        })
        .unwrap();
    (
        facility,
        node,
        markets.market_cell_start[node as usize] as usize,
    )
}

fn assert_source_goods(
    source: &[crate::stats::GoodsRecord],
    (producer, buyer, outside): (Account, Account, Account),
) {
    assert_eq!(
        (
            source[0].seller,
            source[0].buyer,
            source[0].qty,
            source[0].value
        ),
        (producer, buyer, 10, 100)
    );
    assert_eq!(
        (
            source[1].seller,
            source[1].buyer,
            source[1].qty,
            source[1].value
        ),
        (buyer, outside, 4, 60)
    );
}

fn assert_closing_inventory_note(
    ctx: &mut SimContext,
    group: i32,
    source: &[crate::stats::GoodsRecord],
) {
    let closing = crate::clock::WEEKS_PER_QUARTER - 1;
    ctx.world.get_mut::<crate::SimClock>().turn = closing;
    crate::pipeline::finish_turn(ctx).unwrap();
    let notes = &ctx.world.inventory_notes[&closing][&group];
    assert_eq!(notes.len(), 1);
    let note = &notes[0];
    assert_eq!(note.inventory.known_units, 6);
    assert_eq!(
        (note.inventory.legal_cost, note.inventory.group_cost),
        (60, 36)
    );
    assert_eq!(
        (note.evidenced_sale_units, note.evidenced_cost_of_sales),
        (4, 24)
    );
    let archive = ctx
        .world
        .journal_archive
        .read_period(closing)
        .unwrap()
        .unwrap();
    assert_eq!(archive.journal.goods(), source);
}

#[test]
fn consolidation_preserves_internal_inventory_cost_until_external_sale() {
    use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
    use crate::economy::markets::InventoryBasis;
    use crate::economy::settlement::{clear_market_order, record_shelf_sale, MarketOrder};
    use crate::economy::MarketStore;
    use crate::stats::{set_facility_group, transfer, GoodsRecord};

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let (facility, node, cell) = consolidation_market(ctx);
    let groups = ctx.world.get_mut::<GroupTable>();
    let group = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 100, false);
    let outside = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 60, false));
    set_facility_group(&mut ctx.world, facility, group);
    *ctx.world.get_mut::<crate::agents::InputStore>() = Default::default();
    let producer = Account::Facility(facility as i32);
    let buyer = Account::Group(group);
    ctx.world.journal.clear();
    let markets = ctx.world.get_mut::<MarketStore>();
    let opening = markets.quote_owned(cell, Account::Genesis, i32::MAX);
    assert!(markets.consume_owned(cell, &opening));
    markets.price[cell] = 10;
    assert!(markets.consign_owned_with_basis(
        cell,
        producer,
        10,
        InventoryBasis {
            book: 60,
            group: None,
            tax: None
        },
    ));
    let lots = markets.withdraw_owned_with_basis(cell, producer, 10);
    assert_eq!(lots.len(), 1);
    let sale = GoodsRecord {
        seller: producer,
        buyer,
        good: markets.cell_good[cell],
        qty: 10,
        value: 100,
        turn: ctx.turn(),
    };
    assert_eq!(
        transfer(&mut ctx.world, buyer, producer, 100, TransferKind::Purchase),
        100
    );
    record_shelf_sale(&mut ctx.world, cell, cell, sale, lots[0]);
    ctx.world.get_mut::<MarketStore>().price[cell] = 15;
    let receipt = clear_market_order(
        ctx,
        MarketOrder {
            buyer: outside,
            cell,
            units: 4,
            limit: 15,
        },
    )
    .unwrap();
    assert_eq!(receipt.gross, 60);
    let source = ctx.world.journal.goods().to_vec();
    assert_source_goods(&source, (producer, buyer, outside));
    let receipts = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|row| row.kind == TransferKind::Purchase && [producer, buyer].contains(&row.payee))
        .map(|row| row.amount)
        .sum::<i64>();
    let nodes = ctx.services.get::<NodeTable>();
    let period = super::super::aggregate::current_quarter(&ctx.world, nodes);
    let statement = true_statement(ctx, group as usize, &period, None, None).unwrap();
    assert_eq!(receipts, 160);
    assert_eq!(
        statement.income.cash_received[&TransferKind::Purchase],
        receipts - 100
    );
    assert_eq!(statement.balance.inputs, Some(36));

    assert_closing_inventory_note(ctx, group, &source);
}

fn assert_credit_removed(ctx: &mut SimContext, guild: i32) {
    let period =
        super::super::aggregate::current_quarter(&ctx.world, ctx.services.get::<NodeTable>());
    let statement = true_statement(ctx, guild as usize, &period, None, None).unwrap();
    assert_eq!(
        (
            statement.balance.loans,
            statement.balance.receivables,
            statement.balance.cash
        ),
        (0, 0, 98)
    );
    assert!(!statement
        .income
        .accrued_income
        .contains_key(&TransferKind::Interest));
    assert!(!statement
        .income
        .accrued_expense
        .contains_key(&TransferKind::Interest));
    assert!(!statement
        .income
        .cash_received
        .contains_key(&TransferKind::Loan));
    assert!(!statement.income.cash_paid.contains_key(&TransferKind::Loan));
    assert_eq!(statement.income.cash_paid[&TransferKind::Fee], 2);
}

#[test]
fn consolidation_removes_internal_credit_and_keeps_external_financing_fee() {
    use crate::agents::credit::issue_bill;
    use crate::agents::groups::KIND_GUILD;
    use crate::economy::MarketStore;
    use crate::stats::{set_facility_group, transfer, Accrual};
    use crate::world::NodeBanks;
    use std::sync::Arc;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.bill_cap_weeks = 8;
    config.bill_discount = Fx::from_permille(50);
    let (facility, node, cell) = consolidation_market(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
    let bank = Account::BankReserve(nation);
    let guild = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_GUILD, node, -1, 100, false);
    set_facility_group(&mut ctx.world, facility, guild);
    ctx.world.get_mut::<FacilityTable>().cash[facility] = 0;
    ctx.world.get_mut::<BillRoom>().room[nation as usize] = 105;
    let borrower = Account::Facility(facility as i32);
    let lender = Account::Group(guild);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 21;
    assert!(markets.consign_owned(cell, borrower, 10));
    ctx.world.journal.clear();
    let id = issue_bill(ctx, cell, borrower, lender, 10, 105, true).unwrap();
    let bill = ctx
        .world
        .get::<BillRoom>()
        .secured
        .iter()
        .find(|bill| bill.id == id)
        .unwrap();
    assert_eq!(
        (bill.borrower, bill.lender, bill.advance, bill.balance),
        (borrower, lender, 100, 105)
    );
    let week = ctx.turn();
    ctx.world.journal.accrue(Accrual {
        week,
        payer: borrower,
        payee: lender,
        amount: 5,
        kind: TransferKind::Interest,
    });
    assert_eq!(
        transfer(&mut ctx.world, borrower, bank, 2, TransferKind::Fee),
        2
    );
    let cash = ctx.world.journal.records();
    assert_eq!(
        (cash[0].payer, cash[0].payee, cash[0].amount, cash[0].kind),
        (lender, borrower, 100, TransferKind::Loan)
    );
    assert_eq!(
        (cash[1].payer, cash[1].payee, cash[1].amount, cash[1].kind),
        (borrower, bank, 2, TransferKind::Fee)
    );
    assert_eq!(ctx.world.journal.accruals()[0].amount, 5);
    assert_credit_removed(ctx, guild);
}

#[test]
fn balance_stores_what_outside_holders_own_when_it_is_made() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    let group = ctx.world.get_mut::<GroupTable>().add(0, node, 0, 25, false) as usize;
    ctx.world.get_mut::<FacilityTable>().group[0] = group as i32;
    ctx.world.get_mut::<crate::agents::ShareTable>().add(
        0,
        crate::agents::asset_prices::households_holder(0),
        30,
    );
    let expected = crate::agents::share_capital::outside_equity(
        &ctx.world,
        crate::commands::support::refs(ctx),
        group as i32,
    );
    assert!(expected > 0);
    let balance = balance_sheets_at(ctx, 0).swap_remove(group);
    assert_eq!(balance.outside_equity, Some(expected));
}
