//! Saves whose open purchases or receipt tags do not fit the world are refused at load.
use super::window_tests::{debtor, Debtor};
use super::*;
use crate::agents::banks::BankState;
use crate::agents::cargo::{merchant_holder, warehouse_holder, CargoLot, CargoTable, PLAYER_CART};
use crate::agents::{FacilityTable, GroupTable, PlayerState};
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::turn_opening::TurnOpening;
use crate::world::NodeBanks;
use crate::SimClock;
use crate::{PlayerCommand, Simulation};

const ESCROW: &str = "Invalid purchase escrow.";
const FUNDS: &str = "Invalid purchase escrow: the funds do not cover it.";
const LOTS: &str = "Invalid lots of an open purchase.";
const TAG: &str = "Invalid receipt tag.";
const TURN: &str = "Invalid trade receipt turn.";
const SOVEREIGN: &str = "Invalid sovereign lot of an open purchase.";
/// Of the first purchase's price, what the deposit pays.
const RESERVED: i64 = 5;

struct Case {
    sim: Simulation,
    good: i32,
    cell: usize,
    node: i32,
    nation: usize,
    seller: Account,
    /// An open purchase over three lots, the last of which is still partly on the shelf.
    bought: ReceiptId,
}

type Break = fn(&mut Case);

fn case() -> Case {
    let Debtor {
        mut sim,
        good,
        cell,
        seller,
    } = debtor();
    let seller = Account::Group(seller);
    let ctx = sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    let node = markets.market_for_cell(cell);
    let basis = InventoryBasis {
        book: 100,
        group: None,
        tax: None,
    };
    assert!(markets.consign_owned_with_basis(cell, seller, 10, basis));
    ctx.world.get_mut::<PlayerState>().coins.fill(200);
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx.services.get::<NodeBanks>().branch_nation(nodes, node);
    let nation = usize::try_from(nation).expect("a market with a bank branch");
    let bank = ctx.world.get_mut::<BankState>();
    bank.player_deposit[nation] = 2 * RESERVED;
    bank.national_custody[nation] = 2 * RESERVED;
    bank.reserve[nation] = 1_000;
    let mut case = Case {
        sim,
        good,
        cell,
        node,
        nation,
        seller,
        bought: ReceiptId(0),
    };
    case.bought = case.buy(5);
    // The same purchase with a part of its price reserved at the bank.
    case.escrow(|escrow| {
        escrow.coins[0].1 -= RESERVED;
        escrow.deposit = Some((Account::NationalCustody(nation as i32), RESERVED));
    });
    case.sim.context_mut().world.get_mut::<PlayerState>().coins[0] += RESERVED;
    case
}

impl Case {
    fn now(&mut self, cmd: PlayerCommand) -> Option<ReceiptId> {
        self.sim.apply_now(cmd, None).unwrap().result.unwrap()
    }

    fn buy(&mut self, quantity: i32) -> ReceiptId {
        let good = self.good;
        self.now(PlayerCommand::BuyGoods {
            good,
            quantity,
            pay_from_deposit: false,
        })
        .unwrap()
    }

    fn consign(&mut self, quantity: i32) {
        let good = self.good;
        self.now(PlayerCommand::ConsignGoods { good, quantity });
    }

    fn receipt(&mut self) -> &mut TradeReceipt {
        let book = self.sim.context_mut().world.get_mut::<ReceiptBook>();
        book.receipts.get_mut(&self.bought.0).unwrap()
    }

    fn escrow(&mut self, edit: impl FnOnce(&mut Escrow)) {
        edit(self.receipt().escrow.as_mut().unwrap());
    }

    /// Edits the purchase's last lot in the receipt and in its quote alike.
    fn lot(&mut self, edit: impl Fn(&mut LotFill)) {
        let receipt = self.receipt();
        edit(receipt.fills[2].source.as_mut().unwrap());
        edit(&mut receipt.escrow.as_mut().unwrap().quote.fills[2]);
    }

