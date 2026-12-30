//! National credibility (Plan 4c, spec 5.1b, E2–E8): NPC groups entrust coins to their national
//! bank's custody; the share of their placeable money they keep there, averaged over a year, is
//! the nation's figure, and it relieves the spread on its bonds (E7, in `credit_system`).
use super::credibility::Credibility;
use super::credibility_math::{
    counted, custody_move, custody_share, custody_target, entrusted_share, loss_rate, player_part,
    yearly_average,
};
use crate::agents::banks::change_group_claim;
use crate::agents::bond_desk::group_buys;
use crate::agents::groups::{
    group_start_cash, GroupTable, KIND_POSTAL_BANK, KIND_STATE_ENTERPRISE, KIND_TRADE_BANK,
};
use crate::agents::private_banks::lender::LenderId;
use crate::agents::private_banks::term::{advertised_rate, best_bank, TermBuckets, TermDeposits};
use crate::agents::{AgentTable, BankState, FacilityTable, LoanTable, NpcLoanTable};
use crate::agents::{PrivateBanks, PurseState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::SimulationConfig;
use std::collections::HashMap;

/// The 52-week deposits the custody share is read against (4a T8).
const NPC_TERM_WEEKS: i32 = 52;
/// `bank_npc`'s first merchant borrower id.
const MERCHANT_BASE: i32 = 1 << 28;

/// E2: the nation a group may entrust at, or none. A group that buys under 4a T8, that is not a
/// state enterprise or a bank, at the nation of its node.
pub fn entrusts_at(world: &WorldState, group: usize) -> Option<i32> {
    let groups = world.get::<GroupTable>();
    let kind = groups.kind[group];
    if !group_buys(world, group)
        || matches!(
            kind,
            KIND_STATE_ENTERPRISE | KIND_POSTAL_BANK | KIND_TRADE_BANK
        )
    {
        return None;
    }
    let purses = world.get::<PurseState>();
    let nation = purses.node_float[groups.node[group] as usize];
    ((nation as usize) < purses.nation_count && nation >= 0).then_some(nation)
}

/// The group a loan's borrower belongs to: its facility's or its merchant's; −1 for none.
fn borrower_group(world: &WorldState, borrower: i32) -> i32 {
    if borrower >= MERCHANT_BASE {
        let a = (borrower - MERCHANT_BASE) as usize;
        world
            .get::<AgentTable>()
            .group
            .get(a)
            .copied()
            .unwrap_or(-1)
    } else {
        world
            .get::<FacilityTable>()
            .group
            .get(borrower as usize)
            .copied()
            .unwrap_or(-1)
    }
}

/// E5: Σ (balance − interest) of the NPC loans of each group's facilities and merchant rows, by
/// group and lender, read in one pass over the loans.
pub struct GroupDebts(HashMap<(i32, i32), i64>);

impl GroupDebts {
    pub fn of(world: &WorldState) -> Self {
        let loans = world.get::<NpcLoanTable>();
        let mut owed = HashMap::new();
        for l in 0..loans.count() {
            let group = borrower_group(world, loans.borrower[l]);
            *owed.entry((group, loans.lender[l])).or_default() +=
                loans.balance[l] - loans.interest[l];
        }
        Self(owed)
    }

    /// The group's to the nation's national bank.
    pub fn at(&self, group: usize, nation: i32) -> i64 {
        let key = (group as i32, LenderId::national(nation).0);
        self.0.get(&key).copied().unwrap_or(0)
    }
}

/// E6: Σ (balance − interest) of the player's loans from `nation`'s national bank.
pub fn player_debt(world: &WorldState, nation: i32) -> i64 {
    let loans = world.get::<LoanTable>();
    let lender = LenderId::national(nation).0;
    (0..loans.count())
        .filter(|&l| loans.lender[l] == lender)
        .map(|l| loans.balance[l] - loans.interest[l])
        .sum()
}

/// What each group holds in time deposits, by group and bank, read in one pass over the deposits.
pub struct GroupDeposits(HashMap<(i32, i32), i64>);

impl GroupDeposits {
    pub fn of(world: &WorldState) -> Self {
        let mut held = HashMap::new();
        let (Some(buckets), Some(deposits)) = (
            world.try_get::<TermBuckets>(),
            world.try_get::<TermDeposits>(),
        ) else {
            return Self(held);
        };
        for r in 0..deposits.count() {
            if let Account::Group(group) = deposits.holder[r] {
                let bank = buckets.bank[deposits.bucket[r] as usize];
                *held.entry((group, bank)).or_default() += deposits.principal[r];
            }
        }
        Self(held)
    }

    /// The group's at both of the nation's banks.
    fn at(&self, world: &WorldState, group: usize, nation: i32) -> i64 {
        let Some(banks) = world.try_get::<PrivateBanks>() else {
            return 0;
        };
        let held = |bank| self.0.get(&(group as i32, bank)).copied().unwrap_or(0);
        banks.of_nation(nation).into_iter().map(held).sum()
    }
}

/// The keep level of 4a T8: `bond_group_keep_times` × the group's start cash.
pub fn keep_level(world: &WorldState, config: &SimulationConfig, group: usize) -> i64 {
    let kind = world.get::<GroupTable>().kind[group];
    i64::from(config.bond_group_keep_times) * group_start_cash(config, kind)
}

/// The group's cash over (spare) and under (short) its keep level.
fn spare_and_short(world: &WorldState, config: &SimulationConfig, group: usize) -> (i64, i64) {
    let keep = keep_level(world, config, group);
    let cash = world.get::<GroupTable>().cash[group];
    ((cash - keep).max(0), (keep - cash).max(0))
}

/// E4: the group's custody, its time deposits at the nation's banks and its spare money.
fn placeable(
    world: &WorldState,
    config: &SimulationConfig,
    deposits: &GroupDeposits,
    group: usize,
    nation: i32,
) -> i64 {
    let bank = world.get::<BankState>();
    let claim = if bank.group_custody_nation.get(group) == Some(&nation) {
        bank.group_custody[group]
    } else {
        0
    };
    claim + deposits.at(world, group, nation) + spare_and_short(world, config, group).0
}

/// Takes `coins` of the group's claim out to its cash. Refused (0) when the group now stands on
/// another continent than the nation holding the claim: coins never cross currencies here.
fn take_out(world: &mut WorldState, group: usize, coins: i64) -> i64 {
    let at = world.get::<BankState>().group_custody_nation[group];
    let purses = world.get::<PurseState>();
    let node = world.get::<GroupTable>().node[group] as usize;
    if purses.continent_of(purses.node_float[node] as usize) != purses.continent_of(at as usize) {
        return 0;
    }
    let paid = transfer(
        world,
        Account::NationalCustody(at),
        Account::Group(group as i32),
        coins,
        TransferKind::Withdraw,
    );
    change_group_claim(world, group, at, -paid);
    paid
}

/// All coins the group has in custody go home.
pub(crate) fn empty_custody(world: &mut WorldState, group: usize) {
    let bank = world.try_get::<BankState>();
    let claim = bank.and_then(|bank| bank.group_custody.get(group).copied());
    if let Some(claim) = claim.filter(|&claim| claim > 0) {
        take_out(world, group, claim);
    }
}

/// E2, E4, weekly, for every group that may entrust or holds a claim. `placing` is what
/// `depositors` gave before the move; returns what each group paid in, by group index.
pub fn move_custody(
    world: &mut WorldState,
    config: &SimulationConfig,
    placing: &[(Account, i32, i64)],
    deposits: &GroupDeposits,
) -> Vec<i64> {
    let groups = world.get::<GroupTable>().count();
    world.get_mut::<BankState>().sync_claims(groups);
    let mut paid_in = vec![0; groups];
    let mut amount = vec![0; groups];
    for &(holder, _, a) in placing {
        if let Account::Group(g) = holder {
            amount[g as usize] = a;
        }
    }
    let k = &config.credibility;
    for g in 0..groups {
        let home = entrusts_at(world, g);
        let (claim, at) = {
            let bank = world.get::<BankState>();
            (bank.group_custody[g], bank.group_custody_nation[g])
        };
        if home.is_none() && claim == 0 {
            continue;
        }
        let Some(nation) = home.filter(|&n| claim == 0 || at == n) else {
            // It may no longer entrust, or its claim is at another nation: all of it goes home.
            take_out(world, g, claim);
            continue;
        };
        let n = nation as usize;
        let (behind, share) = {
            let cred = world.get::<Credibility>();
            (cred.behind_now[n] != 0, cred.custody_share[n])
        };
        let (_, short) = spare_and_short(world, config, g);
        let target = if behind {
            0
        } else {
            custody_target(share, placeable(world, config, deposits, g, nation))
        };
        let step = custody_move(
            claim,
            target,
            amount[g],
            short,
            behind,
            k.custody_flight_permille,
        );
        if step < 0 {
            take_out(world, g, -step);
        } else if step > 0 {
            let paid = transfer(
                world,
                Account::Group(g as i32),
                Account::NationalCustody(nation),
                step,
                TransferKind::Deposit,
            );
            change_group_claim(world, g, nation, paid);
            paid_in[g] = paid;
        }
    }
    paid_in
}

/// E5, E6, weekly after the moves: each nation's entrusted share and the sums of section 6.
pub fn count_entrusted(
    world: &mut WorldState,
    config: &SimulationConfig,
    deposits: &GroupDeposits,
) {
    let nations = world.get::<Credibility>().nation_count();
    let groups = world.get::<GroupTable>().count();
    let mut custody = vec![0i64; nations];
    let mut money = vec![0i64; nations];
    let mut netted = vec![0i64; nations];
    let mut cap = vec![0i64; nations];
    let debts = GroupDebts::of(world);
    for g in 0..groups {
        let Some(nation) = entrusts_at(world, g) else {
            continue;
        };
        let n = nation as usize;
        let bank = world.get::<BankState>();
        let claim = if bank.group_custody_nation.get(g) == Some(&nation) {
            bank.group_custody[g]
        } else {
            0
        };
        let place = placeable(world, config, deposits, g, nation);
        let (c, p) = counted(claim, place, debts.at(g, nation));
        custody[n] += c;
        money[n] += p;
        netted[n] += claim - c;
        cap[n] = cap[n].max(place);
    }
    let principal = term_principal(world, nations);
    for n in 0..nations {
        let nation = n as i32;
        let deposit = world.get::<BankState>().player_deposit[n];
        let debt = player_debt(world, nation);
        let net = (deposit - debt).max(0);
        let part = player_part(deposit, debt, cap[n]);
        let cred = world.get_mut::<Credibility>();
        cred.entrusted_sum[n] += entrusted_share(custody[n] + part, money[n] + part);
        cred.entrusted_weeks[n] += 1;
        cred.group_custody_sum[n] += custody[n];
        cred.player_custody_sum[n] += part;
        cred.placeable_sum[n] += money[n] + part;
        cred.player_cut_sum[n] += net - part;
        cred.debt_netted_sum[n] += netted[n] + deposit.max(0) - net;
        cred.behind_weeks[n] += i32::from(cred.behind_now[n]);
        cred.term_principal_sum[n] += principal[n];
    }
}

/// The principal of the time deposits held at each nation's two banks.
fn term_principal(world: &WorldState, nations: usize) -> Vec<i64> {
    let mut out = vec![0; nations];
    let (Some(banks), Some(buckets), Some(deposits)) = (
        world.try_get::<PrivateBanks>(),
        world.try_get::<TermBuckets>(),
        world.try_get::<TermDeposits>(),
    ) else {
        return out;
    };
    for r in 0..deposits.count() {
        let bank = buckets.bank[deposits.bucket[r] as usize];
        let nation = banks.nation_of(bank);
        if (0..nations as i32).contains(&nation) {
            out[nation as usize] += deposits.principal[r];
        }
    }
    out
}

/// E5, E3, E8: the D0 step right after `update_credibility`. National credibility is the year's
/// average; the custody share of the new year is fixed from the best 52-week rate and the loss
/// rate of the year just ended; the sums are kept as last year's figures and cleared.
pub fn update_national_credibility(world: &mut WorldState, config: &SimulationConfig) {
    let nations = world.get::<Credibility>().nation_count();
    let full = config.credibility.custody_full_yield_permille;
    for n in 0..nations {
        let nation = n as i32;
        let best = match world.try_get::<PrivateBanks>() {
            Some(_) if world.try_get::<TermBuckets>().is_some() => {
                let bank = best_bank(world, config, nation, NPC_TERM_WEEKS);
                advertised_rate(world, config, bank, NPC_TERM_WEEKS).mul_int(1000)
            }
            _ => 0,
        };
        let cred = world.get_mut::<Credibility>();
        let weeks = cred.entrusted_weeks[n];
        cred.national[n] = yearly_average(cred.entrusted_sum[n], weeks).clamp(0, 1000);
        let average = yearly_average(cred.term_principal_sum[n], weeks);
        let loss = loss_rate(cred.term_written_off[n], average);
        cred.custody_share[n] = custody_share(best, loss, full);
        cred.last_net_yield[n] = (best - loss).clamp(0, full);
        cred.last_loss_rate[n] = loss;
        cred.last_group_custody[n] = yearly_average(cred.group_custody_sum[n], weeks);
        cred.last_player_custody[n] = yearly_average(cred.player_custody_sum[n], weeks);
        cred.last_placeable[n] = yearly_average(cred.placeable_sum[n], weeks);
        cred.last_player_cut[n] = yearly_average(cred.player_cut_sum[n], weeks);
        cred.last_debt_netted[n] = yearly_average(cred.debt_netted_sum[n], weeks);
        cred.last_behind_weeks[n] = cred.behind_weeks[n];
        cred.entrusted_sum[n] = 0;
        cred.entrusted_weeks[n] = 0;
        cred.term_written_off[n] = 0;
        cred.term_principal_sum[n] = 0;
        cred.group_custody_sum[n] = 0;
        cred.player_custody_sum[n] = 0;
        cred.placeable_sum[n] = 0;
        cred.player_cut_sum[n] = 0;
        cred.debt_netted_sum[n] = 0;
        cred.behind_weeks[n] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::private_banks::term::open_deposit;

    #[test]
    fn a_groups_deposits_are_summed_as_the_rows_are() {
        let mut sim = crate::stats::journal_tests::fixture();
        for week in 0..6 {
            sim.step().unwrap();
            let ctx = sim.context_mut();
            let config = &ctx.services.database.config;
            let world = &mut ctx.world;
            for (g, bank) in [(0, 0), (0, 1), (1, 0), (0, 0)] {
                let bank = world.get::<PrivateBanks>().of_nation(0)[bank];
                world.get_mut::<GroupTable>().cash[g as usize] = 10_000;
                let coins = 100 + week;
                open_deposit(
                    world,
                    config,
                    Account::Group(g),
                    bank,
                    NPC_TERM_WEEKS,
                    coins,
                );
            }
            let summed = GroupDeposits::of(world);
            let (banks, buckets, rows) = (
                world.get::<PrivateBanks>(),
                world.get::<TermBuckets>(),
                world.get::<TermDeposits>(),
            );
            let nations = world.get::<PurseState>().nation_count;
            for place in 0..world.get::<GroupTable>().count() * nations {
                let (g, nation) = (place / nations, (place % nations) as i32);
                let of_rows = |&bank: &i32| rows.held(buckets, Account::Group(g as i32), bank);
                let held: i64 = banks.of_nation(nation).iter().map(of_rows).sum();
                assert_eq!(summed.at(world, g, nation), held, "group {g} at {nation}");
            }
            assert!(summed.at(world, 0, 0) >= 3 * 100);
        }
    }
}
