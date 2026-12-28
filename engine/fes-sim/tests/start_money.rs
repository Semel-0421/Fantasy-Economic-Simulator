//! Opening issuance and real holders' balances, by currency.
use crate::common;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_sim::agents::groups::is_bank;
use fes_sim::agents::investment::output_scale;
use fes_sim::agents::nobles::collect_tax;
use fes_sim::agents::production::lines::find_nearest_market;
use fes_sim::agents::start::demand::{regions, solve};
use fes_sim::agents::{
    AgentTable, BankState, FacilityTable, GroupTable, NobleState, PlayerState, PurseState,
};
use fes_sim::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketStore};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;
use std::collections::BTreeMap;

fn sized(extra: &[&str]) -> Simulation {
    let mut rows = vec!["world.sized_start,1"];
    rows.extend_from_slice(extra);
    common::build(&common::sample_config(&rows), 1)
}

fn stock_value(sim: &Simulation, continent: usize) -> i64 {
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    (0..nodes.count())
        .filter(|&n| nodes.continent[n] as usize == continent)
        .flat_map(|n| {
            let start = markets.market_cell_start[n] as usize;
            start..start + markets.market_cell_count[n] as usize
        })
        .map(|cell| i64::from(markets.owned_units(cell)) * i64::from(markets.price[cell]))
        .sum()
}

fn residual_money(sim: &Simulation, continent: usize) -> i64 {
    let nodes = sim.context().services.get::<NodeTable>();
    let p = sim.world().get::<PurseState>();
    (0..p.count())
        .filter(|&i| p.continent_of(i) as usize == continent)
        .map(|i| p.float[i])
        .sum::<i64>()
        + (0..nodes.count())
            .filter(|&n| nodes.continent[n] as usize == continent)
            .map(|n| sim.world().get::<HouseholdCash>().cash[n])
            .sum::<i64>()
}

struct Balances {
    facility: i64,
    noble: i64,
    merchant: i64,
    group: i64,
    float: i64,
    household: i64,
    bank_coins: i64,
}

fn balances(sim: &Simulation, c: usize) -> Balances {
    let nodes = sim.context().services.get::<NodeTable>();
    let w = sim.world();
    let fs = w.get::<FacilityTable>();
    let nobles = w.get::<NobleState>();
    let agents = w.get::<AgentTable>();
    let groups = w.get::<GroupTable>();
    let purses = w.get::<PurseState>();
    let bank = w.get::<BankState>();
    let hh = w.get::<HouseholdCash>();
    let at = |n: i32| nodes.continent[n as usize] as usize == c;
    let facility: i64 = (0..fs.count())
        .filter(|&f| at(fs.node[f]))
        .map(|f| fs.cash[f])
        .sum();
    let noble: i64 = (0..nodes.count())
        .filter(|&n| at(n as i32))
        .map(|n| nobles.cash[n])
        .sum();
    let merchant: i64 = (0..agents.count())
        .filter(|&a| at(agents.home[a]))
        .map(|a| agents.cash[a])
        .sum();
    let group: i64 = (0..groups.count())
        .filter(|&g| at(groups.node[g]))
        .map(|g| groups.cash[g])
        .sum();
    let float: i64 = (0..purses.count())
        .filter(|&p| purses.continent_of(p) as usize == c)
        .map(|p| purses.float[p])
        .sum();
    let household: i64 = (0..nodes.count())
        .filter(|&n| at(n as i32))
        .map(|n| hh.cash[n])
        .sum();
    let bank_coins: i64 = bank.international_reserve[c]
        + (0..purses.nation_count)
            .filter(|&n| purses.continent_of(n) as usize == c)
            .map(|n| bank.reserve[n])
            .sum::<i64>();
    Balances {
        facility,
        noble,
        merchant,
        group,
        float,
        household,
        bank_coins,
    }
}

fn assert_currency_totals(w: &fes_sim::WorldState, c: usize, total: i64) {
    let currency = w.get::<CurrencyState>();
    assert_eq!(currency.coin_supply[c], total);
    assert_eq!(currency.baseline_coin_supply[c], total);
    assert_eq!(currency.money_total[c], total);
    assert_eq!(currency.baseline_money_total[c], total);
}

/// What the opening issued to merchants and groups. Private banks are left out: their group numbers
/// come after those of the opening companies.
fn actor_wallets(sim: &Simulation, issued: &BTreeMap<Account, i64>) -> Vec<(Account, i64)> {
    let kinds = &sim.world().get::<GroupTable>().kind;
    let is_actor = |account: &Account| match account {
        Account::Merchant(_) => true,
        Account::Group(g) => !is_bank(kinds[*g as usize]),
        _ => false,
    };
    let wallets = issued.iter().filter(|(account, _)| is_actor(account));
    wallets.map(|(&account, &coins)| (account, coins)).collect()
}

