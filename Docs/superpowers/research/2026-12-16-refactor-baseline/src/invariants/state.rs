//! Sign and consistency checks of the bank, the loans, the auctions and every cash balance.
use super::{fail, Check};
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::facilities::OWNER_BANK;
use fes_sim::agents::{
    AgentTable, AuctionTable, BankState, FacilityTable, LoanTable, MarginState, NpcLoanTable,
    PurseState, TraderLoans,
};
use fes_sim::economy::{CurrencyState, HouseholdCash};
use fes_sim::stats::Account;
use fes_sim::WorldState;
use std::collections::BTreeSet;

/// Every bank column has one entry per nation or continent; reserves and deposits are not
/// negative; the coin supply handed to the banks is between zero and the coin supply; a ship in
/// custody names a nation, and an attached one a live player loan.
pub fn bank(world: &WorldState) -> Check {
    let bank = world.get::<BankState>();
    let purses = world.get::<PurseState>();
    let (nations, continents) = (purses.nation_count, purses.continent_count);
    let supply = &world.get::<CurrencyState>().coin_supply;
    if bank.reserve.len() != nations
        || bank.player_deposit.len() != nations
        || bank.international_reserve.len() != continents
        || bank.distributed_supply.len() != continents
        || supply.len() != continents
    {
        return fail(format!(
            "column lengths {} {} {} {} {} for {nations} nations and {continents} continents",
            bank.reserve.len(),
            bank.player_deposit.len(),
            bank.international_reserve.len(),
            bank.distributed_supply.len(),
            supply.len()
        ));
    }
    for n in 0..nations {
        if bank.reserve[n] < 0 || bank.player_deposit[n] < 0 {
            return fail(format!(
                "nation {n}: reserve {}, player deposit {}",
                bank.reserve[n], bank.player_deposit[n]
            ));
        }
    }
    for c in 0..continents {
        let (held, handed) = (bank.international_reserve[c], bank.distributed_supply[c]);
        if held < 0 || !(0..=supply[c]).contains(&handed) {
            return fail(format!(
                "continent {c}: international reserve {held}, distributed supply {handed}, coin supply {}",
                supply[c]
            ));
        }
    }
    let loans = world.get::<LoanTable>();
    for ship in &bank.seized_ships {
        let nation_ok = (0..nations as i32).contains(&ship.nation);
        if !nation_ok || (ship.attached && !loans.nation.contains(&ship.nation)) {
            return fail(format!(
                "ship in custody without its nation or loan: {ship:?}"
            ));
        }
    }
    Ok(())
}

/// The common shape of a loan row: something is owed, the instalment is positive, what is due now
/// is between zero and the balance, and the overdue count is not negative.
fn loan_row(balance: i64, weekly: i64, due: i64, overdue: i32) -> bool {
    balance > 0 && weekly > 0 && (0..=balance).contains(&due) && overdue >= 0
}

