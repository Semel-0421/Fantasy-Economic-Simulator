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
    /// The same house when its state sells new bonds: it also offers what it kept for them
    /// (`BondOffers::nobles_state`).
    StateLender(i32),
    /// The crown's purse of a nation.
    Crown(i32),
}

impl Buyer {
    pub(super) fn payer(self) -> Account {
        match self {
            Buyer::Group(g) => Account::Group(g),
            Buyer::Fund(_, bank) => Account::BankFund(bank),
            Buyer::House(node) | Buyer::StateLender(node) => Account::Noble(node),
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
            Buyer::House(node) | Buyer::StateLender(node) => house_holder(node),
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
        self.offer(world, offers).min(self.coins(world))
    }

    /// The part of its coins it set aside this week; a fund offers all it holds at the moment.
    pub(crate) fn offer(self, world: &WorldState, offers: &BondOffers) -> i64 {
        match self {
            Buyer::Group(g) => offers.of_group(g),
            Buyer::Fund(_, bank) if offers.raising.contains(&bank) => 0,
            Buyer::Fund(..) => self.coins(world),
            Buyer::House(node) => offers.nobles[node as usize],
            Buyer::StateLender(node) => {
                offers.nobles[node as usize] + offers.nobles_state[node as usize]
            }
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
        let most = amount.min(self.offer(world, offers));
        let part = transfer(world, self.payer(), payee, most, kind);
        if part == 0 {
            return 0;
        }
        match self {
            Buyer::Group(g) => offers.groups[g as usize] -= part,
            Buyer::Fund(..) => {}
            Buyer::House(node) => offers.nobles[node as usize] -= part,
            Buyer::StateLender(node) => {
                let kept = &mut offers.nobles_state[node as usize];
                let own = part.min(*kept);
                *kept -= own;
                offers.nobles[node as usize] -= part - own;
            }
            Buyer::Crown(nation) => offers.crown[nation as usize] -= part,
        }
        part
    }
}

/// The nation's funds, the one with more coins first (lower row on a tie).
pub(crate) fn fund_buyers(world: &WorldState, nation: i32) -> Vec<Buyer> {
    let Some(funds) = world.try_get::<FundTable>() else {
        return Vec::new();
    };
    let banks = world.get::<PrivateBanks>();
    let mut rows: Vec<usize> = (0..funds.count())
        .filter(|&i| banks.nation_of(funds.bank[i]) == nation)
        .collect();
    let coins = |i: usize| funds.coins[funds.bank[i] as usize];
    rows.sort_by_key(|&i| (std::cmp::Reverse(coins(i)), i));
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
    resale: bool,
) -> Vec<Buyer> {
    let nodes = &world.get::<PurseState>().nation_nodes;
    let Some(nodes) = nodes.get(nation as usize) else {
        return Vec::new();
    };
    let (company, royal) = (issuer >= 0, world.account_nation_node(nation));
    let offered = |column: &[i64], row: i32| column.get(row as usize).is_some_and(|&c| c > 0);
    let new_state = !company && !resale;
    let houses = nodes.iter().copied().filter(|&n| {
        offered(&offers.nobles, n) && (company || n != royal)
            || new_state && offered(&offers.nobles_state, n)
    });
    let house = if new_state {
        Buyer::StateLender
    } else {
        Buyer::House
    };
    let crown = (company && offered(&offers.crown, nation)).then_some(Buyer::Crown(nation));
    houses.map(house).chain(crown).collect()
}