#[test]
fn opening_issues_only_the_existing_actors_balances() {
    let sim = sized(&[]);
    let zero = sized(&[
        "start.facility_cash_weeks,0",
        "start.noble_purse_weeks,0",
        "start.stock_weeks,0",
    ]);
    common::assert_conserved(&zero, "zero-week start");
    assert!(zero
        .world()
        .get::<MarketStore>()
        .stock
        .iter()
        .all(|&n| n == 0));
    let w = sim.world();
    let genesis = common::opening_ledger::assert_opening_ledger(&sim);
    let zero_genesis = common::opening_ledger::assert_opening_ledger(&zero);
    assert!(w
        .journal
        .records()
        .iter()
        .any(|record| record.kind == TransferKind::InternalFunding));
    // Opening assignments can move cash or append unfunded companies, while seeding stays exact.
    assert_eq!(
        actor_wallets(&sim, &genesis),
        actor_wallets(&zero, &zero_genesis)
    );
    assert_eq!(
        w.get::<AgentTable>().count(),
        zero.world().get::<AgentTable>().count()
    );
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let db = &services.database;
    let mut issued = vec![0; common::continent_count(&sim)];
    for (account, amount) in genesis {
        issued[nodes.continent[account.node(w) as usize] as usize] += amount;
    }
    for (c, opening) in issued.into_iter().enumerate() {
        let Balances {
            facility,
            noble,
            merchant,
            group,
            float,
            household,
            bank_coins,
        } = balances(&sim, c);
        let stock = stock_value(&sim, c);
        let player = w.get::<PlayerState>().coins[c];
        let total = common::continent_money(&sim, c);
        println!("continent {c}: facility={facility}, nobles={noble}, merchants={merchant}, groups={group}, floats={float}, households={household}, bank={bank_coins}, player={player}, stock_value={stock}, total={total}");
        let residual = db.config.initial_coin_supply
            - (facility + noble + merchant + group + bank_coins + player);
        let unissued = db.config.trader_float_share.mul_int(residual);
        assert_eq!(float, 0);
        assert_eq!(household, residual - unissued);
        assert_eq!(opening, total);
        assert_eq!(total, db.config.initial_coin_supply - unissued);
        assert_currency_totals(w, c, total);
        assert_eq!(
            facility + noble + merchant + group + household + bank_coins + player,
            total
        );
        assert!(facility > 0 && noble > 0 && stock > 0);
        // Seasonal farms hold cash to their season's end whatever the configured weeks.
        let spent = facility + noble - balances(&zero, c).facility;
        assert_eq!(
            residual_money(&zero, c) - residual_money(&sim, c),
            spent + unissued - db.config.trader_float_share.mul_int(residual + spent)
        );
    }
}

