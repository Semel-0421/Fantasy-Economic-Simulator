# The raw journal of old quarters is dropped

On top of `017f913f` (`rust-port`). Orders of the lead, 2026-12-26. Model: Opus, no subagents. Code: `e099b19b`.

## Result

Only the raw journal of the quarter closed last stays, in memory and in the save. The next close drops it. In the five-year runs the save of year 5 falls from 14.2 to 8.2 MB (flat start) and from 17.8 to 9.1 MB (living start). No rule, value, event or published figure changed. No design document was found that wants old postings readable: I searched `Docs`, `.superpowers` and `AGENTS.md`.

## What is kept, and for how long

| Data | Kept |
|---|---|
| Raw journal period (`JournalArchive.periods`) | until the next quarter close |
| Reconciliation row of a group and quarter | while the group's filing of that quarter is held in `group_statements` |
| Everything else in `stats.history` | as before |

**Why the last quarter stays.** The tests that read the quarter just closed run after the step that closed it, so the journal is already empty for them. Dropping it whole would need a second store for tests only.

**Why the filing decides, and not the last 4 quarters.** The view asks for the row of the statement it shows. A group that no longer discloses is still shown by its last public filing, and `statement_history::append` holds that one with no age limit. Four quarters would remove a figure that is shown. The filing's own life is exact in both directions: it is never too short, and normally it is one or two quarters. `statement_history::close` clears the rows after it has trimmed the filings.

**Load.** A reconciliation must name a quarter end that is not later than the last closed quarter, a group that exists and a real finding. Without any closed quarter none is accepted.

**Save version: unchanged (27).** The layout is the same; there are only fewer periods in it. A save with many periods loads and loses them, and the rows without a filing, at its next close.

## `foreign_eliminations` and cleared escrows

My earlier report was wrong here. The function does not panic on a cleared escrow. It took the posting for one of an outsider and left it out without a word. The panic is only in the full fold of an archived quarter (`Fold::party`), which exists for tests.

It can still happen for the quarter that stays, because finished carriages are cleared right after that quarter's close. `foreign_eliminations` now returns an error when a foreign leg names a cleared escrow.

Evidence from the two runs, 20 closes each, the kept quarter read right after its close:

| Start | Closes with a posting on a cleared escrow | Most in one close | On a foreign leg |
|---|---:|---:|---:|
| flat | 5 of 20 | 26 | 0 |
| living | 11 of 20 | 92 | 0 |

## Size, small set, seed 1

Bytes at the end of each year, before → after:

| Year | Flat: `stats.history` | Flat: save | Living: `stats.history` | Living: save |
|---:|---:|---:|---:|---:|
| 1 | 2,918,199 → 2,169,822 | 5,460,238 → 4,711,861 | 4,859,756 → 2,782,461 | 9,081,967 → 7,004,672 |
| 2 | 4,647,517 → 2,762,498 | 7,882,509 → 5,997,490 | 7,201,508 → 3,358,572 | 11,913,378 → 8,070,442 |
| 3 | 6,328,743 → 3,128,224 | 9,836,294 → 6,635,775 | 9,156,880 → 3,643,444 | 13,815,924 → 8,302,488 |
| 4 | 8,018,151 → 3,452,510 | 11,973,291 → 7,407,650 | 11,110,380 → 4,015,950 | 15,898,014 → 8,803,584 |
| 5 | 9,762,382 → 3,811,748 | 14,194,864 → 8,244,230 | 13,146,792 → 4,387,620 | 17,826,594 → 9,067,422 |

The world of the first start is `Default_Seed1_ThirtyYears`, played for five years; the second is `Default_Seed1_Living`.

## Comparison, before against after

Both trees were played for 260 weeks from both starts:

- every week equal: events, world hash, the filings view, and `stats.history` without its archived periods;
- at each of the 20 quarter ends equal: every other saved section; and the one period kept is byte for byte the newest of the old code;
- `stats.history` before minus after equals save before minus after, at each year end.

No reconciliation finding arose in either run. The rule for these rows is covered by the unit tests only.

## Tests

New, `stats/save/journal_archive/window_tests.rs`: only the last quarter after six closes; an old save with five periods loads and is trimmed; a filing shown a year and a half late keeps its reconciliation and loses it when a newer one is released; nonsense is refused; a reload and a rollback point after the second close change nothing, and playing on equals playing on. In `finished_tests.rs`: the kept quarter reports a cleared escrow.

Seen to fail with the old rule: the first, the second, the late filing (the row was never cleared) and the reload test. The escrow test failed because the old code returned a result. The refusal test passes with the old rule too.

