//! The coins a merchant leaves at the trade bank of its nation before a trip, or sends ahead by
//! money order (regional guilds design 8.7, MH2 and MH4).
use super::job::{u, DetailedJob};
use super::AgentTable;
use crate::agents::bank_npc::merchant_of;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::private_banks::deposits::{deposit, withdraw, CustodyTable};
use crate::agents::private_banks::{merchants_bank, postal, PrivateBanks};
use crate::agents::{BillRoom, ContractTable, MoneyOrders, NpcLoanTable};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

/// What a group does before a trip with the coins the road does not need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// So many coins stay in the vault of the bank.
    Vault(i64),
    /// So many coins go ahead by money order; the fee comes on top.
    Order(i64),
    Hand,
}

impl Leave {
    /// What this takes from the group's cash.
    fn coins(self, fee_permille: i64) -> i64 {
        match self {
            Self::Vault(coins) => coins,
            Self::Order(coins) => coins + postal::fee_at(fee_permille, coins),
            Self::Hand => 0,
        }
    }

    /// The same way with no more than `spare` coins.
    fn within(self, spare: i64, fee_permille: i64) -> Self {
        let most = match self {
            Self::Vault(coins) => Self::Vault(coins.min(spare)),
            Self::Order(coins) => {
                Self::Order(coins.min(postal::largest_order(fee_permille, spare)))
            }
            Self::Hand => Self::Hand,
        };
        if most.coins(fee_permille) > 0 {
            most
        } else {
            Self::Hand
        }
    }
}

/// A trip as the group sees it when it decides about its coins.
#[derive(Clone, Copy, Debug)]
pub struct TripCoins {
    pub cash: i64,
    /// Two times upkeep and the loan payments of the trip; its tolls are paid already.
    pub road: i64,
    /// Own goods aboard: their sale brings new coins.
    pub laden: bool,
    /// The group stands at a branch of its nation.
    pub branch_here: bool,
    /// The destination lies in the same nation, with a branch or without one.
    pub inside: bool,
    /// An order sent here is paid out there, as the player's would be.
    pub post: bool,
    /// The chance of an encounter on the way.
    pub risk: Fx,
    /// How much more than its worth a loss weighs for the group: 3, 2 or 1.
    pub caution: i64,
    pub fee_permille: i64,
    /// The part of its cash that robbers take.
    pub loss_permille: i64,
}

impl TripCoins {
    /// Robbers take coins in every second encounter.
    fn is_feared(&self) -> bool {
        let fear = [self.risk.raw(), self.loss_permille, self.caution];
        let fear: i128 = fear.into_iter().map(i128::from).product();
        fear > 2 * i128::from(Fx::ONE_RAW) * i128::from(self.fee_permille)
    }
}

pub fn leave_before_trip(trip: &TripCoins) -> Leave {
    let spare = trip.cash - trip.road;
    let way = match (trip.branch_here, trip.laden) {
        (true, true) if trip.inside => Leave::Vault(spare),
        (true, false) if trip.post && trip.is_feared() => Leave::Order(spare),
        _ => Leave::Hand,
    };
    way.within(spare, trip.fee_permille)
}

/// All coins of the group's own: in hand, in vaults and under way by post.
pub fn own_coins(world: &WorldState, merchant: usize) -> i64 {
    world.get::<AgentTable>().cash[merchant] + coins_away(world, merchant as i32)
}

/// The own coins of every group, by row.
pub(crate) fn all_own_coins(world: &WorldState) -> Vec<i64> {
    let mut coins = world.get::<AgentTable>().cash.clone();
    let mut add = |holder, amount| {
        if let Account::Merchant(row) = holder {
            coins[row as usize] += amount;
        }
    };
    if let Some(custody) = world.try_get::<CustodyTable>() {
        custody
            .claims()
            .for_each(|(holder, _, kept)| add(holder, kept));
    }
    if let Some(orders) = world.try_get::<MoneyOrders>() {
        orders
            .senders()
            .for_each(|(holder, sent)| add(holder, sent));
    }
    coins
}

/// The group's own coins that are not in its hands.
pub(crate) fn coins_away(world: &WorldState, merchant: i32) -> i64 {
    let kept: i64 = claims(world, merchant).map(|(_, coins)| coins).sum();
    let orders = world.try_get::<MoneyOrders>();
    kept + orders.map_or(0, |orders| orders.under_way(Account::Merchant(merchant)))
}

/// The coins of the group's own that can pay a due today, with its claims drawn first.
pub(crate) fn ready_coins(world: &WorldState, merchant: usize) -> i64 {
    let cash = world.get::<AgentTable>().cash[merchant];
    (cash
        + claims(world, merchant as i32)
            .map(|(_, coins)| coins)
            .sum::<i64>())
    .max(0)
}

fn claims(world: &WorldState, merchant: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
    let custody = world.try_get::<CustodyTable>().into_iter();
    custody.flat_map(move |custody| custody.claims_of(Account::Merchant(merchant)))
}

