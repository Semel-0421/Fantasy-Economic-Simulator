//! Weekly upkeep and dividends of every facility (C# `FacilityUpkeepJob`), the holders' part of the
//! dividends (C# `ShareBook.Snapshot`/`PayHolders`), wages leaving villages and the groups passing
//! dividends on (C# `ProductionSystem.PayWagesAway`, `PassOnDividends`).
use crate::agents::companies::money::pay_owners;
use crate::agents::companies::{is_founded, owner_is_bankrupt};
use crate::agents::credit::BondOffers;
use crate::agents::facilities::closing::heir_of;
use crate::agents::facilities::{OWNER_BANK, OWNER_NPC};
use crate::agents::groups::KIND_STATE_ENTERPRISE;
use crate::agents::money_ledger::{nation_wage_weights, state_account};
use crate::agents::production::job::FullWeek;
use crate::agents::requests::{request_id, Poster, Refund, RequestBoard};
use crate::agents::research::Dues;
use crate::agents::share_capital::{outstanding, pay_for_short, pay_share_holder, ShareIssuer};
use crate::agents::{
    FacilityTable, GroupTable, IncomeTaxState, PurseState, ShareTable, ShortTable,
};
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::mining_rights::FeeSaving;
use crate::stats::{transfer, transfer_from_buffer, Account, Accrual, Record, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::SimulationConfig;
use std::collections::{BTreeMap, HashMap};

#[cfg(test)]
#[path = "upkeep_tests.rs"]
mod tests;

type NationWageWeights = HashMap<i32, (Vec<(i32, i64)>, i128)>;

/// Per-turn upkeep inputs and outputs.
pub struct Upkeep<'a> {
    pub db: &'a GameDatabase,
    pub nodes: &'a NodeTable,
    /// Per node, raw Fx: the share of wages paid there that leaves for the nation's towns.
    pub node_wage_away: &'a [i64],
    pub input_cost: &'a [i64],
    pub output_wage: &'a [i64],
    pub output_worth: &'a [i64],
    pub output_capacity: &'a [i64],
    pub handed: &'a [i64],
    /// The full week of a seasonal facility, else nothing.
    pub(crate) seasonal: &'a [FullWeek],
    /// By facility: whom it pays for its method.
    pub(crate) dues: &'a BTreeMap<usize, Dues>,
    /// By facility: what a mine keeps for its next right.
    pub(crate) fee_savings: &'a BTreeMap<usize, FeeSaving>,
    /// Per group: dividends received this week.
    pub group_dividend: &'a mut [i64],
    pub bankrupt: &'a mut Vec<usize>,
    /// Request escrow given back to facilities short of cash; the caller publishes the events.
    pub refunds: &'a mut Vec<Refund>,
}

pub(super) fn wages_due(base: i64, capacity: i64, handed: i64, output_wage: i64) -> i64 {
    // Integer division truncates the fixed wage once, as in the W2 probe (spec 13.4).
    let fixed = if capacity > 0 {
        base * handed.min(capacity) / capacity
    } else {
        0
    };
    (fixed + output_wage).max(0)
}

/// The cash a facility keeps for its running costs, `week` coins of them a week, before it pays a
/// dividend.
pub(crate) fn dividend_buffer(config: &SimulationConfig, week: i64) -> i64 {
    week * i64::from(config.dividend_buffer_weeks)
}

