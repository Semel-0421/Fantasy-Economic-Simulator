//! Private test snapshots for the interval before scenario arrival.
use super::*;
use crate::scenario::rules::OpeningReserve;
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter};
const TAG: &str = "FES-WARM-1";

fn invalid() -> SimError {
    SimError::Invalid("Invalid pre-arrival snapshot".into())
}

fn rules(def: &ScenarioDef) -> ScenarioRules {
    let mut rules = ScenarioRules::scenario();
    rules.licences_anywhere = def.licences_anywhere;
    rules
}

impl WarmedSimulation {
    pub fn simulation(&mut self) -> &mut Simulation {
        &mut self.sim
    }

    pub fn hold(&self) -> Option<(Account, i32, i64)> {
        match self.sim.world().opening_reserve {
            Some(OpeningReserve::Hold {
                buyer,
                currency,
                coins,
            }) => Some((buyer, currency, coins)),
            _ => None,
        }
    }
    pub fn clear_hold(&mut self) {
        self.sim.ctx.world.opening_reserve = None;
    }

    fn validate_cut(&self) -> Result<&ScenarioDef, SimError> {
        let def = self.scenario_def.as_ref().ok_or_else(invalid)?;
        let config = &self.database.config;
        if !matches!(config.lod_mode, 1 | 2)
            || self.sim.turn() != config.world_prehistory_weeks + def.warmup_weeks
            || self.seed != def.seed
            || !crate::testing::cut_is_empty(&self.sim)
            || self.sim.ctx.services.try_get::<ScenarioRules>() != Some(&rules(def))
            || matches!(
                self.sim.world().opening_reserve,
                Some(OpeningReserve::Bid(_))
            )
            || self.hold().map(|(_, c, n)| (c, n))
                != def.opening_buyer_hold.map(|h| (h.currency, h.coins))
        {
            return Err(invalid());
        }
        Ok(def)
    }

    pub fn snapshot(&self) -> Result<Vec<u8>, SimError> {
        let def = self.validate_cut()?;
        let mut w = DotNetWriter::new(Vec::new());
        w.write_string(TAG).unwrap();
        w.write_string(&format!("{def:?}")).unwrap();
        w.write_i32(self.sim.turn()).unwrap();
        w.write_bool(self.hold().is_some()).unwrap();
        if let Some((buyer, currency, coins)) = self.hold() {
            buyer.write_snapshot(&mut w);
            w.write_i32(currency).unwrap();
            w.write_i64(coins).unwrap();
        }
        let mut bytes = w.into_inner();
        bytes.extend_from_slice(&self.sim.save());
        Ok(bytes)
    }

    pub fn restore(
        db: GameDatabase,
        map: fes_data::MapDef,
        def: ScenarioDef,
        bytes: &[u8],
    ) -> Result<Self, SimError> {
        let mut r = DotNetReader::new(bytes);
        if r.read_string()? != TAG || r.read_string()? != format!("{def:?}") {
            return Err(invalid());
        }
        let turn = r.read_i32()?;
        let reserve = if r.read_bool()? {
            Some(OpeningReserve::Hold {
                buyer: Account::read_snapshot(&mut r)?,
                currency: r.read_i32()?,
                coins: r.read_i64()?,
            })
        } else {
            None
        };
        let save = r.read_bytes(r.remaining())?;
        let (header, _) = fes_save::read_save_borrowed(save)?;
        if header.turn != turn
            || header.seed != def.seed
            || turn != db.config.world_prehistory_weeks + def.warmup_weeks
        {
            return Err(invalid());
        }
        let mut sim = Simulation::load(db, map, save)?;
        sim.ctx.world.opening_reserve = reserve;
        Self::install_rules(&mut sim, rules(&def))?;
        let world = Self {
            database: Arc::clone(&sim.ctx.services.database),
            seed: def.seed,
            opening: Some(if def.protected_opening {
                Opening::Waiting
            } else {
                Opening::Off
            }),
            scenario_def: Some(def),
            sim,
        };
        world.validate_cut()?;
        Ok(world)
    }
}
