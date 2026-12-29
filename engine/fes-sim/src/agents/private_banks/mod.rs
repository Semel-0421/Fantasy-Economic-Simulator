//! The two private banks of every nation (Plan 4a): a postal bank and a trade bank. A bank is an
//! interest group whose cash is its own capital; its customers' coins are in accounts of their own.
pub mod deposits;
pub mod fund;
pub mod fund_shorts;
pub mod guarantee;
pub mod invest;
pub mod lender;
pub mod postal;
pub mod resolution;
pub mod shares;
pub mod system;
pub mod term;
pub mod types;

use super::columns::{read_list, write_col, Elem};
use super::groups::{is_bank, GroupTable, KIND_POSTAL_BANK, KIND_TRADE_BANK};
use super::seeding::seed_column;
use super::AgentTable;
use crate::context::SimContext;
use crate::error::SimError;
use crate::module::SimBuilder;
use crate::stats::Account;
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use deposits::CustodyTable;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;
use fund::{FundTable, FundUnits, FundVentureShares};
use postal::MoneyOrders;
pub use shares::BankPolicy;
use term::{TermBuckets, TermDeposits, TermFunding};

/// Which groups are banks, what each started with, its shares, its policy and what its screens show
/// of its last share change and dividend (`agents.private_banks`, version 4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrivateBanks {
    /// Per nation: the postal bank's group.
    pub postal: Vec<i32>,
    /// Per nation: the trade bank's group.
    pub trade: Vec<i32>,
    /// Per group there was at the start: a bank's start capital, else 0.
    pub start_capital: Vec<i64>,
    /// Per nation: the player's dealing account there (Change C): a private bank's group (its
    /// vault), `fund::fund_holder` of one (its fund), `deposits::MAIN_NATIONAL`, or -1 for none.
    pub player_main_bank: Vec<i32>,
    /// Per group: a bank's shares outstanding, else 0.
    pub shares_outstanding: Vec<i64>,
    /// Per group: the consecutive weeks a bank has been under its capital floor.
    pub weeks_under: Vec<i32>,
    /// Per group: a bank's book capital after the last quarter's payouts.
    pub quarter_book: Vec<i64>,
    /// Per group: a trade bank's policy, its type's or the one a controlling player set.
    pub policy: Vec<BankPolicy>,
    /// Per group: a bank's latest `ShareChange` (0 none) and its turn.
    pub share_change: Vec<(u8, i32)>,
    /// Per group: the coins a bank's last dividend paid all holders together, and its turn.
    pub dividend: Vec<(i64, i32)>,
    /// Per group: what the bank's last dividend paid the player.
    pub player_dividend: Vec<i64>,
}

impl PrivateBanks {
    /// The postal bank, then the trade bank.
    pub fn of_nation(&self, nation: i32) -> [i32; 2] {
        [self.postal[nation as usize], self.trade[nation as usize]]
    }

    /// The nation a bank belongs to, or -1 for a group that is no bank.
    pub fn nation_of(&self, group: i32) -> i32 {
        (0..self.postal.len() as i32)
            .find(|&nation| self.of_nation(nation).contains(&group))
            .unwrap_or(-1)
    }

    pub fn has_branch(&self, nodes: &NodeTable, banks: &NodeBanks, group: i32, node: i32) -> bool {
        let nation = banks.branch_nation(nodes, node);
        nation >= 0 && self.nation_of(group) == nation
    }
}

/// The last dividend is saved as the coins paid all holders; version 3 held the same column as
/// coins per share or as a total, so it and older layouts are refused, not converted.
const DIVIDEND_TOTAL_VERSION: i32 = 4;

impl Component for PrivateBanks {
    fn key(&self) -> &'static str {
        "agents.private_banks"
    }

    fn version(&self) -> i32 {
        DIVIDEND_TOTAL_VERSION
    }

    fn reads_version(&self, version: i32) -> bool {
        version == DIVIDEND_TOTAL_VERSION
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.postal);
        write_col(w, &self.trade);
        write_col(w, &self.start_capital);
        write_col(w, &self.player_main_bank);
        write_col(w, &self.shares_outstanding);
        write_col(w, &self.weeks_under);
        write_col(w, &self.quarter_book);
        for column in shares::policy_columns(&self.policy) {
            write_col(w, &column);
        }
        write_col(w, &firsts(&self.share_change));
        write_col(w, &seconds(&self.share_change));
        write_col(w, &firsts(&self.dividend));
        write_col(w, &seconds(&self.dividend));
        write_col(w, &self.player_dividend);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.postal)?;
        read_list(r, &mut self.trade)?;
        read_list(r, &mut self.start_capital)?;
        read_list(r, &mut self.player_main_bank)?;
        read_list(r, &mut self.shares_outstanding)?;
        read_list(r, &mut self.weeks_under)?;
        read_list(r, &mut self.quarter_book)?;
        let mut columns: [Vec<i32>; 4] = Default::default();
        for column in &mut columns {
            read_list(r, column)?;
        }
        self.policy = shares::policy_rows(columns).ok_or(IoError::InvalidLength)?;
        self.share_change = read_pairs(r)?;
        self.dividend = read_pairs(r)?;
        read_list(r, &mut self.player_dividend)
    }
}

