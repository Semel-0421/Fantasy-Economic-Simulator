//! Fiscal test helpers for Plan 4c package C1b (`tests/fiscal_*.rs`). The test's own account is
//! the player's purse on the nation's continent: what a set-up puts into a wallet or takes out
//! of it goes through journal transfers with that account.
use fes_data::{DataSource, EraSpan};
use fes_sim::agents::bond_desk::{allotment, offers_of};
use fes_sim::agents::credit_system::BOND_PLAYER_HOLDER;
use fes_sim::agents::credit_system::{self, state_room, state_service_due};
use fes_sim::agents::dispositions::{Dispositions, Ruling};
use fes_sim::agents::groups::{KIND_POSTAL_BANK, KIND_TRADE_BANK};
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::private_banks::fund::FundTable;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{BankState, BondOffers, BondTable, GroupTable, PurseState};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::national_credibility::keep_level;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Simulation, SimulationBuilder};

pub fn fiscal(sim: &Simulation) -> &Fiscal {
    sim.world().get::<Fiscal>()
}

pub fn fiscal_mut(sim: &mut Simulation) -> &mut Fiscal {
    sim.context_mut().world.get_mut::<Fiscal>()
}

pub fn wallet(nation: usize) -> Account {
    Account::BankReserve(nation as i32)
}

/// The test's own account for `nation`.
pub fn own_account(sim: &Simulation, nation: usize) -> Account {
    own_account_in(sim.world(), nation)
}

pub fn own_account_in(world: &fes_sim::WorldState, nation: usize) -> Account {
    Account::Player(world.get::<PurseState>().continent_of(nation))
}

/// Moves `coins` from the households of `nation` to the test's own account.
pub fn fund_own_account(sim: &mut Simulation, nation: usize, coins: i64) {
    fund_from_homes(&mut sim.context_mut().world, nation, coins);
}

pub fn fund_from_homes(world: &mut fes_sim::WorldState, nation: usize, coins: i64) {
    let own = own_account_in(world, nation);
    let nodes = world.get::<PurseState>().nation_nodes[nation].clone();
    let mut left = coins;
    for node in nodes {
        let held = world.get::<HouseholdCash>().cash[node as usize].max(0);
        left -= transfer(
            world,
            Account::Households(node),
            own,
            left.min(held),
            TransferKind::Transfer,
        );
    }
    assert_eq!(left, 0, "the households of nation {nation} hold {coins}");
}

/// Sets `Fiscal::expected` of `nation`.
pub fn give_expected(sim: &mut Simulation, nation: usize, expected: i64) {
    fiscal_mut(sim).expected[nation] = expected;
}

pub fn fund_of(sim: &Simulation, nation: usize) -> i64 {
    fiscal(sim).fund[nation]
}

pub fn crown_of(sim: &Simulation, nation: usize) -> i64 {
    fiscal(sim).crown[nation]
}

pub fn wallet_of(sim: &Simulation, nation: usize) -> i64 {
    sim.world().get::<BankState>().reserve[nation]
}

/// Moves the whole wallet to the test's own account; the coins moved.
pub fn drain_wallet(sim: &mut Simulation, nation: usize) -> i64 {
    let held = wallet_of(sim, nation).max(0);
    take_from_wallet(sim, nation, held)
}

/// Moves `coins` of the wallet to the test's own account.
pub fn take_from_wallet(sim: &mut Simulation, nation: usize, coins: i64) -> i64 {
    let own = own_account(sim, nation);
    let world = &mut sim.context_mut().world;
    let moved = transfer(world, wallet(nation), own, coins, TransferKind::Transfer);
    assert_eq!(moved, coins, "the wallet holds {coins}");
    moved
}

/// Pays `coins` into the wallet from the test's own account under `kind`, funding the account
/// from the nation's households when it is short.
pub fn pay_wallet(sim: &mut Simulation, nation: usize, coins: i64, kind: TransferKind) {
    let own = own_account(sim, nation);
    let held = own.spendable(sim.world()).unwrap_or(0);
    if held < coins {
        fund_own_account(sim, nation, coins - held);
    }
    let world = &mut sim.context_mut().world;
    assert_eq!(transfer(world, own, wallet(nation), coins, kind), coins);
}

/// A journal transfer from the test's own account to the wallet, `TransferKind::Tax`.
pub fn pay_tax(sim: &mut Simulation, nation: usize, coins: i64) {
    pay_wallet(sim, nation, coins, TransferKind::Tax);
}

