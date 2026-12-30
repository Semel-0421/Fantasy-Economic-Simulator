//! Plain-copy views of the player's position for the front end (spec 7.2): each is `Clone + Send`,
//! built from the components that own the data, and holds no reference into the world.
mod buildings;
mod coinage;
mod companies;
mod credibility;
mod dispositions;
mod eras;
mod fiscal;
mod guilds;
mod metals;
pub use buildings::{sites, ChestView, NextWork, Rest, SiteView, Why};
pub(crate) use coinage::current_supply;
pub use coinage::{CoinageView, ContinentCoinage, IssuedRow, NationCoinage};
pub use companies::{CompanyView, OwnerView};
pub use credibility::{
    buy_hoard_quote, credibility, sell_hoard_quote, ContinentMoney, CredibilityView, HoardCounter,
    HoardQuote, HoardRow, MoneyRow, NationCredibility,
};
pub use dispositions::{
    dispositions, CarriageRecord, DispositionsView, GroupLine, HouseLine, HouseWork, NationDebt,
};
pub use eras::{method_view, MethodView};
pub use fiscal::{FiscalView, NationFiscal};
pub use guilds::GuildFacts;
pub(crate) use metals::current_metals;
pub use metals::{ContinentMetals, MetalsView, NationMetals, TreasureTotal, WorldMetal};
mod journey;
mod known_quotes;
mod private_banks;
mod publications;
mod receipt;
mod research;
mod seasons;
mod settlement;
mod shorts;
pub use shorts::ShortView;
mod splendour;
pub use splendour::{ladder, on_show, OnShow, PlaceShow, Rung};
mod statistics;
mod stock_market;
pub(crate) use stock_market::is_listed;
mod trade_board;
mod trails;
mod trip_quote;
mod walk;
pub use crate::seasons::forecast::{ForecastRow, YieldBand};
pub use journey::{journey_quote, JourneyQuote};
pub use known_quotes::{known_quotes, KnownMarket};
pub(crate) use private_banks::{bank_figures, guaranteed_face};
pub use private_banks::{private_banks, BankHere, BankView, PlayerAtBank, PrivateBanksView};
pub use publications::{
    coinage, company_filings, fiscal, metals, newspapers, CompanyFilingView, NewspaperView,
    PrintedArticle,
};
pub use receipt::{receipt, ReceiptView};
pub use research::{
    research_view, HouseLine as ResearchHouseLine, LevelLine, NationQuality, ResearchView, TechLine,
};
pub use seasons::{calendar_view, crop_view, forecast_view, CropRow, SeasonRow};
pub use settlement::{
    settlement, DiscontentView, NameView, PlaceAction, PlaceEntry, PlaceKind, SettlementView,
};
pub use statistics::{
    era_statistics, macro_calendar, macro_period, macro_release, EraStatistics, MacroLineView,
    MacroPeriodView, MacroStatus, MacroView,
};
pub use stock_market::{
    exchange, exchange_of, share_income, stock_markets, unified_exchanges, venture_exchange,
    venture_exchange_of, ListingView, MarginTerms, ShareIncomeView, StockMarketView,
    VentureListingView,
};
pub use trade_board::{trade_board, TradeBoard};
pub use trails::{map_tiles, MapLandView, MapTilesView, MapWorkHolder, MapWorkView};
pub use trip_quote::{trip_quote, TripQuoteView};
pub use walk::{player_place, tiles_in_reach, PlayerPlaceView, TileInReach};

