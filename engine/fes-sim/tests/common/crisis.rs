//! A nation in an emergency (Plan 4c X1 to X3a) on the sample's first capital, in a world that runs
//! only the systems a test names: no other system moves its coins or its metal.
use super::credibility::start_emergency;
use super::fiscal::{self, wallet_of, world_of_systems};
use super::sovereign_lots::{capital_of, Capital};
use fes_core::QualityGrade;
use fes_sim::economy::coinage::{Coinage, CoinageRules, ARGEN, SOLITH};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::emergency::offer_metal;
use fes_sim::economy::treasure::{keep, Holder, Treasure};
use fes_sim::testing::buy_open_lots;
use fes_sim::Simulation;

const NO_CHARGES: [&str; 2] = [
    "households.luxury_tax_permille,0",
    "market.commission_permille,0",
];
const EMERGENCY: [&str; 3] = [
    "economy.emergency",
    "economy.sovereign_sales",
    "economy.sovereign_sales_cleanup",
];
/// The wallet target that makes a week's bill 30,000 at the shipped cost.
pub const TARGET: i64 = 5_200_000;
pub const BILL: i64 = 30_000;

pub struct Crisis {
    pub c: Capital,
    pub n: usize,
    /// The capital's cells of mid argen and of low argen plate.
    pub argen: usize,
    pub plate: usize,
    pub plate_item: i32,
}

/// The parts of a bill: (excess, crown's grant, bonds, wallet under target, dropped).
pub type Parts = (i64, i64, i64, i64, i64);

impl Crisis {
    /// The emergency systems and those of `kept`; the wallet at a target of 5,200,000, both metals at
    /// par on the market, plate at 10,000, no bullion, no pieces, an empty purse and no expected tax.
    pub fn new(kept: &[&str], rows: &[&str]) -> Self {
        let kept = [&EMERGENCY, kept].concat();
        let rows = [&NO_CHARGES, rows].concat();
        let c = capital_of(world_of_systems(&kept, &rows));
        let (n, market) = (c.nation, c.market);
        let db = &c.sim.context().services.database;
        let argen = db.try_get_good("argen", QualityGrade::Mid).unwrap().0;
        let plate_item = db.try_get_good("argen_plate", QualityGrade::Low).unwrap().0;
        let argen = c.markets().try_find_cell(market, argen).expect("argen");
        let plate = c
            .markets()
            .try_find_cell(market, plate_item)
            .expect("plate");
        let mut x = Self {
            c,
            n,
            argen,
            plate,
            plate_item,
        };
        for (cell, price) in [(x.c.mid, 10_000), (argen, 8000), (plate, 10_000)] {
            x.c.clear(cell, price);
        }
        x.set_target(TARGET);
        x.set_bullion(0, 0);
        x.set_excess(0);
        x
    }

    pub fn sim(&self) -> &Simulation {
        &self.c.sim
    }

    pub fn sim_mut(&mut self) -> &mut Simulation {
        &mut self.c.sim
    }

    pub fn cred(&self) -> &Credibility {
        self.sim().world().get::<Credibility>()
    }

    pub fn coinage(&self) -> &Coinage {
        self.sim().world().get::<Coinage>()
    }

    pub fn wallet(&self) -> i64 {
        wallet_of(self.sim(), self.n)
    }

    pub fn excess(&self) -> i64 {
        fiscal::raw_excess_of(self.sim(), self.n)
    }

    pub fn set_excess(&mut self, coins: i64) {
        fiscal::set_short(&mut self.c.sim, self.n, -coins);
    }

    /// Moves the continent's path target to the least that makes the wallet's target `target`.
    pub fn set_target(&mut self, target: i64) {
        let (mut low, mut high) = (target, target);
        while self.target_at(high) < target {
            (low, high) = (high, high * 2);
        }
        while low < high {
            let path = low + (high - low) / 2;
            if self.target_at(path) < target {
                low = path + 1;
            } else {
                high = path;
            }
        }
        let now = self.target_at(high);
        assert_eq!(now, target, "no path gives a target of {target}");
    }