    /// The world after a step that failed behind its closed window, in `turn`.
    fn stopped_step(&mut self, turn: i32) {
        self.receipt().escrow = None;
        self.receipt().status = ReceiptStatus::Closed;
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<SimClock>().turn = turn;
        let opening = world.get_mut::<TurnOpening>();
        (opening.opened_turn, opening.window_closed) = (turn, true);
    }

    /// Adds a closed copy of the purchase, made in `turn`.
    fn later_receipt(&mut self, turn: i32) {
        let mut receipt = self.receipt().clone();
        let book = self.sim.context_mut().world.get_mut::<ReceiptBook>();
        receipt.id = book.issue();
        receipt.turn = turn;
        book.receipts.insert(receipt.id.0, receipt);
    }

    fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut()
    }

    fn cargo(&mut self) -> &mut CargoTable {
        self.sim.context_mut().world.get_mut()
    }

    fn set_deposit(&mut self, coins: i64) {
        let nation = self.nation;
        let bank = self.sim.context_mut().world.get_mut::<BankState>();
        bank.player_deposit[nation] = coins;
        bank.national_custody[nation] = coins;
    }

    /// Takes the whole purchase out of the cart.
    fn take(&mut self) -> Vec<CargoLot> {
        let good = self.good;
        self.cargo().take_with_basis(PLAYER_CART, good, 5)
    }

    fn put(&mut self, holder: i32, good: i32) {
        for lot in self.take() {
            self.cargo().add_lot(holder, good, lot);
        }
    }

    /// Another cell of the market with `same` good elsewhere, or another good here.
    fn other_cell(&mut self, same_good: bool) -> usize {
        let (good, node) = (self.good, self.node);
        let markets = self.markets();
        (0..markets.cell_count())
            .find(|&c| {
                let here = markets.market_for_cell(c) == node;
                here != same_good && (markets.cell_good[c] == good) == same_good
            })
            .unwrap()
    }

    fn load(&self) -> Result<Simulation, SimError> {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &self.sim.save())
    }
}

fn assert_refused(text: &str, breaks: &[(&str, Break)]) {
    case().load().expect("the purchase itself loads");
    for (name, apply) in breaks {
        let mut case = case();
        apply(&mut case);
        match case.load() {
            Err(SimError::Invalid(found)) => assert_eq!(found, text, "{name}"),
            Err(other) => panic!("{name}: {other}"),
            Ok(_) => panic!("{name}: loaded"),
        }
    }
}

#[test]
fn an_open_receipt_must_describe_a_purchase_of_this_window() {
    assert_refused(
        ESCROW,
        &[
            ("no escrow", |c| c.receipt().escrow = None),
            ("already closed", |c| {
                c.receipt().status = ReceiptStatus::Closed;
            }),
            ("a sale", |c| c.receipt().side = Side::Sell),
            ("another turn", |c| c.receipt().turn += 1),
            ("another market", |c| c.receipt().market += 1),
            ("another good", |c| c.receipt().good += 1),
            ("the player elsewhere", |c| {
                c.sim.context_mut().world.get_mut::<PlayerState>().node += 1;
            }),
            ("the window closed", |c| {
                let opening = c.sim.context_mut().world.get_mut::<TurnOpening>();
                opening.window_closed = true;
            }),
            ("a fill of another cell", |c| c.receipt().fills[0].cell += 1),
            ("no such cell", |c| {
                c.receipt()
                    .fills
                    .iter_mut()
                    .for_each(|f| f.cell = 99_999_999);
                c.escrow(|e| e.order.cell = 99_999_999);
            }),
            ("a fill of another lot", |c| {
                c.escrow(|e| e.quote.fills.swap(0, 1));
            }),
            ("a fill without a lot", |c| {
                c.receipt().fills[0].source = None;
            }),
            ("a fill missing", |c| {
                c.escrow(|e| e.quote.fills.truncate(2));
            }),
            ("another price", |c| c.receipt().fills[0].unit_price += 1),
            ("goods for nothing", |c| {
                c.receipt().fills.iter_mut().for_each(|f| f.unit_price = 0);
                c.escrow(|e| {
                    (e.quote.unit_price, e.quote.gross, e.quote.buyer_debit) = (0, 0, 0);
                    e.coins.clear();
                    e.deposit = None;
                });
            }),
            ("funds short of the price", |c| {
                c.escrow(|e| e.coins[0].1 -= 1);
            }),
            ("a bank elsewhere", |c| {
                let elsewhere = Account::NationalCustody(c.nation as i32 + 1);
                c.escrow(|e| e.deposit.as_mut().unwrap().0 = elsewhere);
            }),
            ("no such bank", |c| {
                c.escrow(|e| e.deposit.as_mut().unwrap().0 = Account::NationalCustody(-1));
            }),
        ],
    );
}

