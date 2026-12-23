//! The call on the members for the debts of their company (design 5.4): the company's capital in
//! their coins, then unshared coins, then the partners' own coins.
use super::assets::AssetReader;
use super::figures::RowFigures;
use super::purse::{book_move, move_coins, own_called, Purpose, WorldPurse};
use super::split::split;
use super::Liability;
use crate::agents::intermediation::hiring::{payroll_rows, EmployerRows};
use crate::agents::intermediation::Debt;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::CurrencyState;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};

/// Where the coins come from that a group misses for a payment.
#[derive(Clone, Copy)]
pub(crate) enum Funding<'a> {
    /// Nowhere: it pays from its own.
    Own,
    /// Its rows. A payment pass names the rows it indexed and the debts it holds outside the table.
    Rows {
        index: Option<&'a EmployerRows>,
        taken: &'a [Debt],
    },
}

impl<'a> Funding<'a> {
    pub(crate) const ROWS: Funding<'static> = Funding::Rows {
        index: None,
        taken: &[],
    };

    pub(crate) fn with_taken(taken: &'a [Debt]) -> Self {
        Self::Rows { index: None, taken }
    }

    pub(crate) fn indexed(index: &'a EmployerRows, taken: &'a [Debt]) -> Self {
        let index = Some(index);
        Self::Rows { index, taken }
    }
}

struct Draw {
    row: i32,
    coins: i64,
    purpose: Purpose,
}

struct Member {
    row: i32,
    purse: i64,
    /// A: for a row without an account all it has, as before there were accounts.
    capital: i64,
    /// K*.
    own_left: i64,
    /// S0 of a partner that is liable with its own coins.
    liable: Option<i64>,
}

pub(crate) fn has_accounts(world: &WorldState, company: i32) -> bool {
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    accounts.values().any(|account| account.company == company)
}

/// The rows of the company with coins of the currency, in row order.
fn members(
    world: &WorldState,
    nodes: &NodeTable,
    funding: Funding,
    (company, currency): (i32, i32),
) -> Vec<Member> {
    let Funding::Rows { index, taken } = funding else {
        return vec![];
    };
    let rows: Vec<i32> = match index {
        Some(index) => index.of(world, company).to_vec(),
        None => payroll_rows(world, company).into_iter().collect(),
    };
    let agents = world.get::<AgentTable>();
    let book = &world.get::<ContractTable>().partnership;
    let account = |row: i32| {
        let account = book.accounts.get(&row);
        account.filter(|account| account.company == company)
    };
    let holds = |row: &i32| {
        let row = *row as usize;
        agents.cash[row] > 0 && node_currency(nodes, agents.home[row]) == currency
    };
    let rows: Vec<i32> = rows.into_iter().filter(holds).collect();
    let with_own = rows
        .iter()
        .copied()
        .filter(|&row| account(row).is_some_and(|account| account.own > 0));
    let with_own: Vec<_> = with_own.map(Account::Merchant).collect();
    let assets =
        (!with_own.is_empty()).then(|| AssetReader::new(world, nodes, taken, with_own.clone()));
    let own_left = |row: i32| {
        let (Some(account), Some(assets)) = (account(row), &assets) else {
            return 0;
        };
        if account.own == 0 {
            return 0;
        }
        let assets = &assets.row(row);
        RowFigures { account, assets }.own_left()
    };
    let member = |row: i32| {
        let coins = agents.cash[row as usize];
        let stake = book.stakes.get(&row);
        let liable = stake
            .filter(|stake| stake.company == company && stake.liability == Liability::Unlimited);
        Member {
            row,
            purse: coins,
            capital: account(row).map_or(coins, |account| account.capital),
            own_left: own_left(row),
            liable: liable.map(|stake| stake.base),
        }
    };
    rows.into_iter().map(member).collect()
}

/// What each member gives toward `due` coins, in the order it is called.
fn draws(mut members: Vec<Member>, due: i64) -> Vec<Draw> {
    let mut missing = due;
    let mut draws = vec![];
    let mut take = |member: &mut Member, most: i64, purpose| {
        let coins = most.clamp(0, missing);
        missing -= coins;
        member.purse -= coins;
        if coins > 0 {
            let row = member.row;
            draws.push(Draw {
                row,
                coins,
                purpose,
            });
        }
    };
    for member in &mut members {
        let part = member.capital.min(member.purse - member.own_left);
        take(member, part, Purpose::CapitalReturn);
        member.capital -= part.max(0);
    }
    for member in &mut members {
        let part = member.purse - member.capital - member.own_left;
        take(member, part, Purpose::Unshared);
    }
    let mut partners: Vec<_> = members
        .iter_mut()
        .filter(|member| member.liable.is_some())
        .collect();
    let bases: Vec<i64> = partners.iter().filter_map(|member| member.liable).collect();
    let missing = due - draws.iter().map(|draw| draw.coins).sum::<i64>();
    draws.extend(own_parts(&mut partners, &bases, missing));
    draws
}

