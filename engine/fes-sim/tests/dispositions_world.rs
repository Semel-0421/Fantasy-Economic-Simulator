//! The world with the rules of the dispositions and of the regional guilds at work together
//! (participant dispositions, Task 14; the tests both plans name are here).
use crate::common::credibility::add_supply;
use crate::common::fiscal::{continent_of, drain_wallet, fill_purse, fiscal, set_short};
use crate::common::future::same_futures;
use crate::common::land::{node, LandMap, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_conserved, build_sample};
use crate::lord_works::{Manor, EXTRACTOR, IMPROVER, MATCHER, WAY};
use crate::protected_names::name_all;
use crate::state_loans::{differing, money_figures};
use crate::tax_collection::money_rules;
use fes_core::{GoodId, QualityGrade, WorldLevel};
use fes_data::config::DispositionRules;
use fes_sim::agents::asset_prices::PLAYER_HOLDER;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADE_BANK};
use fes_sim::agents::local_rule::toll::holder_of;
use fes_sim::agents::local_rule::{keep, LocalRule, LocalRuleSystem};
use fes_sim::agents::private_banks::shares::{controller_is_player, BankShareTable};
use fes_sim::agents::regional_guilds::guild_region;
use fes_sim::agents::sites::bill;
use fes_sim::agents::trade_books::TradeBooks;
use fes_sim::agents::{GroupTable, NobleState, PrivateBanks};
use fes_sim::economy::state_loans::StateLoan;
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::testing::{names, run_alone};
use fes_sim::views::{
    dispositions, CarriageRecord, DispositionsView, GroupLine, HouseLine, HouseWork, NationDebt,
    NextWork, Why,
};
use fes_sim::world::{NodeBanks, NodeTable, TileWorks, Work, WorkHolder};
use fes_sim::{Simulation, SimulationBuilder};

/// Both plans' rules at work on the sample continents and on the small map, whose tolls, farms and
/// works lie on tiles.
pub fn worlds(config: &[&str]) -> [Simulation; 2] {
    let mut worlds = [build_sample(config), LandMap::new(config).build()];
    worlds.iter_mut().for_each(begin);
    worlds
}

/// A year alone would seldom reach some of the rules, so the world begins in their midst: every
/// craft guild has names and more goods under them than its region needs, each type rules somewhere
/// in the first nation with its steps taken, the houses can pay for a work, and the king is an
/// extractor with an empty treasury.
pub fn begin(sim: &mut Simulation) {
    sell_named_goods(sim);
    rule_the_first_nation(sim);
    drain_wallet(sim, 0);
    fill_purse(sim, 0, 40_000);
}

/// The makers put more of their goods on the shelves of their region than it needs.
fn sell_named_goods(sim: &mut Simulation) {
    for (region, good, mark) in name_all(sim) {
        let good = GoodId::from(good, QualityGrade::Mid).0;
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = sim.world().get::<MarketStore>();
        let places = (0..nodes.count()).filter(|&n| guild_region(nodes, n as i32) == region);
        let cells: Vec<_> = places
            .filter_map(|n| markets.try_find_cell(n, good))
            .collect();
        for cell in cells {
            let world = &mut sim.context_mut().world;
            let markets = world.get::<MarketStore>();
            let (units, price) = (markets.consign_room(cell).min(100), markets.price[cell]);
            if units > 0 {
                let maker = Account::Facility(mark.maker);
                names::shelve(world, cell, maker, (units, Some(mark)), price.into());
            }
        }
    }
}

/// Every house has so many coins above its keep, enough to live on them until its works are done,
/// and has just held its yearly review.
fn rule_the_first_nation(sim: &mut Simulation) {
    const SPARE: i64 = 1_000_000;
    const TYPES: [u8; 4] = [EXTRACTOR, IMPROVER, MATCHER, IMPROVER];
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let king = services.get::<NodeBanks>().nation_node(nodes, 0);
    let houses = sim.world().get::<NobleState>().houses(nodes);
    let own = houses.filter(|&house| nodes.ancestor_at(house, WorldLevel::Nation) == king);
    let own: Vec<_> = own.collect();
    assert_eq!(own[0], king);
    let purse = |&house: &i32| keep(sim.world(), &services.database.config, house) + SPARE;
    let purses: Vec<_> = own.iter().map(purse).collect();
    let continent = continent_of(sim, 0);
    let world = &mut sim.context_mut().world;
    let mut more = 0;
    for (n, &house) in own.iter().enumerate() {
        world.get_mut::<Dispositions>().ruling[house as usize] = TYPES[n % TYPES.len()];
        let cash = &mut world.get_mut::<NobleState>().cash[house as usize];
        more += purses[n] - *cash;
        *cash = purses[n];
    }
    add_supply(world, continent, more);
    world.get_mut::<LocalRule>().supply_last.fill(1_000);
    set_turn(sim, 52);
    fes_sim::testing::companies::year_of_works(sim.context_mut());
    run_alone(&mut LocalRuleSystem, sim.context_mut()).unwrap();
    set_turn(sim, 0);
    bring_works_forward(sim, 52);
    raise_steps(sim, &own);
}

