//! Plan 4m Task 3: the crown's pre-emption at the mines and the mint's bids on the market of its
//! capital (spec U2a, P1 to P3a, Y2, Y4). One system runs alone in most tests, so every figure is
//! its own work. The 30-year checks are in `money_long`, the yearly ones in `coinage_policy`.
use crate::common;
use crate::common::fiscal;

use common::build_sample;
use common::coinage::{assert_metal_identity, nations_of};
use common::metals::{
    idle_week, mines, move_coins, remove_mines, rights, set_facility_cash, set_metal_price,
    set_turn, stage_output, stage_possible,
};
use fes_core::QualityGrade::{High, Low, Mid};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_sim::agents::cargo::warehouse_holder;
use fes_sim::agents::defense::DefenseSystem;
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::development::SubsidyPolicy;
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::production::ProductionSystem;
use fes_sim::agents::{
    BankState, CargoTable, DemandForecast, DevelopmentState, InputStore, NobleState, PurseState,
};
use fes_sim::economy::coinage::{Coinage, CoinageRules, MetalSource, ARGEN, SOLITH};
use fes_sim::economy::coinage_split::bullion_target;
use fes_sim::economy::coinage_system::CoinageSystem;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::markets::consign_sovereign;
use fes_sim::economy::metal_purchases::{
    crown_shares, offer_bullion_lots, preempt_budget, purchases_suspended,
};
use fes_sim::economy::mining_rights::{allowed_this_week, MiningRights};
use fes_sim::economy::sovereign_sales::settle_sovereign_sales;
use fes_sim::economy::{CurrencyState, MarketStore, MintBidSystem};
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, GoodsRecord, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;
use std::collections::{BTreeMap, BTreeSet};

/// A path target that makes the bullion target a round 4,500,000 coins.
const PATH: i64 = 100_000_000;

/// A solith mine of the first nation, rich in cash; no other coin-metal mine digs in week 0.
pub(crate) struct Crown {
    pub sim: Simulation,
    mine: usize,
    pub nation: usize,
}

pub(crate) fn crown(lines: &[&str]) -> Crown {
    let mut sim = build_sample(lines);
    let mine = mines(&sim, SOLITH)[0];
    for other in [mines(&sim, SOLITH), mines(&sim, ARGEN)].concat() {
        if other != mine {
            idle_week(&mut sim, other, 0);
        }
    }
    let r = rights(&mut sim);
    let nation = r.nation[r.row(mine).expect("a right")] as usize;
    set_facility_cash(&mut sim, mine, 2_000_000);
    let mut crown = Crown { sim, mine, nation };
    crown.set_gap(0);
    crown
}

/// A crown that lacks `gap` coins of bullion and may spend `coins`, and a staged week.
fn staged(gap: i64, coins: i64, week: &[(QualityGrade, i64)]) -> Crown {
    let mut crown = crown(&[]);
    crown.set_gap(gap);
    crown.set_spendable(coins);
    crown.stage(week);
    crown
}

impl Crown {
    fn item(&self, key: &str, grade: QualityGrade) -> i32 {
        let db = &self.sim.context().services.database;
        db.try_get_good(key, grade).expect("a good").0
    }

    pub fn solith(&self, grade: QualityGrade) -> i32 {
        self.item("solith", grade)
    }

    fn set_bullion(&mut self, solith: i64, argen: i64) {
        let par = CoinageRules::of(&self.sim.context().services.database.config).par;
        let n = self.nation;
        let c = self.sim.context_mut().world.get_mut::<Coinage>();
        for (metal, units) in [(SOLITH, solith), (ARGEN, argen)] {
            c.start[metal][n] = units;
            c.bullion[metal][n] = units;
            c.cost[metal][n] = units * par[metal];
        }
    }

    /// Bullion worth exactly `gap` coins less than the target.
    pub fn set_gap(&mut self, gap: i64) {
        let rules = CoinageRules::of(&self.sim.context().services.database.config);
        let nodes = self.sim.context().services.get::<NodeTable>();
        let node = self.sim.world().get::<FacilityTable>().node[self.mine] as usize;
        let continent = nodes.continent[node] as usize;
        let nations = nations_of(&self.sim, continent).len() as i64;
        self.sim
            .context_mut()
            .world
            .get_mut::<Coinage>()
            .path_target[continent] = PATH;
        let years = rules.bullion_years_permille;
        let value = bullion_target(PATH, rules.k_permille, nations, years) - gap;
        let argen = (0..5).find(|a| (value - a * 8_000) % 10_000 == 0);
        let argen = argen.expect("a gap of whole two thousands");
        self.set_bullion((value - argen * 8_000) / 10_000, argen);
    }

