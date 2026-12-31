//! What the owner of a private firm spends to be seen (splendour design SR4, SB1): once a quarter a
//! part of the coins beyond a year of the firm's costs.
use super::ladder::has_owner;
use super::{shows_are_sound, Host, Splendour, MOST};
use crate::agents::bank_npc::borrower_account;
use crate::agents::companies::keeps_out;
use crate::agents::intermediation::tax_books::account_currency;
use crate::agents::requests::{poster_for_request_id, Poster};
use crate::agents::{BondTable, GroupTable, NpcLoanTable};
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::context::SimContext;
use crate::economy::house_demand::{buy_for_table, Table};
use crate::economy::CurrencyState;
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};
use crate::stats::inventory::owner_group;
use crate::stats::{Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;
use fes_data::config::SplendourRules;

const QUARTERS: u8 = 4;

/// What a pace makes of the part an owner spends in a quarter, of `cash` beside a year's costs.
pub fn owner_budget(cash: i64, year: i64, pace: i32, rules: &SplendourRules) -> i64 {
    let keep = i128::from(year) * i128::from(rules.owner_keep_weeks) / i128::from(WEEKS_PER_YEAR);
    let spare = i128::from(cash) - keep;
    let part = spare * i128::from(rules.owner_permille) * i128::from(pace) / 1_000_000;
    part.min(spare).max(0) as i64
}

/// Whether the group has an owner who may buy today: a private firm that has seen a year and pays
/// its debts in time.
pub fn may_show(world: &WorldState, group: i32) -> bool {
    has_owner(world.get::<GroupTable>(), group)
        && !keeps_out(world, group)
        && world.get::<Splendour>().year_of(group).is_some()
        && !is_in_arrears(world, group)
}

/// A bond of a firm counts the weeks it is behind; only a state's keeps the sum.
fn is_in_arrears(world: &WorldState, group: i32) -> bool {
    let loans = world.get::<NpcLoanTable>();
    let mut loans = loans.borrower.iter().zip(&loans.overdue_weeks);
    let owes = |borrower| owner_group(world, borrower_account(borrower)) == Some(group);
    let bonds = world.get::<BondTable>();
    let mut bonds = bonds.issuer.iter().zip(&bonds.behind_weeks);
    loans.any(|(&borrower, &weeks)| weeks > 0 && owes(borrower))
        || bonds.any(|(&issuer, &weeks)| weeks > 0 && issuer == group)
}

impl Splendour {
    /// The costs of the last four quarters; `None` before there were so many.
    fn year_of(&self, group: i32) -> Option<i64> {
        let group = group as usize;
        let is_whole = self.closed.get(group) == Some(&QUARTERS);
        is_whole.then(|| self.costs[group][1..].iter().sum())
    }
}

/// `agents.splendour`: each owner in the week of the quarter that is his, on the market of his seat.
pub struct OwnerSystem;

impl System for OwnerSystem {
    fn id(&self) -> &'static str {
        "agents.splendour"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    /// With the houses, and by its name after them.
    fn order(&self) -> i32 {
        crate::agents::nobles::ORDER
    }

    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let is_sound = shows_are_sound(&ctx.world, &ctx.services);
        is_sound
            .then_some(())
            .ok_or_else(|| SimError::Invalid("invalid saved goods on show".into()))
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let groups = ctx.world.get::<GroupTable>().count();
        let first = (ctx.turn() % WEEKS_PER_QUARTER) as usize;
        for group in (first..groups).step_by(WEEKS_PER_QUARTER as usize) {
            show_off(ctx, group as i32);
        }
        Ok(())
    }
}

fn show_off(ctx: &mut SimContext, group: i32) {
    let world = &ctx.world;
    if !may_show(world, group) {
        return;
    }
    let (books, groups) = (world.get::<Splendour>(), world.get::<GroupTable>());
    let year = books.year_of(group).unwrap_or(0);
    let pace = books.row(Host::Owner(group)).pace;
    let seat = groups.node[group as usize] as usize;
    let table = Table {
        payer: Account::Group(group),
        kind: TransferKind::OwnerConsumption,
        host: Host::Owner(group),
        market: ctx.services.get::<NodeTable>().core[seat] as usize,
        budget: owner_budget(
            groups.cash[group as usize],
            year,
            pace,
            &ctx.services.database.config.splendour,
        ),
        fine_only: true,
    };
    buy_for_table(&mut ctx.world, &ctx.services, &table);
}

