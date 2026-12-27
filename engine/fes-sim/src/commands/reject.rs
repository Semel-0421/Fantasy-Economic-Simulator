//! Typed reasons for a refused player command (V44 build 4). The English `text` is the message
//! the command gave before codes existed; front ends key on `code` and `args`.

/// Why a command was refused. Codes are stable; `as_str` gives their wire name.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    NotTravelling,
    CarryingGoods,
    WeekSpent,
    /// The national bank serves companies alone.
    NeedsCompany,
    /// The banks do not offer this service.
    NotOffered,
    /// A share of this continent trades at a bank branch on it (DEC-152).
    TradeOnContinent,
    /// A share of another continent trades at a unified exchange (DEC-152).
    UnifiedExchangeOnly,
    #[default]
    Other,
}

impl RejectCode {
    /// The stable snake_case name.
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
            Self::NotTravelling => "not_travelling",
            Self::CarryingGoods => "carrying_goods",
            Self::WeekSpent => "week_spent",
            Self::NeedsCompany => "needs_company",
            Self::NotOffered => "not_offered",
            Self::TradeOnContinent => "trade_on_continent",
            Self::UnifiedExchangeOnly => "unified_exchange_only",
            Self::Other => "other",
        }
    }
}

/// A refusal: its code, named numbers (only the player's own figures) and the old message.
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

    /// A message without a code, as `CommandResult::Error` carries one.
    pub fn other(text: impl Into<String>) -> Self {
        Self::new(RejectCode::Other, &[], text)
    }

    /// The refusal as a front end keys on it: the code's `as_str` name and the named numbers
    /// in order. The serde form is unchanged (variant name, `args` as `[name, value]` pairs).
    pub fn wire(&self) -> (&'static str, Vec<(&str, i64)>) {
        let args = self.args.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        (self.code.as_str(), args)
    }
}

impl std::fmt::Display for RejectReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_gives_the_snake_case_code_and_the_args_in_order() {
        let r = RejectReason::new(RejectCode::NoFunds, &[("need", 120), ("have", 80)], "short");
        assert_eq!(r.wire(), ("no_funds", vec![("need", 120), ("have", 80)]));
        assert_eq!(RejectReason::other("x").wire(), ("other", Vec::new()));
    }
}