fn firsts<A: Copy, B>(pairs: &[(A, B)]) -> Vec<A> {
    pairs.iter().map(|p| p.0).collect()
}

fn seconds<A, B: Copy>(pairs: &[(A, B)]) -> Vec<B> {
    pairs.iter().map(|p| p.1).collect()
}

fn read_pairs<A: Elem, B: Elem>(r: &mut DotNetReader) -> Result<Vec<(A, B)>, IoError> {
    let (mut a, mut b) = (Vec::<A>::new(), Vec::<B>::new());
    read_list(r, &mut a)?;
    read_list(r, &mut b)?;
    if a.len() != b.len() {
        return Err(IoError::InvalidLength);
    }
    Ok(a.into_iter().zip(b).collect())
}

fn banks_are_sized(banks: &PrivateBanks) -> bool {
    let groups = banks.start_capital.len();
    [
        banks.weeks_under.len(),
        banks.quarter_book.len(),
        banks.policy.len(),
        banks.share_change.len(),
        banks.dividend.len(),
        banks.player_dividend.len(),
    ]
    .iter()
    .all(|&n| n == groups)
}

/// The bank that keeps a merchant's coins: the trade bank of the nation the row has its home in.
pub(crate) fn merchants_bank(world: &WorldState, row: i32) -> Option<i32> {
    let homes = &world.get::<AgentTable>().home;
    let home = *homes.get(usize::try_from(row).ok()?)?;
    let trade = &world.get::<PrivateBanks>().trade;
    let nation = usize::try_from(postal::nation_at(world, home)).ok()?;
    trade.get(nation).copied()
}

/// What each private bank of `continent` starts with, and the coins that do not divide evenly.
pub(crate) fn start_capital(
    nodes: &NodeTable,
    banks: &NodeBanks,
    config: &SimulationConfig,
    continent: i32,
) -> (i64, i64) {
    let nations = (0..banks.nation_count(nodes))
        .filter(|&n| nodes.continent[banks.nation_node(nodes, n) as usize] == continent)
        .count() as i64;
    if nations == 0 {
        return (0, 0);
    }
    let total =
        config.initial_coin_supply * i64::from(config.bank_private_start_capital_permille) / 1000;
    (total / (2 * nations), total % (2 * nations))
}

/// What a nation's wallet gives its postal bank at the start, if it has that much: half of that
/// bank's capital.
pub(crate) fn wallet_part(
    nodes: &NodeTable,
    banks: &NodeBanks,
    config: &SimulationConfig,
    nation: i32,
) -> i64 {
    let continent = nodes.continent[banks.nation_node(nodes, nation) as usize];
    start_capital(nodes, banks, config, continent).0 / 2
}

