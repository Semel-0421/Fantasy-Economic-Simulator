use crate::agents::buildings::BuildingState;
use crate::agents::groups::{KIND_GUILD, KIND_POSTAL_BANK, KIND_STATE_ENTERPRISE, KIND_TRADE_BANK};
use crate::agents::private_banks::fund::FundTable;
use crate::agents::private_banks::term::TermBuckets;
use crate::agents::receipts::escrowed_coins;
use crate::agents::requests::{poster_for_request_id, request_id, Poster};
use crate::agents::{
    AgentTable, BankState, BillRoom, ContractTable, CustodyTable, FacilityTable, GroupTable,
    MoneyOrders, NobleState, PlayerState, PrivateBanks, PurseState, RequestBoard, VentureTable,
};
use crate::economy::fiscal::Fiscal;
use crate::economy::hoards::{HouseholdHoards, PlayerHoards};
use crate::economy::HouseholdCash;
use crate::world::WorldState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    ContractEscrow(i32),
    Genesis,
    /// National treasury cash set aside for one company's tax settlement.
    CompanyTaxHold(i32),
    /// Old-currency cash locked by a headquarters relocation.
    RelocationCash(i32),
    /// Coins a nation's bank keeps for its depositors and may neither spend nor lend.
    NationalCustody(i32),
    /// A private bank's customer accounts, by the bank's group; its own capital is `Group`.
    /// Demand deposits.
    BankVault(i32),
    /// Time-deposit coins that are not out on loan.
    BankTerm(i32),
    /// The coins of the bank's public fund.
    BankFund(i32),
    /// The reserve behind the bills the bank guaranteed.
    BankGuarantee(i32),
    /// Money orders on their way.
    PostalTransit(i32),
    /// Coins a nation has set aside for bond service (Plan 4c package C1b, A4).
    DebtFund(i32),
    /// Income of the crown's assets: the privy purse beside the state's wallet (8a).
    CrownPurse(i32),
    /// Coins the households of a node keep out of circulation (Plan 4c H1).
    HouseholdHoard(i32),
    /// Coins of a continent the player keeps out of circulation.
    PlayerHoard(i32),
    /// The chest for the poor that the temples of a node keep. It belongs neither to the lord nor to
    /// the state.
    PoorChest(i32),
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

/// The part of the money aggregates a coin balance belongs to (C14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyClass {
    /// Coins outside the banks.
    Outside,
    /// Coins a bank keeps for a depositor who may take them at once.
    Demand,
    /// A bank's own coins, the state's reserve among them: no money.
    BankOwn,
    /// Coins kept out of circulation (Plan 4c H1): no money either.
    Hoarded,
}

impl Account {
    pub(crate) fn company_tax_hold(world: &WorldState, group: i32, nation: i32) -> Self {
        let nations = i32::try_from(world.get::<PurseState>().nation_count).expect("nation count");
        assert!((0..nations).contains(&nation));
        assert!((group as usize) < world.get::<GroupTable>().count());
        let id = group
            .checked_mul(nations)
            .and_then(|base| base.checked_add(nation))
            .expect("company tax hold ID fits i32");
        Self::CompanyTaxHold(id)
    }

    pub(crate) fn company_tax_hold_owner(self, world: &WorldState) -> Option<(i32, i32)> {
        let Self::CompanyTaxHold(id) = self else {
            return None;
        };
        let nations = i32::try_from(world.try_get::<PurseState>()?.nation_count).ok()?;
        if id < 0 || nations == 0 {
            return None;
        }
        let (group, nation) = (id / nations, id % nations);
        ((group as usize) < world.try_get::<GroupTable>()?.count()).then_some((group, nation))
    }

