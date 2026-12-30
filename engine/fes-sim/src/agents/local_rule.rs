//! `agents.local_rule`: what each house took in, by which it keeps, invests and rules, and what
//! each state owes its king and nobles.
use super::columns::{read_col, write_col};
use super::credit::BondTable;
use super::investing::holder_house;
use super::purses::PurseState;
use super::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::state_loans::StateLoan;
use crate::economy::HouseholdState;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{Account, Record, TransferKind};
use crate::world::{Component, NodeTable, RouteTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::WorldLevel;
use fes_data::config::DispositionRules;
use fes_data::SimulationConfig;
use std::collections::{BTreeMap, BTreeSet};

pub mod farm;
pub mod lists;
pub mod relief;
pub mod toll;
pub mod works;

/// One after the national review.
pub const ORDER: i32 = sim_order::LATE + 31;

/// `agents.local_rule`: once a year each house reviews what it rules; what it has built opens in any
/// week.
pub struct LocalRuleSystem;

impl System for LocalRuleSystem {
    fn id(&self) -> &'static str {
        "agents.local_rule"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.clock().is_new_year() && ctx.turn() > 0 {
            toll::review(ctx);
            relief::review(ctx);
        } else {
            farm::open_built(ctx);
        }
        Ok(())
    }
}

/// In the New Year week houses set coins aside before anyone invests.
pub(crate) fn year_of_works(ctx: &mut SimContext) {
    if !ctx.clock().is_new_year() || ctx.turn() == 0 {
        return;
    }
    farm::open_built(ctx);
    farm::give_up_waiting(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let houses: Vec<i32> = ctx.world.get::<NobleState>().houses(nodes).collect();
    let rivals = lists::rivals(&ctx.world, &ctx.services);
    for house in houses {
        works::year(ctx, house, rivals.get(&house).copied());
    }
}

/// At load, before anything is built from the steps.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let db = &ctx.services.database;
    let Some(rule) = ctx.world.try_get::<LocalRule>() else {
        return Ok(());
    };
    if !rule.steps_are_sound(&db.config.dispositions) {
        return Err(SimError::Invalid("invalid saved step of a lord".into()));
    }
    if !farm::types_are_sound(&ctx.world, db) {
        return Err(SimError::Invalid("invalid saved farm of a lord".into()));
    }
    Ok(())
}

/// Version 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalRule {
    /// By node: the income of the house seated there since the first week of this year, and that
    /// of the year before.
    pub income_year: Vec<i64>,
    pub income_last: Vec<i64>,
    /// By node: how much of that income was tax.
    pub tax_year: Vec<i64>,
    pub tax_last: Vec<i64>,
    /// By nation: the weeks in a row in which the treasury needed nobody, and what it still lacked
    /// when the king had last filled it.
    pub stable_weeks: Vec<i32>,
    pub short_after_king: Vec<i64>,
    /// By nation: what tolls and licences brought the treasury this year and the year before, and
    /// the way its extractors voted last, 0 before their first vote.
    pub gate_income_year: Vec<i64>,
    pub gate_income_last: Vec<i64>,
    pub vote_dir: Vec<i8>,
    /// By node: what the house had placed with its state, added up week by week, and what it gave.
    pub placed_sum: Vec<i64>,
    pub gifts_year: Vec<i64>,
    /// By region: the lord's step on its toll, and the way he moved it last.
    pub toll_step: Vec<i8>,
    pub toll_dir: Vec<i8>,
    /// By region: what it took in tolls since the first week of this year, and the year before.
    pub toll_year: Vec<i64>,
    pub toll_last: Vec<i64>,
    /// By place: what it took in tolls this week.
    pub toll_week: Vec<i64>,
    /// By place: the steps of its own tax share that the house there forgoes, and how much of
    /// their necessities the people got last year, in thousandths.
    pub relief_step: Vec<i8>,
    pub supply_last: Vec<i64>,
    /// By node: the coins above its keep that the house there saves for a work or has promised to
    /// an open one.
    pub set_aside: Vec<i64>,
    /// By node: the type of the farm the house there builds, or -1.
    pub farm: Vec<i32>,
    pub loans: Vec<StateLoan>,
}

