//! Moves the columns the detailed job writes out of the world and back (O(1) per column), so the
//! job can hold them all mutably while it reads the rest of the world.
use super::exits::own_debts::debt_ages;
use super::job::JobState;
use super::AgentTable;
use crate::agents::companies::bankrupt_companies;
use crate::agents::credit::{Liens, PaidLot};
use crate::agents::intermediation::carriage::carriages_by_row;
use crate::agents::requests::RequestBoard;
use crate::agents::sites::orders::receive;
use crate::agents::{BankState, CargoTable, DevelopmentState, GroupTable, InputStore};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::treasure::{keep, Holder};
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{Account, Record};
use crate::world::WorldState;
use std::mem::take;

/// What requests brought during the job, for all who take it after the job.
fn end_deliveries(
    world: &mut WorldState,
    shelves: Vec<(usize, i64, i64)>,
    treasure: Vec<(i32, i32, i64)>,
    sites: Vec<(i32, i32, i64)>,
) {
    for (cell, old, put) in shelves {
        world.loss_evidence.consign_bought(cell, old, put);
    }
    for (node, good, units) in treasure {
        keep(world, Holder::Households(node), good, units);
    }
    for (site, good, units) in sites {
        assert_eq!(receive(world, site, good, units), units);
    }
}

/// R-43: carriage contracts listed in a supply row's dispatch schedule.
fn supply_legs(world: &WorldState) -> std::collections::BTreeMap<i32, bool> {
    use crate::agents::intermediation::DeliveryTerm;
    let Some(contracts) = world.try_get::<crate::agents::ContractTable>() else {
        return Default::default();
    };
    contracts
        .intermediation
        .supply
        .values()
        .flat_map(|terms| {
            let supplier = terms.term != Some(DeliveryTerm::BuyerCarries);
            terms
                .dispatch_schedule
                .iter()
                .map(move |dispatch| (dispatch.shipment, supplier))
        })
        .collect()
}

/// R-46: a merchant row carrying for itself stays booked while its contract dispatches.
pub(super) fn booked_rows(world: &WorldState, turn: i32) -> std::collections::BTreeMap<usize, i32> {
    let Some(contracts) = world.try_get::<crate::agents::ContractTable>() else {
        return Default::default();
    };
    (0..contracts.count())
        .filter_map(|r| {
            let terms = &contracts.intermediation.supply[&contracts.intermediation.supply_ids[r]];
            let row = terms.linked_shipment?;
            (turn < contracts.end_turn[r] && terms.closed_turn.is_none())
                .then_some((row as usize, contracts.from_node[r]))
        })
        .collect()
}

/// Rows the aggregate pool cannot take: direct hires and rows booked by supply self-carriage.
pub(super) fn reserved_rows(world: &WorldState, turn: i32) -> std::collections::BTreeSet<i32> {
    let mut rows: std::collections::BTreeSet<i32> = booked_rows(world, turn)
        .into_keys()
        .map(|row| row as i32)
        .collect();
    if let Some(contracts) = world.try_get::<crate::agents::ContractTable>() {
        rows.extend(contracts.intermediation.employment.keys().copied());
    }
    rows
}

