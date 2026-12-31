//! C# `DetailedMerchantJob` (`MerchantJob.cs`): every merchant group of a detailed node, every
//! group based at one and every group on a trip, in row order (SYS-MERCHANTS, DEC-003). The Burst
//! job runs here as a plain loop. Tolls and bankruptcies wait in the scratch for the step after the
//! job; cargo rows emptied here keep a zero quantity until the job ends.
use super::steps::RowSteps;
use super::traits::MerchantTraitTable;
use super::NodeMemory;
use crate::agents::buildings::BuildingState;
use crate::agents::cargo::{CargoBasis, CargoLot};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::local_rule::toll::TollsTaken;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::regional_guilds::names::law::NameLaw;
use crate::agents::requests::{Request, RequestBoard};
use crate::agents::trip_insurance::GuildOffers;
use crate::agents::InputStore;
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::{adjust_acquisition_tax_basis, inventory_sale_cost};
use crate::economy::treasure::Treasure;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{Levy, RoadDistances, RouteTable};
use fes_core::Fx;
use fes_core::{DetRandom, SimDetail};

/// Index of `TripStats[8]`, the coins from sales, which `MustAct` compares before and after `Act`.
pub const SOLD: usize = 8;
/// Number of `TripStats` counters.
pub const TRIP_STATS: usize = 21;

#[inline]
pub(super) fn u(i: i32) -> usize {
    i as usize
}

/// The job's scalar rules (C# job fields set in `SetRules` and `SetTraits`).
#[derive(Clone, Debug, Default)]
pub struct JobRules {
    pub seed: u64,
    pub turn: i32,
    pub encounter_stream: u32,
    /// A scenario switched the random encounters off (never in free mode).
    pub encounters_off: bool,
    pub license_stream: u32,
    pub licensed_permille: i32,
    pub international_stream: u32,
    pub international_permille: i32,
    pub intercontinental_stream: u32,
    pub intercontinental_permille: i32,
    pub base_good_count: i32,
    pub category_count: i32,
    pub bankrupt_weeks: i32,
    pub reserve_upkeep_weeks: i32,
    pub warehouse_capacity: crate::agents::cargo::CargoCapacity,
    pub merchant_holder_base: i32,
    pub cash_loss_raw: i64,
    pub cargo_loss_raw: i64,
    pub danger_value_scale: i64,
    pub rumors: bool,
    pub weigh_sales: bool,
    pub judge_hops: i32,
    pub bids: bool,
    pub bids_while_loaded: bool,
    pub return_home: bool,
    pub cross_level: i32,
    pub continent_count: i32,
    pub exchange_fee_raw: i64,
    pub judge_coin_units: i32,
    pub guard_base_cost: i64,
    pub member_premium_raw: i64,
    pub count_trip_costs: bool,
    pub must_act: bool,
    pub hedge_floor_raw: i64,
    pub hedge_fee_raw: i64,
    pub hedge_fall_raw: i64,
    /// `merchants.hedge_swing_factor` and `merchants.hedge_chance_max_permille`.
    pub hedge_swing_factor: i64,
    pub hedge_chance_max_permille: i64,
    pub guard_cost_share_raw: i64,
    pub guard_reduction_raw: i64,
    pub insurance_premium_raw: i64,
    pub insurance_refund_raw: i64,
    /// `request.bond_permille` and `request.reach_turns`.
    pub bond_permille: i32,
    pub request_reach: i32,
}

/// One in this many stepped rows is timed in parts (the others only counted).
const STEP_SAMPLE_EVERY: u64 = 32;

/// Read-only node, route and market columns (C# `SetPlaces`).
pub struct JobPlaces<'a> {
    pub(crate) probe: &'a crate::probe::Probe,
    pub detail: &'a [u8],
    pub household_core: Option<&'a [i32]>,
    pub continent: &'a [i32],
    pub parent: &'a [i32],
    pub level: &'a [u8],
    pub core_strength: &'a [i32],
    pub category_specialty: &'a [u8],
    pub tariff: &'a [i64],
    pub surcharge: &'a [i64],
    pub license_row: &'a [i32],
    pub licensed: &'a [u8],
    pub dealer: &'a [i32],
    pub node_float: &'a [i32],
    /// `Discontent::swing`, by nation and base good.
    pub swing: &'a [i64],
    pub banks: &'a PrivateBanks,
    pub continent_index: &'a [i64],
    pub node_port: &'a [u8],
    pub route_toward: &'a [i32],
    /// The merchant guild of a node's region, and what each guild asks this week.
    pub node_insurer: &'a [i32],
    pub guild_offers: &'a GuildOffers,
    pub coin_rate: &'a [i64],
    pub out_start: &'a [i32],
    pub out_count: &'a [i32],
    pub route_index: &'a [i32],
    pub route_to: &'a [i32],
    pub route_turns: &'a [i32],
    pub route_base_fee: &'a [i32],
    pub route_cost_raw: &'a [i64],
    pub route_danger_raw: &'a [i64],
    pub route_expected_loss: &'a [i64],
    pub cell_start: &'a [i32],
    pub cell_count: &'a [i32],
    pub cell_good: &'a [i32],
    pub good_usual_price: &'a [i32],
    pub treasure: &'a Treasure,
    pub good_weight: &'a [i32],
    pub good_size: &'a [i32],
    pub good_category: &'a [i32],
    pub price: &'a [i32],
    pub roads: &'a RoadDistances,
    pub routes: &'a RouteTable,
}

