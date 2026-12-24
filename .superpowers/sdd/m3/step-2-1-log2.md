# M3 step 2.1: one base-2 logarithm

Base `062f4c53` (`claude/plan4a-impl`), a fast-forward of `claude/eager-planck-4wbhpn`.

## What moved

`fes-sim/src/economy/pricing/demand.rs` `log_of_ratio` takes `Fx::log2` of the core. The private `log2` (the C# bit loop) is removed: nothing else used it. No data value changed.

The two differ as expected. Over every raw ratio up to 300,000 and a spread up to 2^40, the core is equal to the old loop or one raw step above it, never below: the core rounds to the nearest step, the old loop cut off.

## Callers

| Who | Reaches the logarithm by |
|---|---|
| `CurveMemo::factor`, `weekly_on`, `weekly_settled` | `necessity_factor` |
| `necessity_factor` | `log_of_ratio`, then `constant_elasticity` |

## Other logarithms in the engine

| Where | Verdict |
|---|---|
| `fes-core/src/fxmath.rs` `log2_q56`, `LOG2_TABLE`, and `log2`, `ln`, `checked_ln`, `exp`, `pow` on them | stays: this is the shared one |
| `stats/series/moments.rs`, `stats/series/price_moments.rs`, `stats/series/okun.rs` | stays: already the core's `ln` |
| `stats/macro_accounts/money.rs` | stays: already the core's `checked_ln` |
| `demand.rs` `exp2`, `root_of_two`, `HIGH_ROOTS` | stays: a private power of two, not a logarithm. The core has `exp` and `pow`; moving it would change figures and was not ordered |
| `demand.rs` tests, `log2_reference` | stays in the tests only, as the reference of the second test below |
| `stats/moments_tests.rs`, an `f64` `ln` | stays: the check of a test |

No `ilog2` and no other table was found.

## Tests

| Test | Change |
|---|---|
| `demand::tests::log_of_ratio_is_the_core_log2` | new; failed before the switch (−157,820 against −157,819) |
| `demand::tests::the_core_log2_is_the_ported_loop_or_one_raw_step_over_it` | replaces `log2_matches_the_reference_loop`, which compared the removed function with the same reference |

No test that pins a recorded figure moved, so none was updated. Golden fixtures are not recorded.

## Suite

`cargo nextest run --workspace --all-features --no-fail-fast` on this tree: 3,041 run, 3,040 passed, 1 failed, 121 skipped. Tests 867 s; wall time 17 min 40 s with a fresh compile. fmt and clippy are clean.

- The failure is the known one, `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`. It reads 1,700 permille, as in the merchant exits report.
- Worth watching: four `stock_market` tests took 239 to 276 s each, in one stretch at the same time, against the 300 s stop of the default profile (`far_purchase_is_refused_when_the_far_reserve_is_short`, `far_sale_into_a_fund_buys_units`, `far_share_is_bought_and_sold_at_a_unified_exchange`, `margin_debt_of_the_market_is_the_sum_of_its_nations`). Not compared with the time before the switch.
