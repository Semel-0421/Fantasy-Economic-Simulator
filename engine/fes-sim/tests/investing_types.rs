//! Households, houses and the crown place their savings by type (dispositions design I1 to I7, plan
//! P-a, P-m, P-q).
use crate::common::{
    assert_conserved, assert_saved_and_loaded,
    bank_kit::{self, banks, continent, facility, issue, refs, savers, with, NATION},
    build_sample, fiscal,
    metals::set_turn,
};
use fes_core::{DetRandom, Fx};
use fes_data::config::DispositionRules;
use fes_data::money::LEAST_BOND_PART;
use fes_sim::agents::asset_markets::AssetMarketSystem;
use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use fes_sim::agents::bond_desk::{allotment, group_holder, offered, offers_of, raise, resell};
use fes_sim::agents::credit::{BondOffers, BondTable};
use fes_sim::agents::dispositions::{Dispositions, Investing};
use fes_sim::agents::investing::{
    self, crown_holder, fund_move, holder_house, house_holder, FundMove,
};
use fes_sim::agents::local_rule::{needs, LocalRule};
use fes_sim::agents::private_banks::fund::{
    chosen_fund, fund_bank, fund_holder, redeem, subscribe, units_for, units_held, worth_of,
    FundTable, FundUnits,
};
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::private_banks::term::TermDeposits;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::ventures::household_shares;
use fes_sim::agents::{AssetMarkets, GroupTable, NobleState, ShareTable, VentureTable};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::emergency::pay_bill;
use fes_sim::economy::national_credibility::{count_entrusted, GroupDeposits};
use fes_sim::economy::treasure::{Treasure, TreasureSystem};
use fes_sim::economy::{
    fiscal::{week_receipts, Fiscal},
    HouseholdCash,
};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::{Simulation, System, WorldState};

const NATION_ID: i32 = NATION as i32;
const STATE: i32 = !NATION_ID;
const CROWN: Account = Account::CrownPurse(NATION_ID);
const TREND: u8 = 0;
const VALUE: u8 = 1;
const SAFE: u8 = 2;
const ALL: [u8; 3] = [TREND, VALUE, SAFE];
/// Every type but the trend acts on it: value buys and safe sells.
const CALM: (i64, i64) = (0, 1_000);
const UNIT: i64 = 100;

/// A nation whose market is calm and where everybody follows the trend, so nobody moves.
struct Nation {
    sim: Simulation,
    /// A noble house of it, and the king's.
    house: i32,
    royal: i32,
    fund: usize,
}

impl Nation {
    fn new() -> Self {
        Self::with_config(&[])
    }

    fn with_config(rows: &[&str]) -> Self {
        Self::of(build_sample(rows))
    }

