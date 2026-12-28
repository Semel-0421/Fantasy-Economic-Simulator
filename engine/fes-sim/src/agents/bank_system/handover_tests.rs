//! What passes with a facility that changes hands (orders S2-C and 1b): its shelf lots, what it
//! owes for their storage, and the taxpayer of its postings.
use super::auction_title_tests::{flying_request, pledged_bill, Rig};
use super::*;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::intermediation::tax::{
    TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::intermediation::{GroupMetadata, TaxRegime};
use crate::agents::money_ledger::family_at;
use crate::agents::order_system::OrderSystem;
use crate::agents::production::bankruptcy::{go_bankrupt, FacilityBankrupt};
use crate::agents::requests::settle::land_flights;
use crate::agents::{BillRoom, ContractTable, NpcLoanTable, OrderTable};
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::{HouseholdCash, MarketStore};
use crate::pipeline::System;
use crate::stats::{Lane, TitleChange};
use crate::world::node_currency;
use crate::{SimClock, Simulation};

pub(super) const DEBT: i64 = 7;

/// How a facility stands when it goes bankrupt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Failing {
    Player,
    Borrower,
    Independent,
    /// Its group cannot fill its cash.
    Poor,
    Groupless,
}

pub(super) const FAILING: [Failing; 5] = [
    Failing::Player,
    Failing::Borrower,
    Failing::Independent,
    Failing::Poor,
    Failing::Groupless,
];

impl Rig {
    pub(super) fn with_storage_fee() -> Self {
        Self::with(|db| db.config.market_storage_permille_per_week = 7)
    }

    /// The facility back in private hands and without cash.
    pub(super) fn failing(mut self, how: Failing) -> Self {
        let f = self.f;
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<AuctionTable>().remove_row_swap_back(0);
        fail(world, f, how);
        self
    }

    pub(super) fn owe_storage(&mut self) {
        let (cell, seller) = (self.cell, self.seller());
        let world = &mut self.sim.context_mut().world;
        let market = world.get::<MarketStore>().market_for_cell(cell);
        let operator = world.get::<GroupTable>().market_operator(market).unwrap();
        let markets = world.get_mut::<MarketStore>();
        markets.owe_storage(cell, seller, operator, DEBT);
    }

    pub(super) fn storage_owed(&self) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.storage_owed(self.cell, self.seller())
    }

    pub(super) fn storage_written_off(&self) -> i64 {
        let accruals = self.sim.world().journal.accruals().iter();
        accruals
            .filter(|row| row.payee == self.seller() && row.kind == TransferKind::WriteOff)
            .map(|row| row.amount)
            .sum()
    }

    fn own_lots(&self) -> Vec<LotFill> {
        let lots = self.shelf().into_iter().map(|(_, lot)| lot);
        lots.filter(|lot| lot.owner == self.seller()).collect()
    }

    fn clear_shelf(&mut self) {
        let seller = self.seller();
        for (cell, lot) in self.shelf() {
            if lot.owner == seller {
                self.markets().withdraw_owned(cell, seller, lot.units);
            }
        }
    }

    pub(super) fn reload(&mut self) {
        let saved = self.sim.save();
        let ctx = self.sim.context();
        let db = (*ctx.services.database).clone();
        self.sim = Simulation::load(db, super::auction_title_tests::map(), &saved).unwrap();
        assert_eq!(self.sim.save(), saved);
    }

    pub(super) fn order_week(&mut self) {
        OrderSystem.execute(self.sim.context_mut()).unwrap();
    }
}