    pub fn wallet(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation]
    }

    pub fn excess(&self) -> i64 {
        let ctx = self.sim.context();
        let (nodes, banks) = (ctx.services.get(), ctx.services.get::<NodeBanks>());
        let config = &ctx.services.database.config;
        state_excess(&ctx.world, nodes, banks, config, self.nation as i32)
    }

    /// The wallet at its target plus `coins`.
    pub fn set_excess(&mut self, coins: i64) {
        let change = coins - self.excess();
        let wallet = Account::BankReserve(self.nation as i32);
        move_coins(&mut self.sim, wallet, self.mine, change);
        assert_eq!(self.excess(), coins);
    }

    /// The wallet at its floor, half its target, plus `coins`.
    pub fn set_spendable(&mut self, coins: i64) {
        let target = self.wallet() - self.excess();
        self.set_excess(target / 2 - target + coins);
    }

    pub fn stage(&mut self, week: &[(QualityGrade, i64)]) {
        let week = self.batch(week);
        stage_output(&mut self.sim, self.mine, 0, &week);
    }

    fn batch(&self, week: &[(QualityGrade, i64)]) -> Vec<(i32, i64)> {
        week.iter()
            .map(|&(g, units)| (self.solith(g), units))
            .collect()
    }

    pub fn produce(&mut self) {
        let produced = ProductionSystem.execute(self.sim.context_mut());
        produced.expect("production");
    }

    pub fn bid(&mut self) {
        MintBidSystem.execute(self.sim.context_mut()).expect("bids");
    }

    /// The nation's bullion and what it bought, in fine thousandths: (solith units, solith mils).
    fn bullion(&self) -> (i64, i64) {
        let c = self.sim.world().get::<Coinage>();
        (
            c.bullion[SOLITH][self.nation],
            c.bought[SOLITH][self.nation],
        )
    }

    fn payments(&self) -> Vec<Record> {
        let payer = Account::BankReserve(self.nation as i32);
        let records = self.sim.world().journal.records().iter();
        records
            .filter(|r| r.payer == payer && r.kind == TransferKind::MetalPurchase)
            .copied()
            .collect()
    }

    pub fn paid(&self) -> i64 {
        self.payments().iter().map(|r| r.amount).sum()
    }

    /// What the nation bought, by its goods rows.
    fn bought(&self) -> Vec<GoodsRecord> {
        let buyer = Account::BankReserve(self.nation as i32);
        let goods = self.sim.world().journal.goods().iter();
        goods.filter(|g| g.buyer == buyer).copied().collect()
    }

    fn units_bought(&self, item: i32) -> i64 {
        let rows = self.bought().into_iter();
        rows.filter(|g| g.good == item).map(|g| g.qty).sum()
    }

    /// Coins the mine paid out of one kind.
    fn mine_paid(&self, kinds: &[TransferKind]) -> i64 {
        let records = self.sim.world().journal.records().iter();
        records
            .filter(|r| r.payer == Account::Facility(self.mine as i32))
            .filter(|r| kinds.contains(&r.kind))
            .map(|r| r.amount)
            .sum()
    }

    fn wages(&self) -> i64 {
        self.mine_paid(&[TransferKind::Wage, TransferKind::WeeklyWage])
    }

    fn consigned(&self, item: i32) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        let owner = Account::Facility(self.mine as i32);
        let cells = 0..markets.cell_count();
        cells
            .filter(|&c| markets.cell_good[c] == item)
            .map(|c| i64::from(markets.owned_by(c, owner)))
            .sum()
    }

    fn stored(&self, item: i32) -> i64 {
        let cargo = self.sim.world().get::<CargoTable>();
        i64::from(cargo.quantity_of(warehouse_holder(self.mine as i32), item))
    }

    pub fn dug(&self) -> i64 {
        let r = self.sim.world().get::<MiningRights>();
        r.dug[r.row(self.mine).expect("a right")]
    }

    /// The player's mine, with `free` units of room in its store.
    fn give_to_player(&mut self, free: i32) {
        let size = self
            .sim
            .context()
            .services
            .database
            .config
            .warehouse_max_size as i32;
        let grain = self.item("argen", Mid);
        let holder = warehouse_holder(self.mine as i32);
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<FacilityTable>().owner[self.mine] = OWNER_PLAYER;
        world
            .get_mut::<CargoTable>()
            .change(holder, grain, size - free);
    }

    /// What the nation's own facilities that produce before the mine make.
    pub fn goods_made_before_the_mine(&self) -> BTreeSet<i32> {
        let db = &self.sim.context().services.database;
        let facilities = self.sim.world().get::<FacilityTable>();
        let floats = &self.sim.world().get::<PurseState>().node_float;
        (0..self.mine)
            .filter(|&f| floats[facilities.node[f] as usize] as usize == self.nation)
            .flat_map(|f| {
                let def = facilities.def_index[f] as usize;
                &db.recipes[db.facilities[def].method(db.era()).recipe].outputs
            })
            .map(|line| line.good.0)
            .collect()
    }

    /// Leaves `room` units of room in the cell the mine sends this grade to.
    fn leave_room(&mut self, grade: QualityGrade, room: i32) {
        let cell = cell_of(grade);
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let fill = markets.consign_room(cell) - room;
        assert!(markets.consign_owned(cell, Account::Group(0), fill));
    }

    fn capital(&self) -> usize {
        let services = &self.sim.context().services;
        let nodes = services.get::<NodeTable>();
        services
            .get::<NodeBanks>()
            .nation_node(nodes, self.nation as i32) as usize
    }

    /// The market of the capital holds these units of the mine at this price and no other metal.
    pub fn offer(&mut self, item: i32, price: i64, units: i32) -> usize {
        let capital = self.capital();
        let market = self.sim.context().services.get::<NodeTable>().core[capital] as usize;
        let mut metals = Vec::new();
        for key in ["solith", "argen"] {
            for grade in [Low, Mid, High, QualityGrade::Best] {
                metals.push(self.item(key, grade));
            }
        }
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        for metal in metals {
            let Some(cell) = markets.try_find_cell(market, metal) else {
                continue;
            };
            let all = markets.quote_owned(cell, Account::Genesis, i32::MAX);
            assert!(markets.consume_owned(cell, &all));
        }
        let cell = markets.try_find_cell(market, item).expect("a cell");
        let seller = Account::Facility(self.mine as i32);
        assert!(markets.consign_owned(cell, seller, units));
        set_metal_price(&mut self.sim, capital, item, price);
        cell
    }
}