    fn of(mut sim: Simulation) -> Self {
        let r = refs(&sim);
        let royal = r.banks.nation_node(r.nodes, NATION_ID);
        let nobles = sim.world().get::<NobleState>();
        let own = |&n: &i32| n != royal && r.banks.nation_of(r.nodes, n) == NATION_ID;
        let house = nobles.houses(r.nodes).find(own).expect("a noble house");
        let config = &sim.context().services.database.config;
        let fund = chosen_fund(sim.world(), config, NATION_ID).expect("a fund");
        let types = sim.context_mut().world.get_mut::<Dispositions>();
        types.household.fill(TREND);
        types.house.fill(TREND);
        let mut nation = Self {
            sim,
            house,
            royal,
            fund,
        };
        nation.mood(CALM);
        nation
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    /// What every stock market showed at the last quarter's close, in permille.
    fn mood(&mut self, (expectation, premium): (i64, i64)) {
        let markets = self.world().get_mut::<AssetMarkets>();
        let raw = |permille| Fx::from_permille(permille).raw();
        markets.expectation.fill(raw(expectation));
        markets.quarter_premium.fill(raw(premium));
    }

    fn follow(&mut self, house: i32, kind: u8) {
        self.world().get_mut::<Dispositions>().house[house as usize] = kind;
    }

    fn earned(&mut self, coins: i64) {
        self.house_earned(self.house, coins);
    }

    fn house_earned(&mut self, house: i32, coins: i64) {
        self.world().get_mut::<LocalRule>().income_last[house as usize] = coins;
    }

    /// Two of its houses that trade in the year's first week, the lower node first.
    fn pair(&self) -> [i32; 2] {
        let r = refs(&self.sim);
        let nobles = self.sim.world().get::<NobleState>();
        let own = |&n: &i32| n % 13 == 0 && r.banks.nation_of(r.nodes, n) == NATION_ID;
        let mut houses = nobles.houses(r.nodes).filter(own);
        std::array::from_fn(|_| houses.next().expect("two houses of one week"))
    }

    /// Leaves `coins` in the purse, the change counted as issued.
    fn fill(&mut self, purse: Account, coins: i64) {
        let had = cash(&self.sim, purse);
        let world = self.world();
        *match purse {
            Account::Noble(n) => &mut world.get_mut::<NobleState>().cash[n as usize],
            Account::Households(n) => &mut world.get_mut::<HouseholdCash>().cash[n as usize],
            Account::CrownPurse(n) => &mut world.get_mut::<Fiscal>().crown[n as usize],
            other => panic!("{other:?}"),
        } = coins;
        issue(&mut self.sim, coins - had);
    }

    /// Gives the holder that many units and leaves its purse empty.
    fn give_units(&mut self, holder: Account, units: i64) {
        self.fill(holder, units * UNIT);
        let fund = self.fund;
        let bought = subscribe(self.world(), fund, holder, units * UNIT);
        assert_eq!((bought, cash(&self.sim, holder)), (units, 0));
    }

    fn units(&self, holder: Account) -> i64 {
        units_held(self.sim.world(), self.fund, holder)
    }

    fn invest(&mut self, turn: i32) {
        set_turn(&mut self.sim, turn);
        investing::step(self.sim.context_mut());
    }

    fn offers(&self) -> &BondOffers {
        self.sim.context().services.get::<BondOffers>()
    }

    /// The purse, its id as a holder and its first week of trading.
    fn purses(&self) -> [(Account, i32, i32); 3] {
        let house = |node| (Account::Noble(node), house_holder(node), node % 13);
        let crown = (CROWN, crown_holder(NATION_ID), NATION_ID % 13);
        [house(self.house), house(self.royal), crown]
    }

    /// The treasury's target, up to which the crown keeps its purse.
    fn target(&self) -> i64 {
        fiscal::wallet_of(&self.sim, NATION) - fiscal::raw_excess_of(&self.sim, NATION)
    }

    /// Runs `sale` with this week's offers after groups took theirs back and funds lost their coins.
    fn alone<R>(
        &mut self,
        sale: impl FnOnce(&mut WorldState, &mut BondOffers, &fes_data::SimulationConfig, i32) -> R,
    ) -> R {
        let turn = self.sim.turn();
        let mut offers = self.offers().clone();
        let result = with(&mut self.sim, |world, config| {
            fiscal::drain_funds(world, NATION);
            offers_of(&mut offers, world, config, turn);
            offers.groups.fill(0);
            sale(world, &mut offers, config, turn)
        });
        *self.sim.context_mut().services.get_mut::<BondOffers>() = offers;
        result
    }

    /// A new issue that only houses and the crown can buy.
    fn issue_bonds(&mut self, issuer: i32, payee: Account, amount: i64) -> i64 {
        let payment = (payee, amount);
        self.alone(|w, offers, c, turn| raise(w, offers, c, turn, issuer, NATION_ID, payment))
    }

    fn face(&self, issuer: i32, holder: i32) -> i64 {
        let bonds = self.sim.world().get::<BondTable>();
        let rows =
            (0..bonds.count()).filter(|&r| (bonds.issuer[r], bonds.holder[r]) == (issuer, holder));
        rows.map(|r| bonds.face[r]).sum()
    }

    fn a_company(&mut self) -> i32 {
        match savers(&mut self.sim, 1, 0)[0] {
            Account::Group(group) => group,
            other => panic!("{other:?}"),
        }
    }
}

fn cash(sim: &Simulation, purse: Account) -> i64 {
    match purse {
        Account::CrownPurse(nation) => fiscal::crown_of(sim, nation as usize),
        other => bank_kit::cash(sim, other),
    }
}

fn config(sim: &Simulation) -> &fes_data::SimulationConfig {
    &sim.context().services.database.config
}

fn rules(sim: &Simulation) -> &DispositionRules {
    &config(sim).dispositions
}

fn reload(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &sim.save())
}

#[test]
fn each_type_answers_the_stored_figures() {
    use {FundMove::*, Investing::*};
    let sim = build_sample(&[]);
    for (kind, expectation, premium, want) in [
        (Trend, 1, 1500, Buy),
        (Trend, 0, 900, Hold),
        (Trend, -1, 900, Sell),
        (Value, -50, 1000, Buy),
        (Value, 50, 1100, Hold),
        (Value, 50, 1200, Sell),
        (Safe, 50, 900, Sell),
    ] {
        let [expectation, premium] = [expectation, premium].map(Fx::from_permille);
        let answer = fund_move(kind, expectation, premium, rules(&sim));
        assert_eq!(answer, want, "{kind:?} at {expectation:?}, {premium:?}");
    }
}

#[test]
fn a_quarter_of_the_units_goes_in_one_week_of_the_quarter() {
    let mut n = Nation::new();
    let homes = &n.sim.world().get::<HouseholdCash>().cash;
    let town = (0..homes.len() as i32)
        .filter(|&t| refs(&n.sim).banks.nation_of(refs(&n.sim).nodes, t) == NATION_ID)
        .find(|&t| homes[t as usize] > 0)
        .expect("a town with money");
    let holders = [Account::Noble(n.house), Account::Households(town)];
    for holder in holders {
        n.give_units(holder, 100);
    }
    n.follow(n.house, SAFE);
    n.earned(0);
    n.world().get_mut::<Dispositions>().household[town as usize] = SAFE;
    n.world().get_mut::<HouseholdCash>().desired[town as usize] = 0;
    let mut sold = [[0; 13]; 2];
    for week in 0..13 {
        let before = holders.map(|holder| n.units(holder));
        set_turn(&mut n.sim, week);
        run_alone(&mut PrivateBankSystem, n.sim.context_mut()).unwrap();
        for (i, holder) in holders.into_iter().enumerate() {
            sold[i][week as usize] = before[i] - n.units(holder);
        }
    }
    let in_week =
        |node: i32| std::array::from_fn(|week| if week as i32 == node % 13 { 25 } else { 0 });
    assert_eq!(sold, [in_week(n.house), in_week(town)]);
}

