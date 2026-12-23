//! Plan 4m Task 4 (spec W1 to W7): what is kept as treasure, how it is offered and what it is worth.
use crate::common::build_sample;
use crate::common::sovereign_lots::{capital, Capital};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::QualityGrade::{Low, Mid};
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::FileDataSource;
use fes_save::{read_save, write_save};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::{BankState, CargoTable, HouseholdSpendingSystem};
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::metal_flows::{fine_outside_coins, MetalFlows};
use fes_sim::economy::metals_math::cut_to_metal;
use fes_sim::economy::sovereign_sales::settle_sovereign_sales;
use fes_sim::economy::treasure::{
    keep, offer, take_back, wealth, Holder, Treasure, TreasureSystem,
};
use fes_sim::economy::{HouseholdCash, MarketStore, MintBidSystem, PricingSystem};
use fes_sim::stats::Account;
use fes_sim::views::metals;
use fes_sim::world::NodeTable;
use fes_sim::{PlayerCommand, Simulation, System};

#[test]
fn treasure_items_come_from_the_tag() {
    let c = capital(&[]);
    let t = c.sim.world().get::<Treasure>();
    assert_eq!(t.items.len(), 16);
    for i in 0..16 {
        let good = &c.sim.context().services.database.goods[t.items[i] as usize];
        let units = match good.base_key.as_str() {
            "solith" | "argen" => 1,
            "solith_jewellery" | "argen_plate" => 2,
            _ => panic!(),
        };
        assert_eq!(
            t.content[i],
            units * [600, 1000, 1800, 3500][good.grade() as usize]
        );
    }
}

#[test]
fn short_household_offers_raw_first_and_takes_back_unsold_pieces() {
    let mut c = capital(&[]);
    let h = Holder::Households(c.market as i32);
    let raw = c.markets().cell_good[c.mid];
    let plate = c
        .sim
        .context()
        .services
        .database
        .try_get_good("argen_plate", Mid)
        .unwrap()
        .0;
    let cell = c.markets().try_find_cell(c.market, plate).unwrap();
    c.clear(c.mid, 100);
    c.clear(cell, 100);
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, h, raw, 3);
    keep(&mut ctx.world, h, plate, 5);
    let weeks = i64::from(ctx.services.database.config.bond_keep_weeks);
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.desired[c.market] = 1000;
    cash.cash[c.market] = 1000 * weeks - 500;
    TreasureSystem.execute(ctx).unwrap();
    assert_eq!(c.markets().owned_by(c.mid, c.household()), 3);
    assert_eq!(c.markets().owned_by(cell, c.household()), 2);
    assert_eq!(wealth(c.sim.world(), h), 800);
    assert_eq!(take_back(&mut c.sim.context_mut().world, h), 5);
    assert_eq!(wealth(c.sim.world(), h), 800);
}

#[test]
fn crown_treasure_excludes_bullion() {
    let mut c = capital(&[]);
    let h = Holder::State(c.nation as i32);
    let plate = c
        .sim
        .context()
        .services
        .database
        .try_get_good("argen_plate", Mid)
        .unwrap()
        .0;
    let cell = c.markets().try_find_cell(c.market, plate).unwrap();
    c.clear(cell, 400);
    assert!(c.consign(c.mid, c.crown(), 10));
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, h, plate, 4);
    let crown = Holder::Crown(c.nation as i32);
    keep(&mut ctx.world, crown, plate, 2);
    let stock = ctx.world.get::<Treasure>().crown.clone();
    assert_eq!(offer(ctx, crown, 5000), 0);
    assert_eq!(ctx.world.get::<Treasure>().crown, stock);
    assert_eq!(offer(ctx, h, 5000), 4);
    assert_eq!(wealth(&ctx.world, h), 1600);
    assert_eq!(take_back(&mut ctx.world, h), 4);
    assert_eq!(c.markets().owned_by(c.mid, c.crown()), 10);
}

