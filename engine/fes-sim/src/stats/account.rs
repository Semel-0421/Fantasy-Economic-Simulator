use crate::agents::groups::{KIND_GUILD, KIND_STATE_ENTERPRISE};
use crate::agents::requests::{request_id, Poster};
use crate::agents::{
    AgentTable, BankState, FacilityTable, GroupTable, NobleState, PlayerState, PurseState,
    RequestBoard, VentureTable,
};
use crate::economy::HouseholdCash;
use crate::world::WorldState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Account {
    Households(i32),
    Merchant(i32),
    Facility(i32),
    Group(i32),
    Venture(i32),
    Noble(i32),
    Player(i32),
    Float(i32),
    BankReserve(i32),
    InternationalReserve(i32),
    RequestEscrow(i32),
    Genesis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sector {
    S2,
    S11,
    S12,
    S13,
    S14,
    S15,
}

impl Account {
    pub fn sector(&self, groups: &GroupTable) -> Sector {
        match *self {
            Self::Group(id) => match groups.kind[id as usize] {
                KIND_GUILD => Sector::S15,
                KIND_STATE_ENTERPRISE => Sector::S13,
                _ => Sector::S11,
            },
            Self::Merchant(_) | Self::Facility(_) | Self::Venture(_) | Self::RequestEscrow(_) => {
                Sector::S11
            }
            Self::InternationalReserve(_) => Sector::S12,
            Self::BankReserve(_) | Self::Genesis => Sector::S13,
            Self::Households(_) | Self::Noble(_) | Self::Player(_) => Sector::S14,
            Self::Float(_) => Sector::S11,
        }
    }

    /// The accounting seat. A merchant's cash remains in its home currency while abroad.
    /// Genesis has no geographic location.
    pub fn node(&self, world: &WorldState) -> i32 {
        match *self {
            Self::Households(node) => world.household_account_node(node),
            Self::Noble(node) => node,
            Self::Merchant(id) => world.get::<AgentTable>().home[id as usize],
            Self::Facility(id) => world.get::<FacilityTable>().node[id as usize],
            Self::Group(id) => world.get::<GroupTable>().node[id as usize],
            Self::Venture(id) => world.get::<VentureTable>().port[id as usize],
            Self::Player(continent) => world.account_continent_node(continent),
            Self::InternationalReserve(continent) => world.account_international_bank(continent),
            Self::BankReserve(nation) => world.account_nation_node(nation),
            Self::Float(id) => {
                let purses = world.get::<PurseState>();
                if (id as usize) < purses.nation_count {
                    world.account_nation_node(id)
                } else {
                    world.account_continent_node(purses.continent_of(id as usize))
                }
            }
            Self::RequestEscrow(id) if id < 0 => !id,
            Self::RequestEscrow(id) => match crate::agents::requests::poster_for_request_id(id) {
                Poster::Town(node) => node,
                Poster::Facility(facility) => world.get::<FacilityTable>().node[facility as usize],
            },
            Self::Genesis => -1,
        }
    }

    /// Bond and settlement cash is pooled by posting node while the board holds it.
    pub(crate) fn request_pending(node: i32) -> Self {
        Self::RequestEscrow(!node)
    }

    pub(super) fn canonical(self, world: &WorldState) -> Self {
        match self {
            Self::Households(node) => Self::Households(world.household_account_node(node)),
            _ => self,
        }
    }

    /// Enumerate real currency holders, including household cash awaiting settlement.
    pub fn balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        fn column(
            values: &[i64],
            account: fn(i32) -> Account,
        ) -> impl Iterator<Item = (Account, i64)> + '_ {
            values
                .iter()
                .enumerate()
                .map(move |(id, &value)| (account(id as i32), value))
        }

        let households = world.get::<HouseholdCash>();
        let bank = world.get::<BankState>();
        let board = world.get::<RequestBoard>();
        households
            .cash
            .iter()
            .zip(&households.spent)
            .enumerate()
            .map(|(node, (&cash, &spent))| (Self::Households(node as i32), cash + spent))
            .chain(column(&world.get::<AgentTable>().cash, Self::Merchant))
            .chain(column(&world.get::<FacilityTable>().cash, Self::Facility))
            .chain(column(&world.get::<GroupTable>().cash, Self::Group))
            .chain(column(&world.get::<VentureTable>().cash, Self::Venture))
            .chain(column(&world.get::<NobleState>().cash, Self::Noble))
            .chain(column(&world.get::<PlayerState>().coins, Self::Player))
            .chain(column(&world.get::<PurseState>().float, Self::Float))
            .chain(column(&bank.reserve, Self::BankReserve))
            .chain(column(
                &bank.international_reserve,
                Self::InternationalReserve,
            ))
            .chain(board.requests().iter().map(|request| {
                (
                    Self::RequestEscrow(request_id(request.poster, request.good)),
                    request.escrow,
                )
            }))
            .chain(
                board
                    .pending_coins_by_node()
                    .map(|(node, amount)| (Self::request_pending(node), amount)),
            )
    }
}
