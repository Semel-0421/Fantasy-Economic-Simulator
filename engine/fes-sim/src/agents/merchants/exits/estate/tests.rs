use super::super::rig::{Solo, TURN};
use super::*;
use crate::agents::groups::{KIND_COMPANY, KIND_WHOLESALER};
use crate::agents::{BankState, FacilityTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::CurrencyState;
use crate::economy::{clear_market_order, MarketOrder};
use crate::stats::inventory::market_inventory;
use crate::stats::TransferKind;
use crate::Simulation;
use fes_core::Fx;
use fes_data::SimulationConfig;
use std::collections::HashSet;
use std::mem::Discriminant;

const GOOD: i32 = 0;

/// The last batch owes those who bore a loan too. The first of them is the lender, for whom all
/// units of the batch's first lot are pledged.
pub(crate) fn borrow(world: &mut WorldState, row: i32, bearers: &[(Account, i64)], currency: i32) {
    let batches = &estate(world, row).expect("an estate").batches;
    let batch = batches.last().expect("an open batch");
    let open = bearers.iter().map(|bearer| bearer.1).sum();
    let mut claim = EstateClaim::new(PayRank::Credit, bearers[0].0, (open, currency));
    if bearers.len() > 1 {
        claim.bearers = bearers.to_vec();
    }
    let first = batch.lots.first().copied();
    let units = |(cell, sequence): LotKey| {
        let markets = world.get::<MarketStore>();
        markets.lot_units(cell as usize, sequence)
    };
    let lien = first.map(|key| (key, units(key)));
    if let Some(((cell, sequence), units)) = lien.filter(|&(_, units)| units > 0) {
        claim.liens.push(Lien {
            cell,
            sequence,
            units,
        });
    }
    let batch = estate_mut(world, row).batches.last_mut();
    batch.expect("an open batch").claims.push(claim);
}

/// What the estates owe the account.
pub(crate) fn owed_by_estates(world: &WorldState, who: Account) -> i64 {
    let estates = world.get::<ContractTable>().exits.estates.values();
    let claims = estates.flat_map(|own| own.batches.iter().flat_map(|batch| &batch.claims));
    let owed = claims.flat_map(|claim| match claim.bearers.is_empty() {
        true => vec![(claim.creditor, claim.open)],
        false => claim.bearers.clone(),
    });
    owed.filter(|bearer| bearer.0 == who)
        .map(|bearer| bearer.1)
        .sum()
}

/// The units pledged to the lender when its claims opened, less those whose price it got.
pub(crate) fn pledged_units(world: &WorldState, row: i32, lender: Account) -> i32 {
    let own = estate(world, row).expect("an estate");
    let claims = own.batches.iter().flat_map(|batch| &batch.claims);
    let liens = claims
        .filter(|claim| claim.creditor == lender)
        .flat_map(|claim| &claim.liens);
    liens.map(|lien| lien.units).sum()
}

/// What at least came in for the units pledged to the lender and is not paid out yet, and over how
/// many sales. Of a lot its units go last.
pub(crate) fn pledged_price(world: &WorldState, row: i32, lender: Account) -> (i64, i64) {
    let own = estate(world, row).expect("an estate");
    let claims = own.batches.iter().flat_map(|batch| &batch.claims);
    let liens = claims
        .filter(|claim| claim.creditor == lender)
        .flat_map(|claim| &claim.liens);
    let (mut price, mut sales) = (0, 0);
    for lien in liens {
        let there = world.get::<MarketStore>();
        let there = there.lot_units(lien.cell as usize, lien.sequence);
        let mut sold = (lien.units - there).max(0);
        let of_lot = |sale: &&Receipt| sale.lot() == Some((lien.cell, lien.sequence));
        for sale in own.receipts.iter().rev().filter(of_lot) {
            let units = sale.units.min(sold);
            if units > 0 {
                let worth = |units: i32| sale.value * i64::from(units) / i64::from(sale.units);
                price += worth(units)
                    .min(sale.net - worth(sale.units - units))
                    .max(0);
                sales += 1;
                sold -= units;
            }
        }
    }
    (price, sales)
}

/// An estate opened for the row of a `Solo`, alone on the shelf it sells from.
struct Scene {
    solo: Solo,
    group: i32,
    cell: usize,
    buyer: i32,
}

impl Scene {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(configure: impl FnOnce(&mut SimulationConfig)) -> Self {
        let mut solo = Solo::with(0, |config| {
            config.market_commission_permille = 0;
            config.market_storage_permille_per_week = 0;
            configure(config);
        });
        let (home, row) = (solo.home, solo.row);
        let markets = solo.world_mut().get_mut::<MarketStore>();
        let owned: Vec<_> = markets
            .titled_lots()
            .map(|(cell, lot)| (cell, lot.owner, lot.units))
            .collect();
        for (cell, owner, units) in owned {
            markets.withdraw_owned(cell, owner, units);
        }
        let (nodes, markets) = (solo.nodes(), solo.world().get::<MarketStore>());
        let (_, cell) = find_nearest_market(nodes, markets, home, GOOD).expect("a market");
        let buyer = add_group(&mut solo);
        solo.world_mut().get_mut::<GroupTable>().cash[buyer as usize] = 100_000;
        let group = open_batch(solo.ctx(), row);
        solo.world_mut().journal.clear();
        Self {
            solo,
            group,
            cell,
            buyer,
        }
    }

    fn estate(&self) -> &MerchantEstate {
        estate(self.solo.world(), self.solo.row).expect("an estate")
    }

    fn batch(&mut self, at: usize) -> &mut EstateBatch {
        let row = self.solo.row;
        &mut estate_mut(self.solo.world_mut(), row).batches[at]
    }

    /// Goods left where the row lives; their lot once they are on the shelf.
    fn shelve(&mut self, units: i32) -> LotKey {
        self.store(units);
        self.pay();
        let batch = self.estate().batches.last().expect("an open batch");
        *batch.lots.last().expect("a shelved lot")
    }

    fn store(&mut self, units: i32) {
        let batch = self.estate().batches.last().expect("an open batch").week;
        let (row, node, currency) = (self.solo.row, self.solo.home, self.solo.currency());
        let basis = InventoryBasis {
            book: i64::from(units) * 3,
            group: None,
            tax: None,
        };
        let mut lot = CargoLot::new(units, Some(basis));
        lot.basis_currency = Some(currency);
        let goods = StoredGoods {
            batch,
            node,
            good: GOOD,
            lot,
            pledged_to: None,
        };
        store_goods(self.solo.ctx(), row, goods);
    }

    /// Adds an open claim to the batch `at`; its creditor.
    fn claim(&mut self, at: usize, rank: PayRank, open: i64) -> Account {
        let creditor = Account::Group(add_group(&mut self.solo));
        let claim = EstateClaim::new(rank, creditor, (open, self.solo.currency()));
        self.batch(at).claims.push(claim);
        creditor
    }

    fn pledge(&mut self, at: usize, (cell, sequence): LotKey, units: i32) {
        let claim = self.batch(at).claims.last_mut().expect("a claim");
        claim.liens.push(Lien {
            cell,
            sequence,
            units,
        });
    }

    fn sell(&mut self, units: i32, price: i32) -> i64 {
        let (cell, buyer) = (self.cell, Account::Group(self.buyer));
        let ctx = self.solo.ctx();
        ctx.world.get_mut::<MarketStore>().price[cell] = price;
        let order = MarketOrder {
            buyer,
            cell,
            units,
            limit: i32::MAX,
        };
        let sale = clear_market_order(ctx, order).expect("a sale");
        assert_eq!(sale.unfilled, 0);
        sale.gross
    }

    fn pay(&mut self) {
        pay(&mut self.solo.sim);
    }

    /// Recoveries since the start.
    fn recovered(&self, creditor: Account) -> i64 {
        recovered(self.solo.world(), creditor)
    }

    fn open(&self, creditor: Account) -> i64 {
        let claims = self.estate().batches.iter().flat_map(|batch| &batch.claims);
        let own = claims.filter(|claim| claim.creditor == creditor);
        own.map(|claim| claim.open).sum()
    }

    fn cash(&self, group: i32) -> i64 {
        self.solo.world().get::<GroupTable>().cash[group as usize]
    }

    fn next_week(&mut self) {
        self.solo.world_mut().get_mut::<SimClock>().turn += 1;
    }

    /// A company in another currency area, and its currency, of which the exchange has no coin.
    fn company_abroad(&mut self) -> (i32, i32) {
        let (nodes, home) = (self.solo.nodes(), self.solo.currency());
        let foreign = |&node: &i32| node_currency(nodes, node) != home;
        let abroad = (0..nodes.count() as i32).find(foreign).expect("a node");
        let currency = node_currency(nodes, abroad);
        let groups = self.solo.world_mut().get_mut::<GroupTable>();
        let company = groups.add(KIND_COMPANY, abroad, -1, 0, false);
        self.fill_exchange(currency, 0);
        (company, currency)
    }

    /// Next week the exchange has `coins` of the currency.
    fn fill_exchange(&mut self, currency: i32, coins: i64) {
        let bank = self.solo.world_mut().get_mut::<BankState>();
        bank.international_reserve[currency as usize] = coins;
        self.next_week();
    }

    fn receive(&mut self, coins: i64) {
        let (from, to) = (Account::Group(self.buyer), Account::Group(self.group));
        let world = self.solo.world_mut();
        crate::stats::transfer(world, from, to, coins, TransferKind::Transfer);
    }

    fn reloads(&self) {
        let loaded = self.solo.reload();
        assert_eq!(loaded.world_hash(), self.solo.sim.world_hash());
    }
}

fn add_group(solo: &mut Solo) -> i32 {
    let home = solo.home;
    let groups = solo.world_mut().get_mut::<GroupTable>();
    groups.add(KIND_COMPANY, home, -1, 0, false)
}

fn pay(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    pay_estates(ctx, &mut budget);
    budget.put_back(&mut ctx.world);
}

fn recovered(world: &WorldState, creditor: Account) -> i64 {
    let records = world.journal.records().iter();
    let own = records.filter(|entry| entry.payee == creditor);
    let own = own.filter(|entry| entry.kind == TransferKind::EstateRecovery);
    own.map(|entry| entry.amount).sum()
}

#[test]
fn example_6_7_receipts_follow_lien_then_rank() {
    let mut s = Scene::new();
    let cart = s.shelve(9);
    let lot = s.shelve(10);
    assert_ne!(cart, lot);
    let households = s.claim(0, PayRank::Operating, 25);
    let treasury = s.claim(0, PayRank::Operating, 10);
    let bank = s.claim(0, PayRank::Credit, 140);
    let holder = s.claim(0, PayRank::Credit, 40);
    s.pledge(0, lot, 10);
    let all = [households, treasury, bank, holder];

    assert_eq!(s.sell(9, 5), 45);
    s.pay();
    assert_eq!(all.map(|creditor| s.recovered(creditor)), [25, 10, 8, 2]);
    assert_eq!(s.sell(10, 5), 50);
    s.pay();
    assert_eq!(
        [bank, holder].map(|creditor| s.recovered(creditor)),
        [20, 40]
    );
    assert_eq!(s.cash(s.solo.owner), 0);
    assert!(!s.estate().exists(), "nothing is left to sell");
}

#[test]
fn a_lien_takes_only_its_own_units() {
    let mut s = Scene::new();
    let lot = s.shelve(10);
    let taxes = s.claim(0, PayRank::Tax, 100);
    let holder = s.claim(0, PayRank::Credit, 60);
    s.pledge(0, lot, 4);
    s.sell(8, 5);
    s.pay();
    assert_eq!((s.recovered(holder), s.recovered(taxes)), (10, 30));
    assert_eq!(s.estate().batches[0].claims[1].liens[0].units, 2);
}

#[test]
fn a_lien_pays_no_more_than_its_claim() {
    let mut s = Scene::new();
    let lot = s.shelve(10);
    let taxes = s.claim(0, PayRank::Tax, 100);
    let holder = s.claim(0, PayRank::Credit, 12);
    s.pledge(0, lot, 10);
    s.sell(4, 5);
    s.pay();
    assert_eq!((s.recovered(holder), s.recovered(taxes)), (12, 8));
}

#[test]
fn a_sale_inside_a_job_pays_the_estate_too() {
    let buyers = sell_everywhere(1);
    let kinds = [
        Account::Households(0),
        Account::Merchant(0),
        Account::Facility(0),
    ];
    for buyer in kinds {
        assert!(
            buyers.contains(&std::mem::discriminant(&buyer)),
            "{buyer:?}"
        );
    }
}

/// With level 2 far regions trade as flows.
#[test]
fn a_sale_to_a_flow_pays_the_estate_too() {
    assert!(!sell_everywhere(2).is_empty());
}

/// Half the markets are given goods of the estate, pledged whole: a sale that was not told to it
/// would pay its owner instead of the holder of the pledge. The kinds of buyers of eight weeks.
fn sell_everywhere(lod: i32) -> HashSet<Discriminant<Account>> {
    let mut s = Scene::with(|config| config.lod_mode = lod);
    let holder = s.claim(0, PayRank::Credit, i64::MAX / 4);
    let cells = s.solo.world().get::<MarketStore>().cell_count();
    let currency = s.solo.currency();
    let row = s.solo.row;
    for cell in 0..cells {
        let markets = s.solo.world().get::<MarketStore>();
        let (node, good) = (markets.market_for_cell(cell), markets.cell_good[cell]);
        // The other half has none, which makes trade pay.
        if node % 2 == 0 && node_currency(s.solo.nodes(), node) == currency {
            let batch = s.estate().batches[0].week;
            let lot = CargoLot::new(400, None);
            let goods = StoredGoods {
                batch,
                node,
                good,
                lot,
                pledged_to: None,
            };
            store_goods(s.solo.ctx(), row, goods);
        }
    }
    s.pay();
    for key in s.estate().batches[0].lots.clone() {
        s.pledge(0, key, 400);
    }
    let facilities = s.solo.world_mut().get_mut::<FacilityTable>();
    facilities.cash.iter_mut().for_each(|cash| *cash += 10_000);
    let agents = s.solo.world_mut().get_mut::<AgentTable>();
    agents.cash.iter_mut().for_each(|cash| *cash += 10_000);
    let estate = Account::Group(s.group);
    let mut buyers = HashSet::new();
    let mut paid = 0;
    for _ in 0..8 {
        s.solo.sim.step().unwrap();
        paid += recovered(s.solo.world(), holder);
        for sale in s.solo.world().journal.records() {
            if sale.payee == estate && sale.kind == TransferKind::Purchase {
                buyers.insert(std::mem::discriminant(&sale.payer));
            }
            assert!(sale.payer != estate || sale.kind != TransferKind::Transfer);
        }
        let waiting: i64 = s.estate().receipts.iter().map(|receipt| receipt.net).sum();
        assert_eq!(s.cash(s.group), waiting, "every coin has its receipt");
    }
    assert!(paid > 0);
    buyers
}

#[test]
fn an_estate_survives_a_load() {
    let mut s = Scene::new();
    let lot = s.shelve(10);
    let bank = s.claim(0, PayRank::Credit, 90);
    let bearer = s.claim(0, PayRank::Credit, 30);
    s.pledge(0, lot, 6);
    s.batch(0).claims[1].bearers = vec![(bearer, 20), (bank, 10)];
    s.store(5);
    let client = ClientGoods {
        contract: 3,
        owner: Account::Group(s.buyer),
        node: s.solo.home,
        good: GOOD,
        lot: CargoLot::new(2, None),
    };
    let row = s.solo.row;
    estate_mut(s.solo.world_mut(), row).client.push(client);
    s.sell(6, 7);
    let services = &s.solo.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let save = s.solo.sim.save();
    let mut loaded = Simulation::load(db, map, &save).expect("an open estate loads");
    assert_eq!(estate(loaded.world(), row), Some(s.estate()));
    pay(&mut loaded);
    s.pay();
    assert_eq!(estate(loaded.world(), row), Some(s.estate()));
    assert!(s.recovered(bank) > 0);
    assert_eq!(loaded.save(), s.solo.sim.save());
}

#[test]
fn a_surplus_goes_to_the_owner_only_after_every_batch() {
    let mut s = Scene::new();
    let older = s.claim(0, PayRank::Operating, 30);
    s.store(1);
    s.next_week();
    let row = s.solo.row;
    assert_eq!(open_batch(s.solo.ctx(), row), s.group);
    let newer = s.claim(1, PayRank::Credit, 25);
    let lot = s.shelve(5);
    let older_lots = s.estate().batches[0].lots.clone();
    assert!(!older_lots.contains(&lot));
    s.sell(1, 5);
    s.pay();
    assert_eq!((s.open(older), s.open(newer)), (25, 25), "the older lot");
    s.sell(5, 15);
    s.pay();
    let paid = [older, newer].map(|creditor| s.recovered(creditor));
    assert_eq!(paid, [30, 25]);
    assert_eq!(s.cash(s.solo.owner), 25);
}

#[test]
fn a_lien_on_a_spoiled_lot_becomes_an_open_claim() {
    let mut s = Scene::new();
    let lot = s.shelve(10);
    s.shelve(1);
    let holder = s.claim(0, PayRank::Credit, 40);
    s.pledge(0, lot, 10);
    let cell = s.cell;
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    markets.spoil_with_owners(cell, 5);
    s.pay();
    let units = s.solo.world().get::<MarketStore>().lot_units(cell, lot.1);
    assert_eq!(s.estate().batches[0].claims[0].liens[0].units, units);
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    let left = markets.lot_units(cell, lot.1);
    markets.withdraw_owned(cell, Account::Group(s.group), left);
    s.pay();
    let claim = &s.estate().batches[0].claims[0];
    assert_eq!((claim.liens.len(), claim.open), (0, 40));
    assert_eq!(s.open(holder), 40);
}

#[test]
fn storage_owed_moves_with_the_lots_and_is_capped_by_proceeds() {
    let mut s = Scene::with(|config| config.market_storage_permille_per_week = 100);
    let (row, cell) = (s.solo.row, s.cell);
    let claimant = s.claim(0, PayRank::Wage, 100);
    let market = s.solo.world().get::<MarketStore>().market_for_cell(cell);
    let groups = s.solo.world_mut().get_mut::<GroupTable>();
    let known = (0..groups.count())
        .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == market);
    let operator = match known {
        Some(group) => group as i32,
        None => groups.add(KIND_WHOLESALER, market, -1, 0, false),
    };
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    markets.price[cell] = 40;
    let (merchant, estate) = (Account::Merchant(row), Account::Group(s.group));
    markets.consign_owned_at(cell, merchant, 3, None, None);
    let operator_of = |_, _| Some(Account::Group(operator));
    markets.assess_storage_week(TURN, operator_of).unwrap();
    assert_eq!(markets.storage_owed(cell, merchant), 12);
    take_shelf_lots(s.solo.ctx(), row);
    let markets = s.solo.world().get::<MarketStore>();
    assert_eq!(markets.storage_owed(cell, merchant), 0);
    assert_eq!(markets.storage_owed(cell, estate), 12);
    let before = s.cash(operator);
    s.sell(1, 10);
    s.pay();
    let got = s.cash(operator) - before;
    assert_eq!((got, s.recovered(claimant)), (10, 0));
}

