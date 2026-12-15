# Plan 4 Execution: Gates, Packages and Lanes

Status: user decision of 2026-12-14 ("reduce the gates, cut the tests that prove nothing new, merge what is coded together"). Amended 2026-12-16 (user): the screens of lane U move to stage UI-M4 of the Steam UI plan; the engine views and bridges stay here. Korean: `.ko.md`.

This file governs how the five Plan 4 plans are built: the order of work, the grouping of tasks into packages, the gates and the long tests. Where a plan in this folder (`2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4m-precious-metals.md`, `-4c-credibility.md`, `-ui.md`) says otherwise, this file holds. The rules, interfaces, test cases and done-criteria of each task are unchanged unless section 3 names them. For Plan 4 only, section 1 replaces the "after every engine change" of agent rules 13 and 16; every other agent rule stands.

## 1. Gates

A full run of the suite took 85 minutes on one frozen tree of Plan 3 and 2 h 47 min on another (`.superpowers/sdd/plan3/` task reports). It is no longer run per task.

**Package gate** (before each package's commit), in `engine/`:

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`, no diagnostic beyond the known baseline list
- `cargo check -p fes-sim --target wasm32-unknown-unknown`
- `bash scripts/check_file_length.sh`
- `cargo nextest run --all-features -E '(binary(/^(private_banks|share_capital|unpriced_inventory|coinage|metals|credibility)/) & !binary(/_long$/)) | binary(=coin_conservation) | binary(=serde_roundtrip) | binary(=agents_finance) | binary(=build) | binary(/^(start_money|systems_banks|systems_credit|systems_securities|systems_finance_c|bank_commands|money_commands|player_commands|player_commands_b|preview_equals_applied|input_store|web_fixtures|agents_society|economy_module|world_module|world_state|old_save|save_load_run|replay)$/) | test(/identity_tests/)'`, plus every other test file the package changed or its report lists as byte-pinned

The other tests that assert coin conservation on a trade or carriage route (`consignment`, `supply_dispatch`, `requests_*`, `scenario_*`, `prehistory`, `living_start` and the like) are left to the milestone gate.

"Run the gates" in a task step means this gate. "Bench" in a task step is run only for the packages marked **bench** in section 4 (they add work to every turn); its figures are reported, not gated.

**Milestone gate** (at each milestone of section 5), on one frozen tree:

- the package gate
- `cargo nextest run --all-features` once, no failure beyond `.superpowers/sdd/plan3/known-baseline-failures.md`
- the long tests of section 2
- the bench, reported
- before a push: fixtures re-recorded (`fes-golden record`, every file and reason listed), the commands of agent rule 13, Copilot's pre-push gate, and the user's yes

Results recorded for the same commit and tree are reused, never re-run (agent rules, section 4). Plan 3's final gate on the base commit is 4a's baseline failure list; Task 0 does not run the suite again.

**Web gate.** Before the commit of every package that changes `web/` (A2, A6, B4, C4: schemas, types, samples), in `web/`: `npm run lint`; `npm run typecheck`; `npm test`. At M2 and M3 also `npm run build`; `npm run deadcode`; `npm run dup`; `npm run test:ui`, with the existing screens. Plan 4 writes no new browser test.

## 2. Long tests

There are two long files instead of four. Each has one test per seed (1, 2, 3), 30 years, and asserts every invariant its lane has built so far; a package that adds an invariant adds its assertion to the file and runs that file once.

| File | Lane | Asserts |
|---|---|---|
| `tests/private_banks_long.rs` | A | every turn `assert_full_reserve`, `assert_conserved` |
| `tests/money_long.rs` | B, then C | every turn `assert_conserved`, `assert_ledger_matches_supply`, `assert_on_or_under_path`, `assert_hoard_identity`; every new year `assert_metal_identity`, `assert_physical_balance`, `assert_supply_accounts`; no treasure stock below 0; no right row for a facility that is gone; `offered == 0` and `sold == 0` until package C2 |

From package C2 on, `money_long.rs` has two set-ups: the shipped one, where the path bound is asserted mint by mint for standard coin only, and a sound one (`emergency.chance_permille` 0, `coinage.debase_deficit_years` above the run's years) that keeps `assert_on_or_under_path` every turn.

## 3. What is cut or moved

1. **Seven 30-year tests inside tasks** become assertions of the long file and are not written as tests of their own: 4a Task 7 `bank_never_owes_more_than_the_coins_received`; 4b Task 1 `supply_never_passes_the_path`, `metal_identity_holds_every_year`; 4b Task 2 `ledger_equals_supply_every_turn`; 4m Task 3 `metal_identity_holds_with_purchases`, `supply_stays_on_or_under_the_path_with_mines`; 4m Task 3A `nothing_is_offered_in_this_plan`.
2. **`coinage_long.rs`, `metals_long.rs`, `credibility_long.rs`** are not created; their assertions are in `money_long.rs`. The two scripted cases of 4m Task 7 Step 1 go to `tests/metals_purchases.rs` and `tests/metals_treasure.rs`.
3. **4b Task 5 Steps 2 to 5** (measurement report, user gate, fixtures, documents) are done once, in package B4, for 4b and 4m together. 4b alone leaves the path after about a year and a half and has nothing to tune (4b Task 5 Step 3).
4. **Baselines.** No Task 0 runs the suite. Each report example is written and run once, from existing state, before any other code of its package: `coinage_report` as B1's first step (the tree of A1), `metals_report` as B2's first step (the tree of B1; the columns its plan adds later print 0 or "not available"). B4 compares against these two and against A1's `finance_report`; it does not have A6's figures. 4c's Task 0 runs nothing: milestone M2 runs the three report examples once on the merged tree, and that run is 4c's baseline. The seam checks of every Task 0 stay.
5. **Fixtures** are re-recorded at milestones M2 and M3 only, not at the end of each plan.
6. **Bridge tasks of the UI plan.** The wasm view name, the TypeScript schema and the sample written by `web_fixtures.rs` are done in the engine package that builds the view (A6, B4, C4), as 4m Task 6 already does. UI Task 1 is gone; the web parts of UI Tasks 6 and 7 move with item 7.
7. **The screens** **[User 12-16]**. UI Tasks 2 to 5, 8 and the web parts of 6 and 7 (packages U1 to U4) are built in stage UI-M4 of `2026-12-15-ui-masterplan.md`, not here. Plan 4 ends with commands that work and views that the web can read, without a screen for them.

Nothing else is cut. A focused test starts failing before its code is written (agent rule 15).

## 4. Packages

A package is one commit, one report (`.superpowers/sdd/plan4<x>/package-<id>-report.md`) and one package gate. Its tasks are built together in the order given; the first step of each is still its failing tests. A package is large on purpose: the builder may make working commits inside it, but the gate, the report and the review are once per package.

**Lane A: Plan 4a**

| Package | Tasks | Why together |
|---|---|---|
| A1 **bench** | Tasks 0, 1 | the base and the wallet split; Task 0's Steps 3 and 5 are on `claude/plan4a-prep`. Lane B forks from this commit |
| A2 **bench** | Tasks 2, 3, then the skeleton of section 6 | the banks and what they lend from: one `PrivateBanks`, `LenderId` used from the start |
| A3 | Task 4 (bills, price cover), Tasks 5, 6 | all three change `credit/secured.rs` and `credit_system.rs` |
| A4 **bench** | Task 4 (margin credit), Tasks 7, 8, 9 | all change `bond_desk.rs`, `asset_markets.rs`, `asset_prices.rs` |
| A5 | Tasks 10, 10A | one `share_capital.rs` |
| A6 | Task 11, the `privateBanks` bridge (UI Task 1), Task 12 Steps 1, 1a, 2, 3 and 5 | the view, the report example and the measurement read the same figures; Task 12 Steps 4, 6, 7 are milestone M2 |

A3 and A4 may be built at the same time by two builders after A2. Two tests then wait for the join of the two, before A5: Task 4's `margin_draw_never_uses_term_money` needs Task 7, and Task 8's `customer_accounts_are_never_invested` must run with coins in all four customer accounts (vault, term, fund, guarantee reserve), which needs Tasks 6, 7 and 9. For the split Task 4 the integrator owns `tests/private_banks_products.rs`, `credit_system.rs` and `finance_system.rs` as well as `lender.rs`. Task 10A is built after A4, never beside it: both change `list_shares`, the buy-back, the listing's financing path and the dividend loop.

**Lane B: Plans 4b and 4m**, on one branch, forked from A1

| Package | Tasks | Why together |
|---|---|---|
| B1 **bench** | 4b Tasks 0, 1, 2, 3 | `coinage.rs` and `coinage_system.rs` are written once; `mint_rate_multiplier` is removed in the same commit that stops reading it. The pure functions are on `claude/plan4b-pure` |
| B2 **bench** | 4m Tasks 0, 1, 3, 3A | starts after aid Task 1 is merged in (section 8). From the mine to the bullion: all change the production job, `metal_purchases.rs`, `coinage.rs` and the offer. The pure functions are on `claude/plan4m-pure` |
| B3 **bench** | 4m Tasks 4, 2, 5 | treasure, and every data row of the plan (the `treasure` tag and the smiths' recipes, the veins, the transmutation works). Task 2's rows wait for the user's approval of the veins proposal |
| B4 | 4b Task 4, 4b Task 5 Step 5, 4m Task 6, 4m Task 7 Steps 2, 3, 5, the `coinage` bridge (UI Task 6, engine part) | `views.rs`, the statistics and both report examples are changed once; one measurement and one user gate for both plans |

**Lane C: Plan 4c**, from milestone M2

| Package | Tasks | Why together |
|---|---|---|
| C1 | Tasks 0, 1, 2 | all write `credibility_math.rs`, `coinage.rs`, `coinage_system.rs` and the rates. The pure functions are on `claude/plan4c-pure` |
| C2 | Tasks 2A, 3 | the emergency is what makes a nation debase (D1a); both write the yearly order in `coinage_system.rs` |
| C3 **bench** | Tasks 4, 5 | the recoinage moves the hoards; Task 4 may split as it says |
| C4 | Task 6, the `credibility` bridge (UI Task 7, engine part), Task 7 Steps 2, 3, 5 | as A6; Task 7 Steps 4, 6, 7 are milestone M3 |

**Lane U: moved to UI-M4** **[User 12-16]**

`2026-12-13-finance-ui.md` stays the source of what the screens must show and of their tests. How they are built (Svelte counters, one order path, focus and keyboard rules) is set by the Steam UI plan, whose Planner brief for UI-M4 maps each command of 4a and 4c to a counter. What each screen can start from:

| Screens | UI plan tasks | Engine package that gives the view |
|---|---|---|
| Bank counters, deposits, loans, fund, orders, shares, purse, market | Tasks 2 to 5 | A6 (`privateBanks`) |
| Money card | Task 6, web part | B4 (`coinage`) |
| Coin hoard, 4c's part of the money card | Task 7, web part; Task 8 | C4 (`credibility`) |

Of the 46 tasks, 39 are built here in 14 packages; 7 UI tasks move to UI-M4 (the engine parts of two of them stay in B4 and C4).

## 5. Order and milestones

```
Plan 3 step 14 accepted
  └ A1 ─┬─ A2 ─┬─ A3 ─┬─ A5 → A6 ─┐
        │      └─ A4 ─┘           ├─ M2 ─ C1 → C2 → C3 → C4 ─ M3
        └─ B1 → B2 → B3 → B4 ─────┘
```

- **M1** = A2 is committed: milestone gate on lane A. Lane B then merges it in (no history is rewritten) and lane B's integrator runs the package gate on the merged tree.
- **M2** = A6 and B4 are done: lane B is merged into lane A, milestone gate, the three report examples once (4c's baseline), fixtures, Planner's reviews of 4a, 4b and 4m, push with the user's yes. Plan 4c's base is this commit. Decision numbers are reserved now, so that neither lane waits for the other: DEC-145 for 4a, DEC-146 for 4b, DEC-147 for 4m, DEC-148 for 4c. DEC-149 and DEC-150 belong to the aid redesign (section 8).
- **M3** = C4 is done and aid Task 2 is merged in (section 8): milestone gate, fixtures, review of 4c, push. Plan 4 is complete.

The longest chain is 9 packages (A1, A2, A3 or A4, A5, A6, C1 to C4).

A user gate does not hold the next package: the builder goes on while the user reads a measurement, and an approved [Draft] value is applied afterwards as a commit that changes config only, followed by the long tests.

## 6. Shared files

One writer per file set at a time (agent rule 8). To keep lanes and parallel packages apart:

- **Skeleton (end of A2).** One commit declares: the modules `term`, `postal`, `guarantee`, `invest`, `fund`, `shares`, `resolution` and `share_capital`, each with a callable function that does nothing, called from `PrivateBankSystem` in the weekly order; every `PlayerCommand` variant of Tasks 5 to 10 with its conversions both ways, each refused with a typed error and no change of state, and with them the command samples and the web command schema; all config keys of 4a's File map; `ShareIssuer`, `ShareChange`, `ShareCountChanged`; `BankPolicy` with its four fields; and `PrivateBanksView`, `BankHere`, `BankView` and `PlayerAtBank` with every field of Task 11 and their serialisation. No hand-written web sample and no provisional view schema: only U1 needed them. It registers no persisted section and no table that a later task fills: an empty section would change the world's bytes and key set (`tests/build.rs`). The real wasm route, the sample written by the engine and the final schema stay in A6. A3, A4 and A5 then fill their own files.
- **Integrator's files.** `private_banks/system.rs`, `private_banks/lender.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `stats/account.rs` with its save and validation, `views.rs`, `stats/publications.rs`, the config field and default files, both `config.csv`, `web/src/sim/types.ts`. A parallel builder hands a change to one of these to the integrator of its lane.
- **Files both lanes change from A2 on** (read on `codex/plan3-impl`; re-check at the base). Same function or list, so one owner at a time and the other lane hands its change over: `agents/seeding.rs` (`seed_money`: found the banks, then set up coinage once), `agents/module.rs` (registration and the system list), `agents/mod.rs`, `commands/mod.rs`, `commands/player_command.rs`, `commands/trade.rs` (the buy path), `event_record.rs`, `stats/journal.rs` (`TransferKind`), the config field and default files and both `config.csv`, `views.rs`, `views/publications.rs`, `fes-wasm/src/lib.rs` (the view match), `web/src/sim/types.ts`, `tests/web_fixtures.rs` with the samples it writes, `tests/serde_roundtrip.rs`, `tests/common/mod.rs`. Different functions of one file, merged as usual: `agents/banks.rs`, `agents/bank_system.rs`, `agents/policy_system.rs`, `agents/ventures.rs`, `tests/systems_banks.rs`, `tests/start_money.rs`. Lane A's integrator owns the first group until M2. The GDD documents are written once, at M2.
- **Account tags.** Lane B adds none. 4a takes the six tags after whatever Plan 3 step 14 took; 4c takes the next two at C3.
- **Byte-pinned tests.** As the plans say, a package updates the expectations it changes (`tests/agents_finance.rs`, `tests/build.rs` with its world hash and key set, the section pins of `tests/agents_society.rs`, `economy_module.rs`, `world_module.rs`) in its own commit, and lists them in its report. When two lanes are merged, the integrator regenerates these expectations on the merged tree; they are not merged by hand. A test that compares with a recorded fixture and cannot pass until the fixtures are re-recorded is named in the package's report and is next required at the milestone.

## 7. Not checked when this was written

- **Decided by the user, 12-14 (Codex's review, `.superpowers/sdd/plan4/codex-review-packages.md` finding 11).** 4a Task 9 has households buy no security directly, while Task 10A gave a paid issue and a lapsed right to `households_holder(nation)`. The funds take up new shares: spec P3b, and the notes under Tasks 9 and 10A. The holder id of a fund, its venture share table and the order between the two funds are the Planner's proposals. A sale by I2a and a short sale still add to the households' own row.
- The plans name `stats/publications.rs`; on `codex/plan3-impl` the file is `views/publications.rs`. Task 0 of each plan fixes the path.
- This file was reviewed by Codex without a build or a test run, against `codex/plan3-impl` at aa11298 with step 13 uncommitted. The seam checks of each Task 0 repeat it at the real base.
- How long the package gate and the long files take.
- The builders: lanes A and B at once need two builders with quota.
- Not decided: UI-M1 (branch `codex/ui-m1`, cut from `ba1ca20`) also changes the engine. On 2026-12-16, 31 of the 92 files in its working tree were also changed by Plan 3, among them `simulation.rs`, `preview.rs` and `commands/trade.rs`; its plan rebases onto the accepted commit of Plan 3 step 14. Planner's proposal: do that rebase before A1 starts, so that Plan 4's base holds both.
- The size of a package's change. A2, B2 and A4 are the largest; if one cannot be reviewed as a whole, the Planner cuts it back along its tasks, which are unchanged.

## 8. The aid redesign beside Plan 4

`Docs/superpowers/plans/2026-12-14-aid-redesign.md` (branch `claude/trusting-elgamal-48c4bc`, commit `acca145` when this was written) is a lane of its own with two tasks, one commit each. It is not one of the 14 packages; its own plan says how it is built and verified.

- **Aid Task 1** (branch `claude/aid-redesign`, from the accepted commit of Plan 3 step 14, the base of A1). Lane B's integrator merges its commit in before B2's first step, the `metals_report` baseline, so the baseline and the seam checks of 4m Task 0 are read on a tree that has the new aids. **B2 does not start before that merge**; B1 does not wait. Files both change: `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/production/lines.rs`, both `recipes.csv`, the recipe loading in `fes-data` (`database.rs`). It also changes `agents/input_store.rs`, `agents/production/mod.rs`, `fes-data/src/defs.rs` and config. After it, a recipe has one aid at most or does not load: the recipes B3 adds (the smiths' treasure recipes, `transmutation_e4`) have none or one. 4m's `pin_production` and the tests that speak of a missing aid are written against the aid kinds of Task 1.
- **Aid Task 2** (from the commit of M2, built beside lane C). 4c's integrator merges its commit in before M3. Files it changes: `agents/groups.rs` (a habit column on the group table; A2 changes the same table), `agents/subsidies.rs`, `agents/development.rs`, `agents/production/job.rs`, `agents/production/mod.rs`, config. It reads `state_excess`, which C1 changes.
- **Decision numbers.** DEC-149 (Task 1) and DEC-150 (Task 2).
- **Integrator's files it touches.** Both `config.csv`, the config field and default files, `tests/serde_roundtrip.rs`, `tests/build.rs`. Its commit bodies list the byte-pinned expectations they changed; the integrator regenerates them on the merged tree, as in section 6.
- **Lane A** gets Task 1 only at M2, through lane B.

Read on 12-14 from the aid plan and the Plan 4 plans, not from code: of Task 2's files, only `agents/groups.rs` is named as changed in a Plan 4 plan.
