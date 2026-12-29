//! How coin metal reaches a nation (Plan 4m Task 3, spec P1 to P3a): what its crown may take from
//! the mines by pre-emption, the booking of what it took, and the mint's bids on the market of its
//! capital. The taking itself is a step of the production job.
use super::coinage::{Coinage, CoinageRules, MetalSource};
use super::coinage_split::bullion_target;
use super::credibility::Credibility;
use super::markets::{consign_sovereign, lot_owner_currency, InventoryBasis, MarketStore};
use super::metal_flows::MetalFlows;
use super::metals_math::{
    bid_units, crown_shares_of, fine_mils, melt_yield, piece_bid, preempt_price, unit_par,
    MineTerms,
};
use super::mining_rights::{mined_metal, record_dug, weekly_allowances, MiningRights, METAL_KEYS};
use super::settlement::{note_inventory_sale_cost, settle_metal_purchase};
use super::sovereign_sales::{settle_sales, settle_sovereign_sales};
use super::treasure::{is_piece, metal_content};
use super::treasure_demand::pieces;
use crate::agents::local_rule::toll::unpaid_parts;
use crate::agents::money_ledger::state_excess;
use crate::agents::sites::promised;
use crate::agents::{BankState, DemandForecast, FacilityTable, PurseState};
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{record_goods, Account, GoodsRecord};
use crate::world::{NodeBanks, NodeTable, WorkHolder, WorldState};
use crate::SimClock;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::{BTreeMap, BTreeSet};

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