#[test]
fn goods_without_a_shelf_wait_and_are_counted() {
    let mut s = Scene::new();
    let cell = s.cell;
    s.store(7);
    let counted = |s: &Scene| {
        let totals = market_inventory(s.solo.world(), s.solo.nodes());
        totals[&(s.group, s.solo.currency())].known_units
    };
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    let filler = markets.consign_room(cell) - 2;
    let other = Account::Group(s.buyer);
    markets.consign_owned_at(cell, other, filler, None, None);
    s.pay();
    let on_shelf = |s: &Scene| {
        let markets = s.solo.world().get::<MarketStore>();
        markets.owned_by(cell, Account::Group(s.group))
    };
    let stored = |s: &Scene| {
        s.estate()
            .stored
            .iter()
            .map(|held| held.lot.units)
            .sum::<i32>()
    };
    assert_eq!((stored(&s), on_shelf(&s), counted(&s)), (5, 2, 7));
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    markets.withdraw_owned(cell, other, filler);
    s.pay();
    assert_eq!((stored(&s), on_shelf(&s), counted(&s)), (0, 7, 7));
    let totals = market_inventory(s.solo.world(), s.solo.nodes());
    let cost = totals[&(s.group, s.solo.currency())].legal_cost;
    assert_eq!(cost, 21, "no cost is lost on the way");
}