impl LocalRule {
    /// Before its first year is over a house counts on a year of its tax at the opening's incomes.
    pub(crate) fn at_start(
        world: &WorldState,
        nodes: &NodeTable,
        config: &SimulationConfig,
    ) -> Self {
        let (nobles, people) = (world.get::<NobleState>(), world.get::<HouseholdState>());
        let nations = nodes.level_count(WorldLevel::Nation) as usize;
        Self {
            income_year: vec![0; nodes.count()],
            income_last: nobles.opening_purses(nodes, people, config, WEEKS_PER_YEAR),
            tax_year: vec![0; nodes.count()],
            tax_last: vec![0; nodes.count()],
            stable_weeks: vec![0; nations],
            short_after_king: vec![0; nations],
            gate_income_year: vec![0; nations],
            gate_income_last: vec![0; nations],
            vote_dir: vec![0; nations],
            placed_sum: vec![0; nodes.count()],
            gifts_year: vec![0; nodes.count()],
            toll_step: vec![0; nodes.count()],
            toll_dir: vec![1; nodes.count()],
            toll_year: vec![0; nodes.count()],
            toll_last: vec![0; nodes.count()],
            toll_week: vec![0; nodes.count()],
            relief_step: vec![0; nodes.count()],
            supply_last: vec![1000; nodes.count()],
            set_aside: vec![0; nodes.count()],
            farm: vec![-1; nodes.count()],
            loans: Vec::new(),
        }
    }

    fn close_year(&mut self) {
        std::mem::swap(&mut self.income_last, &mut self.income_year);
        std::mem::swap(&mut self.tax_last, &mut self.tax_year);
        std::mem::swap(&mut self.gate_income_last, &mut self.gate_income_year);
        std::mem::swap(&mut self.toll_last, &mut self.toll_year);
        for year in [
            &mut self.income_year,
            &mut self.tax_year,
            &mut self.gate_income_year,
            &mut self.toll_year,
            &mut self.placed_sum,
            &mut self.gifts_year,
        ] {
            year.fill(0);
        }
    }

    fn is_sound(&self) -> bool {
        let coins = [
            &self.income_year,
            &self.income_last,
            &self.tax_year,
            &self.tax_last,
            &self.short_after_king,
            &self.gate_income_year,
            &self.gate_income_last,
            &self.placed_sum,
            &self.gifts_year,
            &self.toll_year,
            &self.toll_last,
            &self.toll_week,
            &self.supply_last,
            &self.set_aside,
        ];
        let (nations, nodes) = (self.stable_weeks.len(), self.income_year.len());
        let rows: BTreeSet<_> = self.loans.iter().map(StateLoan::key).collect();
        coins.into_iter().flatten().all(|&coins| coins >= 0)
            && self.stable_weeks.iter().all(|&weeks| weeks >= 0)
            && self.vote_dir.iter().all(|dir| (-1..=1).contains(dir))
            && self.toll_dir.iter().all(|&dir| dir == -1 || dir == 1)
            && self.loans.iter().all(|loan| loan.is_sound(nations, nodes))
            && rows.len() == self.loans.len()
    }

    fn steps_are_sound(&self, rules: &DispositionRules) -> bool {
        let most = toll::most_steps(rules);
        let (tolls, relief) = (-most..=most, 0..=relief::most_steps(rules));
        self.toll_step.iter().all(|step| tolls.contains(step))
            && self.relief_step.iter().all(|step| relief.contains(step))
    }

    /// Whether every noble lends to its own nation; `nation_of` is by node.
    pub(crate) fn lenders_are_sound(&self, nation_of: &[i32]) -> bool {
        self.loans.iter().all(|loan| match loan.lender {
            Account::Noble(house) => nation_of.get(house as usize) == Some(&loan.nation),
            _ => true,
        })
    }
}

