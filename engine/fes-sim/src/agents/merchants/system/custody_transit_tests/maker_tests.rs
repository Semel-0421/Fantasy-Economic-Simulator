//! A hired carrier with loads of several contracts pays the maker's part once for each load that
//! leaves the region of its name (PN6).
use super::*;
use crate::agents::regional_guilds::guild_region;
use crate::economy::markets::{InventoryBasis, LotMark};
use crate::testing::names;

const PRICE: i64 = 1_000;
const MAKER: i32 = 0;

struct Loads {
    rig: DispatchRig,
    mark: LotMark,
}

impl Loads {
    /// Without raids. The name belongs to the region the carrier starts from, and both its ways
    /// leave it.
    fn new() -> Self {
        let mut rig = DispatchRig::build_with(SimulationBuilder::build, |nodes, places| {
            let regions = places.map(|node| guild_region(nodes, node as i32));
            !regions[1..].contains(&regions[0])
        });
        let ctx = rig.sim.context_mut();
        ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
        let region = guild_region(ctx.services.get(), rig.origin);
        let name = names::grant(&mut ctx.world, (region, -1), 0);
        let mark = LotMark { name, maker: MAKER };
        Self { rig, mark }
    }

    /// Goods bought at `PRICE` and sealed, signed for one of the two destinations.
    fn sign(&mut self, target: usize, units: i32) -> i32 {
        let id = self.rig.sign(target, units, 10);
        let (holder, good) = (
            merchant_holder(self.rig.shipper),
            self.rig.destinations[target].1,
        );
        let world = &mut self.rig.sim.context_mut().world;
        let cargo = world.get_mut::<CargoTable>();
        for lot in cargo.take_carriage_leg(holder, good, id, false, units) {
            let mut lot = lot.sealed(Some(self.mark));
            lot.basis = Some(InventoryBasis {
                book: i64::from(lot.units) * PRICE,
                group: None,
                tax: None,
            });
            cargo.add_lot(holder, good, lot);
        }
        id
    }

    /// The maker's parts of a week, the smallest first.
    fn parts(&mut self, turn: i32) -> Vec<i64> {
        self.rig.run(turn);
        let week = self.rig.sim.world().journal.week_records(turn).iter();
        let parts = week.filter(|r| r.kind == TransferKind::MakersPart);
        let mut coins: Vec<_> = parts.map(|r| r.amount).collect();
        coins.sort_unstable();
        coins
    }
}

#[test]
fn two_loads_out_of_the_region_pay_once_each() {
    let mut loads = Loads::new();
    loads.sign(0, 5);
    loads.sign(1, 7);
    assert_eq!(loads.parts(0), [500, 700]);
}

#[test]
fn a_load_under_way_is_not_charged_by_a_later_one() {
    let mut loads = Loads::new();
    loads.sign(1, 7);
    assert_eq!(loads.parts(0), [700]);
    loads.sign(0, 5);
    assert_eq!(loads.parts(1), [500]);
}