use crate::agents::asset_prices::{share_price, venture_price, Refs, PLAYER_HOLDER};
use crate::agents::banks::{BankState, LoanTable};
use crate::agents::cargo::{warehouse_holder, CargoTable, PLAYER_CART};
use crate::agents::contracts::ContractTable;
use crate::agents::credit::{BillRoom, BondTable};
use crate::agents::eras::is_known;
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::finance::FinanceState;
use crate::agents::licenses::LicenseTable;
use crate::agents::player::PlayerState;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::requests::Take;
use crate::agents::securities::{AssetMarkets, ShareTable, VentureTable};
use crate::agents::share_capital::{outstanding, ShareCapital, ShareIssuer};
use crate::agents::ship::PlayerShip;
use crate::agents::trade_books::market_margin;
use crate::agents::AgentTable;
use crate::clock::WEEKS_PER_YEAR;
use crate::commands::bonds::BOND_PLAYER_HOLDER;
use crate::commands::support::free_deposit;
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable};
use fes_core::Fx;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ConsignmentView {
    pub market: i32,
    pub good: i32,
    pub quantity: i32,
    pub available: i32,
    pub pledged: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerBillView {
    pub market: i32,
    pub good: i32,
    pub outstanding: i64,
    pub due: i32,
    pub pledged: i32,
}

/// Active secured bills on the player's own facilities and personal account.
pub fn player_bills(ctx: &SimContext) -> Vec<PlayerBillView> {
    let markets = ctx.world.get::<MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    ctx.world
        .get::<BillRoom>()
        .secured
        .iter()
        .filter(|bill| match bill.borrower {
            Account::Facility(id) => facilities.owner.get(id as usize) == Some(&OWNER_PLAYER),
            Account::Player(_) => true,
            _ => false,
        })
        .map(|bill| PlayerBillView {
            market: markets.market_for_cell(bill.cell),
            good: markets.cell_good[bill.cell],
            outstanding: bill.balance,
            due: bill.due,
            pledged: markets.pledged_units(bill.id),
        })
        .collect()
}

/// Goods the player still owns at each market, including goods held as collateral.
pub fn consignments(ctx: &SimContext) -> Vec<ConsignmentView> {
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    markets
        .player_consignment_cells()
        .map(|cell| {
            let market = markets.market_for_cell(cell);
            let seller = Account::Player(nodes.continent[market as usize]);
            let quantity = markets.title_units(cell, seller);
            ConsignmentView {
                market,
                good: markets.cell_good[cell],
                quantity,
                available: markets.owned_by(cell, seller),
                pledged: markets.pledged_by(cell, seller),
            }
        })
        .collect()
}

/// One lasting regional event applied before the player's arrival.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChronicleView {
    pub kind: String,
    pub place: i32,
    pub turn: i32,
}

pub fn chronicle(ctx: &SimContext) -> Vec<ChronicleView> {
    use crate::agents::start::history::HistoryLog;
    ctx.world
        .try_get::<HistoryLog>()
        .map_or_else(Vec::new, |log| {
            log.applied()
                .iter()
                .map(|applied| ChronicleView {
                    kind: format!("{:?}", applied.event.kind),
                    place: applied.event.node,
                    turn: applied.turn,
                })
                .collect()
        })
}

/// One loan of the player (C# `LoanTable` row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoanView {
    /// A `LenderId`: the nation of a national bank, or `!group` of a private one.
    pub lender: i32,
    pub nation: i32,
    pub balance: i64,
    pub weekly_payment: i64,
    pub due: i64,
    pub overdue_weeks: i32,
}

/// Coins, deposits, loans and bonds of the player.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PurseView {
    /// On the road the settlement last left or passed.
    pub node: i32,
    /// On a tile without a settlement or on a trip.
    pub on_the_road: bool,
    pub local_continent: i32,
    /// Coins per continent currency.
    pub coins: Vec<i64>,
    pub travel_destination: i32,
    pub arrival_turn: i32,
    /// Deposit per nation's bank.
    pub deposits: Vec<i64>,
    pub loans: Vec<LoanView>,
    /// (issuer, face) of the bonds the player holds.
    pub bonds: Vec<(i32, i64)>,
}

/// Goods in the cart and in the warehouses of the player's facilities.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CargoView {
    /// (good, quantity) in the cart.
    pub cart: Vec<(i32, i32)>,
    /// (facility, good, quantity) in warehouses the player owns or may still empty.
    pub warehouses: Vec<(i32, i32, i32)>,
    pub ship_owned: bool,
    pub ship_docked_at: i32,
}

/// One supply contract (C# `ContractTable` row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ContractView {
    pub seller: i32,
    pub buyer: i32,
    pub from_node: i32,
    pub to_node: i32,
    pub good: i32,
    pub quantity: i32,
    pub unit_price: i64,
    pub end_turn: i32,
    pub prepaid: i64,
}

fn issue_rights(capital: &ShareCapital, issuer: ShareIssuer) -> Vec<(i64, Fx, i32)> {
    capital
        .rights
        .iter()
        .filter(|r| (r.issuer_kind, r.issuer) == issuer.code())
        .map(|r| (r.count, r.price, r.lapses_turn))
        .collect()
}

