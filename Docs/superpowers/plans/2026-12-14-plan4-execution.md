# Plan 4 Execution: Gates, Packages and Lanes

Status: user decision of 2026-12-14 ("reduce the gates, cut the tests that prove nothing new, merge what is coded together"). Amended 2026-12-16 (user): the screens of lane U move to stage UI-M4 of the Steam UI plan; the engine views and bridges stay here. Amended 2026-12-19: code locations, gates and the base re-checked at cc94211, and V44 group 2 in its final form, f64c56f (section 9). Amended 2026-12-20 (user): seasons stage 1 is built from M2, beside lane C (section 10), and the builders are set again now that Codex has quota (section 11). Korean: `.ko.md`.

This file governs how the five Plan 4 plans are built: the order of work, the grouping of tasks into packages, the gates and the long tests. Where a plan in this folder (`2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4m-precious-metals.md`, `-4c-credibility.md`, `-ui.md`) says otherwise, this file holds. The rules, interfaces, test cases and done-criteria of each task are unchanged unless section 3 names them. For Plan 4 only, section 1 replaces the "after every engine change" of agent rules 13 and 16; every other agent rule stands.

## 1. Gates

A full run of the suite took 85 minutes on one frozen tree of Plan 3 and 2 h 47 min on another (`.superpowers/sdd/plan3/` task reports); since the restructure of 2026-12-19 the default profile takes about 20 minutes (`Docs/superpowers/testing.md`). It is not run per task.

