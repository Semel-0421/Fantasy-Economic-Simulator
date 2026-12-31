//! Writes JSON samples of the web command and event variants, and of every view
//! of a running world, to `web/tests/fixtures/`. The web app's Vitest suite parses them, so the
//! hand-written TypeScript types in `web/src/sim/types.ts` cannot drift from the serde shapes.
#![cfg(feature = "scenario")]
use crate::common;

use common::build_sample;
use fes_core::Fx;
use fes_sim::agents::asset_markets::{AssetMarketKind, MarketBurst, MarketHeated};
use fes_sim::agents::bank_system::*;
use fes_sim::agents::buildings::{BuildingFinished, BuildingLost};
use fes_sim::agents::companies::{CompanyBankrupt, CompanyClosed, CompanyFounded, CompanyKind};
use fes_sim::agents::contract_system::*;
use fes_sim::agents::credit_system::*;
use fes_sim::agents::finance_system::*;
use fes_sim::agents::groups::GuildMembershipExpired;
use fes_sim::agents::household_growth::HouseholdsUpdated;
use fes_sim::agents::income_tax::*;
use fes_sim::agents::investment::*;
use fes_sim::agents::licenses::LicenseExpired;
use fes_sim::agents::merchants::MerchantBankrupt;
use fes_sim::agents::migration_system::*;
use fes_sim::agents::nobles::NobleContractBroken;
use fes_sim::agents::order_system::MerchantVehicleBought;
use fes_sim::agents::policy_system::*;
use fes_sim::agents::private_banks::fund::FundRedemptionShort;
use fes_sim::agents::private_banks::lender::{LoanWrittenOff, BEARER_DEPOSITORS};
use fes_sim::agents::private_banks::resolution::BankRecapitalised;
use fes_sim::agents::private_banks::BankPolicy;
use fes_sim::agents::production::{FacilityBankrupt, LostWarehouseCleared, NpcLoanDefaulted};
use fes_sim::agents::requests::{
    PlayerRequestSettled, PlayerRequestStatus, Poster, RequestExpired, RequestFilled, RequestPosted,
};
use fes_sim::agents::roads::*;
use fes_sim::agents::share_capital::{ShareChange, ShareCountChanged};
use fes_sim::agents::shorts::*;
use fes_sim::agents::sites::{PlayerRoadWeek, WorkGivenUp};
use fes_sim::agents::state_projects::StateProjectFinished;
use fes_sim::agents::subsidies::SubsidyEnacted;
use fes_sim::agents::travel::PlayerArrived;
use fes_sim::commands::bank::*;
use fes_sim::commands::bonds::BondTraded;
use fes_sim::commands::licenses::*;
use fes_sim::commands::places::{GuildHallCargoMoved, GuildJoined};
use fes_sim::commands::private_bank::PlayerEquitySale;
use fes_sim::commands::show::GoodsShown;
use fes_sim::commands::trade::*;
use fes_sim::commands::travel::*;
use fes_sim::economy::coinage_system::NationMinted;
use fes_sim::economy::currency_system::CurrencyMinted;
use fes_sim::economy::debasement::Debased;
use fes_sim::economy::emergency::{EmergencyEnded, EmergencyStarted};
use fes_sim::economy::mining_rights::{MiningRightGranted, MiningRightLapsed};
use fes_sim::economy::pricing::market_view;
use fes_sim::economy::recoinage::{RecoinageCompleted, RecoinageStarted};
use fes_sim::economy::standard_coin::StandardCoinChanged;
use fes_sim::economy::world_events::WorldEventStarted;
use fes_sim::stats::Account;
use fes_sim::{views, PlayerCommand as P, SimEventRecord as E};
use serde::Serialize;
use std::path::PathBuf;

