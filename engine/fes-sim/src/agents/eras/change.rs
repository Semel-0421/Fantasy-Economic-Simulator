//! A workshop takes up another method of its type (era change M3 to M5, M7, M8).
use crate::agents::facilities::closing::is_leaving;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::finance::IncomeTaxState;
use crate::agents::input_store::{consign_unused_store, InputStore};
use crate::agents::investment::{output_scale, repurpose_cost};
use crate::agents::production::bankruptcy::has_open_commitments;
use crate::agents::production::machines::Machines;
use crate::agents::production::seed::{Basket, SeedTaken};
use crate::agents::recipe_profit::enough_of;
use crate::agents::requests::settle::withdraw_facility;
use crate::agents::research::{usable, Offer, Research};
use crate::agents::FacilityTable;
use crate::clock::{SimClock, WEEKS_PER_YEAR};
use crate::context::{Services, SimContext};
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, WorldState};
use fes_core::GoodId;
use fes_data::config::EraRules;
use fes_data::defs::{Method, RecipeDef};

/// What a change of method moves.
pub struct EraCtx<'a> {
    pub world: &'a mut WorldState,
    pub events: &'a mut EventBus,
    pub services: &'a Services,
}

impl<'a> EraCtx<'a> {
    pub fn of(ctx: &'a mut SimContext) -> Self {
        Self {
            world: &mut ctx.world,
            events: &mut ctx.events,
            services: &ctx.services,
        }
    }
}

/// A workshop runs another method from next week on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MethodChanged {
    pub facility: i32,
    /// The era of the method.
    pub method: u8,
}

/// Why a workshop cannot take up a method now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum NoChange {
    Closed,
    SameMethod,
    NotOpen(Shut),
    /// It changed less than `era.change_rest_years` ago.
    Resting {
        until: i32,
    },
    /// `era.changes_per_place` workshops of the place changed in the last 52 weeks.
    PlaceFull,
    /// It closes, is seized, or its bills, deliveries or storage fees are open.
    Busy,
    /// The shelves in reach lack `missing` of the `units` machines.
    NoMachines {
        good: GoodId,
        units: i64,
        missing: i64,
    },
}

/// Why a method is not open to an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Shut {
    /// Its node is not finished in the nation, or its type has no such method.
    NotFinished,
    /// Another keeps the right to its node.
    Kept,
}

/// A change of method and what it costs at the moment of its quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MethodChange {
    pub facility: usize,
    pub to: Method,
    /// Half a building a level, paid to the builders of the place.
    pub works: i64,
    /// What it builds in, and its coins with the road.
    pub machines: Option<(Machines, i64)>,
    /// The use of the method, where it is bought abroad with the change.
    pub entry: Option<Offer>,
}

impl MethodChange {
    /// What workshop `f` would pay to take up the method of the era `to` now, or why it cannot.
    /// A read of the world, no more.
    pub fn quote(
        world: &WorldState,
        services: &Services,
        f: usize,
        to: u8,
    ) -> Result<Self, NoChange> {
        Self::quote_with(world, services, (f, to), None)
    }

    /// `quote` for an owner who buys the use of the method from `entry`, if any.
    pub(crate) fn quote_with(
        world: &WorldState,
        services: &Services,
        (f, to): (usize, u8),
        entry: Option<Offer>,
    ) -> Result<Self, NoChange> {
        let (db, facilities) = (&services.database, world.get::<FacilityTable>());
        let (node, level, from) = (
            facilities.node[f],
            facilities.level[f],
            facilities.method[f],
        );
        if level == 0 {
            return Err(NoChange::Closed);
        }
        if to == from {
            return Err(NoChange::SameMethod);
        }
        let def = &db.facilities[facilities.def_index[f] as usize];
        let to = match entry {
            Some(_) => def.method(to),
            None => open_method(world, services, f, to).map_err(NoChange::NotOpen)?,
        };
        if to.era > from || !has_failed_input(world, services, f) {
            check_time(world, &db.config.eras, f)?;
        }
        if is_tied_up(world, f) {
            return Err(NoChange::Busy);
        }
        let price = |machines: Machines| match machines.quote(world, services, (f, node)) {
            Ok(coins) => Ok((machines, coins)),
            Err(missing) => Err(NoChange::NoMachines {
                good: machines.good,
                units: machines.units,
                missing,
            }),
        };
        let machines = Machines::needed(db, def, to, Some(from), level);
        Ok(Self {
            facility: f,
            to,
            works: repurpose_cost(def, &db.config) * i64::from(level),
            machines: machines.map(price).transpose()?,
            entry,
        })
    }

    pub fn total(&self) -> i64 {
        let machines = self.machines.map_or(0, |(_, coins)| coins);
        self.works + machines + self.entry_cost()
    }

    fn entry_cost(&self) -> i64 {
        self.entry.map_or(0, |offer| offer.cost)
    }

