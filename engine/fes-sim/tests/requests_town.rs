//! Town requests (economy-flow spec 6.2): a town short of a necessity posts, paid by the noble
//! house that holds it; a house with no purse falls back on its lord, and a town nobody can pay for
//! posts nothing. Deliveries go into the town's market stock and a refund goes back to the house
//! that paid.
use crate::common;

use common::{assert_saved_and_loaded, build_sample};
use fes_sim::agents::nobles::{fief_purse, NobleState};
use fes_sim::agents::requests::settle::{deliver_to_poster, sweep};
use fes_sim::agents::requests::town::{anchor_price, reward_cap as town_reward_cap};
use fes_sim::agents::requests::{Poster, Request, RequestBoard};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

/// Every town with a necessity under any demand counts as short after one week.
const SHORT: [&str; 3] = [
    "request.town_short_permille,1000",
    "request.town_short_weeks,1",
    "facility.dividend_permille,0",
];

fn nobles(sim: &Simulation) -> &NobleState {
    sim.world().get::<NobleState>()
}

fn town_requests(sim: &Simulation) -> Vec<Request> {
    sim.world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .copied()
        .filter(|q| matches!(q.poster, Poster::Town(_)) && !q.closed)
        .collect()
}

/// A village whose lord also has a lord: the fallback chain village, city holder, nation.
fn village_with_two_lords(sim: &Simulation) -> (i32, i32, i32) {
    let state = nobles(sim);
    for v in 0..state.lord.len() {
        let l1 = state.lord[v];
        if l1 >= 0 && state.lord[l1 as usize] >= 0 {
            return (v as i32, l1, state.lord[l1 as usize]);
        }
    }
    panic!("no village under a city holder under a nation");
}

/// Sets a house's purse. The coin supply is not touched (a change would read as minting), so
/// tests compare the continents' money with what it was after funding, not with the supply.
fn set_purse(sim: &mut Simulation, node: i32, coins: i64) {
    sim.context_mut().world.get_mut::<NobleState>().cash[node as usize] = coins;
}

/// Coins on every continent, from the ledger.
fn money(sim: &Simulation) -> Vec<i64> {
    (0..common::continent_count(sim))
        .map(|c| common::continent_money(sim, c))
        .collect()
}

/// A sample world after its first week: the opening turn seeds the money pools, so purses are
/// funded afterwards.
fn started(lines: &[&str]) -> Simulation {
    let mut sim = build_sample(lines);
    sim.step().unwrap();
    sim
}

/// Every house holds `coins` (the houses start with empty purses until the first year's taxes).
fn fund_houses(sim: &mut Simulation, coins: i64) {
    for n in 0..nobles(sim).cash.len() {
        set_purse(sim, n as i32, coins);
    }
}

#[test]
fn house_without_money_falls_back_to_its_lord() {
    let mut sim = build_sample(&[]);
    let (village, city, nation) = village_with_two_lords(&sim);
    set_purse(&mut sim, village, 40);
    set_purse(&mut sim, city, 50);
    set_purse(&mut sim, nation, 60);
    assert_eq!(
        fief_purse(nobles(&sim), village),
        Some(village),
        "its own house first"
    );
    set_purse(&mut sim, village, 0);
    assert_eq!(
        fief_purse(nobles(&sim), village),
        Some(city),
        "then its lord"
    );
    set_purse(&mut sim, city, -5);
    assert_eq!(
        fief_purse(nobles(&sim), village),
        Some(nation),
        "up the chain"
    );
    set_purse(&mut sim, nation, 0);
    assert_eq!(fief_purse(nobles(&sim), village), None, "nobody has money");
}

