//! Private-bank test helpers for Plan 4a (`tests/private_banks_*.rs`).
use fes_core::GuidanceAxis;
use fes_sim::agents::dispositions::{Dispositions, NO_TYPE};
use fes_sim::agents::private_banks::deposits::{player_accounts, player_deposit_in};
use fes_sim::agents::private_banks::term::{TermBuckets, TermDeposits, TermFunding};
use fes_sim::agents::private_banks::BankPolicy;
use fes_sim::agents::{
    BankState, BillRoom, CustodyTable, MoneyOrders, PlayerState, PrivateBanks, PurseState,
};
use fes_sim::commands::facility::FoundCompany;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, Simulation};

/// Takes the trade banks' types away: each lends at its own rate, with the default policy.
pub fn without_bank_types(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let defaults = BankPolicy::defaults(&ctx.services.database.config);
    let banks = ctx.world.get_mut::<PrivateBanks>();
    banks.policy.fill(defaults);
    let trade = banks.trade.clone();
    let types = ctx.world.get_mut::<Dispositions>();
    trade
        .iter()
        .for_each(|&bank| types.set_style(bank, NO_TYPE));
}

/// O-identity (Task 10): every bank's holdings sum to its shares outstanding.
pub fn assert_shares_identity(sim: &Simulation, what: &str) {
    let banks = sim.world().get::<PrivateBanks>();
    let table = sim
        .world()
        .get::<fes_sim::agents::private_banks::shares::BankShareTable>();
    for bank in banks.postal.iter().chain(&banks.trade) {
        assert_eq!(
            table.total(*bank),
            banks.shares_outstanding[*bank as usize],
            "{what}: holdings of bank {bank} against its shares outstanding"
        );
    }
    assert_company_shares(sim, what);
}

/// Task 10A: for each facility 0 ≤ outside shares − shares sold short ≤ shares outstanding, for
/// each venture 0 ≤ the player's shares ≤ shares outstanding.
fn assert_company_shares(sim: &Simulation, what: &str) {
    use fes_sim::agents::private_banks::fund::FundVentureShares;
    use fes_sim::agents::share_capital::{outstanding, ShareIssuer};
    use fes_sim::agents::{FacilityTable, ShareTable, ShortTable, VentureTable};
    let world = sim.world();
    let config = &sim.context().services.database.config;
    let (shares, shorts) = (world.get::<ShareTable>(), world.get::<ShortTable>());
    for f in 0..world.get::<FacilityTable>().count() as i32 {
        let held = i64::from(shares.outside(f)) - shorts.total_held(false, f);
        let out = outstanding(world, config, ShareIssuer::Facility(f));
        assert!(
            (0..=out).contains(&held),
            "{what}: facility {f} holds {held} of {out}"
        );
    }
    let ventures = world.get::<VentureTable>();
    let funds = world.try_get::<FundVentureShares>();
    for v in 0..ventures.count() {
        let in_funds: i64 = funds.map_or(0, |funds| {
            (0..funds.fund.len())
                .filter(|&r| funds.venture[r] == v as i32)
                .map(|r| i64::from(funds.shares[r]))
                .sum()
        });
        let held = i64::from(ventures.player_shares[v]) + in_funds;
        let out = outstanding(world, config, ShareIssuer::Venture(v as i32));
        assert!(
            (0..=out).contains(&held),
            "{what}: venture {v} holds {held} of {out}"
        );
    }
}

/// F2: the coins in every custody account equal what its holders may claim.
pub fn assert_full_reserve(sim: &Simulation, what: &str) {
    let bank = sim.world().get::<BankState>();
    let held: Vec<i64> = (0..bank.player_deposit.len())
        .map(|n| bank.player_deposit[n] + bank.claims_at(n).expect("claims fit"))
        .collect();
    assert_eq!(
        bank.national_custody, held,
        "{what}: national custody against the deposits and the group claims"
    );
    let custody = sim.world().get::<CustodyTable>();
    let mut owed = vec![0; custody.vault.len()];
    for (&bank, &amount) in custody.bank.iter().zip(&custody.amount) {
        owed[bank as usize] += amount;
    }
    assert_eq!(
        custody.vault, owed,
        "{what}: private vaults against the claims"
    );
    let orders = sim.world().get::<MoneyOrders>();
    let mut owed = vec![0; orders.transit.len()];
    for (&to, &amount) in orders.to_node.iter().zip(&orders.amount) {
        owed[sim.world().get::<PurseState>().node_float[to as usize] as usize] += amount;
    }
    assert_eq!(
        orders.transit, owed,
        "{what}: coins under way against the open money orders"
    );
    let bills = sim.world().get::<BillRoom>();
    let trade_banks = &sim.world().get::<PrivateBanks>().trade;
    for (&bank, &reserve) in trade_banks.iter().zip(&bills.reserve) {
        let guaranteed = bills.secured.iter().filter(|bill| bill.guarantor == bank);
        assert_eq!(
            reserve,
            guaranteed.map(|bill| bill.face).sum::<i64>(),
            "{what}: the guarantee reserve against the guaranteed face"
        );
    }
    assert_term_reserve(sim, what);
}

