//! Private banks exist (Plan 4a Task 2): founding, capital, branches and demand deposits.
use crate::common;

use common::bank_kit::{fill_funds, savers, with};
use common::banks::{assert_full_reserve, player_at_branch};
use common::fiscal::turn_records;
use common::{
    assert_conserved, assert_saved_and_loaded, build, build_sample, continent_money, sample_config,
};
use fes_data::{DataError, DataSource};
use fes_sim::agents::asset_prices::PLAYER_HOLDER;
use fes_sim::agents::banks::SeizedShip;
use fes_sim::agents::bond_desk::raise;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::groups::{KIND_POSTAL_BANK, KIND_TRADE_BANK};
use fes_sim::agents::private_banks::deposits::{deposit, player_account_in};
use fes_sim::agents::private_banks::lender::LenderId;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    AuctionTable, BankState, BondTable, CustodyTable, FacilityTable, GroupTable, LoanTable,
    NpcLoanTable, PlayerState, ShareTable,
};
use fes_sim::commands::private_bank::{PrivateBankTransfer, SetMainBank};
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, WorldState};
use fes_sim::{Command, CommandResult, Simulation, SimulationBuilder};

const NATION: usize = 1;

fn banks(sim: &Simulation) -> &PrivateBanks {
    sim.world().get::<PrivateBanks>()
}

fn nations(sim: &Simulation) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    sim.context()
        .services
        .get::<NodeBanks>()
        .nation_count(nodes)
}

fn run(sim: &mut Simulation, command: &dyn Command) {
    assert_eq!(command.validate(sim.context()), CommandResult::Ok);
    command.apply(sim.context_mut());
}

fn claim(sim: &Simulation, bank: i32) -> i64 {
    let custody = sim.world().get::<CustodyTable>();
    let rows = custody.bank.iter().zip(&custody.amount);
    rows.filter(|&(&at, _)| at == bank).map(|(_, a)| a).sum()
}

#[test]
fn each_nation_has_a_postal_and_a_trade_bank() {
    let sim = build_sample(&[]);
    let groups = sim.world().get::<GroupTable>();
    let nodes = sim.context().services.get::<NodeTable>();
    let seats = sim.context().services.get::<NodeBanks>();
    assert!(nations(&sim) >= 2);
    for nation in 0..nations(&sim) {
        let [postal, trade] = banks(&sim).of_nation(nation);
        for (bank, kind) in [(postal, KIND_POSTAL_BANK), (trade, KIND_TRADE_BANK)] {
            assert_eq!(groups.kind[bank as usize], kind);
            assert_eq!(groups.node[bank as usize], seats.nation_node(nodes, nation));
            assert_eq!(banks(&sim).nation_of(bank), nation);
        }
        assert_eq!(banks(&sim).player_main_bank[nation as usize], postal);
    }
    assert_eq!(banks(&sim).nation_of(0), -1);
    assert_saved_and_loaded(&sim);
}

/// The bank capital of a continent: permille of the coin budget, split evenly over its banks.
#[test]
fn start_capital_matches_config_and_supply_is_unchanged() {
    for permille in [100, 99] {
        let key = format!("bank.private_start_capital_permille,{permille}");
        let sim = build_sample(&[&key, "currency.coin_supply,500000003"]);
        assert_conserved(&sim, "turn 0");
        let nodes = sim.context().services.get::<NodeTable>();
        let groups = sim.world().get::<GroupTable>();
        for c in 0..nodes.continent_count() {
            let capital: Vec<i64> = (0..nations(&sim))
                .flat_map(|n| banks(&sim).of_nation(n))
                .map(|b| b as usize)
                .filter(|&b| nodes.continent[groups.node[b] as usize] == c)
                .map(|b| {
                    assert_eq!(groups.cash[b], banks(&sim).start_capital[b]);
                    groups.cash[b]
                })
                .collect();
            assert!(capital.windows(2).all(|two| two[0] == two[1]));
            let total = 500_000_003 * permille / 1000;
            let remainder = total - capital.iter().sum::<i64>();
            assert!((0..capital.len() as i64).contains(&remainder));
            let share = &sim.context().services.database.config;
            let international = share.international_bank_reserve_share.mul_int(500_000_003);
            let reserve = sim.world().get::<BankState>().international_reserve[c as usize];
            assert_eq!(reserve, international + remainder);
        }
    }
}

