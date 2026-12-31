//! Shares, venture shares and short sales (C# `Shares.cs`, `Ventures.cs` and `Shorts.cs`
//! commands; DEC-129, DEC-130, DEC-132, DEC-133).
use super::facility::coins_at;
use super::support::{fail, fail_code, nodes, player, refs};
use crate::agents::asset_prices::{
    households_holder, quote_shares_for_player, sell_shares_for_player,
    sell_venture_shares_for_player, share_price, venture_price, Refs, PLAYER_HOLDER,
};
use crate::agents::balance_sheet::nation_continent;
use crate::agents::bond_desk::{households_pay, take_from_households};
use crate::agents::credit::BondOffers;
use crate::agents::facilities::{FacilityTable, OWNER_NPC};
use crate::agents::money_ledger::transfer_to_nation_households;
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::private_banks::deposits::{deposit, free_in};
use crate::agents::private_banks::shares::take_up_room;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::securities::{
    AssetMarkets, ShareTable, ShortLicences, ShortTable, VentureTable,
};
use crate::agents::share_capital::{
    lent_share_limit, listing_room, outstanding, with_desk, IssueRight, ShareCapital, ShareIssuer,
};
use crate::agents::share_income::{with_income, Holding};
use crate::agents::shorts::{
    buy_back, record_short, short_continent, short_households, short_price, short_value,
};
use crate::agents::trade_place::{bring_across, far_purchase_check, trade_place, TradePlace};
use crate::agents::ventures::household_shares;
use crate::agents::PlayerState;
use crate::commands::{Command, CommandResult, RejectCode};
use crate::context::SimContext;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;

/// C# `ShortRules.Market`: the stock market an asset trades on, which is its continent (U1).
pub fn short_market(world: &WorldState, r: Refs, venture: bool, asset: i32) -> i32 {
    world
        .get::<AssetMarkets>()
        .stock(short_continent(world, r, venture, asset)) as i32
}

/// C# `ShortRules.Traded`.
fn traded(ctx: &mut SimContext, venture: bool, asset: i32) {
    let market = short_market(&ctx.world, refs(ctx), venture, asset);
    trade_started(ctx, market);
}

/// Starts the licence clock of `continent`'s stock market at its first trade of any share (U2).
pub(crate) fn trade_started(ctx: &mut SimContext, continent: i32) {
    let turn = ctx.turn();
    let licences = ctx.world.get_mut::<ShortLicences>();
    if continent >= 0 && licences.first_trade[continent as usize] < 0 {
        licences.first_trade[continent as usize] = turn;
    }
}

/// C# `Exchange.Check`: a facility with shares for sale, and where the player may trade them
/// (DEC-152).
fn exchange_check(ctx: &SimContext, facility: i32) -> Result<TradePlace, CommandResult> {
    let facilities = ctx.world.get::<FacilityTable>();
    if facility < 0 || facility as usize >= facilities.count() {
        return Err(fail("Unknown facility."));
    }
    let f = facility as usize;
    if facilities.owner[f] != OWNER_NPC || facilities.group[f] < 0 || facilities.level[f] == 0 {
        return Err(fail("This facility has no shares for sale."));
    }
    if ctx.services.database.facilities[facilities.def_index[f] as usize].state_owned {
        return Err(fail("The state does not sell shares of this facility."));
    }
    trade_place(ctx, nodes(ctx).continent[facilities.node[f] as usize])
}

/// C# `ContinentalExchange.Check`: a known venture, and where the player may trade it.
fn continental_check(ctx: &SimContext, venture: i32) -> Result<TradePlace, CommandResult> {
    let ventures = ctx.world.get::<VentureTable>();
    if venture < 0 || venture as usize >= ventures.count() {
        return Err(fail("Unknown venture."));
    }
    trade_place(ctx, ventures.continent[venture as usize])
}

/// The share's coin: the continent of a facility's node or of a venture.
fn share_continent(ctx: &SimContext, venture: bool, asset: i32) -> i32 {
    if venture {
        ctx.world.get::<VentureTable>().continent[asset as usize]
    } else {
        nodes(ctx).continent[ctx.world.get::<FacilityTable>().node[asset as usize] as usize]
    }
}

