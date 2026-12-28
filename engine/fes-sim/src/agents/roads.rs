//! `agents.roads` (C# `RoadSystem`, `Agents/Roads.cs`, DEC-054): finishes roads under construction
//! and charges each paved route's upkeep to its maintainer; unpaid roads decay and are lost at zero.
//! Where the tiles hold the roads a stretch takes the place of a route (tile territory, spec 7.3).
use super::banks::BankState;
use super::player::PlayerState;
use super::NobleState;
use crate::agents::banks::pay_from_deposit;
use crate::context::SimContext;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::macro_accounts::record::{PublicWageMarks, PublicWageSource};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::roads::{MAX_CONDITION, NO_OWNER, PLAYER_OWNER};
use crate::world::{
    NodeBanks, NodeTable, RoadState, RouteTable, TileRoads, TileWorks, Work, WorkHolder, WorldState,
};
use fes_core::WorldLevel;

/// C# `FinanceOrder.Roads`.
pub const ORDER: i32 = sim_order::LATE;

/// A road under construction was finished (C# `RoadBuilt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RoadBuilt {
    pub from: i32,
    pub to: i32,
    pub turn: i32,
}

/// A road decayed to nothing because nobody paid its upkeep (C# `RoadLost`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RoadLost {
    pub from: i32,
    pub to: i32,
    pub turn: i32,
}

/// `agents.roads`.
pub struct RoadSystem;

impl System for RoadSystem {
    fn id(&self) -> &'static str {
        "agents.roads"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    /// Roads to the core towns are kept first (DEC-104).
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let turn = ctx.turn();
        let mut k = Keeper {
            world: &mut ctx.world,
            events: &mut ctx.events,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
            routes: ctx.services.get::<RouteTable>(),
            upkeep: ctx.services.database.config.road_upkeep,
            decay: ctx.services.database.config.road_decay_permille,
            turn,
        };
        let on_tiles = k.routes.on_tiles();
        if on_tiles {
            k.finish_works();
        }
        for seats in [true, false] {
            if on_tiles {
                k.keep_stretches(seats);
            } else {
                k.keep_routes(seats);
            }
        }
        Ok(())
    }
}

struct Keeper<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    routes: &'a RouteTable,
    upkeep: i64,
    decay: i32,
    turn: i32,
}

impl Keeper<'_> {
    fn leads_to_seat(&self, from: i32, to: i32) -> bool {
        self.nodes.is_seat(from) || self.nodes.is_seat(to)
    }

    /// The states finish their own works in `agents.state_projects`, houses their farms in
    /// `agents.local_rule`.
    fn finish_works(&mut self) {
        let turn = self.turn;
        let (works, roads) = self.world.get2_mut::<TileWorks, TileRoads>();
        let is_due = |work: &Work| {
            let is_private = matches!(work.holder, WorkHolder::Player | WorkHolder::House(_));
            is_private && work.kind.is_on_road() && work.is_ready(turn)
        };
        while let Some(at) = works.find_begun(is_due) {
            let (from, to) = (works.get(at).from, works.get(at).to);
            works.finish(at, roads);
            self.events.publish(RoadBuilt { from, to, turn });
        }
    }

    /// Upkeep of the stretches that lead to a core town, or of the others.
    fn keep_stretches(&mut self, seats: bool) {
        let mut at = 0;
        while at < self.world.get::<TileWorks>().count() {
            let work = self.world.get::<TileWorks>().get(at);
            let (from, holder) = (work.from, work.holder);
            let is_due = work.is_stretch()
                && work.finished_by < self.turn
                && self.leads_to_seat(from, work.to) == seats;
            let is_paid = |step: &mut Self| match holder {
                WorkHolder::Nobody => false,
                WorkHolder::House(house) => step.pay_of_house(house, from),
                holder => step.pay_upkeep(holder.code(), from),
            };
            let is_kept = !is_due || is_paid(self) || !self.wears_out(at);
            // A lost stretch leaves its place to the next one.
            at += usize::from(is_kept);
        }
    }

    /// A week without upkeep; whether the stretch is lost.
    fn wears_out(&mut self, at: usize) -> bool {
        let (works, roads) = self.world.get2_mut::<TileWorks, TileRoads>();
        let Some(lost) = works.decay(at, self.decay, roads) else {
            return false;
        };
        let (from, to, turn) = (lost.from, lost.to, self.turn);
        self.events.publish(RoadLost { from, to, turn });
        true
    }

    fn keep_routes(&mut self, seats: bool) {
        for r in 0..self.routes.count() {
            if self.leads_to_seat(self.routes.from[r], self.routes.to[r]) == seats {
                self.step_road(r);
            }
        }
    }

    fn step_road(&mut self, r: usize) {
        let turn = self.turn;
        let (from, to) = (self.routes.from[r], self.routes.to[r]);
        let roads = self.world.get_mut::<RoadState>();
        if roads.build_done_turn[r] >= 0 && turn >= roads.build_done_turn[r] {
            roads.build_done_turn[r] = -1;
            roads.condition[r] = MAX_CONDITION;
            roads.owner[r] = PLAYER_OWNER;
            self.events.publish(RoadBuilt { from, to, turn });
            return;
        }
        let owner = roads.owner[r];
        if !roads.is_paved(r) || owner == NO_OWNER || self.pay_upkeep(owner, from) {
            return;
        }
        let roads = self.world.get_mut::<RoadState>();
        roads.condition[r] -= self.decay;
        if roads.condition[r] > 0 {
            return;
        }
        roads.condition[r] = 0;
        roads.owner[r] = NO_OWNER;
        self.events.publish(RoadLost { from, to, turn });
    }

    /// G5: a duty, so the house pays it from its keep as well.
    fn pay_of_house(&mut self, house: i32, from: i32) -> bool {
        let (payer, payee) = (Account::Noble(house), Account::Households(from));
        let holds = self.world.get::<NobleState>().cash[house as usize] >= self.upkeep;
        holds && transfer(self.world, payer, payee, self.upkeep, TransferKind::Wage) == self.upkeep
    }

    /// Upkeep is wages where the road starts (DEC-061).
    fn pay_upkeep(&mut self, owner: i32, from: i32) -> bool {
        let upkeep = self.upkeep;
        let bank = self.world.get::<BankState>();
        let payee = Account::Households(from);
        if owner >= 0 {
            if bank.spendable(owner as usize) < upkeep {
                return false;
            }
            let payer = Account::BankReserve(owner);
            return PublicWageMarks::pay(self.world, PublicWageSource::Roads, |world| {
                transfer(world, payer, payee, upkeep, TransferKind::Wage)
            }) == upkeep;
        }
        let continent = self.nodes.continent[from as usize] as usize;
        let payer = Account::Player(continent as i32);
        let nation_node = self.nodes.ancestor_at(from, WorldLevel::Nation);
        if nation_node >= 0 {
            let nation = self.banks.nation_index(self.nodes, nation_node) as usize;
            if bank.player_deposit[nation] >= upkeep {
                let kind = TransferKind::Withdraw;
                let withdrawn = pay_from_deposit(self.world, nation as i32, payer, upkeep, kind);
                return transfer(self.world, payer, payee, withdrawn, TransferKind::Wage) == upkeep;
            }
        }
        let player = self.world.get::<PlayerState>();
        if player.coins[continent] < upkeep {
            return false;
        }
        transfer(self.world, payer, payee, upkeep, TransferKind::Wage) == upkeep
    }
}

#[cfg(test)]
#[path = "roads_tile_tests.rs"]
mod tile_tests;