impl Upkeep<'_> {
    fn take_escrow_back(&mut self, world: &mut WorldState, f: usize) {
        let turn = world.get::<SimClock>().turn;
        for refund in world
            .get_mut::<RequestBoard>()
            .withdraw(Poster::Facility(f as i32))
        {
            let mut escrow = refund.coins;
            transfer_from_buffer(
                world,
                Record {
                    payer: Account::RequestEscrow(request_id(refund.poster, refund.good)),
                    payee: Account::Facility(f as i32),
                    amount: refund.coins,
                    kind: TransferKind::Transfer,
                    turn,
                },
                &mut escrow,
            );
            self.refunds.push(refund);
        }
    }

    fn away_wage_weights<'a>(
        &self,
        world: &WorldState,
        weights: &'a mut NationWageWeights,
        node: i32,
        upkeep: i64,
        away_share: i64,
    ) -> (&'a [(i32, i64)], i128) {
        if upkeep == 0 || away_share <= 0 {
            return (&[], 0);
        }
        let nation = world.get::<PurseState>().node_float[node as usize];
        let (recipients, total) = weights.entry(nation).or_insert_with(|| {
            let recipients = nation_wage_weights(world, self.nodes, &self.db.config, nation);
            let total = recipients
                .iter()
                .map(|&(_, weight)| i128::from(weight))
                .sum();
            (recipients, total)
        });
        (recipients, *total)
    }

    /// What `f` owes for goods that usually cost `worth`.
    fn royalty(&self, f: usize, worth: i64) -> i64 {
        self.dues.get(&f).map_or(0, |dues| dues.on(worth))
    }

    fn pay_dividend(&mut self, world: &mut WorldState, f: usize, amount: i64) {
        let group = world.get::<FacilityTable>().group[f];
        let paid = pay_owner(world, f, amount);
        if group >= 0 {
            self.group_dividend[group as usize] += paid;
        }
    }

    pub fn run(&mut self, world: &mut WorldState) {
        let config = &self.db.config;
        let mut wage_weights = HashMap::new();
        let count = world
            .get::<FacilityTable>()
            .count()
            .min(world.get::<IncomeTaxState>().facility_dividends.len());
        for f in 0..count {
            let facilities = world.get::<FacilityTable>();
            let tier = self.db.facilities[facilities.def_index[f] as usize].tier as usize;
            let node = facilities.node[f];
            let base = config.facility_upkeep[tier] * i64::from(facilities.level[f]);
            let upkeep = wages_due(
                base,
                self.output_capacity[f],
                self.handed[f],
                self.output_wage[f],
            );
            let short_before_refund = facilities.cash[f] < upkeep;
            if short_before_refund {
                self.take_escrow_back(world, f);
            }
            let cash = world.get::<FacilityTable>().cash[f];
            let paid = upkeep.min(cash.max(0));
            let unpaid = upkeep - paid;
            let away_share = self.node_wage_away[node as usize];
            let (recipients, total_weight) =
                self.away_wage_weights(world, &mut wage_weights, node, upkeep, away_share);
            settle_wages(
                world,
                f,
                node,
                (paid, unpaid),
                away_share,
                recipients,
                total_weight,
            );
            let royalty = self.royalty(f, self.output_worth[f]);
            if let Some(dues) = self.dues.get(&f) {
                dues.pay(world, (self.nodes, config), f, royalty);
            }
            let facilities = world.get::<FacilityTable>();
            let owner = facilities.owner[f];
            let saving = self.fee_savings.get(&f).copied().unwrap_or_default();
            let buffer = match self.seasonal[f] {
                FullWeek { cost: 0, .. } => {
                    dividend_buffer(config, upkeep + self.input_cost[f] + royalty)
                }
                week => (week.cost + self.royalty(f, week.worth)) * i64::from(WEEKS_PER_YEAR),
            }
            .saturating_add(saving.part)
            .max(saving.floor);
            let may_pay =
                !short_before_refund && owner == OWNER_NPC && !owner_is_bankrupt(world, f);
            if may_pay && facilities.cash[f] > buffer {
                let dividend =
                    Fx::mul_int_clamped(facilities.cash[f] - buffer, config.dividend_share.raw());
                self.pay_dividend(world, f, dividend);
            }
            let facilities = world.get_mut::<FacilityTable>();
            // Retain the persisted counter for legacy negative cash and incomplete payroll.
            if (unpaid == 0 && facilities.cash[f] >= 0) || owner == OWNER_BANK {
                facilities.negative_cash_weeks[f] = 0;
                continue;
            }
            facilities.negative_cash_weeks[f] += 1;
            if facilities.negative_cash_weeks[f] >= config.facility_bankrupt_weeks {
                self.bankrupt.push(f);
            }
        }
    }
}