fn fail(world: &mut WorldState, f: usize, how: Failing) {
    let facilities = world.get_mut::<FacilityTable>();
    facilities.owner[f] = match how {
        Failing::Player => OWNER_PLAYER,
        _ => OWNER_NPC,
    };
    facilities.cash[f] = -1_000_000;
    facilities.negative_cash_weeks[f] = 1_000;
    let group = facilities.group[f] as usize;
    let fund_group = |world: &mut WorldState, cash| {
        world.get_mut::<GroupTable>().cash[group] = cash;
    };
    match how {
        Failing::Player => {}
        Failing::Borrower => {
            let loans = world.get_mut::<NpcLoanTable>();
            loans.add(f as i32, 0, 1_000, 1);
        }
        Failing::Independent => fund_group(world, 10_000_000),
        Failing::Poor => fund_group(world, 1_000_000),
        Failing::Groupless => facilities.group[f] = -1,
    }
}

#[test]
fn a_storage_debt_stays_with_the_lots_at_the_sale() {
    let mut rig = Rig::with_storage_fee();
    rig.owe_storage();
    rig.close_due();
    assert!(rig.sold());
    assert_eq!((rig.storage_owed(), rig.storage_written_off()), (DEBT, 0));
    rig.reload();
    assert_eq!(rig.storage_owed(), DEBT);
}

#[test]
fn a_storage_debt_stays_with_the_lots_at_a_bankruptcy() {
    for how in FAILING {
        let mut rig = Rig::with_storage_fee().failing(how);
        rig.owe_storage();
        let (f, stock) = (rig.f, rig.stock());

        go_bankrupt(rig.sim.context_mut(), f);

        let world = rig.sim.world();
        let bank_held = world.get::<FacilityTable>().owner[f] == OWNER_BANK;
        assert_eq!(bank_held, how != Failing::Independent, "{how:?}");
        assert_eq!(world.get::<FacilityTable>().negative_cash_weeks[f], 0);
        // A player's lots go back into the warehouse, and the debt ends with the last of them.
        let (left, owed, ended) = match how {
            Failing::Player => (0, 0, DEBT),
            _ => (stock, DEBT, 0),
        };
        assert_eq!(rig.stock(), left, "{how:?}");
        let debt = (rig.storage_owed(), rig.storage_written_off());
        assert_eq!(debt, (owed, ended), "{how:?}");
        rig.reload();
        assert_eq!(rig.storage_owed(), owed);
    }
}

/// Order S2-C, A.7: the way of a player's bankrupt facility, with the proceeds to its old group.
#[test]
fn a_bankrupt_facility_nobody_refills_is_auctioned_and_pays_its_old_group() {
    for how in [Failing::Poor, Failing::Groupless] {
        let mut rig = Rig::new().failing(how);
        let f = rig.f;
        let coins = rig.coins();
        let group = rig.sim.world().get::<FacilityTable>().group[f];

        go_bankrupt(rig.sim.context_mut(), f);

        assert_eq!(rig.coins(), coins, "{how:?}");
        rig.sim.context_mut().dispatch_events().unwrap();
        let events = rig.sim.context().events.turn_log().iter();
        let failed: Vec<_> = events
            .filter_map(|e| (**e).as_any().downcast_ref::<FacilityBankrupt>())
            .collect();
        assert_eq!(failed.len(), 1);
        assert!(!failed[0].was_player_owned && failed[0].warehouse_claim_until == -1);
        let world = rig.sim.world();
        let facilities = world.get::<FacilityTable>();
        assert_eq!(
            (facilities.owner[f], facilities.group[f]),
            (OWNER_BANK, group)
        );
        assert_eq!(
            (facilities.cash[f], facilities.repurposable[f]),
            (-1_000_000, 0)
        );
        let auctions = world.get::<AuctionTable>();
        assert_eq!(auctions.facility, [f as i32]);
        assert_eq!(auctions.for_player_loan, [0]);
        rig.reload();

        let family = rig.family;
        let turn = rig.sim.turn();
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<GroupTable>().cash[family] = 10_000_000;
        world.get_mut::<FacilityTable>().cash[f] = 0;
        let auctions = world.get_mut::<AuctionTable>();
        (auctions.closes_turn[0], auctions.reserve_price[0]) = (turn, 500);
        let coins = rig.coins();
        let purse = |rig: &Rig| match how {
            Failing::Poor => rig.sim.world().get::<GroupTable>().cash[group as usize],
            _ => rig.sim.world().get::<BankState>().reserve[0],
        };
        let before = purse(&rig);
        rig.close_due();
        assert!(rig.sold(), "{how:?}");
        assert_eq!(rig.coins(), coins);
        assert_eq!(purse(&rig), before + 500, "{how:?}");
    }
}