#[test]
fn an_open_purchase_must_take_shelf_lots_for_local_coin() {
    assert_refused(
        ESCROW,
        &[
            ("the coin of another continent", |c| {
                // Both purchases together empty every lot, so each can change its seller.
                let first = c.bought;
                let cell = c.cell;
                let rest = c.markets().owned_units(cell);
                let second = c.buy(rest);
                let ctx = c.sim.context_mut();
                let nodes = ctx.services.get::<NodeTable>();
                let here = nodes.continent[c.node as usize];
                let abroad = (0..nodes.count() as i32)
                    .find(|&n| nodes.continent[n as usize] != here)
                    .unwrap();
                let currency = nodes.continent[abroad as usize];
                let groups = ctx.world.get_mut::<GroupTable>();
                let owner = Account::Group(groups.add_wholesaler(abroad));
                for id in [first, second] {
                    c.bought = id;
                    for fill in &mut c.receipt().fills {
                        fill.currency = currency;
                        fill.source.as_mut().unwrap().owner = owner;
                    }
                    c.escrow(|e| {
                        e.order.buyer = Account::Player(currency);
                        (e.quote.buyer_currency, e.quote.market_currency) = (currency, currency);
                        e.quote.fills.iter_mut().for_each(|lot| lot.owner = owner);
                        e.coins.iter_mut().for_each(|coins| coins.0 = currency);
                    });
                }
            }),
            ("a lot of negative intake price", |c| {
                c.lot(|l| l.intake_price = -1);
            }),
            ("a cost currency without a cost", |c| {
                // The first lot is used up, so no rest on the shelf contradicts it.
                let source = c.receipt().fills[0].source.as_mut().unwrap();
                assert_eq!(source.basis, None);
                source.basis_currency = Some(0);
                c.escrow(|e| e.quote.fills[0].basis_currency = Some(0));
            }),
            ("a cost currency of no continent", |c| {
                c.lot(|l| l.basis_currency = Some(999));
            }),
            ("a negative cost currency", |c| {
                c.lot(|l| l.basis_currency = Some(-1));
            }),
        ],
    );
}

#[test]
fn an_open_purchase_must_be_funded() {
    assert_refused(
        FUNDS,
        &[
            ("the deposit", |c| {
                c.set_deposit(RESERVED - 1);
            }),
            ("two purchases on one deposit", |c| {
                let nation = c.nation;
                let first = c.bought;
                c.bought = c.buy(2);
                c.escrow(|e| {
                    e.coins[0].1 -= RESERVED;
                    e.deposit = Some((Account::NationalCustody(nation as i32), RESERVED));
                });
                c.load().expect("both are covered");
                c.bought = first;
                c.set_deposit(2 * RESERVED - 1);
            }),
            ("a purse in debt", |c| {
                let player = c.sim.context_mut().world.get_mut::<PlayerState>();
                player.coins.fill(-1);
            }),
            ("a full purse", |c| {
                let player = c.sim.context_mut().world.get_mut::<PlayerState>();
                player.coins.fill(i64::MAX);
            }),
            ("a seller without room", |c| {
                let Account::Group(seller) = c.seller else {
                    unreachable!()
                };
                let groups = c.sim.context_mut().world.get_mut::<GroupTable>();
                groups.cash[seller as usize] = i64::MAX;
            }),
        ],
    );
}