#[test]
fn a_part_of_a_unit_is_given_back_as_a_whole_one() {
    let mut n = Nation::new();
    let house = Account::Noble(n.house);
    n.give_units(house, 5);
    n.follow(n.house, SAFE);
    n.earned(0);
    n.invest(n.house % 13);
    assert_eq!(n.units(house), 3);
}

#[test]
fn households_buy_by_type() {
    for (kind, buys) in [(TREND, false), (VALUE, true), (SAFE, false)] {
        let mut n = Nation::new();
        let home = n.royal;
        n.fill(Account::Households(home), 10_000_000);
        n.world().get_mut::<Dispositions>().household[home as usize] = kind;
        run_alone(&mut PrivateBankSystem, n.sim.context_mut()).unwrap();
        assert_eq!(n.units(Account::Households(home)) > 0, buys, "type {kind}");
        let flow = &n.sim.world().get::<AssetMarkets>().invest_flow;
        assert_eq!(flow[continent(&n.sim)] > 0, buys, "type {kind}");
    }
}

#[test]
fn half_of_what_lies_above_the_keep_is_placed() {
    for i in 0..3 {
        let mut n = Nation::new();
        let (purse, _, week) = n.purses()[i];
        let keep = if purse == CROWN { n.target() } else { 0 };
        assert!(purse != CROWN || keep > 0);
        n.earned(0);
        let royal = n.royal as usize;
        n.world().get_mut::<LocalRule>().income_last[royal] = 0;
        for house in [n.house, n.royal] {
            n.follow(house, VALUE);
        }
        n.fill(purse, keep + 1_000_000);
        n.invest(week);
        assert_eq!(n.units(purse) * UNIT, 500_000, "{purse:?}");
        assert_eq!(cash(&n.sim, purse), keep + 500_000);
        assert_conserved(&n.sim, "after the purchase");
    }
}

#[test]
fn a_short_house_redeems_whatever_its_type() {
    for kind in ALL {
        let mut n = Nation::new();
        let (house, week) = (Account::Noble(n.house), n.house % 13);
        n.give_units(house, 1_000);
        n.follow(n.house, kind);
        n.mood((50, 1_000));
        n.earned(52_000);
        n.fill(house, 1_000);
        n.invest(week);
        let config = &n.sim.context().services.database.config;
        let gap = needs(n.sim.world(), config, n.house) - cash(&n.sim, house);
        assert!((0..UNIT).contains(&gap), "type {kind}: {gap} short");
        let left = n.units(house);
        n.fill(house, 0);
        n.invest(week + 1);
        assert_eq!(n.units(house), left, "not its week");
    }
}

#[test]
fn a_safe_house_is_paid_interest_on_its_bonds() {
    let mut n = Nation::new();
    let (house, id) = (Account::Noble(n.house), house_holder(n.house));
    n.follow(n.house, SAFE);
    n.earned(0);
    n.fill(house, 1_000_000);
    n.invest(n.house % 13);
    assert_eq!(n.offers().nobles[n.house as usize], 500_000);
    let wallet = fiscal::wallet(NATION);
    assert_eq!(n.issue_bonds(STATE, wallet, 100_000), 100_000);
    assert_eq!((n.face(STATE, id), cash(&n.sim, house)), (100_000, 900_000));
    assert_eq!(n.offers().nobles[n.house as usize], 400_000);
    let paid = fiscal::serve(&mut n.sim);
    let interest = paid.iter().filter(|r| r.kind == TransferKind::Interest);
    let to_house = |r: &&fes_sim::stats::Record| r.payee == house && r.amount > 0;
    assert_eq!(interest.clone().filter(to_house).count(), 1);
    assert!(interest.clone().all(|r| r.payee == house), "{paid:?}");
    assert_eq!(
        cash(&n.sim, house),
        900_000 + fiscal::net_flow(&paid, house)
    );
}

#[test]
fn a_short_safe_house_sells_its_bonds() {
    let mut n = Nation::new();
    let (house, id) = (Account::Noble(n.house), house_holder(n.house));
    savers(&mut n.sim, 3, 10_000_000);
    n.follow(n.house, SAFE);
    n.earned(52_000);
    n.fill(house, 0);
    fiscal::add_state_bond(&mut n.sim, NATION, id, 100_000);
    n.invest(n.house % 13);
    let config = &n.sim.context().services.database.config;
    let needed = needs(n.sim.world(), config, n.house);
    assert!(needed > LEAST_BOND_PART);
    assert_eq!(cash(&n.sim, house), needed);
    assert_eq!(n.face(STATE, id), 100_000 - needed);
    assert_conserved(&n.sim, "after the resale");
}