/// The cell the mine sends solith of this grade to.
fn cell_of(grade: QualityGrade) -> usize {
    let mut crown = staged(0, 0, &[(grade, 5)]);
    crown.produce();
    let item = crown.solith(grade);
    let markets = crown.sim.world().get::<MarketStore>();
    let owner = Account::Facility(crown.mine as i32);
    let cell = (0..markets.cell_count())
        .find(|&c| markets.cell_good[c] == item && markets.owned_by(c, owner) > 0);
    cell.expect("the mine sends its output to a market")
}

#[test]
fn crown_takes_metal_at_the_pre_emption_price() {
    let mut crown = staged(300_000, 10_000_000, &[(Mid, 40)]);
    let (bullion, _) = crown.bullion();
    let wallet = crown.wallet();
    crown.produce();
    assert_eq!(crown.bullion(), (bullion + 30, 30_000));
    let mid = crown.solith(Mid);
    assert_eq!(crown.units_bought(mid), 30);
    let [payment] = crown.payments()[..] else {
        panic!("one payment");
    };
    assert_eq!(payment.payee, Account::Facility(crown.mine as i32));
    assert_eq!(payment.amount, 30 * 8_000);
    assert_eq!(crown.wallet(), wallet - 30 * 8_000);
    assert_eq!(crown.consigned(mid), 10);
    assert_metal_identity(&crown.sim, "after the week");
}

#[test]
fn high_grade_ore_is_paid_and_booked_by_its_fine_content() {
    let mut crown = staged(300_000, 10_000_000, &[(High, 10)]);
    let (bullion, _) = crown.bullion();
    crown.produce();
    assert_eq!(crown.paid(), 10 * 14_400);
    assert_eq!(crown.bullion(), (bullion + 18, 18_000));
}

#[test]
fn low_grade_is_taken_before_high() {
    let mut crown = staged(200_000, 10_000_000, &[(High, 10), (Mid, 30)]);
    crown.produce();
    assert_eq!(crown.units_bought(crown.solith(Mid)), 20);
    assert_eq!(crown.units_bought(crown.solith(High)), 0);
    assert_eq!(crown.consigned(crown.solith(High)), 10);
}

#[test]
fn pre_empted_units_are_paid_counted_and_not_delivered() {
    let week = |gap: i64| {
        let mut crown = staged(gap, 10_000_000, &[(Mid, 40)]);
        crown.produce();
        crown
    };
    let off = week(0);
    let mid = off.solith(Mid);
    assert_eq!((off.paid(), off.consigned(mid)), (0, 40));
    let hauls = [TransferKind::Fee];
    for taken in [30, 40] {
        let on = week(taken * 10_000);
        assert_eq!(on.units_bought(mid), taken);
        assert_eq!(on.consigned(mid), 40 - taken);
        assert_eq!((on.dug(), off.dug()), (40, 40));
        assert_eq!(on.paid(), taken * 8_000);
        let sales: i64 = on.bought().iter().map(|g| g.value).sum();
        assert_eq!(sales, on.paid());
        assert_eq!(on.wages(), off.wages());
        assert_eq!(
            on.mine_paid(&hauls) * 40,
            off.mine_paid(&hauls) * (40 - taken)
        );
    }
}

#[test]
fn sale_to_the_crown_carries_its_share_of_the_cost() {
    // A company owns the mine, so the cost of what it sells is booked. The mine has no
    // tools and no coins for them: the first stocks of the world have no known cost.
    let cost = |taken: i64| {
        let mut crown = staged(taken * 10_000, 10_000_000, &[(Mid, 40)]);
        set_facility_cash(&mut crown.sim, crown.mine, 0);
        let world = &mut crown.sim.context_mut().world;
        world.get_mut::<FacilityTable>().group[crown.mine] = 0;
        let store = world.get_mut::<InputStore>();
        let held: Vec<i32> = store.slots(crown.mine).iter().map(|s| s.good).collect();
        for good in held {
            store.clear(crown.mine, good);
        }
        crown.produce();
        let journal = &crown.sim.world().journal;
        let of_crown = |index: usize| crown.bought().contains(&journal.goods()[index]);
        let costs = journal.external_inventory_costs().iter();
        let costs: Vec<i64> = costs
            .filter(|cost| of_crown(cost.goods_index))
            .filter_map(|cost| cost.basis?.book_cost())
            .collect();
        assert_eq!(costs.len(), 1, "one sale to the crown, with its cost");
        costs[0]
    };
    let (part, whole) = (cost(30), cost(40));
    assert!(part > 0);
    assert_eq!(part, whole * 30 / 40, "the cost spreads over the batch");
}

#[test]
fn crown_takes_a_whole_week_when_the_market_is_full() {
    for (budget, room, dug, taken) in [(40, 0, 40, 40), (10, 0, 0, 0), (10, 30, 40, 10)] {
        let mut crown = staged(budget * 10_000, 10_000_000, &[(Mid, 40)]);
        let mid = crown.solith(Mid);
        crown.leave_room(Mid, room);
        crown.produce();
        assert_eq!(crown.dug(), dug, "budget {budget}, room {room}");
        assert_eq!(crown.units_bought(mid), taken);
        assert_eq!(crown.consigned(mid), dug - taken);
        assert_eq!(crown.stored(mid), 0);
    }
}

