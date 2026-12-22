# Plan 4c package C1: report

Builder: Claude Opus 5.5. Worktree `plan4c-c1`, branch `claude/plan4c-c1`, base `49ee4eed`. Not pushed.
Plan: `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`, Tasks 0, 1, 1A, 2.
Test rules: the brief as replaced by `D:/FES-work/briefs/test-place-order.md` (lead, 2026-12-22): on this
PC only `cargo fmt --all --check`, `cargo check` and my own new or rewritten tests by exact nextest
filter. No workspace clippy, no neighbouring test files, no default suite were run here.

## Commits

| Commit | Task |
|---|---|
| `d447c25c` | Task 0: baseline, debt ratio and deficit years in the coinage report |
| `194f4162` | Task 1: coin credibility, fiscal credit, the value function and the bond spread |
| `36b4c80a` | Task 1A: national credibility from national custody |
| `4eabff57` | Task 2: standard coin, quality, trust and the exchange rate |

## What each task does

- **Task 0.** `state_room` is split into `state_debt_limit` and `state_debt` (credit_system.rs).
  `examples/coinage_report.rs` prints the debt ratio, the deficit years and two empty columns
  (standard coin, quality). `tests/common/credibility.rs` created. Baseline note in
  `.superpowers/sdd/plan4c/baseline.md`. Step 3 (the 30-year report) was not run (brief).
- **Task 1.** New component `economy.credibility` (version 1): per nation coin base, bonus,
  fiscal credit, fineness, the year-end snapshot, the 1A sums; per continent standard coin,
  quality, trust. `FiscalYearEndSystem` (Finance, `LATE + 90`, week 51) takes the snapshot after
  every wallet payment of the year. The mint calls `update_credibility` at the new year before
  minting (V3, V4, D0). `coin_value(cred, issuer, fineness, standard)` (V5) replaces the
  unit value; 4b's `every_coin_is_worth_one_unit` is rewritten. State bonds carry the fiscal
  spread (new `weekly_accrual`, used by `service_bond`); the credit system writes `behind_now`.
  The wallet target, the debt limit and with them the bill floor read `path_target` (T1).
  Config keys `credibility.*`, `coinage.standard_*`, `custody.*` with their range checks.
- **Task 1A.** `BankState` keeps per-group claims (`group_custody`, `group_custody_nation`),
  section version 7 written only while a claim exists; `validate_custody` refuses custody that is
  not the player deposit plus the claims, negative claims or deposits, bad nations, bad lengths.
  `national_credibility.rs`: `entrusts_at`, `keep_level`, `move_custody`, `count_entrusted`,
  `update_national_credibility`, `group_debt`, `player_debt`. The move runs at the head of
  `npc_deposits` (before its 52-week early return); a depositor's time deposit is its amount less
  what it paid in. `lose` books write-offs per nation. The D0 step runs right after
  `update_credibility`. The relief (E7) is in `state_spread`. The set-off (E8a) is
  `set_off_claim` in `bank_npc.rs`, before cargo or facility seizure. Bond evidence adds the
  claims to DEPOSITS and CUSTODY. `assert_full_reserve` checks deposit + claims per nation; the
  three 4a tests are rewritten. `group_buys` is `pub(crate)`.
- **Task 2.** `quality`, `premium`, `trust` in credibility_math. `standard_coin.rs`:
  `refresh_standard` (S1, S2, S3, S3b, S5), called as the last step of the yearly mint (S3a);
  `StandardCoinChanged` is published and registered in `event_record.rs`. Coinage gains the
  `ledger_hoarded` column (all 0) and `circulating(continent)`; its section is version 4 only
  while a hoarded coin exists, else still 3. `update_rates(state, trust)`: effective index =
  price index × 1000 / trust in i128, rate = average / effective; the trait and the currency
  system pass the trust fixed at the last new year.

## Test summaries (nextest, this PC, under the build lock)

- Task 1 (credibility_state, credibility_math, coinage_ledger), after the fixes:
  `Summary [   6.757s] 19 tests run: 18 passed, 1 failed, 1247 skipped` (the snapshot test, then
  fixed) and `Summary [   8.689s] 1 test run: 1 passed, 1265 skipped`.
- Task 1A with the three rewritten 4a tests:
  `Summary [  28.020s] 76 tests run: 76 passed, 1223 skipped`
- Task 2: `Summary [   1.154s] 17 tests run: 12 passed, 5 failed, 1296 skipped` (the sample has one
  nation per continent; tests adapted), then `Summary [   1.063s] 14 tests run: 14 passed, 1299 skipped`
