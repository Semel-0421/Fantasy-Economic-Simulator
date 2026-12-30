//! `agents.asset_markets` (C# `AssetMarketSystem`, `Agents/AssetMarkets.cs`, DEC-131, DEC-134):
//! rent on the player's plots, then each market's households pay interest on their margin debt,
//! borrow on a rising market or pay back on a call, and the premium moves; each quarter the
//! indicators are published and a market heats or bursts on them (no dice).
use super::asset_prices::{
    holder_nation, households_holder, list_shares, share_fundamental, share_price, Refs,
};
use super::bond_desk::{take_from_households, take_from_node};
use super::companies::{keeps_out, reserve_of};
use super::credit::BondOffers;
use super::facilities::{FacilityTable, OWNER_NPC};
use super::finance::event_kind::CREDIT_CRUNCH;
use super::groups::GroupTable;
use super::land::LandState;
use super::money_ledger::transfer_to_nation_households;
use super::purses::PurseState;
use super::securities::{AssetMarkets, ShareTable, VentureTable};
use super::share_capital::listing_room;
use super::ventures::{household_shares, venture_fundamental};
use super::FinanceState;
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::private_banks::lender::{lendable, loan_rate, LenderId};
use crate::agents::private_banks::term::split;
use crate::agents::private_banks::PrivateBanks;
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::context::SimContext;
use crate::economy::{HouseholdCash, HouseholdState};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use fes_data::SimulationConfig;
use std::sync::Arc;

/// C# `FinanceOrder.AssetMarkets`.
pub const ORDER: i32 = sim_order::LATE + 9;
/// C# `AssetMarkets.History`: quarters of debt kept.
pub const HISTORY: usize = 4;
/// C# `AssetMarketPhase`.
pub const CALM: u8 = 0;
pub const HEATED: u8 = 1;
pub const BUST: u8 = 2;

/// C# `AssetMarketKind`. The value 2 (the continental venture exchange) is not used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AssetMarketKind {
    Stock = 0,
    Property = 1,
}

/// A market's price rose past the heated line (C# `MarketHeated`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MarketHeated {
    pub kind: AssetMarketKind,
    pub node: i32,
    pub premium: Fx,
    pub turn: i32,
}

/// A market burst on its published indicators (C# `MarketBurst`); `premium` is before the fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MarketBurst {
    pub kind: AssetMarketKind,
    pub node: i32,
    pub premium: Fx,
    pub turn: i32,
}

impl AssetMarkets {
    /// C# `Households`: a class's land trades at its core.
    pub fn households(&self, nodes: &NodeTable, node: usize) -> usize {
        if nodes.absorbed() {
            nodes.core[node] as usize
        } else {
            node
        }
    }

    /// The stock market of a continent (DEC-152, U1).
    pub fn stock(&self, continent: i32) -> usize {
        continent as usize
    }

    /// C# `Property`: the land market of the node's households.
    pub fn property(&self, nodes: &NodeTable, node: usize) -> usize {
        self.continent_count + self.households(nodes, node)
    }

    pub fn is_stock(&self, m: usize) -> bool {
        m < self.continent_count
    }

    /// The margin book of what a nation's households hold in shares.
    pub fn nation_book(&self, nation: i32) -> usize {
        nation as usize
    }

    /// The margin book of a node's land.
    pub fn land_book(&self, nodes: &NodeTable, node: usize) -> usize {
        self.nation_count + self.households(nodes, node)
    }

    /// The market whose premium a book borrows on: its nation's continent, or its node's land.
    pub fn market_of_book(&self, book: usize) -> usize {
        if book < self.nation_count {
            self.stock(self.nation_continent[book])
        } else {
            self.continent_count + book - self.nation_count
        }
    }

