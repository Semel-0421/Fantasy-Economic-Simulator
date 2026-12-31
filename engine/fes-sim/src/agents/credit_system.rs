//! Services company bonds, sells state bonds and funds eligible facilities.
use super::asset_prices::{facility_upkeep, Refs};
use super::bond_desk::{allotment, offered, raise, state_buyers, CompanyRooms};
use super::companies::{is_bankrupt, is_founded, keeps_out, reserve_of};
use super::credit::{BillRoom, BondOffers, BondTable, CreditStats};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::finance::event_kind::CREDIT_CRUNCH;
use super::finance::{FinanceState, IncomeTaxState};
use super::groups::GroupTable;
use super::investing::holder_purse;
use super::money_ledger::{town_shortfall, transfer_to_nation_town_wages};
use super::production::lines::find_nearest_market;
use super::purses::PurseState;
use super::share_capital::Desk;
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::private_banks::fund::fund_bank;
use crate::context::SimContext;
use crate::economy::credibility::Credibility;
use crate::economy::credibility_math::{bond_spread, relieved_spread, weekly_spread};
use crate::economy::fiscal::Fiscal;
use crate::economy::fiscal_math::{largest_face, pledge_cap, service_year};
use crate::economy::{HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::events::EventBus;
use crate::parallel::ForkJoin;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::bond_evidence::{record, Change};
use crate::stats::macro_accounts::record::{PublicWageMarks, PublicWageSource};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::SimulationConfig;

/// C# `FinanceOrder.Credit`.
pub const ORDER: i32 = sim_order::LATE + 28;
const WEEKS_PER_YEAR: i64 = 52;

/// C# `BillHolders`.
pub const BILL_BANK: i32 = -1;
pub const BILL_HOUSEHOLDS: i32 = -2;
/// C# `BondTable.PlayerHolder`.
pub const BOND_PLAYER_HOLDER: i32 = i32::MIN;

/// A company too long behind on its bonds defaulted (C# `BondDefaulted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BondDefaulted {
    pub group: i32,
    pub turn: i32,
}

/// The face of a nation's outstanding state bonds.
pub fn state_debt(world: &WorldState, nation: i32) -> i64 {
    let state = !nation;
    let bonds = world.get::<BondTable>();
    (0..bonds.count())
        .filter(|&r| bonds.issuer[r] == state)
        .map(|r| bonds.face[r])
        .sum()
}

/// What a nation owes and has not paid: the unpaid interest and the overdue principal of its
/// state rows.
pub fn state_arrears(world: &WorldState, nation: i32) -> i64 {
    let state = !nation;
    let bonds = world.get::<BondTable>();
    (0..bonds.count())
        .filter(|&r| bonds.issuer[r] == state)
        .map(|r| bonds.interest[r] + bonds.overdue[r])
        .sum()
}

/// Whether state bonds are sold at all: `credit.state_debt_permille` is the switch, no limit
/// (package C1b, SC6).
pub fn state_bonds_on(config: &SimulationConfig) -> bool {
    config.state_debt_share.raw() > 0
}

/// A nation's state rows as the service schedule reads them: holder, the face that is
/// scheduled and its service of the coming 52 weeks.
struct StateSchedule<'a> {
    world: &'a WorldState,
    config: &'a SimulationConfig,
    issuer: i32,
    arrears: i64,
    rows: Vec<(i32, i64, i64)>,
    total: i64,
}

impl<'a> StateSchedule<'a> {
    fn new(world: &'a WorldState, config: &'a SimulationConfig, nation: i32) -> Self {
        let issuer = !nation;
        let mut schedule = Self {
            world,
            config,
            issuer,
            arrears: world
                .try_get::<Fiscal>()
                .and_then(|f| f.arrears.get(nation as usize).copied())
                .unwrap_or(0),
            rows: Vec::new(),
            total: 0,
        };
        let Some(bonds) = world.try_get::<BondTable>() else {
            return schedule;
        };
        for r in (0..bonds.count()).filter(|&r| bonds.issuer[r] == issuer) {
            // Overdue principal is in the arrears, not in the schedule as well.
            let face = bonds.face[r] - bonds.overdue[r];
            let service = schedule.year(face);
            schedule.rows.push((bonds.holder[r], face, service));
            schedule.total = schedule.total.saturating_add(service);
        }
        schedule
    }

