//! How coin metal reaches a nation (Plan 4m Task 3, spec P1 to P3a): what its crown may take from
//! the mines by pre-emption, the booking of what it took, and the mint's bids on the market of its
//! capital. The taking itself is a step of the production job.
use super::coinage::{Coinage, CoinageRules, MetalSource};
use super::coinage_split::bullion_target;
use super::markets::{lot_owner_currency, InventoryBasis, MarketStore};
use super::metals_math::{
    bid_units, crown_shares_of, fine_mils, preempt_price, unit_par, MineTerms,
};
use super::mining_rights::{mined_metal, record_dug, METAL_KEYS};
use super::settlement::{note_inventory_sale_cost, settle_metal_purchase};
use crate::agents::money_ledger::state_excess;
use crate::agents::{BankState, FacilityTable, PurseState};
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{record_goods, Account, GoodsRecord};
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimClock;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;

/// What an item of raw solith or argen is worth to a mint, by its grade (U2a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetalGood {
    pub metal: usize,
    /// The grade's price factor and fine content, whole permille.
    pub grade: i64,
    pub par: i64,
    pub preempt: i64,
}

/// The raw coin metals of every grade, by item.
pub fn metal_goods(db: &GameDatabase) -> BTreeMap<i32, MetalGood> {
    let par = CoinageRules::of(&db.config).par;
    let mut goods = BTreeMap::new();
    for (metal, key) in METAL_KEYS.iter().enumerate() {
        for (g, factor) in db.config.grade_price_multiplier.iter().enumerate() {
            // The data gives whole permille; the nearest one undoes the rounding to Fx.
            let grade = (factor.raw() * 1000 + Fx::ONE_RAW / 2) / Fx::ONE_RAW;
            let item = QualityGrade::from_u8(g as u8).and_then(|q| db.try_get_good(key, q));
            if let Some(GoodId(item)) = item {
                let good = MetalGood {
                    metal,
                    grade,
                    par: unit_par(par[metal], grade),
                    preempt: preempt_price(par[metal], grade, db.config.mint_preempt_permille),
                };
                goods.insert(item, good);
            }
        }
    }
    goods
}

/// P3b. Plan 4c makes it true during an emergency.
pub fn purchases_suspended(_world: &WorldState, _nation: usize) -> bool {
    false
}

/// What limits each nation's pre-emption this week. The gap falls as metal is taken; the wallet may
/// not fall under `floor` by it, whatever else the week paid out of the wallet before (P2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreemptBudget {
    pub gap_value: Vec<i64>,
    pub floor: Vec<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preempted {
    pub nation: i32,
    pub facility: i32,
    pub item: i32,
    pub units: i64,
    pub coins: i64,
}

/// The coin metal of one week of production: what the job reads and what it leaves to book.
#[derive(Debug, Default)]
pub struct MetalWeek {
    pub goods: BTreeMap<i32, MetalGood>,
    pub budget: PreemptBudget,
    /// G5a: the units each mine digs for its crown over what the market asks for, fixed as the week
    /// opens.
    pub crown_shares: BTreeMap<usize, i64>,
    /// What each mine dug: (facility, units of every grade).
    pub dug: Vec<(usize, i64)>,
    pub taken: Vec<Preempted>,
    /// The same takings as sales of the mines, with the cost of what was sold.
    pub sales: Vec<(GoodsRecord, Option<InventoryBasis>)>,
}

/// What a nation lacks to its bullion target and what it may pay for metal.
struct Need {
    gap_value: i64,
    /// What metal purchases must leave in the wallet (P2).
    floor: i64,
    /// The wallet above its floor.
    spendable: i64,
    /// The wallet above its target (P3a).
    excess: i64,
}

fn need(world: &WorldState, services: &Services, nation: usize) -> Need {
    let config = &services.database.config;
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let rules = CoinageRules::of(config);
    let purses = world.get::<PurseState>();
    let continent = purses.continent_of(nation);
    let nations = (0..purses.nation_count)
        .filter(|&n| purses.continent_of(n) == continent)
        .count();
    let coinage = world.get::<Coinage>();
    let target = bullion_target(
        coinage.path_target[continent as usize],
        rules.k_permille,
        nations as i64,
        rules.bullion_years_permille,
    );
    let wallet = world.get::<BankState>().reserve[nation];
    let excess = state_excess(world, nodes, banks, config, nation as i32);
    let floor =
        i128::from((wallet - excess).max(0)) * i128::from(config.mint_wallet_floor_permille) / 1000;
    let floor = floor.min(i128::from(i64::MAX)) as i64;
    Need {
        gap_value: (target - coinage.bullion_value(nation, rules.par)).max(0),
        floor,
        spendable: (wallet - floor).max(0),
        excess: excess.max(0),
    }
}