- All of my tests together at the end (credibility_custody, credibility_math, credibility_state, credibility_standard, the four coinage_ledger tests, the three rewritten private_banks_wallet tests):
  `Summary [  27.631s] 93 tests run: 93 passed, 1220 skipped`

`cargo fmt --all --check`: clean. `cargo check -p fes-sim --all-features --tests --examples`: no
error, no warning.

## Review Focus 5, 6, 7

- **5** (a continent with no nation has quality 1.0, trust 1.0, the −1 row as standard):
  `credibility_standard::nationless_continent_has_quality_one` (the sample map plus a continent
  with no nation, as `private_banks_founding` builds it; quality and trust spoiled to 1 first).
- **6** (the player alone adds nothing, the cap is 0): `credibility_custody::player_alone_adds_nothing`
  (every group of the nation made unable to entrust; a deposit of 5000 gives a week's share of 0
  and is booked as cut by the cap).
- **7** (a claim at another nation goes home): `credibility_custody::a_claim_at_another_nation_goes_home`
  (the whole claim comes out in one week, nothing is paid in that week; the next week it pays in at home).

## Departures from the plan

1. Task 1 `snapshot_is_taken_before_the_new_years_mint`: the plan sets the wallet 10 under its
   target; in the sample the last week's receipts lift it above the target again, so the fixture
   empties the wallet. The rule tested is the same (the snapshot of week 51 is what the new year
   reads).
2. Task 1 bond tests read one week's accrual from `weekly_accrual` (factored out of
   `service_bond`, which uses it) instead of stepping a week: a stepped week pays the bond and
   clears its interest. Values are the plan's (9 and 4; 6 and 9 for Task 1A).
3. Task 1A: a `banks` section of version 6 or older loads with **empty** claim columns, not
   columns filled at the group table's length: the section reader cannot see the group table. Empty
   means no claim; the columns grow at the first move (`sync_claims`) and `GroupSystem` (Cleanup)
   keeps them at the group table's length at each turn's end once they exist. `validate_custody`
   accepts empty columns or columns of the group table's length.
