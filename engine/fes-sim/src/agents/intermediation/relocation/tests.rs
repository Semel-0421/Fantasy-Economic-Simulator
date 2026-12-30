mod capacity;
mod decision;

use super::saved::{ManifestItem, Move, Portion, Trip};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::KIND_CARRIER;
use crate::agents::intermediation::arrears::collect_arrears;
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::tax::prepare_company_tax_periods;
use crate::agents::intermediation::{
    tax_books, CarriageTerms, Debt, DebtKind, Escrow, RiskTerms, SettlementStatus,
};
use crate::agents::splendour::Splendour;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::CurrencyState;
use crate::stats::{relocation_transfer, transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances};
use crate::{SimClock, SimContext, Simulation, SimulationBuilder, WorldState};
use fes_core::testing::written_roads_data_dir;
use fes_core::{Fx, RouteTerrain};
use fes_data::{database::GameDatabase, map::RouteDef, FileDataSource, MapDef};

const ORIGIN: &str = "aur_n1_r2_c1";
const DESTINATION: &str = "bor_n1_r1_c2";
const DEPARTURE: i32 = 1;
const TRAVEL: i32 = 3;
const ARRIVAL: i32 = DEPARTURE + TRAVEL;

/// A move whose rows stand at the destination and brought nothing: the next opening completes it.
pub(crate) fn arrive(ctx: &mut SimContext, company: i32, rows: &[i32], destination: i32) {
    let origin = ctx.world.get::<GroupTable>().node[company as usize];
    let agents = ctx.world.get_mut::<AgentTable>();
    for &row in rows {
        agents.node[row as usize] = destination;
    }
    let now = ctx.turn();
    let ledger = &mut ctx.world.get_mut::<ContractTable>().relocations;
    let movement = Move {
        origin,
        destination,
        decided: now,
        ready_turn: now,
        cap: 100,
        fixed_cost: 0,
        outward_weeks: TRAVEL,
        return_weeks: TRAVEL,
        wallet: ledger.wallet(company, origin),
        returning: false,
        moving_home: rows.to_vec(),
        parked: rows.to_vec(),
        trips: Vec::new(),
        manifest: Vec::new(),
        last_dispatch: Some(now),
    };
    ledger.moves.insert(company, movement);
}

struct Journey {
    company: i32,
    row: i32,
    wallet: Account,
}

struct Fixture {
    sim: Simulation,
    origin: i32,
    destination: i32,
    source_currency: i32,
    destination_currency: i32,
}

impl Fixture {
    fn new(mode: i32, reserve: i64) -> Self {
        Self::with_fee(mode, reserve, Fx::ZERO)
    }

    fn with_fee(mode: i32, reserve: i64, fee: Fx) -> Self {
        Self::configured(mode, reserve, fee, |_, _| {})
    }

