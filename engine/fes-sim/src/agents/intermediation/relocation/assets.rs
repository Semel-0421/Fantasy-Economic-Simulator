use super::saved::{ManifestItem, Move, Portion, Relocations, Stock, HOLDER_BASE, HOLDER_LIMIT};
use crate::agents::cargo::{merchant_holder, warehouse_holder, CargoCapacity, CargoLot};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::intermediation::carriage::capacity_with_traits;
use crate::agents::intermediation::hiring::row_ready_for_relocation;
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::{AgentTable, CargoTable, FacilityTable};
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::{SimContext, WorldState};
use std::collections::BTreeMap;

enum Source {
    Shelf(usize, LotFill),
    Cargo(i32),
}

pub(super) struct StockQuote {
    source: Source,
    owner: Account,
    pub(super) good: i32,
    pub(super) units: i64,
    pub(super) unit_value: i64,
}

pub(super) fn vehicle_capacity(ctx: &SimContext, row: i32) -> CargoCapacity {
    let traits = MerchantTraitTable::new(&ctx.services.database.config);
    capacity_with_traits(ctx, row, &traits)
}

impl StockQuote {
    pub(super) fn value(&self) -> i64 {
        self.units * self.unit_value
    }

    pub(super) fn owner(&self) -> Account {
        self.owner
    }

    pub(super) fn source_holder(&self) -> Option<i32> {
        match self.source {
            Source::Shelf(_, _) => None,
            Source::Cargo(holder) => Some(holder),
        }
    }
}

pub(super) fn quote(
    ctx: &SimContext,
    group: i32,
    origin: i32,
    destination: i32,
) -> Option<Vec<StockQuote>> {
    let world = &ctx.world;
    let markets = world.get::<MarketStore>();
    if origin as usize >= markets.market_count() || destination as usize >= markets.market_count() {
        return None;
    }
    let agents = world.get::<AgentTable>();
    let facilities = world.get::<FacilityTable>();
    let mut quotes = Vec::new();
    for (cell, lot) in markets.titled_lots() {
        if markets.market_for_cell(cell) != origin
            || !company_title(agents, facilities, lot.owner, group)
        {
            continue;
        }
        if let Some(fill) = markets.quote_named_lot(cell, lot.owner, lot.sequence, lot.units) {
            quotes.push(StockQuote {
                source: Source::Shelf(cell, fill),
                owner: fill.owner,
                good: markets.cell_good[cell],
                units: i64::from(fill.units),
                unit_value: nonnegative_price(markets.price[cell])?,
            });
        }
    }
    let mut cargo = BTreeMap::<_, i64>::new();
    for (holder, good, lot) in world.get::<CargoTable>().basis_lots() {
        if lot.contract_id().is_some() {
            continue;
        }
        let Some(account) = source_account(agents, facilities, holder, origin, group) else {
            continue;
        };
        let owner = lot.title().unwrap_or(account);
        if company_title(agents, facilities, owner, group) {
            *cargo.entry((holder, good, owner)).or_default() += i64::from(lot.units);
        }
    }
    for ((holder, good, owner), units) in cargo {
        let price = markets.try_find_cell(origin as usize, good).map_or_else(
            || markets.good_usual_price[good as usize],
            |cell| markets.price[cell],
        );
        quotes.push(StockQuote {
            source: Source::Cargo(holder),
            owner,
            good,
            units,
            unit_value: nonnegative_price(price)?,
        });
    }
    Some(quotes)
}

fn nonnegative_price(price: i32) -> Option<i64> {
    (price >= 0).then_some(i64::from(price))
}

fn company_title(
    agents: &AgentTable,
    facilities: &FacilityTable,
    owner: Account,
    group: i32,
) -> bool {
    match owner {
        Account::Group(owner) => owner == group,
        Account::Merchant(row) => {
            agents.group.get(row as usize) == Some(&group)
                && agents.owner[row as usize] == OWNER_NPC
        }
        Account::Facility(facility) => {
            facilities.group.get(facility as usize) == Some(&group)
                && facilities.owner[facility as usize] == OWNER_NPC
        }
        _ => false,
    }
}

fn source_account(
    agents: &AgentTable,
    facilities: &FacilityTable,
    holder: i32,
    node: i32,
    group: i32,
) -> Option<Account> {
    let row = holder.wrapping_sub(merchant_holder(0));
    let facility = holder.wrapping_sub(warehouse_holder(0));
    if agents.node.get(row as usize) == Some(&node)
        && agents.destination[row as usize] < 0
        && company_title(agents, facilities, Account::Merchant(row), group)
    {
        Some(Account::Merchant(row))
    } else if facilities.node.get(facility as usize) == Some(&node)
        && company_warehouse(facilities, facility as usize, group)
    {
        Some(Account::Facility(facility))
    } else {
        None
    }
}

