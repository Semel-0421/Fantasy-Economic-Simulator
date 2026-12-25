//! Debasement and reminting (Plan 4c, spec D1 to D7): a state in fiscal trouble lowers the fineness
//! it strikes at, then calls in its older coins for more pieces of the same metal.
use super::coinage::{Coinage, CoinageRules, COIN_LIMIT};
use super::credibility::{Credibility, RECOINING};
use super::credibility_math::{
    extra_pieces, should_debase, should_debase_in_emergency, step_coin_base,
};
use super::emergency::weekly_bill;
use super::fiscal::Fiscal;
use super::fiscal_math::pledge_cap;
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
/// a part of its coin base at once. Returns the debasements for the caller to publish, and starts
/// the new year's count of unsold bonds.
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32) -> Vec<Debased> {
    let k = &config.debasement;
    let mut out = Vec::new();
    for n in 0..world.get::<Credibility>().nation_count() {
        let old = world.get::<Credibility>().fineness[n];
        let new = (old - k.step_permille).max(k.min_fineness_permille);
        // R6: a nation in recoinage does not debase; one that has paused may.
        let recoining = world.get::<Credibility>().recoining[n] == RECOINING;
        if new >= old || recoining || !in_trouble(world, config, n) {
            continue;
        }
        let cred = world.get_mut::<Credibility>();
        let c = &config.credibility;
        cred.fineness[n] = new;
        cred.recoining[n] = 0;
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
    world.get_mut::<Credibility>().unsold_bonds.fill(0);
    out
}

/// D1 from the year-end snapshot; D1a in a week that began in an emergency, so not yet at the new
/// year that draws it.
fn in_trouble(world: &WorldState, config: &SimulationConfig, n: usize) -> bool {
    let k = &config.debasement;
    let cred = world.get::<Credibility>();
    let (years, ratio) = (cred.deficit_years[n], cred.year_end_debt_ratio[n]);
    let target = cred.year_end_target[n];
    let wallet = i128::from(cred.year_end_excess[n]) + i128::from(target);
    let deep = wallet * 1000 < i128::from(target) * i128::from(k.deep_deficit_permille);
    let no_limit = nothing_to_pledge(world, config, n);
    let unsold = cred.unsold_bonds[n] > 0 && cred.behind_at_year_end[n] == 0;
    if cred.in_emergency_this_week[n] != 0 {
        let par = CoinageRules::of(config).par;
        let metal = world.get::<Coinage>().metal_value(n, par);
        let bill = weekly_bill(target, config.emergency.cost_permille);
        let cannot_borrow = (no_limit && deep) || unsold;
        let need_debt = k.emergency_debt_permille;
        return should_debase_in_emergency(years, ratio, cannot_borrow, metal, bill, need_debt);
    }
    should_debase(years, ratio, no_limit || unsold, deep, k.deficit_years)
}

/// Whether the nation's debt limit is 0, so that the debt ratio says nothing: no state bonds at
/// all, or no expected tax to pledge. The tax is still the one of the year's end here.
fn nothing_to_pledge(world: &WorldState, config: &SimulationConfig, n: usize) -> bool {
    let cap = |f: &Fiscal| pledge_cap(f.expected[n], config.fiscal.pledge_permille);
    !state_bonds_on(config) || world.try_get::<Fiscal>().is_none_or(|f| cap(f) == 0)
}

/// D3, D6: each nation calls in a share of the circulating coins of its own finer rows and pays
/// them out again at its present fineness; the extra pieces are new coins for its wallet, over the
/// path or not (D4). A row whose pieces would take the supply over `COIN_LIMIT` stays.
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
        let c = continent as usize;
        let room = COIN_LIMIT - world.get::<CurrencyState>().coin_supply[c];
        let coinage = world.get_mut::<Coinage>();
        let finer: Vec<(i32, i64)> = coinage
            .circulating(continent)
            .filter(|&(i, f, _)| i == issuer && f > fineness)
            .map(|(_, f, coins)| (f, (i128::from(coins) * i128::from(share) / 1000) as i64))
            .collect();
        let mut extra = 0;
        for (old, called) in finer {
            let more = extra_pieces(called, old, fineness);
            if more > room - extra {
                // The whole row stays, and may keep its old fineness: only at the ceiling, which a
                // supply takes centuries to reach.
                continue;
            }
            coinage.book(continent, issuer, old, -called);
            coinage.book(continent, issuer, fineness, called + more);
            extra += more;
        }
        if extra == 0 {
            continue;
        }
        world.get_mut::<CurrencyState>().coin_supply[c] += extra;
        let cred = world.get_mut::<Credibility>();
        cred.extra_pieces[c] += extra;
        cred.remint_gain[n] += extra;
        let wallet = Account::BankReserve(issuer);
        let paid = transfer(world, Account::Genesis, wallet, extra, TransferKind::Mint);
        assert_eq!(paid, extra);
    }
}
