//! Founding from the purses of a single town (NC4, NC6–8, NC16, NC20).
use crate::common::companies::merchants;
use crate::common::saved_and_loaded;
use crate::era_founding::Town;
use fes_core::Fx;
use fes_sim::agents::companies::{Companies, Company, CompanyFounded, CompanyKind};
use fes_sim::agents::groups::{
    group_start_cash, HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL, KIND_COMPANY,
    KIND_PRIVATE_ENTERPRISE,
};
use fes_sim::agents::intermediation::partnership::Liability;
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::merchants::capital_start;
use fes_sim::agents::merchants::traits::{trait_of, AGGRESSIVE, CAUTIOUS, LOCAL, NORMAL};
use fes_sim::agents::money_ledger::family_at_node;
use fes_sim::agents::regional_guilds::{guild_region, member_of, trade_of};
use fes_sim::agents::{AgentTable, GroupTable, IncomeTaxState, NobleState};
use fes_sim::economy::treasure::{Treasure, TreasureSystem};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{candidates, kind_for};
use fes_sim::testing::run_alone;
use std::sync::Arc;
use Account::{Group, Merchant, Noble};
use CompanyKind::{General, JointStock, LimitedCompany, LimitedPartnership};
use Liability::{Limited, Unlimited};

pub(super) fn town() -> Town {
    let mut t = Town::new(&["mill"]);
    t.ready_for("bakery", 0);
    let ctx = t.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.company.least_stake = 1;
    config.company.merchant_keep_permille = 1000;
    ctx.world.get_mut::<AgentTable>().cash.fill(0);
    ctx.world.get_mut::<NobleState>().cash.fill(0);
    ctx.world.get_mut::<GroupTable>().cash.fill(0);
    t
}

fn family(t: &Town) -> usize {
    family_at_node(t.sim.world(), t.node) as usize
}

/// The same bakery bought by the ordinary investor, including the plot and first inputs.
pub(super) fn cost() -> i64 {
    let mut t = town();
    let row = family(&t);
    let budget = 1_000_000_000;
    t.sim.context_mut().world.get_mut::<GroupTable>().cash[row] = budget;
    let rows = t.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    assert_eq!(t.table().group[rows[0]], row as i32);
    budget - t.sim.world().get::<GroupTable>().cash[row]
}

pub(super) fn fund<const N: usize>(t: &mut Town, spare: [i64; N]) -> [Account; N] {
    let rows: Vec<_> = merchants(&t.sim)
        .filter(|&row| crate::common::on_own_account(t.sim.world(), row as usize))
        .take(N)
        .collect();
    let ctx = t.sim.context_mut();
    let seed = ctx.clock().seed;
    let agents = ctx.world.get_mut::<AgentTable>();
    std::array::from_fn(|i| {
        let row = rows[i] as usize;
        agents.home[row] = t.node;
        agents.node[row] = t.node;
        agents.cash[row] = capital_start(&ctx.services.database.config, seed, rows[i]) + spare[i];
        Merchant(rows[i])
    })
}

pub(super) fn found(t: &mut Town) -> (usize, i32, &Company) {
    let rows = t.run(&mut InvestmentSystem::default());
    assert_eq!(rows.len(), 1);
    let f = rows[0];
    let group = t.table().group[f];
    let world = t.sim.world();
    let book = world.get::<Companies>();
    assert_eq!(book.iter().count(), 1);
    let groups = world.get::<GroupTable>();
    let g = group as usize;
    assert_eq!(
        (
            groups.kind[g],
            groups.node[g],
            groups.category[g],
            groups.cash[g]
        ),
        (KIND_COMPANY, t.node, -1, 0)
    );
    let db = &t.sim.context().services.database;
    let def = &db.facilities[t.table().def_index[f] as usize];
    assert_eq!(def.key, "bakery");
    assert_eq!(
        t.table().cash[f],
        db.config.facility_start_cash[def.tier as usize]
    );
    (f, group, book.get(group).unwrap())
}

#[test]
fn who_can_pay_founds_alone_though_others_have_coins() {
    let mut t = town();
    let price = cost();
    let [rich, _] = fund(&mut t, [price, price - 1]);
    let (_, _, company) = found(&mut t);
    assert_eq!(company.members.len(), 1);
    let owner = &company.members[0];
    assert_eq!((owner.holder, owner.stake), (rich, price));
}