/// The tax comes in the first week of a year, after the week's investing, and 2% of the purse is
/// spent each week.
#[test]
fn a_yearly_tax_is_placed_once_and_not_sold_back() {
    const TAX: i64 = 520_000;
    // Half of what is left above the keep of 390_000 in the house's first week after the tax.
    for (week, first) in [(0, 49), (1, 598)] {
        let mut n = Nation::new();
        n.house += week;
        assert_eq!(n.house % 13, week);
        let house = Account::Noble(n.house);
        n.mood((50, 1_500));
        n.earned(TAX);
        n.fill(house, 0);
        let mut bought = [const { Vec::new() }; 3];
        for turn in 0..3 * 52 {
            let before = n.units(house);
            n.invest(turn);
            let units = n.units(house) - before;
            assert!(units >= 0, "{units} sold in week {turn}");
            if units > 0 {
                bought[turn as usize / 52].push(units);
            }
            let tax = if turn % 52 == 0 { TAX } else { 0 };
            n.fill(house, (cash(&n.sim, house) + tax) * 98 / 100);
        }
        assert_eq!(bought[0], [first]);
        assert!(bought.iter().all(|year| year[0] >= first), "{bought:?}");
    }
}

#[test]
fn a_house_of_the_years_first_week_sells_nothing_right_before_its_tax() {
    let kept = ["agents.private_banks", "agents.income_tax"];
    let mut n = Nation::of(fiscal::world_of_systems(&kept, &[]));
    let (house, id) = (Account::Noble(n.house), house_holder(n.house));
    assert_eq!(n.house % 13, 0);
    savers(&mut n.sim, 3, 10_000_000);
    n.give_units(house, 1_000);
    fiscal::add_state_bond(&mut n.sim, NATION, id, 100_000);
    for turn in [52, 104] {
        set_turn(&mut n.sim, turn - 1);
        n.sim.step().unwrap();
        n.earned(520_000);
        n.fill(house, 0);
        n.fill(Account::Households(n.house), 10_000_000 * i64::from(turn));
        assert!(needs(n.sim.world(), config(&n.sim), n.house) > 0);
        n.sim.step().unwrap();
        assert_eq!((n.units(house), n.face(STATE, id)), (1_000, 100_000));
        assert!(cash(&n.sim, house) > 0, "the tax of week {turn}");
    }
}

/// The trade of two houses in one week, with the first role on the lower and on the higher node.
fn on_either_side<R: PartialEq + std::fmt::Debug>(trade: impl Fn(Nation, [i32; 2]) -> R) -> R {
    let [here, there] = [false, true].map(|swapped| {
        let mut n = Nation::new();
        let mut pair = n.pair();
        if swapped {
            pair.reverse();
        }
        for house in pair {
            n.house_earned(house, 0);
        }
        trade(n, pair)
    });
    assert_eq!(here, there, "the order of the houses");
    here
}

#[test]
fn a_short_house_sells_its_bonds_to_a_safe_one() {
    let trade = on_either_side(|mut n, [safe, short]| {
        n.follow(safe, SAFE);
        n.house_earned(short, 52_000);
        fiscal::add_state_bond(&mut n.sim, NATION, house_holder(short), 100_000);
        fiscal::drain_buyers(&mut n.sim, NATION);
        n.fill(Account::Noble(safe), 1_000_000);
        n.fill(Account::Noble(short), 0);
        n.invest(13);
        [safe, short].map(|house| {
            let coins = cash(&n.sim, Account::Noble(house));
            (coins, n.face(STATE, house_holder(house)))
        })
    });
    assert_eq!(trade, [(970_750, 29_250), (29_250, 70_750)]);
}

/// At empty funds a house buys units for 50,000 and another gives back a quarter of its 1,000.
fn trade_units(n: &mut Nation, [buyer, seller]: [i32; 2]) {
    n.follow(buyer, VALUE);
    n.follow(seller, SAFE);
    n.give_units(Account::Noble(seller), 1_000);
    fiscal::drain_buyers(&mut n.sim, NATION);
    n.fill(Account::Noble(buyer), 100_000);
    n.invest(13);
}

#[test]
fn a_seller_of_units_is_paid_from_what_the_week_brings_in() {
    let trade = on_either_side(|mut n, pair| {
        trade_units(&mut n, pair);
        let purses = pair.map(Account::Noble);
        purses.map(|house| (cash(&n.sim, house), n.units(house)))
    });
    assert_eq!(trade, [(50_000, 500), (25_000, 750)]);
}

#[test]
fn the_funds_offer_what_they_hold_after_the_houses_traded() {
    let offered = on_either_side(|mut n, pair| {
        trade_units(&mut n, pair);
        let (turn, mut offers) = (n.sim.turn(), n.offers().clone());
        with(&mut n.sim, |w, c| {
            offered(&mut offers, w, c, turn, NATION_ID, STATE)
        })
    });
    assert_eq!(offered, 50_000 - 25_000);
}

/// A sale in the week in which a house empties the funds and another offers 100,000.
fn after_emptied_funds<R: PartialEq + std::fmt::Debug>(sale: impl Fn(&mut Nation, i32) -> R) -> R {
    on_either_side(|mut n, [safe, seller]| {
        n.follow(safe, SAFE);
        n.house_earned(seller, 520_000);
        fiscal::drain_buyers(&mut n.sim, NATION);
        n.give_units(Account::Noble(seller), 1_000);
        n.fill(Account::Noble(safe), 200_000);
        n.invest(13);
        assert_eq!(cash(&n.sim, Account::Noble(seller)), 100_000);
        sale(&mut n, house_holder(safe))
    })
}