    fn configured(
        mode: i32,
        reserve: i64,
        fee: Fx,
        configure: impl FnOnce(&mut GameDatabase, &mut MapDef),
    ) -> Self {
        let source = FileDataSource::new(written_roads_data_dir());
        let mut database = GameDatabase::load(&source).unwrap();
        database.config.world_prehistory_weeks = 0;
        database.config.lod_mode = mode;
        database.config.exchange_fee = fee;
        database.config.merchant_upkeep.fill(0);
        database.config.terrain_extra_turns[RouteTerrain::Road as usize] = 0;
        let mut map = MapDef::load(&source).unwrap();
        for (from, to) in [(ORIGIN, DESTINATION), (DESTINATION, ORIGIN)] {
            map.routes.push(RouteDef {
                from_key: from.into(),
                to_key: to.into(),
                travel_turns: TRAVEL,
                cost_per_unit: 0,
                base_fee: 0,
                terrain: RouteTerrain::Road,
                paved: false,
            });
        }
        configure(&mut database, &mut map);
        let mut sim = SimulationBuilder::new(database, map, 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let origin = nodes.try_find(ORIGIN).unwrap().0;
        let destination = nodes.try_find(DESTINATION).unwrap().0;
        let source_currency = node_currency(nodes, origin);
        let destination_currency = node_currency(nodes, destination);
        assert_ne!(source_currency, destination_currency);
        let roads = ctx.services.get::<RoadDistances>();
        assert_eq!(roads.turns(origin, destination), Some(TRAVEL));
        assert_eq!(roads.turns(destination, origin), Some(TRAVEL));
        let world = &mut ctx.world;
        world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
        let account = Account::InternationalReserve(destination_currency);
        let existing = balance(world, account);
        if existing > reserve {
            transfer(
                world,
                account,
                Account::Genesis,
                existing - reserve,
                TransferKind::WriteOff,
            );
        } else {
            seed(world, account, reserve - existing);
        }
        world.journal.clear();
        Self {
            sim,
            origin,
            destination,
            source_currency,
            destination_currency,
        }
    }

    fn departure(&mut self, coins: i64) -> Journey {
        let world = &mut self.sim.context_mut().world;
        let company = world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, self.origin, -1, 0, false);
        let agents = world.get_mut::<AgentTable>();
        let row = agents.add(self.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = company;
        let row = row as i32;
        let owner = Account::Group(company);
        seed(world, owner, coins);
        let id = world
            .get_mut::<ContractTable>()
            .relocations
            .wallet(company, self.origin);
        let wallet = Account::RelocationCash(id);
        assert_eq!(
            relocation_transfer(world, owner, wallet, coins, TransferKind::Transfer),
            coins
        );
        world.get_mut::<SimClock>().turn = DEPARTURE;
        world.get_mut::<ContractTable>().relocations.moves.insert(
            company,
            Move {
                origin: self.origin,
                destination: self.destination,
                decided: 0,
                ready_turn: ARRIVAL,
                cap: 100,
                fixed_cost: 0,
                outward_weeks: TRAVEL,
                return_weeks: TRAVEL,
                wallet: id,
                returning: false,
                moving_home: vec![row],
                parked: Vec::new(),
                trips: vec![Trip {
                    row,
                    arrival: ARRIVAL,
                    upkeep: 0,
                    paid_through: DEPARTURE,
                    upkeep_node: self.origin,
                    returning: false,
                    portions: vec![Portion {
                        item: 0,
                        units: coins,
                    }],
                }],
                manifest: vec![ManifestItem {
                    cash_owner: Some(owner),
                    stock: None,
                    unit_value: 1,
                    total: coins,
                    waiting: 0,
                    arrived: 0,
                    returned: 0,
                }],
                last_dispatch: Some(DEPARTURE),
            },
        );
        Journey {
            company,
            row,
            wallet,
        }
    }

    fn release_freight(&mut self, journey: &Journey) -> Account {
        let world = &mut self.sim.context_mut().world;
        let shipper = Account::Households(self.origin);
        let carrier = Account::Group(journey.company);
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        let id = state.allocate_contract_id();
        state.carriage.insert(
            id,
            CarriageTerms {
                shipper,
                carrier,
                owner: shipper,
                custodian: Account::Merchant(journey.row),
                lot: id,
                signed_units: 4,
                delivered_units: 1,
                losses: Vec::new(),
                allowance_units: 0,
                deadline_turn: ARRIVAL + TRAVEL,
                replacement_deadline_turn: ARRIVAL + TRAVEL,
                unit_price: 1,
                freight: 65,
                currency: self.source_currency,
                risk: RiskTerms::default(),
                replacement: None,
                penalty: 0,
                status: SettlementStatus::Open,
                settlements: Vec::new(),
                closed_turn: None,
            },
        );
        state.escrows.insert(
            id,
            Escrow {
                principal: shipper,
                currency: self.source_currency,
                node: self.origin,
                balance: 0,
            },
        );
        let escrow = Account::ContractEscrow(id);
        seed(world, escrow, 65);
        assert_eq!(
            transfer(world, escrow, carrier, 15, TransferKind::CarriageFreight),
            15
        );
        escrow
    }

    fn reload(&mut self) {
        let services = &self.sim.context().services;
        self.sim = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &self.sim.save(),
        )
        .unwrap();
    }

