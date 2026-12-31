//! How a king fills the treasury, and what the state owes him and its nobles for it (dispositions
//! design G10 to G14). These loans are no bonds: no rule of money, credit or default reads them.
use super::fiscal::Fiscal;
use crate::agents::asset_prices::Refs;
use crate::agents::credit::BondOffers;
use crate::agents::credit_system::BondRate;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::{self, permille};
use crate::agents::local_rule::{held_back, keep, LocalRule};
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::private_banks::fund::coins_of;
use crate::agents::{BankState, NobleState};
use crate::context::{Services, SimContext};
use crate::stats::{read_account_code, transfer, write_account_code, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;
use std::collections::BTreeSet;
use std::sync::Arc;

/// One row for each nation, lender and form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateLoan {
    pub nation: i32,
    pub lender: Account,
    pub principal: i64,
    /// Added up week by week. It has no date, so it is never late.
    pub interest: i64,
    pub bears_interest: bool,
    /// The lender is short and wants its coins first.
    pub asked: bool,
}

impl StateLoan {
    fn owed(&self) -> i64 {
        self.principal + self.interest
    }

    /// Whether a saved row can stand in a world of that many nations and nodes.
    pub(crate) fn is_sound(&self, nations: usize, nodes: usize) -> bool {
        let known = match self.lender {
            Account::CrownPurse(nation) => nation == self.nation,
            Account::Noble(node) => (0..nodes as i32).contains(&node),
            _ => false,
        };
        known
            && (0..nations as i32).contains(&self.nation)
            && self.principal >= 0
            && self.interest >= 0
            && self
                .principal
                .checked_add(self.interest)
                .is_some_and(|owed| owed > 0)
            && (self.bears_interest || self.interest == 0)
    }

    pub(crate) fn key(&self) -> (i32, Account, bool) {
        (self.nation, self.lender, self.bears_interest)
    }

    /// The sum that a payment of `kind` lowers.
    fn sum_of(&mut self, kind: TransferKind) -> &mut i64 {
        match kind {
            TransferKind::Interest => &mut self.interest,
            _ => &mut self.principal,
        }
    }

    pub(crate) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.nation);
        write_account_code(self.lender, w);
        let _ = w.write_i64(self.principal);
        let _ = w.write_i64(self.interest);
        for flag in [self.bears_interest, self.asked] {
            let _ = w.write_u8(u8::from(flag));
        }
    }

    pub(crate) fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let flag = |r: &mut DotNetReader| match r.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(IoError::InvalidLength),
        };
        Ok(Self {
            nation: r.read_i32()?,
            lender: read_account_code(r)?,
            principal: r.read_i64()?,
            interest: r.read_i64()?,
            bears_interest: flag(r)?,
            asked: flag(r)?,
        })
    }
}

fn king_of(ctx: &SimContext, nation: i32) -> i32 {
    let s = &ctx.services;
    s.get::<NodeBanks>()
        .nation_node(s.get::<NodeTable>(), nation)
}

/// G10, G13: moves `wanted` coins into the treasury, as far as the king has them: the crown's
/// purse, which sells what it invested before it falls short, then the royal house's above its
/// keep. Returns the coins and notes what is still lacking.
pub(crate) fn fill_treasury(ctx: &mut SimContext, nation: i32, wanted: i64) -> i64 {
    let (n, wanted) = (nation as usize, wanted.max(0));
    let (king, purse) = (king_of(ctx, nation), Account::CrownPurse(nation));
    let short = wanted - coins_of(&ctx.world, purse);
    if short > 0 {
        investing::sell_for_treasury(ctx, nation, short);
    }
    let db = Arc::clone(&ctx.services.database);
    let world = &mut ctx.world;
    let form = world.get::<Dispositions>().ruler(king);
    let from_crown = give(world, (nation, form), purse, wanted);
    let house = Account::Noble(king);
    let spare = coins_of(world, house) - held_back(world, &db.config, king);
    let from_house = give(world, (nation, form), house, spare.min(wanted - from_crown));
    world.get_mut::<Fiscal>().crown_granted[n] += from_crown;
    world.get_mut::<LocalRule>().short_after_king[n] = wanted - from_crown - from_house;
    from_crown + from_house
}

/// The king's coins in the form his type gives them.
fn give(world: &mut WorldState, (nation, form): (i32, Ruling), from: Account, most: i64) -> i64 {
    let coins = most.min(coins_of(world, from)).max(0);
    match form {
        Ruling::Improver => {
            let treasury = Account::BankReserve(nation);
            transfer(world, from, treasury, coins, TransferKind::CrownGrant)
        }
        Ruling::Matcher => lend(world, nation, from, coins, false),
        Ruling::Extractor => lend(world, nation, from, coins, true),
    }
}