/// The bank hands out so much of the group's claims for a due, that the coins in its hands stay
/// there for the road.
pub(crate) fn draw(world: &mut WorldState, merchant: i32, mut due: i64) {
    let claims: Vec<_> = claims(world, merchant).collect();
    for (bank, _) in claims {
        due -= withdraw(world, Account::Merchant(merchant), bank, due);
    }
}

/// The bank hands out what the hands of `payer` lack for a due of so many coins, if it is a group:
/// one far from a branch owes nothing that its own coins could pay.
pub(crate) fn top_up(world: &mut WorldState, payer: Account, due: i64) {
    let Account::Merchant(row) = payer else {
        return;
    };
    // A negative balance consumes part of the withdrawal before the due can be paid.
    let lacking = due.saturating_sub(world.get::<AgentTable>().cash[row as usize]);
    if due > 0 && lacking > 0 {
        draw(world, row, lacking);
    }
}

/// Puts all of the group's coins into its hands, wherever it and they are: its estate needs them.
pub(crate) fn bring_home(world: &mut WorldState, merchant: i32) {
    draw(world, merchant, i64::MAX);
    if world.try_get::<MoneyOrders>().is_some() {
        postal::call_back_orders(world, Account::Merchant(merchant));
    }
}

/// Every group at a branch of a bank that keeps its coins takes them back, and every group gets
/// the money orders that wait where it is.
pub fn take_back(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let Some(custody) = ctx.world.try_get::<CustodyTable>() else {
        return;
    };
    let (nodes, seats) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let agents = ctx.world.get::<AgentTable>();
    let banks = ctx.world.get::<PrivateBanks>();
    let is_at_branch = |&(holder, bank, _): &(Account, i32, i64)| match holder {
        Account::Merchant(row) => agents
            .stands_at(row, turn)
            .is_some_and(|node| banks.has_branch(nodes, seats, bank, node)),
        _ => false,
    };
    let mut claims: Vec<_> = custody.claims().filter(is_at_branch).collect();
    claims.sort_unstable();
    for (holder, bank, coins) in claims {
        withdraw(&mut ctx.world, holder, bank, coins);
    }
    postal::pay_out_orders(&mut ctx.world, turn, |owner| {
        matches!(owner, Account::Merchant(_))
    });
}

/// What a group owes a lender while it is on the road.
#[derive(Default)]
struct Dues {
    loan: i64,
    weekly: i64,
    /// Turn and coins of each bill it has to pay itself.
    bills: Vec<(i32, i64)>,
    /// Its coins have to be where the lender finds them, or are not its own to leave.
    in_hand: bool,
}

impl Dues {
    /// What the weeks from `turn` until the one before `arrival` ask for.
    fn on_the_way(&self, turn: i32, arrival: i32) -> i64 {
        let weeks = i64::from(arrival - turn);
        let bills = self.bills.iter().filter(|&&(due, _)| due < arrival);
        self.loan.min(self.weekly * weeks) + bills.map(|&(_, coins)| coins).sum::<i64>()
    }
}

struct Left {
    merchant: usize,
    way: Leave,
    coins: i64,
    from: i32,
    to: i32,
}

/// What the detailed job knows of the bank counters, and what the groups left there this week.
#[derive(Default)]
pub(crate) struct Teller {
    /// Per node: the nation whose trade bank has a branch there, or -1.
    branch: Vec<i32>,
    /// Per node: the nation whose post office is there, or -1.
    office: Vec<i32>,
    /// What waits for each group in the vaults.
    kept: BTreeMap<usize, i64>,
    dues: BTreeMap<usize, Dues>,
    fee_permille: i64,
    left: Vec<Left>,
}

impl Teller {
    pub(super) fn open(ctx: &SimContext) -> Self {
        let world = &ctx.world;
        if world.try_get::<PrivateBanks>().is_none() {
            return Self::default();
        }
        let (nodes, seats) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<NodeBanks>(),
        );
        let places = 0..nodes.count() as i32;
        let mut kept = BTreeMap::new();
        for (holder, _, coins) in world.get::<CustodyTable>().claims() {
            if let Account::Merchant(row) = holder {
                *kept.entry(row as usize).or_default() += coins;
            }
        }
        Self {
            branch: places
                .clone()
                .map(|node| seats.branch_nation(nodes, node))
                .collect(),
            office: places
                .map(|node| postal::office_nation(world, node))
                .collect(),
            kept,
            dues: dues(world, ctx.turn()),
            fee_permille: i64::from(ctx.services.database.config.post_order_fee_permille),
            left: Vec::new(),
        }
    }

    /// Books what the job set aside, in row order. What the post does not take stays in hand.
    pub(super) fn book(mut self, ctx: &mut SimContext) {
        self.left.sort_unstable_by_key(|left| left.merchant);
        for left in self.left {
            ctx.world.get_mut::<AgentTable>().cash[left.merchant] += left.coins;
            let row = left.merchant as i32;
            let holder = Account::Merchant(row);
            match (left.way, merchants_bank(&ctx.world, row)) {
                (Leave::Vault(coins), Some(bank)) => {
                    deposit(&mut ctx.world, holder, bank, coins);
                }
                (Leave::Order(coins), _) => {
                    postal::send_order(ctx, holder, left.from, left.to, coins).ok();
                }
                _ => {}
            }
        }
    }
}

