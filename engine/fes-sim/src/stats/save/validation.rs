use super::*;
use crate::agents::buildings::BuildingState;
use crate::agents::requests::{poster_for_request_id, request_id, Poster};
use crate::agents::{AgentTable, BankState, ContractTable, PrivateBanks, PurseState, VentureTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::economy::fiscal::Fiscal;
use crate::economy::HouseholdCash;
use fes_core::QualityGrade;

pub(super) fn in_range(id: i32, count: usize) -> bool {
    usize::try_from(id).is_ok_and(|index| index < count)
}

pub(super) fn validate(
    world: &WorldState,
    history: &StatsHistory,
    journal: &Journal,
) -> Result<(), SimError> {
    let nodes = world
        .try_get::<HouseholdCash>()
        .map_or(0, |state| state.cash.len());
    let currencies = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let markets = world.try_get::<MarketStore>();
    let goods = markets.map_or(0, |state| state.good_category.len());
    let merchants = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
    let facilities = world
        .try_get::<FacilityTable>()
        .map_or(0, FacilityTable::count);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let ventures = world
        .try_get::<VentureTable>()
        .map_or(0, VentureTable::count);
    let purses = world.try_get::<PurseState>().map_or(0, PurseState::count);
    let banks = world
        .try_get::<BankState>()
        .map_or(0, |state| state.reserve.len());
    let valid_account = |account| match account {
        Account::Households(id) | Account::Noble(id) => in_range(id, nodes),
        Account::Merchant(id) => in_range(id, merchants),
        Account::Facility(id) => in_range(id, facilities),
        Account::Group(id) => in_range(id, groups),
        Account::Venture(id) => in_range(id, ventures),
        Account::Player(id) | Account::InternationalReserve(id) => in_range(id, currencies),
        Account::Float(id) => in_range(id, purses),
        Account::BankReserve(id) | Account::NationalCustody(id) => in_range(id, banks),
        Account::DebtFund(id) | Account::CrownPurse(id) => world
            .try_get::<Fiscal>()
            .is_some_and(|fiscal| in_range(id, fiscal.nation_count())),
        Account::BankVault(id) | Account::BankTerm(id) | Account::BankFund(id) => world
            .try_get::<PrivateBanks>()
            .is_some_and(|banks| banks.nation_of(id) >= 0),
        Account::BankGuarantee(_)
        | Account::PostalTransit(_)
        | Account::HouseholdHoard(_)
        | Account::PlayerHoard(_)
        | Account::PoorChest(_) => account.spendable(world).is_some(),
        Account::CompanyTaxHold(_) => account
            .company_tax_hold_owner(world)
            .is_some_and(|(_, nation)| in_range(nation, banks)),
        Account::RequestEscrow(id) if id < 0 => in_range(!id, nodes),
        Account::RequestEscrow(id) => {
            let poster = poster_for_request_id(id);
            let valid_poster = match poster {
                Poster::Town(node) => in_range(node, nodes),
                Poster::Facility(facility) => in_range(facility, facilities),
                Poster::Site(site) => world
                    .try_get::<BuildingState>()
                    .is_some_and(|state| state.orderer(site).is_some()),
            };
            valid_poster && in_range(id - request_id(poster, 0), goods)
        }
        Account::ContractEscrow(id) => world
            .try_get::<ContractTable>()
            .is_some_and(|contracts| contracts.intermediation.escrows.contains_key(&id)),
        Account::RelocationCash(_) => journal.relocation_cash_posted,
        Account::Genesis => true,
    };
    let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
    validate_records(journal, goods, turn, valid_account)?;
    validate_metadata(journal, currencies, facilities, groups)?;
    validate_relocation_locations(journal, nodes, groups, merchants)?;
    validate_relocation_accounts(world, journal, nodes, groups)?;
    validate_merchant_ownership(
        journal,
        world
            .try_get::<AgentTable>()
            .map_or(&[], |table| table.group.as_slice()),
        groups,
        turn,
    )?;
    validate_player_sale_costs(journal, currencies)?;
    validate_history(history, nodes, currencies, groups, goods)
}

fn validate_records(
    journal: &Journal,
    goods: usize,
    turn: i32,
    valid_account: impl Fn(Account) -> bool,
) -> Result<(), SimError> {
    for record in &journal.records {
        if !valid_account(record.payer) || !valid_account(record.payee) || record.amount <= 0 {
            return Err(invalid("invalid cash record"));
        }
    }
    for record in &journal.goods {
        if !valid_account(record.seller)
            || !valid_account(record.buyer)
            || record.seller.is_relocation_cash()
            || record.buyer.is_relocation_cash()
            || !in_range(record.good, goods)
            || record.qty <= 0
        {
            return Err(invalid("invalid goods record"));
        }
    }
    for record in &journal.accruals {
        if !valid_account(record.payer)
            || !valid_account(record.payee)
            || record.payer.is_relocation_cash()
            || record.payee.is_relocation_cash()
            || record.amount <= 0
        {
            return Err(invalid("invalid accrual record"));
        }
    }
    let weeks = || journal.accruals.iter().map(|record| record.week);
    if !weeks().is_sorted()
        || weeks().next().is_some_and(|week| week < 0)
        || weeks().next_back().is_some_and(|week| week > turn)
    {
        return Err(invalid("invalid accrual week"));
    }

    Ok(())
}

pub(in crate::stats) fn validate_merchant_ownership(
    journal: &Journal,
    closing_groups: &[i32],
    groups: usize,
    last_turn: i32,
) -> Result<(), SimError> {
    let mut receiving = BTreeMap::new();
    let (mut turn, mut cash, mut accrued, mut goods) = (0, 0, 0, 0);
    for change in &journal.merchant_ownership {
        if !in_range(change.merchant, closing_groups.len())
            || !(turn..=last_turn).contains(&change.turn)
            || change.turn % WEEKS_PER_QUARTER != 0
            || (change.previous != -1 && !in_range(change.previous, groups))
            || !in_range(change.receiving, groups)
            || change.receiving == change.previous
            || !(cash..=journal.records.len()).contains(&change.cash)
            || !(accrued..=journal.accruals.len()).contains(&change.accruals)
            || !(goods..=journal.goods.len()).contains(&change.goods)
            || receiving
                .insert(change.merchant, change.receiving)
                .is_some_and(|group| group != change.previous)
        {
            return Err(invalid("invalid merchant ownership change"));
        }
        (turn, cash, accrued, goods) = (change.turn, change.cash, change.accruals, change.goods);
    }
    if receiving
        .into_iter()
        .any(|(merchant, group)| closing_groups[merchant as usize] != group)
    {
        return Err(invalid("invalid closing merchant owner"));
    }
    Ok(())
}

pub(in crate::stats) fn validate_metadata(
    journal: &Journal,
    currencies: usize,
    facilities: usize,
    groups: usize,
) -> Result<(), SimError> {
    validate_foreign_rates(journal, currencies)?;
    super::intermediation::validate_foreign_household_sales(journal)?;
    let valid_currency = |id| in_range(id, currencies);
    let (mut cash, mut accrual, mut goods) = (0, 0, 0);
    for change in &journal.ownership {
        if !in_range(change.facility, facilities)
            || (change.previous != -1 && !in_range(change.previous, groups))
            || !(cash..=journal.records.len()).contains(&change.cash)
            || !(accrual..=journal.accruals.len()).contains(&change.accruals)
            || !(goods..=journal.goods.len()).contains(&change.goods)
        {
            return Err(invalid("invalid facility ownership change"));
        }
        (cash, accrual, goods) = (change.cash, change.accruals, change.goods);
    }
    if journal
        .goods_currencies
        .iter()
        .any(|(&index, &currency)| index >= journal.goods.len() || !valid_currency(currency))
    {
        return Err(invalid("invalid goods currency override"));
    }
    Ok(())
}

fn validate_foreign_rates(journal: &Journal, currencies: usize) -> Result<(), SimError> {
    let valid_currency = |id| in_range(id, currencies);
    for flow in &journal.foreign {
        let paid = Account::InternationalReserve(flow.origin);
        let received = Account::InternationalReserve(flow.destination);
        if !valid_currency(flow.origin)
            || !valid_currency(flow.destination)
            || flow.origin == flow.destination
            || (flow.paid.is_empty() && flow.received.is_empty())
            || !flow.paid.windows(2).all(|ids| ids[0] < ids[1])
            || !flow.received.windows(2).all(|ids| ids[0] < ids[1])
            || !flow.paid.iter().all(|&index| {
                journal
                    .records
                    .get(index)
                    .is_some_and(|record| record.payee == paid)
            })
            || !flow.received.iter().all(|&index| {
                journal
                    .records
                    .get(index)
                    .is_some_and(|record| record.payer == received)
            })
        {
            return Err(invalid("invalid foreign cash leg"));
        }
    }

    let (mut cash, mut good, mut accrual) = (0, 0, 0);
    for span in &journal.rate_spans {
        if !(cash..=journal.records.len()).contains(&span.cash)
            || !(good..=journal.goods.len()).contains(&span.goods)
            || !(accrual..=journal.accruals.len()).contains(&span.accruals)
            || (span.cash, span.goods, span.accruals) == (cash, good, accrual)
            || span.rates.len() != currencies
            || span.rates.iter().any(|rate| rate.raw() <= 0)
        {
            return Err(invalid("invalid exchange rate span"));
        }
        (cash, good, accrual) = (span.cash, span.goods, span.accruals);
    }
    Ok(())
}

/// A year's sums of the units and of the coins stay within `i64`.
const MOST_SOLD: i64 = i64::MAX / crate::clock::WEEKS_PER_YEAR as i64;

fn validate_history(
    history: &StatsHistory,
    nodes: usize,
    currencies: usize,
    groups: usize,
    goods: usize,
) -> Result<(), SimError> {
    for row in history.quarters.iter().chain(&history.yearly) {
        let valid_scope = |scope: Scope| scope.exists(nodes, currencies);
        if row.by_group.len() > groups || row.by_scope.keys().any(|&scope| !valid_scope(scope)) {
            return Err(invalid("invalid history scope or group"));
        }
        if row
            .seller_units
            .iter()
            .any(|(&(scope, good, group), sold)| {
                !valid_scope(scope)
                    || !in_range(good, goods.div_ceil(QualityGrade::COUNT))
                    || (group != -1 && !in_range(group, groups))
                    || !(1..=MOST_SOLD).contains(&sold.units)
                    || !(0..=MOST_SOLD).contains(&sold.value)
            })
        {
            return Err(invalid("invalid seller units"));
        }
        if row
            .by_group
            .iter()
            .any(|group| group.by_node.keys().any(|&node| !in_range(node, nodes)))
        {
            return Err(invalid("invalid history node"));
        }
    }
    Ok(())
}
