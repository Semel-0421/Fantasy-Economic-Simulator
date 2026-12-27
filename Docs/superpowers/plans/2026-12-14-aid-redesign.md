# Aid Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every recipe at most one aid, make a necessity's aid raise grade and every other aid add volume, and let owner habit and two state policies decide who buys.

**Architecture:** Two tasks, one commit each. Task 1 covers the spec's stages 1 and 2: the data change, a loader check, an aid kind derived at load, a grade-up share in output planning and one profit test in the production job. Task 2 covers stage 3: a habit column on owner groups and two aid policies beside the product subsidies. Each task is built part by part, test first, and committed once when all its parts pass.

**Tech Stack:** Rust workspace under `engine/` (`fes-data`, `fes-sim`, `fes-save`), CSV data under `data/free` and `data/fullscale`.

**Spec:** `Docs/superpowers/specs/2026-12-14-aid-redesign-design.md` (Korean copy beside it). Read it first.

## Global Constraints

- **Order beside Plan 4 (user, 2026-12-14).** Plan 4 runs as packages on lanes (`Docs/superpowers/plans/2026-12-14-plan4-execution.md`, commit `b23ad1d` on `claude/dreamy-spence-344580` when this was written; read sections 1, 5 and 6). This plan is a lane of its own beside them:
  - **Task 1** starts from the accepted commit of Plan 3 step 14 on `codex/plan3-impl`, the base of package A1, on branch `claude/aid-redesign`. It must be committed and verified before package B2 starts: B2 and B3 change the same step of the production job and the same recipe file. Lane B's integrator merges Task 1's commit in before B2's first step (the `metals_report` baseline), so that baseline already holds the new aids. If B2 has started when Task 1 is ready, stop and ask the Planner.
  - **Task 2** starts from the commit of milestone M2 and is built beside lane C. It changes `agents/groups.rs` and `agents/subsidies.rs`, which package A2 changes, and reads the wallet's excess, which package C1 changes; 4c's integrator merges it before milestone M3.
  - Do not start either task before its base exists.
- **Shared files.** Both `config.csv`, the config field and default files, `tests/serde_roundtrip.rs` and `tests/build.rs` (world hash and key set) are integrator's files of Plan 4 (execution file, section 6). Add this plan's keys and columns as lines of their own, and list every byte-pinned expectation changed in the commit body; the integrator regenerates them on the merged tree.
- **Names.** File and function names below were read from `codex/plan3-impl` at `aa11298`; if one is gone or renamed, find its successor and say so in the commit body. If the behaviour it had is gone, stop and ask the Planner.
- Task 1, then Task 2. Stop after Task 1 when told to. Inside a task, build the parts in order; do not commit between parts.
- Determinism: only `DetRandom` keyed by the world seed. No wall clock, no hash-map iteration order.
- Golden hashes change; equality is not a gate. Fixtures are re-recorded at Plan 4's milestones M2 and M3, not per task. A test that cannot pass until then is named in the commit body.
- Old saves must load: every group customary, no aid policies.
- Gates before each of the two commits, from `engine/`: `cargo fmt --check`, the package gate of the Plan 4 execution file (section 1), plus `cargo test -p fes-data`, the production job's unit tests and every test file this task changes. The full suite takes 85 minutes or more and is left to the milestone gate.
- Commit by path only (`git commit -m "..." -- <paths>`). Never commit `Packages/` or `ProjectSettings/`. Do not push.
- Placeholder numbers are copied from the spec as written. Do not tune them.
- Roles for this plan (user, 2026-12-14): Claude builds, because Codex's usage limit is short; Codex verifies each task's commit through Orca before the next task starts. The verifier gets the spec, this plan and the commit, not the builder's summary. The pre-push check by Copilot is blocked by account policy, so Codex's check stands in for it on this plan only.

## Review Focus

1. A recipe with no aid line (three barrel-only recipes after stage 1) under an aid mandate: nothing is bought, nothing panics. Test in Task 2 part C.
2. A quality recipe whose higher grade has no market from that node: nothing moves up, the profit test sees zero gain, the aid is not bought. Test in Task 1 part E.
3. A facility with cash for its inputs but not for the aid: it runs unaided and does not bid. Test in Task 1 part E.
4. The week's subsidy room runs out part-way through the facilities: later ones pay full price and the profit test uses the full price. Test in Task 2 part C.
5. A save written before stage 3: loads with customary groups and no policies, and a year runs. Test in Task 2 part A.
   Since the stock market package old saves are refused whole; the test reads the two old sections on their own and checks the refusal.

---