/// A sale at a unified exchange settled into the player's far coins: the proceeds go on to the
/// player's account in the share's nation (M4).
fn pay_far_proceeds(ctx: &mut SimContext, place: TradePlace, nation: i32, proceeds: i64) {
    if let TradePlace::Unified { far, .. } = place {
        if nation >= 0 && proceeds > 0 {
            pay_player(
                &mut ctx.world,
                nation,
                Account::Player(far),
                proceeds,
                TransferKind::Transfer,
            );
        }
    }
}

/// Before a far purchase: the exchange of its price through the international banks.
fn bring_price_across(ctx: &mut SimContext, place: TradePlace, price: i64) -> bool {
    match place {
        TradePlace::Local => true,
        TradePlace::Unified { home, far } => {
            let db = std::sync::Arc::clone(&ctx.services.database);
            bring_across(&mut ctx.world, &db.config, (home, far), price)
        }
    }
}

fn share_cost(ctx: &SimContext, facility: i32, count: i32) -> i64 {
    i64::from(count) * share_price(&ctx.world, refs(ctx), facility as usize)
}

/// Buys shares from the facility's group at the share price (C# `BuyShareCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyShare {
    pub facility: i32,
    pub count: i32,
}

impl Command for BuyShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        let place = match exchange_check(ctx, self.facility) {
            Ok(place) => place,
            Err(e) => return e,
        };
        let config = &ctx.services.database.config;
        if i64::from(self.count) > listing_room(&ctx.world, config, self.facility as usize) {
            return fail("The group keeps control of it.");
        }
        let cost = share_cost(ctx, self.facility, self.count);
        if let Err(e) = far_purchase_check(ctx, place, cost) {
            return e;
        }
        if place != TradePlace::Local || coins_at(ctx, player(ctx).node) >= cost {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(place) = exchange_check(ctx, self.facility) else {
            return;
        };
        let cost = share_cost(ctx, self.facility, self.count);
        if !bring_price_across(ctx, place, cost) {
            return;
        }
        let payer = Account::Player(share_continent(ctx, false, self.facility));
        let group = ctx.world.get::<FacilityTable>().group[self.facility as usize];
        transfer(
            &mut ctx.world,
            payer,
            Account::Group(group),
            cost,
            TransferKind::ShareIssue,
        );
        ctx.world
            .get_mut::<ShareTable>()
            .add(self.facility, PLAYER_HOLDER, self.count);
        with_income(&mut ctx.world, |s| {
            s.opened(Holding::Facility(self.facility), cost)
        });
        traded(ctx, false, self.facility);
    }
}

/// The player sold facility shares: how many were offered, and who bought how many at `price`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SharesSold {
    pub facility: i32,
    pub requested: i32,
    pub to_group: i32,
    pub to_households: i32,
    pub price: i64,
    /// What the player was paid, in the coins of `continent`.
    pub coins: i64,
    pub continent: i32,
    pub turn: i32,
}

/// Sells shares back to the facility's group (C# `SellShareCommand`), and to the households of its
/// nation what the group cannot pay for (DEC-129). What nobody takes this week stays the player's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellShare {
    pub facility: i32,
    pub count: i32,
}

impl Command for SellShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        if let Err(e) = exchange_check(ctx, self.facility) {
            return e;
        }
        if ctx
            .world
            .get::<ShareTable>()
            .held(self.facility, PLAYER_HOLDER)
            < self.count
        {
            return fail("The player holds fewer shares.");
        }
        // A copy of the offers, so that validation changes nothing.
        let mut offers = ctx.services.get::<BondOffers>().clone();
        let f = self.facility as usize;
        let sale = quote_shares_for_player(
            &ctx.world,
            &mut offers,
            refs(ctx),
            ctx.turn(),
            f,
            self.count,
        );
        if sale.count() > 0 {
            CommandResult::Ok
        } else {
            fail_code(
                RejectCode::NoBidder,
                &[],
                "Nobody can pay for a share this week.",
            )
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(place) = exchange_check(ctx, self.facility) else {
            return;
        };
        let f = self.facility as usize;
        let sale = with_desk(ctx, |desk| {
            sell_shares_for_player(desk.world, desk.offers, desk.r, desk.turn, f, self.count)
        });
        traded(ctx, false, self.facility);
        let nation = {
            let node = ctx.world.get::<FacilityTable>().node[f];
            ctx.services.get::<NodeBanks>().nation_of(nodes(ctx), node)
        };
        pay_far_proceeds(ctx, place, nation, sale.coins());
        let sold = SharesSold {
            facility: self.facility,
            requested: self.count,
            to_group: sale.to_group,
            to_households: sale.to_households,
            price: sale.price,
            coins: sale.coins(),
            continent: share_continent(ctx, false, self.facility),
            turn: ctx.turn(),
        };
        ctx.events.publish(sold);
    }
}

