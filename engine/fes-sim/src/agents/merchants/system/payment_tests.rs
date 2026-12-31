//! Plan 3 step 1b, payment side: the detailed job pays abroad through the turn's shared budget,
//! an unpaid toll becomes the shipper's debt, and the weekly collector settles it after a reload.
use super::*;
use crate::agents::cargo::CargoLot;
use crate::agents::companies::CompanyState;
use crate::agents::intermediation::arrears::collect_toll_arrears;
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::{Debt, DebtKind, Employment};
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::{Account, TransferKind};
use crate::testing::companies::stand;
use std::sync::Arc;

fn set_fee(ctx: &mut SimContext, fee: Fx) {
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.exchange_fee = fee;
    config.hedge_fee = Fx::ZERO;
}

#[test]
fn detailed_job_pays_abroad_from_the_shared_budget_not_the_raw_reserve() {
    let mut rig = Rig::new();
    let a = rig.group;
    let ctx = rig.sim.context_mut();
    set_fee(ctx, Fx::from_ratio(1, 10));
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.continent[ctx.world.get::<AgentTable>().home[a] as usize];
    let foreign = (0..nodes.count())
        .find(|&n| nodes.continent[n] != home)
        .expect("a second currency area") as i32;
    let local = nodes.continent[foreign as usize];
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[home as usize] = Fx::from_int(2);
    rates[local as usize] = Fx::ONE;
    rig.system.caches.prepare_coins(ctx);
    ctx.world.get_mut::<AgentTable>().cash[a] = 100;
    let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
    reserves[home as usize] = 0;
    reserves[local as usize] = 100;
    ctx.world.journal.clear();

    let (paid, received, left, flows) = rig.with_job(CART, None, false, |job, a| {
        let budget = job.s.exchange.as_mut().unwrap();
        assert_eq!(budget.reserve((home, local), 20), 20);
        let payee = job.household(foreign);
        let Account::Households(slot) = payee else {
            unreachable!()
        };
        let before = job.s.household_cash[slot as usize];
        let paid = job.pay_there(a, foreign, payee, 50, TransferKind::Fee);
        let received = job.s.household_cash[slot as usize] - before;
        let left = job.s.exchange.as_ref().unwrap().available((home, local));
        (paid, received, left, job.s.journal.foreign_flows().len())
    });
    // The raw reserve of 100 would have taken all 50 coins; the pair's hold allows 20 local.
    assert_eq!((paid, received, left, flows), (11, 20, 0, 1));
    let ctx = rig.sim.context_mut();
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], 89);
    let reserves = &ctx.world.get::<BankState>().international_reserve;
    assert_eq!(
        (reserves[home as usize], reserves[local as usize]),
        (11, 80)
    );
    let fees: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == TransferKind::FxFee)
        .map(|record| (record.payer, record.payee, record.amount))
        .collect();
    assert_eq!(
        fees,
        [(
            Account::Merchant(a as i32),
            Account::InternationalReserve(home),
            1
        )]
    );
}

/// A merchant based in one currency area, about to leave over a road into another, with a load
/// whose toll at the destination is 10 coins there. No fees, guards, cover or encounters.
struct TollTrip {
    route: i32,
    destination: i32,
    from: i32,
    to: i32,
}

fn prepare_toll_trip(rig: &mut Rig) -> TollTrip {
    let a = rig.group;
    let ctx = rig.sim.context_mut();
    set_fee(ctx, Fx::ZERO);
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let route = (0..routes.from.len())
        .find(|&r| {
            let to = routes.to[r] as usize;
            nodes.continent[routes.from[r] as usize] != nodes.continent[to]
                && markets.market_cell_count[to] > 0
        })
        .expect("a road between currency areas");
    let (source, destination) = (routes.from[route], routes.to[route]);
    let cell = markets.market_cell_start[destination as usize] as usize;
    rig.good = markets.cell_good[cell];
    let (from, to) = (
        nodes.continent[source as usize],
        nodes.continent[destination as usize],
    );
    ctx.world.get_mut::<MarketStore>().price[cell] = 10;
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[from as usize] = Fx::ONE;
    rates[to as usize] = Fx::ONE;
    rig.system.caches.prepare_coins(ctx);
    ctx.services.get_mut::<RouteTable>().base_fee[route] = 0;
    rig.system.caches.route_cost[route] = 0;
    rig.system.caches.route_danger[route] = 0;
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.specialty_surcharge.fill(0);
    tolls.tariff.fill(0);
    tolls.tariff[destination as usize] = Fx::from_permille(100).raw();
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[a] = source;
    agents.node[a] = source;
    agents.cash[a] = 100;
    ctx.world.journal.clear();
    TollTrip {
        route: route as i32,
        destination,
        from,
        to,
    }
}