Changed, both ignored by default and run once by name, both pass:

- `closed_journal_survives_save_without_entering_the_next_quarter`: reads the first quarter right after its close, then checks that it is gone after the second. The damaged-checksum check now uses the second quarter.
- `raw_archived_quarter_survives_beside_compressed_quarters`, now `raw_archived_quarter_is_readable_until_a_compressed_one_replaces_it`: the same, for an uncompressed period.

No assertion was weakened, except that an old and a new period no longer stand side by side. All other tests, and `examples/metals_report.rs`, already read each quarter right after its close.

## What the change makes useless

Nothing was removed: none of it is plainly dead.

- Compression on another thread (`deferred.rs`): still used once per close.
- `settled_len`, `skipped_bytes`, `archive_bytes` and the two probe counters: they still measure, but now one period at most. They were made to show a growth that is gone, so they could go together.
- The comparison in `rollback.rs`: still checks a restore. Its cost no longer grows with the age of the world.
- The map of periods in `JournalArchive`: more than one entry only right after loading an old save.

## `settlements` and `title_events` of a supply

Not changed: they are bounded already. My earlier remark, "for its whole life", is right, but that life is short.

- A supply is signed for at most `contract_max_weeks` (104), and its terms go with the supply.
- `title_events`: read only in the week they are written, to fill in the lot (`supply_week.rs`, `dispatch`).
- `settlements`: `reconcile` reads the entries of the current week; `finalized` reads the last entry, whatever its age.
- Tests add up all entries of a supply, so a trim would also need changes there.

A trim to the current week plus the last entry would be possible, for a small gain.

## What was run

- `cargo fmt --check`: clean. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- `test(/window_tests|contracts::|stats::/)`: 314 passed. The two changed ignored tests: 2 passed.
- The full default suite of `fes-sim` once: 3,287 passed, none failed, 95 skipped (the ignored ones).
- The five-year comparison above, both starts.
- Not run: `scenario_s1` `golden_path…`, an ignored long gate at full scale. It reads period 25 right after the start.

## Open

1. **`stats.history` still grows without the journal**: about 1.4 times from year 2 to year 5 in both runs. Its own parts were not measured apart.
2. An audit of the kept quarter is refused when a foreign leg names a cleared escrow. A full audit would need the escrow's owner stored with the period.

## Sizes of all saved sections, new code

Asked for by the lead as a list of leads. Taken from the runs above. **The numbers of living merchants, facilities and towns are not in it:** the run files hold only section sizes, and no new run was wanted. As a stand-in the mark compares with the size of the table `agents.facilities`, whose rows can include closed facilities. The tables of merchants (`agents.merchants`) and households (`economy.households`) did not change size at all.

### Seed 1, flat start: 76 sections, bytes