    /// The wallet's target once the continent's path target is `path`.
    fn target_at(&mut self, path: i64) -> i64 {
        let continent = fiscal::continent_of(self.sim(), self.n);
        let world = &mut self.c.sim.context_mut().world;
        world.get_mut::<Coinage>().path_target[continent] = path;
        self.wallet() - self.excess()
    }

    pub fn set_bullion(&mut self, solith: i64, argen: i64) {
        let par = CoinageRules::of(&self.sim().context().services.database.config).par;
        let n = self.n;
        let c = self.c.sim.context_mut().world.get_mut::<Coinage>();
        for (metal, units) in [(SOLITH, solith), (ARGEN, argen)] {
            c.start[metal][n] = units;
            c.bullion[metal][n] = units;
            c.cost[metal][n] = units * par[metal];
        }
    }

    pub fn solith(&self) -> (i64, i64, i64) {
        self.c.solith()
    }

    /// (solith, argen) on offer.
    pub fn offered(&self) -> (i64, i64) {
        let c = self.coinage();
        (c.offered[SOLITH][self.n], c.offered[ARGEN][self.n])
    }

    pub fn give_plate(&mut self, units: i64) {
        let (item, holder) = (self.plate_item, Holder::Crown(self.n as i32));
        keep(&mut self.c.sim.context_mut().world, holder, item, units);
    }

    /// Low plate in the crown's stock and on the market.
    pub fn crown_plate(&self) -> (i64, i64) {
        let t = self.sim().world().get::<Treasure>();
        let i = t.items.binary_search(&self.plate_item).unwrap();
        let on_market = self.c.markets().owned_by(self.plate, self.c.privy_purse());
        (t.crown[self.n * t.items.len() + i], i64::from(on_market))
    }

    /// An emergency with `weeks` bills to come, and the offer the draw makes for the first.
    pub fn begin(&mut self, weeks: i32) {
        start_emergency(&mut self.c.sim, self.n, weeks);
        self.offer(BILL);
    }

    pub fn offer(&mut self, next_bill: i64) {
        offer_metal(self.c.sim.context_mut(), self.n, next_bill);
    }

    /// The test's own account buys `units` of the open lots of `cell`.
    pub fn buy(&mut self, cell: usize, units: i32) {
        let own = fiscal::own_account(self.sim(), self.n);
        let price = i64::from(self.c.markets().price[cell]);
        fiscal::fund_own_account(&mut self.c.sim, self.n, price * i64::from(units));
        let world = &mut self.c.sim.context_mut().world;
        assert_eq!(
            buy_open_lots(world, cell, own, None, units),
            i64::from(units)
        );
    }

    pub fn paid(&self) -> Parts {
        let (c, n) = (self.cred(), self.n);
        (
            c.bill_excess[n],
            c.bill_granted[n],
            c.bill_bonds[n],
            c.bill_wallet[n],
            c.bill_dropped[n],
        )
    }

    /// Runs `f` and returns the parts of the bills it paid.
    pub fn bills(&mut self, f: impl FnOnce(&mut Self)) -> Parts {
        let was = self.paid();
        f(self);
        let now = self.paid();
        (
            now.0 - was.0,
            now.1 - was.1,
            now.2 - was.2,
            now.3 - was.3,
            now.4 - was.4,
        )
    }

    /// One week; the parts of its bill.
    pub fn week(&mut self) -> Parts {
        self.bills(|x| {
            x.c.sim.step().expect("step");
        })
    }

    /// Expected tax that leaves room for any bond the tests sell.
    pub fn open_room(&mut self) {
        fiscal::give_expected(&mut self.c.sim, self.n, 10_000_000_000);
        assert!(fiscal::desk_room(self.sim(), self.n) > 10 * BILL);
    }

    /// No buyer of the nation's bonds has a coin left.
    pub fn drain_buyers(&mut self) {
        fiscal::drain_buyers(&mut self.c.sim, self.n);
    }

    pub fn unsold(&self) -> i64 {
        fiscal::unsold_of(self.sim(), self.n)
    }

    pub fn bonds(&self) -> i64 {
        let rows = fiscal::state_rows(self.sim(), self.n);
        rows.iter().map(|row| row.0).sum()
    }
}