fn toll_debts(ctx: &SimContext) -> Vec<Debt> {
    ctx.world
        .get::<ContractTable>()
        .intermediation
        .debts
        .iter()
        .filter(|debt| debt.kind == DebtKind::Toll)
        .cloned()
        .collect()
}

fn coins_by_currency(world: &crate::WorldState, nodes: &NodeTable) -> Vec<i64> {
    let mut totals = vec![0; nodes.continent_count() as usize];
    for (account, amount) in Account::balances(world) {
        let currency = nodes.continent[account.node(world) as usize];
        totals[currency as usize] += amount;
    }
    totals
}

fn assert_toll_receipt_survives_reload(
    rig: &Rig,
    trip: &TollTrip,
    records: &[crate::stats::Record],
    (opening, principal, fee_coins): (&[i64], i64, i64),
) {
    use crate::stats::aggregate::{current_quarter, Scope};
    use crate::stats::Sector;

    let ctx = rig.sim.context();
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    let loaded = Simulation::load(db, map, &rig.sim.save()).unwrap();
    assert_eq!(loaded.world().journal.records(), records);
    assert!(toll_debts(loaded.context()).is_empty());
    let nodes = loaded.context().services.get::<NodeTable>();
    assert_eq!(coins_by_currency(loaded.world(), nodes), opening);
    let stats = current_quarter(loaded.world(), nodes);
    let tax_lane = (Sector::S11, Sector::S12, TransferKind::RoadToll);
    let fee_lane = (Sector::S11, Sector::S12, TransferKind::FxFee);
    let cash = &stats.by_scope[&Scope::Continent(trip.from)].cash;
    assert_eq!(cash.get(&tax_lane), Some(&principal));
    assert_eq!(cash.get(&fee_lane).copied().unwrap_or(0), fee_coins);
    assert!(stats
        .by_scope
        .get(&Scope::Continent(trip.to))
        .is_none_or(|scope| scope
            .cash
            .keys()
            .all(|(_, _, kind)| *kind != TransferKind::RoadToll)));
}

#[test]
fn reserve_system_toll_reports_only_the_actual_source_receipt() {
    use crate::stats::Record;

    for (rate, fee, principal, fee_coins) in [
        (Fx::ONE, Fx::ZERO, 6, 0),
        (Fx::from_int(2), Fx::from_ratio(1, 3), 3, 1),
    ] {
        let mut rig = Rig::new();
        let trip = prepare_toll_trip(&mut rig);
        let row = rig.group;
        let payer = Account::Merchant(row as i32);
        let creditor = Account::InternationalReserve(trip.to);
        let receipt_account = Account::InternationalReserve(trip.from);
        let ctx = rig.sim.context_mut();
        set_fee(ctx, fee);
        let turn = ctx.turn();
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        world.get_mut::<AgentTable>().cash[row] = principal + fee_coins;
        world.get_mut::<CurrencyState>().exchange_rate[trip.from as usize] = rate;
        let reserves = &mut world.get_mut::<BankState>().international_reserve;
        reserves[trip.from as usize] = 0;
        reserves[trip.to as usize] = 20;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(Debt {
                debtor: payer,
                creditor,
                currency: trip.to,
                kind: DebtKind::Toll,
                accrual_turn: turn,
                row: Some(row as i32),
                outstanding: 6,
            });
        let opening = coins_by_currency(world, nodes);
        let mut budget = ExchangeBudget::take(world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: fee,
        };
        assert_eq!(collect_toll_arrears(world, nodes, &mut conversion), 6);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        assert_eq!(world.get::<AgentTable>().cash[row], 0);
        let reserves = &world.get::<BankState>().international_reserve;
        assert_eq!(reserves[trip.from as usize], principal + fee_coins);
        assert_eq!(reserves[trip.to as usize], 20);
        assert_eq!(coins_by_currency(world, nodes), opening);
        let receipt = |kind, amount| Record {
            payer,
            payee: receipt_account,
            amount,
            kind,
            turn,
        };
        let mut records = vec![receipt(TransferKind::RoadToll, principal)];
        if fee_coins > 0 {
            records.push(receipt(TransferKind::FxFee, fee_coins));
        }
        assert_eq!(world.journal.records(), records);
        assert_toll_receipt_survives_reload(
            &rig,
            &trip,
            &records,
            (opening.as_slice(), principal, fee_coins),
        );
    }
}