    fn opening(&mut self, turn: i32) {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = turn;
        super::advance_at_opening(ctx);
    }

    fn reserves(&self) -> [i64; 2] {
        [self.source_currency, self.destination_currency]
            .map(|id| balance(self.sim.world(), Account::InternationalReserve(id)))
    }

    fn currencies(&self) -> [i64; 2] {
        let ctx = self.sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        [self.source_currency, self.destination_currency].map(|id| {
            let account_total = Account::balances(&ctx.world)
                .filter(|(account, _)| node_currency(nodes, account.node(&ctx.world)) == id)
                .map(|(_, cash)| cash)
                .sum::<i64>();
            assert_eq!(
                account_total,
                crate::agents::seeding::continent_money(&ctx.world, nodes, id as usize)
            );
            account_total
        })
    }

    fn wallet(&self, journey: &Journey) -> i64 {
        let Account::RelocationCash(id) = journey.wallet else {
            unreachable!()
        };
        self.sim
            .world()
            .get::<ContractTable>()
            .relocations
            .account_cash(id)
            .unwrap()
    }

    fn assert_seat(&self, journey: &Journey, node: i32) {
        let world = self.sim.world();
        assert_eq!(Account::Group(journey.company).node(world), node);
        assert_eq!(Account::Merchant(journey.row).node(world), node);
    }
}

fn seed(world: &mut WorldState, account: Account, coins: i64) {
    assert_eq!(
        transfer(
            world,
            Account::Genesis,
            account,
            coins,
            TransferKind::Seeding
        ),
        coins
    );
}

fn balance(world: &WorldState, account: Account) -> i64 {
    account.spendable(world).unwrap()
}

fn group_cash(fixture: &Fixture, journey: &Journey) -> i64 {
    balance(fixture.sim.world(), Account::Group(journey.company))
}

#[test]
fn relocation_r83_waiting_freight_converts_with_manifest_after_reload() {
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 100);
        let journey = fixture.departure(80);
        let escrow = fixture.release_freight(&journey);
        let reserves = fixture.reserves();
        let currencies = fixture.currencies();
        fixture.reload();
        assert_eq!(fixture.wallet(&journey), 80);
        assert_eq!(group_cash(&fixture, &journey), 15);
        fixture.assert_seat(&journey, fixture.origin);
        let world = &mut fixture.sim.context_mut().world;
        assert_eq!(journey.wallet.spendable(world), None);
        assert_eq!(
            transfer(world, journey.wallet, escrow, 1, TransferKind::Purchase),
            0
        );

        fixture.opening(ARRIVAL);
        fixture.assert_seat(&journey, fixture.destination);
        assert_eq!(fixture.reserves(), [reserves[0] + 95, 5]);
        assert_eq!(fixture.wallet(&journey), 0);
        assert_eq!(group_cash(&fixture, &journey), 95);
        assert_eq!(balance(fixture.sim.world(), escrow), 50);
        assert_eq!(escrow.node(fixture.sim.world()), fixture.origin);
        assert_eq!(fixture.currencies(), currencies);

        let journal = &fixture.sim.world().journal;
        let flow_amounts: Vec<_> = journal
            .foreign_flows()
            .iter()
            .map(|flow| {
                assert_eq!(
                    (flow.origin, flow.destination),
                    (fixture.source_currency, fixture.destination_currency)
                );
                assert_eq!((flow.paid.len(), flow.received.len()), (1, 1));
                (
                    journal.records()[flow.paid[0]].amount,
                    journal.records()[flow.received[0]].amount,
                )
            })
            .collect();
        assert_eq!(flow_amounts, [(80, 80), (15, 15)]);
    }
}

