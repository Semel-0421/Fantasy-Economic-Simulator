//! `agents.contracts` (C# `ContractSystem`, DEC-087): supply contracts. Each week the seller buys
//! the units from its market, the buyer pays the contract price and sells them into its own; each
//! year in each nation the widest price gaps are signed. Off unless `contract.per_nation` is set.
use super::contracts::ContractTable;
use super::demand_forecast::at_anchor;
use super::facilities::{FacilityTable, OWNER_NPC};
use super::groups::GroupTable;
use super::intermediation::{Debt, DebtKind, DeliveryTerm, SupplyTerms};
use super::merchants::AgentTable;
use super::order_system::QUARTER_WEEKS;
use super::orders::DemandForecast;
use super::policy::PolicyState;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::pricing::demand::DemandParams;
use crate::economy::settlement::funded_units;
use crate::economy::{CurrencyState, HouseholdState, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::seasons::offer::kept_weeks;
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, GoodId};
use fes_data::database::GameDatabase;
use std::collections::{HashMap, HashSet};

/// Hash key of a (from cell, to cell) pair, for the set of routes already under contract.
fn route_key(from: i32, to: i32) -> i64 {
    refuse_key(from, to)
}

/// C# `FinanceOrder.Contracts`.
pub const ORDER: i32 = sim_order::LATE + 26;
const WEEKS_PER_YEAR: i32 = 52;

/// A supply contract was signed (C# `SupplyContractSigned`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SupplyContractSigned {
    pub seller: i32,
    pub buyer: i32,
    pub quantity: i32,
    pub unit_price: i64,
}

/// An accepted contract ended with unmet delivery or payment duties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SupplyContractBroken {
    pub seller: i32,
    pub buyer: i32,
    pub responsible: i32,
    pub undelivered: i64,
    pub unpaid: i64,
}

/// C# `ContractParty`: a group's row, or a merchant's as its complement.
pub fn of_merchant(agent: i32) -> i32 {
    !agent
}

/// The market cells a contract's goods leave and reach, and their nodes (C# `ContractRoute`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContractRoute {
    pub from_cell: i32,
    pub to_cell: i32,
    pub from_node: i32,
    pub to_node: i32,
}

/// A signed contract's terms (the arguments of C# `ContractTable.Add`).
pub struct NewContract {
    pub seller: i32,
    pub buyer: i32,
    pub route: ContractRoute,
    pub quantity: i32,
    pub unit_price: i64,
    pub end_turn: i32,
    pub prepaid: i64,
}

impl ContractTable {
    /// C# `ContractTable.Add`.
    pub fn add(&mut self, new: NewContract) {
        self.seller.push(new.seller);
        self.buyer.push(new.buyer);
        self.from_cell.push(new.route.from_cell);
        self.to_cell.push(new.route.to_cell);
        self.from_node.push(new.route.from_node);
        self.to_node.push(new.route.to_node);
        self.quantity.push(new.quantity);
        self.unit_price.push(new.unit_price);
        self.end_turn.push(new.end_turn);
        self.prepaid.push(new.prepaid);
        self.undelivered.push(0);
        let id = self.intermediation.allocate_contract_id();
        self.intermediation.supply_ids.push(id);
        self.intermediation
            .supply
            .insert(id, SupplyTerms::default());
    }
}

mod accept;
mod carriage_plan;
mod parties;
mod payment;
mod signing;
mod speculation;
mod supply_week;

pub(crate) use accept::{accept_supply_arrivals, SupplyArrival, SupplyIntake};
pub use carriage_plan::fitted_term;
pub(crate) use carriage_plan::{company_job_bookings, relocation_booked_rows, returning_legs};
pub(crate) use payment::SupplyPayment;
pub use signing::{buyer_carried_price, carrying_order};
pub(crate) use supply_week::close_supply_of;