/// Buys venture shares from its households (C# `BuyVentureShareCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyVentureShare {
    pub venture: i32,
    pub count: i32,
}

impl BuyVentureShare {
    fn cost(&self, ctx: &SimContext) -> i64 {
        i64::from(self.count)
            * venture_price(
                &ctx.world,
                &ctx.services.database.config,
                self.venture as usize,
            )
    }
}

impl Command for BuyVentureShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        let place = match continental_check(ctx, self.venture) {
            Ok(place) => place,
            Err(e) => return e,
        };
        let config = &ctx.services.database.config;
        if household_shares(&ctx.world, config, self.venture as usize) < self.count {
            return fail("Not so many shares are for sale.");
        }
        let cost = self.cost(ctx);
        if let Err(e) = far_purchase_check(ctx, place, cost) {
            return e;
        }
        if place != TradePlace::Local || coins_at(ctx, player(ctx).node) >= cost {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(place) = continental_check(ctx, self.venture) else {
            return;
        };
        let cost = self.cost(ctx);
        if !bring_price_across(ctx, place, cost) {
            return;
        }
        let payer = Account::Player(share_continent(ctx, true, self.venture));
        let nation = short_households(&ctx.world, refs(ctx), true, self.venture);
        let paid = transfer_to_nation_households(
            &mut ctx.world,
            nation,
            payer,
            cost,
            TransferKind::Transfer,
        );
        if paid != cost {
            return;
        }
        ctx.world.get_mut::<VentureTable>().player_shares[self.venture as usize] += self.count;
        with_income(&mut ctx.world, |s| {
            s.opened(Holding::Venture(self.venture), cost)
        });
        traded(ctx, true, self.venture);
    }
}

/// Sells venture shares back to its households, as far as their idle money goes (C#
/// `SellVentureShareCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellVentureShare {
    pub venture: i32,
    pub count: i32,
}

impl Command for SellVentureShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        if let Err(e) = continental_check(ctx, self.venture) {
            return e;
        }
        if ctx.world.get::<VentureTable>().player_shares[self.venture as usize] >= self.count {
            CommandResult::Ok
        } else {
            fail("The player holds fewer shares.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(place) = continental_check(ctx, self.venture) else {
            return;
        };
        let far = Account::Player(share_continent(ctx, true, self.venture));
        let before = far.spendable(&ctx.world).unwrap_or(0);
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        {
            let r = Refs {
                db: &ctx.services.database,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            sell_venture_shares_for_player(
                &mut ctx.world,
                &mut offers,
                r,
                turn,
                self.venture as usize,
                self.count,
            );
        };
        *ctx.services.get_mut::<BondOffers>() = offers;
        traded(ctx, true, self.venture);
        let proceeds = far.spendable(&ctx.world).unwrap_or(0) - before;
        let nation = short_households(&ctx.world, refs(ctx), true, self.venture);
        pay_far_proceeds(ctx, place, nation, proceeds);
    }
}

/// Buys a licence to sell short on a continent's stock market (C# `BuyShortLicenceCommand`, S1):
/// where a share of the continent trades, with a free demand deposit at `bank`, a private bank of
/// a nation of that continent, which takes the fee.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyShortLicence {
    pub continent: i32,
    pub bank: i32,
}

