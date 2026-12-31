//! The facility input store (economy-flow spec 6.7-6.9): used before the market, filled at world
//! start, capped, and kept by the facility.
use crate::common;

use common::{assert_saved_and_loaded, build_sample, clear_market_cell, set_market_offer};
use fes_core::{Fx, IndustryTier};
use fes_sim::agents::facilities::founding::change_use;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
use fes_sim::agents::input_store::consign_unused_store;
use fes_sim::agents::intermediation::tax::{TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey};
use fes_sim::agents::intermediation::tax_books::{accrue_week, enter_company_tax, exit_inventory};
use fes_sim::agents::production::job::capacity_output;
use fes_sim::agents::production::lines::{build_lines, Lines};
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::{
    ContractTable, DevelopmentState, FacilityTable, GroupTable, InputStore, NpcLoanTable,
    ProductionSystem,
};
use fes_sim::economy::markets::InventoryBasis;
use fes_sim::economy::{clear_market_order, MarketFlows, MarketOrder, MarketStore};
use fes_sim::seasons::crops::StandingCrops;
use fes_sim::stats::Account;
use fes_sim::world::{node_currency, NodeBanks, NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::{SimContext, Simulation, System};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[test]
fn legacy_input_store_releases_only_the_cost_of_units_taken() {
    use fes_core::io::{DotNetReader, DotNetWriter};
    use fes_sim::world::Component;

    let mut old = DotNetWriter::new(Vec::new());
    old.write_i32(1).unwrap();
    old.write_i32(1).unwrap();
    old.write_i32(7).unwrap();
    old.write_i64(2).unwrap();
    old.write_i64(6).unwrap();
    let mut store = InputStore::default();
    store
        .read(&mut DotNetReader::new(&old.into_inner()), 1)
        .unwrap();

    let cost = InventoryBasis {
        book: 53,
        group: Some((3, 33)),
        tax: None,
    };
    assert_eq!(store.add_with_basis(0, 7, 5, Some(cost)), 1);
    let used = store.take_with_basis(0, 7, 3);
    assert_eq!((used[0].units, used[0].basis), (2, None));
    assert_eq!(
        (used[1].units, used[1].basis),
        (
            1,
            Some(InventoryBasis {
                book: 10,
                group: Some((3, 6)),
                tax: None
            })
        )
    );

    let mut bytes = DotNetWriter::new(Vec::new());
    store.write(&mut bytes);
    let mut loaded = InputStore::default();
    loaded
        .read(&mut DotNetReader::new(&bytes.into_inner()), store.version())
        .unwrap();
    assert_eq!(store, loaded);
    let remaining = loaded.take_with_basis(0, 7, 8);
    assert_eq!(
        (remaining[0].units, remaining[0].basis),
        (
            3,
            Some(InventoryBasis {
                book: 32,
                group: Some((3, 20)),
                tax: None
            })
        )
    );
    assert_eq!(loaded.held(0, 7), 0);
}

/// One required input of a facility: its good, market cell and units a week at level 1.
struct Input {
    good: i32,
    cell: usize,
    quantity: i64,
}

fn sim_lines(sim: &Simulation) -> Lines {
    let s = &sim.context().services;
    let w = sim.world();
    build_lines(
        &s.database,
        s.get::<NodeTable>(),
        w.get::<MarketStore>(),
        s.get::<MarketFlows>(),
        s.get::<NodeSpecialties>(),
        s.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    )
}

fn required_inputs(sim: &Simulation, f: usize) -> Vec<Input> {
    let lines = sim_lines(sim);
    (lines.start[f]..lines.start[f + 1])
        .filter(|&k| lines.is_input[k] == 1 && lines.cell[k] >= 0)
        .map(|k| Input {
            good: lines.good[k],
            cell: lines.cell[k] as usize,
            quantity: i64::from(lines.quantity[k]),
        })
        .collect()
}

/// The first non-state facility with exactly one required input, a market for it and no aids.
fn one_input_facility(sim: &Simulation) -> (usize, Input) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let mut inputs = required_inputs(sim, f);
        if inputs.len() == 1 {
            return (f, inputs.remove(0));
        }
    }
    panic!("no facility with exactly one required input");
}

fn held(sim: &Simulation, f: usize, good: i32) -> i64 {
    sim.world().get::<InputStore>().held(f, good)
}