/// Lends the treasury up to `coins`; returns what was paid.
pub(crate) fn lend(
    world: &mut WorldState,
    nation: i32,
    lender: Account,
    coins: i64,
    bears_interest: bool,
) -> i64 {
    let treasury = Account::BankReserve(nation);
    let paid = transfer(world, lender, treasury, coins, TransferKind::CrownLoan);
    if paid <= 0 {
        return 0;
    }
    let loans = &mut world.get_mut::<LocalRule>().loans;
    let key = (nation, lender, bears_interest);
    match loans.iter_mut().find(|loan| loan.key() == key) {
        Some(loan) => loan.principal += paid,
        None => loans.push(StateLoan {
            nation,
            lender,
            principal: paid,
            interest: 0,
            bears_interest,
            asked: false,
        }),
    }
    paid
}

/// The coins a treasury with that excess lacks for its target and its arrears.
fn lacking(world: &WorldState, nation: i32, excess: i64) -> i64 {
    let arrears = world.get::<Fiscal>().arrears[nation as usize];
    arrears.saturating_sub(excess).max(0)
}

/// G14: what the king left lacking, as far as the treasury still lacks it, is shared by the nobles
/// of one nation whose week it is, each up to its part (`part_for_state`), so that their order makes
/// no difference. An extractor keeps its share for new bonds of the state, the others lend it
/// without interest. `showing`: those that save for something that shows.
pub(crate) fn help_state(
    world: &mut WorldState,
    offers: &mut BondOffers,
    Refs { db, nodes, banks }: Refs,
    (nation, houses): (i32, &[i32]),
    showing: &BTreeSet<i32>,
) {
    let short = left_by_king(world, Refs { db, nodes, banks }, nation);
    let part =
        |&house: &i32| part_for_state(world, &db.config, (nation, house), showing.contains(&house));
    let parts: Vec<i64> = houses.iter().map(part).collect();
    for (&house, coins) in houses.iter().zip(split_by_sums(short, &parts)) {
        if world.get::<Dispositions>().ruler(house) == Ruling::Extractor {
            offers.nobles_state[house as usize] = coins;
        } else {
            lend(world, nation, Account::Noble(house), coins, false);
        }
    }
}

/// What the king left lacking, as far as the treasury still lacks it.
fn left_by_king(world: &WorldState, Refs { db, nodes, banks }: Refs, nation: i32) -> i64 {
    let excess = raw_state_excess(world, nodes, banks, &db.config, nation);
    let left = world.get::<LocalRule>().short_after_king[nation as usize];
    left.min(lacking(world, nation, excess))
}

/// What a noble who saves for something that shows leaves in its purse for its state (building race
/// design BC3): all it could be asked for in its week of the quarter.
pub(crate) fn left_to_state(world: &WorldState, s: &Services, house: i32) -> i64 {
    let r = Refs {
        db: &s.database,
        nodes: s.get(),
        banks: s.get(),
    };
    let nation = r.banks.nation_of(r.nodes, house);
    if nation < 0 {
        return 0;
    }
    let part = part_for_state(world, &r.db.config, (nation, house), true);
    part.min(left_by_king(world, r, nation))
}

/// The most a noble gives the state in a quarter, of what it has above its keep and has not set
/// aside; what it saves for something that shows lowers the part only where nothing else is left.
/// The royal house gives through the king, and a matcher whose lord broke their contract nothing.
fn part_for_state(
    world: &WorldState,
    config: &SimulationConfig,
    (nation, house): (i32, i32),
    shows: bool,
) -> i64 {
    let matches = world.get::<Dispositions>().ruler(house) == Ruling::Matcher;
    let broken = matches && !world.get::<NobleState>().contract_holds[house as usize];
    if broken || house == world.account_nation_node(nation) {
        return 0;
    }
    let coins = coins_of(world, Account::Noble(house));
    let free = (coins - held_back(world, config, house)).max(0);
    let base = if shows {
        coins - keep(world, config, house)
    } else {
        free
    };
    permille(base.max(0), config.dispositions.lend_permille).min(free)
}

/// Whether the house wants its loans back before the others.
pub(crate) fn ask_back(world: &mut WorldState, house: i32, asks: bool) {
    let loans = world.get_mut::<LocalRule>().loans.iter_mut();
    let own = loans.filter(|loan| loan.lender == Account::Noble(house));
    own.for_each(|loan| loan.asked = asks);
}

/// Pays up to `coins` of what the treasury owes: first the lenders who asked, and in each group
/// the interest before the principal, split by the sums. Returns the coins paid.
pub(crate) fn repay(world: &mut WorldState, nation: i32, coins: i64) -> i64 {
    let mut left = coins.max(0);
    for asked in [true, false] {
        for kind in [TransferKind::Interest, TransferKind::CrownLoan] {
            left -= repay_part(world, (nation, asked), kind, left);
        }
    }
    let loans = &mut world.get_mut::<LocalRule>().loans;
    loans.retain(|loan| loan.owed() > 0);
    coins.max(0) - left
}