/// Founds every nation's two banks. Their capital counts as money already held when the ledger
/// shares out the rest of the coin budget, so it comes out of the households' part.
pub(crate) fn found(b: &mut SimBuilder) -> Result<(), SimError> {
    let db = std::sync::Arc::clone(&b.services.database);
    let nodes = b.services.get::<NodeTable>();
    let seats = b.services.get::<NodeBanks>();
    let mut banks = PrivateBanks::default();
    let groups = b.world.get_mut::<GroupTable>();
    let mut capital = vec![0; groups.count()];
    for nation in 0..seats.nation_count(nodes) {
        let node = seats.nation_node(nodes, nation);
        let (each, _) = start_capital(nodes, seats, &db.config, nodes.continent[node as usize]);
        let postal = groups.add(KIND_POSTAL_BANK, node, -1, 0, false);
        banks.postal.push(postal);
        banks
            .trade
            .push(groups.add(KIND_TRADE_BANK, node, -1, 0, false));
        banks.player_main_bank.push(postal);
        capital.extend([each, each]);
    }
    let remainders = (0..nodes.continent_count())
        .map(|c| start_capital(nodes, seats, &db.config, c).1)
        .collect();
    banks.start_capital.clone_from(&capital);
    banks.quarter_book.clone_from(&capital);
    banks.weeks_under = vec![0; capital.len()];
    banks.policy = vec![BankPolicy::defaults(&db.config); capital.len()];
    banks.share_change = vec![(0, 0); capital.len()];
    banks.dividend = vec![(0, 0); capital.len()];
    banks.player_dividend = vec![0; capital.len()];
    let (outstanding, holders) = shares::found(&banks, &db.config);
    banks.shares_outstanding = outstanding;
    let terms = db.config.bank_term_weeks.len();
    let nations = banks.postal.len();
    let mut each_bank: Vec<i32> = banks.postal.iter().chain(&banks.trade).copied().collect();
    each_bank.sort_unstable();
    b.world.add(CustodyTable::new(capital.len()))?;
    b.world.add(MoneyOrders::new(banks.postal.len()))?;
    b.world
        .add(TermBuckets::new(capital.len(), nations, terms))?;
    b.world.add(TermDeposits::default())?;
    b.world.add(TermFunding::default())?;
    b.world.add(FundTable::new(capital.len(), &each_bank))?;
    b.world.add(FundUnits::default())?;
    b.world.add(FundVentureShares::default())?;
    b.world.add(holders)?;
    let mut companies = crate::agents::share_capital::ShareCapital::default();
    let facilities = b.world.get::<crate::agents::FacilityTable>().count();
    let ventures = b.world.get::<crate::agents::VentureTable>().count();
    companies.fit(facilities, ventures, &db.config);
    b.world.add(companies)?;
    b.world.add(banks)?;
    seed_column(&mut b.world, Account::Group, capital);
    seed_column(&mut b.world, Account::InternationalReserve, remainders);
    Ok(())
}

/// Refuses a save whose banks are not banks, whose vaults do not hold their customers' coins, whose
/// money orders are not held in full, that names a lender or a holder there is not, or whose time
/// deposits, funds or margin debt do not add up. Every other check may look banks up, so this one comes first.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(banks) = ctx.world.try_get::<PrivateBanks>() else {
        return Ok(());
    };
    let groups = ctx.world.get::<GroupTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let seats = ctx.services.get::<NodeBanks>();
    let nations = seats.nation_count(nodes);
    let custody = ctx.world.get::<CustodyTable>();
    let columns = [&banks.postal, &banks.trade, &banks.player_main_bank];
    let seated = |nation: i32, group: i32, kind: u8| {
        groups.kind.get(group as usize) == Some(&kind)
            && banks.start_capital.len() > group as usize
            && custody.vault.len() > group as usize
            && groups.node[group as usize] == seats.nation_node(nodes, nation)
    };
    let banks_hold = columns.iter().all(|c| c.len() == nations as usize)
        && (0..nations).all(|nation| {
            let [postal, trade] = banks.of_nation(nation);
            seated(nation, postal, KIND_POSTAL_BANK)
                && seated(nation, trade, KIND_TRADE_BANK)
                && [
                    postal,
                    trade,
                    fund::fund_holder(postal),
                    fund::fund_holder(trade),
                    deposits::MAIN_NATIONAL,
                    -1,
                ]
                .contains(&banks.player_main_bank[nation as usize])
        })
        && groups.kind.iter().filter(|&&k| is_bank(k)).count() == 2 * nations as usize;
    let is_customer = |holder: Account, bank: i32| {
        let nation = banks.nation_of(bank);
        if nation < 0 {
            return false;
        }
        if let Account::Merchant(row) = holder {
            return merchants_bank(&ctx.world, row) == Some(bank);
        }
        let node = seats.nation_node(nodes, nation);
        holder == Account::Player(nodes.continent[node as usize])
    };
    let config = &ctx.services.database.config;
    let markets_hold = ctx
        .world
        .try_get::<super::AssetMarkets>()
        .is_none_or(super::AssetMarkets::margin_debt_is_sound);
    if !banks_hold
        || !custody.is_full(is_customer)
        || !lender::lenders_are_sound(&ctx.world, nations)
        || !ctx.world.get::<MoneyOrders>().are_full(&ctx.world)
        || !term::terms_are_sound(&ctx.world, config, banks)
        || !fund::funds_are_sound(&ctx.world, banks)
        || !super::investing::holders_are_sound(&ctx.world)
        || !banks_are_sized(banks)
        || !shares::shares_are_sound(&ctx.world, banks)
        || !markets_hold
    {
        return Err(SimError::Invalid("Invalid private banks.".into()));
    }
    Ok(())
}
