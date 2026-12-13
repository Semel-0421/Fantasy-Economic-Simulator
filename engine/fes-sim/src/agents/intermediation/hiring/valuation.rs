//! D4 market consideration and V07 severance value at a quarter opening.
use crate::agents::balance_sheet::merchant_loan;
use crate::agents::cargo::{holder_owns, CargoTable};
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount};
use crate::agents::intermediation::tax_books::lot_basis;
use crate::agents::merchant_vehicles::vehicle_good;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{AgentTable, ContractTable};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeTable};
use crate::SimContext;
use fes_core::Fx;

const SCALE: i128 = Fx::ONE_RAW as i128;

#[derive(Clone, Copy, Debug)]
pub(in crate::agents::intermediation) struct RowTransferValues {
    /// Signed market NAV in consideration currency, rounded to a whole coin.
    pub market: i64,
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
    let home_price = |good, units| {
        find_nearest_market(nodes, markets, home, good).map_or(0, |(market, cell)| {
            let amount = i128::from(units) * i128::from(markets.price[cell]) * SCALE;
            to_market(amount, node_currency(nodes, market as i32))
        })
    };
    let cash = TaxAmount::from_coins(agents.cash[index]).raw();
    let mut market = to_market(cash, currency);
    let mut book = cash;
    let mut add_lot = |good, units, basis, basis_currency: Option<i32>| {
        market += home_price(good, units);
        book += to_book(
            lot_basis(basis, quarterly, payer_group),
            basis_currency.unwrap_or(currency),
        );
    };
    for (holder, good, lot) in world.get::<CargoTable>().basis_lots() {
        if lot.title.map_or_else(
            || holder_owns(holder, account),
            |(title, _)| title == account,
        ) {
            add_lot(good, lot.units, lot.basis, lot.basis_currency);
        }
    }
    for (cell, lot) in markets
        .titled_lots()
        .filter(|(_, lot)| lot.owner == account)
    {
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
    for (currency, amount) in row_debts(ctx, row) {
        let raw = TaxAmount::from_coins(amount).raw();
        market -= to_market(raw, currency);
        book -= to_book(raw, currency);
    }
    Some(RowTransferValues {
        market: i64::try_from(round_half_away(market, SCALE)).ok()?,
        book: TaxAmount::from_raw(book),
    })
}

fn row_debts(ctx: &SimContext, row: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
    let world = &ctx.world;
    let loan = merchant_loan(
        world,
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
        row,
    );
    let contracts = world.get::<ContractTable>();
    let tolls = contracts
        .carriage_progress
        .values()
        .flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
    let obligations = contracts
        .intermediation
        .debts
        .iter()
        .chain(tolls)
        .filter(move |debt| debt.debtor == Account::Merchant(row))
        .map(|debt| (debt.currency, debt.outstanding));
    loan.into_iter().chain(obligations)
}

fn revalue(rates: &CurrencyState, amount: i128, from: i32, to: i32) -> i128 {
    let rate = i128::from(rates.rate(from as usize, to as usize).raw());
    amount / SCALE * rate + amount % SCALE * rate / SCALE
}

fn round_half_away(value: i128, scale: i128) -> i128 {
    value / scale + (value % scale + value.signum() * (scale / 2)) / scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::bank_npc::merchant_borrower;
    use crate::agents::cargo::{merchant_holder, CargoLot};
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
    use crate::agents::intermediation::tax::TaxVehicleBook;
    use crate::agents::loans::NpcLoanTable;
    use crate::agents::merchant_vehicles::CART;
    use crate::agents::GroupTable;
    use crate::economy::markets::InventoryBasis;
    use crate::SimClock;

    #[test]
    fn valuations_follow_title_at_home_prices_and_carry_the_row_loan() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 13;
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let markets = ctx.world.get::<MarketStore>();
        let cart = vehicle_good(&ctx.services.database, CART).unwrap();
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
    fn foreign_values_keep_fractional_coins_until_the_quote_is_complete() {
        let mut rates = CurrencyState::new(2);
        rates.exchange_rate[0] = Fx::from_ratio(3, 2);
        assert_eq!(revalue(&rates, 3 * SCALE, 0, 1), 9 * SCALE / 2);
        assert_eq!(round_half_away(-9 * SCALE / 2, SCALE), -5);
    }
}