#[test]
fn postal_bank_capital_is_half_from_the_wallet() {
    let without = build_sample(&["bank.private_start_capital_permille,0"]);
    let sim = build_sample(&[]);
    let wallet = |sim: &Simulation| sim.world().get::<BankState>().reserve.clone();
    for (n, (old, new)) in wallet(&without).into_iter().zip(wallet(&sim)).enumerate() {
        let postal = banks(&sim).postal[n] as usize;
        let capital = sim.world().get::<GroupTable>().cash[postal];
        assert!(capital > 0);
        assert_eq!(new, old - capital / 2, "nation {n}");
    }
}

#[test]
fn absorbed_world_branches_at_seats() {
    let sim = build_sample(&["core.absorb,1"]);
    let nodes = sim.context().services.get::<NodeTable>();
    let seats = sim.context().services.get::<NodeBanks>();
    assert!(nodes.absorbed());
    for nation in 0..nations(&sim) {
        let bank = banks(&sim).trade[nation as usize];
        let has = |node| banks(&sim).has_branch(nodes, seats, bank, node);
        let branches: Vec<i32> = (0..nodes.count() as i32).filter(|&n| has(n)).collect();
        assert!(!branches.is_empty());
        for node in branches {
            assert!(seats.is_branch(nodes, node));
            assert_eq!(seats.nation_of(nodes, node), nation);
        }
    }
}

/// The shipped map with a continent that has no nation.
struct EmptyContinent(common::Sample);

impl DataSource for EmptyContinent {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        Ok(match name {
            "map_nodes.csv" => format!(
                "{}\ncor,Coralia,Continent,,,,,,,,,temperate,south\n",
                text.trim_end()
            ),
            _ => text,
        })
    }
}

#[test]
fn continent_without_nations_has_no_banks() {
    let sim = build(&EmptyContinent(sample_config(&[])), 42);
    let nodes = sim.context().services.get::<NodeTable>();
    let groups = sim.world().get::<GroupTable>();
    let empty = nodes.continent_count() - 1;
    let at = |bank: &i32| nodes.continent[groups.node[*bank as usize] as usize];
    let (postal, trade) = (&banks(&sim).postal, &banks(&sim).trade);
    assert_eq!(postal.len(), nations(&sim) as usize);
    assert!(postal.iter().chain(trade).all(|bank| at(bank) != empty));
    assert_conserved(&sim, "turn 0");
}

/// Two years of the sample world, checked each turn for two rules that need the same run: bank
/// groups stay out of ordinary group rules, and households buy no new security directly
/// (`private_banks_fund`, Plan 4a Task 9, rule P1).
#[test]
fn bank_groups_take_no_part_in_ordinary_group_rules() {
    let mut sim = build_sample(&[]);
    let all: Vec<i32> = (0..nations(&sim))
        .flat_map(|n| banks(&sim).of_nation(n))
        .collect();
    let bonds_before = household_bonds(&sim);
    // The funds have coins, and a company of the nation sells a bond.
    fill_funds(&mut sim, 1_000_000);
    let nation = NATION as i32;
    let [Account::Group(company)] = savers(&mut sim, 1, 0)[..] else {
        panic!("a company")
    };
    let mark = sim.world().journal.records().len();
    with(&mut sim, |w, c| {
        let payment = (Account::Group(company), 10_000);
        raise(
            w,
            &mut BondOffers::default(),
            c,
            0,
            company,
            nation,
            payment,
        )
    });
    let sold = &sim.world().journal.records()[mark..];
    let mut issued_to_funds = households_buy_no_new_issue(sold, 0);
    for turn in 0..104 {
        sim.step().expect("step");
        let records = turn_records(&sim);
        bank_groups_stay_apart(&sim, &records, &all, turn);
        issued_to_funds += households_buy_no_new_issue(&records, turn);
    }
    let after = household_bonds(&sim);
    assert!(
        after.iter().all(|row| bonds_before.contains(row)),
        "households_buy_no_security_directly: no new household bond holding"
    );
    assert!(
        issued_to_funds > 0,
        "households_buy_no_security_directly: the funds took new issues"
    );
    assert_conserved(&sim, "households_buy_no_security_directly: after two years");
}

