//! Every player command as plain data (`Clone + Send`), for worker messages: a front end builds a
//! `PlayerCommand` and the simulation thread turns it into the command object.
use super::bank::{BankTransfer, Bid, Exchange, RepayLoan, TakeLoan};
use super::bonds::{BuyBond, SellBond};
use super::disclosure::SetDisclosure;
use super::facility::{
    BuyFacility, ExpandFacility, FoundCompany, MoveFacilityCash, RepurposeFacility,
    SetFacilityControl,
};
use super::hoard::{BuyHoard, SellHoard};
use super::journey::PlannedJourney;
use super::licenses::{BuyLicense, BuyShip, BuyTradeLicense, Lobby, SellShip};
use super::method::ChangeMethod;
use super::mining::BuyMiningRight;
use super::places::{BuildRoad, BuyPlot, JoinGuild, MoveGuildHallCargo, SellPlot};
use super::private_bank::{
    BuyBankShare, BuyCompanyShare, BuyFundUnits, OpenTermDeposit, PrivateBankTransfer,
    RedeemFundUnits, SellBankShare, SellCompanyShare, SendMoneyOrder, SetBankPolicy, SetMainBank,
};
use super::requests::{SetFacilityRequests, TakeRequest};
use super::research::{
    BuyUse, FoundResearchHouse, RaiseResearchHouse, SellRight, StartResearch, StopResearch,
};
use super::securities::{
    BuyShare, BuyShortLicence, BuyVentureShare, CoverShort, SellShare, SellShort, SellVentureShare,
    TakeUpRight,
};
use super::show::{ShowGoods, TakeBackTreasure};
use super::trade::{
    BuyGoods, CancelPurchase, ConsignGoods, MoveCargo, SellGoods, WithdrawConsignment,
};
use super::travel::{Travel, WaitOnRoad};
use super::walk::{LeaveGoods, WalkTiles};
use super::Command;
use crate::agents::private_banks::BankPolicy;
use crate::agents::receipts::ReceiptId;
use crate::agents::research::Aim;
use crate::stats::fraud::FraudMethod;
use crate::world::{Criterion, Way};
use fes_data::research::TechId;