#[test]
fn a_storage_debt_without_a_lot_is_written_off_at_a_bankruptcy() {
    for how in FAILING {
        let mut rig = Rig::with_storage_fee().failing(how);
        rig.owe_storage();
        rig.clear_shelf();
        let f = rig.f;

        go_bankrupt(rig.sim.context_mut(), f);

        assert_eq!(
            (rig.storage_owed(), rig.storage_written_off()),
            (0, DEBT),
            "{how:?}"
        );
    }
}

#[test]
fn a_bill_and_a_flight_hold_a_bankruptcy() {
    for how in FAILING {
        let mut rig = Rig::new().failing(how);
        let f = rig.f;
        let held = |rig: &mut Rig| {
            let opening = rig.sim.world().hash();
            go_bankrupt(rig.sim.context_mut(), f);
            assert_eq!(rig.sim.world().hash(), opening, "{how:?}");
        };
        let bill = pledged_bill(&mut rig);
        held(&mut rig);
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<BillRoom>().secured.clear();
        rig.markets().release_pledge(bill);

        flying_request(&mut rig);
        held(&mut rig);
        land_flights(&mut rig.sim.context_mut().world, 9);

        go_bankrupt(rig.sim.context_mut(), f);
        let facilities = rig.sim.world().get::<FacilityTable>();
        assert_eq!(facilities.negative_cash_weeks[f], 0, "{how:?}");
    }
}

#[test]
fn a_new_group_takes_the_lots_at_their_book_cost() {
    let mut rig = Rig::new();
    let (cell, seller) = (rig.cell, rig.seller());
    let former = rig.sim.world().get::<FacilityTable>().group[rig.f];
    rig.clear_shelf();
    let known = InventoryBasis {
        book: 12,
        group: Some((former, 30)),
        tax: None,
    };
    for basis in [
        known.with_tax(former, 5),
        InventoryBasis::tax_only(former, 99),
    ] {
        assert!(rig
            .markets()
            .consign_owned_with_basis(cell, seller, 2, basis));
    }

    rig.close_due();

    assert!(rig.sold());
    let handed: Vec<_> = rig.own_lots().iter().map(|lot| lot.basis).collect();
    let at = |book| {
        Some(InventoryBasis {
            book,
            ..InventoryBasis::FREE
        })
    };
    assert_eq!(handed, [at(12), at(0)]);
}

#[test]
fn the_old_group_keeps_its_own_cost_lines_when_it_buys_back() {
    let mut rig = Rig::new();
    let (f, cell, seller, family) = (rig.f, rig.cell, rig.seller(), rig.family as i32);
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[f] = family;
    let basis = InventoryBasis::tax_only(family, 99);
    assert!(rig
        .markets()
        .consign_owned_with_basis(cell, seller, 2, basis));
    let shelf = rig.shelf();
    rig.close_due();
    assert!(rig.sold());
    assert_eq!(rig.shelf(), shelf);
}

