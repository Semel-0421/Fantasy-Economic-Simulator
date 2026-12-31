//! Every event the systems and commands publish, as one plain-data enum for front ends.
use crate::commands::player_command::PlayerCommand;
use crate::commands::{CommandApplied, CommandRejected, RejectCode};
use crate::events::SimEvent;

macro_rules! event_records {
    ($($variant:ident => $ty:path,)*) => {
        /// One delivered event as plain data. Each event struct is wrapped as is; the command
        /// events carry the command as a `PlayerCommand` (`None` for a command that has none).
        #[derive(Clone, Debug, PartialEq, Eq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub enum SimEventRecord {
            $($variant($ty),)*
            CommandApplied {
                command: Option<PlayerCommand>,
                turn: i32,
            },
            CommandRejected {
                command: Option<PlayerCommand>,
                /// Typed refusal (V44 build 4). Not in the JSON shape yet: exposing it to the web
                /// client is front-end work (plan ownership), so the JS contract is unchanged.
                #[cfg_attr(feature = "serde", serde(skip))]
                code: RejectCode,
                #[cfg_attr(feature = "serde", serde(skip))]
                args: Vec<(String, i64)>,
                reason: String,
                turn: i32,
            },
            /// A scripted scenario event fired (or a scenario contract was delivered, `event` then
            /// being the contract id): its text from the scenario file, and the coins it paid the
            /// player (`continent` is their currency, -1 when none).
            ScenarioDialog {
                event: String,
                text: String,
                coins: i64,
                continent: i32,
                turn: i32,
            },
            /// A scenario objective was reached.
            ObjectiveDone { objective: String, turn: i32 },
            /// The scenario's last week ended; the results screen follows.
            ScenarioEnded {
                net_profit: i64,
                objectives_done: i32,
                turn: i32,
            },
            /// An event type this enum does not list (test events): its Rust type name.
            Other { type_name: String },
        }

        impl SimEventRecord {
            pub fn of(e: &dyn SimEvent) -> Self {
                let any = e.as_any();
                $(if let Some(x) = any.downcast_ref::<$ty>() {
                    return Self::$variant(Clone::clone(x));
                })*
                if let Some(x) = any.downcast_ref::<CommandApplied>() {
                    return Self::CommandApplied {
                        command: PlayerCommand::from_command(x.command.as_ref()),
                        turn: x.turn,
                    };
                }
                if let Some(x) = any.downcast_ref::<CommandRejected>() {
                    return Self::CommandRejected {
                        command: PlayerCommand::from_command(x.command.as_ref()),
                        code: x.code,
                        args: x.args.clone(),
                        reason: x.reason.clone(),
                        turn: x.turn,
                    };
                }
                Self::Other {
                    type_name: e.type_name().to_string(),
                }
            }

            /// The event's name (the variant name; the type name for `Other`).
            pub fn name(&self) -> &str {
                match self {
                    $(Self::$variant(_) => stringify!($variant),)*
                    Self::CommandApplied { .. } => "CommandApplied",
                    Self::CommandRejected { .. } => "CommandRejected",
                    Self::ScenarioDialog { .. } => "ScenarioDialog",
                    Self::ObjectiveDone { .. } => "ObjectiveDone",
                    Self::ScenarioEnded { .. } => "ScenarioEnded",
                    Self::Other { type_name } => type_name,
                }
            }
        }
    };
}

