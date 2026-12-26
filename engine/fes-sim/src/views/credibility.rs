//! The state's credit and the money in use (Plan 4c, spec section 6): the figures of the money card
//! and of the hoard counter.
use crate::agents::credit_system::state_spread;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::PurseState;
use crate::clock::WEEKS_PER_YEAR;
use crate::commands::hoard::{counter, week_limit, BuyHoard, SellHoard, Trade};
use crate::commands::{CommandResult, RejectReason};
use crate::economy::coinage::Coinage;
use crate::economy::credibility::{Credibility, RECOINING, RECOIN_PAUSED};
use crate::economy::credibility_math::{bond_spread, fiscal_score, hoard_fee, hoard_offer};
use crate::economy::hoards::{row_premium, PlayerHoards, Row};
use crate::economy::CurrencyState;
use crate::world::WorldState;
use crate::SimContext;
use fes_core::Fx;
use fes_data::SimulationConfig;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CredibilityView {
    pub nations: Vec<NationCredibility>,
    pub continents: Vec<ContinentMoney>,
    pub player_hoards: Vec<HoardRow>,
    pub hoard_fee_permille: i32,
    /// What the bank adds to its price where `risk_markup` is true.
    pub risk_permille: i32,
    /// Where the player buys and sells hoards now; none away from a trade bank's branch.
    pub hoard_counter: Option<HoardCounter>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationCredibility {
    pub nation: i32,
    pub continent: i32,
    /// Coin credibility, the clean record's bonus included.
    pub coin: Fx,
    pub bonus: Fx,
    pub fiscal: Fx,
    pub fiscal_score: Fx,
    /// After the relief of national credibility (E7), and before it.
    pub bond_spread: Fx,
    pub spread_before_relief: Fx,
    /// National credibility and its custody share, with last year's figures behind them.
    pub national: Fx,
    pub custody_share: Fx,
    pub net_yield: Fx,
    pub loss_rate: Fx,
    /// Last year: weeks behind on the debt, then weekly averages of the count (E5, E6).
    pub behind_weeks: i32,
    pub group_custody: i64,
    pub player_custody: i64,
    pub placeable: i64,
    pub player_cut: i64,
    pub debt_netted: i64,
    pub fineness: i32,
    pub deficit_years: i32,
    pub clean_years: i32,
    pub debased_this_year: bool,
    /// A recoinage is running.
    pub recoining: bool,
    /// It waits for a year without a deficit.
    pub recoinage_paused: bool,
    /// 0 none, 1 war, 2 disaster.
    pub emergency_kind: u8,
    /// 1 in its first year; 0 when there is none.
    pub emergency_year: i32,
    /// Last year's emergency bills by source; the five sum to the bills due.
    pub bill_from_excess: i64,
    pub bill_from_grant: i64,
    pub bill_from_bonds: i64,
    pub bill_from_wallet: i64,
    pub bill_dropped: i64,
    /// Last year's coins for metal and pieces sold: no part of the bill.
    pub metal_receipts: i64,
    /// Since world start, and last year's part.
    pub remint_gain: i64,
    pub recoin_metal: i64,
    pub remint_gain_year: i64,
    pub recoin_metal_year: i64,
    /// Last year's sales: fine units of each metal, and pieces.
    pub sold_solith: i64,
    pub sold_argen: i64,
    pub sold_pieces: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ContinentMoney {
    pub continent: i32,
    pub standard_issuer: i32,
    pub standard_fineness: i32,
    pub standard_premium: Fx,
    pub quality: Fx,
    pub trust: Fx,
    pub risk_markup: bool,
    pub rows: Vec<MoneyRow>,
    /// Coin supply over the path target, 0 on or under it.
    pub over_path: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MoneyRow {
    pub issuer: i32,
    pub fineness: i32,
    pub circulating: i64,
    pub hoarded: i64,
    pub premium: Fx,
}

/// The player's hoard of one coin; `value` is what a sale pays this year before the fee.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HoardRow {
    pub continent: i32,
    pub issuer: i32,
    pub fineness: i32,
    pub coins: i64,
    pub premium: Fx,
    pub value: i64,
    /// The fee when the whole row is sold in one order: the sale pays `value` less this.
    pub sale_fee: i64,
}

/// The money changer the player stands at, and what it still sells this week. All in coins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HoardCounter {
    pub bank: i32,
    pub nation: i32,
    /// A share of the bank's free money, so an order of this week moves it.
    pub sale_limit: i64,
    pub sold: i64,
    /// The most coins the next purchase can ask for.
    pub left: i64,
}

/// What an order at the hoard counter costs. A purchase pays `price` and `fee`, a sale gets
/// `price` less `fee`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HoardQuote {
    pub price: i64,
    pub fee: i64,
}

