//! Read-only company work after a possible HQ or row-home change.
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct OperatingRow {
    pub row: i32,
    pub home: i32,
    pub cash: i64,
    pub projected_home: bool,
}

/// Share the ordinary quarterly inputs between the stay and move comparisons.
pub(crate) struct RelocationOpportunities<'a> {
    market: Opportunities<'a>,
    group: i32,
    role: u8,
}

impl<'a> RelocationOpportunities<'a> {
    pub(crate) fn new(ctx: &'a SimContext, group: i32, homes: BTreeSet<i32>) -> Self {
        let role = ctx.world.get::<GroupTable>().kind[group as usize];
        let mut market = Opportunities::new(ctx, [], RoleReservations::default());
        if role == KIND_CARRIER {
            live_loads(&mut market, Some(&homes));
        }
        Self {
            market,
            group,
            role,
        }
    }

    /// Fund each alternative once. Rows share the budget, market room, stock
    /// and available freight in their stable ID order, just as in a role review.
    pub(crate) fn quarter(
        &mut self,
        headquarters: i32,
        balance: i64,
        rows: impl IntoIterator<Item = OperatingRow>,
    ) -> ProfitForecast {
        let ctx = self.market.ctx;
        let group = self.group;
        let nodes = ctx.services.get::<NodeTable>();
        let currency = node_currency(nodes, headquarters);
        let mut group_cash = group_working_cash_at(ctx, group, headquarters, balance);
        let mut sum = empty_forecast(0);
        for OperatingRow {
            row,
            home,
            cash,
            projected_home,
        } in rows
        {
            let position = RolePosition {
                home,
                headquarters,
                projected_home,
            };
            let working = cash.saturating_sub(reserved_debt(ctx, row));
            let funds = if node_currency(nodes, home) == currency {
                group_cash
            } else {
                0
            };
            let cash = working.saturating_add(funds);
            let Some((forecast, needed)) = self.reserve_row(row, position, cash) else {
                continue;
            };
            group_cash -= needed.saturating_sub(working).max(0);
            add_forecast(&mut sum, forecast);
        }
        self.market.reservations = RoleReservations::default();
        sum.economics
    }

    fn reserve_row(
        &mut self,
        row: i32,
        position: RolePosition,
        cash: i64,
    ) -> Option<(RoleForecast, i64)> {
        let market = &mut self.market;
        let company = Some(self.group);
        match self.role {
            KIND_TRADING_COMPANY => {
                let buyer = TradeBuyer {
                    row,
                    company,
                    cash,
                    rate: 0,
                    position: Some(position),
                };
                let trade = market.best_trade(position.home, buyer)?;
                market.reserve_trade(&trade, 1);
                Some((trade.forecast, trade.working))
            }
            KIND_CARRIER => {
                let freight =
                    market.best_freight(row, position.home, company, cash, 0, Some(position))?;
                let forecast =
                    freight
                        .forecast
                        .priced_at(market.ctx, row, position, freight.utilisation)?;
                market.reserve_freight(&freight);
                Some((forecast, freight.working))
            }
            _ => None,
        }
    }
}