/// The capacity and upkeep of a group based at a level (C# `MerchantLevelLimits`).
#[derive(Clone, Copy, Debug, Default)]
pub struct LevelLimits {
    pub max_weight: i64,
    pub max_size: i64,
    pub upkeep: i64,
}

/// The guild a facility belongs to.
pub(super) type GuildOf<'a> = &'a dyn Fn(i32) -> Option<i32>;

/// The luxury tax in coins an order pays for goods, and who gets it (`Request::luxury_tax`).
pub(super) type OrderTax<'a> = &'a dyn Fn(&Request, i64) -> (i64, Account);

/// Read-only group columns and per-trait and per-vehicle tables (C# `SetTraits`, `SetGroups`).
pub struct JobGroups<'a> {
    pub home: &'a [i32],
    pub companies: &'a [i32],
    pub group_kinds: &'a [u8],
    pub facility_companies: &'a [i32],
    pub in_company_tax: &'a dyn Fn(Account, i32) -> bool,
    pub guild_of: GuildOf<'a>,
    pub order_tax: OrderTax<'a>,
    pub names: &'a NameLaw,
    /// Each group's node, whose currency its cash is held in.
    pub group_nodes: &'a [i32],
    pub facility_nodes: &'a [i32],
    pub buildings: &'a BuildingState,
    pub facility_levels: &'a [i32],
    pub association: &'a [i32],
    pub mode: &'a [u8],
    pub scale: &'a [u8],
    pub trait_id: &'a [u8],
    pub vehicle: &'a [u8],
    pub traits: &'a MerchantTraitTable,
    pub levels: &'a [LevelLimits],
    pub vehicle_capacity: &'a [i64],
    pub vehicle_cost: &'a [i64],
    pub vehicle_unit: &'a [i64],
    pub vehicle_danger: &'a [i64],
    pub vehicle_premium: &'a [i64],
}

pub(super) fn may_buy_for_own_trade(company: i32, group_kinds: &[u8]) -> bool {
    group_kinds.get(u(company)) != Some(&crate::agents::groups::KIND_CARRIER)
}

/// The columns the job writes, moved out of the world for the job and back after it.
#[derive(Default)]
pub struct JobState {
    /// Rows under the intermediation payroll, with their employer group.
    pub(crate) intermediation_rows: std::collections::BTreeMap<usize, i32>,
    pub(crate) direct_hires: std::collections::BTreeSet<usize>,
    /// Employers that pay nothing more.
    pub(crate) bankrupt: std::collections::BTreeSet<i32>,
    pub memory: Vec<NodeMemory>,
    pub node: Vec<i32>,
    pub destination: Vec<i32>,
    pub arrival_turn: Vec<i32>,
    pub debt_age: Vec<i32>,
    pub cash: Vec<i64>,
    pub load_cost: Vec<i64>,
    pub hedge: Vec<i64>,
    pub hedge_bank: Vec<i32>,
    pub deposited_owned: Vec<i32>,
    pub lots: crate::economy::markets::LotBook,
    pub sold_owned: Vec<i32>,
    pub facility_cash: Vec<i64>,
    pub input_bid: Vec<i32>,