fn depart(rig: &mut Rig, trip: &TollTrip) -> Account {
    let (route, good) = (trip.route, rig.good);
    rig.with_job(CART, None, false, |job, a| {
        // Index the destination's first cell (its lowest good) and load 10 units, as the job's
        // turn start would.
        let words = job.x.cell_bits.len() / job.p.cell_start.len();
        let word = trip.destination as usize * words + (good >> 6) as usize;
        job.x.cell_bits[word] |= 1 << (good & 63);
        job.x.cells_before[word] = 0;
        job.x.next_row = vec![-1; job.s.cargo_holder.len()];
        job.add_cargo(a, good, CargoLot::loaded(10, None, job.s.node[a]));
        let treasury = job.state_account(trip.destination);
        job.depart(a, job.s.node[a], route);
        treasury
    })
}

fn employ_the_row(rig: &mut Rig, trip: &TollTrip) -> (i32, i32) {
    let row = rig.group;
    let ctx = rig.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.merchant_upkeep.fill(10);
    config.merchant_traits_enabled = false;
    config.merchant_vehicle_cost.fill(Fx::ONE);
    rig.system.statics = Some(Statics::new(ctx));
    ctx.services.get_mut::<RouteTable>().base_fee[trip.route as usize] = 7;
    let agents = ctx.world.get_mut::<AgentTable>();
    let home = agents.home[row];
    agents.cash[row] = 1;
    let group = ctx.world.get_mut::<GroupTable>().add(0, home, -1, 3, false);
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .employment
        .insert(
            row as i32,
            Employment {
                employer: group,
                pre_hire_group: None,
            },
        );
    ctx.world.get_mut::<BankState>().international_reserve[trip.to as usize] = 4;
    (home, group)
}

#[test]
fn employer_funds_detailed_working_cash_and_owes_foreign_upkeep_and_home_route_fee() {
    let mut rig = Rig::new();
    let trip = prepare_toll_trip(&mut rig);
    let row = rig.group;
    let (home, group) = employ_the_row(&mut rig, &trip);

    let (local, origin) = rig.with_job(CART, None, false, |job, a| {
        let origin = job.household(home);
        let local = job.household(trip.destination);
        job.s.node[a] = trip.destination;
        job.pay_upkeep(a);
        assert_eq!(job.s.cash[a], 0);
        assert_eq!(job.s.group_cash[group as usize], 0);
        job.s.node[a] = home;
        job.depart(a, home, trip.route);
        (local, origin)
    });
    let world = rig.sim.world();
    let own_age = crate::agents::merchants::exits::own_debts::oldest_age(world, row as i32);
    assert_eq!(own_age, 0, "the employer owes, not the row");
    let debtor = Account::Group(group);
    let close = world.get::<ContractTable>();
    let debts = &close.intermediation.debts;
    assert_eq!(
        debts,
        &[
            Debt {
                debtor,
                creditor: local,
                currency: trip.to,
                kind: DebtKind::EmployerUpkeep,
                accrual_turn: rig.sim.context().turn(),
                row: Some(row as i32),
                outstanding: 6,
            },
            Debt {
                debtor,
                creditor: origin,
                currency: trip.from,
                kind: DebtKind::EmployerRouteFee,
                accrual_turn: rig.sim.context().turn(),
                row: Some(row as i32),
                outstanding: 7,
            },
        ]
    );
    assert!(world.journal.records().iter().any(|record| {
        record.kind == TransferKind::InternalFunding && record.payer == debtor && record.amount == 3
    }));
    assert!(world.journal.records().iter().any(|record| {
        record.kind == TransferKind::Upkeep && record.payee == local && record.amount == 4
    }));
    let ctx = rig.sim.context();
    let restored = Simulation::load(
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
        &rig.sim.save(),
    )
    .unwrap();
    assert_eq!(
        &restored.world().get::<ContractTable>().intermediation.debts,
        debts
    );
}