#[test]
fn households_keep_bought_metal_while_title_is_pending() {
    let mut c = capital(&[]);
    assert!(c.consign(c.mid, c.crown(), 4));
    c.rich_households();
    let raw = c.markets().cell_good[c.mid];
    let before = fine_outside_coins(c.sim.world(), 0);
    PricingSystem::default()
        .execute(c.sim.context_mut())
        .unwrap();
    let t = c.sim.world().get::<Treasure>();
    let sold = 4 - c.markets().owned_by(c.mid, c.crown());
    assert!(sold > 0);
    assert_eq!(
        t.household[c.market * t.items.len() + t.items.binary_search(&raw).unwrap()],
        i64::from(sold)
    );
    assert_eq!(fine_outside_coins(c.sim.world(), 0), before);
}

#[test]
fn a_households_own_wish_cannot_destroy_offered_metal() {
    let mut c = capital(&[]);
    let holder = Holder::Households(c.market as i32);
    let raw = c.markets().cell_good[c.mid];
    c.rich_households();
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, holder, raw, 4);
    assert_eq!(offer(ctx, holder, 100), 4);
    let before = fine_outside_coins(&ctx.world, 0);
    PricingSystem::default().execute(ctx).unwrap();
    assert_eq!(fine_outside_coins(&ctx.world, 0), before);
}

/// The item of mid grade, its position among the treasure items and its cell at the capital.
fn piece(c: &Capital, key: &str) -> (i32, usize, usize) {
    let db = &c.sim.context().services.database;
    let item = db.try_get_good(key, Mid).unwrap().0;
    let items = &c.sim.world().get::<Treasure>().items;
    let cell = c.markets().try_find_cell(c.market, item).unwrap();
    (item, items.binary_search(&item).unwrap(), cell)
}

fn household_stock(sim: &Simulation, node: usize, i: usize) -> i64 {
    let t = sim.world().get::<Treasure>();
    t.household[node * t.items.len() + i]
}

fn households_buy(c: &mut Capital) {
    let ctx = c.sim.context_mut();
    PricingSystem::default().execute(ctx).unwrap();
    HouseholdSpendingSystem.execute(ctx).unwrap();
}

/// The capital's households want the good and can pay for it.
fn households_want(c: &mut Capital, item: i32) {
    c.rich_households();
    c.markets_mut().good_base_demand[item as usize] = 10_000;
}

fn sell_to_a_dealer(c: &mut Capital, cell: usize, units: i32) {
    let dealer = c.dealer(1_000_000);
    let lots = c.markets().quote_owned(cell, dealer, units);
    assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), units);
    assert!(c.markets_mut().consume_owned(cell, &lots));
}

#[test]
fn every_era_takes_the_metal_its_pieces_hold() {
    let rows = [
        ("goldsmith", [(6, 3), (10, 5), (16, 8), (24, 12)]),
        ("silversmith", [(8, 4), (15, 6), (25, 10), (40, 16)]),
    ];
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        for era in 1..=4 {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            for (key, eras) in rows {
                let recipe = db
                    .recipes
                    .iter()
                    .find(|r| r.key == format!("{key}_e{era}"))
                    .unwrap();
                let (metal, pieces) = eras[era as usize - 1];
                let made: i32 = recipe
                    .outputs
                    .iter()
                    .filter(|l| db.good(l.good).tags.has(GoodTags::TREASURE))
                    .map(|l| l.quantity)
                    .sum();
                assert_eq!((recipe.inputs[0].quantity, made), (metal, pieces), "{key}");
                assert!(metal * 1000 >= pieces * 2000, "{key} of era {era}");
                let fittings: i32 = recipe.outputs.iter().map(|l| l.quantity).sum();
                assert_eq!(metal, 2 * made + fittings - made, "{key} of era {era}");
            }
        }
    }
}

#[test]
fn a_batch_can_be_cut_to_nothing() {
    let mut lines = [(3600, 1)];
    cut_to_metal(600, &mut lines);
    assert_eq!(lines, [(3600, 0)]);
    let mut lines = [(3600, 1), (1200, 0)];
    cut_to_metal(600, &mut lines);
    assert_eq!(lines, [(3600, 0), (1200, 0)]);
}

