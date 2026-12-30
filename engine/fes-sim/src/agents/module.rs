//! The agents module (C# `AgentsModule.Register`): every agents component, in C# order.
use super::buildings::BuildingState;
use super::cargo::CargoTable;
use super::companies::Companies;
use super::discontent::Discontent;
use super::dispositions::{draw_new, Dispositions};
use super::eras::TradeState;
use super::facilities::FacilityTable;
use super::genetics::MerchantGenetics;
use super::groups::{GroupTable, GuildMembershipTable};
use super::licenses::LicenseTable;
use super::local_rule::LocalRule;
use super::merchants::AgentTable;
use super::player::PlayerState;
use super::private_banks::types::set_type_policies;
use super::regional_guilds::books::GuildBooks;
use super::research::{Research, ResearchSystem};
use super::seeding::{seed_column, seed_money};
use super::ship::PlayerShip;
use super::splendour::Splendour;
use super::start::methods::StartMethods;
use super::trade_books::TradeBooks;
use super::{add_finance_and_state_tables, add_securities_tables, add_society_tables};
use crate::clock::SimClock;
use crate::error::SimError;
use crate::module::{Module, SimBuilder};
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable};
use fes_data::database::GameDatabase;
use std::sync::Arc;

/// Registers the agents tables. Requires the world and economy modules; registers the production system.
pub struct AgentsModule;

impl Module for AgentsModule {
    fn id(&self) -> &'static str {
        "agents"
    }

    fn requires(&self) -> &[&'static str] {
        &["world", "economy"]
    }

    /// After what is known and in trade, in C# order: player, cargo, licenses, ship, finance and
    /// state tables, facilities, securities, merchants, groups (founded, then owners assigned),
    /// guild memberships, policy, guidance, genetics, the money seed, LOD state.
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        let db = Arc::clone(&b.services.database);
        let seed = b.world.get::<SimClock>().seed;
        add_eras(b, &db)?;
        let nodes = b.services.get::<NodeTable>();
        let mut player = if db.config.world_prehistory_weeks > 0 {
            PlayerState::new(nodes)
        } else {
            PlayerState::at_start(nodes, &db.config, seed)?
        }
        .with_tiles(&b.services.map);
        let player_coins = player.coins.iter_mut().map(std::mem::take).collect();
        b.world.add(player)?;
        seed_column(&mut b.world, Account::Player, player_coins);
        b.world.add(CargoTable::default())?;
        b.world.add(LicenseTable::default())?;
        b.world.add(PlayerShip::default())?;
        add_finance_and_state_tables(b)?;

        let nodes = b.services.get::<NodeTable>();
        let mut facilities = FacilityTable::spawn(nodes, &db, seed, &b.world);
        let facility_nodes = facilities.node.clone();
        add_securities_tables(b, &facility_nodes)?;

        let nodes = b.services.get::<NodeTable>();
        let mut merchants = AgentTable::spawn(nodes, &db, seed);
        let mut groups = GroupTable::found(nodes, &db, &facilities);
        groups.assign_owners(nodes, &db, &mut facilities, &mut merchants);
        let mut facility_cash: Vec<_> = facilities.cash.iter_mut().map(std::mem::take).collect();
        if db.config.world_sized_start {
            facility_cash.clear(); // The sized start computes its own facility working capital.
        }
        let merchant_cash = merchants.cash.iter_mut().map(std::mem::take).collect();
        let group_cash = groups.cash.iter_mut().map(std::mem::take).collect();
        let continents = nodes.continent_count();
        b.world.add(super::InputStore::at_start(&facilities, &db))?;
        b.world
            .add(crate::seasons::crops::StandingCrops::default())?;
        let cells = b.world.get::<crate::economy::MarketStore>().cell_count();
        b.world
            .add(crate::seasons::sold_out::WeekDemand::new(cells))?;
        b.world.add(super::RequestBoard::default())?;
        b.world.add(super::receipts::ReceiptBook::default())?;
        b.world.add(super::known_quotes::KnownQuotes::default())?;
        b.world.add(facilities)?;
        b.world.add(merchants)?;
        b.world.add(groups)?;
        seed_column(&mut b.world, Account::Facility, facility_cash);
        seed_column(&mut b.world, Account::Merchant, merchant_cash);
        seed_column(&mut b.world, Account::Group, group_cash);
        b.world.add(Companies::default())?;
        b.world
            .add(super::companies::shares::CompanyShareTable::default())?;
        b.world.add(Dispositions::default())?;
        let nodes = b.services.get::<NodeTable>().count();
        b.world.add(BuildingState::new(nodes))?;
        b.world.add(GuildMembershipTable::default())?;
        b.world.add(MerchantExitStats::default())?;
        add_society_tables(b)?;
        b.world.add(MerchantGenetics::new(continents))?;
        let nodes = b.services.get::<NodeTable>();
        let calendar = b.services.get();
        super::start::crops::seed(&mut b.world, calendar, &db);
        super::start::balances::seed(&mut b.world, nodes, b.services.get(), calendar, &db)?;
        let rule = LocalRule::at_start(&b.world, nodes, &db.config);
        b.world.add(rule)?;
        super::private_banks::found(b)?;
        let nodes = b.services.get::<NodeTable>();
        seed_money(&mut b.world, nodes, &db.config);
        crate::economy::coinage::set_up_coinage(&mut b.world, &db.config, seed);
        crate::economy::credibility::set_up_credibility(&mut b.world);
        crate::economy::mining_rights::set_up_rights(&mut b.world, &b.services);
        crate::economy::metal_flows::set_up_metal_flows(&mut b.world, &db.config, seed);
        b.world
            .get_mut::<GroupTable>()
            .draw_habits(seed, &db.config);
        let nodes = b.services.get::<NodeTable>().count();
        draw_new(&mut b.world, seed, nodes, &db.config.dispositions);
        set_type_policies(&mut b.world, &db.config);
        add_books(b)?;
        register_systems(b)
    }
}