/// The group a party acts for: a group party itself; a merchant row acts for no group.
fn party_group(_ctx: &SimContext, party: i32) -> Option<i32> {
    (party >= 0).then_some(party)
}

fn cash(world: &WorldState, party: i32) -> i64 {
    if party < 0 {
        world.get::<AgentTable>().cash[!party as usize]
    } else {
        world.get::<GroupTable>().cash[party as usize]
    }
}

fn account(party: i32) -> Account {
    if party < 0 {
        Account::Merchant(!party)
    } else {
        Account::Group(party)
    }
}

/// `agents.contracts`. `refused` is cleared each new year before signing.
#[derive(Default)]
pub struct ContractSystem {
    refused: HashSet<i64>,
}

impl System for ContractSystem {
    fn id(&self) -> &'static str {
        "agents.contracts"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let turn = ctx.turn();
        let seed = ctx.seed();
        close_legacy_supply(ctx, turn);
        ctx.timed("contracts/run_week", supply_week::run_week);
        let per_nation = ctx.services.database.config.contracts_per_nation;
        if per_nation <= 0 || !ctx.clock().is_new_year() || turn == 0 {
            return Ok(());
        }
        self.refused.clear();
        let demand = DemandParams::from_config(&ctx.services.database.config);
        let carriers = carriage_plan::SigningRows::new(ctx, turn + 1);
        let first =
            |ctx: &mut SimContext| carriage_plan::CompanyCalendar::rebuild_in(ctx, carriers.pass());
        let calendar = ctx.timed("contracts/first_calendar", first);
        let index = |ctx: &mut SimContext| parties::PartyIndex::new(&ctx.world);
        let parties = ctx.timed("contracts/party_index", index);
        let mut s = Signer {
            carriers,
            sys: self,
            ctx,
            demand,
            seed,
            turn,
            contracted: HashSet::new(),
            scan: None,
            plans: HashMap::new(),
            ahead: speculation::Ahead::default(),
            outside: carriage_plan::OutsideCosts::default(),
            parties,
            calendar,
        };
        let table = s.ctx.world.get::<ContractTable>();
        s.contracted.extend((0..table.count()).filter_map(|r| {
            let terms = &table.intermediation.supply[&table.intermediation.supply_ids[r]];
            (table.quantity[r] > 0 && !supply_week::finalized(terms))
                .then(|| route_key(table.from_cell[r], table.to_cell[r]))
        }));
        let nations = s.banks().nation_count(s.nodes());
        let signing = s.ctx.world.probe().timer();
        for n in 0..nations {
            let mut k = 0;
            while k < per_nation && s.sign(n) {
                k += 1;
            }
        }
        s.ahead.discard(s.ctx.world.probe());
        s.ctx.world.probe().stop("contracts/signing_loop", signing);
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let mut refused: Vec<_> = self.refused.iter().copied().collect();
        refused.sort_unstable();
        vec![LiveValue::new(
            "ContractSystem.refused",
            Written::YearOpening,
            refused,
        )]
    }
}

fn mark_supply_closed(table: &mut ContractTable, row: usize, turn: i32) {
    let id = table.intermediation.supply_ids[row];
    let terms = table
        .intermediation
        .supply
        .get_mut(&id)
        .expect("supply row terms");
    terms.pending_legacy_close = false;
    terms.closed_turn.get_or_insert(turn);
}

fn close_legacy_supply(ctx: &mut SimContext, turn: i32) {
    for row in (0..ctx.world.get::<ContractTable>().count()).rev() {
        let table = ctx.world.get::<ContractTable>();
        let id = table.intermediation.supply_ids[row];
        if !table.intermediation.supply[&id].pending_legacy_close {
            continue;
        }
        let debtor = account(table.seller[row]);
        let creditor = account(table.buyer[row]);
        let promised = table.prepaid[row];
        // A legacy advance was posted to the seller's account before R-52.
        let currency = node_currency(ctx.services.get::<NodeTable>(), debtor.node(&ctx.world));
        let refund = SupplyPayment::new(ctx, debtor, creditor, currency).pay(
            ctx,
            promised,
            TransferKind::Withdraw,
        );
        let table = ctx.world.get_mut::<ContractTable>();
        mark_supply_closed(table, row, turn);
        table.remove_row_swap_back(row);
        if refund < promised {
            table.intermediation.debts.push(Debt {
                debtor,
                creditor,
                currency,
                kind: DebtKind::AdvanceRefund,
                accrual_turn: turn,
                row: match debtor {
                    Account::Merchant(row) => Some(row),
                    _ => None,
                },
                outstanding: promised - refund,
            });
        }
    }
}