#[test]
fn the_lots_of_an_open_purchase_must_fit_back() {
    assert_refused(
        LOTS,
        &[
            ("a lot never issued", |c| c.lot(|l| l.sequence = u64::MAX)),
            ("another owner", |c| {
                let node = c.node;
                let groups = c.sim.context_mut().world.get_mut::<GroupTable>();
                let other = Account::Group(groups.add_wholesaler(node));
                c.lot(|l| l.owner = other);
            }),
            ("a lot of another cell", |c| {
                let (cell, seller) = (c.other_cell(false), c.seller);
                let markets = c.markets();
                assert!(markets.consign_owned(cell, seller, 1));
                let lots = markets.titled_lots().filter(|l| l.0 == cell);
                let sequence = lots.last().unwrap().1.sequence;
                c.lot(|l| l.sequence = sequence);
            }),
            ("the player's own consignment", |c| {
                c.consign(1);
                let sequence = c.markets().tagged_lots().next().unwrap().1.sequence;
                c.lot(|l| l.sequence = sequence);
            }),
            ("a full shelf", |c| {
                let (cell, seller) = (c.cell, c.seller);
                let markets = c.markets();
                let room = i32::MAX - markets.owned_units(cell) - 4;
                assert!(markets.consign_owned(cell, seller, room));
            }),
            ("a cost record of another kind", |c| {
                c.lot(|l| l.basis = None);
            }),
            ("a cost that overflows", |c| {
                c.lot(|l| l.basis.as_mut().unwrap().book = i64::MAX);
            }),
        ],
    );
}

#[test]
fn a_tag_must_name_a_purchase_of_this_window() {
    assert_refused(
        TAG,
        &[
            ("an unknown receipt", |c| {
                let id = c.bought.0;
                let book = c.sim.context_mut().world.get_mut::<ReceiptBook>();
                book.receipts.remove(&id);
            }),
            ("a cancelled purchase", |c| {
                c.receipt().escrow = None;
                c.receipt().status = ReceiptStatus::Cancelled;
            }),
            ("a shelf lot of no purchase", |c| {
                c.consign(5);
                c.receipt().escrow = None;
                c.receipt().status = ReceiptStatus::Cancelled;
            }),
            ("a purchase of an earlier turn", |c| {
                c.stopped_step(0);
                c.load().expect("a week that stopped after its window");
                c.stopped_step(1);
            }),
            ("a turn not opened yet", |c| {
                c.stopped_step(0);
                let opening = c.sim.context_mut().world.get_mut::<TurnOpening>();
                (opening.opened_turn, opening.window_closed) = (-1, false);
            }),
        ],
    );
}

/// `ReceiptBook::bought_in` reads the book from its end, so a receipt out of place would keep the
/// tags past their turn.
#[test]
fn receipts_must_follow_the_turns_up_to_now() {
    assert_refused(
        TURN,
        &[
            ("a turn to come", |c| {
                c.stopped_step(0);
                c.later_receipt(1);
            }),
            ("an earlier turn behind a later one", |c| {
                c.stopped_step(1);
                c.receipt().turn = 1;
                c.load().expect("a week that stopped after its window");
                c.later_receipt(0);
            }),
        ],
    );
    assert_refused(
        ESCROW,
        &[("an open purchase of an earlier turn", |c| {
            let open = c.receipt().clone();
            c.stopped_step(1);
            c.later_receipt(1);
            *c.receipt() = open;
        })],
    );
}