#[test]
fn bought_pieces_are_kept_not_eaten() {
    let mut c = capital(&[]);
    let (item, i, cell) = piece(&c, "argen_plate");
    c.clear(cell, 25);
    assert!(c.consign(cell, c.noble(), 5));
    households_want(&mut c, item);
    households_buy(&mut c);
    assert_eq!(c.markets().shelf_units(cell), 0, "all five were wanted");
    assert_eq!(household_stock(&c.sim, c.market, i), 5);
}

#[test]
fn raw_metal_bought_by_households_is_kept() {
    let mut c = capital(&[]);
    let (item, i, _) = piece(&c, "solith");
    let noble = c.noble();
    assert!(c.consign(c.mid, noble, 4));
    households_want(&mut c, item);
    households_buy(&mut c);
    assert_eq!(household_stock(&c.sim, c.market, i), 4);
    assert_eq!(c.sim.world().get::<MetalFlows>().other_out, [0; 2]);
}

#[test]
fn offers_do_not_change_the_metal_outside_coins() {
    let mut c = capital(&[]);
    let (item, i, _) = piece(&c, "solith");
    let noble = Holder::Noble(c.house as i32);
    keep(&mut c.sim.context_mut().world, noble, item, 10);
    let total = fine_outside_coins(c.sim.world(), 0);
    let same = |c: &Capital, what: &str| {
        assert_eq!(fine_outside_coins(c.sim.world(), 0), total, "{what}");
    };
    assert_eq!(offer(c.sim.context_mut(), noble, 250), 10);
    same(&c, "offered");
    households_want(&mut c, item);
    let ctx = c.sim.context_mut();
    PricingSystem::default().execute(ctx).unwrap();
    same(&c, "bought");
    HouseholdSpendingSystem
        .execute(c.sim.context_mut())
        .unwrap();
    same(&c, "paid by the households");
    let bought = household_stock(&c.sim, c.market, i);
    assert!(bought > 0);
    assert_eq!(i64::from(c.queued_units()), bought);
    settle_sovereign_sales(c.sim.context_mut());
    same(&c, "settled");
    let back = take_back(&mut c.sim.context_mut().world, noble);
    assert_eq!(back, 10 - bought);
    same(&c, "taken back");
}

#[test]
fn treasure_on_offer_is_no_supply_to_its_own_households() {
    let mut c = capital(&[]);
    let (item, ..) = piece(&c, "solith");
    let (own, noble) = (c.household(), c.noble());
    let market = c.market as i32;
    let holder = Holder::Households(market);
    keep(&mut c.sim.context_mut().world, holder, item, 4);
    assert_eq!(offer(c.sim.context_mut(), holder, 100), 4);
    assert!(c.consign(c.mid, noble, 3));
    // A good that is no treasure is still taken home by its owner.
    let produce = c.produce;
    assert!(c.markets_mut().consign_owned(produce, own, 4));
    households_want(&mut c, item);
    let good = c.markets().cell_good[produce] as usize;
    c.markets_mut().good_base_demand[good] = 10_000;
    households_buy(&mut c);
    assert_eq!(c.markets().owned_by(c.mid, own), 4);
    assert_eq!(c.markets().owned_by(c.mid, noble), 0);
    assert_eq!(c.markets().owned_by(produce, own), 0);
}

#[test]
fn piece_bought_up_the_chain_is_kept_by_the_buyers_node() {
    let mut c = capital(&[]);
    let (item, i, cell) = piece(&c, "argen_plate");
    let nodes = c.sim.context().services.get::<NodeTable>();
    let village = (0..nodes.count())
        .find(|&n| {
            nodes.level_of(n as i32) == WorldLevel::Village
                && nodes.ancestor_at(n as i32, WorldLevel::City) as usize == c.market
                && c.markets().try_find_cell(n, item).is_some()
        })
        .unwrap();
    let own = c.markets().try_find_cell(village, item).unwrap();
    c.clear(own, 25);
    c.clear(cell, 25);
    assert!(c.consign(cell, c.noble(), 5));
    households_want(&mut c, item);
    let cash = c.sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.cash[village] = std::mem::take(&mut cash.cash[c.market]);
    households_buy(&mut c);
    let bought = 5 - c.markets().shelf_units(cell);
    assert!(bought > 0, "the village bought from its city");
    assert_eq!(household_stock(&c.sim, village, i), i64::from(bought));
    assert_eq!(household_stock(&c.sim, c.market, i), 0);
}

