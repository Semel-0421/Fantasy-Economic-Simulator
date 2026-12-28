//! What a new facility, or one that changed its use, buys before its first week, on top of its
//! building: its seed (user rule 2026-12-22), for a mine of a coin metal its mining right (user rule
//! 2026-12-26), and the machines of a method newer than its type's first (era change M4).
use super::machines::Machines;
use super::seed::{buy_seed, seed_cost, SeedSite, SeedTaken};
use crate::agents::FacilityTable;
use crate::context::Services;
use crate::economy::mining_rights::{
    first_fee, grant_first, mined_metal, Founder, MiningRightGranted,
};
use crate::world::WorldState;
use fes_data::database::GameDatabase;
use fes_data::defs::Method;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FirstCosts {
    pub seed: i64,
    pub fee: i64,
    /// What it builds in, and its coins with the road.
    pub machines: Option<(Machines, i64)>,
    pub founder: Founder,
}

impl FirstCosts {
    /// `None` when the reach does not hold the seed or the machines of `method`, or the right cannot
    /// be bought.
    pub fn quote(
        world: &WorldState,
        (db, services): (&GameDatabase, &Services),
        site: SeedSite,
        method: Method,
        founder: Founder,
    ) -> Option<Self> {
        let fee = founder.pays(first_fee(world, services, site)?);
        let seed = seed_cost(world, services, db, site, &mut SeedTaken::new())?;
        let def = &db.facilities[site.def as usize];
        let machines = match Machines::needed(db, def, method, None, site.level) {
            Some(machines) => {
                let buyer = (site.facility, site.node);
                Some((machines, machines.quote(world, services, buyer).ok()?))
            }
            None => None,
        };
        Some(Self {
            seed,
            fee,
            machines,
            founder,
        })
    }

    pub fn total(self) -> i64 {
        self.seed + self.fee + self.machines.map_or(0, |(_, coins)| coins)
    }

    /// Facility `f` buys them from its own cash, as quoted; `opens` is the first turn it works in.
    pub fn buy(
        self,
        world: &mut WorldState,
        (db, services): (&GameDatabase, &Services),
        f: usize,
        opens: i32,
    ) -> Option<MiningRightGranted> {
        let def = world.get::<FacilityTable>().def_index[f];
        let right =
            mined_metal(db, def).map(|_| grant_first(world, services, f, opens, self.founder));
        debug_assert!(
            right.is_none_or(|right| right.is_ok_and(|granted| granted.fee == self.fee)),
            "the first right costs its quote: {right:?}"
        );
        let bought = buy_seed(world, services, db, f);
        debug_assert_eq!(bought, Some(self.seed), "the seed costs its quote");
        if let Some((machines, coins)) = self.machines {
            let bought = machines.buy(world, services, f);
            debug_assert_eq!(bought, coins, "and so do the machines");
        }
        right.and_then(Result::ok)
    }
}
