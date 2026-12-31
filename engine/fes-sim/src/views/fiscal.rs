use crate::economy::fiscal::{Fiscal, FiscalYear};
use crate::SimContext;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FiscalView {
    pub nations: Vec<NationFiscal>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationFiscal {
    pub nation: i32,
    /// The figures fixed at the last close.
    pub published: FiscalYear,
    /// The debt service fund, the crown's purse and the arrears as they stand.
    pub fund_now: i64,
    pub crown_now: i64,
    pub behind_now: bool,
}

pub(super) fn current(ctx: &SimContext) -> FiscalView {
    let Some(fiscal) = ctx.world.try_get::<Fiscal>() else {
        return FiscalView::default();
    };
    let nation = |n: usize| NationFiscal {
        nation: n as i32,
        published: fiscal.published[n].clone(),
        fund_now: fiscal.fund[n],
        crown_now: fiscal.crown[n],
        behind_now: fiscal.arrears[n] > 0,
    };
    FiscalView {
        nations: (0..fiscal.nation_count()).map(nation).collect(),
    }
}
