use super::*;
use crate::agents::{seeding::continent_money, AgentTable, BankState};
use crate::stats::journal_tests::fixture;

#[test]
fn cash_uses_home_seats_reserves_and_each_weeks_fx() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let mut evidence = RegionalEvidence::default();
    let expected: Vec<_> = (0..nodes.continent_count() as usize)
        .map(|c| i128::from(continent_money(world, nodes, c)))
        .collect();
    let unit = i128::from(Fx::ONE_RAW);
    world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
    evidence.finish_week(world, nodes, &[]);
    let home = world.get::<AgentTable>().home[0] as usize;
    let c = nodes.continent[home] as usize;
    let foreign = nodes
        .continent
        .iter()
        .position(|&id| id != c as i32)
        .unwrap();
    let bank = world.get_mut::<BankState>();
    bank.reserve[0] -= 777; // deposited coins stay in the continent's total
    bank.player_deposit[0] += 777;
    bank.national_custody[0] += 777;
    world.get_mut::<AgentTable>().node[0] = foreign as i32;
    world.get_mut::<AgentTable>().cash[0] += 31;
    world.get_mut::<CurrencyState>().exchange_rate[c] = Fx::from_int(2);
    world.get_mut::<SimClock>().advance();
    evidence.finish_week(world, nodes, &[]);
    let domestic = &evidence.current.by_scope[&Scope::Continent(c as i32)];
    assert_eq!(domestic.held_close_q16, (expected[c] + 31) * unit);
    assert_eq!(domestic.held_sum_q16, (2 * expected[c] + 31) * unit);
    let total: i128 = expected.iter().sum();
    let world_row = &evidence.current.by_scope[&Scope::World];
    assert_eq!(
        world_row.held_sum_q16,
        (2 * total + expected[c] + 62) * unit
    );
    assert_eq!(
        domestic.issued_close_q16,
        i128::from(world.get::<CurrencyState>().coin_supply[c]) * unit
    );
    assert!(evidence.valid_for(world));
}

#[test]
fn annual_employment_weights_all_quarter_end_populations_and_marks_a_partial_year() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let purses = world.get::<PurseState>();
    let a = 0;
    let b = purses
        .node_float
        .iter()
        .position(|p| *p != purses.node_float[a])
        .unwrap();
    let p = purses.node_float[b] as usize;
    world.get_mut::<LaborState>().employment.fill(0);
    world.get_mut::<LaborState>().employment[p] = Fx::ONE_RAW;
    world.get_mut::<HouseholdState>().population.fill(0);
    let mut evidence = RegionalEvidence::default();
    for turn in 3..52 {
        let population = &mut world.get_mut::<HouseholdState>().population;
        population[a] = 2;
        population[b] = if turn < 13 { 1 } else { 4 };
        world.get_mut::<SimClock>().turn = turn;
        evidence.finish_week(world, nodes, &[]);
    }
    let annual = evidence.yearly.back().unwrap();
    let row = &annual.by_scope[&Scope::World];
    assert_eq!(annual.weeks, 49);
    assert!(!annual.complete());
    assert!(!evidence.quarters[0].complete());
    assert!(evidence.quarters[1].complete());
    assert_eq!(row.population_sum, 21);
    assert_eq!(row.employed_sum_q16, 13 * i128::from(Fx::ONE_RAW));
    assert_eq!(
        row.held_close_q16,
        evidence.quarters[3].by_scope[&Scope::World].held_close_q16
    );
    assert_eq!(row.held_sum_q16, 49 * row.held_close_q16);
    assert!(evidence.valid_for(world));
}

#[test]
fn history_retains_four_quarters_and_ten_annual_observations() {
    let mut evidence = RegionalEvidence::default();
    for year in 1..=11 {
        for quarter in 1..=4 {
            evidence.current = RegionalPeriod {
                year,
                quarter,
                weeks: WEEKS_PER_QUARTER as u32,
                by_scope: BTreeMap::from([(Scope::World, RegionalTotals::default())]),
            };
            evidence.close_quarter();
        }
    }
    assert_eq!(evidence.quarters.len(), 4);
    assert!(evidence
        .quarters
        .iter()
        .all(|p| p.year == 11 && p.complete()));
    assert_eq!(evidence.yearly.len(), 10);
    assert_eq!(evidence.yearly[0].year, 2);
    assert!(evidence.yearly.iter().all(RegionalPeriod::complete));

    let sim = fixture();
    assert!(evidence.valid_for(sim.world()));
    evidence.quarters[0]
        .by_scope
        .get_mut(&Scope::World)
        .unwrap()
        .held_sum_q16 = i128::MAX;
    assert!(!evidence.valid_for(sim.world()));
}