#[test]
fn a_founder_draws_only_what_the_stake_lacks_from_the_vault() {
    use fes_sim::agents::merchants::coins_at_bank::own_coins;
    use fes_sim::agents::private_banks::deposits::deposit;
    use fes_sim::agents::private_banks::PrivateBanks;
    let mut t = town();
    let price = cost();
    let [owner] = fund(&mut t, [price]);
    let Merchant(id) = owner else { unreachable!() };
    let row = id as usize;
    let [_, trade] = t
        .sim
        .world()
        .get::<PrivateBanks>()
        .of_nation(t.nation() as i32);
    let world = &mut t.sim.context_mut().world;
    let before = world.get::<AgentTable>().cash[row];
    let starts = &mut world.get_mut::<IncomeTaxState>().merchant_start;
    starts.resize(row + 1, 0);
    starts[row] = before;
    let savings = before - 37;
    assert_eq!(deposit(world, owner, trade, savings), savings);
    let (_, _, company) = found(&mut t);
    assert_eq!(company.members[0].stake, price);
    let world = t.sim.world();
    assert_eq!(world.get::<AgentTable>().cash[row], 0);
    assert_eq!(own_coins(world, row), before - price);
    assert_eq!(
        world.get::<IncomeTaxState>().merchant_start[row],
        before - price
    );
}

#[test]
fn a_place_that_is_full_founds_nothing() {
    let mut t = town();
    Arc::make_mut(&mut t.sim.context_mut().services.database)
        .config
        .investment_max_per_node = 1;
    fund(&mut t, [1_000_000_000]);
    assert!(t.run(&mut InvestmentSystem::default()).is_empty());
    assert_eq!(t.sim.world().get::<Companies>().iter().count(), 0);
}

#[test]
fn with_three_needed_exactly_three_join() {
    let mut t = town();
    let price = cost();
    let third = price / 3;
    let spare = [price - 2 * third, third, third, third - 1];
    let holders = fund(&mut t, spare);
    let (facility, group, company) = found(&mut t);
    let kind = company.kind;
    let stakes: Vec<_> = company
        .members
        .iter()
        .map(|m| (m.holder, m.stake))
        .collect();
    let expected: Vec<_> = holders.into_iter().zip(spare).take(3).collect();
    assert_eq!(stakes, expected);
    let paid: Vec<_> = t
        .sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|r| r.kind == TransferKind::ShareIssue && r.payee == Group(group))
        .map(|r| (r.payer, r.amount))
        .collect();
    assert_eq!(paid, expected);
    fes_sim::testing::dispatch_alone(t.sim.context_mut()).unwrap();
    let events: Vec<_> = t
        .sim
        .context()
        .events
        .turn_log()
        .iter()
        .filter_map(|e| e.as_any().downcast_ref::<CompanyFounded>())
        .collect();
    assert_eq!(
        events,
        [&CompanyFounded {
            company: group,
            kind,
            node: t.node,
            facility: facility as i32,
            owners: expected
        }]
    );
}

#[test]
fn a_cost_above_the_sum_moves_nothing() {
    let mut t = town();
    let price = cost();
    let half = price / 2;
    fund(&mut t, [half, price - half - 1]);
    let before = candidates(t.sim.context(), t.node);
    assert_eq!(
        before.iter().map(|(_, coins)| coins).sum::<i64>(),
        price - 1
    );
    let count = t.sim.world().get::<GroupTable>().count();
    assert!(t.run(&mut InvestmentSystem::default()).is_empty());
    assert_eq!(candidates(t.sim.context(), t.node), before);
    assert_eq!(t.sim.world().get::<GroupTable>().count(), count);
    assert_eq!(t.sim.world().get::<Companies>().iter().count(), 0);
}

#[test]
fn at_most_one_founding_per_place_and_year() {
    let mut t = town();
    Arc::make_mut(&mut t.sim.context_mut().services.database)
        .config
        .investment_projects_per_node = 3;
    fund(&mut t, [1_000_000_000; 3]);
    found(&mut t);
    assert_eq!(candidates(t.sim.context(), t.node).len(), 2);
}

