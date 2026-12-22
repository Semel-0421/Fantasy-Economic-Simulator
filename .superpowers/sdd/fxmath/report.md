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
- `log2` and `ln`: 64-slot table in Q56 and six terms of the series inside a slot (since Order 2; the
  first version had a linear step with a second-difference term). The spec's linear step alone meets
  2^-12 for `ln` and `log2`, but not for `pow`.
- `pow` is within 2^-12 relative, beyond half a raw step, for every representable result (Order 2).
- Relative bounds of `exp`, `pow` and `powi` are tested after allowing half a raw step (2^-17), which is
  what rounding to nearest costs.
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
  inputs 96,161 results differ (94,201 before Order 2), each by 1 raw step. The old loop truncates and the new one rounds to
  nearest. The temporary comparison that measured this was removed. Section 5 of the spec says both
  functions move; moving `log2` would change demand results and need a fixture re-record.
- The old `exp2` in the same file was not in the task and is untouched.

## Measured maximum errors (after Order 2)

| Helper | Maximum error | Bound |
|---|---|---|
| `isqrt` | exact floor | exact |
| `Fx::sqrt` | exact floor (1.526e-5 to the real root, one raw step) | exact |
| `Fx::ln` | 7.631e-6 | 2.441e-4 |
| `Fx::log2` | 7.629e-6 | 2.441e-4 |
| `Fx::exp`, relative, beyond half a raw step | 1.419e-9 | 2.441e-4 |
| `Fx::exp`, relative, results >= 16 | 4.661e-7 | 2.441e-4 |
| `Fx::pow`, relative, beyond half a raw step, whole range | 1.417e-9 | 2.441e-4 |
| `Fx::powi`, relative, beyond half a raw step, `\|n\| <= 45` | 1.697e-15 | 2.441e-4 |
| `exp(ln x)`, relative, beyond two raw steps | 7.632e-6 | 2.441e-4 |
| `normal_cdf` | 3.052e-5 | 1e-4 |
| `ew_update` mean, variance | 7.629e-6 each (half a raw step) | half a raw step |

## Gates (first round; Order 2 has its own)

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

## Order 2

Answer to `agy-review.md` (BLOCK). All three findings hold in the code and are fixed.

1. **Blocker, `checked_powi` at the lowest value.** `Scaled::to_raw` is now `to_fx(negative)`: the sign
   goes in before the range check, so a magnitude of 2^63 is `Some(i64::MIN)` when negative and `None`
   when positive. The other helpers do not have this fault: `checked_exp` and `checked_pow` never give
   a negative result (a negative base is `None`), `to_fx` has the one caller, and `round_shift` negates
   in `i128`.
2. **Major, `pow` beyond `|y|` 256.** `log2_q56` replaces `log2_q32`: the slot table in Q56 and six terms
   of the series of `log2(1 + r)`, `r < 1/64`.
   - Bound of the logarithm: the first dropped term is below `log2 e * 2^-42 / 7 = 2^-44.3`; the three
     roundings add about 2^-54. So it is within 2^-44.
   - Bound of `pow`: the base nearest to one is 1 +- 2^-16, so an exponent whose result is below 2^47
     is below `47 / log2(1 + 2^-16)`, about 2^21.1. The logarithm then costs at most
     `2^21.1 * 2^-44 * ln 2 = 2^-23.4` relative, and the cubic in `exp2` about 2^-30. The sum is far
     under 2^-12 for every result of at least 1.
   - Results below 1: the same relative bound holds before the final rounding to nearest, so
     `|got - exact| <= exact * 2^-12 + 2^-17`. A result below half a raw step reads as 0.
   - At the overflow itself, `Some` or `None` can differ from the exact answer only where the exact
     result lies within that error of 2^47.
   - Monotone: `r` is cut to Q56 and the series keeps 63 bits, so one step of `r` outweighs the series'
     rounding, and each slot is held to the start of the next. Powers of two stay exact.
   - Cost: one `u64` division by a small number and seven multiplications. Not benchmarked.
   - `Fx::sqrt` is unchanged; its comparison with the old loop still passes. `ln` and `log2` can differ
     by a raw step from the first version; nothing outside the tests calls them yet.
3. **Tests.** All four gaps are closed:
   - exact `Some`/`None` table for `checked_powi`, `checked_powi(1) == Some(x)` on the whole range, and
     the tautological assertion replaced;
   - half a raw step of slack for `exp`, `pow` and `powi`;
   - `exp` at raw 2_135_026 (`Some`) and 2_135_027 (`None`), and accuracy up to that point;
   - `pow` over bases of every magnitude and next to one, exponents up to the representable limit,
     results from below the raw step to past the overflow, and a base below one with a negative
     exponent at the boundary;
   - unit tests in the module: `log2_q56` does not fall between neighbours at every slot boundary of
     every power of two, and is exact on powers of two.

   On the old code three tests failed, as the findings say:
   `powi_is_exactly_some_or_none_at_the_edges_of_the_range`,
   `pow_meets_the_bound_for_every_representable_result` and `pow_meets_the_bound_next_to_one`. The `exp`
   boundary and the base-below-one boundary were untested but correct, so their tests passed there. The
   half-step slack was checked by mutation: truncating instead of rounding fails four tests in `exp2`
   and one in `powi`.

Measured `pow` error beyond half a raw step: 1.406e-9 for results >= 1 and 0 for results < 1 in the
whole-range test (exponents beyond 10^6 in size), 1.417e-9 in the ordinary-range test.

Gates:

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: exit 0.
- `cargo nextest run -p fes-core --all-features`:
  `Summary [   0.189s] 38 tests run: 38 passed, 0 skipped`
- `cargo nextest run -p fes-sim --all-features --lib pricing`:
  `Summary [   3.172s] 17 tests run: 17 passed, 620 skipped`

END OF ORDER 2