#[test]
fn a_state_sells_its_whole_issue_after_a_fund_was_emptied() {
    let sold = after_emptied_funds(|n, lender| {
        fiscal::give_expected(&mut n.sim, NATION, 10_000_000_000);
        fiscal::drain_wallet(&mut n.sim, NATION);
        n.fill(CROWN, 0);
        pay_bill(n.sim.context_mut(), NATION, 100_000);
        (n.face(STATE, lender), fiscal::unsold_of(&n.sim, NATION))
    });
    assert_eq!(sold, (100_000, 0));
}

#[test]
fn a_company_raises_all_it_needs_after_a_fund_was_emptied() {
    let raised = after_emptied_funds(|n, _| {
        let (of, turn) = (n.a_company(), n.sim.turn());
        let (config, mut offers) = (config(&n.sim).clone(), n.offers().clone());
        let sale = (Account::Group(of), 100_000);
        raise(n.world(), &mut offers, &config, turn, of, NATION_ID, sale)
    });
    assert_eq!(raised, 100_000);
}

#[test]
fn more_coins_than_units_can_count_buy_the_most() {
    assert_eq!(units_for(i64::MAX, 1), i64::MAX);
}

#[test]
fn no_royal_purse_buys_its_states_bonds_and_no_house_holds_a_term_deposit() {
    let mut n = Nation::new();
    let company = n.a_company();
    for house in [n.house, n.royal] {
        n.follow(house, SAFE);
    }
    let keep = n.target();
    for (i, (purse, holder, week)) in n.purses().into_iter().enumerate() {
        n.fill(purse, keep + 100_000_000);
        n.invest(week + 13 * i as i32);
        let wallet = fiscal::wallet(NATION);
        let mut buyers = |issuer, resale| {
            let (of, sale) = ((issuer, NATION_ID), (wallet, 1_000_000));
            let parts = n.alone(|w, offers, c, _| allotment(w, offers, c, of, sale, resale));
            parts.iter().map(|part| part.0).collect::<Vec<i32>>()
        };
        for resale in [false, true] {
            assert_eq!(buyers(company, resale), [holder], "{purse:?}");
            let lenders = vec![holder; usize::from(i == 0)];
            assert_eq!(buyers(STATE, resale), lenders, "{purse:?}");
        }
    }
    run_alone(&mut PrivateBankSystem, n.sim.context_mut()).unwrap();
    let holders = &n.sim.world().get::<TermDeposits>().holder;
    let sovereign = |h: &Account| matches!(h, Account::Noble(_) | Account::CrownPurse(_));
    assert!(!holders.is_empty() && !holders.iter().any(sovereign));
}

#[test]
fn a_safe_kings_purses_buy_company_bonds() {
    let mut n = Nation::new();
    let company = n.a_company();
    n.follow(n.royal, SAFE);
    let keep = n.target();
    let mut kings = [n.purses()[1], n.purses()[2]];
    kings.sort_by_key(|king| king.2);
    for (purse, holder, week) in kings {
        n.fill(purse, keep + 100_000_000);
        n.invest(week);
        let raised = n.issue_bonds(company, Account::Group(company), 100_000);
        assert_eq!((raised, n.face(company, holder)), (100_000, 100_000));
    }
    n.sim.step().unwrap();
    let records = fiscal::turn_records(&n.sim);
    for (purse, ..) in kings {
        let interest = records.iter().filter(|r| {
            (r.payer, r.payee, r.kind) == (Account::Group(company), purse, TransferKind::Interest)
        });
        assert!(interest.map(|r| r.amount).sum::<i64>() > 0, "{purse:?}");
    }
}

#[test]
fn repaid_principal_is_no_income_of_the_crown() {
    let mut n = Nation::new();
    let company = n.a_company();
    n.follow(n.royal, SAFE);
    n.fill(CROWN, n.target() + 100_000_000);
    n.invest(NATION_ID % 13);
    let lender = Account::Group(company);
    assert_eq!(n.issue_bonds(company, lender, 100_000), 100_000);
    let received = |n: &Nation| n.sim.world().get::<Fiscal>().crown_received[NATION];
    let before = received(&n);
    n.sim.step().unwrap();
    let records = fiscal::turn_records(&n.sim);
    let paid = |kind| -> i64 {
        let of_kind = records
            .iter()
            .filter(|r| (r.payee, r.kind) == (CROWN, kind));
        of_kind.map(|r| r.amount).sum()
    };
    let interest = paid(TransferKind::Interest);
    assert!(interest > 0 && paid(TransferKind::BondRedeem) > 0);
    assert_eq!(received(&n) - before, interest);
}

#[test]
fn a_bond_sold_and_a_unit_given_back_are_no_income_of_the_crown() {
    let mut n = Nation::new();
    let (company, fund) = (n.a_company(), n.fund);
    savers(&mut n.sim, 3, 10_000_000);
    n.give_units(CROWN, 100);
    let given = redeem(n.world(), fund, CROWN, 1);
    n.world()
        .get_mut::<BondTable>()
        .add(company, crown_holder(NATION_ID), 100_000);
    let row = n.sim.world().get::<BondTable>().count() - 1;
    let turn = n.sim.turn();
    let sold = with(&mut n.sim, |world, config| {
        let mut offers = BondOffers::default();
        offers_of(&mut offers, world, config, turn);
        let of = (turn, company, NATION_ID);
        resell(world, &mut offers, config, of, (CROWN, 100_000), row)
    });
    assert!(sold > 0 && given > 0, "{sold} {given}");
    assert_eq!(cash(&n.sim, CROWN), sold + given);
    assert_eq!(week_receipts(n.world()).crown_income[NATION], 0);
}