fn set_held(sim: &mut Simulation, f: usize, good: i32, qty: i64) {
    let store = sim.context_mut().world.get_mut::<InputStore>();
    let have = store.held(f, good);
    store.take(f, good, have);
    store.set_cap(f, good, qty.max(store.cap(f, good)));
    store.add(f, good, qty);
}

fn set_stock(sim: &mut Simulation, cell: usize, stock: i32) {
    set_market_offer(sim, cell, stock);
}

struct SaleCase {
    f: usize,
    good: i32,
    qty: i64,
    group: i32,
    buyer: Account,
    seller: Account,
}

fn set_up_sale_case(ctx: &mut SimContext, f: usize, good: i32, legacy_qty: i64) -> SaleCase {
    let node = ctx.world.get::<FacilityTable>().node[f];
    let groups = ctx.world.get_mut::<GroupTable>();
    let group = groups.add(KIND_TRADING_COMPANY, node, -1, 0, false);
    let buyer = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 1_000_000, false));
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.owner[f] = OWNER_NPC;
    facilities.group[f] = group;
    let qty = ctx.world.get::<InputStore>().held(f, good);
    let store = ctx.world.get_mut::<InputStore>();
    assert_eq!(store.take(f, good, qty), qty);
    assert_eq!(store.add(f, good, legacy_qty), 0);
    SaleCase {
        f,
        good,
        qty,
        group,
        buyer,
        seller: Account::Facility(f as i32),
    }
}

fn store_priced_inputs(ctx: &mut SimContext, case: &SaleCase, legacy_qty: i64) {
    let (f, group) = (case.f, case.group);
    if legacy_qty > 0 {
        let legacy = ctx.world.get::<InputStore>().lots(f, case.good)[0];
        assert_eq!(legacy.basis, Some(InventoryBasis::tax_only(group, 0)));
    }
    let priced_qty = case.qty - legacy_qty;
    let basis = InventoryBasis {
        book: 60 * priced_qty,
        group: Some((group, 40 * priced_qty)),
        tax: None,
    };
    let store = ctx.world.get_mut::<InputStore>();
    assert_eq!(
        store.add_with_basis(f, case.good, priced_qty, Some(basis)),
        0
    );
}

fn open_company_tax_period(ctx: &mut SimContext, f: usize, group: i32) {
    let node = ctx.world.get::<FacilityTable>().node[f];
    let currency = node_currency(ctx.services.get::<NodeTable>(), node);
    let turn = ctx.turn();
    assert!(ctx
        .world
        .get_mut::<ContractTable>()
        .company_tax
        .open_period(
            TaxPeriodKey {
                taxpayer: Account::Group(group),
                start_turn: turn,
            },
            TaxJurisdictionPeriod {
                nation: 0,
                currency,
                rate_permille: 200,
                end_turn: None,
            },
        ));
}