#[test]
fn each_founding_gets_its_kind_and_liabilities() {
    let mut t = town();
    let [bold, normal, cautious] = fund(&mut t, [1; 3]);
    let row = family(&t);
    let house = Noble(t.node);
    let world = &mut t.sim.context_mut().world;
    for (purse, personality) in [(bold, AGGRESSIVE), (normal, NORMAL), (cautious, CAUTIOUS)] {
        let Merchant(id) = purse else { unreachable!() };
        world.get_mut::<AgentTable>().trait_id[id as usize] = trait_of(personality, LOCAL);
    }
    let groups = world.get_mut::<GroupTable>();
    groups.aid_habit[row] = HABIT_CUSTOMARY;
    let customary = Group(row as i32);
    let [calculating, frugal] = [HABIT_CALCULATING, HABIT_FRUGAL].map(|habit| {
        let id = groups.add(KIND_PRIVATE_ENTERPRISE, t.node, -1, 0, false);
        groups.aid_habit[id as usize] = habit;
        Group(id)
    });
    let check = |owners: &[Account], kind, liabilities: &[Liability]| {
        assert_eq!(
            kind_for(world, owners, false),
            (kind, liabilities.to_vec()),
            "{owners:?}"
        );
    };
    check(&[], JointStock, &[]);
    for owner in [bold, normal, customary] {
        check(&[owner], General, &[Unlimited]);
    }
    for owner in [house, cautious, calculating, frugal] {
        check(&[owner], LimitedCompany, &[Limited]);
    }
    check(&[cautious, customary], General, &[Unlimited, Unlimited]);
    check(&[cautious, frugal], LimitedCompany, &[Limited, Limited]);
    check(
        &[house, cautious, normal],
        LimitedPartnership,
        &[Limited, Unlimited, Unlimited],
    );
    check(
        &[cautious, house, calculating],
        LimitedCompany,
        &[Limited; 3],
    );
    assert_eq!(
        kind_for(world, &[customary, frugal], true),
        (LimitedCompany, vec![Limited; 2])
    );
}

#[test]
fn a_company_takes_the_habit_of_its_largest_family() {
    let price = cost();
    for (part, expected) in [
        (price * 2 / 3, HABIT_FRUGAL),
        (price / 3, HABIT_CALCULATING),
    ] {
        let mut t = town();
        let row = family(&t);
        let ctx = t.sim.context_mut();
        let config = &mut Arc::make_mut(&mut ctx.services.database).config;
        config.aid_habit_calculating = Fx::ONE;
        config.aid_habit_customary = Fx::ZERO;
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.aid_habit[row] = HABIT_FRUGAL;
        groups.cash[row] = group_start_cash(config, KIND_PRIVATE_ENTERPRISE) + part;
        fund(&mut t, [price - part]);
        let (_, group, company) = found(&mut t);
        assert_eq!(company.members.len(), 2);
        let ctx = t.sim.context_mut();
        let seed = ctx.clock().seed;
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.draw_habits(seed, &ctx.services.database.config);
        assert_eq!(groups.aid_habit[group as usize], expected);
        let loaded = saved_and_loaded(&t.sim);
        assert_eq!(
            loaded.world().get::<GroupTable>().aid_habit[group as usize],
            expected
        );
    }
}

#[test]
fn the_new_workshop_is_in_the_guild_of_its_trade() {
    let mut t = town();
    fund(&mut t, [1_000_000_000]);
    let (f, _, _) = found(&mut t);
    let ctx = t.sim.context();
    let guild = member_of(&ctx.world, &ctx.services, f).unwrap() as usize;
    let groups = ctx.world.get::<GroupTable>();
    assert_eq!(groups.node[guild], guild_region(ctx.services.get(), t.node));
    assert_eq!(
        groups.category[guild],
        trade_of(&ctx.services.database, t.table().def_index[f])
    );
}

#[test]
fn a_stake_is_no_loss_and_no_living_of_a_house() {
    let mut t = town();
    let house = t.node as usize;
    let ctx = t.sim.context_mut();
    Arc::make_mut(&mut ctx.services.database)
        .config
        .dispositions
        .work_permille
        .fill(0);
    let nobles = ctx.world.get_mut::<NobleState>();
    nobles.city_holder[house] = t.node;
    nobles.cash[house] = 1_000_000_000;
    let (_, group, company) = found(&mut t);
    assert_eq!(company.members.len(), 1);
    let stake = company.members[0].stake;
    assert!(stake > 0);
    assert!(t
        .sim
        .world()
        .journal
        .records()
        .iter()
        .any(|r| r.payer == Noble(t.node)
            && r.payee == Group(group)
            && r.kind == TransferKind::ShareIssue
            && r.amount == stake));
    run_alone(&mut TreasureSystem, t.sim.context_mut()).unwrap();
    assert_eq!(t.sim.world().get::<Treasure>().last_outflow[house], 0);
}