fn quote(trade: Result<Trade, CommandResult>) -> Result<HoardQuote, RejectReason> {
    let quoted = |Trade { price, fee, .. }| HoardQuote { price, fee };
    let refused = |result: CommandResult| {
        let text = "The order is refused.";
        result.reject().unwrap_or_else(|| RejectReason::other(text))
    };
    trade.map(quoted).map_err(refused)
}

/// `BuyHoard` now, or why it is refused.
pub fn buy_hoard_quote(
    ctx: &SimContext,
    bank: i32,
    coins: i64,
) -> Result<HoardQuote, RejectReason> {
    quote(BuyHoard { bank, coins }.trade(ctx))
}

/// `SellHoard` now, or why it is refused.
pub fn sell_hoard_quote(
    ctx: &SimContext,
    bank: i32,
    issuer: i32,
    fineness: i32,
    coins: i64,
) -> Result<HoardQuote, RejectReason> {
    let order = SellHoard {
        bank,
        issuer,
        fineness,
        coins,
    };
    quote(order.trade(ctx))
}

fn hoard_counter(ctx: &SimContext) -> Option<HoardCounter> {
    let trade = &ctx.world.try_get::<PrivateBanks>()?.trade;
    let mut open = trade.iter().map(|&bank| (bank, counter(ctx, bank)));
    let (bank, nation) = open.find_map(|(bank, at)| Some((bank, at.ok()?.1)))?;
    let sale_limit = week_limit(ctx, bank);
    let hoards = ctx.world.try_get::<PlayerHoards>()?;
    let sold = hoards.sold_in(ctx.clock().turn, nation);
    Some(HoardCounter {
        bank,
        nation,
        sale_limit,
        sold,
        left: (sale_limit - sold).max(0),
    })
}

pub fn credibility(ctx: &SimContext) -> CredibilityView {
    let world = &ctx.world;
    let config = &ctx.services.database.config;
    let Some(cred) = world.try_get::<Credibility>() else {
        return CredibilityView::default();
    };
    let money = Money {
        world,
        config,
        cred,
    };
    let continents = cred.quality.len() as i32;
    CredibilityView {
        nations: (0..cred.nation_count()).map(|n| money.nation(n)).collect(),
        continents: (0..continents).map(|c| money.continent(c)).collect(),
        player_hoards: (0..continents).flat_map(|c| money.hoards(c)).collect(),
        hoard_fee_permille: config.hoard.fee_permille as i32,
        risk_permille: config.hoard.risk_permille as i32,
        hoard_counter: hoard_counter(ctx),
    }
}

/// The state the figures are read from.
struct Money<'a> {
    world: &'a WorldState,
    config: &'a SimulationConfig,
    cred: &'a Credibility,
}