/// Pulls the facility's output off the market and sells it to the external buyer.
fn sell_facility_output(ctx: &mut SimContext, case: &SaleCase, legacy_qty: i64) -> i64 {
    let (buyer, seller) = (case.buyer, case.seller);
    let markets = ctx.world.get_mut::<MarketStore>();
    let mut output_units = BTreeMap::new();
    for (cell, lot) in markets.titled_lots().filter(|(_, lot)| lot.owner == seller) {
        *output_units.entry(cell).or_insert(0) += lot.units;
    }
    assert!(!output_units.is_empty());
    for (&cell, &units) in &output_units {
        for lot in markets.quote_owned(cell, seller, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        assert_eq!(markets.owned_units(cell), units);
    }
    let mut revenue = 0;
    for (cell, units) in output_units {
        let sale = clear_market_order(
            ctx,
            MarketOrder {
                buyer,
                cell,
                units,
                limit: i32::MAX,
            },
        )
        .expect("the external buyer clears the facility output");
        assert_eq!(sale.unfilled, 0);
        assert!(sale.fills.iter().all(|lot| lot.owner == seller));
        if legacy_qty > 0 {
            assert!(sale.fills.iter().all(|lot| {
                lot.basis
                    .is_some_and(|basis| basis.book_cost().is_none() && basis.group.is_none())
            }));
        }
        revenue += sale.gross;
    }
    revenue
}

fn assert_booked_tax(
    ctx: &mut SimContext,
    case: &SaleCase,
    (held_at_entry, legacy_qty): (bool, i64),
    (revenue, consumed): (i64, i64),
) {
    let (seller, group, qty) = (case.seller, case.group, case.qty);
    accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
    let entries = ctx.world.get::<ContractTable>().company_tax.accruals();
    let booked = |kind| {
        entries
            .iter()
            .filter(|entry| entry.actor == seller && entry.kind == kind)
            .map(|entry| entry.amount.raw())
            .sum::<i128>()
    };
    assert_eq!(
        booked(TaxEntryKind::GoodsRevenue),
        i128::from(revenue) * i128::from(Fx::ONE_RAW)
    );
    let input_cost = if held_at_entry {
        0
    } else {
        40 * (consumed - legacy_qty)
    };
    assert_eq!(
        booked(TaxEntryKind::CostOfGoodsSold),
        i128::from(input_cost) * i128::from(Fx::ONE_RAW)
    );

    let nodes = ctx.services.get::<NodeTable>();
    let exit = exit_inventory(&mut ctx.world, nodes, group);
    let remaining_cost = if held_at_entry {
        0
    } else {
        40 * (qty - consumed)
    };
    assert_eq!(
        exit.iter().map(|(_, amount)| amount.raw()).sum::<i128>(),
        i128::from(remaining_cost) * i128::from(Fx::ONE_RAW)
    );
    assert!(exit_inventory(&mut ctx.world, nodes, group).is_empty());
}

fn check_output_sale(held_at_entry: bool, legacy_qty: i64) {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    assert!(held(&sim, f, input.good) > 0);
    let ctx = sim.context_mut();
    let case = set_up_sale_case(ctx, f, input.good, legacy_qty);
    if !held_at_entry {
        enter_company_tax(&mut ctx.world, case.group);
    }
    store_priced_inputs(ctx, &case, legacy_qty);
    if held_at_entry {
        enter_company_tax(&mut ctx.world, case.group);
    }
    open_company_tax_period(ctx, f, case.group);

    ProductionSystem.execute(ctx).unwrap();
    let consumed = case.qty - ctx.world.get::<InputStore>().held(f, case.good);
    assert!(consumed > legacy_qty);
    let revenue = sell_facility_output(ctx, &case, legacy_qty);
    assert_booked_tax(ctx, &case, (held_at_entry, legacy_qty), (revenue, consumed));
}

#[test]
fn output_sale_deducts_only_the_tax_cost_of_stored_inputs() {
    for (held_at_entry, legacy_qty) in [(true, 0), (false, 0), (false, 1)] {
        check_output_sale(held_at_entry, legacy_qty);
    }
}

#[test]
fn store_is_used_before_the_market() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    // The market could serve the facility in full; the store still goes first.
    set_stock(&mut sim, input.cell, 1_000_000);
    let before = held(&sim, f, input.good);
    assert!(before > 0);
    sim.step().unwrap();
    assert!(held(&sim, f, input.good) < before);

    // With no store, the same facility buys from the market.
    let mut sim = build_sample(&["request.start_store_weeks,0"]);
    let (f, input) = one_input_facility(&sim);
    set_stock(&mut sim, input.cell, 1_000_000);
    sim.step().unwrap();
    assert_eq!(held(&sim, f, input.good), 0);
}

#[test]
fn all_or_nothing_counts_store_and_market_together() {
    // How many units the facility needs in the first week: what a full store loses.
    let mut a = build_sample(&[]);
    let (f, input) = one_input_facility(&a);
    set_stock(&mut a, input.cell, 0);
    let before = held(&a, f, input.good);
    a.step().unwrap();
    let need = before - held(&a, f, input.good);
    assert!(need > 1, "need {need}");

    // One unit short in the store, plenty on the market: it produces, the store is emptied.
    let mut b = build_sample(&[]);
    set_held(&mut b, f, input.good, need - 1);
    set_stock(&mut b, input.cell, 1_000_000);
    b.step().unwrap();
    assert_eq!(held(&b, f, input.good), 0);

    // One unit short in the store, nothing on the market: it waits and keeps what it holds.
    let mut c = build_sample(&[]);
    set_held(&mut c, f, input.good, need - 1);
    set_stock(&mut c, input.cell, 0);
    c.step().unwrap();
    assert_eq!(held(&c, f, input.good), need - 1);
}

