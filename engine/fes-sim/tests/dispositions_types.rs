//! What kind of participant each row is: drawn once, saved, shown (dispositions design 7.1, 7.13).
use crate::common::{build_sample, sample_config};
use fes_data::database::GameDatabase;
use fes_data::DataError;
use fes_sim::agents::dispositions::{Dispositions, NO_TYPE};
use fes_sim::agents::groups::{
    KIND_CARRIER, KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_COMPANY_ESTATE, KIND_GUILD,
    KIND_POSTAL_BANK, KIND_TRADE_BANK, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use fes_sim::agents::{GroupTable, NobleState};
use fes_sim::views::{dispositions, GroupLine};
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

fn types(sim: &Simulation) -> &Dispositions {
    sim.world().get::<Dispositions>()
}

/// The first guild of the merchants (`crafts` false) or of a trade.
fn guild(sim: &Simulation, crafts: bool) -> i32 {
    let groups = sim.world().get::<GroupTable>();
    let of = |&g: &usize| groups.kind[g] == KIND_GUILD && (groups.category[g] >= 0) == crafts;
    (0..groups.count()).find(of).expect("a guild") as i32
}

fn load(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    let (db, map) = (&services.database, &services.map);
    Simulation::load((**db).clone(), (**map).clone(), &sim.save()).expect("load")
}

#[test]
fn shares_that_do_not_sum_to_1000_are_refused() {
    let error = GameDatabase::load(&sample_config(&["rule.improver_permille,500"])).err();
    let Some(DataError::Format(text)) = error else {
        panic!("not refused: {error:?}");
    };
    assert!(text.contains("rule.improver_permille"), "{text}");
}

#[test]
fn types_come_back_from_a_save_and_are_not_drawn_again() {
    let mut sim = build_sample(&[]);
    let guild = guild(&sim, false);
    let other = 1 - types(&sim).style(guild).unwrap();
    let world = &mut sim.context_mut().world;
    world.get_mut::<Dispositions>().set_style(guild, other);
    for _ in 0..6 {
        sim.step().unwrap();
    }
    let mut loaded = load(&sim);
    assert_eq!(types(&loaded), types(&sim));
    assert_eq!(types(&loaded).style(guild), Some(other));
    for sim in [&mut sim, &mut loaded] {
        sim.step().unwrap();
    }
    assert_eq!(types(&loaded).style(guild), Some(other));
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

#[test]
fn a_type_nobody_knows_is_refused_at_load() {
    let sim = build_sample(&[]);
    let services = &sim.context().services;
    let nodes = types(&sim).house.len();
    // The first household, house and ruler: each column starts with its length.
    for at in [4, 8 + nodes, 12 + 2 * nodes] {
        let (header, mut sections) = fes_save::read_save(&sim.save()).unwrap();
        let key = "agents.dispositions";
        let section = sections.iter_mut().find(|s| s.key == key).unwrap();
        assert!(section.bytes[at] < 3);
        section.bytes[at] = 3;
        let save = fes_save::write_save(&header, &sections);
        let (db, map) = (&services.database, &services.map);
        let loaded = Simulation::load((**db).clone(), (**map).clone(), &save);
        assert!(loaded.is_err(), "byte {at}");
    }
}

#[test]
fn every_kind_with_a_choice_is_drawn_within_its_types() {
    let sim = build_sample(&[]);
    let (groups, types) = (sim.world().get::<GroupTable>(), types(&sim));
    for (group, &kind) in groups.kind.iter().enumerate() {
        let style = types.style(group as i32);
        match kind {
            KIND_GUILD if groups.category[group] >= 0 => assert_eq!(style, None, "a craft guild"),
            KIND_WHOLESALER | KIND_GUILD => assert!(style.unwrap() < 2, "{kind}"),
            KIND_TRADE_BANK => assert!(style.unwrap() < 3),
            KIND_COMPANY | KIND_POSTAL_BANK => assert_eq!(style, None, "{kind}"),
            _ => {}
        }
    }
    let nodes = sim.context().services.get::<NodeTable>().count();
    assert_eq!(types.house.len(), nodes);
    let drawn = types.household.iter().chain(&types.house);
    assert!(drawn.chain(&types.ruling).all(|&kind| kind < 3));
}

#[test]
fn the_view_hides_styles_of_firms() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let seat = world.get::<GroupTable>().node[0];
    let firms = [KIND_CARRIER, KIND_TRADING_COMPANY];
    let firms = firms.map(|kind| world.get_mut::<GroupTable>().add(kind, seat, -1, 0, false));
    let dealer = world.get_mut::<GroupTable>().add_wholesaler(seat);
    sim.step().unwrap();
    let view = dispositions(sim.context());
    let line = |group: i32| view.groups.iter().find(|line| line.group == group);
    for firm in firms {
        assert!(types(&sim).style(firm).is_some(), "it has a style");
        assert_eq!(
            line(firm),
            Some(&GroupLine {
                group: firm,
                style: None
            })
        );
    }
    assert!(line(dealer).unwrap().style.is_some());
    let groups = sim.world().get::<GroupTable>();
    let bank = groups
        .kind
        .iter()
        .position(|&k| k == KIND_TRADE_BANK)
        .unwrap() as i32;
    for group in [bank, guild(&sim, false)] {
        assert!(line(group).unwrap().style.is_some(), "{group}");
    }
    assert_eq!(line(guild(&sim, true)), None, "a craft guild has no style");
    let company = groups.kind.iter().position(|&k| k == KIND_COMPANY).unwrap();
    assert_eq!(line(company as i32), None, "a company has no style to hide");
}

#[test]
fn a_firm_that_closes_takes_its_founders_style_with_it() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let seat = world.get::<GroupTable>().node[0];
    let groups = world.get_mut::<GroupTable>();
    let firm = groups.add(KIND_CARRIER, seat, -1, 0, false);
    world.get_mut::<Dispositions>().set_style(firm, 2);
    let line = |sim: &Simulation| {
        let view = dispositions(sim.context());
        view.groups.into_iter().find(|line| line.group == firm)
    };
    let hidden = GroupLine {
        group: firm,
        style: None,
    };
    assert_eq!(line(&sim), Some(hidden));
    for kind in [KIND_COMPANY_ESTATE, KIND_CLOSED_COMPANY] {
        let world = &mut sim.context_mut().world;
        world.get_mut::<GroupTable>().kind[firm as usize] = kind;
        assert_eq!(line(&sim), None, "{kind}");
        assert_eq!(types(&load(&sim)).style(firm), Some(2), "it still loads");
    }
}