    /// One row's service of the coming 52 weeks, as the engine charges it.
    fn year(&self, face: i64) -> i64 {
        let weeks = i64::from(self.config.state_bond_weeks);
        service_year(face, weeks, |f| {
            weekly_accrual(self.world, self.config, self.issuer, f)
        })
        .0
    }

    /// The service due with `extra` sold: onto each holder's last row, or as a new row, as the
    /// desk adds it. Only the rows the sale touches are scheduled again.
    fn with(&self, extra: &[(i32, i64)]) -> i64 {
        let mut touched: Vec<(Option<usize>, i32, i64)> = Vec::new();
        for &(holder, face) in extra.iter().filter(|e| e.1 > 0) {
            if let Some(t) = touched.iter_mut().find(|t| t.1 == holder) {
                t.2 = t.2.saturating_add(face);
            } else {
                let row = self.rows.iter().rposition(|r| r.0 == holder);
                touched.push((row, holder, face));
            }
        }
        let mut total = self.total;
        for (row, _, face) in touched {
            let (held, old) = row.map_or((0, 0), |r| (self.rows[r].1, self.rows[r].2));
            total = total.saturating_add(self.year(held.saturating_add(face)) - old);
        }
        total.saturating_add(self.arrears)
    }
}

/// A3: the nation's arrears plus, for each of its rows, the service of the coming 52 weeks as
/// the engine charges that row (rate and today's spread). `extra` is the face a sale would add,
/// by holder.
pub fn state_service_due(
    world: &WorldState,
    config: &SimulationConfig,
    nation: i32,
    extra: &[(i32, i64)],
) -> i64 {
    StateSchedule::new(world, config, nation).with(extra)
}

/// A3: the largest face whose service, split over its buyers by `split`, still fits the pledged
/// part of expected tax; 0 with state bonds off, while the nation has arrears and without the
/// fiscal state. No holder's part in `split(x)` may fall as `x` grows.
pub fn state_room(
    world: &WorldState,
    config: &SimulationConfig,
    nation: i32,
    split: impl Fn(i64) -> Vec<(i32, i64)>,
) -> i64 {
    let Some(fiscal) = world.try_get::<Fiscal>() else {
        return 0;
    };
    let n = nation as usize;
    if !state_bonds_on(config) || fiscal.arrears[n] > 0 {
        return 0;
    }
    let cap = pledge_cap(fiscal.expected[n], config.fiscal.pledge_permille);
    let schedule = StateSchedule::new(world, config, nation);
    let upper = cap.saturating_mul(i64::from(config.state_bond_weeks));
    largest_face(cap, upper, |x| schedule.with(&split(x)))
}

/// `state_room` for a sale through the desk, split over this week's buyers: no more than they
/// offer.
pub fn desk_room(
    world: &WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
) -> i64 {
    let most = offered(offers, world, config, turn, nation, !nation);
    let (issue, wallet) = ((!nation, nation), Account::BankReserve(nation));
    let room = state_room(world, config, nation, |x| {
        allotment(world, offers, config, issue, (wallet, x), false)
    });
    room.min(most)
}

/// Whether the state may sell bonds itself: not with state bonds off, in a credit crunch or while
/// the nation is behind (X4).
fn state_may_sell(world: &WorldState, config: &SimulationConfig, n: usize) -> bool {
    let cred = world.try_get::<Credibility>();
    let behind = cred.is_some_and(|c| c.behind_now[n] != 0);
    !behind && state_bonds_on(config) && world.get::<FinanceState>().event_of(n) != CREDIT_CRUNCH
}

/// A bond holder with no row yet.
const NEW_HOLDER: i32 = i32::MAX;