/// `json!` objects with their keys in alphabetical order, whichever way `serde_json` orders maps
/// (another crate in the workspace may turn on `preserve_order`).
fn sorted(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

fn write<T: Serialize>(name: &str, value: &T) {
    let dir = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/tests/fixtures"
    ));
    std::fs::create_dir_all(&dir).expect("fixtures dir");
    let json = serde_json::to_string_pretty(value).expect("serialize");
    std::fs::write(dir.join(name), json + "\n").expect("write fixture");
}

fn commands_a() -> Vec<P> {
    vec![
        P::BankTransfer { amount: 100 },
        P::Exchange {
            from_continent: 0,
            to_continent: 1,
            amount: 500,
        },
        P::TakeLoan {
            lender: 0,
            amount: 1000,
        },
        P::RepayLoan {
            lender: -13,
            amount: 400,
        },
        P::Bid {
            facility: 2,
            amount: 900,
        },
        P::BuyBond {
            issuer: 1,
            amount: 300,
        },
        P::SellBond {
            issuer: 1,
            amount: 300,
        },
        P::MoveFacilityCash {
            facility: 3,
            amount: -50,
        },
        P::SetFacilityControl {
            facility: 3,
            mode: 1,
        },
        P::BuyFacility {
            facility: 4,
            price: 1200,
            axis: 2,
        },
        P::FoundCompany {
            headquarters: 5,
            focus: 1,
            cost: 2000,
        },
        P::ExpandFacility { facility: 3 },
        P::RepurposeFacility {
            facility: 3,
            def_key: "mill".to_string(),
        },
        P::JoinGuild { guild: 1 },
        P::MoveGuildHallCargo {
            guild: 1,
            good: 2,
            quantity: 5,
            to_hall: true,
        },
        P::ShowGoods {
            good: 2,
            quantity: 7,
        },
        P::TakeBackTreasure {
            good: 2,
            quantity: 7,
        },
        P::BuyPlot,
        P::SellPlot,
    ]
}

fn commands_b() -> Vec<P> {
    vec![
        P::BuyLicense { good: 3 },
        P::BuyTradeLicense { kind: 1 },
        P::BuyMiningRight { facility: 3 },
        P::BuyShip,
        P::SellShip,
        P::Lobby {
            nation: 0,
            policy: 1,
            direction: -1,
            amount: 250,
            base_good: 2,
        },
        P::BuildRoad { destination: 4 },
        P::BuyShare {
            facility: 3,
            count: 10,
        },
        P::SellShare {
            facility: 3,
            count: 10,
        },
        P::BuyShortLicence {
            continent: 1,
            bank: 2,
        },
        P::SellShort {
            venture: false,
            asset: 3,
            count: 2,
            bank: 2,
        },
        P::CoverShort {
            venture: true,
            asset: 1,
            count: 2,
        },
        P::TakeUpRight {
            issuer_kind: 1,
            issuer: 3,
            count: 2,
        },
        P::BuyGoods {
            good: 2,
            quantity: 7,
            pay_from_deposit: true,
        },
        P::SellGoods {
            good: 2,
            quantity: 7,
        },
        P::ConsignGoods {
            good: 2,
            quantity: 7,
        },
        P::WithdrawConsignment {
            good: 2,
            quantity: 7,
        },
    ]
}

fn commands_c() -> Vec<P> {
    vec![
        P::MoveCargo {
            facility: 3,
            good: 2,
            quantity: 4,
            to_warehouse: false,
        },
        P::Travel {
            destination: 6,
            way: None,
            guards: true,
            insurance: false,
        },
        P::BuyVentureShare {
            venture: 1,
            count: 3,
        },
        P::SellVentureShare {
            venture: 1,
            count: 3,
        },
        P::TakeRequest {
            request: 8200,
            quantity: 6,
        },
        P::SetDisclosure {
            group: 2,
            method: fes_sim::stats::fraud::FraudMethod::InsuranceReserve,
            amount: 3,
        },
        P::SetFacilityRequests {
            facility: 3,
            on: true,
        },
    ]
}

