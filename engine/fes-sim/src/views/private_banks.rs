//! What the player sees of the private banks (Plan 4a Task 11). Rates are `Fx`; every amount is in
//! coins.
//!
//! The view reads the world as it stands. The quarterly finance record is taken during the finance
//! phase, before the turn's last steps, so a record and the view after the same turn may differ by
//! what those steps move: bank capital, and fund value where share prices move (choice 7, accepted).
use crate::agents::asset_prices::{Refs, PLAYER_HOLDER};
use crate::agents::balance_sheet::credit_limit_at;
use crate::agents::banks::BankState;
use crate::agents::finance::{event_kind::CREDIT_CRUNCH, FinanceState};
use crate::agents::groups::KIND_POSTAL_BANK;
use crate::agents::private_banks::deposits::{paying_account, player_deposit_in};
use crate::agents::private_banks::fund::{fund_value, unit_value, units_held, FundTable};
use crate::agents::private_banks::lender::{column, lendable, lent_by_lender, loan_rate, LenderId};
use crate::agents::private_banks::postal::{has_post_office, nation_at, office_nation};
use crate::agents::private_banks::shares::{
    book_capital, policy, proceeds_of, share_price, BankShareTable, POLICY_MAX, POLICY_MIN,
};
use crate::agents::private_banks::term::{advertised_rate, TermBuckets, TermDeposits};
use crate::agents::private_banks::{resolution, BankPolicy, PrivateBanks};
use crate::agents::share_capital::{ShareCapital, ShareIssuer};
use crate::agents::{BillRoom, CustodyTable, GroupTable, MoneyOrders, PlayerState, PurseState};
use crate::clock::WEEKS_PER_YEAR;
use crate::commands::bank::loan_refusal;
use crate::commands::support::{local_continent, player_has_company};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

