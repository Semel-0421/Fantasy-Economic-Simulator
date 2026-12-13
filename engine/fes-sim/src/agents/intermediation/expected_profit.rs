//! Shared economic forecasts. All inputs in a comparison use the same currency
//! and horizon. Forecasts do not post transactions or create tax accruals.

use super::tax::TaxAmount;
use fes_core::Fx;

/// A venture's stand-alone earnings and deductible costs. Include a projected
/// loss of sales from spoilage only once, in revenue or in costs.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfitForecast {
    pub revenue: TaxAmount,
    pub purchase_cost: TaxAmount,
    /// Retail luxury tax for wholesale resale, freight, storage and other
    /// deductible operating costs. A foregone return is separate.
    pub operating_costs: TaxAmount,
    pub purchase_borrowing: i64,
    pub incremental_interest: TaxAmount,
}

/// An expected gain in Q16 coins multiplied by 1,000. The extra precision
/// preserves fractional tax without rounding to the cash settlement unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExpectedProfit(i128);

impl ExpectedProfit {
    pub const ZERO: Self = Self(0);

    pub(crate) fn net_of(self, baseline: Self) -> Self {
        Self(self.0 - baseline.0)
    }
}

/// A retail intake forecast in the stock owner's currency.
#[derive(Clone, Copy)]
pub(crate) struct RetailDelivery {
    pub market: i32,
    pub weeks: i32,
    pub surviving_share: i128,
    pub freight: TaxAmount,
}

/// Apply the company's announced rate at the forecast's taxable date. Use
/// rate zero for an actor outside company tax. First call this with a zero
/// alternative for each feasible competing use of the same own cash. Then
/// compare the venture against the best after-tax result, including idle cash.
pub fn expected_profit(
    venture: ProfitForecast,
    company_rate_permille: i32,
    alternative_after_tax: ExpectedProfit,
) -> ExpectedProfit {
    assert_eq!(venture.purchase_borrowing, 0);
    assert_eq!(venture.incremental_interest, TaxAmount::default());
    assert!((0..=1_000).contains(&company_rate_permille));
    let taxable_profit = venture.revenue.raw()
        - venture.purchase_cost.raw()
        - venture.operating_costs.raw()
        - venture.incremental_interest.raw();
    let tax = taxable_profit.max(0) * i128::from(company_rate_permille);
    ExpectedProfit(taxable_profit * 1_000 - tax - alternative_after_tax.0.max(0))
}

pub(crate) struct WholesaleMargin {
    pub revenue: TaxAmount,
    pub operating_costs: TaxAmount,
    pub rate_permille: i32,
}

/// The caller screens access and other feasibility requirements before quoting.
pub(crate) struct FeasibleAlternative {
    pub forecast: ProfitForecast,
    pub own_cash: i64,
    pub rate_permille: i32,
    pub sale_weeks: i32,
}

/// Highest profitable whole-coin bid using only the buyer's own cash.
pub(crate) fn marginal_bid(
    margin: WholesaleMargin,
    cash: i64,
    sale_weeks: i32,
    alternatives: &[FeasibleAlternative],
) -> i64 {
    let mut lower = 0;
    let mut upper = cash.max(0);
    // As the bid rises, the wholesale return falls and the set of eligible
    // alternatives can only grow. Zero represents the absence of a bid.
    while lower < upper {
        let bid = upper - (upper - lower) / 2;
        let alternative_after_tax = alternatives
            .iter()
            .filter(|alternative| {
                alternative.own_cash <= bid && alternative.sale_weeks <= sale_weeks
            })
            .map(|alternative| {
                expected_profit(
                    alternative.forecast,
                    alternative.rate_permille,
                    ExpectedProfit::ZERO,
                )
            })
            .max()
            .unwrap_or_default()
            .max(ExpectedProfit::ZERO);
        let forecast = ProfitForecast {
            revenue: margin.revenue,
            purchase_cost: TaxAmount::from_coins(bid),
            operating_costs: margin.operating_costs,
            ..ProfitForecast::default()
        };
        if expected_profit(forecast, margin.rate_permille, alternative_after_tax)
            > ExpectedProfit::ZERO
        {
            lower = bid;
        } else {
            upper = bid - 1;
        }
    }
    lower
}