/// Zeros for a nation that is suspended.
pub fn preempt_budget(world: &WorldState, services: &Services) -> PreemptBudget {
    let mut budget = PreemptBudget::default();
    for (nation, &suspended) in world.get::<Coinage>().suspended.iter().enumerate() {
        let need = (!suspended).then(|| need(world, services, nation));
        let (gap, floor) = need.map_or((0, 0), |n| (n.gap_value, n.floor));
        budget.gap_value.push(gap);
        budget.floor.push(floor);
    }
    budget
}

/// G5a: what each nation wants of coin metal this week, as units of each of its mines, by facility;
/// nothing for a nation that is suspended. `allowances` are the weekly caps of the mines.
pub fn crown_shares(
    world: &WorldState,
    services: &Services,
    allowances: &BTreeMap<usize, i64>,
) -> BTreeMap<usize, i64> {
    let db = &services.database;
    let par = CoinageRules::of(&db.config).par;
    let (facilities, purses) = (world.get::<FacilityTable>(), world.get::<PurseState>());
    let mut mines: BTreeMap<usize, Vec<(usize, MineTerms)>> = BTreeMap::new();
    for (&f, &allowance) in allowances {
        let nation = purses.node_float[facilities.node[f] as usize] as usize;
        let metal = mined_metal(db, facilities.def_index[f]);
        if let Some(metal) = metal.filter(|_| nation < purses.nation_count) {
            // A unit is one of mid grade, what the recipes put out; the week's grades are not drawn yet.
            let price = preempt_price(par[metal], 1000, db.config.mint_preempt_permille);
            let mine = (allowance, par[metal], price);
            mines.entry(nation).or_default().push((f, mine));
        }
    }
    let suspended = &world.get::<Coinage>().suspended;
    let mut shares = BTreeMap::new();
    for (nation, mines) in mines.into_iter().filter(|(n, _)| !suspended[*n]) {
        let need = need(world, services, nation);
        let (rows, terms): (Vec<_>, Vec<_>) = mines.into_iter().unzip();
        let units = crown_shares_of(need.gap_value, need.spendable, &terms);
        shares.extend(rows.into_iter().zip(units));
    }
    shares
}

/// Before production: a new year's figures, the week's suspensions, the budgets (P2, P3b) and what
/// the mines dig for their crowns (G5a).
pub(crate) fn open_metal_week(
    world: &mut WorldState,
    services: &Services,
    allowances: &BTreeMap<usize, i64>,
) -> MetalWeek {
    let new_year = world.get::<SimClock>().is_new_year();
    let suspended = (0..world.get::<Coinage>().nation_count())
        .map(|nation| purchases_suspended(world, nation))
        .collect();
    let coinage = world.get_mut::<Coinage>();
    coinage.suspended = suspended;
    if new_year {
        coinage.spent_on_metal.fill(0);
        coinage.mint_gain.fill(0);
    }
    MetalWeek {
        goods: metal_goods(&services.database),
        budget: preempt_budget(world, services),
        crown_shares: crown_shares(world, services, allowances),
        ..MetalWeek::default()
    }
}

/// After the job: the fine metal of every row into bullion with its cost.
pub fn book_preempted(
    world: &mut WorldState,
    goods: &BTreeMap<i32, MetalGood>,
    taken: &[Preempted],
) {
    let coinage = world.get_mut::<Coinage>();
    for row in taken {
        let good = goods[&row.item];
        coinage.buy_metal(row.nation as usize, good, row.units, row.coins);
    }
}

/// After the job: what the mines dug, the crown's metal in bullion and the mines' sales of it.
pub(crate) fn close_metal_week(world: &mut WorldState, week: MetalWeek) {
    for (facility, units) in week.dug {
        record_dug(world, facility, units);
    }
    book_preempted(world, &week.goods, &week.taken);
    for (sale, basis) in week.sales {
        // The cost names the goods row that follows it.
        if let Account::BankReserve(nation) = sale.buyer {
            let continent = world.get::<PurseState>().continent_of(nation as usize);
            note_inventory_sale_cost(world, sale, continent, basis);
        }
        record_goods(world, sale);
    }
}