#[test]
fn a_style_its_kind_does_not_have_is_refused_at_load() {
    let mut sim = build_sample(&[]);
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    groups.add_wholesaler(groups.node[0]);
    let kinds = groups.kind.clone();
    let row = |kind| kinds.iter().position(|&k| k == kind).unwrap() as i32;
    let guilds = [false, true].map(|crafts| guild(&sim, crafts));
    let services = std::sync::Arc::clone(&sim.context().services.database);
    let map = std::sync::Arc::clone(&sim.context().services.map);
    let loads = |sim: &Simulation| {
        Simulation::load((*services).clone(), (*map).clone(), &sim.save()).is_ok()
    };
    for (group, last) in [
        (row(KIND_WHOLESALER), 1),
        (guilds[0], 1),
        (guilds[1], NO_TYPE),
        (row(KIND_TRADE_BANK), 2),
        (row(KIND_COMPANY), NO_TYPE),
    ] {
        let own = types(&sim).style.clone();
        for (style, sound) in [(last, true), (2, last == 2), (0, last != NO_TYPE)] {
            let world = &mut sim.context_mut().world;
            world.get_mut::<Dispositions>().set_style(group, style);
            assert_eq!(loads(&sim), sound, "group {group}, style {style}");
        }
        sim.context_mut().world.get_mut::<Dispositions>().style = own;
    }
    let rows = kinds.len() as i32;
    let world = &mut sim.context_mut().world;
    world.get_mut::<Dispositions>().set_style(rows, NO_TYPE);
    assert!(!loads(&sim), "a type of no group");
}

#[test]
fn the_view_shows_each_house_once() {
    let sim = build_sample(&[]);
    let (nobles, types) = (sim.world().get::<NobleState>(), types(&sim));
    let view = dispositions(sim.context());
    for (city, &holder) in nobles.city_holder.iter().enumerate() {
        if holder >= 0 {
            let lines = view.houses.iter().filter(|line| line.node == holder);
            assert_eq!(lines.count(), 1, "the house of {city}");
            let own = view.houses.iter().any(|line| line.node == city as i32);
            assert_eq!(own, holder == city as i32, "a king's city has no house");
        }
    }
    for line in &view.houses {
        assert_eq!(line.investing, Some(types.house[line.node as usize]));
        assert_eq!(line.ruling, Some(types.ruling[line.node as usize]));
        assert_ne!(line.ruling, Some(NO_TYPE));
    }
}
