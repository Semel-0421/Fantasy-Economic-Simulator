//! The read-only views the web panels need beyond the player's position: the shares listed at the
//! bank the player stands in (exchange panel) and the merchant caravans on the road (map).
use crate::common;

use common::build_sample;
use common::seasons::Farmland;
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::AgentTable;
use fes_sim::clock::WEEKS_PER_YEAR;
use fes_sim::commands::securities::BuyShare;
use fes_sim::seasons::calendar::Calendar;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{views, Command, CommandResult, Simulation};

fn listed_facility(sim: &Simulation) -> (usize, i32) {
    let ctx = sim.context();
    let t = ctx.world.get::<FacilityTable>();
    let n = ctx.services.get::<NodeTable>();
    let b = ctx.services.get::<NodeBanks>();
    let db = &ctx.services.database;
    let f = (0..t.count())
        .find(|&f| {
            t.owner[f] == OWNER_NPC
                && t.group[f] >= 0
                && t.level[f] > 0
                && !db.facilities[t.def_index[f] as usize].state_owned
                && b.nation_of(n, t.node[f]) >= 0
        })
        .expect("a listed facility");
    let nation = b.nation_of(n, t.node[f]);
    let branch = (0..n.count() as i32)
        .find(|&x| b.branch_nation(n, x) == nation)
        .expect("a branch");
    (f, branch)
}

#[test]
fn the_exchange_lists_what_buy_share_accepts_at_the_players_bank() {
    let mut sim = build_sample(&[]);
    let (f, branch) = listed_facility(&sim);
    sim.context_mut().world.get_mut::<PlayerState>().node = branch;
    let list = views::exchange(sim.context());
    let row = list
        .iter()
        .find(|r| r.facility == f as i32)
        .expect("listed here");
    assert_eq!(0, row.held);
    assert!(row.price > 0 && row.room > 0 && !row.name.is_empty());
    // Every listed row is one a BuyShare of one share would pass on the exchange rules.
    for r in &list {
        let buy = BuyShare {
            facility: r.facility,
            count: 1,
        };
        if let CommandResult::Error(e) = buy.validate(sim.context()) {
            assert!(
                e == "Not enough cash." || e == "The group keeps control of it.",
                "{e}"
            );
        }
    }
    // On the road nothing is listed.
    sim.context_mut()
        .world
        .get_mut::<PlayerState>()
        .travel_destination = branch;
    assert!(views::exchange(sim.context()).is_empty());
}

#[test]
fn caravans_are_the_merchants_on_the_road() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        sim.step().expect("a week");
    }
    let caravans = views::caravans(sim.context());
    let agents = sim.world().get::<AgentTable>();
    let travelling: Vec<_> = (0..agents.count())
        .filter(|&a| agents.destination[a] >= 0)
        .collect();
    assert_eq!(travelling.len(), caravans.len());
    assert!(!caravans.is_empty(), "some merchants travel by week 3");
    for (c, &a) in caravans.iter().zip(&travelling) {
        assert_eq!(
            (
                agents.node[a],
                agents.destination[a],
                agents.arrival_turn[a]
            ),
            (c.from, c.to, c.arrival_turn)
        );
    }
}

fn villages(sim: &Simulation) -> std::ops::Range<i32> {
    0..sim.context().services.get::<NodeTable>().count() as i32
}

#[test]
fn the_calendar_view_shows_every_season_of_the_place() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        let ctx = sim.context();
        let calendar = ctx.services.get::<Calendar>();
        let turn = ctx.turn();
        for node in villages(&sim) {
            let rows = views::calendar_view(ctx, node);
            let goods: Vec<i32> = rows.iter().map(|row| row.good).collect();
            assert_eq!(goods, calendar.goods());
            for row in rows {
                let harvest = calendar.harvest(node, row.good, turn).unwrap();
                assert_eq!(row.length, harvest.length);
                assert!((0..WEEKS_PER_YEAR).contains(&row.start_week));
                let moved = harvest.start_turn - harvest.shift - row.start_week;
                assert_eq!(
                    moved % WEEKS_PER_YEAR,
                    0,
                    "the usual start, not this year's"
                );
                assert_eq!(
                    Some(row.weeks_to_start),
                    calendar.weeks_to_next_start(node, row.good, turn)
                );
                let running = calendar.week_in_season(node, row.good, turn).is_some();
                assert_eq!(row.in_season, running);
            }
        }
        sim.step().expect("step");
    }
    assert!(views::calendar_view(sim.context(), -1).is_empty());
}

#[test]
fn the_forecast_view_survives_a_reload() {
    let sim = build_sample(&[]);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).expect("load");
    for node in villages(&sim) {
        let rows = views::forecast_view(sim.context(), node);
        assert_eq!(rows, views::forecast_view(loaded.context(), node));
        for row in rows {
            assert!((-2..=2).contains(&row.shift) && !(row.drought && row.bumper));
        }
    }
    assert!(views::forecast_view(sim.context(), -1).is_empty());
}

#[test]
fn the_crop_view_shows_the_players_own_fields() {
    let mut land = Farmland::new("grain_farm");
    let farm = land.farms[0];
    let view = |land: &Farmland| views::crop_view(land.sim.context(), farm as i32);
    assert!(view(&land).is_empty(), "another owner's field");
    land.table().owner[farm] = OWNER_PLAYER;
    land.until_mid_season(farm);
    let rows = view(&land);
    let lines = land.crops().lines(farm);
    assert!(!rows.is_empty());
    assert_eq!(rows.len(), lines.len());
    for (row, line) in rows.iter().zip(lines) {
        assert_eq!(
            GoodId::from(row.good, QualityGrade::from_u8(row.grade).unwrap()).0,
            line.good
        );
        assert_eq!(
            (row.growing, row.target, row.released),
            (line.growing, line.target, line.taken)
        );
    }
    assert!(rows
        .iter()
        .any(|row| 0 < row.released && row.released < row.target));
    assert!(rows.iter().all(|row| row.growing.max(row.target) < 1 << 53));
    assert!(views::crop_view(land.sim.context(), -1).is_empty());
    assert!(views::crop_view(land.sim.context(), i32::MAX).is_empty());
}