#[test]
fn an_empty_estate_ends_and_is_used_again() {
    let mut s = Scene::new();
    let row = s.solo.row;
    let creditor = s.claim(0, PayRank::Wage, 100);
    s.shelve(2);
    s.sell(2, 5);
    s.pay();
    assert_eq!(s.recovered(creditor), 10);
    assert!(!s.estate().exists());
    let groups = s.solo.world().get::<GroupTable>().count();
    s.next_week();
    assert_eq!(open_batch(s.solo.ctx(), row), s.group);
    assert_eq!(s.solo.world().get::<GroupTable>().count(), groups);
    assert!(s.estate().batches[0].claims.is_empty(), "old claims ended");
}

#[test]
fn an_estate_borrows_nothing_and_signs_nothing() {
    let s = Scene::new();
    let groups = s.solo.world().get::<GroupTable>();
    assert_eq!(groups.kind[s.group as usize], KIND_MERCHANT_ESTATE);
    assert!(groups.blocks_new_business(s.group));
}

#[test]
fn a_recovery_is_shared_as_the_loss_was() {
    let mut s = Scene::new();
    s.claim(0, PayRank::Credit, 100);
    let bearers = [add_group(&mut s.solo), add_group(&mut s.solo)].map(Account::Group);
    s.batch(0).claims[0].bearers = vec![(bearers[0], 60), (bearers[1], 40)];
    s.shelve(2);
    s.sell(2, 5);
    s.pay();
    assert_eq!(bearers.map(|bearer| s.recovered(bearer)), [6, 4]);
}