/// Pays `amount` of a facility's cash to its owner as a dividend, which its tax year does not
/// count as a loss.
pub(crate) fn pay_owner(world: &mut WorldState, f: usize, amount: i64) -> i64 {
    let (payer, owner) = (Account::Facility(f as i32), heir_of(world, f));
    let paid = transfer(world, payer, owner, amount, TransferKind::Dividend);
    if let Some(year) = world
        .get_mut::<IncomeTaxState>()
        .facility_dividends
        .get_mut(f)
    {
        *year += paid;
    }
    paid
}

fn settle_wages(
    world: &mut WorldState,
    facility: usize,
    node: i32,
    (paid, unpaid): (i64, i64),
    away_share: i64,
    recipients: &[(i32, i64)],
    total_weight: i128,
) {
    let week = world.get::<SimClock>().turn;
    let payer = Account::Facility(facility as i32);
    for (amount, paid) in [(paid, true), (unpaid, false)] {
        if amount == 0 {
            continue;
        }
        let away = if total_weight > 0 {
            Fx::mul_int_clamped(amount, away_share)
        } else {
            0
        };
        let mut settle = |node, amount| {
            let payee = Account::Households(world.household_account_node(node));
            if paid {
                transfer(world, payer, payee, amount, TransferKind::Wage);
            } else {
                world.journal.accrue(Accrual {
                    week,
                    payer,
                    payee,
                    amount,
                    kind: TransferKind::Wage,
                });
            }
        };
        settle(node, amount - away);
        if away > 0 {
            let mut remainder = away;
            for &(recipient, weight) in recipients {
                let share = (i128::from(away) * i128::from(weight) / total_weight) as i64;
                settle(recipient, share);
                remainder -= share;
            }
            settle(recipients[0].0, remainder);
        }
    }
}

/// Before the week's dividends: what each facility with outside holders had paid this year, in
/// order of first appearance (the C# dictionary's insertion order).
pub fn snapshot_dividends(world: &WorldState) -> Vec<(usize, i64)> {
    let shares = world.get::<ShareTable>();
    let year = &world.get::<IncomeTaxState>().facility_dividends;
    let mut seen = vec![false; year.len()];
    let facilities = shares.facility.iter().map(|&f| f as usize);
    facilities
        .filter(|&f| !std::mem::replace(&mut seen[f], true))
        .map(|f| (f, year[f]))
        .collect()
}

/// The (holder, shares) rows of each facility, in table order.
fn holders_by_facility(world: &WorldState) -> HashMap<usize, Vec<(i32, i32)>> {
    let shares = world.get::<ShareTable>();
    let mut holders = HashMap::<_, Vec<_>>::new();
    for r in 0..shares.count() {
        let row = (shares.holder[r], shares.count[r]);
        holders
            .entry(shares.facility[r] as usize)
            .or_default()
            .push(row);
    }
    holders
}

fn holders_of(world: &WorldState, f: usize) -> Vec<(i32, i32)> {
    let shares = world.get::<ShareTable>();
    (0..shares.count())
        .filter(|&r| shares.facility[r] as usize == f)
        .map(|r| (shares.holder[r], shares.count[r]))
        .collect()
}

/// After them: the holders' part of each facility's week of dividends, by shares held over shares
/// outstanding, taken from its owner; the short seller pays the part on shares sold short (K7).
/// Returns what each group that paid holders really paid them.
pub fn pay_holders(
    world: &mut WorldState,
    nodes: &NodeTable,
    banks: &NodeBanks,
    db: &GameDatabase,
    before: &[(usize, i64)],
    week_offers: (&mut BondOffers, i32),
) -> BTreeMap<usize, i64> {
    let (offers, turn) = week_offers;
    let mut holders = None;
    let mut by_group = BTreeMap::new();
    for &(f, was) in before {
        let week = world.get::<IncomeTaxState>().facility_dividends[f] - was;
        if week <= 0 {
            continue;
        }
        let rows = holders
            .get_or_insert_with(|| holders_by_facility(world))
            .remove(&f)
            .unwrap_or_default();
        #[cfg(feature = "testing")]
        assert_eq!(rows, holders_of(world, f), "stale holders of facility {f}");
        let tables = (nodes, banks, db);
        let group = world.get::<FacilityTable>().group[f];
        let (paid, short_paid) = pay_dividend_rows(world, tables, (offers, turn), (f, week), rows);
        if group >= 0 {
            *by_group.entry(group as usize).or_default() += paid;
        }
        if short_paid {
            holders = None;
        }
    }
    by_group
}

