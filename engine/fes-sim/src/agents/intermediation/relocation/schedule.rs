use super::cash::{self, relocations_mut};
use super::ready::row_ready_for_relocation;
use super::saved::{CourierReturn, ManifestItem, Move, Portion, Trip};
use super::{assets, relocations};
use crate::agents::intermediation::carriage::{hire_row_upkeep, CarriageMode};
use crate::agents::intermediation::hiring::{pay_from_unit_with, Conversion};
use crate::agents::intermediation::partnership::call::Funding;
use crate::agents::intermediation::partnership::purse::tagged_debt_paid;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::{AgentTable, ContractTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn advance(ctx: &mut SimContext) {
    let now = ctx.turn();
    let returning: Vec<_> = relocations(&ctx.world).returns.values().cloned().collect();
    for mut courier in returning {
        let row = courier.trip.row;
        if courier.trip.arrival <= now {
            ctx.world.get_mut::<AgentTable>().node[row as usize] = courier.origin;
            relocations_mut(&mut ctx.world).returns.remove(&row);
        } else {
            charge_travel_week(ctx, courier.company, &mut courier.trip);
            relocations_mut(&mut ctx.world).returns.insert(row, courier);
        }
    }
    // Currency budgets are lent and returned in this same stable company order.
    let groups: Vec<_> = relocations(&ctx.world).moves.keys().copied().collect();
    for group in groups {
        let mut movement = relocations(&ctx.world).moves[&group].clone();
        advance_trips(ctx, group, &mut movement);
        if now % crate::clock::WEEKS_PER_QUARTER == 0
            && !movement.returning
            && super::should_cancel(ctx, group, &movement)
        {
            movement.returning = true;
            relocations_mut(&mut ctx.world)
                .moves
                .insert(group, movement.clone());
        }
        let ready = ready_to_complete(ctx, group, &movement);
        if ready && changes_currency(ctx, &movement) {
            cash::pack_late_coins(&mut ctx.world, &mut movement);
        }
        if ready && cash::complete(ctx, group, &movement) {
            let delivered = manifest_portions(&movement, |item| item.arrived);
            assert!(assets::release(ctx, group, &movement, false, &delivered));
            finish(ctx, group, movement);
        } else if cancelled_and_returned(&movement) {
            relocations_mut(&mut ctx.world).moves.remove(&group);
        } else {
            relocations_mut(&mut ctx.world)
                .moves
                .insert(group, movement);
        }
    }
}

fn advance_trips(ctx: &mut SimContext, group: i32, movement: &mut Move) {
    for mut trip in std::mem::take(&mut movement.trips) {
        if trip.arrival > ctx.turn() {
            charge_travel_week(ctx, group, &mut trip);
            movement.trips.push(trip);
            continue;
        }
        if trip.returning {
            ctx.world.get_mut::<AgentTable>().node[trip.row as usize] = movement.origin;
            if movement.returning {
                receive_return(ctx, group, movement, trip.portions);
            }
        } else {
            ctx.world.get_mut::<AgentTable>().node[trip.row as usize] = movement.destination;
            movement.parked.push(trip.row);
            for portion in trip.portions {
                movement.manifest[portion.item as usize].arrived += portion.units;
            }
        }
    }
    movement.parked.sort_unstable();
}

fn receive_return(ctx: &mut SimContext, group: i32, movement: &mut Move, portions: Vec<Portion>) {
    if release_original(ctx, group, movement, &portions, false) {
        return;
    }
    let (coins, mut stock): (Vec<_>, Vec<_>) = portions
        .into_iter()
        .partition(|part| movement.manifest[part.item as usize].cash_owner.is_some());
    if !release_original(ctx, group, movement, &coins, false) {
        stock.extend(coins);
    }
    // The remaining goods are back at the source. Retry intake without reserving their vehicle.
    for part in stock {
        movement.manifest[part.item as usize].waiting += part.units;
    }
}

fn changes_currency(ctx: &SimContext, movement: &Move) -> bool {
    let (from, to) = super::currencies(ctx, movement.origin, movement.destination);
    from != to
}

fn ready_to_complete(ctx: &SimContext, group: i32, movement: &Move) -> bool {
    let (from, to) = super::currencies(ctx, movement.origin, movement.destination);
    !movement.returning
        && ctx.turn() >= movement.ready_turn
        && movement
            .manifest
            .iter()
            .all(|item| item.arrived == item.total)
        && movement
            .moving_home
            .iter()
            .all(|row| movement.parked.contains(row))
        && (from == to
            || movement
                .moving_home
                .iter()
                .all(|&row| super::can_change_currency(ctx, row)))
        && assets::can_release(
            ctx,
            group,
            movement,
            false,
            &manifest_portions(movement, |item| item.arrived),
        )
}

fn cancelled_and_returned(movement: &Move) -> bool {
    movement.returning
        && movement.trips.is_empty()
        && movement.parked.is_empty()
        && movement
            .manifest
            .iter()
            .all(|item| item.returned == item.total)
}

fn finish(ctx: &mut SimContext, group: i32, mut movement: Move) {
    for &row in &movement.parked {
        if !movement.moving_home.contains(&row) {
            movement
                .trips
                .push(trip(ctx, group, &movement, row, true, Vec::new()));
        }
    }
    let ledger = relocations_mut(&mut ctx.world);
    for trip in movement.trips {
        debug_assert!(trip.returning && trip.portions.is_empty());
        ledger.returns.insert(
            trip.row,
            CourierReturn {
                company: group,
                origin: movement.origin,
                trip,
            },
        );
    }
    ledger.moves.remove(&group);
}

pub(super) fn dispatch_group(ctx: &mut SimContext, group: i32, booked: &BTreeSet<i32>) {
    let mut movement = relocations(&ctx.world).moves[&group].clone();
    if movement.last_dispatch == Some(ctx.turn()) {
        return;
    }
    if movement.returning {
        let waiting = manifest_portions(&movement, |item| item.waiting);
        release_original(ctx, group, &mut movement, &waiting, true);
    }
    let next = if movement.returning {
        next_return(ctx, &movement, group, booked)
    } else {
        next_outward(ctx, &movement, group, booked)
    };
    if let Some((row, returning)) = next {
        let pieces = if returning && !movement.returning || !returning && movement.returning {
            Vec::new()
        } else {
            portions_for(ctx, &movement, row, returning)
        };
        if returning {
            movement.parked.retain(|&parked| parked != row);
        }
        for part in &pieces {
            let item = &mut movement.manifest[part.item as usize];
            if returning {
                item.arrived -= part.units;
            } else {
                item.waiting -= part.units;
            }
        }
        let planned = trip(ctx, group, &movement, row, returning, pieces);
        movement.trips.push(planned);
        movement.last_dispatch = Some(ctx.turn());
    }
    if cancelled_and_returned(&movement) {
        relocations_mut(&mut ctx.world).moves.remove(&group);
    } else {
        relocations_mut(&mut ctx.world)
            .moves
            .insert(group, movement);
    }
}

fn next_outward(
    ctx: &SimContext,
    movement: &Move,
    group: i32,
    booked: &BTreeSet<i32>,
) -> Option<(i32, bool)> {
    let waiting = movement.manifest.iter().any(|item| item.waiting > 0);
    let ready = source_rows(ctx, movement, group, booked);
    if waiting {
        if let Some(row) = ready
            .into_iter()
            .find(|&row| !portions_for(ctx, movement, row, false).is_empty())
        {
            return Some((row, false));
        }
        // A vehicle can shuttle additional loads if the manifest exceeds one trip per fleet row.
        return movement.parked.first().map(|&row| (row, true));
    }
    ready
        .into_iter()
        .find(|row| movement.moving_home.contains(row))
        .map(|row| (row, false))
}

fn next_return(
    ctx: &SimContext,
    movement: &Move,
    group: i32,
    booked: &BTreeSet<i32>,
) -> Option<(i32, bool)> {
    if let Some(&row) = movement.parked.first() {
        return Some((row, true));
    }
    if movement.trips.is_empty() && movement.manifest.iter().any(|item| item.arrived > 0) {
        // Extra empty approach if differing vehicle capacities leave stock after the last return.
        return source_rows(ctx, movement, group, booked)
            .into_iter()
            .next()
            .map(|row| (row, false));
    }
    None
}

fn source_rows(ctx: &SimContext, movement: &Move, group: i32, booked: &BTreeSet<i32>) -> Vec<i32> {
    let agents = ctx.world.get::<AgentTable>();
    let mut rows: Vec<_> = (0..agents.count() as i32)
        .filter(|&row| {
            agents.group[row as usize] == group
                && agents.node[row as usize] == movement.origin
                && !movement.trips.iter().any(|trip| trip.row == row)
                && !movement.parked.contains(&row)
                && !booked.contains(&row)
                && row_ready_for_relocation(ctx, row)
                && super::vehicle_empty(ctx, row)
        })
        .collect();
    rows.sort_by_key(|row| (!movement.moving_home.contains(row), *row));
    rows
}

fn manifest_portions(movement: &Move, quantity: impl Fn(&ManifestItem) -> i64) -> Vec<Portion> {
    movement
        .manifest
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let units = quantity(item);
            (units > 0).then_some(Portion {
                item: index as i32,
                units,
            })
        })
        .collect()
}