#[test]
fn room_check_spends_one_budget_across_grades() {
    for (room, dug, paid) in [(0, 0, 0), (1, 2, 8_000)] {
        let mut crown = staged(18_000, 14_400, &[(Mid, 1), (High, 1)]);
        crown.leave_room(High, room);
        crown.produce();
        assert_eq!((crown.dug(), crown.paid()), (dug, paid), "room {room}");
        assert_eq!(crown.units_bought(crown.solith(High)), 0);
    }
}

#[test]
fn room_is_asked_only_where_the_batch_lands() {
    let mut crown = staged(500_000, 400_000, &[(Mid, 50)]);
    crown.leave_room(Mid, 0);
    crown.leave_room(High, 0);
    crown.produce();
    assert_eq!((crown.dug(), crown.paid()), (50, 400_000));
}

#[test]
fn room_check_plans_storage_once() {
    let full = |week: &[(QualityGrade, i64)]| {
        let mut crown = staged(0, 0, week);
        crown.leave_room(Mid, 0);
        crown.leave_room(High, 0);
        crown
    };
    for (free, dug) in [(1, 0), (2, 2)] {
        let mut crown = full(&[(Mid, 1), (High, 1)]);
        crown.give_to_player(free);
        crown.produce();
        assert_eq!(crown.dug(), dug, "{free} free");
        let stored = [Mid, High].map(|g| crown.stored(crown.solith(g)));
        assert_eq!(stored.iter().sum::<i64>(), dug);
    }
    // Only the player's facilities store what they make.
    let mut npc = full(&[(Mid, 1)]);
    npc.produce();
    assert_eq!(npc.dug(), 0);
}

#[test]
fn possible_batches_are_each_planned_whole() {
    for (room, dug, paid) in [(0, 0, 0), (1, 1, 8_000)] {
        let mut crown = staged(10_000, 8_000, &[(Mid, 1)]);
        let batches = vec![crown.batch(&[(Mid, 1)]), crown.batch(&[(High, 1)])];
        stage_possible(&mut crown.sim, crown.mine, batches);
        crown.leave_room(High, room);
        crown.produce();
        assert_eq!((crown.dug(), crown.paid()), (dug, paid), "room {room}");
    }
}

#[test]
fn fixed_wage_counts_taken_and_sent_units() {
    for gap in [100_000, 0] {
        let mut crown = crown(&[
            "facility.primary.upkeep,10000",
            "facility.output_wage_permille,0",
        ]);
        crown.set_gap(gap);
        crown.set_spendable(10_000_000);
        crown.stage(&[(Mid, 50)]);
        crown.give_to_player(30);
        crown.produce();
        let mid = crown.solith(Mid);
        let taken = gap / 10_000;
        assert_eq!(crown.units_bought(mid), taken);
        assert_eq!(crown.stored(mid), 30);
        assert_eq!(crown.consigned(mid), 20 - taken);
        assert_eq!(crown.wages(), 10_000 * 20 / 50, "what the upkeep paid");
    }
}

#[test]
fn nation_at_its_target_takes_nothing_by_pre_emption() {
    let mut crown = staged(0, 10_000_000, &[(Mid, 40)]);
    crown.produce();
    assert_eq!(crown.paid(), 0);
    assert_eq!(crown.consigned(crown.solith(Mid)), 40);
}

#[test]
fn nation_at_the_wallet_floor_takes_nothing() {
    let mut crown = staged(300_000, 0, &[(Mid, 40)]);
    let mid = crown.solith(Mid);
    crown.produce();
    assert_eq!(crown.paid(), 0);
    assert_eq!(crown.consigned(mid), 40);
    crown.set_spendable(0);
    crown.offer(mid, 5_000, 10);
    crown.bid();
    assert_eq!(crown.paid(), 0);
}

#[test]
fn subsidies_paid_first_do_not_push_the_crown_below_its_floor() {
    let mut crown = crown(&[
        "mint.wallet_floor_permille,1000",
        "state.subsidy_share_permille,1000",
    ]);
    crown.set_gap(500_000);
    crown.stage(&[(Mid, 50)]);
    let goods = crown.goods_made_before_the_mine();
    let nation = crown.nation as i32;
    let development = crown.sim.context_mut().world.get_mut::<DevelopmentState>();
    development.subsidies = goods
        .into_iter()
        .map(|good| SubsidyPolicy {
            nation,
            good,
            end_year: 9_999,
        })
        .collect();
    // The whole batch costs 400,000.
    crown.set_excess(400_000);
    let floor = crown.wallet() - 400_000;
    let start = crown.sim.world().journal.records().len();
    crown.produce();
    let wallet = Account::BankReserve(nation);
    let records = &crown.sim.world().journal.records()[start..];
    let before: i64 = records
        .iter()
        .take_while(|r| r.kind != TransferKind::MetalPurchase)
        .filter(|r| r.payer == wallet && r.kind == TransferKind::Subsidy)
        .map(|r| r.amount)
        .sum();
    assert!(before > 0, "a subsidy is paid before the mine digs");
    assert_eq!(crown.paid(), (400_000 - before) / 8_000 * 8_000);
    assert!(crown.wallet() >= floor, "{} under {floor}", crown.wallet());
}

