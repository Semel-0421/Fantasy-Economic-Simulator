# seed-founding report (builder: Claude Opus 5.5, effort default)

Branch `claude/seed-founding`, cut from `49ee4eed`. Lead's later rule (D:/FES-work/briefs/test-place-order.md)
applied: only fmt, check and my own new tests ran here; clippy and wider tests are for the cloud.

## Commit
- `6fb3ba01` Seed founding: a new farm buys its first seed from goods on sale in reach.

## Design (what was built)
- `agents/production/job/seed.rs`: `ProductionJob::seed_needs / seed_cost / buy_seed`. The quote is
  `spend_in_reach` (the week's own reach test and cost); the purchase repeats `use_input`'s steps
  (own lots first, then `owned_inputs` + `consume_owned` + `buy_input` + `pay_haul`), but puts the units
  into the store (`add_under`) with a basis built from `input_basis` + road charge, after `set_store_caps`.
  `buy_input`/`input_basis` became `pub(super)`; no second purchase path.
- `agents/production/seed.rs`: `seed_cost` (read-only quote) and `buy_seed` run a production job over the
  world's taken columns (`TakenColumns::take/restore`) whose only lines are the site's
  (`lines::lines_of_one`, built by the same `Builder::add_facility` that `build_lines` now uses). A site may
  be the next row (not yet founded): its node/level/efficiency columns are appended for the job only.
  `is_seed` is shared with `InputStore::stock_recipe`.
- Amount: one run at level 1 at the facility's efficiency (new: `Fx::ONE`), less seed already in its store.
- Payment: the founder pays the seed coins into the facility (`Seeding`; reserve: `Subsidy`) with the start
  cash; the facility then buys. Haul goes to the facility node's households as for inputs. There are no
  purchase taxes on facility input purchases in the code (`buy_input` books none), so none are charged.

## Answer per path
- `Investment::found`: `seed_costs` prices every seed type at the node before weighing; a type whose seed is
  not in reach drops out in `weigh_new_facilities`; its cost includes the seed, so a group that cannot pay
  it does not take it (the next best project wins). `found_facility` takes `seed` within `cost`, pays it to
  the facility with the start cash and calls `buy_seed`.
- `Investment::repurpose`: same, per (facility, type) in `weigh_uses_of`; `repurpose` pays the seed into the
  facility after `change_use`/`consign_unused_store`/`withdraw_facility`, then buys. Construction payment is
  `cost - seed`.
- Prehistory boom (`apply_boom`, `boom`): at apply time `boom_seeds` prices 1..=count farms per (node, seed
  type); `boom_sites` takes at a node only as many farms as the reach's seed covers and adds their seed to
  the batch cost the group must afford, so a boom takes another place or type. Each founding re-quotes;
  one whose seed a neighbour in the same batch took is not founded; a boom with no founding left returns
  `None` as today with no candidate. **Own decision:** `can_apply` (planning, before any trade) stays
  without the seed test, so the planned event list and its draws are unchanged.
- `state_projects.rs`: `site_on_land` drops seed farm types whose seed is not in reach when the project is
  planned. At opening (`state_project_weeks` later) the reserve pays the seed with the start cash and the
  farm buys it. **Stopped part:** if the seed is gone by opening (or the reserve cannot pay), the farm opens
  without seed as before — the project's land work is already paid, so "not founded, nothing moves" cannot
  hold there without a new rule. See questions.
- `subsidies.rs`: `site` skips nodes whose seed is not in reach and counts the seed in the money test;
  `open_producer` pays the seed with the start cash (reserve, `Subsidy`) and buys it the same turn.
- Player (`commands/facility.rs`): unchanged. A player facility buys its seed in its weekly run like any
  input: from its own lots on the shelf (the player can consign grain under the facility's title) or from any
  eligible seller in reach, including the player's own lots (`eligible_owner`: `Account::Player(coin)` with the
  facility's continent's coin). Checked by reading `use_input`/`eligible_owner`, not by a test.

## Determinism
No new random draw; no existing draw moved. Quotes are pure reads (test `seed_costs_leave_the_world_unchanged`
and `without_seed_in_reach_the_quote_is_none_and_changes_nothing` compare save bytes).

## Does one run's seed keep a farm going?
grain_farm_e1: in 15 grain -> out 120 grain; store cap 8 weeks = 120. After its first run the harvest refills
the store to 120 before sale (`plan_seed`), so it keeps going. Risk in the **first** week only: on a detailed
node the output varies by ±10% (`production.variance_permille` 100) times the demand plan; at plan 1 a draw
above 1.0 needs up to 16.5 grain against 15 held, the rest must come from reach, else the farm bids and waits
a week. Not measured.

## Tests (focused, this PC, under the build lock)
`cargo nextest run -p fes-sim --lib --all-features --build-jobs 4 -E 'test(/seed_tests::|production::seed::tests::/) and not test(/free_seed1_year/)'`
`Summary [   1.331s] 12 tests run: 12 passed, 603 skipped`
Red first: with `buy_seed` removed from `found_facility`,
`a_founding_buys_one_runs_seed_from_the_seller_and_the_farm_runs` failed (`left: 0, right: 15`), then passed
restored. (The test was written after the code, then shown red by removing the purchase.)
`cargo fmt --all --check`: OK. `cargo check -p fes-sim --all-features --tests`: OK, no warnings.

## FOR THE CLOUD
Not run here:
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`.
- `agents::production::seed::tests::free_seed1_year_leaves_no_new_farm_without_seed` (data/free seed 1,
  prehistory + 52 weeks; may fail if a state farm opens without seed, see the stopped part; may come near
  the 5 min test timeout).
- Neighbouring tests: `agents::investment::*` (cap_tests, aid_tests), `agents::production::*`, `lines`,
  `input_store`, `start::history::*`, `state_projects`, `subsidies`, `stats::facility_basis::construction_tests`
  (passes `seed: 0`; if its sample type needs seed, `buy_seed` would find no money and panic), production job
  tests, and the whole default suite.
- Recorded fixtures expected to change: anything that pins a world hash or recorded steps after a founding or
  a prehistory boom of a seed type (fes-golden `check`, replay/step files, `build::*` world hash, any
  `seasons_baseline` hash). Reason: founding now moves seed goods and coins, and seedless farms are no longer
  founded, so the world differs from the recorded one. No fixture was re-recorded.

## Second part: city `bor_n1_r1_c1` (diagnosis only, no code)
Measured with a temporary probe (removed, not committed) on this branch, data/free seed 1, turns 26-85:
- **Guard:** `input_cost >= output_value`, not cash. Mill: in 585 / out 603 (t26, passes), 2,205 / 1,900 (t55),
  2,790 / 2,236 (t75). Malthouse: in 585-2,790 / out 181-184, always stopped. Porridge kitchen: 390 / 169,
  1,470 / 1,693, 1,860 / 553 — mostly stopped. Cash 5,261-11,730, never the limit.
- **Feedback:** with no grain on the shelf, the bids lift the city's Mid grain price from 13 (t26) to 49 (t55)
  and 62 (t75), base 10; that rise is what closes the guard.
- **Grain nearby:** `bor_n1_r1_c2` holds 2,018 -> 2,505 Mid grain on sale at price 3 (and `c2_v2` ~38),
  over a direct paved road c2->c1 of 2 turns, 3 a unit, fee 5. The city's facilities cannot buy it: input
  reach is the own node and its ancestors, and c2 is a sibling city.
- **Why no merchant brings it (likely, partly verified):** grain has no household class (`goods.csv`), so a
  merchant's value at c1 is only a wholesale dealer bid (`job_beyond.rs::stop_value`: `sale = price` only with
  household demand, else the wholesale bid); the facilities' `input_bid` is not a merchant buyer. The mill etc.
  posted no grain requests in the baseline; `spendable = cash - 4 * (upkeep + inputs)` falls to about 0 once the
  grain price rises (mill: 4 × 2,205 > 8,760). I did not check whether a grain wholesale bid exists at c1.
- **Smallest fix I would propose (not built):** let a merchant count a cell's open facility input bids as a
  buyer at the cell price (as household demand counts), or let requests use the reach price rather than the
  inflated own-cell price in `spendable`. Either needs the user's choice.

## Decisions taken on my own
1. Planning-time boom feasibility (`can_apply`) unchanged (why: no trade has happened then; keeps the event list).
2. State farm with seed gone at opening opens without seed (status quo) — flagged as a question.
3. Seed paid to the facility as `Seeding`/`Subsidy` with start cash, then bought by the facility (keeps one
   purchase path, payer = facility).
4. Repurpose quotes count seed already in the facility's store.
5. Haul on seed purchases is paid but not observed in the production accounts (like a store delivery); it is
   in the lot's basis.

## Questions for the user
1. State farmland whose seed is gone when the project opens: (a) open without seed as now, (b) keep the
   cleared land but no farm, or (c) wait week by week until seed is on sale?
2. City grain gap: which fix, if any (see above)?

## Not checked
Clippy; the 52-week check; neighbouring and default tests; recorded fixtures; player seed path by test;
first-week variance risk by measurement; merchant wholesale bids at c1; fullscale.

## Rework 1

Commits: `77233574` (code and tests), `524f49b2` (spec line, EN and KO). Builder: Claude Opus 5.5.

### Per finding

**1. Boom batch (CRITICAL): holds; fixed.** The review is right. `boom_seeds` quoted each place alone
on the unchanged world, and `apply_boom` founded without checking the group's cash again.
- `seed_cost` now takes a `SeedTaken` ledger (units already promised, by cell). `boom_sites` quotes
  every slot of a type's batch on one ledger, so two places never count the same lots. A node takes
  only as many farms as the ledger leaves seed for. `BoomSeeds` and `boom_seeds` are gone.
- `apply_boom` founds one place at a time through `found_facility`. That function now checks the
  seed and the group's live cash itself (point 2).
- If a place cannot be founded, the rest of the target goes to `boom(ctx, region, rest, true)`,
  which takes another place or type. The loop stops when a plan founds nothing, so it cannot run
  forever.
- If the first plan founds nothing, the boom returns `None` and nothing has moved, as before.
- The planning-time `can_apply` is unchanged (`boom(.., 2, false)`). The random draws are unchanged:
  only `count`.
- Asserts in `buy_input`/`buy_seed` cannot be reached in play. `production::seed::buy_seed` returns
  `None` and changes nothing when the seed is not in reach or the facility cannot pay its quote.
  Every caller checks first; a `debug_assert` checks that what was spent equals the quote.

**2. `found_facility` trusted `Founding.seed` (HIGH): holds; fixed.**
- `Founding` has no `seed` field any more. `cost` is the building, the plot and the start cash.
- `found_facility` calls the new `investment::founding_cost`, which gives the live seed quote and the
  family stake. It returns `None` and changes nothing unless the group's cash covers cost + seed +
  stake.
- The `stats::facility_basis` construction test now founds the first standing type without seed.
  It tests construction accounting, not seed. It passes.

**3. Cost of a quote (HIGH): holds; fixed.**
- The quote is a read of the world. It takes the seed line's sources from the new
  `lines::input_sources` (the input half of `add_grade_markets`, now shared by `build_lines`), then
  per cell `MarketStore::buyable_units` with `sells_to` (the job's `eligible_owner` read from the
  world) and `InputStore::held`.
- It builds no production job, uses no `TakenColumns` and clones no columns. It does not scan all
  facilities.
- Cost per quote: about 4 grades × the node's ancestor chain cells, each walking its lots.
- The purchase (`buy_seed`, once per founding) still runs the job over the taken columns, but:
  - it no longer clones facility columns (the facility already exists);
  - `lines_of_one` no longer scans facilities (`facility_uses` is only for output markets, which a
    seed purchase does not read; documented on the function).
- Investment quotes no seed when the group's cash is ≤ 0. It quotes only types whose other costs the
  cash covers. An unquoted seed type is out (`SeedCosts::new_type/use_of` default to `None` for a
  seed type).
- **Fullscale quote count: not measured.** That needs a fullscale run to week 52, which the test
  rules of this PC do not allow. Upper bound from data and code for a new-year turn:
  - data/fullscale has 1,250 villages and 2 seed types per era (`grain_farm`, `produce_farm`);
  - investment: at most 1,250 × 2 passes × 2 types = 5,000 new-type quotes, only where land is free,
    the type is `wanted` and the group can pay the rest, plus at most one per seed type for each
    repurposable facility of the group;
  - subsidies: at most one per town of a nation whose policy good is grain or produce
    (≤ 2 policies × 25 nations);
  - state: ≤ 2 per nation.
  The count needs a counter run in the cloud if the lead wants the figure.

**4. State-farm waiting (MEDIUM): decided by the lead; built.**
- `finish()` asks `opening_seed` before it removes the project or changes land, families or cash.
  `opening_seed` checks the seed quote and that the reserve covers start + seed + stake.
- On `None` the project stays and is tried again next week. A type without seed opens as today.
- **Own decision:** a waiting project keeps `done_turn >= 0`, so `next_to_start` holds back the
  nation's next project while the farm waits. This is the smallest change, but a nation whose seed
  never comes back builds nothing more. See question 3.
- 4.3 (`neediest_land` ignores seed): not changed. On shipped data `fibre_farm` always fits plains
  without seed. On custom data where every farm needs seed, a seedless neediest village drops that
  year's farmland project.

**5. Other findings.**
- `wanted()` checks only the nearest exact-grade cell: pre-existing, left as is.
- Haul on seed purchases is not in `ProductionEvidence`: as before (decision 5 of the first report).
- A legacy save with negative facility cash: `buy_seed` now returns `None` for a facility that
  cannot pay, so nothing panics.
- `request_store_cap_weeks == 0`: `seed_cost` returns `None` for a seed type (a store that may hold
  no seed cannot be seeded), so `stock_seed`'s assert cannot be reached.
- Player path wording: the review is right; my first report was wrong. `ConsignGoods` consigns under
  `Account::Player(continent)`, not under the facility. The player's farm buys that lot through
  `eligible_owner` with its own cash (funded by `MoveFacilityCash`).

**6. Test audit.**
- Tightened tests:
  - the boom pricing test is now exact on a one-node region;
  - "without seed" asserts at `boom_sites` level that the type fits without the seed test and does
    not fit with it;
  - the subsidy test asserts the site exists (no `if site >= 0`);
  - `seed_costs_leave_the_world_unchanged` quotes both new types and changes of use, with a real
    group.
- Not tightened: `farmland_without_seed_in_reach_takes_no_farm_needing_it` can still pass if
  another type would win anyway.
- Still without a test: end-to-end `invest()` with fallback and bonds; haul > 0 basis and tax;
  group-statement books; the player seed path. These are listed for the cloud below.

### New and rewritten tests
- Property tests on `DetRandom`, no new dependency:
  - `a_founding_moves_its_quote_or_nothing_on_random_shelves` (8 cases: random sellers and cells in
    reach, cash = quote − 2..+2). It checks coins and goods are conserved, cost paid = quote, the
    facility holds exactly one run with start cash, or else no change at all (save bytes).
  - `two_foundings_on_one_market_never_buy_the_same_lot` (6 cases: two places sharing a cell, need to
    2·need+1 units). The batch quote counts lots once, the second founding stands only with two runs
    on sale, units sold = units held, and goods are conserved.
- Other new tests:
  - `a_founding_without_seed_or_money_changes_nothing`;
  - `a_boom_quotes_shared_lots_once`;
  - `an_applied_boom_seeds_every_farm_it_founds` (end to end `apply_boom`, conservation);
  - `a_state_farm_waits_for_its_seed`.
- Red first: these tests were written after the code. `a_boom_quotes_shared_lots_once` covers what
  the review saw fail (the old `boom_seeds` quoted each place alone). I did not run it against the
  old code.

### Commands and output (this PC, under the build lock)
- `cargo fmt --all --check`: OK.
- `cargo check -p fes-sim --all-features --lib --tests`: no errors, no warnings.
- `cargo nextest run -p fes-sim --lib --all-features --build-jobs 4 -E 'test(/seed_tests::|production::seed::tests::|construction_tests::|investment::cap_tests::/) and not test(/free_seed1_year/)'`
  - first run: `Summary [   9.156s] 21 tests run: 20 passed, 1 failed, 600 skipped`. The failure was
    `seed_costs_leave_the_world_unchanged`: the new "both kinds quoted" check found no farm wanted at
    the village. I fixed the test set-up (dear grain), not the code.
  - final run: `Summary [   8.165s] 21 tests run: 21 passed, 600 skipped`.

### FOR THE CLOUD (rework 1)
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`.
- `agents::production::seed::tests::free_seed1_year_leaves_no_new_farm_without_seed` (data/free
  seed 1, prehistory + 52 weeks). A waiting state farm is not founded, so it no longer breaks this
  test.
- Neighbouring tests the change touches:
  - `agents::investment::aid_tests`;
  - `agents::production::*` (job tests; `lines` now has `input_sources` and a `lines_of_one` without
    the facility scan);
  - `agents::input_store`;
  - `agents::start::history::*` and prehistory integration tests (boom choices change);
  - `agents::state_projects::*` and `agents::subsidies::*` beyond the seed tests;
  - integration tests that found facilities.
- Behaviour that changes for types without seed:
  - `found_facility` now refuses a group that cannot pay building + plot + start + stake;
  - a boom place whose live land price beats its plan passes to another place or type.
  Both used to underfund the facility (`payable` clamps).
- Recorded fixtures expected to fail: fes-golden `check`, replay and step files, `build::*` world
  hashes and any seasons-baseline hash. Reasons:
  - seed purchases and seedless foundings change the world;
  - boom places and types change;
  - state farms now wait.
  No fixture was re-recorded.
- The fullscale new-year quote count (point 3), if the lead wants the measured figure.

### Questions for the user (rework 1)
3. A state farm waiting for seed holds back that nation's next state project (roads, harbours,
   mines). Should it (as built), or should a waiting farm let the next project start?

