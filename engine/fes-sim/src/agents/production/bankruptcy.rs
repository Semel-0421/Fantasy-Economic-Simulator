//! Bankrupt facilities get a new operator or go to the bank's auction, and lost warehouses are
//! cleared after their claim (C# `ProductionSystem.GoBankrupt`, `ExpireWarehouseClaims`,
//! `NpcLending.SeizeFacility`).
use crate::agents::asset_prices::Refs;
use crate::agents::cargo::warehouse_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use crate::agents::private_banks::lender::LenderId;
use crate::agents::requests::settle::leave_board;
use crate::agents::requests::RequestBoard;
use crate::agents::share_capital::{note_bankruptcy_price, with_desk};
use crate::agents::{AuctionTable, CargoTable, FacilityTable, IncomeTaxState, NpcLoanTable};
use crate::context::SimContext;
use crate::economy::markets::OwnerCells;
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::probe::Counter;
use crate::seasons::crops::{Closing, StandingCrops};
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use std::sync::Arc;

/// A facility ran out of cash and got a new operator (C# `FacilityBankrupt`; no subscriber).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityBankrupt {
    pub facility: i32,
    pub was_player_owned: bool,
    /// Last turn the player can take goods out of the lost warehouse, or -1.
    pub warehouse_claim_until: i32,
    pub turn: i32,
}

/// The claim on a lost warehouse ran out (C# `LostWarehouseCleared`; no subscriber).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LostWarehouseCleared {
    pub facility: i32,
    pub turn: i32,
}

/// An NPC loan failed and the bank seized the facility (C# `NpcLoanDefaulted`, facility case).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NpcLoanDefaulted {
    pub facility: i32,
    /// -1: a facility, not a merchant group.
    pub merchant: i32,
    pub nation_node: i32,
    pub turn: i32,
}

/// Every facility `Upkeep` listed and the turn, a row restarted the same turn too: `go_bankrupt`
/// resets its counter and does not always publish the event.
#[cfg(feature = "testing")]
#[derive(Default)]
pub struct Listed(pub Vec<(usize, i32)>);

#[cfg(feature = "testing")]
impl Listed {
    pub(super) fn record(services: &mut crate::Services, rows: &[usize], turn: i32) {
        if services.try_get::<Self>().is_none() {
            services.add(Self::default()).expect("added once");
        }
        let listed = services.get_mut::<Self>();
        listed.0.extend(rows.iter().map(|&f| (f, turn)));
    }
}

fn start_cash(ctx: &SimContext, f: usize) -> i64 {
    let db = &ctx.services.database;
    let def = ctx.world.get::<FacilityTable>().def_index[f];
    db.config.facility_start_cash[db.facilities[def as usize].tier as usize]
}

/// A new NPC operator takes over the same row, so facility ids stay stable.
pub fn go_bankrupt(ctx: &mut SimContext, f: usize) {
    if has_other_claims(&ctx.world, f as i32) || has_title(&ctx.world, f as i32) {
        return;
    }
    take_over(ctx, f);
}

/// `go_bankrupt` of every row in `rows`, in order. The first time a row has no other claim and
/// more rows follow, one owner walk of the shelves indexes the cells of the facilities in `rows`
/// (only those, so the walk costs no more than a plain scan), so each later row reads only its own
/// cells instead of the whole shelf. Nothing `go_bankrupt` does moves a market lot in place, so the
/// index holds for the rest of the list; testing builds check each answer against a fresh walk.
pub(crate) fn go_bankrupt_all(ctx: &mut SimContext, rows: &[usize]) {
    let mut wanted = vec![false; rows.iter().max().map_or(0, |&f| f + 1)];
    for &f in rows {
        wanted[f] = true;
    }
    let in_pass =
        |owner| matches!(owner, Account::Facility(id) if wanted.get(id as usize) == Some(&true));
    let mut titled: Option<OwnerCells> = None;
    for (at, &f) in rows.iter().enumerate() {
        if has_other_claims(&ctx.world, f as i32) {
            continue;
        }
        let owns_lots = if at + 1 == rows.len() && titled.is_none() {
            has_title(&ctx.world, f as i32)
        } else {
            let markets = ctx.world.get::<MarketStore>();
            let index = titled.get_or_insert_with(|| {
                ctx.world.probe().count(Counter::BankruptTitleScans, 1);
                markets.owner_cells(in_pass)
            });
            let owner = Account::Facility(f as i32);
            let found = index.has_title(markets, owner).map(|(found, _)| found);
            found.unwrap_or_else(|| markets.has_title(owner))
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            owns_lots,
            has_title(&ctx.world, f as i32),
            "the one walk must match a walk per facility"
        );
        if !owns_lots {
            take_over(ctx, f);
        }
    }
}

