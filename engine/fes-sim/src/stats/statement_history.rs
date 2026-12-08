//! Completed group statements and the preceding release while the newest is embargoed.
//! Runtime founders record their opening balances when capitalization is complete.
//! A loaded pre-statement save likewise starts collecting at the next close.
use super::aggregate::{GroupFlows, QuarterStats};
use super::disclosure::{
    balance_sheets, balance_sheets_at, disclosure_eligibility, statement_from_balance, Statement,
};
use crate::agents::GroupTable;
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::world::NodeTable;
use crate::SimContext;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupStatements {
    pub(super) rows: Vec<GroupHistory>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct GroupHistory {
    pub opening: Option<Statement>,
    pub opening_public: bool,
    pub default_pending: bool,
    pub last_default: Option<Statement>,
    pub quarters: Vec<Filing>,
    pub years: Vec<Filing>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Filing {
    pub statement: Statement,
    pub public: bool,
}

fn end_week(s: &Statement) -> i64 {
    (i64::from(s.year) - 1) * i64::from(WEEKS_PER_YEAR)
        + i64::from(if s.quarter == 0 {
            WEEKS_PER_YEAR
        } else {
            i32::from(s.quarter) * WEEKS_PER_QUARTER
        })
}

fn valid_filings(rows: &[Filing], annual: bool) -> bool {
    rows.iter().all(|f| {
        let s = &f.statement;
        s.year > 0
            && if annual {
                s.quarter == 0
            } else {
                (1..=4).contains(&s.quarter)
            }
    }) && rows
        .windows(2)
        .all(|p| end_week(&p[0].statement) < end_week(&p[1].statement))
}

impl GroupStatements {
    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        self.rows.truncate(len);
    }

    /// New families hold only their paid-in local cash until their first transaction.
    pub(crate) fn record_founding(&mut self, group: usize, stake: i64, kind: super::TransferKind) {
        let balance = super::disclosure::Balance {
            cash: stake,
            inputs: Some(0),
            ventures: Some(0),
            facilities: Some(0),
            ..Default::default()
        };
        self.insert_opening(group, balance, stake, kind, false);
    }

    fn insert_opening(
        &mut self,
        group: usize,
        mut balance: super::disclosure::Balance,
        stake: i64,
        kind: super::TransferKind,
        public: bool,
    ) {
        if self.rows.len() <= group {
            self.rows.resize_with(group + 1, GroupHistory::default);
        }
        let row = &mut self.rows[group];
        if row.opening.is_some() {
            return;
        }
        balance.equity = balance.net_assets();
        let mut statement = Statement {
            balance,
            ..Default::default()
        };
        if stake > 0 {
            statement.income.cash_received.insert(kind, stake);
            statement.cash_flow.financing = stake;
        }
        row.opening = Some(statement);
        row.opening_public = public;
    }

    fn lookup(
        &self,
        group: usize,
        annual: bool,
        completed: i32,
        lag: u32,
        public: bool,
    ) -> Option<&Statement> {
        let row = self.rows.get(group)?;
        let filings = if annual { &row.years } else { &row.quarters };
        filings
            .iter()
            .rev()
            .find(|f| {
                (!public || f.public)
                    && end_week(&f.statement) + i64::from(lag) <= i64::from(completed)
            })
            .map(|f| &f.statement)
            .or_else(|| {
                (!public || row.opening_public)
                    .then_some(row.opening.as_ref())
                    .flatten()
            })
    }

    /// The latest released statement for an entitled reader, or its opening balance.
    pub fn latest(
        &self,
        group: usize,
        annual: bool,
        completed: i32,
        lag: u32,
    ) -> Option<&Statement> {
        self.lookup(group, annual, completed, lag, false)
    }

    /// The latest qualifying public filing. Eligibility is captured at period close.
    pub fn latest_public(
        &self,
        group: usize,
        annual: bool,
        completed: i32,
        lag: u32,
    ) -> Option<&Statement> {
        self.lookup(group, annual, completed, lag, true)
    }

    /// The retained final quarter of the most recent bond default, after publication lag.
    pub fn last_default(&self, group: usize, completed: i32, lag: u32) -> Option<&Statement> {
        self.rows
            .get(group)?
            .last_default
            .as_ref()
            .filter(|s| end_week(s) + i64::from(lag) <= i64::from(completed))
    }
    pub(crate) fn record_default(&mut self, group: usize) {
        if self.rows.len() <= group {
            self.rows.resize_with(group + 1, GroupHistory::default);
        }
        self.rows[group].default_pending = true;
    }
    pub(super) fn valid_for(&self, groups: usize) -> bool {
        self.rows.len() <= groups
            && self.rows.iter().all(|r| {
                r.opening
                    .as_ref()
                    .is_none_or(|s| s.year == 0 && s.quarter == 0)
                    && r.last_default
                        .as_ref()
                        .is_none_or(|s| s.year > 0 && (1..=4).contains(&s.quarter))
                    && valid_filings(&r.quarters, false)
                    && valid_filings(&r.years, true)
            })
    }
}

/// Player access requires contact with a filing group. Owners see their own true statements.
pub fn visible_statement(ctx: &SimContext, group: usize, annual: bool) -> Option<&Statement> {
    if !super::disclosure::can_see_group(ctx, group) {
        return None;
    }
    statement_for_contact(ctx, group, annual)
}

/// The caller has established contact with this group.
pub(crate) fn statement_for_contact(
    ctx: &SimContext,
    group: usize,
    annual: bool,
) -> Option<&Statement> {
    let owner = ctx.world.get::<GroupTable>().is_player[group] != 0;
    ctx.world.group_statements.lookup(
        group,
        annual,
        ctx.turn(),
        ctx.services.database.config.statistics_publish_lag_weeks,
        !owner,
    )
}

pub(crate) fn record_company_founding(ctx: &mut SimContext, group: usize, stake: i64) {
    let balance = balance_sheets(ctx).swap_remove(group);
    let public = super::disclosure::must_disclose(&ctx.world, group);
    ctx.world.group_statements.insert_opening(
        group,
        balance,
        stake,
        super::TransferKind::ShareIssue,
        public,
    );
}

pub(crate) fn initialize(ctx: &mut SimContext) {
    if ctx
        .world
        .try_get::<crate::agents::FacilityTable>()
        .is_some()
    {
        ctx.world.facility_basis = super::facility_basis::FacilityBasis::seed(ctx);
    }
    let Some(groups) = ctx.world.try_get::<GroupTable>() else {
        return;
    };
    let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
        return;
    };
    let mut period = QuarterStats {
        by_group: vec![GroupFlows::default(); groups.count()],
        ..Default::default()
    };
    super::aggregate::opening_flows(&ctx.world, nodes, &mut period);
    let eligibility = disclosure_eligibility(&ctx.world);
    ctx.world.group_statements.rows = balance_sheets(ctx)
        .into_iter()
        .enumerate()
        .map(|(group, balance)| GroupHistory {
            opening: Some(statement_from_balance(
                ctx, group, &period, None, None, balance,
            )),
            opening_public: eligibility[group],
            ..Default::default()
        })
        .collect();
}