/// Player loans (at most one per nation), NPC loans (at most one per borrower, the borrower an
/// existing facility or merchant), the margin call turn and the trader loan columns.
pub fn loans(world: &WorldState, now: i32) -> Check {
    let nations = world.get::<PurseState>().nation_count as i32;
    let loans = world.get::<LoanTable>();
    let mut seen = BTreeSet::new();
    for l in 0..loans.count() {
        let nation = loans.nation[l];
        let row = loan_row(
            loans.balance[l],
            loans.weekly_payment[l],
            loans.due[l],
            loans.overdue_weeks[l],
        );
        if !row || !(0..nations).contains(&nation) || !seen.insert(nation) {
            return fail(format!(
                "player loan {l}: nation {nation} (repeated or unknown), balance {}, weekly {}, due {}, overdue {}",
                loans.balance[l], loans.weekly_payment[l], loans.due[l], loans.overdue_weeks[l]
            ));
        }
    }
    let called = world.get::<MarginState>().called_turn;
    if called < -1 || called > now {
        return fail(format!("margin called at turn {called}, now {now}"));
    }
    let npc = world.get::<NpcLoanTable>();
    let facilities = world.get::<FacilityTable>().count() as i32;
    let merchants = world.get::<AgentTable>().count() as i32;
    let merchant_base = merchant_borrower(0);
    let mut seen = BTreeSet::new();
    for l in 0..npc.count() {
        let (borrower, nation) = (npc.borrower[l], npc.nation[l]);
        let exists = if borrower >= merchant_base {
            borrower - merchant_base < merchants
        } else {
            (0..facilities).contains(&borrower)
        };
        let row = loan_row(
            npc.balance[l],
            npc.weekly_payment[l],
            npc.due[l],
            npc.overdue_weeks[l],
        );
        if !row || !exists || !(0..nations).contains(&nation) || !seen.insert(borrower) {
            return fail(format!(
                "NPC loan {l}: borrower {borrower} (repeated or unknown), nation {nation}, balance {}, weekly {}, due {}, overdue {}",
                npc.balance[l], npc.weekly_payment[l], npc.due[l], npc.overdue_weeks[l]
            ));
        }
    }
    if let Some(trader) = world.try_get::<TraderLoans>() {
        let columns = [
            ("owed_households", &trader.owed_households),
            ("interest_households", &trader.interest_households),
            ("owed_bank", &trader.owed_bank),
            ("interest_bank", &trader.interest_bank),
        ];
        for (name, column) in columns {
            if let Some(at) = column.iter().position(|&v| v < 0) {
                return fail(format!("trader loans {name}[{at}] = {}", column[at]));
            }
        }
    }
    Ok(())
}

/// Each auction sells one existing bank-owned facility, once, for a nation's bank, with
/// non-negative prices; and every bank-owned facility is up for auction.
pub fn auctions(world: &WorldState) -> Check {
    let nations = world.get::<PurseState>().nation_count as i32;
    let facilities = world.get::<FacilityTable>();
    let auctions = world.get::<AuctionTable>();
    let mut selling = BTreeSet::new();
    for a in 0..auctions.count() {
        let (f, nation) = (auctions.facility[a], auctions.nation[a]);
        let owner = facilities.owner.get(f as usize).copied();
        if f < 0 || owner != Some(OWNER_BANK) {
            return fail(format!(
                "auction {a}: facility {f} has owner {owner:?}, not the bank"
            ));
        }
        if !selling.insert(f) {
            return fail(format!("auction {a}: facility {f} is auctioned twice"));
        }
        if !(0..nations).contains(&nation)
            || auctions.reserve_price[a] < 0
            || auctions.player_bid[a] < 0
            || auctions.for_player_loan[a] > 2
        {
            return fail(format!(
                "auction {a} of facility {f}: nation {nation}, reserve price {}, player bid {}, loan flag {}",
                auctions.reserve_price[a], auctions.player_bid[a], auctions.for_player_loan[a]
            ));
        }
    }
    for f in 0..facilities.count() {
        if facilities.owner[f] == OWNER_BANK && !selling.contains(&(f as i32)) {
            return fail(format!("facility {f} is bank-owned with no auction"));
        }
    }
    Ok(())
}

/// No holder of coins has a negative balance (households, merchants, facilities, groups, ventures,
/// nobles, the player, banks, escrows, tax holds), and the counters next to them are not negative.
pub fn cash(world: &WorldState) -> Check {
    if let Some((account, balance)) = Account::balances(world).find(|&(_, balance)| balance < 0) {
        return fail(format!("{account:?} holds {balance}"));
    }
    let households = world.get::<HouseholdCash>();
    for (node, (&cash, &spent)) in households.cash.iter().zip(&households.spent).enumerate() {
        if cash < 0 || spent < 0 {
            return fail(format!("households {node}: cash {cash}, spent {spent}"));
        }
    }
    let facilities = world.get::<FacilityTable>();
    if let Some(f) = facilities.negative_cash_weeks.iter().position(|&w| w < 0) {
        return fail(format!("facility {f}: negative-cash weeks below zero"));
    }
    let merchants = world.get::<AgentTable>();
    if let Some(a) = merchants.negative_cash_weeks.iter().position(|&w| w < 0) {
        return fail(format!("merchant {a}: negative-cash weeks below zero"));
    }
    if let Some(p) = world.get::<PurseState>().float.iter().position(|&v| v < 0) {
        return fail(format!("purse {p}: negative float"));
    }
    Ok(())
}