fn company_warehouse(facilities: &FacilityTable, facility: usize, group: i32) -> bool {
    facilities.owner[facility] == OWNER_NPC
        && facilities.group[facility] == group
        && facilities.warehouse_claim_until[facility] < 0
}

/// Check that removing the quoted HQ lots would leave this vehicle empty.
pub(super) fn removable_from_vehicle(ctx: &SimContext, quotes: &[StockQuote], row: i32) -> bool {
    let holder = merchant_holder(row);
    let cargo = ctx.world.get::<CargoTable>().probed(ctx.world.probe());
    let cargo = cargo.collect(holder);
    let total: i64 = cargo.iter().map(|&(_, units)| i64::from(units)).sum();
    total
        == quotes
            .iter()
            .filter(|quote| quote.source_holder() == Some(holder))
            .map(|quote| quote.units)
            .sum::<i64>()
}

/// The quote is applied at the same boundary, before any new trade or dispatch.
pub(super) fn lock(
    ctx: &mut SimContext,
    quotes: Vec<StockQuote>,
    relocations: &mut Relocations,
) -> Vec<ManifestItem> {
    CargoTable::drop_exit_stock(ctx);
    quotes
        .into_iter()
        .map(|quote| {
            let owner = quote.owner();
            let currency = lot_owner_currency(&ctx.world, ctx.services.get::<NodeTable>(), owner);
            let source_holder = quote.source_holder();
            let (source_cell, lots) = match quote.source {
                Source::Shelf(cell, fill) => {
                    assert!(ctx
                        .world
                        .get_mut::<MarketStore>()
                        .withdraw_named_lot(cell, fill));
                    (
                        Some(cell as i32),
                        vec![CargoLot::in_currency(
                            fill.units,
                            fill.basis,
                            fill.basis_currency,
                        )],
                    )
                }
                Source::Cargo(holder) => {
                    let lots = ctx.world.get_mut::<CargoTable>().take_available_title(
                        holder,
                        quote.good,
                        owner,
                        quote.units as i32,
                    );
                    (None, lots)
                }
            };
            let locked_holder = relocations.stock_holder();
            let cargo = ctx.world.get_mut::<CargoTable>();
            for mut lot in lots {
                if lot.basis.is_some() {
                    lot.basis_currency = lot.basis_currency.or(currency);
                }
                cargo.add_lot(locked_holder, quote.good, lot.with_delivery_title(owner));
            }
            ManifestItem {
                cash_owner: None,
                stock: Some(Stock {
                    owner,
                    good: quote.good,
                    source_cell,
                    source_holder,
                    locked_holder,
                }),
                unit_value: quote.unit_value,
                total: quote.units,
                waiting: quote.units,
                arrived: 0,
                returned: 0,
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Shelf(usize),
    Storage(i32),
}

struct Storage {
    capacity: CargoCapacity,
    load: (i64, i64),
    goods: BTreeMap<i32, i32>,
}

impl Storage {
    fn at(cargo: &CargoTable, markets: &MarketStore, holder: i32, capacity: CargoCapacity) -> Self {
        let goods: BTreeMap<_, _> = cargo.collect(holder).into_iter().collect();
        let load = goods
            .iter()
            .fold((0i64, 0i64), |(weight, size), (&good, &units)| {
                let at = good as usize;
                (
                    weight.saturating_add(i64::from(units) * i64::from(markets.good_weight[at])),
                    size.saturating_add(i64::from(units) * i64::from(markets.good_size[at])),
                )
            });
        Self {
            capacity,
            load,
            goods,
        }
    }

    fn reserve(&mut self, markets: &MarketStore, good: i32, units: i32) -> i32 {
        let weight = markets.good_weight[good as usize];
        let size = markets.good_size[good as usize];
        let stored = self.goods.entry(good).or_default();
        let fit = units
            .min(i32::MAX - *stored)
            .min(self.capacity.max_additional(self.load, weight, size));
        *stored += fit;
        self.load.0 += i64::from(fit) * i64::from(weight);
        self.load.1 += i64::from(fit) * i64::from(size);
        fit
    }
}

fn receiving_storage(
    ctx: &SimContext,
    group: i32,
    movement: &Move,
    returning: bool,
    node: i32,
) -> BTreeMap<i32, Storage> {
    let world = &ctx.world;
    let cargo = world.get::<CargoTable>();
    let markets = world.get::<MarketStore>();
    let facilities = world.get::<FacilityTable>();
    let agents = world.get::<AgentTable>();
    let config = &ctx.services.database.config;
    let warehouse_capacity = CargoCapacity {
        max_weight: config.warehouse_max_weight,
        max_size: config.warehouse_max_size,
    };
    let mut storage = BTreeMap::new();
    for (facility, &site) in facilities.node.iter().enumerate() {
        if site == node
            && facilities.level[facility] > 0
            && company_warehouse(facilities, facility, group)
        {
            let holder = warehouse_holder(facility as i32);
            storage.insert(
                holder,
                Storage::at(
                    cargo.probed(ctx.world.probe()),
                    markets,
                    holder,
                    warehouse_capacity,
                ),
            );
        }
    }
    let traits = MerchantTraitTable::new(config);
    for (row, &owner) in agents.group.iter().enumerate() {
        let id = row as i32;
        if owner != group || agents.owner[row] != OWNER_NPC {
            continue;
        }
        let moving_here = !returning && movement.moving_home.contains(&id);
        if moving_here || agents.node[row] == node && row_ready_for_relocation(ctx, id) {
            let holder = merchant_holder(id);
            let capacity = capacity_with_traits(ctx, id, &traits);
            let cargo = cargo.probed(ctx.world.probe());
            storage.insert(holder, Storage::at(cargo, markets, holder, capacity));
        }
    }
    storage
}

struct Delivery<'a> {
    stock: &'a Stock,
    target: Target,
    units: i32,
}

/// The units to release per manifest item that carries stock; `None` for an unknown item or
/// an amount that is not a positive `i32`.
fn stocked_units(movement: &Move, portions: &[Portion]) -> Option<BTreeMap<i32, i32>> {
    let mut units_by_item = BTreeMap::<_, i32>::new();
    for part in portions {
        let item = movement.manifest.get(part.item as usize)?;
        if item.stock.is_some() {
            let add = i32::try_from(part.units).ok().filter(|&units| units > 0)?;
            let units = units_by_item.entry(part.item).or_default();
            *units = units.checked_add(add)?;
        }
    }
    Some(units_by_item)
}

fn release_plan<'a>(
    ctx: &SimContext,
    group: i32,
    movement: &'a Move,
    returning: bool,
    portions: &[Portion],
) -> Option<Vec<Delivery<'a>>> {
    let markets = ctx.world.get::<MarketStore>();
    let cargo = ctx.world.get::<CargoTable>();
    let node = if returning {
        movement.origin
    } else {
        movement.destination
    };
    if node as usize >= markets.market_count() {
        return None;
    }
    let units_by_item = stocked_units(movement, portions)?;
    if units_by_item.is_empty() {
        return Some(Vec::new());
    }
    let mut storage = receiving_storage(ctx, group, movement, returning, node);
    let mut shelf_space = BTreeMap::new();
    let mut sequence_space = markets.lots.consign_sequence_room();
    let mut plan = Vec::new();
    for (index, mut units) in units_by_item {
        let stock = movement.manifest[index as usize].stock.as_ref()?;
        let probed = || cargo.probed(ctx.world.probe());
        if units <= 0
            || units > probed().available_title(stock.locked_holder, stock.good, stock.owner)
        {
            return None;
        }
        let shelf = markets
            .try_find_cell(node as usize, stock.good)
            .filter(|&cell| markets.price[cell] >= 0);
        let original = original_target(stock, returning, shelf);
        let targets = original
            .into_iter()
            .chain(
                shelf
                    .map(Target::Shelf)
                    .into_iter()
                    .chain(storage.keys().copied().map(Target::Storage))
                    .filter(|&target| Some(target) != original),
            )
            .collect::<Vec<_>>();
        for target in targets {
            let fit = match target {
                Target::Shelf(cell) => {
                    let space = shelf_space
                        .entry(cell)
                        .or_insert_with(|| markets.consign_room(cell));
                    // Every released unit could be the last unit of a distinct FIFO lot.
                    let sequence_limit = sequence_space.min(i32::MAX as u64) as i32;
                    let fit = units.min(*space).min(sequence_limit);
                    *space -= fit;
                    sequence_space -= fit as u64;
                    fit
                }
                Target::Storage(holder) => storage
                    .get_mut(&holder)
                    .map_or(0, |room| room.reserve(markets, stock.good, units)),
            };
            if fit > 0 {
                plan.push(Delivery {
                    stock,
                    target,
                    units: fit,
                });
                units -= fit;
            }
            if units == 0 {
                break;
            }
        }
        if units != 0 {
            return None;
        }
    }
    Some(plan)
}