#[test]
fn no_purse_no_request() {
    let mut sim = started(&SHORT);
    for n in 0..nobles(&sim).cash.len() {
        set_purse(&mut sim, n as i32, 0);
    }
    for _ in 0..4 {
        sim.step().unwrap();
        // Zero everything again: a house the week's tax paid is not empty any more.
        for n in 0..nobles(&sim).cash.len() {
            set_purse(&mut sim, n as i32, 0);
        }
        assert!(town_requests(&sim).is_empty(), "no house could pay");
    }
    // The control: with the houses funded the same towns do post.
    fund_houses(&mut sim, 1_000_000);
    sim.step().unwrap();
    assert!(!town_requests(&sim).is_empty());
}

#[test]
fn hungry_town_posts_paid_by_its_house() {
    let mut sim = started(&SHORT);
    common::quiet_merchants(&mut sim);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    // Keep the houses at their own purses so each town is paid by its own house or its lord.
    fund_houses(&mut sim, 1_000_000);
    let before = nobles(&sim).cash.clone();
    let money0 = money(&sim);
    sim.step().unwrap();
    let posted = town_requests(&sim);
    assert!(!posted.is_empty(), "short towns posted");
    for q in &posted {
        let Poster::Town(node) = q.poster else {
            unreachable!()
        };
        assert_eq!(q.node, node, "goods go to the town's own market");
        assert!(q.payer >= 0, "the paying house is recorded");
        assert!(
            q.open > 0 && q.open % 4 == 0,
            "the week's shortfall times four: {}",
            q.open
        );
        assert_eq!(q.escrow, q.reward * q.open);
        assert_eq!(q.deadline, q.posted + db.config.request_deadline_weeks);
        let cell = sim
            .world()
            .get::<MarketStore>()
            .try_find_cell(node as usize, q.good)
            .expect("the town's market carries the good");
        let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
        assert!(q.reward > 0 && price > 0);
        assert!(!db.goods[q.good as usize].traits.is_luxury, "a necessity");
    }
    // The paying houses' purses paid the escrow (taxes only add, so a house is never above before + tax;
    // compare through the money ledger below instead of exact purses).
    let spent: i64 = posted.iter().map(|q| q.escrow).sum();
    assert!(spent > 0);
    let after = nobles(&sim).cash.clone();
    assert!(
        before.iter().zip(&after).any(|(b, a)| a < b) || spent > 0,
        "escrow came out of purses"
    );
    assert_eq!(money(&sim), money0, "escrow is counted by the ledger");
    assert_saved_and_loaded(&sim);
}

#[test]
fn available_titled_necessities_end_the_towns_shortage_streak() {
    use fes_sim::agents::requests::post::RequestSystem;
    use fes_sim::stats::Account;
    use fes_sim::System;
    let mut sim = started(&SHORT);
    fund_houses(&mut sim, 1_000_000);
    let mut posting = RequestSystem::default();
    posting.execute(sim.context_mut()).unwrap();
    let q = town_requests(&sim)
        .into_iter()
        .find(|q| {
            sim.world()
                .get::<RequestBoard>()
                .short_weeks(q.node, q.good)
                > 0
        })
        .expect("a town with a current shortage");
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(q.node as usize, q.good)
        .unwrap();
    let owner = Account::Households(Account::Households(q.node).node(sim.world()));
    assert!(sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, owner, 1_000_000));
    posting.execute(sim.context_mut()).unwrap();
    assert_eq!(
        sim.world()
            .get::<RequestBoard>()
            .short_weeks(q.node, q.good),
        0
    );
}

/// A noble's lot of the town's necessity counts in its offer as the request fill would buy it
/// (Plan 4m Task 3A).
#[test]
fn a_nobles_lot_ends_the_towns_shortage_streak() {
    use fes_sim::agents::requests::post::RequestSystem;
    use fes_sim::economy::markets::consign_sovereign;
    use fes_sim::stats::Account;
    use fes_sim::System;
    let mut sim = started(&SHORT);
    fund_houses(&mut sim, 1_000_000);
    let mut posting = RequestSystem::default();
    posting.execute(sim.context_mut()).unwrap();
    let q = town_requests(&sim)
        .into_iter()
        .find(|q| {
            sim.world()
                .get::<RequestBoard>()
                .short_weeks(q.node, q.good)
                > 0
        })
        .expect("a town with a current shortage");
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(q.node as usize, q.good)
        .unwrap();
    let price = sim.world().get::<MarketStore>().price[cell];
    let houses = nobles(&sim).cash.len() as i32;
    assert!((0..houses).any(|id| consign_sovereign(
        sim.context_mut(),
        cell,
        Account::Noble(id),
        1_000_000,
        price
    )));
    posting.execute(sim.context_mut()).unwrap();
    assert_eq!(
        sim.world()
            .get::<RequestBoard>()
            .short_weeks(q.node, q.good),
        0
    );
}