/// The banks of the node the player is at, then every private bank, by nation, postal before trade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PrivateBanksView {
    pub here: BankHere,
    pub banks: Vec<BankView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankHere {
    /// On the road the settlement last left or passed.
    pub node: i32,
    /// On a tile without a settlement or on a trip: there is no counter.
    pub on_the_road: bool,
    /// -1 on the road and where the node belongs to no nation; then every field below is false,
    /// 0, -1 or empty.
    pub nation: i32,
    pub national_branch: bool,
    /// The player has a company.
    pub national_open: bool,
    /// The player's custody deposit in this nation.
    pub custody: i64,
    pub policy_rate: Fx,
    /// The most the player's company can borrow as a policy loan now.
    pub policy_room: i64,
    /// Why the borrow command refuses a policy loan here now; empty when it would take one.
    pub policy_refused: String,
    /// Group ids of this nation's two banks.
    pub postal: i32,
    pub trade: i32,
    pub postal_branch: bool,
    pub trade_branch: bool,
    pub post_office: bool,
    pub main_bank: i32,
    /// The `LenderId` of the deposit that can pay for goods here (>= 0 national custody, < 0 a
    /// private bank), none when there is none.
    pub pay_bank: Option<i32>,
    pub order_fee_permille: i32,
    /// Nodes a money order can be sent to from here; empty without a post office.
    pub order_destinations: Vec<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankView {
    /// Group id.
    pub bank: i32,
    pub kind: u8,
    pub nation: i32,
    /// A `LenderId`.
    pub lender: i32,
    pub capital: i64,
    pub book_capital: i64,
    pub share_price: Fx,
    pub shares_outstanding: i64,
    /// The latest `ShareChange` of the last 52 weeks, 0 for none.
    pub share_event: u8,
    /// (holder, shares).
    pub holders: Vec<(i32, i64)>,
    /// The coins the last dividend paid all holders together, as saved when it was paid.
    pub last_dividend: i64,
    /// The most shares the player may hold.
    pub share_cap: i64,
    pub loan_rate: Fx,
    /// From its own capital alone, as the quarterly record counts it.
    pub lendable: i64,
    /// Everything it is owed: loans, bills it bought and margin debt.
    pub loans_out: i64,
    /// 0 lending, 1 stopped by a credit crunch, 2 stopped under its capital floor.
    pub lending: u8,
    pub under_floor_weeks: i32,
    /// The most the player can borrow here now: 0 where the borrow command refuses (no branch where
    /// the player stands, travelling included; a loan of this bank
    /// still open; a credit crunch) or while it does not lend. It counts the time deposits that outlast the loan the
    /// player would take, so it can be above `lendable`; it is never above the credit limit.
    pub loan_room: i64,
    /// Why the borrow command refuses a loan here now; empty when it would take one.
    pub loan_refused: String,
    pub demand_deposits: i64,
    /// (weeks, advertised rate) of each time deposit on offer.
    pub terms: Vec<(i32, Fx)>,
    /// Of all its time deposits, the share now out on loan.
    pub term_lent_permille: i32,
    /// (matures, idle, lent).
    pub buckets: Vec<(i32, i64, i64)>,
    pub fund_value: i64,
    pub fund_units: i64,
    pub unit_value: Fx,
    pub fund_fee_permille: i32,
    pub guarantee_reserve: i64,
    pub guaranteed_face: i64,
    pub policy: BankPolicy,
    pub policy_min: BankPolicy,
    pub policy_max: BankPolicy,
    pub player: PlayerAtBank,
    /// Its terms for margin credit (K2: the bank's terms, not law).
    pub margin_terms: super::MarginTerms,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerAtBank {
    pub deposit: i64,
    /// (matures, principal).
    pub term_deposits: Vec<(i32, i64)>,
    pub units: i64,
    pub units_value: i64,
    pub shares: i64,
    /// (issuer, count) for companies of this nation. The bank shares above are separate.
    pub company_shares: Vec<(i32, i64)>,
    /// New shares the player may still take up, and their price; 0 when none.
    pub right: i64,
    pub right_price: Fx,
    /// (count, price, lapse turn) in exercise order. The first entry supplies right and right_price.
    pub rights: Vec<(i64, Fx, i32)>,
    /// What the bank's last dividend paid the player.
    pub last_dividend: i64,
    /// (to_node, amount) of the money orders waiting to be collected; postal bank only.
    pub orders: Vec<(i32, i64)>,
}

/// The yearly figures a nation publishes of one of its private banks (spec 7).
pub(crate) struct BankFigures {
    /// What its depositors are owed on time deposits.
    pub term_deposits: i64,
    pub fund_value: i64,
    /// Its group account.
    pub capital: i64,
}

fn refs(ctx: &SimContext) -> Refs<'_> {
    Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    }
}

/// (matures, idle, lent) of `bank`'s time deposits, earliest first.
fn buckets_of(world: &WorldState, bank: i32) -> Vec<(i32, i64, i64)> {
    let buckets = world.get::<TermBuckets>();
    let mut by_week = BTreeMap::<i32, (i64, i64)>::new();
    for b in (0..buckets.count()).filter(|&b| buckets.bank[b] == bank) {
        let sums = by_week.entry(buckets.matures[b]).or_default();
        sums.0 += buckets.idle[b];
        sums.1 += buckets.lent[b];
    }
    let rows = by_week.into_iter();
    rows.map(|(matures, (idle, lent))| (matures, idle, lent))
        .collect()
}

fn fund_row(world: &WorldState, bank: i32) -> Option<usize> {
    world.get::<FundTable>().of_bank(bank)
}

pub(crate) fn bank_figures(world: &WorldState, r: Refs, bank: i32) -> BankFigures {
    let owed = buckets_of(world, bank).iter().map(|b| b.1 + b.2).sum();
    BankFigures {
        term_deposits: owed,
        fund_value: fund_row(world, bank).map_or(0, |fund| fund_value(world, r, fund)),
        capital: world.get::<GroupTable>().cash[bank as usize],
    }
}

/// The face of the bills `bank` guarantees.
pub(crate) fn guaranteed_face(world: &WorldState, bank: i32) -> i64 {
    let bills = world.get::<BillRoom>().secured.iter();
    let guaranteed = bills.filter(|bill| bill.guarantor == bank);
    guaranteed.map(|bill| bill.face).sum()
}

/// The purse that holds the player's deposits, units and orders in `nation`.
fn purse_in(world: &WorldState, nation: i32) -> Account {
    Account::Player(world.get::<PurseState>().continent_of(nation as usize))
}