    /// Where a positive balance of the account stands in the money aggregates.
    pub(crate) fn money_class(self, groups: &GroupTable) -> MoneyClass {
        match self {
            Self::NationalCustody(_) | Self::BankVault(_) | Self::PostalTransit(_) => {
                MoneyClass::Demand
            }
            Self::BankReserve(_)
            | Self::DebtFund(_)
            | Self::CrownPurse(_)
            | Self::InternationalReserve(_)
            | Self::BankGuarantee(_)
            | Self::BankTerm(_)
            | Self::BankFund(_) => MoneyClass::BankOwn,
            Self::HouseholdHoard(_) | Self::PlayerHoard(_) => MoneyClass::Hoarded,
            Self::Group(id) if crate::agents::groups::is_bank(groups.kind[id as usize]) => {
                MoneyClass::BankOwn
            }
            Self::Households(_)
            | Self::Player(_)
            | Self::Noble(_)
            | Self::Merchant(_)
            | Self::Facility(_)
            | Self::Group(_)
            | Self::Venture(_)
            | Self::Float(_)
            | Self::RequestEscrow(_)
            | Self::ContractEscrow(_)
            | Self::Genesis
            | Self::CompanyTaxHold(_)
            | Self::RelocationCash(_)
            | Self::PoorChest(_) => MoneyClass::Outside,
        }
    }

    pub fn sector(&self, groups: &GroupTable) -> Sector {
        match *self {
            Self::Group(id) => match groups.kind[id as usize] {
                KIND_GUILD => Sector::S15,
                KIND_STATE_ENTERPRISE => Sector::S13,
                KIND_POSTAL_BANK | KIND_TRADE_BANK => Sector::S12,
                _ => Sector::S11,
            },
            Self::Merchant(_)
            | Self::Facility(_)
            | Self::Venture(_)
            | Self::RequestEscrow(_)
            | Self::ContractEscrow(_)
            | Self::RelocationCash(_) => Sector::S11,
            Self::InternationalReserve(_)
            | Self::NationalCustody(_)
            | Self::BankVault(_)
            | Self::BankTerm(_)
            | Self::BankFund(_)
            | Self::BankGuarantee(_)
            | Self::PostalTransit(_) => Sector::S12,
            Self::BankReserve(_)
            | Self::Genesis
            | Self::CompanyTaxHold(_)
            | Self::DebtFund(_)
            | Self::CrownPurse(_) => Sector::S13,
            Self::Households(_)
            | Self::Noble(_)
            | Self::Player(_)
            | Self::HouseholdHoard(_)
            | Self::PlayerHoard(_) => Sector::S14,
            Self::Float(_) => Sector::S11,
            Self::PoorChest(_) => Sector::S15,
        }
    }

    /// The accounting seat. A merchant's cash remains in its home currency while abroad.
    /// Genesis has no geographic location.
    pub fn node(&self, world: &WorldState) -> i32 {
        match *self {
            Self::Households(node) | Self::HouseholdHoard(node) | Self::PoorChest(node) => {
                world.household_account_node(node)
            }
            Self::Noble(node) => node,
            Self::Merchant(id) => world.get::<AgentTable>().home[id as usize],
            Self::Facility(id) => world.get::<FacilityTable>().node[id as usize],
            Self::Group(id)
            | Self::BankVault(id)
            | Self::BankTerm(id)
            | Self::BankFund(id)
            | Self::BankGuarantee(id)
            | Self::PostalTransit(id) => world.get::<GroupTable>().node[id as usize],
            Self::Venture(id) => world.get::<VentureTable>().port[id as usize],
            Self::Player(continent) | Self::PlayerHoard(continent) => {
                world.account_continent_node(continent)
            }
            Self::InternationalReserve(continent) => world.account_international_bank(continent),
            Self::BankReserve(nation)
            | Self::NationalCustody(nation)
            | Self::DebtFund(nation)
            | Self::CrownPurse(nation) => world.account_nation_node(nation),
            Self::CompanyTaxHold(_) => {
                let (_, nation) = self
                    .company_tax_hold_owner(world)
                    .expect("valid tax hold ID");
                world.account_nation_node(nation)
            }
            Self::Float(id) => {
                let purses = world.get::<PurseState>();
                if (id as usize) < purses.nation_count {
                    world.account_nation_node(id)
                } else {
                    world.account_continent_node(purses.continent_of(id as usize))
                }
            }
            Self::RequestEscrow(id) if id < 0 => !id,
            Self::RequestEscrow(id) => match poster_for_request_id(id) {
                Poster::Town(node) => node,
                Poster::Facility(facility) => world.get::<FacilityTable>().node[facility as usize],
                Poster::Site(site) => {
                    let orderer = world.get::<BuildingState>().orderer(site);
                    orderer.expect("a site that has ordered").place
                }
            },
            Self::ContractEscrow(id) => {
                world.get::<ContractTable>().intermediation.escrows[&id].node
            }
            Self::RelocationCash(id) => world
                .get::<ContractTable>()
                .relocations
                .account_node(id)
                .expect("existing relocation cash account"),
            Self::Genesis => -1,
        }
    }

