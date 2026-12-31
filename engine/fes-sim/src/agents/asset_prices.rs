//! What shares, venture shares, land and short sales are worth, and the bank's sales of the
//! player's holdings (C# `ShareBook`, `VentureBook`, `LandState.Price`/`SellForPlayer`,
//! `ShortRules.Required`, `BuyFacilityCommand.AskingPrice`; DEC-114, DEC-128 to DEC-134).
use super::bond_desk::{
    buyer_sentiment, offers_of, take_for_security_above, willing, HouseholdBid,
};
use super::companies::keeps_out;
use super::credit::BondOffers;
use super::facilities::FacilityTable;
use super::groups::GroupTable;
use super::investing::holder_purse;
use super::land::LandState;
use super::private_banks::fund::fund_bank;
use super::private_banks::types::share_buyers;
use super::requests::RequestBoard;
use super::research::Dues;
use super::securities::{AssetMarkets, ShareTable, ShortTable, VentureTable};
use super::share_capital::{facility_debt, listing_room, outstanding, ShareIssuer};
use super::share_income::{with_income, Holding};
use crate::agents::production::lines::find_nearest_market;
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::{HouseholdCash, HouseholdState, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeLine;
use fes_data::SimulationConfig;

/// C# `ShareTable.PlayerHolder`.
pub const PLAYER_HOLDER: i32 = i32::MIN;
/// C# `BuyFacilityCommand.EarningsYearsAsked`.
const EARNINGS_YEARS_ASKED: i64 = 2;

/// C# `ShareTable.Households(nation)`.
pub fn households_holder(nation: i32) -> i32 {
    -1 - nation
}

/// The nation whose households `holder` is in `ShareTable`: no group, player, fund, house or crown.
pub(crate) fn holder_nation(holder: i32) -> Option<i32> {
    let other =
        holder == PLAYER_HOLDER || fund_bank(holder).is_some() || holder_purse(holder).is_some();
    (holder < 0 && !other).then_some(-1 - holder)
}

/// A nonnegative bond holder is a household node. The same id in ShareTable is a group.
pub(crate) fn bond_holder_nation(r: Refs, holder: i32) -> Option<i32> {
    if holder < 0 || holder as usize >= r.nodes.count() {
        return None;
    }
    let nation = r.banks.nation_of(r.nodes, holder);
    (nation >= 0).then_some(nation)
}

/// The static tables the price rules read.
#[derive(Clone, Copy)]
pub struct Refs<'a> {
    pub db: &'a GameDatabase,
    pub nodes: &'a NodeTable,
    pub banks: &'a NodeBanks,
}

impl<'a> From<&'a crate::Services> for Refs<'a> {
    fn from(services: &'a crate::Services) -> Self {
        Self {
            db: &services.database,
            nodes: services.get(),
            banks: services.get(),
        }
    }
}

impl ShareTable {
    fn row(&self, f: i32, holder: i32) -> Option<usize> {
        (0..self.count()).find(|&r| self.facility[r] == f && self.holder[r] == holder)
    }

    /// C# `Held`.
    pub fn held(&self, f: i32, holder: i32) -> i32 {
        self.row(f, holder).map_or(0, |r| self.count[r])
    }

    /// C# `Outside`: shares of a facility that others than its group hold.
    pub fn outside(&self, f: i32) -> i32 {
        (0..self.count())
            .filter(|&r| self.facility[r] == f)
            .map(|r| self.count[r])
            .sum()
    }

    /// C# `Add`: a row reaching zero is removed by swap-back.
    pub fn add(&mut self, f: i32, holder: i32, count: i32) {
        if let Some(r) = self.row(f, holder) {
            self.count[r] += count;
            if self.count[r] == 0 {
                self.remove_row_swap_back(r);
            }
            return;
        }
        if count == 0 {
            return;
        }
        self.facility.push(f);
        self.holder.push(holder);
        self.count.push(count);
    }
}

impl AssetMarkets {
    /// C# `PropertyPremium`: the market of the node's households.
    pub fn property_premium(&self, nodes: &NodeTable, node: i32) -> Fx {
        Fx::from_raw(self.premium[self.property(nodes, node as usize)])
    }
}