fn quote() -> TripQuote {
    TripQuote {
        route: 1,
        fee: 10,
        fee_continent: 0,
        toll: 5,
        toll_continent: 1,
        makers: 0,
        cargo_units: 4,
        passage: 3,
        guards: 2,
        insurance: 1,
        insurer: Some(7),
        cargo_value: 90,
        encounter_chance: 6554,
    }
}

fn commands_d() -> Vec<P> {
    vec![
        P::PrivateBankTransfer {
            bank: 12,
            amount: -50,
        },
        P::SetMainBank {
            nation: 0,
            bank: 12,
        },
        P::SendMoneyOrder {
            to_node: 4,
            amount: 70,
        },
        P::OpenTermDeposit {
            bank: 12,
            term_weeks: 13,
            amount: 200,
        },
        P::BuyFundUnits {
            bank: 12,
            coins: 100,
        },
        P::RedeemFundUnits { bank: 12, units: 5 },
        P::BuyHoard {
            bank: 12,
            coins: 40,
        },
        P::SellHoard {
            bank: 12,
            issuer: 1,
            fineness: 900,
            coins: 40,
        },
        P::BuyBankShare { bank: 12, count: 3 },
        P::SellBankShare { bank: 12, count: 2 },
        P::SetBankPolicy {
            bank: 12,
            policy: BankPolicy {
                term_margin_permille: 20,
                loan_rate_offset_permille: -10,
                dividend_permille: 300,
                invest_share_permille: 100,
            },
        },
    ]
}

fn events_a() -> Vec<E> {
    vec![
        E::AuctionClosed(AuctionClosed {
            facility: 1,
            won_by_player: true,
            price: 900,
            turn: 4,
        }),
        E::FraudDetected(fes_sim::stats::fraud::FraudDetected { group: 2, turn: 5 }),
        E::BondDefaulted(BondDefaulted { group: 2, turn: 5 }),
        E::BondTraded(BondTraded {
            issuer: 1,
            face: 300,
        }),
        E::CargoMoved(CargoMoved {
            facility: 3,
            good: 2,
            to_warehouse: true,
            requested: 5,
            moved: 4,
        }),
        E::CoinsExchanged(CoinsExchanged {
            from_continent: 0,
            to_continent: 1,
            paid: 500,
            received: 480,
            fee: 20,
        }),
        E::CollateralSeized(CollateralSeized {
            nation_node: 2,
            kind: CollateralKind::Land,
            facility: 3,
            value: 700,
            turn: 6,
        }),
        E::CurrencyMinted(CurrencyMinted {
            continent: 1,
            year: 2,
            coins: 4_500,
        }),
        E::EmancipationEnacted(EmancipationEnacted { nation: 1, year: 3 }),
        E::FacilityBankrupt(FacilityBankrupt {
            facility: 3,
            was_player_owned: true,
            warehouse_claim_until: -1,
            turn: 7,
        }),
        E::FacilityClosed(FacilityClosed {
            facility: 3,
            turn: 7,
        }),
        E::FacilityExpanded(FacilityExpanded {
            facility: 3,
            level: 2,
        }),
        E::FacilityFounded(FacilityFounded {
            facility: 8,
            group: 1,
        }),
        E::FacilityRepurposed(FacilityRepurposed {
            facility: 3,
            def_index: 4,
        }),
        E::FinancialEventEnded(FinancialEventEnded {
            nation: 1,
            kind: 2,
            turn: 9,
        }),
        E::FinancialEventStarted(FinancialEventStarted {
            nation: 1,
            kind: 2,
            turn: 8,
        }),
    ]
}