/// `go_bankrupt` once the facility is known to have no outstanding claim.
fn take_over(ctx: &mut SimContext, f: usize) {
    let db = Arc::clone(&ctx.services.database);
    let turn = ctx.turn();
    let was_player = ctx.world.get::<FacilityTable>().owner[f] == OWNER_PLAYER;
    if was_player {
        auction_players_facility(ctx, f, turn + db.config.lost_warehouse_weeks);
        return;
    }
    if crate::agents::loans::find_npc_loan(&ctx.world, f as i32).is_some() {
        if ctx.world.get::<FacilityTable>().owner[f] != OWNER_BANK {
            crate::economy::MarketStore::close_market_fee_account(
                &mut ctx.world,
                Account::Facility(f as i32),
            );
        }
        seize_facility(ctx, f);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.loss_years[f] = 0;
        let until = facilities.warehouse_claim_until[f];
        ctx.events.publish(FacilityBankrupt {
            facility: f as i32,
            was_player_owned: false,
            warehouse_claim_until: until,
            turn,
        });
        return;
    }
    let facilities = ctx.world.get::<FacilityTable>();
    let group = facilities.group[f];
    let new_cash = start_cash(ctx, f);
    let needed = new_cash.saturating_sub(facilities.cash[f]).max(0);
    if group < 0 || ctx.world.get::<crate::agents::GroupTable>().cash[group as usize] < needed {
        return;
    }
    let previous_group = facilities.group[f];
    crate::stats::statement_history::force_discovery(
        &mut ctx.world,
        &mut ctx.events,
        previous_group,
    );
    leave_board(&mut ctx.world, &mut ctx.events, turn, f);
    crate::economy::MarketStore::close_market_fee_account(
        &mut ctx.world,
        Account::Facility(f as i32),
    );
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let claim_until = facilities.warehouse_claim_until[f];
    facilities.owner[f] = OWNER_NPC;
    facilities.mode[f] = MODE_AUTOMATED;
    with_desk(ctx, |desk| desk.refill_as_paid_issue(f, group, needed));
    let money = ctx.world.get::<FacilityTable>().cash[f]
        + ctx.world.get::<RequestBoard>().escrow_of(f as i32);
    restart_facility(ctx.world.get_mut::<IncomeTaxState>(), f, money);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.negative_cash_weeks[f] = 0;
    facilities.loss_years[f] = 0;
    facilities.warehouse_claim_until[f] = claim_until;
    ctx.events.publish(FacilityBankrupt {
        facility: f as i32,
        was_player_owned: false,
        warehouse_claim_until: claim_until,
        turn,
    });
}

/// A player's bankrupt facility goes to its nation's auction like a seized one, with no loan to
/// repay (K9); what the player left in its warehouse stays theirs until `claim_until`.
fn auction_players_facility(ctx: &mut SimContext, f: usize, claim_until: i32) {
    let turn = ctx.turn();
    crate::economy::MarketStore::close_market_fee_account(
        &mut ctx.world,
        Account::Facility(f as i32),
    );
    seize_facility(ctx, f);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.loss_years[f] = 0;
    facilities.repurposable[f] = 1;
    facilities.warehouse_claim_until[f] = claim_until;
    ctx.events.publish(FacilityBankrupt {
        facility: f as i32,
        was_player_owned: true,
        warehouse_claim_until: claim_until,
        turn,
    });
}

/// C# `IncomeTaxState.RestartFacility`; `cash` is the facility's money, its cash plus request escrow.
pub fn restart_facility(books: &mut IncomeTaxState, f: usize, cash: i64) {
    if f >= books.facility_start.len() {
        return;
    }
    books.facility_start[f] = cash;
    books.facility_dividends[f] = 0;
}

