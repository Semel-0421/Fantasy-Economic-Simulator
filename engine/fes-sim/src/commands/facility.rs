//! The player's facilities (C# `FacilityCommands.cs`, `ExpandFacilityCommand`,
//! `RepurposeFacilityCommand`).
use super::support::{
    fail, fail_code, is_at, local_coins, local_continent, nodes, player, refs, site_check,
};
use crate::agents::asset_prices::asking_price;
use crate::agents::eras::founding::{best_start, method_turn, NewWorkshop, Start};
use crate::agents::eras::has_inputs_for;
use crate::agents::facilities::{founding, FacilityTable, OWNER_NPC, OWNER_PLAYER};
use crate::agents::finance::IncomeTaxState;
use crate::agents::groups::{GroupTable, KIND_COMPANY};
use crate::agents::guidance::GuidanceSignal;
use crate::agents::input_store::consign_unused_store;
use crate::agents::investment::{
    expansion_cost, expansion_possible, has_crop, may_stand, repurpose_cost, FacilityExpanded,
    FacilityRepurposed,
};
use crate::agents::loans::NpcLoanTable;
use crate::agents::local_rule::farm::is_lords_farm;
use crate::agents::private_banks::lender::take_repayment;
use crate::agents::recipe_profit::RecipeSite;
use crate::agents::requests::settle::{leave_board, withdraw_facility};
use crate::agents::share_capital::with_desk;
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::stats::{set_facility_group, set_facility_title, transfer, Account, TransferKind};
use crate::world::NodeTable;
use fes_core::GuidanceAxis;
use fes_data::defs::{FacilityDef, Method};

/// C# `ControlMode.Manual`.
const MODE_MANUAL: u8 = 0;

fn valid_facility(ctx: &SimContext, facility: i32) -> bool {
    facility >= 0 && (facility as usize) < ctx.world.get::<FacilityTable>().count()
}

/// C# `PlayerState.CoinsAt`.
pub fn coins_at(ctx: &SimContext, node: i32) -> i64 {
    player(ctx).coins[nodes(ctx).continent[node as usize] as usize]
}

pub(super) fn player_at(ctx: &SimContext, node: i32) -> Account {
    Account::Player(nodes(ctx).continent[node as usize])
}

/// C# `GroupTable.PlayerCompany`.
pub fn player_company(groups: &GroupTable) -> i32 {
    (0..groups.count())
        .find(|&g| groups.is_player[g] != 0)
        .map_or(-1, |g| g as i32)
}

/// Pays coins into (positive) or takes them out of (negative) a player facility (C#
/// `MoveFacilityCashCommand`, DEC-107).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveFacilityCash {
    pub facility: i32,
    pub amount: i64,
}

impl MoveFacilityCash {
    /// Its cash, less the tax on its profit so far.
    fn withdrawable(&self, ctx: &SimContext) -> i64 {
        let f = self.facility as usize;
        let cash = ctx.world.get::<FacilityTable>().cash[f];
        let profit = ctx.world.get::<IncomeTaxState>().facility_profit(f, cash);
        cash - ctx
            .services
            .database
            .config
            .tax_company
            .mul_int(profit.max(0))
    }
}

impl Command for MoveFacilityCash {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount == 0 || self.amount == i64::MIN {
            return fail("Amount must not be zero.");
        }
        if let Some(e) = site_check(ctx, self.facility, false) {
            return fail(e);
        }
        if self.amount > 0 && local_coins(ctx) < self.amount {
            return fail("Not enough cash.");
        }
        if self.amount < 0 && self.withdrawable(ctx) < -self.amount {
            return fail("The facility does not hold that much, less this year's tax.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let player = Account::Player(local_continent(ctx) as i32);
        let facility = Account::Facility(self.facility);
        let capital = if self.amount > 0 {
            transfer(
                &mut ctx.world,
                player,
                facility,
                self.amount,
                TransferKind::Transfer,
            )
        } else {
            -transfer(
                &mut ctx.world,
                facility,
                player,
                -self.amount,
                TransferKind::Transfer,
            )
        };
        let f = self.facility as usize;
        ctx.world
            .get_mut::<IncomeTaxState>()
            .move_facility_capital(f, capital);
    }
}

/// Switches a player facility between direct management and automation (C#
/// `SetFacilityControlCommand`); `mode` is the `ControlMode` byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetFacilityControl {
    pub facility: i32,
    pub mode: u8,
}