/// One holding of facility or venture shares, or one short position.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HoldingView {
    pub venture: bool,
    pub asset: i32,
    pub count: i32,
    pub price: i64,
    /// Shares outstanding of the company (K10).
    pub outstanding: i64,
    /// The `ShareChange` of the company's count in the last year, else 0.
    pub change: u8,
    /// The player's right in a paid issue (K4a), and its price.
    pub right: i64,
    pub right_price: Fx,
    /// (count, price, lapse turn) in exercise order. The first entry supplies right and right_price.
    pub rights: Vec<(i64, Fx, i32)>,
    /// The continent whose stock market the share trades on (DEC-152).
    pub continent: i32,
}

impl HoldingView {
    fn of(
        world: &crate::world::WorldState,
        r: Refs,
        issuer: ShareIssuer,
        (count, price): (i32, i64),
    ) -> Self {
        let config = &r.db.config;
        let continent = match issuer {
            ShareIssuer::Facility(f) => {
                r.nodes.continent[world.get::<FacilityTable>().node[f as usize] as usize]
            }
            ShareIssuer::Venture(v) => world.get::<VentureTable>().continent[v as usize],
            ShareIssuer::Company(group) => {
                r.nodes.continent
                    [world.get::<crate::agents::GroupTable>().node[group as usize] as usize]
            }
            ShareIssuer::Bank(b) => {
                let nation = world.get::<PrivateBanks>().nation_of(b);
                world.get::<AssetMarkets>().nation_continent[nation as usize]
            }
        };
        let turn = world.get::<crate::SimClock>().turn;
        let capital = world.try_get::<ShareCapital>();
        let (row, list) = match issuer {
            ShareIssuer::Venture(v) => (v, capital.map(|c| &c.venture_change)),
            ShareIssuer::Company(group) => (group, None),
            ShareIssuer::Facility(f) | ShareIssuer::Bank(f) => {
                (f, capital.map(|c| &c.facility_change))
            }
        };
        let change = list
            .and_then(|l| l.get(row as usize).copied())
            .filter(|&(kind, at)| kind != 0 && at > turn - WEEKS_PER_YEAR)
            .map_or(0, |(kind, _)| kind);
        let rights = capital.map_or_else(Vec::new, |c| issue_rights(c, issuer));
        Self {
            venture: matches!(issuer, ShareIssuer::Venture(_)),
            asset: row,
            count,
            price,
            outstanding: outstanding(world, config, issuer),
            change,
            right: rights.first().map_or(0, |r| r.0),
            right_price: rights.first().map_or(Fx::ZERO, |r| r.1),
            rights,
            continent,
        }
    }
}

/// The player's securities.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SharesView {
    pub shares: Vec<HoldingView>,
    pub ventures: Vec<HoldingView>,
    pub shorts: Vec<ShortView>,
}

/// One license (C# `LicenseInfo`); a negative `base_good` is a trade licence kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LicenceView {
    pub base_good: i32,
    pub nation: i32,
    pub expires_turn: i32,
}

/// One nation's or continent's published yearly figures, for the results screen.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StatementView {
    pub turn: i32,
    pub published_year: i32,
    pub nation_total: Vec<i64>,
    /// Raw Fx per nation.
    pub reserve_ratio: Vec<i64>,
    pub loan_rate: Vec<i64>,
    pub continent_total: Vec<i64>,
    pub price_index: Vec<i64>,
    pub inflation: Vec<i64>,
    /// Per nation, three lenders each (postal bank, trade bank, national bank): what each was owed.
    pub lender_lent: Vec<i64>,
    /// Per nation, not per bank: its two private banks together. Time deposits owed, fund value,
    /// their own coins. A bank's own figures are in `PrivateBanksView`.
    pub term_deposits: Vec<i64>,
    pub fund_value: Vec<i64>,
    pub bank_capital: Vec<i64>,
    /// Weekly money records: (turn, per-nation totals).
    pub records: Vec<(i32, Vec<i64>)>,
}

