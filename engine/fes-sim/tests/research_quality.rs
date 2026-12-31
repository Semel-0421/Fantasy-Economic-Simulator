//! Quality belongs to the owner and trade (era R15 and R16).
use crate::common::eras::{build_with, db, price_by_grade, still_unlearned};
use crate::common::research::{Lab, ERAS, PLENTY};
use crate::common::{assert_conserved, saved_and_loaded};
use fes_sim::agents::groups::HABIT_FRUGAL;
use fes_sim::agents::research::{Aim, Project, QualityLevels, Research};
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::PlayerCommand;

fn start(trade: i32) -> PlayerCommand {
    PlayerCommand::StartResearch {
        slot: 0,
        aim: Aim::Quality(trade),
        years: 1,
    }
}

fn player() -> (Lab, i32, i32) {
    let mut lab = Lab {
        sim: build_with(ERAS, 42, &["research.points_a_week,12500"]),
    };
    let group = lab.players_company();
    let food = db(&lab.sim).category("food").unwrap();
    lab.put_up(group, 0, 1);
    lab.fund(group, PLENTY);
    (lab, group, food)
}

#[test]
fn points_become_a_level() {
    let (mut lab, g, t) = player();
    lab.run(&start(t));
    for n in [50, 100] {
        lab.week();
        assert_eq!(lab.research().quality.permille(g, t), n);
    }
    assert_eq!(lab.runs((g, 0)), None);
    assert!(lab.refuses(&start(t)));
    assert_conserved(&lab.sim, "paid for quality");
}

#[test]
fn the_limit_grows_with_the_trades_nodes() {
    let (mut lab, g, t) = player();
    let home = lab.nation_of(g);
    let food = lab.tech("food", 2);
    let other = db(&lab.sim).category("tools").unwrap();
    let limit = |lab: &Lab, trade| {
        QualityLevels::limit(
            &db(&lab.sim),
            &lab.sim.world().get::<Research>().tree,
            home,
            trade,
        )
    };
    assert_eq!(limit(&lab, t), 100);
    lab.finish(1 - home, food);
    assert_eq!(limit(&lab, t), 100);
    lab.finish(home, food);
    assert_eq!((limit(&lab, t), limit(&lab, other)), (200, 100));
    lab.run(&start(t));
    lab.weeks(4);
    assert_eq!(lab.research().quality.permille(g, t), 200);
    assert!(lab.runs((g, 0)).is_none());
}

#[test]
fn whoever_is_behind_learns_faster() {
    let mut lab = Lab::new();
    let owner = lab.owners(0)[0];
    let other = lab.owners(1)[0];
    let t = db(&lab.sim).category("food").unwrap();
    let food = lab.tech("food", 2);
    for nation in 0..2 {
        lab.finish(nation, food);
    }
    let slot = lab.put_up(owner, 0, 1);
    lab.fund(owner, PLENTY);
    for (best, own, expected) in [
        (0, 0, 100),
        (200, 0, 200),
        (200, 25_000, 150),
        (200, 49_999, 1),
    ] {
        let research = lab.research();
        research.houses.rows.get_mut(&slot).unwrap().project =
            Some(Project::new(Aim::Quality(t), 1));
        let q = &mut research.quality;
        q.points.clear();
        q.best[t as usize] = best;
        if best > 0 {
            q.points.insert((other, t), 50_000);
        }
        if own > 0 {
            q.points.insert((owner, t), own);
        }
        lab.week();
        assert_eq!(lab.research().quality.points[&(owner, t)] - own, expected);
    }
    assert!(lab.runs(slot).is_none());
}