/// What the player's collateral and `lender`'s money allow as a new loan now, or 0 and the reason
/// the borrow command gives.
fn loan_room(ctx: &SimContext, lender: LenderId) -> (i64, String) {
    if let Err(refusal) = loan_refusal(ctx, lender) {
        return (0, refusal.reject().map_or_else(String::new, |r| r.text));
    }
    let (world, r) = (&ctx.world, refs(ctx));
    let last_week = Some(ctx.turn() + r.db.config.loan_term_weeks);
    let continent = local_continent(ctx) as i32;
    let room =
        credit_limit_at(world, r, continent, lender).min(lendable(world, r, lender, last_week));
    (room, String::new())
}

fn player_at(world: &WorldState, bank: i32, nation: i32, postal: bool) -> PlayerAtBank {
    let purse = purse_in(world, nation);
    let (buckets, deposits) = (world.get::<TermBuckets>(), world.get::<TermDeposits>());
    let mut term_deposits: Vec<(i32, i64)> = (0..deposits.count())
        .filter(|&d| deposits.holder[d] == purse)
        .map(|d| (deposits.bucket[d] as usize, deposits.principal[d]))
        .filter(|&(b, _)| buckets.bank[b] == bank)
        .map(|(b, principal)| (buckets.matures[b], principal))
        .collect();
    term_deposits.sort_unstable();
    let fund = fund_row(world, bank);
    let units = fund.map_or(0, |fund| units_held(world, fund, purse));
    let price = fund.map_or(Fx::ZERO, |f| {
        Fx::from_raw(world.get::<FundTable>().price[f])
    });
    let rights = super::issue_rights(world.get::<ShareCapital>(), ShareIssuer::Bank(bank));
    let orders = world.get::<MoneyOrders>();
    let waiting = (0..orders.amount.len())
        .filter(|&o| postal && orders.from[o] == purse)
        .filter(|&o| nation_at(world, orders.to_node[o]) == nation)
        .map(|o| (orders.to_node[o], orders.amount[o]));
    PlayerAtBank {
        deposit: player_deposit_in(world, Account::BankVault(bank)),
        term_deposits,
        units,
        units_value: proceeds_of(price, units),
        shares: world.get::<BankShareTable>().held(bank, PLAYER_HOLDER),
        company_shares: crate::agents::companies::shares::holdings(world, PLAYER_HOLDER)
            .filter(|&(g, _)| crate::agents::companies::shares::nation(world, g) == nation)
            .collect(),
        right: rights.first().map_or(0, |r| r.0),
        right_price: rights.first().map_or(Fx::ZERO, |r| r.1),
        rights,
        last_dividend: world.get::<PrivateBanks>().player_dividend[bank as usize],
        orders: waiting.collect(),
    }
}

