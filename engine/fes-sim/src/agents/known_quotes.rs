//! The last prices the player saw in each market (V44 Plan B, Task 2).
use super::player::PlayerState;
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

/// What the player saw at one market.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub turn: i32,
    /// (good, price) of every good the market trades, by good.
    pub prices: Vec<(i32, i32)>,
}

/// Section `agents.known_quotes`, version 1: the latest observation per market node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownQuotes(pub BTreeMap<i32, Observation>);

fn read_count(r: &mut DotNetReader) -> Result<i32, IoError> {
    let count = r.read_i32()?;
    if count < 0 {
        return Err(IoError::InvalidLength);
    }
    Ok(count)
}

impl Component for KnownQuotes {
    fn key(&self) -> &'static str {
        "agents.known_quotes"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.0.len() as i32);
        for (&node, seen) in &self.0 {
            let _ = w.write_i32(node);
            let _ = w.write_i32(seen.turn);
            let _ = w.write_i32(seen.prices.len() as i32);
            for &(good, price) in &seen.prices {
                let _ = w.write_i32(good);
                let _ = w.write_i32(price);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        self.0.clear();
        for _ in 0..read_count(r)? {
            let node = r.read_i32()?;
            if self
                .0
                .last_key_value()
                .is_some_and(|(&last, _)| node <= last)
            {
                return Err(IoError::InvalidLength);
            }
            let turn = r.read_i32()?;
            let mut prices = Vec::new();
            for _ in 0..read_count(r)? {
                prices.push((r.read_i32()?, r.read_i32()?));
            }
            self.0.insert(node, Observation { turn, prices });
        }
        Ok(())
    }
}

/// (good, price) of every good the market trades, by good.
fn market_prices(markets: &MarketStore, node: usize) -> Vec<(i32, i32)> {
    let start = markets.market_cell_start[node] as usize;
    let cells = start..start + markets.market_cell_count[node] as usize;
    let mut prices: Vec<_> = cells
        .map(|cell| (markets.cell_good[cell], markets.price[cell]))
        .collect();
    prices.sort_unstable();
    prices
}

/// What the player sees at the market where they stand; `None` on the road, before they arrive
/// in the game and where there is no market.
pub(crate) fn observe_here(ctx: &SimContext) -> Option<(i32, Observation)> {
    let player = ctx.world.try_get::<PlayerState>()?;
    let markets = ctx.world.try_get::<MarketStore>()?;
    if player.is_travelling() || !ctx.player_started() {
        return None;
    }
    let prices = market_prices(markets, player.node as usize);
    let turn = ctx.turn();
    (!prices.is_empty()).then_some((player.node, Observation { turn, prices }))
}

/// Remembers the market at the week's opening or after an immediate walk ends there.
pub(crate) fn record(ctx: &mut SimContext) {
    let Some((node, seen)) = observe_here(ctx) else {
        return;
    };
    if let Some(quotes) = ctx.world.try_get_mut::<KnownQuotes>() {
        quotes.0.insert(node, seen);
    }
}

/// Refuses saved quotes the player cannot have seen in this world.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(quotes) = ctx.world.try_get::<KnownQuotes>() else {
        return Ok(());
    };
    let markets = ctx.world.get::<MarketStore>();
    let nodes = markets.market_cell_count.len() as i32;
    let sound = quotes.0.iter().all(|(&node, seen)| {
        (0..nodes).contains(&node)
            && (0..=ctx.turn()).contains(&seen.turn)
            && !seen.prices.is_empty()
            && seen.prices.iter().all(|&(_, price)| price >= 0)
            && seen
                .prices
                .iter()
                .map(|p| p.0)
                .eq(market_prices(markets, node as usize).iter().map(|p| p.0))
    });
    if sound {
        return Ok(());
    }
    Err(SimError::Invalid("Invalid known quotes.".into()))
}
