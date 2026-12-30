//! `agents.roads` (C# `RoadSystem`, `Agents/Roads.cs`, DEC-054): finishes roads under construction
//! and charges each paved route's upkeep to its maintainer; unpaid roads decay and are lost at zero.
//! Where the tiles hold the roads a stretch takes the place of a route (tile territory, spec 7.3).
//! The buildings of the places are kept after them (building race design BM5).
use super::banks::BankState;
use super::buildings::{upkeep_week, BuildingFinished, BuildingLost, BuildingState};
use super::player::PlayerState;
use super::NobleState;
use crate::agents::banks::pay_from_deposit;
use crate::context::{Services, SimContext};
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
            services: &ctx.services,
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
        if on_tiles {
            k.keep_buildings();
        }
        Ok(())
    }
}

struct Keeper<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    services: &'a Services,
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
            let is_here = work.kind.is_on_road() || work.kind.is_building();
            is_private && is_here && work.is_ready(turn)
        };
        while let Some(at) = works.find_begun(is_due) {
            let (kind, from, to) = {
                let work = works.get(at);
                (work.kind, work.from, work.to)
            };
            works.finish(at, roads);
            if kind.is_building() {
                let (kind, place) = (kind as u8, from);
                self.events.publish(BuildingFinished { kind, place, turn });
            } else {
                self.events.publish(RoadBuilt { from, to, turn });
            }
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
                WorkHolder::House(house) => step.pay_of_house(house, from, step.upkeep),
                holder => step.pay_upkeep(holder.code(), from, step.upkeep),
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

    /// The oldest level is paid first (K-n), by the state that built it or by the house that holds
    /// the place (BM6). A week without upkeep takes from its condition what a paid one gives back.
    fn keep_buildings(&mut self) {
        let works = (0..).zip(self.world.get::<TileWorks>().iter());
        let due = works.filter(|(_, work)| work.is_standing() && work.finished_by < self.turn);
        let mut due: Vec<(i32, usize)> = due.map(|(at, work)| (work.finished_by, at)).collect();
        due.sort_unstable();
        for (_, at) in due {
            let by = if self.keep_building(at) {
                self.decay
            } else {
                -self.decay
            };
            self.world.get_mut::<TileWorks>().weather(at, by);
        }
        for lost in self.world.get_mut::<TileWorks>().clear_ruins() {
            let (kind, place, turn) = (lost.kind as u8, lost.from, self.turn);
            self.events.publish(BuildingLost { kind, place, turn });
        }
    }

    /// Whether the week's upkeep of a building was paid, as wages to its place.
    fn keep_building(&mut self, at: usize) -> bool {
        let work = self.world.get::<TileWorks>().get(at);
        let (place, holder) = (work.from, work.holder);
        let db = &self.services.database;
        let price = db.buildings.get(work.kind.key()).price;
        let coins = upkeep_week(price, db.config.buildings.building_upkeep_permille);
        let is_paid = match holder {
            WorkHolder::House(_) => {
                let house = self.world.get::<NobleState>().house_at(self.nodes, place);
                house >= 0 && self.pay_of_house(house, place, coins)
            }
            holder => self.pay_upkeep(holder.code(), place, coins),
        };
        if is_paid {
            self.world.get_mut::<BuildingState>().wages_week[place as usize] += coins;
        }
        is_paid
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
        if !roads.is_paved(r) || owner == NO_OWNER || self.pay_upkeep(owner, from, self.upkeep) {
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
    fn pay_of_house(&mut self, house: i32, from: i32, upkeep: i64) -> bool {
        let (payer, payee) = (Account::Noble(house), Account::Households(from));
        let holds = self.world.get::<NobleState>().cash[house as usize] >= upkeep;
        holds && transfer(self.world, payer, payee, upkeep, TransferKind::Wage) == upkeep
    }

    /// Upkeep is wages where the road starts (DEC-061) or the building stands.
    fn pay_upkeep(&mut self, owner: i32, from: i32, upkeep: i64) -> bool {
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
