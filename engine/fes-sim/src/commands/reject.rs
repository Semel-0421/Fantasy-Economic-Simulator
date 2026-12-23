//! Typed reasons a player command is refused. `text` keeps the old English message; `code` and
//! `args` are stable for front ends and saved request records.

/// Why a command was refused. Codes are stable: front ends key on `as_str`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum RejectCode {
    NotArrived,
    InvalidQuantity,
    NotTradedHere,
    Travelling,
    NoLicence,
    CartFull,
    NoFunds,
    NoStock,
    NoBidder,
    NoDemand,
    CancelInstead,
    ScenarioUnsupported,
    WeekNotOpen,
    QueueNotEmpty,
    NotImmediate,
    RequestConflict,
    ReceiptNotFound,
    ReceiptExpired,
    ReceiptNotInCart,
    RemoteNode,
    Other,
}

impl RejectCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotArrived => "not_arrived",
            Self::InvalidQuantity => "invalid_quantity",
            Self::NotTradedHere => "not_traded_here",
            Self::Travelling => "travelling",
            Self::NoLicence => "no_licence",
            Self::CartFull => "cart_full",
            Self::NoFunds => "no_funds",
            Self::NoStock => "no_stock",
            Self::NoBidder => "no_bidder",
            Self::NoDemand => "no_demand",
            Self::CancelInstead => "cancel_instead",
            Self::ScenarioUnsupported => "scenario_unsupported",
            Self::WeekNotOpen => "week_not_open",
            Self::QueueNotEmpty => "queue_not_empty",
            Self::NotImmediate => "not_immediate",
            Self::RequestConflict => "request_conflict",
            Self::ReceiptNotFound => "receipt_not_found",
            Self::ReceiptExpired => "receipt_expired",
            Self::ReceiptNotInCart => "receipt_not_in_cart",
            Self::RemoteNode => "remote_node",
            Self::Other => "other",
        }
    }
}

/// A refusal: code, numeric arguments (the player's own figures only) and the old message.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RejectReason {
    pub code: RejectCode,
    pub args: Vec<(String, i64)>,
    pub text: String,
}

impl RejectReason {
    pub fn new(code: RejectCode, args: &[(&'static str, i64)], text: impl Into<String>) -> Self {
        Self {
            code,
            args: args.iter().map(|&(k, v)| (k.to_string(), v)).collect(),
            text: text.into(),
        }
    }
}

/// A check's refusal before it becomes a `CommandResult`.
pub type Refusal = (RejectCode, &'static str);
