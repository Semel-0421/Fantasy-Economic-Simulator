//! A merchant that carries sealed goods out of the region of their name pays the maker (regional
//! guilds design 8.4, PN6), whoever sold them.
use super::*;
use crate::agents::regional_guilds::guild_region;
use crate::agents::FacilityTable;
use crate::economy::markets::LotMark;
use crate::stats::{Account, TransferKind};
use crate::testing::names;
use crate::world::WorldState;
use fes_core::testing::flat_free_data_dir;

const PRICE: i32 = 1_000;
const UNITS: i32 = 10;

struct Way {
    row: usize,
    source: i32,
    cell: usize,
    route: i32,
}

/// Merchants beside a workshop, with a way out of the region or one that stays in it.
struct Scene {
    rig: Rig,
    way: Way,
    mark: LotMark,
}

impl Scene {
    fn new(leaves: bool) -> Self {
        let mut rig = Rig::over(world(flat_free_data_dir()));
        let ctx = rig.sim.context();
        let (nodes, routes) = (ctx.services.get(), ctx.services.get::<RouteTable>());
        let agents = ctx.world.get::<AgentTable>();
        let table = ctx.world.get::<FacilityTable>();
        let workshop = |region: i32| {
            let mut all = 0..table.count();
            all.find(|&f| table.level[f] > 0 && guild_region(nodes, table.node[f]) == region)
        };
        let ways = |row: usize| {
            let node = agents.node[row] as usize;
            let start = routes.out_start[node] as usize;
            let out = start..start + routes.out_count[node] as usize;
            out.map(|k| routes.route_index[k])
        };
        let (row, route, maker) = (0..agents.count())
            .find_map(|row| {
                let source = agents.node[row];
                let region = guild_region(nodes, source);
                let route = ways(row).find(|&route| {
                    let to = routes.to[route as usize];
                    (guild_region(nodes, to) != region) == leaves
                        && nodes.continent[to as usize] == nodes.continent[source as usize]
                })?;
                Some((row, route, workshop(region)?))
            })
            .expect("a merchant with such a way");
        let source = agents.node[row];
        let region = guild_region(nodes, source);
        let groups = ctx.world.get::<GroupTable>();
        let guild = (0..groups.count())
            .find(|&g| groups.is_craft_guild(g) && groups.node[g] == region)
            .expect("a craft guild") as i32;
        let markets = ctx.world.get::<MarketStore>();
        let cell = markets.market_cell_start[source as usize] as usize;
        let good = markets.cell_good[cell];
        let world = &mut rig.sim.context_mut().world;
        let base = fes_core::GoodId(good).base_index();
        let name = names::grant(world, (region, guild), base);
        world.get_mut::<MarketStore>().price[cell] = PRICE;
        (rig.group, rig.good) = (row, good);
        let way = Way {
            row,
            source,
            cell,
            route,
        };
        let maker = maker as i32;
        let mark = LotMark { name, maker };
        Self { rig, way, mark }
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.rig.sim.context_mut().world
    }

    /// The merchant, with `coins`, buys the units and sets off. What it paid whom for the seals.
    fn carry(&mut self, seller: Account, coins: i64) -> Vec<(Account, Account, i64)> {
        let (cell, mark) = (self.way.cell, self.mark);
        names::shelve(self.world(), cell, seller, (UNITS, Some(mark)), 1);
        let way = &self.way;
        let (source, route) = (way.source, way.route);
        self.rig.with_job(WAGON, 0, false, |job, a| {
            job.x.first_row[a] = 0;
            job.x.next_row = vec![-1];
            job.s.cash[a] = 10_000_000;
            assert!(job.buy_load(a, source, cell as i32, i64::from(UNITS)));
            job.s.cash[a] = coins;
            job.depart(a, source, route);
        });
        let (hold, good) = (MERCHANT_HOLDER_BASE + self.row(), self.rig.good);
        let carried = names::held(self.world(), hold, good);
        assert_eq!(carried, [(UNITS, Some(mark))], "the hold keeps the seal");
        let records = self.world().journal.records().iter();
        let parts = records.filter(|r| r.kind == TransferKind::MakersPart);
        parts.map(|r| (r.payer, r.payee, r.amount)).collect()
    }

    fn row(&self) -> i32 {
        self.way.row as i32
    }
}

#[test]
fn the_maker_gets_a_tenth_of_the_shelf_price_through_a_dealer_too() {
    for by_dealer in [false, true] {
        let mut scene = Scene::new(true);
        let maker = Account::Facility(scene.mark.maker);
        let (source, row) = (scene.way.source, scene.row());
        let seller = if by_dealer {
            let groups = scene.world().get_mut::<GroupTable>();
            Account::Group(groups.add_wholesaler(source))
        } else {
            maker
        };
        let part = i64::from(UNITS) * i64::from(PRICE) / 10;
        let paid = scene.carry(seller, 10_000_000);
        assert_eq!(
            paid,
            [(Account::Merchant(row), maker, part)],
            "by dealer: {by_dealer}"
        );
    }
}

#[test]
fn nothing_is_due_inside_the_region_and_no_more_than_the_coins() {
    let mut scene = Scene::new(false);
    let maker = Account::Facility(scene.mark.maker);
    assert_eq!(scene.carry(maker, 10_000_000), []);

    let mut scene = Scene::new(true);
    let maker = Account::Facility(scene.mark.maker);
    assert_eq!(
        scene.carry(maker, 0),
        [],
        "without coins it goes all the same"
    );
}