fn portions_for(ctx: &SimContext, movement: &Move, row: i32, returning: bool) -> Vec<Portion> {
    let mut left = movement.cap;
    let mut load = (0i64, 0i64);
    let markets = ctx.world.get::<crate::economy::MarketStore>();
    let capacity = assets::vehicle_capacity(ctx, row);
    let mut parts = Vec::new();
    for mut part in manifest_portions(movement, |item| {
        if returning {
            item.arrived
        } else {
            item.waiting
        }
    }) {
        let entry = &movement.manifest[part.item as usize];
        if entry.unit_value > 0 {
            part.units = part.units.min(left / entry.unit_value);
        }
        if let Some(stock) = &entry.stock {
            let weight = markets.good_weight[stock.good as usize];
            let size = markets.good_size[stock.good as usize];
            part.units = part
                .units
                .min(i64::from(capacity.max_additional(load, weight, size)));
            load.0 += part.units * i64::from(weight);
            load.1 += part.units * i64::from(size);
        }
        left -= part.units * entry.unit_value;
        if part.units > 0 {
            parts.push(part);
        }
    }
    parts
}

fn release_original(
    ctx: &mut SimContext,
    group: i32,
    movement: &mut Move,
    pieces: &[Portion],
    at_source: bool,
) -> bool {
    let mut cash_by_owner = BTreeMap::<Account, i64>::new();
    for portion in pieces {
        if let Some(owner) = movement.manifest[portion.item as usize].cash_owner {
            *cash_by_owner.entry(owner).or_default() += portion.units;
        }
    }
    if cash_by_owner.iter().any(|(&owner, &coins)| {
        owner
            .spendable(&ctx.world)
            .is_none_or(|cash| cash.checked_add(coins).is_none())
    }) || !assets::release(ctx, group, movement, true, pieces)
    {
        return false;
    }
    for (owner, coins) in cash_by_owner {
        assert!(cash::return_cash(&mut ctx.world, movement, owner, coins));
    }
    for portion in pieces {
        let item = &mut movement.manifest[portion.item as usize];
        item.returned += portion.units;
        if at_source {
            item.waiting -= portion.units;
        }
    }
    true
}

