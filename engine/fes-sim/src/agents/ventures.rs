//! `agents.ventures` (C# `VentureSystem`, `Agents/Ventures.cs`, DEC-132): each trading venture home
//! from a voyage sells its cargo at its port and pays out its profit; in port it raises its capital
//! from its households and fits out a voyage to the far port.
use super::asset_prices::Refs;
use super::bank_seizure::dealer_bid;
use super::banks::BankState;
use super::credit::{settle_liens, BondOffers, PaidLot};
use super::money_ledger::transfer_to_nation_households;
use super::private_banks::fund::{FundTable, FundVentureShares};
use super::production::lines::find_nearest_market;
use super::regional_guilds::books::{GuildBooks, SealedCargo};
use super::regional_guilds::names::law::NameLaw;
use super::securities::VentureTable;
use super::share_capital::{outstanding, pay_for_short, Desk, ShareIssuer};
use super::trade_books::market_margin;
use super::ShortTable;
use crate::agents::private_banks::deposits::pay_player;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::markets::{dealer_offer, LotMark};
use crate::economy::settlement::funded_units;
use crate::economy::{CurrencyState, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::inventory::owner_group;
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;
use std::sync::Arc;

/// C# `FinanceOrder.Ventures`.
pub const ORDER: i32 = sim_order::LATE + 8;

impl VentureTable {
    /// C# `AtSea`.
    pub fn at_sea(&self, v: usize, turn: i32) -> bool {
        self.sail_until[v] >= 0 && turn < self.sail_until[v]
    }
}

/// C# `VentureBook.Fundamental`, over the shares outstanding (K7).
pub fn venture_fundamental(world: &WorldState, config: &SimulationConfig, v: usize) -> i64 {
    let ventures = world.get::<VentureTable>();
    let shares = outstanding(world, config, ShareIssuer::Venture(v as i32));
    ((ventures.cash[v]
        + ventures.stake[v]
        + i64::from(config.venture_value_years) * ventures.profit_year[v].max(0))
        / shares.max(1))
    .max(fes_data::money::LEAST_VENTURE_PRICE)
}

/// C# `VentureBook.HouseholdShares`: the shares no one else holds.
pub fn household_shares(world: &WorldState, config: &SimulationConfig, v: usize) -> i32 {
    let shares = outstanding(world, config, ShareIssuer::Venture(v as i32)) as i32;
    shares - world.get::<VentureTable>().player_shares[v] - fund_shares(world, v)
}

/// Pays `amount` of venture `v`'s coins to its holders by shares held over shares outstanding.
pub fn pay_out_venture(
    world: &mut WorldState,
    (offers, r, turn): (&mut BondOffers, Refs, i32),
    nation: i32,
    v: usize,
    amount: i64,
) {
    let config = &r.db.config;
    let shares = outstanding(world, config, ShareIssuer::Venture(v as i32)).max(1);
    let part = |held: i32| amount * i64::from(held) / shares;
    let to_player = part(world.get::<VentureTable>().player_shares[v]);
    let to_households = part(household_shares(world, config, v));
    let payer = Account::Venture(v as i32);
    for r in fund_rows(world, v) {
        let (fund, held) = {
            let funds = world.get::<FundVentureShares>();
            (funds.fund[r] as usize, funds.shares[r])
        };
        let bank = world.get::<FundTable>().bank[fund];
        transfer(
            world,
            payer,
            Account::BankFund(bank),
            part(held),
            TransferKind::Dividend,
        );
    }
    transfer_to_nation_households(world, nation, payer, to_households, TransferKind::Dividend);
    pay_player(world, nation, payer, to_player, TransferKind::Dividend);
    let short: Vec<(i32, i32, i32)> = {
        let shorts = world.get::<ShortTable>();
        shorts
            .rows_of(true, v as i32)
            .into_iter()
            .map(|r| (shorts.seller[r], shorts.bank[r], shorts.shares[r]))
            .collect()
    };
    for (seller, bank, sold) in short {
        pay_for_short(
            world,
            offers,
            (r, turn),
            (seller, bank, nation),
            part(sold),
            true,
        );
    }
}

/// The rows of the funds' shares of venture `v` (Plan 4a P3b).
fn fund_rows(world: &WorldState, v: usize) -> Vec<usize> {
    world
        .try_get::<FundVentureShares>()
        .map_or(Vec::new(), |held| {
            (0..held.fund.len())
                .filter(|&r| held.venture[r] == v as i32)
                .collect()
        })
}

/// What the funds hold of venture `v`.
pub fn fund_shares(world: &WorldState, v: usize) -> i32 {
    let held = world.try_get::<FundVentureShares>();
    held.map_or(0, |held| {
        fund_rows(world, v).iter().map(|&r| held.shares[r]).sum()
    })
}

/// `agents.ventures`.
pub struct VentureSystem;

impl System for VentureSystem {
    fn id(&self) -> &'static str {
        "agents.ventures"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let db = Arc::clone(&ctx.services.database);
        let (seed, turn) = (ctx.seed(), ctx.turn());
        ctx.world.venture_freight.observe_week(turn);
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let mut run = Voyages {
            world: &mut ctx.world,
            events: &mut ctx.events,
            services: &ctx.services,
            schedule: &ctx.schedule,
            offers: &mut offers,
            config: &db.config,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
            seed,
            turn,
            stream: det_hash::of("agents.ventures.wreck"),
        };
        for v in 0..run.world.get::<VentureTable>().count() {
            let ventures = run.world.get::<VentureTable>();
            if ventures.at_sea(v, run.turn) {
                continue;
            }
            if ventures.sail_until[v] >= 0 {
                run.sell_cargo(v);
            } else {
                run.fit_out(v);
            }
        }
        *ctx.services.get_mut::<BondOffers>() = offers;
        Ok(())
    }
}