## Task 1: Data, aid kinds and the profit test (spec stages 1 and 2)

### Part A: One aid per recipe

**Files:**
- Modify: `data/free/recipes.csv`, `data/fullscale/recipes.csv`
- Modify: `engine/fes-data/src/database.rs` (recipe loading, near the `role` match)
- Test: `engine/fes-data/tests/database.rs`

**Interfaces:**
- Produces: `RecipeDef.aids` keeps its type (`Vec<RecipeLine>`) and now holds 0 or 1 line.

- [ ] **Step 1: Write the failing tests** in `engine/fes-data/tests/database.rs`:
  - `a_recipe_with_two_aids_is_rejected`: a two-`aid` recipe fails to load with a message that contains `has more than one aid` and the recipe key.
  - `shipped_recipes_have_one_aid_at_most`: for `data/free` and `data/fullscale`, every recipe has `aids.len() <= 1`; exactly 232 recipes have an aid; `mill_gear` is the aid of 60 recipes and `hand_tools` of 21; no recipe has `grain`, `produce` or `barrels` as an aid; `grain_farm_e1` has input `grain` 15 and `pickler_e2` has input `barrels`.
- [ ] **Step 2: Run** `cargo test -p fes-data --test database` and see both fail.
- [ ] **Step 3: Edit both `recipes.csv` files.** Change role `aid` to `in` on every `grain`, `produce` and `barrels` line that is an aid. Delete the `hand_tools` aid line of every recipe that also has a `mill_gear` aid line. Quantities stay. Rewrite the header comment's role sentence to: `role: in|aid|out; a recipe has at most one aid; a quantity aid is bought for more output, a quality aid for a higher grade (DEC-081, aid redesign)`.
- [ ] **Step 4: Add the loader check**: after a recipe's lines are read, more than one `aid` line is an error `recipes.csv: recipe '<key>' has more than one aid.`
- [ ] **Step 5: Run** `cargo test -p fes-data -p fes-sim`. Fix tests elsewhere that built two-aid recipes or relied on seed being an aid.

### Part B: A facility keeps its own seed

**Files:**
- Modify: `engine/fes-sim/src/agents/production/job/output.rs` (where planned outputs are stored or consigned), `engine/fes-sim/src/agents/input_store.rs` (`at_start`)
- Test: `engine/fes-sim/tests/input_store.rs`

**Interfaces:**
- Consumes: `InputStore::{held, cap, add_with_basis}`.
- Produces: no new public names.

- [ ] **Step 1: Write the failing tests**:
  - `a_farm_refills_its_seed_from_its_own_harvest`: one `grain_farm_e1`, market grain stock 0, seed slot holding one week's need. Run 52 weeks. It produces every week, and each week the slot is back at its cap before any grain reaches the market.
  - `a_new_world_starts_with_full_seed_slots`: after `InputStore::at_start`, each facility's slot for an input of its own first output's base good is at its cap.
- [ ] **Step 2: Run** `cargo test -p fes-sim --test input_store` and see them fail.
- [ ] **Step 3: Implement.** When a facility's output of base good `b` is planned and one of its `in` lines is a good of base `b`, move output into that slot up to the cap, at production cost as basis, before storage or consignment. Any grade of `b` the line accepts may go in, lowest grade first.
- [ ] **Step 4: Run** this part's tests and see them pass.

### Part C: Aid kind and its config value

**Files:**
- Modify: `engine/fes-data/src/defs.rs`, `engine/fes-data/src/database.rs`, `engine/fes-data/src/config/{fields.rs,defaults.rs,migration_and_investment.rs,parity.rs}`
- Modify: `data/free/config.csv`, `data/fullscale/config.csv`
- Test: `engine/fes-data/tests/database.rs`, `engine/fes-data/tests/config.rs`

**Interfaces:**
- Produces:
  - `pub enum AidKind { None, Quantity, Quality }` in `defs.rs`; `RecipeDef.aid_kind: AidKind`.
  - `SimulationConfig.facility_aided_grade_up: Fx`, key `facility.aided_grade_up_permille`, default 200, allowed 0..=1000.