    /// Whose coins an escrow holds: the party of a contract or the builder of a site.
    pub(crate) fn principal(self, world: &WorldState) -> Self {
        match self {
            Self::ContractEscrow(id) => {
                let escrows = &world.get::<ContractTable>().intermediation.escrows;
                escrows.get(&id).map_or(self, |escrow| escrow.principal)
            }
            Self::RequestEscrow(id) if id >= 0 => match poster_for_request_id(id) {
                Poster::Site(site) => world.get::<BuildingState>().builder(site),
                Poster::Facility(_) | Poster::Town(_) => self,
            },
            _ => self,
        }
    }

    /// Bond and settlement cash is pooled by posting node while the board holds it.
    pub(crate) fn request_pending(node: i32) -> Self {
        Self::RequestEscrow(!node)
    }

    pub(crate) fn canonical(self, world: &WorldState) -> Self {
        match self {
            Self::Households(node) => Self::Households(world.household_account_node(node)),
            Self::HouseholdHoard(node) => Self::HouseholdHoard(world.household_account_node(node)),
            Self::PoorChest(node) => Self::PoorChest(world.household_account_node(node)),
            _ => self,
        }
    }

    pub(super) fn is_relocation_cash(self) -> bool {
        matches!(self, Self::RelocationCash(_))
    }

    pub fn spendable(self, world: &WorldState) -> Option<i64> {
        let id = |id| usize::try_from(id).ok();
        match self {
            Self::Households(node) => {
                let cash = &world.get::<HouseholdCash>().cash;
                cash.get(id(node)?)?;
                cash.get(id(world.household_account_node(node))?)
            }
            Self::Merchant(n) => world.get::<AgentTable>().cash.get(id(n)?),
            Self::Facility(n) => world.get::<FacilityTable>().cash.get(id(n)?),
            Self::Group(n) => world.get::<GroupTable>().cash.get(id(n)?),
            Self::Venture(n) => world.get::<VentureTable>().cash.get(id(n)?),
            Self::Noble(n) => world.get::<NobleState>().cash.get(id(n)?),
            Self::Player(n) => world.get::<PlayerState>().coins.get(id(n)?),
            Self::BankReserve(n) => world.get::<BankState>().reserve.get(id(n)?),
            Self::NationalCustody(n) => world.get::<BankState>().national_custody.get(id(n)?),
            Self::BankVault(n) => world.try_get::<CustodyTable>()?.vault.get(id(n)?),
            Self::BankGuarantee(n) => {
                let trade = &world.try_get::<PrivateBanks>()?.trade;
                let nation = trade.iter().position(|&bank| bank == n)?;
                world.try_get::<BillRoom>()?.reserve.get(nation)
            }
            Self::PostalTransit(n) => {
                let postal = &world.try_get::<PrivateBanks>()?.postal;
                let nation = postal.iter().position(|&bank| bank == n)?;
                world.try_get::<MoneyOrders>()?.transit.get(nation)
            }
            Self::HouseholdHoard(_) | Self::PlayerHoard(_) | Self::PoorChest(_) => {
                return self.laid_by(world)
            }
            Self::BankTerm(n) => world.try_get::<TermBuckets>()?.coins.get(id(n)?),
            Self::BankFund(n) => world.try_get::<FundTable>()?.coins.get(id(n)?),
            Self::CompanyTaxHold(id) => {
                self.company_tax_hold_owner(world)?;
                return Some(
                    world
                        .try_get::<ContractTable>()?
                        .company_tax
                        .hold_balances()
                        .get(&id)
                        .copied()
                        .unwrap_or(0),
                );
            }
            Self::InternationalReserve(n) => {
                world.get::<BankState>().international_reserve.get(id(n)?)
            }
            Self::ContractEscrow(id) => world
                .try_get::<ContractTable>()?
                .intermediation
                .escrows
                .get(&id)
                .map(|escrow| &escrow.balance),
            _ => None,
        }
        .copied()
    }

