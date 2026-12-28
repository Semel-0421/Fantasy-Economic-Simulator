//! `agents.trade_books`: what the traders counted in a quarter, and how a dealer answers it
//! (dispositions design 7.5).
use super::columns::native_table;
use super::dispositions::Dispositions;
use super::groups::{group_start_cash, KIND_WHOLESALER};
use super::nobles::collect_tax;
use super::{ContractTable, GroupTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::seasons::sold_out::WeekDemand;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimClock;
use fes_data::config::DispositionRules;
use fes_data::SimulationConfig;
use std::collections::BTreeSet;

native_table! {
    /// Per group; what stands here counts for a wholesaler only.
    TradeBooks, "agents.trade_books", 1,
    {
        /// How often the dealer has halved its margin.
        margin_step: i8,
        /// Units it bought in this quarter, and in the one before.
        bought: i64,
        bought_before: i64,
        /// What it paid for this quarter's.
        bought_coins: i64,
        /// A buyer of its market went unserved in some week of this quarter.
        unserved: bool,
    }
}

/// The least margin the dealer asks for now, in permille; 0 for a group without a dealer's type.
pub fn margin_permille(world: &WorldState, rules: &DispositionRules, dealer: i32) -> i64 {
    let Some(style) = dealer_style(world, dealer) else {
        return 0;
    };
    let books = world.try_get::<TradeBooks>();
    let step = books.and_then(|books| books.margin_step.get(dealer as usize));
    let halved = rules.margin_permille[style].checked_shr(step.map_or(0, |&step| step as u32));
    halved.unwrap_or(0)
}

/// `margin_permille` of the dealer who holds the shelves of `market`.
pub(crate) fn market_margin(world: &WorldState, rules: &DispositionRules, market: i32) -> i64 {
    let dealer = world.get::<GroupTable>().market_operator(market);
    dealer.map_or(0, |dealer| margin_permille(world, rules, dealer))
}

/// Other kinds have styles of their own, which say nothing about a dealer's margin.
fn dealer_style(world: &WorldState, dealer: i32) -> Option<usize> {
    let kind = world.get::<GroupTable>().kind.get(dealer as usize);
    let types = world.try_get::<Dispositions>()?;
    let types = (kind == Some(&KIND_WHOLESALER)).then_some(types)?;
    types.style(dealer).map(usize::from)
}

/// What a dealer's type asks of a purchase.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DealerTerms {
    pub margin_permille: i64,
    stock_weeks: Option<i64>,
}

impl DealerTerms {
    pub fn of(ctx: &SimContext, dealer: i32) -> Self {
        let rules = &ctx.services.database.config.dispositions;
        let style = dealer_style(&ctx.world, dealer);
        Self {
            margin_permille: margin_permille(&ctx.world, rules, dealer),
            stock_weeks: style.map(|style| rules.stock_weeks[style]),
        }
    }

    /// Units it still buys for a shelf where it holds `held` and `sales` go in `period` weeks.
    pub fn stock_room(self, held: i32, (sales, period): (i64, i32)) -> i64 {
        let target = |weeks: i64| {
            let period = i64::from(period.max(1));
            (weeks.saturating_mul(sales).saturating_add(period - 1)) / period
        };
        let room = |weeks| (target(weeks) - i64::from(held)).max(0);
        self.stock_weeks.map_or(i64::MAX, room)
    }
}

/// The dealers' week: what each bought, and whether its market went short. At a quarter's end each
/// answers the quarter and gives its market what it does not need.
pub(crate) fn close_week(ctx: &mut SimContext) {
    if ctx.world.try_get::<TradeBooks>().is_none() {
        return;
    }
    let mut books = std::mem::take(ctx.world.get_mut::<TradeBooks>());
    books.count_week(&mut ctx.world);
    if ctx.clock().is_quarter_end() {
        let most = ctx.services.database.config.dispositions.margin_max_steps;
        books.answer_quarter(most);
        pay_markets(ctx, &books);
        books.start_quarter();
    }
    *ctx.world.get_mut::<TradeBooks>() = books;
}

fn dealers(groups: &GroupTable) -> impl Iterator<Item = usize> + '_ {
    (0..groups.count()).filter(|&group| groups.kind[group] == KIND_WHOLESALER)
}

impl TradeBooks {
    pub(crate) fn at_start(groups: &GroupTable) -> Self {
        let mut books = Self::default();
        books.fit(groups.count());
        books
    }

