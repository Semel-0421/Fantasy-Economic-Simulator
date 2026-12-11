//! Moves the columns the detailed job writes out of the world and back (O(1) per column), so the
//! job can hold them all mutably while it reads the rest of the world.
use super::job::JobState;
use super::AgentTable;
use crate::agents::requests::RequestBoard;
use crate::agents::{BankState, CargoTable, DevelopmentState, GroupTable, InputStore};
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{Account, Record};
use crate::world::WorldState;
use std::mem::take;

impl JobState {
    pub fn take_from(world: &mut WorldState) -> Self {
        let mut s = Self::default();
        let agents = world.get_mut::<AgentTable>();
        s.memory = take(&mut agents.memory);
        s.node = take(&mut agents.node);
        s.destination = take(&mut agents.destination);
        s.arrival_turn = take(&mut agents.arrival_turn);
        s.negative_weeks = take(&mut agents.negative_cash_weeks);
        s.cash = take(&mut agents.cash);
        s.load_cost = take(&mut agents.load_cost);
        s.hedge = take(&mut agents.hedge_floor);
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
        s.cargo_holder = take(&mut cargo.holder);
        s.cargo_good = take(&mut cargo.good);
        s.cargo_quantity = take(&mut cargo.quantity);
        s.cargo_basis = take(&mut cargo.basis);
        s.international = take(&mut world.get_mut::<BankState>().international_reserve);
        s.bank_reserve = take(&mut world.get_mut::<BankState>().reserve);
        s.board = take(world.get_mut::<RequestBoard>());
        s.input_store = take(world.get_mut::<InputStore>());
        s
    }

    pub fn restore(self, world: &mut WorldState) {
        let s = self;
        let agents = world.get_mut::<AgentTable>();
        agents.memory = s.memory;
        agents.node = s.node;
        agents.destination = s.destination;
        agents.arrival_turn = s.arrival_turn;
        agents.negative_cash_weeks = s.negative_weeks;
        agents.cash = s.cash;
        agents.load_cost = s.load_cost;
        agents.hedge_floor = s.hedge;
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
        cargo.holder = s.cargo_holder;
        cargo.good = s.cargo_good;
        cargo.quantity = s.cargo_quantity;
        cargo.basis = s.cargo_basis;
        world.get_mut::<BankState>().international_reserve = s.international;
        world.get_mut::<BankState>().reserve = s.bank_reserve;
        world.journal.append(s.journal);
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
        for (key, lot) in s.cargo_losses {
            world
                .loss_evidence
                .carrying
                .record(key, i64::from(lot.units), lot.basis);
        }
        *world.get_mut::<RequestBoard>() = s.board;
        *world.get_mut::<InputStore>() = s.input_store;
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
            _ => unreachable!("merchant job does not own this account"),
        }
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