| Section | Year 1 | 2 | 3 | 4 | 5 | Growth 2 to 5 | Ratio | Faster than the facility table (1.084) |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `economy.markets` | 680,073 | 1,169,444 | 1,561,952 | 1,944,736 | 2,310,673 | +1,141,229 | 1.98 | **yes** |
| `stats.history` | 2,169,822 | 2,762,498 | 3,128,224 | 3,452,510 | 3,811,748 | +1,049,250 | 1.38 | **yes** |
| `agents.contracts` | 1,412,765 | 1,516,681 | 1,417,802 | 1,480,912 | 1,559,756 | +43,075 | 1.03 |  |
| `agents.share_capital` | 61,818 | 139,868 | 117,840 | 116,417 | 149,373 | +9,505 | 1.07 |  |
| `agents.finance` | 1,574 | 2,806 | 4,038 | 5,270 | 6,502 | +3,696 | 2.32 | **yes** |
| `agents.term_deposits` | 22,822 | 28,211 | 29,979 | 30,251 | 30,064 | +1,853 | 1.07 |  |
| `agents.input_store` | 11,249 | 12,096 | 12,116 | 12,562 | 13,341 | +1,245 | 1.10 | **yes** |
| `agents.shares` | 900 | 2,124 | 2,532 | 2,952 | 3,324 | +1,200 | 1.56 | **yes** |
| `agents.facilities` | 12,648 | 13,648 | 14,148 | 14,498 | 14,798 | +1,150 | 1.08 |  |
| `agents.groups` | 2,513 | 3,083 | 3,254 | 3,444 | 3,558 | +475 | 1.15 | **yes** |
| `agents.npc_loans` | 1,956 | 1,852 | 2,216 | 2,320 | 2,268 | +416 | 1.22 | **yes** |
| `agents.policy` | 215 | 1,271 | 1,503 | 1,575 | 1,663 | +392 | 1.31 | **yes** |
| `agents.income_tax` | 5,101 | 5,421 | 5,581 | 5,693 | 5,789 | +368 | 1.07 |  |
| `agents.banks` | 60 | 2,024 | 2,132 | 2,252 | 2,324 | +300 | 1.15 | **yes** |
| `world.works` | 224 | 480 | 594 | 670 | 746 | +266 | 1.55 | **yes** |
| `agents.term_buckets` | 5,600 | 6,400 | 6,600 | 6,640 | 6,640 | +240 | 1.04 |  |
| `agents.auctions` | 633 | 836 | 1,039 | 1,039 | 1,068 | +232 | 1.28 | **yes** |
| `agents.term_funding` | 1,140 | 1,084 | 1,280 | 1,336 | 1,308 | +224 | 1.21 | **yes** |
| `agents.development` | 2,940 | 2,990 | 3,040 | 3,092 | 3,092 | +102 | 1.03 |  |
| `agents.bill_room` | 193 | 168 | 168 | 168 | 225 | +57 | 1.34 | **yes** |
| `economy.modifiers` | 54 | 4 | 4 | 4 | 29 | +25 | 7.25 | **yes** |
| `agents.fund_units` | 824 | 960 | 960 | 960 | 960 | +0 | 1.00 |  |
| `agents.shorts` | 24 | 24 | 74 | 74 | 24 | +0 | 1.00 |  |
| `agents.standing_crops` | 3,676 | 3,676 | 3,636 | 3,636 | 3,636 | -40 | 0.99 |  |
| `agents.requests` | 1,078 | 2,130 | 1,960 | 3,194 | 1,858 | -272 | 0.87 |  |
| `agents.bonds` | 2,940 | 5,316 | 3,624 | 4,452 | 4,668 | -648 | 0.88 |  |
| `agents.cargo` | 2,786 | 4,562 | 5,346 | 3,110 | 1,512 | -3,050 | 0.33 |  |
| `agents.orders` | 4,090 | 5,690 | 1,990 | 1,740 | 1,140 | -4,550 | 0.20 |  |

The same size at the end of all five years: `agents.asset_markets` 4,802, `agents.bank_shares` 108, `agents.bills` 16, `agents.custody` 788, `agents.demand_forecast` 131,292, `agents.fund_venture_shares` 60, `agents.funds` 908, `agents.guidance` 44, `agents.guild_memberships` 8, `agents.known_quotes` 656, `agents.labor` 100, `agents.land` 436, `agents.licenses` 12, `agents.loans` 28, `agents.margin` 4, `agents.merchant_genetics` 220, `agents.merchants` 10,820, `agents.migration` 300, `agents.money_orders` 32, `agents.nobles` 616, `agents.player` 53, `agents.private_banks` 6,781, `agents.purses` 0, `agents.receipts` 16, `agents.share_income` 32, `agents.ship` 9, `agents.short_licences` 34, `agents.trader_loans` 608, `agents.ventures` 206, `core.clock` 12, `core.turn_opening` 6, `economy.coinage` 544, `economy.credibility` 1,324, `economy.currency` 100, `economy.fiscal` 604, `economy.fresh_groups` 15,560, `economy.household_cash` 56,308, `economy.household_hoards` 320, `economy.households` 1,156, `economy.metal_flows` 112, `economy.mining_rights` 438, `economy.player_hoards` 60, `economy.treasure` 10,036, `economy.week_demand` 52,520, `stats.merchant_exits` 154, `world.roads` 4, `world.start_mark` 4, `world.tile_roads` 1,928.

### Seed 1, living start: 77 sections, bytes

