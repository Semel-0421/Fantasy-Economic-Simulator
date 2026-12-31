//! The references that must lapse before a former workshop's number can be used again.
use crate::stats::Account;

pub(crate) fn mark(used: &mut [bool], row: i32) {
    if let Some(flag) = used.get_mut(row as usize) {
        *flag = true;
    }
}
pub(crate) fn mark_account(used: &mut [bool], owner: Account) {
    if let Account::Facility(f) = owner {
        mark(used, f);
    }
}

use super::{FacilityTable, NewFacility};
use crate::agents::{
    private_banks::{
        fund::FundUnits,
        term::{TermDeposits, TermFunding},
    },
    production::{bankruptcy::restart_facility, job::bill_holder_facility},
    receipts::ReceiptBook,
    regional_guilds::books::GuildBooks,
    share_capital::ShareCapital,
    share_income::ShareIncome,
    AuctionTable, BillRoom, BillTable, CargoTable, ContractTable, IncomeTaxState, InputStore,
    LandState, MoneyOrders, NpcLoanTable, RequestBoard, ShareTable, ShortTable,
};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::Services;
use crate::economy::{mining_rights::MiningRights, MarketStore};
use crate::seasons::crops::StandingCrops;
use crate::stats::set_facility_title;
use crate::world::{TileWorks, WorldState};
use crate::SimClock;

struct RowTable {
    name: &'static str,
    referred: fn(&WorldState, &mut [bool]),
    clear: fn(&mut WorldState, usize),
    #[cfg(any(test, feature = "testing"))]
    dump: fn(&WorldState, usize) -> String,
}

// References are checked for all candidates together. Only the chosen row is cleared.
macro_rules! section {
    ($key:literal, $ty:ty) => {
        section!($key, $ty, |w, used| if let Some(t) = w.try_get::<$ty>() {
            t.referred_facilities(used)
        })
    };
    ($key:literal, $ty:ty, $refs:expr) => {
        RowTable {
            name: $key,
            referred: $refs,
            clear: |w, f| {
                if let Some(t) = w.try_get_mut::<$ty>() {
                    t.clear_facility(f);
                }
            },
            #[cfg(any(test, feature = "testing"))]
            dump: |w, f| {
                w.try_get::<$ty>()
                    .map_or_else(String::new, |t| t.facility_dump(f))
            },
        }
    };
}

macro_rules! guard {
    ($key:literal,$check:expr) => {{
        const CHECK: fn(&WorldState, &mut [bool]) = $check;
        RowTable {
            name: $key,
            referred: CHECK,
            clear: |_, _| {},
            #[cfg(any(test, feature = "testing"))]
            dump: |w, f| {
                let mut flags = vec![false; f + 1];
                CHECK(w, &mut flags);
                flags[f].to_string()
            },
        }
    }};
}

fn mark_rows(used: &mut [bool], rows: &[i32]) {
    for &f in rows {
        mark(used, f);
    }
}
fn mark_accounts(used: &mut [bool], accounts: &[Account]) {
    for &a in accounts {
        mark_account(used, a);
    }
}

