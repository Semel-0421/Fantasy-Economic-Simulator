//! Bankrupt facilities get a new operator or go to the bank's auction, and lost warehouses are
//! cleared after their claim (C# `ProductionSystem.GoBankrupt`, `ExpireWarehouseClaims`,
//! `NpcLending.SeizeFacility`).
use crate::agents::asset_prices::Refs;
use crate::agents::cargo::warehouse_holder;
use crate::agents::companies::{company_is_open, is_founded, money::rescue, owner_is_bankrupt};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use crate::agents::loans::find_npc_loan;
use crate::agents::private_banks::lender::LenderId;
use crate::agents::requests::settle::leave_board;
use crate::agents::requests::RequestBoard;
use crate::agents::share_capital::{note_bankruptcy_price, with_desk};
use crate::agents::{AuctionTable, CargoTable, FacilityTable, IncomeTaxState, NpcLoanTable};
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::seasons::crops::{Closing, StandingCrops};
use crate::stats::bond_evidence::NpcRepaid;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{set_facility_title, Account};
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
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LostWarehouseCleared {
    pub facility: i32,
    /// Untitled goods removed from the former owner's stock (good, units).
    #[cfg_attr(feature = "serde", serde(default))]
    pub lost: Vec<(i32, i32)>,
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

/// A new NPC operator takes over the same row, so facility ids stay stable. The facility's unsold
/// shelf lots stay in its name; a bill it owes or a request in flight waits first. The workshops of
/// a bankrupt company wait for its sale.
pub fn go_bankrupt(ctx: &mut SimContext, f: usize) {
    if !has_open_commitments(&ctx.world, f as i32) && !owner_is_bankrupt(&ctx.world, f) {
        take_over(ctx, f);
    }
}

/// Writes off what the facility owes its market, unless it still has a lot on a shelf: a storage
/// debt is a charge on the lots and passes with them.
fn close_idle_fee_account(world: &mut WorldState, f: usize) {
    let seller = Account::Facility(f as i32);
    if !world.get::<MarketStore>().has_title(seller) {
        MarketStore::close_market_fee_account(world, seller);
    }
}

/// The player lost the facility: its free lots on its own town's shelf go back into its warehouse,
/// at their cost and without a title, as what the player left there (DEC-052). The warehouse's
/// room does not refuse them.
pub(crate) fn return_shelf(world: &mut WorldState, f: usize) {
    let (seller, holder) = (Account::Facility(f as i32), warehouse_holder(f as i32));
    let market = world.get::<FacilityTable>().node[f] as usize;
    let markets = world.get::<MarketStore>();
    let start = markets.market_cell_start[market] as usize;
    for cell in start..start + markets.market_cell_count[market] as usize {
        let good = world.get::<MarketStore>().cell_good[cell];
        let most = world.get::<CargoTable>().quantity_room(holder, good);
        let markets = world.get_mut::<MarketStore>();
        let lots = markets.withdraw_cargo(cell, seller, most);
        let cargo = world.get_mut::<CargoTable>();
        for lot in lots {
            cargo.add_lot(holder, good, lot);
        }
    }
    close_idle_fee_account(world, f);
}

fn take_over(ctx: &mut SimContext, f: usize) {
    let turn = ctx.turn();
    let facilities = ctx.world.get::<FacilityTable>();
    if facilities.owner[f] == OWNER_PLAYER {
        let claim = ctx.services.database.config.lost_warehouse_weeks;
        auction_off(ctx, f, Some(turn + claim));
        return;
    }
    let group = facilities.group[f];
    let needed = start_cash(ctx, f).saturating_sub(facilities.cash[f]).max(0);
    let founded = is_founded(&ctx.world, group);
    let refilled = if founded {
        let loan = find_npc_loan(&ctx.world, f as i32);
        let mut repaid = NpcRepaid::default();
        let saved = with_desk(ctx, |desk| rescue(desk, f, needed, loan, &mut repaid));
        repaid.post(&mut ctx.world);
        saved
    } else {
        group >= 0
            && company_is_open(&ctx.world, group)
            && find_npc_loan(&ctx.world, f as i32).is_none()
            && with_desk(ctx, |desk| desk.refill_as_paid_issue(f, group, needed))
    };
    if !refilled {
        auction_off(ctx, f, None);
        return;
    }
    crate::stats::statement_history::force_discovery(&mut ctx.world, &mut ctx.events, group);
    leave_board(&mut ctx.world, &mut ctx.events, turn, f);
    close_idle_fee_account(&mut ctx.world, f);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let claim_until = facilities.warehouse_claim_until[f];
    facilities.owner[f] = OWNER_NPC;
    facilities.mode[f] = MODE_AUTOMATED;
    if !founded {
        let money = ctx.world.get::<FacilityTable>().cash[f]
            + ctx.world.get::<RequestBoard>().escrow_of(f as i32);
        restart_facility(ctx.world.get_mut::<IncomeTaxState>(), f, money);
    }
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

/// The bank takes a bankrupt facility and auctions it: one with a loan to repay, or without one a
/// player's or an NPC's whose group cannot fill its cash (K9). What a player left in the
/// warehouse stays theirs until `players_claim`.
fn auction_off(ctx: &mut SimContext, f: usize, players_claim: Option<i32>) {
    let turn = ctx.turn();
    if players_claim.is_some() {
        return_shelf(&mut ctx.world, f);
    } else if ctx.world.get::<FacilityTable>().owner[f] != OWNER_BANK {
        close_idle_fee_account(&mut ctx.world, f);
    }
    seize_facility(ctx, f);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.loss_years[f] = 0;
    if let Some(until) = players_claim {
        facilities.repurposable[f] = 1;
        facilities.warehouse_claim_until[f] = until;
    }
    let warehouse_claim_until = facilities.warehouse_claim_until[f];
    ctx.events.publish(FacilityBankrupt {
        facility: f as i32,
        was_player_owned: players_claim.is_some(),
        warehouse_claim_until,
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

/// The bank takes a facility whose NPC loan failed, or a bankrupt one without a loan, and auctions
/// it (DEC-037, DEC-039, K9).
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
    let row = find_npc_loan(world, f as i32);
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
    set_facility_title(world, f, OWNER_BANK, group);
    let facilities = world.get_mut::<FacilityTable>();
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
        let mut removed = Vec::new();
        for (good, _) in cargo.collect(holder) {
            let left = cargo.untitled_quantity(holder, good);
            if left > 0 {
                removed.push((good, left));
            }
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
            lost: removed,
            turn,
        });
    }
}

/// Bills the facility owes and requests in flight to it.
pub(crate) fn has_open_commitments(world: &WorldState, facility: i32) -> bool {
    let owner = Account::Facility(facility);
    world.get::<crate::agents::BillRoom>().owes(owner)
        || world
            .get::<RequestBoard>()
            .flights()
            .iter()
            .any(|flight| flight.poster == crate::agents::requests::Poster::Facility(facility))
}