    /// The coins in a hoard or a chest for the poor.
    fn laid_by(self, world: &WorldState) -> Option<i64> {
        let (balance, holder) = match self {
            Self::HouseholdHoard(node) => (
                &world.try_get::<HouseholdHoards>()?.hoards.balance,
                world.household_account_node(node),
            ),
            Self::PlayerHoard(c) => (&world.try_get::<PlayerHoards>()?.hoards.balance, c),
            Self::PoorChest(node) => (
                &world.try_get::<BuildingState>()?.chest,
                world.household_account_node(node),
            ),
            _ => return None,
        };
        balance.get(usize::try_from(holder).ok()?).copied()
    }

    /// The private banks' time deposit and fund coins that are not 0.
    fn time_and_fund_balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        let term = world.try_get::<TermBuckets>().map_or(&[][..], |t| &t.coins);
        let funds = world.try_get::<FundTable>().map_or(&[][..], |f| &f.coins);
        indexed(term, Self::BankTerm)
            .chain(indexed(funds, Self::BankFund))
            .filter(|&(_, coins)| coins != 0)
    }

    /// The debt service funds and the crown purses that are not 0.
    pub(crate) fn fiscal_balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        let fiscal = world.try_get::<Fiscal>();
        let fund = fiscal.map_or(&[][..], |f| &f.fund);
        let crown = fiscal.map_or(&[][..], |f| &f.crown);
        indexed(fund, Self::DebtFund)
            .chain(indexed(crown, Self::CrownPurse))
            .filter(|&(_, coins)| coins != 0)
    }

    /// The households' and the player's hoards that are not 0.
    pub(crate) fn hoard_balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        let households = world.try_get::<HouseholdHoards>();
        let player = world.try_get::<PlayerHoards>();
        let households = households.map_or(&[][..], |h| &h.hoards.balance);
        let player = player.map_or(&[][..], |h| &h.hoards.balance);
        indexed(households, Self::HouseholdHoard)
            .chain(indexed(player, Self::PlayerHoard))
            .filter(|&(_, coins)| coins != 0)
    }

    /// The chests for the poor that are not empty.
    pub(crate) fn chest_balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        let state = world.try_get::<BuildingState>();
        indexed(state.map_or(&[], |state| &state.chest), Self::PoorChest)
            .filter(|&(_, coins)| coins != 0)
    }

    /// Enumerate real currency holders, including household cash awaiting settlement.
    pub fn balances(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        let households = world.get::<HouseholdCash>();
        let bank = world.get::<BankState>();
        let board = world.get::<RequestBoard>();
        households
            .cash
            .iter()
            .zip(&households.spent)
            .enumerate()
            .map(|(node, (&cash, &spent))| (Self::Households(node as i32), cash + spent))
            .chain(indexed(&world.get::<AgentTable>().cash, Self::Merchant))
            .chain(indexed(&world.get::<FacilityTable>().cash, Self::Facility))
            .chain(indexed(&world.get::<GroupTable>().cash, Self::Group))
            .chain(indexed(&world.get::<VentureTable>().cash, Self::Venture))
            .chain(indexed(&world.get::<NobleState>().cash, Self::Noble))
            .chain(
                world
                    .opening_reserve
                    .into_iter()
                    .flat_map(|reserve| reserve.balances()),
            )
            .chain(
                indexed(&world.get::<PlayerState>().coins, Self::Player)
                    .zip(0..)
                    .map(|((player, coins), c)| (player, coins + escrowed_coins(world, c))),
            )
            .chain(
                world
                    .contract_cash
                    .iter()
                    .map(|(&node, &coins)| (Self::Households(node), coins)),
            )
            .chain(crate::agents::order_system::reserved_balances(world))
            .chain(indexed(&bank.reserve, Self::BankReserve))
            .chain(indexed(&bank.national_custody, Self::NationalCustody))
            .chain(Self::fiscal_balances(world))
            .chain(Self::hoard_balances(world))
            .chain(Self::chest_balances(world))
            .chain(
                indexed(
                    world.try_get::<CustodyTable>().map_or(&[], |t| &t.vault),
                    Self::BankVault,
                )
                .filter(|&(_, coins)| coins != 0),
            )
            .chain(Self::kept_apart(world))
            .chain(Self::time_and_fund_balances(world))
            .chain(indexed(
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
            .chain(
                world
                    .try_get::<ContractTable>()
                    .into_iter()
                    .flat_map(|contracts| {
                        contracts
                            .intermediation
                            .escrows
                            .iter()
                            .map(|(&id, escrow)| (Self::ContractEscrow(id), escrow.balance))
                    }),
            )
            .chain(Self::company_tax_hold_balances(world))
            .chain(Self::relocation_cash_balances(world))
    }

    /// The coins the private banks keep apart from their own and their depositors': what stands
    /// behind guaranteed bills, and the money orders under way.
    pub(crate) fn kept_apart(world: &WorldState) -> impl Iterator<Item = (Self, i64)> + '_ {
        world
            .try_get::<PrivateBanks>()
            .into_iter()
            .flat_map(|banks| {
                let reserve = &world.get::<BillRoom>().reserve;
                let transit = &world.get::<MoneyOrders>().transit;
                let guarantees = banks.trade.iter().zip(reserve);
                let orders = banks.postal.iter().zip(transit);
                guarantees
                    .map(|(&bank, &coins)| (Self::BankGuarantee(bank), coins))
                    .chain(orders.map(|(&bank, &coins)| (Self::PostalTransit(bank), coins)))
                    .filter(|&(_, coins)| coins != 0)
            })
    }

    pub(crate) fn company_tax_hold_balances(
        world: &WorldState,
    ) -> impl Iterator<Item = (Self, i64)> + '_ {
        world
            .try_get::<ContractTable>()
            .into_iter()
            .flat_map(|contracts| {
                contracts
                    .company_tax
                    .hold_balances()
                    .iter()
                    .filter(|&(_, &amount)| amount > 0)
                    .map(|(&id, &amount)| (Self::CompanyTaxHold(id), amount))
            })
    }

    pub(crate) fn relocation_cash_balances(
        world: &WorldState,
    ) -> impl Iterator<Item = (Self, i64)> + '_ {
        world
            .try_get::<ContractTable>()
            .into_iter()
            .flat_map(|contracts| contracts.relocations.balances())
            .map(|(id, amount)| (Self::RelocationCash(id), amount))
    }
}

