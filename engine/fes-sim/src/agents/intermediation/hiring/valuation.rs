//! D4 market consideration and V07 severance value at a quarter opening.
use super::scans;
use crate::agents::balance_sheet::merchant_loan;
use crate::agents::cargo::CargoTable;
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount};
use crate::agents::intermediation::tax_books::lot_basis;
use crate::agents::merchant_vehicles::vehicle_good;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{AgentTable, ContractTable};
use crate::economy::markets::lot_owner_currency;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable};
use crate::{SimContext, WorldState};
use fes_core::Fx;

pub(in crate::agents::intermediation) const SCALE: i128 = Fx::ONE_RAW as i128;

#[derive(Clone, Copy, Debug)]
pub(in crate::agents::intermediation) struct RowTransferValues {
    /// Signed market NAV in consideration currency, rounded to a whole coin.
    pub market: i64,
    /// V10 market value with working cash excluded before rounding.
    pub market_without_cash: i64,
    /// Signed book NAV in the row's home currency, including fractional tax cost.
    pub book: TaxAmount,
}

/// Read the row's own assets and legal debts. Called at opening before the currency
/// system runs, so the saved `CurrencyState` still holds the preceding turn's rates.
pub(in crate::agents::intermediation) fn row_transfer_values(
    ctx: &SimContext,
    row: i32,
    payer_group: i32,
    consideration_currency: i32,
) -> Option<RowTransferValues> {
    ctx.world.probe().time("valuation/row_transfer", || {
        transfer_values(ctx, row, payer_group, consideration_currency, false)
    })
}

/// A final exit prices the group's transferable inventory with the row's assets.
/// Already-deducted group inventory supplies no additional V07 severance basis.
pub(in crate::agents::intermediation) fn closing_transfer_values(
    ctx: &SimContext,
    row: i32,
    group: i32,
    consideration_currency: i32,
) -> Option<RowTransferValues> {
    ctx.world.probe().time("valuation/closing_transfer", || {
        can_transfer_company_title(ctx, group)
            .then(|| transfer_values(ctx, row, group, consideration_currency, true))
            .flatten()
    })
}

/// Price only the inventory retained by a closing estate after its member left.
pub(in crate::agents::intermediation) fn company_stock_transfer_value(
    ctx: &SimContext,
    group: i32,
    reference_home: i32,
    consideration_currency: i32,
) -> Option<i64> {
    if !can_transfer_company_title(ctx, group)
        || !(0..ctx.world.get::<CurrencyState>().continent_count() as i32)
            .contains(&consideration_currency)
    {
        return None;
    }
    let (world, nodes) = (&ctx.world, ctx.services.get::<NodeTable>());
    let quote = |good, units| {
        home_market_value(
            world,
            nodes,
            reference_home,
            good,
            units,
            consideration_currency,
        )
    };
    i64::try_from(round_half_away(
        company_stock_market_raw(ctx, group, quote),
        SCALE,
    ))
    .ok()
}

/// Only the old company's legal title is checked. Client property never enters its estate.
pub(in crate::agents::intermediation) fn can_transfer_company_title(
    ctx: &SimContext,
    group: i32,
) -> bool {
    let world = &ctx.world;
    let seller = Account::Group(group);
    let cells = MarketStore::shelf_cells(ctx, seller);
    world
        .get::<MarketStore>()
        .can_transfer_company_stock(group, cells.as_ref())
        && !CargoTable::company_stock_encumbered(ctx, group)
        && !world
            .get::<ContractTable>()
            .intermediation
            .shipments
            .values()
            .any(|leg| leg.owner == seller && leg.units > 0)
}

/// Call after final assessment and before closing the company. Existing client lots,
/// legal contracts and physical custody stay with their owners.
pub(in crate::agents::intermediation) fn transfer_company_title(
    ctx: &mut SimContext,
    group: i32,
    row: i32,
) {
    MarketStore::index_shelf_owners(ctx);
    assert!(can_transfer_company_title(ctx, group));
    let (seller, recipient) = (Account::Group(group), Account::Merchant(row));
    let nodes = ctx.services.get::<NodeTable>();
    let source =
        lot_owner_currency(&ctx.world, nodes, seller).expect("closing company has a currency");
    let destination = lot_owner_currency(&ctx.world, nodes, recipient)
        .expect("departing merchant has a currency");
    let implicit_currency = (source != destination).then_some(source);
    let cells = MarketStore::shelf_cells(ctx, seller);
    ctx.world.get_mut::<MarketStore>().transfer_company_stock(
        group,
        row,
        implicit_currency,
        cells.as_ref(),
    );
    CargoTable::transfer_company_stock(ctx, group, row, implicit_currency);
    crate::agents::research::houses_ended(&mut ctx.world, group);
    crate::agents::plots::pass_on(&mut ctx.world, seller, recipient);
    ctx.timed("valuation/transfer_title/refresh_sale_currencies", |ctx| {
        MarketStore::refresh_retitled_sale_currencies(ctx, seller, recipient, cells)
    });
}

