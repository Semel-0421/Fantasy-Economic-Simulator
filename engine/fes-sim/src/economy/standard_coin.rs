//! The standard coin, quality and trust of each continent's money (Plan 4c, spec S1–S5, S3a,
//! S3b), fixed once a year as the last step of the mint and held for the year.
use super::coinage::{coin_value, nations_of, Coinage, NO_ISSUER};
use super::credibility::Credibility;
use super::credibility_math::{quality, trust};
use crate::agents::PurseState;
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// Published when a continent's standard coin changes (S2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StandardCoinChanged {
    pub continent: i32,
    pub issuer: i32,
    pub fineness: i32,
    pub year: i32,
}

/// S1, S2, S3, S3b, S5 for every continent; returns the changes of the standard for the caller to
/// publish. Sets the year's risk mark-up of H5 too.
pub fn refresh_standard(
    world: &mut WorldState,
    config: &SimulationConfig,
    year: i32,
) -> Vec<StandardCoinChanged> {
    let standard = config.currency_standard_fineness_permille;
    let purses = world.get::<PurseState>();
    let nation_continent: Vec<i32> = (0..purses.nation_count)
        .map(|n| purses.continent_of(n))
        .collect();
    let continents = world.get::<Credibility>().standard_issuer.len();
    let mut changed = Vec::new();
    for c in 0..continents {
        let rows: Vec<(i32, i32, i64)> = world
            .get::<Coinage>()
            .circulating(c as i32)
            .filter(|&(_, _, coins)| coins > 0)
            .collect();
        let cred = world.get::<Credibility>();
        let nations = nations_of(&nation_continent, c);
        let risk = nations.iter().any(|&n| near_debasement(cred, config, n));
        world.get_mut::<Credibility>().risk_markup[c] = u8::from(risk);
        let cred = world.get::<Credibility>();
        if nations.is_empty() {
            // S5: no nation, so the issuer −1 row at the standard fineness, quality and trust 1.0.
            let cred = world.get_mut::<Credibility>();
            cred.standard_issuer[c] = NO_ISSUER;
            cred.standard_fineness[c] = standard;
            cred.quality[c] = 1000;
            cred.trust[c] = 1000;
            continue;
        }
        let current = (cred.standard_issuer[c], cred.standard_fineness[c]);
        let next = choose_standard(cred, config, &rows, current);
        let (q, t) = quality_and_trust(cred, standard, &rows);
        let cred = world.get_mut::<Credibility>();
        if next != current {
            changed.push(StandardCoinChanged {
                continent: c as i32,
                issuer: next.0,
                fineness: next.1,
                year,
            });
        }
        cred.standard_issuer[c] = next.0;
        cred.standard_fineness[c] = next.1;
        cred.quality[c] = q;
        cred.trust[c] = t;
    }
    changed
}

/// H5: a nation in deficit and deep in debt that still has fineness to take away.
fn near_debasement(cred: &Credibility, config: &SimulationConfig, nation: usize) -> bool {
    cred.year_end_excess[nation] < 0
        && cred.year_end_debt_ratio[nation] >= config.hoard.risk_debt_permille
        && cred.fineness[nation] > config.debasement.min_fineness_permille
}

/// S1, S2: the row that is the standard after this year's choice. Rows are `(issuer, fineness,
/// coins)` in the ledger's order.
fn choose_standard(
    cred: &Credibility,
    config: &SimulationConfig,
    rows: &[(i32, i32, i64)],
    current: (i32, i32),
) -> (i32, i32) {
    let standard = config.currency_standard_fineness_permille;
    let k = &config.credibility;
    let total: i64 = rows.iter().map(|&(_, _, coins)| coins).sum();
    let value = |issuer: i32, fineness: i32| coin_value(cred, issuer, fineness, standard);
    let eligible = |coins: i64| {
        i128::from(coins) * 1000 >= i128::from(total) * i128::from(k.standard_min_share_permille)
    };
    // Highest value; on a tie the lowest issuer, then the lowest fineness (rows are sorted).
    let best = rows.iter().filter(|&&(_, _, coins)| eligible(coins)).fold(
        None::<(i32, i32, i64)>,
        |best, &(issuer, fineness, _)| {
            let v = value(issuer, fineness);
            match best {
                Some((_, _, b)) if b >= v => best,
                _ => Some((issuer, fineness, v)),
            }
        },
    );
    let current_held = rows
        .iter()
        .any(|&(i, f, coins)| (i, f) == current && eligible(coins));
    match best {
        Some((issuer, fineness, v)) if (issuer, fineness) != current => {
            // S2: higher by more than the margin, in permille of value (additive).
            let margin =
                i128::from(value(current.0, current.1)) + i128::from(k.standard_margin_permille);
            if !current_held || i128::from(v) > margin {
                (issuer, fineness)
            } else {
                current
            }
        }
        _ => current,
    }
}

/// S3, S3b: the continent's quality and trust from its circulating rows.
fn quality_and_trust(cred: &Credibility, standard: i32, rows: &[(i32, i32, i64)]) -> (i64, i64) {
    let q = quality(
        &rows
            .iter()
            .map(|&(_, f, coins)| (coins, i64::from(f) * 1000 / i64::from(standard.max(1))))
            .collect::<Vec<_>>(),
    );
    let t = trust(
        &rows
            .iter()
            .map(|&(i, _, coins)| {
                let credibility = if i == NO_ISSUER {
                    1000
                } else {
                    cred.coin(i as usize)
                };
                (coins, credibility)
            })
            .collect::<Vec<_>>(),
    );
    (q, t)
}