fn refuse_key(from_cell: i32, to_cell: i32) -> i64 {
    (i64::from(from_cell) << 32) | i64::from(to_cell as u32)
}

/// The terms both sides agree on (C# `AgreeTerms` outputs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Terms {
    quantity: i32,
    unit: i64,
    term: i32,
    deposit: i64,
}

struct Signer<'a> {
    sys: &'a mut ContractSystem,
    ctx: &'a mut SimContext,
    demand: DemandParams,
    seed: u64,
    turn: i32,
    /// Routes under contract: the table's rows at the start of the run plus every row signed since.
    contracted: HashSet<i64>,
    /// The nation's gap candidates, built by its first scan and reused by the rest of its signs.
    scan: Option<GapScan>,
    /// Each priced pair's carriage plan (R-44), or `None` when no side can carry it this year.
    plans: HashMap<i64, Option<signing::PairPlan>>,
    /// Which of `plans` were computed ahead of the scan, and how far ahead the next wave looks.
    ahead: speculation::Ahead,
    /// Outside rows' quotes priced so far this signing run (none of them changes in the run).
    outside: carriage_plan::OutsideCosts,
    /// The facilities and rows each node's party lookups read (fixed for the run).
    parties: parties::PartyIndex,
    calendar: carriage_plan::CompanyCalendar,
    carriers: carriage_plan::SigningRows,
}

/// One sell-side cell with stock, in scan order.
struct GapGroup {
    from_node: i32,
    from_cell: usize,
    good: usize,
    price: i64,
    /// `anchor - price` of the sell cell: the scan skips the group when it cannot beat the best.
    reach: i64,
}

impl GapGroup {
    fn route_to(&self, target: &GapTarget) -> ContractRoute {
        ContractRoute {
            from_cell: self.from_cell as i32,
            to_cell: target.cell as i32,
            from_node: self.from_node,
            to_node: target.node,
        }
    }
}

/// A buy-side cell of a good that is short of stock, in the order of the nation's nodes.
struct GapTarget {
    node: i32,
    cell: usize,
    /// The settled price there.
    price: i64,
    /// `weekly_demand >= 2`, computed on first need (it is pure within a signing run).
    demand_ok: Option<bool>,
}

struct GapScan {
    nation: i32,
    groups: Vec<GapGroup>,
    /// By good: its buy-side cells, built when a scan first reaches a group selling the good.
    targets: Vec<Option<Vec<GapTarget>>>,
    /// The best net gap of the nation's last scan, `i64::MAX` before one: where the next scan
    /// is expected to end.
    hint: i64,
}

fn price_index(ctx: &SimContext, node: i32) -> i64 {
    let continent = ctx.services.get::<NodeTable>().continent[node as usize];
    ctx.world.get::<CurrencyState>().price_index[continent as usize].raw()
}

fn anchor_price(ctx: &SimContext, node: i32, cell: usize) -> i64 {
    let markets = ctx.world.get::<MarketStore>();
    let usual = i64::from(markets.good_usual_price[markets.cell_good[cell] as usize]);
    Fx::round_shift(usual.wrapping_mul(price_index(ctx, node)))
}

/// What the goods of a cell sell for over a contract's term.
fn settled_price(ctx: &SimContext, node: i32, cell: usize) -> i64 {
    let price = i64::from(ctx.world.get::<MarketStore>().price[cell]);
    price.min(anchor_price(ctx, node, cell))
}

