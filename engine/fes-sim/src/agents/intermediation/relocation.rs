//! Relocation planning, physical dispatch and the opening settlement boundary.

mod assets;
mod cash;
mod forecast;
mod ready;
mod saved;
mod schedule;

pub(crate) use saved::Relocations;

use super::carriage::{hire_row_upkeep, utilisation::group_headquarters};
use super::expected_profit::ExpectedProfit;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::order_system::reserved_balances;
use crate::agents::{AgentTable, BillRoom, CargoTable, ContractTable, GroupTable, NpcLoanTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{relocation_transfer, transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances};
use crate::{SimContext, WorldState};
use assets::StockQuote;
use cash::relocations_mut;
use forecast::MoveForecast;
use ready::row_ready_for_relocation;
use saved::{ManifestItem, Move};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
pub(crate) mod tests;

fn relocations(world: &WorldState) -> &Relocations {
    &world.get::<ContractTable>().relocations
}

pub(crate) fn row_is_committed(world: &WorldState, row: i32) -> bool {
    let Some(contracts) = world.try_get::<ContractTable>() else {
        return false;
    };
    let ledger = &contracts.relocations;
    if ledger.returns.contains_key(&row) {
        return true;
    }
    world
        .try_get::<AgentTable>()
        .and_then(|agents| agents.group.get(row as usize))
        .and_then(|group| ledger.moves.get(group))
        .is_some_and(|movement| {
            (!movement.returning && movement.moving_home.contains(&row))
                || movement.parked.contains(&row)
                || movement.trips.iter().any(|trip| trip.row == row)
        })
}

pub(crate) fn group_is_relocating(world: &WorldState, group: i32) -> bool {
    world.try_get::<ContractTable>().is_some_and(|table| {
        table.relocations.moves.contains_key(&group)
            || table
                .relocations
                .returns
                .values()
                .any(|trip| trip.company == group)
    })
}

pub(crate) fn row_is_changing_currency(world: &WorldState, nodes: &NodeTable, row: i32) -> bool {
    let Some(table) = world.try_get::<ContractTable>() else {
        return false;
    };
    let Some(group) = world.get::<AgentTable>().group.get(row as usize) else {
        return false;
    };
    table.relocations.moves.get(group).is_some_and(|movement| {
        !movement.returning
            && movement.moving_home.contains(&row)
            && node_currency(nodes, movement.origin) != node_currency(nodes, movement.destination)
    })
}

/// Stage 2 of the opening handles arrivals and completed currency changes before trading.
pub(crate) fn advance_at_opening(ctx: &mut SimContext) {
    if opening_has_relocations(&ctx.world) {
        schedule::advance(ctx);
    }
}

pub(crate) fn opening_has_relocations(world: &WorldState) -> bool {
    world.try_get::<ContractTable>().is_some_and(|table| {
        !table.relocations.moves.is_empty() || !table.relocations.returns.is_empty()
    })
}

/// Make new quarterly decisions after membership changes, and dispatch each week's batches.
pub(crate) fn dispatch(ctx: &mut SimContext) {
    if ctx.world.try_get::<ContractTable>().is_none()
        || ctx.services.try_get::<RoadDistances>().is_none()
    {
        return;
    }
    let quarter = ctx.turn() % WEEKS_PER_QUARTER == 0;
    let groups = ctx.world.get::<GroupTable>();
    let mut ids: BTreeSet<_> = relocations(&ctx.world).moves.keys().copied().collect();
    let announced = !ctx
        .world
        .get::<ContractTable>()
        .company_tax
        .national_rates()
        .is_empty();
    if quarter && announced {
        ids.extend((0..groups.count()).filter_map(|id| {
            (groups.is_player[id] == 0
                && matches!(groups.kind[id], KIND_CARRIER | KIND_TRADING_COMPANY))
            .then_some(id as i32)
        }));
    }
    if ids.is_empty() {
        return;
    }
    let booked = crate::agents::contract_system::relocation_booked_rows(ctx);
    for group in ids {
        if quarter && announced && !group_is_relocating(&ctx.world, group) {
            if let Some(candidate) = choose(ctx, group, &booked) {
                begin(ctx, group, candidate);
            }
        }
        if relocations(&ctx.world).moves.contains_key(&group) {
            schedule::dispatch_group(ctx, group, &booked);
        }
    }
}

struct Candidate {
    movement: Move,
    stock: Vec<StockQuote>,
    cash: Vec<(Account, i64)>,
}

fn members(ctx: &SimContext, group: i32) -> Vec<i32> {
    let agents = ctx.world.get::<AgentTable>();
    (0..agents.count())
        .filter_map(|row| {
            (agents.group[row] == group
                && agents.owner[row] == OWNER_NPC
                && agents.mode[row] == MODE_AUTOMATED)
                .then_some(row as i32)
        })
        .collect()
}

fn choose(ctx: &SimContext, group: i32, booked: &BTreeSet<i32>) -> Option<Candidate> {
    let groups = ctx.world.get::<GroupTable>();
    let config = &ctx.services.database.config;
    let members = members(ctx, group);
    let cap = config.relocation_weekly_cap(members.len());
    let cost = config.relocation_fixed_cost;
    if cap == 0 || groups.blocks_new_business(group) || groups.cash[group as usize] < cost {
        return None;
    }
    let origin = group_headquarters(ctx, group)?;
    let source_rows: Vec<_> = members
        .iter()
        .copied()
        .filter(|&row| {
            ctx.world.get::<AgentTable>().node[row as usize] == origin
                && row_ready_for_relocation(ctx, row)
                && !booked.contains(&row)
        })
        .collect();
    if source_rows.is_empty() {
        return None;
    }
    let mut best = None;
    let mut best_gain = ExpectedProfit::ZERO;
    for destination in forecast::destinations(ctx, group, &members) {
        if !forecast::has_tax_saving(ctx, group, destination) {
            continue;
        }
        let Some(candidate) = quote(ctx, group, origin, destination, cap, &source_rows) else {
            continue;
        };
        let gain = initial_gain(ctx, group, &members, &candidate, &source_rows);
        if gain > best_gain {
            best_gain = gain;
            best = Some(candidate);
        }
    }
    best
}

fn quote(
    ctx: &SimContext,
    group: i32,
    origin: i32,
    destination: i32,
    cap: i64,
    source_rows: &[i32],
) -> Option<Candidate> {
    let config = &ctx.services.database.config;
    let roads = ctx.services.get::<RoadDistances>();
    let outward_weeks = roads.turns(origin, destination)?;
    let return_weeks = roads.turns(destination, origin)?;
    let pair = currencies(ctx, origin, destination);
    let stock = assets::quote(ctx, group, origin, destination)?;
    let available: Vec<_> = source_rows
        .iter()
        .copied()
        .filter(|&row| assets::removable_from_vehicle(ctx, &stock, row))
        .collect();
    if available.is_empty() || stock.iter().any(|quote| quote.value() / quote.units > cap) {
        return None;
    }

    let agents = ctx.world.get::<AgentTable>();
    let eligible: Vec<_> = available
        .iter()
        .copied()
        .filter(|&row| {
            agents.home[row as usize] == origin
                && (pair.0 == pair.1 || can_change_currency(ctx, row))
        })
        .collect();
    let base_weeks = config.relocation_minimum_weeks.max(outward_weeks);
    let group_cash =
        ctx.world.get::<GroupTable>().cash[group as usize] - config.relocation_fixed_cost;
    let stock_value: i128 = stock.iter().map(|quote| i128::from(quote.value())).sum();
    let limit = stock_value
        + i128::from(group_cash)
        + eligible
            .iter()
            .map(|&row| i128::from(own_coins(&ctx.world, row as usize).max(0)))
            .sum::<i128>();
    let weeks = base_weeks.max(estimate_weeks(
        limit,
        cap,
        outward_weeks,
        return_weeks,
        available.len(),
    ));
    let moving_home = forecast::moving_rows(ctx, group, destination, &eligible, weeks);
    let mut cash = cash::move_accounts(&ctx.world, group, &moving_home);
    if let Some((_, value)) = cash
        .iter_mut()
        .find(|(owner, _)| *owner == Account::Group(group))
    {
        *value = group_cash;
    }
    cash.retain(|&(_, coins)| coins > 0);
    let principal = cash
        .iter()
        .try_fold(0i64, |total, &(_, coins)| total.checked_add(coins))?;
    if !cash::reserve_target_allows(ctx, pair, principal) {
        return None;
    }
    Some(Candidate {
        movement: Move {
            origin,
            destination,
            decided: ctx.turn(),
            ready_turn: ctx.turn().saturating_add(config.relocation_minimum_weeks),
            cap,
            fixed_cost: config.relocation_fixed_cost,
            outward_weeks,
            return_weeks,
            wallet: -1,
            returning: false,
            moving_home,
            parked: Vec::new(),
            trips: Vec::new(),
            manifest: Vec::new(),
            last_dispatch: None,
        },
        stock,
        cash,
    })
}

fn can_change_currency(ctx: &SimContext, row: i32) -> bool {
    let owner = Account::Merchant(row);
    let world = &ctx.world;
    let loan = world
        .try_get::<NpcLoanTable>()
        .and_then(|loans| {
            loans
                .find(merchant_borrower(row))
                .map(|id| loans.balance[id])
        })
        .unwrap_or(0);
    loan <= 0
        && !world.try_get::<BillRoom>().is_some_and(|room| {
            room.secured
                .iter()
                .any(|bill| bill.borrower == owner && bill.balance > 0)
        })
        && !reserved_balances(world).any(|(account, balance)| account == owner && balance > 0)
        && !world
            .get::<MarketStore>()
            .titled_lots()
            .any(|(_, lot)| lot.owner == owner)
}

fn initial_gain(
    ctx: &SimContext,
    group: i32,
    members: &[i32],
    candidate: &Candidate,
    source_rows: &[i32],
) -> ExpectedProfit {
    let movement = &candidate.movement;
    let principal: i64 = candidate.cash.iter().map(|&(_, amount)| amount).sum();
    let value = i128::from(principal)
        + candidate
            .stock
            .iter()
            .map(|stock| i128::from(stock.value()))
            .sum::<i128>();
    let weeks = estimate_weeks(
        value,
        movement.cap,
        movement.outward_weeks,
        movement.return_weeks,
        source_rows.len(),
    );
    let mut committed = movement.moving_home.clone();
    let trips = batches(value, movement.cap).max(i64::from(!candidate.stock.is_empty()));
    for &row in source_rows {
        if committed.len() as i64 >= trips {
            break;
        }
        if !committed.contains(&row) && assets::removable_from_vehicle(ctx, &candidate.stock, row) {
            committed.push(row);
        }
    }
    let moving_cost = projected_start_cost(ctx, movement, &committed, trips);
    forecast::net_gain(
        ctx,
        group,
        &MoveForecast {
            destination: movement.destination,
            member_rows: members,
            moving_rows: &movement.moving_home,
            committed_rows: &committed,
            interrupted_weeks: weeks.max(movement.ready_turn - movement.decided),
            returning_weeks: 0,
            returning_cost: 0,
            moving_cost,
            conversion_fee: fee_in_source(ctx, movement, principal),
            locked_group_cash: 0,
            locked_cash: &BTreeMap::new(),
            underway: false,
        },
    )
}

fn batches(value: i128, cap: i64) -> i64 {
    i64::try_from((value + i128::from(cap) - 1) / i128::from(cap)).unwrap_or(i64::MAX)
}

fn estimate_weeks(value: i128, cap: i64, outward: i32, returning: i32, vehicles: usize) -> i32 {
    let batches = i128::from(batches(value, cap).max(1));
    let rounds = (batches - 1) / vehicles.max(1) as i128;
    let weeks = i128::from(outward) + batches - 1
        + rounds * i128::from((outward + returning).saturating_sub(1));
    i32::try_from(weeks).unwrap_or(i32::MAX)
}

fn projected_start_cost(ctx: &SimContext, movement: &Move, committed: &[i32], trips: i64) -> i64 {
    let extra = (trips - committed.len() as i64).max(0);
    let round_trip = movement.outward_weeks + movement.return_weeks;
    let reloading = committed.first().map_or(0, |&row| {
        predicted_upkeep(ctx, row, round_trip).saturating_mul(extra)
    });
    committed.iter().fold(
        movement.fixed_cost.saturating_add(reloading),
        |sum, &row| {
            let weeks = if movement.moving_home.contains(&row) {
                movement.outward_weeks
            } else {
                round_trip
            };
            sum.saturating_add(predicted_upkeep(ctx, row, weeks))
        },
    )
}

fn predicted_upkeep(ctx: &SimContext, row: i32, weeks: i32) -> i64 {
    hire_row_upkeep(ctx, row as usize).saturating_mul(i64::from(weeks))
}

fn begin(ctx: &mut SimContext, group: i32, candidate: Candidate) {
    let Candidate {
        mut movement,
        stock,
        cash,
    } = candidate;
    let payer = Account::Group(group);
    // The one-time moving service is bought at the departure node before earmarking the remainder.
    assert_eq!(
        transfer(
            &mut ctx.world,
            payer,
            Account::Households(movement.origin),
            movement.fixed_cost,
            TransferKind::Fee
        ),
        movement.fixed_cost
    );
    let mut ledger = std::mem::take(relocations_mut(&mut ctx.world));
    movement.wallet = ledger.wallet(group, movement.origin);
    movement.manifest = assets::lock(ctx, stock, &mut ledger);
    *relocations_mut(&mut ctx.world) = ledger;
    for (owner, amount) in cash {
        let held = Account::RelocationCash(movement.wallet);
        assert_eq!(
            relocation_transfer(&mut ctx.world, owner, held, amount, TransferKind::Transfer),
            amount
        );
        movement.manifest.push(ManifestItem {
            cash_owner: Some(owner),
            stock: None,
            unit_value: 1,
            total: amount,
            waiting: amount,
            arrived: 0,
            returned: 0,
        });
    }
    relocations_mut(&mut ctx.world)
        .moves
        .insert(group, movement);
}

fn should_cancel(ctx: &SimContext, group: i32, movement: &Move) -> bool {
    let group_cash = ctx.world.get::<GroupTable>().cash[group as usize].max(0);
    let moving = movement.cash_remaining() + i128::from(group_cash);
    let Ok(principal) = i64::try_from(moving) else {
        return true;
    };
    if !cash::reserve_target_allows(
        ctx,
        currencies(ctx, movement.origin, movement.destination),
        principal,
    ) {
        return true;
    }
    let members = members(ctx, group);
    let committed: Vec<_> = movement.rows().collect();
    let locked_cash: BTreeMap<_, _> = movement
        .manifest
        .iter()
        .filter_map(|item| match item.cash_owner {
            Some(Account::Merchant(row)) => Some((row, item.total)),
            _ => None,
        })
        .collect();
    let locked_group_cash = movement
        .manifest
        .iter()
        .find_map(|item| (item.cash_owner == Some(Account::Group(group))).then_some(item.total))
        .unwrap_or(0);
    let last_trip = movement
        .trips
        .iter()
        .map(|trip| trip.arrival - ctx.turn())
        .max()
        .unwrap_or(0)
        .max(0);
    let source_value: i128 = movement
        .manifest
        .iter()
        .map(|item| i128::from(item.waiting) * i128::from(item.unit_value))
        .sum();
    let pending = if movement.manifest.iter().any(|item| item.waiting > 0) {
        estimate_weeks(
            source_value,
            movement.cap,
            movement.outward_weeks,
            movement.return_weeks,
            members.len(),
        )
    } else {
        0
    };
    let interrupted_weeks = last_trip.max(pending).max(movement.ready_turn - ctx.turn());
    let returning_weeks =
        last_trip + movement.return_weeks + (movement.parked.len() as i32).saturating_sub(1).max(0);
    let (moving_cost, returning_cost) =
        projected_remaining_cost(ctx, movement, &members, source_value);
    forecast::net_gain(
        ctx,
        group,
        &MoveForecast {
            destination: movement.destination,
            member_rows: &members,
            moving_rows: &movement.moving_home,
            committed_rows: &committed,
            interrupted_weeks,
            returning_weeks,
            returning_cost,
            moving_cost,
            conversion_fee: fee_in_source(ctx, movement, principal),
            locked_group_cash,
            locked_cash: &locked_cash,
            underway: true,
        },
    ) < ExpectedProfit::ZERO
}

fn projected_remaining_cost(
    ctx: &SimContext,
    movement: &Move,
    members: &[i32],
    source_value: i128,
) -> (i64, i64) {
    let returning = movement.parked.iter().copied().chain(
        movement
            .trips
            .iter()
            .filter(|trip| !trip.returning)
            .map(|trip| trip.row),
    );
    let (mut moving_cost, mut returning_cost) = (0i64, 0i64);
    for row in returning {
        let amount = predicted_upkeep(ctx, row, movement.return_weeks);
        returning_cost = returning_cost.saturating_add(amount);
        if !movement.moving_home.contains(&row) {
            moving_cost = moving_cost.saturating_add(amount);
        }
    }
    let left = batches(source_value, movement.cap).max(i64::from(
        movement.manifest.iter().any(|item| item.waiting > 0),
    ));
    if let Some(&row) = members.first() {
        let extra = predicted_upkeep(ctx, row, movement.outward_weeks).saturating_mul(left);
        moving_cost = moving_cost.saturating_add(extra);
    }
    (moving_cost, returning_cost)
}

fn currencies(ctx: &SimContext, origin: i32, destination: i32) -> (i32, i32) {
    let nodes = ctx.services.get::<NodeTable>();
    (
        node_currency(nodes, origin),
        node_currency(nodes, destination),
    )
}

fn fee_in_source(ctx: &SimContext, movement: &Move, principal: i64) -> i64 {
    let (from, to) = currencies(ctx, movement.origin, movement.destination);
    if from == to {
        return 0;
    }
    let currency = ctx.world.get::<CurrencyState>();
    let to = to as usize;
    let from = from as usize;
    let gross = currency.convert(principal, from, to);
    currency.convert(
        ctx.services.database.config.exchange_fee.mul_int(gross),
        to,
        from,
    )
}

fn vehicle_empty(ctx: &SimContext, row: i32) -> bool {
    ctx.world
        .get::<CargoTable>()
        .collect(merchant_holder(row))
        .is_empty()
}
