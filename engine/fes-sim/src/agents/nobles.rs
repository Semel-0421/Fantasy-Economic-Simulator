//! Who holds each fief (C# `Nobles.cs`, `agents.nobles`, version 1). The map decides the holders,
//! so only money and contracts are saved.
use super::buildings::wall::count_tax;
use super::columns::read_len;
use super::discontent::collected_at;
use super::local_rule::relief::share_at;
use super::money_ledger::{state_account, transfer_to_nation_wages};
use super::purses::PurseState;
use super::splendour::houses::show_off;
use crate::context::Services;
use crate::economy::house_demand::buy_for_house;
use crate::economy::metals_math::permille_of;
use crate::economy::HouseholdState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, WorldLevel};
use fes_data::SimulationConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleState {
    /// Per node: the purse of the house seated there.
    pub cash: Vec<i64>,
    /// Per vassal: the protection its lord owes for last year's aid.
    pub protection_owed: Vec<i64>,
    /// Per vassal: false for a year after its lord failed to protect it.
    pub contract_holds: Vec<bool>,
    /// Per city: the house that holds it, -1 elsewhere. Derived from the map, not saved.
    pub city_holder: Vec<i32>,
    /// Per node: its lord's node, or -1 when it is no vassal. Derived from the map, not saved.
    pub lord: Vec<i32>,
}

impl NobleState {
    /// Expected household tax of `weeks` at the initial weekly income, using the same shares as
    /// collection.
    /// Company profits and annual aid/protection have no measured history at turn zero.
    pub(crate) fn opening_purses(
        &self,
        nodes: &NodeTable,
        households: &HouseholdState,
        config: &SimulationConfig,
        weeks: i32,
    ) -> Vec<i64> {
        let mut opening = vec![0; nodes.count()];
        for n in 0..nodes.count() {
            let income =
                Fx::mul_int_clamped(households.population[n], households.income_per_head[n]);
            let tax = config.tax_household.mul_int(income);
            for (house, share) in self
                .tax_shares(nodes, config, n as i32, tax)
                .into_iter()
                .filter(|&(house, _)| house >= 0)
            {
                opening[house as usize] += share * i64::from(weeks);
            }
        }
        opening
    }

    pub(crate) fn tax_shares(
        &self,
        nodes: &NodeTable,
        config: &SimulationConfig,
        node: i32,
        amount: i64,
    ) -> [(i32, i64); 3] {
        let nation = nodes.ancestor_at(node, WorldLevel::Nation);
        let mut shares = [(-1, 0); 3];
        if nation >= 0 {
            shares[0] = (nation, config.noble_royal_share.mul_int(amount));
            let city = nodes.ancestor_at(node, WorldLevel::City);
            if city >= 0 {
                shares[1] = (
                    self.city_holder[city as usize],
                    config.noble_city_share.mul_int(amount),
                );
            }
            if nodes.level_of(node) == WorldLevel::Village {
                shares[2] = (node, config.noble_village_share.mul_int(amount));
            }
        }
        shares
    }

    /// Each title gets an equal part of the coins left after the state allotment.
    pub(crate) fn allotted_tax_shares(
        &self,
        nodes: &NodeTable,
        node: i32,
        paid: i64,
        state_permille: i32,
    ) -> [(i32, i64); 3] {
        let nation = nodes.ancestor_at(node, WorldLevel::Nation);
        let mut shares = [(-1, 0); 3];
        if nation < 0 {
            return shares;
        }
        shares[0].0 = nation;
        let city = nodes.ancestor_at(node, WorldLevel::City);
        if city >= 0 {
            shares[1].0 = self.city_holder[city as usize];
        }
        if nodes.level_of(node) == WorldLevel::Village {
            shares[2].0 = node;
        }
        let title_count = shares.iter().filter(|&&(house, _)| house >= 0).count() as i64;
        let state = i64::try_from(i128::from(paid) * i128::from(state_permille) / 1000)
            .expect("tax allotment fits whole coins");
        let balance = paid - state;
        let per_title = balance / title_count;
        let mut remainder = balance % title_count;
        for (_, share) in shares.iter_mut().filter(|(house, _)| *house >= 0) {
            let extra = i64::from(remainder > 0);
            *share = per_title + extra;
            remainder -= extra;
        }
        shares
    }

