pub struct Viability {
    pub radius: f64,
    pub viable: bool,
    pub heaviest: Vec<usize>,
}

pub fn viability(a: &[Vec<f64>]) -> Viability {
    let (radius, weights) = dominant(a);
    let mut heaviest: Vec<_> = (0..weights.len()).collect();
    heaviest.sort_by(|&i, &j| weights[j].total_cmp(&weights[i]));
    heaviest.truncate(5);
    Viability {
        radius,
        viable: radius < 1.0 - 1e-9,
        heaviest,
    }
}

fn dominant(a: &[Vec<f64>]) -> (f64, Vec<f64>) {
    let mut weights = vec![1.0; a.len()];
    let mut next = vec![0.0; a.len()];

    // An acyclic chain vanishes under A in at most n steps. Shifting it would
    // converge too slowly to distinguish its exact zero radius.
    for _ in 0..a.len() {
        multiply(a, &weights, &mut next);
        let norm = normalize(&mut next);
        if norm == 0.0 {
            return (0.0, weights);
        }
        std::mem::swap(&mut weights, &mut next);
    }

    weights.fill(1.0);
    let mut estimate = 1.0;
    for _ in 0..10_000 {
        multiply(a, &weights, &mut next);
        for (value, &weight) in next.iter_mut().zip(&weights) {
            *value += weight;
        }
        let previous = estimate;
        estimate = normalize(&mut next);
        // A transient maximum can repeat before the vector has settled.
        let converged = (estimate - previous).abs() < 1e-12
            && next
                .iter()
                .zip(&weights)
                .all(|(x, y)| (x - y).abs() < 1e-12);
        std::mem::swap(&mut weights, &mut next);
        if converged {
            break;
        }
    }
    (estimate - 1.0, weights)
}

fn multiply(a: &[Vec<f64>], weights: &[f64], out: &mut [f64]) {
    for (row, value) in a.iter().zip(out) {
        *value = row.iter().zip(weights).map(|(x, y)| x * y).sum();
    }
}

fn normalize(weights: &mut [f64]) -> f64 {
    let norm = weights.iter().copied().fold(0.0, f64::max);
    if norm > 0.0 {
        for value in weights {
            *value /= norm;
        }
    }
    norm
}