END OF REPORT R1

## Rework 2

Commit `6d5d2dea` (code, tests, spec lines EN and KO). Builder: Claude Opus 5.5.

### Per finding
1. **Waiting state farm blocked its nation (blocker 1): holds; fixed as the lead decided.**
   - `next_to_start` now holds back only a project still under construction (`turn < done_turn`). A
     finished farm waiting for seed is skipped.
   - `plan` (new year) drops a farm that has been waiting since an earlier week. That frees its land
     count (`land_projects_at`) and its cap room. The work already paid is not refunded.
   - The spec line (EN and KO) records this as the lead's decision, pending the user's word.
2. **Repurpose on negative legacy cash (blocker 2): holds; fixed.**
   - `seed_costs` drops a seed type with a quote above 0 for a facility whose cash is below 0. The
     next best project can win.
   - `seed_still_quoted` refuses such a project before any bond, transfer or change of use.
   - After these checks, `buy_seed` gets `Some` in `repurpose`. The `debug_assert` there cannot be
     reached from a loaded save.
3. **`<` at exact cash: holds; fixed** (`<=` at both places). Test at exact cash and one coin less.
4. **Narrow API (low):**
   - `SeedSite` carries a `level`. A new site and a change of use quote level 1. `buy_seed` quotes
     the facility as it stands, at its own level, as the job buys it. Tested at level 2.
   - `SeedTaken` doc: only new sites may share a ledger. A `debug_assert` enforces it (a
     `should_panic` test). Several seed lines of one good now see the units taken by earlier lines.
   - `SubsidySystem::site` quotes only after `can_build(cost + plot)` passes.
   - Not changed: `boom` still recomputes `boom_sites` for each poorer investor (cost only).
   - Boom retry: when a founding of the plan fails, the rest goes only to other places of the same
     type for the same group (`found_places`). If no such place can be paid, the boom keeps what it
     founded, which may be fewer than planned or fewer than `facilities_min`.
   - That case cannot happen on a fresh plan: `boom_sites` prices each place exactly as
     `found_facility` checks it (plots in turn, the batch's seed ledger, each node's family stake).
     Test `a_failed_founding_never_mixes_types` forces it (cash for one farm of two): one farm, same
     type.