/// A sale the state makes itself: up to `asked` within its room, into its wallet. What it could
/// have sold and the buyers were short of counts for the year (D1), the largest of its sales: two
/// sales of a week see the same room. Returns the coins.
pub(crate) fn sell_for_state(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    (nation, asked): (i32, i64),
) -> i64 {
    if asked <= 0 || !state_may_sell(world, config, nation as usize) {
        return 0;
    }
    let room = desk_room(world, offers, config, turn, nation);
    let amount = asked.min(room);
    let sellable =
        if amount < asked && room == offered(offers, world, config, turn, nation, !nation) {
            // The offers end the sale: the pledge alone would let one buyer take this much.
            asked.min(state_room(world, config, nation, |x| vec![(NEW_HOLDER, x)]))
        } else {
            amount
        };
    let buyers = state_buyers(world, offers, nation);
    let raised = if amount > 0 {
        issue_state_bonds(world, offers, config, turn, (nation, amount))
    } else {
        0
    };
    // The desk rounds each buyer's share down, under `LEAST_BOND_GAP` a buyer: that is no lack of buyers.
    // Known limit: a lack from offers without coins, smaller than the number of buyers who can
    // pay, looks the same and is dropped.
    let gap = amount - raised;
    let lacking = if gap >= buyers.max(1) * fes_data::money::LEAST_BOND_GAP {
        gap
    } else {
        0
    };
    let unsold = sellable - amount + lacking;
    if let Some(cred) = world.try_get_mut::<Credibility>() {
        let year = &mut cred.unsold_bonds[nation as usize];
        *year = unsold.max(*year);
    }
    raised
}

/// Sells `amount` of the nation's bonds, within the room, into its wallet. Returns the coins.
pub(crate) fn issue_state_bonds(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    (nation, amount): (i32, i64),
) -> i64 {
    let payment = (Account::BankReserve(nation), amount);
    let raised = raise(world, offers, config, turn, !nation, nation, payment);
    debug_assert!(
        raised <= 0 || state_service_fits(world, config, nation),
        "a sale keeps the service inside the pledge (A3)"
    );
    raised
}

/// Whether the nation's service due fits the pledged part of its expected tax (A3): what holds
/// right after a sale.
pub fn state_service_fits(world: &WorldState, config: &SimulationConfig, nation: i32) -> bool {
    let expected = world.get::<Fiscal>().expected[nation as usize];
    state_service_due(world, config, nation, &[])
        <= pledge_cap(expected, config.fiscal.pledge_permille)
}

/// V5 with E7: the spread a nation's state bonds carry, permille of yearly rate; 0 without credibility.
pub fn state_spread(world: &WorldState, config: &SimulationConfig, nation: usize) -> i64 {
    let k = &config.credibility;
    world.try_get::<Credibility>().map_or(0, |cred| {
        let spread = bond_spread(cred.fiscal[nation], k.bond_spread_permille);
        // E7: national credibility relieves it; at 0 it is the spread of V5.
        relieved_spread(
            spread,
            cred.national[nation],
            k.custody_spread_relief_permille,
        )
    })
}

/// The yearly rate an issuer's bonds accrue at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BondRate {
    /// The config rate of the issuer's class.
    pub class: Fx,
    /// The spread of V5 over it; 0 for a company.
    pub spread_permille: i64,
}

impl BondRate {
    pub fn of(world: &WorldState, config: &fes_data::SimulationConfig, issuer: i32) -> Self {
        if issuer < 0 {
            Self {
                class: config.state_bond_interest,
                spread_permille: state_spread(world, config, !issuer as usize),
            }
        } else {
            Self::agreed(config.company_bond_interest)
        }
    }

    /// A yearly rate named in a contract, without a spread.
    pub fn agreed(yearly: Fx) -> Self {
        Self {
            class: yearly,
            spread_permille: 0,
        }
    }

    /// The interest of one week, each part rounded down once.
    pub fn weekly(self, face: i64) -> i64 {
        self.class.mul_int(face) / WEEKS_PER_YEAR + weekly_spread(face, self.spread_permille)
    }

    pub fn yearly(self) -> Fx {
        self.class + Fx::from_permille(self.spread_permille)
    }
}

/// A bond's interest of one week at its issuer's rate.
pub fn weekly_accrual(
    world: &WorldState,
    config: &SimulationConfig,
    issuer: i32,
    face: i64,
) -> i64 {
    BondRate::of(world, config, issuer).weekly(face)
}

/// What bond row `r` asks for this week: the new interest and the instalment.
fn weekly_dues(world: &WorldState, config: &SimulationConfig, r: usize) -> (i64, i64) {
    let bonds = world.get::<BondTable>();
    let face = bonds.face[r];
    // Unpaid interest bears interest, as with state bonds.
    let accrued = weekly_accrual(world, config, bonds.issuer[r], face + bonds.interest[r]);
    let principal = (face / i64::from(config.company_bond_weeks))
        .max(fes_data::money::LEAST_COMPANY_PRINCIPAL)
        .min(face.max(0));
    (accrued, principal)
}