/// The bearer at home gets its half at once and no more; the other half waits for the exchange.
#[test]
fn a_bearer_abroad_keeps_what_it_is_owed() {
    let mut s = Scene::new();
    let (abroad, currency) = s.company_abroad();
    let bearers = [abroad, add_group(&mut s.solo)].map(Account::Group);
    let owed = |s: &Scene| s.estate().batches[0].claims[0].bearers.clone();
    s.claim(0, PayRank::Credit, 100);
    s.batch(0).claims[0].bearers = bearers.map(|bearer| (bearer, 50)).to_vec();
    s.receive(200);
    s.pay();
    s.reloads();
    for _ in 0..2 {
        assert_eq!(bearers.map(|bearer| s.recovered(bearer)), [0, 50]);
        assert_eq!(owed(&s), [(bearers[0], 50)]);
        s.next_week();
        s.pay();
    }
    s.fill_exchange(currency, 100_000);
    s.pay();
    let rates = s.solo.world().get::<CurrencyState>();
    let half = rates.convert(50, s.solo.currency() as usize, currency as usize);
    assert_eq!(bearers.map(|bearer| s.recovered(bearer)), [half, 50]);
}

/// The same for a pledged lot, whose units wait with the price.
#[test]
fn a_bearer_abroad_keeps_its_part_of_a_lien() {
    let mut s = Scene::new();
    let (abroad, currency) = s.company_abroad();
    let bearers = [abroad, add_group(&mut s.solo)].map(Account::Group);
    let lot = s.shelve(10);
    s.claim(0, PayRank::Credit, 100);
    s.pledge(0, lot, 10);
    s.batch(0).claims[0].bearers = bearers.map(|bearer| (bearer, 50)).to_vec();
    s.sell(10, 20);
    for _ in 0..3 {
        s.pay();
        assert_eq!(bearers.map(|bearer| s.recovered(bearer)), [0, 50]);
        s.next_week();
    }
    s.fill_exchange(currency, 100_000);
    s.pay();
    assert_eq!(s.recovered(bearers[1]), 50);
    assert!(s.recovered(bearers[0]) > 0 && !s.estate().exists());
}