fn bank_view(ctx: &SimContext, bank: i32, lent: &[i64]) -> BankView {
    let (world, r) = (&ctx.world, refs(ctx));
    let config = &r.db.config;
    let banks = world.get::<PrivateBanks>();
    let (g, nation) = (bank as usize, banks.nation_of(bank));
    let kind = world.get::<GroupTable>().kind[g];
    let lender = LenderId::bank(bank);
    let outstanding = banks.shares_outstanding[g];
    let turn = ctx.turn();
    let (change, changed) = banks.share_change[g];
    let buckets = buckets_of(world, bank);
    let (idle, out): (i64, i64) = buckets.iter().fold((0, 0), |(i, l), b| (i + b.1, l + b.2));
    let fund = fund_row(world, bank);
    let figures = bank_figures(world, r, bank);
    let lending = if resolution::resting(world, bank) {
        2
    } else {
        u8::from(world.get::<FinanceState>().event_of(nation as usize) == CREDIT_CRUNCH)
    };
    let terms = config.bank_term_weeks.iter();
    let (loan_room, loan_refused) = loan_room(ctx, lender);
    BankView {
        bank,
        kind,
        nation,
        lender: lender.0,
        capital: figures.capital,
        book_capital: book_capital(world, r, bank),
        share_price: share_price(world, r, bank),
        shares_outstanding: outstanding,
        share_event: if change != 0 && changed > turn - WEEKS_PER_YEAR {
            change
        } else {
            0
        },
        holders: world.get::<BankShareTable>().holders(bank),
        last_dividend: banks.dividend[g].0,
        share_cap: if kind == KIND_POSTAL_BANK {
            outstanding / 2
        } else {
            outstanding
        },
        loan_rate: loan_rate(world, lender),
        lendable: lendable(world, r, lender, None),
        loans_out: lent[column(world, lender)],
        lending,
        under_floor_weeks: banks.weeks_under[g],
        loan_room,
        loan_refused,
        demand_deposits: world.get::<CustodyTable>().vault[g],
        terms: terms
            .map(|&weeks| (weeks, advertised_rate(world, config, bank, weeks)))
            .collect(),
        term_lent_permille: if idle + out > 0 {
            (out * 1000 / (idle + out)) as i32
        } else {
            0
        },
        buckets,
        fund_value: figures.fund_value,
        fund_units: fund.map_or(0, |f| world.get::<FundTable>().units[f]),
        unit_value: fund.map_or(Fx::ONE, |f| unit_value(world, r, f)),
        fund_fee_permille: config.bank_fund_fee_permille,
        guarantee_reserve: Account::BankGuarantee(bank).spendable(world).unwrap_or(0),
        guaranteed_face: guaranteed_face(world, bank),
        margin_terms: super::MarginTerms::of(config),
        policy: policy(world, config, bank),
        policy_min: POLICY_MIN,
        policy_max: POLICY_MAX,
        player: player_at(world, bank, nation, kind == KIND_POSTAL_BANK),
    }
}

/// The counters of the node the player is at.
fn here(ctx: &SimContext) -> BankHere {
    let (world, r) = (&ctx.world, refs(ctx));
    let player = world.get::<PlayerState>();
    let (node, on_the_road) = (player.node, player.is_travelling());
    let nation = if on_the_road {
        -1
    } else {
        nation_at(world, node)
    };
    if nation < 0 {
        return BankHere {
            node,
            on_the_road,
            nation: -1,
            postal: -1,
            trade: -1,
            main_bank: -1,
            ..BankHere::default()
        };
    }
    let banks = world.get::<PrivateBanks>();
    let [postal, trade] = banks.of_nation(nation);
    let national = LenderId::national(nation);
    let post_office = has_post_office(world, node);
    let places = 0..r.nodes.count() as i32;
    let destinations = places.filter(|&to| to != node && office_nation(world, to) == nation);
    let pays = paying_account(world, r, node).map(|account| match account {
        Account::BankVault(bank) => LenderId::bank(bank).0,
        _ => national.0,
    });
    let (policy_room, policy_refused) = loan_room(ctx, national);
    BankHere {
        node,
        on_the_road,
        nation,
        national_branch: r.banks.branch_nation(r.nodes, node) == nation,
        national_open: player_has_company(world),
        custody: world.get::<BankState>().player_deposit[nation as usize],
        policy_rate: loan_rate(world, national),
        policy_room,
        policy_refused,
        postal,
        trade,
        postal_branch: banks.has_branch(r.nodes, r.banks, postal, node),
        trade_branch: banks.has_branch(r.nodes, r.banks, trade, node),
        post_office,
        main_bank: banks.player_main_bank[nation as usize],
        pay_bank: pays,
        order_fee_permille: if post_office {
            r.db.config.post_order_fee_permille
        } else {
            0
        },
        order_destinations: if post_office {
            destinations.collect()
        } else {
            Vec::new()
        },
    }
}

/// Everything the bank screens show (spec 7, E3).
pub fn private_banks(ctx: &SimContext) -> PrivateBanksView {
    let r = refs(ctx);
    let lent = lent_by_lender(&ctx.world, r.nodes, r.banks);
    let banks = ctx.world.get::<PrivateBanks>();
    let all = (0..banks.postal.len() as i32).flat_map(|nation| banks.of_nation(nation));
    PrivateBanksView {
        here: here(ctx),
        banks: all.map(|bank| bank_view(ctx, bank, &lent)).collect(),
    }
}