#[test]
fn quality_draws_an_owner() {
    // 54 boards at a 100-coin spread, 100 permille higher for 52 weeks over five years.
    // At twice the cost the most it will pay for all the points is 70,200.
    for (pay, takes) in [(70_200, true), (70_201, false)] {
        let (mut sim, rows) = still_unlearned((1, 4), &["sawmill"]);
        price_by_grade(&mut sim);
        let mut lab = Lab { sim };
        let group = lab.owners(0)[0];
        let trade = db(&lab.sim).category("wood").unwrap();
        let ctx = lab.sim.context_mut();
        let rules = &mut std::sync::Arc::make_mut(&mut ctx.services.database)
            .config
            .research;
        rules.points_a_week = 25_000;
        rules.pay_a_week = pay;
        rules.right_years = 5;
        rules.least_return_permille = 2000;
        ctx.services
            .get_mut::<fes_sim::world::NodeSpecialties>()
            .count
            .fill(0);
        ctx.world.get_mut::<FacilityTable>().group[rows[0]] = group;
        ctx.world.get_mut::<GroupTable>().aid_habit[group as usize] = HABIT_FRUGAL;
        let key = lab.put_up(group, 0, 1);
        lab.fund(group, PLENTY);
        lab.set_turn(51 - group.rem_euclid(52));
        lab.week();
        assert_eq!(
            lab.runs(key).map(|p| p.aim),
            takes.then_some(Aim::Quality(trade))
        );
    }
}

#[test]
fn levels_come_back_from_a_save() {
    let (mut lab, g, t) = player();
    lab.run(&start(t));
    lab.week();
    assert_eq!(lab.research().quality.permille(g, t), 50);
    let mut copy = Lab {
        sim: saved_and_loaded(&lab.sim),
    };
    assert_eq!(copy.research().quality.best[t as usize], 50);
    lab.week();
    copy.week();
    assert_eq!(lab.research().quality, copy.research().quality);
}

#[test]
fn two_houses_cannot_spend_twice_to_reach_the_same_limit() {
    two_houses(1);
}

#[test]
fn both_houses_stop_when_the_second_reaches_the_limit() {
    two_houses(2);
}

fn two_houses(paid: i64) {
    let (mut lab, g, t) = player();
    lab.run(&start(t));
    if paid == 1 {
        lab.week();
    }
    let other = lab.put_up(g, 1, 1);
    lab.research().houses.rows.get_mut(&other).unwrap().project =
        Some(Project::new(Aim::Quality(t), 1));
    lab.fund(g, PLENTY);
    let group = fes_sim::stats::Account::Group(g);
    let before = lab.cash(group);
    lab.week();
    assert_eq!(before - lab.cash(group), 2 * 5_000 + paid * 20_000);
    assert_eq!(lab.research().quality.points[&(g, t)], 25_000);
    assert!(lab.runs((g, 0)).is_none() && lab.runs(other).is_none());
    assert_conserved(&lab.sim, "both houses paid upkeep");
}

#[test]
fn moving_home_changes_the_limit_but_keeps_earned_quality() {
    let (mut lab, g, t) = player();
    let home = lab.nation_of(g);
    let abroad = lab.owners(1 - home)[0];
    let node = &lab.sim.world().get::<GroupTable>().node;
    let (old, new) = (node[g as usize], node[abroad as usize]);
    lab.finish(1 - home, lab.tech("food", 2));
    lab.run(&start(t));
    lab.weeks(2);
    assert!(lab.refuses(&start(t)));
    lab.sim.context_mut().world.get_mut::<GroupTable>().node[g as usize] = new;
    lab.run(&start(t));
    lab.week();
    assert_eq!(lab.research().quality.permille(g, t), 150);
    lab.sim.context_mut().world.get_mut::<GroupTable>().node[g as usize] = old;
    let mut copy = Lab {
        sim: saved_and_loaded(&lab.sim),
    };
    copy.week();
    assert_eq!(copy.research().quality.permille(g, t), 150);
    assert!(copy.runs((g, 0)).is_none() && copy.refuses(&start(t)));
}

#[test]
fn the_last_week_gives_the_term_bonus_to_quality() {
    let (mut lab, g) = Lab::first();
    let trade = db(&lab.sim).category("food").unwrap();
    let h = lab.put_up(g, 0, 1);
    let mut project = Project::new(Aim::Quality(trade), 2);
    project.paid_weeks = 103;
    project.given = 10_300;
    lab.research().houses.rows.get_mut(&h).unwrap().project = Some(project);
    lab.research().quality.points.insert((g, trade), 10_300);
    lab.research().quality.best[trade as usize] = 41;
    lab.fund(g, PLENTY);
    lab.week();
    assert_eq!(lab.research().quality.points[&(g, trade)], 10_400 + 520);
    assert!(lab.runs(h).is_none());
}