#[test]
fn pre_emption_is_paid_before_ordinary_state_spending() {
    let mut crown = staged(300_000, 10 * 8_000, &[(Mid, 40)]);
    let (start_wallet, floor) = (crown.wallet(), crown.wallet() - 10 * 8_000);
    let start = crown.sim.world().journal.records().len();
    crown.sim.step().expect("step");
    assert_eq!(crown.units_bought(crown.solith(Mid)), 10);
    let wallet = Account::BankReserve(crown.nation as i32);
    let records = &crown.sim.world().journal.records()[start..];
    let mut out = records.iter().filter(|r| r.payer == wallet);
    assert_eq!(
        out.next().map(|r| (r.kind, r.amount)),
        Some((TransferKind::MetalPurchase, 10 * 8_000))
    );
    // What the state spends on the rest of the week comes out of the floor the purchase left.
    let mut balance = start_wallet;
    let mut after_metal = None;
    let mut spent = 0;
    for r in records {
        if r.payer == wallet && r.kind != TransferKind::MetalPurchase {
            assert_eq!(after_metal, Some(floor), "{:?} before the metal", r.kind);
            spent += r.amount;
        }
        balance += if r.payee == wallet { r.amount } else { 0 };
        balance -= if r.payer == wallet { r.amount } else { 0 };
        assert!(balance >= 0);
        if r.payer == wallet && r.kind == TransferKind::MetalPurchase {
            after_metal = Some(balance);
        }
    }
    assert!(spent > 0, "the state spends in the same week");
    assert_eq!(balance, crown.wallet());
}

#[test]
fn players_stored_output_is_pre_empted_first() {
    let mut crown = staged(100_000, 10_000_000, &[(Mid, 40)]);
    crown.give_to_player(1000);
    crown.produce();
    let mid = crown.solith(Mid);
    assert_eq!(crown.paid(), 10 * 8_000);
    assert_eq!(crown.stored(mid), 30);
    assert_eq!(crown.consigned(mid), 0);
}

#[test]
fn nation_without_mines_buys_on_its_capitals_market() {
    let mut crown = crown(&[]);
    remove_mines(&mut crown.sim, crown.nation, ARGEN);
    assert!(mines(&crown.sim, ARGEN).iter().all(|&f| {
        let r = crown.sim.world().get::<MiningRights>();
        r.row(f)
            .is_none_or(|row| r.nation[row] as usize != crown.nation)
    }));
    crown.set_gap(160_000);
    crown.set_spendable(10_000_000);
    let held = crown.sim.world().get::<Coinage>().bullion[ARGEN][crown.nation];
    let argen = crown.item("argen", Mid);
    crown.offer(argen, 7_000, 15);
    crown.bid();
    let c = crown.sim.world().get::<Coinage>();
    assert_eq!(c.bullion[ARGEN][crown.nation], held + 15);
    assert_eq!(c.spent_on_metal[crown.nation], 15 * 7_000);
    assert!(crown
        .payments()
        .iter()
        .all(|r| r.payee == Account::Facility(crown.mine as i32)));
    assert_eq!(crown.paid(), 15 * 7_000);
    assert_metal_identity(&crown.sim, "after the bids");
}

/// X3a: metal on offer is still the nation's, so a draw's own offer opens no gap to buy for.
#[test]
fn a_draws_offer_is_not_bought_back_the_same_week() {
    let mut crown = crown(&["emergency.chance_permille,1000"]);
    crown.set_gap(0);
    crown.set_excess(-500_000);
    let mid = crown.solith(Mid);
    crown.offer(mid, 7_000, 15);
    fes_sim::economy::emergency::draw_emergencies(crown.sim.context_mut(), 1);
    let c = crown.sim.world().get::<Coinage>();
    assert!(c.offered[SOLITH][crown.nation] > 0);
    let suspended = purchases_suspended(crown.sim.world(), crown.nation);
    assert!(!suspended, "the week of the draw");
    crown.bid();
    assert_eq!(crown.paid(), 0);
}

/// The nation's week began in an emergency.
fn suspend(sim: &mut Simulation, nation: usize) {
    let world = &mut sim.context_mut().world;
    world.get_mut::<Credibility>().in_emergency_this_week[nation] = 1;
}

#[test]
fn a_suspension_outlives_a_load_before_the_mint_bids() {
    for (suspended, bought) in [(false, 15), (true, 0)] {
        let mut crown = crown(&[]);
        crown.set_gap(300_000);
        crown.set_spendable(10_000_000);
        let mid = crown.solith(Mid);
        crown.offer(mid, 7_000, 15);
        if suspended {
            suspend(&mut crown.sim, crown.nation);
        }
        let s = &crown.sim.context().services;
        let (db, map) = ((*s.database).clone(), (*s.map).clone());
        crown.sim = Simulation::load(db, map, &crown.sim.save()).expect("load");
        crown.bid();
        assert_eq!(crown.paid(), bought * 7_000, "suspended {suspended}");
    }
}

#[test]
fn mint_pays_no_more_than_its_bid() {
    for (grade, price, units) in [
        (Mid, 9_501, 0),
        (Mid, 9_500, 5),
        (High, 17_100, 5),
        (High, 17_101, 0),
    ] {
        let mut crown = crown(&[]);
        crown.set_gap(300_000);
        crown.set_spendable(10_000_000);
        let item = crown.solith(grade);
        crown.offer(item, price, 5);
        crown.bid();
        assert_eq!(crown.units_bought(item), units, "{grade:?} at {price}");
        assert_eq!(crown.paid(), units * price);
    }
}