impl BuyShortLicence {
    /// Where the fee is paid.
    fn place(&self, ctx: &SimContext) -> Result<TradePlace, CommandResult> {
        let markets = ctx.world.get::<AssetMarkets>();
        if !(0..markets.continent_count as i32).contains(&self.continent) {
            return Err(fail("Unknown continent."));
        }
        let nation = ctx.world.get::<PrivateBanks>().nation_of(self.bank);
        if nation < 0 || markets.nation_continent[nation as usize] != self.continent {
            return Err(fail("That bank is not of this continent."));
        }
        trade_place(ctx, self.continent)
    }
}

impl Command for BuyShortLicence {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let place = match self.place(ctx) {
            Ok(place) => place,
            Err(e) => return e,
        };
        let licences = ctx.world.get::<ShortLicences>();
        let c = self.continent as usize;
        if licences.licensed[c] != 0 {
            return fail("The player holds this licence.");
        }
        let config = &ctx.services.database.config;
        let first = licences.first_trade[c];
        if first < 0 || ctx.turn() - first < config.short_licence_weeks {
            return fail("The licence needs a year of trading on this exchange.");
        }
        if free_in(&ctx.world, Account::BankVault(self.bank)) < config.short_licence_deposit {
            return fail("The licence needs a deposit at this bank.");
        }
        let fee = config.short_licence_fee;
        if place != TradePlace::Local {
            return far_purchase_check(ctx, place, fee).map_or_else(|e| e, |()| CommandResult::Ok);
        }
        if ctx.world.get::<PlayerState>().coins[c] >= fee {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(place) = self.place(ctx) else {
            return;
        };
        let fee = ctx.services.database.config.short_licence_fee;
        if let TradePlace::Unified { home, far } = place {
            let config = std::sync::Arc::clone(&ctx.services.database);
            if !bring_across(&mut ctx.world, &config.config, (home, far), fee) {
                return;
            }
        }
        let payer = Account::Player(self.continent);
        let paid = transfer(
            &mut ctx.world,
            payer,
            Account::Group(self.bank),
            fee,
            TransferKind::Fee,
        );
        if paid == fee {
            ctx.world.get_mut::<ShortLicences>().licensed[self.continent as usize] = 1;
        }
    }
}

/// Where a share may be traded, for a short of it (DEC-152).
fn place_check(ctx: &SimContext, venture: bool, asset: i32) -> Result<TradePlace, CommandResult> {
    if venture {
        continental_check(ctx, asset)
    } else {
        exchange_check(ctx, asset)
    }
}

/// The private bank that holds the margin of a short of the asset, -1 for none.
fn row_bank(world: &WorldState, venture: bool, asset: i32) -> i32 {
    let shorts = world.get::<ShortTable>();
    shorts
        .find(PLAYER_HOLDER, venture, asset)
        .map_or(-1, |row| shorts.bank[row])
}

/// C# `ShortDesk.Check`: where the share trades, the continent's licence, and `bank` a private
/// bank of the share's nation that holds every short of the asset (S1, S2).
fn short_desk_check(
    ctx: &SimContext,
    (venture, asset): (bool, i32),
    bank: i32,
) -> Result<(), CommandResult> {
    place_check(ctx, venture, asset)?;
    let r = refs(ctx);
    let nation = short_households(&ctx.world, r, venture, asset);
    if nation < 0
        || !ctx
            .world
            .get::<PrivateBanks>()
            .of_nation(nation)
            .contains(&bank)
    {
        return Err(fail("That bank is not of the share's nation."));
    }
    let held = row_bank(&ctx.world, venture, asset);
    if held >= 0 && held != bank {
        return Err(fail("This short is held at another bank."));
    }
    let market = short_market(&ctx.world, r, venture, asset);
    if ctx.world.get::<ShortLicences>().licensed[market as usize] != 0 {
        Ok(())
    } else {
        Err(fail("Short selling needs this exchange's licence."))
    }
}

/// Borrows shares and sells them to the households (C# `SellShortCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellShort {
    pub venture: bool,
    pub asset: i32,
    pub count: i32,
    /// The private bank of the share's nation that holds the margin.
    pub bank: i32,
}

impl SellShort {
    fn new(venture: bool, asset: i32, bank: i32, count: i32) -> Self {
        Self {
            venture,
            asset,
            count,
            bank,
        }
    }