/// What it gives back when the treasury needs coins comes with G10.
#[test]
fn the_crown_sells_for_the_treasury_and_not_for_treasure() {
    for kind in ALL {
        let mut n = Nation::new();
        n.follow(n.royal, kind);
        n.give_units(CROWN, 100);
        n.fill(CROWN, 10);
        let short = -fiscal::raw_excess_of(&n.sim, NATION);
        if short > 0 {
            fiscal::pay_wallet(&mut n.sim, NATION, short, TransferKind::InternalFunding);
        }
        n.mood((-50, 1_500));
        n.invest(NATION_ID % 13);
        assert_eq!((n.units(CROWN), cash(&n.sim, CROWN)), (100, 10));
    }
}

#[test]
fn buying_lifts_and_selling_presses_the_next_price() {
    let week_of = |kind, rows: &[&str]| {
        let mut n = Nation::with_config(rows);
        let house = Account::Noble(n.house);
        let c = continent(&n.sim);
        n.give_units(house, 4_000);
        n.follow(n.house, kind);
        n.earned(0);
        n.fill(house, 1_000_000);
        n.invest(n.house % 13);
        let flow = n.sim.world().get::<AssetMarkets>().invest_flow[c];
        run_alone(&mut AssetMarketSystem::default(), n.sim.context_mut()).unwrap();
        let markets = n.sim.world().get::<AssetMarkets>();
        assert_eq!(markets.invest_flow[c], 0, "it starts over each week");
        (flow, markets.premium[c])
    };
    let [held, bought, sold] = [TREND, VALUE, SAFE].map(|kind| week_of(kind, &[]));
    assert_eq!([held.0, bought.0, sold.0], [0, 500_000 / 4, -100_000 / 4]);
    assert!(
        sold.1 < held.1 && held.1 < bought.1,
        "{sold:?} {held:?} {bought:?}"
    );
    let still = [
        "market.credit_share_permille,0",
        "market.momentum_permille,0",
    ];
    assert_eq!(week_of(VALUE, &still).0, 500_000 / 4);
}

fn credit_weight(sim: &Simulation) -> Fx {
    let config = &sim.context().services.database.config;
    config.market_credit_weight
}

/// The next premium of the calm stock market from one, and the direct holdings' value, with
/// these coins sold short, placed by type and in the funds.
fn priced(n: &mut Nation, (short, placed, funds): (i64, i64, i64)) -> (Fx, i64) {
    let c = continent(&n.sim);
    let markets = n.world().get_mut::<AssetMarkets>();
    markets.premium[c] = Fx::ONE.raw();
    (markets.short_flow[c], markets.invest_flow[c]) = (short, placed);
    markets.fund_worth[c] = funds;
    let mut system = AssetMarketSystem::default();
    run_alone(&mut system, n.sim.context_mut()).unwrap();
    let markets = n.sim.world().get::<AssetMarkets>();
    assert_eq!((markets.invest_flow[c], markets.fund_worth[c]), (0, 0));
    let direct = system
        .live_values()
        .into_iter()
        .find(|value| value.name == "AssetMarketSystem.market_value");
    (Fx::from_raw(markets.premium[c]), direct.unwrap().values[c])
}

#[test]
fn only_what_is_placed_by_type_is_weighed_against_the_funds_too() {
    let mut n = Nation::with_config(&["market.credit_share_permille,0"]);
    let share = facility(&n.sim, 0);
    let homes = households_holder(NATION_ID);
    n.world().get_mut::<ShareTable>().add(share, homes, 100);
    let direct = priced(&mut n, (0, 0, 0)).1;
    let coins = direct / 100;
    assert!(coins > 100);
    let weight = credit_weight(&n.sim);
    let moved = |coins, by| weight * Fx::from_ratio(coins, by);
    let large = 9 * direct;
    for (week, change) in [
        ((0, coins, 0), moved(coins, direct)),
        ((0, coins, large), moved(coins, 10 * direct)),
        ((-coins, 0, 0), moved(-coins, direct)),
        ((-coins, 0, large), moved(-coins, direct)),
        (
            (-coins, coins, large),
            moved(-coins, direct) + moved(coins, 10 * direct),
        ),
    ] {
        assert_eq!(priced(&mut n, week).0, Fx::ONE + change, "{week:?}");
    }
}

#[test]
fn a_market_without_direct_holders_moves_by_its_funds_alone() {
    let mut n = Nation::with_config(&["market.credit_share_permille,0"]);
    n.world().get_mut::<ShareTable>().count.fill(0);
    with(&mut n.sim, |world, config| {
        for v in 0..world.get::<VentureTable>().count() {
            let rest = household_shares(world, config, v);
            world.get_mut::<VentureTable>().player_shares[v] += rest;
        }
    });
    let weight = credit_weight(&n.sim);
    assert_eq!(priced(&mut n, (0, 1_000, 0)), (Fx::ONE, 0));
    let change = weight * Fx::from_ratio(1_000, 100_000);
    assert_eq!(priced(&mut n, (0, 1_000, 100_000)), (Fx::ONE + change, 0));
}