5. **Tests the review listed:**
   - Tightened:
     - farmland: a nation takes the grain farm with seed, then another type without it, on the same
       land;
     - applied boom: two villages on a shared cell; asserts grain farms only, at least
       `facilities_min`, seed held, conservation;
     - `free_seed1_year`: asserts at least one new seed farm.
   - Added:
     - waiting on a poor reserve;
     - the next project starting while a farm waits;
     - giving up at the new year;
     - negative-cash repurpose;
     - exact cash;
     - level-two purchase.
   - Still not covered: end-to-end `invest()` with bonds and fallback; haul > 0 basis and tax books;
     the subsidy cash boundary; the player seed path.

### Tests (this PC, under the build lock)
`cargo nextest run -p fes-sim --lib --all-features --build-jobs 4 -E 'test(/seed_tests::|production::seed::tests::|construction_tests::|investment::cap_tests::/) and not test(/free_seed1_year/)'`
`Summary [  11.025s] 28 tests run: 28 passed, 600 skipped`. No compile errors or warnings in that
build. `cargo fmt --all --check`: OK.

### FOR THE CLOUD (rework 2)
- Everything listed for rework 1.
- `free_seed1_year_leaves_no_new_farm_without_seed` now fails if no seed farm was founded in that
  year.
- State project tests outside the seed tests: `next_to_start` and `plan` changed.
- Recorded fixtures: state projects now start while a farm waits, so expect more changes.