impl Money<'_> {
    fn nation(&self, n: usize) -> NationCredibility {
        let (cred, last) = (self.cred, &self.cred.last_year[n]);
        let fx = |column: &[i64]| Fx::from_permille(column[n]);
        let score = fiscal_score(
            cred.year_end_debt_ratio[n],
            cred.deficit_years[n],
            cred.behind_at_year_end[n] != 0,
        );
        let full_spread = self.config.credibility.bond_spread_permille;
        NationCredibility {
            nation: n as i32,
            continent: self.world.get::<PurseState>().continent_of(n),
            coin: Fx::from_permille(cred.coin(n)),
            bonus: fx(&cred.bonus),
            fiscal: fx(&cred.fiscal),
            fiscal_score: Fx::from_permille(score),
            bond_spread: Fx::from_permille(state_spread(self.world, self.config, n)),
            spread_before_relief: Fx::from_permille(bond_spread(cred.fiscal[n], full_spread)),
            national: fx(&cred.national),
            custody_share: fx(&cred.custody_share),
            net_yield: fx(&cred.last_net_yield),
            loss_rate: fx(&cred.last_loss_rate),
            behind_weeks: cred.last_behind_weeks[n],
            group_custody: cred.last_group_custody[n],
            player_custody: cred.last_player_custody[n],
            placeable: cred.last_placeable[n],
            player_cut: cred.last_player_cut[n],
            debt_netted: cred.last_debt_netted[n],
            fineness: cred.fineness[n],
            deficit_years: cred.deficit_years[n],
            clean_years: cred.clean_years[n],
            debased_this_year: cred.debased_this_year[n] != 0,
            recoining: cred.recoining[n] == RECOINING,
            recoinage_paused: cred.recoining[n] == RECOIN_PAUSED,
            emergency_kind: cred.emergency_kind[n],
            emergency_year: self.emergency_year(cred.emergency_weeks_left[n]),
            bill_from_excess: last.bill_excess,
            bill_from_grant: last.bill_granted,
            bill_from_bonds: last.bill_bonds,
            bill_from_wallet: last.bill_wallet,
            bill_dropped: last.bill_dropped,
            metal_receipts: last.metal_receipts,
            remint_gain: cred.remint_gain[n],
            recoin_metal: cred.recoin_metal[n],
            remint_gain_year: last.remint_gain,
            recoin_metal_year: last.recoin_metal,
            sold_solith: last.sold_solith,
            sold_argen: last.sold_argen,
            sold_pieces: last.sold_pieces,
        }
    }

    fn emergency_year(&self, weeks_left: i32) -> i32 {
        if weeks_left <= 0 {
            return 0;
        }
        (self.config.emergency.years - (weeks_left - 1) / WEEKS_PER_YEAR).max(1)
    }

    fn continent(&self, continent: i32) -> ContinentMoney {
        let (cred, c) = (self.cred, continent as usize);
        let coinage = self.world.get::<Coinage>();
        let standard = (cred.standard_issuer[c], cred.standard_fineness[c]);
        let rows = coinage.rows(continent).zip(coinage.circulating(continent));
        let row = |((issuer, fineness, coins), (_, _, circulating))| MoneyRow {
            issuer,
            fineness,
            circulating,
            hoarded: coins - circulating,
            premium: Fx::from_permille(self.premium(continent, (issuer, fineness))),
        };
        let supply = self.world.get::<CurrencyState>().coin_supply[c];
        ContinentMoney {
            continent,
            standard_issuer: standard.0,
            standard_fineness: standard.1,
            standard_premium: Fx::from_permille(self.premium(continent, standard)),
            quality: Fx::from_permille(cred.quality[c]),
            trust: Fx::from_permille(cred.trust[c]),
            risk_markup: cred.risk_markup[c] != 0,
            rows: rows.map(row).collect(),
            over_path: (supply - coinage.path_target[c]).max(0),
        }
    }

    fn hoards(&self, continent: i32) -> Vec<HoardRow> {
        let Some(player) = self.world.try_get::<PlayerHoards>() else {
            return Vec::new();
        };
        let rows = player.hoards.rows_of(continent);
        rows.map(|((issuer, fineness), coins)| {
            let premium = self.premium(continent, (issuer, fineness));
            let value = hoard_offer(coins, premium);
            HoardRow {
                continent,
                issuer,
                fineness,
                coins,
                premium: Fx::from_permille(premium),
                value,
                sale_fee: hoard_fee(value, self.config.hoard.fee_permille),
            }
        })
        .collect()
    }

    fn premium(&self, continent: i32, row: Row) -> i64 {
        row_premium(self.world, self.config, continent, row)
    }
}