#[test]
fn the_funds_are_weighed_before_the_week_buys() {
    let mut n = Nation::new();
    let (c, house) = (continent(&n.sim), Account::Noble(n.house));
    n.give_units(house, 4_000);
    n.earned(0);
    n.fill(Account::Households(n.royal), 10_000_000);
    let types = n.world().get_mut::<Dispositions>();
    types.household.fill(VALUE);
    types.house.fill(VALUE);
    let before = n.sim.world().get::<FundTable>().units.clone();
    run_alone(&mut PrivateBankSystem, n.sim.context_mut()).unwrap();
    let funds = n.sim.world().get::<FundTable>();
    let flow = |n: &Nation| n.sim.world().get::<AssetMarkets>().invest_flow[c];
    let by_homes = flow(&n);
    assert!(by_homes > 0);
    let of_continent = |fund: &usize| {
        let nation = n
            .sim
            .world()
            .get::<PrivateBanks>()
            .nation_of(funds.bank[*fund]);
        fiscal::continent_of(&n.sim, nation as usize) == c
    };
    let worth = |fund: usize| worth_of(before[fund], funds.price[fund]);
    let sum: i64 = (0..funds.count()).filter(of_continent).map(worth).sum();
    let weighed = |n: &Nation| n.sim.world().get::<AssetMarkets>().fund_worth[c];
    assert!(sum > 0);
    assert_eq!(weighed(&n), sum);
    n.fill(house, 1_000_000);
    n.invest(n.house % 13);
    assert!(flow(&n) > by_homes);
    assert_eq!(weighed(&n), sum);
}

#[test]
fn an_investment_buys_no_treasure() {
    let nothing = |_: &mut Nation| {};
    let units = |n: &mut Nation| {
        let (fund, house) = (n.fund, Account::Noble(n.house));
        assert!(subscribe(n.world(), fund, house, 1_000) > 0);
    };
    let offer = |n: &mut Nation| {
        let house = n.house as usize;
        n.alone(|_, offers, _, _| offers.nobles[house] = 1_000);
    };
    let new_bonds = |n: &mut Nation| {
        offer(n);
        assert_eq!(n.issue_bonds(STATE, fiscal::wallet(NATION), 1_000), 1_000);
    };
    let old_bonds = |n: &mut Nation| {
        offer(n);
        let group = n.a_company();
        fiscal::add_state_bond(&mut n.sim, NATION, group_holder(group), 1_000);
        let row = *fiscal::state_row_indices(&n.sim, NATION).last().unwrap();
        let sale = (Account::Group(group), 1_000);
        let sold =
            n.alone(|w, offers, c, turn| resell(w, offers, c, (turn, STATE, NATION_ID), sale, row));
        assert_eq!((sold, n.face(STATE, house_holder(n.house))), (1_000, 1_000));
    };
    let ways: [&dyn Fn(&mut Nation); 4] = [&nothing, &units, &new_bonds, &old_bonds];
    let weeks = ways.map(|place| {
        let mut n = Nation::new();
        let house = Account::Noble(n.house);
        n.fill(house, 1_000_000);
        let homes = Account::Households(n.house);
        let wage = transfer(n.world(), house, homes, 50_000, TransferKind::Wage);
        place(&mut n);
        let before = cash(&n.sim, house);
        run_alone(&mut TreasureSystem, n.sim.context_mut()).unwrap();
        let outflow = n.sim.world().get::<Treasure>().last_outflow[n.house as usize];
        let spent = before - cash(&n.sim, house);
        assert_eq!(outflow, wage + spent);
        spent
    });
    assert_eq!(weeks, [weeks[0]; 4]);
}

#[test]
fn the_unit_index_equals_a_scan() {
    fn assert_index(sim: &Simulation) {
        let units = sim.world().get::<FundUnits>();
        let mut held = std::collections::BTreeMap::new();
        for (row, key) in units
            .fund
            .iter()
            .copied()
            .zip(units.holder.iter().copied())
            .enumerate()
        {
            assert_eq!(units.row(key.0 as usize, key.1), Some(row));
            *held.entry(key).or_insert(0) += units.units[row];
        }
        for ((fund, holder), count) in held {
            assert_eq!(units_held(sim.world(), fund as usize, holder), count);
        }
    }
    let mut n = Nation::new();
    let holders: Vec<Account> = [n.royal, n.house]
        .into_iter()
        .flat_map(|node| [Account::Households(node), Account::Noble(node)])
        .chain([CROWN])
        .collect();
    for &holder in &holders {
        n.fill(holder, 10_000_000);
    }
    let funds = banks(&n.sim).map(|bank| n.sim.world().get::<FundTable>().of_bank(bank).unwrap());
    let stranger = Account::Player(0);
    assert_eq!(
        n.sim.world().get::<FundUnits>().row(funds[0], stranger),
        None
    );
    let mut rng = DetRandom::new(7);
    for _ in 0..200 {
        let holder = holders[rng.next_int(holders.len() as i32) as usize];
        let fund = funds[rng.next_int(2) as usize];
        let amount = i64::from(rng.next_int(100_000));
        if rng.next_int(2) == 0 {
            subscribe(n.world(), fund, holder, amount);
        } else {
            redeem(n.world(), fund, holder, amount / UNIT);
        }
        assert_index(&n.sim);
    }
    assert_eq!(
        n.sim.world().get::<FundUnits>().fund.len(),
        2 * holders.len()
    );
    assert_index(&reload(&n.sim).unwrap());
}

