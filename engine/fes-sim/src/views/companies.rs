//! Whose a founded company is and how it stands (founding design NC17).
use crate::agents::companies::{Companies, Company, CompanyKind, CompanyState};
use crate::agents::intermediation::partnership::split::split;
use crate::agents::GroupTable;
use crate::context::SimContext;
use crate::stats::Account;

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
    /// The stake, in the coins of the company's place.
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
            owners: owners(entry),
            price: None,
        })
    }

    /// The company a merchant, a house or a family has a stake in.
    pub fn company_of(ctx: &SimContext, holder: Account) -> Option<i32> {
        ctx.world.get::<Companies>().stake_of(holder)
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
