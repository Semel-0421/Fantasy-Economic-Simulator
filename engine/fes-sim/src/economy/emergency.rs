//! Emergencies (Plan 4c, spec X1 to X6, X3a, SC11): wars and disasters whose weekly bills the state
//! owes its towns, and the metal and pieces it offers ahead of each bill. Moves only coins that
//! exist.
use super::coinage::{Coinage, CoinageRules, ARGEN, SOLITH};
use super::coinage_split::metal_for;
use super::credibility::Credibility;
use super::fiscal::Fiscal;
use super::metal_purchases::{offer_bullion_lots, withdraw_bullion_lots};
use super::state_loans::fill_treasury;
use super::treasure::{offer, on_offer, take_back, Holder};
use crate::agents::credit::CreditStats;
use crate::agents::credit_system::sell_for_state;
use crate::agents::money_ledger::{
    raw_state_excess, state_target, takes_town_wages, transfer_to_nation_town_wages,
};
use crate::agents::{BankState, BondOffers};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::scenario::rules::random_events_off;
use crate::stats::{Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use std::sync::Arc;

pub const EMERGENCY_STREAM: &str = "economy.emergency";
/// The kinds of X1: 1 a war, 2 a disaster.
const KINDS: i32 = 2;

/// X5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EmergencyStarted {
    pub nation: i32,
    pub kind: u8,
    pub year: i32,
}

/// X5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EmergencyEnded {
    pub nation: i32,
    pub kind: u8,
    pub year: i32,
}

/// X2: a week's bill, `cost` permille of the wallet target a year in 52 parts.
pub fn weekly_bill(target: i64, cost: i64) -> i64 {
    (i128::from(target.max(0)) * i128::from(cost.max(0)) / 52_000) as i64
}

/// X3: the parts of a bill the wallet's excess, new bonds and the wallet under its target pay, in
/// that order, and what nobody pays. The parts sum to the bill.
pub fn split_bill(bill: i64, excess: i64, room: i64, wallet: i64) -> (i64, i64, i64, i64) {
    let from_excess = bill.min(excess.max(0));
    let bonds = (bill - from_excess).min(room.max(0));
    let rest = bill - from_excess - bonds;
    let under_target = rest.min((wallet - from_excess).max(0));
    (from_excess, bonds, under_target, rest - under_target)
}

/// X3a: (solith, argen) to offer for `worth` at par, within `caps`: the shares of `metal_for`, then
/// the metal of the lower par a unit at a time until the worth is covered.
pub fn offer_units(worth: i64, caps: (i64, i64), pars: (i64, i64)) -> (i64, i64) {
    let mut units = metal_for(worth, caps.0, caps.1, pars.0, pars.1);
    while par_worth(units, pars) < i128::from(worth) {
        let solith_left = units.0 < caps.0;
        if units.1 < caps.1 && (pars.1 <= pars.0 || !solith_left) {
            units.1 += 1;
        } else if solith_left {
            units.0 += 1;
        } else {
            break;
        }
    }
    units
}

fn par_worth(units: (i64, i64), pars: (i64, i64)) -> i128 {
    i128::from(units.0) * i128::from(pars.0) + i128::from(units.1) * i128::from(pars.1)
}

/// X3a: offers what the nation's wallet lacks for `next_bill`: bullion up to a week's cap, and
/// pieces, its own and then its crown's, only for what the capped bullion is not worth at par.
pub fn offer_metal(ctx: &mut SimContext, nation: usize, next_bill: i64) {
    let worth = next_bill.saturating_sub(signed_excess(ctx, nation)).max(0);
    if worth == 0 {
        return;
    }
    let config = &ctx.services.database.config;
    let par = CoinageRules::of(config).par;
    let (pars, share) = (
        (par[SOLITH], par[ARGEN]),
        i128::from(config.emergency.bullion_sale_permille),
    );
    let bullion = &ctx.world.get::<Coinage>().bullion;
    let cap = |metal: usize| (i128::from(bullion[metal][nation]) * share / 1000) as i64;
    let caps = (cap(SOLITH), cap(ARGEN));
    let units = offer_units(worth, caps, pars);
    offer_bullion_lots(ctx, nation, SOLITH, units.0);
    offer_bullion_lots(ctx, nation, ARGEN, units.1);
    let lacking = (i128::from(worth) - par_worth(caps, pars)).max(0) as i64;
    if lacking > 0 {
        let (state, crown) = pieces_of(nation);
        offer(ctx, state, lacking);
        let lacking = lacking - on_offer(&ctx.world, state);
        offer(ctx, crown, lacking);
    }
}

fn pieces_of(nation: usize) -> (Holder, Holder) {
    (Holder::State(nation as i32), Holder::Crown(nation as i32))
}

/// What is left of the last offer goes back to the stocks it came from.
fn withdraw_offer(ctx: &mut SimContext, nation: usize) {
    withdraw_bullion_lots(ctx, nation);
    let (state, crown) = pieces_of(nation);
    take_back(&mut ctx.world, state);
    take_back(&mut ctx.world, crown);
}

fn signed_excess(ctx: &SimContext, nation: usize) -> i64 {
    let s = &ctx.services;
    raw_state_excess(
        &ctx.world,
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        &s.database.config,
        nation as i32,
    )
}

pub(crate) fn bill_of(ctx: &SimContext, nation: usize) -> i64 {
    let s = &ctx.services;
    let config = &s.database.config;
    let target = state_target(&ctx.world, s.get(), s.get(), config, nation as i32);
    weekly_bill(target, config.emergency.cost_permille)
}