**Package gate** (before each package's commit), in `engine/`:

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`, no diagnostic (cc94211 has none; the size and nesting limits are Clippy lints now)
- `cargo nextest run --workspace --all-features -E '(binary_id(=fes-sim::integration) & test(/^(private_banks\w*|share_capital\w*|unpriced_inventory\w*|coinage\w*|metals\w*|credibility\w*|coin_conservation|serde_roundtrip|build|start_money|systems_banks|systems_credit|systems_securities|systems_finance_c|bank_commands|money_commands|player_commands|player_commands_b|preview_equals_applied|input_store|web_fixtures|agents_society|world_module|world_state|old_save|save_load_run|replay|deferred_settlement|immediate_trade|purchase_cancel|trade_receipts|trade_board)::/)) | test(/identity_tests/) | test(/receipts::/)'`, plus every other test module the package changed or its report lists as byte-pinned

The other tests that assert coin conservation on a trade or carriage route (`consignment`, `supply_dispatch`, `requests_*`, `scenario_*`, `prehistory`, `living_start` and the like) are left to the milestone gate.

"Run the gates" in a task step means this gate. "Bench" in a task step is run only when the user asks for it (agent rule 16; there is no standing bench). The mark **bench** in section 4 names the packages that add work to every turn, where the question is worth putting to the user.

**Milestone gate** (at each milestone of section 5), on one frozen tree:

- the package gate
- `cargo nextest run --workspace --all-features` once, no failure beyond the list in `Docs/superpowers/testing.md`
- the long tests of section 2 (`--profile long --run-ignored only`, with a filter on their module)
- the bench, only if the user asks
- before a push: fixtures re-recorded (`fes-golden record`, every file and reason listed), the commands of agent rule 13, Antigravity's pre-push review, and the user's yes

On the user's PC only the pre-push checks run, after asking; a milestone's full suite and long tests run in a cloud session on pushed code (user, 2026-12-19). A package's own 30-year runs (A6: 4a Task 12 Steps 1 and 2) run in the builder's cloud session on its own pushed branch; a package built on the user's PC passes the short form of its long file there, and its 30-year runs wait for the cloud run of the milestone.

**Long integration tests wait for the join** **[User 12-20]**. From package B4 on, no package runs a long integration test: not in its gate, not as a final check, not to measure its time. This replaces the per-package long runs of the paragraph above and of section 2. A test is long when it belongs to the `integration` binary and (a) is listed in `[profile.long]`, or (b) has a slow-timeout override of its own in `engine/.config/nextest.toml`, or (c) takes more than 10 minutes alone (the slow `coinage` test: about 1,100 s against a limit of 1,200 s). They run at the join (M2, M3), in the cloud, three times: on lane A's head, on lane B's head, then on the joined tree, so that a failure is traced to a lane.

Only those tests are deferred. Still run per package: `cargo fmt --check`, Clippy, the unit tests inside the crates, the filter of the package gate without the long tests, the tests the package itself adds or changes, and the web gate. A package that adds a long integration test shows once that it fails before the change, lists it in `[profile.long]`, and leaves its passing run to the join. **Local tests** **[User 12-20]**: a test that takes 10 minutes or less alone may run on the user's PC without asking (this replaces "after asking" above for such tests); an integration test over 10 minutes alone waits for the join; the 10-year and 30-year runs are not run for now. The rules for simulations stay as they are.

Results recorded for the same commit and tree are reused, never re-run (agent rules, section 4). The last full result on the base commit is 4a's baseline failure list; Task 0 does not run the suite again.

**Web gate.** Before the commit of every package that changes `web/` (A2, A6, B4, C4: schemas, types, samples; B3: the transmutation works' name and manifest entry), in `web/`: `npm run lint`; `npm run typecheck`; `npm test`. At M2 and M3 also `npm run deadcode`; `npm run dup`. The web build and the browser tests have stopped (`Docs/superpowers/delivery.md`).

## 2. Long tests

There are two long files instead of four. Each is a module of the `integration` binary: it gets a `mod` line in `tests/main.rs`, its tests carry `#[ignore = "long gate: …"]`, and they are listed in `[profile.long]` of the nextest config. Each has one test per seed (1, 2, 3), 30 years, and asserts every invariant its lane has built so far; a package that adds an invariant adds its assertion to the file and runs that file once. From package B4 on the file is not run per package: it runs at the join (section 1, user 12-20).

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
6. **Bridge tasks of the UI plan.** The TypeScript schema (`web/src/sim/types.ts`) and the sample written by `web_fixtures.rs` are done in the engine package that builds the view (A6, B4, C4), as 4m Task 6 already does. UI Task 1 is gone; the web parts of UI Tasks 6 and 7 move with item 7.
7. **The screens** **[User 12-16]**. UI Tasks 2 to 5, 8 and the web parts of 6 and 7 (packages U1 to U4) are built in stage UI-M4 of `2026-12-15-ui-masterplan.md`, not here. Plan 4 ends with commands that work and views that the web can read, without a screen for them.

Nothing else is cut. A focused test starts failing before its code is written (agent rule 15).

## 4. Packages

A package is one commit, one report (`.superpowers/sdd/plan4<x>/package-<id>-report.md`) and one package gate. Its tasks are built together in the order given; the first step of each is still its failing tests. A package is large on purpose: the builder may make working commits inside it, but the gate, the report and the review are once per package.

**Lane A: Plan 4a**

| Package | Tasks | Why together |
|---|---|---|
| A1 **bench** | Tasks 0, 1 | the base and the wallet split; Task 0's Steps 3 and 5 are on `claude/plan4-prep`. Lane B forks from this commit |
| A2 **bench** | Tasks 2, 3, then the skeleton of section 6 | the banks and what they lend from: one `PrivateBanks`, `LenderId` used from the start |
| A3 | Task 4 (bills, price cover), Tasks 5, 6 | all three change `credit/secured.rs` and `credit_system.rs` |
| A4 **bench** | Task 4 (margin credit), Tasks 7, 8, 9 | all change `bond_desk.rs`, `asset_markets.rs`, `asset_prices.rs` |
| A5 | Tasks 10, 10A | one `share_capital.rs` |
| A6 | Task 11, the `privateBanks` bridge (UI Task 1), Task 12 Steps 1, 1a, 2, 3 and 5 | the view, the report example and the measurement read the same figures; Task 12 Steps 4, 6, 7 are milestone M2 |

A3 and A4 may be built at the same time by two builders after A2. Two tests then wait for the join of the two, before A5: Task 4's `margin_draw_never_uses_term_money` needs Task 7, and Task 8's `customer_accounts_are_never_invested` must run with coins in all four customer accounts (vault, term, fund, guarantee reserve), which needs Tasks 6, 7 and 9. For the split Task 4 the integrator owns `tests/private_banks_products.rs`, `credit_system.rs` and `finance_system.rs` as well as `lender.rs`. Task 10A is built after A4, never beside it: both change `list_shares`, the buy-back, the listing's financing path and the dividend loop.

**Lane B: Plans 4b and 4m**, on one branch, forked from A1

| Package | Tasks | Why together |
|---|---|---|
| B1 **bench** | 4b Tasks 0, 1, 2, 3 | `coinage.rs` and `coinage_system.rs` are written once; `mint_rate_multiplier` is removed in the same commit that stops reading it. The pure functions are on `claude/plan4-prep` |
| B2 **bench** | 4m Tasks 0, 1, 3, 3A | starts after aid Task 1 is merged in (section 8). From the mine to the bullion: all change the production job, `metal_purchases.rs`, `coinage.rs` and the offer. The pure functions are on `claude/plan4-prep` |
| B3 **bench** | 4m Tasks 4, 2, 5 | **[Planner 12-20]** starts from the B2 join commit, which has the bullion side of 4m Task 3A (`Coinage` counters `offered`, `sold`, `sale_proceeds`, the offer and withdrawal of bullion lots, the mint's bid on `quote_open_where`) and rule G5a. Treasure, and every data row of the plan (the `treasure` tag and the smiths' recipes, the veins, the transmutation works). Task 2's rows were approved on 12-14 (U4m-2). The package gate also runs `cargo nextest run -p fes-data`, no failure beyond the known list. The bench runs only if the user says yes when asked; if yes, by agent rule 16, on the B2 join commit and on B3's commit, on the same machine |
| B4 | 4b Task 4, 4b Task 5 Step 5, 4m Task 6, 4m Task 7 Steps 2, 3, 5, the `coinage` bridge (UI Task 6, engine part) | `views.rs`, the statistics and both report examples are changed once; one measurement and one user gate for both plans |

**Lane C: Plan 4c**, from milestone M2

| Package | Tasks | Why together |
|---|---|---|
| C1 | Tasks 0, 1, 1A, 2 | all write `credibility_math.rs`, `coinage.rs`, `coinage_system.rs` and the rates. The pure functions are on `claude/plan4-prep`. Task 1A (4c spec 5.1b, user 12-22) also changes built 4a code: `agents/banks.rs`, `private_banks/term.rs`, `agents/bank_npc.rs` |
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
base commit named by the user, after V44 group 2 (section 9)
  └ A1 ─┬─ A2 ─┬─ A3 ─┬─ A5 → A6 ─┐
        │      └─ A4 ─┘           ├─ M2 ─ C1 → C2 → C3 → C4 ─ M3
        └─ B1 → B2 → B3 → B4 ─────┘
```

- **M1** = A2 is committed: milestone gate on lane A. Lane B then merges it in (no history is rewritten) and lane B's integrator runs the package gate on the merged tree.
- **M2** = A6 and B4 are done: lane B is merged into lane A, milestone gate, the three report examples once (4c's baseline), fixtures, Planner's reviews of 4a, 4b and 4m, push with the user's yes. Plan 4c's base is this commit. Decision numbers are reserved now, so that neither lane waits for the other: DEC-145 for 4a, DEC-146 for 4b, DEC-147 for 4m, DEC-148 for 4c. DEC-149 and DEC-150 belong to the aid redesign (section 8).
- **M3** = C4 is done and aid Task 2 is merged in (section 8): milestone gate, fixtures, review of 4c, push. Plan 4 is complete.
- **Seasons stage 1** starts from the commit of M2, beside lane C and aid Task 2 (section 10).

The longest chain is 9 packages (A1, A2, A3 or A4, A5, A6, C1 to C4).

A user gate does not hold the next package: the builder goes on while the user reads a measurement, and an approved [Draft] value is applied afterwards as a commit that changes config only, followed by the long tests.

## 6. Shared files

One writer per file set at a time (agent rule 8). To keep lanes and parallel packages apart:

- **Skeleton (end of A2).** One commit declares: the modules `term`, `postal`, `guarantee`, `invest`, `fund`, `shares`, `resolution` and `share_capital`, each with a callable function that does nothing, called from `PrivateBankSystem` in the weekly order; every `PlayerCommand` variant of Tasks 5 to 10 with its conversions both ways, each refused with a typed error and no change of state, and with them the command samples and the web command schema; all config keys of 4a's File map; `ShareIssuer`, `ShareChange`, `ShareCountChanged`; `BankPolicy` with its four fields; and `PrivateBanksView`, `BankHere`, `BankView` and `PlayerAtBank` with every field of Task 11 and their serialisation. No hand-written web sample and no provisional view schema: only U1 needed them. It registers no persisted section and no table that a later task fills: an empty section would change the world's bytes and key set (`tests/build.rs`). The sample written by the engine and the view schema stay in A6. A3, A4 and A5 then fill their own files.
- **Integrator's files.** `private_banks/system.rs`, `private_banks/lender.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `stats/account.rs` with its save and validation, `views.rs`, `views/publications.rs`, the config field and default files, both `config.csv`, `web/src/sim/types.ts`. A parallel builder hands a change to one of these to the integrator of its lane.
- **Files both lanes change from A2 on** (read on `codex/plan3-impl`, paths re-checked at cc94211). Same function or list, so one owner at a time and the other lane hands its change over: `agents/seeding.rs` (`seed_money`: found the banks, then set up coinage once), `agents/module.rs` (registration and the system list), `agents/mod.rs`, `commands/mod.rs`, `commands/player_command.rs`, `commands/trade.rs` (the buy path), `event_record.rs`, `stats/journal.rs` (`TransferKind`), the config field and default files and both `config.csv`, `views.rs`, `views/publications.rs`, `web/src/sim/types.ts`, `tests/web_fixtures.rs` with the samples it writes, `tests/serde_roundtrip.rs`, `tests/common/mod.rs`. Different functions of one file, merged as usual: `agents/banks.rs`, `agents/bank_system.rs`, `agents/policy_system.rs`, `agents/ventures.rs`, `tests/systems_banks.rs`, `tests/start_money.rs`. Lane A's integrator owns the first group until M2. The GDD documents are written by each lane in its last package, under its reserved decision number (A6: 4a Task 12 Step 5; B4: 4b Task 5 Step 5), and are merged at M2.
- **Account tags.** Lane B adds none. Plan 3 took 13 (`CompanyTaxHold`) and 14 (`RelocationCash`), so 4a takes 15 to 20 and 4c takes 21 and 22 at C3. The tags are written in two places that must agree: `impl Wire for Account` in `agents/intermediation/state.rs` and `wire_enum!(Account …)` in `stats/save.rs`. Group kinds: Plan 3 took 7 and 8, so the two bank kinds are 9 and 10. V44 adds none.
- **Byte-pinned tests.** As the plans say, a package updates the expectations it changes (`tests/build.rs`: the world hash, `TURN0_KEYS` and the bytes of `start.save`; the section pins of `tests/agents_society.rs` and `world_module.rs`) in its own commit, and lists them in its report. When two lanes are merged, the integrator regenerates these expectations on the merged tree; they are not merged by hand. A test that compares with a recorded fixture and cannot pass until the fixtures are re-recorded is named in the package's report and is next required at the milestone.

## 7. Not checked when this was written

- **Decided by the user, 12-14 (Codex's review, `.superpowers/sdd/plan4/codex-review-packages.md` finding 11).** 4a Task 9 has households buy no security directly, while Task 10A gave a paid issue and a lapsed right to `households_holder(nation)`. The funds take up new shares: spec P3b, and the notes under Tasks 9 and 10A. The holder id of a fund, its venture share table and the order between the two funds are the Planner's proposals. A sale by I2a and a short sale still add to the households' own row.
- This file was reviewed by Codex without a build or a test run, against `codex/plan3-impl` at aa11298 with step 13 uncommitted. The seam checks of each Task 0 repeat it at the real base.
- How long the package gate and the long files take.
- The builders: lanes A and B at once need two builders with quota. Settled in section 11.
- UI-M1 (branch `codex/ui-m1`) also changes the engine. It was to move onto Plan 3 step 14 before A1 (2026-12-16). Checked on 2026-12-19: its engine client (`engine/fes-sim/src/client/`) is in no branch of the base, only in `backup/2026-12-16-ui-m1-p3`. The V44 native plan (2026-12-17, step 3) ports only the parts it needs, after the base is named. So A1 does not wait for it; that port meets the purchase code as V44 and A1 leave it.
- The size of a package's change. A2, B2 and A4 are the largest; if one cannot be reviewed as a whole, the Planner cuts it back along its tasks, which are unchanged.

## 8. The aid redesign beside Plan 4

`Docs/superpowers/plans/2026-12-14-aid-redesign.md` (branch `claude/trusting-elgamal-48c4bc`, commit `acca145` when this was written) is a lane of its own with two tasks, one commit each. It is not one of the 14 packages; its own plan says how it is built and verified.

- **Aid Task 1** (branch `claude/aid-redesign`, from the base commit of A1). Lane B's integrator merges its commit in before B2's first step, the `metals_report` baseline, so the baseline and the seam checks of 4m Task 0 are read on a tree that has the new aids. **B2 does not start before that merge**; B1 does not wait. Files both change: `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/production/lines.rs`, both `recipes.csv`, the recipe loading in `fes-data` (`database.rs`). It also changes `agents/input_store.rs`, `agents/production/mod.rs`, `fes-data/src/defs.rs` and config. After it, a recipe has one aid at most or does not load: the recipes B3 adds (the smiths' treasure recipes, `transmutation_e4`) have none or one. 4m's `pin_production` and the tests that speak of a missing aid are written against the aid kinds of Task 1.
- **Aid Task 2** (from the commit of M2, built beside lane C). 4c's integrator merges its commit in before M3. Files it changes: `agents/groups.rs` (a habit column on the group table; A2 changes the same table), `agents/subsidies.rs`, `agents/development.rs`, `agents/production/job.rs`, `agents/production/mod.rs`, config. It reads `state_excess`, which C1 changes.
- **Decision numbers.** DEC-149 (Task 1) and DEC-150 (Task 2).
- **Integrator's files it touches.** Both `config.csv`, the config field and default files, `tests/serde_roundtrip.rs`, `tests/build.rs`. Its commit bodies list the byte-pinned expectations they changed; the integrator regenerates them on the merged tree, as in section 6.
- **Lane A** gets Task 1 only at M2, through lane B.

Read on 12-14 from the aid plan and the Plan 4 plans, not from code: of Task 2's files, only `agents/groups.rs` is named as changed in a Plan 4 plan.

## 9. Re-check of 2026-12-19

Read at cc94211 (`claude/clippy-limits`, Plan 3 steps 1 to 14c with the test restructure) and, for V44 group 2, at its final commit f64c56f (`claude/v44-trade-core-group2-49bd6f`, pushed). No approved rule or value was changed. Task 0 of each plan repeats the check at its base.

**Base.** The user names A1's base commit; V44 group 2 is done. It must hold Plan 3, V44 group 2 and `claude/plan4-prep`. Planner's advice: take `claude/v44-plan-b` in as well, once it is finished. It touches no bank, deposit or escrow code, but it adds a saved section and re-records the fixtures, which would otherwise happen again under A1. A trial merge on 2026-12-19 of `claude/v44-plan-b` (b545873), `rust-port`, `claude/plan4-prep` and `claude/drop-wasm` (which holds `claude/steam-languages`) had one conflict: `mod` lines in `engine/fes-sim/tests/main.rs`; keep both sides. The merged tree was not built. Planner's advice: run the 52-week acceptance and the long gate of Plan 3 once on that commit, in the cloud, before A1; neither has a final result yet.

**Built in advance, on `claude/plan4-prep`, connected to no game logic:** `examples/finance_report.rs` and `tests/common/banks.rs`, an empty module not yet named in `tests/common/mod.rs` (4a Task 0), `economy/coinage_split.rs` (4b), `economy/metals_math.rs` (4m), `economy/credibility_math.rs` (4c), each with its tests in the `integration` binary.

**Names that differ from the plans.** A command is refused with `RejectCode` (`commands/reject.rs`); there is no `CommandError`. The new code `NeedsCompany` = `"needs_company"` goes before `Other`. A new test file needs a `mod` line in `tests/main.rs`, or `every_test_file_is_listed` fails. `tests/unpriced_inventory_finance.rs`, `tests/agents_finance.rs` and `tests/economy_module.rs` are gone. A view reaches the client as an engine struct, a sample written by `web_fixtures.rs` and a schema in `web/src/sim/types.ts`.

### A1 and V44's deferred settlement

With V44 an immediate purchase takes the goods at once, holds the coins in escrow and only reserves the deposit part (`Escrow.deposit`). The bank pays when the window closes, before any system runs; a cancel in the same turn leaves no trace in the journal (V44 D2, D11). A1 keeps all of that. No decision of the user stands against another; what A1 has to change:

| Where they meet | What A1 does |
|---|---|
| `commands/trade.rs` `draw_deposit` and `views/receipt.rs` `pending_legs` name `Account::BankReserve(nation)` as the payer | Both name `NationalCustody(nation)`. The payment and the receipt's leg change together |
| The reservation | Stays a reservation; no custody coin moves into escrow. So F2 (custody balance == `player_deposit`) also holds while a window is open and in a save made then |
| `commands/support.rs` `deposit_budget`, `withdrawable`, `run_cap`; `BankTransfer::validate` | The limit is `player_deposit − reserved`. The terms with the reserve, the bank run and `last_withdraw_turn` go with E1. `free_deposit` and `reserved_deposit` stay, and their readers (`balance_sheet.rs`, `shorts.rs`, `commands/securities.rs`, `views.rs`) keep subtracting the reservation |
| `payable_deposit`, which A1 removes | `receipts/validation.rs` `funds_cover`, `shorts.rs`, `commands/securities.rs`, `bank_system.rs` and `bank_seizure.rs` read `player_deposit` instead |
| `agents/roads.rs`, `agents/state_projects.rs`, `agents/money_ledger.rs` | They test or subtract reserve and deposit together today. After the split the state's side is the wallet alone and the player's side is custody alone; a subtraction left in place would count the deposit twice |
| V44's tests of the bank run and of a deposit above the reserve | That state can no longer exist. Delete `bank_run_second_deposit_buy_refused`, `deposit_budget_counts_reserve` (`deferred_settlement.rs`) and `bank_run_allowance_after_cancel` (`purchase_cancel.rs`). Rewrite `cancel_releases_deposit_budget`, `deposit_reserved_not_drawn`, `reserved_deposit_limits_withdraw_and_collateral` and the deposit cases of `receipts/validation_tests.rs` with the deposit as the only limit |
| Test set-ups that write `player_deposit` directly | They put the same coins into custody, through one helper in `tests/common/banks.rs`; otherwise F2 is broken from the first turn. Found in the tests of `bank_commands`, `player_commands(_b)`, `systems_banks`, `systems_securities`, `systems_credit`, `systems_finance_a`, `consignment_bills`, and V44's `bank_market` (`tests/common/trade_market.rs`) and `purchase_cancel`. Unit tests inside the crate cannot reach that helper and write both columns themselves: `agents/bank_statistics_tests.rs`, `agents/receipts/validation_tests.rs`, `stats/regional_tests.rs`. `stats/collateral_quarter_tests.rs` sets the reserve to the deposit plus 98; it becomes 98 |
| `BuyGoods { pay_from_deposit }` of a player without a company | Still allowed. O5 refuses the commands of the national bank, and Step 6 names them: `BankTransfer`, `TakeLoan`, `RepayLoan`. From A2 on such a player's deposit is at a private bank (D4), where D5 lets them pay for goods |

**Saves.** No migration is written (user, 2026-12-16: saves need not carry over before release). A1 removes the config keys of the deposit interest and of the bank run, not only their use, so the data hash changes and an older save is refused at load. E1's "a save with a run in progress ends it at load" therefore needs no code.

### Notes for later packages

- **A2.** `Escrow.deposit` names a nation. With private banks it must name the account that holds the deposit; `can_settle` then checks a branch of that bank, and `deposit_budget` is per bank. This is version 2 of the `agents.receipts` section. `BuyGoods.pay_from_deposit` does not say which bank pays; the view's `pay_bank` (4a Task 11) is the rule that answers it.
- **B2 (4m Task 3A).** 4m pays for a sovereign lot in the call that consumes it and queues a `SovereignFill` there; a V44 purchase consumes at the order, pays at the close and can be cancelled in between, and a save may hold one. Planner's resolution: for a player's order the sale happens at the close, so the fill is queued in `settle_open`, not in `hold_owned`; until then the units held by an open receipt still count as the nation's lots in the `offered` mirror and in the check at load; `restore_held` marks the sovereign cells again; the settle path quotes with the open form of a direct order. Write this into Task 3A when B2 starts.
- **C3.** 4c's two accounts take the tags 21 and 22.

## 10. Seasons stage 1, and what has no place yet

**Seasons stage 1** **[User 12-20]**. `2026-12-15-seasons-manor-patronage.md`, stage 1 only (its documents are on local `rust-port`, commit 3278c87d, not on this line), is built from the commit of M2, beside lane C and aid Task 2. It is a lane of its own, not one of the 14 packages; its own plan says how it is built and verified. Why not sooner: its Tasks 1 and 4 re-record the data fixtures, which M2 re-records as a whole; its spike question K13 needs the aids as the redesign leaves them; and it changes the production job, which B2, B3 and both aid tasks change. Order inside it, as its plan says: Tasks 0, 1 and 2, the spike (K1 to K13), then Tasks 4, 7 and 8, the rewritten 3, 5 and 6, then 9. Its Task 0 re-reads the anchors at M2 and names the files it shares with lane C and aid Task 2. Not decided: whether M3 waits for it.

**No place yet.** Listed on 2026-12-20. The states are read from status lines, commit titles and notes, not from code.

| Item | State | Next |
|---|---|---|
| Plan 2's baseline failures (6 tests and their thresholds) | user, 12-12: re-check after Plan 4 | raised at M3 |
| Request board repair | Tasks 1 to 4 in work; Task 5 after the user's choice | its own plan |
| V44 Plan C (securities, wire) | not written | after Plan 4 |
| Manor (stage 2), patronage (stage 3) | drafts, not to be built | each needs its own plan and go-ahead |
| Formula checks | the design awaits approval; F12 and F15 are on a branch | the user |
| Statistics office and the economy statistics standard | design and plan of 12-08; build state not checked | check, then place |
| Intragroup accounting; ledger pipeline refactor | documents; build state not checked | check, then place |
| Follow-ups of the industry structure (eras in play, household against industry demand, upgrades, research) | ideas, no document | a spec first |
| Route cost quote, price history | the two engine items of the pixel UI plan that V44 did not cover | a spec first |
| Higher risk on a trade journey | the user's wish of 12-18, no document | a spec first |
| Stock decay plan (11-22) | overlaps Task 4 of seasons stage 1 | fold into seasons |
| LOD mode 1 | held as a patch (`plans/held/`) | the user |
| Web shell and web release plans, hex joins fixes, tag tiles, hi-res asset loader, pixel UI plan | replaced by the Steam UI plan | close after a check |

## 11. Who builds what from 2026-12-20 **[User 12-20]**

**Codex builds the frontend, Claude the backend** (user, 2026-12-20). Frontend is the Steam client: the shell and the screens of `Tools/v44/`. Backend is `engine/`. Claude also writes the plans. Where a plan names other builders (4a line 27 and Task 4; 4c Task 4; the aid plan's roles of 12-14; the seasons plan's "Base" line), this section holds.

This section, the agent rules and `AGENTS.md` first said the opposite (Codex the backend, Claude the frontend, as the split of 2026-12-18). The user corrected it on 2026-12-20, and this split replaces the earlier one. Work that was running at that moment keeps its builder; the table marks it. Everything that starts after it follows the corrected split. The table is the Planner's application of the split **[Planner 12-20]**.

| Work | Builder | Reviewer |
|---|---|---|
| Running at the correction, builder kept: B3 (issue 16) | Codex, in a new session (user, 12-20) | Claude |
| Running at the correction: the fixes on lane A from Codex's review of A4, A5 and A6 (issue 10); the fix to aid Task 1 (issue 14) | Claude, the Opus cloud sessions that hold them | Codex |
| Done: the A5 join into lane A, A6, both halves of B2 with G5a and the bullion side of 4m Task 3A into lane B | Claude | Codex has read them (issue 13) |
| B1's reserve refill (issue 15), after B3 | Claude | Codex |
| B4, moved to Codex by the user on 12-20 (built as 5bc99f32, 0ee77b14, 7cba8c56) | Codex | Claude |
| M2 | Claude's lead session joins the lanes; the full suite and long tests run in the cloud | Codex reads the join |
| C1 to C4; C3's Task 4 is not split | Claude | Codex |
| Aid Task 2 | Claude | Codex |
| Seasons stage 1 | Claude | Codex |
| Request board Task 5, after the user's choice | Claude, which built Tasks 1 to 4 | Codex |
| Steam client and screens: the client port (migration plan of 2026-12-20, tasks C0 to C6 and S1 to S9, issue 12), the V44 native plan, the UI-M stages, the screens of section 4 | Codex | Claude |
| What the client needs from the engine (a `serde` derive, a view, a field) | Claude, asked for in the client's issue | Codex |
| Later engine plans (V44 Plan C and the rows of section 10) | Claude writes the plan and builds | Codex |

**Models.** Claude's building sessions run on Opus or cheaper; Fable is for the lead session's opinions and for gathering progress only (user, 12-20). Engine packages go to cloud sessions where they can, each with one GitHub issue as its channel (agent rules).

**The PC.** The rule "one heavy build or gate at a time" is lifted (user, 12-20); it comes back if the machine struggles. Long runs, benches and pushes still need the user's yes each time.

**Reviews.** Nobody reviews their own commit: Codex reads what Claude built, Claude reads what Codex built. Codex read A4, B1, aid Task 1, A5, A6 and the B2 join on 2026-12-20 (issue 13); the findings went to the builders (issues 10, 14, 15). Antigravity stays the pre-push reviewer and builds nothing here: the helper-builder role of 12-15 would leave its own code without a reviewer. Cursor stays the middle reviewer (user, 12-15) when it is available; a package does not wait for it. Antigravity's quota has been used up since 2026-12-19 and returns about 2026-12-21 15:20 UTC. Until then (user, 12-20): for commits that Claude built, Codex's recorded review counts as the pre-push review; commits that Codex built wait for Antigravity. Every push still needs the user's yes.

**Near a limit.** The builder writes `handover.md` (agent rules, section 1). If one side runs out, the package in work is finished or handed over at its last working commit, and the other side takes over only with the user's yes.

## 12. After M2: parallel work through Orca **[User 12-21]**

**Orca.** Orca is allowed again, and the work of all agents is managed through it (user, 2026-12-21). The joined branch `claude/plan4a-impl` is the base. Each package gets one Orca worktree under it and one worker. The lead session writes the briefs, reads the results, sets the join order and gathers progress.

**Builder and reviewer.** The builder of an engine package is chosen when it is dispatched, by the situation: quota left, who knows the code, what can run side by side. It is Codex or a Claude session on Opus or cheaper, and packages run in parallel (user, 2026-12-21). Mutual adversarial review stays: Codex reads what Claude built, Claude reads what Codex built, and nobody gates their own commit. This replaces the fixed "Claude" in the builder column of section 11 for C1 to C4, aid Task 2, seasons stage 1, request board Task 5 and the later engine plans. The Steam client stays with Codex **[Planner 12-21]**.

**M2 as it happened.** Codex joined the lanes on `claude/plan4a-impl`, not Claude's lead session as section 11 said; Claude read the join and fixed what it found. The user signed M2 on 2026-12-22, on commit `480d61a4` of `claude/plan4a-impl`: the default suite passed there (1,773 tests, none failed). The gate was technical errors only, checked mechanically; recorded numbers, the long profile and the ignored tests were no condition, because the systems still change (user, 2026-12-22). The 17 known-red parity and replay tests stay out of the default suite.

**What may start once M2 is signed** **[Planner 12-21]**:

| Package | Starts | Needs first | Runs beside |
|---|---|---|---|
| Unified stock market (user 12-20: after M2, before C1) | at M2 | its implementation plan; the design is not on this branch yet | aid Task 2, seasons stage 1 |
| C1 → C2 → C3 → C4, in this order | after the stock market package | nothing more | aid Task 2, seasons stage 1 |
| Aid Task 2 | at M2 | nothing more | all of the above |
| Seasons stage 1 | at M2 | nothing more | all of the above |
| Request board Task 5 | after the user's choice | the user's choice | all of the above |
| M3 | after C4 | every package above joined | — |

Two packages that touch a shared file of section 6 do not run at the same time. Pushes, joins, benches and long runs still need the user's yes each time.

**Era change** **[User 12-22]**. The era is fixed when the data is loaded (`load_at_era`, default 1); nothing moves a running game to the next era. In era 1, 15 of the 17 necessities exist (soap comes in era 2, canned food in era 3) and 12 of them are made only by recipes without an aid line, so until era 2 aid mandates and aid subsidies reach only produce, salt and meat (meat through the hunting lodge; the butchery has no aid). A first draft is in `specs/2026-12-22-era-change-research-draft.md`, with its research in `reports/` and `research_notes/`; nothing in it is approved. Research on era change during play is done on top of the joined M3 work, not before it; it is no package of Plan 4.