impl JobState {
    pub fn take_from(world: &mut WorldState) -> Self {
        let mut s = Self::default();
        if let Some(contracts) = world.try_get::<crate::agents::ContractTable>() {
            s.direct_hires = contracts
                .intermediation
                .employment
                .keys()
                .map(|&row| row as usize)
                .collect();
            s.intermediation_rows = (0..world.get::<AgentTable>().count())
                .filter_map(|row| {
                    crate::agents::intermediation::hiring::payroll_employer(world, row as i32)
                        .map(|employer| (row, employer))
                })
                .collect();
        }
        s.bankrupt = bankrupt_companies(world);
        s.supply_legs = supply_legs(world);
        s.aggregate_origin_ready = world
            .get::<crate::agents::ContractTable>()
            .aggregate_carriage
            .iter()
            .filter_map(|(&id, load)| {
                use crate::agents::intermediation::carriage::dispatch::holder_node;
                (holder_node(world, load.source_holder) == Some(load.origin)).then_some(id)
            })
            .collect();
        s.debt_age = debt_ages(world);
        let agents = world.get_mut::<AgentTable>();
        s.memory = take(&mut agents.memory);
        s.node = take(&mut agents.node);
        s.destination = take(&mut agents.destination);
        s.arrival_turn = take(&mut agents.arrival_turn);
        s.cash = take(&mut agents.cash);
        s.load_cost = take(&mut agents.load_cost);
        s.hedge = take(&mut agents.hedge_floor);
        s.hedge_bank = take(&mut agents.hedge_bank);
        let markets = world.get_mut::<MarketStore>();
        s.lots = take(&mut markets.lots);
        s.sold_owned = take(&mut markets.sold_owned);
        s.deposited_owned = take(&mut markets.deposited_owned);
        s.input_bid = take(&mut markets.input_bid);
        s.imports = take(&mut world.get_mut::<DevelopmentState>().imports);
        let households = world.get_mut::<HouseholdCash>();
        s.household_cash = take(&mut households.cash);
        s.home_grown = take(&mut households.home_grown);
        s.facility_cash = take(&mut world.get_mut::<crate::agents::FacilityTable>().cash);
        s.group_cash = take(&mut world.get_mut::<GroupTable>().cash);
        s.player_cash = take(&mut world.get_mut::<crate::agents::player::PlayerState>().coins);
        let cargo = world.get_mut::<CargoTable>();
        (s.cargo_holder, s.cargo_good, s.cargo_quantity) = cargo.take_rows();
        s.cargo_basis = take(&mut cargo.basis);
        s.exchange = Some(ExchangeBudget::take(world));
        s.international = take(&mut world.get_mut::<BankState>().international_reserve);
        s.bank_reserve = take(&mut world.get_mut::<BankState>().reserve);
        let contracts = world.get_mut::<crate::agents::ContractTable>();
        s.carriage_terms = take(&mut contracts.intermediation.carriage);
        s.carriage_assignments = take(&mut contracts.detailed_carriage);
        s.carriage_progress = take(&mut contracts.carriage_progress);
        s.row_carriages = carriages_by_row(&s.carriage_progress, &s.carriage_assignments);
        s.earned_freight_unpaid = take(&mut contracts.earned_freight_unpaid);
        s.partnership = take(&mut contracts.partnership);
        s.aggregate_carriage = take(&mut contracts.aggregate_carriage);
        s.shipments = take(&mut contracts.intermediation.shipments);
        s.agency_terms = take(&mut contracts.intermediation.agencies);
        s.agency_shelf = take(&mut contracts.agency_shelf);
        s.carriage_agencies = s
            .agency_terms
            .iter()
            .filter_map(|(&agency, terms)| terms.transport_contract.map(|id| (id, agency)))
            .collect();
        s.escrow_cash = contracts
            .intermediation
            .escrows
            .iter_mut()
            .map(|(&id, escrow)| (id, take(&mut escrow.balance)))
            .collect();
        s.board = take(world.get_mut::<RequestBoard>());
        s.input_store = take(world.get_mut::<InputStore>());
        s.liens = Liens::take(world);
        s
    }

