//! Credibility test helpers for Plan 4c (`tests/credibility_*.rs`).
use fes_data::{DataError, DataSource};
use fes_sim::agents::{BankState, GroupTable};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::Simulation;

/// A war of `nation` with `weeks` bills to come; the next week begins with it.
pub fn start_emergency(sim: &mut Simulation, nation: usize, weeks: i32) {
    start_emergency_in(&mut sim.context_mut().world, nation, weeks);
}

pub fn start_emergency_in(world: &mut fes_sim::WorldState, nation: usize, weeks: i32) {
    let cred = world.get_mut::<fes_sim::economy::credibility::Credibility>();
    cred.emergency_kind[nation] = 1;
    cred.emergency_weeks_left[nation] = weeks;
}

/// D4: supply == start supply + standard coins minted + extra pieces, per continent.
pub fn assert_supply_accounts(sim: &Simulation, what: &str) {
    let c = sim
        .world()
        .get::<fes_sim::economy::credibility::Credibility>();
    let supply = &sim
        .world()
        .get::<fes_sim::economy::CurrencyState>()
        .coin_supply;
    for (i, &coins) in supply.iter().enumerate() {
        let made = c.start_supply[i] + c.standard_minted[i] + c.extra_pieces[i];
        assert_eq!(coins, made, "{what}: continent {i}");
    }
}

/// Group `g` pays `coins` of its cash into `nation`'s custody as a claim, by a journal transfer.
pub fn give_claim(sim: &mut Simulation, g: usize, nation: usize, coins: i64) {
    let world = &mut sim.context_mut().world;
    let moved = transfer(
        world,
        Account::Group(g as i32),
        Account::NationalCustody(nation as i32),
        coins,
        TransferKind::Deposit,
    );
    assert_eq!(moved, coins, "the group has the coins");
    let groups = world.get::<GroupTable>().count();
    let bank = world.get_mut::<BankState>();
    bank.sync_claims(groups);
    bank.group_custody[g] += coins;
    bank.group_custody_nation[g] = nation as i32;
}

/// The claim group `g` holds and the nation it is held at.
pub fn claim(sim: &Simulation, g: usize) -> (i64, i32) {
    let bank = sim.world().get::<BankState>();
    (
        bank.group_custody.get(g).copied().unwrap_or(0),
        bank.group_custody_nation.get(g).copied().unwrap_or(-1),
    )
}

/// A group that may entrust at `nation` (spec 5.1b E2), with the most cash.
pub fn entrusting_group(sim: &Simulation, nation: usize) -> usize {
    let world = sim.world();
    let groups = world.get::<GroupTable>();
    (0..groups.count())
        .filter(|&g| {
            fes_sim::economy::national_credibility::entrusts_at(world, g) == Some(nation as i32)
        })
        .max_by_key(|&g| (groups.cash[g], std::cmp::Reverse(g)))
        .expect("a group that may entrust")
}

/// The journal records of this turn from `start` on, as (payer, payee, amount, kind).
pub fn records_since(sim: &Simulation, start: usize) -> Vec<(Account, Account, i64, TransferKind)> {
    sim.world().journal.records()[start..]
        .iter()
        .map(|e| (e.payer, e.payee, e.amount, e.kind))
        .collect()
}

/// Land tiles of the sample map with no place on them.
const FREE_CITY_TILE: &str = "\n31,6,plains,,\n";
const FREE_VILLAGE_TILE: &str = "\n29,7,hills,,\n";

/// The sample map with a second nation on the first continent (Aurelia), one city and its
/// village, joined to the first nation's capital by road.
pub struct TwoNations(pub crate::common::Sample);