fn events_b() -> Vec<E> {
    vec![
        E::GoodsTraded(GoodsTraded {
            market: 1,
            good: 2,
            bought: true,
            requested: 7,
            filled: 7,
            price: 33,
            price_continent: None,
            turn: 3,
        }),
        E::ConsignmentChanged(ConsignmentChanged {
            market: 1,
            good: 2,
            requested: 7,
            change: 4,
            pending: 4,
        }),
        E::PlayerConsignmentSettled(fes_sim::stats::PlayerConsignmentSettled {
            market: 1,
            good: 2,
            filled: 3,
            proceeds: 99,
            operator_fee: 0,
            continent: 0,
            turn: 3,
        }),
        E::GoodsShown(GoodsShown {
            node: 4,
            good: 2,
            quantity: 7,
            counted: 700,
            turn: 5,
        }),
        E::GuildJoined(GuildJoined {
            guild: 1,
            expires_turn: 60,
            fee: 200,
        }),
        E::GuildMembershipExpired(GuildMembershipExpired { guild: 1, turn: 60 }),
        E::HouseholdsUpdated(HouseholdsUpdated { year: 1 }),
        E::IncomeTaxCollected(IncomeTaxCollected {
            year: 1,
            households: 1000,
            companies: 500,
        }),
        E::LicenseBought(LicenseBought {
            base_good: 3,
            nation: 0,
            expires_turn: 80,
            price: 400,
        }),
        E::LicenseExpired(LicenseExpired {
            base_good: 3,
            nation: 0,
            turn: 80,
        }),
        E::LoanRepaid(LoanRepaid {
            nation_node: 2,
            turn: 12,
        }),
        E::LoanTaken(LoanTaken {
            nation_node: 2,
            amount: 1000,
            balance: 1100,
            weekly_payment: 50,
        }),
        E::Lobbied(Lobbied {
            nation: 0,
            policy: 1,
            base_good: 2,
            direction: -1,
            amount: 250,
        }),
    ]
}

fn events_e() -> Vec<E> {
    vec![
        E::LostWarehouseCleared(LostWarehouseCleared {
            facility: 3,
            lost: vec![(2, 7), (4, 1)],
            turn: 20,
        }),
        E::MarginCalled(MarginCalled {
            nation_node: 2,
            shortfall: 90,
            sale_turn: 14,
        }),
        E::MarketBurst(MarketBurst {
            kind: AssetMarketKind::Property,
            node: 1,
            premium: Fx::from_raw(65536),
            turn: 15,
        }),
        E::MarketHeated(MarketHeated {
            kind: AssetMarketKind::Stock,
            node: 1,
            premium: Fx::from_raw(32768),
            turn: 15,
        }),
        E::MerchantBankrupt(MerchantBankrupt {
            merchant: 4,
            turn: 16,
        }),
        E::MerchantVehicleBought(MerchantVehicleBought {
            agent: 4,
            vehicle: 1,
        }),
        E::MiningRightGranted(MiningRightGranted {
            facility: 3,
            nation: 1,
            metal: 0,
            expires_turn: 260,
            fee: 20_800,
        }),
        E::MiningRightLapsed(MiningRightLapsed {
            facility: 3,
            nation: 1,
            metal: 0,
        }),
        E::NationMinted(NationMinted {
            nation: 1,
            continent: 1,
            year: 2,
            coins: 4_500,
            solith: 25,
            argen: 25,
        }),
        E::NobleContractBroken(NobleContractBroken {
            vassal: 1,
            lord: 2,
            turn: 17,
        }),
        E::NpcLoanDefaulted(NpcLoanDefaulted {
            facility: 3,
            merchant: -1,
            nation_node: 2,
            turn: 18,
        }),
        E::PeopleMigrated(PeopleMigrated {
            from: 1,
            to: 2,
            people: 120,
        }),
        E::ShareCountChanged(ShareCountChanged {
            issuer_kind: 1,
            issuer: 3,
            change: ShareChange::Consolidation as u8,
            count: -900,
            player_coins: 12,
            turn: 22,
        }),
    ]
}

