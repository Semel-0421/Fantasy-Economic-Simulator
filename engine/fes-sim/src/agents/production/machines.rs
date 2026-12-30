//! The machines a workshop builds in when it takes up the method of a later era (era change M3,
//! M4): bought like seed, from the shelves in reach, and used up.
use super::lines::input_sources;
use super::seed::{with_job, Basket, SeedTaken};
use crate::agents::FacilityTable;
use crate::context::Services;
use crate::world::WorldState;
use fes_core::GoodId;
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};

/// `units` of a machine, in any grade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machines {
    pub good: GoodId,
    pub units: i64,
}

impl Machines {
    /// What a workshop of type `def` at `level` builds in for the method `to` when it runs that of
    /// the era `from`, or is founded. The first method of a type and a way back need nothing, and
    /// who makes the machine by that method starts with its own.
    pub fn needed(
        db: &GameDatabase,
        def: &FacilityDef,
        to: Method,
        from: Option<u8>,
        level: i32,
    ) -> Option<Self> {
        let is_back = from.is_some_and(|from| to.era < from);
        if is_back || to.era == def.methods[0].era {
            return None;
        }
        let (good, each) = db.machine_need(to.era)?;
        let mut makes = db.recipes[to.recipe].outputs.iter();
        let is_maker = makes.any(|line| line.good.base_index() == good.base_index());
        (!is_maker).then_some(Self {
            good,
            units: each * i64::from(level),
        })
    }

    /// The coins `buyer`, a facility at a node, pays for them now with the road, or the units
    /// that the shelves in reach lack.
    pub fn quote(
        self,
        world: &WorldState,
        services: &Services,
        buyer: (usize, i32),
    ) -> Result<i64, i64> {
        let promised = SeedTaken::new();
        let mut basket = Basket::new(world, services, buyer, &promised);
        match basket.add(self.good, self.units) {
            0 => Ok(basket.cost),
            missing => Err(missing),
        }
    }

    /// Facility `f` buys them and uses them up; the coins spent. It has been given what `quote`
    /// says: only that is spent, whatever it holds or owes beside.
    pub fn buy(self, world: &mut WorldState, services: &Services, f: usize) -> i64 {
        let node = world.get::<FacilityTable>().node[f];
        let quote = self.quote(world, services, (f, node));
        let coins = quote.expect("the machines are in reach");
        let sources = input_sources(services.get(), world.get(), services.get(), node, self.good);
        let cash = &mut world.get_mut::<FacilityTable>().cash[f];
        let rest = std::mem::replace(cash, coins) - coins;
        with_job(world, services, &services.database, f, |job, taxpayer| {
            job.buy_from(f, sources, self.units, taxpayer, |_, _, _, _| {});
        });
        let cash = &mut world.get_mut::<FacilityTable>().cash[f];
        assert_eq!(*cash, 0, "the machines cost what they were quoted");
        *cash = rest;
        world.note_era(crate::agents::eras::EraPosting::Machines {
            node,
            good: self.good.0,
            units: self.units,
            paid: coins,
        });
        coins
    }
}

#[cfg(test)]
mod tests;