fn transfer_values(
    ctx: &SimContext,
    row: i32,
    payer_group: i32,
    consideration_currency: i32,
    include_company_stock: bool,
) -> Option<RowTransferValues> {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let index = usize::try_from(row).ok()?;
    let home = *agents.home.get(index)?;
    let nodes = ctx.services.get::<NodeTable>();
    let currency = node_currency(nodes, home);
    let rates = world.get::<CurrencyState>();
    if !(0..rates.continent_count() as i32).contains(&consideration_currency) {
        return None;
    }
    let account = Account::Merchant(row);
    let contracts = world.get::<ContractTable>();
    let markets = world.get::<MarketStore>();
    let quarterly = quarterly_taxpayer(world, Account::Group(payer_group), ctx.turn()).is_some();
    let to_market = |raw, from| revalue(rates, raw, from, consideration_currency);
    let to_book = |raw, from| revalue(rates, raw, from, currency);
    let home_price =
        |good, units| home_market_value(world, nodes, home, good, units, consideration_currency);
    let cash = TaxAmount::from_coins(own_coins(world, index)).raw();
    let mut market = to_market(cash, currency);
    let mut book = cash;
    let mut add_lot = |good, units, basis, basis_currency: Option<i32>| {
        market += home_price(good, units);
        book += to_book(
            lot_basis(basis, quarterly, payer_group),
            basis_currency.unwrap_or(currency),
        );
    };
    for (good, lot) in scans::owned_cargo(ctx, account) {
        add_lot(good, lot.units, lot.basis, lot.basis_currency);
    }
    let cells = MarketStore::shelf_cells(ctx, account);
    for (cell, lot) in markets.lots_owned_by(account, cells.as_ref()) {
        add_lot(
            markets.cell_good[cell],
            lot.units,
            lot.basis,
            lot.basis_currency,
        );
    }
    if let Some(good) = vehicle_good(&ctx.services.database, agents.vehicle[index]) {
        market += home_price(good, 1);
    }
    if let Some(vehicle) = contracts.company_tax.vehicle_books.get(&row) {
        if vehicle.taxpayer == Account::Group(payer_group) {
            book += to_book(vehicle.remaining_book_value().raw(), vehicle.currency);
        }
    }
    for (currency, amount) in row_debts(ctx, row, payer_group) {
        let raw = TaxAmount::from_coins(amount).raw();
        market -= to_market(raw, currency);
        book -= to_book(raw, currency);
    }
    if include_company_stock {
        market += company_stock_market_raw(ctx, payer_group, home_price);
    }
    Some(RowTransferValues {
        market: i64::try_from(round_half_away(market, SCALE)).ok()?,
        market_without_cash: i64::try_from(round_half_away(
            market - to_market(cash, currency),
            SCALE,
        ))
        .ok()?,
        book: TaxAmount::from_raw(book),
    })
}

/// What the units would bring at the market nearest to `home`, in raw coins of `to`.
pub(in crate::agents::intermediation) fn home_market_value(
    world: &WorldState,
    nodes: &NodeTable,
    home: i32,
    good: i32,
    units: i32,
    to: i32,
) -> i128 {
    let markets = world.get::<MarketStore>();
    find_nearest_market(nodes, markets, home, good).map_or(0, |(market, cell)| {
        let amount = i128::from(units) * i128::from(markets.price[cell]) * SCALE;
        let rates = world.get::<CurrencyState>();
        revalue(rates, amount, node_currency(nodes, market as i32), to)
    })
}

fn company_stock_market_raw(
    ctx: &SimContext,
    group: i32,
    price: impl Fn(i32, i32) -> i128,
) -> i128 {
    let owner = Account::Group(group);
    let markets = ctx.world.get::<MarketStore>();
    let cells = MarketStore::shelf_cells(ctx, owner);
    let shelf = markets
        .lots_owned_by(owner, cells.as_ref())
        .map(|(cell, lot)| price(markets.cell_good[cell], lot.units));
    let cargo = scans::titled_cargo(ctx, owner)
        .into_iter()
        .map(|(good, lot)| price(good, lot.units));
    shelf.chain(cargo).sum()
}

