//! A discontent city pays less tax (regional guilds design 8.5, DC3 to DC5 and DC8). The company tax
//! is in `intermediation/tax/weekly/collection_tests.rs`, the luxury tax in `requests/tax_tests.rs`.
use crate::common::fiscal::{systems_of, wallet};
use crate::common::land::{node, LandMap, MIDDLE, VILLAGE};
use crate::common::metals::set_turn;
use crate::common::pressed::{build_pressed, press_nation};
use fes_core::Fx;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::debt_service::DebtServiceSystem;
use fes_sim::agents::discontent::{collected_at, Discontent};
use fes_sim::agents::finance_system::FinanceSystem;
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::nobles::collect_tax;
use fes_sim::agents::{AgentTable, ContractTable, FacilityTable, IncomeTaxState, MigrationState};
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::coinage_system::CoinageSystem;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::currency_system::CurrencySystem;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::{Simulation, System, WorldState};

/// The king takes a tenth everywhere, the house of the city a fifth, that of a village a fifth.
const SHARES: [&str; 3] = [
    "noble.royal_share_permille,100",
    "noble.city_share_permille,200",
    "noble.village_share_permille,200",
];

/// Six places, each with a house. No system runs.
struct Land {
    sim: Simulation,
}

/// What left the purse of the payer, and what each got.
type Paid = (i64, Vec<(Account, i64)>);

impl Land {
    fn new() -> Self {
        Self {
            sim: systems_of(&LandMap::new(&SHARES), &[]),
        }
    }