| Section | Year 1 | 2 | 3 | 4 | 5 | Growth 2 to 5 | Ratio | Faster than the facility table (1.050) |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `stats.history` | 2,782,461 | 3,358,572 | 3,643,444 | 4,015,950 | 4,387,620 | +1,029,048 | 1.31 | **yes** |
| `economy.markets` | 968,660 | 1,398,164 | 1,724,736 | 1,969,456 | 2,126,536 | +728,372 | 1.52 | **yes** |
| `agents.share_capital` | 33,478 | 68,946 | 83,271 | 122,644 | 96,236 | +27,290 | 1.40 | **yes** |
| `agents.term_deposits` | 37,187 | 26,375 | 29,945 | 33,600 | 35,181 | +8,806 | 1.33 | **yes** |
| `agents.finance` | 2,190 | 3,422 | 4,654 | 5,886 | 6,502 | +3,080 | 1.90 | **yes** |
| `agents.npc_loans` | 968 | 1,280 | 2,268 | 2,632 | 2,996 | +1,716 | 2.34 | **yes** |
| `agents.input_store` | 21,443 | 22,156 | 21,507 | 23,972 | 23,730 | +1,574 | 1.07 | **yes** |
| `agents.term_buckets` | 6,056 | 6,136 | 6,736 | 7,336 | 7,616 | +1,480 | 1.24 | **yes** |
| `agents.shares` | 1,236 | 3,204 | 3,756 | 4,260 | 4,488 | +1,284 | 1.40 | **yes** |
| `agents.auctions` | 198 | 198 | 807 | 1,271 | 1,416 | +1,218 | 7.15 | **yes** |
| `agents.facilities` | 18,948 | 19,948 | 20,398 | 20,748 | 20,948 | +1,000 | 1.05 |  |
| `agents.term_funding` | 524 | 692 | 1,224 | 1,420 | 1,616 | +924 | 2.34 | **yes** |
| `agents.groups` | 3,083 | 3,102 | 3,254 | 3,596 | 3,786 | +684 | 1.22 | **yes** |
| `agents.cargo` | 1,356 | 2,316 | 990 | 954 | 2,888 | +572 | 1.25 | **yes** |
| `agents.bonds` | 2,040 | 5,460 | 6,540 | 6,468 | 5,928 | +468 | 1.09 | **yes** |
| `agents.banks` | 2,024 | 2,036 | 2,132 | 2,348 | 2,468 | +432 | 1.21 | **yes** |
| `world.works` | 266 | 266 | 434 | 556 | 632 | +366 | 2.38 | **yes** |
| `agents.income_tax` | 7,117 | 7,437 | 7,581 | 7,693 | 7,757 | +320 | 1.04 |  |
| `agents.policy` | 1,495 | 1,503 | 1,511 | 1,695 | 1,775 | +272 | 1.18 | **yes** |
| `agents.standing_crops` | 7,222 | 7,118 | 7,222 | 7,144 | 7,208 | +90 | 1.01 |  |
| `agents.development` | 2,966 | 2,992 | 3,143 | 3,083 | 3,079 | +87 | 1.03 |  |
| `agents.bill_room` | 88 | 96 | 128 | 152 | 160 | +64 | 1.67 | **yes** |
| `stats.merchant_exits` | 154 | 154 | 154 | 154 | 164 | +10 | 1.06 | **yes** |
| `economy.modifiers` | 4 | 29 | 4 | 29 | 4 | -25 | 0.14 |  |
| `agents.shorts` | 449 | 199 | 24 | 24 | 24 | -175 | 0.12 |  |
| `agents.requests` | 7,474 | 4,630 | 3,620 | 2,846 | 3,116 | -1,514 | 0.67 |  |
| `agents.orders` | 4,340 | 4,740 | 4,390 | 2,540 | 1,140 | -3,600 | 0.24 |  |
| `agents.contracts` | 2,784,364 | 2,812,390 | 2,411,734 | 2,248,246 | 2,005,527 | -806,863 | 0.71 |  |

The same size at the end of all five years: `agents.asset_markets` 4,802, `agents.bank_shares` 108, `agents.bills` 16, `agents.custody` 1,124, `agents.demand_forecast` 131,292, `agents.fund_units` 960, `agents.fund_venture_shares` 60, `agents.funds` 1,244, `agents.guidance` 44, `agents.guild_memberships` 8, `agents.known_quotes` 656, `agents.labor` 100, `agents.land` 436, `agents.licenses` 12, `agents.loans` 28, `agents.margin` 4, `agents.merchant_genetics` 220, `agents.merchants` 10,820, `agents.migration` 300, `agents.money_orders` 32, `agents.nobles` 616, `agents.player` 53, `agents.private_banks` 9,679, `agents.purses` 0, `agents.receipts` 16, `agents.share_income` 32, `agents.ship` 9, `agents.short_licences` 34, `agents.trader_loans` 608, `agents.ventures` 206, `core.clock` 12, `core.turn_opening` 6, `economy.coinage` 544, `economy.credibility` 1,324, `economy.currency` 100, `economy.fiscal` 604, `economy.fresh_groups` 15,560, `economy.household_cash` 56,308, `economy.household_hoards` 320, `economy.households` 1,156, `economy.metal_flows` 112, `economy.mining_rights` 549, `economy.player_hoards` 60, `economy.treasure` 10,036, `economy.week_demand` 52,520, `world.history` 229, `world.roads` 4, `world.start_mark` 4, `world.tile_roads` 1,928.