## Hand-over

By the user's order (2026-12-22, via the lead): Claude-only work moves to cloud sessions.
- **Done:** rework 1 and rework 2 are fully built and committed:
  - `6fb3ba01`, `77233574`, `524f49b2`: the first build and rework 1;
  - `6d5d2dea`: rework 2.
  The focused tests are green (28 passed).
- **Left of the order:**
  - the opposite-side review of rework 2;
  - in the cloud: clippy, `free_seed1_year_leaves_no_new_farm_without_seed`, the neighbouring tests
    and the default suite;
  - the fullscale new-year quote count;
  - the missing tests listed under Rework 2, point 5;
  - the user's word on the state-farm decision and on the city grain fix (questions above).
- **Does not compile or fails:** nothing known. Everything compiles; the focused tests pass. Not
  run: clippy and the wider tests.
- **Commands used:**
  - every command ran from `engine/` under `D:/FES-work/build.lock` with
    `CARGO_TARGET_DIR=D:/FES-work/seasons-target`;
  - `cargo fmt --all`; `cargo fmt --all --check`;
  - `cargo check -p fes-sim --all-features --lib --tests`;
  - the nextest command above.

HANDED OVER

## Cloud run 1

Cloud session, branch `claude/seed-founding` from head `0b78497c`. Toolchain 1.99.1 (the pinned one),
cargo-nextest 0.9.154, 4 cores, every command from `engine/`.

