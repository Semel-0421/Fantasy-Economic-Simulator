//! How many entries the lists of the world hold, how many of them still act, and how far their
//! capacity is above their length. Read between turns by `Simulation::probe_census`.
use crate::agents::credit::{BillRoom, BillTable, BondTable};
use crate::agents::groups::{KIND_CLOSED_COMPANY, KIND_COMPANY_ESTATE, KIND_MERCHANT_ESTATE};
use crate::agents::intermediation::SettlementStatus;
use crate::agents::merchants::exits::ExitRecord;
use crate::agents::orders::OrderTable;
use crate::agents::private_banks::deposits::CustodyTable;
use crate::agents::private_banks::fund::{FundUnits, FundVentureShares};
use crate::agents::private_banks::shares::BankShareTable;
use crate::agents::receipts::ReceiptBook;
use crate::agents::{
    AgentTable, AuctionTable, BankState, CargoTable, ContractTable, FacilityTable, GroupTable,
    LoanTable, NpcLoanTable,
};
use crate::economy::MarketStore;
use crate::world::{Component, RouteTable, TileRoads, WorldState};
use crate::SimContext;
use fes_data::tiles::RoadGrade;
use std::collections::BTreeMap;

/// One list or map. `open` counts the entries that still act or can be acted on.
#[derive(Clone, Copy, Debug)]
pub struct Entries {
    pub name: &'static str,
    pub entries: usize,
    pub open: Option<usize>,
    /// Entries there is room for, and the bytes of one; only for what lies in one buffer.
    pub capacity: Option<(usize, usize)>,
}

/// A merchant row that waits dormant or bankrupt.
fn has_left(exit: &ExitRecord) -> bool {
    exit.dormant_since.is_some() || exit.bankrupt_week.is_some()
}

#[derive(Default)]
pub(crate) struct Census(Vec<Entries>);

impl Census {
    pub(crate) fn of(ctx: &SimContext) -> Vec<Entries> {
        let mut census = Self::default();
        census.living(ctx);
        census.table(&ctx.world, |census, contracts: &ContractTable| {
            census.carriages(contracts);
            census.agreements(contracts);
            census.companies(contracts);
        });
        census.banks(&ctx.world);
        crate::stats::census(&ctx.world, &mut census);
        census.0
    }

    pub(crate) fn count(&mut self, name: &'static str, entries: usize) {
        self.add(name, entries, None, None);
    }

    pub(crate) fn split(&mut self, name: &'static str, entries: usize, open: usize) {
        self.add(name, entries, Some(open), None);
    }

    pub(crate) fn list<T>(&mut self, name: &'static str, list: &Vec<T>) {
        self.room::<T>(name, list.len(), list.capacity());
    }

    pub(crate) fn room<T>(&mut self, name: &'static str, entries: usize, capacity: usize) {
        self.add(name, entries, None, Some((capacity, size_of::<T>())));
    }

    fn add(
        &mut self,
        name: &'static str,
        entries: usize,
        open: Option<usize>,
        capacity: Option<(usize, usize)>,
    ) {
        self.0.push(Entries {
            name,
            entries,
            open,
            capacity,
        });
    }

    fn rows<T>(&mut self, name: &'static str, rows: &[T], open: impl Fn(&T) -> bool) {
        self.split(
            name,
            rows.len(),
            rows.iter().filter(|row| open(row)).count(),
        );
    }

    fn map<K, V>(
        &mut self,
        name: &'static str,
        map: &BTreeMap<K, V>,
        open: impl Fn(&K, &V) -> bool,
    ) {
        let living = map.iter().filter(|(key, value)| open(key, value)).count();
        self.split(name, map.len(), living);
    }

    fn table<C: Component>(&mut self, world: &WorldState, read: impl FnOnce(&mut Self, &C)) {
        if let Some(component) = world.try_get::<C>() {
            read(self, component);
        }
    }

