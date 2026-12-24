# Plan 4c packages C3 and C4: build report

Plan `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`, Tasks 4 to 6, Task 7 Step 5 and the text of Step 1. Base `claude/plan4a-impl` at `4c60cc4f`. Paths are under `engine/fes-sim/` unless named. Session model: Opus.

**Branch.** The order names `claude/plan4c-c3-c4-build`. This session may push only to `claude/eager-planck-4wbhpn` until the user allows another branch, so the work is there, on the same base.

## Needs the lead's eye first

1. **The web type check fails** with three errors, none of them on the base: `web/src/ui/reports.ts:127` (no `reports.<kind>` label for the six new article kinds) and `web/tests/ui/play.test.ts:214` and `:225` (the sample article has no `nation`). The labels belong in 20 language files. The order allows the type edit only, so they are not written. See question 1.
2. Splitting a hoard purchase escapes the premium and the fee by rounding. See question 2.

## Ids taken

Read on the base, `claude/merchant-exits-build` and `claude/hex-trails-build`; none of the three uses them.

| What | Taken |
|---|---|
| Account tags | 21 `HouseholdHoard`, 22 `PlayerHoard` |
| Sections | `economy.household_hoards` 1, `economy.player_hoards` 1 |
| Section versions | `economy.credibility` 3 to 4; `economy.coinage` 4 when a row is hoarded, else 3; `stats.history` 25 to 26 |
| Article wire numbers | 9 to 14 |
| Transfer kinds | none |
| Decision | DEC-148, reserved for 4c by the execution plan |

`stats.history` is still 25 on merchant exits: whichever joins second takes the next version.

## Task 4: hoarding

Built: `src/economy/hoards.rs` (households' and the player's hoards, the weekly step, premium, validation), `src/commands/hoard.rs` (`BuyHoard`, `SellHoard`), the two accounts, the `hoard.*` keys, the risk mark-up in `standard_coin.rs`.
Tests: `tests/credibility_hoards.rs` (23).

- Free capital of the bank is `lendable_bill_coins`.
- `hoard_identity_holds_every_turn` runs 3 years, not the plan's 10: no 10-year run is allowed.
- Three older scenes changed because households now hoard in them: two in `credibility_standard.rs`, one in `credibility_properties.rs`.

## Task 5: recoinage

Built: `src/economy/recoinage.rs`, `Coinage::restrike`, the `recoin.*` keys.
Tests: `tests/credibility_recoinage.rs` (19).

- A pause is its own saved state (2). It goes on in the first year without a deficit and publishes no second start. `Credibility::valid` refused that state on load; found by a failing test and fixed.
- No debasement in the deficit year itself; D1 applies from the next year. A debasement ends a paused recoinage.
- A partial recoinage takes circulating coins first, then the households' hoards, then the player's.
- `struck_last_year` is not raised by a recoinage. `recoin_metal` is the par value of the metal spent.

## Task 6: news and view

Built: six article kinds with a `nation`, `src/economy/year_figures.rs` (totals split by year), `src/views/credibility.rs`, the report's columns in `examples/coinage_report.rs`, web types and samples.
Tests: `tests/credibility_news.rs` (4), `tests/credibility_views.rs` (12), one for the wire numbers in `news_save.rs`, one for the report's columns.

- The bill has five parts, not four: C1b added the crown's grant.
- The year closes before the draw, so a remint at the start of year Y shows as last year's part in Y+1.
- `metal_receipts` includes what the crown's pieces brought.
- The articles are official, so only the Gazette prints them. They have no subject and therefore move `market_sentiment`.
- The same kind for one nation in one month is one article.
- The view shows the live supply over the path; the `coinage` view shows the last close.
- `RecoinageStarted` and `RecoinageCompleted` were missing from `src/event_record.rs`, so turn reports would have shown them as `Other`. Added with their samples.
- Web: `types.ts` has the view, the two commands, six events, six kinds and `nation`. `tests/types.test.ts` passes, 5 of 5. No wasm leftover met.
- Samples: `web_fixtures.rs` also rewrites samples that were already out of date on the base (`exchange`, `map`, `caravans`, `market`, `metals`, `privateBanks`, `turn_report`, `command_preview`, two entries of `commands`, one of `events`). Those changes are left out. With them the base's own schemas fail (`exchange` has a field `continent`, `BuyShortLicence` has `continent` and `bank`). Not this package's fault, not repaired.