impl Command for SetFacilityControl {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if player(ctx).is_travelling() {
            return fail_code(
                crate::RejectCode::Travelling,
                &[],
                "Facility settings require a settlement.",
            );
        }
        if !valid_facility(ctx, self.facility) {
            return fail("Unknown facility.");
        }
        if self.mode > 1 {
            return fail("Unknown control mode.");
        }
        if ctx.world.get::<FacilityTable>().owner[self.facility as usize] == OWNER_PLAYER {
            CommandResult::Ok
        } else {
            fail("Facility is not owned by the player.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<FacilityTable>().mode[self.facility as usize] = self.mode;
    }
}

/// Buys an NPC facility with its cash; signals an expansion direction (C# `BuyFacilityCommand`,
/// DEC-061, DEC-107, DEC-114). `axis` is the `GuidanceAxis` byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyFacility {
    pub facility: i32,
    pub price: i64,
    pub axis: u8,
}

impl Command for BuyFacility {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if !valid_facility(ctx, self.facility) {
            return fail("Unknown facility.");
        }
        let f = self.facility as usize;
        let facilities = ctx.world.get::<FacilityTable>();
        if facilities.level[f] == 0 {
            return fail("The facility is closed.");
        }
        if self.price < 0 {
            return fail("Price must not be negative.");
        }
        if GuidanceAxis::from_u8(self.axis).is_none() {
            return fail("Unknown guidance axis.");
        }
        if facilities.owner[f] != OWNER_NPC {
            return fail("Facility is not for sale.");
        }
        let seller = facilities.group[f];
        let groups = ctx.world.get::<GroupTable>();
        if seller < 0
            || groups.node.get(seller as usize).is_none_or(|&seat| {
                nodes(ctx).continent[seat as usize]
                    != nodes(ctx).continent[facilities.node[f] as usize]
            })
        {
            return fail("The seller has no eligible local settlement account.");
        }
        if ctx
            .world
            .get::<crate::agents::BillRoom>()
            .owes(Account::Facility(self.facility))
            || !ctx
                .world
                .get::<crate::economy::MarketStore>()
                .can_transfer_facility_title(self.facility)
            || ctx
                .world
                .get::<crate::agents::RequestBoard>()
                .flights()
                .iter()
                .any(|flight| {
                    flight.poster == crate::agents::requests::Poster::Facility(self.facility)
                })
        {
            return fail(
                "The current operator must settle its bills, reserved deliveries and storage fees first.",
            );
        }
        let node = facilities.node[f];
        if !is_at(ctx, node) {
            return fail("The player is not at the facility.");
        }
        let db = &ctx.services.database;
        if db.facilities[facilities.def_index[f] as usize].state_owned {
            return fail("The state does not sell this facility.");
        }
        if self.price < asking_price(&ctx.world, refs(ctx), f) {
            return fail("The seller asks more.");
        }
        if coins_at(ctx, node) < self.price {
            return fail_code(
                crate::commands::RejectCode::NoFunds,
                &[],
                "Not enough cash.",
            );
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let f = self.facility as usize;
        let node = ctx.world.get::<FacilityTable>().node[f];
        let payer = player_at(ctx, node);
        // [Draft] The seller repays its bank loan from the price; the bank writes off the rest.
        let mut proceeds = self.price;
        let loans = ctx.world.get::<NpcLoanTable>();
        if let Some(loan) = loans.find(self.facility) {
            let repaid = self.price.min(loans.balance[loan]);
            let owed = loans.owed(loan);
            let paid = take_repayment(&mut ctx.world, owed, payer, repaid).balance;
            proceeds -= paid;
            let db = std::sync::Arc::clone(&ctx.services.database);
            crate::agents::bank_npc::close_npc_loan(&mut ctx.world, &db.config, loan, paid);
        }
        let seller = ctx.world.get::<FacilityTable>().group[f];
        crate::economy::MarketStore::transfer_facility_title(ctx, self.facility, seller);
        let seller = Account::Group(seller);
        transfer(
            &mut ctx.world,
            payer,
            seller,
            proceeds,
            TransferKind::Purchase,
        );
        if is_lords_farm(&ctx.world, f) {
            // The partnership ends with a new owner, as at an auction (dispositions design G6).
            let sale = (self.price, self.price - proceeds);
            with_desk(ctx, |desk| desk.write_off_facility(f, seller, sale, seller));
        }
        let turn = ctx.turn();
        leave_board(&mut ctx.world, &mut ctx.events, turn, f);
        let company = player_company(ctx.world.get::<GroupTable>());
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.mode[f] = MODE_MANUAL;
        facilities.warehouse_claim_until[f] = -1;
        set_facility_title(&mut ctx.world, f, OWNER_PLAYER, company);
    }