#[test]
fn the_player_starts_afresh_with_a_won_facility() {
    for (cash, settled) in [(900, 900), (0, 0), (-40, 0)] {
        let mut rig = Rig::new();
        let (f, bid) = (rig.f, 8);
        let coins = bid + settled - cash;
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<PlayerState>().coins.fill(coins);
        world.get_mut::<AuctionTable>().player_bid[0] = bid;
        let facilities = world.get_mut::<FacilityTable>();
        (facilities.cash[f], facilities.negative_cash_weeks[f]) = (cash, 3);
        let rows = world.get::<FacilityTable>().count();
        let taxes = world.get_mut::<IncomeTaxState>();
        taxes.facility_start.resize(rows, 0);
        taxes.facility_dividends.resize(rows, 0);
        (taxes.facility_start[f], taxes.facility_dividends[f]) = (100, 25);

        let (before, first) = (rig.coins(), rig.sim.world().journal.records().len());

        rig.close_due();

        assert_eq!(rig.coins(), before);
        let ctx = rig.sim.context();
        let (world, nodes) = (&ctx.world, ctx.services.get::<NodeTable>());
        let facilities = world.get::<FacilityTable>();
        assert_eq!(facilities.owner[f], OWNER_PLAYER);
        assert_eq!(facilities.cash[f], settled);
        assert_eq!(facilities.negative_cash_weeks[f], 0);
        let profit = world.get::<IncomeTaxState>().facility_profit(f, settled);
        assert_eq!(profit, 0);
        let continent = nodes.continent[facilities.node[f] as usize];
        assert_eq!(world.get::<PlayerState>().coins[continent as usize], 0);
        let into = world.journal.records()[first..]
            .iter()
            .filter(|row| row.payee == Account::Facility(f as i32) && row.amount > 0);
        let rows: Vec<_> = into.map(|row| (row.payer, row.amount, row.kind)).collect();
        let arrears = (Account::Player(continent), -cash, TransferKind::Transfer);
        assert_eq!(rows, if cash < 0 { vec![arrears] } else { vec![] });
    }
}

#[test]
fn an_order_collects_its_reserved_lot_after_the_sale_and_a_load() {
    let mut rig = Rig::with(|db| db.config.order_lead_weeks = 0);
    let (f, cell, seller) = (rig.f, rig.cell, rig.seller());
    let node = rig.sim.world().get::<FacilityTable>().node[f];
    let units: i32 = {
        let shelf = rig.shelf().into_iter();
        shelf
            .filter(|&(at, _)| at == cell)
            .map(|(_, lot)| lot.units)
            .sum()
    };
    let (placed, stock) = (rig.sim.context().turn(), rig.stock());
    let world = &mut rig.sim.context_mut().world;
    let purse = world.household_account_node(node) as usize;
    world.get_mut::<HouseholdCash>().cash[purse] += 1_000_000;
    let orders = world.get_mut::<OrderTable>();
    let others = orders.count();
    orders.add(-1, node, cell as i32, units, placed, 0);
    rig.order_week();
    let ready = &rig.sim.world().get::<OrderTable>().ready_turn;
    assert_eq!(ready[others], placed, "the order holds its lots");

    rig.close_due();
    assert!(rig.sold());
    rig.reload();
    let cash = rig.sim.world().get::<FacilityTable>().cash[f];
    rig.order_week();

    let world = rig.sim.world();
    assert_eq!(world.get::<OrderTable>().count(), others);
    assert_eq!(rig.stock(), 0);
    let goods = world.journal.goods().iter();
    let sold = goods.filter(|sale| sale.seller == seller);
    assert_eq!(sold.map(|sale| sale.qty).sum::<i64>(), i64::from(stock));
    assert!(world.get::<FacilityTable>().cash[f] > cash);
}

/// A world a few weeks old, so that facilities sell every week.
struct Trading {
    db: fes_data::database::GameDatabase,
    saved: Vec<u8>,
    turn: i32,
}

/// What the tax books of a week hold for the facility: revenue, cost of goods, wages.
type Books = [TaxAmount; 3];

impl Trading {
    const WEEKS: usize = 3;