/// One C# `ICommand` per variant, with the same fields. Ids are dense indices; enum-typed C#
/// fields (`GuidanceAxis`, `ControlMode`, `PolicyKind`, `AssetMarketKind`, `TradeLicenseKind`) are
/// their raw values so an unknown one reaches validation, as in C#.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PlayerCommand {
    BankTransfer {
        amount: i64,
    },
    Exchange {
        from_continent: i32,
        to_continent: i32,
        amount: i64,
    },
    TakeLoan {
        lender: i32,
        amount: i64,
    },
    RepayLoan {
        lender: i32,
        amount: i64,
    },
    Bid {
        facility: i32,
        amount: i64,
    },
    BuyBond {
        issuer: i32,
        amount: i64,
    },
    SellBond {
        issuer: i32,
        amount: i64,
    },
    MoveFacilityCash {
        facility: i32,
        amount: i64,
    },
    SetFacilityControl {
        facility: i32,
        mode: u8,
    },
    BuyFacility {
        facility: i32,
        price: i64,
        axis: u8,
    },
    FoundCompany {
        headquarters: i32,
        focus: u8,
        cost: i64,
    },
    ExpandFacility {
        facility: i32,
    },
    RepurposeFacility {
        facility: i32,
        def_key: String,
    },
    ChangeMethod {
        facility: i32,
        /// The era of the method.
        method: u8,
    },
    JoinGuild {
        guild: i32,
    },
    MoveGuildHallCargo {
        guild: i32,
        good: i32,
        quantity: i32,
        to_hall: bool,
    },
    BuyPlot,
    SellPlot,
    BuyLicense {
        good: i32,
    },
    BuyTradeLicense {
        kind: i32,
    },
    BuyMiningRight {
        facility: i32,
    },
    BuyShip,
    SellShip,
    Lobby {
        nation: i32,
        policy: u8,
        direction: i32,
        amount: i64,
        base_good: i32,
    },
    BuildRoad {
        destination: i32,
    },
    BuyShare {
        facility: i32,
        count: i32,
    },
    SellShare {
        facility: i32,
        count: i32,
    },
    BuyShortLicence {
        continent: i32,
        bank: i32,
    },
    SellShort {
        venture: bool,
        asset: i32,
        count: i32,
        bank: i32,
    },
    CoverShort {
        venture: bool,
        asset: i32,
        count: i32,
    },
    BuyGoods {
        good: i32,
        quantity: i32,
        pay_from_deposit: bool,
    },
    SellGoods {
        good: i32,
        quantity: i32,
    },
    ConsignGoods {
        good: i32,
        quantity: i32,
    },
    WithdrawConsignment {
        good: i32,
        quantity: i32,
    },
    CancelPurchase {
        receipt: ReceiptId,
    },
    MoveCargo {
        facility: i32,
        good: i32,
        quantity: i32,
        to_warehouse: bool,
    },
    Travel {
        destination: i32,
        #[cfg_attr(feature = "serde", serde(default))]
        way: Option<Way>,
        guards: bool,
        insurance: bool,
    },
    /// One of the three ways of `journey_quote`, with the order it was quoted for.
    PlannedJourney {
        destination: i32,
        way: Criterion,
        order: [Criterion; 3],
        guards: bool,
        insurance: bool,
    },
    WaitOnRoad,
    /// Free movement over tiles, each beside the one before.
    WalkTiles {
        tiles: Vec<i32>,
        guards: bool,
    },
    /// Leaves goods on the tile where the player stands: they are lost.
    LeaveGoods {
        good: i32,
        quantity: i32,
    },
    /// Puts goods of the cart on show where the player is: fine goods are used up, treasure stays.
    ShowGoods {
        good: i32,
        quantity: i32,
    },
    TakeBackTreasure {
        good: i32,
        quantity: i32,
    },
    BuyVentureShare {
        venture: i32,
        count: i32,
    },
    SellVentureShare {
        venture: i32,
        count: i32,
    },
    TakeRequest {
        request: i32,
        quantity: i64,
    },
    SetDisclosure {
        group: i32,
        method: FraudMethod,
        amount: i64,
    },
    SetFacilityRequests {
        facility: i32,
        on: bool,
    },
    PrivateBankTransfer {
        bank: i32,
        amount: i64,
    },
    SetMainBank {
        nation: i32,
        bank: i32,
    },
    SendMoneyOrder {
        to_node: i32,
        amount: i64,
    },
    OpenTermDeposit {
        bank: i32,
        term_weeks: i32,
        amount: i64,
    },
    BuyFundUnits {
        bank: i32,
        coins: i64,
    },
    RedeemFundUnits {
        bank: i32,
        units: i64,
    },
    BuyHoard {
        bank: i32,
        coins: i64,
    },
    SellHoard {
        bank: i32,
        issuer: i32,
        fineness: i32,
        coins: i64,
    },
    BuyBankShare {
        bank: i32,
        count: i64,
    },
    BuyCompanyShare {
        company: i32,
        count: i64,
    },
    SellBankShare {
        bank: i32,
        count: i64,
    },
    SellCompanyShare {
        company: i32,
        count: i64,
    },
    SetBankPolicy {
        bank: i32,
        policy: BankPolicy,
    },
    TakeUpRight {
        issuer_kind: u8,
        issuer: i32,
        count: i64,
    },
    FoundResearchHouse,
    /// `slot`: 0 is the company's first research house, 1 its second.
    RaiseResearchHouse {
        slot: u8,
    },
    StartResearch {
        slot: u8,
        aim: Aim,
        years: u8,
    },
    StopResearch {
        slot: u8,
    },
    SellRight {
        nation: i32,
        tech: TechId,
    },
    BuyUse {
        nation: i32,
        tech: TechId,
    },
}

