//! Services company and state bonds and funds eligible facilities.
use super::asset_prices::{facility_upkeep, Refs};
use super::banks::BankState;
use super::bond_desk::{raise, CompanyRooms};
use super::credit::{BillRoom, BondOffers, BondTable, CreditStats};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::finance::event_kind::CREDIT_CRUNCH;
use super::finance::{FinanceState, IncomeTaxState};
use super::groups::{group_start_cash, GroupTable};
use super::money_ledger::{town_shortfall, transfer_to_nation_town_wages};
use super::production::lines::find_nearest_market;
use super::purses::PurseState;
use super::share_capital::Desk;
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::private_banks::fund::fund_bank;
use crate::context::SimContext;
use crate::economy::credibility::Credibility;
use crate::economy::credibility_math::{bond_spread, relieved_spread, weekly_spread};
use crate::economy::{HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::events::EventBus;
use crate::parallel::ForkJoin;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::macro_accounts::record::{PublicWageMarks, PublicWageSource};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;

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

/// A nation's state debt limit: its even share of the continent's path target (T1 of Plan 4c; the
/// coin supply in a world without coinage) times the debt share.
pub fn state_debt_limit(
    world: &WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    banks: &NodeBanks,
    nation: i32,
) -> i64 {
    let continent = nodes.continent[banks.nation_node(nodes, nation) as usize];
    let nations = (0..banks.nation_count(nodes))
        .filter(|&n| nodes.continent[banks.nation_node(nodes, n) as usize] == continent)
        .count() as i64;
    let supply = super::money_ledger::path_target(world, continent);
    db.config.state_debt_share.mul_int(supply / nations.max(1))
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

/// C# `BondDesk.StateRoom`: how much more a nation may owe.
pub fn state_room(
    world: &WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    banks: &NodeBanks,
    nation: i32,
) -> i64 {
    (state_debt_limit(world, db, nodes, banks, nation) - state_debt(world, nation)).max(0)
}

/// V5 with E7: the spread a nation's state bonds carry, permille of yearly rate; 0 without credibility.
pub fn state_spread(world: &WorldState, config: &fes_data::SimulationConfig, nation: usize) -> i64 {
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
            Self {
                class: config.company_bond_interest,
                spread_permille: 0,
            }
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
    config: &fes_data::SimulationConfig,
    issuer: i32,
    face: i64,
) -> i64 {
    BondRate::of(world, config, issuer).weekly(face)
}

/// `agents.credit`. The scratch fields are refreshed at the start of the step that uses them.
#[derive(Default)]
pub struct CreditSystem {
    state_behind: Vec<bool>,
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

        vec![
            LiveValue::new(
                "CreditSystem.state_behind",
                Written::EveryTurn,
                self.state_behind.iter().map(|&x| x as i64).collect(),
            ),
            LiveValue::new(
                "CreditSystem.rooms",
                Written::EveryTurn,
                self.rooms.live_rooms(),
            ),
        ]
    }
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

    /// C# `ServiceBonds`: a default restarts the scan.
    fn service_bonds(&mut self) {
        let nations = self.banks.nation_count(self.nodes) as usize;
        self.sys.state_behind.clear();
        self.sys.state_behind.resize(nations, false);
        let mut r = self.world.get::<BondTable>().count();
        while r > 0 {
            r -= 1;
            self.service_bond(r);
        }
        if let Some(cred) = self.world.try_get_mut::<Credibility>() {
            for (n, &behind) in self.sys.state_behind.iter().enumerate() {
                cred.behind_now[n] = u8::from(behind);
            }
        }
        let mut r = self.world.get::<BondTable>().count() as i64 - 1;
        while r >= 0 {
            let bonds = self.world.get::<BondTable>();
            let i = r as usize;
            if bonds.issuer[i] >= 0 && bonds.behind_weeks[i] >= self.db.config.company_default_weeks
            {
                self.default_company(bonds.issuer[i]);
                r = self.world.get::<BondTable>().count() as i64;
            }
            r -= 1;
        }
    }

    fn service_bond(&mut self, r: usize) {
        let config = &self.db.config;
        let bonds = self.world.get_mut::<BondTable>();
        let issuer = bonds.issuer[r];
        let state = issuer < 0;
        let weeks = if state {
            config.state_bond_weeks
        } else {
            config.company_bond_weeks
        };
        let face = bonds.face[r];
        let accrued = weekly_accrual(self.world, config, issuer, face);
        let bonds = self.world.get_mut::<BondTable>();
        bonds.interest[r] += accrued;
        let principal = if bonds.face[r] <= 0 {
            0
        } else {
            (bonds.face[r] / i64::from(weeks)).max(1)
        };
        let due = bonds.interest[r] + principal;
        let funds = if state {
            self.world.get::<BankState>().spendable(!issuer as usize)
        } else {
            self.world.get::<GroupTable>().cash[issuer as usize].max(0)
        };
        let want = due.min(funds);
        let interest = want.min(self.world.get::<BondTable>().interest[r]);
        let holder = self.world.get::<BondTable>().holder[r];
        let (to_interest, to_face) =
            self.pay_bond_holder(holder, issuer, interest, want - interest);
        let paid = to_interest + to_face;
        let bonds = self.world.get_mut::<BondTable>();
        bonds.interest[r] -= to_interest;
        bonds.face[r] -= to_face;
        self.stats.bonds_paid += paid;
        if paid >= due {
            bonds.behind_weeks[r] = 0;
        } else {
            bonds.behind_weeks[r] += 1;
            if state {
                self.sys.state_behind[!issuer as usize] = true;
            }
        }
        if bonds.face[r] <= 0 && bonds.interest[r] <= 0 {
            bonds.remove_row_swap_back(r);
        }
        crate::stats::bond_evidence::record(
            self.world,
            issuer,
            crate::stats::bond_evidence::Change::Redemption,
            to_face,
        );
    }

    fn default_company(&mut self, group: i32) {
        let bonds = self.world.get_mut::<BondTable>();
        let mut lost = 0;
        let mut k = bonds.count();
        while k > 0 {
            k -= 1;
            if bonds.issuer[k] != group {
                continue;
            }
            lost += bonds.face[k];
            self.stats.bonds_lost += bonds.face[k];
            bonds.remove_row_swap_back(k);
        }
        crate::stats::bond_evidence::record(
            self.world,
            group,
            crate::stats::bond_evidence::Change::WriteOff,
            lost,
        );
        crate::stats::statement_history::force_discovery(self.world, self.events, group);
        self.world.group_statements.record_default(group as usize);
        self.world.get_mut::<BillRoom>().note_default(group);
        self.stats.defaults += 1;
        self.events.publish(BondDefaulted {
            group,
            turn: self.turn,
        });
    }

    fn pay_bond_holder(
        &mut self,
        holder: i32,
        issuer: i32,
        interest: i64,
        face: i64,
    ) -> (i64, i64) {
        let payer = if issuer < 0 {
            Account::BankReserve(!issuer)
        } else {
            Account::Group(issuer)
        };
        if holder == BOND_PLAYER_HOLDER {
            let nation = if issuer < 0 {
                !issuer
            } else {
                let node = self.world.get::<GroupTable>().node[issuer as usize];
                self.world.get::<PurseState>().node_float[node as usize]
            };
            return (
                pay_player(self.world, nation, payer, interest, TransferKind::Interest),
                pay_player(self.world, nation, payer, face, TransferKind::BondRedeem),
            );
        }
        let payee = if let Some(bank) = fund_bank(holder) {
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
                transfer(self.world, payer, payee, interest, TransferKind::Interest),
                transfer(self.world, payer, payee, face, TransferKind::BondRedeem),
            )
        };
        if holder >= 0 {
            self.world.get_mut::<HouseholdCash>().saved_year[holder as usize] -= paid.1;
        }
        paid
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
        let groups = self.world.get::<GroupTable>();
        let keep = group_start_cash(config, groups.kind[group]);
        let want = gap.min((groups.cash[group] - keep).max(0));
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
        let amount = gap.min(self.sys.rooms.room(config, group));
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
        if config.state_debt_share.raw() <= 0 {
            return;
        }
        for n in 0..self.banks.nation_count(self.nodes) {
            let nu = n as usize;
            if self.sys.state_behind[nu]
                || self.world.get::<FinanceState>().event_of(nu) == CREDIT_CRUNCH
            {
                continue;
            }
            let room = state_room(self.world, self.db, self.nodes, self.banks, n);
            if room <= 0 {
                continue;
            }
            let cash = self.world.get::<HouseholdCash>();
            let shortfall: i64 = self.world.get::<PurseState>().nation_nodes[nu]
                .iter()
                .map(|&node| town_shortfall(self.nodes, cash, config, node).max(0))
                .sum();
            if shortfall <= 0 {
                continue;
            }
            let raised = raise(
                self.world,
                self.offers,
                config,
                self.turn,
                !n,
                n,
                (Account::BankReserve(n), shortfall.min(room)),
            );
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
        && facilities.owner[f] == OWNER_NPC
        && world.get::<GroupTable>().is_player[group as usize] == 0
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
    let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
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
