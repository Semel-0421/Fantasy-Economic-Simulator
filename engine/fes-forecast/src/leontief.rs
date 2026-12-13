use crate::{technology::Coefficients, viability::viability, ForecastError};

pub fn gross_output(a: &[Vec<f64>], final_demand: &[f64]) -> Result<Vec<f64>, ForecastError> {
    solve(a, final_demand, false)
}

pub fn cost_price(c: &Coefficients, base_price: &[f64]) -> Result<Vec<f64>, ForecastError> {
    if base_price.len() != c.a.len() || c.chosen.len() != c.a.len() || c.upkeep.len() != c.a.len() {
        return Err(ForecastError::Domain(
            "incompatible price dimensions".into(),
        ));
    }
    let value_added: Vec<_> = c
        .chosen
        .iter()
        .enumerate()
        .map(|(i, choice)| {
            if choice.is_some() {
                c.upkeep[i]
            } else {
                base_price[i]
            }
        })
        .collect();
    solve(&c.a, &value_added, true)
}

pub fn break_even(
    c: &Coefficients,
    base_price: &[f64],
    wage_share: f64,
) -> Result<Vec<Option<f64>>, ForecastError> {
    let n = base_price.len();
    if c.a.len() != n
        || c.chosen.len() != n
        || c.upkeep.len() != n
        || c.a.iter().any(|row| row.len() != n)
    {
        return Err(ForecastError::Domain(
            "incompatible price dimensions".into(),
        ));
    }
    base_price
        .iter()
        .enumerate()
        .map(|(i, &base)| {
            if c.chosen[i].is_none() || base <= 0.0 {
                return Ok(None);
            }
            let inputs: f64 =
                c.a.iter()
                    .zip(base_price)
                    .map(|(row, price)| row[i] * price)
                    .sum();
            let ratio = (inputs + c.upkeep[i]) / base + wage_share;
            if !ratio.is_finite() {
                return Err(ForecastError::Domain("non-finite break-even ratio".into()));
            }
            Ok(Some(ratio))
        })
        .collect()
}

pub struct Margin {
    pub good: usize,
    pub cost: f64,
    pub base_price: f64,
    pub margin_pct: f64,
}

pub fn margins(cost: &[f64], base_price: &[f64]) -> Vec<Margin> {
    cost.iter()
        .zip(base_price)
        .enumerate()
        .map(|(good, (&cost, &base_price))| Margin {
            good,
            cost,
            base_price,
            margin_pct: (base_price - cost) / base_price * 100.0,
        })
        .collect()
}

pub fn turnover_multiplier(
    a: &[Vec<f64>],
    final_demand: &[f64],
    base_price: &[f64],
) -> Result<f64, ForecastError> {
    if base_price.len() != a.len() {
        return Err(ForecastError::Domain(
            "incompatible price dimensions".into(),
        ));
    }
    let output = gross_output(a, final_demand)?;
    let final_value = value(final_demand, base_price);
    if !final_value.is_finite() || final_value <= 0.0 {
        return Err(ForecastError::Domain(
            "final demand must have positive value".into(),
        ));
    }
    Ok(value(&output, base_price) / final_value)
}

fn value(units: &[f64], prices: &[f64]) -> f64 {
    units
        .iter()
        .zip(prices)
        .map(|(units, price)| units * price)
        .sum()
}

fn solve(a: &[Vec<f64>], rhs: &[f64], transpose: bool) -> Result<Vec<f64>, ForecastError> {
    let n = a.len();
    if rhs.len() != n || a.iter().any(|row| row.len() != n) {
        return Err(ForecastError::Domain(
            "incompatible matrix dimensions".into(),
        ));
    }
    if !viability(a).viable {
        return Err(ForecastError::Domain("chain not viable".into()));
    }
    let mut matrix: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let mut row: Vec<_> = (0..n)
                .map(|j| f64::from(i == j) - if transpose { a[j][i] } else { a[i][j] })
                .collect();
            row.push(rhs[i]);
            row
        })
        .collect();
    eliminate(&mut matrix)?;
    let mut solution = vec![0.0; n];
    for (i, row) in matrix.iter().enumerate().rev() {
        let known = value(&row[i + 1..n], &solution[i + 1..]);
        solution[i] = (row[n] - known) / row[i];
    }
    Ok(solution)
}

fn eliminate(matrix: &mut [Vec<f64>]) -> Result<(), ForecastError> {
    for col in 0..matrix.len() {
        let pivot = (col..matrix.len())
            .max_by(|&i, &j| matrix[i][col].abs().total_cmp(&matrix[j][col].abs()))
            .expect("the current row is a pivot candidate");
        matrix.swap(col, pivot);
        let (upper, lower) = matrix.split_at_mut(col + 1);
        let pivot = &upper[col][col..];
        if pivot[0].abs() < 1e-12 {
            return Err(ForecastError::Domain("singular".into()));
        }
        for row in lower {
            let factor = row[col] / pivot[0];
            for (value, &p) in row[col..].iter_mut().zip(pivot) {
                *value -= factor * p;
            }
        }
    }
    Ok(())
}