impl DataSource for TwoNations {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        Ok(match name {
            "map_nodes.csv" => format!(
                "{}\n{}\n",
                text.trim_end(),
                [
                    "aur_n2,Aurelia March,Nation,aur,,,,,,,aur_n2_r1_c1",
                    "aur_n2_r1,Aurelia March Region,Region,aur_n2,,,,,,,aur_n2_r1_c1",
                    "aur_n2_r1_c1,Aurelia March City,City,aur_n2_r1,,50,100,,,,",
                    "aur_n2_r1_c1_v1,Aurelia March Village,Village,aur_n2_r1_c1,plains|hills,,,,,,",
                ]
                .join("\n")
            ),
            "map_routes.csv" => format!(
                "{}\n{}\n",
                text.trim_end(),
                [
                    "aur_n2_r1_c1,aur_n1_r1_c1,2,1,2,,",
                    "aur_n1_r1_c1,aur_n2_r1_c1,2,1,2,,",
                    "aur_n2_r1_c1_v1,aur_n2_r1_c1,1,1,2,,",
                    "aur_n2_r1_c1,aur_n2_r1_c1_v1,1,1,2,,",
                ]
                .join("\n")
            ),
            "map_tiles.csv" => {
                assert!(text.contains(FREE_CITY_TILE) && text.contains(FREE_VILLAGE_TILE));
                text.replace(FREE_CITY_TILE, "\n31,6,plains,,aur_n2_r1_c1\n")
                    .replace(FREE_VILLAGE_TILE, "\n29,7,hills,,aur_n2_r1_c1_v1\n")
            }
            _ => text,
        })
    }
}

/// The sample with two nations on its first continent.
pub fn build_two_nations(lines: &[&str]) -> Simulation {
    crate::common::build(&TwoNations(crate::common::written_roads_config(lines)), 42)
}

/// Adds a bond of `issuer` (a state bond `!nation` or a group's) held by the player.
pub fn add_player_bond(sim: &mut Simulation, issuer: i32, face: i64) -> usize {
    use fes_sim::agents::credit_system::BOND_PLAYER_HOLDER;
    let bonds = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::BondTable>();
    bonds.issuer.push(issuer);
    bonds.holder.push(BOND_PLAYER_HOLDER);
    bonds.face.push(face);
    bonds.interest.push(0);
    bonds.behind_weeks.push(0);
    bonds.overdue.push(0);
    bonds.count() - 1
}

/// Runs the system that serves it alone on a new player-held bond of `issuer`, its issuer's only
/// bond: the debt service for a state, the credit system for a company. The interest the issuer
/// paid in that pass, a state from its wallet and its debt service fund.
pub fn served_interest(sim: &mut Simulation, issuer: i32, face: i64) -> i64 {
    use fes_sim::testing::run_alone;
    add_player_bond(sim, issuer, face);
    let bonds = sim.world().get::<fes_sim::agents::BondTable>();
    let rows = bonds.issuer.iter().filter(|&&i| i == issuer).count();
    assert_eq!(rows, 1, "the only bond of its issuer");
    let start = sim.world().journal.records().len();
    let payers = if issuer < 0 {
        let mut service = fes_sim::agents::debt_service::DebtServiceSystem;
        run_alone(&mut service, sim.context_mut()).expect("the debt service");
        vec![Account::BankReserve(!issuer), Account::DebtFund(!issuer)]
    } else {
        let mut credit = fes_sim::agents::credit_system::CreditSystem::default();
        run_alone(&mut credit, sim.context_mut()).expect("the credit week");
        vec![Account::Group(issuer)]
    };
    records_since(sim, start)
        .iter()
        .filter(|r| payers.contains(&r.0) && r.3 == TransferKind::Interest)
        .map(|r| r.2)
        .sum()
}

/// Adds a player-held state bond of `nation`, runs `run`, and returns the interest the nation's
/// wallet and its debt service fund paid the player (no other holder: not households, groups or funds).
pub fn state_interest_to_player(
    sim: &mut Simulation,
    nation: i32,
    face: i64,
    run: impl FnOnce(&mut Simulation),
) -> i64 {
    add_player_bond(sim, !nation, face);
    run(sim);
    interest_to_player(sim, nation)
}

/// The interest of the state's bonds in the quarter's journal that went to the player.
pub fn interest_to_player(sim: &Simulation, nation: i32) -> i64 {
    sim.world()
        .journal
        .records()
        .iter()
        .filter(|e| {
            matches!(e.payer, Account::BankReserve(n) | Account::DebtFund(n) if n == nation)
                && e.kind == TransferKind::Interest
                && !matches!(
                    e.payee,
                    Account::Households(_) | Account::Group(_) | Account::BankFund(_)
                )
        })
        .map(|e| e.amount)
        .sum()
}