    pub fn restore(self, world: &mut WorldState) {
        let s = self;
        let agents = world.get_mut::<AgentTable>();
        agents.memory = s.memory;
        agents.node = s.node;
        agents.destination = s.destination;
        agents.arrival_turn = s.arrival_turn;
        agents.cash = s.cash;
        agents.load_cost = s.load_cost;
        agents.hedge_floor = s.hedge;
        agents.hedge_bank = s.hedge_bank;
        let markets = world.get_mut::<MarketStore>();
        markets.lots = s.lots;
        markets.sold_owned = s.sold_owned;
        markets.deposited_owned = s.deposited_owned;
        markets.input_bid = s.input_bid;
        world.get_mut::<DevelopmentState>().imports = s.imports;
        let households = world.get_mut::<HouseholdCash>();
        households.cash = s.household_cash;
        households.home_grown = s.home_grown;
        world.get_mut::<crate::agents::FacilityTable>().cash = s.facility_cash;
        world.get_mut::<GroupTable>().cash = s.group_cash;
        world.get_mut::<crate::agents::player::PlayerState>().coins = s.player_cash;
        let cargo = world.get_mut::<CargoTable>();
        cargo.restore_rows(s.cargo_holder, s.cargo_good, s.cargo_quantity);
        cargo.basis = s.cargo_basis;
        world.get_mut::<BankState>().international_reserve = s.international;
        world.get_mut::<BankState>().reserve = s.bank_reserve;
        s.exchange
            .expect("detailed jobs return the turn exchange budget")
            .put_back(world);
        let contracts = world.get_mut::<crate::agents::ContractTable>();
        contracts.intermediation.carriage = s.carriage_terms;
        contracts.detailed_carriage = s.carriage_assignments;
        contracts.carriage_progress = s.carriage_progress;
        contracts.earned_freight_unpaid = s.earned_freight_unpaid;
        contracts.partnership = s.partnership;
        contracts.aggregate_carriage = s.aggregate_carriage;
        contracts.intermediation.shipments = s.shipments;
        contracts.intermediation.agencies = s.agency_terms;
        contracts.agency_shelf = s.agency_shelf;
        for (id, balance) in s.escrow_cash {
            contracts
                .intermediation
                .escrows
                .get_mut(&id)
                .expect("detached escrow account")
                .balance = balance;
        }
        crate::agents::intermediation::arrears::record_job_debts(world, s.job_debts);
        world.journal.append(s.journal);
        s.tolls_taken.settle(world);
        for (market, good, units) in s.household_deliveries {
            world
                .price_evidence
                .record_delivery(market, market, good, units);
        }
        let turn = world.get::<crate::clock::SimClock>().turn;
        for (source, destination, good, units) in s.freight_deliveries {
            world
                .merchant_freight
                .record(turn, source, destination, good, units);
        }
        end_deliveries(
            world,
            s.town_deliveries,
            s.treasure_deliveries,
            s.site_deliveries,
        );
        for (key, lot) in s.cargo_losses {
            // V37, V48: a stolen lot releases its company-tax cost in the week of loss.
            crate::agents::intermediation::tax_books::record_carrying_loss(
                world,
                key,
                i64::from(lot.units),
                lot.basis,
            );
        }
        *world.get_mut::<RequestBoard>() = s.board;
        *world.get_mut::<InputStore>() = s.input_store;
        s.liens.restore(world);
    }

    fn cash_slot(&mut self, account: Account) -> &mut i64 {
        match account {
            Account::Merchant(id) => &mut self.cash[id as usize],
            Account::Households(id) => &mut self.household_cash[id as usize],
            Account::Facility(id) => &mut self.facility_cash[id as usize],
            Account::Group(id) => &mut self.group_cash[id as usize],
            Account::Player(id) => &mut self.player_cash[id as usize],
            Account::BankReserve(id) => &mut self.bank_reserve[id as usize],
            Account::InternationalReserve(id) => &mut self.international[id as usize],
            Account::ContractEscrow(id) => self
                .escrow_cash
                .get_mut(&id)
                .expect("contract escrow account"),
            _ => unreachable!("merchant job does not own this account"),
        }
    }

    /// Pays the bills on a sold lot out of what its seller, a facility or a merchant, received.
    pub(super) fn settle_liens(&mut self, seller: Account, lot: PaidLot, turn: i32) {
        self.liens.note(seller, lot);
        let cash = match seller {
            Account::Merchant(id) => &mut self.cash[id as usize],
            Account::Facility(id) => &mut self.facility_cash[id as usize],
            _ => return,
        };
        self.liens.settle(
            &mut self.lots,
            lot,
            &mut self.journal,
            (seller, turn),
            (cash, &mut self.group_cash),
        );
    }

    pub(super) fn transfer(&mut self, entry: Record) -> i64 {
        if entry.payer == entry.payee || entry.amount <= 0 {
            return 0;
        }
        let mut payer = take(self.cash_slot(entry.payer));
        let paid = self.transfer_from_detached(entry, &mut payer);
        *self.cash_slot(entry.payer) = payer;
        paid
    }

