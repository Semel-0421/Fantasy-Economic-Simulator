## Findings

### 1. [BLOCKER] `Fx::checked_powi` falsely returns `None` when the exact negative result is `i64::MIN` (`-2^47`)
- **Location**: [fxmath.rs:219-227](file:///D:/FES-work/fxmath-review/engine/fes-core/src/fxmath.rs#L219-L227) (`Scaled::to_raw`), [fxmath.rs:306-308](file:///D:/FES-work/fxmath-review/engine/fes-core/src/fxmath.rs#L306-L308) (`Fx::checked_powi`)
- **Cause**: `checked_powi` converts the unsigned magnitude with `Scaled::to_raw() -> Option<i64>` and only negates the result afterward. `Scaled::to_raw` rejects `shift <= 0` and narrows via `i64::try_from`, so any magnitude of `2^63` (exact at `shift == 0, mantissa == 1 << 63`, or rounded up at `shift == 1`) returns `None`. That is right for positive results (`+2^63 > i64::MAX`), but `-2^63 = i64::MIN` is a valid representable `Fx` value.
- **Concrete inputs & expected values**:
  - `Fx::from_raw(i64::MIN).checked_powi(1)` returns `None`; expected `Some(Fx::from_raw(i64::MIN))` (breaks `x.checked_powi(1) == Some(x)`).
  - `Fx::from_int(-2).checked_powi(47)` returns `None`; expected `Some(Fx::from_raw(i64::MIN))` (exact value is $(-2)^{47} = -2^{47}$).
  - `Fx::from_raw(-32768).checked_powi(-47)` (i.e. `(-0.5)^(-47)`) returns `None`; expected `Some(Fx::from_raw(i64::MIN))`.
- **Note**: `Fx::powi` masks this because its `None` fallback for negative odd powers happens to be `Fx::MIN`. `Scaled::to_raw` should take `negative: bool` (or return a `u64` magnitude checked against `i64::MAX as u64` vs `1u64 << 63`).

---

### 2. [MAJOR] `Fx::pow` / `Fx::checked_pow` exceeds the stated `2^-12` relative error bound for valid representable outputs when `|y| > 256`
- **Location**: [fxmath.rs:141-152](file:///D:/FES-work/fxmath-review/engine/fes-core/src/fxmath.rs#L141-L152) (`log2_q32`), [fxmath.rs:275-287](file:///D:/FES-work/fxmath-review/engine/fes-core/src/fxmath.rs#L275-L287) (`Fx::checked_pow`)
- **Cause**: `log2_q32` uses 64-slot quadratic interpolation, whose absolute error in slot 0 reaches $\approx 6.9 \times 10^{-7}$ and whose relative error near $x = 1$ is $\approx 1.665 \times 10^{-4}$ (at `raw = 65537`, `log2_q32(65537) = 94_532` vs true `94_547.741`). Because `pow` computes `exp2(y * log2(x))`, relative error in `log2(x)` is amplified by $|y \ln x|$, which can reach $47 \ln 2 \approx 32.58$ for non-saturating `Fx` results. Although the builder documented the `|y| <= 256` caveat in the doc comment and [report.md](file:///D:/FES-work/fxmath-review/.superpowers/sdd/fxmath/report.md), it does not satisfy the stated `2^-12` relative bound across valid representable `(x, y)` pairs.
- **Concrete inputs & expected values**:
  - `Fx::from_raw(65969).pow(Fx::from_int(600))` ($x \approx 1.006607$, $y = 600$): expected $\approx 52.00$ within `2^-12` ($2.441 \times 10^{-4}$); actual relative error is $\approx 2.88 \times 10^{-4}$.
  - `Fx::from_raw(65537).pow(Fx::from_int(2_000_000))` ($x = 1 + 2^{-16}$, $y = 2 \times 10^6$): expected $\approx 1.7931 \times 10^{13}$ (well below Q47.16 max $\approx 1.407 \times 10^{14}$) within `2^-12`; actual output is $\approx 1.7840 \times 10^{13}$ — relative error $\approx 5.07 \times 10^{-3}$ (~20.8× the bound).
- **Note**: Either the planner must formally accept the `|y| <= 256` restriction in the spec, or `log2_q32` should add a cubic term / near-1 polynomial so `pow` meets `2^-12` for all representable outputs.

---

### 3. [MINOR] Test suite blind spots in `tests/fxmath.rs` allow defective implementations to pass
- **Location**: [tests/fxmath.rs:171-195](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L171-L195), [tests/fxmath.rs:254-289](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L254-L289), [tests/fxmath.rs:334](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L334), [tests/fxmath.rs:361-373](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L361-L373)
- **Concrete gaps**:
  1. **Tautological `checked_powi` assertion** ([tests/fxmath.rs:369](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L369)): `assert_eq!(x.checked_powi(n).unwrap_or(x.powi(n)), x.powi(n))` always passes whenever `checked_powi` returns `None`, which directly missed Finding 1 (`Fx::from_raw(i64::MIN).checked_powi(1) == None`) while `powi_handles_the_edges_without_panic` jumped from `(-two).powi(46)` to `(-two).powi(49)`. Expected: assert exact `Some(...)` vs `None` for in-range and overflowing edge cases.
  2. **1-step instead of half-step slack in `relative_excess` and `powi_matches_the_reference`** ([tests/fxmath.rs:172-173](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L172-L173), [tests/fxmath.rs:334](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L334)): subtracts a full `STEP` (`2^-16`) even though the doc comments claim half a raw step. For small outputs such as `Fx::from_int(-8).exp()` ($\approx 22$ raw steps), the extra `0.5 * STEP` masks up to `2.3%` relative error (`~94 * 2^-12`), allowing a truncating or 1-ULP-buggy implementation to pass. Expected: subtract `0.5 * STEP`.
  3. **Untested `exp` saturation boundary** ([tests/fxmath.rs:181](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L181), [tests/fxmath.rs:207-210](file:///D:/FES-work/fxmath-review/engine/fes-core/tests/fxmath.rs#L207-L210)): accuracy stops at `x = 32` and saturation checks skip `[32, 33)`, leaving the exact overflow boundary at `raw = 2_135_026` (`Some`) vs `2_135_027` (`None`) untested.
  4. **Untested `pow` edges**: accuracy tests never sample `x < 1/16`, `x >= 16`, or `|y| > 256`; edge tests never assert values for base `< 1` with negative exponent (e.g. `Fx::from_raw(32768).checked_pow(Fx::from_int(-46)) == Some(Fx::from_int(1 << 46))` and `...(-47) == None`).

---

## Verified / Cleared Checklist Items

- **No panics, no runtime floats, deterministic**: Confirmed across [fxmath.rs](file:///D:/FES-work/fxmath-review/engine/fes-core/src/fxmath.rs) and [lib.rs](file:///D:/FES-work/fxmath-review/engine/fes-core/src/lib.rs) (`#![deny(clippy::float_arithmetic)]`). No out-of-bounds table indices, no shift $\ge$ bit width, no division by zero, no `abs()` of `MIN`, and no overflowing arithmetic (including `ew_update` where `deviation < 1 << 55` keeps `wide < 2^127 < u128::MAX` and `deviation >= 1 << 55` is provably $\ge 2^{78} \gg \text{i64::MAX}$ for any `take >= 1`). All test RNGs use fixed seeds and `f64` appears only in tests.
- **`isqrt` and `Fx::sqrt`**: Exact floor for all `u128` / non-negative `Fx`, zero for negative `Fx`, no overflow at `u128::MAX`.
- **Monotonicity**: Verified non-decreasing across all table slot and power-of-two boundaries for `sqrt`, `ln`, `log2`, `exp`, and `normal_cdf` (in `log2_q32`, $\text{step}(2^{32}-1) < 2^{65}\cdot\text{slope}$ so every slot ends strictly below `LOG2_TABLE[slot + 1]`; in `exp2_q48`, downward truncations keep `series_max / 2^32 < 2^(1/64)` so every slot ends strictly below `EXP2_TABLE[slot + 1]` and `slot 63` ends at `2^33 - 8 < 2^33`).
- **`demand.rs` `sqrt` equivalence**: Verified bit-identical to the removed loop in [demand.rs](file:///D:/FES-work/fxmath-review/engine/fes-sim/src/economy/pricing/demand.rs) for every input `quintile_sensitivity` can pass (`Fx::from_permille(200).raw() * Fx::ONE_RAW = 13_107 * 65_536 = 858_980_352 < 2^30`, far below the `2^48` bit-loss threshold of the old `u64` loop).
- **`demand.rs` `log2` & scope**: Confirmed via [branch.diff](file:///D:/FES-work/fxmath-review/.superpowers/sdd/fxmath/branch.diff) that nothing else in `fes-sim` was switched. Leaving `demand.rs`'s `log2` untouched is correct under the golden-fixture rules (e.g., at `x_raw = 65538`, `demand::log2` truncates to `2` while `Fx::log2` rounds to `3`, which would diverge from recorded fixtures).

VERDICT: BLOCK
END OF REVIEW