/// NC30: the week's upkeep and the fee of the road are debts in full.
#[test]
fn a_bankrupt_employer_puts_no_coin_into_the_row() {
    let mut rig = Rig::new();
    let trip = prepare_toll_trip(&mut rig);
    let (home, group) = employ_the_row(&mut rig, &trip);
    let world = &mut rig.sim.context_mut().world;
    stand(world, group, (CompanyState::Bankrupt, false));
    rig.with_job(CART, None, false, |job, a| {
        job.s.node[a] = trip.destination;
        job.pay_upkeep(a);
        job.s.node[a] = home;
        job.depart(a, home, trip.route);
        assert_eq!((job.s.cash[a], job.s.group_cash[group as usize]), (0, 3));
    });
    let world = rig.sim.world();
    let payer = Account::Group(group);
    assert!(world.journal.records().iter().all(|r| r.payer != payer));
    let debts = &world.get::<ContractTable>().intermediation.debts;
    let owed: Vec<_> = debts.iter().map(|debt| (debt.kind, debt.debtor)).collect();
    let kinds = [DebtKind::EmployerUpkeep, DebtKind::EmployerRouteFee];
    assert_eq!(owed, kinds.map(|kind| (kind, payer)));
}

#[test]
fn partially_funded_toll_leaves_exactly_the_unpaid_part_as_the_shippers_debt() {
    let mut rig = Rig::new();
    let trip = prepare_toll_trip(&mut rig);
    let reserves = &mut rig.sim.context_mut().world.get_mut::<BankState>();
    reserves.international_reserve[trip.from as usize] = 0;
    reserves.international_reserve[trip.to as usize] = 4;
    let treasury = depart(&mut rig, &trip);
    let a = rig.group as i32;
    let ctx = rig.sim.context();
    let agents = ctx.world.get::<AgentTable>();
    assert_eq!(agents.destination[a as usize], trip.destination);
    assert_eq!(agents.cash[a as usize], 96);
    assert_eq!(
        toll_debts(ctx),
        [Debt {
            debtor: Account::Merchant(a),
            creditor: treasury,
            currency: trip.to,
            kind: DebtKind::Toll,
            accrual_turn: ctx.turn(),
            row: Some(a),
            outstanding: 6,
        }]
    );
    let accrued: Vec<_> = ctx
        .world
        .journal
        .accruals()
        .iter()
        .map(|accrual| (accrual.payer, accrual.payee, accrual.amount, accrual.kind))
        .collect();
    assert_eq!(
        accrued,
        [(Account::Merchant(a), treasury, 6, TransferKind::RoadToll)]
    );
    let paid: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == TransferKind::RoadToll)
        .map(|record| record.amount)
        .sum();
    assert_eq!(paid, 8, "4 debited at home and 4 credited to the treasury");
}

#[test]
fn reserve_blocked_toll_debt_survives_reload_and_is_collected_with_conservation() {
    let mut rig = Rig::new();
    let trip = prepare_toll_trip(&mut rig);
    let reserves = &mut rig.sim.context_mut().world.get_mut::<BankState>();
    reserves.international_reserve[trip.from as usize] = 0;
    reserves.international_reserve[trip.to as usize] = 0;
    let opening: i64 = toll_debts(rig.sim.context())
        .iter()
        .map(|d| d.outstanding)
        .sum();
    let treasury = depart(&mut rig, &trip);
    let new_unpaid = 10;
    assert_eq!(
        rig.sim.context().world.get::<AgentTable>().cash[rig.group],
        100
    );

    let bytes = rig.sim.save();
    let mut restored = Simulation::load(
        (*rig.sim.context().services.database).clone(),
        (*rig.sim.context().services.map).clone(),
        &bytes,
    )
    .unwrap();
    let ctx = restored.context_mut();
    assert_eq!(toll_debts(ctx).len(), 1);
    let fee_rate = ctx.services.database.config.exchange_fee;
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    world.journal.clear();
    let treasury_cash = |world: &crate::WorldState| match treasury {
        Account::BankReserve(id) => world.get::<BankState>().reserve[id as usize],
        Account::InternationalReserve(id) => {
            world.get::<BankState>().international_reserve[id as usize]
        }
        _ => unreachable!(),
    };

    // Still blocked: nothing moves and the debt stays due.
    let mut budget = ExchangeBudget::new(&world.get::<BankState>().international_reserve);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate,
    };
    assert_eq!(collect_toll_arrears(world, nodes, &mut conversion), 0);
    assert!(world.journal.records().is_empty());

    // A later week with 6 coins of reserve pays 6; the treasury receives exactly that.
    world.get_mut::<BankState>().international_reserve[trip.to as usize] = 6;
    let before = treasury_cash(world);
    let mut budget = ExchangeBudget::new(&world.get::<BankState>().international_reserve);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate,
    };
    let arrears_paid = collect_toll_arrears(world, nodes, &mut conversion);
    assert_eq!(arrears_paid, 6);
    assert_eq!(treasury_cash(world) - before, arrears_paid);
    let closing: i64 = toll_debts(ctx).iter().map(|d| d.outstanding).sum();
    let write_offs = 0;
    assert_eq!(opening + new_unpaid, arrears_paid + closing + write_offs);
    assert_eq!(closing, 4);
}