fn indexed(
    values: &[i64],
    account: fn(i32) -> Account,
) -> impl Iterator<Item = (Account, i64)> + '_ {
    values
        .iter()
        .enumerate()
        .map(move |(i, &v)| (account(i as i32), v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::seeding::continent_money;
    use crate::stats::{transfer, TransferKind};
    use crate::world::{node_currency, NodeTable};

    #[test]
    fn company_tax_hold_keeps_treasury_cash_restricted_until_release() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let bank = Account::BankReserve(0);
        let currency = node_currency(nodes, bank.node(&ctx.world));
        let group = ctx
            .world
            .get::<GroupTable>()
            .node
            .iter()
            .position(|&node| node_currency(nodes, node) == currency)
            .expect("a group in the treasury's currency") as i32;
        let hold = Account::company_tax_hold(&ctx.world, group, 0);
        let payer = Account::Group(group);
        let bank_cash = bank.spendable(&ctx.world).unwrap();
        transfer(
            &mut ctx.world,
            Account::Genesis,
            payer,
            7,
            TransferKind::Seeding,
        );
        let opening = continent_money(&ctx.world, nodes, currency as usize);

        assert_eq!(hold.company_tax_hold_owner(&ctx.world), Some((group, 0)));
        assert_eq!(hold.node(&ctx.world), bank.node(&ctx.world));
        assert_eq!(hold.sector(ctx.world.get::<GroupTable>()), Sector::S13);
        assert_eq!(hold.spendable(&ctx.world), Some(0));
        assert_eq!(
            transfer(&mut ctx.world, payer, hold, 7, TransferKind::CompanyTax),
            7
        );
        assert_eq!(bank.spendable(&ctx.world), Some(bank_cash));
        assert_eq!(
            Account::balances(&ctx.world).find(|&(account, _)| account == hold),
            Some((hold, 7))
        );
        assert_eq!(
            continent_money(&ctx.world, nodes, currency as usize),
            opening
        );

        assert_eq!(
            transfer(
                &mut ctx.world,
                hold,
                bank,
                10,
                TransferKind::CompanyTaxDistribution
            ),
            7
        );
        assert_eq!(hold.spendable(&ctx.world), Some(0));
        assert_eq!(bank.spendable(&ctx.world), Some(bank_cash + 7));
        assert_eq!(
            continent_money(&ctx.world, nodes, currency as usize),
            opening
        );
    }
}
