//! The method a new workshop starts on (era change N1, M5): one that is founded, or a row that
//! becomes another type. The first method of a type asks for nothing. A later one asks for its
//! machines and for room at the place, and counts there as a change.
use super::change::changes_at;
use crate::agents::production::first_costs::FirstCosts;
use crate::agents::production::seed::SeedSite;
use crate::agents::recipe_profit::Terms;
use crate::agents::research::{terms_of, usable, Dues};
use crate::agents::FacilityTable;
use crate::clock::SimClock;
use crate::context::Services;
use crate::economy::mining_rights::Founder;
use crate::world::{NodeBanks, WorldState};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};
use std::cmp::Reverse;

/// A workshop that is not open yet.
#[derive(Clone, Copy)]
pub(crate) struct NewWorkshop<'a> {
    pub def: &'a FacilityDef,
    pub node: i32,
    /// The row that becomes it; none when it is founded.
    pub row: Option<usize>,
    founder: Founder,
    world: &'a WorldState,
    db: &'a GameDatabase,
    services: &'a Services,
}

/// A method it could start on, what it buys for that before its first week and what it then earns
/// a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Start {
    pub method: Method,
    pub first: FirstCosts,
    pub gain: i64,
}

impl<'a> NewWorkshop<'a> {
    pub fn founded(
        (world, db, services): (&'a WorldState, &'a GameDatabase, &'a Services),
        def: &'a FacilityDef,
        node: i32,
        founder: Founder,
    ) -> Self {
        Self {
            def,
            node,
            row: None,
            founder,
            world,
            db,
            services,
        }
    }

    /// Row `f` as a workshop of type `def`, for its owner.
    pub fn changed(
        (world, db, services): (&'a WorldState, &'a GameDatabase, &'a Services),
        def: &'a FacilityDef,
        f: usize,
    ) -> Self {
        let facilities = world.get::<FacilityTable>();
        Self {
            def,
            node: facilities.node[f],
            row: Some(f),
            founder: Founder::Group(facilities.group[f]),
            world,
            db,
            services,
        }
    }

    fn nation(&self) -> i32 {
        let banks = self.services.get::<NodeBanks>();
        banks.nation_of(self.services.get(), self.node)
    }

    /// The methods its founder may use there, oldest first.
    pub fn methods(&self) -> Vec<Method> {
        let (group, nation) = (self.founder.group(), self.nation());
        let open = usable(self.world, self.db, self.def, group, nation);
        open.into_iter().map(|(method, _)| method).collect()
    }

    /// What its founder counts on by `method`.
    pub fn terms(&self, method: Method) -> Terms {
        let owner = (self.founder.group(), self.nation());
        terms_of(Dues::of(self.world, self.db, (self.def, method.era), owner))
    }

    /// What it buys for `method` before its first week; `None` when that is not to be had.
    pub fn first_costs(&self, method: Method) -> Option<FirstCosts> {
        if !self.has_room(method) {
            return None;
        }
        let (site, reads) = (self.site(method), (self.db, self.services));
        let first = FirstCosts::quote(self.world, reads, site, method, self.founder)?;
        // Coins on a cash below nothing (a loaded save) would buy no seed and no right.
        let owes = |f: usize| self.world.get::<FacilityTable>().cash[f] < 0;
        let is_lost = first.seed + first.fee > 0 && self.row.is_some_and(owes);
        (!is_lost).then_some(first)
    }

    /// Its machines alone, for an owner who leaves the seed and the right to the workshop.
    pub fn machines(&self, method: Method) -> Option<FirstCosts> {
        let (site, reads) = (self.site(method), (self.db, self.services));
        let machines = || FirstCosts::machines(self.world, reads, site, method);
        self.has_room(method).then(machines)?
    }

    /// What the state builds with its own money: the newest method open to it if all of it `pays`,
    /// else the first of the type.
    pub fn of_state(
        &self,
        pays: impl Fn(Method, FirstCosts) -> bool,
    ) -> Option<(Method, FirstCosts)> {
        let methods = self.methods();
        let newest = methods.last().filter(|method| is_late(self.def, **method));
        let first = methods.first().filter(|m| !is_late(self.def, **m));
        newest.into_iter().chain(first).find_map(|&method| {
            let costs = self.first_costs(method)?;
            pays(method, costs).then_some((method, costs))
        })
    }

    fn site(&self, method: Method) -> SeedSite {
        let (world, def) = (self.world, self.def.index);
        match self.row {
            Some(f) => SeedSite::of(world, f, def, method.era),
            None => SeedSite::new_at(world, self.node, def, method.era),
        }
    }

    fn has_room(&self, method: Method) -> bool {
        let (facilities, turn) = (self.world.get(), self.world.get::<SimClock>().turn);
        !is_late(self.def, method)
            || changes_at(facilities, self.node, turn) < self.db.config.eras.changes_per_place
    }
}

/// The start an owner takes of those that pass its conditions: what earns most a week, then what
/// costs least, then the older method.
pub(crate) fn best_start(starts: impl IntoIterator<Item = Start>) -> Option<Start> {
    let order = |start: &Start| (Reverse(start.gain), start.first.total(), start.method.era);
    starts.into_iter().min_by_key(order)
}

/// Whether a method is newer than the type's first.
pub(crate) fn is_late(def: &FacilityDef, method: Method) -> bool {
    method.era > def.methods[0].era
}

/// The `method_turn` of a workshop that opens with `method` in week `turn`.
pub(crate) fn method_turn(def: &FacilityDef, method: Method, turn: i32) -> i32 {
    if is_late(def, method) {
        turn
    } else {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_start_earns_most_then_costs_least_then_is_older() {
        let start = |era: u8, gain: i64, seed: i64| Start {
            method: Method { era, recipe: 0 },
            first: FirstCosts {
                seed,
                ..FirstCosts::default()
            },
            gain,
        };
        let best = |starts: &[Start]| best_start(starts.iter().copied()).map(|s| s.method.era);
        assert_eq!(best(&[start(1, 5, 0), start(2, 6, 90)]), Some(2));
        assert_eq!(best(&[start(1, 6, 91), start(2, 6, 90)]), Some(2));
        assert_eq!(best(&[start(2, 6, 90), start(1, 6, 90)]), Some(1));
        assert_eq!(best(&[]), None);
    }
}