    pub imports: Vec<i64>,
    pub household_cash: Vec<i64>,
    pub home_grown: Vec<i32>,
    pub group_cash: Vec<i64>,
    pub(crate) liens: crate::agents::credit::Liens,
    pub player_cash: Vec<i64>,
    pub cargo_holder: Vec<i32>,
    pub cargo_good: Vec<i32>,
    pub cargo_quantity: Vec<i32>,
    pub(crate) cargo_basis: CargoBasis,
    pub international: Vec<i64>,
    pub bank_reserve: Vec<i64>,
    pub(crate) escrow_cash: std::collections::BTreeMap<i32, i64>,
    pub(crate) carriage_terms:
        std::collections::BTreeMap<i32, crate::agents::intermediation::CarriageTerms>,
    pub(crate) carriage_assignments:
        std::collections::BTreeMap<i32, crate::agents::intermediation::CarriageAssignment>,
    /// The keys of `carriage_progress` by carrying row; the job changes neither.
    pub(crate) row_carriages: std::collections::BTreeMap<i32, Vec<i32>>,
    pub(crate) carriage_progress:
        std::collections::BTreeMap<i32, crate::agents::intermediation::CarriageProgress>,
    pub(crate) earned_freight_unpaid: std::collections::BTreeMap<i32, i64>,
    pub(crate) partnership: crate::agents::intermediation::partnership::PartnershipBook,
    pub(crate) aggregate_carriage:
        std::collections::BTreeMap<i32, crate::agents::intermediation::AggregateCarriage>,
    pub(crate) aggregate_origin_ready: std::collections::BTreeSet<i32>,
    pub(crate) shipments: std::collections::BTreeMap<i32, crate::agents::intermediation::Shipment>,
    /// The turn's shared conversion budget, lent to the job while it holds the reserves.
    pub(crate) exchange: Option<crate::economy::settlement::exchange::ExchangeBudget>,
    /// Unpaid tolls and employer operating costs, moved to the debt ledger on restore.
    pub(crate) job_debts: Vec<crate::agents::intermediation::Debt>,
    pub(crate) teller: super::coins_at_bank::Teller,
    pub journal: crate::stats::Journal,
    pub tolls_taken: TollsTaken,
    pub household_deliveries: Vec<(i32, i32, i64)>,
    /// What households bought of the rows: good and lot.
    pub(super) home_goods: Vec<(Account, i32, CargoLot)>,
    pub(super) freight_deliveries: Vec<(i32, i32, i32, i64)>,
    /// Cell, the household's units there before, and the units a town request brought.
    pub(super) town_deliveries: Vec<(usize, i64, i64)>,
    /// Town, good and units of the treasure a request brought.
    pub(super) treasure_deliveries: Vec<(i32, i32, i64)>,
    /// Site, good and units.
    pub(super) site_deliveries: Vec<(i32, i32, i64)>,
    pub(super) cargo_losses: Vec<(crate::stats::losses::CarryingLossKey, CargoLot)>,
    pub(crate) agency_terms:
        std::collections::BTreeMap<i32, crate::agents::intermediation::AgencyTerms>,
    pub(crate) agency_shelf:
        std::collections::BTreeMap<i32, crate::agents::intermediation::AgencyShelf>,
    pub(super) carriage_agencies: std::collections::BTreeMap<i32, i32>,
    /// Carriage contracts that are supply legs (R-43), with whether the supplier carries.
    pub(crate) supply_legs: std::collections::BTreeMap<i32, bool>,
    pub(crate) supply_intake: crate::agents::contract_system::SupplyIntake,
    /// Supplier-carried supply arrivals for the settlement hook after the pass (R-45).
    pub(crate) supply_arrivals: Vec<crate::agents::contract_system::SupplyArrival>,
    /// Rows booked to own supply carriage (R-46/R-53), with the lane's source node.
    pub(crate) booked_rows: std::collections::BTreeMap<usize, i32>,
    /// Detailed company returns keep their last-pass date in the linked carriage progress.
    pub(super) company_returns: std::collections::BTreeMap<usize, i32>,
    /// The request board and the facilities' input stores: groups reserve lots and deliver.
    pub board: RequestBoard,
    pub input_store: InputStore,
}

/// The job's scratch and its outputs for the step after it; kept by the system between turns.
#[derive(Default)]
pub struct Scratch {
    pub first_row: Vec<i32>,
    pub next_row: Vec<i32>,
    pub rows: Vec<i32>,
    #[cfg(feature = "testing")]
    pub collected_at: Option<i32>,
    pub board: Vec<NodeMemory>,
    pub stocked_start: Vec<i32>,
    pub stocked_count: Vec<i32>,
    pub stocked_cells: Vec<i32>,
    pub bid_best: Vec<i64>,
    pub bid_linked: Vec<bool>,
    pub bid_bound: Vec<i64>,
    pub bid_top_price: i64,
    pub cell_bits: Vec<u64>,
    pub cells_before: Vec<i32>,
    /// Words of `cell_bits` per market, set by `index_cells`; 0 until then.
    pub cell_words: usize,
    pub household_need: Vec<i64>,
    pub resale_room: std::collections::BTreeMap<usize, i32>,
    pub(crate) wholesale_bids: super::cell_bids::CellBids,
    /// Where facilities lack inputs this week, what a consigned unit is still worth (`consign`).
    pub(crate) consign: super::consign::ConsignRooms,
    /// Per node, the dearest `consign` unit value of its cells, set by `prepare_bid_bounds`.
    pub consign_top: Vec<i64>,
    /// What nodes pay for the good a trip search is weighing (see `job_beyond`).
    pub(crate) node_values: super::job_beyond::NodeValues,
    /// The route slots a trip search may take from its node (reused buffer).
    pub(crate) search_slots: Vec<usize>,
    /// What each stocked cell of a trip search's node has for the group (reused buffer).
    pub(crate) search_stock: Vec<i64>,
    /// Per nation: what its postal and its trade bank may still pay out on price cover this week.
    pub hedge_room: Vec<[i64; 2]>,
    pub trip_stats: [i64; TRIP_STATS],
    pub insolvent: Vec<i32>,
    pub resting_rows: Vec<usize>,
}