const ROW_TABLES: &[RowTable] = &[
    guard!("agents.land", |w, used| {
        let LandState {
            plots: _,
            used: _,
            player_plots: _,
            redeveloped: _,
            closed,
        } = w.get::<LandState>();
        for plot in closed {
            mark(used, plot.facility);
        }
    }),
    guard!("agents.npc_loans", |w, used| {
        let NpcLoanTable {
            borrower,
            lender: _,
            balance: _,
            capital_part: _,
            interest: _,
            weekly_payment: _,
            due: _,
            overdue_weeks: _,
            rate: _,
        } = w.get::<NpcLoanTable>();
        mark_rows(used, borrower);
    }),
    guard!("agents.auctions", |w, used| {
        let AuctionTable {
            facility,
            lender: _,
            closes_turn: _,
            reserve_price: _,
            player_bid: _,
            for_player_loan: _,
        } = w.get::<AuctionTable>();
        mark_rows(used, facility);
    }),
    guard!("agents.bills", |w, used| {
        let BillTable {
            holder,
            purse: _,
            face: _,
            due_turn: _,
        } = w.get::<BillTable>();
        for &h in holder {
            if let Some(id) = bill_holder_facility(0).checked_sub(h) {
                mark(used, id);
            }
        }
    }),
    guard!("agents.bill_room", |w, used| w
        .get::<BillRoom>()
        .referred_facilities(used)),
    guard!("agents.money_orders", |w, used| w
        .get::<MoneyOrders>()
        .referred_facilities(used)),
    guard!("agents.term_funding", |w, used| {
        let TermFunding {
            bank: _,
            borrower,
            bucket: _,
            amount: _,
            due: _,
        } = w.get::<TermFunding>();
        mark_rows(used, borrower);
    }),
    guard!("agents.term_deposits", |w, used| {
        let TermDeposits {
            bucket: _,
            holder,
            principal: _,
        } = w.get::<TermDeposits>();
        mark_accounts(used, holder);
    }),
    guard!(
        "world.works",
        |w, used| if let Some(t) = w.try_get::<TileWorks>() {
            t.referred_facilities(used);
        }
    ),
    guard!("agents.receipts", |w, used| w
        .get::<ReceiptBook>()
        .referred_facilities(used)),
    section!("agents.regional_guilds", GuildBooks),
    section!("agents.cargo", CargoTable),
    section!("agents.requests", RequestBoard),
    section!("economy.markets", MarketStore),
    section!("agents.contracts", ContractTable),
    section!("agents.fund_units", FundUnits),
    section!("agents.shares", ShareTable),
    section!("agents.shorts", ShortTable),
    section!("agents.share_income", ShareIncome),
    section!("agents.share_capital", ShareCapital, |_, _| {}),
    section!("agents.input_store", InputStore),
    section!("agents.standing_crops", StandingCrops),
    section!("economy.mining_rights", MiningRights, |w, used| {
        w.get::<MiningRights>()
            .referred_facilities(used, w.get::<SimClock>().turn);
    }),
    RowTable {
        name: "agents.income_tax",
        referred: |_, _| {},
        clear: |w, f| {
            let cash = w.get::<FacilityTable>().cash[f];
            restart_facility(w.get_mut::<IncomeTaxState>(), f, cash);
        },
        #[cfg(any(test, feature = "testing"))]
        dump: |w, f| {
            let IncomeTaxState {
                facility_start,
                facility_dividends,
                merchant_start: _,
                opened: _,
                last_households: _,
                last_companies: _,
            } = w.get::<IncomeTaxState>();
            format!(
                "{:?}",
                [facility_start, facility_dividends].map(|rows| rows.get(f).copied().unwrap_or(0))
            )
        },
    },
    RowTable {
        name: "stats.history",
        referred: |_, _| {},
        clear: |w, f| {
            w.facility_basis.reset(f);
            w.stats_series.shares.clear_facility(f);
        },
        #[cfg(any(test, feature = "testing"))]
        dump: |w, f| {
            format!(
                "{} {:?}",
                w.stats_series.shares.facility_dump(f),
                w.facility_basis.value(f, w.get::<SimClock>().turn, 10)
            )
        },
    },
    RowTable {
        name: "agents.facilities",
        referred: |_, _| {},
        clear: |_, _| {},
        #[cfg(any(test, feature = "testing"))]
        dump: |w, f| {
            let FacilityTable {
                node,
                def_index,
                owner,
                mode,
                level,
                efficiency,
                cash,
                negative_cash_weeks,
                warehouse_claim_until,
                group,
                loss_years,
                repurposable,
                method,
                method_turn,
                due,
                closed,
            } = w.get::<FacilityTable>();
            format!(
                "{:?}",
                (
                    (
                        node[f],
                        def_index[f],
                        owner[f],
                        mode[f],
                        level[f],
                        efficiency[f],
                        cash[f],
                        negative_cash_weeks[f]
                    ),
                    (
                        warehouse_claim_until[f],
                        group[f],
                        loss_years[f],
                        repurposable[f],
                        method[f],
                        method_turn[f],
                        due[f],
                        closed[f]
                    )
                )
            )
        },
    },
];

fn choose_row(
    world: &WorldState,
    turn: i32,
    rest: i32,
    visited: impl Fn(&RowTable),
) -> Option<usize> {
    let t = world.get::<FacilityTable>();
    let candidates = (0..t.count()).filter(|&f| {
        t.level[f] == 0
            && t.closed[f] >= 0
            && i64::from(turn) - i64::from(t.closed[f]) >= i64::from(rest)
    });
    candidates.clone().next()?;
    let mut used = vec![false; t.count()];
    let (plots, other) = ROW_TABLES.split_first()?;
    debug_assert_eq!(plots.name, "agents.land");
    let scan = |entry: &RowTable, used: &mut [bool]| {
        visited(entry);
        (entry.referred)(world, used);
    };
    scan(plots, &mut used);
    candidates.clone().find(|&f| !used[f])?;
    for entry in other {
        scan(entry, &mut used);
    }
    candidates
        .filter(|&f| !used[f])
        .min_by_key(|&f| (t.closed[f], f))
}