#[test]
fn tagged_units_must_be_the_players_whole_purchase() {
    assert_refused(
        TAG,
        &[
            ("another good", |c| c.put(PLAYER_CART, c.good + 1)),
            ("a merchant's load", |c| c.put(merchant_holder(0), c.good)),
            ("an NPC's warehouse", |c| {
                let facilities = c.sim.world().get::<FacilityTable>();
                let here = |&f: &usize| facilities.node[f] == c.node;
                let f = (0..facilities.count()).find(here).unwrap();
                c.put(warehouse_holder(f as i32), c.good);
            }),
            ("goods of another owner", |c| {
                let (good, seller) = (c.good, c.seller);
                for lot in c.take() {
                    c.cargo()
                        .add_titled_lot(PLAYER_CART, good, seller, None, lot);
                }
            }),
            ("another owner's shelf lot", |c| {
                let (cell, seller) = (c.cell, c.seller);
                for lot in c.take() {
                    assert!(c.markets().consign_cargo(cell, seller, lot));
                }
            }),
            ("another market's shelf", |c| {
                let cell = c.other_cell(true);
                let player = c.receipt().escrow.as_ref().unwrap().order.buyer;
                for lot in c.take() {
                    assert!(c.markets().consign_cargo(cell, player, lot));
                }
            }),
            ("a unit missing", |c| {
                let good = c.good;
                c.cargo().take_with_basis(PLAYER_CART, good, 1);
            }),
            ("a unit too many", |c| {
                let (good, lots) = (c.good, c.take());
                for lot in lots.iter().chain(&lots[..1]) {
                    c.cargo().add_lot(PLAYER_CART, good, *lot);
                }
            }),
        ],
    );
}

/// Plan 4m Task 3A: the player bought the whole of nation 0's lot of mid solith at its capital;
/// the save's open purchase and its cell, the high-grade solith cell beside it.
fn crown_purchase() -> (Simulation, ReceiptId, usize) {
    use crate::economy::coinage::SOLITH;
    use crate::economy::metal_purchases::offer_bullion_lots;
    use fes_core::QualityGrade;
    let mut sim = super::window_tests::debtor().sim;
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let market = nodes.core[ctx.services.get::<NodeBanks>().nation_node(nodes, 0) as usize];
    let db = &ctx.services.database;
    let solith = db.try_get_good("solith", QualityGrade::Low).unwrap().0;
    let markets = ctx.world.get_mut::<MarketStore>();
    let grades = markets.grade_cells(market as usize, solith);
    let mid = grades[QualityGrade::Mid as usize].unwrap();
    let high = grades[QualityGrade::High as usize].unwrap();
    for lot in markets.quote_owned(mid, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(mid, lot.owner, lot.units);
    }
    markets.price[mid] = 25;
    assert_eq!(offer_bullion_lots(ctx, 0, SOLITH, 3), 3);
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = market;
    player.coins.fill(10_000);
    let good = ctx.world.get::<MarketStore>().cell_good[mid];
    let buy = PlayerCommand::BuyGoods {
        good,
        quantity: 3,
        pay_from_deposit: false,
    };
    let id = sim.apply_now(buy, None).unwrap().result.unwrap().unwrap();
    (sim, id, high)
}

/// A sovereign fill an open purchase holds is checked on load as a shelf lot is: a nation's raw
/// solith is held only in the mid grade.
#[test]
fn an_open_purchase_holds_only_admitted_sovereign_lots() {
    let load = |sim: &Simulation| {
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &sim.save())
    };
    let (mut sim, id, high) = crown_purchase();
    load(&sim).expect("the crown's mid solith loads");
    let world = &mut sim.context_mut().world;
    let good = world.get::<MarketStore>().cell_good[high];
    let cart = world.get_mut::<CargoTable>();
    for lot in cart.take_with_basis(PLAYER_CART, good - 1, 3) {
        cart.add_lot(PLAYER_CART, good, lot);
    }
    let book = world.get_mut::<ReceiptBook>();
    let receipt = book.receipts.get_mut(&id.0).unwrap();
    assert!(receipt
        .fills
        .iter()
        .all(|f| f.source.unwrap().owner == Account::BankReserve(0)));
    receipt.good = good;
    receipt.fills.iter_mut().for_each(|fill| fill.cell = high);
    receipt.escrow.as_mut().unwrap().order.cell = high;
    match load(&sim) {
        Err(SimError::Invalid(found)) => assert_eq!(found, SOVEREIGN),
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("loaded"),
    }
}