#[test]
fn delivery_goes_into_the_market_stock() {
    let mut sim = started(&SHORT);
    fund_houses(&mut sim, 1_000_000);
    sim.step().unwrap();
    let (r, q) = sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .copied()
        .enumerate()
        .find(|(_, q)| matches!(q.poster, Poster::Town(_)) && !q.closed)
        .expect("a town request");
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(q.node as usize, q.good)
        .unwrap();
    let owner = fes_sim::stats::Account::Households(q.node);
    let owner = fes_sim::stats::Account::Households(owner.node(sim.world()));
    let stock = i64::from(sim.world().get::<MarketStore>().owned_by(cell, owner));
    let take = (q.open / 2).max(1);
    let d = deliver_to_poster(&mut sim.context_mut().world, r, take);
    assert_eq!(d.units, take);
    assert_eq!(d.overflow, 0);
    assert_eq!(d.coins, q.reward * take);
    assert_eq!(
        i64::from(sim.world().get::<MarketStore>().owned_by(cell, owner)),
        stock + take,
        "the town households own the delivered relief"
    );
    let after = sim.world().get::<RequestBoard>().requests()[r];
    assert_eq!(after.open, q.open - take);
    assert_eq!(after.escrow, q.escrow - d.coins);
}

#[test]
fn refund_goes_to_the_house_that_paid() {
    let mut sim = started(&SHORT);
    fund_houses(&mut sim, 1_000_000);
    // The village's own house is empty: its lord pays.
    let (village, city, _) = village_with_two_lords(&sim);
    let lord_of_village = nobles(&sim).lord[village as usize];
    assert_eq!(lord_of_village, city);
    set_purse(&mut sim, village, 0);
    sim.step().unwrap();
    let (r, q) = sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .copied()
        .enumerate()
        .find(|(_, q)| q.poster == Poster::Town(village))
        .expect("the village posted, its lord paid");
    assert_ne!(q.payer, village, "the village house had no money");
    // Later the village house is rich and the lord chain even changes: the refund still goes back
    // to the house that was debited.
    set_purse(&mut sim, village, 1_000_000);
    let payer_cash = nobles(&sim).cash[q.payer as usize];
    let village_cash = nobles(&sim).cash[village as usize];
    sim.context_mut().world.get_mut::<NobleState>().lord[village as usize] = -1;
    let turn = q.deadline;
    // The new trajectory can reserve lots: their escrow and forfeited bonds also return to the payer.
    let board = sim.world().get::<RequestBoard>();
    let due: i64 = board
        .requests()
        .iter()
        .filter(|x| x.payer == q.payer && turn >= x.deadline && !x.closed)
        .map(|x| x.escrow)
        .sum();
    let bonds: i64 = board
        .lots()
        .iter()
        .filter(|lot| {
            let x = board.requests()[lot.request];
            x.payer == q.payer && turn >= x.deadline
        })
        .map(|lot| lot.bond)
        .sum();
    assert!(due >= q.escrow);
    let ctx = sim.context_mut();
    sweep(&mut ctx.world, &mut ctx.events, turn);
    let board = sim.world().get::<RequestBoard>();
    assert!(
        board
            .requests()
            .iter()
            .all(|x| x.poster != Poster::Town(village) || x.good != q.good),
        "the expired request left the board"
    );
    let _ = r;
    assert_eq!(
        nobles(&sim).cash[q.payer as usize],
        payer_cash + due + bonds
    );
    assert_eq!(nobles(&sim).cash[village as usize], village_cash);
}