mod money {
    use super::*;
    use crate::agents::private_banks::PrivateBanks;
    use crate::agents::{ContractTable, GroupTable};
    use crate::economy::HouseholdCash;
    use crate::stats::account::MoneyClass;
    use crate::SimContext;

    type Rows = BTreeMap<Scope, RegionalTotals>;
    type Field = fn(&RegionalTotals) -> (i128, i128);

    const COINS: [Field; 4] = [
        |r| (r.outside_sum_q16, r.outside_close_q16),
        |r| (r.demand_sum_q16, r.demand_close_q16),
        |r| (r.bank_own_sum_q16, r.bank_own_close_q16),
        |r| (r.overdrawn_sum_q16, r.overdrawn_close_q16),
    ];
    const CLAIMS: [Field; 2] = [
        |r| (r.term_sum_q16, r.term_close_q16),
        |r| (r.fund_sum_q16, r.fund_close_q16),
    ];

    fn latest(evidence: &RegionalEvidence) -> &RegionalPeriod {
        if evidence.current.weeks > 0 {
            &evidence.current
        } else {
            evidence.quarters.back().unwrap()
        }
    }

    /// The week's stocks alone, summed anew from the accounts.
    fn week(world: &WorldState, nodes: &NodeTable, claims: &[BankClaim]) -> Rows {
        let mut evidence = RegionalEvidence::default();
        evidence.finish_week(world, nodes, claims);
        latest(&evidence).by_scope.clone()
    }

    fn coins(row: &RegionalTotals) -> (i128, i128) {
        COINS.iter().fold((0, 0), |(sum, close), field| {
            let (s, c) = field(row);
            (sum + s, close + c)
        })
    }

    /// Runs the fixture and hands every week's own rows and the period's summed rows over.
    fn each_week(weeks: i32, mut check: impl FnMut(&SimContext, &Rows, &Rows)) {
        let mut sim = fixture();
        for _ in 0..weeks {
            sim.step().unwrap();
            let ctx = sim.context();
            let nodes = ctx.services.get::<NodeTable>();
            let alone = week(&ctx.world, nodes, &bank_claims(ctx));
            check(ctx, &alone, &latest(&ctx.world.regional_evidence).by_scope);
        }
    }

    #[test]
    fn the_four_classes_are_all_the_coins_held() {
        each_week(26, |_, alone, summed| {
            for row in alone.values().chain(summed.values()) {
                assert_eq!((row.held_sum_q16, row.held_close_q16), coins(row));
            }
        });
    }

    #[test]
    fn issued_coins_are_money_plus_bank_coins_plus_debts() {
        each_week(26, |_, alone, summed| {
            let issuers = |rows: &Rows| {
                rows.iter()
                    .filter(|(scope, _)| matches!(scope, Scope::World | Scope::Continent(_)))
                    .map(|(_, row)| *row)
                    .collect::<Vec<_>>()
            };
            let rows = [issuers(alone), issuers(summed)].concat();
            assert!(rows.len() >= 4);
            for row in rows {
                assert_eq!((row.issued_sum_q16, row.issued_close_q16), coins(&row));
            }
        });
    }

    /// What stands at the node itself, by the accounts and the banks seated there.
    fn own_seats(ctx: &SimContext, node: i32, claims: &[BankClaim]) -> [i128; 6] {
        let world = &ctx.world;
        let groups = world.get::<GroupTable>();
        let mut own = [0_i128; 6];
        for (account, balance) in Account::balances(world).filter(|(a, _)| a.node(world) == node) {
            let class = match account.money_class(groups) {
                _ if balance < 0 => 3,
                MoneyClass::Outside => 0,
                MoneyClass::Demand => 1,
                MoneyClass::BankOwn | MoneyClass::Hoarded => 2,
            };
            own[class] += i128::from(balance);
        }
        for &(_, term, fund) in claims.iter().filter(|claim| claim.0 == node) {
            own[4] += i128::from(term);
            own[5] += i128::from(fund);
        }
        own.map(|coins| coins * i128::from(Fx::ONE_RAW))
    }

