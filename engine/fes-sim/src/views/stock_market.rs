//! What the screens read of the continents' stock markets (DEC-152): one row a continent with
//! its published figures, the unified exchanges, the listings of a continent where the player can
//! trade them, a bank's margin terms and the year's share income.
use crate::agents::asset_prices::{share_price, venture_price, Refs, PLAYER_HOLDER};
use crate::agents::facilities::{FacilityTable, OWNER_NPC};
use crate::agents::securities::{AssetMarkets, ShareTable, ShortLicences, VentureTable};
use crate::agents::share_capital::listing_room;
use crate::agents::share_income::{share_income_tax, ShareIncome};
use crate::agents::trade_place::{trade_place, unified_exchange, TradePlace};
use crate::agents::ventures::household_shares;
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable};
use fes_core::Fx;
use fes_data::SimulationConfig;

/// A listed facility (C# `Listing`), with the continent and nation it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ListingView {
    pub facility: i32,
    pub name: String,
    pub node: i32,
    /// Coins per share at today's price.
    pub price: i64,
    pub held: i32,
    /// Shares still for sale before the group would lose control.
    pub room: i32,
    pub continent: i32,
    pub nation: i32,
}

/// Whether the shares of facility `f` are listed on its continent's stock market.
pub(crate) fn is_listed(world: &crate::WorldState, r: Refs, f: usize) -> bool {
    let t = world.get::<FacilityTable>();
    t.owner[f] == OWNER_NPC
        && t.group[f] >= 0
        && !crate::agents::companies::shares::joint(world, t.group[f])
        && t.level[f] > 0
        && !r.db.facilities[t.def_index[f] as usize].state_owned
        && r.banks.nation_of(r.nodes, t.node[f]) >= 0
}

/// The listed facilities of `continent`, empty where the player cannot trade them.
pub fn exchange_of(ctx: &SimContext, continent: i32) -> Vec<ListingView> {
    if trade_place(ctx, continent).is_err() {
        return Vec::new();
    }
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let r = Refs {
        db: &ctx.services.database,
        nodes,
        banks,
    };
    let t = ctx.world.get::<FacilityTable>();
    let shares = ctx.world.get::<ShareTable>();
    (0..t.count())
        .filter(|&f| {
            is_listed(&ctx.world, r, f) && nodes.continent[t.node[f] as usize] == continent
        })
        .map(|f| ListingView {
            facility: f as i32,
            name: r.db.facilities[t.def_index[f] as usize].key.clone(),
            node: t.node[f],
            price: share_price(&ctx.world, r, f),
            held: shares.held(f as i32, PLAYER_HOLDER),
            room: listing_room(&ctx.world, &r.db.config, f) as i32,
            continent,
            nation: banks.nation_of(nodes, t.node[f]),
        })
        .collect()
}

fn player_continent(ctx: &SimContext) -> i32 {
    let p = ctx.world.get::<crate::agents::PlayerState>();
    ctx.services.get::<NodeTable>().continent[p.node as usize]
}

/// The listings of the continent the player stands on.
pub fn exchange(ctx: &SimContext) -> Vec<ListingView> {
    exchange_of(ctx, player_continent(ctx))
}

/// A trading venture listed at its continent's exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VentureListingView {
    pub venture: i32,
    /// The node it sails from and the far port its charter names.
    pub port: i32,
    pub destination: i32,
    /// Coins per share at today's price.
    pub price: i64,
    pub held: i32,
    /// The most shares one purchase can ask for.
    pub on_offer: i32,
    pub continent: i32,
}

/// The ventures of `continent`, empty where the player cannot trade them.
pub fn venture_exchange_of(ctx: &SimContext, continent: i32) -> Vec<VentureListingView> {
    if trade_place(ctx, continent).is_err() {
        return Vec::new();
    }
    let (world, config) = (&ctx.world, &ctx.services.database.config);
    let table = world.get::<VentureTable>();
    (0..table.count())
        .filter(|&v| table.continent[v] == continent)
        .map(|v| VentureListingView {
            venture: v as i32,
            port: table.port[v],
            destination: table.far[v],
            price: venture_price(world, config, v),
            held: table.player_shares[v],
            on_offer: household_shares(world, config, v).max(0),
            continent,
        })
        .collect()
}

/// The ventures of the continent the player stands on.
pub fn venture_exchange(ctx: &SimContext) -> Vec<VentureListingView> {
    venture_exchange_of(ctx, player_continent(ctx))
}

/// One continent's stock market as published each quarter (P4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StockMarketView {
    pub continent: i32,
    pub premium: Fx,
    pub leverage: Fx,
    pub credit_growth: Fx,
    pub short_interest: Fx,
    pub phase: u8,
    pub licensed: bool,
    pub first_trade: i32,
    /// Whether the player can trade its shares where they stand, and how: 0 no, 1 at this
    /// branch, 2 at this unified exchange.
    pub tradable: u8,
}

/// One row a continent.
pub fn stock_markets(ctx: &SimContext) -> Vec<StockMarketView> {
    let markets = ctx.world.get::<AssetMarkets>();
    let licences = ctx.world.get::<ShortLicences>();
    (0..markets.continent_count)
        .map(|c| StockMarketView {
            continent: c as i32,
            premium: Fx::from_raw(markets.published_premium[c]),
            leverage: Fx::from_raw(markets.published_leverage[c]),
            credit_growth: Fx::from_raw(markets.published_credit_growth[c]),
            short_interest: Fx::from_raw(markets.published_short_interest[c]),
            phase: markets.phase[c],
            licensed: licences.licensed[c] != 0,
            first_trade: licences.first_trade[c],
            tradable: match trade_place(ctx, c as i32) {
                Ok(TradePlace::Local) => 1,
                Ok(TradePlace::Unified { .. }) => 2,
                Err(_) => 0,
            },
        })
        .collect()
}

/// Per nation: the node of its unified exchange, -1 for none.
pub fn unified_exchanges(ctx: &SimContext) -> Vec<i32> {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    (0..banks.nation_count(nodes))
        .map(|n| unified_exchange(nodes, banks, n))
        .collect()
}

/// A bank's terms for margin credit (K2: the bank's terms, not law), in permille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MarginTerms {
    pub credit_share_permille: i32,
    pub leverage_limit_permille: i32,
    pub call_permille: i32,
    pub call_weeks: i32,
    pub loan_to_value_permille: i32,
}

impl MarginTerms {
    // `mul_int(1000)` rounds: a floor would read 5 permille as 4.
    pub fn of(config: &SimulationConfig) -> Self {
        let permille = |x: Fx| x.mul_int(1000) as i32;
        Self {
            credit_share_permille: permille(config.market_credit_share),
            leverage_limit_permille: permille(config.market_leverage_limit),
            call_permille: permille(config.margin_call_share),
            call_weeks: config.margin_call_weeks,
            loan_to_value_permille: permille(config.loan_to_value),
        }
    }
}

/// The player's share income of the year so far in a nation, and the tax it would pay now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShareIncomeView {
    pub nation: i32,
    pub year_income: i64,
    pub tax: i64,
}

/// One row a nation.
pub fn share_income(ctx: &SimContext) -> Vec<ShareIncomeView> {
    let config = &ctx.services.database.config;
    let Some(income) = ctx.world.try_get::<ShareIncome>() else {
        return Vec::new();
    };
    (0..income.year_income.len() as i32)
        .map(|nation| ShareIncomeView {
            nation,
            year_income: income.year_income[nation as usize],
            tax: share_income_tax(&ctx.world, config, nation),
        })
        .collect()
}