pub fn purse(ctx: &SimContext) -> PurseView {
    let p = ctx.world.get::<PlayerState>();
    let nodes = ctx.services.get::<NodeTable>();
    let loans = ctx.world.get::<LoanTable>();
    let bonds = ctx.world.get::<BondTable>();
    PurseView {
        node: p.node,
        on_the_road: p.is_travelling(),
        local_continent: nodes.continent[p.node as usize],
        coins: p.coins.clone(),
        travel_destination: p.travel_destination,
        arrival_turn: p.arrival_turn,
        // Like the parked coins, the part that open purchases will draw is already spent.
        deposits: (0..ctx.world.get::<BankState>().player_deposit.len())
            .map(|nation| free_deposit(ctx, nation))
            .collect(),
        loans: (0..loans.count())
            .map(|r| LoanView {
                lender: loans.lender[r],
                nation: loans.owed(r).lender.nation(&ctx.world),
                balance: loans.balance[r],
                weekly_payment: loans.weekly_payment[r],
                due: loans.due[r],
                overdue_weeks: loans.overdue_weeks[r],
            })
            .collect(),
        bonds: (0..bonds.count())
            .filter(|&r| bonds.holder[r] == BOND_PLAYER_HOLDER && bonds.face[r] != 0)
            .map(|r| (bonds.issuer[r], bonds.face[r]))
            .collect(),
    }
}

pub fn cargo(ctx: &SimContext) -> CargoView {
    let cargo = ctx.world.get::<CargoTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let mut warehouses = Vec::new();
    for f in 0..facilities.count() {
        if facilities.owner[f] != OWNER_PLAYER && facilities.warehouse_claim_until[f] < 0 {
            continue;
        }
        let holder = warehouse_holder(f as i32);
        for (good, stored) in cargo.collect(holder) {
            let quantity = if facilities.warehouse_claim_until[f] < 0 {
                stored
            } else {
                cargo.untitled_quantity(holder, good)
            };
            if quantity > 0 {
                warehouses.push((f as i32, good, quantity));
            }
        }
    }
    let ship = ctx.world.get::<PlayerShip>();
    CargoView {
        cart: cargo.collect(PLAYER_CART),
        warehouses,
        ship_owned: ship.owned,
        ship_docked_at: ship.docked_at,
    }
}

/// Every standing supply contract.
pub fn contracts(ctx: &SimContext) -> Vec<ContractView> {
    let c = ctx.world.get::<ContractTable>();
    let markets = ctx.world.get::<crate::economy::MarketStore>();
    (0..c.count())
        .map(|r| ContractView {
            seller: c.seller[r],
            buyer: c.buyer[r],
            from_node: c.from_node[r],
            to_node: c.to_node[r],
            good: markets.cell_good[c.from_cell[r] as usize],
            quantity: c.quantity[r],
            unit_price: c.unit_price[r],
            end_turn: c.end_turn[r],
            prepaid: c.prepaid[r],
        })
        .collect()
}

pub fn shares(ctx: &SimContext) -> SharesView {
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let world = &ctx.world;
    let table = world.get::<ShareTable>();
    let shares = (0..table.count())
        .filter(|&s| table.holder[s] == PLAYER_HOLDER && table.count[s] > 0)
        .map(|s| {
            let f = table.facility[s];
            let price = share_price(world, r, f as usize);
            HoldingView::of(world, r, ShareIssuer::Facility(f), (table.count[s], price))
        })
        .collect();
    let v = world.get::<VentureTable>();
    let ventures = (0..v.count())
        .filter(|&i| v.player_shares[i] > 0)
        .map(|i| {
            let price = venture_price(world, &r.db.config, i);
            let issuer = ShareIssuer::Venture(i as i32);
            HoldingView::of(world, r, issuer, (v.player_shares[i], price))
        })
        .collect();
    SharesView {
        shares,
        ventures,
        shorts: shorts::shorts(ctx, r),
    }
}

/// The player's licenses, goods and trade licences alike (C# `LicenseSystem.Collect` keeps only
/// goods; filter on `base_good >= 0` for that list).
pub fn licences(ctx: &SimContext) -> Vec<LicenceView> {
    let l = ctx.world.get::<LicenseTable>();
    (0..l.count())
        .map(|r| LicenceView {
            base_good: l.base_good[r],
            nation: l.nation[r],
            expires_turn: l.expires_turn[r],
        })
        .collect()
}