    #[test]
    fn a_scope_is_the_sum_of_its_children() {
        let fields = [COINS.as_slice(), CLAIMS.as_slice()].concat();
        each_week(26, |ctx, alone, _| {
            let nodes = ctx.services.get::<NodeTable>();
            let claims = bank_claims(ctx);
            let scope_of = |node: usize| match nodes.level_of(node as i32) {
                WorldLevel::Region => Some(Scope::Region(node as i32)),
                WorldLevel::Nation => Some(Scope::Nation(node as i32)),
                WorldLevel::Continent => Some(Scope::Continent(nodes.continent[node])),
                _ => None,
            };
            let closes = |scope: Scope| fields.iter().map(move |field| field(&alone[&scope]).1);
            let parents = (0..nodes.count())
                .filter(|&node| nodes.level_of(node as i32) != WorldLevel::Region)
                .filter_map(|node| Some((node as i32, scope_of(node)?)));
            let mut seen = 0;
            for (node, scope) in parents {
                seen += 1;
                let mut expected = own_seats(ctx, node, &claims).to_vec();
                let children = (0..nodes.count()).filter(|&child| nodes.parent[child] == node);
                let below = children
                    .filter_map(scope_of)
                    .flat_map(|child| closes(child).enumerate());
                below.for_each(|(field, coins)| expected[field] += coins);
                assert_eq!(closes(scope).collect::<Vec<_>>(), expected, "{scope:?}");
            }
            assert!(seen > 2);
        });
    }

    #[test]
    fn overdrawn_is_never_positive_and_outside_never_negative() {
        each_week(26, |ctx, alone, summed| {
            for row in alone.values().chain(summed.values()) {
                assert!(row.overdrawn_sum_q16 <= 0 && row.overdrawn_close_q16 <= 0);
                assert!(row.outside_sum_q16 >= 0 && row.outside_close_q16 >= 0);
            }
            assert!(ctx.world.regional_evidence.valid_for(&ctx.world));
        });
    }

    #[test]
    fn m2_is_at_least_m1() {
        let mut claims = 0;
        each_week(26, |_, alone, summed| {
            for row in alone.values().chain(summed.values()) {
                assert!(row.m2_mean_q16(1) >= row.m1_mean_q16(1));
                claims += row.term_sum_q16 + row.fund_sum_q16;
            }
        });
        assert!(claims > 0, "the fixture has time deposits or fund units");
    }

    /// The rows of one scope before and after a change of the world, the claims left out.
    fn moved(
        scope: impl Fn(&WorldState, &NodeTable) -> Scope,
        change: impl FnOnce(&mut WorldState),
    ) -> [RegionalTotals; 2] {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let scope = scope(&ctx.world, nodes);
        let before = week(&ctx.world, nodes, &[])[&scope];
        change(&mut ctx.world);
        [before, week(&ctx.world, nodes, &[])[&scope]]
    }

    #[test]
    fn a_debt_in_one_entry_does_not_hide_coins_in_another() {
        let unit = i128::from(Fx::ONE_RAW);
        let mut was = 0;
        let [before, after] = moved(
            |world, nodes| {
                let mut node = world.household_account_node(0);
                while nodes.level_of(node) != WorldLevel::Region {
                    node = nodes.parent[node as usize];
                }
                Scope::Region(node)
            },
            |world| {
                let cash = world.get_mut::<HouseholdCash>();
                was = i128::from(cash.cash[0] + cash.spent[0]);
                (cash.cash[0], cash.spent[0]) = (-10, 0);
                assert!(world.contract_cash.insert(0, 4).is_none());
            },
        );
        assert!(was >= 0);
        assert_eq!(
            after.outside_close_q16 - before.outside_close_q16,
            (4 - was) * unit
        );
        assert_eq!(
            after.overdrawn_close_q16 - before.overdrawn_close_q16,
            -10 * unit
        );
        assert_eq!(
            after.held_close_q16 - before.held_close_q16,
            (-6 - was) * unit
        );
    }

    #[test]
    fn held_company_tax_is_money_and_the_reserve_is_not() {
        let unit = i128::from(Fx::ONE_RAW);
        let [before, after] = moved(
            |world, _| Scope::Nation(world.account_nation_node(0)),
            |world| {
                let Account::CompanyTaxHold(id) = Account::company_tax_hold(world, 0, 0) else {
                    unreachable!()
                };
                *world
                    .get_mut::<ContractTable>()
                    .company_tax
                    .hold_cash_mut(id) += 7;
                world.get_mut::<BankState>().reserve[0] += 5;
            },
        );
        assert_eq!(after.outside_close_q16 - before.outside_close_q16, 7 * unit);
        assert_eq!(
            after.bank_own_close_q16 - before.bank_own_close_q16,
            5 * unit
        );
        assert_eq!(after.m1_mean_q16(1) - before.m1_mean_q16(1), 7 * unit);
    }