fn events_c() -> Vec<E> {
    vec![
        E::PlayerArrived(PlayerArrived { node: 4, turn: 9 }),
        E::PolicyReviewed(PolicyReviewed {
            nation: 1,
            year: 2,
            toll_step: 1,
            license_price_step: -1,
            license_added: 2,
            license_removed: -1,
            influence: 40,
        }),
        E::RoadBuilt(RoadBuilt {
            from: 1,
            to: 2,
            turn: 19,
        }),
        E::RoadLost(RoadLost {
            from: 1,
            to: 2,
            turn: 21,
        }),
        E::ShortCalled(ShortCalled {
            nation: 1,
            shortfall: 70,
            cover_turn: 22,
        }),
        E::ShortsCovered(ShortsCovered {
            nation: 1,
            cost: 80,
            lent: 10,
            turn: 23,
        }),
        E::StateProjectFinished(StateProjectFinished {
            kind: 1,
            node: 2,
            turn: 24,
        }),
        E::StatisticsPublished(StatisticsPublished { year: 2 }),
        E::SubsidyEnacted(SubsidyEnacted {
            nation: 1,
            good: 2,
            turn: 25,
        }),
        E::SupplyContractBroken(SupplyContractBroken {
            seller: 1,
            buyer: 2,
            responsible: 2,
            undelivered: 3,
            unpaid: 12,
        }),
        E::SupplyContractSigned(SupplyContractSigned {
            seller: 1,
            buyer: 2,
            quantity: 5,
            unit_price: 44,
        }),
        E::TripEncounter(TripEncounter {
            destination: 3,
            loss: 1,
            loss_value: 60,
            refund: 10,
            turn: 26,
        }),
        E::TripStarted(TripStarted {
            destination: 3,
            arrival_turn: 28,
            paid: quote(),
            turn: 26,
        }),
        E::WorldEventStarted(WorldEventStarted {
            definition: 1,
            node: 2,
            turn: 27,
        }),
    ]
}

fn events_f() -> Vec<E> {
    vec![
        E::RequestExpired(RequestExpired {
            poster: Poster::Facility(3),
            node: 2,
            good: 5,
            units: 12,
            refunded: 480,
            turn: 28,
        }),
        E::RequestFilled(RequestFilled {
            poster: Poster::Town(2),
            node: 2,
            good: 5,
            reward: 44,
            turn: 29,
        }),
        E::RequestPosted(RequestPosted {
            poster: Poster::Facility(3),
            node: 2,
            good: 5,
            quantity: 12,
            reward: 40,
            deadline: 36,
            turn: 28,
        }),
    ]
}

/// The events of Plan 4a Task 12.
fn events_g() -> Vec<E> {
    vec![
        E::BankRecapitalised(BankRecapitalised {
            bank: 104,
            nation: 1,
            anew: false,
            shares: 2_500,
            coins: 40_000,
            turn: 30,
        }),
        E::LoanWrittenOff(LoanWrittenOff {
            bearer: BEARER_DEPOSITORS,
            nation: 1,
            bank: 103,
            amount: 900,
            turn: 30,
        }),
        E::FundRedemptionShort(FundRedemptionShort {
            bank: 103,
            households: true,
            units_asked: 5_000,
            units_paid: 1_200,
            turn: 30,
        }),
    ]
}

/// The events of Plan 4c.
fn events_h() -> Vec<E> {
    let (nation, kind, year) = (1, 1, 12);
    vec![
        E::Debased(Debased {
            nation,
            old_fineness: 1000,
            new_fineness: 900,
            year,
        }),
        E::EmergencyStarted(EmergencyStarted { nation, kind, year }),
        E::EmergencyEnded(EmergencyEnded { nation, kind, year }),
        E::RecoinageStarted(RecoinageStarted { nation, year }),
        E::RecoinageCompleted(RecoinageCompleted { nation, year }),
        E::StandardCoinChanged(StandardCoinChanged {
            continent: 0,
            issuer: 1,
            fineness: 900,
            year,
        }),
    ]
}

