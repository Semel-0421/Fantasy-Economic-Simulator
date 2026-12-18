//! Candidate surveys read the same world. Only reservations cross pick boundaries.
use super::*;
use crate::probe::Counter;

pub(super) enum Candidate {
    Entrant(i32),
    Company(i32, Vec<i32>),
}

#[derive(Default)]
pub(super) struct Reads {
    pub(super) purchases: Vec<usize>,
    pub(super) sales: Vec<usize>,
    pub(super) freight: Vec<LoadKey>,
}

impl Reads {
    fn stale(&self, before: &RoleReservations, now: &RoleReservations) -> bool {
        // Temporary group reservations can leave zero entries behind.
        let amount = |map: &BTreeMap<usize, i64>, key| map.get(&key).copied().unwrap_or(0);
        self.purchases
            .iter()
            .any(|&k| amount(&before.purchases, k) != amount(&now.purchases, k))
            || self
                .sales
                .iter()
                .any(|&k| amount(&before.sales, k) != amount(&now.sales, k))
            || self.freight.iter().any(|k| {
                before.used_loads.contains(k) != now.used_loads.contains(k)
                    || before.shipper_cash.get(&k.0).copied().unwrap_or(0)
                        != now.shipper_cash.get(&k.0).copied().unwrap_or(0)
            })
    }
}

enum Survey {
    Entrant(RowOpportunity),
    Company(QuarterlyRoleForecasts, Vec<Trade>, Vec<Freight>),
}

impl Candidate {
    fn survey(&self, market: &mut Opportunities<'_>) -> Survey {
        match self {
            Self::Entrant(row) => Survey::Entrant(market.for_row(*row, None, 0)),
            Self::Company(group, rows) => {
                let ctx = market.ctx;
                let rate = company_rate(ctx, *group, ctx.turn());
                let cash = group_working_cash(ctx, *group);
                // Keep each company's internal row order, shared cash and temporary
                // reservations. Both trials undo their reservations before returning.
                let (trading_company, trades) = market.group_trade(*group, rows, cash, rate);
                let (carrier, trips) = market.group_freight(*group, rows, cash, rate);
                Survey::Company(
                    QuarterlyRoleForecasts {
                        trading_company,
                        carrier,
                    },
                    trades,
                    trips,
                )
            }
        }
    }

    fn pick(
        &self,
        market: &mut Opportunities<'_>,
        survey: Survey,
    ) -> Option<QuarterlyRoleCandidate> {
        let ctx = market.ctx;
        let (row, forecasts, formation) = match (self, survey) {
            (Self::Entrant(row), Survey::Entrant(opportunity)) => {
                let forecasts = opportunity.forecast();
                let role = forecasts.choose(ctx, &[*row], None)?;
                let working_cash = opportunity.retain_and_allocate(market, role);
                (
                    *row,
                    forecasts,
                    Some(Formation::SelfBuyout { working_cash }),
                )
            }
            (Self::Company(group, rows), Survey::Company(forecasts, trades, trips)) => {
                // Mirror even the zero entries left by the original group trials.
                for trade in &trades {
                    market
                        .reservations
                        .purchases
                        .entry(trade.source)
                        .or_default();
                    market
                        .reservations
                        .sales
                        .entry(trade.destination)
                        .or_default();
                }
                for trip in &trips {
                    market
                        .reservations
                        .shipper_cash
                        .entry(trip.load.0)
                        .or_default();
                }
                match forecasts.choose(ctx, rows, Some(*group))? {
                    SpecialistRole::TradingCompany => {
                        for trade in &trades {
                            market.reserve_trade(trade, 1);
                        }
                    }
                    SpecialistRole::Carrier => {
                        for trip in &trips {
                            market.reserve_freight(trip);
                        }
                    }
                }
                (rows[0], forecasts, None)
            }
            _ => unreachable!("survey order matches candidate order"),
        };
        Some(QuarterlyRoleCandidate {
            turn: ctx.turn(),
            row,
            forecasts,
            formation,
        })
    }
}

impl<'a> Opportunities<'a> {
    fn fork(&self) -> Self {
        Self {
            ctx: self.ctx,
            carriage: self.carriage.fork(),
            retail: BTreeMap::new(),
            owned_stock: BTreeMap::new(),
            loads: self.loads.clone(),
            reservations: self.reservations.clone(),
            reads: None,
        }
    }
}

pub(super) fn candidates(
    market: &mut Opportunities<'_>,
    items: &[Candidate],
) -> Vec<QuarterlyRoleCandidate> {
    let ctx = market.ctx;
    let probe = ctx.world.probe();
    let pool = &ctx.services.fork_join;
    let workers = pool.workers_for(items.len());
    if workers == 1 {
        probe.count(Counter::OpeningCandidatesFallback, items.len() as u64);
        return probe.time("open_quarter/candidates/serial_wall", || {
            items
                .iter()
                .filter_map(|item| {
                    let survey = item.survey(market);
                    item.pick(market, survey)
                })
                .collect()
        });
    }
    probe.count(Counter::OpeningCandidatesParallel, items.len() as u64);
    let surveys = probe.time("open_quarter/candidates/survey_wall", || {
        let mut scratch: Vec<_> = (0..workers).map(|_| market.fork()).collect();
        let chunk = (items.len() / (workers * 8)).max(1);
        pool.map(probe, items, chunk, &mut scratch, |worker, _, item| {
            worker.reads = Some(Reads::default());
            let survey = item.survey(worker);
            (worker.reads.take().unwrap(), survey)
        })
    });
    probe.time("open_quarter/candidates/apply_wall", || {
        let before = market.reservations.clone();
        items
            .iter()
            .zip(surveys)
            .filter_map(|(item, (reads, survey))| {
                let current = if reads.stale(&before, &market.reservations) {
                    probe.count(Counter::OpeningCandidatesResurvey, 1);
                    item.survey(market)
                } else {
                    survey
                };
                item.pick(market, current)
            })
            .collect()
    })
}