fn append(ctx: &SimContext, rows: &mut Vec<Filing>, statement: Statement, public: bool) {
    let released = i64::from(ctx.turn()) + 1
        - i64::from(ctx.services.database.config.statistics_publish_lag_weeks);
    let last = rows
        .iter()
        .rposition(|f| end_week(&f.statement) <= released);
    let last_public = rows
        .iter()
        .rposition(|f| f.public && end_week(&f.statement) <= released);
    let mut index = 0;
    rows.retain(|f| {
        let keep =
            Some(index) == last || Some(index) == last_public || end_week(&f.statement) > released;
        index += 1;
        keep
    });
    rows.push(Filing { statement, public });
}

pub(super) fn close(ctx: &mut SimContext, sales: &[i64]) {
    let mut statements = std::mem::take(&mut ctx.world.group_statements);
    statements
        .rows
        .resize_with(sales.len(), GroupHistory::default);
    let q = ctx.world.stats_history.quarters.back().unwrap();
    let eligibility = disclosure_eligibility(&ctx.world);
    for (group, (balance, row)) in balance_sheets_at(ctx, ctx.turn() + 1)
        .into_iter()
        .zip(&mut statements.rows)
        .enumerate()
    {
        let public = eligibility[group] || row.default_pending;
        let quarter = statement_from_balance(
            ctx,
            group,
            q,
            row.quarters.last().map(|f| &f.statement),
            Some(sales[group]),
            balance.clone(),
        );
        if row.default_pending {
            row.last_default = Some(quarter.clone());
            row.default_pending = false;
        }
        append(ctx, &mut row.quarters, quarter, public);
        if q.quarter == 4 {
            let year = statement_from_balance(
                ctx,
                group,
                ctx.world.stats_history.yearly.back().unwrap(),
                row.years.last().map(|f| &f.statement),
                None,
                balance,
            );
            append(ctx, &mut row.years, year, public);
        }
    }
    ctx.world.group_statements = statements;
}

#[cfg(test)]
mod tests {
    use crate::stats::journal_tests::fixture;