/// Use the command desk as an independent count of the same room as the weekly desk.
fn room(t: &Town, group: i32) -> i64 {
    let world = t.sim.world();
    let db = &t.sim.context().services.database;
    let expected = fes_sim::commands::bonds::company_room_of(world, db, group);
    let mut rooms = fes_sim::agents::bond_desk::CompanyRooms::default();
    rooms.refresh(world, db);
    assert_eq!(rooms.room(world, &db.config, group as usize), expected);
    expected
}

fn borrower(t: &mut Town, kind: CompanyKind, members: Vec<(Account, i64, Liability)>) -> i32 {
    use crate::common::companies::{plant, Plant};
    let config = &mut Arc::make_mut(&mut t.sim.context_mut().services.database).config;
    config.company_debt_share = Fx::from_permille(500);
    config.limited_debt_share = Fx::from_permille(250);
    plant(
        &mut t.sim,
        t.node,
        Plant {
            kind,
            members,
            facilities: 1,
            ..Plant::default()
        },
    )
}

#[test]
fn a_limited_company_gets_half_the_room_of_a_partnership() {
    let mut t = town();
    let [first, second] = fund(&mut t, [1, 1]);
    let general = borrower(&mut t, General, vec![(first, 1000, Unlimited)]);
    let limited = borrower(&mut t, LimitedCompany, vec![(second, 1000, Limited)]);
    let empty = borrower(&mut t, General, vec![]);
    assert!(room(&t, general) > 0);
    assert_eq!(room(&t, general), 2 * room(&t, limited));
    assert_eq!(room(&t, empty), room(&t, limited));
    let old =
        t.sim
            .context_mut()
            .world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, t.node, -1, 0, false);
    crate::common::companies::add_workshop(&mut t.sim, t.node, old, "mill");
    assert_eq!(room(&t, old), room(&t, general));
}

#[test]
fn a_house_with_950_and_a_merchant_with_50_gets_the_lower_room() {
    use fes_sim::testing::companies::entry_mut;
    let mut t = town();
    let [trader] = fund(&mut t, [1]);
    let house = Noble(t.node);
    let mixed = borrower(
        &mut t,
        LimitedPartnership,
        vec![(house, 950, Limited), (trader, 50, Unlimited)],
    );
    let low = room(&t, mixed);
    assert!(low > 0);
    // The original basis decides even after a loss has changed both stakes.
    let change = |t: &mut Town, base| {
        let members = &mut entry_mut(&mut t.sim.context_mut().world, mixed).members;
        members[0].base = 1000 - base;
        members[1].base = base;
    };
    change(&mut t, 249);
    assert_eq!(room(&t, mixed), low);
    change(&mut t, 250);
    assert_eq!(room(&t, mixed), 2 * low);
    entry_mut(&mut t.sim.context_mut().world, mixed).members[1].estate_since = 0;
    assert_eq!(room(&t, mixed), low);
}

#[test]
fn a_company_over_its_limit_sells_no_new_bond_and_repays_as_agreed() {
    use fes_sim::agents::credit_system::CreditSystem;
    use fes_sim::agents::BondTable;
    use fes_sim::commands::bonds::debt_of;
    let mut t = town();
    let house = Noble(t.node);
    let company = borrower(&mut t, LimitedCompany, vec![(house, 1000, Limited)]);
    let value = fes_sim::agents::asset_prices::facility_value(
        &t.sim.context().services.database,
        t.table(),
        t.table().count() - 1,
    );
    let face = value * 3 / 8;
    let ctx = t.sim.context_mut();
    ctx.world.get_mut::<GroupTable>().cash[company as usize] = face / 4;
    ctx.world.get_mut::<BondTable>().add(company, t.node, face);
    assert_eq!(room(&t, company), 0);
    run_alone(&mut CreditSystem::default(), t.sim.context_mut()).unwrap();
    let world = t.sim.world();
    let remaining = debt_of(world.get::<BondTable>(), company);
    assert!(remaining > 0 && remaining < face);
    assert_eq!(room(&t, company), 0);
    let records = world
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == Group(company) && r.kind == TransferKind::BondRedeem);
    assert_eq!(records.map(|r| r.amount).sum::<i64>(), face - remaining);
}