event_records! {
    AidPolicyEnacted => crate::agents::subsidies::AidPolicyEnacted,
    AuctionClosed => crate::agents::bank_system::AuctionClosed,
    BankRecapitalised => crate::agents::private_banks::resolution::BankRecapitalised,
    BondDefaulted => crate::agents::credit_system::BondDefaulted,
    BondTraded => crate::commands::bonds::BondTraded,
    BuildingFinished => crate::agents::buildings::BuildingFinished,
    BuildingLost => crate::agents::buildings::BuildingLost,
    CargoMoved => crate::commands::trade::CargoMoved,
    CoinsExchanged => crate::commands::bank::CoinsExchanged,
    CollateralSeized => crate::agents::bank_system::CollateralSeized,
    CompanyBankrupt => crate::agents::companies::CompanyBankrupt,
    CompanyClosed => crate::agents::companies::CompanyClosed,
    CompanyFounded => crate::agents::companies::CompanyFounded,
    PlayerEquitySale => crate::commands::private_bank::PlayerEquitySale,
    ConsignmentChanged => crate::commands::trade::ConsignmentChanged,
    CurrencyMinted => crate::economy::currency_system::CurrencyMinted,
    EmancipationEnacted => crate::agents::migration_system::EmancipationEnacted,
    Debased => crate::economy::debasement::Debased,
    EmergencyEnded => crate::economy::emergency::EmergencyEnded,
    EmergencyStarted => crate::economy::emergency::EmergencyStarted,
    EraEntered => crate::agents::research::EraEntered,
    FacilityBankrupt => crate::agents::production::FacilityBankrupt,
    FacilityClosed => crate::agents::income_tax::FacilityClosed,
    FacilityExpanded => crate::agents::investment::FacilityExpanded,
    FacilityFounded => crate::agents::investment::FacilityFounded,
    FacilityRepurposed => crate::agents::investment::FacilityRepurposed,
    FinancialEventEnded => crate::agents::finance_system::FinancialEventEnded,
    FinancialEventStarted => crate::agents::finance_system::FinancialEventStarted,
    FraudDetected => crate::stats::fraud::FraudDetected,
    FundRedemptionShort => crate::agents::private_banks::fund::FundRedemptionShort,
    GoodsLeft => crate::commands::walk::GoodsLeft,
    GoodsShown => crate::commands::show::GoodsShown,
    GoodsTraded => crate::commands::trade::GoodsTraded,
    GuildHallCargoMoved => crate::commands::places::GuildHallCargoMoved,
    GuildJoined => crate::commands::places::GuildJoined,
    GuildMembershipExpired => crate::agents::groups::GuildMembershipExpired,
    HouseholdsUpdated => crate::agents::household_growth::HouseholdsUpdated,
    IncomeTaxCollected => crate::agents::income_tax::IncomeTaxCollected,
    JourneyStarted => crate::commands::journey::JourneyStarted,
    LicenseBought => crate::commands::licenses::LicenseBought,
    LicenseExpired => crate::agents::licenses::LicenseExpired,
    LoanRepaid => crate::agents::bank_system::LoanRepaid,
    LoanTaken => crate::commands::bank::LoanTaken,
    LoanWrittenOff => crate::agents::private_banks::lender::LoanWrittenOff,
    Lobbied => crate::commands::licenses::Lobbied,
    LostWarehouseCleared => crate::agents::production::LostWarehouseCleared,
    MarginCalled => crate::agents::bank_system::MarginCalled,
    MarketBurst => crate::agents::asset_markets::MarketBurst,
    MarketHeated => crate::agents::asset_markets::MarketHeated,
    MerchantBankrupt => crate::agents::merchants::MerchantBankrupt,
    MerchantVehicleBought => crate::agents::order_system::MerchantVehicleBought,
    MethodChanged => crate::agents::eras::MethodChanged,
    MiningRightGranted => crate::economy::mining_rights::MiningRightGranted,
    MiningRightLapsed => crate::economy::mining_rights::MiningRightLapsed,
    NationMinted => crate::economy::coinage_system::NationMinted,
    NodeFinished => crate::agents::research::NodeFinished,
    StandardCoinChanged => crate::economy::standard_coin::StandardCoinChanged,
    NobleContractBroken => crate::agents::nobles::NobleContractBroken,
    NpcLoanDefaulted => crate::agents::production::NpcLoanDefaulted,
    PatentKept => crate::agents::research::PatentKept,
    PeopleMigrated => crate::agents::migration_system::PeopleMigrated,
    PlayerArrived => crate::agents::travel::PlayerArrived,
    PlayerWalked => crate::commands::walk::PlayerWalked,
    PlayerConsignmentSettled => crate::stats::PlayerConsignmentSettled,
    PlayerLoanPayment => crate::commands::bank::PlayerLoanPayment,
    PlayerRequestSettled => crate::agents::requests::PlayerRequestSettled,
    PlayerRoadWeek => crate::agents::sites::PlayerRoadWeek,
    PolicyReviewed => crate::agents::policy_system::PolicyReviewed,
    PurchaseCancelled => crate::commands::trade::PurchaseCancelled,
    RecoinageCompleted => crate::economy::recoinage::RecoinageCompleted,
    RecoinageStarted => crate::economy::recoinage::RecoinageStarted,
    RequestExpired => crate::agents::requests::RequestExpired,
    RequestFilled => crate::agents::requests::RequestFilled,
    RequestPosted => crate::agents::requests::RequestPosted,
    RightSold => crate::agents::research::RightSold,
    RoadBuilt => crate::agents::roads::RoadBuilt,
    RoadLost => crate::agents::roads::RoadLost,
    ShareCountChanged => crate::agents::share_capital::ShareCountChanged,
    SharesSold => crate::commands::securities::SharesSold,
    ShipBought => crate::commands::licenses::ShipBought,
    ShortCalled => crate::agents::shorts::ShortCalled,
    ShortsCovered => crate::agents::shorts::ShortsCovered,
    StateProjectFinished => crate::agents::state_projects::StateProjectFinished,
    StatisticsPublished => crate::agents::finance_system::StatisticsPublished,
    SubsidyEnacted => crate::agents::subsidies::SubsidyEnacted,
    SupplyContractBroken => crate::agents::contract_system::SupplyContractBroken,
    SupplyContractSigned => crate::agents::contract_system::SupplyContractSigned,
    TollPaid => crate::commands::walk::TollPaid,
    TripEncounter => crate::commands::travel::TripEncounter,
    TripStarted => crate::commands::travel::TripStarted,
    WorkGivenUp => crate::agents::sites::WorkGivenUp,
    WorldEventStarted => crate::economy::world_events::WorldEventStarted,
}