fn reusable_row(world: &WorldState, turn: i32, rest: i32) -> Option<usize> {
    choose_row(world, turn, rest, |_| {})
}

/// A title boundary keeps earlier postings and goods with the previous owner.
fn open_at(
    world: &mut WorldState,
    services: &Services,
    new: NewFacility,
    group: i32,
    reuse: Option<usize>,
) -> usize {
    if let Some(f) = reuse {
        set_facility_title(world, f, new.owner, group);
    }
    let table = world.get_mut::<FacilityTable>();
    // Use the normal constructor even on reuse so a new column can never keep a stale value.
    let at = table.push(new);
    table.group[at] = group;
    let Some(f) = reuse else { return at };
    table.remove_row_swap_back(f);
    for entry in ROW_TABLES {
        (entry.clear)(world, f);
    }
    world
        .get_mut::<ShareCapital>()
        .reset_facility_shares(f, services.database.config.facility_shares);
    f
}

pub(super) fn open_row(
    world: &mut WorldState,
    services: &Services,
    new: NewFacility,
    group: i32,
) -> usize {
    let db = &services.database;
    let reuse = if db.last_era() > 1 {
        let rest = db.config.eras.row_rest_years * WEEKS_PER_YEAR;
        reusable_row(world, world.get::<SimClock>().turn, rest)
    } else {
        None
    };
    open_at(world, services, new, group, reuse)
}

/// Row-local state for comparison by section, without its old numeric id.
#[cfg(any(test, feature = "testing"))]
pub fn facility_row(world: &WorldState, f: usize) -> Vec<(&'static str, String)> {
    ROW_TABLES
        .iter()
        .map(|t| (t.name, (t.dump)(world, f)))
        .collect()
}