/// An heir that bore a part of the loss itself has one place among the bearers.
#[test]
fn an_heir_among_the_bearers_keeps_one_place() {
    let mut s = Scene::new();
    s.claim(0, PayRank::Credit, 100);
    let [first, second, third] = [(); 3].map(|()| Account::Group(add_group(&mut s.solo)));
    s.batch(0).claims[0].bearers = vec![(first, 30), (second, 50), (third, 20)];
    pass_estate_rights(s.solo.world_mut(), third, first);
    let bearers = &s.estate().batches[0].claims[0].bearers;
    assert_eq!(bearers, &[(first, 50), (second, 50)]);
    s.reloads();
}

/// A creditor abroad is paid in its own coins; while the exchange has none the coins wait, and no
/// junior claim takes them.
#[test]
fn a_foreign_claim_waits_for_the_exchange() {
    let mut s = Scene::new();
    let (senior, currency) = s.company_abroad();
    let claim = EstateClaim::new(PayRank::Tax, Account::Group(senior), (1_000, currency));
    s.batch(0).claims.push(claim);
    let junior = s.claim(0, PayRank::Credit, 50);
    s.shelve(10);
    s.sell(10, 20);
    s.pay();
    assert_eq!((s.cash(s.group), s.cash(senior)), (200, 0));
    assert_eq!(s.recovered(junior), 0);
    assert!(s.estate().exists(), "its coins wait");

    s.fill_exchange(currency, 100_000);
    s.pay();
    assert!(s.cash(senior) > 0);
    assert_eq!(s.open(Account::Group(senior)), 0, "the estate has ended");
    assert_eq!(s.recovered(junior), 0);
    assert!(s.cash(s.group) <= 2, "only what buys no coin is left");
    assert!(!s.estate().exists());
}