#[cfg(feature = "testing")]
pub(super) fn check(actual: &[QuarterlyRoleCandidate], expected: &[QuarterlyRoleCandidate]) {
    let role = |r: RoleForecast| {
        let e = r.economics;
        (
            e.revenue.raw(),
            e.purchase_cost.raw(),
            e.operating_costs.raw(),
            e.purchase_borrowing,
            e.incremental_interest.raw(),
            r.rate_permille,
            r.loss_risk.raw(),
        )
    };
    let cash = |c: &QuarterlyRoleCandidate| match c.formation {
        Some(Formation::SelfBuyout { working_cash }) => Some(working_cash),
        None => None,
        _ => unreachable!(),
    };
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!((a.turn, a.row, cash(a)), (b.turn, b.row, cash(b)));
        let (a, b) = (&a.forecasts, &b.forecasts);
        assert_eq!(a.trading_company.map(role), b.trading_company.map(role));
        let carrier = |c: &CarrierRoleForecast| {
            let trips = c
                .trips
                .iter()
                .map(|t| (t.row, t.travel_weeks, t.route_cost))
                .collect::<Vec<_>>();
            (role(c.base), trips)
        };
        assert_eq!(
            a.carrier.as_ref().map(carrier),
            b.carrier.as_ref().map(carrier)
        );
    }
}

#[cfg(feature = "testing")]
pub(super) fn serial(
    ctx: &SimContext,
    entrants: bool,
    supplied: &BTreeSet<(i32, i32)>,
    reservations: &mut RoleReservations,
) -> Vec<QuarterlyRoleCandidate> {
    let Some(agents) = ctx.world.try_get::<AgentTable>() else {
        return Vec::new();
    };
    let groups = ctx.world.get::<GroupTable>();
    let mut market = Opportunities::new(ctx, [], std::mem::take(reservations));
    live_loads(&mut market, None);
    let mut by_group = BTreeMap::<i32, Vec<i32>>::new();
    let travelling_groups: BTreeSet<_> = agents
        .group
        .iter()
        .enumerate()
        .filter_map(|(row, &group)| {
            (agents.destination[row] >= 0 || agents.node[row] != agents.home[row]).then_some(group)
        })
        .collect();
    let mut result = Vec::new();
    for row in 0..agents.count() as i32 {
        if !eligible_row(ctx, row) {
            continue;
        }
        let owner = agents.group[row as usize];
        if groups.blocks_new_business(owner) || groups.is_player.get(owner as usize) != Some(&0) {
            continue;
        }
        match (entrants, groups.kind.get(owner as usize)) {
            (false, Some(&(KIND_CARRIER | KIND_TRADING_COMPANY))) => {
                by_group.entry(owner).or_default().push(row);
            }
            (true, Some(&kind))
                if !matches!(kind, KIND_CARRIER | KIND_TRADING_COMPANY)
                    && payroll_employer(&ctx.world, row).is_none()
                    && !supplied.contains(&(owner, row)) =>
            {
                let opportunity = market.for_row(row, None, 0);
                let forecast = opportunity.forecast();
                if let Some(role) = forecast.choose(ctx, &[row], None) {
                    let working_cash = opportunity.retain_and_allocate(&mut market, role);
                    result.push(QuarterlyRoleCandidate {
                        turn: ctx.turn(),
                        row,
                        forecasts: forecast,
                        formation: Some(Formation::SelfBuyout { working_cash }),
                    });
                }
            }
            _ => {}
        }
    }
    for (group, rows) in by_group {
        if supplied
            .range((group, i32::MIN)..=(group, i32::MAX))
            .next()
            .is_some()
        {
            continue;
        }
        if travelling_groups.contains(&group) {
            continue;
        }
        if let Some(candidate) = market.for_group(group, &rows) {
            result.push(candidate);
        }
    }
    *reservations = market.reservations;
    result
}
pub(super) fn loads(market: &mut Opportunities<'_>) {
    let ctx = market.ctx;
    let store = ctx.world.get::<MarketStore>();
    let pool = &ctx.services.fork_join;
    let probe = ctx.world.probe();
    const STEP: usize = 4096;
    let len = store.cell_good.len();
    let workers = pool.workers_for(len.div_ceil(STEP));
    if workers == 1 {
        live_loads(market, None);
        return;
    }
    let mut scratch: Vec<_> = (0..workers).map(|_| market.fork()).collect();
    let pieces = pool.map_ranges_with(probe, 0..len, STEP, &mut scratch, |worker, range| {
        scan_loads(worker, None, store.titled_lots_in(range));
        std::mem::take(&mut worker.loads)
    });
    for piece in pieces {
        for (origin, loads) in piece {
            market.loads.entry(origin).or_default().extend(loads);
        }
    }
    #[cfg(feature = "testing")]
    {
        let mut reference = Opportunities::new(ctx, [], RoleReservations::default());
        live_loads(&mut reference, None);
        assert_eq!(market.loads, reference.loads);
    }
}