#[test]
fn collector_pays_the_oldest_toll_first_then_by_creditor_treasury() {
    let mut rig = Rig::new();
    let a = rig.group;
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let home = ctx.world.get::<AgentTable>().home[a];
    let currency = nodes.continent[home as usize];
    assert!(
        ctx.world.get::<BankState>().reserve.len() >= 2,
        "two treasuries"
    );
    ctx.world.get_mut::<AgentTable>().cash[a] = 5;
    let debt = |creditor: i32, turn: i32| Debt {
        debtor: Account::Merchant(a as i32),
        creditor: Account::BankReserve(creditor),
        currency,
        kind: DebtKind::Toll,
        accrual_turn: turn,
        row: Some(a as i32),
        outstanding: 3,
    };
    ctx.world.get_mut::<ContractTable>().intermediation.debts =
        vec![debt(0, 2), debt(1, 1), debt(0, 1)];
    ctx.world.journal.clear();
    let fee_rate = ctx.services.database.config.exchange_fee;
    let mut budget = ExchangeBudget::new(&ctx.world.get::<BankState>().international_reserve);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate,
    };
    assert_eq!(
        collect_toll_arrears(&mut ctx.world, nodes, &mut conversion),
        5
    );
    let paid: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .map(|record| (record.payee, record.amount, record.kind))
        .collect();
    assert_eq!(
        paid,
        [
            (Account::BankReserve(0), 3, TransferKind::RoadToll),
            (Account::BankReserve(1), 2, TransferKind::RoadToll),
        ]
    );
    let left: Vec<_> = toll_debts(ctx)
        .iter()
        .map(|debt| (debt.creditor, debt.accrual_turn, debt.outstanding))
        .collect();
    assert_eq!(
        left,
        [
            (Account::BankReserve(0), 2, 3),
            (Account::BankReserve(1), 1, 1),
        ]
    );
}

#[test]
fn the_age_decides_whether_a_row_lasts_a_trip() {
    let mut rig = Rig::new();
    let trip = prepare_toll_trip(&mut rig);
    let row = rig.group;
    let ctx = rig.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.merchant_bankrupt_weeks = 5;
    ctx.world.get_mut::<crate::SimClock>().turn = 10;
    let debt = Debt {
        debtor: Account::Merchant(row as i32),
        creditor: Account::BankReserve(0),
        currency: trip.from,
        kind: DebtKind::OwnUpkeep,
        accrual_turn: 7,
        row: Some(row as i32),
        outstanding: 1,
    };
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.debts = vec![debt];
    for (turns, lasts) in [(1, true), (2, false)] {
        let routes = rig.sim.context_mut().services.get_mut::<RouteTable>();
        routes.travel_turns[trip.route as usize] = turns;
        let seen = rig.with_job(CART, None, false, |job, a| {
            assert_eq!(job.s.debt_age[a], 3);
            job.lasts_the_trip(a, trip.route, job.s.cash[a] + 1)
        });
        assert_eq!(seen, lasts, "a trip of {turns} weeks");
    }
}