impl LandState {
    /// C# `Free`: plots the node's households hold, for sale.
    pub fn free(&self, n: usize) -> i32 {
        (self.plots[n] - self.used[n] - self.player_plots[n]).max(0)
    }

    /// C# `YearRent` (DEC-134).
    pub fn year_rent(
        &self,
        households: &HouseholdState,
        config: &SimulationConfig,
        n: usize,
    ) -> i64 {
        let weekly = Fx::mul_int_clamped(households.population[n], households.income_per_head[n]);
        weekly * i64::from(WEEKS_PER_YEAR) / 1_000_000 * config.land_rent_ppm
            / i64::from((self.plots[n] - self.used[n]).max(1))
    }

    /// C# `Fundamental`: by scarcity, and some years of the plot's rent.
    pub fn fundamental(
        &self,
        nodes: &NodeTable,
        households: &HouseholdState,
        config: &SimulationConfig,
        n: usize,
    ) -> i64 {
        config.land_value[usize::from(nodes.level[n])] * i64::from(self.plots[n])
            / i64::from(self.offered(n).max(1))
            + i64::from(config.land_rent_years) * self.year_rent(households, config, n)
    }
}

/// C# `LandState.Price`: the fundamental times the node's property premium.
pub fn land_price(
    world: &WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    n: usize,
) -> i64 {
    world.get::<LandState>().price(world, nodes, config, n)
}

impl LandState {
    /// Also used with the remaining sites of a projected prehistory batch.
    pub(super) fn price(
        &self,
        world: &WorldState,
        nodes: &NodeTable,
        config: &SimulationConfig,
        n: usize,
    ) -> i64 {
        let fundamental = self.fundamental(nodes, world.get::<HouseholdState>(), config, n);
        let premium = world
            .get::<AssetMarkets>()
            .property_premium(nodes, n as i32);
        premium
            .mul_int(fundamental)
            .max(fes_data::money::LEAST_LAND_PRICE)
    }
}

/// C# `LandState.SellForPlayer`: plots sold one at a time to the node's households, as far as they
/// can pay. Returns the coins raised.
pub fn sell_land_for_player(
    world: &mut WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    n: usize,
    mut count: i32,
) -> i64 {
    let households = if nodes.absorbed() {
        nodes.core[n] as usize
    } else {
        n
    };
    let mut raised = 0;
    while count > 0 && world.get::<LandState>().player_plots[n] > 0 {
        let price = land_price(world, nodes, config, n);
        if world.get::<HouseholdCash>().cash[households] < price {
            break;
        }
        transfer(
            world,
            Account::Households(n as i32),
            Account::Player(nodes.continent[n]),
            price,
            TransferKind::Purchase,
        );
        world.get_mut::<LandState>().player_plots[n] -= 1;
        raised += price;
        count -= 1;
    }
    raised
}

fn worth(r: Refs, markets: &MarketStore, node: i32, lines: &[RecipeLine]) -> i64 {
    lines
        .iter()
        .filter_map(|line| {
            find_nearest_market(r.nodes, markets, node, line.good.0)
                .map(|(_, cell)| i64::from(line.quantity) * i64::from(markets.price[cell]))
        })
        .sum()
}

/// C# `NpcLending.FacilityValue`.
pub fn facility_value(db: &GameDatabase, facilities: &FacilityTable, f: usize) -> i64 {
    let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
    db.config.facility_value[tier] * i64::from(facilities.level[f])
}

/// C# `NpcLending.FacilityUpkeep`.
pub fn facility_upkeep(db: &GameDatabase, facilities: &FacilityTable, f: usize) -> i64 {
    let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
    db.config.facility_upkeep[tier] * i64::from(facilities.level[f])
}