    /// The shares that are still lent, whatever the margin.
    fn lent_out(&self, ctx: &SimContext) -> i64 {
        let config = &ctx.services.database.config;
        let held = ctx.world.get::<ShortTable>();
        let held = held.total_held(self.venture, self.asset);
        let issuer = if self.venture {
            ShareIssuer::Venture(self.asset)
        } else {
            ShareIssuer::Facility(self.asset)
        };
        let room = if self.venture {
            i64::from(household_shares(&ctx.world, config, self.asset as usize))
        } else {
            outstanding(&ctx.world, config, issuer)
                - 1
                - i64::from(ctx.world.get::<ShareTable>().outside(self.asset))
                + held
        };
        lent_share_limit(&ctx.world, config, issuer).min(room) - held
    }

    /// Whether the deposit covers the margin once the proceeds of the sale are in it.
    fn covered(&self, ctx: &SimContext) -> bool {
        let r = refs(ctx);
        let proceeds = i64::from(self.count) * short_price(&ctx.world, r, self.venture, self.asset);
        let value = short_value(&ctx.world, r, self.bank) + proceeds;
        let required = r.db.config.short_open_share.mul_int(value);
        free_in(&ctx.world, Account::BankVault(self.bank)) + proceeds >= required
    }

    /// The largest sale of the asset at `bank` that is carried out in full now, 0 for none.
    /// `offers` are those of the turn.
    pub(crate) fn largest(
        ctx: &SimContext,
        offers: &BondOffers,
        (venture, asset): (bool, i32),
        bank: i32,
    ) -> i32 {
        if short_desk_check(ctx, (venture, asset), bank).is_err() {
            return 0;
        }
        let r = refs(ctx);
        let households = short_households(&ctx.world, r, venture, asset);
        let payee = Account::Player(short_continent(&ctx.world, r, venture, asset));
        let paid = households_pay(&ctx.world, offers, households, payee)
            / short_price(&ctx.world, r, venture, asset);
        let sale = |count| Self::new(venture, asset, bank, count);
        let most = sale(0).lent_out(ctx).min(paid);
        let (mut low, mut high) = (0, most.clamp(0, i64::from(i32::MAX)) as i32);
        // The open share is at least 1, so a larger sale never covers what a smaller one does not.
        while low < high {
            let middle = high - (high - low) / 2;
            if sale(middle).covered(ctx) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        low
    }
}

impl Command for SellShort {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        if let Err(e) = short_desk_check(ctx, (self.venture, self.asset), self.bank) {
            return e;
        }
        if i64::from(self.count) > self.lent_out(ctx) {
            return fail("No one lends so many shares.");
        }
        if self.covered(ctx) {
            CommandResult::Ok
        } else {
            fail("The deposit at this bank does not cover the margin.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let turn = ctx.turn();
        let bank = self.bank;
        let (price, households, continent) = {
            let r = refs(ctx);
            (
                short_price(&ctx.world, r, self.venture, self.asset),
                short_households(&ctx.world, r, self.venture, self.asset),
                short_continent(&ctx.world, r, self.venture, self.asset),
            )
        };
        let purse = Account::Player(continent);
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let taken = take_from_households(
            &mut ctx.world,
            &mut offers,
            &ctx.services.database.config,
            turn,
            households,
            (purse, i64::from(self.count) * price, price),
            TransferKind::Transfer,
        );
        *ctx.services.get_mut::<BondOffers>() = offers;
        deposit(&mut ctx.world, purse, bank, taken);
        record_short(&mut ctx.world, continent, -taken);
        let sold = (taken / price) as i32;
        if sold <= 0 {
            return;
        }
        if !self.venture {
            ctx.world
                .get_mut::<ShareTable>()
                .add(self.asset, households_holder(households), sold);
        }
        let shorts = ctx.world.get_mut::<ShortTable>();
        shorts.add(PLAYER_HOLDER, self.venture, self.asset, bank, sold);
        shorts.add_proceeds(PLAYER_HOLDER, self.venture, self.asset, taken);
        let held = if self.venture {
            Holding::ShortVenture(self.asset)
        } else {
            Holding::ShortFacility(self.asset)
        };
        with_income(&mut ctx.world, |s| s.opened(held, taken));
        traded(ctx, self.venture, self.asset);
    }
}

/// Buys back shares sold short (C# `CoverShortCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverShort {
    pub venture: bool,
    pub asset: i32,
    pub count: i32,
}

impl Command for CoverShort {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        if let Err(e) = place_check(ctx, self.venture, self.asset) {
            return e;
        }
        let shorts = ctx.world.get::<ShortTable>();
        if shorts.held(PLAYER_HOLDER, self.venture, self.asset) < self.count {
            return fail("The player has sold fewer short.");
        }
        let r = refs(ctx);
        let households = short_households(&ctx.world, r, self.venture, self.asset);
        if !self.venture
            && ctx
                .world
                .get::<ShareTable>()
                .held(self.asset, households_holder(households))
                < self.count
        {
            return fail("No one sells so many shares.");
        }
        let cost = i64::from(self.count) * short_price(&ctx.world, r, self.venture, self.asset);
        let bank = row_bank(&ctx.world, self.venture, self.asset);
        if free_in(&ctx.world, Account::BankVault(bank)) >= cost {
            CommandResult::Ok
        } else {
            fail("The deposit at this bank cannot pay for them.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        traded(ctx, self.venture, self.asset);
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        buy_back(
            &mut ctx.world,
            r,
            self.venture,
            self.asset,
            self.count,
            false,
        );
    }
}

/// Takes up the player's right in a paid issue, as far as the player's coins on the issuer's
/// continent go (spec K4a).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeUpRight {
    pub issuer_kind: u8,
    pub issuer: i32,
    pub count: i64,
}

impl TakeUpRight {
    fn right(&self, ctx: &SimContext) -> Option<(ShareIssuer, IssueRight)> {
        let issuer = ShareIssuer::from_code(self.issuer_kind, self.issuer)?;
        if matches!(issuer, ShareIssuer::Company(_)) {
            return None;
        }
        let right = ctx
            .world
            .try_get::<ShareCapital>()?
            .right(issuer)
            .copied()?;
        Some((issuer, right))
    }