#[test]
fn levels_reject_unknown_owners_trades_and_excess_points() {
    let (mut lab, g, t) = player();
    for (group, trade, points) in [
        (i32::MAX, t, 1),
        (g, i32::MAX, 1),
        (g, t, 0),
        (g, t, 25_001),
    ] {
        let q = &mut lab.research().quality;
        q.points.clear();
        q.points.insert((group, trade), points);
        let services = &lab.sim.context().services;
        let loaded = fes_sim::Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &lab.sim.save(),
        );
        assert!(loaded.is_err(), "{group} {trade} {points}");
    }
}

mod output {
    use crate::common::eras::{db, mid, price_by_grade, still_unlearned};
    use crate::common::research::owners;
    use fes_core::{Fx, GoodId, QualityGrade};
    use fes_sim::agents::groups::HABIT_CUSTOMARY;
    use fes_sim::agents::production::lines_of;
    use fes_sim::agents::research::Research;
    use fes_sim::agents::{
        DemandForecast, FacilityTable, GroupTable, InputStore, ProductionSystem,
    };
    use fes_sim::economy::{mining_rights::METAL_KEYS, MarketStore};
    use fes_sim::pipeline::System;
    use fes_sim::world::NodeSpecialties;
    use fes_sim::{SimClock, Simulation};

    fn workshop(last: u8, kind: &str) -> (Simulation, usize, i32) {
        let (mut sim, rows) = still_unlearned((1, last), &[kind]);
        let (f, group) = (rows[0], owners(&sim, 0)[0]);
        sim.context_mut().world.get_mut::<FacilityTable>().group[f] = group;
        sim.context_mut()
            .services
            .get_mut::<NodeSpecialties>()
            .count
            .fill(0);
        (sim, f, group)
    }

    fn level(sim: &mut Simulation, group: i32, trade: &str, points: i64) {
        let trade = db(sim).category(trade).unwrap();
        let quality = &mut sim.context_mut().world.get_mut::<Research>().quality;
        quality.points.insert((group, trade), points);
        quality.best[trade as usize] = 100;
    }

    fn stock(sim: &mut Simulation, f: usize, key: &str, grade: QualityGrade, units: i64) {
        let good = db(sim).try_get_good(key, grade).unwrap().0;
        let store = sim.context_mut().world.get_mut::<InputStore>();
        store.set_cap(f, good, units);
        assert_eq!(store.add(f, good, units), 0);
    }

    fn produce(sim: &mut Simulation, key: &str) -> [i64; 4] {
        sim.context_mut()
            .world
            .get_mut::<DemandForecast>()
            .produced
            .fill(0);
        ProductionSystem.execute(sim.context_mut()).unwrap();
        let base = mid(sim, key).base_index();
        let cells = &sim.world().get::<MarketStore>().cell_good;
        let mut grades = [0; 4];
        for (&good, &units) in cells
            .iter()
            .zip(&sim.world().get::<DemandForecast>().produced)
        {
            if GoodId(good).base_index() == base {
                grades[GoodId(good).grade() as usize] += units;
            }
        }
        grades
    }

    #[test]
    fn the_level_joins_specialty_and_aid() {
        let (mut sim, f, group) = workshop(4, "fishery");
        let fish = mid(&sim, "fish").base_index();
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        let node = table.node[f] as usize;
        table.efficiency[f] = 10 * Fx::ONE_RAW; // 80 fish x 10 x 1.25
        let tags = sim.context_mut().services.get_mut::<NodeSpecialties>();
        tags.start[node] = tags.base_good.len() as i32;
        tags.count[node] = 1;
        tags.base_good.push(fish);
        sim.context_mut().world.get_mut::<GroupTable>().aid_habit[group as usize] = HABIT_CUSTOMARY;
        stock(&mut sim, f, "hand_tools", QualityGrade::Mid, 10);
        level(&mut sim, group, "fish", 25_000);
        assert_eq!(produce(&mut sim, "fish"), [0, 500, 500, 0]);
    }