/// What the bonds of company `group` need this week, with interest it has not paid yet.
pub(crate) fn due_this_week(world: &WorldState, config: &SimulationConfig, group: i32) -> i64 {
    let bonds = world.get::<BondTable>();
    let own = (0..bonds.count()).filter(|&r| bonds.issuer[r] == group);
    own.map(|r| {
        let (accrued, principal) = weekly_dues(world, config, r);
        bonds.interest[r] + accrued + principal
    })
    .sum()
}

/// `agents.credit`. The scratch fields are refreshed at the start of the step that uses them.
#[derive(Default)]
pub struct CreditSystem {
    rooms: CompanyRooms,
}

impl System for CreditSystem {
    fn id(&self) -> &'static str {
        "agents.credit"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let s = &ctx.services;
        refresh_room(
            &mut ctx.world,
            &s.database,
            s.get::<NodeTable>(),
            s.get::<NodeBanks>(),
        );
        Ok(())
    }

    /// The week's offers are kept by turn number, which a load can bring back.
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.services.get_mut::<BondOffers>().turn = -1;
        Ok(())
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.timed("credit/service_bills", super::credit::service_bills);
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let mut stats = std::mem::take(ctx.services.get_mut::<CreditStats>());
        let s = &ctx.services;
        let mut c = Credit {
            sys: self,
            world: &mut ctx.world,
            events: &mut ctx.events,
            offers: &mut offers,
            stats: &mut stats,
            db: &s.database,
            nodes: s.get::<NodeTable>(),
            banks: s.get::<NodeBanks>(),
            fork: s.fork_join,
            turn,
        };
        c.stage("credit/service_bonds", Credit::service_bonds);
        c.stage(
            "credit/keep_facilities_in_cash",
            Credit::keep_facilities_in_cash,
        );
        c.stage("credit/sell_state_bonds", Credit::sell_state_bonds);
        c.stage("credit/refresh_room", |c| {
            refresh_room(c.world, c.db, c.nodes, c.banks)
        });
        offers.turn = -1;
        *ctx.services.get_mut::<BondOffers>() = offers;
        *ctx.services.get_mut::<CreditStats>() = stats;
        ctx.timed(
            "credit/finance_consignments",
            super::credit::finance_consignments,
        );
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![LiveValue::new(
            "CreditSystem.rooms",
            Written::EveryTurn,
            self.rooms.live_rooms(),
        )]
    }
}

/// Pays the holder of a bond its interest and its principal from `payer`; what was paid of
/// each. The player is paid into the account his income in that nation belongs in.
pub(crate) fn pay_bond_holder(
    world: &mut WorldState,
    holder: i32,
    issuer: i32,
    payer: Account,
    (interest, face): (i64, i64),
) -> (i64, i64) {
    if holder == BOND_PLAYER_HOLDER {
        let nation = if issuer < 0 {
            !issuer
        } else {
            let node = world.get::<GroupTable>().node[issuer as usize];
            world.get::<PurseState>().node_float[node as usize]
        };
        return (
            pay_player(world, nation, payer, interest, TransferKind::Interest),
            pay_player(world, nation, payer, face, TransferKind::BondRedeem),
        );
    }
    let payee = if let Some(purse) = holder_purse(holder) {
        purse
    } else if let Some(bank) = fund_bank(holder) {
        Account::BankFund(bank)
    } else if holder < 0 {
        Account::Group(!holder)
    } else {
        Account::Households(holder)
    };
    let paid = if payer == payee {
        (interest, face)
    } else {
        (
            transfer(world, payer, payee, interest, TransferKind::Interest),
            transfer(world, payer, payee, face, TransferKind::BondRedeem),
        )
    };
    if holder >= 0 {
        world.get_mut::<HouseholdCash>().saved_year[holder as usize] -= paid.1;
    }
    paid
}