impl Component for LocalRule {
    fn key(&self) -> &'static str {
        "agents.local_rule"
    }

    fn version(&self) -> i32 {
        2
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.income_year);
        write_col(w, &self.income_last);
        write_col(w, &self.tax_year);
        write_col(w, &self.tax_last);
        write_col(w, &self.stable_weeks);
        write_col(w, &self.short_after_king);
        write_col(w, &self.gate_income_year);
        write_col(w, &self.gate_income_last);
        write_col(w, &self.vote_dir);
        write_col(w, &self.placed_sum);
        write_col(w, &self.gifts_year);
        write_col(w, &self.toll_step);
        write_col(w, &self.toll_dir);
        write_col(w, &self.toll_year);
        write_col(w, &self.toll_last);
        write_col(w, &self.toll_week);
        write_col(w, &self.relief_step);
        write_col(w, &self.supply_last);
        write_col(w, &self.set_aside);
        write_col(w, &self.farm);
        let _ = w.write_i32(self.loans.len() as i32);
        for loan in &self.loans {
            loan.write(w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.income_year)?;
        read_col(r, &mut self.income_last)?;
        read_col(r, &mut self.tax_year)?;
        read_col(r, &mut self.tax_last)?;
        read_col(r, &mut self.stable_weeks)?;
        read_col(r, &mut self.short_after_king)?;
        read_col(r, &mut self.gate_income_year)?;
        read_col(r, &mut self.gate_income_last)?;
        read_col(r, &mut self.vote_dir)?;
        read_col(r, &mut self.placed_sum)?;
        read_col(r, &mut self.gifts_year)?;
        read_col(r, &mut self.toll_step)?;
        read_col(r, &mut self.toll_dir)?;
        read_col(r, &mut self.toll_year)?;
        read_col(r, &mut self.toll_last)?;
        read_col(r, &mut self.toll_week)?;
        read_col(r, &mut self.relief_step)?;
        read_col(r, &mut self.supply_last)?;
        read_col(r, &mut self.set_aside)?;
        read_col(r, &mut self.farm)?;
        let rows = u32::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
        self.loans = (0..rows)
            .map(|_| StateLoan::read(r))
            .collect::<Result<_, _>>()?;
        self.is_sound().then_some(()).ok_or(IoError::InvalidLength)
    }
}

/// The coins a house holds back: some weeks of last year's income.
pub fn keep(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let income = world.get::<LocalRule>().income_last[house as usize];
    let weeks = config.dispositions.house_keep_weeks;
    (i128::from(income) * i128::from(weeks) / i128::from(WEEKS_PER_YEAR)) as i64
}

/// What a house does not place: its keep, and what it has set aside.
pub(crate) fn held_back(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    keep(world, config, house) + world.get::<LocalRule>().set_aside[house as usize]
}

/// The coins a house can build with.
pub(crate) fn above_keep(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let coins = world.get::<NobleState>().cash[house as usize];
    (coins - keep(world, config, house)).max(0)
}

fn covers_keep(world: &WorldState, config: &SimulationConfig, house: i32) -> bool {
    world.get::<NobleState>().cash[house as usize] >= keep(world, config, house)
}

/// By a place or land in which a road starts: where such roads lead.
pub(crate) type Roads = BTreeMap<i32, BTreeSet<i32>>;

/// Roads and ways over water, no trails; `land_of` a node: what is its neighbour.
pub(crate) fn roads_between(routes: &RouteTable, land_of: impl Fn(i32) -> i32) -> Roads {
    let mut roads = Roads::new();
    for route in (0..routes.from.len()).filter(|&route| !routes.is_trail(route)) {
        let [from, to] = [routes.from[route], routes.to[route]].map(&land_of);
        roads.entry(from).or_default().insert(to);
    }
    roads
}

/// Leaves only the neighbours that somebody rules: no other has a step to look at.
fn keep_ruled(roads: &mut Roads, ruled: &BTreeSet<i32>) {
    let ends = roads.values_mut();
    ends.for_each(|ends| ends.retain(|far| ruled.contains(far)));
}

/// The sum of the steps of those at the other end of the roads of `own`, and how many they are.
fn neighbours(roads: &Roads, own: i32, steps: &[i8]) -> (i64, i64) {
    let ends = roads.get(&own).into_iter().flatten();
    let others = ends.filter(|&&far| far >= 0 && far != own);
    others.fold((0, 0), |(sum, count), &far| {
        (sum + i64::from(steps[far as usize]), count + 1)
    })
}

/// The way from a step to the mean of others, given by their sum and number; 0 without any.
fn toward_mean(own: i8, (sum, count): (i64, i64)) -> i8 {
    (sum - i64::from(own) * count).signum() as i8
}

/// The part of `keep` that has still to last until the next tax, in the year's first week.
pub fn needs(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let left = WEEKS_PER_YEAR - world.get::<SimClock>().week();
    let keep = i128::from(keep(world, config, house));
    (keep * i128::from(left) / i128::from(WEEKS_PER_YEAR)) as i64
}

/// The house that lives on this payment. What only comes back to it is no income: what it sold,
/// lent or had invested.
fn earner(record: &Record) -> Option<i32> {
    let Account::Noble(house) = record.payee else {
        return None;
    };
    let earned = match record.kind {
        kind if is_tax(kind) => true,
        TransferKind::TollPart | TransferKind::Dividend | TransferKind::Interest => true,
        TransferKind::Transfer => {
            matches!(record.payer, Account::Noble(_) | Account::Households(_))
        }
        _ => false,
    };
    earned.then_some(house)
}