/// C# `BuyFacilityCommand.WeeklyEarnings`: a week at the nearest prices, less wages, inputs, aids,
/// the royalty and upkeep.
pub fn weekly_earnings(world: &WorldState, r: Refs, f: usize) -> i64 {
    let config = &r.db.config;
    let facilities = world.get::<FacilityTable>();
    let markets = world.get::<MarketStore>();
    let recipe = facilities.recipe_of(r.db, f);
    let node = facilities.node[f];
    let wages: i64 = recipe
        .outputs
        .iter()
        .map(|line| {
            let usual = i64::from(markets.good_usual_price[line.good.0 as usize]);
            config
                .facility_output_wage
                .mul_int(i64::from(line.quantity) * usual)
        })
        .sum();
    let outputs = worth(r, markets, node, &recipe.outputs);
    let dues = Dues::of_workshop(world, r, f);
    let royalty = dues.map_or(0, |dues| dues.on(markets.usual_worth(&recipe.outputs)));
    let week = outputs
        - wages
        - royalty
        - worth(r, markets, node, &recipe.inputs)
        - worth(r, markets, node, &recipe.aids);
    let level = facilities.level[f];
    let scale = Fx::from_int(i64::from(level))
        * (Fx::ONE + config.facility_expansion_bonus * Fx::from_int(i64::from(level - 1)));
    scale.mul_int(week) - facility_upkeep(r.db, facilities, f)
}

/// C# `BuyFacilityCommand.AskingPrice` (DEC-114).
pub fn asking_price(world: &WorldState, r: Refs, f: usize) -> i64 {
    let facilities = world.get::<FacilityTable>();
    let earnings =
        weekly_earnings(world, r, f).max(0) * i64::from(WEEKS_PER_YEAR) * EARNINGS_YEARS_ASKED;
    let money = facilities.cash[f] + world.get::<RequestBoard>().escrow_of(f as i32);
    facility_value(r.db, facilities, f) + earnings + money.max(0)
}

/// C# `ShareBook.Fundamental`: the asking price over the shares.
/// The asking price less the facility's loans, over the shares outstanding, at least `LEAST_SHARE_PRICE` (K3a).
pub fn share_fundamental(world: &WorldState, r: Refs, f: usize) -> i64 {
    let held = asking_price(world, r, f) - facility_debt(world, f);
    let shares = outstanding(world, &r.db.config, ShareIssuer::Facility(f as i32));
    (held / shares.max(1)).max(fes_data::money::LEAST_SHARE_PRICE)
}

/// C# `ShareBook.Price`: the fundamental times the premium of its continent's market (U2).
pub fn share_price(world: &WorldState, r: Refs, f: usize) -> i64 {
    let fundamental = share_fundamental(world, r, f);
    let node = world.get::<FacilityTable>().node[f];
    let nation = r.banks.nation_of(r.nodes, node);
    world
        .get::<AssetMarkets>()
        .nation_premium(nation)
        .mul_int(fundamental)
        .max(fes_data::money::LEAST_SHARE_PRICE)
}

/// C# `VentureBook.Price`.
pub fn venture_price(world: &WorldState, config: &SimulationConfig, v: usize) -> i64 {
    let ventures = world.get::<VentureTable>();
    let fundamental = crate::agents::ventures::venture_fundamental(world, config, v);
    world
        .get::<AssetMarkets>()
        .stock_premium(ventures.continent[v])
        .mul_int(fundamental)
        .max(fes_data::money::LEAST_VENTURE_PRICE)
}

/// C# `ShortRules.Required`: `share` of what buying back the short sales held at `bank` costs.
pub fn short_required(world: &WorldState, r: Refs, bank: i32, share: Fx) -> i64 {
    let shorts = world.get::<ShortTable>();
    let mut value = 0i64;
    for s in 0..shorts.count() {
        if shorts.bank[s] != bank || shorts.seller[s] != PLAYER_HOLDER {
            continue; // a fund's short never raises the player's margin
        }
        let asset = shorts.asset[s] as usize;
        let price = if shorts.venture[s] != 0 {
            venture_price(world, &r.db.config, asset)
        } else {
            share_price(world, r, asset)
        };
        value += i64::from(shorts.shares[s]) * price;
    }
    share.mul_int(value)
}

/// Shares sold in one order: how many the group bought back and how many the households took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShareSale {
    pub price: i64,
    pub to_group: i32,
    pub to_households: i32,
}

impl ShareSale {
    pub fn count(&self) -> i32 {
        self.to_group + self.to_households
    }

    pub fn coins(&self) -> i64 {
        i64::from(self.count()) * self.price
    }
}