4. Task 1A set-off: the plan names `reduce_loan(world, config, l, take)`; the code passes
   `owed(l).part(world, take)` (the function takes an `Owed`), which is the split the plan
   describes. The facility's or merchant's capital is not moved (the coins come from the group's
   custody, not the borrower's capital); the plan is silent on it.
5. Task 1A tests drive `move_custody`, `count_entrusted` and `update_national_credibility`
   directly on a built world with cash set by journal transfers, rather than through stepped
   years, where the plan's numbers need a controlled world. `loss_raises_the_custody_share_next_year`
   compares a large loss (share 1000) with no loss (share below 1000) instead of the exact 500,
   because the sample's best 52-week rate is not fixed at 40‰. `a_player_spike_...` spikes in
   week 51 only. `borrowed_custody_adds_nothing` pushes loan rows by hand without coins (the
   count reads the tables only).
6. Task 2: `refresh_standard(world, config, year)` returns the changes and the mint publishes
   them: a world function has no event bus.
7. Task 2: the H5 risk mark-up flag (`risk_markup`) stays 0: its `hoard.*` keys belong to Task 4
   and do not exist yet.
8. Task 2: `GoldStandardCurrencyModel::initialize` keeps its signature and passes full trust;
   at world start every trust is 1000.
9. Task 2: the sample has one nation per continent, so the margin and minimum-share tests use
   the same nation's coin at another fineness as the rival row; `trust_never_reaches_zero`
   checks trust 400 and 405 on one continent and the rates part on a built `CurrencyState`.
10. TDD order: for Task 1A and Task 2 the tests were written after the code, in the same
    working step, not run red first.

## Own decisions and why

- Claim columns, version 7 only with a claim, and empty columns on load (departure 3): keeps
  every save without claims byte-equal to today and needs no group table in the section reader.
- Coinage section version 4 only while a hoarded coin exists: same reason; today every
  hoarded count is 0, so saves stay version 3.
- Tie-break of the standard: highest value, then lowest issuer, then lowest fineness (the plan
  says lowest issuer on a tie; fineness is the rows' own order).
- `custody_move` returns 0 while behind with no custody (target is 0 while behind anyway).
- `entrusts_at` also requires the node's nation to be a nation index.
- `FiscalYearEndSystem` at Finance `LATE + 90`, after the credit system (`LATE + 28`) and the
  policy (`LATE + 30`), so the snapshot sees every payment of week 51.

## Questions for the user

1. Set-off (E8a): should the paid-down loan also lower the borrower's booked capital, as an
   ordinary repayment does (`move_facility_capital`)? Built: no.
2. Should a version 6 `banks` section really get claim columns at the group table's length on
   load (the plan's wording), or is "empty = no claim" acceptable? Built: empty.

## What was not checked

- Workspace clippy, the default suite, neighbouring systems' test files (see FOR THE CLOUD).
- The set-off for a merchant row of the group and for a claim held at another nation (the
  plan's test names both; only the national and private-lender facility cases are tested).
- The 52-week `data/free` check of seed-founding is not mine.
- No 10- or 30-year run, no bench.
- A group added in the Cleanup phase after `GroupSystem` in a turn while claims exist would make
  the claim columns one short at a save between turns and that save would be refused at load.
  Not seen in tests; `move_custody` grows the columns again the next week.

## FOR THE CLOUD

Tests and files my change touches that I did not run:

- `cargo clippy --workspace --all-features --all-targets -- -D warnings`.
- The package gate filter of the execution plan section 1 and the default suite, in particular:
  `private_banks*` (custody, term deposits, wallet beyond the three rewritten tests, founding,
  guarantee, views), `systems_credit`, `systems_banks`, `systems_finance_c`, `bank_commands`,
  `money_commands`, `coinage*` (`coinage_mint` is long), `metals*`, `coin_conservation`,
  `serde_roundtrip`, `old_save`, `save_load_run`, `replay`, `world_module`, `world_state`,
  `agents_society`, `web_fixtures`, `build`, `start_money`, `input_store`, `deferred_settlement`.
- Source files touched: `agents/{bank_npc,banks,bond_desk,credit_system,groups,module,money_ledger}.rs`,
  `agents/private_banks/term.rs`, `economy/{coinage,coinage_system,credibility,credibility_math,currency,currency_system,fiscal_year,mod,national_credibility,standard_coin}.rs`,
  `event_record.rs`, `lib.rs`, `stats/bond_evidence.rs`, `fes-data/src/config/{credibility,defaults,fields,mod}.rs`,
  `examples/coinage_report.rs`.

Recorded-fixture tests I expect to fail, with the reason:

- `build::build_matches_turn0_world_hash` (turn0.json world hash): a new world component,
  `economy.credibility`, is added at build. `TURN0_KEYS` in `lib.rs` is updated in code.
- Any test pinning world hashes or saved bytes after year 1 (e.g. replay or golden fixtures,
  `fes-golden`): from the second year NPC groups move coins into national custody (the custody
  share is 0 in year 1), state bond interest carries the fiscal spread when fiscal credit is
  under 1.0, and trust below 1.0 moves the exchange rates.
- `web_fixtures` or any test listing the event types: `StandardCoinChanged` is a new event in
  `event_record.rs`.
- Tests that pinned the section list or versions of `agents.banks` / `economy.coinage`: both
  write their old versions unless a claim or a hoarded coin exists, so I expect none, but they
  were not run.

END OF REPORT

## Hand-over

Stopped on the lead's order of 2026-12-22 (Claude-only work moves to cloud sessions). Rework 1 code
and tests are committed as `fe7323a7 WIP C1: hand-over to cloud` on `claude/plan4c-c1`.

### Done (per rework-1.md)

- Blocker 1: `agents::banks::change_group_claim(world, group, nation, delta)` changes the claim and
  calls `bond_evidence::record_deposit`; pay-in, take-out (`national_credibility.rs`) and set-off
  (`bank_npc.rs`) all use it; `BankState::change_claim` is private. Test
  `credibility_custody::deposit_evidence_reconciles_with_group_claims` steps into year 2 and checks
  DEPOSITS closing = opening + issued - redeemed with row 7 = 0, and CUSTODY closing = national
  custody (last four quarters, the office keeps four).
- Finding 2: `FiscalYearEndSystem` removed; `fiscal_year::snapshot_year_end(ctx)` is called at the
  end of `pipeline::finish_turn` (after company tax, refunds, arrears; before `turn_opening::reset`),
  so still before the new year's mint. Group claim columns are synced there too (the GroupSystem
  sync block is gone). Plan EN/KO updated (lead decision mark). Tests
  `credibility_state::a_week_51_refund_that_empties_the_wallet_is_a_deficit_year` and
  `week_51_arrears_that_refill_the_wallet_make_a_sound_year` compare the wallet with a twin run
  (the journal of a quarter's last week is archived at turn end, so records cannot be read there).
- Finding 3: tests rewritten to drive `CreditSystem` (`served_interest`), `term::lose`,
  `PrivateBankSystem`, `CurrencySystem` and the mint's `StandardCoinChanged`; `set_deposit` keeps
  `national_custody` whole; `assert_full_reserve` added in the custody tests.
- Finding 4: `claims_at` returns `Option<i64>` (checked sum); `validate_custody` uses it;
  `Credibility::valid` checks standard fineness, trust 1..=1000, quality > 0, debt ratio permille
  and all non-negative fields; `WorldState::read_sections` fills empty claim columns
  (`restore_claim_columns`), and any other length is refused.
- Finding 5: `standard_coin` replaces when `value > value(current) + margin`. Value 50 stays draft.
- Finding 6: take-out refuses a group whose node is on another continent than the nation; test
  `a_claim_on_another_continent_stays_put`.
- Question 1: no capital move on set-off. Reason: set-off coins leave NationalCustody, not the
  Facility/Merchant purse; moving `facility_start` without cash would make phantom taxable profit;
  this matches `close_npc_loan` and `seize_merchant_cargo`.
- Item 7: set-off (merchant row + interest; claim at another nation untouched), netting at
  principal, S2 minimum-share and lowest-issuer tie on a two-nation continent (`TwoNations` test
  map in `tests/common/credibility.rs`), margin, config range refusals, save refusals (bank 9
  spoils, credibility 12 spoils, hoard).
- Item 8: `tests/credibility_properties.rs` with `fes_core::DetRandom`: full reserve, conservation
  and claim soundness each turn with random shares; custody move bounds; entrusted share and
  player cap; spread and relief monotone; quality/trust/premium ranges; `update_rates` never
  panics; save/load round trip with claims, drained and hoarded.

### Test state

`cargo check -p fes-sim --all-features --tests -j 4`: no warnings. `cargo fmt --all --check`: clean.
Last local run:
`cargo nextest run -p fes-sim --all-features --test integration --build-jobs 4 --no-fail-fast -E "test(/^credibility_/) | test(/coinage_ledger::/) | test(/private_banks_wallet::/)"`
→ `Summary [  30.212s] 120 tests run: 120 passed, 1215 skipped`.
All under `CARGO_TARGET_DIR=D:/FES-work/plan4c-target` and the lock script
`D:/FES-work/plan4c-c1-scripts/locked.sh`.

### Left

- Mutation checks for finding 3 (remove each covered production line, the named test must fail):
  not done. One was started (blank `record_deposit` in `change_group_claim` →
  `deposit_evidence_reconciles_with_group_claims`) and stopped before it ran; the source is restored.
- The `## Rework 1` section with commit hashes and the line `END OF REPORT R1` (this hand-over
  section covers its content; hashes: `fe7323a7`).
- FOR THE CLOUD (not run here): workspace clippy `-D warnings`; the default suite; neighbours of
  touched files: `private_banks*`, `systems_*` (the system list lost `economy.fiscal_year_end`:
  any test listing system ids may change), `pipeline`/`world_*`, `old_save`, `serde_roundtrip`,
  `save_load_run`, `replay`, `web_fixtures`, `build`, `coin_conservation`, `coinage*`. Recorded
  hashes after year 1 may move (claims now post to deposit evidence; snapshot moved to
  `finish_turn`).

HANDED OVER

## Rework 1

What changed per finding, the tests and the decisions are in `## Hand-over` above (section "Done");
the code is `fe7323a7`. What was left there is closed in the cloud:

- Mutation checks for finding 3 and the other reworked rules: each production line was removed in
  turn and the C1 filter run (`test(/^credibility_/) | test(/coinage_ledger::/) |
  test(/private_banks_wallet::/)`, 121 tests). Every named test failed with its line removed; the
  source was restored after each.

| Removed | Tests that failed |
|---|---|
| `record_deposit` in `change_group_claim` | `deposit_evidence_reconciles_with_group_claims` |
| the spread in `weekly_accrual` | `bond_interest_carries_the_spread`, `full_national_credibility_halves_the_spread`, `the_spread_uses_the_new_figure_from_week_one` |
| the write-off in `term::lose` | `loss_raises_the_custody_share_next_year` |
| `amount - custody` in `npc_deposits` | `group_pays_in_at_the_pace_of_its_placing` |
| the trust passed by `CurrencySystem` (always 1000) | `the_currency_system_reads_the_years_trust` |
| the mint publishing `StandardCoinChanged` | `the_mint_publishes_a_change_of_standard` |
| the cap in `player_part` | `a_player_spike_moves_the_year_by_one_capped_week`, `player_alone_adds_nothing`, `entrusted_share_and_the_player_cap`, `player_part_examples` |
| `is_player == 0` in `group_buys` | `the_player_never_lowers_the_figure` (as rewritten in cloud run 2) |
| `snapshot_year_end` in `finish_turn` | `a_week_51_refund_that_empties_the_wallet_is_a_deficit_year`, `week_51_arrears_that_refill_the_wallet_make_a_sound_year`, `snapshot_is_taken_before_the_new_years_mint`, `behind_now_is_copied_at_the_year_end` |
| the additive margin (multiplicative again) | `the_margin_is_added_to_the_current_value` |
| the continent guard in `take_out` | `a_claim_on_another_continent_stays_put`, `set_off_leaves_a_claim_at_another_nation` |

- Not covered by a mutation: `coin_base_never_goes_under_its_floor`. In C1 `update_credibility`
  calls `step_coin_base` only in a year without a debasement, where the base rises; the falling
  branch that reads the floor is reached by Task 3's debasement, so no C1 production line can be
  removed to fail it. The test still covers the pure function.
- Commits of rework 1: `fe7323a7` (code and tests), `82fec220` (report, order and review files).
- FOR THE CLOUD: done in `## Cloud run 1`.

END OF REPORT R1

## Cloud run 1

Cloud session, Linux, rustc 1.99.1, cargo-nextest 0.9.154, in `engine/`, on head `82fec220`.

Commands:

1. `cargo fmt --all --check`: clean.
2. `cargo clippy --workspace --all-features --all-targets -- -D warnings`: three kinds of error, all
   from the C1 change, fixed in `433db63` with no change of behaviour:
   - `needless_range_loop` twice in `economy/currency.rs` `update_rates` (iterators instead).
   - `too_many_lines` on `economy/standard_coin.rs` `refresh_standard` (split into
     `choose_standard` and `quality_and_trust`).
   - `too_many_lines` and two `excessive_nesting` in `examples/coinage_report.rs` (`fiscal_columns`
     helper).
   Clean after the fix.
3. `cargo nextest run -p fes-sim --all-features --test integration --no-fail-fast -E "test(/^credibility_/) | test(/coinage_ledger::/) | test(/private_banks_wallet::/)"`
   → `Summary [  30.403s] 120 tests run: 120 passed, 1215 skipped`
4. `cargo nextest run --workspace --all-features --no-fail-fast` (on `82fec220` plus the clippy fix)
   → `Summary [ 539.390s] 1930 tests run: 1928 passed (5 slow), 2 failed, 112 skipped`
   Started before the lead's correction on test scope arrived; let run to its end as ordered, not
   started again.

Failures:

- Caused by C1, technical error: none.
- Changed because the rules changed (not re-recorded, not edited):
  - `metals_pieces::crown_buys_pieces_only_at_its_bullion_target`
  - `metals_pieces::mint_buys_and_melts_a_cheap_piece`
  Both panic in the fixture, `tests/common/metals.rs:103` "the households have enough coins"
  (199,275,390 short). `metals_pieces.rs` `market(short = true, ..)` sets the continent's
  `path_target` to 1,000,000,000 to make the mint short and then lifts the wallet to 2000 over its
  target. Under T1 (`money_ledger::state_excess` reads `path_target`) the wallet target follows the
  path target, so the fixture now asks the households for about 199 million coins. The rule is the
  plan's; the 4m fixture needs another way to be "short" (a path target a little over the supply,
  or coins made for the wallet). Left for the lead to decide; the cause is read from the code, the
  tests were not run on the base.
  - The recorded fixtures the report expected to move (`build_matches_turn0_world_hash`,
    `web_fixtures`, replay) all passed in this run.
- Failing already on base `49ee4eed`: none seen (the base itself was not run here).

Commit: `433db63` (clippy fixes). Pushed with cloud run 2.

END OF CLOUD RUN 1

## Cloud run 2

Order 2 of the lead (local Antigravity re-review of `82fec220`). Each finding was checked against
the code first; all hold.

- BLOCKER (holds: `pipeline.rs` `begin_turn` → `open_quarter` → `succession::apply_roles` →
  `form_company` → `GroupTable::add`, while the columns were synced only in `finish_turn`).
  `agents::banks::sync_group_claims(world)` is the one helper; it runs after the opening assignment
  (`builder.rs` `pause_before_prehistory`), at the end of `begin_turn` and at the end of
  `finish_turn`. Test (crate unit test, where the formation fixture lives):
  `succession_tests::a_company_formed_at_the_opening_keeps_a_claim_save_loadable`: a group claim of
  50, a formation queued for week 26, `open_week()`, the group table grew, `save()` + `load()`
  succeeds, same world hash, same `BankState`. With the `begin_turn` sync removed it fails (the
  columns keep length 2 against 145 groups). The v10 formation test now shares its set-up with it
  (`queue_formation`), unchanged in what it asserts.
- MEDIUM (a): `snapshot_is_taken_before_the_new_years_mint` takes the wallet 1000 under its target
  (measured in the sample: week 51 receipts +114, the new year's mint lifts the excess by about
  35,000) and asserts the excess is >= 0 after the mint.
- MEDIUM (b): `the_player_never_lowers_the_figure` founds the player's company at the nation with
  5000 over its keep level and no custody, and asserts the week's share is unchanged. Fails when
  `group_buys` counts the player's group (mutation table above).
- MEDIUM (c): `BankState::read` refuses a version 7 section whose claims are all 0 (empty columns
  included; `version()` writes 7 only with a claim). `WorldState::load_section` calls
  `restore_claim_columns()` after `agents.banks` or `agents.groups`. `Credibility::valid` also
  checks `remint_gain`, `recoin_metal`, `start_supply`, `standard_minted`, `extra_pieces`
  non-negative (five more spoils in `a_save_with_bad_credibility_is_refused`).
- MEDIUM (d): new test `claim_columns_follow_the_group_table_from_turn_0`: a new world's columns
  are at the group table's length, a save and load of turn 0 gives an equal `BankState` and world
  hash, and each of the two sections loaded alone leaves it equal.
- Mutations of this order (same method as rework 1): no sync after the opening assignment and no
  restore in `load_section` each fail `claim_columns_follow_the_group_table_from_turn_0`; a version
  7 section without a claim read again fails `claims_are_saved_and_loaded`.

Commands (final tree, `a0267a5`):

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: clean.
- Package tests and neighbours of the touched files (no full suite, by the lead's correction):
  `cargo nextest run -p fes-sim --all-features --no-fail-fast -E "binary(integration) & (test(/^(credibility_|coinage|private_banks|systems_|pipeline|world_|old_save|serde_roundtrip|save_load_run|replay|web_fixtures|build|coin_conservation|metals|bank_commands|money_commands|start_money|input_store|deferred_settlement|agents_society)/)) | (kind(lib) & test(/hiring|banks|world::|pipeline|turn_opening|builder|credibility|currency|standard_coin|bond_evidence/))"`
  → `Summary [ 150.561s] 737 tests run: 735 passed, 2 failed, 1202 skipped`
- The C1 filter of cloud run 1 now runs 121 tests (one new), all passing on the unmutated tree.

Failures:

- Caused by C1, technical error: none.
- Changed because the rules changed: the same two `metals_pieces` tests as in cloud run 1.
- Baseline: none seen.

Not run: the full default suite on the final tree (waits for the lead's word), the long gate, any
10- or 30-year run, benches.

Commits: `433db63` (clippy fixes), `a0267a5` (order 2), both pushed to `origin claude/plan4c-c1`;
this report follows in its own commit.

END OF CLOUD RUN 2

## Cloud run 3

Order 3 of the lead, on head `d1cba20`.

1. The two `metals_pieces` tests. Only the fixture changed: `tests/metals_pieces.rs` `market(short
   = true, ..)` sets the continent's path target to the coin supply plus a tenth
   (`supply + supply / 10`) instead of 1,000,000,000. That is "short" by the rule itself
   (`metal_purchases::need`: the bullion target of the path is over the bullion held, so
   `gap_value > 0`), and the wallet target of T1 stays within the coins the households hold. The
   assertions of both tests are unchanged; no production code and nothing in
   `tests/common/metals.rs` was touched.
   `cargo nextest run -p fes-sim --all-features --test integration --no-fail-fast -E "test(/^metals_pieces::/)"`
   → `Summary [   0.855s] 4 tests run: 4 passed, 1332 skipped`
2. The two questions: closed as answered (set-off moves no capital; claim columns at the group
   table's length on load, built in order 2).
3. `cargo fmt --all --check`: clean. `cargo clippy --workspace --all-features --all-targets -- -D
   warnings`: clean. The package filter of cloud run 2 (same command):
   → `Summary [ 141.727s] 737 tests run: 737 passed, 1202 skipped`

Failures: none in any of the three lists.

Not run: the full default suite (waits for the review's PASS), the long gate, 10- or 30-year runs,
benches.

Questions for the user asked in the session and not in the report: none. One thing the lead
should know: this cloud session cannot send messages to the lead's local session (refused: the
session is not allowed to reach its owner's other sessions), so results reach the lead only through
this report, the pushed branch and the user. A draft pull request, number 23 against
`claude/plan4a-impl`, was opened for the branch in cloud run 2.

Commit: `d44228f` (fixture), pushed to `origin claude/plan4c-c1`; this report follows in its own commit.

END OF CLOUD RUN 3

## Cloud run 4

Order 4 of the lead (third review, `agy3-review.md`), on head `84f805ab`. Each finding was checked
against the code first; all hold.

**Blocker (holds).** Reproduced before the fix: after `preview_queued(FoundCompany)` in a year-1
world the `BankState` differs from the one before.

- Fix of the kind: `agents::banks::sync_group_claims` is the one place that states the invariant
  (both claim columns have exactly the group table's length) and keeps it. It now calls the new
  `BankState::fit_claims`, which grows, or drops rows past the table while they hold no claim. A row
  that holds a claim is never dropped; such a state keeps its length and the custody check refuses
  it at load.
- `WorldState::load_section` calls it after `agents.banks` and after `agents.groups`, so the columns
  are right after the second of the two in either order. This covers the preview's restore loop and
  the single-section loads of a replay.
- The full load keeps `restore_claim_columns` (fills empty columns only, once, after all sections),
  so a version 7 save with a wrong length is still refused, not repaired.
- The invariant is asserted (`debug_assert!(claims_fit(..))`) at the end of `begin_turn`,
  `finish_turn`, after the restore in `preview_queued`, and in the load after the custody check.
- Not chosen: one step after the whole restore. `load_section` has no "last section" for its
  callers, so every caller would have to remember the step.

Tests, both seen failing before the fix:

1. `credibility_custody::a_previewed_company_leaves_the_claim_columns_alone`: year-1 world, preview
   of `FoundCompany`, equal `BankState` and equal save bytes before and after, steps into year 2
   until a claim exists, save, load, equal hash.
2. `credibility_custody::claim_columns_fit_the_group_table_after_any_section_restore`: every pair of
   states (group table plain or one longer, claim or no claim; 4 x 4) in both orders of the two
   sections; the restored bank must equal the source's, columns at the table's length. It is
   exhaustive over these cases, not random.

Other preview commands: `FoundCompany` is the only player command that adds a group (searched
`src/commands`; the `add_wholesaler` in `trade/resale.rs` is in its test module). None removes one,
rows of the group table are never removed. So no further command is covered by test 1; test 2 does
not depend on the command.

**Medium (holds).** The section loop of `claim_columns_follow_the_group_table_from_turn_0` is
removed; test 2 replaces it and fails without either hook:

| Changed | Tests that failed (of 112 `credibility_` tests) |
|---|---|
| no `agents.groups` hook | `a_previewed_company_..`, `claim_columns_fit_..` |
| no `agents.banks` hook | `claim_columns_fit_..` |
| `fit_claims` never shrinks | `a_previewed_company_..`, `claim_columns_fit_..` |

**Low, taken.**

- `Coinage::read` refuses a version 4 section whose hoards are all 0 (tested in
  `hoarded_coins_are_saved_only_when_held_and_checked_at_load`).
- Version 7 `banks` section with non-empty claims that are all 0: refusal now tested
  (`claims_are_saved_and_loaded`).
- Doc comments: `state_debt_limit` names the path target; the stray line in
  `examples/coinage_report.rs` is back on `debt_ratio`.
- The save and load round trip over the turn of the year is partly covered by test 1 (save in year 2
  with a claim), not at the week 51 / 52 boundary itself.

**Low, left (for the lead).**

- `coinage_report::debt_ratio` does not clamp to 1000 (the simulation's does); report output only.
- No test yet for: a save exactly at the week 51 / turn 52 boundary; `bond_evidence` reconciliation at
  `Scope::World`, for `Period::Year`, and in a quarter with set-off and player deposits together;
  partial set-off with the interest split left on the loan, and merchant cargo not seized on a full
  set-off.

Commands (final tree):

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: clean.
- The package filter of cloud runs 2 and 3 (same command):
  → `Summary [ 153.536s] 739 tests run: 739 passed, 1202 skipped`
- Extra, before a last clean-up of test 2 that changed no check:
  `cargo nextest run -p fes-sim --all-features --no-fail-fast -E "test(/preview|player_commands|money_commands|metals_lots/)"`
  → `Summary [  20.413s] 81 tests run: 81 passed, 1860 skipped`

Failures: none in any of the three lists.

CI of pull request 23, not in the report before: the `engine` check is red on `d1cba20` and
`6696f08` from four C# parity tests in `fes-data/tests/config.rs` (`effective_values_match_csharp`,
`fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default`). The same four fail on the
base `claude/plan4a-impl` (`64f948b9`), and `nextest.toml` lists them as known-red; CI uses
`cargo test`, which does not read that filter and stops there. Said once on the pull request; no
change made.

Not run: the full default suite (waits for the lead's word), the long gate, 10- or 30-year runs,
benches.

Commit: `6b48013d`, pushed to `origin claude/plan4c-c1`; this report follows in its own commit.

END OF CLOUD RUN 4

## Cloud run 5

Order 5, after the fourth review (`agy4-review.md`, PASS).

**1. Medium, step replay (holds).** Test first:
`credibility_custody::a_turn_that_adds_a_group_beside_a_claim_replays` plays into year 2 until a claim
exists, queues `FoundCompany`, records the turn and replays it with nothing ported. Before the fix it
failed with `system:core.commands: world hash .. differs from recorded .. after resync`.

Fix: the invariant now holds at every step boundary, in one place. `pipeline::run_step` (one system,
then `sync_group_claims`) and `pipeline::dispatch_phase` (one phase's events, then the same) are used
by all three turn loops, `run_system` and the replay. No special case in the replay, no change at the
`GroupTable::add` callers. `sync_group_claims` returns at once, without a write, when the columns fit.
The group table can still be one row ahead inside a system that adds a group.

No test that runs in the default suite changed its result or hash. The recorded step files
(`replay::*`, `systems_finance_a`, `fes-golden` runner) are known-red and outside the default filter,
so they could not show a move. No fixture was re-recorded.

The sync after event dispatch has no test of its own; the test above covers the one after a system.

**2. Low 2.** `credibility_custody::a_claim_past_the_group_table_is_kept_and_refused`: a claim on the
row past the restored, shorter group table stays, and a save of that state is refused at load. With
the claim guard removed from `fit_claims` (unconditional shrink) it fails; the other four claim-column
tests run with it pass.

**3. Low 3 (holds).** `pay_out_loan` gives a national loan `capital_part` = the whole balance (no time
deposits behind it). The three subtractions in `credibility_custody.rs` are removed; no assertion
changed and the tests pass.

**4. Merge of `origin/claude/plan4a-impl` (`64f948b9`).** No conflict, and no file was changed on both
sides since `49ee4eed`, so both lanes' rules stand as written.

- `cargo fmt --all -- --check`: clean.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Package filter of cloud run 2 before the merge: `Summary [ 156.092s] 741 tests run: 741 passed, 1202 skipped`
- The same filter plus the library tests of the seed lane
  (`seed|investment|state_projects|subsidies|facility_basis|input_store`) on the merged tree:
  `Summary [ 174.445s] 791 tests run: 791 passed, 1186 skipped`

**5. Full default suite, once, on the merge commit `a2f8606e`** (`cargo nextest run --workspace --all-features`):

`Summary [ 482.135s] 1970 tests run: 1970 passed (4 slow), 112 skipped`

Failing tests: none. The two `metals_pieces` tests that failed in cloud run 1 pass. The C# parity
tests of `fes-data --test config` are among the skipped (default filter in `nextest.toml`).

CI of pull request 23 on `a2f8606e`: red from the same four C# parity tests only (`cargo test` does not
read that filter, and stops there).

Not run: the long gate, 10- or 30-year runs, benches.

Commits, pushed to `origin claude/plan4c-c1`: `e85b6aa0` (items 1 to 3), `a2f8606e` (merge); this report
follows in its own commit. Not joined into `claude/plan4a-impl`.

END OF CLOUD RUN 5