    pub fn new(nodes: &NodeTable) -> Self {
        let count = nodes.count();
        let mut city_holder = vec![-1i32; count];
        let mut lord = vec![-1i32; count];
        let mut domain_taken = vec![false; count];
        for n in 0..count as i32 {
            if nodes.level_of(n) != WorldLevel::City {
                continue;
            }
            let nation = nodes.ancestor_at(n, WorldLevel::Nation);
            if nation < 0 {
                city_holder[n as usize] = n;
                continue;
            }
            let taken = domain_taken[nation as usize];
            city_holder[n as usize] = if taken { n } else { nation };
            if taken {
                lord[n as usize] = nation;
            }
            domain_taken[nation as usize] = true;
        }
        for n in 0..count as i32 {
            if nodes.level_of(n) != WorldLevel::Village {
                continue;
            }
            let city = nodes.ancestor_at(n, WorldLevel::City);
            lord[n as usize] = if city >= 0 {
                city_holder[city as usize]
            } else {
                nodes.ancestor_at(n, WorldLevel::Nation)
            };
        }
        Self {
            cash: vec![0; count],
            protection_owed: vec![0; count],
            contract_holds: vec![true; count],
            city_holder,
            lord,
        }
    }

    /// The place a house sits in: a king's is the city he holds.
    pub fn seat_of(&self, nodes: &NodeTable, house: i32) -> Option<i32> {
        if nodes.level_of(house) != WorldLevel::Nation {
            return Some(house);
        }
        let seat = self.city_holder.iter().position(|&holder| holder == house);
        seat.map(|city| city as i32)
    }

    /// The house that holds a place, and with it what houses built there; -1 for nobody.
    pub fn house_at(&self, nodes: &NodeTable, place: i32) -> i32 {
        match nodes.level_of(place) {
            WorldLevel::City => self.city_holder[place as usize],
            _ => place,
        }
    }

    /// Every node with a house of its own: a king's city has none.
    pub fn houses<'a>(&'a self, nodes: &'a NodeTable) -> impl Iterator<Item = i32> + 'a {
        (0..self.cash.len() as i32).filter(|&n| match nodes.level_of(n) {
            WorldLevel::City => self.city_holder[n as usize] == n,
            level => matches!(level, WorldLevel::Nation | WorldLevel::Village),
        })
    }
}

impl Component for NobleState {
    fn key(&self) -> &'static str {
        "agents.nobles"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.cash.len() as i32);
        for n in 0..self.cash.len() {
            let _ = w.write_i64(self.cash[n]);
            let _ = w.write_i64(self.protection_owed[n]);
            let _ = w.write_bool(self.contract_holds[n]);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_len(r, self.cash.len())?;
        for n in 0..self.cash.len() {
            self.cash[n] = r.read_i64()?;
            self.protection_owed[n] = r.read_i64()?;
            self.contract_holds[n] = r.read_bool()?;
        }
        Ok(())
    }
}

/// Income tax raised at a node (C# `Nobles.CollectTax`): the royal house takes its share first,
/// then the city's holder and the village's noble; the state's reserve gets the rest. Outside a
/// nation it all goes to the state. They share what a discontent place lets collect of `due`.
pub fn collect_tax(
    world: &mut WorldState,
    services: &Services,
    node: i32,
    payer: Account,
    due: i64,
) -> i64 {
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let config = &services.database.config;
    let amount = collected_at(world, services, node, due);
    let mut rest = amount;
    let (mut paid, mut to_seat) = (0, 0);
    let shares = world
        .get::<NobleState>()
        .tax_shares(nodes, config, node, amount);
    // The house of the place itself may forgo a part of its share; nobody else gets less.
    let seat = seat_share(nodes, node);
    for (i, (house, share)) in shares.into_iter().enumerate() {
        if house >= 0 {
            let due = if i == seat {
                share_at(world, &config.dispositions, node, share)
            } else {
                share
            };
            let got = transfer(world, payer, Account::Noble(house), due, TransferKind::Tax);
            to_seat += if i == seat { got } else { 0 };
            paid += got;
            rest -= share;
        }
    }
    let state = state_account(nodes, banks, node);
    let to_state = transfer(world, payer, state, rest, TransferKind::Tax);
    count_tax(world, node, to_state, to_seat);
    paid + to_state
}

/// Which of the shares of a tax goes to the house of the place itself.
pub(crate) fn seat_share(nodes: &NodeTable, node: i32) -> usize {
    1 + usize::from(nodes.level_of(node) == WorldLevel::Village)
}

pub(crate) fn collect_allotted_tax(
    world: &mut WorldState,
    services: &Services,
    node: i32,
    payer: Account,
    due: i64,
    state_permille: i32,
) -> i64 {
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let amount = collected_at(world, services, node, due);
    let shares = world
        .get::<NobleState>()
        .allotted_tax_shares(nodes, node, amount, state_permille);
    let state = amount - shares.iter().map(|(_, share)| *share).sum::<i64>();
    let treasury = state_account(nodes, banks, node);
    let to_state = transfer(world, payer, treasury, state, TransferKind::Tax);
    let mut to_houses = [0; 3];
    for (got, (house, share)) in to_houses.iter_mut().zip(shares) {
        if share > 0 {
            *got = transfer(
                world,
                payer,
                Account::Noble(house),
                share,
                TransferKind::Tax,
            );
        }
    }
    count_tax(world, node, to_state, to_houses[seat_share(nodes, node)]);
    to_state + to_houses.iter().sum::<i64>()
}

