//! The book of founded companies: what it keeps and what it refuses (founding design NC2, NC12).
use crate::common::companies::{families, merchants, plant, Plant};
use crate::common::{assert_saved_and_loaded, build_sample, saved_and_loaded};
use fes_save::{read_save, write_save};
use fes_sim::agents::companies::{Companies, Company, CompanyKind, CompanyState};
use fes_sim::agents::groups::{
    KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_COMPANY_ESTATE, KIND_GUILD, KIND_MERCHANT_ESTATE,
    KIND_POSTAL_BANK, KIND_STOPPED_COMPANY, KIND_TRADING_COMPANY,
};
use fes_sim::agents::intermediation::partnership::{Liability, StakeForm};
use fes_sim::agents::{AgentTable, GroupTable};
use fes_sim::stats::Account;
use fes_sim::testing::companies::{entry_mut, set_state};
use fes_sim::testing::{is_dormant, lay_to_rest};
use fes_sim::{SimError, Simulation};
use CompanyKind::{General, JointStock, LimitedCompany};
use CompanyState::{Bankrupt, Open, WindingUp};
use Liability::{Limited, Unlimited};

/// A company of two families, a merchant and a house.
fn of_four(sim: &mut Simulation) -> i32 {
    let [first, second] = [0, 1].map(|at| Account::Group(families(sim).nth(at).unwrap()));
    let merchant = Account::Merchant(merchants(sim).next().unwrap());
    let node = sim.world().get::<GroupTable>().node[families(sim).next().unwrap() as usize];
    let members = vec![
        (second, 300, Unlimited),
        (merchant, 200, Unlimited),
        (Account::Noble(node), 400, Limited),
        (first, 100, Limited),
    ];
    let company = Plant {
        members,
        ..Plant::default()
    };
    plant(sim, node, company)
}

fn load(sim: &Simulation) -> Result<Simulation, SimError> {
    let services = &sim.context().services;
    let (database, map) = (&services.database, &services.map);
    Simulation::load((**database).clone(), (**map).clone(), &sim.save())
}

#[test]
fn a_book_comes_back_from_a_save_as_it_was() {
    let mut sim = build_sample(&[]);
    let four = of_four(&mut sim);
    let seat = sim.world().get::<GroupTable>().node[four as usize];
    for (state, since) in [(WindingUp, 0), (Bankrupt, 0)] {
        let group = plant(&mut sim, seat, Plant::default());
        set_state(&mut sim.context_mut().world, group, state, since);
    }
    entry_mut(&mut sim.context_mut().world, four).behind = true;
    let book = sim.world().get::<Companies>().clone();
    let states = book.iter().map(|(_, company)| company.state);
    assert_eq!(states.collect::<Vec<_>>(), [Open, WindingUp, Bankrupt]);
    assert_eq!(saved_and_loaded(&sim).world().get::<Companies>(), &book);
    assert_saved_and_loaded(&sim);
    let holders = book.get(four).unwrap().members.iter();
    assert!(holders
        .clone()
        .all(|own| book.stake_of(own.holder) == Some(four)));
    assert_eq!(book.stake_of(Account::Merchant(i32::MAX)), None);
}