/// What the row owes others than the group it leaves, whose claim is no part of the price.
fn row_debts(
    ctx: &SimContext,
    row: i32,
    payer_group: i32,
) -> impl Iterator<Item = (i32, i64)> + '_ {
    let world = &ctx.world;
    let loan = merchant_loan(world, ctx.services.get::<NodeTable>(), row);
    let debtor = Account::Merchant(row);
    let obligations = scans::debt_amounts(ctx, |debt| debt.debtor == debtor);
    let capital = &world.get::<ContractTable>().partnership.capital_debts;
    let capital = capital
        .iter()
        .filter(move |debt| debt.debtor == debtor && debt.creditor != Account::Group(payer_group))
        .map(|debt| (debt.currency, debt.outstanding));
    loan.into_iter().chain(obligations).chain(capital)
}

pub(in crate::agents::intermediation) fn revalue(
    rates: &CurrencyState,
    amount: i128,
    from: i32,
    to: i32,
) -> i128 {
    let rate = i128::from(rates.rate(from as usize, to as usize).raw());
    amount / SCALE * rate + amount % SCALE * rate / SCALE
}

pub(in crate::agents::intermediation) fn round_half_away(value: i128, scale: i128) -> i128 {
    value / scale + (value % scale + value.signum() * (scale / 2)) / scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::bank_npc::merchant_borrower;
    use crate::agents::cargo::{merchant_holder, CargoLot};
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
    use crate::agents::intermediation::agency::{place_shelf, sign, ShelfAgreement};
    use crate::agents::intermediation::expected_profit::{
        expected_profit as forecast_profit, ExpectedProfit, ProfitForecast,
    };
    use crate::agents::intermediation::partnership::assets::row_assets;
    use crate::agents::intermediation::tax::TaxVehicleBook;
    use crate::agents::intermediation::tax_books::take_exit_inventory_in;
    use crate::agents::loans::NpcLoanTable;
    use crate::agents::merchant_vehicles::CART;
    use crate::agents::merchants::exits::rig::Solo;
    use crate::agents::private_banks::{deposits::deposit, merchants_bank};
    use crate::agents::GroupTable;
    use crate::economy::markets::InventoryBasis;
    use crate::world::NodeBanks;
    use crate::SimClock;
    use crate::{Simulation, SimulationBuilder};
    use fes_core::testing::free_data_dir;
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};

    fn home_and_market_cells(ctx: &SimContext, cart: i32) -> (i32, usize, i32, usize) {
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let markets = ctx.world.get::<MarketStore>();
        let (home, cart_cell) = (0..nodes.count() as i32)
            .filter(|&node| banks.nation_of(nodes, node) >= 0)
            .find_map(|node| {
                find_nearest_market(nodes, markets, node, cart).map(|(_, cell)| (node, cell))
            })
            .unwrap();
        let (stock, stock_cell) = markets
            .cell_good
            .iter()
            .copied()
            .filter(|&good| good != cart)
            .find_map(|good| {
                find_nearest_market(nodes, markets, home, good).map(|(_, cell)| (good, cell))
            })
            .unwrap();
        (home, cart_cell, stock, stock_cell)
    }

    #[test]
    fn valuations_follow_title_at_home_prices_and_carry_the_row_loan() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 13;
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let cart = vehicle_good(&ctx.services.database, CART).unwrap();
        let (home, cart_cell, stock, stock_cell) = home_and_market_cells(ctx, cart);
        let currency = node_currency(nodes, home);
        let lender = banks.nation_of(nodes, home);
        let groups = ctx.world.get_mut::<GroupTable>();
        let employer = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let annual = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 2);
        agents.group[row] = employer;
        agents.vehicle[row] = CART;
        let row = row as i32;
        let cargo = ctx.world.get_mut::<CargoTable>();
        let holder = merchant_holder(row);
        let basis = |acquisition, tax| {
            InventoryBasis {
                book: acquisition,
                group: None,
                tax: None,
            }
            .with_tax(employer, tax)
        };
        cargo.add_with_basis(holder, stock, 1, Some(basis(15, 20 * SCALE)));
        cargo.add_titled_lot(
            holder,
            stock,
            Account::Group(employer),
            None,
            CargoLot::in_currency(8, Some(basis(100, 100 * SCALE)), Some(currency)),
        );
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[cart_cell] = 50;
        markets.price[stock_cell] = 40;
        assert!(markets.consign_owned_with_basis(
            stock_cell,
            Account::Merchant(row),
            1,
            basis(35, 40 * SCALE)
        ));
        ctx.world
            .get_mut::<NpcLoanTable>()
            .add(merchant_borrower(row), lender, 10, 1);
        ctx.world
            .get_mut::<ContractTable>()
            .company_tax
            .vehicle_books
            .insert(
                row,
                TaxVehicleBook {
                    taxpayer: Account::Group(employer),
                    currency,
                    purchase_turn: 1,
                    life_weeks: Some(100),
                    basis: TaxAmount::from_coins(32),
                    depreciated: TaxAmount::from_coins(4),
                },
            );

        let value = row_transfer_values(ctx, row, employer, currency).unwrap();
        assert_eq!(value.market, 122);
        assert_eq!(value.book, TaxAmount::from_coins(80));
        let value = row_transfer_values(ctx, row, annual, currency).unwrap();
        assert_eq!(value.book, TaxAmount::from_coins(42));
    }

    #[test]
    fn coins_at_the_bank_are_part_of_what_a_group_is_worth() {
        let mut solo = Solo::new(5_000);
        let (row, owner, account) = (solo.row, solo.owner, solo.debtor());
        let currency = solo.currency();
        let worth = |solo: &mut Solo| {
            let ctx = solo.ctx();
            let value = row_transfer_values(ctx, row, owner, currency).unwrap();
            let assets = row_assets(&ctx.world, ctx.services.get(), &[], row);
            let without_cash = value.market_without_cash;
            (value.market, without_cash, value.book, assets.coins)
        };
        let in_hand = worth(&mut solo);
        let bank = merchants_bank(solo.world(), row).expect("a trade bank");
        assert_eq!(deposit(solo.world_mut(), account, bank, 4_000), 4_000);
        assert_eq!(worth(&mut solo), in_hand);
        assert_eq!(in_hand.3, 5_000);
    }

    #[test]
    fn foreign_values_keep_fractional_coins_until_the_quote_is_complete() {
        let mut rates = CurrencyState::new(2);
        rates.exchange_rate[0] = Fx::from_ratio(3, 2);
        assert_eq!(revalue(&rates, 3 * SCALE, 0, 1), 9 * SCALE / 2);
        assert_eq!(round_half_away(-9 * SCALE / 2, SCALE), -5);
    }

    #[test]
    fn last_row_takes_company_stock_after_v48_and_preserves_client_rights_on_reload() {
        for mode in [1, 2] {
            check_last_row_takes_company_stock(mode);
        }
    }

    /// Titles company stock on the market and in the row's cargo.
    fn stage_company_lots(ctx: &mut SimContext, estate: &EstateStock) {
        let EstateStock {
            company,
            row,
            home,
            source_currency,
            cell,
            good,
            currency,
        } = *estate;
        let owner = Account::Group(company);
        let basis = InventoryBasis {
            book: 14,
            group: None,
            tax: None,
        };
        let basis = basis.with_tax(company, 14 * SCALE);
        let markets = ctx.world.get_mut::<MarketStore>();
        assert!(markets.consign_owned_at(cell, owner, 2, Some(basis), Some(source_currency)));
        assert!(markets.pledge(cell, owner, 1, 1));
        assert!(!can_transfer_company_title(ctx, company));
        assert!(closing_transfer_values(ctx, row, company, currency).is_none());
        ctx.world.get_mut::<MarketStore>().release_pledge(1);

        let holder = merchant_holder(row);
        ctx.world.get_mut::<CargoTable>().add_titled_lot(
            holder,
            good,
            owner,
            None,
            CargoLot::in_currency(3, Some(basis), None),
        );
        ctx.world.get_mut::<AgentTable>().destination[row as usize] = home;
        assert!(!can_transfer_company_title(ctx, company));
        ctx.world.get_mut::<AgentTable>().destination[row as usize] = -1;
    }

    fn check_last_row_takes_company_stock(mode: i32) {
        let (mut sim, estate) = estate_stock(mode);
        let EstateStock {
            company,
            row,
            home,
            currency,
            source_currency,
            good,
            ..
        } = estate;
        let ctx = sim.context_mut();
        let owner = Account::Group(company);
        stage_company_lots(ctx, &estate);
        let holder = merchant_holder(row);
        let contract = add_client_agency(ctx, home, good);
        let terms = ctx.world.get::<ContractTable>().intermediation.agencies[&contract].clone();
        let nodes = ctx.services.get::<NodeTable>();
        assert_eq!(
            take_exit_inventory_in(&mut ctx.world, nodes, company, None),
            vec![(source_currency, TaxAmount::from_coins(28))]
        );
        let base = row_transfer_values(ctx, row, company, currency).unwrap();
        let closing = closing_transfer_values(ctx, row, company, currency).unwrap();
        assert_eq!(closing.market - base.market, 100);
        assert_eq!(closing.book, base.book);
        assert_eq!(
            company_stock_transfer_value(ctx, company, home, currency),
            Some(100)
        );

        let stock: Vec<_> = ctx
            .world
            .get::<MarketStore>()
            .titled_lots()
            .filter(|(_, lot)| lot.owner == owner || lot.agency.is_some())
            .collect();
        transfer_company_title(ctx, company, row);
        let loaded = Simulation::load(
            (*sim.context().services.database).clone(),
            (*sim.context().services.map).clone(),
            &sim.save(),
        )
        .unwrap();
        let world = loaded.world();
        let markets = world.get::<MarketStore>();
        assert!(!markets.has_title(owner));
        let retitled: Vec<_> = markets
            .titled_lots()
            .filter(|(_, lot)| stock.iter().any(|(_, old)| old.sequence == lot.sequence))
            .collect();
        let expected: Vec<_> = stock
            .into_iter()
            .map(|(cell, mut lot)| {
                if lot.owner == owner {
                    lot.owner = Account::Merchant(row);
                }
                (cell, lot)
            })
            .collect();
        assert_eq!(retitled, expected);
        let cargo = world.get::<CargoTable>();
        let owned = cargo
            .available_title_lots(holder, good, Account::Merchant(row))
            .next()
            .unwrap();
        assert_eq!(
            (owned.units, owned.basis_currency),
            (3, Some(source_currency))
        );
        assert_eq!(owned.basis.and_then(InventoryBasis::book_cost), Some(14));
        assert_eq!(
            world.get::<ContractTable>().intermediation.agencies[&contract],
            terms
        );
    }

    struct EstateStock {
        company: i32,
        row: i32,
        home: i32,
        currency: i32,
        source_currency: i32,
        cell: usize,
        good: i32,
    }

    fn estate_stock(mode: i32) -> (Simulation, EstateStock) {
        let source = FileDataSource::new(free_data_dir());
        let mut database = GameDatabase::load(&source).unwrap();
        database.config.world_prehistory_weeks = 0;
        database.config.lod_mode = mode;
        let mut sim = SimulationBuilder::new(database, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 26;
        let cell = 0;
        let markets = ctx.world.get_mut::<MarketStore>();
        let home = markets.market_for_cell(cell);
        let good = markets.cell_good[cell];
        markets.price[cell] = 20;
        let nodes = ctx.services.get::<NodeTable>();
        let currency = node_currency(nodes, home);
        let company_home = (0..nodes.count() as i32)
            .find(|&other| node_currency(nodes, other) != currency)
            .unwrap();
        let source_currency = node_currency(nodes, company_home);
        let company =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_TRADING_COMPANY, company_home, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = company;
        (
            sim,
            EstateStock {
                company,
                row: row as i32,
                home,
                currency,
                source_currency,
                cell,
                good,
            },
        )
    }

    fn add_client_agency(ctx: &mut SimContext, home: i32, good: i32) -> i32 {
        let groups = ctx.world.get_mut::<GroupTable>();
        let consignor = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false));
        let agent = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let agent_row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[agent_row] = agent;
        let gain = forecast_profit(
            ProfitForecast {
                revenue: TaxAmount::from_coins(1),
                ..ProfitForecast::default()
            },
            0,
            ExpectedProfit::ZERO,
        );
        let id = sign(
            ctx,
            ShelfAgreement {
                consignor,
                custodian: Account::Group(agent),
                agent_row: agent_row as i32,
                destination: home,
                good,
                units: 5,
                eta: ctx.turn(),
                weeks: 12,
                unit_floor: 1,
                minimum_units: 0,
                minimum_revenue: 0,
                commission_permille: 0,
                penalty_permille: 0,
                waive_penalty: false,
            },
            gain,
            gain,
        )
        .unwrap();
        assert!(place_shelf(ctx, id, 5, None, None));
        id
    }
}