fn dues(world: &WorldState, turn: i32) -> BTreeMap<usize, Dues> {
    let mut dues = BTreeMap::<usize, Dues>::new();
    for (row, &owner) in world.get::<AgentTable>().owner.iter().enumerate() {
        if owner != OWNER_NPC {
            dues.entry(row).or_default().in_hand = true;
        }
    }
    // A delivery is paid from the hands; the row stays until the last one is settled.
    if let Some(contracts) = world.try_get::<ContractTable>() {
        let parties = contracts.seller.iter().chain(&contracts.buyer);
        for &party in parties.filter(|&&party| party < 0) {
            dues.entry(!party as usize).or_default().in_hand = true;
        }
    }
    if let Some(loans) = world.try_get::<NpcLoanTable>() {
        for (l, &borrower) in loans.borrower.iter().enumerate() {
            let Some(row) = merchant_of(borrower).filter(|_| loans.balance[l] > 0) else {
                continue;
            };
            let due = dues.entry(row as usize).or_default();
            due.loan += loans.balance[l];
            due.weekly += loans.weekly_payment[l];
            due.in_hand |= loans.overdue_weeks[l] > 0;
        }
    }
    if let Some(room) = world.try_get::<BillRoom>() {
        for bill in room.secured.iter().filter(|b| b.recourse && b.balance > 0) {
            let Account::Merchant(row) = bill.borrower else {
                continue;
            };
            let due = dues.entry(row as usize).or_default();
            due.bills.push((bill.due, bill.balance));
            due.in_hand |= bill.due < turn;
        }
    }
    dues
}

impl DetailedJob<'_> {
    /// What the group means to do with its coins, before it pays for protection on the way.
    pub(super) fn plan_coins(
        &self,
        a: usize,
        (node, route): (i32, i32),
        laden: bool,
        chance: i64,
    ) -> Leave {
        let Some(road) = self.coins_for_the_road(a, route) else {
            return Leave::Hand;
        };
        let (home, to) = (
            self.p.node_float[u(self.g.home[a])],
            self.p.route_to[u(route)],
        );
        let teller = &self.s.teller;
        let has_office = |node: i32| teller.office.get(u(node)) == Some(&home);
        leave_before_trip(&TripCoins {
            cash: self.s.cash[a],
            road,
            laden,
            branch_here: teller.branch.get(u(node)) == Some(&home),
            inside: self.p.node_float[u(to)] == home,
            post: has_office(node) && has_office(to),
            risk: Fx::from_raw(chance),
            caution: i64::from(self.g.traits.loss_aversion[usize::from(self.g.trait_id[a])]),
            fee_permille: teller.fee_permille,
            loss_permille: Fx::round_shift(self.r.cash_loss_raw * 1_000),
        })
    }

    /// The coins that can pay a road: what the hands lack, the bank pays in the same week as a debt
    /// of the group. Without this one with empty hands would never come to its coins.
    pub(super) fn coins_for_a_fee(&self, a: usize) -> i64 {
        let own = !self.s.intermediation_rows.contains_key(&a);
        let kept = self.s.teller.kept.get(&a).filter(|_| own);
        self.s.cash[a] + kept.copied().unwrap_or(0)
    }

    /// What this takes from the coins robbers may find.
    pub(super) fn coins_left(&self, way: Leave) -> i64 {
        way.coins(self.s.teller.fee_permille)
    }

    /// Sets aside what the group leaves at the bank or sends ahead, before it meets robbers.
    pub(super) fn leave_coins(&mut self, a: usize, (node, route): (i32, i32), way: Leave) {
        let Some(road) = self.coins_for_the_road(a, route) else {
            return;
        };
        let way = way.within(self.s.cash[a] - road, self.s.teller.fee_permille);
        let coins = self.coins_left(way);
        if coins == 0 {
            return;
        }
        self.s.cash[a] -= coins;
        self.s.teller.left.push(Left {
            merchant: a,
            way,
            coins,
            from: node,
            to: self.p.route_to[u(route)],
        });
    }

    /// What a group that decides for itself keeps in hand for the road: nothing for one that has
    /// to keep all.
    fn coins_for_the_road(&self, a: usize, route: i32) -> Option<i64> {
        if self.s.intermediation_rows.contains_key(&a) || self.s.debt_age[a] > 0 {
            return None;
        }
        let turns = self.p.route_turns[u(route)];
        let upkeep = 2 * self.upkeep(a) * i64::from(turns);
        match self.s.teller.dues.get(&a) {
            Some(dues) if dues.in_hand => None,
            Some(dues) => Some(upkeep + dues.on_the_way(self.r.turn, self.r.turn + turns)),
            None => Some(upkeep),
        }
    }
}