/// Who buys the shares of a facility on offer this week (DEC-130): its group, as many as it can
/// pay for, and the nation's households the rest.
struct ShareBuyers {
    group: i32,
    nation: i32,
    sale: ShareSale,
    households: Option<HouseholdBid>,
}

impl ShareBuyers {
    fn of(
        world: &WorldState,
        offers: &mut BondOffers,
        (r, turn): (Refs, i32),
        f: usize,
        payee: Account,
        count: i32,
    ) -> Self {
        let price = share_price(world, r, f);
        let facilities = world.get::<FacilityTable>();
        let group = facilities.group[f];
        let nation = r.banks.nation_of(r.nodes, facilities.node[f]);
        let to_group = if group >= 0 && !keeps_out(world, group) {
            let cash = world.get::<GroupTable>().cash[group as usize];
            i64::from(count).min(cash.max(0) / price) as i32
        } else {
            0
        };
        let households = (count > to_group && nation >= 0).then(|| {
            offers_of(offers, world, &r.db.config, turn);
            let want = i64::from(count - to_group) * price;
            let subject = (group >= 0).then_some(group);
            let sentiment = buyer_sentiment(world, &r.db.config, nation, subject);
            HouseholdBid::of(world, offers, nation, (payee, want, price), sentiment)
        });
        let to_households = households.as_ref().map_or(0, |bid| bid.total / price) as i32;
        Self {
            group,
            nation,
            sale: ShareSale {
                price,
                to_group,
                to_households,
            },
            households,
        }
    }

    /// The buyers pay `payee` and take the shares from `holder`.
    fn buy(
        self,
        world: &mut WorldState,
        offers: &mut BondOffers,
        f: usize,
        (holder, payee): (i32, Account),
    ) -> ShareSale {
        let kind = TransferKind::Transfer;
        if let Some(bid) = self.households {
            bid.collect(world, offers, payee, kind);
        }
        let ShareSale {
            price,
            to_group,
            to_households,
        } = self.sale;
        let buyback = i64::from(to_group) * price;
        // A facility without a group has no account to pay from.
        if buyback > 0 {
            transfer(world, Account::Group(self.group), payee, buyback, kind);
        }
        let shares = world.get_mut::<ShareTable>();
        shares.add(f as i32, holder, -self.sale.count());
        if to_households > 0 {
            shares.add(f as i32, households_holder(self.nation), to_households);
        }
        self.sale
    }
}

fn player_payee(world: &WorldState, r: Refs, f: usize) -> Account {
    let node = world.get::<FacilityTable>().node[f];
    Account::Player(r.nodes.continent[node as usize])
}

/// What `sell_shares_for_player` would sell now; `offers` are filled for the week if need be.
pub fn quote_shares_for_player(
    world: &WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    f: usize,
    count: i32,
) -> ShareSale {
    let payee = player_payee(world, r, f);
    let count = count.min(world.get::<ShareTable>().held(f as i32, PLAYER_HOLDER));
    ShareBuyers::of(world, offers, (r, turn), f, payee, count).sale
}

/// C# `ShareBook.SellForPlayer` (DEC-130): the group buys back what it can pay for, the nation's
/// households the rest.
pub fn sell_shares_for_player(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    f: usize,
    count: i32,
) -> ShareSale {
    sell_shares_above(world, offers, r, turn, f, count, 1)
}

pub(super) fn sell_shares_above(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    f: usize,
    count: i32,
    minimum: i64,
) -> ShareSale {
    let whole = world.get::<ShareTable>().held(f as i32, PLAYER_HOLDER);
    let holder = (PLAYER_HOLDER, player_payee(world, r, f));
    let sale = sell_shares_of(world, offers, r, turn, f, holder, count, minimum);
    let nation = r
        .banks
        .nation_of(r.nodes, world.get::<FacilityTable>().node[f]);
    with_income(world, |s| {
        s.closed(
            Holding::Facility(f as i32),
            i64::from(sale.count()),
            i64::from(whole),
            sale.coins(),
            nation,
        );
    });
    sale
}