#[test]
fn other_luxuries_are_still_used_up() {
    let mut c = capital(&[]);
    let db = &c.sim.context().services.database;
    let item = db.try_get_good("saffra", Mid).unwrap().0;
    let cell = c.markets().try_find_cell(c.market, item).unwrap();
    c.clear(cell, 25);
    assert!(c.consign(cell, c.noble(), 5));
    households_want(&mut c, item);
    let before = c.sim.world().get::<Treasure>().clone();
    households_buy(&mut c);
    assert!(c.markets().shelf_units(cell) < 5);
    assert_eq!(*c.sim.world().get::<Treasure>(), before);
}

#[test]
fn the_wish_does_not_read_the_stock() {
    let wish = |stock: i64| {
        let mut c = capital(&[]);
        let (item, _, cell) = piece(&c, "argen_plate");
        c.clear(cell, 25);
        assert!(c.consign(cell, c.noble(), 5));
        c.rich_households();
        let holder = Holder::Households(c.market as i32);
        let ctx = c.sim.context_mut();
        for &good in &[item, ctx.world.get::<MarketStore>().cell_good[c.mid]] {
            keep(&mut ctx.world, holder, good, stock);
        }
        PricingSystem::default().execute(ctx).unwrap();
        let cash = c.sim.world().get::<HouseholdCash>();
        (cash.pending_units.clone(), c.markets().demand.clone())
    };
    assert_eq!(wish(0), wish(1000));
}

/// One new year of this runs in `metals_flows::physical_balance_through_new_year`.
#[test]
#[ignore = "long gate: 5 years"]
fn treasure_does_not_wear() {
    let mut sim = build_sample(&["treasure.crown_permille,0"]);
    let db = &sim.context().services.database;
    let plate = db.try_get_good("argen_plate", Mid).unwrap().0;
    keep(&mut sim.context_mut().world, Holder::Crown(0), plate, 30);
    for year in 1..=5 {
        for _ in 0..52 {
            sim.step().unwrap();
        }
        let t = sim.world().get::<Treasure>();
        let i = t.items.binary_search(&plate).unwrap();
        assert_eq!(t.crown[i], 30, "new year {year}");
    }
}

#[test]
fn sale_is_capped_by_the_stock() {
    let mut c = capital(&[]);
    let (item, i, _) = piece(&c, "solith");
    let holder = Holder::Households(c.market as i32);
    keep(&mut c.sim.context_mut().world, holder, item, 3);
    assert_eq!(offer(c.sim.context_mut(), holder, 5000), 3);
    assert_eq!(household_stock(&c.sim, c.market, i), 0);
}

#[test]
fn wealth_counts_stock_and_unsold_lots_at_the_market_price() {
    let mut c = capital(&[]);
    let (item, _, cell) = piece(&c, "argen_plate");
    c.clear(cell, 400);
    let holder = Holder::Households(c.market as i32);
    keep(&mut c.sim.context_mut().world, holder, item, 10);
    assert_eq!(wealth(c.sim.world(), holder), 4000);
    assert_eq!(offer(c.sim.context_mut(), holder, 1600), 4);
    assert_eq!(wealth(c.sim.world(), holder), 4000);
    sell_to_a_dealer(&mut c, cell, 3);
    assert_eq!(wealth(c.sim.world(), holder), 2800);
    c.markets_mut().price[cell] = 300;
    assert_eq!(wealth(c.sim.world(), holder), 2100);
}

/// The house is short by what its purse lacks to the keep level of last week's outflow.
fn short_noble(c: &mut Capital, outflow: i64) {
    let purse = c.purse();
    let house = c.house;
    let t = c.sim.context_mut().world.get_mut::<Treasure>();
    t.last_outflow.fill(0);
    t.last_outflow[house] = purse + outflow;
}