## Task 7: Step 5 and the test of Step 1

- `tests/credibility_long.rs` is written, ignored, listed in `engine/.config/nextest.toml`, and **not run**. The plan's note of 12-14 says the file is not created because `tests/money_long.rs` holds its assertions; the lead's order was followed.
- The execution plan puts Steps 2 and 3 in C4. By the lead's call they move to M3.
- Documents: DEC-148, `02_Data_Formats.md`, `SYS_BANKING.md`, `CHANGELOG.md`. Every value stays [Draft].

## Where the log beats the plan

A held nation drops its bill; the gain of minting goes to the crown purse and the extra of a remint to the wallet; the debt ratio is service over pledge; bonds left unsold count for a debasement; emergencies respect `random_events_off`.

## Questions for the lead

1. May this session write the six labels in the 20 language files and add `nation` to the sample in `play.test.ts`? Until then `npm run typecheck` is red.
2. `BuyHoard` rounds the price down: one coin at a premium of 1.111 costs 1 coin and no fee, so many small orders pay no premium. Suggested: round the buyer's price up. The plan's rule was kept.

## For balancing at M3

- Money articles move the market mood of their continent, used by `agents/bank_npc.rs` and `agents/bond_desk.rs`.
- How far hoarding lowers time deposits and lending.
- Gain or loss of trade banks on hoard trades, with `hoard.risk_*`.
- How often a recoinage is paused, and how long standard minting stands still.

## Existing code whose behaviour changes

| Where | Change |
|---|---|
| `src/agents/bond_desk.rs` `offers_of` and the households' order | idle money comes from `hoards::idle_money` |
| `src/agents/private_banks/system.rs` | households hoard before they place money |
| `src/economy/coinage.rs` | rows count hoarded coins; `restrike` shares `spend` with minting |
| `src/economy/coinage_system.rs` `execute` | the year's figures close first; recoinage joins the yearly order |
| `src/economy/debasement.rs` `decide` | only a running recoinage protects from it, a paused one does not |
| `src/economy/standard_coin.rs` `refresh_standard` | sets the risk mark-up |
| `src/economy/credibility.rs` `valid`, `validate_supply` | the new states and year figures |
| `src/stats/news_hook.rs`, `src/stats/news_save.rs` | six kinds, `nation`, and their checks on load |
| `src/commands/private_bank.rs:35` `purse_at_branch` | visible to `commands/hoard.rs` |

Called unchanged: `lendable_bill_coins` (`src/agents/private_banks/lender.rs:241`), `state_spread` (`src/agents/credit_system.rs:275`), `market_sentiment` (`src/stats/news_access.rs:50`).

## Commits

Tasks 4 to 6 are one commit: they share `credibility.rs`, `coinage_system.rs`, `stats/save.rs` and the test list, and a half of it would not build alone. The long test is in it too. The documents and this report are the second.

## Gates

- `cargo fmt --check` and clippy `-D warnings` on the workspace: clean.
- The package's tests and the neighbouring ones: 1529 run, 1527 passed. The two failures pinned `stats.history` at version 25; they and nine more pins outside that run now say 26. A second run of all statistics, news, view, command, replay and credibility tests then passed, 603 of 603.
- `coinage_report`'s unit tests: 3 of 3; the report itself was not run.

## Not run, not checked

- Benches: owed at M3. `coinage_report`, `finance_report`, all 10- and 30-year runs, the full default suite, golden fixtures.
- `npm run lint` and the web's other tests.
- Sections 2, 5, 9 and 10 of the execution plan, `c1-report.md` and `task-C1b-report.md` were not read in full.