fn is_tax(kind: TransferKind) -> bool {
    use TransferKind::{CompanyTax, CompanyTaxDistribution, Tax};
    matches!(kind, Tax | CompanyTax | CompanyTaxDistribution)
}

/// The house whose purse this tax reached.
fn taxer(record: &Record) -> Option<i32> {
    earner(record).filter(|_| is_tax(record.kind))
}

/// By node, for the reviews in the year's first week: the tax of the house there in the year that
/// ends and in the one before. The yearly tax of this week is paid but not yet in the books.
pub(crate) fn tax_years(world: &WorldState) -> Vec<(i64, i64)> {
    let rule = world.get::<LocalRule>();
    let mut year = rule.tax_year.clone();
    let records = world.journal.week_records(world.get::<SimClock>().turn);
    add(&mut year, rows_of(records, taxer));
    year.into_iter()
        .zip(rule.tax_last.iter().copied())
        .collect()
}

/// The nation whose treasury took this as a toll or for a licence.
fn gate(record: &Record) -> Option<i32> {
    use TransferKind::{Fee, RoadToll, ShipperToll};
    match record.payee {
        Account::BankReserve(nation) => {
            matches!(record.kind, ShipperToll | RoadToll | Fee).then_some(nation)
        }
        _ => None,
    }
}

/// The house that gave this to the crown.
fn giver(record: &Record) -> Option<i32> {
    match (record.payer, record.kind) {
        (Account::Noble(house), TransferKind::CrownGrant) => Some(house),
        _ => None,
    }
}

/// What the houses have placed with their state today: loans without their interest, and bonds.
fn placed(world: &WorldState) -> Vec<(i32, i64)> {
    let loans = world.get::<LocalRule>().loans.iter();
    let lent = loans.filter_map(|loan| match loan.lender {
        Account::Noble(house) => Some((house, loan.principal)),
        _ => None,
    });
    let (bonds, nations) = (world.get::<BondTable>(), world.get::<PurseState>());
    let rows = bonds.holder.iter().zip(&bonds.issuer).zip(&bonds.face);
    let held = rows.filter_map(|((&holder, &issuer), &coins)| {
        let house = holder_house(holder)?;
        (issuer == !nations.node_float[house as usize]).then_some((house, coins))
    });
    lent.chain(held).collect()
}

fn rows_of(records: &[Record], row: fn(&Record) -> Option<i32>) -> Vec<(i32, i64)> {
    let rows = records.iter();
    rows.filter_map(|record| Some((row(record)?, record.amount)))
        .collect()
}

fn add(column: &mut [i64], rows: impl IntoIterator<Item = (i32, i64)>) {
    for (row, coins) in rows {
        column[row as usize] += coins;
    }
}