/// Coins a test puts into (or takes out of) `continent` past the mints, counted in its start supply
/// and in its first ledger row, so that D4 holds. The caller gives them a holder.
pub fn add_supply(world: &mut fes_sim::WorldState, continent: usize, coins: i64) {
    use fes_sim::economy::{credibility::Credibility, CurrencyState};
    world.get_mut::<CurrencyState>().coin_supply[continent] += coins;
    if let Some(cred) = world.try_get_mut::<Credibility>() {
        cred.start_supply[continent] += coins;
    }
    if let Some(coinage) = world.try_get_mut::<fes_sim::economy::coinage::Coinage>() {
        let first = coinage.rows(continent as i32).next();
        let (issuer, fineness, held) = first.expect("a row");
        assert!(held + coins >= 0, "the first row holds the coins");
        coinage.book(continent as i32, issuer, fineness, coins);
    }
}

/// H1a: on every continent the hoarded coins of each ledger row are those the holders keep of it,
/// and all of them stand in the hoard accounts.
pub fn assert_hoard_identity(sim: &Simulation, what: &str) {
    use fes_sim::economy::coinage::Coinage;
    use fes_sim::economy::hoards::{HouseholdHoards, PlayerHoards};
    use fes_sim::world::NodeTable;
    use std::collections::BTreeMap;
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let households = &world.get::<HouseholdHoards>().hoards;
    let player = &world.get::<PlayerHoards>().hoards;
    let at = |node: usize| nodes.continent[node];
    let mut kept: BTreeMap<(i32, i32, i32), i64> = BTreeMap::new();
    for i in 0..households.pieces.len() {
        let continent = at(households.holder[i] as usize);
        let key = (continent, households.issuer[i], households.fineness[i]);
        *kept.entry(key).or_default() += households.pieces[i];
    }
    for i in 0..player.pieces.len() {
        let key = (player.holder[i], player.issuer[i], player.fineness[i]);
        *kept.entry(key).or_default() += player.pieces[i];
    }
    let c = world.get::<Coinage>();
    let ledger: BTreeMap<_, _> = (0..c.ledger_coins.len())
        .filter(|&i| c.ledger_hoarded[i] != 0)
        .map(|i| {
            let key = (c.ledger_continent[i], c.ledger_issuer[i]);
            ((key.0, key.1, c.ledger_fineness[i]), c.ledger_hoarded[i])
        })
        .collect();
    assert_eq!(ledger, kept, "{what}: rows");
    let mut accounts = vec![0i64; super::continent_count(sim)];
    for (account, coins) in Account::balances(world) {
        match account {
            Account::HouseholdHoard(node) => accounts[at(node as usize) as usize] += coins,
            Account::PlayerHoard(c) => accounts[c as usize] += coins,
            _ => {}
        }
    }
    for (c, &coins) in accounts.iter().enumerate() {
        let rows = kept.iter().filter(|(key, _)| key.0 == c as i32);
        assert_eq!(coins, rows.map(|(_, v)| v).sum::<i64>(), "{what}: {c}");
    }
}

/// Counts `coins` of one ledger row as hoarded and gives them to the player's hoard, from nowhere.
pub fn book_hoard(sim: &mut Simulation, ledger_row: usize, coins: i64) {
    use fes_sim::economy::coinage::Coinage;
    use fes_sim::economy::hoards::PlayerHoards;
    let world = &mut sim.context_mut().world;
    let c = world.get_mut::<Coinage>();
    c.ledger_hoarded[ledger_row] = coins;
    let continent = c.ledger_continent[ledger_row];
    let row = (c.ledger_issuer[ledger_row], c.ledger_fineness[ledger_row]);
    let hoards = &mut world.get_mut::<PlayerHoards>().hoards;
    hoards.holder = vec![continent];
    hoards.issuer = vec![row.0];
    hoards.fineness = vec![row.1];
    hoards.pieces = vec![coins];
    hoards.balance[continent as usize] = coins;
}