/// A lord failed to pay the protection owed, so the vassal withholds aid for a year (C#
/// `NobleContractBroken`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NobleContractBroken {
    pub vassal: i32,
    pub lord: i32,
    pub turn: i32,
}

/// C# `FinanceOrder.Nobles`.
pub const ORDER: i32 = crate::pipeline::sim_order::LATE + 16;

/// `agents.nobles` (C# `NobleSystem`, DEC-076): each week a house spends a share of its purse on
/// goods for itself and on the wages of its fief's people; each year lords pay protection, then
/// vassals pay aid, villages first.
pub struct NobleSystem;

impl crate::pipeline::System for NobleSystem {
    fn id(&self) -> &'static str {
        "agents.nobles"
    }

    fn phase(&self) -> crate::pipeline::SimPhase {
        crate::pipeline::SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(
        &mut self,
        ctx: &mut crate::context::SimContext,
    ) -> Result<(), crate::error::SimError> {
        let config = &ctx.services.database.config;
        let nodes = ctx.services.get::<NodeTable>();
        let count = nodes.count();
        if ctx.clock().is_new_year() && ctx.turn() > 0 {
            let turn = ctx.turn();
            for n in 0..count {
                protect(&mut ctx.world, &mut ctx.events, n, turn);
            }
            // Nodes are sorted by level, so this walks villages first.
            for n in (0..count).rev() {
                pay_aid(&mut ctx.world, config, n);
            }
        }
        for n in 0..count {
            let state = ctx.world.get::<NobleState>();
            let spent = config.noble_spend_share.mul_int(state.cash[n].max(0));
            if spent <= 0 {
                continue;
            }
            let goods = permille_of(spent, config.dispositions.goods_permille);
            buy_for_house(&mut ctx.world, &ctx.services, n as i32, goods);
            let wages = spent - goods;
            let purses = ctx.world.get::<PurseState>();
            let nation = if nodes.level_of(n as i32) == WorldLevel::Nation {
                purses.node_float[n]
            } else {
                -1
            };
            if nation >= 0 && (nation as usize) < purses.nation_count {
                transfer_to_nation_wages(
                    &mut ctx.world,
                    nodes,
                    config,
                    nation,
                    Account::Noble(n as i32),
                    wages,
                    TransferKind::Wage,
                );
            } else {
                transfer(
                    &mut ctx.world,
                    Account::Noble(n as i32),
                    Account::Households(n as i32),
                    wages,
                    TransferKind::Wage,
                );
            }
            show_off(&mut ctx.world, &ctx.services, n as i32, spent);
        }
        Ok(())
    }
}

fn protect(world: &mut WorldState, events: &mut crate::events::EventBus, vassal: usize, turn: i32) {
    let state = world.get::<NobleState>();
    let lord = state.lord[vassal];
    if lord < 0 {
        return;
    }
    let owed = state.protection_owed[vassal];
    let paid = transfer(
        world,
        Account::Noble(lord),
        Account::Households(vassal as i32),
        owed,
        TransferKind::Transfer,
    );
    let state = world.get_mut::<NobleState>();
    state.protection_owed[vassal] = 0;
    state.contract_holds[vassal] = paid >= owed;
    if paid < owed {
        events.publish(NobleContractBroken {
            vassal: vassal as i32,
            lord,
            turn,
        });
    }
}

fn pay_aid(world: &mut WorldState, config: &SimulationConfig, vassal: usize) {
    let state = world.get::<NobleState>();
    let lord = state.lord[vassal];
    if lord < 0 || !state.contract_holds[vassal] {
        return;
    }
    let aid = config.noble_aid_share.mul_int(state.cash[vassal].max(0));
    let paid = transfer(
        world,
        Account::Noble(vassal as i32),
        Account::Noble(lord),
        aid,
        TransferKind::Transfer,
    );
    world.get_mut::<NobleState>().protection_owed[vassal] =
        config.noble_protection_share.mul_int(paid);
}

/// The node whose house pays for the town at `node` (economy-flow spec 6.2): the house seated
/// there, else the nearest lord up the chain whose purse holds coins. A city's house is its holder
/// (the royal house for the capital); a village's is its own noble. `None` when none has money.
pub fn fief_purse(nobles: &NobleState, node: i32) -> Option<i32> {
    let n = node as usize;
    let mut house = match nobles.city_holder.get(n) {
        Some(&holder) if holder >= 0 => holder,
        _ => node,
    };
    // The chain is a few links long; the bound only guards a map with a cycle.
    for _ in 0..nobles.cash.len() {
        if nobles.cash[house as usize] > 0 {
            return Some(house);
        }
        house = nobles.lord[house as usize];
        if house < 0 {
            return None;
        }
    }
    None
}