/// The events of the building race.
fn events_i() -> Vec<E> {
    let (kind, turn) = (6, 30);
    vec![
        E::BuildingFinished(BuildingFinished {
            kind,
            place: 4,
            turn,
        }),
        E::BuildingLost(BuildingLost {
            kind,
            place: 4,
            turn,
        }),
        E::WorkGivenUp(WorkGivenUp {
            kind,
            from: 4,
            turn,
        }),
    ]
}

/// The events of founded companies.
fn events_j() -> Vec<E> {
    let company = 40;
    vec![
        E::CompanyFounded(CompanyFounded {
            company,
            kind: CompanyKind::LimitedPartnership,
            node: 4,
            facility: 12,
            owners: vec![(Account::Noble(4), 60_000), (Account::Merchant(7), 50_000)],
        }),
        E::CompanyBankrupt(CompanyBankrupt {
            company,
            proceeds: 70_000,
            paid: 75_000,
            lost: 15_000,
            by_members: 5_000,
        }),
        E::CompanyClosed(CompanyClosed {
            company,
            paid_out: 80_000,
        }),
    ]
}

fn events_k() -> Vec<E> {
    vec![
        E::PlayerEquitySale(PlayerEquitySale {
            issuer_kind: 3,
            issuer: 40,
            requested: 5,
            filled: 4,
            continent: 0,
            coins: 120,
            account: Account::Player(0),
            credited: 120,
            fund: Some((2, 1, 120)),
        }),
        E::GuildHallCargoMoved(GuildHallCargoMoved {
            guild: 1,
            good: 2,
            to_hall: true,
            requested: 3,
            moved: 3,
            source_before: 5,
            source_after: 2,
            destination_after: 7,
        }),
        E::PlayerLoanPayment(PlayerLoanPayment {
            lender: 1,
            continent: 0,
            requested: 100,
            before: 300,
            paid: 100,
            after: 200,
        }),
        E::PlayerRequestSettled(PlayerRequestSettled {
            request: 12,
            node: 4,
            good: 2,
            currency: 0,
            units: 3,
            gross: 90,
            tax: 5,
            returned: 10,
            forfeited: 0,
            turn: 30,
            status: PlayerRequestStatus::Delivered,
        }),
        E::PlayerRoadWeek(PlayerRoadWeek {
            from: 4,
            to: 5,
            continent: 0,
            paid: 100,
            reserved: -20,
            estimate: 400,
            remaining: 300,
            steps: 1,
            weeks: 4,
            given_up: false,
            staged: true,
            turn: 30,
        }),
        E::ShipBought(ShipBought {
            price: 500,
            continent: 0,
            seized: true,
            clearing_continent: 0,
            cleared: 500,
            offset: 400,
            refund: 100,
        }),
    ]
}

fn events_d() -> Vec<E> {
    let cmd = Some(P::BuyShip);
    vec![
        E::CommandApplied {
            command: cmd.clone(),
            turn: 3,
        },
        E::CommandApplied {
            command: None,
            turn: 3,
        },
        E::CommandRejected {
            command: cmd,
            code: fes_sim::RejectCode::Other,
            args: Vec::new(),
            reason: "no money".to_string(),
            turn: 3,
        },
        E::Other {
            type_name: "TestEvent".to_string(),
        },
        E::ScenarioDialog {
            event: "offer".to_string(),
            text: "Bring grain".to_string(),
            coins: 900,
            continent: 0,
            turn: 4,
        },
        E::ObjectiveDone {
            objective: "deliver".to_string(),
            turn: 5,
        },
        E::ScenarioEnded {
            net_profit: -120,
            objectives_done: 1,
            turn: 20,
        },
    ]
}