- [ ] **Step 1: Write the failing tests**:
  - `aid_kind_follows_the_first_output`: `bakery_e2` (first output `bread`, class `necessity`) is `Quality`; `goldsmith_e2` (class `luxury`) is `Quantity`; `grain_farm_e1` (class empty) is `Quantity`; `bakery_e1`, which has no aid, is `None`.
  - In `config.rs`: `("facility.aided_grade_up_permille,1001", "facility.aided_grade_up_permille must be within 0..1000.")` and the default reads 200.
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.** `aid_kind` is `None` without an aid line, `Quality` when the first `out` line's good has class `necessity`, else `Quantity`. Add the config key to both `config.csv` files with a comment line `# Share of a necessity's output an aid moves one grade up (aid redesign; placeholder).`
- [ ] **Run** this part's tests and see them pass.

### Part D: A quality aid moves a share one grade up

**Files:**
- Modify: `engine/fes-sim/src/agents/production/lines.rs` (`add_upgrade`, `Lines`), `production/job.rs` (`JobParams`, `make_goods`), `production/job/output.rs` (`plan_output`), `production/mod.rs` (`job_params`)
- Test: `engine/fes-sim/src/agents/production/job/tests.rs`

**Interfaces:**
- Consumes: `RecipeDef.aid_kind`, `SimulationConfig.facility_aided_grade_up`.
- Produces:
  - `Lines.aid_kind: Vec<u8>` per line (0 none, 1 quantity, 2 quality), and the higher-grade target (`up_good`, `up_cell`, `up_modifier`, `up_haul`) is filled for a quality recipe's output lines even off a specialty node. `Lines.specialty: Vec<u8>` per line says whether the specialty share applies.
  - `JobParams.aided_grade_up_raw: i64`.

- [ ] **Step 1: Write the failing tests** (aggregate node, 100 units of a Mid line unless said):
  - `an_aided_quality_line_moves_a_fifth_up`: 80 Mid, 20 High.
  - `an_unaided_quality_line_is_made_in_full`: 100 Mid; the 70% rule does not apply.
  - `a_specialty_and_the_aid_both_move_their_share`: specialty share 200‰, aided: 60 Mid, 40 High.
  - `a_best_line_does_not_move`: 100 Best.
  - `an_unaided_quantity_line_is_seventy_percent`: 70 Mid (existing behaviour, kept).
  - `a_detailed_node_moves_the_share_without_a_draw`: detailed node, no specialty, aided quality: 80 Mid, 20 High in every one of 20 weeks.
- [ ] **Step 2: Run** `cargo test -p fes-sim production::job` and see them fail.
- [ ] **Step 3: Implement.** In `plan_output`: the unaided 70% applies only to kind quantity. The aid share is `quantity × aided_grade_up_raw`, taken when the line is kind quality, the facility is aided and an up target exists; it is a share on detailed nodes too. The specialty share keeps its present rule and is computed from the same `quantity`; the two are capped so their sum is at most `quantity`. The lowest-input-grade cap applies to both targets as today.
- [ ] **Run** this part's tests and see them pass.

### Part E: One profit test for buying and bidding

**Files:**
- Modify: `engine/fes-sim/src/agents/production/job.rs` (`try_aids`, `aids_are_worth_it`, `run_facility`)
- Test: `engine/fes-sim/src/agents/production/job/tests.rs`
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/CHANGELOG.md`, `Docs/GDD/02_Data_Formats.md` (recipe roles, the new config key)