#[test]
fn world_starts_with_four_weeks_of_what_keeps() {
    let sim = build_sample(&[]);
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let mut with_store = 0;
    for f in 0..facilities.count() {
        let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe];
        let own_output = |base: i32| recipe.outputs.iter().any(|o| o.good.base_index() == base);
        for line in recipe.inputs.iter().chain(recipe.aids.iter()) {
            if own_output(line.good.base_index()) {
                continue;
            }
            let spoil = db.goods[line.good.0 as usize].traits.spoil_permille;
            let weeks = if spoil > db.config.seasons_keep_spoil_permille {
                1
            } else {
                4
            };
            assert_eq!(
                held(&sim, f, line.good.0),
                weeks * i64::from(line.quantity),
                "facility {f}"
            );
            with_store += 1;
        }
    }
    assert!(with_store > 0);

    let sim = build_sample(&["request.start_store_weeks,2"]);
    let (f, input) = one_input_facility(&sim);
    assert_eq!(held(&sim, f, input.good), 2 * input.quantity);
}

#[test]
fn store_is_capped() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let store = sim.context_mut().world.get_mut::<InputStore>();
    assert_eq!(store.cap(f, input.good), 8 * input.quantity);
    // Four weeks held, room for four more.
    assert_eq!(
        store.add(f, input.good, 10 * input.quantity),
        6 * input.quantity
    );
    assert_eq!(store.held(f, input.good), 8 * input.quantity);
    assert_eq!(store.add(f, input.good, 5), 5);
    assert_eq!(
        store.take(f, input.good, 3 * input.quantity),
        3 * input.quantity
    );
    assert_eq!(
        store.take(f, input.good, 100 * input.quantity),
        5 * input.quantity
    );
    assert_eq!(store.held(f, input.good), 0);
}

#[test]
fn store_follows_a_seized_facility() {
    let mut sim = build_sample(&[
        "bank.npc_max_reserve_share_permille,0",
        "credit.working_weeks,0",
    ]);
    let bakery = (0..sim.world().get::<FacilityTable>().count())
        .find(|&f| {
            let db = &sim.context().services.database;
            let def = &db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize];
            def.tier == IndustryTier::Tertiary && !required_inputs(&sim, f).is_empty()
        })
        .expect("a facility that uses inputs");
    let goods: Vec<i32> = required_inputs(&sim, bakery)
        .iter()
        .map(|i| i.good)
        .collect();
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    // Give the bank a real claim so this exercises seizure. An unfunded replacement
    // operator cannot acquire the facility solely because its old operator failed.
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = ctx.world.get::<FacilityTable>().node[bakery];
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
    assert!(nation >= 0);
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    loans.add(bakery as i32, nation, 1000, 10);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.cash[bakery] = -1_000_000_000;
    facilities.negative_cash_weeks[bakery] = weeks;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&seen);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            into.lock().unwrap().push(e.facility);
            Ok(())
        });
    sim.step().unwrap();
    assert!(seen.lock().unwrap().contains(&(bakery as i32)));
    let owner = sim.world().get::<FacilityTable>().owner[bakery];
    assert_eq!(owner, OWNER_BANK);
    // The new operator finds the store it was left (nothing is run for a broke facility).
    for good in goods {
        assert!(held(&sim, bakery, good) > 0, "good {good}");
    }
}

#[test]
fn repurposing_lists_unused_store_without_paying_the_facility() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let db = Arc::clone(&sim.context().services.database);
    // A primary type uses no inputs, so the whole store is surplus.
    let target = db
        .facilities
        .iter()
        .find(|d| {
            d.tier == IndustryTier::Primary
                && db.recipes[d.method(db.era()).recipe].inputs.is_empty()
        })
        .expect("a primary type")
        .index;
    let qty = held(&sim, f, input.good);
    let owner = fes_sim::stats::Account::Facility(f as i32);
    let listed = sim.world().get::<MarketStore>().owned_by(input.cell, owner);
    let cash = sim.world().get::<FacilityTable>().cash[f];
    let ctx = sim.context_mut();
    change_use(&mut ctx.world, &ctx.services, f, target, 1);
    consign_unused_store(&mut ctx.world, &db, ctx.services.get::<NodeTable>(), f);
    assert_eq!(ctx.world.get::<InputStore>().held(f, input.good), 0);
    assert!(qty > 0);
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f], cash);
    assert_eq!(
        i64::from(ctx.world.get::<MarketStore>().owned_by(input.cell, owner) - listed),
        qty
    );
}

#[test]
fn save_load_keeps_the_store() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        sim.step().unwrap();
    }
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_eq!(
        loaded.world().get::<InputStore>(),
        sim.world().get::<InputStore>()
    );
}