/// Adds the week while the journal still holds it. The year's tax is paid and the review reads the
/// figures of the votes in the first week of the next one. So the year closes in that week: with
/// its income, and without what the votes count.
pub(crate) fn close_week(ctx: &mut SimContext) {
    if ctx.world.try_get::<LocalRule>().is_none() {
        return;
    }
    let clock = ctx.clock();
    let (turn, closes) = (clock.turn, clock.turn > 0 && clock.is_new_year());
    let records = ctx.world.journal.week_records(turn);
    let [earned, taxes, gates, gifts] =
        [earner, taxer, gate, giver].map(|row| rows_of(records, row));
    let placed = placed(&ctx.world);
    // The people start to count anew before the houses review the year.
    let year_ends = (turn + 1) % WEEKS_PER_YEAR == 0;
    let supply = year_ends.then(|| relief::supply(ctx.world.get::<HouseholdState>()));
    let nodes = ctx.services.get::<NodeTable>();
    let rule = ctx.world.get_mut::<LocalRule>();
    if let Some(supply) = supply {
        rule.supply_last = supply;
    }
    let tolls = toll::by_region(nodes, &rule.toll_week);
    add(&mut rule.income_year, earned);
    add(&mut rule.tax_year, taxes);
    if closes {
        rule.close_year();
    }
    add(&mut rule.gate_income_year, gates);
    add(&mut rule.gifts_year, gifts);
    add(&mut rule.placed_sum, placed);
    add(&mut rule.toll_year, tolls);
    rule.toll_week.fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{transfer, Account, TransferKind};
    use crate::SimClock;
    use TransferKind::*;

    const HOUSE: Account = Account::Noble(0);

    /// Closes week `turn`, in which each of these reached the house.
    fn week(ctx: &mut SimContext, turn: i32, paid: &[(Account, i64, TransferKind)]) {
        ctx.world.get_mut::<SimClock>().turn = turn;
        for &(payer, coins, kind) in paid {
            transfer(&mut ctx.world, Account::Genesis, payer, coins, Seeding);
            assert_eq!(transfer(&mut ctx.world, payer, HOUSE, coins, kind), coins);
        }
        close_week(ctx);
    }

    /// Each column holds a value of its own, so one left out or swapped is seen.
    #[test]
    fn every_column_is_saved_under_one_version() {
        let coins = |first: i64| vec![first, first + 100];
        let rule = LocalRule {
            income_year: coins(1),
            income_last: coins(2),
            tax_year: coins(3),
            tax_last: coins(4),
            stable_weeks: vec![5],
            short_after_king: vec![6],
            gate_income_year: vec![7],
            gate_income_last: vec![8],
            vote_dir: vec![-1],
            placed_sum: coins(9),
            gifts_year: coins(10),
            toll_step: vec![2, -2],
            toll_dir: vec![1, -1],
            toll_year: coins(11),
            toll_last: coins(12),
            toll_week: coins(13),
            relief_step: vec![0, 1],
            supply_last: coins(14),
            set_aside: coins(15),
            farm: vec![-1, 3],
            loans: vec![StateLoan {
                nation: 0,
                lender: Account::Noble(1),
                principal: 16,
                interest: 17,
                bears_interest: true,
                asked: false,
            }],
        };
        let mut save = DotNetWriter::new(Vec::new());
        rule.write(&mut save);
        let bytes = save.into_inner();
        let mut loaded = LocalRule {
            loans: Vec::new(),
            ..rule.clone()
        };
        loaded.close_year();
        assert_ne!(loaded, rule);
        let mut save = DotNetReader::new(&bytes);
        loaded.read(&mut save, rule.version()).expect("a save");
        assert_eq!(loaded, rule);
        assert_eq!(rule.version(), 2);
        assert!(!rule.reads_version(1), "without the columns of tax");
    }

    fn books(ctx: &SimContext) -> (i64, i64) {
        let rule = ctx.world.get::<LocalRule>();
        (rule.income_year[0], rule.income_last[0])
    }

    #[test]
    fn arrears_count_as_income_of_the_lord() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        week(ctx, 1, &[(Account::Group(0), 23, CompanyTax)]);
        assert_eq!(books(ctx).0, 23);
    }

    #[test]
    fn a_house_lives_on_its_tax_aid_and_capital() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<LocalRule>().income_last[0] = 9;
        let (people, state) = (Account::Households(0), Account::BankReserve(0));
        week(
            ctx,
            1,
            &[
                (people, 1, Tax),
                (state, 20, CompanyTaxDistribution),
                (people, 300, Transfer),
                (Account::Noble(1), 4_000, Transfer),
                (Account::Group(0), 50_000, Dividend),
                (state, 600_000, Interest),
                (state, 7_000_000, TollPart),
            ],
        );
        assert_eq!(books(ctx), (7_654_321, 9));
        week(
            ctx,
            2,
            &[
                (people, 1, Purchase),
                (state, 1, BondRedeem),
                (state, 1, Repay),
                (state, 1, CrownLoan),
                (state, 1, Transfer),
                (Account::Group(0), 1, Withdraw),
                (Account::Noble(1), 1, BondSale),
            ],
        );
        assert_eq!(books(ctx), (7_654_321, 9), "its own coins coming back");
    }

    #[test]
    fn the_first_week_belongs_to_the_year_before() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<LocalRule>().income_last[0] = 9;
        let tax = |coins| [(Account::Households(0), coins, Tax)];
        week(ctx, 0, &tax(5));
        assert_eq!(books(ctx), (5, 9), "no year ended before the start");
        week(ctx, 51, &tax(70));
        assert_eq!(books(ctx), (75, 9));
        week(ctx, 52, &tax(1_000));
        assert_eq!(books(ctx), (0, 1_075));
        week(ctx, 53, &tax(3));
        assert_eq!(books(ctx), (3, 1_075));
    }
}