/// `BondTable::add(!nation, holder, face)`.
pub fn add_state_bond(sim: &mut Simulation, nation: usize, holder: i32, face: i64) {
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.add(!(nation as i32), holder, face);
}

/// A state bond of `nation` held by the player, who sells nothing by himself.
pub fn add_player_state_bond(sim: &mut Simulation, nation: usize, face: i64) {
    add_state_bond(sim, nation, BOND_PLAYER_HOLDER, face);
}

/// A state bond of `nation` for the player as a row of its own: duplicate holdings are legal.
pub fn push_player_state_bond(sim: &mut Simulation, nation: usize, face: i64) {
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.push_holding(!(nation as i32), BOND_PLAYER_HOLDER, face);
}

/// The nation's state rows in row order.
pub fn state_row_indices(sim: &Simulation, nation: usize) -> Vec<usize> {
    let bonds = sim.world().get::<BondTable>();
    (0..bonds.count())
        .filter(|&r| bonds.issuer[r] == !(nation as i32))
        .collect()
}

/// One pass of the debt service step alone; the journal records it wrote.
pub fn serve(sim: &mut Simulation) -> Vec<Record> {
    let start = sim.world().journal.records().len();
    let mut service = fes_sim::agents::debt_service::DebtServiceSystem;
    fes_sim::testing::run_alone(&mut service, sim.context_mut()).expect("the debt service");
    sim.world().journal.records()[start..].to_vec()
}

/// The state rows of `nation` as (face, interest, overdue), in row order.
pub fn state_rows(sim: &Simulation, nation: usize) -> Vec<(i64, i64, i64)> {
    let bonds = sim.world().get::<BondTable>();
    state_row_indices(sim, nation)
        .into_iter()
        .map(|r| (bonds.face[r], bonds.interest[r], bonds.overdue[r]))
        .collect()
}

/// What `records` paid on state bonds of `nation`: from its fund and from its wallet. The interest
/// on a ruler's loan leaves the wallet in the same kind; `lending_free` keeps it out of whole weeks.
pub fn service_paid(records: &[Record], nation: usize) -> (i64, i64) {
    let from = |payer: Account| -> i64 {
        records
            .iter()
            .filter(|r| {
                r.payer == payer
                    && matches!(r.kind, TransferKind::Interest | TransferKind::BondRedeem)
            })
            .map(|r| r.amount)
            .sum()
    };
    (from(Account::DebtFund(nation as i32)), from(wallet(nation)))
}

/// The wallet above its target, whatever the hold says.
pub fn raw_excess_of(sim: &Simulation, nation: usize) -> i64 {
    let s = &sim.context().services;
    fes_sim::agents::money_ledger::raw_state_excess(
        sim.world(),
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        &s.database.config,
        nation as i32,
    )
}

/// The nation's wallet above its target, as the world stands.
pub fn excess_of(sim: &Simulation, nation: usize) -> i64 {
    let s = &sim.context().services;
    fes_sim::agents::money_ledger::state_excess(
        sim.world(),
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        &s.database.config,
        nation as i32,
    )
}

/// The records of the turn just run: from the live journal, or at a quarter's end from the
/// archived period.
pub fn turn_records(sim: &Simulation) -> Vec<Record> {
    let turn = sim.turn() - 1;
    let of_turn = |records: &[Record]| -> Vec<Record> {
        records.iter().filter(|r| r.turn == turn).copied().collect()
    };
    if turn % 13 != 12 {
        return of_turn(sim.world().journal.records());
    }
    let period = sim.world().journal_archive.read_period(turn);
    let period = period.expect("readable").expect("a closed quarter");
    of_turn(period.journal.records())
}

/// This week's bond offers, built on a copy: the world's cache is left alone.
pub fn offers_now(sim: &Simulation) -> BondOffers {
    let mut offers = BondOffers::default();
    let config = &sim.context().services.database.config;
    offers_of(&mut offers, sim.world(), config, sim.turn());
    offers
}

/// Who would take how much of a new issue of `amount` by `nation`.
pub fn desk_split(sim: &Simulation, nation: usize, amount: i64) -> Vec<(i32, i64)> {
    let config = &sim.context().services.database.config;
    let n = nation as i32;
    allotment(
        sim.world(),
        &offers_now(sim),
        config,
        (!n, n),
        (wallet(nation), amount),
        false,
    )
}

/// The room for a sale through the desk, split over this week's buyers.
pub fn desk_room(sim: &Simulation, nation: usize) -> i64 {
    desk_room_of(sim, nation, &mut offers_now(sim))
}