#[test]
fn house_ids_meet_no_other_holder() {
    let sim = build_sample(&[]);
    let nodes = refs(&sim).nodes.count() as i32;
    let nations = refs(&sim).banks.nation_count(refs(&sim).nodes);
    let groups = sim.world().get::<GroupTable>().count() as i32;
    let others = (0..groups)
        .flat_map(|g| [g, group_holder(g), fund_holder(g)])
        .chain((0..nations).flat_map(|n| [households_holder(n), crown_holder(n)]))
        .chain((0..nodes).chain([PLAYER_HOLDER, i32::MAX]));
    let others: std::collections::BTreeSet<i32> = others.collect();
    assert!(others.iter().all(|&id| holder_house(id).is_none()));
    for node in 0..nodes {
        let id = house_holder(node);
        assert_eq!((holder_house(id), fund_bank(id)), (Some(node), None));
        assert!(!others.contains(&id));
    }
    for nation in 0..nations {
        assert_eq!(fund_bank(crown_holder(nation)), None);
    }
}

#[test]
fn national_credibility_ignores_what_houses_hold() {
    let counted = |invested| {
        let mut n = Nation::new();
        for (purse, ..) in n.purses() {
            n.fill(purse, 1_000_000);
            let fund = n.fund;
            subscribe(n.world(), fund, purse, invested);
        }
        let deposits = GroupDeposits::of(n.sim.world());
        with(&mut n.sim, |w, c| count_entrusted(w, c, &deposits));
        let book = n.sim.world().get::<Credibility>();
        (book.entrusted_sum.clone(), book.group_custody_sum.clone())
    };
    assert_eq!(counted(0), counted(1_000_000));
}

/// Disclosure, statements, debt service, dividends, a save and a load meet both ids.
#[test]
fn a_quarter_runs_with_a_house_and_the_crown_among_the_holders() {
    let mut n = Nation::new();
    let company = n.a_company();
    let [house, _, crown] = n.purses();
    fiscal::add_state_bond(&mut n.sim, NATION, house.1, 1_000_000);
    let f = facility(&n.sim, 0);
    for holder in [house.1, crown.1] {
        n.world()
            .get_mut::<BondTable>()
            .add(company, holder, 100_000);
        n.world().get_mut::<ShareTable>().add(f, holder, 10);
    }
    let mut interest = [0; 2];
    for _ in 0..14 {
        n.sim.step().unwrap();
        for r in fiscal::turn_records(&n.sim) {
            if r.kind == TransferKind::Interest {
                interest[0] += i64::from(r.payee == house.0) * r.amount;
                interest[1] += i64::from(r.payee == crown.0) * r.amount;
            }
        }
    }
    assert!(interest.iter().all(|&coins| coins > 0), "{interest:?}");
    assert_conserved(&n.sim, "after the quarter");
    assert_saved_and_loaded(&n.sim);
    let mut loaded = reload(&n.sim).unwrap();
    for sim in [&mut n.sim, &mut loaded] {
        sim.step().unwrap();
    }
    assert_eq!(n.sim.world_hash(), loaded.world_hash());
}

#[test]
fn a_save_with_a_house_or_crown_there_is_not_is_refused() {
    let nodes = |w: &WorldState| w.get::<NobleState>().cash.len() as i32;
    let nations = |w: &WorldState| w.get::<Fiscal>().crown.len() as i32;
    let bond = |w: &mut WorldState, holder| w.get_mut::<BondTable>().add(STATE, holder, 100);
    let share = |w: &mut WorldState, holder| w.get_mut::<ShareTable>().add(0, holder, 1);
    let unit = |w: &mut WorldState, holder| {
        let units = w.get_mut::<FundUnits>();
        units.fund.push(0);
        units.holder.push(holder);
        units.units.push(0);
    };
    for beyond in [0, 1] {
        let spoils: [&dyn Fn(&mut WorldState); 6] = [
            &|w| bond(w, house_holder(nodes(w) - 1 + beyond)),
            &|w| bond(w, crown_holder(nations(w) - 1 + beyond)),
            &|w| share(w, house_holder(nodes(w) - 1 + beyond)),
            &|w| share(w, crown_holder(nations(w) - 1 + beyond)),
            &|w| unit(w, Account::Noble(nodes(w) - 1 + beyond)),
            &|w| unit(w, Account::CrownPurse(nations(w) - 1 + beyond)),
        ];
        for (i, spoil) in spoils.into_iter().enumerate() {
            let mut sim = build_sample(&[]);
            spoil(&mut sim.context_mut().world);
            assert_eq!(reload(&sim).is_err(), beyond == 1, "spoil {i}");
        }
    }
}