    fn payer(ctx: &SimContext, issuer: ShareIssuer) -> Account {
        let r = refs(ctx);
        let continent = match issuer {
            ShareIssuer::Facility(f) => {
                r.nodes.continent[ctx.world.get::<FacilityTable>().node[f as usize] as usize]
            }
            ShareIssuer::Venture(v) => ctx.world.get::<VentureTable>().continent[v as usize],
            ShareIssuer::Company(_) => unreachable!("company shares give no rights"),
            ShareIssuer::Bank(b) => {
                nation_continent(r, ctx.world.get::<PrivateBanks>().nation_of(b))
            }
        };
        Account::Player(continent)
    }
}

impl Command for TakeUpRight {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        let Some((issuer, right)) = self.right(ctx) else {
            return fail("There is no right to take up.");
        };
        if let ShareIssuer::Bank(bank) = issuer {
            if take_up_room(&ctx.world, bank) <= 0 {
                return fail("No one may hold more than half of the postal bank.");
            }
        }
        let one = (right.price.raw() + Fx::ONE_RAW - 1) >> Fx::FRACTION_BITS;
        if Self::payer(ctx, issuer).spendable(&ctx.world).unwrap_or(0) >= one {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Some((issuer, right)) = self.right(ctx) else {
            return;
        };
        let payer = Self::payer(ctx, issuer);
        let count = self.count;
        let before = payer.spendable(&ctx.world).unwrap_or(0);
        with_desk(ctx, |desk| match issuer {
            ShareIssuer::Bank(bank) => desk.take_up_bank_right(bank, count, payer),
            _ => desk.take_up_company_right(right, count, payer),
        });
        let cost = before - payer.spendable(&ctx.world).unwrap_or(0);
        let held = match issuer {
            ShareIssuer::Facility(f) => Holding::Facility(f),
            ShareIssuer::Venture(v) => Holding::Venture(v),
            ShareIssuer::Bank(b) => Holding::Bank(b),
            ShareIssuer::Company(_) => unreachable!("company shares give no rights"),
        };
        if cost > 0 {
            with_income(&mut ctx.world, |s| s.opened(held, cost));
        }
    }
}
