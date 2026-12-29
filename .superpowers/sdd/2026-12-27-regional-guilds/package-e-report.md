# Package E: discontent and what answers it (Tasks R9 to R12)

| Part | Code | Report |
|---|---|---|
| R9: the figure of discontent | `be03bf8a` | `task-r9-report.md` |
| R10: a discontent city pays less tax | `175107cd` | `task-r10-report.md` |
| R11: rulers answer by their type | `c9bbb31a` | `task-r11-report.md` |
| R12: villages leave bondage faster or slower | `6a76dc2f` | `task-r12-report.md` |

Two commits between R9 and R10 belong to other packages: `449afded` (who orders decides, R8, package D) and `f9afbbce` (luxury tax on orders, R5, package C).

## Your five points

1. **One count each.** Jobs: `count_jobs`, for the migration and the figure. What is collected: `TaxPart` in `discontent.rs`; `collected_at` and the ledger of the company tax both go through it. The part of a company is fixed once a quarter and saved, so the advances and the settlement agree.
2. **No coin made or lost.** What is not collected stays with the payer, without a debt or a note.
3. **Apart from each other.** `it_reads_no_treasury_and_no_collection` (R9) and `money_rules_do_not_read_the_figure` (R10) hold both ways.
4. **Changed conditions of Tasks 7 to 10**: the table in the report of R11, each with what it was.
5. **Tests** set their state in a small world. No recorded number of the economy.

## The order of the steps

A tax: the due, bounded by the purse; the cut; the shares of king, city, village and state; the relief of the house on its cut share.

A quarter: the taxes of its last week; the closing of the public books; the new figure, from the causes of that quarter; the note where all people are free. The next quarter's taxes read these two.

A new year: the villages' share of free people at the pace of their figure; the pull of the towns; the moves; then the rulers' review.

## What the reviewer should look at twice

1. **Every tax goes through the cut once.** `nobles.rs`, `purses_systems.rs`, `tax/weekly.rs`: none left out by mistake, none cut twice. Left whole on purpose: severance and the player's share income.
2. **The company tax over a move**, inside a nation and to another one (R10, point 2).
3. **The two whole years an extractor compares** (R11, point 2).
4. **What a save may hold**: contracts section 17 (15 and 16 still read), `agents.local_rule` 2 (1 refused), the new section `agents.discontent` 1. Saves made on this branch between R9 and R12 do not load.

## Decisions for the lead

- An extractor's vote reads the tax of the king's house, one for the nation, not each noble's own (R11, point 1).
- The share that runs away is multiplied after the law too (R12, point 2).
- Forecasts still count on the full rate (R10, point 3). Proposal: leave it for balancing.
- Severance and share income stay whole, since DC4 does not name them (R10, point 4).
- The first week of a year counts to no quarter (R9, point 1).

## Checks

Each task ran its new and changed tests; the last run of each: R9 20 of 20, R10 130 of 130, R11 73 of 73, R12 45 of 45; fes-data `dispositions` 4 of 4. In each task rules were switched off or broken once, and the tests of those rules failed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` were clean at the end of each.

One older test was red from R10 to R11 and was not in the report of R10: `lord_relief::trading_companies_pay_as_before` (R11, point 3).

**Not run:** the whole suite, `web_fixtures`, the client, any longer run of the two sets. How high the figures stand in a played world, and what they do to treasuries, tolls and the end of bondage over years, has not been measured.

## Older tests that may turn red there

- Tests that state an exact tax after the first quarter: `houses_consume`, `wholesaler_types`, `systems_purses`, `fiscal_service`.
- Tests over a new year that lean on tolls, relief, votes, free shares or the number of people: `economy_health`, `policy_commands`, `systems_finance_*`, `agents_society`.
- Tests that pin a version, a list or the size of saved sections, or the fields of the settlement view: `serde_roundtrip`, `js_safe_integers`, `save_continuation`, `web_fixtures`.

`rust-port` is not merged. I wait for your word.