#[test]
fn noble_short_of_money_offers_pieces() {
    let mut c = capital(&[
        "treasure.noble_keep_weeks,1",
        "households.luxury_tax_permille,0",
        "market.commission_permille,0",
    ]);
    let (item, _, cell) = piece(&c, "argen_plate");
    c.clear(cell, 100);
    keep(
        &mut c.sim.context_mut().world,
        Holder::Noble(c.house as i32),
        item,
        9,
    );
    short_noble(&mut c, 250);
    TreasureSystem.execute(c.sim.context_mut()).unwrap();
    assert_eq!(c.markets().owned_by(cell, c.noble()), 3);
    // The lots on offer already cover the same shortfall.
    short_noble(&mut c, 250);
    TreasureSystem.execute(c.sim.context_mut()).unwrap();
    assert_eq!(c.markets().owned_by(cell, c.noble()), 3);
    let purse = c.purse();
    households_want(&mut c, item);
    households_buy(&mut c);
    settle_sovereign_sales(c.sim.context_mut());
    assert_eq!(c.markets().owned_by(cell, c.noble()), 0);
    assert_eq!(c.purse(), purse + 300);
}

#[test]
fn village_house_sells_on_its_citys_market() {
    let mut c = capital(&[]);
    let (item, _, cell) = piece(&c, "argen_plate");
    c.clear(cell, 100);
    let nodes = c.sim.context().services.get::<NodeTable>();
    let village = (0..nodes.count() as i32)
        .find(|&n| {
            nodes.level_of(n) == WorldLevel::Village
                && nodes.ancestor_at(n, WorldLevel::City) as usize == c.market
        })
        .unwrap();
    let ctx = c.sim.context_mut();
    keep(&mut ctx.world, Holder::Noble(village), item, 2);
    assert_eq!(offer(ctx, Holder::Noble(village), 200), 2);
    assert_eq!(c.markets().owned_by(cell, Account::Noble(village)), 2);
}

#[test]
fn unsold_lots_can_be_taken_back() {
    let mut c = capital(&[]);
    let (item, i, cell) = piece(&c, "argen_plate");
    c.clear(cell, 100);
    let holder = Holder::Households(c.market as i32);
    keep(&mut c.sim.context_mut().world, holder, item, 6);
    assert_eq!(offer(c.sim.context_mut(), holder, 400), 4);
    sell_to_a_dealer(&mut c, cell, 1);
    let worth = wealth(c.sim.world(), holder);
    assert_eq!(take_back(&mut c.sim.context_mut().world, holder), 3);
    assert_eq!(household_stock(&c.sim, c.market, i), 5);
    assert_eq!(c.markets().owned_by(cell, c.household()), 0);
    assert_eq!(wealth(c.sim.world(), holder), worth);
}

#[test]
fn mint_takes_household_metal_at_its_full_content() {
    let mut c = capital(&[]);
    let (item, ..) = piece(&c, "solith");
    let nation = c.nation;
    let holder = Holder::Households(c.market as i32);
    c.clear(c.mid, 25);
    let ctx = c.sim.context_mut();
    let coinage = ctx.world.get_mut::<Coinage>();
    coinage.path_target.fill(1_000_000_000);
    let (bought, melted) = (coinage.bought[0][nation], coinage.melted[0][nation]);
    ctx.world.get_mut::<BankState>().reserve[nation] = 1_000_000_000;
    keep(&mut ctx.world, holder, item, 5);
    assert_eq!(offer(ctx, holder, 125), 5);
    let markets = ctx.world.get_mut::<MarketStore>();
    for metal in markets.grade_cells(c.market, item).into_iter().flatten() {
        if metal != c.mid {
            markets.price[metal] = 1_000_000;
        }
    }
    MintBidSystem.execute(ctx).unwrap();
    let world = c.sim.world();
    assert_eq!(world.get::<Coinage>().bought[0][nation], bought + 5000);
    assert_eq!(world.get::<Coinage>().melted[0][nation], melted);
    assert_eq!(world.get::<MetalFlows>().melt_loss, [0; 2]);
}