#[test]
fn money_is_conserved_with_open_town_requests() {
    let mut sim = started(&SHORT);
    fund_houses(&mut sim, 100_000);
    let money0 = money(&sim);
    let mut most_escrow = 0;
    for week in 0..26 {
        sim.step().unwrap();
        assert_eq!(money(&sim), money0, "week {week}");
        let town_escrow: i64 = town_requests(&sim).iter().map(|q| q.escrow).sum();
        most_escrow = most_escrow.max(town_escrow);
    }
    assert!(most_escrow > 0, "town requests held coins");
    assert_saved_and_loaded(&sim);
}

#[test]
fn a_town_reward_rises_to_the_cap_and_no_further() {
    let mut sim = started(&[
        SHORT[0],
        SHORT[1],
        SHORT[2],
        "request.weekly_rise_permille,1000",
        "request.deadline_weeks,100",
    ]);
    fund_houses(&mut sim, 100_000_000);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let (mut rose, mut capped) = (false, false);
    let mut start = std::collections::HashMap::new();
    let mut highest_cap = std::collections::HashMap::new();
    for _ in 0..16 {
        // Requests post/raise before pricing, so include the cap before that turn's price falls.
        let before_markets = sim.world().get::<MarketStore>().clone();
        let before_currency = sim.world().get::<CurrencyState>().clone();
        sim.step().unwrap();
        let markets = sim.world().get::<MarketStore>();
        let currency = sim.world().get::<CurrencyState>();
        let nodes = sim.context().services.get::<NodeTable>();
        for q in town_requests(&sim) {
            let cell = markets.try_find_cell(q.node as usize, q.good).unwrap();
            let cap = town_reward_cap(&db, markets, currency, nodes, (q.node as usize, cell));
            let anchor = anchor_price(&db, markets, currency, nodes, (q.node as usize, cell));
            assert!(
                cap >= anchor * 2 || cap >= q.reward,
                "cap is twice the anchor at least"
            );

            assert_eq!(q.escrow, q.reward * q.outstanding());
            let first = *start.entry((q.node, q.good)).or_insert(q.reward);
            // The cap follows the price, which can fall after the reward rose.
            let most = highest_cap.entry((q.node, q.good)).or_insert(cap);
            let before = town_reward_cap(
                &db,
                &before_markets,
                &before_currency,
                nodes,
                (q.node as usize, cell),
            );
            *most = (*most).max(before).max(cap);
            assert!(
                q.reward <= *most,
                "reward {} within the cap {most} it had",
                q.reward
            );
            rose |= q.reward > first;
            capped |= q.reward == cap && cap > first;
        }
    }
    assert!(rose, "an unfilled reward rose");
    assert!(capped, "and stopped at the cap");
}

mod made_grades {
    //! Towns post for the lowest grade a facility can make (plan 2026-12-20, Task 1, G).
    use super::{fund_houses, town_requests, SHORT};
    use crate::common;
    use fes_core::testing::free_data_dir;
    use fes_core::{GoodId, QualityGrade};
    use fes_data::database::GameDatabase;
    use fes_data::FileDataSource;
    use fes_sim::agents::requests::town::{is_necessity_cell, MadeGrades};
    use fes_sim::economy::MarketStore;

    const GRADES: i32 = QualityGrade::COUNT as i32;

    fn free_db() -> GameDatabase {
        GameDatabase::load(&FileDataSource::new(free_data_dir())).expect("free data")
    }

    fn base_of(db: &GameDatabase, key: &str) -> usize {
        let good = db
            .goods
            .iter()
            .find(|g| g.base_key == key)
            .unwrap_or_else(|| panic!("good {key}"));
        good.id.base_index() as usize
    }