/// Coins that come after the last sale wait for the exchange as those of a sale do.
#[test]
fn an_estate_stays_while_its_coins_wait_for_the_exchange() {
    for to_owner in [false, true] {
        let mut s = Scene::new();
        let (company, currency) = s.company_abroad();
        if to_owner {
            s.batch(0).owner = company;
        } else {
            let claim = (1_000, currency);
            let claim = EstateClaim::new(PayRank::Credit, Account::Group(company), claim);
            s.batch(0).claims.push(claim);
        }
        s.receive(200);
        for _ in 0..3 {
            s.next_week();
            s.pay();
            assert_eq!((s.cash(s.group), s.cash(company)), (200, 0));
            assert!(s.estate().exists());
        }
        s.reloads();
        s.fill_exchange(currency, 100_000);
        s.pay();
        assert!(s.cash(company) > 0 && s.cash(s.group) <= 2);
        assert!(!s.estate().exists(), "only what buys no coin is left");
    }
}

/// What a pledged lot brought waits with its units; the free units and other liens are paid.
#[test]
fn a_foreign_lien_keeps_its_price_while_the_exchange_is_empty() {
    let mut s = Scene::new();
    let (lender, currency) = s.company_abroad();
    let lot = s.shelve(12);
    let senior = s.claim(0, PayRank::Operating, 1_000);
    let lender = Account::Group(lender);
    let claim = EstateClaim::new(PayRank::Credit, lender, (100_000, currency));
    s.batch(0).claims.push(claim);
    s.pledge(0, lot, 6);
    let bank = s.claim(0, PayRank::Credit, 1_000);
    s.pledge(0, lot, 4);
    let lien = |s: &Scene| -> Vec<i32> {
        let claims = s.estate().batches[0].claims.iter();
        let liens = claims.flat_map(|claim| &claim.liens);
        liens.map(|lien| lien.units).collect()
    };

    // Two free units, four of the lender abroad.
    s.sell(6, 20);
    s.pay();
    assert_eq!([senior, lender].map(|who| s.recovered(who)), [40, 0]);
    assert_eq!((s.cash(s.group), lien(&s)), (80, vec![6, 4]));
    s.reloads();
    // Its last two, and three of the bank at home, which waits for no exchange.
    s.next_week();
    s.sell(5, 20);
    s.pay();
    assert_eq!([senior, lender].map(|who| s.recovered(who)), [40, 0]);
    assert_eq!((s.recovered(bank), s.cash(s.group)), (60, 120));
    assert_eq!(lien(&s), [6, 1]);
    s.reloads();

    s.fill_exchange(currency, 100_000);
    s.pay();
    assert!(s.recovered(lender) > 0);
    assert_eq!((s.recovered(bank), lien(&s)), (60, vec![1]));
    let rest = s.recovered(senior) - 40 + s.cash(s.group);
    assert!(rest <= 4, "only what buys no coin abroad goes on: {rest}");
}

/// Coins the exchange pays out in part leave the rest of the price with the lien.
#[test]
fn a_foreign_lien_is_paid_in_parts() {
    let mut s = Scene::new();
    let (lender, currency) = s.company_abroad();
    let lot = s.shelve(10);
    let senior = s.claim(0, PayRank::Operating, 1_000);
    let claim = EstateClaim::new(PayRank::Credit, Account::Group(lender), (100_000, currency));
    s.batch(0).claims.push(claim);
    s.pledge(0, lot, 10);
    s.fill_exchange(currency, 5);
    s.sell(10, 20);
    s.pay();
    let first = s.cash(lender);
    assert!((1..=5).contains(&first));
    assert_eq!(s.recovered(senior), 0);
    s.reloads();
    s.fill_exchange(currency, 100_000);
    s.pay();
    assert!(s.cash(lender) > first);
    assert!(s.recovered(senior) + s.cash(s.group) <= 4);
}

/// The debt was made in the row's currency; its creditor uses another one.
#[test]
fn a_creditor_abroad_is_paid_in_its_own_coins() {
    let mut s = Scene::new();
    let (creditor, currency) = s.company_abroad();
    let claim = EstateClaim::new(
        PayRank::Client,
        Account::Group(creditor),
        (40, s.solo.currency()),
    );
    s.batch(0).claims.push(claim);
    let junior = s.claim(0, PayRank::Credit, 1_000);
    s.shelve(10);
    s.sell(10, 20);
    s.pay();
    assert_eq!((s.cash(s.group), s.cash(creditor)), (200, 0));

    s.fill_exchange(currency, 100_000);
    s.pay();
    let rates = s.solo.world().get::<CurrencyState>();
    let due = rates.convert(40, s.solo.currency() as usize, currency as usize);
    assert_eq!(s.cash(creditor), due);
    assert_eq!(s.open(Account::Group(creditor)), 0);
    let rest = s.recovered(junior);
    assert!((150..160).contains(&rest), "40 and the fee: {rest}");
}

