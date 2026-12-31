//! The end of a company: a successor for its last partner, the wait of a retained company, and what
//! passes to the last member when it closes (design 5.8 and section 16).
use super::assets::{company_figures, row_assets, AssetReader};
use super::leaving::{convert, detach_ranked, Reach};
use super::split::split;
use super::{CapitalDebt, Liability, PartnershipBook, Stake};
use crate::agents::bank_seizure::dealer_bid;
use crate::agents::intermediation::arrears::attach_debts;
use crate::agents::intermediation::custody::settle_memberless_estate;
use crate::agents::intermediation::hiring::lifecycle::write_off;
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::merchant_vehicles::vehicle_good;
use crate::agents::merchants::exits::dealer_sale::DealerSale;
use crate::agents::merchants::exits::estate::{self, EstateClaim};
use crate::agents::merchants::exits::own_debts::{capital_payment, pay_capital_debts};
use crate::agents::merchants::exits::{rank_of, PayRank};
use crate::agents::{AgentTable, ContractTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use crate::SimContext;

/// Who takes over what a closing company leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heir {
    Row(i32),
    /// The estate of a row that went bankrupt since it left.
    Estate(i32),
}

impl Heir {
    /// The last member of a retained company, or its estate.
    pub(crate) fn of_retained(world: &WorldState, company: i32, row: i32) -> Self {
        let table = world.get::<ContractTable>();
        let changes = table.intermediation.membership.get(&row);
        let left = changes.and_then(|changes| {
            let mut changes = changes.iter().rev();
            changes.find(|change| change.previous_group == company)
        });
        let record = table.exits.rows.get(&row);
        let fell = record.and_then(|record| record.bankrupt_week);
        // It left at an opening, so a bankruptcy of the same week came later.
        match (left, fell) {
            (Some(left), Some(week)) if week >= left.turn => Self::Estate(row),
            _ => Self::Row(row),
        }
    }

    fn row(self) -> i32 {
        match self {
            Self::Row(row) | Self::Estate(row) => row,
        }
    }

    /// The account that receives; an estate opens a batch for it.
    pub(crate) fn open(self, ctx: &mut SimContext) -> Account {
        match self {
            Self::Row(row) => Account::Merchant(row),
            Self::Estate(row) => Account::Group(estate::open_batch(ctx, row)),
        }
    }
}

fn book_mut(world: &mut WorldState) -> &mut PartnershipBook {
    &mut world.get_mut::<ContractTable>().partnership
}

/// The member with the longest service becomes the partner of a company that has none. It answers
/// for no capital debt that exists by then.
pub(crate) fn name_successor(ctx: &mut SimContext, company: i32) {
    let currency = AssetReader::without_goods(&ctx.world, ctx.services.get::<NodeTable>())
        .company_currency(company);
    let book = book_mut(&mut ctx.world);
    if !book.partners(company).is_empty() {
        return;
    }
    let members = book.members(company).into_iter();
    let Some(heir) = members.min_by_key(|row| (book.accounts[row].since, *row)) else {
        return;
    };
    let stake = Stake {
        company,
        stake: 0,
        base: 0,
        owed: 0,
        currency,
        liability: Liability::Unlimited,
    };
    book.stakes.insert(heir, stake);
    let debtor = Account::Group(company);
    for debt in &mut book.capital_debts {
        debt.before_successor |= debt.debtor == debtor;
    }
}

/// Capital debts older than the successor, in the company's currency.
fn older_debts(world: &WorldState, company: i32, currency: i32) -> i64 {
    let debts = &world.get::<ContractTable>().partnership.capital_debts;
    let debts = debts.iter().filter(|debt| debt.older_than_partner(company));
    debts
        .map(|debt| convert(world, debt.outstanding, debt.currency, currency))
        .sum()
}

/// What the company's property brings above its other debts, vehicles at the dealer's bid: as much
/// of the capital debts older than its successor is paid.
pub(crate) fn property_above_debts(ctx: &SimContext, company: i32) -> i64 {
    let (world, nodes) = (&ctx.world, ctx.services.get::<NodeTable>());
    let currency = AssetReader::without_goods(world, nodes).company_currency(company);
    let equity = company_figures(world, nodes, &[], company).equity();
    let members = world.get::<ContractTable>().partnership.members(company);
    let vehicles: i64 = members
        .into_iter()
        .map(|row| {
            let sale = DealerSale::of(world, &ctx.services, row);
            let book = row_assets(world, nodes, &[], row).vehicle;
            convert(world, vehicle_bid(ctx, row, &sale), sale.here, currency)
                - convert(world, book, sale.currency, currency)
        })
        .sum();
    (equity + older_debts(world, company, currency) + vehicles).max(0)
}

/// The part of the older capital debts that no property covers. It is no burden of the successor.
pub(crate) fn uncovered(ctx: &SimContext, company: i32) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let currency = AssetReader::without_goods(&ctx.world, nodes).company_currency(company);
    match older_debts(&ctx.world, company, currency) {
        0 => 0,
        older => (older - property_above_debts(ctx, company)).max(0),
    }
}

/// The dealer's price for the row's vehicle where it stands, in the currency there.
fn vehicle_bid(ctx: &SimContext, row: i32, sale: &DealerSale) -> i64 {
    let (world, services) = (&ctx.world, &ctx.services);
    let vehicle = world.get::<AgentTable>().vehicle[row as usize];
    vehicle_good(&services.database, vehicle)
        .and_then(|good| sale.cell(world, services, good))
        .and_then(|cell| dealer_bid(world, services, &ctx.schedule, sale.node, cell, 1))
        .map_or(0, |bid| bid.price)
}