impl PlayerCommand {
    /// The command object the simulation queues.
    pub fn into_command(self) -> Box<dyn Command> {
        use PlayerCommand as P;
        match self {
            P::BankTransfer { amount } => Box::new(BankTransfer { amount }),
            P::Exchange {
                from_continent,
                to_continent,
                amount,
            } => Box::new(Exchange {
                from_continent,
                to_continent,
                amount,
            }),
            P::TakeLoan { lender, amount } => Box::new(TakeLoan { lender, amount }),
            P::RepayLoan { lender, amount } => Box::new(RepayLoan { lender, amount }),
            P::Bid { facility, amount } => Box::new(Bid { facility, amount }),
            P::BuyBond { issuer, amount } => Box::new(BuyBond { issuer, amount }),
            P::SellBond { issuer, amount } => Box::new(SellBond { issuer, amount }),
            P::MoveFacilityCash { facility, amount } => {
                Box::new(MoveFacilityCash { facility, amount })
            }
            P::SetFacilityControl { facility, mode } => {
                Box::new(SetFacilityControl { facility, mode })
            }
            P::BuyFacility {
                facility,
                price,
                axis,
            } => Box::new(BuyFacility {
                facility,
                price,
                axis,
            }),
            P::FoundCompany {
                headquarters,
                focus,
                cost,
            } => Box::new(FoundCompany {
                headquarters,
                focus,
                cost,
            }),
            P::ExpandFacility { facility } => Box::new(ExpandFacility { facility }),
            P::RepurposeFacility { facility, def_key } => {
                Box::new(RepurposeFacility { facility, def_key })
            }
            P::JoinGuild { guild } => Box::new(JoinGuild { guild }),
            P::MoveGuildHallCargo {
                guild,
                good,
                quantity,
                to_hall,
            } => Box::new(MoveGuildHallCargo {
                guild,
                good,
                quantity,
                to_hall,
            }),
            P::BuyPlot => Box::new(BuyPlot),
            P::SellPlot => Box::new(SellPlot),
            P::BuyLicense { good } => Box::new(BuyLicense { good }),
            P::BuyTradeLicense { kind } => Box::new(BuyTradeLicense { kind }),
            P::BuyMiningRight { facility } => Box::new(BuyMiningRight { facility }),
            P::ChangeMethod { facility, method } => Box::new(ChangeMethod { facility, method }),
            P::BuyShip => Box::new(BuyShip),
            P::SellShip => Box::new(SellShip),
            P::Lobby {
                nation,
                policy,
                direction,
                amount,
                base_good,
            } => Box::new(Lobby {
                nation,
                policy,
                direction,
                amount,
                base_good,
            }),
            other => other.into_market_command(),
        }
    }

    fn into_market_command(self) -> Box<dyn Command> {
        use PlayerCommand as P;
        match self {
            P::BuildRoad { destination } => Box::new(BuildRoad { destination }),
            P::BuyShare { facility, count } => Box::new(BuyShare { facility, count }),
            P::SellShare { facility, count } => Box::new(SellShare { facility, count }),
            P::BuyShortLicence { continent, bank } => Box::new(BuyShortLicence { continent, bank }),
            P::SellShort {
                venture,
                asset,
                count,
                bank,
            } => Box::new(SellShort {
                venture,
                asset,
                count,
                bank,
            }),
            P::CoverShort {
                venture,
                asset,
                count,
            } => Box::new(CoverShort {
                venture,
                asset,
                count,
            }),
            P::BuyGoods {
                good,
                quantity,
                pay_from_deposit,
            } => Box::new(BuyGoods {
                good,
                quantity,
                pay_from_deposit,
            }),
            P::SellGoods { good, quantity } => Box::new(SellGoods { good, quantity }),
            P::ConsignGoods { good, quantity } => Box::new(ConsignGoods { good, quantity }),
            P::WithdrawConsignment { good, quantity } => {
                Box::new(WithdrawConsignment { good, quantity })
            }
            P::CancelPurchase { receipt } => Box::new(CancelPurchase { receipt }),
            P::MoveCargo {
                facility,
                good,
                quantity,
                to_warehouse,
            } => Box::new(MoveCargo {
                facility,
                good,
                quantity,
                to_warehouse,
            }),
            P::BuyVentureShare { venture, count } => Box::new(BuyVentureShare { venture, count }),
            P::SellVentureShare { venture, count } => Box::new(SellVentureShare { venture, count }),
            P::TakeRequest { request, quantity } => Box::new(TakeRequest { request, quantity }),
            P::SetDisclosure {
                group,
                method,
                amount,
            } => Box::new(SetDisclosure {
                group,
                method,
                amount,
            }),
            other => other.into_travel_command(),
        }
    }

