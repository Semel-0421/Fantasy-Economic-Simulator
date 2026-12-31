use super::*;
use crate::stats::Account;
use crate::testing::requests::make_treasure;

/// Households lay treasure by, so a request for it needs no room on the shelf.
#[test]
fn a_full_shelf_takes_ordered_treasure_and_nothing_else() {
    let mut rig = Rig::new();
    let (node, good) = (rig.node, rig.good);
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).expect("a shelf");
    let room = markets.consign_room(cell);
    assert!(markets.consign_owned(cell, Account::Merchant(0), room));
    rig.with_job(PACK, 0, false, |job, _| {
        assert_eq!(job.town_room(node, good, 7), 0);
    });
    make_treasure(&mut rig.sim.context_mut().world, good);
    rig.with_job(PACK, 0, false, |job, _| {
        assert_eq!(job.town_room(node, good, 7), 7);
    });
}

#[test]
fn only_dispatched_cargo_contributes_to_freight_when_unloaded() {
    let mut rig = Rig::new();
    let source = rig.node;
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let mut source_cells = (0..markets.market_cell_count[source as usize])
        .map(|n| (markets.market_cell_start[source as usize] + n) as usize);
    let (cell, route, destination, resale_cell) = source_cells
        .find_map(|cell| {
            let start = routes.out_start[source as usize] as usize;
            (start..start + routes.out_count[source as usize] as usize).find_map(|index| {
                let route = routes.route_index[index];
                let dest = routes.to[route as usize] as usize;
                if nodes.continent[dest] != nodes.continent[source as usize] {
                    return None;
                }
                Some((
                    cell,
                    route,
                    dest,
                    markets.try_find_cell(dest, markets.cell_good[cell])?,
                ))
            })
        })
        .expect("a domestic route with a shared good");
    rig.good = markets.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let local = groups.add_wholesaler(source) as usize;
    let remote = groups.add_wholesaler(destination as i32) as usize;
    rig.system.caches.refresh_insurers(ctx);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 10;
    markets.price[resale_cell] = 10;
    assert!(markets.consign_owned(cell, Account::Group(local as i32), 10));

    rig.with_job(PACK, 0, false, |job, a| {
        job.x.first_row[a] = 0;
        job.x.next_row = vec![-1];
        job.s.cash[a] = 10_000_000;
        assert!(job.buy_load(a, source, cell as i32, 4));
        job.s.group_cash[local] = 8;
        job.x.resale_room.insert(cell, 4);
        let mut carried = 4;
        job.sell_for_coins(a, source, 0, cell as i32, 8, &mut carried);
        assert_eq!(carried, 3);
        job.depart(a, source, route);
        assert_eq!(job.s.destination[a], destination as i32);
        job.s.group_cash[remote] = 16;
        job.x.resale_room.insert(resale_cell, 3);
        job.sell_for_coins(
            a,
            destination as i32,
            0,
            resale_cell as i32,
            8,
            &mut carried,
        );
        assert_eq!(carried, 1);
    });

    let freight = &rig.sim.context().world.merchant_freight;
    let delivered = &freight.quarter(1, 1).unwrap().delivered;
    assert_eq!(delivered.len(), 1);
    assert_eq!(
        delivered.get(&(source, destination as i32, rig.good)),
        Some(&2)
    );
}

mod raids {
    //! Plan 3 step 2, plan lines 290-292: raids and insurance on a mixed-title detailed load.
    use super::*;
    use crate::agents::cargo::{merchant_holder, CargoLot};
    use crate::agents::intermediation::{
        CarriageAssignment, CarriageTerms, Loss, LossCause, RiskTerms, SettlementStatus,
    };
    use crate::agents::merchants::job::JobPlaces;
    use crate::agents::regional_guilds::{guild_region, GuildIndex};
    use crate::agents::trade_books::TradeBooks;
    use crate::agents::{CargoTable, ContractTable};
    use crate::stats::losses::CarryingLossCause;
    use crate::stats::{Record, TransferKind};
    use fes_core::DetRandom;

    /// The §6 domestic insurance case: own cargo 600, customer cargo 400 at price 10.
    const PRICE: i32 = 1_000;

    pub(super) struct Trip {
        pub route: i32,
        pub node: i32,
        pub destination: i32,
        pub good: i32,
        /// The row's owning group and a customer group.
        pub group: i32,
        pub customer: i32,
    }