fn original_target(stock: &Stock, returning: bool, shelf: Option<usize>) -> Option<Target> {
    if !returning {
        return None;
    }
    stock.source_holder.map(Target::Storage).or_else(|| {
        shelf
            .filter(|&cell| stock.source_cell == Some(cell as i32))
            .map(Target::Shelf)
    })
}

pub(super) fn can_release(
    ctx: &SimContext,
    group: i32,
    movement: &Move,
    returning: bool,
    portions: &[Portion],
) -> bool {
    release_plan(ctx, group, movement, returning, portions).is_some()
}

pub(super) fn release(
    ctx: &mut SimContext,
    group: i32,
    movement: &Move,
    returning: bool,
    portions: &[Portion],
) -> bool {
    let Some(plan) = release_plan(ctx, group, movement, returning, portions) else {
        return false;
    };
    CargoTable::drop_exit_stock(ctx);
    let mut shelved = false;
    for Delivery {
        stock,
        target,
        units,
    } in plan
    {
        let lots = ctx.world.get_mut::<CargoTable>().take_available_title(
            stock.locked_holder,
            stock.good,
            stock.owner,
            units,
        );
        match target {
            Target::Shelf(cell) => {
                let markets = ctx.world.get_mut::<MarketStore>();
                for lot in lots {
                    assert!(markets.consign_owned_at(
                        cell,
                        stock.owner,
                        lot.units,
                        lot.basis,
                        lot.basis_currency
                    ));
                }
                shelved = true;
            }
            Target::Storage(holder) => {
                let cargo = ctx.world.get_mut::<CargoTable>();
                for lot in lots {
                    cargo.add_lot(holder, stock.good, lot);
                }
            }
        }
    }
    if shelved {
        MarketStore::refresh_sale_currencies(ctx);
    }
    true
}