/// One coin of the estate buys three abroad: the last one pays for the one or two still missing.
#[test]
fn a_dear_coin_pays_the_last_coins_of_a_claim() {
    let mut s = Scene::new();
    let (senior, currency) = s.company_abroad();
    let home = s.solo.currency();
    let rates = &mut s.solo.world_mut().get_mut::<CurrencyState>().exchange_rate;
    rates[home as usize] = Fx::from_int(3);
    rates[currency as usize] = Fx::ONE;
    let claim = EstateClaim::new(PayRank::Tax, Account::Group(senior), (100, currency));
    s.batch(0).claims.push(claim);
    let junior = s.claim(0, PayRank::Credit, 50);
    s.shelve(10);
    s.sell(10, 6);
    s.fill_exchange(currency, 100_000);
    s.pay();
    assert_eq!(s.cash(senior), 100);
    // 34 coins and the fee.
    assert!((20..=26).contains(&s.recovered(junior)));
    assert!(!s.estate().exists());
}

/// The estate of another row at the same place, with an open claim of `creditor`.
fn neighbour(s: &mut Scene, row: i32, creditor: Account, open: i64) -> i32 {
    let (home, currency) = (s.solo.home, s.solo.currency());
    s.solo.world_mut().get_mut::<AgentTable>().home[row as usize] = home;
    let group = open_batch(s.solo.ctx(), row);
    let claim = EstateClaim::new(PayRank::Operating, creditor, (open, currency));
    inherit_claims(s.solo.world_mut(), row, vec![claim]);
    group
}

fn exists(s: &Scene, row: i32) -> bool {
    estate(s.solo.world(), row).is_some_and(MerchantEstate::exists)
}

/// It has nothing itself, but another estate still sells goods whose price it gets.
#[test]
fn an_estate_waits_for_what_another_may_pay_it() {
    let mut s = Scene::new();
    let last = add_group(&mut s.solo);
    let heir = neighbour(&mut s, 1, Account::Group(last), 30);
    let through = neighbour(&mut s, 2, Account::Group(heir), 100);
    let claim = EstateClaim::new(
        PayRank::Tax,
        Account::Group(through),
        (25, s.solo.currency()),
    );
    s.batch(0).claims.push(claim);
    s.shelve(5);
    for _ in 0..3 {
        s.next_week();
        s.pay();
        assert!(exists(&s, 1) && exists(&s, 2));
    }
    s.reloads();
    s.sell(5, 5);
    for _ in 0..3 {
        s.pay();
        s.next_week();
    }
    assert_eq!(s.cash(last), 25);
    assert_eq!((s.cash(heir), s.cash(through)), (0, 0));
    for row in [s.solo.row, 1, 2] {
        assert!(!exists(&s, row), "{row}");
    }
}

/// Each owes the other more than there is: both end once neither has anything to pay.
#[test]
fn two_estates_that_owe_each_other_both_end() {
    let mut s = Scene::new();
    let own = Account::Group(s.group);
    let other = neighbour(&mut s, 1, own, 1_000);
    let claim = EstateClaim::new(
        PayRank::Operating,
        Account::Group(other),
        (60, s.solo.currency()),
    );
    s.batch(0).claims.push(claim);
    s.shelve(5);
    s.next_week();
    s.pay();
    assert!(exists(&s, s.solo.row) && exists(&s, 1));
    s.sell(5, 5);
    let mut weeks = 0;
    while exists(&s, s.solo.row) || exists(&s, 1) {
        s.next_week();
        s.pay();
        weeks += 1;
        assert!(weeks < 20, "{:?}", s.estate());
    }
    // The coins went to and fro until the first owed nothing more; the rest is its owner's.
    assert_eq!((s.cash(s.group), s.cash(other)), (0, 0));
    assert_eq!(s.cash(s.solo.owner), 25);
}

/// A save no engine wrote is refused when it is loaded.
#[test]
fn a_damaged_estate_is_refused() {
    let mut s = Scene::new();
    let lot = s.shelve(10);
    let creditor = s.claim(0, PayRank::Credit, 100);
    s.pledge(0, lot, 10);
    let bearer = Account::Group(add_group(&mut s.solo));
    s.batch(0).claims[0].bearers = vec![(creditor, 60), (bearer, 40)];
    let of = |(cell, sequence): LotKey| Receipt {
        sold: Sold::Lot { cell, sequence },
        units: 1,
        value: 5,
        net: 5,
    };
    let row = s.solo.row;
    estate_mut(s.solo.world_mut(), row).receipts = vec![of(lot)];
    assert!(s.solo.loads());
    let sound = s.estate().clone();
    let gone = (lot.0, lot.1 + 1);
    type Damage<'a> = (&'a str, &'a dyn Fn(&mut MerchantEstate));
    let damages: [Damage; 7] = [
        ("a receipt of no lot", &|own| own.receipts.push(of(gone))),
        ("a lien on no lot", &|own| {
            own.batches[0].claims[0].liens[0].sequence = gone.1;
        }),
        ("a lien on no cell", &|own| {
            own.batches[0].claims[0].liens[0].cell = i32::MAX;
        }),
        ("a bearer twice", &|own| {
            own.batches[0].claims[0].bearers = vec![(creditor, 60), (creditor, 40)];
        }),
        ("bearers owed too little", &|own| {
            own.batches[0].claims[0].bearers[0].1 -= 1;
        }),
        ("a bearer owed nothing", &|own| {
            own.batches[0].claims[0].bearers = vec![(creditor, 100), (bearer, 0)];
        }),
        ("a bearer in debt", &|own| {
            own.batches[0].claims[0].bearers = vec![(creditor, 101), (bearer, -1)];
        }),
    ];
    for (name, damage) in damages {
        let own = estate_mut(s.solo.world_mut(), row);
        *own = sound.clone();
        damage(own);
        assert!(!s.solo.loads(), "{name}");
    }
}