    fn into_travel_command(self) -> Box<dyn Command> {
        use PlayerCommand as P;
        match self {
            P::Travel {
                destination,
                way,
                guards,
                insurance,
            } => Box::new(Travel {
                destination,
                way,
                guards,
                insurance,
            }),
            P::PlannedJourney {
                destination,
                way,
                order,
                guards,
                insurance,
            } => Box::new(PlannedJourney {
                destination,
                way,
                order,
                guards,
                insurance,
            }),
            P::WaitOnRoad => Box::new(WaitOnRoad),
            P::WalkTiles { tiles, guards } => Box::new(WalkTiles { tiles, guards }),
            P::LeaveGoods { good, quantity } => Box::new(LeaveGoods { good, quantity }),
            P::ShowGoods { good, quantity } => Box::new(ShowGoods { good, quantity }),
            P::TakeBackTreasure { good, quantity } => Box::new(TakeBackTreasure { good, quantity }),
            other => other.into_bank_or_request_command(),
        }
    }

    fn into_bank_or_request_command(self) -> Box<dyn Command> {
        use PlayerCommand as P;
        match self {
            P::SetFacilityRequests { facility, on } => {
                Box::new(SetFacilityRequests { facility, on })
            }
            P::PrivateBankTransfer { bank, amount } => {
                Box::new(PrivateBankTransfer { bank, amount })
            }
            P::SetMainBank { nation, bank } => Box::new(SetMainBank { nation, bank }),
            P::SendMoneyOrder { to_node, amount } => Box::new(SendMoneyOrder { to_node, amount }),
            P::OpenTermDeposit {
                bank,
                term_weeks,
                amount,
            } => Box::new(OpenTermDeposit {
                bank,
                term_weeks,
                amount,
            }),
            P::BuyFundUnits { bank, coins } => Box::new(BuyFundUnits { bank, coins }),
            P::RedeemFundUnits { bank, units } => Box::new(RedeemFundUnits { bank, units }),
            P::BuyHoard { bank, coins } => Box::new(BuyHoard { bank, coins }),
            P::SellHoard {
                bank,
                issuer,
                fineness,
                coins,
            } => Box::new(SellHoard {
                bank,
                issuer,
                fineness,
                coins,
            }),
            P::BuyBankShare { bank, count } => Box::new(BuyBankShare { bank, count }),
            P::BuyCompanyShare { company, count } => Box::new(BuyCompanyShare { company, count }),
            P::SellBankShare { bank, count } => Box::new(SellBankShare { bank, count }),
            P::SellCompanyShare { company, count } => Box::new(SellCompanyShare { company, count }),
            P::SetBankPolicy { bank, policy } => Box::new(SetBankPolicy { bank, policy }),
            P::TakeUpRight {
                issuer_kind,
                issuer,
                count,
            } => Box::new(TakeUpRight {
                issuer_kind,
                issuer,
                count,
            }),
            other => other.into_research_command(),
        }
    }

    fn into_research_command(self) -> Box<dyn Command> {
        use PlayerCommand as P;
        match self {
            P::FoundResearchHouse => Box::new(FoundResearchHouse),
            P::RaiseResearchHouse { slot } => Box::new(RaiseResearchHouse { slot }),
            P::StartResearch { slot, aim, years } => Box::new(StartResearch { slot, aim, years }),
            P::StopResearch { slot } => Box::new(StopResearch { slot }),
            P::SellRight { nation, tech } => Box::new(SellRight { nation, tech }),
            P::BuyUse { nation, tech } => Box::new(BuyUse { nation, tech }),
            _ => unreachable!("handled by into_command"),
        }
    }
}