/// One run of the detailed merchant job.
pub struct DetailedJob<'a> {
    pub r: &'a JobRules,
    pub p: &'a JobPlaces<'a>,
    pub g: &'a JobGroups<'a>,
    pub s: &'a mut JobState,
    pub x: &'a mut Scratch,
}

impl DetailedJob<'_> {
    pub(super) fn transport_kind(
        &self,
        row: usize,
        ordinary: crate::stats::TransferKind,
        company: crate::stats::TransferKind,
    ) -> crate::stats::TransferKind {
        if self.s.intermediation_rows.contains_key(&row) {
            company
        } else {
            ordinary
        }
    }

    /// C# `Execute`.
    pub fn execute(&mut self) {
        let probe = self.p.probe;
        probe.time("merchants/execute/reset_scratch", || self.reset_scratch());
        let facility_rows = probe.time("merchants/execute/facility_shipments", || {
            self.step_facility_shipments()
        });
        let aggregate_rows = probe.time("merchants/execute/aggregate_carriage", || {
            self.step_aggregate_carriage()
        });
        probe.time("merchants/execute/reset_stop_values", || {
            self.x.node_values.reset_stops(self.p.price.len());
        });
        let mark = probe.timer();
        // Both sets ascend, as the rows do: walk them beside the rows instead of searching them.
        let mut facility = facility_rows.iter().copied().peekable();
        let mut aggregate = aggregate_rows.iter().copied().peekable();
        for a in 0..self.s.node.len() {
            let is_facility = facility.next_if_eq(&a).is_some();
            let is_aggregate = aggregate.next_if_eq(&a).is_some();
            #[cfg(feature = "testing")]
            assert_eq!(
                (is_facility, is_aggregate),
                (facility_rows.contains(&a), aggregate_rows.contains(&a)),
                "row sets at row {a}"
            );
            if is_facility {
                continue;
            }
            if self.x.insolvent.binary_search(&(a as i32)).is_ok() {
                self.finish_insolvent_trip(a);
            } else if !is_aggregate && self.is_stepped(a) {
                self.step(a);
            }
        }
        probe.stop("merchants/execute/rows", mark);
        probe.time("merchants/execute/remove_empty_rows", || {
            self.remove_empty_rows()
        });
    }

    fn finish_insolvent_trip(&mut self, row: usize) {
        if let Some(scheduled) = self.arrive(row) {
            self.hold_arrival(row, scheduled);
        }
    }

    pub(super) fn reset_scratch(&mut self) {
        let probe = self.p.probe;
        self.x.stocked_start.fill(-1);
        probe.time("merchants/execute/reset_scratch/index_cells", || {
            self.index_cells()
        });
        self.x.stocked_cells.clear();
        if self.r.bids || self.r.bids_while_loaded {
            probe.time("merchants/execute/reset_scratch/bid_bounds", || {
                self.prepare_bid_bounds()
            });
        }
        let mark = probe.timer();
        self.x.first_row.fill(-1);
        self.x.next_row.clear();
        let groups = self.x.first_row.len() as i32;
        for r in 0..self.s.cargo_holder.len() {
            let a = self.s.cargo_holder[r].wrapping_sub(self.r.merchant_holder_base);
            let merchant = a >= 0 && a < groups;
            self.x
                .next_row
                .push(if merchant { self.x.first_row[u(a)] } else { -1 });
            if merchant {
                self.x.first_row[u(a)] = r as i32;
            }
        }
        if self.r.rumors {
            self.x.board.fill(NodeMemory::EMPTY);
        }
        probe.stop("merchants/execute/reset_scratch/cargo_chains", mark);
    }

    pub(super) fn is_detailed(&self, row: usize) -> bool {
        let detailed = SimDetail::Detailed as u8;
        self.p.detail[u(self.s.node[row])] == detailed
            || self.p.detail[u(self.g.home[row])] == detailed
    }

    fn step(&mut self, a: usize) {
        let sampled = self
            .p
            .probe
            .sampled(Counter::MerchantStep, STEP_SAMPLE_EVERY);
        let total = sampled.timer();
        let contracted = self.has_executable_carriage(a);
        if contracted && self.s.node[a] != self.s.destination[a] {
            self.count_carriage_travel_delay(a);
        }
        let mark = sampled.timer();
        let blocked_at = self.arrive(a);
        sampled.stop("merchants/execute/rows/step_sampled/arrive", mark);
        let booked = self.s.booked_rows.get(&a).copied();
        let mark = sampled.timer();
        if contracted {
            self.step_carriage(a, blocked_at.is_none());
            if let Some(source) = booked.filter(|_| !self.has_executable_carriage(a)) {
                self.step_booked(a, source, blocked_at.is_none());
            } else if self.s.destination[a] >= 0 {
                self.pay_carriage_upkeep(a);
            }
            sampled.stop("merchants/execute/rows/step_sampled/carriage", mark);
        } else if let Some(source) = booked {
            self.step_booked(a, source, blocked_at.is_none());
            sampled.stop("merchants/execute/rows/step_sampled/booked", mark);
        } else if self.x.resting_rows.binary_search(&a).is_err() {
            let detailed = self.is_detailed(a);
            let act_here = detailed
                || self.s.board.lot_of(a as i32).is_some()
                || !self.s.intermediation_rows.contains_key(&a);
            if act_here
                && !self.s.direct_hires.contains(&a)
                && blocked_at.is_none()
                && self.s.destination[a] < 0
                && !self.has_client_cargo(a)
            {
                self.act(a, &sampled);
            }
            sampled.stop("merchants/execute/rows/step_sampled/act", mark);
            let mark = sampled.timer();
            if detailed || self.s.destination[a] >= 0 || act_here && blocked_at.is_none() {
                self.pay_upkeep(a);
            }
            sampled.stop("merchants/execute/rows/step_sampled/upkeep", mark);
        }
        if let Some(scheduled) = blocked_at {
            self.hold_arrival(a, scheduled);
        }
        sampled.stop("merchants/execute/rows/step_sampled/total", total);
    }

    fn act(&mut self, a: usize, sampled: &crate::probe::Sampled) {
        if self.r.rumors {
            self.listen(a);
        }
        let sold_before = self.x.trip_stats[SOLD];
        let node = self.s.node[a];
        let mark = sampled.timer();
        let served = self.serve_lot(a, node);
        sampled.stop("merchants/execute/rows/step_sampled/act/serve_lot", mark);
        if served {
            return;
        }
        let mark = sampled.timer();
        let carry_on = self.sell_or_carry(a, node);
        sampled.stop(
            "merchants/execute/rows/step_sampled/act/sell_or_carry",
            mark,
        );
        let mark = sampled.timer();
        if carry_on >= 0 {
            self.depart(a, node, carry_on);
            sampled.stop("merchants/execute/rows/step_sampled/act/depart", mark);
        } else {
            self.try_start_trip(a, sampled);
            sampled.stop(
                "merchants/execute/rows/step_sampled/act/try_start_trip",
                mark,
            );
        }
        if self.r.must_act && self.s.destination[a] < 0 && self.x.trip_stats[SOLD] == sold_before {
            self.set_off(a, self.s.node[a]);
        }
    }

    /// Rows emptied during the job, removed backwards with swap-back (row order is state).
    fn remove_empty_rows(&mut self) {
        for r in (0..self.s.cargo_quantity.len()).rev() {
            if self.s.cargo_quantity[r] != 0 {
                continue;
            }
            self.s.cargo_holder.swap_remove(r);
            self.s.cargo_good.swap_remove(r);
            self.s.cargo_quantity.swap_remove(r);
        }
    }

    /// What the group knows of its node, and what others here know, passes around.
    fn listen(&mut self, a: usize) {
        let node = self.s.node[a];
        let mut memory = self.s.memory[a];
        memory.learn(node);
        let mut board = self.x.board[u(node)];
        for i in 0..NodeMemory::SLOTS {
            memory.learn(board.slots[i]);
        }
        for i in 0..NodeMemory::SLOTS {
            board.learn(memory.slots[i]);
        }
        self.s.memory[a] = memory;
        self.x.board[u(node)] = board;
    }

    /// The group's cargo rows with goods in them, sorted by good (insertion sort, as C#).
    pub(super) fn collect_rows(&mut self, a: usize) {
        self.x.rows.clear();
        #[cfg(feature = "testing")]
        {
            self.x.collected_at = Some(self.r.turn);
        }
        let mut r = self.x.first_row[a];
        while r >= 0 {
            if self.s.cargo_quantity[u(r)] > 0 {
                self.insert_row(r);
            }
            r = self.x.next_row[u(r)];
        }
    }

    /// Inserts a row into the collected rows, keeping them sorted by good.
    fn insert_row(&mut self, r: i32) {
        let good = self.s.cargo_good[u(r)];
        let mut at = self.x.rows.len();
        self.x.rows.push(r);
        while at > 0 && self.s.cargo_good[u(self.x.rows[at - 1])] > good {
            self.x.rows[at] = self.x.rows[at - 1];
            at -= 1;
        }
        self.x.rows[at] = r;
    }

    pub(super) fn arrive(&mut self, a: usize) -> Option<i32> {
        let (node, scheduled) = (self.s.destination[a], self.s.arrival_turn[a]);
        if node < 0 || self.r.turn < scheduled {
            return None;
        }
        self.mark_cargo_dispatched(a);
        self.s.node[a] = node;
        self.s.destination[a] = -1;
        self.s.arrival_turn[a] = -1;
        if self.r.rumors || self.r.must_act {
            self.s.memory[a].learn(node);
        }
        self.unload_own_group_cargo(a).then_some(scheduled)
    }

    pub(super) fn hold_arrival(&mut self, row: usize, scheduled: i32) {
        // Keep the reached node fixed and the completed trip pending until the shelf fits.
        self.s.destination[row] = self.s.node[row];
        self.s.arrival_turn[row] = scheduled;
    }

    /// A direct load follows its recorded owner on arrival, including after row reassignment.
    /// The carrying row keeps any units that the receiving shelf cannot yet hold.
    fn unload_own_group_cargo(&mut self, row: usize) -> bool {
        let node = self.s.node[row];
        let eligible = CargoLot::is_direct_load;
        let mut cargo = self.x.first_row[row];
        let mut blocked = false;
        while cargo >= 0 {
            let r = u(cargo);
            cargo = self.x.next_row[r];
            let good = self.s.cargo_good[r];
            let key = (self.s.cargo_holder[r], good);
            let due = self
                .s
                .cargo_basis
                .lots(key, self.s.cargo_quantity[r])
                .filter(eligible)
                .map(|lot| lot.units)
                .sum::<i32>();
            if due == 0 {
                continue;
            }
            let cell = self.find_cell(node, good);
            if cell < 0 || self.p.price[u(cell)] < 0 {
                blocked = true;
                continue;
            }
            let cell = u(cell);
            let units = self.s.lots.consign_room(cell).min(due);
            let lots = self.s.cargo_basis.take_where(key, units, eligible);
            self.s.cargo_quantity[r] -= units;
            for lot in lots {
                self.deposit_direct_cargo(node, good, cell, lot);
            }
            blocked |= units < due;
        }
        blocked
    }

    fn deposit_direct_cargo(&mut self, node: i32, good: i32, cell: usize, lot: CargoLot) {
        self.observe_unload(node, good, lot);
        let owner = lot.title().expect("direct load has title");
        let Some(lot) = self.fill_orders_with((node, good), owner, lot) else {
            return;
        };
        assert!(self.s.lots.deposit(
            cell,
            owner,
            lot.units,
            self.p.price[cell],
            lot.basis,
            lot.basis_currency
        ));
        self.s.lots.seal_last(cell, lot.mark);
        if self.carriage_currency(owner) != self.p.continent[u(node)] {
            self.s.lots.reserve_for_foreign_settlement(cell, owner);
        }
        self.s.deposited_owned[cell] = self.s.deposited_owned[cell].saturating_add(lot.units);
    }

    pub(super) fn has_cargo(&self, a: usize) -> bool {
        let mut r = self.x.first_row[a];
        while r >= 0 {
            if self.s.cargo_quantity[u(r)] > 0 {
                return true;
            }
            r = self.x.next_row[u(r)];
        }
        false
    }

    fn has_client_cargo(&self, a: usize) -> bool {
        let mut row = self.x.first_row[a];
        while row >= 0 {
            let r = u(row);
            let key = (self.s.cargo_holder[r], self.s.cargo_good[r]);
            if self
                .s
                .cargo_basis
                .owned_units(key, self.s.cargo_quantity[r])
                < self.s.cargo_quantity[r]
            {
                return true;
            }
            row = self.x.next_row[r];
        }
        false
    }

    pub(super) fn group_of(&self, account: Account) -> Option<i32> {
        match account {
            Account::Group(id) => Some(id),
            Account::Facility(id) => self.g.facility_companies.get(u(id)).copied(),
            Account::Merchant(id) => self.g.companies.get(u(id)).copied(),
            _ => None,
        }
        .filter(|&group| group >= 0)
    }

    pub(super) fn note_inventory_sale_cost(
        &mut self,
        seller: Account,
        buyer: Account,
        continent: i32,
        basis: Option<InventoryBasis>,
    ) {
        let groups = (self.group_of(seller), self.group_of(buyer));
        if let Some((group, basis)) =
            inventory_sale_cost(seller, buyer, groups, basis, self.g.in_company_tax)
        {
            self.s
                .journal
                .note_external_inventory(group, continent, Some(basis));
        }
    }

    pub(super) fn acquisition_tax_basis(
        &self,
        seller: Account,
        buyer: Account,
        value: i64,
        basis: Option<InventoryBasis>,
    ) -> Option<InventoryBasis> {
        let shared = self
            .group_of(seller)
            .filter(|&group| Some(group) == self.group_of(buyer));
        let taxpayer = |actor| {
            shared
                .filter(|&group| (self.g.in_company_tax)(actor, group))
                .map(Account::Group)
        };
        adjust_acquisition_tax_basis(basis, value, taxpayer(seller), taxpayer(buyer))
    }

    pub(super) fn take_cargo_at(&mut self, row: usize, units: i32) -> Vec<CargoLot> {
        let key = (self.s.cargo_holder[row], self.s.cargo_good[row]);
        assert!((0..=self
            .s
            .cargo_basis
            .owned_units(key, self.s.cargo_quantity[row]))
            .contains(&units));
        self.s.cargo_quantity[row] -= units;
        self.s.cargo_basis.take(key, units)
    }

    pub(super) fn observe_unload(&mut self, destination: i32, good: i32, lot: CargoLot) {
        if let Some(source) = lot.freight_source().filter(|&node| {
            node == crate::stats::freight::UNKNOWN_SOURCE || u(node) < self.p.cell_start.len()
        }) {
            self.s
                .freight_deliveries
                .push((source, destination, good, i64::from(lot.units)));
        }
    }

    pub(super) fn mark_cargo_dispatched(&mut self, a: usize) {
        let mut row = self.x.first_row[a];
        while row >= 0 {
            let r = u(row);
            let units = self.s.cargo_quantity[r];
            if units > 0 {
                self.s
                    .cargo_basis
                    .mark_dispatched((self.s.cargo_holder[r], self.s.cargo_good[r]), units);
            }
            row = self.x.next_row[r];
        }
    }

    pub(super) fn add_cargo(&mut self, a: usize, good: i32, lot: CargoLot) {
        let holder = self.r.merchant_holder_base + a as i32;
        let mut r = self.x.first_row[a];
        while r >= 0 {
            if self.s.cargo_good[u(r)] == good {
                let previous = self.s.cargo_quantity[u(r)];
                self.s.cargo_quantity[u(r)] += lot.units;
                self.s.cargo_basis.add((holder, good), previous, lot);
                return;
            }
            r = self.x.next_row[u(r)];
        }
        self.s.cargo_holder.push(holder);
        self.s.cargo_good.push(good);
        self.s.cargo_quantity.push(lot.units);
        self.s.cargo_basis.add((holder, good), 0, lot);
        self.x.next_row.push(self.x.first_row[a]);
        self.x.first_row[a] = self.s.cargo_quantity.len() as i32 - 1;
    }

    /// The week's upkeep. What the row or its employer cannot pay stays owed.
    pub(super) fn pay_upkeep(&mut self, a: usize) {
        use crate::stats::TransferKind;

        let upkeep = self.upkeep(a);
        let node = self.s.node[a];
        let paid = if let Some(&employer) = self.s.intermediation_rows.get(&a) {
            self.pay_employer_operating_cost(a, node, upkeep, TransferKind::Upkeep, (employer, &[]))
        } else {
            self.pay_own_operating_cost(a, node, upkeep, TransferKind::Wage)
        };
        self.x.trip_stats[14] += paid;
    }

    pub(super) fn upkeep(&self, a: usize) -> i64 {
        let level = self.g.levels[usize::from(self.g.scale[a])].upkeep;
        crate::agents::intermediation::carriage::vehicle_upkeep(
            level,
            self.g.traits.upkeep_raw[usize::from(self.g.trait_id[a])],
            self.g.vehicle_cost[usize::from(self.g.vehicle[a])],
        )
    }

    /// The home's ancestor at the personality's level, or the home itself above that level.
    pub(super) fn range_anchor(&self, a: usize) -> i32 {
        let level = self.g.traits.range_level[usize::from(self.g.trait_id[a])];
        let mut m = self.g.home[a];
        while i32::from(self.p.level[u(m)]) > level {
            m = self.p.parent[u(m)];
        }
        m
    }

    pub(super) fn within(&self, node: i32, anchor: i32) -> bool {
        let mut m = node;
        while m >= 0 {
            if m == anchor {
                return true;
            }
            m = self.p.parent[u(m)];
        }
        false
    }

    pub(super) fn holds_licenses(&self, a: usize) -> bool {
        DetRandom::for_key(self.r.seed, 0, self.r.license_stream, a as i32, 0)
            .chance_permille(self.r.licensed_permille)
    }

    /// Going home needs no license, so a group caught abroad is never stranded (DEC-116).
    pub(super) fn holds_trade_license(&self, a: usize, stream: u32, permille: i32) -> bool {
        DetRandom::for_key(self.r.seed, 0, stream, a as i32, 0).chance_permille(permille)
    }

    pub(super) fn needs_license(&self, node: i32, good: i32) -> bool {
        let row = self.p.license_row[u(node)] * self.r.base_good_count;
        self.p.licensed[u(row + good / fes_core::QualityGrade::COUNT as i32)] != 0
    }

    pub(super) fn levy_rate(&self, levy: &Levy, good: i32) -> i64 {
        let category = self.p.good_category[u(good)];
        let special =
            |node| self.p.category_specialty[u(node * self.r.category_count + category)] != 0;
        levy.rate(self.p.tariff, self.p.surcharge, special)
    }

    /// The price a levy counts for a unit of the good; `None` where no market near it trades it.
    pub(super) fn levy_price(&self, levy: &Levy, good: i32) -> Option<i64> {
        let cell = self.find_nearest_cell(levy.market, good);
        (cell >= 0).then(|| i64::from(self.p.price[u(cell)]))
    }

    /// What `units` of the good owe over a route: each place that takes a share, with the amount in
    /// its coin.
    pub(super) fn tolls_by(
        &self,
        route: i32,
        good: i32,
        units: i64,
    ) -> impl Iterator<Item = (i32, i64)> + '_ {
        let levies = self.p.routes.levies(u(route));
        levies.filter_map(move |levy| Some((levy.market, self.levy_on(&levy, good, units)?)))
    }

    /// What a levy takes of `units` of the good.
    fn levy_on(&self, levy: &Levy, good: i32, units: i64) -> Option<i64> {
        let rate = self.levy_rate(levy, good);
        let value = units * self.levy_price(levy, good).filter(|_| rate != 0)?;
        Some(Fx::mul_int_clamped(value, rate))
    }

    /// Counts what `units` of the good would owe where a route they leave by has no gate.
    pub(super) fn note_untolled(&mut self, route: i32, good: i32, units: i64) {
        let routes = self.p.routes;
        for (tile, levy) in routes.untolled(u(route)) {
            if let Some(coins) = self.levy_on(levy, good, units) {
                self.s.tolls_taken.miss(*tile, coins);
            }
        }
    }

    /// The sum of the levies when the goods are worth `at_end` at the end of the route and
    /// `elsewhere` of the unit price at the other gates.
    pub(super) fn toll_on(
        &self,
        route: i32,
        good: i32,
        at_end: i64,
        elsewhere: impl Fn(i64) -> i64,
    ) -> i64 {
        let end = self.p.route_to[u(route)];
        let due = |levy: Levy| {
            let rate = self.levy_rate(&levy, good);
            let value = match levy.market == end {
                _ if rate == 0 => 0,
                true => at_end,
                false => self.levy_price(&levy, good).map_or(0, &elsewhere),
            };
            Fx::mul_int_clamped(value, rate)
        };
        self.p.routes.levies(u(route)).map(due).sum()
    }

    pub(super) fn find_nearest_cell(&self, node: i32, good: i32) -> i32 {
        let mut m = node;
        while m >= 0 {
            let cell = self.find_cell(m, good);
            if cell >= 0 {
                return cell;
            }
            m = self.p.parent[u(m)];
        }
        -1
    }

    /// A market's cells run in the order of their goods, so a cell's place is how many of its
    /// goods come before.
    pub(super) fn find_cell(&self, market: i32, good: i32) -> i32 {
        // The division is kept for scratches indexed by hand (tests), which leave `cell_words` 0.
        let words = match self.x.cell_words {
            0 => self.x.cell_bits.len() / self.p.cell_start.len(),
            words => words,
        };
        #[cfg(feature = "testing")]
        assert_eq!(words, self.x.cell_bits.len() / self.p.cell_start.len());
        let word = u(market) * words + u(good >> 6);
        let bits = self.x.cell_bits[word];
        let bit = 1u64 << (good & 63);
        if bits & bit == 0 {
            return -1;
        }
        self.p.cell_start[u(market)]
            + self.x.cells_before[word]
            + (bits & (bit - 1)).count_ones() as i32
    }

    fn index_cells(&mut self) {
        let markets = self.p.cell_start.len();
        let words = self.x.cell_bits.len() / markets;
        self.x.cell_words = words;
        self.x.cell_bits.fill(0);
        for market in 0..markets {
            let start = u(self.p.cell_start[market]);
            let end = start + u(self.p.cell_count[market]);
            let row = market * words;
            for c in start..end {
                let good = self.p.cell_good[c];
                self.x.cell_bits[row + u(good >> 6)] |= 1u64 << (good & 63);
            }
            let mut before = 0;
            for w in 0..words {
                self.x.cells_before[row + w] = before;
                before += self.x.cell_bits[row + w].count_ones() as i32;
            }
        }
    }
}

impl RowSteps for DetailedJob<'_> {
    fn automated(&self, row: usize) -> bool {
        self.g.mode[row] == MODE_AUTOMATED
    }

    fn travels(&self, row: usize) -> bool {
        self.s.destination[row] >= 0
    }

    fn holds_lot(&self, row: usize) -> bool {
        self.s.board.lot_of(row as i32).is_some()
    }

    fn carries(&self, row: usize) -> bool {
        self.has_executable_carriage(row)
    }

    fn detailed(&self, row: usize) -> bool {
        self.is_detailed(row)
    }

    fn booked_elsewhere(&self, row: usize) -> bool {
        let source = self.s.booked_rows.get(&row);
        source.is_some_and(|&source| self.s.node[row] != source)
    }
}
