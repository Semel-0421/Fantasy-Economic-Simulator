//! Open purchases of pledged units: what a cancel puts back and what the window's close pays.
use super::*;
use crate::agents::credit::{draw_bill, issue_bill, BillTerms};
use crate::agents::credit_system::CreditSystem;
use crate::agents::order_system::OrderSystem;
use crate::agents::regional_guilds::{guild_region, GuildIndex};
use crate::agents::{BillRoom, FacilityTable, GroupTable, OrderTable, PlayerState, PrivateBanks};
use crate::economy::markets::{player_consign_room, LotMark};
use crate::economy::settlement::accrue_storage;
use crate::economy::{HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::stats::TransferKind;
use crate::world::NodeBanks;
use crate::{PlayerCommand, Simulation, SimulationBuilder, System};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

/// Ten units of a facility on an otherwise empty shelf at 20 coins, some behind one bill, in an
/// open input window. The facility has no cash.
struct Pledged {
    sim: Simulation,
    good: i32,
    cell: usize,
    facility: usize,
    guild: i32,
    nation: usize,
    bill: u64,
}

fn pledged((commission, storage): (i32, i32), units: i32, face: i64, recourse: bool) -> Pledged {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_commission_permille = commission;
    db.config.market_storage_permille_per_week = storage;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.open_week().unwrap().unwrap();
    let ctx = sim.context_mut();
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let markets = ctx.world.get::<MarketStore>();
    let served = |&node: &i32| {
        banks.nation_of(nodes, node) >= 0 && markets.market_cell_count[node as usize] > 0
    };
    let sites = &ctx.world.get::<FacilityTable>().node;
    let facility = sites.iter().position(served).unwrap();
    let node = sites[facility];
    let nation = banks.nation_of(nodes, node) as usize;
    let region = guild_region(nodes, node);
    let groups = ctx.world.get_mut::<GroupTable>();
    let guild = GuildIndex::of(groups).merchants(region).unwrap();
    groups.cash[guild as usize] = 1_000;
    groups.add_wholesaler(node); // the operator, unless the market has one
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.group[facility] = guild;
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.fill(1_000);
    ctx.world.get_mut::<BillRoom>().room[nation] = 1_000;
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[node as usize] as usize;
    let good = markets.cell_good[cell];
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
    markets.price[cell] = 20;
    markets.good_weight[good as usize] = 1;
    markets.good_size[good as usize] = 1;
    let owner = Account::Facility(facility as i32);
    assert!(markets.consign_owned(cell, owner, 10));
    let lender = Account::Group(guild);
    let bill = issue_bill(ctx, cell, owner, lender, units, face, recourse).unwrap();
    ctx.world.get_mut::<FacilityTable>().cash[facility] = 0;
    Pledged {
        sim,
        good,
        cell,
        facility,
        guild,
        nation,
        bill,
    }
}

impl Pledged {
    fn hold(&mut self, quantity: i32) -> ReceiptId {
        let buy = PlayerCommand::BuyGoods {
            good: self.good,
            quantity,
            pay_from_deposit: false,
        };
        let outcome = self.sim.apply_now(buy, None).unwrap();
        outcome.result.unwrap().unwrap()
    }

    fn cancel(&mut self, receipt: ReceiptId) {
        let cancel = PlayerCommand::CancelPurchase { receipt };
        self.sim.apply_now(cancel, None).unwrap().result.unwrap();
    }

    fn load(&self) -> Result<Simulation, SimError> {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &self.sim.save())
    }

    fn reload(&mut self) {
        self.sim = self.load().unwrap();
    }

    fn assert_refused(&self, text: &str, name: &str) {
        match self.load() {
            Err(SimError::Invalid(found)) => assert_eq!(found, text, "{name}"),
            Err(other) => panic!("{name}: {other}"),
            Ok(_) => panic!("{name}: loaded"),
        }
    }

    fn owner(&self) -> Account {
        Account::Facility(self.facility as i32)
    }

    fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut()
    }

    fn consign(&mut self, owner: Account, units: i32) {
        let cell = self.cell;
        assert!(self.markets().consign_owned(cell, owner, units));
    }

    /// Another bill of the facility from the guild, on what is free; it keeps no cash.
    fn draw(&mut self, units: i32, face: i64, guarantor: i32) -> u64 {
        let (cell, owner, lender) = (self.cell, self.owner(), Account::Group(self.guild));
        let terms = BillTerms {
            units,
            face,
            recourse: true,
            guarantor,
            payable_at: -1,
        };
        let ctx = self.sim.context_mut();
        let bill = draw_bill(ctx, cell, owner, lender, terms).unwrap();
        ctx.world.get_mut::<FacilityTable>().cash[self.facility] = 0;
        bill
    }

    /// Households order `units` made here, and the order system reserves them on the shelf.
    fn reserve(&mut self, units: i32) {
        let (cell, ctx) = (self.cell, self.sim.context_mut());
        let (node, turn) = (ctx.world.get::<PlayerState>().node, ctx.turn());
        let purse = ctx.world.household_account_node(node) as usize;
        ctx.world.get_mut::<HouseholdCash>().cash[purse] = 1_000;
        let orders = ctx.world.get_mut::<OrderTable>();
        orders.add(-1, node, cell as i32, units, turn, 0);
        OrderSystem.execute(ctx).unwrap();
        let ready = &ctx.world.get::<OrderTable>().ready_turn;
        assert!(ready.last().is_some_and(|&turn| turn >= 0), "reserved");
    }

    fn liens(&mut self, receipt: ReceiptId) -> &mut Vec<HeldLien> {
        let book = self.sim.context_mut().world.get_mut::<ReceiptBook>();
        let receipt = book.receipts.get_mut(&receipt.0).unwrap();
        &mut receipt.escrow.as_mut().unwrap().liens
    }

    fn close_window(&mut self) {
        window::settle_open(self.sim.context_mut());
    }

    fn pledged_units(&self) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.pledged_units(self.bill)
    }

    fn balance(&self) -> Option<i64> {
        let bills = &self.sim.world().get::<BillRoom>().secured;
        let bill = bills.iter().find(|bill| bill.id == self.bill);
        bill.map(|bill| bill.balance)
    }

    fn owner_cash(&self) -> i64 {
        self.sim.world().get::<FacilityTable>().cash[self.facility]
    }

    /// What the owner paid the lender, in the order it was booked.
    fn paid(&self) -> Vec<(i64, TransferKind)> {
        let legs = self.sim.world().journal.records().iter();
        let owner = Account::Facility(self.facility as i32);
        legs.filter(|r| (r.payer, r.payee) == (owner, Account::Group(self.guild)))
            .map(|r| (r.amount, r.kind))
            .collect()
    }
}

