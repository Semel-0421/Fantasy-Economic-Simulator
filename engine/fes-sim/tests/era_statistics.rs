//! Statistics at the change of year, in the player's coin or the coin of the nation.
use crate::common::eras::{db, still_place};
use crate::common::research::{grant, Lab};
use fes_sim::agents::eras::{EraSystem, TradeState};
use fes_sim::agents::investment::output_scale;
use fes_sim::agents::research::Giver;
use fes_sim::agents::FacilityTable;
use fes_sim::views::research_view;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Simulation, System};

pub(super) fn next_year(sim: &mut Simulation) -> &TradeState {
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = (ctx.clock().year() + 1) * 52;
    EraSystem.execute(ctx).unwrap();
    ctx.world.get::<TradeState>()
}

fn nation(sim: &Simulation, f: usize) -> i32 {
    let services = &sim.context().services;
    let place = sim.world().get::<FacilityTable>().node[f];
    services
        .get::<NodeBanks>()
        .nation_of(services.get::<NodeTable>(), place)
}

#[test]
fn the_curve_counts_workshops_and_output() {
    let (mut sim, rows) = still_place(&["bakery"; 4]);
    let owner = nation(&sim, rows[0]);
    let db = db(&sim);
    let t = sim.context_mut().world.get_mut::<FacilityTable>();
    let def = &db.facilities[t.def_index[rows[0]] as usize];
    for &f in &rows[..3] {
        t.set_method(f, 2, 0);
    }
    let value = |era| {
        db.recipes[def.method(era).recipe]
            .outputs
            .iter()
            .map(|l| i64::from(l.quantity) * i64::from(db.good(l.good).base_price))
            .sum::<i64>()
    };
    let (old, new) = (value(1), 3 * value(2));
    let trade = next_year(&mut sim);
    let row = trade
        .curve
        .iter()
        .find(|r| r.nation == owner && r.method == 2)
        .unwrap();
    assert_eq!((row.year, row.workshops_permille), (1, 750));
    assert_eq!(i64::from(row.output_permille), new * 1000 / (old + new));
}

#[test]
fn the_view_shows_bar_givers_and_right() {
    let (mut lab, tech) = Lab::at_food();
    let company = lab.players_company();
    let nation = lab.nation_of(company);

    let giver = Giver::Group(company);
    lab.research().tree.give(nation, tech, giver, 17);
    let find = |sim: &Simulation| {
        research_view(sim.context())
            .techs
            .into_iter()
            .find(|t| t.tech == tech)
            .unwrap()
    };
    let line = find(&lab.sim);
    assert!(line.open && line.of > line.points);
    assert_eq!((line.points, line.givers), (17, vec![(giver, 17)]));
    assert!(!line.opens.is_empty());
    grant(&mut lab.sim, (nation, tech), (giver, true), &[]);
    let line = find(&lab.sim);
    assert!(!line.open);
    assert_eq!(line.right.unwrap().holder, giver);
}

#[test]
fn average_quality_is_weighted_by_output() {
    let (sim, rows) = still_place(&["bakery"; 2]);
    let mut lab = Lab { sim };
    let db = db(&lab.sim);
    let here = nation(&lab.sim, rows[0]);
    let trade = db.category("food").unwrap();
    let owners = lab.owners(here);
    let t = lab.sim.context_mut().world.get_mut::<FacilityTable>();
    for (i, &f) in rows.iter().enumerate() {
        t.level[f] = i as i32 + 1;
        t.group[f] = owners[i];
    }
    let rules = &db.config.research;
    lab.research()
        .quality
        .points
        .insert((owners[1], trade), rules.quality_points);
    let view = research_view(lab.sim.context());
    let row = view
        .nations
        .iter()
        .find(|r| r.nation == here && r.trade == trade)
        .unwrap();
    let [a, b] = [1, 2].map(|level| output_scale(level, &db.config).raw());
    assert_eq!(row.permille, rules.quality_step_permille * b / (a + b));
}