/// A board view with an open request and the player's lot: two towns post at the player's node.
fn requests_view(sim: &mut fes_sim::Simulation) -> views::BoardView {
    use fes_sim::agents::requests::player::PLAYER_GROUP;
    use fes_sim::agents::requests::{NewRequest, RequestBoard};
    use fes_sim::testing::requests::post_funded;
    let node = sim
        .world()
        .get::<fes_sim::agents::player::PlayerState>()
        .node;
    let turn = sim.context().turn();
    let request = |good, node| NewRequest {
        poster: Poster::Town(node),
        node,
        good,
        min_grade: fes_core::GoodId(good).grade(),
        quantity: 20,
        reward: 30,
        posted: turn - 1,
        deadline: turn + 6,
    };
    let world = &mut sim.context_mut().world;
    // The facilities' own requests are on the board already: the lot is of the first town request.
    let first = world.get::<RequestBoard>().len();
    for good in [2, 5] {
        let house = fes_sim::stats::Account::Noble(node);
        post_funded(world, request(good, node), house);
    }
    let board = world.get_mut::<RequestBoard>();
    assert!(board.take_lot(first, PLAYER_GROUP, 5, 15, 0));
    views::requests(sim.context())
}

#[test]
fn write_web_fixtures() {
    let commands = commands();
    // The web contract still omits CancelPurchase and WaitOnRoad.
    assert_eq!(commands.len(), 54, "one sample per web command variant");
    write("commands.json", &commands);
    let events = events();
    // The web contract omits PurchaseCancelled. CommandApplied has two samples.
    assert_eq!(events.len(), 65 + 4 + 3 + 6 + 3 + 6);
    write("events.json", &events);

    let mut sim = build_sample(&[]);
    let report = sim.step().expect("step");
    write(
        "turn_report.json",
        &sorted(serde_json::json!({ "turn": report.turn, "events": report.events })),
    );
    let ctx = sim.context();
    write("purse.json", &views::purse(ctx));
    write("cargo.json", &views::cargo(ctx));
    write("consignments.json", &views::consignments(ctx));
    write("playerBills.json", &views::player_bills(ctx));
    write("contracts.json", &views::contracts(ctx));
    write("shares.json", &views::shares(ctx));
    write("licences.json", &views::licences(ctx));
    write("caravans.json", &views::caravans(ctx));
    write("companyFilings.json", &views::company_filings(ctx));
    write("newspapers.json", &views::newspapers(ctx));
    write("coinage.json", &views::coinage(ctx));
    write("credibility.json", &views::credibility(ctx));
    write("metals.json", &views::metals(ctx));
    write("statement.json", &views::statement(ctx));
    write("privateBanks.json", &private_banks_view());
    write("map.json", &views::map(ctx));
    write("goods.json", &views::goods(ctx));
    write("chronicle.json", &views::chronicle(ctx));
    write(
        "start_mark.json",
        &ctx.world.get::<fes_sim::world::StartMark>().turn,
    );
    write("requests.json", &requests_view(&mut sim));
    let m = market_view(&sim, fes_core::NodeId(views::purse(sim.context()).node));
    let quotes: Vec<_> = m
        .quotes
        .iter()
        .map(|q| {
            let offer = views::sell_offer(sim.context(), (q.price.raw() >> 16) as i32);
            serde_json::json!({"good": q.good.0, "price": q.price, "stock": q.stock, "offer": offer})
        })
        .collect();
    write(
        "market.json",
        &sorted(serde_json::json!({ "quotes": quotes })),
    );
    write_exchange(&mut sim);
    write_scenario_views();
}