impl Coinage {
    /// Metal a nation paid for, by its fine content.
    fn buy_metal(&mut self, nation: usize, good: MetalGood, units: i64, coins: i64) {
        let mils = fine_mils(units, good.grade);
        self.add_fine(nation, good.metal, mils, coins, MetalSource::Bought);
        self.spent_on_metal[nation] += coins;
    }
}

/// One metal item on the capital's market.
struct Offer {
    item: i32,
    good: MetalGood,
    cell: usize,
    price: i64,
}

/// `economy.mint_bids`: every week each nation buys metal on the market of its capital. Under its
/// bullion target it pays the market's price up to its bid, the cheapest fine metal first (P3); at
/// its target it takes what is offered at or under the pre-emption price and pays that price, from
/// its excess only (P3a).
pub struct MintBidSystem;

impl System for MintBidSystem {
    fn id(&self) -> &'static str {
        "economy.mint_bids"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    /// After the yearly mint and before the state's ordinary spending.
    fn order(&self) -> i32 {
        sim_order::DEFAULT + 2
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let goods = metal_goods(&ctx.services.database);
        for nation in 0..ctx.world.get::<Coinage>().nation_count() {
            if !ctx.world.get::<Coinage>().suspended[nation] {
                bid(&mut ctx.world, &ctx.services, &goods, nation);
            }
        }
        Ok(())
    }
}

fn bid(
    world: &mut WorldState,
    services: &Services,
    goods: &BTreeMap<i32, MetalGood>,
    nation: usize,
) {
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let capital = nodes.core[banks.nation_node(nodes, nation as i32) as usize] as usize;
    let markets = world.get::<MarketStore>();
    let mut offers: Vec<Offer> = goods
        .iter()
        .filter_map(|(&item, &good)| {
            let cell = markets.try_find_cell(capital, item)?;
            let price = i64::from(markets.price[cell]);
            (price > 0).then_some(Offer {
                item,
                good,
                cell,
                price,
            })
        })
        .collect();
    let need = need(world, services, nation);
    let short = need.gap_value > 0;
    let (mut gap, mut purse) = (need.gap_value, need.spendable);
    if short {
        // Lowest price for the fine metal first; ties in item order.
        let value = |a: &Offer, b: &Offer| i128::from(a.price) * i128::from(b.good.par);
        offers.sort_by(|a, b| value(a, b).cmp(&value(b, a)));
    } else {
        (gap, purse) = (i64::MAX, need.excess);
    }
    let bid_permille = services.database.config.mint_market_bid_permille;
    for offer in offers {
        let Offer { good, price, .. } = offer;
        let (cap, pays) = if short {
            (good.par * bid_permille / 1000, price)
        } else {
            (good.preempt, good.preempt)
        };
        if price > cap {
            continue;
        }
        let payable =
            |owner| lot_owner_currency(world, nodes, owner) == Some(nodes.continent[capital]);
        let buyer = Account::BankReserve(nation as i32);
        let on_offer = world
            .get::<MarketStore>()
            .eligible_owned_units(offer.cell, buyer, payable);
        let units = bid_units(i64::from(on_offer), pays, cap, gap, good.par, purse);
        if units > 0 {
            purse -= buy(world, nodes, &offer, nation, (units, pays));
            gap -= units * good.par;
        }
    }
}

/// Buys `units` at `pays` each and melts them into bullion; returns what left the wallet.
fn buy(
    world: &mut WorldState,
    nodes: &NodeTable,
    offer: &Offer,
    nation: usize,
    (units, pays): (i64, i64),
) -> i64 {
    let currency = world.get::<PurseState>().continent_of(nation);
    let payable = |owner| lot_owner_currency(world, nodes, owner) == Some(currency);
    let buyer = Account::BankReserve(nation as i32);
    let lots =
        world
            .get::<MarketStore>()
            .quote_owned_where(offer.cell, buyer, units as i32, payable);
    assert_eq!(
        lots.iter().map(|lot| i64::from(lot.units)).sum::<i64>(),
        units
    );
    assert!(world
        .get_mut::<MarketStore>()
        .consume_owned(offer.cell, &lots));
    let before = world.get::<BankState>().reserve[nation];
    let turn = world.get::<SimClock>().turn;
    for lot in lots {
        let qty = i64::from(lot.units);
        let sale = GoodsRecord {
            seller: lot.owner,
            buyer,
            good: offer.item,
            qty,
            value: qty * pays,
            turn,
        };
        settle_metal_purchase(world, offer.cell, sale, lot);
    }
    let paid = before - world.get::<BankState>().reserve[nation];
    world
        .get_mut::<Coinage>()
        .buy_metal(nation, offer.good, units, paid);
    paid
}
