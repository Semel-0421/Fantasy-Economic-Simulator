//! A loss alone does not close a workshop. Only the ones left behind are marked (X1 to X4).
use crate::common::eras::{db, ERAS};
use crate::common::place::Place;
use fes_core::Fx;
use fes_sim::agents::eras::EraSystem;
use fes_sim::agents::facilities::{OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::orders::RecipePlan;
use fes_sim::agents::production::lines_of;
use fes_sim::agents::{DemandForecast, IncomeTaxState, NpcLoanTable};
use fes_sim::seasons::crops::{Closing, StandingCrops};
use fes_sim::System;

fn ready(span: (u8, u8), types: &[&str]) -> Place {
    let (sim, rows) = crate::common::eras::still_unlearned(span, types);
    let mut place = Place { sim, rows };
    if span.1 > 1 {
        crate::common::eras::know_all(&mut place.sim, 2);
    }
    place.settle();
    for f in place.rows.clone() {
        let table = place.table_mut();
        table.owner[f] = OWNER_NPC;
        table.group[f] = -1;
        table.loss_years[f] = 2;
    }
    IncomeTaxSystem.execute(place.sim.context_mut()).unwrap();
    place
}

fn bakeries(n: usize) -> Place {
    ready(ERAS, &vec!["bakery"; n])
}

fn demand(place: &mut Place, f: usize, used: i64) {
    let recipe = place.table().recipe_of(&db(&place.sim), f).index;
    let lines = lines_of(place.sim.context());
    let output = (lines.start[f]..lines.start[f + 1])
        .find(|&k| lines.is_input[k] == 0)
        .unwrap();
    let cell = lines.cell[output];
    assert!(cell >= 0);
    let plan = RecipePlan::new(Fx::ONE_RAW, Fx::from_permille(used).raw());
    place
        .sim
        .context_mut()
        .world
        .get_mut::<DemandForecast>()
        .by_recipe
        .insert((cell, recipe as u32), plan);
}

fn tax(place: &mut Place, turn: i32, losses: &[i64]) {
    place.set_turn(turn);
    for (&f, loss) in place.rows.iter().zip(losses) {
        let money = place.table().cash[f];
        let books = place.sim.context_mut().world.get_mut::<IncomeTaxState>();
        books.facility_start[f] = money + loss;
    }
    IncomeTaxSystem.execute(place.sim.context_mut()).unwrap();
}

fn closing(place: &Place, f: usize) -> Closing {
    place.sim.world().get::<StandingCrops>().closing(f)
}

fn tie(place: &mut Place, f: usize) {
    place
        .sim
        .context_mut()
        .world
        .get_mut::<NpcLoanTable>()
        .add(f as i32, 0, 1000, 100);
}

fn free(place: &mut Place, f: usize, turn: i32) {
    place.set_turn(turn);
    place
        .sim
        .context_mut()
        .world
        .get_mut::<NpcLoanTable>()
        .write_off(f as i32);
    EraSystem.execute(place.sim.context_mut()).unwrap();
}

#[test]
fn three_bad_years_alone_close_nobody() {
    let mut p = bakeries(1);
    let f = p.rows[0];
    p.table_mut().loss_years[f] = 9;
    p.table_mut().set_method(f, ERAS.1, -1);
    demand(&mut p, f, 1000);
    tax(&mut p, 52, &[100]);
    assert_eq!((p.table().loss_years[f], p.table().due[f]), (10, -1));
    assert_eq!(p.table().level[f], 1);
}

#[test]
fn an_older_way_than_half_of_its_trade_closes_it() {
    for (newer, closed) in [(1, false), (2, true)] {
        let mut p = bakeries(newer + 1);
        let f = p.rows[0];
        for i in 1..p.rows.len() {
            let other = p.rows[i];
            p.table_mut().set_method(other, 2, -1);
            p.table_mut().owner[other] = OWNER_PLAYER;
        }
        demand(&mut p, f, 1000);
        tax(&mut p, 52, &[100]);
        assert_eq!(p.table().level[f] == 0, closed);
    }
}

#[test]
fn a_farm_nobody_needs_closes() {
    for used in [299, 300] {
        let mut p = ready(ERAS, &["grain_farm"]);
        let f = p.rows[0];
        demand(&mut p, f, used);
        tax(&mut p, 52, &[100]);
        assert_eq!(p.table().level[f] == 0, used < 300, "use {used}");
    }
}

#[test]
fn one_a_place_and_the_greatest_loss_first() {
    let mut p = bakeries(3);
    let (first, second, last) = (p.rows[1], p.rows[2], p.rows[0]);
    demand(&mut p, first, 20);
    for (turn, row) in [(52, first), (104, second), (156, last)] {
        tax(&mut p, turn, &[10, 100, 100]);
        assert_eq!((p.table().due[row], p.table().closed[row]), (turn, turn));
        assert_eq!(p.table().repurposable[row], 0);
        assert_eq!(
            p.rows.iter().filter(|&&f| p.table().level[f] == 0).count(),
            turn as usize / 52
        );
    }
}

#[test]
fn a_long_wait_counts_from_its_closing() {
    let mut p = bakeries(2);
    let (a, b) = (p.rows[0], p.rows[1]);
    tie(&mut p, a);
    demand(&mut p, a, 10);
    tax(&mut p, 52, &[90, 10]);
    assert_eq!(closing(&p, a), Closing::WhenFree);
    assert!(!p.sim.world().get::<StandingCrops>().is_closing(a));
    tax(&mut p, 104, &[0, 10]);
    assert_eq!(p.table().due[b], -1);
    free(&mut p, a, 134);
    assert_eq!((p.table().due[a], p.table().closed[a]), (52, 134));
    tax(&mut p, 156, &[0, 10]);
    assert_eq!(p.table().due[b], -1);
    tax(&mut p, 208, &[0, 10]);
    assert_eq!(p.table().closed[b], 208);
}

#[test]
fn the_states_and_the_players_stay() {
    let mut p = ready(ERAS, &["bakery", "mine", "bakery"]);
    let (player, state, young) = (p.rows[0], p.rows[1], p.rows[2]);
    p.table_mut().owner[player] = OWNER_PLAYER;
    p.table_mut().loss_years[young] = 1;
    demand(&mut p, player, 0);
    demand(&mut p, state, 0);
    tax(&mut p, 52, &[100, 200, 10]);
    assert!(p
        .rows
        .iter()
        .all(|&f| p.table().due[f] == -1 && p.table().level[f] == 1));
}

#[test]
fn at_era_one_alone_nobody_is_left_behind() {
    let mut p = ready((1, 1), &["bakery"]);
    let f = p.rows[0];
    demand(&mut p, f, 0);
    tax(&mut p, 52, &[1000]);
    assert_eq!(p.table().due[f], -1);
    assert_eq!(p.table().level[f], 1);
}

#[test]
fn it_closes_in_the_week_of_the_tax() {
    let mut p = bakeries(1);
    let f = p.rows[0];
    demand(&mut p, f, 299);
    tax(&mut p, 52, &[100]);
    assert_eq!(p.table().cash[f], 0);
    assert_eq!(p.table().level[f], 0);
    assert_eq!((p.table().due[f], p.table().closed[f]), (52, 52));
    assert_eq!(p.table().repurposable[f], 0);
    let world = p.sim.world();
    let plot = world
        .get::<fes_sim::agents::LandState>()
        .closed
        .iter()
        .find(|p| p.facility == f as i32)
        .unwrap();
    assert_eq!(plot.owner, p.builders());
    assert_eq!(closing(&p, f), Closing::NotDue);
}

#[test]
fn a_due_workshop_comes_back_from_a_save() {
    let mut p = bakeries(1);
    let f = p.rows[0];
    p.table_mut().warehouse_claim_until[f] = 90;
    demand(&mut p, f, 0);
    tax(&mut p, 52, &[1]);
    let saved = crate::common::saved_and_loaded(&p.sim);
    p.sim = saved;
    assert_eq!(closing(&p, f), Closing::WhenFree);
    assert_eq!((p.table().due[f], p.table().closed[f]), (52, -1));
    p.table_mut().warehouse_claim_until[f] = -1;
    free(&mut p, f, 53);
    assert_eq!(p.table().closed[f], 53);
}

#[cfg(feature = "probe")]
#[test]
fn the_tax_takes_the_shares_of_the_week() {
    let mut p = bakeries(1);
    let f = p.rows[0];
    demand(&mut p, f, 0);
    p.set_turn(52);
    p.sim.step_clocked(&mut || 0.0).unwrap();
    let counters = p.sim.probe_counters();
    let builds = counters.iter().find(|row| row.0 == "method_shares.builds");
    assert_eq!(builds.unwrap().1, 1);
}

#[test]
fn a_type_without_a_newer_way_is_not_behind() {
    let mut p = ready(ERAS, &["bakery", "dairy", "dairy"]);
    let f = p.rows[0];
    let index = p.table().def_index[f] as usize;
    let other = p.table().def_index[p.rows[1]] as usize;
    let db = std::sync::Arc::make_mut(&mut p.sim.context_mut().services.database);
    db.facilities[index].methods.truncate(1);
    let trade = db.trade(&db.facilities[index]);
    assert!(trade.is_some());
    assert_eq!(trade, db.trade(&db.facilities[other]));
    for i in 1..3 {
        let f = p.rows[i];
        p.table_mut().set_method(f, 2, -1);
    }
    demand(&mut p, f, 1000);
    tax(&mut p, 52, &[10]);
    assert_eq!(p.table().due[f], -1);
}

#[test]
fn what_it_earned_since_the_new_year_is_taxed() {
    use fes_sim::stats::Account;
    let mut p = bakeries(1);
    let f = p.rows[0];
    tie(&mut p, f);
    demand(&mut p, f, 0);
    tax(&mut p, 52, &[1]);
    let money = p.table().cash[f];
    let profit = 100_000;
    p.table_mut().cash[f] += profit;
    let start = p.sim.world().journal.records().len();
    free(&mut p, f, 72);
    let due = db(&p.sim).config.tax_company.mul_int(profit);
    let payments = &p.sim.world().journal.records()[start..];
    let homes = payments.iter().filter(|r| {
        r.payer == Account::Facility(f as i32) && matches!(r.payee, Account::Households(_))
    });
    assert!(due > 0);
    assert_eq!(homes.map(|r| r.amount).sum::<i64>(), money + profit - due);
    assert_eq!(p.table().closed[f], 72);
}

#[test]
fn a_loan_makes_it_wait_and_it_takes_no_new_one() {
    use crate::common::eras::made;
    use fes_sim::agents::asset_prices::Refs;
    use fes_sim::agents::bank_npc::lend;
    use fes_sim::agents::ProductionSystem;
    use fes_sim::testing::run_alone;

    let mut p = bakeries(1);
    let f = p.rows[0];
    tie(&mut p, f);
    demand(&mut p, f, 0);
    tax(&mut p, 52, &[10]);
    assert_eq!(closing(&p, f), Closing::WhenFree);
    for key in ["flour", "produce"] {
        p.shelve(key, 100);
    }
    p.set_turn(53);
    run_alone(&mut ProductionSystem, p.sim.context_mut()).unwrap();
    assert!(
        made(&p.sim, ["bread"])[0] > 0,
        "a bakery works until it is free"
    );
    let ctx = p.sim.context_mut();
    let r = Refs::from(&ctx.services);
    let nation = r.banks.nation_of(
        r.nodes,
        ctx.world.get::<fes_sim::agents::FacilityTable>().node[f],
    );
    ctx.world.get_mut::<NpcLoanTable>().write_off(f as i32);
    assert_eq!(lend(&mut ctx.world, r, f as i32, nation, 100), 0);
    EraSystem.execute(ctx).unwrap();
    assert_eq!(p.table().closed[f], 53);
}

#[test]
fn a_sale_releases_the_place_and_retains_the_turn() {
    use fes_sim::agents::asset_prices::{asking_price, Refs};
    use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
    use fes_sim::agents::GroupTable;
    use fes_sim::commands::facility::BuyFacility;
    use fes_sim::Command;

    let mut p = bakeries(2);
    let (a, b) = (p.rows[0], p.rows[1]);
    let node = p.table().node[a];
    let groups = p.sim.context_mut().world.get_mut::<GroupTable>();
    let owner = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    p.table_mut().group[a] = owner;
    p.hand_over(a, 100_000_000);
    p.table_mut().owner[a] = OWNER_NPC;
    tie(&mut p, a);
    demand(&mut p, a, 1);
    tax(&mut p, 52, &[90, 10]);
    assert_eq!(closing(&p, a), Closing::WhenFree);
    let ctx = p.sim.context_mut();
    let price = asking_price(&ctx.world, Refs::from(&ctx.services), a);
    let command = BuyFacility {
        facility: a as i32,
        price,
        axis: 0,
    };
    assert_eq!(command.validate(ctx).reject(), None);
    command.apply(ctx);
    assert_eq!(closing(&p, a), Closing::NotDue);
    assert_eq!((p.table().due[a], p.table().closed[a]), (52, -1));
    tax(&mut p, 104, &[0, 10]);
    assert_eq!(p.table().closed[b], 104);
}