    fn guidance(&self, ctx: &SimContext) -> Option<GuidanceSignal> {
        Some(GuidanceSignal {
            axis: GuidanceAxis::from_u8(self.axis)?,
            weight: ctx
                .services
                .database
                .config
                .guidance_weight_buy_facility
                .raw(),
            focus_node: ctx.world.get::<FacilityTable>().node[self.facility as usize],
        })
    }
}

/// Founds the player's company (C# `FoundCompanyCommand`, DEC-056, DEC-061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundCompany {
    pub headquarters: i32,
    pub focus: u8,
    pub cost: i64,
}

impl Command for FoundCompany {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.headquarters < 0 || self.headquarters as usize >= nodes(ctx).count() {
            return fail("Unknown headquarters node.");
        }
        if self.cost < 0 {
            return fail("Cost must not be negative.");
        }
        if GuidanceAxis::from_u8(self.focus).is_none() {
            return fail("Unknown guidance axis.");
        }
        if !is_at(ctx, self.headquarters) {
            return fail("The player is not at the headquarters.");
        }
        if player_company(ctx.world.get::<GroupTable>()) >= 0 {
            return fail("The company is already founded.");
        }
        if coins_at(ctx, self.headquarters) >= self.cost {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let payer = player_at(ctx, self.headquarters);
        let company =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_COMPANY, self.headquarters, -1, 0, true);
        let stake = transfer(
            &mut ctx.world,
            payer,
            Account::Group(company),
            self.cost,
            TransferKind::ShareIssue,
        );
        let count = ctx.world.get::<FacilityTable>().count();
        for f in 0..count {
            if ctx.world.get::<FacilityTable>().owner[f] == OWNER_PLAYER {
                set_facility_group(&mut ctx.world, f, company);
            }
        }
        crate::stats::record_company_founding(ctx, company as usize, stake);
    }

    fn guidance(&self, ctx: &SimContext) -> Option<GuidanceSignal> {
        Some(GuidanceSignal {
            axis: GuidanceAxis::from_u8(self.focus)?,
            weight: ctx
                .services
                .database
                .config
                .guidance_weight_found_company
                .raw(),
            focus_node: self.headquarters,
        })
    }
}

/// Builds another level of a player facility (C# `ExpandFacilityCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpandFacility {
    pub facility: i32,
}

impl Command for ExpandFacility {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if let Some(e) = site_check(ctx, self.facility, false) {
            return fail(e);
        }
        let config = &ctx.services.database.config;
        let facilities = ctx.world.get::<FacilityTable>();
        let f = self.facility as usize;
        let def = &ctx.services.database.facilities[facilities.def_index[f] as usize];
        if !expansion_possible(def, facilities.level[f], config) {
            return fail("The facility cannot grow further.");
        }
        if coins_at(ctx, facilities.node[f]) >= expansion_cost(def, facilities.level[f], config) {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let f = self.facility as usize;
        let db = std::sync::Arc::clone(&ctx.services.database);
        let (node, def_index, level) = {
            let t = ctx.world.get::<FacilityTable>();
            (t.node[f], t.def_index[f], t.level[f])
        };
        let cost = expansion_cost(&db.facilities[def_index as usize], level, &db.config);
        let payer = player_at(ctx, node);
        let paid = transfer(
            &mut ctx.world,
            payer,
            Account::Households(node),
            cost,
            TransferKind::Construction,
        );
        let turn = ctx.turn();
        ctx.world.facility_basis.add(f, turn, paid);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.level[f] += 1;
        let level = facilities.level[f];
        ctx.events.publish(FacilityExpanded {
            facility: self.facility,
            level,
        });
    }
}

/// Changes the use of a facility taken over after a bankruptcy (C# `RepurposeFacilityCommand`,
/// DEC-125).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepurposeFacility {
    pub facility: i32,
    pub def_key: String,
}