fn bank_groups_stay_apart(sim: &Simulation, records: &[Record], all: &[i32], turn: i32) {
    let w = sim.world();
    let none = |groups: &[i32]| groups.iter().all(|g| !all.contains(g));
    assert!(none(&w.get::<FacilityTable>().group), "turn {turn}");
    assert!(none(&w.get::<BondTable>().issuer), "turn {turn}");
    // A bank holds bonds it bought with its own capital (rule I2, Task 8).
    for entry in records {
        let bank = |account| matches!(account, Account::Group(g) if all.contains(&g));
        let ordinary = matches!(
            entry.kind,
            TransferKind::LobbyFee
                | TransferKind::Subsidy
                | TransferKind::BondIssue
                | TransferKind::InternalFunding
        );
        // A bank buys new bonds with its own capital (rule I2) but issues none.
        let buys_bonds = entry.kind == TransferKind::BondIssue && !bank(entry.payee);
        assert!(
            buys_bonds || !(ordinary && (bank(entry.payer) || bank(entry.payee))),
            "turn {turn}: {entry:?}"
        );
    }
    assert_full_reserve(sim, &format!("turn {turn}"));
}

/// (issuer, holder) of every bond households hold.
fn household_bonds(sim: &Simulation) -> Vec<(i32, i32)> {
    let bonds = sim.world().get::<BondTable>();
    (0..bonds.count())
        .filter(|&r| bonds.holder[r] >= 0)
        .map(|r| (bonds.issuer[r], bonds.holder[r]))
        .collect()
}

/// Fails if households paid for a new issue this turn; returns the issues funds paid for.
fn households_buy_no_new_issue(records: &[Record], turn: i32) -> i64 {
    let mut issued_to_funds = 0;
    for r in records {
        if matches!(r.kind, TransferKind::BondIssue | TransferKind::ShareIssue) {
            assert!(
                !matches!(r.payer, Account::Households(_)),
                "households_buy_no_security_directly: turn {turn}: {r:?}"
            );
            issued_to_funds += i64::from(matches!(r.payer, Account::BankFund(_)));
        }
    }
    issued_to_funds
}