fn add_books(b: &mut SimBuilder) -> Result<(), SimError> {
    let books = TradeBooks::at_start(b.world.get());
    b.world.add(books)?;
    let guilds = GuildBooks::at_start(&b.world);
    b.world.add(guilds)?;
    let swing = super::price_swing::at_start(&b.world);
    let discontent = Discontent::new(b.world.get(), swing);
    b.world.add(discontent)?;
    let nodes = b.services.get::<NodeTable>();
    let nations = b.services.get::<NodeBanks>().nation_count(nodes);
    let groups = b.world.get::<GroupTable>().count();
    let splendour = Splendour::new(nodes.count(), groups, nations as usize);
    b.world.add(splendour)?;
    Ok(())
}

/// What is known and in trade, and by which methods the world starts.
fn add_eras(b: &mut SimBuilder, db: &GameDatabase) -> Result<(), SimError> {
    let nodes = b.services.get::<NodeTable>();
    let nations = b.services.get::<NodeBanks>().nation_count(nodes) as usize;
    let methods = StartMethods::new(db, nodes);
    b.world.add(Research::at_start(db, nations))?;
    b.world.add(TradeState::at_start(db))?;
    b.services.add(methods)
}

fn register_systems(b: &mut SimBuilder) -> Result<(), SimError> {
    b.add_system(Box::new(super::TravelSystem))?;
    b.add_system(Box::new(super::MerchantSystem::default()))?;
    b.add_system(Box::new(crate::seasons::spoilage::StoreSpoilageSystem))?;
    b.add_system(Box::new(super::ProductionSystem))?;
    b.add_system(Box::new(super::requests::makers::MakerSystem))?;
    if b.services.get::<crate::world::RouteTable>().on_tiles() {
        b.add_system(Box::new(super::sites::SiteSystem))?;
    }
    b.add_system(Box::new(super::requests::RequestSystem::default()))?;
    b.add_system(Box::new(super::HouseholdSpendingSystem))?;
    b.add_system(Box::new(super::HomeSurplusSystem))?;
    b.add_system(Box::new(super::bank_system::BankSystem))?;
    b.add_system(Box::new(super::private_banks::system::PrivateBankSystem))?;
    b.add_system(Box::new(super::roads::RoadSystem))?;
    if b.services.get::<crate::world::RouteTable>().on_tiles() {
        b.add_system(Box::new(super::tile_works::TileWorksSystem))?;
    }
    b.add_system(Box::new(ResearchSystem))?;
    b.add_system(Box::new(super::state_spending::StateSpendingSystem))?;
    b.add_system(Box::new(super::labor_market::LaborMarketSystem::default()))?;
    b.add_system(Box::new(super::defense::DefenseSystem::default()))?;
    b.add_system(Box::new(super::ventures::VentureSystem))?;
    b.add_system(Box::new(super::asset_markets::AssetMarketSystem::default()))?;
    b.add_system(Box::new(super::finance_system::FinanceSystem))?;
    b.add_system(Box::new(super::facilities::remote_sale::FacilityRemoteSale))?;
    b.add_system(Box::new(super::shorts::ShortSystem))?;
    b.add_system(Box::new(super::eras::EraSystem))?;
    b.add_system(Box::new(super::eras::MethodReviewSystem))?;
    b.add_system(Box::new(super::income_tax::IncomeTaxSystem))?;
    b.add_system(Box::new(super::nobles::NobleSystem))?;
    b.add_system(Box::new(super::splendour::owners::OwnerSystem))?;
    b.add_system(Box::new(super::migration_system::MigrationSystem::default()))?;
    b.add_system(Box::new(
        super::state_projects::StateProjectSystem::default(),
    ))?;
    b.add_system(Box::new(super::subsidies::SubsidySystem::default()))?;
    b.add_system(Box::new(super::HouseholdGrowthSystem))?;
    b.add_system(Box::new(super::investment::InvestmentSystem::default()))?;
    b.add_system(Box::new(
        super::merchant_vehicles::MerchantVehicleSystem::default(),
    ))?;
    b.add_system(Box::new(super::order_system::OrderSystem))?;
    b.add_system(Box::new(
        super::demand_forecast::DemandForecastSystem::default(),
    ))?;
    b.add_system(Box::new(
        super::merchant_membership::MerchantMembershipSystem::default(),
    ))?;
    b.add_system(Box::new(super::contract_system::ContractSystem::default()))?;
    b.add_system(Box::new(
        super::strategic_subsidy::StrategicSubsidySystem::default(),
    ))?;
    b.add_system(Box::new(super::credit_system::CreditSystem::default()))?;
    b.add_system(Box::new(super::debt_service::DebtServiceSystem))?;
    b.add_system(Box::new(super::policy_system::PolicySystem))?;
    b.add_system(Box::new(super::local_rule::toll::TollParts))?;
    b.add_system(Box::new(super::local_rule::LocalRuleSystem))?;
    b.add_system(Box::new(
        super::merchant_generation::MerchantGenerationSystem::default(),
    ))?;
    b.add_system(Box::new(super::guidance::GuidanceSystem))?;
    b.add_system(Box::new(super::groups::GroupSystem))?;
    b.add_system(Box::new(super::licenses::LicenseSystem))
}