/// A change to the entry of a sound company, and what is wrong with it then.
type Fault = (&'static str, fn(&mut Company));

const FAULTS: &[Fault] = &[
    ("stopped in the book only", |c| {
        (c.state, c.since) = (WindingUp, 0)
    }),
    ("open, but stopped in a week", |c| c.since = 0),
    ("nobody there", |c| {
        c.members[0].holder = Account::Group(i32::MAX)
    }),
    ("no such merchant", |c| {
        c.members[1].holder = Account::Merchant(i32::MAX)
    }),
    ("no such house", |c| {
        c.members[2].holder = Account::Noble(i32::MAX)
    }),
    ("no merchant, house or family", |c| {
        c.members[0].holder = Account::Households(0)
    }),
    ("one of them twice", |c| {
        c.members[3].holder = c.members[0].holder
    }),
    ("a stake under zero", |c| c.members[0].stake = -1),
    ("a base under zero", |c| c.members[0].base = -1),
    ("a house that answers", |c| {
        c.members[2].liability = Unlimited
    }),
    ("a limited company that answers", |c| {
        c.kind = LimitedCompany
    }),
    ("shares of members", |c| c.shares = 1_000),
    ("traded stakes of members", |c| c.form = StakeForm::Traded),
    ("a closed joint-stock company", |c| {
        c.members.clear();
        (c.kind, c.shares) = (JointStock, 1_000);
    }),
    ("a joint-stock company before there are shares", |c| {
        c.members.clear();
        (c.kind, c.form, c.shares) = (JointStock, StakeForm::Traded, 1_000);
    }),
];

fn refused(sim: &Simulation, what: &str) {
    match load(sim) {
        Err(SimError::Invalid(message)) => {
            assert!(message.contains("book of a founded"), "{message}")
        }
        Err(other) => panic!("{what}: refused for another reason: {other:?}"),
        Ok(_) => panic!("{what}: loaded"),
    }
}

#[test]
fn a_stopped_company_without_its_week_is_refused() {
    for state in [WindingUp, Bankrupt] {
        let mut sim = build_sample(&[]);
        let group = plant(&mut sim, 0, Plant::default());
        set_state(&mut sim.context_mut().world, group, state, 0);
        assert!(load(&sim).is_ok());
        set_state(&mut sim.context_mut().world, group, state, -1);
        refused(&sim, "stopped in no week");
    }
}

/// Of the groups only a family of an NPC and an estate hold a stake.
#[test]
fn a_member_that_founds_nothing_is_refused() {
    let mut sim = build_sample(&[]);
    let group = of_four(&mut sim);
    let book = sim.world().get::<Companies>().get(group).unwrap();
    let Account::Group(family) = book.members[3].holder else {
        panic!("a family last");
    };
    let row = family as usize;
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let kind = groups.kind[row];
    for other in [
        KIND_COMPANY,
        KIND_GUILD,
        KIND_CLOSED_COMPANY,
        KIND_COMPANY_ESTATE,
        KIND_POSTAL_BANK,
        KIND_TRADING_COMPANY,
    ] {
        sim.context_mut().world.get_mut::<GroupTable>().kind[row] = other;
        refused(&sim, &format!("a group of kind {other}"));
    }
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    (groups.kind[row], groups.is_player[row]) = (kind, 1);
    refused(&sim, "the family of the player");
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    (groups.kind[row], groups.is_player[row]) = (KIND_MERCHANT_ESTATE, 0);
    assert!(load(&sim).is_ok(), "an estate");
}

/// An estate may have two: the merchant founds again after its bankruptcy and can fail again.
#[test]
fn a_purse_in_two_companies_is_refused_but_not_an_estate() {
    let mut sim = build_sample(&[]);
    let first = of_four(&mut sim);
    let holders = sim.world().get::<Companies>().get(first).unwrap();
    let holders = holders.members.clone().into_iter().map(|own| own.holder);
    for holder in holders.collect::<Vec<_>>() {
        let members = vec![(holder, 100, Limited)];
        let company = Plant {
            members,
            ..Plant::default()
        };
        let second = plant(&mut sim, 0, company);
        refused(&sim, &format!("{holder:?} in two"));
        entry_mut(&mut sim.context_mut().world, second)
            .members
            .clear();
        assert!(load(&sim).is_ok());
    }
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    let estate = groups.add(KIND_MERCHANT_ESTATE, 0, -1, 0, false);
    for _ in 0..2 {
        let members = vec![(Account::Group(estate), 100, Limited)];
        let company = Plant {
            members,
            ..Plant::default()
        };
        plant(&mut sim, 0, company);
    }
    assert!(load(&sim).is_ok());
}

#[test]
fn a_bad_book_is_refused() {
    let mut sim = build_sample(&[]);
    let group = of_four(&mut sim);
    let sound = sim.world().get::<Companies>().get(group).unwrap().clone();
    assert!(load(&sim).is_ok());
    for (what, fault) in FAULTS {
        fault(entry_mut(&mut sim.context_mut().world, group));
        refused(&sim, what);
        *entry_mut(&mut sim.context_mut().world, group) = sound.clone();
    }
    let row = group as usize;
    let groups = |sim: &mut Simulation, change: fn(&mut GroupTable, usize)| {
        change(sim.context_mut().world.get_mut(), row);
    };
    groups(&mut sim, |groups, row| {
        groups.kind[row] = KIND_STOPPED_COMPANY
    });
    refused(&sim, "stopped on the row only");
    groups(&mut sim, |groups, row| {
        groups.kind[row] = KIND_TRADING_COMPANY
    });
    refused(&sim, "a trading company");
    groups(&mut sim, |groups, row| {
        (groups.kind[row], groups.is_player[row]) = (KIND_COMPANY, 1);
    });
    refused(&sim, "the player's");
    groups(&mut sim, |groups, row| groups.is_player[row] = 0);

    let Account::Group(family) = sound.members[0].holder else {
        panic!("a family first");
    };
    let kinds = &mut sim.context_mut().world.get_mut::<GroupTable>().kind;
    let kind = std::mem::replace(&mut kinds[family as usize], KIND_MERCHANT_ESTATE);
    refused(&sim, "an estate that answers");
    let kinds = &mut sim.context_mut().world.get_mut::<GroupTable>().kind;
    kinds[family as usize] = kind;

    let other = plant(&mut sim, 0, Plant::default());
    let world = &mut sim.context_mut().world;
    entry_mut(world, group).members[0].holder = Account::Group(other);
    refused(&sim, "a founded company as a member");
    *entry_mut(&mut sim.context_mut().world, group) = sound;
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    groups.add(KIND_STOPPED_COMPANY, 0, -1, 0, false);
    refused(&sim, "a stopped row without an entry");
}

/// A member of a general partnership may answer for nothing: it has inherited its stake.
#[test]
fn a_general_partnership_may_have_a_limited_member() {
    let mut sim = build_sample(&[]);
    let group = of_four(&mut sim);
    let company = sim.world().get::<Companies>().get(group).unwrap();
    assert_eq!(
        (company.kind, company.members[3].liability),
        (General, Limited)
    );
    assert!(load(&sim).is_ok());
}

#[test]
fn a_save_without_the_book_is_refused() {
    let sim = build_sample(&[]);
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    sections.retain(|section| section.key != "agents.company_members");
    let services = &sim.context().services;
    let (database, map) = (&services.database, &services.map);
    let save = write_save(&header, &sections);
    let loaded = Simulation::load((**database).clone(), (**map).clone(), &save);
    assert!(matches!(
        loaded,
        Err(SimError::MissingSection(key)) if key == "agents.company_members"
    ));
}

#[test]
fn a_dormant_or_hired_merchant_keeps_its_stake() {
    let mut sim = build_sample(&[]);
    let group = of_four(&mut sim);
    let row = merchants(&sim).next().unwrap();
    let book = sim.world().get::<Companies>().clone();
    let world = &mut sim.context_mut().world;
    let home = world.get::<AgentTable>().home[row as usize];
    let groups = world.get_mut::<GroupTable>();
    let employer = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
    world.get_mut::<AgentTable>().group[row as usize] = employer;
    assert_eq!(sim.world().get::<Companies>(), &book);
    lay_to_rest(sim.context_mut(), row);
    assert!(is_dormant(sim.world(), row));
    assert_eq!(sim.world().get::<Companies>(), &book);
    assert_eq!(book.stake_of(Account::Merchant(row)), Some(group));
}
