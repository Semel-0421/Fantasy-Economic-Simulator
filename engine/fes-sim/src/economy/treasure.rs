//! W2–W7. Valuables stay with the buyer until offered for sale.
use super::markets::{consign_sovereign, is_sovereign, MarketStore};
use super::metal_purchases::metal_goods;
use super::metals_math::content_mils;
use super::treasure_demand::{crown_purchases, noble_purchases};
use super::{read_i64s, write_i64s, HouseholdCash};
use crate::agents::NobleState;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::Account;
use crate::world::{Component, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, WorldLevel};
use fes_data::{database::GameDatabase, defs::GoodTags};

#[derive(Clone, Copy, Debug)]
pub enum Holder {
    Households(i32),
    Noble(i32),
    Crown(i32),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Treasure {
    pub items: Vec<i32>,
    pub metal: Vec<u8>,
    pub content: Vec<i64>,
    pub melts: Vec<u8>,
    pub household: Vec<i64>,
    pub noble: Vec<i64>,
    pub crown: Vec<i64>,
    pub last_outflow: Vec<i64>,
    seats: Vec<i32>,
    order: Vec<usize>,
}
impl Treasure {
    pub(crate) fn new(db: &GameDatabase, nodes: &NodeTable, nations: usize) -> Self {
        let mut t = Self {
            seats: nodes.core.clone(),
            ..Self::default()
        };
        let raw = metal_goods(db);
        for good in db.goods.iter().filter(|g| g.tags.has(GoodTags::TREASURE)) {
            let item = good.id.0;
            let factor = db.config.grade_price_multiplier[good.grade() as usize];
            let grade = (factor.raw() * 1000 + Fx::ONE_RAW / 2) / Fx::ONE_RAW;
            let (metal, units, pieces) = if let Some(m) = raw.get(&item) {
                (m.metal, 1, 1)
            } else {
                let recipe = db
                    .recipes
                    .iter()
                    .find(|r| {
                        r.key.ends_with("_e1")
                            && r.outputs
                                .iter()
                                .any(|l| l.good.base_index() == good.id.base_index())
                    })
                    .expect("treasure recipe");
                let (m, n) = recipe
                    .inputs
                    .iter()
                    .find_map(|l| raw.get(&l.good.0).map(|m| (m.metal, l.quantity)))
                    .expect("precious input");
                let count = recipe
                    .outputs
                    .iter()
                    .filter(|l| db.good(l.good).base_key == good.base_key)
                    .map(|l| l.quantity)
                    .sum::<i32>();
                (m, i64::from(n), i64::from(count))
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
        t.last_outflow = vec![0; nodes.count()];
        t
    }
    fn row(&self, h: Holder) -> (&[i64], usize) {
        match h {
            Holder::Households(n) => (&self.household, n as usize),
            Holder::Noble(n) => (&self.noble, n as usize),
            Holder::Crown(n) => (&self.crown, n as usize),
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
        };
        v[id] += units;
        assert!(v[id] >= 0);
    }
}
pub fn metal_content(world: &WorldState, item: i32) -> Option<(usize, i64)> {
    let t = world.try_get::<Treasure>()?;
    let i = t.items.binary_search(&item).ok()?;
    Some((usize::from(t.metal[i]), t.content[i]))
}
pub fn is_piece(world: &WorldState, item: i32) -> bool {
    let t = world.get::<Treasure>();
    t.items.binary_search(&item).is_ok_and(|i| t.melts[i] != 0)
}
pub fn keep(world: &mut WorldState, h: Holder, item: i32, units: i64) {
    let t = world.get_mut::<Treasure>();
    if let Ok(i) = t.items.binary_search(&item) {
        assert!(units >= 0 && (!matches!(h, Holder::Crown(_)) || t.melts[i] != 0));
        t.change(h, i, units);
    }
}
fn location(world: &WorldState, h: Holder) -> (usize, Account) {
    let t = world.get::<Treasure>();
    match h {
        Holder::Households(n) => (
            n as usize,
            Account::Households(world.household_account_node(n)),
        ),
        Holder::Noble(n) => (t.seats[n as usize] as usize, Account::Noble(n)),
        Holder::Crown(n) => (
            t.seats[world.account_nation_node(n) as usize] as usize,
            Account::BankReserve(n),
        ),
    }
}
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
fn cells(world: &WorldState, h: Holder) -> impl Iterator<Item = (usize, usize)> + '_ {
    let market = location(world, h).0;
    let t = world.get::<Treasure>();
    let m = world.get::<MarketStore>();
    t.items.iter().enumerate().filter_map(move |(i, &item)| {
        if matches!(h, Holder::Crown(_)) && t.melts[i] == 0 {
            return None;
        }
        Some((i, m.try_find_cell(market, item)?))
    })
}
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
pub fn wealth(world: &WorldState, h: Holder) -> i64 {
    let owner = location(world, h).1;
    let stock = world.get::<Treasure>().stock(h);
    let m = world.get::<MarketStore>();
    cells(world, h)
        .map(|(i, c)| (stock[i] + i64::from(m.owned_by(c, owner))) * i64::from(m.price[c]))
        .sum()
}

impl Component for Treasure {
    fn key(&self) -> &'static str {
        "economy.treasure"
    }
    fn version(&self) -> i32 {
        1
    }
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for col in [
            &self.household,
            &self.noble,
            &self.crown,
            &self.last_outflow,
        ] {
            write_i64s(w, col);
        }
    }
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        for col in [
            &mut self.household,
            &mut self.noble,
            &mut self.crown,
            &mut self.last_outflow,
        ] {
            read_i64s(r, col)?;
            if col.iter().any(|&n| n < 0) {
                return Err(IoError::InvalidLength);
            }
        }
        if self
            .crown
            .iter()
            .enumerate()
            .any(|(i, &n)| n != 0 && self.melts[i % self.items.len()] == 0)
        {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}
pub struct TreasureSystem;
impl System for TreasureSystem {
    fn id(&self) -> &'static str {
        "economy.treasure"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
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
        let count = ctx.world.get::<Treasure>().last_outflow.len();
        for n in 0..count {
            let cash = ctx.world.get::<HouseholdCash>();
            let short = weeks * cash.desired[n] - cash.cash[n];
            let h = Holder::Households(n as i32);
            if short > 0 && ctx.world.get::<Treasure>().stock(h).iter().any(|&v| v > 0) {
                offer(ctx, h, short);
            }
            let short = noble_weeks * ctx.world.get::<Treasure>().last_outflow[n]
                - ctx.world.get::<NobleState>().cash[n];
            if short > 0 {
                offer(ctx, Holder::Noble(n as i32), short);
            }
        }
        let turn = ctx.turn();
        let mut out = vec![0; count];
        for r in ctx
            .world
            .journal
            .records()
            .iter()
            .filter(|r| r.turn == turn)
        {
            if let Account::Noble(n) = r.payer {
                out[n as usize] += r.amount;
            }
        }
        let start = ctx.world.journal.records().len();
        for (n, &amount) in out.iter().enumerate() {
            if amount > 0 {
                noble_purchases(&mut ctx.world, &ctx.services, n, amount);
            }
        }
        for nation in 0..ctx
            .services
            .get::<NodeTable>()
            .level_count(WorldLevel::Nation)
        {
            crown_purchases(&mut ctx.world, &ctx.services, nation as usize);
        }
        for r in &ctx.world.journal.records()[start..] {
            if let Account::Noble(n) = r.payer {
                out[n as usize] += r.amount;
            }
        }
        ctx.world.get_mut::<Treasure>().last_outflow = out;
        Ok(())
    }
}