    pub(super) fn transfer_from_detached(&mut self, entry: Record, payer: &mut i64) -> i64 {
        let mut journal = take(&mut self.journal);
        let paid = journal.transfer_buffered(entry, payer, self.cash_slot(entry.payee));
        self.journal = journal;
        paid
    }

    pub(super) fn transfer_to_detached(&mut self, entry: Record, payee: &mut i64) -> i64 {
        let mut journal = take(&mut self.journal);
        let paid = journal.transfer_buffered(entry, self.cash_slot(entry.payer), payee);
        self.journal = journal;
        paid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::cargo::{merchant_holder, CargoLot};
    use crate::agents::intermediation::Escrow;
    use crate::agents::merchants::system::MerchantSystem;
    use crate::agents::ContractTable;
    use crate::economy::markets::InventoryBasis;
    use crate::stats::TransferKind;
    use crate::{Simulation, SimulationBuilder};
    use fes_core::testing::flat_free_data_dir;
    use fes_data::{FileDataSource, MapDef};

    fn world() -> Simulation {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut db = fes_data::database::GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap()
    }

    #[test]
    fn detached_contract_escrow_transfers_restore_cash_and_journal_once() {
        let mut sim = world();
        let world = &mut sim.context_mut().world;
        world.get_mut::<AgentTable>().cash[0] = 20;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .escrows
            .insert(
                4,
                Escrow {
                    principal: Account::Group(0),
                    currency: 0,
                    node: 0,
                    balance: 11,
                },
            );
        world.journal.clear();
        let mut state = JobState::take_from(world);
        assert_eq!(
            world.get::<ContractTable>().intermediation.escrows[&4].balance,
            0
        );
        assert_eq!(
            state.transfer(Record {
                payer: Account::Merchant(0),
                payee: Account::ContractEscrow(4),
                amount: 7,
                kind: TransferKind::Transfer,
                turn: 0
            }),
            7
        );
        assert_eq!(
            state.transfer(Record {
                payer: Account::ContractEscrow(4),
                payee: Account::Merchant(0),
                amount: 5,
                kind: TransferKind::Transfer,
                turn: 0
            }),
            5
        );
        state.restore(world);
        assert_eq!(world.get::<AgentTable>().cash[0], 18);
        assert_eq!(
            world.get::<ContractTable>().intermediation.escrows[&4].balance,
            13
        );
        assert_eq!(world.journal.records().len(), 2);
    }

    #[test]
    fn detailed_job_preserves_client_title_on_a_mixed_load() {
        let mut sim = world();
        let ctx = sim.context_mut();
        let markets = ctx.world.get::<MarketStore>();
        let node = (0..markets.market_count())
            .find(|&node| markets.market_cell_count[node] > 0)
            .unwrap() as i32;
        let cell = markets.market_cell_start[node as usize] as usize;
        let good = markets.cell_good[cell];
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.node[0] = node;
        agents.home[0] = node;
        agents.destination[0] = -1;
        agents.cash[0] = 1_000_000;
        let holder = merchant_holder(0);
        let cargo = ctx.world.get_mut::<CargoTable>();
        cargo.clear(holder);
        cargo.add_with_basis(holder, good, 2, None);
        cargo.add_titled_lot(
            holder,
            good,
            Account::Group(0),
            Some(9),
            CargoLot::in_currency(
                4,
                Some(InventoryBasis {
                    book: 41,
                    group: None,
                    tax: None,
                }),
                Some(0),
            ),
        );
        let titles = cargo.titles();
        ctx.world.journal.clear();
        MerchantSystem::default().run_detailed(ctx);
        let cargo = ctx.world.get::<CargoTable>();
        assert_eq!(cargo.quantity_of(holder, good), 6);
        assert_eq!(cargo.titles(), titles);
        assert!(!ctx
            .world
            .journal
            .goods()
            .iter()
            .any(|sale| sale.seller == Account::Merchant(0)));
    }
}