#[test]
fn mint_limits_plate_by_the_value_of_the_whole_melt() {
    // A low plate holds 1,200 fine thousandths and yields 1,084.8. At par 8,000, 398 yield
    // 3,454,000 coins, even though a single plate is valued at only 8,672 (398 of them 3,451,456).
    for (gap, cash, expected) in [
        (3_452_000, 3_184_000, 397),
        (3_454_000, 3_184_000, 398),
        (3_454_000, 3_176_000, 397),
    ] {
        let mut crown = crown(&["treasure.melt_permille,904"]);
        crown.set_gap(gap);
        crown.set_spendable(cash);
        let plate = crown.item("argen_plate", Low);
        crown.offer(plate, 8_000, 398);
        crown.bid();
        assert_eq!(
            crown.units_bought(plate),
            expected,
            "gap {gap}, cash {cash}"
        );
        assert_eq!(crown.paid(), expected * 8_000);
        let coins = crown.sim.world().get::<Coinage>();
        assert_eq!(
            coins.melted[ARGEN][crown.nation],
            expected * 1_200 * 904 / 1000
        );
    }
}

#[test]
fn standing_bid_pays_the_posted_price_from_excess_only() {
    for (excess, price, units) in [(100_000, 7_500, 12), (100_000, 8_500, 0), (0, 7_500, 0)] {
        let mut crown = crown(&[]);
        crown.set_excess(excess);
        let mid = crown.solith(Mid);
        crown.offer(mid, price, 50);
        crown.bid();
        assert_eq!(crown.units_bought(mid), units, "excess {excess} at {price}");
        assert_eq!(crown.paid(), units * 8_000);
    }
}

/// A nation whose own solith and a noble's stand on its capital's market, both at 7,000.
fn own_and_noble_lots(own: i64, noble: i32) -> (Crown, usize, Account) {
    let mut crown = crown(&[]);
    crown.set_gap(300_000);
    crown.set_spendable(10_000_000);
    let (mid, house) = (crown.solith(Mid), Account::Noble(crown.capital() as i32));
    let cell = crown.offer(mid, 7_000, 1);
    let mine = Account::Facility(crown.mine as i32);
    let ctx = crown.sim.context_mut();
    let market = ctx.world.get_mut::<MarketStore>();
    market.withdraw_owned(cell, mine, 1);
    assert_eq!(offer_bullion_lots(ctx, crown.nation, SOLITH, own), own);
    assert!(consign_sovereign(ctx, cell, house, noble, 7_000));
    (crown, cell, house)
}

#[test]
fn mint_does_not_buy_its_own_lots() {
    let (mut crown, cell, house) = own_and_noble_lots(10, 5);
    let purse = |crown: &Crown| crown.sim.world().get::<NobleState>().cash[crown.capital()];
    let before = purse(&crown);
    crown.bid();
    assert_eq!(crown.units_bought(crown.solith(Mid)), 5);
    assert!(crown.payments().iter().all(|r| r.payee == house));
    let got = purse(&crown) - before;
    assert_eq!((crown.paid(), got), (5 * 7_000, 5 * 7_000));
    let own = Account::BankReserve(crown.nation as i32);
    let markets = crown.sim.world().get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, own), 10);
    settle_sovereign_sales(crown.sim.context_mut());
    let c = crown.sim.world().get::<Coinage>();
    let (n, figures) = (crown.nation, [&c.offered, &c.sold]);
    assert_eq!(figures.map(|f| f[SOLITH][n]), [10, 0]);
    assert_metal_identity(&crown.sim, "after the bids");
}

/// 4 units of the nation's lot sold and still in the queue leave with the old average cost, before
/// metal at another price comes in.
#[test]
fn sale_is_booked_before_new_metal_changes_the_cost() {
    let booked = [false, true].map(|at_the_mine| {
        let (mut crown, cell, _) = own_and_noble_lots(10, 5);
        let own = Account::BankReserve(crown.nation as i32);
        let cost = |crown: &Crown| crown.sim.world().get::<Coinage>().cost[SOLITH][crown.nation];
        let before = cost(&crown);
        let markets = crown.sim.context_mut().world.get_mut::<MarketStore>();
        let fills = markets.quote_open_where(cell, Account::Player(0), 4, |o| o == own);
        assert!(markets.consume_owned(cell, &fills));
        if at_the_mine {
            crown.stage(&[(Mid, 10)]);
            crown.produce();
        } else {
            crown.bid();
        }
        assert!(crown.paid() > 0);
        cost(&crown) == before - 4 * 10_000 + crown.paid()
    });
    assert_eq!(booked, [true, true], "at the market, at the mine");
}

/// A metal the nation's own mines dig for it is asked of them by G5a, so what the mint buys of it
/// is no demand of the market; a metal it has no mine of is.
#[test]
fn mints_purchase_is_no_second_demand_of_the_nations_mines() {
    for (key, price, forecast) in [("solith", 9_000, 0), ("argen", 7_000, 7)] {
        let mut crown = crown(&[]);
        remove_mines(&mut crown.sim, crown.nation, ARGEN);
        crown.set_gap(300_000);
        crown.set_spendable(10_000_000);
        let item = crown.item(key, Mid);
        let cell = crown.offer(item, price, 15);
        let world = &mut crown.sim.context_mut().world;
        world.get_mut::<DemandForecast>().stock_at_start[cell] = 15;
        crown.bid();
        assert_eq!(crown.units_bought(item), 15, "{key}");
        set_turn(&mut crown.sim, 13);
        let mut system = DemandForecastSystem::default();
        system.execute(crown.sim.context_mut()).expect("forecast");
        let state = crown.sim.world().get::<DemandForecast>();
        assert_eq!(state.forecast[cell], forecast, "{key}");
    }
}