### 1. fmt and clippy
- `cargo fmt --all --check`: OK on `0b78497c`.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: 9 errors on `0b78497c`,
  all in this change: 7 `excessive_nesting` (`investment.rs` `seed_costs` twice,
  `production/job/seed.rs` `buy_seed` three times, `start/history/effects.rs` `boom_sites`,
  `state_projects.rs` `site_on_land`), 1 `too_many_lines` (`production/seed.rs` `with_job`,
  90/80), 1 `unnecessary_lazy_evaluations` (`investment/seed_tests.rs`).
- Fixed in `86554805` without a change of behaviour: `seed_costs` split into `new_seed_costs`,
  `use_seed_costs` and `seed_quote`; `buy_seed` hands each line to `buy_seed_line`; the boom's
  quotes are a `map_while`; `with_job` takes its parameters from `seed_params`.
- After the fix both commands pass with no output.

### 2. Tests
- Seed tests, with the one-year test:
  `cargo nextest run -p fes-sim --lib --all-features -E 'test(/seed_tests::|production::seed::tests::|construction_tests::|investment::cap_tests::/)' --no-fail-fast`
  `Summary [  12.133s] 29 tests run: 29 passed, 599 skipped`
  `agents::production::seed::tests::free_seed1_year_leaves_no_new_farm_without_seed` passed
  (about 11 s here).
