use crate::agents::cargo::{merchant_holder, warehouse_holder, CargoCapacity, CargoLot};
use crate::agents::intermediation::Shipment;
use crate::agents::merchants::exits::estate::ClientGoods;
use crate::agents::{AgentTable, CargoTable, ContractTable, FacilityTable};
use crate::economy::markets::lot_owner_currency;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, RoadDistances};
use crate::SimContext;

#[derive(Clone, Copy)]
pub(super) struct Leg {
    pub(super) id: i32,
    pub(super) holder: i32,
    pub(super) node: i32,
    pub(super) good: i32,
    pub(super) replacement: bool,
}

impl Leg {
    pub(super) fn new(ctx: &SimContext, id: i32, replacement: bool) -> Self {
        let table = ctx.world.get::<ContractTable>();
        let assignment = &table.detailed_carriage[&id];
        let row = assignment.row;
        let origin = table
            .aggregate_carriage
            .get(&id)
            .filter(|_| !replacement && !table.carriage_progress[&id].departed);
        let (holder, node) = origin.map_or_else(
            || {
                (
                    merchant_holder(row),
                    ctx.world.get::<AgentTable>().node[row as usize],
                )
            },
            |stage| (stage.source_holder, stage.origin),
        );
        Self {
            id,
            holder,
            node,
            good: assignment.good,
            replacement,
        }
    }

    pub(super) fn held(self, ctx: &SimContext) -> i32 {
        ctx.world
            .get::<CargoTable>()
            .basis_lots()
            .filter(|(holder, good, lot)| {
                *holder == self.holder
                    && *good == self.good
                    && lot.contract_id() == Some(self.id)
                    && lot.is_replacement() == self.replacement
            })
            .map(|(_, _, lot)| lot.units)
            .sum()
    }

    /// Try each available intake in distance order. The unaccepted balance stays titled in place.
    pub(super) fn return_stock(self, ctx: &mut SimContext) -> i32 {
        let opening = self.held(ctx);
        if opening == 0 {
            return 0;
        }
        let reachable = return_reach(ctx, self.node);
        place(
            ctx,
            (&reachable, self.good),
            opening,
            |ctx, target, units| self.release(ctx, target, units),
        )
    }

    fn release(self, ctx: &mut SimContext, target: Target, units: i32) {
        for lot in self.take(ctx, units) {
            target.put(ctx, self.good, lot);
        }
    }

    /// What is still held becomes goods of the owners in the row's estate.
    pub(super) fn take_rest(self, ctx: &mut SimContext) -> Vec<ClientGoods> {
        let units = self.held(ctx);
        let lots = self.take(ctx, units).into_iter();
        let goods = lots.map(|lot| {
            let owner = lot.title().expect("a contractual return has a title");
            ClientGoods::new(self.id, owner, (self.node, self.good), lot)
        });
        goods.collect()
    }

    fn take(self, ctx: &mut SimContext, units: i32) -> Vec<CargoLot> {
        if units == 0 {
            return Vec::new();
        }
        CargoTable::drop_exit_stock(ctx);
        ctx.world.get_mut::<CargoTable>().take_carriage_leg(
            self.holder,
            self.good,
            self.id,
            self.replacement,
            units,
        )
    }
}

/// Puts `opening` units of a good on the nearest intakes with room; the units placed.
fn place(
    ctx: &mut SimContext,
    (reachable, good): (&[i32], i32),
    opening: i32,
    mut put: impl FnMut(&mut SimContext, Target, i32),
) -> i32 {
    let mut remaining = opening;
    while remaining > 0 {
        let Some((target, room)) = nearest_target(ctx, reachable, good) else {
            break;
        };
        let units = remaining.min(room);
        put(ctx, target, units);
        remaining -= units;
    }
    opening - remaining
}