impl RepurposeFacility {
    fn target(&self, ctx: &SimContext) -> Option<usize> {
        ctx.services
            .database
            .facilities
            .iter()
            .position(|d| d.key == self.def_key)
    }

    /// The best way for the workshop to become of type `def` with what the player's `purse` holds
    /// beside the works: with its machines. Its seed and its right it buys itself. A way whose
    /// inputs are not at hand is taken only when none has them.
    fn start(
        &self,
        ctx: &SimContext,
        def: &FacilityDef,
        purse: i64,
    ) -> Result<Start, &'static str> {
        let (world, db, services) = (&ctx.world, &*ctx.services.database, &ctx.services);
        let f = self.facility as usize;
        let new = NewWorkshop::changed((world, db, services), def, f);
        let gain = |method: Method| {
            let recipe = &db.recipes[method.recipe];
            let site = RecipeSite::after_change((world, services), (f, recipe));
            site.weekly_gain(def, recipe, 1, new.terms(method))
        };
        let methods = new.methods();
        if methods.is_empty() {
            return Err("That use is not known here.");
        }
        let starts = methods.into_iter().filter_map(|method| {
            let first = new.machines(method)?;
            let gain = gain(method);
            Some(Start {
                method,
                first,
                gain,
            })
        });
        let starts: Vec<Start> = starts.collect();
        if starts.is_empty() {
            return Err("The machines for that use are not to be had here.");
        }
        let in_reach = starts.iter().filter(|start| start.first.total() <= purse);
        let can_run = |start: &Start| {
            let recipe = &db.recipes[start.method.recipe];
            has_inputs_for(world, services, (f, 1), recipe)
        };
        let (ready, idle): (Vec<_>, Vec<_>) = in_reach.copied().partition(can_run);
        best_start(ready)
            .or_else(|| best_start(idle))
            .ok_or("Not enough cash.")
    }
}

impl Command for RepurposeFacility {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if let Some(e) = site_check(ctx, self.facility, false) {
            return fail(e);
        }
        let facilities = ctx.world.get::<FacilityTable>();
        let f = self.facility as usize;
        if facilities.repurposable[f] == 0 {
            return fail("The facility may not change its use.");
        }
        if has_crop(&ctx.world, f) {
            return fail("The facility may not change its use before its harvest is in.");
        }
        let db = &ctx.services.database;
        let possible = self.target(ctx).map(|t| &db.facilities[t]).filter(|def| {
            def.index != facilities.def_index[f] && may_stand(def, nodes(ctx), facilities.node[f])
        });
        let Some(def) = possible else {
            return fail("That use is not possible here.");
        };
        let purse = coins_at(ctx, facilities.node[f]) - repurpose_cost(def, &db.config);
        match self.start(ctx, def, purse) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => fail(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Some(t) = self.target(ctx) else { return };
        let db = std::sync::Arc::clone(&ctx.services.database);
        let def = &db.facilities[t];
        let f = self.facility as usize;
        let node = ctx.world.get::<FacilityTable>().node[f];
        let cost = repurpose_cost(def, &db.config);
        let Ok(start) = self.start(ctx, def, coins_at(ctx, node) - cost) else {
            return;
        };
        let payer = player_at(ctx, node);
        transfer(
            &mut ctx.world,
            payer,
            Account::Households(node),
            cost,
            TransferKind::Construction,
        );
        // Change of use resets the level; the remaining old building is not appraised.
        ctx.world.facility_basis.reset(f);
        let turn = ctx.turn();
        let method = start.method;
        founding::change_use(&mut ctx.world, &ctx.services, f, def.index, method.era);
        ctx.world.get_mut::<FacilityTable>().method_turn[f] = method_turn(def, method, turn);
        let (workshop, coins) = (Account::Facility(self.facility), start.first.total());
        if coins > 0 {
            transfer(
                &mut ctx.world,
                payer,
                workshop,
                coins,
                TransferKind::Seeding,
            );
        }
        start.first.build_in(&mut ctx.world, &ctx.services, f);
        consign_unused_store(&mut ctx.world, &db, ctx.services.get::<NodeTable>(), f);
        withdraw_facility(&mut ctx.world, &mut ctx.events, turn, f);
        ctx.events.publish(FacilityRepurposed {
            facility: self.facility,
            def_index: def.index,
        });
    }
}
