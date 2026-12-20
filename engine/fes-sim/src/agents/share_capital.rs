//! The number of shares an issuer has, and the one event that tells of a change in it (Plan 4a
//! Tasks 10 and 10A).
use crate::context::SimContext;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareIssuer {
    /// A bank's group.
    Bank(i32),
    Facility(i32),
    Venture(i32),
}

impl ShareIssuer {
    /// The kind and the row an event names: 0 bank, 1 facility, 2 venture.
    pub fn code(self) -> (u8, i32) {
        match self {
            Self::Bank(group) => (0, group),
            Self::Facility(row) => (1, row),
            Self::Venture(row) => (2, row),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ShareChange {
    PaidIssue = 1,
    BonusIssue = 2,
    Consolidation = 3,
    BuyBack = 4,
    WriteOff = 5,
}

/// An issuer has more or fewer shares than before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShareCountChanged {
    /// With `issuer`, a `ShareIssuer::code`.
    pub issuer_kind: u8,
    pub issuer: i32,
    /// A `ShareChange`.
    pub change: u8,
    /// Shares added; negative when removed.
    pub count: i64,
    /// Coins the change paid the player; negative when the player paid.
    pub player_coins: i64,
    pub turn: i32,
}

/// Changes the share counts of facilities and ventures. Task 10A writes it.
pub(super) fn step(_ctx: &mut SimContext) {}
