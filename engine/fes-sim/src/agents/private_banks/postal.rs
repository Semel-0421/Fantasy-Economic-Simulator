//! Post offices, postage, money orders and bills payable at the post (Plan 4a Task 5, rules N1 to
//! N5): the income of the postal bank follows the people and the places its post serves.
use super::PrivateBanks;
use crate::agents::columns::{read_list, write_col};
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::{AgentTable, FacilityTable, GroupTable, PlayerState, PurseState};
use crate::context::SimContext;
use crate::economy::HouseholdState;
use crate::stats::{read_account_code, transfer, write_account_code, Account, TransferKind};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

/// Coins handed in at one post office to be paid out at another (`agents.money_orders`, version 1).
/// The postal bank holds them in full until then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoneyOrders {
    /// Who handed the coins in and gets them at `to_node`.
    pub from: Vec<Account>,
    pub to_node: Vec<i32>,
    pub amount: Vec<i64>,
    pub due_turn: Vec<i32>,
    /// Per nation: the coins its postal bank holds for open orders.
    pub transit: Vec<i64>,
}

impl MoneyOrders {
    pub(super) fn new(nations: usize) -> Self {
        Self {
            transit: vec![0; nations],
            ..Self::default()
        }
    }

    /// Every order goes to a place of a nation and to one who could have sent it, and every postal
    /// bank holds its orders' coins.
    pub(super) fn are_full(&self, world: &WorldState) -> bool {
        let mut owed = vec![0i64; world.get::<PrivateBanks>().postal.len()];
        for (row, &amount) in self.amount.iter().enumerate() {
            let nation = nation_at(world, self.to_node[row]);
            if nation < 0 || amount <= 0 || !has_purse_in(world, self.from[row], nation) {
                return false;
            }
            let Some(sum) = owed[nation as usize].checked_add(amount) else {
                return false;
            };
            owed[nation as usize] = sum;
        }
        owed == self.transit
    }
}

impl Component for MoneyOrders {
    fn key(&self) -> &'static str {
        "agents.money_orders"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.transit);
        write_col(w, &self.to_node);
        write_col(w, &self.amount);
        write_col(w, &self.due_turn);
        for &from in &self.from {
            write_account_code(from, w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.transit)?;
        read_list(r, &mut self.to_node)?;
        read_list(r, &mut self.amount)?;
        read_list(r, &mut self.due_turn)?;
        if self.to_node.len() != self.amount.len() || self.due_turn.len() != self.amount.len() {
            return Err(IoError::InvalidLength);
        }
        self.from = (0..self.amount.len())
            .map(|_| read_account_code(r))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
}

/// The nation `node` belongs to, or -1.
pub(crate) fn nation_at(world: &WorldState, node: i32) -> i32 {
    let purses = world.get::<PurseState>();
    let home = usize::try_from(node).ok();
    match home.and_then(|node| purses.node_float.get(node)) {
        Some(&nation) if (nation as usize) < purses.nation_count => nation,
        _ => -1,
    }
}

/// The nation whose post office is at `node`, or -1 where there is none: one is at every place of a
/// nation where people live, villages included (rule N2).
pub(crate) fn office_nation(world: &WorldState, node: i32) -> i32 {
    let nation = nation_at(world, node);
    // Not the account node: nobody lives at a region whose people its core has taken over.
    if nation >= 0 && world.get::<HouseholdState>().population[node as usize] > 0 {
        nation
    } else {
        -1
    }
}

/// Whether `account` is the purse of a customer of the post, in the coins of `nation`.
fn has_purse_in(world: &WorldState, account: Account, nation: i32) -> bool {
    let customer = match account {
        Account::Group(group) => world.get::<PrivateBanks>().nation_of(group) < 0,
        Account::Households(_)
        | Account::Merchant(_)
        | Account::Facility(_)
        | Account::Player(_) => true,
        _ => false,
    };
    if !customer || account.spendable(world).is_none() {
        return false;
    }
    let purses = world.get::<PurseState>();
    let home = purses.node_float[account.node(world) as usize];
    purses.continent_of(home as usize) == purses.continent_of(nation as usize)
}

pub fn has_post_office(world: &WorldState, node: i32) -> bool {
    office_nation(world, node) >= 0
}

/// The postal bank's own money in a nation.
fn postal_capital(world: &WorldState, nation: i32) -> Account {
    Account::Group(world.get::<PrivateBanks>().postal[nation as usize])
}

/// The week's postage of a nation's households, by place. What a place does not owe in whole coins
/// carries over to the next, so that the nation pays for all its people.
fn household_postage(world: &WorldState, per_1000: i64, nation: usize) -> Vec<(Account, i64)> {
    let population = &world.get::<HouseholdState>().population;
    let (mut people, mut asked) = (0, 0);
    let places = world.get::<PurseState>().nation_nodes[nation].iter();
    places
        .map(|&node| {
            people += population[node as usize];
            let due = people * per_1000 / 1000 - asked;
            asked += due;
            (Account::Households(node), due)
        })
        .collect()
}

/// Facilities at work, but for those a bank has seized, and merchant rows, by group.
fn units_by_group(world: &WorldState) -> Vec<i64> {
    let mut units = vec![0; world.get::<GroupTable>().count()];
    let facilities = world.get::<FacilityTable>();
    let working = (0..facilities.count())
        .filter(|&f| facilities.level[f] > 0 && facilities.owner[f] != OWNER_BANK)
        .map(|f| &facilities.group[f]);
    for &group in working.chain(&world.get::<AgentTable>().group) {
        if let Some(count) = units.get_mut(group as usize) {
            *count += 1;
        }
    }
    units
}