/// A weekly instalment or a final payment. Keep the row until the caller has finished its scan.
pub(super) fn pay_company_bond(world: &mut WorldState, row: usize, amount: i64) -> i64 {
    let bonds = world.get::<BondTable>();
    let (issuer, holder) = (bonds.issuer[row], bonds.holder[row]);
    let interest = amount.min(bonds.interest[row]);
    let wants = (interest, amount - interest);
    let (to_interest, to_face) =
        pay_bond_holder(world, holder, issuer, Account::Group(issuer), wants);
    let bonds = world.get_mut::<BondTable>();
    bonds.interest[row] -= to_interest;
    bonds.face[row] -= to_face;
    record(world, issuer, Change::Redemption, to_face);
    to_interest + to_face
}

/// Once per issuer with unpaid bonds. Only the remaining face is a loss of principal.
pub(super) fn default_company(
    world: &mut WorldState,
    events: &mut EventBus,
    stats: &mut CreditStats,
    turn: i32,
    group: i32,
) {
    let bonds = world.get_mut::<BondTable>();
    let count = bonds.count();
    let mut lost = 0;
    for row in (0..count).rev() {
        if bonds.issuer[row] == group {
            lost += bonds.face[row];
            bonds.remove_row_swap_back(row);
        }
    }
    if bonds.count() == count {
        return;
    }
    stats.bonds_lost += lost;
    record(world, group, Change::WriteOff, lost);
    crate::stats::statement_history::force_discovery(world, events, group);
    world.group_statements.record_default(group as usize);
    world.get_mut::<BillRoom>().note_default(group);
    stats.defaults += 1;
    events.publish(BondDefaulted { group, turn });
}

struct Credit<'a> {
    sys: &'a mut CreditSystem,
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    offers: &'a mut BondOffers,
    stats: &'a mut CreditStats,
    db: &'a GameDatabase,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    fork: ForkJoin,
    turn: i32,
}