fn trip(
    ctx: &mut SimContext,
    group: i32,
    movement: &Move,
    row: i32,
    returning: bool,
    portions: Vec<Portion>,
) -> Trip {
    let weeks = if returning {
        movement.return_weeks
    } else {
        movement.outward_weeks
    };
    let now = ctx.turn();
    let upkeep = hire_row_upkeep(ctx, row as usize);
    let home = ctx.world.get::<AgentTable>().home[row as usize];
    let aggregate = CarriageMode::for_row(ctx, row).is_some_and(CarriageMode::aggregate);
    let amount = if aggregate {
        upkeep.saturating_mul(i64::from(weeks))
    } else {
        upkeep
    };
    bill_upkeep(ctx, group, row, home, amount);
    Trip {
        row,
        arrival: now + weeks,
        upkeep: if aggregate { 0 } else { upkeep },
        paid_through: now,
        upkeep_node: home,
        returning,
        portions,
    }
}

fn charge_travel_week(ctx: &mut SimContext, group: i32, trip: &mut Trip) {
    let now = ctx.turn();
    if now > trip.paid_through && now < trip.arrival {
        bill_upkeep(ctx, group, trip.row, trip.upkeep_node, trip.upkeep);
        trip.paid_through = now;
    }
}

fn bill_upkeep(ctx: &mut SimContext, group: i32, row: i32, node: i32, due: i64) {
    if due == 0 {
        return;
    }
    let week = ctx.turn();
    let nodes = ctx.services.get::<NodeTable>();
    let payer = Account::Group(group);
    let payee = Account::Households(node);
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut debt = Debt {
        debtor: payer,
        creditor: payee,
        currency: node_currency(nodes, node),
        kind: DebtKind::EmployerUpkeep,
        accrual_turn: week,
        row: Some(row),
        outstanding: due,
    };
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: ctx.services.database.config.exchange_fee,
    };
    let paid = pay_from_unit_with(
        &mut ctx.world,
        nodes,
        Some(&mut conversion),
        &debt,
        TransferKind::Upkeep,
        Funding::with_taken(std::slice::from_ref(&debt)),
    );
    tagged_debt_paid(&mut ctx.world, &debt, paid);
    debt.outstanding -= paid;
    budget.put_back(&mut ctx.world);
    if debt.outstanding > 0 {
        ctx.world.journal.accrue(Accrual {
            week,
            payer,
            payee,
            amount: debt.outstanding,
            kind: TransferKind::Upkeep,
        });
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt);
    }
}