/// `desk_room` with the offers of the test.
pub fn desk_room_of(sim: &Simulation, nation: usize, offers: &mut BondOffers) -> i64 {
    let config = &sim.context().services.database.config;
    credit_system::desk_room(sim.world(), offers, config, sim.turn(), nation as i32)
}

/// The room for one new holder: what `BuyBond` admits.
pub fn room_for(sim: &Simulation, nation: usize, holder: i32) -> i64 {
    let config = &sim.context().services.database.config;
    state_room(sim.world(), config, nation as i32, |x| vec![(holder, x)])
}

pub fn player_room(sim: &Simulation, nation: usize) -> i64 {
    room_for(sim, nation, BOND_PLAYER_HOLDER)
}

/// `state_service_due` with `extra` sold.
pub fn service_due(sim: &Simulation, nation: usize, extra: &[(i32, i64)]) -> i64 {
    let config = &sim.context().services.database.config;
    state_service_due(sim.world(), config, nation as i32, extra)
}

/// The pledged part of the nation's expected tax.
pub fn cap_of(sim: &Simulation, nation: usize) -> i64 {
    let pledge = sim
        .context()
        .services
        .database
        .config
        .fiscal
        .pledge_permille;
    fes_sim::economy::fiscal_math::pledge_cap(fiscal(sim).expected[nation], pledge)
}

/// The sample world in which only the debt service step runs: no other system moves a coin, so the
/// week's tax is what the test pays.
pub fn quiet_world() -> Simulation {
    quiet_world_with(&[])
}

/// `quiet_world` with config rows of its own.
pub fn quiet_world_with(rows: &[&str]) -> Simulation {
    world_of_systems(&["agents.debt_service"], rows)
}

/// The sample world with no system but those of `kept`.
pub fn world_of_systems(kept: &[&str], rows: &[&str]) -> Simulation {
    systems_of(&super::sample_config(rows), kept)
}

/// The world of `source` with no system but those of `kept`.
pub fn systems_of(source: &dyn DataSource, kept: &[&str]) -> Simulation {
    systems_in(EraSpan::FIRST, source, kept)
}

/// `systems_of` in a world that holds these eras.
pub fn systems_in(span: EraSpan, source: &dyn DataSource, kept: &[&str]) -> Simulation {
    let ids = super::build_sample(&[]).system_infos();
    let builder = SimulationBuilder::from_data_in(source, span, 42).expect("builder");
    let others = ids.into_iter().map(|(id, _, _)| id);
    others
        .filter(|id| !kept.contains(id))
        .fold(builder, |b, id| b.remove_system(id))
        .build()
        .expect("build")
}

/// The free data under seed 1; every nation expects tax and owes the player a bond.
pub fn indebted_world() -> Simulation {
    let source = fes_data::FileDataSource::new(fes_core::testing::free_data_dir());
    let mut sim = super::build(&source, 1);
    for n in 0..fiscal(&sim).nation_count() {
        give_expected(&mut sim, n, 100_000_000);
        push_player_state_bond(&mut sim, n, 1_040_000);
    }
    sim
}

/// No ruler takes interest for what he lends the state (G10), so all that its wallet pays is on
/// bonds. The loans of the weeks before the start are forgotten: an extractor's bear interest.
pub fn lending_free(mut sim: Simulation) -> Simulation {
    let world = &mut sim.context_mut().world;
    let types = world.get_mut::<Dispositions>();
    types.ruling.fill(Ruling::Matcher as u8);
    world.get_mut::<LocalRule>().loans.clear();
    sim
}

/// Credits less debits of each account of `of` in `records`.
pub fn net_flow(records: &[Record], of: Account) -> i64 {
    records
        .iter()
        .map(|r| i64::from(r.payee == of) * r.amount - i64::from(r.payer == of) * r.amount)
        .sum()
}

/// What holds after every turn of every run: the fund is no debt, the arrears are what the rows
/// say, a nation in arrears is held, and overdue principal is a part of the face.
pub fn assert_fiscal_state(sim: &Simulation, what: &str) {
    let bank = sim.world().get::<BankState>();
    for n in 0..fiscal(sim).nation_count() {
        assert!(fund_of(sim, n) >= 0, "{what}, nation {n}: the fund");
        let owed = fes_sim::agents::credit_system::state_arrears(sim.world(), n as i32);
        let arrears = fiscal(sim).arrears[n];
        assert_eq!(arrears, owed, "{what}, nation {n}: the arrears");
        assert!(arrears <= 0 || bank.held(n), "{what}, nation {n}: the hold");
        for (face, _, overdue) in state_rows(sim, n) {
            assert!(
                0 <= overdue && overdue <= face,
                "{what}, nation {n}: {overdue} of {face} overdue"
            );
        }
    }
}