- Default suite on `86554805`:
  `cargo nextest run --workspace --all-features --no-fail-fast`
  `Summary [ 416.866s] 1871 tests run: 1871 passed (5 slow), 112 skipped`
  It was started before the lead's correction (no full suite before the review passes) arrived
  and was left to finish, as the correction says. It was not run again: the commit after it
  (`febf171a`) had only the focused run under Cloud run 2.
- Failures caused by the change and a technical error: none.
- Recorded values that change because the rules changed: none failed. The default profile leaves
  out the recorded step files, the recorded start and the fes-golden runner checks (see
  `engine/.config/nextest.toml`), so the fixtures the earlier reports expect to differ were not
  compared. Nothing was re-recorded.
- Failing already on base `49ee4eed`: none to list (nothing failed, so the base was not run).

### 3. Tests the report listed as missing (Rework 2, point 5), in `febf171a`
- End to end `invest()`: `invest_founds_the_seeded_farm_or_falls_back` (cash for exactly the farm
  and its seed: founded and seeded, group left with its start cash; one coin short: no farm; no
  seed on sale: no type with seed) and `invest_raises_the_seed_in_bonds` (500 coins short: raised
  in bonds from another group of the nation, farm seeded). Coins and goods conserved in each.
  **Not reached through `invest()`:** the drop by the quote alone. With no seed on the nearest
  cell `wanted()` already drops the farm, so the quote's `None` only decides when the shelf holds
  seed the farm may not buy; `weighing_prices_a_farms_seed_and_drops_it_without_seed` covers that
  step at `weigh_new_facilities`.
