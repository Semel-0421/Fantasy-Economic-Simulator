//! Who buys bonds and shares with an account of its own: groups, funds, safe houses and kings.
use super::bond_desk::group_holder;
use super::credit::BondOffers;
use super::investing::{crown_holder, house_holder};
use super::private_banks::fund::{coins_of, fund_holder, FundTable};
use super::private_banks::PrivateBanks;
use super::purses::PurseState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;

/// Who pays for a security and whose offer it draws down.
#[derive(Clone, Copy)]
pub(crate) enum Buyer {
    Group(i32),
    Fund(usize, i32),
    /// The house seated at a node.
    House(i32),
    /// The crown's purse of a nation.
    Crown(i32),
}

impl Buyer {
    pub(super) fn payer(self) -> Account {
        match self {
            Buyer::Group(g) => Account::Group(g),
            Buyer::Fund(_, bank) => Account::BankFund(bank),
            Buyer::House(node) => Account::Noble(node),
            Buyer::Crown(nation) => Account::CrownPurse(nation),
        }
    }

    /// Its id as a share holder.
    pub(super) fn share_holder(self) -> i32 {
        match self {
            Buyer::Group(g) => g,
            _ => self.bond_holder(),
        }
    }

    /// Its id as a bond holder.
    pub(super) fn bond_holder(self) -> i32 {
        match self {
            Buyer::Group(g) => group_holder(g),
            Buyer::Fund(_, bank) => fund_holder(bank),
            Buyer::House(node) => house_holder(node),
            Buyer::Crown(nation) => crown_holder(nation),
        }
    }

    /// How it pays another holder for a bond. For a house or crown that is no spending and no
    /// income of its own, so it has a kind apart whichever side it is on.
    pub(super) fn resale_kind(self, seller: Account) -> TransferKind {
        let sovereign = |of| matches!(of, Account::Noble(_) | Account::CrownPurse(_));
        if sovereign(self.payer()) || sovereign(seller) {
            TransferKind::BondSale
        } else {
            TransferKind::Transfer
        }
    }

    pub(super) fn coins(self, world: &WorldState) -> i64 {
        coins_of(world, self.payer())
    }

    /// Its offer, as far as its coins still go.
    pub(crate) fn available(self, world: &WorldState, offers: &BondOffers) -> i64 {
        self.offer(offers).min(self.coins(world))
    }

    pub(crate) fn offer(self, offers: &BondOffers) -> i64 {
        match self {
            Buyer::Group(g) => offers.of_group(g),
            Buyer::Fund(i, _) => offers.funds[i],
            Buyer::House(node) => offers.nobles[node as usize],
            Buyer::Crown(nation) => offers.crown[nation as usize],
        }
    }

    /// Pays `amount` (at most its offer) to `payee`, drawing down its offer.
    pub(crate) fn pay(
        self,
        world: &mut WorldState,
        offers: &mut BondOffers,
        (payee, amount): (Account, i64),
        kind: TransferKind,
    ) -> i64 {
        let part = transfer(
            world,
            self.payer(),
            payee,
            amount.min(self.offer(offers)),
            kind,
        );
        if part == 0 {
            return 0;
        }
        match self {
            Buyer::Group(g) => offers.groups[g as usize] -= part,
            Buyer::Fund(i, _) => offers.funds[i] -= part,
            Buyer::House(node) => offers.nobles[node as usize] -= part,
            Buyer::Crown(nation) => offers.crown[nation as usize] -= part,
        }
        part
    }
}

/// What a fund offers is what it holds. Once this week's offers are built, whoever moves the funds'
/// coins past them calls this again.
pub(crate) fn offer_fund_coins(offers: &mut BondOffers, world: &WorldState, turn: i32) {
    if offers.turn == turn {
        offers.funds = world.try_get::<FundTable>().map_or(Vec::new(), |funds| {
            let coins = |&bank: &i32| funds.coins[bank as usize];
            funds.bank.iter().map(coins).collect()
        });
    }
}

/// The nation's funds, the one with more coins first (lower row on a tie).
pub(crate) fn fund_buyers(world: &WorldState, offers: &BondOffers, nation: i32) -> Vec<Buyer> {
    let Some(funds) = world.try_get::<FundTable>() else {
        return Vec::new();
    };
    let banks = world.get::<PrivateBanks>();
    let mut rows: Vec<usize> = (0..funds.count())
        .filter(|&i| banks.nation_of(funds.bank[i]) == nation)
        .collect();
    rows.sort_by_key(|&i| (std::cmp::Reverse(offers.funds[i]), i));
    rows.into_iter()
        .map(|i| Buyer::Fund(i, funds.bank[i]))
        .collect()
}

/// The nation's houses with coins on offer, then its crown. The king's house and the crown's purse
/// lend companies only: with a state's bond the crown would lend to itself.
pub(super) fn purse_buyers(
    world: &WorldState,
    offers: &BondOffers,
    nation: i32,
    issuer: i32,
) -> Vec<Buyer> {
    let nodes = &world.get::<PurseState>().nation_nodes;
    let Some(nodes) = nodes.get(nation as usize) else {
        return Vec::new();
    };
    let (company, royal) = (issuer >= 0, world.account_nation_node(nation));
    let offered = |column: &[i64], row: i32| column.get(row as usize).is_some_and(|&c| c > 0);
    let houses = nodes.iter().copied();
    let houses = houses.filter(|&n| offered(&offers.nobles, n) && (company || n != royal));
    let crown = (company && offered(&offers.crown, nation)).then_some(Buyer::Crown(nation));
    houses.map(Buyer::House).chain(crown).collect()
}
