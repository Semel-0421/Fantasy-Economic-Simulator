//! What is known of the participants' dispositions (dispositions design 7.13).
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::{
    KIND_CARRIER, KIND_GUILD, KIND_TRADE_BANK, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use crate::agents::{GroupTable, NobleState};
use crate::context::SimContext;
use crate::world::NodeTable;

/// The house seated at a node; the king's stands at his nation's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HouseLine {
    pub node: i32,
    /// Trend, value or safe.
    pub investing: Option<u8>,
    /// Improver, extractor or matcher.
    pub ruling: Option<u8>,
}

/// A wholesaler, trade bank, guild, trading company or carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GroupLine {
    pub group: i32,
    /// Of a guild: undercutter or cartel for the merchants, open or closed for a craft. `None` for a
    /// firm: how it asks is learned by dealing with it.
    pub style: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DispositionsView {
    pub houses: Vec<HouseLine>,
    pub groups: Vec<GroupLine>,
}

pub fn dispositions(ctx: &SimContext) -> DispositionsView {
    let types = ctx.world.get::<Dispositions>();
    let nodes = ctx.services.get::<NodeTable>();
    let (nobles, groups) = (ctx.world.get::<NobleState>(), ctx.world.get::<GroupTable>());
    let house = |node: i32| HouseLine {
        node,
        investing: Some(types.house[node as usize]),
        ruling: Some(types.ruling[node as usize]),
    };
    let group = |group: i32| {
        let style = types.style(group)?;
        let style = match groups.kind[group as usize] {
            KIND_WHOLESALER | KIND_TRADE_BANK | KIND_GUILD => Some(style),
            KIND_TRADING_COMPANY | KIND_CARRIER => None,
            _ => return None,
        };
        Some(GroupLine { group, style })
    };
    DispositionsView {
        houses: nobles.houses(nodes).map(house).collect(),
        groups: (0..groups.count() as i32).filter_map(group).collect(),
    }
}