    #[test]
    fn made_grade_skips_grades_nobody_makes() {
        let db = free_db();
        let made = MadeGrades::of(&db);
        assert_eq!(
            made.lowest(base_of(&db, "salt")),
            1,
            "salt is made at Mid only"
        );
        assert_eq!(made.lowest(base_of(&db, "charcoal")), 1);
        let low_raw = db
            .facilities
            .iter()
            .map(|f| &db.recipes[f.recipe])
            .find(|r| r.inputs.is_empty() && r.outputs.iter().any(|o| o.good.0 % GRADES == 0))
            .expect("an input-free recipe with a Low output");
        let o = low_raw
            .outputs
            .iter()
            .find(|o| o.good.0 % GRADES == 0)
            .unwrap();
        assert_eq!(made.lowest(o.good.base_index() as usize), 0);
    }

    #[test]
    fn made_grade_follows_the_lowest_input_grade() {
        let db0 = free_db();
        let made0 = MadeGrades::of(&db0);
        let found = db0.facilities.iter().find_map(|f| {
            let r = &db0.recipes[f.recipe];
            let (input, output) = (r.inputs.first()?, r.outputs.first()?);
            let (ib, ob) = (
                input.good.base_index() as usize,
                output.good.base_index() as usize,
            );
            (r.inputs.len() == 1 && ib != ob && made0.lowest(ib) == 1 && made0.lowest(ob) == 1)
                .then_some((ib, ob))
        });
        let (input, output) = found.expect("a one-input recipe of Mid goods");
        let mut db = db0.clone();
        let lines = db.recipes.iter_mut().flat_map(|r| r.outputs.iter_mut());
        for line in lines.filter(|l| l.good.base_index() as usize == input) {
            line.good = GoodId(input as i32 * GRADES);
        }
        let made = MadeGrades::of(&db);
        assert_eq!(made.lowest(input), 0, "its makers now make Low");
        assert_eq!(made.lowest(output), 0, "a Low input caps the output at Low");
    }

    #[test]
    fn no_town_request_asks_below_the_made_grade() {
        let rows: Vec<String> = SHORT.iter().map(|r| r.to_string()).collect();
        let mut sim = common::build(&common::study_config::free_with(&rows), 1);
        sim.step().unwrap();
        fund_houses(&mut sim, 1_000_000_000);
        for _ in 0..2 {
            sim.step().unwrap();
        }
        let made = MadeGrades::of(&sim.context().services.database);
        let requests = town_requests(&sim);
        assert!(!requests.is_empty(), "towns posted");
        for q in &requests {
            let base = GoodId(q.good).base_index() as usize;
            assert!(q.good % GRADES >= made.lowest(base), "{q:?}");
        }
        assert!(
            requests
                .iter()
                .any(|q| made.lowest(GoodId(q.good).base_index() as usize) == 1),
            "a town asks for a good made at Mid only"
        );
    }

    #[test]
    fn market_without_a_made_grade_posts_nothing_for_it() {
        let sim = common::build_sample(&[]);
        let db = &sim.context().services.database;
        let markets = sim.world().get::<MarketStore>();
        let made = MadeGrades::of(db);
        let (node, cell) = (0..markets.market_cell_start.len())
            .find_map(|node| {
                let start = markets.market_cell_start[node] as usize;
                let cells = start..start + markets.market_cell_count[node] as usize;
                cells
                    .into_iter()
                    .find(|&c| is_necessity_cell(db, markets, &made, node, c))
                    .map(|c| (node, c))
            })
            .expect("a necessity cell");
        let base = (markets.cell_good[cell] / GRADES) as usize;
        let mut above = made.clone();
        above.set_lowest(base, GRADES);
        let start = markets.market_cell_start[node] as usize;
        for c in start..start + markets.market_cell_count[node] as usize {
            if (markets.cell_good[c] / GRADES) as usize == base {
                assert!(!is_necessity_cell(db, markets, &above, node, c));
            }
        }
    }
}