/// The works begun in a later week end as many weeks earlier. No market near has stone enough, so
/// the first of them has all its goods.
fn bring_works_forward(sim: &mut Simulation, weeks: i32) {
    let context = sim.context_mut();
    let Some(works) = context.world.try_get_mut::<TileWorks>() else {
        return;
    };
    let begun = works.iter().filter(|work| !work.finished);
    let begun: Vec<_> = begun.cloned().collect();
    for (n, mut work) in begun.into_iter().enumerate() {
        let at = works.find_begun(|other| *other == work).expect("begun");
        works.give_up(at);
        work.finished_by -= weeks;
        if n == 0 {
            let bill = bill(&context.services, &work);
            let site = work.site.as_mut().expect("an open site");
            site.got = bill.goods.iter().map(|&(_, units)| units).collect();
        }
        works.begin(work);
    }
}

/// Each house forgoes a part of its tax at its seat and has a higher toll in the region it holds.
fn raise_steps(sim: &mut Simulation, houses: &[i32]) {
    let nodes = sim.context().services.get::<NodeTable>();
    let nobles = sim.world().get::<NobleState>();
    let seat = |&house: &i32| Some((house, nobles.seat_of(nodes, house)?));
    let seats: Vec<_> = houses.iter().filter_map(seat).collect();
    let land = |&(house, seat): &(i32, i32)| {
        let region = nodes.ancestor_at(seat, WorldLevel::Region);
        let held = region >= 0 && holder_of(nodes, nobles, region) == Some(house);
        held.then_some(region as usize)
    };
    let regions: Vec<_> = seats.iter().filter_map(land).collect();
    assert!(!regions.is_empty(), "a house holds a territory");
    let rule = sim.context_mut().world.get_mut::<LocalRule>();
    for (_, seat) in seats {
        rule.relief_step[seat as usize] = 1;
    }
    for region in regions {
        rule.toll_step[region] = 1;
    }
}

fn play(sim: &mut Simulation, weeks: i32) {
    for _ in 0..weeks {
        sim.step().unwrap();
    }
}