- Haul above 0: `seed_over_a_road_pays_the_road_and_carries_it_in_its_cost` (quote = units ×
  (price + road); seller paid the price; the lot's book and group cost hold the road; no separate
  tax cost; the households get exactly the road's charge more than in the same founding without a
  road). The company-tax books of a taxpaying group are not asserted beyond `basis.tax == None`.
- Subsidy money test: `a_subsidised_site_needs_the_money_for_its_seed_to_the_coin` (excess equal
  to cost + plot + seed: the site; one coin less: not that site).
- Player path: `a_players_farm_buys_the_seed_the_player_put_on_sale` (`RepurposeFacility`,
  `ConsignGoods`, `MoveFacilityCash`, one `step()`: no seed with the change of use; the farm's
  week buys the player's lot and holds seed).

### 4. Fullscale quote count
Not measured: the lead's correction drops it until the join. No counter was added.

### 5. Commits
- `86554805` clippy.
- `febf171a` the missing tests (and the Cloud run 2 changes, which touch the same files).

END OF CLOUD RUN 1

## Cloud run 2

The lead's order 2 (local re-review of `0b78497c`). Commit `febf171a`.

### Blocker: change of use on negative cash with a seed quote of 0 — holds; fixed
- Checked: `production/seed.rs` `buy_seed` returned `None` whenever `cash[f] < quote`; with a
  cash of -100 and a quote of 0 that is true, and `repurpose`'s `debug_assert_eq!` fails.
- Fix at the root: the cash check applies only when `quote > 0`. Rework 2's guards in
  `seed_costs` and `seed_still_quoted` (`quote > 0` on a negative cash is out) stay as they are.
- The zero-quote path: `job.buy_seed` sets the store caps first, then takes the facility's own
  lots off the shelf into the store; with the seed already held it buys nothing. Both tested.
- Tests (red first: with the fix removed both fail on `left: None, right: Some(0)` at the
  `debug_assert_eq!` in `repurpose`):
  - `negative_cash_with_seed_held_converts_and_keeps_its_seed`;
  - `negative_cash_with_own_lots_on_the_shelf_converts_and_stores_them`.
  Each goes through `seed_costs` (weighed at `Some(0)`), `seed_still_quoted` and `repurpose`, and
  ends with exactly one run of seed in the store, a store cap that holds it, cash still -100, the
  other seller's lots untouched, coins and goods conserved.

### Low findings
- `Opener::site` (`subsidies.rs`): holds. Now `&self`; the `nation_nodes.clone()` is gone.
- `Planner::site` and `site_on_land` (`state_projects.rs`): hold. Now `&self`. There was no
  `nation_nodes.clone()` in that file (`state_projects.rs:129` already returns a slice).
- `boom` (`effects.rs`): holds. A type's `boom_sites` is computed at most once, when first asked,
  and reused for each poorer investor. Same order, same result, no draw.
- Several seed lines of one base good: holds. `seed_cost` now keeps the own lots an earlier line
  took and takes them off the next line's own units. Test
  `two_seed_lines_of_one_good_count_own_lots_once` (a recipe with the seed line twice; red first:
  `left: Some(0), right: Some(120)`). Only the quote is tested; no shipped recipe has two seed
  lines, and the purchase with such a recipe was not run.

### Commands and output
- `cargo fmt --all --check`: OK.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: OK (two findings in the
  new code fixed before the commit: a type alias `BoomSites`, a `clone` on a `Copy` line).
- Seed tests, the one-year test and the neighbouring tests of the files touched:
  `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/seed_tests::|production::seed::tests::|construction_tests::|agents::investment::|agents::production::|agents::input_store|agents::start::history|agents::state_projects|agents::subsidies|stats::facility_basis/) | (binary_id(=fes-sim::integration) & test(/^(history_events|prehistory|input_store|systems_finance_b|systems_finance_c|terrain|player_commands)::/))'`
  `Summary [  54.729s] 190 tests run: 190 passed, 1696 skipped`
- Not run on `febf171a`: the full default suite (waits for the lead's word), the long gate,
  fullscale.

END OF CLOUD RUN 2

## Cloud run 3

The lead's order 3 (fourth review of `59022b20`: PASS). Commit `3103a18c`, test only.

### 1. The negative-cash refusal test
- Holds: in `a_change_of_use_on_negative_cash_is_not_taken` the project carried `seed: 1` while
  the live quote is about 3000, so `seed_still_quoted` refused it on the quote alone and the
  guard on the facility's cash was not exercised.
- The test now takes the live quote (`seed_quote` of the facility as the farm) as `project.seed`,
  with the cost a weighed project would carry. No production code changed.
- Red with the guard removed (`investment.rs`, `project.seed > 0 && cash[f] < 0`):
  `panicked at fes-sim/src/agents/investment/seed_tests.rs:255:9: and refused before anything moves`,
  `Summary [   0.262s] 1 test run: 0 passed, 1 failed, 635 skipped`.
- Green with it: `Summary [   0.352s] 1 test run: 1 passed, 635 skipped`.

### 2. Full default suite, once, on `3103a18c`
- `cargo fmt --all --check`: OK.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: OK.
- `cargo nextest run --workspace --all-features --no-fail-fast`:
  `Summary [ 447.564s] 1879 tests run: 1879 passed (4 slow), 112 skipped`
- Failures: none, so nothing was fixed or left. Not run: the long gate, fullscale, benches.
  No fixture was re-recorded.

### 3. CI on PR 21 (reported, not fixed)
- The `engine` job fails at `cargo test --all-features` on `59022b20` and `3103a18c`:
  `fes-data --test config`, 4 tests (`effective_values_match_csharp`, `fields_match_csharp`,
  `hash_matches_csharp`, `missing_key_takes_default`; first message: effective value of
  `bank.deposit_interest_permille`, left `None`, right `Some("fx:1311")`). The later steps
  (fes-golden checks) were skipped.
- Not this change's: the branch does not touch `engine/fes-data` or `data`; the same 4 tests fail
  on base `49ee4eed` (`cargo test -p fes-data --all-features --test config`:
  `test result: FAILED. 20 passed; 4 failed`). They are the C# reference parity tests that
  `engine/.config/nextest.toml` leaves out of the default profile as known-red; CI runs
  `cargo test`, which does not read that filter.

PR 21 stays a draft; not merged.

END OF CLOUD RUN 3
