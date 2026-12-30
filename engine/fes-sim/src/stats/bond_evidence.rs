//! Quarterly and annual reconciliation of bond principal, deposits and bank loans.
use super::aggregate::{QuarterStats, Scope, QUARTER_HISTORY, YEAR_HISTORY};
use super::office::TableView;
use super::Account;
use crate::agents::private_banks::fund::FundTable;
use crate::agents::private_banks::term::TermBuckets;
use crate::agents::{BankState, BondTable, LoanTable, NpcLoanTable, PurseState};
use crate::agents::{BillRoom, CustodyTable, PrivateBanks};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::CurrencyState;
use crate::views::guaranteed_face;
use crate::world::{NodeTable, WorldState};
use crate::SimContext;
use fes_core::{Fx, WorldLevel};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Value {
    pub local: i128,
    pub reference: i128,
}
impl Value {
    fn add(&mut self, amount: i128, rate: i128) {
        self.local += amount;
        self.reference += amount * rate;
    }
    fn merge(&mut self, other: Self) {
        self.local += other.local;
        self.reference += other.reference;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Position {
    pub opening: Value,
    pub issued: Value,
    pub redeemed: Value,
    pub written_off: Value,
    pub interest: Value,
    pub closing: Value,
    pub translation: i128,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct BondPeriod {
    pub year: i32,
    pub quarter: u8,
    pub nodes: BTreeMap<(i32, i32), Position>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BondEvidence {
    pub(super) current: BondPeriod,
    pub(super) quarters: VecDeque<BondPeriod>,
    pub(super) yearly: VecDeque<BondPeriod>,
}

pub(crate) enum Change {
    Issue,
    Redemption,
    WriteOff,
}

pub(super) fn seat(world: &WorldState, issuer: i32) -> i32 {
    if issuer < 0 {
        Account::BankReserve(!issuer)
    } else {
        Account::Group(issuer)
    }
    .node(world)
}
fn rate(world: &WorldState, node: i32) -> i128 {
    let purses = world.get::<PurseState>();
    let c = purses.continent_of(purses.node_float[node as usize] as usize);
    i128::from(world.get::<CurrencyState>().exchange_rate[c as usize].raw())
}

pub(crate) fn record(world: &mut WorldState, issuer: i32, change: Change, face: i64) {
    if face <= 0 || world.bond_evidence.current.year == 0 {
        return;
    }
    let node = seat(world, issuer);
    let flows = match change {
        Change::Issue => [face, 0, 0, 0],
        Change::Redemption => [0, 0, face, 0],
        Change::WriteOff => [0, 0, 0, face],
    };
    post(world, node, BONDS, flows);
}

const BONDS: i32 = 0;
const DEPOSITS: i32 = 1;
const NPC_LOANS: i32 = 2;
const PLAYER_LOANS: i32 = 3;
/// The series of the private banks (Plan 4a Task 11) are observed at each lender's node when a
/// period opens and closes; their flows are not recorded, so their tables show balances only.
const TERM_DEPOSITS: i32 = 4;
const FUND_UNITS: i32 = 5;
const CUSTODY: i32 = 6;
const LOANS_BY_LENDER: i32 = 7;
const GUARANTEES: i32 = 8;

pub(crate) fn record_deposit(world: &mut WorldState, nation: i32, delta: i64) {
    if delta == 0 || world.bond_evidence.current.year == 0 {
        return;
    }
    let node = Account::BankReserve(nation).node(world);
    let flows = if delta > 0 {
        [delta, 0, 0, 0]
    } else {
        [0, 0, -delta, 0]
    };
    post(world, node, DEPOSITS, flows);
}
pub(crate) fn record_npc_loan(
    world: &mut WorldState,
    nation: i32,
    issued: i64,
    interest: i64,
    repaid: i64,
    written_off: i64,
) {
    if world.bond_evidence.current.year == 0 {
        return;
    }
    let node = Account::BankReserve(nation).node(world);
    post(
        world,
        node,
        NPC_LOANS,
        [issued, interest, repaid, written_off],
    );
}

/// NPC loan repayments of one servicing pass, summed by nation and posted once at its end. A
/// posting adds the amount and amount times rate, so the sum posts the same values as each part,
/// provided the nation's rate holds through the pass (testing builds check it).
#[derive(Default)]
pub(crate) struct NpcRepaid {
    by_nation: Vec<Option<i64>>,
    #[cfg(feature = "testing")]
    rates: Vec<Option<i128>>,
}

impl NpcRepaid {
    /// What `record_npc_loan(world, nation, 0, 0, paid, 0)` would post.
    pub(crate) fn add(&mut self, world: &WorldState, nation: i32, paid: i64) {
        if world.bond_evidence.current.year == 0 {
            return;
        }
        let n = usize::try_from(nation).expect("a nation index");
        if self.by_nation.len() <= n {
            self.by_nation.resize(n + 1, None);
        }
        let sum = self.by_nation[n].get_or_insert(0);
        *sum = sum.checked_add(paid).expect("repaid coins fit in i64");
        #[cfg(feature = "testing")]
        {
            let now = rate(world, Account::BankReserve(nation).node(world));
            if self.rates.len() <= n {
                self.rates.resize(n + 1, None);
            }
            assert_eq!(
                *self.rates[n].get_or_insert(now),
                now,
                "rate moved in a pass"
            );
        }
    }

    /// Posts the sums in nation order; returns how many nations were posted.
    pub(crate) fn post(self, world: &mut WorldState) -> u64 {
        let mut posted = 0;
        for (nation, sum) in self.by_nation.into_iter().enumerate() {
            let Some(sum) = sum else { continue };
            #[cfg(feature = "testing")]
            assert_eq!(
                self.rates[nation],
                Some(rate(world, Account::BankReserve(nation as i32).node(world))),
                "rate moved before the repayments were posted"
            );
            record_npc_loan(world, nation as i32, 0, 0, sum, 0);
            posted += 1;
        }
        posted
    }
}

pub(crate) fn record_player_loan(
    world: &mut WorldState,
    nation: i32,
    issued: i64,
    interest: i64,
    repaid: i64,
    written_off: i64,
) {
    if world.bond_evidence.current.year == 0 {
        return;
    }
    let node = Account::BankReserve(nation).node(world);
    post(
        world,
        node,
        PLAYER_LOANS,
        [issued, interest, repaid, written_off],
    );
}
fn post(world: &mut WorldState, node: i32, kind: i32, flows: [i64; 4]) {
    let rate = rate(world, node);
    let row = world
        .bond_evidence
        .current
        .nodes
        .entry((node, kind))
        .or_default();
    for (v, amount) in [
        &mut row.issued,
        &mut row.interest,
        &mut row.redeemed,
        &mut row.written_off,
    ]
    .into_iter()
    .zip(flows)
    {
        v.add(i128::from(amount), rate);
    }
}

fn observe(world: &WorldState, period: &mut BondPeriod, opening: bool) {
    let mut add = |node, kind, amount| {
        if amount == 0 {
            return;
        }
        let row = period.nodes.entry((node, kind)).or_default();
        let value = if opening {
            &mut row.opening
        } else {
            &mut row.closing
        };
        value.add(i128::from(amount), rate(world, node));
    };
    let bonds = world.get::<BondTable>();
    for (&issuer, &face) in bonds.issuer.iter().zip(&bonds.face) {
        add(seat(world, issuer), BONDS, face);
    }
    if let Some(bank) = world.try_get::<BankState>() {
        for (nation, &deposit) in bank.player_deposit.iter().enumerate() {
            // 5.1b: the group claims held at the nation are deposits in custody too.
            let claims = bank.claims_at(nation).expect("claims fit: checked at load");
            let balance = deposit + claims;
            let node = Account::BankReserve(nation as i32).node(world);
            add(node, DEPOSITS, balance);
            add(node, CUSTODY, balance);
        }
    }
    if let Some(custody) = world.try_get::<CustodyTable>() {
        // Merchants' coins, like those of households, are on neither side of the nation's credit.
        let claims = custody.claims();
        for (_, bank, coins) in claims.filter(|claim| !matches!(claim.0, Account::Merchant(_))) {
            add(Account::BankVault(bank).node(world), DEPOSITS, coins);
        }
    }
    if let Some(loans) = world.try_get::<NpcLoanTable>() {
        for owed in (0..loans.count()).map(|row| loans.owed(row)) {
            let node = owed.lender.capital_account().node(world);
            add(node, NPC_LOANS, owed.balance);
            add(node, LOANS_BY_LENDER, owed.balance);
        }
    }
    if let Some(loans) = world.try_get::<LoanTable>() {
        for owed in (0..loans.count()).map(|row| loans.owed(row)) {
            let node = owed.lender.capital_account().node(world);
            add(node, PLAYER_LOANS, owed.balance);
            add(node, LOANS_BY_LENDER, owed.balance);
        }
    }
    let Some(banks) = world.try_get::<PrivateBanks>() else {
        return;
    };
    for &bank in banks.postal.iter().chain(&banks.trade) {
        let node = Account::Group(bank).node(world);
        if let Some(buckets) = world.try_get::<TermBuckets>() {
            let of_bank = (0..buckets.count()).filter(|&b| buckets.bank[b] == bank);
            let owed: i64 = of_bank.map(|b| buckets.idle[b] + buckets.lent[b]).sum();
            add(node, TERM_DEPOSITS, owed);
        }
        if let Some(funds) = world.try_get::<FundTable>() {
            let units = funds.of_bank(bank).map_or(0, |fund| funds.units[fund]);
            add(node, FUND_UNITS, units);
        }
        if world.try_get::<BillRoom>().is_some() {
            add(node, GUARANTEES, guaranteed_face(world, bank));
        }
    }
}

/// The last closed quarter shows what stands now, and adds up where its flows are booked.
#[cfg(feature = "testing")]
pub(crate) fn last_quarter_agrees(world: &WorldState) -> bool {
    let Some(closed) = world.bond_evidence.quarters.back() else {
        return false;
    };
    let mut now = BondPeriod::default();
    observe(world, &mut now, false);
    let stands = |key| now.nodes.get(key).map_or(0, |row| row.closing.local);
    closed.nodes.iter().all(|(key, row)| {
        let came = row.opening.local + row.issued.local + row.interest.local;
        let flows = came - row.redeemed.local - row.written_off.local;
        let adds_up = key.1 > PLAYER_LOANS || flows == row.closing.local;
        adds_up && stands(key) == row.closing.local
    })
}

pub(crate) fn begin(ctx: &mut SimContext) {
    let clock = ctx.clock();
    if clock.week() % WEEKS_PER_QUARTER != 0
        || ctx.world.try_get::<BondTable>().is_none()
        || ctx.world.bond_evidence.current.year != 0
    {
        return;
    }
    let mut period = BondPeriod {
        year: clock.year() + 1,
        quarter: (clock.week() / WEEKS_PER_QUARTER + 1) as u8,
        ..Default::default()
    };
    observe(&ctx.world, &mut period, true);
    ctx.world.bond_evidence.current = period;
}
pub(crate) fn close(ctx: &mut SimContext) {
    if !ctx.clock().is_quarter_end() || ctx.world.bond_evidence.current.year == 0 {
        return;
    }
    let mut p = std::mem::take(&mut ctx.world.bond_evidence.current);
    observe(&ctx.world, &mut p, false);
    for (&(node, _), r) in &mut p.nodes {
        let expected_face = r.opening.local + r.issued.local + r.interest.local
            - r.redeemed.local
            - r.written_off.local;
        let expected_reference = r.opening.reference + r.issued.reference + r.interest.reference
            - r.redeemed.reference
            - r.written_off.reference;
        r.translation = expected_face * rate(&ctx.world, node) - expected_reference;
    }
    let (year, quarter) = (p.year, p.quarter);
    let history = &mut ctx.world.bond_evidence;
    history.quarters.push_back(p);
    if history.quarters.len() > QUARTER_HISTORY {
        history.quarters.pop_front();
    }
    if quarter != 4 || history.quarters.len() != 4 || history.quarters.front().unwrap().year != year
    {
        return;
    }
    let mut annual = BondPeriod {
        year,
        ..Default::default()
    };
    for q in &history.quarters {
        for (&node, r) in &q.nodes {
            let out = annual.nodes.entry(node).or_default();
            if q.quarter == 1 {
                out.opening = r.opening;
            }
            if q.quarter == 4 {
                out.closing = r.closing;
            }
            out.issued.merge(r.issued);
            out.interest.merge(r.interest);
            out.redeemed.merge(r.redeemed);
            out.written_off.merge(r.written_off);
            out.translation += r.translation;
        }
    }
    history.yearly.push_back(annual);
    if history.yearly.len() > YEAR_HISTORY {
        history.yearly.pop_front();
    }
}

pub(super) fn table(
    ctx: &SimContext,
    nodes: &NodeTable,
    scope: Scope,
    observation: &QuarterStats,
    table: super::office::Table,
) -> Option<TableView> {
    use super::office::Table;
    let (kind, unit_label, received, paid) = match table {
        Table::BondPrincipal => (
            BONDS,
            "채권 발행자 소재지(Q16 주화)",
            "발행 원금",
            "원금 상환",
        ),
        Table::PlayerDeposits => (
            DEPOSITS,
            "플레이어 예금·은행 소재지(Q16 주화)",
            "예금 증가",
            "인출·상계",
        ),
        Table::PlayerBankLoans => (
            PLAYER_LOANS,
            "플레이어 대출·은행 소재지(Q16 주화)",
            "신규 대출",
            "상환·회수",
        ),
        Table::NpcBankLoans => (
            NPC_LOANS,
            "시설·상인 대출·은행 소재지(Q16 주화)",
            "신규 대출",
            "상환·회수",
        ),
        Table::TermDeposits => (TERM_DEPOSITS, "정기예금·은행 소재지(Q16 주화)", "", ""),
        Table::FundUnits => (FUND_UNITS, "펀드 좌수·은행 소재지(Q16 좌)", "", ""),
        Table::CustodyDeposits => (CUSTODY, "국가 보관 예금·은행 소재지(Q16 주화)", "", ""),
        Table::LoansByLender => (LOANS_BY_LENDER, "대출·대주 소재지(Q16 주화)", "", ""),
        Table::Guarantees => (GUARANTEES, "보증 어음 액면·은행 소재지(Q16 주화)", "", ""),
        _ => return None,
    };
    let evidence = &ctx.world.bond_evidence;
    let periods = if observation.quarter == 0 {
        &evidence.yearly
    } else {
        &evidence.quarters
    };
    let p = periods
        .iter()
        .find(|p| (p.year, p.quarter) == (observation.year, observation.quarter))?;
    let mut values = scoped_totals(p, nodes, scope, kind);
    if kind >= TERM_DEPOSITS {
        // Balances only: the flows between them are not recorded, so nothing is left to reconcile.
        values[7] = 0;
    }
    let labels = [
        "기초 잔액",
        received,
        "이자 가산",
        paid,
        "상각",
        "환산 차이",
        "기말 잔액",
        "미대사 차이",
    ];
    Some(TableView {
        columns: vec![unit_label],
        rows: labels
            .into_iter()
            .zip(values)
            .map(|(label, v)| (label.into(), vec![v]))
            .collect(),
    })
}

fn scoped_totals(period: &BondPeriod, nodes: &NodeTable, scope: Scope, kind: i32) -> [i128; 8] {
    let mut values = [0_i128; 8];
    for (&(node, instrument), r) in &period.nodes {
        if instrument != kind {
            continue;
        }
        let inside = match scope {
            Scope::World => true,
            Scope::Continent(c) => nodes.continent[node as usize] == c,
            Scope::Nation(n) => nodes.ancestor_at(node, WorldLevel::Nation) == n,
            Scope::Region(n) => nodes.ancestor_at(node, WorldLevel::Region) == n,
        };
        if !inside {
            continue;
        }
        let unit = |v: Value| {
            if scope == Scope::World {
                v.reference
            } else {
                v.local * i128::from(Fx::ONE_RAW)
            }
        };
        for (sum, v) in values.iter_mut().zip([
            unit(r.opening),
            unit(r.issued),
            unit(r.interest),
            unit(r.redeemed),
            unit(r.written_off),
            if scope == Scope::World {
                r.translation
            } else {
                0
            },
            unit(r.closing),
        ]) {
            *sum += v;
        }
    }
    values[7] = values[6] - (values[0] + values[1] + values[2] - values[3] - values[4] + values[5]);
    values
}

impl BondEvidence {
    pub(super) fn valid_for(&self, world: &WorldState) -> bool {
        let node_count = world
            .try_get::<PurseState>()
            .map_or(0, |p| p.node_float.len());
        let valid = |p: &BondPeriod, annual: bool| {
            let valid_value = |v: Value| {
                v.local >= 0
                    && v.reference >= 0
                    && v.local <= i128::from(i64::MAX)
                    && v.reference <= i128::MAX / (32 * (node_count.max(1) as i128))
            };
            p.year > 0
                && (if annual {
                    p.quarter == 0
                } else {
                    (1..=4).contains(&p.quarter)
                })
                && p.nodes.iter().all(|(&(n, kind), r)| {
                    (BONDS..=GUARANTEES).contains(&kind)
                        && (0..node_count).contains(&(n as usize))
                        && [
                            r.opening,
                            r.issued,
                            r.redeemed,
                            r.written_off,
                            r.interest,
                            r.closing,
                        ]
                        .into_iter()
                        .all(valid_value)
                        && r.translation.unsigned_abs()
                            <= (i128::MAX / (32 * node_count.max(1) as i128)) as u128
                })
        };
        (self.current == BondPeriod::default() || valid(&self.current, false))
            && [(&self.quarters, false), (&self.yearly, true)]
                .into_iter()
                .all(|(periods, annual)| {
                    periods.iter().all(|p| valid(p, annual))
                        && periods
                            .iter()
                            .map(|p| (p.year, p.quarter))
                            .is_sorted_by(|a, b| a < b)
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::asset_prices::Refs;
    use crate::agents::bank_npc::{close_npc_loan, lend};
    use crate::agents::bank_system::interest;
    use crate::agents::credit_system::BOND_PLAYER_HOLDER;
    use crate::agents::groups::KIND_COMPANY;
    use crate::agents::private_banks::{deposits::deposit, merchants_bank, BankPolicy};
    use crate::agents::{AgentTable, FinanceState, GroupTable, PlayerState};
    use crate::commands::bank::{BankTransfer, RepayLoan, TakeLoan};
    use crate::stats::journal_tests::fixture;
    use crate::stats::office::{office_table, Period, Table};
    use crate::stats::visibility::EconomicActor;
    use crate::world::NodeBanks;
    use crate::{Command, CommandResult};

    fn reload_and_close_quarter(ctx: &mut SimContext) {
        let saved = crate::stats::save_section(&ctx.world);
        ctx.world.bond_evidence = Default::default();
        crate::stats::load_section(
            &mut ctx.world,
            &fes_save::RawSection {
                key: saved.key,
                version: saved.version,
                bytes: saved.bytes.as_slice(),
            },
        )
        .unwrap();
        ctx.clock_mut().turn = 12;
        close(ctx);
        let q = QuarterStats {
            year: 1,
            quarter: 1,
            ..Default::default()
        };
        ctx.world.stats_history.quarters.push_back(q);
    }

    /// The player pays 1,000,000 in and takes 10,000 out, borrows 50,000 and pays 10,000 back.
    fn bank_with_player(ctx: &mut SimContext) {
        for command in [
            &BankTransfer { amount: 1_000_000 } as &dyn Command,
            &BankTransfer { amount: -10_000 },
            &TakeLoan {
                lender: 0,
                amount: 50_000,
            },
            &RepayLoan {
                lender: 0,
                amount: 10_000,
            },
        ] {
            assert_eq!(command.validate(ctx), CommandResult::Ok);
            command.apply(ctx);
        }
    }

    #[test]
    fn merchants_coins_in_a_vault_are_no_deposits_of_the_nation() {
        let mut sim = fixture();
        begin(sim.context_mut());
        let world = &mut sim.context_mut().world;
        // What is there and what was paid in.
        let deposits = |world: &WorldState| {
            let mut now = BondPeriod::default();
            observe(world, &mut now, false);
            [&now, &world.bond_evidence.current].map(|period| {
                let of_kind = period.nodes.iter();
                let of_kind = of_kind.filter(|((_, kind), _)| *kind == DEPOSITS);
                let coins = of_kind.map(|(_, row)| row.closing.local + row.issued.local);
                coins.sum::<i128>()
            })
        };
        let before = deposits(world);
        let bank = merchants_bank(world, 0).expect("a trade bank");
        world.get_mut::<AgentTable>().cash[0] = 700;
        assert_eq!(deposit(world, Account::Merchant(0), bank, 700), 700);
        assert_eq!(deposits(world), before);
        world.get_mut::<PlayerState>().coins.fill(500);
        assert_eq!(deposit(world, Account::Player(0), bank, 500), 500);
        assert_eq!(deposits(world), before.map(|coins| coins + 500));
    }

    /// The rows of each table of the office, in its own order.
    fn expected_balances(player_interest: i128, npc_interest: i128) -> [(Table, [i128; 8]); 4] {
        let owed = 40_000 + player_interest;
        let lost = 30_000 + npc_interest;
        [
            (
                Table::BondPrincipal,
                [0, 10_000, 0, 1_500, 500, 0, 8_000, 0],
            ),
            (
                Table::PlayerDeposits,
                [0, 1_000_000, 0, 10_000, 0, 0, 990_000, 0],
            ),
            (
                Table::PlayerBankLoans,
                [0, 50_000, player_interest, 10_000, 0, 0, owed, 0],
            ),
            (
                Table::NpcBankLoans,
                [0, 30_000, npc_interest, 0, lost, 0, 0, 0],
            ),
        ]
    }

    #[test]
    fn bond_principal_reconciles_independent_register_and_survives_reload() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let branch = (0..nodes.count() as i32)
            .find(|&node| banks.branch_nation(nodes, node) == 0)
            .unwrap();
        let continent = nodes.continent[branch as usize] as usize;
        let player = ctx.world.get_mut::<PlayerState>();
        player.node = branch;
        player.coins[continent] = 2_000_000;
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.add(KIND_COMPANY, branch, -1, 0, true);
        ctx.world.get_mut::<BankState>().reserve[0] = 5_000_000_000;
        let rate = Fx::from_permille(500);
        ctx.world
            .get_mut::<FinanceState>()
            .lender_rate
            .fill(rate.raw());
        let untyped = BankPolicy::defaults(&ctx.services.database.config);
        (ctx.world.get_mut::<PrivateBanks>().policy).fill(untyped);
        begin(ctx);
        let issuer = !0;
        ctx.world
            .get_mut::<BondTable>()
            .add(issuer, BOND_PLAYER_HOLDER, 8_000);
        record(&mut ctx.world, issuer, Change::Issue, 10_000);
        record(&mut ctx.world, issuer, Change::Redemption, 1_500);
        record(&mut ctx.world, issuer, Change::WriteOff, 500);
        bank_with_player(ctx);
        let mut db = (*ctx.services.database).clone();
        db.config.npc_loan_max_reserve_share = Fx::from_permille(500);
        let config = &db.config;
        let player_interest = i128::from(interest(rate, 50_000, config.loan_term_weeks));
        let npc_interest = i128::from(interest(rate, 30_000, config.npc_loan_term_weeks));
        let r = Refs {
            db: &db,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        assert_eq!(lend(&mut ctx.world, r, 0, 0, 30_000), 30_000);
        let row = ctx.world.get::<NpcLoanTable>().find(0).unwrap();
        let db = std::sync::Arc::clone(&ctx.services.database);
        close_npc_loan(&mut ctx.world, &db.config, row, 0);
        reload_and_close_quarter(ctx);
        let node = Account::BankReserve(0).node(&ctx.world);
        let actor = EconomicActor::Bank(0);
        let get = |ctx: &SimContext, table| {
            office_table(
                ctx,
                actor,
                Scope::Nation(node),
                Period::Quarter(1, 1),
                table,
            )
        };
        assert!(get(ctx, Table::BondPrincipal).is_none());
        ctx.clock_mut().turn =
            13 + ctx.services.database.config.statistics_publish_lag_weeks as i32;
        for (table, expected) in expected_balances(player_interest, npc_interest) {
            let values: Vec<_> = get(ctx, table)
                .unwrap()
                .rows
                .into_iter()
                .map(|(_, row)| row[0])
                .collect();
            assert_eq!(
                values,
                expected.map(|amount| amount * i128::from(Fx::ONE_RAW))
            );
        }
    }
}
