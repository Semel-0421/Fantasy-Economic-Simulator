# Finished carriages leave the contract table

On top of `c67479d3`. Order of the lead, 2026-12-26. Model: Opus, no subagents.

## Result

Ended agreements no longer pile up. At the end of each quarter one function, `agents/contracts/finished.rs` `clear_finished`, takes them out. Three commits, one per kind: carriages, supplies, agencies. No rule and no value changed. On the small set over five years, seed 1 and the living start, everything outside the ended entries is equal before and after.

## When

`pipeline::finish_turn`, after `stats::finish_turn` and `utilisation::finish_quarter`, only in the last week of a quarter. By then the statistics have read the quarter and `JournalArchive::close` has emptied the journal, so no posting of the running quarter names the escrow account of a cleared carriage.

## What is cleared

| Kind | Entries that go together |
|---|---|
| Carriage | `intermediation.carriage`, `escrows`, `shipments` of the carriage, `detailed_carriage`, `carriage_progress`, `aggregate_carriage`, `custody.returns`, its settled `custody.claims`, and the legs in every `dispatch_schedule` that name it |
| Supply | the terms in `intermediation.supply` of a supply that has left `supply_ids` |
| Agency | `intermediation.agencies`, `agency_shelf`, its settled `custody.claims` |

- `escrows`, `returns` and settled claims must go too: the load refuses one without its carriage.
- An aggregate shipment stayed with 0 units after its arrival. It goes with its carriage.
- `earned_freight_unpaid` needs no removal: an entry there keeps the carriage, so a cleared one has none.
- `next_contract_id` is not touched. No ID is given twice.
- The save layout and its version do not change. An old save with piled-up entries loads and is cleared at its next quarter end.

## What keeps an ended entry

| It stays while | Because |
|---|---|
| a toll arrear is in `carriage_progress` | `has_open_claim` and the toll collection read it |
| `earned_freight_unpaid` holds one of its two dispatches, or its escrow holds coins | freight or a refund is still to be paid (`retry_escrows`) |
| a custody claim is open, or goods in `custody.returns` are not handed back | the payment is booked on the carriage; the return reads its assignment |
| a cargo lot names it | `valid_carriage_title`, and the closing of a facility |
| a shipment of it holds units | the load is on the road |
| an agency ordered it | the load check compares both, and a damages payment is booked on both; they go together |
| aggregate own row: `turn < closed_turn` + the way back | `aggregate_own_rows` and `company_returns` hold the row; the longer of their two routes counts |
| detailed own row: the supply runs and the empty return is not recorded | `booking_release` still books the way home |
| supply: a leg is still in its schedule | the leg may be the returning row's |
| agency: a claim or a storage fee is open | the payment and the check of the storage book read its terms |

`carriage_plan::returning_legs` answers the two own-row cases beside the functions that read them. No second index was added.

## Counts, five years, small set, entries of ended agreements at the quarter end

Before → after, seed 1 with the flat start and with the living start:

| Kind | Flat: end of year 1, 2, 3, 4, 5 | Living: end of year 1, 2, 3, 4, 5 | After, all 20 quarter ends of both |
|---|---|---|---:|
| Carriages (the same in `detailed_carriage`, `carriage_progress`, `escrows`) | 13, 15, 23, 23, 23 | 58, 159, 207, 209, 215 | 0 |
| Legs in schedules | 0, 1, 1, 1, 1 | 4, 61, 79, 79, 82 | 0 |
| Supplies | 0, 1, 1, 2, 2 | 0, 2, 12, 20, 20 | 0 |
| Agencies | 0, 0, 2, 2, 2 | 0, 0, 0, 0, 0 | 0 |

No entry was held back at a quarter end of these runs, so the reasons to stay are covered by the unit tests, not by the runs. No aggregate carriage, aggregate shipment, custody claim, custody return or unpaid freight stood at any quarter end of either run: clearing those is covered by the unit tests only.

## Comparison, before against after

A program outside the repository played `c67479d3` and this tree for 260 weeks from both starts:

- events: equal in all 260 weeks of both runs (7,149 and 8,328 events);
- saved sections: compared every week, 19,500 and 19,760 comparisons; only `agents.contracts` differs;
- inside `agents.contracts`, at each of the 20 quarter ends: every entry that is not ended is equal, none is missing, none is new; the rest of the table and the cargo lots are equal. There were few standing entries to compare: 58 and 242 equal lines over the 20 quarter ends, 40 of each being the rest of the table and the lots.

## Tests

`agents/contracts/finished_tests.rs`, 14 tests: gone from every map; an unpaid toll, unpaid freight, an open claim, the own row on its way back (aggregate and detailed) and named cargo each hold it and then let it go; an old save with piled-up entries; supplies and agencies; a reload plays on to the same save; over three years no closed carriage is left from an earlier quarter. The tests that expect an entry to go, and the three-year run, were seen to fail without their part of the sweep. The tests that only expect an entry to stay, and the reload test, pass without it as well.

## What was run

| Check | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean at the last commit; the first two commits alone have one test helper over the line limit, split in the third |
| `cargo nextest run --workspace --all-features`, once | 3,281 passed, 0 failed, 95 skipped by the default filter |
| `contracts::finished` again after the helper was split | 14 passed |
| Five-year comparison, two starts | above |

No `cargo test` reads the golden records, so none failed for the hash. `fes-golden check`, not recorded again:

- data and build files: 0 different;
- step replay: the clock step of turns 51 and 103 differs, in `agents.contracts` only; all other steps equal;
- runs: the first difference is in `agents.contracts` for `Default_Seed2` and `Default_Seed3` (turn 26), `NoBills` (39) and `Default_Seed1_Living` (1). The check stops there, so for these it says nothing about later turns. `Default_Seed1_ThirtyYears` was not checked against its record. **The CI steps `fes-golden check --steps` and `--runs` will be red until the records are made again.**

## Open for the lead

1. **Archived quarters.** `stats::aggregate::foreign_eliminations` reads an archived quarter with today's escrow table and panics if a posting there names a cleared escrow. Only tests call it. A game or tool that audits old quarters would need the escrow's principal and node in the archive.
2. **Way back that becomes longer.** An own carriage was read for ever. If its road became longer or was cut years later, the old code could hold the row again for that finished trip. A cleared carriage cannot do that. It did not happen in the runs compared. I take it for a part of the fault, not a rule.
3. **Lists that still grow.** A standing supply keeps its `settlements` and `title_events` for its whole life; they go with the supply. Not touched.