#[test]
fn facility_cash_covers_eight_weeks() {
    // The shipped weeks are tuned (14); this pins the formula at 8.
    let sim = sized(&["start.facility_cash_weeks,8"]);
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fs = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(db.config.start_facility_cash_weeks, 8);
    for f in 0..fs.count() {
        let def = &db.facilities[fs.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        let scale = output_scale(fs.level[f], &db.config);
        let mut outputs = recipe.outputs.iter();
        let seasonal = outputs.any(|out| db.is_seasonal(out.good.base_index()));
        let inputs: i64 = recipe
            .inputs
            .iter()
            .chain(&recipe.aids)
            .map(|line| {
                let price = find_nearest_market(nodes, markets, fs.node[f], line.good.0).map_or(
                    i64::from(db.goods[line.good.0 as usize].base_price),
                    |(_, c)| i64::from(markets.price[c]),
                );
                scale.mul_int(i64::from(line.quantity)) * price
            })
            .sum();
        let weeks =
            8 * (db.config.facility_upkeep[def.tier as usize] * i64::from(fs.level[f]) + inputs);
        // `seasons_start` checks the cash a seasonal farm holds on top.
        assert_eq!(
            if seasonal {
                fs.cash[f].min(weeks)
            } else {
                fs.cash[f]
            },
            weeks,
            "facility {f} {}",
            def.key
        );
    }
}

#[test]
fn noble_purses_start_funded() {
    let sim = sized(&[]);
    let mut oracle = sized(&["start.noble_purse_weeks,0"]);
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<NodeBanks>();
    let config = &sim.context().services.database.config;
    let hh = sim.world().get::<HouseholdState>();
    assert_eq!(config.start_noble_purse_weeks, 52);
    for n in 0..nodes.count() {
        let income = Fx::mul_int_raw(hh.population[n], hh.income_per_head[n]);
        let amount = config.tax_household.mul_int(income);
        let payer = Account::Player(nodes.continent[n]);
        transfer(
            &mut oracle.context_mut().world,
            Account::Genesis,
            payer,
            amount,
            TransferKind::Seeding,
        );
        collect_tax(
            &mut oracle.context_mut().world,
            nodes,
            banks,
            config,
            n as i32,
            payer,
            amount,
        );
    }
    let expected = oracle.world().get::<NobleState>();
    assert!(expected.cash.iter().any(|&cash| cash > 0));
    for n in 0..nodes.count() {
        assert_eq!(
            sim.world().get::<NobleState>().cash[n],
            52 * expected.cash[n],
            "house {n}"
        );
    }
}

fn assert_stock_ownership(sim: &Simulation, markets: &MarketStore, nodes: &NodeTable) {
    let groups = sim.world().get::<GroupTable>();
    let mut owner_at = vec![None; nodes.count()];
    for g in 0..groups.count() {
        if groups.kind[g] == fes_sim::agents::groups::KIND_WHOLESALER {
            assert!(owner_at[groups.node[g] as usize]
                .replace(Account::Group(g as i32))
                .is_none());
        }
    }
    for (node, owner) in owner_at.into_iter().enumerate() {
        let first = markets.market_cell_start[node] as usize;
        let cells = first..first + markets.market_cell_count[node] as usize;
        assert_eq!(
            owner.is_some(),
            cells.clone().any(|c| markets.owned_units(c) > 0)
        );
        if let Some(owner) = owner {
            for cell in cells {
                assert_eq!(markets.owned_by(cell, owner), markets.owned_units(cell));
            }
        }
    }
    assert!(markets.consigned.iter().all(|&n| n == 0));
    assert!(markets.consigned_owed.iter().all(|&n| n == 0));
    assert!(markets.supply.iter().all(|&n| n == 0));
    assert!(markets.stock.iter().all(|&n| n == 0));
    assert!(markets.deposited_owned.iter().all(|&n| n == 0));
}

#[test]
fn stock_is_two_weeks_of_supply() {
    let sim = sized(&[]);
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let (demand, _) = solve(db, nodes, sim.world(), db.era());
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(db.config.start_stock_weeks, 2);
    assert_stock_ownership(&sim, markets, nodes);
    for (r, region) in regions(nodes).iter().enumerate() {
        let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap();
        // Grain is kept to the next harvest (`seasons_start`).
        let bases = 0..db.good_count() / QualityGrade::COUNT;
        for base in bases.filter(|&base| base != grain.base_index() as usize) {
            let cells: Vec<_> = region
                .nodes
                .iter()
                .flat_map(|&n| {
                    let first = markets.market_cell_start[n as usize] as usize;
                    first..first + markets.market_cell_count[n as usize] as usize
                })
                .filter(|&c| GoodId(markets.cell_good[c]).base_index() as usize == base)
                .collect();
            if cells.is_empty() {
                assert_eq!(
                    demand.supply(r, base as i32),
                    0,
                    "supply has no market cell"
                );
                continue;
            }
            let total = 2 * demand.supply(r, base as i32);
            for (i, &c) in cells.iter().enumerate() {
                let expected =
                    total / cells.len() as i64 + i64::from(i == 0) * (total % cells.len() as i64);
                assert_eq!(
                    i64::from(markets.owned_units(c)),
                    expected,
                    "region {r}, base {base}, cell {c}"
                );
            }
        }
    }
    assert_eq!(sim.world_hash(), sized(&[]).world_hash());
}

#[test]
fn flat_opening_keeps_each_wallet_and_only_issues_the_named_amounts() {
    let flat =
        |share: &str| common::build(&common::sample_config(&["world.sized_start,0", share]), 1);
    let sim = flat("markets.trader_float_permille,900");
    let reference = flat("markets.trader_float_permille,0");
    let w = sim.world();
    let wallets = |world| {
        Account::balances(world)
            .filter(|(owner, _)| !matches!(owner, Account::Households(_) | Account::Float(_)))
            .collect::<Vec<_>>()
    };
    assert_eq!(wallets(w), wallets(reference.world()));
    assert!(w.get::<PurseState>().float.iter().all(|&v| v == 0));
    let nodes = sim.context().services.get::<NodeTable>();
    let population = &w.get::<HouseholdState>().population;
    let mut expected = vec![0; nodes.count()];
    let policy = &sim.context().services.database.config;
    for c in 0..common::continent_count(&sim) {
        let reference_coins = reference.world().get::<CurrencyState>().coin_supply[c];
        let residual = residual_money(&reference, c);
        let unissued = policy.trader_float_share.mul_int(residual);
        assert_eq!(
            w.get::<CurrencyState>().coin_supply[c],
            reference_coins - unissued
        );
        let region: Vec<_> = (0..nodes.count())
            .filter(|&n| nodes.continent[n] as usize == c && population[n] > 0)
            .collect();
        let people = region.iter().map(|&n| population[n]).sum::<i64>();
        let household_total = residual - unissued;
        let mut remainder = household_total;
        for &n in &region {
            let units = (i128::from(household_total) * i128::from(population[n])
                / i128::from(people)) as i64;
            let owner = Account::Households(n as i32).node(w) as usize;
            expected[owner] += units;
            remainder -= units;
        }
        if let Some(&first) = region.first() {
            expected[Account::Households(first as i32).node(w) as usize] += remainder;
        }
    }
    assert_eq!(w.get::<HouseholdCash>().cash, expected);
    common::assert_saved_and_loaded(&sim);
}