/// The review's sequence: three of ten units are free, the first purchase holds them and two
/// pledged ones, the second holds three pledged ones.
#[test]
fn cancelling_the_earlier_of_two_purchases_leaves_the_later_ones_lien() {
    for reload in [false, true] {
        let mut s = pledged((0, 0), 7, 70, true);
        let first = s.hold(5);
        assert_eq!(s.pledged_units(), 5);
        s.hold(3);
        assert_eq!(s.pledged_units(), 2);
        if reload {
            s.reload();
        }
        s.cancel(first);
        assert_eq!(
            s.pledged_units(),
            4,
            "only the first purchase's two go back"
        );
        if reload {
            s.reload();
        }
        s.close_window();
        assert_eq!((s.balance(), s.owner_cash()), (Some(10), 0));
    }
}

#[test]
fn cancelling_the_later_purchase_leaves_the_earlier_ones_lien() {
    let mut s = pledged((0, 0), 7, 70, true);
    s.hold(5);
    let later = s.hold(3);
    s.cancel(later);
    assert_eq!(s.pledged_units(), 5);
    s.close_window();
    assert_eq!((s.balance(), s.owner_cash()), (Some(30), 60));
}

/// Rent owed comes first: 180 of the 200 coins. The bill gets the net, not its units' price.
#[test]
fn charges_above_the_bills_part_leave_it_the_net_and_a_balance_without_cover() {
    for recourse in [true, false] {
        let mut s = pledged((0, 900), 10, 100, recourse);
        accrue_storage(s.sim.context_mut()).unwrap();
        let owner = Account::Facility(s.facility as i32);
        let markets = s.sim.world().get::<MarketStore>();
        assert_eq!(markets.storage_owed(s.cell, owner), 180);
        s.hold(10);
        s.close_window();
        assert_eq!(s.paid(), [(20, TransferKind::Repay)]);
        assert_eq!((s.pledged_units(), s.owner_cash()), (0, 0));
        assert_eq!(s.balance(), Some(80));

        let ctx = s.sim.context_mut();
        let turn = ctx.turn();
        ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
        CreditSystem::default().execute(ctx).unwrap();
        let written_off = s.sim.world().journal.accruals().iter();
        let written_off: i64 = written_off
            .filter(|a| a.kind == TransferKind::WriteOff && a.payee == owner)
            .map(|a| a.amount)
            .sum();
        let expected = if recourse { (Some(80), 0) } else { (None, 80) };
        assert_eq!((s.balance(), written_off), expected);
    }
}