    /// A domestic route whose destination's first cell prices a good, with no cargo on the row.
    pub(super) fn prepare(rig: &mut Rig) -> Trip {
        let a = rig.group;
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let routes = ctx.services.get::<RouteTable>();
        let markets = ctx.world.get::<MarketStore>();
        let agents = ctx.world.get::<AgentTable>();
        let (node, route, destination) = (0..agents.count())
            .find_map(|row| {
                let node = agents.node[row];
                let start = routes.out_start[node as usize] as usize;
                (start..start + routes.out_count[node as usize] as usize).find_map(|k| {
                    let route = routes.route_index[k];
                    let to = routes.to[route as usize];
                    (nodes.continent[to as usize] == nodes.continent[node as usize]
                        && markets.market_cell_count[to as usize] > 0)
                        .then_some((node, route, to))
                })
            })
            .expect("a domestic route to a market");
        let cell = markets.market_cell_start[destination as usize] as usize;
        let good = markets.cell_good[cell];
        ctx.world.get_mut::<MarketStore>().price[cell] = PRICE;
        let groups = ctx.world.get_mut::<GroupTable>();
        let group = groups.add(0, node, -1, 0, false);
        let customer = groups.add(0, node, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.node[a] = node;
        agents.home[a] = node;
        agents.destination[a] = -1;
        agents.group[a] = group;
        agents.association[a] = -1;
        ctx.world
            .get_mut::<CargoTable>()
            .clear(merchant_holder(a as i32));
        rig.system.prepare_scratch(rig.sim.context());
        rig.system.caches.refresh_insurers(rig.sim.context_mut());
        Trip {
            route,
            node,
            destination,
            good,
            group,
            customer,
        }
    }

    /// Sign a contract for a customer's cargo carried by the row's group.
    pub(super) fn sign(rig: &mut Rig, trip: &Trip, units: i32) -> i32 {
        let a = rig.group as i32;
        let contracts = rig.sim.context_mut().world.get_mut::<ContractTable>();
        let id = contracts.intermediation.allocate_contract_id();
        let customer = Account::Group(trip.customer);
        contracts.intermediation.carriage.insert(
            id,
            CarriageTerms {
                shipper: customer,
                carrier: Account::Group(trip.group),
                owner: customer,
                custodian: Account::Merchant(a),
                lot: id,
                signed_units: units,
                delivered_units: 0,
                losses: Vec::new(),
                allowance_units: 0,
                deadline_turn: 50,
                replacement_deadline_turn: 50,
                unit_price: i64::from(PRICE),
                freight: 0,
                currency: 0,
                risk: RiskTerms::default(),
                replacement: None,
                penalty: 0,
                status: SettlementStatus::Open,
                settlements: Vec::new(),
                closed_turn: None,
            },
        );
        contracts.detailed_carriage.insert(
            id,
            CarriageAssignment {
                row: a,
                destination: trip.destination,
                good: trip.good,
                deadline_value: None,
                replacement_losses: Vec::new(),
            },
        );
        id
    }

    /// Job rules for a forced raid on a domestic trip, with this load's fixture shares.
    pub(super) fn raid_rules(r: &mut JobRules, a: usize) {
        r.encounters_off = false;
        r.cargo_loss_raw = Fx::from_permille(300).raw();
        r.cash_loss_raw = 0;
        r.insurance_premium_raw = Fx::from_permille(30).raw();
        r.insurance_refund_raw = Fx::from_permille(800).raw();
        r.guard_base_cost = 0;
        r.guard_reduction_raw = 0;
        r.hedge_fee_raw = 0;
        // Every encounter of this row takes cargo rather than coins.
        r.seed = (0..)
            .find(|&seed| {
                let mut rng = DetRandom::for_key(seed, r.turn, r.encounter_stream, a as i32, 1);
                rng.next_fx01();
                rng.next_int(2) != 0
            })
            .expect("a seed for a cargo raid");
    }

    /// Runs `f` on the job with fixture rules and every route certain to meet an encounter.
    pub(super) fn with_raid_job<T>(
        rig: &mut Rig,
        trip: &Trip,
        rules: impl FnOnce(&mut JobRules, usize),
        f: impl FnOnce(&mut DetailedJob, usize) -> T,
    ) -> T {
        let a = rig.group;
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<AgentTable>().vehicle[a] = PACK;
        ctx.world.journal.clear();
        let traits = MerchantTraitTable::new(&ctx.services.database.config);
        let mut state = JobState::take_from(&mut ctx.world);
        let mut r = job_rules(ctx);
        rules(&mut r, a);
        let statics = rig.system.statics.as_ref().expect("statics");
        let base = places(ctx, statics, &rig.system.caches);
        let danger = vec![Fx::ONE_RAW; base.route_danger_raw.len()];
        let places = JobPlaces {
            route_danger_raw: &danger,
            route_expected_loss: &[],
            ..base
        };
        let in_company_tax = |account, turn| {
            crate::agents::intermediation::tax::quarterly_taxpayer(&ctx.world, account, turn)
                .is_some()
        };
        let orders: (GuildOf, OrderTax) = (&|_| None, &|_, _| (0, Account::Genesis));
        let names = NameLaw::read(&ctx.world, &ctx.services);
        let groups = groups_of(ctx, (statics, &traits), &in_company_tax, orders, &names);
        let x = &mut rig.system.scratch;
        // Index the destination's first cell (its lowest good), as the job's turn start would.
        let words = x.cell_bits.len() / places.cell_start.len();
        let word = trip.destination as usize * words + (trip.good >> 6) as usize;
        x.cell_bits[word] |= 1 << (trip.good & 63);
        x.cells_before[word] = 0;
        x.first_row[a] = -1;
        x.next_row = vec![-1; state.cargo_holder.len()];
        let mut job = DetailedJob {
            r: &r,
            p: &places,
            g: &groups,
            s: &mut state,
            x,
        };
        job.s.cash[a] = 10_000_000;
        let insurer = job.insurer(a, (trip.node, trip.route), 1_000).0;
        match insurer {
            Account::Group(id) => job.s.group_cash[id as usize] = 10_000_000,
            Account::Households(id) => job.s.household_cash[id as usize] = 10_000_000,
            other => unreachable!("insurer {other:?}"),
        }
        let result = f(&mut job, a);
        state.restore(&mut ctx.world);
        result
    }

    pub(super) fn own_lot(units: i32, owner: Account, node: i32) -> CargoLot {
        let mut lot = CargoLot::loaded(units, None, node);
        lot.title = Some((owner, None));
        lot
    }

    fn paid(records: &[Record], kind: TransferKind, payee: Account) -> i64 {
        records
            .iter()
            .filter(|r| r.kind == kind && r.payee == payee)
            .map(|r| r.amount)
            .sum()
    }

    #[test]
    fn insured_group_cargo_pays_the_owner_and_never_the_customer() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let contract = sign(&mut rig, &trip, 40);
        let (group, customer) = (Account::Group(trip.group), Account::Group(trip.customer));
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let (insurer, vehicle_premium, rules) =
            with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
                job.add_cargo(a, good, own_lot(60, group, node));
                let lot =
                    CargoLot::loaded(40, None, node).with_carriage_title(customer, contract, false);
                job.add_cargo(a, good, lot);
                job.s.group_cash[trip.group as usize] = 100_000;
                job.depart(a, node, route);
                let vehicle = usize::from(job.g.vehicle[a]);
                (
                    job.insurer(a, (node, route), 1_000).0,
                    job.g.vehicle_premium[vehicle],
                    job.r.clone(),
                )
            });
        let records = rig.sim.context().world.journal.records().to_vec();
        // §6: the premium is on own cargo only; group cargo is funded under P7.
        let premium = Fx::mul_int_raw(
            Fx::mul_int_raw(60_000, rules.insurance_premium_raw),
            vehicle_premium,
        );
        assert!(premium > 0);
        assert_eq!(paid(&records, TransferKind::Premium, insurer), premium);
        assert_eq!(paid(&records, TransferKind::InternalFunding, row), premium);
        assert!(records
            .iter()
            .any(|r| r.kind == TransferKind::InternalFunding
                && r.payer == group
                && r.payee == row));
        // The group receives the claim on its lost cargo; the customer receives nothing.
        let lost_value = Fx::mul_int_raw(60_000, rules.cargo_loss_raw);
        let claim = Fx::mul_int_raw(lost_value, rules.insurance_refund_raw);
        assert_eq!(paid(&records, TransferKind::Claim, group), claim);
        assert_eq!(paid(&records, TransferKind::Claim, customer), 0);
        assert_eq!(paid(&records, TransferKind::Claim, row), 0);
        // Physical loss per good by units: 30 of 100, 12 from the contract, 18 from own stock.
        let lost = Fx::mul_int_raw(100, rules.cargo_loss_raw) as i32;
        let world = &rig.sim.context().world;
        let holder = merchant_holder(rig.group as i32);
        assert_eq!(
            world.get::<CargoTable>().quantity_of(holder, good),
            100 - lost
        );
        let shares = crate::agents::intermediation::carriage::allocate_raid_loss(
            lost,
            [(Some(contract), 40), (None, 60)],
        );
        let contract_loss = shares[0].units;
        let contracts = world.get::<ContractTable>();
        assert_eq!(
            contracts.intermediation.carriage[&contract].losses,
            [Loss {
                cause: LossCause::Raid,
                units: contract_loss
            }]
        );
        assert!(contracts.detailed_carriage[&contract]
            .replacement_losses
            .is_empty());
        let carried = world
            .get::<CargoTable>()
            .basis_lots()
            .filter(|&(h, g, lot)| h == holder && g == good && lot.contract_id() == Some(contract))
            .map(|(_, _, lot)| lot.units)
            .sum::<i32>();
        assert_eq!(carried, 40 - contract_loss);
        // Loss evidence keeps each lot's legal owner.
        let evidence = &world.loss_evidence.carrying.current;
        let units_of = |owner| -> i64 {
            evidence
                .iter()
                .filter(|(key, _)| key.owner == owner && key.cause == CarryingLossCause::RoadTheft)
                .map(|(_, inv)| inv.known_units + inv.unknown_units)
                .sum()
        };
        assert_eq!(units_of(customer), i64::from(contract_loss));
        assert_eq!(units_of(group), i64::from(lost - contract_loss));
    }

    #[test]
    fn hired_row_gets_p7_funds_for_premium_and_guards_and_employer_receives_claim() {
        use crate::agents::intermediation::Employment;

        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let contract = sign(&mut rig, &trip, 40);
        let employer = Account::Group(trip.group);
        let customer = Account::Group(trip.customer);
        let row = Account::Merchant(rig.group as i32);
        let ctx = rig.sim.context_mut();
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                rig.group as i32,
                Employment {
                    employer: trip.group,
                    pre_hire_group: None,
                },
            );
        let rules = |rules: &mut JobRules, a| {
            raid_rules(rules, a);
            rules.guard_base_cost = 500;
            rules.guard_cost_share_raw = 0;
            rules.guard_reduction_raw = Fx::from_permille(400).raw();
            rules.seed = (0..)
                .find(|&seed| {
                    let mut rng =
                        DetRandom::for_key(seed, rules.turn, rules.encounter_stream, a as i32, 1);
                    rng.next_fx01().raw() < Fx::ONE_RAW / 2 && rng.next_int(2) != 0
                })
                .unwrap();
        };
        let (insurer, household, premium) = with_raid_job(&mut rig, &trip, rules, |job, a| {
            let (node, good) = (trip.node, trip.good);
            job.add_cargo(a, good, own_lot(60, employer, node));
            job.add_cargo(
                a,
                good,
                CargoLot::loaded(40, None, node).with_carriage_title(customer, contract, false),
            );
            job.s.group_cash[trip.group as usize] = 100_000;
            job.s.cash[a] = 0;
            job.depart(a, node, trip.route);
            assert_eq!(job.s.cash[a], 0);
            let factor = job.g.vehicle_premium[usize::from(job.g.vehicle[a])];
            let premium =
                Fx::mul_int_raw(Fx::mul_int_raw(60_000, job.r.insurance_premium_raw), factor);
            (
                job.insurer(a, (node, trip.route), premium).0,
                job.household(node),
                premium,
            )
        });
        let records = rig.sim.world().journal.records();
        for (kind, payee, amount) in [
            (TransferKind::Premium, insurer, premium),
            (TransferKind::EscortFee, household, 500),
        ] {
            let index = records
                .iter()
                .position(|record| {
                    record.kind == kind && record.payee == payee && record.amount == amount
                })
                .unwrap();
            let funding = &records[index - 1];
            assert_eq!(
                (funding.kind, funding.payer, funding.payee, funding.amount),
                (TransferKind::InternalFunding, employer, row, amount)
            );
        }
        assert!(paid(records, TransferKind::Claim, employer) > 0);
        assert_eq!(paid(records, TransferKind::Claim, customer), 0);
    }

    #[test]
    fn a_foreign_owner_group_funds_and_receives_through_the_turn_budget() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = nodes.continent[trip.node as usize];
        let abroad = (0..nodes.count())
            .find(|&n| nodes.continent[n] != home)
            .expect("a second currency area") as i32;
        let foreign = nodes.continent[abroad as usize];
        ctx.world.get_mut::<GroupTable>().node[trip.group as usize] = abroad;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates[home as usize] = Fx::ONE;
        rates[foreign as usize] = Fx::ONE;
        rig.system.caches.prepare_coins(ctx);
        let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserves[home as usize] = 100_000_000;
        reserves[foreign as usize] = 100_000_000;
        let contract = sign(&mut rig, &trip, 40);
        let (group, customer) = (Account::Group(trip.group), Account::Group(trip.customer));
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let fee_rules = |r: &mut JobRules, a| {
            raid_rules(r, a);
            r.exchange_fee_raw = Fx::from_permille(50).raw();
        };
        let (insurer, premium, rules) = with_raid_job(&mut rig, &trip, fee_rules, |job, a| {
            job.add_cargo(a, good, own_lot(60, group, node));
            let lot =
                CargoLot::loaded(40, None, node).with_carriage_title(customer, contract, false);
            job.add_cargo(a, good, lot);
            job.s.group_cash[trip.group as usize] = 100_000;
            let before = job.x.trip_stats[13];
            job.depart(a, node, route);
            (
                job.insurer(a, (node, route), 1_000).0,
                job.x.trip_stats[13] - before,
                job.r.clone(),
            )
        });
        let world = &rig.sim.context().world;
        let records = world.journal.records();
        assert!(premium > 0);
        // The group converts its premium share; the row receives it whole in home coins.
        assert_eq!(paid(records, TransferKind::InternalFunding, row), premium);
        assert!(records.iter().any(|r| r.payer == group
            && r.payee == Account::InternationalReserve(foreign)
            && r.kind == TransferKind::FxFee));
        // The insurer's claim debit, its fee and any unpaid part make up the whole claim.
        let claim = Fx::mul_int_raw(
            Fx::mul_int_raw(60_000, rules.cargo_loss_raw),
            rules.insurance_refund_raw,
        );
        let debit: i64 = records
            .iter()
            .filter(|r| {
                r.payer == insurer && matches!(r.kind, TransferKind::Claim | TransferKind::FxFee)
            })
            .map(|r| r.amount)
            .sum();
        let unpaid: i64 = world
            .journal
            .accruals()
            .iter()
            .filter(|r| r.payer == insurer && r.payee == group && r.kind == TransferKind::Claim)
            .map(|r| r.amount)
            .sum();
        assert_eq!(debit + unpaid, claim);
        let received = paid(records, TransferKind::Claim, group);
        assert!(0 < received && received < claim, "{received} of {claim}");
        assert_eq!(paid(records, TransferKind::Claim, customer), 0);
    }

    #[test]
    fn what_the_insurer_cannot_pay_is_its_debt_to_the_owner() {
        use crate::agents::intermediation::{Debt, DebtKind};
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let group = Account::Group(trip.group);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let (insurer, currency, turn) = with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
            job.add_cargo(a, good, own_lot(60, group, node));
            job.s.group_cash[trip.group as usize] = 100_000;
            let insurer = job.insurer(a, (node, route), 1_000).0;
            // The premium alone does not cover the claim.
            match insurer {
                Account::Group(guild) => job.s.group_cash[guild as usize] = 0,
                Account::Households(home) => job.s.household_cash[home as usize] = 0,
                _ => unreachable!("an insurer is a guild or the households"),
            }
            job.depart(a, node, route);
            (insurer, job.p.continent[node as usize], job.r.turn)
        });
        let world = rig.sim.world();
        let accruals = world.journal.accruals().iter();
        let mut unpaid = accruals.filter(|entry| entry.kind == TransferKind::Claim);
        let outstanding = unpaid.next().expect("an unpaid part").amount;
        assert!(outstanding > 0 && unpaid.next().is_none());
        assert_eq!(
            world.get::<ContractTable>().intermediation.debts,
            [Debt {
                debtor: insurer,
                creditor: group,
                currency,
                kind: DebtKind::Claim,
                accrual_turn: turn,
                row: Some(rig.group as i32),
                outstanding,
            }]
        );
    }

    /// The coins an owner abroad nets from a claim and those the insurer pays, when the insurer
    /// has its coins at once or only a week later.
    fn claim_abroad(late: bool) -> (i64, i64) {
        use crate::agents::intermediation::arrears::claim_tests::close_week;
        const RICH: i64 = 10_000_000;
        let fee_rate = Fx::from_permille(50);
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = nodes.continent[trip.node as usize];
        let abroad = (0..nodes.count())
            .find(|&n| nodes.continent[n] != home)
            .expect("a second currency area");
        let foreign = nodes.continent[abroad];
        ctx.world.get_mut::<GroupTable>().node[trip.group as usize] = abroad as i32;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates[home as usize] = Fx::from_permille(700);
        rates[foreign as usize] = Fx::ONE;
        rig.system.caches.prepare_coins(ctx);
        let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserves[home as usize] = 100_000_000;
        reserves[foreign as usize] = 100_000_000;
        let group = Account::Group(trip.group);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let fee_rules = |r: &mut JobRules, a| {
            raid_rules(r, a);
            r.exchange_fee_raw = fee_rate.raw();
        };
        let insurer = with_raid_job(&mut rig, &trip, fee_rules, |job, a| {
            job.add_cargo(a, good, own_lot(60, group, node));
            job.s.group_cash[trip.group as usize] = 100_000;
            let insurer = job.insurer(a, (node, route), 1_000).0;
            // Too deep in debt for the premium to pay any of the claim.
            let coins = if late { -RICH } else { RICH };
            match insurer {
                Account::Group(guild) => job.s.group_cash[guild as usize] = coins,
                Account::Households(home) => job.s.household_cash[home as usize] = coins,
                _ => unreachable!("an insurer is a guild or the households"),
            }
            job.depart(a, node, route);
            insurer
        });
        let ctx = rig.sim.context_mut();
        if late {
            assert_eq!(
                paid(ctx.world.journal.records(), TransferKind::Claim, group),
                0
            );
            match insurer {
                Account::Group(guild) => {
                    ctx.world.get_mut::<GroupTable>().cash[guild as usize] = RICH;
                }
                Account::Households(home) => {
                    ctx.world.get_mut::<crate::economy::HouseholdCash>().cash[home as usize] = RICH;
                }
                _ => unreachable!("an insurer is a guild or the households"),
            }
            ctx.world.get_mut::<crate::SimClock>().turn += 1;
            close_week(ctx, fee_rate);
        }
        let records = ctx.world.journal.records();
        let spent = |payer, kind| -> i64 {
            let own = records
                .iter()
                .filter(|r| r.payer == payer && r.kind == kind);
            own.map(|r| r.amount).sum()
        };
        let net = paid(records, TransferKind::Claim, group) - spent(group, TransferKind::FxFee);
        let debit = spent(insurer, TransferKind::Claim) + spent(insurer, TransferKind::FxFee);
        (net, debit)
    }

    #[test]
    fn a_claim_abroad_costs_and_brings_the_same_a_week_later() {
        assert_eq!(claim_abroad(true), claim_abroad(false));
    }

    /// The row is a member of a guild abroad that asks 700 permille; the exchange has `reserve` of
    /// its coins, each worth two at home. Returns that guild's row.
    fn member_of_a_guild_abroad(rig: &mut Rig, trip: &Trip, reserve: i64) -> usize {
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = nodes.continent[trip.node as usize];
        let groups = ctx.world.get_mut::<GroupTable>();
        let coin = |guild: usize| nodes.continent[groups.node[guild] as usize];
        let guild = (0..groups.count())
            .find(|&group| groups.is_merchant_guild(group) && coin(group) != home)
            .expect("a second currency area");
        let foreign = coin(guild) as usize;
        groups.cash[guild] = 10_000_000;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates[home as usize] = Fx::from_permille(500);
        rates[foreign] = Fx::ONE;
        rig.system.caches.prepare_coins(ctx);
        let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserves[home as usize] = 100_000_000;
        reserves[foreign] = reserve;
        ctx.world.get_mut::<TradeBooks>().premium_step[guild] = 3;
        ctx.world.get_mut::<AgentTable>().association[rig.group] = guild as i32;
        rig.system.caches.refresh_insurers(ctx);
        guild
    }

    #[test]
    fn a_guild_abroad_takes_the_premium_and_pays_the_claim_through_the_turn_budget() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let abroad = member_of_a_guild_abroad(&mut rig, &trip, 100_000_000);
        let guild = Account::Group(abroad as i32);
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let premium = with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
            job.add_cargo(a, good, own_lot(60, row, node));
            let factor = job.g.vehicle_premium[usize::from(job.g.vehicle[a])];
            let premium =
                Fx::mul_int_raw(Fx::mul_int_raw(60_000, job.r.insurance_premium_raw), factor);
            let own = (guild, premium * 700 / 1_000);
            assert_eq!(job.insurer(a, (node, route), premium), own);
            job.depart(a, node, route);
            own.1
        });
        let journal = &rig.sim.world().journal;
        let spent = |payer, kind| -> i64 {
            let own = journal.records().iter();
            let own =
                own.filter(|r| r.payer == payer && [kind, TransferKind::FxFee].contains(&r.kind));
            own.map(|r| r.amount).sum()
        };
        let cost = spent(row, TransferKind::Premium);
        assert!(
            (premium - 1..=premium).contains(&cost),
            "{cost} of {premium}"
        );
        assert!(paid(journal.records(), TransferKind::Premium, guild) > 0);
        // 80% of a loss of 18 units at 1,000, in the guild's coin.
        let unpaid = journal
            .accruals()
            .iter()
            .filter(|entry| entry.payer == guild);
        let unpaid: i64 = unpaid.map(|entry| entry.amount).sum();
        assert_eq!(spent(guild, TransferKind::Claim) + unpaid, 7_200);
        assert!(paid(journal.records(), TransferKind::Claim, row) > 13_000);
    }

    #[test]
    fn the_guild_of_either_end_insures_the_trip() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let routes = ctx.services.get::<RouteTable>();
        let guilds = GuildIndex::of(ctx.world.get());
        let guild_at = |node: i32| guilds.merchants(guild_region(nodes, node)).unwrap();
        let route = (0..routes.from.len()).find(|&route| {
            let ends = [routes.from[route], routes.to[route]];
            let [from, to] = ends.map(|node| nodes.continent[node as usize]);
            from == to && guild_at(ends[0]) != guild_at(ends[1])
        });
        let route = route.expect("a road between two regions of a nation");
        let node = routes.from[route];
        let ends = [node, routes.to[route]].map(guild_at);
        ctx.world.get_mut::<AgentTable>().association[rig.group] = -1;
        for cheap in ends {
            let ctx = rig.sim.context_mut();
            for guild in ends {
                ctx.world.get_mut::<GroupTable>().cash[guild as usize] = 10_000_000;
                let step = 1 + 2 * i8::from(guild == cheap);
                ctx.world.get_mut::<TradeBooks>().premium_step[guild as usize] = step;
            }
            rig.system.caches.refresh_insurers(ctx);
            let insurer = with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
                job.insurer(a, (node, route as i32), 1_000)
            });
            assert_eq!(insurer, (Account::Group(cheap), 700));
        }
    }

    #[test]
    fn a_guild_abroad_that_no_coin_reaches_does_not_insure() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let abroad = member_of_a_guild_abroad(&mut rig, &trip, 0);
        let insurer = with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
            job.insurer(a, (trip.node, trip.route), 1_800)
        });
        assert!(matches!(insurer, (Account::Group(near), 1_800) if near != abroad as i32));
    }

    #[test]
    fn an_unaffordable_premium_leaves_the_group_and_reserves_untouched() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let group = Account::Group(trip.group);
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let ctx = rig.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = nodes.continent[node as usize] as usize;
        let abroad = (0..nodes.count())
            .find(|&n| nodes.continent[n] as usize != home)
            .expect("a second currency area");
        let foreign = nodes.continent[abroad] as usize;
        ctx.world.get_mut::<GroupTable>().node[trip.group as usize] = abroad as i32;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates[home] = Fx::ONE;
        rates[foreign] = Fx::ONE;
        rig.system.caches.prepare_coins(ctx);
        let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserves[home] = 50_000;
        reserves[foreign] = 50_000;
        let opening = reserves.clone();
        let fee_rules = |r: &mut JobRules, a| {
            raid_rules(r, a);
            r.exchange_fee_raw = Fx::from_permille(200).raw();
        };
        let (insured, group_cash) = with_raid_job(&mut rig, &trip, fee_rules, |job, a| {
            job.add_cargo(a, good, own_lot(60, group, node));
            job.s.cash[a] = 0;
            job.s.group_cash[trip.group as usize] = 500;
            let before = job.x.trip_stats[2];
            job.depart(a, node, route);
            (
                job.x.trip_stats[2] - before,
                job.s.group_cash[trip.group as usize],
            )
        });
        // The premium (1,800 at vehicle factor 1) exceeds the 500 the group can earmark.
        assert_eq!(insured, 0);
        assert_eq!(group_cash, 500);
        let world = rig.sim.world();
        assert_eq!(world.get::<BankState>().international_reserve, opening);
        let records = world.journal.records();
        assert_eq!(paid(records, TransferKind::InternalFunding, row), 0);
        assert_eq!(paid(records, TransferKind::InternalFunding, group), 0);
        assert_eq!(paid(records, TransferKind::Claim, group), 0);
        assert!(records
            .iter()
            .all(|record| record.kind != TransferKind::FxFee));
    }

    #[test]
    fn repeat_raids_record_each_loss_on_its_own_leg() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let contract = sign(&mut rig, &trip, 20);
        let customer = Account::Group(trip.customer);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let rules = with_raid_job(&mut rig, &trip, raid_rules, |job, a| {
            let original =
                CargoLot::loaded(5, None, node).with_carriage_title(customer, contract, false);
            let replacement =
                CargoLot::loaded(15, None, node).with_carriage_title(customer, contract, true);
            job.add_cargo(a, good, original);
            job.add_cargo(a, good, replacement);
            job.depart(a, node, route);
            job.depart(a, node, route);
            job.r.clone()
        });
        // Raid 1 takes 6 of 20 FIFO: all 5 original units, then 1 of the replacement leg.
        // Raid 2 takes 4 of the remaining 14 replacement units. Each raid records each loss.
        let first = Fx::mul_int_raw(20, rules.cargo_loss_raw) as i32;
        let second = Fx::mul_int_raw(i64::from(20 - first), rules.cargo_loss_raw) as i32;
        assert_eq!((first, second), (6, 4));
        let contracts = rig.sim.context().world.get::<ContractTable>();
        let raid = |units| Loss {
            cause: LossCause::Raid,
            units,
        };
        assert_eq!(
            contracts.intermediation.carriage[&contract].losses,
            [raid(5)]
        );
        assert_eq!(
            contracts.detailed_carriage[&contract].replacement_losses,
            [raid(1), raid(4)]
        );
        let holder = merchant_holder(rig.group as i32);
        let world = &rig.sim.context().world;
        assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 10);
    }

    /// Guards bought on a trip and what they cost, from the job's trip counters.
    fn guards(rig: &mut Rig, own: i32) -> (i64, i64) {
        let trip = prepare(rig);
        let contract = sign(rig, &trip, 40);
        let customer = Account::Group(trip.customer);
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let guarded = |r: &mut JobRules, a| {
            raid_rules(r, a);
            r.encounters_off = true;
            r.insurance_refund_raw = 0;
            r.guard_cost_share_raw = Fx::from_permille(10).raw();
            r.guard_reduction_raw = Fx::ONE_RAW;
        };
        with_raid_job(rig, &trip, guarded, |job, a| {
            if own > 0 {
                job.add_cargo(a, good, own_lot(own, row, node));
            }
            let lot =
                CargoLot::loaded(40, None, node).with_carriage_title(customer, contract, false);
            job.add_cargo(a, good, lot);
            let before = (job.x.trip_stats[1], job.x.trip_stats[12]);
            job.depart(a, node, route);
            (
                job.x.trip_stats[1] - before.0,
                job.x.trip_stats[12] - before.1,
            )
        })
    }

    #[test]
    fn guards_weigh_own_cargo_and_pay_on_the_whole_load() {
        // Customer cargo alone: nothing of the row's is at risk, so no guards.
        assert_eq!(guards(&mut Rig::new(), 0), (0, 0));
        // With own stock the guard is bought and priced on the full load of 100,000.
        let guard = Fx::mul_int_raw(100_000, Fx::from_permille(10).raw());
        assert_eq!(guards(&mut Rig::new(), 60), (1, guard));
    }

    #[test]
    fn price_fall_cover_is_priced_on_own_cargo() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let contract = sign(&mut rig, &trip, 40);
        let customer = Account::Group(trip.customer);
        let row = Account::Merchant(rig.group as i32);
        let (route, good, node) = (trip.route, trip.good, trip.node);
        let fee_raw = Fx::from_permille(10).raw();
        let (bank, floor) = with_raid_job(
            &mut rig,
            &trip,
            |r, a| {
                raid_rules(r, a);
                r.encounters_off = true;
                r.insurance_refund_raw = 0;
                r.hedge_fee_raw = fee_raw;
                r.hedge_floor_raw = Fx::from_permille(900).raw();
                r.hedge_fall_raw = 0;
                (r.hedge_swing_factor, r.hedge_chance_max_permille) = (1_000, 1_000);
            },
            |job, a| {
                job.add_cargo(a, good, own_lot(60, row, node));
                let lot =
                    CargoLot::loaded(40, None, node).with_carriage_title(customer, contract, false);
                job.add_cargo(a, good, lot);
                job.s.load_cost[a] = 0;
                job.s.hedge[a] = 0;
                let nation = job.p.node_float[job.g.home[a] as usize];
                job.x.hedge_room[nation as usize] = [0, 1_000_000];
                job.depart(a, node, route);
                let [_, trade] = job.p.banks.of_nation(nation);
                assert_eq!(job.s.hedge_bank[a], trade, "the postal bank has no room");
                (trade, job.s.hedge[a])
            },
        );
        let records = rig.sim.context().world.journal.records().to_vec();
        assert_eq!(
            paid(&records, TransferKind::Premium, Account::Group(bank)),
            Fx::mul_int_raw(60_000, fee_raw)
        );
        assert_eq!(floor, Fx::mul_int_raw(60_000, Fx::from_permille(900).raw()));
    }

    #[test]
    fn contract_cargo_does_not_spoil_in_transit() {
        let mut rig = Rig::new();
        let trip = prepare(&mut rig);
        let contract = sign(&mut rig, &trip, 40);
        let customer = Account::Group(trip.customer);
        let a = rig.group;
        let holder = merchant_holder(a as i32);
        let ctx = rig.sim.context_mut();
        let lot =
            CargoLot::loaded(40, None, trip.node).with_carriage_title(customer, contract, false);
        ctx.world
            .get_mut::<CargoTable>()
            .add_lot(holder, trip.good, lot);
        let turn = ctx.turn();
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.destination[a] = trip.destination;
        agents.arrival_turn[a] = turn;
        let titles = ctx.world.get::<CargoTable>().titles();
        for _ in 0..2 {
            rig.system.run_detailed(rig.sim.context_mut());
        }
        let world = &rig.sim.context().world;
        assert_eq!(world.get::<CargoTable>().quantity_of(holder, trip.good), 40);
        assert_eq!(world.get::<CargoTable>().titles(), titles);
        let contracts = world.get::<ContractTable>();
        assert!(contracts.intermediation.carriage[&contract]
            .losses
            .is_empty());
    }
}
