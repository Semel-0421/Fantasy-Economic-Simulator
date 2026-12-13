//! `agents.contracts` (C# `ContractSystem`, DEC-087): supply contracts. Each week the seller buys
//! the units from its market, the buyer pays the contract price and sells them into its own; each
//! year in each nation the widest price gaps are signed. Off unless `contract.per_nation` is set.
use super::contracts::ContractTable;
use super::demand_forecast::at_anchor;
use super::facilities::{FacilityTable, OWNER_NPC};
use super::groups::GroupTable;
use super::intermediation::{Debt, DebtKind, SupplyTerms};
use super::merchants::AgentTable;
use super::order_system::QUARTER_WEEKS;
use super::orders::DemandForecast;
use super::policy::PolicyState;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::pricing::demand::DemandParams;
use crate::economy::settlement::{
    acquisition_basis, funded_units, record_shelf_sale, settle_market_purchase, take_purchase,
};
use crate::economy::{CurrencyState, HouseholdState, MarketStore};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, Accrual, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, GoodId};
use fes_data::database::GameDatabase;
use std::collections::HashSet;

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
        let db = &ctx.services.database;
        let turn = ctx.turn();
        let seed = ctx.seed();
        let nodes = ctx.services.get::<NodeTable>();
        close_legacy_supply(&mut ctx.world, nodes, turn);
        deliver(&mut ctx.world, &mut ctx.events, db, turn);
        if db.config.contracts_per_nation <= 0 || !ctx.clock().is_new_year() || turn == 0 {
            return Ok(());
        }
        self.refused.clear();
        let mut s = Signer {
            sys: self,
            db,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
            world: &mut ctx.world,
            events: &mut ctx.events,
            demand: DemandParams::from_config(&db.config),
            seed,
            turn,
            contracted: HashSet::new(),
            scan: None,
        };
        {
            let table = s.world.get::<ContractTable>();
            for r in (0..table.count()).filter(|&r| table.quantity[r] > 0) {
                s.contracted
                    .insert(route_key(table.from_cell[r], table.to_cell[r]));
            }
        }
        for n in 0..s.banks.nation_count(s.nodes) {
            let mut k = 0;
            while k < db.config.contracts_per_nation && s.sign(n) {
                k += 1;
            }
        }
        Ok(())
    }
}