    /// The nations of a continent, whose books make its stock market.
    pub fn nations_of(&self, continent: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.nation_count).filter(move |&n| self.nation_continent[n] == continent as i32)
    }

    /// M2: a market's margin debt, the sum of its books'.
    pub fn market_debt(&self, m: usize) -> i64 {
        if self.is_stock(m) {
            self.nations_of(m).map(|n| self.debt[n]).sum()
        } else {
            self.debt[self.nation_count + m - self.continent_count]
        }
    }

    /// The premium of a continent's stock market; one outside any continent.
    pub fn stock_premium(&self, continent: i32) -> Fx {
        if continent < 0 || continent as usize >= self.continent_count {
            Fx::ONE
        } else {
            Fx::from_raw(self.premium[self.stock(continent)])
        }
    }

    /// The stock premium a nation's shares trade at; one outside any nation.
    pub fn nation_premium(&self, nation: i32) -> Fx {
        if nation < 0 {
            Fx::ONE
        } else {
            self.stock_premium(self.nation_continent[nation as usize])
        }
    }

    pub fn kind_of(&self, m: usize) -> AssetMarketKind {
        if self.is_stock(m) {
            AssetMarketKind::Stock
        } else {
            AssetMarketKind::Property
        }
    }

    /// C# `NodeOf`: the continent's node for a stock market, the market's own for land.
    pub fn node_of(&self, m: usize, nodes: &NodeTable) -> i32 {
        if self.is_stock(m) {
            nodes.level_start(WorldLevel::Continent) + m as i32
        } else {
            (m - self.continent_count) as i32
        }
    }

    /// C# `NationDebt`: margin debt on the nation's book and its towns' land.
    pub fn nation_debt(&self, nation: i32, nodes: &NodeTable, banks: &NodeBanks) -> i64 {
        let [postal, trade] = self.nation_debt_by_bank(nation, nodes, banks);
        postal + trade
    }

    /// `nation_debt` by the nation's postal and trade bank.
    pub fn nation_debt_by_bank(
        &self,
        nation: i32,
        nodes: &NodeTable,
        banks: &NodeBanks,
    ) -> [i64; 2] {
        let towns = (0..self.node_count)
            .filter(|&n| banks.nation_of(nodes, n as i32) == nation)
            .map(|n| self.nation_count + n);
        let mut debt = [0; 2];
        for b in std::iter::once(self.nation_book(nation)).chain(towns) {
            debt[0] += self.debt_by_bank[b][0];
            debt[1] += self.debt_by_bank[b][1];
        }
        debt
    }
}

/// `agents.asset_markets`. The scratch columns are rewritten by `Fundamentals` each run.
#[derive(Default)]
pub struct AssetMarketSystem {
    /// Per book: the fundamental value of its collateral.
    value: Vec<i64>,
    /// Per market: the sum of its books' collateral (M2).
    market_value: Vec<i64>,
    idle: Vec<i64>,
    /// Per book: the nation whose banks lend on it, -1 for none.
    lender: Vec<i32>,
}

impl System for AssetMarketSystem {
    fn id(&self) -> &'static str {
        "agents.asset_markets"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let db = Arc::clone(&ctx.services.database);
        let (turn, quarter_end) = (ctx.turn(), ctx.clock().is_quarter_end());
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let mut run = Run {
            world: &mut ctx.world,
            events: &mut ctx.events,
            offers: &mut offers,
            r: Refs {
                db: &db,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            },
            config: &db.config,
            turn,
            value: &mut self.value,
            market_value: &mut self.market_value,
            idle: &mut self.idle,
            lender: &mut self.lender,
        };
        run.week(quarter_end);
        *ctx.services.get_mut::<BondOffers>() = offers;
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![
            LiveValue::new(
                "AssetMarketSystem.value",
                Written::EveryTurn,
                self.value.clone(),
            ),
            LiveValue::new(
                "AssetMarketSystem.market_value",
                Written::EveryTurn,
                self.market_value.clone(),
            ),
            LiveValue::new(
                "AssetMarketSystem.lender",
                Written::EveryTurn,
                self.lender.iter().map(|&x| x as i64).collect(),
            ),
            LiveValue::new(
                "AssetMarketSystem.idle",
                Written::QuarterClose,
                self.idle.clone(),
            ),
        ]
    }
}

