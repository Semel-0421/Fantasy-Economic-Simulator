//! How a trade bank acts by its type (dispositions design 7.6): its policy, set at the start of
//! each quarter, and whether its fund buys new shares.
use super::lender::{column, LenderId};
use super::shares::controller_is_player;
use super::{BankPolicy, PrivateBanks};
use crate::agents::bond_desk::{fund_buyers, Buyer};
use crate::agents::credit::BondOffers;
use crate::agents::dispositions::Dispositions;
use crate::agents::finance::FinanceState;
use crate::agents::AssetMarkets;
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::config::LOAN_OFFSET_BOUNDS;
use fes_data::SimulationConfig;

const PRUDENT: u8 = 1;
const MATCHER: u8 = 2;

/// B1: the policy of a trade bank of `style` whose own loan rate is `own_rate`. A bank without a
/// type keeps the defaults, and every type the default dividend.
pub fn type_policy(
    style: u8,
    own_rate: Fx,
    postal_rate: Fx,
    config: &SimulationConfig,
) -> BankPolicy {
    let defaults = BankPolicy::defaults(config);
    let Some(&[offset, margin, invest]) = config.dispositions.bank_policy.get(style as usize)
    else {
        return defaults;
    };
    let offset = if style == MATCHER {
        offset_under(own_rate.raw(), postal_rate.raw())
    } else {
        offset
    };
    BankPolicy {
        term_margin_permille: margin as i32,
        loan_rate_offset_permille: offset as i32,
        invest_share_permille: invest as i32,
        ..defaults
    }
}

/// The largest offset in bounds with `own * (1000 + offset) / 1000 < postal`; the lowest without
/// one.
fn offset_under(own: i64, postal: i64) -> i64 {
    let (low, high) = (
        i64::from(LOAN_OFFSET_BOUNDS.0),
        i64::from(LOAN_OFFSET_BOUNDS.1),
    );
    if own <= 0 {
        return if postal > 0 { high } else { low };
    }
    ((postal * 1000 - 1).div_euclid(own) - 1000).clamp(low, high)
}

/// Every trade bank takes its type's policy, by the rates the last quarter closed with. The
/// player's own bank keeps what the player set.
pub(crate) fn set_type_policies(world: &mut WorldState, config: &SimulationConfig) {
    let banks = world.get::<PrivateBanks>();
    let rate = |bank: i32| {
        let rates = &world.get::<FinanceState>().lender_rate;
        Fx::from_raw(rates[column(world, LenderId::bank(bank))])
    };
    let set: Vec<(i32, BankPolicy)> = (banks.postal.iter().zip(&banks.trade))
        .filter(|(_, &trade)| !controller_is_player(world, trade))
        .map(|(&postal, &trade)| {
            let policy = match world.get::<Dispositions>().style(trade) {
                Some(style) => type_policy(style, rate(trade), rate(postal), config),
                None => BankPolicy::defaults(config),
            };
            (trade, policy)
        })
        .collect();
    let rows = &mut world.get_mut::<PrivateBanks>().policy;
    for (bank, policy) in set {
        rows[bank as usize] = policy;
    }
}

/// B2: a prudent bank's fund buys no new shares while last quarter's premium was over the limit.
pub(crate) fn fund_waits(world: &WorldState, config: &SimulationConfig, bank: i32) -> bool {
    let types = world.try_get::<Dispositions>();
    if types.and_then(|types| types.style(bank)) != Some(PRUDENT) {
        return false;
    }
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    if nation < 0 || controller_is_player(world, bank) {
        return false;
    }
    let markets = world.get::<AssetMarkets>();
    let continent = markets.nation_continent[nation as usize];
    let premium = markets.quarter_premium[markets.stock(continent)];
    premium * 1000 > config.dispositions.prudent_premium_permille * Fx::ONE_RAW
}

/// The nation's funds that buy new shares now, in the order of `fund_buyers`.
pub(crate) fn share_buyers(
    world: &WorldState,
    config: &SimulationConfig,
    offers: &BondOffers,
    nation: i32,
) -> Vec<Buyer> {
    let waits = |buyer: &Buyer| match buyer {
        Buyer::Fund(_, bank) => fund_waits(world, config, *bank),
        Buyer::Group(_) => false,
    };
    let mut buyers = fund_buyers(world, offers, nation);
    buyers.retain(|buyer| !waits(buyer));
    buyers
}