/// P3b, Plan 4c X3a: true in every week that began with an emergency running.
pub fn purchases_suspended(world: &WorldState, nation: usize) -> bool {
    world
        .try_get::<Credibility>()
        .is_some_and(|c| c.in_emergency_this_week[nation] != 0)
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
    /// The metal and the fine thousandths in jewellery and plate, by item.
    pub pieces: BTreeMap<i32, (usize, i64)>,
    /// Fine thousandths per metal: out of the mines, out of the transmutation works, into the smiths
    /// and in their pieces.
    pub mined_fine: [i64; 2],
    pub made_fine: [i64; 2],
    pub worked_in: [i64; 2],
    pub pieces_out: [i64; 2],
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
pub(super) struct Need {
    pub(super) gap_value: i64,
    /// What metal purchases must leave in the wallet (P2).
    floor: i64,
    /// The wallet above its floor.
    spendable: i64,
    /// The wallet above its target (P3a).
    pub(super) excess: i64,
}

pub(super) fn need(world: &WorldState, services: &Services, nation: usize) -> Need {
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
    // A6: a state behind on its bonds buys no metal.
    if world.get::<BankState>().held(nation) {
        return Need {
            gap_value: 0,
            floor: 0,
            spendable: 0,
            excess: 0,
        };
    }
    let wallet = world.get::<BankState>().reserve[nation];
    let excess = state_excess(world, nodes, banks, config, nation as i32);
    // K-f: what the state's works under way still need stays whole.
    let promised = promised(world, WorkHolder::Nation(nation as i32));
    let aim = i128::from((wallet - excess - promised).max(0));
    let floor = aim * i128::from(config.mint_wallet_floor_permille) / 1000;
    let floor = (floor + i128::from(promised)).min(i128::from(i64::MAX)) as i64;
    Need {
        // X3a: metal on offer is still the nation's.
        gap_value: (target - coinage.metal_value(nation, rules.par)).max(0),
        floor,
        spendable: (wallet - floor).max(0),
        excess: excess.max(0),
    }
}

impl PreemptBudget {
    /// Leaves these coins of each nation's wallet alone as well.
    fn hold_back(&mut self, coins: &[i64]) {
        for (floor, coins) in self.floor.iter_mut().zip(coins) {
            *floor += coins;
        }
    }
}

/// Zeros for a nation that is suspended.
pub fn preempt_budget(world: &WorldState, services: &Services) -> PreemptBudget {
    let mut budget = PreemptBudget::default();
    for nation in 0..world.get::<Coinage>().nation_count() {
        let need = (!purchases_suspended(world, nation)).then(|| need(world, services, nation));
        let (gap, floor) = need.map_or((0, 0), |n| (n.gap_value, n.floor));
        budget.gap_value.push(gap);
        budget.floor.push(floor);
    }
    budget
}

/// The nation a coin-metal mine lies in, and its metal.
fn digs_for(world: &WorldState, db: &GameDatabase, facility: usize) -> Option<(usize, usize)> {
    let (facilities, purses) = (world.get::<FacilityTable>(), world.get::<PurseState>());
    let nation = purses.node_float[facilities.node[facility] as usize] as usize;
    let metal = mined_metal(db, facilities.def_index[facility])?;
    (nation < purses.nation_count).then_some((nation, metal))
}

/// G5a: what each nation wants of coin metal this week, as units of each of its mines, by facility;
/// nothing for a nation that is suspended. `allowances` are the weekly caps of the mines.
pub fn crown_shares(
    world: &WorldState,
    services: &Services,
    allowances: &BTreeMap<usize, i64>,
    budget: &PreemptBudget,
) -> BTreeMap<usize, i64> {
    let config = &services.database.config;
    let par = CoinageRules::of(config).par;
    let mut mines: BTreeMap<usize, Vec<(usize, MineTerms)>> = BTreeMap::new();
    for (&f, &allowance) in allowances {
        if let Some((nation, metal)) = digs_for(world, &services.database, f) {
            // A unit is one of mid grade, what the recipes put out; the week's grades are not drawn yet.
            let price = preempt_price(par[metal], 1000, config.mint_preempt_permille);
            let mine = (allowance, par[metal], price);
            mines.entry(nation).or_default().push((f, mine));
        }
    }
    let mut shares = BTreeMap::new();
    for (nation, mines) in mines {
        if purchases_suspended(world, nation) {
            continue;
        }
        let wallet = world.get::<BankState>().reserve[nation];
        let spendable = (wallet - budget.floor[nation]).max(0);
        let (rows, terms): (Vec<_>, Vec<_>) = mines.into_iter().unzip();
        let units = crown_shares_of(budget.gap_value[nation], spendable, &terms);
        shares.extend(rows.into_iter().zip(units));
    }
    shares
}

/// Before production: a new year's figures, the budgets (P2, P3b) and what the mines dig for their
/// crowns (G5a). The lords' parts of the week's tolls are still in the wallets.
pub(crate) fn open_metal_week(
    world: &mut WorldState,
    services: &Services,
    allowances: &BTreeMap<usize, i64>,
) -> MetalWeek {
    let new_year = world.get::<SimClock>().is_new_year();
    if new_year {
        let coinage = world.get_mut::<Coinage>();
        coinage.spent_on_metal.fill(0);
        coinage.mint_gain.fill(0);
    }
    let goods = services.database.goods.iter().map(|good| good.id.0);
    let pieces = goods
        .filter(|&item| is_piece(world, item))
        .filter_map(|item| Some((item, metal_content(world, item)?)));
    let mut budget = preempt_budget(world, services);
    budget.hold_back(&unpaid_parts(world, services));
    MetalWeek {
        pieces: pieces.collect(),
        goods: metal_goods(&services.database),
        crown_shares: crown_shares(world, services, allowances, &budget),
        budget,
        ..MetalWeek::default()
    }
}

/// After the job: the fine metal of every row into bullion with its cost.
pub fn book_preempted(
    world: &mut WorldState,
    goods: &BTreeMap<i32, MetalGood>,
    taken: &[Preempted],
) {
    for row in taken {
        let good = goods[&row.item];
        world
            .metal_years
            .preempted
            .entry(row.nation as usize)
            .or_default()[good.metal] += fine_mils(row.units, good.grade);
        world
            .get_mut::<Coinage>()
            .buy_metal(row.nation as usize, good, row.units, row.coins);
    }
}

/// After the job: what the mines dug, the crown's metal in bullion and the mines' sales of it.
pub(crate) fn close_metal_week(world: &mut WorldState, db: &GameDatabase, week: MetalWeek) {
    // What the nation sold before leaves at its old cost.
    settle_sales(world, db);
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

/// The cell of the metal's mid grade on the market of the nation's capital.
fn offer_cell(world: &WorldState, nation: usize, metal: usize) -> Option<usize> {
    let key = MiningRights::key(nation, metal);
    usize::try_from(world.get::<MiningRights>().capital_cell[key]).ok()
}

/// Puts up to `units` of the nation's bullion on its capital's market as mid-grade lots. Returns
/// the units on offer: fewer when bullion or the market's room is short.
pub fn offer_bullion_lots(ctx: &mut SimContext, nation: usize, metal: usize, units: i64) -> i64 {
    settle_sovereign_sales(ctx);
    let Some(cell) = offer_cell(&ctx.world, nation, metal) else {
        return 0;
    };
    let markets = ctx.world.get::<MarketStore>();
    let (room, price) = (i64::from(markets.consign_room(cell)), markets.price[cell]);
    let held = ctx.world.get::<Coinage>().bullion[metal][nation];
    let units = units.clamp(0, held.min(room));
    let owner = Account::BankReserve(nation as i32);
    // `room` is an i32, and no lot of 0 units is taken.
    if !consign_sovereign(ctx, cell, owner, units as i32, price) {
        return 0;
    }

    // The forecast infers sales from stock changes, so include non-sale flows in net supply.
    ctx.world.get_mut::<DemandForecast>().produced[cell] += units;
    ctx.world
        .get_mut::<Coinage>()
        .offer_bullion(nation, metal, units)
}

/// Takes the nation's unsold lots of solith and argen back into its bullion; returns the units.
pub fn withdraw_bullion_lots(ctx: &mut SimContext, nation: usize) -> i64 {
    settle_sovereign_sales(ctx);
    let owner = Account::BankReserve(nation as i32);
    let mut back = 0;
    for metal in 0..METAL_KEYS.len() {
        if let Some(cell) = offer_cell(&ctx.world, nation, metal) {
            let markets = ctx.world.get_mut::<MarketStore>();
            let units = i64::from(markets.withdraw_owned(cell, owner, i32::MAX));
            let coinage = ctx.world.get_mut::<Coinage>();
            coinage.withdraw_offer(nation, metal, units);
            ctx.world.get_mut::<DemandForecast>().produced[cell] -= units;
            back += units;
        }
    }
    back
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
        settle_sovereign_sales(ctx);
        let goods = metal_goods(&ctx.services.database);
        // The nations that G5a lets ask their own mines for a metal this week.
        let own_mines: BTreeSet<(usize, usize)> = weekly_allowances(&ctx.world, &ctx.services)
            .into_iter()
            .filter(|&(_, allowance)| allowance > 0)
            .filter_map(|(f, _)| digs_for(&ctx.world, &ctx.services.database, f))
            .collect();
        for nation in 0..ctx.world.get::<Coinage>().nation_count() {
            if !purchases_suspended(&ctx.world, nation) {
                bid(&mut ctx.world, &ctx.services, &goods, &own_mines, nation);
            }
        }
        Ok(())
    }
}

fn bid(
    world: &mut WorldState,
    services: &Services,
    goods: &BTreeMap<i32, MetalGood>,
    own_mines: &BTreeSet<(usize, usize)>,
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
        let payable = |owner| mint_may_pay(world, nodes, nation, owner);
        let buyer = Account::BankReserve(nation as i32);
        let on_offer = world
            .get::<MarketStore>()
            .open_units_where(offer.cell, buyer, payable);
        let units = bid_units(i64::from(on_offer), pays, cap, gap, good.par, purse);
        if units > 0 {
            let paid = buy(world, nodes, offer.item, offer.cell, nation, (units, pays));
            world
                .get_mut::<Coinage>()
                .buy_metal(nation, good, units, paid);
            purse -= paid;
            gap -= units * good.par;
            if short && own_mines.contains(&(nation, good.metal)) {
                // G5a asks the nation's mines for this metal, so it is no demand of the market.
                world.get_mut::<DemandForecast>().produced[offer.cell] -= units;
            }
        }
    }

    bid_for_pieces(world, services, nation, short, (gap, purse));
}