/// Moves `coins` from the test's own account into the nation's crown purse.
pub fn fill_purse(sim: &mut Simulation, nation: usize, coins: i64) {
    let own = own_account(sim, nation);
    fund_own_account(sim, nation, coins);
    let world = &mut sim.context_mut().world;
    let purse = Account::CrownPurse(nation as i32);
    let kind = TransferKind::InternalFunding;
    assert_eq!(transfer(world, own, purse, coins, kind), coins);
}

/// Leaves the wallet `coins` under its target.
pub fn set_short(sim: &mut Simulation, nation: usize, coins: i64) {
    let over = raw_excess_of(sim, nation) + coins;
    if over > 0 {
        take_from_wallet(sim, nation, over);
    } else {
        pay_wallet(sim, nation, -over, TransferKind::InternalFunding);
    }
    assert_eq!(raw_excess_of(sim, nation), -coins);
}

/// What the crown's purse gave `nation` in `records`, in whatever form its king gives.
pub fn grants(records: &[Record], nation: usize) -> Vec<i64> {
    let purse = Account::CrownPurse(nation as i32);
    let forms = [TransferKind::CrownGrant, TransferKind::CrownLoan];
    records
        .iter()
        .filter(|r| forms.contains(&r.kind) && r.payer == purse)
        .inspect(|r| assert_eq!(r.payee, wallet(nation)))
        .map(|r| r.amount)
        .collect()
}

pub fn continent_of(sim: &Simulation, nation: usize) -> usize {
    sim.world().get::<PurseState>().continent_of(nation) as usize
}

/// Moves the coins of every buyer of the nation's bonds, its groups and funds, to the test's own
/// account: the desk then has room and no buyer.
pub fn drain_buyers(sim: &mut Simulation, nation: usize) {
    let cash = &sim.world().get::<GroupTable>().cash;
    let groups = groups_in(sim.world(), nation).into_iter();
    let groups = groups.map(|g| (Account::Group(g as i32), cash[g]));
    let groups = groups.collect();
    drain(&mut sim.context_mut().world, nation, groups);
    drain_funds(&mut sim.context_mut().world, nation);
    assert_eq!(desk_room(sim, nation), 0, "no buyer");
}

/// The nation's groups, its banks apart, keep what the groups' rule leaves them; what they could offer
/// for bonds or entrust goes to the test's own account.
pub fn without_spare_coins(sim: &mut Simulation, nation: usize) {
    let config = &sim.context().services.database.config;
    let (world, groups) = (sim.world(), sim.world().get::<GroupTable>());
    let is_bank = |g: usize| matches!(groups.kind[g], KIND_POSTAL_BANK | KIND_TRADE_BANK);
    let here = groups_in(world, nation).into_iter();
    let spare = here.filter(|&g| !is_bank(g)).map(|g| {
        let spare = groups.cash[g] - keep_level(world, config, g);
        (Account::Group(g as i32), spare)
    });
    let spare = spare.collect();
    drain(&mut sim.context_mut().world, nation, spare);
}

fn groups_in(world: &fes_sim::WorldState, nation: usize) -> Vec<usize> {
    let groups = world.get::<GroupTable>();
    let float = &world.get::<PurseState>().node_float;
    let here = |g: &usize| float[groups.node[*g] as usize] == nation as i32;
    (0..groups.count()).filter(here).collect()
}

/// The nation's funds offer nothing: their coins go to the test's own account.
pub fn drain_funds(world: &mut fes_sim::WorldState, nation: usize) {
    let (funds, banks) = (world.get::<FundTable>(), world.get::<PrivateBanks>());
    let here = funds.bank.iter();
    let here = here.filter(|&&bank| banks.nation_of(bank) == nation as i32);
    let funds = here.map(|&bank| (Account::BankFund(bank), funds.coins[bank as usize]));
    drain(world, nation, funds.collect());
}

fn drain(world: &mut fes_sim::WorldState, nation: usize, purses: Vec<(Account, i64)>) {
    let own = own_account_in(world, nation);
    for (purse, coins) in purses.into_iter().filter(|purse| purse.1 > 0) {
        let paid = transfer(world, purse, own, coins, TransferKind::Transfer);
        assert_eq!(paid, coins);
    }
}

/// What the nation asked for its bonds this year and the buyers lacked.
pub fn unsold_of(sim: &Simulation, nation: usize) -> i64 {
    sim.world().get::<Credibility>().unsold_bonds[nation]
}