/// No sale before the estate may take units a lender has a lien on.
#[test]
fn a_claim_comes_with_all_units_pledged_to_it() {
    let filled = |units: i32, next: u64| {
        let mut s = Scene::new();
        let (cell, sequence) = s.shelve(10);
        let creditor = Account::Group(add_group(&mut s.solo));
        let mut claim = EstateClaim::new(PayRank::Credit, creditor, (100, s.solo.currency()));
        claim.liens.push(Lien {
            cell,
            sequence: sequence + next,
            units,
        });
        let row = s.solo.row;
        let fill = || fill_batch(s.solo.ctx(), row, vec![claim], vec![]);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(fill)).is_ok()
    };
    assert!(filled(10, 0));
    assert!(!filled(11, 0), "a part is gone");
    assert!(!filled(5, 1), "the lot is gone");
}

/// The price of a pledged lot waits only as far as its claim needs it, over all its sales.
#[test]
fn a_lien_that_waits_holds_back_no_more_than_its_claim() {
    let mut s = Scene::new();
    let (abroad, currency) = s.company_abroad();
    let senior = Account::Group(abroad);
    let lot = s.shelve(10);
    let home = s.solo.currency();
    let mut claim = EstateClaim::new(PayRank::Credit, senior, (100, home));
    claim.liens.push(Lien {
        cell: lot.0,
        sequence: lot.1,
        units: 10,
    });
    s.batch(0).claims.push(claim);
    let junior = s.claim(0, PayRank::Capital, 1_000);
    let fee = s.solo.sim.context().services.database.config.exchange_fee;
    let cost = 100 + fee.mul_int(100);
    s.sell(2, 30);
    s.pay();
    assert_eq!((s.recovered(senior), s.recovered(junior)), (0, 0));
    s.sell(3, 30);
    s.pay();
    s.reloads();
    let first = s.recovered(junior);
    assert!((150 - cost - 2..=150 - cost).contains(&first), "{first}");
    s.next_week();
    s.sell(5, 30);
    s.pay();
    assert_eq!(s.recovered(junior), first + 150);
    s.fill_exchange(currency, 100_000);
    s.pay();
    assert_eq!(s.open(senior), 0);
    let left = s.cash(s.group);
    assert!(left <= 2, "{left}");
}

use crate::agents::land::LandState;
use crate::agents::merchants::exits::liquidation::settle_bankruptcy;
use crate::agents::plots::{plot_closed, plot_for, take_plot};

#[test]
fn a_bankrupt_merchants_estate_waits_for_its_plot() {
    let mut solo = Solo::new(0);
    let (row, node, owner) = (solo.row, solo.home, solo.debtor());
    let n = node as usize;
    let world = solo.world_mut();
    let land = world.get_mut::<LandState>();
    land.used[n] = land.used[n].max(1);
    land.plots[n] = land.used[n] + land.player_plots[n];
    plot_closed(world, node, owner, -1);

    settle_bankruptcy(solo.ctx(), row, false);
    let own = estate(solo.world(), row).expect("the plot alone opens an estate");
    let group = own.group;
    assert!(own.batches[0].lots.is_empty());
    assert_eq!(own.batches[0].plots, [-1]);
    assert_eq!(
        solo.world().get::<LandState>().closed[0].owner,
        Account::Group(group)
    );

    pay(&mut solo.sim);
    assert!(estate(solo.world(), row).unwrap().exists());

    let buyer = add_group(&mut solo);
    solo.world_mut().get_mut::<GroupTable>().cash[buyer as usize] = 1_000_000_000;
    let buyer = Account::Group(buyer);
    let config = &solo.sim.context().services.database.config;
    let plot = plot_for(solo.world(), (solo.nodes(), config), node, buyer)
        .expect("the estate's plot is offered");
    let price = plot.cost();
    assert!(price > 5);

    let junior = Account::Group(add_group(&mut solo));
    let senior = Account::Group(add_group(&mut solo));
    let later = Account::Group(add_group(&mut solo));
    let currency = solo.currency();
    let batch = &mut estate_mut(solo.world_mut(), row).batches[0];
    batch.claims.extend([
        EstateClaim::new(PayRank::Credit, junior, (price, currency)),
        EstateClaim::new(PayRank::Wage, senior, (5, currency)),
    ]);
    solo.world_mut().get_mut::<SimClock>().turn += 1;
    assert_eq!(open_batch(solo.ctx(), row), group);
    let later_batch = estate_mut(solo.world_mut(), row)
        .batches
        .last_mut()
        .unwrap();
    later_batch
        .claims
        .push(EstateClaim::new(PayRank::Wage, later, (price, currency)));

    let ctx = solo.ctx();
    let place = (ctx.services.get(), &ctx.services.database.config);
    assert_eq!(
        take_plot(
            &mut ctx.world,
            place,
            plot,
            node,
            buyer,
            TransferKind::Construction
        ),
        Some(price)
    );
    pay(&mut solo.sim);
    assert_eq!(
        [senior, junior, later].map(|creditor| recovered(solo.world(), creditor)),
        [5, price - 5, 0]
    );
    assert!(!estate(solo.world(), row).unwrap().exists());
    assert!(solo.world().get::<LandState>().closed.is_empty());
}