/// Every household and every group pays the week's postage to its nation's postal bank, as far as
/// its coins go (rule N3).
pub fn collect_postage(world: &mut WorldState, config: &SimulationConfig) {
    let nations = world.get::<PrivateBanks>().postal.len();
    let per_1000 = i64::from(config.post_postage_per_1000_people);
    let per_unit = i64::from(config.post_postage_per_unit);
    let mut dues = Vec::new();
    for nation in 0..nations {
        let places = household_postage(world, per_1000, nation);
        dues.extend(places.into_iter().map(|(payer, due)| (nation, payer, due)));
    }
    let seats = &world.get::<GroupTable>().node;
    let homes = &world.get::<PurseState>().node_float;
    for (group, units) in units_by_group(world).into_iter().enumerate() {
        let nation = homes[seats[group] as usize] as usize;
        if nation < nations {
            dues.push((nation, Account::Group(group as i32), units * per_unit));
        }
    }
    for (nation, payer, due) in dues.into_iter().filter(|&(_, _, due)| due > 0) {
        let post = postal_capital(world, nation as i32);
        transfer(world, payer, post, due, TransferKind::Fee);
    }
}

/// Why a money order is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderError {
    NoAmount,
    /// No post office at one end, or the same one at both.
    NoPostOffice,
    OtherNation,
    NoFunds,
}

/// The fee on sending or collecting `amount` by post.
fn order_fee(config: &SimulationConfig, amount: i64) -> i64 {
    let fee = i128::from(amount) * i128::from(config.post_order_fee_permille) / 1000;
    fee as i64
}

/// The nation and the fee of a money order `payer` can send (rule N4).
pub(crate) fn check_order(
    ctx: &SimContext,
    payer: Account,
    (from_node, to_node): (i32, i32),
    amount: i64,
) -> Result<(i32, i64), OrderError> {
    let world = &ctx.world;
    if amount <= 0 {
        return Err(OrderError::NoAmount);
    }
    let (nation, other) = (
        office_nation(world, from_node),
        office_nation(world, to_node),
    );
    if nation < 0 || other < 0 || from_node == to_node {
        return Err(OrderError::NoPostOffice);
    }
    if nation != other {
        return Err(OrderError::OtherNation);
    }
    let fee = order_fee(&ctx.services.database.config, amount);
    let held = if has_purse_in(world, payer, nation) {
        payer.spendable(world).unwrap_or(0)
    } else {
        0
    };
    if amount.checked_add(fee).is_none_or(|needed| needed > held) {
        return Err(OrderError::NoFunds);
    }
    Ok((nation, fee))
}

/// Hands `amount` in at one post office, to be paid out at another from next turn on.
pub fn send_order(
    ctx: &mut SimContext,
    payer: Account,
    from_node: i32,
    to_node: i32,
    amount: i64,
) -> Result<(), OrderError> {
    let (nation, fee) = check_order(ctx, payer, (from_node, to_node), amount)?;
    let due_turn = ctx.turn() + 1;
    let world = &mut ctx.world;
    let post = postal_capital(world, nation);
    transfer(world, payer, post, fee, TransferKind::Fee);
    let transit = Account::PostalTransit(world.get::<PrivateBanks>().postal[nation as usize]);
    let held = transfer(world, payer, transit, amount, TransferKind::Deposit);
    assert_eq!(held, amount, "the sender has the coins");
    let orders = world.get_mut::<MoneyOrders>();
    orders.from.push(payer);
    orders.to_node.push(to_node);
    orders.amount.push(amount);
    orders.due_turn.push(due_turn);
    Ok(())
}

/// Whether the one who gets an order can take it at `node`: the player has to be there.
fn is_there(world: &WorldState, owner: Account, node: i32) -> bool {
    let player = world.get::<PlayerState>();
    !matches!(owner, Account::Player(_)) || player.node == node && !player.is_travelling()
}

/// Pays out the orders due, in the order they were sent.
fn pay_out_orders(world: &mut WorldState, turn: i32) {
    let mut row = 0;
    while let Some(&to_node) = world.get::<MoneyOrders>().to_node.get(row) {
        let orders = world.get::<MoneyOrders>();
        let (owner, amount) = (orders.from[row], orders.amount[row]);
        if turn < orders.due_turn[row] || !is_there(world, owner, to_node) {
            row += 1;
            continue;
        }
        let nation = nation_at(world, to_node);
        let transit = Account::PostalTransit(world.get::<PrivateBanks>().postal[nation as usize]);
        let paid = transfer(world, transit, owner, amount, TransferKind::Withdraw);
        assert_eq!(paid, amount, "an order is held in full");
        let orders = world.get_mut::<MoneyOrders>();
        orders.from.remove(row);
        orders.to_node.remove(row);
        orders.amount.remove(row);
        orders.due_turn.remove(row);
    }
}

/// The issuer of a bill payable at the post pays the postal bank for collecting `collected` of it
/// (rule N5). What the issuer did not pay is not the postal bank's to make good.
pub(crate) fn charge_collection(
    world: &mut WorldState,
    config: &SimulationConfig,
    bill: SecuredBill,
    collected: i64,
) {
    let nation = office_nation(world, bill.payable_at);
    if nation >= 0 {
        let post = postal_capital(world, nation);
        let fee = order_fee(config, collected);
        transfer(world, bill.borrower, post, fee, TransferKind::Fee);
    }
}

/// Takes postage and delivers the money orders due.
pub(super) fn step(ctx: &mut SimContext) {
    let turn = ctx.turn();
    collect_postage(&mut ctx.world, &ctx.services.database.config);
    pay_out_orders(&mut ctx.world, turn);
}