    fn at(&self, place: &str) -> i32 {
        node(&self.sim, place)
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn feel(&mut self, place: &str, figure: i32) {
        let place = self.at(place) as usize;
        self.world().get_mut::<Discontent>().figure[place] = figure;
    }

    fn free(&mut self, place: &str, share: Fx) {
        let place = self.at(place) as usize;
        self.world().get_mut::<MigrationState>().free_share[place] = share.raw();
    }

    fn collected(&self, place: &str) -> i64 {
        let ctx = self.sim.context();
        collected_at(&ctx.world, &ctx.services, self.at(place), 1_000)
    }

    /// A due of 1,000 at `place`.
    fn tax(&mut self, place: &str) -> Paid {
        let place = self.at(place);
        let payer = Account::Households(place);
        self.world().get_mut::<HouseholdCash>().cash[place as usize] += 10_000;
        let first = self.sim.world().journal.records().len();
        let ctx = self.sim.context_mut();
        let paid = collect_tax(&mut ctx.world, &ctx.services, place, payer, 1_000);
        let records = &self.sim.world().journal.records()[first..];
        assert!(records.iter().all(|r| r.kind == TransferKind::Tax));
        (paid, records.iter().map(|r| (r.payee, r.amount)).collect())
    }
}

#[test]
fn the_vectors() {
    let mut land = Land::new();
    for (figure, left) in [(410, 795), (310, 845), (1_000, 500), (0, 1_000)] {
        land.feel(MIDDLE, figure);
        assert_eq!(land.collected(MIDDLE), left);
        assert_eq!(land.tax(MIDDLE).0, left, "at {figure}");
    }
}

#[test]
fn all_shares_fall_alike() {
    let mut land = Land::new();
    let [king, lord] = ["x_n1", MIDDLE].map(|place| Account::Noble(land.at(place)));
    let split = |crown, city, state| vec![(king, crown), (lord, city), (wallet(0), state)];
    assert_eq!(land.tax(MIDDLE), (1_000, split(100, 200, 700)));
    land.feel(MIDDLE, 1_000);
    assert_eq!(land.tax(MIDDLE), (500, split(50, 100, 350)));
    // What the house forgoes is a part of what is left for it.
    let place = land.at(MIDDLE) as usize;
    land.world().get_mut::<LocalRule>().relief_step[place] = 2;
    assert_eq!(land.tax(MIDDLE), (450, split(50, 50, 350)));
}

#[test]
fn the_rest_stays_with_the_payer_and_is_no_debt() {
    let mut land = Land::new();
    land.feel(MIDDLE, 1_000);
    let place = land.at(MIDDLE);
    let world = land.world();
    let merchants = world.get::<AgentTable>().count();
    let facilities = world.get_mut::<FacilityTable>();
    let f = facilities.node.iter().position(|&at| at == place).unwrap();
    facilities.cash[f] += 40_000;
    let (rows, profit) = (facilities.count(), facilities.cash[f]);
    let books = world.get_mut::<IncomeTaxState>();
    books.facility_start = vec![0; rows];
    books.facility_dividends = vec![0; rows];
    books.merchant_start = vec![0; merchants];
    books.opened = true;
    let homes = world.get_mut::<HouseholdCash>();
    let node = place as usize;
    homes.cash[node] = homes.cash_year_start[node] + homes.spent_year[node] + 100_000;
    let before = (homes.cash[node], profit);
    let income = homes.year_income(node);
    set_turn(&mut land.sim, 52);
    run_alone(&mut IncomeTaxSystem, land.sim.context_mut()).unwrap();
    let config = &land.sim.context().services.database.config;
    let left = |rate: Fx, sum: i64| rate.mul_int(sum) / 2;
    let due = (
        left(config.tax_household, income),
        left(config.tax_company, profit),
    );
    assert!(due.0 > 0 && due.1 > 0);
    let world = land.sim.world();
    let after = (
        world.get::<HouseholdCash>().cash[node],
        world.get::<FacilityTable>().cash[f],
    );
    assert_eq!((before.0 - after.0, before.1 - after.1), due);
    let debts = &world.get::<ContractTable>().intermediation.debts;
    assert!(debts.is_empty(), "{debts:?}");
}

#[test]
fn a_village_that_is_not_free_pays_whole() {
    let mut land = Land::new();
    land.feel(VILLAGE, 1_000);
    land.free(VILLAGE, Fx::from_raw(Fx::ONE_RAW - 1));
    assert_eq!(
        (land.collected(VILLAGE), land.tax(VILLAGE).0),
        (1_000, 1_000)
    );
    land.free(VILLAGE, Fx::ONE);
    assert_eq!((land.collected(VILLAGE), land.tax(VILLAGE).0), (500, 500));
}

/// A year begins for a nation in need, with equal books in both worlds: the growth of money, the
/// base rates, minting, debasement and what the state pays first do not differ by the figure.
#[test]
fn money_rules_do_not_read_the_figure() {
    let mut sim = build_pressed(&[]);
    press_nation(&mut sim, 0);
    let start = sim.save();
    let run = |figure: i32| {
        let services = &sim.context().services;
        let (data, map) = ((*services.database).clone(), (*services.map).clone());
        let mut sim = Simulation::load(data, map, &start).expect("load");
        figures(&mut sim).fill(figure);
        let state = sim.context_mut().world.get_mut::<Credibility>();
        state.in_emergency_this_week[0] = 1;
        let first = sim.turn();
        for week in first..first + WEEKS_PER_QUARTER {
            set_turn(&mut sim, week);
            for system in money_rules().iter_mut() {
                run_alone(system.as_mut(), sim.context_mut()).unwrap();
            }
        }
        let world = sim.world();
        assert!(world.get::<Credibility>().fineness[0] < 1_000);
        assert!(world
            .get::<Coinage>()
            .minted_last_year
            .iter()
            .any(|&coins| coins > 0));
        let mut records = world.journal.records().iter();
        assert!(records.any(|r| (r.payer, r.kind) == (wallet(0), TransferKind::Interest)));
        figures(&mut sim).fill(0);
        sim.save()
    };
    assert!(run(0) == run(1_000));
}

fn figures(sim: &mut Simulation) -> &mut Vec<i32> {
    &mut sim.context_mut().world.get_mut::<Discontent>().figure
}

/// In the order of a week.
fn money_rules() -> [Box<dyn System>; 5] {
    [
        Box::new(DebtServiceSystem),
        Box::new(CurrencySystem),
        Box::new(CoinageSystem),
        Box::new(FinanceSystem),
        Box::new(CreditSystem::default()),
    ]
}