/// Require one physical lot bucket for each persisted lock and account for every unit.
pub(super) fn valid_world<'a>(world: &WorldState, moves: impl Iterator<Item = &'a Move>) -> bool {
    let mut locked = BTreeMap::<_, (&Stock, i64)>::new();
    for movement in moves {
        for item in &movement.manifest {
            let Some(stock) = &item.stock else { continue };
            if !valid_source(world, movement.origin, stock)
                || locked
                    .insert(stock.locked_holder, (stock, item.total - item.returned))
                    .is_some()
            {
                return false;
            }
        }
    }
    let Some(cargo) = world.try_get::<CargoTable>() else {
        return locked.is_empty();
    };
    for (holder, good, lot) in cargo.basis_lots() {
        if !(HOLDER_BASE..HOLDER_LIMIT).contains(&holder) {
            continue;
        }
        let Some((stock, remaining)) = locked.get_mut(&holder) else {
            return false;
        };
        if stock.good != good || lot.title() != Some(stock.owner) || lot.contract_id().is_some() {
            return false;
        }
        *remaining -= i64::from(lot.units);
        if *remaining < 0 {
            return false;
        }
    }
    locked.into_values().all(|(_, remaining)| remaining == 0)
}

fn valid_source(world: &WorldState, origin: i32, stock: &Stock) -> bool {
    let (Some(markets), Some(agents), Some(facilities)) = (
        world.try_get::<MarketStore>(),
        world.try_get::<AgentTable>(),
        world.try_get::<FacilityTable>(),
    ) else {
        return false;
    };
    let valid_owner = match stock.owner {
        Account::Group(group) => {
            group >= 0
                && world
                    .try_get::<crate::agents::GroupTable>()
                    .is_some_and(|groups| (group as usize) < groups.count())
        }
        Account::Merchant(row) => (row as usize) < agents.count(),
        Account::Facility(facility) => (facility as usize) < facilities.count(),
        _ => false,
    };
    valid_owner
        && (stock.good as usize) < markets.good_base_price.len()
        && match (stock.source_cell, stock.source_holder) {
            (Some(cell), None) => {
                markets.cell_good.get(cell as usize) == Some(&stock.good)
                    && markets.market_for_cell(cell as usize) == origin
            }
            (None, Some(holder)) => {
                (holder.wrapping_sub(merchant_holder(0)) as usize) < agents.count()
                    || (holder.wrapping_sub(warehouse_holder(0)) as usize) < facilities.count()
            }
            _ => false,
        }
}