/// Every bank's time-deposit coins are its buckets' idle coins and interest, every bucket's
/// deposits add up to its idle and lent coins, and its lent coins are what its loans still owe it.
pub fn assert_term_reserve(sim: &Simulation, what: &str) {
    let world = sim.world();
    let buckets = world.get::<TermBuckets>();
    let deposits = world.get::<TermDeposits>();
    let funding = world.get::<TermFunding>();
    let mut coins = vec![0; buckets.coins.len()];
    for b in 0..buckets.count() {
        coins[buckets.bank[b] as usize] += buckets.idle[b] + buckets.interest[b];
        let held: i64 = deposits
            .rows(b)
            .iter()
            .map(|&r| deposits.principal[r])
            .sum();
        assert_eq!(
            held,
            buckets.idle[b] + buckets.lent[b],
            "{what}: bucket {b}"
        );
        let rows: Vec<usize> = (0..funding.count())
            .filter(|&r| funding.bucket[r] == b as i32)
            .collect();
        let out: i64 = rows.iter().map(|&r| funding.amount[r]).sum();
        assert_eq!(out, buckets.lent[b], "{what}: lent from bucket {b}");
        assert_eq!(
            rows.len() as i32,
            buckets.open_claims[b],
            "{what}: claims on {b}"
        );
    }
    assert_eq!(buckets.coins, coins, "{what}: time-deposit coins");
}

/// Gives the player a deposit of `coins`, custody changed by the same; the group claims held there
/// stay in custody.
pub fn set_deposit(bank: &mut BankState, nation: usize, coins: i64) {
    bank.national_custody[nation] += coins - bank.player_deposit[nation];
    bank.player_deposit[nation] = coins;
}

/// Founds the player's company where the player stands, without a stake.
pub fn found_player_company(sim: &mut Simulation) {
    let found = FoundCompany {
        headquarters: sim.world().get::<PlayerState>().node,
        focus: GuidanceAxis::Trade as u8,
        cost: 0,
    };
    assert_eq!(found.validate(sim.context()), fes_sim::CommandResult::Ok);
    found.apply(sim.context_mut());
}

/// Puts the player at a branch of `nation`'s bank.
pub fn player_at_branch(sim: &mut Simulation, nation: usize) {
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<NodeBanks>();
    let node = (0..nodes.count() as i32)
        .find(|&n| banks.branch_nation(nodes, n) == nation as i32)
        .expect("a branch in the nation");
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = node;
    player.travel_destination = -1;
}

/// The national bank, as a lender, of the nation whose branch the player is at.
pub fn national_lender(sim: &Simulation) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    let node = sim.world().get::<PlayerState>().node;
    let seats = sim.context().services.get::<NodeBanks>();
    seats.branch_nation(nodes, node)
}

/// New coins that give the national bank at the player's branch `coins` more to lend from.
pub fn fund_national_bank(sim: &mut Simulation, coins: i64) {
    let nation = national_lender(sim) as usize;
    let nodes = sim.context().services.get::<NodeTable>();
    let node = sim.world().get::<PlayerState>().node as usize;
    let continent = nodes.continent[node] as usize;
    let world = &mut sim.context_mut().world;
    let bank = world.get_mut::<BankState>();
    bank.reserve[nation] += coins;
    super::credibility::add_supply(world, continent, coins);
}

/// The player's deposits at every bank of `nation`.
pub fn player_deposits(sim: &Simulation, nation: i32) -> i64 {
    let world = sim.world();
    let held = player_accounts(world, nation).map(|account| player_deposit_in(world, account));
    held.iter().sum()
}

/// K1 (DEC-152), every week: no loan was paid from a customer account (`BankVault`,
/// `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`); and for every private bank its
/// margin debt on all books plus the principal the player still owes it (`balance - interest`) is
/// no more than its book capital plus its time deposits (idle and lent).
pub fn assert_asset_credit_is_private(sim: &Simulation, what: &str) {
    use fes_sim::agents::asset_prices::Refs;
    use fes_sim::agents::private_banks::lender::LenderId;
    use fes_sim::agents::private_banks::shares::book_capital;
    use fes_sim::agents::{AssetMarkets, LoanTable};
    use fes_sim::stats::{Account, TransferKind};
    let world = sim.world();
    for t in world.journal.records() {
        let customer = matches!(
            t.payer,
            Account::BankVault(_)
                | Account::NationalCustody(_)
                | Account::BankFund(_)
                | Account::BankGuarantee(_)
                | Account::PostalTransit(_)
        );
        assert!(
            !(customer && t.kind == TransferKind::Loan),
            "{what}: a loan paid from a customer account: {t:?}"
        );
    }
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let seats = ctx.services.get::<NodeBanks>();
    let r = Refs {
        db: &ctx.services.database,
        nodes,
        banks: seats,
    };
    let markets = world.get::<AssetMarkets>();
    let banks = world.get::<PrivateBanks>();
    let loans = world.get::<LoanTable>();
    let buckets = world.get::<TermBuckets>();
    for nation in 0..seats.nation_count(nodes) {
        let debt = markets.nation_debt_by_bank(nation, nodes, seats);
        for (slot, bank) in banks.of_nation(nation).into_iter().enumerate() {
            let owed: i64 = (0..loans.count())
                .filter(|&l| loans.lender[l] == LenderId::bank(bank).0)
                .map(|l| loans.balance[l] - loans.interest[l])
                .sum();
            let term: i64 = (0..buckets.bank.len())
                .filter(|&b| buckets.bank[b] == bank)
                .map(|b| buckets.idle[b] + buckets.lent[b])
                .sum();
            let capital = book_capital(world, r, bank);
            assert!(
                debt[slot] + owed <= capital + term,
                "{what}: bank {bank} lends on assets {} beyond its capital {capital} and time \
                 deposits {term}",
                debt[slot] + owed
            );
        }
    }
}