#[test]
fn defence_purchase_never_buys_metal_or_pieces() {
    let mut crown = crown(&[]);
    let nations = crown.sim.world().get::<Coinage>().nation_count();
    let precious = ["solith", "argen", "solith_jewellery", "argen_plate"];
    let bases = precious.map(|key| GoodId(crown.item(key, Mid)).base_index());
    crown.sim.step().expect("step");
    let markets = crown.sim.context_mut().world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        if bases.contains(&GoodId(markets.cell_good[cell]).base_index()) {
            assert!(markets.consign_owned(cell, Account::Group(0), 5));
        }
    }
    let before = crown.sim.world().journal.goods().len();
    let mut defence = DefenseSystem::default();
    for week in 0..52 {
        set_turn(&mut crown.sim, week);
        defence.execute(crown.sim.context_mut()).expect("defence");
    }
    let goods = &crown.sim.world().journal.goods()[before..];
    let spent = &crown.sim.world().get::<DevelopmentState>().defense_spent;
    assert!(nations > 0 && spent.iter().any(|&s| s > 0));
    let weeks: BTreeSet<i32> = goods.iter().map(|g| g.turn).collect();
    assert!(weeks.len() > 1, "the army buys through the year: {weeks:?}");
    let metal = goods
        .iter()
        .any(|g| bases.contains(&GoodId(g.good).base_index()));
    assert!(!metal);
}

#[test]
fn gain_is_booked_when_the_metal_is_struck() {
    let mut crown = staged(300_000, 10_000_000, &[(Mid, 10)]);
    crown.set_bullion(0, 0);
    crown.produce();
    let n = crown.nation;
    let figures = |crown: &Crown| {
        let c = crown.sim.world().get::<Coinage>();
        (c.spent_on_metal[n], c.mint_gain[n])
    };
    assert_eq!(figures(&crown), (80_000, 0));
    set_turn(&mut crown.sim, 52);
    for mine in [mines(&crown.sim, SOLITH), mines(&crown.sim, ARGEN)].concat() {
        idle_week(&mut crown.sim, mine, 52);
    }
    crown.produce();
    assert_eq!(figures(&crown), (0, 0));
    // Room for far more coins than the metal gives.
    let world = &mut crown.sim.context_mut().world;
    let supply = world.get::<CurrencyState>().coin_supply.clone();
    world.get_mut::<Coinage>().path_target = supply;
    let minted = CoinageSystem.execute(crown.sim.context_mut());
    minted.expect("the mint");
    let c = crown.sim.world().get::<Coinage>();
    assert_eq!(c.minted_last_year[n], 100_000);
    assert_eq!(figures(&crown), (0, 20_000));
}

fn component() -> (Coinage, CoinageRules) {
    let rules = CoinageRules {
        k_permille: 30,
        par: [100, 80],
        bullion_years_permille: 1500,
        fineness: 1000,
    };
    (Coinage::new(1, 1), rules)
}

#[test]
fn cost_follows_metal_at_its_average() {
    let (mut c, rules) = component();
    c.add_fine(0, SOLITH, 10_000, 800, MetalSource::Bought);
    c.add_fine(0, SOLITH, 10_000, 900, MetalSource::Bought);
    c.strike((0, 1000), 0, (5, 0), &rules);
    assert_eq!(c.cost[SOLITH][0], 1700 - 425);
    assert_eq!(c.mint_gain[0], 75);
}

#[test]
fn cost_stays_with_a_fraction() {
    let (mut c, rules) = component();
    c.add_fine(0, SOLITH, 3 * 600, 3 * 48, MetalSource::Bought);
    assert_eq!((c.bullion[SOLITH][0], c.carry[SOLITH][0]), (1, 800));
    assert_eq!(c.cost[SOLITH][0], 144);
    c.strike((0, 1000), 0, (1, 0), &rules);
    assert_eq!((c.bullion[SOLITH][0], c.carry[SOLITH][0]), (0, 800));
    assert_eq!((c.cost[SOLITH][0], c.mint_gain[0]), (64, 20));
}

#[test]
fn start_bullion_shows_no_gain() {
    let mut sim = build_sample(&[]);
    set_turn(&mut sim, 52);
    CoinageSystem.execute(sim.context_mut()).expect("the mint");
    let c = sim.world().get::<Coinage>();
    assert!(c.minted_last_year.iter().any(|&coins| coins > 0));
    assert!(c.mint_gain.iter().all(|&gain| gain == 0));
}

/// A crown that lacks `gap` coins of bullion and may spend `coins`, with every market's forecast
/// at its least.
pub(crate) fn slack_market(gap: i64, coins: i64) -> Crown {
    let mut crown = crown(&[]);
    crown.set_gap(gap);
    crown.set_spendable(coins);
    let world = &mut crown.sim.context_mut().world;
    let plan = &mut world.get_mut::<DemandForecast>().plan;
    plan.fill(Fx::from_permille(100).raw());
    crown
}

