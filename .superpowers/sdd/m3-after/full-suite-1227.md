# Full default suite, 2026-12-27 (order B3)

Model: Opus. Commit run: `c2f06542` (`origin/rust-port`; the engine is that of `6cc87019`). `claude/m3-view-fields` was fast-forwarded to it first. Report only: nothing repaired, no golden file recorded.

**3,440 run, 3,438 passed, 2 failed, 96 skipped, 2 slow (over 60 s).** On 12-25, `3fd80007`: 3,263 run, 3,263 passed.

| Step | Result | Wall time |
|---|---|---|
| `cargo fmt --all --check` | clean | 10 s |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean | 46 s |
| Build of the tests | | 211 s |
| `cargo nextest run --workspace --all-features`, one run, not split | 2 failed | 759 s |

Four cores. Of the 96 skipped, 3 are left out by the default filter; the other 93 are marked ignored. No test timed out.

## The two failures

Both are in `fes-sim::integration`, `tests/credibility_state.rs`, and have one cause.

1. `credibility_state::a_week_51_refund_that_empties_the_wallet_is_a_deficit_year`

   ```
   panicked at fes-sim/tests/credibility_state.rs:211:5:
   assertion `left == right` failed: the refund is paid in week 51
     left: 171362944   right: 171032823
   ```

2. `credibility_state::week_51_arrears_of_an_indebted_nation_are_split_with_its_fund`

   ```
   panicked at fes-sim/tests/credibility_state.rs:290:5:
   assertion `left == right` failed
     left: 1001923   right: 1000000
   ```

**Which kind: neither of the two, strictly.** The panics are the tests' own assertions. There is no refused save, broken invariant or coin gap, so it is no technical fault. But the tests do not pin recorded numbers of the economy either: each puts a debt into the world and expects that amount to be paid. W8 changed the amount. **The lead has to decide** whether they are adapted or removed; I changed nothing.

**Cause: the statutory interest of W8.** Both tests write a debt with `accrual_turn: 50` and settle it in week 51. Since W8 (`e06a2d57`) such a debt is a week late and first grows by one week of the base rate (`grow_late_debts`, `agents/intermediation/interest.rs`). The surplus is that one week:

- Test 2: 1,923 on 1,000,000, about 1/520, one week at 10 % a year.
- Test 1: 330,121 on a refund of 171,652,858 by the state, 0.19232 %, the same share as the 65,495 below.

Evidence, from runs apart from the full one:

- At `7f819e91`, the tree just before the join of W8, all 21 tests of `credibility_state` pass.
- On this tree with `statutory.toll_permille` and `statutory.company_tax_refund_permille` set to 0 in the tests' config, both pass. That was a temporary edit and is undone.

A neighbour with the same kind of debt, `week_51_arrears_that_refill_the_wallet_make_a_sound_year`, passes although its toll bears interest too. I looked, because that could have hidden a gap: the households pay 34,120,861 on a toll of 34,055,366, and the crown's grant to the wallet is smaller by exactly the 65,495 of interest (554,540 instead of 620,035). The coins of both continents are the same in both runs.

## Tests over 60 seconds

| Time | Test |
|---|---|
| 251.5 s | `fes-sim::integration stock_market::stock_burst_stops_credit_in_every_nation_of_the_continent` (its own limit is 600 s) |
| 80.7 s | `fes-sim::integration seasons_start::the_start_still_fits_the_money_supply` |

Both passed. No other test took over 60 s.

## Not run

The long profile, the ignored tests, the 10-year run and the 5-year health run.

## Afterwards: the two tests repaired (user, 12-27)

After the run above the user ordered the two tests repaired: commit `cd93b82b`, tests only, no engine code. Each now expects the debt with one week of statutory interest, worked out from the config by the same rate function as the engine. The second one's "a quarter to the fund" is compared exactly, with the odd permille the fund carries to the next week.

Checked: fmt and clippy clean; 141 of 141 in `credibility_state`, the fiscal tests and the interest tests. The full suite was not run again.

## Order B3b: no copied balancing values (12-27)

Commit `36d3df75`, on top of `1f0ebeac`; `tests/credibility_state.rs` only, no engine code.

`week_51_arrears_of_an_indebted_nation_are_split_with_its_fund` reads `fiscal.pledge_permille` from the sim's config in place of 250. Five more tests copied a default and now read it:

| Test | Copied | Now |
|---|---|---|
| `clean_years_earn_the_bonus_up_to_a_tenth` | 5 a year | `credibility.bonus_step_permille` |
| `bond_interest_carries_the_spread` | spread 5, interest 9 | `credibility.bond_spread_permille` through the engine's own spread functions; the spread must be over 0 |
| `missed_payment_zeroes_the_fiscal_score` | 800 and 55 | `credibility.fall_permille`, `credibility.bonus_step_permille` |
| `coin_base_does_not_rise_in_a_year_that_began_with_a_debasement` | 820 | `credibility.rise_permille` |
| `debasement_alone_leaves_the_spread_at_zero` | interest 4 | removed; the line before it compares with the config's rate |

A small `config(sim)` helper serves them all.

Left as they are, because they copy no config value:

- Fixed rules of the engine: the cap of 100 on the bonus and the scale of 1000.
- Numbers a test sets itself: the floors and falls of `coin_base_never_goes_under_its_floor`.
- Amounts that size a scene: 4,000,000 under the target, 10,000,000 over the excess, the bond of 10,400,000. They depend on the size of the sample economy, so a large change of the mint or the crown's grants can still break the first two.

One limit: on its face of 5,200, `bond_interest_carries_the_spread` rounds a spread under 20 permille down to 0 and would then fail.

Checked: fmt and clippy clean, `credibility_state` and the fiscal tests pass. By a temporary edit, now undone, the 21 tests of `credibility_state` also passed under two other sets of values: pledge 333 and 100, bonus step 7 and 2, spread 180 and 60, fall 130 and 300, rise 35 and 10, and in the second set the statutory shares of tolls (500) and refunds (1500). No full run.