    #[test]
    fn a_banks_own_cash_is_in_no_money() {
        let unit = i128::from(Fx::ONE_RAW);
        let seat = |world: &WorldState| {
            let bank = world.get::<PrivateBanks>().postal[0];
            (bank as usize, world.get::<GroupTable>().node[bank as usize])
        };
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let (bank, node) = seat(&ctx.world);
        let continent = nodes.continent[node as usize];
        let scope = Scope::Continent(continent);
        let before = week(&ctx.world, nodes, &[])[&scope];
        let world = &mut ctx.world;
        let payer = (0..world.get::<HouseholdCash>().cash.len())
            .find(|&n| {
                let home = world.household_account_node(n as i32) as usize;
                nodes.continent[home] == continent && world.get::<HouseholdCash>().cash[n] >= 100
            })
            .unwrap();
        world.get_mut::<HouseholdCash>().cash[payer] -= 100;
        world.get_mut::<GroupTable>().cash[bank] += 100;
        let after = week(world, nodes, &[])[&scope];
        assert_eq!(before.m1_mean_q16(1) - after.m1_mean_q16(1), 100 * unit);
        assert_eq!(
            after.bank_own_close_q16 - before.bank_own_close_q16,
            100 * unit
        );
        assert_eq!(after.held_close_q16, before.held_close_q16);
    }

    #[test]
    fn a_save_with_an_overdrawn_account_loads() {
        let mut sim = fixture();
        for _ in 0..3 {
            sim.step().unwrap();
        }
        let load = |sim: &crate::Simulation| {
            let services = &sim.context().services;
            let (db, map) = ((*services.database).clone(), (*services.map).clone());
            crate::Simulation::load(db, map, &sim.save())
        };
        let debt = |sim: &mut crate::Simulation, coins: i128| {
            let rows = &mut sim.context_mut().world.regional_evidence.current.by_scope;
            let row = rows.get_mut(&Scope::World).unwrap();
            // The classes stay the coins held.
            row.held_sum_q16 += coins - row.overdrawn_sum_q16;
            row.held_close_q16 += coins - row.overdrawn_close_q16;
            row.overdrawn_sum_q16 = coins;
            row.overdrawn_close_q16 = coins;
        };
        debt(&mut sim, -10 * i128::from(Fx::ONE_RAW));
        let resumed = load(&sim).unwrap();
        assert_eq!(
            sim.world().regional_evidence,
            resumed.world().regional_evidence
        );
        debt(&mut sim, 1);
        assert!(load(&sim).is_err(), "a debt above zero is refused");
    }

    /// The claims taken in one pass are what the bank views show, a fund's short sale included.
    #[test]
    fn claims_are_the_figures_of_each_bank() {
        use crate::agents::intermediation::partnership::rig::without_members;
        use crate::agents::private_banks::fund::{fund_holder, FundTable};
        let mut sim = without_members(fixture());
        for _ in 0..30 {
            sim.step().unwrap();
        }
        let ctx = sim.context_mut();
        let bank = ctx.world.get::<FundTable>().bank[0];
        let shares = ctx.world.get_mut::<crate::agents::securities::ShareTable>();
        let facility = 0;
        shares.add(facility, fund_holder(bank), 40);
        let shorts = ctx.world.get_mut::<crate::agents::ShortTable>();
        shorts.add(fund_holder(bank), false, facility, bank, 7);
        let ctx = sim.context();
        let r = crate::agents::asset_prices::Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<crate::world::NodeBanks>(),
        };
        let private = ctx.world.get::<PrivateBanks>();
        let banks = private.postal.iter().chain(&private.trade);
        let groups = ctx.world.get::<GroupTable>();
        let expected: Vec<BankClaim> = banks
            .filter(|&&bank| bank >= 0)
            .map(|&bank| {
                let figures = crate::views::bank_figures(&ctx.world, r, bank);
                let seat = groups.node[bank as usize];
                (seat, figures.term_deposits, figures.fund_value)
            })
            .collect();
        assert!(expected.iter().any(|claim| claim.1 > 0));
        assert!(expected.iter().any(|claim| claim.2 > 0));
        assert_eq!(bank_claims(ctx), expected);
    }

    /// A debt above all other coins of the region in one week and less the next.
    #[test]
    fn a_region_in_net_debt_for_a_week_is_accepted() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let node = ctx.world.get::<crate::agents::FacilityTable>().node[0];
        let scope = Scope::Region(nodes.ancestor_at(node, WorldLevel::Region));
        let world = &mut ctx.world;
        let held = week(world, nodes, &[])[&scope].held_close_q16 >> 16;
        for debt in [held as i64 + 100, 2 * held as i64 + 100] {
            let mut evidence = RegionalEvidence::default();
            let cash = world.get::<crate::agents::FacilityTable>().cash[0];
            for change in [debt, 0] {
                world.get_mut::<crate::agents::FacilityTable>().cash[0] = cash - change;
                evidence.finish_week(world, nodes, &[]);
            }
            let row = evidence.current.by_scope[&scope];
            assert!(row.held_sum_q16 < row.held_close_q16 || row.held_sum_q16 < 0);
            assert!(evidence.valid_for(world), "{debt}");
        }
    }
}