    fn new() -> Self {
        let mut rig = Rig::new();
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<AuctionTable>().remove_row_swap_back(0);
        world.get_mut::<FacilityTable>().owner[rig.f] = OWNER_NPC;
        for _ in 0..Self::WEEKS {
            rig.sim.step().unwrap();
        }
        Self {
            db: (*rig.sim.context().services.database).clone(),
            saved: rig.sim.save(),
            turn: rig.sim.context().turn(),
        }
    }

    fn load(&self) -> Simulation {
        let map = super::auction_title_tests::map();
        Simulation::load(self.db.clone(), map, &self.saved).unwrap()
    }

    /// Runs the week with `prepare` on the first facility that sells before it changes hands.
    fn week(&self, prepare: impl Fn(&mut Simulation, usize)) -> (Simulation, usize) {
        let mut plain = self.load();
        plain.step().unwrap();
        let journal = &plain.world().journal;
        let facilities = self.load();
        let facilities = facilities.world().get::<FacilityTable>();
        let mut sellers: Vec<_> = (journal.goods().iter())
            .filter(|sale| sale.turn == self.turn && sale.value > 0)
            .filter_map(|sale| match sale.seller {
                Account::Facility(f) => Some(f as usize),
                _ => None,
            })
            .filter(|&f| f < facilities.count() && facilities.owner[f] == OWNER_NPC)
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        sellers.retain(|&f| seen.insert(f));
        sellers
            .into_iter()
            .take(12)
            .find_map(|f| {
                let mut sim = self.load();
                prepare(&mut sim, f);
                sim.step().unwrap();
                self.change(&sim, f)?;
                let [revenue, _, wages] = self.posted(&sim, f, true);
                (revenue.raw() > 0 && wages.raw() > 0).then_some((sim, f))
            })
            .expect("a facility that sells and pays wages before the change")
    }

    fn change<'a>(&self, sim: &'a Simulation, f: usize) -> Option<&'a TitleChange> {
        let mut changes = sim.world().journal.title_changes(self.turn);
        changes.find(|change| change.facility == f as i32)
    }

    /// The week's sales, their cost and the wages posted before or after the change of hands.
    fn posted(&self, sim: &Simulation, f: usize, before: bool) -> Books {
        let (journal, seller) = (&sim.world().journal, Account::Facility(f as i32));
        let change = self.change(sim, f).expect("the facility changed hands");
        let on = |lane, at| change.follows(lane, at) == before;
        let goods = journal.goods();
        let of = |at: usize| goods[at].turn == self.turn && goods[at].seller == seller;
        let sales = (0..goods.len()).filter(|&at| of(at) && on(Lane::Goods, at));
        let revenue = sales.map(|at| goods[at].value).sum();
        let mut cost = 0;
        for note in journal.external_inventory_costs() {
            let at = note.goods_index;
            if let Some(basis) = note.basis.filter(|_| of(at) && on(Lane::Goods, at)) {
                cost += basis.tax_cost_raw(note.group);
            }
        }
        let paid = journal.records().iter().enumerate().filter(|(at, row)| {
            let wage = matches!(row.kind, TransferKind::Wage | TransferKind::WeeklyWage);
            row.turn == self.turn && row.payer == seller && wage && on(Lane::Cash, *at)
        });
        let wages = paid.map(|(_, row)| row.amount).sum();
        [
            TaxAmount::from_coins(revenue),
            TaxAmount::from_raw(cost),
            TaxAmount::from_coins(wages),
        ]
    }

    /// The week's books of `group` for the facility; no other company may hold any.
    fn booked(&self, sim: &Simulation, f: usize, group: i32) -> Books {
        let actor = Account::Facility(f as i32);
        let ledger = &sim.world().get::<ContractTable>().company_tax;
        let rows = ledger.accruals().iter();
        let rows: Vec<_> = rows
            .filter(|row| row.actor == actor && row.week == self.turn)
            .collect();
        let owner = Account::Group(group);
        assert!(rows.iter().all(|row| row.period.taxpayer == owner));
        [
            TaxEntryKind::GoodsRevenue,
            TaxEntryKind::CostOfGoodsSold,
            TaxEntryKind::Wage,
        ]
        .map(|kind| {
            let of_kind = rows.iter().filter(|row| row.kind == kind);
            TaxAmount::from_raw(of_kind.map(|row| row.amount.raw()).sum())
        })
    }
}

