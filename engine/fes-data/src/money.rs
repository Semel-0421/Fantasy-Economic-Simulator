//! The least amounts the rules hold, in silver: 1 gold is 100 silver, and every amount of money is
//! counted in silver. Each is one gold, what it was before the engine counted in silver; each
//! stands alone so that balancing can move it alone. The least market price is `price.min`.
use fes_core::Fx;

pub const SILVER_PER_GOLD: i64 = 100;

/// A good's price at a grade, and a market cell's first price.
pub const LEAST_GOOD_PRICE: i64 = SILVER_PER_GOLD;
/// The anchor price a demand curve is read at.
pub const LEAST_ANCHOR: i64 = SILVER_PER_GOLD;
/// The weekly pull of a price toward its anchor.
pub const LEAST_PRICE_PULL: i64 = SILVER_PER_GOLD;
/// A market at this price or under gets no wholesale bid.
pub const MOST_PRICE_WITHOUT_BID: i32 = SILVER_PER_GOLD as i32;
/// What a dealer keeps of a resale before its other costs.
pub const LEAST_DEALER_MARGIN: i32 = SILVER_PER_GOLD as i32;
/// What a dealer too short of coins for its bid pays for one last unit.
pub const LEAST_LAST_BID: i64 = SILVER_PER_GOLD;
/// What a supply contract pays over the price at its source.
pub const LEAST_SUPPLY_MARKUP: i64 = SILVER_PER_GOLD;

/// The start premium of a request.
pub const LEAST_REQUEST_PREMIUM: i64 = SILVER_PER_GOLD;
/// The weekly rise of a request's reward.
pub const LEAST_REQUEST_RISE: i64 = SILVER_PER_GOLD;
/// What a facility keeps of an aid's gain when it asks for the aid.
pub const LEAST_AID_GAIN: i64 = SILVER_PER_GOLD;

/// The charge of a route of the map data that charges at all.
pub const LEAST_ROUTE_CHARGE: i64 = SILVER_PER_GOLD;
/// The charge of a trail.
pub const LEAST_TRAIL_CHARGE: i64 = SILVER_PER_GOLD;

/// The weekly principal of a company's bond.
pub const LEAST_COMPANY_PRINCIPAL: i64 = SILVER_PER_GOLD;
/// The weekly principal of a nation's bond.
pub const LEAST_STATE_PRINCIPAL: i64 = SILVER_PER_GOLD;
/// What a buyer, on the mean, must leave of a bond sale before it lacks buyers.
pub const LEAST_BOND_GAP: i64 = SILVER_PER_GOLD;
/// A buyer's part of a bond sale; a smaller one stays unsold.
pub const LEAST_BOND_PART: i64 = SILVER_PER_GOLD;
/// What a household or a group puts into a time deposit; less stays in its purse.
pub const LEAST_DEPOSIT: i64 = SILVER_PER_GOLD;
/// What a loan takes from a bucket of time deposits it draws on; less comes from the bank's own
/// coins.
pub const LEAST_TERM_LOAN_PART: i64 = SILVER_PER_GOLD;
/// What a debt costs in the coins of its creditor.
pub const LEAST_DEBT_COST: i64 = SILVER_PER_GOLD;
/// What a far payment costs in home coins.
pub const LEAST_EXCHANGE_COST: i64 = SILVER_PER_GOLD;

/// What a group takes out of the custody of a nation behind on its bill each week.
pub const LEAST_CUSTODY_FLIGHT: i64 = SILVER_PER_GOLD;

pub const LEAST_LAND_PRICE: i64 = SILVER_PER_GOLD;
pub const LEAST_SHARE_PRICE: i64 = SILVER_PER_GOLD;
pub const LEAST_VENTURE_PRICE: i64 = SILVER_PER_GOLD;
/// What a unit of a fund with none out costs.
pub const FIRST_FUND_UNIT_PRICE: Fx = Fx::from_int(SILVER_PER_GOLD);
