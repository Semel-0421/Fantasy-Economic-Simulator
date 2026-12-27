//! The player's short sales with the margin behind them.
use super::HoldingView;
use crate::agents::asset_prices::{short_required, Refs, PLAYER_HOLDER};
use crate::agents::bond_desk::offers_of;
use crate::agents::credit::BondOffers;
use crate::agents::private_banks::deposits::free_in;
use crate::agents::securities::ShortTable;
use crate::agents::share_capital::ShareIssuer;
use crate::agents::shorts::{call_line, cover_turn, short_price};
use crate::commands::securities::SellShort;
use crate::stats::Account;
use crate::SimContext;

/// One short sale of the player. The margin is one deposit for all short sales at `bank`: its
/// rows show the same `margin`, `margin_required`, `call_line` and `cover_turn`. Coins are the
/// bank's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShortView {
    pub holding: HoldingView,
    /// The group id of the private bank that holds the margin.
    pub bank: i32,
    /// What the sale of the shares still short brought, and that per share, rounded down.
    pub proceeds: i64,
    pub entry_price: i64,
    /// The player's deposit at `bank`, less what open purchases hold of it.
    pub margin: i64,
    /// The deposit up to this is locked, and a new short sale must leave as much.
    pub margin_required: i64,
    /// Under this the bank calls for margin at the week's advance.
    pub call_line: i64,
    /// While a call stands: the turn whose advance buys everything back if `margin` is then still
    /// under `call_line`.
    pub cover_turn: Option<i32>,
    /// The most shares `SellShort` adds here now, all of them sold; 0 where it is refused.
    pub can_borrow: i32,
}

pub(super) fn shorts(ctx: &SimContext, r: Refs) -> Vec<ShortView> {
    let (world, config) = (&ctx.world, &r.db.config);
    let table = world.get::<ShortTable>();
    let rows = (0..table.count()).filter(|&i| table.seller[i] == PLAYER_HOLDER);
    let rows: Vec<usize> = rows.collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let mut offers = ctx.services.get::<BondOffers>().clone();
    offers_of(&mut offers, world, config, ctx.turn());
    let view = |i: usize| {
        let (venture, asset, bank) = (table.venture[i] != 0, table.asset[i], table.bank[i]);
        let issuer = if venture {
            ShareIssuer::Venture(asset)
        } else {
            ShareIssuer::Facility(asset)
        };
        let price = short_price(world, r, venture, asset);
        ShortView {
            holding: HoldingView::of(world, r, issuer, (table.shares[i], price)),
            bank,
            proceeds: table.proceeds[i],
            entry_price: table.proceeds[i] / i64::from(table.shares[i]).max(1),
            margin: free_in(world, Account::BankVault(bank)),
            margin_required: short_required(world, r, bank, config.short_open_share),
            call_line: call_line(world, r, bank),
            cover_turn: cover_turn(world, config, bank),
            can_borrow: SellShort::largest(ctx, &offers, (venture, asset), bank),
        }
    };
    rows.into_iter().map(view).collect()
}