fn load(like: &Simulation, save: &[u8]) -> Simulation {
    let services = &like.context().services;
    let (data, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(data, map, save).expect("load")
}

/// The works that houses began and have finished.
fn finished_works(sim: &Simulation) -> usize {
    let works = sim.world().try_get::<TileWorks>().into_iter();
    let built = |work: &&Work| {
        let of_house = matches!(work.holder, WorkHolder::House(_));
        of_house && work.finished && work.finished_by > 0
    };
    works.flat_map(TileWorks::iter).filter(built).count()
}

/// The first week of the second year is played too: the lords hold their reviews in it.
#[test]
fn a_year_with_all_rules_conserves_every_coin() {
    let mut finished = 0;
    for (world, mut sim) in worlds(&[]).into_iter().enumerate() {
        for week in 0..=52 {
            sim.step().unwrap();
            assert_conserved(&sim, &format!("world {world}, week {week}"));
        }
        finished += finished_works(&sim);
    }
    assert!(finished > 0, "no work of a house ended");
}

#[test]
fn one_and_eight_workers_give_the_same_world() {
    let after = |workers: usize| {
        worlds(&[]).map(|mut sim| {
            sim.set_workers(workers);
            play(&mut sim, 26);
            sim.save()
        })
    };
    let (one, eight) = (after(1), after(8));
    for (world, (one, eight)) in one.iter().zip(&eight).enumerate() {
        assert!(one == eight, "world {world}");
    }
}

/// Each copy goes on for two weeks, the last of them over the turn of the year.
#[test]
fn save_load_and_go_on_gives_the_same_week() {
    for (world, mut sim) in worlds(&[]).into_iter().enumerate() {
        let like = load(&sim, &sim.save());
        let cuts = [6, 13, 51].map(|week| (week, week + 2));
        let gone_on = same_futures(&mut sim, &cuts, |save| load(&like, save));
        assert!(gone_on.is_ok(), "world {world}: {:?}", gone_on.err());
    }
}

/// Every king changes his type while his state is short of coins. The figures are the same at once,
/// and after the rules of money have run alone over the turn of the year the two worlds differ only
/// in what is owed to the king and in the name the statistics have for his help. Nothing is paid
/// back in that time, so no coin moves by its form.
#[test]
fn swapping_the_kings_type_moves_no_money_rule() {
    let rules = money_rules().map(|system| system.id());
    for mut sim in worlds(&["crown.stable_weeks,1000"]) {
        play(&mut sim, 26);
        fill_purse(&mut sim, 0, 5_000);
        set_short(&mut sim, 0, 1_000);
        let ruled_by = |kind: u8| {
            let services = &sim.context().services;
            let (data, map) = ((*services.database).clone(), (*services.map).clone());
            let others = sim.system_infos().into_iter().map(|(id, _, _)| id);
            let others = others.filter(|id| !rules.contains(id));
            let alone = |builder| others.fold(builder, SimulationBuilder::remove_system);
            let copy = Simulation::load_with(data, map, &sim.save(), alone);
            let mut copy = copy.expect("load");
            for nation in 0..fiscal(&sim).nation_count() {
                let services = &sim.context().services;
                let king = services
                    .get::<NodeBanks>()
                    .nation_node(services.get(), nation as i32);
                let types = copy.context_mut().world.get_mut::<Dispositions>();
                types.ruling[king as usize] = kind;
            }
            copy
        };
        let [mut giver, mut lender] = [IMPROVER, EXTRACTOR].map(ruled_by);
        assert_same_figures(&giver, &lender);
        assert_eq!(differing(&giver, &lender), ["agents.dispositions"]);
        for sim in [&mut giver, &mut lender] {
            play(sim, 27);
        }
        assert_same_figures(&giver, &lender);
        let by_type = ["agents.dispositions", "agents.local_rule", "stats.history"];
        assert_eq!(differing(&giver, &lender), by_type);
    }
}

fn assert_same_figures(a: &Simulation, b: &Simulation) {
    for nation in 0..fiscal(a).nation_count() {
        assert_eq!(money_figures(a, nation), money_figures(b, nation));
    }
}

/// Steps for a lord, for the lord of a village and for the king, whose house and nobles have lent
/// coins to the state; the nodes of the last two.
fn rule_the_land(manor: &mut Manor) -> [i32; 2] {
    let [west, village, king] = [WEST, VILLAGE, "x_n1"].map(|key| node(&manor.sim, key));
    let [first, second] = ["x_n1_r1", "x_n1_r2"].map(|key| node(&manor.sim, key) as usize);
    let types = manor.world_mut::<Dispositions>();
    types.ruling[king as usize] = EXTRACTOR;
    (types.house[king as usize], types.house[village as usize]) = (2, 1);
    let middle = manor.place as usize;
    let rule = manor.world_mut::<LocalRule>();
    (rule.toll_step[first], rule.toll_step[second]) = (-1, 1);
    rule.relief_step[west as usize] = 1;
    rule.relief_step[middle] = 2;
    let loan = |lender, principal, interest| StateLoan {
        nation: 0,
        lender,
        principal,
        interest,
        bears_interest: true,
        asked: false,
    };
    rule.loans = vec![
        loan(Account::CrownPurse(0), 900, 50),
        loan(Account::Noble(king), 100, 0),
        loan(Account::Noble(village), 700, 7),
    ];
    [village, king]
}

/// A carrier of a bold founder and one of the player, a wholesaler, a trade bank and the merchants
/// of the region, each a step on.
struct Dealers {
    carriers: [(i32, CarriageRecord); 2],
    dealer: i32,
    bank: i32,
    guild: i32,
}

impl Dealers {
    fn new(manor: &mut Manor) -> Self {
        let (place, region) = (manor.place, node(&manor.sim, "x_n1_r2"));
        let groups = manor.world_mut::<GroupTable>();
        let carriers = [false, true].map(|own| groups.add(KIND_CARRIER, place, -1, 0, own));
        let dealer = groups.add_wholesaler(place);
        let bank = groups.kind.iter().position(|&kind| kind == KIND_TRADE_BANK);
        let bank = bank.expect("a trade bank") as i32;
        let guild = groups.merchant_guild_of(region).expect("the merchants");
        manor.sim.step().unwrap();
        let types = manor.world_mut::<Dispositions>();
        for (group, style) in [(carriers[0], 2), (dealer, 1), (bank, 0), (guild, 1)] {
            types.set_style(group, style);
        }
        let banks = manor.world_mut::<PrivateBanks>();
        banks.policy[bank as usize].loan_rate_offset_permille = -5;
        let books = manor.world_mut::<TradeBooks>();
        books.margin_step[dealer as usize] = 1;
        books.premium_step[guild as usize] = 2;
        let carriers = [(carriers[0], 9, 2), (carriers[1], 4, 0)];
        let carriers = carriers.map(|(firm, loads, faults)| {
            books.loads[firm as usize] = loads;
            books.faults[firm as usize] = faults;
            (firm, CarriageRecord { loads, faults })
        });
        Self {
            carriers,
            dealer,
            bank,
            guild,
        }
    }

    fn are_shown(&self, view: &DispositionsView, rules: &DispositionRules) {
        let line = |group: i32| {
            let mut lines = view.groups.iter();
            lines.find(|line| line.group == group).expect("a line")
        };
        let known = |group: i32| (line(group).style, line(group).step_permille);
        let margin = rules.margin_permille[1];
        assert!(margin > 1);
        assert_eq!(known(self.dealer), (Some(1), Some(margin / 2)));
        assert_eq!(known(self.bank), (Some(0), Some(-5)));
        let premium = -2 * rules.premium_step_permille;
        assert_eq!(known(self.guild), (Some(1), Some(premium)));
        for (firm, record) in self.carriers {
            let hidden = GroupLine {
                group: firm,
                style: None,
                step_permille: None,
                record: Some(record),
                guild: None,
            };
            assert_eq!(line(firm), &hidden, "its record, no word of a founder");
        }
    }

    /// The player holds more than half of the bank, so its type no longer acts.
    fn give_the_bank_to_the_player(&self, manor: &mut Manor) {
        let shares = manor.world_mut::<PrivateBanks>().shares_outstanding[self.bank as usize];
        let held = manor.world_mut::<BankShareTable>();
        held.add(self.bank, PLAYER_HOLDER, shares / 2 + 1);
        assert!(controller_is_player(manor.sim.world(), self.bank));
        let lines = dispositions(manor.sim.context()).groups;
        let line = lines.iter().find(|line| line.group == self.bank);
        assert_eq!(line, None, "it has nothing of a type to show");
    }
}

#[test]
fn every_type_is_shown_and_no_hidden_one() {
    let mut manor = Manor::new(IMPROVER);
    let dealers = Dealers::new(&mut manor);
    let [village, king] = rule_the_land(&mut manor);
    let due = manor.sim.turn() + 16;
    let holder = WorkHolder::House(manor.house);
    let work = manor.paving(holder, manor.place, &WAY, due);
    manor.world_mut::<TileWorks>().begin(work);

    let view = dispositions(manor.sim.context());
    let house = |node: i32| {
        let mut lines = view.houses.iter();
        lines.find(|line| line.node == node).expect("a house")
    };
    let lord = house(manor.place);
    let steps = (lord.ruling, lord.toll_step, lord.relief_step);
    assert_eq!(steps, (Some(IMPROVER), Some(1), 2));
    let paving = HouseWork {
        kind: 4,
        tiles: WAY.map(|tile| tile as i32).to_vec(),
        finished_by: due,
    };
    assert_eq!(lord.work, Some(paving));
    let villa = NextWork {
        kind: 9,
        saved: 0,
        price: 1_200_000,
        why: Why::Rival(0),
    };
    let crown = HouseLine {
        node: king,
        investing: Some(2),
        ruling: Some(EXTRACTOR),
        toll_step: Some(-1),
        relief_step: 1,
        work: None,
        next: Some(villa),
    };
    assert_eq!(house(king), &crown, "his seat is West City");
    let squire = house(village);
    let steps = (squire.investing, squire.toll_step, squire.relief_step);
    assert_eq!(steps, (Some(1), None, 0));
    let debt = NationDebt {
        nation: 0,
        to_crown: 1_050,
        to_nobles: 707,
    };
    assert_eq!(view.nations[0], debt);
    let config = &manor.sim.context().services.database.config;
    dealers.are_shown(&view, &config.dispositions);
    dealers.give_the_bank_to_the_player(&mut manor);
}