    fn living(&mut self, ctx: &SimContext) {
        let world = &ctx.world;
        self.table(world, |census, groups: &GroupTable| {
            let ended = [
                KIND_COMPANY_ESTATE,
                KIND_CLOSED_COMPANY,
                KIND_MERCHANT_ESTATE,
            ];
            census.rows("living.groups", &groups.kind, |kind| !ended.contains(kind));
        });
        self.table(world, |census, facilities: &FacilityTable| {
            census.rows("living.facilities", &facilities.level, |&level| level > 0);
        });
        self.table(world, |census, merchants: &AgentTable| {
            let contracts = world.try_get::<ContractTable>();
            let away = contracts.map_or(0, |table| {
                let exits = table.exits.rows.values();
                exits.filter(|exit| has_left(exit)).count()
            });
            let rows = merchants.count();
            census.split("living.merchants", rows, rows - away);
        });
        self.table(world, |census, markets: &MarketStore| {
            let holding = markets.titled_lots().filter(|(_, lot)| lot.units > 0);
            let holding = holding.count();
            census.split("living.shelf_lots", markets.titled_lots().count(), holding);
            markets.census(census);
        });
        self.table(world, |census, cargo: &CargoTable| {
            let holding = cargo.basis_lots().filter(|(_, _, lot)| lot.units > 0);
            let holding = holding.count();
            census.split("living.cargo_lots", cargo.basis_lots().count(), holding);
            cargo.census(census);
        });
        if let Some(routes) = ctx.services.try_get::<RouteTable>() {
            self.count("living.routes", routes.count());
            let trails = (0..routes.count()).filter(|&route| routes.is_trail(route));
            self.count("living.trails", trails.count());
        }
        self.table(world, |census, roads: &TileRoads| {
            let built = |tile: &usize| roads.grade(*tile) != RoadGrade::None;
            let tiles = 0..roads.now().len();
            census.count("living.road_tiles", tiles.filter(built).count());
        });
        self.table(world, |census, orders: &OrderTable| {
            census.count("living.orders", orders.count());
        });
        self.table(world, |census, receipts: &ReceiptBook| {
            receipts.census(census)
        });
    }

    fn carriages(&mut self, table: &ContractTable) {
        let state = &table.intermediation;
        let open = |id: &i32| {
            let terms = state.carriage.get(id);
            terms.is_some_and(|terms| terms.status != SettlementStatus::Closed)
        };
        self.map("contracts.carriage", &state.carriage, |id, _| open(id));
        self.map(
            "contracts.detailed_carriage",
            &table.detailed_carriage,
            |id, _| open(id),
        );
        self.map(
            "contracts.carriage_progress",
            &table.carriage_progress,
            |id, _| open(id),
        );
        self.map(
            "contracts.aggregate_carriage",
            &table.aggregate_carriage,
            |id, _| open(id),
        );
        self.map("contracts.shipments", &state.shipments, |_, load| {
            load.units > 0
        });
        self.map("contracts.escrows", &state.escrows, |_, escrow| {
            escrow.balance != 0
        });
        self.map(
            "contracts.earned_freight_unpaid",
            &table.earned_freight_unpaid,
            |_, &due| due > 0,
        );
        self.map(
            "contracts.custody_returns",
            &table.custody.returns,
            |_, back| {
                back.original_held > back.original_returned
                    || back.replacement_held > back.replacement_returned
            },
        );
        let progress = table.carriage_progress.values();
        let tolls: Vec<_> = progress.flat_map(|p| &p.toll_arrears).collect();
        self.rows("contracts.tolls", &tolls, |toll| toll.debt.outstanding > 0);
        self.rows("contracts.claims", &table.custody.claims, |claim| {
            claim.remaining() > 0
        });
        let settlements = state.carriage.values().map(|terms| terms.settlements.len());
        self.count("contracts.carriage_settlements", settlements.sum());
    }

    fn agreements(&mut self, table: &ContractTable) {
        let state = &table.intermediation;
        self.count("contracts.supply_rows", table.count());
        self.map("contracts.supply_terms", &state.supply, |id, terms| {
            terms.closed_turn.is_none() && state.supply_ids.contains(id)
        });
        let supply = || state.supply.values();
        self.count(
            "contracts.supply_title_events",
            supply().map(|t| t.title_events.len()).sum(),
        );
        self.count(
            "contracts.supply_settlements",
            supply().map(|t| t.settlements.len()).sum(),
        );
        let legs = supply().map(|terms| terms.dispatch_schedule.len());
        self.count("contracts.supply_dispatches", legs.sum());
        let open = |id: &i32| {
            let terms = state.agencies.get(id);
            terms.is_some_and(|terms| terms.closed_turn.is_none())
        };
        self.map("contracts.agencies", &state.agencies, |id, _| open(id));
        self.map("contracts.agency_shelf", &table.agency_shelf, |id, _| {
            open(id)
        });
        let sales = state.agencies.values().map(|terms| terms.sales.len());
        self.count("contracts.agency_sales", sales.sum());
        self.rows("contracts.debts", &state.debts, |debt| debt.outstanding > 0);
        self.list("contracts.debts_buffer", &state.debts);
        self.map(
            "contracts.spin_off_claims",
            &state.spin_off_claims,
            |_, claim| !claim.closed,
        );
        self.count(
            "contracts.liquidation_write_offs",
            state.liquidation_write_offs.len(),
        );
        table.company_tax.census(self);
        table.relocations.census(self);
    }