#[test]
fn repurposing_keeps_units_that_do_not_fit_at_market() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let db = Arc::clone(&sim.context().services.database);
    let target = db
        .facilities
        .iter()
        .find(|d| {
            d.tier == IndustryTier::Primary
                && db.recipes[d.method(db.era()).recipe].inputs.is_empty()
        })
        .expect("a primary type")
        .index;
    let ctx = sim.context_mut();
    let held = ctx.world.get::<InputStore>().held(f, input.good);
    assert!(held >= 2);
    let market = ctx.world.get_mut::<MarketStore>();
    let room = market.consign_room(input.cell);
    assert!(market.consign_owned(
        input.cell,
        fes_sim::stats::Account::Facility(f as i32),
        room - 1
    ));
    change_use(&mut ctx.world, &ctx.services, f, target, 1);
    consign_unused_store(&mut ctx.world, &db, ctx.services.get::<NodeTable>(), f);
    let left = ctx.world.get::<InputStore>().held(f, input.good);
    assert_eq!(left, held - 1);
}

/// The first grain farm, its seed good, the most seed a week can take and the cells it buys seed from.
fn grain_farm(sim: &Simulation) -> (usize, i32, i64, Vec<usize>) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let recipe_of = |f: usize| {
        &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe]
    };
    let f = (0..facilities.count())
        .find(|&f| recipe_of(f).key.starts_with("grain_farm_e"))
        .expect("a grain farm");
    let lines = sim_lines(sim);
    let k = (lines.start[f]..lines.start[f + 1])
        .find(|&k| {
            lines.is_input[k] == 1 && db.good(fes_core::GoodId(lines.good[k])).base_key == "grain"
        })
        .expect("a seed line");
    let capacity = capacity_output(
        facilities.efficiency[f],
        facilities.level[f],
        db.config.facility_expansion_bonus.raw(),
    );
    // At the top of a detailed node's variance.
    let top =
        capacity * Fx::from_permille(1000 + i64::from(db.config.production_variance_permille));
    let need = Fx::mul_int_raw(i64::from(lines.quantity[k]), top.raw()) + 1;
    let reach = lines.inputs(k).map(|(_, cell, _)| cell).collect();
    (f, lines.good[k], need, reach)
}

/// With seasons a farm fills its seed store in the weeks it brings a harvest in, before it sows.
#[test]
fn a_farm_refills_its_seed_from_its_own_harvest() {
    let mut sim = build_sample(&[]);
    let (f, seed, need, reach) = grain_farm(&sim);
    let due = |sim: &Simulation| -> i64 {
        let lines = sim.world().get::<StandingCrops>().lines(f);
        lines.iter().map(|line| line.target - line.taken).sum()
    };
    let mut filled = 0;
    for _ in 0..70 {
        let world = &mut sim.context_mut().world;
        // No grain on the market and no sale needed to pay the farm's way.
        for &cell in &reach {
            clear_market_cell(world.get_mut::<MarketStore>(), cell);
        }
        world.get_mut::<FacilityTable>().cash[f] = 1_000_000;
        let before = (world.get::<InputStore>().held(f, seed), due(&sim));
        let begun = |sim: &Simulation| sim.world().get::<StandingCrops>().harvest_begun(f);
        let harvest = begun(&sim);
        sim.step().unwrap();
        let store = sim.world().get::<InputStore>();
        let (held, cap) = (store.held(f, seed), store.cap(f, seed));
        if due(&sim) == 0 && before.1 > 0 {
            assert!(held + need >= cap, "the season's end finds {held} of {cap}");
            filled += 1;
        } else if due(&sim) == before.1 && begun(&sim) == harvest {
            assert!(held <= before.0, "nothing else fills it");
        }
    }
    assert!(filled > 0, "no season in the run");
}

#[test]
fn a_new_world_starts_with_full_seed_slots() {
    let sim = build_sample(&[]);
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let store = sim.world().get::<InputStore>();
    let mut seeded = 0;
    for f in 0..facilities.count() {
        let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe];
        let Some(first) = recipe.outputs.first() else {
            continue;
        };
        for line in &recipe.inputs {
            if line.good.base_index() == first.good.base_index() {
                assert_eq!(
                    store.held(f, line.good.0),
                    store.cap(f, line.good.0),
                    "facility {f}"
                );
                assert!(store.cap(f, line.good.0) > 0);
                seeded += 1;
            }
        }
    }
    assert!(seeded > 0);
}
