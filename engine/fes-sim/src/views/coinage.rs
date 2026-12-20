use super::NationMetals;
use crate::economy::{coinage::Coinage, CurrencyState};
use crate::SimContext;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CoinageView {
    pub continents: Vec<ContinentCoinage>,
    pub nations: Vec<NationCoinage>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ContinentCoinage {
    pub continent: i32,
    pub path_target: i64,
    pub coin_supply: i64,
    pub gap: i64,
    pub issued: Vec<IssuedRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IssuedRow {
    pub issuer: i32,
    pub fineness: i32,
    pub coins: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationCoinage {
    pub nation: i32,
    pub continent: i32,
    pub bullion_solith: i64,
    pub bullion_argen: i64,
    pub bullion_target: i64,
    pub struck_solith: i64,
    pub struck_argen: i64,
    pub minted_coins: i64,
}

pub(crate) fn current_supply(ctx: &SimContext) -> Vec<ContinentCoinage> {
    let coins = ctx.world.get::<Coinage>();
    ctx.world
        .get::<CurrencyState>()
        .coin_supply
        .iter()
        .enumerate()
        .map(|(c, &coin_supply)| {
            let continent = c as i32;
            let path_target = coins.path_target[c];
            let issued = coins
                .rows(continent)
                .map(|(issuer, fineness, coins)| IssuedRow {
                    issuer,
                    fineness,
                    coins,
                })
                .collect();
            ContinentCoinage {
                continent,
                path_target,
                coin_supply,
                gap: path_target - coin_supply,
                issued,
            }
        })
        .collect()
}

pub(super) fn publication(continents: Vec<ContinentCoinage>, rows: &[NationMetals]) -> CoinageView {
    let nations = rows
        .iter()
        .map(|r| NationCoinage {
            nation: r.nation,
            continent: r.continent,
            bullion_solith: r.bullion[0],
            bullion_argen: r.bullion[1],
            bullion_target: r.bullion_target,
            struck_solith: r.struck[0] / 1000,
            struck_argen: r.struck[1] / 1000,
            minted_coins: r.minted_coins,
        })
        .collect();
    CoinageView {
        continents,
        nations,
    }
}