    /// Pays and changes, from the coins of `payer`, which holds `total`; the coins paid. The
    /// level, the quality and a standing crop stay. The use of a method is its owner's and no part
    /// of the building.
    pub fn carry_out(self, ctx: &mut EraCtx, payer: Account) -> i64 {
        let (f, row) = (self.facility, Account::Facility(self.facility as i32));
        let EraCtx {
            world,
            events,
            services,
        } = ctx;
        if let Some(offer) = self.entry {
            let is_bought =
                matches!(payer, Account::Group(group) if offer.buy(world, services, group));
            assert!(is_bought, "the exchange changes what was quoted");
        }
        let turn = world.get::<SimClock>().turn;
        let builders = Account::Households(world.get::<FacilityTable>().node[f]);
        let mut paid = transfer(
            world,
            payer,
            builders,
            self.works,
            TransferKind::Construction,
        );
        if let Some((machines, coins)) = self.machines {
            transfer(world, payer, row, coins, TransferKind::Seeding);
            paid += machines.buy(world, services, f);
        }
        let building = self.total() - self.entry_cost();
        assert_eq!(paid, building, "the payer holds what was quoted");
        world.facility_basis.add(f, turn, paid);
        if payer == row {
            // Its own coins became a part of the building: no loss of its year.
            let books = world.get_mut::<IncomeTaxState>();
            books.move_facility_capital(f, -paid);
        }
        let facilities = world.get_mut::<FacilityTable>();
        facilities.set_method(f, self.to.era, turn);
        consign_unused_store(world, &services.database, services.get(), f);
        withdraw_facility(world, events, turn, f);
        events.publish(MethodChanged {
            facility: f as i32,
            method: self.to.era,
        });
        self.total()
    }
}

/// The method of the era `to` of the type of workshop `f`, when its owner may use it there.
fn open_method(world: &WorldState, services: &Services, f: usize, to: u8) -> Result<Method, Shut> {
    let (db, facilities) = (&services.database, world.get::<FacilityTable>());
    let def = &db.facilities[facilities.def_index[f] as usize];
    let banks = services.get::<NodeBanks>();
    let nation = banks.nation_of(services.get(), facilities.node[f]);
    let open = usable(world, db, def, facilities.group[f], nation);
    let mut methods = open.into_iter().map(|(method, _)| method);
    methods.find(|method| method.era == to).ok_or_else(|| {
        let tree = &world.get::<Research>().tree;
        let is_finished = |tech| tree.finished(nation, tech);
        let has_method = def.methods.iter().any(|method| method.era == to);
        if has_method && db.tech(def, to).is_some_and(is_finished) {
            Shut::Kept
        } else {
            Shut::NotFinished
        }
    })
}

/// Whether an input that workshop `f` cannot run without has failed. Its method then earns nothing,
/// and a way back to an older one waits for nothing.
pub(crate) fn has_failed_input(world: &WorldState, services: &Services, f: usize) -> bool {
    let facilities = world.get::<FacilityTable>();
    let recipe = facilities.recipe_of(&services.database, f);
    !has_inputs_for(world, services, (f, facilities.level[f]), recipe)
}

/// Whether workshop `f` at `level` could run `recipe` for some weeks: its own store and the shelves
/// it buys from hold enough, in any grade, of all but the aid (decision 12).
pub(crate) fn has_inputs_for(
    world: &WorldState,
    services: &Services,
    (f, level): (usize, i32),
    recipe: &RecipeDef,
) -> bool {
    let scale = output_scale(level, &services.database.config);
    let (store, node) = (
        world.get::<InputStore>(),
        world.get::<FacilityTable>().node[f],
    );
    let promised = SeedTaken::new();
    let mut basket = Basket::new(world, services, (f, node), &promised);
    recipe.inputs.iter().all(|line| {
        let held = store.held_in_any_grade(f, line.good.0);
        let need = enough_of(recipe, line, scale) - held;
        basket.add(line.good, need.max(0)) == 0
    })
}

/// The rest between two changes of one workshop, then the room at its place.
fn check_time(world: &WorldState, rules: &EraRules, f: usize) -> Result<(), NoChange> {
    let (facilities, turn) = (world.get::<FacilityTable>(), world.get::<SimClock>().turn);
    let changed = facilities.method_turn[f];
    let until = changed + rules.change_rest_years * WEEKS_PER_YEAR;
    if changed >= 0 && turn < until {
        return Err(NoChange::Resting { until });
    }
    if changes_at(facilities, facilities.node[f], turn) >= rules.changes_per_place {
        return Err(NoChange::PlaceFull);
    }
    Ok(())
}

/// The workshops of a node that changed their method in the last 52 weeks.
pub(crate) fn changes_at(facilities: &FacilityTable, node: i32, turn: i32) -> i32 {
    let rows = facilities.node.iter().zip(&facilities.method_turn);
    let recent = rows
        .filter(|&(&at, &changed)| at == node && changed >= 0 && turn - changed < WEEKS_PER_YEAR);
    recent.count() as i32
}

/// Whether workshop `f` closes or is seized, or has bills, deliveries or storage fees open.
fn is_tied_up(world: &WorldState, f: usize) -> bool {
    world.get::<FacilityTable>().owner[f] == OWNER_BANK
        || is_leaving(world, f)
        || has_open_commitments(world, f as i32)
        || !world
            .get::<MarketStore>()
            .can_transfer_facility_title(f as i32)
}

#[cfg(test)]
mod tests;