/// Sells `holder`'s shares of facility `f` to those who buy this week, `payee` taking the coins;
/// nothing is sold for less than `minimum` in all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sell_shares_of(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    f: usize,
    (holder, payee): (i32, Account),
    count: i32,
    minimum: i64,
) -> ShareSale {
    let count = count.min(world.get::<ShareTable>().held(f as i32, holder));
    if count <= 0 {
        return ShareSale::default();
    }
    let buyers = ShareBuyers::of(world, offers, (r, turn), f, payee, count);
    if buyers.sale.coins() < minimum {
        return ShareSale::default();
    }
    buyers.buy(world, offers, f, (holder, payee))
}

/// C# `VentureBook.SellForPlayer` (DEC-130): to the port nation's households, as far as they pay.
pub fn sell_venture_shares_for_player(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    v: usize,
    count: i32,
) -> i64 {
    sell_venture_shares_above(world, offers, r, turn, v, count, 1)
}

pub(super) fn sell_venture_shares_above(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    v: usize,
    count: i32,
    minimum: i64,
) -> i64 {
    let ventures = world.get::<VentureTable>();
    let count = count.min(ventures.player_shares[v]);
    let payee = Account::Player(ventures.continent[v]);
    let price = venture_price(world, &r.db.config, v);
    let nation = r
        .banks
        .nation_of(r.nodes, world.get::<VentureTable>().port[v]);
    let want = i64::from(count) * price;
    if nation < 0 {
        return 0;
    }
    let sentiment = buyer_sentiment(world, &r.db.config, nation, None);
    let taken = take_for_security_above(
        world,
        offers,
        &r.db.config,
        turn,
        nation,
        (payee, want, price),
        (TransferKind::Transfer, sentiment),
        minimum,
    );
    let sold = (taken / price) as i32;
    let held = &mut world.get_mut::<VentureTable>().player_shares[v];
    let whole = i64::from(*held);
    *held -= sold;
    let raised = i64::from(sold) * price;
    with_income(world, |s| {
        s.closed(
            Holding::Venture(v as i32),
            i64::from(sold),
            whole,
            raised,
            nation,
        );
    });
    raised
}

/// C# `ShareBook.List`: a group raises up to `amount` by selling its own shares to the nation's
/// funds and banks, keeping control; no share is created (K4). Returns the coins raised.
pub fn list_shares(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r: Refs,
    turn: i32,
    f: usize,
    nation: i32,
    payment: (Account, i64),
) -> i64 {
    let (payee, amount) = payment;
    let fi = f as i32;
    let room = listing_room(world, &r.db.config, f);
    let price = share_price(world, r, f);
    let whole = amount / price + i64::from(amount % price > 0);
    let wanted = room.min(whole) as i32;
    if wanted <= 0 {
        return 0;
    }
    let want = i64::from(wanted) * price;
    let group = world.get::<FacilityTable>().group[f];
    let sentiment = buyer_sentiment(world, &r.db.config, nation, (group >= 0).then_some(group));
    take_issue(
        world,
        offers,
        (&r.db.config, turn),
        (fi, nation),
        (payee, want, price),
        sentiment,
    )
}

/// New shares of facility `f` go to `nation`'s funds, the one with more coins first, each as far
/// as its offer goes in whole shares (rule P3b). A bank buys no new shares of a paid issue.
pub(crate) fn take_issue(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (config, turn): (&SimulationConfig, i32),
    (f, nation): (i32, i32),
    (payee, want, price): (Account, i64, i64),
    sentiment: i32,
) -> i64 {
    offers_of(offers, world, config, turn);
    let buyers = share_buyers(world, config, nation);
    let offered: i64 = buyers.iter().map(|b| b.offer(world, offers)).sum();
    let mut left = want.min(willing(offered, sentiment));
    let mut taken = 0;
    for buyer in buyers {
        let count = (left.min(buyer.available(world, offers)) / price) as i32;
        if count <= 0 {
            continue;
        }
        let cost = i64::from(count) * price;
        let paid = buyer.pay(world, offers, (payee, cost), TransferKind::ShareIssue);
        assert_eq!(paid, cost, "a buyer has the coins it offers");
        world
            .get_mut::<ShareTable>()
            .add(f, buyer.share_holder(), count);
        left -= cost;
        taken += cost;
    }
    taken
}
