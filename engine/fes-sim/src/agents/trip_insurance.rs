//! Which merchant guild insures a trip (dispositions design 7.7, U1; regional guilds MG3).
use super::groups::{GroupTable, GuildMembershipTable};
use super::intermediation::tax_books::purse_currency;
use super::regional_guilds::guild_region;
use super::trade_books::TradeBooks;
use crate::context::Services;
use crate::economy::settlement::exchange::{principal_within, ExchangeBudget};
use crate::economy::CurrencyState;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;
use fes_data::config::DispositionRules;

const WHOLE: i64 = 1_000;

/// A guild that insures, and its part of the standard premium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Insurer {
    pub account: Account,
    pub premium_permille: i64,
}

impl Insurer {
    fn guild(&self) -> Option<i32> {
        match self.account {
            Account::Group(guild) => Some(guild),
            _ => None,
        }
    }

    pub fn premium(&self, standard: i64) -> i64 {
        (i128::from(standard) * i128::from(self.premium_permille) / i128::from(WHOLE)) as i64
    }
}

/// The traveller's own merchant guild, and the part of its premium that a member pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Membership {
    pub guild: i32,
    pub pays_permille: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct InsuredTrip<'a> {
    pub from: i32,
    pub to: i32,
    pub own: &'a [Membership],
    /// The standard premium, in the coin of `from`.
    pub premium: i64,
}

/// By group, the part of the standard premium that a merchant guild asks of anyone. `None` for the
/// other groups and for a guild with less than it paid in claims last year.
#[derive(Clone, Debug, Default)]
pub struct GuildOffers(Vec<Option<i64>>);

/// The part of the standard premium that a guild asks now, as in `GuildOffers`.
fn asked_now(world: &WorldState, rules: &DispositionRules, guild: usize) -> Option<i64> {
    let groups = world.get::<GroupTable>();
    let books = world.try_get::<TradeBooks>();
    let (step, reserve) = books.map_or((0, 0), |books| books.insurance_of(guild));
    let able = groups.is_merchant_guild(guild) && groups.cash[guild] >= reserve;
    let off = rules.premium_step_permille.saturating_mul(step);
    able.then(|| WHOLE.saturating_sub(off).max(0))
}

/// The guild that asks least of those at the `ends` of the trip (-1 for none) and the traveller's
/// own, of which one wins a tie; else the lower row does.
fn cheapest(
    asks: impl Fn(i32) -> Option<i64>,
    ends: [i32; 2],
    own: impl IntoIterator<Item = Membership>,
    can_be_paid: impl Fn(&Insurer) -> bool,
) -> Option<Insurer> {
    let own = own.into_iter();
    let own = own.map(|own| (own.guild, own.pays_permille, false));
    let ends = ends.map(|guild| (guild, WHOLE, true));
    let offers = own
        .chain(ends)
        .filter(|&(guild, ..)| guild >= 0)
        .filter_map(|(guild, pays, other)| {
            let insurer = Insurer {
                account: Account::Group(guild),
                premium_permille: asks(guild)? * pays / WHOLE,
            };
            let rank = (insurer.premium_permille, other, guild);
            can_be_paid(&insurer).then_some((rank, insurer))
        });
    let least = offers.min_by_key(|&(rank, _)| rank);
    least.map(|(_, insurer)| insurer)
}

impl GuildOffers {
    pub fn now(world: &WorldState, rules: &DispositionRules) -> Self {
        let guilds = 0..world.get::<GroupTable>().count();
        Self(guilds.map(|guild| asked_now(world, rules, guild)).collect())
    }

    fn asks(&self, guild: i32) -> Option<i64> {
        *self.0.get(guild as usize)?
    }

    /// The insurer of a trip among these offers.
    pub(crate) fn cheapest(
        &self,
        ends: [i32; 2],
        own: Option<Membership>,
        can_be_paid: impl Fn(&Insurer) -> bool,
    ) -> Option<Insurer> {
        cheapest(|guild| self.asks(guild), ends, own, can_be_paid)
    }

    #[cfg(feature = "testing")]
    pub(crate) fn live_values(&self) -> Vec<i64> {
        self.0.iter().map(|offer| offer.unwrap_or(-1)).collect()
    }
}

/// Whether a premium with the fee inside reaches an insurer that keeps another coin, of which the
/// exchange has `available`.
pub(crate) fn crosses(premium: i64, (rate, fee_rate): (Fx, Fx), available: i64) -> bool {
    let there = rate.mul_int(principal_within(premium, fee_rate));
    (1..=available).contains(&there)
}

/// Who insures a trip that starts now; `None` leaves it to the households of its start.
pub fn trip_insurer(
    world: &WorldState,
    services: &Services,
    trip: &InsuredTrip<'_>,
) -> Option<Insurer> {
    let nodes = services.get::<NodeTable>();
    let config = &services.database.config;
    let groups = world.get::<GroupTable>();
    let ends = [trip.from, trip.to].map(|place| {
        let guild = groups.merchant_guild_of(guild_region(nodes, place));
        guild.unwrap_or(-1)
    });
    let home = node_currency(nodes, trip.from);
    let asks = |guild| asked_now(world, &config.dispositions, guild as usize);
    cheapest(asks, ends, trip.own.iter().copied(), |insurer| {
        let there = purse_currency(world, nodes, insurer.account).unwrap_or(home);
        let reserve = || {
            let live = Account::InternationalReserve(there).spendable(world);
            let budget = ExchangeBudget::available_in_world(world, (home, there));
            live.unwrap_or(0).min(budget)
        };
        let rate = world.get::<CurrencyState>();
        let rate = rate.rate(home as usize, there as usize);
        let premium = insurer.premium(trip.premium);
        there == home || crosses(premium, (rate, config.exchange_fee), reserve())
    })
}

/// The player's insurance of a trip from the first to the second of `ends`: the guild that gives it
/// (`None`: the people of the start) and its premium.
pub(crate) fn player_cover(
    world: &WorldState,
    services: &Services,
    (from, to): (i32, i32),
    standard: i64,
) -> (Option<i32>, i64) {
    let trip = InsuredTrip {
        from,
        to,
        own: &player_memberships(world, services),
        premium: standard,
    };
    match trip_insurer(world, services, &trip) {
        Some(insurer) => (insurer.guild(), insurer.premium(standard)),
        None => (None, standard),
    }
}

/// The player's own guilds: every merchant guild paid for this year.
pub fn player_memberships(world: &WorldState, services: &Services) -> Vec<Membership> {
    let discount = services.database.config.guild_insurance_discount;
    let (groups, turn) = (world.get::<GroupTable>(), world.get::<SimClock>().turn);
    let paid = world.get::<GuildMembershipTable>();
    let own = paid.guild.iter().copied();
    let own = own
        .filter(|&guild| paid.is_member(guild, turn) && groups.is_merchant_guild(guild as usize));
    let member = |guild| Membership {
        guild,
        pays_permille: WHOLE - discount.mul_int(WHOLE),
    };
    own.map(member).collect()
}