    fn companies(&mut self, table: &ContractTable) {
        let state = &table.intermediation;
        self.count("contracts.group_metadata", state.groups.len());
        self.count("contracts.employment", state.employment.len());
        self.count("contracts.membership_rows", state.membership.len());
        let changes = state.membership.values().map(Vec::len);
        self.count("contracts.membership_changes", changes.sum());
        self.count("contracts.row_trip_weeks", state.row_trip_weeks.len());
        let compared = state.jurisdiction_compared_trip_weeks.len();
        self.count("contracts.jurisdiction_trip_weeks", compared);
        self.count(
            "contracts.opening_utilisation",
            state.opening_utilisation.len(),
        );
        self.count("contracts.loads", state.loads.len());
        self.count(
            "contracts.annual_openings",
            state.annual_merchant_openings.len(),
        );
        self.count("contracts.regime_boundaries", state.regime_boundaries.len());
        self.count(
            "contracts.pending_company_exits",
            state.pending_company_exits.len(),
        );
        self.count("contracts.company_estates", state.company_estates.len());
        self.map("contracts.dismissals", &table.dismissals, |_, dismissal| {
            dismissal.pending
        });
        self.count("contracts.stake_forms", table.partnership.forms.len());
        self.count("contracts.stakes", table.partnership.stakes.len());
        self.count(
            "contracts.working_accounts",
            table.partnership.accounts.len(),
        );
        self.count(
            "contracts.capital_debts",
            table.partnership.capital_debts.len(),
        );
        self.count("contracts.exit_rows", table.exits.rows.len());
        self.map(
            "contracts.merchant_estates",
            &table.exits.estates,
            |_, estate| estate.exists(),
        );
        let estates = table.exits.estates.values();
        let batches = estates.flat_map(|estate| &estate.batches);
        self.count(
            "contracts.estate_claims",
            batches.map(|batch| batch.claims.len()).sum(),
        );
    }

    fn banks(&mut self, world: &WorldState) {
        self.table(world, |census, bank: &BankState| {
            census.rows("banks.group_custody", &bank.group_custody, |&coins| {
                coins != 0
            });
            census.rows("banks.seized_ships", &bank.seized_ships, |ship| {
                ship.attached
            });
        });
        self.table(world, |census, accounts: &CustodyTable| {
            census.rows("banks.accounts", &accounts.amount, |&coins| coins != 0);
        });
        self.table(world, |census, units: &FundUnits| {
            census.rows("banks.fund_units", &units.units, |&units| units != 0);
        });
        self.table(world, |census, held: &FundVentureShares| {
            census.rows("banks.fund_venture_shares", &held.shares, |&shares| {
                shares != 0
            });
        });
        self.table(world, |census, shares: &BankShareTable| {
            census.count("banks.bank_shares", shares.count());
        });
        self.table(world, |census, loans: &NpcLoanTable| {
            census.rows("banks.npc_loans", &loans.balance, |&balance| balance > 0);
        });
        self.table(world, |census, loans: &LoanTable| {
            census.rows("banks.player_loans", &loans.balance, |&balance| balance > 0);
        });
        self.table(world, |census, bills: &BillTable| {
            census.rows("banks.bills", &bills.face, |&face| face > 0);
        });
        self.table(world, |census, bonds: &BondTable| {
            census.rows("banks.bonds", &bonds.face, |&face| face > 0);
        });
        self.table(world, |census, room: &BillRoom| {
            census.count("banks.secured_bills", room.secured.len());
        });
        self.table(world, |census, auctions: &AuctionTable| {
            census.count("banks.auctions", auctions.count());
        });
    }
}
