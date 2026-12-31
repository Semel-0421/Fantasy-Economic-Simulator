//! Whose a founded company is and how it stands (founding design NC17).
use crate::agents::asset_prices::{holder_nation, PLAYER_HOLDER};
use crate::agents::companies::shares::{self, CompanyShareTable};
use crate::agents::companies::{Companies, Company, CompanyKind, CompanyState};
use crate::agents::intermediation::partnership::split::split;
use crate::agents::private_banks::fund::fund_bank;
use crate::agents::GroupTable;
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::NodeBanks;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompanyView {
    pub node: i32,
    pub kind: CompanyKind,
    pub state: CompanyState,
    /// In the order they joined; their parts add up to 1,000.
    pub owners: Vec<OwnerView>,
    /// Of a share; `None` for a company whose shares are not traded.
    pub price: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OwnerView {
    pub holder: Account,
    /// Shares for a joint-stock company, otherwise the stake in local coins.
    pub amount: i64,
    pub permille: i64,
}

impl CompanyView {
    /// `None` for a group nobody founded in play.
    pub fn of(ctx: &SimContext, company: i32) -> Option<Self> {
        let entry = ctx.world.get::<Companies>().get(company)?;
        Some(Self {
            node: ctx.world.get::<GroupTable>().node[company as usize],
            kind: entry.kind,
            state: entry.state,
            owners: if entry.kind == CompanyKind::JointStock {
                shareholders(ctx, company)
            } else {
                owners(entry)
            },
            price: shares::share_price(&ctx.world, &ctx.services, company),
        })
    }

    /// The company a merchant, a house or a family has a stake in.
    pub fn company_of(ctx: &SimContext, holder: Account) -> Option<i32> {
        ctx.world
            .get::<Companies>()
            .stake_of(holder)
            .or_else(|| ctx.world.try_get::<CompanyShareTable>()?.founded_by(holder))
    }
}

fn owners(company: &Company) -> Vec<OwnerView> {
    let stakes: Vec<i64> = company.members.iter().map(|own| own.stake).collect();
    let parts = split(1_000, &stakes);
    let owners = company.members.iter().zip(parts);
    let view = owners.map(|(own, permille)| OwnerView {
        holder: own.holder,
        amount: own.stake,
        permille,
    });
    view.collect()
}

fn shareholders(ctx: &SimContext, group: i32) -> Vec<OwnerView> {
    let world = &ctx.world;
    let table = world.get::<CompanyShareTable>();
    let (owners, counts): (Vec<_>, Vec<_>) = table.holders(group).unzip();
    let parts = split(1_000, &counts);
    let holder = |id| {
        if let Some(purse) = shares::founder(id) {
            return purse;
        }
        if let Some(bank) = fund_bank(id) {
            return Account::BankFund(bank);
        }
        if let Some(nation) = holder_nation(id) {
            let banks = ctx.services.get::<NodeBanks>();
            return Account::Households(banks.nation_node(ctx.services.get(), nation));
        }
        debug_assert_eq!(id, PLAYER_HOLDER);
        let nation = shares::nation(world, group);
        Account::Player(
            world.get::<crate::agents::AssetMarkets>().nation_continent[nation as usize],
        )
    };
    owners
        .into_iter()
        .zip(counts)
        .zip(parts)
        .map(|((id, amount), permille)| OwnerView {
            holder: holder(id),
            amount,
            permille,
        })
        .collect()
}