#[cfg(test)]
enum NoRow {
    Fields(fn(&WorldState)),
    Reason(&'static str),
}
#[cfg(test)]
const NOT_BY_ROW: &[(&str, NoRow)] = &[
    (
        "agents.eras",
        NoRow::Fields(|w| {
            use crate::agents::eras::TradeState;
            let TradeState {
                in_trade: _,
                figure: _,
                wishes: _,
                curve: _,
                royalties: _,
            } = w.get::<TradeState>();
        }),
    ),
    (
        "agents.asset_markets",
        NoRow::Reason("Quotes for a market, good or nation."),
    ),
    ("agents.bank_shares", NoRow::Reason("The issuer is a bank.")),
    (
        "agents.banks",
        NoRow::Reason("National accounts and claims by group."),
    ),
    (
        "agents.bonds",
        NoRow::Reason("Sovereign or company issuers and securities holders."),
    ),
    (
        "agents.buildings",
        NoRow::Reason("Site and work IDs on the map."),
    ),
    (
        "agents.company_members",
        NoRow::Reason("Members are families, companies or funds. The register rejects facilities."),
    ),
    (
        "agents.company_shares",
        NoRow::Reason("Share capital and holdings by company ID."),
    ),
    (
        "agents.custody",
        NoRow::Reason("The customer check admits only a player or merchant."),
    ),
    (
        "agents.demand_forecast",
        NoRow::Reason("Goods by market cell and recipe."),
    ),
    (
        "agents.development",
        NoRow::Reason("Projects by node and type. The resulting row is in world.works."),
    ),
    ("agents.discontent", NoRow::Reason("Sentiment by place.")),
    (
        "agents.dispositions",
        NoRow::Reason("The character of a ruler, house or group."),
    ),
    (
        "agents.finance",
        NoRow::Reason("Aggregates and financial records."),
    ),
    (
        "agents.fund_venture_shares",
        NoRow::Reason("Fund holdings by venture ID."),
    ),
    ("agents.funds", NoRow::Reason("Fund cash by bank and fund.")),
    (
        "agents.groups",
        NoRow::Reason("Group directory and balances."),
    ),
    ("agents.guidance", NoRow::Reason("Player guidance flags.")),
    (
        "agents.guild_memberships",
        NoRow::Reason("Guilds and members by group."),
    ),
    (
        "agents.known_quotes",
        NoRow::Reason("Prices by location and good."),
    ),
    ("agents.labor", NoRow::Reason("Workers at places.")),
    (
        "agents.licenses",
        NoRow::Reason("Trade licences by jurisdiction and holder."),
    ),
    (
        "agents.loans",
        NoRow::Reason("The borrower's player account is implicit."),
    ),
    (
        "agents.local_rule",
        NoRow::Reason("Houses and rulings by place. A field being built names a type."),
    ),
    (
        "agents.margin",
        NoRow::Reason("Margin balances by jurisdiction."),
    ),
    (
        "agents.merchant_genetics",
        NoRow::Reason("Inherited merchant traits."),
    ),
    (
        "agents.merchants",
        NoRow::Reason("Merchant directory and balances."),
    ),
    (
        "agents.migration",
        NoRow::Reason("Movement of households among places."),
    ),
    (
        "agents.nobles",
        NoRow::Reason("Houses and their purses by node."),
    ),
    (
        "agents.orders",
        NoRow::Reason("Made-to-order goods for a buyer by cell. Production chosen at execution."),
    ),
    (
        "agents.player",
        NoRow::Reason("The player and the journey."),
    ),
    ("agents.policy", NoRow::Reason("Policy by nation and good.")),
    (
        "agents.private_banks",
        NoRow::Reason("Banks and their groups."),
    ),
    ("agents.purses", NoRow::Reason("Node and nation rolls.")),
    (
        "agents.research",
        NoRow::Reason("Knowledge and rights by nation, group and trade."),
    ),
    (
        "agents.ship",
        NoRow::Reason("The player's ship and itinerary."),
    ),
    (
        "agents.short_licences",
        NoRow::Reason("Permits by holder. Outstanding shorts belong to agents.shorts."),
    ),
    (
        "agents.splendour",
        NoRow::Reason("Consumption by household and group."),
    ),
    (
        "agents.term_buckets",
        NoRow::Reason("Bank and term aggregates. Loans and holders have separate sections."),
    ),
    (
        "agents.trade_books",
        NoRow::Reason("Bills, claims and deliveries by guild or dealer group."),
    ),
    (
        "agents.trader_loans",
        NoRow::Reason("State traders' float by node and nation."),
    ),
    (
        "agents.ventures",
        NoRow::Reason("Ventures and voyages. Protected goods aboard are in the guild books."),
    ),
    ("core.clock", NoRow::Reason("Clock and seed.")),
    (
        "core.turn_opening",
        NoRow::Reason("The open turn and exchange budgets."),
    ),
    (
        "economy.coinage",
        NoRow::Reason("Mint ledgers by metal and nation."),
    ),
    (
        "economy.credibility",
        NoRow::Reason("National confidence and its component totals."),
    ),
    (
        "economy.currency",
        NoRow::Reason("Currencies and monetary aggregates."),
    ),
    (
        "economy.fiscal",
        NoRow::Reason("Public finances by nation."),
    ),
    (
        "economy.fresh_groups",
        NoRow::Reason("Household demand by good."),
    ),
    (
        "economy.household_cash",
        NoRow::Reason("Local household balances."),
    ),
    (
        "economy.household_hoards",
        NoRow::Reason("Hoarded goods by household."),
    ),
    (
        "economy.households",
        NoRow::Reason("Household population and needs by node."),
    ),
    (
        "economy.metal_flows",
        NoRow::Reason("National purchases and metal flows."),
    ),
    (
        "economy.modifiers",
        NoRow::Reason("Price and production modifiers by place or good."),
    ),
    (
        "economy.player_hoards",
        NoRow::Reason("Hoarded goods of the player."),
    ),
    (
        "economy.treasure",
        NoRow::Reason("Treasure balances by place."),
    ),
    (
        "economy.week_demand",
        NoRow::Reason("Weekly demand by market cell."),
    ),
    (
        "stats.merchant_exits",
        NoRow::Reason("Departures and merchant estates counted by cause."),
    ),
    ("world.roads", NoRow::Reason("Route condition and tolls.")),
    (
        "world.start_mark",
        NoRow::Reason("Prehistory events name their original workshops only as history."),
    ),
    ("world.tile_roads", NoRow::Reason("Roads by tile.")),
    (
        "scenario.run",
        NoRow::Reason("Snapshot marker with an empty payload."),
    ),
];

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
