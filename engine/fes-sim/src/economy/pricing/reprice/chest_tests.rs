//! The chest for the poor pays for necessities alone (building race design BK2).
use super::*;
use crate::agents::buildings::BuildingState;
use crate::economy::household_cash::QUINTILES;
use crate::world::{TileWorks, Work, WorkHolder, WorkKind};

/// The week's necessities, in coins.
const BREAD: i64 = 1_000;
const CHEST: i64 = 500;

impl MarketFixture {
    /// A temple's chest, and ten units at 20 on the shelf; the rich hold all coins of the purse, the
    /// poor none.
    fn with_chest(rich: i64) -> Self {
        let mut rig = Self::new(0, rich, BREAD);
        rig.seller(false, 10, 20);
        let payer = rig.payer;
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<BuildingState>().chest[payer] = CHEST;
        let homes = world.get_mut::<HouseholdCash>();
        homes.necessity_at_base[payer] = BREAD;
        homes.quintile_cash[payer * QUINTILES..][..QUINTILES].copy_from_slice(&[0, 0, 0, 0, rich]);
        rig.build_temple();
        rig
    }

    fn build_temple(&mut self) {
        let at = self.payer as i32;
        let works = self.sim.context_mut().world.get_mut::<TileWorks>();
        works.begin(Work {
            kind: WorkKind::Temple,
            tiles: vec![0],
            granted_by: vec![0],
            holder: WorkHolder::Nation(0),
            from: at,
            to: at,
            finished_by: 0,
            finished: true,
            condition: 1_000,
            site: None,
            facility: -1,
        });
    }

    /// What the chest was given and what it paid, and what it holds.
    fn chest(&self) -> (i64, i64, i64) {
        let state = self.sim.world().get::<BuildingState>();
        let n = self.payer;
        (state.chest_given[n], state.chest_paid[n], state.chest[n])
    }
}

#[test]
fn an_empty_purse_buys_no_luxury_from_a_full_chest() {
    let mut rig = MarketFixture::with_chest(0);
    let opening = money(rig.sim.context());
    assert_eq!(rig.buy_of(5, 0), 0);
    assert_eq!(rig.chest(), (0, 0, CHEST));
    assert_eq!(rig.buy_of(5, 2), 2, "its bread alone");
    let state = rig.sim.world().get::<BuildingState>();
    assert_eq!(state.chest_paid[rig.payer], 40);
    assert_eq!(rig.sim.world().get::<HouseholdCash>().cash[rig.payer], 0);
    assert_eq!(money(rig.sim.context()), opening, "no coin made or lost");
}

#[test]
fn own_coins_pay_for_anything_and_the_chest_for_bread() {
    let bought = |coins, wanted, needed| MarketFixture::with_chest(coins).buy_of(wanted, needed);
    assert_eq!(bought(60, 5, 0), 3);
    assert_eq!(bought(60, 5, 2), 3);
    assert_eq!(bought(60, 5, 4), 4);
    assert_eq!(bought(70, 9, 9), 9);
}

/// No bread is for sale, the rich buy a luxury.
#[test]
fn a_luxury_leaves_the_chest_and_the_gift_alone() {
    let week = |units| {
        let mut rig = MarketFixture::with_chest(100_000);
        assert_eq!(rig.buy_of(units, 0), units);
        rig.chest()
    };
    let (given, paid, held) = week(0);
    assert!(given > 0, "the rich give");
    assert_eq!((paid, held), (0, CHEST + given));
    assert_eq!(week(10), (given, paid, held));
}

/// The pass itself tells what is needed of the units a cell waits for.
#[test]
fn the_pass_buys_from_the_chest_what_is_needed() {
    for (needed, sold) in [(0, 0), (3, 3)] {
        let mut rig = MarketFixture::with_chest(0);
        let (cell, level) = {
            let nodes = rig.sim.context().services.get::<NodeTable>();
            (rig.cell, nodes.level[rig.market])
        };
        let homes = rig.sim.context_mut().world.get_mut::<HouseholdCash>();
        homes.pending_units.fill(0);
        homes.pending_necessity.fill(0);
        (homes.pending_units[cell], homes.pending_necessity[cell]) = (5, needed);
        let ctx = rig.sim.context_mut();
        let none = HouseholdCash::new(0, 0);
        let mut cash = std::mem::replace(ctx.world.get_mut(), none);
        let mut markets = std::mem::replace(ctx.world.get_mut(), MarketStore::new(0, 0, 0));
        let s = crate::economy::pricing::scratch(&ctx.services, &ctx.world, 0, &mut cash);
        let reprice = Reprice {
            params: PriceParams::from_config(&ctx.services.database.config),
            due_level_mask: 1 << level,
            inline_level_mask: 0,
            level_elapsed: vec![1; fes_core::WorldLevel::COUNT],
            fork: ctx.services.fork_join,
            step_markets: 0,
        };
        let (count, cells) = (markets.market_count(), markets.cell_count());
        let (mut wanted, mut met) = (vec![0; count], vec![0; count]);
        let mut unmet = vec![0; cells];
        let mut books = Books {
            fx: MarketExchange::new(
                &mut ctx.world,
                &ctx.services,
                &markets,
                0,
                Default::default(),
            ),
            markets: &mut markets,
            cash: &mut cash,
            necessity_wanted: &mut wanted,
            necessity_met: &mut met,
            unmet: &mut unmet,
            curve: &mut CurveMemo::default(),
        };
        reprice.run(&s, &mut books);
        books.fx.finish().0.finish(&mut ctx.world);
        let sales = cash.consumption_sales.iter();
        let units: i64 = sales.clone().map(|sale| sale.quantity).sum();
        let bread: i64 = sales.map(|sale| sale.needed).sum();
        assert_eq!((units, bread), (sold, sold));
    }
}