    #[test]
    fn poor_material_still_sets_the_limit() {
        let (mut sim, f, group) = workshop(4, "sawmill");
        level(&mut sim, group, "wood", 25_000);
        stock(&mut sim, f, "timber", QualityGrade::Low, 45);
        assert_eq!(produce(&mut sim, "lumber"), [54, 0, 0, 0]);
    }

    #[test]
    fn coin_metals_have_no_level() {
        let (mut sim, rows) = still_unlearned((1, 4), &["solith_mine", "argen_mine"]);
        sim.context_mut()
            .services
            .get_mut::<NodeSpecialties>()
            .count
            .fill(0);
        let lines = lines_of(sim.context());
        for (f, key) in rows.into_iter().zip(METAL_KEYS) {
            let k = lines.start[f + 1] - 1;
            assert_eq!(lines.good[k], mid(&sim, key).0);
            assert_eq!(lines.up_good[k], -1);
        }
    }

    #[test]
    fn a_sold_workshop_takes_the_level_of_its_new_owner() {
        let (mut sim, f, seller) = workshop(4, "sawmill");
        let buyer = owners(&sim, 0)[1];
        level(&mut sim, seller, "wood", 25_000);
        level(&mut sim, buyer, "wood", 12_500);
        price_by_grade(&mut sim);
        for (group, high) in [(seller, 5), (buyer, 2), (-1, 0)] {
            sim.context_mut().world.get_mut::<SimClock>().turn += 1;
            sim.context_mut().world.get_mut::<FacilityTable>().group[f] = group;
            stock(&mut sim, f, "timber", QualityGrade::High, 45);
            assert_eq!(produce(&mut sim, "lumber"), [0, 54 - high, high, 0]);
        }
    }

    #[test]
    fn no_level_no_change() {
        for last in [1, 4] {
            let (mut sim, f, _) = workshop(last, "sawmill");
            let lines = lines_of(sim.context());
            let k = lines.start[f + 1] - 1;
            assert_eq!(lines.up_good[k] >= 0, last > 1);
            stock(&mut sim, f, "timber", QualityGrade::High, 45);
            assert_eq!(produce(&mut sim, "lumber"), [0, 54, 0, 0]);
        }
    }
}

#[test]
fn specialty_does_not_make_coin_metal_quality_pay() {
    use crate::common::eras::mid;
    use fes_sim::agents::production::lines_of;
    use fes_sim::world::NodeSpecialties;

    let (mut sim, rows) = still_unlearned((1, 4), &["solith_mine", "argen_mine"]);
    price_by_grade(&mut sim);
    let mut lab = Lab { sim };
    let g = lab.owners(0)[0];
    for (f, metal) in rows.into_iter().zip(["solith", "argen"]) {
        let base = mid(&lab.sim, metal).base_index();
        let places = lab.sim.context().services.get::<NodeSpecialties>();
        let here = (0..places.count.len() as i32)
            .find(|&node| places.is_specialty(node, base))
            .unwrap();
        let table = lab.sim.context_mut().world.get_mut::<FacilityTable>();
        table.node[f] = here;
        table.group[f] = g;
        let lines = lines_of(lab.sim.context());
        let k = lines.start[f + 1] - 1;
        assert!(lines.specialty[k] != 0 && lines.up_cell[k] >= 0);
    }
    let ctx = lab.sim.context_mut();
    let rules = &mut std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .research;
    rules.points_a_week = 25_000;
    rules.pay_a_week = 1;
    ctx.world.get_mut::<GroupTable>().aid_habit[g as usize] = HABIT_FRUGAL;
    let house = lab.put_up(g, 0, 1);
    lab.fund(g, PLENTY);
    lab.set_turn(51 - g.rem_euclid(52));
    lab.week();
    assert!(
        lab.runs(house).is_none(),
        "a specialty can improve metal, quality research cannot"
    );
}
