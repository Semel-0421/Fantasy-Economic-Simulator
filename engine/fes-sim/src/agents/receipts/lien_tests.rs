//! Open purchases of pledged units: what a cancel puts back and what the window's close pays.
use super::*;
use crate::agents::credit::issue_bill;
use crate::agents::credit_system::CreditSystem;
use crate::agents::groups::KIND_GUILD;
use crate::agents::{BillRoom, FacilityTable, GroupTable, PlayerState};
use crate::economy::settlement::accrue_storage;
use crate::economy::MarketStore;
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
    let groups = ctx.world.get_mut::<GroupTable>();
    let guild = groups.add(KIND_GUILD, node, -1, 1_000, false);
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

    fn reload(&mut self) {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        self.sim = Simulation::load(db, map, &self.sim.save()).unwrap();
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
        let book = s.sim.context_mut().world.get_mut::<ReceiptBook>();
        let receipt = book.receipts.get_mut(&id.0).unwrap();
        apply(&mut receipt.escrow.as_mut().unwrap().liens);
        let services = &s.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        assert!(Simulation::load(db, map, &s.sim.save()).is_err(), "{name}");
    }
}