impl Signer<'_> {
    fn db(&self) -> &GameDatabase {
        &self.ctx.services.database
    }

    fn nodes(&self) -> &NodeTable {
        self.ctx.services.get::<NodeTable>()
    }

    fn banks(&self) -> &NodeBanks {
        self.ctx.services.get::<NodeBanks>()
    }

    fn markets(&self) -> &MarketStore {
        self.ctx.world.get::<MarketStore>()
    }

    fn index_of(&self, node: i32) -> i64 {
        price_index(self.ctx, node)
    }

    /// What a market takes a week: its households at the settled price, or what left it lately.
    fn weekly_demand(&self, node: i32, cell: usize) -> i64 {
        let config = &self.db().config;
        let n = node as usize;
        let level = usize::from(self.nodes().level[n]);
        let population = self.ctx.world.get::<HouseholdState>();
        let good = &self.db().goods[self.markets().cell_good[cell] as usize];
        let households = at_anchor(
            &self.demand,
            config,
            level,
            (good, self.markets()),
            self.index_of(node),
            population.necessity_weight(n, level, config).raw(),
            population.luxury_weight(n, level, config).raw(),
        );
        households
            .max(self.ctx.world.get::<DemandForecast>().forecast[cell] / i64::from(QUARTER_WEEKS))
    }

    fn anchor_of(&self, node: i32, cell: usize) -> i64 {
        anchor_price(self.ctx, node, cell)
    }

    fn settled_price(&self, node: i32, cell: usize) -> i64 {
        settled_price(self.ctx, node, cell)
    }

    /// C# `Sign`: the widest net gap in the nation not yet under contract (R-44).
    fn sign(&mut self, nation: i32) -> bool {
        let mark = self.ctx.world.probe().timer();
        let route = self.widest_gap(nation);
        self.ctx.world.probe().stop("contracts/gap_scan", mark);
        let Some(route) = route else {
            return false;
        };
        // Re-plan at signing: an earlier signing this year may have spent the buyer's cash.
        let probe = self.ctx.world.probe();
        let mut fresh = carriage_plan::FreshCosts::default();
        let replan = probe.time("contracts/replan", || self.plan_pair(route, &mut fresh));
        self.outside.absorb(probe, fresh);
        let Some(plan) = replan else {
            self.sys
                .refused
                .insert(refuse_key(route.from_cell, route.to_cell));
            return true;
        };
        let mark = self.ctx.world.probe().timer();
        let (seller, buyer, t) = (plan.seller, plan.buyer, plan.terms);
        let currency = node_currency(self.nodes(), route.to_node);
        let deposit = SupplyPayment::new(self.ctx, account(buyer), account(seller), currency).pay(
            self.ctx,
            t.deposit,
            TransferKind::Deposit,
        );
        self.contracted
            .insert(route_key(route.from_cell, route.to_cell));
        // Dispatch runs before signing, so the first week is next turn.
        let table = self.ctx.world.get_mut::<ContractTable>();
        table.add(NewContract {
            seller,
            buyer,
            route,
            quantity: t.quantity,
            unit_price: t.unit,
            end_turn: self.turn + t.term + 1,
            prepaid: deposit,
        });
        let id = *table.intermediation.supply_ids.last().expect("added row");
        let terms = table
            .intermediation
            .supply
            .get_mut(&id)
            .expect("added terms");
        terms.term = Some(plan.delivery);
        terms.shipper = Some(account(match plan.delivery {
            DeliveryTerm::SupplierCarries => seller,
            DeliveryTerm::BuyerCarries => buyer,
        }));
        terms.linked_shipment = plan.booked;
        self.ctx.world.probe().stop("contracts/sign", mark);
        let mark = self.ctx.world.probe().timer();
        // A new booking and deposit affect the next pair's feasible costs and ranking.
        let company_row = self.carriers.book(self.ctx, plan.booked);
        let pass = self.carriers.pass();
        let probe = self.ctx.world.probe();
        probe.time("contracts/signing_calendar_rebuild", || {
            if company_row {
                self.calendar = carriage_plan::CompanyCalendar::rebuild_in(self.ctx, pass);
            } else {
                self.calendar.add_signed(self.ctx, pass);
            }
        });
        self.plans.clear();
        self.ahead.discard(self.ctx.world.probe());
        self.ctx.events.publish(SupplyContractSigned {
            seller,
            buyer,
            quantity: t.quantity,
            unit_price: t.unit,
        });
        self.ctx
            .world
            .probe()
            .stop("contracts/signing_bookkeeping", mark);
        true
    }

    /// A merchant without licenses trades no licensed good (DEC-024).
    fn may_carry(&self, party: i32, good: i32, node: i32) -> bool {
        if party >= 0 {
            return true;
        }
        let policy = self.ctx.world.get::<PolicyState>();
        let nation = self.banks().nation_of(self.nodes(), node);
        let row = if nation < 0 {
            policy.nation_count
        } else {
            nation as usize
        };
        let base = GoodId(good).base_index() as usize;
        if policy.licensed[row * policy.base_good_count + base] == 0 {
            return true;
        }
        let stream = det_hash::of("agents.licenses.merchants");
        DetRandom::for_key(self.seed, 0, stream, !party, 0)
            .chance_permille(self.db().config.licensed_merchant_permille)
    }

    /// The widest gap in the nation: the first candidate, in the order of the nation's nodes and
    /// their cells, that beats every earlier one. The candidates depend only on prices, stocks and
    /// forecasts, which signing does not change, so the first scan builds them and later scans
    /// only re-apply the contracted and refused sets.
    fn widest_gap(&mut self, nation: i32) -> Option<ContractRoute> {
        let mut scan = match self.scan.take() {
            Some(scan) if scan.nation == nation => scan,
            _ => self.build_gap_scan(nation),
        };
        self.ahead.open_scan();
        let mut best_gap = 0i64;
        let mut route = ContractRoute::default();
        for gi in 0..scan.groups.len() {
            if scan.groups[gi].reach > best_gap {
                self.best_in_group(&mut scan, gi, &mut best_gap, &mut route);
            }
        }
        if best_gap > 0 {
            scan.hint = best_gap;
        }
        self.scan = Some(scan);
        (best_gap > 0).then_some(route)
    }

    /// One sell-side cell and its targets, built when a scan first reaches the cell's good.
    fn group_targets<'s>(
        &self,
        scan: &'s mut GapScan,
        gi: usize,
    ) -> (&'s GapGroup, &'s mut [GapTarget]) {
        let g = &scan.groups[gi];
        let targets = &mut scan.targets[g.good];
        (
            g,
            targets.get_or_insert_with(|| self.gap_targets(scan.nation, g.good as i32)),
        )
    }

    /// Applies one sell-side cell's targets, in order, to the best net gap and route so far. A
    /// pair is planned only when its raw gap beats the best net gap (R-44); a pair no side can
    /// carry is refused for the year.
    fn best_in_group(
        &mut self,
        scan: &mut GapScan,
        gi: usize,
        best_gap: &mut i64,
        route: &mut ContractRoute,
    ) {
        for ti in 0.. {
            let (g, targets) = self.group_targets(scan, gi);
            let Some(e) = targets.get_mut(ti) else {
                break;
            };
            let gap = e.price - g.price;
            if !self.beats(g, e, gap, *best_gap) {
                continue;
            }
            let pair = g.route_to(e);
            self.plan_ahead(scan, (gi, ti), *best_gap);
            let Some(plan) = self.plan(pair) else {
                self.sys
                    .refused
                    .insert(refuse_key(pair.from_cell, pair.to_cell));
                continue;
            };
            let net = gap - plan.unit_cost;
            if net > *best_gap {
                *best_gap = net;
                *route = pair;
            }
        }
    }

    /// Whether the pair, with this gap, replaces the best so far: it is wider, is not under
    /// contract or refused, and the buying market takes at least two units a week.
    fn beats(&self, g: &GapGroup, e: &mut GapTarget, gap: i64, best_gap: i64) -> bool {
        if e.node == g.from_node
            || gap <= best_gap
            || self
                .contracted
                .contains(&route_key(g.from_cell as i32, e.cell as i32))
            || self
                .sys
                .refused
                .contains(&refuse_key(g.from_cell as i32, e.cell as i32))
        {
            return false;
        }
        *e.demand_ok
            .get_or_insert_with(|| self.weekly_demand(e.node, e.cell) >= 2)
    }

    fn build_gap_scan(&self, nation: i32) -> GapScan {
        let purses = self.ctx.world.get::<PurseState>();
        let nodes = &purses.nation_nodes[nation as usize];
        let markets = self.markets();
        let min = self.db().config.contract_min_stock;
        let mut groups = Vec::new();
        for &a in nodes {
            let start = markets.market_cell_start[a as usize] as usize;
            let end = start + markets.market_cell_count[a as usize] as usize;
            for c in (start..end).filter(|&c| markets.owned_units(c) >= min) {
                groups.push(GapGroup {
                    from_node: a,
                    from_cell: c,
                    good: markets.cell_good[c] as usize,
                    price: i64::from(markets.price[c]),
                    reach: self.anchor_of(a, c) - i64::from(markets.price[c]),
                });
            }
        }
        let mut targets = Vec::new();
        targets.resize_with(markets.good_base_price.len(), || None);
        GapScan {
            nation,
            groups,
            targets,
            hint: i64::MAX,
        }
    }

    /// The nation's cells of `good` that are short of stock, in node order, with settled prices.
    fn gap_targets(&self, nation: i32, good: i32) -> Vec<GapTarget> {
        let purses = self.ctx.world.get::<PurseState>();
        let markets = self.markets();
        let min = self.db().config.contract_min_stock;
        let mut out = Vec::new();
        for &b in &purses.nation_nodes[nation as usize] {
            let Some(d) = markets.try_find_cell(b as usize, good) else {
                continue;
            };
            if markets.owned_units(d) >= min {
                continue;
            }
            out.push(GapTarget {
                node: b,
                cell: d,
                price: self.settled_price(b, d),
                demand_ok: None,
            });
        }
        out
    }

    /// C# `AgreeTerms`: none when no terms suit both sides.
    fn agree_terms(&self, route: ContractRoute, buyer: i32, seller: i32) -> Option<Terms> {
        let config = &self.db().config;
        let markets = self.markets();
        let from = route.from_cell as usize;
        let stock = markets.owned_units(from);
        let to_cell = route.to_cell as usize;
        let good = markets.cell_good[from];
        let kept = kept_weeks(&self.ctx.services, route.from_node, good, self.ctx.turn());
        let weeks = config.contract_stock_weeks.max(kept.unwrap_or(0));
        let quantity = (i64::from(stock / weeks)).min(
            config
                .contract_demand_share
                .mul_int(self.weekly_demand(route.to_node, to_cell)),
        ) as i32;
        let quantity = quantity.max(1);
        let discount = Fx::min(
            config.contract_max_discount,
            config.contract_base_discount
                + config.contract_discount_per_unit * Fx::from_int(i64::from(quantity)),
        );
        let sell = self.settled_price(route.to_node, to_cell);
        let unit = (i64::from(markets.price[route.from_cell as usize])
            + fes_data::money::LEAST_SUPPLY_MARKUP)
            .max(sell - discount.mul_int(sell));
        let weekly = i64::from(quantity) * unit;
        let held = cash(&self.ctx.world, buyer);
        let max_term = i64::from((stock / quantity).min(config.contract_max_weeks));
        // Signing debits the deposit rounded once for the entire term.
        let deposit = |weeks| config.contract_deposit_share.mul_int(weekly * weeks);
        let currency = node_currency(self.nodes(), route.to_node);
        let payment = SupplyPayment::new(self.ctx, account(buyer), account(seller), currency);
        let term = funded_units(max_term, |weeks| {
            payment.fits(self.ctx, deposit(weeks), held)
        }) as i32;
        let ok = unit < sell
            && term >= config.contract_min_weeks
            && payment.has_principals(deposit(i64::from(term)))
            && payment.affordable_amount(weekly * i64::from(config.contract_credit_weeks), held);

        ok.then_some(Terms {
            quantity,
            unit,
            term,
            deposit: deposit(i64::from(term)),
        })
    }

    /// The group making the good there, else the richest merchant based there.
    fn seller_at(&self, node: i32, good: i32) -> i32 {
        let seller = self.seller_in(node, good, self.parties.facilities(node).iter().copied());
        #[cfg(feature = "testing")]
        {
            let every = 0..self.ctx.world.get::<FacilityTable>().count();
            assert_eq!(
                seller,
                self.seller_in(node, good, every),
                "seller at {node}"
            );
        }
        seller
    }

    /// `seller_at` over the facilities `rows`, in row order: every facility of the node among them.
    fn seller_in(&self, node: i32, good: i32, rows: impl Iterator<Item = usize>) -> i32 {
        let f = self.ctx.world.get::<FacilityTable>();
        let groups = self.ctx.world.get::<GroupTable>();
        for i in rows {
            if f.node[i] != node
                || f.owner[i] != OWNER_NPC
                || f.group[i] < 0
                || f.level[i] <= 0
                || crate::agents::facilities::closing::is_leaving(&self.ctx.world, i)
                || groups.blocks_new_business(f.group[i])
            {
                continue;
            }
            if f.recipe_of(self.db(), i)
                .outputs
                .iter()
                .any(|l| l.good.0 == good)
            {
                return f.group[i];
            }
        }
        self.ranked_party(node, i32::MIN)
    }

    /// By turns a party based there or the group with the most cash that owns something there;
    /// never the seller (a same-group draw advances to the next candidate, V27).
    fn buyer_at(&self, node: i32, pick: i32, seller: i32) -> i32 {
        let merchant = self.ranked_party(node, seller);
        let best = self.richest_group(node, seller, self.parties.facilities(node).iter().copied());
        #[cfg(feature = "testing")]
        {
            let every = 0..self.ctx.world.get::<FacilityTable>().count();
            assert_eq!(
                best,
                self.richest_group(node, seller, every),
                "buyer at {node}"
            );
        }
        if best < 0 {
            return merchant;
        }
        if merchant != i32::MIN && pick % 2 == 0 {
            merchant
        } else {
            best
        }
    }

    /// The group with the most cash owning one of the facilities `rows` at the node, other than
    /// `seller`, or -1: every facility of the node must be among `rows`, in row order.
    fn richest_group(&self, node: i32, seller: i32, rows: impl Iterator<Item = usize>) -> i32 {
        let f = self.ctx.world.get::<FacilityTable>();
        let groups = self.ctx.world.get::<GroupTable>();
        let mut best = -1i32;
        for i in rows {
            if f.node[i] != node
                || f.owner[i] != OWNER_NPC
                || f.group[i] < 0
                || f.level[i] <= 0
                || crate::agents::facilities::closing::is_leaving(&self.ctx.world, i)
            {
                continue;
            }
            let g = f.group[i];
            if g == seller || groups.blocks_new_business(g) {
                continue;
            }
            if best < 0 || groups.cash[g as usize] > groups.cash[best as usize] {
                best = g;
            }
        }
        best
    }
}

#[cfg(test)]
#[path = "contract_system_tests.rs"]
pub(crate) mod tests;