/// One turn of `repay`: the interest or the principal of the lenders who asked, or of the others.
fn repay_part(
    world: &mut WorldState,
    (nation, asked): (i32, bool),
    kind: TransferKind,
    coins: i64,
) -> i64 {
    let loans = world.get_mut::<LocalRule>().loans.iter_mut().enumerate();
    let (rows, sums): (Vec<usize>, Vec<i64>) = loans
        .filter(|(_, loan)| (loan.nation, loan.asked) == (nation, asked))
        .map(|(row, loan)| (row, *loan.sum_of(kind)))
        .unzip();
    let mut spent = 0;
    for (row, part) in rows.into_iter().zip(split_by_sums(coins, &sums)) {
        let lender = world.get::<LocalRule>().loans[row].lender;
        let paid = transfer(world, Account::BankReserve(nation), lender, part, kind);
        *world.get_mut::<LocalRule>().loans[row].sum_of(kind) -= paid;
        if kind == TransferKind::Interest && matches!(lender, Account::CrownPurse(_)) {
            // The close has read the crown's income of this week already.
            world.get_mut::<Fiscal>().crown_received[nation as usize] += paid;
        }
        spent += paid;
    }
    spent
}

/// Up to the whole of `sums`: each its part rounded down, the coins left to the first rows.
fn split_by_sums(coins: i64, sums: &[i64]) -> Vec<i64> {
    let total: i128 = sums.iter().map(|&sum| i128::from(sum)).sum();
    let coins = i128::from(coins).min(total);
    let part = |&sum: &i64| (coins * i128::from(sum) / total.max(1)) as i64;
    let mut parts: Vec<i64> = sums.iter().map(part).collect();
    let mut left = coins as i64 - parts.iter().sum::<i64>();
    for (part, &sum) in parts.iter_mut().zip(sums) {
        let more = i64::from(left > 0 && *part < sum);
        *part += more;
        left -= more;
    }
    parts
}

/// What the treasury owes, interest included: to the king's two purses and to the nobles.
pub fn owed(world: &WorldState, nodes: &NodeTable, banks: &NodeBanks, nation: i32) -> (i64, i64) {
    let king = Account::Noble(banks.nation_node(nodes, nation));
    let loans = world.get::<LocalRule>().loans.iter();
    let sums = loans.filter(|loan| loan.nation == nation).map(|loan| {
        let by_king = matches!(loan.lender, Account::CrownPurse(_)) || loan.lender == king;
        if by_king {
            (loan.owed(), 0)
        } else {
            (0, loan.owed())
        }
    });
    sums.fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1))
}

fn accrue(world: &mut WorldState, config: &SimulationConfig, nation: i32) {
    let rate = BondRate::of(world, config, !nation);
    let loans = world.get_mut::<LocalRule>().loans.iter_mut();
    for loan in loans.filter(|loan| loan.nation == nation && loan.bears_interest) {
        loan.interest += rate.weekly(loan.principal);
    }
}

/// The treasury's week: the king fills what it is short of its target and its arrears (G10). After
/// enough weeks in which it needed nobody, a part of what it has above goes to its lenders (G12).
pub(crate) fn close_week(ctx: &mut SimContext, nation: i32) {
    let n = nation as usize;
    let db = Arc::clone(&ctx.services.database);
    let rules = &db.config.dispositions;
    accrue(&mut ctx.world, &db.config, nation);
    let s = &ctx.services;
    let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    let excess = raw_state_excess(&ctx.world, nodes, banks, &db.config, nation);
    let arrears = ctx.world.get::<Fiscal>().arrears[n];
    let held = ctx.world.get::<BankState>().held(n);
    let short = lacking(&ctx.world, nation, excess);
    fill_treasury(ctx, nation, short);
    let world = &mut ctx.world;
    let weeks = &mut world.get_mut::<LocalRule>().stable_weeks[n];
    let stable = excess >= 0 && arrears == 0 && !held;
    *weeks = if stable { weeks.saturating_add(1) } else { 0 };
    if stable && i64::from(*weeks) >= rules.stable_weeks {
        let part = i128::from(excess) * i128::from(rules.repay_permille) / 1000;
        repay(world, nation, part as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::split_by_sums;

    #[test]
    fn the_rounding_goes_to_the_first_rows() {
        assert_eq!(split_by_sums(100, &[1_000, 1_000, 1_000]), [34, 33, 33]);
        assert_eq!(split_by_sums(5, &[0, 2, 2, 2]), [0, 2, 2, 1]);
        assert_eq!(split_by_sums(9, &[3, 0, 4]), [3, 0, 4]);
        assert_eq!(split_by_sums(5, &[0, 0]), [0, 0]);
        let large = [i64::MAX / 2, i64::MAX / 2];
        assert_eq!(split_by_sums(i64::MAX - 1, &large), large);
    }
}
