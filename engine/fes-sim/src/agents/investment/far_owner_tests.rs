//! After the town's own investor every family invests in its own facilities of the town, seated
//! there or elsewhere (the user's words of 2026-12-27).
use super::aid_tests::open_markets;
use super::cap_tests::with_investor;
use super::*;
use crate::agents::bank_system::auction_rule_tests::two_nations;
use crate::agents::credit::BondTable;
use crate::agents::production::lines::{find_nearest_market, OutputMarkets};
use crate::agents::LandState;
use crate::economy::MarketStore;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::defs::RecipeLine;
use fes_data::FileDataSource;

/// Weeks of inputs on the markets: enough for the highest level.
const INPUT_WEEKS: i32 = 200;

/// A maker of a dear good whose family sits in another town; no other group has a coin.
struct Far {
    sim: Simulation,
    /// The rules, without bonds unless a test asks for them.
    db: GameDatabase,
    node: i32,
    nation_node: i32,
    def: FacilityDef,
    f: usize,
    family: i32,
}

impl Far {
    fn new() -> Self {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        let mut sim = SimulationBuilder::new(db, two_nations(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let mut db = (*sim.context().services.database).clone();
        db.config.company_debt_share = Fx::ZERO;
        let ctx = sim.context();
        let (nodes, banks) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<NodeBanks>(),
        );
        let markets = ctx.world.get::<MarketStore>();
        let facilities = ctx.world.get::<FacilityTable>();
        let sold_at = OutputMarkets::of(&ctx.services, markets, ctx.world.get());
        let grows = |f: usize| {
            let (node, def) = (
                facilities.node[f],
                &db.facilities[facilities.def_index[f] as usize],
            );
            let recipe = &db.recipes[def.method(db.era()).recipe];
            let made = |l: &RecipeLine| {
                let good = l.good.base_index();
                recipe.outputs.iter().any(|o| o.good.base_index() == good)
            };
            let bought =
                |l: &RecipeLine| find_nearest_market(nodes, markets, node, l.good.0).is_some();
            facilities.owner[f] == OWNER_NPC
                && facilities.level[f] == 1
                && expansion_possible(def, 1, &db.config)
                && may_stand(def, nodes, node)
                && recipe.inputs.iter().all(|l| bought(l) && !made(l))
                && recipe
                    .outputs
                    .iter()
                    .all(|l| sold_at.find(node, l.good).is_some())
        };
        let f = (0..facilities.count())
            .find(|&f| grows(f))
            .expect("a facility that can grow");
        let (node, def) = (
            facilities.node[f],
            db.facilities[facilities.def_index[f] as usize].clone(),
        );
        let nation = banks.nation_of(nodes, node);
        let nation_node = banks.nation_node(nodes, nation);
        sim.context_mut().world.get_mut::<GroupTable>().cash.fill(0);
        let mut far = Self {
            sim,
            db,
            node,
            nation_node,
            def,
            f,
            family: -1,
        };
        let seat = far.seat(true);
        far.family = far.found_family(seat, 0);
        far.facilities().group[f] = far.family;
        far.open();
        far
    }

    /// Another town, of the facility's nation or of another nation of its continent.
    fn seat(&self, at_home: bool) -> i32 {
        let ctx = self.sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let home = banks.nation_of(nodes, self.node);
        let continent = |n: i32| nodes.continent[n as usize];
        (nodes.level_start(WorldLevel::City)..nodes.count() as i32)
            .find(|&n| {
                n != self.node
                    && n != self.nation_node
                    && continent(n) == continent(self.node)
                    && (banks.nation_of(nodes, n) == home) == at_home
            })
            .expect("another town")
    }

    /// The markets of the facility hold its inputs, and its first output is dear.
    fn open(&mut self) {
        let def = &self.def;
        open_markets(&mut self.sim, self.node, def, INPUT_WEEKS);
        let good = self.db.recipes[def.method(self.db.era()).recipe].outputs[0].good;
        let ctx = self.sim.context_mut();
        let sold_at = OutputMarkets::of(&ctx.services, ctx.world.get(), ctx.world.get());
        let (_, cell, _) = sold_at.find(self.node, good).unwrap();
        ctx.world.get_mut::<MarketStore>().price[cell] *= 50;
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn facilities(&mut self) -> &mut FacilityTable {
        self.world().get_mut()
    }

    fn found_family(&mut self, node: i32, cash: i64) -> i32 {
        let groups = self.world().get_mut::<GroupTable>();
        groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, cash, false)
    }

    /// The family sits in the facility's town, and a company of the capital holds `coins` more.
    fn at_home_beside_a_company(&mut self, coins: i64) -> i32 {
        let (node, family) = (self.node, self.family as usize);
        let capital = self.nation_node;
        let groups = self.world().get_mut::<GroupTable>();
        groups.node[family] = node;
        let cash = groups.cash[family] + coins;
        groups.add(KIND_COMPANY, capital, -1, cash, false)
    }

    /// Another facility of the same type at the node, of `group`.
    fn another_of(&mut self, group: i32) -> usize {
        let node = self.node;
        let project = Project {
            facility: -1,
            def: self.def.index,
            plot: Some(Plot::Town { price: 0 }),
            ..Project::default()
        };
        with_investor(&mut self.sim, &self.db, |i| i.found(node, group, &project));
        self.facilities().count() - 1
    }

    /// The facility is of another type and may become one of `def`.
    fn make_other_use(&mut self) {
        let (f, node, dear) = (self.f, self.node, self.def.index);
        let nodes = self.sim.context().services.get::<NodeTable>();
        let other = |def: &&FacilityDef| def.index != dear && may_stand(def, nodes, node);
        let other = self.db.facilities.iter().find(other).unwrap().index;
        let facilities = self.facilities();
        (facilities.def_index[f], facilities.repurposable[f]) = (other, 1);
    }

    fn start_cash(&self) -> i64 {
        self.db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
    }

    /// `group` holds its start cash and `coins` besides.
    fn endow(&mut self, group: i32, coins: i64) {
        let cash = self.start_cash() + coins;
        self.world().get_mut::<GroupTable>().cash[group as usize] = cash;
    }

    fn cash(&self, group: i32) -> i64 {
        self.sim.world().get::<GroupTable>().cash[group as usize]
    }

    fn level(&self, f: usize) -> i32 {
        self.sim.world().get::<FacilityTable>().level[f]
    }

    fn cost(&self) -> i64 {
        expansion_cost(&self.def, 1, &self.db.config)
    }

    /// The new year's turn of the town.
    fn invest(&mut self) {
        let (node, nation_node) = (self.node, self.nation_node);
        with_investor(&mut self.sim, &self.db, |i| i.invest_at(node, nation_node));
    }

    /// The facilities that grew, in the order they did.
    fn grown(&self) -> Vec<i32> {
        let events = &self.sim.context().events;
        let grown = events.pending_since::<FacilityExpanded>(0);
        grown.map(|e| e.facility).collect()
    }

    /// The whole system at the opening of year `year`.
    fn open_year(&mut self, year: i32) {
        let ctx = self.sim.context_mut();
        ctx.clock_mut().turn = year * WEEKS_PER_YEAR;
        InvestmentSystem::default().execute(ctx).unwrap();
    }
}

#[test]
fn a_far_family_extends_its_facility_up_to_the_yearly_limit() {
    for limit in [1, 2] {
        let mut far = Far::new();
        far.db.config.investment_projects_per_node = limit;
        let costs: i64 = (1..=limit)
            .map(|level| expansion_cost(&far.def, level, &far.db.config))
            .sum();
        far.endow(far.family, 100 * costs);
        let (f, family, node) = (far.f, far.family, far.node);
        let before = far.cash(family);

        far.invest();

        assert_eq!(far.level(f), 1 + limit);
        assert_eq!(far.cash(family), before - costs);
        let world = far.sim.world();
        let town = Account::Households(node).canonical(world);
        let built: i64 = world
            .journal
            .records()
            .iter()
            .filter(|r| r.kind == TransferKind::Construction)
            .inspect(|r| assert_eq!((r.payer, r.payee), (Account::Group(family), town)))
            .map(|r| r.amount)
            .sum();
        assert_eq!(
            built, costs,
            "paid to the households of the facility's town"
        );
    }
}

#[test]
fn a_far_family_has_one_yearly_limit_for_all_it_owns_in_a_town() {
    let mut far = Far::new();
    far.db.config.investment_projects_per_node = 1;
    far.endow(far.family, 0);
    far.another_of(far.family);
    far.endow(far.family, 100 * far.cost());
    far.invest();
    assert_eq!(far.grown().len(), 1);
}

#[test]
fn a_far_family_changes_the_use_of_its_facility() {
    let mut far = Far::new();
    let (f, node, dear) = (far.f, far.node, far.def.index);
    far.make_other_use();
    far.db.config.investment_projects_per_node = 1;
    far.endow(far.family, 100 * far.cost());

    far.invest();

    let facilities = far.facilities();
    assert_eq!(
        (facilities.def_index[f], facilities.repurposable[f]),
        (dear, 0)
    );
    assert_eq!(facilities.node[f], node);
}

#[test]
fn a_family_short_of_one_coin_changes_nothing() {
    for at_home in [false, true] {
        let mut far = Far::new();
        far.db.config.investment_projects_per_node = 1;
        if at_home {
            far.at_home_beside_a_company(100 * far.cost());
        }
        far.endow(far.family, far.cost() - 1);
        let before = far.sim.save();
        far.invest();
        assert!(far.sim.save() == before);
        far.endow(far.family, far.cost());
        far.invest();
        assert_eq!(far.level(far.f), 2);
        assert_eq!(far.cash(far.family), far.start_cash());
    }
}

/// Its facility is at the highest level and may not change its use; a family of the town would
/// found another of its type.
#[test]
fn a_far_family_founds_nothing_away_from_its_seat() {
    let mut far = Far::new();
    let (f, node) = (far.f, far.node);
    let top = far.db.config.facility_max_level;
    far.db.config.investment_max_per_node = 1_000;
    let facilities = far.facilities();
    (facilities.level[f], facilities.repurposable[f]) = (top, 0);
    let rows = facilities.count();
    far.world().get_mut::<LandState>().plots[node as usize] += 10;
    far.endow(far.family, 1_000 * far.cost());
    let before = far.sim.save();
    far.invest();
    assert!(far.sim.save() == before);

    let local = far.found_family(node, 0);
    far.endow(local, 1_000 * far.cost());
    far.invest();
    assert!(far.facilities().count() > rows, "worth founding here");
    let facilities = far.facilities();
    assert!((rows..facilities.count()).all(|f| facilities.group[f] == local));
}

/// The town's own investor comes first, then the families by group, whatever the order of
/// their facilities; none touches a facility that is not its own.
#[test]
fn families_follow_the_towns_investor_in_the_order_of_their_groups() {
    let mut far = Far::new();
    far.db.config.investment_projects_per_node = 1;
    far.db.config.investment_max_per_node = 0;
    let seat = far.seat(true);
    let (first, second) = (far.family, far.found_family(seat, 0));
    let local = far.found_family(far.node, 0);
    for group in [first, second, local] {
        far.endow(group, 0);
    }
    let of_second = far.f;
    far.facilities().group[of_second] = second;
    let (of_first, of_local) = (far.another_of(first), far.another_of(local));
    let coins = far.cost();
    far.endow(second, coins);
    far.endow(local, 100 * coins);
    far.invest();
    assert_eq!(far.grown(), [of_local, of_second].map(|f| f as i32));
    assert_eq!(far.level(of_first), 1, "its owner has no coins");

    far.sim.context_mut().events.reset();
    far.endow(first, 100 * coins);
    far.endow(second, 100 * coins);
    far.invest();
    assert_eq!(
        far.grown(),
        [of_local, of_first, of_second].map(|f| f as i32)
    );
}

/// A company of the capital is the investor: the family of the town waits among the others.
#[test]
fn families_of_the_town_and_from_elsewhere_share_one_order() {
    let mut far = Far::new();
    far.db.config.investment_projects_per_node = 1;
    let (node, seat, coins) = (far.node, far.seat(true), 100 * far.cost());
    let low = far.family;
    let home = far.found_family(node, 0);
    let high = far.found_family(seat, 0);
    for group in [low, home, high] {
        far.endow(group, 0);
    }
    // The lowest id holds the last facility.
    let of_high = far.f;
    far.facilities().group[of_high] = high;
    let (of_home, of_low) = (far.another_of(home), far.another_of(low));
    let capital = far.nation_node;
    let groups = far.world().get_mut::<GroupTable>();
    let company = groups.add(KIND_COMPANY, capital, -1, 0, false);
    for group in [low, home, high] {
        far.endow(group, coins);
    }
    far.endow(company, 2 * coins);
    far.invest();
    assert_eq!(far.grown(), [of_low, of_home, of_high].map(|f| f as i32));
}

/// Bonds go to the buyers of the nation where the family sits.
#[test]
fn a_far_family_borrows_at_the_nation_of_its_seat() {
    let raised = |buyer_at_the_seat: bool| {
        let mut far = Far::new();
        far.db.config.company_debt_share = far
            .sim
            .context()
            .services
            .database
            .config
            .company_debt_share;
        far.db.config.investment_projects_per_node = 1;
        assert!(
            far.db.config.company_debt_share.raw() > 0,
            "groups may borrow"
        );
        let (family, seat) = (far.family, far.seat(false));
        far.world().get_mut::<GroupTable>().node[family as usize] = seat;
        far.endow(family, far.cost() / 2);
        let buyer_node = if buyer_at_the_seat {
            seat
        } else {
            far.nation_node
        };
        let buyer = far.found_family(buyer_node, 0);
        far.endow(buyer, 1_000 * far.cost());
        let (node, nation_node) = (far.node, far.nation_node);
        with_investor(&mut far.sim, &far.db, |i| {
            i.sys.rooms.add_value(family as usize, 1_000_000);
            i.invest_at(node, nation_node);
        });
        let bonds = far.sim.world().get::<BondTable>();
        let issued = (0..bonds.count()).any(|r| bonds.issuer[r] == family);
        (issued, far.level(far.f))
    };
    assert_eq!(raised(true), (true, 2));
    assert_eq!(raised(false), (false, 1));
}

#[test]
fn a_save_between_two_years_changes_nothing() {
    let run = |saved: bool, at_home: bool| {
        let mut far = Far::new();
        far.endow(far.family, 1_000 * far.cost());
        if at_home {
            far.at_home_beside_a_company(1_000 * far.cost());
        }
        far.open_year(1);
        let grown = far.level(far.f);
        assert!(grown > 1);
        // A save does not take the stock without an owner the test put there.
        far.world().get_mut::<MarketStore>().stock.fill(0);
        if saved {
            let bytes = far.sim.save();
            let db = (*far.sim.context().services.database).clone();
            far.sim = Simulation::load(db, two_nations(), &bytes).unwrap();
        }
        far.open();
        far.open_year(2);
        assert!(far.level(far.f) > grown);
        far.sim.save()
    };
    for at_home in [false, true] {
        assert!(run(true, at_home) == run(false, at_home));
    }
}

#[test]
fn the_year_opens_the_same_for_any_worker_count() {
    let run = |workers, at_home: bool| {
        let mut far = Far::new();
        far.sim.set_workers(workers);
        far.sim.context_mut().clock_mut().turn = WEEKS_PER_YEAR - 1;
        far.endow(far.family, 1_000 * far.cost());
        if at_home {
            far.at_home_beside_a_company(1_000 * far.cost());
        }
        for _ in 0..2 {
            far.open();
            far.sim.step().unwrap();
        }
        assert!(far.level(far.f) > 1, "the family invested");
        far.sim.save()
    };
    for at_home in [false, true] {
        assert!(run(1, at_home) == run(4, at_home));
    }
}

#[test]
fn a_family_of_the_town_extends_its_facility_beside_a_richer_company() {
    for limit in [1, 2] {
        let mut far = Far::new();
        far.db.config.investment_projects_per_node = limit;
        far.endow(far.family, 100 * far.cost());
        far.at_home_beside_a_company(1);
        far.invest();
        assert_eq!(far.grown(), vec![far.f as i32; limit as usize]);
    }
}

#[test]
fn a_family_of_the_town_changes_the_use_of_its_facility_beside_a_richer_company() {
    let mut far = Far::new();
    let (f, dear) = (far.f, far.def.index);
    far.make_other_use();
    far.db.config.investment_projects_per_node = 1;
    far.endow(far.family, 100 * far.cost());
    far.at_home_beside_a_company(1);
    far.invest();
    assert_eq!(far.facilities().def_index[f], dear);
}

/// New facilities stay with the town's investor.
#[test]
fn a_family_of_the_town_founds_nothing_beside_a_richer_company() {
    let mut far = Far::new();
    let (f, node) = (far.f, far.node);
    let top = far.db.config.facility_max_level;
    far.db.config.investment_max_per_node = 1_000;
    let facilities = far.facilities();
    (facilities.level[f], facilities.repurposable[f]) = (top, 0);
    let rows = facilities.count();
    far.world().get_mut::<LandState>().plots[node as usize] += 10;
    far.endow(far.family, 1_000 * far.cost());
    let company = far.at_home_beside_a_company(1_000 * far.cost());
    far.invest();
    let founders = &far.facilities().group[rows..];
    assert!(!founders.is_empty(), "worth founding here");
    assert!(founders.iter().all(|&group| group == company));
}

/// The family is the richest for the first project of the year and not for the second.
#[test]
fn what_a_family_did_as_the_towns_investor_counts_toward_its_limit() {
    let mut far = Far::new();
    far.db.config.investment_projects_per_node = 2;
    far.endow(far.family, 100 * far.cost());
    far.at_home_beside_a_company(-1);
    far.invest();
    assert_eq!(far.level(far.f), 3);
}

#[test]
fn a_turn_of_their_own_is_for_families_with_a_working_facility() {
    let mut far = Far::new();
    let (node, family, f) = (far.node, far.family, far.f);
    let has_turn = |far: &mut Far| {
        let families = with_investor(&mut far.sim, &far.db, |i| i.families_at(node));
        assert!(families.is_sorted_by(|a, b| a < b), "each once, by id");
        families.contains(&family)
    };
    assert!(has_turn(&mut far), "seated elsewhere");
    far.world().get_mut::<GroupTable>().node[family as usize] = node;
    assert!(has_turn(&mut far), "seated here");
    far.facilities().level[f] = 0;
    assert!(!has_turn(&mut far), "closed");
    far.facilities().level[f] = 1;
    far.world().get_mut::<GroupTable>().kind[family as usize] = KIND_STATE_ENTERPRISE;
    assert!(!has_turn(&mut far), "no private enterprise");
}