/// W4a: the mint rounds once per batch. Find the largest affordable batch whose
/// recovered metal fits the remaining gap, using the same valuation as the debit.
fn pieces_within_gap(limit: i64, gap: i64, content: i64, par: i64, melt: i64) -> i64 {
    let value = |n| unit_par(par, melt_yield(n, content, melt));
    if value(limit) <= gap {
        return limit;
    }
    let (mut fits, mut over) = (0, limit);
    while over - fits > 1 {
        let mid = fits + (over - fits) / 2;
        if value(mid) <= gap {
            fits = mid;
        } else {
            over = mid;
        }
    }
    fits
}

/// W5: jewellery and plate on the capital's market, for what the raw metal left of the gap and the
/// purse. What is bought is melted at once.
fn bid_for_pieces(
    world: &mut WorldState,
    services: &Services,
    nation: usize,
    short: bool,
    (mut gap, mut purse): (i64, i64),
) {
    if gap <= 0 || purse <= 0 {
        return;
    }
    let config = &services.database.config;
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let capital = nodes.core[banks.nation_node(nodes, nation as i32) as usize] as usize;
    let par = CoinageRules::of(config).par;
    let melt = config.treasure.melt_permille;
    let rate = if short {
        config.mint_market_bid_permille
    } else {
        config.mint_preempt_permille
    };
    let buyer = Account::BankReserve(nation as i32);
    for (price, item, cell) in pieces(world, capital) {
        let (metal, content) = metal_content(world, item).expect("a piece has metal");
        let cap = piece_bid(content, par[metal], melt, rate);
        if price > cap {
            continue;
        }
        let pays = if short { price } else { cap };
        let available = world
            .get::<MarketStore>()
            .open_units_where(cell, buyer, |owner| {
                mint_may_pay(world, nodes, nation, owner)
            });
        let limit = i64::from(available).min(purse / pays);
        let units = pieces_within_gap(limit, gap, content, par[metal], melt);
        if units == 0 {
            continue;
        }
        let paid = buy(world, nodes, item, cell, nation, (units, pays));
        let fine = melt_yield(units, content, melt);
        let loss = units * content - fine;
        assert!(loss >= 0);
        world.get_mut::<MetalFlows>().melt_loss[metal] += loss;
        let coinage = world.get_mut::<Coinage>();
        coinage.add_fine(nation, metal, fine, paid, MetalSource::Melted);
        coinage.spent_on_metal[nation] += paid;
        purse -= paid;
        gap -= unit_par(par[metal], fine);
    }
}