#[test]
fn a_save_with_liens_no_purchase_explains_is_refused() {
    type Break = fn(&mut Vec<HeldLien>);
    let breaks: [(&str, Break); 5] = [
        ("more than the lot gave", |l| l[0].units = 7),
        ("the same units twice", |l| l.extend([l[0], l[0]])),
        ("another lot", |l| l[0].sequence += 1),
        ("a bill never drawn", |l| l[0].bill = u64::MAX),
        ("no unit", |l| l[0].units = 0),
    ];
    for (name, apply) in breaks {
        let mut s = pledged((0, 0), 7, 70, true);
        let id = s.hold(6);
        s.reload();
        apply(s.liens(id));
        assert!(s.load().is_err(), "{name}");
    }
}

/// Eight of ten units are pledged and six reserved, so four on offer are all pledged ones.
#[test]
fn a_purchase_of_reserved_and_pledged_stock_goes_back() {
    for reload in [false, true] {
        let mut s = pledged((0, 0), 8, 80, true);
        s.reserve(6);
        let id = s.hold(4);
        assert_eq!(s.pledged_units(), 4);
        if reload {
            s.reload();
        }
        let room = i32::MAX - 10;
        let world = s.sim.world();
        assert_eq!(player_consign_room(world, s.cell), room, "the preview");
        s.cancel(id);
        assert_eq!(s.pledged_units(), 8);
        s.reload();
        assert_eq!(s.pledged_units(), 8);
    }
}

/// The rule: a bill claims nothing after it is paid, so the later purchase pays the owner alone.
#[test]
fn a_purchase_that_settles_after_its_bill_closed_pays_the_owner() {
    let mut s = pledged((0, 0), 10, 40, true);
    s.hold(5);
    s.hold(5);
    s.reload();
    s.close_window();
    assert_eq!((s.balance(), s.pledged_units()), (None, 0));
    assert_eq!(s.owner_cash(), 200 - 40);
    let paid: i64 = s.paid().iter().map(|leg| leg.0).sum();
    assert_eq!(paid, 40);
}

#[test]
fn cancelling_both_purchases_restores_the_whole_pledge() {
    for order in [[0, 1], [1, 0]] {
        let mut s = pledged((0, 0), 7, 70, true);
        let held = [s.hold(5), s.hold(3)];
        order.into_iter().for_each(|i| s.cancel(held[i]));
        assert_eq!((s.pledged_units(), s.balance()), (7, Some(70)));
        s.close_window();
        assert_eq!(s.owner_cash(), 0);
        s.reload();
    }
}

/// Ten units of the first lot (eight for one bill, two for the other) and three of the second
/// (two free, one for the other bill).
#[test]
fn one_purchase_over_two_lots_keeps_and_pays_the_liens_of_both() {
    for cancel in [true, false] {
        let mut s = pledged((0, 0), 8, 80, true);
        let owner = s.owner();
        s.consign(owner, 5);
        let other = s.draw(5, 50, -1);
        let id = s.hold(13);
        assert_eq!(s.pledged_units(), 0);
        assert_eq!(s.markets().pledged_units(other), 2);
        s.reload();
        if cancel {
            s.cancel(id);
            assert_eq!(s.pledged_units(), 8);
            assert_eq!(s.markets().pledged_units(other), 5);
        } else {
            s.close_window();
            assert!(s.sim.world().get::<BillRoom>().secured.is_empty());
            assert_eq!(s.owner_cash(), 260 - 130);
        }
    }
}