#[test]
fn players_pieces_stay_goods() {
    let mut c = capital(&[]);
    let (item, _, cell) = piece(&c, "argen_plate");
    c.clear(cell, 25);
    assert!(c.consign(cell, c.noble(), 5));
    c.sim.open_week().unwrap().unwrap();
    c.player_here(10_000);
    let before = c.sim.world().get::<Treasure>().clone();
    let buy = PlayerCommand::BuyGoods {
        good: item,
        quantity: 3,
        pay_from_deposit: false,
    };
    c.sim.apply_now(buy, None).unwrap();
    let cargo = c.sim.world().get::<CargoTable>();
    assert_eq!(cargo.quantity_of(PLAYER_CART, item), 3);
    assert_eq!(*c.sim.world().get::<Treasure>(), before);
}

#[test]
fn melting_never_returns_more_than_the_smith_took() {
    for (pieces, units, carry, loss) in [
        // What era 4 makes of 24 mid solith: 5 low and 7 mid pieces.
        (vec![(Low, 5), (Mid, 7)], 18, 0, 2000),
        (vec![(Mid, 12)], 21, 600, 2400),
    ] {
        let mut c = capital(&[]);
        let nation = c.nation;
        let noble = c.noble();
        let items = c.sim.world().get::<Treasure>().items.clone();
        for item in items {
            if let Some(cell) = c.markets().try_find_cell(c.market, item) {
                c.clear(cell, 1);
            }
        }
        for (grade, n) in pieces {
            let db = &c.sim.context().services.database;
            let item = db.try_get_good("solith_jewellery", grade).unwrap().0;
            let cell = c.markets().try_find_cell(c.market, item).unwrap();
            assert!(c.consign(cell, noble, n));
        }
        let ctx = c.sim.context_mut();
        ctx.world.get_mut::<BankState>().reserve[nation] = 1_000_000_000;
        let coinage = ctx.world.get_mut::<Coinage>();
        coinage.path_target.fill(1_000_000_000);
        coinage.carry[0][nation] = 0;
        let before = coinage.bullion[0][nation];
        MintBidSystem.execute(ctx).unwrap();
        let world = c.sim.world();
        let coinage = world.get::<Coinage>();
        assert_eq!(
            (
                coinage.bullion[0][nation] - before,
                coinage.carry[0][nation]
            ),
            (units, carry)
        );
        assert_eq!(world.get::<MetalFlows>().melt_loss[0], loss);
        assert!(units * 1000 + carry + loss <= 24_000);
    }
}

#[test]
fn the_two_stocks_are_saved_apart() {
    let mut sim = build_sample(&[]);
    let db = &sim.context().services.database;
    let item = |key: &str| db.try_get_good(key, Mid).unwrap().0;
    let (plate, raw) = (item("argen_plate"), item("argen"));
    let world = &mut sim.context_mut().world;
    keep(world, Holder::State(0), plate, 3);
    keep(world, Holder::Crown(0), plate, 5);
    let t = world.get::<Treasure>();
    let [plate, raw] = [plate, raw].map(|item| t.items.binary_search(&item).unwrap());
    let loaded = reload(&sim).expect("loads");
    for sim in [&sim, &loaded] {
        let t = sim.world().get::<Treasure>();
        assert_eq!((t.state[plate], t.crown[plate]), (3, 5));
        let view = metals(sim.context());
        let units = |kind: u8| -> Vec<i64> {
            let rows = view.treasure.iter();
            rows.filter(|r| r.nation == 0 && r.holder_kind == kind)
                .map(|r| r.units)
                .collect()
        };
        assert_eq!((units(3), units(2)), (vec![3], vec![5]));
    }

    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let section = sections
        .iter_mut()
        .find(|s| s.key == "economy.treasure")
        .expect("the section");
    assert_eq!(section.version, 2);
    section.version = 1;
    let services = &sim.context().services;
    let old = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &write_save(&header, &sections),
    );
    assert!(old.is_err(), "version 1 has no stock of the state");
    for (i, units) in [(plate, -1), (raw, 1)] {
        let state = &mut sim.context_mut().world.get_mut::<Treasure>().state;
        let kept = std::mem::replace(&mut state[i], units);
        assert!(reload(&sim).is_err(), "{units} of item {i}");
        sim.context_mut().world.get_mut::<Treasure>().state[i] = kept;
    }
    assert!(reload(&sim).is_ok());
}

fn reload(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
}