/// Step 4: by the stakes without calls, then what one cannot give from the others in row order.
fn own_parts(partners: &mut [&mut Member], bases: &[i64], mut missing: i64) -> Vec<Draw> {
    let most = |member: &Member| member.own_left.min(member.purse).max(0);
    let mut given: Vec<i64> = split(missing, bases)
        .into_iter()
        .zip(partners.iter())
        .map(|(part, member)| part.min(most(member)))
        .collect();
    missing -= given.iter().sum::<i64>();
    for (given, member) in given.iter_mut().zip(partners.iter()) {
        let more = missing.min(most(member) - *given);
        *given += more;
        missing -= more;
    }
    let draws = given.into_iter().zip(partners.iter());
    draws
        .filter(|&(coins, _)| coins > 0)
        .map(|(coins, member)| Draw {
            row: member.row,
            coins,
            purpose: Purpose::OwnCalled,
        })
        .collect()
}

/// Coins the company has for `due` after calling its members; what it already holds comes first.
pub(crate) fn call_members(
    purse: &mut WorldPurse,
    nodes: &NodeTable,
    funding: Funding,
    (company, currency): (i32, i32),
    due: i64,
) -> i64 {
    let mut available = purse.world.get::<GroupTable>().cash[company as usize].clamp(0, due);
    if available == due {
        return due;
    }
    let members = members(purse.world, nodes, funding, (company, currency));
    for draw in draws(members, due - available) {
        let moved = move_coins(purse, company, draw.row, draw.coins, draw.purpose);
        if draw.purpose == Purpose::OwnCalled {
            MerchantExitStats::called(purse.world, moved);
        }
        available += moved;
    }
    available
}

/// The same sum without moving a coin.
pub(crate) fn callable(
    world: &WorldState,
    nodes: &NodeTable,
    funding: Funding,
    (company, currency): (i32, i32),
) -> i64 {
    let groups = world.get::<GroupTable>();
    let at_home = node_currency(nodes, groups.node[company as usize]) == currency;
    let coins = groups.cash[company as usize].max(0);
    let members = members(world, nodes, funding, (company, currency));
    let called = draws(members, i64::MAX).into_iter().map(|draw| draw.coins);
    called.fold(if at_home { coins } else { 0 }, i64::saturating_add)
}

/// Pays a debt of the company in a currency only its rows hold: each pays the creditor for it.
pub(crate) fn pay_from_holders(
    world: &mut WorldState,
    nodes: &NodeTable,
    funding: Funding,
    (debt, due): (&Debt, i64),
    kind: TransferKind,
) -> i64 {
    call_holders(world, nodes, funding, (debt, due), |world, row, coins| {
        transfer(world, Account::Merchant(row), debt.creditor, coins, kind)
    })
}

/// `post` moves the coins of each row that is called and returns how many it moved.
pub(crate) fn call_holders(
    world: &mut WorldState,
    nodes: &NodeTable,
    funding: Funding,
    (debt, due): (&Debt, i64),
    mut post: impl FnMut(&mut WorldState, i32, i64) -> i64,
) -> i64 {
    let Account::Group(company) = debt.debtor else {
        return 0;
    };
    let members = members(world, nodes, funding, (company, debt.currency));
    let mut paid = 0;
    for draw in draws(members, due) {
        let coins = post(world, draw.row, draw.coins);
        book_draw(world, company, &Draw { coins, ..draw }, debt.currency);
        paid += coins;
    }
    paid
}

fn book_draw(world: &mut WorldState, company: i32, draw: &Draw, currency: i32) {
    let stakes = &world.get::<ContractTable>().partnership.stakes;
    let to_stake = stakes.get(&draw.row).map_or(0, |stake| {
        let rates = world.try_get::<CurrencyState>();
        rates.map_or(draw.coins, |rates| {
            rates.convert(draw.coins, currency as usize, stake.currency as usize)
        })
    });
    let book = &mut world.get_mut::<ContractTable>().partnership;
    if draw.purpose == Purpose::OwnCalled {
        own_called(book, company, draw.row, (draw.coins, to_stake));
        MerchantExitStats::called(world, draw.coins);
    } else {
        book_move(book, company, draw.row, draw.coins, draw.purpose);
    }
}

#[cfg(test)]
#[path = "call_tests.rs"]
mod tests;