/// The private banks view with the player at a branch of the sample nation, holding a deposit, a
/// time deposit, fund units, shares and a money order there.
fn private_banks_view() -> views::PrivateBanksView {
    use common::bank_kit::{banks, continent, give_coins, with};
    use fes_sim::agents::private_banks::{deposits, fund, postal, shares, term};
    use fes_sim::agents::{asset_prices, PrivateBanks};
    let mut sim = build_sample(&[]);
    sim.step().expect("step");
    common::banks::player_at_branch(&mut sim, common::bank_kit::NATION);
    let [_, trade] = banks(&sim);
    give_coins(&mut sim, 100_000);
    let purse = fes_sim::stats::Account::Player(continent(&sim) as i32);
    let weeks = sim.context().services.database.config.bank_term_weeks[0];
    with(&mut sim, |w, c| {
        assert_eq!(deposits::deposit(w, purse, trade, 20_000), 20_000);
        assert_eq!(
            term::open_deposit(w, c, purse, trade, weeks, 10_000),
            10_000
        );
        let units = w.get::<fund::FundTable>().of_bank(trade).expect("a fund");
        assert!(fund::subscribe(w, units, purse, 5_000) > 0);
        let holders = w.get_mut::<shares::BankShareTable>();
        holders.add(
            trade,
            asset_prices::households_holder(common::bank_kit::NATION as i32),
            -100,
        );
        holders.add(trade, asset_prices::PLAYER_HOLDER, 100);
    });
    let here = views::private_banks(sim.context()).here;
    let to = here.order_destinations[0];
    postal::send_order(sim.context_mut(), purse, here.node, to, 300).expect("an order");
    let seen = views::private_banks(sim.context());
    let at = |bank: i32| {
        seen.banks
            .iter()
            .find(|b| b.bank == bank)
            .expect("the bank")
    };
    let postal_bank = sim.world().get::<PrivateBanks>().postal[common::bank_kit::NATION];
    assert!(at(trade).player.deposit > 0 && !at(trade).player.term_deposits.is_empty());
    assert!(at(trade).player.units > 0 && at(trade).player.shares > 0);
    assert!(!at(postal_bank).player.orders.is_empty());
    seen
}

/// The exchange view at the first bank branch that lists shares, so the sample has rows.
fn write_exchange(sim: &mut fes_sim::Simulation) {
    use fes_sim::agents::player::PlayerState;
    use fes_sim::world::NodeTable;
    let count = sim.context().services.get::<NodeTable>().count() as i32;
    for node in 0..count {
        sim.context_mut().world.get_mut::<PlayerState>().node = node;
        let list = views::exchange(sim.context());
        if !list.is_empty() {
            write("exchange.json", &list);
            return;
        }
    }
    panic!("no bank lists shares");
}

/// The scenario views (results statement, objectives, scenario contracts) of a running scenario.
fn write_scenario_views() {
    let text = r#"(id: "t", title: "T", seed: 3, start_node: "aur_n1_r1_c1_v1", start_coins: 500,
        weeks: 4, objectives: [(id: "o", text: "Profit", goal: NetProfit(10))],
        events: [(id: "e", trigger: Week(1), effects: [OfferContract(id: "c", good: "grain",
        quantity: 2, node: "aur_n1_r1_c1", reward: 90, deadline_week: 3, text: "Bring")])])"#;
    let def = fes_sim::scenario::ScenarioDef::parse(text).expect("scenario");
    let source = fes_data::FileDataSource::new(common::data_dir());
    let mut sim = fes_sim::SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .scenario(def)
        .build()
        .expect("build");
    sim.step().expect("step");
    write("results.json", &sim.statement().expect("statement"));
    write("objectives.json", &sim.objectives());
    write("scenario_contracts.json", &sim.scenario_contracts());
    let buy = P::BuyGoods {
        good: 1,
        quantity: 2,
        pay_from_deposit: false,
    };
    sim.queue(buy.clone().into_command());
    let preview = sim.preview_queued(buy.into_command().as_ref());
    write("command_preview.json", &preview);
}

fn commands() -> Vec<P> {
    [commands_a(), commands_b(), commands_c(), commands_d()].concat()
}

fn events() -> Vec<E> {
    [
        events_a(),
        events_b(),
        events_e(),
        events_g(),
        events_c(),
        events_f(),
        events_h(),
        events_i(),
        events_j(),
        events_k(),
        events_d(),
    ]
    .concat()
}
