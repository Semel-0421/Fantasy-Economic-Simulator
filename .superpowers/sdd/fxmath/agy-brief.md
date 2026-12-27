# Review brief: fxmath (integer math helpers)

You are the opposite-side reviewer. Read-only: use only file view and search tools; no shell commands, no file changes. Reason about the code by reading it.

Read:
- `.superpowers/sdd/fxmath/branch.diff` (the whole change against base 64f948b9)
- `.superpowers/sdd/fxmath/report.md` (the builder's report: claims to verify, not to trust)
- `engine/fes-core/src/fxmath.rs`, `engine/fes-core/src/fx.rs`, `engine/fes-core/tests/fxmath.rs`
- `engine/fes-sim/src/economy/pricing/demand.rs` (the one caller changed)

`Fx` is `i64` Q47.16. The module must be integer-only at run time, deterministic on every platform, and must never panic. Stated bounds: ln/log2/exp/pow/powi within 2^-12 (absolute for logs, relative for the others), normal_cdf within 1e-4, isqrt exact floor.

Find real defects, most severe first. Look hard at:
1. Overflow, wrong shift, sign or rounding errors in every helper at the edges: 0, 1 raw, negative, i64::MAX/MIN, results that saturate, arguments just beside a table slot boundary, `exp` of large negative, `pow` with base below 1 and negative exponent, `powi` with n = 0, i32::MIN-like extremes, `ew_update` with lambda 0 and 1 and huge deviations (the square in i128?).
2. Any path that can panic (index out of table, shift >= width, division by zero, `abs()` of MIN, debug-overflow arithmetic that is not wrapping/checked/saturating).
3. Any float at run time, or any platform-dependent operation.
4. Whether the tests could pass with a wrong implementation: are bounds asserted over ranges that include the edges; is the `f64` reference only in tests; are the seeds fixed.
5. The claim that `Fx::sqrt` is bit-identical to the removed loop in demand.rs for every input `quintile_sensitivity` can pass; check the range argument.
6. The report says the old `log2` in demand.rs was left because the new one differs by one raw step (round vs truncate). Is leaving it correct and is anything else in fes-sim silently switched?
7. Monotonicity: is each of sqrt, ln, exp, normal_cdf non-decreasing across table slot boundaries? A non-monotone step is a defect for decision code.

For each finding give: severity (blocker / major / minor), file:line, a concrete input that shows it, and the expected value. End with a verdict line `VERDICT: PASS` or `VERDICT: BLOCK`, then the line `END OF REVIEW`.