/// Detailed mode uses the encounter chance at the quoted cargo value.
/// Aggregate mode uses the combined expected loss on the route.
#[derive(Clone, Copy, Debug)]
pub enum FreightRisk {
    Detailed {
        encounter_chance: Fx,
        cargo_loss_share: Fx,
    },
    Aggregate {
        route_loss: Fx,
    },
}

/// Expected earnings on the original freight quote, before operating costs.
pub fn freight_revenue(whole_coin_quote: i64, risk: FreightRisk) -> TaxAmount {
    let loss = match risk {
        FreightRisk::Detailed {
            encounter_chance,
            cargo_loss_share,
        } => Fx::from_raw((encounter_chance * cargo_loss_share).raw() / 2),
        FreightRisk::Aggregate { route_loss } => route_loss,
    };
    let delivered = (Fx::ONE - loss).clamp(Fx::ZERO, Fx::ONE);
    TaxAmount::from_raw(i128::from(whole_coin_quote) * i128::from(delivered.raw()))
}

/// Route costs and fault exposure in the principal's currency. Fault weeks
/// exclude raids and time waiting for a valid intake to accept goods.
pub(crate) struct FreightForecast {
    pub risk: FreightRisk,
    pub costs: TaxAmount,
    pub fault_damages: TaxAmount,
    pub fault_weeks: i32,
    pub weekly_penalty_permille: i32,
    pub receipt_fee: Fx,
    pub tax_permille: i32,
}

impl FreightForecast {
    pub(crate) fn profit_at(&self, freight: i64) -> ExpectedProfit {
        let revenue = freight_revenue(freight, self.risk);
        let unit = freight_revenue(1, self.risk).raw();
        let scale = i128::from(Fx::ONE_RAW);
        let receipt_fee = unit * i128::from(self.receipt_fee.raw()) / scale;
        let penalty =
            (i64::from(self.fault_weeks) * i64::from(self.weekly_penalty_permille)).clamp(0, 1_000);
        // Retain expected fractional liability in the forecast. Settlement floors
        // the actual penalty only after the incurred fault weeks are known.
        let unit_cost = receipt_fee + i128::from(penalty) * scale / 1_000;
        expected_profit(
            ProfitForecast {
                revenue,
                operating_costs: TaxAmount::from_raw(
                    self.costs.raw() + self.fault_damages.raw() + i128::from(freight) * unit_cost,
                ),
                ..ProfitForecast::default()
            },
            self.tax_permille,
            ExpectedProfit::ZERO,
        )
    }

