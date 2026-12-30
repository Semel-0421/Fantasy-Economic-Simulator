//! Treasure (Plan 4m Task 4, spec W2, W3, W6, W7): the raw coin metal, jewellery and plate that
//! households, nobles and nations keep. Nothing wears; a stock falls only by an offer.
use super::markets::{consign_sovereign, is_sovereign, MarketStore};
use super::metal_purchases::{metal_goods, MetalGood};
use super::metals_math::content_mils;
use super::treasure_demand::{crown_purchases, noble_purchases};
use super::{read_i64s, write_i64s, HouseholdCash};
use crate::agents::requests::{poster_for_request_id, Poster};
use crate::agents::splendour::Splendour;
use crate::agents::NobleState;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{Account, Record, TransferKind};
use crate::world::{Component, NodeTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, GoodId, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{GoodTags, RecipeLine};
use std::collections::BTreeMap;

/// Who keeps treasure: the households of a market node, the house seated at a node, a nation's
/// crown (bought from its purse) and the nation itself.
#[derive(Clone, Copy, Debug)]
pub enum Holder {
    Households(i32),
    Noble(i32),
    Crown(i32),
    State(i32),
}

impl Holder {
    /// The crown or the nation, which keep pieces only.
    fn keeps_pieces_only(self) -> bool {
        matches!(self, Holder::Crown(_) | Holder::State(_))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Treasure {
    /// Items (good and grade) of the goods tagged `treasure`, in id order.
    pub items: Vec<i32>,
    pub metal: Vec<u8>,
    /// Fine thousandths in one unit.
    pub content: Vec<i64>,
    /// 1 for a worked piece, which loses a part in melting; 0 for raw metal.
    pub melts: Vec<u8>,
    /// Market node × item.
    pub household: Vec<i64>,
    /// House × item.
    pub noble: Vec<i64>,
    /// Nation × item.
    pub crown: Vec<i64>,
    /// Nation × item, apart from the crown's.
    pub state: Vec<i64>,
    /// Per house: what left its purse last week (W6).
    pub last_outflow: Vec<i64>,
    /// Per house: the market where it buys and sells. Derived from the map, not saved.
    seats: Vec<i32>,
    /// The order of sale: raw metal, plate, jewellery, the lowest grade first. Not saved.
    order: Vec<usize>,
}

impl Treasure {
    pub(crate) fn new(db: &GameDatabase, nodes: &NodeTable, nations: usize) -> Self {
        let seat = |n: usize| match nodes.ancestor_at(n as i32, WorldLevel::City) {
            city if city >= 0 && nodes.level_of(n as i32) == WorldLevel::Village => city,
            _ => nodes.core[n],
        };
        let mut t = Self {
            seats: (0..nodes.count()).map(seat).collect(),
            ..Self::default()
        };
        let raw = metal_goods(db);
        for good in db.goods.iter().filter(|g| g.tags.has(GoodTags::TREASURE)) {
            let item = good.id.0;
            let factor = db.config.grade_price_multiplier[good.grade() as usize];
            let grade = (factor.raw() * 1000 + Fx::ONE_RAW / 2) / Fx::ONE_RAW;
            let (metal, units, pieces) = match raw.get(&item) {
                Some(m) => (m.metal, 1, 1),
                None => smith_terms(db, good.id, &raw),
            };
            t.items.push(item);
            t.metal.push(metal as u8);
            t.melts.push(u8::from(!raw.contains_key(&item)));
            t.content.push(content_mils(units, pieces, grade));
        }
        let k = t.items.len();
        t.order = (0..k).collect();
        t.order
            .sort_by_key(|&i| (t.melts[i], t.melts[i] * (1 - t.metal[i]), t.items[i]));
        t.household = vec![0; k * nodes.count()];
        t.noble = vec![0; k * nodes.count()];
        t.crown = vec![0; k * nations];
        t.state = vec![0; k * nations];
        t.last_outflow = vec![0; nodes.count()];
        t
    }

    /// Whether who buys the good lays it by.
    pub(crate) fn has(&self, good: i32) -> bool {
        self.items.binary_search(&good).is_ok()
    }

    fn row(&self, h: Holder) -> (&[i64], usize) {
        match h {
            Holder::Households(n) => (&self.household, n as usize),
            Holder::Noble(n) => (&self.noble, n as usize),
            Holder::Crown(n) => (&self.crown, n as usize),
            Holder::State(n) => (&self.state, n as usize),
        }
    }

    fn stock(&self, h: Holder) -> &[i64] {
        let (v, n) = self.row(h);
        &v[n * self.items.len()..(n + 1) * self.items.len()]
    }

    fn change(&mut self, h: Holder, i: usize, units: i64) {
        let id = self.row(h).1 * self.items.len() + i;
        let v = match h {
            Holder::Households(_) => &mut self.household,
            Holder::Noble(_) => &mut self.noble,
            Holder::Crown(_) => &mut self.crown,
            Holder::State(_) => &mut self.state,
        };
        v[id] += units;
        assert!(v[id] >= 0);
    }
}

/// The metal a piece is made of, and the units in and pieces out of its smith's era-1 recipe.
fn smith_terms(
    db: &GameDatabase,
    piece: GoodId,
    raw: &BTreeMap<i32, MetalGood>,
) -> (usize, i64, i64) {
    let is_piece = |l: &&RecipeLine| l.good.base_index() == piece.base_index();
    let recipe = db
        .recipes
        .iter()
        .find(|r| r.key.ends_with("_e1") && r.outputs.iter().any(|l| is_piece(&l)))
        .expect("a treasure good has an era-1 recipe");
    let (metal, units) = recipe
        .inputs
        .iter()
        .find_map(|l| Some((raw.get(&l.good.0)?.metal, i64::from(l.quantity))))
        .expect("a piece is made of solith or argen");
    let pieces = recipe.outputs.iter().filter(is_piece);
    (metal, units, pieces.map(|l| i64::from(l.quantity)).sum())
}

/// The metal and the fine thousandths in one unit of an item of treasure.
pub fn metal_content(world: &WorldState, item: i32) -> Option<(usize, i64)> {
    let t = world.try_get::<Treasure>()?;
    let i = t.items.binary_search(&item).ok()?;
    Some((usize::from(t.metal[i]), t.content[i]))
}

/// Whether the item is jewellery or plate.
pub fn is_piece(world: &WorldState, item: i32) -> bool {
    let t = world.get::<Treasure>();
    t.items.binary_search(&item).is_ok_and(|i| t.melts[i] != 0)
}

/// W2: what the holder bought of a treasure item joins its stock; any other item is used up.
pub fn keep(world: &mut WorldState, h: Holder, item: i32, units: i64) {
    let t = world.get_mut::<Treasure>();
    if let Ok(i) = t.items.binary_search(&item) {
        assert!(units >= 0 && (!h.keeps_pieces_only() || t.melts[i] != 0));
        t.change(h, i, units);
    }
}

/// What the holder keeps, at the base prices of the data. What it has put up for sale is not in it.
pub fn base_worth(world: &WorldState, db: &GameDatabase, h: Holder) -> i64 {
    let t = world.get::<Treasure>();
    let kept = t.items.iter().zip(t.stock(h));
    kept.map(|(&item, units)| units * i64::from(db.good(GoodId(item)).base_price))
        .sum()
}

/// The holder's market and the account that owns its lots there.
pub(crate) fn location(world: &WorldState, h: Holder) -> (usize, Account) {
    let t = world.get::<Treasure>();
    let capital = |n: i32| t.seats[world.account_nation_node(n) as usize] as usize;
    match h {
        Holder::Households(n) => (
            n as usize,
            Account::Households(world.household_account_node(n)),
        ),
        Holder::Noble(n) => (t.seats[n as usize] as usize, Account::Noble(n)),
        Holder::Crown(n) => (capital(n), Account::CrownPurse(n)),
        Holder::State(n) => (capital(n), Account::BankReserve(n)),
    }
}

/// W6: consigns the holder's treasure to its market until its value there covers `wanted`, the
/// stock is empty or the market has no room. Returns the units offered.
pub fn offer(ctx: &mut SimContext, h: Holder, mut wanted: i64) -> i64 {
    let (market, owner) = location(&ctx.world, h);
    let mut total = 0;
    for j in 0..ctx.world.get::<Treasure>().items.len() {
        if wanted <= 0 {
            break;
        }
        let t = ctx.world.get::<Treasure>();
        let i = t.order[j];
        let stock = t.stock(h)[i];
        if stock == 0 {
            continue;
        }
        let m = ctx.world.get::<MarketStore>();
        let Some(cell) = m.try_find_cell(market, t.items[i]) else {
            continue;
        };
        let price = m.price[cell];
        if price <= 0 {
            continue;
        }
        let units = stock
            .min(i64::from(m.consign_room(cell)))
            .min(1 + (wanted - 1) / i64::from(price)) as i32;
        if units <= 0 {
            continue;
        }
        let ok = if is_sovereign(owner) {
            consign_sovereign(ctx, cell, owner, units, price)
        } else {
            ctx.world
                .get_mut::<MarketStore>()
                .consign_owned(cell, owner, units)
        };
        if ok {
            ctx.world
                .get_mut::<Treasure>()
                .change(h, i, -i64::from(units));
            wanted -= i64::from(units) * i64::from(price);
            total += i64::from(units);
        }
    }
    total
}

/// The (item index, market cell) of what the holder can hold. A nation's raw metal on the market
/// is bullion on offer and no treasure.
fn cells(world: &WorldState, h: Holder) -> impl Iterator<Item = (usize, usize)> + '_ {
    let market = location(world, h).0;
    let t = world.get::<Treasure>();
    let m = world.get::<MarketStore>();
    t.items.iter().enumerate().filter_map(move |(i, &item)| {
        if h.keeps_pieces_only() && t.melts[i] == 0 {
            return None;
        }
        Some((i, m.try_find_cell(market, item)?))
    })
}

/// Takes the holder's unsold treasure back into its stock. Returns the units.
pub fn take_back(world: &mut WorldState, h: Holder) -> i64 {
    let owner = location(world, h).1;
    let mut total = 0;
    for (i, cell) in cells(world, h).collect::<Vec<_>>() {
        let n = i64::from(
            world
                .get_mut::<MarketStore>()
                .withdraw_owned(cell, owner, i32::MAX),
        );
        world.get_mut::<Treasure>().change(h, i, n);
        total += n;
    }
    total
}

/// Worked pieces still held, by item, units and local market price. Excludes consignments.
pub fn kept_pieces(world: &WorldState, h: Holder) -> impl Iterator<Item = (i32, i64, i32)> + '_ {
    let t = world.get::<Treasure>();
    let stock = t.stock(h);
    let m = world.get::<MarketStore>();
    cells(world, h).filter_map(move |(i, c)| {
        (t.melts[i] != 0 && stock[i] > 0).then_some((t.items[i], stock[i], m.price[c]))
    })
}

/// W7: the stock and the unsold lots at the price of the holder's market.
pub fn wealth(world: &WorldState, h: Holder) -> i64 {
    let stock = world.get::<Treasure>().stock(h);
    let m = world.get::<MarketStore>();
    let kept: i64 = cells(world, h)
        .map(|(i, c)| stock[i] * i64::from(m.price[c]))
        .sum();
    kept + on_offer(world, h)
}

/// The holder's unsold lots of treasure at the market's price.
pub(crate) fn on_offer(world: &WorldState, h: Holder) -> i64 {
    let owner = location(world, h).1;
    let m = world.get::<MarketStore>();
    cells(world, h)
        .map(|(_, c)| i64::from(m.owned_by(c, owner)) * i64::from(m.price[c]))
        .sum()
}

/// W6: offers treasure for the part of a shortfall that the unsold lots do not cover yet.
fn sell_for(ctx: &mut SimContext, h: Holder, short: i64) {
    if short > 0 && ctx.world.get::<Treasure>().stock(h).iter().any(|&n| n > 0) {
        let wanted = short - on_offer(&ctx.world, h);
        offer(ctx, h, wanted);
    }
}

impl Component for Treasure {
    fn key(&self) -> &'static str {
        "economy.treasure"
    }
    fn version(&self) -> i32 {
        2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for col in [
            &self.household,
            &self.noble,
            &self.crown,
            &self.state,
            &self.last_outflow,
        ] {
            write_i64s(w, col);
        }
    }
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 2 {
            return Err(IoError::InvalidLength);
        }
        for col in [
            &mut self.household,
            &mut self.noble,
            &mut self.crown,
            &mut self.state,
            &mut self.last_outflow,
        ] {
            read_i64s(r, col)?;
            if col.iter().any(|&n| n < 0) {
                return Err(IoError::InvalidLength);
            }
        }
        let raw = |(i, &n): (usize, &i64)| n != 0 && self.melts[i % self.items.len()] == 0;
        if [&self.crown, &self.state]
            .into_iter()
            .any(|stock| stock.iter().enumerate().any(raw))
        {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}
/// `economy.treasure`: every week households and nobles short of coins offer treasure (W6), then
/// nobles and nations buy pieces (W2a).
pub struct TreasureSystem;

impl System for TreasureSystem {
    fn id(&self) -> &'static str {
        "economy.treasure"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    /// After the week's last payment out of a noble's purse (`agents.nobles`).
    fn order(&self) -> i32 {
        sim_order::LATE + 17
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.world.try_get::<NobleState>().is_none() {
            return Ok(());
        }
        let config = &ctx.services.database.config;
        let weeks = i64::from(config.bond_keep_weeks);
        let noble_weeks = config.treasure.noble_keep_weeks;
        let houses = ctx.world.get::<Treasure>().last_outflow.len();
        for n in 0..houses {
            let cash = ctx.world.get::<HouseholdCash>();
            let short = weeks * cash.desired[n] - cash.cash[n];
            sell_for(ctx, Holder::Households(n as i32), short);
            let keep = noble_weeks * ctx.world.get::<Treasure>().last_outflow[n];
            let short = keep - ctx.world.get::<NobleState>().cash[n];
            sell_for(ctx, Holder::Noble(n as i32), short);
        }
        let outflow = noble_outflow(&ctx.world, houses);
        for (n, &amount) in outflow.iter().enumerate() {
            noble_purchases(&mut ctx.world, &ctx.services, n, amount);
        }
        let nations = ctx
            .services
            .get::<NodeTable>()
            .level_count(WorldLevel::Nation);
        for nation in 0..nations {
            crown_purchases(&mut ctx.world, &ctx.services, nation as usize);
        }
        let outflow = noble_outflow(&ctx.world, houses);
        ctx.world.get_mut::<Treasure>().last_outflow = outflow;
        Ok(())
    }
}

/// Whether the coins are not spent on living (P-m): fund units, shares, bonds, what goes to the state as a
/// loan or gift, and the price of a work: its material, on order too, haul and hands, and what a
/// farm opens with.
fn is_saved(paid: &Record) -> bool {
    use TransferKind::*;
    match paid.kind {
        Deposit => matches!(paid.payee, Account::BankFund(_)) || is_order_of_site(paid.payee),
        ShareIssue | BondIssue | BondSale | CrownLoan | CrownGrant => true,
        SiteGoods | Fee | Construction | Seeding => true,
        _ => false,
    }
}

fn is_order_of_site(account: Account) -> bool {
    let Account::RequestEscrow(id @ 0..) = account else {
        return false;
    };
    matches!(poster_for_request_id(id), Poster::Site(_))
}

/// Per house: what it spent this week, by the journal, without what a rival made it add (S-j).
fn noble_outflow(world: &WorldState, houses: usize) -> Vec<i64> {
    let turn = world.get::<SimClock>().turn;
    let race = &world.get::<Splendour>().race;
    let mut out: Vec<i64> = race.iter().map(|paid| -paid).collect();
    out.resize(houses, 0);
    let week = world.journal.week_records(turn).iter();
    for r in week.filter(|r| !is_saved(r)) {
        if let Account::Noble(n) = r.payer {
            out[n as usize] += r.amount;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::requests::request_id;
    use crate::stats::{transfer, transfer_to_buffer};

    /// The reader before it read from the journal's end.
    fn over_the_whole_quarter(world: &WorldState, houses: usize) -> Vec<i64> {
        let turn = world.get::<SimClock>().turn;
        let mut out = vec![0; houses];
        for r in world.journal.records().iter().filter(|r| r.turn == turn) {
            if let Account::Noble(n) = r.payer {
                out[n as usize] += r.amount;
            }
        }
        out
    }

    #[test]
    fn a_house_invests_its_share_issue() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let houses = world.get::<NobleState>().cash.len();
        world.get_mut::<NobleState>().cash[0] = 100;
        let before = noble_outflow(world, houses);
        let (from, to) = (Account::Noble(0), Account::Group(0));
        assert_eq!(
            transfer(world, from, to, 100, TransferKind::ShareIssue),
            100
        );
        assert_eq!(noble_outflow(world, houses), before);
    }

    #[test]
    fn a_houses_outflow_is_the_weeks_alone() {
        let mut sim = crate::stats::journal_tests::fixture();
        for week in 1..8 {
            sim.step().unwrap();
            let world = &mut sim.context_mut().world;
            let houses = world.get::<NobleState>().cash.len();
            assert_eq!(noble_outflow(world, houses), vec![0; houses]);
            world.get_mut::<NobleState>().cash[0] = 1_000;
            for amount in [week, 10 * week] {
                let (from, to) = (Account::Noble(0), Account::Noble(1));
                transfer(world, from, to, amount, TransferKind::Transfer);
            }
            let outflow = noble_outflow(world, houses);
            assert_eq!(outflow[0], 11 * week);
            assert_eq!(outflow, over_the_whole_quarter(world, houses));
            for kind in [TransferKind::CrownLoan, TransferKind::CrownGrant] {
                let (from, to) = (Account::Noble(0), Account::BankReserve(0));
                assert_eq!(transfer(world, from, to, 100, kind), 100);
            }
            assert_eq!(noble_outflow(world, houses), outflow, "given to the state");
            for kind in [
                TransferKind::SiteGoods,
                TransferKind::Fee,
                TransferKind::Construction,
                TransferKind::Seeding,
            ] {
                let (from, to) = (Account::Noble(0), Account::Households(0));
                assert_eq!(transfer(world, from, to, 100, kind), 100);
            }
            assert_eq!(noble_outflow(world, houses), outflow, "built with");
            let turn = world.get::<SimClock>().turn;
            let mut order = |poster| {
                let ordered = Record {
                    payer: Account::Noble(0),
                    payee: Account::RequestEscrow(request_id(poster, 0)),
                    amount: 100,
                    kind: TransferKind::Deposit,
                    turn,
                };
                transfer_to_buffer(world, ordered, &mut 0);
                noble_outflow(world, houses)[0] - outflow[0]
            };
            assert_eq!(order(Poster::Site(0)), 0, "ordered for a work");
            assert_eq!(order(Poster::Town(0)), 100);
            let turns: Vec<i32> = world.journal.records().iter().map(|r| r.turn).collect();
            assert!(turns.first() < turns.last(), "earlier weeks stand before");
        }
    }
}