#[test]
fn relocation_r83_stays_in_old_currency_on_shortfall_and_cancellation() {
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 90);
        let journey = fixture.departure(80);
        fixture.release_freight(&journey);
        let currencies = fixture.currencies();
        let reserves = fixture.reserves();
        fixture.reload();

        fixture.opening(ARRIVAL);
        fixture.assert_seat(&journey, fixture.origin);
        assert_eq!(fixture.wallet(&journey), 80);
        assert_eq!(group_cash(&fixture, &journey), 15);
        assert_eq!(fixture.reserves(), reserves);
        assert!(fixture.sim.world().journal.foreign_flows().is_empty());

        // Enter the return path after the arrival without depending on tax forecasts.
        let ctx = fixture.sim.context_mut();
        let moves = &mut ctx.world.get_mut::<ContractTable>().relocations.moves;
        let movement = moves.get_mut(&journey.company).unwrap();
        assert_eq!(movement.manifest[0].arrived, 80);
        movement.returning = true;
        super::dispatch(ctx);
        assert_eq!(fixture.wallet(&journey), 80);
        assert_eq!(group_cash(&fixture, &journey), 15);
        fixture.opening(ARRIVAL + TRAVEL);
        fixture.assert_seat(&journey, fixture.origin);
        assert_eq!(fixture.wallet(&journey), 0);
        assert_eq!(group_cash(&fixture, &journey), 95);
        assert_eq!(fixture.reserves(), reserves);
        assert_eq!(fixture.currencies(), currencies);
        assert!(fixture.sim.world().journal.foreign_flows().is_empty());
    }
}

#[test]
fn relocation_destination_reserve_is_claimed_in_company_order() {
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 100);
        let first = fixture.departure(80);
        let second = fixture.departure(60);
        let currencies = fixture.currencies();
        let reserves = fixture.reserves();

        fixture.opening(ARRIVAL);
        fixture.assert_seat(&first, fixture.destination);
        fixture.assert_seat(&second, fixture.origin);
        assert_eq!(fixture.reserves(), [reserves[0] + 80, 20]);
        assert_eq!(group_cash(&fixture, &first), 80);
        assert_eq!(fixture.wallet(&first), 0);
        assert_eq!(group_cash(&fixture, &second), 0);
        assert_eq!(fixture.wallet(&second), 60);
        assert_eq!(fixture.currencies(), currencies);

        let destination = Account::InternationalReserve(fixture.destination_currency);
        seed(&mut fixture.sim.context_mut().world, destination, 40);
        let currencies = fixture.currencies();
        fixture.opening(ARRIVAL + 1);
        fixture.assert_seat(&second, fixture.destination);
        assert_eq!(fixture.reserves(), [reserves[0] + 140, 0]);
        assert_eq!(group_cash(&fixture, &second), 60);
        assert_eq!(fixture.wallet(&second), 0);
        assert_eq!(fixture.currencies(), currencies);
    }
}

fn owe_refund(
    ctx: &mut crate::SimContext,
    treasury: Account,
    company: Account,
    currency: i32,
    refund: i64,
) {
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: treasury,
            creditor: company,
            currency,
            kind: DebtKind::TaxRefund,
            accrual_turn: DEPARTURE,
            row: None,
            outstanding: refund,
        });
}

fn collect_converted_arrears(ctx: &mut crate::SimContext) -> i64 {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let nodes = ctx.services.get::<NodeTable>();
    let paid = collect_arrears(
        &mut ctx.world,
        nodes,
        &mut Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        },
    );
    budget.put_back(&mut ctx.world);
    paid
}