    fn fit(&mut self, groups: usize) {
        self.margin_step.resize(groups, 0);
        self.bought.resize(groups, 0);
        self.bought_before.resize(groups, 0);
        self.bought_coins.resize(groups, 0);
        self.unserved.resize(groups, false);
    }

    fn count_week(&mut self, world: &mut WorldState) {
        let turn = world.get::<SimClock>().turn;
        let week = world.journal.week_start(turn).goods;
        let groups = world.get::<GroupTable>();
        self.fit(groups.count());
        for (_, sale) in week.rows(world.journal.goods()) {
            let Account::Group(buyer) = sale.buyer else {
                continue;
            };
            let buyer = buyer as usize;
            if sale.turn == turn && groups.kind[buyer] == KIND_WHOLESALER {
                self.bought[buyer] += sale.qty;
                self.bought_coins[buyer] += sale.value;
            }
        }
        let (markets, demand) = (world.get::<MarketStore>(), world.get::<WeekDemand>());
        for dealer in dealers(groups) {
            let market = groups.node[dealer] as usize;
            let first = markets.market_cell_start[market] as usize;
            let mut cells = first..first + markets.market_cell_count[market] as usize;
            self.unserved[dealer] |= cells.any(|cell| demand.wanted(cell));
        }
    }

    /// W2: who bought less while buyers went unserved asks for half its margin; any other quarter
    /// brings one step back.
    fn answer_quarter(&mut self, most: i64) {
        let most = i8::try_from(most).unwrap_or(i8::MAX);
        for (group, step) in self.margin_step.iter_mut().enumerate() {
            let lost = self.unserved[group] && self.bought[group] < self.bought_before[group];
            let next = step.saturating_add(if lost { 1 } else { -1 });
            *step = next.clamp(0, most);
        }
    }

    fn start_quarter(&mut self) {
        std::mem::swap(&mut self.bought_before, &mut self.bought);
        self.bought.fill(0);
        self.bought_coins.fill(0);
        self.unserved.fill(false);
    }

    /// W3: the coins the dealer works with.
    fn keep(&self, dealer: usize, config: &SimulationConfig) -> i64 {
        let weeks = config.dispositions.wholesale_keep_weeks;
        let working = self.bought_coins[dealer].saturating_mul(weeks);
        let opening = group_start_cash(config, KIND_WHOLESALER);
        opening.max(working / i64::from(WEEKS_PER_QUARTER))
    }
}

/// W3: a dealer has no owner. On what is above its working money it pays the company tax of its
/// place, and the households of its market get the rest. One that bought nothing keeps its coins:
/// with an empty shelf it could never buy again.
fn pay_markets(ctx: &mut SimContext, books: &TradeBooks) {
    let services = &ctx.services;
    let nodes = services.try_get::<NodeTable>();
    let Some((nodes, banks)) = nodes.zip(services.try_get::<NodeBanks>()) else {
        return;
    };
    let config = &services.database.config;
    let debtors = debtors(&ctx.world);
    let groups = ctx.world.get::<GroupTable>();
    let gains: Vec<_> = dealers(groups)
        .filter(|&dealer| books.bought[dealer] > 0)
        .map(|dealer| (dealer, groups.cash[dealer] - books.keep(dealer, config)))
        .filter(|&(dealer, gain)| gain > 0 && !groups.blocks_new_business(dealer as i32))
        .map(|(dealer, gain)| (Account::Group(dealer as i32), groups.node[dealer], gain))
        .filter(|(dealer, ..)| !debtors.contains(dealer))
        .collect();
    for (dealer, market, gain) in gains {
        let world = &mut ctx.world;
        let tax = config.tax_company.mul_int(gain);
        let paid = collect_tax(world, nodes, banks, config, market, dealer, tax);
        let homes = Account::Households(market);
        transfer(world, dealer, homes, gain - paid, TransferKind::Dividend);
    }
}

/// Whoever owes something, by contract or for what was in its custody.
fn debtors(world: &WorldState) -> BTreeSet<Account> {
    let Some(contracts) = world.try_get::<ContractTable>() else {
        return BTreeSet::new();
    };
    let debts = contracts.intermediation.debts.iter();
    let debts = debts.map(|debt| (debt.debtor, debt.outstanding));
    let claims = contracts.custody.claims.iter();
    let claims = claims.map(|claim| (claim.debt.debtor, claim.remaining()));
    let open = debts.chain(claims).filter(|&(_, owed)| owed > 0);
    open.map(|(debtor, _)| debtor).collect()
}

#[cfg(test)]
#[path = "trade_books_tests.rs"]
mod wholesaler_types;