/// The holders' part of `week`, a dividend of `f` its owner has received.
pub(crate) fn pay_facility_holders(
    world: &mut WorldState,
    tables: (&NodeTable, &NodeBanks, &GameDatabase),
    offers: (&mut BondOffers, i32),
    (f, week): (usize, i64),
) {
    let rows = holders_of(world, f);
    pay_dividend_rows(world, tables, offers, (f, week), rows);
}

/// `pay_facility_holders` for its holders `rows`; what the owner paid them (nothing to itself),
/// and whether a short seller paid, which may have moved shares.
fn pay_dividend_rows(
    world: &mut WorldState,
    (nodes, banks, db): (&NodeTable, &NodeBanks, &GameDatabase),
    (offers, turn): (&mut BondOffers, i32),
    (f, week): (usize, i64),
    rows: Vec<(i32, i32)>,
) -> (i64, bool) {
    let nation = banks.nation_of(nodes, world.get::<FacilityTable>().node[f]);
    let payer = heir_of(world, f);
    let out = outstanding(world, &db.config, ShareIssuer::Facility(f as i32)).max(1);
    let part = |count: i64| week * count / out;
    // Every seller's short: the player's and the funds' (DEC-152 S3).
    let short: Vec<(i32, i32, i64)> = {
        let shorts = world.get::<ShortTable>();
        shorts
            .rows_of(false, f as i32)
            .into_iter()
            .map(|r| {
                (
                    shorts.seller[r],
                    shorts.bank[r],
                    i64::from(shorts.shares[r]),
                )
            })
            .collect()
    };
    let (mut owed, mut paid) = (Vec::new(), 0);
    for (holder, count) in rows {
        let mut count = i64::from(count);
        if holder == -1 - nation {
            for &(seller, bank, sold) in &short {
                let sold = sold.min(count);
                owed.push(((seller, bank, nation), part(sold)));
                count -= sold;
            }
        }
        paid += pay_share_holder(
            world,
            nation,
            (payer, holder),
            part(count),
            TransferKind::Dividend,
        );
    }
    // Last: a seller may have to sell shares, which the owner buys back with what it has left.
    let r = crate::agents::asset_prices::Refs { db, nodes, banks };
    let short_paid = !owed.is_empty();
    for (payment, amount) in owed {
        pay_for_short(world, offers, (r, turn), payment, amount, true);
    }
    (paid, short_paid)
}

/// Every group passes on its part of the week's dividends. `group_dividend`: what its outside
/// holders left each group (C# `PassOnDividends`).
pub fn pass_on_dividends(
    world: &mut WorldState,
    nodes: &NodeTable,
    banks: &NodeBanks,
    db: &GameDatabase,
    group_dividend: &[i64],
) {
    for (g, &dividend) in group_dividend.iter().enumerate() {
        if dividend != 0 {
            pay_out(world, (nodes, banks, db), g, dividend);
        }
    }
}

/// A group keeps a part of what it took in and passes the rest on; a state enterprise's goes to
/// the state, and that of a founded company to its owners.
pub(crate) fn pay_out(
    world: &mut WorldState,
    (nodes, banks, db): (&NodeTable, &NodeBanks, &GameDatabase),
    g: usize,
    income: i64,
) {
    if is_founded(world, g as i32) {
        return pay_owners(world, &db.config, g as i32, income);
    }
    let groups = world.get::<GroupTable>();
    let node = groups.node[g];
    let (share, payee) = if groups.kind[g] == KIND_STATE_ENTERPRISE {
        let payee = match state_account(nodes, banks, node) {
            Account::BankReserve(nation) => Account::CrownPurse(nation),
            other => other,
        };
        (db.config.state_facility_levy, payee)
    } else {
        (db.config.group_payout_share, Account::Households(node))
    };
    let payer = Account::Group(g as i32);
    let coins = share.mul_int(income);
    transfer(world, payer, payee, coins, TransferKind::Dividend);
}