#[test]
fn relocation_old_treasury_refund_closes_without_new_taxable_profit() {
    let refund = 12;
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 100);
        let journey = fixture.departure(80);
        let company = Account::Group(journey.company);
        let ctx = fixture.sim.context_mut();
        prepare_company_tax_periods(ctx);
        let ledger = &ctx.world.get::<ContractTable>().company_tax;
        let old_period = ledger.period_at(company, DEPARTURE).unwrap();
        let old_nation = ledger.periods()[&old_period].nation;
        let treasury = Account::BankReserve(old_nation);
        seed(&mut ctx.world, treasury, refund);
        owe_refund(ctx, treasury, company, fixture.source_currency, refund);
        fixture.reload();
        fixture.opening(ARRIVAL);
        fixture.assert_seat(&journey, fixture.destination);
        let currencies = fixture.currencies();
        let reserves = fixture.reserves();

        let ctx = fixture.sim.context_mut();
        prepare_company_tax_periods(ctx);
        let ledger = &ctx.world.get::<ContractTable>().company_tax;
        let new_period = ledger.period_at(company, ARRIVAL).unwrap();
        assert_eq!(ledger.periods()[&old_period].end_turn, Some(ARRIVAL));
        assert_ne!(ledger.periods()[&new_period].nation, old_nation);
        assert_eq!(
            ledger.periods()[&new_period].currency,
            fixture.destination_currency
        );

        let treasury_before = balance(&ctx.world, treasury);
        let company_before = balance(&ctx.world, company);
        let first = ctx.world.journal.records().len();
        assert_eq!(collect_converted_arrears(ctx), refund);
        assert_eq!(treasury_before - balance(&ctx.world, treasury), refund);
        assert_eq!(balance(&ctx.world, company) - company_before, refund);
        let source = Account::InternationalReserve(fixture.source_currency);
        let destination = Account::InternationalReserve(fixture.destination_currency);
        let journal = &ctx.world.journal;
        let postings: Vec<_> = journal.records()[first..]
            .iter()
            .map(|record| {
                assert_eq!(record.kind, TransferKind::CompanyTaxRefund);
                (record.payer, record.payee, record.amount)
            })
            .collect();
        assert_eq!(
            postings,
            [(treasury, source, refund), (destination, company, refund)]
        );
        let linked = journal.foreign_flows().last().unwrap();
        assert_eq!(linked.paid, [first]);
        assert_eq!(linked.received, [first + 1]);

        tax_books::accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
        let contracts = ctx.world.get::<ContractTable>();
        assert!(!contracts
            .intermediation
            .debts
            .iter()
            .any(|debt| debt.creditor == company));
        assert!(!contracts
            .company_tax
            .accruals()
            .iter()
            .any(|entry| entry.period == new_period));
        assert_eq!(
            fixture.reserves(),
            [reserves[0] + refund, reserves[1] - refund]
        );
        assert_eq!(fixture.currencies(), currencies);
    }
}

#[test]
fn relocation_r83_fee_uses_gross_capacity_and_debits_the_new_hq() {
    let fee = Fx::from_permille(100);
    let expected_fees = [80, 15].map(|principal| fee.mul_int(principal));
    let fee_total = expected_fees.iter().sum::<i64>();
    for mode in [1, 2] {
        let mut fixture = Fixture::with_fee(mode, 94, fee);
        let journey = fixture.departure(80);
        fixture.release_freight(&journey);
        let reserves = fixture.reserves();
        fixture.opening(ARRIVAL);
        fixture.assert_seat(&journey, fixture.origin);
        assert_eq!(fixture.reserves(), reserves);
        assert_eq!(group_cash(&fixture, &journey), 15);
        assert_eq!(fixture.wallet(&journey), 80);

        let destination = Account::InternationalReserve(fixture.destination_currency);
        seed(&mut fixture.sim.context_mut().world, destination, 1);
        let currencies = fixture.currencies();
        fixture.opening(ARRIVAL + 1);
        fixture.assert_seat(&journey, fixture.destination);
        assert_eq!(fixture.reserves(), [reserves[0] + 95, fee_total]);
        assert_eq!(group_cash(&fixture, &journey), 95 - fee_total);
        assert_eq!(fixture.currencies(), currencies);

        let ctx = fixture.sim.context();
        let company = Account::Group(journey.company);
        let fees: Vec<_> = ctx
            .world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::FxFee)
            .map(|record| {
                assert_eq!((record.payer, record.payee), (company, destination));
                record.amount
            })
            .collect();
        assert_eq!(fees, expected_fees);
        let stats = crate::stats::aggregate::current_quarter(&ctx.world, ctx.services.get());
        let cash_by_node = &stats.by_group[journey.company as usize].by_node;
        assert_eq!(
            cash_by_node[&fixture.destination].cash_paid[&TransferKind::FxFee],
            fee_total
        );
        assert!(!cash_by_node[&fixture.origin]
            .cash_paid
            .contains_key(&TransferKind::FxFee));
    }
}