/// An expired or broken contract keeps its unreturned advance payable until it is refunded.
fn return_advance(world: &mut WorldState, r: usize, turn: i32) {
    let c = world.get::<ContractTable>();
    let (payer, payee) = (account(c.seller[r]), account(c.buyer[r]));
    let (promised, first) = (c.prepaid[r], c.quantity[r] > 0);
    let back = transfer(world, payer, payee, promised, TransferKind::Withdraw);
    let left = promised - back;
    if first {
        mark_supply_closed(world.get_mut::<ContractTable>(), r, turn);
    }
    if left == 0 {
        world.get_mut::<ContractTable>().remove_row_swap_back(r);
    } else {
        if first {
            world.journal.accrue(Accrual {
                week: turn,
                payer,
                payee,
                amount: left,
                kind: TransferKind::Withdraw,
            });
        }
        let c = world.get_mut::<ContractTable>();
        c.quantity[r] = 0;
        c.undelivered[r] = 0;
        c.prepaid[r] = left;
        c.end_turn[r] = turn;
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

fn close_legacy_supply(world: &mut WorldState, nodes: &NodeTable, turn: i32) {
    for row in (0..world.get::<ContractTable>().count()).rev() {
        let table = world.get::<ContractTable>();
        let id = table.intermediation.supply_ids[row];
        if !table.intermediation.supply[&id].pending_legacy_close {
            continue;
        }
        let debtor = account(table.seller[row]);
        let creditor = account(table.buyer[row]);
        let promised = table.prepaid[row];
        let currency = node_currency(nodes, debtor.node(world));
        let refund = transfer(world, debtor, creditor, promised, TransferKind::Withdraw);
        let table = world.get_mut::<ContractTable>();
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

fn deliver(world: &mut WorldState, events: &mut EventBus, db: &GameDatabase, turn: i32) {
    for r in (0..world.get::<ContractTable>().count()).rev() {
        let c = world.get::<ContractTable>();
        if turn >= c.end_turn[r] {
            if c.undelivered[r] > 0 {
                events.publish(SupplyContractBroken {
                    seller: c.seller[r],
                    buyer: c.buyer[r],
                    responsible: c.seller[r],
                    undelivered: c.undelivered[r],
                    unpaid: 0,
                });
            }
            return_advance(world, r, turn);
        } else {
            deliver_row(world, events, db, r, turn);
        }
    }
}

fn deliver_row(
    world: &mut WorldState,
    events: &mut EventBus,
    db: &GameDatabase,
    r: usize,
    turn: i32,
) {
    let c = world.get::<ContractTable>();
    let (from, to) = (c.from_cell[r] as usize, c.to_cell[r] as usize);
    let (seller, buyer, unit, prepaid) = (c.seller[r], c.buyer[r], c.unit_price[r], c.prepaid[r]);
    let (seller_account, buyer_account) = (account(seller), account(buyer));
    let due = c.undelivered[r] + i64::from(c.quantity[r]);
    let m = world.get::<MarketStore>();
    let buy = i64::from(m.price[from].max(1));
    let own = m.owned_by(from, seller_account);
    let available = i64::from(m.eligible_owned_units(from, seller_account, |_| true));
    let attainable = i64::from(own) + available.min(cash(world, seller).max(0) / buy);
    let offered = due.min(attainable).min(i64::from(m.consign_room(to))) as i32;
    let deposit = |qty: i32| {
        prepaid.min(
            db.config
                .contract_deposit_share
                .mul_int(i64::from(qty) * unit),
        )
    };
    let cost = |qty: i32| i64::from(qty) * unit - deposit(qty);
    let funds = cash(world, buyer).max(0);
    let units = crate::economy::settlement::funded_units(i64::from(offered), |qty| {
        cost(qty as i32) <= funds
    }) as i32;
    if units > 0 {
        let good = m.cell_good[from];
        let markets = world.get_mut::<MarketStore>();
        let mut lots = markets.withdraw_owned_with_basis(from, seller_account, units);
        let own_used = lots.iter().map(|lot| lot.units).sum::<i32>();
        let purchases = take_purchase(markets, from, seller_account, units - own_used);
        for mut lot in purchases {
            let purchase = GoodsRecord {
                seller: lot.owner,
                buyer: seller_account,
                good,
                qty: i64::from(lot.units),
                value: i64::from(lot.units) * buy,
                turn,
            };
            settle_market_purchase(world, from, purchase, lot);
            lot.basis = acquisition_basis(world, purchase, lot.basis);
            lot.basis_currency = None;
            lots.push(lot);
        }
        let paid = transfer(
            world,
            buyer_account,
            seller_account,
            cost(units),
            TransferKind::Purchase,
        );
        assert_eq!(paid, cost(units));
        for lot in lots {
            let units = i64::from(lot.units);
            record_shelf_sale(
                world,
                from,
                to,
                GoodsRecord {
                    seller: seller_account,
                    buyer: buyer_account,
                    good,
                    qty: units,
                    value: units * unit,
                    turn,
                },
                lot,
            );
        }
    }
    let c = world.get_mut::<ContractTable>();
    c.prepaid[r] -= deposit(units);
    c.undelivered[r] = due - i64::from(units);
    if units < offered {
        let not_offered = due - i64::from(offered);
        if not_offered > 0 {
            events.publish(SupplyContractBroken {
                seller,
                buyer,
                responsible: seller,
                undelivered: not_offered,
                unpaid: 0,
            });
        }
        events.publish(SupplyContractBroken {
            seller,
            buyer,
            responsible: buyer,
            undelivered: i64::from(offered - units),
            unpaid: cost(offered) - cost(units),
        });
        return_advance(world, r, turn);
    }
}

fn refuse_key(from_cell: i32, to_cell: i32) -> i64 {
    (i64::from(from_cell) << 32) | i64::from(to_cell as u32)
}

/// The terms both sides agree on (C# `AgreeTerms` outputs).
struct Terms {
    quantity: i32,
    unit: i64,
    term: i32,
    deposit: i64,
}

struct Signer<'a> {
    sys: &'a mut ContractSystem,
    db: &'a GameDatabase,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    demand: DemandParams,
    seed: u64,
    turn: i32,
    /// Routes under contract: the table's rows at the start of the run plus every row signed since.
    contracted: HashSet<i64>,
    /// The nation's gap candidates, built by its first scan and reused by the rest of its signs.
    scan: Option<GapScan>,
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
}

impl Signer<'_> {
    fn markets(&self) -> &MarketStore {
        self.world.get::<MarketStore>()
    }

    fn index_of(&self, node: i32) -> i64 {
        self.world.get::<CurrencyState>().price_index[self.nodes.continent[node as usize] as usize]
            .raw()
    }

    /// What a market takes a week: its households at the settled price, or what left it lately.
    fn weekly_demand(&self, node: i32, cell: usize) -> i64 {
        let config = &self.db.config;
        let n = node as usize;
        let level = usize::from(self.nodes.level[n]);
        let population = self.world.get::<HouseholdState>();
        let good = &self.db.goods[self.markets().cell_good[cell] as usize];
        let households = at_anchor(
            &self.demand,
            config,
            level,
            good,
            self.index_of(node),
            population.necessity_weight(n, level, config).raw(),
            population.luxury_weight(n, level, config).raw(),
        );
        households.max(self.world.get::<DemandForecast>().forecast[cell] / i64::from(QUARTER_WEEKS))
    }

    fn anchor_of(&self, node: i32, cell: usize) -> i64 {
        let markets = self.markets();
        let base = i64::from(markets.good_base_price[markets.cell_good[cell] as usize]);
        Fx::round_shift(base.wrapping_mul(self.index_of(node)))
    }

    fn settled_price(&self, node: i32, cell: usize) -> i64 {
        i64::from(self.markets().price[cell]).min(self.anchor_of(node, cell))
    }

    /// C# `Sign`: the widest gap in the nation not yet under contract.
    fn sign(&mut self, nation: i32) -> bool {
        let Some(route) = self.widest_gap(nation) else {
            return false;
        };

        let traded = self.markets().cell_good[route.from_cell as usize];
        let seller = self.seller_at(route.from_node, traded);
        let buyer = self.buyer_at(route.to_node, self.turn / WEEKS_PER_YEAR + route.from_cell);
        let parties = seller != i32::MIN
            && buyer != i32::MIN
            && seller != buyer
            && self.may_carry(seller, traded, route.to_node)
            && self.may_carry(buyer, traded, route.to_node);

        let terms = if parties {
            self.agree_terms(route, buyer)
        } else {
            None
        };
        let Some(t) = terms else {
            self.sys
                .refused
                .insert(refuse_key(route.from_cell, route.to_cell));
            return true;
        };
        let deposit = transfer(
            self.world,
            account(buyer),
            account(seller),
            t.deposit,
            TransferKind::Deposit,
        );
        self.contracted
            .insert(route_key(route.from_cell, route.to_cell));
        // Delivery runs before signing, so the first week is next turn.
        self.world.get_mut::<ContractTable>().add(NewContract {
            seller,
            buyer,
            route,
            quantity: t.quantity,
            unit_price: t.unit,
            end_turn: self.turn + t.term + 1,
            prepaid: deposit,
        });
        self.events.publish(SupplyContractSigned {
            seller,
            buyer,
            quantity: t.quantity,
            unit_price: t.unit,
        });
        true
    }

    /// A merchant without licenses trades no licensed good (DEC-024).
    fn may_carry(&self, party: i32, good: i32, node: i32) -> bool {
        if party >= 0 {
            return true;
        }
        let policy = self.world.get::<PolicyState>();
        let nation = self.banks.nation_of(self.nodes, node);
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
            .chance_permille(self.db.config.licensed_merchant_permille)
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
        let mut best_gap = 0i64;
        let mut route = ContractRoute::default();
        for gi in 0..scan.groups.len() {
            let g = &scan.groups[gi];
            if g.reach <= best_gap {
                continue;
            }
            if scan.targets[g.good].is_none() {
                scan.targets[g.good] = Some(self.gap_targets(nation, g.good as i32));
            }
            let g = &scan.groups[gi];
            let targets = scan.targets[g.good].as_mut().expect("built above");
            self.best_in_group(g, targets, &mut best_gap, &mut route);
        }
        self.scan = Some(scan);
        (best_gap > 0).then_some(route)
    }

    /// Applies one sell-side cell's targets, in order, to the best gap and route so far.
    fn best_in_group(
        &self,
        g: &GapGroup,
        targets: &mut [GapTarget],
        best_gap: &mut i64,
        route: &mut ContractRoute,
    ) {
        for e in targets {
            let gap = e.price - g.price;
            if self.beats(g, e, gap, *best_gap) {
                *best_gap = gap;
                *route = ContractRoute {
                    from_cell: g.from_cell as i32,
                    to_cell: e.cell as i32,
                    from_node: g.from_node,
                    to_node: e.node,
                };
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
        let purses = self.world.get::<PurseState>();
        let nodes = &purses.nation_nodes[nation as usize];
        let markets = self.markets();
        let min = self.db.config.contract_min_stock;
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
        }
    }

    /// The nation's cells of `good` that are short of stock, in node order, with settled prices.
    fn gap_targets(&self, nation: i32, good: i32) -> Vec<GapTarget> {
        let purses = self.world.get::<PurseState>();
        let markets = self.markets();
        let min = self.db.config.contract_min_stock;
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
    fn agree_terms(&self, route: ContractRoute, buyer: i32) -> Option<Terms> {
        let config = &self.db.config;
        let markets = self.markets();
        let from = route.from_cell as usize;
        let stock = markets.owned_units(from);
        let to_cell = route.to_cell as usize;
        let quantity = (i64::from(stock / config.contract_stock_weeks)).min(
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
        let unit = (i64::from(markets.price[route.from_cell as usize]) + 1)
            .max(sell - discount.mul_int(sell));
        let weekly = i64::from(quantity) * unit;
        let held = cash(self.world, buyer);
        let max_term = i64::from((stock / quantity).min(config.contract_max_weeks));
        // Signing debits the deposit rounded once for the entire term.
        let deposit = |weeks| config.contract_deposit_share.mul_int(weekly * weeks);
        let term = funded_units(max_term, |weeks| deposit(weeks) <= held) as i32;
        let ok = unit < sell
            && term >= config.contract_min_weeks
            && held >= weekly * i64::from(config.contract_credit_weeks);

        ok.then_some(Terms {
            quantity,
            unit,
            term,
            deposit: deposit(i64::from(term)),
        })
    }

    /// The group making the good there, else the richest merchant based there.
    fn seller_at(&self, node: i32, good: i32) -> i32 {
        let f = self.world.get::<FacilityTable>();
        for i in 0..f.count() {
            if f.node[i] != node || f.owner[i] != OWNER_NPC || f.group[i] < 0 {
                continue;
            }
            let def = &self.db.facilities[f.def_index[i] as usize];
            if self.db.recipes[def.recipe]
                .outputs
                .iter()
                .any(|l| l.good.0 == good)
            {
                return f.group[i];
            }
        }
        self.richest_merchant(node)
    }

    /// By turns a merchant based there or the group with the most cash that owns something there.
    fn buyer_at(&self, node: i32, pick: i32) -> i32 {
        let merchant = self.richest_merchant(node);
        let f = self.world.get::<FacilityTable>();
        let groups = self.world.get::<GroupTable>();
        let mut best = -1i32;
        for i in 0..f.count() {
            if f.node[i] != node || f.owner[i] != OWNER_NPC || f.group[i] < 0 {
                continue;
            }
            let g = f.group[i];
            if best < 0 || groups.cash[g as usize] > groups.cash[best as usize] {
                best = g;
            }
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

    fn richest_merchant(&self, node: i32) -> i32 {
        let agents = self.world.get::<AgentTable>();
        let mut best = -1i32;
        for a in 0..agents.count() {
            if agents.home[a] == node
                && agents.owner[a] == OWNER_NPC
                && (best < 0 || agents.cash[a] > agents.cash[best as usize])
            {
                best = a as i32;
            }
        }
        if best < 0 {
            i32::MIN
        } else {
            of_merchant(best)
        }
    }
}

#[cfg(test)]
#[path = "contract_system_tests.rs"]
mod tests;