/// The bank takes a facility whose NPC loan failed, or a player's bankrupt one, and auctions it
/// (DEC-037, DEC-039, K9).
pub fn seize_facility(ctx: &mut SimContext, f: usize) {
    let db = Arc::clone(&ctx.services.database);
    let turn = ctx.turn();
    let r = Refs {
        db: &db,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    seize_facility_in(&mut ctx.world, &mut ctx.events, r, turn, f);
}

/// C# `NpcLending.SeizeFacility` over the world; without a loan the facility's own nation sells.
pub fn seize_facility_in(
    world: &mut WorldState,
    events: &mut EventBus,
    r: Refs,
    turn: i32,
    f: usize,
) {
    let db = r.db;
    let row = crate::agents::loans::find_npc_loan(world, f as i32);
    let lender = row.map_or_else(
        || {
            LenderId(
                r.banks
                    .nation_of(r.nodes, world.get::<FacilityTable>().node[f]),
            )
        },
        |row| LenderId(world.get::<NpcLoanTable>().lender[row]),
    );
    if world.get::<FacilityTable>().owner[f] == OWNER_BANK {
        return;
    }
    note_bankruptcy_price(world, r, f);

    let group = world.get::<FacilityTable>().group[f];
    crate::stats::statement_history::force_discovery(world, events, group);
    leave_board(world, events, turn, f);
    if let Some(crops) = world.try_get_mut::<StandingCrops>() {
        crops.set_closing(f, Closing::NotDue);
    }
    let facilities = world.get_mut::<FacilityTable>();
    facilities.owner[f] = OWNER_BANK;
    facilities.mode[f] = MODE_AUTOMATED;
    let cash = facilities.cash[f];
    facilities.negative_cash_weeks[f] = 0;
    let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
    let value = db.config.facility_value[tier] * i64::from(facilities.level[f]);
    let money = cash.max(0) + world.get::<RequestBoard>().escrow_of(f as i32);
    restart_facility(world.get_mut::<IncomeTaxState>(), f, money);
    let reserve = db.config.auction_reserve_share.mul_int(value);
    let auctions = world.get_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.lender.push(lender.0);
    auctions.closes_turn.push(turn + db.config.auction_weeks);
    auctions.reserve_price.push(reserve);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(0);
    if row.is_none() {
        return;
    }
    let nation_node = r.banks.nation_node(r.nodes, lender.nation(world));
    events.publish(NpcLoanDefaulted {
        facility: f as i32,
        merchant: -1,
        nation_node,
        turn,
    });
}

/// After the claim period, whatever the player left in a lost warehouse is gone (DEC-052).
/// Goods with a title are not the player's and stay.
pub fn expire_warehouse_claims(ctx: &mut SimContext) {
    let turn = ctx.turn();
    for f in 0..ctx.world.get::<FacilityTable>().count() {
        let facilities = ctx.world.get_mut::<FacilityTable>();
        let until = facilities.warehouse_claim_until[f];
        if until < 0 || turn < until {
            continue;
        }
        let node = facilities.node[f];
        facilities.warehouse_claim_until[f] = -1;
        let currency = ctx.services.get::<NodeTable>().continent[node as usize];
        let holder = warehouse_holder(f as i32);
        let cargo = ctx.world.get_mut::<CargoTable>();
        let mut lost = Vec::new();
        for (good, _) in cargo.collect(holder) {
            let left = cargo.untitled_quantity(holder, good);
            let lots = cargo.take_untitled(holder, good, left);
            lost.extend(lots.into_iter().map(|lot| (good, lot)));
        }
        for (good, lot) in lost {
            crate::economy::metal_flows::destroy(&mut ctx.world, good, i64::from(lot.units));
            let key = CarryingLossKey {
                node,
                good,
                owner: Account::Player(currency),
                group: None,
                currency: lot.basis_currency.unwrap_or(currency),
                cause: CarryingLossCause::WarehouseClaimExpiry,
            };
            ctx.world
                .loss_evidence
                .carrying
                .record(key, i64::from(lot.units), lot.basis);
        }
        ctx.events.publish(LostWarehouseCleared {
            facility: f as i32,
            turn,
        });
    }
}

fn has_title(world: &WorldState, facility: i32) -> bool {
    world
        .get::<crate::economy::MarketStore>()
        .has_title(Account::Facility(facility))
}

/// Claims on the facility other than its market lots: bills it owes and requests in flight.
pub(crate) fn has_other_claims(world: &WorldState, facility: i32) -> bool {
    let owner = Account::Facility(facility);
    world.get::<crate::agents::BillRoom>().owes(owner)
        || world
            .get::<RequestBoard>()
            .flights()
            .iter()
            .any(|flight| flight.poster == crate::agents::requests::Poster::Facility(facility))
}