/// Puts a group under company tax from this week on.
fn tax_company(sim: &mut Simulation, group: i32) {
    let ctx = sim.context_mut();
    let turn = ctx.world.get::<SimClock>().turn;
    let headquarters = ctx.world.get::<GroupTable>().node[group as usize];
    let nodes = ctx.services.get::<NodeTable>();
    let period = TaxJurisdictionPeriod {
        nation: ctx
            .services
            .get::<NodeBanks>()
            .nation_of(nodes, headquarters),
        currency: node_currency(nodes, headquarters),
        rate_permille: 200,
        end_turn: None,
    };
    let contracts = ctx.world.get_mut::<ContractTable>();
    contracts.intermediation.groups.insert(
        group,
        GroupMetadata {
            headquarters,
            tax_regime: TaxRegime::Quarterly,
            regime_effective_quarter: 0,
        },
    );
    let key = TaxPeriodKey {
        taxpayer: Account::Group(group),
        start_turn: turn,
    };
    if contracts
        .company_tax
        .period_at(key.taxpayer, turn)
        .is_none()
    {
        assert!(contracts.company_tax.open_period(key, period));
    }
}

#[test]
fn the_buyer_is_not_taxed_on_what_the_facility_earned_with_the_bank() {
    let trading = Trading::new();
    let (sim, f) = trading.week(|sim, f| {
        let ctx = sim.context_mut();
        let config = &ctx.services.database.config;
        let node = ctx.world.get::<FacilityTable>().node[f];
        let (turn, group) = (ctx.turn(), family_at(&mut ctx.world, config, node));
        tax_company(sim, group);
        let world = &mut sim.context_mut().world;
        world.get_mut::<GroupTable>().cash[group as usize] += 10_000_000;
        world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
        let auctions = world.get_mut::<AuctionTable>();
        auctions.facility.push(f as i32);
        auctions.lender.push(0);
        auctions.closes_turn.push(turn);
        auctions.reserve_price.push(5);
        auctions.player_bid.push(0);
        auctions.for_player_loan.push(0);
    });
    assert_eq!(sim.world().get::<FacilityTable>().owner[f], OWNER_NPC);
    let buyer = sim.world().get::<FacilityTable>().group[f];
    assert_eq!(
        trading.booked(&sim, f, buyer),
        trading.posted(&sim, f, false)
    );
}

#[test]
fn a_seized_facilitys_week_stays_in_the_books_of_its_old_group() {
    let trading = Trading::new();
    let (sim, f) = trading.week(|sim, f| {
        let group = sim.world().get::<FacilityTable>().group[f];
        tax_company(sim, group);
        let world = &mut sim.context_mut().world;
        fail(world, f, Failing::Borrower);
        // Enough for a part of the payroll: an incomplete one counts toward the bankruptcy. The
        // payroll follows the level, so the week's sales do not cover it.
        let facilities = world.get_mut::<FacilityTable>();
        facilities.cash[f] = 1;
        facilities.level[f] *= 50;
        let cost = TaxAmount::from_coins(5).raw();
        world
            .get_mut::<MarketStore>()
            .for_each_basis(|owner, _, basis| {
                if owner == Account::Facility(f as i32) {
                    *basis = basis.with_tax(group, cost);
                }
            });
    });
    let facilities = sim.world().get::<FacilityTable>();
    assert_eq!(facilities.owner[f], OWNER_BANK);
    let booked = trading.booked(&sim, f, facilities.group[f]);
    assert_eq!(booked, trading.posted(&sim, f, true));
    assert!(booked[1].raw() > 0, "the cost of the sold goods");
}