pub fn statement(ctx: &SimContext) -> StatementView {
    let f = ctx.world.get::<FinanceState>();
    StatementView {
        turn: ctx.turn(),
        published_year: f.published_year,
        nation_total: f.published_nation_total.clone(),
        reserve_ratio: f.published_reserve_ratio.clone(),
        loan_rate: f.published_loan_rate.clone(),
        continent_total: f.published_continent_total.clone(),
        price_index: f.published_price_index.clone(),
        inflation: f.published_inflation.clone(),
        lender_lent: f.published_lender_lent.clone(),
        term_deposits: f.published_term_deposits.clone(),
        fund_value: f.published_fund_value.clone(),
        bank_capital: f.published_bank_capital.clone(),
        records: f
            .records
            .iter()
            .map(|r| (r.turn, r.nation_total.clone()))
            .collect(),
    }
}

/// One node of the world map, in simulation node order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapNodeView {
    pub id: i32,
    pub key: String,
    pub name: String,
    /// `WorldLevel` as its number: 0 continent, 1 nation, 2 region, 3 city, 4 village.
    pub level: u8,
    /// Parent node, -1 for continents.
    pub parent: i32,
    pub continent: i32,
    /// The node's tags in the order of `GameDatabase::tags()`; empty for nodes without tags.
    pub tags: Vec<String>,
}

/// One directed route.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapRouteView {
    pub from: i32,
    pub to: i32,
    pub turns: i32,
    /// `RouteTerrain` as its number: 0 road, 1 mountain, 2 river, 3 sea, 4 trail.
    pub terrain: u8,
    pub trail: bool,
    /// The tiles `(q, r)` of a route over land, from start to end, both included. Empty for a
    /// water route and in a map whose tiles hold no roads: the map data has no path for it.
    pub tiles: Vec<[i32; 2]>,
}

/// The world's nodes and routes. The map data has no coordinates; the front end lays it out.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapView {
    pub nodes: Vec<MapNodeView>,
    pub routes: Vec<MapRouteView>,
}

/// One tradable item: base good at one grade.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GoodView {
    pub id: i32,
    /// `base_key@grade`.
    pub key: String,
    pub base_price: i32,
    /// Whether some nation can make it or it is in trade; lists show no other (era change C3).
    pub known: bool,
}

pub fn map(ctx: &SimContext) -> MapView {
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<crate::world::RouteTable>();
    let db = &ctx.services.database;
    MapView {
        nodes: (0..nodes.count() as i32)
            .map(|n| MapNodeView {
                id: n,
                key: nodes.key_of(n).to_string(),
                name: nodes.name_of(n).to_string(),
                level: nodes.level[n as usize],
                parent: nodes.parent[n as usize],
                continent: nodes.continent[n as usize],
                tags: db
                    .tags()
                    .iter()
                    .filter(|t| {
                        db.tag_bit(t)
                            .is_some_and(|bit| nodes.tag_mask[n as usize] & bit != 0)
                    })
                    .cloned()
                    .collect(),
            })
            .collect(),
        routes: (0..routes.from.len())
            .map(|r| MapRouteView {
                from: routes.from[r],
                to: routes.to[r],
                turns: routes.travel_turns[r],
                terrain: routes.terrain[r],
                trail: routes.is_trail(r),
                tiles: trails::path(ctx, r),
            })
            .collect(),
    }
}

pub fn goods(ctx: &SimContext) -> Vec<GoodView> {
    ctx.services
        .database
        .goods
        .iter()
        .map(|g| GoodView {
            id: g.id.0,
            key: g.key(),
            base_price: g.base_price,
            known: is_known(&ctx.world, &ctx.services.database, g),
        })
        .collect()
}

/// Indicative price of the dealer where the player is; executable quantity and payment come from
/// the sale preview.
pub fn sell_offer(ctx: &SimContext, price: i32) -> i32 {
    let rules = &ctx.services.database.config.dispositions;
    let margin = market_margin(&ctx.world, rules, ctx.world.get::<PlayerState>().node);
    crate::economy::markets::dealer_offer(price, margin)
}

/// A merchant group on the road: from the node it left, to where it arrives, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CaravanView {
    pub from: i32,
    pub to: i32,
    pub arrival_turn: i32,
}

/// Every merchant group travelling now, in agent order (the map animates them).
pub fn caravans(ctx: &SimContext) -> Vec<CaravanView> {
    let a = ctx.world.get::<AgentTable>();
    (0..a.count())
        .filter(|&i| a.destination[i] >= 0)
        .map(|i| CaravanView {
            from: a.node[i],
            to: a.destination[i],
            arrival_turn: a.arrival_turn[i],
        })
        .collect()
}