/// The retained company whose goods and debts may still pass to the row.
pub(crate) fn retained_company_of(world: &WorldState, row: i32) -> Option<i32> {
    let table = world.try_get::<ContractTable>()?;
    let mut estates = table.intermediation.company_estates.iter();
    let found = estates.find(|(_, estate)| estate.row == row);
    found.map(|(&company, _)| company)
}

/// The week of the retained companies: each pays its debts by rank from what it has received.
pub(crate) fn pay_retained(ctx: &mut SimContext) {
    let Some(table) = ctx.world.try_get::<ContractTable>() else {
        return;
    };
    let retained: Vec<i32> = table
        .intermediation
        .company_estates
        .keys()
        .copied()
        .collect();
    for company in retained {
        settle_memberless_estate(ctx, company);
    }
}

/// The debts of the closing company and its claims on former partners pass to the heir. Its coins
/// have gone to `holder`, its goods follow. `limit` is what older capital debts can count on.
pub(crate) fn pass_company(
    ctx: &mut SimContext,
    company: i32,
    (heir, holder): (Heir, Account),
    limit: i64,
) {
    pass_claims(ctx, company, (heir, holder));
    let parties = [holder, Account::Merchant(heir.row())];
    let capital = detach_capital(ctx, company, parties, limit);
    let ranked = detach_ranked(&mut ctx.world, company, &mut Reach::all());
    match heir {
        Heir::Row(row) => {
            attach_debts(ctx.world.get_mut(), ranked, holder);
            take_capital(ctx, row, capital);
        }
        Heir::Estate(row) => {
            let mut claims = vec![];
            for (debt, _) in ranked {
                claims.push(EstateClaim::of(rank_of(debt.kind), &debt));
                write_off(ctx, debt);
            }
            for owed in capital {
                let (debt, _) = capital_payment(&ctx.world, &owed);
                claims.push(EstateClaim::of(PayRank::Capital, &debt));
                write_off(ctx, debt);
            }
            estate::inherit_claims(&mut ctx.world, row, claims);
        }
    }
}

/// What former partners owe the company, and what estates may still pay or return to it. A debt of
/// the heir itself ends.
fn pass_claims(ctx: &mut SimContext, company: i32, (heir, holder): (Heir, Account)) {
    let creditor = Account::Group(company);
    let debtor = Account::Merchant(heir.row());
    let debts = &mut book_mut(&mut ctx.world).capital_debts;
    debts.retain(|debt| (debt.debtor, debt.creditor) != (debtor, creditor));
    for debt in debts.iter_mut().filter(|debt| debt.creditor == creditor) {
        debt.creditor = holder;
    }
    if let Heir::Estate(row) = heir {
        estate::inherit_client_goods(ctx, company, row);
    }
    estate::end_debts_to(&mut ctx.world, heir.row(), creditor);
    estate::pass_estate_rights(&mut ctx.world, creditor, holder);
}

/// Takes the capital debts off the company. Of those older than its successor only `limit` is kept,
/// by what is owed; the rest is the former partner's loss. What it owes the heir ends.
fn detach_capital(
    ctx: &mut SimContext,
    company: i32,
    heir: [Account; 2],
    limit: i64,
) -> Vec<CapitalDebt> {
    let currency = AssetReader::without_goods(&ctx.world, ctx.services.get::<NodeTable>())
        .company_currency(company);
    let debts = std::mem::take(&mut book_mut(&mut ctx.world).capital_debts);
    let (mut own, others): (Vec<_>, Vec<_>) = debts
        .into_iter()
        .partition(|debt| debt.debtor == Account::Group(company));
    own.retain(|debt| !heir.contains(&debt.creditor));
    book_mut(&mut ctx.world).capital_debts = others;
    let worth = |debt: &CapitalDebt| match debt.before_successor {
        true => convert(&ctx.world, debt.outstanding, debt.currency, currency),
        false => 0,
    };
    let older: Vec<i64> = own.iter().map(worth).collect();
    let shares = split(limit.min(older.iter().sum()), &older);
    let mut passed = vec![];
    for (mut debt, (older, share)) in own.into_iter().zip(older.into_iter().zip(shares)) {
        if share < older {
            let kept = convert(&ctx.world, share, currency, debt.currency);
            let lost = CapitalDebt {
                outstanding: debt.outstanding - kept.min(debt.outstanding),
                ..debt.clone()
            };
            debt.outstanding -= lost.outstanding;
            if lost.outstanding > 0 {
                write_off(ctx, capital_payment(&ctx.world, &lost).0);
            }
        }
        if debt.outstanding > 0 {
            passed.push(debt);
        }
    }
    passed
}

/// The row pays the capital debts it takes over as far as its coins go.
fn take_capital(ctx: &mut SimContext, row: i32, debts: Vec<CapitalDebt>) {
    if debts.is_empty() {
        return;
    }
    let turn = ctx.turn();
    let debtor = Account::Merchant(row);
    let debts = debts.into_iter().map(|debt| CapitalDebt {
        debtor,
        taken_over: Some(turn),
        before_successor: false,
        ..debt
    });
    book_mut(&mut ctx.world).capital_debts.extend(debts);
    let fee_rate = ctx.services.database.config.exchange_fee;
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let conversion = &mut Conversion {
        budget: &mut budget,
        fee_rate,
    };
    let nodes = ctx.services.get::<NodeTable>();
    let passed = |debt: &CapitalDebt| debt.taken_over == Some(turn);
    pay_capital_debts(&mut ctx.world, nodes, conversion, (debtor, passed));
    budget.put_back(&mut ctx.world);
}

#[cfg(test)]
#[path = "closing_tests.rs"]
pub(crate) mod tests;