#[test]
fn a_relocating_company_keeps_its_figures() {
    use crate::agents::intermediation::partnership::{
        assets::row_assets, figures::RowFigures, Liability, Stake, WorkingAccount,
    };
    for (capital, expected) in [(80, (157, 40)), (0, (0, 43))] {
        let mut fixture = Fixture::with_fee(1, 10_000, Fx::from_permille(10));
        let journey = fixture.departure(150);
        let (company, row) = (journey.company, journey.row);
        let source = fixture.source_currency;
        let rates = fixture.sim.context_mut().world.get_mut::<CurrencyState>();
        rates.exchange_rate[source as usize] = Fx::from_int(2);
        let table = fixture.sim.context_mut().world.get_mut::<ContractTable>();
        let movement = table.relocations.moves.get_mut(&company).unwrap();
        movement.manifest[0].cash_owner = Some(Account::Merchant(row));
        let account = WorkingAccount {
            company,
            capital,
            own: 50,
            held: 20,
            lost: 0,
            share: 500,
            currency: source,
            since: 0,
            stalled: 0,
            idle: 0,
        };
        let stake = Stake {
            company,
            stake: 30,
            base: 40,
            owed: 10,
            currency: source,
            liability: Liability::Unlimited,
        };
        table.partnership.accounts.insert(row, account);
        table.partnership.stakes.insert(row, stake);

        let ctx = fixture.sim.context();
        let assets = row_assets(&ctx.world, ctx.services.get(), &[], row);
        assert_eq!((assets.coins, assets.set_aside), (0, 150), "in transit");
        let account = &ctx.world.get::<ContractTable>().partnership.accounts[&row];
        let account = &account.clone();
        let assets = &assets;
        assert_eq!(RowFigures { account, assets }.own_left(), 50);

        // Coins that reach the row on the way change their currency too.
        let late = Account::Merchant(row);
        seed(&mut fixture.sim.context_mut().world, late, 7);
        fixture.opening(ARRIVAL);
        fixture.assert_seat(&journey, fixture.destination);
        let world = fixture.sim.world();
        let book = &world.get::<ContractTable>().partnership;
        let (account, stake) = (&book.accounts[&row], &book.stakes[&row]);
        assert_eq!((account.capital, account.held), expected);
        assert_eq!(
            (account.own, stake.stake, stake.base, stake.owed),
            (100, 60, 80, 20)
        );
        let currency = fixture.destination_currency;
        assert_eq!((account.currency, stake.currency), (currency, currency));
        assert_eq!(balance(world, late), 314 - 3);
    }
}

/// What a year has cost is held against the coins of the firm, so it is told in the same coin.
#[test]
fn the_costs_of_the_year_move_with_the_seat() {
    let mut fixture = Fixture::with_fee(1, 10_000, Fx::from_permille(10));
    let journey = fixture.departure(150);
    let world = &mut fixture.sim.context_mut().world;
    let source = fixture.source_currency as usize;
    world.get_mut::<CurrencyState>().exchange_rate[source] = Fx::from_int(2);
    let firm = journey.company as usize;
    let books = world.get_mut::<Splendour>();
    books.costs.resize(firm + 1, [0; 5]);
    let had = std::mem::replace(&mut books.costs[firm], [1, 10, 20, 0, 40]);
    assert_eq!(had, [0; 5]);
    fixture.opening(ARRIVAL);
    fixture.assert_seat(&journey, fixture.destination);
    let books = fixture.sim.world().get::<Splendour>();
    assert_eq!(books.costs[firm], [2, 20, 40, 0, 80]);
}