#[test]
fn player_deposits_at_a_private_bank_from_the_start() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let bank = banks(&sim).trade[NATION];
    run(&mut sim, &PrivateBankTransfer { bank, amount: 300 });
    assert_eq!(claim(&sim, bank), 300);
    assert_full_reserve(&sim, "after the deposit");
    assert_conserved(&sim, "after the deposit");
    assert_saved_and_loaded(&sim);
    let over = PrivateBankTransfer { bank, amount: -301 };
    assert_ne!(over.validate(sim.context()), CommandResult::Ok);
    run(&mut sim, &PrivateBankTransfer { bank, amount: -300 });
    assert_eq!(claim(&sim, bank), 0);
    let elsewhere = PrivateBankTransfer {
        bank: banks(&sim).trade[0],
        amount: 1,
    };
    assert_ne!(elsewhere.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn private_bank_refused_in_a_village() {
    let mut sim = build_sample(&[]);
    let bank = banks(&sim).postal[NATION];
    let village = {
        let nodes = sim.context().services.get::<NodeTable>();
        let seats = sim.context().services.get::<NodeBanks>();
        (0..nodes.count() as i32)
            .find(|&n| seats.nation_of(nodes, n) == NATION as i32 && !seats.is_branch(nodes, n))
            .expect("a village")
    };
    sim.context_mut().world.get_mut::<PlayerState>().node = village;
    let pay_in = PrivateBankTransfer { bank, amount: 1 };
    assert_ne!(pay_in.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn dividends_reach_the_main_bank_without_a_company() {
    let mut sim = build_sample(&[]);
    let bank = banks(&sim).trade[NATION];
    let nation = NATION as i32;
    run(&mut sim, &SetMainBank { nation, bank });
    assert_eq!(
        player_account_in(sim.world(), nation),
        Account::BankVault(bank)
    );
    let count = sim.world().get::<FacilityTable>().count() as i32;
    let shares = sim.context_mut().world.get_mut::<ShareTable>();
    (0..count).for_each(|f| shares.add(f, PLAYER_HOLDER, 49));
    for turn in 0..26 {
        sim.step().expect("step");
        assert_full_reserve(&sim, &format!("turn {turn}"));
    }
    assert!(claim(&sim, bank) > 0);
    assert_eq!(sim.world().get::<BankState>().player_deposit[NATION], 0);
}

#[test]
fn bank_capital_cannot_pay_from_the_vault() {
    let mut sim = build_sample(&[]);
    let bank = banks(&sim).trade[NATION];
    player_at_branch(&mut sim, NATION);
    run(&mut sim, &PrivateBankTransfer { bank, amount: 300 });
    let world = &mut sim.context_mut().world;
    world.get_mut::<GroupTable>().cash[bank as usize] = 0;
    let payee = Account::BankReserve(NATION as i32);
    let paid = transfer(
        world,
        Account::Group(bank),
        payee,
        10,
        TransferKind::Transfer,
    );
    assert_eq!(paid, 0);
    let purse = world.get::<CustodyTable>().holder[0];
    assert_eq!(deposit(world, purse, bank, 1), 1);
    assert_eq!(claim(&sim, bank), 301);
}

/// Whether a save of the sample world is refused once `spoil` has changed it.
pub(crate) fn refused(spoil: impl FnOnce(&mut WorldState)) -> bool {
    let mut sim = build_sample(&[]);
    spoil(&mut sim.context_mut().world);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &sim.save()).is_err()
}

#[test]
fn a_save_whose_vault_is_not_the_claims_is_refused() {
    assert!(!refused(|_| ()));
    let claims = |holders: &'static [Account], vault: i64| {
        move |world: &mut WorldState| {
            let bank = world.get::<PrivateBanks>().trade[0];
            let custody = world.get_mut::<CustodyTable>();
            custody.holder = holders.to_vec();
            custody.bank = vec![bank; holders.len()];
            custody.amount = vec![5; holders.len()];
            custody.vault[bank as usize] = vault;
        }
    };
    const PURSE: Account = Account::Player(0);
    assert!(!refused(claims(&[PURSE], 5)));
    assert!(refused(claims(&[], 5)));
    assert!(refused(claims(&[PURSE, PURSE], 10)), "one row a customer");
    assert!(refused(claims(&[Account::Player(99)], 5)), "foreign purse");
    assert!(refused(|world| {
        world.get_mut::<CustodyTable>().vault.clear();
    }));
}

#[test]
fn a_save_with_missing_banks_or_unknown_lenders_is_refused() {
    assert!(refused(|world| {
        world.get_mut::<PrivateBanks>().start_capital.clear();
    }));
    let seized = |lender: i32| SeizedShip {
        lender,
        dock: -1,
        bought_continent: 0,
        attached: false,
    };
    assert!(refused(|world| {
        world.get_mut::<PrivateBanks>().trade.clear();
        let ship = seized(LenderId::bank(0).0);
        world.get_mut::<BankState>().seized_ships.push(ship);
    }));
    let auction = |lender: i32| {
        move |world: &mut WorldState| {
            let auctions = world.get_mut::<AuctionTable>();
            auctions.facility.push(0);
            auctions.lender.push(lender);
            auctions.closes_turn.push(3);
            auctions.reserve_price.push(10);
            auctions.player_bid.push(0);
            auctions.for_player_loan.push(0);
        }
    };
    assert!(!refused(auction(0)));
    assert!(refused(auction(999)));
    assert!(refused(auction(LenderId::bank(0).0)), "a group, not a bank");
}

#[test]
fn a_save_with_columns_of_different_lengths_is_refused() {
    assert!(refused(|world| world.get_mut::<GroupTable>().node.clear()));
    assert!(refused(|world| world.get_mut::<GroupTable>().cash.clear()));
    assert!(refused(|world| world.get_mut::<LoanTable>().lender.push(0)));
    assert!(refused(|world| world
        .get_mut::<NpcLoanTable>()
        .borrower
        .push(0)));
    assert!(refused(|world| world
        .get_mut::<AuctionTable>()
        .facility
        .push(0)));
}

/// A world that would need more coins than its budget is not built.
#[test]
fn start_capital_never_takes_the_world_over_its_budget() {
    let mut built = 0;
    for permille in (500..=800).step_by(50) {
        let key = format!("bank.private_start_capital_permille,{permille}");
        let config = sample_config(&[&key, "bank.initial_reserve_permille,500"]);
        let Ok(builder) = SimulationBuilder::from_data(&config, 42) else {
            panic!("the config is valid");
        };
        let Ok(sim) = builder.build() else {
            continue;
        };
        built += 1;
        let supply = sim.context().services.database.config.initial_coin_supply;
        let continents = sim.context().services.get::<NodeTable>().continent_count();
        for c in 0..continents as usize {
            let coins = continent_money(&sim, c);
            assert!(coins <= supply, "{permille}: {coins} of {supply}");
        }
    }
    assert!(built > 0);
}
