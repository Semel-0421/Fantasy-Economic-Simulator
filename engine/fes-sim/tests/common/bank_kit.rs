//! A nation's two private banks and the money around them, for the Plan 4a bank tests.
use fes_data::SimulationConfig;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
use fes_sim::agents::private_banks::fund::{subscribe, FundTable};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::share_capital::{with_desk, Desk};
use fes_sim::agents::{AuctionTable, BankState, FacilityTable, GroupTable, PlayerState};
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::Account;
use fes_sim::world::{NodeBanks, NodeTable, WorldState};
use fes_sim::Simulation;
use std::sync::Arc;

pub const NATION: usize = 1;

pub fn refs(sim: &Simulation) -> Refs<'_> {
    let services = &sim.context().services;
    Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    }
}

pub fn banks(sim: &Simulation) -> [i32; 2] {
    sim.world().get::<PrivateBanks>().of_nation(NATION as i32)
}

pub fn continent(sim: &Simulation) -> usize {
    let r = refs(sim);
    r.nodes.continent[r.banks.nation_node(r.nodes, NATION as i32) as usize] as usize
}

/// New coins in the nation's continent, counted as issued.
pub fn issue(sim: &mut Simulation, coins: i64) {
    let c = continent(sim);
    super::credibility::add_supply(&mut sim.context_mut().world, c, coins);
}

pub fn set_capital(sim: &mut Simulation, bank: i32, coins: i64) {
    let cash = sim.world().get::<GroupTable>().cash[bank as usize];
    sim.context_mut().world.get_mut::<GroupTable>().cash[bank as usize] = coins;
    issue(sim, coins - cash);
}

/// Groups of the nation that are no bank, each given `coins`: depositors for the tests.
pub fn savers(sim: &mut Simulation, count: usize, coins: i64) -> Vec<Account> {
    let r = refs(sim);
    let [postal, trade] = banks(sim);
    let groups = sim.world().get::<GroupTable>();
    let found: Vec<i32> = (0..groups.count() as i32)
        .filter(|&g| {
            g != postal
                && g != trade
                && r.banks.nation_of(r.nodes, groups.node[g as usize]) == NATION as i32
        })
        .take(count)
        .collect();
    assert_eq!(found.len(), count, "groups in the nation");
    for &g in &found {
        sim.context_mut().world.get_mut::<GroupTable>().cash[g as usize] += coins;
        issue(sim, coins);
    }
    found.into_iter().map(Account::Group).collect()
}

pub fn cash(sim: &Simulation, account: Account) -> i64 {
    match account {
        Account::Group(g) => sim.world().get::<GroupTable>().cash[g as usize],
        Account::Facility(f) => sim.world().get::<FacilityTable>().cash[f as usize],
        Account::Player(c) => sim.world().get::<PlayerState>().coins[c as usize],
        Account::Households(n) => sim.world().get::<HouseholdCash>().cash[n as usize],
        other => other.spendable(sim.world()).expect("an account"),
    }
}

/// Runs `f` on the world with the config beside it.
pub fn with<R>(sim: &mut Simulation, f: impl FnOnce(&mut WorldState, &SimulationConfig) -> R) -> R {
    let ctx = sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    f(&mut ctx.world, &db.config)
}

pub fn turn(sim: &Simulation) -> i32 {
    sim.context().turn()
}

pub fn facility(sim: &Simulation, nth: usize) -> i32 {
    let r = refs(sim);
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count() as i32)
        .filter(|&f| r.banks.nation_of(r.nodes, facilities.node[f as usize]) == NATION as i32)
        .nth(nth)
        .expect("a facility in the nation")
}

pub fn desk<R>(sim: &mut Simulation, f: impl FnOnce(&mut Desk) -> R) -> R {
    with_desk(sim.context_mut(), f)
}

/// Sets the player's purse in the nation's coin to `coins`, the change counted as issued.
pub fn give_coins(sim: &mut Simulation, coins: i64) {
    let c = continent(sim);
    let had = sim.world().get::<PlayerState>().coins[c];
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] = coins;
    issue(sim, coins - had);
}

/// Puts `coins` of a saver of the nation into each of its two funds.
pub fn fill_funds(sim: &mut Simulation, coins: i64) {
    let savers = savers(sim, 2, coins);
    for (bank, saver) in banks(sim).into_iter().zip(savers) {
        let fund = sim.world().get::<FundTable>().of_bank(bank).unwrap();
        with(sim, |w, _| subscribe(w, fund, saver, coins));
    }
}

/// What the player holds in the nation: coins in the purse, the national deposit and deposits at
/// private banks, so that income paid by rule D4 counts wherever it lands.
pub fn player_income(sim: &Simulation) -> i64 {
    use fes_sim::agents::private_banks::deposits::CustodyTable;
    let purse = Account::Player(continent(sim) as i32);
    let custody = sim.world().get::<CustodyTable>();
    let banked: i64 = (0..custody.holder.len())
        .filter(|&r| custody.holder[r] == purse)
        .map(|r| custody.amount[r])
        .sum();
    cash(sim, purse) + sim.world().get::<BankState>().player_deposit[NATION] + banked
}

/// A group with coins at the node of facility `f`, to bid for it.
pub fn fund_local_bidder(sim: &mut Simulation, f: usize) {
    let node = sim.world().get::<FacilityTable>().node[f];
    sim.context_mut().world.get_mut::<GroupTable>().add(
        KIND_PRIVATE_ENTERPRISE,
        node,
        -1,
        1_000_000,
        false,
    );
}

/// Facility `f` goes under the hammer of a nation's bank until turn `closes`.
pub fn add_auction(
    sim: &mut Simulation,
    f: usize,
    nation: usize,
    closes: i32,
    reserve: i64,
    for_player: bool,
) {
    let auctions = sim.context_mut().world.get_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.lender.push(nation as i32);
    auctions.closes_turn.push(closes);
    auctions.reserve_price.push(reserve);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(u8::from(for_player));
}
