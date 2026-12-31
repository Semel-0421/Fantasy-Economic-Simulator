//! What a new facility, or one that changed its use, buys before its first week, on top of its
//! building: its seed (user rule 2026-12-22), for a mine of a coin metal its mining right (user rule
//! 2026-12-26), and the machines of a method newer than its type's first (era change M4).
use super::machines::Machines;
use super::seed::{buy_seed, seed_cost, SeedSite, SeedTaken};
use crate::agents::{FacilityTable, IncomeTaxState};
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
        Some(Self {
            seed,
            fee,
            founder,
            ..Self::machines(world, (db, services), site, method)?
        })
    }

    /// The machines of `method` alone; `None` when the reach does not hold them.
    pub fn machines(
        world: &WorldState,
        (db, services): (&GameDatabase, &Services),
        site: SeedSite,
        method: Method,
    ) -> Option<Self> {
        let def = &db.facilities[site.def as usize];
        let buyer = (site.facility, site.node);
        let price = |machines: Machines| {
            let coins = machines.quote(world, services, buyer).ok()?;
            Some((machines, coins))
        };
        let machines = match Machines::needed(db, def, method, None, site.level) {
            Some(machines) => Some(price(machines)?),
            None => None,
        };
        Some(Self {
            machines,
            ..Self::default()
        })
    }

    pub fn total(self) -> i64 {
        self.seed + self.fee + self.machines.map_or(0, |(_, coins)| coins)
    }

    /// On a reused row the tax books already exist. Open them on the stake after purchases.
    pub fn buy_at_founding(
        self,
        world: &mut WorldState,
        data: (&GameDatabase, &Services),
        f: usize,
        opens: i32,
    ) -> Option<MiningRightGranted> {
        let right = self.buy(world, data, f, opens);
        let cash = world.get::<FacilityTable>().cash[f];
        super::bankruptcy::restart_facility(world.get_mut::<IncomeTaxState>(), f, cash);
        right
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
        self.build_in(world, services, f);
        right.and_then(Result::ok)
    }

    /// Facility `f` buys the machines alone, for the coins it was given for them.
    pub fn build_in(self, world: &mut WorldState, services: &Services, f: usize) {
        if let Some((machines, coins)) = self.machines {
            let bought = machines.buy(world, services, f);
            debug_assert_eq!(bought, coins, "the machines cost their quote");
        }
    }
}