struct Run<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    offers: &'a mut BondOffers,
    r: Refs<'a>,
    config: &'a SimulationConfig,
    turn: i32,
    value: &'a mut Vec<i64>,
    market_value: &'a mut Vec<i64>,
    idle: &'a mut Vec<i64>,
    lender: &'a mut Vec<i32>,
}

impl Run<'_> {
    fn markets(&self) -> &AssetMarkets {
        self.world.get::<AssetMarkets>()
    }

    fn week(&mut self, quarter_end: bool) {
        self.pay_rent();
        // P1, S4, I4: the week's short trades and investments move the stock market once, then
        // the flows start over.
        let markets = self.world.get_mut::<AssetMarkets>();
        let none = vec![0; markets.continent_count];
        let [short, placed, funds] = [
            &mut markets.short_flow,
            &mut markets.invest_flow,
            &mut markets.fund_worth,
        ]
        .map(|column| std::mem::replace(column, none.clone()));
        if self.config.market_credit_share.raw() <= 0 && self.config.market_momentum.raw() <= 0 {
            return;
        }
        self.fundamentals();
        // Credit runs per book; each market is repriced once with what its books drew.
        let mut net = vec![0; self.markets().count()];
        for b in 0..self.markets().books() {
            if self.lender[b] < 0 || (self.value[b] <= 0 && self.markets().debt[b] == 0) {
                continue;
            }
            let m = self.markets().market_of_book(b);
            net[m] += self.credit(b);
        }
        for (m, coins) in short.iter().enumerate() {
            net[m] += coins;
        }
        for (m, &net) in net.iter().enumerate() {
            let direct = self.market_value[m];
            // What goes into the funds is weighed against them too; land has none.
            let of = |column: &[i64]| column.get(m).copied().unwrap_or(0);
            let whole = direct + of(&funds);
            if self.live(m) && (whole > 0 || self.markets().market_debt(m) != 0) {
                self.reprice(m, [(net, direct), (of(&placed), whole)]);
            }
        }
        if quarter_end {
            self.close_quarter();
        }
    }

    /// DEC-134: the node's households pay the player a week of rent on their plots, as far as
    /// their coins go, into the deposit at the nation's bank (the coins carried outside nations).
    fn pay_rent(&mut self) {
        let config = self.config;
        if config.land_rent_ppm <= 0 {
            return;
        }
        let nodes = self.r.nodes;
        for n in 0..self.world.get::<LandState>().player_plots.len() {
            let land = self.world.get::<LandState>();
            if land.player_plots[n] <= 0 {
                continue;
            }
            let households = self.markets().households(nodes, n);
            let year = land.year_rent(self.world.get::<HouseholdState>(), config, n);
            let cash = self.world.get::<HouseholdCash>().cash[households];
            let rent = (i64::from(land.player_plots[n]) * year / i64::from(WEEKS_PER_YEAR))
                .min(cash.max(0));
            if rent <= 0 {
                continue;
            }
            let nation = self.r.banks.nation_of(nodes, n as i32);
            let payer = Account::Households(n as i32);
            if nation < 0 {
                let player = Account::Player(nodes.continent[n]);
                transfer(self.world, payer, player, rent, TransferKind::Rent);
            } else {
                pay_player(self.world, nation, payer, rent, TransferKind::Rent);
            }
        }
    }

    /// The fundamental value of what each book's households hold, the bank each book borrows
    /// from, and each market's value as the sum of its books (M1, M2).
    fn fundamentals(&mut self) {
        let (nodes, banks, config) = (self.r.nodes, self.r.banks, self.config);
        let markets = self.world.get::<AssetMarkets>();
        let books = markets.books();
        if self.value.len() != books {
            *self.value = vec![0; books];
            *self.lender = vec![0; books];
        }
        self.value.fill(0);
        for n in 0..markets.nation_count {
            self.lender[n] = n as i32;
        }
        for n in 0..nodes.count() {
            self.lender[markets.nation_count + n] = -1;
        }
        let shares = self.world.get::<ShareTable>();
        for row in 0..shares.count() {
            if let Some(nation) = holder_nation(shares.holder[row]) {
                let fundamental =
                    share_fundamental(self.world, self.r, shares.facility[row] as usize);
                self.value[nation as usize] += i64::from(shares.count[row]) * fundamental;
            }
        }
        company_books(self.world, self.r, self.value);
        let land = self.world.get::<LandState>();
        let households = self.world.get::<HouseholdState>();
        for n in 0..nodes.count() {
            let b = markets.land_book(nodes, n);
            let nation = banks.nation_of(nodes, n as i32);
            if nation < 0 {
                continue;
            }
            self.lender[b] = nation;
            self.value[b] +=
                i64::from(land.free(n)) * land.fundamental(nodes, households, config, n);
        }
        // A venture's household shares are collateral of its port's nation (M1).
        let ventures = self.world.get::<VentureTable>();
        for v in 0..ventures.count() {
            let nation = banks.nation_of(nodes, ventures.port[v]);
            if nation < 0 {
                continue;
            }
            self.value[markets.nation_book(nation)] +=
                i64::from(household_shares(self.world, config, v))
                    * venture_fundamental(self.world, config, v);
        }
        let count = markets.count();
        if self.market_value.len() != count {
            *self.market_value = vec![0; count];
        }
        self.market_value.fill(0);
        for b in 0..books {
            if self.lender[b] >= 0 {
                self.market_value[markets.market_of_book(b)] += self.value[b];
            }
        }
    }

    /// Whether a market has a book that borrows on it: a continent with a nation, or land of a
    /// nation's node. Any other market stays calm at one.
    fn live(&self, m: usize) -> bool {
        let markets = self.markets();
        if markets.is_stock(m) {
            markets.nations_of(m).next().is_some()
        } else {
            self.lender[markets.nation_count + m - markets.continent_count] >= 0
        }
    }

    /// The week's interest, then a call or new borrowing on book `m`, each bank of the lending
    /// nation by its own part (Plan 4a L3). Returns the credit that came into its market (less
    /// what left it).
    fn credit(&mut self, m: usize) -> i64 {
        let config = self.config;
        let nation = self.lender[m] as usize;
        let banks = self.world.get::<PrivateBanks>().of_nation(nation as i32);
        let debt = self.markets().debt[m];
        if debt > 0 {
            // Interest, and a share of the debt paid off, so the room to borrow comes back.
            let by_bank = self.markets().debt_by_bank[m];
            let principal = config.market_repay_share.mul_int(debt) / i64::from(WEEKS_PER_YEAR);
            for (i, part) in split(principal, &by_bank).into_iter().enumerate() {
                let rate = loan_rate(self.world, LenderId::bank(banks[i]));
                let interest = rate.mul_int(by_bank[i]) / i64::from(WEEKS_PER_YEAR);
                let paid = self.take(m, banks[i], interest + part);
                self.add_debt(m, i, interest - paid);
            }
        }
        let markets = self.markets();
        let market = markets.market_of_book(m);
        let value = Fx::from_raw(markets.premium[market]).mul_int(self.value[m]);
        let allowed = config.loan_to_value.mul_int(value);
        let debt = markets.debt[m];
        if debt > config.margin_call_share.mul_int(value) {
            let excess = debt - allowed;
            let by_bank = markets.debt_by_bank[m];
            for (i, part) in split(excess, &by_bank).into_iter().enumerate() {
                let paid = self.take(m, banks[i], part);
                self.add_debt(m, i, -part);
                // What they cannot pay is lost, to each bank by its part.
                self.write_off(nation, banks[i], part - paid);
            }
            return -excess;
        }
        if markets.phase[market] == BUST
            || markets.expectation[market] < 0
            || self.world.get::<FinanceState>().event_of(nation) == CREDIT_CRUNCH
        {
            return 0;
        }
        let room = config.market_credit_share.mul_int((allowed - debt).max(0));
        // Bank capital only: no time deposit funds margin credit (rule L4).
        let r = self.r;
        let lendable = banks.map(|b| lendable(self.world, r, LenderId::bank(b), None));
        let draw = room.min(lendable.iter().sum());
        if draw <= 0 {
            return 0;
        }
        let mut total = 0;
        for (i, part) in split(draw, &lendable).into_iter().enumerate() {
            let drawn = self.lend(m, banks[i], part);
            self.add_debt(m, i, drawn);
            total += drawn;
        }
        total
    }

    /// What a call could not take back is lost, to the bank that lent it.
    fn write_off(&mut self, nation: usize, bank: i32, lost: i64) {
        self.world.get_mut::<AssetMarkets>().written_off[nation] += lost;
        if lost > 0 {
            self.world.journal.accrue(Accrual {
                week: self.turn,
                payer: Account::Group(bank),
                payee: Account::Genesis,
                amount: lost,
                kind: TransferKind::WriteOff,
            });
        }
    }

    fn add_debt(&mut self, m: usize, bank: usize, amount: i64) {
        let markets = self.world.get_mut::<AssetMarkets>();
        markets.debt_by_bank[m][bank] += amount;
        markets.debt[m] += amount;
    }

    /// Pays `amount` of `bank`'s capital to the market's households as margin credit.
    fn lend(&mut self, m: usize, bank: i32, amount: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let markets = self.markets();
        let payer = Account::Group(bank);
        if m < markets.nation_count {
            let nation = self.lender[m];
            transfer_to_nation_households(self.world, nation, payer, amount, TransferKind::Loan)
        } else {
            let households = m - markets.nation_count;
            let drawn = transfer(
                self.world,
                payer,
                Account::Households(households as i32),
                amount,
                TransferKind::Loan,
            );
            self.world.get_mut::<HouseholdCash>().saved_year[households] -= drawn;
            drawn
        }
    }

    fn take(&mut self, m: usize, bank: i32, amount: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let markets = self.markets();
        let nation = self.lender[m];
        let payee = Account::Group(bank);
        if m < markets.nation_count {
            take_from_households(
                self.world,
                self.offers,
                self.config,
                self.turn,
                nation,
                (payee, amount, 1),
                TransferKind::Repay,
            )
        } else {
            let households = m - markets.nation_count;
            take_from_node(
                self.world,
                self.offers,
                self.config,
                self.turn,
                households,
                (payee, amount),
                TransferKind::Repay,
            )
        }
    }

    /// Buyers carry on the last quarter's change, each flow of coins moves the price by its share
    /// of the value it is weighed against, and the premium is pulled back toward one.
    fn reprice(&mut self, m: usize, flows: [(i64, i64); 2]) {
        let config = self.config;
        let markets = self.world.get_mut::<AssetMarkets>();
        let mut premium = Fx::from_raw(markets.premium[m]);
        let mut change = premium * config.market_momentum * Fx::from_raw(markets.expectation[m])
            / Fx::from_int(i64::from(WEEKS_PER_QUARTER));
        for (coins, value) in flows {
            if value > 0 && coins != 0 {
                change = change + config.market_credit_weight * Fx::from_ratio(coins, value);
            }
        }
        change = change
            - config.market_reversion * (premium - Fx::ONE)
                / Fx::from_int(i64::from(WEEKS_PER_YEAR));
        let most = config.market_weekly_move * premium;
        premium = premium + Fx::clamp(change, -most, most);
        markets.premium[m] = Fx::clamp(
            premium,
            config.market_premium_floor,
            config.market_premium_cap,
        )
        .raw();
    }

    fn close_quarter(&mut self) {
        self.groups_trade();
        let markets = self.world.get_mut::<AssetMarkets>();
        markets.burst_nation.fill(false);
        markets.history_index = (markets.history_index + 1) % HISTORY as i32;
        self.idle_money();
        for m in 0..self.markets().count() {
            if !self.live(m) {
                continue;
            }
            let premium = Fx::from_raw(self.markets().premium[m]);
            let value = premium.mul_int(self.market_value[m]);
            self.expect(m, premium, value);
            let (leverage, growth) = self.publish(m, premium, value);
            self.judge(m, premium, leverage, growth);
        }
    }

    /// DEC-134 (M6): on a dear continental market groups list what they may of their facilities' shares; on a
    /// cheap one groups with spare cash buy back the households' shares.
    fn groups_trade(&mut self) {
        let config = self.config;
        if config.group_list_premium.raw() <= 0 && config.group_buyback_premium.raw() <= 0 {
            return;
        }
        for f in 0..self.world.get::<FacilityTable>().count() {
            let facilities = self.world.get::<FacilityTable>();
            let group = facilities.group[f];
            let nation = self.r.banks.nation_of(self.r.nodes, facilities.node[f]);
            let def = &self.r.db.facilities[facilities.def_index[f] as usize];
            if facilities.owner[f] != OWNER_NPC
                || group < 0
                || nation < 0
                || facilities.level[f] == 0
                || self.world.get::<GroupTable>().is_player[group as usize] != 0
                || keeps_out(self.world, group)
                || def.state_owned
            {
                continue;
            }
            let premium = self.markets().nation_premium(nation);
            if config.group_list_premium.raw() > 0 && premium >= config.group_list_premium {
                self.list(f, group as usize, nation);
            } else if config.group_buyback_premium.raw() > 0
                && premium <= config.group_buyback_premium
            {
                self.buy_back(f, group as usize, nation);
            }
        }
    }

    fn list(&mut self, f: usize, group: usize, nation: i32) {
        let room = listing_room(self.world, self.config, f);
        if room <= 0 {
            return;
        }
        let amount = room * share_price(self.world, self.r, f);
        list_shares(
            self.world,
            self.offers,
            self.r,
            self.turn,
            f,
            nation,
            (Account::Group(group as i32), amount),
        );
    }

    fn buy_back(&mut self, f: usize, group: usize, nation: i32) {
        let config = self.config;
        let holder = households_holder(nation);
        // Only real shares: the households' row also holds the shares sold short.
        let held = i64::from(self.world.get::<ShareTable>().held(f as i32, holder))
            - self
                .world
                .get::<super::securities::ShortTable>()
                .total_held(false, f as i32);
        let groups = self.world.get::<GroupTable>();
        if groups.blocks_new_business(group as i32) {
            return;
        }
        let keep =
            i64::from(config.bond_group_keep_times) * reserve_of(self.world, config, group as i32);
        let spare = groups.cash[group] - keep;
        if held <= 0 || spare <= 0 {
            return;
        }
        let price = share_price(self.world, self.r, f);
        let count = held.min(spare / 2 / price) as i32;
        if count <= 0 {
            return;
        }
        let paid = i64::from(count) * price;
        let transferred = transfer_to_nation_households(
            self.world,
            nation,
            Account::Group(group as i32),
            paid,
            TransferKind::Transfer,
        );
        if transferred == 0 {
            return;
        }
        self.world
            .get_mut::<ShareTable>()
            .add(f as i32, holder, -count);
    }

    /// Buyers expect the last quarter's change to go on, and new idle money looks for something
    /// to buy.
    fn expect(&mut self, m: usize, premium: Fx, value: i64) {
        let config = self.config;
        let idle = self.idle[m];
        let weight = self.idle_weight(m);
        let turn = self.turn;
        let markets = self.world.get_mut::<AssetMarkets>();
        let mut expectation = premium / Fx::from_raw(markets.quarter_premium[m]) - Fx::ONE;
        if turn >= WEEKS_PER_QUARTER && value > 0 {
            expectation = expectation + weight * Fx::from_ratio(idle - markets.idle[m], value);
        }
        markets.idle[m] = idle;
        let most = config.market_weekly_move * Fx::from_int(i64::from(WEEKS_PER_QUARTER));
        markets.expectation[m] = Fx::clamp(expectation, -most, most).raw();
        markets.quarter_premium[m] = premium.raw();
    }

    fn idle_weight(&self, m: usize) -> Fx {
        let markets = self.markets();
        if markets.is_stock(m) {
            self.config.market_idle_weight
        } else {
            self.config.market_property_idle_weight
        }
    }

    /// The quarter's indicators: the price over the fundamental, leverage, and credit growth over
    /// the year. Returns (leverage, growth).
    fn publish(&mut self, m: usize, premium: Fx, value: i64) -> (Fx, Fx) {
        let config = self.config;
        let markets = self.world.get_mut::<AssetMarkets>();
        let slot = m * HISTORY + markets.history_index as usize;
        let year_ago = markets.debt_history[slot]; // the oldest, about to be replaced
        let debt = markets.market_debt(m);
        markets.debt_history[slot] = debt;
        let leverage = if value > 0 {
            Fx::from_ratio(debt, value)
        } else if debt > 0 {
            config.market_leverage_limit + Fx::ONE
        } else {
            Fx::ZERO
        };
        let growth = if year_ago > 0 {
            Fx::from_ratio(debt - year_ago, year_ago)
        } else if debt > 0 {
            Fx::ONE
        } else {
            Fx::ZERO
        };
        markets.published_premium[m] = premium.raw();
        markets.published_leverage[m] = leverage.raw();
        markets.published_credit_growth[m] = growth.raw();
        if m < markets.continent_count {
            // P4: what buying back every open short of the continent costs, over its value.
            let cost = short_cost(self.world, self.r, m as i32);
            let interest = if value > 0 {
                Fx::from_ratio(cost, value)
            } else {
                Fx::ZERO
            };
            self.world
                .get_mut::<AssetMarkets>()
                .published_short_interest[m] = interest.raw();
        }
        (leverage, growth)
    }

    /// What households hold above the weeks of spending they keep: a node's for its land, and
    /// the sum over the nodes of a continent's nations for its stock market (M2).
    fn idle_money(&mut self) {
        let config = self.config;
        let nodes = self.r.nodes;
        let markets = self.world.get::<AssetMarkets>();
        if self.idle.len() != markets.count() {
            *self.idle = vec![0; markets.count()];
        }
        self.idle.fill(0);
        let cash = self.world.get::<HouseholdCash>();
        let purses = self.world.get::<PurseState>();
        for n in 0..nodes.count() {
            if markets.households(nodes, n) != n {
                continue;
            }
            let idle = (cash.cash[n] - i64::from(config.bond_keep_weeks) * cash.desired[n]).max(0);
            self.idle[markets.property(nodes, n)] = idle;
            let continent = usize::try_from(purses.node_float[n])
                .ok()
                .and_then(|nation| markets.nation_continent.get(nation).copied());
            if let Some(continent) = continent.filter(|&c| c >= 0) {
                self.idle[markets.stock(continent)] += idle;
            }
        }
    }

    /// Heated above the first line; bursts above the second, or when heated and credit shrinks on
    /// a leveraged market. The bust ends once the price stops falling.
    fn judge(&mut self, m: usize, premium: Fx, leverage: Fx, growth: Fx) {
        let config = self.config;
        let markets = self.markets();
        let phase = markets.phase[m];
        if phase == BUST {
            if markets.expectation[m] >= 0 {
                self.world.get_mut::<AssetMarkets>().phase[m] = CALM;
            }
            return;
        }
        let heated = phase == HEATED;
        let burst = premium >= config.market_burst_premium
            || (heated && growth < Fx::ZERO && leverage > config.market_leverage_limit);
        if burst {
            self.burst(m, premium);
        } else if !heated && premium >= config.market_heated_premium {
            self.world.get_mut::<AssetMarkets>().phase[m] = HEATED;
            let (kind, node) = self.kind_and_node(m);
            let turn = self.turn;
            self.events.publish(MarketHeated {
                kind,
                node,
                premium,
                turn,
            });
        } else if heated && premium < config.market_heated_premium {
            self.world.get_mut::<AssetMarkets>().phase[m] = CALM;
        }
    }

    fn kind_and_node(&self, m: usize) -> (AssetMarketKind, i32) {
        let markets = self.markets();
        (markets.kind_of(m), markets.node_of(m, self.r.nodes))
    }

    /// A burst drops the price at once and turns what buyers expect. A stock market stops the
    /// credit of every nation of its continent (P5); land its nation's, only when the bank has
    /// lent enough on it.
    fn burst(&mut self, m: usize, premium: Fx) {
        let config = self.config;
        let markets = self.markets();
        let book =
            (!markets.is_stock(m)).then(|| markets.nation_count + m - markets.continent_count);
        let nation = book.map(|b| self.lender[b] as usize);
        let lent = nation.and_then(|nation| {
            self.world
                .get::<FinanceState>()
                .latest()
                .map(|latest| latest.nation_lent[nation])
        });
        let fallen = premium - config.market_burst_drop * premium;
        let markets = self.world.get_mut::<AssetMarkets>();
        markets.premium[m] = fallen.raw();
        markets.quarter_premium[m] = fallen.raw();
        markets.expectation[m] = (-config.market_burst_drop).raw();
        markets.phase[m] = BUST;
        markets.bursts[m] += 1;
        match (book, nation) {
            (Some(book), Some(nation)) => {
                let reaches = lent.is_none_or(|lent| {
                    markets.debt[book] >= config.market_crunch_share.mul_int(lent)
                });
                if reaches {
                    markets.burst_nation[nation] = true;
                }
            }
            _ => {
                let nations: Vec<usize> = markets.nations_of(m).collect();
                for n in nations {
                    markets.burst_nation[n] = true;
                }
            }
        }
        let (kind, node) = self.kind_and_node(m);
        let turn = self.turn;
        self.events.publish(MarketBurst {
            kind,
            node,
            premium,
            turn,
        });
    }
}

/// What buying back every open short of `continent`'s shares costs now.
fn short_cost(world: &WorldState, r: Refs, continent: i32) -> i64 {
    use super::shorts::{short_continent, short_price};
    let shorts = world.get::<super::securities::ShortTable>();
    (0..shorts.count())
        .filter(|&s| {
            short_continent(world, r, shorts.venture[s] != 0, shorts.asset[s]) == continent
        })
        .map(|s| {
            let (venture, asset) = (shorts.venture[s] != 0, shorts.asset[s]);
            i64::from(shorts.shares[s]) * short_price(world, r, venture, asset)
        })
        .sum()
}

fn company_books(world: &crate::WorldState, r: Refs, values: &mut [i64]) {
    use super::companies::shares;
    let Some(stock) = world.try_get::<shares::CompanyShareTable>() else {
        return;
    };
    let markets = world.get::<AssetMarkets>();
    for (s, &holder) in stock.holder.iter().enumerate() {
        if let Some(nation) = holder_nation(holder) {
            let value = shares::share_value(world, r, stock.company[s]);
            values[markets.nation_book(nation)] += stock.count[s] * value;
        }
    }
}