**Interfaces:**
- Produces: `fn aid_pays(&self, f: usize, output: Fx, cost: i64) -> bool`, replacing `aids_are_worth_it`. `cost` is what the aid costs this facility this week (quantity × price + haul, less any subsidy from Task 2 part C; until then no subsidy).
  - `gain` for kind quantity: `(1 − unaided_output) ×` the worth of the facility's output lines at the offer price of the cells it sells into.
  - `gain` for kind quality: for each output line with an up target, `quantity × aided_grade_up ×` (offer price of the up cell − offer price of the line's cell); lines without a target add 0.
  - Returns `gain > cost` and `input spend + cost <= facility_cash[f]`.

- [ ] **Step 1: Write the failing tests**:
  - `an_aid_that_costs_more_than_it_adds_is_not_bought`: quantity recipe, output worth 400, aid costs 168 (gain 120): runs unaided, aid stock untouched, no bid on the aid's cell.
  - `an_aid_that_pays_is_bought`: same with aid cost 100: runs aided.
  - `a_quality_aid_is_judged_by_the_grade_gap`: 100 Mid at offer 10, High at 18, share 200‰ (gain 160): bought at cost 150, not at 170.
  - `no_up_market_means_no_purchase` (Review Focus 2).
  - `cash_for_inputs_only_runs_unaided_and_does_not_bid` (Review Focus 3).
  - `the_player_still_buys_when_it_can`: a player-owned facility with a losing aid buys it.
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.** `try_aids` buys only when `aid_pays`, and bids for a short aid only when `aid_pays`. Player-owned facilities (`OWNER_PLAYER`) skip the test and keep today's rule.
- [ ] **Step 4: Run** this part's tests and see them pass.

### Finish Task 1

- [ ] Run the gate; run `cargo test -p fes-sim --test full_run`.
- [ ] Add DEC-149 to `03_Decisions.md` (DEC-145 to DEC-148 are reserved for Plan 4), titled `One aid per recipe, aid kinds and the profit test`, citing the spec and the placeholder 200‰, and amend DEC-081's draft line ("all bought or none") to point at it. Add one line to `CHANGELOG.md`; update `02_Data_Formats.md` (recipe roles, the new config key).
- [ ] Commit once: `Production: one aid per recipe, quality and quantity aids, bought when they pay`.

---

## Task 2: Owner habits and state policy (spec stage 3)

### Part A: A habit on every owner group

**Files:**
- Modify: `engine/fes-sim/src/agents/groups.rs` (`GroupTable`, `add`, founding), `engine/fes-data/src/config/` (new keys), both `config.csv`
- Test: `engine/fes-sim/tests/agents_society.rs`, `engine/fes-sim/tests/old_save.rs`, `engine/fes-data/tests/config.rs`

**Interfaces:**
- Produces:
  - `pub const HABIT_CALCULATING: u8 = 0; pub const HABIT_CUSTOMARY: u8 = 1; pub const HABIT_FRUGAL: u8 = 2;`
  - `GroupTable.aid_habit: Vec<u8>`; the table's save version rises by one, and an older version reads every row as `HABIT_CUSTOMARY`.
  - Config `aid.habit_calculating_permille` 500, `aid.habit_customary_permille` 300, `aid.habit_frugal_permille` 200; loading fails unless they sum to 1000 (`aid.habit_*_permille must sum to 1000.`).
  - `pub fn draw_habit(seed: u64, group: i32, config: &SimulationConfig) -> u8`: `DetRandom::for_key(seed, 0, det_hash::of("agents.groups.aid_habit"), group, 0)`, one `next_fx01`, thresholds in the order calculating, customary, frugal. Match the seed type `for_key` takes.

- [ ] **Step 1: Write the failing tests**:
  - `habits_follow_the_configured_shares`: over 1,000 private-enterprise groups each share is within 30‰ of its config value.
  - `the_same_seed_gives_the_same_habits`.
  - `state_groups_and_the_player_are_customary`.
  - `an_old_save_loads_with_customary_groups` (Review Focus 5): load the fixture `old_save.rs` uses, check every habit, run 52 weeks without error.
  - Config: the three keys summing to 999 are rejected.
- [ ] **Step 2: Run** and see them fail. **Step 3: Implement.** State enterprises, guilds and player groups get `HABIT_CUSTOMARY`; every other kind is drawn when the row is added.
- [ ] **Run** this part's tests and see them pass.

### Part B: The habit decides the purchase

**Files:**
- Modify: `engine/fes-sim/src/agents/production/job.rs`, `production/mod.rs` (job inputs)
- Test: `engine/fes-sim/src/agents/production/job/tests.rs`

**Interfaces:**
- Consumes: `GroupTable.aid_habit`, `aid_pays`.
- Produces: per-facility `aid_habit: &[u8]` in the job's inputs, resolved once per week: the owner group's habit; `HABIT_CALCULATING` when the facility has no owner group; `HABIT_CUSTOMARY` for the player.

- [ ] **Step 1: Write the failing tests**: with the same market, a frugal owner never buys and never bids even when `aid_pays`; a customary owner buys a losing aid; a calculating owner follows `aid_pays`.
- [ ] **Step 2: Run** and see them fail. **Step 3: Implement** in `try_aids`. **Step 4: Run** this part's tests and see them pass.

### Part C: Aid mandate and aid subsidy

**Files:**
- Modify: `engine/fes-sim/src/agents/development.rs` (`DevelopmentState`, save and load), `production/mod.rs` (weekly refresh beside `refresh_subsidy_rates`), `production/job.rs`, `engine/fes-data/src/config/` and both `config.csv`
- Test: `engine/fes-sim/src/agents/production/job/tests.rs`, `engine/fes-sim/tests/save_load_run.rs`

**Interfaces:**
- Produces:
  - `pub const AID_MANDATE: u8 = 0; pub const AID_SUBSIDY: u8 = 1;`
  - `pub struct AidPolicy { pub kind: u8, pub nation: i32, pub good: i32, pub end_year: i32 }` (`good` is a base good index); `DevelopmentState.aid_policies: Vec<AidPolicy>`, saved after `projects` under a raised component version; an older version reads none.
  - `DevelopmentState.aid_runs: Vec<i32>` and `aid_aided: Vec<i32>`, per (nation, base good): facilities that ran last week and those that ran aided. Saved. Reset at the start of each production week.
  - Config `aid.subsidy_share_permille` 500 (0..=1000) and `aid.policy_years` 3 (at least 1).
  - `fn aid_cost(&self, f: usize, k: usize, need: i64) -> (i64, i64)`: what the facility pays and what the state pays.

- [ ] **Step 1: Write the failing tests**:
  - `a_mandate_makes_a_frugal_owner_buy`; `a_mandate_on_a_recipe_without_an_aid_does_nothing` (Review Focus 1).
  - `a_subsidy_tips_a_close_call`: gain 120, aid 168, share 500‰: the calculating owner buys, pays 84, the state pays 84, and the state's payment is observed as its own class beside `ProductSubsidy`.
  - `an_empty_subsidy_room_means_full_price` (Review Focus 4): with `subsidy_left` at 0 the same owner does not buy.
  - `aid_policies_survive_a_save`: write, load, compare, run a week.
  - `aided_share_counts_last_week`: three facilities ran, two aided: `aid_runs` 3, `aid_aided` 2.
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.** Under a live mandate for the facility's nation and first output's base good, every habit acts as customary. Under a live subsidy the state pays `share × cost` out of `subsidy_left` for the facility's float, as far as it reaches; `aid_pays` receives the facility's part. A policy with `end_year <= year` is dropped in the yearly review (part D), not here.
- [ ] **Run** this part's tests and see them pass.

### Part D: When a nation enacts an aid policy

**Files:**
- Modify: `engine/fes-sim/src/agents/subsidies.rs` (the yearly review)
- Test: `engine/fes-sim/tests/systems_finance_b.rs` (it already tests `SubsidySystem`)
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/CHANGELOG.md`, `Docs/GDD/02_Data_Formats.md`

**Interfaces:**
- Consumes: `DevelopmentState.{aid_policies, aid_runs, aid_aided, aid_lined}`, `state_excess`.
- Candidates (user 2026-12-22): for the mandate and the subsidy alike, only a necessity that a facility of the nation made last week as first output with a recipe that has an aid line (`aid_lined > 0`, counted beside `aid_runs`). The aided share is unchanged.
- Produces: `pub struct AidPolicyEnacted { pub kind: u8, pub nation: i32, pub good: i32, pub turn: i32 }`, raised like `SubsidyEnacted`. Config `aid.mandate_price_permille` 1200.

- [ ] **Step 1: Write the failing tests**:
  - `a_dear_necessity_gets_a_mandate`: Mid price in the nation's capital market at 1.3 × anchor: one mandate, `end_year = year + 3`, one event.
  - `a_necessity_at_1_1_gets_none`.
  - `one_new_mandate_a_year`: two dear necessities: the dearer one only (ties: lower base good index).
  - `spare_money_subsidises_the_least_aided_necessity`: excess above the reserve target, no product subsidy enacted this year: an aid subsidy for the necessity with the lowest `aid_aided / aid_runs` among those with `aid_runs > 0` (ties: lower index); none when the excess is 0 or a product subsidy was enacted.
  - `expired_aid_policies_are_dropped`.
  - `a_good_with_a_live_policy_of_that_kind_is_skipped`.
  - (user 2026-12-22) `an_aid_subsidy_goes_only_to_a_necessity_with_an_aid`, `an_aid_mandate_goes_only_to_a_necessity_with_an_aid`; in `save_load_run.rs`, `era_one_aid_policies_name_goods_with_an_aid` (era 1 of `data/free`).
- [ ] **Step 2: Run** and see them fail. **Step 3: Implement** in the review that enacts product subsidies, after it.
- [ ] **Step 4: Run** this part's tests and see them pass.

### Finish Task 2

- [ ] Run the gate; run `cargo test -p fes-sim --test full_run`.
- [ ] Add DEC-150, `Owner habits and state aid policy`, listing every placeholder; add the CHANGELOG line; document the new columns and keys in `02_Data_Formats.md`.
- [ ] Commit once: `State: owner habits, aid mandates and aid subsidies`.

---

## Planner checks (not builder tasks)

- After Task 1: run `fes-forecast check` (branch `Semel-0421/formula-checks`) on the new data and report the wage room (F6) of `pickler_e2` and `porridge_kitchen_e2` before and after.
- After Task 2 and Plan 3: part B of the formula checks measures `aided_share`, `profit_aided`, `profit_unaided`; placeholders are tuned from that.
