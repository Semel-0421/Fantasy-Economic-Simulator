//! What a new facility, or one that changed its use, buys before its first week, on top of its
//! building: its seed (user rule 2026-12-22) and, for a mine of a coin metal, its mining right
//! (user rule 2026-12-26).
use super::seed::{buy_seed, seed_cost, SeedSite, SeedTaken};
use crate::context::Services;
use crate::economy::mining_rights::{
    first_fee, grant_first, mined_metal, Founder, MiningRightGranted,
};
use crate::world::WorldState;
use fes_data::database::GameDatabase;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FirstCosts {
    pub seed: i64,
    pub fee: i64,
    pub founder: Founder,
}

impl FirstCosts {
    /// `None` when the reach does not hold the seed or the right cannot be bought.
    pub fn quote(
        world: &WorldState,
        (db, services): (&GameDatabase, &Services),
        site: SeedSite,
        founder: Founder,
    ) -> Option<Self> {
        let fee = founder.pays(first_fee(world, services, site)?);
        let seed = seed_cost(world, services, db, site, &mut SeedTaken::new())?;
        Some(Self { seed, fee, founder })
    }

    pub fn total(self) -> i64 {
        self.seed + self.fee
    }

    /// Facility `f` buys them from its own cash, as quoted; `opens` is the first turn it works in.
    pub fn buy(
        self,
        world: &mut WorldState,
        (db, services): (&GameDatabase, &Services),
        f: usize,
        opens: i32,
    ) -> Option<MiningRightGranted> {
        let def = world.get::<crate::agents::FacilityTable>().def_index[f];
        let right =
            mined_metal(db, def).map(|_| grant_first(world, services, f, opens, self.founder));
        debug_assert!(
            right.is_none_or(|right| right.is_ok_and(|granted| granted.fee == self.fee)),
            "the first right costs its quote: {right:?}"
        );
        let bought = buy_seed(world, services, db, f);
        debug_assert_eq!(bought, Some(self.seed), "the seed costs its quote");
        right.and_then(Result::ok)
    }
}