/// Adds the week's costs of every group and, in the last week of a quarter, closes it.
pub(super) fn close_week(ctx: &mut SimContext) {
    let costs = week_costs(&ctx.world, ctx.services.get::<NodeTable>());
    let is_quarter_end = ctx.clock().is_quarter_end();
    let books = ctx.world.get_mut::<Splendour>();
    for (row, cost) in books.costs.iter_mut().zip(costs) {
        row[0] = row[0].saturating_add(cost).min(MOST);
        if is_quarter_end {
            row.rotate_right(1);
            row[0] = 0;
        }
    }
    if is_quarter_end {
        for closed in &mut books.closed {
            *closed = (*closed + 1).min(QUARTERS);
        }
    }
}

/// By group: what it, its facilities and its merchants paid to others this week for their business
/// (S-k), in the coins of its seat.
fn week_costs(world: &WorldState, nodes: &NodeTable) -> Vec<i64> {
    let turn = world.get::<crate::SimClock>().turn;
    let rates = world.get::<CurrencyState>();
    let across = world.journal.week_across(turn);
    let mut costs = vec![0i64; world.get::<GroupTable>().count()];
    let week = world.journal.week_records(turn).iter().enumerate();
    for (at, paid) in week.filter(|(_, paid)| is_running_cost(paid.kind)) {
        let payer = behind(world, paid.payer);
        let Some(firm) = owner_group(world, payer) else {
            continue;
        };
        let payee = across.get(&at).copied().unwrap_or(paid.payee);
        if owner_group(world, behind(world, payee)) == Some(firm) {
            continue;
        }
        let currency = |account| account_currency(world, nodes, account);
        let coins = match currency(payer).zip(currency(Account::Group(firm))) {
            Some((from, to)) => rates.convert(paid.amount, from as usize, to as usize),
            None => paid.amount,
        };
        costs[firm as usize] += coins;
    }
    costs
}

/// The seat of the group has moved to where other coins are used.
pub(crate) fn convert_costs(world: &mut WorldState, group: i32, rate: Fx) {
    let books = world.try_get_mut::<Splendour>();
    let costs = books.and_then(|books| books.costs.get_mut(group as usize));
    for coins in costs.into_iter().flatten() {
        *coins = rate.mul_int(*coins).clamp(0, MOST);
    }
}

/// Whose coins these are: those in an order of a facility are the facility's.
fn behind(world: &WorldState, account: Account) -> Account {
    let account = account.principal(world);
    let Account::RequestEscrow(id @ 0..) = account else {
        return account;
    };
    match poster_for_request_id(id) {
        Poster::Facility(facility) => Account::Facility(facility),
        Poster::Town(_) | Poster::Site(_) => account,
    }
}

/// What a firm pays to go on as it is: no profit handed out, nothing placed or built, no show.
fn is_running_cost(kind: TransferKind) -> bool {
    use TransferKind::*;
    matches!(
        kind,
        Purchase
            | Wage
            | WeeklyWage
            | SurplusLevy
            | Rent
            | Tax
            | CompanyTax
            | ShipperToll
            | RoadToll
            | Fee
            | LobbyFee
            | MiningRight
            | RouteFee
            | EscortFee
            | StorageFee
            | StorageReimbursement
            | MarketCommission
            | AgencyCommission
            | FxFee
            | MakersPart
            | Royalty
            | CarriageFreight
            | Upkeep
            | Interest
            | Premium
            | CarriageDamages
            | DelayPenalty
            | AgencyPenalty
            | Repay
    )
}