/// Turns a queued command back into its plain-data form, for the turn report.
macro_rules! from_command {
    ($fn_name:ident, $($name:ident { $($field:ident),* },)*) => {
        fn $fn_name(any: &dyn std::any::Any) -> Option<PlayerCommand> {
            $(if let Some(_c) = any.downcast_ref::<$name>() {
                return Some(PlayerCommand::$name { $($field: _c.$field.clone()),* });
            })*
            None
        }
    };
}

from_command! {
    first_half,
    BankTransfer { amount },
    Exchange {
                from_continent,
                to_continent,
                amount
            },
    TakeLoan { lender, amount },
    RepayLoan { lender, amount },
    Bid { facility, amount },
    BuyBond { issuer, amount },
    SellBond { issuer, amount },
    MoveFacilityCash { facility, amount },
    SetFacilityControl { facility, mode },
    BuyFacility {
                facility,
                price,
                axis
            },
    FoundCompany {
                headquarters,
                focus,
                cost
            },
    ExpandFacility { facility },
    RepurposeFacility { facility, def_key },
    JoinGuild { guild },
    MoveGuildHallCargo {
                guild,
                good,
                quantity,
                to_hall
            },
    BuyPlot {},
    SellPlot {},
}

from_command! {
    second_half,
    BuyLicense { good },
    BuyTradeLicense { kind },
    BuyMiningRight { facility },
    ChangeMethod { facility, method },
    BuyShip {},
    SellShip {},
    Lobby {
                nation,
                policy,
                direction,
                amount,
                base_good
            },
    BuildRoad { destination },
    BuyShare { facility, count },
    SellShare { facility, count },
    BuyShortLicence { continent, bank },
    SellShort {
                venture,
                asset,
                count,
                bank
            },
    CoverShort {
                venture,
                asset,
                count
            },
    BuyGoods {
                good,
                quantity,
                pay_from_deposit
            },
    SellGoods { good, quantity },
    ConsignGoods { good, quantity },
    WithdrawConsignment { good, quantity },
    CancelPurchase { receipt },
    MoveCargo {
                facility,
                good,
                quantity,
                to_warehouse
            },
    Travel {
                destination,
                way,
                guards,
                insurance
            },
    PlannedJourney {
                destination,
                way,
                order,
                guards,
                insurance
            },
    WaitOnRoad {},
    WalkTiles { tiles, guards },
    LeaveGoods { good, quantity },
    ShowGoods { good, quantity },
    TakeBackTreasure { good, quantity },
    BuyVentureShare { venture, count },
    SellVentureShare { venture, count },
    TakeRequest { request, quantity },
    SetDisclosure { group, method, amount },
    SetFacilityRequests { facility, on },
}

from_command! {
    private_banks,
    PrivateBankTransfer { bank, amount },
    SetMainBank { nation, bank },
    SendMoneyOrder { to_node, amount },
    OpenTermDeposit { bank, term_weeks, amount },
    BuyFundUnits { bank, coins },
    RedeemFundUnits { bank, units },
    BuyHoard { bank, coins },
    SellHoard {
                bank,
                issuer,
                fineness,
                coins
            },
    BuyBankShare { bank, count },
    BuyCompanyShare { company, count },
    SellBankShare { bank, count },
    SellCompanyShare { company, count },
    SetBankPolicy { bank, policy },
    TakeUpRight {
                issuer_kind,
                issuer,
                count
            },
}

from_command! {
    research,
    FoundResearchHouse {},
    RaiseResearchHouse { slot },
    StartResearch { slot, aim, years },
    StopResearch { slot },
    SellRight { nation, tech },
    BuyUse { nation, tech },
}

impl PlayerCommand {
    /// The plain-data form of a command object; `None` for a command type it does not list.
    pub fn from_command(cmd: &dyn Command) -> Option<Self> {
        let any: &dyn std::any::Any = cmd;
        first_half(any)
            .or_else(|| second_half(any))
            .or_else(|| private_banks(any))
            .or_else(|| research(any))
    }
}