/// X1: each nation without an emergency may meet one at a new year. Its bills start next week, and
/// the metal for the first is offered at once.
pub fn draw_emergencies(ctx: &mut SimContext, year: i32) {
    if random_events_off(&ctx.services) || ctx.world.try_get::<Credibility>().is_none() {
        return;
    }
    let rules = ctx.services.database.config.emergency.clone();
    for n in 0..ctx.world.get::<Credibility>().nation_count() {
        if ctx.world.get::<Credibility>().emergency_weeks_left[n] > 0 {
            continue;
        }
        let nation = n as i32;
        let mut rng = ctx.random_for(EMERGENCY_STREAM, nation, 0);
        if !rng.chance_permille(rules.chance_permille) {
            continue;
        }
        let kind = 1 + rng.next_int(KINDS) as u8;
        let cred = ctx.world.get_mut::<Credibility>();
        cred.emergency_kind[n] = kind;
        cred.emergency_weeks_left[n] = WEEKS_PER_YEAR * rules.years;
        ctx.events.publish(EmergencyStarted { nation, kind, year });
        let bill = bill_of(ctx, n);
        offer_metal(ctx, n, bill);
    }
}

/// X3: pays the week's bill to the nation's towns: from the wallet's excess, the king's coins
/// (SC11), new bonds within the room, then the wallet under its target; the rest is dropped. A
/// nation behind on its bonds, or without a town to pay, drops the bill whole (A6).
pub fn pay_bill(ctx: &mut SimContext, nation: usize, bill: i64) {
    let (n, wallet) = (nation as i32, Account::BankReserve(nation as i32));
    let db = Arc::clone(&ctx.services.database);
    let config = &db.config;
    let takes = {
        let nodes = ctx.services.get::<NodeTable>();
        takes_town_wages(&ctx.world, nodes, config, n)
    };
    if bill <= 0 || !takes || ctx.world.get::<BankState>().held(nation) {
        ctx.world.get_mut::<Credibility>().bill_dropped[nation] += bill.max(0);
        return;
    }
    let excess = signed_excess(ctx, nation).max(0);
    let own = ctx.world.get::<BankState>().reserve[nation];
    let granted = match ctx.world.try_get::<Fiscal>() {
        Some(_) => fill_treasury(ctx, n, bill - excess),
        None => 0,
    };
    let rest = bill - granted;
    let raised = sell_bonds(ctx, n, rest - excess);
    let (from_excess, from_bonds, from_wallet, _) = split_bill(rest, excess, raised, own);
    let nodes = ctx.services.get::<NodeTable>();
    // One payout, so the towns' shares do not depend on where the coins came from.
    let whole = from_excess + granted + from_bonds + from_wallet;
    let world = &mut ctx.world;
    let paid =
        transfer_to_nation_town_wages(world, nodes, config, n, wallet, whole, TransferKind::Wage);
    let mut left = paid;
    let mut part = |planned: i64| {
        let part = planned.min(left);
        left -= part;
        part
    };
    let cred = ctx.world.get_mut::<Credibility>();
    cred.bill_excess[nation] += part(from_excess);
    cred.bill_granted[nation] += part(granted);
    cred.bill_bonds[nation] += part(from_bonds);
    cred.bill_wallet[nation] += part(from_wallet);
    cred.bill_dropped[nation] += bill - paid;
}

/// Sells up to `wanted` of the nation's bonds into its wallet, within its room. Returns the coins.
fn sell_bonds(ctx: &mut SimContext, nation: i32, wanted: i64) -> i64 {
    if wanted <= 0 {
        return 0;
    }
    let turn = ctx.turn();
    let db = Arc::clone(&ctx.services.database);
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let world = &mut ctx.world;
    let raised = sell_for_state(world, &mut offers, &db.config, turn, (nation, wanted));
    *ctx.services.get_mut::<BondOffers>() = offers;
    ctx.services.get_mut::<CreditStats>().state_raised += raised;
    raised
}

/// X2 to X5: the bill of every emergency the week began with, then the offer for the next one; the
/// last bill ends the emergency.
pub fn pay_emergency_bills(ctx: &mut SimContext) {
    let Some(cred) = ctx.world.try_get::<Credibility>() else {
        return;
    };
    // The flag outlives the last bill until the next week opens.
    let billed: Vec<usize> = (0..cred.nation_count())
        .filter(|&n| cred.in_emergency_this_week[n] != 0 && cred.emergency_weeks_left[n] > 0)
        .collect();
    let year = ctx.clock().year();
    for n in billed {
        withdraw_offer(ctx, n);
        let bill = bill_of(ctx, n);
        pay_bill(ctx, n, bill);
        let cred = ctx.world.get_mut::<Credibility>();
        cred.emergency_weeks_left[n] -= 1;
        if cred.emergency_weeks_left[n] > 0 {
            let next = bill_of(ctx, n);
            offer_metal(ctx, n, next);
            continue;
        }
        let kind = std::mem::take(&mut cred.emergency_kind[n]);
        let nation = n as i32;
        ctx.events.publish(EmergencyEnded { nation, kind, year });
    }
}

/// X3a: fixes for the week which nations are in an emergency; a draw later in it does not count.
pub(crate) fn open_week(world: &mut WorldState) {
    if let Some(cred) = world.try_get_mut::<Credibility>() {
        for (flag, &weeks) in cred
            .in_emergency_this_week
            .iter_mut()
            .zip(&cred.emergency_weeks_left)
        {
            *flag = u8::from(weeks > 0);
        }
    }
}

/// `economy.emergency`: the weekly bills and offers.
pub struct EmergencySystem;

impl System for EmergencySystem {
    fn id(&self) -> &'static str {
        "economy.emergency"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    /// Beside the coinage system and, by its id, after it; before the mint's bids.
    fn order(&self) -> i32 {
        sim_order::DEFAULT + 1
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        pay_emergency_bills(ctx);
        Ok(())
    }
}