/// Whether loaded columns can be those of so many owners.
pub(super) fn are_sound(costs: &[[i64; 5]], closed: &[u8], owners: usize) -> bool {
    let mut coins = costs.iter().flatten();
    [costs.len(), closed.len()] == [owners; 2]
        && coins.all(|coins| (0..=MOST).contains(coins))
        && closed.iter().all(|&quarters| quarters <= QUARTERS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::requests::request_id;
    use crate::agents::{AgentTable, FacilityTable};
    use crate::stats::{transfer_kinds, Record};
    use crate::Simulation;

    const SHOP: Account = Account::Facility(0);
    const MERCHANT: Account = Account::Merchant(0);
    const HOMES: Account = Account::Households(0);

    /// A company with a workshop and a merchant, and coins for each of them.
    fn firm() -> (Simulation, Account) {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        world.journal.clear();
        let firm = Account::Group(0);
        world.get_mut::<FacilityTable>().group[0] = 0;
        world.get_mut::<AgentTable>().group[0] = 0;
        (sim, firm)
    }

    /// Books a payment between any two, whatever they hold.
    fn pay(world: &mut WorldState, payer: Account, payee: Account, kind: TransferKind) {
        let entry = Record {
            payer,
            payee,
            amount: 60,
            kind,
            turn: world.get::<crate::SimClock>().turn,
        };
        world.journal.transfer_buffered(entry, &mut 60, &mut 0);
    }

    fn cost(sim: &Simulation) -> i64 {
        let ctx = sim.context();
        week_costs(&ctx.world, ctx.services.get::<NodeTable>())[0]
    }

    #[test]
    fn an_order_costs_when_the_goods_come() {
        let (mut sim, _) = firm();
        let order = Account::RequestEscrow(request_id(Poster::Facility(0), 0));
        for (payer, payee, kind, want) in [
            (SHOP, order, TransferKind::Deposit, 0),
            (order, HOMES, TransferKind::Purchase, 60),
            (order, MERCHANT, TransferKind::Purchase, 60),
            (order, SHOP, TransferKind::Withdraw, 60),
        ] {
            pay(&mut sim.context_mut().world, payer, payee, kind);
            assert_eq!(cost(&sim), want);
        }
    }

    /// A payment across a border goes by way of the reserves of both coins.
    #[test]
    fn a_payment_inside_the_firm_is_no_cost_across_a_border_either() {
        for (seller, want) in [(SHOP, 0), (HOMES, 60)] {
            let (mut sim, firm) = firm();
            let world = &mut sim.context_mut().world;
            // A week before it has flows of its own.
            for start in 0..2 {
                let first = world.journal.records().len();
                pay(
                    world,
                    firm,
                    Account::InternationalReserve(0),
                    TransferKind::Purchase,
                );
                pay(
                    world,
                    Account::InternationalReserve(1),
                    seller,
                    TransferKind::Purchase,
                );
                world.journal.link_foreign(0, 1, first);
                world.get_mut::<crate::SimClock>().turn += 1 - start;
            }
            assert_eq!(cost(&sim), want);
        }
    }

    #[test]
    fn a_branch_abroad_costs_in_the_coins_of_the_seat() {
        let (mut sim, _) = firm();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let land = |node: i32| nodes.continent[node as usize];
        let world = &mut ctx.world;
        let home = land(world.get::<GroupTable>().node[0]);
        let facilities = world.get_mut::<FacilityTable>();
        let branch = facilities.node.iter().position(|&node| land(node) != home);
        let branch = branch.expect("a workshop abroad");
        facilities.group[branch] = 0;
        let abroad = land(facilities.node[branch]) as usize;
        world.get_mut::<CurrencyState>().exchange_rate[abroad] = Fx::from_int(2);
        let branch = Account::Facility(branch as i32);
        pay(world, branch, HOMES, TransferKind::Wage);
        assert_eq!(cost(&sim), 120);
    }

    #[test]
    fn the_plan_names_what_costs() {
        use TransferKind::*;
        let costs = transfer_kinds().into_iter().filter(|&kind| {
            let (mut sim, firm) = firm();
            pay(&mut sim.context_mut().world, firm, HOMES, kind);
            cost(&sim) > 0
        });
        let rest: Vec<_> = transfer_kinds();
        let costs: Vec<_> = costs.collect();
        let rest: Vec<_> = rest.into_iter().filter(|k| !costs.contains(k)).collect();
        assert_eq!(
            rest,
            [
                Subsidy,
                Dividend,
                ShareIssue,
                BondIssue,
                BondRedeem,
                Loan,
                Deposit,
                Withdraw,
                Claim,
                Seizure,
                Transfer,
                Seeding,
                Mint,
                WriteOff,
                Construction,
                StolenCash,
                CollateralSeizure,
                InternalFunding,
                CompanyTaxRefund,
                CompanyTaxDistribution,
                MetalPurchase,
                CrownGrant,
                ProfitShare,
                PartnerDistribution,
                EstateRecovery,
                BondSale,
                CrownLoan,
                TollPart,
                SiteGoods,
                OwnerConsumption,
            ]
        );
    }
}