    /// Minimum affordable whole-coin freight giving strictly positive after-tax profit.
    pub(crate) fn minimum_freight(&self, cash: i64) -> Option<i64> {
        if cash <= 0 || self.profit_at(cash) <= ExpectedProfit::ZERO {
            return None;
        }
        let mut lower = 1;
        let mut upper = cash;
        while lower < upper {
            let freight = lower + (upper - lower) / 2;
            if self.profit_at(freight) > ExpectedProfit::ZERO {
                upper = freight;
            } else {
                lower = freight + 1;
            }
        }
        Some(lower)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wholesale_bid_stops_at_the_last_profitable_or_affordable_coin() {
        let quote = |cash, operating_costs| {
            marginal_bid(
                WholesaleMargin {
                    revenue: TaxAmount::from_coins(10),
                    operating_costs: TaxAmount::from_coins(operating_costs),
                    rate_permille: 200,
                },
                cash,
                1,
                &[],
            )
        };
        assert_eq!(quote(10, 0), 9);
        assert_eq!(quote(5, 0), 5);
        assert_eq!(quote(10, 2), 7);
        assert_eq!(quote(10, 10), 0);
        assert_eq!(quote(0, 0), 0);
    }

    #[test]
    fn wholesale_bid_compares_eligible_after_tax_returns() {
        let alternative = |revenue, own_cash, sale_weeks| FeasibleAlternative {
            forecast: ProfitForecast {
                revenue: TaxAmount::from_coins(revenue),
                purchase_cost: TaxAmount::from_coins(own_cash),
                ..ProfitForecast::default()
            },
            own_cash,
            rate_permille: 200,
            sale_weeks,
        };
        let alternatives = [
            alternative(10, 1, 1),
            alternative(100, 3, 1),
            alternative(100, 1, 2),
        ];
        let quote = |alternatives: &[FeasibleAlternative]| {
            marginal_bid(
                WholesaleMargin {
                    revenue: TaxAmount::from_coins(11),
                    operating_costs: TaxAmount::default(),
                    rate_permille: 200,
                },
                10,
                1,
                alternatives,
            )
        };
        assert_eq!(quote(&alternatives[..1]), 1);
        assert_eq!(quote(&alternatives[1..]), 2);
        assert_eq!(quote(&alternatives), 1);
    }

    #[test]
    fn compares_both_feasible_returns_after_tax() {
        let venture = ProfitForecast {
            revenue: TaxAmount::from_coins(10),
            ..ProfitForecast::default()
        };
        let alternative = ProfitForecast {
            revenue: TaxAmount::from_coins(9),
            ..ProfitForecast::default()
        };
        let coins = i128::from(Fx::ONE_RAW);
        let alternative_after_tax = expected_profit(alternative, 200, ExpectedProfit::ZERO);
        assert_eq!(alternative_after_tax, ExpectedProfit(7_200 * coins));
        assert_eq!(
            expected_profit(venture, 200, ExpectedProfit::ZERO),
            ExpectedProfit(8_000 * coins)
        );
        assert_eq!(
            expected_profit(venture, 200, alternative_after_tax),
            ExpectedProfit(800 * coins)
        );
    }

    #[test]
    fn losses_neither_earn_a_tax_credit_nor_outperform_idle_cash() {
        let loss = ProfitForecast {
            revenue: TaxAmount::from_coins(4),
            purchase_cost: TaxAmount::from_coins(6),
            ..ProfitForecast::default()
        };
        let standalone = expected_profit(loss, 200, ExpectedProfit::ZERO);
        assert_eq!(standalone, ExpectedProfit(-2_000 * i128::from(Fx::ONE_RAW)));
        assert_eq!(expected_profit(loss, 200, standalone), standalone);
    }

    #[test]
    fn expected_freight_applies_each_modes_delivery_ratio() {
        let detailed = FreightRisk::Detailed {
            encounter_chance: Fx::from_permille(500),
            cargo_loss_share: Fx::from_permille(500),
        };
        let aggregate = FreightRisk::Aggregate {
            route_loss: Fx::from_permille(250),
        };
        assert_eq!(freight_revenue(80, detailed), TaxAmount::from_coins(70));
        assert_eq!(freight_revenue(80, aggregate), TaxAmount::from_coins(60));
    }

    #[test]
    fn freight_search_finds_the_first_profitable_coin_after_fees_and_liability() {
        let forecast = FreightForecast {
            risk: FreightRisk::Aggregate {
                route_loss: Fx::from_permille(250),
            },
            costs: TaxAmount::from_coins(30),
            fault_damages: TaxAmount::from_coins(10),
            fault_weeks: 2,
            weekly_penalty_permille: 15,
            receipt_fee: Fx::from_permille(50),
            tax_permille: 200,
        };
        let freight = forecast.minimum_freight(100).unwrap();
        assert_eq!(freight, 59);
        assert!(forecast.profit_at(freight) > ExpectedProfit::ZERO);
        assert!(forecast.profit_at(freight - 1) <= ExpectedProfit::ZERO);
        assert_eq!(forecast.minimum_freight(freight - 1), None);
    }
}
