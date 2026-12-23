//! Debasement and reminting (Plan 4c, spec D1 to D7): a state in fiscal trouble lowers the fineness
//! it strikes at, then calls in its older coins for more pieces of the same metal.
use super::coinage::{Coinage, CoinageRules};
use super::credibility::Credibility;
use super::credibility_math::{
    extra_pieces, should_debase, should_debase_in_emergency, step_coin_base,
};
use super::emergency::weekly_bill;
use super::CurrencyState;
use crate::agents::credit_system::state_bonds_on;
use crate::agents::PurseState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// D7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Debased {
    pub nation: i32,
    pub old_fineness: i32,
    pub new_fineness: i32,
    pub year: i32,
}

/// D1, D1a, V2, V4: each nation in trouble lowers its fineness by a step, loses its clean record and
/// a part of its coin base at once. Returns the debasements for the caller to publish.
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32) -> Vec<Debased> {
    let k = &config.debasement;
    let mut out = Vec::new();
    for n in 0..world.get::<Credibility>().nation_count() {
        let old = world.get::<Credibility>().fineness[n];
        let new = (old - k.step_permille).max(k.min_fineness_permille);
        if new >= old || !in_trouble(world, config, n) {
            continue;
        }
        let cred = world.get_mut::<Credibility>();
        let c = &config.credibility;
        cred.fineness[n] = new;
        cred.bonus[n] = 0;
        cred.clean_years[n] = 0;
        cred.base[n] = step_coin_base(
            cred.base[n],
            true,
            c.rise_permille,
            c.debase_fall_permille,
            c.coin_floor_permille,
        );
        cred.debased_this_year[n] = 1;
        out.push(Debased {
            nation: n as i32,
            old_fineness: old,
            new_fineness: new,
            year,
        });
    }
    out
}

/// D1 from the year-end snapshot; D1a in a week that began in an emergency, so not yet at the new
/// year that draws it.
fn in_trouble(world: &WorldState, config: &SimulationConfig, n: usize) -> bool {
    let k = &config.debasement;
    let cred = world.get::<Credibility>();
    let (years, ratio) = (cred.deficit_years[n], cred.year_end_debt_ratio[n]);
    let target = cred.year_end_target[n];
    if cred.in_emergency_this_week[n] != 0 {
        let par = CoinageRules::of(config).par;
        let metal = world.get::<Coinage>().metal_value(n, par);
        let bill = weekly_bill(target, config.emergency.cost_permille);
        return should_debase_in_emergency(years, ratio, metal, bill, k.emergency_debt_permille);
    }
    let wallet = i128::from(cred.year_end_excess[n]) + i128::from(target);
    let deep = wallet * 1000 < i128::from(target) * i128::from(k.deep_deficit_permille);
    should_debase(years, ratio, !state_bonds_on(config), deep, k.deficit_years)
}

/// D3, D6: each nation calls in a share of the circulating coins of its own finer rows and pays
/// them out again at its present fineness; the extra pieces are new coins for its wallet, over the
/// path or not (D4).
pub fn remint(world: &mut WorldState, config: &SimulationConfig) {
    let k = &config.debasement;
    for n in 0..world.get::<Credibility>().nation_count() {
        let cred = world.get::<Credibility>();
        let share = match cred.debased_this_year[n] {
            0 => k.remint_share_permille,
            _ => k.remint_first_permille,
        };
        let (issuer, fineness) = (n as i32, cred.fineness[n]);
        let continent = world.get::<PurseState>().continent_of(n);
        let coinage = world.get_mut::<Coinage>();
        let finer: Vec<(i32, i64)> = coinage
            .circulating(continent)
            .filter(|&(i, f, _)| i == issuer && f > fineness)
            .map(|(_, f, coins)| (f, (i128::from(coins) * i128::from(share) / 1000) as i64))
            .collect();
        let mut extra = 0;
        for (old, called) in finer {
            let more = extra_pieces(called, old, fineness);
            coinage.book(continent, issuer, old, -called);
            coinage.book(continent, issuer, fineness, called + more);
            extra += more;
        }
        if extra == 0 {
            continue;
        }
        let c = continent as usize;
        world.get_mut::<CurrencyState>().coin_supply[c] += extra;
        let cred = world.get_mut::<Credibility>();
        cred.extra_pieces[c] += extra;
        cred.remint_gain[n] += extra;
        let wallet = Account::BankReserve(issuer);
        let paid = transfer(world, Account::Genesis, wallet, extra, TransferKind::Mint);
        assert_eq!(paid, extra);
    }
}
