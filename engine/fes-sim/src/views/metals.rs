//! Plan 4m §6. Metal pairs are [solith, argen]. Fine amounts are thousandths
//! except for bullion and offers, which are whole fine units.
use crate::agents::PurseState;
use crate::economy::coinage::{Coinage, CoinageRules};
use crate::economy::coinage_split::bullion_target;
use crate::economy::metal_flows::{fine_outside_coins, MetalFlows};
use crate::economy::mining_rights::MiningRights;
use crate::economy::treasure::{location, Holder, Treasure};
use crate::economy::MarketStore;
use crate::world::{NodeBanks, NodeTable};
use crate::{SimClock, SimContext};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MetalsView {
    pub nations: Vec<NationMetals>,
    pub continents: Vec<ContinentMetals>,
    pub treasure: Vec<TreasureTotal>,
    pub world: Vec<WorldMetal>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationMetals {
    pub nation: i32,
    pub continent: i32,
    pub rights: [i32; 2],
    pub quota: [i64; 2],
    pub dug: [i64; 2],
    pub dug_fine: [i64; 2],
    pub preempted: [i64; 2],
    pub released: [i64; 2],
    pub bought: [i64; 2],
    pub melted: [i64; 2],
    pub sold: [i64; 2],
    pub struck: [i64; 2],
    pub opening: [i64; 2],
    pub bullion: [i64; 2],
    pub offered: [i64; 2],
    pub carry: [i64; 2],
    pub bullion_target: i64,
    pub spent_on_metal: i64,
    pub minted_coins: i64,
    pub mint_gain: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ContinentMetals {
    pub continent: i32,
    pub price_sum: [i64; 2],
    pub price_weeks: [i32; 2],
    pub par: [i64; 2],
    pub brought_in: [i64; 2],
    pub taken_out: [i64; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TreasureTotal {
    pub nation: i32,
    /// Households, nobles, crowns and states, respectively.
    pub holder_kind: u8,
    pub metal: u8,
    pub units: i64,
    pub fine: i64,
    pub wealth: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WorldMetal {
    pub metal: u8,
    pub start: i64,
    pub outside_coins: i64,
    pub dug: i64,
    pub made: i64,
    pub working_loss: i64,
    pub melt_loss: i64,
    pub other_out: i64,
    pub struck: i64,
}

/// Metal quantities accumulate, while spending and gain reset each year. Mining
/// rights already carry the year's quantities and price observations.
pub(crate) fn current_metals(ctx: &SimContext) -> MetalsView {
    let coins = ctx.world.get::<Coinage>();
    let rules = CoinageRules::of(&ctx.services.database.config);
    let rights = ctx.world.get::<MiningRights>();
    let purses = ctx.world.get::<PurseState>();
    let turn = ctx.world.get::<SimClock>().turn;
    let mut continents: Vec<_> = (0..coins.path_target.len())
        .map(|c| ContinentMetals {
            continent: c as i32,
            par: rules.par,
            ..Default::default()
        })
        .collect();
    let mut counts = vec![0; continents.len()];
    for n in 0..coins.nation_count() {
        counts[purses.continent_of(n) as usize] += 1;
    }
    let mut nations: Vec<_> = (0..coins.nation_count())
        .map(|n| {
            let continent = purses.continent_of(n);
            let c = continent as usize;
            let mut row = NationMetals {
                nation: n as i32,
                continent,
                bullion_target: bullion_target(
                    coins.path_target[c],
                    rules.k_permille,
                    counts[c],
                    rules.bullion_years_permille,
                ),
                spent_on_metal: coins.spent_on_metal[n],
                mint_gain: coins.mint_gain[n],
                ..Default::default()
            };
            for m in 0..2 {
                let k = MiningRights::key(n, m);
                continents[c].price_sum[m] += rights.price_sum[k];
                continents[c].price_weeks[m] += rights.price_weeks[k];
                row.quota[m] = rights.quota[k];
                row.bought[m] = coins.bought[m][n];
                row.melted[m] = coins.melted[m][n];
                row.sold[m] = 1000 * coins.sold[m][n];
                row.struck[m] = 1000 * coins.struck[m][n];
                row.opening[m] = 1000 * coins.start[m][n];
                row.bullion[m] = coins.bullion[m][n];
                row.offered[m] = coins.offered[m][n];
                row.carry[m] = coins.carry[m][n];
                row.minted_coins += rules.par[m] * coins.struck[m][n];
            }
            row
        })
        .collect();
    for i in 0..rights.facility.len() {
        let row = &mut nations[rights.nation[i] as usize];
        let m = rights.metal[i] as usize;
        row.rights[m] += i32::from(rights.is_valid(i, turn));
        row.dug[m] += rights.dug[i];
    }
    let flows = ctx.world.get::<MetalFlows>();
    let world = (0..2)
        .map(|m| WorldMetal {
            metal: m as u8,
            start: flows.start[m],
            outside_coins: fine_outside_coins(&ctx.world, m),
            dug: flows.dug[m],
            made: flows.made[m],
            working_loss: flows.worked_in[m] - flows.pieces_out[m],
            melt_loss: flows.melt_loss[m],
            other_out: flows.other_out[m],
            struck: 1000 * coins.struck[m].iter().sum::<i64>(),
        })
        .collect();
    MetalsView {
        nations,
        continents,
        treasure: treasure_totals(ctx),
        world,
    }
}

fn treasure_totals(ctx: &SimContext) -> Vec<TreasureTotal> {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let t = ctx.world.get::<Treasure>();
    let markets = ctx.world.get::<MarketStore>();
    let mut totals = BTreeMap::new();
    if t.items.is_empty() {
        return Vec::new();
    }
    let holders = [
        (0, &t.household),
        (1, &t.noble),
        (2, &t.crown),
        (3, &t.state),
    ];
    for (kind, (id, stock)) in holders.into_iter().flat_map(|(kind, stocks)| {
        stocks
            .chunks_exact(t.items.len())
            .enumerate()
            .map(move |row| (kind, row))
    }) {
        let id = id as i32;
        let holder = match kind {
            0 => Holder::Households(id),
            1 => Holder::Noble(id),
            2 => Holder::Crown(id),
            _ => Holder::State(id),
        };
        let nation = if kind >= 2 {
            id
        } else {
            banks.nation_of(nodes, id)
        };
        let (market, owner) = location(&ctx.world, holder);
        for (i, &kept) in stock.iter().enumerate() {
            // A nation's raw lots are bullion, already counted in offered.
            if kind >= 2 && t.melts[i] == 0 {
                continue;
            }
            let mut units = kept;
            let mut price = 0;
            if let Some(cell) = markets
                .market_cell_count
                .get(market)
                .and_then(|_| markets.try_find_cell(market, t.items[i]))
            {
                units += i64::from(markets.owned_by(cell, owner));
                price = i64::from(markets.price[cell]);
            }
            if units == 0 {
                continue;
            }
            let metal = t.metal[i];
            let row = totals
                .entry((nation, kind, metal))
                .or_insert(TreasureTotal {
                    nation,
                    holder_kind: kind,
                    metal,
                    ..Default::default()
                });
            row.units += units;
            row.fine += units * t.content[i];
            row.wealth += units * price;
        }
    }
    totals.into_values().collect()
}