/// The exchange lacks coins for two weeks while the row still receives some: every coin packed in
/// the meantime is in the saved list and changes its currency with the rest.
#[test]
fn late_coins_of_a_move_that_waits_stay_on_its_list() {
    let mut fixture = Fixture::new(1, 90);
    let journey = fixture.departure(80);
    let row = Account::Merchant(journey.row);
    let destination = Account::InternationalReserve(fixture.destination_currency);
    for (week, late, packed) in [(0, 15, 95), (1, 3, 98)] {
        seed(&mut fixture.sim.context_mut().world, row, late);
        fixture.opening(ARRIVAL + week);
        fixture.assert_seat(&journey, fixture.origin);
        fixture.reload();
        let world = fixture.sim.world();
        let movement = &world.get::<ContractTable>().relocations.moves[&journey.company];
        let listed = |of: fn(&ManifestItem) -> i64| movement.manifest.iter().map(of).sum::<i64>();
        let list = (listed(|item| item.total), listed(|item| item.arrived));
        assert_eq!((fixture.wallet(&journey), list), (packed, (packed, packed)));
    }
    seed(&mut fixture.sim.context_mut().world, destination, 100);
    let currencies = fixture.currencies();
    fixture.opening(ARRIVAL + 2);
    fixture.assert_seat(&journey, fixture.destination);
    assert_eq!(fixture.wallet(&journey), 0);
    assert_eq!(balance(fixture.sim.world(), row), 18);
    assert_eq!(group_cash(&fixture, &journey), 80);
    assert_eq!(fixture.currencies(), currencies);
}

/// At four coins to one, one coin buys nothing. It stays with the exchange as a fee, in the wallet
/// or in the company's account, and holds up neither the move nor the rest of the coins.
#[test]
fn coins_that_buy_nothing_do_not_stop_the_move() {
    for (packed, waiting, arrived) in [(80, 1, 20), (1, 80, 20), (1, 0, 0), (1, 1, 0)] {
        for owner_is_row in [false, true] {
            let mut fixture = Fixture::new(1, 100);
            let journey = fixture.departure(packed);
            let world = &mut fixture.sim.context_mut().world;
            let rates = world.get_mut::<CurrencyState>();
            rates.exchange_rate[fixture.source_currency as usize] = Fx::from_ratio(1, 4);
            seed(world, Account::Group(journey.company), waiting);
            if owner_is_row {
                let moves = &mut world.get_mut::<ContractTable>().relocations.moves;
                let movement = moves.get_mut(&journey.company).unwrap();
                movement.manifest[0].cash_owner = Some(Account::Merchant(journey.row));
            }
            let (reserves, currencies) = (fixture.reserves(), fixture.currencies());

            fixture.opening(ARRIVAL);
            fixture.assert_seat(&journey, fixture.destination);
            assert_eq!(fixture.wallet(&journey), 0);
            let ends = [reserves[0] + packed + waiting, reserves[1] - arrived];
            assert_eq!(fixture.reserves(), ends);
            let row = balance(fixture.sim.world(), Account::Merchant(journey.row));
            assert_eq!(group_cash(&fixture, &journey) + row, arrived);
            assert_eq!(fixture.currencies(), currencies);

            let journal = &fixture.sim.world().journal;
            let fees = journal.records().iter();
            let fees = fees.filter(|record| record.kind == TransferKind::FxFee);
            let kept: i64 = fees.map(|record| record.amount).sum();
            let small = |coins: i64| if coins < 2 { coins } else { 0 };
            assert_eq!(kept, small(packed) + small(waiting));
            let mut flows = journal.foreign_flows().iter();
            assert!(flows.all(|flow| !flow.received.is_empty()));
            fixture.reload();
        }
    }
}
