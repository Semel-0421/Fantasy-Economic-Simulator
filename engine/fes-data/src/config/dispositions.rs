//! What the kinds of participants differ in (dispositions design 7.15).
//! Every value is [Draft] until the balancing pass.

use super::reader::{bad, Reader};
use crate::DataError;

/// Bounds of what a trade bank sets for itself, in permille; the player's keeps to them too.
pub const LOAN_OFFSET_BOUNDS: (i32, i32) = (-200, 200);
pub const TERM_MARGIN_BOUNDS: (i32, i32) = (0, 500);
pub const INVEST_SHARE_BOUNDS: (i32, i32) = (0, 100);

const PERMILLE: (i32, i32) = (0, 1000);
/// Weeks, years, tiles and steps.
const COUNT: (i32, i32) = (0, 1000);
/// A ratio or weight that may pass the whole.
const RATIO: (i32, i32) = (0, 100_000);

/// Declares the rules, one line a field, with key, default and bounds of each number. `shares` hold
/// how many of a kind are of each type and sum to 1000, `by_type` one number a type.
macro_rules! disposition_rules {
    (shares { $($(#[$about_share:meta])* $share:ident:
        [$($share_key:literal = $share_default:literal),+];)* }
     by_type { $($(#[$about_set:meta])* $set:ident:
        [$($set_key:literal = $set_default:literal),+], $set_bounds:expr;)* }
     single { $($(#[$about:meta])* $field:ident: $key:literal = $default:literal, $bounds:expr;)* }) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct DispositionRules {
            $($(#[$about_share])* pub $share: [i64; [$($share_default),+].len()],)*
            $($(#[$about_set])* pub $set: [i64; [$($set_default),+].len()],)*
            /// Expander, prudent, matcher: loan offset, term margin, part of its own money invested.
            pub bank_policy: [[i64; 3]; 3],
            $($(#[$about])* pub $field: i64,)*
        }

        impl DispositionRules {
            pub(super) fn read(r: &mut Reader) -> Result<Self, DataError> {
                Ok(Self {
                    $($share: shares(r, [$(($share_key, $share_default)),+])?,)*
                    $($set: [$(number(r, $set_key, $set_default, $set_bounds)?),+],)*
                    bank_policy: bank_policy(r)?,
                    $($field: number(r, $key, $default, $bounds)?,)*
                })
            }
        }
    };
}

disposition_rules! {
    shares {
        /// Trend, value, safe.
        household_investing: ["invest.household_trend_permille" = 300,
            "invest.household_value_permille" = 200, "invest.household_safe_permille" = 500];
        house_investing: ["invest.house_trend_permille" = 300,
            "invest.house_value_permille" = 400, "invest.house_safe_permille" = 300];
        /// Improver, extractor, matcher.
        ruling: ["rule.improver_permille" = 400, "rule.extractor_permille" = 300,
            "rule.matcher_permille" = 300];
        /// Thin margin, stockpiler.
        wholesaler: ["wholesale.thin_permille" = 500, "wholesale.stock_permille" = 500];
        /// Expander, prudent, matcher.
        bank: ["bank.expander_permille" = 400, "bank.prudent_permille" = 300,
            "bank.matcher_permille" = 300];
        /// Undercutter, cartel.
        guild: ["guild.undercut_permille" = 400, "guild.cartel_permille" = 600];
        /// Craft guilds: open, closed.
        craft: ["guild.open_permille" = 500, "guild.closed_permille" = 500];
    }
    by_type {
        /// By ruling type: what a house sets aside for works, of what is above its keep.
        work_permille: ["lord.work_improver_permille" = 800,
            "lord.work_extractor_permille" = 400, "lord.work_matcher_permille" = 500], PERMILLE;
        /// By type of wholesaler: the least margin, and the weeks of sales it holds.
        margin_permille: ["wholesale.margin_thin_permille" = 20,
            "wholesale.margin_stock_permille" = 80], PERMILLE;
        stock_weeks: ["wholesale.weeks_thin" = 4, "wholesale.weeks_stock" = 12], COUNT;
        /// Cautious, normal, bold.
        markup_permille: ["partner.markup_cautious_permille" = 100,
            "partner.markup_normal_permille" = 50, "partner.markup_bold_permille" = 0], PERMILLE;
    }
    single {
        /// A value investor buys at or under the one premium and sells at or over the other.
        value_buy_permille: "invest.value_buy_permille" = 1000, RATIO;
        value_sell_permille: "invest.value_sell_permille" = 1200, RATIO;
        /// The part of its units a seller gives back in a quarter.
        sell_permille: "invest.sell_permille" = 250, PERMILLE;
        /// How far coins put in or taken out count in the week's flow on the stock market.
        flow_weight_permille: "invest.flow_weight_permille" = 250, RATIO;
        /// The part of a week's spending that buys goods; the rest is wages.
        goods_permille: "house.goods_permille" = 600, PERMILLE;
        lend_permille: "house.lend_permille" = 250, PERMILLE;
        /// Weeks of last year's income a house keeps.
        house_keep_weeks: "house.keep_weeks" = 39, COUNT;
        /// The part of what is above the keep that is invested in a quarter.
        invest_permille: "house.invest_permille" = 500, PERMILLE;
        toll_step_permille: "lord.toll_step_permille" = 100, PERMILLE;
        toll_max_steps: "lord.toll_max_steps" = 2, COUNT;
        toll_share_permille: "lord.toll_share_permille" = 300, PERMILLE;
        relief_step_permille: "lord.relief_step_permille" = 250, PERMILLE;
        relief_max_permille: "lord.relief_max_permille" = 500, PERMILLE;
        relief_need_permille: "lord.relief_need_permille" = 900, PERMILLE;
        road_tiles: "lord.road_tiles" = 3, COUNT;
        payback_years: "lord.payback_years" = 8, COUNT;
        farm_share_permille: "lord.farm_share_permille" = 400, PERMILLE;
        /// The king's weight in the national review, of all others together.
        weight_permille: "king.weight_permille" = 500, RATIO;
        project_tilt_permille: "king.project_tilt_permille" = 200, PERMILLE;
        stable_weeks: "crown.stable_weeks" = 13, COUNT;
        repay_permille: "crown.repay_permille" = 500, PERMILLE;
        /// How often a wholesaler halves its margin at most.
        margin_max_steps: "wholesale.margin_max_steps" = 2, COUNT;
        wholesale_keep_weeks: "wholesale.keep_weeks" = 13, COUNT;
        /// The premium over which the fund of a prudent bank buys no new shares.
        prudent_premium_permille: "bank.prudent_premium_permille" = 1100, RATIO;
        premium_step_permille: "guild.premium_step_permille" = 100, PERMILLE;
        premium_max_steps: "guild.premium_max_steps" = 3, COUNT;
        free_ride_permille: "policy.free_ride_permille" = 50, PERMILLE;
    }
}

impl Default for DispositionRules {
    fn default() -> Self {
        Self::read(&mut Reader::new(Vec::new())).expect("the defaults keep their bounds")
    }
}

fn number(
    r: &mut Reader,
    key: &str,
    default: i64,
    (least, most): (i32, i32),
) -> Result<i64, DataError> {
    r.whole(key, default, i64::from(least)..=i64::from(most))
}

fn shares<const N: usize>(r: &mut Reader, types: [(&str, i64); N]) -> Result<[i64; N], DataError> {
    let mut shares = [0; N];
    for (share, (key, default)) in shares.iter_mut().zip(types) {
        *share = number(r, key, default, PERMILLE)?;
    }
    if shares.iter().sum::<i64>() != 1000 {
        let keys = types.map(|(key, _)| key).join(", ");
        return Err(bad(&format!("config.csv: {keys} must sum to 1000.")));
    }
    Ok(shares)
}

/// A matcher takes its loan offset from the other bank, so it has no key of its own.
fn bank_policy(r: &mut Reader) -> Result<[[i64; 3]; 3], DataError> {
    let mut policy = [[0; 3]; 3];
    for (own, (kind, offset, margin, share)) in policy.iter_mut().zip([
        ("expander", Some(-100), 150, 40),
        ("prudent", Some(50), 250, 10),
        ("matcher", None, 200, 20),
    ]) {
        let key = |name: &str| format!("bank.{kind}_{name}_permille");
        if let Some(offset) = offset {
            own[0] = number(r, &key("loan_offset"), offset, LOAN_OFFSET_BOUNDS)?;
        }
        own[1] = number(r, &key("term_margin"), margin, TERM_MARGIN_BOUNDS)?;
        own[2] = number(r, &key("invest_share"), share, INVEST_SHARE_BOUNDS)?;
    }
    Ok(policy)
}