struct Voyages<'a> {
    world: &'a mut WorldState,
    events: &'a mut crate::events::EventBus,
    services: &'a crate::context::Services,
    schedule: &'a crate::schedule::TierSchedule,
    offers: &'a mut BondOffers,
    config: &'a SimulationConfig,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    seed: u64,
    turn: i32,
    stream: u32,
}

impl Voyages<'_> {
    fn nation(&self, v: usize) -> i32 {
        let port = self.world.get::<VentureTable>().port[v];
        self.banks.nation_of(self.nodes, port)
    }

    fn sell_cargo(&mut self, v: usize) {
        let ventures = self.world.get::<VentureTable>();
        if ventures.lost[v] != 0 {
            let key = crate::stats::losses::CarryingLossKey {
                node: ventures.port[v],
                good: ventures.good[v],
                owner: Account::Venture(v as i32),
                group: None,
                currency: ventures.continent[v],
                cause: crate::stats::losses::CarryingLossCause::SeaWreck,
            };
            let basis = (ventures.cargo_source[v] > 0 && ventures.stake[v] > 0).then_some(
                crate::economy::markets::InventoryBasis {
                    book: ventures.stake[v],
                    group: None,
                    tax: None,
                },
            );
            let units = i64::from(ventures.units[v]);
            self.world.loss_evidence.carrying.record(key, units, basis);
            crate::economy::metal_flows::destroy(self.world, key.good, units);
            self.world.get_mut::<VentureTable>().units[v] = 0;
            self.land_sealed(v, None);
        } else if ventures.units[v] > 0 {
            self.offer_cargo(v, ventures.port[v], ventures.good[v], ventures.units[v]);
        }
        if self.world.get::<VentureTable>().units[v] > 0 {
            return;
        }
        self.close(v);
    }

    fn offer_cargo(&mut self, v: usize, port: i32, good: i32, units: i32) {
        let market = self.world.get::<MarketStore>();
        let Some((node, cell)) = find_nearest_market(self.nodes, market, port, good) else {
            return;
        };
        let Some(bid) = dealer_bid(
            self.world,
            self.services,
            self.schedule,
            node as i32,
            cell,
            units,
        ) else {
            return;
        };
        let sold = bid.units;
        let buyer = bid.buyer;
        let seller = Account::Venture(v as i32);
        let worth = i64::from(sold) * bid.price;
        for (units, mark) in self.land_sealed(v, Some((units, sold))) {
            let basis = crate::economy::markets::InventoryBasis {
                book: i64::from(units) * bid.price,
                group: None,
                tax: None,
            };
            let market = self.world.get_mut::<MarketStore>();
            assert!(market.consign_owned_with_basis(cell, buyer, units, basis));
            market.seal_last(cell, mark);
        }
        let proceeds = transfer(self.world, buyer, seller, worth, TransferKind::Purchase);
        assert_eq!(proceeds, worth);
        record_goods(
            self.world,
            GoodsRecord {
                seller,
                buyer,
                good,
                qty: i64::from(sold),
                value: proceeds,
                turn: self.turn,
            },
        );
        let ventures = self.world.get_mut::<VentureTable>();
        ventures.proceeds[v] += proceeds;
        ventures.units[v] -= sold;
        let source = ventures.cargo_source[v];
        let source = if source > 0 && (source as usize) <= self.nodes.count() {
            source - 1
        } else {
            crate::stats::freight::UNKNOWN_SOURCE
        };
        self.world
            .venture_freight
            .record(self.turn, source, node as i32, good, i64::from(sold));
    }

    /// The cargo that goes ashore by its seals, the units without one first, for `sold` of the
    /// `aboard`; all of it is gone for `None`. The rest stays in the books of the voyage.
    fn land_sealed(&mut self, v: usize, cargo: Option<(i32, i32)>) -> Vec<(i32, Option<LotMark>)> {
        let Some(books) = self.world.try_get_mut::<GuildBooks>() else {
            return cargo.map_or_else(Vec::new, |(_, sold)| vec![(sold, None)]);
        };
        let of = |goods: &SealedCargo| goods.venture == v as i32;
        let Some((aboard, sold)) = cargo else {
            books.aboard.retain(|goods| !of(goods));
            return Vec::new();
        };
        let sealed: i32 = books.aboard.iter().filter(|g| of(g)).map(|g| g.units).sum();
        let plain = sold.min(aboard - sealed);
        let mut left = sold - plain;
        let mut ashore = Vec::from([(plain, None)]);
        for goods in books.aboard.iter_mut().filter(|goods| of(goods)) {
            let units = goods.units.min(left);
            goods.units -= units;
            left -= units;
            ashore.push((units, Some(goods.mark())));
        }
        books.aboard.retain(|goods| goods.units > 0);
        ashore.retain(|&(units, _)| units > 0);
        ashore
    }

    /// The voyage is over: holders expect the next to earn as the last ones did, and get this
    /// one's profit.
    fn close(&mut self, v: usize) {
        let weeks = i64::from(self.config.venture_voyage_weeks.max(1));
        let ventures = self.world.get_mut::<VentureTable>();
        let profit = ventures.proceeds[v] - ventures.stake[v];
        let yearly = profit * i64::from(WEEKS_PER_YEAR) / weeks;
        ventures.profit_year[v] = if ventures.voyages[v] == 0 {
            yearly
        } else {
            (ventures.profit_year[v] + yearly) / 2
        };
        ventures.voyages[v] += 1;
        if ventures.lost[v] != 0 {
            ventures.wrecks[v] += 1;
        }
        ventures.stake[v] = 0;
        ventures.proceeds[v] = 0;
        ventures.sail_until[v] = -1;
        ventures.good[v] = -1;
        ventures.lost[v] = 0;
        ventures.cargo_source[v] = 0;
        let cash = ventures.cash[v];
        if profit > 0 {
            self.pay_out(v, profit.min(cash));
        }
    }

    fn pay_out(&mut self, v: usize, amount: i64) {
        let nation = self.nation(v);
        let r = Refs {
            db: &self.services.database,
            nodes: self.nodes,
            banks: self.banks,
        };
        pay_out_venture(self.world, (self.offers, r, self.turn), nation, v, amount);
    }

    /// The venture's capital comes from a paid issue to the nation's funds (K5, P3b).
    fn issue_to_funds(&mut self, v: usize, want: i64) {
        let services = self.services;
        let mut desk = Desk {
            world: self.world,
            events: self.events,
            r: Refs {
                db: &services.database,
                nodes: self.nodes,
                banks: self.banks,
            },
            offers: self.offers,
            turn: self.turn,
        };
        desk.paid_issue_venture(v, want);
    }

    fn fit_out(&mut self, v: usize) {
        let config = self.config;
        let cash = self.world.get::<VentureTable>().cash[v];
        if cash < config.venture_capital {
            let want = config.venture_capital - cash;
            self.issue_to_funds(v, want);
        }
        let ventures = self.world.get::<VentureTable>();
        if ventures.cash[v] < config.venture_capital / 2 {
            return;
        }
        let (home, far, port) = (ventures.continent[v], ventures.far[v], ventures.port[v]);
        let far_continent = self.nodes.continent[far as usize];
        let store = self.world.get::<MarketStore>();
        let mut market = far;
        while market >= 0 && store.market_cell_count[market as usize] == 0 {
            market = self.nodes.parent[market as usize];
        }
        if market < 0 {
            return;
        }
        let cash = ventures.cash[v];
        let budget = if home == far_continent {
            cash
        } else {
            let reserve =
                self.world.get::<BankState>().international_reserve[far_continent as usize];
            self.world
                .get::<CurrencyState>()
                .convert(cash, home as usize, far_continent as usize)
                .min(reserve)
        };
        let Some(cell) = self.best(port, market as usize, home, far_continent, budget) else {
            return;
        };
        self.sail(v, cell, home, far_continent, budget);
    }

    fn sail(&mut self, v: usize, cell: usize, home: i32, far_continent: i32, budget: i64) {
        let store = self.world.get::<MarketStore>();
        let price = i64::from(store.price[cell]);
        let good = store.cell_good[cell];
        let cash = self.world.get::<VentureTable>().cash[v];
        let cost_in_home = |units: i64| self.outfit_cost(units * price, far_continent, home);
        let buyer = Account::Venture(v as i32);
        let mut low = 0;
        let mut high =
            i64::from(store.eligible_owned_units(cell, buyer, |_| true)).min(budget / price);
        while low < high {
            let mid = low + (high - low + 1) / 2;
            if cost_in_home(mid) <= cash {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        let units = low as i32;
        let mut stake = cost_in_home(low);
        if units <= 0 || stake <= 0 {
            return;
        }
        let fills = store.quote_owned(cell, buyer, units);
        let market = store.market_for_cell(cell);
        let first = self.world.journal.records().len();
        let payer = if home == far_continent {
            buyer
        } else {
            assert_eq!(
                transfer(
                    self.world,
                    buyer,
                    Account::InternationalReserve(home),
                    stake,
                    TransferKind::Purchase
                ),
                stake
            );
            Account::InternationalReserve(far_continent)
        };
        assert!(self
            .world
            .get_mut::<MarketStore>()
            .consume_owned(cell, &fills));
        for &fill in &fills {
            self.book_fill(
                fill,
                (payer, buyer),
                (price, good),
                (market, far_continent),
                cell,
            );
        }
        let sealed = fills
            .iter()
            .filter_map(|fill| Some((fill.units, fill.mark?)));
        let load = (good, price, sealed.collect());
        stake += self.load_sealed(v, load, market, (cash - stake, budget - low * price));
        if home != far_continent {
            self.world.journal.link_foreign(home, far_continent, first);
        }
        let mut rng = DetRandom::for_key(self.seed, self.turn, self.stream, v as i32, 0);
        let lost = rng.chance_permille(self.config.venture_loss_permille);
        let ventures = self.world.get_mut::<VentureTable>();
        ventures.stake[v] = stake;
        ventures.good[v] = good;
        // Zero denotes an unknown loading market in a pre-v2 save.
        ventures.cargo_source[v] = market + 1;
        ventures.units[v] = units;
        ventures.sail_until[v] = self.turn + self.config.venture_voyage_weeks;
        ventures.lost[v] = u8::from(lost);
    }

    /// Notes the sealed goods among a voyage's cargo and pays their makers (PN6), who live by the
    /// far port, as far as the venture's `cash` and the `reserve` there go. What it cost at home.
    fn load_sealed(
        &mut self,
        v: usize,
        (good, price, sealed): (i32, i64, Vec<(i32, LotMark)>),
        market: i32,
        (mut cash, mut reserve): (i64, i64),
    ) -> i64 {
        if sealed.is_empty() {
            return 0;
        }
        let law = NameLaw::read(self.world, self.services);
        let ventures = self.world.get::<VentureTable>();
        let (home, port) = (ventures.continent[v], ventures.port[v]);
        let far = self.nodes.continent[market as usize];
        let buyer = Account::Venture(v as i32);
        let before = cash;
        for (units, mark) in sealed {
            let aboard = &mut self.world.get_mut::<GuildBooks>().aboard;
            aboard.push(SealedCargo {
                venture: v as i32,
                good,
                name: mark.name,
                maker: mark.maker,
                units,
            });
            let worth = i64::from(units) * price;
            let Some(part) = law.makers_part(Some(mark), buyer, worth, (market, port)) else {
                continue;
            };
            let cost = |coins| self.outfit_cost(coins, far, home);
            let most = part.coins.min(reserve);
            let coins = funded_units(most, |coins| cost(coins) <= cash);
            let cost = cost(coins);
            let kind = TransferKind::MakersPart;
            let mut payer = buyer;
            if home != far {
                let reserve = Account::InternationalReserve(home);
                assert_eq!(transfer(self.world, buyer, reserve, cost, kind), cost);
                payer = Account::InternationalReserve(far);
            }
            let paid = transfer(self.world, payer, part.payee(), coins, kind);
            assert_eq!(paid, coins);
            cash -= cost;
            reserve -= coins;
        }
        before - cash
    }

    /// Pays one seller of a venture's purchase and books the sale.
    fn book_fill(
        &mut self,
        fill: crate::economy::markets::LotFill,
        (payer, buyer): (Account, Account),
        (price, good): (i64, i32),
        (market, far_continent): (i32, i32),
        cell: usize,
    ) {
        let value = i64::from(fill.units) * price;
        assert_eq!(
            transfer(self.world, payer, fill.owner, value, TransferKind::Purchase),
            value
        );
        settle_liens(self.world, fill.owner, PaidLot::whole(cell, &fill, value));
        let sale = GoodsRecord {
            seller: fill.owner,
            buyer,
            good,
            qty: i64::from(fill.units),
            value,
            turn: self.turn,
        };
        self.world
            .journal
            .record_consignment_sale(market, sale, value, 0);
        if let Some(group) = owner_group(self.world, fill.owner) {
            self.world
                .journal
                .note_external_inventory(group, far_continent, fill.basis);
        }
        self.world
            .journal
            .record_goods_in_currency(sale, far_continent);
        if matches!(fill.owner, Account::Player(_)) && value > 0 {
            self.world
                .journal
                .note_player_sale_costs([(sale.qty, fill.sale_cost())]);
        }
    }

    fn outfit_cost(&self, foreign_price: i64, foreign: i32, home: i32) -> i64 {
        if foreign == home {
            return foreign_price;
        }
        let home_coins = self.world.get::<CurrencyState>().convert(
            foreign_price,
            foreign as usize,
            home as usize,
        );
        home_coins + self.config.exchange_fee.mul_int(home_coins)
    }

    /// The far market's good in stock that sells at home for the most over its price there, by at
    /// least the margin.
    fn best(
        &self,
        port: i32,
        market: usize,
        home: i32,
        far_continent: i32,
        budget: i64,
    ) -> Option<usize> {
        let store = self.world.get::<MarketStore>();
        let need = Fx::ONE + self.config.venture_min_margin;
        let mut best_ratio = Fx::ZERO;
        let mut best = None;
        let mut margins = BTreeMap::new();
        let start = store.market_cell_start[market] as usize;
        for cell in start..start + store.market_cell_count[market] as usize {
            if store.owned_units(cell) <= 0
                || store.price[cell] <= 0
                || i64::from(store.price[cell]) > budget
            {
                continue;
            }
            let Some((home_market, home_cell)) =
                find_nearest_market(self.nodes, store, port, store.cell_good[cell])
            else {
                continue;
            };
            let margin = *margins.entry(home_market).or_insert_with(|| {
                market_margin(self.world, &self.config.dispositions, home_market as i32)
            });
            let offer = dealer_offer(store.price[home_cell], margin);
            let cost = self.outfit_cost(i64::from(store.price[cell]), far_continent, home);
            if cost <= 0 {
                continue;
            }
            let ratio = Fx::from_ratio(i64::from(offer), cost);
            if ratio < need || ratio <= best_ratio {
                continue;
            }
            best_ratio = ratio;
            best = Some(cell);
        }
        best
    }
}