/// One request the player reads on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RequestView {
    /// Stable id: `TakeRequest.request` refers to it, and it holds across turns.
    pub id: i32,
    pub node: i32,
    pub good: i32,
    pub min_grade: u8,
    /// Units free to take.
    pub open: i64,
    /// Coins a unit.
    pub reward: i64,
    pub deadline: i32,
    /// -1 without a way.
    pub turns_away: i32,
    /// 0 a facility, 1 a town, 2 a building site.
    pub poster_kind: u8,
    /// The guild that received it (a row of the groups); -1 for none.
    pub guild: i32,
    /// Whether the player can take it from here.
    pub take: Take,
}

/// The lot the player holds, with the same fields a scenario contract shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LotView {
    pub id: i32,
    pub good: i32,
    pub quantity: i64,
    pub node: i32,
    /// Coins a unit.
    pub reward: i64,
    pub deadline_week: i32,
    pub bond: i64,
    /// Units of the good in the cart that fill no request: bought where it was on order.
    pub barred: i64,
}

/// A facility of the player and whether it posts requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PostingView {
    pub facility: i32,
    pub node: i32,
    pub on: bool,
}

/// The player's board screen.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BoardView {
    /// On a tile without a settlement or on a trip: the list is read and nothing can be taken.
    pub on_the_road: bool,
    pub requests: Vec<RequestView>,
    pub lot: Option<LotView>,
    pub facilities: Vec<PostingView>,
}

/// Units of the good in the player's cart that fill no request.
pub fn barred_units(ctx: &SimContext, good: i32) -> i64 {
    let cargo = ctx.world.get::<CargoTable>();
    i64::from(cargo.on_order_quantity(PLAYER_CART, good))
}

/// What the player reads on the board: the player's own continent first, then by deadline.
fn read_board(ctx: &SimContext) -> Vec<RequestView> {
    use crate::agents::requests::{request_id, RequestBoard};
    use crate::commands::requests::{is_own, read_entries, take_here, turns_away};
    let board = ctx.world.get::<RequestBoard>();
    let continent = &ctx.services.get::<NodeTable>().continent;
    let home = continent[ctx.world.get::<PlayerState>().node as usize];
    let mut lines: Vec<RequestView> = read_entries(ctx)
        .map(|r| (r, board.requests()[r]))
        .filter(|(_, q)| ctx.turn() < q.deadline && !is_own(&ctx.world, q.poster))
        .map(|(r, q)| RequestView {
            id: request_id(q.poster, q.good),
            node: q.node,
            good: q.good,
            min_grade: q.min_grade as u8,
            open: q.open,
            reward: q.reward,
            deadline: q.deadline,
            turns_away: turns_away(ctx, q.node).unwrap_or(-1),
            poster_kind: q.poster.parts().0 as u8,
            guild: q.guild,
            take: take_here(ctx, r),
        })
        .collect();
    let abroad = |line: &RequestView| continent[line.node as usize] != home;
    lines.sort_by_key(|line| (abroad(line), line.deadline, line.id));
    lines
}

/// The board as the player reads it, the player's lot and the player's facilities with their opt-in
/// flag.
pub fn requests(ctx: &SimContext) -> BoardView {
    use crate::agents::requests::{request_id, RequestBoard};
    let board = ctx.world.get::<RequestBoard>();
    let lot = board.player_lot().map(|l| {
        let q = board.requests()[l.request];
        LotView {
            id: request_id(q.poster, q.good),
            good: q.good,
            quantity: l.units,
            node: q.node,
            reward: q.reward,
            deadline_week: q.deadline,
            bond: l.bond,
            barred: barred_units(ctx, q.good),
        }
    });
    let facilities = ctx.world.get::<FacilityTable>();
    let postings = (0..facilities.count())
        .filter(|&f| facilities.owner[f] == OWNER_PLAYER && facilities.level[f] > 0)
        .map(|f| PostingView {
            facility: f as i32,
            node: facilities.node[f],
            on: board.is_opted_in(f as i32),
        })
        .collect();
    BoardView {
        on_the_road: ctx.world.get::<PlayerState>().is_travelling(),
        requests: read_board(ctx),
        lot,
        facilities: postings,
    }
}