    #[test]
    fn preview_preserves_observed_facility_costs() {
        use crate::commands::{Command, CommandResult};
        use crate::SimContext;
        #[derive(Debug)]
        struct WriteBasis;
        impl Command for WriteBasis {
            fn validate(&self, _: &SimContext) -> CommandResult {
                CommandResult::Ok
            }
            fn apply(&self, ctx: &mut SimContext) {
                ctx.world.facility_basis.add(0, ctx.turn(), 100);
            }
        }
        let mut sim = fixture();
        let expected = sim.world().facility_basis.clone();
        assert!(expected.vintages.contains_key(&0));
        sim.preview_queued(&WriteBasis);
        assert_eq!(sim.world().facility_basis, expected);
    }

    #[test]
    fn opening_and_lagged_quarter_survive_save() {
        let mut sim = fixture();
        let opening = sim
            .world()
            .group_statements
            .latest(0, false, 0, 2)
            .unwrap()
            .clone();
        assert_eq!((opening.year, opening.quarter), (0, 0));
        for _ in 0..13 {
            sim.step().unwrap();
        }
        let history = &sim.world().group_statements;
        assert_eq!(history.latest(0, false, 14, 2), Some(&opening));
        assert_eq!(history.latest(0, false, 15, 2).unwrap().quarter, 1);
        let saved = crate::stats::save_section(sim.world());
        let raw = fes_save::RawSection {
            key: saved.key,
            version: saved.version,
            bytes: saved.bytes.as_slice(),
        };
        let expected_basis = sim.world().facility_basis.clone();
        assert!(!expected_basis.vintages.is_empty());
        sim.context_mut().world.facility_basis = Default::default();
        let expected = sim.world().group_statements.clone();
        sim.context_mut().world.group_statements = Default::default();
        crate::stats::load_section(&mut sim.context_mut().world, &raw).unwrap();
        assert_eq!(expected, sim.world().group_statements);
        assert_eq!(expected_basis, sim.world().facility_basis);
    }

    #[test]
    fn redeemed_debt_keeps_its_previous_public_filing() {
        use crate::agents::{BondTable, GroupTable};
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let group = ctx.world.get_mut::<GroupTable>().add(0, 0, 0, 100, false) as usize;
        ctx.world.get_mut::<BondTable>().add(
            group as i32,
            crate::agents::credit_system::BOND_PLAYER_HOLDER,
            10,
        );
        ctx.world.get_mut::<crate::SimClock>().turn = 12;
        super::super::aggregate::finish_turn(ctx);
        let debt = ctx.world.get_mut::<BondTable>();
        debt.remove_row_swap_back(debt.count() - 1);
        for turn in [25, 38, 51] {
            ctx.world.get_mut::<crate::SimClock>().turn = turn;
            super::super::aggregate::finish_turn(ctx);
        }
        let published = ctx
            .world
            .group_statements
            .latest_public(
                group,
                false,
                ctx.turn(),
                ctx.services.database.config.statistics_publish_lag_weeks,
            )
            .unwrap();
        assert_eq!((published.year, published.quarter), (1, 1));
    }

    #[test]
    fn bankrupt_group_keeps_final_statement_and_seizure_is_recorded() {
        use crate::agents::GroupTable;
        use crate::stats::{transfer, Account, TransferKind};
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let node = ctx.world.get::<GroupTable>().node[0];
        assert_eq!(
            transfer(
                &mut ctx.world,
                Account::Households(node),
                Account::Group(0),
                72,
                TransferKind::Transfer
            ),
            72
        );
        transfer(
            &mut ctx.world,
            Account::Group(0),
            Account::Households(node),
            72,
            TransferKind::Seizure,
        );
        ctx.world.group_statements.record_default(0);
        ctx.world.get_mut::<crate::SimClock>().turn = 12;
        super::super::aggregate::finish_turn(ctx);
        let history = &ctx.world.group_statements;
        assert!(history.last_default(0, 14, 2).is_none());
        let last = history.last_default(0, 15, 2).unwrap().clone();
        assert_eq!(last.income.cash_paid.get(&TransferKind::Seizure), Some(&72));
        assert_eq!(history.latest_public(0, false, 15, 2), Some(&last));
        for turn in [25, 38, 51] {
            ctx.world.get_mut::<crate::SimClock>().turn = turn;
            super::super::aggregate::finish_turn(ctx);
        }
        assert_eq!(
            ctx.world.group_statements.last_default(0, 54, 2),
            Some(&last)
        );
        assert_eq!(
            ctx.world
                .group_statements
                .latest(0, true, 54, 2)
                .unwrap()
                .year,
            1
        );
    }
}