impl Credit<'_> {
    fn stage(&mut self, label: &'static str, f: impl FnOnce(&mut Self)) {
        let mark = self.world.probe().timer();
        f(self);
        self.world.probe().stop(label, mark);
    }

    /// C# `ServiceBonds` for company rows: a default restarts the scan. State rows are served by
    /// `DebtServiceSystem` at the week's start, which also says who is behind. The bonds of a
    /// founded company stay: its own bankruptcy pays them.
    fn service_bonds(&mut self) {
        let mut r = self.world.get::<BondTable>().count();
        while r > 0 {
            r -= 1;
            let issuer = self.world.get::<BondTable>().issuer[r];
            if issuer >= 0 && !is_bankrupt(self.world, issuer) {
                self.service_bond(r);
            }
        }
        let mut r = self.world.get::<BondTable>().count() as i64 - 1;
        while r >= 0 {
            let bonds = self.world.get::<BondTable>();
            let i = r as usize;
            let is_late = bonds.behind_weeks[i] >= self.db.config.company_default_weeks;
            let issuer = bonds.issuer[i];
            if issuer >= 0 && is_late && !is_founded(self.world, issuer) {
                default_company(self.world, self.events, self.stats, self.turn, issuer);
                r = self.world.get::<BondTable>().count() as i64;
            }
            r -= 1;
        }
    }

    fn service_bond(&mut self, r: usize) {
        let issuer = self.world.get::<BondTable>().issuer[r];
        let (accrued, principal) = weekly_dues(self.world, &self.db.config, r);
        let bonds = self.world.get_mut::<BondTable>();
        bonds.interest[r] += accrued;
        let due = bonds.interest[r] + principal;
        let funds = self.world.get::<GroupTable>().cash[issuer as usize].max(0);
        let paid = pay_company_bond(self.world, r, due.min(funds));
        let bonds = self.world.get_mut::<BondTable>();
        self.stats.bonds_paid += paid;
        if paid >= due {
            bonds.behind_weeks[r] = 0;
        } else {
            bonds.behind_weeks[r] += 1;
        }
        if bonds.face[r] <= 0 && bonds.interest[r] <= 0 {
            bonds.remove_row_swap_back(r);
        }
    }

    /// C# `KeepFacilitiesInCash`.
    fn keep_facilities_in_cash(&mut self) {
        if self.db.config.working_weeks <= 0 {
            return;
        }
        self.sys.rooms.refresh(self.world, self.db);
        // What each facility needs before its cash reads only prices and the facility table,
        // which the top-ups leave alone: surveyed on several threads, then applied in row order.
        let needs = survey_working_needs(self.world, self.db, self.nodes, &self.fork);
        for f in 0..self.world.get::<FacilityTable>().count() {
            let facilities = self.world.get::<FacilityTable>();
            let group = facilities.group[f];
            if !tops_up(self.world, f) {
                continue;
            }
            let need = match needs.get(f) {
                Some(&Some(need)) => need,
                _ => cash_need(self.world, self.db, self.nodes, f),
            };
            let gap = need.map_or(0, |need| need - facilities.cash[f]);
            #[cfg(feature = "testing")]
            assert_eq!(
                gap,
                working_cash_gap(self.world, self.db, self.nodes, f),
                "the surveyed need must give the gap read now"
            );
            if gap > 0 {
                self.top_up(f, group as usize, gap);
            }
        }
    }

    /// C# `TopUp`.
    fn top_up(&mut self, f: usize, group: usize, mut gap: i64) {
        let config = &self.db.config;
        let keep = reserve_of(self.world, config, group as i32);
        let cash = self.world.get::<GroupTable>().cash[group];
        let want = gap.min((cash - keep).max(0));
        let own = transfer(
            self.world,
            Account::Group(group as i32),
            Account::Facility(f as i32),
            want,
            TransferKind::Transfer,
        );
        if own > 0 {
            self.world
                .get_mut::<IncomeTaxState>()
                .move_facility_capital(f, own);
            gap -= own;
            self.stats.groups_topped_up += own;
        }
        let purses = self.world.get::<PurseState>();
        let nation = purses.node_float[self.world.get::<GroupTable>().node[group] as usize];
        if gap <= 0 || nation as usize >= purses.nation_count {
            return;
        }
        gap -= self.list_shares(f, gap);
        if gap <= 0
            || config.company_debt_share.raw() <= 0
            || self.world.get::<FinanceState>().event_of(nation as usize) == CREDIT_CRUNCH
        {
            return;
        }
        let amount = gap.min(self.sys.rooms.room(self.world, config, group));
        let raised = raise(
            self.world,
            self.offers,
            config,
            self.turn,
            group as i32,
            nation,
            (Account::Facility(f as i32), amount),
        );
        self.sys.rooms.add_debt(group, raised);
        self.world
            .get_mut::<IncomeTaxState>()
            .move_facility_capital(f, raised);
        self.stats.company_raised += raised;
    }

    /// C# `ListShares` (DEC-129): state facilities list none.
    fn list_shares(&mut self, f: usize, gap: i64) -> i64 {
        let def = self.world.get::<FacilityTable>().def_index[f] as usize;
        if self.db.config.facility_max_outside() <= 0 || self.db.facilities[def].state_owned {
            return 0;
        }
        let mut desk = Desk {
            world: self.world,
            events: self.events,
            r: Refs {
                db: self.db,
                nodes: self.nodes,
                banks: self.banks,
            },
            offers: self.offers,
            turn: self.turn,
        };
        let raised = desk.paid_issue_facility(f, (Account::Facility(f as i32), gap));
        if raised <= 0 {
            return 0;
        }
        self.world
            .get_mut::<IncomeTaxState>()
            .move_facility_capital(f, raised);
        self.stats.shares_listed += raised;
        raised
    }

    /// C# `SellStateBonds`.
    fn sell_state_bonds(&mut self) {
        let config = &self.db.config;
        if !state_bonds_on(config) {
            return;
        }
        for n in 0..self.banks.nation_count(self.nodes) {
            let nu = n as usize;
            let cash = self.world.get::<HouseholdCash>();
            let shortfall: i64 = self.world.get::<PurseState>().nation_nodes[nu]
                .iter()
                .map(|&node| town_shortfall(self.nodes, cash, config, node).max(0))
                .sum();
            let sale = (n, shortfall);
            let raised = sell_for_state(self.world, self.offers, config, self.turn, sale);
            if raised <= 0 {
                continue;
            }
            let (nodes, payer) = (self.nodes, Account::BankReserve(n));
            PublicWageMarks::pay(self.world, PublicWageSource::Bonds, |world| {
                let kind = TransferKind::Wage;
                transfer_to_nation_town_wages(world, nodes, config, n, payer, raised, kind)
            });
            self.stats.state_raised += raised;
        }
    }
}