/// Returns what fits of a client's goods that an estate holds; the rest stays in `goods`. A load
/// that had reached its market waits for room there, the goods of a contract go to the nearest.
pub(crate) fn return_goods(ctx: &mut SimContext, goods: &mut ClientGoods) {
    let (node, good, owner) = (goods.node, goods.good, goods.owner);
    let market = ctx.world.get::<MarketStore>();
    let delivered = goods.contract == Shipment::DIRECT_FACILITY
        && market.try_find_cell(node as usize, good).is_some();
    let reachable = if delivered {
        vec![node]
    } else {
        return_reach(ctx, node)
    };
    let lot = &mut goods.lot;
    place(ctx, (&reachable, good), lot.units, |ctx, target, units| {
        let part = lot.allocate(units);
        target.put(ctx, good, part.with_delivery_title(owner));
        *lot = lot.without(part);
    });
}

fn return_reach(ctx: &SimContext, node: i32) -> Vec<i32> {
    let count = ctx.services.get::<NodeTable>().count();
    RoadDistances::return_reach(ctx.services.get(), count, node)
}

#[cfg(all(test, feature = "testing"))]
#[path = "../../cargo/tax_tests.rs"]
mod tax_tests;

fn release_to_shelf(ctx: &mut SimContext, node: i32, cell: usize, owner: Account, lot: CargoLot) {
    let nodes = ctx.services.get::<NodeTable>();
    let foreign = lot_owner_currency(&ctx.world, nodes, owner)
        .is_some_and(|currency| currency != node_currency(nodes, node));
    let market = ctx.world.get_mut::<MarketStore>();
    assert!(market.consign_owned_at(cell, owner, lot.units, lot.basis, lot.basis_currency));
    if foreign {
        market.lots.reserve_for_foreign_settlement(cell, owner);
    }
}

#[derive(Clone, Copy)]
enum Target {
    Shelf(i32, usize),
    Warehouse(i32),
}

impl Target {
    fn put(self, ctx: &mut SimContext, good: i32, lot: CargoLot) {
        let owner = lot.title().expect("returned goods have a title");
        match self {
            Self::Shelf(node, cell) => release_to_shelf(ctx, node, cell, owner, lot),
            Self::Warehouse(holder) => {
                CargoTable::drop_exit_stock(ctx);
                let lot = lot.with_delivery_title(owner);
                ctx.world.get_mut::<CargoTable>().add_lot(holder, good, lot);
            }
        }
    }
}

fn nearest_target(ctx: &SimContext, reachable: &[i32], good: i32) -> Option<(Target, i32)> {
    let market = ctx.world.get::<MarketStore>();
    let shelf = reachable.iter().find_map(|&node| {
        let cell = market.try_find_cell(node as usize, good)?;
        let room = market.consign_room(cell);
        (room > 0).then_some((Target::Shelf(node, cell), room))
    });
    shelf.or_else(|| nearest_warehouse(ctx, reachable, good))
}

fn nearest_warehouse(ctx: &SimContext, reachable: &[i32], good: i32) -> Option<(Target, i32)> {
    let facilities = ctx.world.get::<FacilityTable>();
    reachable.iter().find_map(|node| {
        facilities
            .node
            .iter()
            .enumerate()
            .find_map(|(facility, at)| {
                if node != at || facilities.level[facility] <= 0 {
                    return None;
                }
                let holder = warehouse_holder(facility as i32);
                let room = warehouse_room(ctx, holder, good);
                (room > 0).then_some((Target::Warehouse(holder), room))
            })
    })
}

fn warehouse_room(ctx: &SimContext, holder: i32, good: i32) -> i32 {
    let goods = ctx.world.get::<MarketStore>();
    let cargo = ctx.world.get::<CargoTable>();
    let load = cargo
        .probed(ctx.world.probe())
        .collect(holder)
        .into_iter()
        .fold((0, 0), |(weight, size), (id, units)| {
            let id = id as usize;
            let units = i64::from(units);
            (
                weight + units * i64::from(goods.good_weight[id]),
                size + units * i64::from(goods.good_size[id]),
            )
        });
    let config = &ctx.services.database.config;
    let capacity = CargoCapacity {
        max_weight: config.warehouse_max_weight,
        max_size: config.warehouse_max_size,
    };
    capacity
        .max_additional(
            load,
            goods.good_weight[good as usize],
            goods.good_size[good as usize],
        )
        .min(cargo.probed(ctx.world.probe()).quantity_room(holder, good))
}