const FUNDS: &str = "Invalid purchase escrow: the funds do not cover it.";

/// The window's close also credits the lender, and the guarantor whose reserve a paid bill frees.
#[test]
fn a_save_whose_lender_or_guarantor_has_no_room_is_refused() {
    let mut s = pledged((0, 0), 5, 50, true);
    let nation = s.nation;
    let trade = s.sim.world().get::<PrivateBanks>().trade[nation];
    let set = |s: &mut Pledged, group: i32, coins: i64| {
        let groups = s.sim.context_mut().world.get_mut::<GroupTable>();
        groups.cash[group as usize] = coins;
    };
    set(&mut s, trade, 1_000);
    s.draw(5, 60, trade);
    s.hold(10);
    let guild = s.guild;
    // Two hundred coins of the purchase and the sixty set aside.
    let most = i64::MAX - 200 - 60;
    for (group, name) in [(guild, "the lender"), (trade, "the guarantor")] {
        set(&mut s, group, most);
        s.load().expect(name);
        set(&mut s, group, i64::MAX);
        s.assert_refused(FUNDS, name);
        set(&mut s, group, most + 1);
        s.assert_refused(FUNDS, name);
        set(&mut s, group, most);
        s.load().expect(name);
        set(&mut s, group, 1_000);
    }
    set(&mut s, trade, most);
    s.close_window();
}

#[test]
fn a_lien_on_a_lot_its_bill_cannot_hold_is_refused() {
    let mut s = pledged((0, 0), 7, 70, true);
    let guild = Account::Group(s.guild);
    s.consign(guild, 5);
    let id = s.hold(12);
    s.reload();
    let liens = s.liens(id);
    liens[0].sequence += 1;
    liens[0].units = 1;
    s.assert_refused("Invalid lots of an open purchase.", "another owner's lot");
}

/// Where the bytes of a book say of each lot whether it has a seal.
fn seal_bytes(book: &ReceiptBook, write: &impl Fn(&ReceiptBook) -> Vec<u8>) -> Vec<usize> {
    let bytes = write(book);
    let place = |lot: usize| {
        let mut sealed = book.clone();
        let mut lots = sealed.receipts.values_mut().flat_map(|receipt| {
            let sources = receipt
                .fills
                .iter_mut()
                .filter_map(|fill| fill.source.as_mut());
            let quoted = receipt
                .escrow
                .iter_mut()
                .flat_map(|own| &mut own.quote.fills);
            sources.chain(quoted)
        });
        lots.nth(lot)?.mark = Some(LotMark { name: 0, maker: 0 });
        drop(lots);
        write(&sealed)
            .iter()
            .zip(&bytes)
            .position(|(new, old)| new != old)
    };
    (0..).map_while(place).collect()
}

#[test]
fn a_book_is_read_in_its_known_versions_only() {
    let mut s = pledged((0, 0), 7, 70, true);
    s.hold(3); // the free units: no lien
    let book = s.sim.world().get::<ReceiptBook>().clone();
    let write = |book: &ReceiptBook| {
        let mut w = DotNetWriter::new(Vec::new());
        book.write(&mut w);
        w.into_inner()
    };
    let bytes = write(&book);
    let read = |bytes: &[u8], version| {
        let mut book = ReceiptBook::default();
        book.read(&mut DotNetReader::new(bytes), version)
            .map(|()| book)
    };
    assert_eq!(read(&bytes, 4).unwrap(), book);
    assert!(read(&bytes, 5).is_err());
    // Version 3 has no seals: no byte says that a lot has none.
    let mut version_3 = bytes.clone();
    let lots = seal_bytes(&book, &write);
    assert!(lots.is_sorted() && !lots.is_empty());
    for at in lots.into_iter().rev() {
        version_3.remove(at);
    }
    let bytes = version_3;
    assert_eq!(read(&bytes, 3).unwrap(), book);
    // Version 2 has no liens: their count stands before the status and the count of requests.
    let count = bytes.len() - 9;
    let old = [&bytes[..count], &bytes[count + 4..]].concat();
    assert_eq!(read(&old, 2).unwrap(), book, "an open escrow of version 2");
    assert!(read(&old, 1).is_err());
}