/// Whether `keep_facilities_in_cash` looks at facility `f`: an NPC facility of a non-player group.
fn tops_up(world: &WorldState, f: usize) -> bool {
    let facilities = world.get::<FacilityTable>();
    let group = facilities.group[f];
    group >= 0
        && facilities.level[f] > 0
        && facilities.owner[f] == OWNER_NPC
        && !crate::agents::facilities::closing::is_leaving(world, f)
        && world.get::<GroupTable>().is_player[group as usize] == 0
        && !keeps_out(world, group)
}

/// Facilities per chunk of the working-need survey.
const NEED_CHUNK: usize = 512;

/// `working_cash_need` of every facility `keep_facilities_in_cash` looks at (`Some`), by row;
/// `None` for the rest.
fn survey_working_needs(
    world: &WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    fork: &ForkJoin,
) -> Vec<Option<Option<i64>>> {
    let rows = 0..world.get::<FacilityTable>().count();
    let probe = world.probe();
    let needs = fork.flat_map_ranges(probe, rows, NEED_CHUNK, |rows| {
        rows.map(|f| tops_up(world, f).then(|| cash_need(world, db, nodes, f)))
            .collect()
    });
    let surveyed = needs.iter().filter(|need| need.is_some()).count();
    probe.count(Counter::WorkingCashSurveyed, surveyed as u64);
    needs
}

/// C# `WorkingCashGap`: what a facility worth running lacks for its next weeks; 0 when its goods
/// are not worth making.
pub fn working_cash_gap(world: &WorldState, db: &GameDatabase, nodes: &NodeTable, f: usize) -> i64 {
    cash_need(world, db, nodes, f).map_or(0, |need| need - world.get::<FacilityTable>().cash[f])
}

/// What facility `f` needs in hand for its next weeks; 0 when its goods are not worth making.
pub fn working_cash_need(world: &WorldState, r: Refs, f: usize) -> i64 {
    cash_need(world, r.db, r.nodes, f).unwrap_or(0)
}

/// `working_cash_gap` before the facility's cash is taken off; `None` when its goods are not worth
/// making.
fn cash_need(world: &WorldState, db: &GameDatabase, nodes: &NodeTable, f: usize) -> Option<i64> {
    let facilities = world.get::<FacilityTable>();
    let markets = world.get::<MarketStore>();
    let recipe = facilities.recipe_of(db, f);
    let node = facilities.node[f];
    let price_of = |good: i32| {
        find_nearest_market(nodes, markets, node, good)
            .map_or(0, |(_, c)| i64::from(markets.price[c]))
    };
    let inputs: i64 = recipe
        .inputs
        .iter()
        .map(|l| i64::from(l.quantity) * price_of(l.good.0))
        .sum();
    let outputs: i64 = recipe
        .outputs
        .iter()
        .map(|l| i64::from(l.quantity) * price_of(l.good.0))
        .sum();
    if outputs <= inputs {
        return None;
    }
    Some(
        i64::from(db.config.working_weeks)
            * (facility_upkeep(db, facilities, f) + inputs * i64::from(facilities.level[f])),
    )
}

/// C# `RefreshRoom`: traders may owe weeks of what households wish to buy.
pub fn refresh_room(
    world: &mut WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    banks: &NodeBanks,
) {
    let config = &db.config;
    let mut room = std::mem::replace(world.get_mut::<BillRoom>(), BillRoom::new(0));
    room.room.fill(0);
    if config.bill_cap_weeks > 0 {
        let purses = world.get::<PurseState>();
        let cash = world.get::<HouseholdCash>();
        let finance = world.get::<FinanceState>();
        let nation_count = banks.nation_count(nodes);
        for n in 0..nation_count {
            let nu = n as usize;
            let wishes: i64 = purses.nation_nodes[nu]
                .iter()
                .map(|&node| cash.desired[node as usize])
                .sum();
            if finance.event_of(nu) == CREDIT_CRUNCH {
                continue;
            }
            room.room[nu] = i64::from(config.bill_cap_weeks)
                .saturating_mul(wishes)
                .max(0);
        }
        for bill in &room.secured {
            let nation = banks.nation_of(nodes, bill.borrower.node(world)) as usize;
            room.room[nation] = room.room[nation].saturating_sub(bill.balance).max(0);
        }
    }
    *world.get_mut::<BillRoom>() = room;
}