impl Crown {
    fn own_mines(&self) -> Vec<usize> {
        let r = self.sim.world().get::<MiningRights>();
        let mut own = [mines(&self.sim, SOLITH), mines(&self.sim, ARGEN)].concat();
        own.retain(|&f| {
            r.row(f)
                .is_some_and(|row| r.nation[row] as usize == self.nation)
        });
        own
    }

    fn allowances(&self) -> BTreeMap<usize, i64> {
        let ctx = self.sim.context();
        let allowed = |f| allowed_this_week(&ctx.world, &ctx.services, f).expect("a mine");
        let own = self.own_mines().into_iter();
        own.map(|f| (f, allowed(f))).collect()
    }

    fn shares(&self) -> BTreeMap<usize, i64> {
        let ctx = self.sim.context();
        let budget = preempt_budget(&ctx.world, &ctx.services);
        crown_shares(&ctx.world, &ctx.services, &self.allowances(), &budget)
    }
}

#[test]
fn mine_digs_the_crowns_need_over_the_market_plan() {
    let slack_market = |gap, coins| {
        let mut crown = slack_market(gap, coins);
        remove_mines(&mut crown.sim, crown.nation, ARGEN);
        crown
    };
    let mut idle = slack_market(0, 10_000_000);
    let mines = idle.own_mines().len() as i64;
    idle.produce();
    let market = idle.dug();
    assert!(market > 0);
    // (units each mine of the nation is asked for, what the mine digs)
    for (asked, least) in [(20, market + 20), (130, 50)] {
        let mut crown = slack_market(asked * mines * 10_000, 10_000_000);
        crown.produce();
        // The recipe's multiplier can pass over a count.
        let dug = crown.dug();
        assert!((least..=least + 1).contains(&dug), "{dug} for {least}");
        assert!(dug <= 50);
        assert!(crown.units_bought(crown.solith(Mid)) > 0);
    }
}

#[test]
fn mine_digs_for_no_more_than_the_wallet_pays() {
    let mut idle = slack_market(0, 10_000_000);
    idle.produce();
    let mut poor = slack_market(4_000_000, 0);
    poor.produce();
    assert_eq!(poor.dug(), idle.dug());
    assert_eq!(poor.paid(), 0);
}

#[test]
fn suspended_nation_asks_its_mines_for_nothing() {
    let mut crown = slack_market(4_000_000, 10_000_000);
    assert!(crown.shares()[&crown.mine] > 0);
    let nation = crown.nation;
    suspend(&mut crown.sim, nation);
    assert!(crown.shares().values().all(|&units| units == 0));
}

#[test]
fn crowns_need_is_split_over_the_nations_mines() {
    let mut crown = slack_market(100_000, 10_000_000);
    let own = crown.own_mines();
    assert_eq!(own.len(), 3);
    let r = rights(&mut crown.sim);
    for (&f, share) in own.iter().zip([30, 10, 0]) {
        let row = r.row(f).expect("a right");
        r.share[row] = share * 52;
    }
    let of = |units: [i64; 3]| own.iter().copied().zip(units).collect::<BTreeMap<_, _>>();
    assert_eq!(crown.allowances(), of([30, 10, 0]));
    let shares = crown.shares();
    assert_eq!(shares, of([8, 2, 0]));
    assert_eq!(crown.shares(), shares);
}

#[test]
fn week_with_the_crowns_need_is_the_same_after_a_load() {
    let mut crown = slack_market(4_000_000, 10_000_000);
    for _ in 0..2 {
        crown.sim.step().expect("step");
    }
    let units: i64 = crown.shares().values().sum();
    assert!(units > 0, "the crown still wants metal");
    let services = &crown.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &crown.sim.save(),
    )
    .expect("load");
    crown.sim.step().expect("step");
    loaded.step().expect("step");
    assert_eq!(loaded.world_hash(), crown.sim.world_hash());
}

impl Crown {
    /// Puts the nation behind on a bond, with its wallet as it was.
    fn fall_behind(&mut self) {
        let coins = self.wallet();
        fiscal::push_player_state_bond(&mut self.sim, self.nation, 10_400_000);
        fiscal::drain_wallet(&mut self.sim, self.nation);
        fiscal::serve(&mut self.sim);
        fiscal::pay_tax(&mut self.sim, self.nation, coins);
        assert!(self.sim.world().get::<BankState>().held(self.nation));
        assert_eq!(self.wallet(), coins);
    }
}

/// Package C1b, A6: while the state is behind on its bonds its crown digs, pre-empts and bids for
/// nothing.
#[test]
fn a_behind_state_buys_no_metal() {
    for behind in [false, true] {
        let mut mine = staged(100_000, 10_000_000, &[(Mid, 40)]);
        let mut market = crown(&[]);
        market.set_gap(300_000);
        market.set_spendable(10_000_000);
        let mid = market.solith(Mid);
        market.offer(mid, 7_000, 5);
        let mut shares = slack_market(4_000_000, 10_000_000);
        if behind {
            for crown in [&mut mine, &mut market, &mut shares] {
                crown.fall_behind();
            }
        }
        mine.produce();
        market.bid();
        let asked: i64 = shares.shares().values().sum();
        assert_eq!(mine.paid(), if behind { 0 } else { 10 * 8_000 });
        assert_eq!(market.paid(), if behind { 0 } else { 5 * 7_000 });
        assert_eq!(asked == 0, behind, "asked of the mines: {asked}");
    }
}
