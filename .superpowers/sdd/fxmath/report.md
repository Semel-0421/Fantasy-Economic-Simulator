# fxmath: integer math helpers (formulas design, section 5, build step 1)

Branch `claude/fxmath`, from `origin/claude/plan4a-impl` at 64f948b9.

## Built

- `engine/fes-core/src/fxmath.rs`, public as `fes_core::fxmath`. Integers only at run time; the three
  tables are literals in Q32. `#![deny(clippy::float_arithmetic)]` of the crate covers the module.
  - Free functions: `isqrt(u128) -> u64`, `normal_cdf(Fx) -> Fx`, `ew_update(mean, var, x, lambda)`.
  - Methods on `Fx`: `sqrt`, `ln`, `log2`, `exp`, `pow`, `powi`, and `checked_ln`, `checked_log2`,
    `checked_exp`, `checked_pow`, `checked_powi`. A checked form returns `None` outside the domain or
    range; the plain form saturates. None of them panics.
- `engine/fes-core/tests/fxmath.rs`: 21 tests against `f64` references on seeded inputs.
- `engine/fes-sim/src/economy/pricing/demand.rs`: the private `sqrt` is gone and
  `quintile_sensitivity` calls `Fx::sqrt`. The old loop stays in the tests as the reference.

## Choices the reviewer should know

- Values outside a domain: `sqrt` of a negative is 0; `ln` and `log2` of zero or a negative read as the
  smallest positive raw (log2 = -16); `pow` of a negative base is 0; zero to a negative power is the
  largest value; `0^0 = 1`.
- `log2` and `ln` add a second-difference term to the linear step, computed from the same 64-slot
  table. By estimate, the linear step alone meets 2^-12 for `ln` and `log2` (about 4.4e-5), but `pow`
  multiplies that error by `y`.
- `pow` is within 2^-12 relative for `|y| <= 256` (tested). Beyond that the error grows with `|y|`:
  by estimate up to 7e-7 * |y| * ln 2, so the spec's "as above" does not hold for every `y`. `powi`
  has no such limit; use it for whole exponents.
- Relative bounds of `exp`, `pow` and `powi` are tested after allowing one raw step (2^-16), because a
  small result has only a few raw steps.
- `powi` keeps a 64-bit mantissa through the squarings and rounds once at the end.
- `normal_cdf` holds its value at 4 for every larger argument, so it never reaches exactly 0 or 1.
- `ew_update` holds `lambda` to [0, 1], reads a negative old variance as 0, takes the deviation from the
  new, rounded mean, and saturates the variance.

## Old `log2` and `sqrt` in demand.rs

- `sqrt`: identical. Before the old code was deleted, both were compared on 200,000 seeded inputs, on
  the argument for every income share from raw 0 to 65,536, and on edge values: no difference. The
  comparison stays as `fx_sqrt_matches_the_reference_loop`. The old loop lost high bits for raw
  values of 2^48 and above; `quintile_sensitivity` cannot pass one (its maximum is below 2^30).
- `log2`: **not** identical, so the old `log2` and `log_of_ratio` are untouched. On 200,000 seeded
  inputs 94,201 results differed, each by 1 raw step. The old loop truncates and the new one rounds to
  nearest. The temporary comparison that measured this was removed. Section 5 of the spec says both
  functions move; moving `log2` would change demand results and need a fixture re-record.
- The old `exp2` in the same file was not in the task and is untouched.

## Measured maximum errors

| Helper | Maximum error | Bound |
|---|---|---|
| `isqrt` | exact floor | exact |
| `Fx::sqrt` | exact floor (1.526e-5 to the real root, one raw step) | exact |
| `Fx::ln` | 8.088e-6 | 2.441e-4 |
| `Fx::log2` | 8.253e-6 | 2.441e-4 |
| `Fx::exp`, relative, beyond one raw step | 1.418e-9 | 2.441e-4 |
| `Fx::exp`, relative, results >= 16 | 4.705e-7 | 2.441e-4 |
| `Fx::pow`, relative, beyond one raw step, `\|y\| <= 256` | 1.167e-4 | 2.441e-4 |
| `Fx::powi`, relative, beyond one raw step, `\|n\| <= 45` | 1.613e-15 | 2.441e-4 |
| `exp(ln x)`, relative, beyond two raw steps | 8.034e-6 | 2.441e-4 |
| `normal_cdf` | 3.052e-5 | 1e-4 |
| `ew_update` mean, variance | 7.629e-6 each (half a raw step) | half a raw step |

## Gates

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: exit 0.
- `cargo nextest run -p fes-core --all-features`:
  `Summary [   0.136s] 31 tests run: 31 passed, 0 skipped`
- `cargo nextest run -p fes-sim --all-features --lib pricing` (includes the four demand tests):
  `Summary [   2.926s] 17 tests run: 17 passed, 620 skipped`

## Not done

- `log2` was not moved (above).
- The full default suite, `fes-golden check`, long gates and benches were not run, and no fixture was
  re-recorded, as the task says. The speed of the new helpers was not measured.
- No merge and no pull request, as the task says.

END OF REPORT