/// The mint pays owners of its own currency, but not its own crown.
fn mint_may_pay(world: &WorldState, nodes: &NodeTable, nation: usize, owner: Account) -> bool {
    owner != Account::CrownPurse(nation as i32)
        && lot_owner_currency(world, nodes, owner)
            == Some(world.get::<PurseState>().continent_of(nation))
}

/// Buys `units` at `pays` each and returns what left the wallet.
fn buy(
    world: &mut WorldState,
    nodes: &NodeTable,
    item: i32,
    cell: usize,
    nation: usize,
    (units, pays): (i64, i64),
) -> i64 {
    let payable = |owner| mint_may_pay(world, nodes, nation, owner);
    let buyer = Account::BankReserve(nation as i32);
    let lots = world
        .get::<MarketStore>()
        .quote_open_where(cell, buyer, units as i32, payable);
    assert_eq!(
        lots.iter().map(|lot| i64::from(lot.units)).sum::<i64>(),
        units
    );
    assert!(world.get_mut::<MarketStore>().consume_owned(cell, &lots));
    let before = world.get::<BankState>().reserve[nation];
    let turn = world.get::<SimClock>().turn;
    for lot in lots {
        let qty = i64::from(lot.units);
        let sale = GoodsRecord {
            seller: lot.owner,
            buyer,
            good: item,
            qty,
            value: qty * pays,
            turn,
        };
        settle_metal_purchase(world, cell, sale, lot);
    }
    before - world.get::<BankState>().reserve[nation]
}
